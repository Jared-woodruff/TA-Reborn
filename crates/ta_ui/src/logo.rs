//! TA Reborn's logo: TOTAL ANNIHILATION small over REBORN, in letters of its own cut from armour plate, the last of
//! them still coming out of the nanolathe. Drawn and rendered by `tools/branding/logo.py` and `render.py`: no part of
//! it is the original game's.
//!
//! [`flat`] is its cut for a header and other small places; [`great`] the whole of it, on the plate that was blown apart,
//! as far as it is built. Both are made for each display at its own pixels.
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::epaint::{Vertex, WHITE_UV};
use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions, Vec2, lerp, pos2, vec2};

use crate::motion::{clamp01, smooth};
use crate::steel;

const COLOURS: &[u8] = include_bytes!("../logo/lockup.jpg");
const COVER: &[u8] = include_bytes!("../logo/lockup_cover.png");

/// The flat cut as it is drawn, in points: its letters, and the room round them for their shadow.
const LETTERS: Vec2 = Vec2::new(246.0, 98.0);
const ROUND: f32 = 6.0;

/// How high the flat cut stands, `width` across.
pub fn flat_height(width: f32) -> f32 { width * LETTERS.y / LETTERS.x }

/// The flat cut with its letters' upper left at `at`, `width` across, in `tint` (white: as it is).
pub fn flat(painter: &Painter, at: Pos2, width: f32, tint: Color32) {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let whole = (LETTERS + Vec2::splat(2.0 * ROUND)) * (width / LETTERS.x);
    let pixels = [(whole.x * ppp).round().max(1.0) as usize, (whole.y * ppp).round().max(1.0) as usize];
    let texture = steel::kept(ctx, "the logo's flat cut", pixels, TextureOptions::LINEAR, |[w, h]| made(COLOURS, COVER, w, h));
    // (On whole pixels, one to one.)
    let snap = |v: f32| (v * ppp).round() / ppp;
    let corner = at - Vec2::splat(ROUND * width / LETTERS.x);
    let rect = Rect::from_min_size(pos2(snap(corner.x), snap(corner.y)), vec2(pixels[0] as f32, pixels[1] as f32) / ppp);
    painter.image(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
}

/// A picture of ours at `w` by `h`: its `colours` a JPEG over black, what it hides of what is behind it (`cover`) a PNG.
pub(crate) fn made(colours: &[u8], cover: &[u8], w: usize, h: usize) -> ColorImage {
    let colours = image::load_from_memory_with_format(colours, image::ImageFormat::Jpeg).expect("the logo's colours").into_rgb8();
    let cover = image::load_from_memory_with_format(cover, image::ImageFormat::Png).expect("the logo's cover").into_luma8();
    let whole = image::RgbaImage::from_fn(colours.width(), colours.height(), |x, y| {
        let ([r, g, b], [a]) = (colours.get_pixel(x, y).0, cover.get_pixel(x, y).0);
        image::Rgba([r.min(a), g.min(a), b.min(a), a])
    });
    let small = image::imageops::resize(&whole, w as u32, h as u32, image::imageops::FilterType::Triangle);
    ColorImage::new([w, h], small.pixels().map(|p| Color32::from_rgba_premultiplied(p.0[0].min(p.0[3]), p.0[1].min(p.0[3]), p.0[2].min(p.0[3]), p.0[3])).collect())
}

/// Makes the flat cut ahead of the first frame that draws it, `width` across.
pub fn ready(ctx: &Context, width: f32) {
    flat(&Painter::new(ctx.clone(), egui::LayerId::background(), Rect::NOTHING), Pos2::ZERO, width, Color32::TRANSPARENT);
}

// ---- The great one ---------------------------------------------------------------------------

/// The logo as it stands, its colours over black and what it hides of what is behind it; and the same before any of it
/// is built, all of it the nanolathe's lattice: how bright that is.
const REBUILT: &[u8] = include_bytes!("../logo/rebuilt.jpg");
const REBUILT_COVER: &[u8] = include_bytes!("../logo/rebuilt_cover.png");
const BEGUN: &[u8] = include_bytes!("../logo/begun.jpg");

/// The page it was rendered on (points of its own, `tools/branding/render.py`): how much of it the pictures show
/// (`logo.py pack` says it), and where its plate is there.
const SHOWN: Rect = Rect { min: pos2(179.5, 116.0), max: pos2(1536.5, 782.0) };
const PLATE: Rect = Rect { min: pos2(182.0, 121.0), max: pos2(1418.0, 779.0) };
/// The line its last letter is being built along: a place on it, and which way there is none of it yet.
const LAST: Pos2 = pos2(1262.0, 470.0);
const ONWARD: Vec2 = vec2(0.860_1, -0.510_1);
/// Where the line sets out from, before the plate's first corner, and by when it has got to its last letter: what is left
/// of the plate beyond that comes then.
const SETS_OUT: f32 = -1103.0;
const LAID: f32 = 0.92;

/// How far past the plate's edges the light of the line it is built along runs out.
const RUNS_OUT: Vec2 = vec2(16.0, 30.0);

/// The nanolathe's green, and what it has just laid down.
const NANO: [f32; 3] = [70.0, 255.0, 88.0];
const HOT: [f32; 3] = [216.0, 255.0, 206.0];

/// How far the great logo is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Built {
    /// From none of it (0) to as much as there ever is (1: its last letter is never done).
    pub share: f32,
    /// The clock (seconds) for the sparks and the light on it; without one they are still.
    pub time: Option<f32>,
}

impl Built {
    /// As it stands.
    pub const STANDS: Built = Built { share: 1.0, time: None };
}

/// How high the great logo's plate is, `width` across.
pub fn plate_height(width: f32) -> f32 { width * PLATE.height() / PLATE.width() }

/// The great logo with its plate at `plate` ([`plate_height`]), as far as it is `built`, in `tint` (white: as it is).
/// False as long as its pictures are still being made: that is done off the interface's thread.
pub fn great(painter: &Painter, plate: Rect, built: Built, tint: Color32) -> bool { great_for(painter, plate, plate.width(), built, tint) }

/// [`great`] with the pictures of a plate `made_for` points across: on its way from one place to another it is drawn at
/// every size between them, and none of its pictures are made anew.
pub fn great_for(painter: &Painter, plate: Rect, made_for: f32, built: Built, tint: Color32) -> bool {
    let Some([rebuilt, begun]) = pictures(painter.ctx(), pixels(made_for * painter.pixels_per_point())) else { return false };
    let page = Page::of(painter, plate);
    let bright = |colour: [f32; 3], much: f32| {
        let [r, g, b] = colour.map(|v| (v * much * f32::from(tint.a()) / 255.0).clamp(0.0, 255.0) as u8);
        Color32::from_rgba_premultiplied(r, g, b, 0)
    };
    let mesh = |texture: Option<TextureId>, parts: &[(Rect, [f32; 2], [Color32; 2])]| {
        let mut mesh = Mesh::with_texture(texture.unwrap_or_default());
        for &(of, between, colours) in parts { page.band(&mut mesh, of, between, colours, texture.is_some()); }
        if !mesh.is_empty() { painter.add(Shape::mesh(mesh)); }
    };
    const ALL: [f32; 2] = [f32::NEG_INFINITY, f32::INFINITY];
    if built.share >= 1.0 {
        mesh(Some(rebuilt), &[(SHOWN, ALL, [tint; 2])]);
        if let Some(time) = built.time {
            // (The light of what is being built comes and goes, and it throws a spark now and then.)
            let glow = 0.16 + 0.08 * (time * 1.7).sin() + 0.05 * (time * 4.3 + 1.0).sin();
            mesh(Some(rebuilt), &[(SHOWN, [0.0, 330.0], [bright(NANO, glow), bright(NANO, 0.3 * glow)])]);
            page.sparks(painter, 0.0, Rect::from_min_max(pos2(1080.0, 200.0), pos2(1400.0, 640.0)), 16, time * 0.42, &bright);
        }
        return true;
    }
    let front = lerp(SETS_OUT..=0.0, clamp01(built.share / LAID));
    let rest = smooth(clamp01((built.share - LAID) / (1.0 - LAID)));
    // What is still to come, a pulse of light running on through it.
    let run = built.time.map_or(f32::INFINITY, |time| lerp(front - 60.0..=1300.0, (time * 0.55).fract()));
    mesh(Some(begun), &[(SHOWN, [front, f32::INFINITY], [tint.gamma_multiply(1.0 - rest); 2])]);
    let pulse = bright(NANO, 0.34 * (1.0 - rest));
    mesh(Some(begun), &[(SHOWN, [front.max(run - 210.0), run], [Color32::TRANSPARENT, pulse]), (SHOWN, [front.max(run), run + 26.0], [pulse, Color32::TRANSPARENT])]);
    // What is there: hot where it was laid last, and cooling.
    mesh(Some(rebuilt), &[(SHOWN, [f32::NEG_INFINITY, front], [tint; 2]), (SHOWN, [front, f32::INFINITY], [tint.gamma_multiply(rest); 2])]);
    let heat = 1.0 - rest;
    if heat > 0.0 && built.share > 0.0 {
        mesh(Some(rebuilt), &[(SHOWN, [front - 210.0, front], [Color32::TRANSPARENT, bright([150.0, 255.0, 150.0], 0.95 * heat)])]);
        // The line's own light: over the plate, and past its edges as far as it takes to run out.
        let light = [(90.0, bright(NANO, 0.24 * heat)), (16.0, bright(NANO, 0.55 * heat)), (3.4, bright(HOT, heat))]
            .map(|(wide, colour)| [([front - wide, front], [Color32::TRANSPARENT, colour]), ([front, front + wide], [colour, Color32::TRANSPARENT])]);
        let around = PLATE.expand2(RUNS_OUT);
        let (columns, rows) = ([around.min.x, PLATE.min.x, PLATE.max.x, around.max.x], [around.min.y, PLATE.min.y, PLATE.max.y, around.max.y]);
        let parts: Vec<_> = columns.windows(2).flat_map(|x| rows.windows(2).map(move |y| Rect::from_min_max(pos2(x[0], y[0]), pos2(x[1], y[1]))))
            .flat_map(|of| light.iter().flatten().map(move |&(between, colours)| (of, between, colours))).collect();
        mesh(None, &parts);
        if let Some(time) = built.time { page.sparks(painter, front, PLATE, 64, time, &|colour, much| bright(colour, much * heat)); }
    }
    true
}

/// Light on the great logo with its plate at `plate`, from over `at` and gone at `reach`: as much `colour` as its metal
/// shows there is added to it. (With the pictures of a plate `made_for` points across: [`great_for`].)
pub fn light_on_for(painter: &Painter, plate: Rect, made_for: f32, at: Pos2, reach: f32, colour: Color32) {
    const RINGS: u32 = 10;
    const ACROSS: u32 = 40;
    if colour == Color32::TRANSPARENT || reach <= 0.0 { return; }
    let Some([rebuilt, _]) = pictures(painter.ctx(), pixels(made_for * painter.pixels_per_point())) else { return };
    let page = Page::of(painter, plate);
    let mut mesh = Mesh::with_texture(rebuilt);
    let mut vertex = |pos: Pos2, share: f32| mesh.vertices.push(Vertex { pos, uv: ((pos - page.at.min) / page.at.size()).to_pos2(), color: colour.gamma_multiply(share) });
    vertex(at, 1.0);
    for ring in 1..=RINGS {
        let far = ring as f32 / RINGS as f32;
        for k in 0..ACROSS { vertex(at + Vec2::angled(k as f32 / ACROSS as f32 * std::f32::consts::TAU) * reach * far, (1.0 - far * far).powi(2)); }
    }
    let of = |ring: u32, k: u32| 1 + (ring - 1) * ACROSS + k % ACROSS;
    for k in 0..ACROSS {
        mesh.add_triangle(0, of(1, k), of(1, k + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(of(ring, k), of(ring, k + 1), of(ring + 1, k));
            mesh.add_triangle(of(ring, k + 1), of(ring + 1, k + 1), of(ring + 1, k));
        }
    }
    painter.with_clip_rect(painter.clip_rect().intersect(page.at)).add(Shape::mesh(mesh));
}

/// Where the line it is being built along crosses the middle of its plate with this `share` of it built: a part of its
/// width, from its left.
pub fn front(share: f32) -> f32 {
    let beyond = lerp(SETS_OUT..=0.0, clamp01(share / LAID));
    let across = LAST.x + (beyond - (PLATE.center().y - LAST.y) * ONWARD.y) / ONWARD.x;
    (across - PLATE.min.x) / PLATE.width()
}

/// Where a season's hat stands out over it, its plate at `plate`.
pub(crate) fn hat(plate: Rect) -> Rect {
    let k = plate.width() / PLATE.width();
    Rect::from_min_max(plate.min + (pos2(236.0, 62.0) - PLATE.min) * k, plate.min + (pos2(356.0, 160.0) - PLATE.min) * k)
}

/// Where `of` the page it was rendered on is with its plate at `plate`, to lie on its pictures.
pub(crate) fn on_the_page(painter: &Painter, plate: Rect, of: Rect) -> Rect {
    let page = Page::of(painter, plate);
    Rect::from_min_max(page.place(of.min), page.place(of.max))
}

/// Makes the great logo's pictures ahead of the first frame that draws it, its plate `width` across: true once there are
/// some to draw it with.
pub fn great_ready(ctx: &Context, width: f32) -> bool { pictures(ctx, pixels(width * ctx.pixels_per_point())).is_some() }

/// `ctx` keeps what the great logo's pictures are made of, for another context to have them from it ([`borrow`]).
pub fn lend(ctx: &Context) { held(&kept(ctx)).lends = true; }

/// The great logo's pictures as `from` has them ([`lend`]), for `to` to draw it with from its next frame on: none are made
/// again for it, and it is not away for a moment.
pub fn borrow(from: &Context, to: &Context) {
    let lent = held(&kept(from)).lent.clone();
    if let Some((size, pictures)) = lent {
        let made = (size, textures(to, pictures.map(egui::ImageData::Color)));
        held(&kept(to)).made = Some(made);
    }
}

/// Whether the great logo's pictures are made (for captures).
pub fn idle(ctx: &Context) -> bool { held(&kept(ctx)).coming.is_none() }

/// Whether any of the great logo that stands is among `shapes`, and any of what is still to come of it.
#[cfg(test)]
pub(crate) fn drawn(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) -> [bool; 2] {
    let kept = kept(ctx);
    let Some(ids) = held(&kept).made.as_ref().map(|(_, [rebuilt, begun])| [rebuilt.id(), begun.id()]) else { return [false; 2] };
    ids.map(|id| shapes.iter().any(|clipped| matches!(&clipped.shape, Shape::Mesh(mesh) if mesh.texture_id == id && mesh.vertices.iter().any(|v| v.color.a() > 0))))
}

/// Where the great logo's plate is among `shapes`, by where its pictures are.
#[cfg(test)]
pub(crate) fn plate_among(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) -> Option<Rect> {
    let kept = kept(ctx);
    let ids = held(&kept).made.as_ref().map(|(_, [rebuilt, begun])| [rebuilt.id(), begun.id()])?;
    let seen = shapes.iter().filter_map(|clipped| if let Shape::Mesh(mesh) = &clipped.shape && ids.contains(&mesh.texture_id) { Some(mesh.calc_bounds()) } else { None }).reduce(Rect::union)?;
    let k = seen.width() / SHOWN.width();
    Some(Rect::from_min_size(seen.min + (PLATE.min - SHOWN.min) * k, PLATE.size() * k))
}

/// Where the page it was rendered on is on the window: its pictures at `at`, `k` points of the window for one of its own.
struct Page { at: Rect, k: f32 }

impl Page {
    /// The page with the plate at `plate`, its pictures on the display's own pixels.
    fn of(painter: &Painter, plate: Rect) -> Page {
        let (k, ppp) = (plate.width() / PLATE.width(), painter.pixels_per_point());
        let corner = plate.min + (SHOWN.min - PLATE.min) * k;
        Page { at: Rect::from_min_size(pos2((corner.x * ppp).round() / ppp, (corner.y * ppp).round() / ppp), SHOWN.size() * k), k }
    }

    fn place(&self, p: Pos2) -> Pos2 { self.at.min + (p - SHOWN.min) * self.k }

    /// Adds as much of `of` as lies between two lines across it (how far beyond [`LAST`]'s they are), its colour going
    /// from one line's to the other's: a picture's part, or that plain, running out past the plate's edges.
    fn band(&self, mesh: &mut Mesh, of: Rect, [from, to]: [f32; 2], colours: [Color32; 2], textured: bool) {
        if from >= to || colours == [Color32::TRANSPARENT; 2] { return; }
        let beyond = |p: Pos2| (p - LAST).dot(ONWARD);
        let mut part = vec![of.left_top(), of.right_top(), of.right_bottom(), of.left_bottom()];
        if from.is_finite() { part = cut(&part, |p| beyond(p) - from); }
        if to.is_finite() { part = cut(&part, |p| to - beyond(p)); }
        if part.len() < 3 { return; }
        let first = mesh.vertices.len() as u32;
        for p in &part {
            let share = if from.is_finite() && to.is_finite() { clamp01((beyond(*p) - from) / (to - from)) } else { 0.0 };
            let colour = colours[0].lerp_to_gamma(colours[1], share);
            let (uv, color) = if textured {
                (((*p - SHOWN.min) / SHOWN.size()).to_pos2(), colour)
            } else {
                let past = (*p - PLATE.clamp(*p)).abs() / RUNS_OUT;
                (WHITE_UV, colour.gamma_multiply(clamp01(1.0 - past.x) * clamp01(1.0 - past.y)))
            };
            mesh.vertices.push(Vertex { pos: self.place(*p), uv, color });
        }
        for k in 2..part.len() as u32 { mesh.add_triangle(first, first + k - 1, first + k); }
    }

    /// What flies off the line `beyond` [`LAST`]'s, along as much of it as is in `of`.
    fn sparks(&self, painter: &Painter, beyond: f32, of: Rect, count: u32, time: f32, bright: &dyn Fn([f32; 3], f32) -> Color32) {
        // (Along the line from its middle: where it comes into `of`, and leaves it.)
        let (middle, along) = (LAST + ONWARD * beyond, ONWARD.rot90());
        let reach = |lo: f32, hi: f32, at: f32, goes: f32| { let (a, b) = ((lo - at) / goes, (hi - at) / goes); (a.min(b), a.max(b)) };
        let ((a, b), (c, d)) = (reach(of.min.x, of.max.x, middle.x, along.x), reach(of.min.y, of.max.y, middle.y, along.y));
        let (first, last) = (a.max(c), b.min(d));
        if first >= last { return; }
        let mut mesh = Mesh::default();
        for k in 0..count {
            let own = |which: u32| crate::loading::hash(k * 8 + which);
            let turn = time * (0.9 + 0.8 * own(0)) + own(1);
            let (life, round) = (turn.fract(), turn.floor() as u32);
            let own = |which: u32| crate::loading::hash((k + round.wrapping_mul(count)) * 8 + which);
            // (Thrown on and up for the most part, and falling.)
            let goes = ONWARD * (40.0 + 230.0 * own(3) * own(3)) + vec2((own(4) - 0.5) * 70.0, -20.0 - 90.0 * own(5));
            let at = middle + along * lerp(first..=last, own(2)) + goes * life + vec2(0.0, 150.0) * life * life;
            let half = (1.0 + 2.6 * own(6)) * (1.0 - 0.5 * life) * self.k;
            let colour = bright(if own(7) < 0.5 { HOT } else { [130.0, 255.0, 130.0] }, (1.0 - life).powf(1.4));
            let half = half.max(0.55);
            mesh.add_colored_rect(Rect::from_center_size(self.place(at), Vec2::splat(2.0 * half)), colour);
        }
        painter.add(Shape::mesh(mesh));
    }
}

/// What of a convex shape is where `inside` is not under 0, straight between its corners.
fn cut(shape: &[Pos2], inside: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut left = Vec::with_capacity(shape.len() + 1);
    for (k, &p) in shape.iter().enumerate() {
        let q = shape[(k + 1) % shape.len()];
        let (a, b) = (inside(p), inside(q));
        if a >= 0.0 { left.push(p); }
        if (a >= 0.0) != (b >= 0.0) { left.push(p + (q - p) * (a / (a - b))); }
    }
    left
}

/// How large the pictures are for a plate so many pixels across: never larger than twice what was rendered.
fn pixels(plate: f32) -> [usize; 2] {
    let k = (plate / PLATE.width()).clamp(0.05, 3.0);
    [(SHOWN.width() * k).round().max(1.0) as usize, (SHOWN.height() * k).round().max(1.0) as usize]
}

/// The great logo's pictures a context has, and those being made for another size; and, where it lends them ([`lend`]),
/// what they are made of.
#[derive(Default)]
struct Kept {
    made: Option<([usize; 2], [TextureHandle; 2])>,
    coming: Option<Receiver<([usize; 2], [ColorImage; 2])>>,
    lends: bool,
    lent: Option<([usize; 2], [Arc<ColorImage>; 2])>,
}

fn textures(ctx: &Context, [rebuilt, begun]: [egui::ImageData; 2]) -> [TextureHandle; 2] {
    [ctx.load_texture("the logo", rebuilt, TextureOptions::LINEAR), ctx.load_texture("the logo begun", begun, TextureOptions::LINEAR)]
}

fn kept(ctx: &Context) -> Arc<Mutex<Kept>> { ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Kept>>>(Id::new("ta_ui::logo")).clone()) }

fn held(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> { kept.lock().unwrap_or_else(PoisonError::into_inner) }

fn pictures(ctx: &Context, size: [usize; 2]) -> Option<[TextureId; 2]> {
    let place = kept(ctx);
    let come = {
        let mut kept = held(&place);
        let come = kept.coming.as_ref().and_then(|rx| rx.try_recv().ok());
        if come.is_some() { kept.coming = None; }
        come
    };
    // (egui is locked while a texture is made: not with ours held.)
    let new = come.map(|(size, images)| {
        let images = images.map(Arc::new);
        (size, textures(ctx, images.clone().map(egui::ImageData::Color)), images)
    });
    let mut kept = held(&place);
    if let Some((size, textures, images)) = new {
        kept.made = Some((size, textures));
        kept.lent = kept.lends.then_some((size, images));
    }
    if kept.coming.is_none() && kept.made.as_ref().is_none_or(|(of, _)| *of != size) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let making = std::thread::Builder::new().name("logo".into()).spawn(move || {
            let _ = tx.send((size, [resized(&rebuilt(), size), lattice(size)]));
            ctx.request_repaint();
        });
        match making {
            Ok(_) => kept.coming = Some(rx),
            Err(error) => log::warn!("the logo's pictures: {error}"),
        }
    }
    kept.made.as_ref().map(|(_, [rebuilt, begun])| [rebuilt.id(), begun.id()])
}

/// A picture as it was packed, a byte a pixel for each of `N`.
struct Packed<const N: usize> { wide: usize, high: usize, texels: Vec<[u8; N]> }

fn rebuilt() -> Packed<4> {
    let colours = image::load_from_memory_with_format(REBUILT, image::ImageFormat::Jpeg).expect("the logo's colours").into_rgb8();
    let cover = image::load_from_memory_with_format(REBUILT_COVER, image::ImageFormat::Png).expect("the logo's cover").into_luma8();
    assert_eq!(colours.dimensions(), cover.dimensions());
    let texels = colours.pixels().zip(cover.pixels()).map(|(c, a)| [c.0[0].min(a.0[0]), c.0[1].min(a.0[0]), c.0[2].min(a.0[0]), a.0[0]]).collect();
    Packed { wide: colours.width() as usize, high: colours.height() as usize, texels }
}

/// The lattice at a size: its light gone from green to nearly white where it is brightest, hiding as much as it shines.
fn lattice(size: [usize; 2]) -> ColorImage {
    let light = image::load_from_memory_with_format(BEGUN, image::ImageFormat::Jpeg).expect("the logo's lattice").into_luma8();
    let packed = Packed { wide: light.width() as usize, high: light.height() as usize, texels: light.pixels().map(|p| p.0).collect() };
    let lit: Vec<Color32> = (0..=255u8).map(|v| {
        let pale = smooth(clamp01((f32::from(v) / 255.0 - 0.55) / 0.3));
        let part = |share: f32| (f32::from(v) * share + 0.5) as u8;
        Color32::from_rgba_premultiplied(part(lerp(0.43..=0.66, pale)), v, part(lerp(0.36..=0.61, pale)), (f32::from(v) * 1.12).min(255.0) as u8)
    }).collect();
    let [w, h] = size;
    ColorImage::new([w, h], packed.at(size).into_iter().map(|[v]| lit[usize::from(v)]).collect())
}

fn resized(packed: &Packed<4>, size: [usize; 2]) -> ColorImage {
    ColorImage::new(size, packed.at(size).into_iter().map(|[r, g, b, a]| Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a)).collect())
}

impl<const N: usize> Packed<N> {
    /// It at `w` by `h`: a pixel takes all that it covers.
    fn at(&self, [w, h]: [usize; 2]) -> Vec<[u8; N]> {
        use rayon::prelude::*;
        let shares = |of: usize, to: usize| steel::taps(0.0, 0, to as i32, of as f32 / to as f32, 0, of);
        let (across, down) = (shares(self.wide, w), shares(self.high, h));
        let rows: Vec<Vec<[u8; N]>> = down.par_iter().map(|(top, shares)| {
            let mut line = vec![[0.0f32; N]; self.wide];
            for (k, share) in shares.iter().enumerate() {
                for (sum, texel) in line.iter_mut().zip(&self.texels[(top + k) * self.wide..][..self.wide]) {
                    for c in 0..N { sum[c] += f32::from(texel[c]) * share; }
                }
            }
            across.iter().map(|(left, shares)| {
                let mut sum = [0.5f32; N];
                for (texel, share) in line[*left..].iter().zip(shares) { for c in 0..N { sum[c] += texel[c] * share; } }
                sum.map(|v| v.min(255.0) as u8)
            }).collect()
        }).collect();
        rows.concat()
    }
}

#[cfg(test)]
mod tests {
    /// A context that lends its pictures has them there for another at once; one that does not keeps nothing of them.
    #[test]
    fn another_context_has_its_pictures_at_once() {
        for lends in [true, false] {
            let (from, to) = (Context::default(), Context::default());
            if lends { lend(&from); }
            let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !great_ready(&from, 200.0) {
                assert!(std::time::Instant::now() < until, "its pictures never come");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            borrow(&from, &to);
            assert_eq!(held(&kept(&to)).made.is_some(), lends);
            assert_eq!(great_ready(&to, 200.0), lends);
            // (Of that size: none are being made.)
            assert_eq!(idle(&to), lends);
        }
    }

    use super::*;

    fn covered(packed: &Packed<4>, at: Pos2) -> u8 {
        let share = (at - SHOWN.min) / SHOWN.size();
        packed.texels[(share.y * packed.high as f32) as usize * packed.wide + (share.x * packed.wide as f32) as usize][3]
    }

    /// The great logo's pictures are as large as each other, of what the measures here say, none of it cut off; and its
    /// plate is where it is said to be.
    #[test]
    fn the_great_logo_is_whole() {
        let packed = rebuilt();
        let begun = image::load_from_memory(BEGUN).unwrap();
        assert_eq!((packed.wide, packed.high), (begun.width() as usize, begun.height() as usize));
        assert!((packed.wide as f32 / packed.high as f32 - SHOWN.aspect_ratio()).abs() < 0.003);
        let clear = |k: usize| packed.texels[k][3] < 40;
        let kept = |of: &mut dyn Iterator<Item = usize>| of.filter(|k| !clear(*k)).count();
        let (w, h) = (packed.wide, packed.high);
        assert!(kept(&mut (0..w)) + kept(&mut (0..w).map(|x| (h - 1) * w + x)) < w / 12);
        assert!(kept(&mut (0..h).map(|y| y * w)) + kept(&mut (0..h).map(|y| y * w + w - 1)) < h / 12);
        for y in [220.0, 450.0, 700.0] {
            assert!(covered(&packed, pos2(PLATE.min.x + 8.0, y)) > 250, "the plate's left at {y}");
        }
        for x in [260.0, 600.0] {
            assert!(covered(&packed, pos2(x, PLATE.min.y + 8.0)) > 250 && covered(&packed, pos2(x, PLATE.max.y - 8.0)) > 250, "its top and foot at {x}");
            assert!(covered(&packed, pos2(x, PLATE.min.y - 3.0)) < 10 && covered(&packed, pos2(x, PLATE.max.y + 2.0)) < 10, "and past them at {x}");
        }
        for [w, h] in [[330, 162], [1464, 718], [2048, 1005]] {
            let (rebuilt, begun) = (resized(&packed, [w, h]), lattice([w, h]));
            let green = |image: &ColorImage| image.pixels.iter().filter(|p| p.g() > p.r().saturating_add(40) && p.g() > p.b().saturating_add(40)).count();
            let steel = |image: &ColorImage| image.pixels.iter().filter(|p| p.a() > 250 && p.r() > 90 && p.r().abs_diff(p.g()) < 30).count();
            assert!(steel(&rebuilt) > w * h / 8 && steel(&begun) == 0, "{w}x{h}");
            assert!(green(&rebuilt) > w * h / 60 && green(&begun) > w * h / 20, "{w}x{h}: {} and {}", green(&rebuilt), green(&begun));
        }
    }

    /// Building it, what stands is on one side of the line and what is to come on the other; at its end all of it stands
    /// and none is to come, and held still nothing flies.
    #[test]
    fn it_is_built_from_its_first_letter_to_its_last() {
        let ctx = Context::default();
        let plate = Rect::from_min_size(pos2(100.0, 80.0), vec2(618.0, plate_height(618.0)));
        let draw = |built: Built| {
            let mut found: Vec<(Option<usize>, Mesh)> = Vec::new();
            let mut there = false;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                there = great(ui.painter(), plate, built, Color32::WHITE);
                let kept = kept(ui.ctx());
                let ids = held(&kept).made.as_ref().map(|(_, t)| [t[0].id(), t[1].id()]);
                found.clear();
                ui.ctx().graphics(|g| for clipped in g.get(ui.layer_id()).into_iter().flat_map(|list| list.all_entries()) {
                    if let Shape::Mesh(mesh) = &clipped.shape { found.push((ids.and_then(|ids| ids.iter().position(|id| *id == mesh.texture_id)), Mesh::clone(mesh))); }
                });
            });
            output.textures_delta.clear();
            (there, found)
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !draw(Built::STANDS).0 {
            assert!(std::time::Instant::now() < until, "its pictures never come");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(idle(&ctx));
        let page = Page { at: Rect::from_min_size(plate.min + (SHOWN.min - PLATE.min) * 0.5, SHOWN.size() * 0.5), k: 0.5 };
        let beyond = |mesh: &Mesh| {
            let far: Vec<f32> = mesh.vertices.iter().filter(|v| v.color.a() == 255).map(|v| ((v.pos - page.at.min) / page.k + SHOWN.min.to_vec2() - LAST.to_vec2()).dot(ONWARD)).collect();
            (far.iter().copied().fold(f32::INFINITY, f32::min), far.iter().copied().fold(f32::NEG_INFINITY, f32::max))
        };
        let solid = |found: &[(Option<usize>, Mesh)], which: usize| found.iter().filter(|(of, _)| *of == Some(which)).map(|(_, mesh)| beyond(mesh)).filter(|(from, _)| from.is_finite()).collect::<Vec<_>>();
        for share in [0.2, 0.5, 0.85] {
            let (_, found) = draw(Built { share, time: Some(3.0) });
            let front = lerp(SETS_OUT..=0.0, share / LAID);
            let ([stands], [comes]) = (&solid(&found, 0)[..], &solid(&found, 1)[..]) else { panic!("{share}: {} parts", found.len()) };
            assert!((stands.1 - front).abs() < 2.5 && (comes.0 - front).abs() < 2.5, "{share}: {stands:?} and {comes:?} at {front}");
        }
        let (_, whole) = draw(Built::STANDS);
        assert_eq!(whole.len(), 1, "one picture as it stands");
        assert_eq!(whole[0].0, Some(0));
        let (_, none) = draw(Built { share: 0.0, time: None });
        assert!(solid(&none, 0).is_empty() && solid(&none, 1).len() == 1, "{:?} and {:?}", solid(&none, 0), solid(&none, 1));
        assert!(draw(Built { share: 1.0, time: Some(2.0) }).1.len() > 1, "a spark now and then");
    }

    /// The picture is what the measures here say, and nothing of it is cut off at its edges.
    #[test]
    fn the_flat_cut_is_whole() {
        let whole = LETTERS + Vec2::splat(2.0 * ROUND);
        let image = made(COLOURS, COVER, whole.x as usize, whole.y as usize);
        let picture = image::load_from_memory(COVER).unwrap();
        assert!((picture.width() as f32 / picture.height() as f32 - whole.x / whole.y).abs() < 0.01, "{}x{}", picture.width(), picture.height());
        let [w, h] = image.size;
        let at = |x: usize, y: usize| image.pixels[y * w + x];
        for x in 0..w { assert!(at(x, 0).a() < 24 && at(x, h - 1).a() < 24, "cut off above or below at {x}"); }
        for y in 0..h { assert!(at(0, y).a() < 24 && at(w - 1, y).a() < 24, "cut off at a side at {y}"); }
        // Its first letter stands in cream, its last is still of green light.
        let (mut cream, mut green) = (0, 0);
        for y in 34..h - 8 {
            for x in 6..w - 6 {
                let [r, g, b, a] = at(x, y).to_array().map(i32::from);
                // (Its lattice stands on glass that lets a little through.)
                if a < 200 { continue; }
                if x < w / 4 && r > 120 && (r - g).abs() < 24 && b < r { cream += 1; }
                if x > w * 5 / 6 && g > r + 40 && g > b + 40 { green += 1; }
            }
        }
        assert!(cream > 1200 && green > 500, "{cream} of cream, {green} of green");
    }

    /// Put up at any scale and width, it is a pixel of the display for each of its own.
    #[test]
    fn it_is_drawn_pixel_for_pixel() {
        for (ppp, width) in [(1.0, 246.0), (1.25, 172.0), (1.5, 151.0), (2.0, 199.0)] {
            let ctx = Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| flat(ui.painter(), pos2(20.3, 14.7), width, Color32::WHITE));
            output.textures_delta.clear();
            let rect = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.brush.is_some() => Some(r.rect),
                egui::Shape::Mesh(m) => Some(m.calc_bounds()),
                _ => None,
            }).expect("the logo");
            for v in [rect.min.x, rect.min.y, rect.max.x, rect.max.y] {
                let pixel = v * ppp;
                assert!((pixel - pixel.round()).abs() < 0.01, "{ppp}: {rect:?}");
            }
        }
    }
}
