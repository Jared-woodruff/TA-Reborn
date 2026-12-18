//! Signals: a player marks a spot for their allies and says what they mean by it. The
//! simulation's own types (`ta_sim::signal` re-exports them).

use serde::{Deserialize, Serialize};

use ta_fixed::FxVec3;

/// What a signal means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalKind {
    /// Look here (a plain ping).
    Look,
    /// Attack here.
    Attack,
    /// Defend here.
    Defend,
    /// On my way (to the spot).
    OnMyWay,
    /// I need metal, or energy: allies with some to spare send it.
    NeedMetal,
    NeedEnergy,
}

impl SignalKind {
    pub const ALL: [SignalKind; 6] = [SignalKind::Look, SignalKind::Attack, SignalKind::Defend, SignalKind::OnMyWay, SignalKind::NeedMetal, SignalKind::NeedEnergy];
}

/// A signal given, as the simulation keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal {
    pub player: u8,
    pub kind: SignalKind,
    pub at: FxVec3,
    /// The tick it was given on.
    pub tick: u64,
}
