//! Which triangles the map's ground is drawn in (terrain.rs draws them, `vs_main` in terrain.wgsl placing their corners
//! on the heightmap; what lights each place, its normal, is a picture beside that: `normals` in terrain.rs).
//!
//! A map has a height every sixteen units, and two triangles a cell are its ground exactly. Most of it is level, or falls
//! as evenly as a board, for many cells on end, and two triangles are as exact there. A graphics card shades a pixel once
//! for every triangle with a part in it, and the ground's shader is the dearest of the frame: with a cell four pixels
//! wide, as when a player looks at the whole map, it was worked out several times for every pixel there is.
//!
//! So each chunk has a list of the triangles it is drawn in ([`chunk`]), made when the map loads and where its heights
//! change: squares of as many cells as lie in two triangles, or in a fan from their middle where the squares beside them
//! are smaller. Near by (the first of [`LEVELS`]) they are the ground itself to a fifth of a unit. Further off they may lie
//! a little under it, never over it, or what is laid on the ground (a runway, a scorch mark) would sink into it: by no more
//! than half a pixel shows ([`Sight::level`]).
//!
//! Each chunk is made on its own, whatever its neighbours are drawn in. Where two do not meet to the last bit, a hem hangs
//! from the edges of both: what would show through the crack is then the ground's own colour. The hems are drawn last,
//! when all of them that is hidden is known to be.
//!
//! What lies by a shore, deep in the sea and on dry land is each drawn by a shader of its own (ground_places.rs), so that
//! no triangle lies in two such places, and a chunk's are kept apart by them ([`Part`]).

use std::ops::Range;
use std::sync::LazyLock;

use glam::{Vec3, Vec3Swizzles as _, Vec4};

use crate::ground_places::{self, Place};
use crate::terrain::{CHUNK_CELLS, HeightField, VOID_MARK, card_height, cell_height, split_flipped};

/// A chunk's cells along a side, and its vertices.
const CELLS: usize = CHUNK_CELLS as usize;
const SIDE: usize = CELLS + 1;
/// A chunk's vertices are numbered row by row; those at the foot of its hem are the same again from here on.
const HEM: u16 = (SIDE * SIDE) as u16;
/// The cells along a side of the squares it is told of where they lie, and a chunk's squares along a side.
const PLACED: usize = ground_places::SQUARE as usize;
const PLACES: usize = CELLS / PLACED;

/// How the ground is drawn from one distance on.
struct Level {
    /// How far it may lie under the ground as it is (units).
    low: f32,
    /// How far its corners are let down for that, so that what lies between them is not over the ground ([`Level::sunk`]).
    sink: f32,
    /// The largest square of cells it is drawn in.
    block: usize,
}

/// The levels, from near to far.
const LEVELS: [Level; 3] = [Level { low: 0.2, sink: 0.07, block: 8 }, Level { low: 1.5, sink: 0.75, block: 16 }, Level { low: 6.0, sink: 2.5, block: 32 }];

/// How far the hem of each hangs down: to the lowest that the next may be drawn at beside it.
const HEMS: [f32; 3] = [LEVELS[1].low + 0.1, LEVELS[2].low + 0.1, LEVELS[2].low + 0.1];

/// How much of it may show (pixels).
const SHOWS: f32 = 0.5;

/// From how many units a pixel on nothing shows any more of what the ground is made of, neither its materials nor the HD
/// surfaces. (`mat_k` and `hd` in terrain.wgsl: by the painting's pixels, a unit each, to one of the screen's. They end at
/// 2.25; on a slope, and towards the corners of the picture, a pixel spans a little less than is reckoned here.)
const AFAR: f32 = 2.6;

/// How far the ground may be drawn over what it is: not at all, but for what the sums round off.
const OVER: f32 = 1e-3;

/// What terrain.wgsl is to know of it.
pub(crate) fn shader_constants() -> String {
    let all = |v: [f32; 3]| v.map(|v| format!("{v:?}")).join(", ");
    format!("const HEM: u32 = {HEM}u;\nconst LEVEL_SINKS = array<f32, 3>({});\nconst LEVEL_HEMS = array<f32, 3>({});\n", all([0, 1, 2].map(|i| LEVELS[i].sink)), all(HEMS))
}

impl Level {
    /// The height a corner is drawn at where the ground is `h` high, with the sea's level at `sea` (0: there is none).
    /// Nothing is let down at the sea's level, and little near it: the water's edge stays where it is. (`drawn_height` in
    /// terrain.wgsl is the same. Along the map's own edges, where the land beyond begins, nothing is let down either.)
    fn sunk(&self, h: f32, sea: f32) -> f32 {
        h - if sea > 0.0 { self.sink.min(0.25 * (h - sea).abs()) } else { self.sink }
    }

    /// How far under the ground `h` high it may be drawn: less near the sea's level, and never across it.
    fn room(&self, h: f32, sea: f32) -> f32 {
        if sea > 0.0 { self.low.min(0.1 + 0.5 * (h - sea).abs()) } else { self.low }
    }
}

/// The ground to be drawn: a map's.
pub(crate) struct Ground<'a> {
    /// Its cells (and vertices) along x and z.
    size: [usize; 2],
    /// The heights it is drawn at, row by row.
    heights: &'a [f32],
    /// The sea's level (0: none).
    sea: f32,
    /// Its marks in space ([`VOID_MARK`]), row by row; none on a map that is not.
    marks: &'a [f32],
    /// Where each of its squares lies (ground_places.rs), row by row; none: all of it is dry.
    places: &'a [Place],
}

impl<'a> Ground<'a> {
    pub(crate) fn of(field: &'a HeightField, marks: &'a [f32], places: &'a [Place]) -> Self {
        Ground { size: [field.width as usize, field.height as usize], heights: &field.display, sea: field.sea_level, marks, places }
    }

    /// Where the squares of chunk `at` lie, row by row. (Those beyond the map as its last.)
    fn lies(&self, at: [usize; 2]) -> [Place; PLACES * PLACES] {
        let [w, h] = self.size.map(|cells| cells.div_ceil(PLACED));
        std::array::from_fn(|k| {
            let (x, z) = (at[0] * PLACES + k % PLACES, at[1] * PLACES + k / PLACES);
            self.places.get(z.min(h - 1) * w + x.min(w - 1)).copied().unwrap_or(Place::Dry)
        })
    }

    /// Where vertex `k` of chunk `at` is on the map, and whether that is on its edges.
    fn place(&self, at: [usize; 2], k: usize) -> (usize, bool) {
        let [w, h] = self.size;
        let [x, z] = [at[0] * CELLS + k % SIDE, at[1] * CELLS + k / SIDE];
        // (The map's last vertices stand for those beyond them, as `height_at` in the shaders has it.)
        (z.min(h - 1) * w + x.min(w - 1), x == 0 || z == 0 || x >= w || z >= h)
    }

    /// Whether the vertex in place `i` is void, whatever is built there (`ground_mark` in terrain.wgsl).
    fn void(&self, i: usize) -> bool {
        self.marks.get(i).is_some_and(|&mark| (if mark > 3.5 { mark - 4.0 } else { mark }) > 1.5)
    }
}

/// The parts a chunk is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// Its ground, by where that lies.
    Ground(Place),
    /// The triangles whose corners are all void: drawn only as TA painted them.
    Void,
    Hem,
}

impl Part {
    pub(crate) const ALL: [Part; 6] = [Part::Ground(Place::Dry), Part::Ground(Place::Shore), Part::Ground(Place::Bed), Part::Ground(Place::Deep), Part::Void, Part::Hem];

    /// Which of them it is.
    const fn number(self) -> usize {
        match self {
            Part::Ground(place) => place as usize,
            Part::Void => 4,
            Part::Hem => 5,
        }
    }
}

/// A chunk's triangles, three of its vertices each, part by part.
type Triangles = [Vec<u16>; Part::ALL.len()];

/// A chunk's vertices, as they are looked at while its triangles are made.
struct Corners<'a> {
    level: &'a Level,
    sea: f32,
    /// The ground's heights, and those the level draws its corners at.
    ground: [f32; SIDE * SIDE],
    drawn: [f32; SIDE * SIDE],
    /// What is nothing but ground (0) or void (1), and where something is built across it, or both meet (2).
    kind: [u8; SIDE * SIDE],
    void: [bool; SIDE * SIDE],
    /// The chunk's cells on the map.
    cells: [usize; 2],
    /// Where its squares lie.
    lies: [Place; PLACES * PLACES],
}

fn number(x: usize, z: usize) -> usize {
    z * SIDE + x
}

/// The vertices along the edges of a square, from its north-west corner on: to the east first.
fn round([x, z, s]: [usize; 3]) -> impl Iterator<Item = usize> {
    (x..x + s)
        .map(move |x| number(x, z))
        .chain((z..z + s).map(move |z| number(x + s, z)))
        .chain((x + 1..=x + s).rev().map(move |x| number(x, z + s)))
        .chain((z + 1..=z + s).rev().map(move |z| number(x, z)))
}

/// For each vertex of a square of 2, 4, 8, 16 and 32 cells, row by row: how many cells round its edges ([`round`]) the way
/// from its middle through that vertex, drawn on, comes out of it, and how much of that way the vertex is at.
static SPOKES: LazyLock<[Vec<(u8, f32, f32)>; CELLS.ilog2() as usize]> = LazyLock::new(|| {
    std::array::from_fn(|n| {
        let half = 1i32 << n;
        let spoke = |u: i32, v: i32| {
            let out = u.abs().max(v.abs()).max(1);
            let (side, along) = if v == -out { (0, u) } else if u == out { (1, v) } else if v == out { (2, -u) } else { (3, -v) };
            let at = (side * 2 * half) as f32 + ((along + out) * half) as f32 / out as f32;
            (at as u8, at.fract(), u.abs().max(v.abs()) as f32 / half as f32)
        };
        (-half..=half).flat_map(|v| (-half..=half).map(move |u| spoke(u, v))).collect()
    })
});

/// The two triangles of a square with these corners, split from north-east to south-west (`turned`) or the other way.
fn split(turned: bool, [nw, ne, sw, se]: [usize; 4]) -> [[usize; 3]; 2] {
    if turned { [[nw, sw, ne], [ne, sw, se]] } else { [[nw, se, ne], [nw, sw, se]] }
}

impl<'a> Corners<'a> {
    fn of(ground: &Ground, at: [usize; 2], level: &'a Level) -> Self {
        let mut c = Corners {
            level,
            sea: ground.sea,
            ground: [0.0; SIDE * SIDE],
            drawn: [0.0; SIDE * SIDE],
            kind: [0; SIDE * SIDE],
            void: [false; SIDE * SIDE],
            cells: [0, 1].map(|k| (ground.size[k] - at[k] * CELLS).min(CELLS)),
            lies: ground.lies(at),
        };
        for k in 0..SIDE * SIDE {
            let (i, edge) = ground.place(at, k);
            let height = card_height(ground.heights[i]);
            c.ground[k] = height;
            c.drawn[k] = if edge { height } else { level.sunk(height, ground.sea) };
            if let Some(&mark) = ground.marks.get(i) {
                c.void[k] = ground.void(i);
                c.kind[k] = if mark == 0.0 { 0 } else if mark == VOID_MARK { 1 } else { 2 };
            }
        }
        c
    }

    /// Where the square of `s` cells at (`x`, `z`) lies, if all of it lies alike.
    fn place(&self, [x, z, s]: [usize; 3]) -> Option<Place> {
        let (x, z, n) = (x / PLACED, z / PLACED, s.div_ceil(PLACED));
        let first = self.lies[z * PLACES + x];
        (0..n).all(|j| self.lies[(z + j) * PLACES + x..][..n].iter().all(|&place| place == first)).then_some(first)
    }

    /// Whether what is drawn `h` high is as near ground of this height as the level asks.
    fn near(&self, h: f32, ground: f32) -> bool {
        h <= ground + OVER && h >= ground - self.level.room(ground, self.sea)
    }

    /// Whether the square of `s` cells at (`x`, `z`) is all of one kind, and as near the ground as its level asks at every
    /// vertex where it is drawn `height` high (by how far across it and how far down it that is, 0 to `s`).
    fn fits(&self, [x, z, s]: [usize; 3], height: impl Fn(usize, usize) -> f32) -> bool {
        let kind = self.kind[number(x, z)];
        kind < 2
            && (0..=s).all(|j| {
                (0..=s).all(|i| {
                    let k = number(x + i, z + j);
                    self.kind[k] == kind && self.near(height(i, j), self.ground[k])
                })
            })
    }

    /// Whether what is drawn straight from vertex `a` to vertex `b` is as near the ground between its vertices, too. (It is
    /// looked at wherever it crosses an edge of the ground's own triangles: from one of them to the next both run straight.)
    fn fits_crease(&self, a: usize, b: usize) -> bool {
        let [ax, az, bx, bz] = [a % SIDE, a / SIDE, b % SIDE, b / SIDE].map(|v| v as i32);
        let (dx, dz, from, rise) = (bx - ax, bz - az, self.drawn[a], self.drawn[b] - self.drawn[a]);
        // (Along the cells' sides it meets them at the vertices alone; from corner to corner of cells amid each as well.)
        let (edges, each) = if dx == 0 || dz == 0 { ([0; 4], 1) } else if dx.abs() == dz.abs() { ([2 * dx, 0, 0, 0], 2) } else { ([dx, dz, dx + dz, dx - dz], 1) };
        edges.map(i32::abs).into_iter().all(|n| {
            (1..n).step_by(each).all(|k| {
                let t = k as f32 / n as f32;
                let (x, z) = (ax as f32 + dx as f32 * t, az as f32 + dz as f32 * t);
                let (i, j) = ((x as usize).min(CELLS - 1), (z as usize).min(CELLS - 1));
                let cell = self.square([i, j, 1]).map(|k| self.ground[k]);
                self.near(from + rise * t, cell_height(cell, x - i as f32, z - j as f32))
            })
        })
    }

    /// The heights its corners are drawn at: north-west, north-east, south-west, south-east.
    fn square(&self, [x, z, s]: [usize; 3]) -> [usize; 4] {
        [number(x, z), number(x + s, z), number(x, z + s), number(x + s, z + s)]
    }

    /// Whether it can be drawn as a fan from its middle to the vertices that are `there` along its edges, its corners among
    /// them.
    fn fits_fan(&self, q: [usize; 3], there: impl Fn(usize) -> bool) -> bool {
        let [x, z, s] = q;
        if x + s > self.cells[0] || z + s > self.cells[1] {
            return false;
        }
        let middle = number(x + s / 2, z + s / 2);
        // How high it is drawn all along its edges: straight from each vertex that is there to the next.
        let mut rim = [0.0; 4 * CELLS + 1];
        let first = number(x, z);
        let (mut from, mut low) = (0, self.drawn[first]);
        for (k, v) in (1..).zip(round(q).skip(1).chain([first])) {
            if there(v) {
                let rise = (self.drawn[v] - low) / (k - from) as f32;
                rim[from..=k].iter_mut().zip(0u16..).for_each(|(rim, i)| *rim = low + rise * f32::from(i));
                (from, low) = (k, self.drawn[v]);
            }
        }
        let (height, spokes) = (self.drawn[middle], &SPOKES[s.ilog2() as usize - 1]);
        let fits = self.fits(q, |i, j| {
            let (k, on, out) = spokes[j * (s + 1) + i];
            let (a, b) = (rim[k as usize], rim[k as usize + 1]);
            height + (a + (b - a) * on - height) * out
        });
        // (Where its edge runs straight on through a vertex there is no crease.)
        let bends = |k: usize| k & (s - 1) == 0 || (rim[k - 1] + rim[k + 1] - 2.0 * rim[k]).abs() > 0.5 * OVER;
        fits && (0..).zip(round(q)).all(|(k, v)| !bends(k) || self.fits_crease(middle, v))
    }

    /// Whether it can be drawn as two triangles, split so ([`split`]).
    fn fits_split(&self, q: [usize; 3], turned: bool) -> bool {
        let corners = self.square(q);
        let [nw, ne, sw, se] = corners.map(|k| self.drawn[k]);
        let s = q[2] as f32;
        let fits = self.fits(q, |i, j| {
            let (u, v) = (i as f32 / s, j as f32 / s);
            match (turned, if turned { u + v <= 1.0 } else { u >= v }) {
                (true, true) => nw + (ne - nw) * u + (sw - nw) * v,
                (true, false) => se + (sw - se) * (1.0 - u) + (ne - se) * (1.0 - v),
                (false, true) => nw + (ne - nw) * u + (se - ne) * v,
                (false, false) => nw + (se - sw) * u + (sw - nw) * v,
            }
        });
        fits && if turned { self.fits_crease(corners[1], corners[2]) } else { self.fits_crease(corners[0], corners[3]) }
    }

    /// The squares it is drawn in, of `s` cells at most, those beyond the map left out: each looked at with the 4 vertices at
    /// its corners.
    fn squares(&self, q: [usize; 3], out: &mut Vec<([usize; 3], usize)>) {
        let [x, z, s] = q;
        if x >= self.cells[0] || z >= self.cells[1] {
            return;
        }
        let corners = self.square(q);
        if s == 1 || s <= self.level.block && self.place(q).is_some() && self.fits_fan(q, |k| corners.contains(&k)) {
            out.push((q, 4));
        } else {
            self.parts(q, out);
        }
    }

    /// The squares it is drawn in where it is not one.
    fn parts(&self, [x, z, s]: [usize; 3], out: &mut Vec<([usize; 3], usize)>) {
        let half = s / 2;
        for (dx, dz) in [(0, 0), (half, 0), (0, half), (half, half)] {
            self.squares([x + dx, z + dz, half], out);
        }
    }
}

/// The triangles that chunk `at` of `ground` is drawn in at `level`.
fn chunk(ground: &Ground, at: [usize; 2], level: &Level) -> Triangles {
    let c = Corners::of(ground, at, level);
    let mut squares = Vec::with_capacity(CELLS * CELLS);
    c.squares([0, 0, CELLS], &mut squares);
    // The vertices there are: along the map's own edges all (the land beyond begins there), and every square's corners.
    let mut there = [false; SIDE * SIDE];
    let [cw, ch] = c.cells;
    let edges = [at[1] == 0, at[0] * CELLS + cw == ground.size[0], at[1] * CELLS + ch == ground.size[1], at[0] == 0];
    // (The chunk's own four edges, north, east, south and west: how long, and their vertices.)
    let sides = [cw, ch, cw, ch];
    let along = |side: usize, k: usize| match side {
        0 => number(k, 0),
        1 => number(cw, k),
        2 => number(k, ch),
        _ => number(0, k),
    };
    for side in (0..4).filter(|&side| edges[side]) {
        for k in 0..=sides[side] {
            there[along(side, k)] = true;
        }
    }
    // Those along a square's edges are in its fan, too, which is then another than was looked at. Where that one is not as
    // near the ground the square is parted after all, and those beside it are looked at again, for they have its parts'.
    loop {
        for k in squares.iter().flat_map(|&(q, _)| c.square(q)) {
            there[k] = true;
        }
        let mut parted = Vec::with_capacity(CELLS * CELLS);
        for &(q, seen) in &squares {
            let round = if q[2] == 1 { 4 } else { round(q).filter(|&k| there[k]).count() };
            if round == seen || c.fits_fan(q, |k| there[k]) { parted.push((q, round)) } else { c.parts(q, &mut parted) }
        }
        let all = parted.len() == squares.len();
        squares = parted;
        if all {
            break;
        }
    }
    let mut made: Triangles = Default::default();
    let mut ring = Vec::with_capacity(4 * CELLS);
    for (q, _) in squares {
        let [x, z, s] = q;
        let ground = Part::Ground(c.lies[z / PLACED * PLACES + x / PLACED]);
        let mut lay = |t: [usize; 3]| {
            let part = if t.iter().all(|&k| c.void[k]) { Part::Void } else { ground };
            made[part.number()].extend(t.map(|k| k as u16));
        };
        if s == 1 {
            let corners = c.square(q);
            split(split_flipped(corners.map(|k| c.ground[k])), corners).into_iter().for_each(&mut lay);
            continue;
        }
        ring.clear();
        ring.extend(round(q).filter(|&k| there[k]));
        match [false, true].into_iter().find(|&turned| ring.len() == 4 && c.fits_split(q, turned)) {
            Some(turned) => split(turned, c.square(q)).into_iter().for_each(&mut lay),
            None => {
                for (k, &a) in ring.iter().enumerate() {
                    lay([number(x + s / 2, z + s / 2), ring[(k + 1) % ring.len()], a]);
                }
            }
        }
    }
    // The hem: from each stretch of the chunk's edges straight down, but where the map ends.
    for side in (0..4).filter(|&side| !edges[side]) {
        let mut from = 0;
        for k in (1..=sides[side]).filter(|&k| there[along(side, k)]) {
            let (a, b) = (along(side, from), along(side, k));
            if !(c.void[a] && c.void[b]) {
                let (a, b) = (a as u16, b as u16);
                made[Part::Hem.number()].extend([a, b, a + HEM, b, b + HEM, a + HEM]);
            }
            from = k;
        }
    }
    made
}

/// What looks at the ground.
pub(crate) struct Sight {
    /// What it sees lies within these planes ([`crate::kept::clip_planes`]).
    pub planes: [Vec4; 6],
    /// From where it looks; none for TA's camera, which is as far from everything.
    pub eye: Option<Vec3>,
    /// How many pixels a unit is a unit from the eye, or for TA's camera everywhere.
    pub pixels: f32,
}

impl Sight {
    /// Whether any of the box from `low` to `high` may be seen.
    fn sees(&self, low: Vec3, high: Vec3) -> bool {
        self.planes.iter().all(|p| {
            let n = p.truncate();
            n.dot(Vec3::select(n.cmpge(Vec3::ZERO), high, low)) + p.w >= 0.0
        })
    }

    /// Whether nothing of what it is made of shows of the ground in the box from `low` to `high` ([`AFAR`]).
    fn afar(&self, low: Vec3, high: Vec3) -> bool {
        let far = self.eye.map_or(1.0, |eye| eye.distance(eye.clamp(low, high)).max(1.0));
        far >= AFAR * self.pixels
    }

    /// The level the ground in the box from `low` to `high` is drawn at: the last whose ground lies nowhere further
    /// under what it should be than [`SHOWS`].
    fn level(&self, low: Vec3, high: Vec3) -> usize {
        // (Seen from above little of a height shows, half of it as TA's camera looks; from the side all.)
        let shows = match self.eye {
            None => 0.5 * self.pixels,
            Some(eye) => {
                let to = eye.clamp(low, high) - eye;
                let far = to.length().max(1.0);
                self.pixels / far * (to.xz().length() / far).max(0.5)
            }
        };
        LEVELS.iter().rposition(|level| level.low * shows <= SHOWS).unwrap_or(0)
    }
}

/// A chunk in sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    pub chunk: usize,
    /// Which of [`LEVELS`] it is drawn at.
    level: usize,
    /// None of it is so near that what it is made of shows ([`AFAR`]).
    pub afar: bool,
}

/// A stretch of the card's index buffers: which of them, and from where to where.
pub(crate) type Run = (usize, Range<u32>);

/// One of the card's index buffers, and which stretches of it are free, in their order.
struct Page {
    buffer: wgpu::Buffer,
    free: Vec<Range<u32>>,
}

/// Takes `n` from the first stretch that has as many.
fn take(free: &mut Vec<Range<u32>>, n: u32) -> Option<u32> {
    let i = free.iter().position(|r| r.end - r.start >= n)?;
    let at = free[i].start;
    free[i].start += n;
    if free[i].is_empty() {
        free.remove(i);
    }
    Some(at)
}

/// Gives a stretch back, joined with those it lies between.
fn give(free: &mut Vec<Range<u32>>, stretch: Range<u32>) {
    if stretch.is_empty() {
        return;
    }
    let i = free.partition_point(|r| r.start < stretch.start);
    free.insert(i, stretch);
    if free.get(i + 1).is_some_and(|next| next.start == free[i].end) {
        free[i].end = free.remove(i + 1).end;
    }
    if i > 0 && free[i - 1].end == free[i].start {
        free[i - 1].end = free.remove(i).end;
    }
}

/// The fewest numbers a page has: room for what a battle's buildings change for a good while.
const PAGE: u32 = 1 << 18;

/// The ground's triangles on the card: every chunk's, at every level.
pub(crate) struct Mesh {
    /// How many chunks there are along x and z.
    chunks: [usize; 2],
    pages: Vec<Page>,
    /// Where each chunk's are, by level and part.
    places: [[Vec<Run>; Part::ALL.len()]; 3],
    /// The lowest and the highest of each chunk's ground.
    spans: Vec<[f32; 2]>,
    /// The chunks whose ground changed since.
    stale: Vec<bool>,
}

impl Mesh {
    pub(crate) fn new(chunks: [u32; 2]) -> Self {
        let chunks = chunks.map(|n| n as usize);
        let all = chunks[0] * chunks[1];
        Mesh { chunks, pages: Vec::new(), places: std::array::from_fn(|_| std::array::from_fn(|_| vec![(0, 0..0); all])), spans: vec![[0.0; 2]; all], stale: vec![true; all] }
    }

    /// The ground changed at the vertices of `rect` (`[x0, z0, x1, z1)`).
    pub(crate) fn changed(&mut self, rect: [u32; 4]) {
        // (A chunk has the first vertices of those after it, too.)
        let [x0, z0] = [rect[0], rect[1]].map(|v| v.saturating_sub(1) as usize / CELLS);
        for z in z0..(rect[3] as usize).div_ceil(CELLS).min(self.chunks[1]) {
            for x in x0..(rect[2] as usize).div_ceil(CELLS).min(self.chunks[0]) {
                self.stale[z * self.chunks[0] + x] = true;
            }
        }
    }

    /// Where the ground of this chunk lies changed.
    pub(crate) fn anew(&mut self, chunk: usize) {
        self.stale[chunk] = true;
    }

    /// Makes the triangles of the chunks whose ground changed.
    pub(crate) fn lay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ground: &Ground) {
        use rayon::prelude::*;
        let stale: Vec<usize> = (0..self.stale.len()).filter(|&i| self.stale[i]).collect();
        if stale.is_empty() {
            return;
        }
        let started = std::time::Instant::now();
        let across = self.chunks[0];
        let make = |&i: &usize| {
            let at = [i % across, i / across];
            let heights = (0..SIDE * SIDE).map(|k| ground.heights[ground.place(at, k).0]);
            let span = heights.fold([f32::MAX, f32::MIN], |[low, high], h| [low.min(h), high.max(h)]);
            (span, LEVELS.each_ref().map(|level| chunk(ground, at, level)))
        };
        // (A building changes a chunk or two; a map's are made on every core.)
        let made: Vec<([f32; 2], [Triangles; 3])> = if stale.len() > 16 { stale.par_iter().map(make).collect() } else { stale.iter().map(make).collect() };
        let whole = stale.len() == self.stale.len();
        if whole {
            for page in &mut self.pages {
                page.free = vec![0..(page.buffer.size() / 4) as u32];
            }
        } else {
            for &i in &stale {
                for place in self.places.iter().flatten() {
                    let (page, stretch) = place[i].clone();
                    if let Some(page) = self.pages.get_mut(page) {
                        give(&mut page.free, stretch);
                    }
                }
            }
        }
        for (&i, (span, _)) in stale.iter().zip(&made) {
            self.spans[i] = *span;
            self.stale[i] = false;
        }
        let mut numbers: Vec<u32> = Vec::new();
        for part in Part::ALL.map(Part::number) {
            for level in 0..LEVELS.len() {
                // (All of a map's one after another, so that chunks side by side can be drawn at once.)
                let runs: Vec<&[usize]> = if whole { vec![&stale] } else { stale.chunks(1).collect() };
                let mut k = 0;
                for run in runs {
                    numbers.clear();
                    let from = k;
                    for &i in run {
                        let named = (i as u32) << 14 | (level as u32) << 12;
                        numbers.extend(made[k].1[level][part].iter().map(|&v| named | v as u32));
                        k += 1;
                    }
                    let (page, mut at) = self.room(device, numbers.len() as u32);
                    if !numbers.is_empty() {
                        queue.write_buffer(&self.pages[page].buffer, at as u64 * 4, bytemuck::cast_slice(&numbers));
                    }
                    for (&i, (_, made)) in run.iter().zip(&made[from..]) {
                        let n = made[level][part].len() as u32;
                        self.places[level][part][i] = (page, at..at + n);
                        at += n;
                    }
                }
            }
        }
        let triangles = |level: usize| made.iter().map(|m| m.1[level].iter().map(Vec::len).sum::<usize>() / 3).sum::<usize>();
        log::debug!(
            "the ground's triangles: {} chunks, {} near by, {} and {} further off, in {:.2} ms ({} pages)",
            stale.len(),
            triangles(0),
            triangles(1),
            triangles(2),
            started.elapsed().as_secs_f64() * 1000.0,
            self.pages.len()
        );
    }

    /// Room for `n` numbers: in which page, and from where.
    fn room(&mut self, device: &wgpu::Device, n: u32) -> (usize, u32) {
        if n == 0 {
            return (0, 0);
        }
        for (i, page) in self.pages.iter_mut().enumerate() {
            if let Some(at) = take(&mut page.free, n) {
                return (i, at);
            }
        }
        // (A little over what is asked for: what is changed by and by lies beside it.)
        let size = PAGE.max(n + n / 8);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground triangles"),
            size: size as u64 * 4,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.pages.push(Page { buffer, free: vec![n..size] });
        (self.pages.len() - 1, 0)
    }

    /// The chunks of `among` that `sight` sees, and how, nearer rows of them first: what is hidden behind them is then not
    /// drawn for nothing.
    pub(crate) fn seen(&self, sight: &Sight, among: Vec<[u32; 2]>) -> Vec<Seen> {
        let size = (CELLS * 16) as f32;
        let sees = |[x, z]: [u32; 2]| {
            let i = z as usize * self.chunks[0] + x as usize;
            let [low, high] = self.spans[i];
            let (low, high) = (Vec3::new(x as f32 * size, low - LEVELS[2].low, z as f32 * size), Vec3::new((x + 1) as f32 * size, high, (z + 1) as f32 * size));
            sight.sees(low, high).then(|| Seen { chunk: i, level: sight.level(low, high), afar: sight.afar(low, high) })
        };
        let mut seen: Vec<Seen> = among.into_iter().filter_map(sees).collect();
        if let Some(eye) = sight.eye {
            seen.sort_by_key(|s| (((s.chunk / self.chunks[0]) as f32 + 0.5) * size - eye.z).abs() as u32);
        }
        seen
    }

    /// Adds `part` of the chunks `seen` to what is to be drawn, those that lie side by side in one.
    pub(crate) fn add<'a>(&self, part: Part, seen: impl Iterator<Item = &'a Seen>, runs: &mut Vec<Run>) {
        for s in seen {
            let (page, stretch) = &self.places[s.level][part.number()][s.chunk];
            match runs.last_mut() {
                _ if stretch.is_empty() => {}
                Some((last, run)) if last == page && run.end == stretch.start => run.end = stretch.end,
                _ => runs.push((*page, stretch.clone())),
            }
        }
    }

    /// Draws them.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass, runs: &[Run]) {
        let mut bound = None;
        for (page, run) in runs {
            if bound != Some(page) {
                pass.set_index_buffer(self.pages[*page].buffer.slice(..), wgpu::IndexFormat::Uint32);
                bound = Some(page);
            }
            pass.draw_indexed(run.clone(), 0, 0..1);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::terrain::BUILT_MARK;

    /// Land of hills, plains, a cliff and a sea, `w` by `h`.
    fn land(w: usize, h: usize) -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, z) = ((i % w) as f32, (i / w) as f32);
                let hills = 14.0 * ((x * 0.21).sin() * (z * 0.17).cos()).max(0.0) * if x > 40.0 { 1.0 } else { 0.0 };
                let cliff = if z > 50.0 && z < 54.0 { (z - 50.0) * 20.0 } else if z >= 54.0 { 80.0 } else { 0.0 };
                let beach = if x < 20.0 { 30.0 - (20.0 - x) * 2.3 } else { 30.0 };
                beach + hills + cliff
            })
            .collect()
    }

    /// Level ground and a slope out of which a vertex stands here and there, or into which it is sunk: by little, by more and
    /// by much, from north to south.
    fn rough(w: usize, h: usize) -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, z) = (i % w, i / w);
                let n = (i as u32).wrapping_mul(2_654_435_761) >> 16;
                let stands = if n % 23 == 0 { (n / 23 % 41) as f32 - 20.0 } else { 0.0 };
                40.0 + x.saturating_sub(40) as f32 * 3.0 + stands * [0.05, 0.3, 1.0][z / 8 % 3]
            })
            .collect()
    }

    fn place_of(k: u16) -> [f32; 2] {
        let k = k as usize % HEM as usize;
        [(k % SIDE) as f32, (k / SIDE) as f32]
    }

    /// Twice the area of a triangle, seen from above (below 0 as all of them are to wind).
    fn area(t: &[u16]) -> f32 {
        let [a, b, c] = [place_of(t[0]), place_of(t[1]), place_of(t[2])];
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }

    /// `None` without a graphics card.
    pub(crate) fn card() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("no graphics card: skipped");
            return None;
        };
        Some(pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device"))
    }

    /// At every quarter of a cell that `list`, a chunk's triangles, are over: where in the chunk that is, how high they are drawn
    /// there and how high the ground is, both as the card has them.
    fn sampled(ground: &Ground, at: [usize; 2], level: &Level, list: &[u16], mut each: impl FnMut([f32; 2], f32, f32)) {
        let c = Corners::of(ground, at, level);
        for t in list.chunks_exact(3) {
            let p = [0, 1, 2].map(|k| place_of(t[k]));
            let all = area(t);
            let [xs, zs] = [0, 1].map(|k| {
                let [low, high] = p.iter().fold([f32::MAX, f32::MIN], |[low, high], p| [low.min(p[k]), high.max(p[k])]);
                (low * 4.0) as usize..(high * 4.0) as usize + 1
            });
            for (x, z) in zs.flat_map(|z| xs.clone().map(move |x| (x, z))) {
                let q = [x as f32 / 4.0, z as f32 / 4.0];
                let part = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / all;
                let parts = [part(p[1], p[2]), part(p[2], p[0]), part(p[0], p[1])];
                if parts.iter().all(|&part| part >= 0.0) {
                    let (i, j) = ((x / 4).min(CELLS - 1), (z / 4).min(CELLS - 1));
                    let cell = c.square([i, j, 1]).map(|k| c.ground[k]);
                    each(q, (0..3).map(|k| parts[k] * c.drawn[t[k] as usize]).sum(), cell_height(cell, q[0] - i as f32, q[1] - j as f32));
                }
            }
        }
    }

    fn covered(list: &[u16]) -> f32 {
        list.chunks_exact(3).map(|t| -area(t) * 0.5).sum()
    }

    #[test]
    fn a_chunk_is_covered_once_and_as_near_the_ground_as_asked() {
        let (w, h) = (74, 70);
        // (And level ground with one vertex out of it on the map's own edge, where every vertex is drawn.)
        let mut bump = vec![40.0; w * h];
        bump[4] = 46.0;
        for heights in [land(w, h), rough(w, h), bump] {
            covered_once_and_near(w, h, &heights);
        }
    }

    fn covered_once_and_near(w: usize, h: usize, heights: &[f32]) {
        // (Its west by a shore, a square in two of them deep, as an odd map would have it: no triangle may lie in two places.)
        let places: Vec<Place> = (0..10 * 9).map(|k| if k % 10 < 3 { Place::Shore } else if k % 2 == 0 { Place::Deep } else { Place::Dry }).collect();
        let ground = Ground { size: [w, h], heights, sea: 12.0, marks: &[], places: &places };
        for level in &LEVELS {
            for at in [[0, 0], [1, 0], [0, 1], [1, 1], [2, 1], [2, 2]] {
                let [dry, shore, bed, deep, void, hem] = chunk(&ground, at, level);
                assert!(void.is_empty() && bed.is_empty());
                for (list, place) in [(&dry, Place::Dry), (&shore, Place::Shore), (&deep, Place::Deep)] {
                    for t in list.chunks_exact(3) {
                        // (Every square it reaches into.)
                        let [xs, zs] = [0, 1].map(|k| {
                            let [low, high] = t.iter().map(|&v| place_of(v)[k] as usize).fold([CELLS, 0], |[low, high], v| [low.min(v), high.max(v)]);
                            at[k] * PLACES + low / PLACED..at[k] * PLACES + high.div_ceil(PLACED)
                        });
                        assert!(zs.clone().all(|z| xs.clone().all(|x| places[z * 10 + x] == place)), "{xs:?}, {zs:?} lies in two");
                    }
                }
                let ground_list = [dry, shore, deep].concat();
                let (cw, ch) = ((w - at[0] * CELLS).min(CELLS), (h - at[1] * CELLS).min(CELLS));
                let triangles: Vec<&[u16]> = ground_list.chunks_exact(3).collect();
                assert!(triangles.iter().all(|t| area(t) < 0.0), "all wind one way");
                assert_eq!(covered(&ground_list), (cw * ch) as f32, "covered once");
                // Every edge but the chunk's own belongs to two triangles: none has a vertex of another's in its middle.
                let mut edges = std::collections::BTreeMap::new();
                for t in &triangles {
                    for k in 0..3 {
                        let (a, b) = (t[k], t[(k + 1) % 3]);
                        *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
                let hems: std::collections::BTreeSet<(u16, u16)> = hem.chunks_exact(6).map(|q| (q[0].min(q[1]), q[0].max(q[1]))).collect();
                let rim = |a: u16, b: u16| {
                    let (a, b) = (place_of(a), place_of(b));
                    [0, 1].iter().any(|&k| a[k] == b[k] && (a[k] == 0.0 || a[k] == [cw, ch][k] as f32))
                };
                let map_edge = |a: u16, b: u16| {
                    let on = |k: usize, v: f32| place_of(a)[k] == v && place_of(b)[k] == v;
                    at[0] == 0 && on(0, 0.0) || at[1] == 0 && on(1, 0.0) || at[0] * CELLS + cw == w && on(0, cw as f32) || at[1] * CELLS + ch == h && on(1, ch as f32)
                };
                for (&(a, b), &n) in &edges {
                    assert_eq!(n, if rim(a, b) { 1 } else { 2 }, "{a} - {b} at {at:?}");
                    assert_eq!(hems.contains(&(a, b)), rim(a, b) && !map_edge(a, b), "a hem from the chunk's edges, but for the map's own");
                }
                // And everywhere it lies as its level has it, never over the ground.
                sampled(&ground, at, level, &ground_list, |p, height, is| {
                    let vertex = p.iter().all(|v| v.fract() == 0.0);
                    let least = is - if vertex { level.room(is, ground.sea) } else { level.low };
                    assert!(height <= is + 2.0 * OVER && height >= least - 2.0 * OVER, "{height} for {is} at {p:?} of {at:?}");
                    assert!(!vertex || (height >= ground.sea) == (is >= ground.sea) || (is - ground.sea).abs() < 0.2, "never across the sea's level");
                });
            }
        }
    }

    #[test]
    fn level_ground_takes_few_triangles_and_the_maps_own_edges_every_vertex() {
        let (w, h) = (96, 96);
        let heights = vec![40.0; w * h];
        let ground = Ground { size: [w, h], heights: &heights, sea: 0.0, marks: &[], places: &[] };
        // (The chunk in its middle, a square of it by a shore.)
        let places: Vec<Place> = (0..144).map(|k| if k == 5 * 12 + 5 { Place::Shore } else { Place::Dry }).collect();
        for (level, (squares, parted)) in LEVELS.iter().zip([(16, [15, 1]), (4, [6, 1]), (1, [6, 1])]) {
            let [inside, ..] = chunk(&ground, [1, 1], level);
            assert_eq!(inside.len(), squares * 6, "a chunk amid the map");
            let [dry, shore, ..] = chunk(&Ground { places: &places, ..ground }, [1, 1], level);
            assert_eq!(covered(&dry) + covered(&shore), 1024.0);
            assert_eq!((covered(&shore), [dry.len() / 6 >= parted[0], shore.len() / 6 >= parted[1]]), (64.0, [true; 2]));
            let [corner, ..] = chunk(&ground, [0, 0], level);
            let there: std::collections::BTreeSet<u16> = corner.iter().copied().collect();
            assert!((0..SIDE).all(|k| there.contains(&(k as u16)) && there.contains(&((k * SIDE) as u16))), "the land beyond begins at each of them");
        }
    }

    #[test]
    fn the_void_is_left_out_and_kept_apart() {
        let (w, h) = (64, 48);
        let heights = vec![40.0; w * h];
        // Void from column 10 on, something built across it at row 8.
        let marks: Vec<f32> = (0..w * h).map(|i| if i % w < 10 { 0.0 } else if i / w == 8 { VOID_MARK + BUILT_MARK } else { VOID_MARK }).collect();
        let ground = Ground { size: [w, h], heights: &heights, sea: 0.0, marks: &marks, places: &[] };
        let [rock, _, _, _, void, hem] = chunk(&ground, [0, 0], &LEVELS[0]);
        assert_eq!(covered(&void) + covered(&rock), 1024.0);
        // (The rock ends between columns 9 and 10; the cells between are ground where a corner of theirs is.)
        assert_eq!(covered(&rock), 10.0 * 32.0);
        // No hem hangs from the void.
        assert!(!hem.is_empty() && hem.chunks_exact(6).all(|q| place_of(q[0])[0] < 10.0 || place_of(q[1])[0] < 10.0));
    }

    #[test]
    fn further_off_the_ground_is_drawn_in_fewer() {
        let everywhere = [Vec4::new(0.0, 0.0, 0.0, 1.0); 6];
        let (low, high) = (Vec3::new(0.0, 20.0, 0.0), Vec3::new(512.0, 90.0, 512.0));
        // TA's camera: by its zoom alone, no more than half a pixel off.
        let ta = |pixels: f32| Sight { planes: everywhere, eye: None, pixels }.level(low, high);
        assert_eq!([4.0, 1.6, 0.7, 0.6, 0.2, 0.16, 0.05].map(ta), [0, 0, 0, 1, 1, 2, 2]);
        // From above and from the side, by how near the nearest of it is.
        let from = |eye: Vec3| Sight { planes: everywhere, eye: Some(eye), pixels: 1000.0 }.level(low, high);
        assert_eq!([200.0, 1000.0, 1700.0, 5900.0, 6200.0].map(|up| from(Vec3::new(256.0, 90.0 + up, 256.0))), [0, 0, 1, 1, 2]);
        assert_eq!([2800.0, 3200.0, 11_000.0, 13_000.0].map(|off| from(Vec3::new(512.0 + off, 60.0, 256.0))), [0, 1, 1, 2], "its steps show whole from the side");
        // Nothing of what it is made of shows from where a pixel spans more than two units and a half, wherever that is.
        let afar = |eye: Option<Vec3>, pixels: f32| Sight { planes: everywhere, eye, pixels }.afar(low, high);
        assert_eq!([1.6, 0.45, 0.38, 0.1].map(|zoom| afar(None, zoom)), [false, false, true, true]);
        assert_eq!([1000.0, 2500.0, 2700.0].map(|up| afar(Some(Vec3::new(256.0, 90.0 + up, 256.0)), 1000.0)), [false, false, true]);
        // And what lies behind a plane is not seen.
        let ahead = Sight { planes: [Vec4::new(1.0, 0.0, 0.0, -600.0), everywhere[0], everywhere[0], everywhere[0], everywhere[0], everywhere[0]], eye: None, pixels: 1.0 };
        assert!(!ahead.sees(low, high) && ahead.sees(low + Vec3::X * 512.0, high + Vec3::X * 512.0));
    }

    #[test]
    fn room_given_back_is_had_again() {
        let mut free = vec![0..100];
        let at: Vec<u32> = [30, 20, 50].map(|n| take(&mut free, n).unwrap()).to_vec();
        assert_eq!((at, free.len()), (vec![0, 30, 50], 0));
        assert!(take(&mut free, 1).is_none());
        give(&mut free, 50..100);
        give(&mut free, 0..30);
        assert_eq!(free, vec![0..30, 50..100]);
        assert_eq!(take(&mut free, 40), Some(50), "where it fits");
        give(&mut free, 30..50);
        assert_eq!(free, vec![0..50, 90..100], "joined with what lies before it");
        give(&mut free, 50..90);
        give(&mut free, 7..7);
        assert_eq!(free, vec![0..100]);
    }

    /// Chunks that lie side by side at one level are drawn at once, and only those that changed are made anew.
    #[test]
    fn a_maps_triangles_lie_in_order_and_change_chunk_by_chunk() {
        let Some((device, queue)) = card() else { return };
        let (w, h) = (128usize, 96usize);
        let mut heights = land(w, h);
        let mut mesh = Mesh::new([4, 3]);
        let all: Vec<[u32; 2]> = (0..3).flat_map(|z| (0..4).map(move |x| [x, z])).collect();
        let sight = Sight { planes: [Vec4::new(0.0, 0.0, 0.0, 1.0); 6], eye: None, pixels: 1.6 };
        let runs = |mesh: &Mesh, part: Part| {
            let mut runs = Vec::new();
            mesh.add(part, mesh.seen(&sight, all.clone()).iter(), &mut runs);
            runs
        };
        mesh.lay(&device, &queue, &Ground { size: [w, h], heights: &heights, sea: 12.0, marks: &[], places: &[] });
        assert!(mesh.stale.iter().all(|s| !s));
        assert_eq!((runs(&mesh, Part::Ground(Place::Dry)).len(), runs(&mesh, Part::Hem).len(), runs(&mesh, Part::Void).len()), (1, 1, 0), "all of it at once");
        let whole = |mesh: &Mesh| runs(mesh, Part::Ground(Place::Dry)).iter().map(|r| r.1.end - r.1.start).sum::<u32>();
        let before = whole(&mesh);
        // A pad laid across two chunks' edge, in the chunks' first row.
        for z in 10..14 {
            for x in 60..68 {
                heights[z * w + x] = 55.0;
            }
        }
        mesh.changed([60, 10, 68, 14]);
        assert_eq!(mesh.stale.iter().enumerate().filter(|s| *s.1).map(|s| s.0).collect::<Vec<_>>(), [1, 2]);
        mesh.changed([64, 32, 65, 33]);
        assert_eq!(mesh.stale.iter().enumerate().filter(|s| *s.1).map(|s| s.0).collect::<Vec<_>>(), [1, 2, 5, 6], "those that share the corner");
        mesh.lay(&device, &queue, &Ground { size: [w, h], heights: &heights, sea: 12.0, marks: &[], places: &[] });
        assert!(whole(&mesh) > before);
        // And where a chunk lies otherwise than before, that one alone is made anew, its squares kept apart.
        let places: Vec<Place> = (0..16 * 12).map(|k| if k == 5 * 16 + 5 { Place::Shore } else { Place::Dry }).collect();
        mesh.anew(5);
        assert_eq!(mesh.stale.iter().enumerate().filter(|s| *s.1).map(|s| s.0).collect::<Vec<_>>(), [5]);
        mesh.lay(&device, &queue, &Ground { size: [w, h], heights: &heights, sea: 12.0, marks: &[], places: &places });
        assert_eq!(runs(&mesh, Part::Ground(Place::Shore)).len(), 1);
        // And no two stretches of a page overlap, free ones and used.
        for (p, page) in mesh.pages.iter().enumerate() {
            let mut stretches: Vec<Range<u32>> = mesh.places.iter().flatten().flatten().filter(|(at, run)| *at == p && !run.is_empty()).map(|r| r.1.clone()).chain(page.free.iter().cloned()).collect();
            stretches.sort_by_key(|r| r.start);
            assert_eq!(stretches.first().map(|r| r.start), Some(0));
            assert!(stretches.windows(2).all(|s| s[0].end == s[1].start) && stretches.last().is_some_and(|r| r.end as u64 * 4 == page.buffer.size()), "{stretches:?}");
        }
    }

    /// A function of a shader's source, whole.
    pub(crate) fn of<'a>(source: &'a str, name: &str) -> &'a str {
        let from = source.find(&format!("fn {name}(")).expect(name);
        &source[from..from + source[from..].find("\n}\n").expect("its end") + 3]
    }

    /// What the card makes of each of `asked` by `answer` (WGSL of its `p`), with the functions `given` and the layers of
    /// `picture` to look at (`layers`, through `filtered`); `params` are the map's cells and the sea's level.
    pub(crate) fn answered((device, queue): &(wgpu::Device, wgpu::Queue), given: &str, answer: &str, params: [f32; 3], (w, h, picture): (u32, u32, &[u8]), asked: &[[f32; 4]]) -> Vec<[f32; 4]> {
        use crate::compiling::Pipelines as _;
        use wgpu::util::DeviceExt as _;
        let source = format!(
            r#"
struct Params {{ cells: vec2<u32>, sea: f32, pad: f32 }};
@group(0) @binding(0) var<storage, read_write> at: array<vec4<f32>>;
@group(0) @binding(1) var<uniform> params: Params;
@group(0) @binding(2) var layers: texture_2d_array<f32>;
@group(0) @binding(3) var filtered: sampler;
{given}
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    _ = params.sea;
    let p = at[id.x];
    at[id.x] = {answer};
}}
"#
        );
        let module = crate::util::shader_standalone(device, "asked", &source);
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: picture.len() as u32 / (w * h * 4) };
        let texture = wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] };
        let texture = device.create_texture_with_data(queue, &texture, wgpu::util::TextureDataOrder::LayerMajor, picture);
        let around = wgpu::AddressMode::Repeat;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, address_mode_u: around, address_mode_v: around, ..Default::default() });
        let at = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(asked), usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC });
        let params = [params[0] as u32, params[1] as u32, params[2].to_bits(), 0];
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM });
        let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: at.size(), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: at.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(asked.len() as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&at, 0, &read, 0, at.size());
        queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let mapped = read.get_mapped_range(..).unwrap();
        bytemuck::pod_collect_to_vec(&mapped)
    }

    /// The shaders let corners down as is reckoned here, and read the normals that are laid beside the heights.
    #[test]
    fn the_shaders_go_by_the_same() {
        let Some(card) = card() else { return };
        let (w, h) = (74u32, 70u32);
        let heights = land(w as usize, h as usize);
        let given = [shader_constants().as_str(), of(include_str!("shaders/terrain_common.wgsl"), "ground_normal"), of(include_str!("shaders/terrain.wgsl"), "drawn_height")].concat();
        let given = given.replace("terrain_ao", "layers").replace("linear_clamp", "filtered");
        // (Four layers of nothing before the normals.)
        let mut texels = vec![[0u8; 4]; (w * h * 4) as usize];
        texels.extend(crate::terrain::normals(&heights, w, h, [0, 0, w, h]));
        // At vertices, and between two of them, within the map; heights round the sea's level, 12, and far from it.
        let asked: Vec<[f32; 4]> = (0..900).map(|i| [((i * 7) % 2336) as f32 * 0.5, ((i * 13) % 2208) as f32 * 0.5, (i % 90) as f32 * 0.5, (i % 3) as f32]).collect();
        let got = answered(&card, &given, "vec4<f32>(ground_normal(p.xy), drawn_height(p.z, u32(p.w)))", [w as f32, h as f32, 12.0], (w, h, texels.as_flattened()), &asked);
        let height = |x: i32, z: i32| heights[(z.unsigned_abs().min(h - 1) * w + x.unsigned_abs().min(w - 1)) as usize];
        let normal = |x: i32, z: i32| Vec3::new(height(x - 1, z) - height(x + 1, z), 32.0, height(x, z - 1) - height(x, z + 1)).normalize();
        for (asked, got) in asked.iter().zip(&got) {
            let level = &LEVELS[asked[3] as usize];
            assert!((got[3] - level.sunk(asked[2], 12.0)).abs() < 1e-4, "{asked:?} is drawn at {}", got[3]);
            let (n, x, z) = (Vec3::new(got[0], got[1], got[2]), asked[0] / 16.0, asked[1] / 16.0);
            assert!((n.length() - 1.0).abs() < 1e-3);
            let round = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| normal(x as i32 + dx, z as i32 + dz));
            if x.fract() == 0.0 && z.fract() == 0.0 {
                assert!(n.distance(round[0]) < 2e-3, "{n} for {} at {x}, {z}", round[0]);
            } else {
                let mix = (round[0] * (1.0 - x.fract()) + round[1] * x.fract()) * (1.0 - z.fract()) + (round[2] * (1.0 - x.fract()) + round[3] * x.fract()) * z.fract();
                let apart = round.iter().map(|r| r.distance(round[0])).fold(0.0, f32::max);
                assert!(n.distance(mix.normalize()) < 0.01 + 0.25 * apart, "{n} for {} at {x}, {z}", mix.normalize());
            }
        }
    }

    /// What the installed maps' ground is drawn in: the length of its triangles' edges, where the card shades a pixel more
    /// than once, and its vertices and triangles, against two triangles a cell. And that none of it stands over the ground.
    #[test]
    #[ignore = "surveys every map of the install"]
    fn the_ground_of_every_installed_map() {
        use rayon::prelude::*;
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        vfs.mount_builtin();
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        let told = std::env::var("TA_LEVELS").unwrap_or_default();
        let tried: Vec<Level> = told
            .split(';')
            .filter(|l| !l.is_empty())
            .map(|l| {
                let v: Vec<f32> = l.split(',').map(|v| v.parse().unwrap()).collect();
                Level { low: v[0], sink: v[1], block: v[2] as usize }
            })
            .collect();
        let levels: &[Level] = if tried.is_empty() { &LEVELS } else { &tried };
        let rows: Vec<_> = maps
            .par_iter()
            .filter_map(|path| {
                let map = vfs.read_opt(path).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok())?;
                let (w, h) = (map.width as usize, map.height as usize);
                let heights = crate::terrain_surface::display_heights(map.width, map.height, &map.heights, map.sea_level as f32, false);
                let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), display: heights.clone(), sea_level: map.sea_level as f32 };
                let places = ground_places::places(&field, ground_places::Liquid::Water, None, ground_places::within(&field, [0, 0, map.width, map.height]));
                let ground = Ground { size: [w, h], heights: &heights, sea: map.sea_level as f32, marks: &[], places: &places };
                let mut said = format!("{:<34} {w:>4}x{h:<4}", path.trim_start_matches("maps/"));
                let mut shares = vec![[0.0; 3]; levels.len()];
                let mut took = std::time::Duration::ZERO;
                let mut over = 0f32;
                for (level, share) in levels.iter().zip(&mut shares) {
                    let (mut edges, mut triangles, mut corners) = (0.0, 0, 0);
                    for at in (0..h.div_ceil(CELLS)).flat_map(|z| (0..w.div_ceil(CELLS)).map(move |x| [x, z])) {
                        let started = std::time::Instant::now();
                        let made = chunk(&ground, at, level);
                        took += started.elapsed();
                        let list = made[..Place::ALL.len()].concat();
                        sampled(&ground, at, level, &list, |_, height, is| over = over.max(height - is));
                        triangles += list.len() / 3;
                        corners += list.iter().collect::<std::collections::BTreeSet<_>>().len();
                        for t in list.chunks_exact(3) {
                            let p = [place_of(t[0]), place_of(t[1]), place_of(t[2])];
                            edges += (0..3).map(|k| ((p[k][0] - p[(k + 1) % 3][0]).powi(2) + (p[k][1] - p[(k + 1) % 3][1]).powi(2)).sqrt() * 0.5).sum::<f32>();
                        }
                    }
                    let cells = (w * h) as f32;
                    *share = [edges / (cells * (2.0 + 2f32.sqrt())), triangles as f32 / (cells * 2.0), corners as f32 / (cells * 6.0)];
                    said += &format!("   {:>3.0}% {:>3.0}% {:>3.0}%", share[0] * 100.0, share[1] * 100.0, share[2] * 100.0);
                }
                Some((said, shares, took.as_secs_f64() * 1000.0, over))
            })
            .collect();
        println!("edges, triangles and vertices left at each level, of two triangles a cell; how long that took; how far it stands over the ground");
        for (said, _, took, over) in &rows {
            println!("{said}   {took:>5.1} ms  {over:.4}");
        }
        for (k, what) in ["edges", "triangles", "vertices"].iter().enumerate() {
            println!("{what}: {}", (0..levels.len()).map(|l| format!("{:.1}%  ", rows.iter().map(|r| r.1[l][k]).sum::<f32>() / rows.len() as f32 * 100.0)).collect::<String>());
        }
        println!("all in {:.0} ms of one core", rows.iter().map(|r| r.2).sum::<f64>());
        assert!(rows.iter().all(|r| r.3 <= 2.0 * OVER), "over the ground on {} maps", rows.iter().filter(|r| r.3 > 2.0 * OVER).count());
    }
}
