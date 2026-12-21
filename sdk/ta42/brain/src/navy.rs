//! Sea power: a shipyard where the sea reaches the enemy, warships from it, and a fleet that
//! hunts enemy ships and shells whatever stands within gun range of the water: coastal
//! buildings, extractors under water, fleets. Knowing of nothing to hit, it sails for the
//! enemy's coast to find something; outgunned, it falls back and comes again once stronger
//! than what drove it off, and ships finished meanwhile join a push that is going well.
//! A persona at home at sea takes its shipyard wherever its builders can put one up, not only
//! where the sea reaches the enemy; its fleet then waits off the yard for something to hunt.

use rustc_hash::FxHashSet;
use ta_ai_api::world::{CELL, MoveSpec};

use super::*;

/// What the sea offers us: a shipyard our builders can put up, a site for it near home, and
/// whether the navy from there has somewhere to be: warships that can get within gun range of an
/// enemy base, or a persona at home at sea, which takes the yard wherever its builders can.
#[derive(Clone, Debug)]
pub(crate) struct Naval {
    pub yard: usize,
    pub site: FxVec3,
    pub reaches: bool,
    /// Reachable open water off the yard, where idle ships wait.
    pub post: FxVec3,
}

/// Looks for a shipyard site this many times (a minute apart) before giving up.
const NAVAL_TRIES: u8 = 3;

/// The rings round home within which a yard's search from home (`plan_navy`) asks place by place
/// whether a ship of the yard floats beside it, of the few places the game's own checks leave;
/// beyond, it asks first, from squares of the regions the module keeps, made once it gets there.
const YARD_NEAR_HOME: i32 = 24;

/// The strongest single enemy navy we have seen lately. In a free-for-all the combined navies
/// of every opponent are not the force that will meet this one fleet: a strike must be measured
/// against the opponent it is going to fight, not against all of them at once.
fn largest_enemy_navy(enemy_army: &[(UnitId, i64, u64, bool, u8)]) -> i64 {
    let mut by_owner = [0i64; 16];
    for &(_, worth, _, naval, owner) in enemy_army {
        if naval && (owner as usize) < by_owner.len() {
            by_owner[owner as usize] = by_owner[owner as usize].saturating_add(worth);
        }
    }
    by_owner.into_iter().max().unwrap_or(0)
}

/// The strength a fleet needs before it strikes. At the fleet cap there is no more fleet to
/// wait for: hold only to the base share and to the strongest single opponent, not to the
/// unattainable 1.3× of every enemy navy combined.
fn fleet_strike_threshold(wave_base: i64, enemy_navy: i64, repelled: i64, at_cap: bool) -> i64 {
    let base = (wave_base / 3).max(400);
    let needed = base.max(enemy_navy.saturating_mul(13) / 10).max(repelled.saturating_mul(13) / 10);
    if at_cap {
        needed.min(base.max(enemy_navy.saturating_mul(9) / 10).max(repelled.saturating_mul(9) / 10))
    } else {
        needed
    }
}
/// Failed fleet actions (repels and stalls) before the AI calls its navy dead-ended and stops
/// feeding it: three, so a navy having one bad day does not end it.
const NAVY_DEAD_END_SETBACKS: u32 = 3;

/// Minutes a yard may stand where the sea cannot reach the enemy with its fleet taking no
/// action before the quiet counts as a setback: a fleet that never engages produces no
/// setbacks of its own, and without this the yard would stand idle for the battle.
const NAVAL_QUIET_MINUTES: u64 = 15;

impl SkirmishAi {
    /// The warships this level and minutes allow (`run_factories` and `run_navy` must agree).
    pub(crate) fn fleet_cap(&self, s: &Survey) -> usize {
        let base = if self.difficulty == Difficulty::Easy { 8 } else { (6 + s.minutes as usize / 2).min(24) };
        base + self.p.more_ships
    }

    /// Cells within which a ship with this gun range must get to a target to hit it (a ring
    /// of cells reaches out diagonally, so a little less than range / 16).
    fn gun_slack(range: i64) -> i32 {
        (range / 20).clamp(3, 30) as i32
    }

    /// Maximum compatible automatic ground-weapon reach, using known type/position
    /// data without looking up a hidden live target: of the weapons that reach it where it
    /// stands (the simulation's `Sim::submerged_at` and `Sim::in_water_at`) and take an attack
    /// order on it (not a second weapon keeping to its own targets: `Sim::keeps_to_own_targets`).
    pub(crate) fn ground_target_range(&self, sim: &Battle, attacker: &Unit, target: usize, pos: FxVec3) -> Option<Fx> {
        self.ground_reach(sim, attacker, target, pos, true)
    }

    /// [`Self::ground_target_range`], or, `as_it_stands` false, the same of `attacker` out of the
    /// water: under it now, fording a river or crossing a lake on its way to a fight, it will fire
    /// from the shore, and its weapons that cannot fire submerged count.
    pub(crate) fn ground_reach(&self, sim: &Battle, attacker: &Unit, target: usize, pos: FxVec3, as_it_stands: bool) -> Option<Fx> {
        let (wet, submerged) = (sim.in_water_at(target, pos), sim.submerged_at(target, pos));
        let t = sim.unit_type(attacker);
        t.weapons.iter().enumerate().filter_map(|(slot, w)| Some((slot, sim.weapon_types.get((*w)?)))).filter(|&(slot, w)| {
            crate::info::hits_ground(w)
                && (w.def.fire_submersed || !as_it_stands || !sim.submerged(attacker))
                && (w.water || !submerged) && (!w.torpedo || wet)
                && !sim.keeps_to_own_targets(t, slot, w, target, attacker.owner)
        }).map(|(_, w)| w.range).max()
    }

    /// Open water for the yard's usable products, in their respective seas and
    /// outside the planned yard. Both large footprints and deep drafts count.
    fn naval_post(&self, sim: &Battle, yard: usize, site: FxVec3) -> Option<FxVec3> {
        let t = sim.types.get(yard);
        let mut specs = Vec::new();
        for spec in self.yard_ships(sim, yard) {
            let region = map::region_at(&sim.world, &spec, site);
            if region != 0 { specs.push((spec, region)); }
        }
        let &(spec, _) = specs.iter().max_by_key(|(s, _)| (s.footprint.0 * s.footprint.1, s.min_depth))?;
        let want = site + FxVec3::new(Fx::ZERO, Fx::ZERO, fx(t.footprint.1 as i64 * 8 + 120));
        let goal = World::pos_to_anchor(want, spec.footprint);
        for r in 0i32..=24 {
            let mut ring: Vec<_> = (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dx, dz))).filter(|&(dx, dz)| dx.abs().max(dz.abs()) == r).collect();
            ring.sort_unstable_by_key(|&(dx, dz)| (dx * dx + dz * dz, dz, dx));
            for (dx, dz) in ring {
                let mut point = sim.world.anchor_to_pos((goal.0 + dx, goal.1 + dz), spec.footprint);
                if !specs.iter().all(|(s, region)| {
                    let cell = World::pos_to_anchor(point, s.footprint);
                    let clear_x = (point.x - site.x).abs() >= fx((t.footprint.0 + s.footprint.0) as i64 * CELL / 2);
                    let clear_z = (point.z - site.z).abs() >= fx((t.footprint.1 + s.footprint.1) as i64 * CELL / 2);
                    (clear_x || clear_z) && sim.world.component(s, cell) == *region && sim.world.passable(s, cell, None)
                }) { continue; }
                point.y = sim.world.sea_level;
                return Some(point);
            }
        }
        None
    }

    /// The movement classes of the ships `yard` builds (those allowed), each once, in the order of
    /// its build options.
    fn yard_ships(&self, sim: &Battle, yard: usize) -> Vec<MoveSpec> {
        let mut specs = Vec::new();
        for &o in sim.types.get(yard).ai_build_options.iter().filter(|&&o| sim.is_allowed(o) && self.info[o].kind == Locomotion::Naval) {
            if let Some(spec) = self.info[o].spec && !specs.contains(&spec) {
                specs.push(spec);
            }
        }
        specs
    }

    /// Whether any warship this yard builds can get within gun range of an enemy base.
    pub(crate) fn yard_reaches(&self, sim: &Battle, yard: usize, site: FxVec3) -> bool {
        let mut specs: Vec<(MoveSpec, i64, i64)> = Vec::new();
        for &o in sim.types.get(yard).ai_build_options.iter().filter(|&&o| sim.is_allowed(o)) {
            let i = &self.info[o];
            if let (Role::Combat, Some(sp)) = (i.role, i.spec) {
                let t = sim.types.get(o);
                let weapons: Vec<_> = t.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w))
                    .filter(|w| crate::info::hits_ground(w) && (t.waterline.is_zero() || w.def.fire_submersed)).collect();
                let wet = weapons.iter().map(|w| w.range.to_int()).max().unwrap_or(0);
                let dry = weapons.iter().filter(|w| !w.torpedo).map(|w| w.range.to_int()).max().unwrap_or(0);
                match specs.iter_mut().find(|(s, _, _)| *s == sp) {
                    Some(e) => { e.1 = e.1.max(dry); e.2 = e.2.max(wet); }
                    None => specs.push((sp, dry, wet)),
                }
            }
        }
        specs.iter().any(|(sp, dry, wet)| self.enemy_bases.iter().any(|&e| {
            let range = if sim.world.depth_at(e.x, e.z) > Fx::ZERO { *wet } else { *dry };
            range > 0 && map::can_reach(&sim.world, sp, site, e, Self::gun_slack(range))
        }))
    }

    /// The distance field of the sea a ship sails in (see `prepare_reaches`).
    pub(crate) fn reach_of(&self, sim: &Battle, u: &Unit) -> Option<&map::Reach> {
        let spec = self.info[u.type_id].spec?;
        let region = map::region_at(&sim.world, &spec, u.pos);
        self.reaches.iter().find(|r| r.spec == spec && r.region == region)
    }

    /// Distance fields (and the enemy's nearest coast) for the seas our ships sail in, one
    /// per movement class and sea, made the first time a ship of it needs one. With `wait`, a
    /// field still to make once half the think's allowance is spent is left to a later think
    /// (a twenty-fifth of a think on the largest maps; a few at once more), as builders' searches
    /// are: whether every ship
    /// has its field.
    pub(crate) fn prepare_reaches(&mut self, sim: &Battle, ships: &[&Unit], wait: bool) -> bool {
        let mut ready = true;
        for u in ships {
            let Some(spec) = self.info[u.type_id].spec else { continue };
            let region = map::region_at(&sim.world, &spec, u.pos);
            if region == 0 || self.reaches.iter().any(|r| r.spec == spec && r.region == region) {
                continue;
            }
            let mut r = match self.kept_reaches.iter().position(|r| r.spec == spec && r.region == region) {
                Some(k) => self.kept_reaches.swap_remove(k),
                None if wait && Self::past_half(sim) => {
                    ready = false;
                    continue;
                }
                None => map::Reach::new(&sim.world, &spec, region),
            };
            r.coast = self
                .enemy_bases
                .iter()
                .map(|&b| (b, sim.world.nearest_in_component(&spec, region, World::pos_to_anchor(b, spec.footprint), 160).map(|c| sim.world.anchor_to_pos(c, spec.footprint))))
                .collect();
            self.reaches.push(r);
        }
        ready
    }

    /// Whether a ship can get within gun range of `to`.
    pub(crate) fn ship_reaches(&self, sim: &Battle, u: &Unit, to: FxVec3) -> bool {
        let i = &self.info[u.type_id];
        let slack = Self::gun_slack(i.range);
        match self.reach_of(sim, u) {
            Some(r) => r.cells_to(to) <= slack,
            None => i.spec.is_none_or(|sp| map::can_reach(&sim.world, &sp, u.pos, to, slack)),
        }
    }

    /// The water nearest an enemy start that a ship can get to, nearest `from` first, not
    /// where a fleet lately found nothing.
    fn enemy_coast(&self, sim: &Battle, probe: &Unit, from: FxVec3) -> Option<FxVec3> {
        let r = self.reach_of(sim, probe)?;
        let gone = |c: FxVec3| self.cleared.iter().chain(self.fleet_avoid.iter()).any(|(p, _)| p.within_xz(c, fx(400)));
        r.coast.iter().filter_map(|&(_, c)| c).filter(|&c| !gone(c)).min_by_key(|c| (dist(from, *c), c.x.0, c.z.0))
    }

    /// Looks for a shipyard site near home once the game is under way (again a minute later
    /// when none was found, a few times), for a builder of ours that has a shipyard to put up:
    /// the Commander, else any other (while none has, again a minute later, no try counted).
    pub(crate) fn plan_navy(&mut self, sim: &Battle, s: &Survey) {
        if self.naval.is_some() || self.naval_tries >= NAVAL_TRIES || s.minutes < 1 || self.naval_checked > 0 && s.now < self.naval_checked + MINUTE {
            return;
        }
        self.naval_checked = s.now;
        let yard_of = |b: &Unit| {
            sim.unit_type(b)
                .ai_build_options
                .iter()
                .copied()
                .filter(|&o| self.info[o].role == Role::Factory && self.info[o].kind == Locomotion::Naval && !self.advanced_factory(sim, o) && sim.is_allowed(o))
                .min_by_key(|&o| (self.info[o].cost, o))
        };
        let Some((b, yard)) = s.commander.into_iter().chain(s.builders.iter().copied()).find_map(|b| yard_of(b).map(|yard| (b, yard))) else {
            log::debug!("P{} has no shipyard to build", self.player);
            return;
        };
        self.naval_tries += 1;
        // How far from home to look for water: a persona at home at sea — and any sea-centric
        // map — looks an eighth of the map's diagonal, enough for starts that lie some eighty-odd
        // cells from the sea, the ring search widening out to the water; the others look but a
        // little around home.
        // (Small maps need at least 72 cells: Four-Corners' deep water (MinWaterDepth=30)
        // is 55-58 cells from its starts, while the old 56 minimum missed it. Large maps
        // keep the eighth-of-the-diagonal radius. This runs only in the once-a-minute
        // planner, not in the blocked-site fallback that meets every builder every think.)
        let (w, h) = (sim.world.width as i64, sim.world.height as i64);
        let radius = if self.p.naval_first || self.navy_map { 72.max(((w * w + h * h).isqrt() / 8) as i32) } else { 56 };
        // A site none of the yard's ships floats beside is turned down below (`naval_post`): the
        // search turns such places down itself (the same site where one of them floats beside the
        // first it took; else the first where one does), near home after the game's own checks,
        // farther out before them (`YARD_NEAR_HOME`). From home on the largest maps it asked the
        // game of every place on the land between, some 130,000 of them: half a think's allowance.
        let ships = self.yard_ships(sim, yard);
        let fp = sim.types.get(yard).footprint;
        let home = World::pos_to_anchor(self.base, fp);
        let squares: std::cell::OnceCell<Vec<map::Near>> = std::cell::OnceCell::new();
        let floats = |p: FxVec3, squares: Option<&Vec<map::Near>>| {
            ships.iter().enumerate().any(|(i, spec)| squares.and_then(|s| s[i].within(World::pos_to_anchor(p, spec.footprint))).unwrap_or_else(|| map::region_at(&sim.world, spec, p) != 0))
        };
        let far = |p: FxVec3| {
            let a = World::pos_to_anchor(p, fp);
            (a.0 - home.0).abs().max((a.1 - home.1).abs()) >= YARD_NEAR_HOME
        };
        let first = |p: FxVec3| {
            !far(p) || floats(p, Some(squares.get_or_init(|| ships.iter().map(|spec| map::Near::any(&sim.world, spec, World::pos_to_anchor(self.base, spec.footprint), radius.max(0) + 3, 3)).collect())))
        };
        let ok = |p: FxVec3| floats(p, squares.get()) && self.builder_reaches(sim, b, p, yard);
        let Some(site) = self.find_site_for_where(sim, b, yard, self.base, radius, &first, &|_| true, &ok) else {
            log::debug!("P{} found no {} site near home", self.player, sim.types.get(yard).name);
            return;
        };
        // Whether the navy from this yard can get within gun range of an enemy base. The yard
        // goes up wherever a persona at home at sea can put one (its task below lifts this
        // filter); the others build only where the navy can get at the enemy.
        let reaches = self.yard_reaches(sim, yard, site);
        let Some(post) = self.naval_post(sim, yard, site) else { return };
        log::debug!("P{} shipyard site ({}, {}), reaches the enemy: {reaches}", self.player, site.x.to_int(), site.z.to_int());
        self.naval = Some(Naval { yard, site, reaches, post });
    }

    /// Whether a yard gate may say why it said no now (at most once a minute).
    fn yard_note_due(&mut self, s: &Survey) -> bool {
        if self.yard_traced == 0 || s.now >= self.yard_traced + MINUTE {
            self.yard_traced = s.now;
            true
        } else {
            false
        }
    }

    /// Whether builder `b` can get within building reach of any place of the search for a `yard`
    /// site within `cells` of `near` (`find_site`): whether its ground comes that near at all.
    /// Where it does not, the search would find every one of its thousands of places out of
    /// reach: it is not made.
    fn builder_near(&self, sim: &Battle, b: &Unit, near: FxVec3, cells: i32, yard: usize) -> bool {
        let Some(spec) = self.info[b.type_id].spec else { return true };
        let region = map::region_at(&sim.world, &spec, b.pos);
        // (The search's places are anchors of the yard's footprint, the reach check's of the
        // builder's: two cells apart at most, from the rounding; three to be sure.)
        region != 0 && sim.world.region_within(&spec, region, World::pos_to_anchor(near, spec.footprint), cells + Self::build_slack(sim, b, yard) + 3)
    }

    /// Whether a placement of `yard` recently failed at a spot this near `p`.
    fn site_failed(&self, yard: usize, p: FxVec3) -> bool {
        self.failed.iter().any(|(t, fp, _)| *t == yard && fp.within_xz(p, fx(32)))
    }

    /// A fleet action that got nothing for it. Long enough a streak of them (and progress at the
    /// fleet resets it) and the navy is called dead-ended: no more yards or warships, the metal
    /// turns to units that cross the water instead. A water map is no exemption: a navy getting
    /// nothing there is dead-ended too, and the progress reset is what keeps a navy that is
    /// getting somewhere from ever being called dead-ended.
    fn note_navy_setback(&mut self, s: &Survey, why: &str) {
        self.fleet_setbacks += 1;
        log::debug!("{} min: P{} navy setback {} of {}: {}", s.minutes, self.player, self.fleet_setbacks, NAVY_DEAD_END_SETBACKS, why);
        if self.fleet_setbacks >= NAVY_DEAD_END_SETBACKS && !self.navy_dead_end {
            self.navy_dead_end = true;
            log::debug!("{} min: P{} navy dead-ended after {} failed fleet actions: no more yards or warships", s.minutes, self.player, self.fleet_setbacks);
        }
    }

    /// A shipyard, when the navy has somewhere to be: soon when our land army cannot get at
    /// the enemy, else once the economy has grown (not on Easy).
    pub(crate) fn shipyard_task(&mut self, sim: &Battle, s: &Survey, b: &Unit, plan: &Plan) -> Option<Task> {
        let mut n = self.naval.clone()?;
        let yards = s.kinds.iter().filter(|&&k| k == Locomotion::Naval).count();
        // When the yard went up, for the quiet setback below.
        if yards >= 1 {
            self.yard_up_minute.get_or_insert(s.minutes);
        } else {
            self.yard_up_minute = None;
        }
        // The navy is dead-ended: it cannot get at what the enemy has, so no more yards go up.
        if self.navy_dead_end {
            if self.yard_note_due(s) {
                log::debug!("P{} no shipyard: the navy is dead-ended ({} failed fleet actions)", self.player, self.fleet_setbacks);
            }
            return None;
        }
        // The plan's reach was judged once, at the start, and the sea and the enemy's bases have
        // moved since: with no yard standing, look again (at most once a minute) so a stale "no"
        // does not keep a player navy-less for the rest of the battle.
        if yards == 0 && (self.yard_checked == 0 || s.now >= self.yard_checked + MINUTE) {
            self.yard_checked = s.now;
            let reaches = self.yard_reaches(sim, n.yard, n.site);
            if reaches != n.reaches {
                log::debug!("P{} shipyard site ({}, {}) reaches the enemy: {reaches} (looked again)", self.player, n.site.x.to_int(), n.site.z.to_int());
                n.reaches = reaches;
                if let Some(saved) = self.naval.as_mut() {
                    saved.reaches = reaches;
                }
            }
        }
        // A yard standing where the sea cannot reach the enemy: its fleet waits off the yard
        // for something to hunt. A fleet that never engages produces no setbacks of its own,
        // so the quiet counts as one: three quiet periods and the dead-end retires the navy
        // instead of the yard standing idle for the battle.
        if yards >= 1 && !n.reaches && self.yard_up_minute.is_some_and(|up| s.minutes >= up + NAVAL_QUIET_MINUTES) && s.minutes >= self.yard_quiet_noted + NAVAL_QUIET_MINUTES {
            self.yard_quiet_noted = s.minutes;
            self.note_navy_setback(s, "yard stranded: its fleet never engaged");
        }
        // A persona at home at sea takes the yard wherever its builders can put one up, even
        // where the sea cannot reach the enemy; the others build only where the navy can. A land
        // factory going up does not hold the yard back for the persona at home at sea — the navy
        // is its whole point — but the income bar and the yard/factory caps below still keep the
        // building in check, so it focuses on yards without abandoning the rest of its economy.
        if (!n.reaches && !self.p.naval_first && !self.navy_map)
            || yards >= if self.navy_map { 5 } else { 3 }
            || (plan.pending[Role::Factory as usize] > 0 && !self.p.naval_first)
            || !b.ai_build_options(sim.unit_type(b)).contains(&n.yard)
            || !self.build_allowed(s, n.yard)
        {
            if self.yard_note_due(s) {
                log::debug!("P{} no shipyard: reaches {}, persona at home at sea {}, {yards} standing, {} factories pending, builder has the yard: {}", self.player, n.reaches, self.p.naval_first, plan.pending[Role::Factory as usize], b.ai_build_options(sim.unit_type(b)).contains(&n.yard));
            }
            return None;
        }
        let types = s.factory_types.clone();
        let land_reaches = types.iter().any(|&f| !matches!(self.info[f].kind, Locomotion::Air | Locomotion::Naval) && self.factory_reaches(sim, f));
        let ground_reaches = types.iter().any(|&f| self.info[f].kind == Locomotion::Ground && self.factory_reaches(sim, f));
        let factories = s.count[Role::Factory as usize];
        let ready = if yards == 0 && !ground_reaches {
            // The sea is the only place we can build, or the only place that reaches the enemy:
            // a lost shipyard must come back whatever the other factories have cost.
            s.minutes >= 3
        } else if yards >= 1 {
            // More yards where the war is at sea (the ground army can't get across): a second
            // once the economy can feed it, a third and more as it keeps feeding them. The income
            // bar and the yard cap are the check — not metal piling up: a side at war spends
            // everything it earns and never piles up, and not the factory count either: a side
            // with its factories over cap is a side with an economy, and one that stops
            // expanding its navy at two yards leaves the sea half taken.
            // (A persona at home at sea builds them whatever the land war.)
            // At sea the bar a second yard clears is the one a first yard clears: a water map
            // feeds on extractors under water and never reaches the land bar's 45, and a side
            // that stood a navy and lost it takes the yard at any income — the trigger that
            // puts a lost fleet's side back at the yard to regrow it. (A side that never stood
            // a navy waits on the bar like any other: at the start every side is navy-less.)
            let navy_lost = self.navy_seen && !ground_reaches && !s.army.iter().any(|u| self.info[u.type_id].kind == Locomotion::Naval && self.info[u.type_id].role == Role::Combat);
            let bar = if yards == 1 || (!ground_reaches && yards == 2) { 25 } else { 45 };
            (!ground_reaches || self.p.naval_first) && self.difficulty != Difficulty::Easy && s.minutes >= 8 && (navy_lost || s.m_inc >= fx(bar))
        } else if land_reaches && self.p.naval_first {
            // (Soon, at any level, for a persona at home at sea.)
            // (No factory bar: a side with no yard standing is navy-less, and the cap's job is to
            // stop factory spam, not to forbid the one yard that puts the navy back.)
            s.minutes >= 4 && s.m_inc >= fx(6)
        } else if land_reaches {
            self.difficulty != Difficulty::Easy && s.minutes >= 9 && s.m_inc >= fx(14)
        } else if types.is_empty() {
            // No room for a factory on land: the sea it is.
            s.minutes >= 2 || self.place_failed.iter().any(|&(t, _)| self.info[t].role == Role::Factory)
        } else {
            s.minutes >= 3 && s.m_inc >= fx(5) && factories <= self.p.max_factories
        };
        if !ready {
            if self.yard_note_due(s) {
                log::debug!("P{} no shipyard: not ready ({yards} standing, {} min, income {}, {factories} of {} max factories, ground reaches {ground_reaches}, rich {})", self.player, s.minutes, s.m_inc.to_int(), self.p.max_factories, self.metal_avg > Fx::from_ratio(6, 10));
            }
            return None;
        }
        let r = fx(sim.types.get(n.yard).radius.to_int() + 16);
        if sim.can_place(n.yard, n.site) && plan.free(n.site, r) && !self.site_failed(n.yard, n.site) && self.builder_reaches(sim, b, n.site, n.yard) {
            self.site_stuck = 0;
            return Some(Task::Build(n.yard, n.site));
        }
        // (A site that stays blocked widens its own search over time: close for the first
        // minute, twice as far for the next two, then four times as far — a clogged cove
        // cannot keep the navy out for the rest of the battle.)
        let stuck = s.now.wrapping_sub(self.site_stuck);
        let reach = if self.site_stuck == 0 || stuck < MINUTE {
            24
        } else if stuck < 3 * MINUTE {
            48
        } else {
            96
        };
        // (A builder whose last search found nothing looks again after half a minute, and one
        // builder searches a think.)
        self.yard_search_waits.retain(|&(_, until)| s.now < until);
        if self.yard_searched == Some(s.now) || self.yard_search_waits.iter().any(|&(id, _)| id == b.id) {
            return None;
        }
        self.yard_searched = Some(s.now);
        let site = if self.builder_near(sim, b, n.site, reach, n.yard) {
            // (Whether a place is free asked before the ground round it: `SkirmishAi::find_site_where`.)
            let free = |p: FxVec3| plan.free(p, r) && !self.site_failed(n.yard, p);
            let reaches = |p: FxVec3| self.builder_reaches(sim, b, p, n.yard);
            self.find_site_for_where(sim, b, n.yard, n.site, reach, &|_| true, &free, &reaches)
        } else {
            None
        };
        let Some(site) = site else {
            self.yard_search_waits.push((b.id, s.now + 30 * SECOND));
            // (Nothing free and reachable near it: the spot goes on the failed list for the
            // three minutes that keeps them, and a fresh preferred site is looked for from
            // home, so the next tick is not aimed at the same clogged water.)
            note_failed(&mut self.failed, (n.yard, n.site, s.now));
            if self.site_stuck == 0 {
                self.site_stuck = s.now;
            }
            if self.yard_note_due(s) {
                log::debug!("P{} no shipyard: site ({}, {}) blocked (place {}, free {}, failed {}, builder reaches {}) and nothing free within {reach}", self.player, n.site.x.to_int(), n.site.z.to_int(), sim.can_place(n.yard, n.site), plan.free(n.site, r), self.site_failed(n.yard, n.site), self.builder_reaches(sim, b, n.site, n.yard));
            }
            // (A blocked preferred site is retried locally. Searching the whole map from
            // every builder on every think costs ~137 ms per call on Debris; the one-time
            // map-wide search in `plan_navy` still finds starts far from water.)
            let radius = 56;
            let alt = if self.builder_near(sim, b, self.base, radius, n.yard) {
                let free = |p: FxVec3| plan.free(p, r) && !self.site_failed(n.yard, p);
                let reaches = |p: FxVec3| self.builder_reaches(sim, b, p, n.yard);
                self.find_site_for_where(sim, b, n.yard, self.base, radius, &|_| true, &free, &reaches)
            } else {
                None
            };
            if let Some(alt) = alt
                && let Some(post) = self.naval_post(sim, n.yard, alt)
            {
                log::debug!("P{} shipyard site ({}, {}) blocked: moving to ({}, {})", self.player, n.site.x.to_int(), n.site.z.to_int(), alt.x.to_int(), alt.z.to_int());
                if let Some(n) = self.naval.as_mut() {
                    n.site = alt;
                    n.post = post;
                }
            }
            return None;
        };
        self.site_stuck = 0;
        let post = self.naval_post(sim, n.yard, site)?;
        if let Some(n) = self.naval.as_mut() {
            n.site = site;
            n.post = post;
        }
        Some(Task::Build(n.yard, site))
    }

    /// The best target for ships at `from`: enemy warships near by, else the enemy building
    /// within gun range of the water worth the most for the least defence and distance
    /// (extractors under water, tidal plants, coastal factories...), else other enemy units
    /// there, else the enemy's coast (to find what stands there).
    /// The best target for ships at `from`, with the type of what stands there (`usize::MAX` for
    /// a coast, where nothing of the enemy is known yet): the pack a strike sends must be able
    /// to shoot it, not merely reach it — surface hulls sent at a submerged target die on it.
    fn naval_target(&self, sim: &Battle, s: &Survey, from: FxVec3, probe: &Unit) -> Option<(FxVec3, usize)> {
        let avoided = |p: FxVec3| self.fleet_avoid.iter().any(|(q, _)| q.within_xz(p, fx(450)));
        let best = |v: Vec<(i64, u32, FxVec3, usize)>| v.into_iter().filter(|&(_, _, p, t)| !avoided(p) && self.ship_reaches(sim, probe, p) && self.ground_target_range(sim, probe, t, p).is_some()).min_by_key(|&(score, slot, _, _)| (score, slot)).map(|(_, _, p, t)| (p, t));
        let ships = s.enemies.iter().filter(|e| e.is_complete() && self.info[e.type_id].kind == Locomotion::Naval && e.pos.within_xz(from, fx(2000))).map(|e| (dist(from, e.pos), e.id.slot, e.pos, e.type_id)).collect();
        best(ships)
            .or_else(|| best(self.enemy_buildings.iter().map(|&(id, p, t, _)| (dist(from, p) + self.defence_at(p) * 2 - self.target_value(t) - self.ta42ai_zone_bonus(p), id.slot, p, t)).collect()))
            .or_else(|| best(s.enemies.iter().filter(|e| self.info[e.type_id].kind != Locomotion::Air).map(|e| (dist(from, e.pos), e.id.slot, e.pos, e.type_id)).collect()))
            .or_else(|| self.enemy_coast(sim, probe, from).map(|p| (p, usize::MAX)))
    }

    /// A ship whose weapons run under the surface: torpedoes and water weapons are the only ones
    /// that reach a submerged target (a surface hull's guns stay above it), so when the strongest
    /// probe is blind to what lies under water, the torpedo boat takes the probe and the target
    /// with it.
    fn torpedo_probe<'a>(&self, sim: &Battle, ships: &[&'a Unit]) -> Option<&'a Unit> {
        ships.iter().copied().find(|u| {
            sim.unit_type(u)
                .weapons
                .iter()
                .any(|w| w.is_some_and(|i| { let wt = sim.weapon_types.get(i); wt.torpedo || wt.water }))
        })
    }

    /// The fleet: meets enemy warships in our waters, strikes once it is strong enough, keeps
    /// pushing along the coast (joined by new ships), falls back when outgunned, and waits
    /// off the yard.
    pub(crate) fn run_navy(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let now = s.now;
        let me = self.player;
        let repairing: FxHashSet<_> = self.repairing.iter().map(|r| r.0).collect();
        self.fleet.retain(|&id| !repairing.contains(&id) && sim.unit(id).is_some_and(|u| !u.dead && u.owner == me));
        self.fleet_avoid.retain(|&(_, until)| now < until);
        if (now / THINK_TICKS) % 4 != me as u64 % 4 {
            return;
        }
        let ships: Vec<&Unit> = s.army.iter().copied().filter(|u| self.info[u.type_id].kind == Locomotion::Naval && !repairing.contains(&u.id) && !self.defending.iter().any(|d| d.0 == u.id)).collect();
        if ships.is_empty() {
            return;
        }
        if ships.iter().any(|u| self.info[u.type_id].role == Role::Combat) {
            self.navy_seen = true;
        }
        // (A ship without its field would be asked of the game target by target, the most
        // costly way: the fleet waits for its fields.)
        if !self.prepare_reaches(sim, &ships, true) {
            return;
        }
        let cost = |u: &Unit| self.info[u.type_id].cost;
        let post = self.naval.as_ref().map_or(self.rally, |n| n.post);
        let (sailing, home): (Vec<&Unit>, Vec<&Unit>) = ships.iter().partition(|u| self.fleet.contains(&u.id));

        // 1. Enemy warships in our waters: the ships at home meet them (not in a ceasefire: they
        // do no harm).
        let intruder = s
            .enemies
            .iter()
            .filter(|_| !s.ceasefire)
            .filter(|e| e.is_complete() && self.info[e.type_id].kind == Locomotion::Naval && e.pos.within_xz(post, fx(2000)))
            .filter(|e| home.iter().any(|u| self.ship_reaches(sim, u, e.pos) && self.ground_target_range(sim, u, e.type_id, e.pos).is_some()))
            .min_by_key(|e| (dist(e.pos, post), e.id.slot));
        if let Some(e) = intruder {
            let units: Vec<UnitId> = home.iter().filter(|u| self.ship_reaches(sim, u, e.pos) && self.ground_target_range(sim, u, e.type_id, e.pos).is_some()).map(|u| u.id).collect();
            if !units.is_empty() {
                log::debug!("{} min: P{me} fleet of {} meets ships at ({}, {})", s.minutes, units.len(), e.pos.x.to_int(), e.pos.z.to_int());
                self.defending.extend(units.iter().map(|&id| (id, now + 20 * SECOND, e.pos)));
                out.push(Command::Order { player: me, units, order: Order::Fight(e.pos), queue: false });
                return;
            }
        }

        // 2. A strike, once the navy is strong enough: for the enemy warships seen lately, and
        // for whatever drove the last strike back. Engaged ships count toward its strength (a
        // navy meeting intruders is not a navy at rest), and the bar is the strongest single
        // enemy's navy: in a free-for-all the sum of all of them outruns any one side's fleet.
        let strength: i64 = ships.iter().map(|u| cost(u)).sum();
        let enemy_navy = largest_enemy_navy(&self.enemy_army);
        let repelled = if now < self.fleet_repelled.1 + 4 * MINUTE { self.fleet_repelled.0 } else { 0 };
        let fleet_now = s.own.iter().filter(|u| self.info[u.type_id].kind == Locomotion::Naval && self.info[u.type_id].role == Role::Combat).count();
        let threshold = fleet_strike_threshold(self.p.wave_base, enemy_navy, repelled, fleet_now >= self.fleet_cap(s));
        if ships.len() >= 3 && !s.ceasefire && strength >= threshold && now >= self.last_fleet_attack + self.p.wave_cooldown {
            let probe = ships.iter().copied().max_by_key(|u| (cost(u), u.id.slot)).unwrap();
            let target = self.naval_target(sim, s, post, probe).or_else(|| {
                let sub = self.torpedo_probe(sim, &ships)?;
                let t = self.naval_target(sim, s, post, sub);
                if t.is_some() {
                    log::debug!("{} min: P{me} torpedo probe takes the strike: the surface hulls cannot reach what is under water", s.minutes);
                }
                t
            });
            if let Some((target, ttype)) = target {
                let units: Vec<UnitId> = home.iter().filter(|u| self.ship_reaches(sim, u, target) && (ttype == usize::MAX || self.ground_target_range(sim, u, ttype, target).is_some())).map(|u| u.id).collect();
                if units.len() >= 3 {
                    log::debug!("{} min: P{me} fleet strike of {} ships ({strength}) at ({}, {})", s.minutes, units.len(), target.x.to_int(), target.z.to_int());
                    self.last_fleet_attack = now;
                    self.fleet_anchor = None;
                    self.fleet.extend(&units);
                    out.push(Command::Order { player: me, units, order: Order::Fight(target), queue: false });
                    return;
                }
            }
        }

        // 3. The fleet at sea: back home when outgunned (to come again stronger), joined by
        // ships ready at home while the push goes well, else on to the next target.
        if !sailing.is_empty() && (now / THINK_TICKS) % 8 == me as u64 % 8 {
            let n = sailing.len() as i64;
            let sum = sailing.iter().fold(FxVec3::ZERO, |a, u| a + u.pos);
            let centre = FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n);
            let strength: i64 = sailing.iter().map(|u| cost(u)).sum();
            let facing = self.opposition(s, centre);
            if facing * 10 > strength * 13 && !centre.within_xz(post, fx(900)) {
                log::debug!("{} min: P{me} fleet of {} ({strength}) falls back from {facing}", s.minutes, sailing.len());
                out.push(Command::Order { player: me, units: self.fleet.clone(), order: Order::Move(post), queue: false });
                self.fleet.clear();
                self.fleet_repelled = (facing, now);
                self.note_navy_setback(s, "fell back from a stronger defence");
                self.last_fleet_attack = now;
                self.fleet_anchor = None;
                return;
            }
            // Held in one place for long, shooting without wearing anything down (at what it
            // can't hit, up a bank or over a ridge): give the place up for a while, pull back
            // and go for the next.
            let around: i64 = s.enemies.iter().filter(|e| e.pos.within_xz(centre, fx(700))).map(|e| e.health.to_int()).sum();
            // Wearing something down where it stands: the navy is at work, the streak of failed
            // actions starts over, and a dead-end called on a fleet now getting somewhere is
            // undone.
            if self.fleet_anchor.is_some_and(|(p, _, h)| p.within_xz(centre, fx(160)) && around * 10 < h * 9) {
                if self.navy_dead_end {
                    log::debug!("{} min: P{} navy getting somewhere again after the dead-end: building it again", s.minutes, self.player);
                }
                self.fleet_setbacks = 0;
                self.navy_dead_end = false;
            }
            if self.fleet_anchor.is_none_or(|(p, _, h)| !p.within_xz(centre, fx(160)) || around * 10 < h * 9) {
                self.fleet_anchor = Some((centre, now, around));
            }
            let stalled = self.fleet_anchor.is_some_and(|(_, t, _)| now > t + 45 * SECOND) && sailing.iter().all(|u| !u.orders.is_empty());
            if stalled {
                let aim = sailing.iter().find_map(|u| match u.orders.front() {
                    Some(Order::Fight(p)) => Some(*p),
                    _ => None,
                });
                self.fleet_avoid.push((centre, now + 3 * MINUTE));
                self.fleet_avoid.extend(aim.map(|p| (p, now + 3 * MINUTE)));
                self.note_navy_setback(s, "stalled wearing nothing down");
                self.fleet_anchor = None;
                let back = centre + (post - centre).xz().normalize().scale(fx(500));
                let probe = sailing[0];
                let next = self.naval_target(sim, s, centre, probe).or_else(|| {
                    let sub = self.torpedo_probe(sim, &sailing)?;
                    self.naval_target(sim, s, centre, sub)
                });
                log::debug!("{} min: P{me} fleet of {} stalled at ({}, {}), moves on", s.minutes, sailing.len(), centre.x.to_int(), centre.z.to_int());
                let all: Vec<UnitId> = sailing.iter().map(|u| u.id).collect();
                out.push(Command::Order { player: me, units: all.clone(), order: Order::Move(back), queue: false });
                match next {
                    Some((t, ttype)) => {
                        let units: Vec<UnitId> = sailing.iter().copied().filter(|u| ttype == usize::MAX || self.ground_target_range(sim, u, ttype, t).is_some()).map(|u| u.id).collect();
                        out.push(Command::Order { player: me, units, order: Order::Fight(t), queue: true })
                    }
                    None => {
                        out.push(Command::Order { player: me, units: all, order: Order::Move(post), queue: true });
                        self.fleet.clear();
                    }
                }
                return;
            }
            let joiners: Vec<&Unit> = home.iter().copied().filter(|u| u.orders.is_empty() && self.ship_reaches(sim, u, centre)).collect();
            let joining: i64 = joiners.iter().map(|u| cost(u)).sum();
            if !joiners.is_empty() && facing * 3 < strength * 2 && (joiners.len() >= 2 || joining * 3 >= strength) {
                let units: Vec<UnitId> = joiners.iter().map(|u| u.id).collect();
                log::debug!("{} min: P{me} sends {} more ships to the fleet", s.minutes, units.len());
                self.fleet.extend(&units);
                out.push(Command::Order { player: me, units, order: Order::Fight(centre), queue: false });
            }
            let idle: Vec<&Unit> = sailing.iter().copied().filter(|u| u.orders.is_empty()).collect();
            // Arrived and nothing to shoot at: the place is cleared (for a while).
            if idle.len() * 2 >= sailing.len() && facing == 0 && !self.enemy_buildings.iter().any(|(_, p, _, _)| p.within_xz(centre, fx(500))) {
                // A strike that arrives to find nothing to shoot is a wasted strike. A spot new to
                // the cleared list (not cleared within the last few minutes) counts against the
                // navy; the streak still resets the moment the fleet wears something down, so a
                // navy that finds its mark again is not held dead-ended.
                let fresh = !self.cleared.iter().any(|(p, until)| now < *until && p.within_xz(centre, fx(400)));
                self.cleared.push((centre, now + 3 * MINUTE));
                if fresh {
                    self.note_navy_setback(s, "arrived to find nothing to shoot");
                }
            }
            if let Some(&probe) = idle.first() {
                match self.naval_target(sim, s, centre, probe).or_else(|| {
                    let sub = self.torpedo_probe(sim, &idle)?;
                    self.naval_target(sim, s, centre, sub)
                }) {
                    Some((target, ttype)) => {
                        let units: Vec<UnitId> = idle.iter().filter(|u| self.ship_reaches(sim, u, target) && (ttype == usize::MAX || self.ground_target_range(sim, u, ttype, target).is_some())).map(|u| u.id).collect();
                        if !units.is_empty() {
                            out.push(Command::Order { player: me, units, order: Order::Fight(target), queue: false });
                        }
                    }
                    None => {
                        let units: Vec<UnitId> = idle.iter().map(|u| u.id).collect();
                        self.fleet.retain(|id| !units.contains(id));
                        out.push(Command::Order { player: me, units, order: Order::Move(post), queue: false });
                    }
                }
            }
        }

        // 4. Idle ships at home wait off the yard.
        if (now / THINK_TICKS) % 16 != me as u64 % 16 {
            return;
        }
        let near = gathered_within(sim, home.len());
        let gather: Vec<UnitId> = home.iter().filter(|u| u.orders.is_empty() && !u.pos.within_xz(post, near) && self.ship_reaches(sim, u, post)).map(|u| u.id).collect();
        if !gather.is_empty() {
            out.push(Command::Order { player: me, units: gather, order: Order::Move(post), queue: false });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship(slot: u32, worth: i64, naval: bool, owner: u8) -> (UnitId, i64, u64, bool, u8) {
        (UnitId { slot, generation: 0 }, worth, 0, naval, owner)
    }

    #[test]
    fn fleet_strike_measure_is_per_opponent_and_releases_at_cap() {
        assert_eq!(largest_enemy_navy(&[ship(0, 300, true, 1), ship(1, 200, true, 1), ship(2, 500, true, 2), ship(3, 900, false, 3)]), 500, "the strongest single enemy navy, not all of them added together");
        assert_eq!(largest_enemy_navy(&[]), 0);
        assert_eq!(fleet_strike_threshold(1600, 500, 0, false), 650, "below the cap, wait for a real edge");
        assert_eq!(fleet_strike_threshold(1600, 500, 0, true), 533, "at the cap, a fleet at parity can break the deadlock");
    }
}
