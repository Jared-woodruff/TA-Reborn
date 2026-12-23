//! The service record under the commander's plate: their last battles, each on the land it was fought on, and
//! what is within reach, the achievements with the least missing. The tables of the whole career follow
//! (`ta_ui::profiles::overview_tables`). And what the match history shares with it: how a battle of the record
//! is told of.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::{Align, Color32, Context, CornerRadius, Layout, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement};
use ta_config::profiles::{Career, MatchMode, MatchRecord};
use ta_ui::badges;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, achievement_words, duration, mode_label};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::deck::Mode;
use super::land::Stage;
use super::plate::{self, Asked};
use super::posters::{GAP, Framed};
use super::reels::{self, Glyph};
use crate::app::LauncherApp;
use crate::foundry::{Foundry, Piece};
use crate::theme::*;
use crate::widgets;

/// How tall the pictures and the achievements beside them stand.
const BAND: (f32, f32) = (162.0, 250.0);
/// The least width for the two side by side, and how much of it the pictures have.
const BESIDE: f32 = 720.0;
const PICTURES: f32 = 0.62;
/// How many battles are shown, and how many achievements.
const LATEST: usize = 3;
const NEAREST: usize = 3;
/// How tall an achievement within reach is at least: where three would be lower there are two.
const REACH: f32 = 56.0;

// ---- A battle of the record --------------------------------------------------------------------

/// How a battle came out, in a word, and the colour of its lamp.
pub(super) fn ended(record: &MatchRecord) -> (&'static str, Color32) {
    match (record.counters.won, record.counters.finished) {
        (true, _) => (t("VICTORY"), AMBER),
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

/// How tall a band standing here is: down to `foot` where that is far enough, and near enough.
fn band(ui: &Ui, foot: f32) -> f32 {
    // (Clear of where the page's scroll fades out.)
    (foot - ui.cursor().min.y - 14.0).clamp(BAND.0, BAND.1).floor()
}

/// The rects of up to three pictures in `size`: the first the largest, the others one over the other beside
/// it; under it where the room is narrow.
fn placed(size: Vec2, count: usize) -> Vec<Rect> {
    let whole = Rect::from_min_size(Pos2::ZERO, size);
    if count < 2 {
        return vec![whole; count];
    }
    if size.x < 340.0 {
        let (tall, half) = (((size.y - GAP) * 0.58).round(), ((size.x - GAP) / 2.0).floor());
        let mut rects = vec![Rect::from_min_size(Pos2::ZERO, vec2(size.x, tall))];
        let (y, high) = (tall + GAP, size.y - tall - GAP);
        rects.extend(if count == 2 { vec![Rect::from_min_size(pos2(0.0, y), vec2(size.x, high))] } else { vec![Rect::from_min_size(pos2(0.0, y), vec2(half, high)), Rect::from_min_size(pos2(half + GAP, y), vec2(half, high))] });
        return rects;
    }
    let wide = ((size.x - GAP) * if count == 2 { 0.5 } else { 0.58 }).round();
    let side = Rect::from_min_max(pos2(wide + GAP, 0.0), size.to_pos2());
    let mut rects = vec![Rect::from_min_size(Pos2::ZERO, vec2(wide, size.y))];
    if count == 2 {
        rects.push(side);
    } else {
        let half = ((size.y - GAP) / 2.0).floor();
        rects.push(Rect::from_min_size(side.min, vec2(side.width(), half)));
        rects.push(Rect::from_min_max(pos2(side.min.x, side.max.y - half), side.max));
    }
    rects
}

/// A part's heading, with a way to all of it at its right. Whether that was taken.
fn heading(ui: &mut Ui, title: &str, all: Option<usize>) -> bool {
    let mut taken = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| widgets::card_title(ui, title));
        if let Some(count) = all {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let words = tf("SHOW ALL {n}", &[("n", &grouped(count as u64))]);
                let link = ui.link(RichText::new(words).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)));
                link.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, format!("{} · {}", t(title), tf("SHOW ALL {n}", &[("n", &count)]))));
                if link.clicked() {
                    ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                    taken = true;
                }
            });
        }
    });
    taken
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

    /// The record under the plate, `room` left of the page's height for what is in sight at first. What was
    /// asked for in it.
    pub(crate) fn overview(&mut self, ui: &mut Ui, data: &CareerData, room: f32) -> Option<Asked> {
        self.want_fields(ui.ctx(), data.history.iter().take(LATEST));
        let mut asked = None;
        let width = ui.available_width();
        let foot = ui.cursor().min.y + room;
        if width >= BESIDE {
            let wide = ((width - widgets::COLUMN_GAP) * PICTURES).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = widgets::COLUMN_GAP;
                ui.vertical(|ui| {
                    ui.set_width(wide);
                    asked = asked.take().or(self.latest(ui, data, foot));
                });
                ui.vertical(|ui| {
                    ui.set_width(width - wide - widgets::COLUMN_GAP);
                    asked = asked.take().or(self.within_reach(ui, &data.career, foot));
                });
            });
        } else {
            asked = asked.or(self.latest(ui, data, foot));
            ui.add_space(space::M);
            asked = asked.or(self.within_reach(ui, &data.career, f32::NEG_INFINITY));
        }
        ui.add_space(space::L);
        ta_ui::profiles::overview_tables(ui, &data.career);
        asked
    }

    /// The last battles, each on its land, down to the page's `foot` as it first stands; a press watches it
    /// again, or tells the rest of it.
    fn latest(&mut self, ui: &mut Ui, data: &CareerData, foot: f32) -> Option<Asked> {
        let shown = data.history.len().min(LATEST);
        let mut asked = None;
        if heading(ui, n("LATEST BATTLES"), (data.history.len() > shown).then_some(data.history.len())) {
            asked = Some(Asked::Battles);
        }
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), band(ui, foot)), Sense::hover());
        if shown == 0 {
            none_yet(ui, area, self.posters.picture(ui.ctx(), Mode::Skirmish));
            return asked;
        }
        let ready = !self.game_running();
        for ((k, record), at) in data.history.iter().take(shown).enumerate().zip(placed(area.size(), shown)) {
            let replay = data.replays.get(&record.id);
            let at = Rect::from_min_size(area.min + at.min.to_vec2(), at.size());
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(("latest", k)));
            if !ready && replay.is_some() {
                child.disable();
            }
            if self.battle_of(&mut child, at, record, &data.campaigns, replay.is_some()) {
                asked = Some(replay.map_or(Asked::Battles, |path| Asked::Watch(path.clone())));
            }
        }
        asked
    }

    /// One battle's picture at `rect`: whether it was pressed.
    fn battle_of(&self, ui: &mut Ui, rect: Rect, record: &MatchRecord, campaigns: &[CampaignSummary], replay: bool) -> bool {
        let (word, lamp) = ended(record);
        let name = called(record, campaigns);
        let lasted = [Some(crate::battles::length(record.counters.played_seconds)), when(record).map(crate::battles::age)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let details = [kind(record).map(|kind| format!("{kind} · {lasted}")), Some(lasted)].into_iter().flatten().collect::<Vec<_>>();
        let (does, glyph) = if replay { (t("WATCH"), Glyph::Watch) } else { (t("DETAILS"), Glyph::Look) };
        let xp = tf("+{xp} XP", &[("xp", &grouped(record.earned_xp))]);
        let response = ui.interact(rect, ui.id().with("picture"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{does} · {name} · {} · {word} · {xp}", details[0])));
        widgets::reveal_focus(ui, &response);
        let pressed = response.clicked();
        if pressed {
            ta_ui::sound::play(ui.ctx(), if replay { Mode::Skirmish.sound() } else { ta_ui::sound::UiSound::Tab });
        }
        if ui.is_rect_visible(rect) {
            let framed = Framed::stand(ui, rect, &response, false);
            let (map, way) = field(record);
            if let Some((picture, come)) = self.battlefield_of(ui.ctx(), map, way) {
                framed.show(ui, &response, picture, come, 0.86);
            }
            let hot = ui.ctx().animate_bool_with_time(response.id.with("says"), framed.on, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 });
            reels::foot(ui, framed.inside, framed.hot, &name, &details, None);
            reels::sign(ui, framed.inside, hot, (word, Some(lamp)), does, glyph);
            worth(ui, framed.inside, word, &xp);
            framed.frame(ui, &response, false);
            widgets::focus_ring(ui, &response, framed.at);
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if replay {
            response.hover_tip(t("Watch this battle's replay")).disabled_tip(t("The game is running. Close it to launch again."));
        }
        pressed
    }

    /// The achievements with the least missing, down to the page's `foot` as it first stands: each its medal in
    /// the ring of how far it has come, its name and what is left of it.
    fn within_reach(&mut self, ui: &mut Ui, career: &Career, foot: f32) -> Option<Asked> {
        let near = nearest(career, NEAREST);
        let left = achievements::ALL.iter().filter(|a| !a.is_unlocked(career)).count();
        let mut asked = None;
        // (More than there may be room for, on a low page.)
        if heading(ui, n("NEARLY EARNED"), (left > near.len().min(2)).then_some(left)) {
            asked = Some(Asked::Achievements);
        }
        let tall = band(ui, foot);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        if near.is_empty() {
            let words = widgets::wrapped_galley(ui, RichText::new(t("Every achievement is earned.")).font(strong(15.0)).color(AMBER), area.width() - 32.0);
            ui.painter().add(metal::riveted_plate(ui.ctx(), area, PANEL, 0.0));
            ui.painter().galley(area.center() - words.size() / 2.0, words, AMBER);
            return asked;
        }
        let high = |count: usize, apart: f32| ((tall - apart * (count - 1) as f32) / count as f32).floor();
        // (Two in line with the two battles beside them.)
        let (count, apart) = if high(NEAREST, 8.0) >= REACH { (NEAREST, 8.0) } else { (2, GAP) };
        let row = high(count, apart);
        for (k, a) in near.iter().take(count).enumerate() {
            let rect = Rect::from_min_size(area.min + vec2(0.0, k as f32 * (row + apart)), vec2(area.width(), row));
            if reach(ui, &mut self.foundry, rect, a, career).clicked() {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                asked = Some(Asked::Achievement(a.index()));
            }
        }
        asked
    }
}

/// What a battle earned, on a plate of its own in the picture's corner across from `word`, where there is
/// room for both.
fn worth(ui: &Ui, inside: Rect, word: &str, xp: &str) {
    let letters = |words: &str, size: f32| widgets::galley(ui, RichText::new(words).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)).color(AMBER));
    let (words, across) = (letters(xp, 12.0), letters(word, 10.5));
    let plate = Rect::from_min_size(pos2(inside.max.x - 8.0 - words.size().x - 14.0, inside.min.y + 8.0), vec2(words.size().x + 14.0, 20.0));
    if plate.min.x < inside.min.x + across.size().x + 52.0 {
        return;
    }
    ui.painter().rect_filled(plate, CornerRadius::same(2), Color32::from_black_alpha(176));
    ui.painter().galley(plate.center() - words.size() / 2.0, words, AMBER);
}

/// An achievement on its way, on a plate of its own at `rect`.
fn reach(ui: &mut Ui, foundry: &mut Foundry, rect: Rect, a: &'static Achievement, career: &Career) -> Response {
    let (name, asks) = achievement_words(a, false);
    let missing = to_go(a, career);
    let response = ui.interact(rect, ui.id().with(("reach", a.id)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{name}: {asks} · {missing}")));
    widgets::reveal_focus(ui, &response);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let on = response.hovered() || response.has_focus();
    let hot = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("lit"), on, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 }));
    let painter = ui.painter().clone();
    painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL.lerp_to_gamma(PANEL_HI, hot), hot));
    // The medal, cast as far as it has come.
    let round = (rect.height() - 4.0).min(66.0);
    let middle = pos2(rect.min.x + 14.0 + round / 2.0, rect.center().y);
    plate::medal(ui, foundry, Rect::from_center_size(middle, Vec2::splat(round)), Piece::Medal(a.index()), share(a, career), 1.0, &response);
    // What is left of it, and what it is worth, at the right; its name and what it asks between. (A name with no
    // room there goes across, over them, the longest on two lines: what it is worth is left out then where the
    // plate is low.)
    let left = middle.x + round / 2.0 + 12.0;
    let right = rect.max.x - 16.0;
    let missing = widgets::galley(ui, RichText::new(&missing).font(strong(13.5)).color(AMBER));
    let worth = widgets::galley(ui, RichText::new(tf("+{xp} XP", &[("xp", &grouped(a.tier.reward()))])).font(body(12.0)).color(STEEL));
    let titled = |room: f32| widgets::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), 14.5, room, 0.82);
    let mut title = titled(right - left - missing.size().x.max(worth.size().x) - 12.0);
    let across = title.elided;
    if across { title = titled(right - left); }
    if title.elided { title = widgets::wrapped_galley(ui, RichText::new(&name).font(strong(12.0)), right - left); }
    // (The height there is for the rest: a second line of the name takes of it.)
    let high = rect.height() - if title.rows.len() > 1 { title.size().y / 2.0 } else { 0.0 };
    let worth = (!across || high >= 66.0).then_some(worth);
    let figures = vec2(missing.size().x.max(worth.as_ref().map_or(0.0, |worth| worth.size().x)), missing.size().y + worth.as_ref().map_or(0.0, |worth| 1.0 + worth.size().y));
    let room = right - left - figures.x - 12.0;
    let set = |size: f32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(asks.clone(), body(size), STEEL, room.max(1.0));
        job.wrap.max_rows = rows;
        painter.layout_job(job)
    };
    // (Its second line where there is the height for it; and before it is cut a little smaller, on a third.)
    let rows = if high >= 62.0 { 2 } else { 1 };
    let mut asks = set(12.0, rows);
    if asks.elided { asks = set(11.0, if high >= 72.0 { 3 } else { rows }); }
    let under = if across { asks.size().y.max(figures.y) } else { asks.size().y };
    let top = rect.center().y - (title.size().y + 1.0 + under) / 2.0;
    let line = top + title.size().y + 1.0;
    metal::outlined(&painter, pos2(left, top), title, CREAM.lerp_to_gamma(TEXT_BRIGHT, hot));
    painter.galley(pos2(left, line), asks, STEEL);
    let top = if across { line + (under - figures.y) / 2.0 } else { rect.center().y - figures.y / 2.0 };
    if let Some(worth) = worth { painter.galley(pos2(right - worth.size().x, top + missing.size().y + 1.0), worth, STEEL); }
    painter.galley(pos2(right - missing.size().x, top), missing, AMBER);
    widgets::focus_ring(ui, &response, rect);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip_ui(|ui| {
        let (name, asks) = achievement_words(a, false);
        ui.label(RichText::new(name).font(strong(13.0)).color(badges::tier_color(a.tier)));
        ui.label(RichText::new(asks).color(TEXT));
        ui.label(RichText::new(ta_ui::profiles::achievement_progress(a, a.progress(career))).color(STEEL));
    })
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
    painter.rect_filled(area, CornerRadius::same(2), INSET);
    if let Some((picture, come)) = picture {
        let uv = super::deck::window(picture.size_vec2(), area, 0.95, Vec2::ZERO);
        painter.image(picture.id(), area.shrink(3.0), uv, Color32::from_gray((96.0 * come) as u8));
    }
    painter.add(metal::bezel(area.shrink(3.0), 2.0, false));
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

    /// Whatever an achievement is called, its name stands whole on its plate, on the narrowest there is too, and
    /// nothing there lies over anything else or runs out of it.
    #[test]
    fn a_plate_has_room_for_every_name() {
        crate::app::driven::in_languages("pages::service::tests::a_plate_has_room_for_every_name", &["en", "de", "es", "fr", "it", "pl", "pt-BR", "ru", "tr", "uk"], || {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let career = Career::default();
            let mut foundry = Foundry::default();
            let least = BESIDE - ((BESIDE - widgets::COLUMN_GAP) * PICTURES).floor() - widgets::COLUMN_GAP;
            for size in [vec2(least, REACH), vec2(least, 77.0), vec2(330.0, 62.0), vec2(420.0, 77.0)] {
                let plate = Rect::from_min_size(pos2(20.0, 20.0), size);
                for a in achievements::ALL.iter().filter(|a| !a.hidden) {
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| { reach(ui, &mut foundry, plate, a, &career); });
                    output.textures_delta.clear();
                    let mut words: Vec<(String, Rect, bool)> = Vec::new();
                    for clipped in &output.shapes {
                        crate::app::driven::each_word(&clipped.shape, &mut |text| {
                            let (said, at) = (text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()));
                            // (An outlined name is painted several times, a point apart.)
                            if !words.iter().any(|(other, ..)| *other == said) { words.push((said, at, text.galley.elided)); }
                        });
                    }
                    let (name, _) = achievement_words(a, false);
                    assert!(words.iter().any(|(said, _, cut)| *said == name && !cut), "{size:?}: {name} is cut: {words:?}");
                    for (k, (said, at, _)) in words.iter().enumerate() {
                        assert!(plate.expand(1.0).contains_rect(*at), "{size:?}: {said} runs out of {name}'s plate: {at:?}");
                        assert!(words[k + 1..].iter().all(|(_, other, _)| { let both = at.intersect(*other); both.width() < 1.0 || both.height() < 2.5 }), "{size:?}: over each other: {words:?}");
                    }
                }
            }
        });
    }

    /// The pictures keep to their room, clear of each other, the last battle's the largest.
    #[test]
    fn the_pictures_have_their_places() {
        for size in [vec2(520.0, 190.0), vec2(830.0, 250.0), vec2(300.0, 230.0)] {
            for count in 0..=3 {
                let rects = placed(size, count);
                assert_eq!(rects.len(), count);
                let whole = Rect::from_min_size(Pos2::ZERO, size).expand(0.5);
                assert!(rects.iter().all(|rect| whole.contains_rect(*rect) && rect.width() >= 100.0 && rect.height() >= 70.0), "{size:?} {rects:?}");
                for (k, a) in rects.iter().enumerate() {
                    assert!(rects[k + 1..].iter().all(|b| !a.expand(GAP / 2.0 - 0.6).intersects(b.expand(GAP / 2.0 - 0.6))), "{size:?} {rects:?}");
                    assert!(k == 0 || a.area() <= rects[0].area() + 1.0);
                }
            }
        }
    }
}
