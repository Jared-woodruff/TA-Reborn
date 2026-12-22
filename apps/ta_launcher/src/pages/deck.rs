//! The Play page's command deck: the banner's picture (in the clear beside the words, softened
//! behind them, drifting slowly, a map swept by a radar's scan that lights the contacts it
//! passes), and the ways into the game as tiles, each with its own glyph and a line on what it is,
//! the map of the day's with its picture.
//!
//! Everything here moves on the launcher's ambient clock ([`crate::app::LauncherApp::ambient`]),
//! which stands still (and so draws nothing more) while the window is in the background, under
//! reduced motion, or after a minute with no one at it: the banner then holds where it was, with
//! no jump back to a resting pose.

use std::f64::consts::TAU;

use egui::epaint::{Mesh, Vertex};
use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shadow, Shape, Stroke, TextureHandle, TextureId, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::t;
use ta_ui::metal::{self, Slab};

use crate::theme::*;
use crate::widgets;

/// The radar's phosphor at `alpha`.
fn phosphor(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(120, 214, 92, alpha)
}

// ---- The banner's picture --------------------------------------------------------------------

/// The part of a picture `size` texels across that fills `rect` (texture coordinates): as much
/// as fits at `zoom` 1, less below it, its centre moved by `pan` (each axis -1 to 1 of the room
/// there is to move in).
fn window(size: Vec2, rect: Rect, zoom: f32, pan: Vec2) -> Rect {
    let aspect = rect.width() / rect.height().max(1.0);
    let (w, h) = (size.x.max(1.0), size.y.max(1.0));
    // The largest crop of the picture's shape the banner's: its width and height in texels.
    let (cw, ch) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
    let zoom = zoom.clamp(0.05, 1.0);
    let uv = vec2(cw * zoom / w, ch * zoom / h);
    let room = (vec2(1.0, 1.0) - uv) / 2.0;
    let centre = pos2(0.5 + room.x * pan.x.clamp(-1.0, 1.0), 0.5 + room.y * pan.y.clamp(-1.0, 1.0));
    Rect::from_center_size(centre, uv)
}

/// The part of a map's picture (`size` texels) in the banner's `rect`, `time` seconds into its
/// drift (the ambient clock): creeping across it and in and out again so slowly that it is only
/// seen to have moved.
pub(super) fn map_window(size: Vec2, rect: Rect, time: f64) -> Rect {
    let zoom = 0.84 - 0.06 * (0.5 - 0.5 * (time * TAU / 129.0).cos()) as f32;
    window(size, rect, zoom, vec2(0.45 * (time * TAU / 318.0).sin() as f32, 0.6 * (time * TAU / 216.0).sin() as f32))
}

/// The part of the player's photo (`size` texels) there: near enough all that fits, closer and
/// back, a little up and down it (the banner is far wider than a photo).
pub(super) fn photo_window(size: Vec2, rect: Rect, time: f64) -> Rect {
    let zoom = 1.0 - 0.06 * (0.5 - 0.5 * (time * TAU / 146.0).cos()) as f32;
    window(size, rect, zoom, vec2(0.0, 0.3 * (time * TAU / 274.0).sin() as f32))
}

/// How far the banner's words reach over its picture: from its left, across to here; or, over the
/// Play button in a narrow window, from its top, down to here.
#[derive(Clone, Copy, Debug)]
pub(super) enum Reach {
    Across(f32),
    Down(f32),
}

/// What stands behind the words, as shares from one side of the picture `rect` to the other: each
/// a place (across it, or down it) and how much of it there is, whole as far as the words
/// `reach`, then thinning to nothing along an eased curve, so that no edge shows however bright
/// the picture.
fn veil(rect: Rect, reach: Reach) -> Vec<(f32, f32)> {
    let (from, to, reach, feather) = match reach {
        Reach::Across(x) => (rect.min.x, rect.max.x, x, (rect.width() * 0.14).clamp(90.0, 240.0)),
        Reach::Down(y) => (rect.min.y, rect.max.y, y, (rect.height() * 0.3).clamp(60.0, 140.0)),
    };
    let end = reach.clamp(from + 1.0, to);
    let share = |at: f32| {
        let x = ((at - end) / feather).clamp(0.0, 1.0);
        1.0 - x * x * (3.0 - 2.0 * x)
    };
    // (In steps: a straight ramp to nothing leaves a crease where it stops.)
    const STEPS: usize = 12;
    let mut stops = vec![(from, 1.0)];
    for at in (0..=STEPS).map(|k| end + feather * k as f32 / STEPS as f32) {
        if at >= to {
            break;
        }
        stops.push((at, share(at)));
    }
    stops.push((to, share(to)));
    stops
}

/// `rect` behind the words ([`veil`]) filled with the part `uv` of `texture`, each place of the
/// `colour` of its share.
fn veiled(rect: Rect, reach: Reach, texture: TextureId, uv: Rect, colour: impl Fn(f32) -> Color32) -> Shape {
    let mut mesh = Mesh::with_texture(texture);
    for (k, (at, share)) in veil(rect, reach).into_iter().enumerate() {
        let ends = match reach {
            Reach::Across(_) => [pos2(at, rect.min.y), pos2(at, rect.max.y)],
            Reach::Down(_) => [pos2(rect.min.x, at), pos2(rect.max.x, at)],
        };
        mesh.vertices.extend(ends.map(|pos| Vertex { pos, uv: uv.min + (pos - rect.min) / rect.size() * uv.size(), color: colour(share) }));
        if k > 0 {
            let a = 2 * (k as u32 - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    Shape::mesh(mesh)
}

/// The banner's picture softened behind the words (its soft copy over the sharp one, `uv` of it as
/// of that): lit already, and dark enough for them ([`crate::hero::Picture`]).
pub(super) fn softened(rect: Rect, reach: Reach, soft: &TextureHandle, uv: Rect) -> Shape {
    veiled(rect, reach, soft.id(), uv, |share| Color32::WHITE.gamma_multiply(share))
}

/// A little shade over the banner's picture along its top and its foot, under the frame's pipes.
/// `rect` is the picture's.
pub(super) fn eaves(rect: Rect) -> Shape {
    let foot = Rect::from_min_max(pos2(rect.min.x, rect.max.y - rect.height() * 0.3), rect.max);
    let top = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + 32.0));
    Shape::Vec(vec![metal::vgrad(foot, Color32::TRANSPARENT, Color32::from_black_alpha(80)), metal::vgrad(top, Color32::from_black_alpha(70), Color32::TRANSPARENT)])
}

/// The radar's period: the scan crosses in `SWEEP` seconds, then rests at the far side.
const SCAN: f64 = 9.0;
const SWEEP: f64 = 6.0;
/// The scan's contacts, as shares of the banner's width and height (on its right, where the
/// map is in the clear).
const CONTACTS: [(f32, f32); 6] = [(0.58, 0.32), (0.66, 0.71), (0.74, 0.22), (0.81, 0.58), (0.9, 0.36), (0.95, 0.77)];

/// The scan over the banner's map: a fine grid, the scan line with its afterglow, and contacts
/// that flare as it passes and fade after. Drawn under what the picture is softened with behind
/// the words, so that nothing crosses them. `moving`: the scan crosses (the ambient clock runs);
/// else only the grid and the contacts, dim.
pub(super) fn paint_scan(painter: &Painter, rect: Rect, time: f64, moving: bool) {
    let p = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    // The grid: lines every 32 points, every fourth brighter.
    let step = 32.0;
    let (minor, major) = (Stroke::new(1.0, phosphor(9)), Stroke::new(1.0, phosphor(18)));
    let mut k = 1;
    let mut x = rect.min.x + step;
    while x < rect.max.x {
        p.vline(x.round() + 0.5, rect.y_range(), if k % 4 == 0 { major } else { minor });
        x += step;
        k += 1;
    }
    let (mut k, mut y) = (1, rect.min.y + step);
    while y < rect.max.y {
        p.hline(rect.x_range(), y.round() + 0.5, if k % 4 == 0 { major } else { minor });
        y += step;
        k += 1;
    }
    let cycle = time.rem_euclid(SCAN);
    let across = (cycle / SWEEP) as f32;
    if moving && across < 1.0 {
        let x = rect.min.x + rect.width() * across;
        let trail = Rect::from_min_max(pos2(x - 150.0, rect.min.y), pos2(x, rect.max.y));
        p.add(metal::hgrad(trail, phosphor(0), phosphor(24)));
        p.vline(x, rect.y_range(), Stroke::new(1.5, phosphor(95)));
    }
    for &(u, v) in &CONTACTS {
        let at = pos2(rect.min.x + rect.width() * u, rect.min.y + rect.height() * v);
        // (Seconds since the scan last passed it.)
        let passed = (cycle - SWEEP * u as f64).rem_euclid(SCAN) as f32;
        let glow = if moving { (1.0 - passed / 3.2).clamp(0.0, 1.0) } else { 0.0 };
        p.circle_filled(at, 2.0, phosphor((46.0 + 190.0 * glow) as u8));
        if glow > 0.0 {
            p.circle_stroke(at, 3.0 + 9.0 * (1.0 - glow), Stroke::new(1.0, phosphor((150.0 * glow) as u8)));
        }
    }
}

// ---- The ways into the game -------------------------------------------------------------------

/// A way into the game, as a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Tutorial,
    Skirmish,
    Campaign,
    Scenarios,
    Conquest,
    Multiplayer,
}

impl Mode {
    /// TA's own sound for it, as its menus had them.
    fn sound(self) -> ta_ui::sound::UiSound {
        use ta_ui::sound::UiSound;
        match self {
            Mode::Skirmish => UiSound::Skirmish,
            Mode::Multiplayer => UiSound::Multiplayer,
            _ => UiSound::BigButton,
        }
    }
}

/// How many lines a tile gives what it is, at most ([`mode_tile_height`] makes room for them).
const HINT_ROWS: usize = 3;
/// The room a tile leaves above and below its words, at the least.
const TILE_PAD: f32 = 12.0;

/// The radius of a tile `height` tall's glyph well.
fn well_radius(height: f32) -> f32 {
    (height * 0.27).clamp(13.0, 21.0)
}

/// The width a tile `width` across and `height` tall leaves its words, right of its glyph.
fn words_room(width: f32, height: f32) -> f32 {
    (width - 14.0 - 2.0 * well_radius(height) - 12.0 - 12.0).max(1.0)
}

/// A tile's name (fitted to `room`, larger in a tile `height` tall) and its line on what it is
/// (`hint`, wrapped to [`HINT_ROWS`] lines at most, cut short where it runs on), translated.
fn tile_words(ui: &Ui, label: &str, hint: Option<&str>, room: f32, height: f32, colour: Color32) -> (std::sync::Arc<egui::Galley>, Option<std::sync::Arc<egui::Galley>>) {
    let title = widgets::fitted_galley(ui, |size| egui::RichText::new(t(label)).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)), if height >= 64.0 { 15.5 } else { 14.0 }, room, 0.75);
    let detail = hint.map(|hint| {
        let mut job = LayoutJob::simple(t(hint).to_string(), body(12.5), colour, room);
        job.wrap.max_rows = HINT_ROWS;
        job.wrap.break_anywhere = false;
        ui.painter().layout_job(job)
    });
    (title, detail)
}

/// The height tiles `width` across need for `label` and `hint` (all of it, up to [`HINT_ROWS`]
/// lines, in the language in use), at least `least`: tiles side by side take the tallest's.
pub(super) fn mode_tile_height(ui: &Ui, label: &str, hint: &str, width: f32, least: f32) -> f32 {
    // (Laid out with the widest well a taller tile has: never more lines than it will need.)
    let (title, detail) = tile_words(ui, label, Some(hint), words_room(width, f32::MAX), least, STEEL);
    let words = title.size().y + detail.map_or(0.0, |detail| 3.0 + detail.size().y);
    (words + 2.0 * TILE_PAD).ceil().max(least)
}

/// How tall the words of a tile `size` across are ([`mode_tile`]).
pub(super) fn mode_words_height(ui: &Ui, label: &str, hint: Option<&str>, size: Vec2) -> f32 {
    let (title, detail) = tile_words(ui, label, hint, words_room(size.x, size.y), size.y, STEEL);
    title.size().y + detail.map_or(0.0, |detail| 3.0 + detail.size().y)
}

/// A way into the game as a tile `size` across: its glyph in a round well, its name, and (when
/// `hint` is given) up to three lines on what it is, cut short where they run on: words `words`
/// tall in the middle of it (the tallest of its row's, so that the names along it stand level).
/// Brass when it is the way to go (`primary`). `label` and `hint` are translated here. It rises a
/// little and lights under the pointer, a gleam crossing it and a brass rule opening along its
/// foot. Honours `ui.add_enabled_ui(false, …)`.
pub(super) fn mode_tile(ui: &mut Ui, mode: Mode, label: &str, hint: Option<&str>, size: Vec2, words: f32, primary: bool) -> Response {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = t(label);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), mode.sound());
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (r, hot, down) = tile_body(ui, &response, rect, primary);
    let painter = ui.painter().clone();
    // (Its name lettered as the buttons are: a dark edge under light letters, a light one under dark.)
    let (ink, edge) = if primary { (ON_AMBER, Color32::from_white_alpha(70)) } else { (CREAM.lerp_to_gamma(TEXT_BRIGHT, hot), Color32::from_black_alpha(190)) };
    // The glyph in its well.
    let well_r = well_radius(r.height());
    let well = pos2(r.min.x + 14.0 + well_r, r.center().y);
    if primary {
        painter.circle_filled(well, well_r, Color32::from_rgb(118, 88, 32));
        painter.circle_stroke(well, well_r, Stroke::new(1.0, Color32::from_rgb(78, 56, 18)));
        painter.circle_stroke(well, well_r + 1.0, Stroke::new(1.0, Color32::from_white_alpha(60)));
    } else {
        painter.circle_filled(well, well_r, INSET);
        painter.circle_stroke(well, well_r, Stroke::new(1.0, metal::STEEL_EDGE));
        painter.circle_stroke(well, well_r + 1.0, Stroke::new(1.0, Color32::from_white_alpha((14.0 + 22.0 * hot) as u8)));
        if hot > 0.01 {
            widgets::soft_glow(&painter, well, 0.0, well_r * 0.95, AMBER.gamma_multiply(0.22 * hot));
        }
    }
    let glyph_colour = if primary { Color32::from_rgb(250, 226, 160) } else { STEEL.lerp_to_gamma(AMBER_BRIGHT, hot) };
    let down_by = if down { vec2(0.0, 1.0) } else { Vec2::ZERO };
    paint_mode_glyph(&painter, mode, well + down_by, well_r / 19.0, glyph_colour);
    // Its name and what it is.
    let left = well.x + well_r + 12.0;
    let room = words_room(r.width(), r.height());
    let (title, detail) = tile_words(ui, label, hint, room, r.height(), if primary { Color32::from_rgb(64, 46, 14) } else { STEEL });
    let mut y = r.center().y - words / 2.0 + down_by.y;
    let title_pos = pos2(left, y);
    if primary {
        painter.galley_with_override_text_color(title_pos + vec2(0.0, 1.0), title.clone(), edge);
    } else {
        painter.galley_with_override_text_color(title_pos + vec2(1.0, 1.0), title.clone(), edge);
    }
    painter.galley(title_pos, title.clone(), ink);
    y += title.size().y + 3.0;
    if let Some(detail) = detail {
        painter.galley(pos2(left, y), detail, STEEL);
    }
    widgets::focus_ring(ui, &response, r);
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// The body of a tile laid out at `rect`: its slab (brass when it is the way to go, `primary`) over
/// its shadow, risen a little and lit as far as the pointer or the keys are on it, a gleam crossing
/// it as they come and a brass rule opening along its foot. Where it stands now, how lit it is and
/// whether it is held down.
fn tile_body(ui: &Ui, response: &Response, rect: Rect, primary: bool) -> (Rect, f32, bool) {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let hot = ctx.animate_bool_with_time(response.id.with("hot"), enabled && (response.hovered() || response.has_focus()), 0.14);
    let down = enabled && response.is_pointer_button_down_on();
    let lift = if ta_ui::motion::reduced(&ctx) { 0.0 } else { 2.0 * hot } - if down { 1.0 } else { 0.0 };
    let r = rect.translate(vec2(0.0, -lift));
    // (Unavailable, egui fades it with the rest of what is disabled.)
    let painter = ui.painter();
    painter.add(Shadow { offset: [0, (3.0 + 4.0 * hot) as i8], blur: (8.0 + 10.0 * hot) as u8, spread: 0, color: Color32::from_black_alpha((105.0 + 50.0 * hot) as u8) }.as_shape(r, CornerRadius::same(3)));
    if primary {
        painter.add(metal::slab(&ctx, r, Slab::Brass, hot, down));
    } else {
        painter.add(metal::slab(&ctx, r, Slab::Slot, hot, down));
        painter.add(metal::grime_over(&ctx, r.shrink(1.0), 0.6));
        // (The rim warms to brass under the pointer.)
        painter.rect_stroke(r.shrink(0.5), CornerRadius::same(2), Stroke::new(1.0, LINE.lerp_to_gamma(AMBER_DIM, hot)), egui::StrokeKind::Inside);
    }
    // A gleam crosses it as the pointer comes, as it does the libraries' cards.
    if enabled && !ta_ui::motion::reduced(&ctx) && !ta_ui::motion::still(&ctx) {
        crate::library::gleam(ui, response.id, r.shrink(2.0), response.hovered() || response.has_focus());
    }
    // The brass rule along its foot, opening from the middle.
    if hot > 0.01 && !primary {
        let half = (r.width() - 16.0) * 0.5 * hot;
        let y = r.max.y - 2.5;
        painter.line_segment([pos2(r.center().x - half, y), pos2(r.center().x + half, y)], Stroke::new(2.0, AMBER.gamma_multiply(0.9)));
    }
    (r, hot, down)
}

/// The height of [`day_tile`].
pub(super) const DAY_TILE: f32 = 48.0;

/// The map of the day as a tile `width` across under the Play button: a picture of the whole map
/// (once it is drawn), what it is, its `name`, and crossed blades: a battle on it. Honours
/// `ui.add_enabled_ui(false, …)`.
pub(super) fn day_tile(ui: &mut Ui, name: &str, picture: Option<&TextureHandle>, width: f32) -> Response {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(vec2(width, DAY_TILE), Sense::click());
    let caption = t("MAP OF THE DAY");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, format!("{caption} · {name}")));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (r, hot, down) = tile_body(ui, &response, rect, false);
    let painter = ui.painter().clone();
    let down_by = if down { vec2(0.0, 1.0) } else { Vec2::ZERO };
    // The map in its well, the well as wide as the map's own shape has it, between a square and
    // twice as wide.
    let shape = picture.map_or(1.3, |picture| (picture.size_vec2().x / picture.size_vec2().y.max(1.0)).clamp(1.0, 1.9));
    let tall = r.height() - 12.0;
    let well = Rect::from_min_size(r.min + vec2(6.0, 6.0) + down_by, vec2((tall * shape).round(), tall));
    crate::library::picture(ui, well, picture, false);
    // The blades at its right, lit with it.
    let glyph = pos2(r.max.x - 22.0, r.center().y) + down_by;
    if hot > 0.01 {
        widgets::soft_glow(&painter, glyph, 0.0, 17.0, AMBER.gamma_multiply(0.22 * hot));
    }
    paint_mode_glyph(&painter, Mode::Skirmish, glyph, 0.82, STEEL.lerp_to_gamma(AMBER_BRIGHT, hot));
    // What it is, and its name.
    let left = well.max.x + 10.0;
    let room = (glyph.x - 14.0 - left).max(1.0);
    let caption = widgets::fitted_galley(ui, |size| egui::RichText::new(caption).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)), 10.5, room, 0.8);
    let title = widgets::fitted_galley(ui, |size| egui::RichText::new(name).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.4)), 15.0, room, 0.75);
    let top = r.center().y - (caption.size().y + title.size().y) / 2.0 + down_by.y;
    let title_pos = pos2(left, top + caption.size().y);
    painter.galley(pos2(left, top), caption, STEEL.lerp_to_gamma(AMBER_BRIGHT, hot));
    painter.galley_with_override_text_color(title_pos + vec2(1.0, 1.0), title.clone(), Color32::from_black_alpha(190));
    painter.galley(title_pos, title, CREAM.lerp_to_gamma(TEXT_BRIGHT, hot));
    widgets::focus_ring(ui, &response, r);
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A mode's glyph, centred on `c`, `scale` 1 for a 38-point well: line drawings, original.
pub(super) fn paint_mode_glyph(painter: &Painter, mode: Mode, c: Pos2, scale: f32, colour: Color32) {
    let p = |x: f32, y: f32| c + vec2(x, y) * scale;
    let line = Stroke::new((1.7 * scale).max(1.2), colour);
    let thin = Stroke::new((1.2 * scale).max(1.0), colour);
    match mode {
        Mode::Tutorial => {
            // An open manual: two pages bowed from the spine, lines of type on each.
            painter.add(Shape::closed_line(vec![p(-1.0, -5.5), p(-5.0, -7.5), p(-10.5, -7.0), p(-10.5, 6.5), p(-5.0, 6.0), p(-1.0, 8.0)], line));
            painter.add(Shape::closed_line(vec![p(1.0, -5.5), p(5.0, -7.5), p(10.5, -7.0), p(10.5, 6.5), p(5.0, 6.0), p(1.0, 8.0)], line));
            for y in [-3.5, -0.5, 2.5] {
                painter.line_segment([p(-8.0, y), p(-3.5, y + 0.6)], thin);
                painter.line_segment([p(3.5, y + 0.6), p(8.0, y)], thin);
            }
        }
        Mode::Skirmish => {
            // Two blades crossed, their guards and grips.
            for d in [-1.0f32, 1.0] {
                painter.line_segment([p(-8.5 * d, -8.5), p(5.0 * d, 5.0)], line);
                painter.line_segment([p(2.0 * d, 7.5), p(7.5 * d, 2.0)], line);
                painter.line_segment([p(5.0 * d, 5.0), p(8.5 * d, 8.5)], Stroke::new((2.6 * scale).max(1.6), colour));
            }
        }
        Mode::Campaign => {
            // A flag on its staff, planted.
            painter.line_segment([p(-6.5, -9.0), p(-6.5, 9.0)], line);
            painter.add(Shape::convex_polygon(vec![p(-6.5, -9.0), p(8.5, -5.8), p(-6.5, -1.0)], colour, Stroke::NONE));
            painter.line_segment([p(-10.0, 9.0), p(-3.0, 9.0)], line);
        }
        Mode::Scenarios => {
            // A target: two rings, its centre, and the ticks of a sight.
            painter.circle_stroke(c, 8.0 * scale, line);
            painter.circle_stroke(c, 4.0 * scale, thin);
            painter.circle_filled(c, 1.6 * scale, colour);
            for (x, y) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
                painter.line_segment([p(8.0 * x, 8.0 * y), p(11.0 * x, 11.0 * y)], line);
            }
        }
        Mode::Conquest => {
            // A ringed world and a star.
            painter.circle_stroke(c, 6.0 * scale, line);
            let ring: Vec<Pos2> = (0..=32).map(|k| {
                let a = k as f32 / 32.0 * std::f32::consts::TAU;
                let (x, y) = (11.0 * a.cos(), 3.6 * a.sin());
                let tilt = -0.42f32;
                p(x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos())
            }).collect();
            painter.add(Shape::line(ring, thin));
            painter.circle_filled(p(8.0, -8.0), 1.4 * scale, colour);
        }
        Mode::Multiplayer => {
            // Three stations linked.
            let nodes = [p(0.0, -7.5), p(-8.0, 6.0), p(8.0, 6.0)];
            for (i, &a) in nodes.iter().enumerate() {
                let b = nodes[(i + 1) % 3];
                painter.line_segment([a, b], thin);
            }
            for n in nodes {
                painter.circle_filled(n, 3.0 * scale, colour);
                painter.circle_stroke(n, 3.0 * scale, Stroke::new(1.0, Color32::from_black_alpha(120)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What stands behind the banner's words, the picture's soft copy, has no edge however bright
    /// the picture: whole as far as the words reach (across it, or down it in a narrow window),
    /// never more of it further on, no step of it a jump, and gone before the picture's far side
    /// where the words leave the room.
    #[test]
    fn the_veil_behind_the_banners_words_fades_out_without_an_edge() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(1200.0, 420.0));
        for (reach, end, gone) in [(Reach::Across(500.0), 500.0, true), (Reach::Across(1150.0), 1150.0, false), (Reach::Across(-40.0), 11.0, true), (Reach::Across(4000.0), 1210.0, false),
            (Reach::Down(160.0), 160.0, true), (Reach::Down(430.0), 430.0, false)] {
            let (from, to) = match reach { Reach::Across(_) => (rect.min.x, rect.max.x), Reach::Down(_) => (rect.min.y, rect.max.y) };
            let stops = veil(rect, reach);
            assert_eq!((stops[0], stops.last().unwrap().0), ((from, 1.0), to), "from side to side: {reach:?}");
            for pair in stops.windows(2) {
                let ((a, more), (b, less)) = (pair[0], pair[1]);
                assert!(b > a && less <= more && more - less < 0.15, "{reach:?}: {pair:?}");
                assert!(b > end + 0.01 || less == 1.0, "thinner behind the words, {reach:?}: {pair:?}");
            }
            assert_eq!(stops.last().unwrap().1 == 0.0, gone, "{reach:?}: {stops:?}");
            // (Drawn so: a strip between each two places, over the whole of the picture.)
            let Shape::Mesh(mesh) = veiled(rect, reach, TextureId::default(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), |share| Color32::from_black_alpha((255.0 * share) as u8)) else { panic!("a mesh") };
            assert_eq!((mesh.vertices.len(), mesh.indices.len()), (2 * stops.len(), 6 * (stops.len() - 1)));
            assert_eq!(mesh.calc_bounds(), rect);
            assert!(mesh.vertices.iter().all(|v| ((v.pos - rect.min) / rect.size() - v.uv.to_vec2()).length() < 1e-4), "the picture lies where the sharp one does");
        }
    }

    /// A tile says what it is in up to three lines: tiles side by side are as tall as the longest
    /// one's words need (in a narrow window, in a longer language), as tall as they ever were
    /// where two lines do, and never cut short at two. Their names stand level, whichever of them
    /// has more to say.
    #[test]
    fn tiles_grow_for_their_words_to_three_lines() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            assert_eq!(mode_tile_height(ui, "SKIRMISH", "Choose a map", 320.0, 76.0), 76.0, "two lines: as before");
            let three = mode_tile_height(ui, "SKIRMISH", &"many words ".repeat(12), 220.0, 76.0);
            assert!(three > 76.0, "{three}");
            assert_eq!(mode_tile_height(ui, "SKIRMISH", &"many words ".repeat(40), 220.0, 76.0), three, "three lines at most");
            let (size, short, long) = (vec2(220.0, three), "Choose a map", "many words ".repeat(12));
            let words = [short, &long].map(|hint| mode_words_height(ui, "SKIRMISH", Some(hint), size));
            assert!(words[0] < words[1] && words[1] + 2.0 * TILE_PAD <= three + 0.01, "{words:?} in {three}");
            ui.horizontal(|ui| for (mode, name, hint) in [(Mode::Skirmish, "SKIRMISH", short), (Mode::Campaign, "CAMPAIGN", &long)] {
                mode_tile(ui, mode, name, Some(hint), size, words[1], false);
            });
        });
        output.textures_delta.clear();
        let name = |wanted: &str| output.shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == wanted => Some(text.pos.y),
            _ => None,
        }).unwrap_or_else(|| panic!("{wanted}"));
        assert_eq!(name("SKIRMISH"), name("CAMPAIGN"));
    }

    /// The banner's picture drifts slowly (a few points a second at the most, whichever picture and
    /// however wide the banner), from the pose it holds in a capture, and never past its edges.
    #[test]
    fn the_banners_picture_drifts_slowly() {
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        for (width, height) in [(864.0, 240.0), (1600.0, 340.0)] {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            for (name, size, view) in [("map", vec2(2048.0, 787.0), map_window as fn(Vec2, Rect, f64) -> Rect), ("photo", vec2(1920.0, 1080.0), photo_window)] {
                // (Where a corner of the picture stands in the banner, in points.)
                let corner = |time: f64| { let uv = view(size, rect, time); (Pos2::ZERO - uv.min) / uv.size() * rect.size() };
                let mut before = corner(0.0);
                for tenth in 1..4000 {
                    let time = f64::from(tenth) / 10.0;
                    assert!(whole.expand(1e-4).contains_rect(view(size, rect, time)), "{name} at {time}");
                    let now = corner(time);
                    assert!((now - before).length() < 0.6, "{name}, {width} wide, at {time} s: {} points in a tenth of a second", (now - before).length());
                    before = now;
                }
            }
        }
    }

    #[test]
    fn the_maps_window_keeps_inside_the_picture_and_fills_the_banner() {
        let banner = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 250.0));
        for size in [vec2(1600.0, 1600.0), vec2(1600.0, 400.0), vec2(1600.0, 900.0), vec2(300.0, 1600.0)] {
            for zoom in [1.0, 0.84, 0.5] {
                for pan in [vec2(-1.0, -1.0), Vec2::ZERO, vec2(1.0, 1.0), vec2(0.4, -0.7)] {
                    let uv = window(size, banner, zoom, pan);
                    assert!(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)).expand(1e-4).contains_rect(uv), "{size:?} {zoom} {pan:?}: {uv:?}");
                    // (The banner's shape, in texels.)
                    let texels = vec2(uv.width() * size.x, uv.height() * size.y);
                    assert!((texels.x / texels.y - 4.0).abs() < 0.01, "{size:?}: {texels:?}");
                }
            }
        }
    }
}
