//! The ground's surface in full detail and the light on it. The map's own heights lie 16 pixels apart; between
//! them the painter raises what they cannot hold: crags split into blocks, faces fluted by the water running
//! down them, ledges, rubble. That surface is what TA's camera sees and what the painting's sun lights, as TA's
//! artists rendered their land; level ground stays level, and shows nothing but its grain.

use super::super::noise::{hash, lerp, perlin, ridged, smoothstep, unit, value, worley};
use super::share::{Plan, Shared};
use super::{Art, Place};

/// Where the painting's sun stands: east, south and up. In the west, a little to the south, about 45 degrees
/// high, as in TA's own paintings (measured on its maps' slopes by the way they face).
pub const SUN: [f32; 3] = [-0.72, 0.10, 0.69];

/// The light in the shade: of level ground's.
pub const SHADE: f32 = 0.44;

/// How far the relief casts its shadows, pixels.
const REACH: usize = 26;

/// How a world's rock is built.
#[derive(Clone, Debug)]
pub struct Build {
    /// The biggest blocks' size (pixels) and how high the relief stands (of a block's size).
    pub block: f32,
    pub high: f32,
    /// How deeply its faces are fluted, down the slope (pixels).
    pub flutes: f32,
    /// How high broken ground stands (turf in tussocks, rubble under snow), and how high the knobs of rock coming
    /// through where it is stony (pixels).
    pub tufts: f32,
    pub knobs: f32,
    /// Level steps cut into the slopes: how far apart (height units; 0 none) and how sharp (0..1).
    pub step: f32,
    pub sharp: f32,
    /// How steep the surface must be for the first of the rock to show, and for all of it (rise a pixel).
    pub from: f32,
    pub full: f32,
    /// How steep the land must be for its surface to turn to crags, and to be nothing else (rise a pixel).
    pub crags: (f32, f32),
    /// How round its blocks are: 0 broken stone, 1 boulders.
    pub round: f32,
    /// It cooled from a melt: pillows in place of blocks.
    pub crust: Option<Crust>,
    /// How much of the plains is broken ground and outcrops (1 as on a green world, 0 none).
    pub patches: f32,
    /// The dents of even ground: how far apart (pixels) and how deep.
    pub dents: (f32, f32),
    /// The ripples of sand and snow: how many over a tile, and how high (pixels).
    pub ripples: (i32, f32),
}

/// Rock that cooled from a melt.
#[derive(Clone, Copy, Debug)]
pub struct Crust {
    /// The biggest pillows' size (pixels).
    pub pillow: f32,
    /// Its wrinkles, round the slopes: how far apart (height units) and how deep (pixels).
    pub wrinkles: (f32, f32),
    /// How far from the melt's shore the crust is torn (pixels), and how deep (height units).
    pub torn: (f32, f32),
}

impl Default for Build {
    fn default() -> Build {
        Build { block: 40.0, high: 0.62, flutes: 1.7, tufts: 3.4, knobs: 5.0, step: 0.0, sharp: 0.0, from: 0.52, full: 0.98, crags: (0.32, 0.90), round: 0.0, crust: None, patches: 1.0, dents: (4.0, 0.0), ripples: (5, 1.2) }
    }
}

/// A stretch of the ground's surface, a pixel of ground a cell, over the whole height of the map.
pub struct Strip {
    /// The first column (a pixel of ground; may lie beyond the map's edge).
    pub x0: i64,
    pub w: usize,
    pub h: usize,
    /// What the detail adds to the map's own surface.
    pub detail: Vec<f32>,
    /// The light: 1 on level ground; and what the land's own lean alone would make it.
    pub light: Vec<f32>,
    pub base: Vec<f32>,
    /// How steep the surface is in detail (rise a pixel), and how deep it lies under what is round it.
    pub steep: Vec<f32>,
    pub deep: Vec<f32>,
}

impl Strip {
    /// Value `f` at ground pixel (x, z), interpolated down the columns.
    #[inline]
    pub fn at(&self, f: &[f32], x: i64, z: f32) -> f32 {
        let c = (x - self.x0) as usize;
        let v = (z - 0.5).clamp(0.0, (self.h - 1) as f32);
        let r = v as usize;
        let t = v - r as f32;
        let a = f[r * self.w + c];
        a + (f[(r + 1).min(self.h - 1) * self.w + c] - a) * t
    }
}

/// The weights of three neighbours, and of their slopes, for a smooth surface through heights a cell apart.
#[inline]
fn spline(u: f32) -> (i64, [f32; 3], [f32; 3]) {
    let i = u.round();
    let t = u - i;
    (i as i64, [0.5 * (0.5 - t) * (0.5 - t), 0.75 - t * t, 0.5 * (0.5 + t) * (0.5 + t)], [t - 0.5, -2.0 * t, t + 0.5])
}

/// The light on ground that leans `g` (rise a pixel, east and south), nothing in its way: 1 on level ground.
pub fn sunlight(g: [f32; 2]) -> f32 {
    let n = 1.0 / (1.0 + g[0] * g[0] + g[1] * g[1]).sqrt();
    let sun = ((-g[0] * SUN[0] - g[1] * SUN[1] + SUN[2]) * n / SUN[2]).max(0.0);
    let l = SHADE * sky(g[0], n) + (1.0 - SHADE) * sun;
    if l > 1.0 { 1.0 + (l - 1.0) * 0.6 } else { l }
}

/// The light from the sky and a little from the east: it tells the forms in the shade.
#[inline]
fn sky(gx: f32, n: f32) -> f32 {
    0.62 + 0.38 * n + 0.30 * (gx * n).clamp(-0.6, 0.0).abs()
}

/// The lean of the land at pixel (x, z) (rise a pixel, east and south), smooth between its heights.
pub fn lean(height: &super::Field, x: f32, z: f32) -> [f32; 2] {
    let ((ix, wx, dx), (iz, wz, dz)) = (spline(x / 16.0), spline(z / 16.0));
    let (mut gx, mut gz) = (0.0, 0.0);
    for b in 0..3 {
        let r = [height.get(ix - 1, iz + b as i64 - 1), height.get(ix, iz + b as i64 - 1), height.get(ix + 1, iz + b as i64 - 1)];
        gz += (r[0] * wx[0] + r[1] * wx[1] + r[2] * wx[2]) * dz[b];
        gx += (r[0] * dx[0] + r[1] * dx[1] + r[2] * dx[2]) * wz[b];
    }
    [gx / 16.0, gz / 16.0]
}

/// The surface of shared tile `t`: level but for its own tussocks. (Beyond its edges, as its neighbours are there.)
pub fn tile(art: &Art, t: &Shared) -> Strip {
    let margin = REACH + 6;
    let w = 32 + 2 * margin;
    let first = -(margin as i64);
    let top: Vec<f32> = (0..w * w)
        .map(|i| {
            let (u, v) = ((first + (i % w) as i64) as f32 + 0.5, (first + (i / w) as i64) as f32 + 0.5);
            let (cu, cv) = t.bent(u.clamp(0.0, 32.0), v.clamp(0.0, 32.0));
            // (Nothing stands on water.)
            let dry = smoothstep(0.0, -4.0, t.at(&t.depth, cu, cv));
            ground(&art.world.build, &t.place(u, v, art.seed), t.at(&t.broken, cu, cv), [t.at(&t.ripples, cu, cv), t.at(&t.dents, cu, cv)]) * dry
        })
        .collect();
    lit(first, w, w, margin, top.clone(), top, vec![1.0; w * w])
}

/// The surface of columns `x0..x0 + width` (pixels) and what they need either side.
pub fn strip(art: &Art, plan: Option<&Plan>, x0: usize, width: usize) -> Strip {
    let margin = REACH + 6;
    let (first, w, h) = (x0 as i64 - margin as i64, width + 2 * margin, art.land.h * 16);
    let height = &art.land.height;
    let across: Vec<(i64, [f32; 3], [f32; 3])> = (0..w).map(|i| spline((first + i as i64) as f32 / 16.0 + 0.03125)).collect();
    let mut top = vec![0.0f32; w * h];
    let mut detail = vec![0.0f32; w * h];
    let mut base = vec![1.0f32; w * h];
    for z in 0..h {
        let (iz, wz, dz) = spline((z as f32 + 0.5) / 16.0);
        for i in 0..w {
            let (ix, wx, dx) = across[i];
            let (mut v, mut gx, mut gz) = (0.0, 0.0, 0.0);
            for b in 0..3 {
                let (h0, h1, h2) = (height.get(ix - 1, iz + b as i64 - 1), height.get(ix, iz + b as i64 - 1), height.get(ix + 1, iz + b as i64 - 1));
                let r = h0 * wx[0] + h1 * wx[1] + h2 * wx[2];
                v += r * wz[b];
                gz += r * dz[b];
                gx += (h0 * dx[0] + h1 * dx[1] + h2 * dx[2]) * wz[b];
            }
            let (x, zf) = ((first + i as i64) as f32 + 0.5, z as f32 + 0.5);
            let (mut rough, mut broken, mut feel) = (art.rough_at(x, zf), art.broken_at(x, zf), art.feel_at(x, zf));
            let mut place = Place::own(x, zf, art.seed);
            if let Some(plan) = plan {
                // (Where the tile meets shared ones, as theirs.)
                let at = plan.meet(x, zf - v / 2.0);
                if at.w > 0.0 {
                    rough *= 1.0 - at.w;
                    broken = lerp(broken, at.broken, at.w);
                    feel = [lerp(feel[0], at.feel[0], at.w), lerp(feel[1], at.feel[1], at.w)];
                    place = Place { u: at.u, v: at.v, w: at.w, corner: at.corner, side: at.side, s: at.s, ..place };
                }
            }
            let g = [gx / 16.0, gz / 16.0];
            let d = relief(art, (x, zf, v), g, (rough, broken, feel), &place);
            detail[z * w + i] = d;
            top[z * w + i] = v + d;
            base[z * w + i] = sunlight(g);
        }
    }
    lit(first, w, h, margin, top, detail, base)
}

/// What the ground's own relief adds to its height `v` at pixel (x, z), where it leans by `g`, is so rough and broken and
/// has that much of its ripples and dents.
#[inline]
fn relief(art: &Art, (x, z, v): (f32, f32, f32), g: [f32; 2], (rough, broken, feel): (f32, f32, [f32; 2]), place: &Place) -> f32 {
    let b = &art.world.build;
    let mut d = ground(b, place, broken, feel) * (1.0 - 0.6 * rough);
    if rough > 0.004 {
        d += match &b.crust {
            Some(c) => heaped(c, x, z, v, g, rough, art.seed),
            None => raise(b, x, z, v, g, rough, art.seed),
        };
    }
    if let Some((c, shore)) = b.crust.as_ref().zip(art.shore.as_ref()) {
        let t = shore.sample(x / 16.0, z / 16.0) * 16.0;
        if t < c.torn.0 * 1.5 && t > -48.0 {
            d -= torn(x, z, t, lean(shore, x, z), c.torn, art.seed);
        }
    }
    d
}

/// The same in a tile of the map's own, away from the shared ones.
pub fn raised(art: &Art, x: f32, z: f32, v: f32) -> f32 {
    relief(art, (x, z, v), lean(&art.land.height, x, z), (art.rough_at(x, z), art.broken_at(x, z), art.feel_at(x, z)), &Place::own(x, z, art.seed))
}

/// The light on a surface `top` (heights, `w` by `h` pixels), but for its `margin` left and right.
fn lit(first: i64, w: usize, h: usize, margin: usize, top: Vec<f32>, detail: Vec<f32>, base: Vec<f32>) -> Strip {
    // Round each place: the surface smoothed over a few pixels, to tell hollows from crests.
    let soft = blur(&top, w, h, 4);
    let mut light = vec![1.0f32; w * h];
    let mut steep = vec![0.0f32; w * h];
    let mut deep = vec![0.0f32; w * h];
    let run = (SUN[0] * SUN[0] + SUN[1] * SUN[1]).sqrt();
    let rise = SUN[2] / run;
    let toward = [SUN[0] / run, SUN[1] / run];
    for z in 0..h {
        let (up, down) = (z.saturating_sub(1), (z + 1).min(h - 1));
        let (up2, down2) = (z.saturating_sub(2), (z + 2).min(h - 1));
        for i in margin - 2..w - margin + 2 {
            let k = z * w + i;
            let gx = (top[k + 1] - top[k - 1]) * 0.5;
            let gz = (top[down * w + i] - top[up * w + i]) * 0.5;
            let n = 1.0 / (1.0 + gx * gx + gz * gz).sqrt();
            let sun = ((-gx * SUN[0] - gz * SUN[1] + SUN[2]) * n / SUN[2]).max(0.0);
            // What stands between here and the sun.
            let mut shut = 0.0f32;
            if sun > 0.0 {
                for d in [1.5f32, 3.0, 5.0, 8.0, 12.0, 17.0, 23.0] {
                    let (sx, sz) = (i as f32 + toward[0] * d, z as f32 + toward[1] * d);
                    let (cx, tx) = (sx as usize, sx.fract());
                    let row = (sz.round() as usize).min(h - 1) * w;
                    let there = top[row + cx] + (top[row + cx + 1] - top[row + cx]) * tx;
                    let over = there - top[k] - rise * d;
                    shut = shut.max((over / (0.6 + 0.12 * d)).clamp(0.0, 1.0) * (1.0 - d / (REACH as f32 + 4.0)));
                }
            }
            let hollow = soft[k] - top[k];
            let open = (1.0 - 0.085 * hollow.max(0.0)).clamp(0.45, 1.0) + (0.03 * (-hollow).max(0.0)).min(0.1);
            let l = SHADE * open * sky(gx, n) + (1.0 - SHADE) * sun * (1.0 - shut) * lerp(1.0, open, 0.5);
            light[k] = if l > 1.0 { 1.0 + (l - 1.0) * 0.6 } else { l };
            let wide = ((top[k + 2] - top[k - 2]) * 0.25).hypot((top[down2 * w + i] - top[up2 * w + i]) * 0.25);
            steep[k] = wide;
            deep[k] = hollow;
        }
    }
    Strip { x0: first, w, h, detail, light, base, steep, deep }
}

/// A box blur of radius `r`, twice over.
fn blur(a: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let k = 1.0 / (2 * r + 1) as f32;
    let mut a = a.to_vec();
    for _ in 0..2 {
        let mut b = vec![0.0f32; w * h];
        for z in 0..h {
            let row = &a[z * w..(z + 1) * w];
            let mut sum: f32 = row[0] * r as f32 + row[..=r].iter().sum::<f32>();
            for x in 0..w {
                b[z * w + x] = sum * k;
                sum += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
            }
        }
        // (Down the columns, row by row.)
        let mut sum: Vec<f32> = (0..w).map(|x| b[x] * r as f32 + (0..=r).map(|z| b[z.min(h - 1) * w + x]).sum::<f32>()).collect();
        for z in 0..h {
            let (add, take) = ((z + r + 1).min(h - 1) * w, z.saturating_sub(r) * w);
            for x in 0..w {
                a[z * w + x] = sum[x] * k;
                sum[x] += b[add + x] - b[take + x];
            }
        }
    }
    a
}

/// One of the numbers 0..1 belonging to block `id`.
#[inline]
fn own(id: u32, n: u32) -> f32 {
    (hash(id as i32, n as i32, 0x51ab) >> 8) as f32 / (1u32 << 24) as f32
}

/// The relief of ground short of crags: its dents, and where it is `broken` up to 1 tussocks, up to 2 knobs of rock
/// coming through them as well, or `ripples` in their place.
fn ground(b: &Build, p: &Place, broken: f32, [ripples, dents]: [f32; 2]) -> f32 {
    let mut d = 0.0;
    if dents * b.dents.1 > 0.0 {
        d += (p.turned(b.dents.0, 0x58) + 0.5 * p.turned(b.dents.0 * 0.5, 0x59)) * b.dents.1 * dents;
    }
    if broken > 0.004 {
        if ripples < 0.996 {
            let mut r = tussocks(p) * b.tufts * broken.min(1.0);
            if b.crust.is_some() {
                r += lumps(p) * b.knobs * smoothstep(0.3, 1.6, broken);
            } else if broken > 1.0 {
                r += knobs(p) * b.knobs * (broken - 1.0).min(1.0);
            }
            d += r * (1.0 - ripples);
        }
        if ripples > 0.004 {
            let v = p.slant(b.ripples.0, 2, 0x5a) + 0.35 * p.noise(8.0, 0x5b);
            d += (0.7 - 2.2 * v.abs()).max(-0.6) * b.ripples.1 * ripples * broken.min(1.0);
        }
    }
    d
}

/// Lumps of lava: round on top, steep where they end, no two of a size.
fn lumps(p: &Place) -> f32 {
    let warped = Place { x: p.x + 3.0 * p.noise(10.67, 0x66), z: p.z + 3.0 * p.noise(10.67, 0x67), ..*p };
    let (a, b, c) = (warped.turned(14.3, 0x68), warped.turned(7.2, 0x69), warped.turned(4.8, 0x6a));
    let dome = |v: f32| v.max(0.0).sqrt();
    (1.3 * dome(a + 0.3 * b + 0.06)).max(0.95 * dome(b + 0.35 * c - 0.02)) + 0.25 * dome(c) - 0.55
}

/// Knobs of rock: level enough on top, steep at their sides, one on another.
fn knobs(p: &Place) -> f32 {
    let warped = Place { x: p.x + 3.0 * p.noise(10.67, 0x61), z: p.z + 3.0 * p.noise(10.67, 0x62), ..*p };
    let (a, b, c) = (warped.turned(14.3, 0x63), warped.turned(7.2, 0x64), warped.noise(4.0, 0x65));
    let v = a + 0.55 * b + 0.25 * c;
    let step = |x: f32| smoothstep(-0.07, 0.11, x);
    step(v - 0.02) + 0.8 * step(v - 0.36) - 0.5 * step(-0.34 - v) + 0.5 * b + 0.3 * c - 0.6
}

/// Broken ground, short of rock: tussocks and dimples from three to some fifteen pixels across, about -1 to 1.
fn tussocks(p: &Place) -> f32 {
    let warped = Place { x: p.x + 3.0 * p.noise(10.67, 0x51), z: p.z + 3.0 * p.noise(10.67, 0x52), ..*p };
    let ridge = |size: f32, which: u32| {
        let n = (1.0 - warped.turned(size, which).abs() * 1.3).clamp(0.0, 1.0);
        n * n
    };
    let (a, b, c) = (ridge(14.3, 0x53), ridge(7.2, 0x55), ridge(3.6, 0x56));
    ((a + b * 0.5 * (a * 1.5).min(1.0) + c * 0.25) / 1.75 - 0.38) * 1.5 + 0.28 * warped.noise(3.2, 0x54)
}

/// The highest of the pillows round (u, v), over the ground they lie on: cells a unit across with one in each, longer
/// down `down` than across, one over the other. (Less than nothing between them.)
fn pillows(u: f32, v: f32, down: f32, seed: u32) -> f32 {
    let (iu, iv) = (u.floor() as i32, v.floor() as i32);
    let mut top = -0.2f32;
    for b in -1..=1 {
        for a in -1..=1 {
            let (cu, cv) = (iu + a, iv + b);
            let id = |n: u32| unit(cu, cv, seed ^ (n * 0x1f35));
            let (du, dv) = (u - cu as f32 - 0.1 - 0.8 * id(1), v - cv as f32 - 0.1 - 0.8 * id(2));
            let r = 0.36 + 0.32 * id(3) * id(3).sqrt();
            let long = 1.0 + 0.55 * id(4);
            let (sin, cos) = (down + 1.6 * (id(5) - 0.5)).sin_cos();
            let d = ((du * cos + dv * sin) / long).hypot(dv * cos - du * sin) / r;
            if d < 1.0 {
                top = top.max(r * (1.0 - d * d).sqrt() * (0.74 + 0.55 * id(6)));
            }
        }
    }
    top
}

/// How far lava as it cooled raises the ground at (x, z), as [`raise`] does rock: its crust in wrinkles round the slope,
/// and pillows heaped on it, sunk in the ground where they lie thin, so that each is whole or not to be seen.
fn heaped(c: &Crust, x: f32, z: f32, h: f32, g: [f32; 2], rough: f32, seed: u32) -> f32 {
    let size = c.pillow;
    let lean = g[0].hypot(g[1]);
    // The wrinkles: a lip and a crease under it, as far apart down the slope as their heights are, broken off along it.
    let (apart, deep) = c.wrinkles;
    let v = (h + 6.0 * perlin(x / 47.0, z / 47.0, seed ^ 0x35) + 2.2 * perlin(x / 12.0, z / 12.0, seed ^ 0x36)) / apart;
    let off = (v - v.round()) * apart / lean.max(0.12);
    let here = smoothstep(-0.25, 0.25, perlin(x / 29.0, z / 29.0, seed ^ 0x37)) * smoothstep(0.08, 0.3, lean);
    let mut d = here * deep * (smoothstep(7.0, 1.5, off) * smoothstep(-0.5, 1.5, off) - 1.2 * smoothstep(2.2, 0.4, off.abs())) * smoothstep(0.0, 0.12, rough);
    // The pillows.
    let thick = smoothstep(0.10, 0.66, rough + 0.28 * perlin(x / (size * 2.4), z / (size * 2.4), seed ^ 0x38) + 0.16 * perlin(x / (size * 0.4), z / (size * 0.4), seed ^ 0x43));
    if thick > 0.0 {
        let down = g[1].atan2(g[0]);
        let (wx, wz) = (x + size * 0.07 * perlin(x / (size * 0.33), z / (size * 0.33), seed ^ 0x39), z + size * 0.07 * perlin(x / (size * 0.33), z / (size * 0.33), seed ^ 0x3a));
        let mut top = f32::MIN;
        for (k, (s, up)) in [(size, 0.0f32), (size * 0.58, 0.10), (size * 0.33, 0.12)].into_iter().enumerate() {
            top = top.max(s * pillows(wx / s, wz / s, down, seed ^ (0x21 + k as u32 * 211)) + up * size);
        }
        let sunk = (1.0 - thick) * size * 0.62;
        // (A crease round the foot of each.)
        let over = top - sunk;
        d = if over > 0.0 { d.max(over) } else { d - 1.6 * smoothstep(-2.4, 0.0, over) };
    }
    d
}

/// How deep the crust is torn at (x, z), `t` pixels from the shore of the melt (less than nothing in it), which lies
/// away from `up`: clefts that the melt fills as far as it comes, tongues of it, and that run on from their tips as
/// cracks, finer and finer; and shorter cracks along the shore.
fn torn(x: f32, z: f32, t: f32, up: [f32; 2], (reach, deep): (f32, f32), seed: u32) -> f32 {
    let n = up[0].hypot(up[1]).max(1e-4);
    let (ux, uz) = (up[0] / n, up[1] / n);
    let (wx, wz) = (x + 5.0 * perlin(x / 13.0, z / 13.0, seed ^ 0x3b), z + 5.0 * perlin(x / 13.0, z / 13.0, seed ^ 0x3c));
    // Noises drawn out away from the shore: the clefts run where one is nothing, great ones and between them fine ones.
    let drawn = |size: f32, step: f32, which: u32| {
        let mut sum = 0.0;
        for k in -4i32..=4 {
            let s = k as f32 * step;
            sum += value((wx + ux * s) / size, (wz + uz * s) / size, seed ^ which);
        }
        ((sum / 9.0 - 0.5) * 5.0).abs()
    };
    let far = (t / (reach * (0.45 + 0.9 * value(x / 37.0, z / 37.0, seed ^ 0x3e)))).clamp(0.0, 1.0);
    let cleft = |v: f32, wide: f32| smoothstep(wide, wide * 0.25, v);
    let mut d = lerp(deep, deep * 0.4, far) * cleft(drawn(19.0, 8.5, 0x3d), lerp(0.62, 0.045, far.powf(0.6))) * smoothstep(1.0, 0.85, far);
    d = d.max(deep * 0.5 * cleft(drawn(8.0, 5.0, 0x42), lerp(0.24, 0.05, (far * 1.7).min(1.0))) * smoothstep(0.62, 0.45, far));
    // Those along the shore.
    let w = (t + 11.0 * perlin(x / 31.0, z / 31.0, seed ^ 0x3f) + 4.0 * perlin(x / 9.0, z / 9.0, seed ^ 0x40)) / 21.0;
    let off = (w - w.round()).abs() * 21.0;
    let some = smoothstep(0.0, 0.25, perlin(x / 19.0, z / 19.0, seed ^ 0x41));
    d = d.max(deep * 0.4 * smoothstep(1.9, 0.4, off) * some * smoothstep(1.0, 0.7, far) * smoothstep(2.0, 8.0, t));
    d
}

/// How far the detail raises the ground at (x, z) (pixels), whose height is `h` and lean `g` (rise a pixel, east
/// and south), where it is `rough` (0..1).
fn raise(b: &Build, x: f32, z: f32, h: f32, g: [f32; 2], rough: f32, seed: u32) -> f32 {
    let size = b.block;
    // Masses and clefts: ridges, and blocks that lean each its own way, their joints wandering.
    let (wx, wz) = (x + size * 0.3 * perlin(x / (size * 0.8), z / (size * 0.8), seed ^ 0x11), z + size * 0.3 * perlin(x / (size * 0.8), z / (size * 0.8), seed ^ 0x12));
    let mut d = (ridged(wx / (size * 1.5), wz / (size * 1.5), seed ^ 0x13, 3) - 0.42) * size * 0.55;
    for (k, (s, amount, cleft)) in [(size, 0.5f32, 0.16f32), (size * 0.44, 0.42, 0.13), (size * 0.19, 0.4, 0.0)].into_iter().enumerate() {
        let c = worley(wx / s, wz / (s * 0.86), seed ^ (0x21 + k as u32 * 211), 0.95);
        let lean = (own(c.id, 1) - 0.5) * c.dx * 1.8 + (own(c.id, 2) - 0.5) * c.dy * 1.8;
        let dome = (1.0 - c.f1 * c.f1 * 1.7).max(0.0).sqrt() - 0.62;
        d += s * amount * lerp(lean + 0.4 * (own(c.id, 3) - 0.5), dome * 1.25, b.round);
        d -= s * cleft * smoothstep(0.14, 0.02, c.f2 - c.f1);
    }
    d *= b.high;
    let lean = g[0].hypot(g[1]);
    // Flutes: clefts running down the slope (a noise drawn out along it), broken off where the rock changes.
    if b.flutes > 0.0 && lean > 0.05 {
        let (ux, uz) = (g[0] / lean, g[1] / lean);
        let mut sum = 0.0;
        for k in -4i32..=4 {
            let t = k as f32 * 2.0;
            sum += value((x + ux * t) / 3.1, (z + uz * t) / 3.1, seed ^ 0x31);
        }
        let v = (sum / 9.0 - 0.5) * 4.4;
        let cleft = -smoothstep(0.35, 0.0, v.abs()) + 0.5 * v;
        let broken = value(h / 7.0 + 0.6 * perlin(x / 9.0, z / 9.0, seed ^ 0x33), x / 23.0, seed ^ 0x34) - 0.5;
        d += (cleft + 1.6 * broken) * b.flutes * smoothstep(0.2, 1.0, lean);
    }
    // Ledges: the slope cut into steps, level above, steep below.
    if b.step > 0.0 {
        let v = (h + d + 2.2 * perlin(x / 23.0, z / 23.0, seed ^ 0x32)) / b.step;
        let (f, t) = (v.floor(), v.fract());
        let stepped = (f + smoothstep(0.5 - 0.5 * (1.0 - b.sharp), 0.5 + 0.5 * (1.0 - b.sharp), t)) * b.step;
        d += (stepped - v * b.step) * smoothstep(0.2, 0.7, lean) * 0.9;
    }
    // (Out of the face it stands on: on a wall, the more upright the more.)
    d * rough * (1.0 + lean * lean).sqrt().min(3.2)
}
