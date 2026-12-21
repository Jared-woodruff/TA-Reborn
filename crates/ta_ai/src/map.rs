//! Map knowledge: metal deposits, geothermal vents, coarse strength grids and terrain
//! reachability. Everything is integer or fixed point and iterated in a fixed order.

use ta_ai_api::world::{MoveSpec, Region, World};
use ta_ai_api::{Fx, FxVec3, Battle, UnitId};

/// A metal deposit (map feature) and what we know about it.
#[derive(Clone, Debug)]
pub(crate) struct Deposit {
    pub pos: FxVec3,
    /// Sum of the deposit's metal values (extraction scales with it).
    pub metal: i64,
    /// Player whose extractor stands on it.
    pub owner: Option<u8>,
    /// Our extractor on it and its type.
    pub ours: Option<(UnitId, usize)>,
    /// A blocking, reclaimable feature (usually a wreck) sitting on it.
    pub wreck: Option<usize>,
    /// Don't send builders before this tick (lost there recently, or a job failed).
    pub avoid_until: u64,
    /// How often we lost a building here.
    pub losses: u32,
    /// Terrain regions (per movement spec and working distance) from which a builder can
    /// work on the site.
    regions: Vec<(MoveSpec, i32, Vec<Region>)>,
    /// A deposit feature marks it (other buildings keep off); spots found in the metal
    /// layer alone are not reserved (on a map of metal ground they are everywhere).
    pub marked: bool,
    /// On dry land none of our ground constructors can get to (another island): work for
    /// constructors that fly or hover.
    pub far: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Vent {
    pub pos: FxVec3,
    pub avoid_until: u64,
    regions: Vec<(MoveSpec, i32, Vec<Region>)>,
}

pub(crate) fn find_deposits(sim: &Battle) -> Vec<Deposit> {
    let mut out: Vec<Deposit> = Vec::new();
    for f in sim.features {
        let def = &sim.data.features[f.def];
        if !f.alive || !def.is_metal_deposit() {
            continue;
        }
        let fp = (def.footprint_x.max(1), def.footprint_z.max(1));
        let metal = sim.world.metal_under(f.origin, fp);
        if metal <= 0 || out.iter().any(|d| d.pos.within_xz(f.pos, Fx::from_int(24))) {
            continue;
        }
        out.push(Deposit { pos: f.pos, metal, owner: None, ours: None, wreck: None, avoid_until: 0, losses: 0, regions: Vec::new(), marked: true, far: false });
    }
    out
}

/// Metal an extractor spot must hold on average per cell to be worth one (TA's plain
/// ground holds a few; painted patches and metal worlds up to 255).
const SPOT_METAL: i64 = 40;
/// Metal-layer spots kept at most (the richest, then the nearest home).
const SPOTS_MAX: usize = 400;

/// Rich metal the deposit features don't mark (maps of metal ground, painted patches): the
/// best extractor-sized spots on a lattice an extractor apart, away from marked deposits.
pub(crate) fn find_metal_spots(sim: &Battle, marked: &[Deposit], fp: (u32, u32), home: FxVec3) -> Vec<Deposit> {
    let step = fp.0.max(fp.1) as i32 + 2;
    let (w, h) = (sim.world.width as i32, sim.world.height as i32);
    let mut spots: Vec<(i64, i64, FxVec3)> = Vec::new();
    for z in (0..h - fp.1 as i32).step_by(step as usize) {
        for x in (0..w - fp.0 as i32).step_by(step as usize) {
            let metal = sim.world.metal_under((x, z), fp);
            // Only where extractors may stand: over a deposit, or anywhere on a metal world.
            if metal < SPOT_METAL * (fp.0 * fp.1) as i64 || !sim.world.metal_world() && !sim.world.ore_under((x, z), fp) {
                continue;
            }
            let pos = sim.world.anchor_to_pos((x + fp.0 as i32 / 2, z + fp.1 as i32 / 2), fp);
            if marked.iter().any(|d| d.pos.within_xz(pos, Fx::from_int(64))) {
                continue;
            }
            spots.push((metal, (pos - home).xz().length_sq_raw() as i64, pos));
        }
    }
    spots.sort_unstable_by_key(|&(metal, d, p)| (std::cmp::Reverse(metal), d, p.x.0, p.z.0));
    spots.truncate(SPOTS_MAX);
    spots.into_iter().map(|(metal, _, pos)| Deposit { pos, metal, owner: None, ours: None, wreck: None, avoid_until: 0, losses: 0, regions: Vec::new(), marked: false, far: false }).collect()
}

pub(crate) fn find_vents(sim: &Battle) -> Vec<Vent> {
    let mut out: Vec<Vent> = Vec::new();
    for f in sim.features {
        if f.alive && sim.data.features[f.def].geothermal && !out.iter().any(|v| v.pos.within_xz(f.pos, Fx::from_int(48))) {
            out.push(Vent { pos: f.pos, avoid_until: 0, regions: Vec::new() });
        }
    }
    out
}

/// Terrain region of a unit standing at `pos` (looking around a little when it stands on
/// an impassable cell, e.g. inside a factory yard). 0 = none found.
pub(crate) fn region_at(world: &World, spec: &MoveSpec, pos: FxVec3) -> Region {
    let a = World::pos_to_anchor(pos, spec.footprint);
    for r in 0..=3i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let c = world.component(spec, (a.0 + dx, a.1 + dz));
                if c != 0 {
                    return c;
                }
            }
        }
    }
    0
}

/// Regions touching the cells within `slack` cells of `pos`.
pub(crate) fn regions_near(world: &World, spec: &MoveSpec, pos: FxVec3, slack: i32) -> Vec<Region> {
    let a = World::pos_to_anchor(pos, spec.footprint);
    let mut out: Vec<Region> = Vec::new();
    for dz in -slack..=slack {
        for dx in -slack..=slack {
            let c = world.component(spec, (a.0 + dx, a.1 + dz));
            if c != 0 && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Whether a unit with movement `spec` at `from` can get within `slack` cells of `to`.
pub(crate) fn can_reach(world: &World, spec: &MoveSpec, from: FxVec3, to: FxVec3, slack: i32) -> bool {
    let r = region_at(world, spec, from);
    r != 0 && world.region_within(spec, r, World::pos_to_anchor(to, spec.footprint), slack)
}

/// How far every cell lies from a movement region (cells, Chebyshev, capped at 254): what
/// ships of a class in that sea can get within gun range of, and where a hover or naval
/// transport can take units on or set them down. One sweep per class and sea answers every
/// such question after it.
#[derive(Clone, Debug)]
pub(crate) struct Reach {
    pub spec: MoveSpec,
    pub region: Region,
    w: i32,
    h: i32,
    dist: Vec<u8>,
    /// Per enemy start: the nearest point of the region (where a fleet looks for the
    /// enemy when it knows of nothing to hit).
    pub coast: Vec<(FxVec3, Option<FxVec3>)>,
}

impl Reach {
    pub fn new(world: &World, spec: &MoveSpec, region: Region) -> Reach {
        let (w, h) = (world.width as i32, world.height as i32);
        let mut dist = vec![u8::MAX; (w.max(0) * h.max(0)) as usize];
        // (The map's regions a row at a time: a module asking cell by cell spends most of a
        // think on the largest maps' million cells.)
        let mut row = Vec::new();
        for (z, line) in dist.chunks_exact_mut(w.max(1) as usize).enumerate() {
            world.component_row(spec, z as i32, &mut row);
            for (d, &c) in line.iter_mut().zip(&row) {
                if c == region {
                    *d = 0;
                }
            }
        }
        spread(&mut dist, w.max(0) as usize, h.max(0) as usize);
        Reach { spec: *spec, region, w, h, dist, coast: Vec::new() }
    }

    /// Cells between `pos` and the region (0 inside it).
    pub fn cells_to(&self, pos: FxVec3) -> i32 {
        if self.w <= 0 || self.h <= 0 {
            return i32::MAX;
        }
        let (x, z) = World::pos_to_anchor(pos, self.spec.footprint);
        let (x, z) = (x.clamp(0, self.w - 1), z.clamp(0, self.h - 1));
        self.dist.get((z * self.w + x) as usize).map_or(i32::MAX, |&d| d as i32)
    }
}

/// Spreads the distances out from the cells at 0 of a `w` by `h` grid (the others at 255): each
/// cell's distance in cells to the nearest of them (Chebyshev: a diagonal step counts one), 255
/// for 255 and beyond (every cell, when none is at 0). Two sweeps, from the top left and back
/// from the bottom right, each cell taking the least of its neighbours' behind it, plus one: exact
/// for this measure. Each row sixteen cells at a time ([`Lanes`], WebAssembly's SIMD in a
/// module, as TA42 AI's own field, `sdk/ta42/brain/src/map.rs`): the starter kit's turn that
/// charts a fleet's sea on the largest maps takes under a twentieth of a turn's fuel, where a cell
/// at a time took over a sixth.
pub(crate) fn spread(d: &mut [u8], w: usize, h: usize) {
    if w == 0 || h == 0 {
        return;
    }
    let span = w.div_ceil(LANES) * LANES;
    // The row swept before, a cell of 255 before it and after it (`line[x..x + 3]` lies beside
    // cell `x`), and the row being swept, 255 past its end: cells off the map add nothing.
    let mut line = vec![u8::MAX; span + 2];
    let mut row = vec![u8::MAX; span];
    let mut sweep = |z: usize, first: bool, back: bool| {
        let cells = &mut d[z * w..(z + 1) * w];
        row[..w].copy_from_slice(cells);
        row[w..].fill(u8::MAX);
        sweep_row(&mut row, (!first).then_some(&line[..]), back);
        cells.copy_from_slice(&row[..w]);
        line[1..=w].copy_from_slice(&row[..w]);
    };
    for z in 0..h {
        sweep(z, z == 0, false);
    }
    for z in (0..h).rev() {
        sweep(z, z + 1 == h, true);
    }
}

/// One row of a sweep, sixteen cells at a time, west to east (east to west, `back`): each cell
/// takes the least of itself, the cell before it plus one and, with the row swept before
/// (`line`), the three cells of that row beside it plus one. `row` is a whole number of lanes.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn sweep_row(row: &mut [u8], line: Option<&[u8]>, back: bool) {
    let chunks = row.len() / LANES;
    let mut last = u8::MAX;
    for i in 0..chunks {
        let at = if back { chunks - 1 - i } else { i } * LANES;
        let mut v = Lanes::load(&row[at..]);
        if let Some(line) = line {
            let beside = Lanes::load(&line[at..]).min(Lanes::load(&line[at + 1..])).min(Lanes::load(&line[at + 2..]));
            v = v.min(beside.add(1));
        }
        v = if back { v.westward(last) } else { v.eastward(last) };
        last = if back { v.first() } else { v.last() };
        v.store(&mut row[at..]);
    }
}

/// How many cells a sweep takes at once.
const LANES: usize = 16;

/// Sixteen cells of a row, west to east: WebAssembly's SIMD in the module (its whole numbers
/// exact alike on every processor, and in Pulley), plain bytes elsewhere (the tests, the same
/// steps lane by lane).
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
struct Lanes(core::arch::wasm32::v128);

#[cfg(target_arch = "wasm32")]
impl Lanes {
    #[inline]
    #[target_feature(enable = "simd128")]
    fn load(b: &[u8]) -> Lanes {
        let b: &[u8; LANES] = b[..LANES].try_into().unwrap();
        // SAFETY: sixteen bytes to read (WebAssembly's loads want no alignment).
        Lanes(unsafe { core::arch::wasm32::v128_load(b.as_ptr().cast()) })
    }

    #[inline]
    #[target_feature(enable = "simd128")]
    fn store(self, b: &mut [u8]) {
        let b: &mut [u8; LANES] = (&mut b[..LANES]).try_into().unwrap();
        // SAFETY: sixteen bytes to write.
        unsafe { core::arch::wasm32::v128_store(b.as_mut_ptr().cast(), self.0) }
    }

    #[inline]
    #[target_feature(enable = "simd128")]
    fn min(self, o: Lanes) -> Lanes {
        Lanes(core::arch::wasm32::u8x16_min(self.0, o.0))
    }

    /// Each lane plus `k`, at most 255.
    #[inline]
    #[target_feature(enable = "simd128")]
    fn add(self, k: u8) -> Lanes {
        use core::arch::wasm32::*;
        Lanes(u8x16_add_sat(self.0, u8x16_splat(k)))
    }

    /// Each lane the least of itself and every lane west of it plus the lanes between (in four
    /// doublings), and of `last`, the cell just west of them all, plus its distance.
    #[inline]
    #[target_feature(enable = "simd128")]
    fn eastward(self, last: u8) -> Lanes {
        use core::arch::wasm32::*;
        let none = u8x16_splat(u8::MAX);
        let mut v = self.0;
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14>(v, none), u8x16_splat(1)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<16, 16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13>(v, none), u8x16_splat(2)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<16, 16, 16, 16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11>(v, none), u8x16_splat(4)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<16, 16, 16, 16, 16, 16, 16, 16, 0, 1, 2, 3, 4, 5, 6, 7>(v, none), u8x16_splat(8)));
        Lanes(u8x16_min(v, u8x16_add_sat(u8x16_splat(last), u8x16(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16))))
    }

    /// [`Lanes::eastward`] the other way: from the east, `last` the cell just east of them all.
    #[inline]
    #[target_feature(enable = "simd128")]
    fn westward(self, last: u8) -> Lanes {
        use core::arch::wasm32::*;
        let none = u8x16_splat(u8::MAX);
        let mut v = self.0;
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16>(v, none), u8x16_splat(1)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 16>(v, none), u8x16_splat(2)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 16, 16, 16>(v, none), u8x16_splat(4)));
        v = u8x16_min(v, u8x16_add_sat(i8x16_shuffle::<8, 9, 10, 11, 12, 13, 14, 15, 16, 16, 16, 16, 16, 16, 16, 16>(v, none), u8x16_splat(8)));
        Lanes(u8x16_min(v, u8x16_add_sat(u8x16_splat(last), u8x16(16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1))))
    }

    #[inline]
    #[target_feature(enable = "simd128")]
    fn first(self) -> u8 {
        core::arch::wasm32::u8x16_extract_lane::<0>(self.0)
    }

    #[inline]
    #[target_feature(enable = "simd128")]
    fn last(self) -> u8 {
        core::arch::wasm32::u8x16_extract_lane::<15>(self.0)
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
struct Lanes([u8; LANES]);

#[cfg(not(target_arch = "wasm32"))]
impl Lanes {
    fn load(b: &[u8]) -> Lanes {
        Lanes(b[..LANES].try_into().unwrap())
    }

    fn store(self, b: &mut [u8]) {
        b[..LANES].copy_from_slice(&self.0);
    }

    fn min(self, o: Lanes) -> Lanes {
        Lanes(std::array::from_fn(|i| self.0[i].min(o.0[i])))
    }

    fn add(self, k: u8) -> Lanes {
        Lanes(self.0.map(|c| c.saturating_add(k)))
    }

    /// The lanes moved `k` east (`k` lanes of 255 coming in from the west), or west.
    fn moved(self, k: usize, east: bool) -> Lanes {
        Lanes(std::array::from_fn(|i| if east { i.checked_sub(k) } else { Some(i + k).filter(|&j| j < LANES) }.map_or(u8::MAX, |j| self.0[j])))
    }

    fn eastward(self, last: u8) -> Lanes {
        let mut v = self;
        for k in [1, 2, 4, 8] {
            v = v.min(v.moved(k, true).add(k as u8));
        }
        v.min(Lanes(std::array::from_fn(|i| last.saturating_add(i as u8 + 1))))
    }

    fn westward(self, last: u8) -> Lanes {
        let mut v = self;
        for k in [1, 2, 4, 8] {
            v = v.min(v.moved(k, false).add(k as u8));
        }
        v.min(Lanes(std::array::from_fn(|i| last.saturating_add((LANES - i) as u8))))
    }

    fn first(self) -> u8 {
        self.0[0]
    }

    fn last(self) -> u8 {
        self.0[LANES - 1]
    }
}

impl Deposit {
    /// Whether a builder with movement `spec` standing in `region` can work on this deposit.
    pub fn reachable(&mut self, world: &World, spec: &MoveSpec, region: Region, slack: i32) -> bool {
        reachable_cached(&mut self.regions, world, spec, self.pos, region, slack)
    }
}

impl Vent {
    pub fn reachable(&mut self, world: &World, spec: &MoveSpec, region: Region, slack: i32) -> bool {
        reachable_cached(&mut self.regions, world, spec, self.pos, region, slack)
    }
}

fn reachable_cached(cache: &mut Vec<(MoveSpec, i32, Vec<Region>)>, world: &World, spec: &MoveSpec, pos: FxVec3, region: Region, slack: i32) -> bool {
    if region == 0 {
        return false;
    }
    if let Some((_, _, rs)) = cache.iter().find(|(s, sl, _)| s == spec && *sl == slack) {
        return rs.binary_search(&region).is_ok();
    }
    let rs = regions_near(world, spec, pos, slack);
    let ok = rs.binary_search(&region).is_ok();
    cache.push((*spec, slack, rs));
    ok
}

/// A coarse grid of summed strengths (enemy threat, anti-air cover...).
#[derive(Clone, Debug)]
pub(crate) struct Grid {
    w: i64,
    h: i64,
    v: Vec<i64>,
}

/// Grid cell size in pixels.
pub(crate) const GRID_CELL: i64 = 256;

impl Grid {
    pub fn new(sim: &Battle) -> Grid {
        let (w, h) = sim.world.size_px();
        let (w, h) = (w.to_int() / GRID_CELL + 1, h.to_int() / GRID_CELL + 1);
        Grid { w, h, v: vec![0; (w * h) as usize] }
    }

    pub fn clear(&mut self) {
        self.v.iter_mut().for_each(|x| *x = 0);
    }

    fn cell(&self, pos: FxVec3) -> (i64, i64) {
        ((pos.x.to_int() / GRID_CELL).clamp(0, self.w - 1), (pos.z.to_int() / GRID_CELL).clamp(0, self.h - 1))
    }

    pub fn add(&mut self, pos: FxVec3, value: i64) {
        let (x, z) = self.cell(pos);
        self.v[(z * self.w + x) as usize] += value;
    }

    /// Adds `value` to every cell within `radius` pixels of `pos`.
    pub fn add_disc(&mut self, pos: FxVec3, radius: i64, value: i64) {
        let (cx, cz) = self.cell(pos);
        let r = radius / GRID_CELL + 1;
        for z in (cz - r).max(0)..=(cz + r).min(self.h - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.w - 1) {
                let (px, pz) = (x * GRID_CELL + GRID_CELL / 2, z * GRID_CELL + GRID_CELL / 2);
                let (dx, dz) = (px - pos.x.to_int(), pz - pos.z.to_int());
                if dx * dx + dz * dz <= (radius + GRID_CELL / 2) * (radius + GRID_CELL / 2) {
                    self.v[(z * self.w + x) as usize] += value;
                }
            }
        }
    }

    /// Sum over the cells within `radius` pixels of `pos` (whole cells).
    pub fn around(&self, pos: FxVec3, radius: i64) -> i64 {
        let (cx, cz) = self.cell(pos);
        let r = (radius + GRID_CELL / 2) / GRID_CELL;
        let mut sum = 0;
        for z in (cz - r).max(0)..=(cz + r).min(self.h - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.w - 1) {
                sum += self.v[(z * self.w + x) as usize];
            }
        }
        sum
    }

    pub fn at(&self, pos: FxVec3) -> i64 {
        let (x, z) = self.cell(pos);
        self.v[(z * self.w + x) as usize]
    }
}

#[cfg(test)]
mod tests {
    /// The spread the two sweeps replaced: out from the cells at 0 a cell at a time, breadth
    /// first, no further than 254.
    fn spread_a_cell_at_a_time(d: &mut [u8], w: i32, h: i32) {
        let mut queue = std::collections::VecDeque::new();
        for z in 0..h {
            for x in 0..w {
                if d[(z * w + x) as usize] == 0 {
                    queue.push_back((x, z));
                }
            }
        }
        while let Some((x, z)) = queue.pop_front() {
            let d0 = d[(z * w + x) as usize];
            if d0 >= u8::MAX - 1 {
                continue;
            }
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= w || nz >= h {
                        continue;
                    }
                    let i = (nz * w + nx) as usize;
                    if d[i] == u8::MAX {
                        d[i] = d0 + 1;
                        queue.push_back((nx, nz));
                    }
                }
            }
        }
    }

    #[test]
    fn the_two_sweeps_measure_as_the_spread_a_cell_at_a_time_did() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        // (Grids with no cell inside, one, a few, many; distances past 255; a line, a column.)
        for (w, h) in [(1, 1), (1, 9), (9, 1), (7, 5), (40, 30), (300, 290), (600, 3), (2, 700)] {
            for inside in [0, 1, 5, 50, 1000] {
                let mut swept: Vec<u8> = (0..w * h).map(|_| if next() % 1000 < inside { 0 } else { u8::MAX }).collect();
                let mut spread = swept.clone();
                super::spread(&mut swept, w, h);
                spread_a_cell_at_a_time(&mut spread, w as i32, h as i32);
                assert_eq!(swept, spread, "{w} by {h}, {inside} cells in 1,000 inside");
            }
        }
        for (w, h, x, z) in [(400, 400, 0, 0), (400, 400, 399, 399), (520, 260, 260, 130), (513, 1, 256, 0)] {
            let mut swept = vec![u8::MAX; w * h];
            swept[z * w + x] = 0;
            let mut spread = swept.clone();
            super::spread(&mut swept, w, h);
            spread_a_cell_at_a_time(&mut spread, w as i32, h as i32);
            assert_eq!(swept, spread, "{w} by {h}, the cell ({x}, {z}) alone inside");
        }
    }
}
