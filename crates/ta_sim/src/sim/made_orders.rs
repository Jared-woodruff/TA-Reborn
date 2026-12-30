//! The standing orders a factory gives the units it makes ([`Command::SetMadeOrder`]): fire orders,
//! move orders, and whether they march in formation. A new factory's are those of its own file
//! (`StandingFireOrder`, `StandingMoveOrder`: on what cannot move they are for what it makes), whatever
//! its units' files say: fire at will and maneuver in TA, hold position in most of TA: Escalation's
//! and Total Mayhem's. A computer player's gives none: its units start with their own files', as it
//! counts on (its bombers hold their fire until it sends them).
//!
//! A unit takes them as its frame is laid down, and the frame on the pad takes a change at once; what
//! its owner sets for that one unit after that is its own. One that fires only when told to
//! (`NoAutoFire`: TA: Escalation's Tick, a walking nuclear bomb) holds its fire as it is finished
//! whatever its factory gives, as TA has it. A factory with a gun fires by its fire
//! orders itself too. A factory that moves is no such factory: its standing orders are its own. The
//! orders go with a factory that upgrades, and are a new one's again as it changes hands. They are in the
//! checksum.
//!
//! [`Command::SetMadeOrder`]: super::Command::SetMadeOrder

use crate::defs::{Locomotion, UnitType, UnitTypes};
use crate::unit::UnitId;

use super::Sim;

/// The standing orders a factory gives the units it makes (`None`: their own, a computer player's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MadeOrders {
    /// 0 hold fire, 1 return fire, 2 fire at will.
    pub fire: Option<u8>,
    /// 0 hold position, 1 maneuver, 2 roam.
    pub movement: Option<u8>,
    /// Free of formations (`Unit::free_moving`).
    pub free: bool,
}

/// One of them, set ([`super::Command::SetMadeOrder`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MadeOrder {
    Fire(u8),
    Movement(u8),
    Formation { free: bool },
}

impl UnitTypes {
    /// Whether `t` is a factory that can give the units it makes their standing orders: one that
    /// stands, and makes units that move.
    pub fn gives_orders(&self, t: &UnitType) -> bool {
        t.locomotion == Locomotion::Static && self.makes_units(t)
    }
}

impl Sim {
    /// The standing orders a new factory of type `t` gives the units it makes for `owner`: its
    /// file's. (None has them roam from the first: in TA one factory alone would, the Arm's vehicle
    /// plant, `StandingMoveOrder=2`, and its vehicles maneuver here like everybody else's.)
    pub(super) fn first_made_orders(&self, t: &UnitType, owner: u8) -> MadeOrders {
        if !self.types.gives_orders(t) || self.players.get(owner as usize).is_none_or(|p| p.ai) {
            return MadeOrders::default();
        }
        MadeOrders { fire: Some(t.def.standing_fire_order.min(2) as u8), movement: Some(t.def.standing_move_order.min(1) as u8), free: false }
    }

    /// `player`'s factories among `factories` give the units they make `order` from now on.
    pub(super) fn set_made_order(&mut self, player: u8, factories: &[UnitId], order: MadeOrder) {
        let types = self.types.clone();
        for &id in factories {
            let Some(f) = self.unit(id).filter(|f| f.owner == player && !f.dead) else { continue };
            let t = types.get(f.type_id);
            if !types.gives_orders(t) {
                continue;
            }
            let Some(f) = self.unit_mut(id) else { continue };
            match order {
                MadeOrder::Fire(fire) => {
                    f.made.fire = Some(fire.min(2));
                    f.fire_state = fire.min(2);
                }
                MadeOrder::Movement(movement) => f.made.movement = Some(movement.min(2)),
                MadeOrder::Formation { free } => f.made.free = free,
            }
            // (The unit on its pad: this one order alone, whatever else its owner set for it.)
            if let Some(frame) = self.unit(id).and_then(|f| f.build).map(|b| b.target) {
                self.give_made_order(frame, id, order);
            }
        }
    }

    /// A frame just laid down by `factory` takes the orders it gives.
    pub(super) fn give_made_orders(&mut self, frame: UnitId, factory: UnitId) {
        let Some(made) = self.unit(factory).map(|f| f.made) else { return };
        for order in [made.fire.map(MadeOrder::Fire), made.movement.map(MadeOrder::Movement), Some(MadeOrder::Formation { free: made.free })].into_iter().flatten() {
            self.give_made_order(frame, factory, order);
        }
    }

    fn give_made_order(&mut self, frame: UnitId, factory: UnitId, order: MadeOrder) {
        let types = self.types.clone();
        let Some(u) = self.unit(frame).filter(|u| u.factory == Some(factory) && !u.dead && !u.is_complete()) else { return };
        let t = types.get(u.type_id);
        let Some(u) = self.unit_mut(frame) else { return };
        match order {
            // (A transport's that loads and unloads by them say nothing of guns.)
            MadeOrder::Fire(fire) if !t.loads_by_fire_orders => u.fire_state = fire.min(2),
            MadeOrder::Fire(_) => {}
            MadeOrder::Movement(movement) => u.move_state = movement.min(2),
            MadeOrder::Formation { free } => u.free_moving = free,
        }
    }
}
