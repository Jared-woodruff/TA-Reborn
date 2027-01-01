//! The commanders of this device, the Profile page's COMMANDERS: a row each with their picture, name, rank and XP; beside
//! them the chosen one, their insignia over the land they have won on most, and what can be done:
//! switched to, or deleted; the active one edited. And the profiles that cannot be read, with what can be done with them.
//! (Also what the page shows while nobody commands yet.)

use std::sync::Arc;

use egui::{Color32, Galley, Id, Rect, Response, RichText, Sense, TextureHandle, Ui, Vec2, pos2, vec2};
use ta_config::achievements;
use ta_config::profiles::{Allegiance, Career, Profile, Unreadable};
use ta_ui::i18n::{grouped, n, t, tf, upper};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::deck;
use crate::app::LauncherApp;
use crate::foundry::{self, Piece};
use crate::library::screen::{self, Screen, Stand, by};
use crate::library::{self, Card, Column, Fact};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// What is asked for of a commander, or of a profile that cannot be read: its folder opened, it moved away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowAction { Switch, Edit, Open, Delete, New }

/// A commander's rank as their row shows it: their career's, or that it is not read yet, or that
/// it cannot be.
#[derive(Clone, Copy)]
pub(crate) enum Rank<'a> { Of(&'a Career), Unknown, Unreadable }

/// The battlefield a commander's strip is of: the one they have won on most.
pub(crate) fn homeland(career: &Career) -> Option<&str> {
    career.map_wins.iter().filter(|(map, wins)| !map.is_empty() && **wins > 0).max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0))).map(|(map, _)| map.as_str())
}

/// What is known of a commander, for their row and beside it.
pub(crate) struct Known<'a> {
    pub entry: &'a Profile,
    pub rank: Rank<'a>,
    pub portrait: Option<TextureHandle>,
    pub active: bool,
}

// ---- Nobody commands yet ------------------------------------------------------------------------

/// The page of a device where nobody commands yet, on one great screen: over the world from orbit what a profile is for
/// and the way to one, and in the screen's lowest bays what its record will hold.
pub(crate) struct Invitation {
    weight: f32,
    title: Arc<Galley>,
    words: Arc<Galley>,
    /// What went wrong as their profile was read.
    problem: Option<Arc<Galley>>,
    button: Vec2,
    promises: Promises,
}

impl Invitation {
    /// Between its title, its words and what went wrong; and over its button.
    const LINES: f32 = 8.0;

    /// On a screen `width` across, its steel of `weight`.
    pub(crate) fn of(ui: &Ui, width: f32, weight: f32, problem: Option<&str>) -> Invitation {
        let room = width - 2.0 * Self::inset(weight);
        let lines = if width < 620.0 { room } else { (width * 0.62).clamp(400.0, 760.0).min(room) };
        let title = widgets::wrapped_galley(ui, RichText::new(upper(t("Create your commander profile"))).font(display(by(weight, 27.0, 44.0))), lines);
        let words = widgets::wrapped_galley(ui, RichText::new(t("Your profile keeps your settings, saves and career separate from other players on this device.")).font(body(by(weight, 13.6, 16.0))), lines.min(520.0));
        let problem = problem.map(|problem| widgets::wrapped_galley(ui, RichText::new(problem).font(body(by(weight, 12.6, 14.0))), lines.min(520.0)));
        let button = vec2(by(weight, 220.0, 330.0).min(room), by(weight, 40.0, 56.0)).round();
        Invitation { weight, title, words, problem, button, promises: Promises::of(ui, width, weight) }
    }

    fn inset(weight: f32) -> f32 { by(weight, 20.0, 40.0).round() }

    /// What is said over the promises, and the button.
    fn tall(&self) -> f32 {
        self.title.size().y + Self::LINES + self.words.size().y + self.problem.as_ref().map_or(0.0, |line| Self::LINES + line.size().y) + by(self.weight, 14.0, 26.0) + self.button.y
    }

    /// The least height of its screen, conduit to conduit.
    pub(crate) fn least(&self) -> f32 {
        self.tall() + 2.0 * by(self.weight, 16.0, 30.0) + self.promises.tall
    }

    /// On its `screen`, over the `world`; `blocked`: why no profile can be made now. Whether the way to one was taken.
    pub(crate) fn show(&self, ui: &mut Ui, screen: &Screen, world: Option<(TextureHandle, f32)>, blocked: Option<&'static str>) -> bool {
        let (weight, view) = (self.weight, screen.view());
        screen.glass(ui);
        let foot = (screen.path.max.y - self.promises.tall).round();
        let sky = view.with_max_y(foot);
        let painter = ui.painter_at(sky);
        painter.rect_filled(sky, 0.0, INSET);
        let left = view.min.x + Self::inset(weight);
        if let Some((world, come)) = world {
            painter.image(world.id(), sky, deck::window(world.size_vec2(), sky, 0.96, Vec2::ZERO), Color32::from_gray((250.0 * come) as u8));
            painter.add(deck::shaded(sky, left + self.title.size().x.max(self.words.size().x) * 1.1, 190));
        }
        painter.add(metal::shade_inside(sky, 16.0 * weight, 0.8));
        let mut y = sky.center().y - self.tall() / 2.0;
        ui.interact(Rect::from_min_size(pos2(left, y), self.title.size()), Id::new("invitation_title"), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t("Create your commander profile")));
        metal::embossed(ui.painter(), pos2(left, y), self.title.clone(), TEXT_BRIGHT);
        y += self.title.size().y;
        for (k, (line, ink)) in [(Some(&self.words), TEXT), (self.problem.as_ref(), WARN)].into_iter().enumerate() {
            let Some(line) = line else { continue };
            y += Self::LINES;
            ui.interact(Rect::from_min_size(pos2(left, y), line.size()), Id::new(("invitation_words", k)), Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, line.text()));
            metal::outlined(ui.painter(), pos2(left, y), line.clone(), ink);
            y += line.size().y;
        }
        let place = Rect::from_min_size(pos2(left, y + by(weight, 14.0, 26.0)).round(), self.button);
        let taken = screen::placed(ui, Id::new("commander_first"), place, |ui| {
            let create = ui.add_enabled(blocked.is_none(), ActionButton::primary("CREATE PROFILE").great(false).size(place.width(), place.height()));
            match blocked { Some(why) => create.disabled_tip(why), None => create }.clicked()
        });
        let bays = self.promises.show(ui, screen.path.with_min_y(foot));
        screen.steel(ui, |works| {
            for x in bays { works.divider(x, foot, screen.path.max.y); }
            works.divider_across(foot, screen.path.min.x, screen.path.max.x);
        });
        taken
    }
}

/// What a commander's record will hold, a bay each: the ranks to rise through, the medals to earn, a place of one's own
/// on the device.
struct Promises {
    /// Their height along a screen's foot; how wide a bay is, how far in what it holds stands, how large its pieces are.
    tall: f32,
    wide: f32,
    inset: f32,
    piece: f32,
    /// What each promises: in a word or two, and in a sentence.
    told: Vec<(Arc<Galley>, Arc<Galley>)>,
}

impl Promises {
    const APART: f32 = 5.0;

    fn of(ui: &Ui, width: f32, weight: f32) -> Promises {
        let promises: [(&str, String); 3] = [
            (n("RISE THROUGH THE RANKS"), tf("Every battle earns experience: {n} ranks from Recruit to Commander, each with its insignia.", &[("n", &ta_config::profiles::RANKS.len())])),
            (n("EARN ACHIEVEMENTS"), tf("{n} feats of the campaigns, skirmishes, multiplayer and battle, in bronze, silver, gold and platinum.", &[("n", &achievements::ALL.len())])),
            (n("A PLACE OF YOUR OWN"), t("Each commander keeps their own settings, saved games, replays and photos, and their own match history.").to_string()),
        ];
        let wide = width / promises.len() as f32;
        let inset = by(weight, 13.0, 22.0).round();
        let room = wide - 2.0 * inset;
        // (Five of them side by side, each as large as goes.)
        let piece = ((room - 4.0 * Self::APART) / 5.0).floor().clamp(12.0, by(weight, 44.0, 72.0));
        let told: Vec<_> = promises.iter().map(|(title, words)| (
            widgets::wrapped_galley(ui, RichText::new(t(title)).font(strong(by(weight, 13.0, 16.0))), room),
            widgets::wrapped_galley(ui, RichText::new(words).font(body(by(weight, 12.6, 14.2))), room))).collect();
        let most = told.iter().map(|(title, words)| title.size().y + 3.0 + words.size().y).fold(0.0, f32::max);
        Promises { tall: (inset + piece + by(weight, 8.0, 14.0) + most + inset).round(), wide, inset, piece, told }
    }

    /// In `foot`, the lowest part of a screen: where the bars between their bays stand.
    fn show(&self, ui: &Ui, foot: Rect) -> Vec<f32> {
        let (ranks, medals, painter) = (ta_config::profiles::RANKS.len(), achievements::ALL.len(), ui.painter());
        for (k, (title, words)) in self.told.iter().enumerate() {
            let bay = Rect::from_min_size(foot.min + vec2(k as f32 * self.wide, 0.0), vec2(self.wide, foot.height()));
            ui.interact(bay, Id::new(("promise", k)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}: {}", title.text(), words.text())));
            let at = bay.min + Vec2::splat(self.inset);
            let place = |k: usize| Rect::from_min_size(at + vec2(k as f32 * (self.piece + Self::APART), 0.0), Vec2::splat(self.piece));
            // Its pieces: insignia from the first rank up, medals of each metal, the two sides' frames.
            for at in 0..5 {
                match k {
                    0 => ta_ui::badges::paint_piece(ui.ctx(), painter, place(at), Piece::Insignia(at * (ranks - 1) / 4), 1.0, Color32::WHITE),
                    1 => ta_ui::badges::paint_piece(ui.ctx(), painter, place(at), Piece::Medal(at * (medals - 1) / 4), 1.0, Color32::WHITE),
                    _ => if let Some(side) = [Allegiance::Arm, Allegiance::Core].get(at) { portrait(painter, place(at), None, Some(*side)); },
                }
            }
            let below = pos2(at.x, bay.max.y - self.inset - (title.size().y + 3.0 + words.size().y).max(foot.height() - 2.0 * self.inset - self.piece - 14.0).min(foot.height()));
            let below = pos2(below.x, below.y.max(at.y + self.piece + 6.0));
            painter.galley_with_override_text_color(below.round(), title.clone(), CREAM);
            painter.galley_with_override_text_color((below + vec2(0.0, title.size().y + 3.0)).round(), words.clone(), TEXT);
        }
        (1..self.told.len()).map(|k| (foot.min.x + k as f32 * self.wide).round()).collect()
    }
}

// ---- The rows, and who is chosen of them ---------------------------------------------------------

/// How tall a commander's row is, in a small window and in a large one, and at most, where there are few of them; and how
/// wide it has their XP.
const ROW: (f32, f32) = (54.0, 62.0);
const HIGHEST: (f32, f32) = (76.0, 108.0);
const EARNED: f32 = 120.0;

/// How tall the rows of so `many` are, `room` high: they take what there is, as far as is good to look at.
pub(crate) fn row_height(weight: f32, room: f32, many: usize) -> f32 {
    (room / many.max(1) as f32).clamp(by(weight, ROW.0, ROW.1), by(weight, HIGHEST.0, HIGHEST.1)).floor()
}

impl Known<'_> {
    /// Their rank in words, and its colour where that is not the row's own.
    fn ranks(&self) -> (String, Option<Color32>) {
        match self.rank {
            Rank::Of(career) => (ta_ui::profiles::rank_text(career), None),
            Rank::Unknown => (String::new(), None),
            Rank::Unreadable => (t("Service record unreadable").to_string(), Some(RED)),
        }
    }
}

/// A picture of a commander in `frame`, their side's stamp on its corner; without one, the emblem.
fn portrait(painter: &egui::Painter, frame: Rect, picture: Option<&TextureHandle>, side: Option<Allegiance>) {
    painter.rect_filled(frame, 0.0, INSET);
    match picture {
        Some(picture) => {
            let size = picture.size_vec2();
            painter.image(picture.id(), frame, library::fill_uv(size.x / size.y.max(1.0), frame.aspect_ratio()), Color32::WHITE);
        }
        None => widgets::paint_emblem(painter, Rect::from_center_size(frame.center(), Vec2::splat(frame.width().min(frame.height()) * 0.74))),
    }
    if let Some(side) = side { ta_ui::profiles::badge(painter, frame.shrink(3.0), side); }
}

/// A commander's row at `rect`: their picture, their name, rank and side, their XP.
pub(crate) fn commander_row(ui: &mut Ui, rect: Rect, known: &Known, selected: bool) -> Response {
    let entry = known.entry;
    let (rank, ink) = known.ranks();
    let side = tf("{faction} allegiance", &[("faction", &entry.allegiance.label())]);
    let xp = match known.rank { Rank::Of(career) => tf("{xp} XP", &[("xp", &grouped(career.total_xp()))]), _ => String::new() };
    let active = known.active.then(|| t("ACTIVE PROFILE"));
    let detail = [rank.as_str(), side.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
    let spoken = [entry.name.as_str(), active.unwrap_or(""), &detail, &xp].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
    let card = Card { title: &entry.name, detail: &detail, ink, selected, spoken: &spoken, ribbon: active, ..Default::default() };
    library::picture_row_columns(ui, Id::new(("commander", &entry.id)), rect, 1.0, card, &[Column { text: &xp, width: EARNED }], |ui, frame| {
        portrait(ui.painter(), frame, known.portrait.as_ref(), Some(entry.allegiance));
    })
}

/// A row at `rect` for a profile that cannot be read: what it is, and its folder's name.
pub(crate) fn unreadable_row(ui: &mut Ui, rect: Rect, entry: &Unreadable, selected: bool) -> Response {
    let (title, folder) = (t("A profile that cannot be read"), entry.folder.file_name().unwrap_or_default().to_string_lossy());
    let spoken = format!("{title} · {folder}");
    let card = Card { title, detail: &folder, lamps: &[RED], selected, dim: true, spoken: &spoken, ..Default::default() };
    library::picture_row(ui, Id::new(("unreadable_profile", &entry.id)), rect, 1.0, card, |ui, frame| portrait(ui.painter(), frame, None, None))
}

/// Where the buttons for a chosen one stand: what they are for first, then the rest of them, joined.
struct Places { main: Rect, away: Rect, new: Rect }

impl Places {
    /// Under their screen (`stand`), or with no room beside the list all in one row `under` that; `away` is the label of the
    /// way to be rid of them.
    fn of(ui: &Ui, hung: (Rect, Option<Rect>), away: &str) -> Places {
        let wide = |label: &str, tall: f32| ActionButton::secondary(label).height(tall).width_in(ui).ceil();
        match hung {
            (main, Some(rest)) => {
                let new = wide(NEW, rest.height()).min((rest.width() * 0.5).floor());
                let places = screen::joined(ui, rest, &[new]);
                Places { main, away: places[0], new: places[1] }
            }
            (row, None) => {
                let most = (row.width() * 0.34).floor();
                let places = screen::joined(ui, row, &[wide(away, row.height()).min(most), wide(NEW, row.height()).min(most)]);
                Places { main: places[0], away: places[1], new: places[2] }
            }
        }
    }
}

const NEW: &str = n("NEW PROFILE");

/// What may be asked of a commander now: why nobody can be switched to, edited or deleted; why this one cannot be deleted;
/// whether their first button has only just come up there.
#[derive(Clone, Copy)]
pub(crate) struct Ways {
    pub blocked: Option<&'static str>,
    pub only: Option<&'static str>,
    pub fresh: bool,
}

/// NEW PROFILE at `rect`.
fn new_profile(ui: &mut Ui, rect: Rect, blocked: Option<&'static str>) -> Option<RowAction> {
    screen::placed(ui, Id::new("commander_new"), rect, |ui| {
        let new = ui.add_enabled(blocked.is_none(), ActionButton::secondary(NEW).size(rect.width(), rect.height()));
        let new = match blocked { Some(why) => new.disabled_tip(why), None => new.hover_tip(t("Someone else playing here keeps their own settings, saves and career")) };
        new.clicked().then_some(RowAction::New)
    })
}

/// What can be done with a commander, their buttons at `hung` (what they are for, and the rest; or all in one row).
pub(crate) fn commander_deeds(ui: &mut Ui, known: &Known, ways: Ways, hung: (Rect, Option<Rect>)) -> Option<RowAction> {
    let (Ways { blocked, only, fresh }, name) = (ways, &known.entry.name);
    let places = Places::of(ui, hung, n("DELETE"));
    let main = screen::placed(ui, Id::new("commander_main"), places.main, |ui| {
        let (label, action) = if known.active { (n("EDIT PROFILE"), RowAction::Edit) } else { (n("SWITCH TO"), RowAction::Switch) };
        let main = ui.add_enabled(blocked.is_none(), ActionButton::primary(label).great(false).size(places.main.width(), places.main.height()).about(name).answers(fresh));
        let main = match (blocked, known.active) {
            (Some(why), _) => main.disabled_tip(why),
            (None, true) => main.hover_tip(t("Change your name, motto, allegiance or picture")),
            (None, false) => main.hover_tip(t("Play as this commander, with their settings, saves and career")),
        };
        main.clicked().then_some(action)
    });
    let away = screen::placed(ui, Id::new("commander_delete"), places.away, |ui| {
        let delete = ui.add_enabled(blocked.is_none() && only.is_none(), ActionButton::secondary("DELETE").size(places.away.width(), places.away.height()).about(name));
        let delete = match blocked.or(only) { Some(why) => delete.disabled_tip(why), None => delete.hover_tip(t("Move this profile to the Recycle Bin")) };
        delete.clicked().then_some(RowAction::Delete)
    });
    main.or(away).or(new_profile(ui, places.new, blocked))
}

/// What can be done with a profile that cannot be read, its buttons at `hung`.
pub(crate) fn unreadable_deeds(ui: &mut Ui, entry: &Unreadable, blocked: Option<&'static str>, hung: (Rect, Option<Rect>)) -> Option<RowAction> {
    let name = entry.folder.file_name().unwrap_or_default().to_string_lossy();
    let places = Places::of(ui, hung, n("MOVE TO RECYCLE BIN"));
    let main = screen::placed(ui, Id::new("commander_main"), places.main, |ui| {
        ui.add(ActionButton::primary("OPEN FOLDER").great(false).size(places.main.width(), places.main.height()).about(&name))
            .hover_tip(t("Its folder: repair its files there, or take what is in it")).clicked().then_some(RowAction::Open)
    });
    let away = screen::placed(ui, Id::new("commander_delete"), places.away, |ui| {
        let remove = ui.add_enabled(blocked.is_none(), ActionButton::secondary("MOVE TO RECYCLE BIN").size(places.away.width(), places.away.height()).about(&name));
        match blocked { Some(why) => remove.disabled_tip(why), None => remove.hover_tip(t("Move this profile to the Recycle Bin")) }.clicked().then_some(RowAction::Delete)
    });
    main.or(away).or(new_profile(ui, places.new, blocked))
}

impl LauncherApp {
    /// A commander where they `stand`: their insignia over the land they won on most, what there is to say of them, what can
    /// be done with them.
    pub(crate) fn told_commander(&mut self, ui: &mut Ui, known: &Known, ways: Ways, stand: &Stand) -> Option<RowAction> {
        let (entry, weight) = (known.entry, stand.screen.weight);
        let land = match known.rank { Rank::Of(career) => homeland(career), _ => None };
        self.want_lands(ui.ctx(), land.map(str::to_string));
        let LauncherApp { stills, foundry, .. } = self;
        let stage = |ui: &mut Ui, rect: Rect| {
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, INSET);
            let side = (rect.height() - 2.0 * by(weight, 12.0, 18.0)).min(rect.width() * 0.6).clamp(20.0, 240.0).round();
            let at = Rect::from_center_size(rect.center(), Vec2::splat(side));
            if let Some((picture, come)) = land.and_then(|map| super::land_of(ui.ctx(), stills, map)) {
                painter.image(picture.id(), rect, deck::window(picture.size_vec2(), rect, 0.94, Vec2::ZERO), Color32::from_gray((118.0 * come) as u8));
                widgets::soft_glow(&painter, at.center(), side * 0.30, side * 0.84, Color32::from_black_alpha(180));
            }
            match known.rank {
                Rank::Of(career) => {
                    let stance = foundry::gleams(ui, Id::new("commander_insignia"), ui.rect_contains_pointer(at));
                    foundry.paint(ui, &painter, at, Piece::Insignia(career.rank().grade), stance, 1.0, 1.0);
                }
                _ => portrait(&painter, at.shrink(side * 0.12), known.portrait.as_ref(), Some(entry.allegiance)),
            }
            painter.add(metal::shade_inside(rect, 13.0 * weight, 0.75));
        };
        let mut asked = None;
        let words = |ui: &mut Ui| {
            if let Some((main, rest)) = stand.among(ui) { asked = commander_deeds(ui, known, ways, (main, Some(rest))); }
            screen::title(ui, &entry.name, Vec2::ZERO);
            let (rank, ink) = known.ranks();
            if !rank.is_empty() {
                ui.add(egui::Label::new(RichText::new(upper(&rank)).font(label(by(weight, 11.4, 12.4))).color(ink.unwrap_or(STEEL))).wrap());
            }
            if !entry.motto.is_empty() {
                ui.add(egui::Label::new(RichText::new(format!("\u{201c}{}\u{201d}", entry.motto)).font(body(by(weight, 13.0, 14.6))).italics().color(TEXT)).wrap());
            }
            if let Some(why) = ways.blocked {
                ui.add(egui::Label::new(RichText::new(why).font(body(by(weight, 12.4, 13.4))).color(STEEL)).wrap());
            }
            if let Rank::Of(career) = known.rank {
                ui.add_space(by(weight, 1.0, 4.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                let earned = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).count();
                let share = |part: f64, all: f64| (part / all.max(1.0)) as f32;
                library::facts(ui, &[
                    Fact::new(n("CAREER XP"), grouped(career.total_xp())).scale(0.0, career.rank().progress),
                    Fact::new(n("BATTLES"), grouped(career.matches_finished)),
                    Fact::new(n("VICTORIES"), grouped(career.wins)).scale(0.0, share(career.wins as f64, career.matches_finished as f64)),
                    Fact::new(n("TIME PLAYED"), ta_ui::profiles::duration(career.played_seconds)),
                    Fact::new(n("MEDALS"), format!("{earned} / {}", achievements::ALL.len())).scale(0.0, share(earned as f64, achievements::ALL.len() as f64)),
                ]);
            }
        };
        stand.show(ui, Id::new(("commander_told", &entry.id)), None, stage, words);
        if let Some((main, rest)) = stand.hung { asked = asked.or(commander_deeds(ui, known, ways, (main, Some(rest)))); }
        asked
    }

    /// A profile that cannot be read where it `stand`s: what that means, where it is and why, what can be done with it.
    pub(crate) fn told_unreadable(&mut self, ui: &mut Ui, entry: &Unreadable, blocked: Option<&'static str>, stand: &Stand) -> Option<RowAction> {
        let weight = stand.screen.weight;
        let stage = |ui: &mut Ui, rect: Rect| {
            let painter = ui.painter_at(rect);
            let side = (rect.height() * 0.5).min(rect.width() * 0.4).round();
            widgets::paint_emblem(&painter.with_clip_rect(rect), Rect::from_center_size(rect.center(), Vec2::splat(side)));
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(150));
            let mut works = Works::new(ui.ctx(), 1.0);
            works.lamps(Rect::from_center_size(rect.center() + vec2(0.0, side * 0.5 + by(weight, 14.0, 22.0)), vec2(42.0, 13.0)), 6, 6.0, Lamp::Red);
            painter.add(works.done());
        };
        let mut asked = None;
        let words = |ui: &mut Ui| {
            if let Some((main, rest)) = stand.among(ui) { asked = unreadable_deeds(ui, entry, blocked, (main, Some(rest))); }
            screen::title(ui, t("A profile that cannot be read"), Vec2::ZERO);
            let text = |ui: &mut Ui, words: &str, font: egui::FontId, colour: Color32| { ui.add(egui::Label::new(RichText::new(words).font(font).color(colour)).wrap()); };
            text(ui, t("Its files are damaged, or from a newer version of TA Reborn. They are left as they are: repair them in their folder, or move them to the Recycle Bin."), body(by(weight, 13.0, 14.4)), TEXT);
            text(ui, &entry.folder.display().to_string(), mono(12.0), STEEL);
            text(ui, &ta_ui::profiles::first_line(&entry.error), body(12.6), WARN);
        };
        stand.show(ui, Id::new(("unreadable_told", &entry.id)), None, stage, words);
        if let Some((main, rest)) = stand.hung { asked = asked.or(unreadable_deeds(ui, entry, blocked, (main, Some(rest)))); }
        asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A commander's strip is of the land they have won on most; of two alike always the same one.
    #[test]
    fn a_strip_is_of_the_land_won_on_most() {
        let mut career = Career::default();
        assert_eq!(homeland(&career), None);
        career.map_wins = [("Mossvale".to_string(), 2), ("".to_string(), 9), ("Cinder Basin".to_string(), 4), ("Coast To Coast".to_string(), 4), ("Seven Islands".to_string(), 0)].into();
        assert_eq!(homeland(&career), Some("Cinder Basin"));
    }

    /// A few commanders stand high, many close together, as far as is good to look at and to read.
    #[test]
    fn rows_are_as_high_as_there_is_room_for() {
        for weight in [0.62, 0.86, 1.0] {
            let (least, most) = (by(weight, ROW.0, ROW.1).floor(), by(weight, HIGHEST.0, HIGHEST.1).floor());
            assert_eq!((row_height(weight, 480.0, 1), row_height(weight, 480.0, 40)), (most, least), "{weight}");
            assert_eq!(row_height(weight, 4.0 * 72.0, 4), 72.0, "{weight}: all there is");
        }
    }
}
