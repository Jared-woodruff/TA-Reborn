//! Medals, rank plates and the game's emblem as pieces of metal, struck by the program itself: each a frame cut
//! straight and bolted, a dark field in it, and a device standing on the field. What a device looks like is a die
//! (`dies/dies.png`, drawn by `tools/profiles/badges.py`: how far each place lies from the device's edge); the frames,
//! the metal and the light are worked out here, at the very size a piece is shown at.
//!
//! A piece is struck once ([`strike`]): which way each place of it leans, what it is made of, how worn it is, a
//! [`Relief`]. That is lit as the piece stands ([`Relief::lit`]), under a lamp that may go with the pointer;
//! [`crate::badges`] keeps pictures of the pieces lit from the upper left, as everything in the interface is.
//!
//! What is not earned yet waits in dark plate, its device only engraved. On its way its frame is steel, and its device
//! is built as a unit is: in the nanolathe's green lines, metal up to where its commander has come.

use std::sync::OnceLock;

use egui::{Color32, ColorImage};
use glam::{Mat3, Vec2, Vec3, vec2, vec3};
use rayon::prelude::*;
use ta_config::achievements::{self, Category, Tier};
use ta_config::profiles::RANKS;

pub mod armour;

/// A piece there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    /// The plate of a rank: its place in [`RANKS`].
    Insignia(usize),
    /// An achievement's medal: its place in [`achievements::ALL`].
    Medal(usize),
    /// The medal of a secret not earned yet.
    Secret,
    /// The medal of a class of computers, by its place in [`Tier`](ta_config::benchmark::Tier), the least of them first.
    Class(usize),
    /// The game's emblem.
    Emblem,
}

/// How much of the emblem is built, as it stands on everything: the peak of its upper chevron is still to come.
pub const EMBLEM_BUILT: f32 = 0.72;

// ---- What a piece is made of -----------------------------------------------------------------

/// A metal: its colour, and that of its glint.
#[derive(Clone, Copy)]
struct Metal(Vec3, Vec3);

const BRONZE: Metal = Metal(vec3(0.50, 0.33, 0.20), vec3(1.0, 0.80, 0.60));
const SILVER: Metal = Metal(vec3(0.58, 0.62, 0.65), vec3(1.0, 1.0, 1.0));
const GOLD: Metal = Metal(vec3(0.80, 0.77, 0.58), vec3(1.0, 0.98, 0.84));
const PLATINUM: Metal = Metal(vec3(0.66, 0.80, 0.92), vec3(0.90, 0.97, 1.0));
const STEEL: Metal = Metal(vec3(0.34, 0.37, 0.39), vec3(0.88, 0.93, 0.98));
const CREAM: Metal = Metal(vec3(0.80, 0.79, 0.66), vec3(1.0, 1.0, 0.92));
/// The plate of what is not begun.
const DARK: Metal = Metal(vec3(0.13, 0.14, 0.15), vec3(0.60, 0.65, 0.70));
/// The emblem's: the bar its frame is, the rib along that, the blocks at its corners, and the armour of its chevrons.
const BAR: Metal = Metal(vec3(0.31, 0.34, 0.37), vec3(0.80, 0.88, 0.95));
const RIB: Metal = Metal(vec3(0.42, 0.46, 0.50), vec3(0.88, 0.94, 1.0));
const BLOCK: Metal = Metal(vec3(0.47, 0.51, 0.55), vec3(0.92, 0.97, 1.0));
const ARMOUR: Metal = Metal(vec3(0.80, 0.79, 0.71), vec3(1.0, 1.0, 0.94));

/// What a place of a piece's body is part of.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
enum Stuff { #[default] Edge, Frame, Field, Bolt, Rib, Block }

/// The dark round a piece and in its seams.
const SEAM: Vec3 = vec3(0.02, 0.022, 0.02);
/// The field of what is not begun, and the device engraved in it.
const UNLIT: Vec3 = vec3(0.02, 0.022, 0.02);
const ENGRAVED: Vec3 = vec3(0.125, 0.14, 0.125);

fn metal_of(tier: Tier) -> Metal {
    match tier { Tier::Bronze => BRONZE, Tier::Silver => SILVER, Tier::Gold => GOLD, Tier::Platinum => PLATINUM }
}

/// The field of a category's medals.
fn field_of(category: Category) -> Vec3 {
    match category {
        Category::Campaign => vec3(0.030, 0.055, 0.105),
        Category::Skirmish => vec3(0.130, 0.028, 0.022),
        Category::Multiplayer => vec3(0.020, 0.085, 0.080),
        Category::Battle => vec3(0.045, 0.075, 0.030),
        Category::Industry => vec3(0.105, 0.070, 0.018),
        Category::Service => vec3(0.075, 0.040, 0.110),
    }
}

/// The benchmark's classes, the least first: a medal's metal (steel without a tier), its field and what stands on it
/// (its die: the tool's `CLASSES`).
const CLASSES: [(Option<Tier>, Vec3, &str); 6] = [
    (None, vec3(0.045, 0.050, 0.042), "kbot"),
    (Some(Tier::Bronze), vec3(0.055, 0.062, 0.070), "howitzer"),
    (Some(Tier::Silver), vec3(0.030, 0.075, 0.030), "tank"),
    (Some(Tier::Gold), vec3(0.020, 0.062, 0.110), "juggernaut"),
    (Some(Tier::Gold), vec3(0.105, 0.070, 0.018), "helmet"),
    (Some(Tier::Platinum), vec3(0.130, 0.024, 0.020), "giant"),
];

/// A rank's plate: the metal of its frame, its field and the metal of its insignia.
fn plate_of(grade: usize) -> (Metal, Vec3, Metal) {
    const ENLISTED: Vec3 = vec3(0.035, 0.055, 0.030);
    const OFFICER: Vec3 = vec3(0.030, 0.050, 0.105);
    const GENERAL: Vec3 = vec3(0.120, 0.026, 0.022);
    match grade {
        0..=8 => (STEEL, ENLISTED, CREAM),
        9 | 11 | 12 => (SILVER, OFFICER, SILVER),
        10 => (SILVER, OFFICER, GOLD),
        13 => (GOLD, OFFICER, GOLD),
        14 | 15 => (GOLD, OFFICER, SILVER),
        16..=19 => (GOLD, GENERAL, GOLD),
        _ => (PLATINUM, vec3(0.035, 0.040, 0.050), PLATINUM),
    }
}

// ---- Shapes ----------------------------------------------------------------------------------

/// A piece is laid out on a square so many units each way, whatever its size.
const CELL: f32 = 128.0;
const MIDDLE: Vec2 = Vec2::splat(CELL / 2.0);

/// A straight-edged outline that turns one way only: for each edge which way it faces, and how far out it lies.
struct Outline(Vec<(Vec2, f32)>);

impl Outline {
    /// A plate from `min` to `max` with `corner` cut off at each corner.
    fn cut(min: Vec2, max: Vec2, corner: f32) -> Outline {
        let slant = std::f32::consts::FRAC_1_SQRT_2;
        let straight = [(vec2(-1.0, 0.0), -min.x), (vec2(0.0, -1.0), -min.y), (vec2(1.0, 0.0), max.x), (vec2(0.0, 1.0), max.y)];
        let slanted = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y): (f32, f32)| {
            let corner_of = vec2(if x < 0.0 { min.x } else { max.x }, if y < 0.0 { min.y } else { max.y });
            let faces = vec2(x, y) * slant;
            (faces, faces.dot(corner_of) - corner * slant)
        });
        Outline(straight.into_iter().chain(slanted).collect())
    }

    /// Six-sided round `middle`, a corner up, its corners `radius` out.
    fn six(middle: Vec2, radius: f32) -> Outline {
        Outline((0..6).map(|k| {
            let faces = Vec2::from_angle(std::f32::consts::FRAC_PI_3 * k as f32);
            (faces, faces.dot(middle) + radius * 0.75f32.sqrt())
        }).collect())
    }

    /// How far inside of it `at` is (units; outside, less than none), and which way the edge next to it faces: between
    /// two of them, both, over `soft` units.
    fn inside(&self, at: Vec2, soft: f32) -> (f32, Vec2) {
        let most = self.0.iter().map(|(faces, out)| faces.dot(at) - out).fold(f32::MIN, f32::max);
        let (mut faces, mut parts) = (Vec2::ZERO, 0.0);
        for (way, out) in &self.0 {
            let part = 1.0 + (way.dot(at) - out - most) / soft;
            if part > 0.0 {
                faces += *way * part;
                parts += part;
            }
        }
        (-most, faces / parts)
    }

    fn depth(&self, at: Vec2) -> f32 {
        -self.0.iter().map(|(faces, out)| faces.dot(at) - out).fold(f32::MIN, f32::max)
    }
}

/// The corners of six sides round the middle, `radius` out, the upper one first.
fn six_corners(radius: f32) -> [Vec2; 6] {
    std::array::from_fn(|k| MIDDLE + Vec2::from_angle((60.0 * k as f32 - 90.0).to_radians()) * radius)
}

/// A die's pixels each way, dies a row of the picture they are on, its pixels a unit, and how far out of a shape and
/// into it a die tells the distance (units): as the tool has them.
const DIE: usize = 224;
const DIE_COLS: usize = 12;
const DIE_FINE: f32 = 2.5;
const OUT: f32 = 1.5;
const IN: f32 = 3.0;
static SHEET: &[u8] = include_bytes!("../dies/dies.png");
static NAMES: &str = include_str!("../dies/dies.txt");

/// The dies, unpacked the first time a piece is struck (some 4 MB).
fn sheet() -> Option<&'static image::GrayImage> {
    static READ: OnceLock<Option<image::GrayImage>> = OnceLock::new();
    READ.get_or_init(|| match image::load_from_memory_with_format(SHEET, image::ImageFormat::Png) {
        Ok(sheet) => Some(sheet.into_luma8()),
        Err(error) => {
            log::warn!("the dies: {error}");
            None
        }
    }).as_ref()
}

/// Unpacks and rolls what pieces are struck from, so that the first of them does not wait for that.
pub fn make_ready() {
    sheet();
    Grain::get();
}

/// A shape: how far inside of it each of its pixels is, and which way its edge faces there.
struct Die(Vec<Vec3>);

impl Die {
    fn called(name: &str) -> Die {
        let (Some(at), Some(sheet)) = (NAMES.lines().position(|line| line == name), sheet()) else {
            // (Built in and tested: never.)
            log::warn!("no die is called {name}");
            return Die(vec![vec3(0.0, 0.0, -OUT); DIE * DIE]);
        };
        let (left, top, wide) = ((at % DIE_COLS) * DIE, (at / DIE_COLS) * DIE, sheet.width() as usize);
        let far: [f32; 256] = std::array::from_fn(|v| v as f32 / 255.0 * (OUT + IN) - OUT);
        let row = |y: usize| &sheet.as_raw()[(top + y) * wide + left..][..DIE];
        let mut places = Vec::with_capacity(DIE * DIE);
        for y in 0..DIE {
            let (over, this, under) = (row(y.saturating_sub(1)), row(y), row((y + 1).min(DIE - 1)));
            for x in 0..DIE {
                let (before, after) = (this[x.saturating_sub(1)], this[(x + 1).min(DIE - 1)]);
                places.push(vec3((far[before as usize] - far[after as usize]) * DIE_FINE / 2.0, (far[over[x] as usize] - far[under[x] as usize]) * DIE_FINE / 2.0, far[this[x] as usize]));
            }
        }
        Die(places)
    }

    /// How far inside of it `at` is, and which way its edge faces there.
    fn inside(&self, at: Vec2) -> (f32, Vec2) {
        let first = (CELL - DIE as f32 / DIE_FINE) / 2.0;
        let on = (at - Vec2::splat(first)) * DIE_FINE - Vec2::splat(0.5);
        let most = (DIE - 1) as f32;
        if on.x < 0.0 || on.y < 0.0 || on.x > most || on.y > most {
            return (-OUT, Vec2::ZERO);
        }
        let (x, y) = ((on.x as usize).min(DIE - 2), (on.y as usize).min(DIE - 2));
        let (fx, fy) = (on.x - x as f32, on.y - y as f32);
        let row = |y: usize| self.0[y * DIE + x].lerp(self.0[y * DIE + x + 1], fx);
        let seen = row(y).lerp(row(y + 1), fy);
        (seen.z, seen.truncate())
    }
}

/// The emblem's upper and lower chevron, a unit of the drawing it is from in units of the cell.
const EMBLEM: f32 = 430.0 / 400.0 * CELL / 900.0;
const EMBLEM_RADIUS: f32 = 400.0 * EMBLEM;
/// How far out from its middle the emblem's corners are, in parts of its cell.
pub const EMBLEM_REACH: f32 = EMBLEM_RADIUS / CELL;

struct Chevron { peak: f32, half: f32, drop: f32, thick: f32 }

impl Chevron {
    const fn of(peak: f32) -> Chevron {
        Chevron { peak: CELL / 2.0 + peak * EMBLEM, half: 180.0 * EMBLEM, drop: 130.0 * EMBLEM, thick: 93.0 * EMBLEM }
    }

    fn inside(&self, at: Vec2, soft: f32) -> (f32, Vec2) {
        let (x, side) = ((at.x - CELL / 2.0).abs(), if at.x < CELL / 2.0 { -1.0 } else { 1.0 });
        let faces = vec2(self.drop, -self.half).normalize();
        let edge = Outline(vec![(faces, faces.y * self.peak), (-faces, -faces.y * (self.peak + self.thick)), (vec2(1.0, 0.0), self.half)]);
        let (inside, way) = edge.inside(vec2(x, at.y), soft);
        // (Down its middle the two halves meet: there it faces neither side.)
        (inside, vec2(way.x * side * (x / soft).min(1.0), way.y))
    }
}

const CHEVRONS: [Chevron; 2] = [Chevron::of(-186.0), Chevron::of(-8.0)];

/// How far down its cell the metal of the emblem stands with `cast` of it built, and how far to each side of its
/// middle it goes there, in parts of the cell.
pub fn emblem_level(cast: f32) -> (f32, f32) {
    let [upper, lower] = &CHEVRONS;
    let (first, last) = (upper.peak, lower.peak + lower.drop + lower.thick);
    let at = last - (last - first) * cast.clamp(0.0, 1.0);
    let reach = CHEVRONS.iter().filter(|one| (one.peak..one.peak + one.drop + one.thick).contains(&at)).map(|one| ((at - one.peak) / one.drop).min(1.0) * one.half).fold(0.0, f32::max);
    (at / CELL, reach / CELL)
}

/// The seams of the chevrons' armour, from place to place, and the rivets beside them.
const SEAMS: [[f32; 4]; 12] = [
    [64.1, 35.8, 66.2, 51.4], [41.5, 51.8, 41.5, 66.2], [41.5, 56.0, 55.2, 56.8], [36.4, 63.1, 41.5, 63.1], [87.0, 52.0, 91.6, 58.6], [83.4, 63.4, 91.6, 63.4],
    [67.1, 64.4, 68.1, 79.8], [50.2, 72.8, 67.4, 71.6], [46.7, 74.8, 53.2, 84.6], [42.0, 78.4, 42.0, 93.4], [72.4, 82.6, 91.6, 82.6], [81.7, 89.6, 91.6, 89.6],
];
/// What has scraped along it since.
const SCRATCHES: [[f32; 4]; 11] = [
    [39.0, 62.2, 47.5, 58.4], [51.5, 50.8, 60.5, 47.0], [55.0, 44.6, 58.6, 47.9], [70.5, 46.4, 79.0, 49.2], [74.0, 50.6, 86.5, 58.8], [79.8, 55.0, 83.2, 52.4],
    [38.4, 86.8, 41.4, 83.0], [55.6, 77.6, 65.0, 73.6], [59.4, 70.6, 62.2, 68.8], [71.6, 74.6, 83.4, 79.4], [84.8, 84.4, 90.4, 87.4],
];
const RIVETS: [Vec2; 5] = [vec2(42.9, 54.4), vec2(43.1, 57.6), vec2(63.4, 38.4), vec2(66.0, 70.3), vec2(66.2, 73.4)];

// ---- Its surface -----------------------------------------------------------------------------

/// Rolled plate as it comes, `Grain::SIDE` places each way, four a unit, and the same coarser; each goes on into
/// itself, so that every piece can be cut from another place of it.
struct Grain { levels: Vec<(usize, Vec<Speck>)> }

/// How dirty a place is, how rough, how it was brushed; and how it is dented (which way it leans, in 1/500).
#[derive(Clone, Copy, Default)]
struct Speck { grime: u8, rough: u8, brushed: u8, dent: [i8; 2] }

impl Grain {
    const SIDE: usize = 512;

    fn get() -> &'static Grain {
        static ROLLED: OnceLock<Grain> = OnceLock::new();
        ROLLED.get_or_init(Grain::roll)
    }

    /// (On threads of its own, not rayon's: a thread of rayon's that waited here for others would take up the next piece
    /// meanwhile, which waits for this very grain, and both would for ever.)
    fn roll() -> Grain {
        let side = Self::SIDE;
        let add = |wide: &[(usize, usize, f32, u32)]| {
            let whole: f32 = wide.iter().map(|w| w.2).sum();
            let mut sum = vec![0.0f32; side * side];
            for &(across, down, much, seed) in wide {
                clouds(&mut sum, side, across, down, much / whole, seed);
            }
            sum
        };
        let octaves = |first: usize, count: u32, seed: u32| (0..count).map(|k| (first << k, first << k, 0.55f32.powi(k as i32), seed + k)).collect::<Vec<_>>();
        let (grime, rough, brushed) = std::thread::scope(|s| {
            let (rough, brushed) = (s.spawn(|| add(&octaves(60, 3, 41))), s.spawn(|| add(&[(15, 384, 1.0, 77)])));
            (add(&octaves(4, 6, 11)), rough.join().expect("how rough it is"), brushed.join().expect("how it is brushed"))
        });
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let specks: Vec<Speck> = (0..side * side).map(|k| {
            let (x, y) = (k % side, k / side);
            // (How steep the grime is, as the drawing the pieces are from has it: twice what it changes by in a third of a unit.)
            let lean = |a: usize, b: usize| ((grime[a] - grime[b]) * 0.5 * 4.0 / 3.0 * 2.0 * 500.0).clamp(-127.0, 127.0) as i8;
            let dent = [lean(y * side + (x + side - 1) % side, y * side + (x + 1) % side), lean((y + side - 1) % side * side + x, (y + 1) % side * side + x)];
            Speck { grime: byte(grime[k]), rough: byte(rough[k]), brushed: byte(brushed[k]), dent }
        }).collect();
        let mut levels = vec![(side, specks)];
        while levels[levels.len() - 1].0 > side / 8 {
            let (fine, last) = &levels[levels.len() - 1];
            let half = fine / 2;
            let next = (0..half * half).map(|k| {
                let at = (k / half) * 2 * fine + (k % half) * 2;
                let four = [last[at], last[at + 1], last[at + fine], last[at + fine + 1]];
                let mean = |of: fn(&Speck) -> i32| (four.iter().map(of).sum::<i32>() / 4) as i16;
                Speck {
                    grime: mean(|s| s.grime.into()) as u8, rough: mean(|s| s.rough.into()) as u8, brushed: mean(|s| s.brushed.into()) as u8,
                    dent: [mean(|s| s.dent[0].into()) as i8, mean(|s| s.dent[1].into()) as i8],
                }
            }).collect();
            levels.push((half, next));
        }
        Grain { levels }
    }

    /// As fine as `unit` places a unit need it.
    fn at(&self, unit: f32) -> &(usize, Vec<Speck>) {
        self.levels.iter().rev().find(|(side, _)| *side as f32 / CELL >= unit * 0.8).unwrap_or(&self.levels[0])
    }
}

/// Adds to `sum`, `side` places each way, a soft random surface of `across` by `down` hills, `much` high, that goes on
/// into itself at its edges.
fn clouds(sum: &mut [f32], side: usize, across: usize, down: usize, much: f32, seed: u32) {
    let hill = |x: usize, y: usize| {
        let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
        v = (v ^ (v >> 15)).wrapping_mul(0x2c1b_3c6d);
        v = (v ^ (v >> 12)).wrapping_mul(0x297a_2d39);
        ((v ^ (v >> 15)) >> 8) as f32 / 16_777_216.0
    };
    // Which four hills a place lies among, and how much of each it has (a cubic through them).
    let among = |k: usize, hills: usize| {
        let at = (k as f32 + 0.5) * hills as f32 / side as f32 - 0.5;
        let (first, f) = (at.floor(), at - at.floor());
        let of = |d: f32| if d < 1.0 { (1.5 * d - 2.5) * d * d + 1.0 } else { ((-0.5 * d + 2.5) * d - 4.0) * d + 2.0 };
        (std::array::from_fn::<usize, 4, _>(|i| (first as isize - 1 + i as isize).rem_euclid(hills as isize) as usize), [of(1.0 + f), of(f), of(1.0 - f), of(2.0 - f)])
    };
    let columns: Vec<_> = (0..side).map(|k| among(k, across)).collect();
    for (y, line) in sum.chunks_mut(side).enumerate() {
        let (rows, parts) = among(y, down);
        let ridge: Vec<f32> = (0..across).map(|x| (0..4).map(|i| hill(x, rows[i]) * parts[i]).sum()).collect();
        for (v, (at, parts)) in line.iter_mut().zip(&columns) {
            *v += much * (0..4).map(|i| ridge[at[i]] * parts[i]).sum::<f32>();
        }
    }
}

// ---- Striking a piece ------------------------------------------------------------------------

/// A place of a part, in few bytes: a piece has a quarter of a million of them at its largest.
#[derive(Clone, Copy, Default)]
struct Place {
    /// How it leans to the right and down (1/8192 of its height).
    leans: [i16; 2],
    /// How much of the part is here; how light its metal is, how much it shines, how much of a worn edge it is.
    much: u8,
    tone: u8,
    gloss: u8,
    worn: u8,
}

/// The most a tone, a gloss and a worn edge come to.
const TONE: f32 = 1.6;
const GLOSS: f32 = 1.4;

/// A place of a piece: its body, and the device standing on that.
#[derive(Clone, Copy, Default)]
struct Spot {
    /// How much of the piece is here, with the dark line round it.
    there: u8,
    stuff: Stuff,
    body: Place,
    device: Place,
    /// How dark the device makes what is under it; the lines it is built in, and their glow.
    shade: u8,
    lines: u8,
    glow: u8,
}

/// A piece as it was struck.
pub struct Relief {
    pub side: usize,
    spots: Vec<Spot>,
    frame: Metal,
    field: Vec3,
    device: Metal,
    /// The rows its device goes from and to.
    rows: (f32, f32),
    /// How much of the green stands between the lines while it is built.
    wash: f32,
    /// Whether it waits in dark plate until it is begun, and its frame is steel until it is whole.
    earned: bool,
}

/// A bolt's head: where, and how far across it is from its middle.
type Bolt = (Vec2, f32);

/// What a medal or a rank's plate is cut from.
struct Cut { outer: Outline, inner: Outline, bolts: Vec<Bolt> }

impl Cut {
    fn medal(tier: Option<Tier>) -> Cut {
        let square = |margin: f32, corner: f32| Outline::cut(Vec2::splat(margin), Vec2::splat(CELL - margin), corner);
        let corners = || [(22.0, 22.0), (CELL - 22.0, 22.0), (CELL - 22.0, CELL - 22.0), (22.0, CELL - 22.0)].map(|(x, y)| (vec2(x, y), 4.6)).to_vec();
        match tier {
            None | Some(Tier::Bronze) => Cut { outer: square(12.0, 16.0), inner: square(24.0, 12.0), bolts: corners() },
            Some(Tier::Silver) => Cut { outer: square(10.0, 22.0), inner: square(22.0, 17.0), bolts: Vec::new() },
            Some(tier) => Cut {
                outer: Outline::six(MIDDLE, if tier == Tier::Gold { 57.0 } else { 58.0 }),
                inner: Outline::six(MIDDLE, 43.0),
                bolts: six_corners(50.0).map(|at| (at, 3.6)).to_vec(),
            },
        }
    }

    fn plate() -> Cut {
        let bolts = [(25.5, 11.5), (102.5, 11.5), (102.5, 116.5), (25.5, 116.5)].map(|(x, y)| (vec2(x, y), 3.6)).to_vec();
        Cut { outer: Outline::cut(vec2(19.0, 5.0), vec2(109.0, 123.0), 13.0), inner: Outline::cut(vec2(28.0, 14.0), vec2(100.0, 114.0), 9.0), bolts }
    }
}

/// How wide a frame's chamfer is, a device's, and the emblem's (units); and how steep a chamfer is.
const FRAME_BEVEL: f32 = 3.4;
const DEVICE_BEVEL: f32 = 1.9;
const EMBLEM_BEVEL: f32 = 0.8;
const STEEP: f32 = 1.15;

/// What a piece is struck with: how fine it is, and its plate.
struct Press<'a> {
    /// Places a unit, and units a place.
    unit: f32,
    fine: f32,
    /// How many places a line of one pixel is, as the piece will be seen.
    line: f32,
    grain: &'a (usize, Vec<Speck>),
    from: [usize; 2],
    /// How much its plate shows the way it was brushed.
    brushed: f32,
}

impl Press<'_> {
    fn speck(&self, at: Vec2) -> Speck {
        let (side, specks) = self.grain;
        let on = |v: f32, from: usize| ((v * *side as f32 / CELL) as isize + (from * side / Grain::SIDE) as isize).rem_euclid(*side as isize) as usize;
        specks[on(at.y, self.from[1]) * side + on(at.x, self.from[0])]
    }

    /// How much of a place `inside` units into a shape is covered by it.
    fn cover(&self, inside: f32) -> f32 {
        (inside * self.unit + 0.5).clamp(0.0, 1.0)
    }

    /// A place of a part, `much` of it there, `inside` units in from its edge, which faces that way, over a chamfer
    /// of `bevel`; its edges worn as much as `wear`.
    fn metal(&self, at: Vec2, much: f32, inside: f32, faces: Vec2, bevel: f32, wear: f32) -> Place {
        let speck = self.speck(at);
        let (grime, rough, brushed) = (f32::from(speck.grime) / 255.0, f32::from(speck.rough) / 255.0, (f32::from(speck.brushed) / 255.0 - 0.5) * self.brushed);
        // On the chamfer it leans with the edge, on top it lies flat.
        let slope = self.cover(bevel - inside);
        let up = (inside / bevel).clamp(0.0, 1.0);
        let worn = (1.0 - (up - 0.93).abs() / (0.09f32).max(1.2 * self.fine / bevel)).max(0.0) * wear * 0.55 * (0.5 + grime);
        let leans = faces * (STEEP * slope) + vec2(f32::from(speck.dent[0]), f32::from(speck.dent[1])) / 500.0 - vec2(0.0, brushed * 0.16);
        Place {
            leans: leans.to_array().map(|v| (v * 8192.0).clamp(-32767.0, 32767.0) as i16),
            much: byte(much),
            tone: byte((0.62 + 0.55 * grime + 0.10 * rough + 0.16 * brushed * (1.0 - slope)) / TONE),
            gloss: byte((0.45 + 0.8 * grime) / GLOSS),
            worn: byte(worn),
        }
    }

    /// A place of a bolt's round head, `away` from its middle, `radius` across to its edge.
    fn head(&self, at: Vec2, much: f32, away: Vec2, radius: f32) -> Place {
        let out = (away.length() / radius).min(1.0);
        let leans = (away / radius / (1.24 - out * out).sqrt()).to_array().map(|v| (v * 8192.0).clamp(-32767.0, 32767.0) as i16);
        Place { leans, worn: 0, ..self.metal(at, much, radius, Vec2::ZERO, 0.1, 0.0) }
    }

    /// A place of a field, `shade` of its light gone.
    fn field(&self, at: Vec2, much: f32, shade: f32) -> Place {
        let grime = f32::from(self.speck(at + vec2(37.0, 71.0)).grime) / 255.0;
        Place { much: byte(much), tone: byte((0.55 + 0.8 * grime) * (1.0 - shade) / TONE), ..Place::default() }
    }

    /// The lines a device is built in, and their glow, at a place `inside` units into it: along its edge, and a
    /// grid over it.
    fn lattice(&self, at: Vec2, inside: f32, step: f32) -> (f32, f32) {
        if inside <= -1.0 {
            return (0.0, 0.0);
        }
        // (However small it is shown: lines to be seen, and room between them.)
        let shown = self.line * self.fine;
        let (wide, step) = ((0.53f32).max(shown * 0.9), step.max(shown * 4.0));
        let near = |v: f32| { let off = (v / step).rem_euclid(1.0); off.min(1.0 - off) * step };
        let grid = near(at.x - CELL / 2.0).min(near(at.y - CELL / 2.0));
        let on = |off: f32, wide: f32| ((wide / 2.0 - off) * self.unit + 0.5).clamp(0.0, 1.0);
        let edge = on((inside - 0.4).abs(), wide * 1.3);
        let covered = self.cover(inside);
        let off = grid.min((inside - 0.4).abs());
        ((edge * covered.max(0.6)).max(on(grid, wide) * 0.75 * covered), (-off / 1.5).exp() * 0.7 * covered.max((1.0 + inside).clamp(0.0, 1.0) * 0.5))
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// How dark a soft shadow is `inside` units in from the edge of what throws it, `soft` units softened.
fn soft_shadow(inside: f32, soft: f32) -> f32 {
    1.0 / (1.0 + (-1.7 * inside / soft).exp())
}

/// Strikes `piece`, `side` places each way; `line`: how many places one pixel is, as it will be seen.
pub fn strike(piece: Piece, side: usize, line: f32) -> Relief {
    let side = side.max(8);
    let unit = side as f32 / CELL;
    let seed = match piece { Piece::Insignia(k) => 40 + k, Piece::Medal(k) => 100 + k, Piece::Class(k) => 20 + k, Piece::Secret => 3, Piece::Emblem => 7 } as u32;
    let spread = seed.wrapping_mul(0x9e37_79b1) >> 8;
    let from = [spread as usize % Grain::SIDE, (spread >> 10) as usize % Grain::SIDE];
    let press = Press { unit, fine: 1.0 / unit, line, grain: Grain::get().at(unit), from, brushed: if piece == Piece::Emblem { 0.4 } else { 1.0 } };
    let rows = |spots: Vec<Spot>, of: fn(&Spot) -> bool, relief: Relief| {
        let has = |row: &[Spot]| row.iter().any(of);
        let first = spots.chunks(side).position(has).unwrap_or(0);
        let last = spots.chunks(side).rposition(has).map_or(side, |row| row + 1);
        Relief { spots, rows: (first as f32, last as f32), ..relief }
    };
    let blank = Relief { side, spots: Vec::new(), frame: STEEL, field: UNLIT, device: ARMOUR, rows: (0.0, 1.0), wash: 0.0, earned: true };
    let built = |spot: &Spot| spot.device.much > 127;
    if piece == Piece::Emblem {
        return rows(emblem(&press, side), built, Relief { frame: BAR, field: vec3(0.060, 0.082, 0.060), wash: 0.42, earned: false, ..blank });
    }
    let (cut, frame, field, device, die) = match piece {
        Piece::Insignia(grade) => {
            let grade = grade.min(RANKS.len() - 1);
            let (frame, field, device) = plate_of(grade);
            (Cut::plate(), frame, field, device, format!("rank {grade}"))
        }
        Piece::Medal(index) if index < achievements::ALL.len() => {
            let a = &achievements::ALL[index];
            (Cut::medal(Some(a.tier)), metal_of(a.tier), field_of(a.category), metal_of(a.tier), a.badge.to_string())
        }
        Piece::Class(class) if class < CLASSES.len() => {
            let (tier, field, die) = CLASSES[class];
            let metal = tier.map_or(STEEL, metal_of);
            (Cut::medal(tier), metal, field, if tier.is_none() { CREAM } else { metal }, die.to_string())
        }
        _ => (Cut::medal(Some(Tier::Silver)), STEEL, vec3(0.03, 0.03, 0.03), STEEL, "question".to_string()),
    };
    let die = Die::called(&die);
    rows(cut_out(&press, side, &cut, &die), built, Relief { frame, field, device, ..blank })
}

/// A medal or a rank's plate.
fn cut_out(press: &Press, side: usize, cut: &Cut, die: &Die) -> Vec<Spot> {
    // The device's shadow on the field, worked out a place to two units.
    const COARSE: usize = CELL as usize / 2;
    let mut soft: Vec<f32> = (0..COARSE * COARSE).map(|k| ((die.inside(vec2((k % COARSE) as f32, (k / COARSE) as f32) * 2.0 + Vec2::ONE).0 + 1.0) * 0.5).clamp(0.0, 1.0)).collect();
    blur(&mut soft, COARSE, 1.0);
    let shadow = |at: Vec2| {
        let on = ((at - vec2(1.6, 2.4)) * 0.5 - Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::splat(COARSE as f32 - 1.01));
        let (x, y) = (on.x as usize, on.y as usize);
        let (fx, fy) = (on.x - x as f32, on.y - y as f32);
        let row = |y: usize| soft[y * COARSE + x] * (1.0 - fx) + soft[y * COARSE + x + 1] * fx;
        row(y) * (1.0 - fy) + row(y + 1) * fy
    };
    let mut spots = vec![Spot::default(); side * side];
    spots.par_chunks_mut(side).enumerate().for_each(|(y, line)| {
        for (x, spot) in line.iter_mut().enumerate() {
            let at = (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * press.fine;
            let (inside, faces) = cut.outer.inside(at, press.fine.max(0.25));
            // (The dark line round it: under a unit wide, never less than most of a pixel.)
            let ring = (0.9f32).max(press.line * press.fine * 0.8);
            let mut there = (1.0 + inside / ring).clamp(0.0, 1.0);
            let bolt = cut.bolts.iter().map(|(middle, radius)| (*radius - at.distance(*middle), *middle)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|bolt| bolt.0 > -2.0);
            if let Some((depth, _)) = bolt { there = there.max((1.0 + depth / ring).clamp(0.0, 1.0)); }
            if there <= 0.0 { continue; }
            spot.there = byte(there);
            // The frame up to its well; the field in that, in the shadow of the frame.
            let well = cut.inner.depth(at);
            let seam = (0.5f32).max(press.line * press.fine * 0.6);
            if well > -seam {
                spot.stuff = Stuff::Field;
                spot.body = press.field(at, press.cover(well - 0.25), 0.85 * soft_shadow(-cut.inner.depth(at - vec2(1.5, 3.0)), 4.0));
            }
            if well < 0.0 && inside > -press.fine {
                let much = press.cover(inside) * press.cover(-well - seam * 0.5);
                if much * 255.0 > f32::from(spot.body.much) {
                    spot.stuff = Stuff::Frame;
                    spot.body = press.metal(at, much, inside, faces, FRAME_BEVEL, 0.5);
                }
            }
            if let Some((depth, middle)) = bolt {
                // A bolt, round it its shadow on the plate.
                let much = press.cover(depth);
                let dark = soft_shadow(depth - at.distance(middle) + at.distance(middle + vec2(0.7, 1.4)), 0.9);
                spot.body.tone = (f32::from(spot.body.tone) * (1.0 - 0.8 * dark)) as u8;
                spot.body.gloss = (f32::from(spot.body.gloss) * (1.0 - 0.8 * dark)) as u8;
                if much >= 0.5 {
                    spot.stuff = Stuff::Bolt;
                    spot.body = press.head(at, much, at - middle, depth + at.distance(middle));
                }
            }
            // The device: over its shadow, in a dark line.
            let (inside, faces) = die.inside(at);
            let shade = 1.0 - (1.0 - 0.85 * shadow(at)) * (1.0 - 0.9 * (1.0 + inside / 0.8).clamp(0.0, 1.0));
            spot.shade = byte(shade * press.cover(well));
            if inside > -OUT {
                spot.device = press.metal(at, press.cover(inside), inside, faces, DEVICE_BEVEL, 0.8);
                let (lines, glow) = press.lattice(at, inside, 5.67);
                (spot.lines, spot.glow) = (byte(lines), byte(glow));
            }
        }
    });
    spots
}

/// The emblem: a six-sided frame of bar with a rib along it, a bolted block at each corner, dark glass, and two
/// chevrons of armour plate.
fn emblem(press: &Press, side: usize) -> Vec<Spot> {
    let k = EMBLEM_RADIUS;
    let (outer, inner) = (Outline::six(MIDDLE, k), Outline::six(MIDDLE, k * 0.80));
    // How far in from the edge the rib goes from and to.
    let (from, to) = (k * 0.055 * 0.75f32.sqrt(), k * 0.145 * 0.75f32.sqrt());
    let blocks: Vec<(Vec2, Outline)> = six_corners(k * 0.90).into_iter().map(|at| (at, Outline::six(at, 46.0 * EMBLEM))).collect();
    let near_block = |at: Vec2| blocks.iter().min_by(|a, b| a.0.distance_squared(at).total_cmp(&b.0.distance_squared(at))).expect("six of them");
    let on_rib = |at: Vec2| { let in_ = outer.depth(at); (in_ - from).min(to - in_) };
    let head = 19.0 * EMBLEM;
    let mut spots = vec![Spot::default(); side * side];
    spots.par_chunks_mut(side).enumerate().for_each(|(y, line)| {
        for (x, spot) in line.iter_mut().enumerate() {
            let at = (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * press.fine;
            let soft = press.fine.max(0.2);
            let (inside, faces) = outer.inside(at, soft);
            let (middle, block) = near_block(at);
            let (on_block, block_faces) = block.inside(at, soft);
            let ring = (0.7f32).max(press.line * press.fine * 0.8);
            let there = (1.0 + inside.max(on_block) / ring).clamp(0.0, 1.0);
            if there <= 0.0 { continue; }
            spot.there = byte(there);
            let well = inner.depth(at);
            // What stands over a place throws its shadow on it, down and to the right.
            let from_block = |tall: f32| press.cover(near_block(at - vec2(0.89, 1.0) * tall).1.depth(at - vec2(0.89, 1.0) * tall));
            if on_block > 0.0 {
                spot.stuff = Stuff::Block;
                let away = at - *middle;
                let washer = head * 1.36 - away.length();
                let nut = Outline::six(Vec2::ZERO, head).inside(Vec2::from_angle(0.2).rotate(away), soft);
                spot.body = if nut.0 > 0.0 {
                    press.metal(at, 1.0, nut.0, Vec2::from_angle(-0.2).rotate(nut.1), 0.7, 0.7)
                } else if washer > 0.0 {
                    press.metal(at, press.cover(-nut.0 - 0.12), washer, away.normalize_or_zero(), 0.5, 0.4)
                } else {
                    press.metal(at, press.cover(on_block), on_block, block_faces, 0.62, 0.7)
                };
                let dark = [(nut.0 <= 0.0, 1.0, head), (washer <= 0.0, 0.5, head * 1.36)].into_iter()
                    .map(|(under, tall, radius)| if under { press.cover(radius - (away - vec2(0.89, 1.0) * tall).length()) } else { 0.0 }).fold(0.0, f32::max);
                dim(&mut spot.body, 0.6 * dark);
            } else if well < 0.0 {
                let rib = on_rib(at);
                let dark = from_block(3.2).max(if rib > 0.0 { 0.0 } else { press.cover(on_rib(at - vec2(1.78, 2.0))) });
                if rib > 0.0 {
                    spot.stuff = Stuff::Rib;
                    let faces = if inside - from < to - inside { faces } else { -faces };
                    spot.body = press.metal(at, press.cover(rib), rib, faces, EMBLEM_BEVEL, 0.7);
                    dim(&mut spot.body, 0.75 * from_block(1.3));
                } else {
                    spot.stuff = Stuff::Frame;
                    let (near, faces) = if inside < -well { (inside, faces) } else { (-well, -faces) };
                    spot.body = press.metal(at, press.cover(near) * press.cover(-rib - 0.1), near, faces, EMBLEM_BEVEL, 0.5);
                    dim(&mut spot.body, 0.8 * dark);
                }
            } else {
                // The glass, deep under the frame.
                spot.stuff = Stuff::Field;
                let frame = 1.0 - press.cover(inner.depth(at - vec2(0.89, 1.0) * 6.6));
                spot.body = press.field(at, press.cover(well - 0.2), 0.62 * frame + 0.30 * soft_shadow(-well, 2.6) * (1.0 - frame));
            }
            // The chevrons, high over the glass.
            let (inside, faces) = CHEVRONS.iter().map(|one| one.inside(at, soft)).max_by(|a, b| a.0.total_cmp(&b.0)).expect("two of them");
            let under = at - vec2(0.89, 1.0) * 8.0;
            let thrown = CHEVRONS.iter().map(|one| one.inside(under, soft).0).fold(f32::MIN, f32::max);
            let shade = 1.0 - (1.0 - 0.78 * soft_shadow(thrown, 0.7)) * (1.0 - 0.9 * (1.0 + inside / 0.6).clamp(0.0, 1.0));
            spot.shade = byte(shade * press.cover(well));
            if inside > -1.0 {
                spot.device = press.metal(at, press.cover(inside), inside, faces, 0.62, 1.0);
                armour(press, at, &mut spot.device);
                let (lines, glow) = press.lattice(at, inside, 24.0 * EMBLEM);
                (spot.lines, spot.glow) = (byte(lines), byte(glow));
            }
        }
    });
    spots
}

/// Takes `share` of its light from a place.
fn dim(place: &mut Place, share: f32) {
    for light in [&mut place.tone, &mut place.gloss, &mut place.worn] {
        *light = (f32::from(*light) * (1.0 - share)) as u8;
    }
}

/// The seams and rivets of the emblem's armour at a place of it.
fn armour(press: &Press, at: Vec2, place: &mut Place) {
    let wide = (0.17f32).max(press.line * press.fine * 0.4);
    let off = |[ax, ay, bx, by]: [f32; 4]| {
        let (from, along) = (vec2(ax, ay), vec2(bx - ax, by - ay));
        let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        (at - from - along * share, share)
    };
    for scratch in SCRATCHES {
        // (Deepest where it began.)
        let (away, share) = off(scratch);
        let deep = press.cover(0.09 - away.length()) * (1.0 - 0.8 * share);
        if deep > 0.0 { place.tone = place.tone.saturating_add((46.0 * deep) as u8); }
    }
    let mut near = f32::MAX;
    for seam in SEAMS {
        let (off, _) = off(seam);
        near = near.min(off.length());
        // (Its lower lip catches the light.)
        let lip = (off - vec2(0.12, 0.30)).length();
        if off.length() > wide && lip < 0.30 { place.worn = place.worn.max(byte(0.30 * (1.0 - lip / 0.30))); }
    }
    dim(place, 0.86 * press.cover(wide - near));
    for rivet in RIVETS {
        let away = at - rivet;
        let depth = 0.62 - away.length();
        if depth > -0.4 {
            if depth > 0.0 { place.leans = (away / 0.62 * 0.9).to_array().map(|v| (v * 8192.0) as i16); }
            else { dim(place, 0.55 * (1.0 + depth / 0.4)); }
        }
    }
}

/// Softens `field`, `side` places each way, by about `reach` of them (three box blurs), what is outside it as its
/// edge is.
fn blur(field: &mut [f32], side: usize, reach: f32) {
    let r = reach.round() as usize;
    if r == 0 {
        return;
    }
    let mut line = vec![0.0f32; side];
    for _ in 0..3 {
        for (along, across) in [(side, 1), (1, side)] {
            for start in (0..side).map(|k| k * across) {
                for (k, v) in line.iter_mut().enumerate() {
                    *v = field[start + k * along];
                }
                let mut sum = line[0] * (r + 1) as f32 + (1..=r).map(|k| line[k.min(side - 1)]).sum::<f32>();
                for k in 0..side {
                    field[start + k * along] = sum / (2 * r + 1) as f32;
                    sum += line[(k + r + 1).min(side - 1)] - line[k.saturating_sub(r)];
                }
            }
        }
    }
}

// ---- Lighting it -----------------------------------------------------------------------------

/// What a piece is seen in: a lamp in a direction, how the piece itself is turned to whoever looks, and a light low
/// behind it, by its direction and strength (none: zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light { pub lamp: Vec3, pub turn: Mat3, pub low: Vec3 }

impl Light {
    /// Facing whoever looks, the lamp to the upper left, where the light of the interface comes from.
    pub const STILL: Light = Light { lamp: vec3(-0.52, -0.70, 0.58), turn: Mat3::IDENTITY, low: Vec3::ZERO };
}

/// The colour of a light low behind a piece.
const LOW: Vec3 = vec3(1.0, 0.80, 0.54);

/// The nanolathe's green: the lines, their glow, what stands between them, and the hot edge where metal is laid.
const LINES: Vec3 = vec3(0.30, 1.0, 0.36);
const GLOW: Vec3 = vec3(0.04, 0.40, 0.065);
const WASH: Vec3 = vec3(0.09, 0.50, 0.13);
const HOT: Vec3 = vec3(0.80, 1.0, 0.78);

struct Lit { lamp: Vec3, half: Vec3, low: Vec3, turn: Mat3 }

impl Lit {
    fn metal(&self, place: &Place, Metal(colour, glint): Metal) -> Vec3 {
        let faces = self.turn * vec3(f32::from(place.leans[0]) / 8192.0, f32::from(place.leans[1]) / 8192.0, 1.0).normalize();
        let (tone, gloss) = (f32::from(place.tone) / 255.0 * TONE, f32::from(place.gloss) / 255.0 * GLOSS);
        let near = faces.dot(self.half).clamp(0.0, 1.0);
        let two = near * near;
        let (six, sixteen) = (two * two * two, (two * two * two * two) * (two * two * two * two));
        let mut seen = colour * ((0.10 + 1.16 * faces.dot(self.lamp).max(0.0)) * tone) + glint * ((0.50 * sixteen * sixteen * two + 0.10 * six) * gloss);
        if place.worn > 0 {
            let toward = (vec2(faces.x, faces.y).dot(self.lamp.truncate()) / faces.z.max(0.2) / STEEP * 1.2 + 0.25).clamp(0.0, 1.0);
            seen += glint * (toward * f32::from(place.worn) / 255.0);
        }
        if self.low != Vec3::ZERO {
            // (What faces away from whoever looks, toward it.)
            seen += LOW * (colour * 1.9 + Vec3::splat(0.22 * gloss)) * faces.dot(self.low).max(0.0);
        }
        seen
    }
}

impl Relief {
    /// The piece in this `light`, `cast` of it earned (0 to 1).
    pub fn lit(&self, light: &Light, cast: f32) -> ColorImage {
        let lamp = light.lamp.normalize_or(Vec3::Z);
        let lit = Lit { lamp, half: (lamp + Vec3::Z).normalize_or(Vec3::Z), low: light.low, turn: light.turn };
        let (waits, whole) = (self.earned && cast <= 0.0, cast >= 1.0);
        let frame = if !self.earned || whole { self.frame } else if waits { DARK } else { STEEL };
        let field = if waits { UNLIT } else { self.field };
        // The field is glass: a turn of it takes the light another way.
        let across = light.turn * Vec3::Z;
        let sheet = (0.45 + 0.55 * across.dot(lamp).max(0.0) / Light::STILL.lamp.normalize().z).min(1.5);
        let (first, last) = self.rows;
        let level = if whole { f32::MIN } else { last - (last - first) * cast.clamp(0.0, 1.0) };
        let hot = self.side as f32 / CELL * if self.earned { 1.0 } else { 0.4 };
        let row = |(y, spots): (usize, &[Spot]), out: &mut [Color32]| {
            // How much of this row is metal, and how near it is to where metal is laid.
            let under = y as f32 + 0.5 - level;
            let (built, laid) = if whole { (1.0, 0.0) } else if waits { (0.0, 0.0) } else { ((under + 0.5).clamp(0.0, 1.0), (-(under / hot).abs()).exp()) };
            for (spot, out) in spots.iter().zip(out) {
                if spot.there == 0 { continue; }
                let much = f32::from(spot.body.much) / 255.0;
                let body = match spot.stuff {
                    Stuff::Edge => SEAM,
                    Stuff::Field => field * (f32::from(spot.body.tone) / 255.0 * TONE * sheet),
                    Stuff::Frame => lit.metal(&spot.body, frame),
                    Stuff::Bolt => lit.metal(&spot.body, SILVER) * if waits { 0.5 } else { 1.0 },
                    Stuff::Rib => lit.metal(&spot.body, RIB),
                    Stuff::Block => lit.metal(&spot.body, BLOCK),
                };
                let mut seen = SEAM.lerp(body, much);
                let device = f32::from(spot.device.much) / 255.0;
                if waits {
                    seen = seen.lerp(ENGRAVED, 0.8 * device);
                } else if spot.shade > 0 || spot.glow > 0 {
                    seen *= 1.0 - f32::from(spot.shade) / 255.0 * (0.35 + 0.65 * built);
                    if built > 0.0 && device > 0.0 { seen = seen.lerp(lit.metal(&spot.device, self.device), device * built); }
                    if built < 1.0 {
                        let left = 1.0 - built;
                        seen = seen.lerp(WASH, self.wash * device * left) + GLOW * (f32::from(spot.glow) / 255.0 * left);
                        seen = seen.lerp(LINES, f32::from(spot.lines) / 255.0 * 0.85 * left);
                    }
                    if laid > 0.01 && cast > 0.0 { seen = seen.lerp(HOT, laid * device); }
                }
                let there = f32::from(spot.there) / 255.0;
                let [r, g, b] = seen.to_array().map(|v| byte(v.clamp(0.0, 1.0) * there));
                *out = Color32::from_rgba_premultiplied(r, g, b, spot.there);
            }
        };
        let mut pixels = vec![Color32::TRANSPARENT; self.side * self.side];
        if self.side >= 192 {
            pixels.par_chunks_mut(self.side).zip(self.spots.par_chunks(self.side)).enumerate().for_each(|(y, (out, spots))| row((y, spots), out));
        } else {
            for (y, (out, spots)) in pixels.chunks_mut(self.side).zip(self.spots.chunks(self.side)).enumerate() { row((y, spots), out); }
        }
        ColorImage::new([self.side, self.side], pixels)
    }

    /// Its shape's soft shadow, a quarter as large.
    pub fn shadow(&self) -> ColorImage {
        let small = (self.side / 4).max(1);
        let mut soft: Vec<f32> = (0..small * small).map(|k| f32::from(self.spots[((k / small) * 4 + 2).min(self.side - 1) * self.side + ((k % small) * 4 + 2).min(self.side - 1)].there) / 255.0).collect();
        blur(&mut soft, small, 3.4 * small as f32 / CELL);
        ColorImage::new([small, small], soft.into_iter().map(|v| Color32::from_black_alpha(byte(v))).collect())
    }

    /// Where the metal stands with `cast` of it built: its share of the way down the piece.
    pub fn level(&self, cast: f32) -> f32 {
        (self.rows.1 - (self.rows.1 - self.rows.0) * cast.clamp(0.0, 1.0)) / self.side as f32
    }
}

/// The picture of a piece as it lies on a page, `side` pixels each way, over its own shadow, `cast` of it earned.
pub fn picture(piece: Piece, side: usize, cast: f32) -> ColorImage {
    // (What is small is struck twice as fine and brought down.)
    let times = if side < 112 { 2 } else { 1 };
    let relief = strike(piece, side * times, times as f32);
    let lit = relief.lit(&Light::STILL, cast);
    let unit = side as f32 / CELL;
    let mut shadow: Vec<f32> = (0..side * side).map(|k| f32::from(relief.spots[((k / side) * side * times + k % side) * times].there) / 255.0).collect();
    blur(&mut shadow, side, 2.6 * unit);
    let fall = (2.6 * unit).round() as usize;
    let pixels = (0..side * side).map(|k| {
        let (x, y) = (k % side, k / side);
        let parts: [u32; 4] = std::array::from_fn(|c| {
            (0..times * times).map(|i| u32::from(lit.pixels[(y * times + i / times) * side * times + x * times + i % times].to_array()[c])).sum::<u32>() / (times * times) as u32
        });
        let under = if y >= fall { shadow[k - fall * side] * 0.75 * (1.0 - parts[3] as f32 / 255.0) } else { 0.0 };
        Color32::from_rgba_premultiplied(parts[0] as u8, parts[1] as u8, parts[2] as u8, (parts[3] as f32 + under * 255.0).min(255.0) as u8)
    }).collect();
    ColorImage::new([side, side], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 128;

    fn everything() -> Vec<Piece> {
        let classes = std::iter::successors(Some(ta_config::benchmark::Tier::Peewee), |class| class.next_at().map(ta_config::benchmark::Tier::of)).count();
        assert_eq!(classes, CLASSES.len(), "a medal for each class of computers");
        (0..RANKS.len()).map(Piece::Insignia).chain((0..achievements::ALL.len()).map(Piece::Medal)).chain((0..classes).map(Piece::Class)).chain([Piece::Secret, Piece::Emblem]).collect()
    }

    fn green(p: &Color32) -> bool {
        p.g() > 90 && p.g() > p.r().saturating_add(50) && p.g() > p.b().saturating_add(50)
    }

    /// A page's pieces are struck side by side on rayon's threads, and the first of them wait for the grain they share:
    /// what makes it must not wait for those threads (one of them would take up the next piece meanwhile, which waits for
    /// the grain, and none of the page's medals ever came).
    #[test]
    fn pieces_struck_side_by_side_do_not_wait_for_each_other() {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(2).build().unwrap();
        let grain = std::sync::Arc::new(OnceLock::new());
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..12 {
            let (grain, tx) = (grain.clone(), tx.clone());
            pool.spawn(move || {
                let _ = tx.send(grain.get_or_init(Grain::roll).levels.len());
            });
        }
        for k in 0..12 {
            assert!(rx.recv_timeout(std::time::Duration::from_secs(30)).is_ok_and(|levels| levels > 1), "piece {k} waits for ever");
        }
    }

    /// Every rank, every achievement and every class has the die it is struck from, and stands in the middle of its cell:
    /// solid, a device on its field, nothing cut off at the cell's edge.
    #[test]
    fn every_piece_can_be_struck() {
        let names: Vec<&str> = NAMES.lines().collect();
        let sheet = sheet().expect("the dies");
        assert_eq!(sheet.width() as usize, DIE_COLS * DIE);
        assert_eq!(names.len().div_ceil(DIE_COLS), sheet.height() as usize / DIE);
        for a in achievements::ALL { assert!(names.contains(&a.badge), "{}: no die for its {}; run tools/profiles/badges.py", a.id, a.badge); }
        for (_, _, die) in CLASSES { assert!(names.contains(&die), "no die for the class of the {die}"); }
        for grade in 0..RANKS.len() { assert!(names.contains(&format!("rank {grade}").as_str()), "no die for rank {grade}"); }
        for piece in everything() {
            let relief = strike(piece, SIDE, 1.0);
            let solid = relief.spots.iter().filter(|spot| spot.there == 255).count();
            assert!(solid > SIDE * SIDE * 45 / 100, "{piece:?} covers {solid}");
            let device = relief.spots.iter().filter(|spot| spot.device.much > 127).count();
            assert!((200..SIDE * SIDE / 3).contains(&device), "{piece:?}: its device covers {device}");
            assert!((0..SIDE).all(|k| [k, k * SIDE, k * SIDE + SIDE - 1, (SIDE - 1) * SIDE + k].iter().all(|at| relief.spots[*at].there == 0)), "{piece:?} is cut off");
            // (The device stands on the field, not on the frame round it.)
            let off = relief.spots.iter().filter(|spot| spot.device.much > 127 && spot.stuff != Stuff::Field).count();
            assert!(off * 100 <= device * 6, "{piece:?}: {off} of {device} of its device are not on its field");
        }
    }

    /// What is not begun waits in the dark; on its way its device is green lines over where the metal stands, and metal
    /// under that; what is earned has nothing green about it.
    #[test]
    fn a_medal_is_built_as_a_unit_is() {
        let index = achievements::ALL.iter().position(|a| a.badge == "star" || a.badge == "helmet").expect("one of them");
        let relief = strike(Piece::Medal(index), SIDE, 1.0);
        let bright = |image: &ColorImage| image.pixels.iter().map(|p| u32::from(p.r()) + u32::from(p.g()) + u32::from(p.b())).sum::<u32>();
        let greens = |image: &ColorImage, rows: std::ops::Range<usize>| image.pixels[rows.start * SIDE..rows.end * SIDE].iter().filter(|p| green(p)).count();
        let (waits, half, earned) = (relief.lit(&Light::STILL, 0.0), relief.lit(&Light::STILL, 0.5), relief.lit(&Light::STILL, 1.0));
        assert!(bright(&waits) * 3 < bright(&earned), "{} waiting, {} earned", bright(&waits), bright(&earned));
        let level = (relief.level(0.5) * SIDE as f32) as usize;
        assert!((SIDE / 3..SIDE * 2 / 3).contains(&level));
        assert!(greens(&half, 0..level - 2) > 100, "{}", greens(&half, 0..level - 2));
        assert_eq!(greens(&half, level + 4..SIDE), 0);
        assert_eq!(greens(&earned, 0..SIDE) + greens(&waits, 0..SIDE), 0);
        assert!(relief.level(0.0) > relief.level(0.4) && relief.level(0.4) > relief.level(1.0));
        // (The emblem never waits: with nothing built it is all lines.)
        let emblem = strike(Piece::Emblem, SIDE, 1.0);
        for cast in [0.0, 0.3, EMBLEM_BUILT, 1.0] { assert!((emblem.level(cast) - emblem_level(cast).0).abs() < 0.012, "{cast}"); }
        let (bare, stands) = (greens(&emblem.lit(&Light::STILL, 0.0), 0..SIDE), greens(&emblem.lit(&Light::STILL, EMBLEM_BUILT), 0..SIDE));
        assert!(bare > 3 * stands, "{bare} with nothing built, {stands} as it stands");
    }

    /// The light runs over a piece with the lamp: what faces it is the brighter; and a light low behind it takes hold of
    /// the flanks that face that, not of what faces whoever looks.
    #[test]
    fn a_piece_is_lit_from_where_the_lamp_is() {
        let relief = strike(Piece::Insignia(16), 256, 1.0);
        // (The chamfers of its left and right side: the plate goes from 19 to 109 of 128.)
        let sides = [39..44, 212..217];
        let sum = |light: Light, x: &std::ops::Range<usize>| {
            let image = relief.lit(&light, 1.0);
            x.clone().flat_map(|x| (60..180).map(move |y| (x, y))).map(|(x, y)| i64::from(image.pixels[x + y * 256].g())).sum::<i64>()
        };
        let from = |x: f32| Light { lamp: vec3(x, 0.0, 0.6), ..Light::STILL };
        let [left, right] = &sides;
        assert!(sum(from(-1.0), left) > 2 * sum(from(-1.0), right) && sum(from(1.0), right) > 2 * sum(from(1.0), left));
        let low = Light { low: vec3(-0.93, -0.1, -0.3), ..Light::STILL };
        let gained = |x: &std::ops::Range<usize>| sum(low, x) - sum(Light::STILL, x);
        assert!(gained(left) > 4000, "{}", gained(left));
        assert_eq!(gained(right), 0);
        assert!(gained(&(120..125)) * 10 < gained(left), "nor its field: {} of {}", gained(&(120..125)), gained(left));
    }

    /// Struck larger, a piece is the same piece: as much of its cell, and its edges sharper.
    #[test]
    fn a_larger_piece_is_the_same_piece() {
        for piece in [Piece::Insignia(20), Piece::Medal(0), Piece::Emblem] {
            let (small, large) = (strike(piece, 192, 1.0), strike(piece, 384, 1.0));
            let covered = |relief: &Relief, of: fn(&Spot) -> u8| relief.spots.iter().map(|spot| f64::from(of(spot)) / 255.0).sum::<f64>() / relief.spots.len() as f64;
            for of in [(|spot| spot.there) as fn(&Spot) -> u8, |spot| spot.device.much] {
                assert!((covered(&small, of) - covered(&large, of)).abs() < 0.006, "{piece:?}: {} and {}", covered(&small, of), covered(&large, of));
            }
            let edge = |relief: &Relief| relief.spots.iter().filter(|spot| (8..247).contains(&spot.device.much)).count() as f64;
            assert!(edge(&large) < 2.6 * edge(&small), "{piece:?}: its edges have not blurred: {} and {}", edge(&small), edge(&large));
        }
    }

    /// The same piece is struck the same every time, and at any size a page may ask for.
    #[test]
    fn pictures_of_any_size() {
        for side in [1, 7, 24, 33, 111, 112, 240] {
            let one = picture(Piece::Medal(3), side, 0.4);
            assert_eq!((one.size, one.pixels.len()), ([side, side], side * side));
            assert!(one.pixels == picture(Piece::Medal(3), side, 0.4).pixels);
        }
    }

    /// Every piece on sheets, for the eyes (`TA_LOOK_OUT=<dir>`, `--ignored`).
    #[test]
    #[ignore = "pictures to look at"]
    fn every_piece_on_a_sheet() {
        let out = std::path::PathBuf::from(std::env::var("TA_LOOK_OUT").expect("TA_LOOK_OUT=<dir>"));
        std::fs::create_dir_all(&out).expect("its folder");
        let state = |k: usize| [1.0, 1.0, 0.55, 1.0, 0.0][k % 5];
        let sheet = |name: &str, across: usize, side: usize, pieces: Vec<(Piece, f32)>| {
            let cell = side + 6;
            let mut sheet = image::RgbaImage::from_pixel((across * cell) as u32, (pieces.len().div_ceil(across) * cell) as u32, image::Rgba([14, 15, 16, 255]));
            for (k, (piece, cast)) in pieces.into_iter().enumerate() {
                for (i, p) in picture(piece, side, cast).pixels.iter().enumerate() {
                    let [r, g, b, a] = p.to_array().map(u32::from);
                    let under = sheet.get_pixel_mut((k % across * cell + 3 + i % side) as u32, (k / across * cell + 3 + i / side) as u32);
                    for (c, v) in [r, g, b].into_iter().enumerate() { under.0[c] = (v + u32::from(under.0[c]) * (255 - a) / 255).min(255) as u8; }
                }
            }
            sheet.save(out.join(name)).expect("the sheet");
        };
        let medals = |count: usize| (0..count).map(|k| (Piece::Medal(k), state(k))).collect::<Vec<_>>();
        sheet("medals_large.png", 8, 192, medals(48));
        sheet("medals_small.png", 24, 48, medals(achievements::ALL.len()));
        sheet("ranks.png", 7, 192, (0..RANKS.len()).map(|k| (Piece::Insignia(k), 1.0)).collect());
        sheet("classes.png", 6, 220, (0..12).map(|k| (Piece::Class(k % 6), if k < 6 { 1.0 } else { (k - 6) as f32 / 6.0 })).collect());
        sheet("emblem.png", 2, 640, vec![(Piece::Emblem, EMBLEM_BUILT), (Piece::Emblem, 1.0)]);
    }

    /// What striking and lighting a piece takes, at each size (`--ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_piece_takes() {
        make_ready();
        let best = |mut work: Box<dyn FnMut()>| (0..20).map(|_| { let since = std::time::Instant::now(); work(); since.elapsed() }).min().expect("twenty");
        for side in [48, 96, 165] { println!("a picture of {side}: {:.2?}", best(Box::new(move || { std::hint::black_box(picture(Piece::Medal(3), side, 0.55)); }))); }
        for side in [256, 384, 512] {
            let relief = strike(Piece::Medal(3), side, 1.0);
            println!("{side}: struck in {:.2?}, lit in {:.2?}", best(Box::new(move || { std::hint::black_box(strike(Piece::Medal(3), side, 1.0)); })), best(Box::new(move || { std::hint::black_box(relief.lit(&Light::STILL, 0.55)); })));
        }
    }
}
