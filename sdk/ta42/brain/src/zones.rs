//! TA42AI navigation zones.
//!
//! The TA42AI nav generator turns a map into connected land/water areas, islands and a zone
//! adjacency graph that its land, air and navy managers read. TA Reborn already computes
//! prepared movement regions (`World::component`), so this module builds the equivalent graph
//! over those regions: one deterministic zone per coarse map tile and movement domain (land
//! and water can both exist on a coast tile), a stable centre and component id, adjacency by
//! shared tile edges, and component/adjacency reachability helpers. Every think the owning AI
//! refreshes a per-zone threat/value ledger from what it can see and remember.

use super::*;
use rustc_hash::FxHashSet;
use ta_ai_api::world::{CELL, MoveSpec, Region};

/// Coarse zone size in pixels (a multiple of the map's 16-pixel cells).
pub(crate) const ZONE_PX: i64 = 384;
/// TA42AI values a resource zone from its extractor count and the friendly buildings on it.
pub(crate) const DEPOSIT_VALUE: i64 = 250;

#[derive(Clone, Debug)]
pub(crate) struct Zone {
    pub center: FxVec3,
    pub kind: Locomotion,
    /// The `World` movement component this zone belongs to (island / water body).
    pub region: Region,
    pub neighbours: Vec<usize>,
    pub deposits: Vec<usize>,
    pub deposit_value: i64,
    /// Deposit value plus our finished/unfinished building cost in the zone.
    pub value: i64,
    pub own_building_value: i64,
    pub own_value: i64,
    pub enemy_value: i64,
    pub enemy: [i64; threat::CLASSES],
    /// Visible-enemy threat only (remembered buildings are not mobile opposition): a wave
    /// should not freeze forever against a remembered enemy base it has not seen move.
    pub enemy_visible: [i64; threat::CLASSES],
    /// What we know of the enemy's here this think, by type and place: the units in sight and
    /// the buildings remembered (`ta42ai_unit_can_hit_zone`: what a group sent here could hurt).
    pub known: Vec<(usize, FxVec3)>,
    pub enemy_unit_range: i64,
    pub own: [i64; threat::CLASSES],
    pub enemy_range: i64,
    pub own_range: i64,
}

impl Zone {
    pub(crate) fn enemy_threat(&self) -> i64 {
        self.enemy.iter().fold(0i64, |a, &v| a.saturating_add(v))
    }

    pub(crate) fn own_threat(&self) -> i64 {
        self.own.iter().fold(0i64, |a, &v| a.saturating_add(v))
    }

    pub(crate) fn enemy_class(&self, class: threat::Class) -> i64 {
        self.enemy[class.index()]
    }
}

fn slot_of(kind: Locomotion) -> Option<usize> {
    match kind {
        Locomotion::Naval => Some(1),
        Locomotion::Ground | Locomotion::Hover | Locomotion::Static => Some(0),
        Locomotion::Air => None,
    }
}

fn zone_kind(slot: usize) -> Locomotion {
    if slot == 1 { Locomotion::Naval } else { Locomotion::Ground }
}

/// Count passable cells of one movement domain in a map tile, grouped by movement component;
/// the component covering most cells (ties by component id) becomes that tile's zone. `rows`: the
/// domain's regions of the tile's rows, from `z0` (`World::component_row`).
fn tile_component(rows: &[Vec<Region>], x0: i32, z0: i32, x1: i32) -> Option<(Region, u32, i64, i64)> {
    let mut parts: Vec<(Region, u32, i64, i64)> = Vec::new();
    for (z, row) in (z0..).zip(rows) {
        for x in x0..x1 {
            let region = row.get(x as usize).copied().unwrap_or(0);
            if region == 0 {
                continue;
            }
            let px = x as i64 * CELL + CELL / 2;
            let pz = z as i64 * CELL + CELL / 2;
            if let Some(p) = parts.iter_mut().find(|p| p.0 == region) {
                p.1 += 1;
                p.2 += px;
                p.3 += pz;
            } else {
                parts.push((region, 1, px, pz));
            }
        }
    }
    parts.sort_unstable_by_key(|&(region, count, _, _)| (std::cmp::Reverse(count), region));
    parts.first().copied()
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Zones {
    px: i64,
    w: usize,
    h: usize,
    /// `[land, water]` zone index + 1 for each coarse tile.
    tile_zone: Vec<[usize; 2]>,
    /// Most of the tile's passable cells are water.
    tile_water: Vec<bool>,
    zone_spec: Option<MoveSpec>,
    naval_spec: Option<MoveSpec>,
    zones: Vec<Zone>,
}

impl Zones {
    /// Build the nav/zone graph once per game. No zone exists for a movement domain the game
    /// has no unit type for; a very small map still produces at least one zone.
    pub(crate) fn new(sim: &Battle, info: &[TypeInfo], deposits: &[Deposit]) -> Zones {
        let px = ZONE_PX.max(CELL);
        let (wpx, hpx) = sim.world.size_px();
        let w = ((wpx.to_int() + px - 1) / px).max(1) as usize;
        let h = ((hpx.to_int() + px - 1) / px).max(1) as usize;
        let mut zones = Zones {
            px,
            w,
            h,
            tile_zone: vec![[0; 2]; w * h],
            tile_water: vec![false; w * h],
            zone_spec: info.iter().find_map(|i| matches!(i.kind, Locomotion::Ground | Locomotion::Hover).then_some(i.spec).flatten()),
            naval_spec: info.iter().find_map(|i| (i.kind == Locomotion::Naval).then_some(i.spec).flatten()),
            zones: Vec::new(),
        };
        if zones.zone_spec.is_none() && zones.naval_spec.is_none() {
            return zones;
        }
        let cells = (px / CELL).max(1) as i32;
        let (wc, hc) = (sim.world.width as i32, sim.world.height as i32);
        // Each domain's regions of a band of tiles' rows, read a row at a time: asked cell by
        // cell, the map's cells twice over took a module a large part of its start on the
        // largest maps.
        let mut bands: [Vec<Vec<Region>>; 2] = [Vec::new(), Vec::new()];
        for tz in 0..h {
            let (z0, z1) = ((tz as i32 * cells).min(hc), ((tz + 1) as i32 * cells).min(hc));
            for (slot, band) in bands.iter_mut().enumerate() {
                let spec = if slot == 0 { zones.zone_spec } else { zones.naval_spec };
                band.resize_with((z1 - z0).max(0) as usize, Vec::new);
                if let Some(spec) = spec {
                    for (z, row) in (z0..z1).zip(band.iter_mut()) {
                        sim.world.component_row(&spec, z, row);
                    }
                }
            }
            for tx in 0..w {
                let (x0, x1) = ((tx as i32 * cells).min(wc), ((tx + 1) as i32 * cells).min(wc));
                if x0 >= x1 || z0 >= z1 {
                    continue;
                }
                let idx = tz * w + tx;
                let mut land_cells = 0u32;
                let mut water_cells = 0u32;
                for (slot, band) in bands.iter().enumerate() {
                    // (A domain without units has no rows: no zones.)
                    if (if slot == 0 { zones.zone_spec } else { zones.naval_spec }).is_none() {
                        continue;
                    }
                    let Some((region, count, sx, sz)) = tile_component(band, x0, z0, x1) else { continue };
                    if slot == 0 {
                        land_cells = count;
                    } else {
                        water_cells = count;
                    }
                    let center = FxVec3::from_ints(sx / count as i64, 0, sz / count as i64);
                    zones.tile_zone[idx][slot] = zones.zones.len() + 1;
                    zones.zones.push(Zone {
                        center,
                        kind: zone_kind(slot),
                        region,
                        neighbours: Vec::new(),
                        deposits: Vec::new(),
                        deposit_value: 0,
                        value: 0,
                        own_building_value: 0,
                        own_value: 0,
                        enemy_value: 0,
                        enemy: [0; threat::CLASSES],
                        enemy_visible: [0; threat::CLASSES],
                        known: Vec::new(),
                        enemy_unit_range: 0,
                        own: [0; threat::CLASSES],
                        enemy_range: 0,
                        own_range: 0,
                    });
                }
                zones.tile_water[idx] = water_cells > land_cells;
            }
        }
        // Adjacency is the 4-neighbour grid of same-domain zones, in stable order.
        for tz in 0..h {
            for tx in 0..w {
                for slot in 0..2 {
                    let a = zones.tile_zone[tz * w + tx][slot];
                    if a == 0 {
                        continue;
                    }
                    for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let (nx, nz) = (tx as i32 + dx, tz as i32 + dz);
                        if nx < 0 || nz < 0 || nx as usize >= w || nz as usize >= h {
                            continue;
                        }
                        let b = zones.tile_zone[nz as usize * w + nx as usize][slot];
                        if b != 0 && b != a {
                            let ai = a - 1;
                            let bi = b - 1;
                            if !zones.zones[ai].neighbours.contains(&bi) {
                                zones.zones[ai].neighbours.push(bi);
                            }
                        }
                    }
                    zones.zones[a - 1].neighbours.sort_unstable();
                    zones.zones[a - 1].neighbours.dedup();
                }
            }
        }
        // Assign deposits by the terrain lookup, which is available now that the grid is built.
        for (k, d) in deposits.iter().enumerate() {
            if let Some(zi) = zones.zone_at(d.pos) {
                let value = DEPOSIT_VALUE.saturating_add(d.metal);
                zones.zones[zi].deposits.push(k);
                zones.zones[zi].deposit_value = zones.zones[zi].deposit_value.saturating_add(value);
                zones.zones[zi].value = zones.zones[zi].value.saturating_add(value);
            }
        }
        zones
    }

    pub(crate) fn zones(&self) -> &[Zone] {
        &self.zones
    }

    pub(crate) fn zone(&self, index: usize) -> Option<&Zone> {
        self.zones.get(index)
    }

    fn tile_index(&self, pos: FxVec3) -> Option<usize> {
        if self.w == 0 || self.h == 0 {
            return None;
        }
        let tx = (pos.x.to_int() / self.px).clamp(0, self.w as i64 - 1) as usize;
        let tz = (pos.z.to_int() / self.px).clamp(0, self.h as i64 - 1) as usize;
        Some(tz * self.w + tx)
    }

    fn nearest(&self, pos: FxVec3, kind: Option<Locomotion>) -> Option<usize> {
        let mut best: Option<(i64, usize)> = None;
        for (i, z) in self.zones.iter().enumerate() {
            if kind.is_some_and(|k| z.kind != k) {
                continue;
            }
            let d = dist(pos, z.center);
            if best.is_none_or(|(bd, bi)| d < bd || d == bd && i < bi) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// The zone of `pos` for a unit of `kind`. Air and other kinds without their own domain
    /// use the terrain zone. If the tile has no zone of that domain, the nearest zone of the
    /// same domain is used (ties by index), so a unit at the map edge still has a zone.
    pub(crate) fn zone_for_kind(&self, pos: FxVec3, kind: Locomotion) -> Option<usize> {
        if self.zones.is_empty() {
            return None;
        }
        let slot = slot_of(kind);
        let idx = self.tile_index(pos)?;
        if let Some(slot) = slot {
            let z = self.tile_zone[idx][slot];
            if z != 0 {
                return Some(z - 1);
            }
            return self.nearest(pos, Some(zone_kind(slot)));
        }
        self.zone_at(pos)
    }

    /// The terrain zone containing `pos`; water tiles prefer the naval zone, land tiles the
    /// land zone. Falls back to the other domain or the nearest zone.
    pub(crate) fn zone_at(&self, pos: FxVec3) -> Option<usize> {
        if self.zones.is_empty() {
            return None;
        }
        let idx = self.tile_index(pos)?;
        let primary = if self.tile_water[idx] { 1 } else { 0 };
        let mut z = self.tile_zone[idx][primary];
        if z == 0 {
            z = self.tile_zone[idx][1 - primary];
        }
        if z != 0 {
            return Some(z - 1);
        }
        self.nearest(pos, None)
    }

    /// Whether two zones share a movement component (the same island for land zones or the
    /// same connected water body for naval zones).
    pub(crate) fn same_component(&self, a: usize, b: usize) -> bool {
        let (Some(a), Some(b)) = (self.zones.get(a), self.zones.get(b)) else { return false };
        a.kind == b.kind && a.region != 0 && a.region == b.region
    }

    /// Whether a unit of the zones' domain can path between `a` and `b` (same component or a
    /// connected chain of zone neighbours). Different domains need different transport/air.
    pub(crate) fn can_path(&self, a: usize, b: usize) -> bool {
        if a == b {
            return self.zones.get(a).is_some();
        }
        self.same_component(a, b) || self.distance_hops(a, b).is_some()
    }

    /// Breadth-first hop distance over the zone adjacency graph, or `None` if disconnected or
    /// of different domains.
    pub(crate) fn distance_hops(&self, a: usize, b: usize) -> Option<u16> {
        let (Some(start), Some(end)) = (self.zones.get(a), self.zones.get(b)) else { return None };
        if start.kind != end.kind {
            return None;
        }
        let mut seen = vec![false; self.zones.len()];
        let mut queue = std::collections::VecDeque::new();
        seen[a] = true;
        queue.push_back((a, 0u16));
        while let Some((at, d)) = queue.pop_front() {
            if at == b {
                return Some(d);
            }
            for &next in &self.zones[at].neighbours {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back((next, d.saturating_add(1)));
                }
            }
        }
        None
    }

    pub(crate) fn zone_indices_of_kind(&self, kind: Locomotion) -> Vec<usize> {
        self.zones.iter().enumerate().filter_map(|(i, z)| (z.kind == kind).then_some(i)).collect()
    }
}

impl SkirmishAi {
    /// Refresh the per-zone threat/value ledger from this think's visible enemies and
    /// remembered enemy buildings, plus our and our allies' own units. Deterministic: iteration
    /// follows the survey and remembered lists, and sums use saturating integer arithmetic.
    pub(crate) fn update_zones(&mut self, sim: &Battle, s: &Survey) {
        for z in &mut self.zones.zones {
            z.enemy = [0; threat::CLASSES];
            z.enemy_visible = [0; threat::CLASSES];
            z.known.clear();
            z.enemy_unit_range = 0;
            z.own = [0; threat::CLASSES];
            z.own_value = 0;
            z.enemy_value = 0;
            z.own_building_value = 0;
            z.enemy_range = 0;
            z.own_range = 0;
            z.value = z.deposit_value;
        }
        let add = |to: &mut [i64; threat::CLASSES], from: [i64; threat::CLASSES]| {
            for (a, b) in to.iter_mut().zip(from) {
                *a = a.saturating_add(b);
            }
        };
        let own = |ai: &mut SkirmishAi, units: &[&Unit], value: bool| {
            for u in units {
                let i = &ai.info[u.type_id];
                let zi = if i.kind == Locomotion::Static { ai.zones.zone_at(u.pos) } else { ai.zones.zone_for_kind(u.pos, i.kind) };
                let Some(zi) = zi else { continue };
                let vals = threat::unit_threat(sim, u, &ai.threat_profiles);
                let (cost, range) = (i.cost, i.range.max(i.air_range));
                let z = &mut ai.zones.zones[zi];
                add(&mut z.own, vals);
                z.own_range = z.own_range.max(range);
                if value {
                    z.own_value = z.own_value.saturating_add(cost);
                    if i.kind == Locomotion::Static {
                        z.own_building_value = z.own_building_value.saturating_add(cost);
                        z.value = z.value.saturating_add(cost);
                    }
                }
            }
        };
        // (Only our own units add value; allied units still contribute friendly threat.)
        own(self, &s.own, true);
        own(self, &s.allies, false);

        let visible: FxHashSet<UnitId> = s.enemies.iter().map(|e| e.id).collect();
        for e in &s.enemies {
            let i = &self.info[e.type_id];
            let zi = if i.kind == Locomotion::Static { self.zones.zone_at(e.pos) } else { self.zones.zone_for_kind(e.pos, i.kind) };
            let Some(zi) = zi else { continue };
            let vals = threat::unit_threat(sim, e, &self.threat_profiles);
            let range = i.range.max(i.air_range);
            let z = &mut self.zones.zones[zi];
            add(&mut z.enemy, vals);
            add(&mut z.enemy_visible, vals);
            z.known.push((e.type_id, e.pos));
            z.enemy_unit_range = z.enemy_unit_range.max(range);
            z.enemy_value = z.enemy_value.saturating_add(i.cost);
            z.enemy_range = z.enemy_range.max(range);
        }
        // Remembered enemy buildings keep a threat/value presence only while not currently in
        // sight (a visible one was counted above); the ledger never looks a hidden unit up.
        for &(id, pos, t, _owner) in &self.enemy_buildings {
            if visible.contains(&id) {
                continue;
            }
            let Some(zi) = self.zones.zone_at(pos) else { continue };
            let i = &self.info[t];
            let profile = self.threat_profiles.get(t).cloned().unwrap_or_default();
            let z = &mut self.zones.zones[zi];
            // (One last seen unfinished is something to go for, and no threat yet.)
            if !self.enemy_frames.contains_key(&id) {
                add(&mut z.enemy, profile.values);
                z.enemy_range = z.enemy_range.max(i.range.max(i.air_range));
            }
            z.known.push((t, pos));
            z.enemy_value = z.enemy_value.saturating_add(i.cost);
        }
    }
}

/// The zone's value for an attack decision: deposit and friendly-building value, as TA42AI
/// values a resource area.
pub(crate) fn attack_value(zone: &Zone) -> i64 {
    zone.value.max(1)
}

/// Whether a force worth `strength` should be willing to push into `zone`: the enemy's known
/// threat is not more than `strength * 3 / 2` (a simple TA42AI-style force ratio).
pub(crate) fn push_ok(zone: &Zone, strength: i64) -> bool {
    let visible = zone.enemy_visible.iter().fold(0i64, |a, &v| a.saturating_add(v));
    visible * 2 <= strength.max(1).saturating_mul(3)
}
