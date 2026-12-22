//! Factories that move (a unit type's `MobileFactory`: Supreme Commander's Fatboy, carriers,
//! Atlantis, Tempest and CZAR). They fight with the army (`SkirmishAi::survey`), and every few
//! seconds each finished one of a computer player's with nothing in its queue is given the next
//! unit to make: of the combat and anti-aircraft units of its menu, the one worth the most for its
//! price that what is stored and a minute's income can pay for (`Command::Produce`). What it makes
//! comes off it and joins the army as any factory's units do.
//!
//! One that builds only standing (`BuildStanding`: all of Forged Alliance's) is no part of the
//! army: it is parked to build, as Forged Alliance's computer players set their Fatboys up outside
//! the base they go for (`FatBoyBehavior`) and stop their Tempests to build. One that walks or
//! drives is put up on dry land only (`SkirmishAi::place`), and goes towards the nearest enemy
//! base we know of, to its guns' reach of it (and 50 px), or short of that to the first place no
//! defence of theirs that we know of covers, on dry ground of its own region (it builds nothing on
//! the sea bed: not where the rally point is out at sea, as an amphibious Commander may have it),
//! else home; a ship to the waters off our shipyard (the navy's post), or stays where it is; an
//! aircraft to the rally point. It is given its next unit only there, standing; it sets off for a
//! new place only with nothing on it (its last unit let go), but at once where the enemy's
//! defences reach it, or standing in the sea, the unit on it then waiting till it stands again
//! (the simulation's rule). Stopped short of its place (its way blocked: a Fatboy among the
//! buildings of its base), or with no way there from where it is, it builds where it stands
//! instead if it may there (not in the sea, out of the enemy's defences' reach), else it goes to
//! the nearest place well clear of the sea, else home; the last few places it did not get to are
//! not tried again. TA's own units have none: nothing here happens in its games.

use ta_ai_api::fixed::heading_vector;
use ta_ai_api::{Command, Fx, FxVec3, Locomotion, Order, Battle, Unit, UnitId};

use super::{Role, SECOND, SkirmishAi, Survey, THINK_TICKS, dist, fx, map};
use ta_ai_api::world::World;

/// How often (ticks) the factories that move are looked at.
const EVERY: u64 = 3 * SECOND;
/// Within this of its place (px), a factory that builds standing is there.
pub(crate) const AT_POST: i64 = 64;
/// The steps (px) its place is looked for in, back from the enemy's base to the rally point.
const POST_STEP: i64 = 96;
/// How far (px) a better place must be from its own to draw it on once its last unit is let go.
const MOVE_ON: i64 = 192;

/// How many of the places a factory that builds standing did not get to are kept.
const GIVEN_UP: usize = 6;

/// A factory that builds only standing, and where it is parked to build.
#[derive(Clone, Debug)]
pub(crate) struct FactoryPost {
    pub id: UnitId,
    /// Its place.
    pub at: FxVec3,
    /// The last places it was sent to and did not get to (its way blocked, or none from where it
    /// was): not drawn to them, nor near them, again.
    pub given_up: Vec<FxVec3>,
    /// Sent to its place (an order it may have carried out as far as it could).
    pub went: bool,
}

impl FactoryPost {
    /// Whether it gave up a place near `p`.
    fn tried(&self, p: FxVec3) -> bool {
        self.given_up.iter().any(|&g| dist(g, p) <= MOVE_ON)
    }
}

impl SkirmishAi {
    /// This think's production on the factories that move, where it is due.
    pub(crate) fn run_mobile_factories(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        if s.now % EVERY >= THINK_TICKS || s.peace {
            return;
        }
        // (The places of those gone are forgotten.)
        self.factory_posts.retain(|f| sim.unit(f.id).is_some_and(|u| !u.dead));
        // (What is stored and a minute's income: what a unit made may take.)
        let (metal, energy) = (s.metal + s.m_inc * 60, s.energy + s.e_inc * 60);
        let factories: Vec<&Unit> = s.own.iter().copied().filter(|u| self.info[u.type_id].mobile_factory && u.is_complete() && !u.dead && Self::can_command(sim, u)).collect();
        for u in factories {
            if u.carried_by.is_some() {
                continue;
            }
            if self.info[u.type_id].build_standing && !self.park(sim, u, out) {
                continue;
            }
            if !u.factory_queue.is_empty() || u.build.is_some() {
                continue;
            }
            let t = sim.unit_type(u);
            let best = t
                .ai_build_options
                .iter()
                .copied()
                .filter(|&o| sim.is_allowed(o) && self.build_allowed(s, o) && sim.types.get(o).locomotion != Locomotion::Static)
                .filter(|&o| matches!(self.info[o].role, Role::Combat | Role::AntiAirUnit) && self.info[o].transport == 0)
                .filter(|&o| {
                    let ot = sim.types.get(o);
                    ot.cost_metal <= metal && ot.cost_energy <= energy
                })
                .max_by_key(|&o| {
                    let i = &self.info[o];
                    let aa = (i.air_dps as i128 * i.hp as i128 / i.cost.max(1) as i128).min(i64::MAX as i128) as i64;
                    (i.value.max(aa), std::cmp::Reverse(o))
                });
            if let Some(type_id) = best {
                out.push(Command::Produce { player: self.player, factory: u.id, type_id, count: 1 });
                self.note_ordered(type_id);
            }
        }
    }

    /// A factory that builds only standing: sent to its place to build, or kept there; whether it
    /// is there, standing, to build.
    fn park(&mut self, sim: &Battle, u: &Unit, out: &mut Vec<Command>) -> bool {
        let best = self.factory_post(sim, u);
        let idle = u.build.is_none() && u.factory_queue.is_empty();
        let name = || sim.unit_type(u).name.clone();
        let k = match self.factory_posts.iter().position(|f| f.id == u.id) {
            Some(k) => k,
            None => {
                self.factory_posts.push(FactoryPost { id: u.id, at: best, given_up: Vec::new(), went: false });
                log::debug!("P{} {} parks at ({}, {}), from ({}, {})", self.player, name(), best.x.to_int(), best.z.to_int(), u.pos.x.to_int(), u.pos.z.to_int());
                self.factory_posts.len() - 1
            }
        };
        // (Its place kept while no defence of theirs covers it; given up for a better one far from
        // it once its last unit is let go, but not for one it did not get to before.)
        let at = self.factory_posts[k].at;
        let tried = self.factory_posts[k].tried(best);
        let post = if self.towers_over(at) > 0 || idle && !tried && dist(best, at) > MOVE_ON { best } else { at };
        if post != at {
            log::debug!("P{} {} parks at ({}, {}) instead, from ({}, {})", self.player, name(), post.x.to_int(), post.z.to_int(), u.pos.x.to_int(), u.pos.z.to_int());
            (self.factory_posts[k].at, self.factory_posts[k].went) = (post, false);
        }
        let went = self.factory_posts[k].went;
        // (One that walks or drives builds nothing in the sea.)
        let wet = self.info[u.type_id].kind == Locomotion::Ground && sim.in_water(u);
        let standing = sim.stands_still(u);
        let here = u.pos.within_xz(post, fx(AT_POST));
        if here && !wet {
            return standing;
        }
        let ordered = matches!(u.orders.front(), Some(Order::Move(p)) if *p == post);
        let reaches = here || self.unit_reaches(sim, u, post);
        // (Sent there and stopped short of it, its way blocked (its order done as near as it got,
        // or still waiting), or with no way there from where it is, or there but in the sea: it
        // builds where it stands if it may, out of their defences' reach and not in the sea; else
        // it goes to the nearest place well clear of the sea not given up yet, else home, else it
        // waits where it is.)
        if standing && (went || !reaches || here) {
            let f = &mut self.factory_posts[k];
            if !f.tried(post) {
                f.given_up.push(post);
                if f.given_up.len() > GIVEN_UP {
                    f.given_up.remove(0);
                }
            }
            let f = &self.factory_posts[k];
            let good = !wet && self.towers_over(u.pos) == 0;
            let to = if good { Some(u.pos) } else { self.dry_place_near(sim, u, f).or_else(|| (!f.tried(self.base)).then_some(self.base)) };
            let to = to.unwrap_or(u.pos);
            if to != post {
                log::debug!("P{} {} stops short of ({}, {}) at ({}, {}): parks at ({}, {})", self.player, name(), post.x.to_int(), post.z.to_int(), u.pos.x.to_int(), u.pos.z.to_int(), to.x.to_int(), to.z.to_int());
            }
            (self.factory_posts[k].at, self.factory_posts[k].went) = (to, false);
            // (Its order to go there taken back: there, it is where it is to build.)
            if ordered {
                out.push(Command::Order { player: self.player, units: vec![u.id], order: Order::Stop, queue: false });
            }
            return false;
        }
        // (Off with nothing on it, or at once where the enemy's defences reach it or in the sea.)
        if !ordered && !went && (u.build.is_none() || wet || self.towers_over(u.pos) > 0) && reaches {
            out.push(Command::Order { player: self.player, units: vec![u.id], order: Order::Move(post), queue: false });
            self.factory_posts[k].went = true;
        }
        false
    }

    /// Where a factory that builds only standing is to build (see the module's notes).
    fn factory_post(&self, sim: &Battle, u: &Unit) -> FxVec3 {
        let i = &self.info[u.type_id];
        match i.kind {
            Locomotion::Naval => self.naval.as_ref().map(|n| n.post).filter(|&p| self.unit_reaches(sim, u, p)).unwrap_or(u.pos),
            Locomotion::Air => self.rally,
            _ => {
                // (Dry all round where it would stop: its own size and the leeway it stops in.)
                let room = sim.unit_type(u).radius + fx(AT_POST);
                let fits = |p: FxVec3| self.towers_over(p) == 0 && dry_round(sim, p, room) && self.stands_at(sim, u, p);
                let enemy = self.nearest_enemy_base(self.base);
                // (From the rally point towards the enemy, else (the rally point out at sea) from
                // home; else home, else where it is.)
                for from in [self.rally, self.base] {
                    let Some(enemy) = enemy.filter(|&e| dist(e, from) > POST_STEP) else {
                        if fits(from) {
                            return from;
                        }
                        continue;
                    };
                    let way = (enemy - from).xz().normalize();
                    let mut d = (dist(enemy, from) - i.range - 50).max(0);
                    loop {
                        let p = Self::clamp_to_map(sim, from + way.scale(fx(d)));
                        if fits(p) {
                            return p;
                        }
                        if d == 0 {
                            break;
                        }
                        d = (d - POST_STEP).max(0);
                    }
                }
                if dry_round(sim, self.base, room) && self.stands_at(sim, u, self.base) { self.base } else { u.pos }
            }
        }
    }

    /// The nearest place round a unit that walks (out to sixteen steps of `AT_POST`, eight ways)
    /// where it stands well clear of the sea, out of the enemy's defences' reach, on ground it can
    /// get to, and not near a place it gave up.
    fn dry_place_near(&self, sim: &Battle, u: &Unit, f: &FactoryPost) -> Option<FxVec3> {
        (1..=16i64)
            .flat_map(|r| (0..8).map(move |k| (r, k)))
            .map(|(r, k)| Self::clamp_to_map(sim, u.pos + heading_vector(k * 8192).scale(fx(r * AT_POST))))
            .find(|&p| !f.tried(p) && dry_round(sim, p, fx(2 * AT_POST)) && self.towers_over(p) == 0 && self.stands_at(sim, u, p))
    }

    /// Whether a unit can stand at `p`, on ground of the region it is in (not merely near it, as
    /// `unit_reaches` allows a way's end: rough or steep ground a big factory cannot stand on
    /// lies outside every region of its own).
    fn stands_at(&self, sim: &Battle, u: &Unit, p: FxVec3) -> bool {
        let Some(spec) = self.info[u.type_id].spec else { return true };
        let region = map::region_at(&sim.world, &spec, u.pos);
        region != 0 && sim.world.component(&spec, World::pos_to_anchor(p, spec.footprint)) == region
    }

    /// The enemy's defences we know of whose guns cover `pos`: their cost.
    fn towers_over(&self, pos: FxVec3) -> i64 {
        self.enemy_buildings
            .iter()
            .filter(|(id, p, t, _)| self.info[*t].role == Role::Defense && self.info[*t].guards(*p, pos) && !self.enemy_frames.contains_key(id))
            .map(|(_, _, t, _)| self.info[*t].cost)
            .sum()
    }
}

/// Whether there is no sea over the ground at `p` nor anywhere round it out to `r`: a unit that
/// walks, stopped anywhere near there, stands on land.
pub(crate) fn dry_round(sim: &Battle, p: FxVec3, r: Fx) -> bool {
    let dry = |q: FxVec3| sim.world.depth_at(q.x, q.z) <= Fx::ZERO;
    dry(p) && (0..8).all(|k| dry(p + heading_vector(k * 8192).scale(r)))
}
