//! A battle's loading screen: its words, laid over the picture of its map. (The picture is the
//! game's to draw: the map on the war room's table, its ground lit as far as the loading has come.)
//! What kind of battle it is and where it is fought, large at the lower left; who fights it, at the
//! upper left; a field note at the lower right; the stage of loading along the foot, over a thin rail
//! filled as far as the work is done; and each player's name over their place on the map.
//!
//! The words stand on soft shades of their own, so that they read over bright ground as over the
//! night, and leave the map the rest of the window.

use std::sync::Arc;
use std::time::Duration;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, Context, FontId, Galley, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Stroke, pos2, vec2};

use super::{HINT_SECONDS, LoadingScreen, announce, last_said, said, shares};
use crate::i18n::{n, t, tracking, upper};
use crate::metal;
use crate::motion::{in_cubic, out_cubic, smooth};
use crate::steel::{self, Lamp, Works};
use crate::theme::*;

/// What is told of a battle while it loads, in the player's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BattleCard {
    /// What kind of battle it is, over its name.
    pub kind: String,
    /// The map's name, or the mission's.
    pub name: String,
    /// The land it is fought on, under the name: its world, its size, its wind.
    pub about: String,
    /// Who fights it, team by team.
    pub teams: Vec<Vec<Side>>,
}

/// A player, as the list of those who fight has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub colour: Color32,
    pub name: String,
    /// The side they fight for.
    pub about: String,
    /// The player at this computer.
    pub you: bool,
}

/// A name over a place on the map: `at` its foot stands (points), `shown` of it is seen (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub at: Pos2,
    pub colour: Color32,
    pub name: String,
    pub shown: f32,
}

/// Where the loading of a battle is ([`LoadingScreen::show_battle`]).
#[derive(Clone, Copy, Debug)]
pub struct Telling<'a> {
    /// The stage of loading, and what it is about (told to those who have the screen read to them;
    /// it is mostly the map's name, which the screen has large already).
    pub status: &'a str,
    pub detail: &'a str,
    /// How much of the work is done (0..1).
    pub come: f32,
    /// How long the screen has been up (seconds, on its own clock), and how far its words have gone
    /// (0..1).
    pub elapsed: f64,
    pub leaving: f32,
    pub tags: &'a [Tag],
    /// What the player can do meanwhile, beside the stage.
    pub hint: Option<&'a str>,
    /// How long the graphics driver has held it up (seconds, on the same clock): every other field note
    /// says so, from the second on.
    pub driver: f64,
    /// Most often it is over before a field note could be read: none comes in its first moments.
    pub brief: bool,
}

/// The screen's measures: how large everything on it is (1: at 1600 × 900), and its margins.
pub(super) struct Page {
    pub screen: Rect,
    pub s: f32,
    pub margin: egui::Vec2,
}

impl Page {
    pub fn new(screen: Rect) -> Page {
        let s = (screen.height() / 900.0).min(screen.width() / 1600.0).clamp(0.45, 2.2);
        Page { screen, s, margin: vec2((56.0 * s).max(16.0), (38.0 * s).max(13.0)) }
    }

    /// `points` at the page's size, but never under `least` (small print stays legible).
    fn size(&self, points: f32, least: f32) -> f32 {
        (points * self.s).max(least)
    }

    /// Room enough for more than the stage and the name.
    fn roomy(&self) -> bool {
        self.screen.height() >= 300.0 && self.screen.width() >= 560.0
    }

    /// How far a player's name is from their row's left, past the chip of their colour.
    fn before_the_name(&self) -> f32 {
        (5.0 * self.s).max(3.0) + 11.0 * self.s
    }

    /// How far what is said after it, the side they fight for, goes on from its end.
    fn after_the_name(&self, player: &Side, painter: &Painter, width: f32) -> f32 {
        if player.about.is_empty() { 0.0 } else { 10.0 * self.s + line(painter, &player.about, body(self.size(15.0, 11.0)), STEEL, 0.0, width).size().x }
    }

    fn note_width(&self) -> f32 {
        (self.screen.width() * 0.33).clamp(1.0, 500.0 * self.s.max(0.6))
    }
}

/// How the parts of the page come and go: its painter, its clock (seconds; 0 held still) and how far
/// the whole has gone (0..1).
pub(super) struct Parts {
    pub painter: Painter,
    pub time: f64,
    pub still: bool,
    going: f32,
    s: f32,
}

impl Parts {
    /// Those of a screen up for `elapsed` seconds, `leaving` of it gone.
    pub fn new(ctx: &Context, page: &Page, elapsed: f64, leaving: f32) -> Parts {
        let still = crate::motion::still(ctx);
        let going = leaving.clamp(0.0, 1.0);
        let mut painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("ta_ui::loading"))).with_clip_rect(page.screen);
        painter.multiply_opacity(1.0 - smooth(going));
        Parts { painter, time: if still { 0.0 } else { elapsed }, still, going, s: page.s }
    }

    /// A part of the page that comes in `delay` after the screen does: its painter, and how far it
    /// still is from its place (going, it slips back the way it came).
    pub fn part(&self, delay: f64) -> (Painter, f32) {
        let come = if self.still { 1.0 } else { out_cubic(((self.time - delay) / 0.45) as f32) };
        let mut part = self.painter.clone();
        part.multiply_opacity(come);
        (part, ((1.0 - come) * 26.0 + in_cubic(self.going) * 18.0) * self.s)
    }
}

impl LoadingScreen {
    /// A battle's loading screen, over the picture of its map the caller has drawn over the whole
    /// window: `card` told, and where the loading is. Like [`Self::show_leaving`] it only paints, and
    /// asks for the next frame.
    ///
    /// Its parts slide in one after another within half a second, the stage and the name first; they
    /// go together as `telling.leaving` goes to 1. With reduced motion they are simply there.
    pub fn show_battle(&self, ctx: &Context, card: &BattleCard, telling: &Telling) {
        let screen = ctx.viewport_rect();
        if !screen.is_finite() || !screen.is_positive() {
            return;
        }
        let elapsed = if telling.elapsed.is_finite() { telling.elapsed.max(0.0) } else { 0.0 };
        let page = Page::new(screen);
        let s = page.s;
        let parts = Parts::new(ctx, &page, elapsed, telling.leaving);
        let part = |delay: f64| parts.part(delay);
        // (Who fights, from the upper left: the names over the map keep clear of it, and what goes off over that.)
        let from = screen.min + page.margin;
        let width = (screen.width() * 0.34).max(1.0);
        let list = list_of(&parts.painter, &card.teams, &page, from, width);
        self.season(ctx, &parts.painter, Some((screen, list)));
        let (shade, _) = part(0.0);
        shades(&shade, screen);
        self::tags(&parts.painter, telling.tags, &page, page.screen.shrink(8.0 * page.s), list);

        // Along the foot, from the rail up: the stage; the field note at the right; the land, its name
        // and the kind of battle at the left.
        let stage_top = self.foot(ctx, &page, &parts, telling, elapsed);
        let left = screen.min.x + page.margin.x;
        let right = screen.max.x - page.margin.x;
        let room = if page.roomy() { right - left - page.note_width() - 44.0 * s } else { right - left };
        let mut y = stage_top - 24.0 * s;
        if !card.about.is_empty() {
            let (part, slip) = part(0.14);
            let about = line(&part, &card.about, strong(page.size(16.0, 11.5)), TEXT, tracking(1.3 * s), room);
            y -= about.size().y;
            metal::embossed(&part, pos2(left - slip, y), about, TEXT);
            y -= 2.0 * s;
        }
        let (part_name, slip) = part(0.07);
        for name in title(&part_name, &upper(&card.name), &page, room).into_iter().rev() {
            // (Set by their capitals: a font's line is taller than they are; with room over them for
            // the accents of those that have any.)
            let (top, base) = metal::cap_band(&name);
            let ink = name.mesh_bounds.min.y.min(top);
            y -= base - ink + 15.0 * s;
            metal::embossed(&part_name, pos2(left - slip, y - ink), name, CREAM_BRIGHT);
        }
        let (part_kind, slip) = part(0.0);
        let kind = line(&part_kind, &upper(&card.kind), strong(page.size(15.0, 10.5)), CREAM, tracking(2.0 * s), room - 48.0 * s);
        y -= kind.size().y + 9.0 * s;
        let bar = Rect::from_center_size(pos2(left - slip + (10.5 * s).max(6.5), y + kind.size().y * 0.5), vec2((21.0 * s).max(13.0), (14.0 * s).max(8.0)));
        let mut lamps = Works::new(ctx, 1.0);
        lamps.lamps(bar, 3, 3.0, Lamp::Green);
        part_kind.add(lamps.done());
        metal::embossed(&part_kind, pos2(bar.max.x + 11.0 * s, y), kind, CREAM);

        // Who fights, as far down as there is room over the name.
        let area = Rect::from_min_max(from, pos2(from.x + width, y - 26.0 * s));
        self::sides(&card.teams, &page, area, |row| part(0.12 + row as f64 * 0.035));
        crate::motion::next_frame(ctx, Duration::from_millis(16));
    }

    /// In season its weather falls over the picture, where that has any (`sky`: how much of the page, and the words that
    /// stand down its left side).
    pub(super) fn season(&self, ctx: &Context, painter: &Painter, sky: Option<(Rect, Rect)>) {
        if let Some((settings, reduced_flashes)) = &self.seasonal {
            crate::seasonal::begin(ctx, settings, *reduced_flashes);
            if let Some((sky, words)) = sky { crate::seasonal::sky(painter, sky, words); }
        }
    }

    /// What stands along the page's foot whatever loads: the rail, filled as far as the work is done,
    /// the stage over it, and the field note at the right. Returns the stage's top.
    pub(super) fn foot(&self, ctx: &Context, page: &Page, parts: &Parts, telling: &Telling, elapsed: f64) -> f32 {
        let (screen, s, time, still) = (page.screen, page.s, parts.time, parts.still);
        let left = screen.min.x + page.margin.x;
        let right = screen.max.x - page.margin.x;
        let rail = Rect::from_min_max(pos2(left, screen.max.y - page.margin.y - (24.0 * s).max(13.0)), pos2(right, screen.max.y - page.margin.y));
        let (foot, _) = parts.part(0.0);
        let last = if telling.leaving > 0.0 { last_said(ctx) } else { None };
        let (status, detail) = last.as_ref().map_or((telling.status, telling.detail), |(status, detail)| (status, detail));
        let stage_font = strong(page.size(17.0, 12.0));
        let stage = line(&foot, status, stage_font.clone(), TEXT, 0.0, right - left);
        let stage_top = rail.min.y - 13.0 * s - stage.size().y;
        self::rail(&foot, rail, telling.come, time, still);
        if self.seasonal.is_some() {
            let ends = [Rect::from_x_y_ranges(screen.min.x..=rail.min.x, rail.y_range()), Rect::from_x_y_ranges(rail.max.x..=screen.max.x, rail.y_range())];
            crate::seasonal::rail(&foot, rail, Some(ends), 12.0 * s, screen.max.y - rail.max.y);
        }
        let lamp = (14.0 * s).max(9.0);
        steel::lamp(&foot, pos2(left + lamp * 0.21 + 1.5, stage_top + stage.size().y * 0.5), lamp, Lamp::Green, 1.0);
        let words = left + lamp * 0.42 + 12.0 * s.max(0.7);
        let (before, change) = said(ctx, (status, detail), elapsed);
        let change = if still || before.as_ref().is_none_or(|(old, _)| old == status) { 1.0 } else { change };
        let (going, there) = shares(change);
        if let Some((old, _)) = before.filter(|_| going > 0.0) {
            // (A new stage takes the place of the one before, which rises out of it.)
            let mut leaving = foot.clone();
            leaving.multiply_opacity(going);
            let old = line(&leaving, &old, stage_font, TEXT, 0.0, right - words);
            metal::embossed(&leaving, pos2(words, stage_top - out_cubic(change) * 8.0 * s), old, TEXT);
        }
        let mut coming = foot.clone();
        coming.multiply_opacity(there);
        metal::embossed(&coming, pos2(words, stage_top + (1.0 - out_cubic(change)) * 8.0 * s), stage.clone(), TEXT);
        if let Some(hint) = telling.hint {
            let at = words + stage.size().x + 22.0 * s;
            let hint = line(&foot, hint, body(page.size(15.0, 11.5)), STEEL, 0.0, (right - at).max(1.0));
            foot.galley(pos2(at, stage_top + (stage.size().y - hint.size().y) * 0.5), hint, STEEL);
        }
        let spoken = if detail.is_empty() { status.to_owned() } else { format!("{status}: {detail}") };
        announce(ctx, spoken, Rect::from_min_max(pos2(left, stage_top), pos2(right, rail.max.y)));
        if page.roomy() {
            let (note, slip) = parts.part(if telling.brief { 1.3 } else { 0.30 });
            self.field_note(ctx, &note, page, pos2(right + slip, stage_top + stage.size().y), page.note_width(), time, still, telling.driver);
        }
        stage_top
    }

    /// The field note (in season the season's own take turns with them), its lines' foot and right edge
    /// at `corner`: a rule in its heading's colour beside it, running out with its time.
    #[allow(clippy::too_many_arguments)]
    fn field_note(&self, ctx: &Context, painter: &Painter, page: &Page, corner: Pos2, width: f32, time: f64, still: bool, driver: f64) {
        let s = page.s;
        // (One begun is read to its end, the driver done meanwhile or not. Held still there is one note:
        // this, once it has been that long.)
        let turn = if still { 1.0 } else { (time / HINT_SECONDS).floor() };
        let held_up = turn % 2.0 == 1.0 && driver > turn * HINT_SECONDS;
        let (label, colour, note) = if held_up { (n("A LONGER START"), WARN, if self.long_starts { DRIVER_EVERY_TIME } else { DRIVER }) } else { self.note(ctx, time) };
        let phase = time.rem_euclid(HINT_SECONDS);
        let fade = if time < 0.4 { 1.0 } else { (phase / 0.4).min((HINT_SECONDS - phase) / 0.4).clamp(0.0, 1.0) as f32 };
        let mut words = painter.clone();
        words.multiply_opacity(fade);
        let inset = 16.0 * s;
        let text = balanced(&words, t(note), body(page.size(15.5, 12.0)), TEXT, width - inset);
        let label = line(&words, t(label), strong(page.size(12.0, 10.0)), colour, tracking(1.6 * s), width - inset);
        let top = corner.y - text.size().y - 5.0 * s - label.size().y;
        let left = corner.x - inset - text.size().x.max(label.size().x);
        metal::embossed(&words, pos2(left + inset, top), label.clone(), colour);
        metal::embossed(&words, pos2(left + inset, top + label.size().y + 5.0 * s), text, TEXT);
        let rule = Rect::from_min_max(pos2(left, top + 2.0), pos2(left + (2.4 * s).max(1.6), corner.y - 1.0));
        painter.rect_filled(rule, 0.0, colour.gamma_multiply(0.28));
        let gone = if still { 0.0 } else { (phase / HINT_SECONDS) as f32 };
        words.rect_filled(Rect::from_min_max(pos2(rule.min.x, egui::lerp(rule.y_range(), gone)), rule.max), 0.0, colour);
    }
}

/// Why a start takes a minute where it takes seconds: said of the first one, and those after an update.
pub(super) const DRIVER: &str = n("Your graphics driver is preparing the game for this graphics card, as it does the first time and after an update. The next start is quick.");
/// The same with Direct3D 12, for which the driver keeps nothing of it.
pub(super) const DRIVER_EVERY_TIME: &str = n("Your graphics driver is preparing the game for this graphics card. With Direct3D 12 it does so at every start.");

/// The shades the words stand on: along the foot and down the left, dying away over the map, and a
/// little at the other edges, as a lens has it.
fn shades(painter: &Painter, screen: Rect) {
    let part = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(screen.lerp_inside(vec2(x0, y0)), screen.lerp_inside(vec2(x1, y1)));
    painter.add(shade(part(0.0, 0.46, 1.0, 1.0), vec2(0.0, 1.0), 0.86));
    painter.add(shade(part(0.0, 0.0, 0.46, 1.0), vec2(-1.0, 0.0), 0.66));
    painter.add(shade(part(0.0, 0.0, 1.0, 0.20), vec2(0.0, -1.0), 0.34));
    painter.add(shade(part(0.80, 0.0, 1.0, 1.0), vec2(1.0, 0.0), 0.36));
}

/// A shade over `rect`, darkest (`most`, of 1) at its edge `toward` (one of the four ways), dying away
/// smoothly to nothing at the other.
pub(crate) fn shade(rect: Rect, toward: egui::Vec2, most: f32) -> Mesh {
    const BANDS: u32 = 14;
    let mut mesh = Mesh::default();
    for k in 0..=BANDS {
        let f = k as f32 / BANDS as f32;
        let colour = Color32::from_black_alpha((255.0 * most * smooth(f) * (0.4 + 0.6 * f)).round() as u8);
        let (a, b) = if toward.x != 0.0 {
            let x = if toward.x > 0.0 { egui::lerp(rect.x_range(), f) } else { egui::lerp(rect.x_range(), 1.0 - f) };
            (pos2(x, rect.min.y), pos2(x, rect.max.y))
        } else {
            let y = if toward.y > 0.0 { egui::lerp(rect.y_range(), f) } else { egui::lerp(rect.y_range(), 1.0 - f) };
            (pos2(rect.min.x, y), pos2(rect.max.x, y))
        };
        mesh.colored_vertex(a, colour);
        mesh.colored_vertex(b, colour);
        if k > 0 {
            let i = k * 2;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i + 1, i);
        }
    }
    mesh
}

/// One line of text, cut short with "…" past `width`.
fn line(painter: &Painter, text: &str, font: FontId, colour: Color32, spacing: f32, width: f32) -> Arc<Galley> {
    let format = TextFormat { font_id: font, color: colour, extra_letter_spacing: spacing, ..Default::default() };
    let wrap = TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(LayoutJob { wrap, ..LayoutJob::single_section(text.to_owned(), format) })
}

/// Text over as few lines as it fits in at `width`, those as even as they can be (no last word left
/// alone).
fn balanced(painter: &Painter, text: &str, font: FontId, colour: Color32, width: f32) -> Arc<Galley> {
    let laid = |width: f32| painter.layout(text.to_owned(), font.clone(), colour, width.max(1.0));
    let full = laid(width);
    let rows = full.rows.len();
    if rows < 2 {
        return full;
    }
    let (mut lo, mut hi) = (width / rows as f32 * 0.8, width);
    for _ in 0..8 {
        let mid = (lo + hi) * 0.5;
        if laid(mid).rows.len() > rows { lo = mid } else { hi = mid }
    }
    laid(hi + 1.0)
}

/// The name's lines: as large as `room` lets it be on one, or on two when that would make it small.
fn title(painter: &Painter, name: &str, page: &Page, room: f32) -> Vec<Arc<Galley>> {
    let (most, least) = (page.size(64.0, 25.0), page.size(40.0, 19.0));
    let laid = |text: &str, size: f32| {
        let format = TextFormat { font_id: display(size), color: Color32::WHITE, extra_letter_spacing: tracking(size * 0.025), ..Default::default() };
        painter.layout_job(LayoutJob { wrap: TextWrapping::no_max_width(), ..LayoutJob::single_section(text.to_owned(), format) })
    };
    let one = laid(name, most);
    let fits = most * (room / one.size().x.max(1.0)).min(1.0);
    if fits >= least {
        return vec![if fits < most { laid(name, fits * 0.995) } else { one }];
    }
    // Broken where its halves come out most alike, each cut short should even that not do.
    let breaks = name.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i);
    let middle = breaks.min_by_key(|&i| (name[..i].chars().count() as i32 * 2 - name.chars().count() as i32).abs());
    let halves = middle.map_or(vec![name], |i| vec![name[..i].trim_end(), name[i..].trim_start()]);
    let widest = halves.iter().map(|h| laid(h, most).size().x).fold(1.0, f32::max);
    let size = (most * 0.8).min(most * room / widest * 0.995).max(least);
    halves.into_iter().map(|h| line(painter, h, display(size), Color32::WHITE, tracking(size * 0.025), room)).collect()
}

/// Who fights, as another page than this screen shows them (the companion screen's): in `area`, as many as
/// it is tall for, everything `s` times as large as here at 1600 × 900.
pub fn who_fights(painter: &Painter, area: Rect, s: f32, teams: &[Vec<Side>]) {
    sides(teams, &Page { screen: area, s, margin: egui::Vec2::ZERO }, area, |_| (painter.clone(), 0.0));
}

/// How tall that is with every one of them.
pub fn who_fights_height(s: f32, teams: &[Vec<Side>]) -> f32 {
    height(teams, &Page { screen: Rect::NOTHING, s, margin: egui::Vec2::ZERO })
}

fn height(teams: &[Vec<Side>], page: &Page) -> f32 {
    let (row, team) = rows(teams, page);
    let many = teams.iter().filter(|t| !t.is_empty()).count();
    teams.iter().map(Vec::len).sum::<usize>() as f32 * row + many.saturating_sub(1) as f32 * team
}

/// Where the list of who fights is, from `at`, `width` at most, with all of them on it: as wide as its
/// longest row ([`sides`]).
fn list_of(painter: &Painter, teams: &[Vec<Side>], page: &Page, at: Pos2, width: f32) -> Rect {
    let mut across = 0.0f32;
    for player in teams.iter().flatten() {
        let (name, about) = (named(painter, player, page, width), page.after_the_name(player, painter, width));
        across = across.max(page.before_the_name() + name.size().x + about);
    }
    if across == 0.0 { Rect::NOTHING } else { Rect::from_min_size(at, vec2(across.min(width), height(teams, page))) }
}

/// A player's name, as the list has it `width` wide.
fn named(painter: &Painter, player: &Side, page: &Page, width: f32) -> Arc<Galley> {
    line(painter, &player.name, strong(page.size(17.5, 12.0)), if player.you { TEXT_BRIGHT } else { TEXT }, 0.0, width * 0.72)
}

/// The names over a map that another page than this screen shows ([`who_fights`]), none of them outside `room`.
pub fn names(painter: &Painter, screen: Rect, room: Rect, s: f32, tags: &[Tag]) {
    self::tags(painter, tags, &Page { screen, s, margin: egui::Vec2::ZERO }, room, Rect::NOTHING);
}

/// How tall a player's row is, and what is between two teams.
fn rows(teams: &[Vec<Side>], page: &Page) -> (f32, f32) {
    let many = teams.iter().filter(|t| !t.is_empty()).count();
    let players = teams.iter().map(Vec::len).sum::<usize>();
    (page.size(29.0, 18.5), if many == 2 { page.size(34.0, 21.0) } else if players > many { page.size(12.0, 6.0) } else { 0.0 })
}

/// Who fights: a row each, their colour, their name and their side; two teams with VS between them,
/// more a little apart. Those there is no room for in `area` are counted. `part` gives each row its
/// painter and how far it still is from its place.
fn sides(teams: &[Vec<Side>], page: &Page, area: Rect, part: impl Fn(usize) -> (Painter, f32)) {
    let s = page.s;
    let many = teams.iter().filter(|t| !t.is_empty()).count();
    let players = teams.iter().map(Vec::len).sum::<usize>();
    let (left, width, foot) = (area.min.x, area.width().max(1.0), area.max.y);
    let (row, team) = rows(teams, page);
    let mut y = area.min.y;
    let (mut told, mut first) = (0, true);
    for side in teams.iter().filter(|t| !t.is_empty()) {
        if !first {
            if many == 2 && y + team + row <= foot {
                let (painter, slip) = part(told);
                let versus = line(&painter, t("VS"), display(page.size(17.0, 12.0)), CREAM, tracking(2.0 * s), width);
                let at = pos2(left - slip, y + (team - versus.size().y) * 0.5);
                let middle = y + team * 0.5;
                let from = at.x + versus.size().x + 12.0 * s;
                metal::embossed(&painter, at, versus, CREAM);
                painter.hline(from..=from + 96.0 * s, middle, Stroke::new(1.0, CREAM.gamma_multiply(0.35)));
            }
            y += team;
        }
        first = false;
        for (k, player) in side.iter().enumerate() {
            // (The last row there is room for says how many more there are, if there are: the next one may
            // be the next team's, past what is between them. With room for that alone there is no list.)
            let next = y + row * 2.0 + if k + 1 == side.len() { team } else { 0.0 };
            let last = next > foot && told + 1 < players;
            if y + row > foot || last && told == 0 {
                return;
            }
            let (painter, slip) = part(told);
            let x = left - slip;
            if last {
                let more = line(&painter, &format!("+{}", players - told), strong(page.size(16.0, 11.5)), STEEL, 0.0, width);
                painter.galley(pos2(x + 16.0 * s, y + (row - more.size().y) * 0.5), more, STEEL);
                return;
            }
            let chip = Rect::from_min_size(pos2(x, y + row * 0.16), vec2((5.0 * s).max(3.0), row * 0.68));
            painter.rect_filled(chip.expand(1.0), 0.0, Color32::from_black_alpha(170));
            painter.add(crate::metal::vgrad(chip, player.colour.lerp_to_gamma(Color32::WHITE, 0.25), player.colour));
            let ink = if player.you { TEXT_BRIGHT } else { TEXT };
            let name = named(&painter, player, page, width);
            let from = x + page.before_the_name();
            let about_at = from + name.size().x + 10.0 * s;
            let middle = y + row * 0.5;
            metal::embossed(&painter, pos2(from, middle - name.size().y * 0.5), name, ink);
            let about = line(&painter, &player.about, body(page.size(15.0, 11.0)), STEEL, 0.0, (left + width - about_at).max(1.0));
            metal::embossed(&painter, pos2(about_at, middle - about.size().y * 0.5 + 0.5), about, STEEL);
            told += 1;
            y += row;
        }
    }
}

/// The names over the map, each on a small dark plate over its place, inside `keep`; one that would cover
/// another is lifted clear of it, a line down to its place. One that would be on the `list` of who fights
/// is left out: that has the name already.
fn tags(painter: &Painter, tags: &[Tag], page: &Page, keep: Rect, list: Rect) {
    let s = page.s;
    let gap = (4.0 * s).max(2.0);
    let mut laid: Vec<Rect> = Vec::new();
    // (From the front of the map back: those in front stay where they are.)
    let mut order: Vec<&Tag> = tags.iter().filter(|t| t.shown > 0.0 && t.at.is_finite() && !t.name.is_empty()).collect();
    order.sort_by(|a, b| b.at.y.total_cmp(&a.at.y));
    for tag in order {
        let room = (page.screen.width() * 0.24).min(keep.width() - 20.0 * s).max(1.0);
        let name = line(painter, &tag.name, strong(page.size(14.5, 11.0)), TEXT_BRIGHT, tracking(0.4 * s), room);
        let size = name.size() + vec2(20.0 * s, 7.0 * s);
        let left = (tag.at.x - size.x * 0.5).min(keep.max.x - size.x).max(keep.min.x);
        let mut plate = Rect::from_min_size(pos2(left, tag.at.y - size.y - 5.0 * s), size);
        // (Lifted by more than is asked for, so that it is clear of that one then, on a small window too.)
        while let Some(under) = laid.iter().find(|r| r.expand(gap * 0.5).intersects(plate)) {
            plate = plate.translate(vec2(0.0, under.min.y - gap - plate.max.y));
        }
        if plate.min.y < keep.min.y || plate.max.y > keep.max.y || list.intersects(plate.expand(gap)) {
            continue;
        }
        laid.push(plate);
        let mut painter = painter.clone();
        painter.multiply_opacity(smooth(tag.shown));
        if tag.at.y - plate.max.y > 8.0 * s {
            painter.vline(tag.at.x, plate.max.y..=tag.at.y, Stroke::new(1.0, tag.colour.gamma_multiply(0.7)));
        }
        painter.rect_filled(plate, 0.0, Color32::from_rgba_unmultiplied(5, 11, 2, 196));
        painter.rect_filled(Rect::from_min_max(plate.min, pos2(plate.min.x + (3.0 * s).max(2.0), plate.max.y)), 0.0, tag.colour);
        let at = plate.center() - name.size() * 0.5 + vec2(1.5 * s, 0.0);
        painter.galley(at, name, TEXT_BRIGHT);
    }
}

/// The rail along the foot: a row of lights in a steel frame, alight as far as the work has `come`, bolted between two
/// conduits that run off the page.
fn rail(painter: &Painter, rect: Rect, come: f32, time: f64, still: bool) {
    let ctx = painter.ctx();
    let mut works = Works::new(ctx, steel::button_weight(rect.height()));
    let (screen, middle) = (ctx.viewport_rect(), rect.center().y);
    works.conduit(pos2(screen.min.x - 20.0, middle), pos2(rect.min.x + 3.0, middle));
    works.conduit(pos2(rect.max.x - 3.0, middle), pos2(screen.max.x + 20.0, middle));
    let glass = works.glass_of(rect);
    // (A hair under the rails; a theme's are see-through.)
    works.fill(if steel::is_themed() { glass } else { glass.expand(2.0) }, Color32::from_rgb(4, 8, 2));
    crate::progress::lit(&mut works, glass.shrink2(vec2(3.0, 1.5)), Some(crate::progress::fraction(come)), true, !still, time);
    works.button(rect);
    painter.add(works.done());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::LoadingKind;
    use egui::Shape;

    fn side(name: &str, you: bool) -> Side {
        Side { colour: Color32::from_rgb(60, 110, 240), name: name.into(), about: "Arm".into(), you }
    }

    fn card(name: &str, teams: &[usize]) -> BattleCard {
        let teams = teams.iter().enumerate().map(|(k, &n)| (0..n).map(|i| side(&format!("Commander {k}{i}"), k + i == 0)).collect()).collect();
        BattleCard { kind: "Skirmish".into(), name: name.into(), about: "Green Planet · 16 × 16 · Wind 0–3,000".into(), teams }
    }

    /// The texts painted on `size`, with where they are; faded ones left out.
    fn texts(ctx: &Context, size: egui::Vec2, card: &BattleCard, time: f64, leaving: f32, tags: &[Tag]) -> Vec<(String, Rect)> {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
        let telling = Telling { status: "Preparing battlefield", detail: "Coast To Coast", come: 0.5, elapsed: time, leaving, tags, hint: None, driver: 0.0, brief: false };
        let mut out = ctx.run_ui(input, |ui| LoadingScreen::new(LoadingKind::Game).show_battle(ui.ctx(), card, &telling));
        out.textures_delta.clear();
        let mut found: Vec<(String, Rect)> = Vec::new();
        for clipped in out.shapes {
            if let Shape::Text(text) = clipped.shape && text.opacity_factor > 0.02 {
                let rect = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                let words = text.galley.text().to_owned();
                // (Polished steel is the same words over and over, a band at a time.)
                match found.iter_mut().find(|(w, r)| *w == words && r.expand(8.0).contains_rect(rect)) {
                    Some((_, r)) => *r = r.union(rect),
                    None => found.push((words, rect)),
                }
            }
        }
        found
    }

    fn context() -> Context {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx
    }

    /// On every window, with a long name and with ten players, all of it is inside the window and none
    /// of it over another part; the name, the stage and the kind of battle are always there.
    #[test]
    fn the_words_fit_every_window() {
        let ctx = context();
        for name in ["Coast To Coast", "The Long Way Round to the Great Northern Divide", "Oberflächenverteidigungsanlage", "X"] {
            for teams in [&[1, 1][..], &[4, 4], &[1; 10], &[2, 2, 2], &[]] {
                let card = card(name, teams);
                for size in [vec2(320.0, 240.0), vec2(480.0, 270.0), vec2(640.0, 360.0), vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(1080.0, 1920.0), vec2(3440.0, 1440.0), vec2(3840.0, 2160.0)] {
                    let bounds = Rect::from_min_size(Pos2::ZERO, size);
                    let words = texts(&ctx, size, &card, 2.0, 0.0, &[]);
                    for (text, rect) in &words {
                        assert!(bounds.expand(1.0).contains_rect(*rect), "{text:?} outside {size:?}: {rect:?}");
                    }
                    for (i, (a, ra)) in words.iter().enumerate() {
                        for (b, rb) in &words[i + 1..] {
                            assert!(!ra.shrink(2.0).intersects(rb.shrink(2.0)), "{a:?} {ra:?} over {b:?} {rb:?} at {size:?}");
                        }
                    }
                    assert!(words.iter().any(|(t, _)| t == "Preparing battlefield") && words.iter().any(|(t, _)| t == "SKIRMISH"), "{size:?}: {words:?}");
                    let letters = |s: &str| s.chars().filter(|c| c.is_alphabetic()).collect::<String>();
                    let shown: String = words.iter().map(|(t, _)| letters(t)).collect();
                    let first = letters(&upper(name)).chars().take(6).collect::<String>();
                    assert!(shown.contains(&first), "its name at {size:?}: {words:?}");
                }
            }
        }
    }

    /// In season something of it falls before the land and lies on the bar, in every window; nothing hangs over a word, however
    /// many fight.
    #[test]
    fn in_season_the_words_are_clear() {
        use crate::seasonal::{hangs, idle, of_a_season, over};
        for seasonal_theme in crate::seasonal::tests::THEMES {
            let ctx = context();
            let screen = LoadingScreen::new(LoadingKind::Game).with_seasonal(&ta_config::Launcher { seasonal_theme, ..Default::default() }, false);
            for size in [vec2(480.0, 270.0), vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(1080.0, 1920.0), vec2(3440.0, 1440.0)] {
                for teams in [&[1, 1][..], &[4, 4], &[1; 10]] {
                    let card = card("Coast To Coast", teams);
                    let shown = |time: f64| {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
                        let telling = Telling { status: "Preparing battlefield", detail: "Coast To Coast", come: 0.5, elapsed: time, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief: false };
                        let mut out = ctx.run_ui(input, |ui| screen.show_battle(ui.ctx(), &card, &telling));
                        out.textures_delta.clear();
                        out.shapes
                    };
                    let until = std::time::Instant::now() + Duration::from_secs(60);
                    while { shown(2.0); !idle(&ctx) } {
                        assert!(std::time::Instant::now() < until, "the season never comes");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    shown(2.0);
                    let there = shown(3.0);
                    let what = format!("{seasonal_theme:?} at {size:?}, {teams:?}");
                    assert_eq!(over(&ctx, &there), Vec::<String>::new(), "{what}");
                    assert!(hangs(&ctx, &there).iter().all(|(_, at)| at.min.y > 0.8 * size.y), "{what}");
                    // (What falls is behind everything that is written.)
                    let first = there.iter().position(|clipped| matches!(clipped.shape, Shape::Text(_))).expect("words");
                    assert!(there[..first].iter().any(|clipped| of_a_season(&ctx, &clipped.shape)), "{what}: nothing in the air");
                }
            }
        }
    }

    /// New Year's shells go off over the land, beside who fights and never behind them.
    #[test]
    fn new_years_shells_open_beside_who_fights() {
        use crate::seasonal::{idle, of_a_season};
        let (ctx, size) = (context(), vec2(1600.0, 900.0));
        let screen = LoadingScreen::new(LoadingKind::Game).with_seasonal(&ta_config::Launcher { seasonal_theme: ta_config::SeasonalTheme::NewYear, ..Default::default() }, false);
        let card = card("Coast To Coast", &[4, 4]);
        let mut list = Rect::NOTHING;
        let mut lights = |time: f64| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
            let telling = Telling { status: "Preparing battlefield", detail: "Coast To Coast", come: 0.5, elapsed: time, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief: false };
            let mut out = ctx.run_ui(input, |ui| {
                screen.show_battle(ui.ctx(), &card, &telling);
                let page = Page::new(ui.ctx().viewport_rect());
                list = list_of(ui.painter(), &card.teams, &page, page.screen.min + page.margin, page.screen.width() * 0.34);
            });
            out.textures_delta.clear();
            // (Before anything is written; light covers nothing: the foil in the air does.)
            let first = out.shapes.iter().position(|clipped| matches!(clipped.shape, Shape::Text(_))).expect("words");
            let air = out.shapes.drain(..first).filter(|clipped| of_a_season(&ctx, &clipped.shape));
            air.flat_map(|clipped| if let Shape::Mesh(mesh) = clipped.shape { std::sync::Arc::unwrap_or_clone(mesh).vertices } else { Vec::new() })
                .filter(|v| v.color.a() == 0 && v.color != Color32::TRANSPARENT)
                .map(|v| v.pos)
                .collect::<Vec<_>>()
        };
        let until = std::time::Instant::now() + Duration::from_secs(60);
        while { lights(1.0); !idle(&ctx) } {
            assert!(std::time::Instant::now() < until, "the season never comes");
            std::thread::sleep(Duration::from_millis(5));
        }
        let seen: Vec<Pos2> = (0..60).flat_map(|step| lights(2.0 + step as f64 * 0.37)).collect();
        assert!(!seen.is_empty() && list.width() > 100.0 && list.height() > 200.0, "{} lights, who fights at {list:?}", seen.len());
        assert!(seen.iter().all(|at| !list.contains(*at)), "light behind who fights, at {list:?}");
    }

    /// Those there is no room for are counted; with room, everyone is named, and two teams have VS
    /// between them.
    #[test]
    fn everyone_who_fights_is_told() {
        let ctx = context();
        let named = |size, card: &BattleCard| texts(&ctx, size, card, 2.0, 0.0, &[]).into_iter().filter(|(t, _)| t.starts_with("Commander")).count();
        let ten = card("Coast To Coast", &[1; 10]);
        assert_eq!(named(vec2(1600.0, 900.0), &ten), 10);
        let small = texts(&ctx, vec2(480.0, 270.0), &ten, 2.0, 0.0, &[]);
        let there = small.iter().filter(|(t, _)| t.starts_with("Commander")).count();
        assert!(there < 10 && small.iter().any(|(t, _)| *t == format!("+{}", 10 - there)), "{small:?}");
        // (However tall the window is, and wherever between two teams the room ends.)
        for teams in [&[1, 1][..], &[2, 2], &[3, 1], &[1, 1, 1], &[4, 4]] {
            let (all, card) = (teams.iter().sum::<usize>(), card("Coast To Coast", teams));
            for tall in (200..500).step_by(7) {
                let words = texts(&ctx, vec2(640.0, tall as f32), &card, 2.0, 0.0, &[]);
                let there = words.iter().filter(|(t, _)| t.starts_with("Commander")).count();
                let more: usize = words.iter().find_map(|(t, _)| t.strip_prefix('+')?.parse().ok()).unwrap_or(0);
                assert!(there + more == all && there > 0 || there + more == 0, "{teams:?} at {tall}: {there} and {more} more");
            }
        }
        let versus = |teams: &[usize]| texts(&ctx, vec2(1600.0, 900.0), &card("Coast To Coast", teams), 2.0, 0.0, &[]).iter().filter(|(t, _)| t == "VS").count();
        assert_eq!((versus(&[1, 1]), versus(&[3, 2]), versus(&[1, 1, 1]), versus(&[2])), (1, 1, 0, 0));
    }

    /// The stage of loading is there from the first frame, the rest within the half second after it;
    /// going, all of it goes.
    #[test]
    fn the_words_come_and_go() {
        let ctx = context();
        let card = card("Coast To Coast", &[1, 1]);
        let size = vec2(1600.0, 900.0);
        texts(&ctx, size, &card, 0.0, 0.0, &[]);
        let up = texts(&ctx, size, &card, 0.12, 0.0, &[]);
        assert!(up.iter().any(|(t, _)| t == "Preparing battlefield"), "{up:?}");
        let there = texts(&ctx, size, &card, 1.0, 0.0, &[]);
        assert!(["COAST TO COAST", "SKIRMISH", "FIELD NOTES", "VS", "Commander 00"].iter().all(|w| there.iter().any(|(t, _)| t == w)), "{there:?}");
        assert!(texts(&ctx, size, &card, 1.2, 1.0, &[]).is_empty());
        // Held still, all of it is there at once.
        let ctx = context();
        crate::motion::set_reduced(&ctx, true);
        let first = texts(&ctx, size, &card, 0.0, 0.0, &[]);
        assert!(["COAST TO COAST", "FIELD NOTES", "Commander 10"].iter().all(|w| first.iter().any(|(t, _)| t == w)), "{first:?}");
    }

    /// A stage told as the screen goes comes too late to be read: it goes with the one it had.
    #[test]
    fn on_its_way_out_it_says_what_it_said() {
        let ctx = context();
        let card = card("Coast To Coast", &[1, 1]);
        let says = |status: &str, time: f64, leaving: f32| -> Vec<String> {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(time), ..Default::default() };
            let telling = Telling { status, detail: "", come: 1.0, elapsed: time, leaving, tags: &[], hint: None, driver: 0.0, brief: false };
            let mut out = ctx.run_ui(input, |ui| LoadingScreen::new(LoadingKind::Game).show_battle(ui.ctx(), &card, &telling));
            out.textures_delta.clear();
            out.shapes.into_iter().filter_map(|clipped| match clipped.shape {
                Shape::Text(text) if text.opacity_factor > 0.02 && text.galley.text().starts_with("Preparing") => Some(text.galley.text().to_owned()),
                _ => None,
            }).collect()
        };
        says("Preparing battlefield", 1.0, 0.0);
        for (time, leaving) in [(2.0, 0.1), (2.05, 0.4), (2.1, 0.7)] {
            let words = says("Preparing command centre", time, leaving);
            assert!(!words.is_empty() && words.iter().all(|w| w == "Preparing battlefield"), "{leaving}: {words:?}");
        }
        // Staying, it says the new one.
        let ctx = context();
        crate::motion::set_reduced(&ctx, true);
        let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(3.0), ..Default::default() };
        for status in ["Preparing battlefield", "Preparing command centre"] {
            let telling = Telling { status, detail: "", come: 1.0, elapsed: 3.0, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief: false };
            let mut out = ctx.run_ui(input(), |ui| LoadingScreen::new(LoadingKind::Game).show_battle(ui.ctx(), &card, &telling));
            out.textures_delta.clear();
            assert!(out.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(text) if text.galley.text() == status)), "{status}");
        }
    }

    /// Names over the map stay clear of one another, and those behind the viewer or outside the window
    /// are left out.
    #[test]
    fn names_over_the_map_keep_clear_of_one_another() {
        let ctx = context();
        let called = |x: f32, y: f32, name: &str| Tag { at: pos2(x, y), colour: Color32::RED, name: name.into(), shown: 1.0 };
        // (On a small window as well: 1366 × 768 with the interface twice as large.)
        for (size, x) in [(vec2(1600.0, 900.0), 900.0), (vec2(1600.0, 900.0), 1590.0), (vec2(683.0, 384.0), 400.0), (vec2(683.0, 384.0), 676.0), (vec2(480.0, 270.0), 4.0)] {
            let y = size.y * 0.45;
            let tags = [called(x, y, "Anna"), called(x + 4.0, y + 4.0, "Ben"), called(x - 4.0, y - 4.0, "Chris"), called(x, -50.0, "Away"), called(f32::NAN, 10.0, "Behind")];
            let words = texts(&ctx, size, &card("Coast To Coast", &[]), 2.0, 0.0, &tags);
            let there: Vec<_> = words.iter().filter(|(t, _)| ["Anna", "Ben", "Chris", "Away", "Behind"].contains(&t.as_str())).collect();
            assert_eq!(there.len(), 3, "{there:?}");
            for (i, (a, ra)) in there.iter().enumerate() {
                assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(*ra), "{a} outside {size:?}: {ra:?}");
                for (b, rb) in &there[i + 1..] {
                    assert!(!ra.intersects(*rb), "{a} over {b} at {size:?}");
                }
            }
        }
    }

    /// In a small window the map is under the list of who fights as well: no name over it is on one there.
    #[test]
    fn names_over_the_map_keep_clear_of_the_list() {
        let ctx = context();
        for size in [vec2(640.0, 360.0), vec2(1067.0, 600.0), vec2(1600.0, 900.0)] {
            let at = |k: usize| pos2(size.x * (0.04 + 0.07 * (k % 4) as f32), size.y * (0.08 + 0.05 * k as f32));
            let mut tags: Vec<Tag> = (0..12).map(|k| Tag { at: at(k), colour: Color32::RED, name: format!("Place {k}"), shown: 1.0 }).collect();
            tags.push(Tag { at: pos2(size.x * 0.7, size.y * 0.4), name: "Place 12".into(), ..tags[0].clone() });
            let words = texts(&ctx, size, &card("Coast To Coast", &[4, 4]), 2.0, 0.0, &tags);
            let (places, list): (Vec<_>, Vec<_>) = words.iter().filter(|(t, _)| t.starts_with("Place") || t.starts_with("Commander") || t == "Arm" || t == "VS").partition(|(t, _)| t.starts_with("Place"));
            assert!(!list.is_empty() && places.iter().any(|(t, _)| t == "Place 12"), "{size:?}: {words:?}");
            for (name, a) in &places {
                for (row, b) in &list {
                    assert!(!a.intersects(*b), "{name} {a:?} on {row}'s row {b:?} at {size:?}");
                }
            }
        }
    }

    /// The stage goes on being told to those who have the screen read to them, on the same live node as
    /// the other loading screen's.
    #[test]
    fn the_stage_is_told_aloud() {
        let ctx = context();
        ctx.enable_accesskit();
        let telling = Telling { status: "Preparing battlefield", detail: "Coast To Coast", come: 0.5, elapsed: 1.0, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief: false };
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| LoadingScreen::new(LoadingKind::Game).show_battle(ui.ctx(), &card("Coast To Coast", &[1, 1]), &telling));
        out.textures_delta.clear();
        let id = Id::new("ta_ui::loading_status").accesskit_id();
        let tree = out.platform_output.accesskit_update.expect("a tree");
        let node = tree.nodes.into_iter().find(|(i, _)| *i == id).expect("the stage").1;
        assert_eq!((node.role(), node.label()), (egui::accesskit::Role::Status, Some("Preparing battlefield: Coast To Coast")));
    }
}
