//! What a computer player of TA Reborn sees of a battle, and the orders it gives.
//!
//! A computer player reads a [`Battle`] on its turn and answers with [`Command`]s. A battle is made
//! of three parts, so that a computer player need not run in the game's own process (a mod's,
//! compiled to WebAssembly) and reads the same either way:
//!
//! * the [`Catalogue`]: what never changes in a battle, its unit types, weapon types and feature
//!   definitions, made once;
//! * a [`Snapshot`]: what changes, taken for the turn (the tick, the players and their economies,
//!   every unit, the strategic missiles in flight), and the map's features, the allies' signals
//!   and the start spots, borrowed where they are kept;
//! * [`Queries`]: what the simulation works out on demand (the ground's regions and occupants, what
//!   each player sees, whether a building fits somewhere, the rules of a mission).
//!
//! The types the simulation itself uses for what a computer player reads and orders (unit ids,
//! orders, targets, signals, features, movement types, the map grid's arithmetic) are defined
//! here and re-exported by `ta_sim` where they always were; the others mirror the simulation's
//! under its names, with the fields the computer players read.
//!
//! Licensed MIT OR Apache-2.0 (the game itself is GPL-3.0-or-later): a computer player made as a
//! mod builds on it under whatever licence its author chooses.

pub mod battle;
pub mod catalogue;
pub mod command;
pub mod defs;
pub mod feature;
pub mod signal;
pub mod mark;
pub mod unit;
pub mod vision;
pub mod voice;
pub mod world;

pub use battle::{
    Adjacency, Allowance, Battle, Boost, Contact, Economy, EnhancementFit, FileError, Hit, Launch, Lists, MapFigures, Player, Queries, Snapshot, Unit, UnitFlows, WeaponState, rank_of,
    veterancy_of,
};
pub use catalogue::{
    ADJACENCY_AFFECTS, Abilities, AdjacencyAffect, AdjacencyBonus, Aura, Catalogue, Enhancement, EnhancementDef, FeatureDef, GameData, MAX_STOCKPILE, MAX_WEAPONS, MapKeys,
    RemoteView, STRATEGIC_CLASS, Shield, Slot, Toggle, UnitDef, UnitType, UnitTypes, WeaponDef, WeaponType, WeaponTypes,
};
pub use command::Command;
pub use mark::{LABEL_MAX, MARKS_MAX, Mark, MarkShape};
pub use defs::{CategorySet, Locomotion, Trajectory};
pub use feature::Feature;
pub use signal::{Signal, SignalKind};
pub use ta_fixed::{Fx, FxVec3, Rng, fixed, rng};
pub use unit::{BuildJob, Order, SelfJob, SelfWork, Target, UnitId};
pub use vision::{Seen, Vision};
pub use voice::{Answer, Audience, Blank, Line};
pub use world::{CELL, MoveSpec, Occupant, PlacementError, Region, World};

/// The version of the computer players' contract (`sdk/wit`) this crate goes with: a module made
/// for it imports the contract's interfaces at this version (`ta-reborn:computer-player/battle@1.2.0`).
/// The game runs modules made for its own version of the contract and every earlier one of the same
/// major version: a later one adds to what an earlier one has, and changes none of it. (1.2 added
/// no call: its modules think together, on the half second's first tick, those made for an earlier
/// version on turns of their own, as they always have.)
pub const CONTRACT_VERSION: &str = "1.2.0";
