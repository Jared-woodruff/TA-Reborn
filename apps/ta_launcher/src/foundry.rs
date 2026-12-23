//! Medals and rank insignia as pieces of metal. The pictures in `ta_ui::badges` are lit once and for all;
//! these are struck here, from the same shapes (`dies/dies.png`, drawn by `tools/profiles/badges.py
//! --dies`), and lit as they stand: a lamp goes with the pointer, a piece turns to face it, and the light
//! runs along its bevels as it does on metal.
//!
//! A piece is struck once, on a thread of its own: how each place of it slopes and what it is made of (a
//! [`Relief`]). Lighting it is a few sums and look-ups a pixel after that, done again only when the lamp or
//! the piece has moved. Until it is struck its picture stands in for it. With reduced motion a piece stands
//! still, lit from the upper left as its picture is.
//!
//! A medal not earned yet is one being cast: the mould is there, dark, and the metal stands in it as high as
//! its commander has come, glowing where it was poured last.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};

use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, Shape, TextureFilter, TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2, vec2};
use glam::{Mat3, Vec3};
use image::GrayImage;
use ta_config::achievements::{self, Category, Tier};
use ta_config::profiles::RANKS;
use ta_ui::badges::{self, Look};
use ta_ui::motion;

/// A die's pixels, and dies a row of the sheet they are on, as the tool has them (its `DIE`, `DIE_COLS`).
const DIE: usize = 256;
const DIE_COLS: usize = 12;
/// How large a piece is struck (places each way), by how large it is shown.
const SIDES: [usize; 3] = [DIE, DIE * 3 / 2, DIE * 2];
static SHEET: &[u8] = include_bytes!("../dies/dies.png");
static NAMES: &str = include_str!("../dies/dies.txt");
/// How many pieces are kept struck, the last shown (more than any page shows at once: the benchmark's six
/// classes, and the case's and the plate's own).
const KEPT: usize = 10;
/// How long a piece takes to come up over its picture once it is struck (seconds).
const APPEAR: f32 = 0.25;

/// A piece there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Piece {
    /// The insignia of a rank: its place in [`RANKS`].
    Insignia(usize),
    /// An achievement's medal: its place in [`achievements::ALL`].
    Medal(usize),
    /// The medal of a secret not earned yet.
    Secret,
    /// The medal of a class of computers, by its place in [`Tier`](ta_config::benchmark::Tier), the least of
    /// them first: it has no picture, and comes up out of the dark once it is struck.
    Class(usize),
    /// The game's emblem, large (as [`Piece::Class`], without a picture).
    Emblem,
}

impl Piece {
    /// Its picture in `rect` in this `light` (white: as it is), `cast` of it (0 to 1): what stands in for it
    /// until it is struck, and all there is of the many nobody points at.
    pub(crate) fn picture(self, ctx: &Context, painter: &Painter, rect: Rect, cast: f32, light: Color32) {
        let index = match self {
            Piece::Insignia(grade) => return badges::paint_insignia(ctx, painter, rect, grade),
            Piece::Secret => return badges::paint_lit(ctx, painter, rect, 0, Look::Secret, light),
            Piece::Class(_) | Piece::Emblem => return,
            Piece::Medal(index) => index,
        };
        if cast < 1.0 {
            badges::paint_lit(ctx, painter, rect, index, Look::Locked, light);
        }
        if cast <= 0.0 {
            return;
        }
        let level = if cast >= 1.0 { rect.min.y } else { rect.min.y + rect.height() * poured(MOULD, cast) };
        let metal = Rect::from_min_max(pos2(rect.min.x, level), rect.max);
        badges::paint_lit(ctx, &painter.with_clip_rect(painter.clip_rect().intersect(metal)), rect, index, Look::Earned, light);
        if cast >= 1.0 {
            return;
        }
        // Where the metal stands it glows: across the mould there, and a little up and down from it.
        let (middle, radius) = (rect.min.y + rect.height() * MOULD.0, rect.height() * MOULD.1);
        let half = (radius * radius - (level - middle).powi(2)).max(0.0).sqrt();
        let glow = |colour: Color32, up: f32, down: f32| {
            let [r, g, b, _] = (colour.gamma_multiply(f32::from(light.a()) / 255.0)).to_array();
            let (lit, dark) = (Color32::from_rgba_premultiplied(r, g, b, 0), Color32::TRANSPARENT);
            let mut mesh = Mesh::default();
            for (y, end) in [(level - up, dark), (level, lit), (level + down, dark)] {
                // (Narrower where the mould is.)
                let half = half.min((radius * radius - (y - middle).powi(2)).max(0.0).sqrt());
                mesh.colored_vertex(pos2(rect.center().x - half, y), end);
                mesh.colored_vertex(pos2(rect.center().x + half, y), end);
            }
            for k in [0, 2] {
                mesh.add_triangle(k, k + 1, k + 2);
                mesh.add_triangle(k + 1, k + 3, k + 2);
            }
            painter.add(Shape::mesh(mesh));
        };
        glow(Color32::from_rgb(196, 112, 26), rect.height() * 0.13, rect.height() * 0.06);
        glow(Color32::from_rgb(255, 214, 128), rect.height() * 0.022, rect.height() * 0.016);
    }

    fn mould(self) -> (f32, f32) {
        if self == Piece::Emblem { EMBLEM_MOULD } else { MOULD }
    }
}

/// The mould of a medal in its cell: how far down its middle is, and its radius, in parts of the cell; and the
/// emblem's (six-sided, a corner up).
const MOULD: (f32, f32) = (65.0 / 128.0, 49.0 / 128.0);
pub(crate) const EMBLEM_MOULD: (f32, f32) = (0.5, 496.0 / 1016.0 * 112.0 / 128.0);

/// How far down its cell the metal stands in a `mould`, `cast` of it poured.
fn poured(mould: (f32, f32), cast: f32) -> f32 {
    mould.0 + mould.1 * (1.0 - 2.0 * cast)
}

// ---- What a piece is made of -----------------------------------------------------------------

/// A stuff a piece is made of: its colour, how far it answers light from anywhere and from the lamp, its
/// glint (colour, tightness), and how much of the room it mirrors. The colours and glints are the tool's.
struct Stuff {
    colour: [f32; 3],
    ambient: f32,
    lamp: f32,
    glint: [f32; 3],
    tight: f32,
    mirrors: f32,
}

const fn metal(colour: [f32; 3], glint: [f32; 3], tight: f32, strong: f32) -> Stuff {
    Stuff { colour, ambient: 0.18, lamp: 0.80, glint: [glint[0] * strong, glint[1] * strong, glint[2] * strong], tight, mirrors: 1.6 }
}

const EDGE: u8 = 0;
const ENAMEL: u8 = 1;
const BRONZE: u8 = 2;
const SILVER: u8 = 3;
const GOLD: u8 = 4;
const PLATINUM: u8 = 5;
const STEEL: u8 = 6;
const GEM: u8 = 7;
const BRASS: u8 = 8;
static STUFFS: [Stuff; 9] = [
    Stuff { colour: [0.035, 0.035, 0.04], ambient: 1.0, lamp: 0.0, glint: [0.0; 3], tight: 1.0, mirrors: 0.0 },
    // (Its colour is the field's. What it mirrors is the room's own light: see [`Relief::lit`].)
    Stuff { colour: [0.0; 3], ambient: 0.55, lamp: 0.75, glint: [0.22; 3], tight: 60.0, mirrors: 0.0 },
    metal([0.74, 0.45, 0.24], [1.0, 0.82, 0.62], 24.0, 0.55),
    metal([0.76, 0.78, 0.81], [1.0, 1.0, 1.0], 38.0, 0.70),
    metal([0.95, 0.73, 0.27], [1.0, 0.95, 0.72], 30.0, 0.75),
    metal([0.86, 0.90, 0.94], [0.92, 1.0, 1.0], 46.0, 0.85),
    metal([0.48, 0.50, 0.52], [0.90, 0.93, 0.96], 34.0, 0.55),
    metal([0.10, 0.52, 0.74], [0.85, 1.0, 1.0], 70.0, 0.95),
    metal([0.88, 0.66, 0.30], [1.0, 0.92, 0.70], 28.0, 0.70),
];

fn metal_of(tier: Tier) -> u8 {
    match tier { Tier::Bronze => BRONZE, Tier::Silver => SILVER, Tier::Gold => GOLD, Tier::Platinum => PLATINUM }
}

/// The enamel of a category's field.
fn enamel_of(category: Category) -> [f32; 3] {
    match category {
        Category::Campaign => [0.11, 0.22, 0.40],
        Category::Skirmish => [0.40, 0.10, 0.09],
        Category::Multiplayer => [0.06, 0.30, 0.30],
        Category::Battle => [0.21, 0.26, 0.12],
        Category::Industry => [0.34, 0.22, 0.06],
        Category::Service => [0.25, 0.14, 0.37],
    }
}

/// The benchmark's classes, the least first: a medal's kind, its field's enamel and what stands on it (its
/// die: the tool's `CLASSES`).
const CLASSES: [(Option<Tier>, [f32; 3], &str); 6] = [
    (None, [0.16, 0.17, 0.15], "kbot"),
    (Some(Tier::Bronze), [0.22, 0.24, 0.26], "howitzer"),
    (Some(Tier::Silver), [0.09, 0.25, 0.09], "tank"),
    (Some(Tier::Gold), [0.06, 0.22, 0.36], "juggernaut"),
    (Some(Tier::Gold), [0.36, 0.24, 0.05], "helmet"),
    (Some(Tier::Platinum), [0.42, 0.07, 0.06], "giant"),
];

/// An insignia's rim, its field's enamel and the metal of what is on it.
fn shield_of(grade: usize) -> (u8, [f32; 3], u8) {
    const ENLISTED: [f32; 3] = [0.13, 0.17, 0.11];
    const OFFICER: [f32; 3] = [0.10, 0.15, 0.28];
    const GENERAL: [f32; 3] = [0.28, 0.08, 0.08];
    match grade {
        0..=8 => (STEEL, ENLISTED, BRASS),
        9 | 11 | 12 => (SILVER, OFFICER, SILVER),
        10 => (SILVER, OFFICER, GOLD),
        13 => (GOLD, OFFICER, GOLD),
        14 | 15 => (GOLD, OFFICER, SILVER),
        16..=19 => (GOLD, GENERAL, GOLD),
        _ => (PLATINUM, [0.07, 0.07, 0.09], PLATINUM),
    }
}

/// A place on a piece, in few bytes: a piece has a quarter of a million of them at its largest.
#[derive(Clone, Copy)]
struct Place {
    /// The way it faces (32,767 is one).
    faces: [i16; 3],
    /// Its colour and how much of it there is, one times the other.
    colour: [u8; 3],
    there: u8,
    /// How much of its stuff's glint it has, and which stuff that is.
    glint: u8,
    stuff: u8,
}

/// A piece as it was struck.
struct Relief {
    side: usize,
    mould: (f32, f32),
    places: Vec<Place>,
    /// Its shape's soft shadow, a quarter as large.
    shadow: ColorImage,
}

/// A piece on the anvil: the parts are laid on it one over another, as the tool does it.
struct Anvil<'a> {
    sheet: &'a GrayImage,
    /// How many places it has each way, and how many of them a unit of the shapes is (the pictures' cells are
    /// 128 across).
    side: usize,
    unit: f32,
    mould: (f32, f32),
    faces: Vec<Vec3>,
    colour: Vec<Vec3>,
    glint: Vec<f32>,
    stuff: Vec<u8>,
    there: Vec<f32>,
}

impl<'a> Anvil<'a> {
    fn new(sheet: &'a GrayImage, side: usize, mould: (f32, f32)) -> Anvil<'a> {
        let n = side * side;
        Anvil { sheet, side, unit: side as f32 / 128.0, mould, faces: vec![Vec3::Z; n], colour: vec![Vec3::ZERO; n], glint: vec![0.0; n], stuff: vec![EDGE; n], there: vec![0.0; n] }
    }

    /// The die called `name`: how much of each place it covers.
    fn die(&self, name: &str) -> Vec<f32> {
        let Some(at) = NAMES.lines().position(|line| line == name) else {
            // (Built in and tested: never.)
            log::warn!("no die is called {name}");
            return vec![0.0; self.side * self.side];
        };
        let (left, top) = ((at % DIE_COLS) * DIE, (at / DIE_COLS) * DIE);
        let (wide, sheet) = (self.sheet.width() as usize, self.sheet.as_raw());
        finer((0..DIE).flat_map(|y| sheet[(top + y) * wide + left..][..DIE].iter().map(|&v| f32::from(v) / 255.0)).collect(), self.side)
    }

    fn lay(&mut self, stuff: u8, cover: &[f32], colour: impl Fn(usize) -> Vec3, faces: impl Fn(usize) -> Vec3) {
        for (k, &a) in cover.iter().enumerate().filter(|(_, a)| **a > 0.0) {
            self.colour[k] = colour(k) * a + self.colour[k] * (1.0 - a);
            self.faces[k] = faces(k) * a + self.faces[k] * (1.0 - a);
            self.glint[k] = if stuff == EDGE { 0.0 } else { a } + self.glint[k] * (1.0 - a);
            self.there[k] = a + self.there[k] * (1.0 - a);
            if a >= 0.5 {
                self.stuff[k] = stuff;
            }
        }
    }

    /// The dark line round a piece: the piece itself, a little larger.
    fn edge(&mut self, die: &str) {
        let cover = self.die(die);
        self.lay(EDGE, &cover, |_| Vec3::from(STUFFS[EDGE as usize].colour), |_| Vec3::Z);
    }

    /// A part in `metal`, its edges falling away over `bevel` units; `dim` of its light.
    fn part(&mut self, die: &str, metal: u8, bevel: f32, dim: f32) {
        let cover = self.die(die);
        let (side, reach) = (self.side, (bevel * self.unit).max(1.0));
        let mut height = cover.clone();
        blur(&mut height, side, reach);
        for (h, a) in height.iter_mut().zip(&cover) {
            *h *= a;
        }
        let slopes = slopes(&height, side, 2.0 * reach);
        // (Polished: a little brighter toward the top.)
        let colour = Vec3::from(STUFFS[metal as usize].colour) * dim;
        self.lay(metal, &cover, |k| colour * (1.12 - 0.28 * (k / side) as f32 / (side - 1) as f32), |k| slopes[k]);
    }

    /// The field, in enamel: domed a little (its dome `wide` from its middle, past all of the field), finely
    /// turned, darker in the shadow of its rim.
    fn field(&mut self, die: &str, enamel: [f32; 3], wide: f32) {
        let cover = self.die(die);
        let (side, unit) = (self.side, self.unit);
        let mut rim: Vec<f32> = cover.iter().map(|a| 1.0 - a).collect();
        blur(&mut rim, side, 3.0 * unit);
        let height: Vec<f32> = (0..side * side).map(|k| {
            let out = vec2((k % side) as f32 / unit - 64.0, (k / side) as f32 / unit - 65.0).length();
            (1.0 - (out / wide).powi(2)).max(0.0).sqrt() * 0.015 * wide + 0.012 * (out * 2.1).sin()
        }).collect();
        let slopes = slopes(&height, side, 6.5 * unit);
        self.lay(ENAMEL, &cover, |k| Vec3::from(enamel) * (1.0 - 0.55 * rim[k]), |k| slopes[k]);
    }

    /// What stands on the field: the part `die`, over its own shadow there.
    fn device(&mut self, die: &str, field: &str, metal: u8, bevel: f32) {
        let (cover, field) = (self.die(die), self.die(field));
        let (side, unit) = (self.side, self.unit);
        let (dx, dy) = ((0.9 * unit).round() as usize, (1.5 * unit).round() as usize);
        let mut shadow: Vec<f32> = (0..side * side).map(|k| if k % side >= dx && k / side >= dy { cover[k - dx - dy * side] } else { 0.0 }).collect();
        blur(&mut shadow, side, 1.4 * unit);
        for (k, dark) in shadow.iter().enumerate() {
            let left = 1.0 - dark * field[k] * 0.8;
            self.colour[k] *= left;
            self.glint[k] *= left;
        }
        self.part(die, metal, bevel, 1.0);
    }

    fn done(self) -> Relief {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let side = self.side;
        let places = (0..side * side).map(|k| Place {
            faces: (self.faces[k].normalize_or(Vec3::Z) * 32767.0).to_array().map(|v| v as i16),
            colour: self.colour[k].to_array().map(byte),
            there: byte(self.there[k]),
            glint: byte(self.glint[k]),
            stuff: self.stuff[k],
        }).collect();
        let mut soft = self.there;
        blur(&mut soft, side, 3.4 * self.unit);
        let small = side / 4;
        let shadow = ColorImage::new([small, small], (0..small * small).map(|k| Color32::from_black_alpha(byte(soft[(k % small) * 4 + 2 + ((k / small) * 4 + 2) * side]))).collect());
        Relief { side, mould: self.mould, places, shadow }
    }
}

/// A `die` at `side` places each way, its edges as sharp as there are places for: what it covers is read as
/// one smooth surface (a cubic B-spline through its pixels), and the edge is where that crosses a half.
fn finer(die: Vec<f32>, side: usize) -> Vec<f32> {
    if side == DIE {
        return die;
    }
    let scale = side as f32 / DIE as f32;
    // Which pixels a place lies among, and how much each of the four has of it.
    let among: Vec<([usize; 4], [f32; 4])> = (0..side).map(|k| {
        let at = (k as f32 + 0.5) / scale - 0.5;
        let (first, f) = (at.floor(), at - at.floor());
        let parts = [(1.0 - f).powi(3) / 6.0, (3.0 * f.powi(3) - 6.0 * f * f + 4.0) / 6.0, (3.0 * (1.0 - f).powi(3) - 6.0 * (1.0 - f).powi(2) + 4.0) / 6.0, f.powi(3) / 6.0];
        (std::array::from_fn(|i| (first as isize - 1 + i as isize).clamp(0, DIE as isize - 1) as usize), parts)
    }).collect();
    let across: Vec<f32> = (0..DIE * side).map(|k| {
        let (row, (at, parts)) = (&die[k / side * DIE..][..DIE], &among[k % side]);
        (0..4).map(|i| row[at[i]] * parts[i]).sum()
    }).collect();
    (0..side * side).map(|k| {
        let (at, parts) = &among[k / side];
        let covered: f32 = (0..4).map(|i| across[at[i] * side + k % side] * parts[i]).sum();
        // (The surface climbs an edge by some 0.6 a pixel.)
        ((covered - 0.5) * scale / 0.6 + 0.5).clamp(0.0, 1.0)
    }).collect()
}

/// Softens `field`, `side` places each way, by about `reach` of them (three box blurs), what is outside it as
/// its edge is.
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

/// The way each place of a surface of this `height` faces, its heights `strength` times as steep.
fn slopes(height: &[f32], side: usize, strength: f32) -> Vec<Vec3> {
    let step = |at: usize, k: usize, along: usize| {
        let (back, on) = (usize::from(at > 0), usize::from(at + 1 < side));
        (height[k + on * along] - height[k - back * along]) / (back + on) as f32
    };
    (0..side * side).map(|k| Vec3::new(-step(k % side, k, 1) * strength, -step(k / side, k, side) * strength, 1.0).normalize()).collect()
}

fn strike(piece: Piece, sheet: &GrayImage, side: usize) -> Relief {
    let mut anvil = Anvil::new(sheet, side, piece.mould());
    if piece == Piece::Emblem {
        anvil.edge("emblem_edge");
        anvil.field("emblem_field", [0.105, 0.098, 0.086], 58.0);
        anvil.part("emblem_rim", GOLD, 2.6, 0.96);
        anvil.edge("emblem_sockets");
        anvil.part("emblem_rivets", GOLD, 1.0, 1.0);
        anvil.device("emblem_chevrons", "emblem_field", GOLD, 2.2);
        return anvil.done();
    }
    if let Piece::Insignia(grade) = piece {
        let grade = grade.min(RANKS.len() - 1);
        let (rim, enamel, metal) = shield_of(grade);
        let highest = grade == RANKS.len() - 1;
        anvil.edge(if highest { "shield_laurel_edge" } else { "shield_edge" });
        if highest {
            anvil.part("laurel", rim, 1.2, 0.86);
        }
        anvil.part("shield", rim, 3.0, 1.0);
        anvil.field("shield_field", enamel, 62.0);
        anvil.device(&format!("rank {grade}"), "shield_field", metal, 1.4);
        if highest {
            anvil.part("shield_gem", GEM, 0.8, 1.0);
        }
        return anvil.done();
    }
    let (tier, enamel, glyph) = match piece {
        Piece::Medal(index) if index < achievements::ALL.len() => {
            let a = &achievements::ALL[index];
            (Some(a.tier), enamel_of(a.category), a.badge)
        }
        Piece::Class(class) if class < CLASSES.len() => CLASSES[class],
        _ => (None, [0.09, 0.09, 0.10], "question"),
    };
    let metal = tier.map_or(STEEL, metal_of);
    anvil.edge(match tier { Some(Tier::Platinum) => "disc_crest_edge", Some(Tier::Gold) => "disc_laurel_edge", _ => "disc_edge" });
    if matches!(tier, Some(Tier::Gold | Tier::Platinum)) {
        anvil.part("laurel", metal, 1.2, 0.86);
    }
    anvil.part("disc", metal, 3.2, 1.0);
    anvil.field("field", enamel, 40.0);
    match tier {
        Some(Tier::Silver) => anvil.part("beads", metal, 0.9, 1.0),
        Some(Tier::Platinum) => {
            anvil.part("gems", GEM, 1.1, 1.0);
            anvil.part("crest", metal, 1.6, 1.0);
            anvil.part("crest_gem", GEM, 0.8, 1.0);
        }
        _ => {}
    }
    anvil.device(glyph, "field", metal, 1.5);
    anvil.done()
}

// ---- Lighting it -----------------------------------------------------------------------------

/// The room a piece mirrors, by where the mirrored ray goes (to the side, and up): a wide soft light over
/// it, the dark at eye level, a warm floor.
struct Room {
    seen: Vec<Vec3>,
    /// Each stuff's glint by how nearly a place faces half way to the lamp.
    glints: Vec<[f32; Room::FINE]>,
}

impl Room {
    const SIDE: usize = 128;
    const FINE: usize = 1024;

    fn get() -> &'static Room {
        static ROOM: OnceLock<Room> = OnceLock::new();
        ROOM.get_or_init(|| {
            let along = |k: usize| k as f32 / (Self::SIDE - 1) as f32 * 2.0 - 1.0;
            let seen = (0..Self::SIDE * Self::SIDE).map(|k| {
                let (side, up) = (along(k % Self::SIDE), -along(k / Self::SIDE));
                let sky = ((up - 0.05) / 0.5).clamp(0.0, 1.0);
                let light = (-(up - 0.55).powi(2) / 0.03 - (side + 0.25).powi(2) / 0.35).exp();
                let floor = ((-up - 0.1) / 0.6).clamp(0.0, 1.0);
                Vec3::new(0.80, 0.90, 1.0) * (0.35 * sky + 1.1 * light) + Vec3::new(1.0, 0.78, 0.5) * (0.28 * floor)
            }).collect();
            let glints = STUFFS.iter().map(|stuff| std::array::from_fn(|k| (k as f32 / (Self::FINE - 1) as f32).powf(stuff.tight))).collect();
            Room { seen, glints }
        })
    }

    fn mirrored(&self, ray: Vec3) -> Vec3 {
        let at = |v: f32| ((v * 0.5 + 0.5) * (Self::SIDE - 1) as f32 + 0.5).clamp(0.0, (Self::SIDE - 1) as f32) as usize;
        self.seen[at(ray.x) + at(ray.y) * Self::SIDE]
    }
}

/// Where the lamp hangs over a page while nobody holds it: the upper left, as on the pictures.
const LAMP: Vec3 = Vec3::new(-0.50, -0.72, 0.60);

/// The colour of a light low behind a piece.
const LOW: Vec3 = Vec3::new(1.0, 0.80, 0.54);

impl Relief {
    /// The piece as it stands, `cast` of it (0 to 1): over where its metal stands it is the mould, without its
    /// colours.
    fn lit(&self, stance: Stance, cast: f32) -> ColorImage {
        let (room, turn) = (Room::get(), stance.turn());
        let lamp = stance.lamp.normalize_or(Vec3::Z);
        let low = (stance.low != Vec3::ZERO).then_some(stance.low);
        let half = (lamp + Vec3::Z).normalize_or(Vec3::Z);
        let byte = |v: f32| (v * 255.0 + 0.5) as u8;
        // (Bright metal nears white, never all of it at once.)
        let knee = |v: f32| if v > 0.7 { 0.7 + (v - 0.7) / (1.0 + (v - 0.7) / 0.3) } else { v };
        // How much of each row is metal, and how hot it is there: white where it was poured last, its glow on
        // the mould over it.
        let (side, level) = (self.side as f32, poured(self.mould, cast) * self.side as f32);
        let rows: Vec<(f32, Vec3)> = (0..self.side).map(|row| {
            if cast <= 0.0 || cast >= 1.0 {
                return (cast.clamp(0.0, 1.0), Vec3::ZERO);
            }
            let under = row as f32 + 0.5 - level;
            let (near, far) = ((-(under / (side * 0.010)).powi(2)).exp(), (-under.abs() / (side * if under < 0.0 { 0.060 } else { 0.028 })).exp());
            ((under / (side * 0.008) + 0.5).clamp(0.0, 1.0), Vec3::new(1.0, 0.80, 0.46) * near + Vec3::new(0.92, 0.42, 0.07) * (0.6 * far))
        }).collect();
        let pixels = self.places.iter().enumerate().map(|(k, place)| {
            if place.there == 0 {
                return Color32::TRANSPARENT;
            }
            let stuff = &STUFFS[place.stuff as usize];
            let colour = Vec3::from(place.colour.map(|v| f32::from(v) / 255.0));
            let faces = turn * Vec3::from(place.faces.map(|v| f32::from(v) / 32767.0));
            let mut seen = colour * (stuff.ambient + stuff.lamp * faces.dot(lamp).max(0.0));
            if place.stuff != EDGE {
                let glint = f32::from(place.glint) / 255.0;
                let near = room.glints[place.stuff as usize][(faces.dot(half).clamp(0.0, 1.0) * (Room::FINE - 1) as f32) as usize];
                let around = room.mirrored(Vec3::new(2.0 * faces.z * faces.x, 2.0 * faces.z * faces.y, 0.0));
                seen += Vec3::from(stuff.glint) * (near * glint) + around * if place.stuff == ENAMEL { Vec3::splat(0.10 * glint) } else { colour * stuff.mirrors };
                if let Some(low) = low {
                    // (What faces away from whoever looks, toward it.)
                    seen += LOW * (colour * 1.9 + Vec3::splat(0.22 * glint)) * faces.dot(low).max(0.0);
                }
            }
            let there = f32::from(place.there) / 255.0;
            let (metal, heat) = rows[k / self.side];
            if metal < 1.0 {
                let mould = Vec3::new(1.0, 1.02, 1.06) * (seen.dot(Vec3::new(0.30, 0.59, 0.11)) * 0.34 + 0.045 * there);
                seen = mould.lerp(seen, metal);
            }
            // (On the medal itself, not on the laurel round it.)
            if heat != Vec3::ZERO && ((k % self.side) as f32 + 0.5 - side * 0.5).abs() < side * self.mould.1 {
                seen += heat * (there * (0.55 + 0.45 * faces.z));
            }
            let [r, g, b] = seen.to_array().map(|v| byte(knee(v).min(there)));
            Color32::from_rgba_premultiplied(r, g, b, place.there)
        }).collect();
        ColorImage::new([self.side, self.side], pixels)
    }
}

/// How a piece stands: turned to its right and downward (radians), under a lamp in a direction; and a light low
/// behind it, by its direction and strength (none: zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stance {
    pub right: f32,
    pub down: f32,
    pub lamp: Vec3,
    pub low: Vec3,
}

impl Stance {
    /// Facing whoever looks, under the lamp as it hangs.
    pub(crate) const STILL: Stance = Stance { right: 0.0, down: 0.0, lamp: LAMP, low: Vec3::ZERO };

    fn turn(self) -> Mat3 {
        Mat3::from_rotation_x(-self.down) * Mat3::from_rotation_y(self.right)
    }

    /// Whether it is lit alike, to the eye.
    fn like(self, other: Stance) -> bool {
        (self.lamp - other.lamp).abs().max_element() < 0.012 && (self.low - other.low).abs().max_element() < 0.02 && (self.right - other.right).abs() < 0.006 && (self.down - other.down).abs() < 0.006
    }
}

/// How a piece at `at` stands while the pointer is over `reach`, the part of the page it answers on: it
/// turns to face the pointer, easing after it, and the lamp comes along. With the pointer elsewhere it comes
/// back to rest. (`id`: its own, where it is kept between frames.)
pub(crate) fn follows(ui: &Ui, id: Id, at: Rect, reach: Rect) -> Stance {
    /// How fast it turns, and how much it swings past.
    const PULL: f32 = 90.0;
    const DAMP: f32 = 13.0;
    #[derive(Clone, Copy, Default)]
    struct Swing {
        /// To the right and down, and how much of the lamp the pointer has (its direction with it).
        at: [f32; 5],
        speed: [f32; 5],
    }
    if motion::reduced(ui.ctx()) || motion::still(ui.ctx()) || !ui.is_enabled() {
        return Stance::STILL;
    }
    let mut swing: Swing = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut goal = [0.0; 5];
    if let Some(pointer) = ui.ctx().pointer_hover_pos().filter(|_| ui.rect_contains_pointer(reach)) {
        let away = pointer - at.center();
        let side = vec2(away.x / (reach.width() * 0.5).max(1.0), away.y / (reach.height() * 0.5).max(1.0)).clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
        let from = (away / 170.0).clamp(Vec2::splat(-1.2), Vec2::splat(1.2));
        goal = [side.x * 0.44, side.y * 0.30, 1.0, from.x, from.y];
    } else {
        // (The lamp goes back the way it hangs, not by way of the middle.)
        (goal[3], goal[4]) = (swing.at[3], swing.at[4]);
    }
    let settled = goal.iter().zip(&swing.at).all(|(a, b)| (a - b).abs() < 0.002) && swing.speed.iter().all(|v| v.abs() < 0.01);
    if !settled {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        // (In steps short enough to be steady however long the frame took.)
        let steps = (dt / 0.008).ceil().max(1.0);
        for _ in 0..steps as usize {
            for (k, goal) in goal.iter().enumerate() {
                swing.speed[k] += ((goal - swing.at[k]) * PULL - swing.speed[k] * DAMP) * dt / steps;
                swing.at[k] += swing.speed[k] * dt / steps;
            }
        }
        ui.data_mut(|d| d.insert_temp(id, swing));
        ui.ctx().request_repaint();
    }
    let [right, down, held, x, y] = swing.at;
    // (Held a little over the pointer: from right in front all of a piece would shine alike.)
    Stance { right, down, lamp: LAMP.lerp(Vec3::new(x, y - 0.42, 0.55), held.clamp(0.0, 1.0) * 0.85), low: Vec3::ZERO }
}

// ---- The pieces there are --------------------------------------------------------------------

struct Struck {
    piece: Piece,
    relief: Relief,
    face: TextureHandle,
    shadow: TextureHandle,
    /// How it was lit last, and how much of it was cast.
    lit: (Stance, f32),
    /// When it was struck, and last shown (egui's time).
    since: f64,
    shown: f64,
}

/// The dies, unpacked the first time a piece is struck (some 6 MB: let go of with [`Foundry::rest`]).
type Sheet = Arc<OnceLock<Option<GrayImage>>>;

/// The pieces struck so far, and those on the anvil.
#[derive(Default)]
pub(crate) struct Foundry {
    struck: Vec<Struck>,
    under_way: Vec<(Piece, usize, Receiver<Relief>)>,
    sheet: Sheet,
}

impl Foundry {
    /// `piece` in `rect` (its cell: a medal leaves room round it for its laurel), standing as `stance` has
    /// it, `cast` of it (0 to 1), seen as much as `shows` (0 to 1).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(&mut self, ui: &Ui, painter: &Painter, rect: Rect, piece: Piece, stance: Stance, cast: f32, shows: f32) {
        let ctx = ui.ctx();
        let light = Color32::WHITE.gamma_multiply(shows);
        self.take_in(ctx, stance, cast);
        let now = ctx.input(|i| i.time);
        // (As large as it is shown, or near enough: a die's own size serves what is smaller.)
        let pixels = rect.width() * ctx.pixels_per_point();
        let side = SIDES.into_iter().find(|side| *side as f32 >= pixels * 0.94).unwrap_or(SIDES[SIDES.len() - 1]);
        if self.struck.iter().find(|struck| struck.piece == piece).is_none_or(|struck| struck.relief.side < side) {
            self.begin(ctx, piece, side);
        }
        let Some(struck) = self.struck.iter_mut().find(|struck| struck.piece == piece) else {
            piece.picture(ctx, painter, rect, cast, light);
            return;
        };
        struck.shown = now;
        if !struck.lit.0.like(stance) || (struck.lit.1 - cast).abs() > 0.002 {
            struck.face.set(struck.relief.lit(stance, cast), OPTIONS);
            struck.lit = (stance, cast);
        }
        let come = if motion::still(ctx) || motion::reduced(ctx) { 1.0 } else { motion::progress(now, struck.since, APPEAR) };
        if come < 1.0 {
            piece.picture(ctx, painter, rect, cast, light);
            ctx.request_repaint();
        }
        let come = motion::smooth(come) * shows;
        // Its shadow under it, the further off the more it is turned.
        let fall = rect.width() * (0.022 + 0.03 * (stance.right.abs() + stance.down.abs()));
        painter.add(turned(struck.shadow.id(), rect.translate(vec2(-stance.lamp.x * fall * 0.6, fall)), stance, 0.0, Color32::from_white_alpha((168.0 * come) as u8), 2));
        // Its side, where it is turned: the piece again behind itself, dark, a point at a time.
        let thick = rect.width() * 0.045;
        let seen = thick * stance.right.sin().abs().max(stance.down.sin().abs()) * ctx.pixels_per_point();
        let slices = (seen / 1.2).ceil().min(16.0) as usize;
        for k in 0..slices {
            let back = (slices - k) as f32 / slices as f32;
            let grey = Color32::from_gray((112.0 - 60.0 * back) as u8).gamma_multiply(come);
            painter.add(turned(struck.face.id(), rect, stance, -thick * back, grey, 3));
        }
        painter.add(turned(struck.face.id(), rect, stance, 0.0, Color32::WHITE.gamma_multiply(come), 8));
    }

    /// Whether `piece` has been struck.
    pub(crate) fn stands(&self, piece: Piece) -> bool {
        self.struck.iter().any(|struck| struck.piece == piece)
    }

    /// Whether every piece asked for has been struck (for captures).
    pub(crate) fn idle(&self) -> bool {
        self.under_way.is_empty()
    }

    /// The page with pieces on it has been left: what they are struck from is let go of.
    pub(crate) fn rest(&mut self) {
        self.sheet = Sheet::default();
        self.struck.truncate(KEPT / 2);
    }

    fn begin(&mut self, ctx: &Context, piece: Piece, side: usize) {
        if self.under_way.iter().any(|(known, of, _)| *known == piece && *of >= side) {
            return;
        }
        let (tx, rx) = channel();
        let (ctx, sheet) = (ctx.clone(), self.sheet.clone());
        let spawned = std::thread::Builder::new().name("launcher foundry".into()).spawn(move || {
            let sheet = sheet.get_or_init(|| match image::load_from_memory_with_format(SHEET, image::ImageFormat::Png) {
                Ok(sheet) => Some(sheet.into_luma8()),
                Err(error) => {
                    log::warn!("the dies: {error}");
                    None
                }
            });
            if let Some(sheet) = sheet {
                let _ = tx.send(strike(piece, sheet, side));
                ctx.request_repaint();
            }
        });
        match spawned {
            Ok(_) => self.under_way.push((piece, side, rx)),
            Err(error) => log::warn!("a piece of the foundry's: {error}"),
        }
    }

    fn take_in(&mut self, ctx: &Context, stance: Stance, cast: f32) {
        let now = ctx.input(|i| i.time);
        let mut struck = Vec::new();
        self.under_way.retain(|(piece, _, rx)| match rx.try_recv() {
            Ok(relief) => {
                struck.push((*piece, relief));
                false
            }
            Err(TryRecvError::Empty) => true,
            // (No dies to strike it from: its picture stays.)
            Err(TryRecvError::Disconnected) => false,
        });
        for (piece, relief) in struck {
            // (Struck again, larger: it takes the other's place as it stands.)
            let since = match self.struck.iter().position(|known| known.piece == piece) {
                Some(at) if self.struck[at].relief.side >= relief.side => continue,
                Some(at) => self.struck.swap_remove(at).since,
                None => now,
            };
            let face = ctx.load_texture(format!("struck {piece:?}"), relief.lit(stance, cast), OPTIONS);
            let shadow = ctx.load_texture(format!("shadow {piece:?}"), relief.shadow.clone(), TextureOptions::LINEAR);
            self.struck.push(Struck { piece, relief, face, shadow, lit: (stance, cast), since, shown: now });
        }
        while self.struck.len() > KEPT {
            let last = (0..self.struck.len()).min_by(|&a, &b| self.struck[a].shown.total_cmp(&self.struck[b].shown)).expect("some are kept");
            self.struck.swap_remove(last);
        }
    }
}

/// (Mipmapped: most pieces are shown smaller than they are struck.)
const OPTIONS: TextureOptions = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };

/// Where a place on a plate at `rect` (its share of the way across it and down) is seen, with the plate standing
/// as `stance` has it, `rise` points over the page (before it is turned), from a little way off.
pub(crate) fn seen_at(rect: Rect, stance: Stance, rise: f32) -> impl Fn(Vec2) -> Pos2 {
    let turn = stance.turn();
    let (middle, half) = (rect.center(), rect.size() * 0.5);
    let eye = rect.width().max(rect.height()) * 2.4;
    move |share| {
        let place = turn * Vec3::new((share.x * 2.0 - 1.0) * half.x, (share.y * 2.0 - 1.0) * half.y, rise);
        middle + vec2(place.x, place.y) * (eye / (eye - place.z))
    }
}

/// `texture` on such a plate, in `fine` pieces each way for what is far to be small.
pub(crate) fn turned(texture: TextureId, rect: Rect, stance: Stance, rise: f32, tint: Color32, fine: usize) -> Shape {
    let seen = seen_at(rect, stance, rise);
    let mut mesh = Mesh::with_texture(texture);
    mesh.reserve_vertices((fine + 1) * (fine + 1));
    mesh.reserve_triangles(2 * fine * fine);
    for k in 0..(fine + 1) * (fine + 1) {
        let uv = pos2((k % (fine + 1)) as f32, (k / (fine + 1)) as f32) / fine as f32;
        mesh.vertices.push(egui::epaint::Vertex { pos: seen(uv.to_vec2()), uv, color: tint });
    }
    for row in 0..fine as u32 {
        for column in 0..fine as u32 {
            let (a, wide) = (row * (fine as u32 + 1) + column, fine as u32 + 1);
            mesh.add_triangle(a, a + 1, a + wide);
            mesh.add_triangle(a + 1, a + wide + 1, a + wide);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet_of_dies() -> GrayImage {
        image::load_from_memory_with_format(SHEET, image::ImageFormat::Png).expect("the dies").into_luma8()
    }

    /// Every rank and every achievement has the dies it is struck from, and what is struck is as its picture
    /// is: solid where that is, in its colours.
    #[test]
    fn every_piece_can_be_struck() {
        let sheet = sheet_of_dies();
        let names: Vec<&str> = NAMES.lines().collect();
        assert_eq!(sheet.width() as usize, DIE_COLS * DIE);
        assert!(names.len() <= DIE_COLS * (sheet.height() as usize / DIE), "{} dies", names.len());
        for a in achievements::ALL {
            assert!(names.contains(&a.badge), "{}: no die for its {}; run tools/profiles/badges.py --dies", a.id, a.badge);
        }
        // (A medal for every class of computers there is, no two alike.)
        use ta_config::benchmark::Tier as Class;
        let last = std::iter::successors(Some(Class::Peewee), |class| class.next_at().map(Class::of)).inspect(|class| {
            assert!(names.contains(&CLASSES[*class as usize].2), "{}: no die for its {}", class.name(), CLASSES[*class as usize].2);
        }).last();
        assert_eq!(last.map(|class| class as usize + 1), Some(CLASSES.len()));
        assert!((0..CLASSES.len()).all(|k| CLASSES[..k].iter().all(|other| other.2 != CLASSES[k].2)));
        let solid = |piece: Piece| strike(piece, &sheet, DIE).places.iter().filter(|p| p.there > 200).count();
        assert!((0..CLASSES.len()).all(|class| solid(Piece::Class(class)) > 24_000));
        let pictures = image::load_from_memory(include_bytes!("../../../crates/ta_ui/badges/ranks.png")).expect("the insignia").into_rgba8();
        for grade in 0..RANKS.len() {
            let struck = strike(Piece::Insignia(grade), &sheet, DIE).lit(Stance::STILL, 1.0);
            let (mut apart, mut solid) = (0.0, 0);
            for (x, y) in (0..128u32).flat_map(|y| (0..128u32).map(move |x| (x, y))) {
                let ours = struck.pixels[(x * 2 + 1) as usize + (y * 2 + 1) as usize * DIE].to_array();
                let theirs = pictures.get_pixel((grade as u32 % 16) * 128 + x, (grade as u32 / 16) * 128 + y).0;
                if theirs[3] == 255 {
                    assert!(ours[3] > 200, "rank {grade} has a hole at {x}, {y}");
                    apart += (0..3).map(|k| (f32::from(ours[k]) - f32::from(theirs[k])).abs()).sum::<f32>() / 3.0;
                    solid += 1;
                }
            }
            assert!(solid > 5000 && apart / (solid as f32) < 40.0, "rank {grade}: {solid} solid, {} apart", apart / solid as f32);
        }
    }

    /// The light runs over a piece with the lamp: what faces it is brighter; and a medal not begun has no
    /// colours of its own, one half cast has them where its metal stands.
    #[test]
    fn a_piece_is_lit_from_where_the_lamp_is() {
        let relief = strike(Piece::Insignia(16), &sheet_of_dies(), DIE);
        let bright = |lamp: Vec3, x: std::ops::Range<usize>| {
            let image = relief.lit(Stance { lamp, ..Stance::STILL }, 1.0);
            x.flat_map(|x| (60..180).map(move |y| (x, y))).map(|(x, y)| image.pixels[x + y * DIE].r() as f32).sum::<f32>()
        };
        // (The rim's left and right flanks.)
        let (left, right) = (46..58, 200..212);
        let ratio = |lamp: Vec3| bright(lamp, left.clone()) / bright(lamp, right.clone());
        assert!(ratio(Vec3::new(-1.0, 0.0, 0.6)) > 1.3 * ratio(Vec3::new(1.0, 0.0, 0.6)));
        let coloured = |image: &ColorImage, rows: std::ops::Range<usize>| image.pixels[rows.start * DIE..rows.end * DIE].iter().filter(|p| p.r().abs_diff(p.b()) >= 14).count();
        let mould = relief.lit(Stance::STILL, 0.0);
        assert_eq!(coloured(&mould, 0..DIE), 0, "a piece not begun is grey");
        assert!(mould.pixels.iter().any(|p| p.r() > 40));
        let half = relief.lit(Stance::STILL, 0.5);
        // (Well clear of the glow where the metal stands.)
        let level = (poured(MOULD, 0.5) * DIE as f32) as usize;
        assert_eq!(coloured(&half, 0..level - 90), 0);
        assert!(coloured(&half, level + 20..DIE) > 5000);
        for mould in [MOULD, EMBLEM_MOULD] {
            let poured = |cast| poured(mould, cast);
            assert!(poured(0.0) > poured(0.4) && poured(0.4) > poured(1.0) && poured(1.0) > 0.0 && poured(0.0) < 1.0);
        }
    }

    /// The emblem is as its picture is: brass where that is, dark between; and a light low behind it takes hold
    /// of the flanks that face it, not of what faces whoever looks.
    #[test]
    fn the_emblem_is_struck_as_it_is_drawn() {
        let relief = strike(Piece::Emblem, &sheet_of_dies(), DIE);
        let image = relief.lit(Stance::STILL, 1.0);
        let picture = ta_ui::icon::emblem_rgba(512);
        let (mut apart, mut solid) = (0, 0);
        for (x, y) in (0..DIE).flat_map(|y| (0..DIE).map(move |x| (x, y))) {
            let share = |v: usize| (0.5 + ((v as f32 + 0.5) / DIE as f32 - 0.5) * 128.0 / 112.0 * 1016.0 / 1024.0) * 512.0;
            let (px, py) = (share(x), share(y));
            if !(1.0..511.0).contains(&px) || !(1.0..511.0).contains(&py) {
                continue;
            }
            let theirs = &picture[(py as usize * 512 + px as usize) * 4..][..4];
            let ours = image.pixels[x + y * DIE].to_array();
            if theirs[3] == 255 {
                solid += 1;
                let brass = |c: &[u8]| c[0] > 90 && c[0] > c[2].saturating_add(24);
                apart += usize::from(ours[3] < 200 || brass(&ours) != brass(theirs));
            }
        }
        assert!(solid > 30_000 && apart * 100 < solid * 12, "{apart} of {solid} places are not as they are drawn");
        let low = relief.lit(Stance { low: Vec3::new(-0.93, -0.1, -0.3), ..Stance::STILL }, 1.0);
        let gained = |x: std::ops::Range<usize>| x.flat_map(|x| (100..156).map(move |y| (x, y))).map(|(x, y)| i64::from(low.pixels[x + y * DIE].g()) - i64::from(image.pixels[x + y * DIE].g())).sum::<i64>();
        let rim = (DIE as f32 * EMBLEM_MOULD.1 * 0.75f32.sqrt()) as usize;
        let (left, right) = (DIE / 2 - rim..DIE / 2 - rim + 6, DIE / 2 + rim - 6..DIE / 2 + rim);
        assert!(gained(left.clone()) > 4000, "the flank toward the light takes {}", gained(left));
        assert_eq!(gained(right), 0, "the one away from it takes none");
        // (The field between the rim and the chevrons, but for the rings turned in it.)
        let field = DIE / 2 - rim + 24..DIE / 2 - rim + 30;
        assert!(gained(field.clone()) * 20 < gained(left), "nor the field: {}", gained(field));
    }

    /// Struck larger, a piece is the same piece: as much of its cell, and its edges sharper.
    #[test]
    fn a_larger_piece_is_the_same_piece() {
        let sheet = sheet_of_dies();
        let (small, large) = (strike(Piece::Insignia(20), &sheet, DIE), strike(Piece::Insignia(20), &sheet, 2 * DIE));
        let covered = |relief: &Relief| relief.places.iter().map(|p| f64::from(p.there) / 255.0).sum::<f64>() / relief.places.len() as f64;
        assert!((covered(&small) - covered(&large)).abs() < 0.004, "{} and {}", covered(&small), covered(&large));
        let edge = |relief: &Relief| relief.places.iter().filter(|p| p.there > 8 && p.there < 247).count() as f64;
        assert!(edge(&large) < 2.6 * edge(&small), "its edges have not blurred: {} and {}", edge(&small), edge(&large));
    }

    /// What lighting a piece takes, at each size (`--ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_long_the_light_takes() {
        let sheet = sheet_of_dies();
        for side in SIDES {
            let since = std::time::Instant::now();
            let relief = strike(Piece::Insignia(16), &sheet, side);
            let struck = since.elapsed();
            let since = std::time::Instant::now();
            for k in 0..100 {
                std::hint::black_box(relief.lit(Stance { lamp: Vec3::new(k as f32 * 0.01 - 0.5, -0.6, 0.6), ..Stance::STILL }, 0.6));
            }
            println!("{side}: struck in {struck:.1?}, lit in {:.2?}", since.elapsed() / 100);
        }
    }

    /// Struck off the interface's thread, shown by its picture till then, and no more asked for once it stands.
    #[test]
    fn a_piece_comes_and_stays() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut foundry = Foundry::default();
        let frame = |foundry: &mut Foundry, piece: Piece| {
            ctx.run_ui(Default::default(), |ui| {
                let painter = ui.painter().clone();
                foundry.paint(ui, &painter, Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)), piece, Stance::STILL, 1.0, 1.0);
            }).drop_without_applying_deltas();
        };
        frame(&mut foundry, Piece::Insignia(3));
        assert!(!foundry.idle() && foundry.struck.is_empty());
        let start = std::time::Instant::now();
        while foundry.struck.is_empty() {
            assert!(start.elapsed().as_secs() < 30, "the piece is never struck");
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&mut foundry, Piece::Insignia(3));
        }
        assert!(foundry.idle());
        frame(&mut foundry, Piece::Insignia(3));
        assert!(foundry.idle() && foundry.struck.len() == 1);
    }
}
