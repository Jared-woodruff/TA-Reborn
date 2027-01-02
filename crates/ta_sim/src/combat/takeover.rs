//! TA Reborn's weapons that change what their hit comes to, for mods (docs/MODDING.md, "Weapons that
//! take over").
//!
//! One that takes over (`captureonkill`, [`crate::defs::Takeover`]): the blow of it that would destroy
//! an enemy's finished unit leaves it standing on the side that fired, worn down to the weapon's share
//! of its health, as a unit captured is: without orders, what it carries and its drones with it, at
//! its captor's fire order. What nobody can take ([`Sim::can_be_taken`]), what the weapon leaves out
//! (`captureexempt`) and what its new side has no room for under the unit limit is destroyed as ever.
//! It may keep its old colours (`capturecolors`, [`Sim::wears`]), and let units out as it is destroyed
//! in its turn (`[CAPTURESPAWN]`: `sim/spawns.rs`).
//!
//! One that uses its unit up (`diesonhit`): the unit that fired it is destroyed by its own hand as a
//! shot of it first hits an enemy.

use super::*;
use crate::unit::Taken;

/// The weapon a blow came from, and whose shot it was (its unit may be gone by then).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub weapon: usize,
    pub player: Option<u8>,
}

impl Sim {
    /// Whether the blow `hit` of `source`, which would have destroyed `id`, has taken it over instead.
    pub(crate) fn taken_over(&mut self, id: UnitId, hit: Option<Hit>, source: UnitId) -> bool {
        let Some(Hit { weapon, player: Some(to) }) = hit else { return false };
        let weapons = self.weapon_types.clone();
        let Some(take) = &weapons.get(weapon).takeover else { return false };
        let Some(u) = self.unit(id).filter(|u| !u.dead && u.is_complete() && self.is_enemy(to, u.owner)) else { return false };
        let t = self.types.get(u.type_id);
        let health = (u.max_health(t) * take.health).max(Fx::ONE);
        let from = u.owner;
        if t.category_mask.intersects(&take.exempt) || !self.can_be_taken(id) {
            return false;
        }
        // (All that changes sides with it has to fit, as in a capture.)
        let group = self.side_group(id);
        if self.players.get(to as usize).is_none_or(|p| p.defeated || p.unit_count.saturating_add(group.len() as u32) > self.unit_limit) {
            return false;
        }
        let wore: Vec<(UnitId, u8)> = group.iter().filter_map(|&g| Some((g, self.wears(self.unit(g)?)))).collect();
        self.change_owner(id, to);
        self.captured.insert((to, self.unit(id).map_or(0, |u| u.type_id)));
        self.take_fire_order(id, source);
        for (g, colors) in wore {
            if let Some(g) = self.unit_mut(g).filter(|g| g.owner == to && (g.id == id || take.colors)) {
                g.unusual_mut().taken = Some(Taken { weapon: (g.id == id).then_some(weapon), since: 0, colors: take.colors.then_some(colors) });
            }
        }
        let tick = self.tick;
        if let Some(u) = self.unit_mut(id) {
            u.health = health;
            if let Some(taken) = &mut u.unusual_mut().taken {
                taken.since = tick;
            }
        }
        self.events.push(SimEvent::UnitTakenOver { id, from, to });
        true
    }

    /// Whose colours a unit wears: its owner's, but where a weapon took it over and left it those it
    /// had (`capturecolors`).
    pub fn wears(&self, u: &Unit) -> u8 {
        u.taken().and_then(|t| t.colors).unwrap_or(u.owner)
    }

    /// Whether a blast of `player`'s that deals these blows harms an enemy's unit with one.
    pub(crate) fn hits_an_enemy(&self, player: Option<u8>, blows: &[(UnitId, Fx)]) -> bool {
        player.is_some_and(|p| blows.iter().any(|&(id, dmg)| dmg > Fx::ZERO && self.unit(id).is_some_and(|u| !u.dead && self.is_enemy(p, u.owner))))
    }

    /// The unit that fired a shot of a weapon is used up by it, where that says so (`diesonhit`): destroyed
    /// by its own hand, nobody's kill, with the blast and the wreck its files give any unit destroyed.
    pub(crate) fn used_up(&mut self, id: UnitId) {
        let Some(u) = self.unit(id).filter(|u| !u.dead) else { return };
        let most = u.max_health(self.unit_type(u));
        self.damage_unit(id, most * 2, id, FxVec3::ZERO, None);
    }
}
