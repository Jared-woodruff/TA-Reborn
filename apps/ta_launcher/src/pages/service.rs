//! The overview of a service record: the last battles, each on the land it was fought on, and under them the tables of
//! the whole career (`ta_ui::profiles::Table`); beside them the land the commander won on most, and what is
//! nearly earned, the achievements with the least missing. And what the list of battles shares with it: how a battle of
//! the record is told of.

use std::cell::{Cell, RefCell};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::{Color32, Context, Id, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement};
use ta_config::profiles::{Career, MatchMode, MatchRecord, Profile};
use ta_ui::badges;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::profiles::{CampaignSummary, CareerData, Table, achievement_words, duration, mode_label};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::deck::{self, Mode};
use super::land::Stage;
use super::plate::{self, Asked, Ground};
use super::reels;
use crate::app::LauncherApp;
use crate::foundry::{self, Foundry, Piece};
use crate::library::screen::{self, Screen, Stand, by, level_with, lettered};
use crate::library::{self, Card};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How many battles are shown at most, and how many achievements.
const LATEST: usize = 3;
const NEAREST: usize = 3;
/// The least a battle's bay is wide, how tall its picture is by that, and the room its words have under it in a small
/// window and in a large one.
const BAY: f32 = 150.0;
const WELL: f32 = 0.6;
const WORDS: (f32, f32) = (46.0, 54.0);
/// How tall a row of what is nearly earned stands, where it has no screen of its own to share.
const REACH: (f32, f32) = (46.0, 56.0);

// ---- A battle of the record --------------------------------------------------------------------

/// How a battle came out, in a word, and the colour of its lamp.
pub(super) fn ended(record: &MatchRecord) -> (&'static str, Color32) {
    match (record.counters.won, record.counters.finished) {
        (true, _) => (t("VICTORY"), LIVE),
        (_, true) => (t("DEFEAT"), RED),
        _ => (t("UNFINISHED"), STEEL),
    }
}

/// What a battle goes by: its mission's name, else its battlefield, else the kind of battle it was.
pub(super) fn called(record: &MatchRecord, campaigns: &[CampaignSummary]) -> String {
    let context = &record.context;
    if let Some(mission) = &context.mission {
        return campaigns.iter().find(|campaign| campaign.id.eq_ignore_ascii_case(&mission.campaign)).and_then(|campaign| campaign.missions.get(mission.index as usize)).cloned()
            .unwrap_or_else(|| tf("Mission {n}", &[("n", &(mission.index + 1))]));
    }
    if context.map.is_empty() { t(mode_label(context.mode)).to_string() } else { context.map.clone() }
}

/// When a battle was fought, as far as its record knows.
pub(super) fn when(record: &MatchRecord) -> Option<SystemTime> {
    let at = if record.started_at != 0 { record.started_at } else { record.updated_at };
    // (None too for one that no clock has, in a record changed by hand.)
    if at == 0 { None } else { UNIX_EPOCH.checked_add(Duration::from_secs(at)) }
}

/// The kind of battle, where it does not go by that already.
pub(super) fn kind(record: &MatchRecord) -> Option<&'static str> {
    let context = &record.context;
    (context.mode != MatchMode::Unknown && (context.mission.is_some() || !context.map.is_empty())).then(|| t(mode_label(context.mode)))
}

/// The battlefield a battle's picture is of, and the way into the game it was fought by.
pub(super) fn field(record: &MatchRecord) -> (Option<&str>, Mode) {
    (Some(record.context.map.as_str()).filter(|map| !map.is_empty()), reels::way_of(Some(record.context.mode)))
}

// ---- What is within reach ----------------------------------------------------------------------

/// The achievements nearest to being earned: those with the largest share of them done, the easier ones
/// first where that is the same, no two of one kind (their badge is the same) while there are others.
fn nearest(career: &Career, count: usize) -> Vec<&'static Achievement> {
    let mut open: Vec<(f32, &'static Achievement)> = achievements::ALL.iter().filter(|a| !a.hidden && !a.is_unlocked(career)).map(|a| (share(a, career), a)).collect();
    open.sort_by(|(done, a), (other, b)| other.total_cmp(done).then(a.tier.cmp(&b.tier)).then(a.index().cmp(&b.index())));
    let mut kinds: Vec<&str> = Vec::new();
    let (mut first, mut rest) = (Vec::new(), Vec::new());
    for (_, a) in open {
        if kinds.contains(&a.badge) {
            rest.push(a);
        } else {
            kinds.push(a.badge);
            first.push(a);
        }
    }
    first.extend(rest);
    first.truncate(count);
    first
}

/// How much of `a` is done (0 to 1), from where every career starts: its first level is nothing done yet.
pub(super) fn share(a: &Achievement, career: &Career) -> f32 {
    let start = a.progress(&Career::default());
    (a.progress(career).saturating_sub(start) as f64 / a.target.saturating_sub(start).max(1) as f64).clamp(0.0, 1.0) as f32
}

/// How little is missing for `a`: "3 to go", "2h 10m to go".
pub(super) fn to_go(a: &Achievement, career: &Career) -> String {
    let left = a.target.saturating_sub(a.progress(career));
    tf("{n} to go", &[("n", &if a.counts_seconds() { duration(left) } else { grouped(left) })])
}

/// The way to all there is of what `title` names, in how many words it takes ("SHOW ALL 186"): at the right end of `row`,
/// its letters' middle at `middle`, where what stands before it ends (`end`) soon enough. Whether it was taken.
fn show_all(ui: &mut Ui, id: Id, row: egui::Rangef, middle: f32, end: f32, title: &str, count: usize) -> bool {
    let words = tf("SHOW ALL {n}", &[("n", &grouped(count as u64))]);
    let galley = widgets::galley(ui, RichText::new(&words).font(strong(11.5)));
    let left = row.max - galley.size().x;
    if left < end + 14.0 {
        return false;
    }
    let at = Rect::from_min_size(level_with(&galley, left, middle), galley.size() + vec2(1.0, 1.0));
    let link = screen::placed(ui, id, at, |ui| widgets::text_link(ui, &words));
    link.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, format!("{} · {}", t(title), tf("SHOW ALL {n}", &[("n", &count)]))));
    if link.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
    }
    link.clicked()
}

impl LauncherApp {
    /// Has the battlefields of these battles drawn, those that are not here yet; not while a game has the
    /// graphics card.
    pub(super) fn want_fields<'a>(&mut self, ctx: &Context, records: impl IntoIterator<Item = &'a MatchRecord>) {
        self.want_lands(ctx, records.into_iter().filter_map(|record| field(record).0).map(str::to_string));
    }

    /// [`want_fields`](Self::want_fields) by the maps' names.
    pub(crate) fn want_lands(&mut self, ctx: &Context, maps: impl IntoIterator<Item = String>) {
        if self.reliefs.refused() || self.stage() == Stage::Away {
            return;
        }
        let root = self.detection.install().map(|install| install.root.clone());
        let cache = crate::library::cache_dir(&self.store.dir(), "battles");
        let fields: Vec<_> = maps.into_iter().map(|map| self.field_now(map)).collect();
        self.stills.want(ctx, root.as_deref(), fields, &self.mods, cache);
    }

    /// The overview, on the `list`'s screen and where its land `stand`s; without that, what is nearly earned and the medals
    /// worn come among the rest. What was asked for in it.
    pub(crate) fn overview(&mut self, ui: &mut Ui, profile: &Profile, data: &CareerData, list: &Screen, stand: Option<&Stand>) -> Option<Asked> {
        self.want_fields(ui.ctx(), data.history.iter().take(LATEST));
        let (path, weight) = (list.path, list.weight);
        // (Clear of the scroll bar's lane, which a bar closes off.)
        let across = path.width() - library::channel(weight);
        let mut asked = None;
        list.holds(ui, Id::new("profile_overview"), false, self.capture_scroll, |ui| {
            asked = self.latest(ui, data, list, across);
            if stand.is_none() {
                asked = asked.take().or(self.nearly_among(ui, &data.career, list, across)).or(self.worn_among(ui, profile, &data.career, list, across));
            }
            tables(ui, &data.career, list, across);
        });
        list.steel(ui, |works| works.divider(path.min.x + across, path.min.y, path.max.y));
        if let Some(stand) = stand {
            asked = asked.or(self.home(ui, profile, &data.career, stand));
        }
        asked
    }

    /// The last battles, each on its land in a bay of its own; a press watches it again, or tells the rest of it.
    fn latest(&mut self, ui: &mut Ui, data: &CareerData, screen: &Screen, across: f32) -> Option<Asked> {
        const TITLE: &str = n("LATEST BATTLES");
        let weight = screen.weight;
        let columns = ((across / BAY) as usize).clamp(1, LATEST);
        let shown = data.history.len().min(columns);
        let mut asked = None;
        let (head, _) = ui.allocate_exact_size(vec2(across, library::HEADING), Sense::hover());
        let end = library::strip(ui, screen, head, TITLE);
        let row = egui::Rangef::new(head.min.x, head.max.x - screen.inset());
        if data.history.len() > shown && show_all(ui, Id::new("overview_all_battles"), row, head.center().y, end, TITLE, data.history.len()) {
            asked = Some(Asked::Battles);
        }
        let wide = across / columns as f32;
        let well = (wide * WELL).round();
        let (row, _) = ui.allocate_exact_size(vec2(across, well + by(weight, WORDS.0, WORDS.1).round()), Sense::hover());
        if shown == 0 {
            none_yet(ui, row, self.posters.picture(ui.ctx(), Mode::Skirmish));
            library::rack(ui, screen, row, 1);
            return asked;
        }
        let edge = |column: usize| (row.min.x + column as f32 * wide).round();
        for (k, record) in data.history.iter().take(shown).enumerate() {
            let bay = Rect::from_x_y_ranges(edge(k)..=edge(k + 1), row.y_range());
            if self.fought(ui, bay, well, k, record, data) {
                asked = Some(data.replays.get(&record.id).map_or_else(|| Asked::Battle(record.id.clone()), |path| Asked::Watch(path.clone())));
            }
        }
        library::rack(ui, screen, row, columns);
        asked
    }

    /// One battle in its `bay`, its land's picture `well` tall: whether it was pressed.
    fn fought(&self, ui: &mut Ui, bay: Rect, well: f32, k: usize, record: &MatchRecord, data: &CareerData) -> bool {
        let replay = data.replays.contains_key(&record.id);
        let mut own = ui.new_child(egui::UiBuilder::new().max_rect(bay).id_salt(("latest", k)));
        if replay && self.game_running() {
            own.disable();
        }
        let ui = &mut own;
        let (word, lamp) = ended(record);
        let name = called(record, &data.campaigns);
        let xp = tf("+{xp} XP", &[("xp", &grouped(record.earned_xp))]);
        let mut details: Vec<String> = [kind(record).map(str::to_string), Some(crate::battles::length(record.counters.played_seconds)), when(record).map(crate::battles::age)].into_iter().flatten().collect();
        let does = t(if replay { "WATCH" } else { "DETAILS" });
        let spoken = format!("{does} · {name} · {} · {word} · {xp}", details.join(" · "));
        details.push(xp);
        let details = details.join(" · ");
        let lamps = [lamp];
        let card = Card {
            title: &name, detail: &details, lamps: if record.counters.won || record.counters.finished { &lamps } else { &[] }, spoken: &spoken, ribbon: Some(word),
            sound: Some(if replay { Mode::Skirmish.sound() } else { ta_ui::sound::UiSound::Tab }), ..Default::default()
        };
        let (map, way) = field(record);
        let response = library::card_seen(ui, ui.id().with("picture"), bay, well, card, |ui, frame, _, lit| {
            ui.painter().rect_filled(frame, 0.0, INSET);
            if let Some((picture, come)) = self.battlefield_of(ui.ctx(), map, way) {
                let uv = deck::window(picture.size_vec2(), frame, 1.0 - 0.06 * lit, Vec2::ZERO);
                ui.painter().image(picture.id(), frame, uv, Color32::from_gray((255.0 * come) as u8));
            }
        });
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &spoken));
        let pressed = response.clicked();
        if replay {
            response.hover_tip(t("Watch this battle's replay")).disabled_tip(t("The game is running. Close it to launch again."));
        }
        pressed
    }

    /// What is chosen for the overview: the land the commander won on most, the medals they wear, and under it what is
    /// nearly earned.
    fn home(&mut self, ui: &mut Ui, profile: &Profile, career: &Career, stand: &Stand) -> Option<Asked> {
        let ground = self.home_ground(ui.ctx(), Some(career));
        self.plate.model = None;
        // (The one its picture is of; else, with no picture to be had of any, the one won on most.)
        let of = ground.as_ref().and_then(|ground| ground.of.clone())
            .or_else(|| super::roster::homeland(career).map(|map| (map.to_string(), career.map_wins.get(map).copied().unwrap_or_default())));
        let (asked, offset) = (Cell::new(None), self.capture_scroll);
        let this = RefCell::new(&mut *self);
        let land = |ui: &mut Ui, rect: Rect| this.borrow_mut().home_land(ui, rect, ground.as_ref(), of.as_ref().map(|(map, _)| map.as_str()));
        let words = |ui: &mut Ui| {
            let this = &mut *this.borrow_mut();
            if let Some((main, _)) = stand.among(ui) && this.edit_button(ui, main) {
                asked.set(Some(Asked::Edit));
            }
            let said = match &of {
                Some((_, 1)) => t("Won here once").to_string(),
                Some((_, wins)) => tf("Won here {n} times", &[("n", &grouped(*wins))]),
                None => t("The land you win on most will stand here.").to_string(),
            };
            ui.add(egui::Label::new(RichText::new(said).font(body(by(stand.screen.weight, 13.0, 14.6))).color(TEXT)).wrap());
            let shown = plate::showcase(profile, career);
            if !shown.is_empty() {
                let most = ta_config::profiles::MAX_SHOWCASE as f32;
                let side = ((ui.available_width() - 4.0 * (most - 1.0)) / most).min(62.0).floor();
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
                if let Some(index) = plate::worn(ui, &mut this.foundry, Id::new("overview_worn"), row, &shown) {
                    asked.set(Some(Asked::Achievement(index)));
                }
            }
        };
        stand.show(ui, Id::new("profile_home"), offset, land, words);
        let mut asked = asked.into_inner();
        if let Some((main, _)) = stand.hung && self.edit_button(ui, main) {
            asked = Some(Asked::Edit);
        }
        if let Some(notice) = &stand.notice {
            asked = asked.or(self.nearly(ui, career, notice));
        }
        asked
    }

    /// The land won on most in `rect`, on its screen's grid: a model of it that turns as the pointer goes over it, its
    /// name (`of`) at its foot. The world from orbit for whoever has won on none.
    fn home_land(&mut self, ui: &mut Ui, rect: Rect, ground: Option<&Ground>, of: Option<&str>) {
        let painter = ui.painter_at(rect);
        super::table::grid(&painter, rect);
        let stance = foundry::follows(ui, Id::new("overview_land"), rect, rect);
        match ground {
            Some(ground) if ground.of.is_some() => {
                let [w, h] = crate::stills::MODEL.map(|side| side as f32);
                let scale = (rect.width() / w).min(rect.height() / h);
                let at = Rect::from_center_size(rect.center() - vec2(0.0, (rect.height() - h * scale) * 0.2), vec2(w, h) * scale);
                self.plate.model = Some((vec2(stance.right, stance.down), crate::relief::pixels(at.size(), ui.ctx().pixels_per_point())));
                feathered(&painter, ground.picture.id(), at, by(screen::weight(ui.ctx()), 16.0, 26.0), ground.come);
            }
            Some(ground) => {
                let lean = vec2(-stance.right / 0.44, -stance.down / 0.30) * 0.6;
                painter.image(ground.picture.id(), rect, deck::window(ground.picture.size_vec2(), rect, 0.94, lean), Color32::from_gray((236.0 * ground.come) as u8));
            }
            None => {
                let rail = Rect::from_center_size(rect.center(), vec2((rect.width() * 0.4).clamp(40.0, 140.0), 8.0));
                ta_ui::progress::paint(ui, rail, None, true);
            }
        }
        let weight = screen::weight(ui.ctx());
        match of {
            Some(map) => land_name(ui, rect, weight, map, Id::new("overview_land_name")),
            None => { painter.add(metal::shade_inside(rect, 13.0 * weight, 0.75)); }
        }
    }

    /// EDIT PROFILE at `rect`: whether it was pressed.
    fn edit_button(&mut self, ui: &mut Ui, rect: Rect) -> bool {
        let blocked = self.profile_blocked();
        screen::placed(ui, Id::new("overview_edit"), rect, |ui| {
            let button = ui.add_enabled(blocked.is_none(), ActionButton::primary("EDIT PROFILE").great(false).size(rect.width(), rect.height()));
            match blocked { Some(why) => button.disabled_tip(why), None => button.hover_tip(t("Change your name, motto, allegiance or picture")) }.clicked()
        })
    }

    /// What is nearly earned, on the `notice`'s warm glass: its name on the wall over it, with the way to all there is
    /// left.
    pub(super) fn nearly(&mut self, ui: &mut Ui, career: &Career, notice: &Screen) -> Option<Asked> {
        let (weight, path) = (notice.weight, notice.path);
        let middle = path.min.y - steel::reach(weight) - by(weight, 4.5, 5.0);
        let caption = widgets::fitted_galley(ui, |size| RichText::new(t(NEARLY)).font(label(size)), by(weight, 11.0, 12.4), path.width() * 0.62, 0.8);
        let end = path.min.x + caption.size().x;
        lettered(ui, level_with(&caption, path.min.x, middle), caption, STEEL);
        let near = nearest(career, NEAREST);
        let mut asked = None;
        if let Some(left) = more_left(career, near.len()) && show_all(ui, Id::new("overview_all_medals"), path.x_range(), middle, end, NEARLY, left) {
            asked = Some(Asked::ToEarn);
        }
        let mut works = Works::new(ui.ctx(), weight);
        works.of(path.expand(steel::reach(weight))).glass(path, INSET);
        ui.painter().add(works.done());
        asked = asked.or(self.within_reach(ui, notice.view(), weight, &near, career));
        notice.steel(ui, |_| {});
        asked
    }

    /// [`Self::nearly`] among the rest of the record on its `screen`, in a page with no column for it.
    fn nearly_among(&mut self, ui: &mut Ui, career: &Career, screen: &Screen, across: f32) -> Option<Asked> {
        let (head, _) = ui.allocate_exact_size(vec2(across, library::HEADING), Sense::hover());
        let end = library::strip(ui, screen, head, NEARLY);
        let near = nearest(career, NEAREST);
        let mut asked = None;
        if let Some(left) = more_left(career, near.len()) && show_all(ui, Id::new("overview_all_medals"), egui::Rangef::new(head.min.x, head.max.x - screen.inset()), head.center().y, end, NEARLY, left) {
            asked = Some(Asked::ToEarn);
        }
        let row = by(screen.weight, REACH.0, REACH.1).round();
        let (area, _) = ui.allocate_exact_size(vec2(across, row * near.len().max(1) as f32), Sense::hover());
        asked = asked.or(self.within_reach(ui, area, screen.weight, &near, career));
        library::rack(ui, screen, area, 1);
        asked
    }

    /// The medals worn, in a page with no column for them.
    fn worn_among(&mut self, ui: &mut Ui, profile: &Profile, career: &Career, screen: &Screen, across: f32) -> Option<Asked> {
        let shown = plate::showcase(profile, career);
        if shown.is_empty() {
            return None;
        }
        let (head, _) = ui.allocate_exact_size(vec2(across, library::HEADING), Sense::hover());
        library::strip(ui, screen, head, n("MEDALS"));
        let inset = screen.inset();
        let (area, _) = ui.allocate_exact_size(vec2(across, 58.0 + 2.0 * inset), Sense::hover());
        let asked = plate::worn(ui, &mut self.foundry, Id::new("overview_worn"), area.shrink(inset), &shown).map(Asked::Achievement);
        library::rack(ui, screen, area, 1);
        asked
    }

    /// The achievements `near` to being earned in `rect`, a row each. The one asked for.
    fn within_reach(&mut self, ui: &mut Ui, rect: Rect, weight: f32, near: &[&'static Achievement], career: &Career) -> Option<Asked> {
        if near.is_empty() {
            let words = widgets::wrapped_galley(ui, RichText::new(t("Every achievement is earned.")).font(strong(15.0)), rect.width() - 32.0);
            lettered(ui, rect.center() - words.size() / 2.0, words, CREAM);
            return None;
        }
        let tall = rect.height() / near.len() as f32;
        let mut asked = None;
        for (k, a) in near.iter().enumerate() {
            let top = rect.min.y + k as f32 * tall;
            let row = Rect::from_x_y_ranges(rect.x_range(), top.round()..=(top + tall).round());
            if k > 0 { ui.painter().add(metal::seam(row.x_range(), row.min.y)); }
            if reach(ui, &mut self.foundry, row, weight, a, career).clicked() {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                asked = Some(Asked::Achievement(a.index()));
            }
        }
        asked
    }
}

/// What the achievements with the least missing go by.
const NEARLY: &str = n("NEARLY EARNED");

/// How many achievements are still to be earned, where that is more than the `shown` ones.
fn more_left(career: &Career, shown: usize) -> Option<usize> {
    Some(achievements::ALL.iter().filter(|a| !a.is_unlocked(career)).count()).filter(|left| *left > shown)
}

/// An achievement on its way, in a row at `rect`: its medal, cast as far as it has come; its name and how far it is, and
/// that as lights under them.
fn reach(ui: &mut Ui, foundry: &mut Foundry, rect: Rect, weight: f32, a: &'static Achievement, career: &Career) -> Response {
    let (name, asks) = achievement_words(a, false);
    let done = share(a, career);
    let response = ui.interact(rect, ui.id().with(("reach", a.id)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{name}: {asks} · {}", to_go(a, career))));
    widgets::reveal_focus(ui, &response);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hot = screen::heat(ui, &response);
    if hot > 0.01 { ui.painter().add(screen::wash(rect, 0.6 * hot)); }
    let inset = by(weight, 9.0, 14.0);
    let side = (rect.height() - by(weight, 8.0, 14.0)).min(by(weight, 34.0, 42.0)).round();
    let medal = Rect::from_center_size(pos2(rect.min.x + inset + side / 2.0, rect.center().y), Vec2::splat(side));
    plate::medal(ui, foundry, medal, Piece::Medal(a.index()), done, 1.0, &response);
    let (left, right) = (medal.max.x + by(weight, 9.0, 13.0), rect.max.x - inset);
    let figure = widgets::galley(ui, RichText::new(ta_ui::profiles::achievement_progress(a, a.progress(career))).font(value(by(weight, 12.0, 13.2))));
    let titled = |size: f32, room: f32, least: f32| widgets::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::upper(&name)).font(strong(size)), size, room.max(1.0), least);
    let mut title = titled(by(weight, 13.0, 14.5), right - left - figure.size().x - 12.0, 0.8);
    // (A long name goes right across, its figure down beside the lights.)
    let across = title.elided;
    if across { title = titled(by(weight, 12.5, 13.5), right - left, 0.62); }
    let high = by(weight, 8.0, 10.0);
    let (cap, foot) = metal::cap_band(&title);
    let tall = foot - cap;
    let apart = by(weight, 7.0, 9.0);
    let top = (rect.center().y - (tall + apart + high) / 2.0).round();
    let lights = Rect::from_min_max(pos2(left, top + tall + apart), pos2(if across { right - figure.size().x - 10.0 } else { right }, top + tall + apart + high));
    let beside = if across { lights.center().y } else { top + tall / 2.0 };
    ui.painter().galley_with_override_text_color(level_with(&figure, right - figure.size().x, beside), figure, TEXT);
    lettered(ui, screen::standing_on(&title, left, top + tall), title, CREAM.lerp_to_gamma(CREAM_BRIGHT, hot));
    let mut works = Works::new(ui.ctx(), 1.0);
    works.lights(lights, done, Lamp::Green, 0.0);
    ui.painter().add(works.done());
    widgets::focus_ring(ui, &response, rect.shrink(3.0));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip_ui(|ui| {
        ui.label(RichText::new(&name).font(strong(13.0)).color(badges::tier_color(a.tier)));
        ui.label(RichText::new(&asks).color(TEXT));
        ui.label(RichText::new(to_go(a, career)).color(STEEL));
    })
}

/// The name of the land pictured in `rect` at its foot, in worn metal over a shade, under an `id` of its own; and the shade
/// of the frame round the picture.
pub(super) fn land_name(ui: &Ui, rect: Rect, weight: f32, name: &str, id: Id) {
    let painter = ui.painter_at(rect);
    painter.add(metal::shade_inside(rect, 13.0 * weight, 0.75));
    let (inset, foot) = (by(weight, 10.0, 16.0), by(weight, 10.0, 15.0));
    let words = name.to_uppercase();
    let words = widgets::fitted_galley(ui, |size| RichText::new(&words).font(display(size)), screen::title_size(weight), (rect.width() - 2.0 * inset - 6.0).max(1.0), 0.55);
    painter.add(metal::vgrad(rect.with_min_y(rect.max.y - words.size().y - 2.0 * foot), Color32::TRANSPARENT, Color32::from_black_alpha(190)));
    let at = screen::standing_on(&words, rect.min.x + inset, rect.max.y - foot);
    let said = ui.interact(Rect::from_min_size(at, words.size()), id, Sense::hover());
    said.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name));
    metal::embossed(ui.painter(), at, words, TEXT_BRIGHT);
}

/// The whole `picture` at `rect`, coming up out of what is behind it over so many points at its head and its foot, `come` of
/// the way there (0 to 1).
fn feathered(painter: &egui::Painter, picture: egui::TextureId, rect: Rect, edge: f32, come: f32) {
    let edge = edge.min(rect.height() / 2.0);
    let mut mesh = egui::Mesh::with_texture(picture);
    for (y, shows) in [(rect.min.y, 0.0), (rect.min.y + edge, 1.0), (rect.max.y - edge, 1.0), (rect.max.y, 0.0)] {
        let colour = Color32::WHITE.gamma_multiply(shows * come);
        let v = (y - rect.min.y) / rect.height();
        for (x, u) in [(rect.min.x, 0.0), (rect.max.x, 1.0)] {
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: colour });
        }
    }
    for row in 0..3u32 {
        let at = row * 2;
        mesh.add_triangle(at, at + 1, at + 2);
        mesh.add_triangle(at + 1, at + 3, at + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The tables of a career on the `screen`, `across` it: two bays side by side where they have the room, each under its
/// heading; last where its XP came from.
fn tables(ui: &mut Ui, career: &Career, screen: &Screen, across: f32) {
    /// The least a table is wide beside another.
    const TABLE: f32 = 290.0;
    let two: &[&[Table]] = &[&[Table::Modes, Table::Best], &[Table::Favourites, Table::Factions], &[Table::Sources]];
    let one: &[&[Table]] = &[&[Table::Modes], &[Table::Best], &[Table::Favourites], &[Table::Factions], &[Table::Sources]];
    let (inset, air) = (screen.inset(), by(screen.weight, 8.0, 12.0));
    for row in if across >= 2.0 * TABLE { two } else { one } {
        if !row.iter().any(|table| table.holds(career)) { continue; }
        let (head, _) = ui.allocate_exact_size(vec2(across, library::HEADING), Sense::hover());
        let wide = across / row.len() as f32;
        let bay = |k: usize, top: f32, foot: f32| Rect::from_x_y_ranges((head.min.x + k as f32 * wide).round()..=(head.min.x + (k + 1) as f32 * wide).round(), top..=foot);
        let mut foot = head.max.y;
        for (k, table) in row.iter().enumerate() {
            library::strip(ui, screen, bay(k, head.min.y, head.max.y), table.heading());
            let place = bay(k, head.max.y + air, head.max.y + 4000.0);
            let mut own = ui.new_child(egui::UiBuilder::new().id_salt(("career_table", table)).max_rect(place.shrink2(vec2(inset, 0.0))).layout(egui::Layout::top_down(egui::Align::Min)));
            own.spacing_mut().item_spacing.y = 8.0;
            table.show(&mut own, career);
            foot = foot.max(own.min_rect().max.y + air);
        }
        let (under, _) = ui.allocate_exact_size(vec2(across, (foot - head.max.y).ceil()), Sense::hover());
        library::rack_under(ui, screen, head.min.y, under, row.len());
    }
    let margin = egui::Margin { left: inset as i8, right: (ui.available_width() - across + inset).max(0.0) as i8, top: air as i8, bottom: inset as i8 };
    egui::Frame::NONE.inner_margin(margin).show(ui, |ui| ta_ui::profiles::tables_note(ui));
}

/// The battlefield of `map` among the `stills`, once it is there, and how far it has come up out of the dark.
pub(crate) fn land_of<'a>(ctx: &Context, stills: &'a crate::stills::Stills, map: &str) -> Option<(&'a egui::TextureHandle, f32)> {
    stills.picture(map).map(|(picture, since)| (picture, super::posters::come(ctx, since)))
}

/// Where the last battles go, for whoever has fought none.
pub(super) fn none_yet(ui: &Ui, area: Rect, picture: Option<(&egui::TextureHandle, f32)>) {
    nothing_yet(ui, area, picture, t("No matches recorded yet."), t("Your battles will appear here as you play, including their results, statistics and earned XP."));
}

/// A part of the record that nothing is in yet: what will be, over a dark `picture`.
pub(super) fn nothing_yet(ui: &Ui, area: Rect, picture: Option<(&egui::TextureHandle, f32)>, title: &str, words: &str) {
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, INSET);
    if let Some((picture, come)) = picture {
        let uv = deck::window(picture.size_vec2(), area, 0.95, Vec2::ZERO);
        painter.image(picture.id(), area, uv, Color32::from_gray((96.0 * come) as u8));
    }
    painter.add(metal::shade_inside(area, 13.0, 0.75));
    let room = (area.width() - 48.0).min(460.0);
    let title = widgets::wrapped_galley(ui, RichText::new(title).font(strong(17.0)), room);
    let words = widgets::wrapped_galley(ui, RichText::new(words).font(body(13.0)), room);
    let mut at = pos2(area.min.x + 24.0, area.center().y - (title.size().y + 4.0 + words.size().y) / 2.0);
    metal::outlined(&painter, at, title.clone(), TEXT_BRIGHT);
    at.y += title.size().y + 4.0;
    metal::outlined(&painter, at, words, TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is within reach is what has the least left of it, one of a kind each; nothing earned, no secret.
    #[test]
    fn the_nearest_achievements_come_first() {
        let career = Career { kills: 9_000, wins: 9, matches_finished: 24, units_built: 60, played_seconds: 3_000, ..Career::default() };
        let near = nearest(&career, 6);
        assert_eq!(near.len(), 6);
        assert!(near.iter().all(|a| !a.is_unlocked(&career) && !a.hidden));
        let kinds: std::collections::BTreeSet<_> = near.iter().map(|a| a.badge).collect();
        assert_eq!(kinds.len(), near.len(), "one of a kind each");
        assert!(near.windows(2).all(|pair| share(pair[0], &career) >= share(pair[1], &career)));
        assert!(share(near[0], &career) > 0.5);
        // Whoever has done nothing yet is shown the easy ones.
        let first = nearest(&Career::default(), 3);
        assert!(first.len() == 3 && first.iter().all(|a| a.tier == achievements::Tier::Bronze));
        // And whoever is nearly through sees what is left.
        let mut all = Career::default();
        for a in achievements::ALL.iter().skip(1) {
            all.achievements.insert(a.id.into(), 1);
        }
        assert!(nearest(&all, 3).len() <= 1);
    }

    /// Whatever an achievement is called, its name stands whole on its row, in the column of the smallest window and of
    /// larger ones, and across a page with no column; and nothing there lies over anything else or runs out of it.
    #[test]
    fn a_plate_has_room_for_every_name() {
        crate::app::driven::in_languages("pages::service::tests::a_plate_has_room_for_every_name", &["en", "de", "es", "fr", "it", "pl", "pt-BR", "ru", "tr", "uk"], || {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let career = Career::default();
            let mut foundry = Foundry::default();
            for (size, weight) in [(vec2(294.0, 42.0), 0.62), (vec2(293.0, 47.0), 0.74), (vec2(349.0, 56.0), 1.0), (vec2(371.0, REACH.0), 0.62)] {
                let row = Rect::from_min_size(pos2(20.0, 20.0), size);
                for a in achievements::ALL.iter().filter(|a| !a.hidden) {
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| { reach(ui, &mut foundry, row, weight, a, &career); });
                    output.textures_delta.clear();
                    let mut words: Vec<(String, Rect, bool)> = Vec::new();
                    for clipped in &output.shapes {
                        crate::app::driven::each_word(&clipped.shape, &mut |text| {
                            let (said, at) = (text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()));
                            // (An outlined name is painted several times, a point apart.)
                            if !words.iter().any(|(other, ..)| *other == said) { words.push((said, at, text.galley.elided)); }
                        });
                    }
                    let name = ta_ui::i18n::upper(&achievement_words(a, false).0);
                    assert!(words.iter().any(|(said, _, cut)| *said == name && !cut), "{size:?}: {name} is cut: {words:?}");
                    for (k, (said, at, _)) in words.iter().enumerate() {
                        assert!(row.expand(1.0).contains_rect(*at), "{size:?}: {said} runs out of {name}'s row: {at:?}");
                        assert!(words[k + 1..].iter().all(|(_, other, _)| { let both = at.intersect(*other); both.width() < 1.0 || both.height() < 2.5 }), "{size:?}: over each other: {words:?}");
                    }
                }
            }
        });
    }

    /// The last battles stand side by side, the last of them first, each on its land in a bay as wide as the others', as
    /// many as there is room for: all of them within the page and clear of each other, no words over others.
    #[test]
    fn the_last_battles_have_their_places() {
        use crate::app::driven::{Driven, Spoken};
        use ta_config::profiles::{MatchContext, MatchCounters};
        for fought in [0, 1, 2, 5] {
            let (mut launcher, store, made) = Driven::new(&format!("latest_battles_{fought}"), &["First"], vec2(1120.0, 720.0));
            for k in 0..fought {
                store.award_match(&made[0].id, &format!("battle-{k}"), &MatchCounters { played_seconds: 900 + k, finished: true, won: k % 2 == 0, ..Default::default() },
                    &MatchContext { mode: MatchMode::Skirmish, map: format!("Field {k}"), ..Default::default() }).unwrap();
            }
            launcher.app.show("career");
            // (From left to right: they are spoken of in no order of the page's.)
            let bays = |launcher: &Driven| {
                let mut bays: Vec<Spoken> = launcher.spoken.iter().filter(|control| control.name.starts_with("DETAILS · Field")).cloned().collect();
                bays.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
                bays
            };
            launcher.until(|launcher| if fought == 0 { launcher.says("No matches recorded yet.") } else { !bays(launcher).is_empty() });
            for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1600.0, 900.0), vec2(700.0, 900.0)] {
                launcher.pixels = size;
                launcher.settle();
                let bays = bays(&launcher);
                assert_eq!(bays.len(), LATEST.min(fought as usize), "{size:?}");
                let page = crate::app::FramePlan::new(Rect::from_min_size(egui::Pos2::ZERO, size), crate::app::compact_layout(size)).page;
                for (k, bay) in bays.iter().enumerate() {
                    assert!(bay.name.contains(&format!("Field {}", fought as usize - 1 - k)), "{size:?}: the last first: {bays:?}");
                    assert!(page.contains_rect(bay.rect) && bay.rect.width() >= BAY - 1.0 && bay.rect.height() >= 70.0, "{size:?}: {:?} in {page:?}", bay.rect);
                    assert!((bay.rect.size() - bays[0].rect.size()).length() < 1.5 && bay.rect.top() == bays[0].rect.top(), "{size:?}: {bays:?}");
                }
                assert!(bays.windows(2).all(|two| two[1].rect.left() >= two[0].rect.right() - 0.5), "{size:?}: {bays:?}");
                assert!(launcher.collisions().is_empty(), "{size:?}: {:?}", launcher.collisions());
            }
            launcher.done();
        }
    }
}
