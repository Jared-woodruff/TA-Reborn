//! A stretch of hull as it is drawn: what each of its pixels is painted with and how high it stands over the deck,
//! lit at the end by one sun, as TA's own metal worlds are: from the north-west and high, so that every raised thing
//! has a bright edge there and a dark one across from it.

use super::super::super::noise::{fbm, lerp, smoothstep, unit, value};
use super::super::{Rgb, mix, scale};
use super::Steel;

/// How far beyond its edges a sheet is drawn (pixels), for the light and shade that come from there.
pub const MARGIN: i32 = 22;
/// Where the sun stands: east, south, up.
pub const SUN: [f32; 3] = [-0.62, -0.36, 0.70];

/// A pixel: how high it stands (pixels), what it is painted with, and how much of that is its own light (0..1).
#[derive(Clone, Copy)]
pub struct Px {
    pub high: f32,
    pub paint: Rgb,
    pub glow: f32,
}

/// A stretch of hull, `w` × `h` pixels and a margin round it.
pub struct Sheet<'a> {
    pub steel: &'a Steel,
    /// The colours its plates are of.
    pub plates: [Rgb; 5],
    pub w: i32,
    pub h: i32,
    px: Vec<Px>,
}

/// A line drawn along a sheet: straight, or a quarter of a circle.
#[derive(Clone, Copy, Debug)]
pub enum Path {
    /// From a point along x (`true`) or y, so far.
    Line { x: f32, y: f32, along_x: bool, len: f32 },
    /// Round a corner of the sheet: its middle and radius.
    Arc { x: f32, y: f32, r: f32 },
}

impl Path {
    /// How far (x, y) lies to one side of it or the other, and how far along: none past its ends.
    pub fn at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        match *self {
            Path::Line { x: x0, y: y0, along_x, len } => {
                let (s, d) = if along_x { (x - x0, y - y0) } else { (y - y0, x - x0) };
                (0.0..=len).contains(&s).then_some((d, s))
            }
            Path::Arc { x: cx, y: cy, r } => {
                let (dx, dy) = (x - cx, y - cy);
                Some((dx.hypot(dy) - r, dy.abs().atan2(dx.abs()) * r))
            }
        }
    }
}

impl<'a> Sheet<'a> {
    pub fn new(steel: &'a Steel, district: usize, w: i32, h: i32) -> Sheet<'a> {
        let plates = steel.plates[district % steel.plates.len()];
        Sheet { steel, plates, w, h, px: vec![Px { high: 0.0, paint: plates[0], glow: 0.0 }; ((w + 2 * MARGIN) * (h + 2 * MARGIN)) as usize] }
    }

    #[inline]
    fn index(&self, x: i32, y: i32) -> usize {
        ((y + MARGIN) * (self.w + 2 * MARGIN) + x + MARGIN) as usize
    }

    /// Draws the pixels from (x0, y0) up to (x1, y1), each told its middle.
    pub fn each(&mut self, [x0, y0, x1, y1]: [i32; 4], mut f: impl FnMut(f32, f32, &mut Px)) {
        for y in y0.max(-MARGIN)..y1.min(self.h + MARGIN) {
            for x in x0.max(-MARGIN)..x1.min(self.w + MARGIN) {
                let i = self.index(x, y);
                f(x as f32 + 0.5, y as f32 + 0.5, &mut self.px[i]);
            }
        }
    }

    /// The whole sheet and its margin.
    pub fn whole(&self) -> [i32; 4] {
        [-MARGIN, -MARGIN, self.w + MARGIN, self.h + MARGIN]
    }

    /// Lays plates over a rectangle: cut across again and again, none longer than `big`, a seam round each.
    pub fn plating(&mut self, r: [i32; 4], big: i32, seed: u32) {
        let mut left = vec![(r, seed)];
        while let Some(([x0, y0, x1, y1], seed)) = left.pop() {
            let (w, h) = (x1 - x0, y1 - y0);
            let u = |n: i32| unit(n, 11, seed);
            let (long, short) = (w.max(h), w.min(h));
            if long > big || (long > 15 && short > 9 && u(1) < 0.6) {
                let across_x = if (w - h).abs() < 6 { u(2) < 0.5 } else { w > h };
                let start = if across_x { x0 } else { y0 };
                let mut at = start + (((0.3 + 0.4 * u(3)) * long as f32) as i32 / 2 * 2).max(5);
                // (Never along the edge of a tile: a grid of them would show.)
                if at.rem_euclid(32) == 0 {
                    at += if u(4) < 0.5 { -4 } else { 4 };
                }
                let (a, b) = if across_x { ([x0, y0, at, y1], [at, y0, x1, y1]) } else { ([x0, y0, x1, at], [x0, at, x1, y1]) };
                left.push((a, super::super::super::noise::hash(1, 5, seed)));
                left.push((b, super::super::super::noise::hash(2, 5, seed)));
            } else {
                self.plate([x0, y0, x1, y1], seed, true);
            }
        }
    }

    /// One plate: its seam along its west and north sides, and what is on it, if it is `busy` and large enough.
    pub fn plate(&mut self, r: [i32; 4], seed: u32, busy: bool) {
        let [x0, y0, x1, y1] = r;
        let (w, h) = (x1 - x0, y1 - y0);
        let u = |n: i32| unit(n, 13, seed);
        let paint = scale(self.plates[(u(1) * 4.99) as usize], 0.82 + 0.34 * u(2));
        let lift = [0.0, 0.0, 0.8, -0.8, 1.4][(u(3) * 4.99) as usize];
        let dark = self.steel.dark;
        self.each(r, |x, y, p| {
            let (dx, dy) = (x - x0 as f32, y - y0 as f32);
            let e = dx.min(dy).min(x1 as f32 - x + 1.0).min(y1 as f32 - y + 1.0);
            *p = if dx < 1.0 || dy < 1.0 { Px { high: -2.0, paint: dark, glow: 0.0 } } else { Px { high: lift - if e < 2.0 { 0.45 } else { 0.0 }, paint, glow: 0.0 } };
        });
        if w < 12 || h < 12 || !busy {
            return;
        }
        let inner = [x0 + 4, y0 + 4, x1 - 3, y1 - 3];
        let wide = w >= h;
        match u(4) {
            v if v < 0.13 => {
                // Tread: bars at right angles by turns.
                self.each(inner, |x, y, p| {
                    let (a, b) = (x as i32 + y as i32, x as i32 - y as i32);
                    let turn = (x as i32 / 4 + y as i32 / 4) % 2 == 0;
                    if (if turn { a } else { b }).rem_euclid(4) < 1 {
                        p.high += 1.0;
                    }
                });
            }
            v if v < 0.28 => {
                // Slats.
                self.each(inner, |x, y, p| {
                    let k = (if wide { x - x0 as f32 } else { y - y0 as f32 }) as i32 % 4;
                    p.high = lift + [0.6, -0.6, -2.2, -2.8][k as usize];
                    if k >= 2 {
                        p.paint = scale(dark, 1.2);
                    }
                });
            }
            v if v < 0.42 => {
                // A panel let in.
                let deep = if u(5) < 0.5 { -1.8 } else { 1.8 };
                let tone = scale(self.plates[(u(6) * 4.99) as usize], 0.8 + 0.3 * u(7));
                self.each(inner, |x, y, p| {
                    let e = (x - inner[0] as f32).min(y - inner[1] as f32).min(inner[2] as f32 - x).min(inner[3] as f32 - y);
                    p.high = lift + deep * (e / 1.5).min(1.0);
                    p.paint = tone;
                });
            }
            v if v < 0.49 => {
                // Corrugated.
                self.each(inner, |x, y, p| {
                    let s = if wide { x - x0 as f32 } else { y - y0 as f32 };
                    p.high = lift + 1.8 * (s * std::f32::consts::PI / 5.0).sin().abs() - 0.6;
                });
            }
            v if v < 0.64 => {
                // Small housings side by side.
                for n in 0..(2 + (u(8) * 3.0) as i32) {
                    let v = |k: i32| unit(k, n + 40, seed);
                    let (bw, bh) = (4 + (v(1) * 9.0) as i32, 4 + (v(2) * 9.0) as i32);
                    let (bx, by) = (inner[0] + (v(3) * (inner[2] - inner[0] - bw).max(1) as f32) as i32, inner[1] + (v(4) * (inner[3] - inner[1] - bh).max(1) as f32) as i32);
                    if bx + bw <= inner[2] && by + bh <= inner[3] {
                        let c = scale(self.plates[(v(5) * 4.99) as usize], 0.85 + 0.4 * v(6));
                        self.block([bx, by, bx + bw, by + bh], lift, 1.5 + 2.5 * v(7), 1.0, c);
                    }
                }
            }
            v if v < 0.70 => {
                // Holes, rows of them.
                self.each(inner, |x, y, p| {
                    if x as i32 % 4 < 2 && y as i32 % 4 < 2 {
                        p.high = lift - 2.0;
                        p.paint = dark;
                    }
                });
            }
            v if v < 0.77 && w > 17 && h > 17 => {
                let (cx, cy) = ((x0 + x1) as f32 / 2.0 + 0.5, (y0 + y1) as f32 / 2.0 + 0.5);
                self.cap(cx, cy, (w.min(h) / 2 - 4).min(12) as f32, lift);
            }
            _ => self.rivets(r, lift, seed),
        }
    }

    /// Rivets along a plate's edges.
    pub fn rivets(&mut self, [x0, y0, x1, y1]: [i32; 4], on: f32, seed: u32) {
        let step = 6 + (unit(3, 17, seed) * 5.0) as i32;
        let bare = self.steel.bare;
        self.each([x0 + 3, y0 + 3, x1 - 2, y1 - 2], |x, y, p| {
            let (dx, dy) = (x as i32 - x0, y as i32 - y0);
            let along = |at: i32, from: i32, to: i32| (at == 3 || at == to - from - 3).then_some(());
            if (along(dx, x0, x1).is_some() && (dy - 3) % step == 0) || (along(dy, y0, y1).is_some() && (dx - 3) % step == 0) {
                p.high = on + 1.4;
                p.paint = mix(p.paint, bare, 0.6);
            }
        });
    }

    /// A box standing `high` over `on`, its edges sloped over `bevel` pixels.
    pub fn block(&mut self, r: [i32; 4], on: f32, high: f32, bevel: f32, paint: Rgb) {
        self.each(r, |x, y, p| {
            let e = (x - r[0] as f32).min(y - r[1] as f32).min(r[2] as f32 - x).min(r[3] as f32 - y);
            *p = Px { high: on + high * ((e + 0.5) / bevel).min(1.0), paint, glow: 0.0 };
        });
    }

    /// A round cap, a groove in it and a bar across.
    pub fn cap(&mut self, cx: f32, cy: f32, r: f32, on: f32) {
        let (light, dark) = (scale(self.plates[3], 1.12), self.steel.dark);
        self.disc(cx, cy, r, |d, a, p| {
            let edge = ((r - d) / 1.5).min(1.0);
            p.high = on + 2.4 * edge;
            p.paint = light;
            if (d - r * 0.62).abs() < 0.8 {
                p.high -= 1.8;
                p.paint = mix(light, dark, 0.7);
            } else if d < r * 0.5 && (d * (a - 0.7).sin()).abs() < 1.3 {
                p.high += 1.4;
            }
        });
    }

    /// Draws a disc, each pixel told how far from its middle it is and at what angle.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, mut f: impl FnMut(f32, f32, &mut Px)) {
        let b = [(cx - r).floor() as i32, (cy - r).floor() as i32, (cx + r).ceil() as i32 + 1, (cy + r).ceil() as i32 + 1];
        self.each(b, |x, y, p| {
            let (dx, dy) = (x - cx, y - cy);
            let d = dx.hypot(dy);
            if d < r {
                f(d, dy.atan2(dx), p);
            }
        });
    }

    /// A pipe along `path`, `off` to one side of it, its middle `on` high, strapped down every so often.
    pub fn pipe(&mut self, path: Path, off: f32, r: f32, on: f32, paint: Rgb, straps: f32) {
        self.each(self.whole(), |x, y, p| {
            let Some((d, s)) = path.at(x, y) else { return };
            let d = d - off;
            if d.abs() >= r + 1.0 {
                return;
            }
            let strap = straps > 0.0 && s.rem_euclid(straps) < 3.0;
            let r = if strap { r + 1.0 } else { r };
            if d.abs() < r {
                let h = on + (r * r - d * d).sqrt();
                if h > p.high {
                    *p = Px { high: h, paint: if strap { scale(paint, 0.7) } else { paint }, glow: 0.0 };
                }
            }
        });
    }

    /// A lamp in a dark socket.
    pub fn lamp(&mut self, cx: f32, cy: f32, r: f32) {
        let (lamp, dark) = (self.steel.lamp, self.steel.dark);
        self.disc(cx, cy, r + 1.6, |d, _, p| {
            if d < r {
                (p.paint, p.glow) = (lamp, 1.0);
            } else {
                p.paint = dark;
            }
        });
    }

    /// Paint over what is there where `is` says, worn off here and there.
    pub fn mark(&mut self, r: [i32; 4], colour: Rgb, seed: u32, is: impl Fn(f32, f32) -> bool) {
        self.each(r, |x, y, p| {
            if p.high > -1.6 && is(x, y) {
                let worn = smoothstep(0.62, 0.78, value(x / 5.0, y / 5.0, seed) * 0.6 + value(x / 1.6, y / 1.6, seed ^ 1) * 0.4);
                p.paint = mix(p.paint, colour, 0.86 * (1.0 - worn));
            }
        });
    }

    /// Yellow and black stripes on the slant.
    pub fn stripes(&mut self, r: [i32; 4], seed: u32, is: impl Fn(f32, f32) -> bool) {
        let (yellow, black) = (self.steel.stripe, scale(self.steel.dark, 1.3));
        self.mark(r, black, seed, |x, y| is(x, y) && (x + y).rem_euclid(16.0) >= 8.0);
        self.mark(r, yellow, seed, |x, y| is(x, y) && (x + y).rem_euclid(16.0) < 8.0);
    }

    /// The sheet as seen, row by row, its margin left out; along its edges as every sheet of these plates is.
    pub fn lit(&self, seed: u32) -> Vec<Rgb> {
        let s = self.steel;
        let high: Vec<f32> = self.px.iter().map(|p| p.high).collect();
        let glow: Vec<f32> = self.px.iter().map(|p| p.glow).collect();
        let (near, wide, halo) = (self.blurred(&high, 2), self.blurred(&high, 6), self.blurred(&self.blurred(&glow, 3), 3));
        let row = (self.w + 2 * MARGIN) as usize;
        let across = SUN[0].hypot(SUN[1]);
        let (sx, sy, climb) = (SUN[0] / across, SUN[1] / across, SUN[2] / across);
        let mut out = Vec::with_capacity((self.w * self.h) as usize);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = self.index(x, y);
                let (h, p) = (high[i], &self.px[i]);
                let (gx, gy) = ((high[i + 1] - high[i - 1]) * 0.5, (high[i + row] - high[i - row]) * 0.5);
                let mut light = ((-gx * SUN[0] - gy * SUN[1] + SUN[2]) / (gx * gx + gy * gy + 1.0).sqrt() / SUN[2]).clamp(0.22, 1.55);
                // The shade of what stands to the north-west.
                let mut shade = 0.0f32;
                for k in 1..=14 {
                    let k = k as f32;
                    let j = self.index((x as f32 + sx * k).round() as i32, (y as f32 + sy * k).round() as i32);
                    shade = shade.max(smoothstep(0.0, 1.5, high[j] - h - climb * k + 0.4));
                }
                light *= 1.0 - 0.5 * shade;
                light *= 1.0 - (0.085 * (near[i] - h) + 0.045 * (wide[i] - h)).clamp(0.0, 0.5);
                // Worn bright on its edges, grimy in its corners.
                let (fx, fy) = (x as f32, y as f32);
                let inside = (fx.min(fy).min((self.w - 1 - x) as f32).min((self.h - 1 - y) as f32) / 12.0).min(1.0);
                let (white, soft) = (unit(x, y, seed ^ 0x51), value(fx / 1.8, fy / 1.8, seed ^ 0x52));
                let mut c = mix(p.paint, s.bare, 0.42 * smoothstep(0.3, 1.3, h - near[i]) * (0.4 + 0.6 * soft));
                c = mix(c, s.grime, s.grimy * smoothstep(0.2, 2.2, near[i] - h) * 0.6);
                let stain = fbm(fx / 23.0, fy / 23.0, seed ^ 0x53, 3);
                c = scale(c, 1.0 + 0.16 * stain * inside);
                // Rust, in blots, and running along the seams.
                let blot = fbm(fx / 15.0, fy / 15.0, seed ^ 0x54, 3) * 0.5 + 0.5 + 0.10 * smoothstep(0.3, 1.6, near[i] - h);
                let rust = smoothstep(0.70 - 0.16 * s.rusty, 0.80 - 0.10 * s.rusty, blot + 0.12 * (soft - 0.5)) * s.rusty.min(1.0) * inside;
                c = mix(c, scale(s.rust, 0.75 + 0.5 * soft), 0.8 * rust * (1.0 - p.glow));
                c = scale(c, light * (1.0 + 0.17 * (white - 0.5) + 0.12 * (soft - 0.5)));
                let c = [0, 1, 2].map(|k| lerp(c[k], p.paint[k], p.glow) + s.lamp[k] * 0.55 * halo[i] * (1.0 - p.glow));
                out.push(c.map(|v| v.clamp(0.0, 1.0)));
            }
        }
        out
    }

    /// `f` (a value a pixel, the margin too) averaged over the `r` pixels to every side.
    fn blurred(&self, f: &[f32], r: i32) -> Vec<f32> {
        let (w, h) = (self.w + 2 * MARGIN, self.h + 2 * MARGIN);
        let mean = |f: &[f32], w: i32, h: i32, at: &dyn Fn(i32, i32) -> usize| -> Vec<f32> {
            let mut out = vec![0.0; f.len()];
            for b in 0..h {
                for a in 0..w {
                    let (lo, hi) = ((a - r).max(0), (a + r).min(w - 1));
                    out[at(a, b)] = (lo..=hi).map(|k| f[at(k, b)]).sum::<f32>() / (hi - lo + 1) as f32;
                }
            }
            out
        };
        let rows = mean(f, w, h, &|x, y| (y * w + x) as usize);
        mean(&rows, h, w, &|y, x| (y * w + x) as usize)
    }
}
