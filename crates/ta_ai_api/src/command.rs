//! The orders a computer player gives: those of a player's commands it may give, under the
//! simulation's names (`ta_sim::Command`'s variants, the same fields), each from its own `player`.

use ta_fixed::{Fx, FxVec3};

use crate::{Order, SignalKind, UnitId};

/// A computer player's command.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// An order to units (`queue`: after their others, else in their place).
    Order { player: u8, units: Vec<UnitId>, order: Order, queue: bool },
    /// `count` more of a type in a factory's queue (fewer, where it is less than none).
    Produce { player: u8, factory: UnitId, type_id: usize, count: i32 },
    /// Where a factory's units go once made.
    SetRally { player: u8, factory: UnitId, pos: FxVec3 },
    /// Units switched on or off.
    SetActive { player: u8, units: Vec<UnitId>, on: bool },
    /// Units' fire and movement states (none: as they are).
    SetStates { player: u8, units: Vec<UnitId>, fire: Option<u8>, movement: Option<u8> },
    SelfDestruct { player: u8, units: Vec<UnitId> },
    /// Metal and energy given to another player.
    Share { player: u8, to: u8, metal: Fx, energy: Fx },
    /// A signal to allies.
    Signal { player: u8, kind: SignalKind, at: FxVec3 },
    /// Units' toggles switched on or off.
    SetToggle { player: u8, units: Vec<UnitId>, on: bool },
}
