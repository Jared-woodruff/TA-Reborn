//! Signals: a player marks a spot for their allies and says what they mean by it, a ping with
//! a meaning ([`SignalKind`]). The simulation keeps the last few, the same on every machine and
//! in every replay, so computer allies can act on them.

pub use ta_ai_api::{Signal, SignalKind};

/// How many signals the simulation keeps, and for how long (ticks: a minute and a half).
pub const KEPT: usize = 32;
pub const LIFE: u64 = 90 * 30;
