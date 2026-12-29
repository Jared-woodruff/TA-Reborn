//! Pieces of land: heaps of lava made once and put down over and over, as TA's artists laid out theirs. Each is
//! painted once for all the places it stands ([`super::art::pieces`]) and costs a map no more tiles for a hundred of them
//! than for one, so that its picture may be as rich as it likes.
//!
//! For that every place must show the same picture, cut into the same tiles. TA's camera draws ground half its height
//! further up the picture, so a piece stands where its first row comes to lie on the edge of a tile, as nearly as the
//! cells allow (8 pixels, half a cell); and it lies on even ground, plain all round its own edge.

use super::field::Field;
use super::noise::{lerp, perlin, smoothstep, unit};
use super::terrain::Sym;

/// A piece of land, `w` by `h` cells (both even), nothing of it in the outer two.
#[derive(Clone, Debug)]
pub struct Piece {
    pub w: usize,
    pub h: usize,
    /// What it adds to the ground (height units), and how rough its surface is whatever its slopes (0..1).
    pub rise: Vec<f32>,
    pub rough: Vec<f32>,
}

/// Where one was put down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    pub piece: usize,
    /// Turned half round, on a symmetric map's second half.
    pub turned: bool,
    /// Its first cell.
    pub x: usize,
    pub z: usize,
    /// The row of tiles its picture starts in; and whether the piece starts half a tile further down in it.
    pub row: usize,
    pub half: bool,
}

/// A map's pieces and where they stand.
#[derive(Clone, Debug, Default)]
pub struct Pieces {
    pub all: Vec<Piece>,
    pub put: Vec<Put>,
}

/// How far the ground a piece is put down on may lie over or under its middle (height units).
const EVEN: f32 = 9.0;

/// The first row of tiles for a piece whose first cell lies in row `z` on ground `level` high, whether it starts half
/// a tile down in it, and how far off that is (pixels).
fn row(z: usize, level: f32) -> (i64, bool, f32) {
    let at = 16.0 * z as f32 - level / 2.0;
    let whole = (at / 32.0).round();
    let half = ((at - 16.0) / 32.0).round();
    let (a, b) = ((at - whole * 32.0).abs(), (at - 16.0 - half * 32.0).abs());
    if a <= b { (whole as i64, false, a) } else { (half as i64, true, b) }
}

impl Piece {
    /// The piece that `f` tells of at each cell (its rise and how rough it is there), measured from its middle, nothing
    /// further off than `reach` cells.
    fn new(reach: usize, f: impl Fn(f32, f32) -> (f32, f32)) -> Piece {
        let wide = 2 * reach + 1;
        let at = |i: usize| f((i % wide) as f32 - reach as f32, (i / wide) as f32 - reach as f32);
        let all: Vec<(f32, f32)> = (0..wide * wide).map(at).map(|(r, k)| if r > 0.4 || k > 0.02 { (r, k) } else { (0.0, 0.0) }).collect();
        // (As large as it is, two cells round it, even both ways.)
        let some: Vec<(usize, usize)> = (0..wide * wide).filter(|&i| all[i] != (0.0, 0.0)).map(|i| (i % wide, i / wide)).collect();
        let span = |v: &mut dyn Iterator<Item = usize>| v.fold((usize::MAX, 0), |(a, b), v| (a.min(v), b.max(v)));
        let (x0, x1) = span(&mut some.iter().map(|c| c.0));
        let (z0, z1) = span(&mut some.iter().map(|c| c.1));
        let (w, h) = ((x1 - x0 + 5).next_multiple_of(2), (z1 - z0 + 5).next_multiple_of(2));
        let cell = |i: usize| {
            let (x, z) = ((i % w + x0).wrapping_sub(2), (i / w + z0).wrapping_sub(2));
            if x < wide && z < wide { all[z * wide + x] } else { (0.0, 0.0) }
        };
        let (rise, rough) = (0..w * h).map(cell).unzip();
        Piece { w, h, rise, rough }
    }

    /// Turned half round.
    pub fn turned(&self) -> Piece {
        let back = |v: &[f32]| v.iter().rev().copied().collect();
        Piece { w: self.w, h: self.h, rise: back(&self.rise), rough: back(&self.rough) }
    }
}

/// Heaps of lava for a map of `cells` cells: a few great ones, more of the middling ones, and knolls; more kinds of them
/// on a larger map. A heap is a low dome, steeper on the side its pillows lie on, in a crescent, and that side to the lee
/// of the painting's sun; a knoll a clump of pillows. (The great ones first.)
pub fn heaps(cells: usize, seed: u32) -> Vec<Piece> {
    let more = (cells >= 500_000) as usize + (cells >= 250_000) as usize;
    let mut all = Vec::new();
    for (size, n, least, most) in [(0u32, 2 + more, 6.8f32, 9.6f32), (1, 3 + more, 4.2, 6.0), (2, 4 + more, 1.8, 3.1)] {
        for k in 0..n {
            let seed = seed ^ (size * 1000 + k as u32 + 1).wrapping_mul(0x9e37_79b1);
            let u = |n: i32| unit(n, 0, seed);
            // (As different in size as they are many.)
            let r = lerp(least, most, (k as f32 + 0.25 + 0.5 * u(0)) / n as f32);
            let long = 1.0 + 0.5 * u(1);
            let (sin, cos) = (u(2) * std::f32::consts::PI).sin_cos();
            let lee = 0.5 + (u(3) - 0.5) * 2.4;
            let knoll = size == 2;
            let high = if knoll { 3.0 + 2.4 * r } else { 4.0 + 2.1 * r } * (0.85 + 0.35 * u(4));
            all.push(Piece::new((r * long * 1.4).ceil() as usize + 1, |x, z| {
                let d = ((x * cos + z * sin) / long).hypot(z * cos - x * sin) / r;
                let d = d + 0.17 * perlin(x / 5.5, z / 5.5, seed ^ 1) + 0.09 * perlin(x / 2.3, z / 2.3, seed ^ 2);
                if knoll {
                    return (high * smoothstep(1.1, 0.25, d), smoothstep(1.15, 0.7, d));
                }
                let side = 0.5 + 0.5 * (z.atan2(x) - lee).cos();
                let crescent = smoothstep(0.28, 0.58, d) * smoothstep(1.16, 0.92, d) * smoothstep(0.40, 0.8, side);
                (high * smoothstep(1.06, lerp(0.12, 0.5, side), d), crescent.max(0.13 * smoothstep(1.2, 0.9, d)))
            }));
        }
    }
    all
}

/// Puts pieces of `all` down on `ground` wherever `share` (a point's numbers: how likely one is there, 0..1) will have
/// one and `free` ground lies even for it, the greater ones sooner on open ground; and their twins on a symmetric map.
/// The ground rises by them.
pub fn put(all: Vec<Piece>, ground: &mut Field, free: &[bool], sym: &Sym, seed: u32, share: impl Fn(f32, f32) -> f32) -> Pieces {
    let (w, h) = (ground.w, ground.h);
    let mut taken: Vec<bool> = free.iter().map(|&f| !f).collect();
    let mut put = Vec::new();
    const GAP: usize = 13;
    for gz in 0..h / GAP {
        for gx in 0..w / GAP {
            let u = |n: i32| unit((gz * 4096 + gx) as i32, n, seed);
            let (x, z) = ((gx as f32 + u(1)) * GAP as f32, (gz as f32 + u(2)) * GAP as f32);
            if u(0) >= share(x, z) {
                continue;
            }
            // (The one it draws, or if that has no room the next smaller ones.)
            let first = (u(3) * all.len() as f32) as usize;
            for (piece, p) in all.iter().enumerate().skip(first) {
                let (x0, z0) = (((x - p.w as f32 / 2.0).max(2.0) as usize / 2) * 2, (z - p.h as f32 / 2.0).max(2.0) as usize);
                if x0 + p.w + 2 > w || z0 + p.h + 3 > h {
                    continue;
                }
                let cells = |f: &dyn Fn(usize) -> bool| (z0 - 2..z0 + p.h + 3).all(|z| (x0 - 1..x0 + p.w + 1).all(|x| f(z * w + x)));
                let level = ground.at(x0 + p.w / 2, z0 + p.h / 2);
                if !cells(&|i| !taken[i] && (ground.data[i] - level).abs() <= EVEN) {
                    continue;
                }
                // Its row of tiles: of two rows of cells one is within 8 pixels of it.
                let n = (p.w * p.h) as f32;
                let mean = (0..p.w * p.h).map(|k| ground.data[(z0 + k / p.w) * w + x0 + k % p.w]).sum::<f32>() / n;
                let Some((z0, r)) = [z0, z0 + 1].into_iter().find_map(|z| match row(z, mean) {
                    (r, false, _) if r > 0 => Some((z, r)),
                    _ => None,
                }) else {
                    continue;
                };
                put.push(Put { piece, turned: false, x: x0, z: z0, row: r as usize, half: false });
                if sym.on {
                    let (x, z) = (w - x0 - p.w, h - z0 - p.h);
                    let (r, half, _) = row(z, mean);
                    put.push(Put { piece, turned: true, x, z, row: r.max(0) as usize, half });
                }
                for z in z0 - 1..z0 + p.h + 1 {
                    for x in x0 - 1..x0 + p.w + 1 {
                        taken[z * w + x] = true;
                    }
                }
                // (The ground under it a good deal more even than it was, which its picture takes for level.)
                for (k, &rise) in p.rise.iter().enumerate() {
                    let (x, z) = (k % p.w, k / p.w);
                    let inside = x.min(p.w - 1 - x).min(z).min(p.h - 1 - z) as f32;
                    let v = &mut ground.data[(z0 + z) * w + x0 + x];
                    *v = lerp(*v, mean, 0.8 * smoothstep(0.0, 4.0, inside)) + rise;
                }
                break;
            }
        }
    }
    Pieces { all, put }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every piece is plain round its edge, no piece lies over another or on ground that is not free, and each stands
    /// where its picture's tiles are the map's, its twin too.
    #[test]
    fn pieces_stand_on_free_even_ground_and_on_the_tiles() {
        let all = heaps(384 * 384, 7);
        assert!(all.len() >= 9);
        for p in &all {
            assert!(p.w % 2 == 0 && p.h % 2 == 0);
            let edge = |i: usize| i % p.w < 2 || i % p.w + 2 >= p.w || i / p.w < 2 || i / p.w + 2 >= p.h;
            assert!((0..p.w * p.h).filter(|&i| edge(i)).all(|i| p.rise[i] == 0.0 && p.rough[i] == 0.0), "{} x {}", p.w, p.h);
            assert!(p.rise.iter().any(|&r| r > 5.0));
            let back = p.turned().turned();
            assert!(back.rise == p.rise && back.rough == p.rough);
        }
        let (w, h) = (256, 192);
        let sym = Sym::halves(w, h, 0.4);
        // (Ground at two heights, its twin as it is.)
        let level = |x: usize, z: usize| {
            let (x, z) = (x as f32, z as f32);
            if if sym.first(x, z) { x } else { sym.twin(x, z).0 } < 190.0 { 90.0 } else { 71.0 }
        };
        let mut ground = Field::from_fn(w, h, level);
        let free: Vec<bool> = (0..w * h).map(|i| sym.side((i % w) as f32, (i / w) as f32) > 10.0 && i / w > 40).collect();
        let was = ground.clone();
        let got = put(all, &mut ground, &free, &sym, 5, |_, _| 0.8);
        assert!(got.put.len() > 20 && got.put.len() % 2 == 0, "{}", got.put.len());
        let mut on = vec![0u8; w * h];
        for p in got.put.iter() {
            let piece = &got.all[p.piece];
            for i in 0..piece.w * piece.h {
                let k = (p.z + i / piece.w) * w + p.x + i % piece.w;
                on[k] += 1;
                assert!(p.turned || free[k]);
            }
            assert_eq!(p.x % 2, 0);
            let base = was.at(p.x + piece.w / 2, p.z + piece.h / 2);
            let off = 16.0 * p.z as f32 - base / 2.0 - 32.0 * p.row as f32 - if p.half { 16.0 } else { 0.0 };
            assert!(off.abs() <= 8.0, "{off}");
        }
        assert!(on.iter().all(|&n| n <= 1));
    }
}
