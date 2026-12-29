//! TA's view of the ground: the map's art is painted as the game's camera saw it, from the
//! south and above, so a place at height `h` shows `h / 2` pixels higher up the picture than
//! its z (the renderer looks the art up at `(x, z - h / 2)`). Painting a map's art therefore
//! means, for each pixel of a column, finding which ground the camera saw there.

use crate::field::Field;
use crate::wide;

/// The march's steps down a column (pixels), and how far north of the map it starts and south of
/// it ends.
const STEP: f32 = 0.5;
const BEFORE: usize = 160;
const AFTER: usize = 320;

/// For each art row of the columns `x0..x0 + width` (pixels), the ground seen there in TA's
/// view: its z and height, given the ground's height at any point (`height(x, z)`, pixels).
/// Marching from north to south, nearer (more southern) ground drawn over farther; ground
/// rising faster than two units a pixel towards the south faces away and is hidden. Rows
/// `0..rows`.
pub fn columns(height: impl Fn(f32, f32) -> f32, x0: usize, width: usize, rows: usize) -> Vec<Vec<(f32, f32)>> {
    let mut heights = vec![0.0; steps(rows)];
    (x0..x0 + width)
        .map(|x| {
            for (i, h) in heights.iter_mut().enumerate() {
                *h = height(x as f32 + 0.5, (i as f32 * STEP - BEFORE as f32).max(0.0));
            }
            march(&heights, rows)
        })
        .collect()
}

/// [`columns`] over a map's heights as the game draws them ([`Field::sample_tri`], a cell 16
/// pixels), a cell at a time.
pub fn columns_over(field: &Field, x0: usize, width: usize, rows: usize) -> Vec<Vec<(f32, f32)>> {
    let mut heights = vec![0.0; steps(rows)];
    (x0..x0 + width)
        .map(|x| {
            heights_down(field, (x as f32 + 0.5) / 16.0, &mut heights);
            march(&heights, rows)
        })
        .collect()
}

/// The steps of the march down a column of `rows` rows.
fn steps(rows: usize) -> usize {
    (rows + BEFORE + AFTER) * 2
}

/// The march's steps in a cell.
const IN_CELL: usize = 32;

wide! {
    /// The heights ([`Field::sample_tri`]) down column `x` (cells) at each step of the march: those
    /// before the map the first's.
    fn heights_down(field: &Field, x: f32, out: &mut [f32]) {
        let cx = x.floor();
        let tx = x - cx;
        let cx = cx as i64;
        let (before, on) = out.split_at_mut(BEFORE * 2);
        for (cz, out) in on.chunks_mut(IN_CELL).enumerate() {
            let cz = cz as i64;
            let (h00, h10, h01, h11) = (field.get(cx, cz), field.get(cx + 1, cz), field.get(cx, cz + 1), field.get(cx + 1, cz + 1));
            // Its two triangles: which lies where, each a value at the cell's north and a slope
            // down it (the terms added as `sample_tri` adds them).
            let steep = h00.max(h10).max(h01).max(h11) - h00.min(h10).min(h01).min(h11) >= 16.0 && (h10 - h01).abs() < (h00 - h11).abs();
            let (first, second) = if steep {
                ((h00 + (h10 - h00) * tx, h01 - h00), (h11 + (h01 - h11) * (1.0 - tx), h10 - h11))
            } else {
                ((h00 + (h10 - h00) * tx, h11 - h10), (h00 + (h11 - h01) * tx, h01 - h00))
            };
            for (i, out) in out.iter_mut().enumerate() {
                let tz = i as f32 / IN_CELL as f32;
                let in_first = if steep { tx + tz <= 1.0 } else { tx >= tz };
                let down = if steep { 1.0 - tz } else { tz };
                let (a, b) = (first.0 + first.1 * tz, second.0 + second.1 * down);
                *out = if in_first { a } else { b };
            }
        }
        before.fill(on.first().copied().unwrap_or(0.0));
    }
}

wide! {
    /// The ground seen at each of `rows` rows of a column, its heights at each step of the march
    /// `heights`.
    fn march(heights: &[f32], rows: usize) -> Vec<(f32, f32)> {
        let mut out = vec![(f32::NAN, 0.0f32); rows];
        let (mut pz, mut ph, mut prow) = (0.0f32, 0.0f32, f32::INFINITY);
        for (i, &h) in heights.iter().enumerate() {
            let z = i as f32 * STEP - BEFORE as f32;
            let row = z - h / 2.0;
            if row > prow {
                let (r0, r1) = (prow.ceil().max(0.0) as i64, (row.floor() as i64).min(rows as i64 - 1));
                for r in r0..=r1 {
                    let t = (r as f32 - prow) / (row - prow);
                    out[r as usize] = (pz + (z - pz) * t, ph + (h - ph) * t);
                }
            }
            (pz, ph, prow) = (z, h, row);
        }
        // (Rows the march never reached take the ground below them.)
        for r in (0..rows.saturating_sub(1)).rev() {
            if out[r].0.is_nan() {
                out[r] = out[r + 1];
            }
        }
        for r in 1..rows {
            if out[r].0.is_nan() {
                out[r] = out[r - 1];
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground at height 40 is seen 20 rows up; a step up hides nothing and shows its face.
    #[test]
    fn the_ground_is_seen_half_its_height_up_the_picture() {
        let cols = columns(|_, _| 40.0, 0, 1, 64);
        assert!((cols[0][10].0 - 30.5).abs() < 0.5 || (cols[0][10].0 - 30.0).abs() < 0.6, "{:?}", cols[0][10]);
        assert_eq!(cols[0][10].1, 40.0);
        // A wall rising 60 at z = 100 (facing the camera): rows 70..100 show its face.
        let cols = columns(|_, z| if z < 100.0 { 0.0 } else { 60.0 }, 0, 1, 160);
        assert!(cols[0][60].1 < 1.0, "the low ground before the wall: {:?}", cols[0][60]);
        assert!(cols[0][120].1 > 59.0, "the top beyond it: {:?}", cols[0][120]);
    }

    /// Columns seen over a map's heights a cell at a time are those seen height by height, to the
    /// bit: over plains, slopes and cliffs, to the map's edges and past them.
    #[test]
    fn columns_over_a_field_are_those_over_its_heights() {
        let mut seed = 0x1234_5678u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let (w, h) = (14, 21);
        for steepness in [3, 20, 200] {
            let mut field = Field::new(w, h, 0.0);
            for v in &mut field.data {
                *v = (next() % steepness) as f32;
            }
            // (Some of it level, corners alike in every way.)
            field.data[40..90].fill(37.0);
            let rows = h * 16;
            let bits = |cols: Vec<Vec<(f32, f32)>>| cols.into_iter().map(|c| c.into_iter().map(|(z, h)| (z.to_bits(), h.to_bits())).collect::<Vec<_>>()).collect::<Vec<_>>();
            let plain = bits(columns(|x, z| field.sample_tri(x / 16.0, z / 16.0), 0, w * 16, rows));
            assert!(plain == bits(columns_over(&field, 0, w * 16, rows)), "steps of {steepness}");
        }
    }
}
