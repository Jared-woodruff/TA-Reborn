//! Strategic zoom: far out, where units are a few pixels across, each one the viewer sees
//! also shows as an icon in its owner's colour (`ta_render::icons`), fading in as the camera
//! pulls back. The shape says what it is: the Commander a star; buildings squares (factories
//! hollow, armed ones hexagons); land units circles (constructors hollow); aircraft
//! triangles; ships and hovercraft diamonds. Bigger, costlier units get bigger icons, and the
//! selection wears white rings. Where many stand close together their icons shrink, so that an
//! army stays an army and not a carpet of icons ([`Crowd`]). A mod's unit may choose its own (`IconType`: ta_data's `icon`):
//! another shape, or its icon larger or smaller.

use glam::{Vec2, Vec3};
use ta_render::Camera;
use ta_render::icons::{IconInstance, IconShape};
use ta_sim::{Locomotion, Seen, UnitType};

use crate::game::Game;

/// Zoom (screen points per world unit) below which icons show fully, and above which they are
/// gone: a light tank (about 32 units long) is 8 and 16 points long there.
const ZOOM_FULL: f32 = 0.25;
const ZOOM_NONE: f32 = 0.5;

/// How far across (screen points) the patches of ground are in which the icons' crowding is
/// measured; how much of one they may cover at their own size; and past that how small they get.
const CROWD_CELL: f32 = 36.0;
const CROWD_COVER: f32 = 0.34;
const CROWD_LEAST: f32 = 0.5;

/// How far the icons show at `camera`'s zoom (0..1), `ppp` physical pixels per point.
pub fn amount(camera: &Camera, ppp: f32) -> f32 {
    let zoom = camera.zoom / ppp.max(0.25);
    let t = ((ZOOM_NONE - zoom) / (ZOOM_NONE - ZOOM_FULL)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the icons show for `game`'s player: [`amount`], or not at all when the player turned
/// them off (Interface: STRATEGIC ICONS). What the icons stand in for far out (the selection's
/// rings, the markers' height over the units) follows this; what only depends on how far out the
/// camera is (picking a unit a pixel or two across, the build times fading) follows [`amount`].
pub fn shown(game: &Game, camera: &Camera, ppp: f32) -> f32 {
    if game.strategic_icons { amount(camera, ppp) } else { 0.0 }
}

/// A unit type's icon and its size in points: the game's own for it ([`own_icon`]), or as its
/// `IconType` chooses (the shape it names, the size a multiple of the game's own).
pub fn icon_of(t: &UnitType) -> (IconShape, f32) {
    let (shape, size) = own_icon(t);
    match &t.def.icon {
        Some(icon) => (icon.shape.and_then(IconShape::named).unwrap_or(shape), size * icon.size as f32),
        None => (shape, size),
    }
}

/// The icon the game gives a unit type by what it is, and its size in points by what it costs.
fn own_icon(t: &UnitType) -> (IconShape, f32) {
    // 0 for the cheapest units, 1 for the costliest (in metal).
    let weight = ((t.cost_metal.to_f32() - 40.0) / 1400.0).clamp(0.0, 1.0).sqrt();
    if t.def.is_commander {
        return (IconShape::Star, 18.0);
    }
    match t.locomotion {
        Locomotion::Static => {
            let size = 9.0 + 1.0 * t.footprint.0.max(t.footprint.1).min(6) as f32;
            if t.is_factory {
                (IconShape::HollowSquare, size + 2.0)
            } else if t.weapons.iter().any(|w| w.is_some()) {
                (IconShape::Hexagon, size)
            } else {
                (IconShape::Square, size - 1.0)
            }
        }
        Locomotion::Air => (IconShape::Triangle, 10.0 + 4.0 * weight),
        Locomotion::Naval | Locomotion::Hover => (IconShape::Diamond, 10.0 + 5.0 * weight),
        Locomotion::Ground if t.is_builder => (IconShape::HollowCircle, 11.0),
        Locomotion::Ground => (IconShape::Circle, 8.0 + 5.0 * weight),
    }
}

/// How crowded the icons stand over the ground on screen: of each patch of it ([`CROWD_CELL`]
/// across), the share they would cover at their own sizes.
struct Crowd {
    /// The corner of the ground measured, and how far across a patch of it is (world units).
    lo: Vec2,
    cell: f32,
    /// A square point of an icon as a share of a patch.
    share: f32,
    across: usize,
    down: usize,
    cover: Vec<f32>,
}

impl Crowd {
    /// Over the ground `lo`..`hi`, seen at `zoom` points a world unit.
    fn new(lo: Vec2, hi: Vec2, zoom: f32) -> Crowd {
        let size = (hi - lo).max(Vec2::ONE);
        // (A view of the ground to the horizon: no more than 256 patches a side.)
        let cell = (CROWD_CELL / zoom.max(1e-3)).max(size.max_element() / 256.0);
        let (across, down) = ((size.x / cell).ceil() as usize + 1, (size.y / cell).ceil() as usize + 1);
        Crowd { lo, cell, share: 1.0 / (cell * zoom).powi(2), across, down, cover: vec![0.0; across * down] }
    }

    /// An icon of `size` points at `p` on the ground.
    fn add(&mut self, p: Vec2, size: f32) {
        let g = ((p - self.lo) / self.cell).max(Vec2::ZERO);
        let (x, y) = ((g.x as usize).min(self.across - 1), (g.y as usize).min(self.down - 1));
        self.cover[y * self.across + x] += size * size * self.share;
    }

    /// How much of its own size an icon at `p` is drawn at: whole with room round it, less as the
    /// ground there fills with them (read between the patches, so that one on the move changes
    /// smoothly).
    fn scale(&self, p: Vec2) -> f32 {
        let g = (p - self.lo) / self.cell - 0.5;
        let (f, i) = (g - g.floor(), g.floor());
        let at = |dx: f32, dy: f32| {
            let x = ((i.x + dx).max(0.0) as usize).min(self.across - 1);
            let y = ((i.y + dy).max(0.0) as usize).min(self.down - 1);
            self.cover[y * self.across + x]
        };
        let row = |dy: f32| at(0.0, dy) + (at(1.0, dy) - at(0.0, dy)) * f.x;
        let cover = row(0.0) + (row(1.0) - row(0.0)) * f.y;
        if cover <= CROWD_COVER { 1.0 } else { (CROWD_COVER / cover).sqrt().max(CROWD_LEAST) }
    }
}

/// Adds this frame's icons to `out`: the units the viewer sees on the ground in `view` (with a
/// margin), at their interpolated positions (`alpha`); `ppp` physical pixels per point.
pub fn icons(game: &Game, camera: &Camera, ppp: f32, alpha: f32, view: (Vec2, Vec2), out: &mut Vec<IconInstance>) {
    let k = shown(game, camera, ppp);
    if k <= 0.0 {
        return;
    }
    let (lo, hi) = (view.0 - Vec2::splat(200.0), view.1 + Vec2::splat(200.0));
    let selected: rustc_hash::FxHashSet<ta_sim::UnitId> = game.selection.iter().copied().collect();
    // (What a box being dragged would take wears its ring already, paler.)
    let boxed: rustc_hash::FxHashSet<ta_sim::UnitId> = game.drag_rect.map_or_else(Default::default, |(from, to)| game.boxed(camera, from, to).into_iter().collect());
    // Each player's colour, once (not once a unit).
    let colours: Vec<[f32; 3]> = game
        .sim
        .players
        .iter()
        .map(|pl| egui::Rgba::from(crate::palette::team_color(pl.color)))
        .map(|c| [c.r(), c.g(), c.b()])
        .collect();
    let fallback = {
        let c = egui::Rgba::from(crate::palette::team_color(0));
        [c.r(), c.g(), c.b()]
    };
    // Who is in view and as what (on every core: `many`), then how crowded they stand.
    let (sim, scene, sight) = (&game.sim, &game.scene, game.sight());
    let seen = crate::many::of_units(sim, |u| {
        if u.dead || u.carried_by.is_some() {
            return None;
        }
        let p = scene.unit_position(u.id, alpha)?;
        if p.x < lo.x || p.x > hi.x || p.z < lo.y || p.z > hi.y || sight.of(u) != Seen::Visible {
            return None;
        }
        Some((u, p, icon_of(sim.unit_type(u))))
    });
    let mut crowd = Crowd::new(lo, hi, camera.zoom / ppp.max(0.25));
    for &(_, p, (_, size)) in &seen {
        crowd.add(Vec2::new(p.x, p.z), size);
    }
    // Each one's layer, icon and ring.
    let made = crate::many::of_all(&seen, |&(u, p, (shape, size))| {
        let t = sim.unit_type(u);
        // (A Commander's star is never lost in the crowd.)
        let scale = if t.def.is_commander { 1.0 } else { crowd.scale(Vec2::new(p.x, p.z)) };
        let color = colours.get(u.owner as usize).copied().unwrap_or(fallback);
        // Unfinished buildings are paler.
        let opacity = k * if u.is_complete() { 1.0 } else { 0.55 };
        let at = (p + Vec3::Y * 8.0).to_array();
        let layer = match (t.def.is_commander, t.locomotion) {
            (true, _) => 4,
            (_, Locomotion::Static) => 0,
            (_, Locomotion::Ground) => 1,
            (_, Locomotion::Naval | Locomotion::Hover) => 2,
            (_, Locomotion::Air) => 3,
        };
        let ring = if selected.contains(&u.id) { 1.0 } else if boxed.contains(&u.id) { 0.5 } else { 0.0 };
        let ring = (ring > 0.0).then(|| IconInstance::new(at, (size + 8.0) * scale * ppp, IconShape::Ring, [1.0, 1.0, 1.0], k * ring));
        Some((layer, IconInstance::new(at, size * scale * ppp, shape, color, opacity), ring))
    });
    // (Drawn in order: buildings under ground units under ships under aircraft, the
    // Commander and the selection's rings on top.)
    out.reserve(made.len());
    for layer in 0..5 {
        out.extend(made.iter().filter(|(l, ..)| *l == layer).map(|&(_, icon, _)| icon));
    }
    out.extend(made.into_iter().filter_map(|(_, _, ring)| ring));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_fade_in_as_the_camera_pulls_back() {
        let mut camera = Camera::new(glam::Vec2::new(1920.0, 1080.0));
        camera.zoom = 1.0;
        assert_eq!(amount(&camera, 1.0), 0.0);
        camera.zoom = 0.2;
        assert_eq!(amount(&camera, 1.0), 1.0);
        camera.zoom = 0.375;
        assert!((amount(&camera, 1.0) - 0.5).abs() < 1e-5, "halfway");
        // A high-DPI screen: the same size in points.
        camera.zoom = 0.4;
        assert!((amount(&camera, 2.0) - 1.0).abs() < 1e-5);
    }

    /// Icons with room round them keep their size; packed ones shrink, by how packed they are and
    /// no further than half, and off the ground measured nothing goes wrong.
    #[test]
    fn a_crowd_of_icons_shrinks() {
        let packed = |spacing: f32| {
            let mut crowd = Crowd::new(Vec2::ZERO, Vec2::splat(8000.0), 0.25);
            for x in 0..40 {
                for z in 0..40 {
                    crowd.add(Vec2::new(1000.0 + x as f32 * spacing, 1000.0 + z as f32 * spacing), 10.0);
                }
            }
            crowd.scale(Vec2::splat(1000.0 + 20.0 * spacing))
        };
        assert_eq!(packed(160.0), 1.0, "forty points apart: room enough");
        let close = packed(48.0);
        assert!(close > CROWD_LEAST && close < 0.85, "twelve points apart: {close}");
        assert_eq!(packed(20.0), CROWD_LEAST, "on top of one another");
        let mut crowd = Crowd::new(Vec2::ZERO, Vec2::splat(100.0), 0.25);
        crowd.add(Vec2::splat(-500.0), 10.0);
        crowd.add(Vec2::splat(9000.0), 10.0);
        assert!(crowd.scale(Vec2::splat(-500.0)) <= 1.0 && crowd.scale(Vec2::splat(9000.0)) <= 1.0);
    }

    /// Every shape a mod may name (ta_data's list, which the mod check reads) is one the icons
    /// draw, and the other way round.
    #[test]
    fn every_shape_a_mod_names_is_drawn() {
        for name in ta_data::icon::SHAPES {
            assert!(IconShape::named(name).is_some(), "{name} is no shape the icons draw");
        }
        for shape in IconShape::ALL {
            assert!(shape.name().is_none_or(|name| ta_data::icon::SHAPES.contains(&name)), "{shape:?} is missing from ta_data's shapes");
        }
    }

    /// A unit without an `IconType` keeps the game's own icon; one with keeps its size by what it
    /// is and costs, its shape and size as its icon type says.
    #[test]
    fn a_units_icon_type_chooses_its_shape_and_size() {
        use ta_data::icon::IconType;
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        let tank = |name: &str, icon: Option<IconType>| ta_data::unit::UnitDef {
            name: name.into(), max_damage: 100.0, can_move: true, max_velocity: 2.0, acceleration: 0.5, brake_rate: 0.5, turn_rate: 2048.0,
            footprint_x: 2, footprint_z: 2, max_slope: 90.0, build_cost_metal: 600.0, icon, ..Default::default()
        };
        data.units.push(tank("PLAIN", None));
        data.units.push(tank("GUNNER", Some(IconType { shape: Some("cross"), size: 1.5 })));
        data.units.push(tank("BIGGER", Some(IconType { shape: None, size: 2.0 })));
        data.units.push(tank("UNKNOWN", Some(IconType { shape: Some("blob"), size: 1.0 })));
        let types = ta_sim::UnitTypes::compile(&data, &|_| None);
        let of = |name: &str| icon_of(types.types.iter().find(|t| t.name == name).unwrap());
        let (shape, size) = of("PLAIN");
        assert_eq!(shape, IconShape::Circle, "a tank's own icon");
        assert!(size > 8.0, "sized by its cost: {size}");
        assert_eq!(of("GUNNER"), (IconShape::Cross, size * 1.5));
        assert_eq!(of("BIGGER"), (IconShape::Circle, size * 2.0), "a size alone keeps its shape");
        assert_eq!(of("UNKNOWN"), (IconShape::Circle, size), "a shape the icons do not draw: its own");
    }
}
