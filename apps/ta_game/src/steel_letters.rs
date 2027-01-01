//! Signs of steel letters standing on the battlefield: the names of the credits' film
//! (`credits_show.rs`), and of any staged scene that has a `[[shot]]` (`stage.rs`).
//!
//! A sign is a card's lines set out in columns ([`Line`]), every line on a rail of its own between
//! posts, as large as the room it is given lets it be ([`set_out`]). Its letters are the
//! interface's own, cut out of plate (`ta_ui::mint::armour::pieces`) and made solid
//! (`ta_render::letters`): a title's in several plates a letter, a name's whole.
//!
//! Every plate has a way of its own to come ([`Come`]: leaping together out of the wreckage, falling
//! from the sky, springing up as a range's targets do, built by the nanolathe, risen out of the ground,
//! cooling from red heat) and to go ([`Go`]: blown apart, toppled, dropped, burnt away by a
//! D-gun, sunk, trampled down). They come by the clock alone; what is knocked loose falls, tumbles and
//! comes to lie on the ground step by step ([`Loose`]). What is to be seen and heard of it beside
//! the letters themselves (sparks, dust, a flash) is told in [`Cue`]s, which the battle's effects
//! play.
//!
//! Presentation only: nothing here feeds back into the simulation.

use std::sync::Arc;

use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec3Swizzles as _, vec2, vec3};
use serde::Deserialize;
use ta_render::PointLight;
use ta_render::letters::{Part, Run, Shapes, Solid};
use ta_ui::mint::armour;

/// What a line is painted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paint {
    /// The names.
    #[default]
    Cream,
    /// What they did.
    Lichen,
}

impl Paint {
    /// Linear.
    fn colour(self) -> Vec3 {
        match self {
            Paint::Cream => vec3(0.52, 0.50, 0.385),
            Paint::Lichen => vec3(0.33, 0.39, 0.155),
        }
    }
}

/// The boards behind the letters: the interface's own near-black plates.
const BOARD: Vec3 = vec3(0.026, 0.030, 0.032);

/// A line of a sign.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub words: String,
    /// How high its capitals stand, beside a name's.
    pub size: f32,
    pub paint: Paint,
    /// Room over it, in names' capitals.
    pub gap: f32,
    /// Its letters cut into plates (a title's), not whole.
    pub cut: bool,
}

/// A card's lines as they are set out: some over all of it, and the others in columns under them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrangement {
    pub head: Vec<Line>,
    pub columns: Vec<Vec<Line>>,
}

/// How a sign comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Come {
    /// It stands there.
    #[default]
    Stand,
    /// Its plates leap together out of the wreckage lying about.
    Gather,
    /// Its letters fall from the sky onto their rails, line after line.
    Slam,
    /// Its lines spring up one after the other, as a range's targets do.
    Spring,
    /// The nanolathe builds it from the foot up.
    Nano,
    /// It rises out of the ground or the sea.
    Rise,
    /// Just cast: it stands there, cooling from red heat.
    Forge,
}

/// How a sign goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Go {
    /// The picture cuts away from it.
    #[default]
    Stay,
    /// Blown apart.
    Blast,
    /// It topples over, away from who reads it.
    Topple,
    /// Its bolts give way: every plate drops.
    Drop,
    /// A D-gun burns it away, from the left to the right.
    Dgun,
    /// It sinks where it stands.
    Sink,
    /// Whatever walks through it knocks its plates down.
    Trample,
}

/// A sign, and when: every time in the scene's seconds.
#[derive(Clone, Debug)]
pub struct Spec {
    /// Every way its card may be set out: the one is taken that makes its letters the largest.
    pub ways: Vec<Arrangement>,
    /// Where the middle of its foot stands (on the ground).
    pub at: Vec3,
    /// The way its front looks (radians, none north, a quarter east), and how far it leans back.
    pub facing: f32,
    pub lean: f32,
    /// The most it is wide and high (world px), and how far over the ground its lowest line is.
    pub room: Vec2,
    pub foot: f32,
    pub come: Come,
    pub go: Go,
    /// When it is first seen, when it is whole, when it goes, and when it is seen no more.
    pub from: f32,
    pub whole: f32,
    pub leave: f32,
    pub until: f32,
    /// How long the music's beat is there.
    pub beat: f32,
    /// Where what blows it apart goes off (right, up and out of its foot's middle), and which weapon's
    /// blast that is.
    pub blast: Vec3,
    pub weapon: Option<Arc<str>>,
    /// How strongly lamps at its foot light it (by night), and how much its paint shines of
    /// itself.
    pub lamps: f32,
    pub shine: f32,
    /// Dark plates behind its lines (by day: its letters stand clear of any sky before them).
    pub boards: bool,
}

impl Spec {
    /// It stands there from the first, and stays (reduced motion).
    pub fn stand_still(&mut self) {
        (self.come, self.go) = (Come::Stand, Go::Stay);
    }
}

/// What a sign does that the battle's effects show.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    /// A plate locks into its place there, its front looking that way.
    Lock { at: Vec3, out: Vec3, green: bool },
    /// Something heavy comes down there, this wide.
    Slam { at: Vec3, wide: f32 },
    /// It is blown apart from there, by that weapon's blast.
    Blast { at: Vec3, wide: f32, weapon: Option<Arc<str>> },
    /// A plate burns away there.
    Burn { at: Vec3 },
    /// The nanolathe works along there (from, to).
    Build { from: Vec3, to: Vec3 },
    /// It breaks through the ground or the water there, this wide.
    Break { at: Vec3, wide: f32 },
}

// ---- Setting it out --------------------------------------------------------------------------

/// A line as it is set out: where it begins and how high its letters' feet stand (in the sign's own
/// space, world px), and how large its letters' units are.
struct Set {
    letters: armour::Line,
    left: f32,
    base: f32,
    scale: f32,
    paint: Paint,
    /// Which line of its column it is, from the top.
    row: usize,
}

/// A bar of its frame: its middle, how far it goes each way from there, and how it is turned about
/// its length across the sign.
struct Bar {
    middle: Vec3,
    half: Vec3,
    turn: f32,
    row: usize,
}

/// A plate behind a line: its lower left and upper right corners in the sign's space.
struct Board {
    low: Vec2,
    high: Vec2,
    row: usize,
}

struct Layout {
    lines: Vec<Set>,
    bars: Vec<Bar>,
    boards: Vec<Board>,
    size: Vec2,
    rows: usize,
    /// How high a name's capitals are.
    unit: f32,
    /// How thick its letters are.
    deep: f32,
}

/// Room between two columns, over each side of one, and under a line, in names' capitals (the last, in the line's own).
const BETWEEN: f32 = 1.5;
const BESIDE: f32 = 0.35;
const UNDER: f32 = 0.34;
/// The least there is under a line, in names' capitals: small ones too stand clear of the rail under them.
const UNDER_LEAST: f32 = 0.24;
/// Room between what stands over all the columns and them.
const HEAD: f32 = 0.35;
/// The largest a name's capitals are, of the sign's height.
const LARGEST: f32 = 0.56;
/// Plates of a title's letters are about this large each way (the letters' units: capitals are 200).
const TILE: f32 = 150.0;
/// How far the front of a rail stands back behind the letters' on it, of how thick they are (and at least, in px: more
/// than their edges are bevelled). What reaches under its line, a J, a Q, a comma, a cedilla, passes before the rail: with
/// both fronts in one plane each showed through the other, and flickered.
const BEHIND: f32 = 0.16;
const BEHIND_LEAST: f32 = 0.9;

/// A line and its letters, cut.
type Cut<'a> = (&'a Line, armour::Line);

/// How wide a line is, in names' capitals.
fn wide((line, letters): &Cut<'_>) -> f32 {
    letters.wide / armour::Line::CAPITALS * line.size
}

/// The room under a line, in names' capitals.
fn under(line: &Line) -> f32 {
    (line.size * UNDER).max(UNDER_LEAST)
}

/// How high lines are, one over the other.
fn high(lines: &[Cut<'_>]) -> f32 {
    lines.iter().enumerate().map(|(i, (l, _))| if i == 0 { 0.0 } else { l.gap } + l.size + under(l)).sum()
}

fn cut(lines: &[Line]) -> Vec<Cut<'_>> {
    lines.iter().filter_map(|l| Some((l, armour::pieces(l.words.trim(), if l.cut { TILE } else { f32::INFINITY })?))).filter(|(_, p)| !p.pieces.is_empty()).collect()
}

/// Sets a card out the way that makes its letters the largest in `room`, its lowest line `foot` over the ground.
/// Nothing where there is nothing to set.
fn set_out(ways: &[Arrangement], room: Vec2, foot: f32) -> Option<Layout> {
    ways.iter().filter_map(|w| set_out_so(w, room, foot)).max_by(|a, b| a.unit.total_cmp(&b.unit))
}

fn set_out_so(way: &Arrangement, room: Vec2, foot: f32) -> Option<Layout> {
    let head = cut(&way.head);
    let columns: Vec<Vec<Cut<'_>>> = way.columns.iter().map(|c| cut(c)).filter(|c| !c.is_empty()).collect();
    if head.is_empty() && columns.is_empty() { return None; }
    let widths: Vec<f32> = columns.iter().map(|c| c.iter().map(wide).fold(0.0, f32::max) + 2.0 * BESIDE).collect();
    let all = widths.iter().sum::<f32>() + BETWEEN * columns.len().saturating_sub(1) as f32;
    let across = all.max(head.iter().map(wide).fold(0.0, f32::max) + 2.0 * BESIDE);
    let crown = if head.is_empty() { 0.0 } else { high(&head) + if columns.is_empty() { 0.0 } else { HEAD } };
    let up = crown + columns.iter().map(|c| high(c)).fold(0.0, f32::max);
    let unit = (room.x / across).min(room.y / up).min(room.y * LARGEST);
    let rows = head.len() + columns.iter().map(Vec::len).max().unwrap_or(0);
    let mut l = Layout { lines: Vec::new(), bars: Vec::new(), boards: Vec::new(), size: vec2(across, up) * unit + vec2(0.0, foot), rows, deep: (unit * 0.17).clamp(3.0, 16.0), unit };
    let first = head.len();
    let headed = first > 0;
    if headed { l.rack(head, 0.0, across, up, 0, foot, columns.is_empty()); }
    let mut left = -all / 2.0;
    let several = columns.len();
    for (k, (column, wide)) in columns.into_iter().zip(widths).enumerate() {
        l.rack(column, left + wide / 2.0, wide, up - crown, first, foot, true);
        left += wide + BETWEEN;
        // (What stands over them all stands on their posts.)
        if headed && (k == 0 || k + 1 == several) { l.raise(); }
    }
    Some(l)
}

impl Layout {
    /// Lines one over the other about `middle`, the first of them `top` over the foot, each on a rail as wide as they
    /// all are; between posts, where it is to stand on the ground. (In names' capitals.)
    #[allow(clippy::too_many_arguments)]
    fn rack(&mut self, lines: Vec<Cut<'_>>, middle: f32, wide: f32, top: f32, first: usize, foot: f32, stands: bool) {
        let (unit, deep) = (self.unit, self.deep);
        let half = wide * unit / 2.0;
        let mut y = top;
        let mut crown = 0.0f32;
        // (Where the rail over a line's board is: over the first, a little over its letters.)
        let mut over = None;
        for (row, (line, letters)) in lines.into_iter().enumerate() {
            if row > 0 { y -= line.gap; }
            y -= line.size;
            let base = foot + y * unit;
            let size = line.size * unit;
            crown = crown.max(base + size);
            let scale = size / armour::Line::CAPITALS;
            let thick = (size * 0.045).clamp(0.9, 3.2);
            // (From the posts behind it to a little behind the letters' front.)
            let (back, front) = (-deep * 0.74, deep / 2.0 - (deep * BEHIND).max(BEHIND_LEAST));
            self.bars.push(Bar { middle: vec3(middle * unit, base - thick - 0.2, (back + front) / 2.0), half: vec3(half, thick, (front - back) / 2.0), turn: 0.0, row: first + row });
            self.lines.push(Set { left: middle * unit - letters.wide * scale / 2.0, letters, base, scale, paint: line.paint, row: first + row });
            self.board(middle * unit, half, base - 0.2, over.unwrap_or(base + size + unit * 0.16), first + row);
            over = Some(base - 2.0 * thick - 0.2);
            y -= under(line);
        }
        if stands { self.posts(middle * unit, half, crown - unit * 0.12); }
    }

    /// The board behind a line between two heights: several plates beside each other, no two rows cut alike.
    fn board(&mut self, middle: f32, half: f32, low: f32, high: f32, row: usize) {
        let tall = high - low;
        if tall < 1.0 { return; }
        let count = (half * 2.0 / (tall * 2.4).clamp(30.0, 92.0)).round().max(1.0) as usize;
        let cut = |k: usize| {
            let off = if k == 0 || k == count { 0.0 } else { (luck(row * 31 + k, 7) - 0.5) * 0.5 };
            middle - half + half * 2.0 * (k as f32 + off) / count as f32
        };
        self.boards.extend((0..count).map(|k| Board { low: vec2(cut(k), low), high: vec2(cut(k + 1), high), row }));
    }

    /// Posts `half` either side of `middle`, and in between where that is far, up to `top`; each with a brace to the
    /// ground behind it.
    fn posts(&mut self, middle: f32, half: f32, top: f32) {
        let post = (self.unit * 0.075).clamp(1.5, 4.5);
        let count = 2 + (half * 2.0 / 230.0) as usize;
        for k in 0..count {
            let x = middle - half + post + 2.0 * (half - post) * k as f32 / (count - 1) as f32;
            let z = -self.deep * 0.74 - post;
            // (Into the ground: it is not level under a wide one.)
            let down = -30.0;
            self.bars.push(Bar { middle: vec3(x, (top + down) / 2.0, z), half: vec3(post, (top - down) / 2.0, post), turn: 0.0, row: 0 });
            let (a, b) = (vec2(top * 0.72, z), vec2(-14.0, z - top * 0.5 - 14.0));
            let along = a - b;
            self.bars.push(Bar { middle: vec3(x, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0), half: vec3(post * 0.62, along.length() / 2.0, post * 0.62), turn: along.y.atan2(along.x), row: 0 });
        }
    }

    /// The posts of the column set out last carried on up to what stands over them all.
    fn raise(&mut self) {
        let top = self.size.y - self.unit * 0.12;
        for bar in self.bars.iter_mut().rev().take_while(|b| b.turn != 0.0 || b.half.y > b.half.x) {
            if bar.turn != 0.0 { continue; }
            let down = bar.middle.y - bar.half.y;
            if top > bar.middle.y + bar.half.y {
                bar.middle.y = (top + down) / 2.0;
                bar.half.y = (top - down) / 2.0;
            }
        }
    }
}

// ---- A sign -----------------------------------------------------------------------------------

/// What a piece of a sign is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A letter, or a plate of one.
    Letter,
    /// A plate behind them.
    Board,
    /// A rail, a post or a brace.
    Bar,
}

/// A plate or a bar of a sign.
struct Piece {
    /// Its middle where it belongs, in the sign's space (right, up, out), and how it is turned
    /// there.
    rest: Vec3,
    turn: Quat,
    /// How far it reaches each way.
    half: Vec3,
    kind: Kind,
    row: usize,
    /// How far across the sign it is (0 its left end, 1 its right).
    across: f32,
    paint: Vec3,
    worn: f32,
    /// Three numbers of its own (0..1).
    luck: Vec3,
    /// When it is in its place.
    locks: f32,
}

/// A piece knocked loose.
#[derive(Clone, Copy, Debug)]
struct Loose {
    at: Vec3,
    speed: Vec3,
    turn: Quat,
    spin: Vec3,
    still: bool,
}

/// How fast what is loose falls (px/s²): a tank is some forty px long.
const FALL: f32 = 520.0;
/// The steps it is moved on in.
const STEP: f32 = 1.0 / 90.0;

impl Loose {
    /// How far under its middle it reaches as it is turned.
    fn under(&self, half: Vec3) -> f32 {
        let m = Mat3::from_quat(self.turn);
        m.x_axis.y.abs() * half.x + m.y_axis.y.abs() * half.y + m.z_axis.y.abs() * half.z
    }

    /// Moved on by `dt` over the ground (`ground` its height at x, z; `sea` the water's). Whether it came down hard.
    fn step(&mut self, dt: f32, half: Vec3, ground: &dyn Fn(f32, f32) -> f32, sea: f32) -> bool {
        if self.still { return false; }
        let floor = ground(self.at.x, self.at.z);
        let wet = floor < sea && self.at.y < sea;
        self.speed.y -= FALL * if wet { 0.25 } else { 1.0 } * dt;
        if wet { self.speed *= (-dt * 3.0f32).exp(); }
        self.at += self.speed * dt;
        let turned = self.spin * dt;
        if turned.length_squared() > 1e-12 { self.turn = (Quat::from_scaled_axis(turned) * self.turn).normalize(); }
        let floor = ground(self.at.x, self.at.z);
        let low = self.at.y - self.under(half) - floor;
        if low > 0.0 { return false; }
        self.at.y -= low;
        let hard = self.speed.y < -90.0;
        if self.speed.y < 0.0 { self.speed.y *= -0.28; }
        self.speed.x *= 0.62;
        self.speed.z *= 0.62;
        self.spin *= 0.55;
        // It turns to lie flat, on its front or its back.
        let flat = self.turn * Vec3::Z;
        let to = if flat.y >= 0.0 { Vec3::Y } else { Vec3::NEG_Y };
        let over = Quat::from_rotation_arc(flat.normalize_or(Vec3::Y), to);
        self.turn = (Quat::IDENTITY.slerp(over, 0.22) * self.turn).normalize();
        if self.speed.length() < 26.0 && flat.y.abs() > 0.985 {
            self.still = true;
            self.turn = (over * self.turn).normalize();
            self.at.y = floor + self.under(half);
        }
        hard
    }
}

/// A sign standing, coming or going.
pub struct Sign {
    spec: Spec,
    pieces: Vec<Piece>,
    loose: Vec<Option<Loose>>,
    /// Its parts among all the shapes there are: the first of them, and their triangles.
    first: u32,
    triangles: std::ops::Range<u32>,
    /// From its own space into the world.
    stand: Affine3A,
    size: Vec2,
    deep: f32,
    /// The scene's seconds as it was seen last.
    clock: f32,
    /// What it did already.
    left: bool,
}

/// A number of its own for the `k`th of them (0..1).
fn luck(k: usize, which: u32) -> f32 {
    let mut h = (k as u32).wrapping_mul(0x9E37_79B9) ^ which.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How long a letter falls from the sky, how a line springs up, how long a plate flies to its place.
const FALLS: f32 = 0.5;
const SPRINGS: f32 = 0.16;
const FLIES: f32 = 0.55;
/// How long a toppled sign falls.
const TOPPLES: f32 = 0.8;
/// How long a D-gun takes to cross a sign, and a plate in its way to burn.
const BURNS_ACROSS: f32 = 0.55;
const BURNS: f32 = 0.14;

/// Where a piece is and how it looks.
struct Pose {
    place: Affine3A,
    glow: Vec3,
    face: f32,
    soot: f32,
    built: f32,
}

/// How a line's letters are made solid, `deep` thick, their units `scale` large.
fn solid(deep: f32, scale: f32) -> Solid {
    Solid { deep: deep / scale, bevel: (0.5 / scale).clamp(2.6, 9.0), gap: (0.14 / scale).clamp(0.7, 2.0) }
}

impl Sign {
    /// A card set out in its place, its shapes added to `shapes`.
    fn new(spec: Spec, shapes: &mut Shapes) -> Option<Sign> {
        let layout = set_out(&spec.ways, spec.room, spec.foot)?;
        let (first, begin) = (shapes.parts, shapes.indices.len() as u32);
        let mut pieces = Vec::new();
        let half_wide = layout.size.x / 2.0;
        let mut add = |rest: Vec3, turn: Quat, half: Vec3, kind: Kind, row: usize, paint: Vec3, worn: f32| {
            let k = pieces.len();
            let luck = vec3(luck(k, 1), luck(k, 2), luck(k, 3));
            pieces.push(Piece { rest, turn, half, kind, row, across: ((rest.x + half_wide) / (2.0 * half_wide).max(1.0)).clamp(0.0, 1.0), paint, worn, luck, locks: 0.0 });
        };
        for bar in &layout.bars {
            shapes.bar(bar.half, (bar.half.min_element() * 0.3).max(0.25));
            add(bar.middle, Quat::from_rotation_x(bar.turn), bar.half, Kind::Bar, bar.row, Vec3::ONE, 1.0);
        }
        for (k, board) in layout.boards.iter().enumerate().filter(|_| spec.boards) {
            // (In the letters' own units, their rivets as large as those of a line of names; cut from one sheet.)
            const S: f32 = 0.2;
            const TOP: f32 = 4000.0;
            let thick = (layout.unit * 0.09).clamp(1.2, 3.0);
            let (low, high) = ((board.low + vec2(0.0, 0.3)) / S, (board.high - vec2(0.0, 0.3)) / S);
            let (left, right, head, foot) = (low.x, high.x, TOP - high.y, TOP - low.y);
            // (Edge to edge with the next, the cut between them dark: no sky seen through it, no bright line across a letter.)
            let outline = [(left, head, false), (right, head, true), (right, foot, false), (left, foot, true)].map(|(x, y, cut)| (vec2(x, y), cut)).to_vec();
            let off = 7.5f32.min((right - left) * 0.2).min((foot - head) * 0.2);
            let rivets = [(left + off, head + off), (right - off, head + off), (right - off, foot - off), (left + off, foot - off)].map(|(x, y)| vec2(x, y));
            let (_, middle) = shapes.plate(&[outline], &rivets, Solid { deep: thick / S, bevel: 2.6, gap: 0.0 }, S, TOP);
            let half = ((board.high - board.low) / 2.0).extend(thick / 2.0);
            let tone = 0.75 + 0.55 * luck(k, 5);
            add(middle.extend(-layout.deep / 2.0 - thick / 2.0 - 0.05), Quat::IDENTITY, half, Kind::Board, board.row, BOARD * tone, 0.9);
        }
        for line in &layout.lines {
            let solid = solid(layout.deep, line.scale);
            for piece in &line.letters.pieces {
                let loops: Vec<Vec<(Vec2, bool)>> = piece.loops.iter().map(|l| l.iter().map(|c| (vec2(c.at.x, c.at.y), c.seam)).collect()).collect();
                let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
                for (p, _) in loops.iter().flatten() { (low, high) = (low.min(*p), high.max(*p)); }
                // (Rivets too small to be seen are left out.)
                let rivets: Vec<Vec2> = if line.scale > 0.2 { piece.rivets.iter().map(|r| vec2(r.x, r.y)).collect() } else { Vec::new() };
                let (_, middle) = shapes.plate(&loops, &rivets, solid, line.scale, armour::Line::CAPITALS);
                let half = ((high - low) / 2.0 * line.scale).extend(layout.deep / 2.0);
                add(vec3(line.left + middle.x, line.base + middle.y, 0.0), Quat::IDENTITY, half, Kind::Letter, line.row, line.paint.colour() * piece.tone, 0.85);
            }
        }
        // When each is in its place.
        let rows = layout.rows.max(1) as f32;
        let (from, whole, beat) = (spec.from, spec.whole.max(spec.from), spec.beat.max(0.1));
        for p in &mut pieces {
            let down = p.row as f32 / (rows - 1.0).max(1.0);
            // (Lines a half beat apart, or as near as the time there is lets them be.)
            let apart = (beat / 2.0).min((whole - from) / rows);
            p.locks = match spec.come {
                Come::Stand | Come::Forge => from,
                Come::Rise | Come::Nano => whole,
                Come::Gather => {
                    let k = match p.kind {
                        Kind::Bar => 0.0,
                        // (Its boards a little before its letters.)
                        Kind::Board => (0.5 * down + 0.2 * p.across + 0.1 * p.luck.x).min(1.0),
                        Kind::Letter => (0.62 * down + 0.26 * p.across + 0.12 * p.luck.x).min(1.0),
                    };
                    from + (whole - from) * (0.25 + 0.75 * k)
                }
                Come::Slam if p.kind != Kind::Letter => from,
                Come::Slam => whole - (rows - 1.0 - p.row as f32) * apart - (1.0 - p.across) * apart * 0.45,
                Come::Spring => whole - (rows - 1.0 - p.row as f32) * apart,
            };
        }
        let out = vec3(spec.facing.sin(), 0.0, -spec.facing.cos());
        let right = (-out).cross(Vec3::Y);
        let (s, c) = spec.lean.sin_cos();
        let stand = Affine3A::from_mat3_translation(Mat3::from_cols(right, Vec3::Y * c - out * s, out * c + Vec3::Y * s), spec.at);
        let loose = vec![None; pieces.len()];
        Some(Sign { loose, pieces, first, triangles: begin..shapes.indices.len() as u32, stand, size: layout.size, deep: layout.deep, clock: f32::MIN, left: false, spec })
    }

    /// Where a piece is at `t`, held in its place or on its way there (or toppling, burning, sinking).
    fn pose(&self, p: &Piece, t: f32, ground: &dyn Fn(f32, f32) -> f32) -> Pose {
        let s = &self.spec;
        let rest = self.stand * Affine3A::from_rotation_translation(p.turn, p.rest);
        let mut pose = Pose { place: rest, glow: Vec3::ZERO, face: 0.0, soot: 0.0, built: 1.0 };
        let left = p.locks - t;
        match s.come {
            Come::Gather if p.kind != Kind::Bar || left > 0.0 => {
                pose.soot = 0.45 * smooth(1.0 - (t - p.locks) / 0.9);
                if left > 0.0 {
                    // Lying about in front of the sign and round it, thrown there by what went before.
                    let away = 60.0 + 190.0 * p.luck.y;
                    let round = (p.luck.x - 0.5) * 2.6;
                    let lies = p.rest * vec3(1.15, 0.0, 0.0) + vec3(round.sin() * away, 0.0, round.cos() * away * 0.9 + 12.0);
                    let mut on = Vec3::from(self.stand.transform_point3(vec3(lies.x, 0.0, lies.z)));
                    on.y = ground(on.x, on.z) + p.half.z + 0.5;
                    let flat = Quat::from_rotation_y(p.luck.z * 6.3) * Quat::from_rotation_x(if p.luck.x > 0.5 { -1.45 } else { 1.68 });
                    let flies = FLIES * (0.75 + 0.5 * p.luck.z);
                    // (Slow to lift, and then all at once: pulled in.)
                    let k = (1.0 - left / flies).clamp(0.0, 1.0);
                    let e = k * k * (0.55 + 0.45 * k);
                    let (turn, to) = (Quat::from_mat3a(&rest.matrix3), Vec3::from(rest.translation));
                    let arch = Vec3::Y * ((k * std::f32::consts::PI).sin() * (24.0 + 46.0 * p.luck.y));
                    let tumble = Quat::from_scaled_axis((p.luck - 0.5) * 7.0 * (1.0 - e) * k);
                    pose.place = Affine3A::from_rotation_translation(tumble * flat.slerp(turn, e), on.lerp(to, e) + arch);
                    pose.glow = GREEN * 0.55 * k;
                } else {
                    pose.glow = GREEN * (left * 5.0).exp();
                }
            }
            Come::Slam if p.kind == Kind::Letter => {
                if left > 0.0 {
                    let g = 2.0 * 640.0 / (FALLS * FALLS);
                    let up = 0.5 * g * left * left;
                    pose.place = Affine3A::from_rotation_translation(Quat::from_scaled_axis((p.luck - 0.5) * 1.4 * (left / FALLS).min(1.0)), Vec3::Y * up.min(2400.0) + Vec3::from(rest.translation)) * Affine3A { matrix3: rest.matrix3, translation: glam::Vec3A::ZERO };
                } else {
                    // It rings where it landed.
                    let swing = 0.05 * (left * 11.0).exp() * (left * 46.0 + p.luck.x).sin();
                    pose.place = self.about_foot(p, rest, swing);
                }
            }
            Come::Spring => {
                // About its rail, lying back until it goes up (the frame stands).
                if p.kind != Kind::Bar {
                    let k = (-left / SPRINGS).max(0.0);
                    let angle = if left > 0.0 { 1.5 } else if k < 1.0 { 1.5 * (1.0 - k * k) } else { -0.10 * (-(k - 1.0) * 1.5).exp() * ((k - 1.0) * 5.0).sin() };
                    pose.place = self.about_foot(p, rest, angle);
                }
            }
            Come::Nano => pose.built = ((t - s.from) / (s.whole - s.from).max(0.1)).clamp(0.0, 1.0),
            Come::Rise => {
                let k = ((t - s.from) / (s.whole - s.from).max(0.1)).clamp(0.0, 1.0);
                let down = (1.0 - k).powi(3) * (self.size.y + 30.0);
                pose.place.translation -= glam::Vec3A::Y * down;
            }
            Come::Forge if p.kind == Kind::Letter => {
                // (Its paint comes once the heat has gone: cream and a red glow together would be pink.)
                let heat = (-(t - s.from) * 1.7).exp();
                let left = ((heat - 0.06) / 0.94).max(0.0);
                pose.glow = vec3(5.2, 0.95 * left, 0.10 * left * left) * left;
                pose.face = 0.85;
                pose.soot = smooth((heat - 0.02) / 0.10);
            }
            _ => {}
        }
        // Its own shine by night.
        if s.shine > 0.0 && p.kind == Kind::Letter && pose.glow == Vec3::ZERO {
            pose.glow = p.paint * s.shine * (1.0 - pose.soot);
            pose.face = 0.8;
        }
        let gone = t - s.leave;
        if gone > 0.0 {
            match s.go {
                Go::Topple => {
                    let k = (gone / TOPPLES).min(1.0);
                    let back = std::f32::consts::FRAC_PI_2 - s.lean - 0.06;
                    // (It comes down, and once up again a little.)
                    let after = (gone - TOPPLES).max(0.0);
                    let angle = back * k.powf(2.4) - 0.05 * (-(after * 7.0)).exp() * (after * 22.0).sin().abs() * if after > 0.0 { 1.0 } else { 0.0 };
                    let hinge = self.stand;
                    pose.place = hinge * Affine3A::from_rotation_x(-angle) * hinge.inverse() * pose.place;
                }
                Go::Sink => pose.place.translation -= glam::Vec3A::Y * ((gone / (s.until - s.leave).max(0.2)).clamp(0.0, 1.0).powi(2) * (self.size.y + 30.0)),
                Go::Dgun => {
                    let after = gone - p.across * BURNS_ACROSS;
                    if after > 0.0 {
                        let k = after / BURNS;
                        pose.glow = vec3(9.0, 5.2, 1.6) * k.min(1.0);
                        pose.face = 1.0;
                        // (Gone.)
                        if k > 1.0 { pose.place = Affine3A::from_scale_rotation_translation(Vec3::ZERO, Quat::IDENTITY, Vec3::from(pose.place.translation)); }
                    }
                }
                _ => {}
            }
        }
        pose
    }

    /// A piece turned back by `angle` about its line's rail.
    fn about_foot(&self, p: &Piece, rest: Affine3A, angle: f32) -> Affine3A {
        let hinge = self.stand * Affine3A::from_translation(vec3(0.0, p.rest.y - p.half.y, 0.0));
        hinge * Affine3A::from_rotation_x(-angle) * hinge.inverse() * rest
    }

    /// Knocks a piece loose where it is.
    fn free(&mut self, k: usize, t: f32, speed: Vec3, spin: Vec3, ground: &dyn Fn(f32, f32) -> f32) {
        if self.loose[k].is_some() { return; }
        let place = self.pose(&self.pieces[k], t, ground).place;
        self.loose[k] = Some(Loose { at: place.translation.into(), speed, turn: Quat::from_mat3a(&place.matrix3).normalize(), spin, still: false });
    }

    /// Moves it on to `t`: what is loose of it moved, what it does there told in `cues`.
    fn update(&mut self, t: f32, world: &Around<'_>, cues: &mut Vec<Cue>) {
        let before = if self.clock == f32::MIN || t < self.clock { self.spec.from - 1e-3 } else { self.clock };
        if t < self.clock {
            // (Back before it: as it was.)
            self.loose.fill(None);
            self.left = false;
        }
        self.clock = t;
        let s = self.spec.clone();
        let now = |at: f32| at > before && at <= t;
        let out = Vec3::from(self.stand.matrix3.z_axis);
        // What locks, lands or springs up between then and now.
        let mut rows: Vec<(usize, Vec3, f32)> = Vec::new();
        for (k, p) in self.pieces.iter().enumerate().filter(|(_, p)| p.kind == Kind::Letter) {
            if !now(p.locks) { continue; }
            let at = self.stand.transform_point3(p.rest + vec3(0.0, 0.0, p.half.z));
            match s.come {
                Come::Gather if k % 3 == 0 => cues.push(Cue::Lock { at, out, green: true }),
                Come::Slam => {
                    cues.push(Cue::Lock { at: self.stand.transform_point3(p.rest - vec3(0.0, p.half.y, -p.half.z)), out: Vec3::Y, green: false });
                    if k % 4 == 0 { rows.push((p.row, at, p.half.x * 5.0)); }
                }
                Come::Spring if k % 4 == 0 => rows.push((p.row, at, p.half.x * 4.0)),
                _ => {}
            }
        }
        for (_, at, wide) in rows {
            let floor = (world.ground)(at.x, at.z).max(world.sea);
            cues.push(Cue::Slam { at: vec3(at.x, floor, at.z), wide: wide.clamp(14.0, 60.0) });
        }
        let foot = self.stand.transform_point3(Vec3::ZERO);
        if s.come == Come::Rise && now(s.from) { cues.push(Cue::Break { at: foot, wide: self.size.x / 2.0 }); }
        if s.come == Come::Nano && t > s.from && t < s.whole {
            // The nanolathe's streams, from beside it to the edge it is at.
            let k = (t - s.from) / (s.whole - s.from).max(0.1);
            for side in [-1.0f32, 1.0] {
                let from = self.stand.transform_point3(vec3(side * (self.size.x / 2.0 + 60.0), 26.0, 70.0));
                let to = self.stand.transform_point3(vec3(side * self.size.x * 0.25, self.size.y * k, self.deep / 2.0));
                cues.push(Cue::Build { from, to });
            }
        }

        // Its going.
        if t >= s.leave && !self.left {
            match s.go {
                Go::Blast => {
                    self.left = true;
                    let from = self.stand.transform_point3(s.blast);
                    if now(s.leave) || t - s.leave < 0.5 { cues.push(Cue::Blast { at: from, wide: self.size.x / 2.0, weapon: s.weapon.clone() }); }
                    for k in 0..self.pieces.len() {
                        let p = &self.pieces[k];
                        let at = self.stand.transform_point3(p.rest);
                        let away = at - from;
                        let far = away.length();
                        let way = (away / far.max(1.0) + Vec3::Y * 0.42).normalize();
                        let hard = 760.0 / (1.0 + far / 210.0) * (0.5 + 0.85 * p.luck.y) * match p.kind { Kind::Bar => 0.55, Kind::Board => 0.8, Kind::Letter => 1.0 };
                        let spin = (p.luck - 0.5) * match p.kind { Kind::Bar => 5.0, Kind::Board => 10.0, Kind::Letter => 17.0 };
                        self.free(k, s.leave, way * hard + (p.luck.zxy() - 0.5) * 120.0, spin, world.ground);
                    }
                }
                Go::Drop => {
                    // (One after the other, the frame staying.)
                    let mut all = true;
                    for k in 0..self.pieces.len() {
                        let p = &self.pieces[k];
                        if p.kind == Kind::Bar || self.loose[k].is_some() { continue; }
                        let at = s.leave + 0.34 * p.luck.x;
                        if t >= at {
                            let (speed, spin) = ((p.luck.yzx() - 0.5) * 46.0 + out * 30.0, (p.luck - 0.5) * 6.0);
                            self.free(k, at, speed, spin, world.ground);
                        } else {
                            all = false;
                        }
                    }
                    self.left = all;
                }
                Go::Topple if t >= s.leave + TOPPLES => {
                    self.left = true;
                    for side in [-0.32f32, 0.0, 0.32] {
                        let at = foot + Vec3::from(self.stand.matrix3.x_axis) * (self.size.x * side) - vec3(out.x, 0.0, out.z).normalize_or(Vec3::Z) * (self.size.y * 0.55);
                        cues.push(Cue::Slam { at: vec3(at.x, (world.ground)(at.x, at.z).max(world.sea), at.z), wide: self.size.y * 0.7 });
                    }
                }
                _ => {}
            }
        }
        if s.go == Go::Dgun {
            for (k, p) in self.pieces.iter().enumerate() {
                if k % 2 == 0 && now(s.leave + p.across * BURNS_ACROSS + BURNS * 0.8) { cues.push(Cue::Burn { at: self.stand.transform_point3(p.rest) }); }
            }
        }
        if s.go == Go::Trample && t >= s.leave {
            for k in 0..self.pieces.len() {
                if self.loose[k].is_some() { continue; }
                let at = self.stand.transform_point3(self.pieces[k].rest);
                let half = self.pieces[k].half;
                let hit = world.heavy.iter().find(|h| {
                    let away = at - h.at;
                    vec2(away.x, away.z).length() < h.wide + half.x.min(14.0) && away.y < h.high && at.y > h.at.y - 10.0
                });
                let Some(h) = hit else { continue };
                let away = vec3(at.x - h.at.x, 0.0, at.z - h.at.z).normalize_or(h.speed.normalize_or(Vec3::X));
                let luck = self.pieces[k].luck;
                let speed = h.speed * (0.9 + 0.7 * luck.x) + away * (30.0 + 60.0 * luck.y) + Vec3::Y * (40.0 + 130.0 * luck.z);
                self.free(k, t, speed, (luck - 0.5) * 9.0, world.ground);
            }
        }

        // What is loose falls.
        let mut time = (t - before.max(s.leave)).clamp(0.0, 0.5);
        while time > 1e-5 {
            let dt = time.min(STEP);
            time -= dt;
            for (k, loose) in self.loose.iter_mut().enumerate() {
                let Some(l) = loose else { continue };
                let hard = l.step(dt, self.pieces[k].half, world.ground, world.sea);
                if hard && k % 5 == 0 && self.pieces[k].half.x > 6.0 { cues.push(Cue::Slam { at: vec3(l.at.x, (world.ground)(l.at.x, l.at.z).max(world.sea), l.at.z), wide: 9.0 }); }
            }
        }
    }

    /// Its parts as they are at the moment it was moved on to.
    fn run(&self, calm: bool, ground: &dyn Fn(f32, f32) -> f32) -> Run {
        let t = self.clock;
        let (foot, head) = (self.stand.translation.y, self.stand.transform_point3(vec3(0.0, self.size.y, 0.0)).y);
        let parts = self.pieces.iter().zip(&self.loose).map(|(p, loose)| {
            let mut pose = self.pose(p, if loose.is_some() { t.min(self.spec.leave) } else { t }, ground);
            if let Some(l) = loose {
                pose.place = Affine3A::from_rotation_translation(l.turn, l.at);
                pose.soot = if self.spec.go == Go::Blast { 0.5 } else { 0.0 };
                pose.glow = if self.spec.go == Go::Blast { vec3(3.4, 0.9, 0.16) * (-(t - self.spec.leave) * 3.2).exp() } else { Vec3::ZERO };
                pose.face = 0.12;
            }
            if calm { pose.glow = pose.glow.min(Vec3::splat(0.8)); }
            Part { place: pose.place, paint: p.paint.to_array(), worn: p.worn, glow: pose.glow.to_array(), face: pose.face, soot: pose.soot, built: pose.built, foot, head }
        }).collect();
        Run { first: self.first, parts, triangles: self.triangles.clone() }
    }

    /// The lamps at its foot.
    fn lamps(&self, out: &mut Vec<PointLight>) {
        if self.spec.lamps <= 0.0 { return; }
        let count = ((self.size.x / 150.0).ceil() as usize).clamp(2, 5);
        for k in 0..count {
            let x = (k as f32 + 0.5) / count as f32 - 0.5;
            let at = self.stand.transform_point3(vec3(x * self.size.x, 10.0, self.size.y * 0.42 + 22.0));
            let c = vec3(3.1, 2.75, 2.1) * self.spec.lamps;
            out.push(PointLight::new(at.to_array(), c.to_array(), self.size.y * 1.35 + 70.0).without_shadows());
        }
    }
}

/// The nanolathe's green, as plates glow with it.
const GREEN: Vec3 = vec3(0.35, 2.7, 0.55);

/// Something heavy going about.
#[derive(Clone, Copy, Debug)]
pub struct Heavy {
    pub at: Vec3,
    /// How fast it goes (px/s).
    pub speed: Vec3,
    pub wide: f32,
    pub high: f32,
}

/// What stands round the signs.
pub struct Around<'a> {
    /// The ground's height at x, z, and the sea's.
    pub ground: &'a dyn Fn(f32, f32) -> f32,
    pub sea: f32,
    pub heavy: &'a [Heavy],
}

/// The signs of a scene.
#[derive(Default)]
pub struct Signs {
    signs: Vec<Sign>,
}

impl Signs {
    /// Every sign set out, and their shapes for the renderer.
    pub fn new(specs: Vec<Spec>) -> (Signs, Shapes) {
        let mut shapes = Shapes::default();
        let signs = specs.into_iter().filter_map(|s| Sign::new(s, &mut shapes)).collect();
        (Signs { signs }, shapes)
    }

    pub fn is_empty(&self) -> bool {
        self.signs.is_empty()
    }

    /// Whether anything heavy going about would knock one of them down at `t`.
    pub fn trampled(&self, t: f32) -> bool {
        self.signs.iter().any(|s| s.spec.go == Go::Trample && (s.spec.leave..s.spec.until).contains(&t))
    }

    /// What is seen of them at `t` (the scene's seconds): what they do on the way there told in
    /// `cues`, their lamps in `lights`. `calm`: with reduced flashes.
    pub fn frame(&mut self, t: f32, world: &Around<'_>, calm: bool, cues: &mut Vec<Cue>, lights: &mut Vec<PointLight>) -> Vec<Run> {
        let mut runs = Vec::new();
        for sign in &mut self.signs {
            if t < sign.spec.from || t >= sign.spec.until { continue; }
            sign.update(t, world, cues);
            sign.lamps(lights);
            runs.push(sign.run(calm, world.ground));
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(words: &str, size: f32) -> Line {
        Line { words: words.to_string(), size, paint: Paint::Cream, gap: 0.0, cut: size > 0.9 }
    }

    fn spec(come: Come, go: Go) -> Spec {
        Spec {
            ways: vec![Arrangement { head: Vec::new(), columns: vec![vec![line("Project lead", 0.4), line("SOMEBODY'S NAME", 1.0), line("ANOTHER ONE", 1.0)]] }],
            at: vec3(1000.0, 50.0, 800.0),
            facing: 4.0,
            lean: 0.12,
            room: vec2(420.0, 170.0),
            foot: 12.0,
            come,
            go,
            from: 2.0,
            whole: 3.0,
            leave: 5.0,
            until: 8.0,
            beat: 0.43,
            blast: vec3(0.0, 20.0, -50.0),
            weapon: None,
            lamps: 1.0,
            shine: 0.0,
            boards: true,
        }
    }

    const FLAT: Around<'static> = Around { ground: &|_, _| 50.0, sea: 0.0, heavy: &[] };

    /// A card fills its room one way and fits it the other, its lines from the top down.
    #[test]
    fn a_card_fits_its_room() {
        let so = |head: Vec<Line>, columns: Vec<Vec<Line>>| Arrangement { head, columns };
        for (way, names) in [
            (so(vec![], vec![vec![line("A", 1.0)]]), 1),
            (so(vec![], vec![vec![line("SOMEBODY WITH A LONG NAME", 1.0), line("B", 1.0)]]), 2),
            (so(vec![line("WHAT THEY DID", 0.4)], vec![(0..9).map(|_| line("SOMEBODY'S NAME", 1.0)).collect(), (0..7).map(|_| line("ANOTHER ONE", 1.0)).collect()]), 17),
        ] {
            let room = vec2(400.0, 160.0);
            let l = set_out(&[way], room, 10.0).unwrap();
            assert_eq!(l.lines.len(), names);
            assert!(l.size.x <= room.x + 0.1 && l.size.y <= room.y + 10.1, "{} of {room}", l.size);
            for s in &l.lines {
                let right = s.left + s.letters.wide * s.scale;
                assert!(s.left >= -room.x / 2.0 - 0.1 && right <= room.x / 2.0 + 0.1);
                assert!(s.base >= 10.0 && s.base + armour::Line::CAPITALS * s.scale <= room.y + 10.1);
            }
        }
        assert!(set_out(&[], vec2(100.0, 100.0), 0.0).is_none() && set_out(&[so(vec![], vec![vec![line("  ", 1.0)]])], vec2(100.0, 100.0), 0.0).is_none());
        // Of two ways the one with the larger letters.
        let names: Vec<Line> = (0..8).map(|_| line("SOMEBODY", 1.0)).collect();
        let (one, two) = (so(vec![], vec![names.clone()]), so(vec![], names.chunks(4).map(<[Line]>::to_vec).collect()));
        let best = set_out(&[one.clone(), two.clone()], vec2(400.0, 160.0), 0.0).unwrap();
        assert!(best.unit > set_out(&[one], vec2(400.0, 160.0), 0.0).unwrap().unit && best.unit == set_out(&[two], vec2(400.0, 160.0), 0.0).unwrap().unit);
    }

    /// What reaches under its line, in capitals too, passes before the rail the line stands on, its bevelled edge whole, and
    /// ends over the heads of the line under it: no front of a letter lies in one plane with a rail's.
    #[test]
    fn what_reaches_under_its_line_passes_before_the_rail() {
        for (words, room) in [(["PROJECT LEAD", "JARED QUILL", "ÇIĘŻKA ŞEŢĮ,", "ЦЕЩД"], vec2(420.0, 170.0)), (["J", "Q", ",", "Ç"], vec2(90.0, 60.0)), (["JQ", "JQ", "JQ", "JQ"], vec2(1400.0, 900.0))] {
            let lines = words.iter().enumerate().map(|(k, w)| line(w, if k == 0 { 0.46 } else { 1.0 })).collect();
            let l = set_out(&[Arrangement { head: Vec::new(), columns: vec![lines] }], room, 12.0).unwrap();
            assert_eq!(l.lines.len(), words.len());
            for (k, s) in l.lines.iter().enumerate() {
                let tail = (s.letters.foot - armour::Line::CAPITALS) * s.scale;
                assert!(tail > 0.1 * armour::Line::CAPITALS * s.scale, "{} reaches under its line", words[k]);
                let bevel = solid(l.deep, s.scale).bevel * s.scale;
                let rails: Vec<&Bar> = l.bars.iter().filter(|b| b.turn == 0.0 && b.half.x > b.half.y && b.middle.y < s.base && b.middle.y + b.half.y > s.base - tail).collect();
                assert!(!rails.is_empty());
                for rail in rails { assert!(rail.middle.z + rail.half.z < l.deep / 2.0 - bevel, "{}: the rail stands back", words[k]); }
                if let Some(next) = l.lines.get(k + 1) {
                    assert!(s.base - tail > next.base + armour::Line::CAPITALS * next.scale, "{}: clear of the line under it", words[k]);
                }
            }
        }
    }

    /// However a sign comes, it stands there whole when it is said to, every plate in its place; and before that, on
    /// its way.
    #[test]
    fn every_sign_is_whole_in_time() {
        for come in [Come::Stand, Come::Gather, Come::Slam, Come::Spring, Come::Nano, Come::Rise, Come::Forge] {
            let (mut signs, shapes) = Signs::new(vec![spec(come, Go::Stay)]);
            assert_eq!(shapes.parts as usize, signs.signs[0].pieces.len());
            let (mut cues, mut lights) = (Vec::new(), Vec::new());
            assert!(signs.frame(1.9, &FLAT, false, &mut cues, &mut lights).is_empty(), "not seen yet");
            let mut moved = 0;
            let mut t = 2.0;
            while t < 4.6 {
                let runs = signs.frame(t, &FLAT, false, &mut cues, &mut lights);
                let sign = &signs.signs[0];
                for (p, part) in sign.pieces.iter().zip(&runs[0].parts) {
                    let rest = sign.stand.transform_point3(p.rest);
                    let off = Vec3::from(part.place.translation).distance(rest);
                    if off > 1.0 || part.built < 1.0 { moved += 1; }
                    // (Rung out half a second after it is whole.)
                    if t > 3.7 { assert!(off < 0.4 && part.built == 1.0, "{come:?} at {t}: {off} off"); }
                    assert!(part.place.is_finite());
                }
                t += 0.02;
            }
            assert_eq!(moved > 0, !matches!(come, Come::Stand | Come::Forge), "{come:?}");
        }
    }

    /// Whatever knocks a sign down, its plates come to lie on the ground, and stay there.
    #[test]
    fn what_is_knocked_loose_comes_to_lie() {
        let heavy = [Heavy { at: vec3(1000.0, 50.0, 800.0), speed: vec3(60.0, 0.0, 0.0), wide: 60.0, high: 120.0 }];
        for go in [Go::Blast, Go::Drop, Go::Trample] {
            let around = Around { heavy: if go == Go::Trample { &heavy } else { &[] }, ..FLAT };
            let mut s = spec(Come::Stand, go);
            s.until = 40.0;
            let (mut signs, _) = Signs::new(vec![s]);
            let (mut cues, mut lights) = (Vec::new(), Vec::new());
            let mut t = 2.0;
            while t < 18.0 {
                signs.frame(t, &around, false, &mut cues, &mut lights);
                t += 1.0 / 60.0;
            }
            let sign = &signs.signs[0];
            let fell: Vec<(&Piece, &Loose)> = sign.pieces.iter().zip(&sign.loose).filter_map(|(p, l)| Some((p, l.as_ref()?))).collect();
            assert!(fell.len() > 8, "{go:?}: {} loose", fell.len());
            for (p, l) in fell {
                assert!(l.still, "{go:?}: still moving at {} by {}", l.at, l.speed);
                assert!((l.at.y - 50.0 - l.under(p.half)).abs() < 0.5, "{go:?}: on the ground");
            }
            if go == Go::Blast { assert!(cues.iter().any(|c| matches!(c, Cue::Blast { .. }))); }
        }
    }

    /// Sought back, a sign stands again.
    #[test]
    fn back_before_its_end_it_stands_again() {
        let (mut signs, _) = Signs::new(vec![spec(Come::Stand, Go::Blast)]);
        let (mut cues, mut lights) = (Vec::new(), Vec::new());
        for t in [2.0, 4.9, 5.1, 5.6] { signs.frame(t, &FLAT, false, &mut cues, &mut lights); }
        assert!(signs.signs[0].loose.iter().any(Option::is_some));
        let runs = signs.frame(4.0, &FLAT, false, &mut cues, &mut lights);
        let sign = &signs.signs[0];
        assert!(sign.loose.iter().all(Option::is_none));
        assert!(sign.pieces.iter().zip(&runs[0].parts).all(|(p, part)| Vec3::from(part.place.translation).distance(sign.stand.transform_point3(p.rest)) < 0.01));
    }
}
