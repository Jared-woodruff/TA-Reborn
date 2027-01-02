//! Units, orders and players.

use std::collections::VecDeque;

use crate::cob::CobInstance;
use crate::defs::UnitType;
use crate::fetch::fetch_list;
use crate::fixed::{Fx, FxVec3, rotate_x, rotate_y, rotate_z, wrap_angle};
use crate::rng::Rng;

pub use ta_ai_api::{BuildJob, Order, SelfJob, SelfWork, Target, UnitId};

/// Most players a game can have: per-player sets (who sees through a cloak, which players
/// have units in a cell of the unit grid, a player's enemies) are `u64` bit masks.
pub const MAX_PLAYERS: usize = 64;

/// A player's bit in a per-player mask (none for players past [`MAX_PLAYERS`]).
#[inline]
pub fn player_bit(player: u8) -> u64 {
    1u64.checked_shl(player as u32).unwrap_or(0)
}

/// How long a target gone out of sight and radar is fired on while it goes on moving (ticks: ten seconds).
pub(crate) const CONTACT_TICKS: u16 = 300;

/// Per-weapon runtime state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponState {
    pub reload: u32,
    pub target: Option<Target>,
    /// The newest aim the script answered (for the current target) said yes, and the target is
    /// still about where it was aimed at then (`Sim::aim_weapon`).
    pub aimed: bool,
    /// The solution (heading, pitch) that yes was given for; none if the script's last answer was no.
    pub aim_yes: Option<(i16, i16)>,
    /// The solution the newest aim was asked with, and when. (Angles, 65536 to a circle, in the sixteen
    /// bits they need: a unit is copied whole every tick.)
    pub aim_heading: i16,
    pub aim_pitch: i16,
    pub last_aim_tick: u32,
    /// The script was asked to aim since the weapon last fired, or since its target changed:
    /// it is asked again after every shot, as TA did (turrets rest twice the reload time after
    /// their last aim, `SetMaxReloadTime`, so a gun firing on keeps its aim).
    pub aim_asked: bool,
    pub burst_left: u32,
    pub burst_timer: u32,
    /// How long yet its target is fired on out of its side's sight and radar (ticks of that target's
    /// being on the move, `Sim::keeps_contact`): all there is of it ([`CONTACT_TICKS`]) while it is
    /// seen, and when it hits the unit from out of sight; none for one never seen, a radar contact
    /// an order names.
    pub contact: u16,
    /// A target the ground hides from this weapon's shots, passed over by automatic
    /// targeting until the tick given.
    pub blocked: Option<(UnitId, u64)>,
    /// The last look for friends in the way of a shot at a target: the target, the tick it
    /// holds until, and whether the way was clear.
    pub friend_check: Option<(Target, u64, bool)>,
}

impl WeaponState {
    /// Whether it may fire its next shot: a burst under way, when its burst's pace allows
    /// (`burstrate`, however short its reload: a reload of a tenth of a second let the rest of a
    /// burst out a tick apart); else when it has reloaded.
    pub fn ready(&self) -> bool {
        if self.burst_left > 0 { self.burst_timer == 0 } else { self.reload == 0 }
    }
}

copied_in_place! {
/// The states of a unit's weapons by slot ([`ta_data::unit::MAX_WEAPONS`]). Most units have one weapon
/// or two: a slot nothing has touched reads as it starts, and takes no room. (A battle's units are
/// walked over many times a tick, and copied whole each tick.)
#[derive(Debug, Default)]
pub struct WeaponStates {
    first: WeaponState,
    more: Vec<WeaponState>,
}
}

/// A slot's state as it starts.
static FRESH: WeaponState = WeaponState {
    reload: 0,
    target: None,
    aimed: false,
    aim_yes: None,
    aim_heading: 0,
    aim_pitch: 0,
    last_aim_tick: 0,
    contact: 0,
    aim_asked: false,
    burst_left: 0,
    burst_timer: 0,
    blocked: None,
    friend_check: None,
};

impl WeaponStates {
    /// The slots touched so far: those past them are as they started.
    pub fn len(&self) -> usize {
        1 + self.more.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Those of the slots touched so far, from the first.
    pub fn iter(&self) -> impl Iterator<Item = &WeaponState> {
        std::iter::once(&self.first).chain(&self.more)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut WeaponState> {
        std::iter::once(&mut self.first).chain(&mut self.more)
    }

    /// Every slot's.
    pub fn all(&self) -> impl Iterator<Item = &WeaponState> {
        self.iter().chain(std::iter::repeat(&FRESH)).take(ta_data::unit::MAX_WEAPONS)
    }

    /// Slot `slot`'s, where a unit has such a slot.
    pub fn get(&self, slot: usize) -> Option<&WeaponState> {
        (slot < ta_data::unit::MAX_WEAPONS).then(|| &self[slot])
    }

    /// Slot `slot`'s to change, where it has been touched.
    pub fn touched_mut(&mut self, slot: usize) -> Option<&mut WeaponState> {
        if slot == 0 { Some(&mut self.first) } else { self.more.get_mut(slot - 1) }
    }
}

impl std::ops::Index<usize> for WeaponStates {
    type Output = WeaponState;

    fn index(&self, slot: usize) -> &WeaponState {
        assert!(slot < ta_data::unit::MAX_WEAPONS);
        if slot == 0 { &self.first } else { self.more.get(slot - 1).unwrap_or(&FRESH) }
    }
}

impl std::ops::IndexMut<usize> for WeaponStates {
    fn index_mut(&mut self, slot: usize) -> &mut WeaponState {
        assert!(slot < ta_data::unit::MAX_WEAPONS);
        if slot == 0 {
            return &mut self.first;
        }
        if self.more.len() < slot {
            self.more.resize(slot, FRESH);
        }
        &mut self.more[slot - 1]
    }
}

/// A unit's figures with the enhancements it has installed (its type's with each one's added: see
/// `sim/enhance.rs`), where it has any; [`Unit`]'s accessors give its type's otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Boost {
    pub max_health: Fx,
    /// Ticks it takes to mend 100 hit points (none: it does not).
    pub heal_ticks: u64,
    pub work_rate: u64,
    pub worker_rate: Fx,
    pub sight: Fx,
    pub radar: Fx,
    pub sonar: Fx,
    /// The weapon in each slot.
    pub weapons: [Option<usize>; ta_data::unit::MAX_WEAPONS],
    pub stockpile: bool,
    /// Its menu, and all it may be ordered to build.
    pub build_options: Vec<usize>,
    pub ai_build_options: Vec<usize>,
    /// Its cloak, as `UnitType`'s def gives one (energy a second, on the move, seen within).
    pub cloak: Option<(Fx, Fx, Fx)>,
    pub stealth: bool,
    /// Its jamming, stealth fields, remote viewing and aura: its type's, and the widest and
    /// strongest its enhancements give (`crate::defs::Abilities`, no toggle).
    pub abilities: crate::defs::Abilities,
    /// What it makes a tick (its type's and its enhancements'), and its enhancements' upkeep a
    /// tick, paid while they are installed.
    pub metal_make: Fx,
    pub energy_make: Fx,
    pub upkeep: Fx,
}

/// What the buildings of its player beside a building give it (Supreme Commander's adjacency:
/// `sim/adjacency.rs`), summed: the share each of its figures changes by, and who gives it what.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adjacency {
    /// The share added to each figure (by [`ta_data::AdjacencyAffect::index`]): the sum of what
    /// its neighbours give it.
    pub change: [Fx; ADJACENCY_AFFECTS],
    /// The neighbours whose bonuses it takes, by slot, each with the figures it changes (a bit for
    /// each affect's index).
    pub from: Vec<(UnitId, u8)>,
}

/// How many figures adjacency changes ([`ta_data::AdjacencyAffect::ALL`]).
pub const ADJACENCY_AFFECTS: usize = ta_data::AdjacencyAffect::ALL.len();

impl Adjacency {
    /// What a figure is multiplied by: one and the shares its neighbours add, never below none.
    #[inline]
    pub fn factor(&self, affect: ta_data::AdjacencyAffect) -> Fx {
        (Fx::ONE + self.change[affect.index()]).max(Fx::ZERO)
    }
}

/// A construction aircraft's sway round what it builds, facing it (`Sim::drift_round`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drift {
    /// What it sways round.
    pub target: UnitId,
    /// The tick the sway began.
    pub since: u64,
    /// The last tick it swayed: a sway not kept up begins again where the aircraft is.
    pub last: u64,
    /// Where round what it builds the sway began (a heading from it) and how far out.
    pub angle: i32,
    pub distance: Fx,
    /// The way it sways first: 1 anticlockwise seen from above, -1 clockwise.
    pub side: i8,
}

/// A gunship's strafe round what it fires on, its nose kept on it (`sim/strafe.rs`): the leg it
/// slides along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strafe {
    /// What it strafes round.
    pub target: Target,
    /// Where the leg ends: a heading from what it strafes round (on its circle round it).
    pub bearing: i32,
    /// The way it goes along the leg (a heading): on to the next, it keeps the part of its speed
    /// that lies along the new way.
    pub way: i32,
}

/// A unit made by a factory with ways out (`UnitType::exits`, Supreme Commander's roll-off
/// points): the way it is built facing and leaves by, and once it is let go its way on the
/// factory's floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollOff {
    /// The factory's way out (an index of its type's `exits`).
    pub exit: u8,
    /// Once it is let go, its way out on the factory's floor.
    pub way: Option<Way>,
}

/// A unit's way out of a factory once it is let go ([`RollOff::way`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    /// Where it set off from: the pad, at the pad's height.
    pub from: FxVec3,
    /// Where the way ends, on the ground.
    pub to: FxVec3,
    /// Pixels along the way: the pad's height kept to the first, the ground reached at the
    /// second.
    pub ramp: (Fx, Fx),
}

impl Way {
    /// How high the factory's floor stands at `p` on the way out, `ground` the ground's height
    /// there: the pad's as far as the ramp's top (measured along the way), down evenly to the
    /// ground at its foot; none past it (or for a way of no length), only the ground.
    pub fn floor(&self, p: FxVec3, ground: Fx) -> Option<Fx> {
        let along = (self.to - self.from).xz();
        let length = along.length_xz();
        if length <= Fx::ZERO {
            return None;
        }
        let d = (p - self.from).xz().dot(along) / length;
        let (top, foot) = self.ramp;
        if d <= top {
            Some(self.from.y)
        } else if d >= foot {
            None
        } else {
            Some(self.from.y + (ground - self.from.y) * ((d - top) / (foot - top)))
        }
    }
}

/// Why a factory that builds standing (`UnitType::build_standing`) holds its production: the unit
/// on it waits, none is started and none let go (`sim/mobile_factory.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildHold {
    /// It is on its way (or has a way being planned), or still rolling.
    Moving,
    /// It walks or drives, and stands on the sea bed (Supreme Commander's Fatboy builds nothing
    /// under the water).
    SeaBed,
    /// Free to build, its script told `StartBuilding`: it waits for the script to raise its build
    /// stance (`INBUILDSTANCE`), as a factory's yard opens before it starts a unit (the Fatboy's
    /// bay opening). Only one whose script has a `StartBuilding` waits so.
    Readying,
}

/// Ticks a driven unit waits for its owner's next input before it is let go (three seconds): the
/// view sends one whenever its input changes and once a second besides, so only a player gone, or
/// a game that stopped sending, lets it go this way.
pub const DIRECT_CONTROL_TICKS: u64 = 90;

/// Ticks a pull of a driven unit's trigger waits for a weapon to fire (a fifth of a second over
/// half of one): its gun still coming round to the sight fires as it comes on, rather than the
/// click being lost with the next input.
pub const PULL_TICKS: u64 = 18;

/// Ticks a driven Commander's manual-fire weapon (its D-gun) charges for, its second trigger held,
/// before letting the trigger go fires it: a second ([`DirectControl::charge`]).
pub const CHARGE_TICKS: u32 = 30;

/// Ticks such a weapon takes to load after a driven Commander's shot: three seconds, where TA's
/// D-gun loads in about one (ordered to fire, it still does).
pub const COOLDOWN_TICKS: u32 = 90;

/// A driven unit's second trigger (the right mouse button): the second of two weapons, or of
/// more, the one unlike the rest (`Sim::trigger_slots`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AltTrigger {
    /// Not held: a charge under way is given up.
    #[default]
    Off,
    Held,
    /// Let go by the player: a weapon that charged fires. (Apart from `Off`, which the view sends
    /// when the trigger is taken from the player, their window left or the unit let go.)
    Released,
}

impl AltTrigger {
    /// Whether it is held.
    pub fn down(self) -> bool {
        matches!(self, AltTrigger::Held)
    }
}

/// What a driven unit's second trigger does (`Sim::alt_fire`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AltFire {
    /// Fires at once, and on while it is held.
    Trigger,
    /// Charges while it is held and fires as it is let go, charged ([`CHARGE_TICKS`]): a Commander's
    /// D-gun, cooling down after its shot ([`COOLDOWN_TICKS`]). Without the energy for the shot it does
    /// not charge, and a charge under way is lost.
    Charge,
}

/// A player's hands on a unit they drive (`Command::DirectControl`, from the first-person view).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DirectInput {
    /// How hard ahead (positive) or astern (negative), in hundredths of its top speed
    /// ([`DirectInput::FULL`]; astern it goes at half its top speed at the most): a key gives it
    /// all, a pad's stick pushed part way a share.
    pub throttle: i8,
    /// The hull turning right (1), left (-1) or neither (0), steered by hand (no `course`).
    pub turn: i8,
    /// The world's heading the hull is to come round to (TA's angle units): it turns that way at
    /// its turn rate and no further, slower the further it faces from it (`Sim::direct_step`);
    /// none, `turn` steers it. The first-person view sends the way the player would go, worked
    /// out from where they look.
    pub course: Option<i32>,
    /// Where the sight looks: the world's heading (TA's angle units, -32768..32767)...
    pub heading: i32,
    /// ...and its pitch above the level (-16384..16384, straight down to straight up).
    pub pitch: i32,
    /// The trigger held (or clicked since the last input).
    pub fire: bool,
    /// The second trigger.
    pub alt: AltTrigger,
    /// How high over the unit's place the sight's line passes it ([`DirectInput::EYE`]ths of a world
    /// pixel): the player looks from over the guns, and what is on the sight is on this line, not on
    /// one from a gun. None: the guns' own lines are taken for it.
    pub eye: Option<i32>,
}

impl DirectInput {
    /// A throttle all the way ahead (or, negative, astern).
    pub const FULL: i8 = 100;
    /// The parts of a world pixel [`DirectInput::eye`] is told in, and the most it may be.
    pub const EYE: i32 = 4;
    pub const EYE_MOST: i32 = 4096 * Self::EYE;
}

/// [`DirectInput`] as the simulations before 113 laid it out, as their records keep it (record
/// version 47 did not change when it took its `course`): no course, and the throttle a whole
/// step, 1 ahead and -1 astern.
#[derive(serde::Serialize, serde::Deserialize)]
struct DirectInputV112 {
    throttle: i8,
    turn: i8,
    heading: i32,
    pitch: i32,
    fire: bool,
}

/// [`DirectInput`] as simulations 113 to 140 laid it out: without its second trigger, nor the height
/// of its sight.
#[derive(serde::Serialize, serde::Deserialize)]
struct DirectInputV140 {
    throttle: i8,
    turn: i8,
    course: Option<i32>,
    heading: i32,
    pitch: i32,
    fire: bool,
}

/// How a record lays out its commands' [`DirectInput`]s ([`with_input_layout`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputLayout {
    /// Before simulation 113: no course, the throttle a whole step.
    BeforeCourse,
    /// Simulations 113 to 140: no second trigger, nor height of the sight.
    BeforeAlt,
    #[default]
    Today,
}

thread_local! {
    /// What [`with_input_layout`] has said for what this thread reads or writes.
    static INPUT_LAYOUT: std::cell::Cell<InputLayout> = const { std::cell::Cell::new(InputLayout::Today) };
}

/// Runs `f`, a record being read or written, with the [`DirectInput`]s of its commands laid out as
/// `layout` says. (The network's are always today's.)
pub fn with_input_layout<R>(layout: InputLayout, f: impl FnOnce() -> R) -> R {
    struct Restore(InputLayout);
    impl Drop for Restore {
        fn drop(&mut self) { INPUT_LAYOUT.set(self.0); }
    }
    let _restore = Restore(INPUT_LAYOUT.replace(layout));
    f()
}

/// `Command::DirectControl`'s input, laid out as [`with_input_layout`] says.
pub(crate) mod input_layout {
    use super::{AltTrigger, DirectInput, DirectInputV112, DirectInputV140, INPUT_LAYOUT, InputLayout};
    use serde::{Deserialize, Serialize};

    pub fn serialize<S: serde::Serializer>(input: &Option<DirectInput>, serializer: S) -> Result<S::Ok, S::Error> {
        match INPUT_LAYOUT.get() {
            InputLayout::Today => input.serialize(serializer),
            InputLayout::BeforeAlt => input
                .map(|i| DirectInputV140 { throttle: i.throttle, turn: i.turn, course: i.course, heading: i.heading, pitch: i.pitch, fire: i.fire })
                .serialize(serializer),
            InputLayout::BeforeCourse => input
                .map(|i| DirectInputV112 { throttle: i.throttle.signum(), turn: i.turn, heading: i.heading, pitch: i.pitch, fire: i.fire })
                .serialize(serializer),
        }
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<DirectInput>, D::Error> {
        match INPUT_LAYOUT.get() {
            InputLayout::Today => Option::deserialize(deserializer),
            InputLayout::BeforeAlt => {
                let old = Option::<DirectInputV140>::deserialize(deserializer)?;
                Ok(old.map(|o| DirectInput { throttle: o.throttle, turn: o.turn, course: o.course, heading: o.heading, pitch: o.pitch, fire: o.fire, alt: AltTrigger::Off, eye: None }))
            }
            InputLayout::BeforeCourse => {
                let old = Option::<DirectInputV112>::deserialize(deserializer)?;
                Ok(old.map(|o| DirectInput { throttle: o.throttle.signum() * DirectInput::FULL, turn: o.turn, course: None, heading: o.heading, pitch: o.pitch, fire: o.fire, alt: AltTrigger::Off, eye: None }))
            }
        }
    }
}

/// A unit driven by its owner (`Sim::set_direct_control`): their latest input, held until the next.
#[derive(Clone, Copy, Debug)]
pub struct DirectControl {
    /// The piece the unit's first weapon fires from (its query's answer), found on its first tick
    /// driven: where the view's sight is drawn from.
    pub aim_piece: Option<usize>,
    pub player: u8,
    pub input: DirectInput,
    /// The tick it is let go at unless another input comes first ([`DIRECT_CONTROL_TICKS`]).
    pub expires: u64,
    /// A pull of the trigger not yet fired (an input's `fire` came on): until the tick it lapses
    /// at ([`PULL_TICKS`] on), or a weapon fires (`Sim::direct_weapons`).
    pub pull: Option<u64>,
    /// A pull of the second trigger not yet fired, as `pull`: from its press, or, for a weapon that
    /// charges, from its release.
    pub alt_pull: Option<u64>,
    /// Ticks the second trigger has been held charging its weapon, [`CHARGE_TICKS`] at the most
    /// (none unless it charges: [`AltFire::Charge`]).
    pub charge: u32,
}

/// What a unit's attack order is after, one that can move, as its side last had it in sight or on
/// radar: where the unit goes on to once it is lost (`Sim::lose_contact`), never where it has got to
/// by then. Or what a plane came upon itself on an attack-move or a patrol, which it comes round for
/// (`Sim::come_round`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quarry {
    pub unit: UnitId,
    /// Where it was last seen; once it is lost, where the unit looks for it now.
    pub at: FxVec3,
    /// Lost: an attack-move to `at` stands in the order's place, until it is found again or the unit
    /// has looked for it (`Sim::seek_quarry`).
    pub lost: bool,
    /// A plane looking for it: on its way in at `at`, past which it has looked.
    pub run_in: bool,
    /// The order was to fire by hand (`Order::ManualFire`), and is again once the target is found.
    pub manual: bool,
    /// How many places it has been looked for at in vain (`Sim::look_further`).
    pub looks: u8,
    /// No order's: what a plane came upon on its own way, which goes on once it is done with it.
    pub on_the_way: bool,
}

impl Quarry {
    /// Whether `order` is the attack order on it, or the attack-move in that one's place, or the way a
    /// plane came upon it.
    pub(crate) fn is_of(&self, order: Option<&Order>) -> bool {
        match order {
            Some(Order::Fight(_) | Order::Patrol(_)) if self.on_the_way => true,
            Some(Order::Attack(Target::Unit(t)) | Order::ManualFire(Target::Unit(t))) => *t == self.unit,
            Some(Order::Fight(p)) => self.lost && *p == self.at,
            _ => false,
        }
    }
}

/// Where a unit's side last had in sight or on radar an enemy unit that can move and that one of its
/// orders is to attack: what is known of it when that order's turn comes (`Sim::lose_contact`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub unit: UnitId,
    pub at: FxVec3,
    /// The way it was going, in pixels a tick.
    pub going: FxVec3,
}

copied_in_place! {
/// What a unit knows of where the targets of its attack orders went, and an aircraft of where it was sent
/// from: a box of its own ([`Unit::trail`]), for the few that have any of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Trail {
    /// Where the targets of its attack orders were last seen, those that can move (an order queued
    /// behind others too: `Sim::keep_sightings`).
    pub sightings: Vec<Sighting>,
    /// An aircraft: where it last stood when it was given an order, and flies back to when it has
    /// looked for its target in vain (`Sim::look_further`).
    pub post: Option<FxVec3>,
    /// Once its [`Quarry`] is lost, the first place that was looked for at: an aircraft looks on either
    /// side of it.
    pub first: FxVec3,
    /// The way its quarry was going when it was last seen, in pixels a tick (none: it stood).
    pub going: FxVec3,
}
}

copied_in_place! {
/// What few units have at any one time, in a box of its own ([`Unit::unusual`]): every unit's orders look for most of it
/// each tick, and every unit is copied each tick (`copied.rs`).
#[derive(Debug, Default)]
pub struct Unusual {
    /// Driven by its owner from the first-person view: their input, its orders waiting meanwhile
    /// (given up once it is driven off).
    pub direct_control: Option<DirectControl>,
    /// What it builds on itself now (an upgrade into another type, an enhancement), and how far
    /// along.
    pub self_work: Option<SelfWork>,
    /// The place it views from afar this tick (`Order::RemoteView`, paid for: `sim/remote_view.rs`).
    pub remote_view: Option<FxVec3>,
    /// Its teleport's charge under way (`Order::Teleport`: `sim/teleport.rs`).
    pub teleport: Option<crate::sim::teleport::Charge>,
    /// The closing point of a patrol queued behind orders that don't say where they end, as
    /// guessed when it was given: made where the unit is as it sets out on the patrol
    /// (`Sim::update_patrol_order`).
    pub patrol_guess: Option<FxVec3>,
    /// Capture progress 0..=1 accumulated by enemy capturers, and the ticks of work behind it
    /// (`Sim::update_capture_order`), out of those capturing it takes: worked out as the last
    /// capture of it began (`sim::work_times::capture_ticks`), 0 before any, and once it has
    /// changed sides.
    pub capture_progress: Fx,
    pub capture_work: u64,
    pub capture_total: u64,
    /// How a weapon that takes over brought it to its side (`combat/takeover.rs`).
    pub taken: Option<Taken>,
    /// The squad it is of, by that one's first unit, and the one it is making, a factory
    /// (`sim/squads.rs`).
    pub squad: Option<UnitId>,
    pub squad_made: Option<crate::sim::squads::SquadMade>,
    /// Gone into a wreck this tick, and counted out of its side's units then: not again as the tick ends
    /// (`Sim::remove_dead`).
    pub counted_out: bool,
}
}

/// What a weapon that takes over (`captureonkill`) leaves with the units it brought to its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    /// The weapon, of the unit it hit (none: one that came along with that, its cargo, its drone).
    pub weapon: Option<usize>,
    /// The tick it was hit on.
    pub since: u64,
    /// Whose colours it goes on wearing, where the weapon leaves it those it had (`capturecolors`).
    pub colors: Option<u8>,
}

copied_in_place! {
/// A unit. Its fields lie in memory in the order they stand in here, those that a pass over all the units reads beside each
/// other: a battle's thousands do not fit the processor's caches, and what is read of each comes from memory line by line
/// (`fetch.rs` asks for it ahead of time). A new field goes among the last, by its alignment: those of eight bytes come
/// before those of four, and single bytes at the end (the test `a_units_busiest_fields_lie_together` holds it to that).
#[repr(C, align(64))]
pub struct Unit {
    // What every pass over all the units reads, in the first three lines of memory (64 bytes each: [`Unit::FIRST`]).
    pub id: UnitId,
    pub type_id: usize,
    pub pos: FxVec3,
    pub health: Fx,
    /// 0..=1; ONE when finished (see [`Unit::set_build_work`]).
    pub build_progress: Fx,
    /// Forward speed in pixels per tick.
    pub speed: Fx,
    /// Stunned by a paralyzer (EMP) weapon until this tick.
    pub paralyzed_until: u64,
    /// Its figures with the enhancements it has installed (none without).
    pub boost: Option<Box<Boost>>,
    /// What the buildings of its player beside it give it (none: nothing, as every unit of TA's).
    pub adjacency: Option<Box<Adjacency>>,
    /// Yaw in TA angle units (0 = facing +z/south).
    pub heading: i32,
    pub owner: u8,
    pub dead: bool,
    /// Taken off the map by the game's set-up (`Sim::remove_unit`), not lost in battle.
    pub removed: bool,
    /// It has been finished (built whole, or put down whole), and is never finished again:
    /// taken apart by its own side it falls back below whole (`build_progress`), and built back
    /// up it is simply whole once more, without a second completion (`Sim::apply_build_power`).
    pub finished: bool,
    /// Death effects (Killed script, wreck, explosion) have been applied.
    pub death_processed: bool,
    pub activated: bool,
    /// The last economy tick charged its upkeep (or it has none): its conditional output (an
    /// extractor's, a metal maker's) came too. Without the energy, neither (`Sim::economy_end`).
    pub upkeep_paid: bool,
    pub busy: bool,
    /// Its script holds it still (`IMMOBILE`: a weapon of Supreme Commander's unpacked that keeps
    /// its unit where it stands, `WeaponUnpackLocksMotion`): it neither moves nor turns, its way
    /// waiting; with somewhere to go, its script is told `StartMoving` so that it packs up and
    /// lets it go (`Sim::ground_step`), firing nothing meanwhile ([`Unit::packing_to_go`]).
    pub immobile: bool,
    /// Aircraft: sitting on the ground (idle aircraft land, as in TA).
    pub landed: bool,
    /// Whether `StartMoving` has been signalled to the script.
    pub moving: bool,
    /// Ready to build (`INBUILDSTANCE`): the work goes on only while it is. A builder with a
    /// `StartBuilding` script has it as its script sets it, as in TA, also between jobs
    /// ([`Unit::stance_is_scripted`]); the game raises and drops a builder's without one.
    pub in_build_stance: bool,
    pub yard_open: bool,
    pub armored: bool,
    /// Fires at will on what its side has on radar or sonar as well as on what it sees: guns a
    /// spotter directs, a scenario's (`radar_guided`: Iron Rain's battery, which a radar post
    /// spots for). Every other unit's fire at will takes on only what its side sees, but where
    /// its player has a targeting facility at work ([`Player::radar_targeting`]).
    pub radar_guided: bool,
    /// The current path stops short of the goal (search budget); re-plan on arrival.
    pub path_partial: bool,
    /// Aircraft: broken off its patrol, attack-move or attack, worn down, for the deck it has
    /// reserved (`air_pad`): its orders wait until it is mended there, or the deck is lost or
    /// switched off (`Sim::start_repair_trip`).
    pub repair_trip: bool,
    /// Aircraft: flying an attack pass (no braking at the pass goal).
    pub air_pass: bool,
    /// Aircraft: past the target, flying the straight run-out before turning back.
    pub pass_runout: bool,
    /// Cloaking: wanted by the player.
    pub cloak_on: bool,
    /// Cloaked this tick (paid for, not just fired).
    pub cloaked: bool,
    /// Its only order is work it found itself (a building that works round it: `RepairPatrol`,
    /// `AssistPatrol`): the player's next order, queued or not, takes its place.
    pub auto_work: bool,
    /// The countdown was started by the player (the unit blows up as `SelfDestructAs`).
    pub self_destruct_manual: bool,
    /// Factories: finished units go back on the end of the queue.
    pub factory_repeat: bool,
    /// Set by its owner to move free of formations (`Command::SetFormation`): sent with a group
    /// under the rule "modern movement", it still goes to its own place in the group's shape, but
    /// at its own speed, not held to the group's pace nor waited for.
    pub free_moving: bool,
    /// A metal maker that switches itself off while the metal store is full
    /// (`Command::SetAutoSwitch`, `sim/auto_switch.rs`), and that it is off for that now.
    pub auto_switch: bool,
    pub auto_off: bool,
    /// Its weapon toggle is on (`[TOGGLE]`, `Command::SetToggle`): its slots are the toggle's
    /// (`sim/toggle.rs`).
    pub toggled: bool,
    pub fire_state: u8,
    pub move_state: u8,
    /// A plane's place in a group sent at one target together: 0 for the first (or one sent
    /// alone), then 1, -1, 2, -2... to either side, where it comes in on its attack runs (the
    /// group fanned out across a front, not in single file: see `Sim::air_attack_pass`).
    pub fan: i8,
    /// Aircraft: the `MoveRate` last signalled (0..3; 255 none yet).
    pub move_rate: u8,
    /// What the script was last told the unit moves over (`SetSFXoccupy`; 255 not yet).
    pub sfx_occupy: u8,
    /// A factory that builds standing, with something to build (on it or queued): why it waits
    /// (none: it builds). Its work's sound and spray stop while it waits.
    pub build_hold: Option<BuildHold>,
    /// Aboard a transport with slots: the slot it holds (`sim/transport.rs`; its `carry_piece` the
    /// slot's piece, which it hangs under).
    pub carry_slot: Option<u8>,
    /// Tick at which the unit self-destructs (defeated players' bases blow up).
    pub self_destruct_at: Option<u64>,
    /// Tick the unit last took damage.
    pub last_hit_tick: u64,
    /// The players whose units are close enough to see through its cloak (a [`player_bit`] each).
    pub revealed_to: u64,
    /// A cloaked one shimmers, for all to see, until this tick after firing.
    pub decloak_until: u64,
    /// The transport this unit rides in.
    pub carried_by: Option<UnitId>,
    /// Factory that is building / releasing this unit.
    pub factory: Option<UnitId>,
    // What its orders, its way, its weapons and its script are at work on, in the next ten ([`Unit::AT_WORK`]).
    pub orders: VecDeque<Order>,
    /// Remaining waypoints (anchor cells) of the current path.
    pub path: Vec<(i32, i32)>,
    /// Until this tick it slips past its own side's units coming the other way (two held up
    /// head on in a gap one unit wide).
    pub squeeze_until: u64,
    pub path_goal: Option<FxVec3>,
    /// Destination as requested by the current order (the path goal may be a reachable
    /// substitute for it).
    pub move_request: Option<FxVec3>,
    pub weapons: WeaponStates,
    /// The nearest it has come to where it is heading now (its goal on the last leg of its route,
    /// else its next waypoint: see `Sim::ground_step`).
    pub approach_best: Fx,
    /// The last tick the crowd pushed it, and the last its own side's units coming the other
    /// way did (`Sim::resolve_collisions`).
    pub jostled_tick: u64,
    pub head_on_tick: u64,
    /// The way to turn to once it stands (its formation's, on arriving; for units that turn
    /// standing).
    pub face: Option<i32>,
    pub cob: Option<CobInstance>,
    /// The random numbers its script draws (its own, from the game's seed and its id: a
    /// script's draws don't depend on any other unit's, so the scripts can run all at once).
    pub rng: Rng,
    /// What few units have: driven by hand, work on themselves, a view from afar, a teleport, a capture under way.
    pub unusual: Option<Box<Unusual>>,
    /// What it knows of where its targets went, and where an aircraft was sent from (most: nothing).
    pub trail: Option<Box<Trail>>,
    /// The formations it is in (the rule "modern movement", `formation.rs`): each one's id
    /// and the place in it its order goes to, one for each group order in its queue.
    pub formations: Vec<(u32, FxVec3)>,
    /// What its attack order is after, as last seen (one that can move; none without such an order).
    pub quarry: Option<Quarry>,
    pub build: Option<BuildJob>,
    /// A repair pad or carrier at work: the aircraft on its deck it is mending (the first, where
    /// it mends more than one), that its nano spray goes to (`Sim::update_air_base`).
    pub mending: Option<UnitId>,
    /// Where an idle unit stood before it went after an attacker (it returns there).
    pub idle_anchor: Option<FxVec3>,
    pub stuck_ticks: u32,
    /// The ticks the crowd has pushed it back since it last came nearer (`approach_best`): a crowd at
    /// the goal, or others on its next waypoint, keep it off.
    pub approach_idle: u32,
    /// Of those, the ticks its own side's units coming the other way pushed it.
    pub head_on_idle: u32,
    /// Terrain tilt (visual and piece positions).
    pub pitch: i32,
    pub roll: i32,
    pub last_attacker: Option<UnitId>,
    // What few units have, or few passes read.
    pub kills: u64,
    /// Experience: kills weighted by the victim's value relative to this unit's.
    pub xp: Fx,
    /// Size of the most recent hit (determines death severity).
    pub last_damage: Fx,
    /// Its shield as it stands (`sim/shield.rs`): none for a unit without one (every unit of TA's),
    /// or before it is first powered.
    pub shield: Option<crate::sim::shield::ShieldState>,
    /// Work done building it, of its type's [`UnitType::build_work`]: `build_progress` is
    /// derived from it (exact, where adding fractions of a tick's work would round to nothing
    /// on huge build times).
    pub build_work: u64,
    /// The last tick one of its own side's builders took work off it, reclaiming it: for a
    /// second after that it is being taken apart (`Sim::being_taken_apart`).
    pub taken_apart_at: Option<u64>,
    /// The last tick a builder worked on it unfinished (or set it down to build): construction
    /// left with nobody at it un-builds after a while, its metal coming back
    /// (`Sim::decay_abandoned_frames`). None for one nobody has worked on (a scene's or a
    /// mission's, placed unfinished).
    pub worked_at: Option<u64>,
    /// Progress on the next missile for its stockpile, 0..1 (from `stockpile_work`).
    pub stockpile_progress: Fx,
    /// The ticks of build power behind the next missile for its stockpile (each a fraction of a tick by
    /// the stall factor, raw 16.16), out of the missile's reload ticks.
    pub stockpile_work: u64,
    /// Work accumulated through a repair cycle, retaining healing below Fx precision.
    pub repair_work: u64,
    /// The metal its side's reclaiming has taken off it so far, paid when it is gone: TA pays
    /// reclaiming at the end, not as the work goes. Lost with it if it dies first.
    pub reclaim_owed: Fx,
    /// The metal adjacency spared its builders (`sim/adjacency.rs`; for one upgraded in place, those
    /// who worked on the upgrade): given up unfinished, or taken apart by its side, it gives back
    /// what was paid for it, not its price.
    pub metal_saved: Fx,
    /// The site a mobile unit built in the field (not in a factory) was laid on: the builders
    /// ordered to build at that site work on it, wherever it has been pushed since; a frame laid
    /// for another site, however near, is not theirs (`Sim::field_frame`).
    pub field_site: Option<FxVec3>,
    /// Recent work targets found to be out of reach (see `Sim::work_key`), so automatic
    /// behaviours (patrol, guard) don't retry them forever.
    pub unreachable: Vec<u64>,
    /// Reserved repair deck and model piece (None for an unscripted platform).
    pub air_pad: Option<(UnitId, Option<usize>)>,
    /// Where an idle plane that cannot set down here (over the sea) circles round, as TA's do:
    /// where it came to rest in the air.
    pub orbit: Option<FxVec3>,
    /// A construction aircraft at work: its sway round what it builds (`Sim::drift_round`).
    pub drift: Option<Drift>,
    /// A gunship firing on what it holds over: its strafe round it (`sim/strafe.rs`).
    pub strafe: Option<Strafe>,
    /// The piece of its transport's model it hangs from (`None` = stowed inside, not drawn).
    pub carry_piece: Option<usize>,
    /// Transports: units aboard, in loading order.
    pub cargo: Vec<UnitId>,
    /// Transports: the unit being loaded/unloaded by script and since when.
    /// (Itself while it is on its way there, and how often it has been sent: `sim/ferry.rs`.)
    pub transport_job: Option<(UnitId, u64)>,
    /// Aircraft: altitude to hold instead of cruising height (transports picking up).
    pub hover_alt: Option<Fx>,
    /// Aircraft: a cruising height of its own over the ground, in place of its type's
    /// `CruiseAlt` (set up for a staged scene; see [`crate::Sim::set_cruise_alt`]).
    pub cruise_alt: Option<Fx>,
    /// Its type's enhancements it has installed (indices, one a slot, in order).
    pub enhancements: Vec<u16>,
    /// Factory production queue (unit type ids), and the orders every unit it releases
    /// is given (its rally route: move, patrol, fight and guard orders).
    pub factory_queue: VecDeque<usize>,
    pub rally: Vec<Order>,
    /// Made by a factory with ways out (`UnitType::exits`): the one it is built facing and leaves
    /// by, and once it is let go the floor under it on its way out (`Sim::settle`). Gone once it is
    /// out of the factory's footprint. (In a box: few units ever have one.)
    pub roll_off: Option<Box<RollOff>>,
    /// Factories: the units they built that may still be leaving their yard (those whose
    /// `factory` is this one; the others are dropped as they are found).
    pub yard: Vec<UnitId>,
    /// The weapon type of the most recent hit, if a weapon made it (its computer player is told:
    /// `ta_ai_api::Hit`).
    pub last_weapon: Option<usize>,
    /// A unit with drones: those it has made (alive or not: `Sim::drones_of`), and the one it is
    /// making again (its type, and the work paid for so far).
    pub drones: Vec<UnitId>,
    pub drone_work: Option<(usize, u64)>,
    /// Aircraft: ticks spent on the current attack pass.
    pub pass_ticks: u32,
    /// Builders, and repair pads at work (`mending`): the COB piece the nano spray leaves from,
    /// as the script last answered.
    pub nano_piece: Option<u32>,
    /// Aircraft: ticks without anything to do (landing starts after a short delay).
    pub idle_ticks: u32,
    /// Stockpiled missiles ready to fire (nukes, anti-nukes).
    pub stockpile: u32,
    /// Where it stood for adjacency when last looked at (`Sim::update_adjacency`): its player and
    /// its footprint (the top-left cell, its size), while it stands finished; none otherwise.
    pub adjacency_key: Option<(u8, (i32, i32), (u32, u32))>,
    /// Footprint origin cell for buildings that occupy the grid.
    pub occupied_origin: Option<(i32, i32)>,
    pub killer: Option<UnitId>,
    /// A drone: the unit it is kept by (`sim/drones.rs`).
    pub drone_of: Option<UnitId>,
    /// The standing orders a factory gives the units it makes (`Command::SetMadeOrder`,
    /// `sim/made_orders.rs`).
    pub made: crate::sim::made_orders::MadeOrders,
}
}

/// A unit's own random numbers: from the game's `seed` and its id.
pub fn unit_rng(seed: u64, id: UnitId) -> Rng {
    Rng::new(seed ^ (id.slot as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (id.generation as u64).rotate_left(32))
}

impl Unit {
    /// How many of a unit's bytes, from its first, every pass over all the units reads; and how many its orders, its
    /// weapons and its script work on.
    pub(crate) const FIRST: usize = 3 * 64;
    pub(crate) const AT_WORK: usize = 13 * 64;

    /// Has what most units own besides themselves brought near ([`crate::fetch`]): their orders, their way, their script's
    /// state.
    #[inline(always)]
    pub(crate) fn fetch_owned(&self) {
        fetch_list(self.orders.as_slices().0, 256);
        fetch_list(&self.path, 256);
        if let Some(cob) = &self.cob {
            cob.fetch_owned();
        }
    }

    /// Where the targets of its attack orders were last seen, those that can move ([`Trail`]).
    pub fn sightings(&self) -> &[Sighting] {
        self.trail.as_ref().map_or(&[], |t| &t.sightings)
    }

    /// Goes after `quarry` from now on (none: after nothing), last seen going `going` and, once it is lost,
    /// looked for at `first` first.
    pub(crate) fn go_after(&mut self, quarry: Option<Quarry>, first: FxVec3, going: FxVec3) {
        self.quarry = quarry;
        if self.trail.is_some() || first != FxVec3::ZERO || going != FxVec3::ZERO {
            let trail = self.trail.get_or_insert_default();
            (trail.first, trail.going) = (first, going);
        }
    }

    /// Its owner's input where they drive it from the first-person view ([`Unusual::direct_control`]).
    #[inline]
    pub fn direct_control(&self) -> Option<DirectControl> {
        self.unusual.as_ref()?.direct_control
    }

    /// How a weapon that takes over brought it to its side ([`Unusual::taken`]).
    #[inline]
    pub fn taken(&self) -> Option<Taken> {
        self.unusual.as_ref()?.taken
    }

    /// The squad it is of, if it came by one: that squad's first unit, which may be long gone
    /// ([`Unusual::squad`]).
    #[inline]
    pub fn squad(&self) -> Option<UnitId> {
        self.unusual.as_ref()?.squad
    }

    /// A factory's squad under way ([`Unusual::squad_made`]).
    #[inline]
    pub fn squad_made(&self) -> Option<crate::sim::squads::SquadMade> {
        self.unusual.as_ref()?.squad_made
    }

    /// A factory is done with the squad it was making, or gives the rest of it up.
    pub(crate) fn end_squad(&mut self) {
        if let Some(unusual) = &mut self.unusual {
            unusual.squad_made = None;
        }
    }

    /// Whether a factory is at the first order in its queue: a unit on its pad, or a squad with more to
    /// come (that order can be put behind no other then).
    pub(crate) fn at_an_order(&self) -> bool {
        self.build.is_some() || self.squad_made().is_some()
    }

    /// What it builds on itself now ([`Unusual::self_work`]).
    #[inline]
    pub fn self_work(&self) -> Option<SelfWork> {
        self.unusual.as_ref()?.self_work
    }

    /// The place it views from afar this tick ([`Unusual::remote_view`]).
    #[inline]
    pub fn remote_view(&self) -> Option<FxVec3> {
        self.unusual.as_ref()?.remote_view
    }

    /// Its teleport's charge under way ([`Unusual::teleport`]).
    #[inline]
    pub fn teleport(&self) -> Option<crate::sim::teleport::Charge> {
        self.unusual.as_ref()?.teleport
    }

    /// How far its capture by an enemy has come, 0..=1 ([`Unusual::capture_progress`]).
    #[inline]
    pub fn capture_progress(&self) -> Fx {
        self.unusual.as_ref().map_or(Fx::ZERO, |u| u.capture_progress)
    }

    /// What few units have, to put something into it.
    pub(crate) fn unusual_mut(&mut self) -> &mut Unusual {
        self.unusual.get_or_insert_default()
    }

    /// Veterancy 0..1 from experience, with diminishing returns: one even kill gives 0.25,
    /// three give 0.5, six about 0.67.
    pub fn veterancy(&self) -> Fx {
        ta_ai_api::veterancy_of(self.xp)
    }

    /// What `damage` done to it comes to: its armour (its script's `ARMORED`) and its veterancy (up to
    /// 30% less) spare it a part.
    pub fn spared(&self, t: &UnitType, damage: Fx) -> Fx {
        let damage = if self.armored { damage * Fx::from_f64(t.def.damage_modifier) } else { damage };
        damage * (Fx::ONE - self.veterancy() * 3 / 10)
    }

    /// Rank shown to players: 0 recruit, 1 veteran, 2 hardened, 3 elite.
    pub fn rank(&self) -> u8 {
        ta_ai_api::rank_of(self.xp)
    }

    /// A unit with default state; used by the simulation and for previews.
    pub fn new(id: UnitId, type_id: usize, owner: u8, pos: FxVec3) -> Unit {
        Unit {
            id,
            type_id,
            owner,
            pos,
            heading: 0,
            pitch: 0,
            roll: 0,
            speed: Fx::ZERO,
            health: Fx::ONE,
            build_progress: Fx::ONE,
            build_work: 0,
            repair_work: 0,
            finished: false,
            taken_apart_at: None,
            reclaim_owed: Fx::ZERO,
            metal_saved: Fx::ZERO,
            worked_at: None,
            field_site: None,
            activated: false,
            upkeep_paid: true,
            in_build_stance: false,
            yard_open: false,
            armored: false,
            busy: false,
            immobile: false,
            fire_state: 2,
            radar_guided: false,
            move_state: 1,
            orders: VecDeque::new(),
            quarry: None,
            trail: None,
            unusual: None,
            path: Vec::new(),
            path_goal: None,
            move_request: None,
            path_partial: false,
            unreachable: Vec::new(),
            landed: false,
            air_pad: None,
            repair_trip: false,
            mending: None,
            air_pass: false,
            idle_ticks: 0,
            pass_ticks: 0,
            pass_runout: false,
            fan: 0,
            orbit: None,
            drift: None,
            strafe: None,
            cloak_on: false,
            cloaked: false,
            decloak_until: 0,
            revealed_to: 0,
            stockpile: 0,
            stockpile_progress: Fx::ZERO,
            stockpile_work: 0,
            carried_by: None,
            carry_piece: None,
            cargo: Vec::new(),
            transport_job: None,
            hover_alt: None,
            cruise_alt: None,
            stuck_ticks: 0,
            approach_best: Fx::MAX,
            approach_idle: 0,
            head_on_idle: 0,
            jostled_tick: 0,
            head_on_tick: 0,
            squeeze_until: 0,
            moving: false,
            build: None,
            build_hold: None,
            enhancements: Vec::new(),
            boost: None,
            adjacency: None,
            adjacency_key: None,
            auto_work: false,
            factory_queue: VecDeque::new(),
            rally: Vec::new(),
            factory: None,
            roll_off: None,
            yard: Vec::new(),
            occupied_origin: None,
            cob: None,
            weapons: WeaponStates::default(),
            last_attacker: None,
            last_damage: Fx::ZERO,
            last_weapon: None,
            killer: None,
            kills: 0,
            xp: Fx::ZERO,
            dead: false,
            death_processed: false,
            removed: false,
            self_destruct_at: None,
            self_destruct_manual: false,
            factory_repeat: false,
            last_hit_tick: 0,
            paralyzed_until: 0,
            idle_anchor: None,
            move_rate: u8::MAX,
            sfx_occupy: u8::MAX,
            nano_piece: None,
            rng: unit_rng(0, id),
            formations: Vec::new(),
            free_moving: false,
            auto_switch: false,
            auto_off: false,
            made: Default::default(),
            face: None,
            toggled: false,
            shield: None,
            carry_slot: None,
            drone_of: None,
            drones: Vec::new(),
            drone_work: None,
        }
    }
}

impl Unit {
    pub fn is_complete(&self) -> bool {
        self.build_progress >= Fx::ONE
    }

    /// Held where it is by its mission's script (`Order::Wait`, `Order::WaitAttacked`: TA's `w`
    /// and its waits on an attack): doing nothing until then, an aircraft no busier than one with
    /// no orders. It waits parked, as TA's did, not hanging over the spot (Larab Harbor's raiders
    /// wait up to 28 minutes for their turn), and takes off on the orders after the wait.
    pub fn holding(&self) -> bool {
        matches!(self.orders.front(), Some(Order::Wait(_) | Order::WaitAttacked(_)))
    }

    /// Its most health: its type's, with its enhancements'.
    #[inline]
    pub fn max_health(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.max_health, |b| b.max_health)
    }

    /// The weapon in each of its slots: its type's, as its enhancements fill and swap them.
    #[inline]
    pub fn weapon_slots<'a>(&'a self, t: &'a UnitType) -> &'a [Option<usize>; ta_data::unit::MAX_WEAPONS] {
        self.boost.as_ref().map_or(&t.weapons, |b| &b.weapons)
    }

    /// Whether it has a weapon at all.
    #[inline]
    pub fn armed(&self, t: &UnitType) -> bool {
        self.weapon_slots(t).iter().any(Option::is_some)
    }

    /// Whether one of its weapons builds missiles to launch.
    #[inline]
    pub fn stockpiles(&self, t: &UnitType) -> bool {
        self.boost.as_ref().map_or(t.stockpile, |b| b.stockpile)
    }

    /// Its build power: work a tick (as [`UnitType::work_rate`]), and points a tick.
    #[inline]
    pub fn work_rate(&self, t: &UnitType) -> u64 {
        self.boost.as_ref().map_or(t.work_rate, |b| b.work_rate)
    }

    #[inline]
    pub fn worker_rate(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.worker_rate, |b| b.worker_rate)
    }

    /// Its menu (its type's, and what its enhancements add), and all it may be ordered to build.
    #[inline]
    pub fn build_options<'a>(&'a self, t: &'a UnitType) -> &'a [usize] {
        self.boost.as_ref().map_or(&t.build_options, |b| &b.build_options)
    }

    #[inline]
    pub fn ai_build_options<'a>(&'a self, t: &'a UnitType) -> &'a [usize] {
        self.boost.as_ref().map_or(&t.ai_build_options, |b| &b.ai_build_options)
    }

    /// How far it sees, and its radar's and sonar's reach.
    #[inline]
    pub fn sight(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.sight, |b| b.sight)
    }

    #[inline]
    pub fn radar(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.radar, |b| b.radar)
    }

    #[inline]
    pub fn sonar(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or_else(|| Fx::from_f64(t.def.sonar_distance), |b| b.sonar)
    }

    /// Ticks it takes to mend 100 hit points (none: it does not).
    #[inline]
    pub fn heal_ticks(&self, t: &UnitType) -> u64 {
        self.boost.as_ref().map_or(t.heal_ticks, |b| b.heal_ticks)
    }

    /// Its cloak, if it can cloak: energy a second, on the move, and how near an enemy sees
    /// through it.
    pub fn cloak_costs(&self, t: &UnitType) -> Option<(Fx, Fx, Fx)> {
        match &self.boost {
            Some(b) => b.cloak,
            None => (t.def.cloak_cost > 0.0).then(|| (Fx::from_f64(t.def.cloak_cost), Fx::from_f64(t.def.cloak_cost_moving), Fx::from_f64(t.def.min_cloak_distance))),
        }
    }

    /// Whether radar does not show it.
    #[inline]
    pub fn stealthy(&self, t: &UnitType) -> bool {
        self.boost.as_ref().map_or(t.def.stealth, |b| b.stealth)
    }

    /// Its abilities beyond TA's (jamming, stealth fields, remote viewing, its aura): its type's,
    /// with its enhancements'.
    #[inline]
    pub fn abilities<'a>(&'a self, t: &'a UnitType) -> &'a crate::defs::Abilities {
        self.boost.as_ref().map_or(&t.abilities, |b| &b.abilities)
    }

    /// What it makes a tick, its type's with its enhancements' (Supreme Commander's resource
    /// allocation).
    #[inline]
    pub fn metal_make(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.metal_make, |b| b.metal_make)
    }

    #[inline]
    pub fn energy_make(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.energy_make, |b| b.energy_make)
    }

    /// What its enhancements take a tick while they are installed (none without).
    #[inline]
    pub fn enhancement_upkeep(&self) -> Fx {
        self.boost.as_ref().map_or(Fx::ZERO, |b| b.upkeep)
    }

    /// What one of its figures is multiplied by for the buildings beside it ([`Adjacency::factor`]);
    /// none: it stands by none that give it anything.
    #[inline]
    pub fn adjacency_factor(&self, affect: ta_data::AdjacencyAffect) -> Option<Fx> {
        self.adjacency.as_ref().filter(|a| !a.change[affect.index()].is_zero()).map(|a| a.factor(affect))
    }

    /// Whether its build stance is its script's to raise and drop (it has `StartBuilding`), as
    /// in TA: the game leaves it as the script last set it, also after a job. TA's scripts drop
    /// it in `StopBuilding`; Total Mayhem's construction kbots keep their nano arm out a while
    /// after a job, the stance raised, and do not raise it again for a job that comes meanwhile.
    pub fn stance_is_scripted(&self) -> bool {
        self.cob.as_ref().is_some_and(|c| c.has_function("StartBuilding"))
    }

    /// Held still by its script (`IMMOBILE`) and told to go: its script is packing it up so that
    /// it can, and its weapons fire nothing meanwhile, as Supreme Commander's fire nothing as
    /// they pack (`WeaponPackingState`).
    pub fn packing_to_go(&self) -> bool {
        self.immobile && self.moving
    }

    /// Physical model root. Naval movement keeps a surface anchor; submarine
    /// geometry sits WaterLine below it, as the client draws it.
    pub fn model_pos(&self, t: &UnitType) -> FxVec3 {
        self.pos - FxVec3::new(Fx::ZERO, t.waterline, Fx::ZERO)
    }

    /// A new route: the stuck count and the approach to its goal start over.
    pub(crate) fn new_route(&mut self) {
        self.stuck_ticks = 0;
        self.new_leg();
    }

    /// A new leg of its route (the next waypoint): the approach to it starts over.
    pub(crate) fn new_leg(&mut self) {
        self.approach_best = Fx::MAX;
        self.approach_idle = 0;
        self.head_on_idle = 0;
    }

    /// Whether its nano-lathe is out: building, repairing, reclaiming, capturing or resurrecting,
    /// from the moment it sets to it (not on its way there).
    pub fn lathing(&self) -> bool {
        self.build.is_some_and(|job| job.started)
    }

    /// Its guns let go of what is out of their side's sight (`Sim::keeps_contact`): what is in sight they
    /// are on again at once.
    pub(crate) fn forget_unseen(&mut self) {
        for ws in self.weapons.iter_mut() {
            ws.contact = 0;
        }
    }

    /// Points weapon `slot` at `target` (or at nothing). Its aims so far were for something
    /// else: none of their answers count any more (those still running run on, see
    /// [`CobInstance::supersede_aims`]), and it aims anew.
    pub(crate) fn retarget(&mut self, slot: usize, target: Option<Target>) {
        if self.weapons[slot].target == target {
            return;
        }
        let ws = &mut self.weapons[slot];
        ws.target = target;
        ws.contact = 0;
        ws.aimed = false;
        ws.aim_yes = None;
        ws.aim_asked = false;
        if let Some(c) = &mut self.cob {
            c.supersede_aims(slot as u16);
        }
    }

    /// Its weapons' aims so far count no more, whatever they were at (their answers none of them:
    /// those still running run on, see [`CobInstance::supersede_aims`]): each aims anew before it
    /// fires. A unit its script holds still (`IMMOBILE`), told to go, packs up: an aim it answered
    /// unpacked would otherwise fire it once let go, packed and on its way.
    pub(crate) fn forget_aims(&mut self) {
        for slot in 0..self.weapons.len() {
            self.forget_aim(slot);
        }
    }

    /// Weapon `slot`'s aims so far count no more ([`Unit::forget_aims`], for one): a turret while
    /// its unit turns to bring a weapon slaved to its body round, aimed before the turn, would fire
    /// wide of where it then points.
    pub(crate) fn forget_aim(&mut self, slot: usize) {
        if let Some(ws) = self.weapons.touched_mut(slot) {
            ws.aimed = false;
            ws.aim_yes = None;
            ws.aim_asked = false;
        }
        if let Some(c) = &mut self.cob {
            c.supersede_aims(slot as u16);
        }
    }

    /// Sets the work done building it (of `total`, its type's [`UnitType::build_work`]) and
    /// the progress that is: ONE exactly when it is all done.
    pub fn set_build_work(&mut self, work: u64, total: u64) {
        self.build_work = work.min(total);
        self.build_progress = Fx::fraction(self.build_work, total);
    }

    /// Health as a percentage 0..=100 (COB `HEALTH`).
    pub fn health_percent(&self, t: &UnitType) -> i32 {
        let most = self.max_health(t);
        if most.is_zero() {
            return 100;
        }
        ((self.health * Fx::from_int(100)) / most).to_int().clamp(0, 100) as i32
    }

    /// Animation offset and rotation of a model piece (identity without a script).
    pub fn piece_anim(&self, t: &UnitType, model_piece: usize) -> ([i32; 3], [i32; 3], bool) {
        match (self.cob.as_ref(), t.model_to_cob.get(model_piece).copied().flatten()) {
            (Some(cob), Some(c)) => {
                let p = &cob.pieces[c];
                (p.offset, p.rotation, p.visible)
            }
            _ => ([0; 3], [0; 3], true),
        }
    }

    /// The model pieces whose animated textures play (bit n for piece n, the pieces past 63
    /// sharing bit 63): those its script has `dont-cache`d ([`crate::cob::PieceAnim::textures_play`]).
    /// Without a script, none: TA held them on their first frame.
    pub fn textures_playing(&self, t: &UnitType) -> u64 {
        let Some(cob) = self.cob.as_ref() else { return 0 };
        let mut playing = 0u64;
        for (piece, c) in t.model_to_cob.iter().enumerate() {
            if c.and_then(|c| cob.pieces.get(c)).is_some_and(|p| p.textures_play) {
                playing |= 1 << piece.min(63);
            }
        }
        playing
    }
}

/// Position of a model piece's origin in world space (deterministic fixed point). Piece
/// transform order matches the renderer: T(offset + move) · Ry · Rx · Rz, and the unit
/// transform is T(pos) · Ry(heading) · Rx(pitch) · Rz(roll).
pub fn piece_world_position(unit: &Unit, t: &UnitType, cob: Option<&CobInstance>, model_piece: usize) -> FxVec3 {
    let mut v = FxVec3::ZERO;
    let mut cur = Some(model_piece);
    let mut guard = 0;
    while let Some(i) = cur {
        let Some(piece) = t.model.pieces.get(i) else { break };
        let (off, rot) = match (cob, t.model_to_cob.get(i).copied().flatten()) {
            (Some(c), Some(ci)) => (c.pieces[ci].offset, c.pieces[ci].rotation),
            _ => ([0; 3], [0; 3]),
        };
        // Script z-axis turns and x-axis moves are negated in our frame (FORMATS.md); the
        // rest apply as they are.
        v = rotate_z(v, rot[2].wrapping_neg());
        v = rotate_x(v, rot[0]);
        v = rotate_y(v, rot[1]);
        v = v + piece.offset + FxVec3::new(Fx(-(off[0] as i64)), Fx(off[1] as i64), Fx(off[2] as i64));
        cur = piece.parent;
        guard += 1;
        if guard > 256 {
            break;
        }
    }
    v = rotate_z(v, unit.roll);
    v = rotate_x(v, unit.pitch);
    v = rotate_y(v, unit.heading);
    unit.model_pos(t) + v
}

/// The way a model piece points (its +z), turned as the piece and every piece it hangs from are
/// turned by the unit's script, and by the hull's tilt on the ground: [`piece_world_position`]'s
/// turns, without the offsets. (A hidden muzzle points as it is turned, drawn or not.)
pub fn piece_world_direction(unit: &Unit, t: &UnitType, model_piece: usize) -> FxVec3 {
    piece_world_turn(unit, t, unit.cob.as_ref(), model_piece, FxVec3::new(Fx::ZERO, Fx::ZERO, Fx::ONE))
}

/// `direction`, a way in the unit's frame as it stands at heading 0 with its script's turns none
/// (a piece's [`UnitType::launch_direction`]), turned as model piece `model_piece` and every piece
/// it hangs from are turned by script `cob` (the unit's own, or a copy a function was tried on),
/// and as the unit stands: [`piece_world_position`]'s turns, without the offsets.
pub fn piece_world_turn(unit: &Unit, t: &UnitType, cob: Option<&CobInstance>, model_piece: usize, direction: FxVec3) -> FxVec3 {
    let mut direction = direction;
    let mut current = Some(model_piece);
    for _ in 0..256 {
        let Some(index) = current else { break };
        let Some(piece) = t.model.pieces.get(index) else { break };
        if let Some(animation) = cob.and_then(|script| t.model_to_cob.get(index).copied().flatten().and_then(|index| script.pieces.get(index))) {
            direction = rotate_y(rotate_x(rotate_z(direction, animation.rotation[2].wrapping_neg()), animation.rotation[0]), animation.rotation[1]);
        }
        current = piece.parent;
    }
    rotate_y(rotate_x(rotate_z(direction, unit.roll), unit.pitch), unit.heading)
}

/// The heading of what stands on a model piece: the unit's own, turned as the piece and every
/// piece it hangs from are turned about y by the unit's script (a factory's build pad spinning as
/// it builds: TA's plants `spin pad around y-axis` from `StartBuilding` to `StopBuilding`). Turns
/// about x and z, which would tilt it, are left out: no factory of TA's tilts its pad.
pub fn piece_world_heading(unit: &Unit, t: &UnitType, cob: Option<&CobInstance>, model_piece: usize) -> i32 {
    let mut heading = unit.heading;
    let mut cur = Some(model_piece);
    let mut guard = 0;
    while let Some(i) = cur {
        let Some(piece) = t.model.pieces.get(i) else { break };
        if let (Some(c), Some(ci)) = (cob, t.model_to_cob.get(i).copied().flatten()) {
            // (Turns about y apply as they are, as `piece_world_position` turns them.)
            heading = wrap_angle(heading.wrapping_add(c.pieces[ci].rotation[1]));
        }
        cur = piece.parent;
        guard += 1;
        if guard > 256 {
            break;
        }
    }
    heading
}

/// Starting conditions for a player.
#[derive(Clone, Debug)]
pub struct PlayerSetup {
    pub side: String,
    /// Team colour index 0..9.
    pub color: u8,
    pub start: FxVec3,
    pub metal: Fx,
    pub energy: Fx,
    pub ai: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Economy {
    pub metal: Fx,
    pub energy: Fx,
    pub metal_capacity: Fx,
    pub energy_capacity: Fx,
    /// Per-second rates measured over the last tick.
    pub metal_income: Fx,
    pub energy_income: Fx,
    pub metal_expense: Fx,
    pub energy_expense: Fx,
    /// Resources requested by builders last tick, used to share them fairly this tick.
    pub(crate) metal_demand: Fx,
    pub(crate) energy_demand: Fx,
    pub(crate) metal_demand_next: Fx,
    pub(crate) energy_demand_next: Fx,
    /// Fraction (0..=1) of requested build resources granted this tick.
    pub build_factor: Fx,
    /// The same for each resource alone: what a job that takes only one of them goes by
    /// ([`Economy::pace`]).
    pub metal_factor: Fx,
    pub energy_factor: Fx,
    /// What was asked for over the last tick, per second, paid or not: builders and stockpiles
    /// at their full pace, upkeep, cloaking and shots. With a store empty only what comes in is
    /// paid, so the expense equals the income; the interface shows this as the use instead, by
    /// how much the asking outruns the income. Nothing in the battle reads it.
    pub metal_wanted: Fx,
    pub energy_wanted: Fx,
    pub(crate) tick_metal_in: Fx,
    pub(crate) tick_energy_in: Fx,
    pub(crate) tick_metal_out: Fx,
    pub(crate) tick_energy_out: Fx,
    pub(crate) tick_metal_wanted: Fx,
    pub(crate) tick_energy_wanted: Fx,
}

impl Economy {
    /// The share of its full pace a job priced at `metal` and `energy` goes at this tick: held back
    /// by a shortage of what it takes alone. A metal maker, which costs no metal, is built at full
    /// pace with the metal store empty.
    pub fn pace(&self, metal: Fx, energy: Fx) -> Fx {
        let of = |price: Fx, factor: Fx| if price > Fx::ZERO { factor } else { Fx::ONE };
        of(metal, self.metal_factor).min(of(energy, self.energy_factor))
    }

    /// Pay for the affordable part of a construction tick. Prices are differences of
    /// cumulative shares, so fractional work never rounds into an unpaid discount.
    /// The caller supplies the stall factor for the resources its job consumes.
    pub(crate) fn spend_work(&mut self, before: u64, total: u64, full: u64, metal: Fx, energy: Fx, factor: Fx) -> u64 {
        let worth = |amount: Fx, work: u64| amount.share(before + work, total) - amount.share(before, total);
        self.metal_demand_next += worth(metal, full);
        self.energy_demand_next += worth(energy, full);
        self.tick_metal_wanted += worth(metal, full);
        self.tick_energy_wanted += worth(energy, full);
        let factor = factor.clamp(Fx::ZERO, Fx::ONE);
        let mut work = if factor > Fx::ZERO && full > 0 {
            ((full as u128 * factor.0 as u128) >> crate::fixed::FRAC_BITS).max(1) as u64
        } else { 0 };
        if metal > Fx::ZERO && self.metal <= Fx::ZERO || energy > Fx::ZERO && self.energy <= Fx::ZERO {
            work = 0;
        } else if worth(metal, work) > self.metal || worth(energy, work) > self.energy {
            let (mut lo, mut hi) = (0, work);
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if worth(metal, mid) <= self.metal && worth(energy, mid) <= self.energy { lo = mid; }
                else { hi = mid - 1; }
            }
            work = lo;
        }
        let (paid_metal, paid_energy) = (worth(metal, work), worth(energy, work));
        self.metal -= paid_metal;
        self.energy -= paid_energy;
        self.tick_metal_out += paid_metal;
        self.tick_energy_out += paid_energy;
        work
    }
}

copied_in_place! {
#[derive(Debug)]
pub struct Player {
    pub index: u8,
    pub side: String,
    pub color: u8,
    pub ai: bool,
    /// Where it started (a ceasefire keeps its enemies from building near it).
    pub start: FxVec3,
    pub economy: Economy,
    pub defeated: bool,
    /// Whether this player ever had a commander (the commander rule only applies then).
    pub had_commander: bool,
    /// Units owned, finished or not (the unit limit counts them all, but squads as one:
    /// [`crate::Sim::places`]).
    pub unit_count: u32,
    /// Of them, those of each type that comes by the squad (`sim/squads.rs`): none of TA's.
    pub squads: Vec<(usize, u32)>,
    /// Storage every player has without buildings (metal, energy).
    pub base_storage: (Fx, Fx),
    /// Tick of the last under-attack alert.
    pub last_alert: Option<u64>,
    /// Running totals for the end-of-game statistics.
    pub stats: PlayerStats,
    /// Alliance: players on one team share vision, never target each other, and win or
    /// lose together. Defaults to the player's own index (everyone for themselves).
    pub team: u8,
    /// Standing cheats, and whether the player used any.
    pub cheats: crate::cheats::Cheats,
    /// A scenario's attackers, who come in waves: not defeated for having no units.
    pub endless: bool,
    /// What the player passes to its allies on its own (TA's +sharemetal and kin).
    pub sharing: Sharing,
    /// Its Conquest Commander's perks (none outside Conquest).
    pub perks: crate::perks::Perks,
    /// A computer player's bonus: its income and build power so much more (off for every other
    /// player, and outside skirmishes; `bonus.rs`).
    pub ai_bonus: crate::bonus::AiBonus,
    /// TA's `+shootall`: its units' weapons take on every enemy in reach alike, their bad targets
    /// included (see `Sim::find_target`), nearest first.
    pub shoot_all: bool,
    /// A targeting facility of its own at work (TA's `IsTargetingUpgrade`: Core Contingency's
    /// Targeting Facilities, "Automatic Radar Targeting"): its units fire at will on what its side
    /// has on radar as on what it sees, as a spotter's guns do ([`Unit::radar_guided`]). Its own
    /// units, not its allies'. Set at each tick's economy end for the next: a facility finished,
    /// switched on, its upkeep paid (1,250 energy a second for the Arm's) and not paralysed, as a
    /// radar's coverage counts (`Sim::working`).
    pub radar_targeting: bool,
}
}

/// What a player passes to its allies on its own, each tick (TA's `+sharemetal`,
/// `+shareenergy`, `+setsharemetal N` and `+setshareenergy N`): metal and energy above what it
/// keeps, by default what its full storage would waste. Allies with room take it in player
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sharing {
    pub metal: bool,
    pub energy: bool,
    /// How much to keep before sharing (`None`: all the storage holds; never more than it).
    pub keep_metal: Option<Fx>,
    pub keep_energy: Option<Fx>,
}

impl Default for Sharing {
    fn default() -> Self {
        Sharing { metal: true, energy: true, keep_metal: None, keep_energy: None }
    }
}

copied_in_place! {
/// A player's running totals, plus a sample every [`PlayerStats::SAMPLE_TICKS`].
#[derive(Debug, Default)]
pub struct PlayerStats {
    /// Units finished by construction (not placed at the start).
    pub built: u64,
    pub lost: u64,
    pub kills: u64,
    pub metal_produced: Fx,
    pub energy_produced: Fx,
    pub metal_spent: Fx,
    pub energy_spent: Fx,
    pub history: Vec<StatSample>,
}
}

impl PlayerStats {
    /// Thirty seconds between history samples.
    pub const SAMPLE_TICKS: u64 = 30 * 30;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StatSample {
    pub tick: u64,
    pub metal_income: Fx,
    pub energy_income: Fx,
    /// Metal plus energy/60 cost of armed mobile units, the Commanders left out.
    pub army_value: Fx,
    pub units: u32,
}

/// Skirmish and multiplayer options every peer must agree on.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameRules {
    /// Starting metal and energy (storage grows to hold them).
    pub start_metal: u64,
    pub start_energy: u64,
    /// Fog of war; off shows every unit to everyone.
    pub fog_of_war: bool,
    /// Terrain known from the start (TA's "mapped"); otherwise a shroud until explored.
    pub mapped: bool,
    /// Losing your commander loses the game.
    pub commander_ends_game: bool,
    /// Most units one player may own.
    pub unit_limit: u32,
    /// Players start at start positions drawn at random (from the game's seed) rather than
    /// in slot order.
    pub random_starts: bool,
    /// "Modern movement": moving ground units bend round those in their way (`Sim::
    /// local_avoidance`), and a group sent somewhere goes as a formation, formed up and marching
    /// together (`Sim::group_formations`); off moves them as TA did.
    pub give_way: bool,
    /// TA's "true" line of sight: hills hide what is behind them (`Sim::set_true_sight`);
    /// off, sight is a circle round each unit (TA's "circular").
    #[serde(default)]
    pub true_sight: bool,
    /// The mutators (see mutators.rs): as TA plays by default.
    #[serde(default)]
    pub mutators: crate::Mutators,
}

impl Default for GameRules {
    fn default() -> GameRules {
        GameRules {
            start_metal: 1000,
            start_energy: 1000,
            fog_of_war: true,
            mapped: true,
            commander_ends_game: true,
            unit_limit: 1500,
            random_starts: false,
            give_way: true,
            true_sight: false,
            mutators: crate::Mutators::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What every pass over the units reads lies in their first lines of memory, what they are at work with in the next,
    /// and nothing of them is room between fields. (`--nocapture` shows where each came to lie, by lines of 64 bytes.)
    #[test]
    fn a_units_busiest_fields_lie_together() {
        let fields = Unit::layout();
        for (name, at, size) in &fields {
            println!("line {:2} +{:2}  {size:3}  {name}", at / 64, at % 64);
        }
        let at = |name: &str| fields.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no field {name}")).1;
        assert_eq!((at("id"), at("orders"), at("last_attacker") + size_of::<Option<UnitId>>()), (0, Unit::FIRST, Unit::AT_WORK));
        for name in ["type_id", "pos", "health", "build_progress", "paralyzed_until", "owner", "dead", "finished", "activated", "carried_by"] {
            assert!(at(name) < Unit::FIRST, "{name}");
        }
        for name in ["path", "path_goal", "move_request", "weapons", "cob", "quarry", "build", "formations", "unusual", "trail"] {
            assert!(at(name) < Unit::AT_WORK, "{name}");
        }
        let (end, used) = (fields.iter().map(|f| f.1 + f.2).max().unwrap(), fields.iter().map(|f| f.2).sum::<usize>());
        assert_eq!(end, used, "room lost between a unit's fields: a new one stands among those of its alignment");
        assert_eq!(size_of::<Option<Unit>>(), size_of::<Unit>());
        assert!(size_of::<Unit>() <= 24 * 64, "a unit takes {} bytes: every one is copied every tick", size_of::<Unit>());
    }

    /// A unit's weapons by slot: those nothing has touched read as they start and take no room, and one
    /// touched stands in its own place, in a copy too.
    #[test]
    fn a_slot_nothing_touched_reads_as_it_starts() {
        let reloads = |weapons: &WeaponStates| weapons.all().map(|w| w.reload).collect::<Vec<_>>();
        assert_eq!(format!("{FRESH:?}"), format!("{:?}", WeaponState::default()));
        let mut weapons = WeaponStates::default();
        assert_eq!(reloads(&weapons), [0; ta_data::unit::MAX_WEAPONS]);
        assert!(weapons.touched_mut(5).is_none());
        assert_eq!((weapons[5].reload, weapons.len()), (0, 1), "read, and no room made for it");
        weapons[5].reload = 9;
        weapons[0].reload = 3;
        assert_eq!((reloads(&weapons), weapons.len()), (vec![3, 0, 0, 0, 0, 9, 0, 0], 6));
        weapons.touched_mut(5).unwrap().reload -= 1;
        weapons.iter_mut().for_each(|w| w.reload += 1);
        assert_eq!(reloads(&weapons), [4, 1, 1, 1, 1, 9, 0, 0], "those touched alone");
        assert_eq!(weapons.get(5).map(|w| w.reload), Some(9));
        assert!(weapons.get(ta_data::unit::MAX_WEAPONS).is_none(), "no such slot");
        let mut older = WeaponStates::default();
        older[7].reload = 4;
        older.clone_from(&weapons);
        assert_eq!((reloads(&older), older.len()), (reloads(&weapons), 6));
    }
}
