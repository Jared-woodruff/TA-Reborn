//! What the Play page's banner is made of: its flat picture, where it has no land in relief
//! (`super::land`; in the clear beside the words, softened behind them, drifting slowly, a map
//! swept by a radar's scan that lights the contacts it passes); the battles a press away under
//! PLAY, each with its map's picture; and the glyph of each way into the game.
//!
//! Everything here moves on the launcher's ambient clock ([`crate::app::LauncherApp::ambient`]),
//! which stands still (and so draws nothing more) while the window is in the background, under
//! reduced motion, or after a minute with no one at it: the banner then holds where it was, with
//! no jump back to a resting pose.

use std::f64::consts::TAU;

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shadow, Shape, Stroke, TextureHandle, TextureId, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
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
pub(super) fn window(size: Vec2, rect: Rect, zoom: f32, pan: Vec2) -> Rect {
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

/// What stands behind the words, as shares from one side of the picture `rect` to the other: each
/// a place across it and how much of it there is, whole as far as the words `reach`, then thinning
/// to nothing along an eased curve, so that no edge shows however bright the picture.
fn veil(rect: Rect, reach: f32) -> Vec<(f32, f32)> {
    let (from, to, feather) = (rect.min.x, rect.max.x, (rect.width() * 0.14).clamp(90.0, 240.0));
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
fn veiled(rect: Rect, reach: f32, texture: TextureId, uv: Rect, colour: impl Fn(f32) -> Color32) -> Shape {
    let mut mesh = Mesh::with_texture(texture);
    for (k, (at, share)) in veil(rect, reach).into_iter().enumerate() {
        mesh.vertices.extend([pos2(at, rect.min.y), pos2(at, rect.max.y)].map(|pos| Vertex { pos, uv: uv.min + (pos - rect.min) / rect.size() * uv.size(), color: colour(share) }));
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
pub(super) fn softened(rect: Rect, reach: f32, soft: &TextureHandle, uv: Rect) -> Shape {
    veiled(rect, reach, soft.id(), uv, |share| Color32::WHITE.gamma_multiply(share))
}

/// A shade over a picture behind the words that stand on it as far as `reach`: black of this alpha
/// (`dark`), thinning to nothing after them as what a picture is softened with does.
pub(super) fn shaded(rect: Rect, reach: f32, dark: u8) -> Shape {
    let white = Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV);
    veiled(rect, reach, TextureId::default(), white, |share| Color32::from_black_alpha((f32::from(dark) * share) as u8))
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
    pub(super) fn sound(self) -> ta_ui::sound::UiSound {
        use ta_ui::sound::UiSound;
        match self {
            Mode::Skirmish => UiSound::Skirmish,
            Mode::Multiplayer => UiSound::Multiplayer,
            _ => UiSound::BigButton,
        }
    }
}

/// The body of a tile laid out at `rect`: its slab over its shadow, risen a little and lit as far as
/// the pointer or the keys are on it, a gleam crossing it as they come and a brass rule opening along
/// its foot. Where it stands now, how lit it is and whether it is held down.
fn tile_body(ui: &Ui, response: &Response, rect: Rect) -> (Rect, f32, bool) {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let hot = ctx.animate_bool_with_time(response.id.with("hot"), enabled && (response.hovered() || response.has_focus()), 0.14);
    let down = enabled && response.is_pointer_button_down_on();
    let lift = if ta_ui::motion::reduced(&ctx) { 0.0 } else { 2.0 * hot } - if down { 1.0 } else { 0.0 };
    let r = rect.translate(vec2(0.0, -lift));
    // (Unavailable, egui fades it with the rest of what is disabled.)
    let painter = ui.painter();
    painter.add(Shadow { offset: [0, (3.0 + 4.0 * hot) as i8], blur: (8.0 + 10.0 * hot) as u8, spread: 0, color: Color32::from_black_alpha((105.0 + 50.0 * hot) as u8) }.as_shape(r, CornerRadius::same(3)));
    painter.add(metal::slab(&ctx, r, Slab::Slot, hot, down));
    painter.add(metal::grime_over(&ctx, r.shrink(1.0), 0.6));
    // (The rim warms to brass under the pointer.)
    painter.rect_stroke(r.shrink(0.5), CornerRadius::same(2), Stroke::new(1.0, LINE.lerp_to_gamma(AMBER_DIM, hot)), egui::StrokeKind::Inside);
    // A gleam crosses it as the pointer comes, as it does the libraries' cards.
    if enabled && !ta_ui::motion::reduced(&ctx) && !ta_ui::motion::still(&ctx) {
        crate::library::gleam(ui, response.id, r.shrink(2.0), response.hovered() || response.has_focus());
    }
    // The brass rule along its foot, opening from the middle.
    if hot > 0.01 {
        let half = (r.width() - 16.0) * 0.5 * hot;
        let y = r.max.y - 2.5;
        painter.line_segment([pos2(r.center().x - half, y), pos2(r.center().x + half, y)], Stroke::new(2.0, AMBER.gamma_multiply(0.9)));
    }
    (r, hot, down)
}

/// The height of a [`way_tile`].
pub(super) const WAY_TILE: f32 = 50.0;

/// What a tile under the Play button leads to: what it is (translated), its map's (or mission's) name,
/// and what more there is to say of it (the fullest first: what there is room for is said).
pub(super) struct Way<'a> {
    pub caption: &'a str,
    pub name: &'a str,
    pub details: Vec<String>,
    pub face: Face<'a>,
    /// On with a battle under way (a triangle), not a new one (crossed blades).
    pub on: bool,
}

/// What such a tile has in its well.
pub(super) enum Face<'a> {
    /// Its map, whole; none while it is being drawn.
    Map(Option<&'a TextureHandle>),
    /// A mode's glyph over its poster's picture, where there is no map to draw; the glyph alone before the
    /// picture is there.
    Mode(Mode, Option<&'a TextureHandle>),
}

/// A way into a battle as a tile `width` across under the Play button: a picture of the whole map, what
/// it is and the map's name, and what a press does. Honours `ui.add_enabled_ui(false, …)`.
pub(super) fn way_tile(ui: &mut Ui, way: &Way, width: f32) -> Response {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(vec2(width, WAY_TILE), Sense::click());
    let named = [way.caption, way.name].into_iter().chain(way.details.first().map(String::as_str)).collect::<Vec<_>>().join(" · ");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &named));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (r, hot, down) = tile_body(ui, &response, rect);
    let painter = ui.painter().clone();
    let down_by = if down { vec2(0.0, 1.0) } else { Vec2::ZERO };
    // The map in its well, the well as wide as the map's own shape has it, between a square and
    // twice as wide.
    let shape = match way.face {
        Face::Map(Some(picture)) => (picture.size_vec2().x / picture.size_vec2().y.max(1.0)).clamp(1.0, 1.9),
        _ => 1.3,
    };
    let tall = r.height() - 12.0;
    let well = Rect::from_min_size(r.min + vec2(6.0, 6.0) + down_by, vec2((tall * shape).round(), tall));
    match way.face {
        Face::Map(picture) => crate::library::picture(ui, well, picture, false),
        Face::Mode(mode, picture) => {
            painter.add(metal::well(well, Color32::from_rgb(9, 10, 8)));
            if let Some(picture) = picture {
                let inner = well.shrink(2.0);
                painter.image(picture.id(), inner, window(picture.size_vec2(), inner, 0.8, vec2(0.0, 0.2)), Color32::from_gray(150));
                painter.rect_stroke(inner, 1.0, Stroke::new(1.0, Color32::from_black_alpha(110)), egui::StrokeKind::Inside);
            }
            paint_mode_glyph(&painter, mode, well.center(), 0.9, if picture.is_some() { TEXT_BRIGHT } else { STEEL }.lerp_to_gamma(AMBER_BRIGHT, hot));
        }
    }
    // The glyph at its right, lit with it.
    let glyph = pos2(r.max.x - 22.0, r.center().y) + down_by;
    if hot > 0.01 {
        widgets::soft_glow(&painter, glyph, 0.0, 17.0, AMBER.gamma_multiply(0.22 * hot));
    }
    let ink = STEEL.lerp_to_gamma(AMBER_BRIGHT, hot);
    if way.on {
        painter.add(Shape::convex_polygon([(-5.5, -7.5), (8.0, 0.0), (-5.5, 7.5)].map(|(x, y)| glyph + vec2(x, y)).to_vec(), ink, Stroke::NONE));
    } else {
        paint_mode_glyph(&painter, Mode::Skirmish, glyph, 0.82, ink);
    }
    // What it is and how things stand there, and its name.
    let left = well.max.x + 10.0;
    let room = (glyph.x - 14.0 - left).max(1.0);
    let small = |text: &str| widgets::fitted_galley(ui, |size| egui::RichText::new(text).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)), 10.5, room, 0.8);
    let caption = small(way.caption);
    let detail = way.details.iter().map(|detail| ui.painter().layout_no_wrap(detail.clone(), body(11.5), STEEL)).find(|detail| caption.size().x + 10.0 + detail.size().x <= room);
    let title = widgets::fitted_galley(ui, |size| egui::RichText::new(way.name).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.4)), 15.0, room, 0.75);
    let top = r.center().y - (caption.size().y + title.size().y) / 2.0 + down_by.y;
    let title_pos = pos2(left, top + caption.size().y);
    if let Some(detail) = detail {
        painter.galley(pos2(left + room - detail.size().x, top + (caption.size().y - detail.size().y) / 2.0), detail, STEEL);
    }
    painter.galley(pos2(left, top), caption, (if way.on { AMBER } else { STEEL }).lerp_to_gamma(AMBER_BRIGHT, hot));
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
    /// the picture: whole as far as the words reach, never more of it further on, no step of it a
    /// jump, and gone before the picture's far side where the words leave the room.
    #[test]
    fn the_veil_behind_the_banners_words_fades_out_without_an_edge() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(1200.0, 420.0));
        for (reach, end, gone) in [(500.0, 500.0, true), (1150.0, 1150.0, false), (-40.0, 11.0, true), (4000.0, 1210.0, false)] {
            let stops = veil(rect, reach);
            assert_eq!((stops[0], stops.last().unwrap().0), ((rect.min.x, 1.0), rect.max.x), "from side to side: {reach}");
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
