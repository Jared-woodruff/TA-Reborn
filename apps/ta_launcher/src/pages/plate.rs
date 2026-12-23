//! The commander's plate, at the head of the Profile page: who they are and how far they have come, over
//! the land they have won most on. Their rank's insignia hangs on it, a piece of metal that turns to the
//! pointer (`crate::foundry`); beside it their name and what they show of what they have earned, and the
//! road to the next rank, a length of brass laid for each level gone; along the foot their career in
//! numbers, each running on from what it was to what it has become.
//!
//! With another commander taking over, the last one's insignia turns away and theirs comes round in its
//! place, their name is stamped where the other stood and their army's colour runs along the pipes. The
//! page stays where it is: what they have done is read behind it.

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use egui::emath::TSTransform;
use egui::epaint::TextShape;
use egui::{Align, Color32, Context, CornerRadius, Galley, Id, Layout, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement};
use ta_config::profiles::{Allegiance, Career, Profile, RANKS, STAR_XP, rank_threshold};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{badges, metal, motion};

use super::deck;
use super::land::Stage;
use super::posters;
use crate::app::LauncherApp;
use crate::foundry::{self, Foundry, Piece, Stance};
use crate::relief::{Look, Place, Source};
use crate::theme::*;
use crate::widgets::{self, Glyph, Tone};

/// The pipes round the plate, as thick as those round the Play page's banner.
const PIPE: f32 = 4.0;
/// How tall the plate is at its usual size, and how much smaller and larger it gets; and how small with a row
/// of medals under the rank.
const TALL: f32 = 284.0;
const SCALES: (f32, f32) = (0.66, 1.2);
const WITH_MEDALS: f32 = 0.76;
/// How much of its cell's width an insignia leaves empty at either side.
const MARGIN: f32 = 0.17;
/// The most lands looked for a picture of, those won on most first.
const GROUNDS: usize = 3;

/// The career's numbers, in the order they stand in: battles, victories, seconds, achievements, XP; and
/// how far the commander is along the ranks, in levels.
type Numbers = [f64; 6];
const BATTLES: usize = 0;
const WON: usize = 1;
const TIME: usize = 2;
const EARNED: usize = 3;
const XP: usize = 4;
const LEVEL: usize = 5;

fn numbers(career: &Career) -> Numbers {
    let rank = career.rank();
    let earned = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).count();
    let level = f64::from(rank.level + rank.stars) + f64::from(rank.progress);
    [career.matches_finished as f64, career.wins as f64, career.played_seconds as f64, earned as f64, career.total_xp() as f64, level]
}

/// The land on the plate: its picture and how far that has come up, and which it is with how often it was won
/// on, a model of it on a plate of its own (none: the world from orbit, across all of the picture).
pub(crate) struct Ground {
    picture: TextureHandle,
    come: f32,
    of: Option<(String, u64)>,
}

/// Who the plate is of, as far as it is known.
pub(crate) struct Who<'a> {
    pub profile: &'a Profile,
    /// None: it is not read yet.
    pub career: Option<&'a Career>,
    pub portrait: Option<TextureHandle>,
    pub ground: Option<Ground>,
    /// Why they cannot be edited now, if they cannot.
    pub blocked: Option<&'static str>,
}

/// What the player asked for in the service record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Edit,
    Folder,
    Battles,
    Achievements,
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
    model: Option<(Vec2, [usize; 2])>,
}

/// Another commander taking over.
struct Change {
    /// The insignia that goes, and whose it was.
    old: Option<usize>,
    name: String,
    since: Option<f64>,
    /// When the new one's name was stamped.
    stamped: Option<f64>,
}

/// How long the old insignia takes to turn away, the new one to come round, a name to be stamped, the
/// colours to run along the pipes; how long the insignia swings as the page comes, and the numbers run.
const AWAY: f32 = 0.18;
const ROUND: f32 = 0.42;
const STAMP: f32 = 0.14;
const COLOURS: f32 = 0.75;
const SWING: f32 = 0.55;
const RUN: f32 = 0.9;

impl Plate {
    /// Another commander takes over from one whose insignia was `old`, and whose name was `name`.
    pub(crate) fn hand_over(&mut self, old: Option<usize>, name: String) {
        self.change = Some(Change { old, name, since: None, stamped: None });
    }

    /// The name of the commander who goes, and how far they have gone (0 to 1), while they are going.
    fn going(&self, now: f64) -> Option<(&str, f32)> {
        let change = self.change.as_ref()?;
        let gone = change.since.map_or(0.0, |since| motion::progress(now, since, AWAY));
        (gone < 1.0).then_some((&change.name, gone))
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

    /// The plate across the room there is, on a page `tall` for all of it. `settled`: as it stands once it
    /// has come (a capture's).
    pub(crate) fn show(&mut self, ui: &mut Ui, foundry: &mut Foundry, who: &Who, tall: f32, settled: bool) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let plan = Plan::of(ui.available_width(), tall);
        let (rect, plate) = ui.allocate_exact_size(plan.size, Sense::hover());
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let moves = !settled && !motion::still(&ctx);
        // (It was not there the frame before: it comes, from the other side than the last time.)
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame {
            self.came = now;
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
        let insignia = place(plan.insignia);
        let stance = foundry::follows(ui, plate.id.with("stance"), insignia, rect);

        // The land, shaded where the words stand; the numbers' strip; the pipes.
        let picture = place(plan.picture);
        painter.rect_filled(rect.shrink(metal::pipe_inset(PIPE) - 1.0), 0.0, INSET);
        let words = picture.min.x + plan.words;
        self.model = None;
        if let Some(ground) = &who.ground {
            if ground.of.is_some() {
                let at = place(plan.model);
                self.model = Some((vec2(stance.right, stance.down), crate::relief::pixels(at.size(), ctx.pixels_per_point())));
                painter.image(ground.picture.id(), at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_gray((255.0 * ground.come) as u8));
                // (Out of the dark, on the words' side and toward the road.)
                painter.add(metal::hgrad(Rect::from_min_max(at.min, pos2(at.min.x + at.width() * 0.22, at.max.y)), INSET, Color32::TRANSPARENT));
                painter.add(metal::vgrad(Rect::from_min_max(pos2(at.min.x, at.max.y - at.height() * 0.22), at.max), Color32::TRANSPARENT, INSET));
            } else {
                let lean = vec2(-stance.right / 0.44, -stance.down / 0.30) * 0.6;
                painter.image(ground.picture.id(), picture, deck::window(ground.picture.size_vec2(), picture, 0.94, lean), Color32::from_gray((236.0 * ground.come) as u8));
                painter.add(deck::shaded(picture, words + (picture.max.x - words) * 0.28, 205));
                painter.add(posters::foot_shade(picture, picture.max.y - plan.road() - 26.0));
            }
            painter.add(deck::eaves(picture));
        }
        let army = colour_of(who.profile.allegiance);
        let path = metal::pipe_frame_path(rect, PIPE);
        let seam = place(plan.strip).min.y - PIPE / 2.0 - 1.0;
        painter.add(metal::plate(&ctx, Rect::from_min_max(pos2(path.min.x, seam), path.max), PANEL));
        painter.add(metal::pipe_frame(rect, PIPE));
        painter.add(metal::pipe_rule(path.x_range(), seam, PIPE, Some(army.gamma_multiply(0.8))));
        if let Some(since) = self.change.as_ref().and_then(|change| change.since) {
            colours(&painter, path, insignia.center().y, army, motion::progress(now, since, COLOURS));
        }

        // Whose it is, and what can be done with it.
        let label = [who.profile.name.clone(), rank.as_ref().map(ta_ui::profiles::rank_line).unwrap_or_default(), who.profile.motto.clone()];
        plate.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label.iter().filter(|words| !words.is_empty()).cloned().collect::<Vec<_>>().join(", ")));
        let mut asked = None;
        let corner = self.corner(ui, picture, who, &mut asked);
        let medals = who.career.filter(|_| plan.medal > 0.0).map_or_else(Vec::new, |career| showcase(who.profile, career));
        self.words(ui, picture, words, corner, who, &plan, !medals.is_empty(), stamp);
        if let Some(land) = who.ground.as_ref().and_then(|ground| ground.of.as_ref()) {
            // (What the land is, for whoever wonders: over the part of it that is in the clear.)
            let clear = Rect::from_min_max(pos2(place(plan.model).min.x + plan.model.width() * 0.15, corner.max.y + 4.0), pos2(picture.max.x, picture.max.y - plan.road() - 8.0));
            let won = if land.1 == 1 { tf("Won once on {map}", &[("map", &land.0)]) } else { tf("Won {n} times on {map}", &[("n", &grouped(land.1)), ("map", &land.0)]) };
            ui.interact(clear, plate.id.with("ground"), Sense::hover()).hover_tip(won);
        }
        if let Some(career) = who.career {
            if let Some(medal) = row_of(ui, foundry, plate.id, pos2(words, picture.min.y + plan.medals()), &medals, &plan) {
                asked = Some(Asked::Achievement(medal));
            }
            let clear = words + medals.len() as f32 * (plan.medal + MEDALS_APART) + 6.0;
            road(ui, &ctx, plate.id, picture, words, clear, career, shown.map_or(0.0, |shown| shown[LEVEL]), &plan);
        }
        let strip = place(plan.strip);
        if let Some(number) = figures(ui, plate.id, Rect::from_min_max(pos2(words, strip.min.y), strip.max), who, shown, &plan) {
            asked = Some(number);
        }

        // The insignia, over the pipes: it hangs there.
        let hung = Stance { right: stance.right + spin, ..stance };
        let shield = insignia.shrink2(vec2(insignia.width() * MARGIN, insignia.width() * 0.06));
        let badge = ui.interact(shield, plate.id.with("insignia"), Sense::hover());
        if let Some(grade) = hangs {
            foundry.paint(ui, &painter, insignia, Piece::Insignia(grade), hung, 1.0, 1.0);
        }
        if let Some(rank) = &rank {
            badge.hover_tip_ui(|ui| {
                ui.label(RichText::new(ta_ui::profiles::rank_line(rank)).font(strong(13.0)).color(AMBER));
                ui.label(RichText::new(ta_ui::profiles::next_rank_text(rank)).color(STEEL));
            });
        }
        asked
    }

    /// Editing the profile, and its folder, in the picture's upper right corner (small: the land shows
    /// there). Returns where they stand.
    fn corner(&self, ui: &mut Ui, picture: Rect, who: &Who, asked: &mut Option<Asked>) -> Rect {
        const SIDE: f32 = 28.0;
        let at = Rect::from_min_size(pos2(picture.max.x - 8.0 - 2.0 * SIDE - space::XS, picture.min.y + 8.0), vec2(2.0 * SIDE + space::XS, SIDE));
        let mut row = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)));
        row.spacing_mut().item_spacing.x = space::XS;
        let edit = widgets::glyph_button(&mut row, Glyph::Pencil, vec2(SIDE, SIDE), Tone::Secondary, who.blocked.is_none());
        edit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, who.blocked.is_none(), t("EDIT PROFILE")));
        let edit = match who.blocked {
            Some(why) => edit.disabled_tip(why),
            None => edit.hover_tip(t("Change your name, motto, allegiance or picture")),
        };
        if edit.clicked() {
            *asked = Some(Asked::Edit);
        }
        if widgets::glyph_button(&mut row, Glyph::Folder, vec2(SIDE, SIDE), Tone::Secondary, true).hover_tip(t("Where this profile's settings, saved games, replays and pictures are kept")).clicked() {
            *asked = Some(Asked::Folder);
        }
        at
    }

    /// The commander's picture where they have one, their name, rank and motto (which gives way to `medals`
    /// where the two do not fit), from `left` on; `stamp`: how far their name is stamped, as they take over.
    #[allow(clippy::too_many_arguments)]
    fn words(&self, ui: &Ui, picture: Rect, left: f32, corner: Rect, who: &Who, plan: &Plan, medals: bool, stamp: Option<f32>) {
        let painter = ui.painter();
        let top = picture.min.y + plan.name * 0.32;
        let mut left = left;
        let name = |ui: &Ui, room: f32| widgets::fitted_galley(ui, |size| RichText::new(&who.profile.name).font(display(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)), plan.name, room, 0.62);
        let rank = who.career.map_or(String::new(), ta_ui::profiles::rank_text);
        let line = plan.name * 1.12;
        if let Some(portrait) = &who.portrait {
            let size = (line + 26.0).round();
            let at = Rect::from_min_size(pos2(left, top + 2.0), Vec2::splat(size));
            painter.rect_filled(at.expand(2.0), CornerRadius::same(2), Color32::from_black_alpha(210));
            painter.image(portrait.id(), at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            painter.add(metal::bezel(at, 2.0, false));
            ta_ui::profiles::badge(painter, at, who.profile.allegiance);
            left = at.max.x + 14.0;
        }
        let name = name(ui, corner.min.x - 14.0 - left);
        let at = pos2(left, top + (line - name.size().y) / 2.0);
        match stamp {
            Some(stamp) if stamp < 1.0 => stamped(painter, at, name, stamp),
            _ => metal::embossed(painter, at, name, TEXT_BRIGHT),
        }
        // (Whoever goes steps back behind their insignia as it turns away.)
        if let Some((name, gone)) = self.going(ui.input(|i| i.time)) {
            let name = widgets::fitted_galley(ui, |size| RichText::new(name).font(display(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)), plan.name, corner.min.x - 14.0 - left, 0.62);
            let colour = TEXT_BRIGHT.gamma_multiply(1.0 - gone);
            painter.galley_with_override_text_color(pos2(left - 26.0 * motion::in_cubic(gone), top + (line - name.size().y) / 2.0), name, colour);
        }
        if stamp.is_some_and(|stamp| stamp < 1.0) {
            return;
        }
        let mut below = pos2(left, top + line);
        // (Their side by its seal, where no picture carries it.)
        let mut indent = 0.0;
        if who.portrait.is_none() {
            let seal = Rect::from_min_size(below + vec2(0.0, 1.0), Vec2::splat(20.0));
            ta_ui::profiles::seal(painter, seal, who.profile.allegiance);
            indent = 27.0;
        }
        let room = picture.max.x - 14.0 - below.x - indent;
        let size = if plan.roomy() { 17.0 } else { 14.5 };
        let rank = widgets::fitted_galley(ui, |size| RichText::new(&rank).font(strong(size)), size, room, 0.8);
        metal::outlined(painter, below + vec2(indent, (22.0 - rank.size().y) / 2.0), rank, AMBER_BRIGHT);
        below.y += 25.0;
        if !who.profile.motto.is_empty() && plan.motto(medals) {
            let room = (picture.max.x - 14.0 - below.x) * if who.ground.is_some() { 0.6 } else { 1.0 };
            let words = format!("\u{201c}{}\u{201d}", who.profile.motto);
            let motto = widgets::fitted_galley(ui, |size| RichText::new(&words).font(body(size)).italics(), 14.5, room, 0.8);
            metal::outlined(painter, below, motto, CREAM);
        }
    }
}

/// How large the plate is and where its parts stand, from its corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    size: Vec2,
    scale: f32,
    picture: Rect,
    strip: Rect,
    /// The insignia's cell, and how far into the picture the words begin beside it.
    insignia: Rect,
    words: f32,
    /// Where the model of the land stands.
    model: Rect,
    /// How large the name is written and the numbers are, and a medal is (nothing: there is no room).
    name: f32,
    figures: f32,
    medal: f32,
}

impl Plan {
    /// A plate `width` across, on a page `tall` for all of it: on a low one a little more than half of that,
    /// or the medals would stand on the rank; and without them where it is too narrow for that.
    fn of(width: f32, tall: f32) -> Plan {
        let scale = ((tall * 0.5).min(width * 0.36) / TALL).clamp(SCALES.0, SCALES.1);
        let (plan, larger) = (Plan::at(width, scale), Plan::at(width, WITH_MEDALS));
        match scale < WITH_MEDALS && plan.medal > 0.0 {
            true if larger.medal > 0.0 => larger,
            true => Plan { medal: 0.0, ..plan },
            false => plan,
        }
    }

    fn at(width: f32, scale: f32) -> Plan {
        let size = vec2(width, (TALL * scale).round());
        let inner = Rect::from_min_size(Pos2::ZERO, size).shrink(metal::pipe_inset(PIPE));
        let seam = inner.max.y - (60.0 * scale).max(47.0).round();
        let cell = (232.0 * scale).round();
        let insignia = Rect::from_min_size(pos2(inner.min.x - cell * 0.10, (size.y - cell) / 2.0 - 3.0), Vec2::splat(cell));
        let words = (insignia.max.x - cell * MARGIN - inner.min.x + 20.0 * scale).round();
        let room = inner.width() - words;
        let picture = Rect::from_min_max(inner.min, pos2(inner.max.x, seam - PIPE / 2.0 - 1.0));
        // (Its picture ends in the dark over the road, and is as wide as there is room for.)
        let shape = crate::stills::MODEL[0] as f32 / crate::stills::MODEL[1] as f32;
        let high = (picture.height() - ROAD * 0.8).min(room * 0.62 / shape);
        let model = Rect::from_min_size(pos2(picture.max.x - high * shape, picture.max.y - ROAD * 0.8 - high), vec2(high * shape, high));
        Plan {
            size, scale, insignia, words, picture, model,
            strip: Rect::from_min_max(pos2(inner.min.x, seam + PIPE / 2.0 + 1.0), inner.max),
            name: (38.0 * scale).clamp(26.0, 46.0),
            figures: (27.0 * scale).clamp(21.0, 31.0),
            medal: if room >= 420.0 { (50.0 * scale).clamp(38.0, 58.0) } else { 0.0 },
        }
    }

    fn roomy(&self) -> bool {
        self.size.x >= 640.0
    }

    /// Where the row of medals begins, from the picture's top: over the road. (A medal's cell has room round
    /// it for a laurel, which may reach a little way into what is over and under it.)
    fn medals(&self) -> f32 {
        self.picture.height() - self.road() - self.medal + 9.0
    }

    /// Where what is under the name and the rank begins, from the picture's top.
    fn under_the_rank(&self) -> f32 {
        self.name * 1.44 + 25.0
    }

    /// Whether there is room for a line under the rank, with `medals` or without.
    fn motto(&self, medals: bool) -> bool {
        self.under_the_rank() + 21.0 <= if medals { self.medals() } else { self.picture.height() - self.road() }
    }

    fn road(&self) -> f32 {
        ROAD
    }
}

/// How tall the road is at the picture's foot, with what is written over and under it.
const ROAD: f32 = 52.0;

/// An army's colour, as its seal has it.
fn colour_of(side: Allegiance) -> Color32 {
    match side {
        Allegiance::Arm => Color32::from_rgb(74, 146, 226),
        Allegiance::Core => Color32::from_rgb(216, 62, 58),
    }
}

/// An army's colour on its way along the pipes `path`, both ways round from the left at `y`: `run` of the
/// way (0 to 1), bright at its head.
fn colours(painter: &Painter, path: Rect, y: f32, colour: Color32, run: f32) {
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
        // (Where the pipes are `along` from where it set out; none past the far side.)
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
                painter.line_segment([a, b], Stroke::new(PIPE + 1.0, Color32::from_rgba_premultiplied(r, g, b2, 0)));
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
fn showcase(profile: &Profile, career: &Career) -> Vec<&'static Achievement> {
    let chosen = achievements::on_show(&profile.showcase, career);
    if !chosen.is_empty() {
        return chosen;
    }
    let mut earned: Vec<_> = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).collect();
    earned.sort_by_key(|a| (std::cmp::Reverse(a.tier.reward()), std::cmp::Reverse(career.achievements.get(a.id).copied())));
    earned.truncate(ta_config::profiles::MAX_SHOWCASE);
    earned
}

/// What is between two medals of the row.
const MEDALS_APART: f32 = 5.0;

/// The medals a commander shows, in a row from `at` on. Returns the one clicked.
fn row_of(ui: &mut Ui, foundry: &mut Foundry, id: Id, at: Pos2, shown: &[&'static Achievement], plan: &Plan) -> Option<usize> {
    // (The first one's edge under the words', not its cell's.)
    let left = at.x - plan.medal * 0.06;
    let mut clicked = None;
    for (k, a) in shown.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(left + k as f32 * (plan.medal + MEDALS_APART), at.y), Vec2::splat(plan.medal));
        let response = ui.interact(rect, id.with(("medal", k)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t(a.name)));
        widgets::reveal_focus(ui, &response);
        medal(ui, foundry, rect, Piece::Medal(a.index()), 1.0, 1.0, &response);
        widgets::focus_ring(ui, &response, rect);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip_ui(|ui| {
            ui.label(RichText::new(t(a.name)).font(strong(13.0)).color(badges::tier_color(a.tier)));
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
        piece.picture(ui.ctx(), ui.painter(), at, cast, light);
    }
    if hot > 0.0 {
        let stance = foundry::follows(ui, response.id.with("stance"), rect, rect.expand(4.0));
        foundry.paint(ui, ui.painter(), at, piece, stance, cast, hot);
    }
}

/// The road to the next rank along the picture's foot, a stretch a level: brass as far as it has been gone,
/// the levels under its posts, the next rank's insignia at its end (past the last of them, a star for every
/// hundred thousand XP). `level` is where the commander is on it, as the numbers run. The medals reach down
/// into the line over it as far as `clear`, from the left.
#[allow(clippy::too_many_arguments)]
fn road(ui: &Ui, ctx: &Context, id: Id, picture: Rect, words: f32, clear: f32, career: &Career, level: f64, plan: &Plan) {
    let rank = career.rank();
    let painter = ui.painter();
    let end = 54.0;
    let whole = Rect::from_min_max(pos2(words, picture.max.y - plan.road()), pos2(picture.max.x - 12.0, picture.max.y - 4.0));
    let track = Rect::from_min_max(pos2(words, whole.max.y - 27.0), pos2(whole.max.x - end - 12.0, whole.max.y - 16.0));
    let (from, to, ahead, left) = match rank.next {
        Some((title, level)) => (f64::from(RANKS[rank.grade].0), f64::from(level), t(title).to_string(), Some(rank_threshold(level).saturating_sub(career.total_xp()))),
        None if rank.stars >= ta_config::profiles::MAX_STARS => (0.0, 1.0, t("Every service star earned").to_string(), None),
        None => {
            let from = f64::from(rank.level + rank.stars);
            (from, from + 1.0, format!("\u{2605}{}", rank.stars + 1), Some(STAR_XP - rank.xp_into_level % STAR_XP))
        }
    };
    let gone = if left.is_none() { 1.0 } else { ((level - from) / (to - from)).clamp(0.0, 1.0) as f32 };
    let at = |share: f32| egui::lerp(track.min.x + 2.0..=track.max.x - 2.0, share);
    painter.add(metal::well(track, Color32::from_black_alpha(225)));
    // (Lit where there is brass: a bed of it, its shine along the top.)
    let laid = Rect::from_min_max(track.min + vec2(2.0, 2.0), pos2(at(gone), track.max.y - 2.0));
    if laid.width() > 0.5 {
        painter.add(metal::vgrad(laid, Color32::from_rgb(238, 200, 112), Color32::from_rgb(140, 100, 36)));
        painter.hline(laid.x_range(), laid.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(110)));
    }
    let posts = rank.next.map_or(0, |_| (to - from) as usize);
    for k in 0..=posts {
        let x = at(k as f32 / posts.max(1) as f32).round();
        if posts > 0 {
            let passed = from + k as f64 <= level + 1e-3;
            let number = widgets::galley(ui, RichText::new(format!("{}", from as usize + k)).font(strong(11.0)).color(Color32::PLACEHOLDER));
            let half = number.size().x / 2.0;
            metal::outlined(painter, pos2((x - half).clamp(track.min.x, track.max.x - 2.0 * half + 4.0), track.max.y + 2.0), number, if passed { AMBER } else { STEEL });
        }
        if k > 0 && k < posts {
            painter.add(metal::seam_down(x, track.y_range().shrink(1.0)));
        }
    }
    if gone > 0.0 && gone < 1.0 {
        // Where they are.
        let here = pos2(at(gone), track.center().y);
        widgets::soft_glow(painter, here, 2.0, 15.0, AMBER_BRIGHT.gamma_multiply(0.45));
        painter.rect_filled(Rect::from_center_size(here, vec2(3.0, track.height() + 4.0)), CornerRadius::same(1), Color32::from_rgb(255, 238, 190));
    }
    // What is at its end: dark, and lit from its foot as far as the road has been gone.
    let next = Rect::from_center_size(pos2(whole.max.x - end / 2.0, whole.center().y - 1.0), Vec2::splat(end));
    if rank.next.is_some() {
        let lit = Rect::from_min_max(pos2(next.min.x, egui::lerp(next.max.y - 3.0..=next.min.y + 2.0, gone)), next.max);
        badges::paint_insignia(ctx, &painter.with_clip_rect(painter.clip_rect().intersect(lit)), next, rank.grade + 1);
        let dark = painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_min_max(next.min, pos2(next.max.x, lit.min.y))));
        let mut dark = dark;
        dark.multiply_opacity(0.34);
        badges::paint_insignia(ctx, &dark, next, rank.grade + 1);
    } else {
        star(painter, next.center(), 17.0, gone);
    }
    // What it leads to, and how far that is.
    let line = |words: &str, font| widgets::galley(ui, RichText::new(words).font(font).color(Color32::PLACEHOLDER));
    let to_go = left.map(|left| line(&tf("{xp} XP to go", &[("xp", &grouped(left))]), body(13.0)));
    let y = track.min.y - 3.0;
    let mut right = track.max.x;
    if let Some(to_go) = to_go {
        right -= to_go.size().x;
        metal::outlined(painter, pos2(right, y - to_go.size().y), to_go, TEXT);
        right -= 9.0;
    }
    // (Whole, or not at all: the insignia at the road's end says it too.)
    let room = (right - clear.max(track.min.x)).max(1.0);
    let ahead = widgets::fitted_galley(ui, |size| RichText::new(&ahead).font(strong(size)).color(Color32::PLACEHOLDER), 13.5, room, 0.86);
    if !ahead.elided {
        metal::outlined(painter, pos2(right - ahead.size().x, y - ahead.size().y), ahead, CREAM);
    }
    let response = ui.interact(whole, id.with("road"), Sense::hover());
    let said = format!("{}. {}", ta_ui::profiles::progress_text(&rank), ta_ui::profiles::next_rank_text(&rank));
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ProgressIndicator, true, said.clone()));
    response.hover_tip_ui(|ui| {
        ui.label(RichText::new(ta_ui::profiles::progress_text(&rank)).font(strong(13.0)).color(TEXT_BRIGHT));
        ui.label(RichText::new(ta_ui::profiles::next_rank_text(&rank)).color(STEEL));
    });
}

/// A star `radius` points out to its tips, brass from its foot up as far as `lit` (0 to 1).
fn star(painter: &Painter, c: Pos2, radius: f32, lit: f32) {
    let points: Vec<Pos2> = (0..10).map(|k| {
        let (sin, cos) = (k as f32 * std::f32::consts::PI / 5.0).sin_cos();
        c + vec2(sin, -cos) * radius * if k % 2 == 0 { 1.0 } else { 0.42 }
    }).collect();
    // (A fan from its middle: it is not convex.)
    let fan = |colour: Color32| {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(c, colour);
        for p in &points {
            mesh.colored_vertex(*p, colour);
        }
        for k in 0..10u32 {
            mesh.add_triangle(0, 1 + k, 1 + (k + 1) % 10);
        }
        Shape::mesh(mesh)
    };
    painter.add(fan(Color32::from_rgb(60, 54, 42)));
    let foot = Rect::from_min_max(pos2(c.x - radius, c.y + radius - 2.0 * radius * lit), c + Vec2::splat(radius));
    painter.with_clip_rect(painter.clip_rect().intersect(foot)).add(fan(AMBER_BRIGHT));
    painter.add(Shape::closed_line(points, Stroke::new(1.2, Color32::from_black_alpha(200))));
}

/// The career in numbers across `strip`, those that say most where there is not room for all: how many, and
/// under it what of. Returns what the one clicked leads to.
fn figures(ui: &mut Ui, id: Id, strip: Rect, who: &Who, shown: Option<Numbers>, plan: &Plan) -> Option<Asked> {
    let whole = |k: usize| shown.map(|shown| shown[k].round().max(0.0) as u64);
    let count = |k: usize| whole(k).map_or_else(|| "\u{2013}".to_string(), grouped);
    let share = who.career.and_then(|c| (c.wins * 100).checked_div(c.matches_finished));
    let serving = (who.profile.created_at > 0).then(|| tf("Serving since {date}", &[("date", &ta_ui::profiles::utc_date(who.profile.created_at))]));
    let sources = who.career.map(sources).unwrap_or_default();
    // (Each with what it leads to, what is told of it under the pointer, and how much it says.)
    let mut cells = vec![
        (BATTLES, n("BATTLES FINISHED"), count(BATTLES), None, Some(Asked::Battles), None, 1),
        (WON, n("VICTORIES"), count(WON), share.map(|share| format!("{share}%")), Some(Asked::Battles), share.map(|percent| tf("{percent}% won", &[("percent", &percent)])), 0),
        (TIME, n("TIME PLAYED"), whole(TIME).map_or_else(|| "\u{2013}".to_string(), ta_ui::profiles::duration), None, None, serving, 4),
        (EARNED, n("ACHIEVEMENTS"), count(EARNED), Some(format!("/ {}", achievements::ALL.len())), Some(Asked::Achievements), None, 2),
        (XP, n("CAREER XP"), count(XP), None, None, Some(sources).filter(|words| !words.is_empty()), 3),
    ];
    let room = ((strip.width() - 6.0) / 96.0).floor().clamp(2.0, 5.0) as i32;
    cells.retain(|(.., says)| *says < room);
    let wide = (strip.width() - 6.0) / cells.len() as f32;
    let mut asked = None;
    for (at, (k, name, figure, aside, leads, tip, _)) in cells.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(strip.min.x + at as f32 * wide, strip.min.y), vec2(wide, strip.height()));
        let response = ui.interact(cell.shrink2(vec2(1.0, 0.0)), id.with(("number", k)), if leads.is_some() { Sense::click() } else { Sense::hover() });
        let said = [t(name).to_string(), format!("{figure} {}", aside.as_deref().unwrap_or_default()).trim().to_string()].join(": ");
        response.widget_info(|| WidgetInfo::labeled(if leads.is_some() { WidgetType::Link } else { WidgetType::Label }, true, said.clone()));
        widgets::reveal_focus(ui, &response);
        let painter = ui.painter();
        if at > 0 {
            painter.add(metal::seam_down(cell.min.x.round(), cell.y_range().shrink(cell.height() * 0.2)));
        }
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), leads.is_some() && (response.hovered() || response.has_focus()), 0.12);
        let left = cell.min.x + if at == 0 { 0.0 } else { 14.0 };
        let room = cell.max.x - left - 6.0;
        let aside = aside.map(|words| widgets::galley(ui, RichText::new(words).font(strong(13.0)).color(Color32::PLACEHOLDER)));
        let beside = aside.as_ref().map_or(0.0, |aside| aside.size().x + 6.0);
        let label = widgets::fitted_letters(ui, |size| RichText::new(t(name)).font(strong(size)), 10.5, 1.2, room, 0.72);
        let figure = widgets::fitted_galley(ui, |size| RichText::new(&figure).font(display(size)), plan.figures, room - beside, 0.5);
        // (Figure and name together in the middle of the strip, by their capitals.)
        let ((top, foot), (name_top, name_foot)) = (metal::cap_band(&figure), metal::cap_band(&label));
        let apart = 7.0;
        let tall = foot - top + apart + name_foot - name_top;
        let y = cell.center().y - tall / 2.0;
        metal::embossed(painter, pos2(left, y - top), figure.clone(), TEXT_BRIGHT.lerp_to_gamma(AMBER_BRIGHT, hot));
        if let Some(aside) = aside {
            let (_, aside_foot) = metal::cap_band(&aside);
            painter.galley_with_override_text_color(pos2(left + figure.size().x + 6.0, y + foot - top - aside_foot), aside, AMBER);
        }
        painter.galley_with_override_text_color(pos2(left, y + foot - top + apart - name_top), label, STEEL.lerp_to_gamma(TEXT, hot));
        widgets::focus_ring(ui, &response, cell.shrink2(vec2(3.0, 2.0)));
        let response = if leads.is_some() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        let response = match tip {
            Some(tip) => response.hover_tip(tip),
            None => response,
        };
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            asked = leads;
        }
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

    /// The plate's parts keep clear of each other at every size a page has for it, in reach of its pipes, and
    /// it leaves half the page to what is under it.
    #[test]
    fn the_plate_fits_every_page() {
        let low = (540..=1400).step_by(20).flat_map(|width| [260.0, 330.0, 375.0].map(|tall| (width as f32, tall)));
        for (width, tall) in [(1600.0, 1300.0), (1344.0, 795.0), (850.0, 567.0), (684.0, 435.0), (560.0, 420.0), (440.0, 420.0), (380.0, 300.0)].into_iter().chain(low) {
            let plan = Plan::of(width, tall);
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
            assert!(plan.size.y <= (tall * 0.5).max(TALL * if plan.medal > 0.0 { WITH_MEDALS } else { SCALES.0 }) + 1.0, "{width}: {} of {tall}", plan.size.y);
            assert!(whole.contains_rect(plan.picture) && whole.contains_rect(plan.strip) && plan.picture.max.y < plan.strip.min.y, "{width}: {plan:?}");
            let shield = plan.insignia.shrink2(vec2(plan.insignia.width() * MARGIN, 0.0));
            assert!(shield.min.x >= plan.picture.min.x && plan.insignia.min.y >= -4.0 && plan.insignia.max.y <= plan.size.y + 4.0, "{width}: {plan:?}");
            assert!(plan.picture.min.x + plan.words >= shield.max.x + 8.0, "{width}: the words stand on the insignia");
            // The name, the rank, the medals and the road one under another.
            assert!(plan.under_the_rank() + plan.road() <= plan.picture.height() + 6.0, "{width}: {} of {}", plan.under_the_rank() + plan.road(), plan.picture.height());
            if plan.medal > 0.0 {
                assert!(plan.under_the_rank() <= plan.medals() + 1.5, "{width}: the medals stand on the rank");
            }
            assert!(plan.strip.width() - plan.words >= 200.0, "{width}: no room for a number");
            // The model stands in the clear part of the picture, beside the medals.
            assert!(plan.picture.expand(0.5).contains_rect(plan.model) && plan.model.min.x + plan.model.width() * 0.2 >= plan.picture.min.x + plan.words, "{width}: {plan:?}");
        }
    }

    /// The numbers run from what they were to what they are, and rest there; and are there at once where
    /// nothing moves.
    #[test]
    fn the_numbers_run_on() {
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
        plate.hand_over(Some(4), "Kestrel".into());
        assert_eq!(plate.hanging(&ctx, 1.0, None).0, Some(4));
        let (hangs, spin) = plate.hanging(&ctx, 1.0 + f64::from(AWAY) * 0.9, None);
        assert!(hangs == Some(4) && spin > 0.8 && spin < FRAC_PI_2);
        assert!(plate.going(1.0 + f64::from(AWAY) * 0.9).is_some_and(|(name, gone)| name == "Kestrel" && gone > 0.8));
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
