//! Minimap: the whole map drawn from its own art at the size shown (`ta_render::map_preview`, on a
//! worker; it fades in as it comes), under the fog of war (`minimap/fog.rs`, one picture for the
//! battle's minimap and the companion's), with the units' marks (`minimap/marks.rs`: only what the
//! viewer knows of each), the camera's footprint, attacks and signals, and click-to-look /
//! right-click-to-order, or the other way about with TA's left-click interface
//! (`minimap/buttons.rs`).
//!
//! Two maps draw it ([`MapStyle`]): the battle's own, small in a corner of its HUD, the units dots
//! and squares in dark rims; and the companion screen's, the size of a display: the units' icons
//! by kind and cost, the Commander ringed with its health, idle constructors and factories
//! pulsing, fights glowing, the reach of radar and sonar outlined, metal deposits, wrecks and the
//! enemy's buildings remembered, layers of metal, sight and ranges; zoomed with the wheel
//! (`minimap/view.rs`), units boxed in by a drag, a line of them drawn with the right button.

mod buttons;
pub(crate) mod fog;
pub(crate) mod marks;
mod script;
mod view;

pub use script::companion_mouse;

use std::sync::Arc;

use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Vec2 as EVec2, pos2};
use glam::{Vec2, Vec3};
use ta_render::Camera;
use ta_render::icons::IconShape;
use ta_sim::{Fx, Seen, UnitId};

use crate::game::{Fight, Game};
use crate::palette::team_color;
use marks::{Mark, Sprite};

/// The ring round a mark an order would aim at: its radius (points) round TA's cursor at its
/// own size, which stands on the mark (its sight reaches some ten points out).
const AIM_CLEAR: f32 = 13.0;

/// Seconds the map's picture takes to fade in as it first comes.
const FADE_IN: f64 = 0.4;
/// Seconds a view zoomed or moved keeps still before what it shows is drawn sharp.
const SETTLE: f64 = 0.15;
/// The companion's marks against the strategic icons' sizes (`strategic::icon_of`).
const ICON_SCALE: f32 = 0.55;
/// Seconds the place our units were last attacked stays marked.
const LAST_ATTACK: f32 = 60.0;

/// The colour of the ring round a mark an order would aim at: as its order is acknowledged on
/// the battlefield (`hud::mark_color`): red to attack or capture, yellow to take apart, cyan to
/// help.
fn aim_colour(cursor: crate::cursor::CursorKind) -> Color32 {
    use crate::cursor::CursorKind as C;
    match cursor {
        C::Attack | C::AirStrike | C::Capture => Color32::from_rgb(255, 84, 64),
        C::Reclaim => Color32::from_rgb(214, 214, 96),
        _ => Color32::from_rgb(90, 225, 225),
    }
}

/// Which map a [`Minimap`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapStyle {
    /// The battle's own, small in a corner of its HUD.
    Battle,
    /// The companion screen's, the size of a display (`watching`: a replay or spectating, when
    /// nothing is ordered from it).
    Companion { watching: bool },
}

/// The companion map's layers, turned on and off on its plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    /// The ground's metal (the battlefield's F4).
    pub metal: bool,
    /// Sight and sensors: radar's reach blue, sonar's teal (the battlefield's L).
    pub sight: bool,
    /// What our defences reach, and our radars, sonars and jammers.
    pub ranges: bool,
}

/// What is under the pointer on the companion's map: a unit, as the viewer knows it, where its
/// mark is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hovered {
    pub unit: UnitId,
    pub mark: Mark,
    pub at: Pos2,
}

/// A drag on the companion's map under way.
enum Drag {
    /// A box being drawn round our units, from where it began.
    Select(Pos2),
    /// A line our units will stand along, on the ground.
    Line(Vec<Vec3>),
}

/// The marks' layers, drawn in this order: buildings, land units, ships, aircraft, contacts,
/// Commanders, and the selection's rings over all.
const LAYERS: usize = 7;
const RINGS: usize = 6;

#[derive(Default)]
pub struct Minimap {
    picture: Option<Picture>,
    /// The fog's picture as this interface has it: the shared picture, its texture, and the SIGHT
    /// layer's (made when the layer is on).
    fog: Option<FogTexture>,
    nuclear_tracks: NuclearTracks,
    /// The companion's: its view (zoomed in, where), the ground in view drawn sharp and the one
    /// being drawn, and when the view last moved (the interface's clock).
    view: view::View,
    detail: Option<(view::Detail, f32)>,
    drawing: Option<std::sync::mpsc::Receiver<ta_render::map_preview::MapPicture>>,
    moved: f64,
    /// The layers turned on (the companion's plate).
    pub layers: Layers,
    /// The ground's metal, a texel a cell (the METAL layer), and the map it is of.
    metal: Option<(MapKey, egui::TextureHandle)>,
    drag: Option<Drag>,
    /// What the pointer is over on the companion's map, and whether it is over the map at all.
    pub hovered: Option<Hovered>,
    pub pointer_over: bool,
    /// Kept from draw to draw, to save making them anew: the marks laid (one of a kind and
    /// colour to a point of the map) and the selection's rings, each unit type's mark, the marks'
    /// meshes (a layer each: handed to the interface, and back to be filled again once it has
    /// drawn them), the selection, our idle units, the places of units seen firing, the fights
    /// there, and the metal deposits and wrecks of the map (and the tick and count of features
    /// they were found at).
    laid: Laid,
    ringed: Laid,
    kinds: Vec<Option<Kind>>,
    meshes: [Arc<Mesh>; LAYERS],
    selected: rustc_hash::FxHashSet<UnitId>,
    idle: rustc_hash::FxHashSet<UnitId>,
    firing: Vec<Vec3>,
    fights: (u64, Vec<Fight>),
    features: (u64, usize, Vec<(usize, Sprite)>),
}

/// Ticks between two looks for the fights on the companion's map (they change slowly; a big
/// battle's thousands firing are not gathered every draw).
const FIGHTS_EVERY: u64 = 10;

/// The marks laid at each point of the map this draw: the key of the last (its kind and colour)
/// and the draw it was laid in, so that the points need no clearing between draws.
#[derive(Default)]
struct Laid {
    size: (usize, usize),
    draw: u16,
    points: Vec<u32>,
}

impl Laid {
    /// Begins a draw of a map `cols` by `rows` points.
    fn begin(&mut self, cols: usize, rows: usize) {
        self.draw = self.draw.wrapping_add(1);
        if self.size != (cols, rows) || self.draw == 0 {
            self.points.clear();
            self.points.resize(cols * rows, 0);
            (self.size, self.draw) = ((cols, rows), 1);
        }
    }

    /// Whether a mark of `key` is the first of its kind and colour at point (`x`, `y`) of the map
    /// this draw (and it is laid there).
    fn first(&mut self, x: usize, y: usize, key: u16) -> bool {
        let stamp = (u32::from(self.draw) << 16) | u32::from(key);
        let at = y.min(self.size.1.saturating_sub(1)) * self.size.0 + x.min(self.size.0.saturating_sub(1));
        let Some(slot) = self.points.get_mut(at) else { return true };
        let new = *slot != stamp;
        *slot = stamp;
        new
    }
}

/// A unit type's mark on the companion's map: the strategic icon's shape and size, its layer, and
/// whether it is a Commander or a building.
#[derive(Clone, Copy)]
struct Kind {
    shape: IconShape,
    icon: f32,
    layer: usize,
    commander: bool,
    building: bool,
}

impl Kind {
    fn of(t: &ta_sim::UnitType) -> Kind {
        let (shape, icon) = crate::strategic::icon_of(t);
        let layer = match (t.def.is_commander, t.locomotion) {
            (true, _) => 5,
            (_, ta_sim::Locomotion::Static) => 0,
            (_, ta_sim::Locomotion::Ground) => 1,
            (_, ta_sim::Locomotion::Naval | ta_sim::Locomotion::Hover) => 2,
            (_, ta_sim::Locomotion::Air) => 3,
        };
        Kind { shape, icon, layer, commander: t.def.is_commander, building: t.locomotion == ta_sim::Locomotion::Static }
    }
}

/// A map as the pictures of it know it: its name, size and tiles.
type MapKey = (String, u32, u32, usize);

/// The fog's picture in this interface.
struct FogTexture {
    picture: Arc<fog::FogPicture>,
    texture: egui::TextureHandle,
    sensed: Option<(Arc<fog::FogPicture>, egui::TextureHandle)>,
}

/// How long an observed nuclear flight's trail lasts on the minimap: older stretches fade out
/// over this (game seconds; the whole of it is kept while the missile is tracked).
const TRAIL_SECONDS: f32 = 10.0;
/// Ticks between a trail's points.
const SAMPLE_TICKS: u64 = 3;
/// How long the place a tracked missile ended (went off, or was shot down) stays marked (s).
const ENDING_SECONDS: f32 = 2.5;

/// Only observed positions are kept: radar must not disclose the launch point or intended
/// destination of an enemy missile. Lost contacts lose their trails; a missile tracked to its
/// end leaves a brief mark where it ended. Where a missile is going is told to its own side only
/// ([`Bound`]).
#[derive(Default)]
struct NuclearTracks {
    paths: rustc_hash::FxHashMap<u32, NuclearTrack>,
    /// Where tracked missiles ended, and the tick.
    endings: Vec<([f32; 2], u64)>,
    tick: u64,
    /// Effective player vision and whether radar reveal overrides its detection limits.
    view: Option<(Option<u8>, bool)>,
}

struct NuclearTrack {
    /// The places (x, z) it was seen at, and the tick of each, oldest first.
    points: std::collections::VecDeque<([f32; 2], u64)>,
    current: [f32; 2],
    bound: Option<Bound>,
}

/// Where a missile is going, for its own side (`nuclear::destination_shown`): the place (x, z),
/// its blast's radius and the seconds until it comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bound {
    at: [f32; 2],
    radius: f32,
    seconds: f32,
}

/// A missile in sight or on radar now: which, where (x, z) and, for its own side, where to.
struct Sighting {
    id: u32,
    at: [f32; 2],
    bound: Option<Bound>,
}

impl NuclearTracks {
    /// `gone`: whether a missile is no longer in flight at all (it went off, or was shot down),
    /// not only out of sight and radar.
    fn update(&mut self, tick: u64, view: (Option<u8>, bool), visible: impl Iterator<Item = Sighting>, gone: impl Fn(u32) -> bool) {
        if tick < self.tick || self.view != Some(view) {
            // A different perspective must not inherit positions it never observed,
            // even if the missile remains detectable and the simulation is paused.
            self.paths.clear();
            self.endings.clear();
        }
        self.tick = tick;
        self.view = Some(view);
        let keep = (TRAIL_SECONDS * 30.0) as u64;
        let mut active = rustc_hash::FxHashSet::default();
        for s in visible {
            active.insert(s.id);
            let path = self.paths.entry(s.id).or_insert_with(|| NuclearTrack { points: Default::default(), current: s.at, bound: None });
            if path.points.back().is_none_or(|&(at, t)| tick >= t + SAMPLE_TICKS && at != s.at) {
                path.points.push_back((s.at, tick));
            }
            while path.points.front().is_some_and(|&(_, t)| tick > t + keep) {
                path.points.pop_front();
            }
            path.current = s.at;
            path.bound = s.bound;
        }
        let ended: Vec<[f32; 2]> = self.paths.iter().filter(|(id, _)| !active.contains(*id) && gone(**id)).map(|(_, p)| p.current).collect();
        self.endings.extend(ended.into_iter().map(|at| (at, tick)));
        self.paths.retain(|id, _| active.contains(id));
        let shown = (ENDING_SECONDS * 30.0) as u64;
        self.endings.retain(|&(_, t)| tick <= t + shown);
    }
}

const NUCLEAR_YELLOW: Color32 = Color32::from_rgb(255, 225, 50);
const IMPACT_RED: Color32 = Color32::from_rgb(255, 80, 55);
/// A fight's glow, and the colour of attacks on our units.
const FIGHT_ORANGE: Color32 = Color32::from_rgb(255, 128, 40);
const ATTACK_RED: Color32 = Color32::from_rgb(255, 70, 50);

/// Whether a reach of `r` points round `centre` comes over the map's picture in view (`view`): by
/// its square round it, which is enough to leave out what is far off.
fn reaches_view(centre: Pos2, r: f32, view: Rect) -> bool {
    view.expand(r).contains(centre)
}

/// A dashed line from `a` to `b`: 3 points drawn, 3 left out.
fn dashed(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let length = a.distance(b);
    let dir = (b - a) / length.max(1e-3);
    let mut s = 0.0;
    while s < length {
        painter.line_segment([a + dir * s, a + dir * (s + 3.0).min(length)], stroke);
        s += 6.0;
    }
}

/// A small radiation trefoil built from geometry, independent of font glyph support.
fn nuclear_symbol(painter: &egui::Painter, centre: Pos2, radius: f32) {
    painter.circle_filled(centre, radius + 1.2, Color32::from_black_alpha(225));
    let mut mesh = egui::Mesh::default();
    for lobe in 0..3 {
        let base = mesh.vertices.len() as u32;
        for step in 0..=10 {
            let angle = (-90.0 + lobe as f32 * 120.0 + step as f32 * 6.0).to_radians();
            let direction = EVec2::angled(angle);
            mesh.colored_vertex(centre + direction * radius * 0.38, NUCLEAR_YELLOW);
            mesh.colored_vertex(centre + direction * radius, NUCLEAR_YELLOW);
            if step > 0 {
                let j = base + step * 2;
                mesh.add_triangle(j - 2, j - 1, j + 1);
                mesh.add_triangle(j - 2, j + 1, j);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.circle_filled(centre, radius * 0.22, NUCLEAR_YELLOW);
}

/// A ring `width` points wide edged dark, so that it reads on any ground.
fn edged_ring(painter: &egui::Painter, centre: Pos2, radius: f32, width: f32, colour: Color32) {
    painter.circle_stroke(centre, radius, Stroke::new(width + 2.0, Color32::from_black_alpha((colour.a() as f32 * 0.6) as u8)));
    painter.circle_stroke(centre, radius, Stroke::new(width, colour));
}

/// A soft glow: `colour` in the middle fading out to nothing at `radius`.
fn glow(painter: &egui::Painter, centre: Pos2, radius: f32, colour: Color32) {
    const STEPS: u32 = 24;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    for k in 0..=STEPS {
        let a = k as f32 / STEPS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(centre + EVec2::angled(a) * radius, Color32::TRANSPARENT);
        if k > 0 {
            mesh.add_triangle(0, k, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// How each of a map's features shades its picture: for each of its feature names, how much of the
/// ground's light it leaves (a tree more than a rock) and its footprint (cells); none for what is
/// marked otherwise (metal deposits, vents) or what the game does not know.
type ShadeKinds = Vec<Option<(f32, (u32, u32))>>;

fn shade_kinds(map: &ta_formats::tnt::TntMap, data: &ta_data::GameData) -> ShadeKinds {
    map.feature_names
        .iter()
        .map(|name| {
            let def = &data.features[data.feature_id(name)?];
            (!def.is_metal_deposit() && !def.geothermal && def.footprint_x > 0).then(|| (if def.flamable { 0.5 } else { 0.72 }, (def.footprint_x, def.footprint_z.max(1))))
        })
        .collect()
}

/// The trees and rocks the map was made with, as shades on its picture (TA draws them over the
/// ground, not in its art): as the map has them, not as they stand now, so that a tree burnt or
/// taken apart out of sight is never told by the picture.
fn ground_shades(map: &ta_formats::tnt::TntMap, kinds: &ShadeKinds) -> Vec<ta_render::map_preview::Shade> {
    let cell = ta_formats::tnt::CELL_SIZE as f32;
    map.features
        .iter()
        .enumerate()
        .filter_map(|(i, &f)| {
            let (light, (w, h)) = kinds.get(f as usize).copied().flatten()?;
            let origin = ((i as u32 % map.width) as f32, (i as u32 / map.width) as f32);
            let at = [(origin.0 + w as f32 / 2.0) * cell, (origin.1 + h as f32 / 2.0) * cell];
            Some(ta_render::map_preview::Shade { at, radius: w.max(h) as f32 * cell * 0.6, light })
        })
        .collect()
}

/// The map's picture: which map (its name and size) and at how many pixels along its longer
/// side, the ground it shows (world pixels from the map's top left), the drawing of it on its way,
/// and when the first came (the interface's clock: it fades in from then).
struct Picture {
    map: MapKey,
    pixels: u32,
    texture: Option<egui::TextureHandle>,
    shown: f64,
    area: (f32, f32),
    drawing: Option<std::sync::mpsc::Receiver<ta_render::map_preview::MapPicture>>,
}

impl Minimap {
    /// The map's picture for showing `pixels` along its longer side: its texture, the ground it
    /// shows and how far it has faded in; none until the first drawing of a map comes (TA's own
    /// minimap, a few hundred pixels blown up, no longer stands in for it).
    fn texture(&mut self, ctx: &egui::Context, game: &Game, pixels: u32, now: f64) -> Option<(egui::TextureId, (f32, f32), f32)> {
        let map = (game.setup.map.clone(), game.map.width, game.map.height, game.map.tiles.len());
        if self.picture.as_ref().is_none_or(|p| p.map != map) {
            // A new map: nothing of the last one's.
            self.nuclear_tracks = NuclearTracks::default();
            self.view.reset();
            (self.detail, self.drawing, self.metal, self.drag) = (None, None, None, None);
            self.features = (0, 0, Vec::new());
            self.kinds.clear();
            self.picture = Some(Picture { map, pixels: 0, texture: None, shown: now, area: (game.map.width_px() as f32, game.map.height_px() as f32), drawing: None });
        }
        let picture = self.picture.as_mut()?;
        // Shown at another size (or not drawn yet): drawn afresh, the picture as it is meanwhile.
        if picture.pixels != pixels {
            picture.pixels = pixels;
            let (send, drawing) = std::sync::mpsc::channel();
            let (art, palette, repaint) = (game.map.clone(), game.sim.data.palette.clone(), ctx.clone());
            let kinds = shade_kinds(&game.map, &game.sim.data);
            rayon::spawn(move || {
                let mut p = ta_render::map_preview::render_whole(&art, &palette, pixels);
                ta_render::map_preview::lay(&mut p, &ground_shades(&art, &kinds));
                if send.send(p).is_ok() {
                    repaint.request_repaint();
                }
            });
            picture.drawing = Some(drawing);
        }
        if let Some(p) = picture.drawing.as_ref().and_then(|d| d.try_recv().ok()) {
            let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
            match &mut picture.texture {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => {
                    picture.texture = Some(ctx.load_texture("minimap", image, egui::TextureOptions::LINEAR));
                    picture.shown = now;
                }
            }
            picture.area = p.area;
            picture.drawing = None;
        }
        let fade = ((now - picture.shown) / FADE_IN).clamp(0.0, 1.0) as f32;
        if fade < 1.0 {
            ctx.request_repaint();
        }
        picture.texture.as_ref().map(|t| (t.id(), picture.area, fade))
    }

    /// The fog's picture in this interface (`sight`: with the SIGHT layer's): its texture, the
    /// layer's, and the picture. None where nothing is fogged.
    fn fog(&mut self, ctx: &egui::Context, game: &Game, sight: bool) -> Option<(egui::TextureId, Option<egui::TextureId>, Arc<fog::FogPicture>)> {
        let Some(picture) = fog::picture(game) else {
            self.fog = None;
            return None;
        };
        let options = egui::TextureOptions::LINEAR;
        match &mut self.fog {
            Some(f) if Arc::ptr_eq(&f.picture, &picture) => {}
            Some(f) => {
                f.texture.set(picture.image.clone(), options);
                f.picture = picture.clone();
            }
            None => self.fog = Some(FogTexture { texture: ctx.load_texture("minimap-fog", picture.image.clone(), options), picture: picture.clone(), sensed: None }),
        }
        let f = self.fog.as_mut()?;
        let sensed = if sight {
            match &mut f.sensed {
                Some((of, _)) if Arc::ptr_eq(of, &picture) => {}
                Some((of, texture)) => {
                    texture.set(picture.sensed.clone(), options);
                    *of = picture.clone();
                }
                None => f.sensed = Some((picture.clone(), ctx.load_texture("minimap-sensed", picture.sensed.clone(), options))),
            }
            f.sensed.as_ref().map(|(_, t)| t.id())
        } else {
            None
        };
        Some((f.texture.id(), sensed, picture))
    }

    /// The ground's metal as the METAL layer shows it (the battlefield's F4): a texel a cell.
    fn metal(&mut self, ctx: &egui::Context, game: &Game) -> Option<egui::TextureId> {
        let map = self.picture.as_ref()?.map.clone();
        if self.metal.as_ref().is_none_or(|(of, _)| *of != map) {
            let (w, h) = (game.sim.world.width as usize, game.sim.world.height as usize);
            let rgba = crate::overlay::metal(&game.sim);
            if rgba.len() != w * h * 4 {
                return None;
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            self.metal = Some((map, ctx.load_texture("minimap-metal", image, egui::TextureOptions::LINEAR)));
        }
        self.metal.as_ref().map(|(_, t)| t.id())
    }

    /// The companion's view zoomed in: the ground in view drawn sharp, asked for once the view has
    /// kept still a moment (`window`, world pixels; `pixels` across on the screen). The picture, and
    /// the ground it shows, when there is one.
    fn sharp(&mut self, ctx: &egui::Context, game: &Game, window: (Vec2, Vec2), pixels: f32, now: f64) -> Option<(egui::TextureId, Rect)> {
        if self.view.whole() {
            (self.detail, self.drawing) = (None, None);
            return None;
        }
        if let Some(p) = self.drawing.as_ref().and_then(|d| d.try_recv().ok()) {
            self.drawing = None;
            let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
            let area = Rect::from_min_size(pos2(p.origin.0, p.origin.1), EVec2::new(p.area.0, p.area.1));
            let density = p.width as f32 / p.area.0.max(1.0);
            match &mut self.detail {
                Some((detail, d)) => {
                    detail.texture.set(image, egui::TextureOptions::LINEAR);
                    (detail.area, *d) = (area, density);
                }
                None => self.detail = Some((view::Detail { texture: ctx.load_texture("minimap-detail", image, egui::TextureOptions::LINEAR), area }, density)),
            }
        }
        // (As sharp as the screen shows it, or the art has it, as far as a picture of it may be.)
        let map = Vec2::new(game.map.width_px() as f32, game.map.height_px() as f32);
        let needed = view::density(window, pixels, map);
        let sharp = self.detail.as_ref().is_some_and(|(d, density)| view::covers(d.area, window) && *density >= needed * 0.8);
        if !sharp && self.drawing.is_none() && now - self.moved >= SETTLE {
            let (area, across) = view::wanted(window, pixels, map);
            let (send, drawing) = std::sync::mpsc::channel();
            let (art, palette, repaint) = (game.map.clone(), game.sim.data.palette.clone(), ctx.clone());
            let kinds = shade_kinds(&game.map, &game.sim.data);
            let bounds = [area.min.x, area.min.y, area.max.x, area.max.y];
            rayon::spawn(move || {
                let mut p = ta_render::map_preview::render_area(&art, &palette, bounds, across);
                ta_render::map_preview::lay(&mut p, &ground_shades(&art, &kinds));
                if send.send(p).is_ok() {
                    repaint.request_repaint();
                }
            });
            self.drawing = Some(drawing);
        }
        if !sharp {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.detail.as_ref().map(|(d, _)| (d.texture.id(), d.area))
    }

    /// The map's metal deposits, geothermal vents and wrecks (indices into the features, and the
    /// mark of each): found again every second or so, and whenever features come or go.
    fn known_features(&mut self, game: &Game) -> &[(usize, Sprite)] {
        let sim = &game.sim;
        let (tick, count, _) = &self.features;
        if *count != sim.features.len() || sim.tick < *tick || sim.tick >= tick + 30 || (*tick == 0 && *count == 0) {
            let found = sim
                .features
                .iter()
                .enumerate()
                .filter(|(_, f)| f.alive)
                .filter_map(|(i, f)| {
                    let def = &sim.data.features[f.def];
                    if def.is_metal_deposit() {
                        Some((i, Sprite::Metal))
                    } else if def.geothermal {
                        Some((i, Sprite::Icon(IconShape::Ring)))
                    } else if sim.is_wreckage(f.def) {
                        Some((i, Sprite::Wreck))
                    } else {
                        None
                    }
                })
                .collect();
            self.features = (sim.tick, sim.features.len(), found);
        }
        &self.features.2
    }

    /// Whether the companion's map is zoomed in.
    pub fn zoomed(&self) -> bool {
        !self.view.whole()
    }

    /// The companion's map back to the whole map.
    pub fn whole_map(&mut self) {
        self.view.reset();
    }

    /// Draws the minimap `width` wide, or narrower to keep within `max_height` (a tall map, a
    /// short window), centred in the width, as `style` has it, and handles what is done on it.
    /// Returns where it is.
    pub fn draw(&mut self, ui: &mut egui::Ui, game: &mut Game, camera: &mut Camera, width: f32, max_height: f32, style: MapStyle) -> egui::Rect {
        let companion = matches!(style, MapStyle::Companion { .. });
        let watching = style == MapStyle::Companion { watching: true };
        let map_px = Vec2::new(game.map.width_px() as f32, game.map.height_px() as f32);
        let aspect = map_px.y / map_px.x.max(1.0);
        let fit = (max_height / (width * aspect)).min(1.0);
        let size = EVec2::new(width * fit, width * aspect * fit).round();
        let (outer, _) = ui.allocate_exact_size(EVec2::new(width, size.y), Sense::hover());
        let rect = egui::Rect::from_center_size(outer.center(), size);
        let response = ui.interact(rect, ui.id().with("minimap"), Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let now = ui.input(|i| i.time);
        // The companion's view: the wheel zooms on the pointer, the middle button drags it about, a
        // double click goes back to the whole map. (Before anything is placed: this frame shows it.)
        if companion {
            self.steer(ui, &response, rect, map_px, now);
        }
        let (win_min, win_size) = if companion { self.view.window(map_px) } else { (Vec2::ZERO, map_px) };
        let scale = Vec2::new(rect.width() / win_size.x.max(1.0), rect.height() / win_size.y.max(1.0));
        let to_screen = |x: f32, z: f32| Pos2::new(rect.min.x + (x - win_min.x) * scale.x, rect.min.y + (z - win_min.y) * scale.y);
        let to_world = |p: Pos2| Vec2::new(win_min.x + (p.x - rect.min.x) / scale.x, win_min.y + (p.y - rect.min.y) / scale.y);
        // (Points a world pixel is, across.)
        let unit = scale.x;
        let painter = ui.painter_at(rect);
        // The ground: dark until its picture comes, which fades in; zoomed in, what is in view drawn
        // sharp over it.
        painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 19, 20));
        let pixels = ((rect.width().max(rect.height()) * ppp / 4.0).round() as u32 * 4).max(16);
        if let Some((tex, (aw, ah), fade)) = self.texture(&ctx, game, pixels, now) {
            let uv = Rect::from_min_max(pos2(win_min.x / aw, win_min.y / ah), pos2((win_min.x + win_size.x) / aw, (win_min.y + win_size.y) / ah));
            painter.image(tex, rect, uv, Color32::WHITE.gamma_multiply(fade));
        }
        if companion && let Some((tex, area)) = self.sharp(&ctx, game, (win_min, win_size), rect.width() * ppp, now) {
            let shown = Rect::from_min_max(to_screen(area.min.x, area.min.y), to_screen(area.max.x, area.max.y));
            painter.image(tex, shown, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        if companion && self.layers.metal && let Some(tex) = self.metal(&ctx, game) {
            let cells = Vec2::new(game.sim.world.width as f32, game.sim.world.height as f32) * 16.0;
            painter.image(tex, rect, Rect::from_min_max(pos2(win_min.x / cells.x, win_min.y / cells.y), pos2((win_min.x + win_size.x) / cells.x, (win_min.y + win_size.y) / cells.y)), Color32::WHITE);
        }
        let fog = self.fog(&ctx, game, companion && self.layers.sight);
        if let Some((tex, sensed, picture)) = &fog {
            // (The vision grid covers whole 32 px cells, slightly past the map edge.)
            let e = picture.extent;
            let uv = Rect::from_min_max(pos2(win_min.x / e.x, win_min.y / e.y), pos2((win_min.x + win_size.x) / e.x, (win_min.y + win_size.y) / e.y));
            painter.image(*tex, rect, uv, Color32::WHITE);
            if let Some(sensed) = sensed {
                painter.image(*sensed, rect, uv, Color32::WHITE);
            }
        }
        let viewer = game.viewer();
        let slot = viewer.map(|v| game.sim.vision_slot(v));
        let flags_at = |x: f32, z: f32| slot.filter(|_| game.sim.los_enabled).map_or(u8::MAX, |s| game.sim.vision.flags_at(s, ta_sim::FxVec3::new(Fx::from_f32(x), Fx::ZERO, Fx::from_f32(z))));
        if companion {
            // The reach of radar and sonar, outlined (dark under the colour, to read on any
            // ground).
            if let Some((_, _, picture)) = &fog {
                for (lines, colour) in [(&picture.radar, crate::hud::ranges::Reach::Radar.colour()), (&picture.sonar, crate::hud::ranges::Reach::Sonar.colour())] {
                    for run in lines {
                        let points: Vec<Pos2> = run.iter().map(|p| to_screen(p.x, p.y)).collect();
                        painter.add(Shape::line(points.clone(), Stroke::new(3.2, Color32::from_black_alpha(110))));
                        painter.add(Shape::line(points, Stroke::new(1.4, colour.gamma_multiply(0.85))));
                    }
                }
            }
            // What the viewer knows of the ground: metal deposits, vents and wrecks where it has
            // been explored (as the battlefield shows them), and the enemy's buildings
            // remembered where they were last seen, out of sight.
            let mut known = Mesh::with_texture(marks::atlas(&ctx).id());
            let boost = self.mark_boost();
            for &(index, sprite) in self.known_features(game) {
                let Some(f) = game.sim.features.get(index).filter(|f| f.alive) else { continue };
                let p = f.pos.to_f32();
                let s = to_screen(p[0], p[2]);
                if !rect.expand(8.0).contains(s) || flags_at(p[0], p[2]) & ta_sim::vision::EXPLORED == 0 {
                    continue;
                }
                let (size, tint) = match sprite {
                    Sprite::Metal => (6.5, Color32::from_rgb(196, 208, 222)),
                    Sprite::Wreck => (5.5, Color32::from_rgb(150, 132, 112)),
                    _ => (6.0, Color32::from_rgb(255, 150, 60)),
                };
                marks::add(&mut known, s, sprite, size * boost, tint, ppp);
            }
            for r in game.memory.ghosts() {
                let s = to_screen(r.pos.x, r.pos.z);
                if !rect.expand(16.0).contains(s) || flags_at(r.pos.x, r.pos.z) & ta_sim::vision::LOS != 0 {
                    continue;
                }
                let size = (r.radius * 2.0 * unit).max(7.0 * boost);
                marks::add(&mut known, s, Sprite::Remembered, size, team_color(r.color as u8).gamma_multiply(0.8), ppp);
            }
            painter.add(Shape::mesh(known));
        }

        // The units: one pass over them all, each marked as the viewer knows it (`marks::mark`),
        // one mark of a kind and colour to a point of the map (in an army the rest would only cover
        // it: twenty thousand shapes a frame otherwise). On the companion's map, and noted as they
        // go: what the pointer is over, the Commanders' health, our idle units, the units seen
        // firing, our buildings' ranges.
        let all = viewer.is_none();
        let owner_on_radar = !game.team_markers;
        self.selected.clear();
        self.selected.extend(game.selection.iter().copied());
        self.idle.clear();
        if companion && !watching {
            self.idle.extend(game.idle_builders());
            self.idle.extend(game.idle_factories());
        }
        self.firing.clear();
        let tick = game.sim.tick;
        let find_fights = companion && (tick >= self.fights.0 + FIGHTS_EVERY || tick < self.fights.0 || self.fights.0 == 0);
        let atlas = marks::atlas(&ctx).id();
        let pointer = response.hover_pos();
        let mut hovered: Option<(f32, Hovered)> = None;
        let mut commanders: Vec<(Pos2, f32, f32)> = Vec::new();
        let mut pulses: Vec<(Pos2, f32)> = Vec::new();
        let mut ranged: Vec<UnitId> = Vec::new();
        let mut ownership = crate::team_markers::Clusters::new(EVec2::new(36.0, 26.0));
        let (cols, rows) = (rect.width().ceil().max(1.0) as usize + 1, rect.height().ceil().max(1.0) as usize + 1);
        self.laid.begin(cols, rows);
        self.ringed.begin(cols, rows);
        let boost = self.mark_boost();
        let me = game.hud_player();
        let in_view = rect.expand(12.0);
        // (Each player's colour, and each type's mark, once, not once a unit.)
        let colours: Vec<(u8, Color32)> = game.sim.players.iter().map(|pl| (pl.color, team_color(pl.color))).collect();
        self.kinds.resize(game.sim.types.types.len(), None);
        let Minimap { laid, ringed, kinds, meshes, selected, idle, firing, layers: shown, .. } = self;
        // (Last draw's meshes, emptied: the interface has let go of them by now, so that their
        // room is filled again rather than made anew.)
        let layers = meshes.each_mut().map(|mesh| {
            let mesh = Arc::make_mut(mesh);
            mesh.vertices.clear();
            mesh.indices.clear();
            mesh.texture_id = atlas;
            mesh
        });
        let point = |s: Pos2| (((s.x - rect.min.x).max(0.0) as usize), ((s.y - rect.min.y).max(0.0) as usize));
        for u in game.sim.units() {
            if u.dead || u.carried_by.is_some() {
                continue;
            }
            let seen = game.seen(u);
            let mark = marks::mark(seen, all, owner_on_radar);
            if mark == Mark::None {
                continue;
            }
            let p = u.pos.to_f32();
            if find_fights && seen == Seen::Visible && u.weapons.iter().any(|w| w.target.is_some()) {
                firing.push(Vec3::from_array(p));
            }
            let s = to_screen(p[0], p[2]);
            // (Our defences and sensors for the RANGES layer, gathered before a mark out of view is
            // left out: one standing beyond the view may reach over the ground in it.)
            if companion && shown.ranges && u.owner == me && u.is_complete() && ranged.len() < 1000 {
                let t = game.sim.unit_type(u);
                if kinds[u.type_id].get_or_insert_with(|| Kind::of(t)).building {
                    ranged.push(u.id);
                }
            }
            if !in_view.contains(s) {
                continue;
            }
            let (colour_index, colour) = colours.get(u.owner as usize).copied().unwrap_or_else(|| (0, team_color(0)));
            let (sprite, size, layer, tint) = match mark {
                Mark::Contact { owner } => {
                    // Radar reports a contact, not an identified unit type (nor, with the team
                    // markers, a player).
                    let tint = if owner { colour } else { Color32::WHITE };
                    (Sprite::Contact, if companion { 9.0 * boost } else { 5.0 }, 4, tint)
                }
                _ => {
                    let t = game.sim.unit_type(u);
                    let kind = *kinds[u.type_id].get_or_insert_with(|| Kind::of(t));
                    let tint = if u.is_complete() { colour } else { colour.gamma_multiply(0.55) };
                    if companion {
                        // (As large as the unit is on the map, zoomed in, up to a size.)
                        let size = (kind.icon * ICON_SCALE * boost).max((t.radius.to_f32() * 2.0 * unit * 1.1).min(28.0));
                        if kind.commander && game.may_inspect(u.owner) {
                            commanders.push((s, size, (u.health / u.max_health(t)).to_f32().clamp(0.0, 1.0)));
                        }
                        if !idle.is_empty() && idle.contains(&u.id) {
                            pulses.push((s, size));
                        }
                        (Sprite::Icon(kind.shape), size, kind.layer, tint)
                    } else {
                        // (The battle's: dots, and buildings as squares, their size on the map's.)
                        let r = (t.radius.to_f32() * unit).clamp(1.2, 4.0);
                        (Sprite::Icon(if kind.building { IconShape::Square } else { IconShape::Circle }), r * 2.5, if kind.building { 0 } else { 1 }, tint)
                    }
                }
            };
            if let (Some(at), true) = (pointer, companion) {
                let d = at.distance(s);
                if d <= size / 2.0 + 3.0 && hovered.as_ref().is_none_or(|(best, _)| d < *best) {
                    hovered = Some((d, Hovered { unit: u.id, mark, at: s }));
                }
            }
            if mark == Mark::Unit && game.team_markers && let Some(marker) = crate::team_markers::identified(game, u.owner, seen) {
                ownership.push(s, marker);
            }
            // (A mark's key: its shape, its owner's colour, whether it is finished; the other
            // sprites, one past the icons' shapes.)
            let shape = match sprite {
                Sprite::Icon(shape) => shape as u16,
                _ => IconShape::ALL.len() as u16,
            };
            let (x, y) = point(s);
            if laid.first(x, y, (shape << 9) | (u16::from(colour_index) << 1) | u16::from(tint.a() == 255)) {
                marks::add(layers[layer], s, sprite, size, tint, ppp);
            }
            if !selected.is_empty() && selected.contains(&u.id) && ringed.first(x, y, 1) {
                marks::add(layers[RINGS], s, Sprite::Icon(IconShape::Ring), size + if companion { 4.5 } else { 3.0 }, Color32::WHITE, ppp);
            }
        }
        self.hovered = hovered.map(|(_, h)| h);
        self.pointer_over = companion && response.contains_pointer();
        if find_fights {
            self.fights = (tick, crate::game::fights_of(self.firing.drain(..)));
        } else if !companion {
            self.fights.1.clear();
        }

        if companion {
            // Our defences' and sensors' reach (the RANGES layer): faint discs and their rims, in the
            // ranges' colours (a weapon's red).
            for id in ranged {
                let Some(u) = game.sim.unit(id) else { continue };
                let t = game.sim.unit_type(u);
                let p = u.pos.to_f32();
                let centre = to_screen(p[0], p[2]);
                let weapon = crate::hud::ranges::weapon_reach(t, Some(u), &game.sim.weapon_types);
                let mut reaches: Vec<(f32, Color32)> = crate::hud::ranges::display_ranges(t, Some(u), &game.sim.weapon_types).into_iter().filter(|r| r.reach != crate::hud::ranges::Reach::Sight).map(|r| (r.radius, r.reach.colour())).collect();
                if weapon > 0.0 {
                    reaches.push((weapon, Color32::from_rgb(255, 90, 70)));
                }
                for (radius, colour) in reaches {
                    let r = radius * unit;
                    if !reaches_view(centre, r, rect) {
                        continue;
                    }
                    painter.circle_filled(centre, r, crate::hud::ranges::tint(colour, 0.05));
                    painter.circle_stroke(centre, r, Stroke::new(1.0, crate::hud::ranges::tint(colour, 0.6)));
                }
            }
            // The selection's orders: a line through each of its queued points, coloured as the
            // battlefield colours them.
            if !watching {
                self.routes(&painter, game, &to_screen);
            }
            // Fights in sight: a glow where units fire, the busiest brightest.
            let pulse = (now * 1.6).sin() as f32 * 0.5 + 0.5;
            for f in self.fights.1.iter().filter(|f| f.firing >= 2).take(6) {
                let c = to_screen(f.at.x, f.at.z);
                let r = (f.spread * 0.5 * unit).clamp(9.0, 70.0) * (1.0 + 0.06 * pulse);
                let strength = (f.firing as f32 / 12.0).clamp(0.35, 1.0);
                glow(&painter, c, r, FIGHT_ORANGE.gamma_multiply(0.42 * strength));
                painter.circle_stroke(c, r * 0.72, Stroke::new(1.0, FIGHT_ORANGE.gamma_multiply(0.35 + 0.3 * pulse)));
            }
        }
        for mesh in &self.meshes {
            painter.add(Shape::Mesh(mesh.clone()));
        }
        if companion {
            // Our idle constructors and factories: an amber ring running out from each.
            let beat = (now * 1.2).fract() as f32;
            for &(s, size) in pulses.iter().take(64) {
                let r = size / 2.0 + 2.0 + beat * 6.0;
                edged_ring(&painter, s, r, 1.5, crate::theme::caution().gamma_multiply(1.0 - beat));
            }
            // The Commanders: a ring of their health round them, from the top, clockwise.
            for &(s, size, health) in &commanders {
                let r = size / 2.0 + 4.0;
                painter.circle_stroke(s, r, Stroke::new(4.2, Color32::from_black_alpha(170)));
                let points: Vec<Pos2> = (0..=40).map(|k| s + EVec2::angled(-std::f32::consts::FRAC_PI_2 + k as f32 / 40.0 * health * std::f32::consts::TAU) * r).collect();
                painter.add(Shape::line(points, Stroke::new(2.2, crate::hud_skin::health_color(health))));
            }
            if !pulses.is_empty() {
                ctx.request_repaint();
            }
        }
        ownership.paint(&painter, 10.0, EVec2::new(0.0, -9.0));
        // The mark under the pointer that an order given here would aim at (an enemy the selection
        // would attack, or the armed command's unit): ringed and crossed in the order's colour,
        // and the cursor says the order over the minimap as over the battlefield
        // (`Game::cursor_kind`). (A unit's mark within a few of the minimap's points is the one
        // aimed at, as a click takes it.)
        let reach = 5.0 / unit.max(1e-6);
        game.minimap_aim = response.hover_pos().filter(|_| !game.selection.is_empty() && !watching).and_then(|p| game.minimap_target(to_world(p), reach));
        if let Some((id, cursor)) = game.minimap_aim
            && let Some(u) = game.sim.unit(id)
        {
            let p = u.pos.to_f32();
            let s = to_screen(p[0], p[2]);
            let mark = (game.sim.unit_type(u).radius.to_f32() * unit).clamp(1.2, 4.0);
            let colour = aim_colour(cursor);
            let dark = Stroke::new(3.4, Color32::from_black_alpha(190));
            // The mark itself lit in the order's colour, and a ring round it with four ticks
            // pointing in: wide enough to stand clear of TA's cursor, which stands on the mark.
            painter.circle_filled(s, mark + 1.0, Color32::from_black_alpha(190));
            painter.circle_filled(s, mark, colour);
            let r = if game.ta_cursors { AIM_CLEAR * game.cursor_scale.clamp(1.0, 2.5) } else { mark + 4.0 };
            painter.circle_stroke(s, r, dark);
            painter.circle_stroke(s, r, Stroke::new(1.6, colour));
            for d in [EVec2::X, -EVec2::X, EVec2::Y, -EVec2::Y] {
                let tick = [s + d * (r + 4.0), s + d * (r - 2.5)];
                painter.line_segment(tick, dark);
                painter.line_segment(tick, Stroke::new(1.6, colour));
            }
        }
        // Recent attacks on our units (red) and an ally's (their colour): rings running out from
        // the place for a few seconds, edged dark; on the companion's map the last place ours were
        // attacked stays marked for a minute, fading.
        let clock = game.sim.tick as f32 / 30.0;
        let (base, spread, width) = if companion { (5.0, 20.0, 2.4) } else { (3.0, 11.0, 1.8) };
        for &(p, t, who) in &game.attacks {
            let age = clock - t;
            if !(0.0..4.0).contains(&age) {
                continue;
            }
            let s = to_screen(p.x, p.z);
            let fade = 1.0 - age / 4.0;
            let colour = who.and_then(|w| game.sim.players.get(w as usize)).map_or(ATTACK_RED, |q| team_color(q.color));
            for k in 0..2 {
                let pulse = (age * 1.5 + k as f32 * 0.5).fract();
                edged_ring(&painter, s, base + pulse * spread, width, colour.gamma_multiply(fade * (1.0 - pulse * 0.6)));
            }
        }
        if companion && let Some(&(p, t, _)) = game.attacks.iter().rev().find(|(_, _, who)| who.is_none()) {
            let age = clock - t;
            if (0.0..LAST_ATTACK).contains(&age) {
                let s = to_screen(p.x, p.z);
                let fade = if age < 4.0 { 1.0 } else { 1.0 - 0.6 * (age - 4.0) / (LAST_ATTACK - 4.0) };
                let colour = ATTACK_RED.gamma_multiply(fade);
                edged_ring(&painter, s, 6.0, 1.8, colour);
                for d in [EVec2::X, -EVec2::X, EVec2::Y, -EVec2::Y] {
                    let tick = [s + d * 3.0, s + d * 10.0];
                    painter.line_segment(tick, Stroke::new(3.6, Color32::from_black_alpha((150.0 * fade) as u8)));
                    painter.line_segment(tick, Stroke::new(1.8, colour));
                }
            }
        }
        // Team signals: bright expanding rings in the meaning's colour.
        for ping in &game.pings {
            let age = ping.age(clock);
            if !(0.0..1.0).contains(&age) {
                continue;
            }
            let s = to_screen(ping.at.x, ping.at.z);
            let pulse = ((clock - ping.time) * 1.5).fract();
            let a = ((1.0 - age) * 255.0) as u8;
            painter.circle_stroke(s, 3.0 + pulse * 12.0, Stroke::new(2.0, crate::signals::colour(ping.kind, a)));
            painter.circle_filled(s, 2.5, crate::signals::colour(ping.kind, a));
        }
        // A computer player's marks for its maker, with `TA_AI_DEBUG=1`.
        crate::hud::ai_marks::draw_on_minimap(&painter, game, &to_screen, unit);
        let primary_modifiers = ta_ui::widgets::click_modifiers(&response, egui::PointerButton::Primary);
        let targeted = game.command_mode.is_some() && game.can_order() && !watching;
        // Alt+click pings when no armed order owns the click, as on the battlefield.
        if response.clicked() && primary_modifiers.alt && !targeted && let Some(pos) = response.interact_pointer_pos() {
            let w = to_world(pos);
            let y = game.sim.world.height_at(ta_sim::Fx::from_f32(w.x), ta_sim::Fx::from_f32(w.y)).to_f32();
            game.ping(glam::Vec3::new(w.x, y, w.y));
        }
        // Mission objective areas.
        for (x, z, r) in game.objective_areas() {
            let s = to_screen(x, z);
            let rr = (r * unit).max(3.0);
            painter.circle_stroke(s, rr, Stroke::new(1.5, Color32::from_rgb(120, 255, 140)));
            painter.circle_stroke(s, rr + 3.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 255, 140, 120)));
        }
        // What the selected sensors, and one being placed, reach: their discs and rims in the sight
        // overlay's colours, so that a radar's whole coverage shows at a glance (the battlefield
        // shows only the part in view). With TA's +showranges and Shift held, every range of the
        // selected units and of the unit pointed at: the weapons', a constructor's and sight
        // ringed only.
        for held in crate::hud::ranges::collect(game, game.alpha(), None) {
            use crate::hud::ranges::{Power, Reach};
            let centre = to_screen(held.at.x, held.at.z);
            let dim = if held.power == Power::On { 1.0 } else { 0.4 };
            for range in held.ranges(game) {
                let ringed = matches!(range.reach, Reach::Sight | Reach::Weapon(_) | Reach::Build);
                if ringed && !held.full {
                    continue;
                }
                let (colour, radius) = (range.reach.colour(), range.radius * unit);
                let dim = if ringed { 1.0 } else { dim };
                if !ringed {
                    painter.circle_filled(centre, radius, crate::hud::ranges::tint(colour, 0.06 * dim));
                }
                painter.circle_stroke(centre, radius, Stroke::new(1.0, crate::hud::ranges::tint(colour, 0.9 * dim)));
            }
        }
        // Nuclear radar contacts and their observed flight paths, above coverage shading: the
        // trail fading out behind, the head pulsing; for their own side, the way ahead dashed
        // to where they come down, the blast's reach there and the time left. Interceptor
        // missiles and ordinary rockets do not receive nuclear markers.
        let alpha = game.alpha();
        let radar_reveal = game.view_cheats.reveal == crate::chat::Reveal::Radar && !game.spectator;
        let sim = &game.sim;
        let sightings = sim.projectiles.iter().filter(|p| {
            let w = sim.weapon_types.get(p.weapon);
            !p.dead && w.nuclear_launch()
                && viewer.is_none_or(|viewer| sim.projectile_seen_by(p, viewer) != ta_sim::Seen::Hidden || radar_reveal)
        }).map(|p| {
            let before = p.prev_pos.to_f32();
            let now = p.pos.to_f32();
            let bound = crate::game::nuclear::destination_shown(sim, viewer, p).then(|| {
                let to = p.target_pos.to_f32();
                Bound { at: [to[0], to[2]], radius: sim.weapon_types.get(p.weapon).aoe_radius.to_f32(), seconds: crate::game::nuclear::time_to_impact(sim, p) }
            });
            Sighting { id: p.id, at: [before[0] + (now[0] - before[0]) * alpha, before[2] + (now[2] - before[2]) * alpha], bound }
        });
        let flying = |id: u32| sim.projectiles.iter().any(|p| p.id == id && !p.dead);
        self.nuclear_tracks.update(sim.tick, (viewer, radar_reveal), sightings, |id| !flying(id));
        let pulse = ((sim.tick as f32 + alpha) / 30.0 * 1.5).fract();
        for path in self.nuclear_tracks.paths.values() {
            let head = to_screen(path.current[0], path.current[1]);
            if let Some(b) = path.bound {
                let at = to_screen(b.at[0], b.at[1]);
                dashed(&painter, head, at, Stroke::new(1.0, NUCLEAR_YELLOW.gamma_multiply(0.6)));
                let r = (b.radius * unit).max(3.5);
                painter.circle_stroke(at, r, Stroke::new(2.8, Color32::from_black_alpha(160)));
                painter.circle_stroke(at, r, Stroke::new(1.3, IMPACT_RED));
                for d in [EVec2::X, EVec2::Y] {
                    painter.line_segment([at - d * 2.5, at + d * 2.5], Stroke::new(1.2, IMPACT_RED));
                }
                let text = crate::hud::duration(b.seconds.max(0.0));
                let font = egui::FontId::proportional(11.0);
                let place = at - EVec2::new(0.0, r + 2.0);
                painter.text(place + EVec2::new(1.0, 1.0), egui::Align2::CENTER_BOTTOM, &text, font.clone(), Color32::BLACK);
                painter.text(place, egui::Align2::CENTER_BOTTOM, &text, font, IMPACT_RED);
            }
            // The trail seen, each stretch fading as it ages, and on to where it is now.
            let mut points: Vec<(Pos2, f32)> = path.points.iter().map(|&(p, t)| (to_screen(p[0], p[1]), sim.tick.saturating_sub(t) as f32 / 30.0)).collect();
            points.push((head, 0.0));
            // (Its dark edge under the whole of it first: drawn stretch by stretch, each stretch's
            // edge notched the line before it.)
            let fades: Vec<f32> = points.iter().map(|&(_, age)| (1.0 - age / TRAIL_SECONDS).clamp(0.0, 1.0)).collect();
            for (pair, fade) in points.windows(2).zip(&fades) {
                painter.line_segment([pair[0].0, pair[1].0], Stroke::new(3.4, Color32::from_black_alpha((170.0 * fade) as u8)));
            }
            for (pair, fade) in points.windows(2).zip(&fades) {
                painter.line_segment([pair[0].0, pair[1].0], Stroke::new(1.6, NUCLEAR_YELLOW.gamma_multiply(*fade)));
            }
            // Its head: a ring running out from it, and the trefoil.
            painter.circle_stroke(head, 5.5 + pulse * 6.0, Stroke::new(1.3, NUCLEAR_YELLOW.gamma_multiply(1.0 - pulse)));
            nuclear_symbol(&painter, head, 5.0);
        }
        // Where a missile tracked to its end ended: a flash running out.
        for &(at, t) in &self.nuclear_tracks.endings {
            let age = (sim.tick.saturating_sub(t) as f32 / 30.0 / ENDING_SECONDS).clamp(0.0, 1.0);
            let s = to_screen(at[0], at[1]);
            painter.circle_stroke(s, 3.0 + age * 11.0, Stroke::new(2.0, Color32::WHITE.gamma_multiply(1.0 - age)));
            painter.circle_filled(s, 3.5 * (1.0 - age), NUCLEAR_YELLOW.gamma_multiply(1.0 - age));
        }
        // Camera footprint: where the screen corners hit the ground (edged dark on the companion's
        // map, so that it reads over pale ground).
        let corners = [Vec2::ZERO, Vec2::new(camera.viewport.x, 0.0), camera.viewport, Vec2::new(0.0, camera.viewport.y)];
        let pts: Vec<Pos2> = corners
            .iter()
            .map(|&c| {
                let (o, d) = camera.screen_ray(c);
                let t = if d.y.abs() > 1e-4 { ((camera.focus.y - o.y) / d.y).clamp(0.0, 1e6) } else { 1e6 };
                let g = o + d * t;
                to_screen(g.x.clamp(-map_px.x, map_px.x * 2.0), g.z.clamp(-map_px.y, map_px.y * 2.0))
            })
            .collect();
        if companion {
            painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(3.4, Color32::from_black_alpha(120))));
        }
        painter.add(egui::Shape::closed_line(pts, Stroke::new(if companion { 1.6 } else { 1.2 }, Color32::from_rgba_unmultiplied(255, 255, 255, 200))));
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, crate::theme::pal().line_hi), egui::StrokeKind::Outside);

        // Which button looks there and which orders the selection there, by the order button
        // (`buttons::take`): with right-button orders the left button looks and the right one
        // orders, an armed command taking either; with left-button orders (TA's left-click
        // interface) the left button orders and the right one looks.
        // (Never an order on the release the window makes as it loses the keyboard and the
        // mouse, though: a drag is let go of then, never committed. See
        // `app::release_egui_buttons`.)
        let unfocused = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))));
        let gestures = buttons::Gestures::of(&response, primary_modifiers.alt);
        let taken = buttons::take(style, game.order_button, !watching && game.can_order(), targeted, gestures);
        // (On the companion's map, played, a drag with the first button boxes units in, the second
        // draws a line, `drags`; a click looks, at a fight's middle when it is on one.)
        let commands = companion && !watching;
        if taken.look && let Some(p) = response.interact_pointer_pos() {
            let w = to_world(p);
            let fight = self.fights.1.iter().filter(|f| f.firing >= 2).take(6).find(|f| to_screen(f.at.x, f.at.z).distance(p) <= (f.spread * 0.5 * unit).clamp(9.0, 70.0));
            let w = fight.map_or(w, |f| Vec2::new(f.at.x, f.at.z));
            // (Gone to as the camera is next held to the map: `Game::look_request`.)
            game.look_request = Some(w.clamp(Vec2::ZERO, map_px));
            game.place_view();
            // (Looking elsewhere lets go of a unit followed and of the action camera.)
            game.follow = None;
            game.action_camera = false;
        }
        if commands {
            self.drags(ui, &response, game, &painter, &to_world, &to_screen, targeted);
        }
        if let Some(button) = taken.order.filter(|_| !unfocused)
            && let Some(p) = response.interact_pointer_pos()
        {
            // A drag can finish beyond the minimap; target its nearest map edge.
            let w = to_world(p).clamp(Vec2::ZERO, (map_px - Vec2::ONE).max(Vec2::ZERO));
            let ground = game.sim.world.height_at(Fx::from_f32(w.x), Fx::from_f32(w.y)).to_f32();
            let modifiers = if button == egui::PointerButton::Primary { primary_modifiers } else { ta_ui::widgets::click_modifiers(&response, button) };
            game.order_selection_from_map(glam::Vec3::new(w.x, ground, w.y), reach, modifiers.shift, ui.input(|i| i.modifiers.shift));
        }
        rect
    }

    /// How much larger the companion's marks are zoomed in (a little, not as much as the ground).
    fn mark_boost(&self) -> f32 {
        1.0 + 0.35 * self.view.zoom.max(1.0).log2()
    }

    /// The companion's view moved by the wheel (zooming on the pointer), the middle button's drag
    /// and a double click (the whole map again).
    fn steer(&mut self, ui: &egui::Ui, response: &egui::Response, rect: Rect, map: Vec2, now: f64) {
        let before = self.view;
        let (min, size) = self.view.window(map);
        let world = |p: Pos2| min + Vec2::new((p.x - rect.min.x) / rect.width(), (p.y - rect.min.y) / rect.height()) * size;
        if response.contains_pointer() && let Some(at) = response.hover_pos() {
            // (Lines of the wheel: a mouse's notches, a touchpad's points as a fraction of one.)
            let lines: f32 = ui.input(|i| {
                i.raw.events.iter().map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Point => delta.y / 40.0,
                        egui::MouseWheelUnit::Page => delta.y * 3.0,
                    },
                    _ => 0.0,
                }).sum()
            });
            if lines != 0.0 {
                self.view.zoom_on(map, world(at), 1.25f32.powf(lines));
            }
        }
        if response.dragged_by(egui::PointerButton::Middle) {
            let d = response.drag_delta();
            self.view.pan(map, -Vec2::new(d.x / rect.width(), d.y / rect.height()) * size);
        }
        if response.double_clicked() {
            self.view.reset();
        }
        if self.view != before {
            self.moved = now;
            ui.ctx().request_repaint();
        }
    }

    /// The companion's drags, played: a box with the first button selects our units in it (Shift
    /// adds them); a line with the second, the selection standing along it, as Ctrl and a drag
    /// with the order button draws one on the battlefield (`Game::formation_move`).
    #[allow(clippy::too_many_arguments)]
    fn drags(&mut self, ui: &egui::Ui, response: &egui::Response, game: &mut Game, painter: &egui::Painter, to_world: &dyn Fn(Pos2) -> Vec2, to_screen: &dyn Fn(f32, f32) -> Pos2, targeted: bool) {
        use egui::PointerButton::{Primary, Secondary};
        let origin = ui.input(|i| i.pointer.press_origin());
        let ground = |w: Vec2| Vec3::new(w.x, game.sim.world.height_at(Fx::from_f32(w.x), Fx::from_f32(w.y)).to_f32(), w.y);
        if response.drag_started_by(Primary) && !targeted && let Some(from) = origin {
            self.drag = Some(Drag::Select(from));
        }
        if response.drag_started_by(Secondary) && !targeted && game.can_order() && let Some(from) = origin {
            self.drag = Some(Drag::Line(vec![ground(to_world(from))]));
        }
        let at = response.interact_pointer_pos().or(response.hover_pos());
        let shift = ui.input(|i| i.modifiers.shift);
        match &mut self.drag {
            Some(Drag::Select(from)) => {
                let Some(to) = at else { return };
                let shown = Rect::from_two_pos(*from, to);
                painter.rect_filled(shown, 0.0, Color32::from_rgba_unmultiplied(120, 255, 120, 22));
                painter.rect_stroke(shown, 0.0, Stroke::new(1.0, Color32::from_rgb(120, 255, 120)), egui::StrokeKind::Inside);
                if response.drag_stopped_by(Primary) || !response.dragged_by(Primary) {
                    let (a, b) = (to_world(shown.min), to_world(shown.max));
                    let me = game.local_player;
                    let picked: Vec<UnitId> = game
                        .sim
                        .units()
                        .filter(|u| u.owner == me && !u.dead && u.is_complete() && u.carried_by.is_none())
                        .filter(|u| {
                            let p = u.pos.to_f32();
                            p[0] >= a.x && p[0] <= b.x && p[2] >= a.y && p[2] <= b.y
                        })
                        .map(|u| u.id)
                        .collect();
                    if crate::game::box_clears(game.order_button == ta_config::OrderButton::Left, shift, picked.is_empty()) {
                        game.selection.clear();
                    }
                    let picked = game.sim.whole_squads(picked);
                    if picked.len() > 1 {
                        game.ui_sounds.push("SelectMultipleUnits");
                    }
                    let mut chosen: rustc_hash::FxHashSet<UnitId> = game.selection.iter().copied().collect();
                    game.selection.extend(picked.into_iter().filter(|&id| chosen.insert(id)));
                    self.drag = None;
                }
            }
            Some(Drag::Line(path)) => {
                if let Some(to) = at {
                    let w = ground(to_world(to));
                    if path.last().is_none_or(|l| l.distance(w) > 12.0) {
                        path.push(w);
                    }
                }
                // The line, and where each unit will stand on it.
                let points: Vec<Pos2> = path.iter().map(|p| to_screen(p.x, p.z)).collect();
                if points.len() >= 2 {
                    painter.add(Shape::line(points, Stroke::new(2.0, Color32::from_rgb(120, 255, 120))));
                }
                let movers = game.selection.iter().filter(|&&id| game.sim.unit(id).is_some_and(|u| game.sim.unit_type(u).locomotion != ta_sim::Locomotion::Static)).count();
                for spot in crate::game::spread_along(path, movers.min(200)) {
                    painter.circle_filled(to_screen(spot.x, spot.z), 2.5, Color32::from_rgb(120, 255, 120));
                }
                if response.drag_stopped_by(Secondary) || !response.dragged_by(Secondary) {
                    let path = std::mem::take(path);
                    self.drag = None;
                    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
                    // (Never on the release the window makes as it loses the mouse: a line let go
                    // of then is dropped, as the battlefield drops it.)
                    let unfocused = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))));
                    if length >= 32.0 && response.drag_stopped_by(Secondary) && !unfocused {
                        game.formation_move(&path, shift);
                    }
                }
            }
            None => {}
        }
    }

    /// The selection's orders on the companion's map: from each of our selected units (the first
    /// eighty), a line through its queued points (sixteen), coloured by kind as the battlefield
    /// colours them, a dot at each.
    fn routes(&self, painter: &egui::Painter, game: &Game, to_screen: &dyn Fn(f32, f32) -> Pos2) {
        use ta_sim::{Order, Target};
        let me = game.local_player;
        for &id in game.selection.iter().take(80) {
            let Some(u) = game.sim.unit(id).filter(|u| u.owner == me) else { continue };
            let start = u.pos.to_f32();
            let mut prev = to_screen(start[0], start[2]);
            for o in u.orders.iter().take(16) {
                let (point, colour) = match o {
                    Order::Move(p) => (Some(p.to_f32()), Color32::from_rgb(90, 220, 90)),
                    Order::Fight(p) => (Some(p.to_f32()), Color32::from_rgb(235, 180, 60)),
                    Order::Patrol(p) => (Some(p.to_f32()), Color32::from_rgb(90, 150, 255)),
                    Order::Unload(p) => (Some(p.to_f32()), Color32::from_rgb(200, 150, 255)),
                    Order::Build { pos, .. } => (Some(pos.to_f32()), Color32::from_rgb(90, 220, 220)),
                    Order::Attack(Target::Ground(p)) | Order::ManualFire(Target::Ground(p)) => (Some(p.to_f32()), Color32::from_rgb(235, 70, 60)),
                    Order::Attack(Target::Unit(t)) | Order::ManualFire(Target::Unit(t)) | Order::Capture(t) => {
                        (game.target_place(*t, u), Color32::from_rgb(235, 70, 60))
                    }
                    Order::Repair(t) | Order::Guard(t) | Order::Load(t) => (game.sim.unit(*t).map(|x| x.pos.to_f32()), Color32::from_rgb(90, 220, 220)),
                    Order::Reclaim(f) => (game.sim.features.get(*f).map(|x| x.pos.to_f32()), Color32::from_rgb(200, 200, 90)),
                    _ => (None, Color32::WHITE),
                };
                let Some(p) = point else { continue };
                let here = to_screen(p[0], p[2]);
                painter.line_segment([prev, here], Stroke::new(2.8, Color32::from_black_alpha(90)));
                painter.line_segment([prev, here], Stroke::new(1.3, colour.gamma_multiply(0.85)));
                painter.circle_filled(here, 2.6, colour);
                prev = here;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A defence's reach is drawn while it comes over the ground in view, though the defence stands
    /// beyond it (zoomed in on a corner of the map), and left out once it does not.
    #[test]
    fn a_reach_from_beyond_the_view_is_drawn_where_it_comes_over_it() {
        let view = Rect::from_min_size(Pos2::new(100.0, 100.0), EVec2::new(400.0, 300.0));
        assert!(reaches_view(Pos2::new(300.0, 250.0), 10.0, view), "standing in view");
        assert!(reaches_view(Pos2::new(40.0, 250.0), 90.0, view), "standing beyond, reaching over");
        assert!(!reaches_view(Pos2::new(40.0, 250.0), 50.0, view), "standing beyond, short of it");
    }

    fn seen(id: u32, x: f32) -> std::iter::Once<Sighting> {
        std::iter::once(Sighting { id, at: [x, 500.0], bound: None })
    }

    #[test]
    fn nuclear_trails_only_join_observations_of_the_same_visible_flight() {
        let mut tracks = NuclearTracks::default();
        let view = (None, false);
        let flying = |_| false;
        for (tick, x) in [(10, 100.0), (16, 200.0), (22, 300.0)] {
            tracks.update(tick, view, seen(7, x), flying);
        }
        assert_eq!(tracks.paths[&7].points.len(), 3);
        tracks.update(22, view, std::iter::empty(), flying);
        assert!(tracks.paths.is_empty(), "losing detection, including while paused, hides the flight");
        assert!(tracks.endings.is_empty(), "a missile only out of sight is not marked as ended");
        tracks.update(28, view, seen(7, 900.0), flying);
        assert_eq!(tracks.paths[&7].points.len(), 1, "reacquisition must not trace an unseen path");
        tracks.update(5, view, seen(7, 50.0), flying);
        assert_eq!(tracks.paths[&7].points.len(), 1, "rewinding cannot join different flights");
        for tick in 6..2000 { tracks.update(tick, view, seen(7, tick as f32), flying); }
        let kept = tracks.paths[&7].points.len();
        assert!((95..=101).contains(&kept), "long flights keep the last few seconds' points: {kept}");
        assert!(tracks.paths[&7].points.iter().all(|&(_, t)| t + (TRAIL_SECONDS * 30.0) as u64 >= 1999));
    }

    #[test]
    fn a_tracked_missile_that_goes_off_leaves_a_mark_for_a_moment() {
        let mut tracks = NuclearTracks::default();
        let view = (Some(0), false);
        tracks.update(10, view, seen(7, 100.0), |_| false);
        tracks.update(11, view, seen(7, 110.0), |_| false);
        // Gone from the battle (it went off, or was shot down) while tracked.
        tracks.update(12, view, std::iter::empty(), |_| true);
        assert!(tracks.paths.is_empty());
        assert_eq!(tracks.endings, [([110.0, 500.0], 12)]);
        tracks.update(12 + (ENDING_SECONDS * 30.0) as u64, view, std::iter::empty(), |_| true);
        assert_eq!(tracks.endings.len(), 1);
        tracks.update(13 + (ENDING_SECONDS * 30.0) as u64, view, std::iter::empty(), |_| true);
        assert!(tracks.endings.is_empty(), "the mark fades");
        // Another view does not inherit it.
        tracks.update(20, view, seen(8, 100.0), |_| false);
        tracks.update(21, view, std::iter::empty(), |_| true);
        tracks.update(21, (Some(1), false), std::iter::empty(), |_| true);
        assert!(tracks.endings.is_empty());
    }

    #[test]
    fn where_a_missile_is_going_is_kept_as_it_is_told() {
        let mut tracks = NuclearTracks::default();
        let bound = Bound { at: [900.0, 900.0], radius: 256.0, seconds: 12.0 };
        tracks.update(10, (Some(0), false), std::iter::once(Sighting { id: 7, at: [100.0, 100.0], bound: Some(bound) }), |_| false);
        assert_eq!(tracks.paths[&7].bound, Some(bound));
        // No longer told (the unit it homes on out of sight): none.
        tracks.update(11, (Some(0), false), std::iter::once(Sighting { id: 7, at: [110.0, 110.0], bound: None }), |_| false);
        assert_eq!(tracks.paths[&7].bound, None);
    }

    /// The map's own trees and rocks shade its picture where the map has them (a tree darker than
    /// a rock), metal deposits not (they are marks of their own).
    #[test]
    fn the_maps_own_trees_and_rocks_shade_its_picture() {
        let dir = std::env::temp_dir().join(format!("ta-minimap-shades-{}", std::process::id()));
        let tdf = "[TREE]{footprintx=1;footprintz=1;flamable=1;reclaimable=1;energy=50;}\
            [ROCK]{footprintx=2;footprintz=2;metal=10;reclaimable=1;}\
            [PATCH]{footprintx=2;footprintz=2;metal=40;indestructible=1;category=metal;}";
        std::fs::create_dir_all(dir.join("features")).unwrap();
        std::fs::write(dir.join("features/all.tdf"), tdf).unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = ta_data::GameData::load(&vfs);
        std::fs::remove_dir_all(&dir).ok();
        let none = ta_formats::tnt::FEATURE_NONE;
        let mut features = vec![none; 8 * 8];
        (features[3 * 8 + 2], features[8 + 5], features[6 * 8 + 6]) = (0, 1, 2);
        let map = ta_formats::tnt::TntMap { width: 8, height: 8, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![0; 64], features, feature_names: ["TREE", "ROCK", "PATCH"].map(String::from).to_vec(), minimap: Default::default(), flags: Vec::new() };
        let shades = ground_shades(&map, &shade_kinds(&map, &data));
        assert_eq!(shades.len(), 2, "the rock and the tree, not the deposit: {shades:?}");
        assert_eq!((shades[0].at, shades[0].light), ([96.0, 32.0], 0.72), "the rock in the middle of its two cells");
        assert_eq!((shades[1].at, shades[1].light), ([40.0, 56.0], 0.5), "the tree in the middle of its cell, darker");
        assert!(shades[0].radius > shades[1].radius);
    }

    /// The fights the companion's map glows at (the action camera's, `Game::fights`): where units
    /// are seen firing, the busiest first, each with how many fire, its middle and how far it
    /// spreads (two hundred at least).
    #[test]
    fn fights_are_found_where_units_fire() {
        let square = |middle: f32, half: f32| [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, z)| Vec3::new(middle + x * half, 0.0, middle + z * half));
        let fights = crate::game::fights_of(square(1000.0, 50.0).into_iter().chain([Vec3::new(6000.0, 0.0, 6000.0)]));
        assert_eq!(fights[0].firing, 4, "the busiest first");
        assert!(fights[0].at.distance(Vec3::new(1000.0, 0.0, 1000.0)) < 0.01, "{:?}", fights[0].at);
        assert_eq!(fights[0].spread, 200.0, "a tight knot spreads two hundred");
        assert_eq!(fights.last().map(|f| f.firing), Some(1), "a lone gun far off is a fight of its own");
        let wide = crate::game::fights_of(square(1000.0, 400.0));
        assert!((wide[0].spread - 2.0 * 400.0 * 2f32.sqrt()).abs() < 0.5, "twice the units' distance from the middle: {}", wide[0].spread);
    }

    #[test]
    fn nuclear_trails_reset_when_the_viewer_or_radar_reveal_changes() {
        for (before, after) in [
            ((None, false), (Some(0), false)),
            ((Some(0), false), (Some(1), false)),
            ((Some(1), false), (None, false)),
            ((Some(0), true), (Some(0), false)),
            ((Some(0), false), (Some(0), true)),
        ] {
            let mut tracks = NuclearTracks::default();
            let flying = |_| false;
            for (tick, x) in [(10, 100.0), (16, 200.0), (22, 300.0)] {
                tracks.update(tick, before, seen(7, x), flying);
            }
            assert_eq!(tracks.paths[&7].points.len(), 3);
            // Still detectable in the new perspective, with the simulation paused.
            tracks.update(22, after, seen(7, 400.0), flying);
            assert_eq!(tracks.paths[&7].points.iter().map(|&(at, _)| at).collect::<Vec<_>>(), [[400.0, 500.0]], "a new perspective must not inherit the old trail: {before:?} -> {after:?}");
            tracks.update(28, after, seen(7, 500.0), flying);
            assert_eq!(tracks.paths[&7].points.len(), 2, "the unchanged perspective keeps its own observations");
            tracks.update(28, before, seen(7, 500.0), flying);
            assert_eq!(tracks.paths[&7].points.len(), 1, "switching back must not restore an earlier perspective's trail");
        }
    }
}
