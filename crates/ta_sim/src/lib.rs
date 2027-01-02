//! Deterministic Total Annihilation simulation.
//!
//! The simulation runs at TA's fixed 30 ticks per second using only integer/fixed-point
//! arithmetic ([`fixed`]), so identical inputs give bit-identical results on every machine
//! — the basis for lockstep multiplayer and replays. Units are driven by their original COB
//! scripts ([`cob`]) exactly as in the 1997 game.

#[macro_use]
mod copied;

pub mod avoid;
pub mod bonus;
pub mod cheats;
pub mod cob;
pub mod combat;
pub mod crowd;
pub mod defs;
pub mod events;
pub mod features;
mod fetch;
pub mod formation;
pub mod flows;
pub mod host;
pub mod mission;
pub mod mutators;
pub mod path;
pub mod perks;
pub mod serde_limits;
pub mod signal;
pub(crate) mod spires;
pub(crate) mod walls;
pub mod sim;
pub mod unit;
pub mod vision;
pub mod world;

/// Fixed-point arithmetic and random numbers: `ta_fixed`'s (the computer players compute with them too).
pub use ta_fixed::{fixed, rng};

pub use bonus::AiBonus;
pub use cheats::{Cheat, Cheats};
pub use combat::Projectile;
pub use defs::{Locomotion, Trajectory, UnitType, UnitTypes, WeaponArc, WeaponType, WeaponTypes};
pub use events::SimEvent;
pub use fixed::{Fx, FxVec3};
pub use mutators::Mutators;
pub use perks::Perks;
pub use signal::{Signal, SignalKind};
/// (The class of strategic missiles and the interceptors that take them, `ta_data`'s.)
pub use ta_data::STRATEGIC_CLASS;
/// (What adjacency changes in a building, `ta_data`'s.)
pub use ta_data::AdjacencyAffect;
pub use sim::enhance::Fit as EnhancementFit;
pub use sim::ferry;
pub use sim::made_orders;
pub use sim::{Command, Feature, Lost, Sim, SimStats};
pub use unit::{AltFire, AltTrigger, CHARGE_TICKS, COOLDOWN_TICKS, DIRECT_CONTROL_TICKS, DirectInput, InputLayout, PULL_TICKS, with_input_layout};
pub use unit::{Adjacency, Boost, BuildHold, Drift, GameRules, Order, Player, PlayerSetup, PlayerStats, Quarry, SelfJob, SelfWork, Sharing, Sighting, StatSample, Strafe, Taken, Target, Trail, Unit, UnitId, WeaponState, piece_world_heading, piece_world_position, piece_world_turn};
pub use vision::{Seen, Vision};
pub use walls::city_building_cells;
