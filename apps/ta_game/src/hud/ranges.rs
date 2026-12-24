//! What a sensor reaches: the ground a radar, a sonar or a jammer covers, drawn beside what its
//! unit sees, when the unit is selected, pointed at, or being placed. A clean line round it, its
//! colour gathering in a band inside that and only a breath of it over the land within, so that the
//! battlefield stays in view; round a radar's a beam sweeps, from a sonar's middle pings spread; a
//! jammer's line is dashed; the unit's own sight is a thin dashed ring, so that what it sees, and
//! what it senses beyond, are told apart (the colours are the sight overlay's).
//!
//! With TA's `+showranges` on (`Game::show_ranges`), holding Shift shows every range of the
//! selected units and of the unit pointed at, whatever the choice of ranges says: each weapon's
//! reach, a constructor's, its sight and sensors ([`full_ranges`]), and round the pointer the
//! blast a shot of the selection's would make there ([`blast_ranges`]).

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2 as EVec2};
use glam::Vec3;
use ta_sim::UnitId;
use ta_ui::i18n::{n, t, td, tf, upper};

use crate::game::Game;

/// What a range is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Reach {
    /// Line of sight.
    Sight,
    Radar,
    Sonar,
    RadarJam,
    SonarJam,
    Interceptor,
    /// How far its weapons reach (the farthest of them: a building's, selected or being placed).
    Arms,
    /// A weapon's reach (the weapon type's id).
    Weapon(usize),
    /// How far a constructor builds, repairs and reclaims (its nanolathe's reach).
    Build,
    /// The blast of a weapon's shot where it lands (the weapon type's id).
    Blast(usize),
}

/// A range of a unit type: what it is of, and how far (world units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub reach: Reach,
    pub radius: f32,
}

impl Reach {
    pub(crate) fn colour(self) -> Color32 {
        match self {
            Reach::Sight => Color32::from_rgb(236, 236, 224),
            // (The sight overlay's blue and teal.)
            Reach::Radar => Color32::from_rgb(88, 160, 255),
            Reach::Sonar => Color32::from_rgb(50, 214, 198),
            Reach::RadarJam | Reach::SonarJam => Color32::from_rgb(255, 150, 66),
            Reach::Interceptor => Color32::from_rgb(255, 220, 70),
            // (The weapons' red of the buildings' reach; the blast's the red of a mine's, Shift
            // over one.)
            Reach::Arms | Reach::Weapon(_) => Color32::from_rgb(255, 90, 70),
            Reach::Build => Color32::from_rgb(110, 225, 120),
            Reach::Blast(_) => Color32::from_rgb(230, 60, 50),
        }
    }

    /// Whether the ground it covers is shaded (a sensor's, a missile defence's), not only ringed.
    fn shaded(self) -> bool {
        matches!(self, Reach::Radar | Reach::Sonar | Reach::RadarJam | Reach::SonarJam | Reach::Interceptor)
    }

    /// Its caption on the map, translated: "RADAR 1500".
    fn caption(self, radius: f32) -> String {
        let r = format!("{radius:.0}");
        match self {
            Reach::Sight => format!("{} {r}", t(n("SIGHT"))),
            Reach::Radar => format!("{} {r}", t(n("RADAR"))),
            Reach::Sonar => format!("{} {r}", t(n("SONAR"))),
            Reach::RadarJam | Reach::SonarJam => upper(&tf("Jams {range}", &[("range", &r)])),
            Reach::Interceptor => upper(&tf("Missile defence {range}", &[("range", &r)])),
            Reach::Build => format!("{} {r}", t(n("BUILD"))),
            Reach::Arms => format!("{} {r}", t(n("WEAPON"))),
            Reach::Weapon(_) => r,
            Reach::Blast(_) => upper(&tf("Blast {range}", &[("range", &r)])),
        }
    }
}

/// A range's caption on the map: a weapon's and a blast's with the weapon's name ("LIGHT LASER
/// 300", "NUCLEAR MISSILE · BLAST 240"), the others' as [`Reach::caption`] has them.
fn label(range: Range, weapons: &ta_sim::WeaponTypes) -> String {
    let name = |id: usize| {
        let w = weapons.get(id);
        upper(if w.def.display_name.trim().is_empty() { &w.name } else { td(&w.def.display_name) })
    };
    let caption = range.reach.caption(range.radius);
    match range.reach {
        Reach::Weapon(id) => format!("{} {caption}", name(id)),
        Reach::Blast(id) => format!("{} · {caption}", name(id)),
        _ => caption,
    }
}

/// The sensor ranges of a unit type with its sight to set them against: radar, sonar and jammers
/// with their reach, the widest first (so that it is drawn under the others). None for a type with
/// no sensors. `unit`: one of type `t` in play, whose own sight, radar and sonar they are (as its
/// enhancements have them); none, its type's (a building being placed).
pub(crate) fn sensor_ranges(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>) -> Vec<Range> {
    let d = &t.def;
    let (sight, radar, sonar) = match unit {
        Some(u) => (u.sight(t).to_f32(), u.radar(t).to_f32(), u.sonar(t).to_f32()),
        None => (t.sight.to_f32(), t.radar.to_f32(), d.sonar_distance as f32),
    };
    let mut ranges: Vec<Range> = [(Reach::Radar, radar), (Reach::Sonar, sonar), (Reach::RadarJam, d.radar_jam as f32), (Reach::SonarJam, d.sonar_jam as f32)]
        .into_iter()
        .filter(|&(_, radius)| radius > 0.0)
        .map(|(reach, radius)| Range { reach, radius })
        .collect();
    if ranges.is_empty() {
        return ranges;
    }
    ranges.push(Range { reach: Reach::Sight, radius: sight });
    ranges.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    ranges
}

/// The weapons in a unit's slots: `unit`'s own where it is in play (an enhancement fills or swaps
/// them), its type's for one being placed.
fn weapon_slots<'a>(t: &'a ta_sim::UnitType, unit: Option<&'a ta_sim::Unit>) -> &'a [Option<usize>] {
    unit.map_or(&t.weapons[..], |u| &u.weapon_slots(t)[..])
}

/// How far its weapons reach (the farthest of those it fires by itself: not a missile it
/// stockpiles, nor an anti-missile), as [`weapon_slots`] has them; 0 for none.
pub(crate) fn weapon_reach(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>, weapons: &ta_sim::WeaponTypes) -> f32 {
    weapon_slots(t, unit).iter().flatten().map(|&w| weapons.get(w)).filter(|w| !w.def.stockpile && !w.def.interceptor).map(|w| w.range.to_f32()).fold(0.0, f32::max)
}

/// Sensor and anti-missile ranges share the same terrain and minimap overlays. The
/// protection umbrella uses `coverage`, never the missile's much larger travel range. `unit`: as
/// [`sensor_ranges`]'s (its own weapons too).
pub(crate) fn display_ranges(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>, weapons: &ta_sim::WeaponTypes) -> Vec<Range> {
    let mut ranges = sensor_ranges(t, unit);
    let radius = weapon_slots(t, unit).iter().flatten().map(|&w| weapons.get(w).interceptor_coverage().to_f32()).fold(0.0, f32::max);
    if radius > 0.0 {
        if ranges.is_empty() {
            let sight = unit.map_or(t.sight, |u| u.sight(t)).to_f32();
            ranges.push(Range { reach: Reach::Sight, radius: sight });
        }
        ranges.push(Range { reach: Reach::Interceptor, radius });
        ranges.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    }
    ranges
}

/// Every range of a unit type, as TA's `+showranges` shows them with Shift held: each weapon's
/// reach (one ring a distance; an anti-missile's the ground it protects), a constructor's reach
/// (factories build where they stand), its sight, radar, sonar and jamming, the widest first.
/// `unit`: as [`sensor_ranges`]'s (its own weapons too).
pub(crate) fn full_ranges(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>, weapons: &ta_sim::WeaponTypes) -> Vec<Range> {
    let mut ranges = display_ranges(t, unit, weapons);
    if !ranges.iter().any(|r| r.reach == Reach::Sight) {
        ranges.push(Range { reach: Reach::Sight, radius: unit.map_or(t.sight, |u| u.sight(t)).to_f32() });
    }
    // (An anti-missile's shows as the ground it protects, above.)
    for &id in weapon_slots(t, unit).iter().flatten() {
        let w = weapons.get(id);
        let radius = w.range.to_f32();
        if !w.def.interceptor && !ranges.iter().any(|r| matches!(r.reach, Reach::Weapon(_)) && r.radius == radius) {
            ranges.push(Range { reach: Reach::Weapon(id), radius });
        }
    }
    if t.is_builder && !t.is_factory {
        ranges.push(Range { reach: Reach::Build, radius: (t.build_distance + t.radius).to_f32() });
    }
    ranges.retain(|r| r.radius > 0.0);
    ranges.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    ranges
}

/// What a shot of `units` would cover where it lands: the blast of each of their weapons that
/// makes one (not an anti-missile's, nor the D-gun's, which goes through what it meets; nor a
/// pinpoint shot's), one ring a size, the widest six, widest first.
pub(crate) fn blast_ranges<'a>(sim: &'a ta_sim::Sim, units: impl IntoIterator<Item = &'a ta_sim::Unit>) -> Vec<Range> {
    let mut blasts: Vec<Range> = Vec::new();
    for u in units {
        let t = sim.unit_type(u);
        for &id in weapon_slots(t, Some(u)).iter().flatten() {
            let w = sim.weapon_types.get(id);
            let radius = w.aoe_radius.to_f32();
            if !w.def.interceptor && !w.no_explode && radius > 8.0 && !blasts.iter().any(|b| b.radius == radius) {
                blasts.push(Range { reach: Reach::Blast(id), radius });
            }
        }
    }
    blasts.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    blasts.truncate(6);
    blasts
}

/// Whether TA's `+showranges` shows every range now: it is on and Shift is held.
pub(crate) fn showing(game: &Game) -> bool {
    game.show_ranges && game.shift_down
}

/// Whether the player's choice of ranges (`gameplay.range_overlays`, Alt+O) shows ranges of this
/// kind: all of them, the sensors' (radar, sonar, jammers) only, or none.
pub(crate) fn shown(mode: ta_config::RangeOverlays, reach: Reach) -> bool {
    match mode {
        ta_config::RangeOverlays::All => true,
        ta_config::RangeOverlays::Sensors => matches!(reach, Reach::Radar | Reach::Sonar | Reach::RadarJam | Reach::SonarJam),
        ta_config::RangeOverlays::Off => false,
    }
}

/// The ranges of a unit type (`unit`: of one in play, see [`sensor_ranges`]) the player's choice
/// shows (see [`shown`] and [`display_ranges`]).
pub(crate) fn shown_ranges(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>, weapons: &ta_sim::WeaponTypes, mode: ta_config::RangeOverlays) -> Vec<Range> {
    let mut ranges = display_ranges(t, unit, weapons);
    ranges.retain(|r| shown(mode, r.reach));
    ranges
}

/// Whether selecting a unit of this type shows its sensors: a building, or one that does not
/// fight (a radar vehicle, a jammer). Not the Commander and other fighters that happen to sense a
/// little (pointing at one of those shows them). `unit`: one in play, by its own sensors and
/// weapons.
pub(crate) fn is_sensor_unit(t: &ta_sim::UnitType, unit: Option<&ta_sim::Unit>) -> bool {
    !sensor_ranges(t, unit).is_empty() && (t.locomotion == ta_sim::Locomotion::Static || weapon_slots(t, unit).iter().all(|w| w.is_none()))
}

/// A unit type held somewhere, whose ranges show (see [`collect`]).
pub(crate) struct Ranged {
    pub type_id: usize,
    /// The unit in play whose ranges they are (its own weapons and sensors, as its enhancements
    /// have them); none for a building being placed (its type's).
    pub unit: Option<UnitId>,
    pub at: Vec3,
    /// Its weapons' reach shows too (a building's).
    pub weapons: bool,
    pub power: Power,
    /// Every range it has shows ([`full_ranges`]: TA's `+showranges`, Shift held), whatever the
    /// choice of ranges.
    pub full: bool,
}

impl Ranged {
    /// The unit in play, if it is one and is still there.
    pub(crate) fn unit<'a>(&self, game: &'a Game) -> Option<&'a ta_sim::Unit> {
        self.unit.and_then(|id| game.sim.unit(id))
    }

    /// The ranges it shows: all of them with `+showranges` ([`full_ranges`]), else those the
    /// player's choice shows ([`shown_ranges`]).
    pub(crate) fn ranges(&self, game: &Game) -> Vec<Range> {
        let t = game.sim.types.get(self.type_id);
        if self.full {
            full_ranges(t, self.unit(game), &game.sim.weapon_types)
        } else {
            shown_ranges(t, self.unit(game), &game.sim.weapon_types, game.range_overlays)
        }
    }
}

/// What shows its ranges now: the building being placed; the selected finished buildings, and
/// units that only sense (a radar vehicle, a jammer); and `hovered`, a unit the pointer rests on,
/// when it has sensors (the Commander's, an enemy's tower: how far they reach). The Commander
/// and the fighters that sense a little show nothing selected: they are selected all the time.
/// With `+showranges` and Shift held ([`showing`]), every selected unit (the first
/// [`FULL_SELECTED`]) and the unit the pointer is on, at once, show all their ranges.
pub(crate) fn collect(game: &Game, alpha: f32, hovered: Option<UnitId>) -> Vec<Ranged> {
    let full = showing(game);
    // (The player chose to see none, and asks for none now.)
    if game.range_overlays == ta_config::RangeOverlays::Off && !full {
        return Vec::new();
    }
    let mut ranged: Vec<Ranged> = game
        .placement
        .as_ref()
        .filter(|_| game.range_overlays != ta_config::RangeOverlays::Off)
        .and_then(|pl| pl.pos.map(|p| (pl.type_id, p)))
        .into_iter()
        .map(|(type_id, at)| Ranged { type_id, unit: None, at, weapons: true, power: Power::On, full: false })
        .collect();
    let at_of = |u: &ta_sim::Unit| game.scene.unit_position(u.id, alpha).unwrap_or(Vec3::from_array(u.pos.to_f32()));
    // (A unit that is switched off covers nothing, and says so.)
    let power_of = |u: &ta_sim::Unit| if game.sim.sensors_active(u) { Power::On } else { Power::Off };
    let mut shown = Vec::new();
    if full {
        // (The unit pointed at at once, not once the pointer has rested on it; one seen, not a
        // radar contact.)
        let pointed = game.hovered.and_then(|h| game.sim.unit(h)).filter(|u| game.seen(u) == ta_sim::Seen::Visible);
        let selected = game.selection.iter().take(FULL_SELECTED).filter_map(|&id| game.sim.unit(id));
        for u in selected.chain(pointed).filter(|u| u.is_complete()) {
            if !shown.contains(&u.id) {
                ranged.push(Ranged { type_id: u.type_id, unit: Some(u.id), at: at_of(u), weapons: true, power: power_of(u), full: true });
                shown.push(u.id);
            }
        }
        return ranged;
    }
    for &id in game.selection.iter().take(16) {
        let Some(u) = game.sim.unit(id).filter(|u| u.is_complete()) else { continue };
        let t = game.sim.unit_type(u);
        let building = t.locomotion == ta_sim::Locomotion::Static;
        let defs = || weapon_slots(t, Some(u)).iter().flatten().map(|&w| &game.sim.weapon_types.get(w).def);
        let protects = defs().any(|w| w.interceptor_classes() != 0);
        // (A unit carrying a range circle drawn with a weapon that never fires, TA: Escalation's
        // on its artillery: its weapons' reach shows when it is selected, as the mod has it.)
        let ringed = defs().any(|w| w.range_ring());
        if building || is_sensor_unit(t, Some(u)) || protects || ringed {
            ranged.push(Ranged { type_id: u.type_id, unit: Some(u.id), at: at_of(u), weapons: building || ringed, power: power_of(u), full: false });
            shown.push(id);
        }
    }
    if let Some(u) = hovered
        .and_then(|h| game.sim.unit(h))
        .filter(|u| u.is_complete() && hover_adds(&shown, u.id) && game.seen(u) == ta_sim::Seen::Visible)
        && !shown_ranges(game.sim.unit_type(u), Some(u), &game.sim.weapon_types, game.range_overlays).is_empty()
    {
        ranged.push(Ranged { type_id: u.type_id, unit: Some(u.id), at: at_of(u), weapons: false, power: power_of(u), full: false });
    }
    ranged
}

/// How many of the selected units show every range with `+showranges` (the first so many).
pub(crate) const FULL_SELECTED: usize = 24;

/// Whether the unit pointed at shows its ranges besides the selection's: unless they show already.
/// (A selected Commander's, a fighter's, do not: pointing at one shows them, selected or not; so
/// do the selected sensors past the sixteen shown.)
fn hover_adds(shown: &[UnitId], hovered: UnitId) -> bool {
    !shown.contains(&hovered)
}

/// Where a range is drawn: the picture's painter, how the ground projects to the screen, how high
/// it is, where a caption may stand.
pub(super) struct Canvas<'a> {
    pub painter: &'a Painter,
    /// The weapons a weapon's range is captioned from.
    pub weapons: &'a ta_sim::WeaponTypes,
    pub lens: super::ground_line::Lens,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
    pub free: Rect,
    /// The interface clock (seconds), and whether motion is held still (nothing moves).
    pub clock: f32,
    pub still: bool,
    /// Where captions have been put this frame (and what they keep clear of: the minimap's
    /// plate, the card of what is pointed at, what is lettered over units and a building being
    /// placed).
    pub placed: std::cell::RefCell<Vec<Rect>>,
    /// The captions of the ranges drawn so far, lettered once every ring is drawn ([`captions`]).
    pub waiting: std::cell::RefCell<Vec<Caption>>,
}

/// A range's caption, to stand on its rim at `at`.
pub(super) struct Caption {
    at: Pos2,
    text: String,
    colour: Color32,
    dim: f32,
    /// The pointer a blast is round, which its caption keeps clear of.
    pointer: Option<Rect>,
}

/// The room a pointer takes on the screen (points a side, round the place it points at).
const POINTER: f32 = 60.0;

/// Whether the unit whose range it is covers anything: one that is switched off does not, and
/// says so.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Power {
    On,
    Off,
}

/// A covered ground's shade: over most of it, and at the rim, where it gathers from this share of
/// the radius out.
const INSIDE: f32 = 0.035;
const RIM: f32 = 0.2;
const BAND: f32 = 0.84;

/// `c` at an opacity `a` (0 to 1).
pub(crate) fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Draws `range` round `centre`: the ground it covers, shaded along its rim, the rim, what moves in
/// it; and has its caption wait to stand at the rim's upper right (`captioned`: not another unit's of
/// the same kind alike; see [`captions`]). Whatever its reach, only what is in view is made into points ([`super::ground_line`]):
/// a few thousand at most. Its centre may be behind the eye (a building below a low camera): its
/// rim is still drawn where it crosses the view, a radar's beam, drawn from the centre, left out.
pub(super) fn draw(c: &Canvas, centre: Vec3, range: Range, power: Power, captioned: bool) {
    use super::ground_line;
    let colour = range.reach.colour();
    // (A unit that is off still sees, fires and builds: only what it senses is dimmed.)
    let off = power == Power::Off && !matches!(range.reach, Reach::Sight | Reach::Arms | Reach::Weapon(_) | Reach::Build | Reach::Blast(_));
    let dim = if off { 0.4 } else { 1.0 };
    let at = |a: f32, r: f32| {
        let (x, z) = (centre.x + a.cos() * r, centre.z + a.sin() * r);
        c.lens.project(Vec3::new(x, (c.ground)(x, z) + 2.0, z))
    };
    let middle = at(0.0, 0.0);
    let rim = ground_line::circle(&c.lens, c.ground, centre, range.radius, 2.0);
    // The ground it covers: a breath of its colour, gathering in a band along the rim (rings of
    // points at the band's two edges, a fan inside; those reaching behind the eye left out).
    if range.reach.shaded() {
        const FAN: usize = 128;
        let ring = |r: f32| ground_line::fan(&c.lens, c.ground, centre, r, 2.0, FAN);
        let (inner, edge) = (ring(range.radius * BAND), ring(range.radius));
        let mut mesh = Mesh::default();
        for (i, e) in inner.iter().zip(&edge) {
            mesh.colored_vertex(i.unwrap_or_default(), tint(colour, INSIDE * dim));
            mesh.colored_vertex(e.unwrap_or_default(), tint(colour, RIM * dim));
        }
        let middle = middle.map(|m| {
            mesh.colored_vertex(m, tint(colour, INSIDE * dim));
            mesh.vertices.len() as u32 - 1
        });
        for k in 0..FAN {
            if inner[k].is_none() || inner[k + 1].is_none() {
                continue;
            }
            let (a, b) = (2 * k as u32, 2 * k as u32 + 2);
            if let Some(middle) = middle {
                mesh.add_triangle(middle, a, b);
            }
            if edge[k].is_some() && edge[k + 1].is_some() {
                mesh.add_triangle(a, a + 1, b + 1);
                mesh.add_triangle(a, b + 1, b);
            }
        }
        c.painter.add(Shape::mesh(mesh));
    }
    // What moves in it (not with motion held still, nor when the unit is off): a radar's beam
    // sweeping round, a sonar's pings spreading out.
    if !off && !c.still {
        match range.reach {
            Reach::Radar => if let Some(middle) = middle {
                // The beam's trailing wedge, brightest at its leading edge and out at the rim, faint
                // over the land by the unit (a pair of vertices a step, the middle's and the rim's).
                let head = (c.clock * 0.8) % std::f32::consts::TAU;
                let (width, steps) = (1.1, 18);
                let mut mesh = Mesh::default();
                let mut last: Option<(u32, u32)> = None;
                for k in 0..=steps {
                    let f = k as f32 / steps as f32;
                    let shade = |a: f32| tint(colour, a * f * f);
                    match at(head - width * (1.0 - f), range.radius) {
                        Some(p) => {
                            let index = mesh.vertices.len() as u32;
                            mesh.colored_vertex(middle, shade(0.05));
                            mesh.colored_vertex(p, shade(0.24));
                            if let Some((c0, p0)) = last {
                                mesh.add_triangle(c0, p0, index + 1);
                                mesh.add_triangle(c0, index + 1, index);
                            }
                            last = Some((index, index + 1));
                        }
                        None => last = None,
                    }
                }
                c.painter.add(Shape::mesh(mesh));
                if let Some(tip) = at(head, range.radius) {
                    c.painter.line_segment([middle, tip], Stroke::new(1.0, tint(colour, 0.34)));
                }
            }
            Reach::Sonar => {
                for k in 0..3 {
                    let phase = (c.clock * 0.3 + k as f32 / 3.0) % 1.0;
                    let ring = ground_line::circle(&c.lens, c.ground, centre, range.radius * phase, 2.0);
                    ground_line::stroke(c.painter, &ring, Stroke::new(1.2, tint(colour, 0.45 * (1.0 - phase))));
                }
            }
            // A blast's ring pulsing out to its rim, as a mine's does with Shift over it.
            Reach::Blast(_) => {
                let phase = (c.clock * 0.8).fract();
                let ring = ground_line::circle(&c.lens, c.ground, centre, range.radius * phase, 2.0);
                ground_line::stroke(c.painter, &ring, Stroke::new(2.0, tint(colour, 0.86 * (1.0 - phase))));
            }
            _ => {}
        }
    }
    // The rim, edged dark so that it reads on pale ground: sight thin and dashed, a jammer's dashed,
    // the sensors' solid.
    let sight = range.reach == Reach::Sight;
    ground_line::stroke(c.painter, &rim, Stroke::new(if sight { 2.4 } else { 3.0 }, Color32::from_black_alpha((62.0 * dim) as u8)));
    let stroke = Stroke::new(if sight { 1.1 } else { 1.5 }, tint(colour, 0.95 * dim));
    if matches!(range.reach, Reach::Sight | Reach::RadarJam | Reach::SonarJam) {
        let (dash, gap) = if sight { (4.0, 5.0) } else { (10.0, 6.0) };
        let crawl = if c.still { 0.0 } else { (c.clock * 14.0) % (dash + gap) };
        ground_line::dashes(c.painter, &rim, stroke, dash, gap, crawl);
    } else {
        ground_line::stroke(c.painter, &rim, stroke);
    }
    // Its caption at the rim's upper right, or, where the rim is out of the view (a radar reaches
    // further than the screen shows), beside the unit; and OFF where it covers nothing.
    if !captioned {
        return;
    }
    let room = c.free.shrink(30.0);
    let on_screen = rim.iter().flat_map(|run| run.points.iter().copied()).filter(|p| room.contains(*p));
    let Some(anchor) = on_screen.max_by(|a, b| (a.x - a.y).total_cmp(&(b.x - b.y))).or(middle.map(|m| m + EVec2::new(0.0, -34.0))) else { return };
    let mut text = label(range, c.weapons);
    if off {
        text = format!("{text} · {}", t(n("OFF")));
    }
    let pointer = middle.filter(|_| matches!(range.reach, Reach::Blast(_))).map(|m| Rect::from_center_size(m, EVec2::splat(POINTER)));
    c.waiting.borrow_mut().push(Caption { at: anchor, text, colour, dim, pointer });
}

/// Letters the captions of the ranges drawn, over every ring: each lettered with its own ring, the
/// next unit's ran through its words.
pub(super) fn captions(c: &Canvas) {
    for waiting in c.waiting.take() {
        caption(c, waiting);
    }
}

/// The edges of what radar and sonar cover together (the sight overlay's), as clean lines on the
/// ground: `lines` in world units, as the fog's picture has them.
pub(super) fn outline(c: &Canvas, lines: &[Vec<glam::Vec2>], reach: Reach) {
    use super::ground_line;
    for line in lines {
        let runs = ground_line::path(&c.lens, c.ground, line, 2.0);
        ground_line::stroke(c.painter, &runs, Stroke::new(3.0, Color32::from_black_alpha(62)));
        ground_line::stroke(c.painter, &runs, Stroke::new(1.5, tint(reach.colour(), 0.9)));
    }
}

/// Where a caption's plate of `size` stands, put at `min` (its top left, over its rim) in `room`:
/// there if none of those `placed` is in the way, else below, then above, a step further each time,
/// as far as past the minimap's plate; none where every place near it is taken.
fn plate_place(min: Pos2, size: EVec2, room: Rect, placed: &[Rect]) -> Option<Rect> {
    let step = size.y + 3.0;
    let (top, bottom) = (room.top(), (room.bottom() - size.y).max(room.top()));
    (0..25)
        .map(|k: i32| if k % 2 == 1 { (k + 1) / 2 } else { -(k / 2) })
        .map(|steps| Rect::from_min_size(Pos2::new(min.x, (min.y + steps as f32 * step).clamp(top, bottom)), size))
        .find(|plate| !placed.iter().any(|other| other.intersects(*plate)))
}

/// Where a caption's plate of `size` stands by the `pointer`: over it, just over what stands there
/// already (three plates high at most), else beside it or under it; in `room`, clear of those
/// `placed`.
fn plate_by(pointer: Rect, size: EVec2, room: Rect, placed: &[Rect]) -> Option<Rect> {
    const GAP: f32 = 2.0;
    let clear = |plate: &Rect| room.contains_rect(*plate) && !placed.iter().any(|other| other.intersects(*plate));
    let middle = pointer.center() - size / 2.0;
    let at = |x: f32, y: f32| Rect::from_min_size(Pos2::new(x, y), size);
    let mut over = at(middle.x, pointer.top() - GAP - size.y);
    // (Each it comes over is under it from then on: no more steps than there are plates.)
    for _ in placed {
        let Some(top) = placed.iter().filter(|other| other.intersects(over)).map(|other| other.top()).min_by(f32::total_cmp) else { break };
        over = at(middle.x, top - GAP - size.y);
    }
    let near = over.top() >= pointer.top() - 3.0 * (size.y + GAP);
    let beside = [at(pointer.left() - GAP - size.x, middle.y), at(pointer.right() + GAP, middle.y), at(middle.x, pointer.bottom() + GAP)];
    near.then_some(over).into_iter().chain(beside).find(clear)
}

/// A small plate of lettering in `colour` standing on `at`, kept in the free view.
fn caption(c: &Canvas, Caption { at, text, colour, dim, pointer }: Caption) {
    let galley = c.painter.layout_no_wrap(text, crate::theme::strong(10.5), tint(colour, dim.max(0.7)));
    let size = galley.size() + EVec2::new(10.0, 4.0);
    let mut min = at + EVec2::new(-size.x / 2.0, -size.y - 3.0);
    let room = c.free.shrink(4.0);
    min.x = min.x.clamp(room.left(), (room.right() - size.x).max(room.left()));
    min.y = min.y.clamp(room.top(), (room.bottom() - size.y).max(room.top()));
    // (Not over another's, nor the minimap's plate: those of one unit's ranges can meet where they
    // leave the view, and with `+showranges` many units' crowd together. None where every place
    // near it is taken: its ring is still drawn.)
    let mut placed = c.placed.borrow_mut();
    // (A blast's no larger than the pointer: by it, which hid its name.)
    let by = pointer.filter(|pointer| pointer.contains(at)).and_then(|pointer| plate_by(pointer, size, room, &placed));
    let others = placed.len();
    placed.extend(pointer);
    let plate = by.or_else(|| plate_place(min, size, room, &placed));
    placed.truncate(others);
    let Some(plate) = plate else { return };
    placed.push(plate);
    c.painter.rect_filled(plate, 0.0, Color32::from_black_alpha(175));
    c.painter.rect_stroke(plate, 0.0, Stroke::new(1.0, tint(colour, 0.55 * dim)), egui::StrokeKind::Inside);
    c.painter.galley(plate.min + EVec2::new(5.0, 2.0), galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn types(units: &[(&str, &str)]) -> ta_sim::UnitTypes {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-ranges-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let files: Vec<(String, String)> = units
            .iter()
            .map(|(name, keys)| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=100;\nSightDistance=300;\n{keys}\n}}\n")))
            .chain([("weapons/gun.tdf".to_string(), "[GUN]\n{\nname=Gun;\nrange=300;\nreloadtime=1;\n[DAMAGE]\n{\ndefault=10;\n}\n}\n".to_string())])
            .collect();
        for (path, text) in &files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        ta_sim::UnitTypes::compile(&data, &|_| None)
    }

    /// A radar tower, a radar vehicle, a fighter that senses a little, a sonar station, a jammer
    /// and a tank.
    fn yard() -> ta_sim::UnitTypes {
        types(&[
            ("TOWER", "RadarDistance=1500;"),
            ("SEER", "RadarDistance=1200; CanMove=1; MaxVelocity=2;"),
            ("COM", "RadarDistance=400; CanMove=1; MaxVelocity=1; Weapon1=GUN;"),
            ("SONAR", "SonarDistance=800;"),
            ("JAMMER", "RadarDistanceJam=450; CanMove=1; MaxVelocity=2;"),
            ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=GUN;"),
        ])
    }

    #[test]
    fn a_sensor_unit_lists_its_ranges_widest_first_with_its_sight() {
        let yard = yard();
        let ranges = |name: &str| sensor_ranges(yard.by_name(name).unwrap(), None).into_iter().map(|r| (r.reach, r.radius)).collect::<Vec<_>>();
        assert_eq!(ranges("TOWER"), [(Reach::Radar, 1500.0), (Reach::Sight, 300.0)]);
        assert_eq!(ranges("SONAR"), [(Reach::Sonar, 800.0), (Reach::Sight, 300.0)]);
        assert_eq!(ranges("JAMMER"), [(Reach::RadarJam, 450.0), (Reach::Sight, 300.0)]);
        assert!(ranges("TANK").is_empty(), "no sensors, nothing to set against its sight");
    }

    #[test]
    fn selecting_shows_the_sensors_of_buildings_and_unarmed_units_not_of_fighters() {
        let yard = yard();
        let shown = |name: &str| is_sensor_unit(yard.by_name(name).unwrap(), None);
        assert!(shown("TOWER") && shown("SONAR"), "buildings");
        assert!(shown("SEER") && shown("JAMMER"), "a radar vehicle and a jammer do nothing else");
        assert!(!shown("COM"), "the Commander senses a little: pointing at it shows it, selecting does not");
        assert!(!shown("TANK"));
    }

    /// Pointing at a unit shows its ranges unless the selection shows them already: the Commander
    /// selected (whose ranges selecting does not show) shows them when pointed at.
    #[test]
    fn pointing_at_a_selected_fighter_shows_its_sensors() {
        let id = |slot| UnitId { slot, generation: 0 };
        let shown = [id(3)];
        assert!(!hover_adds(&shown, id(3)), "a selected radar tower shows them already");
        assert!(hover_adds(&shown, id(7)), "the selected Commander, not among those shown, shows them pointed at");
        assert!(hover_adds(&[], id(7)));
    }

    /// The player's choice: everything, the sensors alone (no sight, weapons nor missile
    /// defence), or nothing.
    #[test]
    fn the_choice_of_ranges_shows_all_sensors_or_none() {
        use ta_config::RangeOverlays as R;
        let all = [Reach::Sight, Reach::Radar, Reach::Sonar, Reach::RadarJam, Reach::SonarJam, Reach::Interceptor];
        assert!(all.iter().all(|&r| shown(R::All, r)));
        assert!(!all.iter().any(|&r| shown(R::Off, r)));
        let sensors: Vec<Reach> = all.iter().copied().filter(|&r| shown(R::Sensors, r)).collect();
        assert_eq!(sensors, [Reach::Radar, Reach::Sonar, Reach::RadarJam, Reach::SonarJam]);
        let yard = yard();
        let tower = yard.by_name("TOWER").unwrap();
        let weapons = ta_sim::WeaponTypes::compile(&ta_data::GameData::load(&ta_vfs::Vfs::new()));
        let reaches = |mode| shown_ranges(tower, None, &weapons, mode).into_iter().map(|r| r.reach).collect::<Vec<_>>();
        assert_eq!(reaches(R::All), [Reach::Radar, Reach::Sight]);
        assert_eq!(reaches(R::Sensors), [Reach::Radar]);
        assert!(reaches(R::Off).is_empty());
    }

    /// A unit in play shows its own ranges, as its enhancements have them (a gun reaching farther,
    /// a farther radar); one being placed, and one with none installed, its type's.
    #[test]
    fn a_unit_in_play_shows_its_own_ranges_and_one_being_placed_its_types() {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-ranges-own-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let com = "[UNITINFO]\n{\nUnitName=COM;\nObjectname=COM;\nMaxDamage=1000;\nSightDistance=300;\nRadarDistance=400;\nWorkerTime=100;\nBuilder=1;\nCanMove=1;\nMaxVelocity=1;\nWeapon1=GUN;\n\
            [ENHANCEMENTS]\n{\n[SENSORS]\n{\nSlot=Back;\nBuildCostMetal=1;\nBuildTime=1;\nRadarDistance=600;\nSightDistance=100;\n}\n\
            [CANNON]\n{\nSlot=RCH;\nBuildCostMetal=1;\nBuildTime=1;\nWeapon1=LONGGUN;\n}\n}\n}\n";
        let guns = "[GUN]\n{\nname=Gun;\nrange=300;\nreloadtime=1;\n[DAMAGE]\n{\ndefault=10;\n}\n}\n[LONGGUN]\n{\nname=Long Gun;\nrange=900;\nreloadtime=1;\n[DAMAGE]\n{\ndefault=10;\n}\n}\n";
        for (path, text) in [("units/com.fbi", com), ("weapons/guns.tdf", guns)] {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let cells = 64u32;
        let n = (cells * cells) as usize;
        let map = ta_formats::tnt::TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![ta_formats::tnt::FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
        let players: Vec<ta_sim::PlayerSetup> = (0..2).map(|color| ta_sim::PlayerSetup { side: "ARM".into(), color, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::from_int(1000), energy: ta_sim::Fx::from_int(1000), ai: false }).collect();
        let mut sim = ta_sim::Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let com = sim.types.id("COM").unwrap();
        let id = sim.spawn_unit(com, 0, ta_sim::FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        let t = sim.types.get(com).clone();
        let reach = |sim: &ta_sim::Sim, unit: Option<&ta_sim::Unit>| weapon_reach(&t, unit, &sim.weapon_types);
        let radar = |sim: &ta_sim::Sim, unit: Option<&ta_sim::Unit>| display_ranges(&t, unit, &sim.weapon_types).into_iter().map(|r| (r.reach, r.radius)).collect::<Vec<_>>();
        // None installed: its type's.
        assert_eq!(reach(&sim, sim.unit(id)), 300.0);
        assert_eq!(radar(&sim, sim.unit(id)), [(Reach::Radar, 400.0), (Reach::Sight, 300.0)]);
        // Both installed (a tick of work each): its own.
        for (k, index) in [0u16, 1].into_iter().enumerate() {
            sim.step(&[ta_sim::Command::Order { player: 0, units: vec![id], order: ta_sim::Order::Enhance { index, remove: false }, queue: k > 0 }]);
        }
        for _ in 0..10 {
            sim.step(&[]);
        }
        let u = sim.unit(id).unwrap();
        assert_eq!(u.enhancements.len(), 2, "both installed");
        assert_eq!(reach(&sim, Some(u)), 900.0, "its gun as enhanced");
        assert_eq!(radar(&sim, Some(u)), [(Reach::Radar, 1000.0), (Reach::Sight, 400.0)], "its radar and sight as enhanced");
        // One of its kind being placed (no unit): the type's.
        assert_eq!(reach(&sim, None), 300.0);
        assert_eq!(radar(&sim, None), [(Reach::Radar, 400.0), (Reach::Sight, 300.0)]);
        // The overlays' entry for it reads it back while it is there.
        let entry = Ranged { type_id: com, unit: Some(id), at: Vec3::ZERO, weapons: false, power: Power::On, full: false };
        assert!(entry.unit.and_then(|id| sim.unit(id)).is_some_and(|u| u.enhancements.len() == 2));
    }

    #[test]
    fn captions_name_what_they_reach() {
        assert_eq!(Reach::Radar.caption(1500.0), "RADAR 1500");
        assert_eq!(Reach::Sight.caption(290.0), "SIGHT 290");
        assert_eq!(Reach::Sonar.caption(800.0), "SONAR 800");
        assert_eq!(Reach::RadarJam.caption(450.0), "JAMS 450");
        assert_eq!(Reach::Build.caption(136.0), "BUILD 136");
        assert_eq!(Reach::Arms.caption(1200.0), "WEAPON 1200");
    }

    /// Unit types and the weapons they carry, from FBI keys and a TDF of weapons (as [`types`]).
    fn armoury(units: &[(&str, &str)], weapons: &str) -> (Arc<ta_data::GameData>, ta_sim::UnitTypes, ta_sim::WeaponTypes) {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-ranges-armoury-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let files: Vec<(String, String)> = units
            .iter()
            .map(|(name, keys)| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=100;\nSightDistance=300;\n{keys}\n}}\n")))
            .chain([("weapons/all.tdf".to_string(), weapons.to_string())])
            .collect();
        for (path, text) in &files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = ta_sim::UnitTypes::compile(&data, &|_| None);
        let weapons = ta_sim::WeaponTypes::compile(&data);
        (data, types, weapons)
    }

    const WEAPONS: &str = "[LASER]{name=Light Laser; range=330; reloadtime=1; areaofeffect=8; [DAMAGE]{default=10;}}\
        [TWIN]{name=Twin Laser; range=330; reloadtime=1; areaofeffect=8; [DAMAGE]{default=10;}}\
        [DGUN]{name=Disintegrator; range=250; reloadtime=1; areaofeffect=36; noexplode=1; commandfire=1; [DAMAGE]{default=10;}}\
        [ANTI]{name=Anti Missile; range=32000; coverage=1500; interceptor=1; stockpile=1; reloadtime=1; [DAMAGE]{default=10;}}\
        [SHELL]{name=Plasma Cannon; range=650; reloadtime=1; areaofeffect=64; [DAMAGE]{default=10;}}\
        [NUKE]{name=Nuclear Missile; range=32000; reloadtime=1; areaofeffect=480; stockpile=1; [DAMAGE]{default=10;}}";

    /// Captions keep clear of each other and of the minimap's plate: each steps below the one in
    /// its way, then above, as far as past the plate; none where every place near it is taken.
    #[test]
    fn captions_step_round_each_other_and_past_the_minimap() {
        use egui::pos2;
        let room = Rect::from_min_max(pos2(0.0, 0.0), pos2(1600.0, 800.0));
        let size = EVec2::new(120.0, 20.0);
        let at = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), size);
        // Nothing in the way: where it was put.
        assert_eq!(plate_place(pos2(100.0, 100.0), size, room, &[]), Some(at(100.0, 100.0)));
        // Another's there: just below it; and below that one too, just above.
        assert_eq!(plate_place(pos2(100.0, 100.0), size, room, &[at(100.0, 100.0)]), Some(at(100.0, 123.0)));
        assert_eq!(plate_place(pos2(100.0, 100.0), size, room, &[at(100.0, 100.0), at(100.0, 123.0)]), Some(at(100.0, 77.0)));
        // Under the minimap's plate (as tall as the modern one): out below it.
        let minimap = Rect::from_min_max(pos2(50.0, 0.0), pos2(400.0, 222.0));
        let plate = plate_place(pos2(100.0, 0.0), size, room, &[minimap]).expect("a place below the minimap");
        assert!(plate.min.y > minimap.max.y, "{plate:?}");
        // Kept in the room at its foot.
        assert_eq!(plate_place(pos2(100.0, 790.0), size, room, &[]), Some(at(100.0, 780.0)));
        // Every place near it taken: none.
        assert_eq!(plate_place(pos2(100.0, 300.0), size, room, &[room]), None);
    }

    /// A range whose centre is behind the eye (a building below a low camera) still draws its rim
    /// where the rim crosses the view, as a weapon's plain ring does: with `+showranges` its weapons
    /// are drawn this way too, and their rings stayed on the screen.
    #[test]
    fn a_rim_crossing_the_view_is_drawn_with_its_centre_behind_the_eye() {
        use super::super::ground_line::{Lens, circle};
        let (_, _, weapons) = armoury(&[("TOWER", "Weapon1=LASER;")], WEAPONS);
        let laser = Reach::Weapon(weapons.by_name("LASER").unwrap().id);
        let mut camera = ta_render::Camera::new(glam::Vec2::new(1920.0, 1080.0));
        camera.focus = Vec3::new(4000.0, 0.0, 4000.0);
        camera.pitch = 15f32.to_radians();
        let lens = Lens::new(&camera, 1.0);
        let flat = |_: f32, _: f32| 0.0;
        let radius = 900.0;
        // (A centre behind the eye whose rim reaches into the view.)
        let centre = (1..120)
            .flat_map(|k| (0..16).map(move |a| (k, a)))
            .map(|(k, a)| {
                let angle = a as f32 * std::f32::consts::TAU / 16.0;
                camera.focus + Vec3::new(angle.cos(), 0.0, angle.sin()) * (k as f32 * 50.0)
            })
            .find(|&c| lens.project(Vec3::new(c.x, 2.0, c.z)).is_none() && !circle(&lens, &flat, c, radius, 2.0).is_empty())
            .expect("a centre behind the eye with its rim in view");
        let ctx = egui::Context::default();
        // (The interface's fonts: its caption is lettered in them.)
        crate::theme::install_compact(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(1920.0, 1080.0));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let canvas = Canvas { painter: ui.painter(), weapons: &weapons, lens, ground: &flat, free: screen, clock: 0.0, still: true, placed: Default::default(), waiting: Default::default() };
            draw(&canvas, centre, Range { reach: laser, radius }, Power::On, true);
            captions(&canvas);
        });
        output.textures_delta.clear();
        let lines = output.shapes.iter().filter(|s| matches!(&s.shape, Shape::Path(path) if path.points.len() > 1)).count();
        assert!(lines > 0, "the rim in view is drawn: {} shapes", output.shapes.len());
    }

    /// Every caption is lettered over every ring, clear of what stands over the units: two units'
    /// rings crossing, the second's ran through the first's words.
    #[test]
    fn captions_stand_over_every_ring() {
        use super::super::ground_line::Lens;
        let (_, _, weapons) = armoury(&[("TOWER", "Weapon1=LASER;")], WEAPONS);
        let laser = Reach::Weapon(weapons.by_name("LASER").unwrap().id);
        let mut camera = ta_render::Camera::new(glam::Vec2::new(1920.0, 1080.0));
        camera.focus = Vec3::new(4000.0, 0.0, 4000.0);
        let lens = Lens::new(&camera, 1.0);
        let flat = |_: f32, _: f32| 0.0;
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(1920.0, 1080.0));
        let card = std::cell::Cell::new(Rect::NOTHING);
        let run = |clear: Option<Rect>| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let canvas = Canvas { painter: ui.painter(), weapons: &weapons, lens, ground: &flat, free: screen, clock: 0.0, still: true, placed: std::cell::RefCell::new(clear.into_iter().collect()), waiting: Default::default() };
                for (k, reach) in [laser, Reach::Sight, Reach::Build].into_iter().enumerate() {
                    draw(&canvas, camera.focus + Vec3::X * 60.0 * k as f32, Range { reach, radius: 300.0 }, Power::On, true);
                }
                captions(&canvas);
                card.set(*canvas.placed.borrow().last().unwrap());
            });
            output.textures_delta.clear();
            let rings = output.shapes.iter().rposition(|s| matches!(&s.shape, Shape::Path(_) | Shape::LineSegment { .. })).unwrap();
            let words: Vec<usize> = output.shapes.iter().enumerate().filter(|(_, s)| matches!(s.shape, Shape::Text(_))).map(|(i, _)| i).collect();
            assert_eq!(words.len(), 3, "each captioned");
            assert!(words.iter().all(|&i| i > rings), "words at {words:?}, the last ring at {rings}");
            card.get()
        };
        // (And clear of what the canvas is told of: a lamp where the last caption stood.)
        let stood = run(None);
        assert!(!run(Some(stood)).intersects(stood));
    }

    /// The names of the blasts round the pointer stand clear of it: a ring smaller than the pointer
    /// had its name under it. Other ranges' captions do not mind the pointer (they would hop out of
    /// its way as it passes).
    #[test]
    fn a_blasts_name_stands_clear_of_the_pointer() {
        use super::super::ground_line::Lens;
        let (_, _, weapons) = armoury(&[("ART", "Weapon1=SHELL;")], WEAPONS);
        let shell = Reach::Blast(weapons.by_name("SHELL").unwrap().id);
        let mut camera = ta_render::Camera::new(glam::Vec2::new(1920.0, 1080.0));
        camera.focus = Vec3::new(4000.0, 0.0, 4000.0);
        let lens = Lens::new(&camera, 1.0);
        let flat = |_: f32, _: f32| 0.0;
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(1920.0, 1080.0));
        let plates = |ranges: &[Range], there: Option<Rect>| {
            let mut plates = Vec::new();
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let canvas = Canvas { painter: ui.painter(), weapons: &weapons, lens, ground: &flat, free: screen, clock: 0.0, still: true, placed: std::cell::RefCell::new(there.into_iter().collect()), waiting: Default::default() };
                for &range in ranges {
                    draw(&canvas, camera.focus, range, Power::On, true);
                }
                captions(&canvas);
                plates = canvas.placed.take();
            });
            output.textures_delta.clear();
            plates
        };
        let at = lens.project(camera.focus + Vec3::Y * 2.0).unwrap();
        let pointer = Rect::from_center_size(at, EVec2::splat(POINTER));
        // (Two, one over the other; and one over another caption that stands there already.)
        let small = Range { reach: shell, radius: 12.0 };
        let two = plates(&[small, Range { radius: 10.0, ..small }], None);
        for pair in [&two, &plates(&[small], Some(two[0]))] {
            let [first, second] = pair[..] else { panic!("each captioned: {pair:?}") };
            assert!(first.bottom() <= pointer.top() && second.bottom() <= first.top(), "{pair:?} over {pointer:?}");
            assert!(second.bottom() > pointer.top() - 1.5 * first.height(), "near it: {pair:?} over {pointer:?}");
        }
        assert!(plates(&[Range { reach: Reach::Build, ..small }], None)[0].intersects(pointer), "a constructor's is where its ring is");
    }

    /// TA's +showranges shows every range a unit has: each weapon's reach (one ring a distance;
    /// an anti-missile's the ground it protects, a nuclear missile's too however far), how far a
    /// constructor builds (not a factory: it builds where it stands), its sight and its sensors,
    /// the widest first. Whatever the choice of ranges, which shows the Commander's radar alone.
    #[test]
    fn showranges_lists_every_range_of_a_unit() {
        let (_, yard, weapons) = armoury(
            &[
                ("COM", "RadarDistance=700; WorkerTime=100; Builder=1; BuildDistance=120; CanMove=1; MaxVelocity=1; Weapon1=LASER; Weapon2=DGUN; Weapon3=ANTI;"),
                ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=LASER; Weapon2=TWIN;"),
                ("NANO", "WorkerTime=200; Builder=1; BuildDistance=400;"),
                ("SILO", "Weapon1=NUKE;"),
            ],
            WEAPONS,
        );
        let id = |name: &str| weapons.by_name(name).unwrap().id;
        let ranges = |name: &str| full_ranges(yard.by_name(name).unwrap(), None, &weapons).into_iter().map(|r| (r.reach, r.radius)).collect::<Vec<_>>();
        let com = yard.by_name("COM").unwrap();
        let build = (com.build_distance + com.radius).to_f32();
        assert!(build > 120.0, "its reach and its size: {build}");
        let mut expected = vec![(Reach::Interceptor, 1500.0), (Reach::Radar, 700.0), (Reach::Weapon(id("LASER")), 330.0), (Reach::Sight, 300.0), (Reach::Weapon(id("DGUN")), 250.0), (Reach::Build, build)];
        expected.sort_by(|a, b| b.1.total_cmp(&a.1));
        assert_eq!(ranges("COM"), expected);
        assert_eq!(ranges("TANK"), [(Reach::Weapon(id("LASER")), 330.0), (Reach::Sight, 300.0)], "two weapons of a reach, one ring");
        let nano = yard.by_name("NANO").unwrap();
        assert!(!nano.is_factory && nano.is_builder);
        assert_eq!(ranges("NANO"), [(Reach::Build, (nano.build_distance + nano.radius).to_f32()), (Reach::Sight, 300.0)]);
        assert_eq!(ranges("SILO"), [(Reach::Weapon(id("NUKE")), 32000.0), (Reach::Sight, 300.0)]);
        // The choice of ranges alone shows the Commander's radar and missile defence, not its guns.
        let chosen = shown_ranges(com, None, &weapons, ta_config::RangeOverlays::All).into_iter().map(|r| r.reach).collect::<Vec<_>>();
        assert_eq!(chosen, [Reach::Interceptor, Reach::Radar, Reach::Sight]);
        // Captions by the weapon's name.
        assert_eq!(label(Range { reach: Reach::Weapon(id("LASER")), radius: 330.0 }, &weapons), "LIGHT LASER 330");
        assert_eq!(label(Range { reach: Reach::Blast(id("NUKE")), radius: 240.0 }, &weapons), "NUCLEAR MISSILE · BLAST 240");
        assert_eq!(label(Range { reach: Reach::Radar, radius: 700.0 }, &weapons), "RADAR 700");
    }

    /// Round the pointer, the blast a shot of the selection's would make there: each weapon's
    /// that makes one, one ring a size, the widest first; not a pinpoint laser's, nor the
    /// D-gun's (it goes through what it meets), nor an anti-missile's.
    #[test]
    fn showranges_rings_the_blasts_of_the_selections_weapons() {
        let (data, yard, _) = armoury(
            &[
                ("COM", "WorkerTime=100; Builder=1; CanMove=1; MaxVelocity=1; Weapon1=LASER; Weapon2=DGUN; Weapon3=ANTI;"),
                ("ART", "CanMove=1; MaxVelocity=1; Weapon1=SHELL;"),
                ("ART2", "CanMove=1; MaxVelocity=1; Weapon1=SHELL; Weapon2=LASER;"),
                ("SILO", "Weapon1=NUKE;"),
            ],
            WEAPONS,
        );
        let types = Arc::new(yard);
        let cells = 64u32;
        let n = (cells * cells) as usize;
        let map = ta_formats::tnt::TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![ta_formats::tnt::FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
        let players: Vec<ta_sim::PlayerSetup> = (0..2).map(|color| ta_sim::PlayerSetup { side: "ARM".into(), color, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::from_int(1000), energy: ta_sim::Fx::from_int(1000), ai: false }).collect();
        let mut sim = ta_sim::Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let mut spawn = |name: &str, x: i64| {
            let kind = sim.types.id(name).unwrap();
            sim.spawn_unit(kind, 0, ta_sim::FxVec3::from_ints(x, 60, 300), 0, true).unwrap()
        };
        let (com, art, art2, silo) = (spawn("COM", 200), spawn("ART", 300), spawn("ART2", 400), spawn("SILO", 600));
        let id = |name: &str| sim.weapon_types.by_name(name).unwrap().id;
        let blasts = |units: &[UnitId]| blast_ranges(&sim, units.iter().filter_map(|&u| sim.unit(u))).into_iter().map(|r| (r.reach, r.radius)).collect::<Vec<_>>();
        assert!(blasts(&[com]).is_empty(), "a laser's pinpoint, the D-gun's path, an anti-missile: no blast");
        assert_eq!(blasts(&[art, art2]), [(Reach::Blast(id("SHELL")), 32.0)], "one ring a size");
        assert_eq!(blasts(&[com, art, silo]), [(Reach::Blast(id("NUKE")), 240.0), (Reach::Blast(id("SHELL")), 32.0)], "the widest first");
    }

    #[test]
    fn anti_missile_overlays_show_protection_instead_of_flight_range() {
        let mut unit = types(&[("PROTECTOR", "")]).types.remove(0);
        unit.weapons = std::array::from_fn(|s| (s == 0).then_some(0));
        for (keys, expected) in [("interceptor=1; stockpile=1; coverage=2000; range=32000;", 2000.0), ("interceptor=1; stockpile=1; coverage=500; range=32000;", 500.0), ("interceptor=1; stockpile=1; range=900;", 900.0), ("interceptor=2; coverage=400; range=500;", 400.0)] {
            let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
            data.weapons.push(ta_data::WeaponDef::from_tdf(&ta_formats::tdf::parse(&format!("[ANTI]{{{keys}}}")).sections[0]));
            let weapons = ta_sim::WeaponTypes::compile(&data);
            let shown = display_ranges(&unit, None, &weapons);
            assert!(shown.contains(&Range { reach: Reach::Interceptor, radius: expected }));
            assert!(!shown.iter().any(|r| r.radius == 32000.0));
            assert!(shown.contains(&Range { reach: Reach::Sight, radius: 300.0 }));
        }
        assert_eq!(Reach::Interceptor.caption(2000.0), "MISSILE DEFENCE 2000");
        // A range circle drawn with a weapon (TA: Escalation's `RANGE_*`: TA's class, no stock)
        // protects nothing: no missile defence shows.
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        data.weapons.push(ta_data::WeaponDef::from_tdf(&ta_formats::tdf::parse("[RANGE_1344]{ name=Range Ring; rendertype=4; range=1344; coverage=1856; interceptor=1; }").sections[0]));
        let weapons = ta_sim::WeaponTypes::compile(&data);
        assert!(display_ranges(&unit, None, &weapons).is_empty(), "a range ring is no missile defence");
        assert_eq!(weapon_reach(&unit, None, &weapons), 0.0, "nor a gun");
    }
}
