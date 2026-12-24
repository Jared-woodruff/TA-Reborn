//! The head of the About page: the emblem, cast large (`crate::foundry`), stands between whoever looks and the
//! sun as that comes over the world from orbit, its light breaking round the metal's edge. The pointer leans out
//! past the emblem, which is near, to the sun, which is far, or behind it; it turns the metal, and brings a lamp
//! along. The game's name beside it is in the steel of the title screen. Along the foot, a strip of steel for
//! what the page has to say of this version.
//!
//! The first time the page is opened the emblem is poured, and the day breaks behind it; a press on it pours it
//! again. Later it is there. Nothing moves with reduced motion, nor by itself once it has come.

use std::f32::consts::{FRAC_PI_3, PI, TAU};
use std::sync::Arc;

use egui::{Color32, Galley, Mesh, Painter, Pos2, Rect, Sense, Shape, TextureHandle, Ui, Vec2, pos2, vec2};
use glam::Vec3;
use ta_ui::{metal, motion};

use super::deck;
use crate::foundry::{self, EMBLEM_MOULD, Foundry, Piece, Stance};
use crate::theme::*;

/// The plate's pipes.
const PIPE: f32 = 4.0;
/// Where the sun is on the world's picture: its share of the way across and down.
const SUN: Vec2 = vec2(0.5813, 0.5516);
/// How far the view of the sky leans with the pointer, each way (shares of the picture), and how far the emblem
/// goes the other way, being near (points).
const LEAN: f32 = 0.006;
const NEAR: Vec2 = vec2(15.0, 6.0);
/// Room for the words beside the emblem from this width of the plate on; else they stand over it.
const BESIDE: f32 = 440.0;
/// The emblem's flanks are this far from its middle, in parts of its cell.
const FLANK: f32 = EMBLEM_MOULD.1 * 0.866;
/// The sun's light, and what the air makes of it.
const PALE: [f32; 3] = [255.0, 240.0, 212.0];
const WARM: [f32; 3] = [255.0, 168.0, 78.0];

/// Where everything is on the plate, from its upper left corner.
#[derive(Clone, Debug)]
struct Plan {
    size: Vec2,
    picture: Rect,
    words: Rect,
    /// How large the game's name is lettered there.
    title: f32,
    /// The emblem's cell, and where the sun stands behind it with the pointer elsewhere.
    emblem: Rect,
    sun: Pos2,
    strip: Rect,
}

impl Plan {
    /// A plate `width` across, its picture as tall as a page `tall` has room for, its words and what is on its
    /// strip as tall as they were the frame before.
    fn of(width: f32, tall: f32, words: f32, strip: f32) -> Plan {
        let inset = metal::pipe_inset(PIPE);
        let across = (width - 2.0 * inset).max(1.0);
        let pad = if across >= 760.0 { 28.0 } else { 18.0 };
        let (high, words, emblem) = if width >= BESIDE {
            let high = (tall * 0.55).clamp(196.0, (across * 0.44).clamp(196.0, 560.0)).max(words + 2.0 * space::L).round();
            let cell = (high * 0.92).min(across * 0.34).min(440.0).floor();
            let middle = pos2(inset + across * 0.765, inset + high * 0.5);
            let emblem = Rect::from_center_size(middle, Vec2::splat(cell));
            let top = (middle.y - words / 2.0).max(inset + space::L);
            (high, Rect::from_min_max(pos2(inset + pad, top.round()), pos2((middle.x - cell * FLANK - 26.0).floor(), inset + high - space::S)), emblem)
        } else {
            let cell = (across * 0.52).clamp(120.0, 220.0).floor();
            let words = Rect::from_min_size(pos2(inset + pad, inset + pad), vec2((across - 2.0 * pad).max(1.0), words.max(1.0)));
            let emblem = Rect::from_min_size(pos2(inset + (across - cell) / 2.0, words.max.y + space::S), Vec2::splat(cell));
            (emblem.max.y + space::S - inset, words, emblem)
        };
        let picture = Rect::from_min_size(pos2(inset, inset), vec2(across, high));
        let strip = Rect::from_min_size(pos2(inset + space::L, picture.max.y + PIPE + 2.0 + space::S), vec2((across - 2.0 * space::L).max(1.0), strip));
        Plan {
            size: vec2(width, strip.max.y + space::S + inset),
            // (A little out from behind it, above its middle.)
            sun: emblem.center() + vec2(-emblem.width() * FLANK - 3.0, -emblem.height() * 0.05),
            title: (words.width() * 0.118).clamp(30.0, 74.0),
            picture, words, emblem, strip,
        }
    }

    /// Where the seam over the strip is.
    fn seam(&self) -> f32 {
        self.picture.max.y + PIPE / 2.0 + 1.0
    }
}

/// The part of the world's picture (`size` texels) seen in `at` with its sun at `sun` there: as much of it as can
/// be, with room left to `lean` (-1 to 1 each way).
fn sky(size: Vec2, at: Rect, sun: Pos2, lean: Vec2) -> Rect {
    let (shape, whole) = (at.width() / at.height().max(1.0), size.x / size.y.max(1.0));
    let whole = if whole > shape { vec2(shape / whole, 1.0) } else { vec2(1.0, whole / shape) };
    let share = ((sun - at.min) / at.size()).clamp(Vec2::splat(0.02), Vec2::splat(0.98));
    let most = [(SUN.x - LEAN) / (share.x * whole.x), (1.0 - SUN.x - LEAN) / ((1.0 - share.x) * whole.x), (SUN.y - LEAN) / (share.y * whole.y), (1.0 - SUN.y - LEAN) / ((1.0 - share.y) * whole.y)]
        .into_iter().fold(1.0, f32::min);
    let seen = whole * most;
    Rect::from_min_size((SUN - share * seen + lean * LEAN).to_pos2(), seen)
}

/// How far the day has broken (each 0 to 1): how much of the emblem is poured, and how much light there is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    cast: f32,
    day: f32,
}

impl Moment {
    const OVER: Moment = Moment { cast: 1.0, day: 1.0 };

    /// `t` seconds after it began: with the emblem poured (`pours`), the day breaks as that is done.
    fn of(t: f32, pours: bool) -> Moment {
        let part = |from: f32, long: f32| motion::clamp01((t - from) / long);
        if pours {
            Moment { cast: motion::in_out_cubic(part(0.05, 1.0)), day: motion::smooth(part(0.90, 0.75)) }
        } else {
            Moment { cast: 1.0, day: motion::smooth(part(0.0, 0.4)) }
        }
    }
}

/// What the head keeps between frames.
#[derive(Default)]
pub(crate) struct Dawn {
    /// The frame it was drawn in last; when it was asked for then, and since when there has been something of it
    /// to see (egui's time).
    drawn: u64,
    asked: f64,
    since: Option<f64>,
    /// The emblem has been poured.
    poured: bool,
    /// How tall its words were, and what is on its strip.
    words: f32,
    strip: f32,
}

/// Where the page's own parts go on the head, and how the light is on them.
pub(super) struct Places {
    pub words: Rect,
    /// How large the game's name is lettered.
    pub title: f32,
    pub strip: Rect,
    /// How far the words have come (0 to 1).
    pub come: f32,
    /// How the lettering is turned to the light (-1 to 1), and how far the day's first light has crossed it, from
    /// the sun's side (0 to 1; over at both).
    pub tilt: f32,
    pub gleam: f32,
}

impl Dawn {
    /// The head across the room there is, on a page `tall`: all of it but its words and what is on its strip.
    /// `settled`: as it stands once everything has come (a capture's).
    pub(super) fn show(&mut self, ui: &mut Ui, foundry: &mut Foundry, world: Option<&(TextureHandle, f32)>, tall: f32, settled: bool) -> Places {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let plan = Plan::of(ui.available_width(), tall, self.words, self.strip.max(34.0));
        let (rect, head) = ui.allocate_exact_size(plan.size, Sense::hover());
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let moves = !settled && !motion::still(&ctx) && !motion::reduced(&ctx);

        // How far it has come: from when there is something to see on, or from soon at the latest.
        const PATIENCE: f64 = 1.0;
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame || self.drawn == 0 {
            (self.asked, self.since) = (now, None);
        }
        self.drawn = frame;
        if self.since.is_none() && (now - self.asked > PATIENCE || (world.is_some() && foundry.stands(Piece::Emblem))) {
            self.since = Some(now);
        }
        let emblem = place(plan.emblem);
        if moves && self.poured && ui.interact(emblem.shrink(emblem.width() * 0.1), head.id.with("emblem"), Sense::CLICK).clicked() {
            (self.poured, self.since) = (false, Some(now));
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::BigButton);
        }
        let moment = if moves { Moment::of(self.since.map_or(0.0, |since| (now - since) as f32), !self.poured) } else { Moment::OVER };
        // (The words are there at once: they wait for nothing.)
        let words = if moves { motion::progress(now, self.asked, 0.25) } else { 1.0 };
        if moment == Moment::OVER {
            self.poured = true;
        }
        if moment != Moment::OVER || words < 1.0 {
            ctx.request_repaint();
        }
        let places = |tilt: f32| Places {
            words: place(plan.words),
            title: plan.title,
            strip: place(plan.strip),
            come: motion::out_cubic(words),
            tilt,
            gleam: if self.poured { 1.0 } else { motion::clamp01((moment.day - 0.15) / 0.85) },
        };
        if !ui.is_rect_visible(rect) {
            return places(0.0);
        }

        // The pointer turns the emblem; and the view leans after it, what is near against what is far.
        let stance = foundry::follows(ui, head.id.with("stance"), emblem, rect);
        let lean = vec2(stance.right / 0.44, stance.down / 0.30);
        let near = emblem.translate(-lean * NEAR);
        let painter = ui.painter().clone();
        painter.rect_filled(rect.shrink(metal::pipe_inset(PIPE) - 1.0), 0.0, INSET);
        let picture = place(plan.picture);
        let inside = painter.with_clip_rect(painter.clip_rect().intersect(picture));
        let mut sun = rect.min + plan.sun.to_vec2();
        if let Some((texture, come)) = world {
            let uv = sky(texture.size_vec2(), picture, sun, lean);
            inside.image(texture.id(), picture, uv, Color32::from_gray((255.0 * come * egui::lerp(0.42..=1.0, moment.day)) as u8));
            sun = picture.min + (SUN.to_pos2() - uv.min) / uv.size() * picture.size();
        }
        inside.add(deck::shaded(picture, picture.min.x + (plan.words.max.x - plan.picture.min.x) * 0.8, 120));

        // The sun: as bright as there is of it past the emblem's flank, most as it breaks out there.
        let cell = near.width();
        let out = motion::smooth(motion::clamp01((near.center().x - cell * FLANK + 9.0 - sun.x) / 18.0));
        let breaks = if self.poured || motion::reduced_flashes(&ctx) { 0.0 } else { (moment.day * PI).sin() };
        let power = moment.day * (0.40 + 0.60 * out) * (1.0 + 0.5 * breaks);
        light(&inside, sun, cell * 1.15, added(WARM, 0.34 * power));
        light(&inside, sun, cell * 0.44, added(PALE, 0.62 * power));
        rays(&inside, sun, cell * (0.75 + 0.30 * breaks), added(WARM, 0.42 * power * (0.25 + 0.75 * out)));
        streak(&inside, sun, picture.width() * 0.46, added(PALE, 0.34 * power * out));
        // The glow of the metal while it runs.
        let runs = if moment.cast < 1.0 { (moment.cast * PI).sin() } else { 0.0 };
        if runs > 0.0 {
            let level = near.min.y + cell * (EMBLEM_MOULD.0 + EMBLEM_MOULD.1 * (1.0 - 2.0 * moment.cast));
            light(&inside, pos2(near.center().x, level), cell * 0.62, added([255.0, 126.0, 34.0], 0.40 * runs));
        }

        // The emblem, its flank toward the sun lit by it, and that light over its edge.
        let low = Vec3::new(-0.94, -0.16, -0.30) * (moment.day * (0.45 + 0.75 * out));
        let from_side = if moves && self.poured { self.since.map_or(1.0, |since| motion::out_back(motion::progress(now, since, 0.45), 1.0)) } else { 1.0 };
        let stance = Stance { right: stance.right - 0.8 * (1.0 - from_side), low, ..stance };
        foundry.paint(ui, &inside, near, Piece::Emblem, stance, moment.cast, 1.0);
        // (Poured, it goes dark until the day comes.)
        let dusk = moment.cast * (1.0 - moment.day);
        if dusk > 0.0 && foundry.stands(Piece::Emblem) {
            let seen = foundry::seen_at(near, stance, 0.0);
            let outline = (0..6).map(|k| seen(Vec2::splat(0.5) + corner(k) * 1.01)).collect();
            inside.add(Shape::convex_polygon(outline, Color32::from_black_alpha((118.0 * dusk) as u8), egui::Stroke::NONE));
        }
        rim(&inside, near, stance, sun, power);
        light(&inside, sun, cell * 0.30, added(PALE, 0.34 * power * out));
        inside.add(deck::eaves(picture));

        // The strip along the foot, and the pipes.
        let path = metal::pipe_frame_path(rect, PIPE);
        let seam = rect.min.y + plan.seam();
        painter.add(metal::plate(&ctx, Rect::from_min_max(pos2(path.min.x, seam), path.max), PANEL));
        painter.add(metal::pipe_frame(rect, PIPE));
        painter.add(metal::pipe_rule(path.x_range(), seam, PIPE, Some(AMBER.gamma_multiply(0.8))));
        places(lean.y)
    }

    /// How tall the words and what is on the strip came out: the next frame has room for them.
    pub(super) fn took(&mut self, ctx: &egui::Context, words: f32, strip: f32) {
        if (words - self.words).abs() > 0.5 || (strip - self.strip).abs() > 0.5 {
            (self.words, self.strip) = (words, strip);
            ctx.request_repaint();
        }
    }
}

/// The game's name at `pos`, in the title screen's steel: its horizon goes with the light (`places.tilt`), and
/// the day's first light crosses it from the sun's side.
pub(super) fn lettering(painter: &Painter, pos: Pos2, name: Arc<Galley>, places: &Places) {
    metal::chrome_tilted(painter, pos, name.clone(), places.tilt);
    if places.gleam <= 0.0 || places.gleam >= 1.0 {
        return;
    }
    let at = Rect::from_min_size(pos, name.size());
    let reach = at.height() * 0.55;
    let x = egui::lerp(at.max.x + reach..=at.min.x - reach, places.gleam);
    for (share, bright) in [(1.0, 60), (0.6, 80), (0.25, 150)] {
        let band = Rect::from_min_max(pos2(x - reach * share, at.min.y - 4.0), pos2(x + reach * share, at.max.y + 4.0));
        painter.with_clip_rect(painter.clip_rect().intersect(band)).galley_with_override_text_color(pos, name.clone(), Color32::from_white_alpha(bright));
    }
}

/// `colour` as light added to what is there, this much of it.
fn added(colour: [f32; 3], power: f32) -> Color32 {
    let [r, g, b] = colour.map(|v| (v * power).clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// Light round `middle`, gone at `reach`.
fn light(painter: &Painter, middle: Pos2, reach: f32, colour: Color32) {
    if colour == Color32::TRANSPARENT {
        return;
    }
    let (rings, across) = ((reach / 9.0).ceil().clamp(10.0, 32.0) as u32, 72);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, colour);
    for ring in 1..=rings {
        let s = ring as f32 / rings as f32;
        // (As light thins out: fast at first, then slowly.)
        let shade = colour.gamma_multiply((1.0 - s * s).powi(2) / (1.0 + 5.0 * s * s));
        for k in 0..across {
            mesh.colored_vertex(middle + Vec2::angled(k as f32 / across as f32 * TAU) * (reach * s), shade);
        }
    }
    let at = |ring: u32, k: u32| 1 + (ring - 1) * across + k % across;
    for k in 0..across {
        mesh.add_triangle(0, at(1, k), at(1, k + 1));
        for ring in 1..rings {
            mesh.add_triangle(at(ring, k), at(ring, k + 1), at(ring + 1, k));
            mesh.add_triangle(at(ring, k + 1), at(ring + 1, k + 1), at(ring + 1, k));
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The rays of a light at `middle`: each its own length and breadth, the same every time.
fn rays(painter: &Painter, middle: Pos2, reach: f32, colour: Color32) {
    const RAYS: u32 = 34;
    if colour == Color32::TRANSPARENT {
        return;
    }
    let mut mesh = Mesh::default();
    for k in 0..RAYS {
        let own = |salt: u32| ((k * 73 + salt * 151) % 97) as f32 / 96.0;
        let angle = (k as f32 + 0.8 * own(1)) / RAYS as f32 * TAU;
        let (long, wide) = (reach * (0.35 + 0.65 * own(2) * own(2)), 0.012 + 0.026 * own(3));
        let first = mesh.vertices.len() as u32;
        // (Brightest along its middle.)
        mesh.colored_vertex(middle, colour.gamma_multiply(0.35 + 0.65 * own(4)));
        for side in [-1.0, 0.0, 1.0] {
            mesh.colored_vertex(middle + Vec2::angled(angle + side * wide) * long * if side == 0.0 { 1.0 } else { 0.86 }, Color32::TRANSPARENT);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    painter.add(Shape::mesh(mesh));
}

/// The streak a lens draws across a picture through a light at `middle`, `reach` to each side.
fn streak(painter: &Painter, middle: Pos2, reach: f32, colour: Color32) {
    if colour == Color32::TRANSPARENT {
        return;
    }
    let mut mesh = Mesh::default();
    const STEPS: u32 = 12;
    for k in 0..=2 * STEPS {
        let along = k as f32 / STEPS as f32 - 1.0;
        let shade = colour.gamma_multiply((1.0 - along.abs()).powi(2));
        for (down, share) in [(-2.5, 0.0), (0.0, 1.0), (2.5, 0.0)] {
            mesh.colored_vertex(middle + vec2(along * reach, down), shade.gamma_multiply(share));
        }
        if k > 0 {
            let at = 3 * k;
            for low in 0..2 {
                mesh.add_triangle(at - 3 + low, at - 2 + low, at + low);
                mesh.add_triangle(at - 2 + low, at + 1 + low, at + low);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The emblem's corner `k`, from the middle of its cell (in parts of that; the first is its top).
fn corner(k: usize) -> Vec2 {
    Vec2::angled(k as f32 * FRAC_PI_3 - PI / 2.0) * EMBLEM_MOULD.1
}

/// The light of the sun behind the emblem in the cell `at` where it comes round its edge: all round a little, most
/// next to the sun.
fn rim(painter: &Painter, at: Rect, stance: Stance, sun: Pos2, power: f32) {
    if power <= 0.0 {
        return;
    }
    const STEPS: usize = 14;
    let seen = foundry::seen_at(at, stance, 0.0);
    let mut mesh = Mesh::default();
    for k in 0..6 * STEPS {
        let place = egui::lerp(corner(k / STEPS)..=corner(k / STEPS + 1), (k % STEPS) as f32 / STEPS as f32);
        let edge = seen(Vec2::splat(0.5) + place);
        let away = (edge - sun).length() / at.width();
        let share = power * (0.07 + 0.80 * (-(away / 0.26).powi(2)).exp());
        for (out, share) in [(0.93, 0.0), (1.0, share), (1.05 + 0.10 * share, 0.0)] {
            mesh.colored_vertex(seen(Vec2::splat(0.5) + place * out), added(PALE, share));
        }
    }
    let of = |k: usize, ring: usize| ((k % (6 * STEPS)) * 3 + ring) as u32;
    for k in 0..6 * STEPS {
        for ring in 0..2 {
            mesh.add_triangle(of(k, ring), of(k, ring + 1), of(k + 1, ring));
            mesh.add_triangle(of(k, ring + 1), of(k + 1, ring + 1), of(k + 1, ring));
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On every width and height of a page the words are clear of the emblem and its light, all of it is on the
    /// plate, and the sun of the picture stands where the emblem has it, leaning or not.
    #[test]
    fn the_sun_stands_behind_the_emblem_everywhere() {
        let picture = super::super::posters::orbit();
        let size = vec2(picture.size[0] as f32, picture.size[1] as f32);
        for (width, tall, words, strip) in [(340.0, 420.0, 230.0, 90.0), (430.0, 420.0, 230.0, 90.0), (466.0, 230.0, 200.0, 60.0), (560.0, 240.0, 170.0, 40.0), (671.0, 440.0, 196.0, 40.0), (851.0, 556.0, 224.0, 40.0), (1290.0, 730.0, 260.0, 40.0), (1600.0, 1250.0, 270.0, 120.0)] {
            let plan = Plan::of(width, tall, words, strip);
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
            for part in [plan.picture, plan.words, plan.emblem, plan.strip] {
                assert!(whole.contains_rect(part) && part.is_positive(), "{width}x{tall}: {plan:?}");
            }
            assert!(plan.picture.contains_rect(plan.emblem) && plan.words.height() >= words - 0.5, "{width}x{tall}: {plan:?}");
            assert!(plan.strip.min.y > plan.seam() && plan.seam() > plan.picture.max.y);
            if width >= BESIDE {
                assert!(plan.words.max.x < plan.sun.x - 18.0 && plan.words.width() > 230.0, "{width}x{tall}: {plan:?}");
            } else {
                assert!(plan.words.max.y <= plan.emblem.min.y, "{width}x{tall}: {plan:?}");
            }
            for lean in [Vec2::ZERO, vec2(1.0, -1.0), vec2(-1.0, 1.0)] {
                let uv = sky(size, plan.picture, plan.sun, lean);
                assert!(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)).expand(0.0005).contains_rect(uv), "{width}x{tall}, {lean:?}: {uv:?}");
                let shape = uv.width() * size.x / (uv.height() * size.y) / plan.picture.aspect_ratio();
                assert!((shape - 1.0).abs() < 0.01, "{width}x{tall}: it is not stretched: {shape}");
                let sun = plan.picture.min + (SUN.to_pos2() - uv.min) / uv.size() * plan.picture.size();
                // (Leaning, it comes out from behind the emblem or goes behind it, and no further.)
                let went = (sun - plan.sun).length();
                assert!(if lean == Vec2::ZERO { went < 0.1 } else { (1.0..16.0).contains(&went) }, "{width}x{tall}, {lean:?}: {sun:?} for {:?}", plan.sun);
            }
        }
    }

    /// The sun is where it is said to be on the picture: where most of what is white is.
    #[test]
    fn the_sun_is_where_it_is_said_to_be() {
        let picture = super::super::posters::orbit();
        let bright = |c: &Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
        let white: Vec<usize> = picture.pixels.iter().enumerate().filter(|(_, c)| bright(c) >= 761).map(|(k, _)| k).collect();
        let middle = |of: fn(usize, usize) -> usize| {
            let mut places: Vec<usize> = white.iter().map(|&k| of(k, picture.size[0])).collect();
            places.sort_unstable();
            places[places.len() / 2] as f32 + 0.5
        };
        assert!(white.len() > 50, "{}", white.len());
        let at = vec2(middle(|k, across| k % across) / picture.size[0] as f32, middle(|k, across| k / across) / picture.size[1] as f32);
        assert!((at - SUN).length() < 0.006, "{:.4}, {:.4}", at.x, at.y);
    }

    /// The day goes one way only, and is over: the first time with the emblem poured before it breaks.
    #[test]
    fn a_day_breaks_and_is_over() {
        for pours in [true, false] {
            let mut last = Moment::of(0.0, pours);
            assert_eq!(last, Moment { cast: if pours { 0.0 } else { 1.0 }, day: 0.0 });
            for k in 1..200 {
                let next = Moment::of(k as f32 * 0.01, pours);
                assert!(next.cast >= last.cast && next.day >= last.day);
                assert!(next.day == 0.0 || next.cast > 0.9, "the metal is there before the day");
                last = next;
            }
            assert_eq!(last, Moment::OVER);
        }
    }
}
