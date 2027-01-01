//! The materials of the interface, after Total Annihilation's own screens: the etched wall its pages hang
//! on, screens of dark green glass in bolted steel conduits, buttons of glass between two bolted ends,
//! worn grey-green plates for orders and switches, lamps, and titles in worn cream metal. The steel itself
//! is [`crate::steel`]'s; the glass, the lamps and the lettering are painted here (no TA art is shipped).
//!
//! The surfaces are returned as [`Shape`]s, so a panel can paint them behind contents laid
//! out first (`Painter::set` on a slot reserved with `Shape::Noop`); the text is painted
//! straight away.

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use egui::epaint::{CircleShape, Vertex};
use egui::{
    Color32, Context, CornerRadius, Galley, Id, Mesh, Painter, Pos2, Rangef, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, TextureHandle, TextureId, TextureOptions, TextureWrapMode, Ui, pos2, vec2,
};

use crate::steel::{self, Piece, SLIM_INSET, Works};
use crate::theme::*;

/// Cold steel, where a part of it is painted: its shine, body, shadow and outline.
pub const STEEL_SHINE: Color32 = Color32::from_rgb(196, 206, 212);
pub const STEEL_BODY: Color32 = Color32::from_rgb(104, 114, 122);
pub const STEEL_SHADE: Color32 = Color32::from_rgb(48, 54, 58);
pub const STEEL_EDGE: Color32 = Color32::from_rgb(7, 8, 8);

// ---- Grime ---------------------------------------------------------------------------------

/// Size of the fine grime texture (it tiles), at a texel a point.
const GRIME: usize = 256;

/// Size of the stains' texture (it tiles), at `STAIN_POINTS` points a texel: it repeats every
/// 2048 points, wider than any panel, so no panel shows its stains twice.
const STAINS: usize = 512;
const STAIN_POINTS: f32 = 4.0;

/// The scratches: hashed per square of this many points, so none recurs.
const SCRATCH_CELL: f32 = 128.0;

/// The fine grime laid over plates: brushing and grain, as black and white of low opacity (so
/// it darkens and lightens any colour beneath). Generated once per context; it tiles, anchored
/// to the screen so neighbouring plates match. (Its stains and scratches are laid separately,
/// see [`grime_over`]: in one small tile they repeated across a panel in a grid.)
pub fn grime(ctx: &Context) -> TextureId {
    cached(ctx, "ta_ui::metal::grime", grime_image)
}

/// The broad stains and mottling laid over plates, a texture of their own (see [`STAINS`]).
fn stains(ctx: &Context) -> TextureId {
    cached(ctx, "ta_ui::metal::stains", stain_image)
}

/// A tiling texture made once per context.
fn cached(ctx: &Context, key: &str, make: fn() -> egui::ColorImage) -> TextureId {
    let id = Id::new(key);
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture.id();
    }
    let options = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
    let texture = ctx.load_texture(key, make(), options);
    let texture_id = texture.id();
    ctx.data_mut(|d| d.insert_temp(id, texture));
    texture_id
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1) ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise on a lattice of `cell_x` by `cell_y` pixels that wraps every `size`.
fn noise(x: f32, y: f32, cell_x: f32, cell_y: f32, size: usize, seed: u32) -> f32 {
    let (u, v) = (x / cell_x, y / cell_y);
    let (periods_x, periods_y) = ((size as f32 / cell_x) as i32, (size as f32 / cell_y) as i32);
    let (x0, y0) = (u.floor() as i32, v.floor() as i32);
    let (fx, fy) = (u - x0 as f32, v - y0 as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let at = |dx: i32, dy: i32| hash((x0 + dx).rem_euclid(periods_x), (y0 + dy).rem_euclid(periods_y), seed);
    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    let (sx, sy) = (s(fx), s(fy));
    (a + (b - a) * sx) * (1.0 - sy) + (c + (d - c) * sx) * sy
}

fn grime_image() -> egui::ColorImage {
    let mut light = vec![0f32; GRIME * GRIME];
    for y in 0..GRIME {
        for x in 0..GRIME {
            let (fx, fy) = (x as f32, y as f32);
            // Fine brushing along the plate, and grain.
            let brushing = noise(fx, fy, 64.0, 2.0, GRIME, 4) * 0.6 + noise(fx, fy, 16.0, 1.0, GRIME, 5) * 0.4;
            let grain = hash(x as i32, y as i32, 6);
            light[y * GRIME + x] = (brushing - 0.5) * 0.22 + (grain - 0.5) * 0.22;
        }
    }
    light_image(GRIME, &light)
}

fn stain_image() -> egui::ColorImage {
    let mut light = vec![0f32; STAINS * STAINS];
    for y in 0..STAINS {
        for x in 0..STAINS {
            let (fx, fy) = (x as f32, y as f32);
            // Stains (broad) and mottling: lattices of 64, 32 and 16 points.
            let stains = noise(fx, fy, 16.0, 16.0, STAINS, 1) * 0.5 + noise(fx, fy, 8.0, 8.0, STAINS, 2) * 0.3 + noise(fx, fy, 4.0, 4.0, STAINS, 3) * 0.2;
            light[y * STAINS + x] = (stains - 0.5) * 1.2;
        }
    }
    light_image(STAINS, &light)
}

/// Light (lighter or darker than the plate) as white or black of low opacity.
fn light_image(size: usize, light: &[f32]) -> egui::ColorImage {
    let mut rgba = Vec::with_capacity(size * size * 4);
    for &l in light {
        if l >= 0.0 {
            rgba.extend_from_slice(&[255, 255, 255, (l * 30.0).min(24.0) as u8]);
        } else {
            rgba.extend_from_slice(&[0, 0, 0, (-l * 100.0).min(72.0) as u8]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba)
}

/// The grime over `rect` (`strength` 0 to 1), for a surface already filled: the stains, the
/// fine brushing and grain, and a few scratches, none of them repeating across a panel.
pub fn grime_over(ctx: &Context, rect: Rect, strength: f32) -> Shape {
    let strength = strength.clamp(0.0, 1.0);
    let a = (strength * 255.0).round() as u8;
    let tint = Color32::from_rgba_premultiplied(a, a, a, a);
    let uv = |size: f32| Rect::from_min_max(pos2(rect.min.x / size, rect.min.y / size), pos2(rect.max.x / size, rect.max.y / size));
    let mut shapes = vec![Shape::image(stains(ctx), rect, uv(STAINS as f32 * STAIN_POINTS), tint), Shape::image(grime(ctx), rect, uv(GRIME as f32), tint)];
    scratches(&mut shapes, rect, strength);
    Shape::Vec(shapes)
}

/// Short faint strokes, mostly along the brushing: a few in each square of [`SCRATCH_CELL`]
/// (anchored to the screen as the grime is), each whole inside `rect`.
fn scratches(shapes: &mut Vec<Shape>, rect: Rect, strength: f32) {
    let inside = rect.shrink(2.0);
    if !inside.is_positive() {
        return;
    }
    let cells = |a: f32, b: f32| (a / SCRATCH_CELL).floor() as i32..=(b / SCRATCH_CELL).floor() as i32;
    for j in cells(rect.min.y, rect.max.y) {
        for i in cells(rect.min.x, rect.max.x) {
            let count = 1 + (hash(i, j, 30) * 3.0) as u32;
            for m in 0..count {
                let k = 40 + 8 * m;
                let start = pos2((i as f32 + hash(i, j, k)) * SCRATCH_CELL, (j as f32 + hash(i, j, k + 1)) * SCRATCH_CELL);
                let length = 5.0 + hash(i, j, k + 2) * 18.0;
                let end = start + vec2(length, length * (hash(i, j, k + 3) - 0.5) * 0.35);
                if inside.contains(start) && inside.contains(end) {
                    let alpha = ((5.0 + 4.0 * hash(i, j, k + 4)) * strength) as u8;
                    shapes.push(Shape::line_segment([start, end], Stroke::new(1.0, Color32::from_white_alpha(alpha))));
                }
            }
        }
    }
}

// ---- Gradients -----------------------------------------------------------------------------

/// `rect` filled with a vertical gradient.
pub fn vgrad(rect: Rect, top: Color32, bottom: Color32) -> Shape {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    Shape::mesh(mesh)
}

/// `rect` filled with a horizontal gradient.
pub fn hgrad(rect: Rect, left: Color32, right: Color32) -> Shape {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    Shape::mesh(mesh)
}

// ---- Glass ---------------------------------------------------------------------------------

/// The shade a frame throws on the glass it holds, over the outer `deep` points of `rect`, `dark` (0 to 1) at its
/// edges: soft, in three steps, mitred at the corners.
pub fn shade_inside(rect: Rect, deep: f32, dark: f32) -> Shape {
    let deep = deep.min(rect.width() * 0.5).min(rect.height() * 0.5);
    if deep <= 0.0 {
        return Shape::Noop;
    }
    let mut mesh = Mesh::default();
    let falls = [(0.0, 1.0), (0.3, 0.52), (0.62, 0.16), (1.0, 0.0)];
    for (inset, share) in falls {
        let ring = rect.shrink(deep * inset);
        let colour = Color32::from_black_alpha((255.0 * dark.clamp(0.0, 1.0) * share) as u8);
        for corner in [ring.left_top(), ring.right_top(), ring.right_bottom(), ring.left_bottom()] {
            mesh.colored_vertex(corner, colour);
        }
    }
    for ring in 0..falls.len() as u32 - 1 {
        for k in 0..4 {
            let (a, b) = (ring * 4 + k, ring * 4 + (k + 1) % 4);
            mesh.add_triangle(a, b, a + 4);
            mesh.add_triangle(b, b + 4, a + 4);
        }
    }
    Shape::mesh(mesh)
}

/// A pane of glass in `fill`, a hairline round it: the ground of what has no frame of its own.
pub fn plate(_ctx: &Context, rect: Rect, fill: Color32) -> Shape {
    Shape::Vec(vec![
        Shape::rect_filled(rect, CornerRadius::ZERO, fill),
        Shape::rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, LINE), StrokeKind::Inside),
    ])
}

/// Glass in `fill` in a small steel frame, a bolt at each corner: a tile in a grid, a small screen. `lit` (0 to 1)
/// puts a light behind it.
pub fn riveted_plate(ctx: &Context, rect: Rect, fill: Color32, lit: f32) -> Shape {
    let mut works = Works::new(ctx, slim_weight(rect));
    let lit = lit.clamp(0.0, 1.0);
    let glass = works.slim_glass(rect, fill.lerp_to_gamma(lit_middle(), 0.75 * lit), fill.lerp_to_gamma(lit_edge(), 0.6 * lit));
    works.shade_inside(glass, 11.0, 0.7);
    works.of(rect).slim(rect);
    works.done()
}

/// The weight of a small frame round `rect`: lighter where there is little room.
fn slim_weight(rect: Rect) -> f32 {
    let short = rect.width().min(rect.height());
    if short < 24.0 { 0.62 } else if short < 44.0 { 0.74 } else if short < 80.0 { 0.86 } else { 1.0 }
}

/// The wall behind a page: see [`steel::wall`].
pub fn backdrop(ctx: &Context, rect: Rect, base: Color32) -> Shape {
    steel::wall(ctx, rect, base)
}

/// A recess for lists, maps and text: glass in `fill`, in the shade of its edges, a hairline round it.
pub fn well(rect: Rect, fill: Color32) -> Shape {
    Shape::Vec(vec![
        Shape::rect_filled(rect, CornerRadius::ZERO, fill),
        shade_inside(rect, 11.0, 0.62),
        Shape::rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, LINE), StrokeKind::Inside),
    ])
}

/// The colour of a hairline between two rows on glass.
const SEAM: Color32 = Color32::from_rgba_premultiplied(19, 24, 14, 40);

/// A hairline across glass: a rule between rows.
pub fn seam(x: Rangef, y: f32) -> Shape {
    Shape::hline(x, y, Stroke::new(1.0, SEAM))
}

/// A hairline down glass.
pub fn seam_down(x: f32, y: Rangef) -> Shape {
    Shape::vline(x, y, Stroke::new(1.0, SEAM))
}

// ---- Conduits and bolts --------------------------------------------------------------------

/// A steel conduit from `a` to `b` (level or upright), about `width` thick, its ends cut square.
pub fn pipe(ctx: &Context, a: Pos2, b: Pos2, width: f32) -> Shape {
    let mut works = Works::new(ctx, steel::weight_of(width));
    works.conduit(a, b);
    works.done()
}

/// The block where conduits cross, for conduits `width` thick.
pub fn joint(ctx: &Context, c: Pos2, width: f32) -> Shape {
    let mut works = Works::new(ctx, steel::weight_of(width));
    works.put(Piece::Node, c);
    works.done()
}

/// Conduits thinner than this are a small frame's flat bars.
const SLIM: f32 = 4.0;

/// A steel frame inside `rect`: conduits about `width` thick with a bolted fitting at each corner, or, thinner than
/// [`SLIM`], four flat bars with a bolt where they meet. What it frames begins [`pipe_inset`] in.
pub fn pipe_frame(ctx: &Context, rect: Rect, width: f32) -> Shape {
    let mut works = Works::new(ctx, if width < SLIM { slim_weight(rect) } else { steel::weight_of(width) });
    if width < SLIM { works.of(rect).slim(rect) } else { works.of(rect).frame(rect) }
    works.done()
}

/// A screen: glass in `fill` in a [`pipe_frame`], the shade of the frame on it. `rules` are the heights at which a bar
/// crosses it from side to side, under the frame.
pub fn screen(ctx: &Context, rect: Rect, width: f32, fill: Color32, rules: &[f32]) -> Shape {
    if width < SLIM {
        let glass = rect.shrink(2.0);
        return Shape::Vec(vec![Shape::rect_filled(glass, CornerRadius::ZERO, fill), shade_inside(glass.shrink(2.0), 12.0, 0.7), pipe_frame(ctx, rect, width)]);
    }
    let mut works = Works::new(ctx, steel::weight_of(width));
    let path = steel::frame_path(rect, works.weight());
    if !works.own_pane(path) { works.fill(path, fill); }
    let edges: Vec<f32> = [path.min.y].into_iter().chain(rules.iter().copied()).chain([path.max.y]).collect();
    for part in edges.windows(2) {
        works.shade_inside(Rect::from_x_y_ranges(path.x_range(), part[0]..=part[1]), 20.0 * works.weight(), 0.9);
    }
    for &y in rules {
        works.divider_across(y, path.min.x, path.max.x);
    }
    works.of(rect).frame(rect);
    works.done()
}

/// The line a [`pipe_frame`]'s conduits run along: its corners are where its fittings sit.
pub fn pipe_frame_path(rect: Rect, width: f32) -> Rect {
    if width < SLIM { rect.shrink(SLIM_INSET * 0.5) } else { steel::frame_path(rect, steel::weight_of(width)) }
}

/// How far in from a [`pipe_frame`]'s rect what it frames begins.
pub fn pipe_inset(width: f32) -> f32 {
    if width < SLIM { SLIM_INSET + 2.0 } else { steel::frame_inset(steel::weight_of(width)) }
}

/// A frame round a picture (a map, a briefing, the minimap), about `width` thick just outside `rect`, its shade falling
/// on the picture's edges as on glass; a bolt at each corner when `bolts`.
pub fn bezel(ctx: &Context, rect: Rect, width: f32, bolts: bool) -> Shape {
    let shade = shade_inside(rect, (width * 2.6).clamp(5.0, 12.0), 0.62);
    if !bolts || width < 3.0 {
        let line = width.clamp(1.0, 3.0);
        return Shape::Vec(vec![
            shade,
            Shape::rect_stroke(rect, CornerRadius::ZERO, Stroke::new(line, STEEL_SHADE.lerp_to_gamma(STEEL_BODY, 0.45)), StrokeKind::Outside),
            Shape::rect_stroke(rect.expand(line), CornerRadius::ZERO, Stroke::new(1.0, STEEL_EDGE), StrokeKind::Outside),
        ]);
    }
    let mut works = Works::new(ctx, steel::made_at(width / SLIM_INSET));
    let deep = SLIM_INSET * works.weight();
    works.slim(rect.expand(deep));
    Shape::Vec(vec![shade, works.done()])
}

/// The pin that holds a marker over its place on a map standing in relief: stuck in the ground at `foot`,
/// its `head` under the marker, in the marker's `colour`; its shade on the ground, away from the lamp, and
/// the hole it stands in. `level`: how much of what stands upright shows (nothing from straight above, all
/// of it from the level); `risen`: how far the ground has come up under it (each 0..1). Drawn before the
/// marker.
pub fn pin(painter: &egui::Painter, foot: Pos2, head: Pos2, level: f32, risen: f32, colour: Color32) {
    if risen <= 0.05 {
        return;
    }
    let flat = (1.0 - level * level).max(0.0).sqrt();
    let mark = |r: f32, fill: Color32| Shape::Ellipse(egui::epaint::EllipseShape { center: foot, radius: vec2(r, (r * flat).max(1.0)), fill, stroke: Stroke::NONE, angle: 0.0 });
    let shade = |alpha: f32| Color32::from_black_alpha((alpha * risen) as u8);
    painter.line_segment([foot, foot + vec2(9.0, 5.0 * flat)], Stroke::new(3.0, shade(70.0)));
    painter.add(mark(5.0, shade(120.0)));
    painter.line_segment([foot, head], Stroke::new(4.0, shade(190.0)));
    painter.line_segment([foot, head], Stroke::new(1.8, colour.lerp_to_gamma(Color32::WHITE, 0.35).gamma_multiply(risen)));
    painter.add(mark(2.4, colour.lerp_to_gamma(Color32::WHITE, 0.55).gamma_multiply(risen)));
}

/// A bolt's head about `radius` across half of it, with its shadow.
pub fn bolt(ctx: &Context, center: Pos2, radius: f32) -> Shape {
    let mut works = Works::new(ctx, radius / 5.2);
    works.put(Piece::Bolt, center);
    works.done()
}

/// A small mark in cold steel (a list's bullet, a head's): a stud.
pub fn rivet(center: Pos2, radius: f32) -> Shape {
    Shape::Vec(vec![
        Shape::circle_filled(center + vec2(0.5, 0.8), radius, Color32::from_black_alpha(140)),
        Shape::Circle(CircleShape { center, radius, fill: STEEL_BODY, stroke: Stroke::new(1.0, STEEL_EDGE) }),
        Shape::circle_filled(center + vec2(-radius * 0.22, -radius * 0.28), radius * 0.46, STEEL_SHINE.gamma_multiply(0.55)),
    ])
}

// ---- Buttons -------------------------------------------------------------------------------

/// What a button is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slab {
    /// Dark glass between two bolted ends: a button.
    Plain,
    /// The same with a green light behind its glass: the main action, and what is chosen.
    Main,
    /// A button for what cannot be undone: its glass turns red under the pointer.
    Danger,
    /// Warm glass: what is written into or chosen from (a field, a list).
    Field,
    /// A worn plate, painted grey-green: an order, a switch, a key.
    Plate,
}

impl Slab {
    /// The colour of the lettering on it (`hot` 0 to 1 when pointed at).
    pub fn text(self, hot: f32) -> Color32 {
        let (rest, lit) = match self {
            Slab::Plain => (pal().button_text, pal().accent_bright),
            Slab::Main => (pal().text_bright, pal().accent_bright),
            Slab::Danger => (pal().button_text, Color32::from_rgb(255, 222, 206)),
            Slab::Field => (pal().text, pal().text_bright),
            Slab::Plate => (Color32::from_rgb(233, 230, 192), pal().accent_bright),
        };
        // (A theme's own glass may light up whole under the pointer: dark letters on it then, from where it is the lighter
        // of the two on.)
        if matches!(self, Slab::Plain | Slab::Main) && steel::behind().is_some_and(|own| own.hot[0].intensity() > 0.45) {
            return if hot > 0.4 { Color32::BLACK } else { rest };
        }
        rest.lerp_to_gamma(lit, hot.clamp(0.0, 1.0))
    }
}

/// The dark glass of a button at rest.
const DARK_GLASS: Color32 = Color32::from_rgb(5, 11, 2);

/// The light behind the glass of what is chosen, at its middle and towards its edges, in the palette of what is drawn
/// now (a theme's HUD: its accent).
fn lit_middle() -> Color32 { live_shade(LIVE_DEEP) }
fn lit_edge() -> Color32 { live_shade(Color32::from_rgb(10, 26, 5)) }

/// A button's body: `hot` (0 to 1) puts a light behind its glass, `down` all of it. Bolted ends and rails where there
/// is room for them, else a small frame (which a field always has).
pub fn slab(ctx: &Context, rect: Rect, kind: Slab, hot: f32, down: bool) -> Shape {
    body(ctx, rect, kind, hot, down, bolted(rect.size()) && kind != Slab::Field, Color32::WHITE)
}

/// A [`slab`] in a small frame, however large it is.
pub fn slab_slim(ctx: &Context, rect: Rect, kind: Slab, hot: f32, down: bool) -> Shape {
    body(ctx, rect, kind, hot, down, false, Color32::WHITE)
}

/// A [`slab`] that cannot be used now: dark, its steel dulled.
pub fn slab_off(ctx: &Context, rect: Rect, kind: Slab) -> Shape {
    let kind = if matches!(kind, Slab::Main | Slab::Danger) { Slab::Plain } else { kind };
    body(ctx, rect, kind, 0.0, false, bolted(rect.size()) && kind != Slab::Field, Color32::from_gray(if kind == Slab::Plate { 118 } else { 150 }))
}

/// Whether a button of `size` has bolted ends: tall enough for their bolts, and wide enough for something between them.
fn bolted(size: egui::Vec2) -> bool {
    size.y >= 21.0 && size.x >= 2.0 * steel::button_end(steel::button_weight(size.y)) + 24.0
}

fn body(ctx: &Context, rect: Rect, kind: Slab, hot: f32, down: bool, bolted: bool, tint: Color32) -> Shape {
    let hot = hot.clamp(0.0, 1.0);
    if kind == Slab::Plate {
        return worn_plate(ctx, rect, hot, down, tint);
    }
    let ([middle, edge], own) = behind(kind, hot, down);
    let dark = if down { 0.4 } else if kind == Slab::Main { 0.66 } else { 0.85 };
    if bolted {
        let weight = steel::button_weight(rect.height());
        let mut works = Works::new(ctx, weight);
        let glass = works.glass_of(rect);
        works.own(own).button_glass(rect, middle, edge);
        works.own(false).shade_inside(glass, 14.0 * weight, dark);
        works.of(rect).tint(tint).button(rect);
        return works.done();
    }
    let mut works = Works::new(ctx, slim_weight(rect));
    let glass = works.own(own).slim_glass(rect, middle, edge);
    works.own(false).shade_inside(glass, 7.0, dark);
    works.of(rect).tint(tint).slim(rect);
    works.done()
}

/// The light behind the glass of a button, at its middle and towards its edges; and whether that is the own one of the
/// steelwork's make that is up.
fn behind(kind: Slab, hot: f32, down: bool) -> ([Color32; 2], bool) {
    if let Some(own) = steel::behind() {
        let between = |a: [Color32; 2], b: [Color32; 2], t: f32| [a[0].lerp_to_gamma(b[0], t), a[1].lerp_to_gamma(b[1], t)];
        let light = match (kind, down) {
            (Slab::Danger, true) => between(own.danger, own.down, 0.4),
            (_, true) => own.down,
            (Slab::Danger, false) => between(own.rest, own.danger, hot),
            (Slab::Main, false) => between(own.chosen, own.hot, hot),
            (Slab::Field, false) => between(own.field, own.hot, 0.16 * hot),
            _ => between(own.rest, own.hot, hot),
        };
        return (light, true);
    }
    let light = match (kind, down) {
        (Slab::Danger, true) => [Color32::from_rgb(214, 66, 40), Color32::from_rgb(104, 22, 12)],
        (_, true) => [live_shade(Color32::from_rgb(92, 188, 62)), live_shade(Color32::from_rgb(34, 92, 24))],
        (Slab::Danger, false) => [DARK_GLASS.lerp_to_gamma(Color32::from_rgb(112, 24, 12), hot), DARK_GLASS.lerp_to_gamma(Color32::from_rgb(38, 8, 4), hot)],
        (Slab::Main, false) => [lit_middle().lerp_to_gamma(live_shade(Color32::from_rgb(48, 96, 28)), hot), lit_edge().lerp_to_gamma(lit_middle(), 0.5 * hot)],
        (Slab::Field, false) => [INSET.lerp_to_gamma(Color32::from_rgb(34, 29, 14), hot), INSET.lerp_to_gamma(Color32::from_rgb(20, 17, 8), hot)],
        _ => [DARK_GLASS.lerp_to_gamma(lit_middle(), 0.6 * hot), DARK_GLASS.lerp_to_gamma(lit_edge(), 0.6 * hot)],
    };
    (light, false)
}

/// How far in from its left and right a [`slab`]'s lettering may begin: past its bolted ends.
pub fn slab_inset(size: egui::Vec2) -> f32 {
    if bolted(size) { steel::button_end(steel::button_weight(size.y)) + 4.0 } else { SLIM_INSET + 1.0 }
}

/// A worn plate over `rect`: lighter as it is pointed at, green light on it as it is pressed.
fn worn_plate(ctx: &Context, rect: Rect, hot: f32, down: bool, tint: Color32) -> Shape {
    let mut works = Works::new(ctx, steel::button_weight(rect.height()));
    works.of(rect).tint(tint).plate(rect);
    let face = rect.shrink(1.0);
    if let Some(own) = steel::behind() {
        // (Light added to a theme's glass, in its own colour.)
        let lit = if down { own.down[1].gamma_multiply(0.5) } else { own.hot[1].gamma_multiply(0.34 * hot) };
        works.own(true).fill(face, Color32::from_rgba_premultiplied(lit.r(), lit.g(), lit.b(), 0));
    } else if down {
        works.fill(face, live_shade(LIVE).gamma_multiply(0.3));
    } else if hot > 0.0 {
        works.fill(face, Color32::from_rgba_premultiplied(26, 28, 18, 0).gamma_multiply(hot));
    }
    works.done()
}

/// A button's lettering, centred on `center` in `color`, its edge black on the glass. On a button pressed (`down`: its
/// glass alight) it is dark instead.
pub fn slab_text(painter: &Painter, center: Pos2, galley: Arc<Galley>, color: Color32, down: bool) {
    // (Lines laid out about their middle lie to either side of nought.)
    let pos = (center - galley.rect.center().to_vec2()).round();
    if down {
        painter.galley_with_override_text_color(pos + vec2(0.0, 1.0), galley.clone(), Color32::from_white_alpha(46));
        painter.galley_with_override_text_color(pos, galley, pal().on_live);
        return;
    }
    // (Dark letters on a glass alight have no edge.)
    if color == Color32::BLACK {
        painter.galley_with_override_text_color(pos, galley, color);
        return;
    }
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
        painter.galley_with_override_text_color(pos + vec2(dx, dy), galley.clone(), Color32::from_black_alpha(170));
    }
    painter.galley_with_override_text_color(pos, galley, color);
}

/// An indicator lamp in a steel ring: dark glass when off, alight when on (`on` 0 to 1).
pub fn lamp(center: Pos2, radius: f32, color: Color32, on: f32) -> Shape {
    faded_lamp(center, radius, color, on, 1.0)
}

/// A [`lamp`] drawn at `opacity` (0 to 1) as a whole, its ring and glass too: one that comes and
/// goes (over the battle) fades in and out rather than showing as a bare dark ball.
pub fn faded_lamp(center: Pos2, radius: f32, color: Color32, on: f32, opacity: f32) -> Shape {
    let (on, opacity) = (on.clamp(0.0, 1.0), opacity.clamp(0.0, 1.0));
    let ring = (radius * 0.34).clamp(1.0, 2.6);
    let mut shapes = vec![
        Shape::circle_filled(center + vec2(0.4, 0.9), radius + ring + 0.6, STEEL_EDGE.gamma_multiply(opacity)),
        disc(center, radius + ring, |p| STEEL_SHINE.lerp_to_gamma(STEEL_SHADE, 0.35 + 0.65 * ((p.x + p.y) * 0.5 + 0.5)).gamma_multiply(opacity)),
        Shape::circle_filled(center, radius + 0.4, STEEL_EDGE.gamma_multiply(opacity)),
    ];
    // (Its glass: brighter above the middle, as a light behind a dome of it.)
    let (top, foot) = (Color32::from_rgb(20, 44, 16).lerp_to_gamma(color.lerp_to_gamma(Color32::WHITE, 0.32), on), Color32::from_rgb(9, 20, 7).lerp_to_gamma(color.lerp_to_gamma(Color32::BLACK, 0.34), on));
    if on > 0.0 {
        for (grow, alpha) in [(2.3, 0.07), (1.7, 0.16)] {
            shapes.push(Shape::circle_filled(center, radius * grow, color.gamma_multiply(alpha * on * opacity)));
        }
    }
    shapes.push(disc(center, radius, |p| top.lerp_to_gamma(foot, ((p.y * 0.8 + p.x * 0.3) * 0.5 + 0.5).clamp(0.0, 1.0)).gamma_multiply(opacity)));
    Shape::Vec(shapes)
}

/// A disc shaded by where in it a place is (-1 to 1 across and down).
fn disc(center: Pos2, radius: f32, shade: impl Fn(egui::Vec2) -> Color32) -> Shape {
    const SIDES: u32 = 20;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, shade(egui::Vec2::ZERO));
    for k in 0..SIDES {
        let (sin, cos) = (std::f32::consts::TAU * k as f32 / SIDES as f32).sin_cos();
        mesh.colored_vertex(center + vec2(cos, sin) * radius, shade(vec2(cos, sin)));
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % SIDES);
    }
    Shape::mesh(mesh)
}

// ---- Lettering -----------------------------------------------------------------------------

/// A soft dark halo round what `shape` paints (at an offset, in a colour), out to `radius`:
/// copies of it in black on rings round it, fainter outwards as a blur fades, `strength` how
/// dark (1: some 40% black along a letter's edge). Lettering straight on the battle reads
/// over bright ground with it as over the night, and the halo follows the letters' own shapes
/// (a pool behind them showed its edge over bright ground).
pub fn halo(painter: &Painter, radius: f32, strength: f32, shape: impl Fn(egui::Vec2, Color32) -> Shape) {
    const RINGS: usize = 6;
    let sigma = radius / 2.5;
    // (A ring's share: a blur's weight at its radius by how much ground the ring covers.)
    let weight = |r: f32| r * (-(r * r) / (2.0 * sigma * sigma)).exp();
    let rings: Vec<(f32, usize)> = (1..=RINGS).map(|k| (radius * k as f32 / RINGS as f32, 6 + 4 * k)).collect();
    let total: f32 = rings.iter().map(|&(r, _)| weight(r)).sum();
    let mut shapes = Vec::new();
    for (k, &(r, n)) in rings.iter().enumerate() {
        let alpha = 1.2 * strength * weight(r) / total / n as f32;
        let color = Color32::from_black_alpha((alpha * 255.0).round().clamp(1.0, 255.0) as u8);
        for i in 0..n {
            // (Each ring turned half a step on from the last, so their copies do not line up.)
            let a = std::f32::consts::TAU * (i as f32 + 0.5 * k as f32) / n as f32;
            shapes.push(shape(vec2(a.cos(), a.sin()) * r, color));
        }
    }
    painter.add(Shape::Vec(shapes));
}

/// The dark edge under letters, `alpha` of black: less of it while they come or go. (It lies under them several times
/// over: faded only as they are, it would show dark through them.)
fn edge(painter: &Painter, alpha: u8) -> Color32 {
    let shown = painter.opacity().clamp(0.0, 1.0);
    Color32::from_black_alpha((f32::from(alpha) * shown * shown).round() as u8)
}

/// A title in worn metal of `color`: blotched and scratched as old paint on steel is, its edge black, its shadow under
/// it. (Small lettering is worn less, and plain where it would not read.)
pub fn embossed(painter: &Painter, pos: Pos2, galley: Arc<Galley>, color: Color32) {
    if steel::is_themed() {
        lit_letters(painter, pos, galley, color);
        return;
    }
    painter.galley_with_override_text_color(pos + vec2(2.0, 3.0), galley.clone(), edge(painter, 120));
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 2.0), (1.0, 1.0)] {
        painter.galley_with_override_text_color(pos + vec2(dx, dy), galley.clone(), edge(painter, 200));
    }
    match worn(&galley, color) {
        Some(worn) => painter.galley(pos, worn, color),
        None => painter.galley_with_override_text_color(pos, galley, color),
    }
}

/// A title where the steelwork is a theme's own make: letters of light in place of worn metal, whiter at their tops, a
/// little of the theme's light round the larger ones.
fn lit_letters(painter: &Painter, pos: Pos2, galley: Arc<Galley>, color: Color32) {
    let (top, foot) = cap_band(&galley);
    let glow = ((foot - top - WORN_FROM) / (WORN_FULL - WORN_FROM)).clamp(0.0, 1.0) * painter.opacity().clamp(0.0, 1.0);
    if glow > 0.0 {
        let light = pal().accent;
        for (radius, copies, strength) in [(1.4, 6, 0.050), (3.0, 10, 0.026)] {
            // (Light added to what is behind it, no cover.)
            let [r, g, b] = [light.r(), light.g(), light.b()].map(|c| (f32::from(c) * strength * glow).round() as u8);
            for k in 0..copies {
                let (sin, cos) = (std::f32::consts::TAU * k as f32 / copies as f32).sin_cos();
                painter.galley_with_override_text_color(pos + vec2(cos, sin) * radius, galley.clone(), Color32::from_rgba_premultiplied(r, g, b, 0));
            }
        }
    }
    graded(painter, pos, galley, &[(0.0, color.lerp_to_gamma(Color32::WHITE, 0.55)), (0.45, color), (1.0, color.lerp_to_gamma(Color32::BLACK, 0.16))]);
}

/// The least height of capitals, points, that shows any wear, and that which shows all of it.
const WORN_FROM: f32 = 9.0;
const WORN_FULL: f32 = 19.0;

/// `galley` with its letters in worn metal of `color`: each letter's box cut into small squares, their corners lighter
/// and darker as a noise over the whole of it says. None for lettering too small to show it. The last few are kept: a
/// title is laid out once and drawn frame after frame.
fn worn(galley: &Arc<Galley>, color: Color32) -> Option<Arc<Galley>> {
    const KEPT: usize = 48;
    const SQUARE: f32 = 2.5;
    thread_local! {
        static WORN: RefCell<Vec<(Weak<Galley>, Color32, Arc<Galley>)>> = const { RefCell::new(Vec::new()) };
    }
    let (top, foot) = cap_band(galley);
    let wear = ((foot - top - WORN_FROM) / (WORN_FULL - WORN_FROM)).clamp(0.0, 1.0);
    if wear <= 0.0 {
        return None;
    }
    if let Some(found) = WORN.with_borrow(|kept| kept.iter().find(|(of, colour, _)| *colour == color && std::ptr::eq(of.as_ptr(), Arc::as_ptr(galley))).map(|(.., made)| made.clone())) {
        return Some(found);
    }
    let light = |x: f32, y: f32| {
        // (Blotches, broader than they are tall, then finer ones, then grain.)
        let n = 0.52 * noise(x, y, 26.0, 13.0, 1 << 16, 61) + 0.30 * noise(x, y, 9.0, 6.0, 1 << 16, 62) + 0.18 * noise(x, y, 3.0, 3.0, 1 << 16, 63);
        let n = ((n - 0.24) / 0.5).clamp(0.0, 1.0);
        1.0 - wear * 0.40 * (1.0 - n)
    };
    let mut made = Galley::clone(galley);
    (made.num_vertices, made.num_indices) = (0, 0);
    for placed in &mut made.rows {
        let mut row = (*placed.row).clone();
        let (from, letters) = (placed.pos, row.visuals.glyph_vertex_range.clone());
        let old = std::mem::take(&mut row.visuals.mesh);
        let mut mesh = Mesh { texture_id: old.texture_id, ..Mesh::default() };
        for corners in old.vertices[letters].chunks_exact(4) {
            let [a, b, c, d] = [corners[0], corners[1], corners[2], corners[3]];
            let cuts = |from: Pos2, to: Pos2| (((to - from).length() / SQUARE).ceil() as u32).clamp(1, 40);
            let (across, down) = (cuts(a.pos, b.pos), cuts(a.pos, c.pos));
            let first = mesh.vertices.len() as u32;
            for j in 0..=down {
                for i in 0..=across {
                    let (u, v) = (i as f32 / across as f32, j as f32 / down as f32);
                    let between = |of: fn(&Vertex) -> Pos2| {
                        let (upper, lower) = (of(&a).lerp(of(&b), u), of(&c).lerp(of(&d), u));
                        upper.lerp(lower, v)
                    };
                    let pos = between(|v| v.pos);
                    let k = light(from.x + pos.x + 4096.0, from.y + pos.y + 4096.0);
                    // (Worn down, it is a little greener than it was.)
                    let tone = |c: u8, less: f32| (f32::from(c) * (k - less * (1.0 - k))).round().clamp(0.0, 255.0) as u8;
                    let color = Color32::from_rgba_premultiplied(tone(color.r(), 0.0), tone(color.g(), 0.0), tone(color.b(), 0.16), color.a());
                    mesh.vertices.push(Vertex { pos, uv: between(|v| v.uv), color });
                }
            }
            for j in 0..down {
                for i in 0..across {
                    let at = first + j * (across + 1) + i;
                    mesh.add_triangle(at, at + 1, at + across + 1);
                    mesh.add_triangle(at + 1, at + across + 2, at + across + 1);
                }
            }
        }
        made.num_vertices += mesh.vertices.len();
        made.num_indices += mesh.indices.len();
        row.visuals.glyph_index_start = 0;
        row.visuals.glyph_vertex_range = 0..mesh.vertices.len();
        row.visuals.mesh = mesh;
        placed.row = Arc::new(row);
    }
    let made = Arc::new(made);
    WORN.with_borrow_mut(|kept| {
        if kept.len() >= KEPT { kept.remove(0); }
        kept.push((Arc::downgrade(galley), color, made.clone()));
    });
    Some(made)
}

/// The stores' names in letters of light ([`graded`]), the colours down them as TA had them: METAL's from blue to white,
/// ENERGY's from red to yellow.
pub const METAL_LETTERS: [(f32, Color32); 4] = [(0.0, Color32::from_rgb(28, 51, 216)), (0.42, Color32::from_rgb(95, 134, 245)), (0.78, Color32::from_rgb(244, 248, 255)), (1.0, Color32::from_rgb(168, 196, 255))];
pub const ENERGY_LETTERS: [(f32, Color32); 4] = [(0.0, Color32::from_rgb(197, 22, 10)), (0.40, Color32::from_rgb(241, 88, 13)), (0.74, Color32::from_rgb(255, 210, 29)), (1.0, Color32::from_rgb(255, 244, 138))];

/// A slim bar over `rect`, `share` of it (0 to 1) alight: a slot in the steel, its light brighter along the middle.
pub fn slim_bar(rect: Rect, share: f32, colour: Color32) -> Shape {
    let inside = rect.shrink(1.0);
    let lit = inside.with_max_x(inside.left() + inside.width() * share.clamp(0.0, 1.0));
    let mut shapes = vec![Shape::rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(205)), Shape::hline(rect.x_range(), rect.bottom() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(26)))];
    if lit.width() > 0.0 {
        let half = lit.center().y;
        shapes.push(vgrad(lit.with_max_y(half), colour.lerp_to_gamma(Color32::BLACK, 0.12), colour.lerp_to_gamma(Color32::WHITE, 0.32)));
        shapes.push(vgrad(lit.with_min_y(half), colour, colour.lerp_to_gamma(Color32::BLACK, 0.45)));
    }
    Shape::Vec(shapes)
}

/// How thick a rail of a [`railed_bar`] is.
pub const RAIL: f32 = 2.0;

/// A store's bar over `rect`, `share` of it (0 to 1) alight, a steel rail along its top and one along its foot, just
/// outside it.
pub fn railed_bar(rect: Rect, share: f32, colour: Color32) -> Shape {
    let rail = |top: f32| vgrad(Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), RAIL)), STEEL_SHINE.gamma_multiply(0.72), STEEL_SHADE);
    Shape::Vec(vec![slim_bar(rect, share, colour), rail(rect.top() - RAIL), rail(rect.bottom())])
}

/// A word in letters of light, as TA writes its stores' names: its colour changes down the letters through `stops` (each
/// how far down the capitals, 0 to 1, and its colour), its edge black.
pub fn graded(painter: &Painter, pos: Pos2, galley: Arc<Galley>, stops: &[(f32, Color32)]) {
    painter.galley_with_override_text_color(pos + vec2(1.5, 2.0), galley.clone(), edge(painter, 130));
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
        painter.galley_with_override_text_color(pos + vec2(dx, dy), galley.clone(), edge(painter, 215));
    }
    let (top, foot) = cap_band(&galley);
    let tall = (foot - top).max(1.0);
    let colour = |y: f32| {
        let down = ((y - top) / tall).clamp(0.0, 1.0);
        match stops.windows(2).find(|two| down <= two[1].0) {
            Some(two) => two[0].1.lerp_to_gamma(two[1].1, ((down - two[0].0) / (two[1].0 - two[0].0).max(1e-3)).clamp(0.0, 1.0)),
            None => stops.last().map_or(Color32::WHITE, |stop| stop.1),
        }
    };
    let mut made = Galley::clone(&galley);
    (made.num_vertices, made.num_indices) = (0, 0);
    for placed in &mut made.rows {
        let mut row = (*placed.row).clone();
        let old = std::mem::take(&mut row.visuals.mesh);
        let mut mesh = Mesh { texture_id: old.texture_id, ..Mesh::default() };
        for corners in old.vertices[row.visuals.glyph_vertex_range.clone()].chunks_exact(4) {
            let (upper, lower) = (corners[0].pos.y, corners[2].pos.y);
            // (Cut across where the colour turns.)
            let mut cuts = vec![0.0, 1.0];
            cuts.extend(stops.iter().map(|stop| (top + stop.0 * tall - placed.pos.y - upper) / (lower - upper).max(1e-3)).filter(|cut| (0.01..0.99).contains(cut)));
            cuts.sort_by(f32::total_cmp);
            let first = mesh.vertices.len() as u32;
            for &cut in &cuts {
                for (a, b) in [(corners[0], corners[2]), (corners[1], corners[3])] {
                    let pos = a.pos.lerp(b.pos, cut);
                    mesh.vertices.push(Vertex { pos, uv: a.uv.lerp(b.uv, cut), color: colour(placed.pos.y + pos.y) });
                }
            }
            for k in 0..cuts.len() as u32 - 1 {
                let at = first + 2 * k;
                mesh.add_triangle(at, at + 1, at + 2);
                mesh.add_triangle(at + 1, at + 3, at + 2);
            }
        }
        made.num_vertices += mesh.vertices.len();
        made.num_indices += mesh.indices.len();
        row.visuals.glyph_index_start = 0;
        row.visuals.glyph_vertex_range = 0..mesh.vertices.len();
        row.visuals.mesh = mesh;
        placed.row = Arc::new(row);
    }
    painter.galley(pos, Arc::new(made), Color32::WHITE);
}

/// [`embossed`] text as a label (a heading's, a card's title: a screen reader reads its words).
pub fn embossed_label(ui: &mut Ui, text: RichText, color: Color32) -> Response {
    let galley = crate::widgets::galley(ui, text);
    embossed_galley(ui, galley, color)
}

/// [`embossed_label`], its words laid out already (cut short, or on more lines than one: read whole
/// all the same).
pub fn embossed_galley(ui: &mut Ui, galley: Arc<Galley>, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 2.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), galley.text()));
    embossed(ui.painter(), rect.min + vec2(1.0, 0.0), galley, color);
    response
}

/// Small letters straight on a picture or a battle, at `pos`: a thin dark rim round each of them and a soft shadow, so
/// that they read over pale ground and what passes under them.
pub fn outlined(painter: &Painter, pos: Pos2, galley: Arc<Galley>, color: Color32) {
    painter.galley_with_override_text_color(pos + vec2(0.5, 1.5), galley.clone(), edge(painter, 120));
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        painter.galley_with_override_text_color(pos + vec2(dx, dy), galley.clone(), edge(painter, 150));
    }
    painter.galley_with_override_text_color(pos, galley, color);
}

/// Where the capitals of a line of text are: the top and the foot of a letter's ink, relative to the galley (an
/// estimate when it has no letter): the first of its first line that is flat at both ends, else one as round above as
/// below (an O reaches past its line on both sides, its middle where the others' is), else the first there is (a Q has
/// its tail under the line, an É its accent over it). (The ink, not the baseline: the theme moves the glyphs down in
/// their line.)
pub fn cap_band(galley: &Galley) -> (f32, f32) {
    const FLAT: &str = "HEFILTKMNXZBDPRAVWY147НИПМКТЕГВРШЛЯЖЫΗΕΙΤΚΜΝΧΖΒΡΑΥΓΔΛΞΠΣΨ";
    const ROUND: &str = "OCGSU0235689ОСЭЮФЗΟΘΩ";
    for placed in &galley.rows {
        let letters = || placed.row.glyphs.iter().filter(|glyph| glyph.chr.is_alphanumeric() && !glyph.uv_rect.is_nothing());
        if let Some(glyph) = [FLAT, ROUND].iter().find_map(|of| letters().find(|glyph| of.contains(glyph.chr))).or_else(|| letters().next()) {
            let top = placed.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
            return (top, top + glyph.uv_rect.size.y);
        }
    }
    let h = galley.size().y;
    (h * 0.1, h * 0.7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grime_tiles_and_stays_faint() {
        for (image, size) in [(grime_image(), GRIME), (stain_image(), STAINS)] {
            assert_eq!(image.size, [size, size]);
            let alpha = |x: usize, y: usize| image.pixels[y * size + x].a() as i32;
            assert!(image.pixels.iter().all(|p| p.a() <= 72), "faint enough to lay over any plate");
            // Wrapping noise: across the edge where it tiles, no more change than inside.
            let seam: i32 = (0..size).map(|y| (alpha(0, y) - alpha(size - 1, y)).abs()).sum();
            let inside: i32 = (0..size).map(|y| (alpha(100, y) - alpha(101, y)).abs()).sum();
            assert!(seam < inside * 3 + size as i32, "no seam where it tiles ({seam} vs {inside})");
        }
    }

    fn on_a_page<R>(draw: impl FnOnce(&mut Ui) -> R) -> R {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        let (mut draw, mut out) = (Some(draw), None);
        ctx.run_ui(Default::default(), |ui| if let Some(draw) = draw.take() { out = Some(draw(ui)) }).drop_without_applying_deltas();
        out.unwrap()
    }

    /// A frame, thick or thin, keeps inside its rect but for its shadow, and says where what it frames begins.
    #[test]
    fn a_pipe_frame_keeps_inside_its_rect() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 300.0));
        on_a_page(|ui| {
            for width in [3.0, 5.0, 6.5, 8.8] {
                let bounds = pipe_frame(ui.ctx(), rect, width).visual_bounding_rect();
                assert!(rect.expand2(vec2(17.0, 17.0)).contains_rect(bounds), "{width}: {bounds:?} in {rect:?}");
                assert!(pipe_inset(width) > width && pipe_frame_path(rect, width).width() < rect.width());
            }
        });
    }

    /// A title's metal is its letters', cut finer: as large and in the same places of the font's picture, worn in
    /// places and nowhere brighter than it was; drawn again it is the one there is. Small lettering is left plain.
    #[test]
    fn a_titles_metal_is_its_own_letters() {
        on_a_page(|ui| {
            let whole = ui.painter().layout_no_wrap("BATTLE STATIONS".to_owned(), display(31.0), Color32::WHITE);
            let metal = worn(&whole, TEXT_BRIGHT).expect("a title shows its wear");
            let (plain, cut) = (&whole.rows[0].row.visuals.mesh, &metal.rows[0].row.visuals.mesh);
            assert!(cut.is_valid() && cut.vertices.len() > 8 * plain.vertices.len());
            assert_eq!((metal.size(), cut.texture_id), (whole.size(), plain.texture_id));
            let reach = |mesh: &Mesh| [mesh.calc_bounds(), mesh.vertices.iter().fold(Rect::NOTHING, |all, v| all.union(Rect::from_pos(v.uv)))];
            for (cut, plain) in reach(cut).into_iter().zip(reach(plain)) {
                assert!((cut.min - plain.min).length() < 0.01 && (cut.max - plain.max).length() < 0.01, "{cut:?} is not {plain:?}");
            }
            let light = |v: &Vertex| u32::from(v.color.r()) + u32::from(v.color.g());
            let (low, high) = (cut.vertices.iter().map(light).min().unwrap(), cut.vertices.iter().map(light).max().unwrap());
            let own = u32::from(TEXT_BRIGHT.r()) + u32::from(TEXT_BRIGHT.g());
            assert!(low < own * 3 / 4 && high > own * 9 / 10 && high <= own, "{low} to {high} of {own}");
            assert!(Arc::ptr_eq(&metal, &worn(&whole, TEXT_BRIGHT).unwrap()));
            let small = ui.painter().layout_no_wrap("BATTLE".to_owned(), strong(10.0), Color32::WHITE);
            assert!(worn(&small, TEXT_BRIGHT).is_none());
        });
    }

    /// What a title of `size` points is drawn as: its texts, each its letters' colour where they are of one, or its own mesh's.
    fn titled(size: f32) -> Vec<(Option<Color32>, Arc<Galley>)> {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        let output = ctx.run_ui(Default::default(), |ui| {
            let galley = ui.painter().layout_no_wrap("HAMMER".to_owned(), display(size), Color32::WHITE);
            embossed(ui.painter(), pos2(40.0, 40.0), galley, TEXT_BRIGHT);
        });
        let texts = output.shapes.iter().filter_map(|shape| if let Shape::Text(text) = &shape.shape { Some((text.override_text_color, text.galley.clone())) } else { None }).collect();
        output.drop_without_applying_deltas();
        texts
    }

    /// In a theme with a make of its own a title is letters of light, not of worn metal: whiter at the top than at the foot, a
    /// little of the light round a large one, light alone, without cover; none round a small one.
    #[test]
    fn a_title_is_of_light_in_a_theme() {
        let metal = titled(31.0);
        assert!(!metal.iter().any(|(colour, _)| colour.is_some_and(|c| c.a() == 0)), "no light round letters of metal");
        let _up = crate::steel::tests::Up::new(&crate::steel::tests::made_up(""));
        for (size, glows) in [(31.0, true), (10.0, false)] {
            let light = titled(size);
            let round = light.iter().filter(|(colour, _)| colour.is_some_and(|c| c.a() == 0 && c != Color32::TRANSPARENT)).count();
            assert_eq!(round > 0, glows, "{size}: {round} of its light round it");
            let (over, letters) = light.last().unwrap();
            assert!(over.is_none(), "in colours of their own");
            let mesh = &letters.rows[0].row.visuals.mesh;
            assert!(mesh.is_valid() && mesh.vertices.len() < 20 * letters.text().len(), "plain letters cut across, not worn ones");
            let bounds = mesh.calc_bounds();
            let shade = |from: f32, to: f32| {
                let of: Vec<f32> = mesh.vertices.iter().filter(|v| { let down = (v.pos.y - bounds.min.y) / bounds.height(); down >= from && down <= to }).map(|v| crate::theme::contrast(v.color, Color32::BLACK)).collect();
                of.iter().sum::<f32>() / of.len() as f32
            };
            assert!(shade(0.0, 0.1) > shade(0.9, 1.0) * 1.2, "{size}: {} at the top, {} at the foot", shade(0.0, 0.1), shade(0.9, 1.0));
        }
    }

    /// A theme's make may light its buttons in its own colours: each as its table has it at rest, under the pointer and pressed,
    /// and on the way from one to the other between them; without its own, they are TA Reborn's.
    #[test]
    fn a_buttons_light_is_the_makes_own() {
        let lights = "rest #101820 #080c10\nhot #c0e0ff #6080a0\ndown #80a0c0 #405060\nchosen #305070 #182838\nfield #081018 #04080c\ndanger #a03020 #501810";
        let own = |kind, hot, down| {
            let _up = crate::steel::tests::Up::new(&crate::steel::tests::made_up(lights));
            behind(kind, hot, down)
        };
        let gradient = |a: u32, b: u32| [a, b].map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8));
        for (kind, rest) in [(Slab::Plain, gradient(0x101820, 0x080c10)), (Slab::Danger, gradient(0x101820, 0x080c10)), (Slab::Main, gradient(0x305070, 0x182838)), (Slab::Field, gradient(0x081018, 0x04080c))] {
            assert_eq!(own(kind, 0.0, false), (rest, true), "{kind:?}");
        }
        assert_eq!(own(Slab::Plain, 1.0, false).0, gradient(0xc0e0ff, 0x6080a0));
        assert_eq!(own(Slab::Main, 1.0, false).0, gradient(0xc0e0ff, 0x6080a0));
        assert_eq!(own(Slab::Danger, 1.0, false).0, gradient(0xa03020, 0x501810), "what cannot be undone says so");
        assert_eq!(own(Slab::Plain, 1.0, true).0, gradient(0x80a0c0, 0x405060));
        let half = own(Slab::Plain, 0.5, false).0[0];
        assert!(half.r() > 0x10 && half.r() < 0xc0);
        // (Written into, or chosen from: hardly lighter, whatever is under the pointer.)
        assert!(own(Slab::Field, 1.0, false).0[0].intensity() < 0.25);
        // Its light is whole under the pointer: the letters are dark on it, and light on the glass at rest.
        let words = |hot| {
            let _up = crate::steel::tests::Up::new(&crate::steel::tests::made_up(lights));
            Slab::Plain.text(hot)
        };
        assert_eq!(words(1.0), Color32::BLACK);
        assert!(contrast(words(1.0), gradient(0xc0e0ff, 0)[0]) > 7.0 && contrast(words(0.0), gradient(0x101820, 0)[0]) > 7.0);
        for step in 0..=20 {
            let hot = step as f32 / 20.0;
            assert!(contrast(words(hot), own(Slab::Plain, hot, false).0[0]) > 2.0, "its letters are lost as it lights up, at {hot}");
        }
        assert!(!behind(Slab::Plain, 1.0, false).1, "TA Reborn's has none of its own");
        assert_ne!(Slab::Plain.text(1.0), Color32::BLACK);
        // A plate that lights up has light of its own added, no cover; in TA Reborn's steel, light in no make's colours.
        let plate = |up: Option<&str>| {
            let _up = up.map(|lights| crate::steel::tests::Up::new(&crate::steel::tests::made_up(lights)));
            on_a_page(|ui| {
                let Shape::Mesh(mesh) = slab(ui.ctx(), Rect::from_min_size(pos2(20.0, 20.0), vec2(120.0, 26.0)), Slab::Plate, 1.0, false) else { panic!("not one mesh") };
                crate::steel::tests::own_at(&mesh, pos2(60.0, 33.0))
            })
        };
        assert!(plate(Some(lights)).is_some_and(|light| light.a() == 0 && light.b() > light.r()) && plate(None).is_none());
    }

    /// Buttons keep inside the room they are given but for their shadows, at every size they come in, and their
    /// lettering reads on their glass, at rest, pointed at and pressed; in a theme's HUD, in its accent, too.
    #[test]
    fn a_buttons_lettering_reads_on_it() {
        let kinds = [Slab::Plain, Slab::Main, Slab::Danger, Slab::Field, Slab::Plate];
        let look = |ui: &Ui, about: &str| {
            for kind in kinds {
                for size in [vec2(18.0, 18.0), vec2(26.0, 26.0), vec2(70.0, 22.0), vec2(120.0, 32.0), vec2(300.0, 58.0)] {
                    let rect = Rect::from_min_size(pos2(50.0, 60.0), size);
                    for (hot, down) in [(0.0, false), (1.0, false), (1.0, true)] {
                        let Shape::Mesh(mesh) = slab(ui.ctx(), rect, kind, hot, down) else { panic!("{about}: {kind:?} is not one mesh") };
                        assert!(mesh.is_valid() && rect.expand(18.0).contains_rect(mesh.calc_bounds()), "{about}: {kind:?} {size:?}");
                        assert!(slab_inset(size) * 2.0 < size.x, "{size:?}");
                    }
                }
            }
            for hot in [0.0, 1.0] {
                for (kind, glass) in [(Slab::Plain, DARK_GLASS.lerp_to_gamma(lit_middle(), 0.6 * hot)), (Slab::Main, lit_middle()), (Slab::Field, INSET)] {
                    assert!(contrast(kind.text(hot), glass) >= 4.5, "{about}: {kind:?} at {hot}");
                }
            }
            assert!(contrast(pal().on_live, live_shade(Color32::from_rgb(92, 188, 62))) >= 3.0, "{about}: pressed");
        };
        on_a_page(|ui| look(ui, "TA Reborn's"));
        for accent in [Color32::from_rgb(90, 180, 255), Color32::from_rgb(230, 120, 60)] {
            set_battle_palette(Palette::REBORN.themed(&|key| (key == "accent").then_some(accent)));
            on_a_page(|ui| crate::theme::hud(ui, |ui| look(ui, "a theme's")));
        }
        set_battle_palette(Palette::REBORN);
    }
}
