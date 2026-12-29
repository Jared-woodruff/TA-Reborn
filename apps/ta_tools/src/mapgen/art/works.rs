//! What was built in space, as the picture shows it: the gantries ([`super::super::gantries`]), each a deck of plate
//! between kerbs with lamps along it, rails under its sides and a truss under its southern edge, the stars showing
//! through; and the platforms the bases stand on, laid with a metal world's panels ([`super::hull::parts`]).
//!
//! A deck's pattern comes round every [`ROUND`] pixels of the picture, whichever way it runs: the stretches of a
//! gantry that show nothing but itself and the stars are a few tiles laid over and over ([`Works::tile`]).

use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

use rustc_hash::FxHashMap;

use super::super::gantries::{Pad, Run, Span};
use super::super::noise::{perlin, ring2, smoothstep, unit};
use super::super::terrain::Land;
use super::hull::Steel;
use super::hull::parts::{PANEL, Part};
use super::hull::sheet::{Px, SUN};
use super::{Rgb, mix, scale, stars};

/// How many pixels of the picture a deck's pattern takes to come round again: whole tiles either way.
const ROUND: i32 = 128;
/// How many kinds of round there are.
const KINDS: f32 = 3.0;
/// How far the rails reach out beside a deck (pixels; one that runs aslant has them nearer), and how far down the
/// picture its truss does (rows): what the game's steel sides show of it.
const RAILS: f32 = 16.0;
const TRUSS: f32 = 31.0;
/// How far in from its edges dust drifts over what stands on rock (pixels).
const DRIFT: f32 = 18.0;

/// What of a gantry lies at a pixel.
#[derive(Clone, Copy)]
enum Shown {
    Deck,
    /// Beside it, so far out.
    Rails(f32),
    /// Under its southern edge, so many rows down.
    Truss(f32),
}

/// What was built on a map in space, ready to be painted.
pub struct Works<'a> {
    land: &'a Land,
    steel: &'a Steel,
    seed: u32,
    tw: usize,
    /// By tile, what shows there: the gantries by number, then the platforms.
    at: Vec<Vec<u16>>,
    panels: FxHashMap<(Part, u8), Vec<Rgb>>,
}

/// Where (x, z) lies along a gantry from its first end, and across it from its middle (pixels; to the south, or east
/// of one that runs south).
#[inline]
fn along(s: &Span, x: f32, z: f32) -> (f32, f32) {
    let (dx, dz) = (x - s.from.0, z - s.from.1);
    let (ax, az) = s.run.along();
    let (cx, cz) = match s.run {
        Run::East => (0.0, 1.0),
        Run::South => (1.0, 0.0),
        Run::SouthEast => (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        Run::NorthEast => (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    };
    (dx * ax + dz * az, dx * cx + dz * cz)
}

#[inline]
fn aslant(run: Run) -> bool {
    matches!(run, Run::SouthEast | Run::NorthEast)
}

/// Which round of its pattern a deck is in at `u` along it, how far into it, and how long a round is (pixels).
#[inline]
fn round(s: &Span, u: f32) -> (i32, f32, f32) {
    // (By the picture's columns, or its rows: so that all decks that run one way have the same tiles.)
    let (start, step, long) = match s.run {
        Run::South => (s.from.1 - s.level / 2.0, 1.0, ROUND as f32),
        Run::East => (s.from.0, 1.0, ROUND as f32),
        _ => (s.from.0, FRAC_1_SQRT_2, ROUND as f32 * SQRT_2),
    };
    let a = start + u * step;
    let n = (a / ROUND as f32).floor();
    (n as i32, (a - n * ROUND as f32) / step, long)
}

/// What of gantry `s` pixel (col, row) of the picture shows, if anything, and where that is along it and across.
fn shows(s: &Span, col: i32, row: i32) -> Option<(Shown, f32, f32)> {
    let (x, z) = (col as f32 + 0.5, row as f32 + 0.5 + s.level / 2.0);
    let ((u, v), half) = (along(s, x, z), s.run.half());
    let long = 0.0..=s.length();
    if v.abs() <= half {
        return long.contains(&u).then_some((Shown::Deck, u, v));
    }
    if v > half && s.run != Run::South {
        // (Straight down the picture from the deck's edge.)
        let t = (v - half) * if aslant(s.run) { SQRT_2 } else { 1.0 };
        let u = u - t * s.run.along().1;
        return (t <= TRUSS && long.contains(&u)).then_some((Shown::Truss(t), u, v));
    }
    let d = (v.abs() - half) * if aslant(s.run) { SQRT_2 } else { 1.0 };
    (d <= RAILS && long.contains(&u)).then_some((Shown::Rails(d), u, v))
}

/// -1 to 1 and back again every 2.
#[inline]
fn saw(x: f32) -> f32 {
    1.0 - 2.0 * (x.rem_euclid(2.0) - 1.0).abs()
}

#[inline]
fn px(high: f32, paint: Rgb) -> Px {
    Px { high, paint, glow: 0.0 }
}

impl<'a> Works<'a> {
    /// What was built on `land`, if anything was.
    pub fn new(land: &'a Land, steel: &'a Steel, seed: u32) -> Option<Works<'a>> {
        use rayon::prelude::*;
        if land.spans.is_empty() && land.pads.is_empty() {
            return None;
        }
        let (tw, th) = (land.w / 2, land.h / 2);
        let mut at = vec![Vec::new(); tw * th];
        let mut mark = |k: usize, [x0, y0, x1, y1]: [f32; 4], hit: &(dyn Fn(i32, i32) -> bool + Sync)| {
            let across = |a: f32, b: f32, n: usize| (a / 32.0).floor().max(0.0) as usize..((b / 32.0).ceil().max(0.0) as usize).min(n);
            let list: Vec<usize> = across(y0, y1, th).flat_map(|ty| across(x0, x1, tw).map(move |tx| ty * tw + tx)).collect();
            let found: Vec<usize> = list.into_par_iter().filter(|&i| (0..1024).any(|p| hit((i % tw * 32) as i32 + p % 32, (i / tw * 32) as i32 + p / 32))).collect();
            found.into_iter().for_each(|i| at[i].push(k as u16));
        };
        for (k, s) in land.spans.iter().enumerate() {
            let (r, up) = (s.run.half() + RAILS + 34.0, s.level / 2.0);
            let (lo, hi) = ((s.from.0.min(s.to.0), s.from.1.min(s.to.1)), (s.from.0.max(s.to.0), s.from.1.max(s.to.1)));
            mark(k, [lo.0 - r, lo.1 - r - up, hi.0 + r, hi.1 + r + TRUSS - up], &|col, row| shows(s, col, row).is_some());
        }
        for (k, p) in land.pads.iter().enumerate() {
            let (x, y, side) = (p.x as f32 * 16.0, p.z as f32 * 16.0 - p.level / 2.0, p.cells as f32 * 16.0);
            mark(land.spans.len() + k, [x, y, x + side, y + side], &|col, row| p.inside(col as f32 + 0.5, row as f32 + 0.5 + p.level / 2.0) > 0.0);
        }
        let mut wanted: Vec<(Part, u8)> = land.pads.iter().flat_map(|p| (0..(p.cells / 8).pow(2)).map(move |k| (p.cells / 8, k))).map(|(n, k)| panel(n, k % n, k / n, steel)).map(|(part, _, _, district)| (part, district)).collect();
        wanted.sort_unstable();
        wanted.dedup();
        let panels = wanted.into_par_iter().map(|(part, d)| ((part, d), part.draw(steel, d as usize))).collect();
        Some(Works { land, steel, seed, tw, at, panels })
    }

    /// Whether a tile shows any of it.
    pub fn shown(&self, tx: usize, ty: usize) -> bool {
        !self.at[ty * self.tw + tx].is_empty()
    }

    /// A tile whole, if it shows nothing but what was built and the stars.
    pub fn tile(&self, tx: usize, ty: usize) -> Option<Vec<Rgb>> {
        let list = &self.at[ty * self.tw + tx];
        if list.is_empty() {
            return None;
        }
        let (x0, y0) = ((tx * 32) as i32, (ty * 32) as i32);
        for &k in list {
            if let Some(p) = (k as usize).checked_sub(self.land.spans.len()).map(|k| &self.land.pads[k]) {
                let clear = |x: i32, y: i32| p.inside(x as f32, y as f32 + p.level / 2.0) >= DRIFT;
                if clear(x0, y0) && clear(x0 + 32, y0) && clear(x0, y0 + 32) && clear(x0 + 32, y0 + 32) {
                    return Some((0..1024).map(|i| self.platform(p, x0 + i % 32, y0 + i / 32)).collect());
                }
            }
        }
        // No rock in it, nor in front of it.
        let land = self.land;
        let cells = |a: i32, b: i32, n: usize| a.max(0) as usize..(b.max(0) as usize).min(n);
        for z in cells(y0 / 16 - 2, y0 / 16 + 12, land.h) {
            for x in cells(x0 / 16 - 1, x0 / 16 + 3, land.w) {
                let i = z * land.w + x;
                let y = z as f32 * 16.0;
                if !land.void[i] && !land.gantry[i] && y - land.height.data[i] / 2.0 - 16.0 < (y0 + 32) as f32 && y + 32.0 > y0 as f32 {
                    return None;
                }
            }
        }
        Some((0..1024).map(|i| (x0 + i % 32, y0 + i / 32)).map(|(col, row)| self.pixel(col, row, true, 0.0).unwrap_or_else(|| self.sky(col, row))).collect())
    }

    /// The stars at a pixel, the same a round further on.
    pub fn sky(&self, col: i32, row: i32) -> Rgb {
        let (col, row) = (col.rem_euclid(ROUND), row.rem_euclid(ROUND));
        stars(col, row, unit(col, row, 0x57a3), unit(col, row, 0x57a4))
    }

    /// What was built that shows at pixel (col, row), if any, where the ground seen is `h` high and the void, or was
    /// (`off`).
    pub fn pixel(&self, col: i32, row: i32, off: bool, h: f32) -> Option<Rgb> {
        let (tx, ty) = (col.div_euclid(32), row.div_euclid(32));
        let list = self.at.get(ty as usize * self.tw + tx as usize)?;
        for &k in list {
            let k = k as usize;
            if let Some(s) = self.land.spans.get(k) {
                // (Rock in front of it.)
                if h > s.level + 1.0 {
                    continue;
                }
                match shows(s, col, row) {
                    Some((Shown::Deck, u, v)) => {
                        let near = u.min(s.length() - u).min(s.run.half() - v.abs());
                        if !off && self.drifted(col, row, near) {
                            return None;
                        }
                        return Some(self.gantry(s, col, row));
                    }
                    Some((Shown::Rails(d), u, _)) if off => {
                        let (_, a, long) = round(s, u);
                        if self.rails(a, d, long).is_some() {
                            return Some(self.gantry(s, col, row));
                        }
                    }
                    Some((Shown::Truss(t), u, _)) if off => {
                        if let Some(c) = self.truss_lit(s, u, t, col, row) {
                            return Some(c);
                        }
                    }
                    _ => {}
                }
            } else {
                let p = &self.land.pads[k - self.land.spans.len()];
                let near = p.inside(col as f32 + 0.5, row as f32 + 0.5 + p.level / 2.0);
                if near > 0.0 && !self.drifted(col, row, near) {
                    return Some(self.platform(p, col, row));
                }
            }
        }
        None
    }

    /// Whether dust lies over what was built, `near` pixels in from its edge.
    fn drifted(&self, col: i32, row: i32, near: f32) -> bool {
        if near >= DRIFT {
            return false;
        }
        let (x, y) = (col as f32, row as f32);
        let n = perlin(x / 31.0, y / 31.0, self.seed ^ 0xd57) + 0.5 * perlin(x / 9.0, y / 9.0, self.seed ^ 0xd58);
        // (In drifts here and there, their edges in single grains.)
        smoothstep(0.10, 0.42, 1.2 * n - near / DRIFT) > unit(col, row, self.seed ^ 0xd59)
    }

    /// The colour of a platform at a pixel.
    fn platform(&self, p: &Pad, col: i32, row: i32) -> Rgb {
        let (x, y) = (col - p.x as i32 * 16, row + p.level as i32 / 2 - p.z as i32 * 16);
        let n = p.cells / 8;
        let (mx, my) = ((x / PANEL) as usize, (y / PANEL) as usize);
        let (part, px_, py_, district) = panel(n, mx.min(n - 1), my.min(n - 1), self.steel);
        let side = PANEL * part.panels();
        let c = self.panels[&(part, district)][((py_ as i32 * PANEL + y % PANEL) * side + px_ as i32 * PANEL + x % PANEL) as usize];
        let (fx, fz) = (col as f32 + 0.5, row as f32 + 0.5 + p.level / 2.0);
        if p.inside(fx, fz) >= 11.5 {
            return c;
        }
        // Its kerb, striped where its corners are cut off, a lamp to a panel.
        let steel = self.steel;
        let kerb = |x: f32, z: f32| {
            let e = p.inside(x, z);
            if e < 0.0 {
                return px(-2.5, steel.dark);
            }
            if e >= 10.5 {
                return px(0.0, c);
            }
            if e >= 9.0 {
                return px(-1.5, steel.dark);
            }
            let (a, b) = (x - p.x as f32 * 16.0, z - p.z as f32 * 16.0);
            let whole = p.cells as f32 * 16.0;
            let cut = a.min(whole - a) + b.min(whole - b) - 128.0 < e * SQRT_2 + 0.01;
            let s = match (cut, (a < whole / 2.0) == (b < whole / 2.0)) {
                (true, true) => a - b,
                (true, false) => a + b,
                _ if a.min(whole - a) < b.min(whole - b) => b,
                _ => a,
            };
            let far = if cut { f32::MAX } else { (s.rem_euclid(PANEL as f32) - 64.0).hypot(e - 4.6) };
            if far < 2.2 {
                return Px { high: 3.0, paint: steel.lamp, glow: 1.0 };
            }
            let high = 4.0 * (e.min(9.0 - e) / 1.4).clamp(0.0, 1.0);
            if far < 4.0 || (!cut && s.rem_euclid(32.0) < 1.2) {
                return px(high - 1.5, steel.dark);
            }
            let stripe = cut && s.rem_euclid(22.0) < 11.0;
            px(high, if stripe { steel.stripe } else if cut { scale(steel.dark, 1.35) } else { steel.plates[0][2] })
        };
        self.lit(&kerb, fx, fz, x, y, true)
    }

    /// The colour of a gantry's deck or its rails at a pixel.
    fn gantry(&self, s: &Span, col: i32, row: i32) -> Rgb {
        let (half, length) = (s.run.half(), s.length());
        let slim = if aslant(s.run) { SQRT_2 } else { 1.0 };
        let at = |x: f32, z: f32| {
            let (u, v) = along(s, x, z);
            if u < 0.0 || u > length {
                return px(-0.6, self.steel.grime);
            }
            let (n, a, long) = round(s, u);
            if v.abs() <= half {
                let kind = (unit(n, s.run as i32, self.seed ^ 0x6a7) * KINDS) as i32;
                self.deck(a, v, half, long, kind, u.min(length - u))
            } else {
                self.rails(a, (v.abs() - half) * slim, long).unwrap_or(px(-14.0, self.steel.dark))
            }
        };
        let (x, z) = (col as f32 + 0.5, row as f32 + 0.5 + s.level / 2.0);
        // (Its grain the same a round further on.)
        let (gx, gy) = match s.run {
            Run::East => (col.rem_euclid(ROUND), (z - s.from.1).floor() as i32),
            Run::South => ((x - s.from.0).floor() as i32, row.rem_euclid(ROUND)),
            Run::SouthEast => (col.rem_euclid(ROUND), (z - s.from.1 - (x - s.from.0)).floor() as i32),
            Run::NorthEast => (col.rem_euclid(ROUND), (z - s.from.1 + (x - s.from.0)).floor() as i32),
        };
        self.lit(&at, x, z, gx, gy, aslant(s.run))
    }

    /// A deck, `s` pixels into a round of its pattern of `long` and `v` across from its middle, `half` its half
    /// width; `kind` what kind of round this is, `end` how far off the nearer end of the gantry is.
    fn deck(&self, s: f32, v: f32, half: f32, long: f32, kind: i32, end: f32) -> Px {
        let steel = self.steel;
        let plates = &steel.plates[0];
        let dark = steel.dark;
        let bay = long / 4.0;
        let n = ((s / bay) as i32).clamp(0, 3);
        let b = s - n as f32 * bay;
        let seam = b.min(bay - b);
        let joint = s.min(long - s);
        let e = half - v.abs();
        // Its ends: a striped sill, and a beam with a lamp on either side.
        if end < 26.0 {
            if end < 1.6 {
                return px(-0.5, dark);
            }
            if end < 15.0 {
                let stripe = (v + end).rem_euclid(18.0) < 9.0;
                return px(1.2, if stripe { steel.stripe } else { scale(dark, 1.4) });
            }
            if end < 16.6 || end > 24.6 {
                return px(-2.0, dark);
            }
            let lamp = (end - 20.5).hypot(e - 6.0);
            if lamp < 2.4 {
                return Px { high: 4.0, paint: steel.lamp, glow: 1.0 };
            }
            let rivet = (v.rem_euclid(9.0) - 4.5).hypot((end - 20.5).abs() - 2.4) < 1.1;
            return px(3.4 * ((4.0 - (end - 20.6).abs()) / 1.3).clamp(0.0, 1.0) + if rivet { 0.9 } else { 0.0 }, if lamp < 4.2 { dark } else if rivet { steel.bare } else { plates[2] });
        }
        // The kerb.
        if e < 10.0 {
            let lamp = (s - long * 0.25).abs().min((s - long * 0.75).abs()).hypot(e - 5.0);
            if lamp < 2.3 {
                return Px { high: 4.6, paint: steel.lamp, glow: 1.0 };
            }
            let high = 5.0 * (e.min(10.0 - e) / 1.4).clamp(0.0, 1.0);
            if lamp < 4.2 {
                return px(high, scale(dark, 1.2));
            }
            if seam < 0.8 {
                return px(high - 2.0, dark);
            }
            let rivet = ((b + 4.0).rem_euclid(8.0) - 4.0).hypot((e - 5.0).abs() - 2.4) < 1.0;
            if n % 3 == 0 && !rivet {
                return px(high, if (s + v).rem_euclid(15.0) < 7.5 { steel.stripe } else { scale(dark, 1.4) });
            }
            return px(high + if rivet { 0.9 } else { 0.0 }, if rivet { steel.bare } else { scale(plates[2], 0.96) });
        }
        if e < 11.6 {
            return px(-3.0, dark);
        }
        // Along the one side pipes in a channel, along the other a grating.
        if e < 26.0 {
            if seam < 1.8 {
                return px(0.8, plates[1]);
            }
            if v > 0.0 {
                let strap = (b - bay * 0.5).abs() < 2.0;
                for (c, which) in [(15.8, 0), (22.4, 1)] {
                    let (d, r) = ((e - c).abs(), if strap { 3.9 } else { 3.1 });
                    if d < r {
                        return px(-2.6 + (r * r - d * d).sqrt(), scale(steel.pipes[which], if strap { 0.7 } else { 0.96 }));
                    }
                }
                return px(-4.4, scale(dark, 1.25));
            }
            if e < 13.0 || e > 24.6 {
                return px(0.6, plates[2]);
            }
            return if b.rem_euclid(4.0) < 1.9 { px(0.2, plates[1]) } else { px(-3.8, dark) };
        }
        if e < 28.0 {
            return px(2.0, plates[3]);
        }
        // The joint between two rounds, its teeth in one another.
        if joint < 7.0 {
            if joint > 5.8 {
                return px(-2.0, dark);
            }
            let middle = if s < long * 0.5 { s } else { s - long };
            if (middle - 2.0 * saw(v / 5.0)).abs() < 0.9 {
                return px(-2.4, dark);
            }
            let bolt = (v.rem_euclid(10.0) - 5.0).hypot(joint - 4.2) < 1.1;
            return px(if bolt { 2.3 } else { 1.4 }, if bolt { steel.bare } else { scale(plates[4], 1.12) });
        }
        // Down the middle a line of lights.
        let a = v.abs();
        if a < 7.6 {
            let m = (b - bay * 0.5).abs();
            return if a > 6.0 {
                px(1.0, plates[3])
            } else if a > 4.9 {
                px(-2.4, dark)
            } else if m < 5.0 && a < 1.5 {
                Px { high: -1.4, paint: steel.lamp, glow: 1.0 }
            } else if m < 6.6 && a < 3.0 {
                px(-1.0, dark)
            } else {
                px(if b.rem_euclid(6.0) < 1.0 { -3.0 } else { -2.0 }, scale(plates[4], 0.86))
            };
        }
        // The lanes: plates, some two abreast.
        let (q, width) = (a - 7.6, half - 35.6);
        let own = |which: i32, side: i32| unit(n + 4 * (v > 0.0) as i32 + 8 * side, which + 16 * kind, steel.seed ^ 0xdec);
        // (In some rounds an arrow each way, on a plate of its own.)
        let way = if v > 0.0 { 1.0 } else { -1.0 };
        let sign = kind == 1 && n == if v > 0.0 { 2 } else { 1 };
        let two = own(1, 0) < 0.55 && !sign;
        let side = (two && q > width * 0.5) as i32;
        let (t, w) = if two { (q - side as f32 * width * 0.5, width * 0.5) } else { (q, width) };
        if seam < 0.9 || t < 0.9 {
            return px(-2.0, dark);
        }
        let tone = scale(plates[(own(2, side) * 4.99) as usize], 0.88 + 0.24 * own(3, side));
        let lift = [0.0, 0.0, 0.7, -0.6][(own(4, side) * 3.99) as usize];
        let edge = seam.min(t).min(w - t);
        let mut p = px(lift - if edge < 1.8 { 0.45 } else { 0.0 }, tone);
        let (i, j) = (b as i32, t as i32);
        match if sign { 0.9 } else { own(5, side) } {
            k if k < 0.30 => {
                if edge > 3.4 && (if (i / 4 + j / 4) % 2 == 0 { i + j } else { i - j }).rem_euclid(4) < 1 {
                    p.high += 1.0;
                }
            }
            k if k < 0.42 => {
                // A hatch let in, bolted round.
                if edge > 5.0 {
                    p = px(lift - 1.5, scale(plates[(own(6, side) * 4.99) as usize], 0.92));
                    if (6.6..8.0).contains(&edge) && (i + j) % 5 < 2 {
                        p = px(lift - 0.6, steel.bare);
                    }
                }
            }
            k if k < 0.54 => {
                if edge > 3.8 && b.rem_euclid(4.0) >= 2.0 {
                    p = px(lift - 2.4, scale(dark, 1.15));
                }
            }
            k if k < 0.70 => {
                // A patch riveted on.
                if edge > 5.6 {
                    p = px(lift + 1.4, scale(plates[(own(6, side) * 4.99) as usize], 1.02));
                    if (7.0..8.4).contains(&edge) && (i + j) % 7 < 2 {
                        p.high += 0.8;
                        p.paint = steel.bare;
                    }
                }
            }
            _ => {
                if (2.6..4.0).contains(&edge) && (i + j) % 8 < 2 {
                    p = px(lift + 0.9, mix(tone, steel.bare, 0.6));
                }
            }
        }
        // Bright where tracks run.
        let run = (q - width * 0.26).abs().min((q - width * 0.76).abs());
        p.paint = mix(p.paint, steel.bare, 0.15 * smoothstep(5.0, 2.0, run));
        // Marked: each lane's side, and which way it goes.
        let (along, y) = ((b - bay * 0.5) * way, (q - width * 0.48).abs());
        let arrow = sign && ((-11.0..0.5).contains(&along) && y < 2.4 || (0.5..11.5).contains(&along) && y < (11.5 - along) * 0.72);
        if arrow || (width - 4.4..width - 2.6).contains(&q) {
            p.paint = mix(p.paint, steel.mark, if arrow { 0.85 } else { 0.72 });
        }
        p
    }

    /// The rails beside a deck, `d` pixels out from it (0 to [`RAILS`]): a beam on posts, braced; none where they are
    /// open.
    fn rails(&self, s: f32, d: f32, long: f32) -> Option<Px> {
        let plates = &self.steel.plates[0];
        let bay = long / 4.0;
        let n = (s / bay) as i32;
        let b = s - n as f32 * bay;
        let seam = b.min(bay - b);
        if d < 1.4 {
            return Some(px(-6.0, self.steel.dark));
        }
        if n % 2 == 1 && b < bay * 0.5 && seam.hypot(d - 12.4) < 1.9 {
            return Some(Px { high: -6.0, paint: self.steel.lamp, glow: 1.0 });
        }
        if (10.4..14.6).contains(&d) {
            return Some(px(-7.5 + ((d - 10.4).min(14.6 - d) / 1.2).min(1.0), if seam < 3.6 { plates[4] } else { plates[2] }));
        }
        if d < 11.0 && seam < 2.0 {
            return Some(px(-8.0, plates[1]));
        }
        let brace = 11.0 * (b / bay * 2.0 - 1.0).abs();
        (d < 11.0 && (d - brace).abs() < 1.6).then(|| px(-9.0, plates[4]))
    }

    /// The truss under a deck's southern edge, `t` rows down: how far it stands out to the south in place of up; none
    /// where it is open to the stars.
    fn truss(&self, s: f32, t: f32, long: f32, kind: i32) -> Option<Px> {
        let steel = self.steel;
        let plates = &steel.plates[0];
        let bay = long / 4.0;
        let n = ((s / bay) as i32).clamp(0, 3);
        let b = s - n as f32 * bay;
        let seam = b.min(bay - b);
        if t < 4.4 {
            let rivet = ((b + 4.0).rem_euclid(8.0) - 4.0).hypot(t - 2.4) < 1.0;
            return Some(px(if rivet { 2.8 } else { 2.0 }, if rivet { steel.bare } else { plates[3] }));
        }
        if t < 5.6 {
            return Some(px(-1.0, steel.dark));
        }
        if t < 23.0 {
            if seam < 2.4 {
                return Some(px(1.8, plates[2]));
            }
            // In one bay a machine house, its windows lit.
            if n == 1 + kind % 2 && seam > 4.6 && (8.0..21.0).contains(&t) {
                let k = (b - bay * 0.5 + 40.0).rem_euclid(8.0);
                if (12.0..16.0).contains(&t) && (2.0..6.2).contains(&k) && seam > 6.0 {
                    return Some(Px { high: 1.4, paint: steel.lamp, glow: 1.0 });
                }
                return Some(px(2.4, if t < 9.4 { plates[3] } else { steel.wall[0] }));
            }
            let (x, k) = (b / bay, (t - 5.6) / 17.4);
            if (x - k).abs().min((x + k - 1.0).abs()) * bay < 1.7 {
                return Some(px(1.0, plates[1]));
            }
            let d = (t - 14.4).abs();
            if d < 3.4 {
                return Some(px(-2.0 + (11.6 - d * d).max(0.0).sqrt() * 0.5, scale(steel.pipes[0], 0.62)));
            }
            return Some(px(-3.0, scale(steel.dark, 0.62)));
        }
        if t < 27.4 {
            return Some(px(1.8, plates[2]));
        }
        (seam < 1.7 && t < 30.4).then(|| px(0.6, plates[4]))
    }

    /// The colour of a gantry's truss, which faces south, away from the sun: the sky's light on it from above, the
    /// sun's along its western edges.
    fn truss_lit(&self, s: &Span, u: f32, t: f32, col: i32, row: i32) -> Option<Rgb> {
        let (n, a, long) = round(s, u);
        let kind = (unit(n, s.run as i32, self.seed ^ 0x6a7) * KINDS) as i32;
        let p = self.truss(a, t, long, kind)?;
        if p.glow > 0.0 {
            return Some(p.paint);
        }
        let high = |ds: f32, dt: f32| self.truss((a + ds).rem_euclid(long), (t + dt).clamp(0.0, TRUSS), long, kind).map_or(-3.0, |p| p.high);
        let light = 0.56 + 0.16 * (high(0.0, 1.2) - high(0.0, -1.2)).clamp(-1.5, 2.0) + 0.08 * (high(1.2, 0.0) - high(-1.2, 0.0)).clamp(-1.5, 2.0);
        // (Lit by its own lamps.)
        let glow = [(0.0, 3.5), (0.0, -3.5), (3.5, 0.0), (-3.5, 0.0)].iter().filter(|(ds, dt)| self.truss((a + ds).rem_euclid(long), (t + dt).clamp(0.0, TRUSS), long, kind).is_some_and(|p| p.glow > 0.0)).count() as f32 * 0.09;
        let white = unit(col.rem_euclid(ROUND), row.rem_euclid(ROUND), self.seed ^ 0x7a1);
        let c = scale(p.paint, light * smoothstep(-8.0, 4.0, TRUSS - t).max(0.4) * (0.92 + 0.16 * white));
        Some([0, 1, 2].map(|k| (c[k] + self.steel.lamp[k] * glow).clamp(0.0, 1.0)))
    }

    /// The colour of what lies at (x, z) of the ground, `at` telling what lies where: under the hull's sun, its edges
    /// worn bright, its corners dirty. (gx, gy): where its grain is read; `soft`: its lines run aslant.
    fn lit(&self, at: &impl Fn(f32, f32) -> Px, x: f32, z: f32, gx: i32, gy: i32, soft: bool) -> Rgb {
        const D: f32 = FRAC_1_SQRT_2;
        const ROSE: [(f32, f32); 8] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D), (-1.0, 0.0), (-D, -D), (0.0, -1.0), (D, -D)];
        let s = self.steel;
        let mut p = at(x, z);
        if p.glow >= 1.0 {
            return p.paint;
        }
        if soft {
            let four = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)].map(|(dx, dz)| at(x + dx, z + dz)).map(|q| if q.glow > 0.0 { p } else { q });
            p.high = four.iter().map(|q| q.high).sum::<f32>() / 4.0;
            p.paint = [0, 1, 2].map(|k| four.iter().map(|q| q.paint[k]).sum::<f32>() / 4.0);
        }
        let high = |dx: f32, dz: f32| at(x + dx, z + dz).high;
        let (lx, lz) = ((high(1.0, 0.0) - high(-1.0, 0.0)) * 0.5, (high(0.0, 1.0) - high(0.0, -1.0)) * 0.5);
        let mut light = ((-lx * SUN[0] - lz * SUN[1] + SUN[2]) / (lx * lx + lz * lz + 1.0).sqrt() / SUN[2]).clamp(0.22, 1.55);
        let across = SUN[0].hypot(SUN[1]);
        let mut shade = 0.0f32;
        for k in [1.0, 2.0, 3.0, 4.5, 6.0, 8.0, 10.5, 13.0, 16.0] {
            shade = shade.max(smoothstep(0.0, 1.5, high(SUN[0] / across * k, SUN[1] / across * k) - p.high - SUN[2] / across * k + 0.4));
        }
        light *= 1.0 - 0.5 * shade;
        let (mut near, mut wide, mut halo) = (0.0, 0.0, 0.0);
        for (dx, dz) in ROSE {
            let (a, b) = (at(x + dx * 2.2, z + dz * 2.2), at(x + dx * 5.0, z + dz * 5.0));
            near += a.high / 8.0;
            wide += b.high / 8.0;
            halo += (a.glow * 0.6 + b.glow * 0.4) / 8.0;
        }
        light *= 1.0 - (0.085 * (near - p.high) + 0.045 * (wide - p.high)).clamp(0.0, 0.5);
        // (All these noises come round with the pattern.)
        let (fx, fy) = (gx as f32, gy as f32);
        let noise = |size: f32, which: u32| {
            let n = (ROUND as f32 / size).round();
            ring2(fx * n / ROUND as f32, fy * n / ROUND as f32, (n as i32, n as i32), s.seed ^ which)
        };
        let (white, fine) = (unit(gx, gy, s.seed ^ 0x51), noise(3.0, 0x52) * 0.5 + 0.5);
        let mut c = mix(p.paint, s.bare, 0.42 * smoothstep(0.3, 1.3, p.high - near) * (0.4 + 0.6 * fine));
        c = mix(c, s.grime, s.grimy * smoothstep(0.2, 2.2, near - p.high) * 0.6);
        c = scale(c, 1.0 + 0.16 * (noise(32.0, 0x53) + 0.5 * noise(12.8, 0x55)));
        let blot = 0.5 + 0.42 * noise(21.0, 0x54) + 0.25 * noise(8.0, 0x56) + 0.10 * smoothstep(0.3, 1.6, near - p.high);
        let rust = smoothstep(0.70 - 0.16 * s.rusty, 0.80 - 0.10 * s.rusty, blot + 0.12 * (fine - 0.5)) * s.rusty.min(1.0);
        c = mix(c, scale(s.rust, 0.75 + 0.5 * fine), 0.8 * rust);
        c = scale(c, light * (1.0 + 0.17 * (white - 0.5) + 0.12 * (fine - 0.5)));
        [0, 1, 2].map(|k| (c[k] + s.lamp[k] * 0.5 * halo).clamp(0.0, 1.0))
    }
}

/// What panel (mx, my) of a platform of `n` a side is: the part, which panel of it, and in which plates.
fn panel(n: usize, mx: usize, my: usize, steel: &Steel) -> (Part, u8, u8, u8) {
    let middle = n / 2 - 1;
    let two = |at: usize, from: usize| (from..from + 2).contains(&at);
    let great = |part: Part, x: usize, y: usize| (part, (mx - x) as u8, (my - y) as u8, 0);
    if two(mx, middle) && two(my, middle) {
        return great(if n > 4 { Part::Turbine } else { Part::Pad }, middle, middle);
    }
    if n > 4 {
        // (A station: great works round its turbine.)
        for (part, x, y) in [(Part::Array, middle, middle - 2), (Part::Array, middle, middle + 2), (Part::Spheres, middle - 2, middle), (Part::Doors(5), middle + 2, middle)] {
            if two(mx, x) && two(my, y) {
                return great(part, x, y);
            }
        }
    }
    const SINGLE: [Part; 12] = [Part::Plates(1), Part::Vents, Part::Hatch, Part::Plates(2), Part::Tanks, Part::Fan, Part::Plates(4), Part::Engine(0), Part::Grating, Part::Fins, Part::Lift, Part::Plates(5)];
    let k = (unit(mx as i32, my as i32, steel.seed ^ 0x9ad ^ n as u32) * 12.0) as usize;
    let district = (unit(mx as i32, my as i32, steel.seed ^ 0x9ae) * steel.plates.len() as f32) as u8;
    (SINGLE[k.min(11)], 0, 0, district.min(steel.plates.len() as u8 - 1))
}
