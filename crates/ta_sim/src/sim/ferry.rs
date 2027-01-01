//! Transports that load and unload by their script alone, as their fire orders say
//! ([`UnitType::loads_by_fire_orders`]): TA: Escalation's air transports, and its hovercraft, ships
//! and submarine while they are switched on. At [`LOAD`] the script takes aboard its player's units
//! standing round the transport, one after another while there is room (which it alone reckons, by
//! each unit's height), at [`UNLOAD`] it sets them all down round it, at [`CARRY`] it does neither.
//! The mod's button for the fire orders reads LOAD, UNLOAD and NO ORDERS, and TA's engine had no more
//! to do with it than to tell the script which. (Such a unit fires at nobody of its own accord,
//! whatever its fire orders: `Sim::update_weapons`.)
//!
//! The button does here what it did there. The orders that other transports take do it too: sent to a
//! unit, such a transport goes there and has its script take that unit aboard, and only those it was
//! sent for; sent to set its cargo down somewhere, it goes there and has its script set all of it
//! down. Its fire orders are at `CARRY` on the way and afterwards, so that it neither takes aboard
//! again whom it has just set down nor lets go of whom it carries. Its button pressed meanwhile, the
//! player has taken it in hand, and those orders are over.

use crate::defs::{Locomotion, UnitType};
use crate::events::SimEvent;
use crate::fixed::{Fx, FxVec3, heading_vector};
use crate::path::Ends;
use crate::unit::{Order, Unit, UnitId};
use crate::world::{CELL, World};

use super::Sim;

/// What the fire orders of such a transport tell its script.
pub const LOAD: u8 = 0;
pub const UNLOAD: u8 = 1;
pub const CARRY: u8 = 2;

/// How long its script may go without taking anyone aboard, or setting anyone down, before an order
/// is given up (ticks). It looks round every half second, and spends a third of one on each unit near
/// that it has no room for.
const PATIENCE: u64 = 30 * 10;

/// How near a ship or a hovercraft goes to a unit or a place (px), and how much farther off it may end
/// up (its way ends within a cell of where it was sent, or the unit walks on): all told within its
/// script's reach, 150 for a hovercraft and 200 for a ship.
const ALONGSIDE: i64 = 112;
const FARTHER: i64 = 2 * CELL;

/// How far off a ship or a hovercraft still tries to load or to unload where it gets no nearer (px): a
/// place up the beach, a unit with buildings all round it. Farther off than that it was not where it was
/// sent.
const SHORT: i64 = 320;

/// How often a ship or a hovercraft sets out for a place before it makes do with where it has got: a
/// crowd that holds it off for a second, its own passengers round it, ends its way as if it were there.
const TRIES: u64 = 10;

/// How far to a side of the unit it loads an aircraft hovers (px): its script takes whoever is
/// within 100 of it, but for whoever is right under it, whom it takes for a passenger.
const BESIDE: i64 = 32;

/// How far that unit may walk on from there before it goes after it (px).
const WALKS: i64 = 48;

/// How far ahead of an aircraft its script sets the first passenger down (px): it stops so far
/// short of the place it is sent to, its nose on it. The others go to either side of the first, in
/// a ring round the transport.
const AHEAD: i64 = 150;

/// Whether the transport `u` loads and unloads by its script now: one the game's own orders can load
/// too (it has a `TransportCapacity`) does while it is switched on.
pub fn by_script(u: &Unit, t: &UnitType) -> bool {
    t.loads_by_fire_orders && (t.transport_capacity == 0 || u.activated)
}

impl Unit {
    /// The loading or unloading it is about, if any, is given up: another order, Stop, another
    /// player's. (A script that loads as its fire orders say is told so.)
    pub(crate) fn leave_off_loading(&mut self, t: &UnitType) {
        if self.transport_job.take().is_some() && by_script(self, t) {
            self.fire_state = CARRY;
        }
    }
}

impl Sim {
    /// A load order of a transport that loads by its script: it goes to the unit, and has it taken
    /// aboard.
    pub(super) fn update_script_load(&mut self, id: UnitId, t: &UnitType, target: UnitId) {
        let Some(owner) = self.unit(id).map(|u| u.owner) else { return };
        let Some(tu) = self.unit(target).filter(|tu| !tu.dead && tu.is_complete()) else {
            self.end_script_order(id);
            return;
        };
        if tu.carried_by == Some(id) {
            self.end_script_order(id);
            return;
        }
        // (Its script takes its own player's units alone.)
        if tu.owner != owner || tu.carried_by.is_some() || self.held_by_mission(target) || !t.picks_up(self.types.get(tu.type_id)) {
            self.fail_script_order(id, "cannot carry that");
            return;
        }
        let (at, tall) = (tu.pos, self.types.get(tu.type_id).model.height);
        match self.bring_alongside(id, t, at, BESIDE) {
            None => return,
            Some(true) if self.script_at_work(id, LOAD, target) => return,
            _ => {}
        }
        if !self.unit(id).is_some_and(|u| u.pos.within_xz(at, Fx::from_int(ALONGSIDE + FARTHER))) {
            self.fail_script_order(id, "out of reach");
            return;
        }
        // It has no room for it. Then it has none for any as tall that wait behind it either: they are
        // left with it, or it stood by each of them as long.
        let waiting: Vec<UnitId> = self.unit(id).map(|u| u.orders.iter().skip(1).map_while(|o| if let Order::Load(v) = *o { Some(v) } else { None }).collect()).unwrap_or_default();
        let left: Vec<UnitId> = waiting.into_iter().filter(|&v| self.unit(v).is_none_or(|v| self.unit_type(v).model.height >= tall)).collect();
        if let Some(u) = self.unit_mut(id) {
            for v in left {
                if let Some(k) = u.orders.iter().skip(1).position(|o| *o == Order::Load(v)) {
                    u.orders.remove(k + 1);
                }
            }
        }
        self.fail_script_order(id, "cannot carry that");
    }

    /// An unload order of a transport that loads by its script: it goes to the place, and has all it
    /// carries set down round it.
    pub(super) fn update_script_unload(&mut self, id: UnitId, t: &UnitType, dest: FxVec3) {
        let Some(&first) = self.unit(id).and_then(|u| u.cargo.first()) else {
            self.end_script_order(id);
            return;
        };
        match self.bring_alongside(id, t, dest, AHEAD) {
            None => {}
            Some(true) if self.script_at_work(id, UNLOAD, first) => {}
            Some(true) => self.fail_script_order(id, "no room to unload"),
            Some(false) => self.fail_script_order(id, "out of reach"),
        }
    }

    /// Whether the script of `transport` may take `unit` aboard of its own accord. One that loads as
    /// its fire orders say, while they say so (it goes round everyone near in one go, some seconds
    /// long, and looks at them only before the next), and sent for some, those alone.
    pub(super) fn wanted_aboard(&self, transport: &Unit, unit: UnitId) -> bool {
        !by_script(transport, self.unit_type(transport))
            || transport.fire_state == LOAD && (!matches!(transport.orders.front(), Some(Order::Load(_))) || transport.orders.contains(&Order::Load(unit)))
    }

    /// The transport has taken someone aboard, or set someone down: its script is getting on.
    pub(super) fn loading_gets_on(&mut self, transport: UnitId) {
        let tick = self.tick;
        let types = self.types.clone();
        if let Some(u) = self.unit_mut(transport) && by_script(u, types.get(u.type_id)) && let Some((with, since)) = &mut u.transport_job && *with != transport {
            *since = tick;
        }
    }

    /// On its way to `at` (None), until it is there: an aircraft `short` of it, the rest as near as they
    /// get, which may be too far off (false: [`Sim::draw_near`]). Its fire orders are at `CARRY` as it
    /// sets out (its `transport_job` names itself until it is there).
    fn bring_alongside(&mut self, id: UnitId, t: &UnitType, at: FxVec3, short: i64) -> Option<bool> {
        let u = self.unit_mut(id)?;
        if u.transport_job.is_none() {
            u.transport_job = Some((id, 0));
            u.fire_state = CARRY;
        }
        let working = u.transport_job.is_some_and(|(with, _)| with != id);
        if t.locomotion == Locomotion::Air {
            let off = (u.pos - at).xz();
            let away = off.length_xz();
            let short = Fx::from_int(short);
            if working && away >= short / 2 && away <= short + Fx::from_int(WALKS) {
                return Some(true);
            }
            // (Where it comes from, or over the very place, back from where its nose points.)
            let goal = at + if away > Fx::from_int(4) { FxVec3::new(off.x * short / away, Fx::ZERO, off.z * short / away) } else { heading_vector(u.heading).scale(-short) };
            if !working && u.pos.within_xz(goal, Fx::from_int(4)) {
                u.path_goal = None;
                return Some(true);
            }
            // (After one that walked off: its script takes nobody aboard as it flies.)
            if working {
                u.transport_job = Some((id, 0));
                u.fire_state = CARRY;
            }
            u.path_goal = Some(goal);
            u.move_request = Some(goal);
            return None;
        }
        let there = self.draw_near(id, t, at, Fx::from_int(ALONGSIDE))?;
        self.stop(id);
        Some(there)
    }

    /// How the way of a ship or a hovercraft (or a transport on wheels) goes that is to come within
    /// `reach` of `at`, to load or to set down there: under way (None), there, or as near as it gets
    /// (true), or ended too far off for either ([`SHORT`], false). Whom it carried was once set down
    /// all the same where it was told, a sea away from it. (It goes to whichever place in reach its way
    /// comes to first: on a lake it stays on the water for a unit on the bank, and does not go round by
    /// the land.)
    pub(super) fn draw_near(&mut self, id: UnitId, t: &UnitType, at: FxVec3, reach: Fx) -> Option<bool> {
        let tick = self.tick;
        let u = self.unit(id)?;
        if u.transport_job.is_some_and(|(with, _)| with != id) || u.pos.within_xz(at, reach) {
            return Some(true);
        }
        let farther = reach + Fx::from_int(FARTHER);
        // (Sent there, or so near: the unit it goes to may have walked on a little since.)
        let sent = u.transport_job.map_or(0, |(_, sent)| sent);
        let aimed = sent > 0 && u.move_request.is_some_and(|r| r.within_xz(at, Fx::from_int(FARTHER)));
        let ended = u.path_goal.is_none();
        if aimed && ended && sent >= TRIES {
            return Some(u.pos.within_xz(at, farther.max(Fx::from_int(SHORT))));
        }
        // (A unit that moves on it goes after, twice a second at most.)
        if sent == 0 || ended || !aimed && (tick + id.slot as u64).is_multiple_of(15) {
            let (from, factory) = (u.pos, u.factory);
            if let Some(u) = self.unit_mut(id) {
                u.move_request = None;
            }
            // To any cell that lies in reach whole, where it can stand on one; else as near as it gets.
            let spec = self.move_specs[t.id];
            let mut ends = Ends::Round { of: World::pos_to_anchor(at, t.footprint), cells: ((reach.to_int() - CELL * 3 / 4) / CELL).max(0) as i32 };
            let mut aim = self.aim(t, spec, from, factory, at, 1);
            if !ends.holds(aim.goal, aim.goal) {
                ends = Ends::THERE;
                aim = self.aim(t, spec, from, factory, at, 0);
            }
            self.plan_way(id, t, spec, at, ends, factory, aim, false, None);
            // (A way that ends out of reach is as near as it gets: it is not sent again.)
            if let Some(u) = self.unit_mut(id) {
                let short = u.move_request.is_some() && !u.path_partial && u.path_goal.is_some_and(|g| !g.within_xz(at, farther));
                u.transport_job = Some((id, if short { TRIES } else if aimed { sent + 1 } else { 1 }));
            }
        }
        None
    }

    /// There, its script is told to load or unload (`work`: its fire orders), about `with`. False
    /// once it has got nowhere for too long.
    fn script_at_work(&mut self, id: UnitId, work: u8, with: UnitId) -> bool {
        let tick = self.tick;
        let Some(u) = self.unit_mut(id) else { return true };
        match u.transport_job {
            Some((about, since)) if about != id => tick <= since + PATIENCE,
            _ => {
                u.transport_job = Some((with, tick));
                u.fire_state = work;
                true
            }
        }
    }

    /// The player has set the fire orders of a transport that was sent to load or unload: its button
    /// says what to do from here on, where it is.
    pub(super) fn button_pressed(&mut self, id: UnitId) {
        let Some(u) = self.unit(id) else { return };
        let sent = |u: &Unit| matches!(u.orders.front(), Some(Order::Load(_) | Order::Unload(_)));
        if !sent(u) || !by_script(u, self.unit_type(u)) {
            return;
        }
        self.stop(id);
        if let Some(u) = self.unit_mut(id) {
            while sent(u) {
                u.orders.pop_front();
            }
            u.transport_job = None;
        }
    }

    fn end_script_order(&mut self, id: UnitId) {
        self.stop(id);
        if let Some(u) = self.unit_mut(id) {
            u.orders.pop_front();
            u.transport_job = None;
            u.fire_state = CARRY;
        }
    }

    fn fail_script_order(&mut self, id: UnitId, reason: &'static str) {
        self.events.push(SimEvent::OrderFailed { unit: id, reason });
        self.end_script_order(id);
    }
}
