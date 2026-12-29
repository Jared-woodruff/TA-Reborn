//! The military: home defence against raids, attack waves, the air wing, the commander
//! and missile silos.

use super::*;

use rustc_hash::{FxHashMap, FxHashSet};

/// Squares (as a shift of px: 256) concentrated fire looks for targets in.
const FOCUS_SQUARE_SHIFT: i64 = 8;

/// A wave gathering before it goes in: idle units wait at several posts (the rally point,
/// outlying extractor fields), and sent from there straight at the target they would arrive
/// one post at a time, to be beaten one group after another. Its units, where they gather,
/// and since when.
#[derive(Clone)]
pub(crate) struct Muster {
    pub(crate) units: Vec<UnitId>,
    pub(crate) at: FxVec3,
    pub(crate) since: u64,
}

/// A wave whose units stand further apart than this (px) gathers first.
const MUSTER_SPREAD: i64 = 450;

/// How often idle attackers go out to search for what is left of a beaten enemy, in how many parties
/// at most and of how many units; how many places a round of one has, how far apart those are, and how
/// long a place searched is left out of the next.
const SEARCH_EVERY: u64 = 2 * MINUTE;
const SEARCH_PARTIES: usize = 4;
const SEARCH_PARTY: usize = 6;
const SEARCH_STOPS: usize = 8;
const SEARCH_APART: i64 = 400;
const SEARCHED_FOR: u64 = 8 * MINUTE;

/// A unit hurt within this window is still reacting; enemies within this radius of it are
/// local threats for nearby backup.
const LOCAL_ATTACK_WINDOW: u64 = 8 * SECOND;
const LOCAL_ATTACK_RADIUS: i64 = 600;
/// Bound the per-think local scan in very large battles; in-range return fire is the engine's
/// job and needs none of this.
const LOCAL_RESPONSE_LIMIT: usize = 48;
const LOCAL_SUPPORT_RADIUS: i64 = 500;
const LOCAL_SUPPORT_MAX: usize = 2;
const LOCAL_HOLD: u64 = 20 * SECOND;

/// Whether a combat unit is due to fall back under the TA42AI retreat rule: a badly hurt unit in
/// an unfavourable zone, or one still inside its hold period after a retreat.
pub(crate) fn ta42ai_retreat_due(hp_pct: i64, bad_zone: bool, known_until: Option<u64>, now: u64) -> bool {
    match known_until {
        Some(until) => hp_pct < 90 && now < until,
        None => hp_pct < 55 && bad_zone,
    }
}

/// An air strike under way: its targets and planes with their worth, and when it began.
#[derive(Clone)]
pub(crate) struct AirStrike {
    pub(crate) targets: Vec<(UnitId, i64)>,
    pub(crate) planes: Vec<(UnitId, i64)>,
    pub(crate) started: u64,
}

/// The commander's fight with what is armed and in reach of its gun: since when, when something was
/// last there, and until when it is kept from work for it.
#[derive(Clone, Default)]
pub(crate) struct Fight {
    pub(crate) began: u64,
    pub(crate) seen: u64,
    pub(crate) until: u64,
}

impl SkirmishAi {
    // ---- Army ---------------------------------------------------------------------------------

    /// Enemy raiders near our buildings or base, grouped: (position, strength).
    pub(crate) fn threats(&self, sim: &Battle, s: &Survey) -> Vec<(FxVec3, i64)> {
        let mut clusters: Vec<(FxVec3, i64)> = Vec::new();
        for e in &s.enemies {
            let i = &self.info[e.type_id];
            if !e.is_complete() || i.kind == Locomotion::Air || sim.unit_type(e).locomotion == Locomotion::Static {
                continue;
            }
            let armed = i.ground_dps > 0;
            if !armed && i.role != Role::Builder {
                continue;
            }
            let ours = e.pos.within_xz(self.base, fx(1000)) || self.presence.around(e.pos, 300) > 0;
            if !ours && self.ally_presence.around(e.pos, 300) == 0 {
                continue;
            }
            let w = if armed { i.worth } else { i.worth / 4 };
            let w = if ours { w } else { w / 2 };
            match clusters.iter_mut().find(|(p, _)| p.within_xz(e.pos, fx(500))) {
                Some(c) => c.1 += w,
                None => clusters.push((e.pos, w)),
            }
        }
        clusters.sort_by_key(|&(p, w)| (Reverse(w), p.x.0, p.z.0));
        clusters
    }

    /// What a fight at `pos` would be against: the enemy's units in sight within 700 of it (a
    /// raid's, an ally's call's, a hurt unit's attackers'), by type and place, one of each type
    /// on land, in the water and under it (what decides whether a weapon reaches it).
    pub(crate) fn sighted_near(&self, sim: &Battle, s: &Survey, pos: FxVec3) -> Vec<(usize, FxVec3)> {
        let mut kinds: Vec<(usize, bool, bool, FxVec3)> = Vec::new();
        for e in s.enemies.iter().filter(|e| e.is_complete() && e.pos.within_xz(pos, fx(700))) {
            let (wet, under) = (sim.in_water_at(e.type_id, e.pos), sim.submerged_at(e.type_id, e.pos));
            if !kinds.iter().any(|&(t, w, u, _)| (t, w, u) == (e.type_id, wet, under)) {
                kinds.push((e.type_id, wet, under, e.pos));
            }
        }
        kinds.into_iter().map(|(t, _, _, p)| (t, p)).collect()
    }

    /// TA42AI local threat feed: own units hurt since the last think, with the visible enemy
    /// strength around them. The existing raid/defence dispatch turns these into nearby backup;
    /// the local response pass below then gives explicit attack orders to out-of-range threats.
    pub(crate) fn local_attack_threats(&self, sim: &Battle, s: &Survey) -> Vec<(FxVec3, i64)> {
        if !self.ta42ai.ta42ai || s.ceasefire {
            return Vec::new();
        }
        let me = self.player;
        let mut out: Vec<(FxVec3, i64)> = Vec::new();
        for &(id, when) in &self.under_attack {
            if s.now >= when + LOCAL_ATTACK_WINDOW {
                continue;
            }
            let Some(u) = sim.unit(id) else { continue };
            if u.dead || u.owner != me {
                continue;
            }
            let strength: i64 = s
                .enemies
                .iter()
                .filter(|e| {
                    // (The cheap checks first: what is seen asks the game.)
                    e.is_complete()
                        && e.pos.within_xz(u.pos, fx(LOCAL_ATTACK_RADIUS))
                        && (self.info[e.type_id].ground_dps > 0 || self.info[e.type_id].air_dps > 0)
                        && sim.seen_by(e, me) == Seen::Visible
                })
                .map(|e| self.info[e.type_id].worth)
                .sum();
            if strength <= 0 {
                continue;
            }
            if let Some(cluster) = out.iter_mut().find(|(p, _)| p.within_xz(u.pos, fx(500))) {
                if strength > cluster.1 {
                    cluster.1 = strength;
                    cluster.0 = u.pos;
                }
            } else {
                out.push((u.pos, strength));
            }
        }
        out.sort_by_key(|&(p, w)| (Reverse(w), p.x.0, p.z.0));
        out
    }

    pub(crate) fn run_army(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let now = s.now;
        let me = self.player;
        self.raid_logged.retain(|&(_, t)| now < t + 20 * SECOND);
        self.answer_logged.retain(|&(_, t)| now < t + 20 * SECOND);
        self.attacking.retain(|&id| sim.unit(id).is_some_and(|u| !u.dead && u.owner == me));
        self.defending.retain(|&(id, until, _)| now < until && sim.unit(id).is_some_and(|u| !u.dead && u.owner == me));
        // (TA42AI already ran its repairs before the builders' jobs this think.)
        if self.p.micro && !self.ta42ai.ta42ai {
            self.run_repairs(sim, s, out);
        }
        let retreating = self.run_ta42ai_retreat(sim, s, out);
        if self.ta42ai.ta42ai && !s.ceasefire {
            self.ta42ai_recall_to_home(sim, s, out);
        }
        // (Who is doing what, looked up by unit: an army of thousands is asked about each.)
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let mending = |id: UnitId| repairing.contains(&id);
        // Units waiting for a transport or set down across the water are the lift's.
        let carried: FxHashSet<UnitId> = self.landed.iter().copied().chain(self.riders.iter().map(|r| r.unit)).collect();
        let lifted = |id: UnitId| carried.contains(&id);
        let fleet: FxHashSet<UnitId> = self.fleet.iter().copied().collect();
        let mut attacking: FxHashSet<UnitId> = self.attacking.iter().copied().collect();
        let mut defending: FxHashSet<UnitId> = self.defending.iter().map(|d| d.0).collect();
        let ta42ai_held: FxHashSet<UnitId> = self.ta42ai_held_units();

        // 1. Meet raids with the nearest home units (enough of them to win); an ally's call to
        // defend a spot first, with what we see of the enemy there (or enough to hold it). (None
        // in a ceasefire: the enemy's scouts do no harm, and chased about they took it for an
        // attack.)
        let mut threats = if s.ceasefire { Vec::new() } else { self.threats(sim, s) };
        if self.ta42ai.ta42ai && !s.ceasefire {
            for (p, strength) in self.ta42ai_zone_threats(s) {
                if !threats.iter().any(|(q, _)| q.within_xz(p, fx(500))) {
                    threats.push((p, strength));
                }
            }
            for (p, strength) in self.local_attack_threats(sim, s) {
                if !threats.iter().any(|(q, _)| q.within_xz(p, fx(500))) {
                    threats.push((p, strength));
                }
            }
            threats.sort_by_key(|&(p, strength)| (Reverse(strength), p.x.0, p.z.0));
        }
        let asked = self.requests.defend.filter(|r| now < r.until && !s.ceasefire);
        if let Some(r) = asked {
            let seen: i64 = s.enemies.iter().filter(|e| e.is_complete() && e.pos.within_xz(r.at, fx(700))).map(|e| self.info[e.type_id].worth).sum();
            threats.retain(|(p, _)| !p.within_xz(r.at, fx(500)));
            threats.insert(0, (r.at, seen.max(400)));
        }
        // Raiders at our base too many for what we have at home: our allies are called.
        if let Some(&(pos, strength)) = threats.iter().find(|(p, _)| asked.is_none_or(|r| r.at != *p)) {
            let home: i64 = s.army.iter().filter(|u| !attacking.contains(&u.id) && dist(u.pos, pos) < 2600).map(|u| self.info[u.type_id].cost).sum();
            if !self.raid_logged.iter().any(|&(p, t)| now < t + 8 * SECOND && p.within_xz(pos, fx(300))) {
                log::debug!("{} min: P{me} raided ({strength}) at ({}, {}), {home} at home", s.minutes, pos.x.to_int(), pos.z.to_int());
                self.raid_logged.push((pos, now));
            }
            self.call_for_help(sim, now, pos, strength, home, out);
        }
        for (pos, strength) in threats.into_iter().take(3) {
            let ally_call = asked.is_some_and(|r| r.at == pos);
            let need = strength * 3 / 2 + 50;
            // Units already on their way count; the quickest to arrive go next.
            let mut have: i64 = self.defending.iter().filter(|d| d.2.within_xz(pos, fx(600))).filter_map(|d| sim.unit(d.0)).map(|u| self.info[u.type_id].cost).sum();
            if have >= need {
                continue;
            }
            let eta = |u: &Unit| dist(u.pos, pos) * 1000 / self.info[u.type_id].speed.0.max(1) * 65536 / 1000;
            let fit = |u: &Unit| if self.ta42ai.ta42ai { self.ta42ai_defender_fit(u, pos) } else { 0 };
            // (Not those falling back to recover, TA42AI's: a fight ordered now would undo it.)
            let mut cands: Vec<(i64, i64, UnitId, i64)> = s
                .army
                .iter()
                .filter(|u| Some(u.id) != self.ground_scout && !attacking.contains(&u.id) && !ta42ai_held.contains(&u.id) && !fleet.contains(&u.id) && !defending.contains(&u.id) && !retreating.contains(&u.id) && !mending(u.id) && !lifted(u.id) && dist(u.pos, pos) < if ally_call { 9000 } else { 2600 })
                .map(|u| (fit(u), eta(u), u.id, self.info[u.type_id].cost))
                .collect();
            if pos.within_xz(self.base, fx(900)) {
                // The base itself: call back attackers that are still close.
                cands.extend(s.army.iter().filter(|u| attacking.contains(&u.id) && dist(u.pos, pos) < 1800).map(|u| (fit(u), eta(u), u.id, self.info[u.type_id].cost)));
            }
            // Only those with a weapon for something of the enemy's there: no tanks sent at an
            // enemy under the water, nor anti-aircraft guns at tanks. (Seeing nothing of the
            // enemy's there, at a spot an ally asked us to defend, any go.)
            let there = if cands.is_empty() { Vec::new() } else { self.sighted_near(sim, s, pos) };
            if !there.is_empty() {
                // (By type: what a unit can hit does not depend on where it stands now.)
                let mut able: Vec<(usize, bool)> = Vec::new();
                cands.retain(|c| {
                    let Some(u) = sim.unit(c.2) else { return false };
                    if let Some(&(_, can)) = able.iter().find(|a| a.0 == u.type_id) {
                        return can;
                    }
                    let can = there.iter().any(|&(t, p)| self.can_hit_at(sim, u, t, p));
                    able.push((u.type_id, can));
                    can
                });
            }
            // TA42AI answers a zone's dominant threat first (anti-air against aircraft, ground
            // fire against ground forces), then the quickest; other personas keep their order.
            cands.sort_unstable_by_key(|&(fit, eta, id, _)| (Reverse(fit), eta, id));
            // (Whether we had any at all: none that can get there is another answer.)
            let had = !cands.is_empty();
            let mut sent = Vec::new();
            for (_, _, id, cost) in cands {
                if have >= need {
                    break;
                }
                let Some(u) = sim.unit(id) else { continue };
                if !self.unit_reaches(sim, u, pos) {
                    continue;
                }
                have += cost;
                sent.push(id);
            }
            // Sending a few at a time only feeds them to the raiders one by one: away from
            // the base, go with enough or not at all (an ally who asked gets half of that).
            if sent.is_empty() || have < need && !pos.within_xz(self.base, fx(900)) && !(ally_call && have * 2 >= need) {
                if ally_call && let Some(r) = self.requests.defend.as_mut().filter(|r| !r.answered) {
                    r.answered = true;
                    let reached = sent.len();
                    self.answers.push(if had && reached == 0 { Answer::CannotReach { to: r.from } } else { Answer::CannotDefend { to: r.from } });
                }
                continue;
            }
            if ally_call && let Some(r) = self.requests.defend.as_mut().filter(|r| !r.answered) {
                r.answered = true;
                self.answers.push(Answer::Defending { to: r.from });
            }
            let going: FxHashSet<UnitId> = sent.iter().copied().collect();
            self.attacking.retain(|id| !going.contains(id));
            attacking.retain(|id| !going.contains(id));
            self.defending.extend(sent.iter().map(|&id| (id, now + if ally_call { 45 } else { 25 } * SECOND, pos)));
            defending.extend(sent.iter().copied());
            if !self.answer_logged.iter().any(|&(p, t)| now < t + 5 * SECOND && p.within_xz(pos, fx(300))) {
                log::debug!("{} min: P{me} answers a raid of {strength} at ({}, {}) with {} units ({have})", s.minutes, pos.x.to_int(), pos.z.to_int(), sent.len());
                self.answer_logged.push((pos, now));
            }
            out.push(Command::Order { player: me, units: sent, order: Order::Fight(pos), queue: false });
        }

        // 2. Attack waves, with the units that can get at the enemy (on an island map the
        // ground units stay home as its guard).
        // (Warships are the fleet's: `run_navy`.)
        let dominant = self.dominant(s);
        // A wave gathering goes in once most of it is there (or it has waited long enough),
        // at a target picked afresh, and not before a ceasefire is over. (Units sent off to meet
        // a raid meanwhile are no longer its.)
        if let Some(m) = self.muster.as_mut() {
            m.units.retain(|&id| !defending.contains(&id) && !repairing.contains(&id) && !retreating.contains(&id) && sim.unit(id).is_some_and(|u| !u.dead && u.owner == me));
        }
        let gathered = self.muster.as_ref().is_some_and(|m| {
            let near = gathered_within(sim, m.units.len());
            let there = m.units.iter().filter_map(|&id| sim.unit(id)).filter(|u| u.pos.within_xz(m.at, near)).count();
            there * 4 >= m.units.len() * 3 || now > m.since + 40 * SECOND
        });
        if gathered && !s.ceasefire && let Some(m) = self.muster.take() {
            let units: Vec<&Unit> = m.units.iter().filter_map(|&id| sim.unit(id)).collect();
            let finish = if dominant { self.finishing_target(sim, &units) } else { None };
            let asked = self.asked_target(now);
            if let Some(target) = finish.or(asked).or_else(|| self.pick_target(sim, &units)) {
                let strength: i64 = units.iter().map(|u| self.info[u.type_id].cost).sum();
                let own_range = units.iter().map(|u| self.info[u.type_id].range.max(self.info[u.type_id].air_range)).max().unwrap_or(0);
                let forced = dominant || finish.is_some() || asked == Some(target);
                if !self.zone_push_allowed(target, strength, own_range, forced) || (!forced && self.ta42ai.ta42ai && !self.ta42ai_attack_ready(target, &units)) {
                    // Hold: the gathered wave keeps mustering until the zone's balance improves
                    // (or a forced/priority target takes it in).
                    self.muster = Some(m);
                } else {
                let sent: Vec<UnitId> = units.iter().filter(|u| self.unit_reaches(sim, u, target)).map(|u| u.id).collect();
                // (Too few left: they wait at home for the next wave.)
                if sent.len() < 3 && finish.is_none() && self.asked_target(now) == Some(target) {
                    self.cannot_reach_asked();
                }
                if sent.len() >= 3 {
                    log::debug!("{} min: P{me} wave {} of {} units gathered, goes in at ({}, {})", s.minutes, self.wave, sent.len(), target.x.to_int(), target.z.to_int());
                    self.last_attack_tick = now;
                    self.attacking.extend(&sent);
                    attacking.extend(sent.iter().copied());
                    let worth: i64 = sent.iter().filter_map(|&id| sim.unit(id)).map(|u| self.info[u.type_id].cost).sum();
                    self.answer_attack(sim, now, target, worth, out);
                    out.push(Command::Order { player: me, units: sent, order: Order::Fight(target), queue: false });
                }
                }
            }
        }
        let mustering: FxHashSet<UnitId> = self.muster.iter().flat_map(|m| m.units.iter().copied()).collect();
        let home: Vec<&Unit> = s.army.iter().copied().filter(|u| Some(u.id) != self.ground_scout && self.info[u.type_id].kind != Locomotion::Naval && !attacking.contains(&u.id) && !ta42ai_held.contains(&u.id) && !defending.contains(&u.id) && !retreating.contains(&u.id) && !mustering.contains(&u.id) && !mending(u.id) && !lifted(u.id)).collect();
        // Each wave wants more than the last: growing waves, not a trickle.
        let schedule = (self.p.wave_base + self.p.wave_growth * self.wave as i64).min(self.p.wave_base * 4);
        let mut threshold = schedule;
        if self.asked_target(now).is_some() {
            threshold = threshold * 2 / 3;
        }
        if self.difficulty != Difficulty::Easy {
            // Enough to beat the army the enemy has shown lately: a weak enemy is pressed
            // hard, a strong one met in force; but never less than half the wave due.
            threshold = threshold.min((self.enemy_army_value() * 13 / 10).max(schedule / 2));
        }
        let total: i64 = home.iter().map(|u| self.info[u.type_id].cost).sum();
        let enemy = self.nearest_enemy_base(self.base);
        let mobile: Vec<&Unit> = if self.muster.is_none() && !s.peace && total * 2 >= threshold && now >= self.last_attack_tick + self.p.wave_cooldown {
            home.iter().copied().filter(|u| enemy.is_none_or(|e| self.unit_reaches(sim, u, e))).collect()
        } else {
            Vec::new()
        };
        let strength: i64 = mobile.iter().map(|u| self.info[u.type_id].cost).sum();
        // On an island map only the units that can cross (hovercraft, gunships) attack:
        // don't wait for a full-size wave of them.
        let threshold = if strength * 2 < total { threshold / 2 } else { threshold };
        if strength >= threshold && total >= threshold {
            // Keep a home guard when raiders have been around lately.
            let raided = self.alerts.iter().any(|(p, t)| now < t + 60 * SECOND && !p.within_xz(self.base, fx(200)));
            let keep = if raided && !dominant { strength / 5 } else { 0 };
            // Far stronger: go for what ends the game (factories, the Commander).
            let target = if dominant { self.finishing_target(sim, &mobile) } else { None };
            let target_was_finishing = target;
            let target = target.or_else(|| self.asked_target(now)).or_else(|| self.pick_target(sim, &mobile));
            if target.is_none() && self.attacking.is_empty() {
                self.search_parties(sim, s, &mobile, out);
            }
            if let Some(target) = target {
                let own_range = mobile.iter().map(|u| self.info[u.type_id].range.max(self.info[u.type_id].air_range)).max().unwrap_or(0);
                let forced = dominant || target_was_finishing.is_some() || self.asked_target(now) == Some(target);
                if !self.zone_push_allowed(target, strength, own_range, forced) || (!forced && self.ta42ai.ta42ai && !self.ta42ai_attack_ready(target, &mobile)) {
                    // Hold at home: the wave keeps gathering until the zone's balance improves.
                } else {
                let mut by_home: Vec<(i64, &Unit)> = mobile.iter().map(|u| (dist(u.pos, self.base), *u)).collect();
                by_home.sort_by_key(|(d, u)| (*d, u.id.slot));
                let mut kept = 0;
                let mut sent = Vec::new();
                for (_, u) in by_home {
                    if kept < keep {
                        kept += self.info[u.type_id].cost;
                        continue;
                    }
                    if self.unit_reaches(sim, u, target) {
                        sent.push(u.id);
                    }
                }
                // (Too few reach where an ally asked: they hear so, and the waves go where they
                // can; the next wave picks its own target.)
                if sent.len() < 3 && target_was_finishing.is_none() && self.asked_target(now) == Some(target) {
                    self.cannot_reach_asked();
                }
                if sent.len() >= 3 {
                    // Spread over the guard posts: they gather at the rally point first (not on
                    // Easy, whose waves are there to be beaten one by one). In a ceasefire's last
                    // seconds they gather there, all of them, to go in as it ends; with nowhere
                    // to gather, the wave waits at home for its end.
                    let group: Vec<FxVec3> = sent.iter().filter_map(|&id| sim.unit(id)).map(|u| u.pos).collect();
                    let n = group.len().max(1) as i64;
                    let sum = group.iter().fold(FxVec3::ZERO, |a, &p| a + p);
                    let centre = FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n);
                    let rally = self.rally;
                    let spread = group.iter().any(|p| !p.within_xz(centre, fx(MUSTER_SPREAD)));
                    let gather = (s.ceasefire || spread && self.difficulty != Difficulty::Easy) && !rally.within_xz(target, fx(600))
                        && sent.iter().filter_map(|&id| sim.unit(id)).all(|u| self.unit_reaches(sim, u, rally));
                    if gather || !s.ceasefire {
                        log::debug!("{} min: P{me} wave {} of {} units (strength {strength}, kept {kept}) at ({}, {}){}", s.minutes, self.wave + 1, sent.len(), target.x.to_int(), target.z.to_int(), if s.ceasefire { ", gathering for the ceasefire's end" } else { "" });
                        self.wave += 1;
                        self.last_attack_tick = now;
                        if gather {
                            self.muster = Some(Muster { units: sent.clone(), at: rally, since: now });
                            out.push(Command::Order { player: me, units: sent, order: Order::Fight(rally), queue: false });
                        } else {
                            self.attacking.extend(&sent);
                            self.answer_attack(sim, now, target, strength, out);
                            out.push(Command::Order { player: me, units: sent, order: Order::Fight(target), queue: false });
                        }
                    }
                }
                }
            }
        }

        // (Those just sent, to the attack or to gather first, are home no longer: what follows
        // in this think must not take their orders back, nor count them twice.)
        let home: Vec<&Unit> = home.into_iter().filter(|u| !self.attacking.contains(&u.id) && !ta42ai_held.contains(&u.id) && !self.muster.as_ref().is_some_and(|m| m.units.contains(&u.id))).collect();

        // 3. Keep the attack pushing: idle attackers go for the next target near them.
        if (now / THINK_TICKS) % 20 == self.player as u64 % 20 && !self.attacking.is_empty() {
            let group: Vec<&Unit> = self.attacking.iter().filter_map(|&id| sim.unit(id)).collect();
            let n = group.len().max(1) as i64;
            let sum = group.iter().fold(FxVec3::ZERO, |a, u| a + u.pos);
            let centre = FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n);
            let strength: i64 = group.iter().map(|u| self.info[u.type_id].cost).sum();
            // Outmatched: fall back and gather again (a dominant army only when badly so).
            let facing = self.opposition(s, centre);
            let outmatched = if dominant { facing > strength * 2 } else { facing * 10 > strength * 13 };
            if outmatched && !centre.within_xz(self.base, fx(900)) {
                log::debug!("{} min: P{me} attack of {} units ({strength}) falls back", s.minutes, group.len());
                let rally = self.rally;
                out.push(Command::Order { player: me, units: self.attacking.clone(), order: Order::Move(rally), queue: false });
                self.attacking.clear();
                self.last_attack_tick = now;
            }
            // Units ready at home join a push that is going well instead of waiting for the next
            // wave (all but a guard when the enemy is beaten).
            let guard = if dominant { 0 } else { home.len() / 3 };
            let joiners: Vec<&Unit> = home.iter().skip(guard).copied().filter(|u| u.orders.is_empty() && self.unit_reaches(sim, u, centre)).collect();
            // In a body, not one by one (units arriving alone are picked off on the way).
            let body = joiners.len() >= 4 || joiners.iter().map(|u| self.info[u.type_id].cost).sum::<i64>() * 3 >= strength;
            let joiners: Vec<UnitId> = joiners.iter().map(|u| u.id).collect();
            if body && facing * 3 < strength * 2 {
                log::debug!("{} min: P{me} sends {} more units to the attack", s.minutes, joiners.len());
                self.attacking.extend(&joiners);
                out.push(Command::Order { player: me, units: joiners, order: Order::Fight(centre), queue: false });
            }
            let idle: Vec<&Unit> = self.attacking.iter().filter_map(|&id| sim.unit(id)).filter(|u| u.orders.is_empty()).collect();
            // Arrived and nothing to fight: the place is cleared (for a while).
            if idle.len() * 2 >= group.len() && facing == 0 && !self.enemy_buildings.iter().any(|(_, p, _, _)| p.within_xz(centre, fx(400))) {
                self.cleared.push((centre, now + 3 * MINUTE));
            }
            if !idle.is_empty() {
                let finish = if dominant { self.finishing_target(sim, &idle) } else { None };
                let target = finish
                    .or_else(|| self.priority_target(sim, centre, idle[0]))
                    .or_else(|| self.weak_target(sim, centre, idle[0], strength, false))
                    .or_else(|| self.nearest_target(sim, centre, idle[0]));
                if let Some(target) = target {
                    let units: Vec<UnitId> = idle.iter().filter(|u| self.unit_reaches(sim, u, target)).map(|u| u.id).collect();
                    if !units.is_empty() {
                        out.push(Command::Order { player: me, units, order: Order::Fight(target), queue: false });
                    }
                } else {
                    self.search_parties(sim, s, &idle, out);
                }
            }
        }

        // Local response: hurt units turn on the visible enemy threatening them; nearby units
        // join, and the raid dispatch above has already sent home units when the threat is near.
        let local_attacking: FxHashSet<UnitId> = attacking.iter().copied().chain(ta42ai_held.iter().copied()).collect();
        self.run_local_response(sim, s, out, &local_attacking, &retreating, &mut defending);

        // 4. Idle home units wait at the guard posts (spread by unit), anti-aircraft at its own
        // (`post_anti_air`: the rally point, and the parts of our economy short of cover from the
        // air while aircraft threaten; fighters on patrol over them).
        if (now / THINK_TICKS).is_multiple_of(8) {
            let rally = self.rally;
            let posts = if self.posts.is_empty() { vec![rally] } else { self.posts.clone() };
            let mut gather: Vec<(FxVec3, Vec<UnitId>)> = posts.iter().map(|&p| (p, Vec::new())).collect();
            // (How near counts as at a post: a formation of those waiting there stands wider.)
            let mut at_post = vec![0usize; posts.len()];
            for u in home.iter() {
                at_post[u.id.slot as usize % posts.len()] += 1;
            }
            for u in home.iter() {
                let k = u.id.slot as usize % posts.len();
                let post = posts[k];
                if u.orders.is_empty() && !u.pos.within_xz(post, gathered_within(sim, at_post[k])) && !defending.contains(&u.id) && self.unit_reaches(sim, u, post) {
                    gather[k].1.push(u.id);
                }
            }
            for (post, units) in gather {
                if !units.is_empty() {
                    out.push(Command::Order { player: me, units, order: Order::Move(post), queue: false });
                }
            }
            self.post_anti_air(sim, s, out);
        }
        // (Not in a ceasefire: its orders to attack would fire, to no harm, on an enemy scout
        // passing by.)
        if self.p.micro && !s.ceasefire {
            self.focus_fire(sim, s, out);
        }
        if !s.ceasefire {
            self.clear_blocked_attack_orders(sim, s, out);
        }
    }

    // ---- Battle handling ------------------------------------------------------------------------

    /// TA42AI-style retreat with hysteresis: a badly hurt unit standing in a zone whose enemy threat
    /// outweighs the friendly threat there falls back to the rally point (ships to the naval
    /// post), is dropped from the attack/muster lists, and stays out until it has recovered
    /// (90% health) or its hold time has passed. The hold time and the health bounds prevent an
    /// attack/retreat oscillation; units already repairing or on mission control are left alone.
    pub(crate) fn run_ta42ai_retreat(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) -> FxHashSet<UnitId> {
        let now = s.now;
        let me = self.player;
        let rally = self.rally;
        let post = self.naval.as_ref().map_or(rally, |n| n.post);
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let mut keep: Vec<(UnitId, u64)> = Vec::new();
        let mut send: Vec<UnitId> = Vec::new();
        for u in &s.army {
            if Some(u.id) == self.ground_scout || repairing.contains(&u.id) || u.carried_by.is_some() {
                continue;
            }
            let i = &self.info[u.type_id];
            if i.commander {
                continue;
            }
            let max = u.max_health(sim.unit_type(u));
            let hp_pct = if max > Fx::ZERO { (u.health.clamp(Fx::ZERO, max) * 100i64 / max).to_int().clamp(0, 100) } else { 100 };
            let bad_zone = self
                .zones
                .zone_at(u.pos)
                .and_then(|zi| self.zones.zone(zi))
                .is_some_and(|z| z.enemy_threat() > 0 && z.enemy_threat() * 2 > z.own_threat().max(1));
            let known = self.ta42ai_retreat.iter().find(|&&(id, _)| id == u.id).copied();
            let should = ta42ai_retreat_due(hp_pct, bad_zone, known.map(|k| k.1), now);
            if !should {
                continue;
            }
            let until = known.map_or(now + 30 * SECOND, |k| k.1);
            keep.push((u.id, until));
            send.push(u.id);
        }
        let going: FxHashSet<UnitId> = send.iter().copied().collect();
        self.attacking.retain(|id| !going.contains(id));
        self.defending.retain(|d| !going.contains(&d.0));
        self.fleet.retain(|id| !going.contains(id));
        if let Some(m) = self.muster.as_mut() {
            m.units.retain(|id| !going.contains(id));
        }
        for &id in &send {
            let Some(u) = sim.unit(id) else { continue };
            let home = if self.info[u.type_id].kind == Locomotion::Naval { post } else { rally };
            if !self.unit_reaches(sim, u, home) {
                continue;
            }
            if !matches!(u.orders.front(), Some(Order::Move(p)) if *p == home) {
                out.push(Command::Order { player: me, units: vec![id], order: Order::Move(home), queue: false });
            }
        }
        self.ta42ai_retreat = keep;
        going
    }

    /// How far a hurt unit looks for the enemy that is shooting it.
    fn local_scan(&self, u: &Unit) -> i64 {
        let i = &self.info[u.type_id];
        (i.range.max(i.air_range) + 250).clamp(400, 1000)
    }

    /// Whether `u` can shoot `e` at all (its weapons favour the right layer and, for a
    /// ground target, can reach it where it stands: a surface gun cannot hit a submarine).
    fn can_local_hit(&self, sim: &Battle, u: &Unit, e: &Unit) -> bool {
        let i = &self.info[u.type_id];
        if self.info[e.type_id].kind == Locomotion::Air { i.air_dps > 0 } else {
            i.ground_dps > 0 && self.ground_target_range(sim, u, e.type_id, e.pos).is_some()
        }
    }

    /// Whether `u` has a weapon for a unit of type `target` standing at `pos`, one in sight or a
    /// building remembered: whether a group it goes with can fight there. As
    /// [`Self::can_local_hit`] asks, but of `u` out of the water ([`Self::ground_reach`]): one
    /// fording a river on its way cannot fire yet, but will from the far bank.
    pub(crate) fn can_hit_at(&self, sim: &Battle, u: &Unit, target: usize, pos: FxVec3) -> bool {
        let i = &self.info[u.type_id];
        if self.info[target].kind == Locomotion::Air { i.air_dps > 0 } else {
            i.ground_dps > 0 && self.ground_reach(sim, u, target, pos, false).is_some()
        }
    }

    /// Whether `u` carries a weapon that can damage a target under water (a deposit there
    /// stands for an underwater extractor; wave targeting must not send a surface gun at it).
    fn can_hit_underwater(&self, sim: &Battle, u: &Unit) -> bool {
        let t = sim.unit_type(u);
        let not_submerged = !sim.submerged(u);
        t.weapons.iter().flatten().any(|&wid| {
            let w = sim.weapon_types.get(wid);
            w.hits_ground && w.water && (w.def.fire_submersed || not_submerged)
        })
    }

    /// Whether the unit already has a visible, local enemy as its attack target. Keeps the
    /// pass from switching a unit that is already fighting the right fight.
    fn local_current_target(&self, sim: &Battle, s: &Survey, u: &Unit) -> bool {
        let Some(Order::Attack(Target::Unit(t))) = u.orders.front() else { return false };
        let Some(e) = sim.unit(*t) else { return false };
        let d = dist(u.pos, e.pos);
        let radius = sim.unit_type(e).radius.to_int();
        let in_range = if self.info[e.type_id].kind == Locomotion::Air {
            self.info[u.type_id].air_range > 0 && d <= self.info[u.type_id].air_range + radius + 24
        } else {
            self.ground_target_range(sim, u, e.type_id, e.pos).is_some_and(|range| d <= range.to_int() + radius + 24)
        };
        !e.dead
            && e.owner != self.player
            && sim.seen_by(e, self.player) == Seen::Visible
            && self.can_local_hit(sim, u, e)
            && in_range
            && sim.clear_shot(u, Target::Unit(e.id))
            && s.enemies.iter().any(|x| x.id == e.id)
    }

    /// The visible local enemy most likely to be the attacker: one that can shoot `u` first,
    /// then the nearest, then the most valuable.
    fn local_offender(&self, sim: &Battle, s: &Survey, u: &Unit) -> Option<UnitId> {
        let scan = self.local_scan(u);
        let ur = sim.unit_type(u).radius.to_int();
        // (Who shoots first, then the nearest, then the most valuable, then the lowest id.)
        type Rank = (i32, i64, Reverse<i64>, u32);
        let mut best: Option<(Rank, UnitId)> = None;
        for e in &s.enemies {
            if !e.is_complete() || e.owner == self.player {
                continue;
            }
            // (The distance first: what is seen, and a clear shot above all, ask the game, of
            // every enemy in sight across the map.)
            let d = dist(u.pos, e.pos);
            let er = sim.unit_type(e).radius.to_int();
            if d > scan + er || sim.seen_by(e, self.player) != Seen::Visible || !self.can_local_hit(sim, u, e) || !sim.clear_shot(u, Target::Unit(e.id)) || !self.unit_reaches(sim, u, e.pos) {
                continue;
            }
            let ei = &self.info[e.type_id];
            let range = if ei.kind == Locomotion::Air { ei.air_range } else { ei.range };
            let threatens = range > 0 && d <= range + ur + er;
            let key = (if threatens { 0 } else { 1 }, d, Reverse(ei.worth), e.id.slot);
            if best.is_none_or(|(bk, _)| key < bk) {
                best = Some((key, e.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Where a unit was going before local response: its attack order is followed by this, and so is
    /// the attack-move the simulation puts in that order's place once the target is lost, to where it
    /// was last seen.
    fn resume_point(u: &Unit) -> FxVec3 {
        match (u.orders.front(), u.orders.get(1)) {
            (Some(Order::Fight(_) | Order::Attack(Target::Unit(_))), Some(Order::Fight(p))) => *p,
            (Some(Order::Fight(p)), _) => *p,
            _ => u.pos,
        }
    }

    /// TA42AI local retaliation: a unit hurt since the last think picks the local visible
    /// enemy threatening it (including one outside its current weapon range), attacks it, and
    /// queues its previous destination; nearby units are sent with it. This complements the
    /// engine's automatic in-range return fire and the raid dispatch fed by
    /// [`SkirmishAi::local_attack_threats`].
    pub(crate) fn run_local_response(
        &mut self,
        sim: &Battle,
        s: &Survey,
        out: &mut Vec<Command>,
        attacking: &FxHashSet<UnitId>,
        retreating: &FxHashSet<UnitId>,
        defending: &mut FxHashSet<UnitId>,
    ) {
        if !self.ta42ai.ta42ai || s.ceasefire || self.under_attack.is_empty() {
            return;
        }
        let now = s.now;
        let me = self.player;
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let carried: FxHashSet<UnitId> = self.landed.iter().copied().chain(self.riders.iter().map(|r| r.unit)).collect();
        let ordered = ordered_units(out);
        let mut handled: FxHashSet<UnitId> = FxHashSet::default();
        let mut issued = 0usize;
        let mut attacked: Vec<&Unit> = self
            .under_attack
            .iter()
            .filter(|&&(_, when)| now < when + LOCAL_ATTACK_WINDOW)
            .filter_map(|&(id, _)| sim.unit(id))
            .filter(|u| {
                !u.dead
                    && u.owner == me
                    && u.is_complete()
                    && u.carried_by.is_none()
                    && matches!(self.info[u.type_id].role, Role::Combat | Role::AntiAirUnit)
                    && !self.info[u.type_id].commander
                    && Some(u.id) != self.ground_scout
                    && !repairing.contains(&u.id)
                    && !retreating.contains(&u.id)
                    && !carried.contains(&u.id)
            })
            .collect();
        attacked.sort_by_key(|u| {
            let when = self.under_attack.iter().find(|(id, _)| *id == u.id).map_or(0, |(_, t)| *t);
            (Reverse(when), u.id.slot)
        });
        attacked.truncate(LOCAL_RESPONSE_LIMIT);
        for u in attacked {
            if handled.contains(&u.id) || ordered.contains(&u.id) {
                continue;
            }
            if !matches!(u.orders.front(), None | Some(Order::Fight(_)) | Some(Order::Attack(Target::Unit(_)))) || self.local_current_target(sim, s, u) {
                continue;
            }
            let Some(offender) = self.local_offender(sim, s, u) else { continue };
            let current_attack = match u.orders.front() {
                Some(Order::Attack(Target::Unit(t))) => Some(*t),
                _ => None,
            };
            if current_attack != Some(offender) {
                let resume = Self::resume_point(u);
                out.push(Command::Order { player: me, units: vec![u.id], order: Order::Attack(Target::Unit(offender)), queue: false });
                out.push(Command::Order { player: me, units: vec![u.id], order: Order::Fight(resume), queue: true });
                issued += 1;
            }
            handled.insert(u.id);
            if !attacking.contains(&u.id) && !self.defending.iter().any(|d| d.0 == u.id) {
                self.defending.push((u.id, now + LOCAL_HOLD, u.pos));
                defending.insert(u.id);
            }
            let Some(enemy) = sim.unit(offender) else { continue };
            let mut support: Vec<(i64, UnitId)> = s
                .army
                .iter()
                .filter(|c| {
                    c.id != u.id
                        && !handled.contains(&c.id)
                        && !ordered.contains(&c.id)
                        && !c.dead
                        && c.owner == me
                        && c.is_complete()
                        && c.carried_by.is_none()
                        && Some(c.id) != self.ground_scout
                        && matches!(self.info[c.type_id].role, Role::Combat | Role::AntiAirUnit)
                        && !self.info[c.type_id].commander
                        && !repairing.contains(&c.id)
                        && !retreating.contains(&c.id)
                        && !carried.contains(&c.id)
                        && matches!(c.orders.front(), None | Some(Order::Fight(_)) | Some(Order::Attack(Target::Unit(_))))
                        && c.pos.within_xz(u.pos, fx(LOCAL_SUPPORT_RADIUS))
                        && self.can_local_hit(sim, c, enemy)
                        && sim.clear_shot(c, Target::Unit(enemy.id))
                        && self.unit_reaches(sim, c, enemy.pos)
                        && !self.local_current_target(sim, s, c)
                })
                .map(|c| (dist(c.pos, u.pos), c.id))
                .collect();
            support.sort_unstable();
            for (_, id) in support.into_iter().take(LOCAL_SUPPORT_MAX) {
                let Some(c) = sim.unit(id) else { continue };
                let resume = Self::resume_point(c);
                out.push(Command::Order { player: me, units: vec![id], order: Order::Attack(Target::Unit(offender)), queue: false });
                out.push(Command::Order { player: me, units: vec![id], order: Order::Fight(resume), queue: true });
                issued += 1;
                handled.insert(id);
                if !attacking.contains(&id) && !self.defending.iter().any(|d| d.0 == id) {
                    self.defending.push((id, now + LOCAL_HOLD, u.pos));
                    defending.insert(id);
                }
            }
        }
        if issued > 0 && now >= self.local_response_log + 2 * SECOND {
            log::debug!("{} min: P{me} local response: {issued} unit(s) turn on local threats", s.minutes);
            self.local_response_log = now;
        }
    }

    /// Whether the wave at `target` should push in: its strength answers the zone's known threat,
    /// and when the enemy brings indirect fire from further away than our own reach, it should
    /// have a clear superiority before closing. Priority/finishing/dominant attacks are forced.
    pub(crate) fn zone_push_allowed(&self, target: FxVec3, strength: i64, own_range: i64, forced: bool) -> bool {
        if forced {
            return true;
        }
        let Some(zi) = self.zones.zone_at(target) else { return true };
        let Some(z) = self.zones.zone(zi) else { return true };
        if !zones::push_ok(z, strength) {
            return false;
        }
        let indirect = z.enemy_visible[threat::Class::Indirect.index()];
        let visible = z.enemy_visible.iter().fold(0i64, |a, &v| a.saturating_add(v));
        if indirect > 0 && z.enemy_unit_range > own_range.saturating_add(200) && strength < visible.saturating_mul(2) {
            return false;
        }
        true
    }

    /// Badly hurt units leave the fight for the rally point, where a builder mends them (TA
    /// repairs cost nothing, and a unit saved is one not rebuilt); back in service once
    /// nearly whole again.
    pub(crate) fn run_repairs(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let now = s.now;
        let me = self.player;
        let rally = self.rally;
        self.repairing.retain(|&(id, since)| now < since + 3 * MINUTE && sim.unit(id).is_some_and(|u| !u.dead && u.owner == me && u.health * 10 < u.max_health(sim.unit_type(u)) * 9));
        // Ships go back to the naval post (off the shipyard), the rest to the rally point.
        let post = self.naval.as_ref().map(|n| n.post);
        let home_of = |u: &Unit| if self.info[u.type_id].kind == Locomotion::Naval { post } else { Some(rally) };
        let mut leaving: Vec<(UnitId, FxVec3)> = Vec::new();
        let carried: FxHashSet<UnitId> = self.landed.iter().copied().chain(self.riders.iter().map(|r| r.unit)).collect();
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        for u in s.army.iter().chain(s.builders.iter().filter(|_| self.ta42ai.ta42ai)) {
            let Some(home) = home_of(u) else { continue };
            if self.info[u.type_id].commander {
                continue;
            }
            if self.info[u.type_id].kind == Locomotion::Air || u.health * 100 >= u.max_health(sim.unit_type(u)) * 35 || u.pos.within_xz(home, fx(500)) {
                continue;
            }
            if carried.contains(&u.id) {
                continue;
            }
            let reaches = if self.info[u.type_id].kind == Locomotion::Naval { self.ship_reaches(sim, u, home) } else { self.unit_reaches(sim, u, home) };
            if !repairing.contains(&u.id) && reaches {
                leaving.push((u.id, home));
            }
        }
        if !leaving.is_empty() {
            let ids: Vec<UnitId> = leaving.iter().map(|l| l.0).collect();
            let going: FxHashSet<UnitId> = ids.iter().copied().collect();
            self.attacking.retain(|id| !going.contains(id));
            self.defending.retain(|d| !going.contains(&d.0));
            self.fleet.retain(|id| !going.contains(id));
            if self.ground_scout.is_some_and(|id| going.contains(&id)) { self.ground_scout = None; }
            self.repairing.extend(ids.iter().map(|&id| (id, now)));
            for home in [Some(rally), post].into_iter().flatten() {
                let units: Vec<UnitId> = leaving.iter().filter(|l| l.1 == home).map(|l| l.0).collect();
                if !units.is_empty() {
                    out.push(Command::Order { player: me, units, order: Order::Move(home), queue: false });
                }
            }
        }
        // A builder for each hurt unit back home: one off factory duty, or an idle one, that
        // can reach it with its movement class and working range (aircraft can mend ships too).
        let mut taken: Vec<UnitId> = Vec::new();
        let ordered = ordered_units(out);
        let mended: FxHashSet<UnitId> = s
            .builders
            .iter()
            .filter_map(|b| match b.orders.front() {
                Some(&Order::Repair(id)) => Some(id),
                _ => None,
            })
            .collect();
        // Retreating units are also waiting at home, even when they are above the generic
        // 35%-health repair threshold. Muster every hurt unit, most valuable first, so a
        // retreating army does not sit unrepaired while the builders start something else.
        let mut targets: Vec<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        for &(id, _) in &self.ta42ai_retreat {
            if !targets.contains(&id) {
                targets.push(id);
            }
        }
        if self.ta42ai.ta42ai {
            for u in &s.builders {
                if self.info[u.type_id].commander || targets.contains(&u.id) {
                    continue;
                }
                if u.health * 10 < u.max_health(sim.unit_type(u)) * 9 {
                    targets.push(u.id);
                }
            }
        }
        targets.sort_by_key(|&id| {
            let cost = sim.unit(id).map_or(0, |u| self.info[u.type_id].cost);
            (Reverse(cost), id)
        });
        let target_ids: FxHashSet<UnitId> = targets.iter().copied().collect();
        for id in targets {
            let Some(u) = sim.unit(id) else { continue };
            let Some(home) = home_of(u) else { continue };
            if !u.pos.within_xz(home, fx(450)) || mended.contains(&id) {
                continue;
            }
            if !u.is_complete() || u.health * 10 >= u.max_health(sim.unit_type(u)) * 9 {
                continue;
            }
            let helper = s
                .builders
                .iter()
                .filter(|b| !ordered.contains(&b.id) && !target_ids.contains(&b.id) && !taken.contains(&b.id) && !self.info[b.type_id].commander && matches!(b.orders.front(), None | Some(Order::Guard(_))) && b.pos.within_xz(u.pos, fx(1200)))
                .filter(|b| self.builder_reaches(sim, b, u.pos, u.type_id))
                .min_by_key(|b| (dist(b.pos, u.pos), b.id.slot));
            if let Some(b) = helper {
                taken.push(b.id);
                out.push(Command::Order { player: me, units: vec![b.id], order: Order::Repair(id), queue: false });
            }
        }
    }

    /// Concentrated fire: every engaged unit shoots the enemy in its reach whose loss costs
    /// the enemy the most firepower per point of damage, until enough guns are on it for a
    /// quick kill, then the next one. (Left to themselves units shoot whatever is nearest,
    /// spreading their fire, and every enemy keeps shooting to the last moment.)
    pub(crate) fn focus_fire(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let me = self.player;
        let targets: Vec<(&Unit, i64)> = s
            .enemies
            .iter()
            .filter(|e| {
                let i = &self.info[e.type_id];
                e.is_complete() && i.ground_dps > 0 && i.kind != Locomotion::Air && sim.seen_by(e, me) == Seen::Visible
            })
            .map(|e| (*e, self.info[e.type_id].ground_dps * 1000 / e.health.to_int().max(1)))
            .collect();
        if targets.is_empty() {
            return;
        }
        let reach = |u: &Unit, e: &Unit, extra: i64| self.ground_target_range(sim, u, e.type_id, e.pos)
            .is_some_and(|range| e.pos.within_xz(u.pos, range + fx(extra) + sim.unit_type(e).radius));
        let clear = |u: &Unit, e: &Unit| sim.clear_shot(u, Target::Unit(e.id));
        // Enough for a kill in about two seconds (firepower is per ten seconds).
        let enough = |e: &Unit| e.health.to_int() * 5;
        let mut given: Vec<i64> = vec![0; targets.len()];
        // The targets by square (a big battle has thousands on each side), and by unit.
        let index: FxHashMap<UnitId, usize> = targets.iter().enumerate().map(|(k, (e, _))| (e.id, k)).collect();
        let widest = targets.iter().map(|(e, _)| sim.unit_type(e).radius).max().unwrap_or(Fx::ZERO);
        let square = |p: FxVec3| ((p.x.to_int() >> FOCUS_SQUARE_SHIFT) as i32, (p.z.to_int() >> FOCUS_SQUARE_SHIFT) as i32);
        let mut squares: FxHashMap<(i32, i32), Vec<usize>> = FxHashMap::default();
        for (k, (e, _)) in targets.iter().enumerate() {
            squares.entry(square(e.pos)).or_default().push(k);
        }
        let mut shooters: Vec<(&Unit, FxVec3)> = Vec::new();
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        // (Not those given orders earlier in this think, falling back, sent in with a wave or to
        // meet a raid: an attack and their old fight would take those orders back.)
        let ordered = ordered_units(out);
        for u in &s.army {
            let i = &self.info[u.type_id];
            if i.kind == Locomotion::Air || i.ground_dps == 0 || repairing.contains(&u.id) || ordered.contains(&u.id) || Some(u.id) == self.ground_scout {
                continue;
            }
            // Units fighting their way somewhere, idle, or already on a target: where they are
            // going.
            let dest = match u.orders.front() {
                None | Some(Order::Fight(_) | Order::Attack(Target::Unit(_))) => Self::resume_point(u),
                _ => continue,
            };
            // A target still in reach is kept (switching wastes the aim and the reload).
            if let Some(Order::Attack(Target::Unit(t))) = u.orders.front() && let Some(&k) = index.get(t).filter(|&&k| reach(u, targets[k].0, 24) && clear(u, targets[k].0)) {
                given[k] += i.ground_dps;
                continue;
            }
            shooters.push((u, dest));
        }
        let mut orders: Vec<(UnitId, FxVec3, Vec<UnitId>)> = Vec::new();
        let mut order_of: FxHashMap<(UnitId, FxVec3), usize> = FxHashMap::default();
        let mut released: Vec<(FxVec3, Vec<UnitId>)> = Vec::new();
        let mut released_to: FxHashMap<FxVec3, usize> = FxHashMap::default();
        // (The squares with targets in them lie within these: a mod's gun may reach across thousands of
        // empty ones.)
        let ends = |axis: fn(&(i32, i32)) -> i32| (squares.keys().map(axis).min().unwrap_or(0), squares.keys().map(axis).max().unwrap_or(0));
        let (across, down) = (ends(|q| q.0), ends(|q| q.1));
        for (u, dest) in shooters {
            // (Only the squares within its reach hold targets it can have.)
            let r = fx(self.info[u.type_id].range + 24) + widest;
            let (lo, hi) = (square(u.pos - FxVec3::new(r, Fx::ZERO, r)), square(u.pos + FxVec3::new(r, Fx::ZERO, r)));
            let (lo, hi) = ((lo.0.max(across.0), lo.1.max(down.0)), (hi.0.min(across.1), hi.1.min(down.1)));
            let best = (lo.1..=hi.1)
                .flat_map(|z| (lo.0..=hi.0).map(move |x| (x, z)))
                .filter_map(|q| squares.get(&q))
                .flatten()
                .map(|&k| (k, &targets[k]))
                .filter(|(k, (e, _))| given[*k] < enough(e) && reach(u, e, 24) && clear(u, e))
                // (A mission's priority targets in reach first.)
                .max_by_key(|(_, (e, priority))| (sim.is_priority_target(e.id), *priority, Reverse(e.id)))
                .map(|(k, (e, _))| (k, e.id));
            match best {
                Some((k, target)) => {
                    given[k] += self.info[u.type_id].ground_dps;
                    match order_of.get(&(target, dest)) {
                        Some(&o) => orders[o].2.push(u.id),
                        None => {
                            order_of.insert((target, dest), orders.len());
                            orders.push((target, dest, vec![u.id]));
                        }
                    }
                }
                // Chasing a target out of reach: back to the fight order.
                None if matches!(u.orders.front(), Some(Order::Attack(_))) => match released_to.get(&dest) {
                    Some(&r) => released[r].1.push(u.id),
                    None => {
                        released_to.insert(dest, released.len());
                        released.push((dest, vec![u.id]));
                    }
                },
                None => {}
            }
        }
        for (target, dest, units) in orders {
            out.push(Command::Order { player: me, units: units.clone(), order: Order::Attack(Target::Unit(target)), queue: false });
            out.push(Command::Order { player: me, units, order: Order::Fight(dest), queue: true });
        }
        for (dest, units) in released {
            out.push(Command::Order { player: me, units, order: Order::Fight(dest), queue: false });
        }
    }

    /// Any computer player's ordered attack whose target is hidden behind terrain is released;
    /// automatic targeting can then find a target in the open, and the unit stops firing into
    /// the ridge. This is the shared safety net for every AI persona (focus fire and local response
    /// end in such orders). An attack on what it does not see is kept: a contact on radar alone, or
    /// a building, which the simulation holds such an order to out of sight; its shot cannot be asked
    /// after. And so are aircraft's: they fly on until they have their shot, whatever hill stands
    /// between them and it as they set out (asked at home, a strike's gunships turned back at once).
    pub(crate) fn clear_blocked_attack_orders(&self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let ordered = ordered_units(out);
        for u in &s.own {
            if ordered.contains(&u.id) || self.info[u.type_id].kind == Locomotion::Air {
                continue;
            }
            let Some(Order::Attack(Target::Unit(t))) = u.orders.front() else { continue };
            let Some(e) = sim.unit(*t) else { continue };
            if self.can_local_hit(sim, u, e) && sim.clear_shot(u, Target::Unit(*t)) {
                continue;
            }
            let resume = Self::resume_point(u);
            out.push(Command::Order { player: self.player, units: vec![u.id], order: Order::Fight(resume), queue: false });
        }
    }

    /// Where the next wave goes: a mission's priority target, else the known enemy building
    /// nearest our base that the wave can reach, else a deposit the enemy mines, else their
    /// start position.
    pub(crate) fn pick_target(&self, sim: &Battle, army: &[&Unit]) -> Option<FxVec3> {
        let probe = army.iter().max_by_key(|u| (self.info[u.type_id].cost, u.id.slot))?;
        let strength: i64 = army.iter().map(|u| self.info[u.type_id].cost).sum();
        // (TA42AI: with the cap raised to make room for the profiles' limits, the cap's share
        // alone would wait for an army no battle lives to see.)
        let forced = army.len() >= self.p.army_cap * 3 / 4 || self.ta42ai.ta42ai && army.len() >= self.p.forced_attack_floor;
        self.priority_target(sim, self.base, probe)
            .or_else(|| self.weak_target(sim, self.base, probe, strength, forced))
            .or_else(|| if forced || self.enemy_buildings.is_empty() { self.nearest_target(sim, self.base, probe) } else { None })
    }

    /// The nearest to `from` of a mission's priority targets (`AiPriorityTarget`) we see, or
    /// buildings of them we have seen, that the army can get at: "free units looking for
    /// something to attack head for that unit first", says TA's editor (Miniement Landing's
    /// Shipyard).
    pub(crate) fn priority_target(&self, sim: &Battle, from: FxVec3, probe: &Unit) -> Option<FxVec3> {
        let me = self.player;
        // (In sight, where it is; else where we saw it, if we did: one destroyed out of our
        // sight is still a target until we look.)
        let mut known: Vec<(i64, u32, FxVec3)> = sim
            .priority_targets()
            .iter()
            .filter_map(|&id| {
                let seen = sim.unit(id).filter(|u| !u.dead && sim.seen_by(u, me) == Seen::Visible);
                let pos = match seen {
                    Some(u) if !sim.is_enemy(me, u.owner) || sim.ai_ignores(u.id) => return None,
                    Some(u) => u.pos,
                    None => self.enemy_buildings.iter().find(|b| b.0 == id)?.1,
                };
                Some((dist(from, pos), id.slot, pos))
            })
            .collect();
        known.sort_unstable_by_key(|&(d, slot, _)| (d, slot));
        known.into_iter().map(|(_, _, p)| p).find(|&p| self.unit_reaches(sim, probe, p))
    }

    /// What ends the game, nearest first: a mission's priority targets, the enemy's
    /// factories we know of, a Commander still alive, the deposits they mine, any building of
    /// theirs we have seen, their starts; not places our army just found empty.
    pub(crate) fn finishing_target(&self, sim: &Battle, army: &[&Unit]) -> Option<FxVec3> {
        let probe = army.iter().max_by_key(|u| (self.info[u.type_id].cost, u.id.slot))?;
        let from = army.iter().fold(FxVec3::ZERO, |a, u| a + u.pos);
        let from = FxVec3::new(from.x / army.len() as i64, Fx::ZERO, from.z / army.len() as i64);
        if let Some(first) = self.priority_target(sim, from, probe) {
            return Some(first);
        }
        let nearest = |mut v: Vec<FxVec3>| {
            v.sort_unstable_by_key(|p| (dist(from, *p), p.x.0, p.z.0));
            v
        };
        let hittable = |&(_, p, t, _): &(UnitId, FxVec3, usize, u8)| self.ground_target_range(sim, probe, t, p).is_some();
        let factories = nearest(self.enemy_buildings.iter().filter(|b| self.info[b.2].role == Role::Factory && hittable(b)).map(|(_, p, _, _)| *p).collect());
        let mined = nearest(self.deposits.iter().filter(|d| d.owner.is_some_and(|o| sim.is_enemy(self.player, o)) && (sim.world.depth_at(d.pos.x, d.pos.z) <= Fx::ZERO || self.can_hit_underwater(sim, probe))).map(|d| d.pos).collect());
        let buildings = nearest(self.enemy_buildings.iter().filter(|b| hittable(b)).map(|(_, p, _, _)| *p).collect());
        factories
            .into_iter()
            .chain(self.enemy_commander.map(|(_, p, _, _)| p))
            .chain(mined)
            .chain(buildings)
            .chain(self.enemy_bases.iter().copied().filter(|&p| !self.found_empty(sim, p)))
            .filter(|p| !self.cleared.iter().any(|(c, _)| c.within_xz(*p, fx(300))))
            .find(|&p| self.unit_reaches(sim, probe, p))
    }

    /// Enemy firepower (cost) an army at `pos` faces: the armed units in sight within 500 px
    /// and the towers we know of that cover the spot, finished ones (an attack turned back from
    /// towers only just laid), each counted once (the threat grid
    /// stamps a unit into every cell its guns reach, so sums over it count units many times).
    pub(crate) fn opposition(&self, s: &Survey, pos: FxVec3) -> i64 {
        let units: i64 = s
            .enemies
            .iter()
            .filter(|e| {
                let i = &self.info[e.type_id];
                e.is_complete() && i.ground_dps > 0 && !matches!(i.kind, Locomotion::Air | Locomotion::Static) && e.pos.within_xz(pos, fx(500))
            })
            .map(|e| self.info[e.type_id].worth)
            .sum();
        let towers: i64 = self
            .enemy_buildings
            .iter()
            .filter(|(id, p, t, _)| self.info[*t].role == Role::Defense && self.info[*t].guards(*p, pos) && !self.enemy_frames.contains_key(id))
            .map(|(_, _, t, _)| self.info[*t].cost)
            .sum();
        units + towers
    }

    /// Enemy firepower (cost) guarding a point: towers we have seen, and enemy units in
    /// sight now; and the domes of their shields over it (`shields.rs`).
    pub(crate) fn defence_at(&self, pos: FxVec3) -> i64 {
        let towers: i64 = self
            .enemy_buildings
            .iter()
            .filter(|(id, p, t, _)| self.info[*t].role == Role::Defense && self.info[*t].guards(*p, pos) && !self.enemy_frames.contains_key(id))
            .map(|(_, _, t, _)| self.info[*t].cost)
            .sum();
        towers + self.threat.at(pos) + self.dome_guard(pos)
    }

    /// What a tactical missile's strike on an enemy building of type `t` is worth: its defences
    /// (they hold our army off) and its strategic weapons three times their cost, the economy and
    /// production twice, anything else its cost.
    pub(crate) fn strike_value(&self, t: usize) -> i64 {
        let i = &self.info[t];
        match i.role {
            Role::Defense | Role::AntiAir | Role::Silo | Role::AntiNuke => i.cost * 3,
            Role::Extractor | Role::Generator | Role::MetalMaker | Role::Factory => i.cost * 2,
            _ => i.cost,
        }
    }

    /// What destroying an enemy building of type `t` is worth: the economy and production
    /// double, strategic weapons triple.
    pub(crate) fn target_value(&self, t: usize) -> i64 {
        let i = &self.info[t];
        match i.role {
            Role::Extractor | Role::Generator | Role::MetalMaker | Role::Factory => i.cost * 2,
            Role::Silo | Role::AntiNuke => i.cost * 3,
            _ => i.cost,
        }
        .min(4000)
    }

    /// The best enemy building for a force of `strength` to hit: worth the most, closest,
    /// and guarded by less than two thirds of that strength (unless `forced`).
    pub(crate) fn weak_target(&self, sim: &Battle, from: FxVec3, probe: &Unit, strength: i64, forced: bool) -> Option<FxVec3> {
        let mut cands: Vec<(i64, u32, FxVec3)> = Vec::new();
        for &(id, p, t, _) in &self.enemy_buildings {
            if self.ground_target_range(sim, probe, t, p).is_none() {
                continue;
            }
            let value = self.target_value(t);
            let defence = self.defence_at(p);
            if !forced && defence * 3 > strength * 2 {
                continue;
            }
            let zone_value = self.zones.zone_at(p).and_then(|zi| self.zones.zone(zi)).map(zones::attack_value).unwrap_or(0);
            cands.push((dist(from, p) + defence * 2 - value - zone_value / 4, id.slot, p));
        }
        cands.sort_unstable_by_key(|&(score, slot, _)| (score, slot));
        cands.into_iter().take(8).map(|(_, _, p)| p).find(|&p| self.unit_reaches(sim, probe, p))
    }

    pub(crate) fn nearest_target(&self, sim: &Battle, from: FxVec3, probe: &Unit) -> Option<FxVec3> {
        let mut known: Vec<(i128, u32, FxVec3, usize)> = self.enemy_buildings.iter().map(|(id, p, t, _)| ((*p - from).xz().length_sq_raw(), id.slot, *p, *t)).collect();
        known.sort_unstable_by_key(|&(d, slot, _, _)| (d, slot));
        for &(_, _, p, t) in known.iter().take(10) {
            if self.ground_target_range(sim, probe, t, p).is_some() && self.unit_reaches(sim, probe, p) {
                return Some(p);
            }
        }
        let mut mined: Vec<(i128, FxVec3)> = self.deposits.iter().filter(|d| d.owner.is_some_and(|o| sim.is_enemy(self.player, o)) && (sim.world.depth_at(d.pos.x, d.pos.z) <= Fx::ZERO || self.can_hit_underwater(sim, probe))).map(|d| ((d.pos - from).xz().length_sq_raw(), d.pos)).collect();
        mined.sort_unstable_by_key(|&(d, p)| (d, p.x.0, p.z.0));
        for &(_, p) in mined.iter().take(6) {
            if self.unit_reaches(sim, probe, p) {
                return Some(p);
            }
        }
        // (Not a start of theirs found empty: with nothing else known of them the army was sent there
        // again and again.)
        let mut bases: Vec<(bool, i128, FxVec3)> = self.enemy_bases.iter().zip(&self.enemy_base_seen).filter(|&(&p, _)| !self.found_empty(sim, p)).map(|(&p, &seen)| (!seen, (p - from).xz().length_sq_raw(), p)).collect();
        bases.sort_unstable_by_key(|&(unseen, d, p)| (unseen, d, p.x.0, p.z.0));
        bases.into_iter().map(|(_, _, p)| p).find(|&p| self.unit_reaches(sim, probe, p))
    }

    /// Whether a start of the enemy's is empty: our army just stood there and found nothing to fight,
    /// or we look at it now and know of no building of theirs near it.
    fn found_empty(&self, sim: &Battle, p: FxVec3) -> bool {
        self.cleared.iter().any(|(c, _)| c.within_xz(p, fx(300))) || sim.in_sight(self.player, p) && !self.enemy_buildings.iter().any(|(_, b, _, _)| b.within_xz(p, fx(BASE_NEAR)))
    }

    /// Nothing to go for, and we dominate, or know of nothing of the enemy's at all with every start of
    /// theirs found empty (so Easy too, which never takes itself for far stronger; not a start our army
    /// just does not get to): the fastest of `idle` go out in a few parties, each on a round
    /// (`search_rounds`) that they fight their way along, as on any attack-move. What they find is known
    /// from then on, and the rest go for it. (In a battle that goes on without Commanders the winner's
    /// army stood in the loser's empty start to the end, while a constructor put up extractor after
    /// extractor in a corner.)
    fn search_parties(&mut self, sim: &Battle, s: &Survey, idle: &[&Unit], out: &mut Vec<Command>) {
        let nothing_known = self.enemy_buildings.is_empty() && self.enemy_army_value() == 0 && self.enemy_bases.iter().all(|&p| self.found_empty(sim, p));
        if idle.is_empty() || !(nothing_known || self.dominant(s)) || s.now < self.last_search + SEARCH_EVERY {
            return;
        }
        self.last_search = s.now;
        let mut units = idle.to_vec();
        units.sort_by_key(|u| (Reverse(self.info[u.type_id].speed), u.id.slot));
        let parties = (units.len() / 4).clamp(1, SEARCH_PARTIES);
        units.truncate(parties * SEARCH_PARTY);
        let rounds = self.search_rounds(sim, s, &units[..parties]);
        for (k, round) in rounds.into_iter().enumerate() {
            let Some(&first) = round.first() else { continue };
            let party: Vec<UnitId> = units.iter().skip(k).step_by(parties).filter(|u| self.unit_reaches(sim, u, first)).map(|u| u.id).collect();
            log::debug!("{} min: P{} sends {} units round {} places for what is left of the enemy, ({}, {}) first", s.minutes, self.player, party.len(), round.len(), first.x.to_int(), first.z.to_int());
            for (i, p) in round.into_iter().enumerate() {
                out.push(Command::Order { player: self.player, units: party.clone(), order: Order::Fight(p), queue: i > 0 });
            }
            for id in party {
                if !self.attacking.contains(&id) {
                    self.attacking.push(id);
                }
            }
        }
    }

    /// Rounds for so many searchers (eight at most) of what is out of our sight and was not searched
    /// lately: the metal deposits, which any economy stands on, then the map's other parts (the middles
    /// of a 6×6 grid), none near another. Each takes in its turn the place nearest to it, of those it
    /// gets to.
    pub(crate) fn search_rounds(&mut self, sim: &Battle, s: &Survey, searchers: &[&Unit]) -> Vec<Vec<FxVec3>> {
        self.searched.retain(|&(_, until)| s.now < until);
        let slot = sim.vision_slot(self.player);
        let (w, h) = sim.world.size_px();
        let grid = (0..36).map(|k| FxVec3::new(w * (2 * (k % 6) + 1) / 12, Fx::ZERO, h * (2 * (k / 6) + 1) / 12));
        // (Each with who gets there, a bit a searcher.)
        let mut places: Vec<(FxVec3, u8)> = Vec::new();
        for p in self.deposits.iter().map(|d| d.pos).chain(grid) {
            let near = |q: FxVec3| q.within_xz(p, fx(SEARCH_APART));
            if sim.vision.flags_at(slot, p) & ta_ai_api::vision::LOS != 0 || places.iter().any(|q| near(q.0)) || self.searched.iter().any(|q| near(q.0)) {
                continue;
            }
            let who = searchers.iter().take(8).enumerate().filter(|(_, u)| self.unit_reaches(sim, u, p)).fold(0, |a, (k, _)| a | 1 << k);
            if who != 0 {
                places.push((p, who));
            }
        }
        let mut rounds = vec![Vec::new(); searchers.len()];
        let mut at: Vec<FxVec3> = searchers.iter().map(|u| u.pos).collect();
        for _ in 0..SEARCH_STOPS {
            for (k, round) in rounds.iter_mut().enumerate().take(8) {
                let next = (0..places.len()).filter(|&i| places[i].1 >> k & 1 == 1).min_by_key(|&i| ((places[i].0 - at[k]).xz().length_sq_raw(), i));
                let Some(i) = next else { continue };
                at[k] = places.swap_remove(i).0;
                self.searched.push((at[k], s.now + SEARCHED_FOR));
                round.push(at[k]);
            }
        }
        // (All of it was searched: all over again, the next time.)
        if rounds.iter().all(|r| r.is_empty()) {
            self.searched.clear();
        }
        rounds
    }

    // ---- Air wing ---------------------------------------------------------------------------

    /// Planes strike together at the enemy's economy away from its anti-aircraft cover: the
    /// best building and the valuable ones around it in one sortie, then home. Each strike
    /// is accounted for (worth destroyed against planes lost); when strikes stop paying,
    /// no planes are built for a while.
    pub(crate) fn run_air(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let me = self.player;
        self.account_air_strike(sim, s);
        // (No strikes in a ceasefire: the planes wait at home.)
        if s.ceasefire {
            return;
        }
        // Island wars: find the enemy Commander, then strike it with bombers massed for it.
        let doctrine = self.p.air_doctrine && self.island;
        if doctrine {
            self.run_scout(sim, s, out);
        }
        let mut ready = Vec::new();
        for p in &s.planes {
            if !p.orders.is_empty() || Some(p.id) == self.scout || Some(p.id) == self.ground_scout {
                continue;
            }
            if p.pos.within_xz(self.base, fx(900)) {
                ready.push(p.id);
            } else {
                let home = self.zone_point(sim, Zone::Back, 200);
                out.push(Command::Order { player: me, units: vec![p.id], order: Order::Move(home), queue: false });
            }
        }
        // The enemy Commander seen lately: enough bombers go for it at once; until there are,
        // they stay home for it (for four minutes at most, then they strike buildings again).
        let quarry = self.enemy_commander.filter(|&(_, _, seen, _)| doctrine && s.now <= seen + 90 * SECOND);
        match quarry {
            Some((commander, at, _, _)) if self.air_strike.is_none() => {
                let bomber = |id: &UnitId| sim.unit(*id).is_some_and(|u| self.info[u.type_id].bomber);
                let bombers = ready.iter().filter(|id| bomber(id)).count();
                if bombers >= self.commander_strike_size(sim, commander, at) {
                    log::debug!("{} min: P{me} sends {} planes ({bombers} bombers) at the enemy Commander", s.minutes, ready.len());
                    self.air_attack(sim, &ready, commander, at, out);
                    let cost = self.info[self.enemy_commander_type].cost;
                    let planes = ready.iter().filter_map(|&id| sim.unit(id)).map(|u| (u.id, self.info[u.type_id].cost)).collect();
                    self.air_strike = Some(AirStrike { targets: vec![(commander, cost)], planes, started: s.now });
                    self.last_air_strike = s.now;
                    self.air_strikes += 1;
                    self.commander_strikes += 1;
                    self.massing_since = None;
                    return;
                }
                let since = *self.massing_since.get_or_insert(s.now);
                if s.now < since + 4 * MINUTE {
                    ready.retain(|id| !bomber(id));
                }
            }
            Some(_) => {}
            None => self.massing_since = None,
        }
        // Three planes will do against a target with no anti-aircraft cover seen; when the
        // enemy is all but gone, any plane goes after the last buildings, straight away.
        let mop_up = self.hunting(s);
        let (min_group, gap) = if mop_up { (1, 5 * SECOND) } else { (3, 20 * SECOND) };
        let target = (ready.len() >= min_group && s.now >= self.last_air_strike + gap && self.air_strike.is_none()).then(|| self.pick_air_target(sim)).flatten();
        // Nothing of theirs left that we know of: a plane (or an idle air transport) sweeps
        // the map for the rest.
        if mop_up && target.is_none() && self.air_strike.is_none() && s.now >= self.last_hunt + MINUTE {
            let spare_lift = s
                .transports
                .iter()
                .find(|t| self.info[t.type_id].kind == Locomotion::Air && t.orders.is_empty() && t.cargo.is_empty() && !self.riders.iter().any(|r| r.transport == t.id))
                .map(|t| t.id);
            if let Some(scout) = ready.first().copied().or(spare_lift) {
                log::debug!("{} min: P{me} sweeps the map for what is left of the enemy", s.minutes);
                let round = sim.unit(scout).map(|u| self.search_rounds(sim, s, &[u])).unwrap_or_default();
                for (k, p) in round.into_iter().flatten().enumerate() {
                    out.push(Command::Order { player: me, units: vec![scout], order: Order::Move(p), queue: k > 0 });
                }
                self.last_hunt = s.now;
            }
        }
        let need = |t: UnitId| if mop_up || self.enemy_buildings.iter().find(|b| b.0 == t).is_some_and(|b| self.enemy_aa.at(b.1) == 0) { min_group } else { self.p.strike_group };
        if let Some(target) = target.filter(|&t| ready.len() >= need(t)) {
            {
                self.last_air_strike = s.now;
                let targets = self.air_cluster(sim, target);
                // (Straight at each, in sight or not: an order on a building holds, though the
                // planes' runs carry them out of sight of it and back. Told to fly to it first, they
                // were over it with no room for a run.)
                for (k, &(t, _)) in targets.iter().enumerate() {
                    out.push(Command::Order { player: me, units: ready.clone(), order: Order::Attack(Target::Unit(t)), queue: k > 0 });
                }
                // (And a look at where the first stood. An order on one destroyed out of our sight
                // ends as soon as its turn comes: the planes would stay at home with that one still
                // on our list, and be sent at it again and again.)
                if let Some(&(_, at, _, _)) = self.enemy_buildings.iter().find(|b| b.0 == target) {
                    out.push(Command::Order { player: me, units: ready.clone(), order: Order::Move(at), queue: true });
                }
                let planes = ready.iter().filter_map(|&id| sim.unit(id)).map(|u| (u.id, self.info[u.type_id].cost)).collect();
                self.air_strike = Some(AirStrike { targets, planes, started: s.now });
                self.air_strikes += 1;
            }
        }
    }

    /// Sends planes at a unit that can move: once out of sight and off radar, by way of `at`, where
    /// it was last seen (an order on it alone would have nowhere to go, and end).
    fn air_attack(&self, sim: &Battle, planes: &[UnitId], target: UnitId, at: FxVec3, out: &mut Vec<Command>) {
        // (A contact on radar is not hidden: it is attacked as it is.)
        let hidden = sim.unit(target).is_none_or(|u| u.dead || sim.seen_by(u, self.player) == Seen::Hidden) && !sim.contacts.iter().any(|c| c.id == target);
        if hidden {
            out.push(Command::Order { player: self.player, units: planes.to_vec(), order: Order::Move(at), queue: false });
        }
        out.push(Command::Order { player: self.player, units: planes.to_vec(), order: Order::Attack(Target::Unit(target)), queue: hidden });
    }

    /// How many bombers a strike on the enemy Commander at `at` takes: six, and one more for
    /// each 1,500 worth of anti-aircraft cover seen round it (not counting the Commander's own
    /// weapons, which reach up too), twelve at most.
    pub(crate) fn commander_strike_size(&self, _sim: &Battle, _commander: UnitId, at: FxVec3) -> usize {
        let own = self.info[self.enemy_commander_type].worth;
        let cover = (self.enemy_aa.at(at) - own).max(0);
        (6 + cover / 1500).min(12) as usize
    }

    /// The scout plane of an island war: once there is one (built by an air plant, see
    /// `run_factories`), while the enemy Commander is unseen for two minutes it flies a loop
    /// round the enemy starts, nearest first, far enough out to keep clear of their towers.
    fn run_scout(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        if self.scout.is_some_and(|id| sim.unit(id).is_none_or(|u| u.dead || u.owner != self.player)) {
            self.scout = None;
        }
        if self.scout.is_none() {
            self.scout = s.own.iter().find(|u| Self::can_command(sim, u) && u.factory.is_none() && Some(u.id) != self.ground_scout && self.is_scout(u.type_id)).map(|u| u.id);
        }
        let Some(scout) = self.scout.and_then(|id| sim.unit(id)) else { return };
        let known = self.enemy_commander.is_some_and(|(_, _, seen, _)| s.now <= seen + 2 * MINUTE);
        if known || !scout.orders.is_empty() {
            return;
        }
        let mut bases = self.enemy_bases.clone();
        bases.sort_by_key(|&b| (dist(b, self.base), b.x.0, b.z.0));
        let (w, h) = sim.world.size_px();
        let (mx, mz) = (fx(64).min(w / 2), fx(64).min(h / 2));
        let mut k = 0;
        for b in bases.into_iter().take(3) {
            for i in 0..6 {
                let a = i * 65536 / 6;
                let p = FxVec3::new((b.x + ta_ai_api::fixed::cos(a) * 520).clamp(mx, (w - mx).max(mx)), Fx::ZERO, (b.z + ta_ai_api::fixed::sin(a) * 520).clamp(mz, (h - mz).max(mz)));
                out.push(Command::Order { player: self.player, units: vec![scout.id], order: Order::Move(p), queue: k > 0 });
                k += 1;
            }
        }
        log::debug!("{} min: P{} sends its scout round the enemy starts", s.minutes, self.player);
    }

    /// A unit looks at the starts where the enemy may be (`enemy_bases` not yet seen to be
    /// bases), nearest first from where it is, until none is left to look at: a scout plane of
    /// ours, else the fastest of our army at home that gets to one of them by land (the
    /// factories make one for it: see `run_factories`), else a plane at home (an island war).
    /// One lost, another is sent a minute and a half later.
    pub(crate) fn run_scouting(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let me = self.player;
        let unknown: Vec<FxVec3> = self.enemy_bases.iter().zip(&self.enemy_base_seen).filter(|&(_, &seen)| !seen).map(|(&p, _)| p).collect();
        if let Some(id) = self.ground_scout
            && !s.own.iter().any(|u| u.id == id && Self::can_command(sim, u) && !self.repairing.iter().any(|r| r.0 == id))
        {
            self.ground_scout = None;
            if !unknown.is_empty() {
                self.scout_lost = Some(s.now);
            }
        }
        if unknown.is_empty() {
            // (Nothing left to look for: it is one of the army again.)
            self.ground_scout = None;
            return;
        }
        if self.ground_scout.is_none() && self.scout_lost.is_none_or(|t| s.now >= t + 90 * SECOND) {
            let home = |u: &&&Unit| Self::can_command(sim, u) && u.factory.is_none() && u.pos.within_xz(self.base, fx(1500)) && Some(u.id) != self.scout
                && !self.attacking.contains(&u.id) && !self.defending.iter().any(|d| d.0 == u.id) && !self.landed.contains(&u.id)
                && !self.riders.iter().any(|r| r.unit == u.id) && !self.repairing.iter().any(|r| r.0 == u.id)
                && !self.muster.as_ref().is_some_and(|m| m.units.contains(&u.id));
            let fastest = |u: &&&Unit| (self.info[u.type_id].speed, Reverse(self.info[u.type_id].cost), Reverse(u.id.slot));
            let free_plane = |u: &&&Unit| u.orders.is_empty() && self.air_strike.as_ref().is_none_or(|a| !a.planes.iter().any(|p| p.0 == u.id));
            self.ground_scout = s
                .own
                .iter()
                .filter(home)
                .filter(|u| self.is_scout(u.type_id))
                .max_by_key(fastest)
                .or_else(|| {
                    s.army
                        .iter()
                        .filter(home)
                        .filter(|u| matches!(self.info[u.type_id].kind, Locomotion::Ground | Locomotion::Hover) && unknown.iter().any(|&p| self.unit_reaches(sim, u, p)))
                        .max_by_key(fastest)
                })
                .or_else(|| s.planes.iter().filter(home).filter(free_plane).max_by_key(fastest))
                .map(|u| u.id);
            if self.ground_scout.is_some() {
                log::debug!("{} min: P{me} sends a scout to look for the enemy at {} places", s.minutes, unknown.len());
            }
        }
        let Some(u) = self.ground_scout.and_then(|id| s.own.iter().find(|u| u.id == id)) else { return };
        // Its way: the places still to look at that it gets to, nearest first; given again
        // when the one it is making for has been seen to.
        let heading = match u.orders.front() {
            Some(Order::Move(p)) => Some(*p),
            _ => None,
        };
        if heading.is_some_and(|h| unknown.iter().any(|p| p.within_xz(h, fx(64)))) {
            return;
        }
        let mut tour: Vec<FxVec3> = unknown.into_iter().filter(|&p| self.unit_reaches(sim, u, p)).collect();
        if tour.is_empty() {
            // (None it gets to: another, another time.)
            self.ground_scout = None;
            return;
        }
        tour.sort_by_key(|&p| (dist(p, u.pos), p.x.0, p.z.0));
        for (k, p) in tour.into_iter().enumerate() {
            out.push(Command::Order { player: me, units: vec![u.id], order: Order::Move(p), queue: k > 0 });
        }
    }

    /// An unarmed plane that is neither a constructor nor a transport: a scout.
    pub(crate) fn is_scout(&self, t: usize) -> bool {
        let i = &self.info[t];
        i.kind == Locomotion::Air && i.role == Role::Other && i.transport == 0 && i.worker == Fx::ZERO && i.ground_dps == 0 && i.air_dps == 0
    }

    /// The target and up to four more valuable buildings within 350 px of it that have no
    /// more anti-aircraft cover than it (the sortie takes them in turn), with their cost.
    fn air_cluster(&self, _sim: &Battle, first: UnitId) -> Vec<(UnitId, i64)> {
        let Some(&(_, at, first_type, _)) = self.enemy_buildings.iter().find(|b| b.0 == first) else { return Vec::new() };
        let cover = self.enemy_aa.at(at);
        let mut near: Vec<(i64, UnitId, i64)> = self
            .enemy_buildings
            .iter()
            .filter(|&&(id, p, t, _)| id != first && p.within_xz(at, fx(350)) && !self.enemy_frames.contains_key(&id) && self.info[t].role != Role::AntiAir && self.enemy_aa.at(p) <= cover)
            .map(|&(id, p, t, _)| (dist(p, at), id, self.info[t].cost))
            .collect();
        near.sort_by_key(|&(d, id, _)| (d, id.slot));
        let first_cost = self.info[first_type].cost;
        std::iter::once((first, first_cost)).chain(near.into_iter().take(4).map(|(_, id, c)| (id, c))).collect()
    }

    /// Ends the strike under way once its planes are home or gone (or after three minutes):
    /// the worth of the targets destroyed and of the planes lost go into the ledger (older
    /// strikes count half), and planes are not built for five minutes when the ledger shows
    /// them losing more than twice what they destroy.
    fn account_air_strike(&mut self, sim: &Battle, s: &Survey) {
        let Some(strike) = &self.air_strike else { return };
        let alive: Vec<&Unit> = strike.planes.iter().filter_map(|&(id, _)| sim.unit(id)).filter(|u| !u.dead && u.owner == self.player).collect();
        let done = alive.iter().all(|u| u.orders.is_empty() || u.pos.within_xz(self.base, fx(900)) && !u.orders.iter().any(|o| matches!(o, Order::Attack(_))));
        if !(done || s.now > strike.started + 3 * MINUTE) {
            return;
        }
        // (Destroyed: seen gone, as far as we know; the planes lost are ours to count.)
        let known = |id: UnitId| self.enemy_buildings.iter().any(|b| b.0 == id) || self.enemy_commander.is_some_and(|c| c.0 == id);
        let destroyed: i64 = strike.targets.iter().filter(|&&(id, _)| !known(id)).map(|&(_, c)| c).sum();
        let lost: i64 = strike.planes.iter().filter(|&&(id, _)| sim.unit(id).is_none_or(|u| u.dead || u.owner != self.player)).map(|&(_, c)| c).sum();
        let (d, l) = self.air_ledger;
        self.air_ledger = (d / 2 + destroyed, l / 2 + lost);
        if self.air_ledger.1 > 600 && self.air_ledger.1 > 2 * self.air_ledger.0 {
            self.air_pause_until = s.now + 5 * MINUTE;
        }
        log::debug!("P{} air strike: destroyed {destroyed}, lost {lost}; ledger {:?}", self.player, self.air_ledger);
        self.air_strike = None;
    }

    pub(crate) fn pick_air_target(&self, sim: &Battle) -> Option<UnitId> {
        // A mission's priority targets first, the nearest of those we have seen.
        let first = sim
            .priority_targets()
            .iter()
            .filter_map(|&id| self.enemy_buildings.iter().find(|b| b.0 == id))
            .filter(|b| !self.enemy_frames.contains_key(&b.0))
            .min_by_key(|b| (dist(b.1, self.base), b.0.slot))
            .map(|b| b.0);
        if first.is_some() {
            return first;
        }
        let mut best: Option<(i64, UnitId)> = None;
        for &(id, pos, t, _) in &self.enemy_buildings {
            if self.enemy_frames.contains_key(&id) {
                continue;
            }
            let i = &self.info[t];
            let value = match i.role {
                Role::Extractor | Role::Generator | Role::MetalMaker | Role::Silo | Role::AntiNuke => i.cost * 3,
                Role::Factory => i.cost * 2,
                Role::AntiAir => 0,
                _ => i.cost,
            };
            let aa = self.enemy_aa.at(pos);
            // The outskirts first: a base's heart hides anti-aircraft cover not yet seen.
            let outskirts = self.nearest_enemy_base(pos).map_or(0, |b| dist(pos, b).min(2000));
            let score = value * 1000 / (200 + aa * 2) * 3000 / (3000 + dist(pos, self.base)) * (1000 + outskirts) / 1000 + self.ta42ai_zone_bonus(pos);
            if score > 0 && best.is_none_or(|(bs, bid)| (score, Reverse(id)) > (bs, Reverse(bid))) {
                best = Some((score, id));
            }
        }
        best.map(|(_, id)| id)
    }

    // ---- Commander -------------------------------------------------------------------------

    pub(crate) fn run_commander(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        let Some(c) = s.commander else { return };
        let me = self.player;
        let ct = sim.unit_type(c);
        // Fall back when badly hurt with enemies close.
        if c.health * 2 < c.max_health(ct) && s.now >= self.retreat_until && self.enemies_near(s, c.pos, 450) > 0 && !c.pos.within_xz(self.base, fx(150)) {
            self.retreat_until = s.now + 20 * SECOND;
            out.push(Command::Order { player: me, units: vec![c.id], order: Order::Move(self.base), queue: false });
            return;
        }
        // Out of the base and under guns it cannot fight where it is: an armed building of the
        // enemy's in sight that reaches it (a tower out on the field, by a wreck or a deposit it
        // went for), or hit with no armed unit of theirs in sight about it (a tower or a gun out
        // of sight, bombers). Home, and the job there left a while (the wreck, the site).
        if s.now >= self.retreat_until && !c.pos.within_xz(self.base, fx(500)) {
            let tower = s.enemies.iter().any(|e| e.is_complete() && sim.unit_type(e).locomotion == Locomotion::Static && self.info[e.type_id].ground_dps > 0 && e.pos.within_xz(c.pos, fx(self.info[e.type_id].range + 96)));
            let hit = self.commander_hit.is_some_and(|t| s.now < t + THINK_TICKS);
            let fought = s.enemies.iter().any(|e| e.is_complete() && sim.unit_type(e).locomotion != Locomotion::Static && self.info[e.type_id].ground_dps > 0 && e.pos.within_xz(c.pos, fx(self.info[e.type_id].range + 200)));
            if tower || hit && !fought {
                match c.orders.front() {
                    Some(&Order::Reclaim(f)) => self.unreachable_features.push((f, s.now + 3 * MINUTE)),
                    Some(&Order::Build { type_id, pos }) => {
                        note_failed(&mut self.failed, (type_id, pos, s.now));
                        self.avoid_deposit(pos, s.now + 3 * MINUTE);
                    }
                    _ => {}
                }
                log::debug!("{} min: P{me}'s Commander gets away from guns at ({}, {})", s.minutes, c.pos.x.to_int(), c.pos.z.to_int());
                self.retreat_until = s.now + 20 * SECOND;
                out.push(Command::Order { player: me, units: vec![c.id], order: Order::Move(self.base), queue: false });
                return;
            }
        }
        // (Not in a ceasefire: its fire would do no harm.)
        if s.ceasefire || matches!(c.orders.front(), Some(Order::ManualFire(_))) {
            return;
        }
        let armed = |e: &Unit| e.is_complete() && self.info[e.type_id].ground_dps > 0 && self.info[e.type_id].kind != Locomotion::Air;
        // The D-gun, at a mobile unit too close and at an armed one from farther off (it stands off
        // to fire), whatever it is, with the energy for it; an Easy one at what is too close alone,
        // and with energy to spare. Never with one of our own units in the line of fire: the ball
        // destroys everything it passes through.
        if let Some(gun) = ct.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w)).find(|w| w.def.command_fire) {
            let energy = sim.players[me as usize].economy.energy;
            let reach = gun.range * Fx::from_ratio(16, 10);
            let flight = |to: FxVec3| {
                let along = (to - c.pos).xz();
                let len = along.length_xz();
                if len > Fx::ZERO { c.pos + along.scale(reach / len) } else { to }
            };
            let clear_shot = |to: FxVec3| !s.own.iter().chain(s.allies.iter()).any(|f| f.id != c.id && segment_near(c.pos, flight(to), f.pos, sim.unit_type(f).radius + fx(12)));
            let threat = s
                .enemies
                .iter()
                .filter(|e| {
                    let keen = armed(e) && self.difficulty != Difficulty::Easy;
                    let (near, spare) = if keen { (gun.range * Fx::from_ratio(5, 6), fx(20)) } else { (fx(120), fx(200)) };
                    (keen || matches!(sim.unit_type(e).locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval))
                        && energy > gun.energy_per_shot + spare && e.pos.within_xz(c.pos, near) && sim.seen_by(e, me) == Seen::Visible
                })
                .filter(|e| clear_shot(e.pos))
                .min_by_key(|e| ((e.pos - c.pos).xz().length_sq_raw(), e.id.slot))
                .map(|e| e.id);
            if let Some(e) = threat {
                out.push(Command::Order { player: me, units: vec![c.id], order: Order::ManualFire(Target::Unit(e)), queue: false });
                return;
            }
        }
        // Its own gun, at what is armed in its reach. At work its arm holds the nano-lathe and it
        // fires on nothing, so it lays the work down and fights, the weakest first, and is given
        // no other job while the fight lasts: ten seconds, and for as long as it, or what stands about
        // it, is hit. (One across a cliff, which none of its shots gets to, does not keep it from its
        // work.)
        let near = fx(self.info[c.type_id].range + 24);
        let foe = s
            .enemies
            .iter()
            .filter(|e| armed(e) && e.pos.within_xz(c.pos, near) && sim.seen_by(e, me) == Seen::Visible)
            .min_by_key(|e| (e.health, (e.pos - c.pos).xz().length_sq_raw(), e.id.slot))
            .map(|e| e.id);
        let Some(foe) = foe else { return };
        if s.now > self.fight.seen + 10 * SECOND {
            self.fight.began = s.now;
        }
        self.fight.seen = s.now;
        let hit = self.alerts.iter().any(|&(p, t)| s.now < t + 5 * SECOND && p.within_xz(c.pos, fx(400)));
        if hit || s.now < self.fight.began + 10 * SECOND {
            self.fight.until = s.now + 3 * SECOND;
            if c.build.is_some() {
                out.push(Command::Order { player: me, units: vec![c.id], order: Order::Attack(Target::Unit(foe)), queue: false });
            }
        }
    }

    // ---- Strategic missiles -------------------------------------------------------------------

    /// Salvos big enough to get through the anti-missile cover over the most valuable target; a
    /// look at the enemy's bases when a silo holds missiles and we know of nothing in its reach
    /// (`send_recon`).
    pub(crate) fn run_silos(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        // (None in a ceasefire: a missile launched late in one would come down after it.)
        if s.ceasefire {
            return;
        }
        let mut blind = false;
        for silo in s.own.iter().filter(|u| Self::can_command(sim, u) && u.stockpile > 0 && self.info[u.type_id].role == Role::Silo) {
            if silo.orders.iter().any(|o| matches!(o, Order::ManualFire(_))) {
                continue;
            }
            let t = sim.unit_type(silo);
            let Some(weapon) = t.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w)).find(|w| w.def.stockpile && w.def.command_fire && w.def.targetable) else { continue };
            let have = silo.stockpile;
            let Some((target, need)) = self.pick_nuke_target(sim, silo.pos, weapon, have) else {
                // (Nothing we know of in its reach that its blast would not take our own with.)
                let known = self.enemy_buildings.iter().filter(|b| b.1.within_xz(silo.pos, weapon.range)).count();
                if s.now % MINUTE < THINK_TICKS {
                    log::debug!("{} min: P{}'s {} holds {have} missiles and has no target ({} enemy buildings known, {known} in reach)", s.minutes, self.player, t.name, self.enemy_buildings.len());
                }
                blind |= known == 0;
                continue;
            };
            if need > have && s.now % MINUTE < THINK_TICKS {
                log::debug!("{} min: P{}'s {} holds {have} missiles, {need} wanted to get through at ({}, {})", s.minutes, self.player, t.name, target.x.to_int(), target.z.to_int());
            }
            if need <= have || silo.stockpile >= ta_ai_api::MAX_STOCKPILE {
                for i in 0..need.min(have) {
                    out.push(Command::Order { player: self.player, units: vec![silo.id], order: Order::ManualFire(Target::Ground(target)), queue: i > 0 });
                }
            }
        }
        if blind {
            self.send_recon(sim, s, out);
        }
    }

    /// A look at the enemy's bases for our missiles, as a player sends a scout before a launch:
    /// what our silos could strike there is gone, and what the enemy put up since was never seen.
    /// A plane flies round the nearest of the enemy's bases (those seen first), far enough out to
    /// keep off their towers' fire, and comes home; once in two minutes at most. The plane: a
    /// scout of ours, else the fastest idle one at home, else an idle air transport.
    pub(crate) fn send_recon(&mut self, sim: &Battle, s: &Survey, out: &mut Vec<Command>) {
        if self.last_recon.is_some_and(|t| s.now < t + 2 * MINUTE) || self.enemy_bases.is_empty() {
            return;
        }
        let ordered = ordered_units(out);
        let striking = |id: UnitId| self.air_strike.as_ref().is_some_and(|a| a.planes.iter().any(|p| p.0 == id));
        let idle = |u: &&&Unit| {
            u.orders.is_empty() && !ordered.contains(&u.id) && Self::can_command(sim, u) && u.factory.is_none() && !striking(u.id) && Some(u.id) != self.scout && Some(u.id) != self.ground_scout
        };
        let fastest = |u: &&&Unit| (self.info[u.type_id].speed, Reverse(self.info[u.type_id].cost), Reverse(u.id.slot));
        let plane = s
            .own
            .iter()
            .filter(|u| self.is_scout(u.type_id))
            .filter(idle)
            .max_by_key(fastest)
            .or_else(|| s.planes.iter().filter(idle).filter(|u| u.pos.within_xz(self.base, fx(1500))).max_by_key(fastest))
            .or_else(|| {
                s.transports
                    .iter()
                    .filter(|t| self.info[t.type_id].kind == Locomotion::Air && t.cargo.is_empty() && !self.riders.iter().any(|r| r.transport == t.id))
                    .filter(idle)
                    .max_by_key(fastest)
            })
            .copied();
        let Some(plane) = plane else { return };
        let mut bases: Vec<(bool, FxVec3)> = self.enemy_bases.iter().zip(&self.enemy_base_seen).map(|(&p, &seen)| (seen, p)).collect();
        bases.sort_by_key(|&(seen, b)| (!seen, dist(b, plane.pos), b.x.0, b.z.0));
        let (w, h) = sim.world.size_px();
        let (mx, mz) = (fx(64).min(w / 2), fx(64).min(h / 2));
        let mut k = 0;
        for (_, b) in bases.into_iter().take(2) {
            for i in 0..6 {
                let a = i * 65536 / 6;
                let p = FxVec3::new((b.x + ta_ai_api::fixed::cos(a) * 520).clamp(mx, (w - mx).max(mx)), Fx::ZERO, (b.z + ta_ai_api::fixed::sin(a) * 520).clamp(mz, (h - mz).max(mz)));
                out.push(Command::Order { player: self.player, units: vec![plane.id], order: Order::Move(p), queue: k > 0 });
                k += 1;
            }
        }
        out.push(Command::Order { player: self.player, units: vec![plane.id], order: Order::Move(self.base), queue: true });
        self.last_recon = Some(s.now);
        log::debug!("{} min: P{} sends a {} to look at the enemy's bases for its missiles", s.minutes, self.player, sim.unit_type(plane).name);
    }

    /// Where to drop a nuke, and how many missiles it takes to get through: the enemy
    /// building cluster worth the most (minus what of ours stands near it) among those our
    /// `have` missiles of `weapon` can reach through anti-missile cover; else the least defended
    /// one. The cover counted is that of the defences that take its missiles' classes (an
    /// anti-nuke a nuke, a tactical defence a tactical missile: `WeaponDef::intercepts`); one that
    /// takes them at its reload rather than from a stock (a tactical defence) stops every missile
    /// of a salvo in turn: what it covers is left alone. A strategic missile's blast takes in a
    /// base, any of it worth one; another (a tactical missile) strikes buildings alone, by what
    /// their loss costs the enemy (`strike_value`: its defences and strategic weapons first), and
    /// goes on nothing worth less than it costs (never on a wall).
    pub(crate) fn pick_nuke_target(&self, sim: &Battle, from: FxVec3, weapon: &ta_ai_api::WeaponType, have: u32) -> Option<(FxVec3, u32)> {
        let (range, aoe, classes) = (weapon.range, weapon.aoe_radius.max(fx(64)), weapon.def.targetable_classes());
        let strategic = classes & ta_ai_api::STRATEGIC_CLASS != 0;
        let worth = if strategic { 0 } else { (weapon.metal_per_shot + weapon.energy_per_shot / 60).to_int().max(1) };
        let me = self.player;
        let value = |u: &Unit| self.info[u.type_id].cost;
        // What we know of the enemy: the buildings we have seen (and not seen gone since), and,
        // for a strategic missile, whose blast takes in a base, the units in sight now. A tactical
        // one strikes the buildings that matter most for it (`strike_value`: the defences that
        // hold our army off, the strategic weapons, then the economy and production); units move
        // off before it comes down.
        let enemies: Vec<(FxVec3, i64)> = self
            .enemy_buildings
            .iter()
            .map(|&(_, p, t, _)| (p, if strategic { self.info[t].cost } else { self.strike_value(t) }))
            .chain(
                sim.units()
                    .filter(|u| strategic && !u.dead && sim.is_enemy(me, u.owner) && !sim.ai_ignores(u.id) && sim.unit_type(u).locomotion != Locomotion::Static && sim.seen_by(u, me) == Seen::Visible)
                    .map(|u| (u.pos, value(u))),
            )
            .collect();
        // Allies count as our own: never drop a missile on them.
        let ours: Vec<&Unit> = sim.units().filter(|u| !sim.is_enemy(me, u.owner) && !u.dead).collect();
        // Their anti-missile cover against these missiles: the defences of it we have seen
        // finished, each taken as stocked (what one holds is not to be seen), or as unstocked.
        let covers = |t: usize| self.info[t].coverage.filter(|_| self.info[t].cover_classes & classes != 0).map(|r| (r, self.info[t].cover_unstocked));
        let anti: Vec<(FxVec3, Fx, bool)> = self
            .enemy_buildings
            .iter()
            .filter(|(id, _, _, _)| !self.enemy_frames.contains_key(id))
            .filter_map(|&(_, p, t, _)| covers(t).map(|(r, unstocked)| (p, r, unstocked)))
            // Mobile defences only contribute where we can actually see them now;
            // remembered buildings stay put, but vehicles must not be tracked through fog.
            .chain(sim.units().filter(|u| !u.dead && u.is_complete() && u.carried_by.is_none()
                && sim.is_enemy(me, u.owner) && sim.unit_type(u).locomotion != Locomotion::Static
                && sim.seen_by(u, me) == Seen::Visible)
                .filter_map(|u| covers(u.type_id).map(|(r, unstocked)| (u.pos, r, unstocked))))
            .collect();
        // (Past its minimum range, where it has one: Forged Alliance's missile submarines'.)
        let candidates: Vec<FxVec3> = self.enemy_buildings.iter().map(|b| b.1).filter(|p| p.within_xz(from, range) && (weapon.min_range <= Fx::ZERO || !p.within_xz(from, weapon.min_range))).collect();
        let step = (candidates.len() / 120).max(1);
        let hit = aoe * 6 / 10;
        let mut best_ok: Option<(i64, FxVec3, u32)> = None;
        let mut best_any: Option<(u32, i64, FxVec3)> = None;
        for &c in candidates.iter().step_by(step) {
            // (A tactical missile bursts on a shield's dome: not where one stands over it. A
            // strategic one goes through.)
            if !strategic && self.under_enemy_dome(c) {
                continue;
            }
            let mut score: i64 = enemies.iter().filter(|e| e.0.within_xz(c, hit)).map(|e| e.1).sum();
            score -= 2 * ours.iter().filter(|o| o.pos.within_xz(c, aoe * 13 / 10)).map(|o| value(o)).sum::<i64>();
            if score <= 0 || score < worth || ours.iter().any(|o| self.info[o.type_id].commander && o.pos.within_xz(c, aoe * 3 / 2)) {
                continue;
            }
            let over = anti.iter().filter(|(p, r, _)| p.within_xz(c, *r));
            if over.clone().any(|&(_, _, unstocked)| unstocked) {
                continue;
            }
            let need = 1 + over.count() as u32 * ANTI_STOCK;
            if need <= have && best_ok.is_none_or(|(s, _, _)| score > s) {
                best_ok = Some((score, c, need));
            }
            if best_any.is_none_or(|(n, s, _)| (need, -score) < (n, -s)) {
                best_any = Some((need, score, c));
            }
        }
        best_ok.map(|(_, c, n)| (c, n)).or(best_any.map(|(n, _, c)| (c, n)))
    }
}
