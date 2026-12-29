//! What is built in space: gantries across the void from rock to rock, each a level deck that runs straight (along the
//! map's axes or aslant, so that its edges are straight as the game draws them too), and the platforms the bases
//! stand on. Where a gantry goes is looked for: of all the straight ways between two rocks on which both have room
//! for its whole width, the one that is short and near where it is wanted.

use super::field::Field;
use super::noise::{lerp, smoothstep};
use super::terrain::{Sym, label_regions};

/// How many vertices of the ground a gantry along the axes is wide: its deck is level over one cell less.
pub const WIDE: i64 = 10;
/// How many steps across the diagonal one that runs aslant reaches either side of its middle.
const ASLANT: i64 = 6;
/// How steep the roads from a gantry onto its rocks are (units a cell).
const ROAD_RISE: f32 = 5.0;
/// How near one another gantries may lie (cells between their middle lines).
const APART: f32 = 16.0;

/// Which way a gantry runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Run {
    East,
    South,
    SouthEast,
    NorthEast,
}

impl Run {
    pub const ALL: [Run; 4] = [Run::East, Run::South, Run::SouthEast, Run::NorthEast];

    fn aslant(self) -> bool {
        matches!(self, Run::SouthEast | Run::NorthEast)
    }

    /// Along it, a unit vector (east, south).
    pub fn along(self) -> (f32, f32) {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Run::East => (1.0, 0.0),
            Run::South => (0.0, 1.0),
            Run::SouthEast => (D, D),
            Run::NorthEast => (D, -D),
        }
    }

    /// How far a step along it goes (pixels), and how many steps its deck's pattern takes to come round again
    /// (a whole number of tiles both ways).
    pub fn step(self) -> (f32, i64) {
        if self.aslant() { (16.0 * std::f32::consts::FRAC_1_SQRT_2, 8) } else { (16.0, 4) }
    }

    /// How far its deck reaches either side of its middle line (pixels).
    pub fn half(self) -> f32 {
        if self.aslant() { ASLANT as f32 * 16.0 * std::f32::consts::FRAC_1_SQRT_2 } else { (WIDE - 1) as f32 * 8.0 }
    }

    /// The vertices of line `line` at step `t` along it.
    fn across(self, line: i64, t: i64) -> impl Iterator<Item = (i64, i64)> {
        let wide = if self.aslant() { -ASLANT..ASLANT + 1 } else { 0..WIDE };
        wide.filter_map(move |k| match self {
            Run::East => Some((t, line + k)),
            Run::South => Some((line + k, t)),
            // (Every other one lies on a vertex, the rest at the steps between.)
            Run::SouthEast => ((t + line + k) % 2 == 0).then(|| ((t + line + k) / 2, (t - line - k) / 2)),
            Run::NorthEast => ((t + line + k) % 2 == 0).then(|| ((line + k + t) / 2, (line + k - t) / 2)),
        })
    }

    /// The middle of line `line` at step `t` (pixels).
    fn middle(self, line: i64, t: i64) -> (f32, f32) {
        let (l, t) = (line as f32, t as f32);
        match self {
            Run::East => (t * 16.0, l * 16.0 + self.half()),
            Run::South => (l * 16.0 + self.half(), t * 16.0),
            Run::SouthEast => ((t + l) * 8.0, (t - l) * 8.0),
            Run::NorthEast => ((l + t) * 8.0, (l - t) * 8.0),
        }
    }

    /// The lines and the steps of a map of `w` x `h` vertices.
    fn over(self, w: i64, h: i64) -> (std::ops::Range<i64>, std::ops::Range<i64>) {
        match self {
            Run::East => (0..h - WIDE + 1, 0..w),
            Run::South => (0..w - WIDE + 1, 0..h),
            Run::SouthEast => (1 - h..w, 0..w + h - 1),
            Run::NorthEast => (0..w + h - 1, 1 - h..w),
        }
    }

    /// `line` and step `t` turned half round the map's middle.
    fn twin(self, line: i64, t: i64, w: i64, h: i64) -> (i64, i64) {
        match self {
            Run::East => (h - WIDE - line, w - 1 - t),
            Run::South => (w - WIDE - line, h - 1 - t),
            Run::SouthEast => (w - h - line, w + h - 2 - t),
            Run::NorthEast => (w + h - 2 - line, w - h - t),
        }
    }
}

/// A gantry: its deck's middle line from end to end (pixels: east, south), and its height.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub run: Run,
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub level: f32,
}

impl Span {
    pub fn length(&self) -> f32 {
        (self.to.0 - self.from.0).hypot(self.to.1 - self.from.1)
    }
}

/// A platform on a rock: a square of so many cells, its corners cut off, its north-west corner and its height.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: usize,
    pub z: usize,
    pub cells: usize,
    pub level: f32,
}

impl Pad {
    /// How far inside its edge (pixels) the point (x, z) lies (pixels; less than 0: outside).
    pub fn inside(&self, x: f32, z: f32) -> f32 {
        let side = self.cells as f32 * 16.0;
        let (a, b) = (x - self.x as f32 * 16.0, z - self.z as f32 * 16.0);
        let (a, b) = (a.min(side - a), b.min(side - b));
        // (A corner's cut runs a panel along either side.)
        a.min(b).min((a + b - 128.0) * std::f32::consts::FRAC_1_SQRT_2)
    }
}

/// A straight way across the void: from the last step on rock `rocks.0` to the first on rock `rocks.1`.
#[derive(Clone, Copy, Debug)]
struct Crossing {
    run: Run,
    line: i64,
    from: i64,
    to: i64,
    rocks: (u32, u32),
}

impl Crossing {
    fn ends(&self) -> [(f32, f32); 2] {
        [self.run.middle(self.line, self.from), self.run.middle(self.line, self.to)]
    }

    fn length(&self) -> f32 {
        (self.to - self.from) as f32 * self.run.step().0
    }

    /// Which of two that are equally dear comes first.
    fn order(&self) -> (Run, i64, i64) {
        (self.run, self.line, self.from)
    }

    /// Whether it is its own twin.
    fn alone(&self, w: i64, h: i64) -> bool {
        self.run.twin(self.line, 0, w, h).0 == self.line
    }

    /// Turned half round the middle of a map of `w` x `h`.
    fn twin(&self, w: i64, h: i64) -> Crossing {
        let (line, to) = self.run.twin(self.line, self.from, w, h);
        let (_, from) = self.run.twin(self.line, self.to, w, h);
        Crossing { line, from, to, rocks: (self.rocks.1, self.rocks.0), ..*self }
    }
}

/// How near two straight stretches come to one another (pixels).
fn between(a: [(f32, f32); 2], b: [(f32, f32); 2]) -> f32 {
    let at = |[p, q]: [(f32, f32); 2], t: f32| (lerp(p.0, q.0, t), lerp(p.1, q.1, t));
    let near = |[p, q]: [(f32, f32); 2], (x, z): (f32, f32)| {
        let (dx, dz) = (q.0 - p.0, q.1 - p.1);
        let t = (((x - p.0) * dx + (z - p.1) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
        (x - p.0 - dx * t).hypot(z - p.1 - dz * t)
    };
    (0..=32).map(|k| near(b, at(a, k as f32 / 32.0))).fold(f32::MAX, f32::min)
}

/// The works of a map in space as they are laid.
pub struct Works {
    pub spans: Vec<Span>,
    pub pads: Vec<Pad>,
    /// The vertices taken out of the void; those of a deck, over rock too; those of the roads to them.
    pub gantry: Vec<bool>,
    pub deck: Vec<bool>,
    pub road: Vec<bool>,
}

impl Works {
    pub fn new(cells: usize) -> Works {
        Works { spans: Vec::new(), pads: Vec::new(), gantry: vec![false; cells], deck: vec![false; cells], road: vec![false; cells] }
    }

    /// What the rocks' rims leave level.
    pub fn level(&self) -> Vec<bool> {
        self.deck.iter().zip(&self.road).map(|(&d, &r)| d || r).collect()
    }

    /// Lays a platform of `panels` panels a side round (sx, sz) (cells), level with the ground there, the ground
    /// round it blended in, and its twin. (Its height so that its panels lie on whole tiles of the picture.)
    pub fn pad(&mut self, base: &mut Field, void: &mut [bool], sym: &Sym, (sx, sz): (f32, f32), panels: usize) {
        let (w, h, cells) = (base.w, base.h, panels * 8);
        let half = (cells as f32 - 1.0) / 2.0;
        let (x0, z0) = ((sx - half).max(0.0) as usize, (sz - half).max(0.0) as usize);
        let list: Vec<f32> = (0..cells * cells).map(|k| ((x0 + k % cells).min(w - 1), (z0 + k / cells).min(h - 1))).filter(|&(x, z)| !void[z * w + x]).map(|(x, z)| base.at(x, z)).collect();
        let mean = list.iter().sum::<f32>() / list.len().max(1) as f32;
        let twin = sym.on.then(|| sym.twin(sx, sz)).filter(|t| (t.0 - sx).hypot(t.1 - sz) > cells as f32 / 2.0);
        // (At an odd number of times 32 units the rows of cells it can start at are the odd ones: one that is its own
        // twin lies at an even number.)
        let step = if sym.on && twin.is_none() { 64.0 } else { 32.0 };
        let level = (mean / step).round().max(1.0) * step;
        for (sx, sz) in std::iter::once((sx, sz)).chain(twin) {
            let odd = (level / 32.0) % 2.0;
            let x = (((sx - half) / 2.0).round() * 2.0).clamp(0.0, (w - cells) as f32) as usize;
            let z = (((sz - half - odd) / 2.0).round() * 2.0 + odd).clamp(0.0, (h - cells) as f32) as usize;
            self.level_pad(base, void, Pad { x, z, cells, level });
        }
    }

    fn level_pad(&mut self, base: &mut Field, void: &mut [bool], pad: Pad) {
        const ROUND: usize = 13;
        let (w, h, cells) = (base.w, base.h, pad.cells);
        for zz in pad.z.saturating_sub(ROUND)..(pad.z + cells + ROUND).min(h) {
            for xx in pad.x.saturating_sub(ROUND)..(pad.x + cells + ROUND).min(w) {
                let i = zz * w + xx;
                let out = |v: usize, from: usize| (from as f32 - v as f32).max(v as f32 - (from + cells) as f32).max(0.0);
                let far = out(xx, pad.x).hypot(out(zz, pad.z));
                // (Over the void where the rock is too small for it.)
                let on = pad.inside(xx as f32 * 16.0, zz as f32 * 16.0) >= 0.0;
                if on && void[i] {
                    (void[i], self.gantry[i]) = (false, true);
                }
                if !void[i] && !self.deck[i] {
                    base.data[i] = lerp(base.data[i], pad.level, smoothstep(ROUND as f32, 1.5, far));
                    self.road[i] |= far <= 1.0;
                }
                self.deck[i] |= on;
            }
        }
        self.pads.push(pad);
    }

    /// Each cell's rock (`u32::MAX`: none), whatever has been laid between them, and how large each is.
    fn rocks(&self, void: &[bool], (w, h): (usize, usize)) -> (Vec<u32>, Vec<usize>) {
        let ground: Vec<bool> = void.iter().zip(&self.gantry).map(|(&v, &g)| !v && !g).collect();
        label_regions(w, h, &ground)
    }

    /// The straight ways across the void between any two rocks `want` asks for.
    fn crossings(&self, label: &[u32], longest: f32, (w, h): (usize, usize), want: impl Fn(u32, u32) -> bool + Sync) -> Vec<Crossing> {
        use rayon::prelude::*;
        let (wi, hi) = (w as i64, h as i64);
        let lines: Vec<(Run, i64)> = Run::ALL.into_iter().flat_map(|run| run.over(wi, hi).0.map(move |line| (run, line))).collect();
        let along = |(run, line): (Run, i64)| {
            let deep = land(run).1;
            let mut found = Vec::new();
            // The rock the last steps lay on whole, how many of them; and the last such stretch that was long enough.
            let (mut on, mut count) = (u32::MAX, 0);
            let mut last: Option<(u32, i64)> = None;
            for t in run.over(wi, hi).1 {
                let mut here = None;
                for (x, z) in run.across(line, t) {
                    let l = if x < 0 || z < 0 || x >= wi || z >= hi { u32::MAX } else { label[(z * wi + x) as usize] };
                    if l == u32::MAX || here.is_some_and(|a| a != l) {
                        here = Some(u32::MAX);
                        break;
                    }
                    here = Some(l);
                }
                let here = here.unwrap_or(u32::MAX);
                (on, count) = if here == u32::MAX { (u32::MAX, 0) } else if here == on { (on, count + 1) } else { (here, 1) };
                if count < deep {
                    continue;
                }
                if let Some((rock, from)) = last
                    && rock != on
                {
                    let c = Crossing { run, line, from, to: t - deep + 1, rocks: (rock, on) };
                    if c.length() <= longest && c.to - c.from > 2 && want(rock, on) {
                        found.push(c);
                    }
                }
                last = Some((on, t));
            }
            found
        };
        lines.into_par_iter().flat_map_iter(along).collect()
    }

    /// Whether there is room for a crossing beside what has been laid: its ends on bare rock, not on a platform or
    /// another deck, no other gantry near it, nor its twin.
    fn room(&self, c: &Crossing, sym: &Sym, (w, h): (usize, usize)) -> bool {
        let (wi, hi) = (w as i64, h as i64);
        let deck = land(c.run).0;
        let ends = c.ends();
        self.spans.iter().all(|s| between(ends, [s.from, s.to]) > APART * 16.0)
            && (!sym.on || c.alone(wi, hi) || between(ends, c.twin(wi, hi).ends()) > APART * 16.0)
            && (c.from - deck - 1..=c.from)
                .chain(c.to..=c.to + deck + c.run.step().1)
                .flat_map(|t| c.run.across(c.line, t))
                .all(|(x, z)| x >= 0 && z >= 0 && x < wi && z < hi && !self.deck[(z * wi + x) as usize])
    }

    /// How dear a crossing is: its length, more where it runs aslant or its two rocks are not of a height.
    fn price(&self, base: &Field, c: &Crossing) -> f32 {
        c.length() * if c.run.aslant() { 1.15 } else { 1.0 } + 2.0 * (self.height_at(base, c, true) - self.height_at(base, c, false)).abs()
    }

    /// Lays a gantry between the rocks at `a` and `b` (cells), near the line from the one to the other, and its twin.
    /// Whether there is a way for one.
    pub fn link(&mut self, base: &mut Field, void: &mut [bool], sym: &Sym, a: (f32, f32), b: (f32, f32)) -> bool {
        let size = (base.w, base.h);
        let (label, _) = self.rocks(void, size);
        let rock = |p: (f32, f32)| {
            let near = |i: &usize| ((i % size.0) as f32 - p.0).hypot((i / size.0) as f32 - p.1);
            (0..label.len()).filter(|&i| label[i] != u32::MAX).min_by(|i, j| near(i).total_cmp(&near(j))).map_or(u32::MAX, |i| label[i])
        };
        let (ra, rb) = (rock(a), rock(b));
        let wish = [(a.0 * 16.0, a.1 * 16.0), (b.0 * 16.0, b.1 * 16.0)];
        let mut list: Vec<(f32, Crossing)> = self
            .crossings(&label, f32::MAX, size, |x, y| (x, y) == (ra, rb) || (y, x) == (ra, rb))
            .into_iter()
            .map(|c| {
                let [p, q] = c.ends();
                let m = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
                (self.price(base, &c) + 0.45 * between([m, m], wish), c)
            })
            .collect();
        list.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.order().cmp(&y.1.order())));
        let Some((_, best)) = list.into_iter().find(|(_, c)| self.room(c, sym, size)) else { return false };
        self.lay(base, void, sym, &best);
        true
    }

    /// Joins the rocks of `least` cells or more by gantries no longer than `longest` (cells), the cheapest first and
    /// their twins with them, until no more can be joined; then lays more between those that lie near one another but
    /// far apart by way of the others. How many were laid (twins aside).
    pub fn web(&mut self, base: &mut Field, void: &mut [bool], sym: &Sym, longest: f32, least: usize) -> usize {
        let size = (base.w, base.h);
        let (label, sizes) = self.rocks(void, size);
        let large = |r: u32| sizes[r as usize] >= least;
        let mut list: Vec<(f32, Crossing)> = self.crossings(&label, longest * 16.0, size, |a, b| large(a) && large(b)).into_iter().map(|c| (self.price(base, &c), c)).collect();
        list.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.order().cmp(&y.1.order())));
        let at = |(x, z): (f32, f32)| label[(z / 16.0).round().clamp(0.0, size.1 as f32 - 1.0) as usize * size.0 + (x / 16.0).round().clamp(0.0, size.0 as f32 - 1.0) as usize];
        let mut joined: Vec<Vec<u32>> = vec![Vec::new(); sizes.len()];
        for s in &self.spans {
            join(&mut joined, at(s.from), at(s.to));
        }
        let mut laid = 0;
        for round in 0..2 {
            for (_, c) in &list {
                let hops = hops(&joined, c.rocks.0, c.rocks.1);
                if hops.is_some_and(|n| round == 0 || n < 4) || !self.room(c, sym, size) {
                    continue;
                }
                let first = self.spans.len();
                self.lay(base, void, sym, c);
                for s in &self.spans[first..] {
                    join(&mut joined, at(s.from), at(s.to));
                }
                laid += 1;
            }
        }
        laid
    }

    /// The height of the rock where a crossing starts, or where it ends.
    fn height_at(&self, base: &Field, c: &Crossing, start: bool) -> f32 {
        let (deck, _) = land(c.run);
        let steps = if start { c.from - deck..c.from + 1 } else { c.to..c.to + deck + 1 };
        let list: Vec<f32> = steps.flat_map(|t| c.run.across(c.line, t)).map(|(x, z)| base.get(x, z)).collect();
        list.iter().sum::<f32>() / list.len().max(1) as f32
    }

    fn lay(&mut self, base: &mut Field, void: &mut [bool], sym: &Sym, c: &Crossing) {
        // (An even height: half of it is whole pixels up the picture.)
        let level = ((self.height_at(base, c, true) + self.height_at(base, c, false)) / 4.0).round() * 2.0;
        // (Its deck as many steps long as its pattern comes round in; what is over lies on the rock at its end.)
        let (deck, _) = land(c.run);
        let (_, round) = c.run.step();
        let (from, to) = (c.from - deck, c.to + deck);
        let (w, h) = (base.w as i64, base.h as i64);
        let alone = sym.on && c.alone(w, h);
        let more = if alone { 0 } else { (round - (to - from) % round) % round };
        self.deck(base, void, c.run, c.line, from, to + more, level);
        if sym.on && !alone {
            let (line, end) = c.run.twin(c.line, from, w, h);
            let (_, start) = c.run.twin(c.line, to + more, w, h);
            self.deck(base, void, c.run, line, start, end, level);
        }
    }

    /// Lays a deck on line `line` from step `from` to step `to`, and a road from either end onto the rock.
    #[allow(clippy::too_many_arguments)]
    fn deck(&mut self, base: &mut Field, void: &mut [bool], run: Run, line: i64, from: i64, to: i64, level: f32) {
        let (w, h) = (base.w as i64, base.h as i64);
        let on = |(x, z): (i64, i64)| (x >= 0 && z >= 0 && x < w && z < h).then(|| (z * w + x) as usize);
        for i in (from..=to).flat_map(|t| run.across(line, t)).filter_map(on) {
            if void[i] {
                (void[i], self.gantry[i]) = (false, true);
            }
            base.data[i] = level;
            self.deck[i] = true;
        }
        self.spans.push(Span { run, from: run.middle(line, from), to: run.middle(line, to), level });
        // The roads: as level as the rock lets them be, no steeper than a tank likes.
        let rise = ROAD_RISE * run.step().0 / 16.0;
        for (start, way) in [(from - 1, -1i64), (to + 1, 1)] {
            let mut points: Vec<((f32, f32), f32)> = Vec::new();
            let mut p = level;
            for n in 0..70 {
                let t = start + way * n;
                let cells: Option<Vec<usize>> = run.across(line, t).map(|c| on(c).filter(|&i| !void[i])).collect();
                let Some(cells) = cells.filter(|c| !c.is_empty()) else { break };
                let rock = cells.iter().map(|&i| base.data[i]).sum::<f32>() / cells.len() as f32;
                p = rock.clamp(p - rise, p + rise);
                points.push((run.middle(line, t), p));
                if (rock - p).abs() < 0.5 && n >= 7 {
                    break;
                }
            }
            for _ in 0..2 {
                let old: Vec<f32> = points.iter().map(|p| p.1).collect();
                for k in 0..points.len().saturating_sub(1) {
                    points[k].1 = (if k > 0 { old[k - 1] } else { level } + 2.0 * old[k] + old[k + 1]) / 4.0;
                }
            }
            self.grade(base, void, &points, run.half());
        }
    }

    /// Grades a road along a way over the rock (cells, a cell apart), no steeper than `rise` units a cell.
    pub fn way(&mut self, base: &mut Field, void: &[bool], pts: &[(f32, f32)], rise: f32) {
        if pts.len() < 3 {
            return;
        }
        let along: Vec<f32> = pts.iter().map(|p| base.get(p.0.round() as i64, p.1.round() as i64)).collect();
        // Eased (cutting and filling about the middle), smoothed.
        let (mut lo, mut hi) = (along.clone(), along);
        for i in 1..lo.len() {
            lo[i] = lo[i].max(lo[i - 1] - rise);
            hi[i] = hi[i].min(hi[i - 1] + rise);
        }
        for i in (0..lo.len() - 1).rev() {
            lo[i] = lo[i].max(lo[i + 1] - rise);
            hi[i] = hi[i].min(hi[i + 1] + rise);
        }
        let mut p: Vec<f32> = lo.iter().zip(&hi).map(|(a, b)| (a + b) * 0.5).collect();
        for _ in 0..3 {
            let q = p.clone();
            for i in 1..p.len() - 1 {
                p[i] = (q[i - 1] + q[i] * 2.0 + q[i + 1]) * 0.25;
            }
        }
        let points: Vec<((f32, f32), f32)> = pts.iter().zip(p).map(|(&(x, z), v)| ((x * 16.0, z * 16.0), v)).collect();
        self.grade(base, void, &points, 48.0);
    }

    /// Grades a road into the rock: its middle at `points` (pixels, and the height there), `half` pixels to either
    /// side, the rock beside it blended in.
    fn grade(&mut self, base: &mut Field, void: &[bool], points: &[((f32, f32), f32)], half: f32) {
        let (w, h) = (base.w, base.h);
        let (half, reach) = (half / 16.0 + 0.1, half / 16.0 + 4.0);
        let mut near: std::collections::BTreeMap<usize, (f32, f32)> = std::collections::BTreeMap::new();
        for &((px, pz), v) in points {
            let (px, pz) = (px / 16.0, pz / 16.0);
            for z in (pz - reach).floor().max(0.0) as usize..=((pz + reach).ceil() as usize).min(h - 1) {
                for x in (px - reach).floor().max(0.0) as usize..=((px + reach).ceil() as usize).min(w - 1) {
                    let d = (x as f32 - px).hypot(z as f32 - pz);
                    let at = near.entry(z * w + x).or_insert((f32::MAX, 0.0));
                    if d < at.0 {
                        *at = (d, v);
                    }
                }
            }
        }
        for (i, (d, v)) in near {
            if d > reach || void[i] || self.deck[i] {
                continue;
            }
            if d <= half {
                (base.data[i], self.road[i]) = (v, true);
            } else if !self.road[i] {
                base.data[i] = lerp(base.data[i], v, smoothstep(reach, half, d));
            }
        }
    }
}

/// Rocks `a` and `b` are joined.
fn join(joined: &mut [Vec<u32>], a: u32, b: u32) {
    if a != b && a != u32::MAX && b != u32::MAX && !joined[a as usize].contains(&b) {
        joined[a as usize].push(b);
        joined[b as usize].push(a);
    }
}

/// How many gantries lie on the way from rock `a` to rock `b`, if there is one.
fn hops(joined: &[Vec<u32>], a: u32, b: u32) -> Option<usize> {
    let mut far = vec![usize::MAX; joined.len()];
    far[a as usize] = 0;
    let mut list = std::collections::VecDeque::from([a]);
    while let Some(r) = list.pop_front() {
        if r == b {
            return Some(far[r as usize]);
        }
        for &n in &joined[r as usize] {
            if far[n as usize] == usize::MAX {
                far[n as usize] = far[r as usize] + 1;
                list.push_back(n);
            }
        }
    }
    None
}

/// How many steps of a gantry's deck lie on the rock at either end, and how many steps of rock it needs there.
fn land(run: Run) -> (i64, i64) {
    if run.aslant() { (4, 13) } else { (3, 8) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rocks and the void between them: a gantry whichever way it has to run, level, as wide as it is to be all
    /// along, its twin the same turned round.
    #[test]
    fn a_gantry_runs_straight_and_level_from_rock_to_rock() {
        let (w, h) = (160usize, 160usize);
        for (a, b) in [((30.0, 80.0), (130.0, 80.0)), ((80.0, 30.0), (80.0, 130.0)), ((36.0, 36.0), (124.0, 124.0)), ((124.0, 36.0), (36.0, 124.0))] {
            let far = |p: (f32, f32), x: usize, z: usize| (x as f32 - p.0).hypot(z as f32 - p.1);
            let mut void: Vec<bool> = (0..w * h).map(|i| far(a, i % w, i / w).min(far(b, i % w, i / w)) > 30.0).collect();
            let was = void.clone();
            let mut base = Field::from_fn(w, h, |x, z| if far(a, x, z) < far(b, x, z) { 60.0 } else { 84.0 });
            let mut works = Works::new(w * h);
            assert!(works.link(&mut base, &mut void, &Sym::none(w, h), a, b));
            let [s] = works.spans[..] else { panic!("one gantry, not {}", works.spans.len()) };
            assert!(s.level == 72.0 && s.length() > 40.0 * 16.0, "{s:?}");
            let (dx, dz) = s.run.along();
            let mut wide = 0;
            for i in 0..w * h {
                let (x, z) = ((i % w) as f32 * 16.0 - s.from.0, (i / w) as f32 * 16.0 - s.from.1);
                let (u, v) = (x * dx + z * dz, (x * dz - z * dx).abs());
                let on = u > -1.0 && u < s.length() + 1.0 && v < s.run.half() + 1.0;
                assert_eq!(works.deck[i], on, "at {}, {}", i % w, i / w);
                if on {
                    assert!(!void[i] && base.data[i] == s.level);
                    wide += was[i] as usize;
                } else {
                    assert_eq!(void[i], was[i]);
                }
            }
            assert!(wide > 300 && works.gantry.iter().filter(|&&g| g).count() == wide);
            // From the one rock to the other a tank drives.
            let open = super::super::terrain::drivable(&base, 0.0, Some(&void));
            let (label, _) = label_regions(w, h, &open);
            let at = |p: (f32, f32)| label[p.1 as usize * w + p.0 as usize];
            assert!(at(a) == at(b) && at(a) != u32::MAX);
        }
    }
}
