//! The menus' steelwork in Forged Alliance's look: for each of its factions a picture of the parts TA Reborn's pages and
//! its battles' interface are built of ([`sheet`]), with the table that says where each part is and how they are hung
//! (`ta_ui::steel::Make`; docs/MODDING.md).
//!
//! The lines and the light round them, the slates and the edges of the glass are drawn by rule, from each texel's distance
//! to a shape. The clamps at a frame's corners are the copy's own (its battle's `options-panel` border): lifted off the
//! black glass they are painted on, and enlarged along the edges in them.

use rayon::prelude::*;

use crate::files::Files;
use crate::{Error, Result, dds};

/// The picture's texels a point, and how many of them one of the game's pixels takes: its art stands at its own size on a
/// screen of 1080 lines, where a point is a pixel and a half.
const SCALE: usize = 4;
const GROWN: f32 = SCALE as f32 / 1.5;
/// How wide the picture is, in points.
const WIDE: usize = 552;

/// A faction whose look a sheet is in.
pub struct Faction {
    /// The folder of its interface's art (`textures/ui/<name>`), and its sheet's name in the mod.
    pub name: &'static str,
    /// The light its lines and frames are made of, that light at its whitest, and the glow round it.
    light: [u8; 3],
    white: [u8; 3],
    glow: [u8; 3],
    /// Whether its corners are round, not cut off; and how far the glass in a frame is cut off at them, in points.
    round: bool,
    corner: f32,
    /// How far in the upright pieces of its border hold their beam, against its corners', in the game's pixels.
    hung: f32,
    /// A plate's glass at its top and its foot (as the glass of the game's own small buttons falls), and the wall's at a
    /// screen's top and its foot, with the lines ruled on it.
    plate: [&'static str; 2],
    wall: [&'static str; 3],
}

/// The clamps at the corners of the game's border, each a piece in the corner and one beneath or above it, and the glass of
/// its middle.
const CLAMPS: [&str; 9] = ["m", "ul", "ur", "ll", "lr", "vert_ul", "vert_ur", "vert_ll", "vert_lr"];

impl Faction {
    /// A piece of its battle's `options-panel` border.
    fn piece(&self, name: &str) -> String {
        format!("textures/ui/{}/game/options-panel/options_brd_{name}.dds", self.name)
    }

    /// The copy's files its sheet is made of.
    pub fn art(&self) -> impl Iterator<Item = String> + '_ {
        CLAMPS.iter().map(|name| self.piece(name))
    }
}

/// The factions, the theme's own (the UEF's) first.
pub const FACTIONS: [Faction; 4] = [
    Faction {
        name: "uef",
        light: [186, 219, 219],
        white: [234, 247, 247],
        glow: [120, 178, 189],
        round: false,
        corner: 13.0,
        hung: 4.0,
        plate: ["#141c1df0", "#566c6cf0"],
        wall: ["#192024", "#0b0e10", "#8fc4c41a"],
    },
    Faction {
        name: "cybran",
        light: [224, 46, 40],
        white: [255, 128, 84],
        glow: [214, 24, 20],
        round: false,
        corner: 13.0,
        hung: 0.0,
        plate: ["#260e0af0", "#74342af0"],
        wall: ["#1f1517", "#0c0809", "#ff583c18"],
    },
    Faction {
        name: "aeon",
        light: [120, 196, 74],
        white: [206, 250, 120],
        glow: [84, 176, 40],
        round: true,
        corner: 9.0,
        hung: 4.0,
        plate: ["#121e12f0", "#4a6c42f0"],
        wall: ["#161e17", "#090d09", "#8fe05818"],
    },
    Faction {
        name: "seraphim",
        light: [236, 222, 158],
        white: [255, 250, 214],
        glow: [206, 176, 84],
        round: true,
        corner: 7.0,
        hung: 0.0,
        plate: ["#221d10f0", "#75643af0"],
        wall: ["#1f1b13", "#0d0b07", "#f0d06818"],
    },
];

/// A made sheet: its picture, a PNG, and its table.
pub struct Sheet {
    pub picture: Vec<u8>,
    pub table: String,
}

type Point = [f32; 2];
type Rgb = [f32; 3];

fn rgb(c: [u8; 3]) -> Rgb {
    c.map(|v| f32::from(v) / 255.0)
}

/// A picture being painted: its texels' colours and cover, 0 to 1, the colours carried by the cover (premultiplied).
#[derive(Clone)]
struct Layer {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Layer {
    /// Clear, `w` by `h` points.
    fn new(w: f32, h: f32) -> Layer {
        let [w, h] = [w, h].map(|v| (v * SCALE as f32).round() as usize);
        Layer { w, h, px: vec![[0.0; 4]; w * h] }
    }

    /// The middle of the texel `i`, in points.
    fn at(&self, i: usize) -> Point {
        [(i % self.w) as f32, (i / self.w) as f32].map(|v| (v + 0.5) / SCALE as f32)
    }

    /// `colour` laid over it, as far as `cover` says of each texel (its place in the picture and its middle).
    fn over(&mut self, colour: Rgb, cover: impl Fn(usize, Point) -> f32) {
        self.over_by(|_| colour, cover);
    }

    /// Likewise, the colour each place's own.
    fn over_by(&mut self, colour: impl Fn(Point) -> Rgb, cover: impl Fn(usize, Point) -> f32) {
        for i in 0..self.px.len() {
            let at = self.at(i);
            let cover = cover(i, at).clamp(0.0, 1.0);
            if cover > 0.0 {
                let c = colour(at);
                let p = &mut self.px[i];
                for n in 0..3 {
                    p[n] = c[n] * cover + p[n] * (1.0 - cover);
                }
                p[3] = cover + p[3] * (1.0 - cover);
            }
        }
    }

    /// Light of `colour` added to it, and to whatever will be behind it: of its `strength`, `held` covers that.
    fn light(&mut self, colour: Rgb, held: f32, strength: impl Fn(usize, Point) -> f32) {
        for i in 0..self.px.len() {
            let s = strength(i, self.at(i)).clamp(0.0, 1.0);
            let p = &mut self.px[i];
            for n in 0..3 {
                p[n] = 1.0 - (1.0 - p[n]) * (1.0 - colour[n] * s);
            }
            let cover = s * held + p[3] * (1.0 - s * held);
            p[3] = p[3].max(cover.clamp(0.0, 1.0));
        }
    }

    /// How far each texel is from the outline through `points`: less than nothing inside it.
    fn distance(&self, points: &[Point]) -> Vec<f32> {
        (0..self.px.len()).into_par_iter().map(|i| distance(self.at(i), points)).collect()
    }

    /// Another picture laid over it, that one's top left at `at` (points).
    fn put(&mut self, other: &Layer, at: Point) {
        let [x0, y0] = at.map(|v| (v * SCALE as f32).round() as i64);
        for y in 0..other.h as i64 {
            for x in 0..other.w as i64 {
                let (to_x, to_y) = (x + x0, y + y0);
                if to_x < 0 || to_y < 0 || to_x >= self.w as i64 || to_y >= self.h as i64 {
                    continue;
                }
                let from = other.px[(y * other.w as i64 + x) as usize];
                let to = &mut self.px[(to_y * self.w as i64 + to_x) as usize];
                for n in 0..4 {
                    to[n] = from[n] + to[n] * (1.0 - from[3]);
                }
            }
        }
    }
}

/// How far `p` is from the line between `a` and `b`.
fn to_line(p: Point, a: Point, b: Point) -> f32 {
    let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-9)).clamp(0.0, 1.0);
    (w[0] - e[0] * t).hypot(w[1] - e[1] * t)
}

/// How far `p` is from the closed outline through `points`: less than nothing inside it.
fn distance(p: Point, points: &[Point]) -> f32 {
    let (mut far, mut inside) = (f32::MAX, false);
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        far = far.min(to_line(p, a, b));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    if inside { -far } else { far }
}

/// How much of a texel a shape covers, `d` from its edge: the edge a texel soft.
fn fill(d: f32) -> f32 {
    (0.5 - d * SCALE as f32).clamp(0.0, 1.0)
}

/// Likewise a line along its edge, `half` to either side.
fn line(d: f32, half: f32) -> f32 {
    (0.5 + (half - d.abs()) * SCALE as f32).clamp(0.0, 1.0)
}

/// `points` (a rising `x` and what holds there) at `x`, straight between them.
fn between(points: &[Point], x: f32) -> f32 {
    let after = points.iter().position(|p| p[0] >= x);
    match after {
        None => points[points.len() - 1][1],
        Some(0) => points[0][1],
        Some(i) => {
            let ([x0, a], [x1, b]) = (points[i - 1], points[i]);
            a + (b - a) * (x - x0) / (x1 - x0)
        }
    }
}

/// The steps a round corner is drawn in.
const STEPS: usize = 6;

/// A box's outline, its corners cut off by `cut`, or round.
fn cornered([x0, y0, x1, y1]: [f32; 4], cut: f32, round: bool) -> Vec<Point> {
    let mut out = Vec::with_capacity(4 * STEPS);
    for (x, y, across, down, back) in [(x0, y0, 1.0, 1.0, false), (x1, y0, -1.0, 1.0, true), (x1, y1, -1.0, -1.0, false), (x0, y1, 1.0, -1.0, true)] {
        // (From the upright side to the level one, or back.)
        let mut corner: Vec<Point> = if round {
            (0..STEPS)
                .map(|i| {
                    let (sin, cos) = (std::f32::consts::FRAC_PI_2 * i as f32 / (STEPS - 1) as f32).sin_cos();
                    [x + across * cut * (1.0 - cos), y + down * cut * (1.0 - sin)]
                })
                .collect()
        } else {
            vec![[x, y + down * cut], [x + across * cut, y]]
        };
        if back {
            corner.reverse();
        }
        out.extend(corner);
    }
    out
}

/// An outline `w` by `h` from the points of its upper left quarter, up its left side and along its top.
fn mirrored(quarter: &[Point], w: f32, h: f32) -> Vec<Point> {
    let mut top = quarter.to_vec();
    top.extend(quarter.iter().rev().map(|p| [w - p[0], p[1]]));
    let foot: Vec<Point> = top.iter().rev().map(|p| [p[0], h - p[1]]).collect();
    top.extend(foot);
    top
}

/// `points` moved by `by` both ways: a part's body stands that far in from its cell's top left.
fn inset(points: Vec<Point>, by: f32) -> Vec<Point> {
    points.into_iter().map(|p| p.map(|v| v + by)).collect()
}

/// A picture of the game's, its colours carried by its cover.
fn art(files: &Files, path: &str) -> Result<Layer> {
    let bytes = files.read(path)?.ok_or_else(|| Error::Missing(path.into()))?;
    let image = dds::decode(&bytes, 0)?;
    if image.width == 0 || image.height == 0 || image.width > 512 || image.height > 512 {
        return Err(Error::Format(format!("{path}: {} by {} pixels", image.width, image.height)));
    }
    let px = image.rgba.iter().map(|t| {
        let [r, g, b, a] = t.map(|v| f32::from(v) / 255.0);
        [r * a, g * a, b * a, a]
    });
    Ok(Layer { w: image.width as usize, h: image.height as usize, px: px.collect() })
}

/// What is painted over black glass of `glass` cover, by itself.
fn lifted(mut art: Layer, glass: f32) -> Layer {
    for p in &mut art.px {
        let own = if p[3] >= glass - 0.004 && glass < 1.0 { (p[3] - glass) / (1.0 - glass) } else { p[3] };
        p[3] = own.clamp(0.0, 1.0).max(p[0]).max(p[1]).max(p[2]);
    }
    art
}

/// A picture enlarged to the sheet's texels along the edges in it: each weighs the sixteen round it by a window turned
/// along the edge there, the longer drawn out the straighter that is, and keeps between its nearest four, so that nothing
/// rings.
fn grown(art: &Layer) -> Layer {
    const PAD: usize = 3;
    let (w, h) = (art.w + 2 * PAD, art.h + 2 * PAD);
    let texel = |x: usize, y: usize| art.px[y.saturating_sub(PAD).min(art.h - 1) * art.w + x.saturating_sub(PAD).min(art.w - 1)];
    let q: Vec<[f32; 4]> = (0..w * h).map(|i| texel(i % w, i / w)).collect();
    let lum: Vec<f32> = q.iter().map(|p| p[0] * 0.3 + p[1] * 0.5 + p[2] * 0.2 + p[3] * 0.5).collect();
    // How the light changes at each texel, a little blurred: across, down, and both together.
    let slope = |at: usize, side: usize, get: &dyn Fn(usize) -> f32| if at == 0 { get(1) - get(0) } else if at == side - 1 { get(at) - get(at - 1) } else { (get(at + 1) - get(at - 1)) / 2.0 };
    let turns: Vec<Rgb> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (across, down) = (slope(x, w, &|x| lum[y * w + x]), slope(y, h, &|y| lum[y * w + x]));
            [across * across, down * down, across * down]
        })
        .collect();
    let blurred: Vec<Rgb> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let mut out = [0.0; 3];
            for (dy, dx, share) in [(0, 0, 1.0), (0, 1, 2.0), (0, 2, 1.0), (1, 0, 2.0), (1, 1, 4.0), (1, 2, 2.0), (2, 0, 1.0), (2, 1, 2.0), (2, 2, 1.0)] {
                let from = turns[(y + dy).saturating_sub(1).min(h - 1) * w + (x + dx).saturating_sub(1).min(w - 1)];
                for n in 0..3 {
                    out[n] += from[n] * share / 16.0;
                }
            }
            out
        })
        .collect();
    let [out_w, out_h] = [art.w, art.h].map(|v| (v as f32 * GROWN).round() as usize);
    let px = (0..out_w * out_h).into_par_iter().map(|i| {
        let place = |v: usize| {
            let v = (v as f32 + 0.5) / GROWN - 0.5 + PAD as f32;
            (v.floor() as usize, v - v.floor())
        };
        let ((x, fx), (y, fy)) = (place(i % out_w), place(i / out_w));
        let near = [y * w + x, y * w + x + 1, (y + 1) * w + x, (y + 1) * w + x + 1];
        let shares = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
        let turn = |n: usize| (0..4).map(|k| blurred[near[k]][n] * shares[k]).sum::<f32>();
        let (xx, yy, xy) = (turn(0), turn(1), turn(2));
        let (sin, cos) = (0.5 * (2.0 * xy).atan2(xx - yy)).sin_cos();
        let sure = ((xx - yy).powi(2) + 4.0 * xy * xy).sqrt() / (xx + yy + 1e-6) * ((xx + yy) * 400.0).clamp(0.0, 1.0);
        let (narrow, long) = (1.0 + 0.25 * sure, 1.0 - 0.55 * sure);
        let (mut sum, mut total) = ([0.0f32; 4], 0.0f32);
        for j in 0..4 {
            for k in 0..4 {
                let (dx, dy) = (k as f32 - 1.0 - fx, j as f32 - 1.0 - fy);
                let (u, v) = ((dx * cos + dy * sin) * narrow, (dy * cos - dx * sin) * long);
                // (A window like Lanczos' of two texels, without its sines.)
                let r2 = (u * u + v * v).clamp(0.0, 4.0);
                let share = (25.0 / 16.0 * (0.4 * r2 - 1.0).powi(2) - 9.0 / 16.0) * (0.25 * r2 - 1.0).powi(2);
                let from = q[(y + j - 1) * w + x + k - 1];
                for n in 0..4 {
                    sum[n] += from[n] * share;
                }
                total += share;
            }
        }
        let total = if total.abs() < 1e-6 { 1.0 } else { total };
        let mut p = [0.0; 4];
        for n in 0..4 {
            let of = near.map(|at| q[at][n]);
            p[n] = (sum[n] / total).clamp(of.iter().copied().fold(f32::MAX, f32::min), of.iter().copied().fold(f32::MIN, f32::max));
        }
        [p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]]
    });
    Layer { w: out_w, h: out_h, px: px.collect() }
}

/// A part: its name in the table, its picture, its size and where in it its anchor is, in points.
struct Part {
    name: &'static str,
    layer: Layer,
    size: Point,
    anchor: Point,
}

/// A faction's brushes: its light.
struct Brush {
    light: Rgb,
    white: Rgb,
    glow: Rgb,
    round: bool,
}

/// The side of a button's glass from its ends, and from its rails.
const GLASS: [f32; 2] = [15.0, 8.0];
/// How far a small glass's corners are cut off.
const CUT: f32 = 3.4;

impl Brush {
    /// A beam of light along where `d` is 0: its core `half` to either side, the soft edge round that, and the glow,
    /// `wide`.
    fn beam(&self, l: &mut Layer, half: f32, strength: f32, wide: f32, d: impl Fn(Point) -> f32) {
        let d = |p| d(p).abs();
        l.light(self.glow, 0.45, |_, p| 0.5 * strength * (-d(p) / wide).exp());
        l.light(self.light, 0.8, |_, p| 0.62 * strength * (-(d(p) - half).max(0.0) / 0.8).exp());
        l.over(self.light, |_, p| line(d(p), half) * strength);
        l.over(self.white, |_, p| line(d(p), half * 0.45) * 0.55 * strength);
    }

    /// A thin line of light along where `d` is 0, a breath of glow round it.
    fn thin(&self, l: &mut Layer, half: f32, strength: f32, d: impl Fn(usize) -> f32) {
        l.light(self.light, 0.6, |i, _| 0.3 * strength * (-d(i).abs() / 1.1).exp());
        l.over(self.light, |i, _| line(d(i), half) * 0.95 * strength);
    }

    /// What lies between an outline and the one inside it: thin light, more of it near either line.
    fn frame(&self, l: &mut Layer, outer: &[f32], inner: impl Fn(usize) -> f32, cover: f32) {
        l.over(self.light, |i, _| {
            let (from_out, from_in) = ((-outer[i]).max(0.0), inner(i).max(0.0));
            let light = cover + 0.46 * (-(from_out / 1.5).powf(1.3)).exp() + 0.34 * (-(from_in / 1.6).powf(1.3)).exp();
            light.min(0.86) * fill(outer[i].max(-inner(i)))
        });
    }

    /// A dark block of machinery, a hair of light round it (`lit`).
    fn block(&self, l: &mut Layer, points: &[Point], lit: f32) {
        let d = l.distance(points);
        let (top, foot) = points.iter().fold((f32::MAX, f32::MIN), |(top, foot), p| (top.min(p[1]), foot.max(p[1])));
        let (above, below) = (rgb([44, 50, 54]), rgb([12, 14, 16]));
        l.over_by(
            |p| {
                let t = ((p[1] - top) / (foot - top)).clamp(0.0, 1.0);
                [0, 1, 2].map(|n| above[n] * (1.0 - t) + below[n] * t)
            },
            |i, _| fill(d[i]),
        );
        l.over(self.light, |i, _| line(d[i] + 0.3, 0.22) * lit);
    }

    /// A slit of light in a block.
    fn slit(&self, l: &mut Layer, points: &[Point], strength: f32) {
        let d = l.distance(points);
        l.light(self.glow, 0.3, |i, _| 0.8 * strength * (-d[i].max(0.0) / 1.3).exp());
        l.over(self.white, |i, _| fill(d[i]) * strength);
    }

    /// A spike of light, `long`, from `at` the way `[across, down]` points.
    fn spike(&self, l: &mut Layer, at: Point, [across, down]: Point, long: f32) {
        // (How much of it is left as far along as a texel is, and how far that is from its middle.)
        let of = |p: Point| {
            let (dx, dy) = (p[0] - at[0], p[1] - at[1]);
            let along = (dx * across + dy * down) / long;
            (if along > 0.0 && along < 1.0 { 1.0 - along } else { 0.0 }, (dx * down - dy * across).abs())
        };
        l.light(self.glow, 0.4, |_, p| {
            let (left, off) = of(p);
            0.8 * left * (-off / 2.2).exp()
        });
        l.over(self.white, |_, p| {
            let (left, off) = of(p);
            if left > 0.0 { (left * 1.7 - off) * SCALE as f32 * 0.5 + 0.5 } else { 0.0 }
        });
    }

    fn cornered(&self, sides: [f32; 4], cut: f32) -> Vec<Point> {
        cornered(sides, cut, self.round)
    }

    /// The parts drawn by rule, in the order they are laid out.
    fn drawn(&self) -> Vec<Part> {
        let part = |name, size: Point, anchor, paint: &dyn Fn(&mut Layer)| {
            let mut layer = Layer::new(size[0], size[1]);
            paint(&mut layer);
            Part { name, layer, size, anchor }
        };
        let block = |at: Point, w: f32, h: f32, cut: f32| self.cornered([at[0] - w / 2.0, at[1] - h / 2.0, at[0] + w / 2.0, at[1] + h / 2.0], cut);
        let mut out = vec![
            // Conduits, bars and rods: beams.
            part("pipe_h", [220.0, 26.0], [0.0, 8.0], &|l| self.beam(l, 0.62, 1.0, 1.7, |p| p[1] - 8.0)),
            part("pipe_v", [26.0, 220.0], [8.0, 0.0], &|l| self.beam(l, 0.62, 1.0, 1.7, |p| p[0] - 8.0)),
            part("bar_h", [180.0, 23.0], [0.0, 7.0], &|l| self.beam(l, 0.34, 0.62, 1.3, |p| p[1] - 7.0)),
            part("bar_v", [22.0, 180.0], [7.0, 0.0], &|l| self.beam(l, 0.34, 0.62, 1.3, |p| p[0] - 7.0)),
            part("rod_h", [120.0, 21.0], [0.0, 6.0], &|l| self.beam(l, 0.3, 0.5, 1.1, |p| p[1] - 6.0)),
            // The fittings on them: blocks of machinery, some with a slit of light.
            part("sleeve_h", [27.0, 28.0], [8.0, 8.0], &|l| self.block(l, &block([8.0, 8.0], 9.0, 11.0, 1.6), 0.6)),
            part("sleeve_v", [27.0, 29.0], [8.0, 8.0], &|l| self.block(l, &block([8.0, 8.0], 11.0, 9.0, 1.6), 0.6)),
            part("collar_h", [23.0, 24.0], [7.0, 7.0], &|l| self.block(l, &block([7.0, 7.0], 5.0, 7.0, 1.6), 0.6)),
            part("collar_v", [23.0, 25.0], [7.0, 7.0], &|l| self.block(l, &block([7.0, 7.0], 7.0, 5.0, 1.6), 0.6)),
            part("node", [30.0, 31.0], [9.0, 9.0], &|l| {
                self.block(l, &block([9.0, 9.0], 13.0, 13.0, 3.6), 0.6);
                self.slit(l, &block([9.0, 9.0], 4.0, 4.0, 1.2), 0.9);
            }),
            part("keeper", [24.0, 26.0], [9.0, 10.0], &|l| {
                self.block(l, &block([9.0, 10.0], 7.6, 17.0, 2.4), 0.6);
                self.slit(l, &cornered([8.4, 5.0, 9.6, 15.0], 0.0, false), 0.9);
            }),
            part("bolt", [20.0, 20.0], [9.0, 9.0], &|l| self.block(l, &block([9.0, 9.0], 6.0, 6.0, 1.8), 0.4)),
            part("socket", [38.0, 38.0], [16.0, 16.0], &|l| {
                self.block(l, &block([16.0, 16.0], 29.0, 29.0, 8.0), 0.6);
                let hole = l.distance(&block([16.0, 16.0], 21.0, 21.0, 6.0));
                l.over(rgb([5, 7, 8]), |i, _| fill(hole[i]));
                l.over(self.light, |i, _| line(hole[i], 0.2) * 0.45);
            }),
            // What stands out of a frame's side, and what hangs from its foot.
            part("ring_r", [48.0, 40.0], [4.0, 13.0], &|l| self.spike(l, [4.0, 13.0], [1.0, 0.0], 26.0)),
            part("ring_l", [44.0, 40.0], [36.0, 13.0], &|l| self.spike(l, [36.0, 13.0], [-1.0, 0.0], 26.0)),
            part("ring_d", [36.0, 72.0], [12.0, 4.0], &|l| {
                self.beam(l, 0.3, 0.7, 1.1, |p| (p[0] - 12.0).hypot((6.0 - p[1]).max(p[1] - 21.0).max(0.0)));
                self.block(l, &self.cornered([9.0, 3.4, 15.0, 8.4], 1.4), 0.6);
                let bead = l.distance(&self.cornered([9.3, 20.6, 14.7, 26.0], 1.8));
                l.over(rgb([8, 11, 12]), |i, _| fill(bead[i]));
                self.thin(l, 0.34, 0.95, |i| bead[i] + 0.4);
                self.slit(l, &self.cornered([11.2, 22.5, 12.8, 24.1], 0.4), 0.95);
            }),
        ];
        // Grips.
        for (name, size, anchor, sides) in [("grip_v", [34.0, 98.0], [12.0, 6.0], [6.5, 6.0, 17.5, 78.0]), ("grip_h", [98.0, 34.0], [6.0, 12.0], [6.0, 6.5, 78.0, 17.5])] {
            out.push(part(name, size, anchor, &|l| {
                let d = l.distance(&self.cornered(sides, 3.0));
                l.over(rgb([10, 14, 15]), |i, _| fill(d[i]) * 0.75);
                self.frame(l, &d, |_| 99.0, 0.42);
                self.thin(l, 0.3, 1.0, |i| d[i] + 0.4);
            }));
        }
        out.push(part("button", [202.0, 72.0], [6.0, 6.0], &|l| self.button(l)));
        // A small control: a frame, the glass in it shaded at its edges.
        out.push(part("slim", [112.0, 74.0], [6.0, 6.0], &|l| {
            let (w, h) = (92.0, 52.0);
            let outer = l.distance(&inset(self.cornered([0.7, 0.7, w - 0.7, h - 0.7], 3.6), 6.0));
            let inner = l.distance(&inset(self.cornered([4.2, 4.2, w - 4.2, h - 4.2], 2.2), 6.0));
            self.frame(l, &outer, |i| inner[i], 0.24);
            l.over([0.0; 3], |i, _| (1.0 + inner[i] / 1.8).clamp(0.0, 1.0).powf(1.6) * fill(inner[i]) * 0.42);
            self.thin(l, 0.32, 0.86, |i| outer[i] + 0.3);
            self.thin(l, 0.2, 0.42, |i| inner[i] - 0.25);
        }));
        // A plate (an order, a switch): its edge alone, its glass being the table's: a thin line of light, brightest at its
        // foot, and a breath of it inwards.
        out.push(part("order", [340.0, 72.0], [6.0, 6.0], &|l| {
            let (w, h) = (320.0, 56.0);
            let d = l.distance(&inset(self.cornered([0.5, 0.5, w - 0.5, h - 0.5], CUT), 6.0));
            let edge = |p: Point| 0.5 + 0.42 * ((p[1] - 6.0 - (h - 8.0)) / 8.0).clamp(0.0, 1.0) - 0.12 * (1.0 - (p[1] - 6.0) / 6.0).clamp(0.0, 1.0);
            l.light(self.light, 0.5, |i, p| 0.34 * edge(p) * (d[i].min(0.0) / 1.3).exp() * fill(d[i] - 0.4));
            l.over(self.light, |i, p| line(d[i] + 0.25, 0.3) * edge(p));
        }));
        out
    }

    /// A button: a frame of light that swells at its ends, the glass in it, and a bow round either end.
    fn button(&self, l: &mut Layer) {
        let (w, h, [ends, rails]) = (180.0, 48.0, GLASS);
        let outer = l.distance(&inset(mirrored(&[[5.2, 7.2], [6.4, 4.0], [17.5, 1.0], [50.0, 1.0], [52.6, 3.8]], w, h), 6.0));
        let inner = l.distance(&inset(self.cornered([ends - 1.6, rails - 1.6, w - ends + 1.6, h - rails + 1.6], 4.2), 6.0));
        let glass = l.distance(&inset(self.cornered([ends, rails, w - ends, h - rails], CUT), 6.0));
        self.frame(l, &outer, |i| inner[i], 0.27);
        // The dark joint round the glass, and the shade it stands in.
        l.over(rgb([4, 7, 8]), |i, _| fill(inner[i].max(-glass[i])) * 0.62);
        l.over([0.0; 3], |i, _| (1.0 + glass[i] / 2.2).clamp(0.0, 1.0).powf(1.6) * fill(glass[i]) * 0.5);
        // The light it catches along its upper edge, gone within four points; a breath of it at its foot.
        l.over(self.white.map(|v| v * 0.92), |i, p| {
            let (down, up) = (p[1] - 6.0 - rails, h - rails - (p[1] - 6.0));
            let light = between(&[[0.0, 0.1], [0.5, 0.24], [1.2, 0.2], [2.0, 0.12], [3.0, 0.05], [4.6, 0.0]], down) + between(&[[0.0, 0.1], [0.6, 0.07], [3.5, 0.0]], up);
            light * fill(glass[i] + 0.3)
        });
        self.thin(l, 0.38, 1.0, |i| outer[i] + 0.3);
        self.thin(l, 0.3, 0.72, |i| inner[i] - 0.2);
        let bow = [[4.3, 0.6], [1.5, 4.6 * 0.62], [0.9, 4.6]];
        for left in [true, false] {
            let side = |p: Point| [if left { p[0] } else { w - p[0] } + 6.0, p[1] + 6.0];
            let mut points: Vec<Point> = bow.iter().map(|&p| side(p)).collect();
            points.extend(bow.iter().rev().map(|p| side([p[0], h - p[1]])));
            let half = 0.55;
            let d = |p: Point| points.windows(2).map(|ab| to_line(p, ab[0], ab[1])).fold(f32::MAX, f32::min);
            l.light(self.glow, 0.4, |_, p| 0.62 * (-(d(p) - half).max(0.0)).exp());
            l.over(self.white, |_, p| (0.5 + (half - d(p)) * SCALE as f32).clamp(0.0, 1.0) * 0.92);
        }
    }
}

/// How far a corner's part goes from its anchor out of the frame, and along its sides.
const NEAR: f32 = 12.0;
const FAR: f32 = 34.0;

/// The four corners of a frame: the copy's clamps where its beams meet, and the light leaving them.
fn corners(files: &Files, faction: &Faction, brush: &Brush) -> Result<Vec<Part>> {
    let piece = |name: &str| art(files, &faction.piece(name));
    // (The glass they are painted on, as the border's middle has it.)
    let middle = piece("m")?;
    let glass = middle.px[(2 % middle.h) * middle.w + 1 % middle.w][3];
    // (The beams' middle in the corner pieces, in the game's pixels from their outer sides.)
    const BEAM: f32 = 9.5;
    [("corner_tl", "ul", true, true), ("corner_tr", "ur", false, true), ("corner_bl", "ll", true, false), ("corner_br", "lr", false, false)]
        .into_par_iter()
        .map(|(name, clamp, left, top)| {
            let anchor = [if left { NEAR } else { FAR }, if top { NEAR } else { FAR }];
            let mut l = Layer::new(NEAR + FAR, NEAR + FAR);
            let (clamp, upright) = (piece(clamp)?, piece(&format!("vert_{clamp}"))?);
            // The beams, from where the clamp's own light is to the part's edge.
            for level in [true, false] {
                let (along, off) = if level { (0, 1) } else { (1, 0) };
                let mut beam = Layer::new(NEAR + FAR, NEAR + FAR);
                brush.beam(&mut beam, 0.62, 1.0, 1.7, |p| p[off] - anchor[off]);
                for i in 0..beam.px.len() {
                    let from = beam.at(i)[along] - anchor[along];
                    let t = ((from.abs() - 17.0) / 5.0).clamp(0.0, 1.0);
                    let there = if (from > 0.0) == [left, top][along] { t * t * (3.0 - 2.0 * t) } else { 0.0 };
                    beam.px[i] = beam.px[i].map(|v| v * there);
                }
                l.put(&beam, [0.0; 2]);
            }
            // (The upright piece goes on from the corner's, under it or over it, its beam in line with that one's.)
            let (w, h) = (clamp.w as f32, clamp.h as f32);
            let crossing = [if left { BEAM } else { w - BEAM }, if top { BEAM } else { h - BEAM }];
            let hung = [if left { faction.hung } else { w - faction.hung - upright.w as f32 }, if top { h } else { -(upright.h as f32) }];
            let at = |piece: Point| [0, 1].map(|n| anchor[n] + (piece[n] - crossing[n]) / 1.5);
            l.put(&grown(&lifted(upright, glass)), at(hung));
            l.put(&grown(&lifted(clamp, glass)), at([0.0; 2]));
            Ok(Part { name, layer: l, size: [NEAR + FAR; 2], anchor })
        })
        .collect()
}

/// The colours behind a button's glass, at its middle and towards its edges, by the faction's light: at rest, under the
/// pointer, pressed; chosen; written into; and what cannot be undone.
fn lights(faction: &Faction) -> [(&'static str, [Rgb; 2]); 6] {
    let of = |c: [u8; 3]| c.map(f32::from);
    let (light, white) = (of(faction.light), of(faction.white));
    let tone = |k: f32, to_white: f32| [0, 1, 2].map(|n| (light[n] * (1.0 - to_white) + white[n] * to_white) * k);
    let dark = |k: f32, light: f32| {
        let tone = tone(light, 0.0);
        [0, 1, 2].map(|n| [22.0, 27.0, 28.0][n] * k + tone[n])
    };
    [
        ("rest", [dark(0.9, 0.055), dark(0.35, 0.03)]),
        ("hot", [tone(0.93, 0.55), tone(0.74, 0.35)]),
        ("down", [tone(1.05, 1.0), tone(0.95, 0.8)]),
        ("chosen", [tone(0.42, 0.0), tone(0.17, 0.0)]),
        ("field", [dark(0.5, 0.02), dark(0.3, 0.01)]),
        ("danger", [of([226, 78, 56]), of([128, 22, 16])]),
    ]
}

/// The steelwork in `faction`'s look, its clamps from `files`.
pub fn sheet(files: &Files, faction: &Faction) -> Result<Sheet> {
    let brush = Brush { light: rgb(faction.light), white: rgb(faction.white), glow: rgb(faction.glow), round: faction.round };
    let mut parts = corners(files, faction, &brush)?;
    parts.extend(brush.drawn());
    // The parts laid out in shelves, the highest first, a point left free round each.
    parts.sort_by_key(|part| std::cmp::Reverse(part.layer.h));
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    let mut places = Vec::with_capacity(parts.len());
    for part in &parts {
        let [w, h] = part.size.map(|v| v.ceil() as usize + 2);
        if x + w > WIDE {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        places.push([x + 1, y + 1]);
        (x, shelf) = (x + w, shelf.max(h));
    }
    let (w, h) = (WIDE * SCALE, (y + shelf) * SCALE);
    let mut texels = vec![0u8; w * h * 4];
    for (part, at) in parts.iter().zip(&places) {
        for (i, p) in part.layer.px.iter().enumerate().filter(|(_, p)| p[3] > 0.0) {
            let to = ((at[1] * SCALE + i / part.layer.w) * w + at[0] * SCALE + i % part.layer.w) * 4;
            // (A PNG's colours are by themselves, not carried by the cover.)
            let straight = [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]];
            texels[to..to + 4].copy_from_slice(&straight.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
    }
    let [pane, plate] = [["#262d30e0", "#13171aea"], faction.plate];
    let mut table = format!(
        "# Forged Alliance's look for TA Reborn's steelwork, made from the player's own copy of the game: where each part is\n\
         # in the picture beside this file, and how they are hung (docs/SUPCOM_MENUS.md, \"The steelwork\").\n\
         scale {SCALE}\nshade 0\n{} {}\nrail 60\nkeepers 999\nglass {} {}\ncut {CUT}\npane {} {}\nplate {} {}\nwall {} {} {} 16\n",
        if faction.round { "round" } else { "corner" },
        faction.corner,
        GLASS[0],
        GLASS[1],
        pane[0],
        pane[1],
        plate[0],
        plate[1],
        faction.wall[0],
        faction.wall[1],
        faction.wall[2],
    );
    let hex = |c: Rgb| {
        let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    for (name, [middle, edge]) in lights(faction) {
        table.push_str(&format!("{name} {} {}\n", hex(middle), hex(edge)));
    }
    let mut lines: Vec<String> = parts.iter().zip(&places).map(|(part, at)| format!("{} {} {} {} {} {} {}\n", part.name, at[0], at[1], part.size[0], part.size[1], part.anchor[0], part.anchor[1])).collect();
    lines.sort_unstable();
    table.extend(lines);
    Ok(Sheet { picture: crate::banner::png_of(w, 4, &texels), table })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of the game with the clamps of every faction: grey, over glass of six tenths' cover.
    fn copy(dir: &std::path::Path) -> Files {
        let picture = |w: u32, h: u32, alpha: u8| {
            let mut b = dds::header(w, h, 1, None);
            for _ in 0..w * h {
                b.extend_from_slice(&[120, 130, 140, alpha]);
            }
            b
        };
        let members: Vec<(String, Vec<u8>)> = FACTIONS.iter().flat_map(|faction| CLAMPS.iter().map(|name| (faction.piece(name), if *name == "m" { picture(4, 4, 153) } else { picture(20, 16, 255) }))).collect();
        let entries: Vec<(&str, &[u8], bool)> = members.iter().map(|(p, b)| (p.as_str(), b.as_slice(), true)).collect();
        let archive = dir.join("textures.scd");
        std::fs::write(&archive, crate::scd::tests::zip(&entries)).unwrap();
        Files::of(Vec::new(), vec![crate::scd::Scd::open(&archive).unwrap()])
    }

    /// Each faction's sheet is one the interface reads: every part there once, whole in the picture, none over another, and
    /// how it is hung. The same twice. Without its clamps there is none.
    #[test]
    fn every_factions_sheet_reads() {
        let dir = crate::tests::Temp::new("steelwork");
        let files = copy(&dir.0);
        for faction in &FACTIONS {
            let made = sheet(&files, faction).unwrap();
            ta_ui::steel::Make::read(&made.picture, &made.table).map(|_| ()).unwrap_or_else(|e| panic!("{}: {e}", faction.name));
            let cells: Vec<(&str, [usize; 4])> = made
                .table
                .lines()
                .filter_map(|line| {
                    let words: Vec<&str> = line.split_whitespace().collect();
                    let numbers: Vec<f32> = words.get(1..7)?.iter().filter_map(|word| word.parse().ok()).collect();
                    (words.len() == 7 && numbers.len() == 6).then(|| (words[0], [0, 1, 2, 3].map(|n| numbers[n] as usize)))
                })
                .collect();
            assert_eq!(cells.len(), 25, "{}", made.table);
            for (i, (name, [x, y, w, h])) in cells.iter().enumerate() {
                assert!(x + w < WIDE, "{name} beside the picture");
                for (other, [ox, oy, ow, oh]) in &cells[i + 1..] {
                    assert!(name != other, "{name} twice");
                    assert!(x + w < *ox || ox + ow < *x || y + h < *oy || oy + oh < *y, "{name} over {other}");
                }
            }
            assert!(made.table.contains(if faction.round { "\nround " } else { "\ncorner " }), "{}", made.table);
            let again = sheet(&files, faction).unwrap();
            assert!(again.picture == made.picture && again.table == made.table, "{}: the same twice", faction.name);
        }
        let empty = crate::tests::Temp::new("steelwork_empty");
        let none = empty.0.join("textures.scd");
        std::fs::write(&none, crate::scd::tests::zip(&[("a.txt", b"a", false)])).unwrap();
        assert!(matches!(sheet(&Files::of(Vec::new(), vec![crate::scd::Scd::open(&none).unwrap()]), &FACTIONS[0]), Err(Error::Missing(_))));
    }

    /// Distances to an outline: less than nothing inside it, more outside, the same to either side of an edge; a cut corner
    /// is farther in than a round one, that than a square one.
    #[test]
    fn distances_go_by_the_outline() {
        let sides = [10.0, 10.0, 50.0, 30.0];
        let square = cornered(sides, 0.0, false);
        assert!((distance([30.0, 20.0], &square) + 10.0).abs() < 1e-4);
        assert!((distance([30.0, 6.0], &square) - 4.0).abs() < 1e-4 && (distance([30.0, 14.0], &square) + 4.0).abs() < 1e-4);
        assert!((distance([7.0, 6.0], &square) - 5.0).abs() < 1e-4, "from its corner");
        let corner = [10.5, 10.5];
        let (cut, round) = (distance(corner, &cornered(sides, 6.0, false)), distance(corner, &cornered(sides, 6.0, true)));
        assert!(distance(corner, &square) < 0.0 && round > 0.0 && cut > round, "{cut} {round}");
        // (An outline from its quarter is the same turned either way.)
        let button = mirrored(&[[0.0, 8.0], [6.0, 0.0]], 40.0, 20.0);
        for p in [[3.0, 3.0], [12.0, 5.0], [1.0, 9.0]] {
            for q in [[40.0 - p[0], p[1]], [p[0], 20.0 - p[1]], [40.0 - p[0], 20.0 - p[1]]] {
                assert!((distance(p, &button) - distance(q, &button)).abs() < 1e-4, "{p:?} {q:?}");
            }
        }
    }

    /// What is painted over dark glass, by itself: the glass gone, a light as it was, never less cover than its brightest
    /// colour.
    #[test]
    fn a_clamp_comes_off_its_glass() {
        let art = Layer { w: 4, h: 1, px: vec![[0.0, 0.0, 0.0, 0.6], [0.5, 0.5, 0.5, 1.0], [0.1, 0.2, 0.3, 0.7], [0.0, 0.0, 0.0, 0.0]] };
        let off = lifted(art, 0.6);
        let cover: Vec<f32> = off.px.iter().map(|p| p[3]).collect();
        assert!(cover[0].abs() < 1e-5 && (cover[1] - 1.0).abs() < 1e-5 && (cover[2] - 0.3).abs() < 1e-5 && cover[3] == 0.0, "{cover:?}");
        assert_eq!(off.px[1][0], 0.5);
    }

    /// An enlarged picture: a plain one stays plain, and an edge goes from one side's colour to the other's and past neither.
    #[test]
    fn an_enlarged_clamp_does_not_ring() {
        let plain = grown(&Layer { w: 6, h: 3, px: vec![[0.2, 0.3, 0.4, 0.8]; 18] });
        assert_eq!((plain.w, plain.h), (16, 8));
        assert!(plain.px.iter().all(|p| [0.2, 0.3, 0.4, 0.8].iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-5)), "{:?}", plain.px[0]);
        let edge = grown(&Layer { w: 8, h: 8, px: (0..64).map(|i| if i % 8 + i / 8 < 8 { [0.9, 0.9, 0.9, 1.0] } else { [0.1, 0.1, 0.1, 1.0] }).collect() });
        assert!(edge.px.iter().all(|p| (0.1 - 1e-5..=0.9 + 1e-5).contains(&p[0])));
        for y in 0..edge.h {
            let row: Vec<f32> = (0..edge.w).map(|x| edge.px[y * edge.w + x][0]).collect();
            assert!(row.windows(2).all(|ab| ab[1] <= ab[0] + 1e-4), "row {y}: {row:?}");
        }
    }

    /// A beam is its faction's light: white at its core, its own light beside it, gone before the part's edge.
    #[test]
    fn a_beam_is_the_factions_light() {
        for faction in &FACTIONS {
            let brush = Brush { light: rgb(faction.light), white: rgb(faction.white), glow: rgb(faction.glow), round: faction.round };
            let parts = brush.drawn();
            let pipe = parts.iter().find(|part| part.name == "pipe_h").unwrap();
            let across = |y: f32| pipe.layer.px[(y * SCALE as f32) as usize * pipe.layer.w + 400];
            let (core, beside, edge) = (across(8.0), across(10.0), across(25.5));
            assert!(core[3] > 0.95 && beside[3] < core[3] && beside[3] > 0.05 && edge[3] < 0.01, "{}: {core:?} {beside:?} {edge:?}", faction.name);
            let brightest = |c: [f32; 3]| (0..3).max_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
            assert_eq!(brightest([beside[0], beside[1], beside[2]]), brightest(brush.light), "{}", faction.name);
        }
    }
}
