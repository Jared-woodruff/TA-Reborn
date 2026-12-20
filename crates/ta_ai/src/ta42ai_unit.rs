//! TA42AI main unit/zone management.
//!
//! TA42AI allocates defenders to threatened zones, responds to the classes of enemy threat
//! (air, naval, direct/indirect fire) and uses zone value when choosing where its air and
//! naval forces strike. This is the think-time core only; per-shot dodge micro and platoon
//! scripting stay in TA42AI and are not ported here.

use super::*;
use rustc_hash::FxHashSet;

/// How long a TA42AI zone group unit may take to get back to defend the base (seconds).
/// A group farther away than this cannot affect the fight in time; it keeps pressing its own
/// target instead.
const RECALL_ETA_SECONDS: i64 = 20;
/// How long a recalled unit is held as a home defender.
const RECALL_HOLD: u64 = 25 * SECOND;

/// A TA42AI zone force: land units committed to one enemy zone, or a small raider group.
#[derive(Clone, Debug)]
pub(crate) struct ZoneForce {
    pub zone: usize,
    pub units: Vec<UnitId>,
    pub raiding: bool,
}

impl SkirmishAi {
    /// Unit ids currently committed to TA42AI zone/raiding groups (excluded from normal waves).
    pub(crate) fn ta42ai_held_units(&self) -> FxHashSet<UnitId> {
        self.ta42ai_forces.iter().flat_map(|g| g.units.iter().copied()).collect()
    }

    /// Whether `u` can hit any enemy known in zone `zi`: visible unit traps (including
    /// submerged ones) or remembered buildings. A zone group must not drive at a zone whose
    /// only enemies it has no weapon for; its area move would leave it sitting there.
    fn ta42ai_unit_can_hit_zone(&self, sim: &Sim, s: &Survey, zi: usize, u: &Unit) -> bool {
        let in_zone = |e: &Unit| {
            let kind = self.info[e.type_id].kind;
            let ze = if kind == Locomotion::Static { self.zones.zone_at(e.pos) } else { self.zones.zone_for_kind(e.pos, kind) };
            ze == Some(zi) && self.can_local_hit(sim, u, e)
        };
        if s.enemies.iter().any(|e| in_zone(e)) {
            return true;
        }
        self.enemy_buildings.iter().any(|&(_, p, t, _)| {
            self.zones.zone_at(p) == Some(zi) && self.ground_target_range(sim, u, t, p).is_some()
        })
    }

    /// Land zones worth attacking, best first: value and enemy holdings against the defence
    /// seen there, with distance from home as a penalty.
    pub(crate) fn ta42ai_zone_targets(&self, s: &Survey) -> Vec<(i64, usize)> {
        if !self.ta42ai.ta42ai || s.ceasefire {
            return Vec::new();
        }
        let Some(base) = self.zones.zone_at(self.base) else { return Vec::new() };
        let mut out = Vec::new();
        for zi in self.zones.zone_indices_of_kind(Locomotion::Ground) {
            let Some(z) = self.zones.zone(zi) else { continue };
            if z.enemy_threat() <= 0 && z.enemy_value <= 0 {
                continue;
            }
            if !self.zones.can_path(base, zi) {
                continue;
            }
            let visible = z.enemy_visible.iter().fold(0i64, |a, &v| a.saturating_add(v));
            let value = z.value.max(1).saturating_add(z.enemy_value);
            let defense = visible.max(1);
            let hops = self.zones.distance_hops(base, zi).unwrap_or(30);
            let score = value.saturating_mul(1000) / (1000 + defense);
            let score = score / (1 + i64::from(hops.min(20)) / 4);
            out.push((score, zi));
        }
        out.sort_by_key(|&(score, zi)| (Reverse(score), zi));
        out
    }

    /// Uncommitted land combat units available for a TA42AI zone or raider group.
    fn ta42ai_available_zone_units(&self, s: &Survey) -> Vec<UnitId> {
        let held = self.ta42ai_held_units();
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let carried: FxHashSet<UnitId> = self.landed.iter().copied().chain(self.riders.iter().map(|r| r.unit)).collect();
        let mustering: FxHashSet<UnitId> = self.muster.as_ref().map(|m| m.units.iter().copied().collect()).unwrap_or_default();
        let retreating: FxHashSet<UnitId> = self.ta42ai_retreat.iter().map(|r| r.0).collect();
        s.army
            .iter()
            .chain(s.aa_army.iter())
            .filter(|u| Some(u.id) != self.ground_scout)
            .filter(|u| matches!(self.info[u.type_id].kind, Locomotion::Ground | Locomotion::Hover))
            .filter(|u| matches!(self.info[u.type_id].role, Role::Combat | Role::AntiAirUnit))
            .filter(|u| {
                !self.attacking.contains(&u.id)
                    && !self.defending.iter().any(|d| d.0 == u.id)
                    && !mustering.contains(&u.id)
                    && !repairing.contains(&u.id)
                    && !carried.contains(&u.id)
                    && !retreating.contains(&u.id)
                    && !held.contains(&u.id)
            })
            .map(|u| u.id)
            .collect()
    }

    fn ta42ai_force_strength(&self, sim: &Sim, units: &[UnitId]) -> i64 {
        units.iter().filter_map(|&id| sim.unit(id)).map(|u| self.info[u.type_id].cost).sum()
    }

    /// Seconds a unit needs to drive from its position to `to`. (TA's speeds are pixels per
    /// tick and a second is 30 ticks.)
    fn ta42ai_recall_eta(&self, u: &Unit, to: FxVec3) -> i64 {
        let speed = self.info[u.type_id].speed.0.max(1);
        dist(u.pos, to).saturating_mul(65536) / speed / SECOND as i64
    }

    /// Recall enough of the zone/raider groups to make up the home defence deficit, but only
    /// when the base is seriously out-threatened and the units can arrive within the emergency
    /// window. This is deliberately conservative: far groups keep pressing their target, and
    /// groups whose target is nearly cleared are left to finish unless the base is critical.
    pub(crate) fn ta42ai_recall_to_home(&mut self, sim: &Sim, s: &Survey, out: &mut Vec<Command>) {
        if !self.ta42ai.ta42ai || s.ceasefire {
            return;
        }
        let Some(home_idx) = self.zones.zone_at(self.base) else { return };
        let Some(home) = self.zones.zone(home_idx) else { return };
        let threat = home.enemy_threat();
        let commander_hit = self.commander_hit.is_some_and(|t| s.now < t + 8 * SECOND);
        if threat <= 0 && !commander_hit {
            return;
        }
        let serious = commander_hit || (home.own_building_value > 0 && threat * 2 > home.own_threat().max(1));
        if !serious {
            return;
        }
        let need = (threat.saturating_mul(3) / 2 + 50).max(200);

        // What is already at home, plus what can be sent there now. (The group units are held
        // out of this count; they are the reserves being considered below.)
        let mut have: i64 = self
            .defending
            .iter()
            .filter(|d| d.2.within_xz(self.base, fx(600)))
            .filter_map(|d| sim.unit(d.0))
            .map(|u| self.info[u.type_id].cost)
            .sum();
        let held = self.ta42ai_held_units();
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let retreating: FxHashSet<UnitId> = self.ta42ai_retreat.iter().map(|r| r.0).collect();
        let carried: FxHashSet<UnitId> = self.landed.iter().copied().chain(self.riders.iter().map(|r| r.unit)).collect();
        let defending: FxHashSet<UnitId> = self.defending.iter().map(|d| d.0).collect();
        for u in s.army.iter().chain(s.aa_army.iter()) {
            if Some(u.id) == self.ground_scout
                || held.contains(&u.id)
                || defending.contains(&u.id)
                || self.attacking.contains(&u.id)
                || repairing.contains(&u.id)
                || retreating.contains(&u.id)
                || carried.contains(&u.id)
            {
                continue;
            }
            if dist(u.pos, self.base) > 2600 || !self.unit_reaches(sim, u, self.base) {
                continue;
            }
            // A unit that cannot answer this threat mix (a ground-only tank against aircraft)
            // is not home defence for this emergency.
            if self.ta42ai_defender_fit(u, self.base) <= 0 {
                continue;
            }
            have = have.saturating_add(self.info[u.type_id].cost);
        }
        if have >= need {
            return;
        }
        let critical = commander_hit || have.saturating_mul(2) < need;

        // Candidate units per group, nearest/fitting first. A far unit is simply not eligible:
        // it would arrive after the base fight is decided.
        let mut candidates: Vec<(i64, usize, Vec<UnitId>)> = Vec::new();
        for (gi, g) in self.ta42ai_forces.iter().enumerate() {
            if g.units.is_empty() || (g.raiding && !critical) {
                continue;
            }
            if !critical && !g.raiding {
                if let Some(z) = self.zones.zone(g.zone) {
                    let strength = self.ta42ai_force_strength(sim, &g.units);
                    let visible: i64 = z.enemy_visible.iter().copied().sum();
                    if visible.saturating_mul(4) <= strength {
                        // The target is nearly cleared: let the group finish it.
                        continue;
                    }
                }
            }
            let mut units: Vec<(i64, i64, UnitId, i64)> = Vec::new();
            for &id in &g.units {
                let Some(u) = sim.unit(id) else { continue };
                if !u.is_complete() || repairing.contains(&id) || retreating.contains(&id) || carried.contains(&id) {
                    continue;
                }
                if !self.unit_reaches(sim, u, self.base) {
                    continue;
                }
                let eta = self.ta42ai_recall_eta(u, self.base);
                if eta > RECALL_ETA_SECONDS {
                    continue;
                }
                let fit = self.ta42ai_defender_fit(u, self.base);
                units.push((fit, eta, id, self.info[u.type_id].cost));
            }
            if units.is_empty() {
                continue;
            }
            units.sort_unstable_by_key(|&(fit, eta, id, _)| (Reverse(fit), eta, id));
            let eta = units.iter().map(|u| u.1).min().unwrap_or(RECALL_ETA_SECONDS);
            let ids: Vec<UnitId> = units.into_iter().map(|u| u.2).collect();
            candidates.push((eta, gi, ids));
        }
        candidates.sort_by_key(|&(eta, gi, _)| (eta, gi));

        for (eta, gi, ids) in candidates {
            if have >= need {
                break;
            }
            let mut recall = Vec::new();
            for id in ids {
                if have >= need {
                    break;
                }
                let Some(u) = sim.unit(id) else { continue };
                recall.push(id);
                have = have.saturating_add(self.info[u.type_id].cost);
            }
            if recall.is_empty() {
                continue;
            }
            self.ta42ai_forces[gi].units.retain(|id| !recall.contains(id));
            for &id in &recall {
                self.defending.push((id, s.now + RECALL_HOLD, self.base));
            }
            log::debug!(
                "{} min: P{} recalls {} unit(s) (ETA {}s) from a zone group to defend home",
                s.minutes,
                self.player,
                recall.len(),
                eta
            );
            out.push(Command::Order { player: self.player, units: recall, order: Order::Fight(self.base), queue: false });
        }
        self.ta42ai_forces.retain(|g| !g.units.is_empty());
    }

    /// Enemy threat across the zone ledger, by how it must be answered.
    pub(crate) fn ta42ai_threat_mix(&self) -> [i64; threat::CLASSES] {
        let mut mix = [0i64; threat::CLASSES];
        for z in self.zones.zones() {
            for (slot, value) in mix.iter_mut().zip(z.enemy) {
                *slot = slot.saturating_add(value);
            }
        }
        mix
    }

    /// Total enemy threat of one class across the zone ledger (visible enemies plus remembered
    /// buildings). Only TA42AI personas read this; normal personas keep their existing signals.
    pub(crate) fn ta42ai_enemy_threat(&self, class: threat::Class) -> i64 {
        self.zones.zones().iter().fold(0i64, |a, z| a.saturating_add(z.enemy_class(class)))
    }

    /// Zones with our buildings that known enemies out-threat, most threatened first. Each
    /// entry is a point to defend (the zone centre) and its threat strength.
    pub(crate) fn ta42ai_zone_threats(&self, s: &Survey) -> Vec<(FxVec3, i64)> {
        if !self.ta42ai.ta42ai || s.ceasefire {
            return Vec::new();
        }
        let base = self.zones.zone_at(self.base);
        let ground = self.zones.zone_indices_of_kind(Locomotion::Ground);
        let naval = self.zones.zone_indices_of_kind(Locomotion::Naval);
        let mut out: Vec<(i64, u16, usize, FxVec3)> = ground
            .into_iter()
            .chain(naval)
            .filter_map(|i| {
                let z = self.zones.zone(i)?;
                let threat = z.enemy_threat();
                (z.own_building_value > 0 && threat > 0 && threat * 2 > z.own_threat().max(1)).then_some((threat, i, z.center))
            })
            .map(|(threat, i, center)| {
                let hops = base.and_then(|b| self.zones.distance_hops(b, i)).unwrap_or(u16::MAX);
                (threat, hops, i, center)
            })
            .collect();
        out.sort_by_key(|&(threat, hops, i, _)| (Reverse(threat), hops, i));
        out.into_iter().map(|(threat, _, _, center)| (center, threat)).collect()
    }

    /// How well a unit answers the enemy composition of a zone: 0..1000. A ground-only unit
    /// gets no fit against an air-only attack, while anti-aircraft units get it all; mixed
    /// threats split their weight. Used only to order the defenders sent to a zone.
    pub(crate) fn ta42ai_defender_fit(&self, u: &Unit, pos: FxVec3) -> i64 {
        let Some(z) = self.zones.zone_at(pos).and_then(|i| self.zones.zone(i)) else { return 0 };
        let air = z.enemy[threat::Class::Air.index()];
        let naval = z.enemy[threat::Class::Naval.index()];
        let ground = z.enemy[threat::Class::Direct.index()]
            .saturating_add(z.enemy[threat::Class::Indirect.index()])
            .saturating_add(z.enemy[threat::Class::AntiAir.index()]);
        let total = air.saturating_add(ground).saturating_add(naval);
        if total <= 0 {
            return 0;
        }
        let i = &self.info[u.type_id];
        let mut fit = 0;
        if i.air_dps > 0 {
            fit += air * 1000 / total;
        }
        if i.ground_dps > 0 {
            fit += (ground + naval) * 1000 / total;
        }
        fit
    }

    /// Whether a TA42AI wave has any answer to the aircraft visible in the target zone. A
    /// ground-only wave holds while enemy aircraft remain a real threat there.
    pub(crate) fn ta42ai_attack_ready(&self, target: FxVec3, units: &[&Unit]) -> bool {
        if !self.ta42ai.ta42ai {
            return true;
        }
        let Some(z) = self.zones.zone_at(target).and_then(|i| self.zones.zone(i)) else { return true };
        if z.enemy_visible[threat::Class::Air.index()] <= 0 {
            return true;
        }
        units.iter().any(|u| self.info[u.type_id].air_dps > 0)
    }

    /// A factory production bias by the enemy's threat composition. It complements the
    /// dedicated anti-air production: direct/indirect mass favours artillery, a naval enemy
    /// favours ships or anti-ship aircraft, and enemy aircraft favours anti-aircraft guns.
    pub(crate) fn ta42ai_counter_score(&self, base: i64, info: &TypeInfo, enemy: &[i64; threat::CLASSES]) -> i64 {
        let total = enemy.iter().fold(0i64, |a, &v| a.saturating_add(v));
        if total <= 0 {
            return base;
        }
        let mut pct = 0i64;
        let air = enemy[threat::Class::Air.index()];
        let ground = enemy[threat::Class::Direct.index()].saturating_add(enemy[threat::Class::Indirect.index()]);
        let naval = enemy[threat::Class::Naval.index()];
        if air * 4 >= total && info.air_dps > 0 {
            pct += 20;
        }
        if ground * 4 >= total && info.artillery {
            pct += 15;
        }
        if naval * 4 >= total {
            if info.kind == Locomotion::Naval && info.ground_dps > 0 {
                pct += 20;
            } else if info.kind == Locomotion::Air && info.ground_dps > 0 {
                pct += 10;
            }
        }
        let pct = pct.min(30);
        base.saturating_mul(100 + pct).checked_div(100).unwrap_or(base).max(1)
    }

    /// Hybrid TA42AI zone attacks: maintain a small number of continuous zone groups alongside
    /// the normal wave scheduler, plus singleton raiders into undefended enemy zones. The normal
    /// waves keep running; these use only units the waves and defence have left over.
    pub(crate) fn run_ta42ai_zone_forces(&mut self, sim: &Sim, s: &Survey, out: &mut Vec<Command>) {
        if !self.ta42ai.ta42ai || s.ceasefire {
            return;
        }
        let repairing: FxHashSet<UnitId> = self.repairing.iter().map(|r| r.0).collect();
        let retreating: FxHashSet<UnitId> = self.ta42ai_retreat.iter().map(|r| r.0).collect();
        let mut released: Vec<UnitId> = Vec::new();
        for g in &mut self.ta42ai_forces {
            g.units.retain(|id| {
                sim.unit(*id).is_some_and(|u| !u.dead && u.owner == self.player)
                    && !repairing.contains(id)
                    && !retreating.contains(id)
            });
        }
        for g in &mut self.ta42ai_forces {
            let alive = self.zones.zone(g.zone).is_some_and(|z| {
                (z.enemy_threat() > 0 || z.enemy_value > 0) && (!g.raiding || z.enemy_visible.iter().all(|&v| v == 0))
            });
            if !alive {
                released.extend(g.units.iter().copied());
                g.units.clear();
            }
        }
        // A target that has since gone under water (or a group that was sent before the
        // hittability filter existed) must not keep surface guns pinned to a zone they cannot
        // damage. Drop those members; the group itself is retired when none remain.
        let mut incompatible: Vec<(usize, UnitId)> = Vec::new();
        for (gi, g) in self.ta42ai_forces.iter().enumerate() {
            if self.zones.zone(g.zone).is_none() { continue; }
            for &id in &g.units {
                if let Some(u) = sim.unit(id) && !self.ta42ai_unit_can_hit_zone(sim, s, g.zone, u) {
                    incompatible.push((gi, id));
                }
            }
        }
        for (gi, id) in incompatible {
            released.push(id);
            self.ta42ai_forces[gi].units.retain(|&x| x != id);
        }
        self.ta42ai_forces.retain(|g| !g.units.is_empty());
        // The subscription was only in the zone-force bookkeeping; the simulation still has
        // the old Fight(zone center) order. Send released members back to the rally so a later
        // wave can re-task them instead of letting them sit in an unusable zone.
        let release: Vec<UnitId> = released
            .into_iter()
            .filter(|id| sim.unit(*id).is_some_and(|u| !u.dead && u.orders.front().is_none_or(|o| matches!(o, Order::Fight(_)))))
            .collect();
        if !release.is_empty() {
            out.push(Command::Order { player: self.player, units: release, order: Order::Fight(self.rally), queue: false });
        }
        let targets = self.ta42ai_zone_targets(s);
        if targets.is_empty() {
            return;
        }
        let mut pool = self.ta42ai_available_zone_units(s);
        let reserve = self.p.strike_group.max(3);
        let min_group = self.p.strike_group.max(3);
        let max_group = min_group * 2;

        // Refill existing zone groups while their target remains worth the push.
        for gi in 0..self.ta42ai_forces.len() {
            if self.ta42ai_forces[gi].raiding {
                continue;
            }
            let zone = self.ta42ai_forces[gi].zone;
            let Some(z) = self.zones.zone(zone) else { continue };
            let target = z.center;
            let count = self.ta42ai_forces[gi].units.len();
            let strength = self.ta42ai_force_strength(sim, &self.ta42ai_forces[gi].units);
            if count >= min_group && zones::push_ok(z, strength) {
                continue;
            }
            let mut add = Vec::new();
            let mut strength2 = strength;
            for id in pool.clone() {
                if pool.len() <= reserve || count + add.len() >= max_group {
                    break;
                }
                let Some(u) = sim.unit(id) else { continue };
                if !self.unit_reaches(sim, u, target) || !self.ta42ai_unit_can_hit_zone(sim, s, zone, u) {
                    continue;
                }
                add.push(id);
                strength2 = strength2.saturating_add(self.info[u.type_id].cost);
                if count + add.len() >= min_group && zones::push_ok(z, strength2) {
                    break;
                }
            }
            if !add.is_empty() {
                pool.retain(|id| !add.contains(id));
                self.ta42ai_forces[gi].units.extend(add.iter().copied());
                out.push(Command::Order { player: self.player, units: add, order: Order::Fight(target), queue: false });
            }
        }

        // New zone groups: up to two at a time, each reaching the zone's visible defence.
        let mut zone_groups = self.ta42ai_forces.iter().filter(|g| !g.raiding).count();
        for &(_, zi) in &targets {
            if zone_groups >= 2 {
                break;
            }
            if self.ta42ai_forces.iter().any(|g| !g.raiding && g.zone == zi) {
                continue;
            }
            let Some(z) = self.zones.zone(zi) else { continue };
            let target = z.center;
            if pool.len() <= reserve + min_group - 1 {
                break;
            }
            let mut picked = Vec::new();
            let mut strength = 0i64;
            for id in pool.clone() {
                if picked.len() >= max_group || pool.len() <= reserve {
                    break;
                }
                let Some(u) = sim.unit(id) else { continue };
                if !self.unit_reaches(sim, u, target) || !self.ta42ai_unit_can_hit_zone(sim, s, zi, u) {
                    continue;
                }
                picked.push(id);
                strength = strength.saturating_add(self.info[u.type_id].cost);
                if picked.len() >= min_group && zones::push_ok(z, strength) {
                    break;
                }
            }
            if picked.len() < min_group || !zones::push_ok(z, strength) {
                continue;
            }
            let units: Vec<&Unit> = picked.iter().filter_map(|&id| sim.unit(id)).collect();
            if !self.ta42ai_attack_ready(target, &units) {
                continue;
            }
            let own_range = units.iter().map(|u| self.info[u.type_id].range.max(self.info[u.type_id].air_range)).max().unwrap_or(0);
            if !self.zone_push_allowed(target, strength, own_range, false) {
                continue;
            }
            pool.retain(|id| !picked.contains(id));
            log::debug!("{} min: P{} zone attack of {} units at ({}, {})", s.minutes, self.player, picked.len(), target.x.to_int(), target.z.to_int());
            out.push(Command::Order { player: self.player, units: picked.clone(), order: Order::Fight(target), queue: false });
            self.ta42ai_forces.push(ZoneForce { zone: zi, units: picked, raiding: false });
            zone_groups += 1;
        }

        // Raiders: single fast land units into weakly held enemy zones, up to four in all and
        // two against one zone, as M28AI does.
        let mut raid_units: usize = self.ta42ai_forces.iter().filter(|g| g.raiding).map(|g| g.units.len()).sum();
        for &(_, zi) in &targets {
            if raid_units >= 4 {
                break;
            }
            let Some(z) = self.zones.zone(zi) else { continue };
            if z.enemy_visible.iter().any(|&v| v > 0) {
                continue;
            }
            if self.ta42ai_forces.iter().any(|g| !g.raiding && g.zone == zi) {
                continue;
            }
            if self.ta42ai_forces.iter().filter(|g| g.raiding && g.zone == zi).map(|g| g.units.len()).sum::<usize>() >= 2 {
                continue;
            }
            let target = z.center;
            if pool.len() <= reserve {
                break;
            }
            let Some(id) = pool
                .iter()
                .copied()
                .filter(|&id| {
                    let Some(u) = sim.unit(id) else { return false };
                    matches!(self.info[u.type_id].kind, Locomotion::Ground | Locomotion::Hover) && self.unit_reaches(sim, u, target) && self.ta42ai_unit_can_hit_zone(sim, s, zi, u)
                })
                .max_by_key(|&id| {
                    let u = sim.unit(id).unwrap();
                    (self.info[u.type_id].speed.0, u.id.slot)
                })
            else {
                continue;
            };
            pool.retain(|&x| x != id);
            log::debug!("{} min: P{} raider to ({}, {})", s.minutes, self.player, target.x.to_int(), target.z.to_int());
            out.push(Command::Order { player: self.player, units: vec![id], order: Order::Fight(target), queue: false });
            self.ta42ai_forces.push(ZoneForce { zone: zi, units: vec![id], raiding: true });
            raid_units += 1;
        }

        // Arrived group members with nothing to do go back to their zone's centre.
        for g in &self.ta42ai_forces {
            let Some(z) = self.zones.zone(g.zone) else { continue };
            let idle: Vec<UnitId> = g.units.iter().copied().filter(|id| sim.unit(*id).is_some_and(|u| u.orders.is_empty())).collect();
            if !idle.is_empty() {
                out.push(Command::Order { player: self.player, units: idle, order: Order::Fight(z.center), queue: false });
            }
        }
    }

    /// A zone-aware bonus for air/naval target scoring: the zone's deposit/building value.
    pub(crate) fn ta42ai_zone_bonus(&self, pos: FxVec3) -> i64 {
        if !self.ta42ai.ta42ai {
            return 0;
        }
        let Some(zi) = self.zones.zone_at(pos) else { return 0 };
        let base = self.zones.zone_at(self.base);
        let reachable = base.is_some_and(|b| self.zones.can_path(b, zi));
        let bonus = self.zones.zone(zi).map(zones::attack_value).unwrap_or(0) / 8;
        bonus + if reachable { 1 } else { 0 }
    }
}
