//! The head of the About page: the great logo (`ta_ui::logo`) stands between whoever looks and the sun as that comes
//! over the world from orbit, its light breaking past the last letter, which is still being built. The pointer leans
//! out past the logo, which is near, to the sun, which is far, or behind it, and brings a lamp along. Beside it in the
//! same frame, on dark glass, is what the page has to say of the game; along the foot, of this version.
//!
//! The first time the page is opened the logo is rebuilt out of the nanolathe's lattice, and the day breaks as that
//! gets to its last letter; a press on it builds it again. Later it is there, a spark flying now and then from what is
//! never done. With reduced motion nothing moves.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, TextureHandle, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::logo::{self, Built};
use ta_ui::motion;
use ta_ui::steel::{self, Works};

use super::deck;
use crate::foundry;
use crate::library::screen;
use crate::theme::*;

/// Where the sun is on the world's picture: its share of the way across and down.
const SUN: Vec2 = vec2(0.5813, 0.5516);
/// And where it breaks past the logo: parts of that's plate, across and down.
const BREAKS: Vec2 = vec2(1.017, 0.462);
/// How far the view of the sky leans with the pointer, each way (shares of the picture), and how far the logo goes the
/// other way, being near (points).
const LEAN: f32 = 0.006;
const NEAR: Vec2 = vec2(15.0, 6.0);
/// Room for the words beside the logo from this width on; else they stand under it.
const BESIDE: f32 = 620.0;
/// The sun's light, and what the air makes of it.
const PALE: [f32; 3] = [255.0, 240.0, 212.0];
const WARM: [f32; 3] = [255.0, 168.0, 78.0];
/// The nanolathe's, and the lamp's that the pointer brings.
const NANO: [f32; 3] = [84.0, 255.0, 92.0];
const LAMP: [f32; 3] = [255.0, 250.0, 236.0];

/// Where everything is on the head, from its upper left corner. All of it is measured to the line its conduits' middles
/// run along.
#[derive(Clone, Debug)]
struct Plan {
    size: Vec2,
    /// The words beside the logo, or under it.
    beside: bool,
    /// What is seen of the world; the logo's plate before it, and where the sun stands with the pointer elsewhere.
    picture: Rect,
    plate: Rect,
    sun: Pos2,
    /// The glass the words are on, and they on it.
    bay: Rect,
    words: Rect,
    /// The glass along the foot, and what stands on it.
    foot: Rect,
    strip: Rect,
}

impl Plan {
    /// A head `width` across on a page `tall`, its words and what is on its strip as tall as they were the frame before.
    fn of(width: f32, tall: f32, words: f32, strip: f32, weight: f32) -> Plan {
        let by = |least: f32, most: f32| screen::by(weight, least, most).round();
        let (pad, inset) = (by(12.0, 26.0), by(14.0, 24.0));
        // (How far the logo reaches, with what it throws, for each point of its plate's width.)
        let [_, above, right, below] = logo::plate_around(1.0);
        let (spread, stands) = (1.0 + right, logo::plate_height(1.0) + above + below);
        let plate = |room: Rect, across: f32| {
            let whole = Rect::from_center_size(room.center(), vec2(across * spread, across * stands));
            Rect::from_min_size(pos2(whole.min.x, whole.min.y + across * above).round(), vec2(across, logo::plate_height(across)))
        };
        let beside = width >= BESIDE;
        let (picture, plate, bay) = if beside {
            let high = (tall * 0.56).clamp(200.0, (width * 0.44).clamp(200.0, 560.0)).max(words + 2.0 * inset).round();
            // (As large as there is height for, the words keeping their room; what is left over is theirs too, up to a measure.)
            let (least, most) = (by(262.0, 330.0), by(380.0, 460.0));
            let across = ((high - 2.0 * pad) / stands).min((width - 2.0 * pad - least) / spread).max(1.0).floor();
            let line = (2.0 * pad + across * spread).max(width - most).round();
            (Rect::from_min_size(Pos2::ZERO, vec2(width, high)), plate(Rect::from_min_size(Pos2::ZERO, vec2(line, high)), across), Rect::from_min_max(pos2(line, 0.0), pos2(width, high)))
        } else {
            let across = ((width - 2.0 * pad) / spread).min((tall * 0.5).max(150.0) / stands).max(1.0).floor();
            let picture = Rect::from_min_size(Pos2::ZERO, vec2(width, (across * stands + 2.0 * pad).round()));
            (picture, plate(picture, across), Rect::from_min_size(picture.left_bottom(), vec2(width, words + 2.0 * inset)))
        };
        let top = (bay.center().y - words / 2.0).max(bay.min.y + inset).round();
        let words = Rect::from_min_max(pos2(bay.min.x + inset, top), pos2(bay.max.x - inset, bay.max.y - inset + 1.0));
        let air = by(8.0, 11.0);
        let foot = Rect::from_min_size(pos2(0.0, bay.max.y), vec2(width, (strip + 2.0 * air).round()));
        Plan { size: vec2(width, foot.max.y), beside, picture, sun: plate.min + BREAKS * plate.size(), plate, bay, words, strip: foot.shrink2(vec2(inset, air)), foot }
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

/// How far it has come (each 0 to 1): how much of the logo is built, and how much of the day there is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    built: f32,
    day: f32,
}

impl Moment {
    const OVER: Moment = Moment { built: 1.0, day: 1.0 };

    /// `t` seconds after it began: with the logo still to build (`builds`), the day breaks as that gets to its last letter.
    fn of(t: f32, builds: bool) -> Moment {
        let part = |from: f32, long: f32| motion::clamp01((t - from) / long);
        if builds {
            Moment { built: motion::in_out_cubic(part(0.15, 1.75)), day: motion::smooth(part(1.45, 0.95)) }
        } else {
            Moment { built: 1.0, day: motion::smooth(part(0.0, 0.4)) }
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
    /// The logo has been built.
    built: bool,
    /// Where the pointer last held its lamp over it.
    lamp: Pos2,
    /// How tall its words were, and what is on its strip.
    words: f32,
    strip: f32,
}

/// Where the page's own parts go on the head.
pub(super) struct Places {
    pub words: Rect,
    pub strip: Rect,
    /// How far the words have come (0 to 1).
    pub come: f32,
}

/// A picture of the world, and how far it has come up out of the dark.
type Picture = (TextureHandle, f32);

impl Dawn {
    /// The head across the room there is, on a page `tall`: all of it but its words and what is on its strip. The world
    /// `(before the dawn, after it)`; `ambient`: the launcher's clock for what moves by itself. `settled`: as it stands
    /// once everything has come (a capture's).
    pub(super) fn show(&mut self, ui: &mut Ui, (night, world): (Option<&Picture>, Option<&Picture>), tall: f32, ambient: f64, settled: bool) -> Places {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let weight = screen::weight(&ctx);
        let plan = Plan::of(ui.available_width(), tall, self.words, self.strip.max(32.0), weight);
        let (rect, head) = ui.allocate_exact_size(plan.size, Sense::hover());
        let rect = rect.round_ui();
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let still = settled || motion::reduced(&ctx);
        let moves = !still && !motion::still(&ctx);

        // How far it has come: from when there is something to see, or from soon at the latest.
        const PATIENCE: f64 = 1.0;
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame || self.drawn == 0 {
            (self.asked, self.since) = (now, None);
        }
        self.drawn = frame;
        let there = logo::great_ready(&ctx, plan.plate.width()) && night.is_some() && world.is_some();
        if self.since.is_none() && (there || now - self.asked > PATIENCE) {
            self.since = Some(now);
        }
        let plate = place(plan.plate);
        let logo = ui.interact(plate, head.id.with("logo"), Sense::CLICK);
        logo.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Total Annihilation Reborn"));
        if moves && self.built && logo.clicked() {
            (self.built, self.since) = (false, Some(now));
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::BigButton);
        }
        let age = self.since.map_or(0.0, |since| (now - since) as f32);
        let moment = if moves { Moment::of(age, !self.built) } else { Moment::OVER };
        // (The words are there at once: they wait for nothing.)
        let words = if moves { motion::progress(now, self.asked, 0.25) } else { 1.0 };
        if moment == Moment::OVER {
            self.built = true;
        }
        let places = Places { words: place(plan.words), strip: place(plan.strip), come: motion::out_cubic(words) };
        if moment != Moment::OVER || words < 1.0 {
            ctx.request_repaint();
        }
        if !ui.is_rect_visible(rect) {
            return places;
        }
        if moves { motion::next_frame(&ctx, Duration::from_millis(33)); }

        // The world: the view leans after the pointer, what is near against what is far.
        let painter = ui.painter().clone();
        let frame = rect.expand(steel::reach(weight));
        let mut works = Works::new(&ctx, weight);
        works.of(frame).glass(rect, PANEL);
        painter.add(works.done());
        let picture = place(plan.picture);
        let inside = painter.with_clip_rect(painter.clip_rect().intersect(picture));
        let stance = foundry::follows(ui, head.id.with("stance"), plate, rect);
        let lean = vec2(stance.right / 0.44, stance.down / 0.30);
        let near = plate.translate(-lean * NEAR);
        let rests = place(plan.picture).min + plan.sun.to_vec2();
        let mut sun = rests;
        for (shown, tint) in [(night, 1.0), (world, moment.day)] {
            let Some((texture, come)) = shown.filter(|_| tint > 0.0) else { continue };
            let uv = sky(texture.size_vec2(), picture, rests, lean);
            inside.image(texture.id(), picture, uv, Color32::WHITE.gamma_multiply(come * tint));
            sun = picture.min + (SUN.to_pos2() - uv.min) / uv.size() * picture.size();
        }

        // The sun: as bright as there is of it past the plate's edge, most as it breaks out there.
        let across = near.width();
        let out = motion::smooth(motion::clamp01((sun.x - near.max.x + 7.0) / 17.0));
        let breaks = if self.built || motion::reduced_flashes(&ctx) { 0.0 } else { (moment.day * PI).sin() };
        let power = moment.day * (0.45 + 0.55 * out) * (1.0 + 0.5 * breaks);
        light(&inside, sun, across * 0.58, added(WARM, 0.34 * power));
        light(&inside, sun, across * 0.17, added(PALE, 0.50 * power));
        rays(&inside, sun, across * (0.42 + 0.16 * breaks), added(WARM, 0.40 * power * (0.25 + 0.75 * out)));
        streak(&inside, sun, picture.width() * 0.46, added(PALE, 0.30 * power * out));

        // The logo, as far as it is built, the nanolathe's light with it; the day on its metal, and the pointer's lamp.
        if moment.built < 1.0 {
            light(&inside, near.min + vec2(logo::front(moment.built), 0.5) * near.size(), across * 0.42, added(NANO, 0.20 * (moment.built * PI).sin()));
        }
        let clock = if moment.built < 1.0 { age } else { ambient as f32 };
        logo::great(&inside, near, Built { share: moment.built, time: (!still).then_some(clock) }, Color32::WHITE);
        // (Not so much of the day that the letter still in the lathe's light is lost in it.)
        logo::light_on(&inside, near, sun, across * 0.55, added(WARM, 0.30 * power));
        if let Some(pointer) = ctx.pointer_hover_pos().filter(|_| logo.hovered()) { self.lamp = pointer; }
        let lamp = ctx.animate_bool_with_time(head.id.with("lamp"), moves && logo.hovered(), 0.25);
        logo::light_on(&inside, near, self.lamp, across * 0.27, added(LAMP, 0.50 * lamp));
        light(&inside, sun, across * 0.34, added(WARM, 0.07 * power));
        light(&inside, sun, across * 0.065, added(PALE, 0.26 * power * out));
        inside.add(deck::eaves(picture));

        // The glass its words are on, and the steel round all of it.
        let (bay, foot) = (place(plan.bay), place(plan.foot));
        let mut works = Works::new(&ctx, weight);
        works.of(frame);
        works.shade_inside(if plan.beside { picture.with_max_x(bay.min.x) } else { picture }, 16.0 * weight, 0.8);
        if plan.beside { works.fill(bay, Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), 212)); }
        for glass in [bay, foot] { works.shade_inside(glass, 13.0 * weight, 0.75); }
        if plan.beside { works.divider(bay.min.x, picture.min.y, picture.max.y); } else { works.divider_across(bay.min.y, rect.min.x, rect.max.x); }
        works.divider_across(foot.min.y, rect.min.x, rect.max.x);
        works.frame(frame);
        painter.add(works.done());
        places
    }

    /// How tall the words and what is on the strip came out: the next frame has room for them.
    pub(super) fn took(&mut self, ctx: &egui::Context, words: f32, strip: f32) {
        if (words - self.words).abs() > 0.5 || (strip - self.strip).abs() > 0.5 {
            (self.words, self.strip) = (words, strip);
            ctx.request_repaint();
        }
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
        let own = |which: u32| ((k * 73 + which * 151) % 97) as f32 / 96.0;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// On every width and height of a page the words are clear of the logo and what it throws, all of it is in the
    /// frame, and the sun of the picture stands where the logo has it, leaning or not.
    #[test]
    fn the_sun_breaks_past_the_logo_everywhere() {
        let picture = super::super::posters::orbit();
        let size = vec2(picture.size[0] as f32, picture.size[1] as f32);
        for (width, tall, words, strip, weight) in [
            (340.0, 420.0, 230.0, 90.0, 0.62), (430.0, 420.0, 190.0, 90.0, 0.62), (619.0, 420.0, 180.0, 60.0, 0.62), (620.0, 420.0, 200.0, 60.0, 0.62), (671.0, 440.0, 196.0, 40.0, 0.74),
            (858.0, 424.0, 170.0, 32.0, 0.62), (920.0, 590.0, 200.0, 32.0, 0.86), (1156.0, 680.0, 210.0, 32.0, 1.0), (1290.0, 730.0, 260.0, 40.0, 1.0), (1600.0, 1250.0, 270.0, 120.0, 1.0),
        ] {
            let plan = Plan::of(width, tall, words, strip, weight);
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
            for part in [plan.picture, plan.plate, plan.bay, plan.words, plan.foot, plan.strip] {
                assert!(whole.expand(0.1).contains_rect(part) && part.is_positive(), "{width}x{tall}: {plan:?}");
            }
            let [left, top, right, bottom] = logo::plate_around(plan.plate.width());
            let logo = Rect::from_min_max(plan.plate.min - vec2(left, top), plan.plate.max + vec2(right, bottom));
            assert!(plan.picture.contains_rect(logo) && !logo.intersects(plan.bay), "{width}x{tall}: {plan:?}");
            assert!(plan.plate.width() > 130.0 && plan.words.height() >= words - 0.5 && plan.words.width() >= 230.0 && plan.strip.height() >= strip - 0.5, "{width}x{tall}: {plan:?}");
            assert!(plan.foot.min.y >= plan.words.max.y && plan.beside == (width >= BESIDE), "{width}x{tall}: {plan:?}");
            for lean in [Vec2::ZERO, vec2(1.0, -1.0), vec2(-1.0, 1.0)] {
                let uv = sky(size, plan.picture, plan.sun, lean);
                assert!(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)).expand(0.0005).contains_rect(uv), "{width}x{tall}, {lean:?}: {uv:?}");
                let shape = uv.width() * size.x / (uv.height() * size.y) / plan.picture.aspect_ratio();
                assert!((shape - 1.0).abs() < 0.01, "{width}x{tall}: it is not stretched: {shape}");
                let sun = plan.picture.min + (SUN.to_pos2() - uv.min) / uv.size() * plan.picture.size();
                // (Leaning, it comes out from behind the logo or goes behind it, and no further.)
                let went = (sun - plan.sun).length();
                assert!(if lean == Vec2::ZERO { went < 0.1 } else { (1.0..24.0).contains(&went) }, "{width}x{tall}, {lean:?}: {sun:?} for {:?}", plan.sun);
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

    /// The day goes one way only, and is over: the first time with the logo built up to its last letter before it breaks.
    #[test]
    fn a_day_breaks_and_is_over() {
        for builds in [true, false] {
            let mut last = Moment::of(0.0, builds);
            assert_eq!(last, Moment { built: if builds { 0.0 } else { 1.0 }, day: 0.0 });
            for k in 1..300 {
                let next = Moment::of(k as f32 * 0.01, builds);
                assert!(next.built >= last.built && next.day >= last.day);
                assert!(next.day == 0.0 || next.built > 0.9, "the metal is there before the day");
                last = next;
            }
            assert_eq!(last, Moment::OVER);
        }
    }
}
