//! Map features: trees, rocks, metal deposits, wrecks. The simulation's own type (`ta_sim`
//! re-exports it).

use ta_fixed::{Fx, FxVec3};

/// A map feature (tree, rock, metal deposit, wreck).
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub def: usize,
    pub origin: (i32, i32),
    pub pos: FxVec3,
    pub alive: bool,
    pub heading: i32,
    pub health: Fx,
    /// Reclaim progress 0..=1, and the work behind it (see `Sim::update_reclaim_order`).
    pub reclaimed: Fx,
    pub reclaim_work: u64,
    /// Resurrection progress 0..=1 (unit wrecks only), and the work behind it (of the unit's
    /// build work).
    pub resurrected: Fx,
    pub resurrect_work: u64,
    /// Burning until this tick (0: not on fire); the next spread/scorch at `next_spark`.
    pub burn_until: u64,
    pub next_spark: u64,
}

impl Feature {
    /// A whole feature of definition `def` (footprint from `origin`), not on fire.
    pub fn new(def: usize, origin: (i32, i32), pos: FxVec3, heading: i32, health: Fx) -> Feature {
        Feature { def, origin, pos, alive: true, heading, health, reclaimed: Fx::ZERO, reclaim_work: 0, resurrected: Fx::ZERO, resurrect_work: 0, burn_until: 0, next_spark: 0 }
    }
}
