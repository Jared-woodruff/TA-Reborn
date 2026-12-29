//! Built land (metal worlds): decks of plating at a few levels on a grid of blocks, their corners cut off, dropping
//! to coolant channels at steep walls, joined by straight ramps where neighbouring decks differ by a level, and
//! what stands on them: bunkers, silos, domes, stepped towers, wells of coolant; square and round, as TA's metal
//! worlds are built.
//!
//! A block's level comes from a smooth noise read at its middle (through the symmetry, so the
//! blocks of a symmetric map are twins); channels follow the lines where a second noise is high,
//! so they run in canals across the map rather than as scattered pools. Each block keeps a margin
//! at its own level; across its border with a neighbour the height steps in two cells (a wall)
//! or, along the middle of the border where a ramp is chosen, rises evenly over the ramp's
//! length. Everything keeps to the painter's panels ([`PANEL`] cells): the decks' levels lie a whole number of [`STEP`]s
//! up, so that the picture shows each a whole number of tiles further up, and what is built fills whole panels. So
//! the tiles painted for one silo do for all.

use super::field::Field;
use super::noise::{fbm, ridged, unit};
use super::terrain::Sym;

/// Cells across a panel of the decks' plating (four tiles).
pub const PANEL: usize = 8;

/// The decks' levels are whole numbers of this: a tile further up the picture each.
pub const STEP: f32 = 64.0;

/// How a built world's land is laid out.
#[derive(Clone)]
pub struct Decks {
    /// Cells across a block, a whole number of panels.
    pub block: usize,
    /// The decks' heights, lowest first, whole numbers of [`STEP`].
    pub levels: Vec<f32>,
    /// The channels' floor (below the sea), and how much of the map they take (0 none).
    pub floor: f32,
    pub channels: f32,
    /// How far the decks' corners are cut off (cells along either side).
    pub cut: usize,
    /// How many blocks carry structures (0 to 1), and which there are: how many of them stand together, across and
    /// down, and how often.
    pub built: f32,
    pub kinds: Vec<(Kind, [usize; 2], f32)>,
    /// How many of the borders between decks a level apart carry a ramp (0 to 1); the others are
    /// walls. Borders more than a level apart are always walls.
    pub ramps: f32,
}

/// What stands on a deck: its size in cells (two less than the panels it fills: 6, 14, 22), its height over the deck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A block of armour, its sides sheer.
    Bunker { w: usize, d: usize, high: f32 },
    /// Blocks one on another, each two cells in from the one below.
    Steps { w: usize, d: usize, each: f32, tiers: usize },
    /// A round tower, its roof a low dome.
    Silo { size: usize, high: f32 },
    /// A half sphere.
    Dome { size: usize, high: f32 },
    /// Four sloping sides to a flat top.
    Pyramid { size: usize, high: f32 },
    /// A round pool of coolant in a raised rim.
    Well { size: usize, rim: f32 },
}

impl Kind {
    /// Its cells across and down.
    pub fn size(self) -> (usize, usize) {
        match self {
            Kind::Bunker { w, d, .. } | Kind::Steps { w, d, .. } => (w, d),
            Kind::Silo { size, .. } | Kind::Dome { size, .. } | Kind::Pyramid { size, .. } | Kind::Well { size, .. } => (size, size),
        }
    }

    /// The ground's height at its point (i, j) (cells from its north-west corner), over a deck at `deck`; `floor` is
    /// the channels'.
    fn height(self, i: usize, j: usize, deck: f32, floor: f32) -> f32 {
        let (w, d) = self.size();
        let edge = i.min(j).min(w - 1 - i).min(d - 1 - j);
        // How far from its middle, 1 at the middle of its sides.
        let (mx, mz) = ((w - 1) as f32 / 2.0, (d - 1) as f32 / 2.0);
        let r = (i as f32 - mx).hypot(j as f32 - mz) / mx;
        match self {
            Kind::Bunker { high, .. } => deck + if edge > 0 { high } else { 0.0 },
            Kind::Steps { each, tiers, .. } => deck + each * (edge.div_ceil(2)).min(tiers) as f32,
            Kind::Silo { high, .. } => deck + if r > 1.03 { 0.0 } else { high + 0.16 * high * (1.0 - r * r).max(0.0) },
            Kind::Dome { high, .. } => deck + high * (1.0 - r * r).max(0.0).sqrt(),
            Kind::Pyramid { high, .. } => deck + (edge as f32 / ((w / 2 - 2).max(1)) as f32).min(1.0) * high,
            Kind::Well { rim, .. } => {
                if r > 1.0 {
                    deck
                } else if r > 0.72 {
                    deck + rim
                } else {
                    floor
                }
            }
        }
    }
}

/// A structure: what it is, its north-west cell and the height of its deck.
#[derive(Clone, Copy, Debug)]
pub struct Stands {
    pub kind: Kind,
    pub x: usize,
    pub z: usize,
    pub deck: f32,
}

/// What the painter reads of a built world.
pub struct Built {
    /// Cells across a block.
    pub block: usize,
    /// The height of the deck at each cell (the channels' floor in them), whatever stands on it.
    pub deck: Vec<f32>,
    pub stands: Vec<Stands>,
    /// Which of `stands` is at each cell (from 1; 0 none).
    pub stand_of: Vec<u16>,
    /// Cells on a ramp.
    pub ramp: Vec<bool>,
}

/// The heights of a built world `w` x `h` cells, and what was built.
pub fn build(d: &Decks, w: usize, h: usize, seed: u32, sym: &Sym) -> (Field, Built) {
    let b = d.block.max(8);
    let (bw, bh) = (w.div_ceil(b), h.div_ceil(b));
    let nf = w.max(h) as f32;
    // Each block's level: the noise at its middle, ranked into the levels' shares.
    let mid = |i: usize, j: usize| ((i * b + b / 2).min(w - 1) as f32, (j * b + b / 2).min(h - 1) as f32);
    let raw: Vec<f32> = (0..bw * bh)
        .map(|k| {
            let (x, z) = mid(k % bw, k / bw);
            sym.eval(x, z, |x, z| fbm(x / nf * 3.0, z / nf * 3.0, seed ^ 0xDE1, 4))
        })
        .collect();
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|&a, &c| raw[a].total_cmp(&raw[c]).then(a.cmp(&c)));
    let mut level = vec![0i32; bw * bh];
    let n = d.levels.len() as f32;
    for (r, &k) in order.iter().enumerate() {
        level[k] = ((r as f32 / raw.len() as f32) * n).floor().min(n - 1.0) as i32;
    }
    // Channels: blocks where canal lines run (ridges of a noise), the lowest ones first.
    if d.channels > 0.0 {
        let canal: Vec<f32> = (0..bw * bh)
            .map(|k| {
                let (x, z) = mid(k % bw, k / bw);
                sym.eval(x, z, |x, z| ridged(x / nf * 2.2, z / nf * 2.2, seed ^ 0xC4A, 3)) - level[k] as f32 * 0.08
            })
            .collect();
        let mut by: Vec<usize> = (0..canal.len()).collect();
        by.sort_by(|&a, &c| canal[c].total_cmp(&canal[a]).then(a.cmp(&c)));
        for &k in by.iter().take((d.channels * canal.len() as f32) as usize) {
            level[k] = -1;
        }
    }
    // Twins agree (the ranking above can split a tie across the halves).
    if sym.on {
        for k in 0..bw * bh {
            let (i, j) = (k % bw, k / bw);
            let t = (bh - 1 - j) * bw + (bw - 1 - i);
            if t > k {
                let v = level[k].max(level[t]);
                level[k] = v;
                level[t] = v;
            }
        }
    }
    let height_of = |lv: i32| if lv < 0 { d.floor } else { d.levels[lv as usize] };
    // Which borders carry a ramp: between decks a level apart, chosen by a hash of the pair
    // (the same for a border and its twin).
    let ramp_between = |a: usize, c: usize| -> bool {
        let (la, lc) = (level[a], level[c]);
        if la < 0 || lc < 0 || (la - lc).abs() != 1 {
            return false;
        }
        let twin = |k: usize| (bh - 1 - k / bw) * bw + (bw - 1 - k % bw);
        let pair = |p: usize, q: usize| (p.min(q), p.max(q));
        let key = if sym.on { pair(a, c).min(pair(twin(a), twin(c))) } else { pair(a, c) };
        unit(key.0 as i32, key.1 as i32, seed ^ 0x4A9) < d.ramps
    };
    // Each cell's level: its block's, but for the corners cut off: where a deck stands over both its neighbours at a
    // corner, the corner lies as the higher of them; where it lies under both, it is filled up to the lower.
    let there = |i: i64, j: i64| (i >= 0 && j >= 0 && i < bw as i64 && j < bh as i64).then(|| level[j as usize * bw + i as usize]);
    let mut lies = vec![0i32; w * h];
    for z in 0..h {
        for x in 0..w {
            let (i, j) = ((x / b) as i64, (z / b) as i64);
            let own = level[j as usize * bw + i as usize];
            let (lx, lz) = (x % b, z % b);
            let (dx, dz) = (lx.min(b - 1 - lx), lz.min(b - 1 - lz));
            let mut v = own;
            if dx + dz < d.cut {
                let (si, sj) = (if lx * 2 < b { -1 } else { 1 }, if lz * 2 < b { -1 } else { 1 });
                if let (Some(a), Some(c), Some(over)) = (there(i + si, j), there(i, j + sj), there(i + si, j + sj)) {
                    if a < own && c < own && over < own {
                        v = a.max(c).max(over);
                    } else if a > own && c > own && over > own {
                        v = a.min(c).min(over);
                    }
                }
            }
            lies[z * w + x] = v;
        }
    }
    let deck: Vec<f32> = lies.iter().map(|&v| height_of(v)).collect();
    let mut height = Field::new(w, h, 0.0);
    let mut ramp = vec![false; w * h];
    // (How far across a border a ramp runs, each side, and how wide it is along it.)
    let (run, half_wide) = (((d.levels.windows(2).map(|p| p[1] - p[0]).fold(0.0f32, f32::max)) / 10.0).ceil() as i64, (b as i64 / 4).max(3));
    for z in 0..h {
        for x in 0..w {
            let (i, j) = (x / b, z / b);
            let k = j * bw + i;
            let own = deck[z * w + x];
            // A wall: the cell beside lower ground lies halfway down to it.
            let mut lower = own;
            for (dx, dz) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let (nx, nz) = (x as i64 + dx, z as i64 + dz);
                if nx >= 0 && nz >= 0 && nx < w as i64 && nz < h as i64 {
                    lower = lower.min(deck[nz as usize * w + nx as usize]);
                }
            }
            let mut v = lower + (own - lower) * 0.5;
            let (lx, lz) = ((x % b) as i64, (z % b) as i64);
            let bi = b as i64;
            // The neighbour across the nearest border, and how far it is.
            let borders = [(-1i64, 0i64, lx), (1, 0, bi - 1 - lx), (0, -1, lz), (0, 1, bi - 1 - lz)];
            for &(di, dj, dist) in &borders {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 || ni >= bw as i64 || nj >= bh as i64 {
                    continue;
                }
                let nk = nj as usize * bw + ni as usize;
                // Along the border, how far from its middle (doubled, so a cell and its twin
                // measure alike).
                let along = if di != 0 { 2 * lz + 1 - bi } else { 2 * lx + 1 - bi };
                if ramp_between(k, nk) && along.abs() <= 2 * half_wide && dist < run {
                    // On the ramp: from this deck's level at `run` cells in to the middle of
                    // the rise at the border.
                    let (from, to) = (height_of(level[k]), height_of(level[nk]));
                    let t = 0.5 - (dist as f32 + 0.5) / (2.0 * run as f32);
                    let r = from + (to - from) * t.clamp(0.0, 0.5);
                    if (r - from).abs() > 0.01 {
                        v = r;
                        ramp[z * w + x] = true;
                    }
                }
            }
            height.set(x, z, v);
        }
    }
    // What stands on the decks, a panel clear of their borders at least.
    let mut stands: Vec<Stands> = Vec::new();
    let mut stand_of = vec![0u16; w * h];
    let shares: f32 = d.kinds.iter().map(|k| k.2).sum();
    for k in 0..bw * bh {
        let (i, j) = (k % bw, k / bw);
        if level[k] < 0 || unit(i as i32, j as i32, seed ^ 0xB4B) >= d.built {
            continue;
        }
        if sym.on && !sym.first(mid(i, j).0, mid(i, j).1) {
            continue;
        }
        let mut left = unit(j as i32, i as i32, seed ^ 0xB4C) * shares;
        let Some(&(kind, [across, down], _)) = d.kinds.iter().find(|k| {
            left -= k.2;
            left < 0.0
        }) else {
            continue;
        };
        let (sw, sh) = kind.size();
        let (pw, ph) = ((sw + 2).div_ceil(PANEL), (sh + 2).div_ceil(PANEL));
        let (Some(fx), Some(fz)) = ((b / PANEL).checked_sub(pw * across + 2), (b / PANEL).checked_sub(ph * down + 2)) else { continue };
        let off = |u: f32, free: usize| 1 + ((u * (free + 1) as f32) as usize).min(free);
        let (px, pz) = (off(unit(i as i32, j as i32, seed ^ 0xB4D), fx), off(unit(j as i32, i as i32, seed ^ 0xB4E), fz));
        let at = height_of(level[k]);
        for n in 0..across * down {
            let (x, z) = (i * b + (px + n % across * pw) * PANEL + 1, j * b + (pz + n / across * ph) * PANEL + 1);
            stands.push(Stands { kind, x, z, deck: at });
            if sym.on {
                stands.push(Stands { kind, x: w - x - sw, z: h - z - sh, deck: at });
            }
        }
    }
    // (Not where a ramp runs up to the deck.)
    stands.retain(|s| {
        let (sw, sh) = s.kind.size();
        s.x + sw + 2 < w && s.z + sh + 2 < h && s.x >= 2 && s.z >= 2 && (s.z - 2..s.z + sh + 2).all(|z| (s.x - 2..s.x + sw + 2).all(|x| !ramp[z * w + x] && height.at(x, z) == s.deck))
    });
    for (n, s) in stands.iter().enumerate() {
        let (sw, sh) = s.kind.size();
        for j in 0..sh {
            for i in 0..sw {
                height.set(s.x + i, s.z + j, s.kind.height(i, j, s.deck, d.floor));
                stand_of[(s.z + j) * w + s.x + i] = n as u16 + 1;
            }
        }
    }
    (height, Built { block: b, deck, stands, stand_of, ramp })
}
