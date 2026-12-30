//! Bridges running COB scripts to the simulation (`get`/`set` values, effects).

use crate::cob::{CobHost, CobInstance};
use crate::defs::UnitType;
use crate::events::SimEvent;
use crate::fixed::{Fx, FxVec3, atan2};
use crate::unit::{Unit, piece_world_position};
use crate::world::World;

/// COB unit value ids (`get`/`set`).
pub mod value {
    pub const ACTIVATION: i32 = 1;
    pub const STANDING_MOVE_ORDERS: i32 = 2;
    pub const STANDING_FIRE_ORDERS: i32 = 3;
    pub const HEALTH: i32 = 4;
    pub const IN_BUILD_STANCE: i32 = 5;
    pub const BUSY: i32 = 6;
    pub const PIECE_XZ: i32 = 7;
    pub const PIECE_Y: i32 = 8;
    pub const UNIT_XZ: i32 = 9;
    pub const UNIT_Y: i32 = 10;
    pub const UNIT_HEIGHT: i32 = 11;
    pub const XZ_ATAN: i32 = 12;
    pub const XZ_HYPOT: i32 = 13;
    pub const ATAN: i32 = 14;
    pub const HYPOT: i32 = 15;
    pub const GROUND_HEIGHT: i32 = 16;
    pub const BUILD_PERCENT_LEFT: i32 = 17;
    pub const YARD_OPEN: i32 = 18;
    pub const BUGGER_OFF: i32 = 19;
    pub const ARMORED: i32 = 20;
    pub const VETERAN_LEVEL: i32 = 32;
    /// TA 3.1's questions about units by id (the `exthead.h` the mods' scripts include; TA's own
    /// scripts never ask them): the lowest and highest ids a unit may have, the unit's own, and
    /// another's player, how much of it is left to build, whether it is the unit's ally, and
    /// whether this computer owns it. The mods made for the patched engines build on them: TA:
    /// Escalation in 326 of its 550 scripts, Total Mayhem's upgrades (a geothermal plant finds
    /// its upgrade module by going through every id, then takes it on).
    pub const MIN_ID: i32 = 69;
    pub const MAX_ID: i32 = 70;
    pub const MY_ID: i32 = 71;
    pub const UNIT_TEAM: i32 = 72;
    pub const UNIT_BUILD_PERCENT_LEFT: i32 = 73;
    pub const UNIT_ALLIED: i32 = 74;
    pub const UNIT_IS_ON_THIS_COMP: i32 = 75;
    /// Spring's: the target of the unit's weapon given (from 1): a unit's script id, -1 none, -2 a
    /// place on the ground, -3 a missile it intercepts, -4 no such weapon. The Supreme Commander
    /// factions' weapons that unpack watch theirs, to pack up once it is gone.
    pub const TARGET_ID: i32 = 83;
    /// Whether the unit is cloaked, from a later patch: Total Mayhem's mines cloak themselves
    /// with it while they wait, and uncloak to go off. (Free: TA's cloak costs the energy the
    /// unit's `CloakCost` says, which a mine's file does not.)
    pub const UNIT_CLOAKED: i32 = 111;
    /// TA Reborn's own: whether the unit's script holds it still (Supreme Commander's
    /// `SetImmobile`, as its weapons that unpack before they fire and keep their unit where it
    /// stands meanwhile do: `WeaponUnpackLocksMotion`). Set, the unit neither moves nor turns, its
    /// way waiting; with somewhere to go, its script is told `StartMoving` (once), so that it can
    /// pack up and let it go, its weapons firing nothing until then (`Unit::immobile`,
    /// `Unit::packing_to_go`).
    pub const IMMOBILE: i32 = 200;
    /// Every value the host answers a script that asks for it, in order (and keeps, those a
    /// script may set): what the mod check tells a mod's scripts Reborn answers
    /// (`ta_data::validation::ANSWERED_VALUES`, held to this by a test).
    pub const ANSWERED: &[i32] = &[
        ACTIVATION, STANDING_MOVE_ORDERS, STANDING_FIRE_ORDERS, HEALTH, IN_BUILD_STANCE, BUSY, PIECE_XZ, PIECE_Y, UNIT_XZ, UNIT_Y,
        UNIT_HEIGHT, XZ_ATAN, XZ_HYPOT, ATAN, HYPOT, GROUND_HEIGHT, BUILD_PERCENT_LEFT, YARD_OPEN, BUGGER_OFF, ARMORED, VETERAN_LEVEL,
        MIN_ID, MAX_ID, MY_ID, UNIT_TEAM, UNIT_BUILD_PERCENT_LEFT, UNIT_ALLIED, UNIT_IS_ON_THIS_COMP, TARGET_ID, UNIT_CLOAKED, IMMOBILE,
    ];
}

/// How much of a unit is left to build, as TA's scripts are told it (`BUILD_PERCENT_LEFT`): 0
/// when it is finished, up to 100 for a frame just begun.
pub fn build_percent_left(progress: Fx) -> i32 {
    let left = Fx::ONE - progress.min(Fx::ONE);
    (left * Fx::from_int(100)).to_int().clamp(0, 100) as i32
}

/// Packs integer world x/z the way TA scripts expect (`PACKXZ`): two 16-bit fields that wrap
/// round, as TA's engine packs them. Scripts subtract one packed point from another and read
/// the difference back (`XZ_ATAN`, `XZ_HYPOT`), which the wrapping keeps right for any two
/// points less than 32,768 px apart on a map of any size; an absolute point is read back
/// near the unit asking ([`unpack_xz_near`]).
pub fn pack_xz(x: Fx, z: Fx) -> i32 {
    let field = |v: Fx| v.to_int() as i16 as u16 as i32;
    (field(x) << 16) | field(z)
}

/// A packed difference (or a point on a map under 32,768 px): signed 16-bit fields.
pub fn unpack_xz(v: i32) -> (Fx, Fx) {
    (Fx::from_int((v >> 16) as i64), Fx::from_int(v as i16 as i64))
}

/// A packed point read back as the point nearest `near` with those fields: exact for points
/// within 32,767 px of it (on TA's maps, any point at all; on bigger ones, any a unit's
/// script asks about near itself).
pub fn unpack_xz_near(v: i32, near: FxVec3) -> (Fx, Fx) {
    let field = |packed: i32, at: Fx| {
        let at = at.to_int();
        Fx::from_int(at + (packed as i64 - at) as i16 as i64)
    };
    (field(v >> 16, near.x), field(v, near.z))
}

/// An angle as TA gives it to a script (`get XZ_ATAN`, `get ATAN`; the heading and pitch it
/// calls `AimPrimary`..`AimTertiary` and `StartBuilding` with, the wind's heading in
/// `SetDirection`): a 16-bit angle, 0..65535, never negative. TA's own scripts only turn
/// pieces to these (where either way round is the same turn), but mods' scripts compare them.
/// The walkers that keep their feet on the ground by searching for the spot (TA: Enhanced's
/// Cavor, TA: Escalation's walking cruisers, Total Mayhem's Amphibious Construction Sub) take
/// `XZ_ATAN(spot - foot) > 16380 AND < 49140` for "the spot is ahead of the foot" and
/// `ATAN(spot_y - foot_y, distance) < 16380` for "it is above it": with angles from
/// -32768 they never found the ground and held their legs up in the air. Transports' unloading
/// arms (TA: Escalation's, TA: Enhanced's SpiderBot) take 32768 and up as the other half turn.
/// Aims pick their guns by the heading's quarter (Total Mayhem's shipyards and flagships:
/// `heading > 24575 AND <= 40959` for one behind) or keep a gun to its arc (TA: Escalation's
/// `heading > 16384 AND < 49152`, behind), and the SpiderBot's laser stops at 50 degrees down
/// (`pitch > 65536 - <50>`).
pub fn script_angle(a: i32) -> i32 {
    a as u16 as i32
}

/// Read-only information about other units that scripts may query.
#[derive(Clone, Copy)]
pub struct OtherUnit {
    pub pos: FxVec3,
    pub height: Fx,
    /// Its player.
    pub owner: u8,
    /// How much of it is left to build ([`build_percent_left`]).
    pub build_left: i32,
}

impl OtherUnit {
    /// What a script may ask about the unit `u`.
    pub fn of(u: &Unit, types: &crate::defs::UnitTypes) -> OtherUnit {
        let t = types.get(u.type_id);
        OtherUnit { pos: u.model_pos(t), height: t.model.height, owner: u.owner, build_left: build_percent_left(u.build_progress) }
    }
}

/// World and callback requests made by a script, applied by the simulation once
/// the script has run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostRequest {
    /// Script-driven activation changes also invoke Activate/Deactivate.
    Activation { unit: crate::unit::UnitId, on: bool },
    /// Update a building's passable yard cells after the script changes YARD_OPEN.
    Yard { unit: crate::unit::UnitId, open: bool },
    /// Carry `unit` (script id) on COB `piece` (-1 = stowed inside, hidden). `ordered`: for the
    /// load order the transport is about, not of the script's own accord.
    Attach { transport: crate::unit::UnitId, unit: i32, piece: i32, ordered: bool },
    /// Set `unit` (script id) down where it `stands` then: the ground nearest where it hung as the
    /// script let it go.
    Drop { transport: crate::unit::UnitId, unit: i32, stands: FxVec3 },
}

/// A unit aboard another, as the other's script may set it down.
#[derive(Clone, Copy, Debug)]
pub struct Passenger {
    pub transport: crate::unit::UnitId,
    /// The model piece it hangs from (none: stowed inside).
    pub piece: Option<usize>,
    pub type_id: usize,
}

impl Passenger {
    /// What the script of the unit carrying `u` may ask about it.
    pub fn of(u: &Unit) -> Option<Passenger> {
        Some(Passenger { transport: u.carried_by?, piece: u.carry_piece, type_id: u.type_id })
    }
}

pub struct UnitHost<'a> {
    pub unit: &'a mut Unit,
    pub requests: &'a mut Vec<HostRequest>,
    pub unit_type: &'a UnitType,
    pub world: &'a World,
    pub events: &'a mut Vec<SimEvent>,
    pub now_ms: i64,
    /// Lookup of other units by script id.
    pub lookup: &'a dyn Fn(i32) -> Option<OtherUnit>,
    /// The highest script id a unit may have by now (`MAX_ID`, [`crate::sim::Sim::highest_id`]).
    pub max_id: i32,
    /// The players allied with the unit's, its own among them (bit n: player n), for
    /// `UNIT_ALLIED`.
    pub allies: u64,
    /// Another unit's place aboard, by its script id.
    pub passenger: &'a dyn Fn(i32) -> Option<Passenger>,
    /// The ground nearest a place that a unit of a type can be set down on, if any is near.
    pub ground_for: &'a dyn Fn(usize, FxVec3) -> Option<FxVec3>,
    /// Whom the script has let go in this run (their script ids), and where each will stand.
    pub let_go: Vec<(i32, FxVec3)>,
}

impl UnitHost<'_> {
    /// Where the unit's passenger of that script id is by now: where it will stand, let go in this
    /// run, else where the piece it hangs from is (the one its script put it on last). None for a
    /// unit that is no passenger of it.
    fn passenger_at(&self, instance: &CobInstance, unit: i32) -> Option<FxVec3> {
        let p = (self.passenger)(unit).filter(|p| p.transport == self.unit.id)?;
        if let Some(&(_, at)) = self.let_go.iter().find(|g| g.0 == unit) {
            return Some(at);
        }
        let put_on = self.requests.iter().rev().find_map(|r| match *r {
            HostRequest::Attach { transport, unit: u, piece, .. } if transport == p.transport && u == unit => Some(piece),
            _ => None,
        });
        let piece = match put_on {
            Some(cob_piece) => usize::try_from(cob_piece).ok().and_then(|p| instance.program.piece_map.get(p).copied().flatten()),
            None => p.piece,
        };
        Some(piece.map_or(self.unit.pos, |piece| piece_world_position(self.unit, self.unit_type, Some(instance), piece)))
    }
}

/// Where a script's piece is in the world.
fn piece_pos(unit: &Unit, unit_type: &UnitType, instance: &CobInstance, cob_piece: i32) -> Option<FxVec3> {
    let mp = instance.program.piece_map.get(usize::try_from(cob_piece).ok()?).copied().flatten()?;
    Some(piece_world_position(unit, unit_type, Some(instance), mp))
}

/// The unit a script runs for, and what it may ask about the others: what a `get` reads, for
/// [`UnitHost`] and [`TrialHost`] alike.
struct Asked<'a> {
    unit: &'a Unit,
    unit_type: &'a UnitType,
    world: &'a World,
    lookup: &'a dyn Fn(i32) -> Option<OtherUnit>,
    max_id: i32,
    allies: u64,
}

impl Asked<'_> {
    fn piece_pos(&self, instance: &CobInstance, cob_piece: i32) -> Option<FxVec3> {
        piece_pos(self.unit, self.unit_type, instance, cob_piece)
    }

    fn get_value(&self, instance: &CobInstance, id: i32, args: [i32; 4]) -> i32 {
        use value::*;
        let u = self.unit;
        match id {
            ACTIVATION => u.activated as i32,
            STANDING_MOVE_ORDERS => u.move_state as i32,
            STANDING_FIRE_ORDERS => u.fire_state as i32,
            HEALTH => u.health_percent(self.unit_type),
            IN_BUILD_STANCE => u.in_build_stance as i32,
            BUSY => u.busy as i32,
            PIECE_XZ => self.piece_pos(instance, args[0]).map_or(0, |p| pack_xz(p.x, p.z)),
            PIECE_Y => self.piece_pos(instance, args[0]).map_or(0, |p| p.y.to_cob()),
            UNIT_XZ => {
                if args[0] == u.id.script_id() || args[0] == 0 {
                    pack_xz(u.pos.x, u.pos.z)
                } else {
                    (self.lookup)(args[0]).map_or(0, |o| pack_xz(o.pos.x, o.pos.z))
                }
            }
            UNIT_Y => {
                if args[0] == u.id.script_id() || args[0] == 0 {
                    u.model_pos(self.unit_type).y.to_cob()
                } else {
                    (self.lookup)(args[0]).map_or(0, |o| o.pos.y.to_cob())
                }
            }
            UNIT_HEIGHT => {
                if args[0] == u.id.script_id() || args[0] == 0 {
                    self.unit_type.model.height.to_cob()
                } else {
                    (self.lookup)(args[0]).map_or(0, |o| o.height.to_cob())
                }
            }
            // The heading, relative to the unit's, that points a piece along -(dx, dz): TA's
            // boom transports aim with XZ_ATAN(piece - target) (see docs/FORMATS.md). As TA
            // gives it, 0..65535 ([`script_angle`]).
            XZ_ATAN => {
                let (dx, dz) = unpack_xz(args[0]);
                script_angle(atan2(-dx, -dz) - u.heading)
            }
            XZ_HYPOT => {
                let (dx, dz) = unpack_xz(args[0]);
                FxVec3::new(dx, Fx::ZERO, dz).length_xz().to_cob()
            }
            // ATAN(a, b): the angle of a over b (a slope: a up, b along), 0..65535 too: a slope
            // down is just short of a whole turn, not negative ([`script_angle`]).
            ATAN => script_angle(atan2(Fx(args[0] as i64), Fx(args[1] as i64))),
            HYPOT => {
                // (Squares of two i32s overflow an i64 together; the root saturates.)
                let (a, b) = (args[0] as i128, args[1] as i128);
                crate::fixed::isqrt_u128((a * a + b * b) as u128).min(i32::MAX as u128) as i32
            }
            GROUND_HEIGHT => {
                let (x, z) = unpack_xz_near(args[0], u.pos);
                self.world.height_at(x, z).to_cob()
            }
            BUILD_PERCENT_LEFT => build_percent_left(u.build_progress),
            YARD_OPEN => u.yard_open as i32,
            BUGGER_OFF => 0,
            ARMORED => u.armored as i32,
            VETERAN_LEVEL => u.kills.saturating_mul(100).min(i32::MAX as u64) as i32,
            UNIT_CLOAKED => u.cloak_on as i32,
            IMMOBILE => u.immobile as i32,
            TARGET_ID => match usize::try_from(args[0] - 1).ok().and_then(|k| u.weapons.get(k)) {
                Some(w) => match w.target {
                    Some(crate::unit::Target::Unit(id)) => id.script_id(),
                    None => -1,
                    Some(crate::unit::Target::Ground(_)) => -2,
                    Some(crate::unit::Target::Projectile(_)) => -3,
                },
                None => -4,
            },
            // Script ids are the units' places, from 1.
            MIN_ID => 1,
            MAX_ID => self.max_id,
            MY_ID => u.id.script_id(),
            UNIT_TEAM | UNIT_BUILD_PERCENT_LEFT | UNIT_ALLIED | UNIT_IS_ON_THIS_COMP => {
                // The unit asked about (no id, as with UNIT_XZ: the unit itself); no unit there:
                // 0 to every question.
                let (owner, left) = if args[0] == u.id.script_id() || args[0] == 0 {
                    (u.owner, build_percent_left(u.build_progress))
                } else {
                    match (self.lookup)(args[0]) {
                        Some(o) => (o.owner, o.build_left),
                        None => return 0,
                    }
                };
                match id {
                    UNIT_TEAM => owner as i32,
                    UNIT_BUILD_PERCENT_LEFT => left,
                    UNIT_ALLIED => (self.allies >> owner.min(63) & 1) as i32,
                    // TA's engine ran each player's units on that player's computer, and scripts
                    // made changes there alone (taking a unit on, letting it go). Every computer
                    // plays the whole battle here, and makes the change in its own copy, as the
                    // owner's did in TA. So a unit's own player's units are this computer's, as they
                    // were to its script there, and another player's are not (Total Mayhem's
                    // multi-lifters ask only this of who stands round them, and counted aboard an
                    // enemy they had not taken).
                    _ => (owner == u.owner) as i32,
                }
            }
            _ => 0,
        }
    }
}

impl CobHost for UnitHost<'_> {
    fn now_ms(&self) -> i64 {
        self.now_ms
    }

    /// (The unit's own random numbers: see [`Unit::rng`].)
    fn random(&mut self, lo: i32, hi: i32) -> i32 {
        self.unit.rng.range_i32(lo, hi)
    }

    fn get_value(&mut self, instance: &CobInstance, id: i32, args: [i32; 4]) -> i32 {
        // Where a passenger of its own is, a script asks to know whether it let go: TA:
        // Escalation's transports put a unit out on an arm, drop it, draw the arm in and look
        // whether it came along (there was no ground for it: they take it back inside and try the
        // next place). So it is told where it is by now, not at the start of the tick.
        if matches!(id, value::UNIT_XZ | value::UNIT_Y) && !self.unit.cargo.is_empty() && let Some(at) = self.passenger_at(instance, args[0]) {
            return if id == value::UNIT_XZ { pack_xz(at.x, at.z) } else { at.y.to_cob() };
        }
        Asked { unit: self.unit, unit_type: self.unit_type, world: self.world, lookup: self.lookup, max_id: self.max_id, allies: self.allies }.get_value(instance, id, args)
    }

    fn set_value(&mut self, id: i32, v: i32) {
        use value::*;
        let u = &mut *self.unit;
        match id {
            ACTIVATION => {
                if u.activated != (v != 0) {
                    u.activated = v != 0;
                    self.requests.push(HostRequest::Activation { unit: u.id, on: u.activated });
                }
            }
            STANDING_MOVE_ORDERS => u.move_state = v.clamp(0, 2) as u8,
            STANDING_FIRE_ORDERS => u.fire_state = v.clamp(0, 2) as u8,
            IN_BUILD_STANCE => u.in_build_stance = v != 0,
            BUSY => u.busy = v != 0,
            YARD_OPEN => {
                if u.yard_open != (v != 0) {
                    u.yard_open = v != 0;
                    self.requests.push(HostRequest::Yard { unit: u.id, open: u.yard_open });
                }
            }
            ARMORED => u.armored = v != 0,
            UNIT_CLOAKED => u.cloak_on = v != 0,
            IMMOBILE => u.immobile = v != 0,
            _ => {}
        }
    }

    fn attach_unit(&mut self, unit: i32, piece: i32, ordered: bool) {
        // Let go and taken on again in one breath, it only changes its piece (a building puts the
        // module it holds on its pad anew each time it has built something).
        if let Some(i) = self.let_go.iter().position(|g| g.0 == unit) {
            self.let_go.remove(i);
            let me = self.unit.id;
            self.requests.retain(|r| !matches!(*r, HostRequest::Drop { transport, unit: u, .. } if transport == me && u == unit));
        }
        self.requests.push(HostRequest::Attach { transport: self.unit.id, unit, piece, ordered });
    }

    fn drop_unit(&mut self, instance: &CobInstance, unit: i32, ordered: bool) {
        // Only a passenger of its own, and once. (Some scripts let go of every id there is, one
        // after another: TA: Escalation's mobile gates as they set off.)
        let Some(p) = (self.passenger)(unit).filter(|p| p.transport == self.unit.id) else { return };
        if self.let_go.iter().any(|g| g.0 == unit) {
            return;
        }
        // What an order had it set down, only while that order stands: an unloading animation may
        // finish after Stop, another order or its end.
        if ordered && (self.unit.dead || !matches!(self.unit.orders.front(), Some(crate::unit::Order::Unload(_)))) {
            return;
        }
        // One that unloads as its fire orders say, while they say so (or as it dies): it sets
        // everyone down in one go, and looks at them only before the next.
        if crate::sim::ferry::by_script(self.unit, self.unit_type) && self.unit.fire_state != crate::sim::ferry::UNLOAD && !self.unit.dead {
            return;
        }
        // Where there is no ground for it, it stays aboard, and the script sees that it did.
        let Some(at) = self.passenger_at(instance, unit) else { return };
        let Some(stands) = (self.ground_for)(p.type_id, at) else { return };
        self.let_go.push((unit, stands));
        self.requests.push(HostRequest::Drop { transport: self.unit.id, unit, stands });
    }

    fn explode(&mut self, instance: &CobInstance, piece: usize, flags: i32) {
        let Some(model_piece) = instance.program.piece_map.get(piece).copied().flatten() else { return };
        let pos = piece_world_position(self.unit, self.unit_type, Some(instance), model_piece);
        self.events.push(SimEvent::PieceExplode {
            unit: self.unit.id,
            type_id: self.unit.type_id,
            model_piece,
            pos,
            heading: self.unit.heading,
            flags,
        });
    }

    fn emit_sfx(&mut self, instance: &CobInstance, piece: usize, kind: i32) {
        if let Some(pos) = piece_pos(self.unit, self.unit_type, instance, piece as i32) {
            self.events.push(SimEvent::Sfx { unit: self.unit.id, pos, kind });
        }
    }

    /// `play-sound`: the script's sound, told for the speakers (nothing of the battle changes).
    fn play_sound(&mut self, sound: i32) {
        self.events.push(SimEvent::ScriptSound { unit: self.unit.id, sound });
    }
}

/// The host of a function tried on a copy of a unit's script ([`CobInstance::trial`]): it answers
/// what the script asks as the unit's own host does, from a copy of the unit's random numbers, and
/// does nothing: no value set, no flash, effect or sound, nothing attached or dropped. (Where a
/// weapon's fire function puts the piece its shot leaves from: `Sim::fire`.)
pub struct TrialHost<'a> {
    pub unit: &'a Unit,
    pub unit_type: &'a UnitType,
    pub world: &'a World,
    pub now_ms: i64,
    pub lookup: &'a dyn Fn(i32) -> Option<OtherUnit>,
    pub max_id: i32,
    pub allies: u64,
    pub rng: crate::rng::Rng,
}

impl CobHost for TrialHost<'_> {
    fn now_ms(&self) -> i64 {
        self.now_ms
    }

    fn random(&mut self, lo: i32, hi: i32) -> i32 {
        self.rng.range_i32(lo, hi)
    }

    fn get_value(&mut self, instance: &CobInstance, id: i32, args: [i32; 4]) -> i32 {
        Asked { unit: self.unit, unit_type: self.unit_type, world: self.world, lookup: self.lookup, max_id: self.max_id, allies: self.allies }.get_value(instance, id, args)
    }

    fn set_value(&mut self, _id: i32, _value: i32) {}

    fn explode(&mut self, _instance: &CobInstance, _piece: usize, _flags: i32) {}

    fn emit_sfx(&mut self, _instance: &CobInstance, _piece: usize, _kind: i32) {}
}
