//! TA42 AI's brain: TA Reborn's own computer player, Reborn AI (`crates/ta_ai`, the starter kit's
//! `ta_ai`), taken further by the changes nl-saw made for TA42 AI (TA Reborn's pull request 248),
//! brought into a mod of its own. `git diff --no-index crates/ta_ai/src sdk/ta42/brain/src` shows
//! every one; README.md beside this crate tells what they do.
//!
//! What it adds to Reborn AI's play:
//!
//! - **Zones** (`zones`): the map cut into tiles of land and water, each joined to its
//!   neighbours, with a ledger of each one's worth (metal, our buildings) and the threat in it,
//!   ours and the enemy's, by kind (`threat`: direct and indirect fire, anti-air, aircraft,
//!   ships), kept afresh each think from what its side sees and remembers.
//! - **Demand-led building** (`ta42ai_build`): defences, anti-air and power where the ledger says
//!   they are wanted, before more of the usual; production held while the economy stalls.
//! - **Zone forces** (`ta42ai_unit`): groups sent at the enemy's zones worth the most against
//!   the defence seen there, raiders on the side, recalled when the base is threatened and they
//!   can be back in time; waves held until the zone ahead can be taken.
//! - **Retreat and repair** (`army`): units badly hurt where the zone is against them fall back
//!   to be mended, and hold until they are; units hurt by fire answer it, with those near them,
//!   where they have a clear shot (`Battle::clear_shot`).
//! - **The sea** (`navy`): a yard wherever its builders can put one on a war-at-sea map, the
//!   navy's own advanced yard, a fleet that gives up on what it cannot reach.
//! - **Transports** (`transport`): engineers dropped on free metal, troops on what the enemy
//!   holds, by zone.
//! - **The map's AI profile** (`profile`): whether the war is at sea, and when asked, the unit
//!   limits TA's profile for the map sets.
//! - **Its styles** (`ta42ai`): general, rush, turtle, tech, air, land and naval, each a set of
//!   priorities over the same decisions.
//! - **Ground cut off from the base** (`SkirmishAi::place`, `cut_off`): a builder carried
//!   across the water is not sent searching the base for sites it cannot get to, think after think.
//!
//! The rest is Reborn AI's, as its own documentation tells: a deterministic player that reads
//! the battle through `ta_ai_api` alone (a [`Battle`] on its turn), iterates in a fixed order,
//! uses fixed-point arithmetic and its own seeded random numbers, and gives the orders a player
//! would. Unit choices come from unit *properties* (extractors, generators, factories, armed
//! units) rather than names, so it plays mods sensibly too.

mod adjacency;
mod air;
mod ally;
mod army;
mod clear;
mod duty;
mod economy;
mod enhance;
mod info;
mod map;
mod mobile;
mod navy;
pub mod profile;
mod projects;
mod shields;
mod ta42ai;
mod ta42ai_build;
mod ta42ai_unit;
mod ta42ai_voice;
mod threat;
mod toggle;
mod transport;
mod upgrade;
mod ways;
mod zones;

#[cfg(test)]
mod ta42_tests;

use std::cmp::Reverse;

use info::{ROLES, Role, TypeInfo};
use map::{Deposit, Grid, Vent};
use ta_ai_api::fixed::{heading_of, heading_vector};
use ta_ai_api::rng::Rng;
use ta_ai_api::world::{Occupant, World};
use ta_ai_api::{Command, Fx, FxVec3, Locomotion, Order, Seen, SignalKind, Battle, Target, Unit, UnitId};

pub use ta_ai_api::Answer;
pub use ta42ai_voice::Line;
pub use duty::{Duty, DutyEvent, DutyOfficer, DutyStatus, IdleReason, MAX_SAVED_BYTES};

/// Answers `SkirmishAi::unit_reaches` keeps before starting afresh.
const REACH_KNOWN: usize = 1 << 16;

/// Whether units of a movement class in a region get to a cell, as `SkirmishAi::unit_reaches`
/// found (the ground's regions never change). A copy starts without: they are found again.
#[derive(Default)]
struct ReachKnown(std::cell::RefCell<rustc_hash::FxHashMap<ReachQuestion, bool>>);

/// A movement class, a region of it and a cell.
type ReachQuestion = (ta_ai_api::world::MoveSpec, ta_ai_api::world::Region, (i32, i32));

impl Clone for ReachKnown {
    fn clone(&self) -> ReachKnown {
        ReachKnown::default()
    }
}

/// What a site search found (`SkirmishAi::look_for_site`).
struct Found {
    site: Option<FxVec3>,
    /// With no site for a factory, the first place that would have done but for our units' ways
    /// (`ways.rs`).
    narrow: Option<FxVec3>,
}

/// The lane (cells) every building keeps round it: vehicles are three cells wide, and a base with
/// narrower gaps traps its own constructors. (What the lane does not see to: `ways.rs`.)
const LANE: i32 = 3;

/// A map's start within this (px) of ours or an ally's is that start.
const START_NEAR: i64 = 400;
/// Enemy buildings within this (px) of one of `enemy_bases` are that base.
const BASE_NEAR: i64 = 900;
/// How long an enemy building seen unfinished, and not seen since, is taken for unfinished.
const FRAME_TICKS: u64 = 2 * MINUTE;
/// An enemy factory further than this (px) from every base known is a base of its own.
const FOUND_APART: i64 = 1500;
/// A radar contact, of a kind not known, as a threat: the reach and worth of an armed unit.
const CONTACT_RANGE: i64 = 300;
const CONTACT_WORTH: i64 = 150;
/// Missiles an enemy anti-missile defence seen is taken to stop (how many it holds is not seen).
const ANTI_STOCK: u32 = 2;

/// Decisions are made every this many ticks (staggered by player: [`Schedule`]).
const THINK_TICKS: u64 = 15;
const SECOND: u64 = 30;
const MINUTE: u64 = 60 * SECOND;
/// Ticks a spot stays off-limits after we lost a building there (times the number of
/// losses, up to four).
const LOST_SPOT_TICKS: u64 = 75 * SECOND;
/// A builder that has not started its job after this long is given something else to do.
const STUCK_TICKS: u64 = 40 * SECOND;
/// The most armed enemy aircraft seen at once (`SkirmishAi::air_pressure`) fades by one every
/// this long while fewer are in sight.
const AIR_FADE: u64 = 30 * SECOND;
/// An armed enemy aircraft in sight within this (px) of a unit of ours hurt or a building lost is
/// taken to have done it: a raid from the air there (`SkirmishAi::air_raids`), remembered this
/// long, those within `RAID_NEAR` (px) of each other one raid.
const RAIDER_NEAR: i64 = 600;
const RAID_MEMORY: u64 = 3 * MINUTE;
const RAID_NEAR: i64 = 300;
/// Armed enemy aircraft seen at once (or a raid from the air lately) from which the air is a heavy
/// threat (`SkirmishAi::air_heavy`): anti-aircraft comes before more of what it would bomb.
const HEAVY_AIR: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    /// The lines of a map's AI profile it keeps to ([`profile::Plan`]): Normal keeps to `medium`'s.
    pub fn plan(self) -> profile::Plan {
        match self {
            Difficulty::Easy => profile::Plan::Easy,
            Difficulty::Normal => profile::Plan::Medium,
            Difficulty::Hard => profile::Plan::Hard,
        }
    }
}

/// How a computer player plays, whatever its difficulty: its personality, as Forged Alliance's
/// computer players had them. It shapes what it builds and when it attacks. (Saved games and
/// replays keep it by its place in this list: new ones go at the end.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Persona {
    /// A bit of everything: the economy and an army, towers, the tiers in turn.
    #[default]
    Balanced,
    /// Attacks early and often with its first units; more factories, the tiers late.
    Rush,
    /// Fortifies: towers and heavy defences, anti-nuclear cover, long-range guns; attacks
    /// late, in force.
    Turtle,
    /// Races up the tiers: advanced units, experimentals and nuclear missiles as soon as it can.
    Tech,
    /// Takes to the air: an aircraft plant early, bombers and gunships.
    Air,
    /// Takes to the sea: shipyards early, a big fleet — a yard wherever its builders can put
    /// one up, not only where the sea reaches the enemy (on dry land, it plays as Balanced).
    Naval,
    /// One of the others, drawn from the game's seed (every machine of a game draws the same).
    Random,
    /// TA42AI-style general AI: zone threat/value, demand-driven building and combined-arms attacks.
    Ta42Ai,
    /// TA42AI-style rush: low-tier land production and early pressure.
    Ta42AiRush,
    /// TA42AI-style turtles: high-tier defences and a late, strong attack.
    Ta42AiTurtle,
    /// TA42AI-style tech: high-tier production and TA42AI economy priorities.
    Ta42AiTech,
    /// TA42AI-style air: air production and TA42AI threat/zone management.
    Ta42AiAir,
    /// TA42AI-style land: land production and TA42AI threat/zone management.
    Ta42AiLand,
    /// TA42AI-style navy: naval production and TA42AI threat/zone management.
    Ta42AiNaval,
    /// One of the TA42AI variants, drawn from the game's seed on every machine.
    Ta42AiRandom,
}

impl Persona {
    /// Every persona, in the order the interface lists them.
    pub const ALL: [Persona; 15] = [
        Persona::Balanced, Persona::Rush, Persona::Turtle, Persona::Tech, Persona::Air, Persona::Naval, Persona::Random,
        Persona::Ta42Ai, Persona::Ta42AiRush, Persona::Ta42AiTurtle, Persona::Ta42AiTech, Persona::Ta42AiAir, Persona::Ta42AiLand, Persona::Ta42AiNaval, Persona::Ta42AiRandom,
    ];

    /// Its name in settings files and logs.
    pub fn key(self) -> &'static str {
        match self {
            Persona::Balanced => "balanced",
            Persona::Rush => "rush",
            Persona::Turtle => "turtle",
            Persona::Tech => "tech",
            Persona::Air => "air",
            Persona::Naval => "naval",
            Persona::Random => "random",
            Persona::Ta42Ai => "ta42ai",
            Persona::Ta42AiRush => "ta42ai-rush",
            Persona::Ta42AiTurtle => "ta42ai-turtle",
            Persona::Ta42AiTech => "ta42ai-tech",
            Persona::Ta42AiAir => "ta42ai-air",
            Persona::Ta42AiLand => "ta42ai-land",
            Persona::Ta42AiNaval => "ta42ai-naval",
            Persona::Ta42AiRandom => "ta42ai-random",
        }
    }

    /// The legacy tuning persona behind this one; TA42AI variants use the same difficulty tuning
    /// as their legacy counterpart while their [`ta42ai::Profile`] enables the TA42AI decision mode.
    pub fn base(self) -> Persona {
        match self {
            Persona::Ta42Ai => Persona::Balanced,
            Persona::Ta42AiRush => Persona::Rush,
            Persona::Ta42AiTurtle => Persona::Turtle,
            Persona::Ta42AiTech => Persona::Tech,
            Persona::Ta42AiAir => Persona::Air,
            Persona::Ta42AiLand => Persona::Balanced,
            Persona::Ta42AiNaval => Persona::Naval,
            Persona::Ta42AiRandom => Persona::Random,
            other => other,
        }
    }

    /// The persona of a name ([`Persona::key`]), any case.
    pub fn from_key(key: &str) -> Option<Persona> {
        Persona::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Its number on the wire (the lobby's seats): its place in [`Persona::ALL`].
    pub fn code(self) -> u8 {
        Persona::ALL.iter().position(|&p| p == self).unwrap_or(0) as u8
    }

    pub fn from_code(code: u8) -> Option<Persona> {
        Persona::ALL.get(code as usize).copied()
    }

    /// The persona played: [`Persona::Random`] drawn from the legacy personas, or
    /// [`Persona::Ta42AiRandom`] from the TA42AI variants, from the game's seed and the player's
    /// number (the same on every machine); the others as they are.
    pub fn resolve(self, seed: u64, player: u8) -> Persona {
        let pool: &[Persona] = match self {
            Persona::Random => &Persona::ALL[..6],
            Persona::Ta42AiRandom => &Persona::ALL[7..14],
            _ => return self,
        };
        let mut x = seed ^ 0x9E37_79B9_7F4A_7C15 ^ (player as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 31;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 29;
        pool[(x % pool.len() as u64) as usize]
    }

    /// Whether this is one of the TA42AI personas (as opposed to a legacy personality).
    pub fn is_ta42ai(self) -> bool {
        matches!(
            self,
            Persona::Ta42Ai
                | Persona::Ta42AiRush
                | Persona::Ta42AiTurtle
                | Persona::Ta42AiTech
                | Persona::Ta42AiAir
                | Persona::Ta42AiLand
                | Persona::Ta42AiNaval
                | Persona::Ta42AiRandom
        )
    }
}

/// Tuning per difficulty.
#[derive(Clone)]
struct Params {
    /// Earliest minute for the first advanced factory, and the metal income it needs.
    tech_minute: u64,
    tech_income: i64,
    /// Constructors wanted: `builders_base + minutes / builders_div`, capped.
    builders_base: usize,
    builders_div: u64,
    builders_cap: usize,
    adv_builders: usize,
    towers: bool,
    /// Extractors go this far into contested ground: a deposit's distance to our base may
    /// be this percentage of its distance to the enemy's.
    reach_pct: i64,
    /// Attack waves: army cost needed for the first wave, growth per wave, pause between.
    wave_base: i64,
    wave_growth: i64,
    wave_cooldown: u64,
    max_factories: usize,
    /// Metal makers at most (they need power we could spend on units).
    max_makers: usize,
    nuke_minute: u64,
    anti_nukes: usize,
    silos: usize,
    strike_group: usize,
    /// Combat units at most (more only slows the game down).
    army_cap: usize,
    /// Army size that commits a wave on its own, whatever the cap (TA42AI only).
    forced_attack_floor: usize,
    /// Least time between two units from one factory (a slower hand on Easy).
    produce_gap: u64,
    /// Pick combat units from the best few (else from everything on offer).
    choose_best: bool,
    /// Rate combat units by what a budget of them is worth in a fight (see
    /// `TypeInfo::efficiency`) rather than per unit.
    efficient: bool,
    /// While the army is worth less than this percentage of our buildings, builders help
    /// the factories instead of starting optional economy projects (0: never).
    army_ratio: i64,
    /// Battle handling: hurt units fall back to be repaired, fire is concentrated.
    micro: bool,
    /// Constructors that fly or hover kept for the metal on other islands (at most).
    expanders: usize,
    /// Extractor upgrades under way at once, advanced power plants going up at once, towers beyond
    /// the usual, transports for a stranded army (at most). (TA42AI starts one advanced power
    /// plant at a time; legacy personas keep this value.)
    upgrades: usize,
    power_plants: usize,
    extra_towers: usize,
    transports: usize,
    /// Island wars (no land route to the enemy): a scout plane finds the enemy Commander and
    /// bombers massed for it strike it (`army.rs`). Hard only (at sea against Hard without
    /// it: +19.5% margin over 80 games, 24 outright wins to 6).
    air_doctrine: bool,
    /// Projects (`projects.rs`): the first anti-nuclear defence with no enemy silo seen (from
    /// this minute); long-range guns (at most, from this minute); experimentals (at once,
    /// from this minute); heavy defences (Annihilators, Doomsday Machines: at most, from this
    /// minute); tactical launchers (at most, from this minute: a mod's, Forged Alliance's);
    /// tactical missile defences against an enemy launcher seen (at most).
    tactical: usize,
    tactical_minute: u64,
    tactical_covers: usize,
    /// While a project saved for is under way (an experimental, a strategic silo) on short
    /// metal, the share (percent) of our factories that stand, the lowest tier first, leaving
    /// it the metal (`economy.rs`: `standing_for_projects`).
    save_share: usize,
    anti_minute: u64,
    long_guns: usize,
    long_gun_minute: u64,
    experimentals: usize,
    experimental_minute: u64,
    heavy_towers: usize,
    heavy_minute: u64,
    /// The share (percent, at most) of the units a factory turns out at its top tier once the
    /// economy has grown (`economy.rs`: `top_tier_share`).
    top_tier: i64,
    /// The persona's leanings: an aircraft plant first and more planes; shipyards first and a
    /// bigger fleet (more aircraft or warships at most, beyond the usual).
    air_first: bool,
    naval_first: bool,
    more_planes: usize,
    more_ships: usize,
    /// Towers on the approach (`defense_task`): one more every `tower_pace` minutes, at most
    /// `tower_cap`; whether they are the strongest the budget buys rather than the most fight
    /// for the metal, and whether they go up before the constructors help at the factories
    /// (a Turtle's).
    tower_pace: u64,
    tower_cap: usize,
    sturdy_towers: bool,
    towers_first: bool,
    /// Upgrades in place and enhancements (`upgrade.rs`, `enhance.rs`): the minute extractors
    /// start upgrading, and whether we are eager for tech (a Tech persona): the engineering suites
    /// past the first and a gun upgrade as soon as the tech economy allows, rather than once our
    /// factories are of the suite's tier. (The factories' climb follows `tech_minute` and
    /// `tech_income`.)
    mex_upgrade_minute: u64,
    tech_eager: bool,
    /// Wreckage closing our units' way is cleared (`clear.rs`; off for experiments).
    clear_way: bool,
    /// Buildings leave our units their ways out of the base (`ways.rs`), and extractors on metal
    /// ground keep the lane every other building does (off for experiments).
    ways: bool,
}

impl Params {
    fn for_difficulty(d: Difficulty) -> Params {
        match d {
            Difficulty::Easy => Params {
                tech_minute: 14,
                tech_income: 10,
                builders_base: 2,
                builders_div: 4,
                builders_cap: 4,
                adv_builders: 1,
                towers: false,
                reach_pct: 80,
                // Small waves, sent as soon as they are ready: easy to beat one by one.
                wave_base: 600,
                wave_growth: 150,
                wave_cooldown: 90 * SECOND,
                max_factories: 1,
                max_makers: 6,
                nuke_minute: u64::MAX,
                anti_nukes: 1,
                silos: 0,
                strike_group: 5,
                army_cap: 25,
                forced_attack_floor: 0,
                produce_gap: 45 * SECOND,
                choose_best: false,
                efficient: false,
                army_ratio: 0,
                micro: false,
                expanders: 1,
                upgrades: 0,
                power_plants: 1,
                extra_towers: 0,
                transports: 2,
                air_doctrine: false,
                tactical: 0,
                tactical_minute: u64::MAX,
                tactical_covers: 1,
                save_share: 0,
                anti_minute: u64::MAX,
                long_guns: 0,
                long_gun_minute: u64::MAX,
                experimentals: 0,
                experimental_minute: u64::MAX,
                heavy_towers: 0,
                heavy_minute: u64::MAX,
                top_tier: 25,
                air_first: false,
                naval_first: false,
                more_planes: 0,
                more_ships: 0,
                tower_pace: 5,
                tower_cap: 8,
                sturdy_towers: false,
                towers_first: false,
                mex_upgrade_minute: 4,
                tech_eager: false,
                clear_way: true,
                ways: true,
            },
            Difficulty::Normal => Params {
                tech_minute: 7,
                tech_income: 7,
                builders_base: 3,
                builders_div: 2,
                builders_cap: 8,
                adv_builders: 3,
                towers: true,
                reach_pct: 105,
                // Concentrated waves: a few units at a time only feed the enemy's defences.
                wave_base: 1600,
                wave_growth: 400,
                wave_cooldown: 50 * SECOND,
                max_factories: 5,
                max_makers: 40,
                nuke_minute: 24,
                anti_nukes: 1,
                silos: 1,
                strike_group: 4,
                army_cap: 120,
                forced_attack_floor: 0,
                produce_gap: 0,
                choose_best: true,
                efficient: false,
                army_ratio: 60,
                micro: false,
                expanders: 2,
                upgrades: 1,
                power_plants: 1,
                extra_towers: 0,
                transports: 8,
                air_doctrine: false,
                tactical: 1,
                tactical_minute: 18,
                tactical_covers: 2,
                save_share: 34,
                anti_minute: 22,
                long_guns: 1,
                long_gun_minute: 22,
                experimentals: 1,
                experimental_minute: 28,
                heavy_towers: 2,
                heavy_minute: 18,
                top_tier: 60,
                air_first: false,
                naval_first: false,
                more_planes: 0,
                more_ships: 0,
                tower_pace: 5,
                tower_cap: 8,
                sturdy_towers: false,
                towers_first: false,
                mex_upgrade_minute: 4,
                tech_eager: false,
                clear_way: true,
                ways: true,
            },
            Difficulty::Hard => Params {
                tech_minute: 7,
                tech_income: 7,
                builders_base: 3,
                builders_div: 2,
                builders_cap: 8,
                adv_builders: 3,
                towers: true,
                reach_pct: 105,
                // Normal's waves (bigger ones only give the enemy time), but fought better.
                wave_base: 1600,
                wave_growth: 400,
                wave_cooldown: 50 * SECOND,
                max_factories: 5,
                max_makers: 60,
                nuke_minute: 24,
                anti_nukes: 2,
                silos: 2,
                strike_group: 4,
                army_cap: 160,
                forced_attack_floor: 0,
                produce_gap: 0,
                choose_best: true,
                efficient: true,
                army_ratio: 60,
                micro: true,
                expanders: 3,
                upgrades: 2,
                power_plants: 2,
                extra_towers: 1,
                transports: 12,
                air_doctrine: true,
                tactical: 2,
                tactical_minute: 15,
                tactical_covers: 3,
                save_share: 34,
                anti_minute: 18,
                long_guns: 2,
                long_gun_minute: 18,
                experimentals: 2,
                experimental_minute: 24,
                heavy_towers: 3,
                heavy_minute: 15,
                top_tier: 75,
                air_first: false,
                naval_first: false,
                more_planes: 0,
                more_ships: 0,
                tower_pace: 5,
                tower_cap: 8,
                sturdy_towers: false,
                towers_first: false,
                mex_upgrade_minute: 4,
                tech_eager: false,
                clear_way: true,
                ways: true,
            },
        }
    }

    /// A difficulty's tuning shaped by a persona (whatever the difficulty, it plays the same
    /// way; the difficulty decides how well). Easy keeps its slow hand and stays without
    /// nuclear missiles, long-range guns and experimentals.
    fn with_persona(mut self, persona: Persona, d: Difficulty) -> Params {
        let easy = d == Difficulty::Easy;
        let later = |m: u64, by: u64| m.saturating_add(by);
        let sooner = |m: u64, by: u64| if m == u64::MAX { m } else { m.saturating_sub(by) };
        match persona.base() {
            Persona::Balanced | Persona::Random => {}
            Persona::Rush => {
                // Small waves early and often, from more factories; the tiers and the big
                // projects late.
                self.wave_base = (self.wave_base * 2 / 5).max(250);
                self.wave_growth /= 2;
                self.wave_cooldown = self.wave_cooldown * 2 / 3;
                self.max_factories += 1;
                self.army_ratio = self.army_ratio.max(90);
                self.tech_minute += 6;
                self.mex_upgrade_minute += 6;
                self.top_tier /= 3;
                self.extra_towers = 0;
                self.nuke_minute = later(self.nuke_minute, 10);
                self.anti_minute = later(self.anti_minute, 10);
                self.long_guns = 0;
                self.experimental_minute = later(self.experimental_minute, 8);
                self.heavy_towers = self.heavy_towers.min(1);
                // (The fewest missiles, the latest, and the least held back for the projects:
                // its army comes first.)
                self.tactical = self.tactical.min(1);
                self.tactical_minute = later(self.tactical_minute, 10);
                self.save_share = self.save_share.min(15);
            }
            Persona::Turtle => {
                // Towers early and many, heavy defences, anti-nuclear cover and long-range guns;
                // fewer, bigger waves.
                self.towers = true;
                self.extra_towers += if easy { 1 } else { 4 };
                self.tower_cap += if easy { 2 } else { 6 };
                self.tower_pace = if easy { 5 } else { 3 };
                self.sturdy_towers = !easy;
                self.towers_first = true;
                self.wave_base = self.wave_base * 3 / 2;
                self.wave_growth = self.wave_growth * 3 / 2;
                self.wave_cooldown = self.wave_cooldown * 3 / 2;
                self.army_ratio = self.army_ratio.min(30);
                self.heavy_towers += if easy { 0 } else { 3 };
                self.heavy_minute = sooner(self.heavy_minute, 5);
                self.anti_minute = sooner(self.anti_minute, 6);
                self.anti_nukes += (!easy) as usize;
                self.long_guns += (!easy) as usize;
                self.long_gun_minute = sooner(self.long_gun_minute, 4);
                // (Missiles at the towers that hold its enemy's army off, and cover against theirs.)
                self.tactical += (!easy) as usize;
                self.tactical_minute = sooner(self.tactical_minute, 4);
                self.tactical_covers += (!easy) as usize;
            }
            Persona::Tech => {
                // Up the tiers as soon as the economy allows: advanced constructors, the top
                // tier's units, experimentals and missiles; later, bigger waves.
                self.tech_minute = self.tech_minute.saturating_sub(3).max(4);
                self.tech_income = (self.tech_income - 2).max(4);
                self.mex_upgrade_minute = 3;
                self.tech_eager = true;
                self.adv_builders += 2;
                self.top_tier = (self.top_tier + 30).min(95);
                self.experimentals += (!easy) as usize;
                self.experimental_minute = sooner(self.experimental_minute, 8);
                self.nuke_minute = sooner(self.nuke_minute, 4);
                self.wave_base = self.wave_base * 5 / 4;
                // (More silos and launchers, sooner, and the most held back for its projects.)
                self.silos += (!easy) as usize;
                self.tactical += (!easy) as usize;
                self.tactical_minute = sooner(self.tactical_minute, 4);
                if !easy {
                    self.save_share = self.save_share.max(50);
                }
            }
            Persona::Air => {
                self.air_first = true;
                self.more_planes = if easy { 4 } else { 16 };
                self.strike_group = self.strike_group.saturating_sub(1).max(2);
            }
            Persona::Naval => {
                self.naval_first = true;
                self.more_ships = if easy { 2 } else { 12 };
            }
            _ => {}
        }
        if persona.is_ta42ai() {
            // TA42AI plays with room for the map's own per-unit limits to shape its army;
            // legacy personas keep the original TA Reborn caps.
            let (cap, floor) = match d {
                Difficulty::Easy => (800, 18),
                Difficulty::Normal => (1000, 90),
                Difficulty::Hard => (1200, 120),
            };
            self.army_cap = cap;
            self.forced_attack_floor = floor;
        }
        self
    }
}

/// When a computer player thinks: every half second of the battle (15 ticks), on one tick of the
/// half second or another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Schedule {
    /// Players take turns spread evenly over the half second ([`SkirmishAi::turn`]): none sees the
    /// others' moves sooner, and no tick carries every turn. The game's own computer players
    /// think so, and those of mods made for contracts 1.0 and 1.1.
    #[default]
    Staggered,
    /// Every player on the half second's first tick, their turns thought side by side: the
    /// computer players of mods made for contract 1.2 or later.
    Together,
}

impl Schedule {
    /// Whether `player` (of `players`) thinks on this tick; the defeated think no more.
    pub fn turn(self, player: u8, tick: u64, players: usize, defeated: bool) -> bool {
        match self {
            Schedule::Staggered => SkirmishAi::turn(player, tick, players, defeated),
            Schedule::Together => tick.is_multiple_of(THINK_TICKS) && !defeated,
        }
    }
}

#[derive(Clone)]
pub struct SkirmishAi {
    pub player: u8,
    pub difficulty: Difficulty,
    /// How it plays (a random one drawn already).
    pub persona: Persona,
    rng: Rng,
    p: Params,
    /// This brain works for a person (`DutyOfficer`): it goes only where the player has been,
    /// and never blows up a building of theirs.
    helper: bool,
    /// TA42AI-style personality priorities derived from the resolved persona.
    ta42ai: ta42ai::Profile,
    base: FxVec3,
    /// Where the enemy is, or may be: the map's starts but ours and our allies' (as a player
    /// knows them from the start), until looked at; then those seen to be bases (enemy
    /// buildings round them), and bases found elsewhere. A start found empty is dropped.
    enemy_bases: Vec<FxVec3>,
    /// Whose each of `enemy_bases` and `ally_bases` is (none known: 255, never forgotten).
    enemy_base_owners: Vec<u8>,
    /// Of `enemy_bases`, those seen to be bases (the others are starts not yet looked at).
    enemy_base_seen: Vec<bool>,
    ally_base_owners: Vec<u8>,
    info: Vec<TypeInfo>,
    /// The map's retail AI profile (`ai/*.txt`) per-unit limits for TA42AI only: -1 unlimited,
    /// 0 banned, n = at most n standing. Legacy personas keep -1 and ignore the profile.
    limits: Vec<i32>,
    /// Units of each type ordered this think, built or produced, while a profile limit applies
    /// (empty while none does): counted against it with those we have (`build_allowed`), so that
    /// two factories, or two builders, cannot each take the last one allowed.
    ordered: Vec<u32>,
    /// TA42AI-style static threat table, derived once from `info`.
    threat_profiles: Vec<threat::Profile>,
    /// TA42AI-style coarse map zones and their per-think threat/value ledger.
    zones: zones::Zones,
    deposits: Vec<Deposit>,
    vents: Vec<Vent>,
    /// Seen enemy ground firepower, enemy anti-air cover (in sight, and the anti-aircraft
    /// buildings seen before) and our own buildings, per cell.
    threat: Grid,
    enemy_aa: Grid,
    presence: Grid,
    /// Our allies' buildings, per cell, and their starts: their bases, helped when raided,
    /// their metal left to them.
    ally_presence: Grid,
    ally_bases: Vec<FxVec3>,
    /// What our allies asked of us (`ally.rs`), the first tick of signals not yet heard, and
    /// our answers, for the game to put in words.
    requests: ally::Requests,
    signals_from: u64,
    answers: Vec<Answer>,
    /// When we last called our allies to defend our base, and to one of our attacks.
    help_called: Option<u64>,
    attack_called: Option<u64>,
    reach_known: ReachKnown,
    /// Our buildings and unit health last think (to notice losses and damage).
    buildings: Vec<(UnitId, FxVec3)>,
    health: Vec<(UnitId, Fx)>,
    /// Own units hurt since the last think: (unit, last hurt tick). The attacker is not in the
    /// simulation event the AI sees, so local response infers it from nearby visible enemies.
    under_attack: Vec<(UnitId, u64)>,
    /// The site each of our builders was on its way to or at last think, and what it was to build
    /// there (to notice those lost on it).
    at_sites: Vec<(UnitId, usize, FxVec3)>,
    /// Where we recently lost buildings, and where our units were hurt.
    lost_spots: Vec<(FxVec3, u64)>,
    alerts: Vec<(FxVec3, u64)>,
    /// Recent raid/answer debug lines and local-response summaries, so repeated alerts are not
    /// printed every think.
    raid_logged: Vec<(FxVec3, u64)>,
    answer_logged: Vec<(FxVec3, u64)>,
    local_response_log: u64,
    /// Enemy buildings we have seen (id, place, type, whose), until we see their place without
    /// them or their player is out of the game; and of those, the ones last seen unfinished, and
    /// when: they guard nothing yet (one not seen for `FRAME_TICKS` is taken for finished).
    /// (Never looked up unseen: a building destroyed out of our sight is remembered until we
    /// look.)
    enemy_buildings: Vec<(UnitId, FxVec3, usize, u8)>,
    enemy_frames: std::collections::BTreeMap<UnitId, u64>,
    /// Enemy fighting units seen in the last few minutes: id, cost, when last seen, whether a
    /// ship, and whose; and where an enemy Commander was last seen, when, and whose (and its
    /// type).
    enemy_army: Vec<(UnitId, i64, u64, bool, u8)>,
    enemy_commander: Option<(UnitId, FxVec3, u64, u8)>,
    enemy_commander_type: usize,
    /// Places our army reached and found nothing to fight (not targets again until then).
    cleared: Vec<(FxVec3, u64)>,
    /// Last tick armed enemy aircraft were seen, and whether a plant of the enemy's that makes
    /// aircraft is known (seen, and not seen gone).
    enemy_air_tick: Option<u64>,
    enemy_air_plant: bool,
    /// The tick from which enemy aircraft are known to be coming (`expect_aircraft`).
    air_expected: Option<u64>,
    /// The most armed enemy aircraft seen at once lately, and when (`air_pressure`: it fades); where
    /// our units were hurt or our buildings lost with armed enemy aircraft over them lately, and when
    /// last.
    air_peak: (usize, u64),
    air_raids: Vec<(FxVec3, u64)>,
    /// Our anti-aircraft cover per cell: round each of our anti-aircraft buildings (going up too;
    /// what moves comes and goes), as far as it reaches up, its strength (`aa_strength`). And while
    /// aircraft threaten, where our economy is worth most for the cover it has (`exposed_to_air`:
    /// the place and what is there), most first, and where our mobile anti-aircraft waits (the
    /// rally point, then those places).
    own_aa: Grid,
    air_exposed: Vec<(FxVec3, i64)>,
    aa_posts: Vec<FxVec3>,
    /// Whether an enemy has a strategic silo, as we know it: one seen, or a nuclear launch of an
    /// enemy's heard (every player is told of one). Anti-nuclear cover goes up then, whatever the
    /// level and the economy (`projects.rs`).
    enemy_silo: bool,
    /// When a tactical launcher of the enemy's (`TypeInfo::tactical_silo`) was first seen: cover
    /// against its missiles is put up (`projects.rs`).
    enemy_tactical: Option<u64>,
    /// Builders waiting on a job: front order, where they stood, since when.
    stuck: Vec<(UnitId, Order, FxVec3, u64)>,
    /// Build sites that failed (type, position, tick).
    failed: Vec<(usize, FxVec3, u64)>,
    /// Build orders just given (builder, type, site, tick): a builder idle again right after
    /// had its order refused (a site it cannot reach), and the site counts as failed.
    issued: Vec<(UnitId, usize, FxVec3, u64)>,
    /// Reclaim orders just given (builder, feature, tick), likewise; and features a builder
    /// could not get to, left alone until a tick.
    issued_reclaims: Vec<(UnitId, usize, u64)>,
    unreachable_features: Vec<(usize, u64)>,
    /// Repairs (and help finishing) just ordered (builder, unit, tick), likewise; and units
    /// a builder could not get to.
    issued_repairs: Vec<(UnitId, UnitId, u64)>,
    unreachable_units: Vec<(UnitId, u64)>,
    /// Orders refused per builder (builder, when, where it stood): one refused again and
    /// again without moving is boxed in (not the sites' fault), and is left alone a while.
    refusals: Vec<(UnitId, u64, FxVec3)>,
    /// (The player's helper only.) How often each feature has been found out of a builder's reach
    /// (the memory of it grows each time: the same trip is not made every few minutes for ever).
    feature_strikes: Vec<(usize, u8)>,
    /// Constructors told to go home lately (builder, tick), and those that could
    /// not (until when they are not told again).
    issued_homes: Vec<(UnitId, u64)>,
    homeless: Vec<(UnitId, u64)>,
    /// Constructors getting away from armed enemies: until when they hold back.
    retreating: Vec<(UnitId, u64)>,
    /// When the power was last not out (`power_out`).
    lit_at: u64,
    /// The energy income an upgrade in place waits for (`run_upgrades_in_place`), 0 with none waiting.
    upgrade_power: Fx,
    /// Types no site was found for lately, and until when not to search again.
    place_failed: Vec<(usize, u64)>,
    /// Ground cut off from the base (a movement class's region, as a builder carried across the
    /// water stands on): sites round the base were free but none could be reached from it.
    /// Until when its builders are not sent searching again (TA42 AI's own: each search looks
    /// at some twenty thousand places, and a cut-off builder searched them all, for every kind
    /// of building, in one think).
    cut_off: Vec<(ta_ai_api::world::MoveSpec, ta_ai_api::world::Region, u64)>,
    /// Strips in front of our factories that must stay free (x0, z0, x1, z1).
    lanes: Vec<(i64, i64, i64, i64)>,
    /// What our units need of the ground to get out of the base (`ways.rs`).
    ways: ways::Ways,
    /// Where finished units gather.
    rally: FxVec3,
    /// Room kept free for the advanced factory (position, the type it was sized for).
    tech_site: Option<(FxVec3, usize)>,
    /// Extractors being replaced by better ones.
    upgrades: Vec<Upgrade>,
    /// Trees and rocks cluttering the base (feature indices): cleared so units can move.
    clutter: Vec<usize>,
    /// Smoothed storage fill (0..1) and wind.
    energy_avg: Fx,
    metal_avg: Fx,
    wind_avg: Fx,
    /// Energy per second left for metal makers (income minus everything else spends),
    /// averaged over a quarter of a minute or so (wind and tides make the moment's figure
    /// jump), and how much of the time lately the energy store has been full (income thrown
    /// away).
    maker_room: Fx,
    brimming: Fx,
    /// Per factory type: whether its combat units can reach the enemy by land/sea.
    reach: Vec<Option<bool>>,
    wave: u32,
    last_attack_tick: u64,
    /// The next wave, gathering before it goes in.
    muster: Option<army::Muster>,
    /// Units committed to the current attack.
    attacking: Vec<UnitId>,
    /// TA42AI hybrid zone attack and raider groups, kept apart from the global wave state.
    ta42ai_forces: Vec<ta42ai_unit::ZoneForce>,
    /// Units answering a raid: until when, and where.
    defending: Vec<(UnitId, u64, FxVec3)>,
    /// Hurt units sent home to be repaired, and since when.
    repairing: Vec<(UnitId, u64)>,
    /// TA42AI-style wounded/outmatched units holding at home until recovered (unit, until tick).
    ta42ai_retreat: Vec<(UnitId, u64)>,
    /// Lines for its allies its module has yet to say (`ta42ai_voice`), and when each key was
    /// last said.
    lines: Vec<Line>,
    said: Vec<(&'static str, u64)>,
    /// Where idle units wait: the rally point and the most exposed extractor fields.
    posts: Vec<FxVec3>,
    last_air_strike: u64,
    /// The air strike under way: its targets and planes with their cost.
    air_strike: Option<army::AirStrike>,
    /// What air strikes have destroyed and lost (worth, decaying with each strike), and
    /// until when planes are not built because they do not pay.
    air_ledger: (i64, i64),
    air_pause_until: u64,
    /// Air strikes launched (for the ladder's statistics), and those at the enemy Commander.
    pub air_strikes: u32,
    pub commander_strikes: u32,
    /// No land route from our start to the enemy's (the Commander's kind can't get there).
    island: bool,
    /// The scout plane looking for the enemy Commander, and since when bombers have been kept
    /// home for a strike on it.
    scout: Option<UnitId>,
    /// The unit sent to look at the enemy's possible starts (`run_scouting`), and when the
    /// last one was lost (another is sent a while after).
    ground_scout: Option<UnitId>,
    scout_lost: Option<u64>,
    massing_since: Option<u64>,
    /// When a plane last swept the map for what is left of an all-but-beaten enemy, and the
    /// most enemy buildings known at once.
    last_hunt: u64,
    /// When idle attackers were last sent to search for what is left of a beaten enemy, and the
    /// places searched lately, by them or by a plane, with when they may be again (`search_rounds`).
    last_search: u64,
    searched: Vec<(FxVec3, u64)>,
    enemy_buildings_peak: usize,
    /// Factories that started a unit lately, and when (Easy's slower production).
    produced: Vec<(UnitId, u64)>,
    /// Our unfinished units in factory yards last think (unit, factory), units lost there
    /// unfinished (factory, when), and factories that stopped work because of it (until when):
    /// something shoots into the yard, and every unit started there would be fed to its guns.
    yard: Vec<(UnitId, UnitId)>,
    yard_losses: Vec<(UnitId, u64)>,
    paused: Vec<(UnitId, u64)>,
    /// The commander is falling back until this tick; when it was last hurt.
    retreat_until: u64,
    commander_hit: Option<u64>,
    /// The commander's fight with what is armed and in reach of its gun.
    fight: army::Fight,
    /// Where a shipyard can go (once looked for), when we last looked and how often.
    naval: Option<navy::Naval>,
    naval_checked: u64,
    naval_tries: u8,
    /// When the yard's reach was last looked at again (the plan's was judged once, at the
    /// start), and when a yard gate last said why not.
    yard_checked: u64,
    yard_traced: u64,
    /// The tick the shipyard siting last started failing without a break (0: not failing): a
    /// site that stays blocked widens its own search over time, and the spot goes on the failed
    /// list for the three minutes that keeps them.
    site_stuck: u64,
    /// When each builder whose search round a blocked yard site found nothing may search again,
    /// and the tick of the last search: one builder searches a think. A search tries thousands of
    /// places, and a builder that cannot get to that water found nothing every think (on the
    /// largest maps a third of a module's think, then more).
    yard_search_waits: Vec<(UnitId, u64)>,
    yard_searched: Option<u64>,
    /// A sea-centric map (SeaBattle, Waterwrld): the navy is the war, so the yard gates look
    /// past where the sea reaches and keep room for more yards than a land-war map allows.
    navy_map: bool,
    /// Ships out on a strike, and when the last one set out.
    fleet: Vec<UnitId>,
    /// A navy stood at some point: the yard gate's regrow trigger is for a side that lost its
    /// navy, not for one that never had it (at the start every side is navy-less, and the gate
    /// must not open for them into a race of yards while the first warships are still building).
    navy_seen: bool,
    /// Failed fleet actions in a row — repelled off a stronger defence, or held in one place
    /// shooting at what it cannot hit. Progress at the fleet resets the streak; long enough a
    /// streak and the navy is called dead-ended.
    fleet_setbacks: u32,
    /// The navy is dead-ended: it cannot get at what the enemy has, so no more yards or warships
    /// go up and the metal turns to units that cross the water instead (a sea-centric map keeps
    /// its navy whatever, for there is nothing else to turn to).
    navy_dead_end: bool,
    /// Minute the standing shipyard went up (None with no yard standing): for the quiet
    /// setback of a yard whose fleet never engages.
    yard_up_minute: Option<u64>,
    /// Minute of the last quiet setback noted (the throttle between them).
    yard_quiet_noted: u64,
    /// Where each of our factories that build only standing is parked to build (`mobile.rs`).
    factory_posts: Vec<mobile::FactoryPost>,
    last_fleet_attack: u64,
    /// What drove the fleet back last, and when (the next strike wants more than that).
    fleet_repelled: (i64, u64),
    /// Where the fleet last got anywhere (moved on, or wore the enemy around it down: their
    /// health then), and when; places it could not get anything done at (shooting up a bank
    /// at what it can't hit), until when.
    fleet_anchor: Option<(FxVec3, u64, i64)>,
    fleet_avoid: Vec<(FxVec3, u64)>,
    /// Per movement class and sea (warships, hover and naval transports): how far every
    /// cell lies from it.
    reaches: Vec<map::Reach>,
    /// The distance fields of the plans before (`replan` starts the list again), for
    /// `prepare_reaches` to take up: a field is the ground's, the same all battle, and on the
    /// largest maps takes a twenty-fifth of a module's think to work out. Kept until taken up,
    /// however many plans later: a class whose ships were all being repaired at a re-plan needs
    /// its field again once they sail.
    kept_reaches: Vec<map::Reach>,
    /// Per unit type: whether it can get from home to the nearest enemy base by itself
    /// (aircraft and ships always count as able; ships are the fleet's business).
    crosses: Vec<bool>,
    /// The lift under way, passengers promised to transports, the units set down across
    /// the water (they fight on over there) and when the last lift ended.
    lift: Option<transport::Lift>,
    /// Recent TA42AI drop-zone choices (zone index, until tick): don't drop engineers back there
    /// while the first drop is still establishing.
    transport_drops: Vec<(usize, u64)>,
    riders: Vec<transport::Rider>,
    /// Passengers a hovercraft or a ship has just called on in vain, each with the tick until which
    /// none calls on it again.
    missed: Vec<(UnitId, u64)>,
    landed: Vec<UnitId>,
    last_lift: u64,
    /// When a transport last flew over the enemy for a look, and when an air lift was last
    /// called off (surface transports are preferred for a while after).
    scouted: u64,
    air_lift_failed: u64,
    /// Wreckage (or another feature) closing our units' way, and the work on it; where our
    /// units stood at the last looks and since when (stalls); and the ways searched lately (from,
    /// to), until when not again (`clear.rs`).
    blockers: Vec<clear::Blocker>,
    marks: Vec<(UnitId, FxVec3, u64)>,
    way_searched: Vec<(FxVec3, FxVec3, u64)>,
    search_rest: u64,
    /// What each of our long-range guns shells (where, since when: `projects.rs`).
    gun_targets: Vec<(UnitId, FxVec3, u64)>,
    /// When a plane was last sent to look at the enemy's bases for our missiles (`army.rs`:
    /// `send_recon`).
    last_recon: Option<u64>,
    /// Our side's tree leads to an experimental (or a factory of them) from what we start
    /// with: TA's Core to its Krogoth, its Arm to none.
    experimentals_reachable: bool,
    /// The energy our side's combat units cost for each metal, by tier (1 to 3; index 0 unused):
    /// TA's 6 to 8 (its economy wants ten, for what else it builds), a mod's that prices its tiers
    /// in power more, beyond that (TA: Escalation's 13 at tier 1, 18 at tier 2, 24 at tier 3). `energy_want`
    /// keeps the power up with it.
    energy_per_metal: [i64; 4],
}

/// One think's view of our forces and the enemy's.
struct Survey<'a> {
    now: u64,
    minutes: u64,
    /// A ceasefire on (no rush): until it is over no attack goes in, nor any air strike, missile,
    /// long-range shell, fleet or landing, the Commander's D-gun stays cold and raids are not
    /// answered (nobody does harm, nor fires of their own accord: `Sim::find_target`).
    ceasefire: bool,
    /// A ceasefire with more than its last 45 seconds left: no wave even gathers. (In those
    /// seconds the waves gather at the rally point, on our side, to go in as it ends. They used
    /// to set out then, and on a small map came in with the ceasefire still running.)
    peace: bool,
    own: Vec<&'a Unit>,
    /// Our units of each type, finished and unfinished alike: profile limits count them as
    /// standing units. While a limit applies, those still to come count too: waiting in a
    /// factory's queue, ordered built and not started, an extractor being upgraded to.
    type_counts: Vec<usize>,
    /// Finished mobile builders (commander included).
    builders: Vec<&'a Unit>,
    /// Finished factories.
    factories: Vec<&'a Unit>,
    /// Finished combat units out of the factory (gunships included, planes not).
    army: Vec<&'a Unit>,
    /// Finished planes (bombers, fighters).
    planes: Vec<&'a Unit>,
    /// Finished mobile anti-aircraft units.
    aa_army: Vec<&'a Unit>,
    /// Finished transports.
    transports: Vec<&'a Unit>,
    /// Our unfinished buildings (not those being taken apart).
    nanoframes: Vec<&'a Unit>,
    defenses: Vec<FxVec3>,
    /// Our units per role, finished or not.
    count: [usize; ROLES],
    /// Constructors (finished or in production), excluding the commander.
    builders_t1: usize,
    builders_t2: usize,
    aa_units: usize,
    adv_factory: bool,
    adv_factory_done: bool,
    /// The naval side's own advanced factories (the latch and the count), apart from the
    /// land's: a land advanced factory does not lock the navy out of its own advanced yard.
    adv_factory_naval: bool,
    adv_factories_naval: usize,
    /// The highest tier of our factories, finished or not (`SkirmishAi::factory_tier`).
    factory_tier: u8,
    factory_types: Vec<usize>,
    kinds: Vec<Locomotion>,
    commander: Option<&'a Unit>,
    /// Enemy units in sight (what they are known); and where those only on radar are (what
    /// they are, not).
    enemies: Vec<&'a Unit>,
    contacts: Vec<FxVec3>,
    /// Our allies' units (never targets; kept out of the line of fire).
    allies: Vec<&'a Unit>,
    m_inc: Fx,
    e_inc: Fx,
    e_exp: Fx,
    /// What the economy asked for last tick (before a store ran dry): the TA42AI stall signal.
    m_wanted: Fx,
    e_wanted: Fx,
    metal: Fx,
    energy: Fx,
    /// Storage room for energy.
    e_cap: Fx,
    /// Energy per second our running metal makers use, and all of them (switched off too).
    maker_upkeep: Fx,
    maker_capacity: Fx,
    makers: usize,
    advanced_plants: usize,
    /// Where our radar towers stand, built or going up.
    radars: Vec<FxVec3>,
    /// What our finished army and buildings are worth (cost).
    army_value: i64,
    building_value: i64,
    /// Projects (`projects.rs`), finished or not: heavy defences, long-range guns, experimentals
    /// (and factories of them).
    heavy_towers: usize,
    long_guns: usize,
    experimentals: usize,
    /// Advanced factories (`advanced_factory`), finished or not.
    adv_factories: usize,
    /// Our missile silos, finished or not, strategic and tactical (`TypeInfo::strategic_silo`,
    /// `tactical_silo`), and tactical missile defences (`TypeInfo::tactical_cover`).
    strategic_silos: usize,
    tactical_silos: usize,
    tactical_covers: usize,
    /// Energy per second our strategic silos, standing or going up, take building their missiles
    /// (at most): the power for them is put up while they are (`power_wanted`); and those of ours
    /// standing with no missile yet in their stock.
    silo_draw: i64,
    first_missiles: usize,
    /// Experimentals under way in our factories' yards, and the factory of each (TA's Krogoth in
    /// its Gantry): projects that hands help with at the factory (`help_project_task`).
    yard_projects: Vec<(&'a Unit, UnitId)>,
}

/// Jobs handed out this think.
#[derive(Default)]
struct Plan {
    reserved: Vec<(FxVec3, Fx)>,
    /// Build orders in progress per role.
    pending: [usize; ROLES],
    tech: bool,
    /// The highest tier of the factories builders are sent to put up or are putting up
    /// (`SkirmishAi::factory_tier`): a step up the tiers one at a time.
    tier: u8,
    /// (The player's helper only.) What each builder is at or was sent to this think, of the
    /// jobs that two are not sent at: a hurt unit to mend, a feature to take apart.
    claims: Vec<(UnitId, Claim)>,
    /// A project (`projects.rs`) was handed out this think: one at a time; and the projects under
    /// way builders were sent to help with this think.
    project: bool,
    hands: Vec<UnitId>,
    /// An experimental (or a factory of them) was handed out this think.
    experimental: bool,
    /// Missile silos ordered (strategic, tactical) and tactical missile defences, not yet
    /// started.
    silos: [usize; 2],
    covers: usize,
    /// Where anti-aircraft buildings are ordered, not yet started (`air.rs`: not two for one part
    /// of the economy).
    aa: Vec<FxVec3>,
    /// Shield generators ordered, not yet started (`shields.rs`: one going up at a time).
    shields: usize,
    /// Radar towers ordered, not yet started: where (`SkirmishAi::radar_task`).
    radars: Vec<FxVec3>,
}

/// A job a builder has to itself (a frame is another matter: any number of hands may build it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Claim {
    Mend(UnitId),
    Reclaim(usize),
}

impl Plan {
    fn free(&self, pos: FxVec3, r: Fx) -> bool {
        !self.reserved.iter().any(|(p, pr)| p.within_xz(pos, *pr + r))
    }

    /// Whether a builder other than `who` is at the job `claim`.
    fn claimed(&self, who: UnitId, claim: Claim) -> bool {
        self.claims.iter().any(|&(by, c)| by != who && c == claim)
    }
}

/// How the economy stands this think, as the builders' choices read it (`SkirmishAi::ledger`).
struct Ledger {
    /// Power is short: more of it is wanted.
    e_low: bool,
    /// Power has all but run out, and income does not cover what is spent.
    e_crit: bool,
    /// The energy store keeps filling up: income is being thrown away.
    overflowing: bool,
    /// Metal holds everything up.
    metal_starved: bool,
    /// Power to spare.
    power_spare: bool,
}

/// Replacing one of our extractors with a better one (a moho mine): the builder walks
/// up and reclaims the old extractor (or it self-destructs), then the new one goes on the
/// cleared deposit.
#[derive(Clone, Copy, Debug)]
struct Upgrade {
    deposit: usize,
    builder: UnitId,
    old: UnitId,
    new_type: usize,
    since: u64,
    /// Reclaim orders given for the old extractor (after two that came to nothing it is
    /// blown up instead: buildings around it can keep the builder out of reach).
    reclaims: u8,
}

#[derive(Debug)]
enum Task {
    Build(usize, FxVec3),
    /// Clear a wreck off a site, then build there.
    ReclaimBuild(usize, usize, FxVec3),
    Repair(UnitId),
    Guard(UnitId),
    Move(FxVec3),
    /// Replace our extractor on a deposit with a better type.
    Upgrade(usize, UnitId, usize),
    Reclaim(usize),
}

/// Where around the base a building goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    /// Away from the enemy (economy, strategic buildings).
    Back,
    /// Towards the enemy (defences).
    Front,
    /// Anywhere around the base.
    Ring,
}

fn dist(a: FxVec3, b: FxVec3) -> i64 {
    (a - b).length_xz().to_int()
}

fn fx(v: i64) -> Fx {
    Fx::from_int(v)
}

/// Units already given orders during this think, before the simulation applies them.
/// Puts a placement that failed (or a spot found blocked) on `failed`, the list of them kept
/// three minutes; the same spot again only renews its time. What the list answers (whether a
/// spot near a place failed lately) is the same, and a spot found blocked every think no longer
/// lengthens the list every think (each place a search tries reads it whole).
pub(crate) fn note_failed(failed: &mut Vec<(usize, FxVec3, u64)>, (type_id, pos, now): (usize, FxVec3, u64)) {
    match failed.iter_mut().find(|(t, p, _)| *t == type_id && *p == pos) {
        Some(noted) => noted.2 = noted.2.max(now),
        None => failed.push((type_id, pos, now)),
    }
}

fn ordered_units(out: &[Command]) -> rustc_hash::FxHashSet<UnitId> {
    out.iter().filter_map(|c| match c {
        Command::Order { units, .. } => Some(units),
        _ => None,
    }).flatten().copied().collect()
}

/// How near a point `n` units sent there together count as there: 320 px; under the rule
/// "modern movement" more for more of them, as their formation stands wider (40 px for each of
/// the square root of their number: a hundred reach 720 px out).
fn gathered_within(sim: &Battle, n: usize) -> Fx {
    fx(if sim.group_formations { 320 + 40 * (n as u64).isqrt() as i64 } else { 320 })
}

/// Whether `p` lies within `r` of the segment `a`–`b` (horizontal plane).
fn segment_near(a: FxVec3, b: FxVec3, p: FxVec3, r: Fx) -> bool {
    let ab = (b - a).xz();
    let ap = (p - a).xz();
    let len2 = ab.x * ab.x + ab.z * ab.z;
    if len2 <= Fx::ZERO {
        return p.within_xz(a, r);
    }
    let t = ((ap.x * ab.x + ap.z * ab.z) / len2).clamp(Fx::ZERO, Fx::ONE);
    let closest = FxVec3::new(a.x + ab.x * t, Fx::ZERO, a.z + ab.z * t);
    p.within_xz(closest, r)
}

/// The energy our side's combat units cost for each metal, by tier (`SkirmishAi::energy_per_metal`):
/// over those `reachable` from our start, what they cost in all (a tier with none takes the one
/// below's). Not the experimentals: projects of their own, their energy budgeted apart
/// (`SkirmishAi::energy_within_budget`); TA: Escalation's bosses of its tiers 4 and 5, counted in
/// tier 3, would have its tier 3 army cost some 115 energy to the metal, its others 20 or so.
fn energy_per_metal(sim: &Battle, info: &[TypeInfo], reachable: &[bool]) -> [i64; 4] {
    let mut sums = [(0i64, 0i64); 4];
    for (t, i) in info.iter().enumerate() {
        if !reachable[t] || i.role != Role::Combat || i.commander || i.experimental {
            continue;
        }
        let ty = sim.types.get(t);
        let tier = (i.tech as usize).clamp(1, 3);
        sums[tier].0 += ty.cost_metal.to_int().max(0);
        sums[tier].1 += ty.cost_energy.to_int().max(0);
    }
    let mut out = [0i64; 4];
    for tier in 1..4 {
        let (metal, energy) = sums[tier];
        out[tier] = if metal > 0 { energy / metal } else { out[tier - 1] };
    }
    out
}

impl SkirmishAi {
    /// Enemy aircraft known to be coming from `tick` on (a Conquest battle's: the enemy knows the
    /// systems the player holds, an airfield among them): from then they are a threat, as if
    /// seen (`air_threat`), and anti-aircraft goes up.
    pub fn expect_aircraft(&mut self, tick: u64) {
        self.air_expected = Some(tick);
    }

    /// Keeps to the unit limits of the map's AI profile, its difficulty's ([`profile::Limits`]):
    /// no more of a kind standing than they allow (the other styles of the brain play without
    /// them). Air transports are left free of them: TA42 AI's drops of engineers and troops need
    /// them, and TA's own profiles allow none at all (DEFAULT's and AirBattle's).
    pub fn keep_to_profile(&mut self, sim: &Battle, limits: &profile::Limits) {
        if !self.ta42ai.ta42ai {
            return;
        }
        for (i, t) in sim.types.types.iter().enumerate().take(self.limits.len()) {
            let air_transport = self.info.get(i).is_some_and(|t| t.kind == Locomotion::Air && t.transport > 0);
            self.limits[i] = match limits.of(&t.name, &t.def.category) {
                Some(most) if !air_transport => i32::try_from(most).unwrap_or(i32::MAX),
                _ => -1,
            };
        }
        self.ordered = if self.limits.iter().any(|&l| l >= 0) { vec![0; self.limits.len()] } else { Vec::new() };
    }

    /// Whether a profile limit allows another unit of this type: those we have, those under way or
    /// waiting to be (`Survey::type_counts`) and those ordered earlier in this think count.
    pub(crate) fn build_allowed(&self, s: &Survey, o: usize) -> bool {
        let limit = self.limits.get(o).copied().unwrap_or(-1);
        let ordered = self.ordered.get(o).copied().unwrap_or(0) as usize;
        limit < 0 || s.type_counts.get(o).copied().unwrap_or(0) + ordered < limit as usize
    }

    /// Notes a unit of this type ordered this think, to be built or produced (`build_allowed`).
    pub(crate) fn note_ordered(&mut self, type_id: usize) {
        if let Some(n) = self.ordered.get_mut(type_id) {
            *n += 1;
        }
    }

    /// Changes one of the level's parameters (for experiments such as the ladder's
    /// `TA_LADDER_A_TWEAKS`): `micro`, `efficient`, `towers`, `choose_best` (0 or 1),
    /// `army_cap`, `forced_attack_floor`, `max_makers`, `max_factories`, `silos`, `anti_nukes`, `strike_group`,
    /// `builders_cap`, `wave_base`, `wave_growth`, `wave_cooldown` (seconds), `army_ratio`,
    /// `reach_pct`, `tech_minute`, `expanders`, `upgrades`, `power_plants`, `extra_towers`,
    /// `transports`, `nuke_minute`, `air_doctrine` (0 or 1), `anti_minute`, `long_guns`,
    /// `long_gun_minute`, `experimentals`, `experimental_minute`, `heavy_towers`,
    /// `heavy_minute`, `top_tier` (percent), `clear_way`, `ways` (0 or 1), `tactical`,
    /// `tactical_minute`, `tactical_covers`, `save_share` (percent). False for an unknown name.
    pub fn tweak(&mut self, name: &str, value: i64) -> bool {
        let p = &mut self.p;
        let n = value.max(0) as usize;
        match name {
            "micro" => p.micro = value != 0,
            "efficient" => p.efficient = value != 0,
            "towers" => p.towers = value != 0,
            "choose_best" => p.choose_best = value != 0,
            "army_cap" => p.army_cap = n,
            "forced_attack_floor" => p.forced_attack_floor = n,
            "max_makers" => p.max_makers = n,
            "max_factories" => p.max_factories = n,
            "silos" => p.silos = n,
            "anti_nukes" => p.anti_nukes = n,
            "strike_group" => p.strike_group = n,
            "builders_cap" => p.builders_cap = n,
            "wave_base" => p.wave_base = value,
            "wave_growth" => p.wave_growth = value,
            "wave_cooldown" => p.wave_cooldown = value.max(0) as u64 * SECOND,
            "army_ratio" => p.army_ratio = value,
            "reach_pct" => p.reach_pct = value,
            "tech_minute" => p.tech_minute = value.max(0) as u64,
            "expanders" => p.expanders = n,
            "nuke_minute" => p.nuke_minute = value.max(0) as u64,
            "upgrades" => p.upgrades = n,
            "power_plants" => p.power_plants = n,
            "extra_towers" => p.extra_towers = n,
            "tower_cap" => p.tower_cap = n,
            "mex_upgrade_minute" => p.mex_upgrade_minute = value.max(0) as u64,
            "transports" => p.transports = n,
            "air_doctrine" => p.air_doctrine = value != 0,
            "anti_minute" => p.anti_minute = value.max(0) as u64,
            "long_guns" => p.long_guns = n,
            "long_gun_minute" => p.long_gun_minute = value.max(0) as u64,
            "experimentals" => p.experimentals = n,
            "experimental_minute" => p.experimental_minute = value.max(0) as u64,
            "heavy_towers" => p.heavy_towers = n,
            "heavy_minute" => p.heavy_minute = value.max(0) as u64,
            "top_tier" => p.top_tier = value.clamp(0, 100),
            "clear_way" => p.clear_way = value != 0,
            "ways" => p.ways = value != 0,
            "tactical" => p.tactical = n,
            "tactical_minute" => p.tactical_minute = value.max(0) as u64,
            "tactical_covers" => p.tactical_covers = n,
            "save_share" => p.save_share = n.min(100),
            _ => return false,
        }
        true
    }

    /// A computer player of a persona ([`Persona::Random`]: one drawn from the game's seed), for
    /// the battle as it stands.
    pub fn start(player: u8, sim: &Battle, difficulty: Difficulty, persona: Persona) -> SkirmishAi {
        let persona = persona.resolve(sim.seed, player);
        // Home is the commander, else (missions) the middle of our buildings or units.
        let centroid = |static_only: bool| {
            let pts: Vec<FxVec3> = sim
                .units()
                .filter(|u| u.owner == player)
                .filter(|u| !static_only || sim.unit_type(u).locomotion == Locomotion::Static)
                .map(|u| u.pos)
                .collect();
            (!pts.is_empty()).then(|| {
                let n = pts.len() as i64;
                let sum = pts.iter().fold(FxVec3::ZERO, |a, &p| a + p);
                FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n)
            })
        };
        let base = sim
            .units()
            .find(|u| u.owner == player && sim.unit_type(u).def.is_commander)
            .map(|u| u.pos)
            .or_else(|| centroid(true))
            .or_else(|| centroid(false))
            .unwrap_or_default();
        let allies: Vec<(u8, FxVec3)> = sim.units().filter(|u| u.owner != player && sim.allied(player, u.owner) && sim.unit_type(u).def.is_commander).map(|u| (u.owner, u.pos)).collect();
        // Where the enemy may be: the map's starts but ours and our allies' (which of them it
        // took is found by looking: see `update_bases`); an enemy start no spot of the map's
        // stands near (a mission, a map without) as the setup has it; a mission with neither,
        // the middle of the enemy's buildings, else its units.
        let taken = |p: FxVec3| p.within_xz(base, fx(START_NEAR)) || allies.iter().any(|a| p.within_xz(a.1, fx(START_NEAR)));
        let mut enemy_bases: Vec<FxVec3> = Vec::new();
        for &p in sim.start_spots {
            if !taken(p) && !enemy_bases.iter().any(|b| b.within_xz(p, fx(START_NEAR))) {
                enemy_bases.push(p);
            }
        }
        for (k, pl) in sim.players.iter().enumerate() {
            let p = pl.start;
            if sim.is_enemy(player, k as u8) && p != FxVec3::ZERO && !taken(p) && !enemy_bases.iter().any(|b| b.within_xz(p, fx(START_NEAR))) {
                enemy_bases.push(p);
            }
        }
        if enemy_bases.is_empty() {
            enemy_bases.extend(sim.enemy_centre(player, true).or_else(|| sim.enemy_centre(player, false)));
        }
        let enemy_base_owners: Vec<u8> = enemy_bases.iter().map(|_| u8::MAX).collect();
        let enemy_base_seen: Vec<bool> = enemy_bases.iter().map(|_| false).collect();
        let mut info = info::classify(sim);
        info::mark_constructors(sim, &mut info);
        info::mark_experimental_tree(sim, &mut info);
        let threat_profiles = threat::profiles(sim, &info);
        // Whether an experimental (or a factory of them) is in our side's tree, from the builders
        // we start with, a few steps down (a factory, its constructor, an advanced factory, its
        // constructor...; a factory's upgrade, and what an engineering suite adds to a menu:
        // Forged Alliance's tiers are climbed so).
        // And what our side's army costs in energy for its metal, by tier (`energy_per_metal`), over
        // the whole tree: a tier 3 army lies six steps down (a factory and a constructor a tier).
        let (experimentals_reachable, energy_per_metal, seen) = {
            let mut seen = vec![false; info.len()];
            let mut frontier: Vec<usize> = sim.units().filter(|u| u.owner == player && sim.unit_type(u).is_builder).map(|u| u.type_id).collect();
            let mut found = false;
            let mut depth = 0;
            while !frontier.is_empty() {
                let mut next = Vec::new();
                for t in frontier {
                    if std::mem::replace(&mut seen[t], true) {
                        continue;
                    }
                    found |= depth < 6 && (info[t].experimental || info[t].experimental_factory);
                    let ty = sim.types.get(t);
                    let suites = ty.enhancements.iter().flat_map(|e| e.build_options.iter().copied());
                    next.extend(ty.ai_build_options.iter().copied().chain(ty.upgrades_to).chain(suites).filter(|&o| sim.is_allowed(o)));
                }
                frontier = next;
                depth += 1;
            }
            let energy = energy_per_metal(sim, &info, &seen);
            (found, energy, seen)
        };
        let p = Params::for_difficulty(difficulty).with_persona(persona, difficulty);
        log::debug!("P{player}: energy per metal of our army by tier {energy_per_metal:?}");
        // Which movement classes get from our start to the nearest enemy start.
        let enemy = enemy_bases.iter().copied().min_by_key(|p| ((*p - base).xz().length_sq_raw(), p.x.0, p.z.0));
        let mut by_spec: Vec<(ta_ai_api::world::MoveSpec, bool)> = Vec::new();
        let crosses: Vec<bool> = info
            .iter()
            .map(|i| match (i.spec, enemy) {
                (Some(sp), Some(e)) if i.kind != Locomotion::Naval => match by_spec.iter().find(|(s, _)| *s == sp) {
                    Some(&(_, r)) => r,
                    None => {
                        let r = map::can_reach(&sim.world, &sp, base, e, 8);
                        by_spec.push((sp, r));
                        r
                    }
                },
                _ => true,
            })
            .collect();
        let ways = ways::Ways::of_side(sim, &info, seen, &crosses);
        // An island war: no basic tank or kbot gets from our start to the nearest enemy start
        // (the Commanders walk under water; they don't count).
        let island = enemy.is_some() && !info.iter().enumerate().any(|(t, i)| i.role == Role::Combat && i.kind == Locomotion::Ground && i.tech == 1 && crosses[t]);
        let mut deposits = map::find_deposits(sim);
        // Rich metal ground no feature marks, sized for our smallest extractor.
        let ext_fp = sim.types.types.iter().filter(|t| info[t.id].role == Role::Extractor && info[t.id].land && !t.needs_geo).map(|t| t.footprint).min();
        if let Some(fp) = ext_fp {
            let spots = map::find_metal_spots(sim, &deposits, fp, base);
            deposits.extend(spots);
        }
        let zones = zones::Zones::new(sim, &info, &deposits);
        SkirmishAi {
            player,
            difficulty,
            // From the game's seed: the same game replays the same way, another one doesn't.
            rng: Rng::new(0xA1 ^ ((player as u64) << 32) ^ sim.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            p,
            persona,
            helper: false,
            ta42ai: ta42ai::Profile::from_persona(persona),
            base,
            enemy_bases,
            enemy_base_owners,
            enemy_base_seen,
            ally_base_owners: allies.iter().map(|a| a.0).collect(),
            deposits,
            vents: map::find_vents(sim),
            threat: Grid::new(sim),
            enemy_aa: Grid::new(sim),
            presence: Grid::new(sim),
            ally_presence: Grid::new(sim),
            ally_bases: allies.iter().map(|a| a.1).collect(),
            requests: Default::default(),
            signals_from: 0,
            answers: Vec::new(),
            help_called: None,
            attack_called: None,
            reach_known: Default::default(),
            buildings: Vec::new(),
            health: Vec::new(),
            under_attack: Vec::new(),
            at_sites: Vec::new(),
            lost_spots: Vec::new(),
            alerts: Vec::new(),
            raid_logged: Vec::new(),
            answer_logged: Vec::new(),
            local_response_log: 0,
            enemy_buildings: Vec::new(),
            enemy_army: Vec::new(),
            enemy_commander: None,
            enemy_commander_type: 0,
            enemy_frames: Default::default(),
            cleared: Vec::new(),
            enemy_air_tick: None,
            enemy_air_plant: false,
            air_expected: None,
            air_peak: (0, 0),
            air_raids: Vec::new(),
            own_aa: Grid::new(sim),
            air_exposed: Vec::new(),
            aa_posts: Vec::new(),
            enemy_silo: false,
            enemy_tactical: None,
            stuck: Vec::new(),
            failed: Vec::new(),
            issued: Vec::new(),
            issued_reclaims: Vec::new(),
            unreachable_features: Vec::new(),
            issued_repairs: Vec::new(),
            unreachable_units: Vec::new(),
            refusals: Vec::new(),
            feature_strikes: Vec::new(),
            issued_homes: Vec::new(),
            homeless: Vec::new(),
            retreating: Vec::new(),
            lit_at: 0,
            upgrade_power: Fx::ZERO,
            place_failed: Vec::new(),
            cut_off: Vec::new(),
            lanes: Vec::new(),
            ways,
            rally: base,
            tech_site: None,
            upgrades: Vec::new(),
            clutter: Vec::new(),
            energy_avg: Fx::HALF,
            metal_avg: Fx::HALF,
            wind_avg: sim.wind,
            maker_room: Fx::ZERO,
            brimming: Fx::ZERO,
            reach: vec![None; info.len()],
            threat_profiles,
            zones,
            info,
            limits: vec![-1; sim.types.types.len()],
            ordered: Vec::new(),
            wave: 0,
            last_attack_tick: 0,
            muster: None,
            attacking: Vec::new(),
            ta42ai_forces: Vec::new(),
            defending: Vec::new(),
            repairing: Vec::new(),
            ta42ai_retreat: Vec::new(),
            lines: Vec::new(),
            said: Vec::new(),
            posts: Vec::new(),
            last_air_strike: 0,
            air_strike: None,
            air_ledger: (0, 0),
            air_pause_until: 0,
            air_strikes: 0,
            commander_strikes: 0,
            island,
            scout: None,
            ground_scout: None,
            scout_lost: None,
            massing_since: None,
            last_hunt: 0,
            last_search: 0,
            searched: Vec::new(),
            enemy_buildings_peak: 0,
            produced: Vec::new(),
            yard: Vec::new(),
            yard_losses: Vec::new(),
            paused: Vec::new(),
            retreat_until: 0,
            commander_hit: None,
            fight: Default::default(),
            naval: None,
            naval_checked: 0,
            naval_tries: 0,
            yard_checked: 0,
            yard_traced: 0,
            site_stuck: 0,
            yard_search_waits: Vec::new(),
            yard_searched: None,
            navy_map: false,
            fleet: Vec::new(),
            navy_seen: false,
            fleet_setbacks: 0,
            navy_dead_end: false,
            yard_up_minute: None,
            yard_quiet_noted: 0,
            factory_posts: Vec::new(),
            last_fleet_attack: 0,
            fleet_repelled: (0, 0),
            fleet_anchor: None,
            fleet_avoid: Vec::new(),
            reaches: Vec::new(),
            kept_reaches: Vec::new(),
            crosses,
            lift: None,
            transport_drops: Vec::new(),
            riders: Vec::new(),
            missed: Vec::new(),
            landed: Vec::new(),
            last_lift: 0,
            scouted: 0,
            air_lift_failed: 0,
            blockers: Vec::new(),
            marks: Vec::new(),
            way_searched: Vec::new(),
            search_rest: 0,
            gun_targets: Vec::new(),
            last_recon: None,
            experimentals_reachable,
            energy_per_metal,
        }
    }

    /// Marks a sea-centric map (the map's AI profile is one of a war at sea, `profile::at_sea`):
    /// the navy is the war there, so the yard gates look past where the sea reaches and keep
    /// room for more yards than the three a land-war map allows.
    pub fn set_navy_map(&mut self, on: bool) {
        self.navy_map = on;
    }

    /// Whether `player` thinks on this tick: players take turns spread evenly over the cycle
    /// (`players` of them), and the defeated think no more. ([`Schedule::Staggered`].)
    pub fn turn(player: u8, tick: u64, players: usize, defeated: bool) -> bool {
        let phase = player as u64 * THINK_TICKS / players.max(1) as u64;
        (tick + phase).is_multiple_of(THINK_TICKS) && !defeated
    }

    /// Its orders on its turn, from the battle as it stands. Whose turn it is is for the caller
    /// to say: the game's own computer players think on theirs as [`SkirmishAi::turn`] spreads
    /// them (`SkirmishAi::think`, over the game's battle); a module, when the game calls it, on
    /// its turn alone (the starter kit). (Before contract 1.2 this looked at the turn itself, as
    /// the game's own.)
    pub fn think_on(&mut self, sim: &Battle) -> Vec<Command> {
        let mut out = Vec::new();
        let s = self.survey(sim);
        if s.own.is_empty() {
            return out;
        }
        // (Nothing ordered yet this think: `build_allowed`.)
        self.ordered.fill(0);
        self.remember(sim, &s);
        self.forget_defeated(sim);
        self.update_zones(sim, &s);
        self.hear_allies(sim, &s, &mut out);
        self.note_ground(sim, &s);
        if s.now % MINUTE < THINK_TICKS {
            self.choose_rally(sim, &s);
        }
        if s.now % (10 * SECOND) < THINK_TICKS {
            self.mark_far_deposits(sim, &s);
        }
        self.plan_air_cover(sim, &s);
        self.run_makers(sim, &s, &mut out);
        self.run_extractors(sim, &s, &mut out);
        self.arm_defenses(sim, &s, &mut out);
        self.run_commander(sim, &s, &mut out);
        self.plan_navy(sim, &s);
        // Wreckage closing our units' way: constructors to reclaim it (before the builders' own
        // jobs), the army to fire on it (after its own orders).
        if self.p.clear_way {
            self.find_blockers(sim, &s, &mut out);
            self.send_clearers(sim, &s, &mut out);
        }
        // TA42AI repairs before handing idle builders new construction jobs: a mender for a
        // retreated unit is more valuable than another ordinary building.
        if self.ta42ai.ta42ai {
            self.run_repairs(sim, &s, &mut out);
        }
        self.run_builders(sim, &s, &mut out);
        self.run_upgrades_in_place(sim, &s, &mut out);
        self.run_enhancements(sim, &s, &mut out);
        self.run_toggles(sim, &s, &mut out);
        self.run_factories(sim, &s, &mut out);
        self.run_mobile_factories(sim, &s, &mut out);
        self.run_scouting(sim, &s, &mut out);
        self.run_army(sim, &s, &mut out);
        if self.ta42ai.ta42ai {
            self.run_ta42ai_zone_forces(sim, &s, &mut out);
        }
        if self.p.clear_way {
            self.fire_on_blockers(sim, &s, &mut out);
        }
        self.run_transports(sim, &s, &mut out);
        self.run_navy(sim, &s, &mut out);
        self.run_air(sim, &s, &mut out);
        self.run_silos(sim, &s, &mut out);
        self.run_long_guns(sim, &s, &mut out);
        out
    }

    /// Whether this is one of the TA42AI personas. Only these take the game's parallel think
    /// path; the base personas keep their original sequential, staggered schedule.
    pub fn is_ta42ai(&self) -> bool {
        self.ta42ai.ta42ai
    }

    /// Its fixed guns set to fire at will once finished. TA builds its long-range guns, the
    /// Doomsday Machine and the Annihilator on hold fire (`NoAutoFire=1`, `StandingFireOrder=0`)
    /// for the player to set going; a computer player sets its own going as a player would. (Not
    /// its silos, bombers, crawling bombs or snipers: its orders send those.)
    fn arm_defenses(&self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let holding: Vec<UnitId> = s
            .own
            .iter()
            .filter(|u| u.fire_state == 0 && Self::can_command(sim, u))
            .filter(|u| {
                let t = sim.unit_type(u);
                t.locomotion == Locomotion::Static
                    && t.weapons.iter().flatten().any(|&w| {
                        let w = sim.weapon_types.get(w);
                        !w.command_fire && !w.def.stockpile && !w.def.interceptor
                    })
            })
            .map(|u| u.id)
            .collect();
        if !holding.is_empty() {
            out.push(Command::SetStates { player: self.player, units: holding, fire: Some(2), movement: None });
        }
    }

    // ---- Survey and memory -----------------------------------------------------------------

    /// Units under script control, aboard a transport or driven by their owner (the first-person
    /// view's `Command::DirectControl`, which takes no orders until it is let go) retain their own
    /// orders.
    fn can_command(sim: &Battle, u: &Unit) -> bool {
        // (A drone keeps by the unit it guards: `Unit::drone_of`.)
        !u.dead && u.is_complete() && u.carried_by.is_none() && u.direct_control.is_none() && u.drone_of.is_none() && !sim.runs_mission_script(u.id)
            && !matches!(u.orders.front(), Some(Order::Wait(_) | Order::WaitAttacked(_) | Order::AttackType(_) | Order::SetStates { .. } | Order::Patrol(_)))
    }

    fn survey<'a>(&self, sim: &Battle<'a>) -> Survey<'a> {
        let now = sim.tick;
        let eco = &sim.players[self.player as usize].economy;
        let mut s = Survey {
            now,
            minutes: now / MINUTE,
            ceasefire: sim.ceasefire_left().is_some(),
            peace: sim.ceasefire_left().is_some_and(|left| left > 45 * SECOND),
            own: Vec::new(),
            type_counts: vec![0; sim.types.types.len()],
            builders: Vec::new(),
            factories: Vec::new(),
            army: Vec::new(),
            planes: Vec::new(),
            aa_army: Vec::new(),
            transports: Vec::new(),
            nanoframes: Vec::new(),
            defenses: Vec::new(),
            count: [0; ROLES],
            builders_t1: 0,
            builders_t2: 0,
            aa_units: 0,
            adv_factory: false,
            adv_factory_done: false,
            adv_factory_naval: false,
            adv_factories_naval: 0,
            factory_tier: 0,
            factory_types: Vec::new(),
            kinds: Vec::new(),
            commander: None,
            enemies: Vec::new(),
            contacts: Vec::new(),
            allies: Vec::new(),
            m_inc: eco.metal_income,
            e_inc: eco.energy_income,
            e_exp: eco.energy_expense,
            m_wanted: eco.metal_wanted,
            e_wanted: eco.energy_wanted,
            metal: eco.metal,
            energy: eco.energy,
            e_cap: eco.energy_capacity,
            maker_upkeep: Fx::ZERO,
            maker_capacity: Fx::ZERO,
            makers: 0,
            advanced_plants: 0,
            radars: Vec::new(),
            army_value: 0,
            building_value: 0,
            heavy_towers: 0,
            long_guns: 0,
            experimentals: 0,
            adv_factories: 0,
            strategic_silos: 0,
            tactical_silos: 0,
            tactical_covers: 0,
            silo_draw: 0,
            first_missiles: 0,
            yard_projects: Vec::new(),
        };
        for u in sim.units() {
            if u.dead {
                continue;
            }
            if u.owner != self.player {
                if !sim.is_enemy(self.player, u.owner) {
                    s.allies.push(u);
                } else if u.carried_by.is_none() && !sim.ai_ignores(u.id) {
                    // (A mission's `AiIgnore` units: as though they weren't there.)
                    // (A battle seen as the player sees it has the contacts on radar apart, below;
                    // one read whole, as tests read it, among its units.)
                    match sim.seen_by(u, self.player) {
                        Seen::Visible => s.enemies.push(u),
                        Seen::Radar => s.contacts.push(u.pos),
                        Seen::Hidden => {}
                    }
                }
                continue;
            }
            s.own.push(u);
            s.type_counts[u.type_id] += 1;
            let i = &self.info[u.type_id];
            s.count[i.role as usize] += 1;
            // Units following a mission script (waiting, patrolling...) are left to it.
            let done = Self::can_command(sim, u);
            let out_of_yard = done && u.factory.is_none();
            if i.long_range {
                s.long_guns += 1;
            } else if i.role == Role::Defense && i.cost >= projects::HEAVY_COST {
                s.heavy_towers += 1;
            }
            s.experimentals += (i.experimental || i.experimental_factory) as usize;
            if i.strategic_silo() {
                s.strategic_silos += 1;
                s.silo_draw += i.stock_energy;
                s.first_missiles += (done && u.stockpile == 0) as usize;
            } else if i.tactical_silo() {
                s.tactical_silos += 1;
            } else if i.tactical_cover() {
                s.tactical_covers += 1;
            }
            if i.experimental && !u.is_complete() && let Some(f) = u.factory {
                s.yard_projects.push((u, f));
            }
            match i.role {
                // (An experimental that builds: a factory on tracks, it fights with the army. One
                // that builds only standing, Forged Alliance's Fatboy, is parked to build instead:
                // `mobile.rs`.)
                Role::Builder if i.experimental => {
                    if out_of_yard && !i.build_standing {
                        s.army.push(u);
                    }
                }
                // (A factory that moves fights with the army too, making units as it goes; one that
                // builds only standing is parked to build: `mobile.rs`.)
                Role::Builder if i.mobile_factory => {
                    if out_of_yard && !i.build_standing {
                        s.army.push(u);
                    }
                }
                Role::Builder => {
                    if i.commander {
                        if done {
                            s.commander = Some(u);
                        }
                    } else if i.builds_mex || i.builds_energy || i.builds_factory {
                        if i.tech >= 2 {
                            s.builders_t2 += 1;
                        } else {
                            s.builders_t1 += 1;
                        }
                    }
                    if done && i.kind != Locomotion::Static {
                        s.builders.push(u);
                    }
                }
                Role::Factory => {
                    let adv = self.advanced_factory(sim, u.type_id);
                    s.adv_factories += adv as usize;
                    s.adv_factory |= adv;
                    s.adv_factory_done |= adv && done;
                    if i.kind == Locomotion::Naval && self.adv_yard(sim, u.type_id) {
                        s.adv_factory_naval = true;
                        s.adv_factories_naval += 1;
                    }
                    s.factory_tier = s.factory_tier.max(self.factory_tier(sim, u.type_id));
                    s.factory_types.push(u.type_id);
                    s.kinds.push(i.kind);
                    if done {
                        s.factories.push(u);
                    }
                }
                _ if i.transport > 0 => {
                    if out_of_yard {
                        s.transports.push(u);
                    }
                }
                Role::Combat if out_of_yard => {
                    if i.kind == Locomotion::Air && !i.gunship {
                        s.planes.push(u);
                    } else {
                        s.army.push(u);
                    }
                }
                Role::AntiAirUnit => {
                    s.aa_units += 1;
                    if out_of_yard {
                        s.aa_army.push(u);
                    }
                }
                Role::MetalMaker if done => {
                    s.makers += 1;
                    s.maker_capacity += i.maker_upkeep;
                    if u.activated {
                        s.maker_upkeep += i.maker_upkeep;
                    }
                }
                Role::Generator if i.energy >= fx(300) => s.advanced_plants += 1,
                Role::Defense => s.defenses.push(u.pos),
                _ => {}
            }
            let building = sim.unit_type(u).locomotion == Locomotion::Static;
            // (Not one of ours being taken apart, an old extractor making way for a better one:
            // a builder sent to finish it would only mend it as it went.)
            // (And an experimental a constructor builds in the field, Forged Alliance's.)
            if !u.is_complete() && u.factory.is_none() && (building || i.experimental) && !sim.being_taken_apart(u) {
                s.nanoframes.push(u);
            }
            if i.radar_tower {
                s.radars.push(u.pos);
            }
            if done {
                if building {
                    s.building_value += i.cost;
                } else if matches!(i.role, Role::Combat | Role::AntiAirUnit) || i.experimental {
                    s.army_value += i.cost;
                }
            }
        }
        // (A mission's `AiIgnore` units, and units hanging from a transport: as above.)
        s.contacts.extend(sim.contacts.iter().filter(|c| !c.carried && !sim.ai_ignores(c.id)).map(|c| c.pos));
        // Those still to come, where a profile limit applies: a unit waiting in a factory's queue
        // behind the one under way (whose nanoframe is counted), a building ordered and not
        // started yet, an extractor being upgraded to (`build_allowed`).
        if !self.ordered.is_empty() {
            for u in &s.own {
                for &t in u.factory_queue.iter().skip(u.build.is_some() as usize) {
                    s.type_counts[t] += 1;
                }
                let under_way = u.build.is_some() && matches!(u.orders.front(), Some(Order::Build { .. }));
                for o in u.orders.iter().skip(under_way as usize) {
                    if let Order::Build { type_id, .. } = *o {
                        s.type_counts[type_id] += 1;
                    }
                }
            }
            for up in &self.upgrades {
                s.type_counts[up.new_type] += 1;
            }
        }
        s
    }

    /// A factory that turns out advanced constructors (a real tech step, unlike a hover
    /// plant tagged LEVEL2).
    fn advanced_factory(&self, sim: &Battle, type_id: usize) -> bool {
        self.info[type_id].role == Role::Factory
            && sim.types.get(type_id).ai_build_options.iter().any(|&o| {
                let i = &self.info[o];
                i.role == Role::Builder && i.tech >= 2 && (i.builds_energy || i.builds_mex)
            })
    }

    /// The naval side's advanced yard: a shipyard whose menu holds a tech 2 constructor (TA's
    /// advanced construction subs, ARMACSUB/CORACSUB; the basic yards' constructors,
    /// ARMCS/CORCS, are tech 1). `advanced_factory` asks the same but also that the
    /// constructor build energy or metal, and TA's naval ones build none a `Generator`-roled
    /// plant counts (their builds are yards, sonar and underwater power), so it never sees
    /// them.
    fn adv_yard(&self, sim: &Battle, type_id: usize) -> bool {
        self.info[type_id].role == Role::Factory
            && self.info[type_id].kind == Locomotion::Naval
            && sim.types.get(type_id).ai_build_options.iter().any(|&o| {
                let i = &self.info[o];
                i.role == Role::Builder && i.tech >= 2
            })
    }

    /// A factory's tier: the highest tech of the constructors it turns out (those that put up
    /// extractors or power, as for `advanced_factory`: 2 and up is an advanced factory), 1 for
    /// one that turns out none, 0 for what is no factory. TA's factories come in two tiers
    /// (no factory of TA's makes a constructor past tech 2), the Supreme Commander factions'
    /// in three.
    fn factory_tier(&self, sim: &Battle, type_id: usize) -> u8 {
        if self.info[type_id].role != Role::Factory {
            return 0;
        }
        sim.types.get(type_id).ai_build_options.iter()
            .filter(|&&o| {
                let i = &self.info[o];
                i.role == Role::Builder && (i.builds_energy || i.builds_mex)
            })
            .map(|&o| self.info[o].tech)
            .max()
            .unwrap_or(1)
    }

    fn remember(&mut self, sim: &Battle, s: &Survey) {
        let now = s.now;
        let eco = &sim.players[self.player as usize].economy;
        let frac = |v: Fx, cap: Fx| if cap > Fx::ZERO { (v / cap).clamp(Fx::ZERO, Fx::ONE) } else { Fx::ZERO };
        self.energy_avg = self.energy_avg + (frac(eco.energy, eco.energy_capacity) - self.energy_avg) / 6;
        self.metal_avg = self.metal_avg + (frac(eco.metal, eco.metal_capacity) - self.metal_avg) / 6;
        self.wind_avg = self.wind_avg + (sim.wind - self.wind_avg) / 40;
        let room = eco.energy_income - eco.energy_expense + s.maker_upkeep;
        self.maker_room = self.maker_room + (room - self.maker_room) / 30;
        let full = if eco.energy * 100 >= eco.energy_capacity * 97 { Fx::ONE } else { Fx::ZERO };
        self.brimming = self.brimming + (full - self.brimming) / 60;

        // Buildings lost (destroyed, or nanoframes shot down): avoid the spot for a while.
        // An in-place upgrade replaces the old UnitId with a new building at the same position,
        // so a spot still occupied by one of our current buildings is not a loss.
        let now_buildings: Vec<(UnitId, FxVec3)> = s.own.iter().filter(|u| sim.unit_type(u).locomotion == Locomotion::Static).map(|u| (u.id, u.pos)).collect();
        let lost: Vec<FxVec3> = self.buildings.iter()
            .filter(|(id, _)| sim.unit(*id).is_none_or(|u| u.owner != self.player || u.dead))
            // (An extractor taken apart to make way for a better one is no loss.)
            .filter(|(id, _)| !self.upgrades.iter().any(|up| up.old == *id))
            .filter(|(_, p)| !now_buildings.iter().any(|(_, q)| q.within_xz(*p, fx(16))))
            .map(|(_, p)| *p).collect();
        // (Where we were hurt this think: a raid from the air where armed enemy aircraft are over
        // it, below.)
        let mut hurt: Vec<FxVec3> = lost.clone();
        for pos in lost {
            self.lost_spots.push((pos, now));
            self.alert(pos, now);
            for d in &mut self.deposits {
                if d.pos.within_xz(pos, fx(48)) {
                    d.losses += 1;
                    d.avoid_until = now + LOST_SPOT_TICKS * d.losses.min(4) as u64;
                }
            }
            for v in &mut self.vents {
                if v.pos.within_xz(pos, fx(64)) {
                    v.avoid_until = now + LOST_SPOT_TICKS * 2;
                }
            }
        }
        self.buildings = now_buildings;
        // Builders lost on their way to a site, or at one before its frame was laid: the place is as
        // one where a building was lost. (Nothing told so, and the next free one went for the same
        // deposit, still the nearest, and the one after it, each to the same guns: ten in six
        // minutes, and a factory making nothing else.)
        let at_sites: Vec<(UnitId, usize, FxVec3)> = s
            .builders
            .iter()
            .filter_map(|b| b.orders.iter().find_map(|o| if let Order::Build { type_id, pos } = o { Some((b.id, *type_id, *pos)) } else { None }))
            .collect();
        for (id, type_id, pos) in std::mem::replace(&mut self.at_sites, at_sites) {
            if sim.unit(id).is_some_and(|u| !u.dead) {
                continue;
            }
            if self.info[type_id].role != Role::Extractor {
                note_failed(&mut self.failed, (type_id, pos, now));
                continue;
            }
            // (Once, where its frame went with it.)
            for d in self.deposits.iter_mut().filter(|d| d.avoid_until <= now && d.pos.within_xz(pos, fx(48))) {
                d.losses += 1;
                d.avoid_until = now + LOST_SPOT_TICKS * d.losses.min(4) as u64;
            }
        }
        self.lost_spots.retain(|(_, t)| now < t + 4 * MINUTE);
        self.failed.retain(|(_, _, t)| now < t + 3 * MINUTE);

        // Units lost unfinished in a factory's yard (finished ones walk out alive).
        let yard: Vec<(UnitId, UnitId)> = s.own.iter().filter(|u| !u.is_complete()).filter_map(|u| u.factory.map(|f| (u.id, f))).collect();
        let me = self.player;
        let lost: Vec<(UnitId, FxVec3)> = std::mem::replace(&mut self.yard, yard)
            .into_iter()
            .filter(|&(id, _)| sim.unit(id).is_none_or(|u| u.dead))
            .filter_map(|(_, f)| sim.unit(f).filter(|fu| !fu.dead && fu.owner == me).map(|fu| (f, fu.pos)))
            .collect();
        for (f, at) in lost {
            self.yard_losses.push((f, now));
            self.alert(at, now);
        }
        self.yard_losses.retain(|&(_, t)| now < t + MINUTE);

        // Damage since last think.
        let mut health: Vec<(UnitId, Fx)> = Vec::with_capacity(s.own.len());
        for u in &s.own {
            if let Ok(i) = self.health.binary_search_by_key(&u.id, |(id, _)| *id) && u.health + Fx::ONE < self.health[i].1 {
                self.alert(u.pos, now);
                hurt.push(u.pos);
                match self.under_attack.iter_mut().find(|(id, _)| *id == u.id) {
                    Some(known) => known.1 = now,
                    None => self.under_attack.push((u.id, now)),
                }
                if self.info[u.type_id].commander {
                    self.commander_hit = Some(now);
                }
            }
            health.push((u.id, u.health));
        }
        health.sort_by_key(|(id, _)| *id);
        self.health = health;
        self.alerts.retain(|(_, t)| now < t + 30 * SECOND);
        self.under_attack.retain(|&(id, t)| now < t + 8 * SECOND && sim.unit(id).is_some_and(|u| !u.dead && u.owner == me));

        // What we see of the enemy, and what we remember of it (looked up by unit: a big battle
        // shows thousands). Radar shows where something is, not what: a threat of a kind not
        // known. Nothing out of our sight is looked up: a building is remembered until we see
        // its place without it, an army for a few minutes, a Commander until we see it gone
        // from where it was.
        self.threat.clear();
        self.enemy_aa.clear();
        let mut raiders: Vec<FxVec3> = Vec::new();
        let mut known_buildings: rustc_hash::FxHashMap<UnitId, usize> = self.enemy_buildings.iter().enumerate().map(|(k, b)| (b.0, k)).collect();
        let mut known_army: rustc_hash::FxHashMap<UnitId, usize> = self.enemy_army.iter().enumerate().map(|(k, a)| (a.0, k)).collect();
        let seen_now: rustc_hash::FxHashSet<UnitId> = s.enemies.iter().map(|e| e.id).collect();
        for e in &s.enemies {
            let i = &self.info[e.type_id];
            let kind = sim.unit_type(e).locomotion;
            if !e.is_complete() {
                // Nanoframes are harmless, but still buildings worth knowing about.
            } else if kind == Locomotion::Air {
                if i.ground_dps > 0 {
                    raiders.push(e.pos);
                }
            } else {
                if i.ground_dps > 0 {
                    self.threat.add_disc(e.pos, i.range.max(150) + 64, i.worth);
                }
                if i.air_dps > 0 {
                    self.enemy_aa.add_disc(e.pos, 500, i.worth);
                }
            }
            // (Strategic missiles alone call for anti-nukes: a mod's tactical launcher's call for
            // tactical cover.)
            if i.strategic_silo() {
                if !self.enemy_silo {
                    log::debug!("{} min: P{} sees an enemy's strategic silo, {}", s.minutes, self.player, sim.unit_type(e).name);
                }
                self.enemy_silo = true;
            } else if i.tactical_silo() && self.enemy_tactical.is_none() {
                self.enemy_tactical = Some(now);
            }
            if kind == Locomotion::Static {
                // (Whose it is, as we see it: one taken over has changed hands.)
                match known_buildings.get(&e.id) {
                    Some(&k) => self.enemy_buildings[k].3 = e.owner,
                    None => {
                        known_buildings.insert(e.id, self.enemy_buildings.len());
                        self.enemy_buildings.push((e.id, e.pos, e.type_id, e.owner));
                    }
                }
                if e.is_complete() {
                    self.enemy_frames.remove(&e.id);
                } else {
                    self.enemy_frames.insert(e.id, now);
                }
            }
            if e.is_complete() && kind != Locomotion::Static && (i.ground_dps > 0 || i.air_dps > 0) {
                match known_army.get(&e.id) {
                    Some(&k) => (self.enemy_army[k].2, self.enemy_army[k].4) = (now, e.owner),
                    None => {
                        known_army.insert(e.id, self.enemy_army.len());
                        self.enemy_army.push((e.id, i.worth, now, kind == Locomotion::Naval, e.owner));
                    }
                }
            }
            if i.commander {
                self.enemy_commander = Some((e.id, e.pos, now, e.owner));
                self.enemy_commander_type = e.type_id;
            }
        }
        // Every player is told of a nuclear launch (the game's "Nuclear launch detected!", wherever
        // the silo stands): an enemy's tells us it has a strategic silo, seen or not. (Computer
        // allies that never saw the enemy's silo put up no cover and went on being nuked.)
        if !self.enemy_silo && sim.launches.iter().any(|p| sim.is_enemy(self.player, p.owner_player)) {
            log::debug!("{} min: P{} hears of an enemy's nuclear launch", s.minutes, self.player);
            self.enemy_silo = true;
        }
        for &c in &s.contacts {
            self.threat.add_disc(c, CONTACT_RANGE, CONTACT_WORTH);
        }
        if !raiders.is_empty() {
            self.enemy_air_tick = Some(now);
            if raiders.len() >= self.air_pressure(now) {
                self.air_peak = (raiders.len(), now);
            }
        }
        // Raids from the air: where we were hurt this think with armed enemy aircraft over it (a
        // player sees the bombers over what burns).
        for &p in &hurt {
            if !raiders.iter().any(|r| r.within_xz(p, fx(RAIDER_NEAR))) {
                continue;
            }
            match self.air_raids.iter_mut().find(|(q, _)| q.within_xz(p, fx(RAID_NEAR))) {
                Some(r) => r.1 = now,
                None => self.air_raids.push((p, now)),
            }
        }
        self.air_raids.retain(|&(_, t)| now < t + RAID_MEMORY);
        // Gone from where we look (destroyed, or taken: a building of ours or an ally's there
        // now is no enemy's).
        let friendly: rustc_hash::FxHashSet<_> = s.own.iter().chain(&s.allies).map(|u| u.id).collect();
        self.enemy_buildings.retain(|&(id, p, _, _)| !friendly.contains(&id) && (seen_now.contains(&id) || !sim.in_sight(me, p)));
        let kept: rustc_hash::FxHashSet<UnitId> = self.enemy_buildings.iter().map(|b| b.0).collect();
        self.enemy_frames.retain(|id, &mut seen| kept.contains(id) && now < seen + FRAME_TICKS);
        self.enemy_buildings_peak = self.enemy_buildings_peak.max(self.enemy_buildings.len());
        self.enemy_air_plant = self.enemy_buildings.iter().any(|&(_, _, t, _)| self.info[t].role == Role::Factory && self.info[t].kind == Locomotion::Air);
        // Anti-aircraft buildings seen finished cover where they stand when out of sight too: the
        // air wing keeps off them as it would with them in sight. And the player's helper keeps
        // clear of the armed buildings it has seen when they are out of sight, too: a tower is
        // where it was, and the way back to it is no safer for the builder having run from it.
        for &(id, pos, ty, _) in &self.enemy_buildings {
            let i = &self.info[ty];
            let (armed, aa) = (self.helper && i.ground_dps > 0, i.air_dps > 0);
            if !(armed || aa) || seen_now.contains(&id) || self.enemy_frames.contains_key(&id) {
                continue;
            }
            if armed {
                self.threat.add_disc(pos, i.range.max(150) + 64, i.worth);
            }
            if aa {
                self.enemy_aa.add_disc(pos, 500, i.worth);
            }
        }
        self.enemy_army.retain(|&(id, _, seen, _, _)| !friendly.contains(&id) && now < seen + 3 * MINUTE);
        if self.enemy_commander.is_some_and(|(id, p, seen, _)| friendly.contains(&id) || now >= seen + 5 * MINUTE || !seen_now.contains(&id) && sim.in_sight(me, p)) {
            self.enemy_commander = None;
        }
        if self.update_bases(sim, s) {
            self.replan(sim);
        }
        self.cleared.retain(|&(_, until)| now < until);
        self.presence.clear();
        for u in &s.own {
            if sim.unit_type(u).locomotion == Locomotion::Static {
                self.presence.add(u.pos, 1);
            }
        }
        self.ally_presence.clear();
        for u in &s.allies {
            if sim.unit_type(u).locomotion == Locomotion::Static {
                self.ally_presence.add(u.pos, 1);
            }
        }

        // Who holds which deposit, as far as we see: ours and our allies' always, the enemy's
        // where we look (remembered; one never seen is taken as free, until a constructor sent
        // there finds it taken), and what blocks the free ones.
        for d in &mut self.deposits {
            if d.owner.is_none_or(|o| !sim.is_enemy(me, o)) || sim.in_sight(me, d.pos) {
                d.owner = None;
            }
            d.ours = None;
            d.wreck = None;
        }
        for u in s.own.iter().chain(&s.allies).chain(&s.enemies) {
            if self.info[u.type_id].role != Role::Extractor {
                continue;
            }
            if let Some(d) = self.deposits.iter_mut().find(|d| d.pos.within_xz(u.pos, fx(40))) {
                d.owner = Some(u.owner);
                if u.owner == me {
                    d.ours = Some((u.id, u.type_id));
                }
            }
        }
        for d in &mut self.deposits {
            if d.owner.is_some() {
                continue;
            }
            let (cx, cz) = World::cell_of(d.pos);
            'cells: for dz in -1..=1 {
                for dx in -1..=1 {
                    if let Occupant::Feature(f) = sim.world.occupant(cx + dx, cz + dz) {
                        d.wreck = Some(f as usize);
                        break 'cells;
                    }
                }
            }
        }
    }

    /// What the enemy army we have seen lately is worth (cost).
    fn enemy_army_value(&self) -> i64 {
        self.enemy_army.iter().map(|a| a.1).sum()
    }

    /// Our army is so much stronger than anything the enemy has shown that it should go for
    /// the kill (never on Easy).
    fn dominant(&self, s: &Survey) -> bool {
        // (Not while the enemy is not found: seeing nothing of it is no sign of strength.)
        self.difficulty != Difficulty::Easy && s.minutes >= 10 && self.enemy_base_seen.iter().any(|&b| b) && s.army_value >= self.enemy_army_value() * 5 / 2 + 1500
    }

    /// The enemy is all but gone: we dominate, and of the many buildings of theirs we have
    /// seen, a handful are left (not merely few seen: on a sea map we may never have looked).
    /// Every plane then hunts them down (see `run_air`).
    fn mopping_up(&self, s: &Survey) -> bool {
        let known = self.enemy_buildings.len();
        self.dominant(s) && s.army_value >= self.enemy_army_value() * 5 + 3000 && known <= 12 && self.enemy_buildings_peak >= 20 && known * 4 <= self.enemy_buildings_peak
    }

    /// We dominate and see nothing of the enemy but a few buildings, if any: the planes at
    /// home may strike in ones and twos, and one sweeps the map when nothing is known (idle
    /// aircraft only; production stays as it is).
    fn hunting(&self, s: &Survey) -> bool {
        self.mopping_up(s) || self.dominant(s) && s.minutes >= 15 && self.enemy_army_value() == 0 && self.enemy_buildings.len() <= 8
    }

    fn alert(&mut self, pos: FxVec3, now: u64) {
        if let Some(a) = self.alerts.iter_mut().find(|(p, _)| p.within_xz(pos, fx(200))) {
            *a = (pos, now);
        } else {
            self.alerts.push((pos, now));
        }
    }

    /// Enemy aircraft threaten us: armed ones seen in the last four minutes, a plant of the
    /// enemy's that makes them known (`enemy_air_plant`), or aircraft we were told are coming,
    /// from when they are (`expect_aircraft`).
    fn air_threat(&self, now: u64) -> bool {
        self.enemy_air_tick.is_some_and(|t| now < t + 4 * MINUTE) || self.enemy_air_plant || self.air_expected.is_some_and(|t| now >= t)
    }

    /// Players out of the game (as every player is told) take what we remember of them along:
    /// their buildings are no targets, their army no strength to be met, their Commander no
    /// quarry, the deposits they held free. And their bases are no longer theirs: an enemy's is
    /// no target, and no ground of theirs; an ally's no claim on the metal round it. (The last
    /// enemy base is kept: the battle is over then anyway.)
    fn forget_defeated(&mut self, sim: &Battle) {
        let out = |owner: u8| sim.players.get(owner as usize).is_some_and(|p| p.defeated);
        let known = self.enemy_buildings.len();
        self.enemy_buildings.retain(|b| !out(b.3));
        if self.enemy_buildings.len() < known {
            let kept: rustc_hash::FxHashSet<UnitId> = self.enemy_buildings.iter().map(|b| b.0).collect();
            self.enemy_frames.retain(|id, _| kept.contains(id));
        }
        self.enemy_army.retain(|a| !out(a.4));
        if self.enemy_commander.is_some_and(|c| out(c.3)) {
            self.enemy_commander = None;
        }
        for d in &mut self.deposits {
            if d.owner.is_some_and(out) {
                d.owner = None;
            }
        }
        if self.enemy_base_owners.iter().any(|&o| out(o)) && self.enemy_base_owners.iter().any(|&o| !out(o)) {
            let keep: Vec<bool> = self.enemy_base_owners.iter().map(|&o| !out(o)).collect();
            self.keep_bases(&keep);
            self.replan(sim);
        }
        if self.ally_base_owners.iter().any(|&o| out(o)) {
            let keep: Vec<bool> = self.ally_base_owners.iter().map(|&o| !out(o)).collect();
            let mut k = keep.iter();
            self.ally_bases.retain(|_| *k.next().unwrap_or(&true));
            self.ally_base_owners.retain(|&o| !out(o));
        }
    }

    // ---- Geometry helpers --------------------------------------------------------------------

    /// The nearest to `from` of the enemy bases seen, else of the starts where one may be.
    fn nearest_enemy_base(&self, from: FxVec3) -> Option<FxVec3> {
        let nearest = |seen: bool| self.enemy_bases.iter().zip(&self.enemy_base_seen).filter(|&(_, &b)| b == seen).map(|(&p, _)| p).min_by_key(|p| ((*p - from).xz().length_sq_raw(), p.x.0, p.z.0));
        nearest(true).or_else(|| nearest(false))
    }

    /// Unit vector from our base towards the enemy.
    fn front_dir(&self) -> FxVec3 {
        match self.nearest_enemy_base(self.base) {
            Some(e) if !e.within_xz(self.base, fx(32)) => (e - self.base).xz().normalize(),
            _ => FxVec3::new(Fx::ZERO, Fx::ZERO, Fx::ONE),
        }
    }

    fn clamp_to_map(sim: &Battle, p: FxVec3) -> FxVec3 {
        let (w, h) = sim.world.size_px();
        let mx = fx(48).min(w / 2);
        let mz = fx(48).min(h / 2);
        FxVec3::new(p.x.clamp(mx, (w - mx).max(mx)), Fx::ZERO, p.z.clamp(mz, (h - mz).max(mz)))
    }

    /// A point around the base in a zone, `radius` (plus a little) from the centre.
    fn zone_point(&mut self, sim: &Battle, zone: Zone, radius: i64) -> FxVec3 {
        let front = heading_of(self.front_dir());
        let (centre, spread) = match zone {
            Zone::Back => (front + 32768, 13000),
            Zone::Front => (front, 7000),
            Zone::Ring => (0, 32767),
        };
        let angle = centre + self.rng.range_i32(-spread, spread);
        let r = radius + self.rng.range_i32(0, 90) as i64;
        Self::clamp_to_map(sim, self.base + heading_vector(angle).scale(fx(r)))
    }

    /// Picks the rally point: in front of the base, on ground our units can reach.
    fn choose_rally(&mut self, sim: &Battle, s: &Survey) {
        let d = match self.nearest_enemy_base(self.base) {
            Some(e) => dist(e, self.base),
            None => 0,
        };
        let probe = s.commander.into_iter().chain(s.builders.iter().copied()).chain(s.army.iter().copied()).find_map(|u| self.info[u.type_id].spec.map(|sp| (u.pos, sp)));
        // The middle of what we hold (base and extractor fields), so raids anywhere are
        // answered quickly.
        let (mut sum, mut n) = (self.base.scale(fx(4)), 4i64);
        for d in self.deposits.iter().filter(|d| d.ours.is_some()) {
            sum += d.pos;
            n += 1;
        }
        let centre = FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n);
        let mut r = (d / 8).clamp(120, 350);
        loop {
            let p = Self::clamp_to_map(sim, centre + self.front_dir().scale(fx(r)));
            let reachable = probe.is_none_or(|(from, spec)| {
                let a = World::pos_to_anchor(p, spec.footprint);
                let region = map::region_at(&sim.world, &spec, from);
                region != 0 && sim.world.component(&spec, a) == region
            });
            if reachable || r <= 0 {
                self.rally = if reachable { p } else { self.base };
                break;
            }
            r -= 60;
        }
        // Guard posts: the rally point, and up to two outlying extractor fields worth
        // holding (the richest, most exposed ones), a little towards home.
        self.posts = vec![self.rally];
        let mut fields: Vec<(i64, FxVec3)> = Vec::new();
        for d in self.deposits.iter().filter(|d| d.ours.is_some()) {
            let db = dist(d.pos, self.base);
            if db < 900 || fields.iter().any(|(_, p)| p.within_xz(d.pos, fx(700))) {
                continue;
            }
            let near: Vec<&Deposit> = self.deposits.iter().filter(|e| e.ours.is_some() && e.pos.within_xz(d.pos, fx(500))).collect();
            let value: i64 = near.iter().map(|e| e.metal).sum::<i64>() + near.iter().map(|e| e.losses as i64 * 600).sum::<i64>();
            if value < 2000 {
                continue;
            }
            let n = near.len() as i64;
            let sum = near.iter().fold(FxVec3::ZERO, |a, e| a + e.pos);
            let centre = FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n);
            let home = centre + (self.base - centre).xz().normalize().scale(fx(120));
            let reachable = probe.is_none_or(|(from, spec)| map::can_reach(&sim.world, &spec, from, home, 3));
            if reachable {
                fields.push((value, home));
            }
        }
        fields.sort_by_key(|&(v, p)| (Reverse(v), p.x.0, p.z.0));
        self.posts.extend(fields.into_iter().take(2).map(|(_, p)| p));
    }

    /// A legal site for `type_id` near `near` (spiral search) that `ok` accepts. Ordinary
    /// buildings keep a free lane around them (so the base stays walkable and nobody gets
    /// boxed in), stay out of factory exits and off metal deposits and vents; factories
    /// need an open exit themselves.
    fn find_site(&self, sim: &Battle, type_id: usize, near: FxVec3, max_cells: i32, ok: &dyn Fn(FxVec3) -> bool) -> Option<FxVec3> {
        self.find_site_where(sim, type_id, near, max_cells, &|_| true, &|_| true, ok)
    }

    /// [`SkirmishAi::find_site`] for builder `b`, `ok` among whose checks is
    /// [`SkirmishAi::builder_reaches`] (`b`, `type_id`): the same site, the places out of the
    /// builder's reach left out before any other check, for the whole search at once
    /// ([`map::Near`]). On the largest maps a search with nothing in reach looked at thousands of
    /// places, each at the cost of every check, and took most of a think's allowance.
    fn find_site_for(&self, sim: &Battle, b: &Unit, type_id: usize, near: FxVec3, max_cells: i32, ok: &dyn Fn(FxVec3) -> bool) -> Option<FxVec3> {
        self.find_site_for_where(sim, b, type_id, near, max_cells, &|_| true, &|_| true, ok)
    }

    /// [`SkirmishAi::find_site_for`] with `also`, a check the module answers itself from what it
    /// keeps, asked of the places before the builder's reach (as `first` is, across the map alone),
    /// and `free`, asked as [`SkirmishAi::find_site_where`] asks it.
    #[allow(clippy::too_many_arguments)]
    fn find_site_for_where(&self, sim: &Battle, b: &Unit, type_id: usize, near: FxVec3, max_cells: i32, also: &dyn Fn(FxVec3) -> bool, free: &dyn Fn(FxVec3) -> bool, ok: &dyn Fn(FxVec3) -> bool) -> Option<FxVec3> {
        self.look_for_site_for(sim, b, type_id, near, max_cells, also, free, ok).site
    }

    /// The same search, the site it found and the one to fall back on.
    #[allow(clippy::too_many_arguments)]
    fn look_for_site_for(&self, sim: &Battle, b: &Unit, type_id: usize, near: FxVec3, max_cells: i32, also: &dyn Fn(FxVec3) -> bool, free: &dyn Fn(FxVec3) -> bool, ok: &dyn Fn(FxVec3) -> bool) -> Found {
        let Some(spec) = self.info[b.type_id].spec else { return self.look_for_site(sim, type_id, near, max_cells, also, free, ok) };
        let region = map::region_at(&sim.world, &spec, b.pos);
        // (The places' anchors in the builder's footprint lie within a cell or two of the
        // search's square in the building's; any outside the square is asked as ever.)
        let square = map::Near::new(&sim.world, &spec, region, World::pos_to_anchor(near, spec.footprint), max_cells.max(0) + 3, Self::build_slack(sim, b, type_id));
        let first = |p: FxVec3| also(p) && square.within(World::pos_to_anchor(p, spec.footprint)).unwrap_or_else(|| self.builder_reaches(sim, b, p, type_id));
        self.look_for_site(sim, type_id, near, max_cells, &first, free, ok)
    }

    /// The first place ring by ring out from `near` (`max_cells` at most) where `type_id` may go
    /// and `first`, `free` and `ok` hold. `first` is asked before the rest, of the place across the
    /// map alone (its height 0: a place it turns away costs the game nothing); `free`, a check of
    /// what the module keeps (planned for something else, under fire, failed there lately), of the
    /// places the game would have the building on, before the dearer checks of the ground round
    /// them (the lane kept free, a factory's way out); `ok` last. Which is asked first changes
    /// nothing but the cost: the first place all of them hold for is found. (In a crowded base
    /// under fire hardly a place is free: asked last, `free` let one search for a yard on the
    /// largest maps spend near a quarter of a think's fuel, most of it on the lanes round places
    /// it then turned away.)
    #[allow(clippy::too_many_arguments)]
    fn find_site_where(&self, sim: &Battle, type_id: usize, near: FxVec3, max_cells: i32, first: &dyn Fn(FxVec3) -> bool, free: &dyn Fn(FxVec3) -> bool, ok: &dyn Fn(FxVec3) -> bool) -> Option<FxVec3> {
        self.look_for_site(sim, type_id, near, max_cells, first, free, ok).site
    }

    /// The same search, and for a factory with no site what there is to fall back on: a base is
    /// better off with a factory in a corner than with none.
    #[allow(clippy::too_many_arguments)]
    fn look_for_site(&self, sim: &Battle, type_id: usize, near: FxVec3, max_cells: i32, first: &dyn Fn(FxVec3) -> bool, free: &dyn Fn(FxVec3) -> bool, ok: &dyn Fn(FxVec3) -> bool) -> Found {
        let t = sim.types.get(type_id);
        let fp = t.footprint;
        let centre = World::pos_to_anchor(near, fp);
        let resource = self.info[type_id].role == Role::Extractor || t.needs_geo;
        let factory = self.info[type_id].role == Role::Factory;
        // Last, of so many places at most, as each costs far more to ask than all before it: whether
        // the building would shut any of our units in, and what a factory makes gets out of it.
        let (mut ways, mut narrow) = (self.ways_asked(sim, type_id), None);
        for r in 0..=max_cells {
            for dz in -r..=r {
                // (Each ring's edge alone, in the order of the square's rows: a row inside the
                // square has two cells on it, its ends.)
                let step = if dz.abs() == r { 1 } else { 2 * r as usize };
                for dx in (-r..=r).step_by(step) {
                    let anchor = (centre.0 + dx, centre.1 + dz);
                    let (x, z) = World::anchor_xz(anchor, fp);
                    if !first(FxVec3::new(x, Fx::ZERO, z)) {
                        continue;
                    }
                    // (Whether the building fits there at all next, worked out from the place
                    // across the map alone: most places a search looks at are water, cliff or
                    // buildings, and where a building would stand, the highest corner under its
                    // footprint, costs more to work out than that. Which is asked first changes
                    // nothing but the cost.)
                    if !sim.can_place(type_id, FxVec3::new(x, Fx::ZERO, z)) {
                        continue;
                    }
                    let pos = sim.world.anchor_to_pos(anchor, fp);
                    // (The player's helper builds only on ground the player has seen, whatever it
                    // builds: the search outwards from a crowded base never takes it into the dark.)
                    if self.helper && !sim.explored(self.player, pos) {
                        continue;
                    }
                    if !free(pos) {
                        continue;
                    }
                    if !resource && (!Self::lane_free(sim, anchor, fp) || self.covers_resource(pos, fp) || self.blocks_exit(pos, fp)) {
                        continue;
                    }
                    if factory && !self.exit_open(sim, t, pos) {
                        continue;
                    }
                    // Not where this building failed lately (refused or blocked).
                    if self.failed.iter().any(|(ft, fp, _)| *ft == type_id && fp.within_xz(pos, fx(32))) {
                        continue;
                    }
                    if !ok(pos) {
                        continue;
                    }
                    let Some(ways) = &mut ways else { return Found { site: Some(pos), narrow: None } };
                    if self.leaves_ways(sim, ways, anchor, fp) {
                        return Found { site: Some(pos), narrow: None };
                    }
                    if factory {
                        narrow = narrow.or(Some(pos));
                    }
                    if ways.spent() {
                        log::debug!("P{} gives up on a site for {} {r} cells off", self.player, t.name);
                        return Found { site: None, narrow };
                    }
                }
            }
        }
        Found { site: None, narrow }
    }

    /// The strip in front of a factory that its units drive out through (pixels:
    /// x0, z0, x1, z1).
    fn exit_lane(pos: FxVec3, fp: (u32, u32), heading: i32) -> (i64, i64, i64, i64) {
        let dir = heading_vector(heading);
        let front = fp.0.max(fp.1) as i64 * 8;
        let a = pos + dir.scale(fx(front));
        let b = pos + dir.scale(fx(front + 150));
        let hw = fp.0.max(fp.1) as i64 * 8 + 16;
        let (ax, az, bx, bz) = (a.x.to_int(), a.z.to_int(), b.x.to_int(), b.z.to_int());
        (ax.min(bx) - hw, az.min(bz) - hw / 2, ax.max(bx) + hw, az.max(bz) + hw / 2)
    }

    fn blocks_exit(&self, pos: FxVec3, fp: (u32, u32)) -> bool {
        let (x, z) = (pos.x.to_int(), pos.z.to_int());
        let (hx, hz) = (fp.0 as i64 * 8, fp.1 as i64 * 8);
        self.lanes.iter().any(|&(x0, z0, x1, z1)| x + hx > x0 && x - hx < x1 && z + hz > z0 && z - hz < z1)
    }

    /// How the biggest unit a factory of type `t` makes moves (of those as big, the one the gentlest
    /// slope stops: the Arm's advanced kbot lab makes a spider too, which climbs out of anywhere), of
    /// those it can send out at all: no ship from a factory on dry land (`run_factories`). (TA:
    /// Escalation's Core gantry offers an amphibious transport kbot that floats, which the simulation
    /// takes for a ship: as the biggest it let no site on dry land do, and the gantry went up nowhere.)
    fn biggest_product(&self, sim: &Battle, t: &ta_ai_api::UnitType) -> Option<ta_ai_api::world::MoveSpec> {
        let ships = self.launches_ships(sim, t.id);
        t.ai_build_options.iter().filter(|&&o| ships || self.info[o].kind != Locomotion::Naval).filter_map(|&o| self.info[o].spec).max_by_key(|sp| (sp.footprint.0 * sp.footprint.1, Reverse(sp.max_slope), Reverse(sp.max_depth)))
    }

    /// Whether the ground in front of a new factory (units leave southwards) is open, and
    /// stays so (no deposit or vent an extractor or plant would later go on).
    fn exit_open(&self, sim: &Battle, t: &ta_ai_api::UnitType, pos: FxVec3) -> bool {
        let lane = Self::exit_lane(pos, t.footprint, 0);
        let inside = |p: FxVec3| {
            let (x, z) = (p.x.to_int(), p.z.to_int());
            x + 24 > lane.0 && x - 24 < lane.2 && z + 24 > lane.1 && z - 24 < lane.3
        };
        if self.deposits.iter().any(|d| d.marked && inside(d.pos)) || self.vents.iter().any(|v| inside(v.pos)) {
            return false;
        }
        // The biggest unit it makes must be able to drive a few cells straight out.
        let Some(spec) = self.biggest_product(sim, t) else { return true };
        let fp = t.footprint;
        let origin = World::footprint_origin(World::pos_to_anchor(pos, fp), fp);
        let cx = origin.0 + fp.0 as i32 / 2;
        let first = origin.1 + fp.1 as i32 + spec.footprint.1 as i32 / 2;
        (0..4).all(|dz| (-1..=1).all(|dx| sim.world.passable(&spec, (cx + dx, first + dz), None)))
    }

    /// No building (or map edge) within [`LANE`] cells of a footprint.
    fn lane_free(sim: &Battle, anchor: (i32, i32), fp: (u32, u32)) -> bool {
        let o = World::footprint_origin(anchor, fp);
        let (w, h) = (fp.0 as i32, fp.1 as i32);
        for z in o.1 - LANE..o.1 + h + LANE {
            for x in o.0 - LANE..o.0 + w + LANE {
                let inside = x >= o.0 && x < o.0 + w && z >= o.1 && z < o.1 + h;
                if !inside && matches!(sim.world.occupant(x, z), Occupant::Unit(_)) {
                    return false;
                }
            }
        }
        true
    }

    fn covers_resource(&self, pos: FxVec3, fp: (u32, u32)) -> bool {
        let r = fx(fp.0.max(fp.1) as i64 * 8 + 40);
        self.deposits.iter().any(|d| d.marked && d.pos.within_xz(pos, r)) || self.vents.iter().any(|v| v.pos.within_xz(pos, r))
    }

    /// Cells of slack a builder needs around a site to work on it (a reach longer than the map is as
    /// good as the map's length).
    fn build_slack(sim: &Battle, b: &Unit, type_id: usize) -> i32 {
        let t = sim.types.get(type_id);
        let reach = (sim.unit_type(b).build_distance.to_int() / 16).min(sim.world.width.max(sim.world.height) as i64);
        reach as i32 + (t.footprint.0.max(t.footprint.1) as i32 + 1) / 2 + 1
    }

    fn builder_reaches(&self, sim: &Battle, b: &Unit, site: FxVec3, type_id: usize) -> bool {
        match self.info[b.type_id].spec {
            None => true,
            Some(spec) => map::can_reach(&sim.world, &spec, b.pos, site, Self::build_slack(sim, b, type_id)),
        }
    }

    /// Whether a unit can get to a point (6 cells off at most). The answers are kept: the
    /// ground's regions never change, and an army of thousands asks about the same few points.
    fn unit_reaches(&self, sim: &Battle, u: &Unit, to: FxVec3) -> bool {
        let Some(spec) = self.info[u.type_id].spec else { return true };
        let region = map::region_at(&sim.world, &spec, u.pos);
        if region == 0 {
            return false;
        }
        let key = (spec, region, World::pos_to_anchor(to, spec.footprint));
        if let Some(&known) = self.reach_known.0.borrow().get(&key) {
            return known;
        }
        let reaches = sim.world.region_within(&spec, region, key.2, 6);
        let mut known = self.reach_known.0.borrow_mut();
        if known.len() >= REACH_KNOWN {
            known.clear();
        }
        known.insert(key, reaches);
        reaches
    }

    /// A site for a building in a zone around the base, reachable by the builder, not
    /// planned for something else, not under fire.
    fn place(&mut self, sim: &Battle, b: &Unit, type_id: usize, zone: Zone, radius: i64, plan: &Plan) -> Option<FxVec3> {
        self.place_where(sim, b, type_id, zone, radius, plan, &|_| true)
    }

    /// As [`SkirmishAi::place`], on a site that passes `also` too (a radar tower apart from ours).
    #[allow(clippy::too_many_arguments)]
    fn place_where(&mut self, sim: &Battle, b: &Unit, type_id: usize, zone: Zone, radius: i64, plan: &Plan, also: &dyn Fn(FxVec3) -> bool) -> Option<FxVec3> {
        if self.place_failed.iter().any(|&(t, until)| t == type_id && sim.tick < until) {
            return None;
        }
        let ground = self.info[b.type_id].spec.map(|spec| (spec, map::region_at(&sim.world, &spec, b.pos)));
        self.cut_off.retain(|&(_, _, until)| sim.tick < until);
        if ground.is_some_and(|(spec, region)| self.cut_off.iter().any(|&(s, r, _)| s == spec && r == region)) {
            return None;
        }
        let points = [self.zone_point(sim, zone, radius), self.zone_point(sim, zone, radius + 90)];
        let r = fx(sim.types.get(type_id).radius.to_int() + 16);
        // (A factory that walks and builds only standing is put up on dry land: in the sea it
        // would build nothing.)
        let dry = self.info[type_id].build_standing && self.info[type_id].kind == Locomotion::Ground;
        let free = |site: FxVec3| {
            (!dry || mobile::dry_round(sim, site, r))
                && plan.free(site, r)
                && !self.failed.iter().any(|(t, fp, _)| *t == type_id && fp.within_xz(site, fx(32)))
                && self.threat.at(site) == 0
                && !self.lost_spots.iter().any(|(p, t)| sim.tick < t + MINUTE && p.within_xz(site, fx(96)))
                && also(site)
        };
        let reaches = |site: FxVec3| self.builder_reaches(sim, b, site, type_id);
        // (Then, a crowded base: outwards from the centre. And a factory, with no place that leaves
        // our units their ways, on the first that does not.)
        let mut narrow = None;
        let site = [(points[0], 20), (points[1], 20), (self.base, 64)]
            .into_iter()
            .find_map(|(p, cells)| {
                let found = self.look_for_site_for(sim, b, type_id, p, cells, &|_| true, &free, &reaches);
                narrow = narrow.or(found.narrow);
                found.site
            })
            .or_else(|| {
                if narrow.is_some() {
                    log::debug!("P{} takes a narrow site for {}", self.player, sim.types.get(type_id).name);
                }
                narrow
            });
        // Room there was, but not where the builder can get to, nor can it get home: the ground
        // it stands on is cut off from the base (its other builders too), not the base full.
        // (The searches above left the places out of reach out first: whether one would have
        // done but for its reach is asked again, of them alone, the first such place enough.)
        if site.is_none()
            && let Some((spec, region)) = ground
            && !self.builder_reaches(sim, b, self.base, type_id)
            && {
                let out_of_reach = |site: FxVec3| !self.builder_reaches(sim, b, site, type_id);
                points.iter().any(|&p| self.find_site_where(sim, type_id, p, 20, &|_| true, &free, &out_of_reach).is_some()) || self.find_site_where(sim, type_id, self.base, 64, &|_| true, &free, &out_of_reach).is_some()
            }
        {
            log::debug!("P{} finds region {region} cut off from its base", self.player);
            self.cut_off.push((spec, region, sim.tick + 15 * SECOND));
            return None;
        }
        if site.is_none() {
            log::debug!("P{} found no site for {} ({:?} zone)", self.player, sim.types.get(type_id).name, zone as u8);
            self.place_failed.retain(|&(t, _)| t != type_id);
            self.place_failed.push((type_id, sim.tick + 15 * SECOND));
        }
        site
    }

    /// Armed enemy strength (cost) within `r` of `pos`.
    fn enemies_near(&self, s: &Survey, pos: FxVec3, r: i64) -> i64 {
        // (Radar contacts: of a kind not known, each taken for an armed one.)
        self.seen_enemies_near(s, pos, r) + s.contacts.iter().filter(|c| c.within_xz(pos, fx(r))).count() as i64 * CONTACT_WORTH
    }

    /// As [`SkirmishAi::enemies_near`], of the armed ground units in sight alone.
    fn seen_enemies_near(&self, s: &Survey, pos: FxVec3, r: i64) -> i64 {
        s.enemies
            .iter()
            .filter(|e| e.is_complete() && self.info[e.type_id].ground_dps > 0 && self.info[e.type_id].kind != Locomotion::Air && e.pos.within_xz(pos, fx(r)))
            .map(|e| self.info[e.type_id].worth)
            .sum()
    }

    /// The enemy bases kept, by `keep` (one flag each), their owners and seen flags with them.
    fn keep_bases(&mut self, keep: &[bool]) {
        let mut k = keep.iter();
        self.enemy_bases.retain(|_| *k.next().unwrap_or(&true));
        let mut k = keep.iter();
        self.enemy_base_owners.retain(|_| *k.next().unwrap_or(&true));
        let mut k = keep.iter();
        self.enemy_base_seen.retain(|_| *k.next().unwrap_or(&true));
    }

    /// What we have seen of where the enemy is, into `enemy_bases`: a start with enemy
    /// buildings in sight round it is a base of theirs (and whose); one looked at with none
    /// there, seen or remembered, is dropped (a base too, gone); an enemy factory far from
    /// every one is a base of theirs found. The last one is kept whatever we see (the enemy is
    /// somewhere: see `run_scouting`). Whether anything changed.
    fn update_bases(&mut self, sim: &Battle, s: &Survey) -> bool {
        let me = self.player;
        let mut changed = false;
        for k in 0..self.enemy_bases.len() {
            let b = self.enemy_bases[k];
            let near = s.enemies.iter().filter(|e| sim.unit_type(e).locomotion == Locomotion::Static && e.pos.within_xz(b, fx(BASE_NEAR))).min_by_key(|e| (dist(e.pos, b), e.id.slot));
            if let Some(e) = near
                && (!self.enemy_base_seen[k] || self.enemy_base_owners[k] != e.owner)
            {
                log::debug!("{} min: P{me} finds P{}'s base at ({}, {})", s.minutes, e.owner, b.x.to_int(), b.z.to_int());
                self.enemy_base_seen[k] = true;
                self.enemy_base_owners[k] = e.owner;
                changed = true;
            }
        }
        let empty: Vec<bool> = self
            .enemy_bases
            .iter()
            .map(|&b| sim.in_sight(me, b) && !self.enemy_buildings.iter().any(|(_, p, _, _)| p.within_xz(b, fx(BASE_NEAR))))
            .collect();
        if empty.iter().any(|&e| e) {
            // (The last kept: a base seen if there is one, else the first.)
            let mut keep: Vec<bool> = empty.iter().map(|&e| !e).collect();
            if !keep.iter().any(|&k| k) {
                let last = (0..keep.len()).max_by_key(|&k| (self.enemy_base_seen[k], Reverse(k))).unwrap_or(0);
                keep[last] = true;
            }
            if keep.iter().any(|&k| !k) {
                log::debug!("{} min: P{me} finds {} of the enemy's places empty", s.minutes, keep.iter().filter(|&&k| !k).count());
                self.keep_bases(&keep);
                changed = true;
            }
        }
        // Every enemy found (a base of each seen): the starts not looked at are nobody's.
        let found = |o: u8| self.enemy_base_owners.iter().zip(&self.enemy_base_seen).any(|(&w, &seen)| seen && w == o);
        let mut enemies = (0..sim.players.len() as u8).filter(|&o| sim.is_enemy(me, o) && !sim.players[o as usize].defeated).peekable();
        if enemies.peek().is_some() && enemies.all(found) && self.enemy_base_seen.iter().any(|&seen| !seen) {
            log::debug!("{} min: P{me} has found every enemy", s.minutes);
            let keep = self.enemy_base_seen.clone();
            self.keep_bases(&keep);
            changed = true;
        }
        for e in s.enemies.iter().filter(|e| self.info[e.type_id].role == Role::Factory) {
            if !self.enemy_bases.iter().any(|b| b.within_xz(e.pos, fx(FOUND_APART))) {
                log::debug!("{} min: P{me} finds a base of P{}'s at ({}, {})", s.minutes, e.owner, e.pos.x.to_int(), e.pos.z.to_int());
                self.enemy_bases.push(e.pos);
                self.enemy_base_owners.push(e.owner);
                self.enemy_base_seen.push(true);
                changed = true;
            }
        }
        changed
    }

    /// The plans made against the enemy's bases made again, as they change: which units get
    /// to the nearest by land, whether this is an island war, and what each factory's units
    /// and ships reach (found again as asked).
    fn replan(&mut self, sim: &Battle) {
        let Some(enemy) = self.nearest_enemy_base(self.base) else { return };
        let mut by_spec: Vec<(ta_ai_api::world::MoveSpec, bool)> = Vec::new();
        let base = self.base;
        self.crosses = self
            .info
            .iter()
            .map(|i| match i.spec {
                Some(sp) if i.kind != Locomotion::Naval => match by_spec.iter().find(|(s, _)| *s == sp) {
                    Some(&(_, r)) => r,
                    None => {
                        let r = map::can_reach(&sim.world, &sp, base, enemy, 8);
                        by_spec.push((sp, r));
                        r
                    }
                },
                _ => true,
            })
            .collect();
        self.island = !self.info.iter().enumerate().any(|(t, i)| i.role == Role::Combat && i.kind == Locomotion::Ground && i.tech == 1 && self.crosses[t]);
        self.ways.replan(sim, &self.info, &self.crosses);
        self.reach.iter_mut().for_each(|r| *r = None);
        let fields = std::mem::take(&mut self.reaches);
        self.kept_reaches.extend(fields);
        if let Some(n) = &self.naval {
            let reaches = self.yard_reaches(sim, n.yard, n.site);
            self.naval.as_mut().unwrap().reaches = reaches;
        }
    }
}
