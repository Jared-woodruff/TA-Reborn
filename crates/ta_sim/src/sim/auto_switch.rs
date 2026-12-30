//! Metal makers that mind the store. [`Command::SetAutoSwitch`] has a metal maker switch itself off
//! as its side's metal store is full, where all it made (and the energy it took) went to waste, and
//! on again once a tenth of the store is free: not at the first metal spent, or it would open and
//! shut many times a second.
//!
//! It only undoes what it did itself ([`Unit::auto_off`]): a maker its owner switched off stays off.
//! Its owner's switch ([`Command::SetActive`]) goes over it, and the setting taken back leaves the
//! maker as its owner had it, on. One that changes hands is as a new one, without the setting: a
//! computer player runs its makers by a rule of its own, and the two would switch them on and off
//! by turns. Both fields are in the checksum.
//!
//! [`Command::SetAutoSwitch`]: super::Command::SetAutoSwitch
//! [`Command::SetActive`]: super::Command::SetActive

use crate::defs::UnitType;
use crate::fixed::Fx;
use crate::unit::{Unit, UnitId};

use super::Sim;

impl UnitType {
    /// Whether it is a metal maker its owner can switch (`MakesMetal`, `OnOffable`): one that can
    /// mind the store. (An extractor takes next to no energy: there is nothing to save.)
    pub fn minds_the_store(&self) -> bool {
        self.def.on_offable && self.makes_metal > Fx::ZERO && self.extracts_metal <= Fx::ZERO
    }
}

impl Unit {
    /// Whether its owner has it switched on: at work, or waiting for room in the store.
    pub fn switched_on(&self) -> bool {
        self.activated || self.auto_off
    }
}

impl Sim {
    /// `player`'s metal makers among `units` set to mind the store, or no longer. (One still being
    /// built too: it starts so.)
    pub(super) fn set_auto_switch(&mut self, player: u8, units: &[UnitId], on: bool) {
        for &id in units {
            let Some(u) = self.unit(id).filter(|u| u.owner == player && !u.dead) else { continue };
            if !self.unit_type(u).minds_the_store() {
                continue;
            }
            let waiting = u.auto_off;
            if let Some(u) = self.unit_mut(id) {
                u.auto_switch = on;
                u.auto_off &= on;
            }
            if waiting && !on {
                self.set_active(id, true);
            }
        }
    }

    /// Once a tick, as the economy closes: the metal makers that mind the store (`minding`, found by
    /// [`Sim::economy_end`] as it goes over the units: finished, not stunned, mostly none) switched
    /// off where it is full, and on again where a tenth of it is free.
    pub(super) fn mind_the_store(&mut self, minding: Vec<UnitId>) {
        for id in minding {
            let Some(u) = self.unit(id) else { continue };
            let Some(e) = self.players.get(u.owner as usize).map(|p| &p.economy) else { continue };
            let on = if u.activated && e.metal >= e.metal_capacity {
                false
            } else if u.auto_off && e.metal < e.metal_capacity * Fx::from_ratio(9, 10) {
                true
            } else {
                continue;
            };
            if let Some(u) = self.unit_mut(id) {
                u.auto_off = !on;
            }
            self.set_active(id, on);
        }
    }
}
