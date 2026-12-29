//! How colours go to OKLab and back. [`Exact`] uses the platform's own powers and roots (TA
//! Reborn's own maps were made with it); [`Portable`] only arithmetic whose results IEEE fixes
//! to the bit, so a map made from the same picture is the same, byte for byte, on every platform
//! (players compare their maps' bytes before a battle).

use crate::wide::{fifth, third};

/// How colours go to OKLab and back, one at a time or many (the same, to the bit).
pub trait Colour: Copy + Send + Sync + 'static {
    fn oklab(c: [f32; 3]) -> [f32; 3];
    fn srgb(lab: [f32; 3]) -> [f32; 3];

    /// [`Colour::oklab`] of each of `colours`, in place.
    fn oklab_all(colours: &mut [[f32; 3]]) {
        for c in colours {
            *c = Self::oklab(*c);
        }
    }

    /// [`Colour::srgb`] of each of `colours`, in place.
    fn srgb_all(colours: &mut [[f32; 3]]) {
        for c in colours {
            *c = Self::srgb(*c);
        }
    }
}

/// [`oklab`] and [`srgb`] as they are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Exact;

impl Colour for Exact {
    fn oklab(c: [f32; 3]) -> [f32; 3] {
        oklab(c)
    }
    fn srgb(lab: [f32; 3]) -> [f32; 3] {
        srgb(lab)
    }
}

/// [`oklab`] and [`srgb`] with every power and root taken by Newton's method, in f64, a fixed
/// number of steps: within a unit in the last place of the exact values, and the same on every
/// platform.
#[derive(Clone, Copy, Debug, Default)]
pub struct Portable;

/// How many colours [`Portable`] takes at once: the roots of so many keep the processor busy
/// through their divisions, each of which takes a dozen steps and more to come out.
const BLOCK: usize = 16;

impl Colour for Portable {
    fn oklab(c: [f32; 3]) -> [f32; 3] {
        let mut one = [c];
        oklab_blocks(&mut [], &mut one);
        one[0]
    }

    fn srgb(lab: [f32; 3]) -> [f32; 3] {
        let mut one = [lab];
        srgb_blocks(&mut [], &mut one);
        one[0]
    }

    fn oklab_all(colours: &mut [[f32; 3]]) {
        let (blocks, rest) = colours.as_chunks_mut::<BLOCK>();
        oklab_blocks(blocks, rest);
    }

    fn srgb_all(colours: &mut [[f32; 3]]) {
        let (blocks, rest) = colours.as_chunks_mut::<BLOCK>();
        srgb_blocks(blocks, rest);
    }
}

crate::wide! {
    fn oklab_blocks(blocks: &mut [[[f32; 3]; BLOCK]], rest: &mut [[f32; 3]]) {
        for block in blocks {
            oklab_of(block);
        }
        for one in rest {
            oklab_of(std::array::from_mut(one));
        }
    }
}

crate::wide! {
    fn srgb_blocks(blocks: &mut [[[f32; 3]; BLOCK]], rest: &mut [[f32; 3]]) {
        for block in blocks {
            srgb_of(block);
        }
        for one in rest {
            srgb_of(std::array::from_mut(one));
        }
    }
}

/// `N` colours from sRGB (0 to 1) to OKLab.
#[inline(always)]
fn oklab_of<const N: usize>(colours: &mut [[f32; 3]; N]) {
    let (mut r, mut g, mut b) = ([0.0f64; N], [0.0f64; N], [0.0f64; N]);
    for i in 0..N {
        [r[i], g[i], b[i]] = [colours[i][0] as f64, colours[i][1] as f64, colours[i][2] as f64];
    }
    let (r, g, b) = (linear::<N>(&r), linear::<N>(&g), linear::<N>(&b));
    let l = cone([0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9], &r, &g, &b);
    let m = cone([0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6], &r, &g, &b);
    let s = cone([0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5], &r, &g, &b);
    for i in 0..N {
        let (l, m, s) = (l[i], m[i], s[i]);
        colours[i] = [
            (0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s) as f32,
            (1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s) as f32,
            (0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s) as f32,
        ];
    }
}

/// A channel of `N` colours (sRGB, 0 to 1) in linear light: a^2.4 = a² · (a²)^(1/5).
#[inline(always)]
fn linear<const N: usize>(v: &[f64; N]) -> [f64; N] {
    let mut a2 = [0.0f64; N];
    for i in 0..N {
        let a = (v[i] + 0.055) / 1.055;
        a2[i] = a * a;
    }
    let fifth = roots::<5, N>(&a2);
    let mut out = [0.0f64; N];
    for i in 0..N {
        out[i] = if v[i] <= 0.04045 { v[i] / 12.92 } else { a2[i] * fifth[i] };
    }
    out
}

/// What a kind of the eye's cones makes of `N` colours: the root of their light, weighed by `by`.
#[inline(always)]
fn cone<const N: usize>(by: [f64; 3], r: &[f64; N], g: &[f64; N], b: &[f64; N]) -> [f64; N] {
    let mut light = [0.0f64; N];
    for i in 0..N {
        light[i] = by[0] * r[i] + by[1] * g[i] + by[2] * b[i];
    }
    roots::<3, N>(&light)
}

/// `N` colours from OKLab to sRGB (0 to 1, clamped).
#[inline(always)]
fn srgb_of<const N: usize>(colours: &mut [[f32; 3]; N]) {
    let (mut l, mut m, mut s) = ([0.0f64; N], [0.0f64; N], [0.0f64; N]);
    for i in 0..N {
        let (a, b, c) = (colours[i][0] as f64, colours[i][1] as f64, colours[i][2] as f64);
        let x = a + 0.396_337_777_4 * b + 0.215_803_757_3 * c;
        let y = a - 0.105_561_345_8 * b - 0.063_854_172_8 * c;
        let z = a - 0.089_484_177_5 * b - 1.291_485_548_0 * c;
        [l[i], m[i], s[i]] = [x * x * x, y * y * y, z * z * z];
    }
    const BY: [[f64; 3]; 3] = [
        [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
        [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
        [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
    ];
    for (channel, by) in BY.iter().enumerate() {
        let mut v = [0.0f64; N];
        for i in 0..N {
            v[i] = (by[0] * l[i] + by[1] * m[i] + by[2] * s[i]).clamp(0.0, 1.0);
        }
        // v^(1/2.4) = (v^(1/12))^5, and v^(1/12) = √√∛v.
        let third = roots::<3, N>(&v);
        for i in 0..N {
            let t = third[i].sqrt().sqrt();
            colours[i][channel] = if v[i] <= 0.003_130_8 { v[i] * 12.92 } else { 1.055 * (t * t * t * t * t) - 0.055 } as f32;
        }
    }
}

/// The steps a root is taken in.
const STEPS: usize = 12;

/// `x`'s `n`th root (n 3 or 5; a negative `x`'s is negative) by Newton's method from a guess its
/// exponent gives: the same bits on every platform.
fn root(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return if x.is_finite() { 0.0 } else { x };
    }
    let (sign, a) = if x < 0.0 { (-1.0, -x) } else { (1.0, x) };
    // a = f·2^e with f in [1, 2): the guess 2^(e/n) is within a factor of 2.
    let e = ((a.to_bits() >> 52) & 0x7ff) as i64 - 1023;
    let mut y = f64::from_bits(((e.div_euclid(n as i64) + 1023) as u64) << 52);
    let k = n as f64;
    for _ in 0..STEPS {
        let mut p = 1.0;
        for _ in 0..n - 1 {
            p *= y;
        }
        y = ((k - 1.0) * y + a / p) / k;
    }
    sign * y
}

/// The `K`th [`root`] of each of `x`, taken side by side: until none of them moves any more, from
/// where a further step gives the same again (seven or eight of the twelve, for most).
#[inline(always)]
fn roots<const K: usize, const N: usize>(x: &[f64; N]) -> [f64; N] {
    let k = K as f64;
    // (Those that are not above zero, or have no end, stand aside as ones: see the end. The guess
    // is `root`'s: the exponent, which a number holds 1023 over what it is, over k, rounded down:
    // by a multiplication, exact this far.)
    let (mut a, mut y, mut odd) = ([0.0f64; N], [0.0f64; N], false);
    for i in 0..N {
        let plain = (x[i] > 0.0) & (x[i] < f64::INFINITY);
        a[i] = if plain { x[i] } else { 1.0 };
        odd |= !plain;
        let e = a[i].to_bits() >> 52;
        let guess = if K == 3 { ((e * 43_691) >> 17) + 682 } else { (((e + 2) * 52_429) >> 18) + 818 };
        y[i] = f64::from_bits(guess << 52);
    }
    for _ in 0..STEPS {
        let mut moved = false;
        for i in 0..N {
            let p = if K == 3 { y[i] * y[i] } else { y[i] * y[i] * y[i] * y[i] };
            let sum = (k - 1.0) * y[i] + a[i] / p;
            let next = if K == 3 { third(sum) } else { fifth(sum) };
            moved |= next != y[i];
            y[i] = next;
        }
        if !moved {
            break;
        }
    }
    if odd {
        for i in 0..N {
            if !(x[i] > 0.0 && x[i] < f64::INFINITY) {
                y[i] = root(x[i], K as i32);
            }
        }
    }
    y
}

/// sRGB (0 to 1) to OKLab.
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

/// OKLab to sRGB (0 to 1, clamped).
pub fn srgb(lab: [f32; 3]) -> [f32; 3] {
    let l = lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2];
    let m = lab[0] - 0.105_561_35 * lab[1] - 0.063_854_17 * lab[2];
    let s = lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    let lin = [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s, -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s];
    lin.map(|v| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`Portable::oklab`] and [`Portable::srgb`] as they are written down, one number after
    /// another: what the blocks must give, to the bit.
    fn oklab_plainly(c: [f32; 3]) -> [f32; 3] {
        let lin = |v: f32| {
            let v = v as f64;
            if v <= 0.04045 {
                v / 12.92
            } else {
                let a = (v + 0.055) / 1.055;
                let a2 = a * a;
                a2 * root(a2, 5)
            }
        };
        let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
        let l = root(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b, 3);
        let m = root(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b, 3);
        let s = root(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b, 3);
        [
            (0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s) as f32,
            (1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s) as f32,
            (0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s) as f32,
        ]
    }

    fn srgb_plainly(lab: [f32; 3]) -> [f32; 3] {
        let (a, b, c) = (lab[0] as f64, lab[1] as f64, lab[2] as f64);
        let l = a + 0.396_337_777_4 * b + 0.215_803_757_3 * c;
        let m = a - 0.105_561_345_8 * b - 0.063_854_172_8 * c;
        let s = a - 0.089_484_177_5 * b - 1.291_485_548_0 * c;
        let (l, m, s) = (l * l * l, m * m * m, s * s * s);
        let lin = [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
        ];
        lin.map(|v| {
            let v = v.clamp(0.0, 1.0);
            let out = if v <= 0.003_130_8 { v * 12.92 } else {
                let t = root(v, 3).sqrt().sqrt();
                1.055 * (t * t * t * t * t) - 0.055
            };
            out as f32
        })
    }

    /// Colours taken many at once are those taken one at a time, to the bit, however many there
    /// are: every kind there is (black, white, the darkest, those past white, a colour OKLab has
    /// no sRGB for) side by side with every other.
    #[test]
    fn many_colours_at_once_are_the_ones_alone() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let odd = [0.0, 1.0, 0.04045, 0.040_450_003, 1e-7, 1.0e-30, 0.5, 1.5];
        let colours: Vec<[f32; 3]> = (0..20_011).map(|i| std::array::from_fn(|_| {
            let v = next();
            if i % 5 == 0 { odd[(v * 7.99) as usize] } else if i % 7 == 0 { v * 0.05 } else { v }
        })).collect();
        let bits = |c: &[[f32; 3]]| c.iter().map(|c| c.map(f32::to_bits)).collect::<Vec<_>>();
        let plain: Vec<[f32; 3]> = colours.iter().map(|&c| oklab_plainly(c)).collect();
        let mut all = colours.clone();
        Portable::oklab_all(&mut all);
        assert!(bits(&all) == bits(&plain));
        assert!(colours.iter().zip(&plain).all(|(&c, p)| Portable::oklab(c).map(f32::to_bits) == p.map(f32::to_bits)));
        // And back, with some that no screen shows.
        let labs: Vec<[f32; 3]> = plain.iter().enumerate().map(|(i, &c)| if i % 9 == 0 { [c[0], c[1] * 3.0 - 0.1, c[2] * 2.0 + 0.2] } else { c }).collect();
        let back: Vec<[f32; 3]> = labs.iter().map(|&c| srgb_plainly(c)).collect();
        let mut all = labs.clone();
        Portable::srgb_all(&mut all);
        assert!(bits(&all) == bits(&back));
        assert!(labs.iter().zip(&back).all(|(&c, p)| Portable::srgb(c).map(f32::to_bits) == p.map(f32::to_bits)));
    }

    /// Roots taken side by side are those taken alone, to the bit, at every size a number has.
    #[test]
    fn roots_side_by_side_are_the_ones_alone() {
        for e in -1074..1023 {
            let x: [f64; 8] = std::array::from_fn(|i| (1.0 + i as f64 * 0.137) * 2f64.powi(e) * if i == 5 { -1.0 } else { 1.0 });
            assert_eq!(roots::<3, 8>(&x).map(f64::to_bits), x.map(|x| root(x, 3).to_bits()), "2^{e}");
            assert_eq!(roots::<5, 8>(&x).map(f64::to_bits), x.map(|x| root(x, 5).to_bits()), "2^{e}");
        }
        let odd = [0.0, -0.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 1.0, -8.0, 27.0];
        assert_eq!(roots::<3, 8>(&odd).map(f64::to_bits), odd.map(|x| root(x, 3).to_bits()));
    }

    #[test]
    fn oklab_of_white_is_one() {
        let w = oklab([1.0, 1.0, 1.0]);
        assert!((w[0] - 1.0).abs() < 1e-3 && w[1].abs() < 1e-3 && w[2].abs() < 1e-3);
    }

    /// The portable colour maths agrees with the platform's to within its own rounding, and goes
    /// there and back; its roots are exact on exact powers.
    #[test]
    fn portable_colours_agree_with_the_exact_ones() {
        for r in 0..=16 {
            for g in 0..=16 {
                for b in 0..=16 {
                    let c = [r as f32 / 16.0, g as f32 / 16.0, b as f32 / 16.0];
                    let (e, p) = (Exact::oklab(c), Portable::oklab(c));
                    assert!((0..3).all(|k| (e[k] - p[k]).abs() < 2e-6), "{c:?}: {e:?} against {p:?}");
                    let back = Portable::srgb(p);
                    assert!((0..3).all(|k| (back[k] - c[k]).abs() < 1e-4), "{c:?} -> {back:?}");
                    let es = Exact::srgb(e);
                    assert!((0..3).all(|k| (back[k] - es[k]).abs() < 2e-4), "{c:?}: {back:?} against {es:?}");
                }
            }
        }
        assert_eq!(root(27.0, 3), 3.0);
        assert_eq!(root(-8.0, 3), -2.0);
        assert_eq!(root(32.0, 5), 2.0);
        assert_eq!(root(0.0, 3), 0.0);
        assert!((root(1e-9, 3) - 1e-3).abs() < 1e-15);
    }
}
