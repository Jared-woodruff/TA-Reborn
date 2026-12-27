//! TA's camouflages repainted for Reborn's units, when the game loads, from the player's own
//! install (nothing of them is stored or shipped).
//!
//! TA painted each camouflage in a few paints over a few dozen texels, their edges dithered into
//! each other in the palette's shades. Enlarged as they are, the dither is static; smoothed, it
//! is an airbrush's smear, and the hull under it a toy's. Here each is painted again as a paint
//! shop would lay it on: its shades gathered into the few paints they stand for (`tones`), each
//! texel given the paint most of those round it wear, and the patches drawn large with edges
//! that are sharp and wander a little, as paint laid on with a brush and a spray gun has them.
//! The pattern, the hues and the lightness stay TA's (what the paints leave out of the broad
//! light over them is given back). And where TA laid a camouflage over plate work (the lines
//! between plates and their lit edges, a vent's slots: `plate_work`), that is drawn as TA drew it,
//! straight, by the enlargement every other paint has; a brush's edge would tear it.

use std::sync::LazyLock;

use ta_formats::image::IndexedImage;

use super::remaster::{Grid, Lab, SIZE, dist2, floor, snapped};

/// A camouflage painted again: its colour (Oklab), and how far each texel is of the plate work
/// under it (0 paint, 1 a line between plates, a vent), which has relief where the paint has none.
pub(super) struct Repaint {
    pub colour: Vec<Lab>,
    pub work: Vec<f32>,
}

/// Whether a texture is one of TA's camouflages, by its name (`ArmCam3a`, `CoCam10a`, `Juncam01`,
/// `descamo2`, `camob3`).
pub(super) fn is_one(name: &str) -> bool {
    name.to_ascii_lowercase().contains("cam")
}

/// How far apart two shades of a camouflage may be (Oklab) to be one paint, and the most paints
/// there are.
const TONE_APART: f32 = 0.045;
const MOST_TONES: usize = 16;
/// How strong a colour (Oklab chroma) is a lamp's or a sign's in a camouflage, where it is another
/// hue than the rest (the Core's yellows are as strong).
const VIVID: f32 = 0.12;

/// TA's palette has few browns and greys of a camouflage's: it dithered them from pinks, mint
/// greens and yellows, which the eye mixes. Each shade takes the hue that is seen where it is
/// used, the mean round its texels, as far as that is another hue than its own: the pinks go
/// into the brown they were for, and a khaki or a green laid in a patch of its own stays, as does
/// a lamp's red (no pink is as strong a colour: `VIVID`).
fn mix_hues(image: &IndexedImage, source: &Grid<Lab>, shade: &[usize; 256], shades: &mut [(Lab, u32)]) {
    const APART: (f32, f32) = (0.025, 0.055);
    const NEAR: [f32; 3] = [1.0, 0.8, 0.4];
    let (w, h) = (source.w as isize, source.h as isize);
    let mut seen = vec![[0.0f32; 2]; shades.len()];
    for (i, &p) in image.pixels.iter().enumerate() {
        let (x, y) = (i as isize % w, i as isize / w);
        let (mut mean, mut total) = ([0.0f32; 2], 0.0);
        for dy in -2..=2isize {
            for dx in -2..=2isize {
                if (0..w).contains(&(x + dx)) && (0..h).contains(&(y + dy)) {
                    let c = source.data[((y + dy) * w + x + dx) as usize];
                    let k = NEAR[dx.unsigned_abs()] * NEAR[dy.unsigned_abs()];
                    mean = [mean[0] + c[1] * k, mean[1] + c[2] * k];
                    total += k;
                }
            }
        }
        let seen = &mut seen[shade[usize::from(p)]];
        *seen = [seen[0] + mean[0] / total, seen[1] + mean[1] / total];
    }
    for ((lab, count), seen) in shades.iter_mut().zip(seen) {
        let seen = seen.map(|v| v / *count as f32);
        let apart = (seen[0] - lab[1]).hypot(seen[1] - lab[2]);
        let lamp = ((lab[1].hypot(lab[2]) - VIVID * 0.8) / (VIVID * 0.2)).clamp(0.0, 1.0);
        let t = ((apart - APART.0) / (APART.1 - APART.0)).clamp(0.0, 1.0) * (1.0 - lamp);
        let t = t * t * (3.0 - 2.0 * t);
        *lab = [lab[0], lab[1] + (seen[0] - lab[1]) * t, lab[2] + (seen[1] - lab[2]) * t];
    }
}

/// The paints of a camouflage: the two nearest of its shades are taken together, over and over,
/// while they are nearer than `TONE_APART`, small ones (a few specks) sooner than big ones. Each
/// shade's paint, and the paints. (`shades`: each shade's colour and how many texels wear it.)
fn tones(shades: &[(Lab, u32)]) -> (Vec<u8>, Vec<Lab>) {
    let total = shades.iter().map(|s| s.1).sum::<u32>().max(1) as f32;
    let mut colour: Vec<Lab> = shades.iter().map(|s| s.0).collect();
    let mut count: Vec<f32> = shades.iter().map(|s| s.1 as f32).collect();
    let mut of: Vec<usize> = (0..shades.len()).collect();
    let mut live: Vec<usize> = (0..shades.len()).collect();
    loop {
        let mut best = (f32::MAX, 0, 0);
        for (i, &a) in live.iter().enumerate() {
            for (j, &b) in live.iter().enumerate().skip(i + 1) {
                let size = (16.0 * count[a] * count[b] / ((count[a] + count[b]) * total)).sqrt().clamp(0.35, 1.6);
                let cost = dist2(colour[a], colour[b]).sqrt() * size;
                if cost < best.0 {
                    best = (cost, i, j);
                }
            }
        }
        if live.len() < 2 || (best.0 > TONE_APART && live.len() <= MOST_TONES) {
            break;
        }
        let (a, b) = (live[best.1], live.remove(best.2));
        let all = count[a] + count[b];
        colour[a] = std::array::from_fn(|k| (colour[a][k] * count[a] + colour[b][k] * count[b]) / all);
        count[a] = all;
        for t in &mut of {
            if *t == b {
                *t = a;
            }
        }
    }
    let place = |a: usize| live.iter().position(|&l| l == a).unwrap_or(0) as u8;
    (of.iter().map(|&a| place(a)).collect(), live.iter().map(|&a| colour[a]).collect())
}

/// A camouflage's paint as it is on a machine that has been out in the weather: matte and dusty,
/// its colour a little greyer, and the lightest patches (TA's pale yellows, which it picked for a
/// palette and a screen of 1997) brought down towards the rest of it (`middle`, its mean light).
fn weathered(c: Lab, middle: f32) -> Lab {
    const LIGHTEST: f32 = 0.55;
    const KEEP: f32 = 0.84;
    let over = (c[0] - middle - 0.06).max(0.0);
    [c[0] - over * (1.0 - LIGHTEST), c[1] * KEEP, c[2] * KEEP]
}

/// How far a line has to stand out of what is round it to be one, in a paint as light as this on the
/// whole: a texture's side in the shade has every line of its lit one, fainter.
fn stands_out(light: &Grid<f32>) -> f32 {
    let mean = light.data.iter().sum::<f32>() / light.data.len().max(1) as f32;
    0.05 * (mean / 0.5).clamp(0.5, 1.0)
}

/// One texel of a row (`along_x`) or of a column, and its place in the picture.
fn along(light: &Grid<f32>, along_x: bool) -> (usize, usize, impl Fn(usize, usize, isize) -> f32, impl Fn(usize, usize) -> usize) {
    let (w, h) = (light.w, light.h);
    let at = move |k: usize, row: usize, off: isize| {
        let (k, row) = (k as isize, row as isize + off);
        if along_x { light.at(k, row) } else { light.at(row, k) }
    };
    let index = move |k: usize, row: usize| if along_x { row * w + k } else { k * w + row };
    if along_x { (w, h, at, index) } else { (h, w, at, index) }
}

/// The straight lines of a paint: a texel or two wide, darker or lighter than what lies on both
/// sides of them all along. `runs`, for a row of so many texels: how long a line is at the least,
/// whether gaps of a texel pass, and how far it stands out.
fn lines<const RUNS: usize>(light: &Grid<f32>, runs: impl Fn(usize) -> [(usize, bool, f32); RUNS]) -> Vec<bool> {
    let mut lines = vec![false; light.w * light.h];
    for along_x in [true, false] {
        let (n, rows, at, index) = along(light, along_x);
        for (row, sign, wide) in (0..rows).flat_map(|row| [(1.0f32, 1isize), (1.0, 2), (-1.0, 1), (-1.0, 2)].map(|(sign, wide)| (row, sign, wide))) {
            // (How far it stands out of both sides, a texel wide, or two with the next row.)
            let out = |k: usize| {
                let here = (sign * at(k, row, 0)).min(sign * at(k, row, wide - 1));
                here - (sign * at(k, row, -1)).max(sign * at(k, row, wide))
            };
            for (least, gaps, far) in runs(n) {
                straight(n, least, gaps, |k| out(k) > far, &mut |from, to| {
                    for k in from..to {
                        lines[index(k, row)] = true;
                        if wide == 2 && row + 1 < rows {
                            lines[index(k, row + 1)] = true;
                        }
                    }
                });
            }
        }
    }
    lines
}

/// Whether TA painted a texture with plates of its own: it has straight lines, over a third of the
/// way across and more (a sheet of plain steel or a noise has none). See `plates::cuts`.
pub(super) fn has_plates(light: &Grid<f32>) -> bool {
    let far = stands_out(light) * 0.7;
    let of_lines = lines(light, |n| [((n * 3 / 8).max(8), true, far)]).iter().filter(|&&line| line).count();
    of_lines * 85 > light.w * light.h
}

/// The plate work TA painted a camouflage over, texel by texel: its lines, and those with the
/// straight edges of its bands. A line runs over an eighth of the picture and more, or, standing
/// out twice as far, half of that (a vent's slots). A band's edge is a step from one flat light to
/// another, most of the way across. The dots of a dither are neither, nor is a patch's edge or a
/// drip.
fn plate_work(light: &Grid<f32>) -> (Vec<bool>, Vec<bool>) {
    let (w, h) = (light.w, light.h);
    let least = stands_out(light);
    let lines = lines(light, |n| [((n / 8 + 2).max(6), true, least), ((n / 16).max(4), false, least * 2.0)]);
    let mut edges = vec![false; w * h];
    for along_x in [true, false] {
        let (n, rows, at, index) = along(light, along_x);
        for (row, sign) in (0..rows - 1).flat_map(|row| [(row, 1.0f32), (row, -1.0)]) {
            let step = |k: usize| {
                let up = sign * (at(k, row, 1) - at(k, row, 0));
                up > least && (at(k, row, 0) - at(k, row, -1)).abs() < up * 0.6 && (at(k, row, 2) - at(k, row, 1)).abs() < up * 0.6
            };
            straight(n, (n * 3 / 8).max(8), true, step, &mut |from, to| {
                for k in from..to {
                    edges[index(k, row)] = true;
                    edges[index(k, row + 1)] = true;
                }
            });
        }
    }
    // What lies between two of its lines (a vent's bars) is of it as well.
    let grid = Grid { w, h, data: lines.clone() };
    let work = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            let between = |dx: isize, dy: isize| [(1, 1), (1, 2), (2, 1)].iter().any(|&(a, b)| grid.at(x - a * dx, y - a * dy) && grid.at(x + b * dx, y + b * dy));
            lines[i] || edges[i] || between(1, 0) || between(0, 1)
        })
        .collect();
    (lines, work)
}

/// The stretches of a row of `n` texels where `on` holds for `least` of them and more, gaps of one
/// texel let pass where `gaps` says (a fifth of a stretch at the most: a dither's dots are no line).
fn straight(n: usize, least: usize, gaps: bool, on: impl Fn(usize) -> bool, found: &mut impl FnMut(usize, usize)) {
    let mut k = 0;
    while k < n {
        if !on(k) {
            k += 1;
            continue;
        }
        let (from, mut held) = (k, 0);
        while k < n && (on(k) || (gaps && k + 1 < n && on(k + 1))) {
            held += usize::from(on(k));
            k += 1;
        }
        if k - from >= least && held * 5 >= (k - from) * 4 {
            found(from, k);
        }
    }
}

/// A noise fixed once for all, in -1..1: how the edge of a coat of paint wanders (`x`, `y` in its
/// cells).
fn wander(x: f32, y: f32, which: u32) -> f32 {
    let (x0, y0) = (floor(x), floor(y));
    let hash = |i: i32, j: i32| {
        let mut h = (i as u32).wrapping_mul(0x8da6_b343) ^ (j as u32).wrapping_mul(0xd816_3841) ^ which.wrapping_mul(0xcb1a_b31f);
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
        ((h ^ (h >> 16)) >> 8) as f32 / 8_388_608.0 - 1.0
    };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - x0), ease(y - y0));
    let (i, j) = (x0 as i32, y0 as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(hash(i, j), hash(i + 1, j), tx), mix(hash(i, j + 1), hash(i + 1, j + 1), tx), ty)
}

/// How far each texel of a layer reads from its own place (in the layer's texels), the same for
/// every camouflage.
static WANDER: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
    let n = SIZE as usize;
    (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f32, (i / n) as f32);
            [0u32, 7].map(|s| wander(x / 9.0, y / 9.0, 11 + s) * 1.6 + wander(x / 3.9, y / 3.9, 12 + s) * 0.6)
        })
        .collect()
});

/// Cubic B-spline weights at `t` (0..1 between the middle two of four samples).
fn spline(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    let s = 1.0 - t;
    [s * s * s / 6.0, (4.0 - 6.0 * t2 + 3.0 * t3) / 6.0, (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) / 6.0, t3 / 6.0]
}

/// The camouflage `image` (its colours in `source`, brought up to its family's light by `stretch`:
/// see `remaster::snapped`) painted again at a layer's size. `None` where it is no smaller than a
/// layer: it needs none of this to be sharp.
pub(super) fn repainted(image: &IndexedImage, source: &Grid<Lab>, stretch: f32) -> Option<Repaint> {
    let n = SIZE as usize;
    let (w, h) = (source.w, source.h);
    if w >= n || h >= n || image.pixels.len() != w * h {
        return None;
    }
    // Its shades (as the picture comes to them), and each texel's paint.
    let mut shade = [usize::MAX; 256];
    let mut shades: Vec<(Lab, u32)> = Vec::new();
    for (&p, &lab) in image.pixels.iter().zip(&source.data) {
        let slot = &mut shade[usize::from(p)];
        if *slot == usize::MAX {
            *slot = shades.len();
            shades.push((lab, 0));
        }
        shades[*slot].1 += 1;
    }
    mix_hues(image, source, &shade, &mut shades);
    let (of, mut paints) = tones(&shades);
    let middle = shades.iter().zip(&of).map(|(s, &k)| paints[usize::from(k)][0] * s.1 as f32).sum::<f32>() / (w * h) as f32;
    paints.iter_mut().for_each(|p| *p = weathered(*p, middle));
    let first: Vec<u8> = image.pixels.iter().map(|&p| of[shade[usize::from(p)]]).collect();
    let (mut line, mut work) = plate_work(&Grid { w, h, data: source.data.iter().map(|c| c[0]).collect() });
    // (A lamp or a sign on it, small and in a colour of its own, is drawn as TA drew it too.)
    let hue = [1, 2].map(|k| source.data.iter().map(|c| c[k]).sum::<f32>() / (w * h) as f32);
    let lamp = |c: &Lab| c[1].hypot(c[2]) > VIVID && (c[1] - hue[0]).hypot(c[2] - hue[1]) > VIVID;
    if source.data.iter().filter(|c| lamp(c)).count() * 25 < w * h {
        for (i, _) in source.data.iter().enumerate().filter(|(_, c)| lamp(c)) {
            (line[i], work[i]) = (true, true);
        }
    }
    // Each texel the paint most of those round it wear (but the lines'), itself counting for more.
    const ROUND: [f32; 3] = [1.0, 0.607, 0.135];
    const ITSELF: f32 = 0.75;
    let mut worn = first.clone();
    for (i, worn) in worn.iter_mut().enumerate() {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        let mut share = [0.0f32; MOST_TONES];
        for dy in -2..=2isize {
            for dx in -2..=2isize {
                let j = (y + dy).clamp(0, h as isize - 1) as usize * w + (x + dx).clamp(0, w as isize - 1) as usize;
                if !line[j] {
                    share[usize::from(first[j])] += ROUND[dx.unsigned_abs()] * ROUND[dy.unsigned_abs()];
                }
            }
        }
        if !line[i] {
            share[usize::from(first[i])] += ITSELF;
        }
        if share.iter().any(|&s| s > 0.0) {
            *worn = (0..paints.len()).max_by(|&a, &b| share[a].total_cmp(&share[b]).then(b.cmp(&a))).unwrap_or(0) as u8;
        }
    }
    // What the paints left out of the broad light and hue over them (none of it a line's).
    let mut lost = Grid {
        w,
        h,
        data: (0..w * h)
            .map(|i| {
                let paint = paints[usize::from(worn[i])];
                if line[i] { [0.0; 3] } else { std::array::from_fn(|k| source.data[i][k] - paint[k]) }
            })
            .collect(),
    };
    for pass in 0..4 {
        let (dx, dy) = if pass % 2 == 0 { (1, 0) } else { (0, 1) };
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                let taps = [-2isize, -1, 0, 1, 2].map(|k| lost.at(x + dx * k, y + dy * k));
                std::array::from_fn(|c| taps.iter().zip([1.0, 4.0, 6.0, 4.0, 1.0]).map(|(t, k)| t[c] * k).sum::<f32>() / 16.0)
            })
            .collect();
        lost = Grid { w, h, data };
    }
    const GIVEN_BACK: f32 = 0.65;
    // Drawn large: at each texel's place, wandering a little, the paint with the strongest share
    // of those round it (a cubic B-spline's), blended into the next over the edge's last texel.
    const SHARP: f32 = 22.0;
    let (sx, sy) = (w as f32 / n as f32, h as f32 / n as f32);
    let mut colour: Vec<Lab> = Vec::with_capacity(n * n);
    for (i, off) in WANDER.iter().enumerate() {
        let (px, py) = (((i % n) as f32 + 0.5 + off[0]) * sx - 0.5, ((i / n) as f32 + 0.5 + off[1]) * sy - 0.5);
        let (x0, y0) = (floor(px), floor(py));
        let (wx, wy) = (spline(px - x0), spline(py - y0));
        let mut share = [0.0f32; MOST_TONES];
        let mut back = [0.0f32; 3];
        for (j, wyj) in wy.iter().enumerate() {
            let row = (y0 as isize - 1 + j as isize).clamp(0, h as isize - 1) as usize * w;
            for (k, wxk) in wx.iter().enumerate() {
                let at = row + (x0 as isize - 1 + k as isize).clamp(0, w as isize - 1) as usize;
                share[usize::from(worn[at])] += wxk * wyj;
                for c in 0..3 {
                    back[c] += lost.data[at][c] * wxk * wyj;
                }
            }
        }
        let most = share[..paints.len()].iter().copied().fold(0.0, f32::max);
        let (mut mixed, mut total) = ([0.0f32; 3], 0.0f32);
        for (paint, &s) in paints.iter().zip(&share) {
            let gap = (s - most) * SHARP;
            if gap > -6.0 {
                let k = gap.exp();
                total += k;
                for c in 0..3 {
                    mixed[c] += paint[c] * k;
                }
            }
        }
        colour.push(std::array::from_fn(|c| mixed[c] / total + back[c] * GIVEN_BACK));
    }
    // The plate work as TA drew it, in the same worn paint (its palette's pinks and greens in the
    // hues they were seen as): all of it to a line's edge, none a texel away.
    let mut covered = vec![0.0f32; n * n];
    if work.iter().any(|&w| w) {
        let work = Grid { w, h, data: work };
        for (i, covered) in covered.iter_mut().enumerate() {
            let (px, py) = (((i % n) as f32 + 0.5) * sx - 0.5, ((i / n) as f32 + 0.5) * sy - 0.5);
            let (x0, y0) = (floor(px), floor(py));
            let (tx, ty) = (px - x0, py - y0);
            let at = |dx: isize, dy: isize| f32::from(u8::from(work.at(x0 as isize + dx, y0 as isize + dy)));
            let near = (at(0, 0) * (1.0 - tx) + at(1, 0) * tx) * (1.0 - ty) + (at(0, 1) * (1.0 - tx) + at(1, 1) * tx) * ty;
            *covered = ((near - 0.1) / 0.3).clamp(0.0, 1.0);
        }
        let mixed = Grid { w, h, data: image.pixels.iter().zip(&source.data).map(|(&p, c)| { let hue = shades[shade[usize::from(p)]].0; [c[0], hue[1], hue[2]] }).collect() };
        let plain = snapped(&mixed, false, stretch, |i| covered[i] > 0.0);
        for ((c, plain), &k) in colour.iter_mut().zip(plain).zip(&covered).filter(|(_, k)| **k > 0.0) {
            let plain = weathered(plain, middle);
            *c = std::array::from_fn(|i| c[i] + (plain[i] - c[i]) * k);
        }
    }
    Some(Repaint { colour, work: covered })
}

#[cfg(test)]
mod tests {
    use super::super::remaster::to_lab;
    use super::*;

    /// A dark green, a khaki, a pink of the palette's (as TA dithered browns from), a line's black.
    const PAINTS: [[u8; 3]; 4] = [[62, 74, 44], [150, 142, 98], [168, 126, 128], [14, 14, 12]];

    fn picture(at: impl Fn(usize, usize) -> u8) -> (IndexedImage, Grid<Lab>) {
        let pixels: Vec<u8> = (0..32 * 32).map(|i| at(i % 32, i / 32)).collect();
        let data = pixels.iter().map(|&p| to_lab(PAINTS[usize::from(p)].map(|v| crate::util::srgb_to_linear(f32::from(v) / 255.0)))).collect();
        (IndexedImage { width: 32, height: 32, pixels, ..Default::default() }, Grid { w: 32, h: 32, data })
    }

    fn mean(colours: &[Lab]) -> Lab {
        colours.iter().fold([0.0; 3], |sum, c| std::array::from_fn(|k| sum[k] + c[k] / colours.len() as f32))
    }

    /// Two paints dithered into each other over their border: painted again they are two flat patches
    /// with an edge between them, each in its own colour, and the same again the next time.
    #[test]
    fn a_camouflage_is_a_few_flat_paints_with_edges() {
        let dithered = |x: usize, y: usize| if x < 13 || (x < 19 && (x + y) % 2 == 0) { 0u8 } else { 1 };
        let (image, source) = picture(dithered);
        let paint = repainted(&image, &source, 1.0).unwrap();
        let n = SIZE as usize;
        let light = |x: usize, y: usize| paint.colour[y * n + x][0];
        let (dark, pale) = (light(16, 64), light(112, 64));
        assert!((dark - source.data[0][0]).abs() < 0.03 && (pale - source.data[31][0]).abs() < 0.06, "{dark} {pale}");
        // (Of the 24 texels a row of dither was enlarged to, most are of one paint or the other.)
        let between = (0..n * n).filter(|&i| (0.25..0.75).contains(&((paint.colour[i][0] - dark) / (pale - dark)))).count();
        assert!(between < n * 8, "{} texels a row between the paints", between as f32 / n as f32);
        let again = repainted(&image, &source, 1.0).unwrap();
        assert!(paint.colour.iter().zip(&again.colour).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)));
        assert!(paint.work.iter().all(|&k| k == 0.0), "no plate work where TA painted none");
    }

    /// The pinks TA dithered into a green for want of a brown are the brown the eye saw.
    #[test]
    fn a_palettes_pink_is_seen_as_the_brown_it_was_for() {
        let (image, source) = picture(|x, y| if (x + 2 * y) % 5 == 0 { 2 } else { 0 });
        let paint = repainted(&image, &source, 1.0).unwrap();
        let pink = source.data[0];
        assert!(pink[1] > 0.04, "the dither's pink is one");
        let reddest = paint.colour.iter().map(|c| c[1]).fold(f32::MIN, f32::max);
        assert!(reddest < 0.02, "no pink is left ({reddest})");
        assert!((mean(&paint.colour)[0] - mean(&source.data)[0]).abs() < 0.03);
    }

    /// The straight lines TA painted through a camouflage, the gaps between plates and a vent's
    /// slots, stay straight and where they were; the edge of a patch, and a dark patch of the
    /// pattern, are none of them.
    #[test]
    fn plate_work_under_a_camouflage_stays_straight() {
        // (A line all across, a vent of five slots, a dark patch, on a khaki with a green side.)
        let green = |x: usize, y: usize| x < 11 + [0, 1, 3, 4, 3, 1][y / 3 % 6];
        let slot = |x: usize, y: usize| (20..29).contains(&x) && (18..27).contains(&y) && (y - 18) % 2 == 0;
        let patch = |x: usize, y: usize| (4..10).contains(&x) && (20..28).contains(&y);
        let (image, source) = picture(|x, y| if y == 12 || slot(x, y) || patch(x, y) { 3 } else if green(x, y) { 0 } else { 1 });
        let paint = repainted(&image, &source, 1.0).unwrap();
        let n = SIZE as usize;
        let light = |x: usize, y: usize| paint.colour[y * n + x][0];
        let black = source.data[12 * 32][0];
        // (Each of TA's texels is four of the layer's: the line's are rows 48 to 51.)
        assert!((0..n).all(|x| light(x, 49) < black + 0.08 && light(x, 50) < black + 0.08), "the line runs all across");
        assert!((0..n).all(|x| light(x, 45) > black + 0.1 && light(x, 54) > black + 0.1), "and is no wider than it was");
        for k in 0..5 {
            assert!((84..112).all(|x| light(x, 73 + k * 8) < black + 0.1), "slot {k} is open");
            assert!(k == 4 || (84..112).all(|x| light(x, 77 + k * 8) > black + 0.15), "a bar after slot {k}");
        }
        // (No plate work but round the line and the vent.)
        assert!((0..n * n).all(|i| paint.work[i] == 0.0 || (44..56).contains(&(i / n)) || ((76..120).contains(&(i % n)) && (68..112).contains(&(i / n)))));
    }

    /// Every camouflage of the installed game keeps its pattern (its light, texel for texel, goes the
    /// way TA painted it), its light on the whole and its hue, a little greyer.
    #[test]
    fn every_camouflage_keeps_its_pattern_its_light_and_its_hue() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let mut vfs = ta_vfs::Vfs::new();
        if !root.exists() || vfs.mount_game_dir(&root, "base").is_err() {
            eprintln!("no installed game; skipped");
            return;
        }
        let palette = ta_formats::image::Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let (mut seen, mut faults) = (0, Vec::new());
        for path in vfs.list("textures", Some("gaf"), false) {
            let Some(gaf) = vfs.read_opt(&path).and_then(|b| ta_formats::gaf::Gaf::parse(&b).ok()) else { continue };
            for entry in gaf.entries.iter().filter(|e| is_one(&e.name)) {
                let image = &entry.frames[0].image;
                let (w, h) = (image.width as usize, image.height as usize);
                let source = Grid { w, h, data: image.pixels.iter().map(|&p| to_lab(palette.rgb(p).map(|v| crate::util::srgb_to_linear(f32::from(v) / 255.0)))).collect() };
                let Some(paint) = repainted(image, &source, 1.0) else { continue };
                seen += 1;
                // (Each of TA's texels as the repaint has it: the mean of the layer's under it.)
                let n = SIZE as usize;
                let mut now = vec![([0.0f32; 3], 0.0f32); w * h];
                for (i, c) in paint.colour.iter().enumerate() {
                    let at = &mut now[(i / n) * h / n * w + (i % n) * w / n];
                    *at = (std::array::from_fn(|k| at.0[k] + c[k]), at.1 + 1.0);
                }
                let now: Vec<Lab> = now.into_iter().map(|(sum, k)| sum.map(|v| v / k.max(1.0))).collect();
                let (was_mean, now_mean) = (mean(&source.data), mean(&now));
                // (Its light over 3 x 3 texels: what the eye makes of the dither.)
                let seen_as = |data: &[Lab]| -> Vec<f32> {
                    let grid = Grid { w, h, data: data.iter().map(|c| c[0]).collect::<Vec<f32>>() };
                    (0..w * h).map(|i| (0..9).map(|k| grid.at((i % w) as isize + k % 3 - 1, (i / w) as isize + k / 3 - 1)).sum::<f32>() / 9.0).collect()
                };
                let (mut both, mut was, mut is) = (0.0f32, 0.0f32, 0.0f32);
                for (a, b) in seen_as(&source.data).into_iter().zip(seen_as(&now)) {
                    let (a, b) = (a - was_mean[0], b - now_mean[0]);
                    (both, was, is) = (both + a * b, was + a * a, is + b * b);
                }
                let alike = both / (was * is).sqrt().max(1e-6);
                let hue = (now_mean[1] - was_mean[1]).hypot(now_mean[2] - was_mean[2]);
                if alike < 0.75 || (now_mean[0] - was_mean[0]).abs() > 0.03 || hue > 0.02 {
                    faults.push(format!("{}: pattern {alike:.2}, light {:.3} -> {:.3}, hue off by {hue:.3}", entry.name, was_mean[0], now_mean[0]));
                }
            }
        }
        assert!(seen > 20, "{seen} camouflages");
        assert!(faults.is_empty(), "of {seen}:\n{}", faults.join("\n"));
    }
}
