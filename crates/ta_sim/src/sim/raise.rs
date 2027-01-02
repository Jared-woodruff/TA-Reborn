//! Units that raise a wreck by going into it (`RaisesWrecks=1`: `ta_data::RaiseDef`), TA Reborn's own,
//! for mods.
//!
//! - **What they raise**: the whole wreck of a unit that moves, whosever it was; no Commander's, nor of
//!   what nobody can take (`Capturable=0`), nor of what the battle leaves out ([`Sim::can_be_raised`]).
//! - **How**: told to, as a unit that resurrects is (`Order::Resurrect`), one goes up to the wreck and
//!   into it, and is gone, without a blast, a wreck or a loss. The wreck stands up as a finished unit of
//!   its side, with `RaiseHealth` of its health. That costs nothing. Where its way does not lead to the
//!   wreck, or the unit limit has no room for the unit, it gives the order up.
//! - **By themselves** (`RaiseRange`): with nothing to do, on an attack-move or on patrol, and not told
//!   to hold their position, they look every third of a second for the nearest such wreck that their
//!   side sees and none of it is on its way to.
//! - **The unit raised** goes on with what the other was at, and fires as that was told to. With
//!   `RaiseColors` it wears the colours it fell in ([`Sim::wears`]).
//!
//! The wrecks are listed only in a battle that has units which raise any: TA's goes on as ever.

use super::*;
use crate::unit::Taken;

/// A whole wreck that a unit may go into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raisable {
    /// The feature it is, and the type of the unit it was (several may leave the same wreck).
    pub feature: u32,
    pub type_id: usize,
    /// Whose colours it fell in (none: it lay there from the start, or was put there).
    pub colors: Option<u8>,
    /// The unit that is on its way to it of its own accord.
    pub raiser: Option<UnitId>,
}

/// `RaisesWrecks`, compiled: the share of its health a unit raised has, how near a wreck they go for by
/// themselves (0: none), and whether it keeps the colours it fell in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaiseSpec {
    pub health: Fx,
    pub range: Fx,
    pub colors: bool,
}

impl RaiseSpec {
    pub(crate) fn of(r: &ta_data::RaiseDef) -> RaiseSpec {
        RaiseSpec { health: Fx::from_f64(r.health.clamp(0.01, 1.0)), range: Fx::from_f64(r.range.clamp(0.0, ta_data::squad::MAX_RAISE_RANGE)), colors: r.colors }
    }
}

/// How often one looks round for a wreck (ticks), and how often those gone are struck off the list.
const LOOKS: u64 = 10;
const SWEEP: u64 = 256;

impl Sim {
    /// Whether a unit of `type_id` can be raised out of its wreck by one that goes into it.
    pub fn can_be_raised(&self, type_id: usize) -> bool {
        let t = self.types.get(type_id);
        t.locomotion != Locomotion::Static && t.def.capturable && !t.def.is_commander && self.is_allowed(type_id)
    }

    /// Lists the wrecks among the features from `first` on, in a battle with units that raise them.
    pub(crate) fn list_wrecks(&mut self, first: usize) {
        if self.raisers {
            let wrecks = (first..self.features.len()).filter_map(|i| Some(Raisable { feature: i as u32, type_id: self.wreck_type(i)?, colors: None, raiser: None }));
            let wrecks: Vec<Raisable> = wrecks.collect();
            self.raisable.extend(wrecks);
        }
    }

    /// The last feature added is the wreck of `of`: it knows what that was and the colours it wore.
    pub(crate) fn wreck_remembers(&mut self, feature: usize, of: UnitId) {
        let Some((type_id, wore)) = self.unit(of).map(|u| (u.type_id, self.wears(u))) else { return };
        if let Some(r) = self.raisable.last_mut().filter(|r| r.feature as usize == feature) {
            (r.type_id, r.colors) = (type_id, Some(wore));
        }
    }

    /// What a unit that goes into the wreck `feature` raises, if it can be raised at all.
    pub fn raised_from(&self, feature: usize) -> Option<usize> {
        let listed = self.wreck_listed(feature).map(|k| self.raisable[k].type_id);
        self.wreck_type(feature).map(|t| listed.unwrap_or(t)).filter(|&t| self.can_be_raised(t))
    }

    /// Strikes the wrecks that are gone off the list, now and then.
    pub(crate) fn sweep_wrecks(&mut self) {
        if !self.raisable.is_empty() && self.tick.is_multiple_of(SWEEP) {
            let features = &self.features;
            self.raisable.retain(|r| features[r.feature as usize].alive);
        }
    }

    fn wreck_listed(&self, feature: usize) -> Option<usize> {
        self.raisable.binary_search_by_key(&(feature as u32), |r| r.feature).ok()
    }

    /// Whether there is room under `player`'s unit limit for a unit of `raised` in place of one of `by`.
    fn room_to_raise(&self, player: u8, by: usize, raised: usize) -> bool {
        by == raised || self.places_with(player, &[(raised, 1), (by, -1)]) <= self.unit_limit
    }

    /// One that raises wrecks by itself, with nothing to keep it from that, sets out for the nearest.
    pub(super) fn look_for_wreck(&mut self, id: UnitId, t: &UnitType) {
        let Some(raise) = t.raises.filter(|r| r.range > Fx::ZERO) else { return };
        if self.raisable.is_empty() || !(self.tick + id.slot as u64).is_multiple_of(LOOKS) {
            return;
        }
        let Some(u) = self.unit(id) else { return };
        let free = matches!(u.orders.front(), None | Some(Order::Fight(_) | Order::Patrol(_)));
        if !free || u.move_state == 0 || u.factory.is_some() || !u.cargo.is_empty() || t.locomotion == Locomotion::Static {
            return;
        }
        let (pos, owner, skip) = (u.pos, u.owner, u.unreachable.clone());
        let mut near = std::mem::take(&mut self.scratch);
        self.feature_grid.near(pos, raise.range, &mut near);
        let nearest = near
            .iter()
            .filter_map(|&f| {
                let listed = &self.raisable[self.wreck_listed(f as usize)?];
                let at = self.features[f as usize].pos;
                let far = at.distance_xz(pos);
                if far > raise.range || skip.contains(&Self::work_key(false, f)) || !self.in_sight(owner, at) {
                    return None;
                }
                // (One of its side's on its way there already?)
                let another = listed.raiser.filter(|&r| r != id).and_then(|r| self.unit(r)).is_some_and(|r| !r.dead && self.allied(r.owner, owner) && r.orders.front() == Some(&Order::Resurrect(f as usize)));
                let raised = self.raised_from(f as usize)?;
                (!another && self.room_to_raise(owner, t.id, raised)).then_some((far, f))
            })
            .min();
        self.scratch = near;
        let Some((_, f)) = nearest else { return };
        if let Some(k) = self.wreck_listed(f as usize) {
            self.raisable[k].raiser = Some(id);
        }
        if let Some(u) = self.unit_mut(id) {
            u.orders.push_front(Order::Resurrect(f as usize));
        }
    }

    /// The order to raise the wreck `index` of a unit that goes into it.
    pub(super) fn update_raise_order(&mut self, id: UnitId, t: &UnitType, raise: RaiseSpec, index: usize) {
        let Some(u) = self.unit(id) else { return };
        let owner = u.owner;
        let over = |sim: &mut Sim| {
            sim.stop(id);
            if let Some(u) = sim.unit_mut(id) {
                u.orders.pop_front();
            }
        };
        let raised = self.raised_from(index).filter(|&w| self.room_to_raise(owner, t.id, w) && u.cargo.is_empty());
        let Some(raised) = raised else {
            over(self);
            return;
        };
        let f = &self.features[index];
        let def = &self.data.features[f.def];
        let (at, heading) = (f.pos, f.heading);
        // (Beside it: on its way as soon as it is up to it, or where its way ends, which may be a cell or
        // two off: ways run over the middles of cells, a wreck lies where its unit fell.)
        let gap = Self::distance_to_footprint(u.pos, at, (def.footprint_x, def.footprint_z));
        let ended = u.path_goal.is_none() && u.move_request == Some(at);
        if gap > t.radius + Fx::from_int(if ended { 3 * CELL } else { CELL }) {
            if ended || t.locomotion == Locomotion::Static {
                // (As near as its way takes it. Only one that was told to says so.)
                let listed = self.wreck_listed(index).map(|k| self.raisable[k]);
                if listed.is_some_and(|r| r.raiser == Some(id)) {
                    if let Some(u) = self.unit_mut(id) {
                        u.unreachable.truncate(7);
                        u.unreachable.push(Self::work_key(false, index as u32));
                    }
                } else {
                    self.give_up(id, Self::work_key(false, index as u32));
                }
                over(self);
            } else if u.move_request != Some(at) {
                self.move_to_point(id, at);
            }
            return;
        }
        let goes_on: std::collections::VecDeque<Order> = u.orders.iter().skip(1).filter(|o| matches!(o, Order::Move(_) | Order::Fight(_) | Order::Patrol(_) | Order::Guard(_))).cloned().collect();
        let wore = self.wreck_listed(index).and_then(|k| self.raisable[k].colors);
        self.take_off_map(index);
        self.remove_unit(id);
        // (Its place under the unit limit is free from now on: another may go into its wreck this very tick.)
        self.count_unit(owner, t.id, false);
        if let Some(u) = self.unit_mut(id) {
            u.unusual_mut().counted_out = true;
        }
        let Some(new) = self.spawn_unit(raised, owner, at, heading, true) else { return };
        let (tick, most) = (self.tick, self.types.get(raised).max_health);
        if let Some(r) = self.unit_mut(new) {
            r.health = (most * raise.health).max(Fx::ONE);
            r.orders = goes_on;
            if let Some(colors) = wore.filter(|&c| raise.colors && c != owner) {
                r.unusual_mut().taken = Some(Taken { weapon: None, since: tick, colors: Some(colors) });
            }
        }
        self.take_fire_order(new, id);
        self.events.push(SimEvent::UnitRaised { id: new, by: id });
    }
}
