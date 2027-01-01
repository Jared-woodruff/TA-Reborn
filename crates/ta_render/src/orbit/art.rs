//! The pictures of the world seen from orbit: its weather, its lands and its cities' lights (original art,
//! `tools/orbit/world.py`, in `crates/ta_render/orbit`). Each is one channel of a square that repeats. They are read on
//! threads of their own while the pipelines that draw them are made, so that the game's first screen does not wait for
//! them, and lie on the graphics card at four bits a texel where it takes that (BC4), at eight where it does not.

use anyhow::{Context, Result};

/// The square's pictures, as the shader has them (group 1, from binding 1 on).
pub(super) const NAMES: [&str; 6] = ["clouds_high", "clouds_moon", "clouds_sun", "land_lit", "land_shore", "land_lights"];

macro_rules! art {
    ($name:literal) => { include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/orbit/", $name)).as_slice() };
}

const PICTURES: [&[u8]; 6] = [art!("clouds_high.jpg"), art!("clouds_moon.jpg"), art!("clouds_sun.jpg"), art!("land_lit.jpg"), art!("land_shore.jpg"), art!("land_lights.jpg")];
const TOWNS: &str = include_str!("../../orbit/places.txt");

/// Its towns, the largest first: where each is in the square (0..1 across and up) and how large it is (1 the largest).
/// (`TA_ORBIT_ART=<folder>`: the pictures and the towns from there, for trying new ones.)
pub(super) fn towns() -> &'static [[f32; 3]] {
    static READ: std::sync::OnceLock<Vec<[f32; 3]>> = std::sync::OnceLock::new();
    READ.get_or_init(|| {
        let tried = folder().and_then(|f| std::fs::read_to_string(f.join("places.txt")).ok());
        tried.as_deref().unwrap_or(TOWNS).lines().filter_map(|line| {
            let mut parts = line.split_whitespace().map(|v| v.parse().ok());
            Some([parts.next()??, parts.next()??, parts.next()??])
        }).collect()
    })
}

fn folder() -> Option<std::path::PathBuf> {
    std::env::var_os("TA_ORBIT_ART").map(Into::into)
}

/// A picture ready for the graphics card: its texels across, and each of its sizes, the whole first.
pub(super) struct Read {
    pub side: u32,
    pub levels: Vec<Vec<u8>>,
}

/// The `nth` picture, and its smaller sizes down to four texels; `packed`: as BC4.
pub(super) fn read(nth: usize, packed: bool) -> Result<Read> {
    let name = NAMES[nth];
    let tried = folder().and_then(|f| std::fs::read(f.join(format!("{name}.jpg"))).ok());
    let picture = image::load_from_memory_with_format(tried.as_deref().unwrap_or(PICTURES[nth]), image::ImageFormat::Jpeg).with_context(|| name.to_string())?.into_luma8();
    let side = picture.width();
    anyhow::ensure!(side == picture.height() && side.is_power_of_two() && side >= 4, "{name}: {side} x {}", picture.height());
    let mut level = picture.into_raw();
    let (mut levels, mut wide) = (Vec::new(), side as usize);
    loop {
        let half = (wide > 4).then(|| halved(&level, wide));
        levels.push(if packed { bc4(&level, wide) } else { level });
        let Some(smaller) = half else { break };
        (level, wide) = (smaller, wide / 2);
    }
    Ok(Read { side, levels })
}

/// A square picture `wide` across at half the size.
fn halved(picture: &[u8], wide: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(wide * wide / 4);
    for rows in picture.chunks_exact(wide * 2) {
        let (a, b) = rows.split_at(wide);
        out.extend(a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0).map(|(a, b)| ((a[0] as u16 + a[1] as u16 + b[0] as u16 + b[1] as u16 + 2) / 4) as u8));
    }
    out
}

/// A square picture `wide` across in blocks of 4 × 4 texels, eight bytes each: the lightest and the darkest of them, and
/// for each which of the eight steps between the two it is nearest to.
fn bc4(picture: &[u8], wide: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(wide * wide / 2);
    for rows in picture.chunks_exact(wide * 4) {
        for x in (0..wide).step_by(4) {
            let mut block = [0u8; 16];
            for y in 0..4 {
                block[y * 4..y * 4 + 4].copy_from_slice(&rows[y * wide + x..y * wide + x + 4]);
            }
            let (least, most) = block.iter().fold((255u8, 0u8), |(a, b), &v| (a.min(v), b.max(v)));
            let range = (most - least) as u32;
            let mut steps = 0u64;
            if range > 0 {
                for (i, &v) in block.iter().enumerate() {
                    // (0 the lightest, 1 the darkest, 2 to 7 the steps down from the one to the other.)
                    let down = (((most - v) as u32 * 14 + range) / (2 * range)) as u64;
                    steps |= (match down { 0 => 0, 7 => 1, n => n + 1 }) << (3 * i);
                }
            }
            out.extend([most, least]);
            out.extend(&steps.to_le_bytes()[..6]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every picture is there, a square that repeats: its edges go on where the other side begins.
    #[test]
    fn the_pictures_repeat() {
        for (nth, name) in NAMES.iter().enumerate() {
            let read = read(nth, false).unwrap();
            let (side, whole) = (read.side as usize, &read.levels[0]);
            assert!(side >= 1024 && read.levels.len() == side.ilog2() as usize - 1, "{name}");
            let step = |a: &dyn Fn(usize) -> u8, b: &dyn Fn(usize) -> u8| (0..side).map(|i| a(i).abs_diff(b(i)) as f64).sum::<f64>() / side as f64;
            let across = step(&|y| whole[y * side], &|y| whole[y * side + side - 1]);
            let inside = step(&|y| whole[y * side + side / 2], &|y| whole[y * side + side / 2 - 1]);
            let down = step(&|x| whole[x], &|x| whole[(side - 1) * side + x]);
            let within = step(&|x| whole[side / 2 * side + x], &|x| whole[(side / 2 - 1) * side + x]);
            assert!(across < inside * 1.8 + 1.5 && down < within * 1.8 + 1.5, "{name}: {across} against {inside}, {down} against {within}");
        }
        let towns = towns();
        assert!(towns.len() > 1000 && towns.iter().all(|t| t.iter().all(|v| (0.0..=1.0).contains(v))));
        assert!(towns.is_sorted_by(|a, b| a[2] >= b[2]), "the largest first");
    }

    /// Packed, a picture is the same to a few levels of its light, and half the size.
    #[test]
    fn packed_it_is_the_same_picture() {
        let wide = 64;
        let picture: Vec<u8> = (0..wide * wide).map(|i| { let (x, y) = (i % wide, i / wide); ((x * 3 + y * 2 + (x * y) % 7 * 4) % 256) as u8 }).collect();
        let packed = bc4(&picture, wide);
        assert_eq!(packed.len(), wide * wide / 2);
        for (i, block) in packed.chunks_exact(8).enumerate() {
            let (most, least) = (block[0] as f32, block[1] as f32);
            let steps = u64::from_le_bytes(std::array::from_fn(|k| if k < 6 { block[2 + k] } else { 0 }));
            for k in 0..16 {
                let code = (steps >> (3 * k) & 7) as f32;
                let v = match code as u32 { 0 => most, 1 => least, _ => ((8.0 - code) * most + (code - 1.0) * least) / 7.0 };
                let (x, y) = (i % (wide / 4) * 4 + k % 4, i / (wide / 4) * 4 + k / 4);
                assert!((v - picture[y * wide + x] as f32).abs() <= (most - least) / 14.0 + 0.51, "{v} for {} at {x}, {y}", picture[y * wide + x]);
            }
        }
        assert_eq!(bc4(&[7; 16], 4), [7, 7, 0, 0, 0, 0, 0, 0]);
        assert_eq!(halved(&[0, 2, 4, 6, 2, 4, 6, 8, 1, 1, 9, 9, 1, 1, 9, 9], 4), [2, 6, 1, 9]);
    }
}
