//! Weapons, projectiles, damage and death.
//!
//! Aiming follows TA: the engine computes a heading/pitch to the target relative to the unit
//! and starts the script's `AimPrimary/Secondary/Tertiary` thread (`AimWeapon1` to `AimWeapon8`
//! in a mod's scripts, for up to eight weapons: [`ta_data::unit::WEAPON_FUNCTIONS`]); when that
//! thread returns non-zero the weapon is aimed. Firing asks `QueryPrimary` for the muzzle piece,
//! starts `FirePrimary` (its recoil, its flash) and launches a projectile from where the muzzle
//! piece is once that has run as far as its first wait (tried on a copy of the script).

use ta_data::RenderType;
use ta_data::unit::{MAX_WEAPONS, WeaponFunction};

use crate::cob::{TICKS_PER_SECOND, ThreadTag};
use crate::defs::{Locomotion, PieceShell, Trajectory, UnitTypes, WALLS_MOVE, WeaponType};
use crate::events::SimEvent;
use crate::fixed::{Fx, FxVec3, atan2, cos, heading_of, heading_vector, rotate_x, rotate_y, rotate_z, sin, wrap_angle};
use crate::host::script_angle;
use crate::sim::{Feature, Sim};
use crate::unit::{AltFire, CHARGE_TICKS, CONTACT_TICKS, COOLDOWN_TICKS, DirectInput, Order, Quarry, Sighting, Target, Unit, UnitId, piece_world_position, piece_world_turn, player_bit};
use crate::world::{CELL, Occupant, World};

mod projectiles;
mod stun;
mod takeover;
pub(crate) use takeover::Hit;

#[cfg(test)]
mod launch_tests;

#[cfg(test)]
mod targeting_tests;

#[cfg(test)]
mod walls_tests;

#[cfg(test)]
mod water_tests;

/// The name a unit's script gives the function `f` of its weapon in `slot` (TA's `AimPrimary`,
/// or Spring's `AimWeapon1`: [`crate::defs::Callins::weapon_functions`]).
fn weapon_function(t: &crate::defs::UnitType, f: WeaponFunction, slot: usize) -> &'static str {
    t.callins.weapon_functions[slot][f as usize]
}

/// Whether a bearing (`heading`, relative to the unit's) lies within `tolerance`. TA's stock
/// torpedoes and depth charges say 32767 for "all round": that is its widest half-turn, including
/// a target dead astern (which wraps to ±32768).
fn within_tolerance(heading: i32, tolerance: i32) -> bool {
    tolerance >= 32767 || heading.abs() <= tolerance
}

/// How near the heading of its unit, of type `t`, the target of weapon `w` must lie for it to fire
/// (angle units, either side): the `Tolerance` of a weapon fixed to its unit (`turret=0`). None for
/// one whose unit need not face its target: on a turret, a bomb, a missile launched upright (not an
/// aircraft's, which fly at their targets), and a homing shot where the unit's file says which way
/// its shots leave (`[LAUNCHDIRECTIONS]`: Supreme Commander's ships send their torpedoes out of
/// tubes that point to the side, and each turns to its target by itself).
fn bearing_within(t: &crate::defs::UnitType, w: &WeaponType) -> Option<i32> {
    let turns_itself = t.locomotion != Locomotion::Air && (w.vlaunch || w.trajectory == Trajectory::Guided && !t.launch_directions.is_empty());
    if w.def.turret || w.trajectory == Trajectory::Dropped || turns_itself {
        return None;
    }
    Some(if w.tolerance > 0 { w.tolerance } else { FIXED_TOLERANCE })
}

/// How far (angle units) the target of weapon `w` may come off the way its script last aimed it and
/// that aim's yes still hold: the weapon's `Tolerance`, [`AIM_HOLD`] at the least. A missile launched
/// upright leaves the same way wherever its target is.
fn aim_holds(w: &WeaponType) -> i32 {
    if w.vlaunch { i32::MAX } else { w.tolerance.max(AIM_HOLD) }
}

/// How far apart the planes of a group sent at one target come in on it, across their front
/// (see `Sim::air_attack_pass`).
pub(crate) const FAN_SPACING: Fx = Fx::from_int(48);
/// Ticks between target searches for an idle weapon.
const RETARGET_TICKS: u64 = 8;
/// Ticks before a driven unit's weapon is loaded that its aim is left to itself (`Sim::direct_weapons`).
const AIM_AHEAD: u32 = 5;
/// How far past its bombs' lead (where they must be let go to land on a target: 460 to 565 px for
/// TA's bombers) a bomber on patrol or attack-move looks for targets its side sees (px): far enough
/// to line up on one ahead, near its way.
const BOMBER_LOOKOUT_PAST_LEAD: i64 = 160;
/// In how many places an aircraft looks for a target it has lost (`Sim::look_further`).
const AIR_LOOKS: u8 = 3;
/// How long automatic targeting passes over a target the ground hides (ticks).
const BLOCKED_TICKS: u64 = 60;
/// Ticks a look for friends in the way of a shot at a target holds for.
const FRIEND_CHECK_TICKS: u64 = 6;
/// How far from the line of a shot a friend's centre is looked for (px; the widest hit
/// spheres): the cells within it of the line are searched.
const FRIEND_PAD: i64 = 48;
/// A shell higher than this over the ground passes over every unit.
const FRIEND_TOP: i64 = 120;
/// Blasts at least this wide (px) mustn't come down within half their width of a friend.
const FRIEND_BLAST: i64 = 48;
/// How near its unit's heading (angle units, about 16°) a fixed gun's target must lie where its file
/// gives no `Tolerance` (TA's own all do), as in the Spring engine.
const FIXED_TOLERANCE: i32 = 3000;
/// The least an aim's yes holds for (angle units, 5°): asked again as its target moves, a gun goes on
/// firing while the next answer is on its way, but not at a target that has left its barrel behind.
const AIM_HOLD: i32 = 910;
/// How far (angle units, about a third of a degree) the target must have moved from the last aim to
/// be aimed at again.
const REAIM_DRIFT: i32 = 64;
/// An aim the script answered "no" (a Commander building) is asked again this often.
const RETRY_TICKS: u64 = 6;
/// An aim unanswered this long is given up on and asked for again.
const AIM_PATIENCE: u64 = 90;
/// A turret whose unit turns to fire (`Sim::face_to_fire`) and has carried it this far (about
/// 5.6°) off the way it last aimed aims afresh before it fires again.
const TURN_DRIFT: i32 = 1024;
const GRID_CELL: i64 = 128;

/// Most missiles a silo holds.
pub const MAX_STOCKPILE: u32 = 10;

copied_in_place! {
/// A projectile in flight.
#[derive(Debug)]
pub struct Projectile {
    pub id: u32,
    pub weapon: usize,
    pub owner: UnitId,
    pub owner_player: u8,
    pub pos: FxVec3,
    pub prev_pos: FxVec3,
    pub vel: FxVec3,
    pub target: Option<Target>,
    pub target_pos: FxVec3,
    pub age: u32,
    pub ttl: u32,
    /// Units already damaged by a pass-through weapon.
    pub hits: Vec<UnitId>,
    pub dead: bool,
    /// Sent out along a way its unit names for its muzzle (`[LAUNCHDIRECTIONS]`): a vertical
    /// launch climbs on along that way, gathering speed along it whichever way it points, where
    /// one without climbs straight up (or straight down, launched at a negative speed).
    pub own_way: bool,
    /// What it was fired from inside of, if anything ([`crate::spires::Spires::around`]): that lets it out.
    pub within: Option<u32>,
    /// Fired by hand, its unit driven from the first-person view: it meets whatever is in its way,
    /// its own side's units and buildings as an enemy's.
    pub by_hand: bool,
}
}

copied_in_place! {
/// Uniform grid of unit slots for proximity queries, rebuilt every tick.
#[derive(Default)]
pub struct UnitGrid {
    width: i32,
    height: i32,
    cells: Vec<Vec<u32>>,
    /// Per cell, those of its units that are buildings whose models reach farther than any unit's
    /// sphere (`UnitTypes::collision_reach`), and how far the widest of them does (zero: none stands).
    wide: Vec<Vec<u32>>,
    widest: Fx,
    /// Per cell, a [`player_bit`] for each player with a unit in it: target searches skip
    /// crowds with no enemy in them without looking at every unit.
    owners: Vec<u64>,
    /// Each unit slot's cell at the rebuild (`u32::MAX`: none), so that a unit changing sides
    /// in the tick is marked in its cell's owners at once (see [`UnitGrid::note_owner`]).
    slot_cells: Vec<u32>,
}
}

impl UnitGrid {
    pub fn new(world: &World) -> UnitGrid {
        let width = (world.width as i64 * CELL / GRID_CELL + 1) as i32;
        let height = (world.height as i64 * CELL / GRID_CELL + 1) as i32;
        UnitGrid { width, height, cells: vec![Vec::new(); (width * height) as usize], wide: vec![Vec::new(); (width * height) as usize], widest: Fx::ZERO, owners: vec![0; (width * height) as usize], slot_cells: Vec::new() }
    }

    fn cell_of(&self, p: FxVec3) -> (i32, i32) {
        (((p.x.to_int() / GRID_CELL) as i32).clamp(0, self.width - 1), ((p.z.to_int() / GRID_CELL) as i32).clamp(0, self.height - 1))
    }

    pub fn rebuild<'a>(&mut self, units: impl Iterator<Item = &'a Unit>, types: &UnitTypes) {
        for c in &mut self.cells {
            c.clear();
        }
        if !self.widest.is_zero() {
            self.wide.iter_mut().for_each(Vec::clear);
            self.widest = Fx::ZERO;
        }
        self.owners.clear();
        self.owners.resize(self.cells.len(), 0);
        self.slot_cells.fill(u32::MAX);
        for u in units {
            if u.dead {
                continue;
            }
            let (x, z) = self.cell_of(u.pos);
            let i = (z * self.width + x) as usize;
            self.cells[i].push(u.id.slot);
            let reach = types.get(u.type_id).walls_reach();
            if reach > types.collision_reach {
                self.wide[i].push(u.id.slot);
                self.widest = self.widest.max(reach);
            }
            self.owners[i] |= player_bit(u.owner);
            let slot = u.id.slot as usize;
            if self.slot_cells.len() <= slot {
                self.slot_cells.resize(slot + 1, u32::MAX);
            }
            self.slot_cells[slot] = i as u32;
        }
    }

    /// The unit in `slot` changed sides in the tick, to `owner`: its cell holds one of theirs.
    pub fn note_owner(&mut self, slot: u32, owner: u8) {
        if let Some(&cell) = self.slot_cells.get(slot as usize) && cell != u32::MAX {
            self.owners[cell as usize] |= player_bit(owner);
        }
    }

    /// Whether any unit of the `players` mask ([`player_bit`]s) is in the cells
    /// [`UnitGrid::query`] would look at.
    pub fn any_of(&self, p: FxVec3, r: Fx, players: u64) -> bool {
        let (x0, z0) = self.cell_of(p - FxVec3::new(r, Fx::ZERO, r));
        let (x1, z1) = self.cell_of(p + FxVec3::new(r, Fx::ZERO, r));
        (z0..=z1).any(|z| (x0..=x1).any(|x| self.owners.get((z * self.width + x) as usize).is_some_and(|&o| o & players != 0)))
    }

    /// The cells overlapping the square of half-size `r` around `p` (indices, added to `out`).
    fn cells_near(&self, p: FxVec3, r: Fx, out: &mut Vec<usize>) {
        let (x0, z0) = self.cell_of(p - FxVec3::new(r, Fx::ZERO, r));
        let (x1, z1) = self.cell_of(p + FxVec3::new(r, Fx::ZERO, r));
        for z in z0..=z1 {
            for x in x0..=x1 {
                out.push((z * self.width + x) as usize);
            }
        }
    }

    /// [`UnitGrid::query`] in the cells holding a unit of the `players` mask alone (a target
    /// search passes over a crowd of friends without looking at each).
    pub fn query_owned(&self, p: FxVec3, r: Fx, players: u64, out: &mut Vec<u32>) {
        out.clear();
        let (x0, z0) = self.cell_of(p - FxVec3::new(r, Fx::ZERO, r));
        let (x1, z1) = self.cell_of(p + FxVec3::new(r, Fx::ZERO, r));
        for z in z0..=z1 {
            for x in x0..=x1 {
                let i = (z * self.width + x) as usize;
                if self.owners[i] & players != 0 {
                    out.extend_from_slice(&self.cells[i]);
                }
            }
        }
    }

    /// The slots of the units a shot may meet within `r` of `p`: those [`UnitGrid::query`] finds as
    /// far out as any unit's collision sphere reaches, and past them the buildings whose models
    /// reach farther. (Looking as far for every unit, each shot was tried against three times as
    /// many.)
    pub fn query_hits(&self, p: FxVec3, r: Fx, types: &UnitTypes, out: &mut Vec<u32>) {
        let near = r + types.collision_reach;
        self.query(p, near, out);
        if self.widest.is_zero() {
            return;
        }
        let square = |r: Fx| (self.cell_of(p - FxVec3::new(r, Fx::ZERO, r)), self.cell_of(p + FxVec3::new(r, Fx::ZERO, r)));
        let ((x0, z0), (x1, z1)) = square(near);
        let ((far_x0, far_z0), (far_x1, far_z1)) = square(r + self.widest);
        for z in far_z0..=far_z1 {
            for x in far_x0..=far_x1 {
                if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
                    out.extend_from_slice(&self.wide[(z * self.width + x) as usize]);
                }
            }
        }
    }

    /// Unit slots in cells overlapping the square of half-size `r` around `p`.
    pub fn query(&self, p: FxVec3, r: Fx, out: &mut Vec<u32>) {
        out.clear();
        let (x0, z0) = self.cell_of(p - FxVec3::new(r, Fx::ZERO, r));
        let (x1, z1) = self.cell_of(p + FxVec3::new(r, Fx::ZERO, r));
        for z in z0..=z1 {
            for x in x0..=x1 {
                out.extend_from_slice(&self.cells[(z * self.width + x) as usize]);
            }
        }
    }
}

/// A point on a driven unit's sight's line: over `unit`, as high as its player's eye passes it
/// (`DirectInput::eye`), or, not told, its gun's at `from`.
fn eye_line(unit: &Unit, input: &DirectInput, from: FxVec3) -> FxVec3 {
    input.eye.map_or(from, |eye| unit.pos + FxVec3::new(Fx::ZERO, Fx::from_ratio(i64::from(eye), i64::from(DirectInput::EYE)), Fx::ZERO))
}

/// Collision sphere of a unit: centre and radius.
pub(crate) fn hit_sphere(u: &Unit, sim: &Sim) -> (FxVec3, Fx) {
    let t = sim.types.get(u.type_id);
    let h = t.model.height.max(Fx::from_int(8));
    let r = t.collision_radius();
    // A surface hull intersects the water. Tall masts must not lift its entire
    // collision sphere above torpedo depth.
    let y = if t.locomotion == Locomotion::Naval && t.waterline.is_zero() { (h / 2).min(r / 2) } else { h / 2 };
    let center = u.model_pos(t) + FxVec3::new(Fx::ZERO, y, Fx::ZERO);
    (center, r)
}

/// What a shot of `w` meets of a unit: its collision sphere, but for a unit partly in the water
/// (in it, [`Sim::in_water`], not wholly under it) the part of it the shot can reach, by where it
/// meets the water: a torpedo, which runs under the surface, its sphere with the middle no
/// higher than the surface, and a weapon that stays over the water no lower. A ship's hull, a
/// floating tower, what wades or stands on the sea bed is hit there, within its radius of its
/// middle, from under the water and from over it. (A tall floating tower's sphere stood over the
/// water, out of the way of the torpedoes run under it: TA's submarines fired at the floating
/// missile towers, the Defender - NS and the Stinger, for ever without a hit; an amphibious
/// K-bot's middle was under the water, and a boat's laser went off on the water in front of it.)
fn reach_sphere(u: &Unit, w: &WeaponType, sim: &Sim) -> (FxVec3, Fx) {
    let (mut centre, radius) = hit_sphere(u, sim);
    let sea = sim.world.sea_level;
    // (Asked of every unit near every shot: whether it is in the water only where its middle is
    // on the other side of the surface from the shot.)
    let across = if w.torpedo { centre.y > sea } else { !w.water && centre.y < sea };
    if across && sim.in_water(u) {
        centre.y = sea;
    }
    (centre, radius)
}

/// Closest distance between segment a→b and point c.
fn segment_distance(a: FxVec3, b: FxVec3, c: FxVec3) -> Fx {
    let d = b - a;
    let len2 = d.dot(d);
    let t = if len2 <= Fx::ZERO { Fx::ZERO } else { ((c - a).dot(d) / len2).clamp(Fx::ZERO, Fx::ONE) };
    (a + d.scale(t)).distance(c)
}

/// Whether a shot's flight `a`..`b` passes `c` by more than `r` to one side of it, as it does nearly
/// all it comes near: told without a division or a root. (By a pixel more than `r`, so that the
/// rounding of the exact tests that follow never disagrees.)
fn passes_by(a: FxVec3, b: FxVec3, c: FxVec3, r: Fx) -> bool {
    let r = r + Fx::ONE;
    a.x.max(b.x) + r < c.x || a.x.min(b.x) - r > c.x || a.z.max(b.z) + r < c.z || a.z.min(b.z) - r > c.z
}

/// How far along the segment `a`..`b` (0 to 1) it first comes within `r` of `c`: 0 if it starts
/// within, None if it never does.
pub(crate) fn segment_entry(a: FxVec3, b: FxVec3, c: FxVec3, r: Fx) -> Option<Fx> {
    if a.distance(c) <= r {
        return Some(Fx::ZERO);
    }
    let d = b - a;
    let len2 = d.dot(d);
    if len2 <= Fx::ZERO {
        return None;
    }
    // The line's closest approach, then back along it to where it crosses the sphere.
    let t = (c - a).dot(d) / len2;
    let off = (a + d.scale(t)).distance(c);
    if off > r {
        return None;
    }
    let entry = t - (r * r - off * off).sqrt() / len2.sqrt();
    (Fx::ZERO..=Fx::ONE).contains(&entry).then_some(entry)
}

/// Whether the segment `a`..`b` comes into the box between the corners `low` and `high`.
fn meets_box(a: FxVec3, b: FxVec3, low: FxVec3, high: FxVec3) -> bool {
    // (A hair wider: a flat piece's box has no depth of its own.)
    let hair = Fx::from_ratio(1, 16);
    let sides = [(a.x, b.x, low.x - hair, high.x + hair), (a.y, b.y, low.y - hair, high.y + hair), (a.z, b.z, low.z - hair, high.z + hair)];
    // (Nearly all pass by it altogether, told without a division.)
    if sides.iter().any(|&(a, b, low, high)| a.max(b) < low || a.min(b) > high) {
        return false;
    }
    let (mut enter, mut leave) = (Fx::ZERO, Fx::ONE);
    for (a, b, low, high) in sides {
        if a.min(b) < low || a.max(b) > high {
            let (s, t) = ((low - a) / (b - a), (high - a) / (b - a));
            (enter, leave) = (enter.max(s.min(t)), leave.min(s.max(t)));
        }
    }
    enter <= leave
}

/// How far along the segment `a`..`b` (0 to 1) it first meets a face of `shell`, both seen from its
/// piece.
fn shell_entry(a: FxVec3, b: FxVec3, shell: &PieceShell) -> Option<Fx> {
    let (mut first, mut i) = (None, 0);
    while let Some(held) = shell.boxes.get(i) {
        if meets_box(a, b, held.low, held.high) {
            first = shell.faces[held.faces.clone()].iter().filter_map(|f| face_entry(a, b, f)).chain(first).min();
            i += 1;
        } else {
            i = held.next;
        }
    }
    first
}

/// How far along the segment `a`..`b` (0 to 1) it meets the triangle `face`, from either side.
/// (In whole numbers throughout: exact, and the same on every machine.)
fn face_entry(a: FxVec3, b: FxVec3, face: &[FxVec3; 3]) -> Option<Fx> {
    let raw = |v: FxVec3| [v.x.0 as i128, v.y.0 as i128, v.z.0 as i128];
    let cross = |p: [i128; 3], q: [i128; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let dot = |p: [i128; 3], q: [i128; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (way, e1, e2, from) = (raw(b - a), raw(face[1] - face[0]), raw(face[2] - face[0]), raw(a - face[0]));
    let h = cross(way, e2);
    let det = dot(e1, h);
    if det == 0 {
        return None;
    }
    let (sign, det) = (det.signum(), det.abs());
    let u = dot(from, h) * sign;
    if u < 0 || u > det {
        return None;
    }
    let q = cross(from, e1);
    let v = dot(way, q) * sign;
    if v < 0 || u + v > det {
        return None;
    }
    let t = dot(e2, q) * sign;
    (0..=det).contains(&t).then(|| Fx((t * Fx::ONE.0 as i128 / det) as i64))
}

/// How far along the segment `a`..`b` (0 to 1) a shot first meets a building's model: the faces of
/// its pieces ([`crate::defs::PieceShell`]) as its script holds them, those it hides aside.
fn walls_entry(u: &Unit, sim: &Sim, a: FxVec3, b: FxVec3) -> Option<Fx> {
    let t = sim.types.get(u.type_id);
    let (at, reach) = (u.model_pos(t), t.model.bound + Fx::from_int(WALLS_MOVE));
    if t.locomotion != Locomotion::Static || t.model.shells.is_empty() || segment_distance(a, b, at) > reach {
        return None;
    }
    // (The segment seen from each piece in turn, its parent's first: `piece_world_position`, back.)
    let own = |v: FxVec3| rotate_z(rotate_x(rotate_y(v - at, u.heading.wrapping_neg()), u.pitch.wrapping_neg()), u.roll.wrapping_neg());
    let mut seen: Vec<(FxVec3, FxVec3)> = Vec::with_capacity(t.model.pieces.len());
    let mut shells = t.model.shells.iter().peekable();
    let mut first: Option<Fx> = None;
    for (i, piece) in t.model.pieces.iter().enumerate() {
        let (off, rot, visible) = u.piece_anim(t, i);
        let origin = piece.offset + FxVec3::new(Fx(-(off[0] as i64)), Fx(off[1] as i64), Fx(off[2] as i64));
        let turned = rot != [0; 3];
        let local = |v: FxVec3| if turned { rotate_z(rotate_x(rotate_y(v - origin, rot[1].wrapping_neg()), rot[0].wrapping_neg()), rot[2]) } else { v - origin };
        let (from, to) = piece.parent.and_then(|q| seen.get(q).copied()).unwrap_or_else(|| (own(a), own(b)));
        let (from, to) = (local(from), local(to));
        seen.push((from, to));
        if let Some(shell) = shells.next_if(|s| s.piece == i) && visible {
            first = shell_entry(from, to, shell).into_iter().chain(first).min();
        }
    }
    first
}

/// How far along its tick's flight (0 to 1) a shot of `p` meets an enemy's building `u`, whose
/// collision sphere for it is `centre` and `radius`: where it meets the model. One fired at the
/// building that misses the model goes off as it passes the middle, within the sphere and no higher
/// than the roof (over a low, wide building the sphere is mostly air), or as its flight ends in it:
/// guns aim at the middle, so a hollow building (an arch, a mast's lattice, a pop-up turret put
/// away) would never be hit, and the shells of guns that scatter them (TA's mobile artillery's)
/// would mostly fly past the slender towers they are for. (A model without faces: its sphere.)
pub(crate) fn building_entry(p: &Projectile, u: &Unit, sim: &Sim, centre: FxVec3, radius: Fx) -> Option<Fx> {
    let (a, b) = (p.prev_pos, p.pos);
    if sim.types.get(u.type_id).model.shells.is_empty() {
        return segment_entry(a, b, centre, radius);
    }
    walls_entry(u, sim, a, b).or_else(|| {
        if p.target != Some(Target::Unit(u.id)) {
            return None;
        }
        let way = b - a;
        let len2 = way.dot(way);
        let when = if len2 > Fx::ZERO { (centre - a).dot(way) / len2 } else { Fx::ZERO };
        if (Fx::ZERO..=Fx::ONE).contains(&when) {
            let nearest = a + way.scale(when);
            let t = sim.types.get(u.type_id);
            // (A mine lies flatter than its sphere takes it to be: `hit_sphere`.)
            let roof = u.model_pos(t).y + t.model.height.max(Fx::from_int(8));
            let within = if nearest.y <= roof { radius } else { radius / 2 };
            if nearest.distance(centre) <= within {
                return Some(when);
            }
        }
        (p.age >= p.ttl && b.distance(centre) <= radius).then_some(Fx::ONE)
    })
}

/// First contact with the terrain along a tick's flight. The terrain is linear inside
/// each triangle: test the crossings of its x/z cell edges and x-z diagonals, then solve
/// the first crossing of the ground between them. Endpoint tests alone miss narrow ridges.
fn ground_entry(world: &World, a: FxVec3, b: FxVec3) -> Option<Fx> {
    // Map heights are bytes; most high-flying shells and missiles need no terrain walk.
    if a.y.min(b.y) > Fx::from_int(u8::MAX as i64) {
        return None;
    }
    let mut above = a.y - world.height_at(a.x, a.z);
    if above <= Fx::ZERO {
        return Some(Fx::ZERO);
    }
    let delta = b - a;
    // Only the segment inside the map matters. This also bounds work for unusually fast
    // weapons: an off-map endpoint must not walk arbitrarily far past the terrain.
    let (width, height) = world.size_px();
    let mut end = Fx::ONE;
    for (start, finish, length) in [(a.x, b.x, width), (a.z, b.z, height)] {
        if finish < Fx::ZERO {
            end = end.min((Fx::ZERO - start) / (finish - start));
        } else if finish > length {
            end = end.min((length - start) / (finish - start));
        }
    }
    let end = end.clamp(Fx::ZERO, Fx::ONE);
    let step = Fx::from_int(CELL);
    // (Coordinate at the start, its change, next triangle edge.)
    let mut edges = [(a.x, delta.x), (a.z, delta.z), (a.x - a.z, delta.x - delta.z)].map(|(start, change)| {
        let cell = start.0.div_euclid(step.0);
        let edge = Fx::from_int((cell + i64::from(change > Fx::ZERO)) * CELL);
        (start, change, edge)
    });
    let crossing = |(start, change, edge): (Fx, Fx, Fx)| if change.is_zero() { Fx::MAX } else { (edge - start) / change };
    let mut before = Fx::ZERO;
    loop {
        let next = edges.iter().copied().map(crossing).min().unwrap_or(end).clamp(before, end);
        if next > before {
            let p = a + delta.scale(next);
            let clearance = p.y - world.height_at(p.x, p.z);
            if clearance <= Fx::ZERO {
                return Some(before + (next - before) * (above / (above - clearance)));
            }
            above = clearance;
            before = next;
        }
        if next == end {
            return None;
        }
        for edge in &mut edges {
            if crossing(*edge) <= next {
                edge.2 += if edge.1 > Fx::ZERO { step } else { -step };
            }
        }
    }
}

impl Sim {
    /// Landed aircraft are ground targets until they take off.
    pub(crate) fn airborne(&self, u: &Unit) -> bool {
        !u.landed && self.types.get(u.type_id).locomotion == Locomotion::Air
    }

    /// Surface guns cannot operate while their unit is fully submerged. Amphibious
    /// movement does not make a weapon capable of firing underwater. A weapon fired from the
    /// water alone (`firesfromland=0`: Supreme Commander's amphibious units' torpedoes) waits
    /// for its unit to be in it ([`Sim::in_water`]).
    pub(crate) fn weapon_can_fire_from(&self, u: &Unit, w: &WeaponType) -> bool {
        (w.def.fire_submersed || !self.submerged(u)) && (!w.def.water_launch_only || self.in_water(u))
    }

    /// A body actually in the water, including surface ships and wading units
    /// ([`Sim::in_water_at`]), not carried and not in flight.
    pub fn in_water(&self, u: &Unit) -> bool {
        !u.dead && u.carried_by.is_none() && !self.airborne(u) && self.in_water_at(u.type_id, u.pos)
    }

    /// Whether a unit of `type_id` standing at `pos` reaches into the water: its base (a ship's
    /// hull, a submarine, the foot of what floats, wades or stands on the sea bed) at or under the
    /// surface, over water. What torpedoes reach: they hit it where it meets the water
    /// (`reach_sphere`). Hovercraft riding on the water do too (their base at the surface).
    pub fn in_water_at(&self, type_id: usize, pos: FxVec3) -> bool {
        pos.y - self.types.get(type_id).waterline <= self.world.sea_level && self.world.depth_at(pos.x, pos.z) > Fx::ZERO
    }

    fn target_in_water(&self, target: Target) -> bool {
        match target {
            Target::Unit(id) => self.unit(id).is_some_and(|u| self.in_water(u)),
            Target::Ground(p) => p.y <= self.world.sea_level && self.world.depth_at(p.x, p.z) > Fx::ZERO,
            Target::Projectile(_) => false,
        }
    }

    /// Whether `w` reaches `target` where it is: what is wholly under the water only a weapon that
    /// goes under it (`waterweapon`: torpedoes, depth charges, [`Sim::submerged`]), and a torpedo
    /// only what reaches into the water ([`Sim::in_water`]). (Whether it hits that kind, in
    /// flight or on the ground, is [`Sim::can_engage`]'s.)
    pub(crate) fn reaches(&self, w: &WeaponType, target: &Unit) -> bool {
        !(!w.water && self.submerged(target) || w.torpedo && !self.in_water(target))
    }

    /// [`Sim::reaches`] for any target: a place, a torpedo only in the water.
    pub(crate) fn weapon_reaches(&self, w: &WeaponType, target: Target) -> bool {
        match target {
            Target::Unit(id) => self.unit(id).is_some_and(|tu| self.reaches(w, tu)),
            Target::Ground(_) | Target::Projectile(_) => !w.torpedo || self.target_in_water(target),
        }
    }

    /// Torpedoes intercept the wet part of a surface hull, not its deck in the air; a weapon that
    /// stays over the water aims at the part of a unit out of it, not at its middle under the
    /// surface, where the shot would go off on the water in front of it (`reach_sphere`), and at
    /// the surface over a place under it (aimed at the sea bed, its shot met the surface short of
    /// the mark, the farther the flatter it came in).
    fn weapon_target_point(&self, w: &WeaponType, target: Target) -> Option<FxVec3> {
        let mut p = self.target_point(target)?;
        if w.torpedo {
            if !self.target_in_water(target) { return None; }
            p.y = p.y.min(self.world.sea_level - Fx::from_int(2));
        } else if !w.water && p.y < self.world.sea_level + Fx::from_int(2) && matches!(target, Target::Unit(_)) && self.target_in_water(target) {
            p.y = self.world.sea_level + Fx::from_int(2);
        } else if !w.water && matches!(target, Target::Ground(_)) && self.target_in_water(target) {
            p.y = self.world.sea_level;
        }
        Some(p)
    }

    /// Unit orders may follow a visible or radar contact, never its hidden live position.
    pub(crate) fn target_known(&self, target: Target, player: u8) -> bool {
        match target {
            Target::Unit(id) => self.unit(id).is_some_and(|u| !u.dead && u.carried_by.is_none() && self.seen_by(u, player) != crate::vision::Seen::Hidden),
            Target::Ground(_) | Target::Projectile(_) => true,
        }
    }

    /// Whether an attack order of unit `id`, `owner`'s, goes on against `target`: it goes for it
    /// ([`Sim::attack_goes`]), or its guns go on firing at it from where it stands
    /// ([`Sim::fires_on_unseen`]).
    pub(crate) fn attack_follows(&self, id: UnitId, target: Target, owner: u8) -> bool {
        self.attack_goes(id, target, owner) || self.unit(id).is_some_and(|u| self.fires_on_unseen(u, self.types.get(u.type_id), target))
    }

    /// Whether an attack order takes unit `id`, `owner`'s, to where `target` is: known to its side
    /// ([`Sim::target_known`]), or gone for all the same ([`Sim::goes_for_unseen`]).
    pub(crate) fn attack_goes(&self, id: UnitId, target: Target, owner: u8) -> bool {
        self.target_known(target, owner) || self.goes_for_unseen(id, target, owner)
    }

    /// Whether an attack order takes unit `id`, `owner`'s, to a target its side neither sees nor has on
    /// radar. To an enemy's building ([`Sim::held_building`]): where it was found it still is, though
    /// the scout that found it be gone, or the plane be past it on its run (a unit that cannot move
    /// keeps one within its reach: a silo's until its missile is made; any other would only hold its
    /// guns for it). And to what a mission's script names, seen or not, for the unit carrying it out: TA's
    /// raids (`a ARMCOM`, `a <group>`) set out for it across the map. Not for a unit of the player's
    /// the mission has let go of, which would show them where their enemy is, nor for one that cannot
    /// move.
    fn goes_for_unseen(&self, id: UnitId, target: Target, owner: u8) -> bool {
        let Target::Unit(tid) = target else { return true };
        let Some(u) = self.unit(id) else { return false };
        let t = self.types.get(u.type_id);
        let moves = t.locomotion != Locomotion::Static;
        if self.held_building(target, owner) {
            return moves || u.weapon_slots(t).iter().flatten().map(|&w| self.weapon_types.get(w)).any(|w| !w.def.interceptor && self.within_reach(id, w, target));
        }
        moves
            && self.mission.as_ref().is_some_and(|m| owner != m.human || self.held_by_mission(id))
            && self.runs_mission_script(id)
            && self.unit(tid).is_some_and(|tu| !tu.dead && tu.carried_by.is_none())
    }

    /// Target point of a target (unit centre or ground point).
    pub(crate) fn target_point(&self, t: Target) -> Option<FxVec3> {
        match t {
            Target::Unit(id) => self.unit(id).filter(|u| !u.dead).map(|u| hit_sphere(u, self).0),
            Target::Ground(p) => Some(p),
            Target::Projectile(pid) => self.projectiles.iter().find(|p| p.id == pid && !p.dead).map(|p| p.pos),
        }
    }

    fn target_radius(&self, t: Target) -> Fx {
        match t {
            Target::Unit(id) => self.unit(id).map_or(Fx::ZERO, |u| self.types.get(u.type_id).radius),
            Target::Ground(_) | Target::Projectile(_) => Fx::ZERO,
        }
    }

    /// Stockpile weapons (nukes, anti-nukes) build their missiles over the reload time,
    /// paying as they go like construction (and stalling with the economy).
    pub(crate) fn update_stockpile(&mut self, id: UnitId) {
        let types = self.types.clone();
        let weapons = self.weapon_types.clone();
        let Some(u) = self.unit(id) else { return };
        let t = types.get(u.type_id);
        let Some(w) = u.weapon_slots(t).iter().flatten().map(|&w| weapons.get(w)).find(|w| w.def.stockpile) else { return };
        if u.stockpile >= MAX_STOCKPILE || !(u.activated || !t.def.on_offable) {
            return;
        }
        let owner = u.owner as usize;
        // (Less for a silo beside a building that cuts what building costs it: adjacency.)
        let metal_per_shot = crate::sim::adjacency::scaled(w.metal_per_shot, u.adjacency_factor(ta_data::AdjacencyAffect::BuildMetal));
        let energy_per_shot = crate::sim::adjacency::scaled(w.energy_per_shot, u.adjacency_factor(ta_data::AdjacencyAffect::BuildEnergy));
        // A missile takes its reload time of full ticks (each a fraction of a tick by the stall
        // factor, kept whole in 16.16), and each tick pays what its share of the missile's price
        // is worth, so the missile costs exactly that price.
        let total = (w.reload_ticks.max(1) as u64) << crate::fixed::FRAC_BITS;
        let before = u.stockpile_work;
        let worth = |amount: Fx, work: u64| amount.share(before + work, total) - amount.share(before, total);
        let full = (Fx::ONE.0 as u64).min(total - before.min(total));
        let e = &mut self.players[owner].economy;
        e.metal_demand_next += worth(metal_per_shot, full);
        e.energy_demand_next += worth(energy_per_shot, full);
        e.tick_metal_wanted += worth(metal_per_shot, full);
        e.tick_energy_wanted += worth(energy_per_shot, full);
        let mut work = (e.pace(metal_per_shot, energy_per_shot).0.max(0) as u64).min(full);
        // Last tick's demand cannot predict a newly started silo or what another builder
        // has already spent. Limit work to the stores that remain, including rounding at
        // fractional progress, so an empty store never pays for free missile progress.
        if metal_per_shot > Fx::ZERO && e.metal <= Fx::ZERO || energy_per_shot > Fx::ZERO && e.energy <= Fx::ZERO {
            work = 0;
        } else if worth(metal_per_shot, work) > e.metal || worth(energy_per_shot, work) > e.energy {
            let (mut lo, mut hi) = (0, work);
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if worth(metal_per_shot, mid) <= e.metal && worth(energy_per_shot, mid) <= e.energy {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            work = lo;
        }
        let (metal, energy) = (worth(metal_per_shot, work), worth(energy_per_shot, work));
        e.metal -= metal;
        e.energy -= energy;
        e.tick_metal_out += metal;
        e.tick_energy_out += energy;
        let Some(u) = self.unit_mut(id) else { return };
        u.stockpile_work = before + work;
        u.stockpile_progress = Fx::fraction(u.stockpile_work, total);
        if u.stockpile_work >= total {
            u.stockpile_work = 0;
            u.stockpile_progress = Fx::ZERO;
            u.stockpile += 1;
        }
    }

    /// Anti-missile defence: an interceptor with missiles in stock fires at enemy
    /// interceptable projectiles of its classes (`WeaponDef::intercepts`: TA's nukes, a mod's
    /// tactical missiles for its tactical defences; none for a range circle drawn with one,
    /// `WeaponDef::range_ring`) headed into its coverage, or crossing it,
    /// once they are within its reach: its range (its coverage where that is larger; with no
    /// range written, as far as they are). TA's anti-nukes reach across its maps (22,000 px and
    /// more); a tactical defence a few hundred px across takes the missiles coming down on what
    /// it covers as they come within it, as the Spring engine's and Forged Alliance's do, rather
    /// than sending its shot across the map at one still climbing out of its tube.
    pub(crate) fn update_interceptors(&mut self) {
        if !self.tick.is_multiple_of(5) || !self.projectiles.iter().any(|p| self.weapon_types.get(p.weapon).def.targetable) {
            return;
        }
        let types = self.types.clone();
        let weapons = self.weapon_types.clone();
        let defenders: Vec<(UnitId, usize)> = self
            .units
            .iter()
            .flatten()
            .filter(|u| !u.dead && u.is_complete() && self.tick >= u.paralyzed_until && u.carried_by.is_none())
            .flat_map(|u| {
                let t = types.get(u.type_id);
                let weapons = &weapons;
                (0..MAX_WEAPONS).filter_map(move |slot| {
                    let w = weapons.get(u.weapon_slots(t)[slot]?);
                    // (Not a range circle, `WeaponDef::range_ring`: it shoots down nothing.)
                    (w.def.interceptor_classes() != 0 && (!w.def.stockpile || u.stockpile > 0)).then_some((u.id, slot))
                })
            })
            .collect();
        let mut last_defender = None;
        let mut assigned = rustc_hash::FxHashSet::default();
        for (id, slot) in defenders {
            if last_defender != Some(id) {
                assigned.clear();
                last_defender = Some(id);
            }
            let Some(u) = self.unit(id) else { continue };
            let t = types.get(u.type_id);
            let Some(w) = u.weapon_slots(t)[slot].map(|w| weapons.get(w)) else { continue };
            if u.weapons[slot].reload > 0 || !(u.activated || !t.def.on_offable) || !self.weapon_can_fire_from(u, w) || u.packing_to_go() {
                continue;
            }
            let coverage = w.interceptor_coverage();
            let reach = (w.range > Fx::ZERO).then(|| w.range.max(coverage));
            let (pos, owner) = (u.pos, u.owner);
            let current = u.weapons[slot].target;
            let threat = self
                .projectiles
                .iter()
                .filter(|p| !p.dead && self.is_enemy(p.owner_player, owner) && w.def.intercepts(&weapons.get(p.weapon).def) && !self.intercepted.contains(&p.id) && !assigned.contains(&p.id))
                .filter(|p| (p.target_pos.within_xz(pos, coverage) || p.pos.within_xz(pos, coverage)) && reach.is_none_or(|r| p.pos.within_xz(pos, r)))
                .min_by_key(|p| (current != Some(Target::Projectile(p.id)), (p.pos - pos).xz().length_sq_raw(), p.id))
                .map(|p| (p.id, p.pos));
            let Some((pid, ppos)) = threat else {
                if let Some(u) = self.unit_mut(id) { u.retarget(slot, None); }
                continue;
            };
            assigned.insert(pid);
            if let Some(u) = self.unit_mut(id) { u.retarget(slot, Some(Target::Projectile(pid))); }
            let from = self.aim_from_point(id, slot);
            let heading = wrap_angle(heading_of(ppos - from) - self.unit(id).unwrap().heading);
            let pitch = self.launch_pitch(w, ppos - from).unwrap_or(16384);
            if !self.aim_weapon(id, slot, heading, pitch, aim_holds(w)) { continue; }
            let before = self.projectiles.len();
            self.fire(id, slot, w, Target::Projectile(pid), ppos, pitch);
            if self.projectiles.len() > before {
                self.intercepted.insert(pid);
                if let Some(u) = self.unit_mut(id) { u.retarget(slot, None); }
            }
        }
    }


    /// Weapon update for one unit: acquire targets, aim via script, fire.
    pub(crate) fn update_weapons(&mut self, id: UnitId, types: &crate::defs::UnitTypes, weapons: &crate::defs::WeaponTypes) {
        if self.unit(id).is_some_and(|unit| unit.direct_control().is_some()) {
            self.direct_weapons(id, types, weapons);
            return;
        }
        let Some(u) = self.unit(id) else { return };
        let t = types.get(u.type_id);
        // (Its own slots: its enhancements fill and swap them.)
        let slots = *u.weapon_slots(t);
        if u.dead || !u.is_complete() {
            return;
        }
        let (forced, manual) = match u.orders.front() {
            Some(Order::Attack(tg)) => (Some(*tg), false),
            Some(Order::ManualFire(tg)) => (Some(*tg), true),
            _ => (None, false),
        };
        // At work with its nano-lathe (building, repairing, reclaiming, capturing, resurrecting) a
        // unit fires on nothing of its own accord, and what it had in its sights is let go: it looks
        // round again once the work is done. (An attack order ends the work. No `TargetCleared`: its
        // script would put the arm the lathe is in back to rest.) Not a factory, whose guns are none
        // of its yard's, nor a gun against missiles, which goes on (`Sim::update_interceptors`: let
        // go of its missile every tick, it would never have aimed).
        if u.lathing() && forced.is_none() && !t.is_factory {
            if let Some(u) = self.unit_mut(id) {
                #[allow(clippy::needless_range_loop)]
                for slot in 0..MAX_WEAPONS {
                    let guard = slots[slot].is_some_and(|w| weapons.get(w).def.interceptor);
                    if !guard {
                        u.retarget(slot, None);
                    }
                    if let Some(ws) = u.weapons.touched_mut(slot) {
                        if !guard {
                            ws.burst_left = 0;
                        }
                        ws.reload = ws.reload.saturating_sub(1);
                        ws.burst_timer = ws.burst_timer.saturating_sub(1);
                    }
                }
            }
            return;
        }
        // A plane on patrol or attack-move: its bombs (command-fire in TA's data, otherwise
        // dropped only on an attack order) go on what it comes upon near its way.
        let roving = t.is_plane() && matches!(u.orders.front(), Some(Order::Patrol(_) | Order::Fight(_)));
        // (A transport's that loads by its fire orders are none: it fires when told to alone.)
        let fire_state = if t.loads_by_fire_orders { 0 } else { u.fire_state };
        let owner = u.owner;
        // Cloaking can happen after this unit's order phase but before its weapon phase.
        let forced = forced.filter(|&target| self.attack_follows(id, target, owner));
        // A plane whose target was lost, coming round for a run at where it was last seen
        // (`Sim::seek_quarry`): its bombs go there as they went for the target. (Not where it only
        // looks for it after that.)
        let quarry = u.quarry.filter(|q| t.is_plane() && q.is_of(u.orders.front()));
        let last_seen = quarry.filter(|q| q.lost && !q.on_the_way && q.looks == 0).map(|q| Target::Ground(q.at));
        // And what it came upon on a way of its own, gone out of its sight as it flew past
        // (`Sim::come_round`).
        let passed = quarry.filter(|q| q.on_the_way).map(|q| Target::Ground(q.at));
        let forced = forced.or(last_seen);
        // The order is a command to its script (`UnitType::script_weapon`): its first weapon's alone,
        // wherever that points.
        let scripted = t.script_weapon && forced.is_some() && matches!(u.orders.front(), Some(Order::Attack(_)));
        // Nothing in its sights, no attack order and not its tick to look round: only the
        // reload and burst timers run down (as below, for most units on most ticks).
        let looking = fire_state >= 2 && (self.tick + id.slot as u64).is_multiple_of(RETARGET_TICKS);
        if forced.is_none() && !looking && u.weapons.iter().all(|ws| ws.target.is_none()) {
            // (Every slot's: an empty one's too, whose weapon a toggle or an enhancement took out
            // with its reload running, which goes on running for its return.)
            if let Some(u) = self.unit_mut(id) {
                for ws in u.weapons.iter_mut() {
                    ws.reload = ws.reload.saturating_sub(1);
                    ws.burst_timer = ws.burst_timer.saturating_sub(1);
                }
            }
            return;
        }
        let available = slots.map(|w| w.is_some_and(|w| self.weapon_can_fire_from(u, weapons.get(w))));
        // The weapons a manual-fire order fires (`Sim::dgun_slots`: its command-fire weapons, else
        // the third of a unit that can D-gun), each taking the order's target whatever bad targets
        // it names, and spending the order with its shot (its burst).
        let dgun = if manual { self.dgun_slots(t, &slots) } else { [false; MAX_WEAPONS] };
        // Command-fire weapons (D-gun, bombs) fire on manual-fire orders, and on plain
        // attack orders when they are the primary weapon (bombers, the Phoenix's bombs
        // beside its laser) or nothing else the unit carries can hit the target; the
        // Commander's D-gun (third weapon) waits for manual fire.
        let flying = match forced {
            Some(Target::Unit(tid)) => self.unit(tid).is_some_and(|tu| self.airborne(tu)),
            _ => false,
        };
        let can_hit = |w: &WeaponType| if flying { w.hits_air } else { w.hits_ground };
        // (Of the weapons that take the order: `Sim::takes_order`.)
        let has_normal = slots.iter().enumerate().any(|(slot, w)| {
            available[slot] && w.is_some_and(|w| {
                let w = weapons.get(w);
                !w.command_fire && can_hit(w) && forced.is_none_or(|tg| self.takes_order(t, slot, w, tg, owner))
            })
        });
        let aircraft = t.locomotion == Locomotion::Air;
        // The way it turns to, standing, to bring a weapon slaved to its body round
        // (`Sim::face_to_fire`). As it turns, a turret the turn has carried off the way it last
        // aimed (`TURN_DRIFT`) holds its fire and aims afresh: aimed before the turn, it would
        // fire wide of where it then points.
        let face = self.face_to_fire(id, t, &slots, weapons).or_else(|| self.face_to_fire_fixed(id, t, &slots, weapons));
        // (Slots index the type's weapons, the unit's weapon states and the aim functions.)
        #[allow(clippy::needless_range_loop)]
        for slot in 0..MAX_WEAPONS {
            let Some(wid) = slots[slot] else {
                // No weapon here: nothing may hold a target in this slot. (Its reload runs on, for
                // the weapon a toggle or an enhancement put back.)
                if let Some(u) = self.unit_mut(id) {
                    u.retarget(slot, None);
                    if let Some(ws) = u.weapons.touched_mut(slot) {
                        ws.reload = ws.reload.saturating_sub(1);
                    }
                }
                continue;
            };
            let w = weapons.get(wid);
            // Reload and burst timers.
            if let Some(u) = self.unit_mut(id) {
                let ws = &mut u.weapons[slot];
                ws.reload = ws.reload.saturating_sub(1);
                ws.burst_timer = ws.burst_timer.saturating_sub(1);
            }
            // Interceptors are launched exclusively by update_interceptors. Neither an
            // automatic target, a retained target nor an explicit order may turn one into
            // a gun against ordinary units or the ground.
            // (But one that is a command to its unit's script is aimed as told; it never fires.)
            if w.def.interceptor && !(scripted && slot == 0) {
                let pending = self.unit(id).and_then(|u| u.weapons[slot].target);
                let valid = matches!(pending, Some(Target::Projectile(pid)) if !self.intercepted.contains(&pid)
                    && self.projectiles.iter().any(|p| p.id == pid && !p.dead && self.is_enemy(owner, p.owner_player) && w.def.intercepts(&weapons.get(p.weapon).def)));
                if !valid && let Some(u) = self.unit_mut(id) {
                    u.retarget(slot, None);
                }
                continue;
            }
            // A roving bomber's bombs, with fire at will: they find their own targets near its way
            // (`Sim::bomber_lookout`) and keep them for its runs (not cleared after a drop; a
            // building through the turn out of its sight as well, `Sim::held_building`).
            let roving_bombs = roving && w.command_fire && w.trajectory == Trajectory::Dropped && !w.def.stockpile && fire_state >= 2;
            // The order's target, if this weapon takes it (`Sim::takes_order`): one it can reach
            // (nothing wholly under the water for a surface gun, nothing out of it for a torpedo),
            // and for a weapon past the first none of its own bad targets. A weapon that doesn't
            // goes on choosing its own targets, as with no order. (One a manual-fire order fires
            // takes it whatever its own bad targets: `Sim::takes_manual_fire`.)
            // (Nor one out of the weapon's arc, `Sim::arc_allows`: the Fatboy's guns on the far side
            // from it choose their own.)
            let forced = forced
                .filter(|_| !scripted || slot == 0)
                .filter(|_| last_seen.is_none() || w.trajectory == Trajectory::Dropped)
                .filter(|&tg| scripted || (if dgun[slot] { self.takes_manual_fire(t, slot, w, tg) } else { self.takes_order(t, slot, w, tg, owner) }) && self.arc_allows(id, t, slot, w, tg));
            // Choose a target: forced (attack order) or automatic when allowed.
            let in_sight = self.note_contact(id, slot);
            let current = self.unit(id).and_then(|u| u.weapons[slot].target);
            // Hold fire: only what an attack order names (a target kept from before is dropped).
            let mut target = if scripted && slot == 0 {
                forced
            } else if !available[slot] {
                None
            } else if w.command_fire {
                forced
                    .filter(|_| manual || (slot == 0 || !has_normal) && can_hit(w))
                    .or(current.filter(|&tg| roving_bombs && (self.target_valid(id, slot, w, tg) || self.held_building(tg, owner) && self.within_reach(id, w, tg))))
            } else {
                forced.or(current.filter(|&tg| fire_state >= 1 && self.target_valid(id, slot, w, tg)))
            };
            // Nothing to shoot, or only a bad target (taken on last): a look round on the weapon's
            // tick for a better one, which it turns to.
            let on_bad = match target {
                Some(Target::Unit(tid)) if forced != target => self.unit(tid).is_some_and(|tu| self.bad_target(t.id, slot, tu)) && !self.players.get(owner as usize).is_some_and(|p| p.shoot_all),
                _ => false,
            };
            // An automatic target kept past what the weapon can fire on (it is kept a little past
            // the weapon's range, `Sim::target_valid`, as it moves about): a look round too, for
            // one in reach, which it turns to, bad or not. With none it is kept, and fired on the
            // moment it comes back into reach. (An ordered target is the order's; a roving
            // bomber's runs keep theirs.)
            // (Gone out of the weapon's arc, the same: `Sim::arc_allows`.)
            let past_reach = match target {
                Some(tg) if forced != Some(tg) && !roving_bombs => self.weapon_target_point(w, tg).is_none_or(|tp| {
                    let from = self.aim_from_point(id, slot);
                    from.distance_xz(tp) > w.range + self.target_radius(tg) || self.launch_pitch(w, tp - from).is_none()
                }) || !self.arc_allows(id, t, slot, w, tg),
                _ => false,
            };
            // One gone out of sight ([`Sim::keeps_contact`]): a look round for one in sight as well.
            let unseen = target.is_some() && target == current && forced != target && !in_sight && !roving_bombs;
            if available[slot] && (target.is_none() || on_bad || past_reach || unseen) && (!w.command_fire || roving_bombs) && fire_state >= 2 && (self.tick + id.slot as u64).is_multiple_of(RETARGET_TICKS) {
                let tick = self.tick;
                let skip = self.unit(id).and_then(|u| u.weapons[slot].blocked).filter(|&(_, until)| tick < until).map(|(t, _)| t);
                let reach = if roving_bombs { self.bomber_lookout(t).min(w.range) } else { w.range };
                let found = self.find_target(id, slot, w, owner, skip, reach);
                if target.is_none() || (past_reach || unseen && on_bad) && found.is_some() || matches!(found, Some(Target::Unit(tid)) if self.unit(tid).is_some_and(|tu| !self.bad_target(t.id, slot, tu))) {
                    target = found;
                }
            }
            if target.is_none() && roving_bombs && available[slot] {
                target = passed;
            }
            if target != current && let Some(u) = self.unit_mut(id) {
                u.retarget(slot, target);
            }
            // A target lost: turrets and arms go back to rest (the weapon's TA number).
            if target.is_none() && current.is_some() && t.callins.target_cleared {
                self.start_script(id, "TargetCleared", &[slot as i32 + 1]);
            }
            let Some(target) = target else {
                continue;
            };
            let commanded = scripted && slot == 0;
            let Some(tp) = (if commanded { self.target_point(target) } else { self.weapon_target_point(w, target) }) else {
                if let Some(u) = self.unit_mut(id) {
                    u.retarget(slot, None);
                }
                continue;
            };
            // Nearer than its minimum range (`minrange`): it does not fire. An automatic target is
            // passed over for a while, for one it can fire on; an ordered one waits for the unit to
            // back off (`update_attack_order`).
            if self.unit(id).is_some_and(|u| self.too_near(u, w, target)) {
                if forced != Some(target) && let Target::Unit(tid) = target {
                    let until = self.tick + BLOCKED_TICKS;
                    if let Some(u) = self.unit_mut(id) {
                        u.weapons[slot].blocked = Some((tid, until));
                        u.retarget(slot, None);
                    }
                }
                continue;
            }
            let from = self.aim_from_point(id, slot);
            let dist = from.distance_xz(tp);
            let reach = w.range + self.target_radius(target);
            if dist > reach + Fx::from_int(16) {
                continue;
            }
            // Heading relative to the body; pitch from a ballistic solution when needed.
            let to = tp - from;
            let heading = wrap_angle(heading_of(to) - self.unit(id).unwrap().heading);
            // Out of the weapon's arc (`FiringArc<n>`: a turret that turns so far and no further,
            // the Fatboy's guns each over its own side) it neither aims nor fires; nor does a turret
            // its unit's turn to fire has carried off its aim (above), until it has aimed afresh.
            if face.is_some()
                && w.def.turret
                && self.unit(id).is_some_and(|u| u.weapons[slot].aim_asked && wrap_angle(heading - u.weapons[slot].aim_heading as i32).abs() > TURN_DRIFT)
            {
                if let Some(u) = self.unit_mut(id) {
                    u.forget_aim(slot);
                }
                continue;
            }
            if t.weapon_arcs[slot].is_some_and(|arc| !arc.holds(heading)) {
                continue;
            }
            // Under the water only torpedoes and depth charges reach (an ordered target is
            // left to the order: the unit has nothing to hit it with).
            let under = matches!(target, Target::Unit(tid) if !w.water && self.unit(tid).is_some_and(|tu| self.submerged(tu)));
            let pitch = if commanded { Some(atan2(to.y, to.length_xz().max(Fx::ONE))) } else if under { None } else { self.launch_pitch(w, to) };
            let Some(pitch) = pitch else {
                // Out of the shells' reach (or under the water): an automatic target is passed
                // over for a while, for one it can hit.
                if forced != Some(target) && let Target::Unit(tid) = target {
                    let until = self.tick + BLOCKED_TICKS;
                    if let Some(u) = self.unit_mut(id) {
                        u.weapons[slot].blocked = Some((tid, until));
                        u.retarget(slot, None);
                    }
                }
                continue;
            };
            let aimed_now = self.aim_weapon(id, slot, heading, pitch, aim_holds(w));
            // A command its script carries out as it aims (a gate's link) is over once the aim has
            // answered; one it carries out as it fires, with the shot (below).
            if commanded && (if aimed_now { w.def.interceptor } else { self.aim_answered(id, slot) }) {
                if let Some(u) = self.unit_mut(id) {
                    u.orders.pop_front();
                    u.retarget(slot, None);
                }
                self.halt(id);
                continue;
            }
            let ready = self.unit(id).is_some_and(|u| u.weapons[slot].ready());
            // Fixed guns fire forward, at a target within their Tolerance of the unit's heading
            // (`bearing_within`: not what is launched upright, nor what turns to its target by
            // itself); an aircraft's bombs when they would land on the target.
            let lined_up = match w.trajectory {
                Trajectory::Dropped if aircraft && !w.def.turret => self.bomb_on_target(id, from, tp, w, target),
                _ => bearing_within(t, w).is_none_or(|within| within_tolerance(heading, within)),
            };
            // Nothing fired by a unit its script holds still and packs up to go (an aim answered
            // before it was told to go answers no more), nor by an aircraft standing on the ground or
            // a deck, or just leaving it, whatever the weapon.
            let held = self.unit(id).is_none_or(|u| u.packing_to_go() || aircraft && !self.clear_of_ground(u, t));
            if aimed_now && ready && dist <= reach && lined_up && !held {
                // A shot the ground would stop: automatic targeting passes over that target
                // for a while (another may be in the open); an ordered target is fired at
                // regardless, as in TA.
                if forced != Some(target) && !self.line_of_fire_clear(from, tp, w, pitch) {
                    if let Target::Unit(tid) = target {
                        let until = self.tick + BLOCKED_TICKS;
                        if let Some(u) = self.unit_mut(id) {
                            u.weapons[slot].blocked = Some((tid, until));
                            u.retarget(slot, None);
                        }
                    }
                    continue;
                }
                // Nor a shot that would hurt its own side: a friend in the way, or under a big
                // blast. An automatic target is passed over for one in the clear; an attack
                // order waits for a clear shot. What the player fires deliberately goes as
                // ordered: the D-gun and other manual-fire weapons (they take what they touch,
                // as in TA), shots at the ground, at one's own units, at missiles.
                let deliberate = w.command_fire && !(roving_bombs && forced != Some(target))
                    || dgun[slot] && forced == Some(target)
                    || matches!(target, Target::Ground(_) | Target::Projectile(_)) && !(roving_bombs && forced != Some(target))
                    || matches!(target, Target::Unit(tid) if self.unit(tid).is_some_and(|tu| self.allied(tu.owner, owner)));
                if !deliberate && !self.clear_of_friends(id, slot, owner, from, tp, w, pitch, target) {
                    if forced != Some(target) && let Target::Unit(tid) = target {
                        let until = self.tick + BLOCKED_TICKS;
                        if let Some(u) = self.unit_mut(id) {
                            u.weapons[slot].blocked = Some((tid, until));
                            u.retarget(slot, None);
                        }
                    }
                    continue;
                }
                let fired_before = self.projectiles.len();
                self.fire(id, slot, w, target, tp, pitch);
                let mut completed_order = false;
                if self.projectiles.len() > fired_before && let Some(u) = self.unit_mut(id) {
                    // Aimed again for the next shot.
                    u.weapons[slot].aim_asked = false;
                    // Manual fire and a stockpiled launch each spend one shot (a weapon the
                    // manual-fire order fires, its burst: its other rounds follow on the order's
                    // target first). A silo's Attack must not keep launching at the same place.
                    // (A roving bomber keeps the target it found for the rest of its run.)
                    let salvo_left = dgun[slot] && !w.def.stockpile && u.weapons[slot].burst_left > 0;
                    if (w.command_fire || w.def.stockpile || dgun[slot]) && !(roving_bombs && forced != Some(target)) && !salvo_left {
                        if matches!(u.orders.front(), Some(Order::ManualFire(_)))
                            || (w.def.stockpile || commanded) && matches!(u.orders.front(), Some(Order::Attack(_)))
                        {
                            u.orders.pop_front();
                            completed_order = true;
                        }
                        u.retarget(slot, None);
                    }
                }
                if completed_order { self.halt(id); }
            }
        }
        if let Some(face) = face {
            self.turn_to_fire(id, t, face);
        }
    }

    /// Whether the weapon in `slot` of unit `id` (of type `t`) may bear on `target` where it is:
    /// one with no arc anywhere, and one slaved to its unit's body (its unit turns to it,
    /// [`Sim::turn_to_fire`]); another only within its arc (`FiringArc<n>`), as seen from where it
    /// aims from. Such a weapon neither chooses a target out of it nor takes an attack order's: the
    /// Fatboy's guns on the far side from a target choose their own, as in Supreme Commander.
    fn arc_allows(&mut self, id: UnitId, t: &crate::defs::UnitType, slot: usize, w: &WeaponType, target: Target) -> bool {
        let Some(arc) = t.weapon_arcs[slot].filter(|a| !a.slaved) else { return true };
        let (Some(heading), Some(tp)) = (self.unit(id).map(|u| u.heading), self.weapon_target_point(w, target)) else { return true };
        arc.holds(wrap_angle(heading_of(tp - self.aim_from_point(id, slot)) - heading))
    }

    /// The way unit `id` (of type `t`, its weapons by slot `slots`) turns to, standing, to bring
    /// round the first of its weapons slaved to its body (`SlavedToBody<n>`) that holds a target in
    /// its reach, until it has come round to that target ([`crate::defs::WeaponArc::turn_for`]: the
    /// target in the weapon's arc and as near its front as `SlavedToBodyArcRange<n>` says): Supreme
    /// Commander's units whose guns point the way their hull does (the Riptide's riot guns, the
    /// Ythotha's arms) turn to face what they fight. None once it has, nor for a unit that cannot
    /// turn standing ([`Sim::stands_to_turn`]): one on its way fires as its arcs meet its targets.
    #[allow(clippy::needless_range_loop)]
    fn face_to_fire(&mut self, id: UnitId, t: &crate::defs::UnitType, slots: &[Option<usize>; MAX_WEAPONS], weapons: &crate::defs::WeaponTypes) -> Option<i32> {
        // (Most units have no weapon slaved to their body.)
        if !t.weapon_arcs.iter().any(|a| a.is_some_and(|a| a.slaved)) || !self.stands_to_turn(self.unit(id)?, t) {
            return None;
        }
        for slot in 0..MAX_WEAPONS {
            let Some(arc) = t.weapon_arcs[slot].filter(|a| a.slaved) else { continue };
            let (Some(target), Some(w)) = (self.unit(id)?.weapons[slot].target, slots[slot].map(|w| weapons.get(w))) else { continue };
            let Some(tp) = self.weapon_target_point(w, target) else { continue };
            let from = self.aim_from_point(id, slot);
            if from.distance_xz(tp) > w.range + self.target_radius(target) + Fx::from_int(16) || self.unit(id).is_some_and(|u| self.too_near(u, w, target)) {
                continue;
            }
            let way = heading_of(tp - from);
            return arc.turn_for(wrap_angle(way - self.unit(id)?.heading)).map(|g| wrap_angle(way - g));
        }
        None
    }

    /// The way a standing unit turns to bring a gun fixed to it (`turret=0`, [`bearing_within`]) to
    /// bear on its target, in the weapon's reach but outside its tolerance of the unit's heading.
    /// (None for a building, which stays as it was built.)
    fn face_to_fire_fixed(&mut self, id: UnitId, t: &crate::defs::UnitType, slots: &[Option<usize>; MAX_WEAPONS], weapons: &crate::defs::WeaponTypes) -> Option<i32> {
        for (slot, w) in slots.iter().enumerate() {
            // (Most units have no such gun, or one that fires all round.)
            let Some(w) = w.map(|w| weapons.get(w)) else { continue };
            let Some(within) = bearing_within(t, w).filter(|&within| within < 32767) else { continue };
            let u = self.unit(id)?;
            if !self.stands_to_turn(u, t) {
                return None;
            }
            let Some(target) = u.weapons[slot].target else { continue };
            let Some(tp) = self.weapon_target_point(w, target) else { continue };
            let from = self.aim_from_point(id, slot);
            let u = self.unit(id)?;
            if from.distance_xz(tp) > w.range + self.target_radius(target) + Fx::from_int(16) || self.too_near(u, w, target) {
                continue;
            }
            let way = heading_of(tp - from);
            if !within_tolerance(wrap_angle(way - u.heading), within) {
                return Some(way);
            }
        }
        None
    }

    /// Whether unit `u`, of type `t`, may turn standing to bring a weapon slaved to its body round
    /// ([`Sim::face_to_fire`]): on the ground or the water, with nowhere to go, not held still by its
    /// script, not driven, carried or stunned.
    fn stands_to_turn(&self, u: &Unit, t: &crate::defs::UnitType) -> bool {
        matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval)
            && u.path_goal.is_none()
            && u.speed.is_zero()
            && !u.immobile
            && u.direct_control().is_none()
            && u.carried_by.is_none()
            && self.tick >= u.paralyzed_until
    }

    /// Unit `id`, of type `t`, turns on the spot towards `face` at its turn rate
    /// ([`Sim::face_to_fire`]). The way its formation faced is given up.
    fn turn_to_fire(&mut self, id: UnitId, t: &crate::defs::UnitType, face: i32) {
        let Some(u) = self.unit_mut(id) else { return };
        let left = wrap_angle(face - u.heading);
        u.heading = wrap_angle(u.heading + left.clamp(-t.turn_rate, t.turn_rate));
        u.face = None;
    }

    /// Weapon update for a unit its owner drives (`update_weapons` hands it over): every weapon
    /// counts down its reload and aims where the sight looks, at the visible enemy under the sight
    /// with the weapon's own firing solution (`direct_aim_target`), else at the place on the
    /// ground or the water the sight looks at (`sight_point`); with the trigger held it fires once
    /// aimed, loaded and, unless it is on a turret, with the hull turned its way, and a burst it
    /// began goes on to its end (a click fires it whole). A click, the trigger pulled and let go
    /// before the gun came round to the sight, holds it until a weapon fires, or for
    /// [`crate::unit::PULL_TICKS`] at the most (`DirectControl::pull`). A weapon that would not
    /// fire on that place by order ([`Sim::takes_order`]: a torpedo out of the water, a weapon
    /// naming its only targets) aims with the sight and holds its fire; nothing fires while the
    /// unit's script packs it up to go, as in `update_weapons`. Missiles kept in stock and
    /// interceptors are left out. Which of the two triggers fires a weapon, [`Sim::trigger_slots`]
    /// says. The second's fires at once and while it is held, but a Commander's D-gun charges while
    /// it is held, aiming, and fires as it is let go, charged (`DirectControl::charge`).
    fn direct_weapons(&mut self, id: UnitId, types: &crate::defs::UnitTypes, weapons: &crate::defs::WeaponTypes) {
        let Some(unit) = self.unit(id) else { return };
        let Some(control) = unit.direct_control() else { return };
        let ty = types.get(unit.type_id);
        let slots = *unit.weapon_slots(ty);
        let owner = unit.owner;
        let heading = wrap_angle(control.input.heading - unit.heading);
        let pitch = control.input.pitch;
        let input = control.input;
        // A pull of the trigger holds it until a weapon fires (all that are ready then fire), or
        // until it lapses.
        let pulled = control.pull.is_some_and(|until| self.tick < until);
        let mut fired = false;
        // The second trigger, held and pulled likewise.
        let [main_slots, alt_slots] = self.trigger_slots(ty, &slots);
        let manual = self.alt_fire(id) == Some(AltFire::Charge);
        // (Charged for: a Commander's D-gun.)
        let charges = manual;
        let alt_held = input.alt.down();
        let alt_pulled = control.alt_pull.is_some_and(|until| self.tick < until);
        let mut alt_fired = false;
        // A weapon whose trigger is held is aimed before the rest, which wait for its answer, and
        // again as it is about to fire: guns on one turret may break off each other's aims (the
        // Gimp's two, by one signal), and the one not fired kept the other from firing.
        let wanted: [bool; MAX_WEAPONS] = std::array::from_fn(|slot| main_slots[slot] && (input.fire || pulled) || alt_slots[slot] && (alt_held || alt_pulled));
        let pending = (0..MAX_WEAPONS).any(|slot| {
            wanted[slot] && (!unit.weapons[slot].aimed || unit.weapons[slot].reload <= AIM_AHEAD) && slots[slot].is_some_and(|w| self.weapon_can_fire_from(unit, weapons.get(w)))
        });
        if charges && alt_held {
            // (Not without the energy for the shot, nor while it cools down, nor where it cannot be
            // fired: wholly under the water.)
            let energy = self.players[owner as usize].economy.energy;
            let paid = (0..MAX_WEAPONS).filter(|&slot| alt_slots[slot]).filter_map(|slot| slots[slot]).any(|w| energy >= self.shot_energy(id, weapons.get(w)));
            let cool = (0..MAX_WEAPONS).all(|slot| !alt_slots[slot] || unit.weapons[slot].reload == 0);
            let fires = self.alt_fires_here(id);
            if let Some(control) = self.unit_mut(id).and_then(|unit| unit.unusual.as_mut()?.direct_control.as_mut()) {
                control.charge = if paid && cool && fires { (control.charge + 1).min(CHARGE_TICKS) } else { 0 };
            }
        }
        for slot in 0..MAX_WEAPONS {
            // (An empty slot's reload runs on too, for the weapon a toggle puts back.)
            let Some(weapon) = slots[slot] else {
                if let Some(ws) = self.unit_mut(id).and_then(|unit| unit.weapons.touched_mut(slot)) {
                    ws.reload = ws.reload.saturating_sub(1);
                }
                continue;
            };
            let weapon = weapons.get(weapon);
            if let Some(unit) = self.unit_mut(id) {
                let state = &mut unit.weapons[slot];
                state.reload = state.reload.saturating_sub(1);
                state.burst_timer = state.burst_timer.saturating_sub(1);
            }
            let Some(unit) = self.unit(id) else { return };
            if weapon.def.stockpile || weapon.def.interceptor || !self.weapon_can_fire_from(unit, weapon) { continue; }
            let (main, alt) = (main_slots[slot], alt_slots[slot]);
            // (One fired only on order aims while the second trigger is held or pulled, and goes
            // back to rest after, as when a target is lost. The others follow the sight.)
            if weapon.command_fire && !main && !(alt && (alt_held || alt_pulled || unit.weapons[slot].burst_left > 0)) {
                if unit.weapons[slot].target.is_some() {
                    if let Some(unit) = self.unit_mut(id) { unit.retarget(slot, None); }
                    if ty.callins.target_cleared { self.start_script(id, "TargetCleared", &[slot as i32 + 1]); }
                }
                continue;
            }
            let body_heading = unit.heading;
            let from = self.aim_from_point(id, slot);
            let direction = rotate_y(rotate_x(FxVec3::new(Fx::ZERO, Fx::ZERO, Fx::ONE), -pitch), input.heading);
            // (What is on the sight is on the eye's line, not on the gun's beside it: from a gun lower
            // than the eye, a line as steep met the ground far short of the sight.)
            let sight = self.unit(id).map_or(from, |unit| eye_line(unit, &input, from));
            let assisted = self.direct_aim_target(id, from, sight, direction, weapon);
            let (target, point, pitch, takes) = match assisted {
                Some((target, point, pitch)) => (target, point, pitch, true),
                None => {
                    let (point, over) = self.sight_point(id, sight, direction, input.heading, weapon, self.driven_reach(ty, weapon));
                    // (Fired to strike that place, a shell in its arc: along the sight's line it fell
                    // short. With none on the sight, looking over the ground, a shell still goes to
                    // the end of its range, the rest to what the sight is on farther off.)
                    let pitch = if weapon.torpedo { pitch } else { self.sight_pitch(weapon, from, point, over).unwrap_or(pitch) };
                    (Target::Ground(point), point, pitch, self.takes_order(ty, slot, weapon, Target::Ground(point), owner))
                }
            };
            // (Not at what is nearer than its minimum range.)
            let takes = takes && (weapon.min_range <= Fx::ZERO || from.distance_xz(point) >= weapon.min_range);
            let heading = if assisted.is_some() { wrap_angle(heading_of(point - from) - body_heading) } else { heading };
            if control.aim_piece.is_none() && slots.iter().position(Option::is_some) == Some(slot) {
                let query = weapon_function(ty, WeaponFunction::Query, slot);
                let piece = self.call_script(id, query, &[0]).and_then(|values| values.first().copied()).and_then(|piece| {
                    self.unit(id)?.cob.as_ref()?.program.piece_map.get(usize::try_from(piece).ok()?).copied().flatten()
                }).or_else(|| self.unit(id).and_then(|unit| self.aim_from_piece(unit, slot)));
                if let Some(control) = self.unit_mut(id).and_then(|unit| unit.unusual.as_mut()?.direct_control.as_mut()) { control.aim_piece = piece; }
            }
            if let Some(unit) = self.unit_mut(id) { unit.weapons[slot].target = Some(target); }
            if pending && !wanted[slot] && self.unit(id).is_some_and(|unit| unit.weapons[slot].burst_left == 0) { continue; }
            // (Out of its arc, `FiringArc<n>`, it neither aims nor fires: the hull turned brings it round.)
            if ty.weapon_arcs[slot].is_some_and(|arc| !arc.holds(heading)) {
                continue;
            }
            // (An answer come this tick counts though the gun is asked on at once, its target or its
            // unit on the move: that new aim is not one to wait for.)
            let tag = ThreadTag::Aim(slot as u16);
            let answering = self.unit(id).and_then(|unit| unit.cob.as_ref()).is_some_and(|script| script.waiting_for_turn(tag) || script.has_result(tag));
            let aimed = self.aim_weapon(id, slot, heading, pitch, aim_holds(weapon));
            let Some(unit) = self.unit(id) else { return };
            let waiting = unit.cob.as_ref().is_some_and(|script| script.is_running(tag));
            let state = unit.weapons[slot];
            let ready = state.ready();
            // (A click holds the trigger for a tick: the burst it began fires whole, not a round a
            // pull, the rest of it after the next pull with no reload between.)
            let triggered = main && (input.fire || pulled);
            let alt_triggered = alt && (alt_pulled || alt_held && !charges);
            let trigger = triggered || alt_triggered || state.burst_left > 0;
            let aligned = bearing_within(ty, weapon).is_none_or(|within| within_tolerance(heading, within.max(500)));
            if trigger && takes && aimed && ready && (!waiting || answering) && aligned && !unit.packing_to_go() {
                let shot = self.fire(id, slot, weapon, target, point, pitch);
                alt_fired |= shot && alt_triggered;
                if shot && alt && manual
                    && let Some(unit) = self.unit_mut(id)
                {
                    let state = &mut unit.weapons[slot];
                    state.reload = state.reload.max(COOLDOWN_TICKS);
                }
                fired |= shot && main && (triggered || !alt_triggered);
            }
        }
        if let Some(control) = self.unit_mut(id).and_then(|unit| unit.unusual.as_mut()?.direct_control.as_mut()) {
            if fired || !pulled {
                control.pull = None;
            }
            if alt_fired || !alt_pulled {
                control.alt_pull = None;
            }
        }
    }

    /// The enemy a driven unit's sight lies on: the nearest along the sight, from `sight`, within the
    /// weapon's range of the gun at `from`, that its player sees (not on radar alone), the weapon may take on and has a
    /// clear line of fire to, within its hit sphere and a little more (wider farther off); with
    /// where to aim at it and the pitch to fire at to hit it (a shell's arc, not the sight's line).
    /// Only the enemies in the grid's cells within reach are looked at, the nearest across the
    /// ground first, and what it takes to see and to hit one is asked only of one nearer along the
    /// sight than the best so far.
    fn direct_aim_target(&mut self, shooter: UnitId, from: FxVec3, sight: FxVec3, direction: FxVec3, weapon: &WeaponType) -> Option<(Target, FxVec3, i32)> {
        let owner = self.unit(shooter)?.owner;
        let mut near = std::mem::take(&mut self.scratch);
        self.grid.query_owned(from, weapon.range + self.types.collision_reach, self.enemy_mask(owner), &mut near);
        let mut best: Option<(Fx, UnitId, Target, FxVec3, i32)> = None;
        for &slot in &near {
            let Some(unit) = self.units.get(slot as usize).and_then(|u| u.as_ref()) else { continue };
            if unit.id == shooter || unit.dead || unit.carried_by.is_some() || !self.is_enemy(owner, unit.owner) { continue; }
            let target = Target::Unit(unit.id);
            let Some(point) = self.weapon_target_point(weapon, target) else { continue };
            let to = point - from;
            let radius = hit_sphere(unit, self).1;
            if to.length_xz() > weapon.range + radius || to.length_xz() < weapon.min_range { continue; }
            let across = point - sight;
            let along = across.dot(direction);
            if along <= Fx::ZERO || best.is_some_and(|(nearest, id, ..)| (along, unit.id) >= (nearest, id)) { continue; }
            let tolerance = radius + Fx::from_int(12) + along / 128;
            if (across - direction.scale(along)).length() > tolerance { continue; }
            if self.seen_by(unit, owner) != crate::Seen::Visible || !self.can_engage(weapon, unit) { continue; }
            let Some(pitch) = self.launch_pitch(weapon, to) else { continue };
            if !self.line_of_fire_clear(from, point, weapon, pitch) { continue; }
            best = Some((along, unit.id, target, point, pitch));
        }
        self.scratch = near;
        best.map(|(_, _, target, point, pitch)| (target, point, pitch))
    }

    /// The place a driven unit's sight looks at for the weapon `w`, with no enemy under it:
    /// where the sight from `from` along `direction` (its heading `heading`) first meets the ground,
    /// or the water from above it, within the weapon's range across the ground (as TA measures a
    /// weapon's range); looking over the ground there (level, up, or down a falling slope), the
    /// ground or the water at that range ahead along its heading. And then, for a shot that runs
    /// on past its range (all but a shell), where to send it: where the sight meets the ground as
    /// far as it flies, or the sight's end there. (Guided missiles given a point in the air for
    /// their target circled it and burst there: the place on the ground stays theirs.)
    /// (`reach`: how far the shot flies, where its driven unit holds it to less: [`Sim::driven_reach`].)
    fn sight_point(&self, id: UnitId, from: FxVec3, direction: FxVec3, heading: i32, w: &WeaponType, reach: Option<Fx>) -> (FxVec3, Option<FxVec3>) {
        // (Looking steeply up or down, as far along as four ranges at most.)
        let end = |range: Fx| from + direction.scale(range / direction.length_xz().max(Fx::from_ratio(1, 4)));
        if let Some(p) = self.sight_rests(id, from, end(w.range), w) {
            return (p, None);
        }
        let p = from + heading_vector(heading).scale(w.range);
        let p = FxVec3::new(p.x, self.world.height_at(p.x, p.z).max(self.world.sea_level), p.z);
        let over = (w.trajectory != Trajectory::Ballistic).then(|| {
            let end = end(reach.unwrap_or(w.velocity * Fx::from_int(i64::from(w.flight_ticks))).clamp(w.range, w.range * 2));
            self.sight_rests(id, from, end, w).unwrap_or(end)
        });
        (p, over)
    }

    /// How far a shot of `w` fired by hand from a unit of type `ty` flies, where that is less than its
    /// own flight: a Commander's laser no farther than the Commander sees. (Aimed at the sky, it ran
    /// on as far as 450 px, half as far again as its sight: at a unit, as ordered, it stops at its
    /// target.) Meeting nothing by then, it fizzles out (`projectiles.rs`).
    fn driven_reach(&self, ty: &crate::defs::UnitType, w: &WeaponType) -> Option<Fx> {
        if w.ends_at_range() { return Some(w.range); }
        (ty.def.is_commander && !w.command_fire && w.trajectory == Trajectory::Straight).then(|| ty.sight.max(w.range))
    }

    /// Where the sight of driven unit `id` from `from` to `end` comes to rest: on the first building or
    /// unit it meets that its player sees and a shot of `w` can hit, a friend's as an enemy's, else on
    /// the ground or the water ([`Sim::sight_meets`]). (Past a friend, the gun beside the eye was sent
    /// at the ground beyond, and its shot went by what the sight lay on.)
    fn sight_rests(&self, id: UnitId, from: FxVec3, end: FxVec3, w: &WeaponType) -> Option<FxVec3> {
        let ground = self.sight_meets(from, end);
        let to = ground.unwrap_or(end);
        let Some(owner) = self.unit(id).map(|u| u.owner) else { return ground };
        let mut near = Vec::new();
        self.grid.query_hits(from + (to - from).scale(Fx::from_ratio(1, 2)), from.distance(to) / 2, &self.types, &mut near);
        let met = near.iter().filter_map(|&slot| self.units.get(slot as usize)?.as_ref()).filter(|u| {
            let t = self.types.get(u.type_id);
            let flying = !u.landed && t.locomotion == Locomotion::Air;
            u.id != id && !u.dead && u.carried_by.is_none() && (!flying || w.hits_air) && self.reaches(w, u) && (self.allied(u.owner, owner) || self.seen_by(u, owner) == crate::Seen::Visible)
        }).filter_map(|u| {
            let t = self.types.get(u.type_id);
            if t.locomotion == Locomotion::Static && !t.model.shells.is_empty() {
                walls_entry(u, self, from, to)
            } else {
                let (centre, radius) = hit_sphere(u, self);
                segment_entry(from, to, centre, radius)
            }
        }).filter(|&share| share > Fx::ZERO).min();
        met.map(|share| from + (to - from).scale(share)).or(ground)
    }

    /// Where a sight from `from` to `end` first meets the ground, or the water from above it. (One
    /// that sets off under the ground, from a gun low on a slope, meets none there: it would fire at
    /// its own feet.)
    fn sight_meets(&self, from: FxVec3, end: FxVec3) -> Option<FxVec3> {
        let (world, sea) = (&self.world, self.world.sea_level);
        let ground = ground_entry(world, from, end).filter(|&share| share > Fx::ZERO);
        let wet = (from.y > sea && end.y < sea).then(|| (from.y - sea) / (from.y - end.y));
        match (ground, wet) {
            (Some(g), w) if w.is_none_or(|w| g <= w) => {
                let p = from + (end - from).scale(g);
                Some(FxVec3::new(p.x, world.height_at(p.x, p.z), p.z))
            }
            (_, Some(w)) => {
                let p = from + (end - from).scale(w);
                Some(FxVec3::new(p.x, sea, p.z))
            }
            _ => None,
        }
    }

    /// The pitch a driven unit's gun at `from` fires at to strike `point`, or `over`, straight on
    /// past it (both [`Sim::sight_point`]'s): as steep as the sight from under the eye, a shot ran
    /// below the sight all the way.
    fn sight_pitch(&self, w: &WeaponType, from: FxVec3, point: FxVec3, over: Option<FxVec3>) -> Option<i32> {
        match over {
            Some(over) => Some(atan2(over.y - from.y, (over - from).length_xz().max(Fx::ONE))),
            None => self.launch_pitch(w, point - from),
        }
    }

    /// Ask the weapon's script to aim and wait for its newest readiness answer. Shared
    /// by ordinary weapons and missile defence, including deployment delays/refusals.
    /// Pending deployment finishes before another aim is started; the script's own
    /// signals cancel older threads, and only the newest answer updates readiness.
    /// A turret follows a target on the move: it is aimed again as soon as the target has moved
    /// ([`REAIM_DRIFT`]), while its piece still turns too, towards where the target is by then. Its
    /// script's yes holds while the target stays within `hold` of where it was aimed with that yes
    /// ([`aim_holds`]); gone further, the gun waits for the script's answer to a new aim. (A burst
    /// goes on along the aim it began with.)
    /// An answer it needs is let come: an aim whose turn is done this tick is left to give it. Asked
    /// again every tick, as when its unit or its target moves, it never answered, and the gun fired
    /// no more.
    /// (Driven, it is asked again whenever the sight moves, so that the gun follows the mouse at
    /// its script's own pace, and each shot waits for the answer to a new aim.)
    fn aim_weapon(&mut self, id: UnitId, slot: usize, heading: i32, pitch: i32, hold: i32) -> bool {
        let Some(u) = self.unit(id) else { return false };
        let tag = ThreadTag::Aim(slot as u16);
        let aim = weapon_function(self.types.get(u.type_id), WeaponFunction::Aim, slot);
        let has_aim = u.cob.as_ref().is_some_and(|c| c.has_function(aim));
        let tick = self.tick;
        let direct = u.direct_control().is_some();
        let Some(u) = self.unit_mut(id) else { return false };
        match u.cob.as_mut().filter(|_| has_aim) {
            // No script to ask: always aimed.
            None => {
                if direct {
                    let state = &mut u.weapons[slot];
                    state.aim_heading = heading as i16;
                    state.aim_pitch = pitch as i16;
                    state.aimed = true;
                    state.aim_asked = true;
                    state.last_aim_tick = tick as u32;
                }
                true
            },
            Some(c) => {
                // The newest aim's answer, when it comes.
                let answered = c.take_result(tag);
                // (How far off the solution `h`, `p` the target is by now.)
                let off = |h: i16, p: i16| wrap_angle(heading - h as i32).abs().max(wrap_angle(pitch - p as i32).abs());
                let ws = &mut u.weapons[slot];
                if let Some(r) = &answered {
                    ws.aimed = r.value != 0;
                    ws.aim_yes = ws.aimed.then_some((ws.aim_heading, ws.aim_pitch));
                } else if !direct && ws.burst_left == 0 && ws.aim_yes.is_some_and(|(h, p)| off(h, p) > hold) {
                    ws.aimed = false;
                }
                let ws = *ws;
                let drift = off(ws.aim_heading, ws.aim_pitch);
                let since = tick.saturating_sub(ws.last_aim_tick as u64);
                let newest = c.is_running(tag);
                let ask = if direct {
                    let answers = !ws.aimed && c.turn_wait_ends(tag);
                    let tracking = drift > 0 && since >= 1 && (!newest || c.waiting_for_turn(tag) && !answers);
                    !ws.aim_asked || tracking || !newest && answered.is_none() && since >= 15
                } else if newest || c.is_running(ThreadTag::OldAim(slot as u16)) {
                    // One whose piece is still turning goes on to where its target is by now, but
                    // not as that turn ends: it answers this tick. (A script busy unpacking or
                    // changing state is left alone.) One unanswered for long (its target gone, or
                    // waiting on something that never comes) is asked again anyway.
                    newest && c.waiting_for_turn(tag) && !c.turn_wait_ends(tag) && drift > REAIM_DRIFT
                        || since >= AIM_PATIENCE && (!newest || drift > REAIM_DRIFT || ws.aim_yes.is_none())
                } else {
                    !ws.aim_asked || drift > REAIM_DRIFT || !ws.aimed && since >= RETRY_TICKS
                };
                if ask {
                    c.supersede_aims(slot as u16);
                    // (As TA hands them, 0..65535: see `script_angle`.)
                    c.start(aim, &[script_angle(heading), script_angle(pitch)], tag);
                    let ws = &mut u.weapons[slot];
                    ws.aim_heading = heading as i16;
                    ws.aim_pitch = pitch as i16;
                    ws.last_aim_tick = tick as u32;
                    ws.aim_asked = true;
                }
                ws.aimed
            }
        }
    }

    /// Whether the script of unit `id` has answered the last aim asked of its weapon in `slot`
    /// ([`Sim::aim_weapon`]).
    fn aim_answered(&self, id: UnitId, slot: usize) -> bool {
        self.unit(id).is_some_and(|u| {
            let ws = &u.weapons[slot];
            ws.aim_asked && (ws.last_aim_tick as u64) < self.tick && !u.cob.as_ref().is_some_and(|c| c.is_running(ThreadTag::Aim(slot as u16)))
        })
    }

    /// Whether a bomb released now would land on the target (fall time from the drop
    /// height, carried forward at the aircraft's speed).
    fn bomb_on_target(&self, id: UnitId, from: FxVec3, tp: FxVec3, w: &WeaponType, target: Target) -> bool {
        let Some(u) = self.unit(id) else { return false };
        // Bombs burst on the water surface over submerged targets.
        let height = (from.y - tp.y.max(self.world.sea_level)).max(Fx::ONE);
        let fall = (height * 2 / self.gravity).sqrt();
        let travel = heading_vector(u.heading).scale(u.speed * fall);
        let impact = FxVec3::new(from.x + travel.x, tp.y, from.z + travel.z);
        impact.within_xz(tp, w.aoe_radius.max(Fx::from_int(24)) + self.target_radius(target) + Fx::from_int(32))
    }

    /// How far past the target a plane flies before turning back: enough to come round
    /// (turn radius) and line up again, plus the lead a falling bomb needs.
    fn pass_overshoot(&self, t: &crate::defs::UnitType) -> Fx {
        // Turn radius = speed / angular rate (65536 angle units per turn).
        let radius = t.max_speed * 10430 / t.turn_rate.max(1) as i64;
        let bombs = t.weapons.iter().flatten().any(|&w| self.weapon_types.get(w).trajectory == Trajectory::Dropped);
        let lead = if bombs { t.max_speed * (t.cruise_alt * 2 / self.gravity).sqrt() } else { Fx::ZERO };
        (lead + radius * 3 / 2 + Fx::from_int(100)).clamp(Fx::from_int(200), Fx::from_int(1600))
    }

    /// Plane attack runs. Approach: steer straight at the target (bombs and forward guns
    /// fire on the way in), a plane of a group from its place across the group's front, coming
    /// in on the target from there ([`Unit::fan`]: [`FAN_SPACING`] apart, drawn in over the
    /// last stretch). Once over it, run out straight for the overshoot distance, then turn back
    /// for the next approach.
    pub(crate) fn air_attack_pass(&mut self, id: UnitId, tp: FxVec3) {
        let Some(u) = self.unit(id) else { return };
        // (Its place across the front, from where it is now: wide far off, none over the target.)
        let aim = if u.fan == 0 {
            tp
        } else {
            let to = (tp - u.pos).xz();
            let dist = to.length_xz();
            if dist <= Fx::ONE {
                tp
            } else {
                let side = FxVec3::new(-to.z / dist.to_int().max(1), Fx::ZERO, to.x / dist.to_int().max(1));
                let drawn_in = ((dist - Fx::from_int(160)) / Fx::from_int(640)).clamp(Fx::ZERO, Fx::ONE);
                crate::sim::within_flight(&self.world, tp + side.scale(FAN_SPACING * u.fan as i64 * drawn_in))
            }
        };
        let overshoot = self.pass_overshoot(self.types.get(u.type_id));
        let forward = heading_vector(u.heading);
        let (pos, runout, goal, ticks) = (u.pos, u.pass_runout && u.air_pass, u.path_goal, u.pass_ticks);
        let (next_goal, next_runout) = if runout {
            let finished = goal.is_none_or(|g| pos.within_xz(g, Fx::from_int(48))) || ticks > 300;
            if finished { (tp, false) } else { (goal.unwrap(), true) }
        } else {
            let to = (tp - pos).xz();
            let ahead = to.x * forward.x + to.z * forward.z;
            let over = to.length_xz() < Fx::from_int(24) || ahead < Fx::ZERO && to.length_xz() < overshoot / 2;
            if over {
                let end = pos + forward.scale(overshoot);
                (crate::sim::within_flight(&self.world, FxVec3::new(end.x, tp.y, end.z)), true)
            } else {
                (aim, false)
            }
        };
        if let Some(u) = self.unit_mut(id) {
            if next_runout != u.pass_runout || !u.air_pass {
                u.pass_ticks = 0;
            } else {
                u.pass_ticks += 1;
            }
            u.path.clear();
            u.path_goal = Some(next_goal);
            u.move_request = Some(next_goal);
            u.air_pass = true;
            u.pass_runout = next_runout;
        }
    }

    /// A maneuvering fighter answers a contact with an attack run and returns to its
    /// original position through the existing Fight order's engagement/arrival rules.
    pub(crate) fn idle_plane_response(&mut self, id: UnitId, t: &crate::defs::UnitType) {
        let Some(u) = self.unit(id) else { return };
        if !u.orders.is_empty() || u.move_state == 0 || u.fire_state == 0 { return; }
        // (Not after a bad target, which it takes on only when nothing else is near: as units do
        // not chase one.)
        let engaged = u.weapons.iter().zip(*u.weapon_slots(t)).enumerate().any(|(slot, (state, weapon))| {
            weapon.is_some_and(|w| {
                let w = self.weapon_types.get(w);
                state.target.is_some_and(|target| self.target_valid(id, slot, w, target) && matches!(target, Target::Unit(tid) if self.unit(tid).is_some_and(|tu| !self.bad_target(t.id, slot, tu))))
            })
        });
        if engaged && let Some(u) = self.unit_mut(id) { u.orders.push_back(Order::Fight(u.pos)); }
    }

    /// Whether `target` is one of the bad targets of `u`'s weapon in `slot`: of a category it
    /// takes on last (`wpri_`/`wsec_`/`wspe_badTargetCategory`, else the unit's
    /// `BadTargetCategory`): only when no other enemy is in reach, as TA's missile towers fire
    /// on tanks with no aircraft about, and its destroyers' depth charges on an amphibious tank
    /// under the water.
    pub(crate) fn bad_target(&self, shooter_type: usize, slot: usize, target: &Unit) -> bool {
        self.types.get(target.type_id).category_mask.intersects(&self.types.get(shooter_type).weapon_bad_masks[slot])
    }

    /// Whether the weapon in `slot` of a unit of `shooter_type` can take `target` on of its own
    /// accord, wherever they stand: it hits that kind (an aircraft in flight; what is on the
    /// ground or the water), and reaches it ([`Sim::reaches`]: only `waterweapon`s what is wholly
    /// under the water, torpedoes only what is in it). Its bad targets too, last
    /// ([`Sim::bad_target`]). (Range, sight, the ground between and the shooter's own state
    /// apart: what automatic targeting, kept targets and return fire ask.)
    pub(crate) fn can_engage(&self, w: &WeaponType, target: &Unit) -> bool {
        (if self.airborne(target) { w.hits_air } else { w.hits_ground }) && self.reaches(w, target)
    }

    /// Whether the weapon in `slot` of a unit of type `t` (`owner`'s) takes the target of the
    /// unit's attack (or manual-fire) order: one it reaches where it is ([`Sim::weapon_reaches`]),
    /// and, for a weapon past the first, not one of the bad targets it names of its own
    /// ([`Sim::keeps_to_own_targets`]): such a weapon goes on choosing its targets as it would
    /// without the order while the others fire as ordered. (A weapon a manual-fire order fires,
    /// [`Sim::dgun_slots`], takes that order's target whatever bad targets it names:
    /// [`Sim::takes_manual_fire`].)
    pub(crate) fn takes_order(&self, t: &crate::defs::UnitType, slot: usize, w: &WeaponType, target: Target, owner: u8) -> bool {
        self.weapon_reaches(w, target)
            && self.only_allows(t, slot, w, target)
            && !matches!(target, Target::Unit(id) if self.unit(id).is_some_and(|tu| self.keeps_to_own_targets(t, slot, w, tu.type_id, owner)))
    }

    /// Whether the weapon in `slot` of a unit of type `t`, one its manual-fire order fires
    /// ([`Sim::dgun_slots`]), takes that order's `target`: one it reaches where it is and may take
    /// on at all ([`Sim::only_allows`]), whatever bad targets it names of its own (the player
    /// chose it, and the button names that weapon: TA: Escalation's destroyers keep their depth
    /// charges, their third weapon, for submarines, `wspe_badTargetCategory=NSUB`, but on that
    /// order).
    pub(crate) fn takes_manual_fire(&self, t: &crate::defs::UnitType, slot: usize, w: &WeaponType, target: Target) -> bool {
        self.weapon_reaches(w, target) && self.only_allows(t, slot, w, target)
    }

    /// The weapons, by slot, that a manual-fire order ([`Order::ManualFire`]: the D-gun button, a
    /// silo told to launch) fires for a unit of type `t` carrying `slots`: those fired on command
    /// (`commandfire`: the Commanders' D-gun, a factory's buildpad direction, a silo's missile);
    /// with none of those, a unit that can D-gun (`CanDgun`) fires its third weapon, whatever it is,
    /// as TA's D-gun button does (FORMATS.md: TA: Escalation gives `CanDgun` to 51 units whose third
    /// weapon is not fired on command, Total Mayhem to 37: depth charges, torpedoes, anti-air
    /// missiles, a stomp, for the player to direct). Never an interceptor (nor a range circle drawn
    /// with one).
    pub fn dgun_slots(&self, t: &crate::defs::UnitType, slots: &[Option<usize>; MAX_WEAPONS]) -> [bool; MAX_WEAPONS] {
        let weapon = |slot: usize| slots[slot].map(|w| self.weapon_types.get(w)).filter(|w| !w.def.interceptor);
        let mut fired = [false; MAX_WEAPONS];
        for (slot, fires) in fired.iter_mut().enumerate() {
            *fires = weapon(slot).is_some_and(|w| w.command_fire);
        }
        if !fired.contains(&true) && t.def.can_dgun && weapon(2).is_some() {
            fired[2] = true;
        }
        fired
    }

    /// Whether the weapon in `slot` of a unit of type `t` may take `target` on at all, by the only
    /// targets it names (`OnlyTargetCategory<n>`: [`crate::defs::UnitType::weapon_only_masks`]):
    /// any, where it names none (TA's own weapons); else only a unit of a category it names, where
    /// it can hit it ([`Sim::can_engage`]: an anti-air gun takes no aircraft landed), never a place
    /// on the ground, whatever it is told: Supreme Commander's anti-air, which shoots aircraft
    /// alone, by order too (`FireTargetLayerCapsTable`).
    pub(crate) fn only_allows(&self, t: &crate::defs::UnitType, slot: usize, w: &WeaponType, target: Target) -> bool {
        let Some(only) = t.weapon_only_masks[slot] else { return true };
        match target {
            Target::Unit(id) => self.unit(id).is_some_and(|tu| self.types.get(tu.type_id).category_mask.intersects(&only) && self.can_engage(w, tu)),
            Target::Ground(_) | Target::Projectile(_) => false,
        }
    }

    /// Whether the weapon in `slot` of a unit of type `t` (`owner`'s) leaves an attack order on a
    /// unit of `target_type` to the unit's other weapons and keeps to its own targets: a second
    /// or third weapon, not one fired on command (the Commanders' D-gun, bombs: those fire as
    /// ordered), whose own bad targets (`wsec_`/`wspe_badTargetCategory`, not the unit's
    /// `BadTargetCategory`: [`crate::defs::UnitType::own_bad_targets`]) name the target. TA's
    /// Skeeter and Searcher, ordered on a boat, laser it and fire their anti-air missiles
    /// (`NOTAIR`) at the aircraft about, else at the nearest enemy, as with no order; the
    /// destroyers' and cruisers' depth charges (`NOTSUB`) keep to the submarines. With the
    /// player's `+shootall` nothing is a bad target, and every weapon takes the order.
    pub fn keeps_to_own_targets(&self, t: &crate::defs::UnitType, slot: usize, w: &WeaponType, target_type: usize, owner: u8) -> bool {
        slot > 0
            && !w.command_fire
            && t.own_bad_targets[slot]
            && self.types.get(target_type).category_mask.intersects(&t.weapon_bad_masks[slot])
            && !self.players.get(owner as usize).is_some_and(|p| p.shoot_all)
    }

    /// Whether the weapon in `slot` takes `target` on first ([`Sim::can_engage`], and not one of
    /// its bad targets): what a unit chases and a computer player's hunters go after.
    pub(crate) fn engages(&self, shooter_type: usize, slot: usize, w: &WeaponType, target: &Unit) -> bool {
        self.can_engage(w, target) && !self.bad_target(shooter_type, slot, target)
    }

    /// How far a bomber on patrol or attack-move looks for targets its side sees: past where its
    /// bombs must be let go to land on one (their fall from its cruising height at its top
    /// speed), so that it can line up on one ahead; at least as far as it sees.
    fn bomber_lookout(&self, t: &crate::defs::UnitType) -> Fx {
        let lead = t.max_speed * (t.cruise_alt * 2 / self.gravity).sqrt();
        t.sight.max(lead + Fx::from_int(BOMBER_LOOKOUT_PAST_LEAD))
    }

    /// An enemy building, not cloaked: it cannot have moved, so what was found of it holds when it
    /// goes out of sight and radar. An attack order on it goes on ([`Sim::goes_for_unseen`]), and a
    /// bomber that found it for itself keeps it as its target through the turn for the next run, as it
    /// does what is in sight ([`Sim::target_known`]).
    pub fn held_building(&self, target: Target, owner: u8) -> bool {
        matches!(target, Target::Unit(id) if self.unit(id).is_some_and(|tu| {
            !tu.dead && tu.carried_by.is_none() && !tu.cloaked && self.is_enemy(owner, tu.owner) && self.types.get(tu.type_id).locomotion == Locomotion::Static
        }))
    }

    /// Whether `target` is something the weapon hits and within its reach of the unit (as
    /// [`Sim::target_valid`] measures it), seen or not.
    fn within_reach(&self, id: UnitId, w: &WeaponType, target: Target) -> bool {
        let Target::Unit(tid) = target else { return false };
        let (Some(u), Some(tu)) = (self.unit(id), self.unit(tid)) else { return false };
        self.can_engage(w, tu) && u.pos.within_xz(tu.pos, w.range + Fx::from_int(48)) && !self.too_near(u, w, target)
    }

    /// Whether `target` is nearer `u` than its weapon `w`'s minimum range (`minrange`), across the
    /// ground from where it stands to where the target is: it fires on nothing so near (Supreme
    /// Commander's artillery and missiles). Never for a weapon without one (TA's own).
    #[inline]
    pub(crate) fn too_near(&self, u: &Unit, w: &WeaponType, target: Target) -> bool {
        if w.min_range <= Fx::ZERO {
            return false;
        }
        let to = match target {
            Target::Unit(id) => self.unit(id).map(|t| t.pos),
            Target::Ground(p) => Some(p),
            Target::Projectile(_) => None,
        };
        to.is_some_and(|to| u.pos.distance_xz(to) < w.min_range)
    }

    /// Whether a unit's fire at will takes on what its side has on radar or sonar as well as what
    /// it sees: a spotter's guns (`Unit::radar_guided`, a scenario's), and every unit of a player
    /// with a targeting facility at work (`Player::radar_targeting`: TA's `IsTargetingUpgrade`,
    /// "Automatic Radar Targeting"). Every other unit's takes on only what its side sees.
    pub(crate) fn fires_on_radar(&self, u: &Unit) -> bool {
        u.radar_guided || self.players.get(u.owner as usize).is_some_and(|p| p.radar_targeting)
    }

    /// Looks whether the side of unit `id` has the target of its weapon in `slot` in its sights (or on
    /// radar, for guns that fire on what it shows), which it returns, and keeps count of how long that
    /// target is fired on yet out of them ([`Sim::keeps_contact`]).
    fn note_contact(&mut self, id: UnitId, slot: usize) -> bool {
        let Some(u) = self.unit(id) else { return false };
        let contact = u.weapons[slot].contact;
        let Some(tu) = u.weapons[slot].target.and_then(|t| if let Target::Unit(tid) = t { self.unit(tid) } else { None }) else { return false };
        let (left, in_sight) = match self.seen_by(tu, u.owner) {
            crate::vision::Seen::Visible => (CONTACT_TICKS, true),
            // (Its place is known. But a contact nobody has seen is none once the radar, or what
            // directs the guns by it, is gone.)
            crate::vision::Seen::Radar => (contact, self.fires_on_radar(u)),
            // (What stands is still where it was last seen.)
            crate::vision::Seen::Hidden if tu.speed.is_zero() => (contact, false),
            crate::vision::Seen::Hidden => (contact.saturating_sub(1), false),
        };
        if left != contact && let Some(u) = self.unit_mut(id) {
            u.weapons[slot].contact = left;
        }
        in_sight
    }

    /// Whether the weapon in `slot` of `u` stays on `tu`, its target, as far as sight goes: while its
    /// side sees it (guns directed by radar: or has it on that, [`Sim::fires_on_radar`]), and then, as
    /// in TA, out of sight too. What was seen, or has hit `u` from out of sight (`damage_unit`), is
    /// fired on for as long as it stands where it was or shows on radar, and for ten seconds of its
    /// moving unseen ([`CONTACT_TICKS`]): TA's guns stay on a target wherever it goes in their reach;
    /// ours do not follow an army through the fog all the way for a glimpse of it. Not what has
    /// cloaked. A radar contact nobody has seen is fired on by an order alone. And planes keep to what
    /// they see, their runs being about where something was last seen ([`Sim::come_round`],
    /// [`Sim::seek_quarry`]).
    fn keeps_contact(&self, u: &Unit, slot: usize, tu: &Unit) -> bool {
        u.weapons[slot].contact > 0 && !tu.cloaked && !self.types.get(u.type_id).is_plane()
            || match self.seen_by(tu, u.owner) {
                crate::vision::Seen::Visible => true,
                crate::vision::Seen::Radar => self.fires_on_radar(u),
                crate::vision::Seen::Hidden => false,
            }
    }

    /// Whether unit `u`, of type `t`, has `target`, which can move and is out of its side's sight, in
    /// the reach of a weapon that goes on firing at it ([`Sim::keeps_contact`]): an order on it stands
    /// as long, the unit where it is, and an attack-move halts for it as for what is in sight.
    fn fires_on_unseen(&self, u: &Unit, t: &crate::defs::UnitType, target: Target) -> bool {
        let Target::Unit(tid) = target else { return false };
        let Some(tu) = self.unit(tid).filter(|tu| !tu.dead && tu.carried_by.is_none()) else { return false };
        u.weapons.iter().zip(u.weapon_slots(t)).enumerate().any(|(slot, (ws, w))| {
            let Some(w) = w.filter(|_| ws.target == Some(target)).map(|w| self.weapon_types.get(w)) else { return false };
            self.keeps_contact(u, slot, tu) && self.can_engage(w, tu) && u.pos.within_xz(tu.pos, w.range + self.types.get(tu.type_id).radius) && !self.too_near(u, w, target)
        })
    }

    /// Whether an automatic target is still worth shooting by the weapon in `slot`. Ground is
    /// never one: only an attack order names ground, and once the order is gone (Stop, another
    /// order) so is it. Nor is a radar or sonar contact its side has not seen: only an order fires on
    /// those, but for guns directed by radar. One seen before stays one for a while
    /// ([`Sim::keeps_contact`]).
    /// (A bad target is, until a better one comes into reach: see `update_weapons`.)
    fn target_valid(&self, id: UnitId, slot: usize, w: &WeaponType, t: Target) -> bool {
        match t {
            Target::Ground(_) => false,
            Target::Projectile(_) => false,
            Target::Unit(tid) => {
                let (Some(u), Some(tu)) = (self.unit(id), self.unit(tid)) else { return false };
                if tu.dead || tu.carried_by.is_some() || !self.is_enemy(u.owner, tu.owner) || !self.keeps_contact(u, slot, tu) {
                    return false;
                }
                self.can_engage(w, tu) && u.pos.within_xz(tu.pos, w.range + Fx::from_int(48)) && !self.too_near(u, w, t)
            }
        }
    }

    /// The nearest enemy the weapon in `weapon_slot` can engage, its bad targets last
    /// ([`Sim::bad_target`]: TA's anti-air units list NOTAIR and pick a tank only with no
    /// aircraft about, its other armed units VTOL and an aircraft only with nothing on the ground
    /// in reach; with the owner's `+shootall` they count as any other), for a computer player's
    /// unit a mission's priority targets first, and among those the one that has just hit the
    /// unit. Computer players' units never pick what a mission tells them to ignore. Only what
    /// its side sees (and, for guns directed by radar, [`Sim::fires_on_radar`]: a spotter's, or
    /// any of a player with a targeting facility at work, what it has on radar): a radar or sonar
    /// contact in the fog is fired on by order alone, as players asked (long-range guns kept
    /// firing at will on radar alone, never spotted, past what their cost was balanced for), and
    /// as TA had it without its Targeting Facility. `reach`: how far it looks (the weapon's range,
    /// a roving bomber's sight). None while a ceasefire lasts (no rush): nobody fires on an enemy
    /// of their own accord, at will, on an attack-move or a patrol, until its end ("weapons
    /// free"); an order to attack still fires, to no harm ([`Sim::ceasefire_spares`]).
    fn find_target(&mut self, id: UnitId, weapon_slot: usize, w: &WeaponType, owner: u8, skip: Option<UnitId>, reach: Fx) -> Option<Target> {
        if self.ceasefire_left().is_some() {
            return None;
        }
        // (Within its arc, where it has one its unit does not turn for, `Sim::arc_allows`: seen from
        // where it aims from.)
        let arc = match self.unit(id).and_then(|u| self.types.get(u.type_id).weapon_arcs[weapon_slot]).filter(|a| !a.slaved) {
            Some(a) => Some((a, self.aim_from_point(id, weapon_slot), self.unit(id)?.heading)),
            None => None,
        };
        let u = self.unit(id)?;
        let (pos, radar_guided) = (u.pos, self.fires_on_radar(u));
        let bad_mask = self.types.get(u.type_id).weapon_bad_masks[weapon_slot];
        // (Of its only targets, where it names some: `Sim::only_allows`.)
        let only = self.types.get(u.type_id).weapon_only_masks[weapon_slot];
        let attacker = u.last_attacker.filter(|_| self.tick <= u.last_hit_tick + 2 * TICKS_PER_SECOND as u64);
        // (Shells: from about where the gun stands, to the target's middle.)
        let gun_y = u.model_pos(self.unit_type(u)).y + self.unit_type(u).model.height / 2;
        // The units in the cells within reach holding an enemy (a crowd of friends is passed
        // over unlooked at).
        let mut candidates = std::mem::take(&mut self.scratch);
        self.grid.query_owned(pos, reach + self.types.target_reach, self.enemy_mask(owner), &mut candidates);
        if candidates.is_empty() {
            self.scratch = candidates;
            return None;
        }
        let ai = self.mission.is_some() && self.players.get(owner as usize).is_some_and(|p| p.ai);
        let shoot_all = self.players.get(owner as usize).is_some_and(|p| p.shoot_all);
        // (Nothing nearer than its minimum range, measured as `Sim::too_near` does: none for most.)
        let near = w.min_range.0.max(0) as i128;
        let mut best: Option<(bool, bool, bool, i128, UnitId)> = None;
        for &slot in &candidates {
            let Some(o) = self.units.get(slot as usize).and_then(|u| u.as_ref()) else { continue };
            // TA measures range horizontally to the target's edge (first: most of those in
            // the cells round it are out of range).
            let ot = self.types.get(o.type_id);
            let d = (o.pos - pos).xz().length_sq_raw();
            let r = (reach + ot.radius).0 as i128;
            if d > r * r || d < near * near || o.dead || o.carried_by.is_some() || !self.is_enemy(owner, o.owner) || self.no_auto_target.contains(&o.type_id) || skip == Some(o.id) || ai && self.ai_ignores(o.id) {
                continue;
            }
            let bad = !shoot_all && ot.category_mask.intersects(&bad_mask);
            let key = (bad, !(ai && self.is_priority_target(o.id)), attacker != Some(o.id), d, o.id);
            // Eligibility is read-only: a candidate that cannot beat the current winner
            // needs no visibility, submersion or ballistic checks.
            if best.is_some_and(|b| key >= b) { continue; }
            if arc.is_some_and(|(a, from, heading)| !a.holds(wrap_angle(heading_of(o.pos - from) - heading))) { continue; }
            let seen = self.seen_by(o, owner);
            if seen == crate::vision::Seen::Hidden || seen == crate::vision::Seen::Radar && !radar_guided { continue; }
            // (What it hits, only torpedoes and depth charges under the water.)
            if !self.can_engage(w, o) || only.is_some_and(|m| !ot.category_mask.intersects(&m)) {
                continue;
            }
            // A shell must also carry that far (to the target's middle).
            if w.trajectory != Trajectory::Ballistic || self.shell_carries(w, o.pos - pos, hit_sphere(o, self).0.y - gun_y) {
                best = Some(key);
            }
        }
        self.scratch = candidates;
        best.map(|(.., t)| Target::Unit(t))
    }

    /// Point weapons aim from: the `AimFrom*` piece, else the unit's centre.
    fn aim_from_point(&mut self, id: UnitId, slot: usize) -> FxVec3 {
        // Scripts return a fixed piece here; cache it per unit type and weapon slot.
        let type_id = self.unit(id).map_or(0, |u| u.type_id);
        let piece = match self.aim_from_cache.get(&(type_id, slot as u8)) {
            Some(&p) => p,
            None => {
                let aim_from = weapon_function(self.types.get(type_id), WeaponFunction::AimFrom, slot);
                let p = self.call_script(id, aim_from, &[0]).and_then(|p| p.first().copied());
                self.aim_from_cache.insert((type_id, slot as u8), p);
                p
            }
        };
        let u = self.unit(id).unwrap();
        let t = self.types.get(u.type_id);
        piece
            .and_then(|p| {
                let cob = u.cob.as_ref()?;
                let mp = cob.program.piece_map.get(usize::try_from(p).ok()?).copied().flatten()?;
                Some(piece_world_position(u, t, Some(cob), mp))
            })
            .unwrap_or(u.model_pos(t) + FxVec3::new(Fx::ZERO, t.model.height / 2, Fx::ZERO))
    }

    /// The model piece a unit's weapon in `slot` aims from, as its script answered the first
    /// time the weapon aimed (none before that). Perspective puts the eye by it.
    pub fn aim_from_piece(&self, u: &Unit, slot: usize) -> Option<usize> {
        let p = (*self.aim_from_cache.get(&(u.type_id, slot as u8))?)?;
        let cob = u.cob.as_ref()?;
        cob.program.piece_map.get(usize::try_from(p).ok()?).copied().flatten()
    }

    /// Whether a weapon of `u`'s that can fire at `target` would send its shot there over the
    /// ground from where `u` stands, as automatic targeting looks at a shot before it fires
    /// ([`Sim::line_of_fire_clear`]): straight shots along their line, shells along their low arc
    /// (one with no arc that reaches is stopped), guided missiles and bombs always. A weapon that
    /// can fire at it hits its kind, in flight or on the ground (an interceptor, which fires at
    /// nothing but missiles in flight, neither), reaches it, under the water or not, and may take
    /// it on at all ([`Sim::only_allows`]: one naming its only targets, none but those, never a
    /// place): another's clear way leaves the shot of one that can fire as the ground has it. At a
    /// projectile none (an interceptor's alone). Range, fire arcs and reloads aside: the question
    /// is the ground's. For computer players: an attack order is fired at whatever the ground, as
    /// in TA, so they may ask before they give one. Read alone: a weapon aims from the piece its
    /// script named the first time it aimed, else from the middle of the model, as
    /// [`Sim::aim_from_point`] does without one.
    pub fn clear_shot(&self, u: &Unit, target: Target) -> bool {
        if u.dead || matches!(target, Target::Projectile(_)) {
            return false;
        }
        let t = self.types.get(u.type_id);
        let flying = matches!(target, Target::Unit(id) if self.unit(id).is_some_and(|tu| self.airborne(tu)));
        u.weapon_slots(t).iter().enumerate().any(|(slot, weapon)| {
            let Some(w) = weapon.map(|id| self.weapon_types.get(id)) else { return false };
            // (`hits_air` and `hits_ground` are both false for an interceptor.)
            if !(if flying { w.hits_air } else { w.hits_ground })
                || !self.weapon_can_fire_from(u, w)
                || !self.weapon_reaches(w, target)
                || !self.only_allows(t, slot, w, target)
            {
                return false;
            }
            let Some(tp) = self.weapon_target_point(w, target) else { return false };
            let from = self
                .aim_from_piece(u, slot)
                .and_then(|piece| Some(piece_world_position(u, t, Some(u.cob.as_ref()?), piece)))
                .unwrap_or(u.model_pos(t) + FxVec3::new(Fx::ZERO, t.model.height / 2, Fx::ZERO));
            self.launch_pitch(w, tp - from).is_some_and(|pitch| self.line_of_fire_clear(from, tp, w, pitch))
        })
    }

    /// Whether the ground, and the rock standing on it ([`crate::spires`]), lets a shot from `from`
    /// reach `tp`: straight shots along the line, shells along their arc (guided missiles and bombs
    /// find their own way, but a missile that sets off level flies into the rock before its target).
    /// Checked every 16 px short of the last 24 (the target may stand on a slope).
    fn line_of_fire_clear(&self, from: FxVec3, tp: FxVec3, w: &WeaponType, pitch: i32) -> bool {
        let to = tp - from;
        let dist = to.length_xz();
        let (step, margin) = (Fx::from_int(16), Fx::from_int(24));
        if dist <= step + margin {
            return true;
        }
        let (sn, cs) = (crate::fixed::sin(pitch), crate::fixed::cos(pitch));
        // Height of the shot once it has gone `s` across.
        let height = |s: Fx| match w.trajectory {
            Trajectory::Straight => Some(from.y + to.y * (s / dist)),
            // y = y0 + s tan θ − g s² / (2 v² cos² θ)
            Trajectory::Ballistic if cs > Fx::from_ratio(1, 20) && w.velocity > Fx::ZERO => {
                Some(from.y + s * sn / cs - self.gravity * s * s / (Fx::from_int(2) * w.velocity * w.velocity * cs * cs))
            }
            _ => None,
        };
        let within = self.spires.around(&self.features, from);
        let rock = |a: FxVec3, b: FxVec3| w.meets_rock() && self.spires.entry(&self.features, a, b, within).is_some();
        if w.trajectory == Trajectory::Guided && !w.vlaunch && w.loft.is_zero() {
            return !rock(from + to.scale(step / dist), from + to.scale((dist - margin) / dist));
        }
        let mut s = step;
        let mut before = None;
        while s < dist - margin {
            let Some(y) = height(s) else { return true };
            let f = s / dist;
            let at = FxVec3::new(from.x + to.x * f, y, from.z + to.z * f);
            if rock(before.unwrap_or(at), at) {
                return false;
            }
            before = Some(at);
            if self.world.height_at(from.x + to.x * f, from.z + to.z * f) > y + Fx::from_int(2) {
                return false;
            }
            s += step;
        }
        true
    }

    /// Whether a shot of `w` at `target` is clear of the shooter's side ([`Sim::friend_in_the_way`]),
    /// looked at again every [`FRIEND_CHECK_TICKS`].
    #[allow(clippy::too_many_arguments)]
    fn clear_of_friends(&mut self, id: UnitId, slot: usize, owner: u8, from: FxVec3, tp: FxVec3, w: &WeaponType, pitch: i32, target: Target) -> bool {
        let tick = self.tick;
        if let Some((_, _, clear)) = self.unit(id).and_then(|u| u.weapons[slot].friend_check).filter(|&(t, until, _)| t == target && tick < until) {
            return clear;
        }
        let clear = !self.friend_in_the_way(id, owner, from, tp, w, pitch, target);
        if let Some(u) = self.unit_mut(id) {
            u.weapons[slot].friend_check = Some((target, tick + FRIEND_CHECK_TICKS, clear));
        }
        clear
    }

    /// Whether a shot of `w` from `from` at `tp` would hurt one of `owner`'s side: a friend
    /// (not the shooter or the target, nor a plane in flight) in the way of a straight shot or a
    /// missile, or under the low parts of a shell's arc (high over the ground it passes over
    /// everything), or within half a big blast's width of where it comes down. Bombs, dropped
    /// from above, only by their blast. Only the grid's cells with a friend in them are looked
    /// at.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn friend_in_the_way(&self, id: UnitId, owner: u8, from: FxVec3, tp: FxVec3, w: &WeaponType, pitch: i32, target: Target) -> bool {
        let friends = (0..self.players.len() as u8).filter(|&p| self.allied(owner, p)).fold(0u64, |m, p| m | player_bit(p));
        let target_id = if let Target::Unit(t) = target { Some(t) } else { None };
        let pad = Fx::from_int(FRIEND_PAD);
        let blast = (w.aoe_radius >= Fx::from_int(FRIEND_BLAST)).then(|| w.aoe_radius / 2);
        let to = tp - from;
        let dist = to.length_xz();
        // (A shot that passes through friends hurts them only by its blast.)
        let path = w.trajectory != Trajectory::Dropped && dist > Fx::from_int(16) && !w.passes_friends();
        // (A missile launched upright turns towards its target from the top of its climb, over
        // what stands round its launcher.)
        let from = if w.vlaunch { FxVec3::new(from.x, from.y + w.climb(), from.z) } else { from };
        let to = tp - from;
        let (sn, cs) = (crate::fixed::sin(pitch), crate::fixed::cos(pitch));
        let ballistic = w.trajectory == Trajectory::Ballistic && cs > Fx::from_ratio(1, 20) && w.velocity > Fx::ZERO;
        // A shell's height once it has gone `s` across.
        let shell = |s: Fx| from.y + s * sn / cs - self.gravity * s * s / (Fx::from_int(2) * w.velocity * w.velocity * cs * cs);
        let mut cells: Vec<usize> = Vec::new();
        if let Some(r) = blast {
            self.grid.cells_near(tp, r + pad, &mut cells);
        }
        if path {
            let step = Fx::from_int(32);
            let mut s = Fx::ZERO;
            while s <= dist {
                let p = from + to.scale(s / dist);
                // (Where a shell is high over the ground, nothing below is in its way.)
                if !ballistic || shell(s) - self.world.height_at(p.x, p.z) <= Fx::from_int(FRIEND_TOP) {
                    self.grid.cells_near(p, pad, &mut cells);
                }
                s += step;
            }
        }
        cells.sort_unstable();
        cells.dedup();
        for &cell in &cells {
            if self.grid.owners[cell] & friends == 0 {
                continue;
            }
            for &slot in &self.grid.cells[cell] {
                let Some(u) = self.units.get(slot as usize).and_then(|u| u.as_ref()) else { continue };
                if u.dead || u.id == id || Some(u.id) == target_id || u.carried_by.is_some() || !self.allied(u.owner, owner) {
                    continue;
                }
                if !u.landed && self.types.get(u.type_id).locomotion == Locomotion::Air {
                    continue;
                }
                let (c, r) = hit_sphere(u, self);
                if blast.is_some_and(|b| c.distance(tp) <= b + r) {
                    return true;
                }
                if !path {
                    continue;
                }
                if ballistic {
                    // Under the arc: across the line between the two (not behind the shooter
                    // or past the target), within reach of it sideways, and the shell at its
                    // height there.
                    let rel = c - from;
                    let along = (rel.x * to.x + rel.z * to.z) / dist;
                    if along <= Fx::ZERO || along >= dist {
                        continue;
                    }
                    let side = (rel.x * to.z - rel.z * to.x).abs() / dist;
                    if side <= r && (shell(along) - c.y).abs() <= r {
                        return true;
                    }
                } else {
                    // On the line between the two (not beside the muzzle or past the target).
                    let len2 = to.dot(to);
                    if len2 <= Fx::ZERO {
                        continue;
                    }
                    let k = (c - from).dot(to) / len2;
                    if k <= Fx::ZERO || k >= Fx::ONE {
                        continue;
                    }
                    if (from + to.scale(k)).distance(c) <= r {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// How far across a weapon's shot carries to a point `dy` above where it leaves: its range,
    /// or less for a shell that gravity brings down first (v² / g on level ground: the
    /// Guardian's, Punisher's and the cruisers' and battleships' shells carry about 1,094 at
    /// TA's gravity of 112, their range is 1,200 to 1,300).
    pub(crate) fn weapon_reach(&self, w: &WeaponType, dy: Fx) -> Fx {
        if w.trajectory != Trajectory::Ballistic {
            return w.range;
        }
        // Farthest x with a solution: v⁴ − g (g x² + 2 dy v²) ≥ 0.
        let (v2, g) = (w.velocity * w.velocity, self.gravity.max(Fx::EPSILON));
        let r = v2 * v2 - Fx::from_int(2) * g * dy * v2;
        if r <= Fx::ZERO {
            return Fx::ZERO;
        }
        (r.sqrt() / g).min(w.range)
    }

    /// Whether a shell of `w` carries across `to` (its horizontal part) to a point `dy` above
    /// where it leaves: [`Sim::weapon_reach`] without the square root (target searches ask it
    /// of every candidate).
    fn shell_carries(&self, w: &WeaponType, to: FxVec3, dy: Fx) -> bool {
        let (v2, g) = (w.velocity * w.velocity, self.gravity.max(Fx::EPSILON));
        let d2 = to.x * to.x + to.z * to.z;
        g * g * d2 <= v2 * v2 - Fx::from_int(2) * g * dy * v2
    }

    /// Launch pitch (TA angle units, positive = up) to reach `to`, or None if out of reach.
    fn launch_pitch(&self, w: &WeaponType, to: FxVec3) -> Option<i32> {
        let dx = to.length_xz().max(Fx::ONE);
        let dy = to.y;
        match w.trajectory {
            Trajectory::Ballistic => {
                // Low-arc solution: tan θ = (v² - sqrt(v⁴ - g(g x² + 2 y v²))) / (g x).
                let v = w.velocity;
                let g = self.gravity;
                let v2 = v * v;
                let disc = v2 * v2 - g * (g * dx * dx + Fx::from_int(2) * dy * v2);
                if disc < Fx::ZERO {
                    return None;
                }
                let tan = (v2 - disc.sqrt()) / (g * dx);
                Some(atan2(tan, Fx::ONE))
            }
            Trajectory::Dropped => Some(0),
            // (A missile that flies in an arc leaves at the point over its target it steers for:
            // `projectiles::lofted_aim`.)
            Trajectory::Guided if w.loft > Fx::ZERO => Some(atan2(dy + dx * w.loft, dx)),
            _ => Some(atan2(dy, dx)),
        }
    }

    /// What a shot is sent at, and the point it makes for: as aimed, but a missile that strikes a
    /// place ([`WeaponType::strikes_a_place`]: TA's nukes and its rockets launched upright, none
    /// of which says `tracks`) aimed at a unit is sent at the ground under it now (the sea's
    /// surface over water), and goes there wherever the unit goes after; at one in flight, to
    /// where it is in the air now (sent at the ground under it, the missile came down far below
    /// it).
    fn launch_target(&self, w: &WeaponType, target: Target, tp: FxVec3) -> (Target, FxVec3) {
        match target {
            Target::Unit(id) if w.strikes_a_place() => {
                let flying = self.unit(id).is_some_and(|u| self.airborne(u));
                let place = if flying { tp } else { FxVec3::new(tp.x, self.world.height_at(tp.x, tp.z).max(self.world.sea_level), tp.z) };
                (Target::Ground(place), place)
            }
            _ => (target, tp),
        }
    }

    /// Fires weapon `slot` of unit `id` at `target` (`tp`): whether the shot went (none, for want
    /// of its price, a stockpiled missile or a projectile to intercept).
    fn fire(&mut self, id: UnitId, slot: usize, w: &WeaponType, target: Target, tp: FxVec3, pitch: i32) -> bool {
        let Some(owner) = self.unit(id).map(|u| u.owner) else { return false };
        if w.def.interceptor && !matches!(target, Target::Projectile(pid) if self.projectiles.iter().any(|p| p.id == pid && !p.dead && self.is_enemy(owner, p.owner_player) && w.def.intercepts(&self.weapon_types.get(p.weapon).def))) {
            return false;
        }
        let (target, tp) = self.launch_target(w, target, tp);
        if w.def.stockpile {
            // Stockpiled missiles were paid for while being built.
            let Some(u) = self.unit_mut(id) else { return false };
            if u.stockpile == 0 {
                return false;
            }
            u.stockpile -= 1;
        } else {
            // Shot costs (the D-gun uses energy).
            let energy = self.shot_energy(id, w);
            let e = &mut self.players[owner as usize].economy;
            if e.energy < energy || e.metal < w.metal_per_shot {
                // Waiting for its price, it tries again every tick: it asks for it at the pace its
                // reload would fire it (the use shown, `Economy::metal_wanted`).
                let reload = i64::from(w.reload_ticks.max(1));
                e.tick_energy_wanted += energy / reload;
                e.tick_metal_wanted += w.metal_per_shot / reload;
                return false;
            }
            e.energy -= energy;
            e.metal -= w.metal_per_shot;
            e.tick_energy_out += energy;
            e.tick_metal_out += w.metal_per_shot;
            e.tick_energy_wanted += energy;
            e.tick_metal_wanted += w.metal_per_shot;
        }
        let (query, fire) = match self.unit(id) {
            Some(u) => {
                let t = self.types.get(u.type_id);
                (weapon_function(t, WeaponFunction::Query, slot), weapon_function(t, WeaponFunction::Fire, slot))
            }
            None => return false,
        };
        let muzzle_piece = self.call_script(id, query, &[0]).and_then(|p| p.first().copied());
        // The shot leaves from where the piece the query named is once the fire function has run
        // as far as its first wait (its flash shown, its barrel kicked back): tried on a copy of
        // the script, which changes nothing, the fire function itself starting as ever. Scripts
        // move that piece as they fire: TA: Escalation's C.O.R.E. sends its eighteen launch points
        // far off as it aims and brings the one firing back to its pod as it fires (read before,
        // its rockets left from 25,000 px away, off the map, and only their launch flashes were
        // seen). (Asked first, the query names the barrel the fire function flashes: TA's Hammer
        // alternates its two.)
        let fired = self.trial_script(id, fire, &[]);
        self.start_script(id, fire, &[]);
        // The recoil rocks the hull away from the shot, in the unit's own frame (TA's
        // RockUnit: tilts about the x and z axes, 500 at most).
        if let Some(u) = self.unit(id)
            && self.types.get(u.type_id).callins.rock_unit
        {
            let away = wrap_angle(heading_of(tp - u.pos) - u.heading + 32768);
            let rock = [(cos(away) * 500).to_int() as i32, (sin(away) * 500).to_int() as i32];
            self.start_script(id, "RockUnit", &rock);
        }
        let Some(u) = self.unit(id) else { return false };
        let t = self.types.get(u.type_id);
        let cob = fired.as_ref().or(u.cob.as_ref());
        // (The model piece goes out with the shot's event too, for display only: see
        // `SimEvent::WeaponFired`.)
        let muzzle_model_piece = muzzle_piece.and_then(|p| cob?.program.piece_map.get(usize::try_from(p).ok()?).copied().flatten());
        let muzzle = muzzle_model_piece.map(|mp| piece_world_position(u, t, cob, mp)).unwrap_or(u.model_pos(t) + FxVec3::new(Fx::ZERO, t.model.height / 2, Fx::ZERO));
        // A piece its unit gives a way out of (`[LAUNCHDIRECTIONS]`: Supreme Commander's missiles
        // off their tilted rails, torpedoes out of the tubes in a hull's side) sends the shot along
        // that way, turned as the fire function left the piece and as the unit stands, not at its
        // target: one that steers comes round onto its target from there (a bomb drops as ever). A
        // torpedo takes it from a unit in the water alone: from one on land (a walker the Supreme
        // Commander factions fire theirs from the sea bed alone) it sets off at its target, to
        // fall into the water on its way, as ever.
        let launch = muzzle_model_piece
            .filter(|_| w.trajectory != Trajectory::Dropped && (!w.torpedo || self.in_water(u)))
            .and_then(|mp| Some(piece_world_turn(u, t, cob, mp, t.launch_direction(mp)?)));
        let (unit_heading, unit_speed) = (u.heading, u.speed);
        // Re-solve the launch angle from the actual muzzle (the aim-from piece differs). A torpedo
        // fired under the water sets off for its target's depth (`projectiles::torpedo_aim`).
        // (Driven, it goes as it was aimed: at the place on the sight, or at what the sight is on
        // past its range.)
        let over = u.direct_control().filter(|_| !w.torpedo && matches!(target, Target::Ground(_))).and_then(|control| {
            let input = control.input;
            let direction = rotate_y(rotate_x(FxVec3::new(Fx::ZERO, Fx::ZERO, Fx::ONE), -input.pitch), input.heading);
            self.sight_point(id, eye_line(u, &input, muzzle), direction, input.heading, w, self.driven_reach(t, w)).1
        });
        let pitch = if let Some(way) = launch {
            atan2(way.y, way.length_xz())
        } else if w.torpedo && u.direct_control().is_some_and(|control| control.input.pitch == pitch) && matches!(target, Target::Ground(_)) {
            // (Straight on where the sight points, at no place on it.)
            pitch
        } else if w.torpedo && muzzle.y < self.world.sea_level {
            let to = projectiles::torpedo_aim(tp - muzzle);
            atan2(to.y, to.length_xz().max(Fx::ONE))
        } else {
            self.sight_pitch(w, muzzle, tp, over).unwrap_or(pitch)
        };

        // Direction: heading to the target plus accuracy error; launch pitch as solved.
        // Veterans aim better (up to 60% less scatter).
        let vet = self.unit(id).map_or(Fx::ZERO, |u| u.veterancy());
        let quicker = self.unit(id).and_then(|u| u.adjacency_factor(ta_data::AdjacencyAffect::ReloadTime));
        let spread = ((Fx::from_int(w.spread as i64 / 4) * (Fx::ONE - vet * 6 / 10)).to_int()) as i32;
        let err_h = if spread > 0 { self.rng.range_i32(-spread, spread) } else { 0 };
        let err_p = if spread > 0 { self.rng.range_i32(-spread / 2, spread / 2) } else { 0 };
        // (A way out straight up has no heading of its own: it takes its target's.)
        let heading = match launch {
            Some(way) if !way.x.is_zero() || !way.z.is_zero() => heading_of(way),
            _ => heading_of(over.unwrap_or(tp) - muzzle),
        } + err_h;
        let dir = match w.trajectory {
            Trajectory::Dropped => FxVec3::ZERO,
            _ => rotate_y(rotate_x(FxVec3::new(Fx::ZERO, Fx::ZERO, Fx::ONE), -(pitch + err_p)), heading),
        };
        let speed = if w.trajectory == Trajectory::Guided && w.start_velocity > Fx::ZERO { w.start_velocity } else { w.velocity };
        let mut vel = dir.scale(speed);
        if w.vlaunch {
            // Straight up out of its tube at its start speed, none for most: it gathers speed as
            // it climbs (`weaponacceleration`). At full speed through the whole climb a Merl's
            // rocket rose 2,000 px, out of sight, and came down short of its target as its fuel
            // ran out; a nuke climbed 1,750 px, an anti-nuke 3,200. A negative start sends it
            // straight down (TA: Escalation's bombers drop their pulse bombs so).
            let rise = if w.acceleration > Fx::ZERO || !w.start_velocity.is_zero() { w.start_velocity } else { speed };
            vel = match launch {
                // Along its way out instead, as it climbs (`projectiles.rs`): leaving at rest it
                // would have no way, so it leaves at its first tick's speed.
                Some(_) => dir.scale(if rise.is_zero() { w.speed_after(Fx::ZERO) } else { rise }),
                None => FxVec3::new(Fx::ZERO, rise, Fx::ZERO),
            };
        }
        if w.trajectory == Trajectory::Dropped {
            // Bombs inherit the aircraft's horizontal velocity.
            vel = heading_vector(unit_heading).scale(unit_speed);
        }
        // (Fired by hand, no farther than its unit holds it to: `Sim::driven_reach`.)
        let ttl = if w.ends_at_range() {
            // (Its range, measured across the map as any weapon's is: aimed down at the ground it
            // runs along, it is as long on its way as that takes.)
            let across = vel.length_xz().max(Fx::from_ratio(1, 16));
            w.flight_ticks.min((w.range / across + Fx::from_ratio(1, 2)).to_int().max(1) as u32)
        } else { match self.unit(id).filter(|u| u.direct_control().is_some()).and_then(|u| self.driven_reach(self.types.get(u.type_id), w)) {
            Some(reach) => w.flight_ticks.min((reach / w.velocity.max(Fx::EPSILON)).to_int().max(0) as u32 + 1),
            None => w.flight_ticks,
        } };
        let pid = self.next_projectile_id;
        self.next_projectile_id = self.next_projectile_id.wrapping_add(1);
        self.projectiles.push(Projectile {
            id: pid,
            weapon: w.id,
            owner: id,
            owner_player: owner,
            pos: muzzle,
            prev_pos: muzzle,
            vel,
            target: Some(target),
            target_pos: tp,
            age: 0,
            ttl,
            hits: Vec::new(),
            dead: false,
            own_way: launch.is_some(),
            within: self.spires.around(&self.features, muzzle),
            by_hand: self.unit(id).is_some_and(|u| u.direct_control().is_some()),
        });
        // (Whether it is its burst's first shot: for the sound a burst plays once. Read, never
        // changed: display only.)
        let burst_start = self.unit(id).is_none_or(|u| u.weapons[slot].burst_left == 0);
        self.events.push(SimEvent::WeaponFired { unit: id, weapon: w.id, pos: muzzle, target: tp, burst_start, piece: muzzle_model_piece, projectile: pid });
        // A stun that goes off round its unit as it fires (`paralyzeonfire`: the Chrono Dampener).
        if w.stun.is_some_and(|s| s.on_fire)
            && let Some(at) = self.unit(id).map(|u| u.pos)
        {
            self.stun_round(w, at, id, Some(owner), None);
        }
        // Firing gives a cloaked unit away for a moment.
        let tick = self.tick;
        if let Some(u) = self.unit_mut(id) && u.cloak_on {
            u.decloak_until = tick + 45;
        }
        if let Some(u) = self.unit_mut(id) {
            let ws = &mut u.weapons[slot];
            if ws.burst_left == 0 {
                ws.burst_left = w.burst.saturating_sub(1);
                // Stockpile reload is the missile's build time; launches only need the
                // silo to cycle.
                let reload = if w.def.stockpile { w.reload_ticks.min(90) } else { w.reload_ticks };
                // Veterans reload up to 30% faster; a building beside one that quickens its reload
                // (adjacency) faster still.
                let reload = crate::sim::adjacency::scaled(Fx::from_int(reload as i64), quicker);
                ws.reload = (reload * (Fx::ONE - vet * 3 / 10)).to_int().max(1) as u32;
            } else {
                ws.burst_left -= 1;
            }
            ws.burst_timer = w.burst_ticks;
            // Its burst done, the weapon fires again only once its script has aimed it anew and
            // said yes, as TA's engine has it (a burst's shots go on one aim): its answer before
            // this shot counts no more. A script that holds that answer back until it has
            // reloaded times the weapon so: TA: Escalation's missile trucks, whose missiles reload
            // in an eighth of a second, "script timed" to two, fired them every few ticks.
            if ws.burst_left == 0 {
                ws.aimed = false;
                ws.aim_yes = None;
                ws.aim_asked = false;
            }
        }
        true
    }

    /// Area damage at `pos`. `direct` takes full damage. Only torpedoes and depth charges
    /// reach what is under the water; `spare_flyers` (a plane's death blast in the air) leaves
    /// aircraft in flight alone, and `spare_side` (flames) the units of that player and its
    /// allies.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn explode(&mut self, w: &WeaponType, pos: FxVec3, source: UnitId, direct: Option<UnitId>, water: bool, spare_flyers: bool, spare_side: Option<u8>) {
        let player = self.unit(source).map(|u| u.owner);
        self.explode_at(w, pos, source, player, direct, water, spare_flyers, spare_side, Fx::ZERO);
    }

    /// [`Sim::explode`], `when` (0 to 1) through the tick: where a projectile met what it hit.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn explode_at(&mut self, w: &WeaponType, pos: FxVec3, source: UnitId, source_player: Option<u8>, direct: Option<UnitId>, water: bool, spare_flyers: bool, spare_side: Option<u8>, when: Fx) {
        self.blast(w, pos, source, source_player, direct, water, spare_flyers, spare_side, when, None);
    }

    /// [`Sim::explode_at`], of a shot that burst on `struck`'s dome (a shield's bubble, which takes
    /// its whole damage: `sim/shield.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blast(&mut self, w: &WeaponType, pos: FxVec3, source: UnitId, source_player: Option<u8>, direct: Option<UnitId>, water: bool, spare_flyers: bool, spare_side: Option<u8>, when: Fx, struck: Option<UnitId>) {
        self.blast_excluding(w, pos, source, source_player, direct, water, spare_flyers, spare_side, when, struck, &[], false);
    }

    /// [`Sim::blast`], skipping units in `skip` (already hit by a `no_explode` sweep) and optionally
    /// the shooter `source` itself.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blast_excluding(&mut self, w: &WeaponType, pos: FxVec3, source: UnitId, source_player: Option<u8>, direct: Option<UnitId>, water: bool, spare_flyers: bool, spare_side: Option<u8>, when: Fx, struck: Option<UnitId>, skip: &[UnitId], skip_owner: bool) {
        self.events.push(SimEvent::Explosion { weapon: w.id, pos, water, when, player: source_player, death_of: None });
        let r = w.aoe_radius;
        // (The shields' domes it meets from outside take it, and spare what is under them:
        // `sim/shield.rs`. None in a game without shields.)
        let cover = self.blast_on_bubbles(w, pos, r, source, source_player, struck);
        let mut near = std::mem::take(&mut self.scratch);
        self.grid.query_hits(pos, r, &self.types, &mut near);
        let mut victims: Vec<(UnitId, Fx)> = Vec::new();
        for &slot in &near {
            let Some(u) = self.units.get(slot as usize).and_then(|u| u.as_ref()) else { continue };
            // (Its own unit, of a weapon that spares it: `noselfdamage`.)
            if u.dead || u.carried_by.is_some()
                || ((skip_owner || w.def.no_self_damage) && u.id == source)
                || skip.contains(&u.id)
                || !w.water && self.submerged(u)
                || spare_flyers && !u.landed && self.types.get(u.type_id).locomotion == Locomotion::Air
                || spare_side.is_some_and(|p| self.allied(u.owner, p))
                || source_player.is_some_and(|p| self.ceasefire_spares_side(p, u.owner))
            {
                continue;
            }
            let base = w.damage_to(u.type_id);
            if Some(u.id) == direct {
                victims.push((u.id, base));
                continue;
            }
            let (c, ur) = hit_sphere(u, self);
            let d = (c.distance(pos) - ur).max(Fx::ZERO);
            if d >= r {
                continue;
            }
            // Spring/TA falloff: (r - d) / (r - d · edge).
            let m = ((r - d) / (r - d * w.edge_effectiveness).max(Fx::EPSILON)).clamp(Fx::ZERO, Fx::ONE);
            match &cover {
                // (Under a dome it met: what the dome let through.)
                Some(cover) => {
                    let through = cover.through(c);
                    if through > Fx::ZERO {
                        victims.push((u.id, base * m * through));
                    }
                }
                None => victims.push((u.id, base * m)),
            }
        }
        self.scratch = near;
        // (Its unit is used up by the first of them that hits an enemy, `diesonhit`: `combat/takeover.rs`.)
        let spent = w.def.dies_on_hit && self.hits_an_enemy(source_player, &victims);
        if w.paralyzer {
            for (id, amount) in victims {
                self.paralyze_unit(id, amount, source, Some(w.id));
            }
            if spent {
                self.used_up(source);
            }
            return;
        }
        for (id, dmg) in victims {
            let dir = self.unit(id).map(|u| u.pos - pos).unwrap_or(FxVec3::ZERO);
            self.damage_unit(id, dmg, source, dir, Some(Hit { weapon: w.id, player: source_player }));
        }
        if spent {
            self.used_up(source);
        }
        // Scorch/knock over trees and other destructible features.
        self.damage_features(pos, r, w.default_damage, w.def.fire_starter);
        // TA Reborn's stun where the shot goes off (`paralyzetime`: none of TA's weapons).
        if w.stun.is_some_and(|s| !s.on_fire) {
            self.stun_round(w, pos, source, source_player, direct);
        }
    }

    /// Paralyzer (EMP) hits stun instead of damaging. TA's damage figure is the stun time
    /// at 60 per second (the Spider's 900 is "15 seconds of paralysis"); a hit extends the
    /// stun to at least its own length, never past a minute. Aircraft and
    /// `ImmuneToParalyzer` units shrug it off.
    pub(crate) fn paralyze_unit(&mut self, id: UnitId, amount: Fx, source: UnitId, weapon: Option<usize>) {
        // (Not an enemy's in a ceasefire.)
        if self.ceasefire_spares(source, id) {
            return;
        }
        let ticks = (amount * TICKS_PER_SECOND / 60).to_int().max(0) as u64;
        if ticks == 0 {
            return;
        }
        let tick = self.tick;
        let Some(u) = self.unit(id) else { return };
        let t = self.types.get(u.type_id);
        if u.dead || t.def.immune_to_paralyzer || t.locomotion == Locomotion::Air {
            return;
        }
        if let Some(u) = self.unit_mut(id) {
            u.paralyzed_until = u.paralyzed_until.max(tick + ticks).min(tick + 60 * TICKS_PER_SECOND as u64);
            u.last_attacker = Some(source);
            u.last_hit_tick = tick;
            u.last_weapon = weapon;
        }
    }

    /// `hit`: the weapon that did it, if one did (its victim's computer player is told), and whose.
    pub(crate) fn damage_unit(&mut self, id: UnitId, damage: Fx, source: UnitId, dir: FxVec3, hit: Option<Hit>) {
        if damage <= Fx::ZERO {
            return;
        }
        // Cheats: double or half damage, god mode; then the Commanders' perks; then the
        // mutators (a ceasefire: no harm to an enemy at all; how tough units are).
        let damage = self.cheat_damage(damage, source, id, self.unit(id).map_or(0, |u| u.owner));
        let damage = self.perk_damage(damage, source, id);
        if self.ceasefire_spares(source, id) {
            return;
        }
        let damage = self.mutator_damage(damage);
        let types = self.types.clone();
        let source_owner = self.unit(source).map(|s| s.owner);
        let tick = self.tick;
        let Some(u) = self.unit_mut(id) else { return };
        if u.dead {
            return;
        }
        let (owner, pos) = (u.owner, u.pos);
        let t = types.get(u.type_id);
        // (Its armour and its veterancy spare it a part.)
        let dmg = u.spared(t, damage);
        // (A personal shield up takes it first, but for the unit's own blast: `sim/shield.rs`.)
        let (dmg, shielded) = if source == id { (dmg, None) } else { crate::sim::shield::absorb(u, t, dmg, tick) };
        u.health -= dmg;
        u.last_attacker = Some(source);
        u.last_hit_tick = tick;
        u.last_damage = dmg;
        u.last_weapon = hit.map(|h| h.weapon);
        // HitByWeapon(x, z) as RockUnit's: 500 × the direction the hit pushes the unit, in its
        // own frame (x from its z component, z from its x). The scripts jolt their hull by
        // that many angle units (about 3°); read as angles of up to 45°, hits tipped tanks
        // half over.
        let local = rotate_y(dir, -u.heading);
        let flat = local.length_xz();
        let (ax, az) = if flat > Fx::ZERO { (((local.z * 500) / flat).to_int() as i32, ((local.x * 500) / flat).to_int() as i32) } else { (0, 0) };
        let fatal = u.health <= Fx::ZERO;
        // (A weapon that takes over what it would destroy leaves it standing: `combat/takeover.rs`.)
        let taken = fatal && self.taken_over(id, hit, source);
        if fatal && !taken && let Some(u) = self.unit_mut(id) {
            u.dead = true;
            u.killer = Some(source);
        }
        if let Some((taken, collapsed)) = shielded {
            self.events.push(SimEvent::ShieldHit { unit: id, pos, damage: taken });
            if collapsed {
                self.events.push(SimEvent::ShieldChanged { unit: id, up: false, collapsed: true });
            }
        }
        // Tell the owner, now and then, that the enemy is shooting at them.
        if source_owner.is_none_or(|s| self.is_enemy(s, owner)) {
            self.alert(owner, id, pos);
        }
        self.start_script(id, "HitByWeapon", &[ax, az]);
        if taken {
            return;
        }
        // Return fire at an enemy when allowed: only with real, automatic, non-interceptor weapons
        // that can hit the attacker (a bad target too, as docs/ARCHITECTURE.md has it) (a target on
        // an empty slot would never clear, leaving the unit forever "busy"; damaged aircraft then
        // never landed), and only once finished (an unfinished tower's weapons never look at a
        // target, which it kept for good). A weapon takes it on when free, or from a target of its
        // own choosing that can't fight back, the attacker in reach (a Commander burnt by two Pyros
        // used to finish off the solar collector it had picked first).
        let Some(attacker) = self.unit(source).filter(|a| !a.dead && self.is_enemy(a.owner, owner)) else { return };
        let (apos, at) = (attacker.pos, self.types.get(attacker.type_id));
        let Some(u) = self.unit(id).filter(|u| !u.dead) else { return };
        let ordered = match u.orders.front() {
            Some(Order::Attack(tg) | Order::ManualFire(tg)) => Some(*tg),
            _ => None,
        };
        let harmless = |tg: Target| match tg {
            Target::Unit(tid) => ordered != Some(tg) && self.unit(tid).is_none_or(|tu| !tu.armed(self.types.get(tu.type_id))),
            _ => false,
        };
        let own = *u.weapon_slots(t);
        let slots: Vec<usize> = (0..MAX_WEAPONS)
            .filter(|&s| {
                own[s].is_some_and(|w| {
                    let w = self.weapon_types.get(w);
                    !w.command_fire && !w.def.stockpile && !w.def.interceptor && self.weapon_can_fire_from(u, w) && self.can_engage(w, attacker) && self.only_allows(t, s, w, Target::Unit(source)) && u.weapons[s].target.is_none_or(|tg| harmless(tg) && u.pos.within_xz(apos, w.range + at.radius))
                })
            })
            .collect();
        // (Those that can bear on it: `Sim::arc_allows`.)
        let weapons = self.weapon_types.clone();
        let slots: Vec<usize> = slots.into_iter().filter(|&s| own[s].is_some_and(|w| self.arc_allows(id, t, s, weapons.get(w), Target::Unit(source)))).collect();
        if let Some(u) = self.unit_mut(id) && u.fire_state >= 1 && source != id && u.is_complete() {
            for s in slots {
                u.retarget(s, Some(Target::Unit(source)));
            }
            // (Whether its side sees it or not: where the shot came from it knows, for a while after
            // each hit. `Sim::keeps_contact`.)
            for ws in u.weapons.iter_mut().filter(|ws| ws.target == Some(Target::Unit(source))) {
                ws.contact = CONTACT_TICKS;
            }
        }
    }

    /// Destroys a unit by its own hand, as it blows itself up or a weapon of its own uses it up: nobody's kill,
    /// and a blow as hard as they come. What spares it from others' blows (its armour closed, its veterancy, a
    /// perk, a battle of tougher units) does not spare it from this one: a closed Viper that blew itself up was
    /// dead only at the fourth blow, what closes to all damage (`DamageModifier=0`) never.
    pub(crate) fn destroy_itself(&mut self, id: UnitId) {
        let (types, tick) = (self.types.clone(), self.tick);
        let Some(u) = self.unit_mut(id).filter(|u| !u.dead) else { return };
        let blow = u.max_health(types.get(u.type_id)) * 2;
        u.health -= blow;
        (u.last_attacker, u.last_weapon, u.last_hit_tick, u.last_damage) = (Some(id), None, tick, blow);
        (u.dead, u.killer) = (true, Some(id));
    }

    /// Tells `player` that their unit `id` at `pos` is under attack, ten seconds at least after
    /// they were last told so of any.
    pub(crate) fn alert(&mut self, player: u8, id: UnitId, pos: FxVec3) {
        let tick = self.tick;
        if let Some(p) = self.players.get_mut(player as usize) && p.last_alert.is_none_or(|t| tick >= t + 30 * 10) {
            p.last_alert = Some(tick);
            self.events.push(SimEvent::UnderAttack { player, unit: id, pos });
        }
    }

    /// Resolves deaths: `Killed` script, wreckage, death explosion (which may kill more).
    pub(crate) fn process_deaths(&mut self) {
        let types = self.types.clone();
        let weapons = self.weapon_types.clone();
        let mut rounds = 0;
        let (mut dying, mut jobs) = (Vec::new(), Vec::new());
        // (What comes out of the destroyed, once every blast is over: `sim/spawns.rs`.)
        let mut coming_out = Vec::new();
        loop {
            // A look at every unit a round: who is dying; and where somebody is, who is building or
            // mending what (the builders of the dying stop). Nothing a death sets off starts or ends
            // a job but the stopping itself, so the jobs stand as they are found here.
            dying.clear();
            dying.extend(self.units.each().filter(|u| u.dead && !u.death_processed).map(|u| u.id));
            if dying.is_empty() || rounds > 8 {
                break;
            }
            rounds += 1;
            jobs.clear();
            jobs.extend(self.units.iter().flatten().filter_map(|u| u.build.map(|b| (b.target, u.id))));
            // By target; each target's builders still in slot order.
            jobs.sort_by_key(|&(target, _)| target);
            for &id in &dying {
                coming_out.extend(self.coming_out(id));
                let Some(u) = self.unit_mut(id) else { continue };
                u.death_processed = true;
                let type_id = u.type_id;
                let pos = u.pos;
                let heading = u.heading;
                let killer = u.killer;
                let last_damage = u.last_damage;
                let complete = u.is_complete();
                let self_destructed = u.self_destruct_manual;
                let t = types.get(type_id);
                // A plane shot down in the air: its blast is a ground unit's (TA gives aircraft
                // the same SMALL_UNITEX and BIG_UNITEX as tanks: shells, which never engage
                // aircraft) and spares the planes flying beside it (a fighter group's losses
                // used to chain through it). A flying bomb that goes off is meant for what flies as well.
                let in_flight = t.locomotion == Locomotion::Air && !u.landed;
                let spares_flyers = in_flight && !(t.def.kamikaze && self_destructed);
                // Experience: a kill is worth the victim's cost relative to the killer's.
                let value = |t: &crate::defs::UnitType| (t.cost_metal + t.cost_energy / 60).max(Fx::ONE);
                let victim_value = value(t);
                let victim_owner = self.unit(id).map_or(255, |u| u.owner);
                let killer_value = killer.and_then(|k| self.unit(k)).filter(|k| self.is_enemy(k.owner, victim_owner)).map(|k| value(types.get(k.type_id)));
                if let (Some(_), Some(owner)) = (killer_value, killer.and_then(|k| self.unit(k)).map(|k| k.owner)) && let Some(p) = self.players.get_mut(owner as usize) {
                    p.stats.kills += 1;
                }
                if let (Some(kv), Some(k)) = (killer_value, killer) {
                    let xp = self.perk_experience(k, (victim_value / kv).clamp(Fx::from_ratio(1, 10), Fx::from_int(3)));
                    if let Some(k) = self.unit_mut(k) {
                        k.kills += 1;
                        k.xp += xp;
                    }
                }
                // Killed(severity, corpsetype): scripts explode pieces and pick the wreck.
                // Severity is the killing blow as a percentage of max health, so units worn
                // down by small arms leave wrecks while huge explosions leave nothing.
                let most = self.unit(id).map_or(t.max_health, |u| u.max_health(t));
                let severity = ((last_damage * Fx::from_int(100)) / most.max(Fx::ONE)).to_int().clamp(0, 100) as i32;
                let corpse_type = self.call_script(id, "Killed", &[severity, 0]).and_then(|p| p.get(1).copied()).unwrap_or(1);
                // (A submarine sunk goes to the bottom whole, however hard the last hit: one torpedo
                // is over half its health, which its script answers with a heap it has not got, or
                // with nothing. One that blew itself up is gone, as its script says.)
                let sunk = t.cost_metal > Fx::ZERO && t.waterline > Fx::ZERO && !self_destructed && self.in_water_at(type_id, pos);
                let corpse_type = if sunk { 1 } else { corpse_type };
                if complete && self.leaves_remains(t) {
                    self.spawn_wreck(&t.def.corpse, corpse_type, pos, heading, id);
                }
                // Its blast, `ExplodeAs` (`SelfDestructAs` when it blew itself up) by name. A
                // name no archive has (the Leveler's MEDIUM_UNITEX, the moho metal makers'
                // BIG_BUILDINGEX) is no blast, as no name (walls) is: what TA keeps for none is
                // its weapon 0, NOWEAPON, of no damage (see docs/FORMATS.md). The client draws a
                // burst.
                let boom = match (complete, self_destructed) {
                    (false, _) => "",
                    (true, true) if !t.def.self_destruct_as.is_empty() => &t.def.self_destruct_as,
                    (true, _) => &t.def.explode_as,
                };
                if let Some(w) = weapons.by_name(boom) {
                    let at = self.events.len();
                    self.explode(w, pos + FxVec3::new(Fx::ZERO, Fx::from_int(4), Fx::ZERO), id, None, false, spares_flyers, None);
                    // (Whose death it is, for its own death sound: display only.)
                    if let Some(SimEvent::Explosion { death_of, .. }) = self.events.get_mut(at) {
                        *death_of = Some(t.id);
                    }
                } else {
                    self.events.push(SimEvent::UnitExploded { id, pos, big: t.footprint.0 * t.footprint.1 >= 9, type_id: t.id });
                }
                // Builders working on this unit stop; factories release it.
                self.stop_builders_of(id, &jobs);
                // A factory's units still leaving its yard are on their own now. The one it was
                // building goes with it, no kill of anyone's: next round, in pieces.
                let yard = self.unit_mut(id).map(|u| std::mem::take(&mut u.yard)).unwrap_or_default();
                for y in yard {
                    if let Some(yu) = self.unit_mut(y)
                        && yu.factory == Some(id)
                    {
                        yu.factory = None;
                        yu.roll_off = None;
                        if !yu.is_complete() && !yu.dead {
                            yu.dead = true;
                            yu.killer = None;
                            yu.last_damage = types.get(yu.type_id).max_health;
                        }
                    }
                }
            }
        }
        self.let_out(coming_out);
    }

    /// The unit being built or repaired died: its builders stop (`jobs`: (target, builder)
    /// by target). A mobile builder's build order ends with its nanoframe, as in TA (it would
    /// otherwise lay a fresh frame at once); factories keep their queue and start over.
    fn stop_builders_of(&mut self, target: UnitId, jobs: &[(UnitId, UnitId)]) {
        let from = jobs.partition_point(|&(t, _)| t < target);
        let builders = jobs[from..].iter().take_while(|&&(t, _)| t == target).map(|&(_, b)| b);
        for b in builders {
            let factory = self.unit(b).is_some_and(|u| self.types.get(u.type_id).is_factory);
            if let Some(u) = self.unit_mut(b) {
                u.build = None;
                if !factory && matches!(u.orders.front(), Some(Order::Build { .. })) {
                    u.orders.pop_front();
                }
            }
            self.start_script(b, "StopBuilding", &[]);
        }
    }

    /// Whether a unit of type `t` leaves its `Corpse` when it dies: not where it was built of no
    /// metal and its wreck would give some (a mod's metal maker). TA's own metal makers' wrecks
    /// give none, and its Scorpions' and Sea Serpents' remains energy alone: those stay.
    fn leaves_remains(&self, t: &crate::defs::UnitType) -> bool {
        t.cost_metal > Fx::ZERO || self.data.feature_id(&t.def.corpse).is_none_or(|f| self.data.features[f].metal <= 0.0)
    }

    /// Places the corpse feature of unit `of`, dead (`corpse_type` 1 = wreck, 2 = heap, 3 =
    /// nothing): a blocking one on the ground a building held, which it gives up to it. An aircraft
    /// destroyed past the map's edge leaves none: nothing on the ground could come to it.
    fn spawn_wreck(&mut self, corpse: &str, corpse_type: i32, pos: FxVec3, heading: i32, of: UnitId) {
        let (w, h) = self.world.size_px();
        if corpse.is_empty() || corpse_type >= 3 || pos.x < Fx::ZERO || pos.x > w || pos.z < Fx::ZERO || pos.z > h {
            return;
        }
        let Some(mut def_id) = self.data.feature_id(corpse) else { return };
        if corpse_type == 2 {
            match self.data.feature_id(&self.data.features[def_id].feature_dead) {
                Some(heap) => def_id = heap,
                None => return,
            }
        }
        let def = &self.data.features[def_id];
        let fp = (def.footprint_x, def.footprint_z);
        let blocking = def.blocking;
        let health = Fx::from_f64(def.damage.max(1.0));
        let anchor = World::pos_to_anchor(pos, fp);
        let origin = World::footprint_origin(anchor, fp);
        let slot = self.features.len() as u32;
        if blocking {
            // (A building's own ground is its wreck's: it gives it up first. A wreck takes no cell
            // of a live building's, `World::occupy`, so it took none of the building's own, and the
            // ground lay open under it once the building was gone. A live building's beside it
            // stay that building's.)
            if let Some((at, type_id)) = self.unit_mut(of).and_then(|u| u.occupied_origin.take().map(|at| (at, u.type_id))) {
                let footprint = self.types.get(type_id).footprint;
                self.world.release(Occupant::Unit(of.slot), at, footprint);
            }
            self.world.occupy(Occupant::Feature(slot), origin, fp, &[]);
        }
        let mut p = pos;
        p.y = self.world.height_at(p.x, p.z);
        let index = self.add_feature(Feature::new(def_id, origin, p, heading, health));
        self.wreck_remembers(index, of);
        self.events.push(SimEvent::FeatureCreated { index: slot as usize, wreck_of: Some(of) });
        // Units beside the dead that the wreck falls on are thrown clear of it (they stood in it
        // for good: the crowd's pushing can't move a unit out of an obstacle). A cell or two,
        // their orders untouched: in a big battle, sending each off it and back made thousands
        // of routes again.
        if blocking {
            let inside = |x: i32, z: i32| x >= origin.0 && z >= origin.1 && x < origin.0 + fp.0 as i32 && z < origin.1 + fp.1 as i32;
            for u in self.units_on_cells(origin, fp, inside) {
                self.throw_clear(u);
            }
        }
    }

    /// Applies explosion damage to destructible features: flammable ones (trees) may catch
    /// fire instead, with the weapon's `firestarter` percent chance; the others take the
    /// damage and, destroyed, leave their `featuredead` (a smudge, rubble).
    fn damage_features(&mut self, pos: FxVec3, r: Fx, damage: Fx, fire_starter: f64) {
        let r = r.max(Fx::from_int(12));
        let ignite = fire_starter.clamp(0.0, 100.0) as u32;
        // (In index order, as they were once all looked at: the chances of catching fire are
        // drawn in that order. What a destroyed one leaves is not hit by the same blast.)
        let mut near = Vec::new();
        self.feature_grid.near(pos, r + Fx::from_int(8), &mut near);
        // (A city's building is hit wherever its walls are, not at its middle alone.)
        let buildings = self.spires.buildings(&self.features, pos, pos, r + Fx::from_int(8));
        for i in near {
            let i = i as usize;
            let f = &self.features[i];
            if !f.alive || !f.pos.within_xz(pos, r + Fx::from_int(8)) || buildings.contains(&i) {
                continue;
            }
            self.hit_feature(i, damage, ignite);
        }
        for i in buildings {
            self.hit_feature(i, damage, ignite);
        }
    }

    /// The city's building whose walls a shot went off on at `pos`, by its index, for the one who draws it: nothing
    /// the battle goes by.
    pub fn building_hit(&self, pos: FxVec3) -> Option<usize> {
        self.spires.buildings(&self.features, pos, pos, Fx::from_int(3)).first().copied()
    }

    /// A piercing shot (TA's `noexplode`: the Commanders' D-gun) over the features in its way:
    /// those within its blast's reach of its flight this tick, measured to where they stand,
    /// are hit as by its blast. (What a destroyed one leaves lies in its way still, and is hit
    /// as the shot passes on: a wreck it crosses goes, heap and all.)
    fn sweep_features(&mut self, from: FxVec3, to: FxVec3, w: &WeaponType) {
        let r = w.aoe_radius.max(Fx::from_int(12)) + Fx::from_int(8);
        let ignite = w.def.fire_starter.clamp(0.0, 100.0) as u32;
        let mut near = Vec::new();
        self.feature_grid.near(from + (to - from).scale(Fx::HALF), (to - from).length_xz() / 2 + r, &mut near);
        let buildings = self.spires.buildings(&self.features, from, to, r);
        for i in near {
            let i = i as usize;
            let f = &self.features[i];
            if !f.alive || segment_distance(from, to, f.pos) > r || buildings.contains(&i) {
                continue;
            }
            self.hit_feature(i, w.default_damage, ignite);
        }
        for i in buildings {
            self.hit_feature(i, w.default_damage, ignite);
        }
    }

    /// A blast or a piercing shot reaches a feature: a flammable one (a tree) may catch fire
    /// instead, with `ignite` percent chance; the others take the damage and, destroyed, leave
    /// their `featuredead`.
    fn hit_feature(&mut self, i: usize, damage: Fx, ignite: u32) {
        let f = &self.features[i];
        let def = &self.data.features[f.def];
        if def.indestructible || f.burn_until != 0 {
            // Burning features burn down on their own.
            return;
        }
        if def.flamable && ignite > 0 && self.rng.chance(ignite, 100) {
            self.ignite(i);
            return;
        }
        let f = &mut self.features[i];
        f.health -= damage;
        if f.health <= Fx::ZERO {
            let next = self.data.features[f.def].feature_dead.clone();
            self.replace_feature(i, &next, true);
        }
    }

    /// Removes a feature, `shot` to pieces or not, leaving `successor` (when it names one) in its place.
    fn replace_feature(&mut self, i: usize, successor: &str, shot: bool) {
        let f = &mut self.features[i];
        f.alive = false;
        f.burn_until = 0;
        self.feature_changes.note(i);
        let (origin, fdef, fpos, heading) = (f.origin, f.def, f.pos, f.heading);
        let def = &self.data.features[fdef];
        self.world.release(Occupant::Feature(i as u32), origin, (def.footprint_x, def.footprint_z));
        self.events.push(SimEvent::FeatureDestroyed { index: i, pos: fpos, shot });
        if let Some(nid) = self.data.feature_id(successor) {
            let nd = &self.data.features[nid];
            let slot = self.features.len() as u32;
            if nd.blocking {
                self.world.occupy(Occupant::Feature(slot), origin, (nd.footprint_x, nd.footprint_z), &[]);
            }
            let health = Fx::from_f64(nd.damage.max(1.0));
            self.add_feature(Feature::new(nid, origin, fpos, heading, health));
            self.events.push(SimEvent::FeatureCreated { index: slot as usize, wreck_of: None });
        }
    }

    /// Features on fire right now (indices into `features`).
    pub fn burning_features(&self) -> &[usize] {
        &self.fires
    }

    /// Puts every fire out: what burns stands as it was, unburnt (the menu's film between its
    /// scenes, so no fire spreads on through a world while nobody looks).
    pub fn extinguish_fires(&mut self) {
        for i in std::mem::take(&mut self.fires) {
            if let Some(f) = self.features.get_mut(i) {
                f.burn_until = 0;
                self.feature_changes.note(i);
            }
        }
    }

    /// Sets a flammable feature on fire for `burnmin`..`burnmax` seconds.
    pub fn ignite(&mut self, i: usize) {
        let def = &self.data.features[self.features[i].def];
        let (lo, hi) = (def.burn_min.max(1.0) as i32, def.burn_max.max(def.burn_min).max(1.0) as i32);
        let spark = (def.spark_time.max(1.0) as u64).saturating_mul(TICKS_PER_SECOND as u64);
        let secs = self.rng.range_i32(lo, hi) as u64;
        let tick = self.tick;
        let f = &mut self.features[i];
        f.burn_until = tick + secs * TICKS_PER_SECOND as u64;
        f.next_spark = tick + spark;
        let pos = f.pos;
        self.feature_changes.note(i);
        self.fires.push(i);
        self.events.push(SimEvent::FeatureIgnited { index: i, pos });
    }

    /// Fires: every `sparktime` seconds a burning feature may set flammable neighbours
    /// alight (`spreadchance` percent each) and scorches the units around it with its
    /// `burnweapon`; when its time is up it becomes its `featureburnt` (a charred tree).
    pub(crate) fn update_fires(&mut self) {
        if self.fires.is_empty() {
            return;
        }
        let tick = self.tick;
        let burning = std::mem::take(&mut self.fires);
        let mut still = Vec::with_capacity(burning.len());
        for i in burning {
            let f = &self.features[i];
            if !f.alive || f.burn_until == 0 {
                continue; // reclaimed or destroyed meanwhile
            }
            let (pos, until, spark, def_id) = (f.pos, f.burn_until, f.next_spark, f.def);
            if tick >= until {
                let burnt = self.data.features[def_id].feature_burnt.clone();
                self.replace_feature(i, &burnt, false);
                continue;
            }
            if tick >= spark {
                let def = &self.data.features[def_id];
                let (chance, every, weapon) = (def.spread_chance.clamp(0.0, 100.0) as u32, (def.spark_time.max(1.0) as u64).saturating_mul(TICKS_PER_SECOND as u64), self.data.weapon_id(&def.burn_weapon));
                self.features[i].next_spark = tick.saturating_add(every);
                let mut near = Vec::new();
                self.feature_grid.near(pos, Fx::from_int(40), &mut near);
                near.retain(|&j| {
                    let g = &self.features[j as usize];
                    j as usize != i && g.alive && g.burn_until == 0 && g.pos.within_xz(pos, Fx::from_int(40)) && self.data.features[g.def].flamable
                });
                for j in near {
                    let j = j as usize;
                    if self.rng.chance(chance, 100) {
                        self.ignite(j);
                    }
                }
                if let Some(w) = weapon {
                    self.scorch_units(w, pos);
                }
            }
            still.push(i);
        }
        // Fires that caught during the loop were pushed onto `self.fires`.
        still.append(&mut self.fires);
        self.fires = still;
    }

    /// Area damage to units only (a burning tree's heat), with the weapon's falloff.
    fn scorch_units(&mut self, weapon: usize, pos: FxVec3) {
        let w = self.weapon_types.types[weapon].clone();
        let r = w.aoe_radius.max(Fx::from_int(16));
        // Nobody's weapon: no one gets the kill.
        let nobody = UnitId { slot: u32::MAX, generation: 0 };
        let cover = self.blast_on_bubbles(&w, pos, r, nobody, None, None);
        let mut near = std::mem::take(&mut self.scratch);
        self.grid.query(pos, r + Fx::from_int(32), &mut near);
        let mut victims = Vec::new();
        for &slot in &near {
            let Some(u) = self.units.get(slot as usize).and_then(|u| u.as_ref()) else { continue };
            if u.dead || u.carried_by.is_some() || self.airborne(u) || (!w.water && self.submerged(u)) {
                continue;
            }
            let d = u.pos.distance_xz(pos);
            if d >= r {
                continue;
            }
            let m = ((r - d) / (r - d * w.edge_effectiveness).max(Fx::EPSILON)).clamp(Fx::ZERO, Fx::ONE);
            match &cover {
                Some(cover) => {
                    let (c, _) = hit_sphere(u, self);
                    let through = cover.through(c);
                    if through > Fx::ZERO {
                        victims.push((u.id, w.damage_to(u.type_id) * m * through));
                    }
                }
                None => victims.push((u.id, w.damage_to(u.type_id) * m)),
            }
        }
        self.scratch = near;
        for (id, dmg) in victims {
            self.damage_unit(id, dmg, nobody, FxVec3::ZERO, Some(Hit { weapon: w.id, player: None }));
        }
    }

    /// Attack-move: advance on `dest`, but halt while any weapon has a target in range.
    pub(crate) fn update_fight_order(&mut self, id: UnitId, t: &crate::defs::UnitType, dest: FxVec3) {
        // To where the target of an attack was last seen, in that order's place: as it may find it.
        if let Some(q) = self.unit(id).and_then(|u| u.quarry.filter(|q| !q.on_the_way && q.is_of(u.orders.front()))) {
            self.seek_quarry(id, t, q);
            return;
        }
        // In a formation: to its place there first while it forms up (and waits there), and all
        // the way to its place (not a unit's reach short of it, a row off).
        let (goal, forming) = self.formation_goal(id, dest);
        let near = self.in_formation(id, dest).then_some(Fx::from_int(8));
        if self.advance_engaging(id, t, goal, near) && !forming && let Some(u) = self.unit_mut(id) {
            u.orders.pop_front();
            u.move_request = None;
            self.arrived(id, dest);
        }
    }

    /// Moves towards `dest`, pausing while any weapon has a target in range. Returns true
    /// once the unit has arrived (or reached the closest reachable point).
    /// `near`: at most this close counts as there (a short patrol leg's third).
    pub(crate) fn advance_engaging(&mut self, id: UnitId, t: &crate::defs::UnitType, dest: FxVec3, near: Option<Fx>) -> bool {
        let Some(u) = self.unit(id) else { return false };
        if t.is_plane() {
            let engaged = u
                .weapons
                .iter()
                .zip(u.weapon_slots(t).iter())
                .enumerate()
                .find_map(|(slot, (ws, w))| w.and(ws.target).filter(|tg| matches!(tg, Target::Unit(_))).map(|tg| (slot, tg)))
                .filter(|&(_, tg)| self.target_known(tg, u.owner) || self.held_building(tg, u.owner));
            if let Some((slot, tg)) = engaged && let Some(tp) = self.target_point(tg) {
                self.came_upon(id, t, slot, tg);
                self.air_attack_pass(id, tp);
                return false;
            }
            if self.come_round(id) {
                return false;
            }
            let Some(u) = self.unit(id) else { return false };
            if u.air_pass {
                if let Some(u) = self.unit_mut(id) {
                    u.air_pass = false;
                    u.path_goal = None;
                    u.move_request = None;
                }
                return false;
            }
        }
        let Some(u) = self.unit(id) else { return false };
        let there = near.map_or(t.radius * 3 + Fx::from_int(24), |n| n.min(t.radius * 3 + Fx::from_int(24)).max(Fx::from_int(8)));
        if u.pos.within_xz(dest, there) {
            self.halt(id);
            return true;
        }
        let own = *u.weapon_slots(t);
        // (Only the slots that hold a weapon: every unit on an attack-move asks this every tick.)
        let targets: [Option<Target>; MAX_WEAPONS] = std::array::from_fn(|slot| own[slot].and_then(|_| u.weapons[slot].target));
        let owner = u.owner;
        let weapons = self.weapon_types.clone();
        let engaged = targets.into_iter().zip(own).enumerate().any(|(slot, (target, weapon))| {
            let (Some(target), Some(wid)) = (target, weapon) else { return false };
            let weapon = weapons.get(wid);
            if !self.unit(id).is_some_and(|u| self.weapon_can_fire_from(u, weapon) && (self.target_known(target, owner) || self.fires_on_unseen(u, t, target))) {
                return false;
            }
            let Some(tp) = self.weapon_target_point(weapon, target) else { return false };
            let from = self.aim_from_point(id, slot);
            from.within_xz(tp, weapon.range + self.target_radius(target)) && self.launch_pitch(weapon, tp - from).is_some()
        });
        let Some(u) = self.unit(id) else { return false };
        let planned = u.move_request == Some(dest);
        let arrived = planned && u.path_goal.is_none();
        if engaged {
            if u.path_goal.is_some() {
                self.halt(id);
            }
        } else if arrived {
            // Reached the closest reachable point.
            return true;
        } else if !planned {
            self.move_to_point(id, dest);
        }
        false
    }

    /// What is known of `target`, a unit that can move, to `owner`, who has it in sight or on radar:
    /// where it is, on the ground or the water under it, and the way it goes. `None` for anything else.
    fn sighting(&self, target: Target, owner: u8) -> Option<Sighting> {
        let Target::Unit(unit) = target else { return None };
        let tu = self.unit(unit).filter(|tu| self.types.get(tu.type_id).locomotion != Locomotion::Static && self.target_known(target, owner))?;
        let at = FxVec3::new(tu.pos.x, self.world.height_at(tu.pos.x, tu.pos.z).max(self.world.sea_level), tu.pos.z);
        Some(Sighting { unit, at, going: heading_vector(tu.heading).scale(tu.speed) })
    }

    /// Where the targets of unit `id`'s attack orders are as far as its side knows, kept for when their
    /// turn comes ([`Sim::lose_contact`]): an area attack, or targets queued with Shift, sent the unit at
    /// the first, and the others it let go if the scout that had found them was gone by then. Those no
    /// order is about any more are forgotten.
    pub(crate) fn keep_sightings(&mut self, id: UnitId) {
        let Some(u) = self.unit(id) else { return };
        let owner = u.owner;
        let mut kept = Vec::new();
        for order in &u.orders {
            let (Order::Attack(target @ Target::Unit(unit)) | Order::ManualFire(target @ Target::Unit(unit))) = order else { continue };
            if kept.iter().any(|s: &Sighting| s.unit == *unit) {
                continue;
            }
            kept.extend(self.sighting(*target, owner).or_else(|| u.sightings().iter().find(|s| s.unit == *unit).copied()));
        }
        if let Some(u) = self.unit_mut(id) {
            u.trail.get_or_insert_default().sightings = kept;
        }
    }

    /// Unit `id` is given an attack order on `target`: where that is, if it can move, is noted for when its
    /// turn comes ([`Sim::keep_sightings`]).
    pub(crate) fn note_sighting(&mut self, id: UnitId, target: Target) {
        let Some(u) = self.unit(id) else { return };
        if self.types.get(u.type_id).locomotion == Locomotion::Static {
            return;
        }
        let Some(sighting) = self.sighting(target, u.owner) else { return };
        if let Some(u) = self.unit_mut(id) {
            let sightings = &mut u.trail.get_or_insert_default().sightings;
            sightings.retain(|s| s.unit != sighting.unit);
            sightings.push(sighting);
        }
    }

    /// An attack order's target is dead, or gone from its side's sight and radar as no building is
    /// ([`Sim::attack_follows`]): the order is over, those queued after it stay. But one that can move
    /// is not far, as a rule, from where it was last seen ([`Quarry`], or by a [`Sighting`] when the
    /// order's turn has only come), and a unit that can move goes on there, on an attack-move in the
    /// order's place ([`Sim::seek_quarry`]): a plane, whose own run carries it out of sight of what it
    /// attacks (TA's see 350 px, and run out 330 to 1,120 past it), halted there, over the enemy's base,
    /// and landed. Never on to where the target is by then, which its side does not know: an order on
    /// one that was hidden when it was given has nowhere to go, and ends.
    fn lose_contact(&mut self, id: UnitId, target: Target) {
        let Some(u) = self.unit(id) else { return };
        let t = self.types.get(u.type_id);
        let manual = matches!(u.orders.front(), Some(Order::ManualFire(_)));
        let last = u
            .quarry
            .filter(|q| target == Target::Unit(q.unit))
            .map(|q| (q.unit, q.at, u.trail.as_ref().map_or(FxVec3::ZERO, |t| t.going)))
            .or_else(|| u.sightings().iter().find(|s| target == Target::Unit(s.unit)).map(|s| (s.unit, s.at, s.going)))
            .filter(|&(unit, ..)| t.locomotion != Locomotion::Static && self.unit(unit).is_some_and(|tu| !tu.dead))
            .map(|(unit, seen, going)| {
                // (A plane is there soon enough to make for where it would be by then, going on as it
                // was: the bombs of a strike on a column fell behind it.)
                let at = if t.is_plane() { self.going_on(seen, going, u.pos.distance_xz(seen) / t.max_speed.max(Fx::ONE)) } else { seen };
                (Quarry { unit, at, lost: true, run_in: false, manual, looks: 0, on_the_way: false }, going)
            });
        let gone = t.is_plane() || self.target_point(target).is_none();
        // (A plane past it flies its run out, and comes round from there.)
        if !(last.is_some() && t.is_plane()) {
            self.halt(id);
        }
        let Some(u) = self.unit_mut(id) else { return };
        for slot in 0..u.weapons.len() {
            // (What its guns go on firing at on its way there they keep: `Sim::keeps_contact`.)
            if u.weapons[slot].target == Some(target) && (gone || u.weapons[slot].contact == 0) {
                u.retarget(slot, None);
            }
        }
        match last {
            Some((q, going)) => {
                u.go_after(Some(q), q.at, going);
                if let Some(front) = u.orders.front_mut() {
                    *front = Order::Fight(q.at);
                }
            }
            None => {
                u.quarry = None;
                u.orders.pop_front();
            }
        }
    }

    /// Where something last seen at `at`, going `going` a tick, would be `ticks` on, if it went on as it
    /// was: ten seconds of its way at the most, on the map.
    fn going_on(&self, at: FxVec3, going: FxVec3, ticks: Fx) -> FxVec3 {
        self.on_the_ground(at + going.scale(ticks.clamp(Fx::ZERO, Fx::from_int(10 * TICKS_PER_SECOND as i64))))
    }

    /// The place on the map, on the ground or the water there, nearest to `p`.
    fn on_the_ground(&self, p: FxVec3) -> FxVec3 {
        let (w, h) = self.world.size_px();
        let (x, z) = (p.x.clamp(Fx::ZERO, w), p.z.clamp(Fx::ZERO, h));
        FxVec3::new(x, self.world.height_at(x, z).max(self.world.sea_level), z)
    }

    /// The attack-move to where the target of an attack order was last seen ([`Sim::lose_contact`]).
    /// Found on the way, in sight or on radar, it is attacked again, by the order as it was. Not
    /// found, the unit fights what it comes upon, as on any attack-move, and once there takes up its
    /// next order, or looks further ([`Sim::look_further`]). A plane makes one more run at the place,
    /// its bombs let go on it (`update_weapons`): a bomber sees nothing that it could still bomb on that
    /// run, its bombs' way ahead longer than its sight.
    fn seek_quarry(&mut self, id: UnitId, t: &crate::defs::UnitType, q: Quarry) {
        let Some(u) = self.unit(id) else { return };
        let target = Target::Unit(q.unit);
        if self.target_known(target, u.owner) {
            if let Some(u) = self.unit_mut(id)
                && let Some(front) = u.orders.front_mut()
            {
                *front = if q.manual { Order::ManualFire(target) } else { Order::Attack(target) };
            }
            self.update_attack_order(id, target);
            return;
        }
        let there = if t.is_plane() {
            // (What its guns have found themselves on the way it goes for first.)
            let found = u.weapons.iter().zip(u.weapon_slots(t)).find_map(|(ws, w)| w.and(ws.target).filter(|tg| matches!(tg, Target::Unit(_)) && self.target_known(*tg, u.owner)));
            match found.and_then(|tg| self.target_point(tg)) {
                Some(tp) => {
                    self.air_attack_pass(id, tp);
                    false
                }
                None => self.look_run(id, q),
            }
        } else {
            self.advance_engaging(id, t, q.at, None)
        };
        if there {
            self.look_further(id, t, q);
        }
    }

    /// A plane's run at the place where it looks for `q`. Returns true once it is over it on its way in,
    /// as the run out after it begins. (One it only had behind it when it was lost, it first flies out
    /// from.)
    fn look_run(&mut self, id: UnitId, q: Quarry) -> bool {
        let was_out = self.unit(id).is_some_and(|u| u.air_pass && u.pass_runout);
        self.air_attack_pass(id, q.at);
        let out = self.unit(id).is_some_and(|u| u.pass_runout);
        if !out && let Some(q) = self.unit_mut(id).and_then(|u| u.quarry.as_mut()) {
            q.run_in = true;
        }
        q.run_in && out && !was_out
    }

    /// A unit looking for the target it lost ([`Sim::seek_quarry`]) has been where that was last seen and
    /// has not found it. With more to do it takes up its next order. With nothing else to do it looks
    /// further: an aircraft on either side of the place as well ([`AIR_LOOKS`] in all), anything else, unless
    /// it is to hold its position, ten seconds of its way on along the way it was going. Then it is given up:
    /// an aircraft flies back to where it was sent from ([`crate::Trail::post`]), where it stopped in the air
    /// over the place and landed there, as often as not in the middle of the enemy's base; anything else
    /// stays.
    fn look_further(&mut self, id: UnitId, t: &crate::defs::UnitType, q: Quarry) {
        let Some(u) = self.unit(id) else { return };
        let flies = t.locomotion == Locomotion::Air;
        // (A drone goes back to the unit that keeps it, `sim/drones.rs`.)
        let more = u.orders.len() > 1 || u.drone_of.is_some();
        let (first, going) = u.trail.as_ref().map_or((q.at, FxVec3::ZERO), |t| (t.first, t.going));
        let next = if more {
            None
        } else if flies && q.looks + 1 < AIR_LOOKS {
            // (Across the way it came in over the first place; then as far the other way from that.)
            let ahead = heading_vector(u.heading);
            let side = if q.looks == 0 { FxVec3::new(-ahead.z, Fx::ZERO, ahead.x).scale(t.sight * 3 / 2) } else { first - q.at };
            Some(self.on_the_ground(first + side))
        } else if !flies && u.move_state != 0 && q.looks == 0 && going != FxVec3::ZERO {
            Some(self.going_on(q.at, going, Fx::from_int(10 * TICKS_PER_SECOND as i64)))
        } else {
            None
        };
        if let Some(at) = next {
            if let Some(u) = self.unit_mut(id) {
                u.quarry = Some(Quarry { at, run_in: false, looks: q.looks + 1, ..q });
                if let Some(front) = u.orders.front_mut() {
                    *front = Order::Fight(at);
                }
            }
            return;
        }
        self.halt(id);
        if let Some(u) = self.unit_mut(id) {
            u.orders.pop_front();
            u.air_pass = false;
            if flies && !more && let Some(post) = u.trail.as_ref().and_then(|t| t.post) {
                u.orders.push_back(Order::Move(post));
            }
        }
    }

    /// A plane on an attack-move or a patrol goes for `target`, which the weapon in `slot` found: kept in
    /// mind for when it is out of sight past it ([`Sim::come_round`]). Not a bad target of that weapon's,
    /// which it fires on in passing.
    fn came_upon(&mut self, id: UnitId, t: &crate::defs::UnitType, slot: usize, target: Target) {
        let Target::Unit(unit) = target else { return };
        let Some(owner) = self.unit(id).map(|u| u.owner) else { return };
        let Some(tu) = self.unit(unit).filter(|_| self.target_known(target, owner)) else { return };
        let bad = self.bad_target(t.id, slot, tu) && !self.players.get(owner as usize).is_some_and(|p| p.shoot_all);
        let quarry = (!bad).then(|| Quarry { unit, at: self.on_the_ground(tu.pos), lost: false, run_in: false, manual: false, looks: 0, on_the_way: true });
        if let Some(u) = self.unit_mut(id) {
            u.go_after(quarry, FxVec3::ZERO, FxVec3::ZERO);
        }
    }

    /// A plane on an attack-move or a patrol comes round once for what it came upon ([`Sim::came_upon`])
    /// and then flew past, out of its own sight: TA's bombers see no farther than 350 px and let go
    /// their bombs 400 to 600 px short, and dropped none at all on anything that could move unless
    /// another unit saw it for them. Found again on that run, it is engaged again; not, the plane goes on
    /// its way. (To where its weapon last had it, and no further: a fighter on patrol would follow what
    /// the radar shows across the map.) Returns whether it is about that.
    fn come_round(&mut self, id: UnitId) -> bool {
        let Some(q) = self.unit(id).and_then(|u| u.quarry.filter(|q| q.on_the_way && q.is_of(u.orders.front()))) else { return false };
        if self.unit(q.unit).is_some_and(|tu| !tu.dead) && !self.look_run(id, q) {
            return true;
        }
        if let Some(u) = self.unit_mut(id) {
            u.quarry = None;
        }
        false
    }

    /// How near its target an attack order brings a unit of type `t` that has nothing to fire at it: as
    /// near as the weapons its script never aims would reach ([`UnitType::unaimed`]; none: it is not sent).
    pub(crate) fn comes_along_to(&self, t: &crate::defs::UnitType) -> Option<Fx> {
        t.unaimed.iter().map(|&w| self.weapon_types.get(w).range).max()
    }

    /// Order handling for attack orders: close to weapon range.
    pub(crate) fn update_attack_order(&mut self, id: UnitId, target: Target) {
        let types = self.types.clone();
        let weapons = self.weapon_types.clone();
        let Some(owner) = self.unit(id).map(|u| u.owner) else { return };
        let goes = self.attack_goes(id, target, owner);
        let Some(tp) = self.target_point(target).filter(|_| goes || self.attack_follows(id, target, owner)) else {
            self.lose_contact(id, target);
            return;
        };
        if !goes {
            // Out of sight, and fired on yet: from where the unit stands, not a step nearer to where
            // its side does not know it to be.
            if self.unit(id).is_some_and(|u| u.path_goal.is_some()) {
                self.halt(id);
            }
            return;
        }
        // (One that can move: where its side has it now, for when it loses it.)
        let seen = self.sighting(target, owner);
        if let Some(u) = self.unit_mut(id) {
            let quarry = seen.map(|s| Quarry { unit: s.unit, at: s.at, lost: false, run_in: false, manual: false, looks: 0, on_the_way: false });
            u.go_after(quarry, FxVec3::ZERO, seen.map_or(FxVec3::ZERO, |s| s.going));
        }
        let u = self.unit(id).unwrap();
        let t = types.get(u.type_id);
        // (Its own slots: its enhancements fill and swap them.)
        let own = *u.weapon_slots(t);
        // Nothing it carries reaches the target where it is (torpedoes a unit or a place out of
        // the water; surface guns, bombs and missiles what is wholly under it), or may take it on
        // at all (a weapon's only targets: anti-air told to attack a tank or the ground,
        // `Sim::only_allows`): the order ends, as a failed one, rather than following the target
        // about for ever.
        // (A command to its script goes wherever it is told: `UnitType::script_weapon`. And one a mod
        // means to be sent along goes along: `Sim::comes_along_to`.)
        let scripted = t.script_weapon && matches!(u.orders.front(), Some(Order::Attack(_)));
        let along = self.comes_along_to(t);
        let armed_for_it = (0..MAX_WEAPONS).any(|s| own[s].is_some_and(|w| self.weapon_reaches(weapons.get(w), target) && self.only_allows(t, s, weapons.get(w), target)));
        if !scripted && along.is_none() && own.iter().flatten().next().is_some() && !armed_for_it {
            self.halt(id);
            if let Some(u) = self.unit_mut(id) {
                u.orders.pop_front();
                for slot in 0..u.weapons.len() { u.retarget(slot, None); }
            }
            return;
        }
        // How near to go: the reach of the weapons this order fires, as `update_weapons` has
        // them (a Commander's D-gun waits for manual fire: going by its 240 it stopped beyond
        // its laser's 200 from a mine; a shell's carry where it is less than its range; a
        // second weapon keeping to its own targets, `Sim::takes_order`, not at all: a Skeeter
        // closes to its laser's reach, not its missiles'), else the farthest any of them reaches.
        let manual = matches!(u.orders.front(), Some(Order::ManualFire(_)));
        let flying = match target {
            Target::Unit(tid) => self.unit(tid).is_some_and(|tu| self.airborne(tu)),
            _ => false,
        };
        let can_hit = |w: &WeaponType| self.weapon_can_fire_from(u, w) && self.weapon_reaches(w, target) && if flying { w.hits_air } else { w.hits_ground };
        let takes = |slot: usize, w: &WeaponType| self.takes_order(t, slot, w, target, owner);
        let has_normal = (0..MAX_WEAPONS).any(|s| own[s].is_some_and(|w| { let w = weapons.get(w); !w.command_fire && can_hit(w) && takes(s, w) }));
        // (A manual-fire order fires what `Sim::dgun_slots` says: a D-gun's reach, or the third
        // weapon's of a unit that can D-gun and has nothing fired on command.)
        let dgun = if manual { self.dgun_slots(t, &own) } else { [false; MAX_WEAPONS] };
        let fires = |slot: usize, w: &WeaponType| {
            if scripted {
                slot == 0
            } else if manual {
                dgun[slot] && can_hit(w) && self.only_allows(t, slot, w, target)
            } else if w.command_fire {
                (slot == 0 || !has_normal) && can_hit(w)
            } else {
                can_hit(w) && takes(slot, w)
            }
        };
        let dy = tp.y - (u.model_pos(t).y + t.model.height / 2);
        let reaches = (0..MAX_WEAPONS).filter_map(|s| own[s].map(|w| (s, weapons.get(w))));
        let available = reaches.clone().filter(|&(_, w)| self.weapon_can_fire_from(u, w));
        let submerged_guns = reaches.clone().next().is_some() && available.clone().next().is_none();
        let firing = available.clone().filter(|&(s, w)| fires(s, w)).map(|(_, w)| self.weapon_reach(w, dy)).max().filter(|r| !r.is_zero());
        // (Nearer than the minimum ranges of every weapon the order fires, `minrange`, it backs
        // off: none for most, any one of them firing as near as it likes.)
        let near = available.clone().filter(|&(s, w)| fires(s, w)).map(|(_, w)| w.min_range).min().unwrap_or(Fx::ZERO);
        // (Its guns under water, it goes on to where they can fire.)
        let along = along.filter(|_| !(submerged_guns && armed_for_it));
        let range = firing.or(along).or_else(|| available.map(|(_, w)| w.range).max()).unwrap_or(Fx::ZERO);
        // A walking bomb goes up to what it was sent at, past whatever else it meets, and goes off
        // there: within its reach of a unit's side; right at a place, or as near it as its way ends,
        // if that is within its reach. Where neither can be, nor anything in the air got at (but by one
        // that flies itself), the order ends.
        if t.walking_bomb() {
            let reach = t.kamikaze_reach();
            let wide = match target {
                Target::Unit(tid) => Some(self.unit(tid).map_or(Fx::ZERO, |tu| types.get(tu.type_id).radius)),
                _ => None,
            };
            if t.locomotion == Locomotion::Air {
                self.dive_at(id, t, tp, wide.map_or(Fx::from_int(CELL), |wide| reach + wide));
                return;
            }
            let over_it = flying;
            let ended = u.path_goal.is_none() && u.move_request == Some(tp);
            let (there, lost) = match wide {
                Some(wide) => (u.pos.within_xz(tp, reach + wide), ended),
                None => (u.pos.within_xz(tp, Fx::from_int(CELL)) || ended && u.pos.within_xz(tp, reach), ended),
            };
            if there && !over_it {
                self.go_off(id);
            } else if lost || over_it {
                self.halt(id);
                if let Some(u) = self.unit_mut(id) {
                    u.orders.pop_front();
                }
            } else if u.path_goal.is_none() || u.stuck_ticks > 30 || self.tick % 30 == id.slot as u64 % 30 {
                self.move_to_point(id, tp);
            }
            return;
        }
        if range.is_zero() && (t.def.kamikaze || submerged_guns) && t.locomotion != Locomotion::Static {
            // A submerged tank keeps approaching too: it must reach the shore before its surface gun
            // can fire.
            if u.path_goal.is_none() || u.stuck_ticks > 30 || self.tick % 30 == id.slot as u64 % 30 {
                self.move_to_point(id, tp);
            }
            return;
        }
        if range.is_zero() || t.locomotion == Locomotion::Static {
            if range.is_zero() && let Some(u) = self.unit_mut(id) {
                u.orders.pop_front();
            }
            return;
        }
        if t.is_plane() {
            self.air_attack_pass(id, tp);
            return;
        }
        let dist = u.pos.distance_xz(tp);
        if near > Fx::ZERO && self.keep_off(id, tp, dist, near, range) {
            return;
        }
        let Some(u) = self.unit(id) else { return };
        // (A gunship comes in as far as it strafes from, within its sight of it too: there it
        // strafes round it rather than hang still, `sim/strafe.rs`.)
        let close = if t.hover_attack { Self::strafe_reach(range, u.sight(t)) } else { range * 9 / 10 };
        if dist > close {
            if u.path_goal.is_none() || u.stuck_ticks > 30 || self.tick % 30 == id.slot as u64 % 30 {
                self.move_to_point(id, tp);
            }
        } else if u.path_goal.is_some() {
            self.halt(id);
        }
    }

    /// A flying bomb sent at `tp`: it flies there at its own height, comes down on it (or up to it) in
    /// time to be level with it as it arrives, and goes off `near` it, as the crow flies.
    fn dive_at(&mut self, id: UnitId, t: &crate::defs::UnitType, tp: FxVec3, near: Fx) {
        // (What is under water it meets at the surface.)
        let at = FxVec3::new(tp.x, tp.y.max(self.world.sea_level), tp.z);
        let Some(u) = self.unit(id) else { return };
        if u.pos.distance(at) <= near {
            self.go_off(id);
            return;
        }
        // (Two pixels a tick, up or down: `Sim::update_air`.)
        let levels_in = (u.pos.y - at.y).abs() / 2;
        let dives = u.pos.distance_xz(at) <= t.max_speed * levels_in + near;
        let onwards = u.path_goal.is_none() || self.tick % 30 == id.slot as u64 % 30;
        if let Some(u) = self.unit_mut(id) {
            u.hover_alt = dives.then_some(at.y);
        }
        if onwards {
            self.move_to_point(id, tp);
        }
    }

    /// An attack order's unit `dist` from its target at `tp`, nearer than `near` (the minimum
    /// range of the weapons the order fires) or backing off from it: it makes for the middle of its
    /// band, halfway out to its `range` (looked at again every second, or once stuck), and stops
    /// there. Whether it is backing off (else it closes, or stands, as with no minimum range).
    fn keep_off(&mut self, id: UnitId, tp: FxVec3, dist: Fx, near: Fx, range: Fx) -> bool {
        let Some(u) = self.unit(id) else { return false };
        let middle = (near + range.max(near + Fx::from_int(32))) / 2;
        let backing = u.path_goal.is_some_and(|g| g.distance_xz(tp) > dist + Fx::from_int(16));
        if dist >= middle || dist >= near && !backing {
            if backing {
                self.halt(id);
            }
            return false;
        }
        if dist < near && (!backing || u.stuck_ticks > 30 || self.tick % 30 == id.slot as u64 % 30) {
            // Straight away from the target (a unit standing on it, any way), within the map.
            let away = (u.pos - tp).xz();
            let length = away.length_xz();
            let off = if length > Fx::ZERO { FxVec3::new(away.x * middle / length, Fx::ZERO, away.z * middle / length) } else { heading_vector(u.heading + 32768).scale(middle) };
            let (w, h) = self.world.size_px();
            let goal = tp + off;
            self.move_to_point(id, FxVec3::new(goal.x.clamp(Fx::ZERO, w), goal.y, goal.z.clamp(Fx::ZERO, h)));
        }
        true
    }
}
