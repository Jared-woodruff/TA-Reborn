//! Metal worlds: one dense hull, as TA painted its own (Metal Heck, Core Prime), of our own design. The decks are
//! laid with panels ([`parts`]): plating, ducts and trenches that run on across a whole deck, fans, hatches, tanks
//! and housings, each drawn as a surface with heights and lit by one sun ([`sheet`]). Walls, ramps, the decks' edges
//! and what stands on them are painted where they are; as all of it lies on whole tiles, what one stretch of wall
//! shows does for every other like it.
//!
//! A map's tiles are told apart by what they show ([`Shows`]): a tile of a panel, or the lie of the land it is
//! painted from. Each is painted once.

pub mod parts;
pub mod sheet;

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use super::super::Laid;
use super::super::decks::{Built, Kind, STEP, Stands};
use super::super::noise::{fbm, hash, lerp, ring, ring2, smoothstep, unit};
use super::super::terrain::Land;
use super::{Rgb, mix, rgb, scale};
use parts::{EAST, NORTH, PANEL, Part, SOUTH, TILES, WEST};
use sheet::{Px, SUN, Sheet};

/// A metal world's colours.
#[derive(Clone, Debug)]
pub struct Steel {
    pub seed: u32,
    /// Its plates', five for each of its districts.
    pub plates: Vec<[Rgb; 5]>,
    /// Seams and shafts; bolts and worn edges.
    pub dark: Rgb,
    pub bare: Rgb,
    pub pipes: [Rgb; 3],
    /// What is painted on the decks: figures and arrows; the yellow of the stripes.
    pub mark: Rgb,
    pub stripe: Rgb,
    pub lamp: Rgb,
    pub rust: Rgb,
    /// How much of it rusts, and how much grime its corners hold (0..1).
    pub rusty: f32,
    pub grime: Rgb,
    pub grimy: f32,
    /// The walls' plates, and their dark ones.
    pub wall: [Rgb; 2],
    /// The coolant at its edges and where it is deep, and how much the lamps along its edges light it.
    pub coolant: [Rgb; 2],
    pub gleam: f32,
}

/// The colours of TA's palette that are kept for the lamps: pure, and the brightest there are. By them alone the
/// game knows what shines (`lamp` in the renderer's terrain_plating.rs), so nothing else is painted in them.
pub(super) const LAMPS: [usize; 7] = [32, 33, 208, 209, 210, 211, 232];

impl Steel {
    /// `c` is its lamps' own light, which nothing shades.
    pub(super) fn shines(&self, c: Rgb) -> bool {
        (0..3).all(|k| (c[k] - self.lamp[k]).abs() < 0.01)
    }
}

/// How a metal world is painted.
#[derive(Clone, Debug)]
pub struct Hull {
    pub steel: Steel,
    /// The panels its decks are laid with and how often each comes, those of two by two too.
    pub parts: Vec<(Part, f32)>,
    pub great: Vec<(Part, f32)>,
    /// How many of the places for them have a great one, and how many rows of panels carry ducts, or a trench.
    pub greats: f32,
    pub ducts: f32,
    pub trenches: f32,
}

/// The panels every metal world has.
fn common() -> Vec<(Part, f32)> {
    let mut all: Vec<(Part, f32)> = (1..6).map(|n| (Part::Plates(n), 4.0)).collect();
    all.extend([(Part::Fan, 2.0), (Part::Hatch, 1.6), (Part::Tanks, 1.6), (Part::Vents, 2.0), (Part::Grating, 1.8), (Part::Fins, 1.6), (Part::Engine(0), 1.4), (Part::Engine(1), 1.4), (Part::Lift, 1.2)]);
    all
}

/// Foundry Deck: iron brown with soot, copper pipes, furnace light.
pub fn foundry() -> Hull {
    let mut parts = common();
    parts.extend([(Part::Sign(7), 0.6), (Part::Sign(12), 0.6), (Part::Arrows(true), 0.6), (Part::Arrows(false), 0.6)]);
    Hull {
        steel: Steel {
            seed: 0xf0d1,
            plates: vec![
                [rgb(108, 103, 99), rgb(93, 88, 85), rgb(119, 112, 106), rgb(130, 124, 118), rgb(82, 80, 80)],
                [rgb(112, 101, 93), rgb(95, 86, 80), rgb(125, 112, 102), rgb(131, 121, 112), rgb(82, 75, 72)],
                [rgb(92, 90, 92), rgb(78, 76, 80), rgb(104, 101, 100), rgb(118, 115, 112), rgb(67, 66, 71)],
            ],
            dark: rgb(22, 18, 17),
            bare: rgb(206, 196, 180),
            pipes: [rgb(158, 100, 62), rgb(120, 112, 104), rgb(150, 122, 74)],
            mark: rgb(214, 200, 168),
            stripe: rgb(206, 158, 44),
            lamp: rgb(255, 138, 10),
            rust: rgb(134, 72, 40),
            rusty: 0.75,
            grime: rgb(38, 28, 24),
            grimy: 0.9,
            wall: [rgb(116, 104, 96), rgb(70, 62, 60)],
            coolant: [rgb(86, 70, 44), rgb(34, 30, 26)],
            gleam: 0.28,
        },
        parts,
        great: vec![(Part::Turbine, 1.0), (Part::Doors(7), 1.0), (Part::Spheres, 1.0)],
        greats: 0.22,
        ducts: 0.34,
        trenches: 0.2,
    }
}

/// Reactor Grid: cold blue steel, pale panels, a blue-white light from below.
pub fn reactor() -> Hull {
    let mut parts = common();
    parts.extend([(Part::Sign(3), 0.6), (Part::Sign(41), 0.6), (Part::Sign(86), 0.6), (Part::Arrows(true), 0.5), (Part::Arrows(false), 0.5), (Part::Fins, 1.0)]);
    Hull {
        steel: Steel {
            seed: 0x5eac,
            plates: vec![
                [rgb(104, 114, 126), rgb(88, 98, 112), rgb(118, 128, 138), rgb(134, 143, 152), rgb(76, 86, 100)],
                [rgb(128, 136, 142), rgb(110, 120, 128), rgb(140, 147, 151), rgb(150, 157, 162), rgb(92, 102, 112)],
                [rgb(82, 94, 112), rgb(68, 80, 98), rgb(96, 108, 124), rgb(112, 124, 138), rgb(58, 68, 86)],
            ],
            dark: rgb(14, 18, 26),
            bare: rgb(214, 224, 232),
            pipes: [rgb(150, 160, 168), rgb(70, 98, 134), rgb(112, 122, 134)],
            mark: rgb(210, 226, 234),
            stripe: rgb(204, 170, 60),
            lamp: rgb(112, 250, 218),
            rust: rgb(104, 76, 58),
            rusty: 0.18,
            grime: rgb(26, 32, 42),
            grimy: 0.6,
            wall: [rgb(104, 114, 128), rgb(58, 66, 80)],
            coolant: [rgb(80, 196, 236), rgb(16, 84, 148)],
            gleam: 0.55,
        },
        parts,
        great: vec![(Part::Turbine, 0.8), (Part::Doors(41), 0.7), (Part::Array, 1.6)],
        greats: 0.3,
        ducts: 0.22,
        trenches: 0.3,
    }
}

/// Hammerfall Works: olive plate, brass pipes, everything rusting.
pub fn hammerfall() -> Hull {
    let mut parts = common();
    parts.extend([(Part::Sign(5), 0.5), (Part::Sign(28), 0.5), (Part::Sign(64), 0.5), (Part::Sign(90), 0.5), (Part::Arrows(true), 0.5), (Part::Arrows(false), 0.5), (Part::Engine(2), 1.2), (Part::Engine(3), 1.2), (Part::Plates(6), 3.0), (Part::Plates(7), 3.0)]);
    Hull {
        steel: Steel {
            seed: 0x4a3f,
            plates: vec![
                [rgb(110, 112, 90), rgb(94, 98, 80), rgb(122, 121, 96), rgb(130, 129, 108), rgb(78, 82, 70)],
                [rgb(92, 104, 92), rgb(76, 88, 78), rgb(106, 116, 98), rgb(120, 126, 108), rgb(62, 72, 66)],
                [rgb(124, 112, 88), rgb(104, 94, 76), rgb(134, 122, 92), rgb(138, 128, 102), rgb(84, 78, 66)],
                [rgb(100, 100, 100), rgb(84, 86, 88), rgb(112, 110, 106), rgb(124, 123, 118), rgb(68, 70, 74)],
            ],
            dark: rgb(18, 19, 14),
            bare: rgb(208, 204, 176),
            pipes: [rgb(164, 136, 72), rgb(74, 92, 72), rgb(128, 114, 84)],
            mark: rgb(222, 212, 164),
            stripe: rgb(206, 164, 40),
            lamp: rgb(255, 200, 30),
            rust: rgb(128, 74, 40),
            rusty: 1.0,
            grime: rgb(34, 32, 22),
            grimy: 0.95,
            wall: [rgb(108, 108, 88), rgb(62, 64, 52)],
            coolant: [rgb(66, 76, 40), rgb(24, 32, 22)],
            gleam: 0.2,
        },
        parts,
        great: vec![(Part::Turbine, 1.0), (Part::Doors(28), 1.0), (Part::Spheres, 1.2), (Part::Doors(64), 0.8)],
        greats: 0.26,
        ducts: 0.36,
        trenches: 0.2,
    }
}

/// What a tile shows: so that two that show the same are one.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Shows {
    /// A tile of a panel in a district's plates: its column and row in it.
    Panel(Part, u8, u8, u8),
    /// The ground round it as it lies, what stands there, and where in the plating's pattern it is.
    Ground(Box<[u8]>),
}

/// A map being laid.
struct Laying<'a> {
    land: &'a Land,
    built: &'a Built,
    hull: &'a Hull,
    seed: u32,
    /// The decks' heights, and how many tiles further up the picture each one lies.
    levels: Vec<f32>,
    up: Vec<usize>,
    tw: usize,
    th: usize,
}

/// The most cells the ground seen in a tile lies south of it: a height of 255 is seen 127 pixels up.
const SOUTHWARD: usize = 9;

/// How many layings of plain plating the decks' edges take turns with.
const EDGES: u32 = 4;

/// The coolant's picture repeats every this many pixels.
const POOL: usize = 256;

impl<'a> Laying<'a> {
    fn new(laid: &'a Laid, hull: &'a Hull, seed: u32) -> Laying<'a> {
        let land = &laid.land;
        let built = land.built.as_ref().expect("a metal world is a built one");
        let mut levels: Vec<f32> = built.deck.iter().copied().filter(|&h| h > land.sea).fold(Vec::new(), |mut all, h| {
            if !all.contains(&h) {
                all.push(h);
            }
            all
        });
        levels.sort_by(f32::total_cmp);
        let up = levels.iter().map(|h| (h / STEP) as usize).collect();
        Laying { land, built, hull, seed, levels, up, tw: land.w / 2, th: land.h / 2 }
    }

    /// The land's height at a cell, those past its edges as the nearest.
    #[inline]
    fn cell(&self, x: i64, z: i64) -> usize {
        z.clamp(0, self.land.h as i64 - 1) as usize * self.land.w + x.clamp(0, self.land.w as i64 - 1) as usize
    }

    /// The deck a tile shows and nothing else, if it does.
    fn deck_of(&self, tx: usize, ty: usize) -> Option<usize> {
        let height = &self.land.height.data;
        self.levels.iter().position(|&deck| {
            // (The cells under it at that height, and one round them.)
            let z0 = ty as f32 * 32.0 + deck / 2.0;
            let (a, b) = (((z0 - 12.0) / 16.0).floor() as i64, ((z0 + 32.0 + 12.0) / 16.0).ceil() as i64);
            let xs = tx as i64 * 2 - 1..=tx as i64 * 2 + 3;
            let level = (a..=b).all(|z| {
                xs.clone().all(|x| {
                    let i = self.cell(x, z);
                    height[i] == deck && self.built.stand_of[i] == 0 && !self.built.ramp[i]
                })
            });
            // Nothing south of it stands in front.
            level && (b + 1..=b + SOUTHWARD as i64).all(|z| xs.clone().all(|x| z as f32 * 16.0 - 16.0 - height[self.cell(x, z)] / 2.0 > (ty as f32 + 1.0) * 32.0))
        })
    }

    /// The district of a panel's place on deck `level`.
    fn district(&self, level: usize, mx: i64, my: i64) -> usize {
        let n = self.hull.steel.plates.len();
        let v = fbm(mx as f32 / 5.0 + level as f32 * 9.0, my as f32 / 5.0, self.seed ^ 0xd15, 2) * 0.5 + 0.5;
        ((smoothstep(0.24, 0.76, v) * n as f32) as usize).min(n - 1)
    }

    /// Which laying of plain plating deck `level` has at a panel's place where no panel lies whole.
    fn edge(&self, level: usize, mx: i64, my: i64) -> u8 {
        (unit(mx as i32, my as i32, self.seed ^ 0xed9e ^ (level as u32) << 9) * EDGES as f32) as u8
    }

    /// The panels of deck `level`: each place that shows the deck alone, and what lies there. (By column and row.)
    fn panels(&self, level: usize, deck_of: &[Option<usize>]) -> FxHashMap<(i64, i64), (Part, u8, u8, usize)> {
        let (hull, up) = (self.hull, self.up[level]);
        let (mw, mh) = ((self.tw / TILES) as i64, ((self.th + up) / TILES) as i64);
        let whole = |mx: i64, my: i64| {
            mx >= 0
                && my >= 0
                && (0..TILES * TILES).all(|k| {
                    let (tx, ty) = (mx as usize * TILES + k % TILES, my as usize * TILES + k / TILES);
                    tx < self.tw && ty >= up && ty - up < self.th && deck_of[(ty - up) * self.tw + tx] == Some(level)
                })
        };
        let free: Vec<(i64, i64)> = (0..=mh).flat_map(|my| (0..=mw).map(move |mx| (mx, my))).filter(|&(mx, my)| whole(mx, my)).collect();
        let mut out: FxHashMap<(i64, i64), (Part, u8, u8, usize)> = FxHashMap::default();
        let is_free: rustc_hash::FxHashSet<(i64, i64)> = free.iter().copied().collect();
        let four = |(x, y): (i64, i64)| [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
        let dice = self.seed ^ (level as u32) << 12;
        // Where each base stands, a pad.
        for &(sx, sz) in &self.land.starts {
            let deck = self.levels[level];
            if self.land.height.data[self.cell(sx as i64, sz as i64)] != deck {
                continue;
            }
            let (px, py) = (sx * 16.0 + 8.0, sz * 16.0 + 8.0 - deck / 2.0 + up as f32 * 32.0);
            let side = PANEL as f32;
            let far = |&(x, y): &(i64, i64)| ((x + 1) as f32 * side - px).hypot((y + 1) as f32 * side - py);
            let best = free.iter().copied().filter(|&at| four(at).iter().all(|c| is_free.contains(c) && !out.contains_key(c))).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(at) = best.filter(|at| far(at) < 1.3 * side) {
                let district = self.district(level, at.0, at.1);
                for (k, c) in four(at).into_iter().enumerate() {
                    out.insert(c, (Part::Pad, k as u8 % 2, k as u8 / 2, district));
                }
            }
        }
        // Great ones here and there.
        for &at in &free {
            if unit(at.0 as i32, at.1 as i32, dice ^ 0x6e1) < hull.greats * 0.5 && four(at).iter().all(|c| is_free.contains(c) && !out.contains_key(c)) {
                let part = self.pick(&hull.great, unit(at.0 as i32, at.1 as i32, dice ^ 0x6e2));
                let district = self.district(level, at.0, at.1);
                for (k, c) in four(at).into_iter().enumerate() {
                    out.insert(c, (part, k as u8 % 2, k as u8 / 2, district));
                }
            }
        }
        // Ducts and trenches along whole rows and columns of what is left.
        let mut lines: FxHashMap<(i64, i64), (u8, u8)> = FxHashMap::default();
        for (across, count, length) in [(true, mh, mw), (false, mw, mh)] {
            for row in 0..=count {
                let at = |k: i64| if across { (k, row) } else { (row, k) };
                let mut k = 0;
                while k <= length {
                    let start = k;
                    while k <= length && is_free.contains(&at(k)) && !out.contains_key(&at(k)) {
                        k += 1;
                    }
                    let (run, u) = (k - start, unit(row as i32, start as i32 + if across { 0 } else { 5000 }, dice ^ 0x11e));
                    if run >= 3 && u < hull.ducts + hull.trenches {
                        // (Not always the whole way.)
                        let short = |n: i32| (unit(row as i32, start as i32, dice ^ (0x11f + n as u32)) * (run as f32 - 2.0) * 0.4) as i64;
                        let (a, b) = (start + short(0), k - 1 - short(1));
                        for m in a..=b {
                            let (on, back) = if across { (EAST, WEST) } else { (SOUTH, NORTH) };
                            let bits = if m < b { on } else { 0 } | if m > a { back } else { 0 };
                            let line = lines.entry(at(m)).or_default();
                            if u < hull.ducts {
                                line.0 |= bits;
                            } else {
                                line.1 |= bits;
                            }
                        }
                    }
                    k += 1;
                }
            }
        }
        // (A duct may pass over a trench, but neither may end on the other.)
        for (&c, &(ducts, trench)) in &lines {
            let through = |b: u8| b == EAST | WEST || b == NORTH | SOUTH;
            let (ducts, trench) = if ducts > 0 && trench > 0 && !(through(ducts) && through(trench) && ducts != trench) { (ducts, 0) } else { (ducts, trench) };
            out.insert(c, (Part::Lines { ducts, trench }, 0, 0, self.district(level, c.0, c.1)));
        }
        // (A trench whose next panel gave way to a duct ends there.)
        let bits = |out: &FxHashMap<(i64, i64), (Part, u8, u8, usize)>, c: (i64, i64)| match out.get(&c) {
            Some((Part::Lines { trench, .. }, ..)) => *trench,
            _ => 0,
        };
        let mut changed: Vec<(i64, i64)> = lines.keys().copied().collect();
        changed.sort_unstable();
        for _ in 0..3 {
            for &(x, y) in &changed {
                let t = bits(&out, (x, y));
                if t == 0 {
                    continue;
                }
                let mut left = t;
                for (bit, back, c) in [(EAST, WEST, (x + 1, y)), (WEST, EAST, (x - 1, y)), (NORTH, SOUTH, (x, y - 1)), (SOUTH, NORTH, (x, y + 1))] {
                    if t & bit > 0 && bits(&out, c) & back == 0 {
                        left &= !bit;
                    }
                }
                if let Some((Part::Lines { ducts, trench }, ..)) = out.get_mut(&(x, y)) {
                    *trench = if *ducts > 0 && left.count_ones() < 2 { 0 } else { left };
                }
            }
        }
        // The rest as they come.
        for &c in &free {
            let part = self.pick(&hull.parts, unit(c.0 as i32, c.1 as i32, dice ^ 0x9a5));
            let gone = matches!(out.get(&c), Some((Part::Lines { ducts: 0, trench: 0 }, ..)));
            if gone || !out.contains_key(&c) {
                out.insert(c, (part, 0, 0, self.district(level, c.0, c.1)));
            }
        }
        out
    }

    fn pick(&self, of: &[(Part, f32)], u: f32) -> Part {
        let mut left = u * of.iter().map(|p| p.1).sum::<f32>();
        of.iter()
            .find(|p| {
                left -= p.1;
                left < 0.0
            })
            .unwrap_or(&of[0])
            .0
    }

    /// What tile (tx, ty) shows where it is not all of one deck: the cells it is painted from, their heights over the
    /// lowest deck in it (decks lie whole tiles apart in the picture, so that a wall between the first two is that
    /// between the next two).
    fn ground(&self, tx: usize, ty: usize) -> Shows {
        const DOWN: usize = 4 + SOUTHWARD;
        let (land, built) = (self.land, self.built);
        let (x0, z0) = (tx as i64 * 2, ty as i64 * 2 - 2);
        let height = |i: i64, j: usize| land.height.data[self.cell(x0 + i, z0 + j as i64)];
        // Which of the ground is in the picture: the cells between two rows, by where the picture shows them.
        let (top, foot) = (ty as f32 * 32.0, ty as f32 * 32.0 + 32.0);
        let mut seen = [false; DOWN];
        for j in 0..DOWN - 1 {
            let z = (z0 + j as i64) as f32 * 16.0;
            let (mut a, mut b) = (f32::MAX, f32::MIN);
            for i in 0..3 {
                for (z, h) in [(z, height(i, j)), (z + 16.0, height(i, j + 1))] {
                    a = a.min(z - h / 2.0);
                    b = b.max(z - h / 2.0);
                }
            }
            if a < foot + 1.0 && b > top - 1.0 {
                (seen[j], seen[j + 1]) = (true, true);
            }
        }
        // The decks whose plating is in it.
        let mut plated = vec![false; self.levels.len()];
        for j in (0..DOWN - 1).filter(|&j| seen[j] && seen[j + 1]) {
            for i in 0..2 {
                let h = height(i, j);
                let z = (z0 + j as i64) as f32 * 16.0 - h / 2.0;
                if z < foot && z + 16.0 > top && [height(i + 1, j), height(i, j + 1), height(i + 1, j + 1)] == [h; 3] && let Some(l) = self.levels.iter().position(|&l| l == h) {
                    plated[l] = true;
                }
            }
        }
        let (mut wet, mut lowest) = (false, f32::MAX);
        for j in (0..DOWN).filter(|&j| seen[j]) {
            for i in 0..3 {
                wet |= height(i, j) < land.sea;
                lowest = lowest.min(built.deck[self.cell(x0 + i, z0 + j as i64)]);
            }
        }
        // (The coolant lies where it lies; the light on it comes from further off.)
        let base = if wet || lowest < land.sea { 0.0 } else { lowest };
        let (up, about) = ((base / STEP) as usize, if wet { 3usize } else { 1 });
        let mut key = Vec::with_capacity(DOWN * 9 * 5 + 4);
        for j in up * 2..DOWN {
            if !(j.saturating_sub(about)..=(j + about).min(DOWN - 1)).any(|j| seen[j]) {
                key.push(0xff);
                continue;
            }
            for i in -(about as i64)..3 + about as i64 {
                let k = self.cell(x0 + i, z0 + j as i64);
                key.extend((land.height.data[k] as i16 - base as i16).to_le_bytes());
                match built.stand_of[k] {
                    0 => key.push(built.ramp[k] as u8),
                    n => {
                        let s = &built.stands[n as usize - 1];
                        let kind = built.stands.iter().position(|o| o.kind == s.kind).unwrap_or(0);
                        key.extend([2 + (kind & 0x7f) as u8, (x0 + i - s.x as i64) as u8, (z0 + j as i64 - s.z as i64) as u8]);
                    }
                }
            }
        }
        for (l, &plated) in plated.iter().enumerate().filter(|&(l, _)| self.levels[l] >= base) {
            key.push(if plated { self.edge(l, (tx / TILES) as i64, ((ty + self.up[l]) / TILES) as i64) } else { 0xff });
        }
        // (The coolant's picture is a larger one.)
        let (across, down) = if wet { (POOL / 32, POOL / 32) } else { (TILES, TILES) };
        key.extend([(tx % across) as u8, ((ty + up) % down) as u8, 0xfe]);
        Shows::Ground(key.into_boxed_slice())
    }
}

/// The painter of what is not a panel: walls, ramps, edges, what stands on the decks, the coolant.
struct Walls<'a> {
    of: &'a Laying<'a>,
    /// The plating of the decks' edges, the first district's whatever lies within: each laying of it.
    plates: Vec<Vec<Rgb>>,
    /// What lies in the coolant, [`POOL`] pixels square.
    pool: Vec<Rgb>,
    /// The roofs of what stands on the decks: by its kind, its number of pixels across.
    roofs: Vec<(Kind, usize, Vec<Rgb>)>,
}

impl<'a> Walls<'a> {
    fn new(of: &'a Laying<'a>) -> Walls<'a> {
        let steel = &of.hull.steel;
        let plates = (0..EDGES as u8).into_par_iter().map(|n| Part::Plates(n).draw(steel, 0)).collect();
        let mut kinds: Vec<Kind> = Vec::new();
        for s in &of.built.stands {
            if !kinds.contains(&s.kind) {
                kinds.push(s.kind);
            }
        }
        let roofs = kinds.into_par_iter().map(|k| (k, k.size().0 * 16 - 16, roof(steel, k))).collect();
        Walls { of, plates, pool: pool(steel), roofs }
    }

    /// Tile (tx, ty) as the camera sees it.
    fn tile(&self, tx: usize, ty: usize) -> Vec<Rgb> {
        let land = self.of.land;
        let north = ty as f32 * 32.0;
        let height = |x: f32, z: f32| land.height.sample_tri(x / 16.0, (z / 16.0).max(0.0));
        let cols = ta_mapart::slant::columns(|x, z| height(x, z + north), tx * 32, 32, 32);
        let mut out = Vec::with_capacity(1024);
        for row in 0..32usize {
            for (i, col) in cols.iter().enumerate() {
                let (z, h) = col[row];
                let at = At { x: (tx * 32 + i) as f32 + 0.5, z: z + north, h, column: tx * 32 + i, row: ty * 32 + row, white: unit(i as i32, row as i32, hash(tx as i32, ty as i32, 0x7a1)) };
                out.push(self.pixel(&at, &height).map(|v| v.clamp(0.0, 1.0)));
            }
        }
        out
    }

    fn pixel(&self, at: &At, height: &impl Fn(f32, f32) -> f32) -> Rgb {
        let (of, steel) = (self.of, &self.of.hull.steel);
        let (cx, cz) = ((at.x / 16.0).floor() as i64, (at.z / 16.0).floor() as i64);
        let quad = [of.cell(cx, cz), of.cell(cx + 1, cz), of.cell(cx, cz + 1), of.cell(cx + 1, cz + 1)];
        let lean = [(height(at.x + 2.0, at.z) - height(at.x - 2.0, at.z)) / 4.0, (height(at.x, at.z + 2.0) - height(at.x, at.z - 2.0)) / 4.0];
        let steep = lean[0].hypot(lean[1]);
        let grained = |c: Rgb| if steel.shines(c) { c } else { scale(c, 1.0 + 0.16 * (at.white - 0.5)) };
        let light = ((-lean[0] * SUN[0] - lean[1] * SUN[1] + SUN[2]) / (steep * steep + 1.0).sqrt() / SUN[2]).clamp(0.26, 1.3);
        if of.land.sea - at.h > 0.0 {
            return grained(self.coolant(at, height));
        }
        if let Some(s) = quad.iter().map(|&k| of.built.stand_of[k]).find(|&n| n > 0).map(|n| &of.built.stands[n as usize - 1])
            && let Some(c) = self.stands(s, at, lean, light, height)
        {
            return grained(c);
        }
        if quad.iter().filter(|&&k| of.built.ramp[k]).count() >= 2 && steep < 0.7 {
            return grained(scale(self.ramp(at, lean), light));
        }
        if steep > 0.25 {
            let along = if lean[0].abs() > lean[1].abs() { at.z } else { at.x };
            let (foot, top) = reach(at, lean, height);
            return grained(self.wall(along.rem_euclid(128.0), at.h - foot, top - foot, light, steel));
        }
        self.deck(at, height, steel)
    }

    /// The deck where it is near its edge or something on it.
    fn deck(&self, at: &At, height: &impl Fn(f32, f32) -> f32, steel: &Steel) -> Rgb {
        let of = self.of;
        let level = (0..of.levels.len()).min_by(|&a, &b| (of.levels[a] - at.h).abs().total_cmp(&(of.levels[b] - at.h).abs())).unwrap_or(0);
        let row = at.row + of.up[level] * 32;
        let side = PANEL as usize;
        let mut c = self.plates[of.edge(level, (at.column / side) as i64, (row / side) as i64) as usize][row % side * side + at.column % side];
        // How far it is to where the deck drops away, and to what rises from it.
        let (mut drop, mut rise) = (f32::MAX, f32::MAX);
        for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7071, 0.7071), (-0.7071, 0.7071), (0.7071, -0.7071), (-0.7071, -0.7071f32)] {
            for k in 1..=16 {
                let d = k as f32;
                let h = height(at.x + dx * d, at.z + dz * d) - at.h;
                if h < -0.6 {
                    drop = drop.min(d);
                    break;
                }
                if h > 0.6 {
                    rise = rise.min(d);
                    break;
                }
            }
        }
        if drop < 13.0 {
            // Its rim: a kerb of heavy plate, bright along the edge, bolted.
            let (kerb, dark) = (steel.plates[0][3], steel.dark);
            let bolt = ((at.x + at.z).rem_euclid(16.0) < 2.0) && (6.0..8.0).contains(&drop);
            c = match drop {
                d if d < 2.0 => scale(mix(kerb, steel.bare, 0.55), 1.12),
                d if d < 10.0 => mix(scale(kerb, if bolt { 1.45 } else { 0.98 }), c, 0.2),
                d if d < 11.5 => dark,
                _ => c,
            };
        }
        if rise < 12.0 {
            c = if rise < 2.0 { scale(steel.dark, 1.2) } else { mix(c, scale(c, 0.55), smoothstep(12.0, 2.0, rise)) };
        }
        c
    }

    /// A wall `tall` high, `along` pixels on (it comes round every 128), `up` from its foot.
    fn wall(&self, along: f32, up: f32, tall: f32, light: f32, steel: &Steel) -> Rgb {
        let one = |a: f32, u: f32| wall(a.rem_euclid(128.0), u, tall, steel);
        let px = one(along, up);
        // Lit from the north-west: what faces along the wall towards it, and what lies on top of a ledge.
        let turn = (one(along + 0.8, up).high - one(along - 0.8, up).high) * 0.32 - (one(along, up + 0.7).high - one(along, up - 0.7).high) * 0.22;
        let streak = smoothstep(0.12, 0.5, ring(along / 4.0, up / 24.0, 32, steel.seed ^ 0x57)) * smoothstep(0.0, 0.8, 1.0 - up / tall.max(1.0)) * steel.rusty.min(1.0);
        let c = mix(px.paint, scale(steel.rust, 0.8), 0.5 * streak * (1.0 - px.glow));
        let k = (light * (1.0 + turn)).clamp(0.16, 1.5) * (0.78 + 0.22 * smoothstep(0.0, 14.0, up));
        [0, 1, 2].map(|i| lerp(c[i] * k, px.paint[i], px.glow))
    }

    /// A ramp: treads across it, its sides striped, arrows up its middle.
    fn ramp(&self, at: &At, lean: [f32; 2]) -> Rgb {
        let steel = &self.of.hull.steel;
        let side = self.of.built.block as f32 * 16.0;
        let across_x = lean[0].abs() > lean[1].abs();
        let (s, o) = if across_x { (at.x, at.z) } else { (at.z, at.x) };
        let mid = ((o + 8.0) / side).floor() * side + side / 2.0 - 8.0;
        let off = (o - mid).abs();
        let edge = (self.of.built.block as f32 / 4.0).max(3.0).floor() * 16.0 - off;
        let plate = scale(steel.plates[0][1], 0.95);
        if edge < 10.0 {
            let stripe = (s + o).rem_euclid(16.0) < 8.0;
            return if edge > 8.5 { steel.dark } else if stripe { scale(steel.stripe, 0.92) } else { scale(steel.dark, 1.3) };
        }
        let k = s.rem_euclid(8.0);
        let c = if k < 1.5 { scale(steel.plates[0][3], 1.1) } else if k < 3.0 { scale(steel.dark, 1.5) } else { plate };
        // (Pointing up it.)
        let up = if (if across_x { lean[0] } else { lean[1] }) > 0.0 { s } else { -s };
        if off < 30.0 && (up + off).rem_euclid(48.0) < 12.0 { mix(c, steel.mark, 0.55) } else { c }
    }

    /// The coolant: what lies in it, lit by the lamps along its edges.
    fn coolant(&self, at: &At, height: &impl Fn(f32, f32) -> f32) -> Rgb {
        let steel = &self.of.hull.steel;
        let sea = self.of.land.sea;
        let mut near = 48.0f32;
        for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7071, 0.7071), (-0.7071, 0.7071), (0.7071, -0.7071), (-0.7071, -0.7071f32)] {
            for k in 1..=12 {
                let d = k as f32 * 4.0;
                if height(at.x + dx * d, at.z + dz * d) >= sea {
                    near = near.min(d);
                    break;
                }
            }
        }
        let c = self.pool[at.row % POOL * POOL + at.column % POOL];
        let n = ring((at.column % 128) as f32 / 8.0, (at.row % 128) as f32 / 8.0, 16, steel.seed ^ 0x3c);
        let lit = smoothstep(44.0, 2.0, near + 9.0 * n);
        let edge = if near < 6.0 { 0.35 } else { 0.0 };
        mix(scale(c, 1.0 + 0.5 * lit), steel.coolant[0], (steel.gleam * lit + edge).min(0.9))
    }

    /// What stands on a deck, where (x, z) is of it: none on the deck round it.
    fn stands(&self, s: &Stands, at: &At, lean: [f32; 2], light: f32, height: &impl Fn(f32, f32) -> f32) -> Option<Rgb> {
        let steel = &self.of.hull.steel;
        let (w, d) = s.kind.size();
        let (x, z) = (at.x - s.x as f32 * 16.0, at.z - s.z as f32 * 16.0);
        let (wide, deep) = ((w as f32 - 1.0) * 16.0, (d as f32 - 1.0) * 16.0);
        let up = at.h - s.deck;
        let steep = lean[0].hypot(lean[1]);
        let (dx, dz) = (x - wide / 2.0, z - deep / 2.0);
        let (r, angle) = (dx.hypot(dz) / (wide / 2.0), dz.atan2(dx) / std::f32::consts::TAU);
        let roof = |x: f32, z: f32| {
            let (_, across, px) = self.roofs.iter().find(|k| k.0 == s.kind)?;
            let (x, z) = (x.floor(), z.floor());
            (x >= 0.0 && z >= 0.0 && x < wide && z < deep).then(|| px[z as usize * across + x as usize])
        };
        if up < 0.6 && up > -0.6 {
            return None;
        }
        let round = |bands: f32| {
            // Rings and seams, as a dome is plated.
            let (ring, seam) = ((r * bands).rem_euclid(1.0) * wide / 2.0 / bands, (angle * 16.0).rem_euclid(1.0) * r * wide / 16.0 * 3.1);
            let n = unit((r * bands) as i32, ((angle * 16.0).floor() as i32).rem_euclid(16), steel.seed ^ 0xd0);
            let c = scale(steel.plates[0][(n * 4.99) as usize], 0.92 + 0.2 * n);
            if ring < 1.6 || (seam < 1.6 && r > 0.16) { mix(c, steel.dark, 0.75) } else if ring < 3.0 || seam < 2.8 { mix(c, steel.bare, 0.35) } else { c }
        };
        Some(match s.kind {
            Kind::Well { .. } => {
                if steep > 0.25 && r < 0.86 {
                    // Down into the coolant, which lights it.
                    let k = smoothstep(self.of.land.sea + 26.0, self.of.land.sea, at.h);
                    let rib = (angle * 32.0).rem_euclid(1.0) < 0.2;
                    mix(scale(steel.wall[1], if rib { 1.2 } else { 0.8 } * light), scale(steel.coolant[0], 0.8), 0.6 * k * steel.gleam.max(0.3))
                } else if steep > 0.25 {
                    scale(steel.wall[0], light)
                } else {
                    // Its rim: lamps in it, striped along the pool.
                    let k = (angle * 24.0).rem_euclid(1.0);
                    if (k - 0.5).abs() < 0.07 && (0.84..0.90).contains(&r) { steel.lamp } else if r < 0.82 { if (angle * 48.0).rem_euclid(1.0) < 0.5 { steel.stripe } else { scale(steel.dark, 1.3) } } else { round(6.0) }
                }
            }
            Kind::Dome { .. } => {
                if r > 0.90 && (angle * 16.0).rem_euclid(1.0) < 0.16 && r < 0.96 { steel.lamp } else { scale(round(5.0), light) }
            }
            Kind::Silo { high, .. } => {
                if up > high * 0.98 {
                    let hub = r < 0.2;
                    scale(if hub { scale(steel.plates[0][3], 1.1) } else { round(3.0) }, light)
                } else {
                    let (foot, top) = (s.deck, s.deck + high);
                    self.wall((angle * 8.0 * 32.0).rem_euclid(128.0), at.h - foot, top - foot, light, steel)
                }
            }
            Kind::Pyramid { high, .. } if steep > 0.25 => {
                let along = if lean[0].abs() > lean[1].abs() { dz } else { dx };
                self.wall((along + 48.0).rem_euclid(128.0), up, high, light, steel)
            }
            _ if steep > 0.25 => {
                let along = if lean[0].abs() > lean[1].abs() { z } else { x };
                let (foot, top) = reach(at, lean, height);
                self.wall((along + 8.0).rem_euclid(128.0), at.h - foot, top - foot, light, steel)
            }
            _ => return roof(x, z),
        })
    }
}

/// A pixel of the art: the ground seen there, its column and row in the picture.
struct At {
    x: f32,
    z: f32,
    h: f32,
    column: usize,
    row: usize,
    white: f32,
}

/// What the coolant shows, [`POOL`] pixels square, its edges meeting: a floor of great plates, pipes and gratings
/// under it, dim and shifting, streaks of light on it.
fn pool(steel: &Steel) -> Vec<Rgb> {
    let (n, seed) = (POOL as i32, steel.seed ^ 0x9001);
    let [edge, deep] = steel.coolant;
    let high = |x: i32, y: i32| -> f32 {
        let (x, y) = (x.rem_euclid(n), y.rem_euclid(n));
        // A duct across it and one down it, ribbed.
        for (at, r, along, across) in [(52, 9, x, y), (152, 12, y, x)] {
            let d = (across - at).abs();
            if d < r {
                return 1.0 + ((r * r - d * d) as f32).sqrt() * 0.8 + if along % 32 < 4 { 1.6 } else { 0.0 };
            }
        }
        let (u, v) = (x % 64, y % 64);
        if u < 2 || v < 2 {
            return -3.0;
        }
        match (unit(x / 64, y / 64, seed) * 5.0) as u32 {
            // A grating, a hatch, slats, a bare plate.
            0 if (10..54).contains(&u) && (10..54).contains(&v) => if u % 8 < 3 || v % 8 < 3 { 0.6 } else { -4.0 },
            1 if ((u - 32).pow(2) + (v - 32).pow(2)) < 20 * 20 => if ((u - 32).pow(2) + (v - 32).pow(2)) < 16 * 16 { -2.0 } else { 1.6 },
            2 if (8..56).contains(&u) && (8..56).contains(&v) => if v % 10 < 5 { 1.0 } else { -1.6 },
            _ => 0.0,
        }
    };
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            // (Seen through what moves over it.)
            let (sx, sy) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let bend = |k: u32| (ring(sx * 16.0, sy * 16.0, 16, seed ^ k) * 2.6).round() as i32;
            let (bx, by) = (x + bend(1), y + bend(2));
            let lean = (high(bx - 1, by) - high(bx + 1, by)) * -0.62 + (high(bx, by - 1) - high(bx, by + 1)) * -0.36;
            let lie = (high(bx, by) * 0.008 + lean * 0.045).clamp(-0.22, 0.22);
            // Broad slow shades, and fine streaks lying south-west to north-east.
            let broad = ring(sx * 4.0, sy * 4.0, 4, seed ^ 3) * 0.6 + ring(sx * 8.0, sy * 8.0, 8, seed ^ 4) * 0.4;
            let streak = ring2((sx + sy) * 24.0, sy * 64.0, (24, 64), seed ^ 5);
            let glint = smoothstep(0.42, 0.75, streak) * smoothstep(-0.2, 0.5, broad);
            let c = mix(deep, edge, (0.16 + 0.16 * broad + 0.9 * lie).clamp(0.0, 0.7));
            mix(scale(c, 1.0 + 0.10 * broad), scale(edge, 1.25), 0.30 * glint)
        })
        .collect()
}

/// The heights a wall runs from and to, at a place on it.
fn reach(at: &At, lean: [f32; 2], height: &impl Fn(f32, f32) -> f32) -> (f32, f32) {
    let l = lean[0].hypot(lean[1]).max(1e-3);
    let (dx, dz) = (lean[0] / l, lean[1] / l);
    let (mut foot, mut top) = (at.h, at.h);
    for k in 1..=16 {
        let d = k as f32 * 3.0;
        let (a, b) = (height(at.x - dx * d, at.z - dz * d), height(at.x + dx * d, at.z + dz * d));
        if a < foot - 0.2 {
            foot = a;
        }
        if b > top + 0.2 {
            top = b;
        }
    }
    (foot, top)
}

/// The face of a wall: four bays of 32 pixels between ribs, storey over storey, a band along the top.
fn wall(a: f32, up: f32, tall: f32, steel: &Steel) -> Px {
    let (bay, pa) = ((a / 32.0) as i32 % 4, a.rem_euclid(32.0));
    let from_top = tall - up;
    let [light, dark] = steel.wall;
    let storey = (up / 32.0).floor();
    let su = up - storey * 32.0;
    let tone = 0.86 + 0.24 * unit(bay, storey as i32, steel.seed ^ 0xa11);
    let plain = Px { high: 0.0, paint: scale(light, tone), glow: 0.0 };
    if from_top < 4.5 {
        return Px { high: 2.0, paint: scale(steel.plates[0][3], 1.05), glow: 0.0 };
    }
    if from_top < 6.0 || up < 2.0 {
        return Px { high: -0.5, paint: steel.dark, glow: 0.0 };
    }
    if pa < 5.0 {
        let rivet = up.rem_euclid(7.0) < 1.6 && (pa - 2.5).abs() < 1.0;
        return Px { high: 2.6 * ((2.5 - (pa - 2.5).abs()) / 1.2).min(1.0) + if rivet { 0.8 } else { 0.0 }, paint: if rivet { steel.bare } else { scale(light, 0.96) }, glow: 0.0 };
    }
    let window = |x0: f32, x1: f32, y0: f32, y1: f32| (x0..x1).contains(&pa) && (y0..y1).contains(&su);
    match bay {
        0 if window(9.0, 28.5, 7.0, 24.0) => {
            let k = su.rem_euclid(4.0);
            Px { high: -0.6 * k, paint: if k > 2.2 { steel.dark } else { scale(dark, 1.15) }, glow: 0.0 }
        }
        1 => {
            let d = [12.0, 19.0, 26.0].iter().map(|c| (pa - c).abs()).fold(f32::MAX, f32::min);
            if d < 2.9 {
                let clamp = su.rem_euclid(14.0) < 2.0;
                Px { high: (8.5 - d * d).max(0.0).sqrt() + if clamp { 0.8 } else { 0.0 }, paint: if clamp { scale(dark, 1.1) } else { scale(steel.pipes[if (pa - 19.0).abs() < 3.0 { 0 } else { 1 }], 0.9) }, glow: 0.0 }
            } else {
                Px { high: -1.0, paint: dark, glow: 0.0 }
            }
        }
        2 if window(9.0, 29.0, 11.0, 18.0) => {
            let k = (pa - 9.0).rem_euclid(7.0);
            if (1.0..5.0).contains(&k) && (12.5..16.5).contains(&su) { Px { high: -1.0, paint: steel.lamp, glow: 1.0 } } else { Px { high: -0.6, paint: mix(steel.dark, steel.lamp, 0.16), glow: 0.0 } }
        }
        3 if window(9.0, 28.5, 6.0, 25.0) => {
            let e = (pa - 9.0).min(28.5 - pa).min(su - 6.0).min(25.0 - su);
            Px { high: -1.6 * (e / 1.2).min(1.0), paint: scale(dark, 1.25), glow: 0.0 }
        }
        _ if su < 1.0 && storey > 0.0 => Px { high: -0.8, paint: steel.dark, glow: 0.0 },
        _ => plain,
    }
}

/// The roof of what stands on a deck, as many pixels as its walls enclose.
fn roof(steel: &Steel, kind: Kind) -> Vec<Rgb> {
    let (w, d) = kind.size();
    let (w, d) = (w as i32 * 16 - 16, d as i32 * 16 - 16);
    let seed = steel.seed ^ hash(w, d, 0x600f);
    let mut s = Sheet::new(steel, 0, w, d);
    s.plating(s.whole(), 40, seed);
    let (cx, cy) = (w / 2, d / 2);
    match kind {
        Kind::Steps { .. } | Kind::Pyramid { .. } => {
            s.cap(cx as f32, cy as f32, 17.0, 0.5);
            for (x, y) in [(-26, -26), (26, -26), (-26, 26), (26, 26)] {
                s.lamp((cx + x) as f32, (cy + y) as f32, 2.4);
            }
        }
        Kind::Bunker { .. } => {
            // A row of housings along it, vents between.
            let long = w > d;
            for n in -1..=1 {
                let c = if long { (cx + n * 58, cy) } else { (cx, cy + n * 58) };
                let half = if n == 0 { 20 } else { 14 };
                if c.0 - half < 18 || c.1 - half < 18 || c.0 + half > w - 18 || c.1 + half > d - 18 {
                    continue;
                }
                let r = [c.0 - half, c.1 - half, c.0 + half, c.1 + half];
                s.block(r, 0.0, 7.0, 2.0, scale(steel.plates[0][3], 0.95));
                s.rivets(r, 7.0, seed);
                if n == 0 {
                    s.cap(c.0 as f32, c.1 as f32, 12.0, 7.0);
                } else {
                    let dark = steel.dark;
                    s.each([r[0] + 5, r[1] + 5, r[2] - 5, r[3] - 5], |x, _, p| {
                        if x as i32 % 4 < 2 {
                            (p.high, p.paint) = (4.5, dark);
                        }
                    });
                }
            }
            for (x, y) in [(22, 22), (w - 22, 22), (22, d - 22), (w - 22, d - 22)] {
                s.lamp(x as f32, y as f32, 2.4);
            }
        }
        _ => {}
    }
    s.lit(seed)
}

/// A metal map's tiles in TA's colours, and which of them each place shows.
pub fn tiles(laid: &Laid, hull: &Hull, seed: u32, palette: &ta_formats::image::Palette) -> (Vec<Box<[u8; 1024]>>, Vec<u32>) {
    let of = Laying::new(laid, hull, seed);
    let (tw, th) = (of.tw, of.th);
    let deck_of: Vec<Option<usize>> = (0..tw * th).into_par_iter().map(|i| of.deck_of(i % tw, i / tw)).collect();
    let panels: Vec<_> = (0..of.levels.len()).into_par_iter().map(|l| of.panels(l, &deck_of)).collect();
    let shows: Vec<Shows> = (0..tw * th)
        .into_par_iter()
        .map(|i| {
            let (tx, ty) = (i % tw, i / tw);
            if let Some(level) = deck_of[i] {
                let y = ty + of.up[level];
                if let Some(&(part, px, py, district)) = panels[level].get(&((tx / TILES) as i64, (y / TILES) as i64)) {
                    return Shows::Panel(part, px * TILES as u8 + (tx % TILES) as u8, py * TILES as u8 + (y % TILES) as u8, district as u8);
                }
                // (A deck's plating, where no whole panel lies.)
                return Shows::Panel(Part::Plates(0), (tx % TILES) as u8, (y % TILES) as u8, 0);
            }
            of.ground(tx, ty)
        })
        .collect();
    // Each once, in the order they first come.
    let mut number: FxHashMap<&Shows, u32> = FxHashMap::default();
    let mut first: Vec<usize> = Vec::new();
    let places: Vec<u32> = shows
        .iter()
        .enumerate()
        .map(|(i, s)| {
            *number.entry(s).or_insert_with(|| {
                first.push(i);
                first.len() as u32 - 1
            })
        })
        .collect();
    let mut wanted: Vec<(Part, u8)> = first.iter().filter_map(|&i| if let Shows::Panel(p, _, _, d) = &shows[i] { Some((*p, *d)) } else { None }).collect();
    wanted.sort_unstable();
    wanted.dedup();
    eprintln!("  {} places: {} tiles, {} of them of {} panels", places.len(), first.len(), first.iter().filter(|&&i| matches!(shows[i], Shows::Panel(..))).count(), wanted.len());
    let drawn: FxHashMap<(Part, u8), Vec<Rgb>> = wanted.par_iter().map(|&(p, d)| ((p, d), p.draw(&hull.steel, d as usize))).collect();
    let walls = Walls::new(&of);
    let paints = ta_mapart::tiles::PaletteLut::new(palette.colors, |i| (16..240).contains(&i) && !LAMPS.contains(&i));
    let lamps = ta_mapart::tiles::PaletteLut::new(palette.colors, |i| LAMPS.contains(&i));
    let order = super::share::scatter();
    let tiles = first
        .par_iter()
        .map(|&i| {
            let px: Vec<Rgb> = match &shows[i] {
                Shows::Panel(part, u, v, d) => {
                    let (sheet, side) = (&drawn[&(*part, *d)], (PANEL * part.panels()) as usize);
                    (0..1024).map(|k| sheet[(*v as usize * 32 + k / 32) * side + *u as usize * 32 + k % 32]).collect()
                }
                Shows::Ground(_) => walls.tile(i % tw, i / tw),
            };
            Box::new(std::array::from_fn(|k| if hull.steel.shines(px[k]) { lamps.nearest(px[k]) } else { paints.pick(px[k], order[k] as usize / 64) }))
        })
        .collect();
    (tiles, places)
}
