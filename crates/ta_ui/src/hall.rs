//! The hall the launcher's pages and the game's menus hang in: the etched wall ([`crate::steel::wall`]) as great plates
//! riveted side by side, each a piece of its own, in the light of lamps over the window, and the two sides' signs on it,
//! cast in steel. Original art: the plates and the signs' castings are `tools/look/wall.py`'s; the seams, the rivets and
//! the light are made here.
//!
//! None of it moves: it is made once for a window's size and kept, and put up again as it is ([`paint`]). A page that
//! goes on past its edge goes into it there ([`veil`]).
//!
//! Where the steelwork is a theme's own make with a wall of its own ([`steel::has_a_wall`]) it is that which stands here: its
//! glass, a picture of the theme's as light in it ([`set_picture`]), the signs of light.
use std::sync::{Arc, OnceLock};

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rangef, Rect, Shape, TextureId, TextureOptions, Vec2, pos2, vec2};

use crate::steel;

const CAST: &[u8] = include_bytes!("../steel/cast.png");

/// What stands on a window's wall that its plates go by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stands {
    /// Where the first column of plates ends: the one a column of buttons stands on.
    pub column: Option<f32>,
    /// Where words stand straight on the wall: no plate ends across them.
    pub words: Vec<Rect>,
}

impl Stands {
    /// Whether a plate of the wall over `window` ends across `words` for all that: a seam through them.
    pub fn ends_across(&self, window: Rect, words: Rect) -> bool {
        let words = words.translate(-window.min.to_vec2());
        plates(window.size(), &self.from(window)).iter()
            .any(|(rect, _)| words.min.x < rect.max.x && words.max.x > rect.min.x && rect.max.y > words.min.y && rect.max.y < words.max.y)
    }

    /// The same from the upper left corner of `window`.
    fn from(&self, window: Rect) -> Stands {
        let from = -window.min.to_vec2();
        Stands { column: self.column.map(|x| x + from.x), words: self.words.iter().map(|words| words.translate(from)).collect() }
    }
}

/// A side's sign on the wall: where (square), whose, and how strong (1: as it was cast; less: it goes into the wall).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign {
    pub rect: Rect,
    pub arm: bool,
    pub strength: f32,
    /// The plate of its own it hangs on, laid on the others; else it hangs on the wall as that comes.
    pub plate: Option<Rect>,
}

// ---- The light -------------------------------------------------------------------------------

/// A lamp's light: where it falls and how far it reaches from there, in shares of the window across and down, and how
/// much it gives of each colour.
struct Lamp {
    at: [f32; 2],
    reach: [f32; 2],
    gives: [f32; 3],
}

/// Three cold ones hang over the window; a warmer light comes up from its foot, at the left above all.
const LAMPS: [Lamp; 5] = [
    Lamp { at: [0.13, -0.045], reach: [0.19, 0.62], gives: [0.66, 0.72, 0.83] },
    Lamp { at: [0.50, -0.067], reach: [0.26, 0.42], gives: [0.61, 0.66, 0.77] },
    Lamp { at: [0.93, -0.045], reach: [0.20, 0.55], gives: [0.51, 0.55, 0.64] },
    Lamp { at: [0.06, 1.04], reach: [0.24, 0.36], gives: [0.61, 0.50, 0.35] },
    Lamp { at: [0.72, 1.08], reach: [0.36, 0.24], gives: [0.41, 0.34, 0.24] },
];
/// How much of the wall's own light there is where none of them reaches.
const DARK: f32 = 0.74;

/// The light on the wall so far across and down it: 1 as its picture was made.
fn light(across: f32, down: f32) -> [f32; 3] {
    let mut lit = steel::daylight(down).map(|v| v * DARK);
    for lamp in &LAMPS {
        let (x, y) = ((across - lamp.at[0]) / lamp.reach[0], (down - lamp.at[1]) / lamp.reach[1]);
        let much = (-(x * x + y * y)).exp();
        for (lit, gives) in lit.iter_mut().zip(lamp.gives) { *lit += gives * much; }
    }
    lit
}

// ---- The plates ------------------------------------------------------------------------------

/// Plates are cut to this, and the light on them is reckoned at every one of it.
const UNIT: f32 = 40.0;
/// How far in from a plate's edges its rivets stand, how far apart about, how large one is across half of it, and how
/// much room its picture has with its shadow.
const RIVETS: (f32, f32, f32, f32) = (10.0, 46.0, 2.6, 10.0);
/// How much lighter a rivet's picture is than it is ever seen (as `steel::WALL_LIGHT`).
const RIVET_LIGHT: f32 = 1.9;
/// What the wall is on the whole, as its picture was made.
const FLAT: [f32; 3] = [36.7, 36.9, 38.1];

/// A number for this place, always the same one.
fn draw(column: u32, row: u32) -> u32 {
    let mut v = column.wrapping_mul(0x9E37_79B9) ^ row.wrapping_add(17).wrapping_mul(0x85EB_CA6B);
    v = (v ^ (v >> 16)).wrapping_mul(0x7FEB_352D);
    v = (v ^ (v >> 15)).wrapping_mul(0x846C_A68B);
    v ^ (v >> 16)
}

/// Where a plate is, from the window's upper left corner, and the number its looks are drawn from.
type Plate = (Rect, u32);

/// The wall's plates, column by column from the window's upper left corner: the same ones there however large it is, but
/// that none ends across words. One that would ends over them, or goes on to their foot.
fn plates(size: Vec2, stands: &Stands) -> Vec<Plate> {
    let mut found = Vec::new();
    let (mut left, mut column) = (-1.5 * UNIT, 0);
    while left < size.x {
        let right = stands.column.filter(|&right| column == 0 && right >= UNIT).unwrap_or(left + (6 + draw(column, 0) % 6) as f32 * UNIT);
        let words: Vec<Rangef> = stands.words.iter().filter(|words| words.min.x < right && words.max.x > left).map(|words| words.y_range()).collect();
        let free = |y: f32| !words.iter().any(|words| words.min < y && words.max > y);
        let mut top = -((1 + draw(column, 1) % 5) as f32) * UNIT;
        let mut row = 2;
        while top < size.y {
            let wanted = top + (4 + draw(column, row) % 6) as f32 * UNIT;
            // (The nearest place where one may end; rather further down than cut short.)
            let far = |y: f32| if y < wanted { 3.0 * (wanted - y) } else { y - wanted };
            let foot = if free(wanted) { wanted } else {
                words.iter().flat_map(|words| [words.min, words.max]).filter(|&y| y >= top + UNIT && free(y)).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap_or(size.y.max(wanted) + UNIT)
            };
            found.push((Rect::from_min_max(pos2(left, top), pos2(right, foot)), draw(column, row + 1000)));
            (top, row) = (foot, row + 1);
        }
        (left, column) = (right, column + 1);
    }
    found
}

/// What the wall is put together from: its plates (the etched tile), what lies on them (seams, bevels, shade: flat
/// colours) and the rivets.
struct Build {
    window: Rect,
    ppp: f32,
    /// The tile's side and a rivet's picture's, pixels.
    side: i32,
    rivet: i32,
    etched: Mesh,
    flat: Mesh,
    rivets: Mesh,
}

impl Build {
    fn new(ctx: &Context, window: Rect, [tile, rivet]: [(TextureId, i32); 2]) -> Build {
        Build { window, ppp: ctx.pixels_per_point(), side: tile.1, rivet: rivet.1, etched: Mesh::with_texture(tile.0), flat: Mesh::default(), rivets: Mesh::with_texture(rivet.0) }
    }

    /// Whole pixels, for points from the window's upper left corner.
    fn px(&self, v: f32) -> i32 { (v * self.ppp).round() as i32 }

    /// So many points, one pixel at the least.
    fn thick(&self, v: f32) -> i32 { self.px(v).max(1) }

    fn at(&self, x: i32, y: i32) -> Pos2 { self.window.min + vec2(x as f32, y as f32) / self.ppp }

    fn light(&self, x: i32, y: i32) -> [f32; 3] {
        let size = self.window.size() * self.ppp;
        light(x as f32 / size.x.max(1.0), y as f32 / size.y.max(1.0))
    }

    /// A flat face between four places (upper left, upper right, lower left, lower right), a colour at each.
    fn face(&mut self, corners: [[i32; 2]; 4], colours: [Color32; 4]) {
        let first = self.flat.vertices.len() as u32;
        for ([x, y], colour) in corners.into_iter().zip(colours) { let at = self.at(x, y); self.flat.colored_vertex(at, colour); }
        self.flat.add_triangle(first, first + 1, first + 2);
        self.flat.add_triangle(first + 1, first + 3, first + 2);
    }

    /// What is between two rects, going over from one colour to the other.
    fn ring(&mut self, outer: [i32; 4], inner: [i32; 4], outside: Color32, inside: Color32) {
        let ([a, b, c, d], [e, f, g, h]) = (outer, inner);
        self.face([[a, b], [c, b], [e, f], [g, f]], [outside, outside, inside, inside]);
        self.face([[e, h], [g, h], [a, d], [c, d]], [inside, inside, outside, outside]);
        self.face([[a, b], [e, f], [a, d], [e, h]], [outside, inside, outside, inside]);
        self.face([[g, f], [c, b], [g, h], [c, d]], [inside, outside, inside, outside]);
    }

    /// Where the light is reckoned along a plate's side: every [`UNIT`] from its start, and at its end.
    fn along(&self, from: i32, to: i32) -> Vec<i32> {
        let start = from as f32 / self.ppp;
        let mut at: Vec<i32> = (0..).map(|k| self.px(start + k as f32 * UNIT)).take_while(|&v| v < to).collect();
        at.push(to);
        at
    }

    /// A plate: its etched face, as light and as brown as its number has it, the seam round it, its edges in the light
    /// and out of it, and its rivets (`riveted`; some are welded).
    fn plate(&mut self, (rect, number): Plate, riveted: bool) {
        let share = |shift: u32| (number >> shift & 0xFF) as f32 / 255.0;
        // (One in four is an older one, browner.)
        let older = share(0) < 0.24;
        let brown = if older { 0.165 } else { -0.042 + 0.112 * share(8) };
        let tone = (0.92 + 0.16 * share(16)) * if older { 0.96 } else { 1.0 };
        let metal = [tone * (1.0 + brown), tone * (1.0 + 0.25 * brown), tone * (1.0 - 0.8 * brown)];
        // (How much of its etching is worn away.)
        let worn = 0.45 * share(24);
        let [x0, y0, x1, y1] = [self.px(rect.min.x), self.px(rect.min.y), self.px(rect.max.x), self.px(rect.max.y)];
        if x1 <= x0 || y1 <= y0 { return; }
        let (across, down) = (self.along(x0, x1), self.along(y0, y1));
        let shift = [(draw(number, 1) % self.side.max(1) as u32) as i32, (draw(number, 2) % self.side.max(1) as u32) as i32];
        let (etched, flat) = (self.etched.vertices.len() as u32, self.flat.vertices.len() as u32);
        let shade = |lit: [f32; 3], each: [f32; 3], a: f32| {
            let [r, g, b] = std::array::from_fn(|c| (lit[c] * metal[c] * each[c]).round().clamp(0.0, 255.0) as u8);
            Color32::from_rgba_premultiplied(r, g, b, (a * 255.0).round() as u8)
        };
        for &y in &down {
            for &x in &across {
                let (at, lit) = (self.at(x, y), self.light(x, y));
                let uv = pos2((x - x0 + shift[0]) as f32 / self.side as f32, (y - y0 + shift[1]) as f32 / self.side as f32);
                self.etched.vertices.push(Vertex { pos: at, uv, color: shade(lit, [255.0 / steel::WALL_LIGHT; 3], 1.0) });
                self.flat.colored_vertex(at, shade(lit, FLAT.map(|v| v * worn), worn));
            }
        }
        let wide = across.len() as u32;
        for row in 0..down.len() as u32 - 1 {
            for column in 0..wide - 1 {
                for (mesh, first) in [(&mut self.etched, etched), (&mut self.flat, flat)] {
                    let k = first + row * wide + column;
                    mesh.add_triangle(k, k + 1, k + wide);
                    mesh.add_triangle(k + 1, k + wide + 1, k + wide);
                }
            }
        }

        // The seam, half of it this plate's.
        let (seam, edge) = (self.thick(1.2), self.thick(1.2));
        let gap = Color32::from_black_alpha(178);
        let outer = [x0, y0, x1, y1];
        let shrunk = |by: i32| [x0 + by, y0 + by, (x1 - by).max(x0 + by), (y1 - by).max(y0 + by)];
        self.ring(outer, shrunk(seam), gap, gap);
        // The edge next to it: to the light at the top and the left, away from it at the foot and the right.
        let (rim, face) = (shrunk(seam), shrunk(seam + edge));
        let glint = |build: &Build, x: i32, y: i32| shade(build.light(x, y), FLAT.map(|v| v * 0.80), 0.0);
        for (k, pair) in self.along(rim[0], rim[2]).windows(2).enumerate() {
            let (a, b) = (glint(self, pair[0], rim[1]), glint(self, pair[1], rim[1]));
            let from = if k == 0 { face[0] } else { pair[0] };
            self.face([[pair[0], rim[1]], [pair[1], rim[1]], [from, face[1]], [pair[1].min(face[2]), face[1]]], [a, b, a, b]);
        }
        for (k, pair) in self.along(rim[1], rim[3]).windows(2).enumerate() {
            let (a, b) = (glint(self, rim[0], pair[0]), glint(self, rim[0], pair[1]));
            let from = if k == 0 { face[1] } else { pair[0] };
            self.face([[rim[0], pair[0]], [face[0], from], [rim[0], pair[1]], [face[0], pair[1].min(face[3])]], [a, a, b, b]);
        }
        let away = Color32::from_black_alpha(98);
        self.face([[face[0], face[3]], [face[2], face[3]], [rim[0], rim[3]], [rim[2], rim[3]]], [away; 4]);
        self.face([[face[2], face[1]], [rim[2], rim[1]], [face[2], face[3]], [rim[2], rim[3]]], [away; 4]);
        // A little dirt has gathered along it.
        let deep = self.px(16.0).min((face[2] - face[0]) / 2).min((face[3] - face[1]) / 2);
        if deep > 0 { self.ring(face, [face[0] + deep, face[1] + deep, face[2] - deep, face[3] - deep], Color32::from_black_alpha(58), Color32::TRANSPARENT); }

        if !riveted || share(4) > 0.86 { return; }
        let (inset, apart, ..) = RIVETS;
        let stand = rect.shrink(inset);
        let steps = |length: f32| ((length / apart).round() as i32).max(1);
        let (level, upright) = (steps(stand.width()), steps(stand.height()));
        for k in 0..=level {
            let x = stand.min.x + stand.width() * k as f32 / level as f32;
            for y in [stand.min.y, stand.max.y] { self.rivet(pos2(x, y)); }
        }
        for k in 1..upright {
            let y = stand.min.y + stand.height() * k as f32 / upright as f32;
            for x in [stand.min.x, stand.max.x] { self.rivet(pos2(x, y)); }
        }
    }

    /// A rivet, one pixel of its picture to one of the display.
    fn rivet(&mut self, middle: Pos2) {
        let half = self.rivet / 2;
        let (x, y) = (self.px(middle.x), self.px(middle.y));
        let [r, g, b] = self.light(x, y).map(|v| (v / RIVET_LIGHT * 255.0).round().clamp(0.0, 255.0) as u8);
        let first = self.rivets.vertices.len() as u32;
        for (u, v) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let pos = self.at(x - half + u * self.rivet, y - half + v * self.rivet);
            self.rivets.vertices.push(Vertex { pos, uv: pos2(u as f32, v as f32), color: Color32::from_rgb(r, g, b) });
        }
        self.rivets.add_triangle(first, first + 1, first + 2);
        self.rivets.add_triangle(first + 1, first + 3, first + 2);
    }

    /// The shadow of a plate laid on the others.
    fn shadow(&mut self, rect: Rect) {
        let cast = |rect: Rect| [self.px(rect.min.x), self.px(rect.min.y), self.px(rect.max.x), self.px(rect.max.y)];
        let (from, to) = (cast(rect.translate(vec2(2.0, 3.0))), cast(rect.translate(vec2(4.0, 6.0)).expand(9.0)));
        self.ring(to, from, Color32::TRANSPARENT, Color32::from_black_alpha(130));
    }

    /// What there is so far, in the order it goes up; what comes after goes on top of it.
    fn up(&mut self, shapes: &mut Vec<Shape>) {
        for mesh in [&mut self.etched, &mut self.flat, &mut self.rivets] {
            let next = Mesh::with_texture(mesh.texture_id);
            let made = std::mem::replace(mesh, next);
            if !made.is_empty() { shapes.push(Shape::mesh(made)); }
        }
    }
}

/// How much lighter than the metal's own tone a casting's lightest places are (`tools/look/wall.py`, `CAST`).
const CASTING: f32 = 2.6;

/// A rivet's head from above, lit as the steelwork is, its shadow beside it.
fn rivet_picture(pixels: usize, ppp: f32) -> ColorImage {
    let radius = RIVETS.2;
    let middle = (pixels / 2) as f32;
    let texels = (0..pixels * pixels).map(|k| {
        let (x, y) = (((k % pixels) as f32 + 0.5 - middle) / ppp, ((k / pixels) as f32 + 0.5 - middle) / ppp);
        let off = (x * x + y * y).sqrt();
        let cover = ((radius - off) * ppp + 0.5).clamp(0.0, 1.0);
        let up = (1.0 - (off / radius).powi(2)).max(0.0).sqrt();
        let facing = ((-0.55 * x - 0.62 * y) / radius + 0.62 * up).clamp(0.0, 1.4);
        let shadow = 0.55 * (-((x - 1.6).powi(2) + (y - 2.0).powi(2)) / 7.0).exp() * (1.0 - cover);
        let tone = (0.45 + 1.15 * facing) * cover * RIVET_LIGHT;
        let [r, g, b] = [40.0, 41.0, 44.0].map(|v: f32| (v * tone).round().min(255.0) as u8);
        let a = ((cover + shadow) * 255.0).round().min(255.0) as u8;
        Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a)
    }).collect();
    ColorImage::new([pixels, pixels], texels)
}

/// Both sides' castings beside each other, the Arm's first.
pub(crate) fn castings() -> &'static image::GrayAlphaImage {
    static SHEET: OnceLock<image::GrayAlphaImage> = OnceLock::new();
    SHEET.get_or_init(|| image::load_from_memory_with_format(CAST, image::ImageFormat::Png).expect("the castings").into_luma_alpha8())
}

/// A sign's casting, `pixels` a side.
fn casting(ctx: &Context, arm: bool, pixels: usize) -> TextureId {
    steel::kept(ctx, if arm { "the Arm's casting" } else { "the Core's casting" }, [pixels; 2], TextureOptions::LINEAR, |[pixels, _]| {
        let sheet = castings();
        let side = sheet.height();
        let mut cell = image::imageops::crop_imm(sheet, if arm { 0 } else { side }, 0, side, side).to_image();
        // (Its light by how much it covers, as it is made smaller.)
        for p in cell.pixels_mut() { p.0[0] = ((u16::from(p.0[0]) * u16::from(p.0[1]) + 127) / 255) as u8; }
        let small = image::imageops::resize(&cell, pixels as u32, pixels as u32, image::imageops::FilterType::Triangle);
        ColorImage::new([pixels, pixels], small.pixels().map(|p| { let v = p.0[0].min(p.0[1]); Color32::from_rgba_premultiplied(v, v, v, p.0[1]) }).collect())
    })
}

/// The casting `sign` is made of, as large as it is seen.
fn cast_for(ctx: &Context, sign: &Sign) -> TextureId {
    casting(ctx, sign.arm, (sign.rect.width() * ctx.pixels_per_point()).round().clamp(16.0, 640.0) as usize)
}

/// A sign's casting in the light there is over `window`.
fn cast_in(window: Rect, sign: &Sign, texture: TextureId) -> Mesh {
    const PARTS: u32 = 6;
    // (The wall's own metal, a little lighter.)
    const METAL: [f32; 3] = [46.5, 48.0, 51.0];
    let strength = sign.strength.clamp(0.0, 1.0);
    let mut mesh = Mesh::with_texture(texture);
    for (row, column) in (0..=PARTS).flat_map(|row| (0..=PARTS).map(move |column| (row, column))) {
        let uv = pos2(column as f32, row as f32) / PARTS as f32;
        let pos = sign.rect.min + sign.rect.size() * uv.to_vec2();
        let lit = light((pos.x - window.min.x) / window.width().max(1.0), (pos.y - window.min.y) / window.height().max(1.0));
        let [r, g, b] = std::array::from_fn(|c| (lit[c] * METAL[c] * CASTING * strength).round().clamp(0.0, 255.0) as u8);
        mesh.vertices.push(Vertex { pos, uv, color: Color32::from_rgba_premultiplied(r, g, b, (255.0 * strength).round() as u8) });
    }
    for (row, column) in (0..PARTS).flat_map(|row| (0..PARTS).map(move |column| (row, column))) {
        let k = row * (PARTS + 1) + column;
        mesh.add_triangle(k, k + 1, k + PARTS + 1);
        mesh.add_triangle(k + 1, k + PARTS + 2, k + PARTS + 1);
    }
    mesh
}

/// What a wall was made of and for: another of any of it, and it is made again.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    window: Rect,
    stands: Stands,
    ppp: f32,
    /// The plates laid on the others.
    laid: Vec<Rect>,
    textures: [TextureId; 2],
}

/// The wall a context has up, and what it was made for; and the signs on it as they were last.
#[derive(Clone)]
struct Kept {
    wall: Arc<(Made, Vec<Shape>)>,
    signs: Arc<(Vec<(Sign, TextureId)>, Vec<Shape>)>,
}

fn place() -> Id { Id::new("ta_ui::hall") }

// ---- A theme's own wall ----------------------------------------------------------------------

thread_local! {
    static PICTURE: std::cell::RefCell<Option<egui::TextureHandle>> = const { std::cell::RefCell::new(None) };
}

/// The picture in the glass of a make's own wall, for as long as it is up (None: the glass alone).
pub fn set_picture(picture: Option<egui::TextureHandle>) { PICTURE.with_borrow_mut(|up| *up = picture); }

/// How much of its light a picture has in the glass, by how far down the wall: less where the page's screens stand.
const IN_THE_GLASS: [(f32, f32); 4] = [(0.0, 0.50), (0.22, 0.62), (0.55, 0.40), (1.0, 0.24)];

/// The picture over `window`, covering it (cut at its sides, or at top and foot), as light in the glass.
fn picture_in(window: Rect, picture: TextureId, size: Vec2) -> Mesh {
    let scale = (window.width() / size.x.max(1.0)).max(window.height() / size.y.max(1.0));
    let of = window.size() / (size * scale).max(Vec2::splat(1e-3));
    let mut mesh = Mesh::with_texture(picture);
    for (k, (down, much)) in IN_THE_GLASS.into_iter().enumerate() {
        let level = (much * 255.0) as u8;
        for side in [0.0f32, 1.0] {
            let uv = pos2(0.5 + (side - 0.5) * of.x, 0.5 + (down - 0.5) * of.y);
            mesh.vertices.push(Vertex { pos: window.lerp_inside(vec2(side, down)), uv, color: Color32::from_rgba_premultiplied(level, level, level, 0) });
        }
        if let Some(at) = (2 * k as u32).checked_sub(2) {
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 1, at + 2, at + 3);
        }
    }
    mesh
}

/// A make's own wall behind a whole `window`, its picture in the glass, and the signs of light on it.
fn of_glass(painter: &Painter, window: Rect, signs: &[Sign]) {
    painter.add(steel::wall(painter.ctx(), window, crate::theme::BG));
    if let Some((picture, size)) = PICTURE.with_borrow(|up| up.as_ref().map(|up| (up.id(), up.size_vec2()))) {
        painter.add(Shape::mesh(picture_in(window, picture, size)));
    }
    for sign in signs.iter().filter(|sign| sign.strength > 0.0) {
        painter.add(steel::sign(painter.ctx(), sign.rect, sign.arm, sign.strength));
    }
}

/// The wall behind a whole `window`, and the signs on it, each over those before it.
pub fn paint(painter: &Painter, window: Rect, stands: &Stands, signs: &[Sign]) {
    if !window.is_positive() || !window.is_finite() { return; }
    if steel::has_a_wall() { return of_glass(painter, window, signs); }
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let tile = steel::wall_texture(ctx);
    let side = ((RIVETS.3 * ppp).round() as i32).max(4);
    let rivet = (steel::kept(ctx, "a wall's rivet", [side as usize; 2], TextureOptions::LINEAR, |[pixels, _]| rivet_picture(pixels, ppp)), side);
    let made = Made { window, stands: stands.clone(), ppp, laid: signs.iter().filter_map(|sign| sign.plate).collect(), textures: [tile.0, rivet.0] };
    // (One that cannot be seen is none.)
    let signs: Vec<(Sign, TextureId)> = signs.iter().filter(|sign| sign.strength > 0.0).map(|sign| (*sign, cast_for(ctx, sign))).collect();
    let up = ctx.data(|d| d.get_temp::<Kept>(place()));
    if let Some(up) = &up && up.wall.0 == made && up.signs.0 == signs {
        painter.extend(up.wall.1.iter().chain(&up.signs.1).cloned());
        return;
    }
    let mut build = Build::new(ctx, window, [tile, rivet]);
    let wall = up.map(|up| up.wall).filter(|wall| wall.0 == made).unwrap_or_else(|| {
        let mut shapes = Vec::new();
        for plate in plates(window.size(), &stands.from(window)) { build.plate(plate, true); }
        build.up(&mut shapes);
        for plate in &made.laid {
            let plate = plate.translate(-window.min.to_vec2());
            build.shadow(plate);
            build.up(&mut shapes);
            build.plate((plate, 0x5C80_6090), false);
            build.up(&mut shapes);
        }
        Arc::new((made, shapes))
    });
    let cast = signs.iter().map(|(sign, texture)| Shape::mesh(cast_in(window, sign, *texture))).collect();
    let up = Kept { wall, signs: Arc::new((signs, cast)) };
    painter.extend(up.wall.1.iter().chain(&up.signs.1).cloned());
    ctx.data_mut(|d| d.insert_temp(place(), up));
}

/// Where the signs are on the wall painted last, by [`paint`]: for tests of what hangs beside them.
pub fn signs_up(ctx: &egui::Context) -> Vec<Rect> {
    ctx.data(|d| d.get_temp::<Kept>(place())).map_or_else(Vec::new, |up| up.signs.0.iter().map(|(sign, _)| sign.rect).collect())
}

/// A `sign` alone, in the light there is on the wall behind `window`: one that comes and goes with a page of its own.
pub fn sign(painter: &Painter, window: Rect, sign: &Sign) {
    if !window.is_positive() || sign.strength <= 0.0 { return; }
    if steel::has_a_wall() {
        painter.add(steel::sign(painter.ctx(), sign.rect, sign.arm, sign.strength));
        return;
    }
    let texture = cast_for(painter.ctx(), sign);
    painter.add(Shape::mesh(cast_in(window, sign, texture)));
}

/// The wall once more over what is in `band`, `upper` of it (0 to 1) along the band's top and `lower` along its foot:
/// what goes on past there goes into the wall. Nothing where no wall is up.
pub fn veil(painter: &Painter, band: Rect, upper: f32, lower: f32) {
    if let Some(glass) = steel::veil_of_the_wall(painter.ctx(), band, [upper, lower]) {
        if band.is_positive() { painter.add(glass); }
        return;
    }
    let Some(kept) = painter.ctx().data(|d| d.get_temp::<Kept>(place())) else { return };
    if !band.is_positive() { return; }
    let much = |y: f32| upper + (lower - upper) * ((y - band.min.y) / band.height()).clamp(0.0, 1.0);
    let mixed = |a: &Vertex, b: &Vertex, t: f32| Vertex { pos: a.pos + (b.pos - a.pos) * t, uv: a.uv + (b.uv - a.uv) * t, color: a.color.lerp_to_gamma(b.color, t) };
    // (What of a face is on one side of a line across: `under` below it, else over it.)
    let cut = |face: &[Vertex], y: f32, under: bool| -> Vec<Vertex> {
        let inside = |v: &Vertex| if under { v.pos.y >= y } else { v.pos.y <= y };
        let mut left = Vec::with_capacity(face.len() + 1);
        for (k, a) in face.iter().enumerate() {
            let b = &face[(k + 1) % face.len()];
            if inside(a) { left.push(*a); }
            if inside(a) != inside(b) { left.push(mixed(a, b, (y - a.pos.y) / (b.pos.y - a.pos.y))); }
        }
        left
    };
    for shape in kept.wall.1.iter().chain(&kept.signs.1) {
        let Shape::Mesh(mesh) = shape else { continue };
        let mut over = Mesh::with_texture(mesh.texture_id);
        for corners in mesh.indices.chunks_exact(3) {
            let face = [0, 1, 2].map(|k| mesh.vertices[corners[k] as usize]);
            let (low, high) = face.iter().fold((face[0].pos, face[0].pos), |(low, high), v| (low.min(v.pos), high.max(v.pos)));
            if high.y <= band.min.y || low.y >= band.max.y || high.x <= band.min.x || low.x >= band.max.x { continue; }
            let face = if low.y < band.min.y { cut(&face, band.min.y, true) } else { face.to_vec() };
            let face = if high.y > band.max.y { cut(&face, band.max.y, false) } else { face };
            let first = over.vertices.len() as u32;
            over.vertices.extend(face.iter().map(|v| Vertex { color: v.color.gamma_multiply(much(v.pos.y)), ..*v }));
            for k in 2..face.len() as u32 { over.add_triangle(first, first + k - 1, first + k); }
        }
        if !over.is_empty() { painter.with_clip_rect(painter.clip_rect().intersect(band)).add(Shape::mesh(over)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [Vec2; 5] = [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1600.0, 900.0), vec2(1717.0, 933.0), vec2(3840.0, 2160.0)];

    /// What a window of this size has on it: a column of buttons, a page, a logo that reaches out of the column, and a
    /// line over a button at its foot.
    fn stands(size: Vec2) -> Stands {
        Stands {
            column: Some(250.0),
            words: vec![
                Rect::from_min_max(pos2(300.0, 82.0), pos2(size.x, size.y - 60.0)),
                Rect::from_min_max(pos2(90.0, 14.0), pos2(290.0, 96.0)),
                Rect::from_min_max(pos2(20.0, size.y - 92.0), pos2(240.0, size.y - 20.0)),
            ],
        }
    }

    /// A frame of a window with this in it, at so many pixels a point.
    fn frame(ctx: &Context, size: Vec2, ppp: f32, add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), max_texture_side: Some(8192), ..Default::default() };
        input.viewports.get_mut(&egui::ViewportId::ROOT).expect("a window").native_pixels_per_point = Some(ppp);
        let mut output = ctx.run_ui(input, add);
        output.textures_delta.clear();
        output
    }

    fn up(ctx: &Context) -> Kept { ctx.data(|d| d.get_temp::<Kept>(place())).expect("a wall") }

    #[test]
    fn plates_cover_the_window_once() {
        for size in WINDOWS {
            for stands in [Stands::default(), stands(size)] {
                let plates = plates(size, &stands);
                for (k, (x, y)) in (0..41).flat_map(|x| (0..41).map(move |y| (x, y))).enumerate() {
                    let at = pos2(size.x * (x as f32 + 0.37) / 41.0, size.y * (y as f32 + 0.61) / 41.0);
                    let over = plates.iter().filter(|(rect, _)| at.x >= rect.min.x && at.x < rect.max.x && at.y >= rect.min.y && at.y < rect.max.y).count();
                    assert_eq!(over, 1, "{size:?}, place {k} at {at:?}");
                }
                assert!(plates.iter().all(|(rect, _)| rect.width() >= UNIT && rect.height() >= UNIT), "{size:?}: {plates:?}");
            }
        }
    }

    #[test]
    fn a_larger_window_has_the_same_plates_and_more() {
        let small = plates(WINDOWS[0], &Stands::default());
        let large = plates(WINDOWS[4], &Stands::default());
        assert!(small.iter().all(|plate| large.contains(plate)) && large.len() > 2 * small.len());
    }

    #[test]
    fn no_plate_ends_across_words() {
        for size in WINDOWS {
            // (Wherever the window is on the display.)
            let (stands, window) = (stands(size), Rect::from_min_size(Pos2::ZERO, size));
            let moved = |by: Vec2| Stands { column: stands.column.map(|x| x + by.x), words: stands.words.iter().map(|words| words.translate(by)).collect() };
            for by in [Vec2::ZERO, vec2(-1920.0, 130.0)] {
                let (stands, window) = (moved(by), window.translate(by));
                assert!(!stands.words.iter().any(|&words| stands.ends_across(window, words)), "{size:?}: {:?}", plates(size, &stands));
                // (Without them some do: else this would say nothing.)
                assert!(stands.words.iter().any(|&words| Stands::default().ends_across(window, words)));
            }
            assert_eq!(plates(size, &stands)[0].0.max.x, 250.0);
        }
    }

    #[test]
    fn a_wall_is_made_once_and_stands_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let size = vec2(1120.0, 720.0);
            let sign = Sign { rect: Rect::from_min_size(pos2(60.0, 500.0), Vec2::splat(140.0)), arm: true, strength: 1.0, plate: Some(Rect::from_min_size(pos2(50.0, 490.0), Vec2::splat(160.0))) };
            let show = |size: Vec2, signs: &[Sign]| {
                frame(&ctx, size, ppp, |ui| paint(ui.painter(), Rect::from_min_size(Pos2::ZERO, size), &stands(size), signs));
                up(&ctx)
            };
            let first = show(size, &[sign]);
            let again = show(size, &[sign]);
            assert!(Arc::ptr_eq(&first.wall, &again.wall) && Arc::ptr_eq(&first.signs, &again.signs), "made again for nothing");
            // (A sign that comes and goes leaves the wall as it is.)
            let fainter = show(size, &[Sign { strength: 0.5, ..sign }]);
            assert!(Arc::ptr_eq(&first.wall, &fainter.wall) && !Arc::ptr_eq(&first.signs, &fainter.signs));
            assert!(show(size, &[Sign { strength: 0.0, ..sign }]).signs.1.is_empty());
            assert!(!Arc::ptr_eq(&first.wall, &show(size, &[]).wall), "a plate less, and the same wall");
            assert!(!Arc::ptr_eq(&first.wall, &show(size + vec2(8.0, 0.0), &[sign]).wall), "a wider window, and the same wall");
            // (The plates, what lies on them and the rivets; the plate laid on them.)
            let meshes: Vec<&Mesh> = first.wall.1.iter().map(|shape| match shape { Shape::Mesh(mesh) => &**mesh, _ => panic!("a wall is meshes alone") }).collect();
            assert_eq!(meshes.len(), 3 + 1 + 2);
            for mesh in &meshes {
                let off = mesh.vertices.iter().map(|v| (v.pos.to_vec2() * ppp - (v.pos.to_vec2() * ppp).round()).abs().max_elem()).fold(0.0, f32::max);
                assert!(mesh.is_valid() && off < 0.01, "{ppp} pixels a point: {off} off");
            }
            // Its light is bright enough nowhere to be cut, and dark nowhere.
            let etched = meshes[0].vertices.iter().map(|v| v.color.r().max(v.color.g()).max(v.color.b()));
            let (least, most) = etched.fold((255, 0), |(least, most), v| (v.min(least), v.max(most)));
            assert!(least > 50 && most < 255, "{least} to {most}");
        }
    }

    /// Where the steelwork is a theme's make with a wall of its own, that stands here in place of the plates: its glass, a picture as
    /// light in it (covering the window, cut at its sides or at top and foot, its shape kept), and the signs of light; what
    /// goes on past an edge goes into the glass.
    #[test]
    fn a_makes_own_wall_stands_in_the_halls_place() {
        let _up = steel::tests::Up::new(&steel::tests::made_up("wall #203040 #04080c #5078a0 24"));
        let ctx = Context::default();
        crate::theme::install(&ctx);
        for size in WINDOWS {
            let window = Rect::from_min_size(Pos2::ZERO, size);
            let band = Rect::from_min_max(pos2(260.0, size.y - 110.0), pos2(size.x - 20.0, size.y - 70.0));
            let shown = |picture: Option<[usize; 2]>, strength: f32| {
                set_picture(picture.map(|size| ctx.load_texture("test", egui::ColorImage::filled(size, Color32::WHITE), Default::default())));
                let at = Sign { rect: Rect::from_min_size(pos2(60.0, 300.0), Vec2::splat(140.0)), arm: false, strength, plate: None };
                let output = frame(&ctx, size, 1.0, |ui| {
                    paint(ui.painter(), window, &stands(size), &[at]);
                    veil(ui.painter(), band, 0.0, 1.0);
                });
                assert!(ctx.data(|d| d.get_temp::<Kept>(place())).is_none(), "no plates are made");
                output.shapes.into_iter().map(|shape| shape.shape).collect::<Vec<_>>()
            };
            assert_eq!((shown(None, 0.0).len(), shown(None, 0.4).len(), shown(Some([64, 36]), 0.4).len()), (2, 3, 4), "glass, picture, sign, veil");
            for of in [[64, 36], [40, 90], [90, 40]] {
                let shapes = shown(Some(of), 0.0);
                let [Shape::Mesh(glass), Shape::Mesh(picture), Shape::Mesh(over)] = &shapes[..] else { panic!("{shapes:?}") };
                assert!(glass.calc_bounds().contains_rect(window) && steel::made_for(glass).is_some(), "known for steelwork: what is in a make's own colours stays so");
                assert!(picture.is_valid() && picture.calc_bounds() == window && picture.vertices.iter().all(|v| v.color.a() == 0 && v.color.r() > 0), "light in the glass");
                let seen = picture.vertices.iter().fold(Rect::NOTHING, |all, v| all.union(Rect::from_pos(v.uv)));
                let across = seen.size() * vec2(of[0] as f32, of[1] as f32) / size;
                assert!((across.x - across.y).abs() < across.x * 1e-3, "{of:?} in {size:?}: its shape is kept");
                assert!(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)).expand(1e-4).contains_rect(seen) && seen.size().max_elem() > 0.999 && (seen.center() - pos2(0.5, 0.5)).length() < 1e-4, "and it covers the window: {seen:?}");
                assert!(over.calc_bounds() == band && over.vertices[2..].iter().all(|v| (v.color.a() == 0) == (v.pos.y < band.min.y + 0.5)), "a page goes into it along its foot");
            }
        }
        set_picture(None);
    }

    #[test]
    fn what_goes_on_past_an_edge_goes_into_the_wall() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let size = vec2(1120.0, 720.0);
        let band = Rect::from_min_max(pos2(260.0, 610.0), pos2(1100.0, 650.0));
        let output = frame(&ctx, size, 1.0, |ui| {
            veil(ui.painter(), band, 0.0, 1.0);
            assert!(ctx.data(|d| d.get_temp::<Kept>(place())).is_none());
            paint(ui.painter(), Rect::from_min_size(Pos2::ZERO, size), &Stands::default(), &[]);
            ui.painter().rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::splat(3.0)), 0.0, Color32::RED);
            veil(ui.painter(), band, 0.0, 1.0);
        });
        let after = 1 + output.shapes.iter().position(|shape| matches!(&shape.shape, Shape::Rect(rect) if rect.fill == Color32::RED)).expect("the mark between");
        let over: Vec<_> = output.shapes[after..].iter().map(|shape| match &shape.shape { Shape::Mesh(mesh) => (shape.clip_rect, mesh.clone()), other => panic!("{other:?}") }).collect();
        assert!(!over.is_empty());
        for (clip, mesh) in &over {
            assert!(mesh.is_valid() && band.contains_rect(*clip));
            for v in &mesh.vertices {
                assert!(v.pos.y >= band.min.y - 0.01 && v.pos.y <= band.max.y + 0.01, "{:?}", v.pos);
                if v.pos.y <= band.min.y + 0.01 { assert_eq!(v.color.a(), 0); }
            }
        }
        // (The plates themselves cover it whole along its foot.)
        assert!(over[0].1.vertices.iter().filter(|v| v.pos.y >= band.max.y - 0.01).all(|v| v.color.a() == 255));
    }
}
