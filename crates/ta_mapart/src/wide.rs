//! Arithmetic on many numbers side by side. The loops that take the most of a map's making are
//! written over arrays, a fixed number at a time, which the compiler turns into the processor's
//! wide instructions; [`wide`](crate::wide!) has it do so twice, once for every processor and once for those with
//! AVX2 (twice as wide, and a division, a floor for eight at once), and takes the one the computer
//! can run. Nothing is fused, estimated or reordered in either: the results are the same, to the
//! bit, as one number after another gives (players compare their maps' bytes before a battle).

/// `x / 3.0`, to the bit, without a division (which takes the processor as long as a dozen
/// multiplications). `q`, a third by multiplication, is off by a bit or so; what is left of `x`
/// once three `q` are taken away is found exactly, the numbers subtracted being near each other
/// (Sterbenz), and its third makes `q` good: a quotient by 3 is never nearer than a sixth of the
/// last place to where the rounding turns, and this one is off by far less. (`x` finite, and
/// nowhere near the smallest numbers there are.)
#[inline(always)]
pub fn third(x: f64) -> f64 {
    const THIRD: f64 = 1.0 / 3.0;
    let q = x * THIRD;
    q + ((x - (q + q)) - q) * THIRD
}

/// `x / 5.0`, to the bit, as [`third`].
#[inline(always)]
pub fn fifth(x: f64) -> f64 {
    const FIFTH: f64 = 1.0 / 5.0;
    let q = x * FIFTH;
    q + ((x - 4.0 * q) - q) * FIFTH
}

/// `x / 255.0`, to the bit, as [`third`].
#[inline(always)]
pub fn of_255(x: f64) -> f64 {
    const PART: f64 = 1.0 / 255.0;
    let q = x * PART;
    q + ((x - 256.0 * q) + q) * PART
}

/// A function compiled twice, for every processor and for those with AVX2, the second taken where
/// there is one. What it calls must be `#[inline(always)]` to be compiled with it.
#[macro_export]
macro_rules! wide {
    ($(#[$meta:meta])* $vis:vis fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? $body:block) => {
        $(#[$meta])*
        $vis fn $name($($arg: $ty),*) $(-> $ret)? {
            #[inline(always)]
            #[allow(clippy::too_many_arguments)]
            fn each($($arg: $ty),*) $(-> $ret)? $body
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2")]
                #[allow(clippy::too_many_arguments)]
                fn with_avx2($($arg: $ty),*) $(-> $ret)? {
                    each($($arg),*)
                }
                if std::arch::is_x86_feature_detected!("avx2") {
                    // SAFETY: the processor has AVX2.
                    return unsafe { with_avx2($($arg),*) };
                }
            }
            each($($arg),*)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The quotients found without dividing are the divisions', to the bit: at numbers of every
    /// size, at those next to where a quotient's last place turns, and at whole numbers.
    #[test]
    fn quotients_without_dividing_are_the_divisions() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let check = |x: f64| {
            assert_eq!(third(x).to_bits(), (x / 3.0).to_bits(), "{x:e} / 3");
            assert_eq!(fifth(x).to_bits(), (x / 5.0).to_bits(), "{x:e} / 5");
            assert_eq!(of_255(x).to_bits(), (x / 255.0).to_bits(), "{x:e} / 255");
        };
        for n in 0..=65_536 {
            check(n as f64);
            check(n as f64 / 256.0);
        }
        for _ in 0..2_000_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Any digits, at any size between 2^-300 and 2^300.
            let x = f64::from_bits(seed >> 12 | (1023 - 300 + (seed & 0xfff) % 601) << 52);
            check(x);
            // The numbers either side of a quotient's middle: three, five and 255 times a half
            // step past a number.
            let half = f64::from_bits(x.to_bits() & !0xff);
            for k in [3.0, 5.0, 255.0] {
                let near = half * k;
                check(near);
                check(f64::from_bits(near.to_bits() + 1));
                check(f64::from_bits(near.to_bits() - 1));
                check(-near);
            }
        }
    }

    wide! {
        fn sum_of(a: &[f32], by: f32) -> f32 {
            a.iter().map(|v| v * by).fold(0.0, |s, v| s + v)
        }
    }

    #[test]
    fn a_function_compiled_twice_is_one() {
        assert_eq!(sum_of(&[1.0, 2.0, 3.0], 2.0), 12.0);
    }
}
