//! A battle as a computer player sees it on its turn: the [`Catalogue`] made once, a
//! [`Snapshot`] of what changes taken for the turn, the map's features and the allies' signals,
//! and [`Queries`] for what the simulation works out (whether a building fits somewhere, which
//! region a cell belongs to, what a player sees of a unit). [`Battle`] puts them together under
//! the names the simulation's own `Sim` gives them.

use std::collections::VecDeque;

use ta_fixed::{Fx, FxVec3};

use crate::catalogue::{ADJACENCY_AFFECTS, Catalogue, GameData, MAX_WEAPONS, MapKeys, UnitType, UnitTypes, WeaponType, WeaponTypes};
use crate::vision::Vision;
use crate::world::World;
use crate::{Answer, Audience, Blank, BuildJob, CategorySet, Feature, Line, Mark, MoveSpec, Occupant, Order, PlacementError, Region, Seen, SelfJob, SelfWork, Signal, Target, UnitId};

/// A unit (the simulation's `Unit`, the fields the computer players read).
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// The player driving it from the first-person view, if one is (it takes no orders meanwhile).
    pub direct_control: Option<u8>,
    pub id: UnitId,
    pub type_id: usize,
    pub owner: u8,
    pub pos: FxVec3,
    pub heading: i32,
    pub speed: Fx,
    pub health: Fx,
    /// 0..1 while being built.
    pub build_progress: Fx,
    pub activated: bool,
    /// 0 hold fire, 1 return fire, 2 fire at will.
    pub fire_state: u8,
    pub move_state: u8,
    pub orders: VecDeque<Order>,
    /// Where its path leads, and where it was last asked to move (none once there).
    pub path_goal: Option<FxVec3>,
    pub move_request: Option<FxVec3>,
    /// Its path stops short of where it was sent (the way there is shut).
    pub path_partial: bool,
    pub landed: bool,
    /// Missiles in its stock, and the next one's progress.
    pub stockpile: u32,
    pub stockpile_progress: Fx,
    pub carried_by: Option<UnitId>,
    pub cargo: Vec<UnitId>,
    pub build: Option<BuildJob>,
    pub self_work: Option<SelfWork>,
    /// The enhancements it has installed (its type's, by index).
    pub enhancements: Vec<u16>,
    /// Its figures with its enhancements (none: its type's).
    pub boost: Option<Box<Boost>>,
    /// What the buildings beside it give it.
    pub adjacency: Option<Box<Adjacency>>,
    /// A factory's queue (type ids), and where what it makes goes.
    pub factory_queue: VecDeque<usize>,
    pub rally: Vec<Order>,
    /// The factory building it, while it is being built in one.
    pub factory: Option<UnitId>,
    /// What a factory is building in its yard.
    pub yard: Vec<UnitId>,
    pub weapons: [WeaponState; MAX_WEAPONS],
    pub dead: bool,
    pub self_destruct_at: Option<u64>,
    /// Its toggle is on.
    pub toggled: bool,
    /// The unit it is a drone of.
    pub drone_of: Option<UnitId>,
    /// The units it has destroyed, and the experience they make (each kill weighed by the
    /// victim's worth against its own), which make its rank ([`Unit::rank`]). Of the player's own
    /// units alone, as its interface shows them: zero for its allies' and the enemy's.
    pub kills: u32,
    pub xp: Fx,
}

/// How seasoned a unit of `xp` experience is, from 0 toward 1 (`xp / (xp + 3)`): a hit on it does
/// that much less harm, up to three tenths, and its rank comes of it ([`rank_of`]).
pub fn veterancy_of(xp: Fx) -> Fx {
    xp / (xp + Fx::from_int(3))
}

/// The rank a unit of `xp` experience shows its player: 0 recruit, 1 veteran, 2 hardened, 3 elite
/// (from about 1, 3 and 6 experience).
pub fn rank_of(xp: Fx) -> u8 {
    let v = veterancy_of(xp);
    if v >= Fx::from_ratio(2, 3) {
        3
    } else if v >= Fx::from_ratio(1, 2) {
        2
    } else if v >= Fx::from_ratio(1, 4) {
        1
    } else {
        0
    }
}

impl Unit {
    /// How seasoned it is, from 0 toward 1 ([`veterancy_of`]).
    #[inline]
    pub fn veterancy(&self) -> Fx {
        veterancy_of(self.xp)
    }

    /// The rank its player sees: 0 recruit, 1 veteran, 2 hardened, 3 elite ([`rank_of`]).
    #[inline]
    pub fn rank(&self) -> u8 {
        rank_of(self.xp)
    }

    #[inline]
    pub fn is_complete(&self) -> bool {
        self.build_progress >= Fx::ONE
    }

    /// Its most health: its type's, as its enhancements raise it.
    #[inline]
    pub fn max_health(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.max_health, |b| b.max_health)
    }

    /// The weapon in each of its slots: its type's, as its enhancements fill and swap them.
    #[inline]
    pub fn weapon_slots<'a>(&'a self, t: &'a UnitType) -> &'a [Option<usize>; MAX_WEAPONS] {
        self.boost.as_ref().map_or(&t.weapons, |b| &b.weapons)
    }

    #[inline]
    pub fn work_rate(&self, t: &UnitType) -> u64 {
        self.boost.as_ref().map_or(t.work_rate, |b| b.work_rate)
    }

    #[inline]
    pub fn worker_rate(&self, t: &UnitType) -> Fx {
        self.boost.as_ref().map_or(t.worker_rate, |b| b.worker_rate)
    }

    #[inline]
    pub fn build_options<'a>(&'a self, t: &'a UnitType) -> &'a [usize] {
        self.boost.as_ref().map_or(&t.build_options, |b| &b.build_options)
    }

    #[inline]
    pub fn ai_build_options<'a>(&'a self, t: &'a UnitType) -> &'a [usize] {
        self.boost.as_ref().map_or(&t.ai_build_options, |b| &b.ai_build_options)
    }
}

/// A weapon's state: what it is aiming at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponState {
    pub target: Option<Target>,
}

/// A unit's figures with the enhancements it has installed.
#[derive(Clone, Debug, PartialEq)]
pub struct Boost {
    pub max_health: Fx,
    pub work_rate: u64,
    pub worker_rate: Fx,
    pub weapons: [Option<usize>; MAX_WEAPONS],
    pub stockpile: bool,
    pub build_options: Vec<usize>,
    pub ai_build_options: Vec<usize>,
}

/// What the buildings of its player beside a building give it: the share each figure changes by
/// (by [`crate::AdjacencyAffect::index`]), and who gives it what (a bit for each affect's index).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adjacency {
    pub change: [Fx; ADJACENCY_AFFECTS],
    pub from: Vec<(UnitId, u8)>,
}

/// A player (the simulation's `Player`, the fields the computer players read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub index: u8,
    pub team: u8,
    pub start: FxVec3,
    pub economy: Economy,
    pub defeated: bool,
}

/// A player's stores and flows, per tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Economy {
    pub metal: Fx,
    pub energy: Fx,
    pub metal_capacity: Fx,
    pub energy_capacity: Fx,
    pub metal_income: Fx,
    pub energy_income: Fx,
    pub metal_expense: Fx,
    pub energy_expense: Fx,
    pub build_factor: Fx,
    pub metal_wanted: Fx,
    pub energy_wanted: Fx,
}

/// What a unit makes and takes a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitFlows {
    pub metal_make: Fx,
    pub metal_use: Fx,
    pub energy_make: Fx,
    pub energy_use: Fx,
}

/// Whether an enhancement may be installed, and if not why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnhancementFit {
    /// It may be installed (in its slot's place: `replaces`, the one there, if any).
    Free { replaces: Option<u16> },
    Installed,
    Installing,
    /// It needs another installed first (that one).
    Needs(u16),
    /// The unit is not finished, or has no such enhancement.
    No,
}

/// A missile with strategic reach in flight (a nuke): who launched it, its weapon and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    pub owner_player: u8,
    pub weapon: usize,
    pub pos: FxVec3,
}

/// An enemy's unit on radar (or sonar) alone: where it is and whose, not what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub id: UnitId,
    pub owner: u8,
    pub pos: FxVec3,
    /// It hangs from a transport (one stowed inside one is not seen at all).
    pub carried: bool,
}

/// One of a player's units hit since its computer player's last turn: the last hit it took, as
/// the player learns of it (its unit under attack).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Its unit: one destroyed since its last turn is no longer among its units.
    pub unit: UnitId,
    /// When it was hit last.
    pub tick: u64,
    /// The weapon type that hit it, if a weapon did (none: its own end, a fall, the ground).
    pub weapon: Option<usize>,
    /// Who fired, if the player may know: a unit of its side, an enemy's in sight, or one on its
    /// radar or sonar (a [`Contact`]); none for one hidden from it, or gone.
    pub attacker: Option<UnitId>,
}

/// The map's figures that hold for the battle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapFigures {
    /// In cells.
    pub width: u32,
    pub height: u32,
    pub sea_level: Fx,
    /// Plain ground is worth mining.
    pub metal_world: bool,
}

/// What changes in a battle, taken for a computer player's turn: as its player sees it, through
/// the fog of war (its own units and its allies', the enemy's in sight, contacts on radar), or the
/// whole battle (a test's look inside).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub tick: u64,
    pub seed: u64,
    pub wind: Fx,
    /// The rule "modern movement": units sent together march in formation.
    pub group_formations: bool,
    /// Ticks left of a ceasefire (the no-rush mutator), if one holds.
    pub ceasefire_left: Option<u64>,
    /// The tide's strength (what a tidal generator makes, per unit of its `tidal_generator`).
    pub tidal_strength: Fx,
    pub map: MapFigures,
    /// The players (an enemy's economy is not seen: none).
    pub players: Vec<Player>,
    /// The units by slot, as the simulation keeps them (the dead until they are taken away): the
    /// player's own, its allies' and the enemy's in sight, none in the slots of the others. Of an
    /// enemy's, what a player sees: not its orders and where they lead, its factory's queue and
    /// rally points, its missiles in stock, its fire and move states, its weapons' aims, its
    /// self-destruct timer, whoever drives it, what its neighbours give it, the units stowed
    /// inside it (empty, none, zero).
    pub units: Vec<Option<Unit>>,
    /// The enemy's units on radar or sonar alone, in slot order.
    pub contacts: Vec<Contact>,
    /// The signals of the player and its allies, oldest first.
    pub signals: Vec<Signal>,
    /// The strategic missiles in flight.
    pub launches: Vec<Launch>,
    /// The player's own units hit since its computer player's last turn (on its first, since the
    /// battle began), in slot order, then those destroyed since, as they went: the last hit each
    /// took (one destroyed at a blow, the blow).
    pub hits: Vec<Hit>,
}

/// What a battle keeps that a computer player reads where it is kept, not copied for its turn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lists<'a> {
    /// The map's features (trees, rocks, wrecks...), by index.
    pub features: &'a [Feature],
    /// The map's start spots.
    pub start_spots: &'a [FxVec3],
    /// The units a mission has the computer players go for first (`AiPriorityTarget`), in order
    /// (gone ones too).
    pub priority_targets: &'a [UnitId],
}

/// What the simulation works out for a computer player: about the ground, what each player
/// sees, the rules of the battle and its units' state beyond the [`Snapshot`]'s. Units are
/// named by id; an id no longer standing for a unit gets the answer for nothing (false, none).
pub trait Queries {
    // The ground.
    fn component(&self, spec: &MoveSpec, anchor: (i32, i32)) -> Region;
    /// [`Queries::component`] of every anchor of row `z`, west to east (`width` of them), into
    /// `row`, cleared first: for a sweep of the map. Unless answered otherwise, each cell is asked
    /// in turn.
    fn component_row(&self, spec: &MoveSpec, z: i32, width: u32, row: &mut Vec<Region>) {
        row.clear();
        row.extend((0..width as i32).map(|x| self.component(spec, (x, z))));
    }
    fn passable(&self, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool;
    fn region_within(&self, spec: &MoveSpec, region: Region, anchor: (i32, i32), slack: i32) -> bool;
    fn nearest_in_component(&self, spec: &MoveSpec, region: Region, goal: (i32, i32), max_radius: i32) -> Option<(i32, i32)>;
    fn occupant(&self, cx: i32, cz: i32) -> Occupant;
    fn building_at(&self, cx: i32, cz: i32) -> Option<u32>;
    fn metal_under(&self, origin: (i32, i32), fp: (u32, u32)) -> i64;
    fn ore_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool;
    fn height_at(&self, x: Fx, z: Fx) -> Fx;
    fn depth_at(&self, x: Fx, z: Fx) -> Fx;
    fn anchor_to_pos(&self, anchor: (i32, i32), fp: (u32, u32)) -> FxVec3;
    /// The features (by index) closing the way from `from` to `to` for units of `spec`.
    fn way_blockers(&self, spec: &MoveSpec, from: FxVec3, to: FxVec3) -> Vec<usize>;

    // Players and what they see.
    fn is_enemy(&self, a: u8, b: u8) -> bool;
    fn allied(&self, a: u8, b: u8) -> bool;
    /// The player whose vision `player` shares (its team's).
    fn vision_slot(&self, player: u8) -> u8;
    /// The flags of a vision slot's coverage at a place (`crate::vision::LOS` and the others).
    fn flags_at(&self, slot: u8, pos: FxVec3) -> u8;
    fn seen_by(&self, unit: UnitId, player: u8) -> Seen;
    fn in_sight(&self, player: u8, pos: FxVec3) -> bool;
    fn explored(&self, player: u8, pos: FxVec3) -> bool;

    /// Where `player`'s enemies stand: the middle of their buildings (with `buildings`), else of
    /// their units (those a mission has the computer players ignore left out, the dead not yet
    /// taken away kept); none if they have none. A read past the fog of war, for one purpose: a
    /// mission without start spots tells its computer players so where the enemy is, at the start.
    /// A module is answered at its start (`init`) alone: on a think, none.
    fn enemy_centre(&self, player: u8, buildings: bool) -> Option<FxVec3>;

    // The rules (a mission's, the mutators').
    fn is_allowed(&self, type_id: usize) -> bool;
    fn ai_ignores(&self, unit: UnitId) -> bool;
    fn runs_mission_script(&self, unit: UnitId) -> bool;
    fn is_priority_target(&self, unit: UnitId) -> bool;
    /// The types a mission has `player` build first, in order.
    fn build_priority(&self, player: u8) -> Vec<usize>;
    /// The `Category` tokens in `list`, as a set.
    fn categories(&self, list: &str) -> CategorySet;

    // Building.
    fn can_place(&self, type_id: usize, pos: FxVec3) -> bool;
    fn snap_to_grid(&self, type_id: usize, pos: FxVec3) -> FxVec3;
    fn placement_error_without(&self, type_id: usize, pos: FxVec3, gone: UnitId) -> Option<PlacementError>;
    /// What all of a feature's definition gives when it is reclaimed: metal, energy.
    fn reclaim_value(&self, def: usize) -> (Fx, Fx);

    // Units.
    fn next_upgrade(&self, unit: UnitId) -> Option<usize>;
    fn self_work_progress(&self, unit: UnitId) -> Option<(SelfJob, Fx)>;
    fn room_to_become(&self, unit: UnitId, to: usize) -> bool;
    fn enhancement_fit(&self, unit: UnitId, index: u16) -> EnhancementFit;
    fn adjacency_bonus(&self, giver: usize, receiver: UnitId) -> ([Fx; ADJACENCY_AFFECTS], u8);
    fn can_toggle(&self, unit: UnitId) -> bool;
    fn unit_flows(&self, unit: UnitId) -> UnitFlows;
    fn stands_still(&self, unit: UnitId) -> bool;
    fn being_taken_apart(&self, unit: UnitId) -> bool;
    fn submerged(&self, unit: UnitId) -> bool;
    fn submerged_at(&self, type_id: usize, pos: FxVec3) -> bool;
    fn in_water(&self, unit: UnitId) -> bool;
    fn in_water_at(&self, type_id: usize, pos: FxVec3) -> bool;
    /// Whether weapon `weapon` in slot `slot` of a unit of type `type_id` keeps to its own targets
    /// on an attack order naming a unit of `target_type`, owned by `owner`.
    fn keeps_to_own_targets(&self, type_id: usize, slot: usize, weapon: usize, target_type: usize, owner: u8) -> bool;
    /// Whether a weapon of `unit`'s (one of its side's) that can fire at `target` would send its
    /// shot there over the ground from where the unit stands: straight shots along their line,
    /// shells along their low arc, guided missiles and bombs always; range, fire arcs and reloads
    /// aside. A weapon that can fire at it hits its kind (in flight or on the ground) and may take
    /// it on: not one naming its only targets (`OnlyTargetCategory<n>`) at anything else, never an
    /// interceptor. An attack order is fired at whatever the ground, as in TA: this asks first.
    /// Only a unit its side sees, or a place, may be asked after: anything else is answered false.
    fn clear_shot(&self, unit: UnitId, target: Target) -> bool;

    // A module's sandbox (a computer player made as a mod): the game's own computer players run
    // without it, and are answered none.
    /// What is left of the allowances of the call under way (the module's think, or its start).
    fn allowance(&self) -> Option<Allowance> {
        None
    }

    /// Every file under `ai/` of the battle's content, by path (`ai/default.txt`: in lower case),
    /// in order.
    fn ai_files(&self) -> Vec<String> {
        Vec::new()
    }

    /// A file under `ai/` of the battle's content, whole (`path` as [`Queries::ai_files`] gives
    /// it, its case ignored).
    fn read_ai_file(&self, _path: &str) -> Result<Vec<u8>, FileError> {
        Err(FileError::Missing)
    }

    /// A mark on the battlefield for the computer player's maker, with the think's others.
    fn mark(&self, _mark: Mark) {}

    /// An answer to an ally's signal, for the game to word.
    fn answer(&self, _answer: Answer) {}

    /// A line of the computer player's own, for the game to find and word.
    fn say(&self, _line: Line) {}
}

/// Why a file under `ai/` was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    /// No file there.
    Missing,
    /// Not a path under `ai/`: outside it, or with an empty, `.` or `..` part.
    Outside,
    /// Larger than the game gives a module at once (16 MiB).
    TooLarge,
    /// It would take what the module has read of the battle's files past what it may (32 MiB in a
    /// battle, each file counted once).
    TooMuch,
}

/// What is left of a module's allowances for the call under way (its think, or its start): past
/// either, the game stops it. The same on every computer at the same point of the call, so a
/// computer player may weigh what to do with it (a search put off to its next think, a nearer
/// look).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowance {
    /// The fuel the call may burn (about a WebAssembly instruction a unit), and what is left of it.
    pub fuel: u64,
    pub fuel_left: u64,
    /// The game's own work the call may ask for ([`Queries`]' answers, in units of about a map
    /// cell looked at), and what is left of it.
    pub work: u64,
    pub work_left: u64,
}

/// A battle on a computer player's turn: the names the simulation's `Sim` gives what the
/// computer players read, over a [`Catalogue`], a [`Snapshot`] and [`Queries`].
#[derive(Clone, Copy)]
pub struct Battle<'a> {
    pub tick: u64,
    pub seed: u64,
    pub wind: Fx,
    pub group_formations: bool,
    pub types: &'a UnitTypes,
    pub weapon_types: &'a WeaponTypes,
    pub data: &'a GameData,
    /// The map's own keys (its OTA's): its computer players' profile, its meteors...
    pub map_keys: &'a MapKeys,
    pub world: World<'a>,
    pub vision: Vision<'a>,
    pub players: &'a [Player],
    pub start_spots: &'a [FxVec3],
    pub features: &'a [Feature],
    pub signals: &'a [Signal],
    pub contacts: &'a [Contact],
    pub launches: &'a [Launch],
    /// Its own units hit since its last turn ([`Snapshot::hits`]).
    pub hits: &'a [Hit],
    priority_targets: &'a [UnitId],
    units: &'a [Option<Unit>],
    ceasefire_left: Option<u64>,
    tidal_strength: Fx,
    queries: &'a dyn Queries,
}

impl<'a> Battle<'a> {
    /// The battle of `snapshot` and `lists`, with `queries` to work out the rest.
    pub fn new(catalogue: &'a Catalogue, snapshot: &'a Snapshot, lists: Lists<'a>, queries: &'a dyn Queries) -> Battle<'a> {
        Battle {
            tick: snapshot.tick,
            seed: snapshot.seed,
            wind: snapshot.wind,
            group_formations: snapshot.group_formations,
            types: &catalogue.types,
            weapon_types: &catalogue.weapon_types,
            data: &catalogue.data,
            map_keys: &catalogue.map_keys,
            world: World::new(snapshot.map, queries),
            vision: Vision::new(queries),
            players: &snapshot.players,
            start_spots: lists.start_spots,
            features: lists.features,
            signals: &snapshot.signals,
            contacts: &snapshot.contacts,
            launches: &snapshot.launches,
            hits: &snapshot.hits,
            priority_targets: lists.priority_targets,
            units: &snapshot.units,
            ceasefire_left: snapshot.ceasefire_left,
            tidal_strength: snapshot.tidal_strength,
            queries,
        }
    }

    /// Every unit, the dead too until they are taken away, in slot order.
    pub fn units(&self) -> impl Iterator<Item = &'a Unit> + use<'a> {
        self.units.iter().flatten()
    }

    /// The units by slot.
    pub fn unit_slots(&self) -> &'a [Option<Unit>] {
        self.units
    }

    pub fn unit(&self, id: UnitId) -> Option<&'a Unit> {
        self.units.get(id.slot as usize)?.as_ref().filter(|u| u.id == id)
    }

    pub fn unit_type(&self, u: &Unit) -> &'a UnitType {
        self.types.get(u.type_id)
    }

    /// The units a mission has the computer players go for first, in order (gone ones too).
    pub fn priority_targets(&self) -> &'a [UnitId] {
        self.priority_targets
    }

    pub fn ceasefire_left(&self) -> Option<u64> {
        self.ceasefire_left
    }

    pub fn tidal_strength(&self) -> Fx {
        self.tidal_strength
    }

    /// What is left of the allowances of the call under way, a module's: none for the game's own
    /// computer players, which run without them.
    pub fn allowance(&self) -> Option<Allowance> {
        self.queries.allowance()
    }

    /// Every file under `ai/` of the battle's content (the game's install, TA Reborn's own files,
    /// the mods turned on, as the game reads every file), by path (`ai/default.txt`: in lower
    /// case), in order: the same on every computer of the battle. A module's: none for the game's
    /// own computer players.
    pub fn ai_files(&self) -> Vec<String> {
        self.queries.ai_files()
    }

    /// A file under `ai/` of the battle's content, whole: TA's computer players' profiles (the one
    /// the map names: [`MapKeys::ai_profile_file`]), a mod's own tables. A module's: none for the
    /// game's own computer players.
    pub fn read_ai_file(&self, path: &str) -> Result<Vec<u8>, FileError> {
        self.queries.read_ai_file(path)
    }

    /// A mark on the battlefield for the computer player's maker (a dot, a line, a circle, words:
    /// [`Mark`]), shown with the think's others until its next think, when the game runs with
    /// `TA_AI_DEBUG=1`; nothing changes in the battle. A module's: the game's own computer players
    /// draw none.
    pub fn mark(&self, mark: Mark) {
        self.queries.mark(mark);
    }

    /// Answers an ally's signal (`answer` names the ally), as the game's own computer players do:
    /// the game words it in the ally's language. Heard by that ally (and by anyone watching the
    /// battle), within the voice's allowance ([`SAID_A_CALL`](crate::voice::SAID_A_CALL) a think,
    /// [`SAID_A_MINUTE`](crate::voice::SAID_A_MINUTE) a minute). A module's: the game's own computer
    /// players keep theirs, which the game asks of them itself.
    pub fn answer(&self, answer: Answer) {
        self.queries.answer(answer);
    }

    /// Says the line its mod's `mod.toml` gives `key` among the computer player's lines
    /// (`[computer_player.lines]`) to `to`, in each player's language (its mod's `lang/` translate
    /// it), its blanks (`{name}`) filled by `blanks`; within the voice's allowance, as
    /// [`Battle::answer`]. A key the computer player has not is not heard. A module's: the game's
    /// own computer players have no lines.
    pub fn say(&self, to: Audience, key: &str, blanks: &[(&str, Blank)]) {
        self.queries.say(Line { to, key: key.to_string(), blanks: blanks.iter().map(|&(name, blank)| (name.to_string(), blank)).collect() });
    }

    pub fn is_enemy(&self, a: u8, b: u8) -> bool {
        self.queries.is_enemy(a, b)
    }

    pub fn allied(&self, a: u8, b: u8) -> bool {
        self.queries.allied(a, b)
    }

    pub fn vision_slot(&self, player: u8) -> u8 {
        self.queries.vision_slot(player)
    }

    pub fn seen_by(&self, u: &Unit, player: u8) -> Seen {
        self.queries.seen_by(u.id, player)
    }

    pub fn in_sight(&self, player: u8, pos: FxVec3) -> bool {
        self.queries.in_sight(player, pos)
    }

    pub fn explored(&self, player: u8, pos: FxVec3) -> bool {
        self.queries.explored(player, pos)
    }

    pub fn enemy_centre(&self, player: u8, buildings: bool) -> Option<FxVec3> {
        self.queries.enemy_centre(player, buildings)
    }

    pub fn is_allowed(&self, type_id: usize) -> bool {
        self.queries.is_allowed(type_id)
    }

    pub fn ai_ignores(&self, id: UnitId) -> bool {
        self.queries.ai_ignores(id)
    }

    pub fn runs_mission_script(&self, id: UnitId) -> bool {
        self.queries.runs_mission_script(id)
    }

    pub fn is_priority_target(&self, id: UnitId) -> bool {
        self.queries.is_priority_target(id)
    }

    pub fn build_priority(&self, player: u8) -> std::vec::IntoIter<usize> {
        self.queries.build_priority(player).into_iter()
    }

    pub fn categories(&self, list: &str) -> CategorySet {
        self.queries.categories(list)
    }

    pub fn can_place(&self, type_id: usize, pos: FxVec3) -> bool {
        self.queries.can_place(type_id, pos)
    }

    pub fn snap_to_grid(&self, type_id: usize, pos: FxVec3) -> FxVec3 {
        self.queries.snap_to_grid(type_id, pos)
    }

    pub fn placement_error_without(&self, type_id: usize, pos: FxVec3, gone: UnitId) -> Option<PlacementError> {
        self.queries.placement_error_without(type_id, pos, gone)
    }

    pub fn reclaim_value(&self, def: usize) -> (Fx, Fx) {
        self.queries.reclaim_value(def)
    }

    pub fn way_blockers(&self, spec: &MoveSpec, from: FxVec3, to: FxVec3) -> Vec<usize> {
        self.queries.way_blockers(spec, from, to)
    }

    pub fn next_upgrade(&self, u: &Unit) -> Option<usize> {
        self.queries.next_upgrade(u.id)
    }

    pub fn self_work_progress(&self, u: &Unit) -> Option<(SelfJob, Fx)> {
        self.queries.self_work_progress(u.id)
    }

    pub fn room_to_become(&self, id: UnitId, to: usize) -> bool {
        self.queries.room_to_become(id, to)
    }

    pub fn enhancement_fit(&self, u: &Unit, index: u16) -> EnhancementFit {
        self.queries.enhancement_fit(u.id, index)
    }

    pub fn adjacency_bonus(&self, giver: usize, receiver: &Unit) -> ([Fx; ADJACENCY_AFFECTS], u8) {
        self.queries.adjacency_bonus(giver, receiver.id)
    }

    pub fn can_toggle(&self, u: &Unit) -> bool {
        self.queries.can_toggle(u.id)
    }

    pub fn unit_flows(&self, u: &Unit) -> UnitFlows {
        self.queries.unit_flows(u.id)
    }

    pub fn stands_still(&self, u: &Unit) -> bool {
        self.queries.stands_still(u.id)
    }

    pub fn being_taken_apart(&self, u: &Unit) -> bool {
        self.queries.being_taken_apart(u.id)
    }

    pub fn submerged(&self, u: &Unit) -> bool {
        self.queries.submerged(u.id)
    }

    pub fn submerged_at(&self, type_id: usize, pos: FxVec3) -> bool {
        self.queries.submerged_at(type_id, pos)
    }

    pub fn in_water(&self, u: &Unit) -> bool {
        self.queries.in_water(u.id)
    }

    pub fn in_water_at(&self, type_id: usize, pos: FxVec3) -> bool {
        self.queries.in_water_at(type_id, pos)
    }

    pub fn keeps_to_own_targets(&self, t: &UnitType, slot: usize, w: &WeaponType, target_type: usize, owner: u8) -> bool {
        self.queries.keeps_to_own_targets(t.id, slot, w.id, target_type, owner)
    }

    /// [`Queries::clear_shot`]: whether `u` has a shot at `target` the ground would not stop.
    pub fn clear_shot(&self, u: &Unit, target: Target) -> bool {
        self.queries.clear_shot(u.id, target)
    }
}
