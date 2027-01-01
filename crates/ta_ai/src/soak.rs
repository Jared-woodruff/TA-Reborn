//! A battle of computer players on the game's data, measured as it goes: what the soak test
//! (`tests/skirmish.rs`) prints for tuning the computer players, and what `ta-tools soak` tells a
//! mod's makers of their mod in play.
//!
//! [`Battle::new`] sets it up from a [`Setup`] (the map, the sides, the players' levels and
//! personas, the seed...) over the game's content as mounted; [`Battle::tick`] plays a tick and
//! measures it; [`Battle::finish`] tells the battle's end and returns its [`Report`]. Each says
//! what the test prints, a line at a time, to the `out` it is given (the test prints them; the
//! tool keeps them for `--details`).
//!
//! A player may be played by a computer player other than the game's own, one made as a mod
//! ([`Thinker`], [`Battle::play_with`]: `ta-tools soak --ai` seats one in its sandbox, which this
//! crate does not know).
//!
//! A harness, not the computer players: nothing here goes back into the simulation or into them.
//! Its clock (how long the battle took to play) and its averages (floats) are the report's alone,
//! and the same battle plays the same, measured or not.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::TntMap;
use ta_sim::{AiBonus, Fx, FxVec3, Locomotion, PlayerSetup, Sim, SimEvent, UnitId, UnitTypes};

use crate::{Difficulty, Persona, SkirmishAi};

mod kinds;

pub use kinds::{army_by_tier, army_tier, audit_kind, constructs, projects_under_way, tier};

/// Ticks a minute of battle.
const MINUTE: u64 = 30 * 60;

/// A battle to play.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The map, by its name (`maps/<map>.ota` and `.tnt`).
    pub map: String,
    /// How long, in minutes of battle.
    pub minutes: u64,
    /// The sides played, by name: player 0 plays the first, player 1 the second, and so on round
    /// the players (a side named twice plays itself). None named: ARM and CORE where the data has
    /// both, else its first two, alternating.
    pub sides: Vec<String>,
    /// How many computer players, two or more: the sides go round them.
    pub players: usize,
    /// The start positions rotated by one.
    pub swap: bool,
    /// The start positions by their number in the map's list (from 0), one for each player in
    /// turn: `[2, 0]` plays player 0 from the map's third and player 1 from its first. None named:
    /// the map's first ones, in its order (rotated by one with `swap`).
    pub starts: Vec<usize>,
    /// The players on two alternating teams (a 2v2 of four).
    pub teams: bool,
    /// The game's random seed, and with it the computer players' choices.
    pub seed: u64,
    /// The even players' difficulty, then the odd players'.
    pub difficulty: [Difficulty; 2],
    /// The even players' persona, then the odd players'.
    pub persona: [Persona; 2],
    /// The even players' income and build power bonus, then the odd players'.
    pub bonus: [AiBonus; 2],
    /// Changes to every computer player's level parameters (`SkirmishAi::tweak`), in order.
    pub tweaks: Vec<(String, i64)>,
    /// Units give way (the skirmish rule, and formations with it).
    pub give_way: bool,
    /// A skirmish's mutators, as `ta_sim::Mutators::parse` reads them.
    pub mutators: Option<String>,
    /// Stop once one team is left (else the winner plays on to the end).
    pub until_decided: bool,
    /// Losing its Commander loses a player the battle, as a skirmish's rules have it by default (else
    /// it plays on with what it has left).
    pub commander: bool,
    /// Every building and Commander lost and what hit it last, and any unit finished a second
    /// time, with the builders at it.
    pub trace: bool,
    /// Every unit listed (position, order, progress) at this minute.
    pub dump_at: Option<u64>,
    /// Every weapon's bursts timed: one sooner than its reload allows is told, and each weapon's
    /// shots counted.
    pub fire_rate: bool,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup {
            map: "Sherwood".into(),
            minutes: 12,
            sides: Vec::new(),
            players: 2,
            swap: false,
            starts: Vec::new(),
            teams: false,
            seed: 7,
            difficulty: [Difficulty::Normal; 2],
            persona: [Persona::Balanced; 2],
            bonus: [AiBonus::Off; 2],
            tweaks: Vec::new(),
            give_way: false,
            mutators: None,
            until_decided: false,
            commander: false,
            trace: false,
            dump_at: None,
            fire_rate: false,
        }
    }
}

/// Why a battle could not be set up.
#[derive(Debug)]
pub enum SetupError {
    /// No two sides to play, or more named than there are players: those asked for (none: any
    /// two), the data's, and the players.
    Sides { asked: Vec<String>, data: Vec<String>, players: usize },
    /// A side named that the data does not have, and the data's.
    NoSide { side: String, data: Vec<String> },
    /// No such map: no `maps/<map>.tnt` and `.ota`.
    NoMap(String),
    /// A map that does not read.
    Map(String, String),
    /// Fewer start positions than players.
    Starts { map: String, players: usize },
    /// Start positions named, but not one for each player, or one named twice: those named.
    StartsNamed { named: Vec<usize>, players: usize },
    /// A start position named that the map does not have, and how many it has.
    NoStart { map: String, index: usize, starts: usize },
    /// A side whose Commander is no unit the data has.
    Commander { side: String, commander: String },
    /// A level parameter the computer players do not have.
    Tweak(String),
}

impl std::fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupError::Sides { asked, data, players } => {
                let data = if data.is_empty() { "none".to_string() } else { data.join(", ") };
                if asked.is_empty() {
                    write!(f, "two sides are needed to play; the data has {data}")
                } else if asked.len() > *players {
                    write!(f, "{} sides named ({}) for {players} players: name one side a player at most", asked.len(), asked.join(", "))
                } else {
                    write!(f, "two sides are needed to play, of {}; the data's sides are {data}", asked.join(", "))
                }
            }
            SetupError::NoSide { side, data } => {
                let data = if data.is_empty() { "none".to_string() } else { data.join(", ") };
                write!(f, "no side {side} in the data; its sides are {data}")
            }
            SetupError::NoMap(map) => write!(f, "map '{map}' not found (see `ta-tools find maps --ext tnt`)"),
            SetupError::Map(map, why) => write!(f, "map '{map}' does not read: {why}"),
            SetupError::Starts { map, players } => write!(f, "map '{map}' has fewer than {players} start positions"),
            SetupError::StartsNamed { named, players } => {
                let list = named.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
                match named.iter().enumerate().find(|&(k, i)| named[..k].contains(i)) {
                    Some((_, twice)) if named.len() == *players => write!(f, "start position {twice} named twice ({list}): name a different one for each player"),
                    _ => write!(f, "{} start positions named ({list}) for {players} players: name one for each", named.len()),
                }
            }
            SetupError::NoStart { map, index, starts } => write!(f, "map '{map}' has no start position {index}: its {starts} are numbered 0 to {}", starts.saturating_sub(1)),
            SetupError::Commander { side, commander } => write!(f, "side {side}'s Commander, {commander}, is no unit the data has"),
            SetupError::Tweak(name) => write!(f, "unknown AI parameter {name}"),
        }
    }
}

impl std::error::Error for SetupError {}

/// What a battle is doing: where it was when it stopped, if it crashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// A computer player deciding its orders (its number).
    Thinking(u8),
    /// The simulation playing the tick.
    Stepping,
    /// The battle measured after the tick.
    Measuring,
    /// The battle's end told.
    Telling,
}

/// How a battle ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    /// One player left.
    Won { player: u8 },
    /// More than one left: the one ahead on points (`worth`), and every player's worth.
    Standing { leader: u8, worth: Vec<i64> },
    /// Not known: the battle stopped before its end.
    Unknown,
}

/// The players' incomes at a minute, averaged over its last 20 seconds (they jitter a tick at a
/// time), metal and energy per second, a player each.
#[derive(Clone, Debug, Serialize)]
pub struct IncomeAt {
    pub minute: u64,
    pub metal: Vec<f32>,
    pub energy: Vec<f32>,
}

/// A factory type's use over the battle: seconds standing finished, and of them idle (nothing in
/// its queue, nothing under way, not upgrading: as the game's idle factories).
#[derive(Clone, Debug, Default, Serialize)]
pub struct FactoryUse {
    pub factory: String,
    pub seconds: u32,
    pub idle_seconds: u32,
}

/// A player's finished army by tier (first, second, third, experimental).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Army {
    pub count: [u32; 4],
    /// What they cost, metal and energy / 60.
    pub cost: [i64; 4],
}

/// What a player did.
#[derive(Clone, Debug, Serialize)]
pub struct PlayerReport {
    pub player: u8,
    pub side: String,
    pub difficulty: Difficulty,
    pub persona: Persona,
    /// Its income and build power bonus, in percent.
    pub bonus: u8,
    pub team: Option<u8>,
    /// The minute it was beaten (seen every ten seconds), and the minute its first Commander was.
    pub defeated_at: Option<u64>,
    pub commander_lost_at: Option<u64>,
    /// Its units at the end (the last seen, after a crash).
    pub units_at_end: u32,
    /// Units it finished, and of them by type.
    pub finished: u32,
    pub built: BTreeMap<String, u32>,
    /// Upgrades in place, by what into.
    pub upgraded: BTreeMap<String, u32>,
    /// The units its menus offer (its Commander's, and its builders' in turn), and those of them
    /// it never finished nor upgraded into, by name.
    pub offered: Vec<String>,
    pub never_built: Vec<String>,
    /// Factories it finished.
    pub factories_finished: u32,
    /// Its factories' use, by type.
    pub factories: Vec<FactoryUse>,
    /// Metal and energy it made in all, and what it killed and lost (the last seen, after a crash).
    pub metal_made: f64,
    pub energy_made: f64,
    pub kills: u64,
    pub lost: u64,
    /// Its finished army at the end, by tier (none after a crash).
    pub army_at_end: Option<Army>,
    /// What it finished of its army over the battle, by tier.
    pub army_finished: [u32; 4],
    /// Its experimentals finished: the minute, and which.
    pub experimentals: Vec<(u64, String)>,
    /// From minute 3 (past the opening), the share of the time it was short of metal, and of
    /// energy: its store under 2% of what it holds while its builders asked for more than came in
    /// (none in a battle shorter than that).
    pub short_of_metal: Option<f64>,
    pub short_of_energy: Option<f64>,
    /// And the share of the time it was short of energy with its metal store full: metal thrown
    /// away for want of power.
    pub short_of_energy_metal_full: Option<f64>,
    /// The computer player that played it, where not the game's own (`Battle::play_with`): its
    /// name (its difficulty and persona are then the game's own's, unused).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computer: Option<String>,
}

/// What a battle came to.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub map: String,
    pub seed: u64,
    /// The minutes asked for, and the ticks played (30 a second).
    pub minutes: u64,
    pub ticks: u64,
    /// How long it took to play, in seconds of the clock, and of that the computer players'
    /// thinking.
    pub seconds: f64,
    pub ai_seconds: f64,
    /// It ended before its time, one team left (`Setup::until_decided`).
    pub decided_early: bool,
    pub outcome: Outcome,
    pub players: Vec<PlayerReport>,
    pub income: Vec<IncomeAt>,
    pub shots: u32,
    pub deaths: u32,
    pub peak_units: usize,
    /// The simulation's own checks: units destroyed more than once, and finished more than once
    /// (none ever should be).
    pub destroyed_twice: u32,
    pub finished_twice: usize,
    /// The simulation's state at the end (none after a crash): the same battle ends with the same.
    pub checksum: Option<u64>,
}

/// What is known of each player at the last look (a second ago at most): what a report after a
/// crash tells.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    units: u32,
    metal_made: f64,
    energy_made: f64,
    kills: u64,
    lost: u64,
}

/// A computer player that plays a player of the battle in place of the game's own: one made as
/// a mod, in its sandbox. Asked every tick, as the game's own are, for its orders (none but on its
/// turns).
pub trait Thinker {
    fn think(&mut self, sim: &Sim) -> Vec<ta_sim::Command>;
}

/// A battle under way, and what has been measured of it.
pub struct Battle {
    setup: Setup,
    sim: Sim,
    ais: Vec<SkirmishAi>,
    /// The players played by another computer player ([`Battle::play_with`]): its name, and it.
    others: Vec<Option<(String, Box<dyn Thinker>)>>,
    n: usize,
    /// Each player's side.
    player_side: Vec<String>,
    levels: Vec<Difficulty>,
    bonuses: Vec<AiBonus>,
    /// What each player's menus offer, by type.
    offered: Vec<BTreeSet<usize>>,
    phase: Phase,
    /// The tick under way (or the last played), the ticks played, and those the battle lasts.
    now: u64,
    played: u64,
    total: u64,
    over: bool,
    decided_early: bool,
    started: Instant,
    ai_time: f64,
    shots: u32,
    deaths: u32,
    built: Vec<u32>,
    launches: u32,
    interceptions: u32,
    // TA Reborn's shields (a mod's: none of TA's), per player whose shields they are: hits, the
    // damage they took, collapses.
    shield_hits: Vec<u32>,
    shield_taken: Vec<i64>,
    shield_collapses: Vec<u32>,
    // The tech tree audit: per player, what was made of each kind (`audit_kind`) and the minute
    // of the first; strategic launches, long-range gun shots and missiles shot down.
    made: Vec<BTreeMap<&'static str, (u32, u64)>>,
    launched: Vec<u32>,
    long_shots: Vec<u32>,
    shot_down: Vec<u32>,
    // Missiles of the other classes launched (the Supreme Commander factions' tactical ones),
    // per player: `launched` counts the strategic ones (TA's every silo's, nukes and FA's
    // strategic launchers').
    tactical: Vec<u32>,
    // Of the missiles each player shot down, the strategic ones (a strategic projectile ended
    // where the interception was).
    strategic_down: Vec<u32>,
    // The army by tier (`army_tier`: first, second, third, experimental), per player: what was
    // finished in each ten minutes; the experimentals finished (minute, player, name); and the
    // minute each player was defeated.
    decades: usize,
    by_tier: Vec<Vec<[u32; 4]>>,
    experimentals_done: Vec<(u64, u8, String)>,
    defeated_at: Vec<Option<u64>>,
    // How each played (its persona): the minute its army first pushed at an enemy's start (three
    // armed units or more within 1,500 px of it, looked at every 30 s), and the armed buildings,
    // armed aircraft and armed ships it finished.
    starts: Vec<FxVec3>,
    first_push: Vec<Option<u64>>,
    // A ceasefire (no rush, `TA_TEST_MUTATORS=no_rush=n`): per player, the bursts fired at an
    // enemy while it lasts (the first's tick, by what at what) and when its army first pushed at
    // an enemy's start (as `first_push`, looked at every two seconds): none should come before it
    // ends.
    ceasefire: u64,
    truce_shots: Vec<(u32, Option<(u64, String, String)>)>,
    truce_push: Vec<Option<u64>>,
    towers: Vec<u32>,
    planes: Vec<u32>,
    ships: Vec<u32>,
    peak_units: usize,
    dead_ids: HashSet<UnitId>,
    dead_types: BTreeMap<String, u32>,
    firsts: BTreeMap<String, (u64, u8)>,
    // Upgrades in place (player, what into: how many, the first's minute) and enhancements
    // installed (a mod's: TA's units have neither).
    upgraded: BTreeMap<(u8, String), (u32, u64)>,
    enhanced: Vec<(u64, u8, String, String)>,
    owners: HashMap<UnitId, u8>,
    extractor_losses: Vec<u32>,
    commander_lost: Vec<Option<u64>>,
    income_at: Vec<(u64, Vec<f32>, Vec<f32>)>,
    dupes: u32,
    // How many times each unit was finished: once (one taken apart by its own side and built
    // back up is not finished again).
    finished: HashMap<UnitId, u32>,
    // Units ordered, per order kind (a proxy for the path searches the AI causes).
    ordered: BTreeMap<String, u64>,
    // Metal in finished units per player: economy, defences, constructors, army.
    spent: Vec<[f32; 4]>,
    ally_kills: u32,
    // Ticks (from minute 3, past the opening) per player: out of metal (under 2% of the
    // store), out of metal with the energy store over half full (power idle while metal holds
    // everything up), the energy store brimming (income thrown away), both stores over half full
    // (production not keeping up), and out of energy with the metal store at its cap (its twin:
    // metal thrown away for want of power).
    dry: Vec<[u64; 5]>,
    // Units started in a factory, and those destroyed there unfinished, per player.
    in_yard: HashSet<UnitId>,
    yard_losses: Vec<u32>,
    // Last hit on every unit before this tick (name, owner of the attacker, victim finished).
    last_hit: HashMap<UnitId, (String, u8, bool)>,
    last_burst: HashMap<(UnitId, usize), u64>,
    too_soon: BTreeMap<String, (u32, u64, u64)>,
    shots_by_weapon: BTreeMap<String, u32>,
    // For `ta-tools soak`, beside the test's: per player, the units finished by type, the types
    // made by an upgrade in place, the factories finished, each factory type's seconds standing
    // finished and idle, and the ticks (from minute 3) short of metal and of energy.
    built_types: Vec<BTreeMap<usize, u32>>,
    upgraded_types: Vec<BTreeSet<usize>>,
    factories_finished: Vec<u32>,
    factory_seconds: Vec<BTreeMap<usize, (u32, u32)>>,
    short: Vec<[u64; 2]>,
    seen: Vec<Seen>,
}

impl Battle {
    /// Sets the battle up over `vfs` (the game's content as the game mounts it, mods and all):
    /// the game's data, the sides, the map, the players and their Commanders, the computer
    /// players. Says who plays whom.
    pub fn new(vfs: &ta_vfs::Vfs, setup: Setup, out: &mut dyn FnMut(&str)) -> Result<Battle, SetupError> {
        let data = Arc::new(GameData::load(vfs));
        // Each player's side, and its Commander: those named in turn, or ARM and CORE (else the
        // data's first two, a mod's) alternating.
        let sides = player_sides(&data.sides, &setup.sides, setup.players)?;
        let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
        let map_name = setup.map.clone();
        let minutes = setup.minutes;
        let (Some(tnt), Some(ota)) = (vfs.read_opt(&format!("maps/{map_name}.tnt")), vfs.read_opt(&format!("maps/{map_name}.ota"))) else {
            return Err(SetupError::NoMap(map_name));
        };
        let map = TntMap::parse(&tnt).map_err(|e| SetupError::Map(map_name.clone(), e.to_string()))?;
        let info = MapInfo::from_ota(&tdf::parse_bytes(&ota));
        let n = setup.players;
        let starts = info.schemas.first().map(|s| s.start_positions.as_slice()).unwrap_or_default();
        if n < 2 || starts.len() < n {
            return Err(SetupError::Starts { map: map_name, players: n });
        }
        let named = &setup.starts;
        if !named.is_empty() {
            if named.len() != n || named.iter().enumerate().any(|(k, i)| named[..k].contains(i)) {
                return Err(SetupError::StartsNamed { named: named.clone(), players: n });
            }
            if let Some(&index) = named.iter().find(|&&i| i >= starts.len()) {
                return Err(SetupError::NoStart { map: map_name, index, starts: starts.len() });
            }
        }
        let swap = setup.swap as usize;
        let teams = setup.teams;
        let players: Vec<PlayerSetup> = (0..n)
            .map(|i| {
                let s = &starts[if named.is_empty() { (i + swap) % n } else { named[i] }];
                PlayerSetup {
                    side: sides[i].0.clone(),
                    color: i as u8,
                    start: FxVec3::new(Fx::from_f32(s.1), Fx::ZERO, Fx::from_f32(s.2)),
                    metal: Fx::from_int(1000),
                    energy: Fx::from_int(1000),
                    ai: true,
                }
            })
            .collect();
        // (As the game plays it: the game's features and the map's own alone.)
        let mut sim = Sim::new(types.clone(), data.for_map(vfs, &map_name), &map, &info, 0, &players, setup.seed);
        sim.unit_limit = 1500;
        // Units give way (the skirmish rule; off by default here, so the baselines stay
        // comparable).
        sim.local_avoidance = setup.give_way;
        sim.group_formations = sim.local_avoidance;
        sim.commander_ends_game = setup.commander;
        if let Some(spec) = &setup.mutators {
            sim.set_mutators(ta_sim::Mutators::parse(spec));
        }
        for (i, p) in players.iter().enumerate() {
            let (side, commander) = &sides[i];
            let commander_type = types.id(commander).ok_or_else(|| SetupError::Commander { side: side.clone(), commander: commander.clone() })?;
            sim.spawn_unit(commander_type, i as u8, p.start, 0, true);
            if teams {
                sim.set_team(i as u8, (i % 2) as u8);
            }
        }
        let levels: Vec<Difficulty> = (0..n).map(|i| setup.difficulty[i % 2]).collect();
        let personas: Vec<Persona> = (0..n).map(|i| setup.persona[i % 2]).collect();
        let bonuses: Vec<AiBonus> = (0..n).map(|i| setup.bonus[i % 2]).collect();
        for (i, &more) in bonuses.iter().enumerate() {
            sim.set_ai_bonus(i as u8, more);
        }
        let mut ais: Vec<SkirmishAi> = (0..n).map(|i| SkirmishAi::with_persona(i as u8, &sim, levels[i], personas[i])).collect();
        for (k, v) in &setup.tweaks {
            for ai in &mut ais {
                if !ai.tweak(k.trim(), *v) {
                    return Err(SetupError::Tweak(k.trim().to_string()));
                }
            }
        }
        let lineup: Vec<String> = (0..n)
            .map(|i| {
                let more = if bonuses[i].any() { format!(" +{}%", bonuses[i].percent()) } else { String::new() };
                format!("P{i} {} {:?}{more} {:?}{}", players[i].side, levels[i], ais[i].persona, if teams { format!(" (team {})", i % 2) } else { String::new() })
            })
            .collect();
        out(&format!("{map_name}: {}", lineup.join(" vs ")));
        let offered: Vec<BTreeSet<usize>> = (0..n).map(|i| types.id(&sides[i].1).map(|c| menus_from(&types, c)).unwrap_or_default()).collect();
        let decades = (minutes as usize).div_ceil(10).max(1);
        let ceasefire = sim.mutators.ceasefire_ticks();
        Ok(Battle {
            player_side: players.iter().map(|p| p.side.clone()).collect(),
            starts: players.iter().map(|p| p.start).collect(),
            setup,
            sim,
            ais,
            others: (0..n).map(|_| None).collect(),
            n,
            levels,
            bonuses,
            offered,
            phase: Phase::Measuring,
            now: 0,
            played: 0,
            total: MINUTE * minutes,
            over: false,
            decided_early: false,
            started: Instant::now(),
            ai_time: 0.0,
            shots: 0,
            deaths: 0,
            built: vec![0; n],
            launches: 0,
            interceptions: 0,
            shield_hits: vec![0; n],
            shield_taken: vec![0; n],
            shield_collapses: vec![0; n],
            made: vec![Default::default(); n],
            launched: vec![0; n],
            long_shots: vec![0; n],
            shot_down: vec![0; n],
            tactical: vec![0; n],
            strategic_down: vec![0; n],
            decades,
            by_tier: vec![vec![[0; 4]; decades]; n],
            experimentals_done: Vec::new(),
            defeated_at: vec![None; n],
            first_push: vec![None; n],
            ceasefire,
            truce_shots: vec![(0, None); n],
            truce_push: vec![None; n],
            towers: vec![0; n],
            planes: vec![0; n],
            ships: vec![0; n],
            peak_units: 0,
            dead_ids: HashSet::new(),
            dead_types: BTreeMap::new(),
            firsts: BTreeMap::new(),
            upgraded: BTreeMap::new(),
            enhanced: Vec::new(),
            owners: HashMap::new(),
            extractor_losses: vec![0; n],
            commander_lost: vec![None; n],
            income_at: Vec::new(),
            dupes: 0,
            finished: HashMap::new(),
            ordered: BTreeMap::new(),
            spent: vec![[0.0; 4]; n],
            ally_kills: 0,
            dry: vec![[0; 5]; n],
            in_yard: HashSet::new(),
            yard_losses: vec![0; n],
            last_hit: HashMap::new(),
            last_burst: HashMap::new(),
            too_soon: BTreeMap::new(),
            shots_by_weapon: BTreeMap::new(),
            built_types: vec![BTreeMap::new(); n],
            upgraded_types: vec![BTreeSet::new(); n],
            factories_finished: vec![0; n],
            factory_seconds: vec![BTreeMap::new(); n],
            short: vec![[0; 2]; n],
            seen: vec![Seen::default(); n],
        })
    }

    /// What it is doing (where it was, when it stopped).
    /// Player `player` played by `thinker` (called `name` in the report) in place of the game's
    /// own, from the next tick: before the first, for the whole battle.
    pub fn play_with(&mut self, player: usize, name: &str, thinker: Box<dyn Thinker>) {
        if let Some(seat) = self.others.get_mut(player) {
            *seat = Some((name.to_string(), thinker));
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The tick under way, or the last one played.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// The ticks played so far.
    pub fn played(&self) -> u64 {
        self.played
    }

    /// The ticks the battle lasts (fewer are played when it is decided sooner and it stops then).
    pub fn length(&self) -> u64 {
        self.total
    }

    /// The simulation, as it stands.
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// The setup it was made from.
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Plays the next tick and measures it, saying what the test prints of it. False once the
    /// battle is over (its minutes played, or decided with `Setup::until_decided`): nothing more is
    /// played.
    pub fn tick(&mut self, out: &mut dyn FnMut(&str)) -> bool {
        if self.over || self.played >= self.total {
            return false;
        }
        let tick = self.played;
        self.now = tick;
        self.played = tick + 1;
        let trace = self.setup.trace;
        let teams = self.setup.teams;
        if trace || teams {
            self.last_hit.clear();
            for u in self.sim.units() {
                if let Some(a) = u.last_attacker.and_then(|a| self.sim.unit(a)) {
                    self.last_hit.insert(u.id, (self.sim.unit_type(a).name.clone(), a.owner, u.is_complete()));
                }
            }
        }
        let t0 = Instant::now();
        let mut commands = Vec::new();
        for (p, ai) in self.ais.iter_mut().enumerate() {
            self.phase = Phase::Thinking(p as u8);
            match &mut self.others[p] {
                Some((_, other)) => commands.extend(other.think(&self.sim)),
                None => commands.extend(ai.think(&self.sim)),
            }
        }
        self.ai_time += t0.elapsed().as_secs_f64();
        for c in &commands {
            let (kind, count) = match c {
                ta_sim::Command::Order { units, order, .. } => (format!("{order:?}").split(['(', ' ']).next().unwrap_or("").to_string(), units.len() as u64),
                ta_sim::Command::SetActive { units, .. } => ("SetActive".into(), units.len() as u64),
                other => (format!("{other:?}").split([' ', '{']).next().unwrap_or("").to_string(), 1),
            };
            *self.ordered.entry(kind).or_insert(0) += count;
        }
        self.phase = Phase::Stepping;
        self.sim.step(&commands);
        self.phase = Phase::Measuring;
        let events = self.sim.take_events();
        for e in events {
            self.event(tick, e, out);
        }
        self.after(tick, out)
    }

    /// Measures one of the tick's events.
    fn event(&mut self, tick: u64, e: SimEvent, out: &mut dyn FnMut(&str)) {
        let n = self.n;
        let sim = &self.sim;
        match e {
            SimEvent::WeaponFired { unit, weapon, target, burst_start, .. } => {
                self.shots += 1;
                let w = sim.weapon_types.get(weapon);
                // (In a ceasefire, at an enemy: one of theirs where the shot goes.)
                if tick < self.ceasefire && burst_start && let Some(p) = self.owners.get(&unit).copied().or_else(|| sim.unit(unit).map(|u| u.owner)).map(|o| o as usize).filter(|&p| p < n)
                    && let Some(v) = sim.units().filter(|u| !u.dead && sim.is_enemy(p as u8, u.owner) && u.pos.within_xz(target, Fx::from_int(96))).min_by_key(|u| ((u.pos - target).xz().length_sq_raw(), u.id.slot))
                {
                    let entry = &mut self.truce_shots[p];
                    entry.0 += 1;
                    if entry.1.is_none() {
                        let by = sim.unit(unit).map_or_else(|| "?".to_string(), |u| sim.unit_type(u).name.clone());
                        entry.1 = Some((tick, by, sim.unit_type(v).name.clone()));
                    }
                }
                if self.setup.fire_rate {
                    let kind = sim.unit(unit).map_or_else(|| "?".to_string(), |u| sim.unit_type(u).name.clone());
                    *self.shots_by_weapon.entry(format!("{kind} {}", w.name)).or_insert(0) += 1;
                    if burst_start {
                        let reload = if w.def.stockpile { w.reload_ticks.min(90) } else { w.reload_ticks } as u64;
                        // (A veteran reloads up to 30% faster; a tick's slack either way.)
                        let least = (reload * 7 / 10).saturating_sub(1).max(1);
                        if let Some(&last) = self.last_burst.get(&(unit, weapon)) {
                            let gap = tick - last;
                            if gap < least {
                                let entry = self.too_soon.entry(format!("{kind} {}", w.name)).or_insert((0, gap, reload));
                                entry.0 += 1;
                                entry.1 = entry.1.min(gap);
                                if entry.0 <= 3 {
                                    let state = sim.unit(unit).map(|u| format!("xp {} kills {} orders {:?}", u.xp, u.kills, u.orders.front())).unwrap_or_default();
                                    out(&format!("tick {tick}: {kind} fired {} {gap} ticks after its last burst (reload {reload}): {state}", w.name));
                                }
                            }
                        }
                        self.last_burst.insert((unit, weapon), tick);
                    }
                }
                let by = self.owners.get(&unit).copied().or_else(|| sim.unit(unit).map(|u| u.owner)).map(|o| o as usize);
                if w.def.stockpile && w.def.command_fire {
                    self.launches += 1;
                    let strategic = w.def.targetable_classes() & ta_sim::STRATEGIC_CLASS != 0;
                    if let Some(p) = by {
                        if strategic {
                            self.launched[p] += 1;
                        } else {
                            self.tactical[p] += 1;
                        }
                    }
                    // (The tactical ones are many: counted, not each told.)
                    if strategic {
                        out(&format!("tick {tick} ({} min): strategic launch ({}) by P{by:?}", tick / 1800, w.name));
                    }
                } else if w.range >= Fx::from_int(2000) && !w.def.interceptor && let Some(p) = by {
                    self.long_shots[p] += 1;
                }
            }
            SimEvent::ShieldHit { unit, damage, .. } => {
                if let Some(p) = sim.unit(unit).map(|u| u.owner as usize).filter(|&p| p < n) {
                    self.shield_hits[p] += 1;
                    self.shield_taken[p] += damage.to_int();
                }
            }
            SimEvent::ShieldChanged { unit, collapsed: true, .. } => {
                if let Some(p) = sim.unit(unit).map(|u| u.owner as usize).filter(|&p| p < n) {
                    self.shield_collapses[p] += 1;
                }
            }
            SimEvent::Intercepted { defender, pos, .. } => {
                self.interceptions += 1;
                if let Some(c) = self.shot_down.get_mut(defender as usize) {
                    *c += 1;
                }
                let strategic = sim.spent.iter().any(|(p, _)| p.pos.within_xz(pos, Fx::from_int(96)) && sim.weapon_types.get(p.weapon).def.targetable_classes() & ta_sim::STRATEGIC_CLASS != 0);
                if strategic && let Some(c) = self.strategic_down.get_mut(defender as usize) {
                    *c += 1;
                }
                out(&format!("tick {tick} ({} min): {}missile intercepted by P{defender}", tick / 1800, if strategic { "strategic " } else { "" }));
            }
            SimEvent::UnitCreated { id, .. } => {
                if let Some(u) = sim.unit(id) {
                    self.owners.insert(id, u.owner);
                    if u.factory.is_some() {
                        self.in_yard.insert(id);
                    }
                }
            }
            SimEvent::UnitDestroyed { id, type_id, pos, .. } => {
                if !self.dead_ids.insert(id) {
                    self.dupes += 1;
                }
                if self.in_yard.remove(&id) && let Some(&o) = self.owners.get(&id) {
                    self.yard_losses[o as usize] += 1;
                }
                let t = sim.types.get(type_id);
                *self.dead_types.entry(t.name.clone()).or_insert(0u32) += 1;
                self.deaths += 1;
                let Some(&o) = self.owners.get(&id) else { return };
                let by = self.last_hit.get(&id);
                if by.is_some_and(|b| b.1 != o && sim.allied(b.1, o)) {
                    self.ally_kills += 1;
                }
                if self.setup.trace && (t.locomotion == Locomotion::Static || t.def.is_commander) {
                    let tag = if by.is_some_and(|b| !b.2) { "nanoframe" } else { "" };
                    out(&format!("  {:5.1} min: P{o} {} {tag} lost at {pos:?} (last hit by {:?})", tick as f32 / 1800.0, t.name, by.map(|b| (&b.0, b.1))));
                }
                if t.extracts_metal > Fx::ZERO {
                    self.extractor_losses[o as usize] += 1;
                }
                if t.def.is_commander && self.commander_lost[o as usize].is_none() {
                    self.commander_lost[o as usize] = Some(tick / 1800);
                }
            }
            SimEvent::UnitUpgraded { to, type_id, .. } => {
                let Some(u) = sim.unit(to) else { return };
                let e = self.upgraded.entry((u.owner, sim.types.get(type_id).name.clone())).or_insert((0, tick / 1800));
                e.0 += 1;
                if let Some(made) = self.upgraded_types.get_mut(u.owner as usize) {
                    made.insert(type_id);
                }
            }
            SimEvent::UnitEnhanced { id, index, on: true } => {
                let Some(u) = sim.unit(id) else { return };
                let t = sim.unit_type(u);
                self.enhanced.push((tick / 1800, u.owner, t.name.clone(), t.def.enhancements.get(index as usize).map_or_else(String::new, |e| e.name.clone())));
            }
            SimEvent::UnitCompleted { id, .. } => {
                self.in_yard.remove(&id);
                let Some(u) = sim.unit(id) else { return };
                let times = self.finished.entry(id).or_insert(0);
                *times += 1;
                if *times > 1 && self.setup.trace {
                    // (The builders at it: taking it apart, repairing, guarding, building.)
                    let hands: Vec<String> = sim
                        .units()
                        .filter(|h| h.id != id && (h.build.is_some_and(|b| b.target == id) || matches!(h.orders.front(), Some(ta_sim::Order::ReclaimUnit(t) | ta_sim::Order::Repair(t) | ta_sim::Order::Guard(t)) if *t == id)))
                        .map(|h| format!("{} {:?}", sim.unit_type(h).name, h.orders.front()))
                        .collect();
                    out(&format!("  {:5.1} min: P{} {} finished again ({times} times); at it: {}", tick as f32 / 1800.0, u.owner, sim.unit_type(u).name, hands.join(", ")));
                }
                let o = u.owner as usize;
                self.built[o] += 1;
                *self.built_types[o].entry(u.type_id).or_insert(0) += 1;
                {
                    let t = sim.unit_type(u);
                    if sim.types.makes_units(t) {
                        self.factories_finished[o] += 1;
                    }
                    if t.weapons.iter().any(|w| w.is_some()) && !t.def.is_commander {
                        match t.locomotion {
                            Locomotion::Static => self.towers[o] += 1,
                            Locomotion::Air => self.planes[o] += 1,
                            Locomotion::Naval => self.ships[o] += 1,
                            _ => {}
                        }
                    }
                }
                if let Some(kind) = audit_kind(sim, u.type_id) {
                    let e = self.made[o].entry(kind).or_insert((0, tick / 1800));
                    e.0 += 1;
                }
                if let Some(k) = army_tier(sim, u.type_id) {
                    self.by_tier[o][((tick / 1800) as usize / 10).min(self.decades - 1)][k] += 1;
                    if k == 3 {
                        out(&format!("tick {tick} ({} min): P{} finishes an experimental, {}", tick / 1800, u.owner, sim.unit_type(u).name));
                        self.experimentals_done.push((tick / 1800, u.owner, sim.unit_type(u).name.clone()));
                    }
                }
                let t = sim.unit_type(u);
                let kind = if t.locomotion == Locomotion::Static {
                    t.weapons.iter().any(|w| w.is_some()) as usize
                } else if t.is_builder {
                    2
                } else {
                    3
                };
                if !t.def.is_commander {
                    self.spent[o][kind] += t.cost_metal.to_f32();
                }
                // First completion of each advanced or strategic type, and when.
                let c = t.def.category.to_ascii_uppercase();
                if c.contains("LEVEL2") || c.contains("LEVEL3") || t.needs_geo {
                    self.firsts.entry(t.name.clone()).or_insert((tick / 1800, u.owner));
                }
            }
            _ => {}
        }
    }

    /// The tick's measures after its events: the players' pushes, stores and incomes, the
    /// summaries every minute, five and ten, and whether the battle is over.
    fn after(&mut self, tick: u64, out: &mut dyn FnMut(&str)) -> bool {
        let n = self.n;
        let sim = &self.sim;
        self.peak_units = self.peak_units.max(sim.unit_count());
        if tick % 900 == 0 {
            for p in 0..n {
                if self.first_push[p].is_none() && pushing(sim, &self.starts, p) {
                    self.first_push[p] = Some(tick / 1800);
                }
            }
        }
        if tick < self.ceasefire && tick % 60 == 0 {
            for p in 0..n {
                if self.truce_push[p].is_none() && pushing(sim, &self.starts, p) {
                    self.truce_push[p] = Some(tick);
                }
            }
        }
        if tick >= 3 * 1800 {
            for (p, d) in self.dry.iter_mut().enumerate() {
                let e = &sim.players[p].economy;
                let out_of_metal = e.metal * 50 < e.metal_capacity;
                let half = |v: Fx, cap: Fx| v * 2 >= cap;
                d[0] += out_of_metal as u64;
                d[1] += (out_of_metal && half(e.energy, e.energy_capacity)) as u64;
                d[2] += (e.energy * 100 >= e.energy_capacity * 99) as u64;
                d[3] += (half(e.metal, e.metal_capacity) && half(e.energy, e.energy_capacity)) as u64;
                // (Short: the store all but empty while the builders ask for more than comes in.)
                let s = &mut self.short[p];
                let dark = e.energy * 50 < e.energy_capacity && e.energy_wanted > e.energy_income;
                s[0] += (out_of_metal && e.metal_wanted > e.metal_income) as u64;
                s[1] += dark as u64;
                d[4] += (dark && e.metal * 20 >= e.metal_capacity * 19) as u64;
            }
        }
        // Once a second: each player as it stands, and its factories at work or idle (as the
        // game's idle factories: nothing in the queue or under way, not upgrading in place).
        if tick % 30 == 0 {
            for (p, seen) in self.seen.iter_mut().enumerate() {
                *seen = seen_now(sim, p);
            }
            for u in sim.units().filter(|u| u.is_complete() && !u.dead && (u.owner as usize) < n) {
                let t = sim.unit_type(u);
                if !sim.types.makes_units(t) {
                    continue;
                }
                let idle = u.factory_queue.is_empty() && u.build.is_none() && u.self_work().is_none() && !matches!(u.orders.front(), Some(ta_sim::Order::Upgrade(_)));
                let e = self.factory_seconds[u.owner as usize].entry(u.type_id).or_insert((0, 0));
                e.0 += 1;
                e.1 += idle as u32;
            }
        }
        if self.setup.dump_at.is_some_and(|m| tick == m * 1800) {
            for u in sim.units() {
                out(&format!(
                    "  P{} {:9} ({:5}, {:5}) hp {:5.0} build {:3.0}% active {} front {:?} busy {}",
                    u.owner,
                    sim.unit_type(u).name,
                    u.pos.x.to_int(),
                    u.pos.z.to_int(),
                    u.health.to_f32(),
                    u.build_progress.to_f32() * 100.0,
                    u.activated as u8,
                    u.orders.front(),
                    u.build.is_some() as u8
                ));
            }
        }
        if tick % (30 * 60) == 0 {
            let summary: Vec<String> = (0..n)
                .map(|p| {
                    let e = &sim.players[p].economy;
                    // Mobile armed units and their cost.
                    let army: Vec<&ta_sim::Unit> = sim
                        .units()
                        .filter(|u| {
                            let t = sim.unit_type(u);
                            u.owner == p as u8 && u.is_complete() && t.locomotion != Locomotion::Static && !t.is_builder && t.weapons.iter().any(|w| w.is_some())
                        })
                        .collect();
                    let cost: f32 = army.iter().map(|u| (sim.unit_type(u).cost_metal + sim.unit_type(u).cost_energy / 60).to_f32()).sum();
                    format!(
                        "P{p}: {:3} units, army {:3} ({:5.0}), M {:4.0}(+{:4.1}) E {:5.0}(+{:6.1})",
                        sim.players[p].unit_count,
                        army.len(),
                        cost,
                        e.metal.to_f32(),
                        e.metal_income.to_f32(),
                        e.energy.to_f32(),
                        e.energy_income.to_f32()
                    )
                })
                .collect();
            out(&format!("t={:2}min  {}", tick / 1800, summary.join(" | ")));
        }
        // Every five minutes the big projects under way (experimentals, in a factory or in the
        // field, and missile silos and anti-missile defences going up): how far along, and how
        // many hands at each; every ten, each army by tier.
        if tick % (5 * 1800) == 0 && tick > 0 {
            for p in 0..n {
                let line = projects_under_way(sim, p as u8);
                if !line.is_empty() {
                    out(&format!("t={:2}min  P{p} under way: {line}", tick / 1800));
                }
            }
        }
        if tick % (10 * 1800) == 0 && tick > 0 {
            for p in 0..n {
                let (count, cost) = army_by_tier(sim, p as u8);
                let total: i64 = cost.iter().sum::<i64>().max(1);
                let decade = &self.by_tier[p][(tick / 1800 / 10) as usize - 1];
                out(&format!(
                    "t={:2}min  P{p} army T1 {} / T2 {} / T3 {} / experimental {} (by cost {}% / {}% / {}% / {}%); finished in the last ten minutes T1 {} / T2 {} / T3 {} / experimental {}",
                    tick / 1800,
                    count[0],
                    count[1],
                    count[2],
                    count[3],
                    cost[0] * 100 / total,
                    cost[1] * 100 / total,
                    cost[2] * 100 / total,
                    cost[3] * 100 / total,
                    decade[0],
                    decade[1],
                    decade[2],
                    decade[3]
                ));
            }
        }
        if tick % 300 == 0 {
            for (p, at) in self.defeated_at.iter_mut().enumerate() {
                if at.is_none() && sim.players[p].defeated {
                    *at = Some(tick / 1800);
                    out(&format!("tick {tick} ({} min): P{p} is defeated", tick / 1800));
                }
            }
            // (`Setup::until_decided`: the battle decided, one team left, no more to see. Else the
            // winner plays on alone, to the end: how far up the tree it gets.)
            let standing: Vec<u8> = (0..n as u8).filter(|&p| !sim.players[p as usize].defeated).collect();
            if self.setup.until_decided && (standing.len() <= 1 || standing.iter().all(|&p| !sim.is_enemy(standing[0], p))) {
                out(&format!("the battle is over at minute {}", tick / 1800));
                self.over = true;
                self.decided_early = true;
                return false;
            }
        }
        // Incomes averaged over the 20 s before each checkpoint (they jitter per tick).
        let minute = tick / 1800 + 1;
        if [5, 10, 15, 20, 30, 40, 50, 60].contains(&minute) && tick % 1800 >= 1800 - 30 * 20 {
            if self.income_at.last().is_none_or(|(m, ..)| *m != minute) {
                self.income_at.push((minute, vec![0.0; n], vec![0.0; n]));
            }
            let last = self.income_at.last_mut().expect("a checkpoint was just made");
            for p in 0..n {
                last.1[p] += sim.players[p].economy.metal_income.to_f32() / 600.0;
                last.2[p] += sim.players[p].economy.energy_income.to_f32() / 600.0;
            }
        }
        self.played < self.total
    }

    /// Tells the battle's end, as the test prints it (the economy, the tech tree as used, who won,
    /// the simulation's own checks...), and returns what it came to.
    pub fn finish(mut self, out: &mut dyn FnMut(&str)) -> Report {
        self.phase = Phase::Telling;
        let n = self.n;
        for p in 0..n {
            self.seen[p] = seen_now(&self.sim, p);
        }
        let sim = &self.sim;
        let elapsed = self.started.elapsed().as_secs_f64();
        let played = self.played;
        let minutes_played = played / 1800;
        let built = &self.built;
        out(&format!(
            "simulated {minutes_played} min in {elapsed:.2}s ({:.0}x real time, AI {:.2}s); built {built:?}, shots {}, deaths {}, peak units {}",
            (played / 30) as f64 / elapsed,
            self.ai_time,
            self.shots,
            self.deaths,
            self.peak_units,
        ));
        for (m, metal, energy) in &self.income_at {
            let metal: Vec<String> = metal.iter().map(|v| format!("{v:.1}")).collect();
            let energy: Vec<String> = energy.iter().map(|v| format!("{v:.0}")).collect();
            out(&format!("income at {m:2} min (last 20 s avg): metal {}, energy {}", joined(&metal), joined(&energy)));
        }
        out(&format!("units ordered: {:?}", self.ordered));
        if self.setup.fire_rate {
            out(&format!("bursts sooner than their reload allows: {}", if self.too_soon.is_empty() { "none".to_string() } else { self.too_soon.iter().map(|(k, (n, least, reload))| format!("{k} x{n} (as soon as {least} of {reload} ticks)")).collect::<Vec<_>>().join("; ") }));
            let mut most: Vec<(&String, &u32)> = self.shots_by_weapon.iter().collect();
            most.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            out(&format!("shots by weapon (most first): {}", most.iter().take(25).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")));
        }
        for (p, s) in self.spent.iter().enumerate() {
            let total: f32 = s.iter().sum::<f32>().max(1.0);
            out(&format!(
                "P{p} metal in finished units: economy {:.0} ({:.0}%), defence {:.0} ({:.0}%), constructors {:.0} ({:.0}%), army {:.0} ({:.0}%)",
                s[0],
                s[0] * 100.0 / total,
                s[1],
                s[1] * 100.0 / total,
                s[2],
                s[2] * 100.0 / total,
                s[3],
                s[3] * 100.0 / total
            ));
        }
        out(&format!("extractor losses {:?}, commander lost at minute {:?}", self.extractor_losses, self.commander_lost));
        if played > 3 * 1800 {
            let span = (played - 3 * 1800) as f32 / 100.0;
            for (p, d) in self.dry.iter().enumerate() {
                out(&format!(
                    "P{p} from minute 3: out of metal {:.0}% of the time, out of metal with energy banked (store half full) {:.0}%, out of energy with metal at its cap {:.0}%, energy store brimming {:.0}%, both stores half full {:.0}%; units lost unfinished in a factory {}",
                    d[0] as f32 / span,
                    d[1] as f32 / span,
                    d[4] as f32 / span,
                    d[2] as f32 / span,
                    d[3] as f32 / span,
                    self.yard_losses[p]
                ));
            }
        }
        if self.setup.teams {
            out(&format!("units killed by an ally {}", self.ally_kills));
        }
        out(&format!(
            "missile launches {} (strategic {}, tactical {}), interceptions {} (strategic {})",
            self.launches,
            self.launched.iter().sum::<u32>(),
            self.tactical.iter().sum::<u32>(),
            self.interceptions,
            self.strategic_down.iter().sum::<u32>()
        ));
        if sim.types.shields {
            let each: Vec<String> = (0..n).map(|p| format!("P{p} hits {} ({} damage taken), collapses {}", self.shield_hits[p], self.shield_taken[p], self.shield_collapses[p])).collect();
            out(&format!("shields: {}", each.join("; ")));
        }
        for p in 0..n {
            let kinds: Vec<String> = self.made[p].iter().map(|(k, (count, first))| format!("{k} {count} (min {first})")).collect();
            out(&format!(
                "P{p} tech: {}; strategic launches {}, tactical launches {}, long-range shots {}, missiles shot down {} (strategic {})",
                kinds.join(", "),
                self.launched[p],
                self.tactical[p],
                self.long_shots[p],
                self.shot_down[p],
                self.strategic_down[p]
            ));
        }
        for p in 0..n {
            let decades: Vec<String> = self.by_tier[p]
                .iter()
                .enumerate()
                .map(|(k, d)| {
                    let all = d.iter().sum::<u32>().max(1);
                    format!("{}-{}: {}/{}/{}/{} (T2 {}%, T3 {}%)", k * 10, k * 10 + 10, d[0], d[1], d[2], d[3], d[1] * 100 / all, d[2] * 100 / all)
                })
                .collect();
            out(&format!("P{p} army finished by tier (T1/T2/T3/experimental) per ten minutes: {}", decades.join(" | ")));
            let x: Vec<String> = self.experimentals_done.iter().filter(|e| e.1 == p as u8).map(|e| format!("{} (min {})", e.2, e.0)).collect();
            out(&format!("P{p} experimentals finished: {}", if x.is_empty() { "none".to_string() } else { x.join(", ") }));
        }
        // Who won: the one left standing, else what each owns (cost, the Commander left out, as the
        // ladder counts it).
        let outcome = outcome(sim, n);
        let defeated_at = &self.defeated_at;
        match &outcome {
            Outcome::Won { player } => out(&format!("winner: P{player} ({:?}); defeated at minute {defeated_at:?}", self.player_side[*player as usize])),
            Outcome::Standing { leader, worth } => out(&format!("winner on points: P{leader} ({:?}), worth {worth:?}; defeated at minute {defeated_at:?}", self.player_side[*leader as usize])),
            Outcome::Unknown => {}
        }
        out(&format!("first advanced/strategic builds (minute, player): {:?}", self.firsts));
        if !self.upgraded.is_empty() {
            out(&format!("upgrades in place ((player, into): (how many, first minute)): {:?}", self.upgraded));
        }
        for (minute, p, unit, name) in &self.enhanced {
            out(&format!("enhancement at {minute:2} min: P{p} {unit} installs {name}"));
        }
        for p in 0..n {
            out(&format!(
                "P{p} {:?}: first push at minute {:?}, armed buildings {}, armed aircraft {}, armed ships {}",
                self.ais[p].persona, self.first_push[p], self.towers[p], self.planes[p], self.ships[p]
            ));
        }
        if self.ceasefire > 0 {
            let ceasefire = self.ceasefire;
            let clock = |t: u64| format!("{}:{:02}", t / 1800, t % 1800 / 30);
            for p in 0..n {
                let shot = match &self.truce_shots[p].1 {
                    Some((t, by, at)) => format!("the first at {} ({} before its end), {by} at {at}", clock(*t), clock(ceasefire - t)),
                    None => "none".to_string(),
                };
                let push = self.truce_push[p].map_or_else(|| "none".to_string(), |t| format!("{} ({} before its end)", clock(t), clock(ceasefire - t)));
                out(&format!("ceasefire of {} min: P{p} fired at enemies {} times ({shot}); its army at an enemy's start: {push}", ceasefire / 1800, self.truce_shots[p].0));
            }
        }
        out(&format!("{:?}", sim.stats));
        // (The same game ends in the same state: a change to the simulation or the AI that keeps
        // their rules keeps this.)
        let checksum = sim.checksum();
        out(&format!("final checksum {checksum:016x}"));
        out(&format!("unique deaths {}, duplicate destroy events {}; by type {:?}", self.dead_ids.len(), self.dupes, self.dead_types));
        let refinished = self.finished.values().filter(|&&c| c > 1).count();
        out(&format!("units finished more than once {refinished}"));
        for p in 0..n {
            let mut names: Vec<String> = sim.units().filter(|u| u.owner == p as u8).map(|u| sim.unit_type(u).name.clone()).collect();
            names.sort();
            let mut counted: Vec<String> = Vec::new();
            for name in &names {
                if counted.last().is_none_or(|c| !c.starts_with(&format!("{name} "))) {
                    counted.push(format!("{name} x{}", names.iter().filter(|m| *m == name).count()));
                }
            }
            out(&format!("P{p} ({} units{}): {}", sim.players[p].unit_count, if sim.players[p].defeated { ", defeated" } else { "" }, counted.join(", ")));
        }
        // Adjacency (a mod's: the Supreme Commander factions'): the buildings taking their
        // neighbours' bonuses at the end, how many links, and what the bonuses come to on average.
        for p in 0..n {
            if let Some(line) = adjacency(sim, p) {
                out(&line);
            }
        }
        let armies: Vec<Army> = (0..n).map(|p| {
            let (count, cost) = army_by_tier(sim, p as u8);
            Army { count, cost }
        }).collect();
        let mut report = self.report(outcome, Some(armies));
        report.seconds = elapsed;
        report.checksum = Some(checksum);
        report
    }

    /// What is known of the battle so far, without the simulation's state at its end: what a
    /// report after a crash tells (who stood, and what each player made, up to the last look).
    pub fn so_far(&self) -> Report {
        self.report(Outcome::Unknown, None)
    }

    /// The report of what was measured, with the battle's outcome and each player's army at its
    /// end where known.
    fn report(&self, outcome: Outcome, armies: Option<Vec<Army>>) -> Report {
        let n = self.n;
        let types = &self.sim.types;
        let name = |t: usize| types.get(t).name.clone();
        let from_minute_3 = self.played.checked_sub(3 * MINUTE).filter(|&t| t > 0);
        let players = (0..n)
            .map(|p| {
                let seen = self.seen[p];
                let made: BTreeSet<usize> = self.built_types[p].keys().copied().chain(self.upgraded_types[p].iter().copied()).collect();
                let mut never_built: Vec<String> = self.offered[p].iter().filter(|t| !made.contains(t)).map(|&t| name(t)).collect();
                never_built.sort();
                let mut built: BTreeMap<String, u32> = BTreeMap::new();
                for (&t, &count) in &self.built_types[p] {
                    *built.entry(name(t)).or_insert(0) += count;
                }
                let upgraded = self.upgraded.iter().filter(|((o, _), _)| *o as usize == p).map(|((_, into), (count, _))| (into.clone(), *count)).collect();
                let factories = self.factory_seconds[p].iter().map(|(&t, &(seconds, idle))| FactoryUse { factory: name(t), seconds, idle_seconds: idle }).collect();
                let army_finished = self.by_tier[p].iter().fold([0u32; 4], |mut all, d| {
                    for k in 0..4 {
                        all[k] += d[k];
                    }
                    all
                });
                PlayerReport {
                    player: p as u8,
                    side: self.player_side[p].clone(),
                    difficulty: self.levels[p],
                    persona: self.ais[p].persona,
                    bonus: self.bonuses[p].percent(),
                    team: self.setup.teams.then_some((p % 2) as u8),
                    defeated_at: self.defeated_at[p],
                    commander_lost_at: self.commander_lost[p],
                    units_at_end: seen.units,
                    finished: self.built[p],
                    built,
                    upgraded,
                    offered: {
                        let mut offered: Vec<String> = self.offered[p].iter().map(|&t| name(t)).collect();
                        offered.sort();
                        offered
                    },
                    never_built,
                    factories_finished: self.factories_finished[p],
                    factories,
                    metal_made: seen.metal_made,
                    energy_made: seen.energy_made,
                    kills: seen.kills,
                    lost: seen.lost,
                    army_at_end: armies.as_ref().map(|a| a[p].clone()),
                    army_finished,
                    experimentals: self.experimentals_done.iter().filter(|e| e.1 as usize == p).map(|e| (e.0, e.2.clone())).collect(),
                    short_of_metal: from_minute_3.map(|span| self.short[p][0] as f64 / span as f64),
                    short_of_energy: from_minute_3.map(|span| self.short[p][1] as f64 / span as f64),
                    short_of_energy_metal_full: from_minute_3.map(|span| self.dry[p][4] as f64 / span as f64),
                    computer: self.others[p].as_ref().map(|(name, _)| name.clone()),
                }
            })
            .collect();
        Report {
            map: self.setup.map.clone(),
            seed: self.setup.seed,
            minutes: self.setup.minutes,
            ticks: self.played,
            seconds: self.started.elapsed().as_secs_f64(),
            ai_seconds: self.ai_time,
            decided_early: self.decided_early,
            outcome,
            players,
            income: self.income_at.iter().map(|(minute, metal, energy)| IncomeAt { minute: *minute, metal: metal.clone(), energy: energy.clone() }).collect(),
            shots: self.shots,
            deaths: self.deaths,
            peak_units: self.peak_units,
            destroyed_twice: self.dupes,
            finished_twice: self.finished.values().filter(|&&c| c > 1).count(),
            checksum: None,
        }
    }
}

/// `v` joined with slashes.
fn joined<T: std::fmt::Display>(v: &[T]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" / ")
}

/// Whether player `p` is pushing at an enemy's start: three armed units or more within 1,500 px of
/// it.
fn pushing(sim: &Sim, starts: &[FxVec3], p: usize) -> bool {
    sim.units().filter(|u| {
        let t = sim.unit_type(u);
        u.owner == p as u8 && u.is_complete() && t.locomotion != Locomotion::Static && !t.is_builder && t.weapons.iter().any(|w| w.is_some())
            && (0..starts.len()).any(|e| sim.is_enemy(p as u8, e as u8) && u.pos.within_xz(starts[e], Fx::from_int(1500)))
    }).count() >= 3
}

/// Player `p` as it stands.
fn seen_now(sim: &Sim, p: usize) -> Seen {
    let player = &sim.players[p];
    Seen {
        units: player.unit_count,
        metal_made: player.stats.metal_produced.to_f64(),
        energy_made: player.stats.energy_produced.to_f64(),
        kills: player.stats.kills,
        lost: player.stats.lost,
    }
}

/// What a unit is worth: its cost (metal, and a sixtieth of its energy), of one unfinished the share built.
/// (A silo just laid counted as a silo standing: whoever began the most won on points.)
pub fn unit_worth(sim: &Sim, u: &ta_sim::Unit) -> i64 {
    let t = sim.unit_type(u);
    ((t.cost_metal + t.cost_energy / 60) * u.build_progress.clamp(Fx::ZERO, Fx::ONE)).to_int()
}

/// What a player owns (`unit_worth`), the Commander left out: the Arm's costs 6,300 more than the Core's, which
/// would decide close battles by side alone.
pub fn worth(sim: &Sim, player: u8) -> i64 {
    sim.units().filter(|u| u.owner == player && !u.dead && !sim.unit_type(u).def.is_commander).map(|u| unit_worth(sim, u)).sum()
}

/// Who won: the one left standing, else the one ahead on what each owns (`worth`).
fn outcome(sim: &Sim, n: usize) -> Outcome {
    let standing: Vec<usize> = (0..n).filter(|&p| !sim.players[p].defeated).collect();
    if let [w] = standing.as_slice() {
        return Outcome::Won { player: *w as u8 };
    }
    let worth: Vec<i64> = (0..n).map(|p| worth(sim, p as u8)).collect();
    let leader = (0..n).max_by_key(|&p| (worth[p], std::cmp::Reverse(p))).unwrap_or(0);
    Outcome::Standing { leader: leader as u8, worth }
}

/// The buildings of player `p` taking their neighbours' bonuses (adjacency, a mod's), how many
/// links, and what the bonuses come to on average: none without.
fn adjacency(sim: &Sim, p: usize) -> Option<String> {
    let taking: Vec<&ta_sim::Unit> = sim.units().filter(|u| u.owner == p as u8 && u.adjacency.is_some()).collect();
    if taking.is_empty() {
        return None;
    }
    let links: usize = taking.iter().map(|u| u.adjacency.as_ref().map_or(0, |a| a.from.len())).sum();
    let mut by: Vec<String> = Vec::new();
    for a in ta_sim::AdjacencyAffect::ALL {
        let changed: Vec<f64> = taking.iter().filter_map(|u| u.adjacency.as_ref()).map(|j| j.change[a.index()].to_f64()).filter(|&c| c != 0.0).collect();
        if !changed.is_empty() {
            by.push(format!("{} {} ({:+.1}% on average)", a.key(), changed.len(), changed.iter().sum::<f64>() / changed.len() as f64 * 100.0));
        }
    }
    let mut pairs: Vec<String> = Vec::new();
    for u in &taking {
        for (g, _) in &u.adjacency.as_ref().expect("taking bonuses").from {
            if let Some(g) = sim.unit(*g) {
                pairs.push(format!("{}>{}", sim.unit_type(g).name, sim.unit_type(u).name));
            }
        }
    }
    pairs.sort();
    let mut kinds: Vec<String> = Vec::new();
    for pair in &pairs {
        if kinds.last().is_none_or(|k| !k.starts_with(&format!("{pair} "))) {
            kinds.push(format!("{pair} x{}", pairs.iter().filter(|q| *q == pair).count()));
        }
    }
    Some(format!("P{p} adjacency: {} buildings take {links} neighbours' bonuses: {}; {}", taking.len(), by.join(", "), kinds.join(", ")))
}

/// Each of `players` players' side and its Commander, from the sides `asked` for by name: player 0
/// plays the first, player 1 the second, and so on round the players (a side named twice plays
/// itself). None asked for: ARM and CORE where the data has both (ARM first), else the data's
/// first two, alternating.
fn player_sides(data: &[ta_data::SideDef], asked: &[String], players: usize) -> Result<Vec<(String, String)>, SetupError> {
    let names = || data.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    let asked: Vec<String> = asked.iter().map(|x| x.trim().to_ascii_uppercase()).filter(|x| !x.is_empty()).collect();
    let sides: Vec<(String, String)> = if asked.is_empty() {
        let mut sides: Vec<(String, String)> = Vec::new();
        for s in data {
            if !sides.iter().any(|(n, _)| *n == s.name) {
                sides.push((s.name.clone(), s.commander.clone()));
            }
        }
        if data.iter().any(|s| s.name == "ARM") && data.iter().any(|s| s.name == "CORE") {
            sides.retain(|(n, _)| n == "ARM" || n == "CORE");
            sides.sort_by_key(|(n, _)| n != "ARM");
        }
        sides.truncate(2);
        sides
    } else {
        // (A name several sides share is the first's, as the game's side choice keeps it.)
        let mut sides = Vec::new();
        for name in &asked {
            let Some(s) = data.iter().find(|s| s.name.eq_ignore_ascii_case(name)) else {
                return Err(SetupError::NoSide { side: name.clone(), data: names() });
            };
            sides.push((s.name.clone(), s.commander.clone()));
        }
        sides
    };
    if sides.len() < 2 || sides.len() > players.max(2) {
        return Err(SetupError::Sides { asked, data: names(), players });
    }
    Ok((0..players).map(|i| sides[i % sides.len()].clone()).collect())
}

/// Every unit a player starting with `commander` is offered: its menu, and in turn the menus of
/// the builders and factories on it (what a player may build, not what only the computer
/// players' lists add), with what a unit upgrades into in place (Supreme Commander's tech 2 and 3
/// factories, which nothing builds outright) and what its enhancements add to its menu, as the
/// simulation reaches what a player can field (`ta_sim`'s `fieldable`). The Commander itself is
/// left out.
fn menus_from(types: &UnitTypes, commander: usize) -> BTreeSet<usize> {
    let mut offered = BTreeSet::new();
    let mut pending = vec![commander];
    let mut seen = BTreeSet::from([commander]);
    while let Some(t) = pending.pop() {
        let ty = types.get(t);
        let reached = ty.build_options.iter().copied().chain(ty.upgrades_to).chain(ty.enhancements.iter().flat_map(|e| e.build_options.iter().copied()));
        for o in reached.collect::<Vec<_>>() {
            if seen.insert(o) {
                offered.insert(o);
                pending.push(o);
            }
        }
    }
    offered
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a player is offered reaches past the menus alone: what a factory upgrades into in place
    /// and what an enhancement adds to a menu, and in turn their menus; a unit nothing reaches is
    /// not offered.
    #[test]
    fn upgrades_and_enhancements_offer_what_they_reach() {
        let doc = tdf::parse("[UNITINFO]{UnitName=COM;WorkerTime=100;[ENHANCEMENTS]{[Mount]{Name=Gun Mount;}}}\
            [UNITINFO]{UnitName=FAC1;WorkerTime=100;}[UNITINFO]{UnitName=FAC2;WorkerTime=100;}\
            [UNITINFO]{UnitName=TANK;}[UNITINFO]{UnitName=WALKER;}[UNITINFO]{UnitName=GUN;}[UNITINFO]{UnitName=SPARE;}");
        let mut data = GameData::load(&ta_vfs::Vfs::new());
        data.units.extend(doc.sections.iter().map(|s| ta_data::UnitDef::from_tdf(s).unwrap()));
        let mut types = UnitTypes::compile(&data, &|_| None);
        let id = |types: &UnitTypes, name: &str| types.types.iter().position(|t| t.name == name).unwrap();
        let [com, fac1, fac2, tank, walker, gun] = ["COM", "FAC1", "FAC2", "TANK", "WALKER", "GUN"].map(|n| id(&types, n));
        // (The Commander builds the first factory, which builds tanks and upgrades in place into
        // the second, which builds walkers; the Commander's enhancement adds a gun to its menu.)
        types.types[com].build_options = vec![fac1];
        types.types[fac1].build_options = vec![tank];
        types.types[fac1].upgrades_to = Some(fac2);
        types.types[fac2].build_options = vec![walker];
        types.types[com].enhancements[0].build_options = vec![gun];
        let offered: BTreeSet<&str> = menus_from(&types, com).into_iter().map(|t| types.get(t).name.as_str()).collect();
        assert_eq!(offered, BTreeSet::from(["FAC1", "FAC2", "GUN", "TANK", "WALKER"]));
    }

    fn side(name: &str) -> ta_data::SideDef {
        ta_data::SideDef { name: name.into(), commander: format!("{name}COM"), ..Default::default() }
    }

    fn played(data: &[ta_data::SideDef], asked: &[&str], players: usize) -> Vec<String> {
        let asked: Vec<String> = asked.iter().map(|s| s.to_string()).collect();
        player_sides(data, &asked, players).unwrap().into_iter().map(|(name, _)| name).collect()
    }

    /// Named, player 0 plays the first side, player 1 the second, and so on round the players,
    /// whatever order the data lists them in; with none named, ARM and CORE alternate (ARM first),
    /// else the data's first two do.
    #[test]
    fn the_sides_named_are_played_in_turn() {
        let data = [side("CORE"), side("TAL"), side("ARM")];
        assert_eq!(played(&data, &["arm", " Core "], 2), ["ARM", "CORE"]);
        assert_eq!(played(&data, &["CORE", "ARM"], 2), ["CORE", "ARM"]);
        assert_eq!(played(&data, &["TAL", "CORE", "ARM"], 3), ["TAL", "CORE", "ARM"]);
        assert_eq!(played(&data, &["TAL", "CORE"], 4), ["TAL", "CORE", "TAL", "CORE"]);
        assert_eq!(played(&data, &["ARM", "ARM"], 2), ["ARM", "ARM"], "a side against itself");
        assert_eq!(player_sides(&data, &["TAL".into(), "CORE".into()], 2).unwrap()[0].1, "TALCOM");
        // None named: as the soak test has always played, which its reports are compared by.
        assert_eq!(played(&data, &[], 2), ["ARM", "CORE"]);
        assert_eq!(played(&data, &[], 4), ["ARM", "CORE", "ARM", "CORE"]);
        assert_eq!(played(&[side("TAL"), side("GOK"), side("TAL"), side("ZAP")], &[], 3), ["TAL", "GOK", "TAL"]);
    }

    /// A side the data does not have, fewer than two, or more than there are players: each refused,
    /// with what the data has.
    #[test]
    fn sides_that_cannot_be_played_are_refused() {
        let data = [side("ARM"), side("CORE")];
        let refused = |asked: &[&str], players| player_sides(&data, &asked.iter().map(|s| s.to_string()).collect::<Vec<_>>(), players).unwrap_err().to_string();
        assert_eq!(refused(&["ARM", "FOO"], 2), "no side FOO in the data; its sides are ARM, CORE");
        assert_eq!(refused(&["ARM"], 2), "two sides are needed to play, of ARM; the data's sides are ARM, CORE");
        assert_eq!(refused(&["ARM", "CORE", "ARM"], 2), "3 sides named (ARM, CORE, ARM) for 2 players: name one side a player at most");
        assert_eq!(player_sides(&[side("ARM")], &[], 2).unwrap_err().to_string(), "two sides are needed to play; the data has ARM");
    }
}
