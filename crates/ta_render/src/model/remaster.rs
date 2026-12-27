//! Reborn's paint: each of TA's unit textures redrawn at 128 texels a side from the player's own
//! install, when the game loads (nothing of it is stored or shipped). It is the paint's pattern and
//! colours, TA's; what the paint is made of and how it has worn (its grain, scratches, chips and
//! dirt) is laid over it by the shader, as fine on every face (material.rs, `war_paint` in
//! unit.wgsl).
//!
//! TA painted its textures small (most are 32 × 32) and dithered, and it painted their light in:
//! the same pattern comes lit and in shade (ArmCam3a to 3d, CorV04b to 04d), the faces turned
//! to the light given the bright one. Reborn lights its models itself, so a family's darker
//! variants are first brought half of the way up to its brighter ones (`family_gains`). Then the
//! palette's noise goes, its painted detail kept: flecks of other hues (pink, green and blue in a
//! khaki or a grey) take the hue round them, lone texels unlike all but one of their neighbours the
//! median round them (lines a texel wide, lamps and clusters of two texels and more stay), and
//! the dots of an ordered dither the mean of themselves and the shade round them. An
//! edge-keeping smoothing mixes the rest of the dither as the eye does, hues more than light,
//! and light more on neutral metal than on coloured paint (whose pattern it would wash out).
//! Then the texture is enlarged by palette snapping: a smooth enlargement gives each new texel
//! its rough colour, and that colour is drawn towards the nearest of the colours round it.
//! Edges come out crisp, thin panel lines survive, and the colours stay the artist's. TA's
//! camouflages are painted again instead, in the few paints they stand for (camouflage.rs). Its
//! ramps, a barrel's shading painted on, run evenly instead of in bands of the palette's shades
//! (`even_ramp`, `ramped`); its bare metals lose the palette's lavender for a cold steel
//! (`cold_steel`), its chrome the sky painted into it (`chromes`), its rust the pink it was mixed
//! from (`rusted`), its blues the purple they run out into (`blued`), its solar cells their frayed
//! edges (`even_bars`), a hovercraft's skirts the red row astray along one side (`unframed`). The
//! players' colours are matte, a little darker and greyer than TA's (`TEAM_GAIN`). The finest of
//! the paint's lines and spots (its panel lines, vents and studs) become a normal map, cut and
//! standing a little; its broad shades lie flat (`fine_relief`): a relief of those was a pillow
//! under every panel.

use std::sync::LazyLock;

use ta_formats::image::{IndexedImage, Palette};

use crate::util::{ByteSteps, after};

pub(super) const SIZE: u32 = 128;

/// TA painted its brightest metal with the light in it (chrome's sheen, white panels): lit by
/// Reborn as well, it would blow out to blank white. Above this luminance (linear) the paint's
/// light rises only by this share: TA's white comes out about as bright as sRGB 220.
const SHOULDER: (f32, f32) = (0.5, 0.42);

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// The paint (`w` by `h`, linear) with its brightest places brought down to the shoulder, each
/// texel by the light round it rather than by its own: the lines between white plates keep
/// their contrast, which a curve over each texel would press flat.
fn shouldered(paint: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    if paint.iter().all(|&c| luminance(c) <= SHOULDER.0) {
        return paint.to_vec();
    }
    // (The mean over a square of about a quarter of the picture, by sums over its rows and columns.)
    let mean = |src: Vec<f32>, across: bool| -> Vec<f32> {
        let (n, lines) = if across { (w, h) } else { (h, w) };
        let reach = (n / 8).max(1);
        let at = |line: usize, k: usize| if across { line * w + k } else { k * w + line };
        let mut out = vec![0.0; w * h];
        for line in 0..lines {
            for k in 0..n {
                let (from, to) = (k.saturating_sub(reach), (k + reach + 1).min(n));
                out[at(line, k)] = (from..to).map(|j| src[at(line, j)]).sum::<f32>() / (to - from) as f32;
            }
        }
        out
    };
    let light = mean(mean(paint.iter().map(|&c| luminance(c)).collect(), true), false);
    paint
        .iter()
        .zip(light)
        .map(|(&c, l)| {
            let k = if l <= SHOULDER.0 { 1.0 } else { (SHOULDER.0 + (l - SHOULDER.0) * SHOULDER.1) / l };
            c.map(|v| (v * k).min(1.0))
        })
        .collect()
}

/// TA's greys step from 235 to white with nothing between them but two pale pinks (255, 235, 243
/// and 255, 231, 255), which its dithers took for the grey that is missing: drawn smooth, a
/// hovercraft's skirts and a missile came out in pink enamel. Whether a colour is one of those; it
/// is read as that grey.
fn palest([r, g, b]: [u8; 3]) -> bool {
    r == 255 && g > 228 && b >= g
}

/// How bright the players' colours are drawn (linear), of TA's paint: TA picked them for its own
/// light, near the top of the range; lit by Reborn's sun they would sit on the tone curve's
/// shoulder, every face the same flat electric blue. A little lower, the light shapes them.
const TEAM_GAIN: f32 = 0.68;
/// TA's chrome (model.rs `BRUSHED`): it painted the sky's reflections into it, white on pale blue,
/// and Reborn's own sky is mirrored in it as well: a tank's skirts came out as ice. It is plain
/// steel here, which shows them by its light alone, so it is darker where TA's is blue: by this
/// share of its light for a colour (Oklab chroma) of one. Without it the Goliath's covers, a band
/// of white beside one of blue, were blank slabs.
const CHROME_BLUE: f32 = 2.2;
/// Its colour (Oklab, a share of its light), hardly any, and cold: the sky's own blue is in the
/// light on it (and unit.wgsl mirrors that sky in it half grey).
const CHROME_TINT: [f32; 2] = [-0.0113, -0.0118];
/// A tread's links (linear): the steel in their gaps, and on their worn tops.
const TREAD_STEEL: ([f32; 3], [f32; 3]) = ([0.012, 0.012, 0.011], [0.2, 0.19, 0.175]);
pub(super) const MIP_COUNT: u32 = 8;

/// A texture frame to remaster.
pub(super) struct Source<'a> {
    pub image: &'a IndexedImage,
    /// How much brighter to make it (linear light): towards its family's lit variants.
    pub gain: f32,
    pub kind: Kind,
}

/// What kind of paint a texture is, by its name and its frames: how Reborn draws it.
#[derive(Clone, Copy, Default)]
pub(super) struct Kind {
    pub roughness: f32,
    pub metallic: f32,
    /// Team colours, lights and animations: their paint kept exactly, flat, never smoothed (but
    /// for a light's that only `fades`).
    pub protected: bool,
    /// A player's colour: a little darker than TA painted it (`TEAM_GAIN`).
    pub team: bool,
    /// A track's tread (TA's `Tredside`): its links in the dark steel of Reborn's tracks, as on
    /// the sides the kit rebuilds (TA painted them a pale blue).
    pub tread: bool,
    /// One of TA's camouflages (`camouflage::is_one`): painted again in its few paints.
    pub camouflage: bool,
    /// TA's chrome: plain steel (`chromes`).
    pub chrome: bool,
    /// One of TA's ramps, by its name (`RAMPS` in model.rs): see `even_ramp`.
    pub ramp: bool,
    /// A solar collector's cells, by the name (`CELLS` in model.rs): see `even_bars`.
    pub cells: bool,
}

pub(super) struct SurfaceMaps {
    /// sRGB RGB, linear occlusion in alpha (1: the paint's own shadows are in its colour);
    /// largest mip first.
    pub color: Vec<Vec<u8>>,
    /// Linear: RG = tangent-space normal XY (128 flat), B = roughness, A = metallic.
    pub physical: Vec<Vec<u8>>,
}

pub(super) type Lab = [f32; 3];

pub(super) fn to_lab(c: [f32; 3]) -> Lab {
    let l = 0.412_221_47 * c[0] + 0.536_332_55 * c[1] + 0.051_445_99 * c[2];
    let m = 0.211_903_5 * c[0] + 0.680_699_5 * c[1] + 0.107_396_96 * c[2];
    let s = 0.088_302_46 * c[0] + 0.281_718_85 * c[1] + 0.629_978_7 * c[2];
    let (l, m, s) = (l.max(0.0).cbrt(), m.max(0.0).cbrt(), s.max(0.0).cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_lab(c: Lab) -> [f32; 3] {
    let l = c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2];
    let m = c[0] - 0.105_561_346 * c[1] - 0.063_854_17 * c[2];
    let s = c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        (4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s).clamp(0.0, 1.0),
        (-1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s).clamp(0.0, 1.0),
        (-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s).clamp(0.0, 1.0),
    ]
}

pub(super) fn dist2(a: Lab, b: Lab) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// A grid of colours with its size; reads past the edge take the edge's (TA's textures are
/// stretched over one face each, never tiled).
pub(super) struct Grid<T> {
    pub w: usize,
    pub h: usize,
    pub data: Vec<T>,
}

impl<T: Copy> Grid<T> {
    pub fn at(&self, x: isize, y: isize) -> T {
        self.data[y.clamp(0, self.h as isize - 1) as usize * self.w + x.clamp(0, self.w as isize - 1) as usize]
    }
}

/// A texel's eight neighbours.
fn around(grid: &Grid<Lab>, x: isize, y: isize) -> [Lab; 8] {
    let mut out = [[0.0f32; 3]; 8];
    let mut k = 0;
    for dy in -1..=1isize {
        for dx in -1..=1isize {
            if dx != 0 || dy != 0 {
                out[k] = grid.at(x + dx, y + dy);
                k += 1;
            }
        }
    }
    out
}

/// The median of each channel of `values`.
fn median<const N: usize>(values: [Lab; N]) -> Lab {
    std::array::from_fn(|i| {
        let mut v = values.map(|c| c[i]);
        v.sort_by(f32::total_cmp);
        if N % 2 == 1 { v[N / 2] } else { (v[N / 2 - 1] + v[N / 2]) * 0.5 }
    })
}

/// The palette's specks out of TA's paint, which enlarged would be blots, its painted details
/// kept. Flecks of other hues (pink, green and blue in a camouflage's khaki or a metal's grey):
/// a texel of a hue at most one of its neighbours shares, far from the hue round it, at about
/// the light round it and not vivid (not a lamp, which stands out brighter or in a strong
/// colour), takes the hue round it (its neighbours' median) and keeps its light. Then lone
/// texels, unlike all but one of their neighbours yet not far from them (noise, not a painted
/// light or rivet), take the median of the median across them, the median along the diagonals
/// and themselves (a hybrid median): the specks go, and lines a texel wide, straight or
/// stepped, stay, as do clusters of two texels and more.
fn despeckle(grid: &Grid<Lab>) -> Grid<Lab> {
    // How alike two hues are (chroma distance), how near the light round it a fleck is, and how
    // vivid a lamp is.
    const ALIKE: f32 = 0.05;
    const LIGHT: f32 = 0.1;
    const VIVID: f32 = 0.09;
    // How alike two colours are, and how far from the median round it a lone texel may be.
    const LONE: f32 = 0.06;
    const NOISE: f32 = 0.15;
    let hues = Grid {
        w: grid.w,
        h: grid.h,
        data: (0..grid.h)
            .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
            .map(|(x, y)| {
                let here = grid.at(x, y);
                let near = around(grid, x, y);
                let alike = near.iter().filter(|c| (c[1] - here[1]).hypot(c[2] - here[2]) < ALIKE).count();
                if alike > 1 {
                    return here;
                }
                let m = median(near);
                let fleck = (m[1] - here[1]).hypot(m[2] - here[2]) > 2.0 * ALIKE && (here[0] - m[0]).abs() < LIGHT && here[1].hypot(here[2]) < VIVID;
                if fleck { [here[0], m[1], m[2]] } else { here }
            })
            .collect(),
    };
    let data = (0..hues.h)
        .flat_map(|y| (0..hues.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            let here = hues.at(x, y);
            if around(&hues, x, y).iter().filter(|&&c| dist2(c, here) < LONE * LONE).count() > 1 {
                return here;
            }
            let across = median([here, hues.at(x - 1, y), hues.at(x + 1, y), hues.at(x, y - 1), hues.at(x, y + 1)]);
            let diagonal = median([here, hues.at(x - 1, y - 1), hues.at(x + 1, y - 1), hues.at(x - 1, y + 1), hues.at(x + 1, y + 1)]);
            let m = median([across, diagonal, here]);
            if dist2(m, here) < NOISE * NOISE { m } else { here }
        })
        .collect();
    Grid { w: hues.w, h: hues.h, data }
}

/// TA's ordered dither out (rows of dots through its metals' gradients, a checkerboard of two
/// shades): a texel unlike its two neighbours one way, which are alike, and not continued the
/// other way (a line a texel wide is) takes the mean of itself and them, as the eye mixes them.
fn dedither(grid: &Grid<Lab>) -> Grid<Lab> {
    // How alike two colours are, and how far a dot differs.
    const ALIKE: f32 = 0.05;
    const DIFFER: f32 = 0.02;
    let near = |a: Lab, b: Lab| dist2(a, b) < ALIKE * ALIKE;
    let apart = |a: Lab, b: Lab| dist2(a, b) > DIFFER * DIFFER;
    let mean = |values: &[Lab]| -> Lab { std::array::from_fn(|i| values.iter().map(|c| c[i]).sum::<f32>() / values.len() as f32) };
    let data = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            let here = grid.at(x, y);
            let (left, right, up, down) = (grid.at(x - 1, y), grid.at(x + 1, y), grid.at(x, y - 1), grid.at(x, y + 1));
            let across = near(left, right) && apart(left, here) && apart(right, here) && !near(up, here) && !near(down, here);
            let along = near(up, down) && apart(up, here) && apart(down, here) && !near(left, here) && !near(right, here);
            match (across, along) {
                (true, true) => mean(&[here, here, left, right, up, down]),
                (true, false) => mean(&[here, here, left, right]),
                (false, true) => mean(&[here, here, up, down]),
                (false, false) => here,
            }
        })
        .collect();
    Grid { w: grid.w, h: grid.h, data }
}

/// An edge-keeping smoothing (bilateral): each texel averages with its neighbours as far as
/// they are alike, so the dither goes and the edges between colours stay. Alike in their light
/// above all: the palette dithers hues together (a sandstone of khaki, pink and yellow texels),
/// and those it mixes as the eye does, while the light and shade TA painted (camouflage, panel
/// lines, mortar) stay. On neutral paint (TA's metals, their gradients dithered) it reaches
/// further in light than on coloured paint, whose camouflage it would wash out.
fn smooth(grid: &Grid<Lab>, stretch: f32) -> Grid<Lab> {
    // The range of light (Oklab) on neutral paint and on coloured paint, and the chroma round a
    // texel from which it counts as coloured; and the range of hue.
    let neutral: f32 = 0.025 * stretch;
    let coloured: f32 = 0.022 * stretch;
    const CHROMA: (f32, f32) = (0.02, 0.05);
    const HUE: f32 = 0.11;
    let range: Vec<f32> = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            let chroma = |c: Lab| c[1].hypot(c[2]);
            let local = (around(grid, x, y).iter().map(|&c| chroma(c)).sum::<f32>() + chroma(grid.at(x, y))) / 9.0;
            let t = ((local - CHROMA.0) / (CHROMA.1 - CHROMA.0)).clamp(0.0, 1.0);
            neutral + (coloured - neutral) * t * t * (3.0 - 2.0 * t)
        })
        .collect();
    let mut cur = grid.data.clone();
    for _ in 0..2 {
        let src = Grid { w: grid.w, h: grid.h, data: cur };
        cur = (0..grid.h)
            .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
            .map(|(x, y)| {
                let here = src.at(x, y);
                let r = range[y as usize * grid.w + x as usize];
                let (mut acc, mut total) = ([0.0f32; 3], 0.0f32);
                for dy in -1..=1isize {
                    for dx in -1..=1isize {
                        let c = src.at(x + dx, y + dy);
                        let light = (c[0] - here[0]).powi(2) / (2.0 * r * r);
                        let hue = ((c[1] - here[1]).powi(2) + (c[2] - here[2]).powi(2)) / (2.0 * HUE * HUE);
                        let w = (-((dx * dx + dy * dy) as f32) * 0.5 - light - hue).exp();
                        for k in 0..3 {
                            acc[k] += c[k] * w;
                        }
                        total += w;
                    }
                }
                acc.map(|v| v / total)
            })
            .collect();
    }
    Grid { w: grid.w, h: grid.h, data: cur }
}

/// TA's metal ramps (a barrel's or a pod's chrome): bands of the palette's shades stepping one
/// way, each a few texels wide and toothed into the next by its dither, which palette snapping
/// would draw back into its steps, stripes each with a ridge in the relief. Where the light round
/// a texel only climbs or only falls (along either way, over nine texels, each the mean of five
/// side by side so that the teeth do not count), in steps no bigger than one or two of the
/// palette's shades, on both sides of it (a ramp goes on; the edge of a patch of paint is one
/// step, flat beyond), and no line runs along it, it is a ramp: the bands are evened out (each
/// texel the mean of the 5 x 5 round it) and the enlargement keeps its smooth colour there. A
/// line a texel wide, an edge (a big step) and flat paint are none. The grid evened out, and
/// where it ramps.
fn deband(grid: &Grid<Lab>, stretch: f32) -> (Grid<Lab>, Vec<f32>) {
    // Steps a ramp may take (Oklab lightness), a reversal it may not, how far it must go on
    // each side of a texel; and how much a line along it stands out, at least, over five texels
    // of its length. (Of TA's own light: `stretch` as much as its variant was brought up.)
    let [step, back, rise, line_out] = [0.07, 0.004, 0.012, 0.018].map(|v| v * stretch);
    // (Sums of five texels in a row, along x and along y.)
    let five = |dx: isize, dy: isize| Grid {
        w: grid.w,
        h: grid.h,
        data: (0..grid.w * grid.h).map(|i| (-2..=2isize).map(|k| grid.at((i % grid.w) as isize + k * dx, (i / grid.w) as isize + k * dy)[0]).sum::<f32>() / 5.0).collect::<Vec<f32>>(),
    };
    let (along_x, along_y) = (five(1, 0), five(0, 1));
    // (A ramp climbing along `(dx, dy)`: `side` holds the means across it, `line` those along it.)
    let way = |x: isize, y: isize, dx: isize, dy: isize, side: &Grid<f32>, line: &Grid<f32>| -> (bool, bool) {
        let l: [f32; 9] = std::array::from_fn(|k| side.at(x + dx * (k as isize - 4), y + dy * (k as isize - 4)));
        let d: [f32; 8] = std::array::from_fn(|k| l[k + 1] - l[k]);
        let monotonic = d.iter().all(|&v| v >= -back) || d.iter().all(|&v| v <= back);
        let across: [f32; 5] = std::array::from_fn(|k| line.at(x + dy * (k as isize - 2), y + dx * (k as isize - 2)));
        let spread = across.iter().copied().fold(f32::MIN, f32::max) - across.iter().copied().fold(f32::MAX, f32::min);
        let calm = monotonic && spread <= line_out && d.iter().all(|v| v.abs() <= step);
        (calm, calm && (l[4] - l[0]).abs() >= rise && (l[8] - l[4]).abs() >= rise)
    };
    // (Calm: a ramp may pass here; going on: it does, both sides. A band's first and last texels
    // see one side flat: calm texels near one where it goes on are the ramp too.)
    let (calm, going): (Vec<bool>, Vec<bool>) = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            let ((calm_x, rise_x), (calm_y, rise_y)) = (way(x, y, 1, 0, &along_y, &along_x), way(x, y, 0, 1, &along_x, &along_y));
            (calm_x || calm_y, rise_x || rise_y)
        })
        .unzip();
    let going = Grid { w: grid.w, h: grid.h, data: going };
    let ramp: Vec<f32> = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| (calm[y as usize * grid.w + x as usize] && (-2..=2isize).any(|dy| (-2..=2isize).any(|dx| going.at(x + dx, y + dy)))) as u8 as f32)
        .collect();
    let data = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            if ramp[y as usize * grid.w + x as usize] == 0.0 {
                return grid.at(x, y);
            }
            let mut acc = [0.0f32; 3];
            for dy in -2..=2isize {
                for dx in -2..=2isize {
                    let c = grid.at(x + dx, y + dy);
                    for k in 0..3 {
                        acc[k] += c[k] / 25.0;
                    }
                }
            }
            acc
        })
        .collect();
    (Grid { w: grid.w, h: grid.h, data }, ramp)
}

/// TA's ramps (`metal1a` to `3d`, `glass1` to `3`, `noise6a` to `6d`, `graynoise1` to `5`, a
/// player's `Solgradb`): a barrel's or a plate's shading painted on, every row of it one shade
/// (every column of `noise6`'s), most dithered into the next, so a band's edge is a row of teeth:
/// enlarged, notches standing in the relief, as if the metal were torn paper. Where the eighths of
/// each row have the row's own mean (a dither's have, on the whole, to `EVEN`; a picture's, a mod's
/// under the same name, have not), every row's mean, the shade the eye mixed, and whether they are
/// rows; none where it is no ramp.
fn even_ramp(grid: &Grid<Lab>) -> Option<(Vec<Lab>, bool)> {
    const EVEN: f32 = 0.022;
    let (w, h) = (grid.w, grid.h);
    if w < 8 || h < 8 {
        return None;
    }
    // (How far the eighths of the lines are from their own line's mean, and those means: of the
    // rows, each `w` texels a step of 1 apart, then of the columns.)
    let lines = |count: usize, long: usize, next: usize, step: usize| -> (f32, Vec<Lab>) {
        let mean = |line: usize, from: usize, to: usize| -> Lab {
            let mut sum = [0.0f32; 3];
            for c in (from..to).map(|k| grid.data[line * next + k * step]) {
                for k in 0..3 {
                    sum[k] += c[k];
                }
            }
            sum.map(|v| v / (to - from) as f32)
        };
        let means: Vec<Lab> = (0..count).map(|line| mean(line, 0, long)).collect();
        let off: f32 = means.iter().enumerate().map(|(line, &whole)| (0..8).map(|k| dist2(mean(line, k * long / 8, (k + 1) * long / 8), whole).sqrt()).sum::<f32>()).sum();
        (off / (count * 8) as f32, means)
    };
    let ((across, rows), (down, columns)) = (lines(h, w, w, 1), lines(w, h, 1, w));
    if across.min(down) > EVEN {
        return None;
    }
    Some(if across <= down { (rows, true) } else { (columns, false) })
}

/// A ramp's lines (see `even_ramp`) enlarged to SIZE × SIZE as what its bands of the palette's
/// shades stand for, one even run: each band has its shade at its middle, and from one band's
/// middle to the next's it goes from the one to the other (evened over two of TA's texels each way:
/// a row dithered from two shades lies between its neighbours by the dots it happened to get).
fn ramped(lines: &[Lab], rows: bool) -> Vec<Lab> {
    // (Lines as alike as this are one band.)
    const ONE: f32 = 0.002;
    let n = SIZE as usize;
    let mut bands: Vec<(f32, Lab)> = Vec::new();
    let mut from = 0;
    for k in 1..=lines.len() {
        if k == lines.len() || dist2(lines[k], lines[from]) > ONE * ONE {
            bands.push(((from + k) as f32 * 0.5, lines[from]));
            from = k;
        }
    }
    let run: Vec<Lab> = (0..n)
        .map(|k| {
            let at = (k as f32 + 0.5) * lines.len() as f32 / n as f32;
            let next = bands.partition_point(|&(middle, _)| middle <= at);
            let ((a, before), (b, after)) = (bands[next.saturating_sub(1)], bands[next.min(bands.len() - 1)]);
            let t = if b > a { (at - a) / (b - a) } else { 0.0 };
            std::array::from_fn(|c| before[c] + (after[c] - before[c]) * t)
        })
        .collect();
    let reach = (2 * n / lines.len()).clamp(1, 16);
    let shades: Vec<Lab> = (0..n)
        .map(|k| {
            // (No further than the ramp's nearer end: it ends in the shade it ends in.)
            let reach = reach.min(k).min(n - 1 - k);
            let near = &run[k - reach..=k + reach];
            std::array::from_fn(|c| near.iter().map(|shade| shade[c]).sum::<f32>() / near.len() as f32)
        })
        .collect();
    (0..n * n).map(|i| shades[if rows { i / n } else { i % n }]).collect()
}

/// A feature's painting in TA's palette (a tree, a rock, a ruin) calmed as the units' paint is
/// before it is enlarged, its size kept: flecks of other hues take the hue round them (see
/// `despeckle`), and an edge-keeping smoothing mixes the rest of the dither as the eye does,
/// hues more than light (see `smooth`), so magnified (TA's camera zoomed in, a ruin before a
/// low camera) it is shading and colour, not static of palette colours. Its painted texels
/// (alpha 128 or more) only, among themselves. `rgba`: sRGB.
pub(crate) fn calm_sprite(w: usize, h: usize, rgba: &mut [u8]) {
    use rayon::prelude::*;
    // (As the units' paint, but further: a painting's dither is its noise, not a camouflage.)
    const ALIKE: f32 = 0.05;
    const LIGHT: f32 = 0.1;
    const VIVID: f32 = 0.09;
    const RANGE: (f32, f32) = (0.07, 0.05);
    const CHROMA: (f32, f32) = (0.02, 0.05);
    const HUE: f32 = 0.2;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }
    let lut = crate::util::srgb_to_linear_lut();
    let painted: Vec<bool> = (0..w * h).map(|i| rgba[i * 4 + 3] >= 128).collect();
    let lab: Vec<Lab> = (0..w * h).map(|i| to_lab([0, 1, 2].map(|k| lut[rgba[i * 4 + k] as usize]))).collect();
    // A texel's painted neighbours (their indices, and how many), and itself last.
    let around = |i: usize| -> ([usize; 9], usize) {
        let (x, y) = (i % w, i / w);
        let mut out = [0usize; 9];
        let mut n = 0;
        for ny in y.saturating_sub(1)..(y + 2).min(h) {
            for nx in x.saturating_sub(1)..(x + 2).min(w) {
                let j = ny * w + nx;
                if j != i && painted[j] {
                    out[n] = j;
                    n += 1;
                }
            }
        }
        out[n] = i;
        (out, n)
    };
    // Flecks of other hues, and how far in light the smoothing reaches round each texel.
    let (lab, range): (Vec<Lab>, Vec<f32>) = (0..w * h)
        .into_par_iter()
        .with_min_len(256)
        .map(|i| {
            let here = lab[i];
            if !painted[i] {
                return (here, RANGE.0);
            }
            let (near, n) = around(i);
            let near = &near[..n];
            let chroma = (near.iter().map(|&j| lab[j][1].hypot(lab[j][2])).sum::<f32>() + here[1].hypot(here[2])) / (n + 1) as f32;
            let t = ((chroma - CHROMA.0) / (CHROMA.1 - CHROMA.0)).clamp(0.0, 1.0);
            let range = RANGE.0 + (RANGE.1 - RANGE.0) * t * t * (3.0 - 2.0 * t);
            if n < 5 {
                return (here, range);
            }
            let alike = near.iter().filter(|&&j| (lab[j][1] - here[1]).hypot(lab[j][2] - here[2]) < ALIKE).count();
            let middle = |k: usize| {
                let mut v = [0.0f32; 8];
                for (slot, &j) in v.iter_mut().zip(near) {
                    *slot = lab[j][k];
                }
                v[..n].sort_by(f32::total_cmp);
                v[n / 2]
            };
            let m = [middle(0), middle(1), middle(2)];
            let fleck = alike <= 2 && (m[1] - here[1]).hypot(m[2] - here[2]) > 2.0 * ALIKE && (here[0] - m[0]).abs() < LIGHT && here[1].hypot(here[2]) < VIVID;
            (if fleck { [here[0], m[1], m[2]] } else { here }, range)
        })
        .unzip();
    // The edge-keeping smoothing.
    let mut lab = lab;
    for _ in 0..3 {
        let src = lab;
        lab = (0..w * h)
            .into_par_iter()
            .with_min_len(256)
            .map(|i| {
                let here = src[i];
                if !painted[i] {
                    return here;
                }
                let (near, n) = around(i);
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                let (mut acc, mut total) = ([0.0f32; 3], 0.0f32);
                for &j in &near[..=n] {
                    let c = src[j];
                    let (dx, dy) = ((j % w) as isize - x, (j / w) as isize - y);
                    let light = (c[0] - here[0]).powi(2) / (2.0 * range[i] * range[i]);
                    let hue = ((c[1] - here[1]).powi(2) + (c[2] - here[2]).powi(2)) / (2.0 * HUE * HUE);
                    let weight = (-((dx * dx + dy * dy) as f32) * 0.5 - light - hue).exp();
                    for k in 0..3 {
                        acc[k] += c[k] * weight;
                    }
                    total += weight;
                }
                acc.map(|v| v / total)
            })
            .collect();
    }
    for i in (0..w * h).filter(|&i| painted[i]) {
        let c = from_lab(lab[i]);
        for k in 0..3 {
            rgba[i * 4 + k] = crate::util::linear_to_srgb(c[k]);
        }
    }
}

/// What a grey paint's steel is, by the colour it has on the whole: its hue (a direction in Oklab),
/// how much of the paint's own colour it has, and that up to how much.
struct Steel {
    hue: [f32; 2],
    share: f32,
    most: f32,
}

impl Steel {
    /// Of a paint whose colours come to `a` and `b` on the whole. Where that is lavender, the
    /// palette's cast and not the artist's (its lightest greys), steel's own hue, a cold blue-grey,
    /// and little of it. Where it is a blue, the artist meant one (a Peewee's visor and its guns of
    /// blued steel, `metal1b`; the sky in the Core's polished steel, `glass2`): most of it, half of
    /// the way to steel's hue.
    fn of(a: f32, b: f32) -> Steel {
        const HUE: [f32; 2] = [-0.47, -0.883];
        // (Blue up to 267 degrees, lavender from 278.)
        let chroma = a.hypot(b).max(1e-5);
        let blue = 1.0 - ((a / chroma + 0.06) / 0.2).clamp(0.0, 1.0);
        let hue = [HUE[0] + (a / chroma - HUE[0]) * 0.5 * blue, HUE[1] + (b / chroma - HUE[1]) * 0.5 * blue];
        let length = hue[0].hypot(hue[1]).max(1e-5);
        Steel { hue: hue.map(|v| v / length), share: 0.42 + 0.38 * blue, most: 0.02 + 0.025 * blue }
    }

    /// A colour of that paint in it, its light kept.
    fn colour(&self, c: Lab) -> Lab {
        let tint = (c[1].hypot(c[2]) * self.share).min(self.most);
        [c[0], self.hue[0] * tint, self.hue[1] * tint]
    }
}

/// A colour of TA's chrome as the steel it is here (`CHROME_BLUE`, `CHROME_TINT`).
fn chromes(c: Lab) -> Lab {
    let light = c[0] * (1.0 - (c[1].hypot(c[2]) * CHROME_BLUE).min(1.0));
    [light, light * CHROME_TINT[0], light * CHROME_TINT[1]]
}

/// A row along a picture's edge in a red or a maroon that nothing beside it has: a slip of the tools
/// TA's textures were made with, as the violet ones are that `mend_edges` in model.rs mends for both
/// styles. The grey skirts of the Arm's hovercraft (ArmHov01 to 07) have one, a maroon line down the
/// end of each. Its texels take the colours of the row inside it, if they are most of it. (Enhanced
/// Classic keeps it, as TA drew it.)
fn unframed(paint: &mut Grid<Lab>) {
    const RED: f32 = 0.03;
    let (w, h) = (paint.w, paint.h);
    if w < 4 || h < 4 {
        return;
    }
    // Each side: its first texel, the way along it, the way in, how long it is.
    for (first, along, inwards, len) in [(0, 1, w as isize, w), ((h - 1) * w, 1, -(w as isize), w), (0, w, 1, h), (w - 1, w, -1, h)] {
        let side: Vec<(usize, usize)> = (0..len).map(|k| (first + k * along, (first + k * along).wrapping_add_signed(inwards))).collect();
        let red = |i: usize| paint.data[i][1];
        let stray: Vec<(usize, usize)> = side.iter().copied().filter(|&(edge, inside)| red(edge) > RED && red(edge) - red(inside) > RED).collect();
        // (A stripe of TA's is broader than a row; a fleck or two inside it is no stripe.)
        if stray.len() * 2 < len || side.iter().filter(|&&(_, inside)| red(inside) > RED).count() * 2 > len {
            continue;
        }
        for (edge, inside) in stray {
            paint.data[edge] = paint.data[inside];
        }
    }
}

/// TA's rust: its palette has no ramp of it, and a girder in rust (ArmBui2b, a battleship's tower)
/// is a pink and a khaki dithered into each other, which the eye mixed to a dull brown. Drawn crisp
/// the pink was flesh, and turned to rust alone, beside the khaki, an orange. Where a paint is
/// reddish on the whole (this much of its light is colour, its mean hue between a red's and an
/// orange's), its colours are drawn together round old rust's hue instead, as strong as they came to
/// mixed, and a little darker. A paint with a red in it as strong as a sign's (`SIGN` of its light:
/// the Core's stripes on grey steel, 0.38 and more; no girder's is over 0.31) is no rust, and its
/// duller reds are that one's shades.
fn rusted(paint: &mut [Lab]) {
    const COLOURED: f32 = 0.04;
    const SIGN: f32 = 0.35;
    // (Old rust's hue, at 62 degrees in Oklab; how much of what sets a texel apart from it is left;
    // and how much darker rust is than the paint it ate.)
    const RUST: [f32; 2] = [0.469, 0.883];
    const APART: f32 = 0.42;
    const DARKER: f32 = 0.1;
    let count = paint.len().max(1) as f32;
    let [light, a, b] = [0, 1, 2].map(|k| paint.iter().map(|c| c[k]).sum::<f32>() / count);
    let chroma = a.hypot(b);
    if chroma < light * COLOURED || a.min(b) < chroma * 0.26 || paint.iter().any(|c| c[1].hypot(c[2]) > c[0].max(0.12) * SIGN) {
        return;
    }
    // (Of the coloured texels, not of the greys among them: how strong a colour they come to together,
    // of their light.)
    let coloured = |c: &Lab| ((c[1].hypot(c[2]) - 0.02) / 0.02).clamp(0.0, 1.0);
    let [light, a, b] = [0, 1, 2].map(|k| paint.iter().map(|c| c[k] * coloured(c)).sum::<f32>());
    let (strong, together) = (a.hypot(b) / light.max(1e-5), a.hypot(b).max(1e-5));
    for c in paint {
        // (Within some 80 degrees of that mean, a khaki too: no lamp's green or blue.)
        let like = (c[1] * a + c[2] * b) / (c[1].hypot(c[2]) * together).max(1e-6);
        let t = coloured(c) * (like / 0.15).clamp(0.0, 1.0);
        let rust = RUST.map(|v| v * strong * c[0]);
        *c = [c[0] * (1.0 - DARKER * t), c[1] + (rust[0] - c[1]) * (1.0 - APART) * t, c[2] + (rust[1] - c[2]) * (1.0 - APART) * t];
    }
}

/// The shades of TA's blues: past its darkest and its lightest the palette goes on in purples, and
/// a solar collector's cells (`CorSol1a`, `coresolar01a`), straight bars of blue, run out into them at
/// their edges. Taken for flecks those went black, and the bars tapered like drips. In a paint blue
/// on this much of it (`CorV06a`'s small screens are on an eighth, and keep their purple glow), and on
/// more than is purple, the purples take that blue's hue, their light and how strong they are kept.
fn blued(paint: &mut [Lab]) {
    const BLUE: f32 = 0.15;
    // (How far to purple a cool colour lies: its red against its blue, in Oklab.)
    let lean = |c: &Lab| c[1] / -c[2];
    let is_blue = |c: &Lab| c[2] < -0.03 && lean(c) < 0.1;
    let is_purple = |c: &Lab| c[2] < -0.025 && lean(c) > 0.15;
    let blues = paint.iter().filter(|c| is_blue(c)).count();
    if (blues as f32) < paint.len() as f32 * BLUE || blues < paint.iter().filter(|c| is_purple(c)).count() {
        return;
    }
    let [a, b] = [1, 2].map(|k| paint.iter().filter(|c| is_blue(c)).map(|c| c[k]).sum::<f32>());
    let hue = [a / a.hypot(b), b / a.hypot(b)];
    for c in paint.iter_mut().filter(|c| is_purple(c)) {
        let (chroma, purple) = (c[1].hypot(c[2]), ((lean(c) - 0.15) / 0.1).min(1.0));
        *c = [c[0], c[1] + (hue[0] * chroma - c[1]) * purple, c[2] + (hue[1] * chroma - c[2]) * purple];
    }
}

/// A solar collector's cells: straight bars down the texture, their edges frayed by the dither
/// (their colour first made one blue, `blued`). Each texel becomes the mean of those above and below
/// it that are like it, twice over, so a bar is even down its length. The grey frames across them
/// (a row with hardly a blue in it) are dithered too, one texel in five light, which enlarged were
/// stitches: their texels take the mean along the row instead, but for a sun's glint on it.
fn even_bars(paint: &mut Grid<Lab>) {
    const FRAME: f32 = 0.125;
    // How far each way texels are gathered, and how alike they are in light and in hue.
    const OF_FRAME: (usize, f32, f32) = (10, 0.35, 1.0);
    const OF_BAR: (usize, f32, f32) = (6, 0.08, 0.025);
    let (w, h) = (paint.w.max(1), paint.h);
    let frame: Vec<bool> = paint.data.chunks_exact(w).map(|row| (row.iter().filter(|c| c[2] < -0.03).count() as f32) < w as f32 * FRAME).collect();
    for _ in 0..2 {
        paint.data = (0..paint.data.len())
            .map(|i| {
                let (here, framed) = (paint.data[i], frame[i / w]);
                let ((reach, light, hue), at, len, step) = if framed { (OF_FRAME, i % w, w, 1) } else { (OF_BAR, i / w, h, w) };
                let (mut acc, mut total) = ([0.0f32; 3], 0.0f32);
                // (A bar goes on past a frame, which is no part of it.)
                for k in (at.saturating_sub(reach)..(at + reach + 1).min(len)).filter(|&k| framed || !frame[k]) {
                    let c = paint.data[i + k * step - at * step];
                    let off = (k as f32 - at as f32) / reach as f32;
                    let unlike = (c[0] - here[0]).powi(2) / (2.0 * light * light) + ((c[1] - here[1]).powi(2) + (c[2] - here[2]).powi(2)) / (2.0 * hue * hue);
                    let near = (-2.5 * off * off - unlike).exp();
                    for k in 0..3 {
                        acc[k] += c[k] * near;
                    }
                    total += near;
                }
                acc.map(|v| v / total)
            })
            .collect();
    }
}

/// TA's bare metal, painted lit: a palette with few true greys, whose light greys lean lavender,
/// and blotches of painted sheen (the Arm ships' hulls, light plates of it, read as lavender
/// marble or ice once Reborn's sun and sky light them too). Paint that is grey on the whole with
/// that cool cast (its mean chroma low, its mean hue towards blue; `n` texels a side) becomes cold
/// steel: its cool texels turn from lavender to steel's own blue-grey, little of it, or keep most of
/// a blue (`Steel::of`), and its soft painted sheen (what of it a blur over a twenty-fourth of it
/// rises above the mean) goes by half; its light and its fine detail (rivets, lines, edges) stay.
/// In a paint that is lavender as a whole (`Arm02b`, the Arm ships' plates) the purples dithered
/// into it go with it, strong as they are.
/// Camouflage (olive, khaki: warm), rust, signs and coloured metals keep their colours.
fn cold_steel(lab: Vec<Lab>, n: usize) -> Vec<Lab> {
    const GREY: (f32, f32) = (0.055, 0.09);
    const COOL: f32 = 0.012;
    const SHEEN: f32 = 0.5;
    // (A colour as strong as this in it is a colour: a solar collector's cells, a lamp. So is a
    // violet clear of lavender, how far it leans from blue to red, at half that strength: a Core
    // aircraft plant's lit windows, `etch02`, thinned by the dither. The purples in the dark
    // shades are weaker yet, and are the steel's.)
    const STRONG: (f32, f32) = (0.055, 0.09);
    const VIOLET: ((f32, f32), (f32, f32)) = ((0.55, 0.85), (0.02, 0.035));
    let past = |v: f32, (from, to): (f32, f32)| ((v - from) / (to - from)).clamp(0.0, 1.0);
    let count = lab.len().max(1) as f32;
    let chroma = lab.iter().map(|c| c[1].hypot(c[2])).sum::<f32>() / count;
    let cool = (-lab.iter().map(|c| c[2]).sum::<f32>() / count / COOL).clamp(0.0, 1.0);
    let grey = (1.0 - ((chroma - GREY.0) / (GREY.1 - GREY.0)).clamp(0.0, 1.0)) * cool;
    if grey <= 0.0 || lab.len() != n * n {
        return lab;
    }
    let [middle, a, b] = [0, 1, 2].map(|k| lab.iter().map(|c| c[k]).sum::<f32>() / lab.len() as f32);
    let whole = Steel::of(a, b);
    let lean = |a: f32, b: f32| a / (-b).max(1e-4);
    let lavender = past(lean(a, b), (0.1, 0.25)) * (1.0 - past(lean(a, b), (0.45, 0.6)));
    let light: Vec<f32> = lab.iter().map(|c| c[0]).collect();
    let soft = gaussian(&light, n, n as f32 / 24.0);
    lab.iter()
        .zip(soft)
        .map(|(&c, soft)| {
            let chroma = c[1].hypot(c[2]);
            let violet = past(lean(c[1], c[2]), VIOLET.0) * past(chroma, VIOLET.1);
            let kept = past(chroma, STRONG).max(violet) * (1.0 - lavender * past(lean(c[1], c[2]), (0.05, 0.2)));
            let cast = grey * (-c[2] / 0.015).clamp(0.0, 1.0) * (1.0 - kept);
            let steel = whole.colour(c);
            [c[0] - grey * SHEEN * (soft - middle).max(0.0), c[1] + (steel[1] - c[1]) * cast, c[2] + (steel[2] - c[2]) * cast]
        })
        .collect()
}

/// A separable Gaussian blur of an `n` x `n` grid, clamped at the edges.
fn gaussian(src: &[f32], n: usize, sigma: f32) -> Vec<f32> {
    let reach = (sigma * 2.5).ceil() as isize;
    let kernel: Vec<f32> = (-reach..=reach).map(|k| (-(k * k) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = kernel.iter().sum();
    // (A row of texels at a time, side by side: each texel's taps still added one by one in the
    // kernel's order, from what an empty sum starts with, so the blur is to the bit what a sum
    // over each texel's taps makes.)
    let start: f32 = std::iter::empty::<f32>().sum();
    let last = n as isize - 1;
    let mut sums = vec![start; n];
    let mut across = vec![0.0f32; n * n];
    let mut padded = vec![0.0f32; n + kernel.len().saturating_sub(1)];
    for (row, out) in src.chunks_exact(n.max(1)).zip(across.chunks_exact_mut(n.max(1))) {
        for (j, texel) in padded.iter_mut().enumerate() {
            *texel = row[(j as isize - reach).clamp(0, last) as usize];
        }
        sums.fill(start);
        for (k, &wt) in kernel.iter().enumerate() {
            for (total, &texel) in sums.iter_mut().zip(&padded[k..k + n]) {
                *total += texel * wt;
            }
        }
        for (out, &total) in out.iter_mut().zip(&sums) {
            *out = total / sum;
        }
    }
    let mut down = vec![0.0f32; n * n];
    for (y, out) in down.chunks_exact_mut(n.max(1)).enumerate() {
        sums.fill(start);
        for (k, &wt) in kernel.iter().enumerate() {
            let sy = (y as isize + k as isize - reach).clamp(0, last) as usize;
            for (total, &texel) in sums.iter_mut().zip(&across[sy * n..(sy + 1) * n]) {
                *total += texel * wt;
            }
        }
        for (out, &total) in out.iter_mut().zip(&sums) {
            *out = total / sum;
        }
    }
    down
}

/// Catmull-Rom weights at `t` (0..1 between the middle two of four samples).
fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

/// `x.floor()` for a place on the paint (finite, within 2^31 of nought): the same value, signed
/// zero included, without the call a baseline x86-64 build makes for `floor`.
pub(super) fn floor(x: f32) -> f32 {
    let t = (x as i32 as f32).copysign(x);
    if t > x { t - 1.0 } else { t }
}

fn bicubic(grid: &Grid<Lab>, x: f32, y: f32) -> Lab {
    let (x0, y0) = (floor(x), floor(y));
    let (wx, wy) = (cubic(x - x0), cubic(y - y0));
    let (left, top) = (x0 as isize - 1, y0 as isize - 1);
    let mut out = [0.0f32; 3];
    if left >= 0 && top >= 0 && left + 4 <= grid.w as isize && top + 4 <= grid.h as isize {
        // (All sixteen inside the grid: read without clamping, in the same order.)
        for (j, wyj) in wy.iter().enumerate() {
            let start = (top as usize + j) * grid.w + left as usize;
            for (c, wxi) in grid.data[start..start + 4].iter().zip(&wx) {
                for k in 0..3 {
                    out[k] += c[k] * wxi * wyj;
                }
            }
        }
        return out;
    }
    for (j, wyj) in wy.iter().enumerate() {
        for (i, wxi) in wx.iter().enumerate() {
            let c = grid.at(left + i as isize, top + j as isize);
            for k in 0..3 {
                out[k] += c[k] * wxi * wyj;
            }
        }
    }
    out
}

/// `bicubic` at four places at once: each place's sums the same, in the same order, the four
/// worked side by side (a lane each), as the processor can run them.
fn bicubic4(grid: &Grid<Lab>, xs: [f32; 4], ys: [f32; 4]) -> [Lab; 4] {
    let (x0, y0) = (xs.map(floor), ys.map(floor));
    let (left, top): ([isize; 4], [isize; 4]) = (std::array::from_fn(|s| x0[s] as isize - 1), std::array::from_fn(|s| y0[s] as isize - 1));
    if !(0..4).all(|s| left[s] >= 0 && top[s] >= 0 && left[s] + 4 <= grid.w as isize && top[s] + 4 <= grid.h as isize) {
        return std::array::from_fn(|s| bicubic(grid, xs[s], ys[s]));
    }
    // (Each tap's weights and texel by lane.)
    let (wx, wy) = ((0..4).map(|s| cubic(xs[s] - x0[s])), (0..4).map(|s| cubic(ys[s] - y0[s])));
    let (mut by_x, mut by_y) = ([[0.0f32; 4]; 4], [[0.0f32; 4]; 4]);
    for (s, (wx, wy)) in wx.zip(wy).enumerate() {
        for i in 0..4 {
            by_x[i][s] = wx[i];
            by_y[i][s] = wy[i];
        }
    }
    let corner: [usize; 4] = std::array::from_fn(|s| top[s] as usize * grid.w + left[s] as usize);
    let mut out = [[0.0f32; 4]; 3];
    for (j, wyj) in by_y.iter().enumerate() {
        for (i, wxi) in by_x.iter().enumerate() {
            let c: [Lab; 4] = std::array::from_fn(|s| grid.data[corner[s] + j * grid.w + i]);
            for (k, out) in out.iter_mut().enumerate() {
                for s in 0..4 {
                    out[s] += c[s][k] * wxi[s] * wyj[s];
                }
            }
        }
    }
    std::array::from_fn(|s| [out[0][s], out[1][s], out[2][s]])
}

/// Where the enlargement reads the paint for each of its `n` columns (or rows) from a side of
/// `len` texels, worked out once for all the texels of the column: the sample's place and its
/// floor, the Catmull-Rom weights there and the four texels they weigh, the two the edge tensor
/// is interpolated between, and the three round the texel the place lies in, the texels clamped
/// to the side as `Grid::at` clamps them.
struct Taps {
    at: f32,
    floor: f32,
    weights: [f32; 4],
    four: [usize; 4],
    two: [usize; 2],
    three: [usize; 3],
}

impl Taps {
    fn along(n: usize, len: usize) -> Vec<Taps> {
        let scale = len as f32 / n as f32;
        let side = |i: isize| i.clamp(0, len as isize - 1) as usize;
        (0..n)
            .map(|x| {
                let at = (x as f32 + 0.5) * scale - 0.5;
                let floor = at.floor();
                let i = floor as isize;
                let c = ((x as f32 + 0.5) * scale) as isize;
                Taps {
                    at,
                    floor,
                    weights: cubic(at - floor),
                    four: [side(i - 1), side(i), side(i + 1), side(i + 2)],
                    two: [side(i), side(i + 1)],
                    three: [side(c - 1), side(c), side(c + 1)],
                }
            })
            .collect()
    }
}

/// `bicubic` at a column's and a row's places, from their taps.
fn bicubic_at(grid: &Grid<Lab>, col: &Taps, row: &Taps) -> Lab {
    let mut out = [0.0f32; 3];
    for (&y, wyj) in row.four.iter().zip(&row.weights) {
        for (&x, wxi) in col.four.iter().zip(&col.weights) {
            let c = grid.data[y * grid.w + x];
            for k in 0..3 {
                out[k] += c[k] * wxi * wyj;
            }
        }
    }
    out
}

/// The way the paint's edges run round each texel: its light's and colour's gradients gathered
/// over the texels round it (a structure tensor: xx, xy, yy), for an enlargement along them.
fn edge_tensor(grid: &Grid<Lab>) -> Grid<[f32; 3]> {
    let raw: Vec<[f32; 3]> = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x as isize, y as isize)))
        .map(|(x, y)| {
            let at = |dx: isize, dy: isize| grid.at(x + dx, y + dy);
            let mut t = [0.0f32; 3];
            for k in 0..3 {
                // (Sobel.)
                let gx = (at(1, -1)[k] + 2.0 * at(1, 0)[k] + at(1, 1)[k]) - (at(-1, -1)[k] + 2.0 * at(-1, 0)[k] + at(-1, 1)[k]);
                let gy = (at(-1, 1)[k] + 2.0 * at(0, 1)[k] + at(1, 1)[k]) - (at(-1, -1)[k] + 2.0 * at(0, -1)[k] + at(1, -1)[k]);
                t[0] += gx * gx;
                t[1] += gx * gy;
                t[2] += gy * gy;
            }
            t
        })
        .collect();
    // Gathered over the 5 x 5 round (two binomial passes each way).
    let mut cur = Grid { w: grid.w, h: grid.h, data: raw };
    for pass in 0..4 {
        let (dx, dy) = if pass % 2 == 0 { (1, 0) } else { (0, 1) };
        let data = (0..cur.h)
            .flat_map(|y| (0..cur.w).map(move |x| (x as isize, y as isize)))
            .map(|(x, y)| {
                let (a, b, c) = (cur.at(x - dx, y - dy), cur.at(x, y), cur.at(x + dx, y + dy));
                std::array::from_fn(|k| (a[k] + 2.0 * b[k] + c[k]) * 0.25)
            })
            .collect();
        cur = Grid { w: cur.w, h: cur.h, data };
    }
    cur
}

/// A texel's rough colour enlarged along the paint's edges (`tensor`, see `edge_tensor`): TA's
/// diagonal edges are staircases of texels, which an enlargement through them keeps (a team
/// emblem's diamond, a chevron, stepped two and three texels at a time); averaged along the
/// way an edge runs, each comes out a straight line. Where the edges run every way (a corner,
/// a dot) or there is none, as it was.
fn along_edges(grid: &Grid<Lab>, tensor: &Grid<[f32; 3]>, col: &Taps, row: &Taps) -> Lab {
    // The edge's strength (its larger eigenvalue) from which it is followed, and how far.
    const EDGE: (f32, f32) = (0.02, 0.15);
    const REACH: [(f32, f32); 4] = [(-2.0, 1.0), (-1.0, 2.0), (1.0, 2.0), (2.0, 1.0)];
    let base = bicubic_at(grid, col, row);
    let (tx, ty) = (col.at - col.floor, row.at - row.floor);
    let corner = |y: usize, x: usize| tensor.data[row.two[y] * tensor.w + col.two[x]];
    let (t00, t10, t01, t11) = (corner(0, 0), corner(0, 1), corner(1, 0), corner(1, 1));
    let t: [f32; 3] = std::array::from_fn(|k| (t00[k] * (1.0 - tx) + t10[k] * tx) * (1.0 - ty) + (t01[k] * (1.0 - tx) + t11[k] * tx) * ty);
    let [xx, xy, yy] = t;
    let middle = (xx + yy) * 0.5;
    let spread = (((xx - yy) * 0.5).powi(2) + xy * xy).sqrt();
    let (l1, l2) = (middle + spread, middle - spread);
    if l1 + l2 <= 1e-6 {
        return base;
    }
    // (How clearly they run one way: a staircase's 0.67, a corner's or a dot's near 0.)
    let coherence = ((((l1 - l2) / (l1 + l2)).powi(2) - 0.15) / 0.4).clamp(0.0, 1.0);
    let edge = ((l1 - EDGE.0) / (EDGE.1 - EDGE.0)).clamp(0.0, 1.0);
    let k = coherence * coherence * (3.0 - 2.0 * coherence) * edge * edge * (3.0 - 2.0 * edge);
    if k < 0.02 {
        return base;
    }
    // (The gradient's way, and the edge's across it.)
    let theta = 0.5 * (2.0 * xy).atan2(xx - yy);
    let (ex, ey) = (-theta.sin(), theta.cos());
    let samples = bicubic4(grid, REACH.map(|(step, _)| col.at + ex * step), REACH.map(|(step, _)| row.at + ey * step));
    let (mut acc, mut total) = (base.map(|c| c * 3.0), 3.0);
    for (c, (_, w)) in samples.iter().zip(REACH) {
        for i in 0..3 {
            acc[i] += c[i] * w;
        }
        total += w;
    }
    std::array::from_fn(|i| base[i] + (acc[i] / total - base[i]) * k)
}

/// The texture enlarged to SIZE × SIZE by palette snapping (Oklab): each texel's rough colour
/// enlarged along the paint's edges (see `along_edges`); its ramps (see `deband`) smoothly. Only
/// the texels `wanted` (by their place in the layer), the others black.
pub(super) fn snapped(source: &Grid<Lab>, protected: bool, stretch: f32, wanted: impl Fn(usize) -> bool) -> Vec<Lab> {
    let n = SIZE as usize;
    let (smoothed, ramp) = if protected {
        (Grid { w: source.w, h: source.h, data: source.data.clone() }, vec![0.0; source.w * source.h])
    } else {
        deband(&smooth(&dedither(&despeckle(source)), stretch), stretch)
    };
    let tensor = edge_tensor(&smoothed);
    let (cols, rows) = (Taps::along(n, smoothed.w), Taps::along(n, smoothed.h));
    let mut out = Vec::with_capacity(n * n);
    for row in &rows {
        for col in &cols {
            if !wanted(out.len()) {
                out.push([0.0; 3]);
                continue;
            }
            let rough = along_edges(&smoothed, &tensor, col, row);
            if ramp[row.three[1] * smoothed.w + col.three[1]] > 0.0 {
                out.push(rough);
                continue;
            }
            let mut candidates = [[0.0f32; 3]; 9];
            let mut d = [0.0f32; 9];
            for k in 0..9 {
                candidates[k] = smoothed.data[row.three[k / 3] * smoothed.w + col.three[k % 3]];
                d[k] = dist2(candidates[k], rough);
            }
            let nearest = d.iter().copied().fold(f32::MAX, f32::min);
            let (mut acc, mut total) = ([0.0f32; 3], 0.0f32);
            for k in 0..9 {
                let w = snap_weight(d[k] - nearest);
                for c in 0..3 {
                    acc[c] += candidates[k][c] * w;
                }
                total += w;
            }
            out.push(acc.map(|v| v / total));
        }
    }
    out
}

/// Whether a light only fades from one shade to the next, dithered (the glow of a Commander's
/// jets), with no lamp in it for a smoothing to put out.
fn fades(light: &Grid<Lab>) -> bool {
    const STEP: f32 = 0.08;
    (0..light.w * light.h).all(|i| {
        let (x, y) = ((i % light.w) as isize, (i / light.w) as isize);
        [light.at(x + 1, y), light.at(x, y + 1)].iter().all(|&c| dist2(c, light.data[i]) < STEP * STEP)
    })
}

/// How sharply a texel is drawn to its nearest painted colour (in Oklab, squared).
const SNAP: f32 = 9600.0;

/// How much a colour `gap` further from a texel's rough colour than the nearest weighs in the
/// snap: `(-gap * SNAP).exp()`, without the call where its value is known: 1 for the nearest
/// itself, and none for a colour so far that `exp` comes to nought (below ln 2^-150, -103.97;
/// past -110, `exp` is 0 to the bit).
fn snap_weight(gap: f32) -> f32 {
    let x = -gap * SNAP;
    if gap == 0.0 {
        1.0
    } else if x < -110.0 {
        0.0
    } else {
        x.exp()
    }
}

/// A texture bigger than a layer: shrunk, each texel the average of the source's under it.
fn shrunk(source: &Grid<[f32; 3]>) -> Vec<[f32; 3]> {
    let n = SIZE as usize;
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let (x0, x1) = (x * source.w / n, ((x + 1) * source.w).div_ceil(n).max(x * source.w / n + 1).min(source.w));
            let (y0, y1) = (y * source.h / n, ((y + 1) * source.h).div_ceil(n).max(y * source.h / n + 1).min(source.h));
            let mut acc = [0.0f32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let c = source.data[sy * source.w + sx];
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                }
            }
            let count = ((x1 - x0) * (y1 - y0)) as f32;
            acc.map(|v| v / count)
        })
        .collect()
}

/// A layer's fine relief by its light (Oklab lightness, `n` texels a side): how deep each texel
/// lies in a line or a spot darker than what is round it, and how high on one lighter, no wider
/// than about `reach` texels each way (a morphological closing and opening by a square). TA
/// painted its hulls' form that way: a dark line is the gap between two plates or a grille's, a
/// light spot a rivet's head. What is wider is paint, a patch of camouflage or the light on a
/// barrel, and lies flat.
fn fine_relief(light: &[f32], n: usize, reach: usize) -> Vec<[f32; 2]> {
    // (The least or the greatest of the texels round each, one way and then the other; all the
    // texels of a row, and all the rows, against those a step off at once, side by side.)
    fn gathered<const LEAST: bool>(src: &[f32], n: usize, reach: usize) -> Vec<f32> {
        let against = |out: &mut [f32], others: &[f32]| {
            for (a, &b) in out.iter_mut().zip(others) {
                *a = if LEAST == (b < *a) { b } else { *a };
            }
        };
        let mut across = src.to_vec();
        for (row, out) in src.chunks_exact(n).zip(across.chunks_exact_mut(n)) {
            for k in 1..=reach {
                against(&mut out[..n - k], &row[k..]);
                against(&mut out[k..], &row[..n - k]);
            }
        }
        let mut down = across.clone();
        for k in 1..=reach {
            against(&mut down[..n * (n - k)], &across[n * k..]);
            against(&mut down[n * k..], &across[..n * (n - k)]);
        }
        down
    }
    let closed = gathered::<true>(&gathered::<false>(light, n, reach), n, reach);
    let opened = gathered::<false>(&gathered::<true>(light, n, reach), n, reach);
    (0..n * n).map(|i| [closed[i] - light[i], light[i] - opened[i]]).collect()
}

/// A grid of `n` by `n` with the values at its border once more round it: `n + 2` a side.
fn bordered(grid: &[f32], n: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity((n + 2) * (n + 2));
    for y in 0..n + 2 {
        let row = &grid[(y.clamp(1, n) - 1) * n..][..n];
        out.push(row[0]);
        out.extend_from_slice(row);
        out.push(row[n - 1]);
    }
    out
}

/// How deep the paint's finest dark lines are cut and its light spots stand up (texels a unit of
/// lightness), and how dark it is in them (the colour map's alpha).
const RELIEF: (f32, f32) = (3.2, 1.8);
const HOLLOW: f32 = 1.3;
/// A player's colour is matte paint too: how much of TA's chroma it keeps. (It is made matte by
/// taking its light down, `TEAM_GAIN`, more than its colour: washed out, a red was a salmon pink.)
const TEAM_CHROMA: f32 = 0.87;

pub(super) fn build(source: Source, palette: &Palette, lut: &[f32; 256]) -> SurfaceMaps {
    let n = SIZE as usize;
    let (image, kind) = (source.image, source.kind);
    let (w, h) = (image.width.max(1) as usize, image.height.max(1) as usize);
    let gain = if kind.team { TEAM_GAIN } else if kind.protected { 1.0 } else { source.gain.clamp(0.5, 3.0) };
    let linear: Vec<[f32; 3]> = if image.pixels.len() == w * h {
        let paint = |i: u8| {
            let (rgb, c) = (palette.rgb(i), palette.rgb(i).map(|c| lut[c as usize] * gain));
            if !kind.protected && palest(rgb) { [luminance(c); 3] } else { c }
        };
        let raw: Vec<[f32; 3]> = image.pixels.iter().map(|&i| paint(i)).collect();
        if kind.protected {
            raw.into_iter().map(|c| c.map(|v| v.min(1.0))).collect()
        } else {
            shouldered(&raw, w, h)
        }
    } else {
        vec![[1.0; 3]; w * h]
    };
    // (Where a camouflage has plate work under it: `camouflage::repainted`. Whether it is a ramp.)
    let mut work: Option<Vec<f32>> = None;
    let mut ramp = false;
    let lab: Vec<Lab> = if w > n || h > n {
        shrunk(&Grid { w, h, data: linear }).into_iter().map(to_lab).collect()
    } else {
        let mut lab = Grid { w, h, data: linear.iter().map(|&c| to_lab(c)).collect() };
        if !(kind.protected || kind.tread || kind.camouflage || kind.chrome) {
            unframed(&mut lab);
            rusted(&mut lab.data);
            blued(&mut lab.data);
            if kind.cells {
                even_bars(&mut lab);
            }
        }
        let stretch = gain.max(1.0).cbrt();
        let lines = if kind.ramp { even_ramp(&lab) } else { None };
        ramp = lines.is_some();
        if let Some((lines, rows)) = lines {
            ramped(&lines, rows)
        } else if let Some(paint) = if kind.camouflage && !kind.protected { super::camouflage::repainted(image, &lab, stretch) } else { None } {
            work = Some(paint.work);
            paint.colour
        } else {
            snapped(&lab, kind.cells || kind.protected && (kind.team || !fades(&lab)), stretch, |_| true)
        }
    };
    let lab = if kind.protected || kind.tread || work.is_some() {
        lab
    } else if kind.chrome {
        // (Not sooner: TA's blue and white are dithered into each other, and as light the dither
        // keeps to its texels where as colour it was smoothed away.)
        lab.into_iter().map(chromes).collect()
    } else {
        cold_steel(lab, n)
    };
    let mut colour: Vec<[f32; 4]> = lab
        .iter()
        .map(|&lab| {
            let c = from_lab(if kind.team { [lab[0], lab[1] * TEAM_CHROMA, lab[2] * TEAM_CHROMA] } else { lab });
            if !kind.tread {
                return [c[0], c[1], c[2], 1.0];
            }
            // (Their light as dark steel's: from the gaps between the links to their worn tops.)
            let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let t = light.sqrt().clamp(0.0, 1.0);
            let (dark, worn) = TREAD_STEEL;
            let steel = |k: usize| dark[k] + (worn[k] - dark[k]) * t;
            [steel(0), steel(1), steel(2), 1.0]
        })
        .collect();
    // The paint's relief: how far each texel lies below or above what is round it. (None: its
    // finish is one all over.)
    if kind.protected || ramp || work.as_ref().is_some_and(|work| work.iter().all(|&k| k == 0.0)) {
        return mipmaps(colour, vec![[0.0, 0.0, kind.roughness.clamp(0.05, 1.0), kind.metallic]]);
    }
    let lightness: Vec<f32> = if kind.tread { colour.iter().map(|c| to_lab([c[0], c[1], c[2]])[0]).collect() } else { lab.iter().map(|c| c[0]).collect() };
    // (As wide as two of TA's texels.)
    let mut relief = fine_relief(&lightness, n, (n / w.max(h).max(1)).clamp(1, 8));
    if let Some(work) = &work {
        // (A camouflage's patches lie flat.)
        relief.iter_mut().zip(work).for_each(|(r, k)| *r = r.map(|v| v * k));
    }
    for (c, [deep, _]) in colour.iter_mut().zip(&relief) {
        c[3] = 1.0 - (deep * HOLLOW).min(0.6);
    }
    // Its height, a little softened, and how that leans.
    let raised: Vec<f32> = relief.iter().map(|&[deep, high]| high * RELIEF.1 - deep * RELIEF.0).collect();
    let raised = bordered(&raised, n);
    let mut soft = Vec::with_capacity(n * n);
    for y in 0..n {
        let [above, here, below] = [0, 1, 2].map(|k| &raised[(y + k) * (n + 2)..][..n + 2]);
        soft.extend((0..n).map(|x| {
            let (sides, corners) = (here[x] + here[x + 2] + above[x + 1] + below[x + 1], above[x] + above[x + 2] + below[x] + below[x + 2]);
            (here[x + 1] * 4.0 + sides * 2.0 + corners) / 16.0
        }));
    }
    let height = bordered(&soft, n);
    let mut finish = Vec::with_capacity(n * n);
    for (y, relief) in relief.chunks_exact(n).enumerate() {
        let [above, here, below] = [0, 1, 2].map(|k| &height[(y + k) * (n + 2)..][..n + 2]);
        finish.extend(relief.iter().enumerate().map(|(x, [deep, _])| {
            let (dx, dy) = (here[x + 2] - here[x], below[x + 1] - above[x + 1]);
            let length = (dx * dx + dy * dy + 1.0).sqrt();
            // Recesses hold dust: a little rougher.
            let rough = (kind.roughness + deep.min(0.2) * 0.6).clamp(0.05, 1.0);
            [-dx / length, -dy / length, rough, kind.metallic]
        }));
    }
    mipmaps(colour, finish)
}

fn byte(x: f32) -> u8 {
    // (Rounded half away from nought, as `round` rounds, without the call a baseline x86-64
    // build makes for it: the part past the whole number is exact.)
    let v = x.clamp(0.0, 1.0) * 255.0;
    let whole = v as u32;
    (whole + u32::from(v - whole as f32 >= 0.5)) as u8
}

fn srgb(x: f32) -> u8 {
    // (On the curve's power part, looked up: see `ByteSteps`.)
    static STEPS: LazyLock<ByteSteps> = LazyLock::new(|| ByteSteps::new(srgb_worked, after(0.0031308), 1.0));
    if x > 0.0031308 && x <= 1.0 { STEPS.get(x) } else { srgb_worked(x) }
}

/// `srgb` worked out.
fn srgb_worked(x: f32) -> u8 {
    byte(if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.max(0.0).powf(1.0 / 2.4) - 0.055 })
}

/// The mip chain: colours averaged in linear light, normals averaged (relief too fine to see
/// becomes roughness rather than sparkle). A finish of one texel is a paint's that has the same one
/// all over.
fn mipmaps(mut colour: Vec<[f32; 4]>, mut finish: Vec<[f32; 4]>) -> SurfaceMaps {
    let mut maps = SurfaceMaps { color: Vec::new(), physical: Vec::new() };
    let mut size = SIZE as usize;
    for _ in 0..MIP_COUNT {
        let (mut color, mut physical) = (Vec::with_capacity(colour.len() * 4), Vec::with_capacity(finish.len() * 4));
        for c in &colour {
            color.extend_from_slice(&[srgb(c[0]), srgb(c[1]), srgb(c[2]), byte(c[3])]);
        }
        for c in &finish {
            physical.extend_from_slice(&[byte(c[0] * 0.5 + 0.5), byte(c[1] * 0.5 + 0.5), byte(c[2]), byte(c[3])]);
        }
        maps.color.push(color);
        maps.physical.push(if finish.len() < colour.len() { physical.repeat(colour.len()) } else { physical });
        if size == 1 {
            break;
        }
        let half = size / 2;
        // (Each texel's four.)
        let under = |i: usize| {
            let at = i / half * 2 * size + i % half * 2;
            [at, at + 1, at + size, at + size + 1]
        };
        let mean = |map: &[[f32; 4]], four: [usize; 4]| {
            let mut mean = [0.0f32; 4];
            for j in four {
                for k in 0..4 {
                    mean[k] += map[j][k] * 0.25;
                }
            }
            mean
        };
        if finish.len() > 1 {
            finish = (0..half * half)
                .map(|i| {
                    let mut next = mean(&finish, under(i));
                    let spread: f32 = under(i).iter().map(|&j| (finish[j][0].powi(2) + finish[j][1].powi(2)) * 0.25).sum();
                    let variance = (spread - next[0].powi(2) - next[1].powi(2)).max(0.0);
                    next[2] = (next[2] + variance.sqrt() * 0.5).min(1.0);
                    next
                })
                .collect();
        }
        colour = (0..half * half).map(|i| mean(&colour, under(i))).collect();
        size = half;
    }
    maps
}

/// A texture's family: its name without the letter TA puts after its number to tell the lit
/// and shaded variants apart (ArmCam3a, CorV04b, metal3c); other names are their own family.
pub(super) fn family(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    match bytes {
        [.., digit, b'a'..=b'd'] if digit.is_ascii_digit() => lower[..lower.len() - 1].to_string(),
        _ => lower,
    }
}

/// How much to brighten each of a family's variants (by their mean brightness): half of the way (in
/// stops) towards the family's upper level (its brighter quarter), the darkest at most 1.8 times,
/// the brightest a little down. All of the way, a unit's sides turned from TA's light came out as
/// pale as its roof, and the machine lost the weight its dark sides gave it.
pub(super) fn family_gains(levels: &[f32]) -> Vec<f32> {
    if levels.len() < 2 {
        return vec![1.0; levels.len()];
    }
    let mut sorted = levels.to_vec();
    sorted.sort_by(f32::total_cmp);
    let rank = 0.75 * (sorted.len() - 1) as f32;
    let (lo, hi) = (rank.floor() as usize, rank.ceil() as usize);
    let target = sorted[lo] + (sorted[hi] - sorted[lo]) * (rank - lo as f32);
    levels.iter().map(|&l| (target / l.max(1e-4)).sqrt().clamp(0.85, 1.8)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        let mut colors = [[0u8; 3]; 256];
        for (i, c) in colors.iter_mut().enumerate() {
            *c = [i as u8, i as u8, i as u8];
        }
        colors[200] = [40, 60, 220];
        Palette { colors }
    }

    fn lut() -> [f32; 256] {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        })
    }

    /// The blur as it was first written, a sum over each texel's taps.
    fn gaussian_by_texel(src: &[f32], n: usize, sigma: f32) -> Vec<f32> {
        let reach = (sigma * 2.5).ceil() as isize;
        let kernel: Vec<f32> = (-reach..=reach).map(|k| (-(k * k) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = kernel.iter().sum();
        let pass = |src: &[f32], dx: isize, dy: isize| -> Vec<f32> {
            (0..n * n)
                .map(|i| {
                    let (x, y) = ((i % n) as isize, (i / n) as isize);
                    kernel
                        .iter()
                        .enumerate()
                        .map(|(k, wt)| {
                            let o = k as isize - reach;
                            let (sx, sy) = ((x + o * dx).clamp(0, n as isize - 1), (y + o * dy).clamp(0, n as isize - 1));
                            src[sy as usize * n + sx as usize] * wt
                        })
                        .sum::<f32>()
                        / sum
                })
                .collect()
        };
        pass(&pass(src, 1, 0), 0, 1)
    }

    #[test]
    fn the_blur_is_the_sum_over_each_texels_taps_to_the_bit() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for n in [1usize, 2, 3, 7, 16, 33, 128] {
            for sigma in [0.2f32, 1.0, n as f32 / 48.0, n as f32 / 24.0, n as f32 / 10.0, 9.0] {
                let src: Vec<f32> = (0..n * n)
                    .map(|_| match next() % 8 {
                        // (Zeros of both signs, as Oklab's colour channels have.)
                        0 => -0.0,
                        1 => 0.0,
                        _ => (next() % 20_001) as f32 / 10_000.0 - 1.0,
                    })
                    .collect();
                let (blurred, by_texel) = (gaussian(&src, n, sigma), gaussian_by_texel(&src, n, sigma));
                assert_eq!(blurred.len(), by_texel.len());
                for (i, (a, b)) in blurred.iter().zip(&by_texel).enumerate() {
                    assert_eq!(a.to_bits(), b.to_bits(), "n {n}, sigma {sigma}, texel {i}: {a} against {b}");
                }
            }
        }
    }

    /// The enlargement's bicubic sample as it was first written, every tap clamped.
    fn bicubic_by_clamping(grid: &Grid<Lab>, x: f32, y: f32) -> Lab {
        let (x0, y0) = (x.floor(), y.floor());
        let (wx, wy) = (cubic(x - x0), cubic(y - y0));
        let mut out = [0.0f32; 3];
        for (j, wyj) in wy.iter().enumerate() {
            for (i, wxi) in wx.iter().enumerate() {
                let c = grid.at(x0 as isize + i as isize - 1, y0 as isize + j as isize - 1);
                for k in 0..3 {
                    out[k] += c[k] * wxi * wyj;
                }
            }
        }
        out
    }

    /// `along_edges` as it was first written, at a texel's place.
    fn along_edges_by_place(grid: &Grid<Lab>, tensor: &Grid<[f32; 3]>, fx: f32, fy: f32) -> Lab {
        // The edge's strength (its larger eigenvalue) from which it is followed, and how far.
        const EDGE: (f32, f32) = (0.02, 0.15);
        const REACH: [(f32, f32); 4] = [(-2.0, 1.0), (-1.0, 2.0), (1.0, 2.0), (2.0, 1.0)];
        let base = bicubic_by_clamping(grid, fx, fy);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (ix, iy) = (x0 as isize, y0 as isize);
        let t: [f32; 3] = std::array::from_fn(|k| {
            let row = |y: isize| tensor.at(ix, y)[k] * (1.0 - tx) + tensor.at(ix + 1, y)[k] * tx;
            row(iy) * (1.0 - ty) + row(iy + 1) * ty
        });
        let [xx, xy, yy] = t;
        let middle = (xx + yy) * 0.5;
        let spread = (((xx - yy) * 0.5).powi(2) + xy * xy).sqrt();
        let (l1, l2) = (middle + spread, middle - spread);
        if l1 + l2 <= 1e-6 {
            return base;
        }
        // (How clearly they run one way: a staircase's 0.67, a corner's or a dot's near 0.)
        let coherence = ((((l1 - l2) / (l1 + l2)).powi(2) - 0.15) / 0.4).clamp(0.0, 1.0);
        let edge = ((l1 - EDGE.0) / (EDGE.1 - EDGE.0)).clamp(0.0, 1.0);
        let k = coherence * coherence * (3.0 - 2.0 * coherence) * edge * edge * (3.0 - 2.0 * edge);
        if k < 0.02 {
            return base;
        }
        // (The gradient's way, and the edge's across it.)
        let theta = 0.5 * (2.0 * xy).atan2(xx - yy);
        let (ex, ey) = (-theta.sin(), theta.cos());
        let (mut acc, mut total) = (base.map(|c| c * 3.0), 3.0);
        for (step, w) in REACH {
            let c = bicubic_by_clamping(grid, fx + ex * step, fy + ey * step);
            for i in 0..3 {
                acc[i] += c[i] * w;
            }
            total += w;
        }
        std::array::from_fn(|i| base[i] + (acc[i] / total - base[i]) * k)
    }

    /// The enlargement as it was first written, texel by texel.
    fn snapped_by_texel(source: &Grid<Lab>, protected: bool, stretch: f32) -> Vec<Lab> {
        let n = SIZE as usize;
        let (smoothed, ramp) = if protected {
            (Grid { w: source.w, h: source.h, data: source.data.clone() }, vec![0.0; source.w * source.h])
        } else {
            deband(&smooth(&dedither(&despeckle(source)), stretch), stretch)
        };
        // How sharply a texel is drawn to its nearest painted colour (in Oklab, squared).
        const SNAP: f32 = 9600.0;
        let (sw, sh) = (source.w as f32 / n as f32, source.h as f32 / n as f32);
        let tensor = edge_tensor(&smoothed);
        (0..n * n)
            .map(|i| {
                let (x, y) = (i % n, i / n);
                let (fx, fy) = ((x as f32 + 0.5) * sw - 0.5, (y as f32 + 0.5) * sh - 0.5);
                let rough = along_edges_by_place(&smoothed, &tensor, fx, fy);
                let (cx, cy) = (((x as f32 + 0.5) * sw) as isize, ((y as f32 + 0.5) * sh) as isize);
                if ramp[cy.clamp(0, smoothed.h as isize - 1) as usize * smoothed.w + cx.clamp(0, smoothed.w as isize - 1) as usize] > 0.0 {
                    return rough;
                }
                let mut candidates = [[0.0f32; 3]; 9];
                let mut d = [0.0f32; 9];
                for k in 0..9 {
                    candidates[k] = smoothed.at(cx + k as isize % 3 - 1, cy + k as isize / 3 - 1);
                    d[k] = dist2(candidates[k], rough);
                }
                let nearest = d.iter().copied().fold(f32::MAX, f32::min);
                let (mut acc, mut total) = ([0.0f32; 3], 0.0f32);
                for k in 0..9 {
                    let w = (-(d[k] - nearest) * SNAP).exp();
                    for c in 0..3 {
                        acc[c] += candidates[k][c] * w;
                    }
                    total += w;
                }
                acc.map(|v| v / total)
            })
            .collect()
    }

    /// Grids of paint of every kind the enlargement meets, in Oklab: a few colours in blocks and
    /// stairs, single texels of others, neutral ramps in steps, noise, and flat paint.
    fn paints(next: &mut impl FnMut() -> u64, w: usize, h: usize) -> Vec<Grid<Lab>> {
        let mut unit = || (next() % 10_001) as f32 / 10_000.0;
        let colours: Vec<[f32; 3]> = (0..12).map(|_| [unit(), unit(), unit()]).collect();
        let mut grids: Vec<Vec<[f32; 3]>> = Vec::new();
        // (Blocks of a few colours, their edges stepped two and three texels at a time.)
        grids.push((0..w * h).map(|i| colours[((i % w) / 3 + (i / w) / 2 + (i % w + 2 * (i / w)) / 5) % 4]).collect());
        // (A colour a texel, of all twelve.)
        let picks: Vec<usize> = (0..w * h).map(|_| (next() % 12) as usize).collect();
        grids.push(picks.iter().map(|&k| colours[k]).collect());
        // (A grey ramp stepping across, and down.)
        grids.push((0..w * h).map(|i| [((i % w) / 2) as f32 * 0.04 + 0.1; 3]).collect());
        grids.push((0..w * h).map(|i| [((i / w) / 3) as f32 * 0.05 + 0.05; 3]).collect());
        // (Noise, and a flat paint with specks.)
        let noise: Vec<[f32; 3]> = (0..w * h).map(|_| [(next() % 1000) as f32 / 1000.0, (next() % 1000) as f32 / 1000.0, (next() % 1000) as f32 / 1000.0]).collect();
        grids.push(noise);
        grids.push((0..w * h).map(|i| if i % 7 == 3 { colours[5] } else { colours[6] }).collect());
        grids.into_iter().map(|data| Grid { w, h, data: data.into_iter().map(to_lab).collect() }).collect()
    }

    /// The enlargement reads its taps from tables made once a column and a row, and the samples
    /// along an edge side by side; its colours come out as they did, texel by texel, to the bit.
    /// Where only some are wanted, those do, and nothing is made of the rest.
    #[test]
    fn the_enlargement_is_what_it_was_texel_by_texel() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (w, h) in [(1, 1), (2, 2), (1, 7), (3, 5), (8, 8), (31, 17), (32, 32), (64, 32), (128, 128)] {
            for grid in paints(&mut next, w, h) {
                for protected in [false, true] {
                    let (now, before) = (snapped(&grid, protected, 1.0, |_| true), snapped_by_texel(&grid, protected, 1.0));
                    assert_eq!(now.len(), before.len());
                    let some = snapped(&grid, protected, 1.0, |i| i % 5 == 1);
                    assert!(some.iter().zip(&now).enumerate().all(|(i, (a, b))| *a == if i % 5 == 1 { *b } else { [0.0; 3] }));
                    for (i, (a, b)) in now.iter().zip(&before).enumerate() {
                        assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits), "{w} x {h}, protected {protected}, texel {i}: {a:?} against {b:?}");
                    }
                }
            }
        }
    }

    /// Four samples side by side are the four alone, inside the grid, across its edges and
    /// beyond them.
    #[test]
    fn four_samples_side_by_side_are_four_alone() {
        let mut seed = 0x6a09_e667_f3bc_c909u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (w, h) in [(1, 1), (4, 4), (5, 9), (32, 32)] {
            let grid = paints(&mut next, w, h).swap_remove(4);
            for _ in 0..2000 {
                let mut place = |len: usize| (next() % 20_001) as f32 / 20_000.0 * (len as f32 + 6.0) - 3.0;
                let (xs, ys): ([f32; 4], [f32; 4]) = (std::array::from_fn(|_| place(w)), std::array::from_fn(|_| place(h)));
                let four = bicubic4(&grid, xs, ys);
                for s in 0..4 {
                    assert_eq!(four[s].map(f32::to_bits), bicubic_by_clamping(&grid, xs[s], ys[s]).map(f32::to_bits), "{w} x {h} at {}, {}", xs[s], ys[s]);
                    assert_eq!(bicubic(&grid, xs[s], ys[s]).map(f32::to_bits), bicubic_by_clamping(&grid, xs[s], ys[s]).map(f32::to_bits));
                }
            }
        }
    }

    /// `floor` without the call is `floor`, signed zero and all.
    #[test]
    fn floor_is_floor() {
        let mut values: Vec<f32> = (-4000..=4000).map(|i| i as f32 / 64.0).collect();
        values.extend([0.0, -0.0, 1e-30, -1e-30, 0.999_999_94, -0.999_999_94, 1.000_000_1, -1.000_000_1, 8_388_607.5, -8_388_607.5, 1e9, -1e9]);
        for i in -300..=300 {
            let x = i as f32;
            values.extend([f32::from_bits(x.to_bits().wrapping_add(1)), f32::from_bits(x.to_bits().wrapping_sub(1))]);
        }
        for x in values.into_iter().filter(|x| x.is_finite() && x.abs() < 2e9) {
            assert_eq!(floor(x).to_bits(), x.floor().to_bits(), "{x}");
        }
    }

    /// A byte rounded without the call is the byte `round` gives.
    #[test]
    fn bytes_round_as_round_does() {
        let by_round = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut values: Vec<f32> = (0..=1.0f32.to_bits()).step_by(251).map(f32::from_bits).collect();
        for k in 0..256 {
            let half = (k as f32 + 0.5) / 255.0;
            values.extend((-64..=64).map(|d: i32| f32::from_bits(half.to_bits().wrapping_add_signed(d))));
        }
        values.extend([-0.0, -1.0, 1.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MIN_POSITIVE]);
        for x in values {
            assert_eq!(byte(x), by_round(x), "{x}");
        }
    }

    /// Every float on the mips' sRGB curve's power part, looked up, is the byte its formula and
    /// `round` make; and the rest (black, the linear part, past white, below black, NaN) are
    /// worked out as they were.
    #[test]
    fn the_mips_srgb_bytes_looked_up_are_those_worked_out() {
        use rayon::prelude::*;
        let by_round = |x: f32| ((if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.max(0.0).powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) * 255.0).round() as u8;
        let (first, last) = (after(0.0031308).to_bits(), 1.0f32.to_bits());
        let wrong = (first..=last).into_par_iter().find_any(|&bits| srgb(f32::from_bits(bits)) != by_round(f32::from_bits(bits)));
        assert_eq!(wrong.map(f32::from_bits), None);
        for x in [0.0, -0.0, 0.0031308, 1e-30, -1.0, 1.000_000_1, 7.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MIN_POSITIVE] {
            assert_eq!(srgb(x), by_round(x), "{x}");
        }
    }

    /// The snap's weights are `exp`'s to the bit, those it does not work out included.
    #[test]
    fn snap_weights_are_exps() {
        assert_eq!((-110.0f32).exp(), 0.0);
        for i in 0..=40_000 {
            let gap = i as f32 * 1e-6;
            assert_eq!(snap_weight(gap).to_bits(), (-gap * SNAP).exp().to_bits(), "{gap}");
        }
    }

    /// TA's paints as Reborn draws them, three pictures side by side: TA's own texels, Reborn's
    /// colours, and those with the relief lit from the upper left (`TA_PAINT_OUT=<dir>`,
    /// `TA_PAINT_NAMES=a,b,*cam`: those two, and every one with "cam" in its name; on this computer
    /// only: TA's art).
    #[test]
    #[ignore = "requires the locally installed original game"]
    fn dump_paint() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        // (A tool: without a folder to write to, nothing to do, as the other dumps.)
        let Some(out) = std::env::var_os("TA_PAINT_OUT").map(std::path::PathBuf::from) else {
            eprintln!("TA_PAINT_OUT=<dir> writes the pictures; skipped");
            return;
        };
        std::fs::create_dir_all(&out).unwrap();
        let wanted: Vec<String> = std::env::var("TA_PAINT_NAMES").unwrap_or_else(|_| "ArmCam3a,CorCam7d,camob3,descamo3,Juncam01,CoCam10a,graynoise3,Arm01b,CorVe01a,metal1b".into())
            .split(',').map(|s| s.trim().to_ascii_lowercase()).collect();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&root, "base").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let lut = std::array::from_fn(|i| crate::util::srgb_to_linear(i as f32 / 255.0));
        let n = SIZE as usize;
        for path in vfs.list("textures", Some("gaf"), false) {
            let Some(gaf) = vfs.read_opt(&path).and_then(|b| ta_formats::gaf::Gaf::parse(&b).ok()) else { continue };
            let is_wanted = |name: &str| wanted.iter().any(|w| w.strip_prefix('*').map_or(name == w, |part| name.contains(part)));
            for entry in gaf.entries.iter().filter(|e| is_wanted(&e.name.to_ascii_lowercase())) {
                let image = &entry.frames[0].image;
                // (Its edges mended first, as the game does.)
                let mended = super::super::mend_edges(image, &palette);
                let maps = build(Source { image: mended.as_ref().unwrap_or(image), gain: 1.0, kind: super::super::paint_kind(&entry.name, entry.frames.len(), [0.3; 3]) }, &palette, &lut);
                let mut picture = image::RgbImage::new(n as u32 * 3, n as u32);
                for (x, y, texel) in picture.enumerate_pixels_mut() {
                    let (side, x, y) = (x as usize / n, x as usize % n, y as usize);
                    let (i, c) = ((y * n + x) * 4, |i: usize| [0, 1, 2].map(|k| maps.color[0][i + k]));
                    *texel = image::Rgb(match side {
                        0 => palette.rgb(image.pixels[(y * image.height as usize / n) * image.width as usize + x * image.width as usize / n]),
                        1 => c(i),
                        _ => {
                            let normal = [0, 1].map(|k| f32::from(maps.physical[0][i + k]) / 127.5 - 1.0);
                            let up = (1.0 - normal[0].powi(2) - normal[1].powi(2)).max(0.0).sqrt();
                            let light = (up * 0.7 - normal[0] * 0.45 - normal[1] * 0.55).max(0.0) / 0.7 * f32::from(maps.color[0][i + 3]) / 255.0;
                            c(i).map(|v| srgb((lut[usize::from(v)] * light).min(1.0)))
                        }
                    });
                }
                picture.save(out.join(format!("{}.png", entry.name))).unwrap();
            }
        }
    }

    #[test]
    fn families_group_the_lit_and_shaded_variants() {
        assert_eq!(family("ArmCam3a"), family("ArmCam3d"));
        assert_eq!(family("CorV04b"), "corv04");
        assert_ne!(family("Tredside1"), family("Tredside2"));
        assert_eq!(family("Arm32Lt"), "arm32lt");
        // The shaded ones come up half of the way (in stops) to the lit ones' light, a very dark one
        // no further than a face of the machine's may; which is lit and which shaded stays plain.
        let levels = [0.4, 0.2, 0.05, 0.42];
        let gains = family_gains(&levels);
        assert!((gains[1].powi(2) - 0.405 / 0.2).abs() < 0.02 && gains[2] == 1.8 && gains[3] < 1.0 && gains[0] > 0.95, "{gains:?}");
        let lit: Vec<f32> = levels.iter().zip(&gains).map(|(l, g)| l * g).collect();
        assert!(lit[2] < lit[1] * 0.6 && lit[1] < lit[0] * 0.8, "{lit:?}");
    }

    #[test]
    fn a_thin_line_survives_and_edges_come_out_crisp() {
        // 32 × 32 light grey with a one-texel dark line down column 10.
        let mut pixels = vec![180u8; 32 * 32];
        for y in 0..32 {
            pixels[y * 32 + 10] = 40;
        }
        let image = IndexedImage { width: 32, height: 32, pixels, ..Default::default() };
        let maps = build(Source { image: &image, gain: 1.0, kind: Kind { roughness: 0.5, metallic: 0.1, ..Default::default() } }, &palette(), &lut());
        let top = &maps.color[0];
        let row = 64usize;
        let at = |x: usize| top[(row * 128 + x) * 4] as f32;
        // The line, four texels wide now, is still dark; a few texels off it is the grey.
        let line = (40..44).map(at).fold(255.0, f32::min);
        assert!(line < 90.0, "line {line}");
        assert!(at(30) > 160.0 && at(60) > 160.0, "{} {}", at(30), at(60));
        // Crisp: from dark to light within about one source texel (four of these).
        let ramp = (36..50).filter(|&x| at(x) > 70.0 && at(x) < 150.0).count();
        assert!(ramp <= 4, "{ramp} texels between");
    }

    /// The palette's specks go (a pink fleck in a khaki takes its hue, a lone dark texel in it
    /// its colour); a painted lamp, vivid or bright, stays.
    #[test]
    fn specks_go_and_lamps_stay() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let khaki = lab([170, 165, 120]);
        let mut grid = Grid { w: 9, h: 9, data: vec![khaki; 81] };
        let (fleck, dark, lamp) = (lab([200, 150, 170]), lab([140, 136, 98]), lab([230, 40, 30]));
        grid.data[2 * 9 + 2] = fleck;
        grid.data[2 * 9 + 6] = dark;
        grid.data[6 * 9 + 4] = lamp;
        let clean = despeckle(&grid);
        let hue = |c: Lab| c[1].hypot(c[2]);
        assert!(dist2(clean.data[2 * 9 + 2], khaki) < dist2(fleck, khaki) * 0.25, "the fleck takes the khaki's hue");
        assert!((clean.data[2 * 9 + 2][0] - fleck[0]).abs() < 1e-4, "and keeps its light");
        assert!(dist2(clean.data[2 * 9 + 6], khaki) < 1e-6, "the lone dark texel goes");
        assert!((hue(clean.data[6 * 9 + 4]) - hue(lamp)).abs() < 1e-4, "the lamp stays");
    }

    /// A row of dots through a metal's grey (TA's ordered dither) evens out; a line a texel wide
    /// stays.
    #[test]
    fn ordered_dither_evens_out_and_lines_stay() {
        let grey = [0.6f32, 0.0, 0.0];
        let mut grid = Grid { w: 16, h: 16, data: vec![grey; 256] };
        for x in (0..16).step_by(2) {
            grid.data[5 * 16 + x] = [0.66, 0.0, 0.0];
        }
        for y in 0..16 {
            grid.data[y * 16 + 11] = [0.3, 0.0, 0.0];
        }
        let out = dedither(&grid);
        let row: Vec<f32> = (2..9).map(|x| out.data[5 * 16 + x][0]).collect();
        let (lo, hi) = row.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &l| (lo.min(l), hi.max(l)));
        assert!(hi - lo < 0.035, "the dots even out: {row:?}");
        assert!((0..16).all(|y| out.data[y * 16 + 11][0] == 0.3), "the line stays");
    }

    /// A diagonal edge stepped two texels at a time (TA's staircases) comes out a straight
    /// line: across the enlargement, where each row turns from one colour to the other lies
    /// on a line, not on steps.
    #[test]
    fn staircases_come_out_straight() {
        let mut pixels = vec![180u8; 32 * 32];
        for y in 0..32usize {
            // Steps two texels across for each two down: a 45-degree staircase in blocks.
            for x in 0..32usize {
                if x / 2 * 2 < y / 2 * 2 {
                    pixels[y * 32 + x] = 40;
                }
            }
        }
        let image = IndexedImage { width: 32, height: 32, pixels, ..Default::default() };
        let maps = build(Source { image: &image, gain: 1.0, kind: Kind { roughness: 0.5, metallic: 0.1, protected: true, ..Default::default() } }, &palette(), &lut());
        let top = &maps.color[0];
        // Each row's turning point (the first texel light again), from rows 20 to 100.
        let turns: Vec<f32> = (20..100usize)
            .map(|row| (0..128usize).find(|&x| top[(row * 128 + x) * 4] > 110).unwrap_or(0) as f32)
            .collect();
        // Off a straight line through them by little (the staircase's own is two texels' worth,
        // eight here).
        let n = turns.len() as f32;
        let (mx, my) = ((0..turns.len()).map(|i| i as f32).sum::<f32>() / n, turns.iter().sum::<f32>() / n);
        let slope = (0..turns.len()).map(|i| (i as f32 - mx) * (turns[i] - my)).sum::<f32>() / (0..turns.len()).map(|i| (i as f32 - mx).powi(2)).sum::<f32>();
        let worst = (0..turns.len()).map(|i| (turns[i] - (my + slope * (i as f32 - mx))).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1.5, "off the line by {worst} texels: {turns:?}");
    }

    /// A metal's ramp in bands of the palette's greys comes out smooth; a panel line across it
    /// stays crisp.
    #[test]
    fn banded_ramps_come_out_smooth_and_lines_stay() {
        // 32 × 32: a ramp across, five texels a band, one grey a step; a dark line down column
        // 24.
        let mut grid = Grid { w: 32, h: 32, data: vec![[0.0f32; 3]; 32 * 32] };
        for y in 0..32 {
            for x in 0..32 {
                grid.data[y * 32 + x] = [0.4 + (x / 5) as f32 * 0.035, 0.0, 0.0];
            }
            grid.data[y * 32 + 24] = [0.2, 0.0, 0.0];
        }
        let (out, ramp) = deband(&grid, 1.0);
        assert!(ramp[16 * 32 + 8] > 0.0 && ramp[16 * 32 + 24] == 0.0, "the bands ramp, the line does not");
        // Across the bands' steps (texels 4 to 11) the light now climbs in small steps.
        let row: Vec<f32> = (4..12).map(|x| out.data[16 * 32 + x][0]).collect();
        assert!(row.windows(2).all(|w| w[1] - w[0] < 0.02 && w[1] >= w[0] - 1e-5), "{row:?}");
        assert!((out.data[16 * 32 + 24][0] - 0.2).abs() < 1e-6, "the line stays");
    }

    /// A painting's palette static calms (a green fleck in a red rock takes the red's hue), its
    /// transparent texels stay so and its edge keeps its colour.
    #[test]
    fn a_paintings_static_calms() {
        let (w, h) = (9usize, 9usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 2..7 {
            for x in 2..7 {
                let i = (y * w + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[150, 60, 40, 255]);
            }
        }
        let fleck = (4 * w + 4) * 4;
        rgba[fleck..fleck + 3].copy_from_slice(&[80, 120, 50]);
        calm_sprite(w, h, &mut rgba);
        assert!(rgba[fleck] > rgba[fleck + 1], "the fleck takes the red's hue: {:?}", &rgba[fleck..fleck + 3]);
        assert_eq!(rgba[3], 0, "the transparent texels stay so");
        let corner = (2 * w + 2) * 4;
        assert!((rgba[corner] as i32 - 150).abs() < 12, "the edge keeps its colour: {:?}", &rgba[corner..corner + 3]);
    }

    /// A maroon row along a grey picture's edge (a hovercraft's skirt) goes; a red broader than a row,
    /// or on a corner of it only, is TA's.
    #[test]
    fn a_stray_red_row_at_an_edge_goes() {
        let (grey, maroon) = ([0.6, 0.0, 0.0], [0.4, 0.08, 0.02]);
        for (rows, across, goes) in [(1, 16, true), (1, 12, true), (2, 16, false), (1, 4, false)] {
            let mut paint = Grid { w: 16, h: 32, data: (0..16 * 32).map(|i| if i / 16 < rows && i % 16 < across { maroon } else { grey }).collect::<Vec<Lab>>() };
            unframed(&mut paint);
            assert_eq!(paint.data[0] == grey, goes, "{rows} rows of it, {across} texels across");
        }
    }

    /// A girder's rust, a pink and a khaki of TA's palette dithered into each other, is drawn as
    /// rust: the two come together round its hue, as strong a colour as they were mixed, a lamp among
    /// them left alone; and the same pink on grey steel, or beside a sign's red, stays. The colours are
    /// ArmBui2b's.
    #[test]
    fn a_girders_pinks_are_rust() {
        let hue = |c: Lab| c[2].atan2(c[1]).to_degrees();
        let lab = |c: [u8; 3]| to_lab(c.map(|v| lut()[usize::from(v)]));
        let (pink, khaki, brown) = (lab([155, 91, 99]), lab([119, 119, 87]), lab([83, 67, 51]));
        assert!(hue(pink) < 15.0 && hue(khaki) > 95.0);
        let (steel, red, lamp) = (lab([120, 122, 128]), lab([200, 40, 30]), lab([60, 130, 120]));
        let mut girder: Vec<Lab> = (0..64).map(|k| if k == 21 { lamp } else { [pink, khaki, pink, brown][k % 4] }).collect();
        let mean = |paint: &[Lab]| -> Lab { std::array::from_fn(|k| paint.iter().map(|c| c[k]).sum::<f32>() / paint.len() as f32) };
        let before = mean(&girder);
        rusted(&mut girder);
        let after = mean(&girder);
        assert!((25.0..50.0).contains(&hue(girder[0])) && (62.0..90.0).contains(&hue(girder[1])), "{:?}", &girder[..2]);
        assert!((hue(after) - hue(before)).abs() < 20.0, "{} and was {}", hue(after), hue(before));
        assert!((after[1].hypot(after[2]) / before[1].hypot(before[2]) - 1.0).abs() < 0.15, "{after:?} and was {before:?}");
        assert!(girder[0][0] < pink[0] && after[0] > before[0] * 0.88 && girder[21] == lamp);
        for paints in [[pink, steel, steel, steel], [pink, brown, red, brown]] {
            let mut plate: Vec<Lab> = (0..64).map(|k| paints[k % 4]).collect();
            let before = plate.clone();
            rusted(&mut plate);
            assert_eq!(plate, before);
        }
    }

    /// A solar cell's purple edges are its blue's shades: its hue, their light and strength kept. A
    /// purple that is a paint's own stays, and so does what is no purple.
    #[test]
    fn a_blues_purples_are_its_shades() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let (blue, edge, purple, gap, khaki) = (lab([35, 91, 135]), lab([11, 51, 87]), lab([43, 15, 71]), lab([15, 15, 15]), lab([90, 88, 60]));
        // Bars of blue four texels apart, every other texel down an edge of theirs purple.
        let cell = |i: usize| match (i % 8, i / 8) {
            (1 | 5, _) => blue,
            (0 | 4, y) if y % 2 == 0 => purple,
            (0 | 4, _) => edge,
            (7, _) => khaki,
            _ => gap,
        };
        let (hue, chroma) = (|c: Lab| c[2].atan2(c[1]).to_degrees(), |c: Lab| c[1].hypot(c[2]));
        let mut paint: Vec<Lab> = (0..64).map(cell).collect();
        blued(&mut paint);
        for (i, &out) in paint.iter().enumerate() {
            let was = cell(i);
            if was == purple {
                assert!((hue(out) - hue(blue)).abs() < 12.0 && out[0] == was[0] && (chroma(out) - chroma(was)).abs() < 1e-4, "{out:?}");
            } else {
                assert_eq!(out, was);
            }
        }
        let screens: Vec<Lab> = (0..64).map(|i| if i % 3 == 0 { gap } else if i % 7 == 0 { blue } else { purple }).collect();
        let mut paint = screens.clone();
        blued(&mut paint);
        assert_eq!(paint, screens, "a picture in purple is one");
    }

    /// A solar cell's frayed bars come out straight, as wide at the bottom as at the top; the frame
    /// across them stays, a line and no dashes.
    #[test]
    fn a_solar_cells_bars_are_straight() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let (blue, edges, gap, frame) = (lab([35, 91, 135]), [lab([11, 51, 87]), lab([39, 63, 87]), lab([7, 39, 71])], lab([15, 15, 15]), lab([91, 91, 91]));
        let dim = lab([36, 36, 36]);
        let cell = |x: usize, y: usize| match (x % 8, y) {
            (_, 15) => frame,
            (_, 16) => if x % 5 == 0 { frame } else { dim },
            (3 | 4, _) => blue,
            (2 | 5, y) => edges[(x + y * 2) % 3],
            _ => gap,
        };
        let mut grid = Grid { w: 32, h: 32, data: (0..32 * 32).map(|i| cell(i % 32, i / 32)).collect() };
        // (How much an edge's light goes up and down along it, the frame's rows left out.)
        let frayed = |grid: &Grid<Lab>| {
            let light: Vec<f32> = (0..32).filter(|y| !(15..17).contains(y)).map(|y| grid.data[y * 32 + 2][0]).collect();
            light.iter().copied().fold(0.0f32, f32::max) - light.iter().copied().fold(1.0f32, f32::min)
        };
        let before = frayed(&grid);
        even_bars(&mut grid);
        assert!(frayed(&grid) < before * 0.5, "{} of {before}", frayed(&grid));
        // (0.02: about the least difference one sees.)
        for i in 0..32 * 32 {
            let (x, y) = (i % 32, i / 32);
            let out = grid.data[i];
            match (x % 8, y) {
                (_, 15 | 16) => assert!((out[0] - grid.data[y * 32 + 16][0]).abs() < 0.05 && out[0] > dim[0], "the frame is a line: {out:?}"),
                (2 | 5, _) => assert!(out[0] > gap[0] + 0.08 && out[2] < -0.04, "an edge is blue to its end: {out:?}"),
                (3 | 4, _) => assert!(dist2(out, blue).sqrt() < 0.02, "the bar stays: {out:?}"),
                _ => assert!(dist2(out, gap).sqrt() < 0.02, "and the gap: {out:?}"),
            }
        }
        let light = |rows: &[Lab]| rows.iter().map(|c| c[0]).sum::<f32>() / 64.0;
        let painted: Vec<Lab> = (0..64).map(|i| cell(i % 32, 15 + i / 32)).collect();
        assert!((light(&grid.data[15 * 32..17 * 32]) - light(&painted)).abs() < 0.03, "as light as it was");
    }

    /// The two pale pinks the palette has where a grey near white is missing are that grey, as light
    /// as they were; a lamp's stay.
    #[test]
    fn the_palettes_palest_pinks_are_greys() {
        let mut palette = palette();
        palette.colors[201] = [255, 235, 243];
        palette.colors[202] = [255, 231, 255];
        let pixels: Vec<u8> = (0..32 * 32).map(|i| [235, 201, 255, 202][(i / 32 + i % 32) % 4]).collect();
        let image = IndexedImage { width: 32, height: 32, pixels, ..Default::default() };
        let texels = |protected: bool| -> Vec<[i32; 3]> {
            let maps = build(Source { image: &image, gain: 0.5, kind: Kind { roughness: 0.5, protected, ..Default::default() } }, &palette, &lut());
            maps.color[0].chunks(4).map(|c| [c[0], c[1], c[2]].map(i32::from)).collect()
        };
        let pink = |texels: &[[i32; 3]]| texels.iter().map(|c| (c[0] - c[1]).abs().max((c[2] - c[1]).abs())).max().unwrap();
        let (grey, lamp) = (texels(false), texels(true));
        assert!(pink(&grey) <= 1 && pink(&lamp) > 10, "{} and {}", pink(&grey), pink(&lamp));
        // (White at half its light is sRGB 188, 235 is 173.)
        assert!(grey.iter().all(|c| (172..=189).contains(&c[1])), "{:?}", &grey[..4]);
    }

    /// TA's chrome is steel, white and pale blue alike; the blue is darker than the white by more
    /// than TA's own light has it, or a cover painted in bands of the two is a blank slab, and a
    /// dark blue is not thrown to black.
    #[test]
    fn chrome_shows_its_blues_as_darker_steel() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let [white, pale, deep] = [[255, 255, 255], [199, 235, 243], [40, 62, 92]].map(lab);
        let steel = [white, pale, deep].map(chromes);
        assert!(steel.iter().all(|c| c[1].hypot(c[2]) < 0.02), "hardly a blue of its own: {steel:?}");
        assert!(steel[0][0] - steel[1][0] > (white[0] - pale[0]) * 1.5, "{} and {}", steel[0][0], steel[1][0]);
        assert!(steel[2][0] > deep[0] * 0.75, "{} of {}", steel[2][0], deep[0]);
        // The same in a whole picture of the two, side by side in bands.
        let mut palette = palette();
        palette.colors[201] = [199, 235, 243];
        let bands: Vec<u8> = (0..32 * 32).map(|i| if i % 32 < 16 { 255 } else { 201 }).collect();
        let image = IndexedImage { width: 32, height: 32, pixels: bands, ..Default::default() };
        let light = |chrome: bool| -> [f32; 2] {
            let maps = build(Source { image: &image, gain: 1.0, kind: Kind { roughness: 0.5, chrome, ..Default::default() } }, &palette, &lut());
            let at = |x: usize| {
                let texel = (64 * SIZE as usize + x) * 4;
                to_lab([0, 1, 2].map(|k| lut()[maps.color[0][texel + k] as usize]))[0]
            };
            [at(32), at(96)]
        };
        let (plain, chrome) = (light(false), light(true));
        assert!(chrome[0] - chrome[1] > (plain[0] - plain[1]) * 1.5, "{plain:?} and {chrome:?}");
    }

    /// A grey paint's lavender cast turns to steel's own cold blue-grey, less of it and none of its
    /// red, its light kept; a coloured one keeps its hue.
    #[test]
    fn bare_metal_is_cold_steel() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let chroma = |c: Lab| c[1].hypot(c[2]);
        let lavender = lab([200, 200, 225]);
        let grey: Vec<Lab> = (0..64).map(|k| if k % 2 == 0 { lavender } else { lab([90, 90, 98]) }).collect();
        let out = cold_steel(grey, 8);
        assert!(chroma(out[0]) < chroma(lavender) * 0.7 && chroma(out[0]) > 0.005, "some of the light lavender's colour goes");
        assert!(out[0][1] < 0.0 && out[0][2] < 0.0, "what is left is blue-grey, no violet");
        assert!((out[1][0] - lab([90, 90, 98])[0]).abs() < 0.01, "its light is its own");
        // Olive camouflage with grey in it (TA's ArmCam: as low in chroma on the whole) keeps its
        // colour.
        let olive = lab([110, 120, 70]);
        let camo: Vec<Lab> = (0..64).map(|k| if k % 3 == 0 { olive } else { lab([120, 120, 115]) }).collect();
        let out = cold_steel(camo, 8);
        assert!((chroma(out[0]) - chroma(olive)).abs() < 1e-4, "olive camouflage keeps its hue");
    }

    /// Violet windows in grey steel stay violet (`etch02`), as weak as lavender though they are;
    /// the purple of the palette's darkest greys goes the way of the lavender, and so does a strong
    /// one that is a lavender's other half in the dither.
    #[test]
    fn violet_windows_stay_lit() {
        let paint = |c: Lab, rest: Lab| -> Vec<Lab> { (0..64).map(|k| if k % 3 == 0 { c } else { rest }).collect() };
        let (steel, lavender) = ([0.42, 0.0, -0.006], [0.75, 0.006, -0.026]);
        for (purple, rest, stays) in [
            ([0.36, 0.03, -0.03], steel, true),
            ([0.16, 0.009, -0.013], [0.2, 0.0, -0.012], false),
            ([0.6, 0.04, -0.06], lavender, false),
        ] {
            let out = cold_steel(paint(purple, rest), 8)[0];
            assert_eq!(out[1] > purple[1] * 0.9, stays, "{purple:?} came out {out:?}");
            assert_eq!(out[1] < 0.002, !stays, "{purple:?} came out {out:?}");
        }
    }

    /// A blue the artist painted stays one (a Peewee's visor, `metal1b`): most of its colour and
    /// near its hue, where a lavender of the palette's loses both.
    #[test]
    fn blued_steel_stays_blue() {
        let lab = |rgb: [u8; 3]| to_lab(rgb.map(|c| lut()[c as usize]));
        let (chroma, hue) = (|c: Lab| c[1].hypot(c[2]), |c: Lab| c[2].atan2(c[1]).to_degrees().rem_euclid(360.0));
        for (painted, stays) in [([84, 122, 142], true), ([60, 92, 110], true), ([150, 146, 170], false)] {
            let paint = lab(painted);
            let out = cold_steel(vec![paint; 64], 8)[0];
            assert!((out[0] - paint[0]).abs() < 0.01, "{painted:?}: its light is its own");
            if stays {
                assert!(chroma(out) > chroma(paint) * 0.7 && (hue(out) - hue(paint)).abs() < 20.0, "{painted:?} came out {out:?}");
            } else {
                assert!(chroma(out) < chroma(paint) * 0.5 && hue(out) < 250.0, "{painted:?} came out {out:?}");
            }
        }
    }

    /// The teeth of a ramp's bands go, every row (or column) its mean; a picture is none.
    #[test]
    fn a_ramps_teeth_are_evened_out() {
        let shade = |k: usize| [0.2 + k as f32 * 0.02, -0.02, -0.03];
        // (Each row a third of the next one's shade, in the odd places of a dither.)
        let toothed = |line: usize, k: usize| shade(line + usize::from((k * 7 + line * 5) % 3 == 0));
        for turned in [false, true] {
            let grid = Grid { w: 32, h: 32, data: (0..32 * 32).map(|i| if turned { toothed(i % 32, i / 32) } else { toothed(i / 32, i % 32) }).collect() };
            let (lines, rows) = even_ramp(&grid).unwrap();
            assert!(rows != turned && lines.len() == 32);
            for (line, shaded) in lines.iter().enumerate() {
                assert!((shaded[0] - shade(line)[0] - 0.02 / 3.0).abs() < 1e-3, "the mean of the two it was mixed from");
            }
        }
        let picture: Vec<Lab> = (0..32 * 32).map(|i| if i % 32 < 12 && i / 32 > 9 { shade(1) } else { shade(20) }).collect();
        assert!(even_ramp(&Grid { w: 32, h: 32, data: picture }).is_none());
    }

    /// A ramp in a few broad bands of the palette's shades (a player's `Solgradb`, eight of them)
    /// runs evenly from the one to the next: each band's shade at its middle, no step left, the same
    /// all along it, and as light on the whole.
    #[test]
    fn a_ramp_runs_evenly_between_its_bands() {
        let light = |k: usize| 0.6 - 0.07 * k as f32;
        let lines: Vec<Lab> = (0..32).map(|y| [light(y / 4), 0.02, -0.1]).collect();
        let n = SIZE as usize;
        for rows in [true, false] {
            let out = ramped(&lines, rows);
            let at = |k: usize, along: usize| out[if rows { k * n + along } else { along * n + k }];
            for k in 0..n {
                assert_eq!(at(k, 0), at(k, 77), "one shade along it");
                if k > 0 {
                    let step = at(k - 1, 0)[0] - at(k, 0)[0];
                    assert!((-1e-6..0.07 / 16.0 + 1e-4).contains(&step), "{k}: a step of {step}");
                }
            }
            for band in 0..8 {
                assert!((at(band * 16 + 8, 0)[0] - light(band)).abs() < 0.07 / 6.0, "band {band}");
            }
            let mean = |lab: &[Lab]| lab.iter().map(|c| c[0]).sum::<f32>() / lab.len() as f32;
            assert!((mean(&out) - mean(&lines)).abs() < 1e-3);
        }
    }

    #[test]
    fn team_colours_keep_their_paint_and_have_no_relief() {
        let mut pixels = vec![200u8; 32 * 32];
        pixels[5] = 255;
        let image = IndexedImage { width: 32, height: 32, pixels, ..Default::default() };
        let maps = build(Source { image: &image, gain: 2.0, kind: Kind { roughness: 0.5, metallic: 0.1, protected: true, ..Default::default() } }, &palette(), &lut());
        let c = &maps.color[0];
        assert_eq!((c[64 * 4 * 128 + 64 * 4], c[64 * 4 * 128 + 64 * 4 + 2]), (40, 220));
        assert!(maps.physical[0].chunks(4).all(|p| p[0] == 128 && p[1] == 128));
        assert_eq!(maps.color.len(), MIP_COUNT as usize);
        assert_eq!(maps.color.last().unwrap().len(), 4);
    }
}
