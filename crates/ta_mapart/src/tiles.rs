//! From painted ground to TA's tiles: a map holds its art as 32-pixel tiles, at most 65,536 of
//! them (a 16-bit index) and, to keep the game's tile atlas within reason, far fewer. The tiles of
//! a big map are many times that, so they are grouped: each tile is described by its colours at
//! 8-pixel blocks and along its edges (perceptual OKLab), tiles that look alike share one (the
//! member nearest the group's middle), and the threshold of "alike" is raised until the groups
//! fit most of the budget. Uniform ground shares widely; shores, cliffs and edges keep tiles of
//! their own. The rest of the budget goes to second versions of the biggest groups, so that wide
//! uniform ground is not one tile repeated in a grid. Shared tiles each carry a slightly
//! different tint, and placed blindly their steps at every tile edge drew the 32-pixel grid
//! over the ground: so every place then picks, among the tiles kept that look like it, the one
//! that meets its neighbours' as the painting does ([`stitch`]), each tile's edges settle to
//! the middle of the places showing it ([`settle`], [`shift`]), and again, a few times over.
//! Each tile kept is then dithered into TA's palette.

use rayon::prelude::*;
use rustc_hash::FxHashMap;

pub use crate::colour::{Colour, Exact, Portable, oklab, srgb};
use crate::wide;

/// A tile's description: its mean colour (OKLab); its layout, the colour of 4 x 4 blocks of
/// 8 x 8 pixels less that mean (the grain averaged out); its edges, the colour of the 4 pixels
/// along each side in four stretches of 8 (sides north, south, west, east: entry
/// `(side * 4 + stretch) * 3 + channel`); and its phase: where it lies in the repeat of the
/// art's fine texture (`noise::PERIOD`; 0 for art that does not repeat). Only tiles of one
/// phase are ever alike: their grain carries on across their edges as the painting's does.
#[derive(Clone, Copy)]
pub struct Desc {
    pub mean: [f32; 3],
    pub layout: [f32; 48],
    pub edge: [f32; 48],
    pub phase: u16,
}

/// The sides of a tile in [`Desc::edge`].
const NORTH: usize = 0;
const SOUTH: usize = 1;
const WEST: usize = 2;
const EAST: usize = 3;

/// A tile's description from its 32 x 32 colours (sRGB, row by row).
pub fn describe(pixels: &[[f32; 3]]) -> Desc {
    describe_in::<Exact>(pixels)
}

/// [`describe`] with the colours taken to OKLab as `C` takes them.
pub fn describe_in<C: Colour>(pixels: &[[f32; 3]]) -> Desc {
    let mut lab = pixels.to_vec();
    C::oklab_all(&mut lab);
    describe_lab(&lab)
}

/// [`describe`] of a tile whose colours are in OKLab already (32 x 32, row by row).
pub fn describe_lab(lab: &[[f32; 3]]) -> Desc {
    let mut mean = [0.0f32; 3];
    for c in lab {
        for k in 0..3 {
            mean[k] += c[k] / 1024.0;
        }
    }
    let mut layout = [0.0f32; 48];
    for by in 0..4 {
        for bx in 0..4 {
            let mut acc = [0.0f32; 3];
            for y in 0..8 {
                for x in 0..8 {
                    let c = lab[(by * 8 + y) * 32 + bx * 8 + x];
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                }
            }
            for k in 0..3 {
                layout[(by * 4 + bx) * 3 + k] = acc[k] / 64.0 - mean[k];
            }
        }
    }
    let mut edge = [0.0f32; 48];
    for stretch in 0..4 {
        for (side, at) in [(NORTH, 0usize), (SOUTH, 28), (WEST, 0), (EAST, 28)] {
            let mut acc = [0.0f32; 3];
            for along in 0..8 {
                for deep in 0..4 {
                    let (x, y) = if side == NORTH || side == SOUTH { (stretch * 8 + along, at + deep) } else { (at + deep, stretch * 8 + along) };
                    let c = lab[y * 32 + x];
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                }
            }
            for k in 0..3 {
                edge[(side * 4 + stretch) * 3 + k] = acc[k] / 32.0;
            }
        }
    }
    Desc { mean, layout, edge, phase: 0 }
}

/// How alike two tiles must be, at scale `k`: their means within a step (lightness, colour), their
/// layouts within a mean squared difference.
#[derive(Clone, Copy)]
struct Tolerance {
    light: f32,
    color: f32,
    layout: f32,
}

impl Tolerance {
    fn at(k: f32) -> Tolerance {
        Tolerance { light: 0.0022 * k, color: 0.0016 * k, layout: 0.00002 * k * k * 48.0 }
    }

    fn alike(&self, a: &Desc, b: &Desc) -> Option<f32> {
        self.alike_within(a, b, f32::INFINITY)
    }

    /// [`Tolerance::alike`], but `None` as soon as the likeness is sure to come out above
    /// `worst` (strictly: one equal to it is still given). What it gives is exactly what
    /// `alike` gives: the sum only grows as the layout's terms are added, so a part of it
    /// that is already above `worst` tells.
    fn alike_within(&self, a: &Desc, b: &Desc, worst: f32) -> Option<f32> {
        if a.phase != b.phase {
            return None;
        }
        let dl = (a.mean[0] - b.mean[0]).abs();
        let da = (a.mean[1] - b.mean[1]).abs();
        let db = (a.mean[2] - b.mean[2]).abs();
        if dl > self.light || da > self.color || db > self.color {
            return None;
        }
        let (light, color) = ((dl / self.light).powi(2), ((da + db) / self.color).powi(2));
        if light + color > worst {
            return None;
        }
        let mut s = 0.0;
        for (k, (x, y)) in a.layout.iter().zip(b.layout.iter()).enumerate() {
            s += (x - y) * (x - y);
            if s > self.layout {
                return None;
            }
            if k % 12 == 11 && s / self.layout + light + color > worst {
                return None;
            }
        }
        Some(s / self.layout + light + color)
    }

    /// [`Tolerance::alike_within`] of `a` (its marks `marks`) and each of the tiles of `b`, side by
    /// side: how unlike each is, or infinite; none where not one of them is alike within `worst`.
    /// (The same terms added in the same order for each, so the same numbers, to the bit. Their
    /// phases are the caller's to look at.)
    #[inline(always)]
    fn alike_eight(&self, a: &Desc, marks: &Marks, b: &Eight, worst: f32) -> Option<[f32; LANES]> {
        // Most are told by their marks.
        let reach = reach(worst);
        let (mut apart, mut colour) = ([0.0f32; LANES], [0.0f32; LANES]);
        for (k, (x, y)) in marks.iter().zip(&b.marks).enumerate() {
            for i in 0..LANES {
                let d = (x - y[i]).abs();
                if k == 1 {
                    colour[i] = d;
                } else {
                    let d = if k == 2 { d + colour[i] } else { d };
                    apart[i] += d * d;
                }
            }
        }
        if apart.iter().fold(true, |out, &d| out & (d > reach)) {
            return None;
        }
        let (mut light, mut color, mut s) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
        for i in 0..LANES {
            let dl = (a.mean[0] - b.mean[0][i]).abs();
            let da = (a.mean[1] - b.mean[1][i]).abs();
            let db = (a.mean[2] - b.mean[2][i]).abs();
            let (l, c) = (dl / self.light, (da + db) / self.color);
            (light[i], color[i]) = (l * l, c * c);
            // (One that is not alike starts, and so stays, infinitely unlike.)
            let out = (dl > self.light) | (da > self.color) | (db > self.color) | (light[i] + color[i] > worst);
            s[i] = if out { f32::INFINITY } else { 0.0 };
        }
        for (x, y) in a.layout.chunks_exact(12).zip(b.layout.chunks_exact(12)) {
            for (x, y) in x.iter().zip(y) {
                for i in 0..LANES {
                    let d = x - y[i];
                    s[i] += d * d;
                }
            }
            let mut any = false;
            for i in 0..LANES {
                any |= (s[i] <= self.layout) & (s[i] / self.layout + light[i] + color[i] <= worst);
            }
            if !any {
                return None;
            }
        }
        Some(std::array::from_fn(|i| if s[i] > self.layout { f32::INFINITY } else { s[i] / self.layout + light[i] + color[i] }))
    }

    /// `d`'s [`Marks`].
    fn marks(&self, d: &Desc) -> Marks {
        // How the lightness runs over the tile's 4 x 4 blocks: down it, across it, both, and from
        // its middle to its sides, each pattern a unit long and square to the others (so the
        // squares of the parts along them never come to more than the whole's).
        const LEVEL: [f32; 4] = [0.5; 4];
        const RISING: [f32; 4] = [-0.670_820_4, -0.223_606_8, 0.223_606_8, 0.670_820_4];
        const BENT: [f32; 4] = [0.5, -0.5, -0.5, 0.5];
        let part = |down: [f32; 4], across: [f32; 4]| -> f32 { (0..16).map(|i| d.layout[i * 3] * down[i / 4] * across[i % 4]).sum() };
        let step = self.layout.sqrt();
        [
            d.mean[0] / self.light,
            d.mean[1] / self.color,
            d.mean[2] / self.color,
            part(RISING, LEVEL) / step,
            part(LEVEL, RISING) / step,
            part(RISING, RISING) / step,
            part(BENT, LEVEL) / step,
            part(LEVEL, BENT) / step,
        ]
    }

    fn key(&self, d: &Desc) -> Key {
        let m = d.mean;
        (d.phase, (m[0] / self.light).floor() as i32, (m[1] / self.color).floor() as i32, (m[2] / self.color).floor() as i32)
    }
}

/// How many tiles are compared with one at once.
const LANES: usize = 8;

/// What tells most tiles apart at a glance: a tile's mean colour and the broadest of its layout, in
/// steps of a tolerance ([`Tolerance::marks`]). The sum of the squares of what two tiles' marks
/// are apart (the two of colour taken together first) is never more than how unlike the tiles
/// are, but for how numbers are rounded: see [`reach`].
type Marks = [f32; 8];

/// How far apart marks may be (squared, summed) of tiles no more unlike than `worst`: a little
/// further, for how marks are rounded (some 0.00003 of a step: marks are some hundreds of steps
/// at most).
#[inline(always)]
fn reach(worst: f32) -> f32 {
    worst * 1.001 + 0.0005
}

/// Up to [`LANES`] tiles, their descriptions side by side (the marks first: often all that is
/// looked at).
#[repr(C, align(64))]
struct Eight {
    marks: [[f32; LANES]; 8],
    mean: [[f32; LANES]; 3],
    layout: [[f32; LANES]; 48],
    /// How much of each is rock in strata.
    rock: [f32; LANES],
    /// Their numbers, and how many there are (the places left are infinitely far from any tile).
    who: [u32; LANES],
    count: usize,
}

impl Eight {
    const EMPTY: Eight = Eight { marks: [[f32::INFINITY; LANES]; 8], mean: [[f32::INFINITY; LANES]; 3], layout: [[0.0; LANES]; 48], rock: [f32::INFINITY; LANES], who: [u32::MAX; LANES], count: 0 };

    /// Puts tile `who` (`d`, its marks `marks`, showing `rock` of rock in strata) after those there.
    fn put(&mut self, d: &Desc, marks: &Marks, who: u32, rock: f32) {
        let i = self.count;
        for (lanes, v) in self.marks.iter_mut().zip(marks) {
            lanes[i] = *v;
        }
        for (lanes, v) in self.mean.iter_mut().zip(d.mean) {
            lanes[i] = v;
        }
        for (lanes, v) in self.layout.iter_mut().zip(d.layout) {
            lanes[i] = v;
        }
        (self.rock[i], self.who[i], self.count) = (rock, who, i + 1);
    }
}

/// Puts group `who`, begun by tile `d`, after those in `list`.
fn put(list: &mut Vec<Eight>, d: &Desc, marks: &Marks, who: u32) {
    if list.last().is_none_or(|last| last.count == LANES) {
        list.push(Eight::EMPTY);
    }
    list.last_mut().expect("one was put there").put(d, marks, who, 0.0);
}

/// Where a tile stands among others by its mean colour within a tolerance ([`Tolerance::key`]):
/// its phase, and its steps in lightness and colour. Tiles alike are at most a step apart in each.
type Key = (u16, i32, i32, i32);

/// Groups by where they stand, eight beside each other, in the order they were started.
#[derive(Default)]
struct Buckets(FxHashMap<Key, Vec<Eight>>);

impl Buckets {
    /// The groups `(dx, dy, dz)` steps from `key`.
    #[inline(always)]
    fn at(&self, key: Key, (dx, dy, dz): (i32, i32, i32)) -> &[Eight] {
        self.0.get(&(key.0, key.1 + dx, key.2 + dy, key.3 + dz)).map_or(&[], Vec::as_slice)
    }
}

/// How much rock in strata a tile must show to be kept whole, and the share of the budget such
/// tiles may take at most (the rockiest first) unless a map says otherwise.
const WHOLE_ROCK: f32 = 0.5;
pub const WHOLE_SHARE: f32 = 0.45;

/// Groups the tiles (`descs`; `rock`, how much of each is rock in strata) into at most `budget`
/// alike groups. Tiles of rock are kept whole, each its own (the rockiest, up to `whole_share` of
/// the budget): the description averages their strata and cracks away, so a striated cliff tile
/// looked like flat ground of its mean colour, and bands of cliff became a patchwork of blank
/// tiles. Returns each tile's group, each group's representative tile (indices into `descs`),
/// and the scale of the tolerance the groups settled on (see [`stitch`]).
pub fn group(descs: &[Desc], rock: &[f32], budget: usize, whole_share: f32) -> (Vec<u32>, Vec<u32>, f32) {
    let mut whole: Vec<u32> = (0..descs.len() as u32).filter(|&i| rock[i as usize] >= WHOLE_ROCK).collect();
    whole.sort_by(|&a, &b| rock[b as usize].total_cmp(&rock[a as usize]).then(a.cmp(&b)));
    whole.truncate((budget as f32 * whole_share) as usize);
    whole.sort_unstable();
    if whole.is_empty() {
        return group_alike(descs, budget);
    }
    let mut is_whole = vec![false; descs.len()];
    for &i in &whole {
        is_whole[i as usize] = true;
    }
    let rest: Vec<u32> = (0..descs.len() as u32).filter(|&i| !is_whole[i as usize]).collect();
    let rest_descs: Vec<Desc> = rest.iter().map(|&i| descs[i as usize]).collect();
    let (rest_assign, rest_reps, k) = group_alike(&rest_descs, budget - whole.len());
    let mut assign = vec![0u32; descs.len()];
    let mut reps: Vec<u32> = rest_reps.iter().map(|&r| rest[r as usize]).collect();
    for (j, &i) in rest.iter().enumerate() {
        assign[i as usize] = rest_assign[j];
    }
    for &i in &whole {
        assign[i as usize] = reps.len() as u32;
        reps.push(i);
    }
    log::info!("tiles of rock kept whole: {}", whole.len());
    (assign, reps, k)
}

/// Groups the tiles (`descs`) into at most `budget` alike groups (see [`group`]).
fn group_alike(descs: &[Desc], budget: usize) -> (Vec<u32>, Vec<u32>, f32) {
    // Three fifths of the budget for the groups (the tightest tolerance that fits), the rest for
    // versions of the biggest ones.
    let groups = (budget * 3 / 5).max(budget.min(1));
    let (mut lo, mut hi) = (0.5f32, 64.0f32);
    let mut best = None;
    for _ in 0..10 {
        let k = (lo * hi).sqrt();
        let (assign, reps) = greedy(descs, Tolerance::at(k), groups + 1);
        if reps.len() <= groups {
            best = Some((assign, reps, k));
            hi = k;
        } else {
            lo = k;
        }
    }
    let (assign, reps, k) = best.unwrap_or_else(|| {
        let k = hi * 4.0;
        let (a, r) = greedy(descs, Tolerance::at(k), usize::MAX);
        (a, r, k)
    });
    let tol = Tolerance::at(k);
    log::info!("tiles: {} -> {} (means within {:.4} light, {:.4} colour)", descs.len(), reps.len(), tol.light, tol.color);
    // Each group's representative: its member nearest the group's mean.
    let mut sums = vec![([0.0f32; 3], [0.0f32; 48]); reps.len()];
    let mut counts = vec![0u32; reps.len()];
    for (i, &g) in assign.iter().enumerate() {
        let s = &mut sums[g as usize];
        counts[g as usize] += 1;
        for k in 0..3 {
            s.0[k] += descs[i].mean[k];
        }
        for k in 0..48 {
            s.1[k] += descs[i].layout[k];
        }
    }
    let centres: Vec<Desc> = sums
        .iter()
        .zip(&counts)
        .map(|(s, &c)| {
            let c = c.max(1) as f32;
            Desc { mean: s.0.map(|v| v / c), layout: s.1.map(|v| v / c), edge: [0.0; 48], phase: 0 }
        })
        .collect();
    let centres: Vec<Desc> = centres.into_iter().zip(&reps).map(|(c, &r)| Desc { phase: descs[r as usize].phase, ..c }).collect();
    let wide = Tolerance::at(k * 4.0);
    let mut chosen: Vec<(f32, u32)> = vec![(f32::MAX, u32::MAX); reps.len()];
    for (i, &g) in assign.iter().enumerate() {
        let d = wide.alike(&descs[i], &centres[g as usize]).unwrap_or(f32::MAX / 2.0);
        if d < chosen[g as usize].0 {
            chosen[g as usize] = (d, i as u32);
        }
    }
    let reps: Vec<u32> = chosen.into_iter().zip(reps).map(|((_, i), first)| if i == u32::MAX { first } else { i }).collect();
    let (assign, reps) = versions(descs, assign, reps, budget);
    log::info!("tiles kept: {} (with versions of the biggest groups)", reps.len());
    (assign, reps, k)
}

/// How much a tile's edges may differ from the painting's, in steps across them (OKLab; about
/// the painting's own change over 4 pixels), and the weights of L, a and b (a step in colour
/// shows at a third of the size of one in lightness).
const SEAM_SIGMA: f32 = 0.004;
const SEAM_WEIGHT: [f32; 3] = [1.0, 3.0, 3.0];
/// The cost of showing the same tile as a neighbour (one tile repeated shows as a grid).
const REPEAT: f32 = 0.3;
/// The tiles a place may choose from (the most alike within three times the grouping's
/// tolerance), and how many times every place chooses again.
const CANDIDATES: usize = 64;
const WIDER: f32 = 3.0;
const SWEEPS: usize = 6;

/// A tile a place may take: how unlike the place's painting it is (lower, more alike) and its
/// number. Ordered by likeness, then by number: a total order, so the same tiles are chosen on
/// every computer, ties and all.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    e: f32,
    g: u32,
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.e.total_cmp(&other.e).then(self.g.cmp(&other.g))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Candidate {}

/// How much more rock in strata than its own painting a place's tile may show (see [`stitch`]).
const STRATA_MARGIN: f32 = 0.25;

/// The tiles kept of one phase, so laid out that those like a place are found without looking at
/// the rest: in eights of tiles whose marks are near each other, under a tree of the boxes round
/// their marks.
struct Tree {
    /// The boxes, eight side by side: one eight of them round all there are, then the eights of
    /// boxes in each of those, and so on down to the boxes round the eights of tiles.
    rows: Vec<Vec<Boxes>>,
    eights: Vec<Eight>,
}

/// The box round some tiles' marks, and the least rock in strata any of them shows.
#[derive(Clone, Copy)]
struct Bounds {
    low: Marks,
    high: Marks,
    rock: f32,
}

impl Bounds {
    const NONE: Bounds = Bounds { low: [f32::INFINITY; 8], high: [f32::NEG_INFINITY; 8], rock: f32::INFINITY };

    /// The box round some tiles (each its marks and its number).
    fn round(who: &[(Marks, u32)], rock: &[f32]) -> Bounds {
        who.iter().fold(Bounds::NONE, |b, (marks, g)| b.and(&Bounds { low: *marks, high: *marks, rock: rock[*g as usize] }))
    }

    /// The box round both.
    fn and(&self, other: &Bounds) -> Bounds {
        Bounds { low: std::array::from_fn(|k| self.low[k].min(other.low[k])), high: std::array::from_fn(|k| self.high[k].max(other.high[k])), rock: self.rock.min(other.rock) }
    }
}

/// Eight [`Bounds`] side by side (those there are none for infinitely far from everything).
struct Boxes {
    low: [[f32; LANES]; 8],
    high: [[f32; LANES]; 8],
    rock: [f32; LANES],
}

impl Boxes {
    fn of(them: &[Bounds]) -> Boxes {
        let at = |i: usize| them.get(i).unwrap_or(&Bounds::NONE);
        Boxes {
            low: std::array::from_fn(|k| std::array::from_fn(|i| at(i).low[k])),
            high: std::array::from_fn(|k| std::array::from_fn(|i| at(i).high[k])),
            rock: std::array::from_fn(|i| at(i).rock),
        }
    }

    /// How far `marks` are from each box, as marks are apart (see [`Marks`]); infinite where no
    /// tile in it is alike whatever.
    #[inline(always)]
    fn apart(&self, marks: &Marks) -> [f32; LANES] {
        let mut d = [[0.0f32; LANES]; 8];
        for k in 0..8 {
            for i in 0..LANES {
                let (below, above) = (self.low[k][i] - marks[k], marks[k] - self.high[k][i]);
                let past = if below > above { below } else { above };
                d[k][i] = if past > 0.0 { past } else { 0.0 };
            }
        }
        let mut out = [0.0f32; LANES];
        for i in 0..LANES {
            let layout = d[3][i] * d[3][i] + d[4][i] * d[4][i] + (d[5][i] * d[5][i] + d[6][i] * d[6][i]) + d[7][i] * d[7][i];
            let colour = d[1][i] + d[2][i];
            let far = (d[0][i] > ALIKE) | (d[1][i] > ALIKE) | (d[2][i] > ALIKE) | (layout > ALIKE);
            out[i] = if far { f32::INFINITY } else { layout + d[0][i] * d[0][i] + colour * colour };
        }
        out
    }
}

/// How far apart alike tiles' marks may be, a mark of colour and those of the layout (squared,
/// summed): a step, and a little for how they are rounded; and what no two alike tiles are ever
/// more unlike than.
const ALIKE: f32 = 1.001;
const MOST_UNLIKE: f32 = 6.5;

impl Tree {
    /// The tree of tiles `who` (each its marks and its number among `shown`), if there are any.
    fn of(mut who: Vec<(Marks, u32)>, shown: &[Desc], rock: &[f32]) -> Tree {
        // Halved over and over where their marks are furthest apart, the first half of each
        // filled whole.
        let mut size = who.len().next_power_of_two().max(LANES);
        while size > LANES {
            let half = size / 2;
            who.par_chunks_mut(size).for_each(|who| {
                if who.len() > half {
                    let b = Bounds::round(who, rock);
                    let widest = (0..8).max_by(|&i, &j| (b.high[i] - b.low[i]).total_cmp(&(b.high[j] - b.low[j]))).unwrap_or(0);
                    who.select_nth_unstable_by(half, |a, b| a.0[widest].total_cmp(&b.0[widest]).then(a.1.cmp(&b.1)));
                }
            });
            size = half;
        }
        let eights = who.par_chunks(LANES).with_min_len(64).map(|who| {
            let mut eight = Eight::EMPTY;
            for (marks, g) in who {
                eight.put(&shown[*g as usize], marks, *g, rock[*g as usize]);
            }
            eight
        }).collect();
        let mut boxes: Vec<Bounds> = who.par_chunks(LANES).with_min_len(64).map(|who| Bounds::round(who, rock)).collect();
        let mut rows = Vec::new();
        while rows.is_empty() || boxes.len() > 1 {
            rows.push(boxes.chunks(LANES).map(Boxes::of).collect());
            boxes = boxes.chunks(LANES).map(|b| b.iter().fold(Bounds::NONE, |a, b| a.and(b))).collect();
        }
        rows.reverse();
        Tree { rows, eights }
    }
}

/// The [`CANDIDATES`] most alike of the tiles met so far, more of them kept than that, to be cut
/// back once there are twice as many.
struct Best {
    found: [Candidate; 2 * CANDIDATES],
    count: usize,
    /// None less alike than this can be among them any more.
    worst: f32,
}

impl Best {
    #[inline(always)]
    fn meet(&mut self, c: Candidate) {
        self.found[self.count] = c;
        self.count += 1;
        if self.count == self.found.len() {
            self.cut();
        }
    }

    /// Keeps the most alike.
    fn cut(&mut self) {
        if self.count > CANDIDATES {
            let (_, last, _) = self.found[..self.count].select_nth_unstable(CANDIDATES - 1);
            self.worst = self.worst.min(last.e);
            self.count = CANDIDATES;
        }
    }
}

/// The tiles the places choose from in a round of the stitching.
struct Kept<'a> {
    shown: &'a [Desc],
    tol: Tolerance,
    /// Where each stands ([`Tolerance::key`]).
    keys: Vec<Key>,
    /// Those of each phase.
    trees: FxHashMap<u16, Tree>,
}

impl<'a> Kept<'a> {
    fn new(shown: &'a [Desc], rock: &[f32], tol: Tolerance) -> Kept<'a> {
        let mut of_phase: FxHashMap<u16, Vec<(Marks, u32)>> = FxHashMap::default();
        for (g, d) in shown.iter().enumerate() {
            of_phase.entry(d.phase).or_default().push((tol.marks(d), g as u32));
        }
        let trees = of_phase.into_par_iter().map(|(phase, who)| (phase, Tree::of(who, shown, rock))).collect();
        Kept { shown, tol, keys: shown.iter().map(|d| tol.key(d)).collect(), trees }
    }
}

wide! {
    /// The most alike to `d` (showing `rock` of rock in strata) of `kept`, none less alike than
    /// `within`.
    fn most_alike(kept: &Kept<'_>, d: &Desc, rock: f32, within: f32) -> Best {
        let mut best = Best { found: [Candidate { e: 0.0, g: 0 }; 2 * CANDIDATES], count: 0, worst: within.min(MOST_UNLIKE) };
        let Some(tree) = kept.trees.get(&d.phase) else { return best };
        let (marks, key) = (kept.tol.marks(d), kept.tol.key(d));
        // Into the nearest box first, so that the most alike are met early and the rest told apart
        // sooner; the others of its eight wait. (Which are found does not depend on the way there.)
        // Each that waits: how far it is, its row and its number there.
        let mut waiting = [(0.0f32, 0u32, 0u32); LANES * 11];
        let mut left = 1;
        while left > 0 {
            left -= 1;
            let (apart, row, n) = waiting[left];
            if apart > reach(best.worst) {
                continue;
            }
            if let Some(boxes) = tree.rows.get(row as usize) {
                let boxes = &boxes[n as usize];
                let apart = boxes.apart(&marks);
                let first = left;
                for i in 0..LANES {
                    if apart[i] <= reach(best.worst) && boxes.rock[i] <= rock + STRATA_MARGIN {
                        // (The nearest last, to be taken first.)
                        let mut at = left;
                        while at > first && waiting[at - 1].0 < apart[i] {
                            waiting[at] = waiting[at - 1];
                            at -= 1;
                        }
                        waiting[at] = (apart[i], row + 1, n * LANES as u32 + i as u32);
                        left += 1;
                    }
                }
                continue;
            }
            let eight = &tree.eights[n as usize];
            if let Some(e) = kept.tol.alike_eight(d, &marks, eight, best.worst) {
                for i in 0..LANES {
                    // (No tile of strata where there is none; and only those a step away at most in
                    // each of the key's.)
                    if e[i] <= best.worst && eight.rock[i] <= rock + STRATA_MARGIN && near(kept.keys[eight.who[i] as usize], key) {
                        best.meet(Candidate { e: e[i], g: eight.who[i] });
                    }
                }
            }
        }
        best.cut();
        best
    }
}

/// Whether two tiles stand a step apart at most.
#[inline(always)]
fn near(a: Key, b: Key) -> bool {
    a.0 == b.0 && (a.1 - b.1).abs() <= 1 && (a.2 - b.2).abs() <= 1 && (a.3 - b.3).abs() <= 1
}

/// The tiles a place (`d`, showing `rock` of rock in strata, and tile `own` now) may take, with
/// their likeness: the [`CANDIDATES`] most alike of the tiles `kept` (by likeness, then by
/// number), then its own tile if it is not among them (in the last one's place). Written to
/// `out`, the most alike first; how many, and how unlike the last that was found is (infinite
/// where all there are were taken). They are found sooner where about how unlike the last of
/// them is is known (`about`: a guess, no more; which they are does not depend on it).
fn place_candidates(kept: &Kept<'_>, d: &Desc, rock: f32, own: u32, about: f32, out: &mut [Candidate; CANDIDATES]) -> (usize, f32) {
    let mut best = most_alike(kept, d, rock, about);
    if best.count < CANDIDATES && about < MOST_UNLIKE {
        // (Too few within what was guessed: there may be more past it.)
        best = most_alike(kept, d, rock, f32::INFINITY);
    }
    let mut count = best.count;
    out[..count].copy_from_slice(&best.found[..count]);
    out[..count].sort_unstable();
    let last = if count == CANDIDATES { out[count - 1].e } else { f32::INFINITY };
    if !out[..count].iter().any(|c| c.g == own) {
        let e = kept.tol.alike(d, &kept.shown[own as usize]).unwrap_or(4.0);
        count = (count + 1).min(CANDIDATES);
        out[count - 1] = Candidate { e, g: own };
        out[..count].sort_unstable();
    }
    (count, last)
}

/// A tile's edges as the stitching reads them: the same place of each of the four sides together.
type Edges = [[f32; 4]; 12];

/// The side of a neighbour that meets each side of a tile: north's meets south's, west's east's.
const OPPOSITE: [usize; 4] = [SOUTH, NORTH, EAST, WEST];

/// What the places choose by, in a round of the stitching.
struct Choice<'a> {
    descs: &'a [Desc],
    width: usize,
    /// The edges of the tiles kept.
    edges: &'a [Edges],
    /// Each place's candidates, [`CANDIDATES`] to a place, and how many it has, the most alike
    /// first.
    candidates: &'a [Candidate],
    counts: &'a [u8],
}

impl Choice<'_> {
    /// The places north, south, west and east of place `i`, where there are any.
    #[inline(always)]
    fn round(&self, i: usize) -> [Option<usize>; 4] {
        let (x, z, rows) = (i % self.width, i / self.width, self.descs.len() / self.width);
        [(z > 0 && z - 1 < rows).then(|| i - self.width), (z + 1 < rows).then(|| i + self.width), (x > 0 && z < rows).then(|| i - 1), (x + 1 < self.width && z < rows).then(|| i + 1)]
    }
}

wide! {
    /// The places of row `z` on the colour `parity` of the checkerboard that take another tile
    /// than theirs (`assign`), and which: all of them looked at, or only those (`moved`) one of
    /// whose neighbours has taken another since (with the same neighbours a place chooses the
    /// same again).
    fn choose_row(by: &Choice<'_>, z: usize, parity: usize, assign: &[u32], moved: Option<&[bool]>) -> Vec<(u32, u32)> {
        let mut picks = Vec::new();
        let row = z * by.width;
        for i in (row + (z + parity) % 2..(row + by.width).min(by.descs.len())).step_by(2) {
            let round = by.round(i);
            if moved.is_some_and(|moved| !round.iter().flatten().any(|&j| moved[j])) {
                continue;
            }
            // Of each side: the neighbour's tile, its edge there, and the painting's step across.
            let painted = &by.descs[i];
            let (mut theirs, mut met, mut steps) = ([u32::MAX; 4], [[0.0f32; 4]; 12], [[0.0f32; 4]; 12]);
            for (side, j) in round.into_iter().enumerate() {
                let Some(j) = j else { continue };
                theirs[side] = assign[j];
                let (tile, beyond) = (&by.edges[assign[j] as usize], &by.descs[j]);
                for at in 0..12 {
                    met[at][side] = tile[at][OPPOSITE[side]];
                    steps[at][side] = painted.edge[side * 12 + at] - beyond.edge[OPPOSITE[side] * 12 + at];
                }
            }
            let there = round.map(|j| j.is_some());
            let mut best = (f32::INFINITY, assign[i]);
            for c in &by.candidates[i * CANDIDATES..][..by.counts[i] as usize] {
                // (The rest are less alike, and no seam makes up for that.)
                if c.e > best.0 {
                    break;
                }
                // The steps across the four edges, from the painting's; a little for a tile that
                // repeats a neighbour's.
                let tile = &by.edges[c.g as usize];
                let mut e = [0.0f32; 4];
                for at in 0..12 {
                    let w = SEAM_WEIGHT[at % 3];
                    for side in 0..4 {
                        let step = (tile[at][side] - met[at][side]) - steps[at][side];
                        e[side] += w * step * step;
                    }
                }
                let mut cost = 0.0;
                for side in 0..4 {
                    if there[side] {
                        if theirs[side] == c.g {
                            cost += REPEAT;
                        }
                        cost += e[side] / (12.0 * SEAM_SIGMA * SEAM_SIGMA);
                    }
                }
                let cost = c.e + cost;
                if cost.total_cmp(&best.0).then(c.g.cmp(&best.1)).is_lt() || best.0 == f32::INFINITY {
                    best = (cost, c.g);
                }
            }
            if best.1 != assign[i] {
                picks.push((i as u32, best.1));
            }
        }
        picks
    }
}

/// Picks the tile every place shows (`assign`, indices into `shown`, the tiles kept as they
/// will be drawn; the places, `descs`, a map `width` tiles wide, row by row) so that the tiles
/// meet as the painting does. A place's cost for a tile is how unlike its own painting the tile
/// is (as the grouping judges it, at `k`, its tolerance's scale, widened: the candidates are the
/// most alike within that), plus how far the steps in colour across its four edges, to the
/// tiles its neighbours show, are from the painting's steps there (so a step the painting has,
/// a shore, a cliff's crest, a forest's edge, stays, and one it has not, a tile's tint against
/// its neighbour's, goes), plus a little for repeating a neighbour's tile. Lowered place by
/// place on the two colours of a checkerboard in turn, each half reading only the other (the
/// outcome does not depend on the threads), a few times over. A place takes no tile showing
/// much more rock in strata than its painting (`rock`, per place, and `rock_shown`, per tile
/// shown): the description averages strata away, so a cliff's tile kept whole looked like
/// plain ground of its colour, and stood as a striped square on the flat. Returns how many
/// places changed their tile.
pub fn stitch(descs: &[Desc], shown: &[Desc], rock: &[f32], rock_shown: &[f32], assign: &mut [u32], width: usize, k: f32) -> usize {
    Stitcher::new(descs, rock, width, k).stitch(shown, rock_shown, assign)
}

/// [`stitch`], round after round over the same places: what one round found of how alike the
/// tiles are lets the next one find its own sooner (they change little).
pub struct Stitcher<'a> {
    descs: &'a [Desc],
    rock: &'a [f32],
    width: usize,
    tol: Tolerance,
    /// Each place's candidates and how many it has (see [`Choice`]), and how unlike the last of
    /// them was.
    candidates: Vec<Candidate>,
    counts: Vec<u8>,
    last: Vec<f32>,
}

impl<'a> Stitcher<'a> {
    pub fn new(descs: &'a [Desc], rock: &'a [f32], width: usize, k: f32) -> Stitcher<'a> {
        Stitcher {
            descs,
            rock,
            width: width.max(1),
            tol: Tolerance::at(k * WIDER),
            candidates: vec![Candidate { e: 0.0, g: 0 }; descs.len() * CANDIDATES],
            counts: vec![0; descs.len()],
            last: vec![f32::INFINITY; descs.len()],
        }
    }

    /// A round: [`stitch`].
    pub fn stitch(&mut self, shown: &[Desc], rock_shown: &[f32], assign: &mut [u32]) -> usize {
        let (descs, rock) = (self.descs, self.rock);
        let kept = Kept::new(shown, rock_shown, self.tol);
        // Each place's candidates (its present tile always among them), with their likeness.
        let places = self.candidates.as_chunks_mut::<CANDIDATES>().0.par_iter_mut().zip(&mut self.counts).zip(&mut self.last);
        places.enumerate().with_min_len(64).for_each(|(i, ((out, count), last))| {
            // (A little past where the last one was: enough for most, and soon told where not.)
            let (n, end) = place_candidates(&kept, &descs[i], rock[i], assign[i], *last * 1.1 + 0.01, out);
            (*count, *last) = (n as u8, end);
        });
        let edges: Vec<Edges> = shown.iter().map(|d| std::array::from_fn(|at| std::array::from_fn(|side| d.edge[side * 12 + at]))).collect();
        let by = Choice { descs, width: self.width, edges: &edges, candidates: &self.candidates, counts: &self.counts };
        let before = assign.to_vec();
        let rows = descs.len().div_ceil(self.width);
        let mut moved = vec![false; descs.len()];
        for half in 0..2 * SWEEPS {
            let since = (half >= 2).then_some(moved.as_slice());
            let picks: Vec<Vec<(u32, u32)>> = (0..rows).into_par_iter().map(|z| choose_row(&by, z, half % 2, assign, since)).collect();
            moved.fill(false);
            let mut any = false;
            for (i, g) in picks.into_iter().flatten() {
                assign[i as usize] = g;
                moved[i as usize] = true;
                any = true;
            }
            // (Neither colour of the checkerboard would move any more.)
            if !any && half > 0 {
                break;
            }
        }
        assign.iter().zip(&before).filter(|(a, b)| a != b).count()
    }
}

/// For every tile kept (`shown`), how far its edges are from those of the places showing it
/// (`descs`, `assign`): the mean of theirs less its own. A tile shifted by it ([`shift`]) meets
/// its neighbours with the steps the places it stands for have on average. Its middle, grain
/// and broad colour stay its own: pulled to the places' average, the middle of a tile shared
/// by unlike places would lose its contrast.
pub fn settle(descs: &[Desc], shown: &[Desc], assign: &[u32]) -> Vec<[f32; 48]> {
    // The places showing each tile, in their order (their edges are added up in it).
    let mut ends = vec![0usize; shown.len()];
    for &g in assign {
        ends[g as usize] += 1;
    }
    let mut end = 0;
    for e in &mut ends {
        end += *e;
        *e = end;
    }
    let mut places = vec![0u32; assign.len()];
    let mut next = ends.clone();
    for (i, &g) in assign.iter().enumerate().rev() {
        next[g as usize] -= 1;
        places[next[g as usize]] = i as u32;
    }
    shown
        .par_iter()
        .enumerate()
        .with_min_len(64)
        .map(|(g, own)| {
            let places = &places[next[g]..ends[g]];
            let mut sum = [0.0f64; 48];
            for &i in places {
                for (s, v) in sum.iter_mut().zip(&descs[i as usize].edge) {
                    *s += *v as f64;
                }
            }
            if places.is_empty() { [0.0; 48] } else { std::array::from_fn(|k| (sum[k] / places.len() as f64) as f32 - own.edge[k]) }
        })
        .collect()
}

/// Shifts a tile's colours (sRGB, 0 to 1, 32 x 32) so its edges change by `delta` (OKLab, as
/// [`Desc::edge`] and [`settle`] give it): in full over the 4 pixels along each side, fading
/// out 8 pixels in, and from the middle of each stretch along it to the next.
pub fn shift(pixels: &mut [[f32; 3]], delta: &[f32; 48]) {
    shift_in::<Exact>(pixels, delta)
}

/// [`shift`] with the colours taken to OKLab and back as `C` takes them.
pub fn shift_in<C: Colour>(pixels: &mut [[f32; 3]], delta: &[f32; 48]) {
    C::oklab_all(pixels);
    shift_lab(pixels, delta);
    C::srgb_all(pixels);
}

wide! {
    /// [`shift`] of a tile whose colours are in OKLab (32 x 32, row by row), kept so: a tile
    /// settled round after round is taken to OKLab and back once, not every round.
    pub fn shift_lab(lab: &mut [[f32; 3]], delta: &[f32; 48]) {
        // The change at each pixel along each side, and how much of it is left so many pixels in
        // from the side (its first pixel's middle half a pixel in).
        let (mut along, mut left) = ([[[0.0f32; 3]; 32]; 4], [0.0f32; 32]);
        for i in 0..32 {
            let at = i as f32 + 0.5;
            left[i] = 1.0 - ((at - 4.0) / 4.0).clamp(0.0, 1.0);
            let s = ((at - 4.0) / 8.0).clamp(0.0, 3.0);
            let s0 = (s.floor() as usize).min(2);
            let f = s - s0 as f32;
            for side in 0..4 {
                for k in 0..3 {
                    let (p, q) = (delta[(side * 4 + s0) * 3 + k], delta[(side * 4 + s0 + 1) * 3 + k]);
                    along[side][i][k] = p + (q - p) * f;
                }
            }
        }
        // (A row's 96 numbers side by side: what is left of the west's and the east's change at
        // each of them.)
        let (mut from_west, mut from_east) = ([0.0f32; 96], [0.0f32; 96]);
        for x in 0..32 {
            for k in 0..3 {
                (from_west[x * 3 + k], from_east[x * 3 + k]) = (left[x], left[31 - x]);
            }
        }
        let (north, south) = (along[NORTH].as_flattened(), along[SOUTH].as_flattened());
        for (y, row) in lab.as_chunks_mut::<32>().0.iter_mut().enumerate() {
            let row = row.as_flattened_mut();
            let (mut west, mut east) = ([[0.0f32; 3]; 32], [[0.0f32; 3]; 32]);
            west.fill(along[WEST][y]);
            east.fill(along[EAST][y]);
            let (west, east) = (west.as_flattened(), east.as_flattened());
            // The four sides', added in turn.
            for i in 0..96 {
                row[i] = row[i] + north[i] * left[y] + south[i] * left[31 - y] + west[i] * from_west[i] + east[i] * from_east[i];
            }
        }
    }
}

/// Drops the tiles no place shows (of `count`), renumbering the places' choices (`assign`).
/// Returns the old numbers of the tiles left, in the order of the places first showing them.
pub fn compact(assign: &mut [u32], count: usize) -> Vec<u32> {
    let mut new = vec![u32::MAX; count];
    let mut kept = Vec::new();
    for a in assign.iter_mut() {
        let g = *a as usize;
        if new[g] == u32::MAX {
            new[g] = kept.len() as u32;
            kept.push(g as u32);
        }
        *a = new[g];
    }
    kept
}

/// How the art of a map (`tile_map`: the tile at each place, `width` places a row; `tiles`: the
/// tiles' palette indices, `colors` the palette's) shows its tile grid: per OKLab channel, the
/// mean step in colour across tile edges (between the 4 pixels either side) over the mean step
/// across the middle of a tile at the same spacing. About 1 where tiles meet as seamlessly as
/// the painting runs inside them (TA's own maps measure 0.92 to 1.12).
pub fn blockiness(tile_map: &[u16], tiles: &[Box<[u8; 1024]>], colors: &[[u8; 3]; 256], width: usize) -> [f32; 3] {
    let lab: Vec<[f32; 3]> = colors.iter().map(|c| oklab(c.map(|v| v as f32 / 255.0))).collect();
    // Per tile: the mean colour of its 4-pixel strips: columns 0-3, 12-15, 16-19, 28-31, then
    // the same rows.
    let strips: Vec<[[f32; 3]; 8]> = tiles
        .par_iter()
        .map(|t| {
            let mut s = [[0.0f32; 3]; 8];
            for (k, from) in [0usize, 12, 16, 28].into_iter().enumerate() {
                for a in from..from + 4 {
                    for b in 0..32 {
                        let (col, row) = (lab[t[b * 32 + a] as usize], lab[t[a * 32 + b] as usize]);
                        for ch in 0..3 {
                            s[k][ch] += col[ch] / 128.0;
                            s[4 + k][ch] += row[ch] / 128.0;
                        }
                    }
                }
            }
            s
        })
        .collect();
    let width = width.max(1);
    let rows = tile_map.len() / width;
    let (mut edge, mut within) = ([0.0f64; 3], [0.0f64; 3]);
    for z in 0..rows {
        for x in 0..width {
            let a = &strips[tile_map[z * width + x] as usize];
            // East, then south: the far strip against the neighbour's near one, and the two
            // middle strips of this tile.
            for (next, far, near, mid_a, mid_b) in [((x + 1 < width).then(|| z * width + x + 1), 3, 0, 1, 2), ((z + 1 < rows).then(|| (z + 1) * width + x), 7, 4, 5, 6)] {
                let Some(j) = next else { continue };
                let b = &strips[tile_map[j] as usize];
                for ch in 0..3 {
                    edge[ch] += (a[far][ch] - b[near][ch]).abs() as f64;
                    within[ch] += (a[mid_a][ch] - a[mid_b][ch]).abs() as f64;
                }
            }
        }
    }
    std::array::from_fn(|ch| (edge[ch] / within[ch].max(1e-12)) as f32)
}

/// How different two tiles look, for picking versions (layout and mean, squared).
fn apart(a: &Desc, b: &Desc) -> f32 {
    let mut s = 0.0;
    for (x, y) in a.layout.iter().zip(b.layout.iter()) {
        s += (x - y) * (x - y);
    }
    s + (0..3).map(|k| (a.mean[k] - b.mean[k]).powi(2) * 48.0).sum::<f32>()
}

/// The biggest groups get more representatives, up to `budget` in all: up to eight each, the
/// members farthest apart (each has its own grain), every member then taking the nearest of its
/// group's (near ties broken by where it is, so uniform ground mixes them rather than repeating one
/// tile in a grid).
fn versions(descs: &[Desc], assign: Vec<u32>, reps: Vec<u32>, budget: usize) -> (Vec<u32>, Vec<u32>) {
    const BIG: usize = 16;
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); reps.len()];
    for (i, &g) in assign.iter().enumerate() {
        members[g as usize].push(i as u32);
    }
    let spare = budget.saturating_sub(reps.len());
    let total: usize = members.iter().filter(|m| m.len() >= BIG).map(|m| m.len()).sum();
    if spare == 0 || total == 0 {
        return (assign, reps);
    }
    let (mut assign, mut reps) = (assign, reps);
    let jitter = |i: u32| {
        let mut h = i.wrapping_mul(0x9E37_79B9) ^ 0x7F4A_7C15;
        h ^= h >> 16;
        h = h.wrapping_mul(0x85EB_CA6B);
        (h >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut left = spare;
    for (g, list) in members.iter().enumerate() {
        if list.len() < BIG || left == 0 {
            continue;
        }
        let extra = ((spare as f64 * list.len() as f64 / total as f64) as usize).min(7).min(list.len() / 8).min(left);
        if extra == 0 {
            continue;
        }
        left -= extra;
        // Farthest apart, from the group's own representative.
        let mut chosen = vec![reps[g]];
        let mut far: Vec<f32> = list.iter().map(|&i| apart(&descs[i as usize], &descs[reps[g] as usize])).collect();
        for _ in 0..extra {
            let Some((k, _)) = far.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { break };
            let pick = list[k];
            chosen.push(pick);
            for (j, &i) in list.iter().enumerate() {
                far[j] = far[j].min(apart(&descs[i as usize], &descs[pick as usize]));
            }
        }
        let ids: Vec<u32> = std::iter::once(g as u32)
            .chain(chosen[1..].iter().map(|&pick| {
                reps.push(pick);
                (reps.len() - 1) as u32
            }))
            .collect();
        // How far apart the versions are, so near ties are told apart by place alone.
        let scale = chosen.iter().map(|&a| apart(&descs[a as usize], &descs[chosen[0] as usize])).fold(1e-6f32, f32::max);
        for &i in list {
            let d = |c: u32| apart(&descs[i as usize], &descs[c as usize]) / scale;
            let best = (0..chosen.len()).min_by(|&a, &b| {
                let (da, db) = (d(chosen[a]) + 0.15 * jitter(i ^ (a as u32).wrapping_mul(0x632B_E5AB)), d(chosen[b]) + 0.15 * jitter(i ^ (b as u32).wrapping_mul(0x632B_E5AB)));
                da.total_cmp(&db)
            });
            assign[i as usize] = ids[best.unwrap_or(0)];
        }
    }
    (assign, reps)
}

/// The group a tile joins, as far as it has been looked for: how unlike it is, which of the 27
/// buckets round the tile's own holds it ([`IN_TURN`]), and its number. Of two equally unlike the
/// one in the earlier bucket is taken, of one bucket's the one started first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Joined {
    e: f32,
    step: usize,
    g: u32,
}

/// The 27 buckets round a tile's own in the order the grouping looks in them.
const IN_TURN: [(i32, i32, i32); 27] = {
    let mut out = [(0, 0, 0); 27];
    let mut n = 0;
    while n < 27 {
        out[n] = (n as i32 / 9 - 1, n as i32 / 3 % 3 - 1, n as i32 % 3 - 1);
        n += 1;
    }
    out
};

impl Joined {
    const NONE: Joined = Joined { e: f32::MAX, step: usize::MAX, g: u32::MAX };
}

wide! {
    /// The group in `buckets` tile `d` would join.
    fn joined(d: &Desc, tol: &Tolerance, buckets: &Buckets) -> Joined {
        let (key, marks) = (tol.key(d), tol.marks(d));
        let mut best = Joined::NONE;
        for (step, at) in IN_TURN.into_iter().enumerate() {
            for eight in buckets.at(key, at) {
                let Some(e) = tol.alike_eight(d, &marks, eight, best.e) else { continue };
                for i in 0..LANES {
                    if e[i] < best.e {
                        best = Joined { e: e[i], step, g: eight.who[i] };
                    }
                }
            }
        }
        best
    }
}

wide! {
    /// The group tile `d` joins, `best` so far, now that the groups `fresh` (their keys `keys`,
    /// their numbers from `first` on) have been started.
    fn joined_fresh(d: &Desc, tol: &Tolerance, fresh: &[Eight], keys: &[Key], first: u32, best: Joined) -> Joined {
        if fresh.is_empty() {
            return best;
        }
        let (key, marks) = (tol.key(d), tol.marks(d));
        let mut best = best;
        for eight in fresh {
            let Some(e) = tol.alike_eight(d, &marks, eight, best.e) else { continue };
            for i in 0..eight.count {
                if e[i] > best.e || e[i] >= f32::MAX {
                    continue;
                }
                // (Only the buckets round the tile's own are looked in, of its phase.)
                let other = keys[(eight.who[i] - first) as usize];
                if near(other, key) {
                    let (dx, dy, dz) = (other.1 - key.1, other.2 - key.2, other.3 - key.3);
                    let this = Joined { e: e[i], step: ((dx + 1) * 9 + (dy + 1) * 3 + dz + 1) as usize, g: eight.who[i] };
                    if this < best {
                        best = this;
                    }
                }
            }
        }
        best
    }
}

/// Tiles in order, each joining the most alike group within `tol` of it (looked for among groups
/// of a similar mean colour), or starting one. Gives up past `cap` groups. A stretch of tiles at a
/// time: every tile of it finds the group it would join among those there were before, all at
/// once, then, one after another, among the few started since: the same groups, one after another
/// from the start.
fn greedy(descs: &[Desc], tol: Tolerance, cap: usize) -> (Vec<u32>, Vec<u32>) {
    const STRETCH: usize = 2048;
    let mut buckets = Buckets::default();
    let mut reps: Vec<u32> = Vec::new();
    let mut assign = vec![0u32; descs.len()];
    let mut fresh: Vec<Eight> = Vec::new();
    let mut keys: Vec<Key> = Vec::new();
    for (n, stretch) in descs.chunks(STRETCH).enumerate() {
        let from = n * STRETCH;
        let found: Vec<Joined> = stretch.par_iter().with_min_len(16).map(|d| joined(d, &tol, &buckets)).collect();
        let first = reps.len() as u32;
        fresh.clear();
        keys.clear();
        for (i, (d, found)) in stretch.iter().zip(found).enumerate() {
            let to = joined_fresh(d, &tol, &fresh, &keys, first, found);
            if to.g != u32::MAX {
                assign[from + i] = to.g;
                continue;
            }
            let g = reps.len() as u32;
            reps.push((from + i) as u32);
            if reps.len() > cap {
                return (assign, reps);
            }
            put(&mut fresh, d, &tol.marks(d), g);
            keys.push(tol.key(d));
            assign[from + i] = g;
        }
        for (key, &r) in keys.iter().zip(&reps[first as usize..]) {
            let d = &descs[r as usize];
            put(buckets.0.entry(*key).or_default(), d, &tol.marks(d), assign[r as usize]);
        }
    }
    (assign, reps)
}

/// A 4 x 4 Bayer matrix: the order the pattern dithering takes its sixteen entries in.
pub const BAYER: [usize; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// The nearest palette entry (by OKLab) to every 6-bit-per-channel colour, using entries
/// `allowed` only.
pub struct PaletteLut {
    lut: Vec<u8>,
    pub colors: [[u8; 3]; 256],
    /// Each entry's colour from 0 to 1, and its place among them all by lightness (those as light
    /// as each other share one).
    shares: [[f32; 3]; 256],
    place: [u8; 256],
}

impl PaletteLut {
    pub fn new(colors: [[u8; 3]; 256], allowed: impl Fn(usize) -> bool) -> PaletteLut {
        Self::new_in::<Exact>(colors, allowed)
    }

    /// [`PaletteLut::new`] with the colours taken to OKLab as `C` takes them.
    pub fn new_in<C: Colour>(colors: [[u8; 3]; 256], allowed: impl Fn(usize) -> bool) -> PaletteLut {
        let entries: Vec<(usize, [f32; 3])> = (0..256).filter(|&i| allowed(i)).map(|i| (i, C::oklab(colors[i].map(|v| v as f32 / 255.0)))).collect();
        let lut = (0..64 * 64 * 64usize)
            .into_par_iter()
            .map(|k| {
                let c = [(k >> 12) & 63, (k >> 6) & 63, k & 63].map(|v| (v as f32 * 4.0 + 2.0) / 255.0);
                let l = C::oklab(c);
                let mut best = (f32::MAX, 0usize);
                for &(i, e) in &entries {
                    let d = (l[0] - e[0]).powi(2) + (l[1] - e[1]).powi(2) * 1.4 + (l[2] - e[2]).powi(2) * 1.4;
                    if d < best.0 {
                        best = (d, i);
                    }
                }
                best.1 as u8
            })
            .collect();
        let light = colors.map(|c| 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32);
        let mut lights = light.to_vec();
        lights.sort_unstable_by(f32::total_cmp);
        lights.dedup();
        PaletteLut { lut, colors, shares: colors.map(|c| c.map(|v| v as f32 / 255.0)), place: light.map(|l| lights.partition_point(|&other| other < l) as u8) }
    }

    #[inline]
    pub fn nearest(&self, c: [f32; 3]) -> u8 {
        let q = c.map(|v| ((v * 255.0).clamp(0.0, 255.0) as usize) >> 2);
        self.lut[(q[0] << 12) | (q[1] << 6) | q[2]]
    }

    /// A tile's colours (sRGB, 0 to 1) dithered into the palette by pattern dithering (Knoll's):
    /// each colour becomes a mix of sixteen palette entries whose average is that colour, ordered
    /// by lightness, and each pixel takes the entry its place in a 4 x 4 Bayer matrix picks. Every
    /// pixel is chosen alone, so a tile keeps its colour exactly on average (error diffusion lost
    /// some of it, differently tile by tile, which showed as squares) and the pattern runs on
    /// across tile edges, whichever tiles meet there.
    pub fn dither(&self, pixels: &[[f32; 3]]) -> [u8; 32 * 32] {
        let mut out = [0u8; 32 * 32];
        for y in 0..32 {
            for x in 0..32 {
                out[y * 32 + x] = self.pattern(pixels[y * 32 + x], x, y);
            }
        }
        out
    }

    /// The palette entry the pattern dithering (see `dither`) gives colour `c` (sRGB, 0 to 1) at
    /// pixel (`x`, `y`): chosen by its colour and its place alone, so a pixel of a picture that
    /// stays as it was keeps its entry (a twinkling painting's frames).
    pub fn pattern(&self, c: [f32; 3], x: usize, y: usize) -> u8 {
        self.pick(c, BAYER[(y % 4) * 4 + x % 4])
    }

    /// Entry `n` (0..16, by lightness) of the mix of sixteen palette entries that makes colour `c`.
    pub fn pick(&self, c: [f32; 3], n: usize) -> u8 {
        // (Each with its place by lightness, then its turn: those as light as each other stay in
        // the order they came.)
        let mut mix = [0u32; 16];
        let mut error = [0.0f32; 3];
        for (turn, slot) in mix.iter_mut().enumerate() {
            let attempt = [c[0] + error[0] * 0.75, c[1] + error[1] * 0.75, c[2] + error[2] * 0.75];
            let entry = self.nearest(attempt) as usize;
            *slot = (self.place[entry] as u32) << 16 | (turn as u32) << 8 | entry as u32;
            let p = self.shares[entry];
            for k in 0..3 {
                error[k] += c[k] - p[k];
            }
        }
        mix.sort_unstable();
        mix[n] as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alike_tiles_share_and_different_ones_do_not() {
        let flat = |c: [f32; 3]| describe(&vec![c; 1024]);
        let descs = vec![flat([0.3, 0.5, 0.2]), flat([0.301, 0.5, 0.2]), flat([0.8, 0.2, 0.2]), flat([0.3, 0.5, 0.201])];
        let (assign, reps, _) = group(&descs, &[0.0; 4], 4, WHOLE_SHARE);
        assert_eq!(reps.len(), 2);
        assert_eq!(assign[0], assign[1]);
        assert_eq!(assign[0], assign[3]);
        assert_ne!(assign[0], assign[2]);
    }

    #[test]
    fn only_tiles_of_one_phase_share() {
        // Four plain tiles alike in every way but their phase: two groups, by phase.
        let d = describe(&vec![[0.4, 0.4, 0.4]; 1024]);
        let descs: Vec<Desc> = [1u16, 2, 1, 2].iter().map(|&phase| Desc { phase, ..d }).collect();
        let (assign, reps, _) = group(&descs, &[0.0; 4], 4, WHOLE_SHARE);
        assert_eq!(assign[0], assign[2]);
        assert_eq!(assign[1], assign[3]);
        assert_ne!(assign[0], assign[1]);
        assert!(reps.iter().all(|&r| descs[r as usize].phase == descs[assign.iter().position(|&a| reps[a as usize] == r).unwrap()].phase));
    }

    #[test]
    fn tiles_of_rock_are_kept_whole() {
        // Six tiles alike in their description; the two of rock keep their own.
        let descs: Vec<Desc> = (0..6).map(|i| describe(&vec![[0.4 + i as f32 * 1e-4, 0.4, 0.4]; 1024])).collect();
        let rock = [0.0, 0.5, 0.0, 0.3, 0.0, 0.0];
        let (assign, reps, _) = group(&descs, &rock, 6, WHOLE_SHARE);
        assert_eq!(reps[assign[1] as usize], 1);
        assert_eq!(reps[assign[3] as usize], 3);
        assert!([0, 2, 4, 5].iter().all(|&i| assign[i] == assign[0]), "{assign:?}");
    }

    #[test]
    fn a_big_uniform_group_gets_versions_mixed_through_it() {
        // 400 tiles alike but for their grain: one group, then versions sharing it out.
        let descs: Vec<Desc> = (0..400).map(|i| describe(&vec![[0.4 + (i % 7) as f32 * 1e-4, 0.4, 0.4]; 1024])).collect();
        let (assign, reps, _) = group(&descs, &vec![0.0; descs.len()], 10, WHOLE_SHARE);
        assert!(reps.len() > 1 && reps.len() <= 10, "{}", reps.len());
        // Neighbours (in order) are not all the same tile.
        let same = assign.windows(2).filter(|w| w[0] == w[1]).count();
        assert!(same < 300, "{same} of 399 neighbours repeat");
    }

    #[test]
    fn dithering_keeps_a_tiles_colour_on_average() {
        // A palette of greys 16 apart: a grey between two of them comes out as their mix.
        let mut colors = [[0u8; 3]; 256];
        for (i, c) in colors.iter_mut().enumerate() {
            let v = ((i / 16) * 16) as u8;
            *c = [v, v, v];
        }
        let lut = PaletteLut::new(colors, |_| true);
        for grey in [0.31f32, 0.47, 0.52, 0.71] {
            let tile = lut.dither(&vec![[grey; 3]; 1024]);
            let mean = tile.iter().map(|&i| colors[i as usize][0] as f32 / 255.0).sum::<f32>() / 1024.0;
            assert!((mean - grey).abs() < 0.012, "{grey}: {mean}");
        }
    }

    /// The mean step in lightness across the edges between the tiles `shown` at the places of a
    /// map `width` tiles wide (`assign`).
    fn edge_steps(shown: &[Desc], assign: &[u32], width: usize) -> f32 {
        let rows = assign.len() / width;
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for z in 0..rows {
            for x in 0..width {
                let a = &shown[assign[z * width + x] as usize];
                for (next, side, opp) in [((x + 1 < width).then(|| z * width + x + 1), EAST, WEST), ((z + 1 < rows).then(|| (z + 1) * width + x), SOUTH, NORTH)] {
                    let Some(j) = next else { continue };
                    let b = &shown[assign[j] as usize];
                    for s in 0..4 {
                        sum += (a.edge[(side * 4 + s) * 3] - b.edge[(opp * 4 + s) * 3]).abs();
                        n += 1.0;
                    }
                }
            }
        }
        sum / n.max(1.0)
    }

    #[test]
    fn stitching_hides_the_tile_grid() {
        // Ground whose colour drifts smoothly, with grain, 40 x 40 tiles shared down to 80.
        let width = 40;
        let paint = |t: usize| -> Vec<[f32; 3]> {
            (0..1024)
                .map(|i| {
                    let (x, z) = (((t % width) * 32 + i % 32) as f32, ((t / width) * 32 + i / 32) as f32);
                    let grain = ((x * 12.9898 + z * 78.233).sin() * 43_758.547).fract() * 0.03;
                    let drift = (x / 300.0).sin() * 0.06 + (z / 410.0).cos() * 0.05;
                    [0.42 + drift + grain, 0.36 + drift * 0.8 + grain, 0.28 + drift * 0.5 + grain]
                })
                .collect()
        };
        let painted: Vec<Vec<[f32; 3]>> = (0..width * width).map(paint).collect();
        let descs: Vec<Desc> = painted.iter().map(|p| describe(p)).collect();
        let (mut assign, reps, k) = group(&descs, &vec![0.0; descs.len()], 80, WHOLE_SHARE);
        let mut kept: Vec<Vec<[f32; 3]>> = reps.iter().map(|&r| painted[r as usize].clone()).collect();
        let own: Vec<u32> = (0..descs.len() as u32).collect();
        let painting = edge_steps(&descs, &own, width);
        let before = edge_steps(&kept.iter().map(|p| describe(p)).collect::<Vec<_>>(), &assign, width);
        for _ in 0..4 {
            let shown: Vec<Desc> = kept.iter().map(|p| describe(p)).collect();
            stitch(&descs, &shown, &vec![0.0; descs.len()], &vec![0.0; shown.len()], &mut assign, width, k);
            for (p, d) in kept.iter_mut().zip(settle(&descs, &shown, &assign)) {
                shift(p, &d);
            }
        }
        let after = edge_steps(&kept.iter().map(|p| describe(p)).collect::<Vec<_>>(), &assign, width);
        assert!(after < before * 0.75 && after < painting * 1.6, "painting {painting:.5}, shared {before:.5}, stitched {after:.5}");
        // Compacted: the tiles shown, each once, numbered from 0.
        let distinct = assign.iter().collect::<std::collections::BTreeSet<_>>().len();
        let order = compact(&mut assign, kept.len());
        assert_eq!(order.len(), distinct);
        assert!(assign.iter().all(|&g| (g as usize) < order.len()));
    }

    #[test]
    fn plain_ground_takes_no_tile_of_strata() {
        // Plain places, and two tiles alike in their description (a cliff's, kept whole, its
        // strata averaged away): repeating the plain one costs, so the places would take turns
        // with the cliff's (as the strata's own places, here none, still may).
        let plain = describe(&vec![[0.4, 0.4, 0.4]; 1024]);
        let descs = vec![plain; 16];
        let shown = [plain, plain];
        let mut assign = vec![0u32; 16];
        let mut free = vec![0u32; 16];
        stitch(&descs, &shown, &[0.0; 16], &[0.0, 0.0], &mut free, 4, 4.0);
        assert!(free.contains(&1), "{free:?}");
        stitch(&descs, &shown, &[0.0; 16], &[0.0, 0.8], &mut assign, 4, 4.0);
        assert!(assign.iter().all(|&g| g == 0), "{assign:?}");
    }

    #[test]
    fn shifting_moves_a_tiles_edges() {
        let pixels: Vec<[f32; 3]> = (0..1024).map(|i| [0.3 + (i % 32) as f32 * 0.004, 0.25 + (i / 32) as f32 * 0.003, 0.2]).collect();
        let before = describe(&pixels);
        // Lighter along the second stretch of the east side.
        let mut delta = [0.0f32; 48];
        delta[(EAST * 4 + 1) * 3] = 0.02;
        let mut shifted = pixels.clone();
        shift(&mut shifted, &delta);
        let after = describe(&shifted);
        let east = (EAST * 4 + 1) * 3;
        assert!(after.edge[east] - before.edge[east] > 0.012, "{} -> {}", before.edge[east], after.edge[east]);
        // The west side and the tile's middle stay as they were.
        let west = (WEST * 4 + 1) * 3;
        assert!((after.edge[west] - before.edge[west]).abs() < 1e-4);
        // (Block (1, 1): the second block of the second row.)
        let middle = 5 * 3;
        assert!((after.layout[middle] + after.mean[0] - before.layout[middle] - before.mean[0]).abs() < 1e-4);
        // OKLab there and back.
        for c in [[0.0f32, 0.0, 0.0], [1.0, 1.0, 1.0], [0.8, 0.3, 0.1], [0.05, 0.2, 0.6]] {
            let back = srgb(oklab(c));
            assert!((0..3).all(|k| (back[k] - c[k]).abs() < 1e-3), "{c:?} -> {back:?}");
        }
    }

    /// The grouping, the stitching and what goes with them written down plainly, one tile after
    /// another, one number after another: what the quick ways must come to, to the bit.
    mod plainly {
        use super::*;

        type Buckets = FxHashMap<Key, Vec<u32>>;

        /// The buckets round one, in the order they are looked in.
        fn round(key: Key) -> impl Iterator<Item = Key> {
            (0..27).map(move |n| (key.0, key.1 + n / 9 - 1, key.2 + n / 3 % 3 - 1, key.3 + n % 3 - 1))
        }

        pub fn greedy(descs: &[Desc], tol: Tolerance, cap: usize) -> (Vec<u32>, Vec<u32>) {
            let (mut buckets, mut reps, mut assign) = (Buckets::default(), Vec::<u32>::new(), vec![0u32; descs.len()]);
            for (i, d) in descs.iter().enumerate() {
                let mut best = (f32::MAX, None);
                for g in round(tol.key(d)).filter_map(|key| buckets.get(&key)).flatten() {
                    if let Some(e) = tol.alike(d, &descs[reps[*g as usize] as usize])
                        && e < best.0
                    {
                        best = (e, Some(*g));
                    }
                }
                assign[i] = match best.1 {
                    Some(g) => g,
                    None => {
                        let g = reps.len() as u32;
                        reps.push(i as u32);
                        buckets.entry(tol.key(d)).or_default().push(g);
                        if reps.len() > cap {
                            return (assign, reps);
                        }
                        g
                    }
                };
            }
            (assign, reps)
        }

        pub fn buckets(shown: &[Desc], tol: &Tolerance) -> Buckets {
            let mut buckets = Buckets::default();
            for (g, d) in shown.iter().enumerate() {
                buckets.entry(tol.key(d)).or_default().push(g as u32);
            }
            buckets
        }

        /// Every alike tile, sorted by likeness then number, cut to [`CANDIDATES`]; the place's
        /// own put in the last one's place when not among them.
        pub fn candidates(d: &Desc, rock: f32, own: u32, shown: &[Desc], rock_shown: &[f32], tol: &Tolerance, buckets: &Buckets) -> Vec<Candidate> {
            let mut all: Vec<Candidate> = round(tol.key(d))
                .filter_map(|key| buckets.get(&key))
                .flatten()
                .filter(|&&g| rock_shown[g as usize] <= rock + STRATA_MARGIN)
                .filter_map(|&g| tol.alike(d, &shown[g as usize]).map(|e| Candidate { e, g }))
                .collect();
            all.sort();
            all.truncate(CANDIDATES);
            if !all.iter().any(|c| c.g == own) {
                all.truncate(CANDIDATES - 1);
                all.push(Candidate { e: tol.alike(d, &shown[own as usize]).unwrap_or(4.0), g: own });
                all.sort();
            }
            all
        }

        pub fn stitch(descs: &[Desc], shown: &[Desc], rock: &[f32], rock_shown: &[f32], assign: &mut [u32], width: usize, k: f32) -> usize {
            let tol = Tolerance::at(k * WIDER);
            let buckets = buckets(shown, &tol);
            let candidates: Vec<Vec<Candidate>> = (0..descs.len()).map(|i| candidates(&descs[i], rock[i], assign[i], shown, rock_shown, &tol, &buckets)).collect();
            let (before, rows) = (assign.to_vec(), descs.len() / width);
            let seams = |i: usize, g: u32, assign: &[u32]| -> f32 {
                let (x, z) = ((i % width) as i64, (i / width) as i64);
                let (tile, painted) = (&shown[g as usize], &descs[i]);
                let mut cost = 0.0;
                for (side, opp, nx, nz) in [(NORTH, SOUTH, x, z - 1), (SOUTH, NORTH, x, z + 1), (WEST, EAST, x - 1, z), (EAST, WEST, x + 1, z)] {
                    if nx < 0 || nz < 0 || nx >= width as i64 || nz >= rows as i64 {
                        continue;
                    }
                    let j = nz as usize * width + nx as usize;
                    if assign[j] == g {
                        cost += REPEAT;
                    }
                    let (tile_n, painted_n) = (&shown[assign[j] as usize], &descs[j]);
                    let mut e = 0.0;
                    for stretch in 0..4 {
                        for (ch, w) in SEAM_WEIGHT.iter().enumerate() {
                            let (a, b) = ((side * 4 + stretch) * 3 + ch, (opp * 4 + stretch) * 3 + ch);
                            let step = (tile.edge[a] - tile_n.edge[b]) - (painted.edge[a] - painted_n.edge[b]);
                            e += w * step * step;
                        }
                    }
                    cost += e / (12.0 * SEAM_SIGMA * SEAM_SIGMA);
                }
                cost
            };
            for half in 0..2 * SWEEPS {
                let picks: Vec<(usize, u32)> = (0..descs.len())
                    .filter(|&i| (i % width + i / width) % 2 == half % 2)
                    .filter_map(|i| candidates[i].iter().map(|c| (c.e + seams(i, c.g, assign), c.g)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|b| (i, b.1)))
                    .collect();
                for (i, g) in picks {
                    assign[i] = g;
                }
            }
            assign.iter().zip(&before).filter(|(a, b)| a != b).count()
        }

        pub fn settle(descs: &[Desc], shown: &[Desc], assign: &[u32]) -> Vec<[f32; 48]> {
            let (mut sums, mut counts) = (vec![[0.0f64; 48]; shown.len()], vec![0.0f64; shown.len()]);
            for (d, &g) in descs.iter().zip(assign) {
                for (s, v) in sums[g as usize].iter_mut().zip(&d.edge) {
                    *s += *v as f64;
                }
                counts[g as usize] += 1.0;
            }
            (0..shown.len()).map(|g| std::array::from_fn(|k| if counts[g] == 0.0 { 0.0 } else { (sums[g][k] / counts[g]) as f32 - shown[g].edge[k] })).collect()
        }

        /// The shift of pixel (x, y)'s colour (OKLab): the change near each side (`delta`), `a`
        /// pixels along it and `d` in from it, added in turn.
        pub fn shift(lab: &mut [f32; 3], delta: &[f32; 48], x: usize, y: usize) {
            let edge = |side: usize, a: f32, d: f32| -> [f32; 3] {
                let w = 1.0 - ((d - 4.0) / 4.0).clamp(0.0, 1.0);
                let s = ((a - 4.0) / 8.0).clamp(0.0, 3.0);
                let s0 = (s.floor() as usize).min(2);
                let f = s - s0 as f32;
                std::array::from_fn(|k| {
                    let (p, q) = (delta[(side * 4 + s0) * 3 + k], delta[(side * 4 + s0 + 1) * 3 + k]);
                    (p + (q - p) * f) * w
                })
            };
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            for c in [edge(NORTH, px, py), edge(SOUTH, px, 32.0 - py), edge(WEST, py, px), edge(EAST, py, 32.0 - px)] {
                for k in 0..3 {
                    lab[k] += c[k];
                }
            }
        }

        pub fn mix(lut: &PaletteLut, c: [f32; 3]) -> [u8; 16] {
            let lightness = |i: u8| {
                let c = lut.colors[i as usize];
                0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32
            };
            let (mut mix, mut error) = ([0u8; 16], [0.0f32; 3]);
            for slot in &mut mix {
                let i = lut.nearest(std::array::from_fn(|k| c[k] + error[k] * 0.75));
                *slot = i;
                for k in 0..3 {
                    error[k] += c[k] - lut.colors[i as usize][k] as f32 / 255.0;
                }
            }
            mix.sort_by(|&a, &b| lightness(a).total_cmp(&lightness(b)));
            mix
        }
    }

    /// Numbers from 0 to 1, the same every time.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
    }

    /// `n` tiles as a map has them: colours drifting from one to the next, a few layouts, a
    /// little grain; every so many a copy of one before it (so that likenesses tie), of `phases`
    /// phases.
    fn ground(n: usize, phases: u16, dice: &mut Dice) -> Vec<Desc> {
        let mut tiles: Vec<Desc> = Vec::with_capacity(n);
        for i in 0..n {
            if i > 0 && dice.next() < 0.2 {
                tiles.push(tiles[(dice.next() * i as f32) as usize % i]);
                continue;
            }
            let t = i as f32 / 97.0;
            let mean = [0.42 + 0.05 * t.sin() + 0.004 * dice.next(), 0.01 * (t * 0.7).cos() + 0.002 * dice.next(), 0.02 + 0.01 * (t * 0.3).sin() + 0.002 * dice.next()];
            let (kind, much) = ((dice.next() * 5.0) as usize, 0.03 * dice.next());
            let layout = std::array::from_fn(|k| {
                let (x, y, light) = ((k / 3 % 4) as f32 - 1.5, (k / 12) as f32 - 1.5, if k % 3 == 0 { 1.0 } else { 0.15 });
                much * light * [0.0, x, y, x * y, x - y][kind] * 0.4 + 0.002 * (dice.next() - 0.5)
            });
            let edge = std::array::from_fn(|k| mean[k % 3] + 0.02 * (dice.next() - 0.5));
            tiles.push(Desc { mean, layout, edge, phase: (dice.next() * phases as f32) as u16 });
        }
        tiles
    }

    fn bits(d: &[[f32; 48]]) -> Vec<[u32; 48]> {
        d.iter().map(|d| d.map(f32::to_bits)).collect()
    }

    /// Tiles group as they do one after another, however few or many groups that makes: also
    /// where it gives up.
    #[test]
    fn tiles_group_as_they_do_one_after_another() {
        let mut dice = Dice(0x51ed_270b);
        for phases in [1, 3] {
            let descs = ground(7_000, phases, &mut dice);
            for (k, cap) in [(0.6, usize::MAX), (2.0, usize::MAX), (6.0, usize::MAX), (20.0, usize::MAX), (2.0, 300)] {
                let (quick, plain) = (greedy(&descs, Tolerance::at(k), cap), plainly::greedy(&descs, Tolerance::at(k), cap));
                assert!(quick == plain, "{phases} phases at {k}: {} groups, {} one after another", quick.1.len(), plain.1.len());
                assert!(cap == usize::MAX || quick.1.len() == cap + 1, "it gives up: {}", quick.1.len());
            }
        }
        // Plain tiles whose colours stand on a grid: most lie as far from one group as from others.
        let plain = Desc { mean: [0.0; 3], layout: [0.0; 48], edge: [0.0; 48], phase: 0 };
        let grid: Vec<Desc> = (0..6_000)
            .map(|_| {
                let mut at = |step: f32| (dice.next() * 12.0).floor() * step;
                Desc { mean: [0.25 + at(1.0 / 512.0), at(1.0 / 1024.0), at(1.0 / 1024.0)], ..plain }
            })
            .collect();
        for k in [1.0, 2.0] {
            assert!(greedy(&grid, Tolerance::at(k), usize::MAX) == plainly::greedy(&grid, Tolerance::at(k), usize::MAX), "at {k}");
        }
    }

    /// A place's candidates are the most alike of the tiles there are, ties and all, whatever was
    /// guessed of how unlike the last of them is.
    #[test]
    fn a_places_candidates_are_the_most_alike_ties_and_all() {
        let mut dice = Dice(0x2f6e_2b1d);
        let places = ground(60, 2, &mut dice);
        let many = ground(3_000, 2, &mut dice);
        // (Forty tiles over and over: the last of the most alike are always as alike as others.)
        let over: Vec<Desc> = (0..3_000).map(|_| many[(dice.next() * 40.0) as usize * 70]).collect();
        let rock_shown: Vec<f32> = (0..3_000).map(|i| if i % 11 == 0 { 0.9 } else { 0.0 }).collect();
        let (mut whole, mut few) = (0, 0);
        for (shown, k) in [(&many, 1.0f32), (&many, 3.0), (&many, 9.0), (&over, 3.0), (&over, 9.0)] {
            let tol = Tolerance::at(k * WIDER);
            let (kept, buckets) = (Kept::new(shown, &rock_shown, tol), plainly::buckets(shown, &tol));
            for (i, d) in places.iter().enumerate() {
                let (rock, own) = ([0.1, 0.8][i % 2], (dice.next() * shown.len() as f32) as u32);
                let plain = plainly::candidates(d, rock, own, shown, &rock_shown, &tol, &buckets);
                let last = plain.last().unwrap().e;
                for about in [f32::INFINITY, 0.0, last * 0.5, last, last * 1.1 + 0.01] {
                    let mut out = [Candidate { e: 0.0, g: 0 }; CANDIDATES];
                    let (n, _) = place_candidates(&kept, d, rock, own, about, &mut out);
                    let same = n == plain.len() && out[..n].iter().zip(&plain).all(|(a, b)| a.g == b.g && a.e.to_bits() == b.e.to_bits());
                    assert!(same, "at {k}, place {i}, guessed {about}: {:?} for {plain:?}", &out[..n]);
                }
                if plain.len() == CANDIDATES { whole += 1 } else { few += 1 }
            }
        }
        assert!(whole > 20 && few > 20, "places with more alike tiles than are kept, and with fewer: {whole}, {few}");
    }

    /// Round after round, the places take the tiles they would were every place to look at every
    /// tile, and every half of every sweep at every place.
    #[test]
    fn rounds_of_stitching_come_to_what_they_do_plainly() {
        let mut dice = Dice(0x7a3c_9f05);
        // (Its last row not whole.)
        let (width, n, k) = (61, 2_500, 1.5);
        let descs = ground(n, 1, &mut dice);
        let (mut assign, reps) = greedy(&descs, Tolerance::at(k), usize::MAX);
        assert!((150..2_000).contains(&reps.len()), "{} tiles", reps.len());
        let rock: Vec<f32> = (0..n).map(|_| if dice.next() < 0.2 { 0.6 } else { 0.0 }).collect();
        let rock_shown: Vec<f32> = reps.iter().map(|&r| rock[r as usize]).collect();
        let mut shown: Vec<Desc> = reps.iter().map(|&r| descs[r as usize]).collect();
        let mut stitcher = Stitcher::new(&descs, &rock, width, k);
        for round in 0..5 {
            let mut plain = assign.clone();
            let changed = plainly::stitch(&descs, &shown, &rock, &rock_shown, &mut plain, width, k);
            let once = &mut assign.clone();
            assert_eq!(stitch(&descs, &shown, &rock, &rock_shown, once, width, k), changed);
            assert_eq!(stitcher.stitch(&shown, &rock_shown, &mut assign), changed);
            assert!(changed > if round == 0 { 200 } else { 0 }, "round {round} moves {changed}");
            assert!(*once == plain, "round {round}, on its own");
            assert!(assign == plain, "round {round}, after those before it");
            let deltas = settle(&descs, &shown, &assign);
            assert!(bits(&deltas) == bits(&plainly::settle(&descs, &shown, &assign)), "round {round}: the edges' changes");
            for (d, delta) in shown.iter_mut().zip(&deltas) {
                for i in 0..48 {
                    d.edge[i] += delta[i];
                    d.layout[i] += delta[i] * 0.1;
                }
                for i in 0..3 {
                    d.mean[i] += delta[i] * 0.1;
                }
            }
        }
    }

    /// A tile's rows shifted whole are its pixels shifted one by one; and a colour's mix is
    /// sorted as its entries' lightness has it, those as light as each other as they came.
    #[test]
    fn rows_shift_as_pixels_do_and_mixes_sort_as_they_did() {
        let mut dice = Dice(0x0c4d_11e7);
        for _ in 0..40 {
            let mut lab: Vec<[f32; 3]> = (0..1024).map(|_| [dice.next(), dice.next() - 0.5, dice.next() - 0.5]).collect();
            let delta: [f32; 48] = std::array::from_fn(|_| (dice.next() - 0.5) * 0.1);
            let mut plain = lab.clone();
            for (i, c) in plain.iter_mut().enumerate() {
                plainly::shift(c, &delta, i % 32, i / 32);
            }
            shift_lab(&mut lab, &delta);
            assert!(lab.iter().zip(&plain).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)));
        }
        // (A palette with greys twice over.)
        let mut colors: [[u8; 3]; 256] = std::array::from_fn(|_| std::array::from_fn(|_| (dice.next() * 256.0) as u8));
        for i in 0..64 {
            (colors[i], colors[i + 64]) = ([i as u8 * 4; 3], [i as u8 * 4; 3]);
        }
        for lut in [PaletteLut::new(colors, |_| true), PaletteLut::new_in::<Portable>(colors, |i| i >= 32)] {
            for _ in 0..3_000 {
                let c = std::array::from_fn(|_| dice.next() * 1.1);
                let plain = plainly::mix(&lut, c);
                assert_eq!(std::array::from_fn(|n| lut.pick(c, n)), plain, "{c:?}");
            }
        }
        // (Two colours exactly as light as each other, and one between them.)
        (colors[100], colors[200]) = ([20, 27, 92], [68, 20, 20]);
        let lut = PaletteLut::new(colors, |i| i == 100 || i == 200);
        assert_eq!(lut.place[100], lut.place[200]);
        let c = [44.0 / 255.0, 23.5 / 255.0, 56.0 / 255.0];
        let plain = plainly::mix(&lut, c);
        assert!(plain.contains(&100) && plain.contains(&200), "{plain:?}");
        assert_eq!(std::array::from_fn(|n| lut.pick(c, n)), plain);
    }
}
