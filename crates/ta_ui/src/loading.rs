//! The same loading screen at launch and between benchmark scenes. It needs only egui,
//! so the window can paint it before opening the game's archives or creating its renderer.
//! The caller supplies time; capture runs can hold a frame or advance it deterministically.
//!
//! It is the launcher's wall of etched plates, both sides' signs standing out of it and conduits down either
//! side (or, in a menu theme's look, its picture, darkened: [`LoadingScreen::set_picture`]). The great logo
//! is rebuilt on it, from its first letter to its last as the loading comes ([`crate::logo::great`]). Under
//! it are the stage of loading in worn metal, the great bar of lights joined to the steelwork, and the
//! field notes.
//!
//! A battle's own loading screen is told in [`battle`]: words over a picture of its map; the game's
//! own start in [`opening`]: its name in the sky over a world at war. The bay is a benchmark's, a
//! menu theme's, and what there is where the graphics card refuses the pictures.

pub mod battle;
pub mod opening;

use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Context, FontId, Galley, Id, LayerId, Order, Painter, Rect, Vec2, pos2, vec2};

use crate::hall::{self, Sign};
use crate::i18n::{n, t, tracking, upper};
use crate::logo::{self, Built};
use crate::motion::{clamp01, in_out_cubic, out_cubic, smooth};
use crate::progress::{self, Burn};
use crate::steel::{self, Piece, Works};
use crate::theme::*;
use crate::{metal, widgets};

/// Hints without fixed key bindings or mouse-button assumptions. These also appear in
/// the battle's tips; using their existing English keys shares the translations.
const HINTS: &[&str] = &[
    n("Keep your metal and energy incomes above what you spend: building slows down for everything when a store runs dry."),
    n("Radar towers show enemy units long before they come into sight: build one early."),
    n("Guarding a factory with a constructor adds its build power to the factory's production."),
    n("Wrecks can be resurrected by resurrection kbots, or reclaimed for most of their metal."),
    n("Wind generators pay off on windy maps: the skirmish page shows each map's wind range."),
    n("Anti-air matters: bombers can wreck an undefended economy in one pass."),
    n("An advanced factory needs a lot of metal: build it once your extractors and power can feed it."),
    n("Metal makers turn spare energy into metal, and stop when your energy runs dry."),
];

const HINT_SECONDS: f64 = 8.0;

/// How long the great logo takes to come up once its pictures are made, and to be rebuilt where nobody can say how far the
/// loading has come (seconds).
const COMES_UP: f32 = 0.35;
const REBUILT: f32 = 1.75;

/// What is loading: a benchmark's scenes say that they are one's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadingKind {
    Game,
    Benchmark,
}

/// Paint-only presentation. Loading, cancellation, window events and the lifetime of
/// the screen belong to the caller; showing it never performs or waits for loading work.
pub struct LoadingScreen {
    kind: LoadingKind,
    hint_offset: usize,
    seasonal: Option<(ta_config::Launcher, bool)>,
    /// A menu theme's picture shown behind it all in place of the wall.
    picture: Option<egui::TextureHandle>,
    /// The graphics driver takes as long at every start ([`Self::set_long_starts`]).
    long_starts: bool,
}

impl LoadingScreen {
    pub const fn new(kind: LoadingKind) -> Self {
        Self { kind, hint_offset: 0, seasonal: None, picture: None, long_starts: false }
    }

    /// Shows `picture` (a menu theme's, in the screen's own context), darkened, in place of the
    /// wall; none, the wall again.
    pub fn set_picture(&mut self, picture: Option<egui::TextureHandle>) {
        self.picture = picture;
    }

    /// The graphics driver keeps nothing of what it makes of the game from one start to the next: where a
    /// start takes long, the note that says why promises no quicker one.
    pub fn set_long_starts(&mut self, every: bool) {
        self.long_starts = every;
    }

    /// Starts later transitions on a different tip, without depending on wall-clock time.
    pub fn with_hint_offset(mut self, offset: usize) -> Self {
        self.set_hint_offset(offset);
        self
    }

    pub fn set_hint_offset(&mut self, offset: usize) {
        self.hint_offset = offset % HINTS.len();
    }

    /// Follow the same theme and opt-out as the launcher, including its calendar mode.
    /// Copy only presentation settings; a scene transition can change its hint without
    /// losing the seasonal preference or changing the accessibility announcement.
    pub fn with_seasonal(mut self, settings: &ta_config::Launcher, reduced_flashes: bool) -> Self {
        self.set_seasonal(settings, reduced_flashes);
        self
    }

    pub fn set_seasonal(&mut self, settings: &ta_config::Launcher, reduced_flashes: bool) {
        self.seasonal = Some((ta_config::Launcher {
            seasonal_effects: settings.seasonal_effects,
            seasonal_theme: settings.seasonal_theme,
            ..Default::default()
        }, reduced_flashes));
    }

    /// Covers the viewport and requests another animation frame. Install [`crate::theme`]
    /// on the context first. `status` and `detail` are already translated by the caller,
    /// which can include a scene name or an actual stage of loading. No percentage or
    /// estimated time is invented. `elapsed` is seconds on the caller's animation clock.
    pub fn show(&self, ctx: &Context, status: &str, detail: &str, elapsed: f64) {
        self.show_leaving(ctx, status, detail, None, elapsed, 0.0);
    }

    /// [`Self::show`], the loading having come so far (`come`, 0 to 1: as much of the bar is lit and
    /// of the logo built) and the screen `leaving` (0 to 1) of the way out: everything on the wall
    /// fades, and the wall is left as it is, to lift off what comes next ([`curtain`]).
    ///
    /// The words are there from the first frame; the logo comes up when its pictures are made, the
    /// field notes a moment after the rest. A new stage of loading takes the place of the one
    /// before, rising out as it comes in. With reduced motion all of it is simply there.
    pub fn show_leaving(&self, ctx: &Context, status: &str, detail: &str, come: Option<f32>, elapsed: f64, leaving: f32) {
        let screen = ctx.viewport_rect();
        if !screen.is_finite() || !screen.is_positive() {
            return;
        }
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        let still = crate::motion::still(ctx);
        let time = if still { 0.0 } else { elapsed };
        if let Some((settings, reduced_flashes)) = &self.seasonal {
            crate::seasonal::begin(ctx, settings, *reduced_flashes);
        }
        let bay = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("ta_ui::loading"))).with_clip_rect(screen);
        backdrop(&bay, ctx, screen, self.picture.as_ref(), self.seasonal.is_some());
        // Everything on it, fading as the screen goes.
        let mut painter = bay.clone();
        painter.multiply_opacity(1.0 - smooth(leaving));
        let painter = painter;

        // The words, as wide and as tall as the player's language makes them: long scene names and
        // notes wrap rather than overflow, in a narrow window as in a high-DPI one.
        let s = scale_of(screen);
        let size = |points: f32, least: f32| (points * s).max(least);
        let gap = |points: f32| points * s.max(0.35);
        let x = screen.center().x;
        let width = (1100.0 * s).max(300.0).min(screen.width() - 2.0 * size(40.0, 10.0)).max(1.0);
        let heading = (self.kind == LoadingKind::Benchmark).then(|| centered(&painter, t("BENCHMARK"), strong(size(15.0, 10.0)), STEEL, 2.4, width));
        let named = |status: &str| balanced(&painter, &upper(status), display(size(40.0, 18.0)), CREAM_BRIGHT, size(40.0, 18.0) * 0.07, width);
        let about = |detail: &str| centered(&painter, detail, body(size(17.0, 12.0)), STEEL, 0.0, width);
        let (name, line) = (named(status), about(detail));
        let bar = vec2((680.0 * s).max(240.0).min(width), size(38.0, 22.0));
        let (note_label, note_colour, note) = self.note(ctx, time);
        let note_label = centered(&painter, t(note_label), strong(size(13.0, 10.0)), note_colour, 1.8, width);
        let note = balanced(&painter, t(note), body(size(16.0, 12.0)), TEXT, 0.0, (bar.x + 60.0 * s).min(width));

        // From the logo's foot down: the words, the bar, the note; and the logo as large as there is
        // room for over them, all of it in the window's middle.
        let over = heading.as_ref().map_or(gap(96.0), |heading| gap(60.0) + heading.size().y + gap(12.0));
        let words = over + name.size().y + gap(4.0) + line.size().y;
        let under = gap(20.0) + note_label.size().y + gap(5.0) + note.size().y;
        let below = words + gap(17.0) + bar.y + under;
        let room = screen.height() - below - 2.0 * size(24.0, 8.0);
        let great = (room * 0.915 / logo::plate_height(1.0)).min(logo_at_most(screen));
        let flat = (room / logo::flat_height(1.0)).min(240.0).min(width);
        let great = (great >= LEAST_GREAT).then(|| vec2(great, logo::plate_height(great)));
        let flat = (great.is_none() && flat >= LEAST_FLAT).then(|| vec2(flat, logo::flat_height(flat)));
        let tall = great.or(flat).map_or(0.0, |size| size.y);
        let top = screen.min.y + ((screen.height() - tall - below) * 0.5).max(size(20.0, 4.0));
        let place = |size: Vec2| Rect::from_min_size(pos2(x - size.x * 0.5, top), size);
        let foot = top + tall;
        let rail = Rect::from_min_size(pos2(x - bar.x * 0.5, foot + words + gap(17.0)), bar);

        if self.seasonal.is_some() {
            // Particles stay in the outer gutters: the status, the notes and what else there is to
            // read keep a quiet wall behind them, on small or high-DPI windows as well.
            let widest = bar.x.max(name.size().x).max(line.size().x).max(note.size().x);
            let gutter = ((screen.width() - widest) * 0.5 - 12.0 * s).max(0.0);
            for edge in [
                Rect::from_min_max(screen.min, pos2(screen.min.x + gutter, screen.max.y)),
                Rect::from_min_max(pos2(screen.max.x - gutter, screen.min.y), screen.max),
            ] {
                if edge.is_positive() {
                    crate::seasonal::background(&painter.with_clip_rect(edge), edge);
                }
            }
        }
        if let Some(size) = great {
            self.rebuild(ctx, &painter, place(size), come, elapsed, still);
        } else if let Some(size) = flat {
            let letters = place(size);
            logo::flat(&painter, letters.min, size.x, Color32::WHITE);
            if self.seasonal.is_some() { crate::seasonal::logo_flat(&painter, letters); }
        }

        if let Some(heading) = heading {
            painter.galley(pos2(x, foot + gap(60.0)).round(), heading, STEEL);
        }
        // A new stage takes the place of the one before: the old words rise out as the new
        // come up (`STAGE_CHANGE`); held still, the new ones are simply there.
        let (before, change) = said(ctx, (status, detail), elapsed);
        let change = if still { 1.0 } else { change };
        let say = |painter: &Painter, name: Arc<Galley>, line: Arc<Galley>, by: f32| {
            let y = foot + over + by;
            let under = y + name.size().y + gap(4.0);
            metal::embossed(painter, pos2(x, y).round(), name, CREAM_BRIGHT);
            painter.galley(pos2(x, under).round(), line, STEEL);
        };
        if let Some((old_status, old_detail)) = before.filter(|_| change < 1.0) {
            let mut going = painter.clone();
            going.multiply_opacity(shares(change).0);
            say(&going, named(&old_status), about(&old_detail), -out_cubic(change) * 7.0 * s);
        }
        let mut coming = painter.clone();
        coming.multiply_opacity(shares(change).1);
        say(&coming, name, line, (1.0 - out_cubic(change)) * 7.0 * s);
        let spoken = if detail.is_empty() { status.to_owned() } else { format!("{status}: {detail}") };
        announce(ctx, spoken, Rect::from_min_max(pos2(x - width * 0.5, foot + over), pos2(x + width * 0.5, foot + words)));

        // The bar, joined to the steelwork by a conduit from either end that turns down off the window.
        let y = rail.center().y;
        let half = steel::half(s);
        let reach = 558.0 * s;
        let joined = (s >= LEAST_STEEL && reach - bar.x * 0.5 > 40.0).then(|| {
            let mut works = Works::new(ctx, s);
            for (node, end, piece) in [(x - reach, rail.min.x + 3.0, Piece::TopLeft), (x + reach, rail.max.x - 3.0, Piece::TopRight)] {
                works.conduit(pos2(node, y), pos2(node, screen.max.y + 20.0));
                works.conduit(pos2(node, y), pos2(end, y));
                works.put(piece, pos2(node, y));
            }
            painter.add(works.done());
            let inside = steel::reach(s);
            [Rect::from_x_y_ranges(x - reach + inside..=rail.min.x, y - half..=y + half), Rect::from_x_y_ranges(rail.max.x..=x + reach - inside, y - half..=y + half)]
        });
        progress::great_at(&painter, rail, come, Burn::Working, time);
        if self.seasonal.is_some() {
            crate::seasonal::rail(&painter, rail, joined, gap(17.0), gap(20.0));
        }

        // The field notes, rising to their place a moment after the rest has come. They fade only as
        // one takes the other's place, and stay completely legible for most of their eight seconds;
        // the rules beside their heading run out with that time. There is no time-dependent texture.
        let come = if still { 1.0 } else { out_cubic(((time - 0.16) / 0.48) as f32) };
        let mut notes = painter.clone();
        notes.multiply_opacity(come);
        let phase = time.rem_euclid(HINT_SECONDS);
        let fade = if time < 0.4 { 1.0 } else { (phase / 0.4).min((HINT_SECONDS - phase) / 0.4).clamp(0.0, 1.0) as f32 };
        let mut words = notes.clone();
        words.multiply_opacity(fade);
        let y = rail.max.y + gap(20.0) + (1.0 - come) * 12.0 * s;
        let (high, half) = (note_label.size(), note_label.size().x * 0.5);
        words.galley(pos2(x, y).round(), note_label, note_colour);
        words.galley(pos2(x, y + high.y + gap(5.0)).round(), note, TEXT);
        let long = size(64.0, 24.0);
        let left = if still { long } else { long * (1.0 - phase / HINT_SECONDS) as f32 };
        for side in [-1.0, 1.0] {
            let rule = |from: f32, to: f32| {
                let (a, b) = (x + side * (half + gap(12.0) + from), x + side * (half + gap(12.0) + to));
                Rect::from_x_y_ranges(a.min(b)..=a.max(b), y + high.y * 0.5 - 0.8..=y + high.y * 0.5 + 0.8)
            };
            notes.rect_filled(rule(0.0, long), 0.0, note_colour.gamma_multiply(0.22));
            words.rect_filled(rule(0.0, left), 0.0, note_colour.gamma_multiply(0.8));
        }
        crate::motion::next_frame(ctx, Duration::from_millis(16));
    }

    /// The great logo on its `plate`, built as far as the loading has `come` (in its own time where that is not known), and
    /// the light of what is being built on the wall round it. Nothing of it as long as its pictures are being made.
    fn rebuild(&self, ctx: &Context, painter: &Painter, plate: Rect, come: Option<f32>, elapsed: f64, still: bool) {
        if !logo::great_ready(ctx, plate.width()) { return; }
        let since = ctx.data_mut(|d| {
            let since = d.get_temp_mut_or_insert_with(Id::new("ta_ui::loading::logo"), || elapsed);
            // (A clock gone back: a new screen on this context.)
            *since = since.min(elapsed);
            (elapsed - *since) as f32
        });
        let built = if still {
            Built::STANDS
        } else {
            let share = come.map_or_else(|| in_out_cubic(clamp01(since / REBUILT)), progress::fraction);
            Built { share, time: Some(elapsed.rem_euclid(3_600.0) as f32) }
        };
        let mut painter = painter.clone();
        painter.multiply_opacity(if still { 1.0 } else { smooth(since / COMES_UP) });
        let light = (built.share * PI).sin() * 34.0;
        if light >= 1.0 {
            let at = pos2(egui::lerp(plate.x_range(), logo::front(built.share)), plate.center().y);
            widgets::soft_glow(&painter, at, 0.0, plate.width() * 0.44, Color32::from_rgba_unmultiplied(84, 255, 92, light as u8));
        }
        logo::great(&painter, plate, built, Color32::WHITE);
        if self.seasonal.is_some() { crate::seasonal::logo_great(&painter, plate, plate.width(), built.share); }
    }

    /// The note shown at `time`, with its heading and the heading's colour. In season the
    /// season's own funny notes take turns with the usual ones, the season's first.
    fn note(&self, ctx: &Context, time: f64) -> (&'static str, Color32, &'static str) {
        let step = (time / HINT_SECONDS).floor() as usize;
        match self.seasonal.as_ref().and(crate::seasonal::notes(ctx)) {
            Some((label, colour, notes)) if step.is_multiple_of(2) => (label, colour, notes[(step / 2 + self.hint_offset) % notes.len()]),
            Some(_) => (n("FIELD NOTES"), CREAM, HINTS[(step / 2 + self.hint_offset) % HINTS.len()]),
            None => (n("FIELD NOTES"), CREAM, HINTS[(step + self.hint_offset) % HINTS.len()]),
        }
    }
}

/// How long a new stage of loading takes to replace the one before (seconds).
const STAGE_CHANGE: f32 = 0.3;

/// Tells the stage of loading (`spoken`, painted in `bounds`) to those who have the screen read to
/// them. Painter text has no widget metadata: the stage is published on one stable live node, so
/// that assistive technology can follow the same window through startup and scene transitions.
/// Animated decoration and rotating hints never change this node or interrupt the announcement.
fn announce(ctx: &Context, spoken: String, bounds: Rect) {
    ctx.accesskit_node_builder(Id::new("ta_ui::loading_status"), |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_label(spoken);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_live_atomic();
        node.set_bounds(egui::accesskit::Rect { x0: bounds.min.x as f64, y0: bounds.min.y as f64, x1: bounds.max.x as f64, y1: bounds.max.y as f64 });
    });
}

/// How large everything on a loading screen is (1: at 1600 by 900).
fn scale_of(screen: Rect) -> f32 { (screen.height() / 900.0).min(screen.width() / 1600.0).clamp(0.2, 2.2) }

/// The least that shows the great logo's letters, and the flat cut's: how wide it is (points).
const LEAST_GREAT: f32 = 300.0;
const LEAST_FLAT: f32 = 84.0;
/// The least scale there are signs and conduits on the wall at.
const LEAST_STEEL: f32 = 0.5;

/// Whether both sides' signs hang on the wall, either side of the logo: not in a window narrower than that, where the logo
/// has the whole of it.
fn has_signs(screen: Rect) -> bool { scale_of(screen) >= LEAST_STEEL && screen.width() >= screen.height() * 1.5 }

/// How wide the great logo's plate may be: with the signs beside it, no wider than leaves both of them to be seen.
fn logo_at_most(screen: Rect) -> f32 { if has_signs(screen) { 980.0 * scale_of(screen) } else { screen.width() * 0.72 } }

/// How much is there of the stage before and of the new one, `change` (0..1) of the way from one to the
/// other: the one is as good as gone before the other can be read. Both at once are neither.
fn shares(change: f32) -> (f32, f32) {
    (1.0 - crate::motion::smooth(change / 0.45), crate::motion::smooth((change - 0.35) / 0.65))
}

/// What the screen says and said before, kept on the context.
#[derive(Clone, Default)]
struct Said {
    now: (String, String),
    before: Option<(String, String)>,
    since: f64,
}

fn said_key() -> Id {
    Id::new("ta_ui::loading::said")
}

/// What the screen said last (its stage and detail): what it goes on saying on its way out, where a stage
/// that came now would never be read.
fn last_said(ctx: &Context) -> Option<(String, String)> {
    ctx.data(|d| d.get_temp::<Said>(said_key())).map(|said| said.now)
}

/// What the screen says (its stage and detail) and what it said before, kept on the context:
/// the words before (when they have changed) and how far on the change is (1: done).
fn said(ctx: &Context, now: (&str, &str), elapsed: f64) -> (Option<(String, String)>, f32) {
    let key = said_key();
    ctx.data_mut(|d| {
        let said = match d.get_temp::<Said>(key) {
            // (The first words: there from the first frame.)
            None => Said { now: (now.0.to_owned(), now.1.to_owned()), before: None, since: f64::NEG_INFINITY },
            Some(s) if (s.now.0.as_str(), s.now.1.as_str()) != now => Said { before: Some(s.now), now: (now.0.to_owned(), now.1.to_owned()), since: elapsed },
            // (A clock gone back: a new screen on this context.)
            Some(s) if elapsed < s.since => Said { before: None, since: f64::NEG_INFINITY, ..s },
            Some(s) => s,
        };
        let change = crate::motion::progress(elapsed, said.since, STAGE_CHANGE);
        let before = said.before.clone();
        d.insert_temp(key, said);
        (before, change)
    })
}

/// The wall of a loading screen (or a menu theme's `picture`), as [`LoadingScreen`] draws it under
/// everything else, over the whole window at `alpha`: what a screen that has finished loading leaves,
/// lifting off what was loaded. Drawn over everything else.
pub fn curtain(ctx: &Context, alpha: f32, picture: Option<&egui::TextureHandle>) {
    let screen = ctx.viewport_rect();
    if alpha <= 0.0 || !screen.is_finite() || !screen.is_positive() {
        return;
    }
    let mut painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::new("ta_ui::loading::curtain"))).with_clip_rect(screen);
    painter.set_opacity(alpha.min(1.0));
    backdrop(&painter, ctx, screen, picture, true);
}

/// Where its words are, whatever they say: from behind the logo down to the window's foot, as wide as any of them may be.
pub(crate) fn words(screen: Rect) -> Rect {
    let wide = (1100.0 * scale_of(screen)).max(300.0).min(screen.width());
    Rect::from_min_max(pos2(screen.center().x - wide * 0.5, screen.min.y + screen.height() * 0.3), pos2(screen.center().x + wide * 0.5, screen.max.y + 1.0))
}

/// What it all stands on: the wall with both sides' signs and the conduits down its sides, or a menu theme's
/// `picture` over the whole screen (cut to fill it), darkened so that the words read over it; `dressed`, in season, with what
/// hangs on the wall then.
fn backdrop(painter: &Painter, ctx: &Context, screen: Rect, picture: Option<&egui::TextureHandle>, dressed: bool) {
    if let Some(picture) = picture {
        let size = picture.size_vec2();
        let (want, have) = (screen.width() / screen.height().max(1.0), size.x / size.y.max(1.0));
        let (u, v) = if have > want { (want / have, 1.0) } else { (1.0, have / want) };
        let uv = Rect::from_min_max(pos2((1.0 - u) / 2.0, (1.0 - v) / 2.0), pos2((1.0 + u) / 2.0, (1.0 + v) / 2.0));
        painter.rect_filled(screen, 0.0, Color32::BLACK);
        painter.image(picture.id(), screen, uv, Color32::WHITE);
        painter.add(over_a_picture(screen));
        return;
    }
    let s = scale_of(screen);
    let y = screen.min.y + screen.height() * 0.465;
    let signs = [-590.0, 605.0].map(|across| Rect::from_center_size(pos2(screen.center().x + across * s, y), Vec2::splat(264.0 * s)));
    let (seen, plate) = (has_signs(screen), Rect::from_center_size(pos2(screen.center().x, y), vec2(1.0, logo::plate_height(1.0)) * logo_at_most(screen)));
    let [arm, core] = if dressed { crate::seasonal::signs(ctx, signs, plate) } else { signs };
    let hung = [(arm, true), (core, false)].map(|(rect, arm)| Sign { rect, arm, strength: 1.0, plate: None });
    hall::paint(painter, screen, &crate::title::stands(ctx, screen), if seen { &hung } else { &[] });
    let season = |painter: &Painter| {
        if !dressed { return; }
        // (The logo is as large as its words leave it room: over where it may have its hat no lamp hangs.)
        let hat = Rect::from_min_max(pos2(screen.center().x - 480.0 * s, screen.min.y + 6.0 * s), pos2(screen.center().x - 270.0 * s, screen.min.y + 120.0 * s));
        crate::seasonal::sides(painter, &crate::seasonal::Sides { window: screen, size: s, signs: seen.then_some(signs), plate, stands: &[hat], foot: 18.0 * s });
    };
    if s < LEAST_STEEL { return season(painter); }
    // Four conduits down either side, turning off the window one over the other: the outermost first, the shadow of each
    // on the one before.
    let mut works = Works::new(ctx, s);
    for (edge, inward, piece) in [(screen.min.x, 1.0, Piece::BottomRight), (screen.max.x, -1.0, Piece::BottomLeft)] {
        for k in 0..4 {
            let at = pos2(edge + inward * (41.0 + 13.6 * k as f32) * s, screen.min.y + screen.height() * 0.778 - 40.0 * s * k as f32);
            works.conduit(pos2(at.x, screen.min.y - 20.0), at);
            works.conduit(at, pos2(edge - inward * 20.0, at.y));
            works.put(piece, at);
        }
    }
    painter.add(works.done());
    season(painter);
}

/// How dark a menu theme's picture is made behind the bay, by how far down the window: at its sides, and in the middle,
/// where the words are.
const PICTURE_SHADE: [(f32, f32, f32); 5] = [(0.0, 0.34, 0.30), (0.34, 0.16, 0.24), (0.52, 0.20, 0.62), (0.80, 0.34, 0.74), (1.0, 0.62, 0.80)];

/// That, over the whole `screen`.
fn over_a_picture(screen: Rect) -> egui::Shape {
    // (As dark as the middle so far across the window.)
    const ACROSS: [(f32, f32); 6] = [(0.0, 0.0), (0.14, 0.12), (0.30, 0.88), (0.70, 0.88), (0.86, 0.12), (1.0, 0.0)];
    let mut mesh = egui::Mesh::default();
    let wide = ACROSS.len() as u32;
    for (row, (down, sides, middle)) in PICTURE_SHADE.into_iter().enumerate() {
        for (column, (across, much)) in ACROSS.into_iter().enumerate() {
            let dark = egui::lerp(sides..=middle, much);
            mesh.colored_vertex(screen.lerp_inside(vec2(across, down)), Color32::from_black_alpha((dark * 255.0) as u8));
            if row > 0 && column > 0 {
                let at = row as u32 * wide + column as u32;
                mesh.add_triangle(at - wide - 1, at - wide, at - 1);
                mesh.add_triangle(at - wide, at - 1, at);
            }
        }
    }
    egui::Shape::mesh(mesh)
}

/// Text whose lines are centred on where it is painted, its letters `spacing` apart.
fn centered(painter: &Painter, text: &str, font: FontId, colour: Color32, spacing: f32, width: f32) -> Arc<Galley> {
    let format = TextFormat { font_id: font, color: colour, extra_letter_spacing: tracking(spacing), ..Default::default() };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = width;
    job.halign = egui::Align::Center;
    painter.layout_job(job)
}

/// [`centered`], its lines as even as they can be: as narrow as it can be laid out in as few
/// lines as at `width` (no last word left alone on a line).
fn balanced(painter: &Painter, text: &str, font: FontId, colour: Color32, spacing: f32, width: f32) -> Arc<Galley> {
    let laid = |width: f32| centered(painter, text, font.clone(), colour, spacing, width);
    let full = laid(width);
    let rows = full.rows.len();
    if rows < 2 {
        return full;
    }
    let (mut lo, mut hi) = (width / rows as f32 * 0.8, width);
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        if laid(mid).rows.len() > rows { lo = mid } else { hi = mid }
    }
    laid(hi + 1.0)
}

/// A number of `value`'s own in 0..1, the same every time.
pub(crate) fn hash(mut value: u32) -> f32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    (value >> 8) as f32 / 16777216.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Shape};

    /// Shows `screen` until the logo's pictures and the season's are made.
    fn warm(ctx: &Context, size: Vec2, screen: &LoadingScreen) {
        let until = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            // (Its dress is asked for by the first frame that has the logo itself.)
            let there = logo::idle(ctx);
            frame_with_screen(ctx, size, 0.0, screen).textures_delta.clear();
            if there && logo::idle(ctx) && crate::seasonal::idle(ctx) { break; }
            assert!(std::time::Instant::now() < until, "the pictures never come");
            std::thread::sleep(Duration::from_millis(5));
        }
        frame_with_screen(ctx, size, 0.0, screen).textures_delta.clear();
    }

    fn frame_with_screen(ctx: &Context, size: egui::Vec2, time: f64, screen: &LoadingScreen) -> egui::FullOutput {
        ctx.run_ui(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            ..Default::default()
        }, |ui| {
            screen.show(ui.ctx(), "Preparing the next scene", "Combined arms on Sapphire Reach", time);
        })
    }

    fn shapes(ctx: &Context, size: egui::Vec2, time: f64, screen: &LoadingScreen) -> Vec<egui::epaint::ClippedShape> {
        let mut output = frame_with_screen(ctx, size, time, screen);
        output.textures_delta.clear();
        output.shapes
    }

    #[test]
    fn loading_text_fits_small_and_large_viewports() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        for theme in [None, Some(ta_config::SeasonalTheme::Christmas), Some(ta_config::SeasonalTheme::NewYear), Some(ta_config::SeasonalTheme::Halloween)] {
            let mut screen = LoadingScreen::new(LoadingKind::Benchmark);
            if let Some(theme) = theme {
                screen.set_seasonal(&ta_config::Launcher { seasonal_theme: theme, ..Default::default() }, false);
            }
            // (1024 by 768: a wall with room for the logo and for neither side's sign.)
            for size in [vec2(320.0, 240.0), vec2(640.0, 360.0), vec2(640.0, 480.0), vec2(1024.0, 768.0), vec2(1280.0, 720.0), vec2(1280.0, 800.0), vec2(1920.0, 1080.0)] {
                let bounds = Rect::from_min_size(Pos2::ZERO, size);
                warm(&ctx, size, &screen);
                let mut out = frame_with_screen(&ctx, size, 2.0, &screen);
                out.textures_delta.clear();
                let particle_clips: Vec<_> = out.shapes.iter().map(|shape| shape.clip_rect)
                    .filter(|clip| clip.width() < bounds.width() * 0.5).collect();
                // In season the hall is dressed, where there is room for a hall; none of it over a word.
                let hung = crate::seasonal::hangs(&ctx, &out.shapes);
                assert_eq!(hung.iter().filter(|(part, _)| part.starts_with("lamp_")).count() > 6, theme.is_some() && size.y > 480.0, "{theme:?} at {size:?}: {hung:?}");
                assert_eq!(crate::seasonal::over(&ctx, &out.shapes), Vec::<String>::new(), "{theme:?} at {size:?}");
                // What hangs on the wall hangs beside the logo, as the signs do.
                let plate = logo::plate_among(&ctx, &out.shapes);
                if has_signs(bounds) { assert!(plate.is_some_and(|plate| plate.width() <= logo_at_most(bounds) + 1.0 && (plate.center().x - bounds.center().x).abs() < 1.0), "{plate:?} at {size:?}"); }
                let beside: Vec<_> = hung.iter().filter(|(part, _)| ["wreath", "board", "spider"].contains(part)).collect();
                let as_many = match theme { _ if !has_signs(bounds) => 0, None => 0, Some(ta_config::SeasonalTheme::Christmas) => 2, Some(_) => 1 };
                assert_eq!(beside.len(), as_many, "{theme:?} at {size:?}: {beside:?}");
                for (part, at) in beside {
                    let (plate, room) = (plate.expect("a logo"), 5.0 * scale_of(bounds));
                    assert!(at.max.x + room <= plate.min.x || at.min.x >= plate.max.x + room, "{part} at {at:?}, the logo at {plate:?} in {size:?}");
                }
                // (And no lamp hangs before its hat.)
                if let Some(hat) = plate.map(logo::hat) {
                    let before: Vec<_> = hung.iter().filter(|(part, at)| part.starts_with("lamp_") && at.intersects(hat)).collect();
                    assert!(before.is_empty(), "{theme:?} at {size:?}: {before:?} before the hat, {hat:?}");
                }
                let mut text_bounds = Vec::new();
                for clipped in out.shapes {
                    // (The black under the stage's letters, their rim and their shadow, lies beside them.)
                    if let Shape::Text(text) = clipped.shape && !text.override_text_color.is_some_and(|colour| [colour.r(), colour.g(), colour.b()] == [0; 3]) {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(bounds.contains_rect(rect), "text outside {size:?}: {:?} {rect:?}", text.galley.job.text);
                        assert!((rect.center().x - bounds.center().x).abs() < 1.0, "text must stay centered in {size:?}: {:?} {rect:?}", text.galley.job.text);
                        assert!(particle_clips.iter().all(|clip| !clip.intersects(rect)), "seasonal particles must stay outside loading text");
                        text_bounds.push(rect);
                    }
                }
                text_bounds.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
                for pair in text_bounds.windows(2) {
                    assert!(pair[0].max.y <= pair[1].min.y, "loading labels overlap in {size:?}: {pair:?}");
                }
            }
        }
    }

    /// The texts painted at `time` with the stage `status`, `leaving` of the way out, each with
    /// whether it is seen (not faded to nothing).
    fn texts(ctx: &Context, time: f64, status: &str, leaving: f32) -> Vec<(String, bool)> {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(time), ..Default::default() }, |ui| {
            LoadingScreen::new(LoadingKind::Game).show_leaving(ui.ctx(), status, "Coast To Coast", None, time, leaving);
        });
        out.textures_delta.clear();
        out.shapes
            .into_iter()
            .filter_map(|c| match c.shape {
                Shape::Text(text) => Some((text.galley.job.text.clone(), text.opacity_factor > 0.02)),
                _ => None,
            })
            .collect()
    }

    /// The words are there from the first frame and the notes come in after them; a new stage
    /// replaces the one before over a moment, and the old is gone after it.
    #[test]
    fn the_screen_comes_up_and_its_stages_follow_one_another() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let seen = |texts: &[(String, bool)], word: &str| texts.iter().any(|(t, s)| t == word && *s);
        let first = texts(&ctx, 0.0, "Preparing graphics", 0.0);
        assert!(seen(&first, "PREPARING GRAPHICS") && seen(&first, "Coast To Coast"), "the stage from the first frame");
        assert!(!seen(&first, "FIELD NOTES"), "the notes come after");
        let up = texts(&ctx, 1.0, "Preparing graphics", 0.0);
        assert!(seen(&up, "FIELD NOTES"), "everything up within a second");
        // A new stage: the old words still there as it begins, gone once it is done.
        let change = texts(&ctx, 2.0, "Loading units and textures", 0.0);
        assert!(seen(&change, "PREPARING GRAPHICS"), "the old stage is still going");
        let done = texts(&ctx, 2.0 + STAGE_CHANGE as f64 + 0.05, "Loading units and textures", 0.0);
        assert!(seen(&done, "LOADING UNITS AND TEXTURES") && !done.iter().any(|(t, _)| t == "PREPARING GRAPHICS"), "{done:?}");
        // Never the one over the other.
        assert_eq!((shares(0.0), shares(1.0)), ((1.0, 0.0), (0.0, 1.0)));
        for k in 0..=100 {
            let (old, new) = shares(k as f32 / 100.0);
            assert!(old.min(new) < 0.12, "{k}: {old} and {new}");
        }
        // Leaving: nothing of the words left on the bay.
        let gone = texts(&ctx, 3.0, "Loading units and textures", 1.0);
        assert!(gone.iter().all(|(_, s)| !s), "the words fade off the bay: {gone:?}");
    }

    /// Held still (reduced motion), it is all there at once, and a new stage simply replaces the
    /// old.
    #[test]
    fn held_still_everything_is_there_at_once() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let first = texts(&ctx, 0.0, "Preparing graphics", 0.0);
        assert!(["PREPARING GRAPHICS", "FIELD NOTES"].iter().all(|w| first.iter().any(|(t, s)| t == w && *s)), "{first:?}");
        let change = texts(&ctx, 0.5, "Loading units and textures", 0.0);
        assert!(!change.iter().any(|(t, _)| t == "PREPARING GRAPHICS"), "no old words left over: {change:?}");
    }

    /// The great logo is rebuilt as the loading comes: none of it stands before that has begun, some of it is still to come
    /// until it is done, and none then. Held still it stands whatever is said, and over a theme's picture it is the same; in a
    /// window too small for its letters there is its flat cut in its place.
    #[test]
    fn the_logo_is_rebuilt_as_the_loading_comes() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let screen = LoadingScreen::new(LoadingKind::Game);
        let size = vec2(1280.0, 720.0);
        warm(&ctx, size, &screen);
        let drawn = |come: Option<f32>, time: f64, size: Vec2| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| screen.show_leaving(ui.ctx(), "Preparing graphics", "", come, time, 0.0));
            out.textures_delta.clear();
            logo::drawn(&ctx, &out.shapes)
        };
        assert_eq!(drawn(Some(0.0), 1.0, size), [false, true]);
        assert_eq!(drawn(Some(0.5), 2.0, size), [true, true]);
        assert_eq!(drawn(Some(1.0), 3.0, size), [true, false]);
        // (Nobody can say how far it is: in its own time.)
        assert_eq!(drawn(None, 0.5, size), [true, true]);
        assert_eq!(drawn(None, 4.0, size), [true, false]);
        assert_eq!(drawn(Some(0.5), 5.0, vec2(320.0, 240.0)), [false, false]);
        crate::motion::set_reduced(&ctx, true);
        assert_eq!(drawn(Some(0.2), 6.0, size), [true, false]);
        let mut themed = LoadingScreen::new(LoadingKind::Game);
        themed.set_picture(Some(ctx.load_texture("theme picture", egui::ColorImage::filled([8, 6], Color32::from_rgb(200, 40, 20)), egui::TextureOptions::LINEAR)));
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(7.0), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| themed.show_leaving(ui.ctx(), "Preparing graphics", "", Some(0.2), 7.0, 0.0));
        out.textures_delta.clear();
        assert_eq!(logo::drawn(&ctx, &out.shapes), [true, false]);
    }

    /// The curtain paints the wall over the window, and nothing when it has lifted.
    #[test]
    fn the_curtain_is_the_bay() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let count = |alpha: f32| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() }, |ui| curtain(ui.ctx(), alpha, None));
            out.textures_delta.clear();
            out.shapes.len()
        };
        assert!(count(1.0) > 0 && count(0.4) > 0);
        assert_eq!(count(0.0), 0);
    }

    /// A menu theme's picture stands in place of the wall, on the screen and on its curtain; taken
    /// away, the wall again.
    #[test]
    fn a_theme_picture_stands_behind_the_bay() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let picture = ctx.load_texture("theme picture", egui::ColorImage::filled([8, 6], Color32::from_rgb(200, 40, 20)), egui::TextureOptions::LINEAR);
        let drawn = |shapes: &[egui::epaint::ClippedShape]| shapes.iter().any(|c| matches!(&c.shape, Shape::Mesh(mesh) if mesh.texture_id == picture.id()));
        let mut screen = LoadingScreen::new(LoadingKind::Game);
        screen.set_picture(Some(picture.clone()));
        assert!(drawn(&shapes(&ctx, vec2(1280.0, 720.0), 1.0, &screen)), "behind it all");
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() }, |ui| curtain(ui.ctx(), 1.0, Some(&picture)));
        out.textures_delta.clear();
        assert!(drawn(&out.shapes), "on the curtain");
        screen.set_picture(None);
        assert!(!drawn(&shapes(&ctx, vec2(1280.0, 720.0), 1.0, &screen)), "the wall again");
    }

    #[test]
    fn seasonal_loading_keeps_opt_out_and_hint_changes() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let size = vec2(1280.0, 720.0);
        let settings = ta_config::Launcher { seasonal_effects: false, seasonal_theme: ta_config::SeasonalTheme::NewYear, ..Default::default() };
        let mut screen = LoadingScreen::new(LoadingKind::Benchmark).with_seasonal(&settings, true);
        screen.set_hint_offset(3);
        let plain = LoadingScreen::new(LoadingKind::Benchmark).with_hint_offset(3);
        // The fonts and the pictures made before comparing paint commands.
        warm(&ctx, size, &screen);
        let baseline = shapes(&ctx, size, 0.0, &plain);
        let opted_out = shapes(&ctx, size, 0.0, &screen);
        assert_eq!(opted_out, baseline, "a named theme cannot override opt-out");

        let settings = ta_config::Launcher { seasonal_effects: true, ..settings };
        screen.set_seasonal(&settings, true);
        screen.set_hint_offset(5);
        warm(&ctx, size, &screen);
        let themed = shapes(&ctx, size, 1.0, &screen);
        assert!(themed.len() > baseline.len(), "changing a transition hint must retain seasonal decoration");
        let expected = LoadingScreen::new(LoadingKind::Benchmark).with_hint_offset(5).with_seasonal(&settings, true);
        assert_eq!(themed, shapes(&ctx, size, 1.0, &expected));
        assert_eq!(screen.note(&ctx, HINT_SECONDS).2, HINTS[5]);

        assert_eq!(shapes(&ctx, size, 2.0, &plain), baseline,
            "a plain loading screen must not inherit stale decoration from this context");
        screen.set_seasonal(&ta_config::Launcher { seasonal_effects: false, ..settings }, true);
        screen.set_hint_offset(3);
        assert_eq!(shapes(&ctx, size, 2.0, &screen), baseline,
            "disabling seasonal effects clears decoration after a themed transition");
    }

    #[test]
    fn seasonal_loading_respects_reduced_motion() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let screen = LoadingScreen::new(LoadingKind::Benchmark).with_seasonal(
            &ta_config::Launcher { seasonal_theme: ta_config::SeasonalTheme::NewYear, ..Default::default() }, false);
        let size = vec2(1280.0, 720.0);
        warm(&ctx, size, &screen);
        let first = shapes(&ctx, size, 0.0, &screen);
        let later = shapes(&ctx, size, HINT_SECONDS + 1.0, &screen);
        assert_eq!(first, later, "reduced motion holds the lamps, what falls, the logo and the hints still");
        assert!(!crate::seasonal::hangs(&ctx, &first).is_empty() && crate::seasonal::dressed(&ctx, &first) == [crate::seasonal::Cut::Great]);
    }

    #[test]
    fn loading_animation_reuses_its_textures() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let size = vec2(1280.0, 720.0);
        for theme in [None, Some(ta_config::SeasonalTheme::Christmas), Some(ta_config::SeasonalTheme::NewYear), Some(ta_config::SeasonalTheme::Halloween)] {
            let mut screen = LoadingScreen::new(LoadingKind::Benchmark);
            if let Some(theme) = theme {
                screen.set_seasonal(&ta_config::Launcher { seasonal_theme: theme, ..Default::default() }, false);
            }
            warm(&ctx, size, &screen);
            for i in 1..60 {
                let mut out = frame_with_screen(&ctx, size, i as f64 / 30.0, &screen);
                let updates = out.textures_delta.set.len();
                out.textures_delta.clear();
                assert_eq!(updates, 0, "loading animation must not allocate new textures each frame ({theme:?})");
            }
        }
    }

    /// In season the season's notes come first and take turns with the usual ones; a plain screen
    /// (or one with the effects off) keeps to the usual ones, on the same context.
    #[test]
    fn seasonal_notes_take_turns_with_the_usual_ones() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let size = vec2(1280.0, 720.0);
        let settings = ta_config::Launcher { seasonal_theme: ta_config::SeasonalTheme::Halloween, ..Default::default() };
        let screen = LoadingScreen::new(LoadingKind::Game).with_hint_offset(2).with_seasonal(&settings, false);
        frame_with_screen(&ctx, size, 0.0, &screen).textures_delta.clear();
        let (label, _, notes) = crate::seasonal::notes(&ctx).expect("Halloween's notes");
        let mut seen = Vec::new();
        for step in 0..6 {
            let (heading, _, note) = screen.note(&ctx, step as f64 * HINT_SECONDS + 1.0);
            if step % 2 == 0 {
                assert_eq!((heading, note), (label, notes[(step / 2 + 2) % notes.len()]));
            } else {
                assert_eq!((heading, note), ("FIELD NOTES", HINTS[(step / 2 + 2) % HINTS.len()]));
            }
            assert!(!seen.contains(&note), "no note twice in a row of six");
            seen.push(note);
        }
        let plain = LoadingScreen::new(LoadingKind::Game).with_hint_offset(2);
        assert_eq!(plain.note(&ctx, 0.0), ("FIELD NOTES", CREAM, HINTS[2]));
        let off = LoadingScreen::new(LoadingKind::Game).with_hint_offset(2)
            .with_seasonal(&ta_config::Launcher { seasonal_effects: false, ..settings }, false);
        frame_with_screen(&ctx, size, 0.0, &off).textures_delta.clear();
        assert_eq!(off.note(&ctx, 0.0), ("FIELD NOTES", CREAM, HINTS[2]));
    }

    #[test]
    fn loading_status_is_accessible_without_announcing_each_animation_frame() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let status_id = Id::new("ta_ui::loading_status").accesskit_id();
        let screen = LoadingScreen::new(LoadingKind::Benchmark).with_seasonal(
            &ta_config::Launcher { seasonal_theme: ta_config::SeasonalTheme::NewYear, ..Default::default() }, false);
        let read = |time| {
            let mut output = frame_with_screen(&ctx, vec2(1280.0, 720.0), time, &screen);
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.expect("active native accessibility tree");
            tree.nodes.into_iter().find(|(id, _)| *id == status_id).expect("loading status node").1
        };
        let first = read(0.0);
        let later = read(HINT_SECONDS + 1.0);
        assert_eq!(first.role(), egui::accesskit::Role::Status);
        assert_eq!(first.live(), Some(egui::accesskit::Live::Polite));
        assert!(first.is_live_atomic());
        assert_eq!(first.label(), Some("Preparing the next scene: Combined arms on Sapphire Reach"));
        assert_eq!(later.label(), first.label(), "animation and a new hint must not change the announcement");
        let mut output = ctx.run_ui(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))),
            ..Default::default()
        }, |ui| LoadingScreen::new(LoadingKind::Game).show(ui.ctx(), "Preparing battlefield", "Coast To Coast", 20.0));
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let changed = tree.nodes.iter().find(|(id, _)| *id == status_id).unwrap();
        assert_eq!(changed.1.label(), Some("Preparing battlefield: Coast To Coast"), "a real stage change updates the same node");
    }
}
