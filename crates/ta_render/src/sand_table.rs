//! The sand table: a map as a slab of its own ground on a turning plate under a lamp, for the
//! menus' pictures of maps (skirmish, scenarios, the campaign, the lobby). The relief is TA's
//! heights at up to 256 squares a side, made to stand high enough to read (TA's hills are low for
//! how wide its maps are), draped with the map's own art; the ground is cut straight down at the
//! map's edges like a slab of earth, its sea (or lava) lying at its level and cut with it, its
//! trees and rocks standing on it.
//!
//! What takes time is done once, off the window's thread: [`Ground::read`] reads a map's relief,
//! its light and its picture. [`SandTable`] holds the pipelines, [`SandTable::lay`] puts a ground
//! on the card and [`SandTable::draw`] draws it into a picture ([`picture`]) of the size it is
//! shown at, with 4x multisampling. Where it is seen from is a [`Sight`]: the one matrix both the
//! shader and [`Sight::at`] use, so that what the interface puts on the map (start positions, a
//! mission's goals) stands where the ground is drawn.
//!
//! Until a map's ground is read its flat picture lies on the plate as a card
//! ([`SandTable::card`]); the ground then rises out of it ([`Pose::rise`]).
//!
//! The loading screen has a battle gather on it ([`Gathering`]): the lamp goes down, a column of
//! light stands at each start and the map is lit from there outwards. It is seen through a camera of
//! its own ([`Shot`]), which can take up a page's sight of the table where it stands and leave it
//! where the battle's own camera begins.

use std::sync::Arc;

use anyhow::{Result, bail};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use ta_formats::image::Palette;
use ta_formats::tnt::{CELL_SIZE, TILE_SIZE, TntMap, minimap_window};

use crate::compiling::Pipelines as _;
use crate::terrain::HeightField;
use crate::util::{DEPTH_FORMAT, Target, linear_to_srgb, srgb_to_linear_lut};
use crate::water::{Fluid, PaintedSea};

mod stance;

pub use stance::{Stance, Touch};

/// The relief's vertices along the map's longer side, at most.
const MOST: usize = 257;
/// The art's texels along the map's longer side: at least these (where it has as many).
const ART: usize = 1024;
/// How high the relief stands at the table (its unit: half the map's longer side), and how many
/// times higher than it is the ground may be made for it.
const RELIEF: f32 = 0.25;
const LIFT: (f32, f32) = (1.0, 7.0);
/// How steep a map's steeper ground is made to stand at the most (a rise over its run).
const STEEPEST: f32 = 1.9;
/// The earth under the map's lowest ground.
const EARTH: f32 = 0.150;
/// The share of the ground under the sea's level from which a map has a sea to show.
const SEA_SHARE: f32 = 0.002;
/// The most trees and rocks stood on a map: a forest's are thinned evenly to these.
const GROWTH: usize = 6000;
/// The heights between the ground's contours, by how high the relief is.
const CONTOURS: [f32; 4] = [8.0, 16.0, 32.0, 64.0];

/// The picture's format: sRGB-encoded colour in a plain texture, as the interface's own are.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The samples a pixel is drawn with.
const SAMPLES: u32 = 4;

// ---- A map's ground ------------------------------------------------------------------------

/// How a map lies on the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The ground it shows, world pixels from the map's top left (its minimap's window, as the
    /// flat picture shows).
    pub area: (f32, f32),
    /// Half the slab across and along (the longer 1).
    half: Vec2,
    /// What a unit of height stands on the table, the lowest height, and the earth under it.
    height: f32,
    low: f32,
    earth: f32,
}

impl Shape {
    /// A flat picture of `area` lying on the plate.
    fn card(area: (f32, f32)) -> Shape {
        Shape { area, half: half(area), height: 0.0, low: 0.0, earth: 0.0 }
    }

    /// A place on the map (0..1 across and along) at height `h`, on a slab wholly risen.
    fn stands(&self, u: f32, v: f32, h: f32) -> Vec3 {
        Vec3::new((u - 0.5) * 2.0 * self.half.x, self.earth + (h - self.low) * self.height, (v - 0.5) * 2.0 * self.half.y)
    }
}

fn half(area: (f32, f32)) -> Vec2 {
    Vec2::new(area.0, area.1) / area.0.max(area.1).max(1.0)
}

/// What stands on the ground: a tree or a rock, as the map has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    /// Where (world pixels: x, z), how far across it is and how high (world pixels).
    pub at: [f32; 2],
    pub across: f32,
    pub high: f32,
    /// Its colour, linear.
    pub colour: [f32; 3],
    /// Whether it comes to a point: 1 a conifer, a half a round crown, 0 a stone.
    pub point: f32,
}

/// A level of the art's picture: its size and its texels (sRGB, opaque).
struct Level {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// A map as read for the table (see the module's notes): read on a worker, shared by what draws
/// it and what places things on it.
pub struct Ground {
    pub shape: Shape,
    cols: usize,
    rows: usize,
    /// Its height at each vertex, as TA has them (world units).
    heights: Vec<f32>,
    high: f32,
    /// For the card: each vertex's height, its normal across and along, and how open its sky is,
    /// as halves.
    field: Vec<[u16; 4]>,
    /// The squares' triangles, each square cut along the way its ground bends least.
    indices: Vec<u32>,
    art: Vec<Level>,
    /// The sea's level and what it is, and its body's colour (linear).
    sea: Option<(f32, Fluid, [f32; 3])>,
    /// The ground's colour along the cut (linear).
    earth: [f32; 3],
    contour: f32,
    growth: Vec<GrowthInstance>,
    /// The places the picture has to hold: the slab's edges and its high ground, risen.
    outline: Vec<Vec3>,
}

impl Ground {
    /// Reads `map` (painted in `palette`) for the table, with `growth` standing on it. `fluid`
    /// says what a sea measured as this really is (an OTA tells lava and acid the paint cannot).
    pub fn read(map: &TntMap, palette: &Palette, fluid: impl Fn(Fluid) -> Fluid, growth: &[Growth]) -> Ground {
        let (ww, wh) = minimap_window(map.width, map.height);
        let (ww, wh) = (ww as usize, wh as usize);
        let cell = CELL_SIZE as f32;
        let area = (((ww * CELL_SIZE) as f32).min(map.width_px() as f32).max(1.0), ((wh * CELL_SIZE) as f32).min(map.height_px() as f32).max(1.0));
        // As many squares as the map has cells, up to the most.
        let long = ww.max(wh).max(1);
        let along = |n: usize| if long < MOST { n + 1 } else { (n * (MOST - 1)).div_ceil(long) + 1 }.max(2);
        let (cols, rows) = (along(ww), along(wh));
        let heights = heights(map, cols, rows, area.0 / cell, area.1 / cell);
        let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)));

        // The sea: where enough of the ground lies under its level, as its art shows it.
        let level = map.sea_level as f32;
        let wet = heights.iter().filter(|&&h| h < level).count() as f32 / heights.len() as f32;
        let sea = (wet > SEA_SHARE).then(|| {
            let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: level, display: Vec::new() };
            let painted = PaintedSea::measure(map, palette, &field);
            let kind = fluid(painted.map_or(Fluid::Water, |p| p.fluid));
            (level, kind, body(kind, painted.map(|p| p.sea)))
        });
        let sea = sea.filter(|s| s.1 != Fluid::Void);

        // How high to make it stand: its high ground (but for a lone peak) over its low (or the
        // sea), as a share of the table.
        let unit = 2.0 / area.0.max(area.1);
        let mut sorted = heights.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let at = |share: f32| sorted[((sorted.len() - 1) as f32 * share) as usize];
        let relief = (at(0.995) - at(0.02).max(sea.map_or(f32::MIN, |s| s.0))).max(1.0);
        // (No more than its steeper ground can take: a map of many small hills, lifted as a calm
        // one is, was a bed of nails.)
        let steep = steepness(&heights, cols, rows, area.0 / (cols - 1) as f32, sea.map(|s| s.0));
        let lift = (RELIEF / (relief * unit)).min(STEEPEST / steep.max(1e-3)).clamp(LIFT.0, LIFT.1);
        let shape = Shape { area, half: half(area), height: unit * lift, low, earth: EARTH };

        let art = art(map, palette, (area.0 as usize, area.1 as usize));
        let earth = earth(&art, &heights, cols, rows, sea.map(|s| s.0));
        let field = field(&heights, cols, rows, &shape);
        let indices = squares(&heights, cols, rows);
        let contour = CONTOURS.into_iter().find(|&c| (high - low.max(level.min(high))) / c <= 9.0).unwrap_or(CONTOURS[3]);
        let growth = grown(growth, &shape, unit, lift);
        let mut ground = Ground { shape, cols, rows, heights, high, field, indices, art, sea, earth, contour, growth, outline: Vec::new() };
        ground.outline = ground.outlined();
        ground
    }

    /// The ground's height at a place on the map (0..1 across and along), world units.
    pub fn height(&self, u: f32, v: f32) -> f32 {
        let (x, z) = (u.clamp(0.0, 1.0) * (self.cols - 1) as f32, v.clamp(0.0, 1.0) * (self.rows - 1) as f32);
        let (x0, z0) = ((x as usize).min(self.cols - 2), (z as usize).min(self.rows - 2));
        let (tx, tz) = (x - x0 as f32, z - z0 as f32);
        let h = |x: usize, z: usize| self.heights[z * self.cols + x];
        let north = h(x0, z0) + (h(x0 + 1, z0) - h(x0, z0)) * tx;
        let south = h(x0, z0 + 1) + (h(x0 + 1, z0 + 1) - h(x0, z0 + 1)) * tx;
        north + (south - north) * tz
    }

    /// The map as it is painted, seen from straight above ([`Shape::area`]): the largest of its pictures no
    /// more than `most` texels along its longer side: its width, its height and its texels (sRGB, opaque).
    pub fn painted(&self, most: u32) -> (u32, u32, &[u8]) {
        let level = self.art.iter().find(|l| l.width.max(l.height) <= most).unwrap_or(&self.art[self.art.len() - 1]);
        (level.width, level.height, &level.rgba)
    }

    /// Where the place at world (`x`, `z`) stands on the slab wholly risen (table units), and how many
    /// of them a world pixel along the ground is.
    pub fn on_the_slab(&self, x: f32, z: f32) -> (Vec3, f32) {
        let (u, v) = (x / self.shape.area.0, z / self.shape.area.1);
        (self.shape.stands(u, v, self.surface(u, v)), 2.0 / self.shape.area.0.max(self.shape.area.1))
    }

    /// The world place (`x`, `z`) a place on the slab is over: [`Self::on_the_slab`] back.
    pub fn off_the_slab(&self, at: Vec3) -> (f32, f32) {
        let along = |p: f32, half: f32, area: f32| (p / half * 0.5 + 0.5) * area;
        (along(at.x, self.shape.half.x, self.shape.area.0), along(at.z, self.shape.half.y, self.shape.area.1))
    }

    /// The height of what is seen at a place on the map: the ground, or the sea over it.
    pub fn surface(&self, u: f32, v: f32) -> f32 {
        let h = self.height(u, v);
        self.sea.map_or(h, |(level, ..)| h.max(level))
    }

    /// The slab's edges at its foot and its top, and the highest ground of each part of it.
    fn outlined(&self) -> Vec<Vec3> {
        const ROUND: usize = 12;
        const PARTS: usize = 10;
        let mut out = Vec::new();
        for k in 0..=ROUND {
            let t = k as f32 / ROUND as f32;
            for (u, v) in [(t, 0.0), (t, 1.0), (0.0, t), (1.0, t)] {
                let top = self.shape.stands(u, v, self.surface(u, v));
                out.extend([top, Vec3::new(top.x, 0.0, top.z)]);
            }
        }
        for pz in 0..PARTS {
            for px in 0..PARTS {
                let span = |p: usize, n: usize| (p * n / PARTS)..((p + 1) * n / PARTS).max(p * n / PARTS + 1);
                let peak = span(pz, self.rows).flat_map(|z| span(px, self.cols).map(move |x| (x, z))).max_by(|a, b| self.heights[a.1 * self.cols + a.0].total_cmp(&self.heights[b.1 * self.cols + b.0]));
                if let Some((x, z)) = peak {
                    out.push(self.shape.stands(x as f32 / (self.cols - 1) as f32, z as f32 / (self.rows - 1) as f32, self.heights[z * self.cols + x]));
                }
            }
        }
        out
    }
}

/// The map's heights at `cols` × `rows` vertices over `across` × `along` cells, each the mean of
/// the ground round it as far as the next: a map with more cells than vertices keeps its shapes
/// and loses its noise.
fn heights(map: &TntMap, cols: usize, rows: usize, across: f32, along: f32) -> Vec<f32> {
    let (sx, sz) = (across / (cols - 1) as f32, along / (rows - 1) as f32);
    // (One sample more than the cells between two vertices: a map drawn cell by cell is softened
    // by half a cell, enough to take the steps out of TA's whole heights.)
    let taps = (sx.max(sz).ceil() as usize + 1).min(6);
    let span = sx.max(sz).max(1.0);
    let at = |x: f32, z: f32| {
        let (x, z) = (x.max(0.0), z.max(0.0));
        let (x0, z0) = (x as u32, z as u32);
        let (tx, tz) = (x - x0 as f32, z - z0 as f32);
        let h = |x: u32, z: u32| map.height_at(x.min(map.width.saturating_sub(1)), z.min(map.height.saturating_sub(1))) as f32;
        let north = h(x0, z0) + (h(x0 + 1, z0) - h(x0, z0)) * tx;
        let south = h(x0, z0 + 1) + (h(x0 + 1, z0 + 1) - h(x0, z0 + 1)) * tx;
        north + (south - north) * tz
    };
    (0..rows)
        .into_par_iter()
        .flat_map_iter(|j| {
            (0..cols).map(move |i| {
                let (x, z) = (i as f32 * sx, j as f32 * sz);
                let mut sum = 0.0;
                for b in 0..taps {
                    for a in 0..taps {
                        let off = |t: usize| ((t as f32 + 0.5) / taps as f32 - 0.5) * span;
                        sum += at(x + off(a), z + off(b));
                    }
                }
                sum / (taps * taps) as f32
            })
        })
        .collect()
}

/// How steep the steeper ground of a map is (a rise over its run): of the dry vertices, `step`
/// apart, the one in twenty as steep or steeper.
fn steepness(heights: &[f32], cols: usize, rows: usize, step: f32, sea: Option<f32>) -> f32 {
    let mut slopes: Vec<f32> = (1..rows)
        .flat_map(|z| (1..cols).map(move |x| z * cols + x))
        .filter(|&i| sea.is_none_or(|s| heights[i] > s))
        .map(|i| (heights[i] - heights[i - 1]).hypot(heights[i] - heights[i - cols]) / step)
        .collect();
    if slopes.is_empty() {
        return 0.0;
    }
    let k = ((slopes.len() - 1) as f32 * 0.95) as usize;
    *slopes.select_nth_unstable_by(k, f32::total_cmp).1
}

/// What the card has at each vertex: the height, the normal of the ground as it stands on the
/// table (across and along, over its height), and how much of the sky it sees.
fn field(heights: &[f32], cols: usize, rows: usize, shape: &Shape) -> Vec<[u16; 4]> {
    let h = |x: isize, z: isize| heights[z.clamp(0, rows as isize - 1) as usize * cols + x.clamp(0, cols as isize - 1) as usize];
    let step = Vec2::new(2.0 * shape.half.x / (cols - 1) as f32, 2.0 * shape.half.y / (rows - 1) as f32);
    const ROUND: usize = 8;
    const REACH: [f32; 6] = [1.0, 2.0, 4.0, 7.0, 11.0, 17.0];
    // (Where it is looked at round each vertex, and how far off that is: the same for all of them.)
    let round: [[(isize, isize, f32); 6]; ROUND] = std::array::from_fn(|r| {
        let a = (r as f32 + 0.5) / ROUND as f32 * std::f32::consts::TAU;
        REACH.map(|reach| {
            let (dx, dz) = (a.cos() * reach, a.sin() * reach);
            (dx.round() as isize, dz.round() as isize, Vec2::new(dx * step.x, dz * step.y).length())
        })
    });
    let round = &round;
    (0..rows)
        .into_par_iter()
        .flat_map_iter(|j| {
            (0..cols).map(move |i| {
                let (x, z) = (i as isize, j as isize);
                let here = h(x, z);
                // The slope over the squares round it (a Sobel's weights: smooth, and no steps).
                let gx = (h(x + 1, z - 1) + 2.0 * h(x + 1, z) + h(x + 1, z + 1) - h(x - 1, z - 1) - 2.0 * h(x - 1, z) - h(x - 1, z + 1)) / 8.0;
                let gz = (h(x - 1, z + 1) + 2.0 * h(x, z + 1) + h(x + 1, z + 1) - h(x - 1, z - 1) - 2.0 * h(x, z - 1) - h(x + 1, z - 1)) / 8.0;
                // (At the map's edge the difference is over one square, not two.)
                let (ex, ez) = (if i == 0 || i + 1 == cols { 2.0 } else { 1.0 }, if j == 0 || j + 1 == rows { 2.0 } else { 1.0 });
                let (nx, nz) = (-gx * ex * shape.height / step.x, -gz * ez * shape.height / step.y);
                // How far up the horizon stands, round it.
                let mut open = 0.0;
                for out in round {
                    let mut horizon = 0.0f32;
                    for &(dx, dz, away) in out {
                        let up = (h(x + dx, z + dz) - here) * shape.height;
                        if up > 0.0 {
                            horizon = horizon.max(up / (up * up + away * away).sqrt());
                        }
                    }
                    open += 1.0 - horizon;
                }
                [here, nx, nz, open / ROUND as f32].map(half_bits)
            })
        })
        .collect()
}

/// `x` as an IEEE half's bits (the texture format `Rgba16Float`), small numbers flushed to zero.
fn half_bits(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return sign;
    }
    if exp >= 31 {
        return sign | 0x7BFF;
    }
    sign | ((exp as u16) << 10) | ((bits & 0x7F_FFFF) >> 13) as u16
}

/// Two triangles a square, cut along the diagonal its ground bends least over (a ridge running the
/// other way showed as teeth); in strips of columns, so that a card finds the corners it has just
/// worked out again.
fn squares(heights: &[f32], cols: usize, rows: usize) -> Vec<u32> {
    const STRIP: usize = 14;
    let mut out = Vec::with_capacity((cols - 1) * (rows - 1) * 6);
    for from in (0..cols - 1).step_by(STRIP) {
        for z in 0..rows - 1 {
            for x in from..(from + STRIP).min(cols - 1) {
                let [a, b, c, d] = [z * cols + x, z * cols + x + 1, (z + 1) * cols + x, (z + 1) * cols + x + 1];
                let corners = if (heights[a] - heights[d]).abs() < (heights[b] - heights[c]).abs() { [a, c, d, a, d, b] } else { [a, c, b, b, c, d] };
                out.extend(corners.map(|i| i as u32));
            }
        }
    }
    out
}

/// The map's art over the window `size` (art pixels), unlit: each texel the mean of a block of
/// pixels in linear light (a whole number of them, so nothing is resampled), and its smaller
/// levels down to one texel.
fn art(map: &TntMap, palette: &Palette, size: (usize, usize)) -> Vec<Level> {
    let long = size.0.max(size.1);
    let mut r = 16;
    while r > 1 && long / r < ART {
        r /= 2;
    }
    let lut = srgb_to_linear_lut();
    let colour: Vec<Vec3> = palette.colors.iter().map(|c| Vec3::new(lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize])).collect();
    let per = TILE_SIZE / r;
    // Every tile once, however often it is laid: its blocks at the largest size and at each half as large
    // (how many along its side, and where they begin), down to the one colour all of it comes to.
    let mut sizes = vec![(per, 0)];
    while let Some(&(n, at)) = sizes.last().filter(|s| s.0 > 1) {
        sizes.push((n / 2, at + n * n));
    }
    let blocks: usize = sizes.iter().map(|s| s.0 * s.0).sum();
    let mut tiles = vec![[0u8; 4]; map.tiles.len() * blocks];
    let whole: Vec<Vec3> = tiles
        .par_chunks_mut(blocks)
        .zip(map.tiles.par_iter())
        .map(|(out, tile)| {
            let mut means = vec![Vec3::ZERO; per * per];
            for (i, &p) in tile.iter().enumerate() {
                means[(i / TILE_SIZE / r) * per + (i % TILE_SIZE) / r] += colour[p as usize];
            }
            means.iter_mut().for_each(|m| *m /= (r * r) as f32);
            for &(n, at) in &sizes {
                out[at..].iter_mut().zip(&means).for_each(|(o, &c)| *o = texel(c));
                if n > 1 {
                    means = halved(&means, n, n);
                }
            }
            means[0]
        })
        .collect();
    let across = map.width_px() as usize / TILE_SIZE;
    let tile = |x: usize, y: usize| map.tile_map.get(y * across + x).copied().unwrap_or(0) as usize;
    let mut levels: Vec<Level> = sizes
        .iter()
        .map(|&(n, at)| {
            let (w, h) = ((size.0 * n / TILE_SIZE).max(1), (size.1 * n / TILE_SIZE).max(1));
            let mut rgba = vec![255; w * h * 4];
            rgba.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
                for (x, texels) in row.chunks_mut(n * 4).enumerate() {
                    let from = tile(x, y / n) * blocks + at + (y % n) * n;
                    match tiles.get(from..from + texels.len() / 4) {
                        Some(tile) => texels.copy_from_slice(tile.as_flattened()),
                        None => texels.chunks_exact_mut(4).for_each(|p| p[..3].fill(0)),
                    }
                }
            });
            Level { width: w as u32, height: h as u32, rgba }
        })
        .collect();
    // (A map no larger than a tile is down to one texel before its tiles are.)
    let one = levels.iter().position(|l| (l.width, l.height) == (1, 1));
    levels.truncate(one.map_or(levels.len(), |k| k + 1));
    // And of the whole map, smaller than a texel a tile.
    let (mut w, mut h) = ((size.0 / TILE_SIZE).max(1), (size.1 / TILE_SIZE).max(1));
    let mut texels: Vec<Vec3> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| whole.get(tile(x, y)).copied().unwrap_or(Vec3::ZERO)).collect();
    while (w, h) != (1, 1) {
        texels = halved(&texels, w, h);
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        levels.push(Level { width: w as u32, height: h as u32, rgba: texels.iter().flat_map(|&c| texel(c)).collect() });
    }
    levels
}

/// A picture of `w` × `h` texels half as large (at least one each way): each the mean of four.
fn halved(texels: &[Vec3], w: usize, h: usize) -> Vec<Vec3> {
    let (across, down) = ((w / 2).max(1), (h / 2).max(1));
    (0..down)
        .flat_map(|y| (0..across).map(move |x| (x, y)))
        .map(|(x, y)| {
            let at = |dx: usize, dy: usize| texels[(y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)];
            (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4.0
        })
        .collect()
}

/// A colour (linear) as a texel of the art's picture.
fn texel(c: Vec3) -> [u8; 4] {
    [linear_to_srgb(c.x), linear_to_srgb(c.y), linear_to_srgb(c.z), 255]
}

/// The mean of the art along the map's edges where the ground is dry (linear): the colour of the
/// earth it is cut from.
fn earth(art: &[Level], heights: &[f32], cols: usize, rows: usize, sea: Option<f32>) -> [f32; 3] {
    let lut = srgb_to_linear_lut();
    // (From a small level: each texel already the mean of the ground round it.)
    let level = art.iter().find(|l| l.width.max(l.height) <= 64).unwrap_or(&art[art.len() - 1]);
    let (w, h) = (level.width as usize, level.height as usize);
    let (mut sum, mut n, mut all) = (Vec3::ZERO, 0.0f32, Vec3::ZERO);
    for y in 0..h {
        for x in 0..w {
            let p = &level.rgba[(y * w + x) * 4..][..3];
            let c = Vec3::new(lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]);
            all += c;
            let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            let ground = heights[(y * (rows - 1) / h.max(1)) * cols + x * (cols - 1) / w.max(1)];
            if edge && sea.is_none_or(|s| ground > s) {
                sum += c;
                n += 1.0;
            }
        }
    }
    (if n >= 3.0 { sum / n } else { all / (w * h) as f32 }).to_array()
}

/// The sea's body on the table: its painted colour made the light its water sends back (a painted
/// sea is dark: TA's are seen from above), the melt of lava as bright as it glows.
fn body(kind: Fluid, painted: Option<[f32; 3]>) -> [f32; 3] {
    let painted = painted.map_or(Vec3::new(0.012, 0.066, 0.16), Vec3::from);
    let peak = painted.max_element().max(1e-3);
    match kind {
        Fluid::Lava => (painted / peak * Vec3::new(1.0, 0.36, 0.10)).max(Vec3::new(0.62, 0.13, 0.02)),
        _ => quiet(painted * (0.105 / peak).clamp(0.30, 2.2)),
    }
    .to_array()
}

/// A sea no louder than a real one, whatever TA painted: some of its seas are pure blue (the
/// shader's `bed` quiets the paint under them the same way).
fn quiet(sea: Vec3) -> Vec3 {
    let grey = sea.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let royal = ((0.40 - sea.y / sea.z.max(1e-4)) / 0.24).clamp(0.0, 1.0);
    sea.lerp(Vec3::new(0.46, 1.05, 2.10) * grey, 0.72 * royal)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
struct GrowthInstance {
    at: [f32; 4],
    colour: [f32; 4],
}

/// The trees and rocks as the card has them, at most [`GROWTH`]: of more, every so many are left
/// out along the whole list, the rest grown a little to keep the forest's cover. They stand wider
/// and higher than they are, less so than the ground does: at their own size a tree is a point.
fn grown(growth: &[Growth], shape: &Shape, unit: f32, lift: f32) -> Vec<GrowthInstance> {
    let every = (growth.len() as f32 / GROWTH as f32).max(1.0);
    let more = every.sqrt().min(1.6);
    let up = lift.sqrt().min(2.0);
    (0..growth.len().min(GROWTH))
        .filter_map(|k| growth.get((k as f32 * every) as usize))
        .filter(|g| (0.0..shape.area.0).contains(&g.at[0]) && (0.0..shape.area.1).contains(&g.at[1]))
        .map(|g| {
            let reach = (g.across * 0.5 * unit * 1.25 * more).clamp(0.0035, 0.05);
            GrowthInstance { at: [g.at[0] / shape.area.0, g.at[1] / shape.area.1, reach, (g.high * unit * up).clamp(reach * 0.7, reach * 3.2)], colour: [g.colour[0], g.colour[1], g.colour[2], g.point] }
        })
        .collect()
}

// ---- Where it is seen from -----------------------------------------------------------------

/// How far the table sways to either side at rest (radians).
const SWAY: f32 = 12.0 * std::f32::consts::PI / 180.0;
/// The table seen from straight above, as its flat picture is.
pub const FROM_ABOVE: f32 = std::f32::consts::FRAC_PI_2;
/// How it is seen at rest, and how low and how high it can be tipped (radians over the level).
pub const TIP: f32 = 50.0 * std::f32::consts::PI / 180.0;
pub const TIPS: (f32, f32) = (24.0 * std::f32::consts::PI / 180.0, 86.0 * std::f32::consts::PI / 180.0);

/// How far to either side the table sways seen from `tip` over the level: less from high up, not at
/// all from straight above (a flat picture's own frame, held still).
pub fn sway(tip: f32) -> f32 {
    SWAY * ((FROM_ABOVE - tip) / (FROM_ABOVE - TIP)).clamp(0.0, 1.0)
}

/// How far off the table is seen from: far enough that it is drawn with a long lens' calm.
const AWAY: f32 = 5.6;
/// The tray's rails: half how wide they are, and how high they stand.
const RAIL: f32 = 0.024;
const RAIL_HIGH: f32 = 0.052;

/// How tall a picture is for its width (both without the room kept clear round the slab) in which a
/// map `aspect` wide for its height stands, at rest, as large as that width lets it: a lower one
/// shows it smaller, a taller one leaves room over and under it.
pub fn tall_for(aspect: f32) -> f32 {
    let half = half((aspect.max(0.01), 1.0));
    let ((s, c), (up, level)) = (sway(TIP).sin_cos(), TIP.sin_cos());
    // (The slab swayed as far as it goes, its earth and a hill's height under and over its ground.)
    let (across, along) = (half.x * c + half.y * s, half.x * s + half.y * c);
    (along * up + (EARTH + 0.10) * 0.5 * level) / across
}

/// The lens the table is seen through: how much of the upright a picture's height shows at its middle,
/// for each unit it is off.
fn lens() -> f32 {
    2.0 * 13f32.to_radians().tan()
}

/// A camera of its own over the table: the loading screen's, on its way from a page's sight of the
/// table down to a player's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// How far the plate is turned and how steeply it is looked down on (radians, as [`Pose`]'s).
    pub turn: f32,
    pub tip: f32,
    /// The place looked at (table units, [`Ground::on_the_slab`]), how far off it the eye is, and how
    /// much of the upright there the picture's height shows.
    pub at: Vec3,
    pub away: f32,
    pub tall: f32,
    /// Where in the picture that place is: from its middle (0) to its right and its top (1).
    pub shift: Vec2,
}

impl Shot {
    /// The shot `k` (0..1) of the way from this one to `to`: the short way round, its distance and its
    /// width by equal shares of what is left (as a zoom looks even), and the place it closes in on (or
    /// leaves) crossing the picture steadily, not thrown across it as the view narrows.
    pub fn toward(self, to: Shot, k: f32) -> Shot {
        let even = |a: f32, b: f32| a.max(1e-4) * (b.max(1e-4) / a.max(1e-4)).powf(k);
        let round = (to.turn - self.turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let tall = even(self.tall, to.tall);
        let across = if to.tall <= self.tall { 1.0 - (1.0 - k) * tall / self.tall.max(1e-4) } else { k * tall / to.tall };
        Shot {
            turn: self.turn + round * k,
            tip: self.tip + (to.tip - self.tip) * k,
            at: self.at.lerp(to.at, across),
            away: even(self.away, to.away),
            tall,
            shift: self.shift.lerp(to.shift, k),
        }
    }

    /// The same view of a picture that lies at `min`, `size` large, in one `whole` large (all in the
    /// same units, from the whole's top left): as a page's table is seen in its window.
    pub fn within(self, min: (f32, f32), size: (f32, f32), whole: (f32, f32)) -> Shot {
        let share = Vec2::new(size.0 / whole.0, size.1 / whole.1);
        let middle = Vec2::new((2.0 * min.0 + size.0) / whole.0 - 1.0, 1.0 - (2.0 * min.1 + size.1) / whole.1);
        Shot { tall: self.tall / share.y.max(1e-4), shift: self.shift * share + middle, ..self }
    }

    /// The very same view, told by the place at height `y` on its line of sight: two shots at one
    /// height go from one to the other over the ground ([`Self::toward`]), not up or down through it.
    pub fn at_height(self, y: f32) -> Shot {
        let back = self.back();
        // (Not past the eye.)
        let on = ((y - self.at.y) / back.y.max(0.05)).min(self.away * 0.95);
        let away = self.away - on;
        Shot { at: self.at + back * on, away, tall: self.tall * away / self.away, ..self }
    }

    /// From the place looked at towards the eye (one long).
    fn back(&self) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        let (up, level) = self.tip.clamp(0.05, FROM_ABOVE).sin_cos();
        Vec3::new(s * level, up, c * level)
    }

    /// The matrix from the table's units to the clip space of a picture `aspect` wide for its height,
    /// and where the eye is.
    fn matrix(&self, aspect: f32) -> (Mat4, Vec3) {
        let (s, c) = self.turn.sin_cos();
        let (up, level) = self.tip.clamp(0.05, FROM_ABOVE).sin_cos();
        let back = self.back();
        let eye = self.at + back * self.away;
        // (Its own up, not the world's: seen from straight above the two are one line.)
        let over = Vec3::new(-s * up, level, -c * up);
        let fov = 2.0 * (self.tall / (2.0 * self.away)).atan();
        let proj = glam::camera::rh::proj::directx::perspective(fov, aspect, (self.away * 0.18).min(1.0), self.away + 24.0);
        (Mat4::from_translation(self.shift.extend(0.0)) * proj * glam::camera::rh::view::look_to_mat4(eye, -back, over), eye)
    }
}

/// How the table stands for a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// How far the plate is turned (radians; the map's north away from the viewer at 0).
    pub turn: f32,
    /// The turn it is framed round: a table swaying to either side of it ([`sway`]) keeps its size
    /// and its place in the picture.
    pub framed: f32,
    /// How steeply it is looked down on (radians over the level: [`TIP`], [`FROM_ABOVE`]).
    pub tip: f32,
    /// How far the ground has risen out of the flat picture (0..1).
    pub rise: f32,
    /// A part of the ground filling the picture, in place of the whole table.
    pub near: Option<Near>,
}

impl Default for Pose {
    fn default() -> Self {
        Pose { turn: 0.0, framed: 0.0, tip: TIP, rise: 1.0, near: None }
    }
}

/// A part of the ground seen close to: a window onto the battlefield, no edge of the table in it
/// but where words cover it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// The place in the middle of what is seen (0..1 across and along the map; nearer the map's
    /// middle where its edge would show).
    pub at: [f32; 2],
    /// How much of the map's longer side is seen across the picture there (less on a map too small
    /// to fill it).
    pub across: f32,
    /// How much of the picture, from its foot up (0..1), the page's words cover: the place is put in
    /// the middle of the rest, and the table's edge may lie under them.
    pub foot: f32,
    /// How far into the picture, of half of it, the table's edges may come for a place near one of
    /// them (0: not at all; past half of it about so far, and the place clear of the picture's rim).
    pub over: f32,
}

/// How far within the slab's edges a [`Near`] picture keeps (table units: its high ground hides
/// less of what is behind it than its low ground does).
const EDGE: f32 = 0.16;

impl Near {
    /// The place at the picture's middle and half its width, on the slab (table units), kept within
    /// its edges: `turn` and `tip` how it is seen, `high` the picture's height over its width.
    fn kept(&self, half: Vec2, turn: f32, tip: f32, high: f32) -> (Vec2, f32) {
        let (s, c) = (turn.sin().abs(), turn.cos().abs());
        let deep = high / tip.sin().max(0.05);
        // (What the picture reaches across and along the slab for each unit of half its width.)
        let reach = Vec2::new(c + deep * s, s + deep * c);
        // (Where they may come far into the picture there is nothing to keep out.)
        let edge = if self.over > 0.5 { 0.0 } else { EDGE };
        let room = (half - Vec2::splat(edge)).max(half * 0.5);
        let across = (self.across.max(0.02)).min((room / reach).min_element());
        // (Where its edges may show, the slab's far one may as well: the base by it does then.)
        let most = (room - reach * across * (1.0 - self.over.clamp(0.0, 1.0))).max(Vec2::ZERO);
        // The place over the words, and so the picture's middle nearer to the viewer than it is; past
        // the slab's near edge no further than they cover.
        let nearer = Vec2::new(turn.sin(), turn.cos()) * deep * across * self.foot.clamp(0.0, 1.0);
        let middle = (Vec2::from(self.at) - 0.5) * 2.0 * half + nearer;
        let within = middle.clamp(-most, most);
        let past = (middle - within).dot(nearer).max(0.0) / nearer.length_squared().max(1e-9);
        (within + nearer * past.min(2.0), across)
    }

    /// How far up the picture `sight` makes is to move (of half its height) for the slab's far edges
    /// to leave it.
    fn over_a_shoulder(&self, sight: Mat4, shape: Shape, ground: &Ground, turn: f32, rise: f32) -> f32 {
        const STEPS: u32 = 96;
        let beyond = Vec2::new(-turn.sin(), -turn.cos());
        let mut lowest = 1.0f32;
        for (from, along, out) in [(Vec2::ZERO, Vec2::X, -Vec2::Y), (Vec2::Y, Vec2::X, Vec2::Y), (Vec2::ZERO, Vec2::Y, -Vec2::X), (Vec2::X, Vec2::Y, Vec2::X)] {
            if out.dot(beyond) < 0.1 {
                continue;
            }
            for k in 0..=STEPS {
                let p = from + along * (k as f32 / STEPS as f32);
                let stands = shape.stands(p.x, p.y, ground.surface(p.x, p.y));
                let q = sight.project_point3(Vec3::new(stands.x, stands.y * risen(rise, p.x, p.y), stands.z));
                if q.x.abs() < 1.0 - self.over {
                    lowest = lowest.min(q.y);
                }
            }
        }
        // (A little more: between two steps the edge may come lower.)
        if lowest < 1.0 - self.over { 1.03 - self.over - lowest } else { 0.0 }
    }
}

/// Where a table is seen from in one picture, and where the picture shows its places: the shader's
/// own matrix.
#[derive(Clone)]
pub struct Sight {
    matrix: Mat4,
    eye: Vec3,
    lamp: Vec3,
    rise: f32,
    shape: Shape,
    /// The ground it stands on: none under a flat picture's card.
    ground: Option<Arc<Ground>>,
    size: Vec2,
    /// The same as a camera of its own would see it.
    shot: Shot,
}

impl Sight {
    /// The sight of `ground`, risen `rise` of the way (0..1), through `shot` in a picture `size` across
    /// and high.
    pub fn through(ground: &Arc<Ground>, shot: Shot, rise: f32, size: (f32, f32)) -> Sight {
        let size = Vec2::new(size.0.max(1.0), size.1.max(1.0));
        let (matrix, eye) = shot.matrix(size.x / size.y);
        Sight { matrix, eye, lamp: lamp(shot.turn), rise: rise.clamp(0.0, 1.0), shape: ground.shape, ground: Some(ground.clone()), size, shot }
    }

    /// The camera that sees it as this does.
    pub fn shot(&self) -> Shot {
        self.shot
    }

    /// How far its ground has risen (0..1).
    pub fn rise(&self) -> f32 {
        self.rise
    }

    /// The sight of `ground` in `pose`, in a picture `size` across and high with `margin` (in the
    /// same units) kept clear round the slab.
    pub fn of(ground: &Arc<Ground>, pose: Pose, size: (f32, f32), margin: f32) -> Sight {
        Self::new(ground.shape, Some(ground.clone()), pose, size, margin)
    }

    /// The sight of a flat picture of `area` lying on the plate.
    pub fn of_card(area: (f32, f32), pose: Pose, size: (f32, f32), margin: f32) -> Sight {
        Self::new(Shape::card(area), None, Pose { rise: 0.0, ..pose }, size, margin)
    }

    fn new(shape: Shape, ground: Option<Arc<Ground>>, pose: Pose, size: (f32, f32), margin: f32) -> Sight {
        let size = Vec2::new(size.0.max(1.0), size.1.max(1.0));
        let rise = pose.rise.clamp(0.0, 1.0);
        let base = |turn: f32| {
            let (s, c) = turn.sin_cos();
            let (up, level) = pose.tip.clamp(0.05, FROM_ABOVE).sin_cos();
            let eye = Vec3::new(s * level, up, c * level) * AWAY;
            // (Its own up, not the world's: seen from straight above the two are one line.)
            let over = Vec3::new(-s * up, level, -c * up);
            let proj = glam::camera::rh::proj::directx::perspective(26f32.to_radians(), size.x / size.y, 1.0, 24.0);
            (proj * glam::camera::rh::view::look_to_mat4(eye, -eye / AWAY, over), eye)
        };
        let (matrix, eye) = base(pose.turn);
        let fit = if let Some(near) = pose.near {
            // Close to: the place in the picture's middle, so much of the slab across it.
            let (at, mut across) = near.kept(shape.half, pose.turn, pose.tip, size.y / size.x);
            let (u, v) = (at.x / shape.half.x * 0.5 + 0.5, at.y / shape.half.y * 0.5 + 0.5);
            let stands = shape.stands(u, v, ground.as_ref().map_or(0.0, |g| g.surface(u, v)));
            let middle = Vec3::new(stands.x, stands.y * risen(rise, u, v), stands.z);
            let q = matrix.project_point3(middle);
            // From high ground the low ground beyond it shows as far as the slab's edge: the picture
            // looks lower then, the place nearer its top; and closer to, where that is not enough.
            let most = (0.88 - near.foot).max(0.0);
            loop {
                let right = Vec3::new(pose.turn.cos(), 0.0, -pose.turn.sin()) * across;
                let scale = 2.0 / (matrix.project_point3(middle + right).x - matrix.project_point3(middle - right).x).max(1e-3);
                let fit = Mat4::from_translation(Vec3::new(-q.x * scale, -q.y * scale, 0.0)) * Mat4::from_scale(Vec3::new(scale, scale, 1.0));
                let up = ground.as_ref().map_or(0.0, |g| near.over_a_shoulder(fit * matrix, shape, g, pose.turn, rise));
                if up <= most || across < 0.08 {
                    break Mat4::from_translation(Vec3::Y * up.min(most)) * fit;
                }
                across *= 0.86;
            }
        } else {
            // Held whole: the slab's outline as it stands at either end of its sway, fitted into
            // the picture and set in its middle.
            let corners = [Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 0.0, -1.0), Vec3::new(-1.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 1.0)].map(|c| c * Vec3::new(shape.half.x, 0.0, shape.half.y));
            let outline: &[Vec3] = ground.as_ref().map_or(&corners, |g| &g.outline);
            let (mut least, mut most) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for turn in [pose.framed - sway(pose.tip), pose.framed, pose.framed + sway(pose.tip)] {
                let (matrix, _) = base(turn);
                for p in outline {
                    let q = matrix.project_point3(Vec3::new(p.x, p.y * rise, p.z));
                    least = least.min(Vec2::new(q.x, q.y));
                    most = most.max(Vec2::new(q.x, q.y));
                }
            }
            let room = (Vec2::ONE - Vec2::splat(margin * 2.0) / size).max(Vec2::splat(0.1));
            let scale = (room * 2.0 / (most - least).max(Vec2::splat(1e-3))).min_element();
            let centre = (least + most) * 0.5;
            Mat4::from_translation(Vec3::new(-centre.x * scale, -centre.y * scale, 0.0)) * Mat4::from_scale(Vec3::new(scale, scale, 1.0))
        };
        let shot = Shot { turn: pose.turn, tip: pose.tip.clamp(0.05, FROM_ABOVE), at: Vec3::ZERO, away: AWAY, tall: AWAY * lens() / fit.x_axis.x, shift: fit.w_axis.truncate().truncate() };
        Sight { matrix: fit * matrix, eye, lamp: lamp(pose.turn), rise, shape, ground, size, shot }
    }

    /// Where the picture shows the ground at world (`x`, `z`): from its top left, in the units its
    /// size was given in.
    pub fn at(&self, x: f32, z: f32) -> (f32, f32) {
        self.raised(x, z, 0.0)
    }

    /// Where it shows the place at world (`x`, `z`) `over` table units over the ground there.
    pub fn raised(&self, x: f32, z: f32, over: f32) -> (f32, f32) {
        self.shown(self.over(x, z, over))
    }

    /// [`Self::raised`], none for a place behind the eye (or hard by it).
    pub fn ahead(&self, x: f32, z: f32, over: f32) -> Option<(f32, f32)> {
        let p = self.over(x, z, over);
        ((self.matrix * p.extend(1.0)).w > self.shot.away * 0.2).then(|| self.shown(p))
    }

    fn over(&self, x: f32, z: f32, over: f32) -> Vec3 {
        let (u, v) = (x / self.shape.area.0, z / self.shape.area.1);
        self.placed(u, v, self.ground.as_ref().map_or(0.0, |g| g.surface(u, v))) + Vec3::Y * over
    }

    /// How much of what stands upright shows: nothing seen from straight above, all of it seen from
    /// the level (0..1).
    pub fn level(&self) -> f32 {
        self.shot.tip.cos().max(0.0)
    }

    /// The place `u`, `v` on the map (0..1) at height `h`, on the slab as far as it has risen.
    fn placed(&self, u: f32, v: f32, h: f32) -> Vec3 {
        let p = self.shape.stands(u, v, h);
        Vec3::new(p.x, p.y * risen(self.rise, u, v), p.z)
    }

    fn shown(&self, p: Vec3) -> (f32, f32) {
        let q = self.matrix.project_point3(p);
        ((q.x * 0.5 + 0.5) * self.size.x, (0.5 - q.y * 0.5) * self.size.y)
    }

    /// How large a world pixel is about world (`x`, `z`), in the picture's units (across it: the
    /// ground is seen shortened along the view).
    pub fn scale(&self, x: f32, z: f32) -> f32 {
        let step = self.shape.area.0.max(self.shape.area.1) * 0.01;
        let (a, b) = (self.at(x - step, z), self.at(x + step, z));
        let (c, d) = (self.at(x, z - step), self.at(x, z + step));
        ((b.0 - a.0).hypot(b.1 - a.1)).max((d.0 - c.0).hypot(d.1 - c.1)) / (2.0 * step)
    }
}

/// Towards the lamp, the plate turned so far: over the viewer's left shoulder and beyond the table
/// wherever that is, so that its light always falls from the picture's upper left.
fn lamp(turn: f32) -> Vec3 {
    let (s, c) = turn.sin_cos();
    let (right, beyond) = (Vec3::new(c, 0.0, -s), Vec3::new(-s, 0.0, -c));
    (right * -0.60 + beyond * 0.46 + Vec3::Y * 0.66).normalize()
}

/// How far the ground at a place on the map has risen (0..1), the slab `rise` of the way: its
/// middle first, then out to its corners (the shader's `risen`).
fn risen(rise: f32, u: f32, v: f32) -> f32 {
    let t = (rise * 1.6 - Vec2::new(u - 0.5, v - 0.5).length() * 0.8485).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// ---- A battle gathering on it -----------------------------------------------------------------

/// The most starts a battle has (as in the shader).
pub const STARTS: usize = 10;
/// How high a start's column of light stands (table units), and the embers the light's fronts throw up
/// over a whole map.
pub const COLUMN: f32 = 1.35;
const EMBERS: u32 = 2400;

/// A place a battle gathers at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// Where (world pixels: x, z).
    pub at: (f32, f32),
    /// Its player's colour (linear).
    pub colour: [f32; 3],
    /// How bright its column stands (1 as the others).
    pub bright: f32,
}

/// A battle gathering on the table: the lamp goes down, a column of light stands at each start, and
/// the map is lit from there outwards, a front of light burning in each player's colour, as far as the
/// battle's loading has come.
#[derive(Clone, Debug, PartialEq)]
pub struct Gathering {
    /// Each start's foot on the slab and how bright it is, and its colour as light.
    starts: Vec<([f32; 4], [f32; 4])>,
    /// How far the light has to go at the most: how far the place furthest from every start is.
    far: f32,
    /// How far the lamp is down (0 as the menus have it, 1 night).
    pub night: f32,
    /// How far the light has come over the map (0 nowhere, 1 everywhere).
    pub lit: f32,
    /// How strong the columns stand (0..1).
    pub columns: f32,
    /// How far the wave is that crosses the map once all of it is lit (0 none, 1 gone).
    pub wave: f32,
    /// How thick the columns stand (1 over a whole map; less from nearer by, where they would be towers).
    pub thick: f32,
    /// The light drawing in to what the battle's fog of war leaves of it.
    pub fog: Option<Drawn>,
}

/// The light on the table drawing in to a battle's sight, as the table is left for the battle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// How far it has (0 not at all, 1: what the battle's fog leaves).
    pub come: f32,
    /// The place it draws in to, on the slab ([`Ground::on_the_slab`]).
    pub to: Vec3,
}

/// A battle's fog of war, to be laid over the table ([`SandTable::lay_fog`]): what one side sees and
/// has explored of the whole map.
#[derive(Clone, Copy)]
pub struct Fog<'a> {
    /// Its cells across and along, and each one's size (world pixels).
    pub cells: (usize, usize),
    pub cell: f32,
    /// Four bytes a cell, row by row, as [`crate::FogOfWar`]'s: in sight, explored, two more.
    pub texels: &'a [u8],
}

impl Gathering {
    /// A battle gathering on `ground` at `starts` (from the map's middle, without any), still to begin.
    pub fn new(ground: &Ground, starts: &[Start]) -> Gathering {
        let middle = [Start { at: (ground.shape.area.0 * 0.5, ground.shape.area.1 * 0.5), colour: [1.0, 0.72, 0.30], bright: 0.0 }];
        let starts: Vec<([f32; 4], [f32; 4])> = if starts.is_empty() { &middle[..] } else { &starts[..starts.len().min(STARTS)] }
            .iter()
            .map(|s| {
                let (foot, _) = ground.on_the_slab(s.at.0, s.at.1);
                (foot.extend(s.bright).to_array(), as_light(s.colour).extend(1.0).to_array())
            })
            .collect();
        const ROUND: usize = 40;
        let half = ground.shape.half;
        let far = (0..=ROUND)
            .flat_map(|j| (0..=ROUND).map(move |i| Vec2::new(i as f32, j as f32) / ROUND as f32))
            .map(|p| (p * 2.0 - 1.0) * half)
            .map(|p| starts.iter().map(|(s, _)| p.distance(Vec2::new(s[0], s[2]))).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max);
        Gathering { starts, far, night: 0.0, lit: 0.0, columns: 0.0, wave: 0.0, thick: 1.0, fog: None }
    }
}

/// A player's colour as light: as bright as any other's, whatever its paint (a black or a grey one's a
/// pale light).
fn as_light(colour: [f32; 3]) -> Vec3 {
    let paint = Vec3::from(colour).max(Vec3::splat(0.004));
    let pure = paint / paint.max_element();
    let grey = pure.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    // (Pure blue and pure red are dim to the eye: a little paler, and stronger.)
    let paler = ((0.42 - grey) * 0.55).clamp(0.0, 0.18);
    pure.lerp(Vec3::ONE, paler) * (0.42 / grey.max(0.05)).powf(0.35).clamp(0.72, 1.6)
}

// ---- On the card ---------------------------------------------------------------------------

/// Mirrors `Table` in `shaders/sand_table.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    view: [[f32; 4]; 4],
    eye: [f32; 4],
    lamp: [f32; 4],
    size: [f32; 4],
    stand: [f32; 4],
    sea: [f32; 4],
    body: [f32; 4],
    earth: [f32; 4],
    war: [f32; 4],
    wave: [f32; 4],
    fog: [f32; 4],
    home: [f32; 4],
    starts: [[f32; 4]; STARTS],
    colours: [[f32; 4]; STARTS],
    tone: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BoxInstance {
    at: [f32; 4],
    reach: [f32; 4],
}

/// A map's ground (or its flat picture's card) on the card, ready to be drawn.
pub struct Laid {
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// What the group holds but for the fog's picture, for another with one.
    field: wgpu::TextureView,
    art: wgpu::TextureView,
    fog: Option<wgpu::Texture>,
    /// The ground it shows (world pixels, [`Shape::area`]).
    area: (f32, f32),
    /// What of the uniform does not change from one picture to the next.
    fixed: Uniform,
    indices: wgpu::Buffer,
    corners: u32,
    /// The longer side's steps (the cut sides' and the sea's).
    steps: u32,
    tray: wgpu::Buffer,
    growth: Option<(wgpu::Buffer, u32)>,
    sea: bool,
    card: bool,
}

/// The light of the plate the table turns on, of its glass and of the marks on it, in a look that is not TA Reborn's own:
/// theirs turned into this colour, each as bright as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone([f32; 4]);

impl Tone {
    /// The light of `colour` (sRGB); black is TA Reborn's own.
    pub fn of(colour: [u8; 3]) -> Tone {
        let lut = srgb_to_linear_lut();
        let c = colour.map(|v| lut[v as usize]);
        let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        if light <= 1e-4 { return Tone::default(); }
        Tone([c[0] / light, c[1] / light, c[2] / light, 1.0])
    }
}

/// What draws the table: its pipelines and the targets it is drawn in.
pub struct SandTable {
    /// The light of its plate.
    pub tone: Tone,
    layout: wgpu::BindGroupLayout,
    plate: wgpu::RenderPipeline,
    tray: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    sides: wgpu::RenderPipeline,
    growth: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    sea_sides: wgpu::RenderPipeline,
    columns: wgpu::RenderPipeline,
    embers: wgpu::RenderPipeline,
    field_sampler: wgpu::Sampler,
    art_sampler: wgpu::Sampler,
    /// No fog: what a table has in place of a battle's.
    clear: wgpu::TextureView,
    /// The multisampled colour and depth of the last size drawn.
    targets: Option<((u32, u32), Target, Target)>,
}

/// The squares the sea is drawn in, a side, and the sides of a tree or a rock (as in the shader).
const SEA_SQUARES: u32 = 24;
const SIDES: u32 = 8;

/// Runs `make`, which makes things on the card, and tells what the card said against it: the menus
/// show a map's flat picture where the table cannot be had.
pub fn checked<T>(device: &wgpu::Device, what: &str, make: impl FnOnce() -> T) -> Result<T> {
    let scopes = [wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal].map(|f| device.push_error_scope(f));
    let made = make();
    // (Popped innermost first.)
    match scopes.into_iter().rev().filter_map(|s| pollster::block_on(s.pop())).next() {
        None => Ok(made),
        Some(e) => bail!("{what}: {e}"),
    }
}

/// The shader's source (`TA_SAND_TABLE=<file.wgsl>`: that file's, for trying a change to it).
fn shader_source() -> std::borrow::Cow<'static, str> {
    match std::env::var_os("TA_SAND_TABLE").and_then(|path| std::fs::read_to_string(path).ok()) {
        Some(text) => text.into(),
        None => include_str!("shaders/sand_table.wgsl").into(),
    }
}

/// A picture of a battle's fog of war, a texel a cell.
fn fog_picture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    Target::new(device, "sand table's fog", width, height, wgpu::TextureFormat::Rgba8Unorm, 1, usage).texture
}

/// Whether the table's pipelines may be made on a thread of their own while others are made
/// elsewhere (see [`crate::util::builds_side_by_side`]).
pub fn may_be_made_aside() -> bool {
    crate::util::builds_side_by_side()
}

/// A picture for the table to be drawn into, `width` × `height`.
pub fn picture(device: &wgpu::Device, width: u32, height: u32) -> Result<Target> {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;
    checked(device, "the sand table's picture", || Target::new(device, "sand table", width, height, FORMAT, 1, usage))
}

impl SandTable {
    /// Makes the table's pipelines: a few hundredths of a second, on a worker where it can.
    pub fn new(device: &wgpu::Device) -> Result<SandTable> {
        checked(device, "the sand table's pipelines", || Self::make(device))
    }

    fn make(device: &wgpu::Device) -> SandTable {
        let shader = crate::util::shader_standalone(device, "sand table", &shader_source());
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let texture = |binding: u32, visibility: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let sampler = |binding: u32, visibility: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry { binding, visibility, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sand table"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: both, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                texture(1, both),
                sampler(2, both),
                texture(3, wgpu::ShaderStages::FRAGMENT),
                sampler(4, wgpu::ShaderStages::FRAGMENT),
                texture(5, both),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("sand table"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let two = [Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4] })];
        let make = |label: &str, vertex: &str, fragment: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], clear: bool| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vertex), buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(crate::util::depth_state(!clear)),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend: clear.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("sand table's relief"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        // (Seen at a slant: sharp away from the viewer as well.)
        let art_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sand table's art"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        SandTable {
            tone: Tone::default(),
            plate: make("sand table: plate", "vs_plate", "fs_plate", &[], false),
            tray: make("sand table: tray", "vs_box", "fs_box", &two, false),
            ground: make("sand table: ground", "vs_ground", "fs_ground", &[], false),
            sides: make("sand table: cut sides", "vs_side", "fs_side", &[], false),
            growth: make("sand table: trees and rocks", "vs_growth", "fs_growth", &two, false),
            sea: make("sand table: sea", "vs_sea", "fs_sea", &[], true),
            sea_sides: make("sand table: the sea's sides", "vs_sea_side", "fs_sea_side", &[], true),
            columns: make("sand table: columns of light", "vs_column", "fs_column", &[], true),
            embers: make("sand table: embers", "vs_ember", "fs_ember", &[], true),
            layout,
            field_sampler,
            art_sampler,
            // (Never read: the shader leaves the fog out until there is one.)
            clear: fog_picture(device, (1, 1)).create_view(&Default::default()),
            targets: None,
        }
    }

    /// Lays a battle's `fog` of war over `laid`, for the light to draw in to
    /// ([`Gathering::fog`]).
    pub fn lay_fog(&self, device: &wgpu::Device, queue: &wgpu::Queue, laid: &mut Laid, fog: Fog<'_>) -> Result<()> {
        let (w, h) = fog.cells;
        if w == 0 || h == 0 || fog.texels.len() < w * h * 4 || fog.cell <= 0.0 {
            bail!("a fog of {w} × {h} cells in {} bytes", fog.texels.len());
        }
        let size = (w as u32, h as u32);
        if laid.fog.as_ref().is_none_or(|t| (t.width(), t.height()) != size) {
            let made = checked(device, "a battle's fog on the sand table", || {
                let picture = fog_picture(device, size);
                (self.group(device, &laid.uniform, &laid.field, &laid.art, &picture.create_view(&Default::default())), picture)
            })?;
            (laid.group, laid.fog) = (made.0, Some(made.1));
        }
        if let Some(picture) = &laid.fog {
            crate::util::write_texture_level(queue, picture, 0, size.0, size.1, &fog.texels[..w * h * 4], 4);
        }
        // (The slab is the map's minimap window, from its top left; the fog's is the whole map's.)
        let across = |area: f32, cells: usize| area / (cells as f32 * fog.cell);
        (laid.fixed.fog[1], laid.fixed.fog[2]) = (across(laid.area.0, w), across(laid.area.1, h));
        Ok(())
    }

    /// What the shader reads of a table: `uniform`, its relief, its art and its fog.
    fn group(&self, device: &wgpu::Device, uniform: &wgpu::Buffer, field: &wgpu::TextureView, art: &wgpu::TextureView, fog: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sand table"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(field) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.field_sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(art) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.art_sampler) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(fog) },
            ],
        })
    }

    /// Puts `ground` on the card.
    pub fn lay(&self, device: &wgpu::Device, queue: &wgpu::Queue, ground: &Ground) -> Result<Laid> {
        checked(device, "a map on the sand table", || {
            let art = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sand table's art"),
                size: wgpu::Extent3d { width: ground.art[0].width, height: ground.art[0].height, depth_or_array_layers: 1 },
                mip_level_count: ground.art.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (k, level) in ground.art.iter().enumerate() {
                crate::util::write_texture_level(queue, &art, k as u32, level.width, level.height, &level.rgba, 4);
            }
            let relief = Relief { cols: ground.cols, rows: ground.rows, field: &ground.field, indices: &ground.indices };
            let (sea, kind, body) = match ground.sea {
                Some((level, kind, body)) => (level, match kind { Fluid::Lava => 3.0, Fluid::Acid => 2.0, _ => 1.0 }, body),
                None => (0.0, 0.0, [0.0; 3]),
            };
            let mut laid = self.laid(device, queue, &ground.shape, &relief, art.create_view(&Default::default()));
            laid.fixed.sea = [sea, kind, 0.5 / ground.shape.area.1, 0.0];
            laid.fixed.body = [body[0], body[1], body[2], ground.contour];
            laid.fixed.earth = [ground.earth[0], ground.earth[1], ground.earth[2], ground.high];
            laid.sea = kind > 0.0;
            laid.growth = (!ground.growth.is_empty()).then(|| (buffer(device, queue, "sand table's trees and rocks", &ground.growth, wgpu::BufferUsages::VERTEX), ground.growth.len() as u32));
            laid
        })
    }

    /// Lays a flat picture of `area` on the plate: `picture` one of the interface's own (sRGB in a
    /// plain texture).
    pub fn card(&self, device: &wgpu::Device, queue: &wgpu::Queue, picture: &wgpu::TextureView, area: (f32, f32)) -> Result<Laid> {
        checked(device, "a map's picture on the sand table", || {
            let level = [0.0, 0.0, 0.0, 1.0].map(half_bits);
            let relief = Relief { cols: 2, rows: 2, field: &[level; 4], indices: &[0, 2, 1, 1, 2, 3] };
            let mut laid = self.laid(device, queue, &Shape::card(area), &relief, picture.clone());
            laid.fixed.sea = [0.0, 0.0, 0.0, 1.0];
            laid.card = true;
            laid
        })
    }

    fn laid(&self, device: &wgpu::Device, queue: &wgpu::Queue, shape: &Shape, relief: &Relief<'_>, art: wgpu::TextureView) -> Laid {
        let (cols, rows) = (relief.cols as u32, relief.rows as u32);
        let field = Target::new(device, "sand table's relief", cols, rows, wgpu::TextureFormat::Rgba16Float, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        crate::util::write_texture_level(queue, &field.texture, 0, cols, rows, bytemuck::cast_slice(relief.field), 8);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("sand table"), size: std::mem::size_of::<Uniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let group = self.group(device, &uniform, &field.view, &art, &self.clear);
        let mut fixed = Uniform::zeroed();
        fixed.size = [shape.half.x, shape.half.y, cols as f32, rows as f32];
        fixed.stand = [shape.earth, shape.height, shape.low, 0.0];
        Laid {
            uniform,
            group,
            field: field.view,
            art,
            fog: None,
            area: shape.area,
            fixed,
            indices: buffer(device, queue, "sand table's squares", relief.indices, wgpu::BufferUsages::INDEX),
            corners: relief.indices.len() as u32,
            steps: cols.max(rows) - 1,
            tray: buffer(device, queue, "sand table's tray", &tray(shape.half), wgpu::BufferUsages::VERTEX),
            growth: None,
            sea: false,
            card: false,
        }
    }

    /// Draws `laid` as `sight` sees it into `picture`, a battle `gathering` on it if one is, its water
    /// moving to `time` (seconds); `times`: where a GPU timer has its pass written down.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, laid: &Laid, sight: &Sight, gathering: Option<&Gathering>, picture: &Target, time: f32, times: Option<wgpu::RenderPassTimestampWrites<'_>>) -> Result<()> {
        let size = (picture.texture.width(), picture.texture.height());
        if self.targets.as_ref().is_none_or(|t| t.0 != size) {
            self.targets = None;
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            let made = checked(device, "the sand table's targets", || (Target::new(device, "sand table's colour", size.0, size.1, FORMAT, SAMPLES, usage), Target::new(device, "sand table's depth", size.0, size.1, DEPTH_FORMAT, SAMPLES, usage)))?;
            self.targets = Some((size, made.0, made.1));
        }
        let Some((_, colour, depth)) = self.targets.as_ref() else { bail!("no targets") };
        let mut u = laid.fixed;
        u.view = sight.matrix.to_cols_array_2d();
        u.eye = [sight.eye.x, sight.eye.y, sight.eye.z, time];
        // (The plate as wide as the slab's corners need.)
        u.lamp = [sight.lamp.x, sight.lamp.y, sight.lamp.z, sight.shape.half.length() + 0.24];
        u.stand[3] = if laid.card { 0.0 } else { sight.rise };
        u.tone = self.tone.0;
        let gathering = gathering.filter(|g| g.night > 0.0 && !laid.card);
        if let Some(g) = gathering {
            u.war = [g.lit.clamp(0.0, 1.0), g.night.clamp(0.0, 1.0), g.columns.max(0.0), g.starts.len() as f32];
            u.wave = [g.far, g.wave.clamp(0.0, 1.0), COLUMN, g.thick.clamp(0.01, 1.0)];
            if let Some(drawn) = g.fog.filter(|_| laid.fog.is_some()) {
                u.fog[0] = drawn.come.clamp(0.0, 1.0);
                let half = sight.shape.half;
                u.home = drawn.to.extend((half + Vec2::new(drawn.to.x, drawn.to.z).abs()).length()).to_array();
            }
            for (k, (start, colour)) in g.starts.iter().enumerate() {
                (u.starts[k], u.colours[k]) = (*start, *colour);
            }
        }
        queue.write_buffer(&laid.uniform, 0, bytemuck::bytes_of(&u));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sand table"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colour.view,
                resolve_target: Some(&picture.view),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
            timestamp_writes: times,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &laid.group, &[]);
        // (The ground first: most of the picture, hiding what is behind it.)
        pass.set_pipeline(&self.ground);
        pass.set_index_buffer(laid.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..laid.corners, 0, 0..1);
        if !laid.card {
            pass.set_pipeline(&self.sides);
            pass.draw(0..laid.steps * 6, 0..4);
            if let Some((growth, count)) = &laid.growth {
                pass.set_pipeline(&self.growth);
                pass.set_vertex_buffer(0, growth.slice(..));
                pass.draw(0..SIDES * 9, 0..*count);
            }
        }
        pass.set_pipeline(&self.tray);
        pass.set_vertex_buffer(0, laid.tray.slice(..));
        pass.draw(0..30, 0..TRAY as u32);
        pass.set_pipeline(&self.plate);
        pass.draw(0..6, 0..1);
        if laid.sea {
            pass.set_pipeline(&self.sea_sides);
            pass.draw(0..laid.steps * 6, 0..4);
            pass.set_pipeline(&self.sea);
            pass.draw(0..SEA_SQUARES * SEA_SQUARES * 6, 0..1);
        }
        if let Some(g) = gathering {
            if g.lit > 0.0 && g.lit < 1.0 {
                pass.set_pipeline(&self.embers);
                pass.draw(0..6, 0..EMBERS);
            }
            if g.columns > 0.0 {
                pass.set_pipeline(&self.columns);
                pass.draw(0..6, 0..g.starts.len() as u32);
            }
        }
        Ok(())
    }
}

/// A map's relief as it goes on the card.
struct Relief<'a> {
    cols: usize,
    rows: usize,
    field: &'a [[u16; 4]],
    indices: &'a [u32],
}

fn buffer<T: Pod>(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, contents: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    let bytes: &[u8] = bytemuck::cast_slice(contents);
    let made = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (bytes.len() as u64).max(4), usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    queue.write_buffer(&made, 0, bytes);
    made
}

/// The tray's parts: a steel rail along each side, a bolted plate over each corner.
const TRAY: usize = 8;

fn tray(half: Vec2) -> [BoxInstance; TRAY] {
    let out = half + Vec2::splat(RAIL);
    let rail = |x: f32, z: f32, across: f32, along: f32| BoxInstance { at: [x, RAIL_HIGH * 0.5, z, 0.0], reach: [across, RAIL_HIGH * 0.5, along, 0.0] };
    let plate = |x: f32, z: f32| BoxInstance { at: [x * out.x, RAIL_HIGH * 0.56, z * out.y, 1.0], reach: [RAIL * 1.7, RAIL_HIGH * 0.56, RAIL * 1.7, 0.0] };
    [
        rail(0.0, -out.y, half.x, RAIL),
        rail(0.0, out.y, half.x, RAIL),
        rail(-out.x, 0.0, RAIL, half.y),
        rail(out.x, 0.0, RAIL, half.y),
        plate(-1.0, -1.0),
        plate(1.0, -1.0),
        plate(-1.0, 1.0),
        plate(1.0, 1.0),
    ]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ta_formats::tnt::FEATURE_NONE;

    /// The light of a look is its colour at a lightness of one, so that what is lit in it is as bright as it was; none is TA
    /// Reborn's own.
    #[test]
    fn a_tone_is_as_bright_as_what_it_tones() {
        for colour in [[90, 160, 255], [226, 87, 58], [255, 255, 255], [3, 9, 4]] {
            let Tone([r, g, b, much]) = Tone::of(colour);
            assert!((0.2126 * r + 0.7152 * g + 0.0722 * b - 1.0).abs() < 1e-3 && much == 1.0, "{colour:?}: {r} {g} {b}");
        }
        let Tone([r, g, b, _]) = Tone::of([226, 87, 58]);
        assert!(r > g && g > b);
        assert_eq!((Tone::of([0, 0, 0]), Tone::default().0), (Tone::default(), [0.0; 4]));
    }

    /// A map `w` × `h` cells (multiples of 2) of ground `height` high under a sea at `sea`, its
    /// art one colour but where `art` paints a tile (tile x, y).
    fn map(w: u32, h: u32, sea: i32, height: impl Fn(u32, u32) -> u8, art: impl Fn(u32, u32) -> u8) -> TntMap {
        let (tw, th) = (w / 2, h / 2);
        TntMap {
            width: w,
            height: h,
            sea_level: sea,
            tiles: (0..=255u8).map(|c| Box::new([c; TILE_SIZE * TILE_SIZE])).collect(),
            tile_map: (0..th).flat_map(|y| (0..tw).map(move |x| (x, y))).map(|(x, y)| art(x, y) as u16).collect(),
            heights: (0..h).flat_map(|z| (0..w).map(move |x| (x, z))).map(|(x, z)| height(x, z)).collect(),
            features: vec![FEATURE_NONE; (w * h) as usize],
            feature_names: Vec::new(),
            minimap: ta_formats::image::IndexedImage::new(4, 4, 0),
            flags: Vec::new(),
        }
    }

    fn palette() -> Palette {
        // Grey steps, but for a few colours of their own: 1 red, 2 blue, 3 sand.
        let mut palette = Palette::default();
        for (i, c) in palette.colors.iter_mut().enumerate() {
            c[..3].copy_from_slice(&match i { 1 => [230, 10, 10], 2 => [16, 48, 110], 3 => [170, 140, 90], i => [i as u8; 3] });
        }
        palette
    }

    fn hill(x: u32, z: u32) -> u8 {
        let d = (x as f32 - 90.0).hypot(z as f32 - 40.0);
        (30.0 + 150.0 * (-(d * d) / 500.0).exp()) as u8
    }

    /// The map's picture is its art read texel by texel, then halved and halved again down to one: made from
    /// tiles worked out once for all of these, it is the same to the bit, whatever the map's size.
    #[test]
    fn the_maps_picture_is_its_art_halved_down_to_a_texel() {
        let (palette, lut) = (palette(), srgb_to_linear_lut());
        for (w, h) in [(2, 8), (4, 8), (4, 14), (18, 16), (64, 200), (130, 128), (300, 90)] {
            let mut land = map(w, h, 0, |_, _| 0, |x, y| (x * 7 + y * 3) as u8);
            // (No tile of one colour: each its own pattern.)
            for (i, tile) in land.tiles.iter_mut().enumerate() {
                tile.iter_mut().enumerate().for_each(|(k, p)| *p = (i + k * 5 + k / TILE_SIZE) as u8);
            }
            let (across, down) = minimap_window(w, h);
            let size = (across as usize * CELL_SIZE, down as usize * CELL_SIZE);
            let levels = art(&land, &palette, size);
            let (mut w, mut h) = (levels[0].width as usize, levels[0].height as usize);
            let r = size.0 / w;
            let art_at = |x: usize, y: usize| {
                let tile = land.tile_map[y / TILE_SIZE * (land.width as usize / 2) + x / TILE_SIZE];
                let c = palette.colors[land.tiles[tile as usize][y % TILE_SIZE * TILE_SIZE + x % TILE_SIZE] as usize];
                Vec3::new(lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize])
            };
            let mut texels = Vec::new();
            for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
                let block = (0..r * r).fold(Vec3::ZERO, |sum, i| sum + art_at(x * r + i % r, y * r + i / r));
                texels.push(block / (r * r) as f32);
            }
            for (k, level) in levels.iter().enumerate() {
                assert_eq!((level.width as usize, level.height as usize), (w, h), "level {k} of {size:?}");
                assert!(level.rgba == texels.iter().flat_map(|&c| texel(c)).collect::<Vec<u8>>(), "level {k} of {size:?}, {w} x {h}");
                assert_eq!((w, h) == (1, 1), k + 1 == levels.len(), "level {k} of {size:?}: down to one texel, and no farther");
                texels = halved(&texels, w, h);
                (w, h) = ((w / 2).max(1), (h / 2).max(1));
            }
        }
    }

    #[test]
    fn a_map_is_read_as_its_flat_picture_shows_it() {
        let land = map(128, 128, 0, hill, |_, _| 3);
        let ground = Ground::read(&land, &palette(), |f| f, &[]);
        assert_eq!(ground.shape.area, (126.0 * 16.0, 120.0 * 16.0), "the minimap's window, as the flat picture's");
        assert_eq!((ground.cols, ground.rows), (127, 121), "a square a cell");
        assert!(ground.sea.is_none());
        // Its hill where the map has it, softened a little; it stands as high as a relief is made to.
        assert!((ground.height(90.0 / 126.0, 40.0 / 120.0) - 180.0).abs() < 4.0, "{}", ground.height(90.0 / 126.0, 40.0 / 120.0));
        assert!((ground.height(0.02, 0.95) - 30.0).abs() < 1.0);
        let stands = (ground.high - ground.shape.low) * ground.shape.height;
        assert!((0.15..=0.36).contains(&stands), "{stands}");
        // A big map is read at no more than 256 squares a side, its sea found and measured.
        let sea = map(640, 320, 75, |x, _| if x < 200 { 20 } else { 110 }, |x, _| if x < 100 { 2 } else { 3 });
        let ground = Ground::read(&sea, &palette(), |f| f, &[]);
        assert!(ground.cols == MOST && ground.rows < MOST, "{} × {}", ground.cols, ground.rows);
        assert!((ground.cols as f32 / ground.rows as f32 - 638.0 / 312.0).abs() < 0.03, "squares, not slabs");
        let (level, kind, body) = ground.sea.expect("a sea");
        assert_eq!((level, kind), (75.0, Fluid::Water));
        assert!(body[2] > body[0] * 3.0, "as blue as it is painted: {body:?}");
        assert!(ground.surface(0.1, 0.5) == 75.0 && ground.height(0.1, 0.5) < 30.0, "the sea's own surface over its bed");
        assert!(ground.earth[0] > ground.earth[2], "cut from the dry land's earth: {:?}", ground.earth);
        assert!(matches!(Ground::read(&sea, &palette(), |_| Fluid::Lava, &[]).sea, Some((_, Fluid::Lava, _))), "what the map's own file says it is");
        assert!(Ground::read(&sea, &palette(), |_| Fluid::Void, &[]).sea.is_none(), "a painted void has no surface");
        // The art down to its last texel.
        assert_eq!((ground.art.last().unwrap().width, ground.art.last().unwrap().height), (1, 1));
        assert!(ground.art[0].width as usize >= ART);
    }

    /// A map of a cell or two, as a mod may bring one, is read as any other.
    #[test]
    fn the_smallest_maps_are_read() {
        for (w, h) in [(2, 2), (16, 16), (4, 64)] {
            let ground = Ground::read(&map(w, h, 9, |x, z| (x + z) as u8, |_, _| 3), &palette(), |f| f, &[]);
            assert!(ground.cols >= 2 && ground.rows >= 2);
            assert!(ground.height(0.5, 0.5).is_finite() && ground.outline.iter().all(|p| p.is_finite()));
        }
    }

    /// Held whole in its picture however it is turned, tipped, swaying or half risen; from straight
    /// above, before it rises, exactly the flat picture's own rectangle.
    #[test]
    fn the_table_stays_in_its_picture() {
        let ground = Arc::new(Ground::read(&map(192, 96, 40, hill, |_, _| 3), &palette(), |f| f, &[]));
        for size in [(480.0, 480.0), (300.0, 620.0), (900.0, 300.0)] {
            for framed in [0.0, 0.7, 2.4, -1.57] {
                for (tip, rise) in [(TIP, 1.0), (TIPS.0, 1.0), (TIPS.1, 0.4), (TIP, 0.0)] {
                    for turn in [framed - sway(tip), framed, framed + sway(tip)] {
                        let sight = Sight::of(&ground, Pose { turn, framed, tip, rise, near: None }, size, 14.0);
                        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.0), (0.47, 0.42)] {
                            let (px, py) = sight.at(x * ground.shape.area.0, z * ground.shape.area.1);
                            assert!(px > 0.0 && py > 0.0 && px < size.0 && py < size.1, "{size:?} turned {turn} tipped {tip}: {x},{z} at {px},{py}");
                        }
                    }
                }
            }
        }
        let flat = Pose { turn: 0.0, framed: 0.0, tip: FROM_ABOVE, rise: 0.0, near: None };
        for sight in [Sight::of(&ground, flat, (400.0, 400.0), 10.0), Sight::of_card(ground.shape.area, flat, (400.0, 400.0), 10.0)] {
            let high = 380.0 * ground.shape.area.1 / ground.shape.area.0;
            let (nw, se) = (sight.at(0.0, 0.0), sight.at(ground.shape.area.0, ground.shape.area.1));
            assert!((nw.0 - 10.0).abs() < 0.2 && (nw.1 - (200.0 - high / 2.0)).abs() < 0.2, "{nw:?}");
            assert!((se.0 - 390.0).abs() < 0.2 && (se.1 - (200.0 + high / 2.0)).abs() < 0.2, "{se:?}");
        }
    }

    /// A picture as tall as the table needs for its width shows it as large as that width lets it,
    /// whatever the map's shape: a taller one shows it no larger, a lower one smaller.
    #[test]
    fn a_picture_is_as_tall_as_its_table_needs() {
        for (w, h) in [(128, 128), (256, 128), (128, 256), (384, 128)] {
            let ground = Arc::new(Ground::read(&map(w, h, 40, hill, |_, _| 3), &palette(), |f| f, &[]));
            let area = ground.shape.area;
            // How much of a picture's width the table takes, swaying, in one `tall` times as high.
            let across = |tall: f32| {
                let (mut least, mut most) = (f32::MAX, f32::MIN);
                for turn in [-sway(TIP), 0.0, sway(TIP)] {
                    let sight = Sight::of(&ground, Pose { turn, framed: 0.0, tip: TIP, rise: 1.0, near: None }, (1000.0, 1000.0 * tall), 0.0);
                    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                        let x = sight.at(u * area.0, v * area.1).0;
                        (least, most) = (least.min(x), most.max(x));
                    }
                }
                (most - least) / 1000.0
            };
            let tall = tall_for(area.0 / area.1);
            let (fits, taller, lower) = (across(tall), across(tall * 1.4), across(tall * 0.75));
            println!("{w}x{h}: {tall:.3} tall, {fits:.3} of the width; taller {taller:.3}, lower {lower:.3}");
            assert!(fits > taller * 0.97, "{w}x{h}: {fits} of the width, {taller} in a taller picture");
            assert!(lower < fits * 0.9, "{w}x{h}: no taller than it need be, {lower} against {fits}");
        }
    }

    /// Close to, the ground fills the picture: no edge of the slab in it, whatever the map's shape,
    /// wherever it looks and however it is turned; and the place asked for is in its middle where
    /// that can be.
    #[test]
    fn close_to_the_ground_fills_the_picture() {
        for (w, h) in [(192, 96), (96, 96), (64, 256)] {
            let ground = Arc::new(Ground::read(&map(w, h, 40, hill, |_, _| 3), &palette(), |f| f, &[]));
            for size in [(320.0, 104.0), (900.0, 160.0), (300.0, 300.0)] {
                for turn in [0.0, 0.3, -0.8, 2.5] {
                    for at in [[0.5, 0.5], [0.0, 0.0], [1.0, 0.2]] {
                        for (foot, over) in [(0.0, 0.0), (0.4, 0.0), (0.4, 0.3)] {
                            let sight = Sight::of(&ground, Pose { turn, framed: 0.0, tip: 0.6, rise: 1.0, near: Some(Near { at, across: 0.5, foot, over }) }, size, 0.0);
                            // The slab's four edges, all along, are out of the picture, or under its
                            // words, or no further in than they may come.
                            let free = |x: f32, y: f32| {
                                let (x, y) = ((x / size.0 * 2.0 - 1.0).abs(), y / size.1 * 2.0 - 1.0);
                                x < 1.0 - over - 0.01 && y > over - 0.98 && y < (1.0 - over).min(1.0 - 2.0 * foot) - 0.01
                            };
                            for k in 0..=40 {
                                let t = k as f32 / 40.0;
                                for (u, v) in [(t, 0.0), (t, 1.0), (0.0, t), (1.0, t)] {
                                    let (x, y) = sight.at(u * ground.shape.area.0, v * ground.shape.area.1);
                                    assert!(!free(x, y), "{w}×{h} at {at:?} turned {turn} in {size:?}, words over {foot}: the edge {u},{v} at {x},{y}");
                                }
                            }
                        }
                    }
                }
            }
            // (On level ground: from a hilltop the picture looks lower.)
            let ground = Arc::new(Ground::read(&map(w, h, 40, |_, _| 60, |_, _| 3), &palette(), |f| f, &[]));
            for (foot, high) in [(0.0, 52.0), (0.5, 26.0)] {
                let sight = Sight::of(&ground, Pose { tip: 0.6, near: Some(Near { at: [0.5, 0.5], across: 0.2, foot, over: 0.0 }), ..Pose::default() }, (320.0, 104.0), 0.0);
                let (x, y) = sight.at(0.5 * ground.shape.area.0, 0.5 * ground.shape.area.1);
                assert!((x - 160.0).abs() < 0.5 && (y - high).abs() < if foot > 0.0 { 4.0 } else { 0.5 }, "{x},{y} over {foot}");
            }
        }
    }

    /// The edge let far in, a place by it stands clear of the picture's rim and over its words: a
    /// Commander on a start in the map's corner.
    #[test]
    fn a_place_by_the_edge_is_clear_of_the_rim() {
        let size = (860.0, 184.0);
        for (w, h) in [(192, 96), (96, 96), (64, 256)] {
            let ground = Arc::new(Ground::read(&map(w, h, 40, |_, _| 60, |_, _| 3), &palette(), |f| f, &[]));
            for turn in [-0.24, 0.0, 0.24] {
                for at in [[0.5, 0.05], [0.95, 0.5], [0.05, 0.05], [0.95, 0.05]] {
                    let near = Near { at, across: 0.44, foot: 0.43, over: 0.7 };
                    let sight = Sight::of(&ground, Pose { turn, tip: 0.62, near: Some(near), ..Pose::default() }, size, 0.0);
                    let (x, y) = sight.at(at[0] * ground.shape.area.0, at[1] * ground.shape.area.1);
                    assert!(x > 40.0 && x < size.0 - 40.0 && y > 18.0 && y < size.1 * 0.57, "{w}×{h} at {at:?} turned {turn}: {x},{y}");
                }
            }
        }
    }

    /// A page's sight of the table and a camera of its own that takes it up show every place alike,
    /// alone in its picture and as a part of a window's.
    #[test]
    fn a_camera_takes_up_a_pages_sight_where_it_stands() {
        let ground = Arc::new(Ground::read(&map(192, 96, 40, hill, |_, _| 3), &palette(), |f| f, &[]));
        let size = (420.0, 310.0);
        for pose in [
            Pose { turn: 0.4, framed: 0.3, ..Pose::default() },
            Pose { turn: -2.0, framed: -2.0, tip: 0.6, rise: 0.7, near: None },
            Pose { tip: 0.62, near: Some(Near { at: [0.3, 0.6], across: 0.4, foot: 0.3, over: 0.2 }), ..Pose::default() },
        ] {
            let page = Sight::of(&ground, pose, size, 20.0);
            let alone = Sight::through(&ground, page.shot(), page.rise(), size);
            let (min, whole) = ((560.0, 90.0), (1600.0, 900.0));
            let window = Sight::through(&ground, page.shot().within(min, size, whole), page.rise(), whole);
            assert_eq!(alone.level(), page.level());
            for (u, v) in [(0.0, 0.0), (1.0, 0.1), (0.47, 0.42), (0.2, 0.9)] {
                let (x, z) = (u * ground.shape.area.0, v * ground.shape.area.1);
                let (a, b, c) = (page.at(x, z), alone.at(x, z), window.at(x, z));
                assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05, "{pose:?}: {u},{v} at {a:?}, through its camera {b:?}");
                assert!((a.0 + min.0 - c.0).abs() < 0.1 && (a.1 + min.1 - c.1).abs() < 0.1, "{pose:?}: {u},{v} at {a:?} on its page, {c:?} in the window");
            }
        }
    }

    /// Between two shots it goes the short way round and from the one to the other, whatever is behind
    /// the eye is not said to be anywhere in the picture.
    #[test]
    fn a_camera_goes_from_one_shot_to_another() {
        let from = Shot { turn: 3.0, tip: 0.9, at: Vec3::ZERO, away: 5.6, tall: 2.6, shift: Vec2::new(0.2, -0.1) };
        let to = Shot { turn: -3.0, tip: 0.6, at: Vec3::new(0.5, 0.2, -0.5), away: 0.4, tall: 0.3, shift: Vec2::ZERO };
        assert_eq!(from.toward(to, 0.0), from);
        let half = from.toward(to, 0.5);
        assert!((half.turn - std::f32::consts::PI).abs() < 1e-4, "the short way: {}", half.turn);
        assert!((half.away - (5.6f32 * 0.4).sqrt()).abs() < 1e-3);
        let there = from.toward(to, 1.0);
        assert!((there.away - to.away).abs() < 1e-5 && (there.tall - to.tall).abs() < 1e-5 && there.at.distance(to.at) < 1e-6);
        let ground = Arc::new(Ground::read(&map(192, 96, 40, hill, |_, _| 3), &palette(), |f| f, &[]));
        let (at, _) = ground.on_the_slab(1500.0, 700.0);
        let close = Sight::through(&ground, Shot { turn: 0.0, tip: 0.6, at, away: 0.3, tall: 0.3, shift: Vec2::ZERO }, 1.0, (800.0, 600.0));
        let (x, y) = close.ahead(1500.0, 700.0, 0.0).expect("the place it looks at");
        assert!((x - 400.0).abs() < 0.5 && (y - 300.0).abs() < 0.5, "in its middle: {x},{y}");
        assert!(close.ahead(1500.0, 1500.0, 0.0).is_none(), "behind the eye");
        let (x, z) = ground.off_the_slab(at);
        assert!((x - 1500.0).abs() < 0.1 && (z - 700.0).abs() < 0.1, "and back to the world: {x},{z}");
        // Told by a place at another height it is the same view.
        for y in [0.0, 0.15, 0.4] {
            let told = from.at_height(y);
            assert!((told.at.y - y).abs() < 1e-5);
            let ((a, ea), (b, eb)) = (from.matrix(1.6), told.matrix(1.6));
            assert!(ea.distance(eb) < 1e-4);
            for p in [Vec3::ZERO, Vec3::new(0.8, 0.2, -0.3), Vec3::new(-0.6, 0.1, 0.7)] {
                assert!(a.project_point3(p).truncate().distance(b.project_point3(p).truncate()) < 1e-3, "{y}: {p}");
            }
        }
        // Closing in on a place (and drawing back from it), the place crosses the picture steadily.
        let wide = Shot { turn: 0.4, tip: 0.7, at: Vec3::ZERO, away: 5.6, tall: 2.6, shift: Vec2::ZERO };
        let narrow = Shot { at, away: 0.4, tall: 0.18, ..wide };
        let across = |shot: Shot| {
            let (x, y) = Sight::through(&ground, shot, 1.0, (800.0, 600.0)).ahead(1500.0, 700.0, 0.0).expect("ahead");
            (x - 400.0).hypot(y - 300.0)
        };
        let far = across(wide);
        assert!(far > 40.0, "off to a side at first: {far}");
        for k in [0.2, 0.4, 0.6, 0.8, 1.0] {
            for (shot, left) in [(wide.toward(narrow, k), 1.0 - k), (narrow.toward(wide, k), k)] {
                let off = across(shot) / far;
                assert!((off - left).abs() < 0.12, "{k}: {off} of the way off, not {left}");
            }
        }
    }

    /// The light of a gathering battle has every place of the map within its reach, from however many
    /// starts it comes, and every player's is bright enough to see.
    #[test]
    fn a_gathering_battles_light_reaches_the_whole_map() {
        let ground = Ground::read(&map(192, 96, 40, hill, |_, _| 3), &palette(), |f| f, &[]);
        let start = |u: f32, v: f32| Start { at: (u * ground.shape.area.0, v * ground.shape.area.1), colour: [0.02, 0.05, 0.7], bright: 1.0 };
        for starts in [vec![], vec![start(0.1, 0.1)], vec![start(0.1, 0.1), start(0.9, 0.8)], vec![start(0.5, 0.5); 14]] {
            let g = Gathering::new(&ground, &starts);
            assert_eq!(g.starts.len(), starts.len().clamp(1, STARTS));
            assert_eq!((g.night, g.lit, g.columns, g.wave), (0.0, 0.0, 0.0, 0.0), "still to begin");
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
                let p = ground.shape.stands(u, v, 0.0);
                let near = g.starts.iter().map(|(s, _)| (p.x - s[0]).hypot(p.z - s[2])).fold(f32::MAX, f32::min);
                assert!(near <= g.far + 1e-3, "{} starts: {u},{v} is {near} off, the light goes {}", starts.len(), g.far);
            }
        }
        for paint in [[0.0, 0.0, 0.0], [0.01, 0.02, 0.8], [0.8, 0.0, 0.0], [0.9, 0.9, 0.9], [0.9, 0.7, 0.0]] {
            let light = as_light(paint);
            let grey = light.dot(Vec3::new(0.2126, 0.7152, 0.0722));
            assert!((0.2..=1.0).contains(&grey) && light.max_element() <= 1.65, "{paint:?} as light {light:?}");
        }
    }

    /// The slab rises whole: nothing of it before, all of it after, its middle first.
    #[test]
    fn it_rises_from_nothing_to_all() {
        for (u, v) in [(0.0, 0.0), (0.5, 0.5), (1.0, 0.3)] {
            assert_eq!(risen(0.0, u, v), 0.0);
            assert_eq!(risen(1.0, u, v), 1.0);
        }
        assert!(risen(0.4, 0.5, 0.5) > risen(0.4, 0.9, 0.9));
    }

    #[test]
    fn its_shader_is_sound() {
        use wgpu::naga;
        let source = include_str!("shaders/sand_table.wgsl");
        let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let size = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Table")).map(|(_, t)| t.inner.size(module.to_ctx()));
        assert_eq!(size, Some(std::mem::size_of::<Uniform>() as u32), "the shader's Table is this file's Uniform");
        assert!(source.contains(&format!("square % {SEA_SQUARES}u")), "the sea's squares");
        assert!(source.contains(&format!("* {:.8};", std::f64::consts::TAU / SIDES as f64)), "a tree's sides");
    }

    /// A card to draw on, with GPU timers where it has them.
    pub(crate) fn card() -> (wgpu::Device, wgpu::Queue, bool) {
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::HighPerformance, None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("GPU adapter");
        let timed = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let features = if timed { wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("sand table test"), required_features: features, ..Default::default() })).expect("device");
        (device, queue, timed)
    }

    pub(crate) fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, picture: &Target) -> image::RgbaImage {
        let (w, h) = (picture.texture.width(), picture.texture.height());
        let row = (w * 4).next_multiple_of(256);
        let read = device.create_buffer(&wgpu::BufferDescriptor { label: Some("sand table readback"), size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(picture.texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, picture.texture.size());
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = read.slice(..).get_mapped_range().unwrap();
        image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(bytes[(y * row + x * 4) as usize..][..4].try_into().unwrap()))
    }

    fn drawn(card: &(wgpu::Device, wgpu::Queue, bool), table: &mut SandTable, laid: &Laid, sight: &Sight, size: (u32, u32)) -> image::RgbaImage {
        let (device, queue, _) = card;
        let target = picture(device, size.0, size.1).unwrap();
        let mut encoder = device.create_command_encoder(&Default::default());
        table.draw(device, queue, &mut encoder, laid, sight, None, &target, 1.5, None).unwrap();
        queue.submit([encoder.finish()]);
        pixels(device, queue, &target)
    }

    /// A red patch on a hill's top is red in the picture where [`Sight::at`] says it is, however the
    /// table is turned, tipped or risen: what the interface puts on the map stands where it should.
    #[test]
    #[ignore = "requires a GPU"]
    fn what_is_put_on_the_map_stands_where_the_ground_is_drawn() {
        let card = card();
        // (A tile painted where the hill's top is drawn: half its height further north.)
        let land = map(128, 128, 0, hill, |x, y| u8::from((44..=46).contains(&x) && (16..=18).contains(&y)) + 200 * u8::from(!((44..=46).contains(&x) && (16..=18).contains(&y))));
        let ground = Arc::new(Ground::read(&land, &palette(), |f| f, &[]));
        let mut table = SandTable::new(&card.0).unwrap();
        let laid = table.lay(&card.0, &card.1, &ground).unwrap();
        let (x, z) = (45.5 * 32.0, 40.0 * 16.0);
        for (turn, tip, rise) in [(0.0, TIP, 1.0), (0.9, TIPS.0, 1.0), (-2.2, 1.1, 1.0), (0.2, TIP, 0.45), (0.0, FROM_ABOVE, 1.0)] {
            let sight = Sight::of(&ground, Pose { turn, framed: turn, tip, rise, near: None }, (640.0, 480.0), 16.0);
            let picture = drawn(&card, &mut table, &laid, &sight, (640, 480));
            let (px, py) = sight.at(x, z);
            let p = picture.get_pixel(px as u32, py as u32).0;
            assert!(p[0] as i32 > p[1] as i32 + 60 && p[0] as i32 > p[2] as i32 + 60, "turned {turn}, tipped {tip}, risen {rise}: {p:?} at {px},{py}");
        }
    }

    /// The installed game's maps on the table, pictured into `TA_TABLE_OUT` (`TA_TABLE_MAPS=a,b`,
    /// `TA_TABLE_SIZE=960x720`, `TA_TABLE_POSES="turn,tip,rise[,across,u,v[,foot,over]];..."` in degrees, close
    /// to where `across` is given), and how long each takes to read, to lay and to draw.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_maps_on_the_table() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&root, "base").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let size = var("TA_TABLE_SIZE", "960x720").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        let card = card();
        let mut table = SandTable::new(&card.0).unwrap();
        for name in var("TA_TABLE_MAPS", "Coast To Coast,Two Continents,Red Hot Lava,Metal Heck,Greenhaven").split(',') {
            let Some(land) = vfs.read_opt(&format!("maps/{name}.tnt")).and_then(|b| TntMap::parse(&b).ok()) else {
                eprintln!("{name}: no such map");
                continue;
            };
            let start = std::time::Instant::now();
            let ground = Arc::new(Ground::read(&land, &palette, |f| f, &[]));
            let read = start.elapsed();
            let start = std::time::Instant::now();
            let laid = table.lay(&card.0, &card.1, &ground).unwrap();
            println!("{name}: {} × {} cells, read in {read:.1?}, laid in {:.1?}; sea {:?}, steep {:.2}, lift {:.2}, contours {}", land.width, land.height, start.elapsed(), ground.sea, steepness(&ground.heights, ground.cols, ground.rows, ground.shape.area.0 / (ground.cols - 1) as f32, ground.sea.map(|s| s.0)), ground.shape.height * ground.shape.area.0.max(ground.shape.area.1) / 2.0, ground.contour);
            let mut times = Vec::new();
            for (k, pose) in var("TA_TABLE_POSES", "0,50,1").split(';').enumerate() {
                let mut v = pose.split(',').map(|v| v.trim().parse::<f32>().unwrap());
                let (turn, tip, rise) = (v.next().unwrap().to_radians(), v.next().unwrap().to_radians(), v.next().unwrap());
                let near = v.next().map(|across| Near { across, at: [v.next().unwrap(), v.next().unwrap()], foot: v.next().unwrap_or(0.0), over: v.next().unwrap_or(0.0) });
                let sight = Sight::of(&ground, Pose { turn, framed: 0.0, tip, rise, near }, (size.0 as f32, size.1 as f32), 18.0);
                let picture = drawn(&card, &mut table, &laid, &sight, size);
                if let Some(out) = std::env::var_os("TA_TABLE_OUT") {
                    std::fs::create_dir_all(&out).unwrap();
                    picture.save(std::path::Path::new(&out).join(format!("{}_{k}.png", name.replace(' ', "_")))).unwrap();
                }
                times.push(gpu_time(&card, &mut table, &laid, &sight, None, size));
            }
            println!("  drawn at {} × {} in {:.3?} ms", size.0, size.1, times);
        }
    }

    /// A battle gathering on the installed game's maps, pictured into `TA_TABLE_OUT` (`TA_TABLE_MAPS`,
    /// `TA_TABLE_SIZE`; `TA_TABLE_LIT="lit[,night,columns,wave];..."` a picture for each; `TA_TABLE_SHOT=
    /// "turn,tip,away,tall,x,y"` in degrees and table units, x and y where in the picture the map's
    /// middle is), and how long each takes on the GPU.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn a_battle_gathers_on_the_table() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&root, "base").unwrap();
        vfs.mount_builtin();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let numbers = |list: &str| list.split(',').map(|v| v.trim().parse::<f32>().unwrap()).collect::<Vec<f32>>();
        let size = var("TA_TABLE_SIZE", "1600x900").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        // (Only where it is asked for: they are the game's own maps.)
        let out = std::env::var_os("TA_TABLE_OUT").map(std::path::PathBuf::from);
        if let Some(out) = &out {
            std::fs::create_dir_all(out).unwrap();
        }
        let card = card();
        let mut table = SandTable::new(&card.0).unwrap();
        let colours = [[0.02, 0.09, 0.80], [0.72, 0.02, 0.02], [0.80, 0.80, 0.80], [0.03, 0.50, 0.05], [0.04, 0.02, 0.35], [0.45, 0.05, 0.60], [0.85, 0.65, 0.02], [0.02, 0.02, 0.02], [0.10, 0.55, 0.80], [0.60, 0.40, 0.20]];
        for name in var("TA_TABLE_MAPS", "Sapphire Reach,Coast To Coast,Red Hot Lava,Metal Heck").split(',') {
            let Some(land) = vfs.read_opt(&format!("maps/{name}.tnt")).and_then(|b| TntMap::parse(&b).ok()) else {
                eprintln!("{name}: no such map");
                continue;
            };
            let ota = vfs.read_opt(&format!("maps/{name}.ota")).map(|b| String::from_utf8_lossy(&b).to_ascii_lowercase()).unwrap_or_default();
            let schema = ota.split("[schema 1]").next().unwrap_or("");
            let mut starts: Vec<(u32, (f32, f32))> = schema
                .split("specialwhat=startpos")
                .skip(1)
                .filter_map(|s| {
                    let field = |key: &str| s.split(key).nth(1)?.split(';').next()?.trim().parse::<f32>().ok();
                    Some((s.split(';').next()?.trim().parse().ok()?, (field("xpos=")?, field("zpos=")?)))
                })
                .collect();
            starts.sort_by_key(|s| s.0);
            let lava = ota.contains("lavaworld=1");
            let ground = Arc::new(Ground::read(&land, &palette, |f| if lava && f == Fluid::Water { Fluid::Lava } else { f }, &[]));
            let laid = table.lay(&card.0, &card.1, &ground).unwrap();
            let starts: Vec<Start> = starts.iter().take(var("TA_TABLE_STARTS", "4").parse().unwrap()).enumerate().map(|(k, s)| Start { at: s.1, colour: colours[k % colours.len()], bright: if k == 0 { 1.35 } else { 1.0 } }).collect();
            let mut gathering = Gathering::new(&ground, &starts);
            let v = numbers(&var("TA_TABLE_SHOT", "-24,38,4.6,2.15,0.16,0.05"));
            let shot = Shot { turn: v[0].to_radians(), tip: v[1].to_radians(), at: Vec3::new(0.0, 0.1, 0.0), away: v[2], tall: v[3], shift: Vec2::new(v[4], v[5]) };
            let sight = Sight::through(&ground, shot, 1.0, (size.0 as f32, size.1 as f32));
            for (k, lit) in var("TA_TABLE_LIT", "0;0.3;0.62;1").split(';').enumerate() {
                let v = numbers(lit);
                let or = |i: usize, or: f32| v.get(i).copied().unwrap_or(or);
                (gathering.lit, gathering.night, gathering.columns, gathering.wave) = (v[0], or(1, 1.0), or(2, 1.0), or(3, 0.0));
                let (device, queue, _) = &card;
                let target = picture(device, size.0, size.1).unwrap();
                let mut encoder = device.create_command_encoder(&Default::default());
                table.draw(device, queue, &mut encoder, &laid, &sight, Some(&gathering), &target, 1.5 + k as f32, None).unwrap();
                queue.submit([encoder.finish()]);
                let drawn = pixels(device, queue, &target);
                if let Some(out) = &out {
                    drawn.save(out.join(format!("{}_{k}.png", name.replace(' ', "_")))).unwrap();
                }
            }
            println!("{name}: {} starts, drawn at {} × {} in {:.3} ms", starts.len(), size.0, size.1, gpu_time(&card, &mut table, &laid, &sight, Some(&gathering), size));
        }
    }

    /// The table's pass on the GPU (milliseconds, the median of many).
    fn gpu_time(card: &(wgpu::Device, wgpu::Queue, bool), table: &mut SandTable, laid: &Laid, sight: &Sight, gathering: Option<&Gathering>, size: (u32, u32)) -> f32 {
        let target = picture(&card.0, size.0, size.1).unwrap();
        timed(card, |encoder, times| table.draw(&card.0, &card.1, encoder, laid, sight, gathering, &target, 1.5, Some(times)).unwrap())
    }

    /// The pass `draw` makes on the GPU (milliseconds, the median of many).
    pub(crate) fn timed((device, queue, timed): &(wgpu::Device, wgpu::Queue, bool), mut draw: impl FnMut(&mut wgpu::CommandEncoder, wgpu::RenderPassTimestampWrites<'_>)) -> f32 {
        if !timed {
            return f32::NAN;
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let mut times = Vec::new();
        for _ in 0..40 {
            let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut encoder = device.create_command_encoder(&Default::default());
            draw(&mut encoder, wgpu::RenderPassTimestampWrites { query_set: &queries, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) });
            encoder.resolve_query_set(&queries, 0..2, &resolve, 0);
            encoder.copy_buffer_to_buffer(&resolve, 0, &read, 0, 16);
            queue.submit([encoder.finish()]);
            read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let bytes = read.slice(..).get_mapped_range().unwrap();
            let at = |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
            times.push(at(1).wrapping_sub(at(0)) as f32 * queue.get_timestamp_period() / 1e6);
        }
        times.sort_by(f32::total_cmp);
        times[times.len() / 2]
    }
}
