//! The commander's plate, at the head of the Profile page: a screen with their rank's insignia in its left bay, a
//! piece of metal that turns to the pointer (`crate::foundry`), or their own picture with the insignia in its corner;
//! beside it their rank and their words, the way to the next rank as a row of lights, and their career in numbers,
//! each running on from what it was to what it has become.
//!
//! With another commander taking over, the last one's insignia turns away and theirs comes round in its place, their
//! rank is stamped where the other's stood and their army's colour runs along the conduits. The page stays where it
//! is: what they have done is read behind it.

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use egui::emath::TSTransform;
use egui::epaint::TextShape;
use egui::{Color32, Context, Galley, Id, Painter, Pos2, Rangef, Rect, Response, RichText, Sense, Shape, Stroke, TextureHandle, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement};
use ta_config::profiles::{Allegiance, Career, MAX_STARS, Profile, RANKS, STAR_XP, rank_threshold};
use ta_ui::i18n::{grouped, t, tf};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::land::Stage;
use super::posters;
use crate::app::LauncherApp;
use crate::foundry::{self, Foundry, Piece, Stance};
use crate::library::screen::{self, Screen, by, level_with, lettered, standing_on};
use crate::relief::{Look, Place, Source};
use crate::theme::*;
use crate::widgets;

/// How tall the plate's screen stands, conduit to conduit, in a small window and in a large one: its parts are laid out
/// as in the large one.
const TALL: (f32, f32) = (142.0, 190.0);
/// The most lands looked for a picture of, those won on most first.
const GROUNDS: usize = 3;

/// How tall the plate's screen stands, conduit to conduit, under a steel of this `weight`.
pub(crate) fn tall(weight: f32) -> f32 {
    by(weight, TALL.0, TALL.1).round()
}

/// The career's numbers, in the order they stand in: battles, victories, seconds, achievements, XP; and
/// how far the commander is along the ranks, in levels.
type Numbers = [f64; 6];
const BATTLES: usize = 0;
const WON: usize = 1;
const TIME: usize = 2;
const EARNED: usize = 3;
const LEVEL: usize = 5;

fn numbers(career: &Career) -> Numbers {
    let rank = career.rank();
    let earned = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).count();
    let level = f64::from(rank.level + rank.stars) + f64::from(rank.progress);
    [career.matches_finished as f64, career.wins as f64, career.played_seconds as f64, earned as f64, career.total_xp() as f64, level]
}

/// The commander's land, beside their plate: its picture and how far that has come up, and which it is with how often it
/// was won on, a model of it on a plate of its own (none: the world from orbit, across all of the picture).
pub(crate) struct Ground {
    pub(super) picture: TextureHandle,
    pub(super) come: f32,
    pub(super) of: Option<(String, u64)>,
}

/// Who the plate is of, as far as it is known.
pub(crate) struct Who<'a> {
    pub profile: &'a Profile,
    /// None: it is not read yet.
    pub career: Option<&'a Career>,
    pub portrait: Option<TextureHandle>,
}

/// What the player asked for in the service record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Edit,
    Battles,
    Achievements,
    /// The medals still to be earned.
    ToEarn,
    /// The battle whose record goes by this, among the others.
    Battle(String),
    /// This one, by its place in the list of them.
    Achievement(usize),
    /// These shown on their plate, in place of those there.
    Showcase(Vec<String>),
    /// A battle's replay.
    Watch(PathBuf),
    /// A picture, by itself.
    Picture(PathBuf),
    /// The game, started with these.
    Play(Vec<std::ffi::OsString>),
}

/// What the plate keeps from one frame to the next.
#[derive(Default)]
pub(crate) struct Plate {
    /// The numbers on their way: from what, to what, since when (egui's time).
    run: Option<(Numbers, Numbers, f64)>,
    /// The frame it was drawn in last, when it came into sight, and the side its insignia came from then.
    drawn: u64,
    came: f64,
    side: f32,
    change: Option<Change>,
    /// How the model of the land stood last: turned to the pointer (radians, to the right and down), and how
    /// large it is (pixels).
    pub(super) model: Option<(Vec2, [usize; 2])>,
}

/// Another commander taking over.
struct Change {
    /// The insignia that goes.
    old: Option<usize>,
    since: Option<f64>,
    /// When the new one's rank was stamped.
    stamped: Option<f64>,
}

/// How long the old insignia takes to turn away, the new one to come round, a rank to be stamped, the
/// colours to run along the conduits; how long the insignia swings as the page comes, and the numbers run.
const AWAY: f32 = 0.18;
const ROUND: f32 = 0.42;
const STAMP: f32 = 0.14;
const COLOURS: f32 = 0.75;
const SWING: f32 = 0.55;
const RUN: f32 = 0.9;

impl Plate {
    /// Another commander takes over from one whose insignia was `old`.
    pub(crate) fn hand_over(&mut self, old: Option<usize>) {
        self.change = Some(Change { old, since: None, stamped: None });
    }

    /// The rank of the commander who goes, and how far they have gone (0 to 1), while they are going.
    fn going(&self, now: f64) -> Option<(usize, f32)> {
        let change = self.change.as_ref()?;
        let gone = change.since.map_or(0.0, |since| motion::progress(now, since, AWAY));
        change.old.filter(|_| gone < 1.0).map(|old| (old, gone))
    }

    /// The insignia that hangs there now and how far it is turned (radians), `grade` being the commander's
    /// (none: not known yet).
    fn hanging(&mut self, ctx: &Context, now: f64, grade: Option<usize>) -> (Option<usize>, f32) {
        if let Some(change) = &mut self.change {
            ctx.request_repaint();
            let since = *change.since.get_or_insert(now);
            let away = motion::progress(now, since, AWAY);
            if away < 1.0 && change.old.is_some() {
                return (change.old, FRAC_PI_2 * motion::in_cubic(away));
            }
            // (They are known by what they have done: it comes once that is read.)
            let Some(grade) = grade else { return (None, 0.0) };
            let stamped = *change.stamped.get_or_insert_with(|| {
                ta_ui::sound::play(ctx, ta_ui::sound::UiSound::BigButton);
                now
            });
            let round = motion::progress(now, stamped, ROUND);
            if round < 1.0 {
                return (Some(grade), -FRAC_PI_2 * (1.0 - motion::out_back(round, 1.5)));
            }
            if motion::progress(now, since, COLOURS) >= 1.0 {
                self.change = None;
            }
            return (Some(grade), 0.0);
        }
        let come = motion::progress(now, self.came, SWING);
        if come < 1.0 {
            ctx.request_repaint();
        }
        (grade, self.side * (1.0 - motion::out_back(come, 1.1)))
    }

    /// The numbers as they are now on their way to `to`.
    fn running(&mut self, ctx: &Context, now: f64, to: Numbers, moves: bool) -> Numbers {
        let at = |(from, to, since): &(Numbers, Numbers, f64)| {
            let run = f64::from(motion::out_cubic(motion::progress(now, *since, RUN)));
            std::array::from_fn(|k| from[k] + (to[k] - from[k]) * run)
        };
        if self.run.as_ref().is_none_or(|(_, last, _)| *last != to) {
            let from = self.run.as_ref().map_or([0.0; 6], at);
            self.run = Some((if moves { from } else { to }, to, now));
        }
        let run = self.run.as_ref().expect("made above");
        if motion::progress(now, run.2, RUN) < 1.0 && run.0 != run.1 {
            ctx.request_repaint();
        }
        at(run)
    }

    /// The plate on its `screen`. `settled`: as it stands once it has come (a capture's).
    pub(crate) fn show(&mut self, ui: &mut Ui, foundry: &mut Foundry, who: &Who, screen: &Screen, settled: bool) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let (rect, weight) = (screen.path, screen.weight);
        let plan = Plan::of(rect.size(), weight);
        let plate = ui.interact(rect, ui.id().with("commanders_plate"), Sense::hover());
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let moves = !settled && !motion::still(&ctx);
        // (It was not there the frame before: it comes, from the other side than the last time; whoever took over
        // meanwhile has.)
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame {
            (self.came, self.change) = (now, None);
            self.side = if self.side < 0.0 { 1.0 } else { -1.0 };
        }
        self.drawn = frame;
        if !moves {
            (self.change, self.came) = (None, f64::NEG_INFINITY);
        }
        let rank = who.career.map(Career::rank);
        let grade = rank.as_ref().map(|rank| rank.grade);
        let (hangs, spin) = self.hanging(&ctx, now, grade);
        let stamp = self.change.as_ref().map(|change| change.stamped.map_or(0.0, |since| motion::progress(now, since, STAMP)));
        let known = who.career.map(numbers).or(self.run.map(|(_, to, _)| to).filter(|_| self.change.is_some()));
        let shown = known.map(|to| self.running(&ctx, now, to, moves));
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let painter = ui.painter().clone();
        screen.glass(ui);

        // Whose it is.
        let label = [who.profile.name.clone(), rank.as_ref().map(ta_ui::profiles::rank_line).unwrap_or_default(), who.profile.motto.clone()];
        plate.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label.iter().filter(|words| !words.is_empty()).cloned().collect::<Vec<_>>().join(", ")));
        let bay = place(plan.bay);
        if let Some(portrait) = &who.portrait {
            // (Their own picture fills the bay; the insignia is on its corner.)
            let size = portrait.size_vec2();
            painter.image(portrait.id(), bay, crate::library::fill_uv(size.x / size.y.max(1.0), bay.aspect_ratio()), Color32::WHITE);
            painter.add(metal::shade_inside(bay, 14.0 * weight, 0.75));
        }
        let insignia = place(if who.portrait.is_some() { plan.corner } else { plan.insignia });
        let stance = foundry::follows(ui, plate.id.with("stance"), insignia, rect);

        // What they are, and what they say; how far along the ranks.
        let words = Rangef::new(rect.min.x + plan.words.min, rect.min.x + plan.words.max);
        let y = |at: f32| rect.min.y + plan.down(at);
        if let Some(rank) = &rank {
            let level = if rank.stars > 0 { rank.level } else { shown.map_or(rank.level, |shown| (shown[LEVEL].floor().max(1.0) as u32).min(rank.level)) };
            let figure = widgets::galley(ui, RichText::new(level.to_string()).font(display(by(weight, 31.0, 40.0))));
            let caption = widgets::galley(ui, RichText::new(ta_ui::i18n::upper(t("Level"))).font(ta_ui::theme::label(by(weight, 11.0, 12.4))));
            let at = words.max - figure.size().x;
            let level = at - by(weight, 7.0, 10.0) - caption.size().x;
            painter.galley_with_override_text_color(standing_on(&caption, level, y(47.0)), caption, STEEL);
            metal::embossed(&painter, standing_on(&figure, at, y(47.0)), figure, TEXT_BRIGHT);
            let seal = by(weight, 17.0, 21.0);
            let room = level - by(weight, 12.0, 16.0) - words.min - seal - 9.0;
            let titled = |grade: usize, stars: u32| {
                let title = ta_ui::i18n::upper(t(RANKS[grade].1));
                let title = if stars > 0 { format!("{title}  \u{2605}{stars}") } else { title };
                widgets::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)), by(weight, 17.0, 21.0), room, 0.7)
            };
            let title = titled(rank.grade, rank.stars);
            let at = standing_on(&title, words.min, y(41.0));
            let across = title.size().x;
            match stamp {
                Some(stamp) if stamp < 1.0 => stamped(&painter, at, title, stamp),
                _ => lettered(ui, at, title, TEXT_BRIGHT),
            }
            // (Whoever goes steps back behind their insignia as it turns away.)
            if let Some((old, gone)) = self.going(now) {
                let title = titled(old, 0);
                painter.galley_with_override_text_color(standing_on(&title, words.min - 26.0 * motion::in_cubic(gone), y(41.0)), title, TEXT_BRIGHT.gamma_multiply(1.0 - gone));
            }
            if stamp.is_none_or(|stamp| stamp >= 1.0) {
                let side = Rect::from_center_size(pos2(words.min + across + 9.0 + seal / 2.0, y(32.0)), Vec2::splat(seal));
                ta_ui::profiles::seal(&painter, side, who.profile.allegiance);
            }
        }
        if !who.profile.motto.is_empty() {
            let said = format!("\u{201c}{}\u{201d}", who.profile.motto);
            let motto = widgets::fitted_galley(ui, |size| RichText::new(&said).font(body(size)).italics(), by(weight, 13.0, 15.0), words.span(), 0.8);
            painter.galley_with_override_text_color(level_with(&motto, words.min, y(58.0)), motto, TEXT);
        }
        let mut asked = None;
        if let Some(career) = who.career {
            road(ui, plate.id, screen, words, &y, career, shown.map_or(0.0, |shown| shown[LEVEL]));
        }
        if let Some(number) = figures(ui, plate.id, words, &y, who, shown, &plan) {
            asked = Some(number);
        }

        screen.steel(ui, |works| works.divider(bay.max.x, rect.min.y, rect.max.y));
        if let Some(since) = self.change.as_ref().and_then(|change| change.since) {
            colours(&painter, rect, bay.center().y, 2.0 * steel::half(weight), colour_of(who.profile.allegiance), motion::progress(now, since, COLOURS));
        }
        // The insignia, over the steel as it swings.
        let hung = Stance { right: stance.right + spin, ..stance };
        let badge = ui.interact(insignia.shrink2(vec2(insignia.width() * 0.17, insignia.width() * 0.06)), plate.id.with("insignia"), Sense::hover());
        if let Some(grade) = hangs {
            foundry.paint(ui, &painter, insignia, Piece::Insignia(grade), hung, 1.0, 1.0);
        }
        if let Some(rank) = &rank {
            badge.hover_tip_ui(|ui| {
                ui.label(RichText::new(ta_ui::profiles::rank_line(rank)).font(strong(13.0)).color(CREAM));
                ui.label(RichText::new(ta_ui::profiles::next_rank_text(rank)).color(STEEL));
            });
        }
        asked
    }
}

/// Where the plate's parts stand, from the corner of the line its conduits run along.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    size: Vec2,
    /// The insignia's bay, as far as the bar after it, and the insignia in its middle; or small in its corner, over the
    /// commander's own picture.
    bay: Rect,
    insignia: Rect,
    corner: Rect,
    /// From where to where the words stand beside it.
    words: Rangef,
    /// How many of the numbers there is the room for.
    numbers: usize,
}

impl Plan {
    fn of(size: Vec2, weight: f32) -> Plan {
        let bay = Rect::from_min_size(Pos2::ZERO, vec2((180.0 * size.y / TALL.1).min(size.x * 0.34).round(), size.y));
        let insignia = Rect::from_center_size(bay.center(), Vec2::splat((size.y * 0.9).min(bay.width() * 1.12).round()));
        let small = (bay.width().min(bay.height()) * 0.5).round();
        let corner = Rect::from_min_size(bay.max - vec2(small * 0.92, small + 4.0), Vec2::splat(small));
        let inset = by(weight, 14.0, 20.0).round();
        let words = Rangef::new(bay.max.x + inset, size.x - inset);
        Plan { size, bay, insignia, corner, words, numbers: ((words.span() / LEAST_NUMBER).floor() as usize).clamp(2, 5) }
    }

    /// How far down stands what is `at` in the large window's plate.
    fn down(&self, at: f32) -> f32 {
        at * self.size.y / TALL.1
    }
}

/// The least a number of the career takes of the plate's width.
const LEAST_NUMBER: f32 = 76.0;

/// An army's colour, as its seal has it.
fn colour_of(side: Allegiance) -> Color32 {
    match side {
        Allegiance::Arm => Color32::from_rgb(74, 146, 226),
        Allegiance::Core => Color32::from_rgb(216, 62, 58),
    }
}

/// An army's colour on its way along the conduits `path`, so `wide`, both ways round from the left at `y`: `run` of the
/// way (0 to 1), bright at its head.
fn colours(painter: &Painter, path: Rect, y: f32, wide: f32, colour: Color32, run: f32) {
    if run >= 1.0 {
        return;
    }
    let half = path.height() + path.width();
    let reach = motion::in_out_cubic(run) * (half + 160.0);
    for up in [true, false] {
        let corners = {
            let (first, last) = if up { (path.min.y, path.max.y) } else { (path.max.y, path.min.y) };
            [pos2(path.min.x, y), pos2(path.min.x, first), pos2(path.max.x, first), pos2(path.max.x, last)]
        };
        // (Where the conduits are `along` from where it set out; none past the far side.)
        let at = |mut along: f32| {
            for leg in corners.windows(2) {
                let length = (leg[1] - leg[0]).length();
                if along <= length {
                    return Some(leg[0] + (leg[1] - leg[0]) * (along.max(0.0) / length.max(0.1)));
                }
                along -= length;
            }
            None
        };
        const STEP: f32 = 7.0;
        let mut k = 0.0f32;
        while k < 150.0 {
            let bright = (1.0 - k / 150.0).powi(2);
            if reach - k > 0.0 && let (Some(a), Some(b)) = (at(reach - k), at(reach - k - STEP)) {
                let [r, g, b2, _] = colour.lerp_to_gamma(Color32::WHITE, 0.45 * bright).to_array().map(|v| (f32::from(v) * bright) as u8);
                painter.line_segment([a, b], Stroke::new(wide, Color32::from_rgba_premultiplied(r, g, b2, 0)));
            }
            k += STEP;
        }
        if let Some(head) = at(reach) {
            widgets::soft_glow(painter, head, 1.0, 26.0, colour.gamma_multiply(0.6));
        }
    }
}

/// `galley` at `pos` as it is stamped: down from half as large again onto the plate, `t` of the way (0 to 1).
fn stamped(painter: &Painter, pos: Pos2, galley: std::sync::Arc<Galley>, t: f32) {
    if t <= 0.0 {
        return;
    }
    let scale = 1.5 - 0.5 * motion::in_cubic(t);
    let middle = pos + galley.size() * 0.5;
    let mut shape = Shape::Text(TextShape::new(pos, galley, TEXT_BRIGHT.gamma_multiply(t)).with_override_text_color(TEXT_BRIGHT.gamma_multiply(t)));
    shape.transform(TSTransform::new(middle.to_vec2() * (1.0 - scale), scale));
    painter.add(shape);
}

/// The achievements a commander shows: those they chose, or else the rarest they have.
pub(super) fn showcase(profile: &Profile, career: &Career) -> Vec<&'static Achievement> {
    let chosen = achievements::on_show(&profile.showcase, career);
    if !chosen.is_empty() {
        return chosen;
    }
    let mut earned: Vec<_> = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).collect();
    earned.sort_by_key(|a| (std::cmp::Reverse(a.tier.reward()), std::cmp::Reverse(career.achievements.get(a.id).copied())));
    earned.truncate(ta_config::profiles::MAX_SHOWCASE);
    earned
}

/// The medals a commander shows, side by side across `room`. Returns the one clicked.
pub(super) fn worn(ui: &mut Ui, foundry: &mut Foundry, id: Id, room: Rect, shown: &[&'static Achievement]) -> Option<usize> {
    let most = ta_config::profiles::MAX_SHOWCASE as f32;
    let side = room.height().min((room.width() - 4.0 * (most - 1.0)) / most);
    let pitch = (room.width() - side) / (most - 1.0);
    let mut clicked = None;
    for (k, a) in shown.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(room.min.x + k as f32 * pitch.min(side * 1.24), room.min.y), Vec2::splat(side));
        let response = ui.interact(rect, id.with(("medal", k)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t(a.name)));
        widgets::reveal_focus(ui, &response);
        medal(ui, foundry, rect, Piece::Medal(a.index()), 1.0, 1.0, &response);
        widgets::focus_ring(ui, &response, rect);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip_ui(|ui| {
            ui.label(RichText::new(t(a.name)).font(strong(13.0)).color(ta_ui::badges::tier_color(a.tier)));
            ui.label(RichText::new(t(a.description)).color(TEXT));
        });
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            clicked = Some(a.index());
        }
    }
    clicked
}

/// A medal among others at `rect`, `cast` of it (0 to 1), in as much `light` (0 to 1): its picture; under the
/// pointer it comes nearer, a piece of metal that turns to it.
pub(super) fn medal(ui: &Ui, foundry: &mut Foundry, rect: Rect, piece: Piece, cast: f32, light: f32, response: &Response) {
    let on = response.hovered() || response.has_focus();
    let hot = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("hot"), on, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 }));
    let at = rect.expand(rect.width() * 0.11 * hot);
    if hot < 1.0 {
        let light = Color32::from_gray((255.0 * egui::lerp(light..=1.0, hot)) as u8);
        ta_ui::badges::paint_piece(ui.ctx(), ui.painter(), at, piece, cast, light);
    }
    if hot > 0.0 {
        let stance = foundry::follows(ui, response.id.with("stance"), rect, rect.expand(4.0));
        foundry.paint(ui, ui.painter(), at, piece, stance, cast, hot);
    }
}

/// How far a commander at `level` is from their rank to the next (0 to 1), and what is ahead of them in words: the next
/// rank, and what it takes; past the last of them, a star for every hundred thousand XP.
fn ahead(career: &Career, level: f64) -> (f32, String) {
    let rank = career.rank();
    match rank.next {
        Some((title, next)) => {
            let from = f64::from(RANKS[rank.grade].0);
            let left = rank_threshold(next).saturating_sub(career.total_xp());
            let words = tf("{rank} at level {level}: {xp} XP to go", &[("rank", &t(title)), ("level", &next), ("xp", &grouped(left))]);
            (((level - from) / (f64::from(next) - from)).clamp(0.0, 1.0) as f32, words)
        }
        None if rank.stars >= MAX_STARS => (1.0, t("Every service star earned").to_string()),
        None => {
            let left = STAR_XP - rank.xp_into_level % STAR_XP;
            ((level - f64::from(rank.level + rank.stars)).clamp(0.0, 1.0) as f32, format!("\u{2605}{}: {}", rank.stars + 1, tf("{xp} XP to go", &[("xp", &grouped(left))])))
        }
    }
}

/// The way to the next rank across `words`: a row of lights, as many alight as it has been gone, and under it what is
/// ahead. `level` is where the commander is on it, as the numbers run.
fn road(ui: &Ui, id: Id, screen: &Screen, words: Rangef, y: &impl Fn(f32) -> f32, career: &Career, level: f64) {
    let rank = career.rank();
    let (gone, said) = ahead(career, level);
    let lights = Rect::from_x_y_ranges(words, y(81.0).round()..=y(95.0).round());
    let mut works = Works::new(ui.ctx(), screen.weight);
    works.of(lights.expand(4.0)).lights(lights, gone, Lamp::Green, 0.0);
    ui.painter().add(works.done());
    let line = widgets::fitted_galley(ui, |size| RichText::new(&said).font(body(size)), by(screen.weight, 12.5, 14.2), words.span(), 0.8);
    ui.painter().galley_with_override_text_color(level_with(&line, words.min, y(106.0)), line, TEXT);
    let response = ui.interact(Rect::from_x_y_ranges(words, lights.min.y - 3.0..=y(114.0)), id.with("road"), Sense::hover());
    let progress = ta_ui::profiles::progress_text(&rank);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ProgressIndicator, true, format!("{progress}. {said}")));
    let sources = sources(career);
    response.hover_tip_ui(|ui| {
        ui.label(RichText::new(progress).font(strong(13.0)).color(TEXT_BRIGHT));
        ui.label(RichText::new(ta_ui::profiles::next_rank_text(&rank)).color(TEXT));
        ui.add_space(4.0);
        ui.label(RichText::new(tf("{xp} XP in all", &[("xp", &grouped(career.total_xp()))])).font(strong(13.0)).color(CREAM));
        if !sources.is_empty() { ui.label(RichText::new(sources).color(STEEL)); }
    });
}

/// How long a career has been fought, in hours once there are enough of them.
fn fought(seconds: u64) -> String {
    if seconds < 10 * 3600 { ta_ui::profiles::duration(seconds) } else { tf("{n} h", &[("n", &grouped(seconds / 3600))]) }
}

/// The career in numbers across `words`, those that say most where there is not room for all: how many, and
/// under it what of. Returns what the one clicked leads to.
fn figures(ui: &mut Ui, id: Id, words: Rangef, y: &impl Fn(f32) -> f32, who: &Who, shown: Option<Numbers>, plan: &Plan) -> Option<Asked> {
    let weight = screen::weight(ui.ctx());
    let whole = |k: usize| shown.map(|shown| shown[k].round().max(0.0) as u64);
    let none = || "\u{2013}".to_string();
    let count = |k: usize| whole(k).map_or_else(none, grouped);
    let share = whole(WON).zip(whole(BATTLES)).and_then(|(won, fought)| (won * 100).checked_div(fought)).map_or_else(none, |share| format!("{share}%"));
    let serving = (who.profile.created_at > 0).then(|| tf("Serving since {date}", &[("date", &ta_ui::profiles::utc_date(who.profile.created_at))]));
    // (Each with what it leads to, what is told of it under the pointer, and how much it says.)
    let mut cells = vec![
        ("battles", t("BATTLES").to_string(), count(BATTLES), Some(Asked::Battles), None, 1),
        ("won", t("VICTORIES").to_string(), count(WON), Some(Asked::Battles), None, 0),
        ("share", t("WIN RATE").to_string(), share, None, None, 4),
        ("time", t("IN BATTLE").to_string(), whole(TIME).map_or_else(none, fought), None, serving, 3),
        ("medals", tf("OF {n} MEDALS", &[("n", &achievements::ALL.len())]), count(EARNED), Some(Asked::Achievements), None, 2),
    ];
    cells.retain(|(.., says)| *says < plan.numbers);
    let (pitch, size) = (words.span() / cells.len() as f32, by(weight, 10.5, 11.6));
    let across = |ui: &Ui, caption: &str| widgets::galley(ui, RichText::new(caption).font(ta_ui::theme::label(size))).size().x;
    // (Said in fewer words where it would have to be smaller than the others are.)
    for (name, caption, ..) in &mut cells {
        if *name == "medals" && across(ui, caption) > pitch - 12.0 { *caption = t("MEDALS").to_string(); }
    }
    // (Alike, unless one of them says it in many more letters than the others.)
    let needs: Vec<f32> = cells.iter().map(|(_, caption, figure, ..)| across(ui, caption).max(widgets::galley(ui, RichText::new(figure).font(display(by(weight, 24.0, 31.0)))).size().x) + 12.0).collect();
    let mut left = words.min;
    let mut asked = None;
    for ((name, caption, figure, leads, tip, _), pitch) in cells.into_iter().zip(screen::shared(words.span(), &needs)) {
        let room = pitch - 12.0;
        let cell = Rect::from_x_y_ranges(left - 6.0..=left + pitch - 8.0, y(120.0)..=y(178.0));
        let response = ui.interact(cell, id.with(("number", name)), if leads.is_some() { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(if leads.is_some() { WidgetType::Link } else { WidgetType::Label }, true, format!("{caption}: {figure}")));
        widgets::reveal_focus(ui, &response);
        let hot = if leads.is_some() { screen::heat(ui, &response) } else { 0.0 };
        if hot > 0.01 { ui.painter().add(screen::wash(cell, hot)); }
        let figure = widgets::fitted_galley(ui, |size| RichText::new(&figure).font(display(size)), by(weight, 24.0, 31.0), room, 0.5);
        let caption = widgets::fitted_galley(ui, |size| RichText::new(&caption).font(ta_ui::theme::label(size)), size, room, 0.72);
        metal::embossed(ui.painter(), standing_on(&figure, left, y(150.0)), figure, TEXT_BRIGHT);
        ui.painter().galley_with_override_text_color(level_with(&caption, left, y(167.0)), caption, STEEL.lerp_to_gamma(TEXT_BRIGHT, hot));
        widgets::focus_ring(ui, &response, cell);
        let response = if leads.is_some() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        let response = match tip {
            Some(tip) => response.hover_tip(tip),
            None => response,
        };
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            asked = leads;
        }
        left += pitch;
    }
    asked
}

/// Where the career's XP came from, a line each.
fn sources(career: &Career) -> String {
    let shares = ta_ui::profiles::xp_shares(career);
    let total: u64 = shares.iter().map(|(_, _, xp)| *xp).sum();
    shares.iter().map(|(name, _, xp)| match (xp * 100 + total / 2) / total.max(1) {
        0 => format!("{} <1%", t(name)),
        percent => format!("{} {percent}%", t(name)),
    }).collect::<Vec<_>>().join("\n")
}

impl LauncherApp {
    /// Takes in the pictures that have come for the page: the battlefields drawn since, and those there are for
    /// a battle whose own there is none of.
    pub(crate) fn take_in_pictures(&mut self, ctx: &Context) {
        self.posters.poll(ctx);
        if self.stage() != Stage::Away {
            self.stills.poll(ctx, &mut self.reliefs);
        }
    }

    /// The land on `career`'s plate, asked for as the page shows it: a model of the one won on most that there
    /// is a picture of to be had, else the world from orbit.
    pub(crate) fn home_ground(&mut self, ctx: &Context, career: Option<&Career>) -> Option<Ground> {
        let career = career?;
        let mut won: Vec<(&String, u64)> = career.map_wins.iter().filter(|(map, wins)| !map.is_empty() && **wins > 0).map(|(map, wins)| (map, *wins)).collect();
        won.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        won.truncate(GROUNDS);
        if !self.reliefs.refused() && self.detection.install().is_some() {
            for (map, wins) in won {
                if self.stage() != Stage::Away {
                    let root = self.detection.install().map(|install| install.root.clone());
                    let cache = crate::library::cache_dir(&self.store.dir(), "battles");
                    self.stills.want_models(ctx, root.as_deref(), [self.field_now(map.clone())], &self.mods, cache);
                }
                match self.stills.model(map) {
                    Ok(Some((picture, since))) => {
                        let (picture, come) = (picture.clone(), posters::come(ctx, since));
                        return Some(Ground { picture: self.turned_model(ctx, map).unwrap_or(picture), come, of: Some((map.clone(), wins)) });
                    }
                    // (On its way.)
                    Ok(None) => return None,
                    Err(()) => {}
                }
            }
        }
        let (picture, come) = self.posters.world(ctx)?;
        Some(Ground { picture, come, of: None })
    }

    /// The model of `map` as it turns to the pointer, drawn anew for as long as that moves it: from where its
    /// picture stands, into the turn. None until it has been read for that, with nothing moving it, and on a card
    /// far too slow for it.
    fn turned_model(&mut self, ctx: &Context, map: &str) -> Option<TextureHandle> {
        /// How far it turns and tips for what the insignia does, and how long it takes to come into that.
        const TURNS: Vec2 = vec2(0.42, -0.24);
        const TAKES_UP: f32 = 0.7;
        let (stance, size) = self.plate.model?;
        let packs = self.field_now(map.to_string()).packs(&self.mods);
        let source = Source::installed(&self.detection.install()?.root, ta_vfs::builtin_dir(), map, packs);
        let last = self.reliefs.last(Place::Plate).filter(|shown| shown.key == source.key);
        let still = self.capture.is_some() || motion::still(ctx) || motion::reduced(ctx) || self.stage() == Stage::Away;
        if self.reliefs.pace(Place::Plate).stands() {
            return None;
        }
        if still || stance.length() < 0.004 {
            return last.map(|shown| shown.texture);
        }
        let taken = last.as_ref().map_or(0.0, |shown| motion::progress(ctx.input(|i| i.time), shown.since, TAKES_UP));
        if last.is_some() && taken < 1.0 {
            ctx.request_repaint();
        }
        let turn = stance * TURNS * motion::smooth(taken);
        self.reliefs.show(ctx, Place::Plate, &source, Look::model(turn.x, turn.y, size), size, false).filter(|shown| shown.key == source.key).map(|shown| shown.texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plate's parts keep clear of each other at every size a page has for it: the insignia in its bay, small in the
    /// corner of a picture too, the words beside it, each number with room for itself.
    #[test]
    fn the_plate_fits_every_page() {
        for weight in [0.62, 0.74, 0.86, 1.0] {
            for width in (380..=1400).step_by(20) {
                let plan = Plan::of(vec2(width as f32, tall(weight)), weight);
                let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
                // (The insignia is narrower than its square: a shield.)
                let shield = |at: Rect| at.shrink2(vec2(at.width() * 0.17, 0.0));
                assert!(whole.contains_rect(plan.bay) && plan.bay.expand(12.0).contains_rect(plan.insignia) && plan.bay.contains_rect(shield(plan.corner)), "{width}: {plan:?}");
                assert!(shield(plan.insignia).max.x < plan.bay.max.x, "{width}: {plan:?}");
                assert!(plan.words.min >= plan.bay.max.x + 10.0 && plan.words.max <= plan.size.x - 10.0 && plan.words.span() >= 200.0, "{width}: {plan:?}");
                assert!(plan.words.span() / plan.numbers as f32 >= LEAST_NUMBER || plan.numbers == 2, "{width}: {plan:?}");
            }
        }
    }

    /// What is ahead of a commander is told by their rank and level, and past the last rank by the star they come to.
    #[test]
    fn what_is_ahead_is_told_at_every_rank() {
        let of = |xp: u64| Career { xp, ..Career::default() };
        for career in [of(0), of(rank_threshold(45) + 10), of(rank_threshold(99))] {
            let rank = career.rank();
            let (gone, words) = ahead(&career, f64::from(rank.level) + f64::from(rank.progress));
            assert!((0.0..1.0).contains(&gone), "{}: {gone}", rank.title);
            assert!(words.contains(rank.next.unwrap().0) && words.contains("XP to go"), "{words}");
        }
        let past = of(rank_threshold(100) + STAR_XP * 2 + 5);
        let rank = past.rank();
        let (gone, words) = ahead(&past, f64::from(rank.level + rank.stars) + f64::from(rank.progress));
        assert!(gone < 0.01 && words.starts_with("\u{2605}3"), "{gone} {words}");
    }

    /// The numbers run from what they were to what they are, and rest there; and are there at once where
    /// nothing moves.
    #[test]
    fn the_numbers_run_on() {
        // (Their XP among them.)
        const XP: usize = 4;
        let ctx = Context::default();
        let mut plate = Plate::default();
        let (before, after) = ([10.0, 5.0, 100.0, 3.0, 1000.0, 2.5], [12.0, 6.0, 160.0, 3.0, 4000.0, 4.0]);
        assert_eq!(plate.running(&ctx, 0.0, before, true), [0.0; 6]);
        assert_eq!(plate.running(&ctx, 5.0, before, true), before);
        let under_way = plate.running(&ctx, 5.0, after, true);
        assert_eq!(under_way, before, "it starts from where it was");
        let half = plate.running(&ctx, 5.0 + f64::from(RUN) * 0.3, after, true);
        assert!(half[XP] > before[XP] && half[XP] < after[XP] && half[EARNED] == 3.0);
        assert_eq!(plate.running(&ctx, 9.0, after, true), after);
        assert_eq!(plate.running(&ctx, 9.0, before, false), before, "nothing runs where nothing moves");
    }

    /// Another commander taking over: the old insignia turns away, the new one comes round once their career
    /// is known, and it all comes to rest.
    #[test]
    fn a_change_of_command_turns_the_insignia() {
        let ctx = Context::default();
        let mut plate = Plate { came: f64::NEG_INFINITY, ..Plate::default() };
        assert_eq!(plate.hanging(&ctx, 1.0, Some(4)), (Some(4), 0.0));
        assert!(plate.going(1.0).is_none());
        plate.hand_over(Some(4));
        assert_eq!(plate.hanging(&ctx, 1.0, None).0, Some(4));
        let (hangs, spin) = plate.hanging(&ctx, 1.0 + f64::from(AWAY) * 0.9, None);
        assert!(hangs == Some(4) && spin > 0.8 && spin < FRAC_PI_2);
        assert!(plate.going(1.0 + f64::from(AWAY) * 0.9).is_some_and(|(old, gone)| old == 4 && gone > 0.8));
        assert!(plate.going(1.5).is_none(), "gone with their insignia");
        // (Not read yet: nothing hangs there. Then it comes, from its edge.)
        assert_eq!(plate.hanging(&ctx, 1.5, None).0, None);
        let (hangs, spin) = plate.hanging(&ctx, 2.0, Some(9));
        assert!(hangs == Some(9) && spin < -1.4);
        assert_eq!(plate.hanging(&ctx, 2.0 + f64::from(ROUND) + 0.01, Some(9)), (Some(9), 0.0));
        assert!(plate.change.is_none(), "it is over");
    }

    /// What a commander shows: what they chose of what they have, else the rarest they have.
    #[test]
    fn a_commander_shows_their_best() {
        let mut career = Career::default();
        let of = |tier| achievements::ALL.iter().filter(move |a| a.tier == tier);
        for (k, a) in of(achievements::Tier::Bronze).take(6).chain(of(achievements::Tier::Gold).take(2)).enumerate() {
            career.achievements.insert(a.id.into(), 1000 + k as u64);
        }
        let mut profile = Profile::default();
        let shown = showcase(&profile, &career);
        assert_eq!(shown.len(), 5);
        assert!(shown[..2].iter().all(|a| a.tier == achievements::Tier::Gold));
        assert_eq!(shown[2].id, of(achievements::Tier::Bronze).nth(5).unwrap().id, "of the others, the last earned");
        profile.showcase = vec!["no such thing".into(), of(achievements::Tier::Bronze).next().unwrap().id.into()];
        assert_eq!(showcase(&profile, &career).len(), 1);
    }
}
