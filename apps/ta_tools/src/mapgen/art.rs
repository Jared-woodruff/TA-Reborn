//! The ground's art, painted as TA's artists made theirs: the land rendered in full detail under one sun, seen
//! from TA's camera, where the ground at height h shows `h / 2` pixels further up the picture than it lies
//! (`docs/FORMATS.md`, Coordinates), so the game's 3D terrain finds each colour where its ground is.
//!
//! Plain ground is a fine even grain and nothing else: each pixel one of a few colours, hardly related to the
//! next ([`Cover`]). All that is rich is in the hills: their surface raised in detail ([`relief`]), rock showing
//! wherever that surface is steep, what grows or lies holding on the ledges, everything lit by the sun of TA's own
//! paintings.
//!
//! What lies where is a matter of the few kinds of ground a world has ([`World::covers`]), each with a weight at
//! every cell ([`Lay`]); between two kinds the pixels take one or the other, more and more of the stronger one: a
//! ragged, speckled edge. The worlds: [`wild`], [`desert`], [`lava`], [`snow`], [`space`], [`earth`].

pub mod desert;
pub mod earth;
pub mod hull;
pub mod lava;
mod pieces;
pub mod relief;
pub mod share;
pub mod snow;
pub mod space;
pub mod square;
pub mod wild;
pub mod works;

use super::Laid;
use super::field::{self, Field};
use super::noise::{Cell, fbm, lerp, perlin, ring, ring_worley, ring2, smoothstep, turned, unit, value, worley};
use super::terrain::Land;

pub use relief::{Build, Crust};
use share::{Given, Meet, Plan, Shared};

/// A colour (sRGB, 0 to 1).
pub type Rgb = [f32; 3];

/// A colour as painters write it: 0 to 255.
pub const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// `c` scaled by `k`, each channel.
#[inline]
pub fn scale(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Between `a` and `b`, `t` of the way.
#[inline]
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// How far the clumps scattered between two kinds of ground reach (of the kinds' strengths).
const CLUMPS: f32 = 0.6;

/// The most kinds of ground a world has.
pub const KINDS: usize = 17;

/// A kind of ground: its grain, the colours its pixels take and the share of each (together 1), and how far its
/// brightness wanders over some six pixels (a share).
#[derive(Clone, Debug)]
pub struct Cover {
    pub grain: Vec<(Rgb, f32)>,
    pub mottle: f32,
    /// The kinds it turns into where it is broken, and next to rock; and which of the world's rocks stands in it.
    pub rough: usize,
    pub soil: usize,
    pub rock: usize,
    /// How much of its relief is ripples across the wind in place of tussocks and stones (0..1), and how much of the
    /// world's dents it has (0: smooth).
    pub ripples: f32,
    pub dents: f32,
    /// How broken it is even where the land lies level (0..2).
    pub heaped: f32,
    /// It ends where its cells end, not in a ragged edge.
    pub sharp: bool,
    pub more: More,
}

/// What is drawn on a kind of ground besides its grain.
#[derive(Clone, Copy, Debug)]
pub enum More {
    None,
    /// Not ground at all: the stars.
    Stars,
    /// Cracks of a colour of their own, some `wide` (of the noise they run in: 0.1 a fine line).
    Cracks { colour: Rgb, wide: f32 },
    /// The same between cells side by side: ground dried in polygons.
    Polygons { colour: Rgb, size: f32, wide: f32 },
    /// Fire in its clefts, where they lie deeper than this (pixels).
    Embers { colour: Rgb, hot: Rgb, deep: f32 },
}

impl Cover {
    pub fn new(grain: Vec<(Rgb, f32)>, mottle: f32) -> Cover {
        Cover { grain, mottle, rough: 0, soil: 0, rock: 0, ripples: 0.0, dents: 1.0, heaped: 0.0, sharp: false, more: More::None }
    }

    /// Turf: blades, the ground between them, lights and darks.
    pub fn turf(c: &[Rgb; 3]) -> Cover {
        Cover::new(vec![(c[0], 0.40), (c[1], 0.22), (scale(c[0], 1.17), 0.13), (scale(c[1], 0.72), 0.08), (c[2], 0.07), (scale(c[0], 0.78), 0.10)], 0.10)
    }

    /// Loose ground: earth, sand, ash.
    pub fn loose(c: &[Rgb; 3], mottle: f32) -> Cover {
        Cover::new(vec![(c[0], 0.46), (c[1], 0.22), (c[2], 0.14), (scale(c[0], 1.1), 0.10), (scale(c[1], 0.82), 0.08)], mottle)
    }

    /// Turning into kind `rough` where it is broken and `soil` next to rock, the world's rock `rock` in it.
    pub fn with(self, rough: usize, soil: usize, rock: usize) -> Cover {
        Cover { rough, soil, rock, ..self }
    }

    /// The colour of a pixel, `a` and `b` its two numbers (0..1).
    #[inline]
    fn pixel(&self, a: f32, b: f32) -> Rgb {
        let mut left = a;
        for &(c, share) in &self.grain {
            left -= share;
            if left < 0.0 {
                return scale(c, 0.93 + 0.14 * b);
            }
        }
        self.grain.last().map_or([0.5; 3], |g| g.0)
    }
}

/// A rock's colours, lit and level: the stone, a second stone it is blotched with, the darker layers in it, and
/// what fills its cracks; or, laid down in beds one on another, each bed's thickness (height units) and colour, from
/// the lowest up, over and over.
#[derive(Clone, Debug)]
pub struct Rock {
    pub stone: Rgb,
    pub blotch: Rgb,
    pub dark: Rgb,
    pub crack: Rgb,
    pub beds: Vec<(f32, Rgb)>,
}

/// A world's water (or what lies in its place).
#[derive(Clone, Debug)]
pub struct Water {
    /// Its colours by depth (height units under the surface), the first at the water's edge.
    pub stops: Vec<(f32, Rgb)>,
    /// How ragged the edges between its depths are (height units).
    pub ragged: f32,
    /// The short dashes slanting across its surface: their colour, and how strong (0..1).
    pub dash: (Rgb, f32),
    /// How dotted its bed looks in the shallows (0..1).
    pub dots: f32,
    /// Flecks of other colours all over it, and the share of each.
    pub flecks: Vec<(Rgb, f32)>,
}

/// A track worn by wheels: its colour, its ruts', and its half width (cells).
#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub path: Rgb,
    pub rut: Rgb,
    pub half: f32,
}

/// Everything a painter knows of a world.
#[derive(Clone, Debug)]
pub struct World {
    pub covers: Vec<Cover>,
    pub rocks: Vec<Rock>,
    pub build: Build,
    pub water: Water,
    /// The tint of its shade (1: none).
    pub shade: Rgb,
    pub track: Option<Track>,
    /// What is built there, in space.
    pub steel: Option<hull::Steel>,
    /// What its villages' squares are laid with.
    pub paving: Option<square::Paving>,
}

/// Where a pixel's noises are read: the ground's own place, and its place in its tile. A map's own tiles go by the
/// ground (`w` 0), shared ones by the tile: at their edges (`w` 1) by the pattern of the nearest corner, and from
/// there on (`s`) of the nearest side, which are those of the tiles they meet there.
#[derive(Clone, Copy)]
pub struct Place {
    pub x: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub w: f32,
    pub corner: u32,
    pub side: u32,
    pub s: f32,
    pub seed: u32,
}

impl Place {
    pub fn own(x: f32, z: f32, seed: u32) -> Place {
        Place { x, z, u: 0.0, v: 0.0, w: 0.0, corner: 0, side: 0, s: 0.0, seed }
    }

    /// Noise `f`, number `which`, at the tiles' edges.
    #[inline]
    fn edge(&self, which: u32, f: impl Fn(u32) -> f32) -> f32 {
        let which = which ^ 0x7ab1;
        if self.s <= 0.0 || self.corner == self.side {
            return f(which ^ self.corner);
        }
        let side = f(which ^ self.side);
        if self.s >= 1.0 { side } else { lerp(f(which ^ self.corner), side, self.s) }
    }

    /// Noise number `which`: gradient noise, about -1 to 1, its features some `size` pixels apart (up to 16).
    #[inline]
    pub fn noise(&self, size: f32, which: u32) -> f32 {
        let own = if self.w < 1.0 { perlin(self.x / size, self.z / size, self.seed ^ which) } else { 0.0 };
        if self.w <= 0.0 {
            return own;
        }
        let n = (32.0 / size).round();
        lerp(own, self.edge(which, |which| ring(self.u * n / 32.0, self.v * n / 32.0, n as i32, which)), self.w)
    }

    /// The same on a grid turned aslant (features some 5 to 14 pixels apart): under a low sun from the west those of
    /// `noise` stand in columns.
    #[inline]
    pub fn turned(&self, size: f32, which: u32) -> f32 {
        let n = (32.0 / (size * 2.236)).round().max(1.0);
        let own = if self.w < 1.0 { turned(self.x * n / 32.0, self.z * n / 32.0, None, self.seed ^ which) } else { 0.0 };
        if self.w <= 0.0 {
            return own;
        }
        lerp(own, self.edge(which, |which| turned(self.u * n / 32.0, self.v * n / 32.0, Some(n as i32), which)), self.w)
    }

    /// The same, drawn out from the north-west to the south-east: `across` waves over a tile the short way, `along`
    /// the long way.
    #[inline]
    pub fn slant(&self, across: i32, along: i32, which: u32) -> f32 {
        let (a, b) = (across as f32 / 32.0, along as f32 / 32.0);
        let own = if self.w < 1.0 { perlin((self.x - self.z) * a, (self.x + self.z) * b, self.seed ^ which) } else { 0.0 };
        if self.w <= 0.0 {
            return own;
        }
        // (Round the tile either way both run whole numbers of waves.)
        lerp(own, self.edge(which, |which| ring2((self.u - self.v) * a, (self.u + self.v) * b, (across, along), which)), self.w)
    }

    /// Cells some `size` pixels across: how near the nearest one's middle and how far from the edge between two of
    /// them (in cells), and a number of the cell's own.
    #[inline]
    pub fn cells(&self, size: f32, which: u32) -> (f32, f32, u32) {
        let of = |c: Cell| (c.f1, c.f2 - c.f1, c.id);
        let between = |a: (f32, f32, u32), b: (f32, f32, u32), t: f32| (lerp(a.0, b.0, t), lerp(a.1, b.1, t), if t > 0.5 { b.2 } else { a.2 });
        let own = || of(worley(self.x / size, self.z / size, self.seed ^ which, 0.9));
        if self.w <= 0.0 {
            return own();
        }
        let n = (32.0 / size).round();
        let ring = |edge: u32| of(ring_worley(self.u * n / 32.0, self.v * n / 32.0, n as i32, which ^ 0x7ab1 ^ edge, 0.9));
        let all = if self.s <= 0.0 || self.corner == self.side { ring(self.corner) } else { between(ring(self.corner), ring(self.side), self.s) };
        if self.w >= 1.0 { all } else { between(own(), all, self.w) }
    }
}

/// A map to be painted.
pub struct Art<'a> {
    pub land: &'a Land,
    pub laid: &'a Laid,
    pub world: &'a World,
    pub seed: u32,
    /// How strongly each kind of ground lies at each cell (0..1, a half where two are even).
    weights: Vec<Field>,
    /// How rough the land is at each cell (0 level, 1 crags), and how broken short of that (0 even, 1 tussocks, 2 with
    /// rock coming through).
    rough: Field,
    broken: Field,
    /// How much of its relief is ripples, and how much of the world's dents it has.
    ripples: Field,
    dents: Field,
    /// How much it is a place's own (0 even ground, 1 crags).
    need: Field,
    /// What was built there, in space.
    works: Option<works::Works<'a>>,
    /// Cells to the shore of a melt, less than nothing in it.
    shore: Option<Field>,
}

impl<'a> Art<'a> {
    pub fn new(laid: &'a Laid, painter: &'a Painter, seed: u32) -> Art<'a> {
        Art::of(laid, painter, seed, None)
    }

    /// The art of `laid`, all its ground of kind `only` where that is given, and nothing on it that its land does not
    /// have.
    pub fn of(laid: &'a Laid, painter: &'a Painter, seed: u32, only: Option<usize>) -> Art<'a> {
        use rayon::prelude::*;
        let (land, world) = (&laid.land, &painter.world);
        let (w, h) = (land.w, land.h);
        let lean = land.height.blurred(1).gradient().map(|v| v / 16.0);
        let wide = lean.blurred(1);
        let cavity = land.height.blurred(3);
        let country = land.height.blurred(6).blurred(6);
        let ice = if land.ice.iter().any(|&i| i) { field::distance(w, h, &land.ice.iter().map(|&i| !i).collect::<Vec<_>>()) } else { Field::new(w, h, 0.0) };
        let lies: Vec<[f32; KINDS]> = (0..w * h)
            .into_par_iter()
            .map(|i| {
                if let Some(only) = only {
                    return std::array::from_fn(|k| if k == only { 0.0 } else { -9.0 });
                }
                let (x, z) = ((i % w) as f32, (i / w) as f32);
                let mut k = (painter.lay)(&Lie {
                    land,
                    cell: i,
                    x: x * 16.0,
                    z: z * 16.0,
                    height: land.height.data[i],
                    over: land.height.data[i] - land.sea,
                    lean: wide.data[i],
                    hollow: cavity.data[i] - land.height.data[i],
                    stand: land.height.data[i] - country.data[i],
                    moist: land.moisture.data[i],
                    forest: laid.placed.forest.data[i],
                    shore: land.water_dist.data[i],
                    dune: land.dune_mask.data[i],
                    bed: land.bed.data[i],
                    hot: laid.hot.data[i],
                    ice: ice.data[i],
                    square: laid.placed.squares.iter().map(|&(sx, sz, r)| r - (x - sx).hypot(z - sz)).fold(f32::MIN, f32::max),
                    seed,
                });
                // (One kind goes over into the next in scattered clumps.)
                for (g, _) in world.covers.iter().enumerate().filter(|(_, c)| !c.sharp) {
                    k[g] += CLUMPS * (value(x / 2.3, z / 2.3, seed ^ (0x9e00 + g as u32)) - 0.5);
                }
                k
            })
            .collect();
        // The strongest of a cell's kinds stands over a half by how far it leads: a short edge, as the shared tiles'.
        let weights: Vec<Field> = (0..world.covers.len())
            .map(|g| {
                Field::from_fn(w, h, |x, z| {
                    let s = &lies[z * w + x];
                    let rival = s.iter().enumerate().filter(|&(k, _)| k != g).fold(f32::MIN, |a, (_, &v)| a.max(v));
                    (0.5 + (s[g] - rival) * 2.4).clamp(0.0, 1.0)
                })
            })
            .collect();
        let first = |i: usize| lies[i].iter().take(world.covers.len()).enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(k, _)| k);
        let ripples = Field::from_fn(w, h, |x, z| world.covers[first(z * w + x)].ripples).blurred(1);
        let heaped = Field::from_fn(w, h, |x, z| world.covers[first(z * w + x)].heaped).blurred(1);
        let firm = Field::from_fn(w, h, |x, z| world.covers[first(z * w + x)].dents);
        // (Low ground by the water is smooth, but for what is heaped there.)
        let dry = |x: usize, z: usize| smoothstep(1.0, 5.0, land.height.at(x, z) - land.sea + 3.0 * heaped.at(x, z)) * firm.at(x, z);
        // Broken ground lies in patches on the plains too, and in the midst of some of them the rock comes through.
        let patches = if only.is_some() { 0.0 } else { world.build.patches };
        let patch = Field::from_fn(w, h, |x, z| {
            if patches <= 0.0 {
                return 0.0;
            }
            let (fx, fz) = (x as f32, z as f32);
            let some = smoothstep(0.42, 0.60, fbm(fx / 60.0, fz / 60.0, seed ^ 0x44, 2) * 0.5 + 0.5 + (patches - 1.0) * 0.1);
            smoothstep(0.62, 0.80, fbm(fx / 11.0, fz / 11.0, seed ^ 0x43, 4) * 0.5 + 0.5 + (patches - 1.0) * 0.05) * some * dry(x, z) * (1.0 - ripples.at(x, z))
        });
        let rough = Field::from_fn(w, h, |x, z| {
            let v = wide.at(x, z).max(lean.at(x, z) * 0.85) + 0.10 * fbm(x as f32 / 9.0, z as f32 / 9.0, seed ^ 0x41, 3);
            // (A dune's slopes are sand, however steep.)
            let own = land.rough.get(z * w + x).copied().unwrap_or(0.0);
            (smoothstep(world.build.crags.0, world.build.crags.1, v) * (1.0 - smoothstep(0.05, 0.3, land.dune_mask.at(x, z)))).max(smoothstep(0.7, 1.0, patch.at(x, z)) * 0.6).max(own) * smoothstep(0.0, 0.5, firm.at(x, z))
        });
        let broken = Field::from_fn(w, h, |x, z| {
            let (fx, fz) = (x as f32, z as f32);
            let v = wide.at(x, z) + 0.09 * fbm(fx / 7.0, fz / 7.0, seed ^ 0x42, 3);
            let p = patch.at(x, z);
            // (The rock comes through in clusters, turf between them.)
            let stony = smoothstep(0.24, 0.48, v + 0.20 * fbm(fx / 5.0, fz / 5.0, seed ^ 0x45, 3)) * (1.0 - ripples.at(x, z));
            (smoothstep(0.07, 0.28, v) + stony).max(smoothstep(0.0, 0.4, p) + smoothstep(0.45, 0.8, p)).max(ripples.at(x, z)).max(heaped.at(x, z)) * dry(x, z)
        });
        let shore = (world.build.crust.is_some() && land.sea > 0.0).then(|| {
            let wet: Vec<bool> = land.height.data.iter().map(|&v| v < land.sea).collect();
            let (out, inn) = (field::distance(w, h, &wet), field::distance(w, h, &wet.iter().map(|v| !v).collect::<Vec<_>>()));
            Field::from_fn(w, h, |x, z| (out.at(x, z) - inn.at(x, z)).clamp(-12.0, 12.0)).blurred(1)
        });
        let need = Field::from_fn(w, h, |x, z| {
            let l = lean.at(x, z);
            let crag = rough.at(x, z).max(0.8 * smoothstep(0.1, 0.6, l) * ripples.at(x, z)).max(0.2 * smoothstep(1.2, 2.0, broken.at(x, z)) * (0.7 + 0.6 * smoothstep(0.1, 0.4, l)));
            // (Among crags the steeper ones, so that no two are as much in need: all over a map alike, then. But walls
            // the perspective camera shows as rock of its own.)
            crag * (0.7 + 0.3 * smoothstep(0.15, 1.0, l) * (1.0 - 0.5 * smoothstep(1.3, 2.6, l)))
        })
        .blurred(1);
        // (Torn crust above all.)
        let need = match &shore {
            Some(t) => Field::from_fn(w, h, |x, z| need.at(x, z).max(if t.at(x, z) > -1.0 { 1.2 * smoothstep(4.2, 1.6, t.at(x, z)) } else { 0.0 })),
            None => need,
        };
        let dents = Field::from_fn(w, h, dry);
        let works = world.steel.as_ref().and_then(|steel| works::Works::new(land, steel, seed));
        Art { land, laid, world, seed, weights, rough, broken, ripples, dents, need, works, shore }
    }

    /// How broken the ground is at pixel (x, z), short of rock.
    #[inline]
    pub fn broken_at(&self, x: f32, z: f32) -> f32 {
        self.broken.sample(x / 16.0, z / 16.0)
    }

    /// How rough the ground is at pixel (x, z).
    #[inline]
    pub fn rough_at(&self, x: f32, z: f32) -> f32 {
        self.rough.sample(x / 16.0, z / 16.0)
    }

    /// How much of the relief at pixel (x, z) is ripples, and how much of the world's dents it has.
    #[inline]
    pub fn feel_at(&self, x: f32, z: f32) -> [f32; 2] {
        [self.ripples.sample(x / 16.0, z / 16.0), self.dents.sample(x / 16.0, z / 16.0)]
    }

    /// How much pixel (x, z) needs a tile of its own.
    #[inline]
    pub fn need_at(&self, x: f32, z: f32) -> f32 {
        self.need.sample(x / 16.0, z / 16.0)
    }

    /// How strongly kind `g` lies at pixel (x, z). (A cell's weight counts at its middle.)
    #[inline]
    fn weight(&self, g: usize, x: f32, z: f32) -> f32 {
        self.weights[g].sample(x / 16.0 - 0.5, z / 16.0 - 0.5)
    }

    /// The art of columns `x0..x0 + width` (pixels), rows `rows`, as the camera sees it: row by row; where it meets
    /// the shared tiles of `plan`, as they are at their edges.
    pub fn exact(&self, plan: Option<&Plan>, x0: usize, width: usize, rows: std::ops::Range<usize>) -> Vec<Rgb> {
        let strip = relief::strip(self, plan, x0, width);
        let height = &self.land.height;
        let cols = ta_mapart::slant::columns(|x, z| height.sample_tri(x / 16.0, z / 16.0) + strip.at(&strip.detail, x as i64, z), x0, width, rows.end);
        let mut out = Vec::with_capacity(width * rows.len());
        for row in rows {
            for (i, col) in cols.iter().enumerate() {
                let (z, h) = col[row];
                let x = (x0 + i) as i64;
                let xf = x as f32 + 0.5;
                let meet = plan.map_or(Meet::NONE, |p| p.meet(xf, row as f32 + 0.5));
                let mut light = strip.at(&strip.light, x, z);
                // (A map without a sea has no water, however low its ground.)
                let mut depth = if self.land.sea > 0.0 { self.land.sea - h } else { -20.0 };
                let mut broken = self.broken_at(xf, z);
                if meet.w > 0.0 {
                    light *= lerp(1.0, meet.light / strip.at(&strip.base, x, z).max(0.05), meet.w);
                    depth = lerp(depth, meet.depth, meet.wet);
                    broken = lerp(broken, meet.broken, meet.w);
                }
                let place = Place { u: meet.u, v: meet.v, w: meet.w, corner: meet.corner, side: meet.side, s: meet.s, ..Place::own(xf, z, self.seed) };
                out.push(self.pixel(&Spot { place, col: x as i32, row: row as i32, h, depth, light, broken, steep: strip.at(&strip.steep, x, z), deep: strip.at(&strip.deep, x, z), meet }));
            }
        }
        out
    }

    /// The art of a shared tile.
    pub fn shared(&self, t: &Shared) -> Vec<Rgb> {
        let strip = relief::tile(self, t);
        let mut out = Vec::with_capacity(1024);
        // (Its surface is a square with the tile in its middle.)
        let first = -strip.x0;
        for row in 0..32i64 {
            for col in 0..32i64 {
                let (u, v) = (col as f32 + 0.5, row as f32 + 0.5);
                let k = ((row + first) as usize) * strip.w + (col + first) as usize;
                let place = t.place(u, v, self.seed);
                let meet = t.meet(u, v);
                out.push(self.pixel(&Spot {
                    place,
                    col: col as i32 + t.variant as i32 * 32,
                    row: row as i32 - 4096,
                    h: self.land.sea - meet.depth,
                    depth: meet.depth,
                    light: strip.light[k] * meet.light,
                    broken: meet.broken,
                    steep: strip.steep[k],
                    deep: strip.deep[k],
                    meet,
                }));
            }
        }
        out
    }

    /// The colour of a pixel of the art.
    fn pixel(&self, s: &Spot) -> Rgb {
        let (seed, world) = (self.seed, self.world);
        let one = |n: u32| unit(s.col, s.row, seed ^ n);
        let (white, tone) = (one(1), one(2));
        let works = self.works.as_ref().filter(|w| !s.meet.shared && w.shown(s.col as usize / 32, s.row as usize / 32));
        if let Some(works) = works {
            let land = self.land;
            let cell = (s.place.z / 16.0).clamp(0.0, land.h as f32 - 1.0) as usize * land.w + (s.place.x / 16.0) as usize;
            if let Some(c) = works.pixel(s.col, s.row, land.void[cell] || land.gantry[cell], s.h) {
                return c;
            }
        }
        if s.depth > 0.0 {
            return self.water(s, s.depth, white, tone);
        }
        let kind = self.kind(s);
        let cover = &world.covers[kind];
        if let More::Stars = cover.more {
            return works.map_or_else(|| stars(s.col, s.row, white, tone), |w| w.sky(s.col, s.row));
        }
        let (n1, n2) = (s.place.noise(16.0, 3), s.place.noise(6.4, 4));
        // Rock where the surface is steep.
        let b = &world.build;
        let bare = smoothstep(b.from, b.full, s.steep + 0.22 * n1 + 0.16 * n2 + 0.25 * (tone - 0.5));
        let paved = if s.meet.shared { None } else { self.paved(s.place.x, s.place.z, tone) };
        let mut c = if let Some(stone) = paved {
            stone
        } else if bare > white.max(0.02) && cover.dents > 0.0 {
            self.rock(&world.rocks[cover.rock], s, n1, n2, white, tone)
        } else {
            let pick = one(5);
            let at = if smoothstep(b.from * 0.6, b.from * 1.2, s.steep + 0.2 * n1 + 0.15 * n2) * 0.6 > pick {
                cover.soil
            } else if s.broken.min(1.0) * (0.9 + 0.5 * n2) + 0.25 * n1 > 0.12 + 0.6 * pick {
                cover.rough
            } else {
                kind
            };
            let g = &world.covers[at];
            let c = scale(g.pixel(one(6), tone), 1.0 + g.mottle * (n2 * 0.7 + n1 * 0.6));
            match g.more {
                More::Cracks { colour, wide } => {
                    // Long ones, and short ones off them here and there.
                    let long = (s.place.noise(16.0, 0x71) + 0.22 * s.place.noise(5.34, 0x73)).abs();
                    let short = (s.place.noise(8.0, 0x74) + 0.2 * n2).abs() + smoothstep(0.1, -0.1, n1) * 0.5;
                    mix(c, colour, (smoothstep(wide, wide * 0.3, long) * 0.8).max(smoothstep(wide * 0.8, wide * 0.2, short) * 0.5))
                }
                More::Polygons { colour, size, wide } => {
                    let (_, edge, _) = s.place.cells(size, 0x71);
                    mix(c, colour, smoothstep(wide, wide * 0.25, edge + 0.05 * n2) * 0.8)
                }
                More::Embers { colour, hot, deep } => {
                    let k = smoothstep(deep, deep * 2.6, s.deep + 0.8 * n1);
                    if k > 0.2 + 0.3 * white {
                        // (Lit from within.)
                        return scale(mix(colour, hot, smoothstep(0.5, 1.0, k)), 0.80 + 0.35 * tone).map(|v| v.min(1.0));
                    }
                    c
                }
                _ => c,
            }
        };
        if let Some(t) = &world.track
            && !s.meet.shared
            && !cover.sharp
            && paved.is_none()
        {
            c = self.track(t, s, c, white, tone);
        }
        // Lit, its shade tinted.
        let shade = smoothstep(0.02, 0.55, 1.0 - s.light);
        [0, 1, 2].map(|k| (c[k] * s.light * lerp(1.0, world.shade[k], shade)).clamp(0.0, 1.0))
    }

    /// How far pixel (x, z) of the ground lies inside the rim of a village's square (pixels; less than 0: outside).
    pub fn square_at(&self, x: f32, z: f32) -> f32 {
        self.laid.placed.squares.iter().map(|q| q.2 * 16.0 - (x - q.0 * 16.0 - 8.0).hypot(z - q.1 * 16.0 - 8.0)).fold(f32::MIN, f32::max)
    }

    /// The stones of a village's square at pixel (x, z) of the ground, if it has them there.
    fn paved(&self, x: f32, z: f32, tone: f32) -> Option<Rgb> {
        let paving = self.world.paving.as_ref()?;
        self.laid.placed.squares.iter().enumerate().find_map(|(k, q)| paving.at((x - q.0 * 16.0 - 8.0, z - q.1 * 16.0 - 8.0), q.2 * 16.0, (x, z), self.seed ^ 0x5e77 ^ k as u32, tone))
    }

    /// The kind of ground at a pixel.
    fn kind(&self, s: &Spot) -> usize {
        let seed = self.seed;
        let met = s.meet.w * s.meet.dry;
        let own = 1.0 - met;
        let p = &s.place;
        let says = |g: usize| if s.meet.shared { s.meet.kinds[g] } else { s.meet.kinds[g] * met };
        let covers = &self.world.covers;
        for (g, _) in covers.iter().enumerate().filter(|(_, c)| c.sharp) {
            let w = if s.meet.shared || own <= 0.0 { 0.0 } else { self.weight(g, p.x, p.z) * own } + says(g);
            if self.sharply(g, w, p) {
                return g;
            }
        }
        // The cells' weights read through a warp, so that edges wander.
        let (wx, wz) = if own > 0.0 && !s.meet.shared {
            (
                p.x + own * (15.0 * perlin(p.x / 41.0, p.z / 41.0, seed ^ 7) + 6.0 * perlin(p.x / 14.0, p.z / 14.0, seed ^ 8)),
                p.z + own * (15.0 * perlin(p.x / 41.0, p.z / 41.0, seed ^ 9) + 6.0 * perlin(p.x / 14.0, p.z / 14.0, seed ^ 10)),
            )
        } else {
            (p.x, p.z)
        };
        let mut best = (f32::MIN, 0);
        for (g, _) in covers.iter().enumerate().filter(|(_, c)| !c.sharp) {
            let w = if s.meet.shared || own <= 0.0 { 0.0 } else { self.weight(g, wx, wz) * own } + says(g);
            if w <= 0.02 {
                continue;
            }
            // (The corners of the shared tiles tell of an edge in steps: it wanders the more there.)
            let v = w + if w < 0.98 { 0.24 * p.noise(8.0, 60 + g as u32) + 0.34 * s.meet.w * p.noise(16.0, 0x120 + g as u32) + 0.62 * (unit(s.col, s.row, seed ^ (80 + g as u32)) - 0.5) } else { 0.0 };
            if v > best.0 {
                best = (v, g);
            }
        }
        best.1
    }

    /// The kind of ground that ends sharply at pixel (x, z), if one lies there.
    pub fn sharp_at(&self, x: f32, z: f32) -> Option<usize> {
        let sharp = self.world.covers.iter().enumerate().filter(|(_, c)| c.sharp);
        sharp.map(|(g, _)| (g, self.weight(g, x, z))).find(|&(g, w)| self.sharply(g, w, &Place::own(x, z, self.seed))).map(|(g, _)| g)
    }

    /// Kind `g`, which ends sharply, lies there with strength `w`.
    #[inline]
    fn sharply(&self, g: usize, w: f32, p: &Place) -> bool {
        w > 0.02 && w + if w < 0.98 { 0.16 * p.noise(8.0, 90 + g as u32) } else { 0.0 } > 0.5
    }

    /// A track shows at pixel (x, z).
    pub fn track_at(&self, x: f32, z: f32) -> bool {
        let (cx, cz) = (x / 16.0, z / 16.0);
        self.world.track.as_ref().is_some_and(|t| self.laid.tracks.dist.sample(cx, cz) < t.half + 2.0 && self.laid.tracks.exact(cx, cz) < t.half + 0.55 && self.sharp_at(x, z).is_none())
    }

    /// The kind of ground at pixel (x, z) but for its ragged edges.
    pub fn plain_kind(&self, x: f32, z: f32) -> usize {
        let mut best = (f32::MIN, 0);
        for g in 0..self.weights.len() {
            let w = self.weight(g, x, z);
            if w > best.0 {
                best = (w, g);
            }
        }
        best.1
    }

    /// Bare rock.
    fn rock(&self, r: &Rock, s: &Spot, n1: f32, n2: f32, white: f32, tone: f32) -> Rgb {
        let seed = self.seed;
        let (x, z) = (s.place.x, s.place.z);
        let y = s.row as f32;
        let wob = 2.0 * perlin(x / 9.0, y / 11.0, seed ^ 15);
        // Cracked, as the picture shows it: long cracks down the faces, short ones across.
        let down = perlin((x + wob) / 6.5, y / 21.0, seed ^ 16).abs() + 0.12 * (value(x / 9.0, y / 9.0, seed ^ 19) - 0.3);
        let over = perlin(x / 13.0, (y + wob) / 7.0, seed ^ 17).abs() + 0.2 * (value(x / 7.0, y / 7.0, seed ^ 20) - 0.2);
        let mut joint = smoothstep(0.09, 0.015, down) * 0.55 + smoothstep(0.07, 0.01, over) * 0.35;
        let mut c;
        if r.beds.is_empty() {
            // Layers, near enough level, bent and broken.
            let bent = s.h + 5.0 * perlin(x / 57.0, z / 57.0, seed ^ 11) + 1.5 * n2;
            let layer = value(bent / 5.5, x / 90.0, seed ^ 12);
            c = mix(r.stone, r.dark, smoothstep(0.45, 0.75, layer) * 0.6);
            c = mix(c, r.blotch, smoothstep(0.1, 0.45, n1 + 0.4 * n2 + 0.3 * (white - 0.5)) * 0.65);
        } else {
            // Beds, one on another, each running round the hill at its height.
            // (Broken out of them, in the shared tiles: pieces of them all.)
            let bent = lerp(s.h + 2.4 * perlin(x / 71.0, z / 71.0, seed ^ 11), 11.0 * n1 + 5.0 * n2, s.meet.w) + 0.7 * n2 + 0.35 * (white - 0.5);
            c = mix(bed(&r.beds, bent, seed), r.dark, smoothstep(0.25, 0.7, n1 + 0.4 * n2) * 0.22);
            joint *= 0.55;
        }
        // (What cooled from a melt has neither.)
        if self.world.build.crust.is_some() {
            joint *= 0.2;
        }
        // What lies deep is dark: the clefts.
        c = mix(c, r.crack, (smoothstep(1.0, 4.5, s.deep) * 0.8).max(joint.min(0.7)));
        scale(c, (0.86 + 0.28 * tone) * (1.0 + 0.16 * n2))
    }

    /// Water, `depth` (height units) under its surface.
    fn water(&self, s: &Spot, depth: f32, white: f32, tone: f32) -> Rgb {
        let w = &self.world.water;
        let seed = self.seed;
        let p = &s.place;
        let broad = if s.meet.shared { 0.0 } else { (1.0 - s.meet.w) * 0.55 * perlin(p.x / 37.0, p.z / 37.0, seed ^ 13) };
        let n = p.noise(6.4, 22);
        let edge = w.ragged * (broad + 0.4 * p.noise(16.0, 21) + 0.25 * n + 0.3 * (white - 0.5));
        let d = (depth + edge * smoothstep(0.5, 6.0, depth)).max(0.0);
        let mut c = w.stops[0].1;
        for pair in w.stops.windows(2) {
            let ((d0, _), (d1, c1)) = (pair[0], pair[1]);
            c = mix(c, c1, ((d - d0) / (d1 - d0)).clamp(0.0, 1.0));
        }
        // The bed seen through the shallows, dotted.
        if w.dots > 0.0 {
            c = scale(c, 1.0 - w.dots * smoothstep(0.10, 0.38, p.noise(5.34, 23) + 0.25 * n) * smoothstep(1.0, 3.0, d) * smoothstep(22.0, 9.0, d));
        }
        let mut left = unit(s.col >> 1, s.row >> 1, seed ^ 24) * 0.6 + white * 0.4;
        left = (left - 0.12) / 0.76;
        for &(fleck, share) in &w.flecks {
            left -= share;
            if left < 0.0 {
                c = mix(c, fleck, 0.75);
                break;
            }
        }
        // Its surface: short dashes slanting across.
        let (a, b) = ((s.col + s.row) as f32, (s.col - s.row) as f32);
        let dash = smoothstep(0.70, 0.90, value(a / 5.2, b / 1.5, seed ^ 14) + 0.16 * (white - 0.5));
        c = mix(c, w.dash.0, dash * w.dash.1);
        scale(c, 0.95 + 0.10 * tone).map(|v| v.clamp(0.0, 1.0))
    }

    /// The ground `c` where a track crosses it.
    fn track(&self, t: &Track, s: &Spot, c: Rgb, white: f32, tone: f32) -> Rgb {
        let (x, z) = (s.place.x, s.place.z);
        let far = self.laid.tracks.exact(x / 16.0, z / 16.0);
        if far > t.half + 0.9 {
            return c;
        }
        let seed = self.seed;
        let far = far + 0.10 * perlin(x / 11.0, z / 11.0, seed ^ 25) + 0.05 * perlin(x / 4.0, z / 4.0, seed ^ 26);
        // (Not over crags, nor where the grass has it back.)
        let worn = (0.75 + 0.45 * perlin(x / 47.0, z / 47.0, seed ^ 27)).clamp(0.0, 1.0) * smoothstep(1.1, 0.6, s.steep);
        let path = smoothstep(t.half + 0.10, t.half - 0.12, far) * worn;
        let edge = smoothstep(t.half + 0.8, t.half, far) * 0.4 * worn;
        let rut = smoothstep(0.13, 0.05, (far - t.half * 0.55).abs());
        if path.max(edge) > white {
            scale(mix(t.path, t.rut, rut * 0.75), 0.86 + 0.28 * tone)
        } else {
            c
        }
    }
}

/// The bed of `beds` at height `h`: over and over, no two rounds quite alike.
fn bed(beds: &[(f32, Rgb)], h: f32, seed: u32) -> Rgb {
    let all: f32 = beds.iter().map(|b| b.0).sum();
    let round = (h / all).floor();
    let mut left = h - round * all;
    for (k, &(thick, c)) in beds.iter().enumerate() {
        left -= thick;
        if left < 0.0 {
            return scale(c, 0.92 + 0.16 * unit(round as i32, k as i32, seed ^ 0xbed));
        }
    }
    beds.last().map_or([0.5; 3], |b| b.1)
}

/// Space: black, a few stars in it.
fn stars(x: i32, y: i32, white: f32, tone: f32) -> Rgb {
    let star = |x: i32, y: i32| {
        let v = unit(x, y, 0x57a2);
        if v > 0.9990 { (v - 0.9990) / 0.0010 } else { 0.0 }
    };
    let round = star(x - 1, y).max(star(x + 1, y)).max(star(x, y - 1)).max(star(x, y + 1));
    let bright = star(x, y).max(if round > 0.8 { 0.35 } else { 0.0 }) + if white > 0.9975 { 0.22 } else { 0.0 };
    let tint = [1.0 - 0.12 * tone, 0.95, 0.88 + 0.12 * tone];
    [0, 1, 2].map(|k| ([0.012, 0.014, 0.028][k] + bright * tint[k]).min(1.0))
}

/// Which kinds of ground lie at a cell, and how strongly.
pub type Lay = Box<dyn Fn(&Lie) -> [f32; KINDS] + Send + Sync>;

/// A world and how its ground lies.
pub struct Painter {
    pub world: World,
    pub lay: Lay,
}

/// How a map is painted: its ground, or on a metal world its hull.
pub enum Paint {
    Ground(Painter),
    Hull(hull::Hull),
}

/// A map's tiles in TA's colours, so many of them for places among its `crags` alone, and which of them each place shows.
pub fn tiles(laid: &Laid, p: &Painter, seed: u32, crags: usize, palette: &ta_formats::image::Palette) -> (Vec<Box<[u8; 1024]>>, Vec<u32>) {
    use rayon::prelude::*;
    let art = Art::new(laid, p, seed);
    // (The lamps' colours are theirs alone, where there are any.)
    let steel = p.world.steel.as_ref();
    let paints = ta_mapart::tiles::PaletteLut::new(palette.colors, |i| (16..240).contains(&i) && !(steel.is_some() && hull::LAMPS.contains(&i)));
    let lamps = ta_mapart::tiles::PaletteLut::new(palette.colors, |i| hull::LAMPS.contains(&i));
    let order = share::scatter();
    let pick = |px: &[Rgb]| -> Box<[u8; 1024]> { Box::new(std::array::from_fn(|i| if steel.is_some_and(|s| s.shines(px[i])) { lamps.nearest(px[i]) } else { paints.pick(px[i], order[i] as usize / 64) })) };
    // What was built, where a tile shows nothing else: each such tile once.
    let (tw, th) = (laid.land.w / 2, laid.land.h / 2);
    let built: Vec<Option<Box<[u8; 1024]>>> = match &art.works {
        Some(works) => (0..tw * th).into_par_iter().map(|i| works.tile(i % tw, i / tw).map(|px| pick(&px))).collect(),
        None => vec![None; tw * th],
    };
    let mut number: rustc_hash::FxHashMap<&[u8; 1024], u32> = rustc_hash::FxHashMap::default();
    let mut once: Vec<&[u8; 1024]> = Vec::new();
    let given: Vec<Option<u32>> = built
        .iter()
        .map(|t| {
            t.as_deref().map(|t| {
                *number.entry(t).or_insert_with(|| {
                    once.push(t);
                    once.len() as u32 - 1
                })
            })
        })
        .collect();
    // The pieces of land put down on it.
    let pictures = pieces::pictures(&art, p);
    let mut has: Vec<Given> = given.iter().map(|g| if g.is_some() { Given::Whole } else { Given::No }).collect();
    pictures.at.iter().for_each(|&(i, _)| has[i] = Given::Piece);
    let mut plan = share::plan(&art, crags, &has, &pictures.corners);
    eprintln!("  {} places: {} tiles of their own, {} shared, {} of decks for {} places, {} of pieces for {}", plan.places.len(), plan.own.len(), plan.shared.len(), once.len(), given.iter().flatten().count(), pictures.tiles.len(), pictures.at.len());
    let mut tiles: Vec<Box<[u8; 1024]>> = share::paint(&art, &plan).par_iter().map(|px| pick(px)).collect();
    for (at, k) in plan.places.iter_mut().zip(&given).filter_map(|(at, k)| k.map(|k| (at, k))) {
        *at = tiles.len() as u32 + k;
    }
    tiles.extend(once.iter().map(|t| Box::new(**t)));
    for &(i, k) in &pictures.at {
        plan.places[i] = tiles.len() as u32 + k;
    }
    tiles.extend(pictures.tiles.par_iter().map(|px| pick(px)).collect::<Vec<_>>());
    (tiles, plan.places)
}

/// How a cell lies: what decides which kinds of ground are there.
pub struct Lie<'a> {
    pub land: &'a Land,
    /// The cell's number, its place (pixels), its height, and how far that is over the sea.
    pub cell: usize,
    pub x: f32,
    pub z: f32,
    pub height: f32,
    pub over: f32,
    /// How steep the land is (rise a pixel), how deep the cell lies under what is round it, and how far it stands over
    /// the country within ten cells or so (on the rim of a cliff, on a small mesa).
    pub lean: f32,
    pub hollow: f32,
    pub stand: f32,
    /// 0 dry to 1 wet; how thick the forest is; cells to the nearest water.
    pub moist: f32,
    pub forest: f32,
    pub shore: f32,
    /// How much of a dune field it is; cells to the middle of a dry river and to the nearest vent; cells inside the
    /// ice (0: outside) and a village's square (less than 0: outside).
    pub dune: f32,
    pub bed: f32,
    pub hot: f32,
    pub ice: f32,
    pub square: f32,
    pub seed: u32,
}

impl Lie<'_> {
    /// Noise number `which`, 0..1, its features `size` pixels apart.
    pub fn noise(&self, size: f32, which: u32, octaves: u32) -> f32 {
        fbm(self.x / size, self.z / size, self.seed ^ which, octaves) * 0.5 + 0.5
    }
}

/// A pixel of the art (`col`, `row`): the ground seen there and its light.
struct Spot {
    place: Place,
    col: i32,
    row: i32,
    h: f32,
    /// How deep it lies under the water's surface (less than 0: above it).
    depth: f32,
    light: f32,
    broken: f32,
    steep: f32,
    deep: f32,
    /// What the corners of its tile say, where shared tiles are met.
    meet: Meet,
}
