//! Units that come by the squad (`SquadSize`: `ta_data::SquadDef`), TA Reborn's own, for mods' small
//! ones in numbers.
//!
//! - **Made**: a factory's order for one makes a whole squad, one unit after another, each for its
//!   own price and time. The order stays the first in the queue until the last of them is done; the
//!   next is started as soon as the one before is off the pad, not out of the yard
//!   ([`Sim::update_factory`]).
//! - **Counted**: under the unit limit, every `SquadSize` units of a type take one place together,
//!   the last, begun one too ([`Sim::places`]), whoever made them.
//! - **Kept together**: each knows its squad by the squad's first unit ([`crate::Unit::squad`]), and
//!   the interface picks them together ([`Sim::whole_squads`]). One that changes sides is in none.
//!   Units let out together as another is destroyed, or put down together by a mission, are squads
//!   as well ([`Sim::form_squads`]); those a constructor builds, one by one, are not.
//!
//! Every other unit, TA's, takes a place of its own and is in no squad.

use rustc_hash::FxHashSet;

use super::Sim;
use crate::fixed::Fx;
use crate::unit::{Unit, UnitId};

/// A squad a factory is making: its first unit, and how many of it are done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SquadMade {
    pub first: UnitId,
    pub done: u32,
}

/// How far on in its swing each tick takes a unit that weaves (`Weave`; angle units): at its top speed
/// it swings out, over and back in sixteen times its radius.
pub(crate) fn weave_rate(speed: Fx, radius: Fx) -> i32 {
    // (A turn is 65536, as one is in fixed point.)
    (speed / (radius.max(Fx::from_int(8)) * 16)).0 as i32
}

impl Sim {
    /// Counts a unit of `type_id` in for `player` (`more`), or out.
    pub(crate) fn count_unit(&mut self, player: u8, type_id: usize, more: bool) {
        let size = self.types.get(type_id).squad;
        let Some(p) = self.players.get_mut(player as usize) else { return };
        let step = |n: u32| if more { n + 1 } else { n.saturating_sub(1) };
        p.unit_count = step(p.unit_count);
        if size > 1 {
            match p.squads.iter_mut().find(|(t, _)| *t == type_id) {
                Some((_, n)) => *n = step(*n),
                None if more => p.squads.push((type_id, 1)),
                None => {}
            }
        }
    }

    /// The places `player` takes up under the unit limit ([`Sim::unit_limit`]): one a unit, and one for
    /// every squad's worth of those that come by the squad.
    pub fn places(&self, player: u8) -> u32 {
        self.places_with(player, &[])
    }

    /// The places it would take up with so many units of these types more (or fewer), a type once.
    pub(crate) fn places_with(&self, player: u8, more: &[(usize, i64)]) -> u32 {
        let Some(p) = self.players.get(player as usize) else { return 0 };
        let mut places = p.unit_count as i64 + more.iter().map(|&(_, n)| n).sum::<i64>();
        // (What a squad's units spare: all but one place each squad's worth, begun ones too.)
        let spared = |type_id: usize, n: i64| {
            let size = self.types.get(type_id).squad.max(1) as i64;
            n.max(0) - (n.max(0) + size - 1) / size
        };
        for &(t, n) in &p.squads {
            places -= spared(t, n as i64 + more.iter().find(|&&(m, _)| m == t).map_or(0, |&(_, n)| n));
        }
        for &(t, n) in more {
            if !p.squads.iter().any(|&(s, _)| s == t) {
                places -= spared(t, n);
            }
        }
        places.clamp(0, u32::MAX as i64) as u32
    }

    /// Whether the unit limit leaves `player` no room for one unit more of `type_id`.
    pub fn no_room_for(&self, player: u8, type_id: usize) -> bool {
        self.places_with(player, &[(type_id, 1)]) > self.unit_limit
    }

    /// Whether the units `ids`, another's until now, would not all fit under `player`'s limit.
    pub(crate) fn no_room_for_all(&self, player: u8, ids: &[UnitId]) -> bool {
        let mut more: Vec<(usize, i64)> = Vec::new();
        for u in ids.iter().filter_map(|&id| self.unit(id)) {
            match more.iter_mut().find(|(t, _)| *t == u.type_id) {
                Some((_, n)) => *n += 1,
                None => more.push((u.type_id, 1)),
            }
        }
        self.places_with(player, &more) > self.unit_limit
    }

    /// A unit a factory has just started: of a type that comes by the squad, the next of the squad the
    /// factory is making, or a new one's first.
    pub(crate) fn join_squad(&mut self, factory: UnitId, unit: UnitId) {
        if self.unit(unit).is_none_or(|u| self.types.get(u.type_id).squad <= 1) {
            return;
        }
        let made = self.unit(factory).and_then(Unit::squad_made).unwrap_or(SquadMade { first: unit, done: 0 });
        if let Some(f) = self.unit_mut(factory) {
            f.unusual_mut().squad_made = Some(made);
        }
        if let Some(u) = self.unit_mut(unit) {
            u.unusual_mut().squad = Some(made.first);
        }
    }

    /// A factory has finished a unit of `type_id` and is free for the next. The order it was made for,
    /// first in the queue, is done with (one taken off the queue as its unit was done is gone already,
    /// and the next one stays): at the back of the queue again where the factory repeats it, but not what
    /// its owner may not build (a factory that changed sides finishes the unit that it was making for its
    /// old one, and makes no more of it). A squad's stays until the last of it is made.
    pub(crate) fn order_made(&mut self, factory: UnitId, type_id: usize) {
        let size = self.types.get(type_id).squad;
        let again = self.unit(factory).is_some_and(|f| f.factory_repeat && self.may_build(f.owner, type_id));
        let Some(f) = self.unit_mut(factory) else { return };
        f.build = None;
        if f.factory_queue.front() == Some(&type_id) {
            if let Some(made) = f.unusual.as_mut().and_then(|u| u.squad_made.as_mut()).filter(|_| size > 1) {
                made.done += 1;
                if made.done < size {
                    return;
                }
            }
            f.factory_queue.pop_front();
            if again {
                f.factory_queue.push_back(type_id);
            }
        }
        f.end_squad();
    }

    /// The units a factory has still to make for its queue, in order, the one on its pad first: a squad
    /// unit by unit (the computer players are told of them so).
    pub fn units_to_come<'a>(&'a self, f: &'a Unit) -> impl Iterator<Item = usize> + 'a {
        let done = f.squad_made().map_or(0, |s| s.done);
        f.factory_queue.iter().enumerate().flat_map(move |(i, &t)| std::iter::repeat_n(t, (self.types.get(t).squad - if i == 0 { done.min(self.types.get(t).squad - 1) } else { 0 }) as usize))
    }

    /// What a factory is at, for its queue's first order: the type, the first frame it made for it, and
    /// how far along the whole order is (0 to 1): of a squad, all of it. None before there is a frame.
    pub fn order_under_way(&self, f: &Unit) -> Option<(usize, UnitId, Fx)> {
        let &type_id = f.factory_queue.front()?;
        let frame = f.build.and_then(|b| self.unit(b.target)).filter(|b| b.type_id == type_id);
        let part = frame.map_or(Fx::ZERO, |b| b.build_progress);
        match f.squad_made() {
            Some(s) => Some((type_id, s.first, ((part + Fx::from_int(s.done as i64)) / self.types.get(type_id).squad as i64).min(Fx::ONE))),
            None => frame.filter(|b| !b.is_complete()).map(|b| (type_id, b.id, part)),
        }
    }

    /// Units that came together, in the order they came: those of a type that comes by the squad are
    /// squads from here on.
    pub(crate) fn form_squads(&mut self, ids: &[UnitId]) {
        let types = self.types.clone();
        // (The squad being filled, by type: its first, and how many it has.)
        let mut filling: Vec<(usize, UnitId, u32)> = Vec::new();
        for &id in ids {
            let Some(type_id) = self.unit(id).map(|u| u.type_id) else { continue };
            let size = types.get(type_id).squad;
            if size <= 1 {
                continue;
            }
            let k = filling.iter().position(|&(t, _, _)| t == type_id).unwrap_or_else(|| {
                filling.push((type_id, id, 0));
                filling.len() - 1
            });
            if filling[k].2 == size {
                filling[k] = (type_id, id, 0);
            }
            filling[k].2 += 1;
            let first = filling[k].1;
            if let Some(u) = self.unit_mut(id) {
                u.unusual_mut().squad = Some(first);
            }
        }
    }

    /// These units with the rest of their squads, those finished and not aboard another: what the
    /// interface picks.
    pub fn whole_squads(&self, mut picked: Vec<UnitId>) -> Vec<UnitId> {
        let squads: FxHashSet<(u8, UnitId)> = picked.iter().filter_map(|&id| self.unit(id)).filter_map(|u| Some((u.owner, u.squad()?))).collect();
        if squads.is_empty() {
            return picked;
        }
        let chosen: FxHashSet<UnitId> = picked.iter().copied().collect();
        picked.extend(self.units().filter(|u| !u.dead && u.is_complete() && u.carried_by.is_none() && u.squad().is_some_and(|s| squads.contains(&(u.owner, s)))).map(|u| u.id).filter(|id| !chosen.contains(id)));
        picked
    }
}
