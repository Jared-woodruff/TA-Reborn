//! A village's square: stones laid in rings round its middle, a kerb round them, snow blown over it.

use std::f32::consts::TAU;

use super::super::noise::{smoothstep, unit, value};
use super::{Rgb, mix, scale};

/// How wide its kerb is and each ring of stones (pixels).
const KERB: f32 = 8.0;
const RING: f32 = 11.0;

/// What a square is laid with.
#[derive(Clone, Copy, Debug)]
pub struct Paving {
    pub stones: [Rgb; 3],
    pub kerb: Rgb,
    /// Between the stones.
    pub joint: Rgb,
    pub snow: Rgb,
}

/// Where a stone lies: its ring from the kerb (0) inwards, its number in it, how far a place on it is from its edge
/// (pixels), and how far towards the sun from its middle (-1..1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stone {
    ring: i32,
    number: i32,
    edge: f32,
    sunward: f32,
}

/// The stone at (dx, dz) from the middle of a square that reaches `rim` pixels, if the square does.
fn stone(dx: f32, dz: f32, rim: f32, seed: u32) -> Option<Stone> {
    let inside = rim - dx.hypot(dz);
    if inside <= 0.0 {
        return None;
    }
    let (ring, from, wide) = if inside < KERB {
        (0, 0.0, KERB)
    } else {
        let ring = ((inside - KERB) / RING) as i32;
        (ring + 1, KERB + ring as f32 * RING, RING)
    };
    // Its ring's middle, and how many such stones go round there.
    let round = (rim - from - wide * 0.5).max(1.0);
    let long = if ring == 0 { 21.0 } else { 12.0 + 6.0 * unit(ring, 1, seed) };
    let count = (TAU * round / long).round().max(3.0);
    let (long, turn) = (TAU * round / count, unit(ring, 2, seed));
    let at = (dz.atan2(dx) / TAU + 1.0 + turn) * count;
    let (across, along) = (inside - from, at.fract() * long);
    let middle = ((at.floor() + 0.5) / count - 1.0 - turn) * TAU;
    // (The paintings' sun is in the west, a little to the south.)
    let (ox, oz) = (dx - middle.cos() * round, dz - middle.sin() * round);
    Some(Stone { ring, number: (at as i32).rem_euclid(count as i32), edge: across.min(wide - across).min(along).min(long - along), sunward: ((oz * 0.24 - ox * 0.97) / (wide * 0.5)).clamp(-1.0, 1.0) })
}

impl Paving {
    /// The square's colour at (dx, dz) from its middle, which is pixel (x, z) of the ground: none past its rim.
    pub fn at(&self, (dx, dz): (f32, f32), rim: f32, (x, z): (f32, f32), seed: u32, tone: f32) -> Option<Rgb> {
        let s = stone(dx, dz, rim, seed)?;
        let own = unit(s.number, s.ring * 131, seed ^ 3);
        let laid = if s.ring == 0 { self.kerb } else { self.stones[((own * 3.0) as usize).min(2)] };
        let worn = 0.86 + 0.24 * (own * 7.31).fract() + 0.10 * (tone - 0.5);
        let lit = 1.0 + 0.24 * s.sunward * smoothstep(3.4, 1.0, s.edge);
        let joint = smoothstep(1.7, 0.6, s.edge);
        let c = mix(scale(laid, worn * lit), self.joint, joint * 0.85);
        // Snow lies in the joints first, and comes in over the rim.
        let blown = 0.6 * value(x / 34.0, z / 34.0, seed ^ 5) + 0.4 * value(x / 12.0, z / 12.0, seed ^ 6) + 0.30 * smoothstep(22.0, 0.0, rim - dx.hypot(dz));
        Some(mix(c, self.snow, smoothstep(0.62, 0.86, blown + 0.12 * joint + 0.12 * (tone - 0.5)) * 0.92))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_is_round_and_its_rings_close() {
        let rim = 144.0;
        for k in 0..720 {
            let (sin, cos) = (k as f32 / 720.0 * TAU).sin_cos();
            assert!(stone(cos * (rim + 0.5), sin * (rim + 0.5), rim, 7).is_none(), "nothing lies past its rim");
            assert_eq!(stone(cos * (rim - 1.0), sin * (rim - 1.0), rim, 7).map(|s| s.ring), Some(0), "the kerb goes all the way round");
        }
        // Where the angle starts over the stones go on: the same one just above and just below.
        for ring in 0..12 {
            let out = rim - KERB - (ring as f32 + 0.5) * RING;
            let (a, b) = (stone(-out, 1e-3, rim, 7).unwrap(), stone(-out, -1e-3, rim, 7).unwrap());
            assert!((a.ring, a.number) == (b.ring, b.number) || a.edge.min(b.edge) < 0.1, "{a:?} {b:?}");
        }
    }

    #[test]
    fn every_stone_has_its_joints_and_its_lit_side() {
        let (mut lit, mut dark, mut joints) = (0, 0, 0);
        for z in -120..120 {
            for x in -120..120 {
                let Some(s) = stone(x as f32, z as f32, 144.0, 3) else { continue };
                assert!(s.edge >= -0.01 && s.edge <= RING * 0.5 + 0.01, "{s:?} at {x}, {z}");
                joints += (s.edge < 1.0) as u32;
                *(if s.sunward > 0.0 { &mut lit } else { &mut dark }) += 1;
            }
        }
        assert!((lit as f32 / dark as f32 - 1.0).abs() < 0.2, "{lit} pixels towards the sun, {dark} away from it");
        assert!(joints > 5_000 && joints < 25_000, "{joints} pixels of joints");
    }
}
