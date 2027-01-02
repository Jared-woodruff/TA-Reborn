//! Converts simulation state into render instances.
//!
//! The simulation ticks at 30 Hz; rendering runs at the display rate. Unit root transforms and
//! their scripts' piece animations are interpolated between the previous and current tick.
//! On top of the simulation's pose the scene adds motion for the eye alone (see [`Motion`]):
//! vehicles squat and dive on their suspension and lean out of turns, hovercraft and aircraft
//! bank into them (aircraft the steeper the harder they turn), gunships tip towards where they are going, ships roll on the swell and
//! submarines run at their depth; and every unit but a building rocks as its gun kicks it back
//! or a big blast near it shoves it away (see [`Jolt`], [`Scene::jolt`]); buildings play their
//! models' clips as they work and upgrade (see [`work`]). None of it feeds back into the game.

use crate::many;
use glam::{Mat4, Quat, Vec2, Vec3};
use rustc_hash::FxHashMap as HashMap;
use ta_render::model::{FLAG_BUILDING, FLAG_SELECTED};
use ta_render::{DrawInstance, ModelId, Renderer};
use ta_sim::{Locomotion, Sim, SimEvent, Unit, UnitId, UnitType};

mod feet;
mod footing;
mod recoil;
mod still;
mod walk;
mod work;

pub use feet::{Foot, Pad, walks};
pub use still::standing_pose;

const ANGLE_TO_RAD: f32 = std::f32::consts::TAU / 65536.0;
/// Seconds per simulation tick.
const TICK: f32 = 1.0 / 30.0;

/// Seconds of game time `alpha` of the way through tick `tick`, in f64: exact in a game of any
/// length (an f32 of the tick count loses the fraction of a tick within the first hours).
pub fn game_seconds(tick: u64, alpha: f32) -> f64 {
    (tick as f64 + alpha as f64) / 30.0
}

#[derive(Clone, Copy)]
struct Pose {
    pos: Vec3,
    heading: f32,
    pitch: f32,
    roll: f32,
}

impl Pose {
    fn of(u: &Unit) -> Pose {
        Pose {
            pos: Vec3::from_array(u.pos.to_f32()),
            heading: u.heading as f32 * ANGLE_TO_RAD,
            pitch: u.pitch as f32 * ANGLE_TO_RAD,
            roll: u.roll as f32 * ANGLE_TO_RAD,
        }
    }

    fn lerp(a: Pose, b: Pose, t: f32) -> Pose {
        let ang = |x: f32, y: f32| x + wrap(y - x) * t;
        Pose {
            pos: a.pos.lerp(b.pos, t),
            heading: ang(a.heading, b.heading),
            pitch: ang(a.pitch, b.pitch),
            roll: ang(a.roll, b.roll),
        }
    }

    /// Standing on the ground (as the simulation has it): on the ground as it is drawn (see
    /// [`drawn_ground`]), and a vehicle tilted with it as the simulation tilts it with its own
    /// (`ta_sim::Sim::settle`: the slope under its whole footprint), so that over a building's
    /// pad and the bank round it, as anywhere the drawn ground is not the simulation's, it
    /// rides the ground it is drawn on. What stands level (upright, big walkers:
    /// `ta_sim::UnitType::level`) stays level. And whether there is rock about it there, which it
    /// is lifted onto as it is drawn ([`Visual::stands`]).
    fn on_drawn_ground(mut self, ground: &Ground, t: &UnitType) -> (Pose, bool) {
        let p = self.pos;
        // (A ship gone ashore stands with its keel a little in it.)
        let keel = if t.goes_ashore { ta_sim::defs::KEEL_ASHORE.to_f32() } else { 0.0 };
        let Some(below) = ground.under(p + Vec3::Y * keel) else { return (self, false) };
        self.pos.y += ground.drawn(p.x, p.z) - below;
        let rock = |x: f32, z: f32| ground.rock.as_ref().is_some_and(|rock| rock.any(x, z));
        let mut climbs = rock(p.x, p.z);
        let pose = self.tilted(t, ground.world.sea_level.to_f32(), |x, z| {
            climbs |= rock(x, z);
            ground.drawn(x, z)
        });
        (pose, climbs)
    }

    /// A vehicle tilted with ground so high at (x, z), or with the sea where it floats.
    fn tilted(mut self, t: &UnitType, sea: f32, mut height: impl FnMut(f32, f32) -> f32) -> Pose {
        if !t.level() && (matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) || t.goes_ashore) {
            let (half_l, half_w) = (t.footprint.1.clamp(1, 8) as f32 * 8.0, t.footprint.0.clamp(1, 8) as f32 * 8.0);
            let (s, c) = self.heading.sin_cos();
            let (p, fwd, left) = (self.pos, Vec2::new(s, c) * half_l, Vec2::new(c, -s) * half_w);
            let mut h = |d: Vec2| {
                let g = height(p.x + d.x, p.z + d.y);
                if matches!(t.locomotion, Locomotion::Hover | Locomotion::Naval) { g.max(sea) } else { g }
            };
            self.pitch = -(h(fwd) - h(-fwd)).atan2(half_l * 2.0);
            self.roll = (h(left) - h(-left)).atan2(half_w * 2.0);
        }
        self
    }

    fn matrix(&self) -> Mat4 {
        Mat4::from_translation(self.pos)
            * Mat4::from_rotation_y(self.heading)
            * Mat4::from_rotation_x(self.pitch)
            * Mat4::from_rotation_z(self.roll)
    }
}

/// The steepest the ground tilts a vehicle (radians, about 29 degrees). The game tilts it by the
/// heights under its footprint: one straddling a cliff's edge would lie against the cliff's face
/// (60 degrees and more on The Pass), half into the rock.
const GROUND_TILT: f32 = 0.5;

fn ground_tilt(a: f32) -> f32 {
    a.clamp(-GROUND_TILT, GROUND_TILT)
}

/// The ground's height at world (`x`, `z`) as the terrain draws it: the simulation's heights
/// smoothed within a tolerance (`ta_render::terrain_surface`: a unit or so where units walk,
/// more on cliffs and spikes), levelled under buildings (`ta_render::terrain_pads`), drawn as
/// triangles split along the diagonal `ta_render::terrain::split_flipped` picks. (Without the
/// map's terrain loaded, the simulation's heights so split.)
pub fn drawn_ground(world: &ta_sim::world::World, x: f32, z: f32) -> f32 {
    if let Some(y) = ta_render::terrain::drawn_height(world.width, world.height, x, z) {
        return y;
    }
    simulated_ground(world, x, z)
}

/// The simulation's ground at world (`x`, `z`), drawn as the terrain draws its triangles.
fn simulated_ground(world: &ta_sim::world::World, x: f32, z: f32) -> f32 {
    let (fx, fz) = (x / 16.0, z / 16.0);
    let (x0, z0) = (fx.floor(), fz.floor());
    let (cx, cz) = (x0 as i32, z0 as i32);
    let v = |dx: i32, dz: i32| world.vertex_height(cx + dx, cz + dz).to_f32();
    ta_render::terrain::cell_height([v(0, 0), v(1, 0), v(0, 1), v(1, 1)], fx - x0, fz - z0)
}

/// How far up something at `p` that stands on the simulation's ground is drawn, so that it
/// stands on the drawn ground (see [`drawn_ground`]); 0 for what is off the ground (flying,
/// afloat) and wherever the two agree.
pub fn ground_offset(world: &ta_sim::world::World, p: Vec3) -> f32 {
    let ground = world.height_at(ta_sim::Fx::from_f32(p.x), ta_sim::Fx::from_f32(p.z)).to_f32();
    if (p.y - ground).abs() > 1.0 {
        return 0.0;
    }
    drawn_ground(world, p.x, p.z) - ground
}

/// The ground as it is drawn and as the simulation has it, for posing a battle's units all at
/// once: the drawn ground taken once (see [`drawn_ground`]) rather than asked for under its lock
/// five times for each of twenty thousand units, on every core.
pub(crate) struct Ground<'a> {
    world: &'a ta_sim::world::World,
    drawn: Option<std::sync::Arc<ta_render::terrain::HeightField>>,
    /// The rock that stands out of its hills, as it is seen now (see crags.rs).
    rock: Option<crate::crags::Rock>,
}

impl<'a> Ground<'a> {
    pub(crate) fn of(world: &'a ta_sim::world::World) -> Ground<'a> {
        Ground { world, drawn: ta_render::terrain::drawn_field(world.width, world.height), rock: crate::crags::rock_seen() }
    }

    /// As [`Ground::drawn`], for what walks or lies there: over the rock of a cliff.
    pub(crate) fn climbed(&self, x: f32, z: f32) -> f32 {
        let ground = self.drawn(x, z);
        ground + self.rock_over(Vec3::new(x, ground, z))
    }

    /// How far over the drawn ground the rock stands about `at`, a place on that, as it is seen now.
    fn rock_over(&self, at: Vec3) -> f32 {
        self.rock.as_ref().map_or(0.0, |rock| rock.over(at))
    }

    /// As [`drawn_ground`].
    pub(crate) fn drawn(&self, x: f32, z: f32) -> f32 {
        match &self.drawn {
            Some(field) => field.sample(x, z),
            None => simulated_ground(self.world, x, z),
        }
    }

    /// Conservative broad phase for a fragment's bounding sphere. Every cell under the
    /// sphere is covered, including its boundary vertices; triangles cannot exceed those
    /// vertices, nor the rock on them the most of it about them. Large mod fragments skip
    /// this shortcut rather than scanning a huge area.
    pub(crate) fn clear_above(&self, pos: Vec3, radius: f32, sea_floor: f32) -> bool {
        let bottom = pos.y - radius;
        if radius > 64.0 || bottom <= sea_floor {
            return false;
        }
        let x0 = ((pos.x - radius) / 16.0).floor() as i32;
        let x1 = ((pos.x + radius) / 16.0).floor() as i32 + 1;
        let z0 = ((pos.z - radius) / 16.0).floor() as i32;
        let z1 = ((pos.z + radius) / 16.0).floor() as i32 + 1;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let height = match &self.drawn {
                    Some(field) => field.vertex(x, z),
                    None => self.world.vertex_height(x, z).to_f32(),
                };
                if bottom <= height + self.rock.as_ref().map_or(0.0, |rock| rock.most_about(x, z)) {
                    return false;
                }
            }
        }
        true
    }

    /// As [`ground_offset`].
    pub(crate) fn offset(&self, p: Vec3) -> f32 {
        self.under(p).map_or(0.0, |ground| self.drawn(p.x, p.z) - ground)
    }

    /// The simulation's ground under `p` if it stands on it (within a unit; not flying nor
    /// afloat).
    fn under(&self, p: Vec3) -> Option<f32> {
        let ground = self.world.height_at(ta_sim::Fx::from_f32(p.x), ta_sim::Fx::from_f32(p.z)).to_f32();
        ((p.y - ground).abs() <= 1.0).then_some(ground)
    }
}

/// Whether a unit is a building that levels the drawn ground under it (see [`ground_pad`]): one
/// standing on land (not floating on the water nor standing in it).
fn levels_ground(sim: &Sim, u: &Unit, t: &UnitType) -> bool {
    let sea = sim.world.sea_level;
    t.locomotion == Locomotion::Static
        && u.occupied_origin.is_some()
        && !t.def.floater
        && t.def.min_water_depth <= 0.0
        && (sea <= ta_sim::Fx::ZERO || u.pos.y >= sea + ta_sim::Fx::HALF)
}

/// The ground a building levels under it as it is drawn (`ta_render::GroundPad`): its footprint,
/// at its base as the simulation has it (on the highest ground under the footprint, see
/// `ta_sim::world::World::footprint_top`), so that it stands on the ground all round rather than
/// hanging over it downhill. None for what is not a building on land.
pub fn ground_pad(sim: &Sim, u: &Unit) -> Option<ta_render::GroundPad> {
    let t = sim.types.get(u.type_id);
    let (x0, z0) = u.occupied_origin.filter(|_| levels_ground(sim, u, t))?;
    let (fx, fz) = (t.footprint.0 as i32, t.footprint.1 as i32);
    Some(ta_render::GroundPad { cells: [x0, z0, x0 + fx, z0 + fz], height: u.pos.y.to_f32(), tick: sim.tick })
}

/// An angle difference brought into -π..π.
fn wrap(a: f32) -> f32 {
    let d = a % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else if d < -std::f32::consts::PI {
        d + std::f32::consts::TAU
    } else {
        d
    }
}

/// A piece's state in the unit's script at one tick: offset, rotation, shown.
type PieceState = ([i32; 3], [i32; 3], bool);

/// How a unit carries itself, for the motion the scene adds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Body {
    /// Buildings, and walkers that stand level (their scripts do all their moving).
    Still,
    /// Tracked and wheeled vehicles: suspension.
    Vehicle,
    /// Hovercraft: floaty, banking into turns.
    Hover,
    /// Ships: the swell, heeling out of turns, bows up at speed; ashore, as the ground lies.
    Ship,
    /// Submarines: below the surface, as deep as they run (`UnitType::waterline`), steady.
    Submarine,
    /// Fighters and bombers: bank into turns, nose up to climb.
    Plane,
    /// Gunships, transports, air constructors: tip towards their motion, bob in the hover.
    Vtol,
}

impl Body {
    fn of(t: &UnitType) -> Body {
        match t.locomotion {
            Locomotion::Static => Body::Still,
            Locomotion::Ground if t.level() => Body::Still,
            Locomotion::Ground => Body::Vehicle,
            Locomotion::Hover => Body::Hover,
            Locomotion::Naval if t.waterline.is_zero() => Body::Ship,
            Locomotion::Naval => Body::Submarine,
            Locomotion::Air if t.is_plane() => Body::Plane,
            Locomotion::Air => Body::Vtol,
        }
    }
}

/// Jolts ([`Jolt`]): how fast a jolted body swings back (radians a second), how soon it
/// settles (its damping ratio: a few swings, each smaller), and the most it swings (radians).
const JOLT_OMEGA: f32 = 13.0;
const JOLT_ZETA: f32 = 0.3;
const JOLT_MOST: f32 = 0.09;
/// How hard a gun kicks back for the damage of its shot over how heavy the unit is (its health
/// stands for its weight: a Krogoth shrugs off what rocks a Stumpy), and the most one shot kicks
/// (radians a second); what of that each kind of weapon gives: shells all of it, plasma bolts
/// less, missiles a little, lasers and bombs none.
const RECOIL: f32 = 9.0;
const RECOIL_MOST: f32 = 0.9;
/// Blasts big enough to shove the units round them (their area of effect and damage), how
/// far they reach (times their area of effect), how hard they shove (for their damage over
/// the unit's weight, as a gun), and how many of a tick's biggest are felt.
const BLAST_AREA: f32 = 24.0;
const BLAST_DAMAGE: f32 = 60.0;
const BLAST_REACH: f32 = 2.5;
const BLAST: f32 = 1.2;
const BLASTS: usize = 24;

/// How heavy a unit is to a jolt: its health (at least a light unit's).
fn weight(t: &UnitType) -> f32 {
    t.max_health.to_f32().max(200.0)
}

/// What share of a gun's kick a weapon gives.
fn recoil_share(w: &ta_sim::WeaponType) -> f32 {
    kick_share(w.def.beam_weapon, w.def.render_type, w.trajectory)
}

/// What share of a gun's kick a weapon of this kind gives: none for a beam (a laser or lightning
/// as TA draws it, whether or not its data calls it a beam weapon) or a dropped bomb; the most
/// for a shell lobbed on an arc.
fn kick_share(beam: bool, drawn: ta_data::RenderType, trajectory: ta_sim::Trajectory) -> f32 {
    if beam || matches!(drawn, ta_data::RenderType::Laser | ta_data::RenderType::Lightning) {
        return 0.0;
    }
    match trajectory {
        ta_sim::Trajectory::Ballistic => 1.0,
        ta_sim::Trajectory::Straight => 0.45,
        ta_sim::Trajectory::Guided => 0.2,
        ta_sim::Trajectory::Dropped => 0.0,
    }
}

/// A push of strength `k` (radians a second) from the direction `towards` (world, along the
/// ground) on a unit facing `heading`: its pitch and roll kicks. The side towards it lifts as the
/// unit is pushed from it, the nose for a push from ahead (positive pitch dips the nose, positive
/// roll lifts the left side, the model's +x).
fn push(heading: f32, towards: Vec2, k: f32) -> (f32, f32) {
    let length = towards.length();
    if length < 1e-3 {
        return (0.0, 0.0);
    }
    let towards = towards / length;
    let (s, c) = heading.sin_cos();
    let (ahead, left) = (towards.dot(Vec2::new(s, c)), towards.dot(Vec2::new(c, -s)));
    (-ahead * k, left * k)
}

/// A body rocked by jolts (for the eye alone): a gun kicking it back, a blast shoving it. Its
/// pitch and roll swing back to rest on a lively spring, on top of whatever else moves it.
#[derive(Clone, Copy, Default)]
struct Jolt {
    pitch: Spring,
    roll: Spring,
    /// Pitch and roll at the tick before.
    before: (f32, f32),
}

impl Jolt {
    fn kick(&mut self, (pitch, roll): (f32, f32)) {
        self.pitch.v += pitch;
        self.roll.v += roll;
    }

    fn tick(&mut self) {
        self.before = (self.pitch.x, self.roll.x);
        self.pitch.step(0.0, JOLT_OMEGA, JOLT_ZETA);
        self.roll.step(0.0, JOLT_OMEGA, JOLT_ZETA);
        // (Kick on kick, as a rapid gun's, never tips it over.)
        self.pitch.x = self.pitch.x.clamp(-JOLT_MOST, JOLT_MOST);
        self.roll.x = self.roll.x.clamp(-JOLT_MOST, JOLT_MOST);
    }

    /// Its pitch and roll `alpha` of the way through the tick.
    fn at(&self, alpha: f32) -> (f32, f32) {
        (self.before.0 + (self.pitch.x - self.before.0) * alpha, self.before.1 + (self.roll.x - self.before.1) * alpha)
    }
}

/// A damped spring, stepped a tick at a time.
#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    /// Towards `target` at natural frequency `omega` (radians a second) and damping ratio
    /// `zeta`, over one tick (semi-implicit Euler in two halves).
    fn step(&mut self, target: f32, omega: f32, zeta: f32) {
        let h = TICK * 0.5;
        for _ in 0..2 {
            self.v += (omega * omega * (target - self.x) - 2.0 * zeta * omega * self.v) * h;
            self.x += self.v * h;
        }
    }
}

/// How steeply an aircraft banks as it turns its hardest at its top speed, times its BankScale (radians):
/// a plane (34 degrees, what the simulation gives it), one that hovers (20 degrees at most, besides
/// its tipping towards where it goes), and a construction aircraft, which flies to its work as a plane
/// does (29).
const PLANE_BANK: f32 = 0.6;
const VTOL_BANK: f32 = 0.35;
const CONSTRUCTOR_BANK: f32 = 0.5;

/// The motion the scene adds to a unit's pose: its pitch and roll as springs chasing what its
/// movement asks for (the terrain's tilt under it, eased, and the leans of speeding up, braking
/// and turning), a tick at a time; and the swell and hover bob, as they are at the moment drawn.
#[derive(Clone, Copy)]
struct Motion {
    body: Body,
    pitch: Spring,
    roll: Spring,
    /// Pitch and roll at the tick before (the springs hold the last tick's).
    before: (f32, f32),
    /// Velocity at the last tick (world units a tick).
    vel: Vec3,
    /// Its own phase for the swell and the bob.
    seed: f32,
    /// How much the swell moves it (small boats more).
    swell: f32,
    /// How far below the surface it rides: the waterline a submarine runs at; a ship's draft
    /// (TA's hulls end at the water plane, and seen floating on it they would sit on glass).
    depth: f32,
    /// How far a ship is afloat (1) or ashore (0), at the tick before and this one: one that goes
    /// ashore (`UnitType::goes_ashore`) leaves the swell behind as it comes out of the water, and
    /// takes it up again as it goes back in, over [`BEACHING_TICKS`]. 1 for everything else.
    afloat: [f32; 2],
    /// How far over the water the hull of such a ship hangs, at the tick before and this one: afloat
    /// it is drawn as much lower ([`floats_on`]). 0 for everything else.
    hangs: [f32; 2],
    /// How far aircraft bank (the unit's BankScale).
    bank: f32,
    /// It hovers, but flies where it points (a construction aircraft): it banks by [`CONSTRUCTOR_BANK`].
    nose_first: bool,
    /// How fast it turns at most (radians a tick).
    turns: f32,
    /// The speed it comes round in a turn at (`UnitType::turning_speed`, px a tick).
    turning: f32,
    /// In the air (not landed on the ground).
    flying: bool,
    /// Not yet tracking (new, or moved in a jump).
    fresh: bool,
    /// Whether jolts rock it (anything but a building), and how they do.
    rocks: bool,
    jolt: Jolt,
}

/// Ticks a ship that goes ashore takes from lying on the swell to standing on the ground.
const BEACHING_TICKS: f32 = 20.0;

impl Motion {
    fn new(u: &Unit, t: &UnitType) -> Motion {
        let seed = (u.id.slot as f32 * 0.618_034).fract() * std::f32::consts::TAU;
        let body = Body::of(t);
        Motion {
            body,
            pitch: Spring::default(),
            roll: Spring::default(),
            before: (0.0, 0.0),
            vel: Vec3::ZERO,
            seed,
            swell: (20.0 / t.radius.to_f32().max(1.0)).clamp(0.3, 1.0),
            depth: match body {
                Body::Submarine => t.waterline.to_f32(),
                // (Its draft, by its own `WaterLine` where it says one: the Sea Serpents' 3.)
                Body::Ship if t.def.water_line > 0.0 => t.def.water_line as f32,
                Body::Ship => (1.0 + t.radius.to_f32() * 0.035).min(3.0),
                _ => 0.0,
            },
            afloat: [1.0; 2],
            hangs: [0.0; 2],
            bank: t.def.bank_scale.clamp(0.0, 2.0) as f32,
            nose_first: t.is_air_constructor(),
            turns: t.flight_turn_rate() as f32 * ANGLE_TO_RAD,
            turning: t.turning_speed().to_f32(),
            flying: false,
            fresh: true,
            rocks: t.locomotion != Locomotion::Static,
            jolt: Jolt::default(),
        }
    }

    /// Tells a ship that goes ashore whether it is in the water, and how far over its base the hull it
    /// floats on ends, a tick at a time (`jump`: as it is).
    fn beach(&mut self, wet: bool, hull: f32, jump: bool) {
        let to = if wet { 1.0 } else { 0.0 };
        let hangs = hull.max(0.0);
        (self.afloat, self.hangs) = if jump || self.fresh {
            ([to; 2], [hangs; 2])
        } else {
            ([self.afloat[1], step_towards(self.afloat[1], to, 1.0 / BEACHING_TICKS)], [self.hangs[1], hangs])
        };
    }

    /// Follows the unit over the tick from `prev` to `cur` (`jump`: they are not a tick apart).
    fn tick(&mut self, prev: Pose, cur: Pose, u: &Unit, jump: bool) {
        if jump {
            self.jolt = Jolt::default();
        } else if self.rocks {
            self.jolt.tick();
        }
        if self.body == Body::Still {
            return;
        }
        let vel = cur.pos - prev.pos;
        // Carried, just built, placed or moved in a jump (a replay seek, a rescue from a stuck
        // spot): start again from the pose as it is.
        if jump || u.carried_by.is_some() || !u.is_complete() || vel.length_squared() > 40.0 * 40.0 {
            self.fresh = true;
        }
        let acc = if self.fresh { Vec3::ZERO } else { vel - self.vel };
        self.vel = vel;
        self.flying = !u.landed && self.body.is_air();
        let (s, c) = cur.heading.sin_cos();
        let (fwd, left) = (Vec3::new(s, 0.0, c), Vec3::new(c, 0.0, -s));
        let (v_f, v_l) = (vel.dot(fwd), vel.dot(left));
        let (a_f, a_l) = (acc.dot(fwd), acc.dot(left));
        // Sideways acceleration of something going where it points (positive to its left, the
        // model's +x), from how fast it turns: steadier than differencing positions.
        let yaw = if self.fresh { 0.0 } else { wrap(cur.heading - prev.heading) };
        let turn = yaw * v_f;
        // How hard an aircraft turns as it flies, of the hardest it can at its top speed (positive to
        // its left). One that hovers slides off backwards as it turns round, and banks from the
        // first; a gunship strafing keeps its nose on its target: only its way ahead counts.
        let flown = if self.body == Body::Plane || u.strafe.is_some() { v_f.max(0.0) } else { v_f.hypot(v_l) };
        let hard = (yaw / self.turns.max(1e-4)).clamp(-1.0, 1.0) * (flown / self.turning.max(0.1)).clamp(0.0, 1.0);
        // (Positive pitch dips the nose; positive roll lifts the left side.) The ground tilts a
        // vehicle at most `GROUND_TILT` (see there).
        let ground = ground_tilt;
        let (pitch, roll, omega, zeta) = match self.body {
            Body::Still => unreachable!(),
            // Squats as it speeds up, dives as it brakes, leans out of turns; the ground's tilt
            // taken up on the springs.
            Body::Vehicle => (ground(cur.pitch) - (a_f * 1.8).clamp(-0.05, 0.05), ground(cur.roll) + (turn * 0.45).clamp(-0.05, 0.05), 12.0, 0.45),
            // On its cushion: noses up a little as it speeds up, banks gently into turns, and
            // settles without swinging (the small corrections of its steering must not set it
            // rocking).
            Body::Hover => (ground(cur.pitch) - (a_f * 1.0).clamp(-0.04, 0.04), ground(cur.roll) - (turn * 0.9).clamp(-0.07, 0.07), 6.0, 0.9),
            // Bow up at speed, heeling out of turns; the less, and the more as the ground lies, the
            // farther it is out of the water (where the ground tilts nothing).
            Body::Ship => {
                let k = self.afloat[1];
                (ground(cur.pitch) - (v_f * 0.012).clamp(-0.05, 0.05) * k, ground(cur.roll) + (turn * 0.3).clamp(-0.06, 0.06) * k, 12.0 - 9.0 * k, 0.6 - 0.2 * k)
            }
            Body::Submarine => (0.0, 0.0, 3.0, 0.8),
            // Banks into turns (whatever roll the game gives it), noses up to climb: as steeply as
            // the turn asks for, and at least by how hard it turns for what it is. (By the first
            // alone a bomber, slow to turn, came about at 10 degrees, which from above is flat.)
            Body::Plane => {
                let climb = vel.y.atan2(Vec2::new(vel.x, vel.z).length().max(1.0));
                (-(climb * 0.8).clamp(-0.35, 0.35), -((turn * 0.75).abs().max((hard * PLANE_BANK).abs()).copysign(yaw) * self.bank).clamp(-0.9, 0.9), 5.0, 0.9)
            }
            // Tips towards where it is going and how it is speeding up, and banks into its turns. (Flying
            // where it points, what pulls it sideways is its turn: banked for once, not leant into again.)
            Body::Vtol if self.flying => ((v_f * 0.018 + a_f * 1.0).clamp(-0.25, 0.25), -((v_l * 0.018 + if self.nose_first { 0.0 } else { a_l }) * self.bank).clamp(-0.25, 0.25) - hard * if self.nose_first { CONSTRUCTOR_BANK } else { VTOL_BANK } * self.bank.min(1.0), 4.5, 0.55),
            Body::Vtol => (ground(cur.pitch), ground(cur.roll), 6.0, 0.8),
        };
        if self.fresh {
            self.pitch = Spring { x: pitch, v: 0.0 };
            self.roll = Spring { x: roll, v: 0.0 };
            self.before = (pitch, roll);
            self.fresh = false;
            return;
        }
        self.before = (self.pitch.x, self.roll.x);
        self.pitch.step(pitch, omega, zeta);
        self.roll.step(roll, omega, zeta);
    }

    /// Applies the motion to a pose drawn `alpha` of the way through the tick, `time` seconds
    /// into the game (for the swell and the bob), and its jolts over that.
    fn apply(&self, pose: &mut Pose, alpha: f32, time: f64) {
        self.apply_body(pose, alpha, time);
        if self.rocks {
            let (pitch, roll) = self.jolt.at(alpha);
            pose.pitch += pitch;
            pose.roll += roll;
        }
    }

    fn apply_body(&self, pose: &mut Pose, alpha: f32, time: f64) {
        if self.body == Body::Still || self.fresh {
            return;
        }
        pose.pitch = self.before.0 + (self.pitch.x - self.before.0) * alpha;
        pose.roll = self.before.1 + (self.roll.x - self.before.1) * alpha;
        // (The part of a period taken in f64: as smooth after days as in the first minute.)
        let wave = |period: f32, phase: f32| ((time / period as f64).fract() as f32 * std::f32::consts::TAU + phase).sin();
        let s = self.seed;
        match self.body {
            Body::Ship => {
                // One swell across the sea: neighbours rock alike, a fleet not quite in step.
                let phase = pose.pos.x * 0.004 + pose.pos.z * 0.003 + s * 0.35;
                let afloat = self.afloat[0] + (self.afloat[1] - self.afloat[0]) * alpha;
                let hangs = self.hangs[0] + (self.hangs[1] - self.hangs[0]) * alpha;
                let k = self.swell * afloat;
                pose.roll += 0.035 * k * wave(4.1, phase);
                pose.pitch += 0.02 * k * wave(5.3, phase * 1.3 + 1.0);
                pose.pos.y += 0.8 * k * wave(4.6, phase * 0.9 + 2.0) - (self.depth + hangs) * afloat;
            }
            Body::Submarine => pose.pos.y -= self.depth,
            Body::Hover => {
                pose.pos.y += 0.5 * wave(2.3, s);
                pose.pitch += 0.006 * wave(3.1, s * 1.7);
                pose.roll += 0.008 * wave(2.7, s * 2.3);
            }
            Body::Vtol if self.flying => {
                pose.pos.y += 1.2 * wave(3.2, s);
                pose.pitch += 0.012 * wave(3.9, s * 1.3);
                pose.roll += 0.018 * wave(3.4, s * 2.1);
            }
            _ => {}
        }
    }
}

impl Body {
    fn is_air(self) -> bool {
        matches!(self, Body::Plane | Body::Vtol)
    }
}

/// Client-side render state per unit.
struct Visual {
    /// The unit it is of (its slot may go to another unit once it is gone).
    id: UnitId,
    /// Where it stands on the ground as it is drawn, at the tick before and at this one; and whether there is rock about it
    /// there, which it is drawn up on ([`Visual::stands`]).
    prev: Pose,
    cur: Pose,
    climbs: [bool; 2],
    matrices: Vec<Mat4>,
    model: Option<ModelId>,
    motion: Motion,
    /// The script's piece states at the tick before `anim_tick` and at it, for animation
    /// between ticks (kept for units drawn: read when drawn).
    anim_prev: Vec<PieceState>,
    anim_cur: Vec<PieceState>,
    anim_tick: Option<u64>,
    /// Its player's colour.
    team: u32,
    /// The tick `matrices` were last posed at.
    drawn: Option<u64>,
    /// Its health at the last tick, and the last hit it took (tick, how hard 0..1): it
    /// flashes as it is hit.
    health: ta_sim::Fx,
    hit: (u64, f32),
    /// How far it has driven and turned all told, at the tick before and this one (for its
    /// treads).
    travel: [[f32; 2]; 2],
    /// A walker's legs in step with the ground (see [`walk`]).
    walk: walk::Walker,
    /// Its model's clips as it works and upgrades (see [`work`]).
    work: work::Worker,
    /// How far its lights are on (1) or out (0), at the tick before and this one: on while it
    /// works (see [`lights_target`]), coming on and going out over [`LIGHTS_TICKS`].
    lights: [f32; 2],
    /// Its guns' kicks as drawn (see [`recoil`]).
    recoil: recoil::Recoil,
}

impl Visual {
    /// How much of the rock about it lifts it, `alpha` of the way through the tick: all or none, as at the ticks' ends.
    fn on_rock(&self, alpha: f32) -> f32 {
        let [before, now] = self.climbs.map(|on| on as u8 as f32);
        before + (now - before) * alpha
    }

    /// Where it stands `alpha` of the way through the tick: up on the rock about it, as far `over` the ground as that is now.
    /// (It comes out of its hill as the view comes near, with the battle stopped too: the poses of the ticks know nothing of
    /// it.)
    fn stands(&self, alpha: f32, over: impl Fn(Vec3) -> f32) -> Pose {
        let mut pose = Pose::lerp(self.prev, self.cur, alpha);
        if self.climbs != [false; 2] {
            pose.pos.y += over(pose.pos) * self.on_rock(alpha);
        }
        pose
    }

    /// What `stands` there as it is drawn, `time` seconds into the game: as its motion has it, and leaning with the rock.
    fn pose(&self, stands: Pose, ground: &Ground, t: &UnitType, alpha: f32, time: f64) -> Pose {
        let mut pose = stands;
        self.motion.apply(&mut pose, alpha, time);
        if self.climbs != [false; 2] && ground.rock.as_ref().is_some_and(|rock| rock.shows()) {
            let sea = ground.world.sea_level.to_f32();
            let (bare, up) = (stands.tilted(t, sea, |x, z| ground.drawn(x, z)), stands.tilted(t, sea, |x, z| ground.climbed(x, z)));
            let more = |up: f32, bare: f32| (ground_tilt(up) - ground_tilt(bare)) * self.on_rock(alpha);
            pose.pitch += more(up.pitch, bare.pitch);
            pose.roll += more(up.roll, bare.roll);
        }
        pose
    }
}

/// Ticks a unit's lights take to come on or go out, all the way (a third of a second): a
/// building short of power, paid one tick and not the next, glows at half strength rather
/// than flickering.
const LIGHTS_TICKS: f32 = 10.0;

/// Whether a unit's lights are on: while it works (`Sim::working`: finished, switched on or
/// not switchable, its upkeep paid, neither stunned nor carried). A metal maker switched off or
/// short of energy, a radar tower unpowered, anything an EMP stuns goes dark.
fn lights_target(sim: &Sim, u: &Unit) -> f32 {
    if sim.working(u) { 1.0 } else { 0.0 }
}

/// `from` moved towards `to` by `step` at most.
fn step_towards(from: f32, to: f32, step: f32) -> f32 {
    if from < to { (from + step).min(to) } else { (from - step).max(to) }
}

/// How far lights at `lights` (the tick before and this one, 1 on) are out, `alpha` of the way
/// between the ticks: 0 lit to 255 dark (the flags' bits 24-31).
fn lights_out(lights: [f32; 2], alpha: f32) -> u32 {
    let on = lights[0] + (lights[1] - lights[0]) * alpha.clamp(0.0, 1.0);
    ((1.0 - on.clamp(0.0, 1.0)) * 255.0).round() as u32
}

/// A model piece's extent in its own space, in world units: the faces it draws (not its
/// selection plate), or none when it draws nothing.
#[derive(Clone, Copy, Debug)]
pub struct PieceBounds {
    pub min: Vec3,
    pub max: Vec3,
}

/// Actual visible vertices of a piece, shared by every fragment of that model. A bounding
/// box's empty corners are not a contact surface: tumbling a slanted piece onto such a corner
/// would leave the mesh floating. Selection plates and unused vertices do not touch ground.
#[derive(Debug)]
pub(crate) struct PieceSurface {
    pub(crate) points: Box<[Vec3]>,
    pub(crate) radius: f32,
}

impl PieceSurface {
    fn new(points: Vec<Vec3>) -> Option<std::sync::Arc<Self>> {
        let radius = points.iter().map(|p| p.length_squared()).fold(0.0, f32::max).sqrt();
        (!points.is_empty()).then(|| std::sync::Arc::new(Self { points: points.into_boxed_slice(), radius }))
    }

    pub(crate) fn of_render(library: &ta_render::model::ModelLibrary, model: ModelId) -> Vec<Option<std::sync::Arc<Self>>> {
        // Use the stable base mesh with its repaired forms/caps. Reborn's optional detail
        // adds decorative plate/bolt offsets; a change of its screen-size LOD must not move
        // a settled fragment or alter its contact geometry.
        let mut pieces = vec![Vec::new(); library.info(model).pieces.len()];
        let mut seen = vec![std::collections::HashSet::new(); pieces.len()];
        for (piece, point) in library.corners(model) {
            let i = piece as usize;
            if i < pieces.len() && seen[i].insert(point.to_array().map(f32::to_bits)) {
                pieces[i].push(point);
            }
        }
        pieces.into_iter().map(Self::new).collect()
    }

    #[cfg(test)]
    pub(crate) fn of(m: &ta_formats::model3do::Model3do) -> Vec<Option<std::sync::Arc<Self>>> {
        m.pieces.iter().map(|p| {
            let mut used = vec![false; p.vertices.len()];
            for (i, prim) in p.primitives.iter().enumerate() {
                if Some(i) == p.selection_primitive || prim.indices.len() < 3 {
                    continue;
                }
                for &v in &prim.indices {
                    if let Some(used) = used.get_mut(v as usize) {
                        *used = true;
                    }
                }
            }
            let vertices: Vec<Vec3> = p.vertices.iter().zip(used).filter(|(_, used)| *used).map(|(v, _)| {
                Vec3::new(v[0] as f32, v[1] as f32, -(v[2] as f32)) / ta_formats::model3do::FIXED_ONE
            }).collect();
            Self::new(vertices)
        }).collect()
    }
}

/// How far a vehicle (on wheels or tracks: not a walker, nor what stands level) is drawn raised
/// over where the battle stands it: as far as its model, standing as its script leaves it once
/// built, hangs below its origin (none, as most, that do not). TA drew a unit over the ground,
/// whatever of it lay below: the Weasel's wheels go 5.5 below its origin, and drawn in the ground
/// they were lost in it, the hull on the grass, where TA showed them whole.
fn ride_height(t: &UnitType, bounds: &[Option<PieceBounds>], pose: &[Mat4], m: &ta_formats::model3do::Model3do) -> Option<f32> {
    if t.locomotion != Locomotion::Ground || t.level() || feet::walks(t) {
        return None;
    }
    let (_, lowest) = lowest_piece(bounds, pose, m)?;
    // (Within a unit of the ground, as drawn: nothing to see.)
    (lowest < -1.0).then_some(-lowest)
}

/// The piece of a model standing in `pose` that comes lowest, and how low that is (none of what its
/// script hides, nor its guns' flashes and the like).
fn lowest_piece(bounds: &[Option<PieceBounds>], pose: &[Mat4], m: &ta_formats::model3do::Model3do) -> Option<(usize, f32)> {
    bounds
        .iter()
        .zip(pose)
        .zip(&m.pieces)
        .enumerate()
        .filter(|(_, ((_, at), p))| **at != Mat4::ZERO && !feet::is_effect(&p.name))
        .filter_map(|(k, ((b, at), _))| {
            let b = b.as_ref()?;
            let corner = |k: usize| Vec3::new(if k & 1 == 0 { b.min.x } else { b.max.x }, if k & 2 == 0 { b.min.y } else { b.max.y }, if k & 4 == 0 { b.min.z } else { b.max.z });
            Some((k, (0..8).map(|c| at.transform_point3(corner(c)).y).fold(f32::INFINITY, f32::min)))
        })
        .filter(|(_, low)| low.is_finite())
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The piece a ship that goes ashore (`UnitType::goes_ashore`) floats on, its hull as its script leaves
/// it once built, and how far from that piece's own origin (up) the hull ends. Afloat the ship is drawn
/// as far down as that hangs over the water ([`Motion::beach`]): TA: Escalation's walking ships are
/// modelled standing up on their legs, and their scripts lower the hull into the water as they come back
/// to it, not before they have once been ashore. Fresh from its yard one hung 14 to 17 px over the sea,
/// which TA's view from above hardly showed.
fn floats_on(t: &UnitType, bounds: &[Option<PieceBounds>], pose: &[Mat4], m: &ta_formats::model3do::Model3do) -> Option<(usize, f32)> {
    let (piece, low) = lowest_piece(bounds, pose, m).filter(|_| t.goes_ashore)?;
    Some((piece, low - pose[piece].w_axis.y))
}

impl PieceBounds {
    /// Every piece's bounds (model space has z negated, as the renderer loads it).
    pub(crate) fn of(m: &ta_formats::model3do::Model3do) -> Vec<Option<PieceBounds>> {
        let one = ta_formats::model3do::FIXED_ONE;
        m.pieces
            .iter()
            .map(|p| {
                let mut b: Option<PieceBounds> = None;
                for (k, prim) in p.primitives.iter().enumerate() {
                    if Some(k) == p.selection_primitive || prim.indices.len() < 3 {
                        continue;
                    }
                    for &i in &prim.indices {
                        let Some(v) = p.vertices.get(i as usize) else { continue };
                        let v = Vec3::new(v[0] as f32 / one, v[1] as f32 / one, -(v[2] as f32) / one);
                        b = Some(match b {
                            Some(b) => PieceBounds { min: b.min.min(v), max: b.max.max(v) },
                            None => PieceBounds { min: v, max: v },
                        });
                    }
                }
                b
            })
            .collect()
    }
}

/// The player colour a unit is drawn in: its owner's, or of one a weapon took over and left its colours,
/// the one it had ([`Sim::wears`]).
pub(crate) fn colour_worn(sim: &Sim, u: &ta_sim::Unit) -> u32 {
    sim.players.get(sim.wears(u) as usize).map_or(0, |p| p.color as u32)
}

/// What the scene last showed of a unit gone this tick (see [`Scene::take_departed`]).
pub struct Remnant {
    pub model: ModelId,
    /// World matrices of its pieces as last drawn (hidden pieces zero).
    pub pieces: Vec<Mat4>,
    /// Where it stood, faced and leant at the last tick (its pieces' root).
    pub root: Mat4,
    /// Its velocity at the end (world units a second).
    pub velocity: Vec3,
    pub team: u32,
    /// In the air (not landed).
    pub flying: bool,
}

/// Ticks a unit let go whole again takes to be drawn whole: its frame lingers as it was left for
/// the first second (`MENDED_HOLD`), then fills back in over the next.
const MENDED_TICKS: u32 = 60;
const MENDED_HOLD: u32 = 30;
/// Ticks a frame laid flares for (a second), and how it fades: at its brightest at once, gone
/// smoothly by the end.
const FLARE_TICKS: u32 = 30;

fn flare(ticks: f32) -> f32 {
    let k = 1.0 - (ticks / FLARE_TICKS as f32).clamp(0.0, 1.0);
    k * k
}

#[derive(Default)]
pub struct Scene {
    /// Per unit slot of the simulation, the unit there and how it is drawn (twenty thousand
    /// units: looked up by place, not hashed, and gone through on all cores).
    visuals: Vec<Option<Visual>>,
    /// Unit type id → render model id.
    models: HashMap<usize, Option<ModelId>>,
    enemy_models: HashMap<usize, Option<ModelId>>,
    /// Cosmetic reference side: the local player, watched replay side, or side zero.
    pub skin_viewer: u8,
    /// The tick of the last [`Scene::after_tick`].
    last_tick: Option<u64>,
    /// Units gone at the last tick, as they were last drawn (for what is left of them).
    departed: rustc_hash::FxHashMap<UnitId, Remnant>,
    /// Unit type id → its model's pieces' bounds.
    bounds: HashMap<usize, std::sync::Arc<Vec<Option<PieceBounds>>>>,
    /// Ground unit type id → the feet its model stands on (see [`feet`]).
    feet: HashMap<usize, std::sync::Arc<Vec<Foot>>>,
    /// Big walkers the ground no longer tilts (without `Upright=1`) → their legs, which bring
    /// their feet to the ground (see [`footing`]).
    footing: HashMap<usize, std::sync::Arc<Vec<footing::Leg>>>,
    /// Vehicles whose models hang below where they stand → how far they are drawn raised
    /// ([`ride_height`]).
    ride: HashMap<usize, f32>,
    /// Ships that go ashore → the piece each floats on, and how far from its origin the hull ends
    /// ([`floats_on`]).
    hulls: HashMap<usize, (usize, f32)>,
    /// Loaded once per unit type, shared by its thrown debris instead of copied per fragment.
    surfaces: HashMap<usize, Vec<Option<std::sync::Arc<PieceSurface>>>>,
    /// Perspective: the unit seen from inside and the eye; its pieces the eye is in, or within
    /// the margin of, are not drawn.
    pub hide_near: Option<(UnitId, Vec3, f32)>,
    /// Walkers' gaits, read from their scripts (see [`walk`]).
    walk: walk::Gaits,
    /// Unit type id → its model's deaths (`objects3d/<name>.anims`' `death` clips: ta_formats'
    /// `anims`), played where one dies (`effects_remains.rs`).
    deaths: HashMap<usize, std::sync::Arc<Vec<ta_formats::anims::Clip>>>,
    /// Unit type id → its model's clips for its work (`active`, `open`, `upgrade`: see [`work`]).
    work: HashMap<usize, std::sync::Arc<work::Clips>>,
    /// Unit type id → its guns that recoil, and its pieces' faces (see [`recoil`]).
    guns: HashMap<usize, std::sync::Arc<recoil::Guns>>,
    /// The camera of the frame being drawn: walkers too small on it keep their scripts' walk.
    pub camera: Option<ta_render::Camera>,
    /// Keep damage text/bars and worn paint, without the brief bright hit tint.
    pub reduced_flashes: bool,
    /// Staged scenes: frames drawn as far built as the scene has them rather than as far as the
    /// game has them (at the tick before and at this one, drawn between; see `stage.rs`).
    pub build_shown: HashMap<UnitId, (f32, f32)>,
    /// Units of a side's own that it is taking apart, as far built as they were last tick; and
    /// those let go, whole again (`Sim::whole_again`), with how far built they were drawn when
    /// let go and the ticks they have been whole: drawn filling back in over [`MENDED_TICKS`]
    /// rather than whole at once.
    in_parts: HashMap<UnitId, f32>,
    mended: HashMap<UnitId, (f32, u32)>,
    /// Frames under construction met so far, and the ticks since each was laid on its site while
    /// it flares ([`FLARE_TICKS`]): it flares once, as it appears with nothing built of it, and
    /// never again (those already there as a battle is loaded, not at all).
    frames_met: rustc_hash::FxHashSet<UnitId>,
    flaring: HashMap<UnitId, u32>,
    /// The buildings whose ground the renderer has not levelled yet (see [`ground_pad`]): those put down since it last took
    /// them, and those the viewer has not seen ([`Scene::take_pads`]).
    unpadded: Vec<UnitId>,
    /// The tick it last took them at, and whose eyes the view used; none while there may be more.
    padded: Option<(u64, Option<u8>)>,
    /// What [`Scene::drawn_muzzle`] posed a unit in last, and which unit, at which tick and
    /// `alpha` (its other shots of the frame read the same pose).
    muzzle_pieces: Vec<Mat4>,
    muzzle_posed: Option<(UnitId, u64, u32)>,
    /// Tests: hidden pieces drawn posed, not blanked (where a hidden muzzle is drawn).
    #[cfg(test)]
    keep_hidden: bool,
}

/// The models' paint from `textures/*.gaf`: the textures the models paint with
/// (`painted_textures`), as a mod's GAFs often hold thousands its models never name; for a card
/// whose texture arrays hold `max_layers` layers. Made without the card
/// ([`Renderer::init_models_with_paint`] sends it).
pub fn model_paint(vfs: &ta_vfs::Vfs, palette: &ta_formats::image::Palette, max_layers: u32) -> ta_render::model::TexturePaint {
    use rayon::prelude::*;
    // (In their order, on all cores: the first file holding a name gives it.)
    let gafs: Vec<ta_formats::gaf::Gaf> = vfs
        .list("textures", Some("gaf"), false)
        .par_iter()
        .filter_map(|p| vfs.read_opt(p).and_then(|d| ta_formats::gaf::Gaf::parse(&d).ok()))
        .collect();
    let used = painted_textures(vfs);
    ta_render::model::TexturePaint::make(&gafs, palette, Some(&used), max_layers)
}

/// Every texture a model of the game's data paints with (lower case): what every model in
/// `objects3d` names (units', wrecks', features' and projectiles' alike: any of them may be
/// drawn), read on all cores (a few tens of milliseconds, against about a second's work for each
/// thousand textures loaded). TA: Enhanced's models name 1,923 of the 4,663 its GAFs hold.
pub fn painted_textures(vfs: &ta_vfs::Vfs) -> std::collections::HashSet<String> {
    use rayon::prelude::*;
    let started = std::time::Instant::now();
    let models = vfs.list("objects3d", Some("3do"), true);
    let used: std::collections::HashSet<String> = models
        .par_iter()
        .filter_map(|p| vfs.read_opt(p).and_then(|b| ta_formats::model3do::Model3do::parse(&b).ok()))
        .flat_map_iter(|m| ta_render::model::drawn_textures(&m).collect::<Vec<_>>())
        .collect();
    log::info!("model textures: {} named by {} models, read in {:.0} ms", used.len(), models.len(), started.elapsed().as_secs_f64() * 1000.0);
    used
}

impl Scene {
    pub fn model_for(&self, type_id: usize) -> Option<ModelId> {
        self.model_for_side(type_id, false)
    }

    pub fn model_for_side(&self, type_id: usize, enemy: bool) -> Option<ModelId> {
        let models = if enemy { &self.enemy_models } else { &self.models };
        models.get(&type_id).copied().flatten()
    }

    /// The source model for a thrown piece, including a unit removed from the simulation
    /// this tick. Its last visible paint survives into debris and whole-body remains.
    pub fn model_for_unit(&self, sim: &Sim, unit: UnitId, type_id: usize, viewer: u8) -> Option<ModelId> {
        if let Some(u) = sim.unit(unit) {
            let models = if sim.is_enemy(u.owner, viewer) { &self.enemy_models } else { &self.models };
            return models.get(&type_id).copied().flatten();
        }
        self.visual(unit).and_then(|v| v.model)
            .or_else(|| self.departed.get(&unit).map(|remains| remains.model))
    }

    /// The player colour `unit` is drawn in, or was last drawn in where it is gone this tick.
    pub fn colour_of(&self, sim: &Sim, unit: UnitId) -> Option<u32> {
        sim.unit(unit).map(|u| colour_worn(sim, u)).or_else(|| self.visual(unit).map(|v| v.team)).or_else(|| self.departed.get(&unit).map(|remains| remains.team))
    }

    /// Registers the model for every unit type up front so the GPU buffers are built once.
    pub fn preload_models(&mut self, sim: &Sim, renderer: &mut Renderer, load: &dyn Fn(&str) -> Option<Vec<u8>>) {
        self.make_models(sim, renderer, load, true);
    }

    /// The units' models again, in the skins the renderer has now ([`Renderer::set_skins`]): their shapes, and how they
    /// stand and move, are as they were.
    pub fn repaint(&mut self, sim: &Sim, renderer: &mut Renderer, load: &dyn Fn(&str) -> Option<Vec<u8>>) {
        self.make_models(sim, renderer, load, false);
    }

    /// Every unit type's model in each side's paint; at `first`, what the scene poses it by as well.
    fn make_models(&mut self, sim: &Sim, renderer: &mut Renderer, load: &dyn Fn(&str) -> Option<Vec<u8>>, first: bool) {
        let Some(models) = renderer.models.as_mut() else { return };
        let palette = &sim.data.palette;
        // Every type's model read first, with its surface.
        let read: Vec<(String, Option<ta_formats::model3do::Model3do>, ModelSurface)> = sim
            .types
            .types
            .iter()
            .map(|t| {
                let object = t.def.object.to_ascii_lowercase();
                let source = load(&format!("objects3d/{object}.3do"));
                let mut parsed = source.as_ref().and_then(|b| ta_formats::model3do::Model3do::parse(b).ok());
                // A building's pads (an air plant's runway) clear of the ground it stands on.
                if t.locomotion == ta_sim::Locomotion::Static
                    && let Some(m) = parsed.as_mut()
                {
                    ta_render::model::lift_ground_pads(m);
                }
                // (A model with a surface of its own: ta_formats::surface.)
                let surface = parsed.as_ref().map_or(ModelSurface::None, |m| surface_for(load, &object, m));
                (object, parsed, surface)
            })
            .collect();
        // The units' models in each side's paint built side by side, on every core (Reborn's
        // detail is most of a battle's loading), then added below one at a time in the order
        // they always were: the same models, under the same ids.
        {
            let units: Vec<(&str, &str, &ta_formats::model3do::Model3do, bool)> = sim
                .types
                .types
                .iter()
                .zip(&read)
                .filter(|(_, (_, _, surface))| matches!(surface, ModelSurface::None))
                .filter_map(|(t, (object, parsed, _))| Some((t.def.name.as_str(), object.as_str(), parsed.as_ref()?)))
                .flat_map(|(unit, object, m)| [(unit, object, m, false), (unit, object, m, true)])
                .collect();
            models.library.prebuild_units(&units, &models.textures, palette);
        }
        for (t, (object, parsed, surface)) in sim.types.types.iter().zip(read) {
            // (A model with a surface of its own wears no skin.)
            if !first && !matches!(surface, ModelSurface::None) {
                continue;
            }
            if first && let Some(m) = &parsed {
                self.read_model(t, &object, m, load);
            }
            let ids = parsed.map(|m| {
                let (own, enemy) = match &surface {
                    // (Its own paint, for every player: no skins, no kit.)
                    ModelSurface::Own(surface) => {
                        let id = add_surfaced(models, load, &object, &m, surface, palette);
                        (id, id)
                    }
                    // (A surface that is no use: its faces as TA draws them, for every player.)
                    ModelSurface::Unfit => {
                        let id = models.library.add_plain(&object, &m, &models.textures, palette);
                        (id, id)
                    }
                    ModelSurface::None => (
                        models.library.add_unit(&t.def.name, &object, &m, &models.textures, palette),
                        models.library.add_unit_for_side(&t.def.name, &object, &m, &models.textures, palette, true),
                    ),
                };
                // Cosmetic variants share the repaired source geometry used for ground contact.
                if first {
                    self.surfaces.insert(t.id, PieceSurface::of_render(&models.library, own));
                    // (And for the room its guns have to recoil in: the faces as drawn.)
                    if let Some(guns) = recoil::Guns::of(t, models.library.corners(own)) {
                        self.guns.insert(t.id, std::sync::Arc::new(guns));
                    }
                    models.library.register_unit(&object, own);
                }
                (own, enemy)
            });
            self.models.insert(t.id, ids.map(|ids| ids.0));
            self.enemy_models.insert(t.id, ids.map(|ids| ids.1));
        }
        models.library.forget_prebuilt();
    }

    /// What the scene keeps of a unit type's model (`object`) to pose it by, beside what the
    /// renderer draws: its pieces' bounds, its gaits, its clips (a walk, deaths, its work) and a
    /// big walker's legs and feet.
    fn read_model(&mut self, t: &UnitType, object: &str, m: &ta_formats::model3do::Model3do, load: &dyn Fn(&str) -> Option<Vec<u8>>) {
        self.bounds.insert(t.id, std::sync::Arc::new(PieceBounds::of(m)));
        self.walk.add_model(t, m);
        // Its clips (a mod's model's own movements: ta_formats::anims): a walk, played in
        // place of its script's, and deaths.
        if let Some(anims) = model_anims(load, object, m) {
            if t.locomotion == Locomotion::Ground
                && let Some(walk) = anims.clip("walk")
            {
                self.walk.add_walk_clip(t, walk.clone());
            }
            let deaths: Vec<_> = anims.deaths().filter(|c| !c.times.is_empty()).cloned().collect();
            if !deaths.is_empty() {
                self.deaths.insert(t.id, std::sync::Arc::new(deaths));
            }
            if let Some(clips) = work::Clips::of(&anims) {
                self.work.insert(t.id, std::sync::Arc::new(clips));
            }
        }
        let standing = still::standing_pose(t);
        if let Some(lift) = ride_height(t, &PieceBounds::of(m), &standing, m) {
            self.ride.insert(t.id, lift);
        }
        if let Some(hull) = floats_on(t, &PieceBounds::of(m), &standing, m) {
            self.hulls.insert(t.id, hull);
        }
        if t.locomotion == Locomotion::Ground {
            // (The walkers' feet, for their prints: what their scripts hide once they
            // are built, a second body for an upgrade, a gun until it fires, is none.)
            let feet = if feet::walks(t) { feet::measure(m, &feet::hidden_when_built(t)) } else { Vec::new() };
            if t.big_walker && !t.def.upright {
                let legs = footing::legs(m);
                log::debug!(
                    "{}: stands level, {} feet brought to the ground ({:?})",
                    t.name,
                    legs.len(),
                    legs.iter().filter_map(|l| m.pieces.get(l.foot()).map(|p| p.name.as_str())).collect::<Vec<_>>()
                );
                if !legs.is_empty() {
                    self.footing.insert(t.id, std::sync::Arc::new(legs));
                }
            }
            if !feet.is_empty() {
                self.feet.insert(t.id, std::sync::Arc::new(feet));
            }
        }
    }

    /// The game's files for the paint of the models with surfaces of their own, read as their
    /// models are first drawn (ta_render's `surfaced.rs`).
    pub fn read_surfaces_from(renderer: &mut Renderer, vfs: std::sync::Arc<ta_vfs::Vfs>) {
        if let Some(models) = renderer.models.as_mut() {
            models.surfaces.set_loader(std::sync::Arc::new(move |path: &str| vfs.read_opt(path)));
        }
    }

    /// A unit type's model pieces' bounds (none before the models are loaded).
    pub fn piece_bounds(&self, type_id: usize) -> Option<std::sync::Arc<Vec<Option<PieceBounds>>>> {
        self.bounds.get(&type_id).cloned()
    }

    /// The feet a walking unit type's model stands on (`feet::walks`), in the order they come
    /// down (none before the models are loaded, or for a model with none near the ground).
    pub fn feet(&self, type_id: usize) -> Option<std::sync::Arc<Vec<Foot>>> {
        self.feet.get(&type_id).cloned()
    }

    pub(crate) fn piece_surface(&self, type_id: usize, piece: usize) -> Option<std::sync::Arc<PieceSurface>> {
        self.surfaces.get(&type_id)?.get(piece)?.clone()
    }

    /// A unit's visual, if it has one.
    fn visual(&self, id: UnitId) -> Option<&Visual> {
        self.visuals.get(id.slot as usize)?.as_ref().filter(|v| v.id == id)
    }

    fn visual_mut(&mut self, id: UnitId) -> Option<&mut Visual> {
        self.visuals.get_mut(id.slot as usize)?.as_mut().filter(|v| v.id == id)
    }

    /// Poses one unit as it is drawn this frame, `alpha` of the way through the tick: its
    /// pieces' world matrices into `out` (hidden pieces zero), returning its body's matrix.
    /// (Perspective puts the eye on a piece, so it must be where the piece is drawn.)
    pub fn pose(&mut self, sim: &Sim, id: UnitId, alpha: f32, out: &mut Vec<Mat4>) -> Option<Mat4> {
        self.posed(sim, id, alpha, out, true, false)
    }

    /// Where a unit's model piece `piece` (the muzzle a shot left from) is drawn this frame,
    /// `alpha` of the way through the tick, shown or hidden, and how fast the unit is drawn going
    /// (world units a second): for its shot and the shot's flash to set off from there
    /// (`Effects::set_off_shots`), the unit posed as [`Scene::instances`] poses it (its springs, its
    /// walk, its work, its guns' kicks: poses the game never has, so that its own muzzle may be
    /// tens of pixels from the piece drawn). A piece the script moves further in a tick than the
    /// unit is big (a launch point parked far off between its shots, brought back to fire) is
    /// taken where it lands, not on its way there. None for a unit not drawn of late (out of
    /// view, fogged, carried, or without a model): its shots set off where the game fired them.
    /// (A unit is posed once for all its shots of a frame.)
    pub fn drawn_muzzle(&mut self, sim: &Sim, id: UnitId, piece: usize, alpha: f32) -> Option<(Vec3, Vec3)> {
        let v = self.visual(id)?;
        if !v.drawn.is_some_and(|at| at + 2 >= sim.tick) {
            return None;
        }
        let velocity = (v.cur.pos - v.prev.pos) / TICK;
        let key = (id, sim.tick, alpha.to_bits());
        if self.muzzle_posed != Some(key) {
            let mut out = std::mem::take(&mut self.muzzle_pieces);
            let posed = self.posed(sim, id, alpha, &mut out, false, true).is_some();
            self.muzzle_pieces = out;
            self.muzzle_posed = posed.then_some(key);
            if !posed {
                return None;
            }
        }
        self.muzzle_pieces.get(piece).map(|m| m.w_axis.truncate()).filter(|p| p.is_finite()).map(|p| (p, velocity))
    }

    /// [`Scene::pose`], its hidden pieces posed too unless `blank`; `steady`, the pieces whose own
    /// jumps over the tick are leaps taken where they land (see [`Scene::drawn_muzzle`]).
    fn posed(&mut self, sim: &Sim, id: UnitId, alpha: f32, out: &mut Vec<Mat4>, blank: bool, steady: bool) -> Option<Mat4> {
        let u = sim.unit(id)?;
        let time = game_seconds(sim.tick, alpha);
        let moment = walk::Moment::new(&self.walk, sim, alpha, time, self.camera.as_ref());
        let legs = self.footing.get(&u.type_id).cloned();
        let guns = self.guns.get(&u.type_id).cloned();
        let clips = self.work.get(&u.type_id).cloned();
        let v = self.visuals.get_mut(id.slot as usize)?.as_mut().filter(|v| v.id == id)?;
        let t = sim.types.get(u.type_id);
        let ground = Ground::of(&sim.world);
        let pose = v.pose(v.stands(alpha, |p| ground.rock_over(p)), &ground, t, alpha, time);
        refresh_anim(v, u, t, sim.tick);
        let root = pose.matrix();
        let [travel, turned] = [0, 1].map(|k| v.travel[0][k] + (v.travel[1][k] - v.travel[0][k]) * alpha);
        let (before, now) = v.walk.states(&moment, u, t, pose.pos, travel, turned, &v.anim_prev, &v.anim_cur);
        let (before, now) = match clips.as_deref() {
            Some(clips) => v.work.states(clips, time, alpha, before, now),
            None => (before, now),
        };
        let (before, now) = v.recoil.states(guns.as_deref(), moment.close(pose.pos, t.radius.to_f32()), before, now);
        let landed: Vec<PieceState>;
        let radius = t.radius.to_f32();
        let leapt = |k: usize, s: &PieceState| now.get(k).filter(|n| leaps(s, n, radius)).copied();
        let before = if steady && before.iter().enumerate().any(|(k, s)| leapt(k, s).is_some()) {
            landed = before.iter().enumerate().map(|(k, s)| leapt(k, s).unwrap_or(*s)).collect();
            &landed[..]
        } else {
            before
        };
        pose_pieces(t, before, now, alpha, root, out, blank);
        plant_feet(legs.as_ref().map(|l| l.as_slice()), u, &pose, &ground, out);
        Some(root)
    }

    /// Follows the units their own side is taking apart, and those let go (`in_parts`, `mended`).
    fn mend(&mut self, sim: &Sim, jump: bool) {
        if jump {
            self.in_parts.clear();
            self.mended.clear();
            self.flaring.clear();
        }
        // Frames: each met once; one laid just now (nothing of it built, not a factory's product
        // in its yard, not one of ours in parts) flares.
        self.flaring.retain(|id, ticks| {
            *ticks += 1;
            *ticks < FLARE_TICKS && sim.unit(*id).is_some_and(|u| !u.dead && !u.is_complete())
        });
        self.frames_met.retain(|id| sim.unit(*id).is_some_and(|u| !u.dead && !u.is_complete()));
        // (Those not whole: looked for on every core in a great battle.)
        let frames = many::of_units(sim, |u| (!u.dead && !u.is_complete()).then_some(u));
        for u in &frames {
            if !self.frames_met.insert(u.id) {
                continue;
            }
            if !jump && !u.finished && u.factory.is_none() && u.build_progress == ta_sim::Fx::ZERO {
                self.flaring.insert(u.id, 0);
            }
        }
        self.mended.retain(|id, (_, ticks)| {
            *ticks += 1;
            *ticks < MENDED_TICKS && sim.unit(*id).is_some_and(|u| !u.dead && u.is_complete())
        });
        let in_parts = std::mem::take(&mut self.in_parts);
        for (id, was) in in_parts {
            match sim.unit(id).filter(|u| !u.dead) {
                Some(u) if u.is_complete() => {
                    self.mended.insert(id, (was, 0));
                }
                Some(u) if u.finished => {
                    self.in_parts.insert(id, u.build_progress.to_f32());
                }
                _ => {}
            }
        }
        for u in frames.iter().filter(|u| u.finished) {
            self.in_parts.entry(u.id).or_insert(u.build_progress.to_f32());
        }
    }

    /// Call after every simulation tick: records poses for interpolation. (Called twice at
    /// the same tick, as after a load or a seek, it settles every unit where it stands.)
    pub fn after_tick(&mut self, sim: &Sim) {
        let jump = self.last_tick.is_none_or(|t| t + 1 != sim.tick);
        self.last_tick = Some(sim.tick);
        self.mend(sim, jump);
        // (A pose for the shots is the frame's: the tick's states and springs.)
        self.muzzle_posed = None;
        let slots = sim.unit_slots();
        if self.visuals.len() < slots.len() {
            self.visuals.resize_with(slots.len(), || None);
        }
        // Units gone (their slot empty, or another's now): what was last drawn of them.
        self.departed.clear();
        for (slot, visual) in self.visuals.iter_mut().enumerate() {
            let here = slots.get(slot).and_then(|u| u.as_ref()).map(|u| u.id);
            if visual.as_ref().is_none_or(|v| Some(v.id) == here) {
                continue;
            }
            let Some(v) = visual.take() else { continue };
            // (Only what was on screen a moment ago: its pieces are posed as drawn.)
            if let (Some(model), Some(at)) = (v.model, v.drawn)
                && at + 3 >= sim.tick
                && !v.matrices.is_empty()
            {
                let velocity = if v.motion.body == Body::Still { Vec3::ZERO } else { v.motion.vel / TICK };
                self.departed.insert(v.id, Remnant { model, root: v.stands(1.0, crate::crags::over).matrix(), pieces: v.matrices, velocity, team: v.team, flying: v.motion.flying });
            }
        }
        // Every unit's pose, motion and hits, each its own (on all cores for a big battle); the
        // buildings new to it, which level the ground under them.
        let models = &self.models;
        let enemy_models = &self.enemy_models;
        let work = &self.work;
        let ride = &self.ride;
        let hulls = &self.hulls;
        let skin_viewer = self.skin_viewer;
        let tick = sim.tick;
        let ground = Ground::of(&sim.world);
        let follow = |slot: usize, visual: &mut Option<Visual>| -> Option<UnitId> {
            let u = slots.get(slot).and_then(|u| u.as_ref())?;
            let t = sim.types.get(u.type_id);
            // (A building on land stands on its pad: the drawn ground levelled at its base.)
            let padded = levels_ground(sim, u, t);
            let (mut pose, climbs) = if padded { (Pose::of(u), false) } else { Pose::of(u).on_drawn_ground(&ground, t) };
            pose.pos.y += ride.get(&u.type_id).copied().unwrap_or(0.0);
            let new = visual.is_none();
            let lit = lights_target(sim, u);
            let v = visual.get_or_insert_with(|| Visual {
                id: u.id,
                prev: pose,
                cur: pose,
                climbs: [climbs; 2],
                matrices: Vec::new(),
                model: models.get(&u.type_id).copied().flatten(),
                motion: Motion::new(u, t),
                anim_prev: Vec::new(),
                anim_cur: Vec::new(),
                anim_tick: None,
                team: 0,
                drawn: None,
                health: u.health,
                hit: (0, 0.0),
                travel: [[0.0; 2]; 2],
                walk: walk::Walker::default(),
                work: work::Worker::default(),
                lights: [lit; 2],
                recoil: recoil::Recoil::default(),
            });
            // Its lights follow its work, a step a tick; after a load or a seek, as they are.
            v.lights = if jump || new { [lit; 2] } else { [v.lights[1], step_towards(v.lights[1], lit, 1.0 / LIGHTS_TICKS)] };
            // (And its model's clips for its work.)
            if work.contains_key(&u.type_id) {
                v.work.tick(sim, u, t, jump || new);
            }
            // A restored snapshot has no hits from the discarded timeline. Keeping a future
            // hit tick makes saturating_sub below hold its flash at full strength after a
            // benchmark preset change or replay rewind.
            if jump {
                v.hit = (0, 0.0);
            } else if u.is_complete() && u.health < v.health {
                // A flash as bright as the blow was hard (building up doesn't count).
                let lost = ((v.health - u.health) / u.max_health(t).max(ta_sim::Fx::ONE)).to_f32();
                v.hit = (tick, (lost * 10.0).clamp(0.35, 1.0));
            }
            v.health = u.health;
            v.team = colour_worn(sim, u);
            let variants = if sim.is_enemy(u.owner, skin_viewer) { enemy_models } else { models };
            v.model = variants.get(&u.type_id).copied().flatten();
            (v.prev, v.cur) = (if jump { pose } else { v.cur }, pose);
            v.climbs = [if jump { climbs } else { v.climbs[1] }, climbs];
            if t.goes_ashore {
                let hull = hulls.get(&u.type_id).map_or(0.0, |&(piece, low)| (ta_sim::piece_world_position(u, t, u.cob.as_ref(), piece).y - u.model_pos(t).y).to_f32() + low);
                v.motion.beach(sim.in_water(u), hull, jump || new);
            }
            v.motion.tick(v.prev, v.cur, u, jump);
            // Driven: along where it faces; turned: its heading's change.
            v.travel[0] = v.travel[1];
            let (s, c) = v.cur.heading.sin_cos();
            v.travel[1][0] += (v.cur.pos - v.prev.pos).dot(Vec3::new(s, 0.0, c));
            v.travel[1][1] += wrap(v.cur.heading - v.prev.heading);
            (new && padded).then_some(u.id)
        };
        let built: Vec<UnitId> = many::of_each(&mut self.visuals, FOLLOWED, follow);
        if !built.is_empty() {
            self.unpadded.extend(built);
            self.padded = None;
        }
    }

    /// Jolts from a tick's events (after [`Scene::after_tick`]; for the eye alone): a gun kicks
    /// its unit back from where it fired, as hard as its shot is heavy for the unit's size, and a
    /// big blast shoves the units round it (those drawn lately) away from it, harder the nearer.
    /// Aircraft in flight ride both out.
    pub fn jolt(&mut self, sim: &Sim, events: &[SimEvent]) {
        let mut blasts: Vec<(Vec2, f32, f32)> = Vec::new();
        for event in events {
            match event {
                SimEvent::WeaponFired { unit, weapon, pos, target, .. } => {
                    let w = sim.weapon_types.get(*weapon);
                    let share = recoil_share(w);
                    let Some(u) = sim.unit(*unit).filter(|_| share > 0.0) else { continue };
                    let weight = weight(sim.types.get(u.type_id));
                    let Some(v) = self.visual_mut(*unit).filter(|v| v.motion.rocks && !v.motion.flying) else { continue };
                    let (from, to) = (pos.to_f32(), target.to_f32());
                    let k = (w.default_damage.to_f32() / weight * RECOIL * share).min(RECOIL_MOST);
                    v.motion.jolt.kick(push(v.cur.heading, Vec2::new(to[0] - from[0], to[2] - from[2]), k));
                }
                SimEvent::Explosion { weapon, pos, .. } => {
                    let w = sim.weapon_types.get(*weapon);
                    let (area, damage) = (w.aoe_radius.to_f32(), w.default_damage.to_f32());
                    if area >= BLAST_AREA && damage >= BLAST_DAMAGE {
                        let at = pos.to_f32();
                        blasts.push((Vec2::new(at[0], at[2]), area * BLAST_REACH, damage));
                    }
                }
                _ => {}
            }
        }
        if blasts.is_empty() {
            return;
        }
        blasts.sort_by(|a, b| b.2.total_cmp(&a.2));
        blasts.truncate(BLASTS);
        let (tick, slots) = (sim.tick, sim.unit_slots());
        // (Each unit's own: on all cores, a big battle's every unit in view near its blasts.)
        let shove = |slot: usize, visual: &mut Option<Visual>| {
            let Some(v) = visual.as_mut().filter(|v| v.motion.rocks && !v.motion.flying && v.drawn.is_some_and(|at| at + 3 >= tick)) else { return };
            let Some(u) = slots.get(slot).and_then(|u| u.as_ref()).filter(|u| u.id == v.id) else { return };
            let weight = weight(sim.types.get(u.type_id));
            let here = Vec2::new(v.cur.pos.x, v.cur.pos.z);
            for &(centre, reach, damage) in &blasts {
                let towards = centre - here;
                let near = 1.0 - towards.length() / reach;
                if near > 0.0 {
                    let k = (damage / weight * BLAST * near * near).min(RECOIL_MOST * 2.0);
                    v.motion.jolt.kick(push(v.cur.heading, towards, k));
                }
            }
        };
        many::of_each(&mut self.visuals, many::A_LOOK, |slot, visual| {
            shove(slot, visual);
            None::<()>
        });
    }

    /// The ground levelled under the buildings put down since this was last asked, for the
    /// renderer (`Renderer::add_ground_pads`). One the `viewer` does not see yet, an enemy's in the
    /// fog, waits until they do: a hillside gone flat there would tell of it. (No viewer: all is seen.)
    pub fn take_pads(&mut self, sim: &Sim, viewer: Option<u8>) -> Vec<ta_render::GroundPad> {
        let mut pads = Vec::new();
        // (Nobody sees more before the next tick.)
        if self.padded.replace((sim.tick, viewer)) == Some((sim.tick, viewer)) {
            return pads;
        }
        self.unpadded.retain(|&id| {
            let Some(u) = sim.unit(id) else { return false };
            let unseen = viewer.is_some_and(|player| sim.seen_by(u, player) != ta_sim::Seen::Visible);
            if !unseen {
                pads.extend(ground_pad(sim, u));
            }
            unseen
        });
        pads
    }

    /// The game went back (see `Game::restore`) to `sim`, the copy of it at its tick: what was
    /// put down after it is not, and every building standing then lays its pad again (with that
    /// tick; laid once, see `Renderer::add_ground_pads`). Those seen first after a jump (a
    /// game caught up, fast-forwarded) were laid with the tick they were seen at, which the
    /// renderer takes up with those laid after it.
    pub fn forget_pads_after(&mut self, sim: &Sim) {
        self.unpadded = sim.units().filter(|u| levels_ground(sim, u, sim.unit_type(u))).map(|u| u.id).collect();
        self.padded = None;
    }

    /// What the scene last showed of a unit that died at the last tick, if it was in view.
    pub fn take_departed(&mut self, id: UnitId) -> Option<Remnant> {
        self.departed.remove(&id)
    }

    /// A unit type's model's deaths (its `death` clips), if it has any.
    pub fn death_clips(&self, type_id: usize) -> Option<std::sync::Arc<Vec<ta_formats::anims::Clip>>> {
        self.deaths.get(&type_id).cloned()
    }

    /// Interpolated world position of a unit (for selection, UI anchors).
    pub fn unit_position(&self, id: UnitId, alpha: f32) -> Option<Vec3> {
        self.visual(id).map(|v| v.stands(alpha, crate::crags::over).pos)
    }

    /// How far a unit's lights are on, 0 (out) to 1, `alpha` of the way to the next tick: on
    /// while it works (its lamps' glow, its lights by night). 1 for a unit not followed yet.
    pub fn lights_on(&self, id: UnitId, alpha: f32) -> f32 {
        self.visual(id).map_or(1.0, |v| 1.0 - lights_out(v.lights, alpha) as f32 / 255.0)
    }

    /// Builds this frame's draw list: units the viewer can see whose position falls inside
    /// `bounds` (the ground rectangle in view, with a margin for shadows), the view's footprint
    /// on everything up to `top` high, widened for flying units above that. (Widened by every
    /// unit's whole height, it took in a band of units out of sight round the view, 300 px wide
    /// on high ground, each posed and drawn.)
    pub fn instances<'a>(
        &'a mut self,
        sim: &'a Sim,
        alpha: f32,
        selected: &(dyn Fn(UnitId) -> bool + Sync),
        visible: &(dyn Fn(&Unit) -> bool + Sync),
        bounds: (Vec2, Vec2),
        top: f32,
    ) -> Vec<DrawInstance<'a>> {
        let (skin_viewer, hide_near, reduced_flashes) = (self.skin_viewer, self.hide_near, self.reduced_flashes);
        let (lo, hi) = bounds;
        let in_view = |p: Vec3, r: f32| {
            let m = r + (p.y - top).max(0.0) * 1.5;
            p.x >= lo.x - m && p.x <= hi.x + m && p.z >= lo.y - m && p.z <= hi.y + m
        };
        let time = game_seconds(sim.tick, alpha);
        let tick = sim.tick;
        let slots = sim.unit_slots();
        let moment = walk::Moment::new(&self.walk, sim, alpha, time, self.camera.as_ref());
        let ground = Ground::of(&sim.world);
        // (Hidden pieces are not drawn; a test sees them posed.)
        #[cfg(test)]
        let blank = !self.keep_hidden;
        #[cfg(not(test))]
        let blank = true;
        let Scene { visuals, models, enemy_models, footing, guns, work, bounds: shapes, mended, flaring, build_shown, .. } = self;
        // A transport's sway as drawn (an aircraft's bob and banking, a ship's swell: its pose as
        // drawn against its pose as the game has it), which what it carries is drawn with: hung
        // where the game puts it alone, cargo slid about under a transport rocking over it.
        let seated = |u: &Unit| {
            let v = visuals.get(u.id.slot as usize)?.as_ref().filter(|v| v.id == u.id)?;
            let drawn = v.pose(v.stands(alpha, |p| ground.rock_over(p)), &ground, sim.types.get(u.type_id), alpha, time);
            Some((u.id, drawn.matrix() * Pose::lerp(v.prev, v.cur, alpha).matrix().inverse()))
        };
        let carrying = many::of_units(sim, |u| (!u.cargo.is_empty()).then_some(u));
        let sway: HashMap<UnitId, Mat4> = carrying.into_iter().filter_map(seated).collect();
        let sway = &sway;
        // Who is drawn, posed: each unit its own work, on all cores when a big battle is in
        // view (the visual of each slot is only its unit's).
        let draw = |slot: usize, visual: &'a mut Option<Visual>| -> Option<DrawInstance<'a>> {
            let u = slots.get(slot)?.as_ref()?;
            let v = visual.as_mut().filter(|v| v.id == u.id)?;
            // A spectator can change sides while paused; alliances and captured ownership
            // also change which cosmetic choice applies without reloading any mesh.
            let variants = if sim.is_enemy(u.owner, skin_viewer) { &*enemy_models } else { &*models };
            v.model = variants.get(&u.type_id).copied().flatten();
            let model = v.model?;
            if u.carried_by.is_some() && u.carry_piece.is_none() {
                return None;
            }
            let t = sim.types.get(u.type_id);
            let stands = v.stands(alpha, |p| ground.rock_over(p));
            if !in_view(stands.pos, t.radius.to_f32()) || !visible(u) {
                return None;
            }
            let pose = v.pose(stands, &ground, t, alpha, time);
            refresh_anim(v, u, t, tick);
            let root = match u.carried_by.and_then(|c| sway.get(&c)) {
                Some(&carrier) => carrier * pose.matrix(),
                None => pose.matrix(),
            };
            // (Walkers step with the ground they cover.)
            let [travel, turned] = [0, 1].map(|k| v.travel[0][k] + (v.travel[1][k] - v.travel[0][k]) * alpha);
            let (before, now) = v.walk.states(&moment, u, t, pose.pos, travel, turned, &v.anim_prev, &v.anim_cur);
            // (Buildings play their clips as they work and upgrade.)
            let (before, now) = match work.get(&u.type_id) {
                Some(clips) => v.work.states(clips, time, alpha, before, now),
                None => (before, now),
            };
            // (Guns kick back as far as they run clear.)
            let (before, now) = v.recoil.states(guns.get(&u.type_id).map(|g| &**g), moment.close(pose.pos, t.radius.to_f32()), before, now);
            pose_pieces(t, before, now, alpha, root, &mut v.matrices, blank);
            plant_feet(footing.get(&u.type_id).map(|l| l.as_slice()), u, &pose, &ground, &mut v.matrices);
            // Seen from inside: the pieces round the eye go.
            if let Some((_, eye, margin)) = hide_near.filter(|&(id, _, _)| id == u.id)
                && let Some(shapes) = shapes.get(&u.type_id)
            {
                hide_round(eye, margin, shapes, &mut v.matrices);
            }
            v.drawn = Some(tick);
            let v: &'a Visual = v;
            let mut flags = 0;
            if selected(u.id) {
                flags |= FLAG_SELECTED;
            }
            // (One of ours let go whole again, as its frame lingers and fades: `mend`.)
            let mended = if u.is_complete() { mended.get(&u.id) } else { None };
            if !u.is_complete() || mended.is_some_and(|&(_, ticks)| ticks < MENDED_TICKS) {
                flags |= FLAG_BUILDING;
            }
            if u.cloaked {
                flags |= ta_render::model::FLAG_CLOAKED;
            }
            if v.motion.body == Body::Submarine {
                flags |= ta_render::model::FLAG_SUBMERGED;
            }
            if u.paralyzed_until > tick {
                flags |= ta_render::model::FLAG_STUNNED;
            }
            // The flash of a hit, fading over a fifth of a second (bits 8-15).
            let since = (tick.saturating_sub(v.hit.0) as f32 + alpha) * TICK;
            let flash = v.hit.1 * (1.0 - since / HIT_FLASH).max(0.0);
            if flash > 0.0 && !reduced_flashes {
                flags |= ((flash * 255.0) as u32).min(255) << ta_render::model::FLAG_HIT_SHIFT;
            }
            // Battle damage shows on finished units (a frame's health follows its progress).
            let mut damage = if u.is_complete() && !t.max_health.is_zero() { (1.0 - (u.health / u.max_health(t)).to_f32()).clamp(0.0, 1.0) } else { 0.0 };
            // Captures: `TA_TEST_DAMAGE=<0..1>` shows every unit that damaged.
            if let Some(d) = test_damage() {
                damage = d;
            }
            // How fast its treads run (world units a second; turning, its sides' too): marks on
            // them passing too fast to follow blur away.
            let run = ((v.travel[1][0] - v.travel[0][0]).abs() + (v.travel[1][1] - v.travel[0][1]).abs() * t.radius.to_f32()) / TICK;
            if flags & FLAG_BUILDING == 0 {
                flags |= (run.round() as u32).min(255) << ta_render::model::FLAG_RUN_SHIFT;
            } else if let Some(&ticks) = flaring.get(&u.id) {
                flags |= ((flare(ticks as f32 + alpha) * 255.0).round() as u32).min(255) << ta_render::model::FLAG_FLARE_SHIFT;
            }
            // Its lights out as far as it has stopped working (bits 24-31).
            flags |= lights_out(v.lights, alpha) << ta_render::model::FLAG_LIGHTS_OUT_SHIFT;
            let build = build_shown.get(&u.id).map_or_else(|| drawn_built(u, mended, alpha), |&(before, now)| before + (now - before) * alpha);
            Some(DrawInstance {
                model,
                pieces: &v.matrices,
                team: colour_worn(sim, u),
                flags,
                build,
                damage,
                piece: None,
                travel: [travel, turned],
                // Its animated textures play where its script lets them (TA's `dont-cache`).
                playing: u.textures_playing(t),
                key: DrawInstance::unit_key(u.id.slot, u.id.generation),
            })
        };
        many::of_each(visuals, POSED, draw)
    }
}

/// How far built a unit is drawn: as far as it is, but one just let go whole again (`mended`: from
/// where it was left, and the ticks since; see `Scene::mend`) filling back in.
fn drawn_built(u: &Unit, mended: Option<&(f32, u32)>, alpha: f32) -> f32 {
    match mended {
        Some(&(from, ticks)) => {
            let k = ((ticks as f32 + alpha - MENDED_HOLD as f32) / (MENDED_TICKS - MENDED_HOLD) as f32).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            from + (1.0 - from) * k
        }
        None => u.build_progress.to_f32(),
    }
}

/// Leaves out the pieces of a unit, of these `shapes` and posed as `out` has them, that the `eye`
/// is in or within the `margin` of.
fn hide_round(eye: Vec3, margin: f32, shapes: &[Option<PieceBounds>], out: &mut [Mat4]) {
    for (m, b) in out.iter_mut().zip(shapes) {
        let Some(b) = b else { continue };
        if *m == Mat4::ZERO || m.determinant().abs() < 1e-9 {
            continue;
        }
        let local = m.inverse().transform_point3(eye);
        if local.cmpge(b.min - margin).all() && local.cmple(b.max + margin).all() {
            *m = Mat4::ZERO;
        }
    }
}

/// A big walker's feet brought to the ground as it is drawn (see [`footing`]): its pieces' world
/// matrices `out`, posed level at `pose` (its middle on the drawn ground), its `legs`. Only a
/// finished walker standing on the ground (not one carried, nor a frame being built).
fn plant_feet(legs: Option<&[footing::Leg]>, u: &Unit, pose: &Pose, ground: &Ground, out: &mut [Mat4]) {
    let Some(legs) = legs else { return };
    if !u.is_complete() || u.carried_by.is_some() || u.dead || ground.under(Vec3::from_array(u.pos.to_f32())).is_none() {
        return;
    }
    let forward = Vec3::new(pose.heading.sin(), 0.0, pose.heading.cos());
    footing::plant(legs, out, pose.pos.y, forward, &|x, z| ground.climbed(x, z));
}

/// Brings a unit's record of its script's piece states up to `tick`: the states at the tick
/// before and at this one, for animation between them.
fn refresh_anim(v: &mut Visual, u: &Unit, t: &UnitType, tick: u64) {
    if v.anim_tick == Some(tick) {
        return;
    }
    let next = v.anim_tick.is_some_and(|k| k + 1 == tick);
    std::mem::swap(&mut v.anim_prev, &mut v.anim_cur);
    v.anim_cur.clear();
    v.anim_cur.extend((0..t.model.pieces.len()).map(|i| u.piece_anim(t, i)));
    if !next || v.anim_prev.len() != v.anim_cur.len() {
        v.anim_prev.clone_from(&v.anim_cur);
    }
    v.anim_tick = Some(tick);
}

/// `TA_TEST_DAMAGE`, read once.
fn test_damage() -> Option<f32> {
    static DAMAGE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *DAMAGE.get_or_init(|| std::env::var("TA_TEST_DAMAGE").ok().and_then(|v| v.parse().ok()))
}

/// Seconds a unit's hit flash lasts.
const HIT_FLASH: f32 = 0.2;

/// How the units' poses are worked out on all cores: each a microsecond or so where it is in view.
const POSED: many::Share = many::Share { from: 256, at_a_time: 32 };

/// How what is kept of each unit is brought up to date with a tick.
const FOLLOWED: many::Share = many::Share { from: 512, at_a_time: 64 };

/// World matrices for every model piece of a unit as it stands now, on the ground as it is drawn:
/// what a structure the viewer sees is remembered as (see `fog.rs`).
pub fn standing_matrices(sim: &Sim, u: &Unit, out: &mut Vec<Mat4>) {
    let mut pose = Pose::of(u);
    pose.pos.y += ground_offset(&sim.world, pose.pos);
    piece_matrices(u, sim.unit_type(u), pose.matrix(), out);
}

/// World matrices for every model piece of a unit as its script has it now.
pub fn piece_matrices(u: &Unit, t: &UnitType, root: Mat4, out: &mut Vec<Mat4>) {
    let states: Vec<PieceState> = (0..t.model.pieces.len()).map(|i| u.piece_anim(t, i)).collect();
    piece_matrices_between(t, &states, &states, 1.0, root, out);
}

/// A piece's turns as its script has them (TA's angle units about x, y and z) as a rotation in
/// its parent's frame: Ry · Rx · Rz, z turns negated (see FORMATS.md).
fn local_rotation(turns: [f32; 3]) -> Quat {
    Quat::from_rotation_y(turns[1] * ANGLE_TO_RAD) * Quat::from_rotation_x(turns[0] * ANGLE_TO_RAD) * Quat::from_rotation_z(-turns[2] * ANGLE_TO_RAD)
}

/// What [`clip_pose`] works in, kept from call to call (a dying unit is posed every frame).
#[derive(Default)]
pub(crate) struct ClipScratch {
    keys: Vec<[f32; 6]>,
    states: Vec<PieceState>,
}

/// World matrices for every model piece of a unit of type `t` standing at `root`, posed by `clip`
/// `at` seconds in (held at its ends): the pieces it moves as it moves them, the rest as they stand
/// in the model.
pub(crate) fn clip_pose(t: &UnitType, clip: &ta_formats::anims::Clip, at: f32, root: Mat4, out: &mut Vec<Mat4>, scratch: &mut ClipScratch) {
    let ClipScratch { keys, states } = scratch;
    clip.sample(at, false, keys);
    states.clear();
    states.resize(t.model.pieces.len(), ([0; 3], [0; 3], true));
    for (k, v) in keys.iter().enumerate() {
        if let Some(s) = states.get_mut(clip.pieces[k] as usize) {
            s.0 = [0, 1, 2].map(|c| v[c].round() as i32);
            s.1 = [3, 4, 5].map(|c| (v[c].round() as i32) as i16 as i32);
        }
    }
    piece_matrices_between(t, states, states, 1.0, root, out);
}

/// World matrices for every model piece, `alpha` of the way from the script's states `before`
/// to `now` (turns the short way round): T(offset + move) · Ry · Rx · Rz per piece, the same
/// composition the deterministic simulation uses for piece positions. (Script x-axis moves
/// and z-axis turns are negated: see FORMATS.md.)
fn piece_matrices_between(t: &UnitType, before: &[PieceState], now: &[PieceState], alpha: f32, root: Mat4, out: &mut Vec<Mat4>) {
    pose_pieces(t, before, now, alpha, root, out, true);
}

/// [`piece_matrices_between`], hidden pieces left posed unless `blank`.
fn pose_pieces(t: &UnitType, before: &[PieceState], now: &[PieceState], alpha: f32, root: Mat4, out: &mut Vec<Mat4>, blank: bool) {
    out.clear();
    let shift = |a: i32, b: i32| a as f32 + b.wrapping_sub(a) as f32 * alpha;
    let turn = |a: i32, b: i32| a as f32 + (b.wrapping_sub(a) as i16) as f32 * alpha;
    // Hidden pieces still carry their children, so they are blanked only at the end.
    let mut hidden: u128 = 0;
    let mut hidden_more: Vec<usize> = Vec::new();
    for (i, p) in t.model.pieces.iter().enumerate() {
        let ((off0, rot0, _), (off, rot, visible)) = (before.get(i).copied().unwrap_or(([0; 3], [0; 3], true)), now.get(i).copied().unwrap_or(([0; 3], [0; 3], true)));
        let offset = Vec3::new(
            p.offset.x.to_f32() - shift(off0[0], off[0]) / 65536.0,
            p.offset.y.to_f32() + shift(off0[1], off[1]) / 65536.0,
            p.offset.z.to_f32() + shift(off0[2], off[2]) / 65536.0,
        );
        let rotation = local_rotation([0, 1, 2].map(|k| turn(rot0[k], rot[k])));
        let local = Mat4::from_rotation_translation(rotation, offset);
        let m = match p.parent {
            Some(parent) => out[parent] * local,
            None => root * local,
        };
        out.push(m);
        if !visible && blank {
            if i < 128 {
                hidden |= 1 << i;
            } else {
                hidden_more.push(i);
            }
        }
    }
    while hidden != 0 {
        let i = hidden.trailing_zeros() as usize;
        out[i] = Mat4::ZERO;
        hidden &= hidden - 1;
    }
    for i in hidden_more {
        out[i] = Mat4::ZERO;
    }
}

/// Whether a piece's own move over a tick, from state `before` to `now`, is a leap: further than
/// a unit `radius` across could carry it (16 px at least) in a tick, set at once rather than
/// moved: a launch point its script parks far off between shots (TA: Escalation's C.O.R.E. sends
/// eighteen 25,000 px away as it aims and brings back the one firing).
fn leaps(before: &PieceState, now: &PieceState, radius: f32) -> bool {
    let far = radius.max(16.0) * 65536.0;
    (0..3).any(|k| (now.0[k].wrapping_sub(before.0[k]) as f32).abs() > far)
}

/// A model (`objects3d/<object>.3do`) added to the renderer's library: with its surface where it
/// has one (see [`add_surfaced`]), as TA's are drawn otherwise (without Reborn's kit where its
/// surface is no use: [`ModelSurface::Unfit`]).
pub fn add_model(models: &mut ta_render::model::ModelRenderer, load: &dyn Fn(&str) -> Option<Vec<u8>>, object: &str, model: &ta_formats::model3do::Model3do, palette: &ta_formats::image::Palette) -> ModelId {
    // (Registered already, by a unit of its: its surface is not read again.)
    if let Some(id) = models.library.id(object) {
        return id;
    }
    match surface_for(load, object, model) {
        ModelSurface::Own(surface) => add_surfaced(models, load, object, model, &surface, palette),
        ModelSurface::Unfit => models.library.add_plain(object, model, &models.textures, palette),
        ModelSurface::None => models.library.add(object, model, &models.textures, palette),
    }
}

/// A model with a surface of its own added to the renderer's library, its materials registered
/// (their paint read as it is first drawn), and the lighter model its surface names (`far`)
/// drawn in its place far off.
pub fn add_surfaced(models: &mut ta_render::model::ModelRenderer, load: &dyn Fn(&str) -> Option<Vec<u8>>, object: &str, model: &ta_formats::model3do::Model3do, surface: &ta_formats::surface::Surface, palette: &ta_formats::image::Palette) -> ModelId {
    let slots: Vec<u32> = surface.materials.iter().map(|material| models.surfaces.register(material)).collect();
    let textures = &models.textures;
    let id = models.library.add_surfaced(object, model, surface, &slots, |name| textures.get(name), palette);
    let far_name = surface.far.trim().to_ascii_lowercase();
    if !far_name.is_empty()
        && let Some(far_model) = load(&format!("objects3d/{far_name}.3do")).and_then(|b| ta_formats::model3do::Model3do::parse(&b).ok())
        && let ModelSurface::Own(far_surface) = surface_for(load, &far_name, &far_model)
    {
        let slots: Vec<u32> = far_surface.materials.iter().map(|material| models.surfaces.register(material)).collect();
        let textures = &models.textures;
        let far = models.library.add_surfaced(&far_name, &far_model, &far_surface, &slots, |name| textures.get(name), palette);
        if !models.library.set_far(id, far) {
            log::warn!("objects3d/{far_name}.3do: not of {object}'s pieces, not drawn far off in its place");
        }
    }
    id
}

/// The animations beside a model (`objects3d/<object>.anims`, ta_formats::anims), if it has
/// any: the clips that fit it (the log names a file that does not read, and each clip left out
/// for moving pieces the model has not, or for its keys out of order).
fn model_anims(load: &dyn Fn(&str) -> Option<Vec<u8>>, object: &str, model: &ta_formats::model3do::Model3do) -> Option<ta_formats::anims::Anims> {
    let path = format!("objects3d/{object}.anims");
    let bytes = load(&path)?;
    let mut anims = match ta_formats::anims::Anims::parse(&bytes) {
        Ok(anims) => anims,
        Err(e) => {
            log::warn!("{path}: {e}");
            return None;
        }
    };
    anims.clips.retain(|clip| {
        let fits = clip.fits(model.pieces.len());
        if !fits {
            log::warn!("{path}: its clip {:?} does not fit its model (it moves pieces the model has not, or its keys are out of order): not played", clip.name);
        }
        fits
    });
    (!anims.clips.is_empty()).then_some(anims)
}

/// What a model has beside it to be painted with ([`surface_for`]).
pub enum ModelSurface {
    /// Nothing: drawn as TA's models are.
    None,
    /// A surface of its own that fits it.
    Own(ta_formats::surface::Surface),
    /// A surface that does not read, or does not fit it (the log says which): its faces drawn as
    /// TA draws them, without Reborn's kit, which would cut a mesh made for its own paint into
    /// plates along every triangle.
    Unfit,
}

/// The surface beside a model (`objects3d/<object>.surface`, ta_formats::surface), if it has one:
/// texture coordinates and normals for its vertices, its materials' paint.
pub fn surface_for(load: &dyn Fn(&str) -> Option<Vec<u8>>, object: &str, model: &ta_formats::model3do::Model3do) -> ModelSurface {
    let path = format!("objects3d/{object}.surface");
    let Some(bytes) = load(&path) else { return ModelSurface::None };
    match ta_formats::surface::Surface::parse(&bytes) {
        Ok(surface) if surface.fits(model) => ModelSurface::Own(surface),
        Ok(_) => {
            log::warn!("{path}: not the surface of its model (its pieces or their vertices differ)");
            ModelSurface::Unfit
        }
        Err(e) => {
            log::warn!("{path}: {e}");
            ModelSurface::Unfit
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debris_ground_broad_phase_covers_cell_edges_and_drawn_pads() {
        let map = ta_formats::tnt::TntMap { width: 8, height: 8, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 64], features: vec![ta_formats::tnt::FEATURE_NONE; 64], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let world = ta_sim::world::World::new(&map);
        let ground = Ground { world: &world, drawn: None, rock: None };
        let pos = Vec3::new(31.0, 30.0, 31.0);
        assert!(ground.clear_above(pos, 2.0, -30.0));
        assert!(!ground.clear_above(pos, 2.0, 29.0), "water floor is still a contact plane");
        assert!(!ground.clear_above(pos, 65.0, -30.0), "large mod geometry skips the bounded shortcut");
        let mut field = ta_render::terrain::HeightField { width: 8, height: 8, heights: vec![10; 64], sea_level: 0.0, display: vec![10.0; 64] };
        field.display[3 * 8 + 3] = 100.0; // The far vertex of a cell touched by the sphere.
        let ground = Ground { world: &world, drawn: Some(std::sync::Arc::new(field)), rock: None };
        assert!(!ground.clear_above(pos, 2.0, -30.0), "a raised pad at the edge must reach the exact contact test");
        assert!(ground.clear_above(Vec3::new(31.0, 103.0, 31.0), 2.0, -30.0));
    }

    /// What climbs a crag is drawn up on it as far as it stands out of its hill at that moment, with the battle stopped too: no
    /// pose of a tick has the rock in it. What is not on any, and what is picked up from it, is drawn as ever. A tank half on a
    /// ledge leans, what stands upright does not.
    #[test]
    fn climbers_go_with_the_rock_between_ticks() {
        use crate::crags::Rock;
        use ta_render::crags::CragsSeen;
        use ta_sim::{Fx, FxVec3};
        let fbi = |more: &str| format!("[UNITINFO]{{UnitName=TEST;MaxDamage=1000;BuildTime=100;CanMove=1;MaxVelocity=1;FootprintX=2;FootprintZ=2;{more}}}");
        let data = std::sync::Arc::new(data_of(&[("units/test.fbi", &fbi("")), ("units/kbot.fbi", &fbi("Upright=1;").replace("TEST", "KBOT"))]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let [id, upright] = [("TEST", 200), ("KBOT", 300)].map(|(name, x)| sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::from_ints(x, 0, 200), 0, true).unwrap());
        let mut scene = Scene::default();
        scene.after_tick(&sim);
        let (u, t) = (sim.unit(id).unwrap(), sim.types.get(sim.unit(id).unwrap().type_id));
        let seen = |far: f32| Some(CragsSeen { eye: Vec3::new(200.0, far, 200.0), pixel: 0.001, out: 1.0 });
        let on = |rock: Option<Rock>| Ground { world: &sim.world, drawn: None, rock };
        let about = |seen| on(Some(Rock::made(32, seen, |_, _| [6, 30])));
        let (standing, climbs) = Pose::of(u).on_drawn_ground(&about(seen(1000.0)), t);
        assert!(climbs && standing.pos.y == 10.0, "the tick's pose is on the plain ground");
        assert!(!Pose::of(u).on_drawn_ground(&on(None), t).1 && Pose::of(u).on_drawn_ground(&about(None), t).1, "whether it shows or not");
        let v = scene.visual_mut(id).unwrap();
        let posed = |v: &Visual, ground: &Ground, t: &UnitType, alpha: f32| v.pose(v.stands(alpha, |p| ground.rock_over(p)), ground, t, alpha, 0.0);
        let drawn = |v: &Visual, far: Option<f32>, alpha: f32| posed(v, &about(far.and_then(seen)), t, alpha).pos.y;
        assert_eq!(drawn(v, Some(1000.0), 0.5), 10.0, "none about it");
        v.climbs = [true; 2];
        let up: Vec<f32> = [1000.0, 2600.0, 3000.0, 5000.0].map(|far| drawn(v, Some(far), 0.5)).to_vec();
        assert!(up[0] == 16.0 && up[1] < 16.0 && up[1] > up[2] && up[2] >= 10.0 && up[3] == 10.0, "{up:?}");
        assert_eq!(drawn(v, None, 0.5), 10.0);
        v.climbs = [true, false];
        assert_eq!([0.0, 0.5, 1.0].map(|alpha| drawn(v, Some(1000.0), alpha)), [16.0, 13.0, 10.0], "picked up from it");
        // A ledge before both of them, towards +z, as they look.
        v.climbs = [true; 2];
        let ledge = |far| on(Some(Rock::made(32, seen(far), |_, z| if z > 25 { [8, 30] } else { [0; 2] })));
        let leans = |v: &Visual, far: f32, t: &UnitType| posed(v, &ledge(far), t, 1.0).pitch;
        assert!((-0.5..-0.2).contains(&leans(v, 1000.0, t)) && leans(v, 5000.0, t) == 0.0, "its nose is up: {}", leans(v, 1000.0, t));
        assert!(leans(v, 2600.0, t) > leans(v, 1000.0, t) && leans(v, 2600.0, t) < 0.0);
        let t = sim.types.get(sim.unit(upright).unwrap().type_id);
        let v = scene.visual_mut(upright).unwrap();
        v.climbs = [true; 2];
        assert_eq!(leans(v, 1000.0, t), 0.0);
    }

    /// Lasers and lightning give no kick, beam weapons or not; shells and missiles do.
    #[test]
    fn beams_do_not_kick() {
        use ta_data::RenderType;
        use ta_sim::Trajectory;
        assert_eq!(kick_share(false, RenderType::Laser, Trajectory::Straight), 0.0);
        assert_eq!(kick_share(false, RenderType::Lightning, Trajectory::Straight), 0.0);
        assert_eq!(kick_share(true, RenderType::Shell, Trajectory::Straight), 0.0);
        assert_eq!(kick_share(false, RenderType::Shell, Trajectory::Straight), 0.45);
        assert_eq!(kick_share(false, RenderType::Shell, Trajectory::Ballistic), 1.0);
        assert_eq!(kick_share(false, RenderType::Model, Trajectory::Guided), 0.2);
        assert_eq!(kick_share(false, RenderType::Bomb, Trajectory::Dropped), 0.0);
    }

    #[test]
    fn springs_settle_on_their_target() {
        let mut s = Spring::default();
        for _ in 0..90 {
            s.step(0.3, 12.0, 0.45);
        }
        assert!((s.x - 0.3).abs() < 1e-3, "{}", s.x);
    }

    /// A jolt swings the body (back and forth, each swing smaller) and settles in under a
    /// second; kick on kick never tips it past the most it swings.
    #[test]
    fn a_jolt_swings_and_settles_and_never_tips_it_over() {
        let mut jolt = Jolt::default();
        jolt.kick((-0.6, 0.0));
        let mut swings = Vec::new();
        for _ in 0..30 {
            jolt.tick();
            swings.push(jolt.pitch.x);
        }
        assert!(swings.iter().copied().fold(0.0f32, f32::min) < -0.02, "the nose comes up: {swings:?}");
        assert!(swings.iter().any(|&p| p > 0.0), "and swings back past rest");
        assert!(jolt.pitch.x.abs() < 0.004 && jolt.pitch.v.abs() < 0.08, "settled in a second: {} {}", jolt.pitch.x, jolt.pitch.v);
        let (before, after) = (jolt.before.0, jolt.pitch.x);
        assert_eq!(jolt.at(0.0).0, before);
        assert!((jolt.at(1.0).0 - after).abs() < 1e-6, "drawn between its ticks");
        let mut gun = Jolt::default();
        for _ in 0..200 {
            gun.kick((-RECOIL_MOST, RECOIL_MOST));
            gun.tick();
            assert!(gun.pitch.x.abs() <= JOLT_MOST && gun.roll.x.abs() <= JOLT_MOST);
        }
    }

    /// How hard units' guns kick them, and how far that swings them (degrees), from the game's
    /// own data (`TA_UNITS=a,b` for others), for tuning [`RECOIL`] (on this computer only).
    #[test]
    #[ignore = "requires the locally installed original game"]
    fn recoil_table() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        let types = ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        let weapons = ta_sim::WeaponTypes::compile(&data);
        let names = std::env::var("TA_UNITS").unwrap_or_else(|_| "ARMPW,CORAK,ARMSTUMP,CORRAID,ARMBULL,CORGOL,ARMMART,CORMART,ARMZEUS,CORCAN,ARMFARK,CORKROG,ARMCOM,ARMROY,CORSHIP".into());
        for name in names.split(',') {
            let Some(t) = types.id(name).map(|id| types.get(id)) else { continue };
            let weight = weight(t);
            for &w in t.weapons.iter().flatten() {
                let w = weapons.get(w);
                let k = (w.default_damage.to_f32() / weight * RECOIL * recoil_share(w)).min(RECOIL_MOST);
                let mut jolt = Jolt::default();
                jolt.kick((-k, 0.0));
                let peak = (0..30).map(|_| { jolt.tick(); -jolt.pitch.x }).fold(0.0f32, f32::max);
                eprintln!("{name:9} weight {weight:6.0}  {:18} damage {:6.0} every {:3} ticks: kick {k:.2}, {:.2}°", w.name, w.default_damage.to_f32(), w.reload_ticks, peak.to_degrees());
            }
        }
    }

    /// Pushed from ahead the nose lifts, from its left the left side, whichever way it faces.
    #[test]
    fn a_push_lifts_the_side_it_comes_from() {
        for heading in [0.0f32, 1.0, 2.5, -2.0] {
            let (s, c) = heading.sin_cos();
            let (ahead, left) = (Vec2::new(s, c), Vec2::new(c, -s));
            let (pitch, roll) = push(heading, ahead * 30.0, 0.5);
            assert!((pitch + 0.5).abs() < 1e-5 && roll.abs() < 1e-5, "{heading}: ahead {pitch} {roll}");
            let (pitch, roll) = push(heading, left * 3.0, 0.5);
            assert!(pitch.abs() < 1e-5 && (roll - 0.5).abs() < 1e-5, "{heading}: left {pitch} {roll}");
            let (pitch, roll) = push(heading, -ahead - left, 0.5);
            assert!(pitch > 0.3 && roll < -0.3, "{heading}: from behind and the right, the tail and the right side lift");
        }
        assert_eq!(push(0.0, Vec2::ZERO, 1.0), (0.0, 0.0), "right on it: no way to be pushed");
    }

    /// Game data from TDF files (path, text), loaded as a mod's folder is.
    fn data_of(files: &[(&str, &str)]) -> ta_data::GameData {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("ta-scene-pads-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        for (path, text) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = ta_data::GameData::load(&vfs);
        std::fs::remove_dir_all(&dir).ok();
        data
    }

    /// A vehicle whose model hangs below where it stands (the Weasel's wheels) is drawn raised by
    /// as much, its muzzle's flash, hidden, aside; a walker (its legs set by its script), a
    /// building and a vehicle standing on its origin are not.
    #[test]
    fn a_vehicle_hanging_below_where_it_stands_is_drawn_raised() {
        let unit = |name: &str, keys: &str| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nMaxDamage=100;\nBuildTime=100;\nFootprintX=2;\nFootprintZ=2;\n{keys}\n}}\n"));
        let files = [unit("WHEELS", "TEDClass=TANK;\nBMcode=1;\nMaxVelocity=2;"), unit("LEGS", "TEDClass=KBOT;\nBMcode=1;\nMaxVelocity=2;"), unit("TOWER", "TEDClass=FORT;")];
        let data = data_of(&files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>());
        let types = ta_sim::UnitTypes::compile(&data, &|_| None);
        let one = ta_formats::model3do::FIXED_ONE;
        let at = |y: f32| [0, (y * one) as i32, 0];
        let piece = |name: &str, low: f32, high: f32| ta_formats::model3do::Piece {
            name: name.into(),
            vertices: vec![[-(4.0 * one) as i32, (low * one) as i32, 0], at(high), [(4.0 * one) as i32, (low * one) as i32, (3.0 * one) as i32]],
            primitives: vec![ta_formats::model3do::Primitive { color_index: 0, indices: vec![0, 1, 2], texture: None }],
            parent: None,
            offset: [0; 3],
            selection_primitive: None,
            children: Vec::new(),
        };
        let weasel = ta_formats::model3do::Model3do { pieces: vec![piece("base", -5.5, 10.75), piece("flare", -20.0, -18.0)] };
        let upright = ta_formats::model3do::Model3do { pieces: vec![piece("base", 0.0, 12.0)] };
        let ride = |name: &str, m: &ta_formats::model3do::Model3do| ride_height(types.get(types.id(name).unwrap()), &PieceBounds::of(m), &vec![Mat4::IDENTITY; m.pieces.len()], m);
        assert_eq!(ride("WHEELS", &weasel), Some(5.5), "raised to stand on its wheels, the flash aside");
        assert_eq!(ride("WHEELS", &upright), None);
        assert_eq!(ride("LEGS", &weasel), None, "a walker's legs are its script's");
        assert_eq!(ride("TOWER", &weasel), None, "a building is set in the ground as it is");
        // (Hidden by its script once built, a piece hangs nowhere.)
        let hidden = [Mat4::IDENTITY, Mat4::ZERO];
        let low = ta_formats::model3do::Model3do { pieces: vec![piece("base", 0.0, 12.0), piece("tracks", -6.0, 0.0)] };
        assert_eq!(ride_height(types.get(types.id("WHEELS").unwrap()), &PieceBounds::of(&low), &hidden, &low), None);
    }

    /// A ship that goes ashore, its model standing up on its legs (the hull 16 over its base) as its
    /// script leaves it, lies on the water all the same, by its hull; ashore, and once the script has
    /// lowered the hull itself, it is drawn as it is. A ship that stays at sea floats as TA has it.
    #[test]
    fn a_walking_ship_lies_on_the_water() {
        let unit = |name: &str, class: &str| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nMaxDamage=100;\nBuildTime=100;\nFootprintX=2;\nFootprintZ=2;\nTEDClass=SHIP;\nBMcode=1;\nMaxVelocity=2;\nFloater=1;\nMovementClass={class};\n}}\n"));
        let classes = "[CLASS0] { Name=BOATA2; FootprintX=2; FootprintZ=2; MinWaterDepth=-40; MaxSlope=16; MaxWaterSlope=255; }\n[CLASS1] { Name=BOATS2; FootprintX=2; FootprintZ=2; MinWaterDepth=3; MaxSlope=255; }\n";
        let files = [("gamedata/moveinfo.tdf".to_string(), classes.to_string()), unit("WALKER", "BOATA2"), unit("SHIP", "BOATS2")];
        let data = data_of(&files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>());
        let types = ta_sim::UnitTypes::compile(&data, &|_| None);
        let one = ta_formats::model3do::FIXED_ONE;
        let piece = |name: &str, low: f32, high: f32| ta_formats::model3do::Piece {
            name: name.into(),
            vertices: [low, high, low].iter().zip([-4.0, 0.0, 4.0]).map(|(&y, x)| [(x * one) as i32, (y * one) as i32, 0]).collect(),
            primitives: vec![ta_formats::model3do::Primitive { color_index: 0, indices: vec![0, 1, 2], texture: None }],
            parent: None,
            offset: [0; 3],
            selection_primitive: None,
            children: Vec::new(),
        };
        // Its hull ends 2 under its own origin; its legs, longer, are hidden at sea.
        let m = ta_formats::model3do::Model3do { pieces: vec![piece("hull", -2.0, 9.0), piece("leg", -16.0, 0.0), piece("deck", 5.0, 30.0)] };
        let up = Mat4::from_translation(Vec3::Y * 16.0);
        let pose = [up, Mat4::ZERO, up];
        let (walker, ship) = (types.by_name("WALKER").unwrap(), types.by_name("SHIP").unwrap());
        assert_eq!(floats_on(walker, &PieceBounds::of(&m), &pose, &m), Some((0, -2.0)));
        assert_eq!(floats_on(ship, &PieceBounds::of(&m), &pose, &m), None);
        let u = Unit::new(UnitId { slot: 3, generation: 0 }, walker.id, 0, ta_sim::FxVec3::ZERO);
        let drawn = |wet: bool, hull: f32| {
            let mut motion = Motion::new(&u, walker);
            motion.beach(wet, hull, true);
            motion.fresh = false;
            let mut pose = Pose::of(&u);
            motion.apply(&mut pose, 0.5, 7.0);
            pose.pos.y
        };
        assert!((drawn(true, 0.0) - drawn(true, 14.0) - 14.0).abs() < 1e-3, "down on the water");
        assert_eq!(drawn(true, -3.0), drawn(true, 0.0), "a hull that reaches under the water is not raised");
        assert_eq!(drawn(false, 14.0), 0.0, "ashore, on its legs");
        // (On its way out of the water it comes up as it goes.)
        let mut motion = Motion::new(&u, walker);
        motion.beach(true, 14.0, true);
        motion.fresh = false;
        let mut last = f32::MIN;
        for _ in 0..BEACHING_TICKS as usize {
            motion.beach(false, 14.0, false);
            let y = -(motion.depth + motion.hangs[1]) * motion.afloat[1];
            assert!(y > last && y - last < 1.0 || last == f32::MIN, "{last} to {y}");
            last = y;
        }
        assert!(last.abs() < 1e-3);
    }

    /// The vehicles of the install (and of the mod `TA_TEST_MOD=<mod folder>` mounted over it)
    /// drawn raised, and how far: of TA's own, the Weasel alone; and what its ships that go ashore
    /// float on, and how far that hangs over the water (`cargo test --release -p ta_game
    /// --bin ta-reborn scene::tests::vehicles_drawn_raised -- --ignored --nocapture`).
    #[test]
    #[ignore = "reads the install"]
    fn vehicles_drawn_raised() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let module = std::env::var("TA_TEST_MOD").ok().map(|dir| ta_vfs::mods::read_mod(std::path::Path::new(&dir)).unwrap().expect("a mod's folder"));
        let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
        let vfs = mounted.vfs;
        let data = ta_data::GameData::load(&vfs);
        let types = ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        let mut raised = Vec::new();
        for t in &types.types {
            let Some(m) = vfs.read_opt(&format!("objects3d/{}.3do", t.def.object.to_ascii_lowercase())).and_then(|b| ta_formats::model3do::Model3do::parse(&b).ok()) else { continue };
            let standing = still::standing_pose(t);
            if let Some(lift) = ride_height(t, &PieceBounds::of(&m), &standing, &m) {
                println!("{:<10} {lift:.1}", t.name);
                raised.push(t.name.clone());
            }
            if let Some((piece, low)) = floats_on(t, &PieceBounds::of(&m), &standing, &m) {
                println!("{:<10} floats on its {}, {:.1} over the water", t.name, m.pieces[piece].name, standing[piece].w_axis.y + low);
            }
        }
        if module.is_none() {
            assert_eq!(raised, ["CORFAV"], "of TA's own vehicles, the Weasel alone hangs below where it stands");
        }
    }

    /// One of ours its own side was taking apart, let go whole again: drawn filling back in
    /// from where it was left over half a second, not whole at once.
    #[test]
    fn a_unit_let_go_whole_again_fills_back_in() {
        use ta_sim::{Command, Fx, FxVec3, Order};
        let data = std::sync::Arc::new(data_of(&[
            ("units/test.fbi", "[UNITINFO]{UnitName=TEST;MaxDamage=1000;BuildTime=600;BuildCostMetal=60;FootprintX=1;FootprintZ=1;}"),
            ("units/rec.fbi", "[UNITINFO]{UnitName=REC;Builder=1;WorkerTime=100;CanMove=1;MaxVelocity=1;BuildDistance=128;CanReclamate=1;FootprintX=1;FootprintZ=1;}"),
        ]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = sim.types.id("TEST").unwrap();
        let id = sim.spawn_unit(kind, 0, FxVec3::from_ints(200, 10, 200), 0, true).unwrap();
        let rec = sim.spawn_unit(sim.types.id("REC").unwrap(), 0, FxVec3::from_ints(160, 10, 200), 0, true).unwrap();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(0));
        let drawn = |scene: &mut Scene, sim: &Sim| {
            let d = scene.instances(sim, 0.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0).into_iter().find(|d| d.key == DrawInstance::unit_key(id.slot, id.generation)).unwrap();
            (d.build, d.flags & FLAG_BUILDING != 0)
        };
        scene.after_tick(&sim);
        // Taken apart to about half...
        let mut order = vec![Command::Order { player: 0, units: vec![rec], order: Order::ReclaimUnit(id), queue: false }];
        for _ in 0..600 {
            sim.step(&std::mem::take(&mut order));
            scene.after_tick(&sim);
            if sim.unit(id).unwrap().build_progress.to_f32() < 0.6 {
                break;
            }
        }
        let left = sim.unit(id).unwrap().build_progress.to_f32();
        assert!(left < 0.6, "half taken apart: {left}");
        // ...and let go: whole again a second later.
        sim.step(&[Command::Order { player: 0, units: vec![rec], order: Order::Stop, queue: false }]);
        scene.after_tick(&sim);
        let mut seen = Vec::new();
        for _ in 0..120 {
            sim.step(&[]);
            scene.after_tick(&sim);
            if sim.unit(id).unwrap().is_complete() {
                seen.push(drawn(&mut scene, &sim));
            }
        }
        assert!(seen.len() > MENDED_TICKS as usize, "whole again: {seen:?}");
        let hold = MENDED_HOLD as usize;
        assert!(seen[..hold].iter().all(|&(b, frame)| frame && (b - left).abs() < 0.05), "its frame lingers as it was left ({left}): {seen:?}");
        let (fading, _) = seen[(hold + MENDED_TICKS as usize) / 2];
        assert!(fading > left + 0.05 && fading < 0.95, "then fills back in by degrees: {seen:?}");
        assert!(seen.windows(2).all(|w| w[1].0 >= w[0].0), "never back: {seen:?}");
        assert_eq!(seen[MENDED_TICKS as usize], (1.0, false), "whole, and no frame, within two seconds: {seen:?}");
    }

    /// A building's frame laid on its site flares once, its wireframe lit (the flags' flare
    /// bits), fading over a second; never again while it stands unbuilt (it flared again every
    /// second and a bit, a glow over it). One there as the battle is loaded does not.
    #[test]
    fn a_frame_laid_flares_once() {
        use ta_sim::{Fx, FxVec3};
        let data = std::sync::Arc::new(data_of(&[("units/test.fbi", "[UNITINFO]{UnitName=TEST;MaxDamage=1000;BuildTime=600;BuildCostMetal=60;FootprintX=1;FootprintZ=1;}")]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = sim.types.id("TEST").unwrap();
        let old = sim.spawn_unit(kind, 0, FxVec3::from_ints(100, 10, 100), 0, false).unwrap();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(0));
        scene.after_tick(&sim);
        let flare_of = |scene: &mut Scene, sim: &Sim, id: UnitId| {
            let d = scene.instances(sim, 0.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0).into_iter().find(|d| d.key == DrawInstance::unit_key(id.slot, id.generation)).unwrap();
            assert!(d.flags & FLAG_BUILDING != 0);
            (d.flags >> ta_render::model::FLAG_FLARE_SHIFT) & 255
        };
        sim.step(&[]);
        scene.after_tick(&sim);
        let new = sim.spawn_unit(kind, 0, FxVec3::from_ints(200, 10, 200), 0, false).unwrap();
        let mut flares = Vec::new();
        for _ in 0..120 {
            sim.step(&[]);
            scene.after_tick(&sim);
            flares.push(flare_of(&mut scene, &sim, new));
            assert_eq!(flare_of(&mut scene, &sim, old), 0, "one there as the battle began: no flare");
        }
        assert!(flares[0] > 200, "at once, bright: {flares:?}");
        assert!(flares.windows(2).all(|w| w[1] <= w[0]), "fading, never flaring again: {flares:?}");
        assert!(flares[FLARE_TICKS as usize..].iter().all(|&f| f == 0), "gone within a second: {flares:?}");
    }

    /// Quality comparisons restore a snapshot from before the battle. A later hit must not
    /// tint its restored unit until the old clock catches up; real damage must still flash.
    #[test]
    fn benchmark_rewind_discards_future_hit_flashes() {
        use ta_sim::{Fx, FxVec3};
        let data = std::sync::Arc::new(data_of(&[("units/test.fbi", "[UNITINFO]{UnitName=TEST;MaxDamage=1000;BuildTime=100;FootprintX=1;FootprintZ=1;}")]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = sim.types.id("TEST").unwrap();
        let id = sim.spawn_unit(kind, 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
        sim.tick = 480;
        let saved = sim.clone();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(0));
        scene.after_tick(&sim);
        let appearance = |scene: &mut Scene, sim: &Sim| {
            let drawn = scene.instances(sim, 0.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0);
            assert_eq!(drawn.len(), 1);
            ((drawn[0].flags >> ta_render::model::FLAG_HIT_SHIFT) & 255, drawn[0].damage)
        };
        sim.tick = 1199;
        scene.after_tick(&sim);
        sim.tick += 1;
        scene.after_tick(&sim);
        scene.visual_mut(id).unwrap().hit = (sim.tick, 1.0);
        assert!(appearance(&mut scene, &sim).0 > 0, "ordinary damage flashes");
        let before = appearance(&mut scene, &sim);
        scene.reduced_flashes = true;
        assert_eq!(appearance(&mut scene, &sim), (0, before.1), "the preference removes the flash without losing damage wear");
        scene.reduced_flashes = false;
        assert_eq!(appearance(&mut scene, &sim), before, "toggling back keeps the original hit timing");
        sim = saved;
        scene.after_tick(&sim);
        scene.after_tick(&sim); // Game::restore settles interpolation at the snapshot.
        assert_eq!(appearance(&mut scene, &sim), (0, 0.0), "no damage from the discarded future");
        for _ in 0..195 { // The complete settings pass, well before the discarded hit.
            sim.tick += 1;
            scene.after_tick(&sim);
            assert_eq!(appearance(&mut scene, &sim).0, 0);
        }
        sim.tick += 1;
        scene.after_tick(&sim);
        scene.visual_mut(id).unwrap().hit = (sim.tick, 1.0);
        assert!(appearance(&mut scene, &sim).0 > 0, "new hits still flash");
        for _ in 0..7 {
            sim.tick += 1;
            scene.after_tick(&sim);
        }
        assert_eq!(appearance(&mut scene, &sim).0, 0, "the new flash fades normally");
    }

    #[test]
    fn side_skins_follow_allies_capture_spectators_and_dying_units() {
        use ta_sim::{Fx, FxVec3};
        let data = std::sync::Arc::new(data_of(&[("units/test.fbi", "[UNITINFO]{UnitName=TEST;MaxDamage=1000;BuildTime=100;FootprintX=1;FootprintZ=1;}")]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<_> = (0..3).map(|color| ta_sim::PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        sim.set_team(2, 0);
        let kind = sim.types.id("TEST").unwrap();
        let ids: Vec<_> = (0..3).map(|owner| sim.spawn_unit(kind, owner, FxVec3::from_ints(100 + i64::from(owner) * 100, 0, 200), 0, true).unwrap()).collect();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(11));
        scene.enemy_models.insert(kind, Some(22));
        scene.after_tick(&sim);
        let appearance = |scene: &mut Scene, sim: &Sim| {
            scene.instances(sim, 0.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0).iter().map(|d| (d.team, d.model)).collect::<Vec<_>>()
        };
        let checksum = sim.checksum();
        assert_eq!(appearance(&mut scene, &sim), [(0, 11), (1, 22), (2, 11)], "side zero and its ally use own paint in benchmarks/omniscient views");
        scene.skin_viewer = 1;
        assert_eq!(appearance(&mut scene, &sim), [(0, 22), (1, 11), (2, 22)], "a spectator switches perspective even while paused");
        assert_eq!(sim.checksum(), checksum, "cosmetic rendering cannot change simulation state");
        scene.skin_viewer = 0;
        sim.set_team(2, 2);
        assert_eq!(appearance(&mut scene, &sim), [(0, 11), (1, 22), (2, 22)], "changed alliances update immediately");
        sim.transfer_unit(ids[1], 0);
        assert_eq!(appearance(&mut scene, &sim), [(0, 11), (0, 11), (2, 22)], "a captured unit adopts its new owner's cosmetic choice");
        sim.transfer_unit(ids[1], 1);
        appearance(&mut scene, &sim);
        assert_eq!(scene.model_for_unit(&sim, ids[1], kind, 0), Some(22));
        // The fixture has no real mesh, so supply a last drawn piece for the remnant path.
        scene.visual_mut(ids[1]).unwrap().matrices = vec![Mat4::IDENTITY];
        scene.visual_mut(ids[0]).unwrap().matrices = vec![Mat4::IDENTITY];
        sim.remove_unit(ids[1]);
        sim.remove_unit(ids[0]);
        sim.step(&[]);
        scene.after_tick(&sim);
        assert!(sim.unit(ids[1]).is_none());
        assert_eq!(scene.model_for_unit(&sim, ids[1], kind, 0), Some(22), "thrown pieces retain the departed enemy's paint");
        assert_eq!(scene.model_for_unit(&sim, ids[0], kind, 0), Some(11), "simultaneous losses retain their own side's paint");
        assert_eq!(scene.take_departed(ids[1]).unwrap().model, 22, "whole-body remains retain the same paint");
        assert_eq!(scene.take_departed(ids[0]).unwrap().model, 11, "remnants can be consumed in event order, independently of unit slots");
    }

    /// Buildings on land level the drawn ground under them, at their base: a pad over the
    /// footprint at the height the simulation stands them (the highest ground under it, on a
    /// slope), which is where they are drawn; laid once, as they are put down (a frame yet).
    /// What floats on the sea or stands in it lays none.
    #[test]
    fn buildings_on_land_lay_pads_at_their_base() {
        use ta_sim::{Fx, FxVec3};
        let building = |name: &str, keys: &str| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nBuildTime=100;\nFootprintX=4;\nFootprintZ=3;\n{keys}\n}}\n"));
        let files = [building("PLANT", ""), building("RAFT", "Floater=1;"), building("TIDAL", "MinWaterDepth=10;")];
        let data = std::sync::Arc::new(data_of(&files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>()));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        // 64 x 64 cells rising 3 a cell westwards, out of a sea at 40 in the east (from x 54).
        let cells = 64 * 64;
        let heights = (0..cells).map(|i| (200 - 3 * (i % 64) as i32) as u8).collect();
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 40, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![ta_formats::tnt::FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
        let plant = sim.spawn_unit(id(&sim, "PLANT"), 0, FxVec3::from_ints(400, 0, 400), 0, false).unwrap();
        let wet = [
            sim.spawn_unit(id(&sim, "PLANT"), 0, FxVec3::from_ints(900, 0, 200), 0, true).unwrap(),
            sim.spawn_unit(id(&sim, "RAFT"), 0, FxVec3::from_ints(960, 0, 400), 0, true).unwrap(),
            sim.spawn_unit(id(&sim, "TIDAL"), 0, FxVec3::from_ints(960, 0, 700), 0, true).unwrap(),
        ];
        let mut scene = Scene::default();
        scene.after_tick(&sim);
        let pads = scene.take_pads(&sim, Some(0));
        assert_eq!(pads.len(), 1, "one pad, the frame's on land: {pads:?}");
        let u = sim.unit(plant).unwrap();
        let (x0, z0) = u.occupied_origin.unwrap();
        assert_eq!(pads[0].cells, [x0, z0, x0 + 4, z0 + 3]);
        assert_eq!(pads[0].height, (200 - 3 * x0) as f32, "at the footprint's west, uphill, edge");
        assert_eq!(pads[0].height, u.pos.y.to_f32());
        assert_eq!(scene.unit_position(plant, 0.5).unwrap().y, pads[0].height, "drawn on it");
        for w in wet {
            assert!(ground_pad(&sim, sim.unit(w).unwrap()).is_none());
        }
        scene.after_tick(&sim);
        assert!(scene.take_pads(&sim, Some(0)).is_empty(), "laid once");
    }

    /// The ground tells nothing of a building the viewer has not seen: an enemy's lies as it was until they see it there. Then
    /// it is levelled, once, and one gone before they saw it never levels any.
    #[test]
    fn the_ground_tells_of_no_building_unseen() {
        use ta_sim::{Fx, FxVec3};
        let unit = |name: &str, keys: &str| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nBuildTime=100;\nFootprintX=4;\nFootprintZ=3;\n{keys}\n}}\n"));
        let files = [unit("PLANT", ""), unit("SCOUT", "SightDistance=300;CanMove=1;MaxVelocity=1;")];
        let data = std::sync::Arc::new(data_of(&files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>()));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let cells = 128 * 128;
        let heights = (0..cells).map(|i| (200 - (i % 128) as i32) as u8).collect();
        let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![ta_formats::tnt::FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = |color: u8| ta_sim::PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false };
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &[player(0), player(1)], 7);
        let put = |sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64| {
            let kind = sim.types.id(name).unwrap();
            sim.spawn_unit(kind, owner, FxVec3::from_ints(x, 0, z), 0, true).unwrap()
        };
        let mine = put(&mut sim, "PLANT", 0, 300, 300);
        let (theirs, lost) = (put(&mut sim, "PLANT", 1, 1600, 1600), put(&mut sim, "PLANT", 1, 1600, 400));
        let corner = |sim: &Sim, id: UnitId| sim.unit(id).unwrap().occupied_origin.unwrap();
        let (my_corner, their_corner) = (corner(&sim, mine), corner(&sim, theirs));
        let mut scene = Scene::default();
        let laid = |scene: &mut Scene, sim: &mut Sim, viewer: Option<u8>| {
            sim.step(&[]);
            scene.after_tick(sim);
            scene.take_pads(sim, viewer).iter().map(|p| (p.cells[0], p.cells[1])).collect::<Vec<_>>()
        };
        assert_eq!(laid(&mut scene, &mut sim, Some(0)), [my_corner], "theirs are out of sight");
        assert!((0..20).all(|_| laid(&mut scene, &mut sim, Some(0)).is_empty()));
        sim.remove_unit(lost);
        put(&mut sim, "SCOUT", 0, 1500, 1500);
        let seen: Vec<_> = (0..20).flat_map(|_| laid(&mut scene, &mut sim, Some(0))).collect();
        assert_eq!(seen, [their_corner], "the scout sees it");
        assert!(scene.unpadded.is_empty(), "the lost one is waited for no more");
        // (The game gone back: all that stands is laid again, as it is seen.)
        scene.forget_pads_after(&sim);
        assert_eq!(scene.take_pads(&sim, Some(0)).len(), 2);
        // Whoever sees everything sees the ground as it lies, and so does the building's own side.
        for viewer in [None, Some(1)] {
            let mut scene = Scene::default();
            scene.after_tick(&sim);
            assert!(scene.take_pads(&sim, viewer).iter().any(|p| (p.cells[0], p.cells[1]) == their_corner), "{viewer:?}");
        }
    }

    #[test]
    fn turns_interpolate_the_short_way_round() {
        let turn = |a: i32, b: i32, alpha: f32| a as f32 + (b.wrapping_sub(a) as i16) as f32 * alpha;
        // From just short of a full turn to just past it: forward through zero.
        assert_eq!(turn(65000, 536, 0.5), 65536.0);
        assert_eq!(turn(-100, 100, 0.25), -50.0);
    }

    /// The pieces are drawn where the simulation has them (fire points, nano sprays): both
    /// apply the scripts' moves and turns about every axis with the same signs (x moves and
    /// z turns negated, docs/FORMATS.md). Skipped without a TA install.
    #[test]
    fn pieces_are_drawn_where_the_simulation_has_them() {
        use ta_sim::FxVec3;
        use ta_sim::cob::CobInstance;
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        if vfs.mount_game_dir(&install.root, "base").is_err() {
            return;
        }
        let data = ta_data::GameData::load(&vfs);
        let types = ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        for name in ["ARMAVP", "CORACK", "ARMSOLAR", "CORVP", "ARMCOM"] {
            let Some(id) = types.id(name) else { continue };
            let t = types.get(id);
            let Some(program) = t.script.clone() else { continue };
            let mut u = Unit::new(UnitId { slot: 0, generation: 0 }, id, 0, FxVec3::from_ints(1000, 50, 700));
            (u.heading, u.pitch, u.roll) = (9000, 700, -400);
            // Every piece moved and turned on every axis, by different amounts.
            let mut cob = CobInstance::new(program);
            for (k, p) in cob.pieces.iter_mut().enumerate() {
                let k = k as i32 + 1;
                p.offset = [(k * 37 % 11 - 5) << 16, (k * 13 % 7 - 3) << 16, (k * 29 % 9 - 4) << 16];
                p.rotation = [k * 2311 % 8000 - 4000, k * 4057 % 16000 - 8000, k * 3001 % 6000 - 3000];
            }
            u.cob = Some(cob);
            let mut drawn = Vec::new();
            piece_matrices(&u, t, Pose::of(&u).matrix(), &mut drawn);
            for (i, m) in drawn.iter().enumerate() {
                let sim = Vec3::from_array(ta_sim::piece_world_position(&u, t, u.cob.as_ref(), i).to_f32());
                let at = m.w_axis.truncate();
                assert!((at - sim).length() < 0.05, "{name} piece {i}: drawn at {at}, the simulation has it at {sim}");
            }
        }
    }

    /// How a unit is put through its shots in [`shots_set_off_from_their_muzzles_as_drawn`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Way {
        /// Standing still, its target ahead.
        Standing,
        /// At its top speed on a straight course past its targets (a walker walking; a ship at
        /// sea).
        TopSpeed,
        /// Round and round its target.
        Turning,
        /// A gunship attacking: strafing round its target.
        Strafing,
        /// A plane in flight, attacking.
        InFlight,
    }

    /// The units shot with: TA's own, a mod's with `TA_TEST_MOD=<mod folder>` (those of Forged
    /// Alliance's the report names), or `TA_UNITS=a,b`.
    fn shooters(modded: bool) -> Vec<String> {
        if let Ok(only) = std::env::var("TA_UNITS") {
            return only.split(',').map(|s| s.trim().to_ascii_uppercase()).collect();
        }
        let mut names = vec!["CORLLT", "ARMSTUMP", "ARMFLASH", "ARMPW", "CORAK", "ARMHAM", "CORKROG", "ARMROY", "CORSNAP", "ARMBRAWL", "CORAPE", "ARMTHUND"];
        if modded {
            names.extend(["URA0401", "URS0201", "UAL0401", "UEL0303", "XRL0403", "UAA0310", "XSA0402", "URA0203", "UEA0305", "XRA0305", "URL0301", "XSL0001", "UES0201", "URS0302"]);
        }
        names.into_iter().map(String::from).collect()
    }

    /// The ways a unit of `t` is put through its shots.
    fn ways(t: &UnitType) -> &'static [Way] {
        match t.locomotion {
            Locomotion::Static => &[Way::Standing],
            Locomotion::Air if t.is_plane() => &[Way::InFlight],
            Locomotion::Air if t.hover_attack => &[Way::Strafing, Way::Turning],
            Locomotion::Air => &[Way::Turning],
            _ => &[Way::Standing, Way::TopSpeed, Way::Turning],
        }
    }

    /// What one unit's shots in one way came to: how many, the farthest each set off from its
    /// muzzle as drawn (before: from where the game fired it; now: from where the effects set it
    /// off), and those whose muzzle leapt over the tick (taken where it landed).
    #[derive(Default)]
    struct Shots {
        count: usize,
        before: f32,
        now: f32,
        worst: String,
        leapt: usize,
        /// Ticks an aircraft banked over a degree both as drawn and in the simulation: the same
        /// way, and opposite ways.
        bank_same: usize,
        bank_opposite: usize,
    }

    /// Every shot sets off from its muzzle where the frame that first shows it draws it: the
    /// muzzle as drawn (the unit's pose with its springs, its walk and work clips and its guns'
    /// kicks, as `instances` draws it, its hidden pieces seen posed) against where the effects set
    /// the shot off (`Scene::drawn_muzzle`, `Anchor`), within 4 px, in the frame just after the
    /// tick it was fired at and halfway through that tick; for units standing, at top speed,
    /// turning, strafing, walking, at sea and in flight; TA's own, and Forged Alliance's with
    /// `TA_TEST_MOD=<the supcom-factions mod's folder>` (or `TA_UNITS=a,b`). It also tells how far
    /// each started from that muzzle before (where the game fired it), and which way aircraft
    /// bank as drawn and in the simulation (`TA_TRACE=1`: tick by tick). Skipped without a TA
    /// install (`--nocapture` for the table).
    #[test]
    fn shots_set_off_from_their_muzzles_as_drawn() {
        use std::sync::Arc;
        use ta_sim::{Command, Fx, FxVec3, Order, Target};
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let module = std::env::var("TA_TEST_MOD").ok().map(|dir| ta_vfs::mods::read_mod(std::path::Path::new(&dir)).unwrap().expect("TA_TEST_MOD: a mod's folder"));
        let mounted = ta_vfs::mods::mount(Some(&install.root), None, &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
        mounted.install.unwrap();
        mounted.mods.unwrap();
        let vfs = mounted.vfs;
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
        // Land to the west (60 px high), the sea to the east (40 px deep): 4096 by 2560 px.
        let (w, h) = (256usize, 160usize);
        let heights: Vec<u8> = (0..w * h).map(|i| if i % w < 160 { 60 } else { 0 }).collect();
        let map = ta_formats::tnt::TntMap { width: w as u32, height: h as u32, sea_level: 40, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![ta_formats::tnt::FEATURE_NONE; w * h], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<ta_sim::PlayerSetup> = (0..2).map(|i| ta_sim::PlayerSetup { side: ["ARM", "CORE"][i].into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(100_000), energy: Fx::from_int(1_000_000), ai: false }).collect();
        let at = |x: f32, z: f32| FxVec3::new(Fx::from_f64(x as f64), Fx::from_int(60), Fx::from_f64(z as f64));
        let (land, sea) = (types.id("CORRAD").or_else(|| types.id("ARMRAD")).expect("a radar tower"), types.id("CORPT").or_else(|| types.id("ARMPT")).expect("a patrol boat"));
        let mut table: Vec<(String, Way, Shots)> = Vec::new();
        let mut library = ta_render::model::ModelLibrary::default();
        for name in shooters(module.is_some()) {
            let Some(kind) = types.id(&name) else {
                println!("{name}: not in the game's data");
                continue;
            };
            let t = types.get(kind);
            for &way in ways(t) {
                let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 7);
                // (Its reach: its weapons' that fire of their own accord, else a bomber's bombs;
                // its targets within the shortest.)
                let weapons: Vec<&ta_sim::WeaponType> = t.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w)).collect();
                let own: Vec<f32> = weapons.iter().filter(|w| !w.command_fire).map(|w| w.range.to_f32()).collect();
                let ranges = if own.is_empty() { weapons.iter().map(|w| w.range.to_f32()).collect() } else { own };
                let (reach, least) = (ranges.iter().copied().fold(0.0f32, f32::max), ranges.iter().copied().fold(f32::MAX, f32::min));
                if reach <= 0.0 {
                    println!("{name}: no weapons");
                    break;
                }
                for p in &mut sim.players {
                    p.cheats.invulnerable = true;
                }
                let naval = t.locomotion == Locomotion::Naval;
                let (x0, z0) = if naval { (3300.0, 1000.0) } else { (1000.0, 1000.0) };
                let target_kind = if naval { sea } else { land };
                let near = (least * 0.6).clamp(60.0, 400.0);
                let spawn = |sim: &mut Sim, x: f32, z: f32| {
                    let id = if t.locomotion == Locomotion::Air { sim.spawn_airborne(kind, 0, at(x, z), 0, None) } else { sim.spawn_unit(kind, 0, at(x, z), 0, true) };
                    id.expect("the shooter stands")
                };
                let target = |sim: &mut Sim, x: f32, z: f32| sim.spawn_unit(target_kind, 1, at(x, z), 0, true).expect("a target stands");
                let order = |id: UnitId, order: Order, queue: bool| Command::Order { player: 0, units: vec![id], order, queue };
                let (id, first): (UnitId, Vec<Command>) = match way {
                    Way::Standing | Way::Strafing => {
                        let id = spawn(&mut sim, x0, z0);
                        let aim = target(&mut sim, x0, z0 + near);
                        (id, vec![order(id, Order::Attack(Target::Unit(aim)), false)])
                    }
                    Way::TopSpeed => {
                        let id = spawn(&mut sim, x0, z0);
                        for k in 0..5 {
                            target(&mut sim, x0 + near.min(250.0), z0 + 200.0 + k as f32 * 300.0);
                        }
                        (id, vec![order(id, Order::Move(at(x0, z0 + 1500.0)), false)])
                    }
                    Way::Turning => {
                        let r = (reach * 0.4).clamp(120.0, 300.0);
                        let (cx, cz) = (x0 + r, z0 + 400.0);
                        target(&mut sim, cx, cz);
                        let id = spawn(&mut sim, cx - r, cz);
                        let points = (0..32).map(|k| {
                            let a = k as f32 / 16.0 * std::f32::consts::TAU;
                            order(id, Order::Move(at(cx - r * a.cos(), cz + r * a.sin())), k > 0)
                        });
                        (id, points.collect())
                    }
                    Way::InFlight => {
                        // (Its runs at a target, there and back; seen from a radar tower of ours
                        // beside it.)
                        let id = spawn(&mut sim, x0, z0 - 600.0);
                        let aim = target(&mut sim, x0, z0 + 300.0);
                        sim.spawn_unit(land, 0, at(x0 + 160.0, z0 + 300.0), 0, true);
                        (id, vec![order(id, Order::Attack(Target::Unit(aim)), false)])
                    }
                };
                let mut scene = Scene::default();
                // (Its model's gaits, clips, legs and guns as the game reads them; the guns' room
                // from its shapes as the game builds them, without a renderer.)
                let object = t.def.object.to_ascii_lowercase();
                let load = |p: &str| vfs.read_opt(p);
                if let Some(m) = vfs.read_opt(&format!("objects3d/{object}.3do")).and_then(|b| ta_formats::model3do::Model3do::parse(&b).ok()) {
                    scene.read_model(t, &object, &m, &load);
                    let shape = library.id(&object).unwrap_or_else(|| library.add_shape(&object, &m, &data.palette));
                    if let Some(guns) = recoil::Guns::of(t, library.corners(shape)) {
                        scene.guns.insert(kind, Arc::new(guns));
                    }
                }
                scene.models.insert(kind, Some(1));
                scene.models.insert(target_kind, Some(2));
                scene.keep_hidden = true;
                let bounds = (Vec2::ZERO, Vec2::new(4096.0, 2560.0));
                let mut row = Shots::default();
                let mut commands = first;
                // (Drawn once before, as a battle's frames have drawn it before it fires.)
                scene.after_tick(&sim);
                scene.instances(&sim, 0.0, &|_| false, &|_| true, bounds, 0.0);
                for tick in 0..360 {
                    sim.step(&std::mem::take(&mut commands));
                    scene.after_tick(&sim);
                    let events = sim.take_events();
                    scene.jolt(&sim, &events);
                    let fired: Vec<(usize, Vec3, Vec3, usize)> = events
                        .iter()
                        .filter_map(|e| match e {
                            SimEvent::WeaponFired { unit, weapon, pos, target, piece: Some(piece), .. } if *unit == id => Some((*piece, Vec3::from_array(pos.to_f32()), Vec3::from_array(target.to_f32()), *weapon)),
                            _ => None,
                        })
                        .collect();
                    for alpha in [0.0, 0.5] {
                        // Where the effects set each shot off (as the frame does, before it draws
                        // its units)...
                        let now = game_seconds(sim.tick, alpha) as f32;
                        let starts: Vec<Option<(Vec3, bool)>> = fired
                            .iter()
                            .map(|&(piece, pos, target, weapon)| {
                                let (muzzle, _) = scene.drawn_muzzle(&sim, id, piece, alpha)?;
                                let speed = crate::effects::anchor::launch_speed(sim.weapon_types.get(weapon));
                                let start = crate::effects::anchor::Anchor::new(muzzle, pos, now, speed, pos.distance(target)).map_or(pos, |a| pos + a.shift(now));
                                // (And whether its muzzle leapt over the tick: posed without taking
                                // it where it landed.)
                                let mut out = Vec::new();
                                scene.posed(&sim, id, alpha, &mut out, false, false);
                                let leapt = out.get(piece).is_some_and(|m| m.w_axis.truncate().distance(muzzle) > 0.01);
                                Some((start, leapt))
                            })
                            .collect();
                        // ...against the muzzles as the frame draws them.
                        let drawn = scene.instances(&sim, alpha, &|_| false, &|_| true, bounds, 0.0);
                        let key = DrawInstance::unit_key(id.slot, id.generation);
                        let Some(me) = drawn.iter().find(|d| d.key == key) else { continue };
                        for (&(piece, pos, ..), start) in fired.iter().zip(&starts) {
                            let muzzle = me.pieces[piece].w_axis.truncate();
                            let Some((start, leapt)) = *start else { panic!("{name} {way:?}: its muzzle not posed at tick {tick}") };
                            row.count += 1;
                            row.before = row.before.max(pos.distance(muzzle));
                            if leapt {
                                row.leapt += 1;
                                continue;
                            }
                            let off = start.distance(muzzle);
                            if off > row.now {
                                row.now = off;
                                row.worst = format!("tick {tick}, alpha {alpha}, piece {}: set off at {start}, its muzzle drawn at {muzzle}", t.model.pieces[piece].name);
                            }
                        }
                    }
                    if std::env::var_os("TA_TRACE").is_some() {
                        for e in &events {
                            if let SimEvent::WeaponFired { unit, weapon, piece, .. } = e && *unit == id {
                                println!("{name} {way:?} {tick}: fired weapon {} from piece {piece:?}", sim.weapon_types.get(*weapon).name);
                            }
                        }
                    }
                    if std::env::var_os("TA_TRACE").is_some() && let Some(u) = sim.unit(id) {
                        let mut out = Vec::new();
                        let root = scene.posed(&sim, id, 1.0, &mut out, true, false);
                        println!("{name} {way:?} {tick}: pos {:?} heading {} roll {} speed {} landed {} orders {} drawn left-up {:?}", u.pos.to_f32(), u.heading, u.roll, u.speed.to_f32(), u.landed, u.orders.len(), root.map(|r| r.x_axis.y));
                    }
                    // (How an aircraft banks, as drawn and in the simulation: its left side up, or down.)
                    if t.locomotion == Locomotion::Air && let Some(u) = sim.unit(id) {
                        let mut out = Vec::new();
                        if let Some(root) = scene.posed(&sim, id, 1.0, &mut out, true, false) {
                            let (drawn, simulated) = (root.x_axis.y, u.roll as f32 * ANGLE_TO_RAD);
                            let much = 1f32.to_radians();
                            if drawn.abs() > much.sin() && simulated.abs() > much {
                                if (drawn > 0.0) == (simulated > 0.0) { row.bank_same += 1 } else { row.bank_opposite += 1 }
                            }
                        }
                    }
                    if row.count >= 80 && way != Way::Turning {
                        break;
                    }
                }
                table.push((name.clone(), way, row));
            }
        }
        println!("{:<10} {:<9} {:>5} {:>10} {:>9} {:>6} {:>14}", "unit", "way", "shots", "before px", "now px", "leapt", "bank same/opp");
        for (name, way, s) in &table {
            println!("{name:<10} {:<9} {:>5} {:>10.1} {:>9.2} {:>6} {:>14}", format!("{way:?}"), s.count, s.before, s.now, s.leapt, format!("{}/{}", s.bank_same, s.bank_opposite));
        }
        let shot: usize = table.iter().map(|(.., s)| s.count).sum();
        assert!(shot > 0, "no shots fired");
        for (name, way, s) in &table {
            assert!(s.now <= 4.0, "{name} {way:?}: a shot set off {:.1} px from its muzzle as drawn ({})", s.now, s.worst);
        }
    }

    /// Every aircraft of TA's, sent back the way it came, banks as it comes about so that it shows from
    /// above: 20 degrees or more at its steepest, into the turn, and level again once on its way.
    /// Skipped without a TA install (`--nocapture` for the table).
    #[test]
    fn aircraft_bank_as_they_turn_around() {
        use std::sync::Arc;
        use ta_sim::{Command, Fx, FxVec3, Order};
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let module: Option<ta_vfs::mods::ModInfo> = None;
        let vfs = ta_vfs::mods::mount(Some(&install.root), None, &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone()).vfs;
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
        let (w, h) = (256usize, 512usize);
        let map = ta_formats::tnt::TntMap { width: w as u32, height: h as u32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; w * h], features: vec![ta_formats::tnt::FEATURE_NONE; w * h], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut flown = 0;
        for t in types.types.iter().filter(|t| t.locomotion == Locomotion::Air) {
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 7);
            let id = sim.spawn_airborne(t.id, 0, FxVec3::from_ints(2000, 60, 4000), 0, None).unwrap();
            let order = |z: i64| [Command::Order { player: 0, units: vec![id], order: Order::Move(FxVec3::from_ints(2000, 60, z)), queue: false }];
            let mut scene = Scene::default();
            sim.step(&order(7000));
            scene.after_tick(&sim);
            let back = order(400);
            // (The way round it turns, and how far it leans that way: its left side down turning left.)
            let (mut steepest, mut wrong, mut last, mut turning) = (0f32, 0f32, 0f32, true);
            for tick in 0..460 {
                let before = sim.unit(id).unwrap().heading;
                sim.step(if tick == 60 { &back } else { &[] });
                scene.after_tick(&sim);
                let turned = wrap((sim.unit(id).unwrap().heading - before) as f32 * ANGLE_TO_RAD);
                last = scene.visual(id).unwrap().motion.roll.x.to_degrees();
                if tick > 90 && turned != 0.0 {
                    let lean = -last * turned.signum();
                    (steepest, wrong) = (steepest.max(lean), wrong.min(lean));
                }
                turning = turned != 0.0;
            }
            println!("{:<9} {:?}: {steepest:.0} degrees, {last:.1} after", t.name, Body::of(t));
            assert!((20.0..=45.0).contains(&steepest), "{} banks {steepest} degrees", t.name);
            assert!(wrong > -8.0, "{} leans {wrong} degrees out of its turn", t.name);
            assert!(turning || last.abs() < 3.0, "{} flies on banked at {last} degrees", t.name);
            flown += 1;
        }
        assert!(flown >= 20, "TA's aircraft: {flown}");
    }

    /// A unit's lights shine while it works (`Sim::working`): switched off or out of energy they
    /// go out over a third of a second, come on again as gently, and after a load or a seek
    /// stand as they are at once.
    #[test]
    fn a_units_lights_follow_its_work() {
        use ta_render::model::FLAG_LIGHTS_OUT_SHIFT;
        use ta_sim::{Command, Fx, FxVec3};
        let data = std::sync::Arc::new(data_of(&[(
            "units/maker.fbi",
            "[UNITINFO]{UnitName=MAKER;MaxDamage=1000;BuildTime=100;FootprintX=2;FootprintZ=2;EnergyUse=60;MakesMetal=1;OnOffable=1;ActivateWhenBuilt=1;}",
        )]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = sim.types.id("MAKER").unwrap();
        let id = sim.spawn_unit(kind, 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(11));
        let step = |scene: &mut Scene, sim: &mut Sim, commands: &[Command]| {
            sim.step(commands);
            scene.after_tick(sim);
        };
        let out = |scene: &mut Scene, sim: &Sim| {
            let drawn = scene.instances(sim, 1.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0);
            (drawn[0].flags >> FLAG_LIGHTS_OUT_SHIFT, drawn[0].playing)
        };
        step(&mut scene, &mut sim, &[]);
        assert_eq!(out(&mut scene, &sim), (0, 0), "a maker at work shines; nothing of one without a script plays");
        assert_eq!(scene.lights_on(id, 1.0), 1.0);
        // Switched off: out over a third of a second.
        step(&mut scene, &mut sim, &[Command::SetActive { player: 0, units: vec![id], on: false }]);
        let fading = out(&mut scene, &sim).0;
        assert!(fading > 0 && fading < 255, "its lights go out gently: {fading}");
        for _ in 0..LIGHTS_TICKS as usize {
            step(&mut scene, &mut sim, &[]);
        }
        assert_eq!(out(&mut scene, &sim).0, 255, "switched off, dark");
        assert_eq!(scene.lights_on(id, 1.0), 0.0);
        // Switched on with no energy to run it on: still dark.
        sim.players[0].economy.energy = Fx::ZERO;
        step(&mut scene, &mut sim, &[Command::SetActive { player: 0, units: vec![id], on: true }]);
        for _ in 0..LIGHTS_TICKS as usize {
            sim.players[0].economy.energy = Fx::ZERO;
            step(&mut scene, &mut sim, &[]);
        }
        assert!(sim.unit(id).unwrap().activated);
        assert_eq!(out(&mut scene, &sim).0, 255, "on but unpowered, dark");
        // Powered again: on over a third of a second.
        sim.players[0].economy.energy = Fx::from_int(1000);
        for _ in 0..LIGHTS_TICKS as usize + 1 {
            step(&mut scene, &mut sim, &[]);
        }
        assert_eq!(out(&mut scene, &sim).0, 0, "powered, it shines again");
        // A seek (the same tick followed twice) shows it as it is at once.
        step(&mut scene, &mut sim, &[Command::SetActive { player: 0, units: vec![id], on: false }]);
        assert!(out(&mut scene, &sim).0 < 255);
        scene.after_tick(&sim);
        assert_eq!(out(&mut scene, &sim).0, 255, "after a seek, its lights stand as they are");
    }

    /// The scene hands the renderer the pieces whose animated textures play, as the unit's
    /// script has them: an Arm metal maker's glowing sphere while it is on, and not while off.
    #[test]
    fn a_metal_makers_glow_plays_only_while_it_is_on() {
        use ta_sim::{Command, Fx, FxVec3};
        let Some(install) = ta_vfs::install::discover(None).ok() else { eprintln!("TA install not found; skipping"); return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
        let cells = 64 * 64;
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![ta_formats::tnt::FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(10000), energy: Fx::from_int(10000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = sim.types.id("ARMMAKR").unwrap();
        let sphere = sim.types.get(kind).model.pieces.iter().position(|p| p.name.eq_ignore_ascii_case("sphere")).unwrap();
        let id = sim.spawn_unit(kind, 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(11));
        let playing = |sim: &mut Sim, scene: &mut Scene, on: Option<bool>| {
            let commands: Vec<Command> = on.map(|on| Command::SetActive { player: 0, units: vec![id], on }).into_iter().collect();
            sim.step(&commands);
            for _ in 0..90 {
                sim.step(&[]);
            }
            scene.after_tick(sim);
            let drawn = scene.instances(sim, 1.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(1024.0)), 0.0);
            ta_render::model::piece_plays(drawn[0].playing, sphere as u32)
        };
        assert!(playing(&mut sim, &mut scene, None), "its glow plays while it works");
        assert!(!playing(&mut sim, &mut scene, Some(false)), "and holds while it is switched off");
        assert!(playing(&mut sim, &mut scene, Some(true)), "and plays again when it is on");
    }

    /// A building of our own with clips for its work (`scene/work.rs`), played as the game has it:
    /// its pump going up and down while it works, slowing to a stop and holding there as it is
    /// switched off; its upgrade posed by how far the upgrade in place has come, the pump faded
    /// out meanwhile; the next building standing as its model rests. The simulation's own pieces
    /// stay where its script has them.
    #[test]
    fn a_buildings_clips_play_as_it_works_and_upgrades() {
        use ta_formats::anims::{ACTIVE, Anims, Clip, Key, UPGRADE};
        use ta_formats::model3do::{Model3do, Piece, Primitive};
        use ta_sim::{Command, Fx, FxVec3, Order};
        let piece = |name: &str, parent: Option<usize>, children: Vec<usize>| Piece {
            name: name.into(),
            parent,
            offset: [0; 3],
            vertices: vec![[0, 0, 0], [65536, 0, 0], [0, 65536, 0]],
            primitives: vec![Primitive { color_index: 0, indices: vec![0, 1, 2], texture: None }],
            selection_primitive: None,
            children,
        };
        let model = Model3do { pieces: vec![piece("base", None, vec![1]), piece("pump", Some(0), vec![])] }.to_bytes();
        let data = std::sync::Arc::new(data_of(&[
            ("units/pump.fbi", "[UNITINFO]{UnitName=PUMP;Objectname=pump;MaxDamage=1000;BuildTime=100;FootprintX=2;FootprintZ=2;OnOffable=1;ActivateWhenBuilt=1;WorkerTime=60;UpgradesTo=PUMP2;}"),
            ("units/pump2.fbi", "[UNITINFO]{UnitName=PUMP2;Objectname=pump;MaxDamage=1000;BuildTime=600;FootprintX=2;FootprintZ=2;}"),
        ]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|p| (p == "objects3d/pump.3do").then(|| model.clone())));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(10000), energy: Fx::from_int(10000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let (kind, next) = (sim.types.id("PUMP").unwrap(), sim.types.id("PUMP2").unwrap());
        let id = sim.spawn_unit(kind, 0, FxVec3::from_ints(200, 10, 200), 0, true).unwrap();
        // Its clips: the pump up 4 px and back over a second; turned a quarter about x as it upgrades.
        let up = |y: i32, x: i32| Key { moved: [0, y * 65536, 0], turned: [x, 0, 0] };
        let active = Clip { name: ACTIVE.into(), seconds: 1.0, pieces: vec![1], times: vec![0.0, 0.5], keys: vec![up(0, 0), up(4, 0)] };
        let upgrade = Clip { name: UPGRADE.into(), seconds: 2.0, pieces: vec![1], times: vec![0.0, 2.0], keys: vec![up(0, 0), up(0, 16384)] };
        let mut scene = Scene::default();
        scene.models.insert(kind, Some(1));
        scene.models.insert(next, Some(2));
        scene.work.insert(kind, std::sync::Arc::new(work::Clips::of(&Anims { clips: vec![active, upgrade] }).unwrap()));
        // (The pump as drawn: how high, and how far it is turned up.)
        let pump = |scene: &mut Scene, sim: &Sim| -> (f32, f32) {
            let drawn = scene.instances(sim, 0.0, &|_| false, &|_| true, (Vec2::ZERO, Vec2::splat(512.0)), 0.0);
            let m = drawn[0].pieces[1];
            (m.w_axis.y - drawn[0].pieces[0].w_axis.y, m.y_axis.z.atan2(m.y_axis.y))
        };
        let run = |sim: &mut Sim, scene: &mut Scene, commands: Vec<Command>, ticks: usize| -> Vec<(f32, f32)> {
            let mut seen = Vec::new();
            sim.step(&commands);
            for _ in 0..ticks {
                sim.step(&[]);
                scene.after_tick(sim);
                seen.push(pump(scene, sim));
            }
            seen
        };
        let working = run(&mut sim, &mut scene, Vec::new(), 45);
        let highs: Vec<f32> = working.iter().map(|s| s.0).collect();
        assert!(highs.iter().copied().fold(0.0, f32::max) > 3.5 && highs.iter().copied().fold(9.0, f32::min) < 0.5, "it pumps: {highs:?}");
        let off = run(&mut sim, &mut scene, vec![Command::SetActive { player: 0, units: vec![id], on: false }], 45);
        let held = off[44].0;
        assert!(off[30..].iter().all(|s| s.0 == held), "slowed to a stop and held: {off:?}");
        assert!(sim.unit(id).unwrap().piece_anim(sim.unit_type(sim.unit(id).unwrap()), 1).0 == [0; 3], "the simulation's pump never moved");
        // Upgrading (it works on: back on first, then upgraded), posed by the share done.
        run(&mut sim, &mut scene, vec![Command::SetActive { player: 0, units: vec![id], on: true }], 30);
        let upgrading = run(&mut sim, &mut scene, vec![Command::Order { player: 0, units: vec![id], order: Order::Upgrade(next), queue: false }], 150);
        let share = sim.self_work_progress(sim.unit(id).unwrap()).map(|(_, d)| d.to_f32()).unwrap();
        assert!(share > 0.3 && share < 1.0, "{share}");
        let (high, turned) = upgrading[149];
        assert!(high.abs() < 0.01, "the pump faded out: {high}");
        assert!((turned - share * std::f32::consts::FRAC_PI_2).abs() < 0.05, "turned up by the share done: {turned} at {share}");
        // Done: the next building, at rest.
        let mut done = None;
        for _ in 0..600 {
            sim.step(&[]);
            scene.after_tick(&sim);
            if let Some(u) = sim.units().find(|u| u.type_id == next) {
                done = Some(u.id);
                break;
            }
        }
        assert!(done.is_some(), "upgraded");
        assert_eq!(pump(&mut scene, &sim), (0.0, 0.0), "the next one stands as its model rests");
    }
}
