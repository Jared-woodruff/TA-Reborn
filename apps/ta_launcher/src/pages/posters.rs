//! The Play page's ways into the game as posters: tall pictures side by side, each a window on a
//! battlefield of its kind (two armies' columns of light over a pair of islands, a chain of worlds, the
//! night side of one at war), its name along its foot. In a narrow window they are as wide as tall cards,
//! in two rows.
//!
//! The pictures are TA Reborn's own, drawn by its renderers on its own maps and worlds
//! (`tools/launcher/posters.py`; what each shows, in `posters.toml` beside it). They come in a moment
//! after the page: they are unpacked on a thread of their own.
//!
//! Under the pointer a poster comes forward: it brightens and draws nearer, and what it shows shifts a
//! little against the pointer, as a view through a window does. Nothing moves with reduced motion, and
//! nothing by itself.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::text::LayoutJob;
use egui::{Color32, ColorImage, Context, CornerRadius, Id, Mesh, Pos2, Rect, Response, RichText, Sense, Shadow, Shape, Stroke, StrokeKind, TextureFilter, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::t;
use ta_ui::{metal, motion};

use super::deck::{self, Mode};
use crate::theme::*;
use crate::widgets;

/// The space between posters.
pub(super) const GAP: f32 = 12.0;
/// The narrowest a poster is in a row of them all: a longer name would have to be lettered too small.
const NARROWEST: f32 = 122.0;
/// The least height of a poster in a row of them all.
pub(super) const LOWEST: f32 = 126.0;
/// The steel rim round a picture.
const RIM: f32 = 3.0;
/// How long a picture takes to come up out of the dark once it is there (seconds).
const APPEAR: f32 = 0.45;

/// `mode`'s picture, as it was baked.
fn art(mode: Mode) -> &'static [u8] {
    match mode {
        Mode::Tutorial => include_bytes!("../../posters/tutorial.jpg"),
        Mode::Skirmish => include_bytes!("../../posters/skirmish.jpg"),
        Mode::Campaign => include_bytes!("../../posters/campaign.jpg"),
        Mode::Scenarios => include_bytes!("../../posters/scenarios.jpg"),
        Mode::Conquest => include_bytes!("../../posters/conquest.jpg"),
        Mode::Multiplayer => include_bytes!("../../posters/multiplayer.jpg"),
    }
}

const MODES: [Mode; 6] = [Mode::Tutorial, Mode::Skirmish, Mode::Campaign, Mode::Scenarios, Mode::Conquest, Mode::Multiplayer];

/// The world from orbit as the sun comes over it, as the game opens: the sun a little right of the middle, dark
/// sky over the left. For the pages with no map of the player's own to stand on.
const WORLD: &[u8] = include_bytes!("../../posters/orbit.jpg");
/// The same before the dawn.
const NIGHT: &[u8] = include_bytes!("../../posters/night.jpg");

/// The posters' pictures: unpacked the first time they are shown.
#[derive(Default)]
pub(crate) struct Posters {
    job: Option<Receiver<(Mode, ColorImage)>>,
    /// Each with when it came (egui's time).
    shown: Vec<(Mode, TextureHandle, f64)>,
    world: World,
    night: World,
}

/// The world from orbit: unpacked the first time a page asks for it.
#[derive(Default)]
enum World {
    #[default]
    Unasked,
    Coming(Receiver<ColorImage>),
    Here(TextureHandle, f64),
    Lost,
}

impl Posters {
    /// Takes in the pictures unpacked since; asks for them the first time.
    pub(crate) fn poll(&mut self, ctx: &Context) {
        // (A world asked for by what is no longer shown is taken in all the same.)
        if matches!(self.world, World::Coming(_)) { self.world(ctx); }
        if matches!(self.night, World::Coming(_)) { self.night(ctx); }
        if self.job.is_none() && self.shown.is_empty() {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            let spawned = std::thread::Builder::new().name("launcher posters".into()).spawn(move || {
                for mode in MODES {
                    if tx.send((mode, unpack(art(mode)))).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            match spawned {
                Ok(_) => self.job = Some(rx),
                Err(error) => log::warn!("the ways into the game's pictures: {error}"),
            }
        }
        while let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok((mode, image)) => {
                    // (Mipmapped: a small window shows them at a third of their size.)
                    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                    self.shown.push((mode, ctx.load_texture(format!("poster {mode:?}"), image, options), ctx.input(|i| i.time)));
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.job = None,
            }
        }
    }

    /// Still unpacking them (for captures).
    pub(crate) fn loading(&self) -> bool {
        self.job.is_some() || [&self.world, &self.night].iter().any(|world| matches!(world, World::Coming(_)))
    }

    /// The world from orbit, and how far it has come up (0 to 1): asked for the first time a page shows it.
    pub(crate) fn world(&mut self, ctx: &Context) -> Option<(TextureHandle, f32)> {
        self.world.shown(ctx, WORLD, "world from orbit")
    }

    /// The same by night, before the sun has come over the limb.
    pub(super) fn night(&mut self, ctx: &Context) -> Option<(TextureHandle, f32)> {
        self.night.shown(ctx, NIGHT, "world from orbit by night")
    }

    /// `mode`'s picture and how far it has come up (0 to 1).
    pub(super) fn picture(&self, ctx: &Context, mode: Mode) -> Option<(&TextureHandle, f32)> {
        let (_, texture, since) = self.shown.iter().find(|(shown, ..)| *shown == mode)?;
        Some((texture, come(ctx, *since)))
    }
}

impl World {
    /// `picture`, unpacked the first time it is asked for, and how far it has come up.
    fn shown(&mut self, ctx: &Context, picture: &'static [u8], name: &str) -> Option<(TextureHandle, f32)> {
        if let World::Unasked = self {
            let (tx, rx) = channel();
            let wake = ctx.clone();
            let spawned = std::thread::Builder::new().name("launcher orbit".into()).spawn(move || {
                let _ = tx.send(unpack(picture));
                wake.request_repaint();
            });
            *self = spawned.map_or(World::Lost, |_| World::Coming(rx));
        }
        if let World::Coming(rx) = self {
            *self = match rx.try_recv() {
                Ok(image) => World::Here(ctx.load_texture(name, image, TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR }), ctx.input(|i| i.time)),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => World::Lost,
            };
        }
        let World::Here(texture, since) = self else { return None };
        Some((texture.clone(), come(ctx, *since)))
    }
}

/// How far a picture that was there `since` then (egui's time) has come up out of the dark (0 to 1).
pub(super) fn come(ctx: &Context, since: f64) -> f32 {
    let come = if motion::reduced(ctx) { 1.0 } else { motion::progress(ctx.input(|i| i.time), since, APPEAR) };
    if come < 1.0 {
        ctx.request_repaint();
    }
    motion::smooth(come)
}

/// The world from orbit as a picture, unpacked here and now.
pub(super) fn orbit() -> ColorImage {
    unpack(WORLD)
}

fn unpack(picture: &[u8]) -> ColorImage {
    match image::load_from_memory(picture) {
        Ok(picture) => {
            let picture = picture.into_rgb8();
            ColorImage::from_rgb([picture.width() as usize, picture.height() as usize], &picture)
        }
        // (Built in and tested: never.)
        Err(_) => ColorImage::filled([1, 1], INSET),
    }
}

/// How `count` posters stand across `width`: how many a row, and how large each is; a row of them all no
/// taller than `tallest`, what the banner over it leaves of the first screen.
pub(super) fn layout(width: f32, count: usize, tallest: f32) -> (usize, Vec2) {
    let across = |columns: usize| ((width - GAP * (columns - 1) as f32) / columns as f32).floor().max(1.0);
    let whole = across(count.max(1));
    if whole >= NARROWEST {
        // (As a film's poster is, a little squarer.)
        return (count, vec2(whole, (whole * 1.3).clamp(LOWEST, tallest.max(LOWEST)).round()));
    }
    let columns = if width >= 420.0 { 3 } else { 2 };
    let wide = across(columns);
    (columns, vec2(wide, (wide * 0.56).clamp(84.0, 124.0).round()))
}

/// A picture in its frame, as it stands with the pointer (or the keys) on it or not: a window on what it
/// shows, which comes nearer and brightens under the pointer and shifts a little against it.
pub(super) struct Framed {
    /// Where it stands, and its picture inside the frame.
    pub at: Rect,
    pub inside: Rect,
    /// How far it is lit (0 to 1), and whether the pointer or the keys are on it.
    pub hot: f32,
    pub on: bool,
}

impl Framed {
    /// The picture at `rect`, risen and lit as far as `response` has it (or as with the pointer on it, with
    /// `held`: on a button that lies over it), over its shadow.
    pub(super) fn stand(ui: &Ui, rect: Rect, response: &Response, held: bool) -> Framed {
        let ctx = ui.ctx();
        let (enabled, reduced) = (ui.is_enabled(), motion::reduced(ctx));
        let on = enabled && (held || response.hovered() || response.has_focus());
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), on, if reduced { 0.0 } else { 0.2 });
        let down = enabled && response.is_pointer_button_down_on();
        let lift = if reduced { 0.0 } else { 4.0 * motion::smooth(hot) } - if down { 2.0 } else { 0.0 };
        let at = rect.translate(vec2(0.0, -lift));
        let shadow = Shadow { offset: [0, (4.0 + 7.0 * hot) as i8], blur: (10.0 + 14.0 * hot) as u8, spread: 0, color: Color32::from_black_alpha((120.0 + 50.0 * hot) as u8) };
        ui.painter().add(shadow.as_shape(at, CornerRadius::same(3)));
        let inside = at.shrink(RIM + 1.0);
        ui.painter().rect_filled(inside, 0.0, INSET);
        Framed { at, inside, hot, on }
    }

    /// `texture` in the frame, `come` of the way up out of the dark; at rest it has `light` of its light.
    pub(super) fn show(&self, ui: &Ui, response: &Response, texture: &TextureHandle, come: f32, light: f32) {
        self.show_in(ui, response, texture, self.inside, 1.0, self.light(come, light));
    }

    /// The light of a picture in it that has `come` so far up out of the dark, and at rest `light` of its own.
    pub(super) fn light(&self, come: f32, light: f32) -> Color32 {
        Color32::from_gray((255.0 * come * egui::lerp(light..=1.0, self.hot)) as u8)
    }

    /// [`show`](Self::show) in the part `at` of the frame, by this light, going out toward its right from
    /// `whole` of its width on (1: not at all).
    pub(super) fn show_in(&self, ui: &Ui, response: &Response, texture: &TextureHandle, at: Rect, whole: f32, tint: Color32) {
        let lean = if motion::reduced(ui.ctx()) { Vec2::ZERO } else { leaning(ui, response, at, self.on) };
        let uv = deck::window(texture.size_vec2(), at, 0.95 - 0.07 * motion::smooth(self.hot), lean);
        if whole >= 1.0 {
            ui.painter().image(texture.id(), at, uv, tint);
            return;
        }
        let mut mesh = egui::Mesh::with_texture(texture.id());
        const STEPS: u32 = 8;
        for k in 0..=STEPS + 1 {
            // (The first two end what is whole; the light goes out softly at both ends of the rest.)
            let along = if k == 0 { 0.0 } else { whole + (1.0 - whole) * (k - 1) as f32 / STEPS as f32 };
            let colour = tint.gamma_multiply(1.0 - motion::smooth(((along - whole) / (1.0 - whole)).max(0.0)));
            for down in [0.0, 1.0] {
                let place = vec2(along, down);
                mesh.vertices.push(egui::epaint::Vertex { pos: at.min + place * at.size(), uv: uv.min + place * uv.size(), color: colour });
            }
        }
        for k in 0..=STEPS {
            mesh.add_triangle(2 * k, 2 * k + 1, 2 * k + 2);
            mesh.add_triangle(2 * k + 1, 2 * k + 3, 2 * k + 2);
        }
        ui.painter().add(Shape::mesh(mesh));
    }

    /// The frame round it: steel, warming to brass under the pointer; brass from the start on what is
    /// `chosen`. A gleam crosses the picture as the pointer comes. Returns how much brass there is on it.
    pub(super) fn frame(&self, ui: &Ui, response: &Response, chosen: bool) -> f32 {
        let ctx = ui.ctx();
        if ui.is_enabled() && !motion::reduced(ctx) && !motion::still(ctx) {
            crate::library::gleam(ui, response.id, self.inside, self.on);
        }
        self.rim(ui.painter(), chosen)
    }

    /// The frame alone.
    pub(super) fn rim(&self, painter: &egui::Painter, chosen: bool) -> f32 {
        painter.add(metal::bezel(self.inside, RIM, false));
        let brass = if chosen { 1.0 } else { self.hot };
        if brass > 0.01 {
            painter.rect_stroke(self.inside.expand(RIM / 2.0 + 1.0), CornerRadius::same(2), Stroke::new(RIM, AMBER.gamma_multiply(brass)), StrokeKind::Middle);
            painter.rect_stroke(self.inside.expand(0.5), CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha((140.0 * brass) as u8)), StrokeKind::Middle);
        }
        brass
    }
}

/// Whether a poster `size` across has the room for a line on what it is under its name.
pub(super) fn tells(size: Vec2) -> bool {
    size.x >= 172.0 && size.y >= 208.0
}

/// A poster's name, `large` in `room`: on one line, smaller where that asks for it; one too long for that on two, as
/// large as the longest of its words lets them be ("GRA WIELOOSOBOWA").
fn lettered(ui: &Ui, name: &str, large: f32, room: f32) -> std::sync::Arc<egui::Galley> {
    const LEAST: f32 = 0.7;
    let set = |words: &str, size: f32| RichText::new(words).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.0));
    let line = widgets::fitted_galley(ui, |size| set(name, size), large, room, LEAST);
    if !line.elided || name.split_whitespace().nth(1).is_none() {
        return line;
    }
    let size = name.split_whitespace().filter_map(|word| widgets::fitted_galley(ui, |size| set(word, size), large, room, LEAST).job.sections.first().map(|section| section.format.font_id.size)).fold(large, f32::min);
    let two = widgets::wrapped_galley(ui, set(name, size), room);
    if two.rows.len() == 2 { two } else { line }
}

/// A way into the game as a poster `size` across: its picture, its glyph in the corner, its name along
/// the foot and, where there is room ([`tells`]), up to three lines on what it is. `label` and `hint` are
/// translated here. The way to go (`primary`) is framed in brass and has its name on it. Honours
/// `ui.add_enabled_ui(false, …)`.
pub(super) fn poster(ui: &mut Ui, posters: &Posters, mode: Mode, label: &str, hint: &str, size: Vec2, primary: bool) -> Response {
    let enabled = ui.is_enabled();
    // (By its own name, not its place: TUTORIAL is the first of them for a newcomer, and the last after a battle.)
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, Id::new(("launcher_poster", mode as u8)), Sense::click());
    let name = t(label);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), mode.sound());
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter().clone();
    let framed = Framed::stand(ui, rect, &response, false);
    let (inside, hot) = (framed.inside, framed.hot);
    if let Some((texture, come)) = posters.picture(ui.ctx(), mode) {
        framed.show(ui, &response, texture, come, 0.77);
    }
    // Shade at its foot, for its name, and a little in the corner of the glyph.
    let told = tells(size).then(|| {
        let mut job = LayoutJob::simple(t(hint).to_string(), body(12.5), TEXT, inside.width() - 24.0);
        job.wrap.max_rows = 3;
        job.wrap.break_anywhere = false;
        ui.painter().layout_job(job)
    });
    let large = if size.x >= 190.0 { 18.0 } else if size.x >= 150.0 { 15.5 } else { 14.0 };
    let title = lettered(ui, name, large, inside.width() - 20.0);
    let words = title.size().y + told.as_ref().map_or(0.0, |told| 3.0 + told.size().y);
    painter.add(foot_shade(inside, inside.max.y - words - 14.0));
    let corner = Rect::from_min_size(inside.min, inside.size() * vec2(1.0, 0.24));
    painter.add(metal::vgrad(corner, Color32::from_black_alpha(96), Color32::TRANSPARENT));
    let brass = framed.frame(ui, &response, primary);

    // The glyph in the corner, on dark glass.
    let radius = if size.x >= 190.0 { 15.0 } else { 12.5 };
    let glyph = inside.min + Vec2::splat(radius + 8.0);
    painter.circle_filled(glyph, radius, Color32::from_black_alpha(150));
    painter.circle_stroke(glyph, radius, Stroke::new(1.0, Color32::from_white_alpha(38).lerp_to_gamma(AMBER, brass)));
    deck::paint_mode_glyph(&painter, mode, glyph, radius / 19.0, CREAM.lerp_to_gamma(AMBER_BRIGHT, brass));

    // Its name, and what it is.
    let at = pos2(inside.min.x + 12.0, inside.max.y - 10.0 - words);
    let ink = if primary { AMBER_BRIGHT } else { CREAM.lerp_to_gamma(TEXT_BRIGHT, hot) };
    painter.galley_with_override_text_color(at + vec2(1.0, 1.0), title.clone(), Color32::from_black_alpha(220));
    painter.galley(at, title.clone(), ink);
    if let Some(told) = told {
        painter.galley(pos2(at.x, at.y + title.size().y + 3.0), told, TEXT);
    }
    widgets::focus_ring(ui, &response, framed.at);
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// How far the view through a poster leans against the pointer (each axis -1 to 1), easing after it.
pub(super) fn leaning(ui: &Ui, response: &Response, inside: Rect, on: bool) -> Vec2 {
    let key = response.id.with("lean");
    let target = match response.hover_pos().filter(|_| on) {
        Some(at) => ((at - inside.center()) / (inside.size() * 0.5)).clamp(Vec2::splat(-1.0), Vec2::splat(1.0)),
        None => Vec2::ZERO,
    };
    let was: Vec2 = ui.data(|d| d.get_temp(key)).unwrap_or(Vec2::ZERO);
    if was == target {
        return was;
    }
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let mut lean = was + (target - was) * (1.0 - (-dt * 9.0).exp());
    if (lean - target).length() < 0.004 {
        lean = target;
    }
    ui.data_mut(|d| d.insert_temp(key, lean));
    ui.ctx().request_repaint();
    lean
}

/// The shade a picture's words stand on: whole from `top` to the foot of `rect`, easing to nothing above.
pub(super) fn foot_shade(rect: Rect, top: f32) -> Shape {
    const DARK: f32 = 206.0;
    const STEPS: usize = 8;
    let rise = (rect.height() * 0.30).max(24.0);
    let mut stops: Vec<(f32, f32)> = (0..=STEPS)
        .map(|k| {
            let x = k as f32 / STEPS as f32;
            (top - rise * (1.0 - x), x * x * (3.0 - 2.0 * x))
        })
        .filter(|&(y, _)| y >= rect.min.y)
        .collect();
    stops.push((rect.max.y, 1.0));
    let mut mesh = Mesh::default();
    for (k, &(y, share)) in stops.iter().enumerate() {
        let colour = Color32::from_rgba_unmultiplied(5, 6, 9, (DARK * share) as u8);
        mesh.colored_vertex(Pos2::new(rect.min.x, y), colour);
        mesh.colored_vertex(Pos2::new(rect.max.x, y), colour);
        if k > 0 {
            let a = 2 * (k as u32 - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every way into the game has its picture, each of them a poster, none alike.
    #[test]
    fn every_way_in_has_a_picture_of_its_own() {
        let pictures: Vec<image::RgbImage> = MODES.iter().map(|&mode| image::load_from_memory(art(mode)).unwrap_or_else(|e| panic!("{mode:?}: {e}")).into_rgb8()).collect();
        for (mode, picture) in MODES.iter().zip(&pictures) {
            let (w, h) = picture.dimensions();
            assert!(w >= 480 && (1.2..1.35).contains(&(h as f32 / w as f32)), "{mode:?}: {w} × {h}");
            // (A picture, not a dark plate: some of it is bright, and it is not all of one colour.)
            let bright = picture.pixels().filter(|p| p.0.iter().any(|&c| c > 150)).count();
            assert!(bright * 200 > (w * h) as usize, "{mode:?} is dark: {bright} of {}", w * h);
        }
        for (k, a) in pictures.iter().enumerate() {
            assert!(pictures[..k].iter().all(|b| a.as_raw() != b.as_raw()), "{:?} is another's", MODES[k]);
        }
        // (And the world from orbit: wide, and dark where words go over it.)
        let world = image::load_from_memory(WORLD).expect("the world from orbit").into_luma8();
        let (w, h) = world.dimensions();
        assert!(w >= 1600 && w > 2 * h, "{w} × {h}");
        let of = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
            let n = (x.len() * y.len()) as f32;
            y.flat_map(|y| x.clone().map(move |x| (x, y))).map(|(x, y)| f32::from(world.get_pixel(x, y).0[0])).sum::<f32>() / n
        };
        assert!(of(0..w / 3, 0..h / 2) < 40.0 && of(w / 2..w * 2 / 3, h / 3..h * 2 / 3) > 60.0);
        // (By night the same place, without its sun.)
        let night = image::load_from_memory(NIGHT).expect("the world by night").into_luma8();
        assert_eq!(night.dimensions(), (w, h));
        let lights = |picture: &image::GrayImage| picture.pixels().filter(|p| p.0[0] > 235).count();
        assert!(lights(&night) * 4 < lights(&world), "{} lights by night, {} by day", lights(&night), lights(&world));
    }

    /// A name too long for a poster's line stands on two of them, whole; one that fits smaller stays on one.
    #[test]
    fn a_long_name_goes_on_two_lines() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for (name, room, lines) in [("SKIRMISH", 110.0, 1), ("MULTIPLAYER", 104.0, 1), ("GRA WIELOOSOBOWA", 104.0, 2), ("GRA WIELOOSOBOWA", 220.0, 1)] {
                let set = lettered(ui, name, 15.5, room);
                assert!(!set.elided && set.rows.len() == lines && set.size().x <= room, "{name} in {room}: {} lines, {:?}", set.rows.len(), set.size());
            }
            // (Words that no line has room for are cut, on one.)
            assert!(lettered(ui, "DONAUDAMPFSCHIFFFAHRTSGESELLSCHAFT", 15.5, 104.0).elided);
        });
        output.textures_delta.clear();
    }

    /// A row of them all where each has the room for its name; else cards, three or two across; and
    /// never taller than the first screen has room for.
    #[test]
    fn the_posters_fit_every_window() {
        for (width, tallest, columns) in [(1320.0, 290.0, 6), (848.0, 190.0, 6), (848.0, 40.0, 6), (690.0, 128.0, 3), (400.0, 128.0, 2), (2300.0, 570.0, 6)] {
            let (across, size) = layout(width, 6, tallest);
            assert_eq!(across, columns, "{width} wide");
            assert!(across as f32 * size.x + GAP * (across - 1) as f32 <= width, "{width}: {size:?}");
            assert!(size.y <= tallest.max(LOWEST) && size.y >= 84.0, "{width}: {size:?}");
        }
        assert!(tells(layout(1320.0, 6, 290.0).1) && !tells(layout(848.0, 6, 190.0).1));
    }

    /// Drawn, chosen by a click and by Enter, and read out by name; one that is not available does
    /// nothing.
    #[test]
    fn a_poster_is_a_button() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let posters = Posters::default();
        let run = |enabled: bool, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))), events, ..Default::default() };
            let mut clicked = false;
            ctx.run_ui(input, |ui| {
                clicked |= ui.add_enabled_ui(enabled, |ui| poster(ui, &posters, Mode::Skirmish, "SKIRMISH", "Choose a map", vec2(200.0, 250.0), false)).inner.clicked();
            }).drop_without_applying_deltas();
            clicked
        };
        let press = |pressed: bool| egui::Event::PointerButton { pos: pos2(80.0, 90.0), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for enabled in [true, false] {
            run(enabled, vec![egui::Event::PointerMoved(pos2(80.0, 90.0))]);
            run(enabled, vec![press(true)]);
            assert_eq!(run(enabled, vec![press(false)]), enabled);
        }
    }

    // ---- Baking them ---------------------------------------------------------------------------

    /// `tools/launcher/posters.toml`.
    #[derive(serde::Deserialize)]
    struct Scenes {
        table: Vec<Scene>,
    }

    #[derive(serde::Deserialize)]
    struct Scene {
        name: String,
        map: String,
        turn: f32,
        tip: f32,
        away: f32,
        tall: f32,
        #[serde(default = "middle")]
        at: [f32; 3],
        #[serde(default)]
        shift: [f32; 2],
        #[serde(default = "one")]
        night: f32,
        #[serde(default)]
        lit: f32,
        #[serde(default = "one")]
        columns: f32,
        #[serde(default)]
        wave: f32,
        #[serde(default)]
        time: f32,
        starts: Vec<(f32, f32, String, f32)>,
    }

    fn one() -> f32 {
        1.0
    }

    fn middle() -> [f32; 3] {
        [0.0, 0.1, 0.0]
    }

    /// The posters on the war room's table, drawn into `TA_POSTERS_OUT` at `TA_POSTERS_SIZE` (twice
    /// what is shipped: `tools/launcher/posters.py` makes the pictures of them); `TA_POSTERS_ONLY=a,b`.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game (its palette)"]
    fn bake_the_table_posters() {
        use std::sync::Arc;
        use ta_render::sand_table::{Gathering, Shot, Sight, Start};

        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let Some(out) = std::env::var_os("TA_POSTERS_OUT").map(std::path::PathBuf::from) else { return };
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let scenes: Scenes = toml::from_str(&std::fs::read_to_string(var("TA_POSTERS", &here.join("../../tools/launcher/posters.toml").to_string_lossy())).unwrap()).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let (w, h) = var("TA_POSTERS_SIZE", "1280x1600").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        let only = var("TA_POSTERS_ONLY", "");
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(std::path::Path::new(&var("TA_REBORN_GAME_DIR", "C:/GOG Games/Total Annihilation")), "base").unwrap();
        vfs.mount_mod_dir(&ta_vfs::builtin_dir().unwrap(), ta_vfs::BUILTIN_LAYER).unwrap();
        let palette = ta_formats::image::Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let mut studio = ta_render::table_studio::TableStudio::new().unwrap();
        for scene in scenes.table.iter().filter(|s| only.is_empty() || only.split(',').any(|name| name == s.name)) {
            // (The land alone: its trees and rocks would be painted in the original game's colours. Lava
            // where the map says so.)
            let map = ta_formats::tnt::TntMap::parse(&vfs.read(&format!("maps/{}.tnt", scene.map)).unwrap()).unwrap();
            let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&vfs.read(&format!("maps/{}.ota", scene.map)).unwrap()));
            let fluid = |painted| if info.lava_world && painted == ta_render::Fluid::Water { ta_render::Fluid::Lava } else { painted };
            let ground = Arc::new(ta_render::sand_table::Ground::read(&map, &palette, fluid, &[]));
            let shot = Shot { turn: scene.turn.to_radians(), tip: scene.tip.to_radians(), at: scene.at.into(), away: scene.away, tall: scene.tall, shift: scene.shift.into() };
            let sight = Sight::through(&ground, shot, 1.0, (w as f32, h as f32));
            // (Where a column's foot stands in the picture: the place of the land seen there.)
            let (across, down) = ground.shape.area;
            const FINE: usize = 400;
            let places: Vec<((f32, f32), (f32, f32))> = (0..FINE * FINE).filter_map(|k| {
                let at = ((k % FINE) as f32 + 0.5, (k / FINE) as f32 + 0.5);
                let at = (at.0 / FINE as f32 * across, at.1 / FINE as f32 * down);
                sight.ahead(at.0, at.1, 0.0).map(|(x, y)| ((x / w as f32, y / h as f32), at))
            }).collect();
            let starts: Vec<Start> = scene.starts.iter().map(|(x, y, colour, bright)| {
                let colour = match colour.as_str() {
                    "arm" => [0.03, 0.13, 1.0],
                    "core" => [1.0, 0.05, 0.02],
                    "gold" => [1.0, 0.52, 0.08],
                    "green" => [0.10, 0.85, 0.16],
                    "white" => [0.8, 0.8, 0.8],
                    other => panic!("{}: no colour {other}", scene.name),
                };
                let off = |seen: &(f32, f32)| (seen.0 - x).powi(2) + ((seen.1 - y) * 1.25).powi(2);
                let at = places.iter().min_by(|a, b| off(&a.0).total_cmp(&off(&b.0))).unwrap().1;
                Start { at, colour, bright: *bright }
            }).collect();
            let mut gathering = Gathering::new(&ground, &starts);
            (gathering.night, gathering.lit, gathering.columns, gathering.wave) = (scene.night, scene.lit, scene.columns, scene.wave);
            let picture = studio.draw(&ground, &sight, Some(&gathering), (w, h), scene.time).unwrap();
            image::save_buffer(out.join(format!("{}.png", scene.name)), &picture.rgba, w, h, image::ExtendedColorType::Rgba8).unwrap();
            println!("{}: {}", scene.name, scene.map);
        }
    }
}
