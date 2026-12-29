//! The map's 32-pixel tiles. Plain ground is a fine grain in which nothing repeats to the eye, so its tiles are
//! shared: what a shared tile shows is told by its four corners alone, each a [`Code`] (the ground there, how
//! broken it is, its light, or the water's depth), drawn between them and broken up by noises that are the same
//! along the edges of every tile. So any two that share a side's corners meet there without a seam, wherever
//! they lie. Crags, coasts, tracks and all else that is a place's own have tiles of their own, painted from the
//! map itself; towards a shared neighbour they turn into what the corners between them say.
//!
//! What no other tile can show always has its own. Of the crags as many have as the recipe says, whole ones; the
//! rest show rubble they share.

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use super::super::noise::{hash, smoothstep};
use super::{Art, Cover, KINDS, Place, Rgb, relief};

/// Light at a corner, as told there: these shares of level ground's.
const LIGHTS: [f32; 4] = [0.52, 0.76, 1.0, 1.09];
/// Which of [`LIGHTS`] is level ground's.
const LEVEL: u8 = 2;

/// How broken a corner's ground is.
const BROKEN: [f32; 3] = [0.0, 1.0, 2.0];

/// What a corner of the tiles tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Code {
    kind: u8,
    broken: u8,
    light: u8,
    /// 0 land, else how deep the water is ([`Plan::depths`], from 1).
    depth: u8,
    /// Which of several patterns the ground has there, where much of it is alike ([`pattern`]), so that no grid of tiles
    /// shows (0: the only one).
    tint: u8,
}

/// The pattern of corner (x, y) among those like it, one of two, laid out aslant: eight tiles make ground on which none
/// comes again within some three of them to any side.
#[inline]
fn pattern(x: usize, y: usize) -> u8 {
    [1, 1, 1, 2, 2, 1, 2, 2][(x + 3 * y) % 8]
}

/// The number of the pattern along a side whose corners say `a` and `b` (from the west or the north), or at a corner
/// that says `a` twice over: the same for all the tiles that meet there.
#[inline]
fn told(a: Code, b: Code) -> u32 {
    let n = |c: Code| i32::from_le_bytes([c.kind, c.broken | c.tint << 2, c.light, c.depth]);
    hash(n(a), n(b), 0x51de)
}

/// Where (u, v) of a tile lies: the side it is nearest to (north, south, west, east) and how far off, the nearest corner
/// (north-west, north-east, south-west, south-east), and how much the side counts there against the corner (0..1).
#[inline]
fn beside(u: f32, v: f32) -> (usize, f32, usize, f32) {
    let far = [v, 32.0 - v, u, 32.0 - u];
    let k = (1..4).fold(0, |a, k| if far[k] < far[a] { k } else { a });
    let along = if k < 2 { u.min(32.0 - u) } else { v.min(32.0 - v) };
    (k, far[k], (u > 16.0) as usize + 2 * (v > 16.0) as usize, smoothstep(0.5, 6.0, along - far[k].abs()))
}

/// The corners of each side, as [`beside`] numbers them.
const SIDES: [[usize; 2]; 4] = [[0, 1], [2, 3], [0, 2], [1, 3]];

/// The numbers of the patterns along the four sides of a tile whose corners say `c`.
#[inline]
fn sides(c: &[Code; 4]) -> [u32; 4] {
    SIDES.map(|[a, b]| told(c[a], c[b]))
}

/// Where between its corners a tile's pixel (u, v) takes what they say of the ground: shifted along its sides, each by
/// what its pattern tells, so that a border between two kinds of ground, or a shadow's edge, crosses them now nearer to
/// the one corner and now to the other instead of running as straight as the tiles lie.
#[inline]
fn bent(u: f32, v: f32, sides: &[u32; 4]) -> (f32, f32) {
    const FAR: f32 = 15.0;
    let shift = |n: u32, t: f32| {
        let (a, b) = ((n & 0x3FF) as f32 / 511.5 - 1.0, (n >> 10 & 0x3FF) as f32 / 511.5 - 1.0);
        a + (b - a) * t
    };
    let (s, t) = (u / 32.0, v / 32.0);
    let along = |a: u32, b: u32, x: f32, y: f32| {
        let (a, b) = (shift(a, x), shift(b, x));
        FAR * 4.0 * x * (1.0 - x) * (a + (b - a) * y)
    };
    ((u + along(sides[0], sides[1], s, t)).clamp(0.0, 32.0), (v + along(sides[2], sides[3], t, s)).clamp(0.0, 32.0))
}

/// A tile told by its corners: north-west, north-east, south-west, south-east.
#[derive(Clone, Debug)]
pub struct Shared {
    codes: [Code; 4],
    sides: [u32; 4],
    pub broken: [f32; 4],
    light: [f32; 4],
    pub depth: [f32; 4],
    pub ripples: [f32; 4],
    pub dents: [f32; 4],
    /// Which of the tiles its corners tell of.
    pub variant: u32,
}

impl Shared {
    /// The tile whose corners say `codes`, on ground of these `covers`, its water as deep as `depth` says.
    fn of(codes: [Code; 4], covers: &[Cover], depth: impl Fn(Code) -> f32, variant: u32) -> Shared {
        Shared { codes, sides: sides(&codes), broken: codes.map(|c| BROKEN[c.broken as usize]), light: codes.map(|c| LIGHTS[c.light as usize]), depth: codes.map(depth), ripples: codes.map(|c| covers[c.kind as usize].ripples), dents: codes.map(|c| covers[c.kind as usize].dents), variant }
    }

    /// Where (u, v) of the tile's pixels takes what the corners say ([`Shared::at`]).
    #[inline]
    pub fn bent(&self, u: f32, v: f32) -> (f32, f32) {
        bent(u, v, &self.sides)
    }

    /// Between the corners' values `f` at (u, v).
    #[inline]
    pub fn at(&self, f: &[f32; 4], u: f32, v: f32) -> f32 {
        between(f, u, v)
    }

    /// Where the noises at (u, v) are read: at the edges as the tiles' it meets there, inside as this one's own.
    pub fn place(&self, u: f32, v: f32, seed: u32) -> Place {
        let (k, edge, c, s) = beside(u, v);
        let own = hash(self.variant as i32, 77, seed);
        Place {
            x: u + (own & 0xFFF) as f32 * 7.0,
            z: v + (own >> 12 & 0xFFF) as f32 * 7.0,
            u,
            v,
            w: 1.0 - smoothstep(1.0, 9.0, edge),
            corner: told(self.codes[c], self.codes[c]),
            side: self.sides[k],
            s,
            seed,
        }
    }

    pub fn meet(&self, u: f32, v: f32) -> Meet {
        let (a, b) = self.bent(u, v);
        let feel = [between(&self.ripples, a, b), between(&self.dents, a, b)];
        let (kinds, dry) = kinds(&self.codes, a, b);
        Meet { u, v, w: 1.0, corner: 0, side: 0, s: 0.0, shared: true, broken: between(&self.broken, a, b), light: between(&self.light, a, b), depth: between(&self.depth, a, b), wet: 1.0, feel, kinds, dry }
    }
}

#[inline]
fn between(f: &[f32; 4], u: f32, v: f32) -> f32 {
    let (s, t) = (u / 32.0, v / 32.0);
    let a = f[0] + (f[1] - f[0]) * s;
    let b = f[2] + (f[3] - f[2]) * s;
    a + (b - a) * t
}

/// How strongly each kind of ground lies at (u, v) between corners that say `c`, and how much that counts: corners under
/// water tell of none.
#[inline]
fn kinds(c: &[Code; 4], u: f32, v: f32) -> ([f32; KINDS], f32) {
    let (s, t) = (u / 32.0, v / 32.0);
    let mut out = [0.0; KINDS];
    let mut all = 0.0;
    for (c, w) in c.iter().zip([(1.0 - s) * (1.0 - t), s * (1.0 - t), (1.0 - s) * t, s * t]).filter(|(c, _)| c.depth == 0) {
        out[c.kind as usize] += w;
        all += w;
    }
    if all < 0.02 {
        return ([0.0; KINDS], 0.0);
    }
    (out.map(|w| w / all), smoothstep(0.0, 0.25, all))
}

/// What the corners round a pixel say of it, and how much that counts (`w`: 1 along a shared tile, 0 where every
/// tile round is the map's own).
#[derive(Clone, Copy, Debug)]
pub struct Meet {
    pub u: f32,
    pub v: f32,
    pub w: f32,
    /// The patterns there ([`Place`]'s), if it is one of the map's own tiles.
    pub corner: u32,
    pub side: u32,
    pub s: f32,
    /// The pixel is a shared tile's.
    pub shared: bool,
    pub broken: f32,
    pub light: f32,
    /// How deep the water is, and how much that counts: in a tile of the map's own as deep as at the nearest place where
    /// it meets a shared one in the water (what lies between the corners inside it knows nothing of its shore).
    pub depth: f32,
    pub wet: f32,
    /// How much of its relief is ripples, and how much of the world's dents it has.
    pub feel: [f32; 2],
    /// The kinds of ground it says lie there, and how much that counts (0: it only knows of water).
    pub kinds: [f32; KINDS],
    pub dry: f32,
}

impl Meet {
    pub const NONE: Meet = Meet { u: 0.0, v: 0.0, w: 0.0, corner: 0, side: 0, s: 0.0, shared: false, broken: 0.0, light: 1.0, depth: -20.0, wet: 0.0, feel: [0.0; 2], kinds: [0.0; KINDS], dry: 0.0 };
}

/// What a place has already.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Given {
    No,
    /// A tile that shows nothing of the ground.
    Whole,
    /// One of a piece of land: plain ground along its edges, as a shared tile has it.
    Piece,
}

/// Which tiles are the map's own and which are shared.
pub struct Plan {
    pub tw: usize,
    pub th: usize,
    codes: Vec<Code>,
    /// The corners a shared tile touches, or a piece's.
    touch: Vec<bool>,
    /// The places that show a piece of land.
    pieces: Vec<bool>,
    /// The depths the codes tell (height units), from code 1.
    depths: Vec<f32>,
    /// Each kind's ripples and dents.
    feels: Vec<[f32; 2]>,
    /// Each place's tile: its own (a number of [`Plan::own`]), or after those a shared one (`u32::MAX`: one it was
    /// given).
    pub places: Vec<u32>,
    /// The places with tiles of their own.
    pub own: Vec<u32>,
    pub shared: Vec<Shared>,
}

/// How far into a tile of the map's own the shared one beside it is met (pixels).
const MEETS: f32 = 13.0;

impl Plan {
    /// What the corners say of art pixel (x, row).
    pub fn meet(&self, x: f32, row: f32) -> Meet {
        let (tx, ty) = ((x / 32.0).floor().clamp(0.0, self.tw as f32 - 1.0), (row / 32.0).floor().clamp(0.0, self.th as f32 - 1.0));
        let (u, v) = ((x - tx * 32.0).clamp(0.0, 32.0), (row - ty * 32.0).clamp(0.0, 32.0));
        let (tx, ty) = (tx as usize, ty as usize);
        let i = ty * (self.tw + 1) + tx;
        let at = [i, i + 1, i + self.tw + 1, i + self.tw + 2];
        let shared = self.is_shared(tx, ty);
        if !shared && at.iter().all(|&k| !self.touch[k]) {
            return Meet::NONE;
        }
        let c = at.map(|k| self.codes[k]);
        let sides = sides(&c);
        let depths = c.map(|c| self.depth(c));
        let (a, b) = bent(u, v, &sides);
        // (As the shared ones are along a side it has in common with one and at a corner one touches; within some
        // pixels its own.)
        let (w, depth, wet) = if shared {
            (1.0, between(&depths, a, b), 1.0)
        } else {
            let mut near = f32::MAX;
            let (mut deep, mut all, mut water) = (0.0, 0.0, f32::MAX);
            let mut meets = |d: f32, u: f32, v: f32| {
                near = near.min(d);
                let (a, b) = bent(u, v, &sides);
                let there = between(&depths, a, b);
                if there > 0.0 && d < MEETS {
                    let k = ((MEETS - d) / (d + 0.1)).powi(2);
                    (deep, all, water) = (deep + there * k, all + k, water.min(d));
                }
            };
            for (side, d, (u, v)) in [
                (ty > 0 && self.is_shared(tx, ty - 1), v, (u, 0.0)),
                (ty + 1 < self.th && self.is_shared(tx, ty + 1), 32.0 - v, (u, 32.0)),
                (tx > 0 && self.is_shared(tx - 1, ty), u, (0.0, v)),
                (tx + 1 < self.tw && self.is_shared(tx + 1, ty), 32.0 - u, (32.0, v)),
            ] {
                if side {
                    meets(d, u, v);
                }
            }
            for (k, (cu, cv)) in at.into_iter().zip([(0.0, 0.0), (32.0, 0.0), (0.0, 32.0), (32.0, 32.0)]) {
                if self.touch[k] {
                    meets((u - cu).hypot(v - cv), cu, cv);
                }
            }
            (smoothstep(MEETS, 0.6, near), if all > 0.0 { deep / all } else { 0.0 }, smoothstep(MEETS, 0.6, water))
        };
        if w <= 0.0 {
            return Meet::NONE;
        }
        let (k, _, near, s) = beside(u, v);
        let (kinds, dry) = kinds(&c, a, b);
        Meet {
            u,
            v,
            w,
            corner: told(c[near], c[near]),
            side: sides[k],
            s,
            shared: false,
            broken: between(&c.map(|c| BROKEN[c.broken as usize]), a, b),
            light: between(&c.map(|c| LIGHTS[c.light as usize]), a, b),
            depth,
            wet,
            feel: [0, 1].map(|k| between(&c.map(|c| self.feels[c.kind as usize][k]), a, b)),
            kinds,
            dry,
        }
    }

    /// Place (tx, ty) shows a shared tile, or a piece's, whose edges are as a shared one's.
    #[inline]
    fn is_shared(&self, tx: usize, ty: usize) -> bool {
        let i = ty * self.tw + tx;
        let at = self.places[i] as usize;
        at >= self.own.len() && at != u32::MAX as usize || self.pieces[i]
    }

    /// The plan of `tw` by `th` tiles of `art` that are all its own where it `shows` something, and round them the plain
    /// ground of kind `kind` that shared tiles are there.
    pub fn alone(art: &Art, tw: usize, th: usize, shows: &[bool], kind: usize) -> Plan {
        let own: Vec<u32> = (0..(tw * th) as u32).filter(|&i| shows[i as usize]).collect();
        let mut places = vec![own.len() as u32; tw * th];
        own.iter().enumerate().for_each(|(n, &i)| places[i as usize] = n as u32);
        let mut touch = vec![false; (tw + 1) * (th + 1)];
        for i in (0..tw * th).filter(|&i| !shows[i]) {
            let c = i / tw * (tw + 1) + i % tw;
            [c, c + 1, c + tw + 1, c + tw + 2].iter().for_each(|&c| touch[c] = true);
        }
        let plain = Code { kind: kind as u8, broken: 0, light: LEVEL, ..Code::default() };
        let feels = art.world.covers.iter().map(|c| [c.ripples, c.dents]).collect();
        Plan { tw, th, codes: vec![plain; (tw + 1) * (th + 1)], touch, pieces: vec![false; tw * th], depths: Vec::new(), feels, places, own, shared: Vec::new() }
    }

    fn depth(&self, c: Code) -> f32 {
        if c.depth == 0 { -20.0 } else { self.depths[(c.depth as usize - 1).min(self.depths.len() - 1)] }
    }
}

/// What is seen at a corner or in the middle of a tile.
#[derive(Clone, Copy)]
struct Seen {
    need: f32,
    kind: usize,
}

/// A place needs a tile of its own as part of a crag from here on.
const CRAG: f32 = 0.35;
/// What needs one less than this has none, however many the map may have.
const LEAST: f32 = 0.25;
/// What needs one this much shows something no other tile can: a coast, a rock's edge in space, a village's square, a
/// track.
const MUST: f32 = 1.5;
/// How many tiles the commonest shared ones have beyond one of each.
const PLAINS: usize = 400;

/// How much each place needs a tile of its own, crag by crag: some fifty places together need one as much as they do on
/// average, the small ones less; so that a crag is painted whole or not at all, nowhere framed by plain tiles.
fn by_crags(need: &[f32], tw: usize, th: usize) -> Vec<f32> {
    let is = |i: usize| (CRAG..1.5).contains(&need[i]);
    let mut order: Vec<u32> = (0..need.len() as u32).filter(|&i| is(i as usize)).collect();
    order.par_sort_unstable_by(|&a, &b| need[b as usize].total_cmp(&need[a as usize]).then(a.cmp(&b)));
    let round = |i: usize| {
        let (x, y) = ((i % tw) as i64, (i / tw) as i64);
        [(0i64, -1i64), (-1, 0), (1, 0), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().map(move |(dx, dy)| (x + dx, y + dy)).filter(|&(x, y)| x >= 0 && y >= 0 && x < tw as i64 && y < th as i64).map(|(x, y)| y as usize * tw + x as usize)
    };
    // The steepest first, and round each what is nearest to it.
    let mut crag = vec![u32::MAX; need.len()];
    let mut crags: Vec<Vec<u32>> = Vec::new();
    for &first in &order {
        if crag[first as usize] != u32::MAX {
            continue;
        }
        let me = crags.len() as u32;
        let mut all = vec![first];
        crag[first as usize] = me;
        let mut k = 0;
        while k < all.len() && all.len() < 48 {
            for n in round(all[k] as usize) {
                if all.len() < 48 && is(n) && crag[n] == u32::MAX {
                    crag[n] = me;
                    all.push(n as u32);
                }
            }
            k += 1;
        }
        // (What is left over between others goes with one of them.)
        let beside = all.iter().flat_map(|&i| round(i as usize)).map(|n| crag[n]).find(|&c| c != u32::MAX && c != me);
        if let (true, Some(other)) = (all.len() < 12, beside) {
            all.iter().for_each(|&i| crag[i as usize] = other);
            crags[other as usize].append(&mut all);
        }
        crags.push(all);
    }
    let mut out = need.to_vec();
    for all in &crags {
        let mean = all.iter().map(|&i| need[i as usize]).sum::<f32>() / (all.len() as f32 + 4.0);
        all.iter().for_each(|&i| out[i as usize] = mean.max(0.02) + need[i as usize] * 1e-3);
    }
    out
}

/// Which places of the map have tiles of their own, `crags` of them among its crags, and which tiles the others share,
/// but for those that have theirs (`given`); the ground is plain ground of a kind at the corners `plain` tells of.
pub fn plan(art: &Art, crags: usize, given: &[Given], plain: &[(usize, u8)]) -> Plan {
    let land = art.land;
    let (tw, th) = (land.w / 2, land.h / 2);
    let height = &land.height;
    // The depths the painting tells apart, and half way between them.
    let stops: Vec<f32> = art.world.water.stops.iter().map(|s| s.0).filter(|&d| d >= 2.0).collect();
    // (And the pale edge of it.)
    let mut depths = vec![1.0];
    for (i, &d) in stops.iter().enumerate() {
        depths.push(d);
        if let Some(&next) = stops.get(i + 1) {
            depths.push((d + next) / 2.0);
        }
    }
    // The ground seen at each corner and at each tile's middle.
    let rows = th * 32 + 17;
    let seen = |x: usize| ta_mapart::slant::columns(|x, z| height.sample_tri(x / 16.0, z / 16.0), x, 1, rows).pop().unwrap_or_default();
    let covers = &art.world.covers;
    let look = |x: f32, (z, _): (f32, f32)| Seen { need: art.need_at(x, z), kind: art.plain_kind(x, z) };
    // What of a tile's no other can show, looked for every four pixels: the water's edge or the ice's, that of a kind of
    // ground that ends sharply (a rock's, in space), a village's square, a track.
    let shows = |tx: usize| -> Vec<f32> {
        let cols: Vec<Vec<(f32, f32)>> = (0..=8).map(|k| seen(tx * 32 + k * 4)).collect();
        (0..th)
            .map(|ty| {
                let (mut wet, mut dry, mut track, mut edge) = (false, false, false, false);
                let mut first = None;
                for (k, col) in cols.iter().enumerate() {
                    let x = (tx * 32 + k * 4) as f32;
                    for r in 0..=8 {
                        let (z, h) = col[ty * 32 + r * 4];
                        // (What stands out of the water, or lies under it, for its own relief too.)
                        let over = h - land.sea;
                        let over = if land.sea > 0.0 && over.abs() < 14.0 { over + relief::raised(art, x + 0.5, z, h) } else { over };
                        *(if over < 0.0 { &mut wet } else { &mut dry }) = true;
                        track |= h >= land.sea && art.track_at(x, z);
                        edge |= art.square_at(x, z) > -3.0;
                        let at = (art.sharp_at(x, z), !land.ice.is_empty() && covers[art.plain_kind(x, z)].dents == 0.0);
                        edge |= *first.get_or_insert(at) != at;
                    }
                }
                if wet && dry { 9.0 } else if edge { 5.0 } else if track { 2.0 } else { 0.0 }
            })
            .collect()
    };
    let columns: Vec<(Vec<Code>, Vec<Seen>, Vec<Seen>, Vec<f32>)> = (0..=tw)
        .into_par_iter()
        .map(|tx| {
            let x = (tx * 32) as f32;
            let col = seen(tx * 32);
            let mut codes = Vec::with_capacity(th + 1);
            let mut at = Vec::with_capacity(th + 1);
            for ty in 0..=th {
                let (z, h) = col[ty * 32];
                let seen = look(x, (z, h));
                let depth = land.sea - h;
                codes.push(if depth > 0.0 {
                    let d = depths.iter().enumerate().min_by(|a, b| (a.1 - depth).abs().total_cmp(&(b.1 - depth).abs())).map_or(1, |(k, _)| k as u8 + 1);
                    Code { kind: 0, broken: 0, light: LEVEL, depth: d, tint: 0 }
                } else {
                    let broken = art.broken_at(x, z).max(art.rough_at(x, z) * 2.0).round().min(2.0) as u8;
                    let l = relief::sunlight(relief::lean(height, x, z));
                    let light = LIGHTS.iter().enumerate().min_by(|a, b| (a.1 - l).abs().total_cmp(&(b.1 - l).abs())).map_or(LEVEL, |(k, _)| k as u8);
                    // (Even ground is level ground.)
                    if broken > 0 { Code { kind: covers[seen.kind].rough as u8, broken, light, ..Code::default() } } else { Code { kind: seen.kind as u8, broken, light: LEVEL, ..Code::default() } }
                });
                at.push(seen);
            }
            let mid = if tx < tw { seen(tx * 32 + 16) } else { Vec::new() };
            let middles = if tx < tw { (0..th).map(|ty| look(x + 16.0, mid[ty * 32 + 16])).collect() } else { Vec::new() };
            let shows = if tx < tw { shows(tx) } else { Vec::new() };
            (codes, at, middles, shows)
        })
        .collect();
    let code = |tx: usize, ty: usize| columns[tx].0[ty];
    let mut codes: Vec<Code> = (0..=th).flat_map(|ty| (0..=tw).map(move |tx| (tx, ty))).map(|(tx, ty)| code(tx, ty)).collect();
    let mut fixed = vec![false; codes.len()];
    for &(c, kind) in plain {
        (codes[c], fixed[c]) = (Code { kind, broken: 0, light: LEVEL, ..Code::default() }, true);
    }
    // How far apart two kinds' colours are.
    let mean: Vec<Rgb> = covers.iter().map(|c| c.grain.iter().fold([0.0; 3], |a, (g, share)| [0, 1, 2].map(|k| a[k] + g[k] * share))).collect();
    let apart: Vec<Vec<f32>> = mean.iter().map(|a| mean.iter().map(|b| 0.7 * smoothstep(0.10, 0.42, ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())).collect()).collect();
    // How much each place needs a tile of its own.
    let need: Vec<f32> = (0..tw * th)
        .into_par_iter()
        .map(|i| {
            let (tx, ty) = (i % tw, i / tw);
            if given[i] != Given::No {
                return 0.0;
            }
            if art.works.as_ref().is_some_and(|w| w.shown(tx, ty)) {
                return 9.0;
            }
            if columns[tx].3[ty] > 0.0 {
                return columns[tx].3[ty];
            }
            let five = [columns[tx].1[ty], columns[tx + 1].1[ty], columns[tx].1[ty + 1], columns[tx + 1].1[ty + 1], columns[tx].2[ty]];
            // Where two kinds as different as sand and grass meet.
            let edge = five.iter().fold(0.0f32, |a, v| a.max(apart[five[0].kind][v.kind]).max(apart[five[4].kind][v.kind]));
            let rough = five.iter().fold(edge, |a, v| a.max(v.need));
            let c = [code(tx, ty), code(tx + 1, ty), code(tx, ty + 1), code(tx + 1, ty + 1)];
            let uneven = if c.iter().any(|v| v.kind != c[0].kind || v.depth != c[0].depth) { 0.02 } else { 0.0 } + if c.iter().any(|v| v.broken > 0) { 0.01 } else { 0.0 };
            rough + uneven
        })
        .collect();
    // A place with three such places round it is as good as one: a shared tile would lie there like a patch.
    let around = |need: &[f32]| -> Vec<f32> {
        (0..tw * th)
            .into_par_iter()
            .map(|i| {
                let (tx, ty) = (i % tw, i / tw);
                let at = |on: bool, k: usize| if on { if given[k] == Given::Whole { 9.0 } else { need[k] } } else { 0.0 };
                let mut four = [at(tx > 0, i.wrapping_sub(1)), at(tx + 1 < tw, i + 1), at(ty > 0, i.wrapping_sub(tw)), at(ty + 1 < th, i + tw)];
                four.sort_unstable_by(|a, b| b.total_cmp(a));
                if given[i] != Given::No || covers[columns[tx].2[ty].kind].sharp { need[i] } else { need[i].max(four[2] * 0.96) }
            })
            .collect()
    };
    let need = by_crags(&around(&around(&need)), tw, th);
    let mut order: Vec<u32> = (0..(tw * th) as u32).filter(|&i| need[i as usize] > LEAST).collect();
    order.par_sort_unstable_by(|&a, &b| need[b as usize].total_cmp(&need[a as usize]).then(a.cmp(&b)));
    // What no other tile can show has its own; then as many of the crags as may, those that need it most.
    let must = order.partition_point(|&i| need[i as usize] >= MUST);
    let wish = order.len() - must;
    order.truncate(must + crags);
    let mut mine: Vec<bool> = given.iter().map(|&g| g != Given::No).collect();
    order.iter().for_each(|&i| mine[i as usize] = true);
    let kinds = settle(&mut codes, &mine, &fixed, tw, th);
    // Where one of the shared tiles lies beside itself the ground has one of several patterns at each corner.
    let mut again: FxHashMap<[Code; 4], u32> = FxHashMap::default();
    for i in (0..tw * th).filter(|&i| !mine[i]) {
        let (tx, ty) = (i % tw, i / tw);
        let k = corners(&codes, tw, tx, ty);
        let same = |on: bool, i: usize| (on && !mine[i] && corners(&codes, tw, i % tw, i / tw) == k) as u32;
        let n = same(tx + 1 < tw, i + 1) + same(ty + 1 < th, i + tw);
        if n > 0 {
            *again.entry(k).or_insert(0) += n;
        }
    }
    // (Rough ground shows it sooner than plains do.)
    let often: Vec<bool> = (0..tw * th)
        .into_par_iter()
        .map(|i| {
            let k = corners(&codes, tw, i % tw, i / tw);
            !mine[i] && again.get(&k).is_some_and(|&n| n * [1, 10, 20][k.iter().map(|c| c.broken).max().unwrap_or(0) as usize] >= 20)
        })
        .collect();
    let is = |x: usize, y: usize| x >= tw || y >= th || often[y * tw + x];
    let codes: Vec<Code> = (0..codes.len())
        .into_par_iter()
        .map(|k| {
            let (x, y) = (k % (tw + 1), k / (tw + 1));
            let all = is(x, y) && is(x.wrapping_sub(1), y) && is(x, y.wrapping_sub(1)) && is(x.wrapping_sub(1), y.wrapping_sub(1));
            if all { Code { tint: pattern(x, y), ..codes[k] } } else { codes[k] }
        })
        .collect();
    let mut list: FxHashMap<[Code; 4], u32> = FxHashMap::default();
    for i in (0..tw * th).filter(|&i| !mine[i]) {
        *list.entry(corners(&codes, tw, i % tw, i / tw)).or_insert(0) += 1;
    }
    let own: Vec<u32> = (0..(tw * th) as u32).filter(|&i| mine[i as usize] && given[i as usize] == Given::No).collect();
    eprintln!("  {} places show what no other can, {} of the {wish} others that want a tile of their own have one; {} tiles are shared ({} kinds of them), and {PLAINS} more for the commonest", must, own.len() - must, list.len(), kinds.len());
    // The commonest of all have several to choose from.
    let mut list: Vec<([Code; 4], u32)> = list.into_iter().collect();
    list.sort_unstable_by_key(|&(k, n)| (std::cmp::Reverse(n), k.map(|c| (c.kind, c.broken, c.light, c.depth, c.tint))));
    let mut variants = vec![1usize; list.len()];
    let mut left = PLAINS;
    let mut each = 1usize;
    while left > 0 && each < 64 {
        let mut any = false;
        for (k, &(_, n)) in list.iter().enumerate() {
            if left == 0 || n < 6 * (each as u32 + 1) {
                break;
            }
            variants[k] += 1;
            left -= 1;
            any = true;
        }
        if !any {
            break;
        }
        each += 1;
    }
    // (A piece's edges are as a shared tile's.)
    let mut touch = vec![false; (tw + 1) * (th + 1)];
    plain.iter().for_each(|&(c, _)| touch[c] = true);
    let pieces = given.iter().map(|&g| g == Given::Piece).collect();
    let mut plan = Plan { tw, th, codes, touch, pieces, depths, feels: covers.iter().map(|c| [c.ripples, c.dents]).collect(), places: vec![u32::MAX; tw * th], own, shared: Vec::new() };
    for (n, &i) in plan.own.iter().enumerate() {
        plan.places[i as usize] = n as u32;
    }
    let mut first = FxHashMap::default();
    for (&(k, _), &n) in list.iter().zip(&variants) {
        first.insert(k, (plan.shared.len(), n));
        for v in 0..n {
            let tile = Shared::of(k, covers, |c| plan.depth(c), plan.shared.len() as u32 ^ (v as u32) << 20);
            plan.shared.push(tile);
        }
    }
    let base = plan.own.len() as u32;
    for i in 0..tw * th {
        if plan.places[i] == u32::MAX && given[i] == Given::No {
            let (tx, ty) = (i % tw, i / tw);
            let (at, n) = first[&corners(&plan.codes, tw, tx, ty)];
            plan.places[i] = base + (at + hash(tx as i32, ty as i32, 0x9e37) as usize % n) as u32;
            for c in [ty * (tw + 1) + tx, ty * (tw + 1) + tx + 1, (ty + 1) * (tw + 1) + tx, (ty + 1) * (tw + 1) + tx + 1] {
                plan.touch[c] = true;
            }
        }
    }
    plan
}

/// What the four corners of a tile tell: north-west, north-east, south-west, south-east.
fn corners(codes: &[Code], tw: usize, tx: usize, ty: usize) -> [Code; 4] {
    let k = ty * (tw + 1) + tx;
    [codes[k], codes[k + 1], codes[k + tw + 1], codes[k + tw + 2]]
}

/// Draws the corners' codes together: a corner may tell a step or two more or less light than it has, or water a step
/// deeper or less deep, if that makes the shared tiles round it such as there are many of. Every tile still meets its
/// neighbours exactly, for they go by the same corners; there are only fewer different ones. (Its kind of ground, and
/// how broken that is, a corner keeps: borders drawn together so run as straight as the tiles lie.) Gives how many
/// places show each. (`fixed`: the corners that tell what they must.)
fn settle(codes: &mut [Code], mine: &[bool], fixed: &[bool], tw: usize, th: usize) -> FxHashMap<[Code; 4], u32> {
    const STEPS: u8 = 2;
    let row = tw + 1;
    let mut count: FxHashMap<[Code; 4], u32> = FxHashMap::default();
    for i in (0..tw * th).filter(|&i| !mine[i]) {
        *count.entry(corners(codes, tw, i % tw, i / tw)).or_insert(0) += 1;
    }
    let first = codes.to_vec();
    for _ in 0..5 {
        let mut moved = 0usize;
        for y in 0..=th {
            for x in 0..=tw {
                let k = y * row + x;
                if fixed[k] {
                    continue;
                }
                // The shared tiles round it.
                let mut round = [[0usize; 4]; 4];
                let mut n = 0;
                for (tx, ty) in [(x.wrapping_sub(1), y.wrapping_sub(1)), (x, y.wrapping_sub(1)), (x.wrapping_sub(1), y), (x, y)] {
                    if tx < tw && ty < th && !mine[ty * tw + tx] {
                        let i = ty * row + tx;
                        round[n] = [i, i + 1, i + row, i + row + 1];
                        n += 1;
                    }
                }
                if n == 0 {
                    continue;
                }
                let (now, was) = (codes[k], first[k]);
                for r in &round[..n] {
                    let key = r.map(|k| codes[k]);
                    if let Some(c) = count.get_mut(&key) {
                        *c -= 1;
                        if *c == 0 {
                            count.remove(&key);
                        }
                    }
                }
                let mut best = (f32::MIN, now);
                let mut consider = |c: Code, cost: f32, codes: &mut [Code]| {
                    codes[k] = c;
                    let score: f32 = round[..n].iter().map(|r| count.get(&r.map(|k| codes[k])).map_or(0.0, |&v| 1.0 + (v as f32).ln() * 0.35)).sum::<f32>() - cost;
                    if score > best.0 {
                        best = (score, c);
                    }
                };
                consider(was, 0.0, codes);
                if was.depth > 0 {
                    consider(Code { depth: was.depth + 1, ..was }, 0.8125, codes);
                    if was.depth > 1 {
                        consider(Code { depth: was.depth - 1, ..was }, 0.8125, codes);
                    }
                } else if was.broken > 0 {
                    for light in was.light.saturating_sub(STEPS)..=(was.light + STEPS).min(LIGHTS.len() as u8 - 1) {
                        consider(Code { light, ..was }, 0.8125 * light.abs_diff(was.light) as f32, codes);
                    }
                }
                codes[k] = best.1;
                moved += (best.1 != now) as usize;
                for r in &round[..n] {
                    *count.entry(r.map(|k| codes[k])).or_insert(0) += 1;
                }
            }
        }
        if moved * 400 < codes.len() {
            break;
        }
    }
    count
}

/// The numbers 0..1024 scattered over a tile, each as far as it can be from those just before it (Ulichney's void
/// and cluster), whole tiles meeting without a seam: the order in which the mixed colours of the palette are laid
/// down. No pattern shows, only a grain finer than the painting's.
pub fn scatter() -> Vec<u16> {
    const N: usize = 32;
    let near: Vec<f32> = (0..N * N)
        .map(|i| {
            let (x, y) = ((i % N).min(N - i % N) as f32, (i / N).min(N - i / N) as f32);
            (-(x * x + y * y) / (2.0 * 1.5 * 1.5)).exp()
        })
        .collect();
    let mut crowd: Vec<f32> = (0..N * N).map(|i| (hash(i as i32, 3, 0xb1e) >> 12) as f32 * 1e-12).collect();
    let mut order = vec![0u16; N * N];
    let mut taken = vec![false; N * N];
    for n in 0..N * N {
        let at = (0..N * N).filter(|&i| !taken[i]).min_by(|&a, &b| crowd[a].total_cmp(&crowd[b])).unwrap_or(0);
        taken[at] = true;
        order[at] = n as u16;
        for (i, c) in crowd.iter_mut().enumerate() {
            let (dx, dy) = ((i % N + N - at % N) % N, (i / N + N - at / N) % N);
            *c += near[dy * N + dx];
        }
    }
    order
}

/// Paints the tiles of `plan`: the map's own, then the shared ones.
pub fn paint(art: &Art, plan: &Plan) -> Vec<Vec<Rgb>> {
    const WIDE: usize = 4;
    let mut by_strip: Vec<Vec<(usize, u32)>> = vec![Vec::new(); plan.tw.div_ceil(WIDE)];
    for (n, &i) in plan.own.iter().enumerate() {
        by_strip[i as usize % plan.tw / WIDE].push((n, i));
    }
    let done: Vec<Vec<(usize, Vec<Rgb>)>> = by_strip
        .par_iter()
        .enumerate()
        .map(|(s, list)| {
            let (Some(first), Some(last)) = (list.iter().map(|&(_, i)| i as usize / plan.tw).min(), list.iter().map(|&(_, i)| i as usize / plan.tw).max()) else { return Vec::new() };
            let (x0, width) = (s * WIDE, WIDE.min(plan.tw - s * WIDE));
            let px = art.exact(Some(plan), x0 * 32, width * 32, first * 32..(last + 1) * 32);
            list.iter()
                .map(|&(n, i)| {
                    let (tx, ty) = (i as usize % plan.tw - x0, i as usize / plan.tw - first);
                    (n, (0..32).flat_map(|r| px[(ty * 32 + r) * width * 32 + tx * 32..][..32].iter().copied()).collect())
                })
                .collect()
        })
        .collect();
    let mut out: Vec<Vec<Rgb>> = vec![Vec::new(); plan.own.len()];
    for (n, px) in done.into_iter().flatten() {
        out[n] = px;
    }
    out.par_extend(plan.shared.par_iter().map(|t| art.shared(t)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::art::Paint;
    use crate::mapgen::{Laid, field::Field, noise::{lerp, unit}, place::Placed, recipes, terrain::Land, tracks::Tracks};

    /// How far apart two lines of pixels are, a few of each taken together.
    fn step(a: &[f32], b: &[f32]) -> f32 {
        a.windows(3).zip(b.windows(3)).map(|(a, b)| (a.iter().sum::<f32>() - b.iter().sum::<f32>()).abs() / 3.0).sum::<f32>() / (a.len() - 2) as f32
    }

    #[test]
    fn shared_tiles_meet_along_every_side() {
        for id in ["mossvale", "redstone-mesas", "embergate", "hollyridge", "rift-belt"] {
            let Paint::Ground(painter) = recipes::recipe(id).unwrap().paint else { panic!("{id}") };
            let laid = Laid { land: Land::level(8, 8), placed: Placed::none(8, 8), tracks: Tracks::none(8, 8), hot: Field::new(8, 8, 1e6), taken: Vec::new(), small: Vec::new() };
            let art = Art::of(&laid, &painter, 7, None);
            // Nine corners by nine, each telling something else of the ground.
            const N: usize = 9;
            let says = |x: usize, y: usize| {
                let one = |n: u32| unit(x as i32, y as i32, n);
                Code { kind: (one(1) * 3.0) as u8, broken: (one(2) * 3.0) as u8, light: (one(3) * 4.0) as u8, depth: 0, tint: (one(4) * 3.0) as u8 }
            };
            let light = |t: &[Rgb], col: usize, row: usize| t[row * 32 + col].iter().sum::<f32>();
            let tiles: Vec<Vec<Rgb>> = (0..(N - 1) * (N - 1))
                .map(|i| {
                    let (x, y) = (i % (N - 1), i / (N - 1));
                    art.shared(&Shared::of([says(x, y), says(x + 1, y), says(x, y + 1), says(x + 1, y + 1)], &painter.world.covers, |_| -20.0, i as u32))
                })
                .collect();
            let col = |t: &[Rgb], c: usize| (0..32).map(|r| light(t, c, r)).collect::<Vec<_>>();
            let row = |t: &[Rgb], r: usize| (0..32).map(|c| light(t, c, r)).collect::<Vec<_>>();
            let (mut inside, mut across, mut strange) = (0.0, 0.0, 0.0);
            for y in 0..N - 2 {
                for x in 0..N - 2 {
                    let t = |x: usize, y: usize| &tiles[y * (N - 1) + x];
                    inside += step(&col(t(x, y), 15), &col(t(x, y), 16)) + step(&row(t(x, y), 15), &row(t(x, y), 16));
                    across += step(&col(t(x, y), 31), &col(t(x + 1, y), 0)) + step(&row(t(x, y), 31), &row(t(x, y + 1), 0));
                    // (Against one whose corners say something else.)
                    strange += step(&col(t(x, y), 31), &col(t(x + 1, y + 1), 0)) + step(&row(t(x, y), 31), &row(t(x + 1, y + 1), 0));
                }
            }
            let n = ((N - 2) * (N - 2) * 2) as f32;
            println!("{id}: inside {:.3}, across a side {:.3}, against a strange tile {:.3}", inside / n, across / n, strange / n);
            assert!(across < inside * 1.15, "{id}: a step of {} at the tiles' sides, {} inside them", across / n, inside / n);
            assert!(strange > across * 1.25, "{id}: tiles that do not belong together step by {} only", strange / n);
        }
    }

    /// A beach running aslant over the tiles: where the map's own tiles meet the shared ones of the open water, the water
    /// they paint begins at its shore, with no strip of ground in it and none of it on the ground.
    #[test]
    fn water_is_met_as_deep_as_it_is_there() {
        let Paint::Ground(painter) = recipes::recipe("mossvale").unwrap().paint else { panic!() };
        let mut land = Land::level(64, 64);
        land.sea = 30.0;
        land.height = Field::from_fn(64, 64, |x, z| (30.0 + 1.7 * (24.3 + 0.21 * x as f32 - z as f32)).clamp(4.0, 60.0).round());
        let laid = Laid { land, placed: Placed::none(64, 64), tracks: Tracks::none(64, 64), hot: Field::new(64, 64, 1e6), taken: Vec::new(), small: Vec::new() };
        let art = Art::of(&laid, &painter, 7, None);
        let plan = plan(&art, 0, &[Given::No; 32 * 32], &[]);
        let height = &laid.land.height;
        let (mut shore, mut met) = (0, 0);
        for x in 0..1024 {
            let col = ta_mapart::slant::columns(|x, z| height.sample_tri(x / 16.0, z / 16.0), x, 1, 1024).pop().unwrap();
            for (row, &(_, h)) in col.iter().enumerate().filter(|&(row, _)| !plan.is_shared(x / 32, row / 32)) {
                let deep = 30.0 - h;
                let m = plan.meet(x as f32 + 0.5, row as f32 + 0.5);
                let shown = lerp(deep, m.depth, m.wet);
                assert!(deep.abs() < 0.35 || (shown > 0.0) == (deep > 0.0), "({x}, {row}): {shown} deep, and the ground lies {deep} under the water");
                shore += (deep.abs() < 0.35) as u32;
                met += (m.wet > 0.9) as u32;
            }
        }
        assert!(shore > 1000 && met > 1000, "{shore} pixels of shore, {met} beside shared water");
    }

    #[test]
    fn a_crag_is_painted_whole_or_not_at_all() {
        let (tw, th) = (40, 20);
        let mut need = vec![0.0f32; tw * th];
        let crag = |x0: usize| (0..30).map(move |k| (5 + k / 5) * tw + x0 + k % 5);
        // One crag needs its own tiles more than the other does on the whole, though not in every place.
        for (x0, most) in [(4, 0.95), (24, 0.85)] {
            crag(x0).enumerate().for_each(|(k, i)| need[i] = most - 0.12 * (k % 5) as f32);
        }
        (need[0], need[tw * th - 1]) = (9.0, 0.02);
        let rank = by_crags(&need, tw, th);
        let least = crag(4).map(|i| rank[i]).fold(f32::MAX, f32::min);
        let most = crag(24).map(|i| rank[i]).fold(0.0, f32::max);
        assert!(least > most && most > LEAST, "{least} against {most}");
        // (A coast's place needs its own whatever lies about it, and even ground none.)
        assert_eq!((rank[0], rank[tw * th - 1]), (9.0, 0.02));
    }

    #[test]
    fn no_tile_of_ground_all_alike_comes_again_within_some_three_of_it() {
        let tile = |x: usize, y: usize| [pattern(x, y), pattern(x + 1, y), pattern(x, y + 1), pattern(x + 1, y + 1)];
        for (y, x) in (0..8).flat_map(|y| (0..8).map(move |x| (y, x))) {
            for (dy, dx) in (0..3usize).flat_map(|dy| (0..5usize).map(move |dx| (dy, dx))).filter(|&(dy, dx)| (dy, dx) != (0, 0) && dy * dy + dx * dx < 8) {
                assert_ne!(tile(x, y), tile(x + dx, y + dy), "({x}, {y}) and {dx}, {dy} on");
                if x >= dx {
                    assert_ne!(tile(x, y), tile(x - dx, y + dy), "({x}, {y}) and {dx} back, {dy} on");
                }
            }
        }
    }
}
