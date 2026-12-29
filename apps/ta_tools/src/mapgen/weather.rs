//! The land weathered. [`super::terrain`] lays out where the high ground, the low ground and the sea are; its
//! cliffs come out as wide everywhere as they are anywhere, their lips and the shores as smooth as the noise
//! they follow. Here rock and water break them up as they do: the lines of the cliffs jagged, buttresses
//! standing out of them and gullies cut back into them, notches in their rims, scree fanned out at their feet;
//! coves and points along the shores, rocks standing off them; and in the open what its world has there: rounded
//! hills, tors and crags of the rock below, buttes, pools, pits of lava, craters.
//!
//! What a battle needs stays as it was laid out ([`free`]): the bases, the deposits and the vents, the tracks and
//! the ways a tank drives between the bases, the harbours, the fords, the villages. It is done once everything
//! stands on the land, so that nothing placed there moves for it.

use rayon::prelude::*;

use super::field::{Field, distance};
use super::noise::{fbm, lerp, perlin, ridged, smoothstep, unit, worley};
use super::pieces;
use super::place::Placed;
use super::terrain::{Land, drivable, label_regions, whole};
use super::tracks::Tracks;

/// How a world's land is weathered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// How far the cliffs' lines wander and how craggy they are (0 as laid out, 1 as rock breaks).
    pub cliffs: f32,
    /// How far the shores do (0 as laid out; a real place's outline a little, 1 coves and points).
    pub shores: f32,
    /// How often the cliffs' rims rise into crests of rock, and how high (0 never, 1 half their length).
    pub crests: f32,
    /// Tors and craggy hills in the open, this many to a million cells, how flat their tops are (0 crags,
    /// 1 buttes) and the biggest's half width (cells).
    pub tors: f32,
    pub flat: f32,
    pub hills: f32,
    /// Rocks standing in the shallows, this many to a thousand cells of them.
    pub stacks: f32,
    /// Rounded hills in the open, this many to a million cells: a tank drives over most of them.
    pub mounds: f32,
    /// Heaps of lava ([`pieces::heaps`]), about this many to a million cells where the ground is open and even.
    pub heaps: f32,
    /// Pools (of water, or a lava world's pits), this many to a million cells where the land lies low enough, and how
    /// high the ground is heaped round them (0 their shores gentle, 1 rims of rock).
    pub pools: f32,
    pub rims: f32,
    /// Craters, this many to a million cells: most of them small.
    pub craters: f32,
    /// How round the rocks in the open are: 0 broken into ridges, 1 heaped in domes, as lava is.
    pub round: f32,
}

impl Weather {
    pub const NONE: Weather = Weather { cliffs: 0.0, shores: 0.0, crests: 0.0, tors: 0.0, flat: 0.0, hills: 0.0, stacks: 0.0, mounds: 0.0, heaps: 0.0, pools: 0.0, rims: 0.0, craters: 0.0, round: 0.0 };
}

/// A rise between two cells of a three by three that makes a cliff (height units): more than anything climbs.
const CLIFF: f32 = 15.0;
/// How far from a cliff the ground changes with it (cells).
const REACH: f32 = 9.0;

/// A water smaller than this (cells) is a pool: narrower than the shores of a sea wander, which left oases dry.
const POOL: usize = 400;
/// And one smaller than this no water at all: a hole in the shape of its cells.
const PUDDLE: usize = 5;
/// Nor is this little land by itself, and no higher than that over the water, an island: a grain of sand (cells, units).
const GRAIN: usize = 4;
const GRAIN_HIGH: f32 = 2.0;

/// Where the ground may change: 1, and 0 where a battle needs it as it was laid out, a few cells between.
pub struct Free {
    /// Into anything: a crag, a pit.
    pub all: Field,
    /// Into what a tank still drives over: on the ways between the bases too.
    pub gentle: Field,
}

/// Where the ground of `land` may change. `sites` are the cells whose ground must stay (deposits, vents), `way` those
/// a tank takes between the bases.
pub fn free(land: &Land, tracks: Option<&Tracks>, sites: &[bool], way: &[bool], squares: &[(f32, f32, f32)]) -> Free {
    let (w, h) = (land.w, land.h);
    let mut f = Field::new(w, h, 1.0);
    let mut hold = |cells: &[bool], held: f32, clear: f32| {
        if cells.iter().any(|&c| c) {
            let d = distance(w, h, cells);
            f.data.par_iter_mut().zip(&d.data).for_each(|(v, &d)| *v = v.min(smoothstep(held, clear, d)));
        }
    };
    hold(sites, 3.0, 7.0);
    let round = |points: &[(f32, f32)]| {
        let mut c = vec![false; w * h];
        for &(x, z) in points {
            c[(z.max(0.0) as usize).min(h - 1) * w + (x.max(0.0) as usize).min(w - 1)] = true;
        }
        c
    };
    hold(&round(&land.starts), 26.0, 38.0);
    hold(&round(&land.fords), 9.0, 15.0);
    if !land.void.is_empty() {
        hold(&land.void, 2.0, 6.0);
        let laid: Vec<bool> = land.gantry.iter().zip(&land.road).map(|(&g, &r)| g || r).collect();
        hold(&laid, 2.0, 6.0);
    }
    // A harbour: deep water close in by the shore, which no shore falls to by itself.
    if land.sea > 0.0 {
        let dry: Vec<bool> = land.height.data.iter().map(|&v| v >= land.sea).collect();
        let off = distance(w, h, &dry);
        let berths: Vec<bool> = land.height.data.iter().zip(&off.data).map(|(&v, &d)| land.sea - v > 27.0 && d > 0.0 && d < 7.0).collect();
        hold(&berths, 9.0, 16.0);
    }
    if let Some(t) = tracks {
        f.data.par_iter_mut().zip(&t.dist.data).for_each(|(v, &d)| *v = v.min(smoothstep(2.5, 6.0, d)));
    }
    for &(sx, sz, r) in squares {
        f.data.par_iter_mut().enumerate().for_each(|(i, v)| *v = v.min(smoothstep(r + 4.0, r + 10.0, ((i % w) as f32 - sx).hypot((i / w) as f32 - sz))));
    }
    let mut all = f.clone();
    if way.iter().any(|&c| c) {
        let d = distance(w, h, way);
        all.data.par_iter_mut().zip(&d.data).for_each(|(v, &d)| *v = v.min(smoothstep(3.5, 7.5, d)));
    }
    // (On a symmetric map, as its twin: only one of the two halves is weathered.)
    let both = |f: Field| if land.sym.on { Field::from_fn(w, h, |x, z| f.at(x, z).min(f.data[land.sym.twin_index(z * w + x)])) } else { f };
    Free { all: both(all), gentle: both(f) }
}

/// Where the weather has cut a stretch of the land off that a tank could drive to: for each such stretch a place on
/// what it was joined to and one on it (cells). `before` and `after` are the heights and the cells closed to a tank at
/// any height (what stands there, the void): a pass the ground alone leaves open the trees in it may close. Stretches
/// smaller than a camp do not count, but each of the `sites` (cells to build at: deposits, vents) does.
pub fn cut_off(before: (&Field, &[bool]), after: (&Field, &[bool]), sea: f32, sites: &[(usize, usize)]) -> Vec<((f32, f32), (f32, f32))> {
    const NONE: u32 = u32::MAX;
    let (w, h) = (before.0.w, before.0.h);
    let regions = |(f, closed): (&Field, &[bool])| label_regions(w, h, &drivable(f, sea, Some(closed)));
    let ((was, large), (now, sizes)) = (regions(before), regions(after));
    // The cells within five of one (nearest first where compared), and the stretch each is of.
    let round = |of: &'_ [u32], x: usize, z: usize| -> Vec<(i64, usize, u32)> {
        (0..121i64)
            .filter_map(|k| {
                let (dx, dz) = (k % 11 - 5, k / 11 - 5);
                let (xx, zz) = (x as i64 + dx, z as i64 + dz);
                let i = (xx >= 0 && zz >= 0 && xx < w as i64 && zz < h as i64).then_some(zz as usize * w + xx as usize)?;
                (of[i] != NONE).then_some((dx * dx + dz * dz, i, of[i]))
            })
            .collect()
    };
    // Places all over the map, and by every site: the stretch each lay on, and what it lies on now (the nearest one to
    // it; by a site all a builder may stand on, the largest first).
    let foot = |i: usize| ((i % w) as f32 + 1.0, (i / w) as f32 + 1.0);
    let mut places: std::collections::BTreeMap<u32, Vec<(Vec<u32>, (f32, f32))>> = Default::default();
    for z in (8..h).step_by(16) {
        for x in (8..w).step_by(16) {
            let old = was[z * w + x];
            if old == NONE || large[old as usize] < 1500 {
                continue;
            }
            if let Some((_, _, new)) = round(&now, x, z).into_iter().filter(|&(.., l)| sizes[l as usize] >= 700).min() {
                places.entry(old).or_default().push((vec![new], foot(z * w + x)));
            }
        }
    }
    for &(x, z) in sites {
        // (Its own ground is open, and there a tank stood.)
        let Some((_, i, old)) = round(&was, x, z).into_iter().max_by_key(|&(d, i, l)| (large[l as usize], std::cmp::Reverse((d, i)))) else { continue };
        let mut on: Vec<u32> = round(&now, i % w, i / w).into_iter().map(|(.., l)| l).collect();
        on.sort_unstable_by_key(|&l| (std::cmp::Reverse(sizes[l as usize]), l));
        on.dedup();
        places.entry(old).or_default().push((on, foot(i)));
    }
    // Of what a stretch has come apart into, the piece with the most of these places is what the others were joined to.
    let mut out = Vec::new();
    for places in places.values() {
        let mut most = std::collections::BTreeMap::<u32, usize>::new();
        places.iter().flat_map(|(on, _)| on).for_each(|&l| *most.entry(l).or_default() += 1);
        let Some((&main, _)) = most.iter().max_by_key(|&(&l, &n)| (n, std::cmp::Reverse(l))) else { continue };
        let Some(&(_, home)) = places.iter().find(|(on, _)| on.contains(&main)) else { continue };
        // (One way to each piece; places with no ground left by them are each on their own.)
        let mut told = std::collections::BTreeSet::new();
        for (on, at) in places.iter().filter(|(on, _)| !on.contains(&main)) {
            if on.first().is_none_or(|&l| told.insert(l)) {
                out.push((home, *at));
            }
        }
    }
    out
}

/// The land of `land` weathered as `how` says where `free` lets it; what stands on it (`placed`) keeps its feet
/// dry, or wet, but the trees (which of its names are) fall where the ground grows too steep for them. The
/// distances to the water, and a winter world's ice, follow. Returns the ground the sea took from under what stands
/// there, each cell with the height the weather has it at ([`taken`]).
pub fn weather(land: &mut Land, how: &Weather, free: &Free, placed: &mut Placed, trees: &[bool], seed: u32) -> Vec<(usize, f32)> {
    if *how == Weather::NONE {
        return Vec::new();
    }
    let (w, h) = (land.w, land.h);
    let sym = land.sym;
    // (On a symmetric map the first half is weathered and the second is its twin, the line between them left.)
    let half = |f: &Field| Field::from_fn(w, h, |x, z| f.at(x, z) * if sym.on { smoothstep(1.0, 10.0, sym.side(x as f32, z as f32)) } else { 1.0 });
    let (mut gentle, mut free) = (half(&free.gentle), half(&free.all));
    let mirror = |f: &mut Field| {
        if sym.on {
            for i in 0..w * h {
                if !sym.first((i % w) as f32, (i / w) as f32) {
                    f.data[i] = f.data[sym.twin_index(i)];
                }
            }
        }
    };
    let mut laid = land.height.clone();
    let mut fell = 0;
    // The waterline: a level the ground passes through (a winter world's ice lies level at its shore).
    let mut wet: Vec<bool> = if land.ice.is_empty() { laid.data.iter().map(|&v| v < land.sea).collect() } else { land.ice.clone() };
    // (Pools have banks of their own, and the trees that stood where their water is now are gone.)
    let pools = if land.ice.is_empty() { pools(w, h, &wet, seed) } else { None };
    if let Some(off) = &pools {
        laid = banks(&laid, off, land.sea, &free);
        mirror(&mut laid);
        wet = laid.data.iter().map(|&v| v < land.sea).collect();
        fell += (0..w * h).filter(|&i| wet[i] && fall(placed, trees, i)).count();
    }
    let shores = wet.iter().any(|&v| v).then(|| {
        let (out, inn) = (distance(w, h, &wet), distance(w, h, &wet.iter().map(|v| !v).collect::<Vec<_>>()));
        Field::from_fn(w, h, |x, z| out.at(x, z).max(inn.at(x, z)))
    });
    // 1. The lines of the cliffs and the shores wander: the ground there is read a little way off.
    let bears = |i: usize| pools.as_ref().map_or(1.0, |off| smoothstep(6.0, 12.0, off.data[i]));
    let cliffs = rises(&laid, CLIFF, land.sea - 6.0);
    let off = if cliffs.iter().any(|&c| c) { distance(w, h, &cliffs) } else { Field::new(w, h, 1e6) };
    let wander = |x: f32, z: f32, scales: &[(f32, f32)], which: u32| {
        scales.iter().enumerate().fold((0.0, 0.0), |(dx, dz), (k, &(size, amount))| {
            let s = seed ^ which.wrapping_add(k as u32 * 977);
            (dx + amount * perlin(x / size, z / size, s) * 1.7, dz + amount * perlin(x / size + 7.7, z / size - 3.1, s ^ 0x5bd1) * 1.7)
        })
    };
    let mut ground = Field::from_fn(w, h, |x, z| {
        let i = z * w + x;
        let (fx, fz) = (x as f32, z as f32);
        let rock = how.cliffs * free.data[i] * bears(i) * smoothstep(REACH, 1.5, off.data[i]);
        let shore = shores.as_ref().map_or(0.0, |d| how.shores * free.data[i] * bears(i) * smoothstep(20.0, 7.0, d.data[i]));
        if rock <= 0.0 && shore <= 0.0 {
            return laid.data[i];
        }
        let a = wander(fx, fz, &[(21.0, 5.2), (8.5, 2.8), (3.6, 0.9)], 0x7101);
        let b = wander(fx, fz, &[(46.0, 10.0), (19.0, 6.4), (8.0, 3.4), (3.7, 1.3)], 0x7202);
        laid.sample(fx + a.0 * rock + b.0 * shore, fz + a.1 * rock + b.1 * shore)
    });
    mirror(&mut ground);
    // 2. The cliffs as rock breaks: buttresses and gullies in their faces, notches in their rims, scree below.
    if how.cliffs > 0.0 {
        let cliffs = rises(&ground, CLIFF, land.sea - 6.0);
        if cliffs.iter().any(|&c| c) {
            let off = distance(w, h, &cliffs);
            let (low, high) = (extreme(&ground, 5, f32::min), extreme(&ground, 5, f32::max));
            let was = ground.clone();
            ground = Field::from_fn(w, h, |x, z| {
                let i = z * w + x;
                let v = was.data[i];
                let near = smoothstep(REACH, 0.8, off.data[i]) * free.data[i] * bears(i) * how.cliffs;
                let (lo, hi) = (low.data[i].max(land.sea - 8.0), high.data[i]);
                let tall = hi - lo;
                if near <= 0.0 || tall < CLIFF {
                    return v;
                }
                let (fx, fz) = (x as f32, z as f32);
                let up = ((v - lo) / tall).clamp(0.0, 1.0);
                // The face: ribs standing out and gullies cut in, deepest half way up.
                let ribs = ridged(fx / 9.0, fz / 9.0, seed ^ 0x7303, 3) - 0.42;
                let mut out = v + tall * 0.55 * ribs * (4.0 * up * (1.0 - up)).sqrt() * near;
                // The rim: notched, here and there a stretch fallen away, rocks standing on it between.
                let fallen = smoothstep(0.1, 0.42, fbm(fx / 11.0, fz / 11.0, seed ^ 0x7404, 2));
                let notch = smoothstep(0.12, 0.5, perlin(fx / 4.2, fz / 4.2, seed ^ 0x7505));
                let rim = smoothstep(0.62, 0.95, up) * smoothstep(7.0, 1.2, off.data[i]) * near;
                out -= tall * (0.34 * fallen + 0.22 * notch) * rim;
                out += (tall * 0.12).min(9.0) * smoothstep(0.15, 0.55, perlin(fx / 3.4, fz / 3.4, seed ^ 0x7606)) * rim * (1.0 - fallen);
                // The foot: scree fanned out, most where the rim has fallen.
                let fan = 0.35 + 0.65 * smoothstep(-0.15, 0.35, fbm(fx / 10.0, fz / 10.0, seed ^ 0x7404, 2));
                out += tall * 0.3 * fan * smoothstep(0.42, 0.05, up) * smoothstep(8.0, 0.5, off.data[i]) * near;
                out = out.clamp(lo - 1.0, hi + 8.0);
                // Along some of it a crest: the rock standing over the ground behind, broken along its length.
                let along = smoothstep(0.32 - 0.5 * how.crests, 0.62 - 0.5 * how.crests, fbm(fx / 26.0, fz / 26.0, seed ^ 0x7f1f, 2));
                if along > 0.0 && how.crests > 0.0 {
                    let bump = smoothstep(0.35, 0.8, up) * smoothstep(8.5, 2.0, off.data[i]) * free.data[i] * bears(i);
                    out += (12.0 + 0.62 * tall) * along * bump * (0.3 + 0.95 * ridged(fx / 8.5, fz / 8.5, seed ^ 0x7f2f, 3)) * (1.0 - 0.7 * fallen);
                }
                out
            });
            mirror(&mut ground);
        }
    }
    // 3. What stands and lies in the open.
    let (sea, frozen) = (land.sea, !land.ice.is_empty());
    let dig = |ground: &mut Field, rough: &mut [f32], free: &Field, room: &Field| {
        let mut pools = 0;
        if how.pools <= 0.0 || sea <= 0.0 || frozen {
            return pools;
        }
        scatter(w, h, 22.0, seed ^ 0x8a0a, |x, z, k| {
            let u = |n: i32| unit(k, n, seed ^ 0x8b0b);
            let i = z.clamp(0.0, h as f32 - 1.0) as usize * w + x.clamp(0.0, w as f32 - 1.0) as usize;
            let over = ground.data[i] - sea;
            // (Fire breaks out along fissures as well.)
            let long = 1.0 + 0.6 * u(4) + 2.4 * how.rims * smoothstep(0.45, 1.0, u(6));
            let mut r = (2.6 + 3.8 * u(2) * u(2)).min((room.data[i] - 1.0) / (1.9 * long));
            let turn = u(5) * std::f32::consts::PI;
            // (A pit of fire lies in level ground, a smaller one where there is less of it; not across a cliff.)
            for _ in 0..if how.rims > 0.0 { 4 } else { 0 } {
                let mut level = true;
                Rise { x, z, r: r.max(1.0), long, turn }.each(w, h, 2.1, |k, _, _, d| level &= d > 2.1 || (ground.data[k] - ground.data[i]).abs() < 9.0);
                r *= if level { 1.0 } else { 0.7 };
            }
            // (Its floor deep enough to fill it, its sides no pit's but on worlds of fire.)
            let most = lerp(3.0 + 2.2 * r, 38.0, how.rims);
            if u(1) >= how.pools * 484.0 / 1e6 || !(3.0..most).contains(&over) || r < lerp(2.2, 1.7, how.rims) {
                return;
            }
            let pool = Rise { x, z, r, long, turn };
            let floor = sea - 5.0 - 2.0 * r;
            let heap = how.rims * (7.0 + 2.2 * r);
            pool.each(w, h, 2.3, |i, fx, fz, d| {
                let d = d + 0.26 * perlin(fx / 3.7, fz / 3.7, seed ^ 0x8c0c) + 0.13 * perlin(fx / 1.9, fz / 1.9, seed ^ 0x8d0d);
                let old = ground.data[i];
                let round = heap * smoothstep(0.85, 1.12, d) * smoothstep(2.05, 1.2, d) * (0.45 + 0.9 * ridged(fx / 4.4, fz / 4.4, seed ^ 0x8e0e, 3));
                let bank = lerp(1.75, 1.12, how.rims);
                let new = lerp(floor, old + round, smoothstep(0.5, bank, d));
                ground.data[i] = lerp(old, new, free.data[i]);
                if let Some(p) = rough.get_mut(i) {
                    *p = p.max(0.75 * smoothstep(0.8, 1.05, d) * smoothstep(1.75, 1.3, d) * free.data[i]);
                }
            });
            pools += 1;
        });
        pools
    };
    // (How far the ground may change round each cell: what must stay, and the cliffs and shores.)
    let room_of = |free: &Field| distance(w, h, &(0..w * h).map(|i| free.data[i] < 0.95 || shores.as_ref().is_some_and(|d| d.data[i] < 5.0)).collect::<Vec<bool>>());
    // Lava's pits of fire and its heaps before all else: those pieces of land want even ground of their own.
    let mut rough = vec![0.0f32; if how.heaps > 0.0 { w * h } else { 0 }];
    let mut pools = 0;
    if how.heaps > 0.0 {
        pools = dig(&mut ground, &mut rough, &free, &room_of(&free));
        let pits = distance(w, h, &rough.iter().zip(&ground.data).map(|(&r, &v)| r > 0.0 || v < sea).collect::<Vec<_>>());
        let open: Vec<bool> = (0..w * h).map(|i| free.data[i] > 0.99 && ground.data[i] > sea + 5.0 && pits.data[i] > 1.5 && land.void.get(i) != Some(&true) && shores.as_ref().is_none_or(|d| d.data[i] > 4.0)).collect();
        let share = |x: f32, z: f32| how.heaps * 169.0 / 1e6 * 1.6 * smoothstep(-0.3, 0.25, fbm(x / 80.0, z / 80.0, seed ^ 0x8f01, 2));
        let pieces = pieces::put(pieces::heaps(w * h, seed ^ 0x8f02), &mut ground, &open, &sym, seed ^ 0x8f03, share);
        // (Nothing else on their ground, nor in the pits.)
        for i in (0..w * h).filter(|&i| pits.data[i] < 1.5) {
            (free.data[i], gentle.data[i]) = (0.0, 0.0);
        }
        for p in &pieces.put {
            let piece = &pieces.all[p.piece];
            for i in 0..piece.w * piece.h {
                let k = (p.z + i / piece.w) * w + p.x + i % piece.w;
                (free.data[k], gentle.data[k]) = (0.0, 0.0);
            }
        }
        land.pieces = pieces;
    }
    let mut stood = placed.blocked.clone();
    for (i, &f) in placed.cells.iter().enumerate() {
        stood[i] |= f < 0xFFF0;
    }
    let taken = distance(w, h, &stood);
    let (room, room_gentle) = (room_of(&free), room_of(&gentle));
    let cell = |x: f32, z: f32| (z.clamp(0.0, h as f32 - 1.0) as usize) * w + x.clamp(0.0, w as f32 - 1.0) as usize;
    let void = |i: usize| land.void.get(i) == Some(&true);
    // Rounded hills, in groups with open ground between.
    let mut mounds = 0;
    scatter(w, h, 15.0, seed ^ 0x8101, |x, z, k| {
        let u = |n: i32| unit(k, n, seed ^ 0x8202);
        let i = cell(x, z);
        let here = 2.0 * smoothstep(-0.18, 0.3, fbm(x / 74.0, z / 74.0, seed ^ 0x8303, 2));
        if u(1) >= how.mounds * 225.0 / 1e6 * here || ground.data[i] <= land.sea + 4.0 || void(i) {
            return;
        }
        let long = 1.0 + 0.7 * u(4);
        let r = (4.0 + 8.0 * u(2) * u(2)).min((room_gentle.data[i] - 1.0) / (1.15 * long));
        if r < 3.4 {
            return;
        }
        let rise = Rise { x, z, r, long, turn: u(5) * std::f32::consts::PI };
        let high = (7.0 + 2.3 * r) * (0.65 + 0.6 * u(3));
        rise.each(w, h, 1.25, |i, fx, fz, d| {
            let d = d + 0.17 * perlin(fx / 5.5, fz / 5.5, seed ^ 0x8404);
            let up = smoothstep(1.06, 0.12, d) * (1.0 + 0.16 * perlin(fx / 4.0, fz / 4.0, seed ^ 0x8505));
            ground.data[i] += high * up * gentle.data[i];
        });
        mounds += 1;
    });
    // Craters: bowls with their rims thrown up round them, the big ones first.
    let mut craters: Vec<(Rise, f32)> = Vec::new();
    scatter(w, h, 9.0, seed ^ 0x8606, |x, z, k| {
        let u = |n: i32| unit(k, n, seed ^ 0x8707);
        let i = cell(x, z);
        if u(1) >= how.craters * 81.0 / 1e6 || void(i) {
            return;
        }
        let r = (1.5 + 0.5 / (u(2) + 0.045)).min((room_gentle.data[i] - 1.0) / 1.5);
        if r >= 1.5 {
            craters.push((Rise { x, z, r, long: 1.0 + 0.12 * u(4), turn: u(5) * std::f32::consts::PI }, 0.75 + 0.5 * u(3)));
        }
    });
    craters.sort_by(|a, b| b.0.r.total_cmp(&a.0.r));
    for (c, deep) in &craters {
        // (Their sides such as a tank climbs.)
        let deep = (deep * (2.0 + 2.6 * c.r).min(26.0)).min(3.5 * c.r);
        c.each(w, h, 1.7, |i, fx, fz, d| {
            let d = d + 0.10 * perlin(fx / (1.2 + 0.4 * c.r), fz / (1.2 + 0.4 * c.r), seed ^ 0x8808);
            let bowl = -deep * smoothstep(1.0, 0.35, d);
            let rim = deep * 0.42 * smoothstep(0.62, 1.0, d) * smoothstep(1.65, 1.02, d) * (1.0 + 0.5 * perlin(fx / 3.1, fz / 3.1, seed ^ 0x8909));
            ground.data[i] += (bowl + rim) * gentle.data[i];
        });
    }
    // Pools, where the land lies low enough for them.
    if how.heaps <= 0.0 {
        pools = dig(&mut ground, &mut rough, &free, &room);
    }
    let mut rocks: Vec<Tor> = Vec::new();
    scatter(w, h, 26.0, seed ^ 0x7707, |x, z, k| {
        let u = |n: i32| unit(k, n, seed ^ 0x7808);
        let i = cell(x, z);
        if u(1) >= how.tors * 676.0 / 1e6 || ground.data[i] <= land.sea + 5.0 || void(i) {
            return;
        }
        // As big as there is room for: mostly tors a few cells across, here and there a hill.
        let most = (room.data[i] - 1.5) / 1.45;
        let long = 1.0 + 0.8 * u(4);
        let r = (3.0 + (how.hills - 3.0) * u(2) * u(2) * u(2)).min(most / long.sqrt());
        if r < 2.6 {
            return;
        }
        rocks.push(Tor { x, z, r, high: (10.0 + 4.2 * r).min(24.0 + 2.6 * r) * (0.75 + 0.55 * u(3)), long, turn: u(5) * std::f32::consts::PI, base: None });
    });
    if how.stacks > 0.0 && land.ice.is_empty() && land.sea > 0.0 {
        scatter(w, h, 5.0, seed ^ 0x7909, |x, z, k| {
            let i = cell(x, z);
            let depth = land.sea - ground.data[i];
            // (In the shallows off the points and under the cliffs, in clusters.)
            let here = smoothstep(0.05, 0.4, perlin(x / 21.0, z / 21.0, seed ^ 0x7a0a));
            if !(1.0..13.0).contains(&depth) || free.data[i] < 0.95 || taken.data[i] < 3.0 || unit(k, 1, seed ^ 0x7b0b) >= how.stacks * 25.0 / 1e3 * here {
                return;
            }
            let u = unit(k, 2, seed ^ 0x7b0b);
            let r = 0.9 + 1.7 * u * u;
            rocks.push(Tor { x, z, r, high: 3.0 + 7.0 * unit(k, 3, seed ^ 0x7b0b) + 3.0 * u, long: 1.0 + 0.6 * unit(k, 4, seed ^ 0x7b0b), turn: unit(k, 5, seed ^ 0x7b0b) * std::f32::consts::PI, base: Some(land.sea) });
        });
    }
    for t in &rocks {
        t.stand(&mut ground, how, &free, seed);
    }
    mirror(&mut ground);
    // What stands on the land keeps its feet dry, and what stands in the water its own ground. (Until the map is
    // painted: then the sea has what it took, `taken`.)
    let drowned = if land.sea > 0.0 && land.ice.is_empty() {
        (0..w * h).filter(|&i| stood[i] && laid.data[i] >= land.sea && ground.data[i] < land.sea).map(|i| (i, whole(ground.data[i], land.sea))).collect()
    } else {
        Vec::new()
    };
    ground.data.par_iter_mut().enumerate().for_each(|(i, v)| {
        if stood[i] && land.sea > 0.0 {
            *v = if laid.data[i] < land.sea { laid.data[i] } else { v.max(land.sea + 1.0) };
        }
        // (The water's edge uneven: by a unit up or down where the ground lies near its level, but for the ways kept.)
        let near = (*v - land.sea).abs();
        let bump = if land.sea > 0.0 && land.ice.is_empty() && !stood[i] && near < 7.0 { (unit((i % w) as i32, (i / w) as i32, seed ^ 0x9f11) - 0.5) * 2.4 * smoothstep(7.0, 3.0, near) * free.data[i] } else { 0.0 };
        let new = if *v < land.sea { (*v + bump).min(land.sea - 0.1) } else { (*v + bump).max(land.sea) };
        *v = whole(if land.sea > 0.0 { new } else { *v }, land.sea);
    });
    mirror(&mut ground);
    if land.sea > 0.0 && land.ice.is_empty() {
        let (label, sizes) = label_regions(w, h, &ground.data.iter().map(|&v| v < land.sea).collect::<Vec<_>>());
        let puddle = |l: u32| sizes.get(l as usize).is_some_and(|&s| s < PUDDLE);
        ground.data.iter_mut().zip(&label).filter(|(_, l)| puddle(**l)).for_each(|(v, _)| *v = land.sea + 1.0);
    }
    if !land.ice.is_empty() {
        // (The ice is level: what the shore gave up to it freezes, and what stands out of it does not.)
        let ice = land.ice.iter().zip(&laid.data).find(|(i, _)| **i).map_or(0.0, |(_, &v)| v);
        land.ice = ground.data.iter().map(|&v| v <= ice + 0.5).collect();
        for (v, &frozen) in ground.data.iter_mut().zip(&land.ice) {
            if frozen {
                *v = ice;
            }
        }
        land.water_dist = distance(w, h, &land.ice);
    } else if land.sea > 0.0 && shores.is_some() {
        let now: Vec<bool> = ground.data.iter().map(|&v| v < land.sea).collect();
        land.water_dist = distance(w, h, &now);
    }
    land.height = ground;
    if sym.on && !rough.is_empty() {
        for i in 0..w * h {
            if !sym.first((i % w) as f32, (i / w) as f32) {
                rough[i] = rough[sym.twin_index(i)];
            }
        }
    }
    land.rough = rough;
    // No tree keeps its hold on a crag.
    let steep = land.height.ta_slope();
    for i in 0..w * h {
        if steep.data[i] > 17.0 && fall(placed, trees, i) {
            fell += 1;
            // (And its twin, whose slope may round the other way.)
            if sym.on && fall(placed, trees, sym.twin_index(i)) {
                fell += 1;
            }
        }
    }
    if fell > 0 {
        eprintln!("  {fell} trees fell");
    }
    let of = |pick: &dyn Fn(&&Tor) -> bool| rocks.iter().filter(|t| pick(t)).count();
    let (tors, crags, stacks) = (of(&|t| t.base.is_none() && t.r < 8.0), of(&|t| t.base.is_none() && t.r >= 8.0), of(&|t| t.base.is_some()));
    let twice = if sym.on { " (on both halves together about as many)" } else { "" };
    eprintln!("  weathered: {} pieces of land of {} kinds, {mounds} rounded hills, {tors} tors, {crags} craggy hills, {stacks} rocks in the shallows, {pools} pools, {} craters{twice}", land.pieces.put.len(), land.pieces.all.len(), craters.len());
    drowned
}

/// How far each cell lies from the shores of the pools (cells; less than nothing in them), their line as uneven as
/// water leaves it; none where there is a sea or a lake too, by which a pond more or less is nothing.
fn pools(w: usize, h: usize, wet: &[bool], seed: u32) -> Option<Field> {
    let (_, sizes) = label_regions(w, h, wet);
    if sizes.is_empty() || sizes.iter().any(|&s| s >= POOL) {
        return None;
    }
    let (out, inn) = (distance(w, h, wet), distance(w, h, &wet.iter().map(|v| !v).collect::<Vec<_>>()));
    let off = Field::from_fn(w, h, |x, z| out.at(x, z) - inn.at(x, z)).blurred(1);
    Some(Field::from_fn(w, h, |x, z| {
        let (fx, fz) = (x as f32, z as f32);
        off.at(x, z) - 0.3 + 1.9 * perlin(fx / 5.7, fz / 5.7, seed ^ 0x9b0b) + 0.9 * perlin(fx / 2.7, fz / 2.7, seed ^ 0x9c0c)
    }))
}

/// `laid` with the banks of its pools (`off`: cells from their shores): through the water's level steep enough that
/// their line does not follow the cells, from there on rising gently to the land round them.
fn banks(laid: &Field, off: &Field, sea: f32, free: &Field) -> Field {
    Field::from_fn(laid.w, laid.h, |x, z| {
        let (old, d) = (laid.at(x, z) - sea, off.at(x, z));
        if d > 12.0 {
            return laid.at(x, z);
        }
        let own = if d < 0.0 { (4.0 * d).max(d - 4.0).max(-10.0) } else { (3.4 * d).min(3.1 + 1.35 * d + 0.1 * d * d) };
        let land = lerp(own.min(old), old, smoothstep(7.0, 12.0, d));
        sea + lerp(old, lerp(own, land, smoothstep(2.0, 5.0, d)), free.at(x, z))
    })
}

/// What the sea took of the shores and the weathering left standing in it: the ground of the trees and stones (what is `small`)
/// whose feet it kept dry, `drowned`, where the water comes up to it; and then the land of a cell or a few hardly over the water
/// with nothing but water round them, a grain of sand. Each cell of them, and the height it goes down to: the weather's, or the
/// sea's bed round it. (A rock in the shallows stands higher; an islet that `laid` has as one stays.)
pub fn taken(ground: &Field, laid: &Field, sea: f32, placed: &Placed, small: &[bool], drowned: &[(usize, f32)]) -> Vec<(usize, f32)> {
    let (w, h) = (ground.w, ground.h);
    let round = |i: usize| {
        let (x, z) = ((i % w) as i64, (i / w) as i64);
        (0..9i64).filter(|&k| k != 4).map(move |k| (x + k % 3 - 1, z + k / 3 - 1)).filter(move |&(x, z)| x >= 0 && z >= 0 && x < w as i64 && z < h as i64).map(move |(x, z)| z as usize * w + x as usize)
    };
    let loose = |i: usize| !placed.blocked[i] && placed.cells[i] >= 0xFFF0 || small.get(placed.cells[i] as usize) == Some(&true);
    let mut ground = ground.clone();
    let mut out = Vec::new();
    // (From the water inwards: ground that dips under its level behind the shore is no sea.)
    let mut left: Vec<(usize, f32)> = drowned.iter().copied().filter(|&(i, _)| loose(i)).collect();
    loop {
        let (reached, dry): (Vec<_>, Vec<_>) = left.iter().partition(|(i, _)| round(*i).any(|j| ground.data[j] < sea));
        if reached.is_empty() {
            break;
        }
        reached.iter().for_each(|&(i, floor)| ground.data[i] = floor);
        out.extend(reached);
        left = dry;
    }
    let islands = |f: &Field| label_regions(w, h, &f.data.iter().map(|&v| v > sea).collect::<Vec<_>>());
    let ((now, sizes), (then, were)) = (islands(&ground), islands(laid));
    let grain = |label: &[u32], sizes: &[usize], i: usize| sizes.get(label[i] as usize).is_some_and(|&s| s < GRAIN);
    let mut grains: std::collections::BTreeMap<u32, Vec<usize>> = Default::default();
    for i in (0..w * h).filter(|&i| grain(&now, &sizes, i)) {
        grains.entry(now[i]).or_default().push(i);
    }
    for cells in grains.values() {
        let shore: Vec<usize> = cells.iter().flat_map(|&i| round(i)).filter(|j| !cells.contains(j)).collect();
        let alone = shore.iter().all(|&j| ground.data[j] < sea);
        let low = cells.iter().all(|&i| ground.data[i] <= sea + GRAIN_HIGH);
        if !alone || !low || !cells.iter().all(|&i| loose(i)) || cells.iter().any(|&i| grain(&then, &were, i)) {
            continue;
        }
        let floor = whole((shore.iter().map(|&j| ground.data[j]).sum::<f32>() / shore.len().max(1) as f32).min(sea - 1.0), sea);
        out.extend(cells.iter().map(|&i| (i, floor)));
    }
    out
}

/// Gives the sea what it took ([`taken`]), and the trees and stones there.
pub fn sink(ground: &mut Field, placed: &mut Placed, small: &[bool], taken: &[(usize, f32)]) {
    for &(i, floor) in taken {
        fall(placed, small, i);
        ground.data[i] = floor;
    }
}

/// Takes the tree in cell `i` away, if one stands there.
fn fall(placed: &mut Placed, trees: &[bool], i: usize) -> bool {
    let tree = trees.get(placed.cells[i] as usize) == Some(&true);
    if tree {
        placed.cells[i] = 0xFFFF;
        placed.blocked[i] = false;
        placed.count -= 1;
    }
    tree
}

/// Which cells lie on a rise steeper than `limit` over a three by three, above `floor`.
fn rises(f: &Field, limit: f32, floor: f32) -> Vec<bool> {
    let (lo, hi) = (extreme(f, 1, f32::min), extreme(f, 1, f32::max));
    lo.data.iter().zip(&hi.data).map(|(&a, &b)| b - a.max(floor) > limit).collect()
}

/// The least (`pick` min) or the most of the field within `r` cells of each, in a square.
fn extreme(f: &Field, r: i64, pick: fn(f32, f32) -> f32) -> Field {
    let across = Field::from_fn(f.w, f.h, |x, z| (1..=r).fold(f.at(x, z), |v, d| pick(v, pick(f.get(x as i64 - d, z as i64), f.get(x as i64 + d, z as i64)))));
    Field::from_fn(f.w, f.h, |x, z| (1..=r).fold(across.at(x, z), |v, d| pick(v, pick(across.get(x as i64, z as i64 - d), across.get(x as i64, z as i64 + d)))))
}

/// A point somewhere in each square of `gap` cells over the map, with a number of its own.
fn scatter(w: usize, h: usize, gap: f32, seed: u32, mut put: impl FnMut(f32, f32, i32)) {
    for gz in 0..(h as f32 / gap) as i32 {
        for gx in 0..(w as f32 / gap) as i32 {
            put((gx as f32 + 0.1 + 0.8 * unit(gx, gz, seed)) * gap, (gz as f32 + 0.1 + 0.8 * unit(gz, gx, seed ^ 0x33)) * gap, gz * 4096 + gx);
        }
    }
}

/// Something round, or longer than wide, in the open: its middle, its half width (cells), how much longer than wide
/// it is, and which way it lies.
struct Rise {
    x: f32,
    z: f32,
    r: f32,
    long: f32,
    turn: f32,
}

impl Rise {
    /// Calls `f` with each cell within `reach` half widths of the middle: its number, its place, and how far out it
    /// lies (0 the middle, 1 the edge).
    fn each(&self, w: usize, h: usize, reach: f32, mut f: impl FnMut(usize, f32, f32, f32)) {
        let (sin, cos) = self.turn.sin_cos();
        let far = (self.r * self.long * reach).ceil() as i64;
        for z in (self.z as i64 - far).max(0)..=(self.z as i64 + far).min(h as i64 - 1) {
            for x in (self.x as i64 - far).max(0)..=(self.x as i64 + far).min(w as i64 - 1) {
                let (dx, dz) = (x as f32 - self.x, z as f32 - self.z);
                let d = ((dx * cos + dz * sin) / self.long).hypot(dz * cos - dx * sin) / self.r;
                if d < reach {
                    f(z as usize * w + x as usize, x as f32, z as f32, d);
                }
            }
        }
    }
}

/// A rock standing out of the ground.
struct Tor {
    x: f32,
    z: f32,
    /// Its half width (cells), how much longer than wide it is, and which way it lies.
    r: f32,
    long: f32,
    turn: f32,
    high: f32,
    /// The level it stands from, or the ground's own.
    base: Option<f32>,
}

impl Tor {
    fn stand(&self, ground: &mut Field, how: &Weather, free: &Field, seed: u32) {
        let flat = how.flat;
        let (w, h) = (ground.w as i64, ground.h as i64);
        let (sin, cos) = self.turn.sin_cos();
        let reach = (self.r * self.long * 2.1 + 2.0).ceil() as i64;
        for z in (self.z as i64 - reach).max(0)..=(self.z as i64 + reach).min(h - 1) {
            for x in (self.x as i64 - reach).max(0)..=(self.x as i64 + reach).min(w - 1) {
                let (dx, dz) = (x as f32 - self.x, z as f32 - self.z);
                let (u, v) = ((dx * cos + dz * sin) / self.long, dz * cos - dx * sin);
                let (fx, fz) = (x as f32, z as f32);
                // How far in from its edge: ragged, in lobes.
                let ragged = 0.34 * perlin(fx / 4.6, fz / 4.6, seed ^ 0x7c0c) + 0.22 * perlin(fx / 2.3, fz / 2.3, seed ^ 0x7d0d);
                let inside = 1.0 - u.hypot(v) / self.r + ragged;
                let i = (z * w + x) as usize;
                let old = ground.data[i];
                if inside <= -0.45 {
                    continue;
                }
                // A tor's steep body, its top craggy (or level, a butte's); a hill's rising to its ridges, gullied
                // between; scree round its foot.
                let big = smoothstep(5.0, 11.0, self.r) * (1.0 - flat);
                let ridges = ridged(fx / (4.0 + 0.55 * self.r), fz / (4.0 + 0.55 * self.r), seed ^ 0x7e0e, 4);
                let ridges = if how.round > 0.0 { lerp(ridges, 0.3 + 0.75 * domes(fx, fz, 3.4 + 0.12 * self.r, seed ^ 0x7e1e), how.round) } else { ridges };
                let body = lerp(smoothstep(0.0, 0.42, inside), smoothstep(-0.05, 1.0, inside).powf(0.85), big);
                let crag = lerp(lerp(0.6 + 0.66 * ridges, 0.42 + 1.0 * ridges, big), 0.94, flat);
                let scree = if self.base.is_none() { 0.12 * smoothstep(-0.45, 0.05, inside) } else { 0.0 };
                // (From the ground as it lies, so that one on a cliff's edge goes down the cliff with it.)
                let top = self.base.unwrap_or(old) + self.high * (body * crag).max(scree);
                if top > old {
                    ground.data[i] = lerp(old, top, free.data[i]);
                }
            }
        }
    }
}

/// Domes some `size` cells across, side by side: 0 between them, 1 on top.
fn domes(x: f32, z: f32, size: f32, seed: u32) -> f32 {
    let c = worley(x / size, z / size, seed, 0.9);
    (1.0 - c.f1 * c.f1 * 1.5).max(0.0).sqrt() * smoothstep(0.0, 0.22, c.f2 - c.f1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two plains with a wall between them and a pass through it: closed by the ground, or by what stands in the pass
    /// where the ground has grown narrower, and a deposit in a corner of its own.
    #[test]
    fn a_way_closed_by_the_ground_or_by_what_stands_on_it_is_told() {
        let land = |pass: std::ops::Range<usize>| Field::from_fn(128, 64, |x, z| if (60..68).contains(&x) && !pass.contains(&z) { 200.0 } else { 60.0 });
        let trees = |at: &[(usize, usize)]| {
            let mut c = vec![false; 128 * 64];
            at.iter().for_each(|&(x, z)| c[z * 128 + x] = true);
            c
        };
        let none = trees(&[]);
        let lost = |after: &Field, closed: &[bool], sites: &[(usize, usize)]| cut_off((&land(24..40), closed), (after, closed), 0.0, sites);
        assert!(lost(&land(24..40), &none, &[]).is_empty());
        assert!(lost(&land(30..35), &none, &[]).is_empty(), "narrower, and open");
        let cut = lost(&land(0..0), &none, &[]);
        assert_eq!(cut.len(), 1);
        assert!((cut[0].0.0 < 60.0) != (cut[0].1.0 < 60.0), "{cut:?}");
        // A tree in the middle of the pass: room on both sides of it, until the pass grows narrower.
        let tree = trees(&[(64, 32)]);
        assert!(lost(&land(24..40), &tree, &[]).is_empty());
        assert_eq!(lost(&land(30..35), &tree, &[]).len(), 1);
        // A deposit whose corner is walled off: of no size to count, but for the deposit.
        let walled = |on: bool| Field::from_fn(128, 64, |x, z| if on && x < 14 && z < 14 && (x > 9 || z > 9) { 200.0 } else { 60.0 });
        let told = |sites: &[(usize, usize)]| cut_off((&walled(false), &none), (&walled(true), &none), 0.0, sites);
        assert!(told(&[]).is_empty());
        assert_eq!(told(&[(3, 3), (100, 40)]).len(), 1);
        // And one with no ground at all left by it, each on its own.
        let drowned = Field::from_fn(128, 64, |x, _| if x < 20 { 0.0 } else { 60.0 });
        assert_eq!(cut_off((&walled(false), &none), (&drowned, &none), 40.0, &[(3, 3), (3, 40), (100, 40)]).len(), 2);
    }

    /// Oases in a broken desert, each with a cliff beside it: their water stays, and no crag stands at it.
    #[test]
    fn an_oasis_keeps_its_water_and_its_low_banks() {
        let (w, h) = (192, 128);
        let at = [(40.0, 40.0), (100.0, 84.0), (150.0, 36.0)];
        let mut land = Land::level(w, h);
        land.sea = 22.0;
        land.height = Field::from_fn(w, h, |x, z| {
            let off = at.iter().map(|&(cx, cz)| (x as f32 - cx).hypot(z as f32 - cz) - 5.0).fold(f32::MAX, f32::min);
            let ground = if (z as f32) < 34.0 + 9.0 * (x as f32 / 23.0).sin() { 104.0 } else { 52.0 };
            if off < 4.0 { f32::min(ground, 22.0 + 2.0 * off).max(12.0) } else { ground }
        });
        let wet = |land: &Land| land.height.data.iter().map(|&v| v < land.sea).collect::<Vec<_>>();
        let before = wet(&land);
        let all = Field::new(w, h, 1.0);
        let how = Weather { cliffs: 1.0, shores: 0.4, crests: 1.0, ..Weather::NONE };
        weather(&mut land, &how, &Free { all: all.clone(), gentle: all }, &mut Placed::none(w, h), &[], 7);
        let after = wet(&land);
        let count = |v: &[bool]| v.iter().filter(|&&v| v).count();
        assert_eq!(label_regions(w, h, &after).1.iter().filter(|&&s| s > 30).count(), 3);
        assert!((0.7..1.4).contains(&(count(&after) as f32 / count(&before) as f32)), "{} cells of water, now {}", count(&before), count(&after));
        let off = distance(w, h, &after);
        let high = (0..w * h).filter(|&i| off.data[i] <= 4.0).map(|i| land.height.data[i] - land.sea).fold(0.0, f32::max);
        assert!(high < 14.0, "{high} over the water beside it");
        // (Beside a lake a pond more or less is nothing; and a dry land has none.)
        let lake: Vec<bool> = (0..w * h).map(|i| before[i] || ((i % w) as f32 - 96.0).hypot((i / w) as f32 - 64.0) < 14.0).collect();
        assert!(pools(w, h, &before, 7).is_some() && pools(w, h, &lake, 7).is_none() && pools(w, h, &vec![false; w * h], 7).is_none());
    }

    /// Where the sea took a coast, a tree left on a point of its own goes under with it, and so does a grain of sand; an islet
    /// laid out as one stays, and a rock in the shallows, a bank of sand, a point the coast still reaches, and what may not go.
    #[test]
    fn the_sea_takes_what_it_left_of_a_shore() {
        let (w, h, sea) = (24, 24, 50.0);
        let mut laid = Field::new(w, h, 55.0);
        let mut ground = Field::from_fn(w, h, |x, _| if x < 4 { 56.0 } else { 40.0 + (x % 2) as f32 });
        let at = |x: usize, z: usize| z * w + x;
        let mut placed = Placed::none(w, h);
        placed.names = ["Palm", "Rock", "Ore"].map(String::from).to_vec();
        let mut stand = |placed: &mut Placed, ground: &mut Field, i: usize, kind: u16| {
            (placed.cells[i], placed.blocked[i]) = (kind, kind < 2);
            placed.count += 1;
            ground.data[i] = sea + 1.0;
        };
        let [palm, rock, ore, sand, islet, stack, spit] = [at(8, 3), at(12, 3), at(16, 3), at(8, 8), at(12, 8), at(16, 8), at(4, 12)];
        for (i, kind) in [(palm, 0), (rock, 1), (ore, 2)] {
            stand(&mut placed, &mut ground, i, kind);
        }
        for i in [sand, sand + 1, islet, spit] {
            ground.data[i] = sea + 1.0;
        }
        ground.data[stack] = sea + 5.0;
        // (Laid out as an islet, the sea all round it then as well.)
        for i in (at(9, 5)..at(16, 5)).flat_map(|top| (0..7).map(move |k| top + k * w)) {
            laid.data[i] = 40.0;
        }
        laid.data[islet] = sea + 2.0;
        let bank: Vec<usize> = (0..5).map(|k| at(10 + k, 16)).collect();
        bank.iter().for_each(|&i| ground.data[i] = sea + 1.0);
        let before = ground.clone();
        let (small, found) = ([true, true, false], taken(&ground, &laid, sea, &placed, &[true, true, false], &[]));
        assert_eq!(found.iter().map(|g| g.0).collect::<Vec<_>>(), [palm, rock, sand, sand + 1]);
        sink(&mut ground, &mut placed, &small, &found);
        for i in [palm, rock, sand, sand + 1] {
            assert!(ground.data[i] < sea - 5.0 && placed.cells[i] == 0xFFFF && !placed.blocked[i], "{i}: {}", ground.data[i]);
        }
        for i in [ore, islet, stack, spit].iter().chain(&bank) {
            assert_eq!(ground.data[*i], before.data[*i]);
        }
        assert_eq!((placed.count, placed.cells[ore]), (1, 2));
    }

    /// A grove whose shore the sea took goes under tree by tree, from the water inwards, to where the weather has its ground; a
    /// tree on ground that dips under the sea's level behind the shore keeps it, and so does what may not go.
    #[test]
    fn the_sea_has_the_ground_it_took_from_under_a_grove() {
        let (w, h, sea) = (24, 12, 50.0);
        let laid = Field::new(w, h, 55.0);
        let at = |x: usize, z: usize| z * w + x;
        let mut ground = Field::from_fn(w, h, |x, _| if x < 12 { 56.0 } else { 44.0 });
        let mut placed = Placed::none(w, h);
        placed.names = ["Palm", "Ore"].map(String::from).to_vec();
        // (Six trees out from the shore, one a little inland, one far behind it, and a deposit in the water.)
        let grove: Vec<usize> = (0..6).map(|k| at(12 + k, 5)).collect();
        let (inland, behind, ore) = (at(11, 5), at(4, 5), at(15, 9));
        for (&i, kind) in grove.iter().chain([&inland, &behind]).map(|i| (i, 0)).chain([(&ore, 1)]) {
            (placed.cells[i], placed.blocked[i], ground.data[i]) = (kind, true, sea + 1.0);
            placed.count += 1;
        }
        let drowned: Vec<(usize, f32)> = grove.iter().chain([&inland, &behind, &ore]).map(|&i| (i, 47.0)).collect();
        let small = [true, false];
        let found = taken(&ground, &laid, sea, &placed, &small, &drowned);
        sink(&mut ground, &mut placed, &small, &found);
        for &i in grove.iter().chain([&inland]) {
            assert_eq!((ground.data[i], placed.cells[i], placed.blocked[i]), (47.0, 0xFFFF, false), "{i}");
        }
        assert_eq!((ground.data[behind], placed.cells[behind]), (sea + 1.0, 0));
        assert_eq!((ground.data[ore], placed.cells[ore], placed.count), (sea + 1.0, 1, 2));
    }

    #[test]
    fn the_least_and_the_most_round_a_cell() {
        let f = Field::from_fn(9, 7, |x, z| if (x, z) == (4, 3) { 10.0 } else { 1.0 });
        let most = extreme(&f, 2, f32::max);
        assert_eq!((most.at(2, 1), most.at(6, 5), most.at(1, 3), most.at(4, 0)), (10.0, 10.0, 1.0, 1.0));
        assert_eq!(extreme(&f, 1, f32::min).at(4, 3), 1.0);
        assert!(rises(&f, 8.0, 0.0)[3 * 9 + 3] && !rises(&f, 8.0, 0.0)[3 * 9 + 1]);
    }
}
