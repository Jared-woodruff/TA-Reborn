//! Deterministic noise for the map generator: gradient noise, its fractal sums, ridges, and a
//! hash for per-cell choices. Pure functions of their inputs and seed, so a map comes out the
//! same on every computer.

/// A well-mixed 32-bit hash of a lattice point and a seed.
#[inline]
pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// A hash as a number in [0, 1).
#[inline]
pub fn unit(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / (1u32 << 24) as f32
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn grad(h: u32, dx: f32, dy: f32) -> f32 {
    // Eight directions.
    match h & 7 {
        0 => dx + dy,
        1 => dx - dy,
        2 => -dx + dy,
        3 => -dx - dy,
        4 => dx * 1.414,
        5 => -dx * 1.414,
        6 => dy * 1.414,
        _ => -dy * 1.414,
    }
}

/// Gradient noise, about -1 to 1, with features a unit apart.
#[inline]
pub fn perlin(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (u, v) = (fade(fx), fade(fy));
    let n00 = grad(hash(ix, iy, seed), fx, fy);
    let n10 = grad(hash(ix + 1, iy, seed), fx - 1.0, fy);
    let n01 = grad(hash(ix, iy + 1, seed), fx, fy - 1.0);
    let n11 = grad(hash(ix + 1, iy + 1, seed), fx - 1.0, fy - 1.0);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    (a + (b - a) * v) * 0.72
}

/// [`perlin`] that repeats every `n` units each way.
#[inline]
pub fn ring(x: f32, y: f32, n: i32, seed: u32) -> f32 {
    ring2(x, y, (n, n), seed)
}

/// The same, repeating every `n.0` across and every `n.1` down.
pub fn ring2(x: f32, y: f32, n: (i32, i32), seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let at = |a: i32, b: i32| hash(a.rem_euclid(n.0), b.rem_euclid(n.1), seed);
    let (u, v) = (fade(fx), fade(fy));
    let n00 = grad(at(ix, iy), fx, fy);
    let n10 = grad(at(ix + 1, iy), fx - 1.0, fy);
    let n01 = grad(at(ix, iy + 1), fx, fy - 1.0);
    let n11 = grad(at(ix + 1, iy + 1), fx - 1.0, fy - 1.0);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    (a + (b - a) * v) * 0.72
}

/// Gradient noise on a grid turned by 27 degrees, some 2.24 cells to a unit, that repeats every `n` units across and
/// down: its features stand in no rows along the axes.
pub fn turned(x: f32, y: f32, n: Option<i32>, seed: u32) -> f32 {
    let (a, b) = (2.0 * x + y, x - 2.0 * y);
    let (a0, b0) = (a.floor(), b.floor());
    let (fa, fb) = (a - a0, b - b0);
    let (ia, ib) = (a0 as i32, b0 as i32);
    let at = |i: i32, j: i32| match n {
        // (`n` units across are 2n and n cells, `n` down n and -2n: what lies those apart is one and the same.)
        Some(n) => {
            let (s, t) = ((2 * i + j).div_euclid(5 * n), (i - 2 * j).div_euclid(5 * n));
            hash(i - 2 * n * s - n * t, j - n * s + 2 * n * t, seed)
        }
        None => hash(i, j, seed),
    };
    let (u, v) = (fade(fa), fade(fb));
    let n00 = grad(at(ia, ib), fa, fb);
    let n10 = grad(at(ia + 1, ib), fa - 1.0, fb);
    let n01 = grad(at(ia, ib + 1), fa, fb - 1.0);
    let n11 = grad(at(ia + 1, ib + 1), fa - 1.0, fb - 1.0);
    let top = n00 + (n10 - n00) * u;
    let foot = n01 + (n11 - n01) * u;
    (top + (foot - top) * v) * 0.72
}

/// Smooth value noise in [0, 1].
#[inline]
pub fn value(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = unit(ix, iy, seed) + (unit(ix + 1, iy, seed) - unit(ix, iy, seed)) * u;
    let b = unit(ix, iy + 1, seed) + (unit(ix + 1, iy + 1, seed) - unit(ix, iy + 1, seed)) * u;
    a + (b - a) * v
}

/// Fractal sum of [`perlin`]: `octaves` layers, each twice as fine and half as strong. About
/// -1 to 1.
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        // (Each octave turned a little, so their grids never line up.)
        let (c, s) = ROT[o as usize % ROT.len()];
        let (rx, ry) = (x * c - y * s, x * s + y * c);
        sum += perlin(rx * freq, ry * freq, seed.wrapping_add(o * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm * 1.6
}

const ROT: [(f32, f32); 6] = [(1.0, 0.0), (0.866, 0.5), (0.5, 0.866), (0.0, 1.0), (-0.5, 0.866), (-0.866, 0.5)];

/// Ridges: sharp crests where [`perlin`] crosses zero, 0 to 1.
pub fn ridged(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm, mut weight) = (0.0, 1.0, 1.0, 0.0, 1.0f32);
    for o in 0..octaves {
        let (c, s) = ROT[o as usize % ROT.len()];
        let (rx, ry) = (x * c - y * s, x * s + y * c);
        let n = 1.0 - perlin(rx * freq, ry * freq, seed.wrapping_add(o * 7919)).abs() * 1.3;
        let n = n.clamp(0.0, 1.0).powi(2) * weight;
        weight = (n * 1.5).clamp(0.0, 1.0);
        sum += n * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.1;
    }
    sum / norm
}

/// Cellular noise: points scattered one to a unit cell (jittered by `jitter`, 0 to 1), and at
/// (x, y) the distances to the nearest (`f1`) and second nearest (`f2`) and the nearest one's
/// hash (a value per cell, for colouring each its own). `f2 - f1` is small along the edges
/// between cells: cracks, seams, the joints between slabs and stones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub f1: f32,
    pub f2: f32,
    pub id: u32,
    /// The nearest point's offset from (x, y).
    pub dx: f32,
    pub dy: f32,
}

#[allow(dead_code)]
pub fn worley(x: f32, y: f32, seed: u32, jitter: f32) -> Cell {
    cells(x, y, jitter, |a, b| hash(a, b, seed))
}

/// The same, repeating every `n` either way.
pub fn ring_worley(x: f32, y: f32, n: i32, seed: u32, jitter: f32) -> Cell {
    cells(x, y, jitter, |a, b| hash(a.rem_euclid(n), b.rem_euclid(n), seed))
}

#[inline]
fn cells(x: f32, y: f32, jitter: f32, number: impl Fn(i32, i32) -> u32) -> Cell {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mut best = Cell { f1: f32::MAX, f2: f32::MAX, id: 0, dx: 0.0, dy: 0.0 };
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (cx, cy) = (ix + ox, iy + oy);
            let h = number(cx, cy);
            let px = cx as f32 + 0.5 + (((h & 0xFFFF) as f32 / 65535.0) - 0.5) * jitter;
            let py = cy as f32 + 0.5 + (((h >> 16) as f32 / 65535.0) - 0.5) * jitter;
            let (dx, dy) = (px - x, py - y);
            let d = (dx * dx + dy * dy).sqrt();
            if d < best.f1 {
                best.f2 = best.f1;
                best = Cell { f1: d, f2: best.f2, id: h, dx, dy };
            } else if d < best.f2 {
                best.f2 = d;
            }
        }
    }
    best
}

#[inline]
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_on_a_turned_grid_comes_round_every_so_many_units() {
        for n in 1..=8 {
            for k in 0..200 {
                let (x, y) = (k as f32 * 0.37 - 20.0, k as f32 * 0.21 + 3.0);
                let here = turned(x, y, Some(n), 7);
                for (across, down) in [(1, 0), (0, 1), (-3, 2)] {
                    let there = turned(x + (across * n) as f32, y + (down * n) as f32, Some(n), 7);
                    assert!((here - there).abs() < 2e-3, "{n}: {here} at {x}, {y}, {there} {across} rounds across and {down} down");
                }
                assert!(here.abs() <= 1.0);
            }
        }
        // (Not one and the same thing five times over within a round.)
        let row: Vec<f32> = (0..64).map(|k| turned(k as f32 * 0.05 + 0.3, 0.4, Some(3), 7)).collect();
        let (low, high) = row.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(high - low > 0.3, "{low} to {high}");
    }

    #[test]
    fn noise_is_bounded_and_repeatable() {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..20_000 {
            let (x, y) = (i as f32 * 0.137, (i % 97) as f32 * 0.311);
            let n = perlin(x, y, 7);
            assert_eq!(n, perlin(x, y, 7));
            lo = lo.min(n);
            hi = hi.max(n);
            let r = ridged(x, y, 3, 4);
            assert!((0.0..=1.0).contains(&r));
            let v = value(x, y, 9);
            assert!((0.0..=1.0).contains(&v));
            let c = worley(x, y, 5, 0.9);
            assert!(c.f1 <= c.f2 && c.f1 < 1.2 && c == worley(x, y, 5, 0.9));
        }
        assert!(lo > -1.2 && hi < 1.2 && hi - lo > 1.0, "{lo} {hi}");
    }
}
