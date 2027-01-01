//! A metal world's ground as plating. TA painted its metal worlds (Metal Heck, Core Prime) as one
//! dense hull: plates of every size, seams with a lit edge, bolts, gratings and rust, in the pale
//! pinks and greens its 256 colours had for them. From TA's distance they mix to worn grey; drawn
//! larger, in the perspective camera's light, they are a quilt of pastel patches.
//!
//! [`forge`] makes steel of that painting when the map's terrain is loaded (Reborn's worlds, the
//! perspective camera): every plate, seam and bolt stays where TA painted it. The dither's speckle
//! goes; what is left are the plates' own tones and their wear, in the greys of steel, and rust where
//! the paint is rusty; the seams are cut deeper, grime gathers along them, and each texel is given a
//! height (the tile atlas's alpha), by which the light finds the plates' edges, their seams and their
//! bolts (`hd_ground` in terrain.wgsl). What is painted on the plates in a strong, bright colour, such
//! as a hazard stripe, is a marking and keeps it; the purest and brightest of all are lamps ([`lamp`]), left
//! whole for the shader, which lights them (`lamp_of` there).
//!
//! A seam is told from speckle by its run: what is darker (or, along a lit edge, lighter) than the
//! paint a couple of pixels to either side is one only where it goes on so for seven pixels, along
//! the axes or the diagonals. A dot lighter than the paint round it is a bolt, unless dots lie thick:
//! those are the glints TA painted over the sunlit faces of its slopes, and go. The rest is weighed by
//! plain smoothing that stops at edges.
//!
//! Every tile is worked on with the tiles beside it where it lies first on the map, in two rounds:
//! what each texel is of ([`Marks`]), then the steel.

use crate::terrain_strands::TilePixels;
use crate::util::linear_to_srgb;
use rayon::prelude::*;

const TILE: usize = 32;
/// Pixels of context round a tile (from the tiles beside it on the map): as far as the filters
/// below reach, one after another.
const BORDER: usize = 17;
const SIDE: usize = TILE + 2 * BORDER;
const AREA: usize = SIDE * SIDE;

/// How light the plating is on the whole (sRGB, 0..1), and how far a map's own is drawn there: as light as
/// TA painted it (with [`crate::terrain_detail::WorldGrade::PLATING`]), or dark units are lost on it, and
/// every unit's shadow.
const KEY: f32 = 0.48;
const KEY_PULL: f32 = 0.85;
/// How much the plates' tones are drawn together (the ground is what units are seen against: not the
/// liveliest thing there), and how much of the light and shade TA painted over whole faces of a slope goes
/// (the light is the game's own).
const CLOSER: f32 = 0.42;
const EVENED: f32 = 0.55;
/// How much of the wear within the plates shows, and of the finest speckle.
const WEAR: f32 = 1.0;
const SPECK: f32 = 0.25;
/// What is lighter than this is drawn in.
const KNEE: f32 = 0.6;
/// How dark the seams are cut and how much grime lies along them, each with the most it takes of the steel's
/// light (where seams lie thick they would be a black net), and how much their lit edges and the bolts gleam.
const SEAM: f32 = 2.2;
const SEAM_MOST: f32 = 0.52;
const GRIME: f32 = 0.8;
const GRIME_MOST: f32 = 0.22;
const EDGE: f32 = 0.3;
const BOLT: f32 = 0.8;
/// How much of its own colour the steel keeps, and how dark rust is beside it.
const COLOUR: f32 = 0.25;
const RUST_VALUE: f32 = 0.8;
/// How light a marking is, as a share of its paint. (A lamp's is whole: that tells the two apart in the
/// shader.)
const MARKING: f32 = 0.85;
/// Rust (rgb, brought to a luma of 1 where it is used), and how much of a rusty place's colour is its.
const RUST: [f32; 3] = [1.52, 0.86, 0.56];
const RUST_SHARE: f32 = 0.6;
/// How many of the alpha's steps (0..1) a height of 1 (a step of paint from black to white) is.
pub(crate) const HEIGHT_SCALE: f32 = 1.1;

/// A tile's texels as plating, row by row: the colour (sRGB) and the height (128 level with the plates
/// round it).
pub(crate) type PlateTexels = [[u8; 4]; TILE * TILE];

/// What [`forge`] goes by: every tile's pixels; the tile `shown` at each tile position (`across` ×
/// `down`); whether the ground there is `land` (above the sea); and the painted sea's colour (sRGB,
/// 0..1) where the map has one, which stays as painted (by its shore and beyond it, [`Round::shore`]: a wall in
/// the shade is painted as dark as the seas of most metal worlds).
pub(crate) struct Painting<'a> {
    pub tiles: &'a [TilePixels],
    pub shown: &'a [u16],
    pub across: usize,
    pub down: usize,
    pub land: &'a [bool],
    pub sea: Option<[f32; 3]>,
}

/// The map's tiles as plating (see the module), one for each of `painting.tiles`.
pub(crate) fn forge(painting: &Painting) -> Vec<PlateTexels> {
    let Painting { tiles, shown, across, down, land, .. } = *painting;
    if across == 0 || down == 0 || shown.len() < across * down || land.len() < across * down {
        return tiles.par_iter().map(|t| std::array::from_fn(|i| [t[i][0], t[i][1], t[i][2], 128])).collect();
    }
    // How light each tile is, the map's middling tile on land, and round each tile position the light
    // and shade of the ground at large.
    let means: Vec<f32> = tiles.par_iter().map(|t| t.iter().map(|p| luma(p.map(|v| v as f32 / 255.0))).sum::<f32>() / (TILE * TILE) as f32).collect();
    let mean = |pos: usize| means.get(shown[pos] as usize).copied().unwrap_or(0.0);
    let mut lights: Vec<f32> = (0..across * down).filter(|&p| land[p]).map(mean).collect();
    if lights.is_empty() {
        lights = (0..across * down).map(mean).collect();
    }
    let middle = lights.len() / 2;
    let region = *lights.select_nth_unstable_by(middle, f32::total_cmp).1;
    let at_large = at_large(across, down, |pos| if land[pos] { mean(pos) } else { region });
    // The tiles round each tile where it lies first (at the map's edges, and round a tile that lies
    // nowhere, the tile itself), and the light at large there, the mean of all its places (at its middle
    // and at the eight tiles' beside it).
    let mut round: Vec<Round> = (0..tiles.len()).map(|t| Round { tiles: [t; 9], light: [0.0; 9], places: 0, shore: false }).collect();
    for pos in 0..across * down {
        let Some(r) = round.get_mut(shown[pos] as usize) else { continue };
        let beside = |k: usize| {
            let (x, y) = ((pos % across + k % 3).checked_sub(1)?, (pos / across + k / 3).checked_sub(1)?);
            (x < across && y < down).then_some(y * across + x)
        };
        for k in 0..9 {
            r.light[k] += at_large[beside(k).unwrap_or(pos)];
            r.shore |= beside(k).is_some_and(|p| !land[p]);
            if let Some(tile) = beside(k).map(|p| shown[p] as usize).filter(|&t| r.places == 0 && t < tiles.len()) {
                r.tiles[k] = tile;
            }
        }
        r.places += 1;
    }
    let marks: Vec<Marks> = round.par_iter().map(|r| marks(|k| &tiles[r.tiles[k]])).collect();
    round
        .par_iter()
        .enumerate()
        .map(|(t, r)| {
            let light = if r.places > 0 { r.light.map(|s| s / r.places as f32) } else { [means[t]; 9] };
            plate(|k| (&tiles[r.tiles[k]], &marks[r.tiles[k]]), &light, region, painting.sea.filter(|_| r.shore))
        })
        .collect()
}

/// What lies round a tile: the tiles beside it, row by row (itself the fifth), and how light the ground
/// at large is there, summed over its `places`; and whether any of those is by the `shore`: ground under the sea
/// there, or beside it.
struct Round {
    tiles: [usize; 9],
    light: [f32; 9],
    places: u32,
    shore: bool,
}

/// Every texel of the patch round a tile, by the tiles beside it (0..9, as [`Round::tiles`]): the first
/// texel of each piece of a row in the patch, the tile, the texel there, and how many follow.
fn pieces() -> impl Iterator<Item = (usize, usize, usize, usize)> {
    (0..SIDE).flat_map(|y| {
        let (row, from) = ((y + TILE - BORDER) / TILE, (y + TILE - BORDER) % TILE * TILE);
        [(0, row * 3, from + TILE - BORDER, BORDER), (BORDER, row * 3 + 1, from, TILE), (BORDER + TILE, row * 3 + 2, from, BORDER)]
            .map(|(x, tile, texel, count)| (y * SIDE + x, tile, texel, count))
    })
}

/// The means of the tiles (`mean`, by tile position) blurred over the tiles beside them.
fn at_large(across: usize, down: usize, mean: impl Fn(usize) -> f32) -> Vec<f32> {
    let grid: Vec<f32> = (0..across * down).map(mean).collect();
    let blurred = |src: &[f32], step: usize, along: usize, place: fn(usize, usize) -> usize| -> Vec<f32> {
        (0..src.len())
            .map(|i| {
                let p = place(i, across);
                let (a, b) = (if p > 0 { src[i - step] } else { src[i] }, if p + 1 < along { src[i + step] } else { src[i] });
                0.25 * a + 0.5 * src[i] + 0.25 * b
            })
            .collect()
    };
    let rows = blurred(&grid, 1, across, |i, w| i % w);
    blurred(&rows, across, down, |i, w| i / w)
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A value, or a byte of one, for each texel of a patch. (On the stack: hundreds of thousands of them are
/// filled one after another, on every core, and a heap has a lock.)
type Plane = [f32; AREA];
type Bytes = [u8; AREA];

/// The offset of a step across and down the patch.
const RIGHT: isize = 1;
const DOWN: isize = SIDE as isize;

/// What each of a tile's texels is of, in 255ths of the paint's range: how deep in a seam, how high on a
/// lit edge, how much lighter a dot than what lies round it, and how surely those dots are glints.
type Marks = [[u8; 4]; TILE * TILE];

/// The greatest (`MOST`) or the least of `p` at each texel and the `run` steps of `step` either way
/// from it, for the texels at least `edge` in from the patch's sides (`across`) and its top and foot.
fn reach<const MOST: bool>(p: &Bytes, step: isize, run: isize, across: usize, edge: usize) -> Bytes {
    let mut out = [0; AREA];
    let n = SIDE - 2 * across;
    for y in edge..SIDE - edge {
        let a = y * SIDE + across;
        let row = &mut out[a..a + n];
        row.copy_from_slice(&p[a..a + n]);
        for k in (-run..=run).filter(|&k| k != 0) {
            let o = (a as isize + k * step) as usize;
            for (d, &s) in row.iter_mut().zip(&p[o..o + n]) {
                *d = if MOST { (*d).max(s) } else { (*d).min(s) };
            }
        }
    }
    out
}

/// `p` without what is darker (`MOST`, a closing) or lighter (an opening) than what lies two pixels to
/// either side of it: known `edge` in from the patch's edge, the result four further in.
fn filled<const MOST: bool, const LEAST: bool>(p: &Bytes, edge: usize) -> Bytes {
    let a = reach::<MOST>(p, RIGHT, 2, edge + 2, edge);
    let a = reach::<MOST>(&a, DOWN, 2, edge + 2, edge + 2);
    let a = reach::<LEAST>(&a, RIGHT, 2, edge + 4, edge + 2);
    reach::<LEAST>(&a, DOWN, 2, edge + 4, edge + 4)
}

/// What of `p` runs on for seven pixels along an axis, or five along a diagonal: known `edge` in from
/// the patch's edge, the result six further in.
fn runs(p: &Bytes, edge: usize) -> Bytes {
    let mut best = [0; AREA];
    for (step, run) in [(RIGHT, 3), (DOWN, 3), (DOWN + RIGHT, 2), (DOWN - RIGHT, 2)] {
        let least = reach::<false>(p, step, run, edge + 3, edge + 3);
        let whole = reach::<true>(&least, step, run, edge + 6, edge + 6);
        for (b, w) in best.iter_mut().zip(whole) {
            *b = w.max(*b);
        }
    }
    best
}

/// What the texels of a tile are of, by the paint of the tiles round it (`tile`, 0..9).
fn marks<'a>(tile: impl Fn(usize) -> &'a TilePixels) -> Marks {
    let mut light: Plane = [0.0; AREA];
    for (at, k, texel, count) in pieces() {
        for (l, c) in light[at..at + count].iter_mut().zip(&tile(k)[texel..texel + count]) {
            *l = luma(c.map(|v| v as f32 / 255.0));
        }
    }
    let [fine] = smoothed([&light], 1, 0.3, 1);
    let fine: Bytes = fine.map(|v| (v * 255.0 + 0.5) as u8);
    let less = |a: &Bytes, b: &Bytes| -> Bytes { std::array::from_fn(|i| a[i].saturating_sub(b[i])) };
    // (Its light dots first: between two of them the paint would pass for a seam.)
    let plain = runs(&fine, 1);
    let dots = less(&fine, &plain);
    let (closed, opened) = (filled::<true, false>(&plain, 7), filled::<false, true>(&plain, 7));
    let (seams, edges) = (runs(&less(&closed, &plain), 11), runs(&less(&plain, &opened), 11));
    // How thick the dots lie, over eleven texels each way: down each column first, then along each row of
    // the tile.
    let thick: [f32; 256] = std::array::from_fn(|v| smoothstep(0.06, 0.16, v as f32 / 255.0) / 121.0);
    let mut out = [[0u8; 4]; TILE * TILE];
    let mut columns = [0.0f32; TILE + 10];
    for y in 0..TILE {
        columns.fill(0.0);
        for down in 0..11 {
            let a = (y + BORDER - 5 + down) * SIDE + BORDER - 5;
            for (c, &d) in columns.iter_mut().zip(&dots[a..]) {
                *c += thick[d as usize];
            }
        }
        for x in 0..TILE {
            let i = (y + BORDER) * SIDE + x + BORDER;
            let glint = smoothstep(0.06, 0.12, columns[x..x + 11].iter().sum());
            out[y * TILE + x] = [seams[i], edges[i], dots[i], (glint * 255.0 + 0.5) as u8];
        }
    }
    out
}

/// `planes` smoothed over the eight texels `step` away, each weighed by how near its value is (all the
/// planes' together): `range` the difference that halves a texel's weight or so. For the texels `edge` in
/// from the patch's edge.
fn smoothed<const N: usize>(planes: [&Plane; N], step: isize, range: f32, edge: usize) -> [Plane; N] {
    const TAPS: [(isize, isize, f32); 8] = [(-1, -1, 0.36), (0, -1, 0.6), (1, -1, 0.36), (-1, 0, 0.6), (1, 0, 0.6), (-1, 1, 0.36), (0, 1, 0.6), (1, 1, 0.36)];
    let mut out: [Plane; N] = [[0.0; AREA]; N];
    let n = SIDE - 2 * edge;
    let fall = 1.0 / (range * range);
    let mut weights = [0.0f32; SIDE];
    for y in edge..SIDE - edge {
        let a = y * SIDE + edge;
        let here: [&[f32]; N] = planes.map(|p| &p[a..a + n]);
        let weights = &mut weights[..n];
        weights.fill(1.0);
        for (o, h) in out.iter_mut().zip(here) {
            o[a..a + n].copy_from_slice(h);
        }
        for (dx, dy, near) in TAPS {
            let o = (a as isize + step * (dy * DOWN + dx)) as usize;
            let there: [&[f32]; N] = planes.map(|p| &p[o..o + n]);
            let mut taps = [0.0f32; SIDE];
            let taps = &mut taps[..n];
            for k in 0..N {
                for ((t, &a), &b) in taps.iter_mut().zip(here[k]).zip(there[k]) {
                    *t += (a - b) * (a - b);
                }
            }
            for (t, w) in taps.iter_mut().zip(weights.iter_mut()) {
                let d = 1.0 + *t * fall;
                *t = near / (d * d);
                *w += *t;
            }
            for (o, there) in out.iter_mut().zip(there) {
                for ((o, &t), &b) in o[a..a + n].iter_mut().zip(taps.iter()).zip(there) {
                    *o += t * b;
                }
            }
        }
        for o in &mut out {
            for (o, &w) in o[a..a + n].iter_mut().zip(weights.iter()) {
                *o /= w;
            }
        }
    }
    out
}

/// One tile as plating: `tile` the paint and the marks of the tiles round it (0..9), `light` how light the
/// ground at large is at its middle and at the eight tiles' beside it, `region` on the whole map.
fn plate<'a>(tile: impl Fn(usize) -> (&'a TilePixels, &'a Marks), light: &[f32; 9], region: f32, sea: Option<[f32; 3]>) -> PlateTexels {
    let mut paint: [Plane; 3] = [[0.0; AREA]; 3];
    let [mut seams, mut edges, mut lines, mut bolts]: [Plane; 4] = [[0.0; AREA]; 4];
    for (at, k, texel, count) in pieces() {
        let (colours, marks) = tile(k);
        for (i, (c, m)) in (at..).zip(colours[texel..texel + count].iter().zip(&marks[texel..texel + count])) {
            let [seam, edge, dot, glint] = m.map(|v| v as f32 / 255.0);
            // (A glint goes by as much as it is lighter than what lies round it, in its own colour.)
            let c = c.map(|v| v as f32 / 255.0);
            let whole = 1.0 - (dot * glint / luma(c).max(1e-3)).min(0.8);
            for (p, v) in paint.iter_mut().zip(c) {
                p[i] = v * whole;
            }
            (seams[i], edges[i]) = (seam, edge);
            lines[i] = edge - seam + dot * (1.0 - glint);
            bolts[i] = smoothstep(0.2, 0.34, dot) * 0.16 * (1.0 - glint);
        }
    }
    // The paint without its dither, then without its seams, edges and dots (the plates and their wear), then
    // the plates' own tones; each as far round the tile as the next one asks for.
    let calm = smoothed(paint.each_ref(), 1, 0.14, BORDER - 10);
    let calm = smoothed(calm.each_ref(), 1, 0.12, BORDER - 9);
    let light_of: Plane = std::array::from_fn(|i| luma([calm[0][i], calm[1][i], calm[2][i]]));
    let body: Plane = std::array::from_fn(|i| (light_of[i] - lines[i]).clamp(0.0, 1.0));
    let [body] = smoothed([&body], 2, 0.1, BORDER - 7);
    let [tone] = smoothed([&body], 1, 0.1, BORDER - 6);
    let [tone] = smoothed([&tone], 2, 0.1, BORDER - 4);
    let [tone] = smoothed([&tone], 4, 0.1, BORDER);
    let hue = smoothed(calm.each_ref(), 2, 0.22, BORDER);

    let key = region + (KEY - region) * KEY_PULL;
    let rust = RUST.map(|v| v / luma(RUST));
    let mut out = [[0u8; 4]; TILE * TILE];
    for y in 0..TILE {
        for x in 0..TILE {
            let i = (y + BORDER) * SIDE + x + BORDER;
            let own = tile(4).0[y * TILE + x];
            if lamp(own) {
                out[y * TILE + x] = [own[0], own[1], own[2], 128];
                continue;
            }
            // The light at large there, between the tiles' middles.
            let (u, v) = ((x as f32 + 0.5) / TILE as f32 + 0.5, (y as f32 + 0.5) / TILE as f32 + 0.5);
            let (cx, cy) = (u as usize, v as usize);
            let (fx, fy) = (u - cx as f32, v - cy as f32);
            let at = |x: usize, y: usize| light[(cy + y) * 3 + cx + x];
            let large = (at(0, 0) * (1.0 - fx) + at(1, 0) * fx) * (1.0 - fy) + (at(0, 1) * (1.0 - fx) + at(1, 1) * fx) * fy;
            let stands = tone[i] - region - (large - region) * EVENED;
            let mut l = key + stands * (1.0 - CLOSER) + (body[i] - tone[i]) * WEAR + (light_of[i] - body[i]) * SPECK;
            if l > KNEE {
                l = KNEE + (l - KNEE) * 0.45;
            }
            // The colour, by the paint's round it: a marking's whole, strong and bright as none of TA's
            // own plating is; rust where it is a brown or an orange; else steel, with a little of the
            // paint's own.
            let c = [hue[0][i], hue[1][i], hue[2][i]];
            let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let strong = (most - least) / most.max(1e-3);
            let marking = smoothstep(0.38, 0.52, strong) * smoothstep(0.48, 0.6, most);
            let warm = c[0] - c[2];
            let turn = (c[1] - c[2]) / warm.max(1e-3);
            let rusty = smoothstep(0.045, 0.15, warm) * smoothstep(0.0, 0.12, turn) * (1.0 - smoothstep(0.68, 0.85, turn)) * smoothstep(0.0, 0.03, c[0] - c[1]) * (1.0 - marking);
            let vivid = (smoothstep(0.42, 0.62, strong) * (1.0 - rusty)).max(marking);
            // The grime along the seams (a marking's black stripes gather none), then the seams themselves,
            // their edges and the bolts.
            let grime = (-2..=2).flat_map(|dy: isize| (-2..=2).map(move |dx: isize| (i as isize + dy * DOWN + dx) as usize)).map(|j| seams[j]).sum::<f32>() / 25.0;
            l += (body[i] * MARKING - l) * marking;
            l *= (1.0 - (grime * GRIME).min(GRIME_MOST) * (1.0 - marking)) * (1.0 - (seams[i] * SEAM).min(SEAM_MOST));
            l += edges[i] * EDGE + bolts[i] * BOLT;
            let green = smoothstep(0.0, 0.08, c[1] - c[0].max(c[2]));
            let keep = COLOUR * (1.0 - 0.35 * green);
            let keep = keep + (1.0 - keep) * vivid;
            l = (l * (1.0 - rusty * (1.0 - RUST_VALUE))).clamp(0.015, 1.0);
            let own = c.map(|v| v / luma(c).max(1e-3));
            // (The sea stays as painted.)
            let wet = sea.map_or(0.0, |s| 1.0 - smoothstep(0.03, 0.07, ((c[0] - s[0]).powi(2) + (c[1] - s[1]).powi(2) + (c[2] - s[2]).powi(2)).sqrt()));
            let height = stands * 0.35 - seams[i] * 1.2 + edges[i] * 0.9 + bolts[i];
            let texel = &mut out[y * TILE + x];
            for k in 0..3 {
                let steel = 1.0 + (own[k] - 1.0) * keep;
                let v = l * (steel + (RUST_SHARE * rust[k] + (1.0 - RUST_SHARE) * own[k] - steel) * rusty);
                texel[k] = ((v + (paint[k][i] - v) * wet) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
            texel[3] = ((0.5 + height * (1.0 - wet) * HEIGHT_SCALE) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Whether a texel is a lamp's: one of the palette's few pure colours that are as bright as it has them (the
/// red, orange and yellow of its flames, its lightest green and cyan), in which TA painted none of its metal
/// worlds' plating and our own maps' painter nothing but lamps (`LAMPS` in ta_tools' mapgen/art/hull.rs).
fn lamp([r, g, b]: [u8; 3]) -> bool {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    most as u32 >= 2 * least as u32 && (r.max(g) >= 250 || (g >= 230 && r < 92))
}

/// A painted sea's colour (the square root of linear rgb, as `PaintedSea::shore_uniforms` has it) as
/// [`Painting::sea`] is.
pub(crate) fn painted_colour(root: glam::Vec3) -> [f32; 3] {
    root.to_array().map(|v| linear_to_srgb(v * v) as f32 / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: [u8; 3] = [110, 108, 112];

    /// A map `across` × `down` tiles, each its own, painted by `paint` (by art pixel), and forged; with a `sea` of
    /// that colour from that column of tiles on.
    fn forged(across: usize, down: usize, sea: Option<([u8; 3], usize)>, paint: impl Fn(usize, usize) -> [u8; 3]) -> impl Fn(usize, usize) -> [u8; 4] {
        let tiles: Vec<TilePixels> = (0..across * down).map(|t| std::array::from_fn(|i| paint(t % across * TILE + i % TILE, t / across * TILE + i / TILE))).collect();
        let shown: Vec<u16> = (0..tiles.len() as u16).collect();
        let land: Vec<bool> = (0..tiles.len()).map(|t| sea.is_none_or(|(_, from)| t % across < from)).collect();
        let plates = forge(&Painting { tiles: &tiles, shown: &shown, across, down, land: &land, sea: sea.map(|(c, _)| c.map(|v| v as f32 / 255.0)) });
        move |x, y| plates[y / TILE * across + x / TILE][y % TILE * TILE + x % TILE]
    }

    fn hash(x: usize, y: usize) -> usize {
        let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        ((h ^ h >> 13).wrapping_mul(0xc2b2_ae35) >> 24) as usize
    }

    /// TA's dither: two shades, `apart` either way of `c`, as a hash has them.
    fn dithered(c: [u8; 3], x: usize, y: usize, apart: u8) -> [u8; 3] {
        c.map(|v| if hash(x, y) > 127 { v.saturating_add(apart) } else { v.saturating_sub(apart) })
    }

    fn light(c: [u8; 4]) -> f32 {
        luma([c[0], c[1], c[2]].map(|v| v as f32 / 255.0))
    }

    /// Plates lie level and calm; a seam between two is dark and sunk its whole length, over the tiles'
    /// edges too; a lit edge and a bolt stand out; what TA dithered is no seam.
    #[test]
    fn seams_are_sunk_and_bolts_stand_out() {
        let at = forged(4, 4, None, |x, y| match (x, y) {
            (_, 60) => [40, 38, 40],
            (_, 61) => [170, 168, 170],
            (x, y) if x % 24 / 2 == 5 && y / 2 == 40 => [230, 228, 230],
            _ => dithered(GREY, x, y, 8),
        });
        let plate = at(30, 100);
        for x in 8..120 {
            let (seam, edge) = (at(x, 60), at(x, 61));
            assert!(light(seam) < light(plate) * 0.6 && seam[3] < plate[3] - 25, "{x}: {seam:?} by {plate:?}");
            assert!(light(edge) > light(plate) && edge[3] > plate[3] + 8, "{x}: {edge:?} by {plate:?}");
            for y in 88..120 {
                assert!((light(at(x, y)) - light(plate)).abs() < 0.05 && at(x, y)[3].abs_diff(plate[3]) <= 12, "{x},{y}: {:?} by {plate:?}", at(x, y));
            }
        }
        for x in (0..5).map(|k| 10 + k * 24) {
            let bolt = at(x, 80);
            assert!(light(bolt) > light(plate) + 0.05 && bolt[3] > plate[3] + 12, "{x}: {bolt:?} by {plate:?}");
        }
    }

    /// Lamps keep the colours that tell the shader they shine; what is painted as strongly and nearly as bright
    /// is a marking, and dimmer.
    #[test]
    fn lamps_stay_whole() {
        let lamps = [[255, 131, 0], [255, 71, 0], [255, 191, 0], [255, 255, 0], [115, 255, 223], [87, 231, 191], [123, 255, 119]];
        for c in lamps {
            let at = forged(3, 3, None, |x, y| if (44..47).contains(&x) && (50..53).contains(&y) { c } else { GREY });
            assert!(lamp(c));
            assert_eq!(at(45, 51)[..3], c);
        }
        for c in [[239, 187, 51], [243, 211, 79], [231, 123, 15], [227, 199, 115], [123, 151, 255], [67, 111, 239], [235, 235, 230]] {
            let at = forged(3, 3, None, |x, y| if (40..60).contains(&x) && (40..60).contains(&y) { c } else { GREY });
            // (Of 218 on, 0.7 of light, the shader takes for a lamp's.)
            assert!(!lamp(c) && at(50, 50)[..3].iter().all(|&v| v < 218), "{c:?}: {:?}", at(50, 50));
        }
    }

    /// Where light dots lie thick they are glints TA painted on a sunlit face, not bolts: they go.
    #[test]
    fn painted_glints_go() {
        // (A dot in every five pixels' square, somewhere in it.)
        let glint = |x: usize, y: usize| {
            let h = hash(x / 5, y / 5);
            (h % 4..h % 4 + 2).contains(&(x % 5)) && (h / 4 % 4..h / 4 % 4 + 2).contains(&(y % 5))
        };
        let at = forged(4, 4, None, |x, y| if glint(x, y) { [235, 235, 230] } else { GREY });
        let (mut least, mut most, mut low, mut high) = (1.0f32, 0.0f32, 255, 0);
        for y in 40..88 {
            for x in 40..88 {
                let c = at(x, y);
                (least, most, low, high) = (least.min(light(c)), most.max(light(c)), low.min(c[3]), high.max(c[3]));
            }
        }
        // (As painted the dots are twice as light as the steel.)
        assert!(most - least < 0.12, "light from {least} to {most}");
        assert!(high - low < 24, "height from {low} to {high}");
    }

    /// Steel is grey whatever pink or green stood for it, rust is redder than TA's dull brown of it, a
    /// marking keeps its yellow, and the painted sea stays as it is.
    #[test]
    fn steel_rust_and_markings() {
        let colours = [[176, 140, 150], [130, 150, 120], [83, 67, 51], [203, 175, 83], [30, 60, 90]];
        let at = forged(10, 2, Some(([30, 60, 90], 8)), |x, _| colours[x / 64]);
        let kept = |k: usize| at(k * 64 + 32, 32);
        let hue = |c: [u8; 4]| (c[0] as f32 - c[2] as f32) / light(c) / 255.0;
        for k in 0..2 {
            let c = kept(k);
            assert!(c[0].abs_diff(c[1]).max(c[1].abs_diff(c[2])) < 16, "steel: {c:?}");
        }
        let painted = |k: usize| hue([colours[k][0], colours[k][1], colours[k][2], 0]);
        assert!(hue(kept(2)) > painted(2) + 0.15, "rust: {:?}", kept(2));
        assert!((hue(kept(3)) - painted(3)).abs() < 0.05 && light(kept(3)) > 0.8 * light([203, 175, 83, 0]), "a marking: {:?}", kept(3));
        assert_eq!(kept(4), [30, 60, 90, 128], "the sea");
    }

    /// A wall in the shade, painted as dark as the sea, is steel all over, none of it kept as the sea; the sea stays as
    /// painted.
    #[test]
    fn a_wall_in_the_shade_is_no_sea() {
        let paint = |x: usize, y: usize| match x {
            0..96 => dithered(GREY, x, y, 8),
            96..192 => if x % 5 < 2 { [31, 31, 31] } else { dithered([11, 12, 11], x, y, 6) },
            192..288 => dithered(GREY, x, y, 8),
            _ => [5, 18, 7],
        };
        let at = forged(12, 3, Some(([5, 18, 7], 9)), paint);
        for y in 0..96 {
            for x in 100..188 {
                assert!(light(at(x, y)) > 0.15, "{x},{y}: {:?}, painted {:?}", at(x, y), paint(x, y));
            }
            assert!((300..384).all(|x| at(x, y) == [5, 18, 7, 128]), "row {y}");
        }
    }

    /// The forged tiles of a ground that repeats meet as they do inside them, wherever a tile's edge falls.
    #[test]
    fn tiles_meet_as_they_did() {
        let paint = |x: usize, y: usize| {
            let seam = x % 23 == 4 || y % 29 == 7;
            dithered(if seam { [50, 48, 50] } else { [90 + (x / 23 * 31 % 40) as u8, 95 + (y / 29 * 17 % 30) as u8, 100] }, x, y, 6)
        };
        // (The same ground, its tiles cut nine pixels further on.)
        let (a, b) = (forged(8, 8, None, paint), forged(8, 8, None, |x, y| paint(x + 9, y + 9)));
        let mut worst = 0;
        for y in 64..180 {
            for x in 64..180 {
                let (p, q) = (a(x + 9, y + 9), b(x, y));
                worst = worst.max((0..4).map(|k| p[k].abs_diff(q[k])).max().unwrap());
            }
        }
        // (Only the light at large, a tile's mean, goes by where the tiles lie.)
        assert!(worst <= 10, "{worst}");
    }

    /// Every installed metal map's tiles forged: how long that takes, on one core and on all; and, with
    /// `TA_PLATE_OUT=<dir>`, `TA_PLATE_SIZE` (640) pixels of each map from `TA_PLATE_AT=x,y` (its middle) on:
    /// as painted, as plating, its heights, and the map's own (the ground under its sea blue), with how far what is
    /// painted there lies from the sea's colour (`TA_PLATE_MAPS=a,b` those whose names begin so).
    #[test]
    #[ignore = "requires the locally installed original game"]
    fn installed_metal_maps_forged() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let vfs = ta_vfs::mods::mount(Some(&root), None, &[], &|m| m.manifest.id.clone()).vfs;
        let palette = ta_formats::image::Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let wanted = std::env::var("TA_PLATE_MAPS").unwrap_or_else(|_| "metal heck,core prime,block wars,metal isles,coremageddon".into()).to_ascii_lowercase();
        let size: usize = std::env::var("TA_PLATE_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(640);
        for path in vfs.list("maps", Some("tnt"), false) {
            let name = path.rsplit('/').next().unwrap().trim_end_matches(".tnt").to_string();
            if !wanted.split(',').any(|w| name.starts_with(w)) { continue }
            let map = ta_formats::tnt::TntMap::parse(&vfs.read(&path).unwrap()).unwrap();
            let (across, down) = ((map.width / 2) as usize, (map.height / 2) as usize);
            let tiles: Vec<TilePixels> = map.tiles.iter().map(|t| std::array::from_fn(|i| palette.rgb(t[i]))).collect();
            // (The sea as the renderer measures it, where the map has one.)
            let field = crate::terrain::HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: map.sea_level as f32, display: Vec::new() };
            let land: Vec<bool> = (0..across * down).map(|p| field.tile_on_land(p % across, p / across)).collect();
            let sea = crate::water::PaintedSea::measure(&map, &palette, &field).map(|p| painted_colour(glam::Vec3::from(p.sea).powf(0.5)));
            let painting = Painting { tiles: &tiles, shown: &map.tile_map, across, down, land: &land, sea };
            if let Some(s) = sea {
                let mut far: Vec<f32> = (0..across * down).filter(|&p| !land[p]).flat_map(|p| tiles[map.tile_map[p] as usize].iter()).map(|c| (0..3).map(|k| (c[k] as f32 / 255.0 - s[k]).powi(2)).sum::<f32>().sqrt()).collect();
                far.sort_by(f32::total_cmp);
                let at = |q: f32| far.get((far.len() as f32 * q) as usize).copied().unwrap_or(0.0);
                println!("{name}: a sea of {:?}, {} tile positions under it, its paint {:.3} {:.3} {:.3} {:.3} {:.3} off (5, 25, 50, 75, 95%)", s.map(|v| (v * 255.0) as u8), far.len() / 1024, at(0.05), at(0.25), at(0.5), at(0.75), at(0.95));
            }
            let start = std::time::Instant::now();
            let plates = forge(&painting);
            let all = start.elapsed().as_secs_f64() * 1000.0;
            let few = Painting { tiles: &tiles[..tiles.len().min(500)], ..painting };
            let start = std::time::Instant::now();
            rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap().install(|| forge(&few));
            println!("{name}: {} tiles in {all:.1} ms, {:.3} ms a tile on one core", tiles.len(), start.elapsed().as_secs_f64() * 1000.0 / few.tiles.len() as f64);
            let Some(out) = std::env::var_os("TA_PLATE_OUT") else { continue };
            let from = std::env::var("TA_PLATE_AT").ok().and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))));
            let (x0, y0) = from.unwrap_or((across * TILE / 2, down * TILE / 2));
            let picture = image::RgbImage::from_fn(size as u32 * 4, size as u32, |x, y| {
                let (panel, x, y) = (x as usize / size, (x0 + x as usize % size) % (across * TILE), (y0 + y as usize) % (down * TILE));
                let (tile, i) = (map.tile_map[y / TILE * across + x / TILE] as usize, y % TILE * TILE + x % TILE);
                let p = plates[tile][i];
                image::Rgb(match panel { 0 => tiles[tile][i], 1 => [p[0], p[1], p[2]], 2 => [p[3]; 3], _ => { let h = map.heights[y / 16 * map.width as usize + x / 16]; if (h as i32) < map.sea_level { [0, 40, 90 + h / 2] } else { [h; 3] } } })
            });
            picture.save(std::path::Path::new(&out).join(format!("{name}.png"))).unwrap();
        }
    }
}
