//! Factories that move (a unit type's `MobileFactory=1` with its `BuildPiece`: TA Reborn's own;
//! Supreme Commander's Fatboy, carriers, Atlantis, Tempest and CZAR). Such a unit is a factory
//! (`UnitType::is_factory`): its player queues the units of its menu (`Command::Produce`), and it
//! builds them one after another from its queue with its own build power, paid as construction is
//! paid, while it goes about its orders. Each is built on it, at its build piece (`Unit::carried_by`
//! it, `Unit::carry_piece` the piece, `Unit::factory` it: carried as a transport's passenger is, it
//! rides along, out of the way of collisions and targeting, and dies with it). Done, it is set down
//! beside the factory, behind it, on the nearest ground it can stand on (on the water for a ship),
//! or takes off from it and flies clear of it, behind it, if it flies; then it follows the factory's
//! rally orders (`Command::SetRally`), if any. Nothing is started while it upgrades or installs an
//! enhancement; one with nowhere to be set down waits on it. A factory that moves builds no
//! buildings from its queue (they are left out of it), and is given no order to build one of its
//! units in the field: they come from its queue.
//!
//! One that builds standing (`BuildStanding=1` beside its `MobileFactory`: Supreme Commander's,
//! whose mobile factories are busy from a unit's start until it rolls off, and whose computer
//! players park their Fatboys to build) starts a unit, builds on it and lets it go only while it
//! stands still: at rest, with no way to go and none being planned (`Sim::stands_still`). Its
//! script is told `StartBuilding` as it may build, and it waits for the script to raise its build
//! stance (`INBUILDSTANCE`: the Fatboy's bay opened), as a TA factory's yard opens before it starts
//! a unit; it builds only with the stance up. Sent off with a unit on it, it goes at once, the unit
//! waiting on it, built no further, until it stops again (`Unit::build_hold`), and builds on: its
//! script is told nothing meanwhile, still at work, as Forged Alliance's Fatboy keeps its bay open
//! while a unit waits on it (the bay follows its build, not its way). Sent off readying, with
//! nothing on it yet, its script is told `StopBuilding`, and `StartBuilding` again as it stops. One
//! that walks or drives builds nothing standing on the sea bed (Forged Alliance's Fatboy, restricted
//! there; a unit on it waits there as it does on its way), and says so as it comes to stand there
//! with something to build.

use crate::defs::{Locomotion, UnitType};
use crate::events::SimEvent;
use crate::fixed::{Fx, FxVec3, rotate_y};
use crate::unit::{BuildHold, BuildJob, Order, Unit, UnitId, piece_world_position};

use super::{Sim, queue_order};

impl Sim {
    /// A factory that moves, its production for the tick (`update_factory` hands it over): the unit
    /// on it built on, or let go once done; else the next in its queue started on it. Nothing while
    /// its orders have it at work in the field, nor while one that builds standing holds it.
    pub(super) fn update_mobile_factory(&mut self, id: UnitId, t: &UnitType) {
        let types = self.types.clone();
        let Some(f) = self.unit(id) else { return };
        // (Upgrading in place, or installing an enhancement, it makes nothing.)
        if matches!(f.orders.front(), Some(Order::Upgrade(_) | Order::Enhance { remove: false, .. })) {
            return;
        }
        let job = f.build;
        if let Some(job) = job {
            let Some(target) = self.unit(job.target).filter(|p| !p.dead) else {
                self.finish_build_job(id);
                return;
            };
            // (Work in the field is its orders': what a unit it guards builds, a repair, a reclaim, a
            // capture. The unit on it waits till that is done; its production holds nothing meanwhile.)
            if target.factory != Some(id) {
                if let Some(f) = self.unit_mut(id) {
                    f.build_hold = None;
                }
                return;
            }
        }
        // (One left on it unfinished, its job dropped by something else: taken up again, never
        // another started beside it, the first left on it for good.)
        let left = if job.is_none() { self.units.iter().flatten().find(|p| !p.dead && p.factory == Some(id) && p.carried_by == Some(id)).map(|p| p.id) } else { None };
        if t.build_standing {
            // (Its queue no work while its player is at the unit limit: nothing could be started
            // on it, its script left shut till there is room.)
            let work = job.is_some() || left.is_some() || self.unit(id).is_some_and(|f| !f.factory_queue.is_empty() && !self.at_unit_limit(f.owner));
            if self.hold_build(id, t, work) {
                return;
            }
        }
        if let Some(job) = job {
            if self.unit(job.target).is_some_and(Unit::is_complete) {
                self.release_product(id, t, job.target);
            } else {
                self.apply_build_power(id, t, job.target);
            }
            return;
        }
        if let Some(left) = left {
            // (One that builds standing was told as it readied: `hold_build`.)
            if !t.build_standing {
                self.start_script(id, "StartBuilding", &[]);
            }
            if let Some(f) = self.unit_mut(id) {
                f.build = Some(BuildJob { target: left, started: true });
            }
            self.events.push(SimEvent::NanoSpray { builder: id, target: left });
            return;
        }
        // The next in its queue: a unit that moves (a building is left out of it).
        let Some(f) = self.unit(id) else { return };
        let Some(&type_id) = f.factory_queue.front() else { return };
        if types.get(type_id).locomotion == Locomotion::Static {
            if let Some(f) = self.unit_mut(id) {
                f.factory_queue.pop_front();
            }
            return;
        }
        let owner = f.owner;
        if self.at_unit_limit(owner) {
            return;
        }
        let at = self.build_piece_place(id, t);
        let heading = f.heading;
        if !t.build_standing {
            self.start_script(id, "StartBuilding", &[]);
        }
        let Some(new) = self.spawn_unit(type_id, owner, at, heading, false) else { return };
        if let Some(p) = self.unit_mut(new) {
            p.factory = Some(id);
            p.carried_by = Some(id);
            p.carry_piece = t.build_piece;
            p.pos = at;
        }
        if let Some(f) = self.unit_mut(id) {
            f.build = Some(BuildJob { target: new, started: true });
        }
        self.events.push(SimEvent::NanoSpray { builder: id, target: new });
    }

    /// Whether `target` is the unit `id` builds on itself (a factory that moves).
    pub(super) fn built_on(&self, id: UnitId, target: UnitId) -> bool {
        self.unit(target).is_some_and(|p| !p.dead && p.factory == Some(id) && p.carried_by == Some(id))
    }

    /// Whether a factory that moves stands still, as one that builds standing builds: on the
    /// ground or the water, at rest with no way to go (none planned, nor one being planned: an
    /// order given this tick has its way planned after the factories' turn, `Sim::plan_ways`); in
    /// the air, at rest too, hovering where it is (not circling) or landed.
    pub fn stands_still(&self, f: &Unit) -> bool {
        let t = self.types.get(f.type_id);
        let going = f.path_goal.is_some() || !f.path.is_empty() || self.way_requests.iter().any(|r| r.id == f.id);
        !going && f.speed.is_zero() && (t.locomotion != Locomotion::Air || f.landed || f.orbit.is_none())
    }

    /// A factory that builds standing (`UnitType::build_standing`) with `work` to do or not: its
    /// hold for the tick (`Unit::build_hold`), and whether it holds. It holds while it is not
    /// standing still (`Moving`) or, walking or driving, stands on the sea bed (`SeaBed`: its player
    /// told as it comes to stand there with something to build). Free to build, one whose script
    /// has a `StartBuilding` is told it and holds until the script raises its build stance
    /// (`Readying`), as a TA factory's yard opens before it starts a unit: it starts a unit, builds
    /// on it and lets it go only with the stance up (the Fatboy's bay open), and waits whenever the
    /// script drops it. The script told to build is told `StopBuilding` as it has nothing left to
    /// build, or sets off or comes to stand on the sea bed with nothing on it yet (and as it lets a
    /// unit go, `release_product`, or its unit is taken off its queue or gone,
    /// `told_to_stop_building`). With a unit on it, it is told nothing as it holds, nor as it builds
    /// on: the unit waits on it, the script still at work (the Fatboy's bay left open). One with no
    /// `StartBuilding` builds as soon as it may.
    fn hold_build(&mut self, id: UnitId, t: &UnitType, work: bool) -> bool {
        let Some(f) = self.unit(id) else { return false };
        let was = f.build_hold;
        let on_it = f.build.map(|j| j.target).filter(|&p| self.built_on(id, p));
        let scripted = f.stance_is_scripted();
        // (Its script told `StartBuilding` and not `StopBuilding` since: readying, or with the unit
        // on it, at work on it or holding it. A script is told `StopBuilding` whenever the unit on
        // it is let go, taken off its queue or gone.)
        let told = was == Some(BuildHold::Readying) || on_it.is_some();
        let hold = if !work {
            None
        } else if !self.stands_still(f) {
            Some(BuildHold::Moving)
        } else if t.locomotion == Locomotion::Ground && self.in_water(f) {
            Some(BuildHold::SeaBed)
        } else if scripted && !(told && f.in_build_stance) {
            Some(BuildHold::Readying)
        } else {
            None
        };
        if hold == was {
            return hold.is_some();
        }
        if let Some(f) = self.unit_mut(id) {
            f.build_hold = hold;
        }
        match hold {
            // Free to build: its script told to ready it (not again when it is told already: the
            // script dropped the stance itself, at work, or a unit waits on it).
            Some(BuildHold::Readying) => {
                if !told {
                    self.start_script(id, "StartBuilding", &[]);
                }
            }
            // Sent off, or on the sea bed: its script, told to build, told it stops, but with a
            // unit on it. That waits on it, the script still at work (the Fatboy's bay open).
            Some(BuildHold::Moving | BuildHold::SeaBed) => {
                if told && on_it.is_none() {
                    self.start_script(id, "StopBuilding", &[]);
                }
            }
            // Nothing left to build: its script, told to build, told it stops.
            None if !work => {
                if told {
                    self.start_script(id, "StopBuilding", &[]);
                }
            }
            // At work again on the unit on it: its spray taken up again (its script never told it
            // stopped).
            None => {
                if let Some(product) = on_it {
                    self.events.push(SimEvent::NanoSpray { builder: id, target: product });
                }
            }
        }
        if hold == Some(BuildHold::SeaBed) {
            self.events.push(SimEvent::OrderFailed { unit: id, reason: "cannot build on the sea bed" });
        }
        hold.is_some()
    }

    /// A factory's script told `StopBuilding` other than as it holds (`hold_build`): its unit taken
    /// off its queue (`Sim::cancel_production`) or gone (`Sim::finish_build_job`). One that builds
    /// standing, readying (its script told `StartBuilding`, its bay opening), readies again, its
    /// script told `StartBuilding` once more as it next may build: not left waiting for a stance
    /// its script will no longer raise, the rest of its queue with it.
    pub(super) fn told_to_stop_building(&mut self, id: UnitId) {
        if let Some(f) = self.unit_mut(id)
            && f.build_hold == Some(BuildHold::Readying)
        {
            f.build_hold = None;
        }
    }

    /// Where a factory that moves builds (its build piece, else its middle), now.
    fn build_piece_place(&self, id: UnitId, t: &UnitType) -> FxVec3 {
        let Some(f) = self.unit(id) else { return FxVec3::ZERO };
        t.build_piece.map_or(f.pos, |piece| piece_world_position(f, t, f.cob.as_ref(), piece))
    }

    /// Lets the unit built on a factory that moves go: an aircraft taking off from it and flying
    /// clear of it, behind it; another set down behind it on the nearest ground (or water) it can
    /// stand on; then the factory's rally orders. One with nowhere to be set down waits on it.
    fn release_product(&mut self, id: UnitId, t: &UnitType, product: UnitId) {
        let types = self.types.clone();
        let (Some(f), Some(p)) = (self.unit(id), self.unit(product)) else { return };
        let made = p.type_id;
        let pt = types.get(made);
        let (heading, rally) = (f.heading, f.rally.clone());
        let air = pt.locomotion == Locomotion::Air;
        // (Behind it, clear of it and all it reaches out with, on the map.)
        let room = t.radius.max(t.model.reach) + pt.radius.max(pt.model.reach) + Fx::from_int(16);
        let back = f.pos + rotate_y(FxVec3::new(Fx::ZERO, Fx::ZERO, -room), heading);
        let (w, h) = self.world.size_px();
        let clear = FxVec3::new(back.x.clamp(Fx::ZERO, w), Fx::ZERO, back.z.clamp(Fx::ZERO, h));
        let at = if air { Some(self.build_piece_place(id, t)) } else { self.drop_spot(p.type_id, clear).or_else(|| self.drop_spot(p.type_id, f.pos)) };
        let Some(at) = at else { return };
        let ground = self.ground_level(pt, at);
        if let Some(p) = self.unit_mut(product) {
            p.carried_by = None;
            p.carry_piece = None;
            p.factory = None;
            p.heading = heading;
            p.pos = if air { at } else { FxVec3::new(at.x, ground, at.z) };
            p.path_goal = None;
            p.move_request = None;
            // (An aircraft flies out of it, clear of it, first: made inside a carrier's hull.)
            if air && p.orders.is_empty() {
                p.orders.push_back(Order::Move(clear));
            }
            for o in &rally {
                let pos = p.pos;
                queue_order(&mut p.orders, o, true, pos);
            }
        }
        if air {
            self.put_in_flight(product, None);
        } else if let Some(p) = self.units.get_mut(product.slot as usize).and_then(|u| u.as_mut()) {
            Self::settle(p, pt, &self.world);
        }
        if let Some(f) = self.unit_mut(id) {
            f.build = None;
            // (Its entry, first in the queue: one taken off it as it was done is gone already, and
            // the next one stays.)
            let done = if f.factory_queue.front() == Some(&made) { f.factory_queue.pop_front() } else { None };
            if let (true, Some(t)) = (f.factory_repeat, done) {
                f.factory_queue.push_back(t);
            }
        }
        self.start_script(id, "StopBuilding", &[]);
    }
}
