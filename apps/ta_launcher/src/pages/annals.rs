//! The battles of a career, the Profile page's MATCH HISTORY: each a strip with the land it was fought on
//! coming up out of the dark at its left, how it came out, what it was and when, and what was destroyed, built
//! and lost in it. A battle whose replay is still there is watched with a press. Only the lands of the strips
//! in sight are asked for, and only the strips about them laid out, however long the list.

use egui::{Color32, FontId, Id, Rect, Response, RichText, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::profiles::MatchRecord;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, utc_date};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::deck::Mode;
use super::plate::Asked;
use super::posters::Framed;
use super::reels::{self, Glyph};
use super::service::{called, ended, field, kind, none_yet, when};
use crate::app::LauncherApp;
use crate::library;
use crate::theme::*;
use crate::widgets;

/// How tall a strip is, and the room between two.
const STRIP: f32 = 88.0;
const APART: f32 = 9.0;
/// How much of a strip its picture has, and at most how wide it is.
const PICTURE: f32 = 0.34;
const WIDEST: f32 = 420.0;
/// From how wide a strip its numbers stand in columns.
const COLUMNS: f32 = 740.0;
/// How many strips either side of those in sight are laid out with them: a career that has no more is there
/// whole for the keys and for a screen reader, and one of thousands costs no more than it.
const ABOUT: usize = 40;

/// Which battles are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    All,
    Won,
    Lost,
}

impl Shown {
    const ALL: [Shown; 3] = [Shown::All, Shown::Won, Shown::Lost];

    fn label(self) -> &'static str {
        match self {
            Shown::All => n("ALL"),
            Shown::Won => n("VICTORIES"),
            Shown::Lost => n("DEFEATS"),
        }
    }

    fn takes(self, record: &MatchRecord) -> bool {
        match self {
            Shown::All => true,
            Shown::Won => record.counters.won,
            Shown::Lost => record.counters.finished && !record.counters.won,
        }
    }
}

/// What the list keeps between frames.
#[derive(Default)]
pub(crate) struct Annals {
    shown: Shown,
    query: String,
    /// The battles listed, by their places in the history, and how many of each kind there are; as looked
    /// through for `by`.
    listed: Vec<usize>,
    counts: [usize; 3],
    by: Option<By>,
    /// The strip that has the keys: laid out wherever it is, for them to go on from.
    held: Option<usize>,
}

/// What the battles were looked through for: which reading of the record, which of them, the words, and the
/// interface's language, which they are said in.
#[derive(PartialEq)]
struct By {
    read: u64,
    shown: Shown,
    query: String,
    language: u32,
}

impl Annals {
    /// The battles listed: those chosen that have every word looked for in what is said of them.
    fn of(&self, history: &[MatchRecord], campaigns: &[CampaignSummary]) -> Vec<usize> {
        let words: Vec<String> = self.query.split_whitespace().map(str::to_lowercase).collect();
        history.iter().enumerate().filter(|(_, record)| self.shown.takes(record) && (words.is_empty() || {
            let said = format!("{} {} {} {}", called(record, campaigns), record.context.map, kind(record).unwrap_or(""), record.context.faction).to_lowercase();
            words.iter().all(|word| said.contains(word.as_str()))
        })).map(|(place, _)| place).collect()
    }

    /// The history looked through again, where it or what is asked of it is another (`read`: which reading of
    /// the record `data` is). A career may hold a hundred thousand battles.
    fn look_through(&mut self, data: &CareerData, read: u64) {
        let by = By { read, shown: self.shown, query: self.query.clone(), language: ta_ui::i18n::generation() };
        if self.by.as_ref() == Some(&by) { return; }
        self.counts = Shown::ALL.map(|shown| data.history.iter().filter(|record| shown.takes(record)).count());
        self.listed = self.of(&data.history, &data.campaigns);
        self.by = Some(by);
        self.held = None;
    }
}

pub(super) fn annals_search() -> Id {
    Id::new("launcher_battle_search")
}

/// How hard a battle was, as its record has it.
fn difficulty(record: &MatchRecord) -> Option<String> {
    let known = record.context.difficulty.as_str();
    (!known.is_empty()).then(|| match known.to_ascii_lowercase().as_str() {
        "easy" => t("Easy").to_string(),
        "normal" | "medium" => t("Normal").to_string(),
        "hard" => t("Hard").to_string(),
        _ => known.to_string(),
    })
}

impl LauncherApp {
    /// The battles of `data`, the `read`th reading of the record; `natural`: in a page that scrolls whole. What
    /// was asked for.
    pub(crate) fn annals(&mut self, ui: &mut Ui, data: &CareerData, read: u64, natural: bool) -> Option<Asked> {
        if data.history.is_empty() {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), if natural { 200.0 } else { ui.available_height().min(260.0) }), Sense::hover());
            none_yet(ui, area, self.posters.picture(ui.ctx(), Mode::Skirmish));
            return None;
        }
        let shortcuts = self.search_shortcuts_allowed(ui);
        self.annals.look_through(data, read);
        let counts = self.annals.counts;
        let labels: Vec<(Shown, String)> = Shown::ALL.into_iter().zip(counts).map(|(shown, count)| (shown, format!("{} {}", t(shown.label()), grouped(count as u64)))).collect();
        let options: Vec<(Shown, &str)> = labels.iter().map(|(shown, label)| (*shown, label.as_str())).collect();
        ui.horizontal(|ui| {
            let room = ui.available_width();
            let search = (room * 0.34).clamp(120.0, 360.0);
            ui.allocate_ui(vec2(room - search - ui.spacing().item_spacing.x, widgets::CONTROL_HEIGHT), |ui| widgets::segmented_raw_fill(ui, &mut self.annals.shown, &options));
            library::search(ui, &mut self.annals.query, annals_search(), t("Search battles…"), ui.available_width(), shortcuts);
        });
        ui.add_space(space::XS);
        // (By what has just been typed or chosen, above.)
        self.annals.look_through(data, read);
        if self.annals.listed.is_empty() {
            if library::no_results(ui, t("No battle matches your search."), true, |_| {}) {
                self.annals = Annals::default();
            }
            return None;
        }
        // (Out of its place while it is drawn: what is drawn of it asks the launcher for pictures.)
        let listed = std::mem::take(&mut self.annals.listed);
        let mut asked = None;
        if natural {
            asked = self.strips(ui, &listed, data);
        } else {
            let area = self.record_scroll(ui, "annals");
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| asked = self.strips(ui, &listed, data));
        }
        self.annals.listed = listed;
        asked
    }

    /// The strips of the battles `listed` (their places in the history), one under another.
    fn strips(&mut self, ui: &mut Ui, listed: &[usize], data: &CareerData) -> Option<Asked> {
        const PITCH: f32 = STRIP + APART;
        // (Room over the first for it to rise into.)
        const RISE: f32 = 5.0;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), RISE + listed.len() as f32 * PITCH - APART), Sense::hover());
        let sight = ui.clip_rect();
        let row = |y: f32| ((y - area.min.y - RISE) / PITCH).max(0.0) as usize;
        // (And the next one, that is about to come into sight.)
        let (first, last) = (row(sight.min.y).min(listed.len()), (row(sight.max.y) + 2).min(listed.len()));
        self.want_fields(ui.ctx(), listed[first.min(last)..last].iter().map(|place| &data.history[*place]));
        // (The page came up under the pointer: the second click of the double click that led here, on SHOW ALL or
        // on a number of the plate, is not for the battle that lies there now.)
        let early = library::clicked_early(ui.ctx(), ta_ui::fresh::just_up(ui.ctx(), Id::new("launcher_annals")));
        let ready = !self.game_running();
        let mut asked = None;
        let held = self.annals.held.take();
        for k in rows(first, last, listed.len(), held) {
            let record = &data.history[listed[k]];
            let rect = Rect::from_min_size(area.min + vec2(0.0, RISE + k as f32 * PITCH), vec2(area.width(), STRIP));
            let replay = data.replays.get(&record.id);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("battle", &record.id)));
            if !ready && replay.is_some() {
                child.disable();
            }
            let strip = self.strip_of(&mut child, rect, record, &data.campaigns, replay.is_some(), !data.replays.is_empty());
            if strip.has_focus() {
                self.annals.held = Some(k);
            }
            if strip.clicked() && !early && let Some(path) = replay {
                ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
                asked = Some(Asked::Watch(path.clone()));
            }
        }
        asked
    }

    /// One battle's strip at `rect`, with a `replay` or without (`replays`: some in the list have one).
    fn strip_of(&self, ui: &mut Ui, rect: Rect, record: &MatchRecord, campaigns: &[CampaignSummary], replay: bool, replays: bool) -> Response {
        // (Each takes the keyboard's focus, to be read and gone through; only a replay is there to press.)
        let response = ui.interact(rect, ui.id().with("strip"), if replay { Sense::click() } else { Sense::focusable_noninteractive() | Sense::hover() });
        let told = || Told::of(record, campaigns);
        response.widget_info(|| {
            let told = told();
            let said = [Some(told.name), Some(told.word.to_string()), told.details.into_iter().next(), Some(told.figures), Some(told.xp)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            if replay { WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{} · {said}", t("WATCH"))) } else { WidgetInfo::labeled(WidgetType::Label, true, said) }
        });
        widgets::reveal_focus(ui, &response);
        if ui.is_rect_visible(rect) {
            self.paint_strip(ui, rect, &response, record, &told(), replay, replays);
        }
        if replay {
            return response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Watch this battle's replay")).disabled_tip(t("The game is running. Close it to launch again."));
        }
        response
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_strip(&self, ui: &Ui, rect: Rect, response: &Response, record: &MatchRecord, told: &Told, replay: bool, replays: bool) {
        let painter = ui.painter();
        let framed = Framed::stand(ui, rect, response, false);
        let inside = framed.inside;
        painter.add(metal::plate(ui.ctx(), inside, PANEL.lerp_to_gamma(PANEL_HI, framed.hot * 0.7)));
        // The land, coming up out of the plate.
        let wide = (inside.width() * PICTURE).min(WIDEST).floor();
        let part = Rect::from_min_size(inside.min, vec2(wide, inside.height()));
        let (map, way) = field(record);
        if let Some((picture, come)) = self.battlefield_of(ui.ctx(), map, way) {
            framed.show_in(ui, response, picture, part, 0.36, framed.light(come, 0.90));
        }
        let hot = ui.ctx().animate_bool_with_time(response.id.with("says"), framed.on && replay, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 });
        reels::sign(ui, inside, hot, (told.word, Some(told.lamp)), t("WATCH"), Glyph::Watch);
        // From the right: whether there is a replay, what it earned, and what was done in it.
        let middle = inside.center().y;
        let mut right = inside.max.x - 14.0;
        if replay {
            Glyph::Watch.paint(painter, pos2(right - 8.0, middle), 0.9, CREAM.lerp_to_gamma(AMBER_BRIGHT, framed.hot));
        }
        right -= if replays { 32.0 } else { 4.0 };
        let (columns, letters) = (inside.width() >= COLUMNS, |words: &str, font: FontId| painter.layout_no_wrap(words.to_string(), font, Color32::PLACEHOLDER));
        let caption = |words: &str| widgets::galley(ui, RichText::new(words).font(strong(9.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)).color(STEEL));
        let xp = letters(&told.xp, strong(if columns { 17.0 } else { 14.5 }));
        painter.galley(pos2(right - xp.size().x, middle - xp.size().y / 2.0), xp.clone(), AMBER);
        right -= xp.size().x.max(if columns { 92.0 } else { 0.0 }) + 18.0;
        if columns {
            let c = &record.counters;
            for (value, words) in [(c.losses, t("LOST")), (c.units_built, t("BUILT")), (c.kills, t("KILLS"))] {
                let (value, words) = (letters(&grouped(value), strong(16.0)), caption(words));
                let wide = value.size().x.max(words.size().x).max(44.0);
                painter.add(metal::seam_down(right + 9.0, egui::Rangef::new(middle - 17.0, middle + 17.0)));
                painter.galley(pos2(right - value.size().x, middle - 17.0), value, TEXT_BRIGHT);
                painter.galley(pos2(right - words.size().x, middle + 6.0), words, STEEL);
                right -= wide + 20.0;
            }
            right += 4.0;
        }
        // Its name, what it was and when, between.
        let left = part.min.x + wide * 0.90;
        let room = right - left;
        let name = widgets::fitted_galley(ui, |size| RichText::new(&told.name).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.3)), 17.0, room, 0.78);
        let details = told.details.iter().map(|words| letters(words, body(12.5))).find(|words| words.size().x <= room);
        let figures = (!columns).then(|| letters(&told.figures, body(12.0))).filter(|words| words.size().x <= room);
        let tall = name.size().y + [&details, &figures].into_iter().flatten().map(|line| line.size().y + 2.0).sum::<f32>();
        let mut y = middle - tall / 2.0;
        metal::outlined(painter, pos2(left, y), name.clone(), CREAM.lerp_to_gamma(TEXT_BRIGHT, framed.hot));
        y += name.size().y + 2.0;
        for (line, colour) in [(details, TEXT), (figures, STEEL)] {
            if let Some(line) = line {
                painter.galley(pos2(left, y), line.clone(), colour);
                y += line.size().y + 2.0;
            }
        }
        framed.frame(ui, response, false);
        widgets::focus_ring(ui, response, framed.at);
    }
}

/// The strips laid out, of `count`, with those from `first` to `last` in sight: those about them, and the one that
/// has the keys (`held`) with its neighbours, wherever the wheel has left it; in their order, which the keys go by.
fn rows(first: usize, last: usize, count: usize, held: Option<usize>) -> impl Iterator<Item = usize> {
    let about = first.saturating_sub(ABOUT)..(last + ABOUT).min(count);
    let kept = held.map_or(0..0, |held| held.saturating_sub(1)..(held + 2).min(count));
    let (before, after) = (kept.start..kept.end.min(about.start), kept.start.max(about.end)..kept.end);
    before.chain(about).chain(after)
}

/// What is said of a battle.
struct Told {
    name: String,
    word: &'static str,
    lamp: Color32,
    /// What it was and when, the fullest first: the first that fits is said.
    details: Vec<String>,
    figures: String,
    xp: String,
}

impl Told {
    fn of(record: &MatchRecord, campaigns: &[CampaignSummary]) -> Told {
        let (word, lamp) = ended(record);
        let c = &record.counters;
        let (kind, length) = (kind(record).map(str::to_string), Some(crate::battles::length(c.played_seconds)));
        let side = Some(record.context.faction.clone()).filter(|side| !side.is_empty());
        // (The day it was; and, while one still thinks of it so, how long ago that is.)
        const RECENT: std::time::Duration = std::time::Duration::from_secs(10 * 86_400);
        let day = when(record).map(|at| utc_date(at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())).trim_end_matches(" UTC").to_string());
        let ago = when(record).filter(|at| at.elapsed().is_ok_and(|age| age < RECENT)).map(crate::battles::age).or_else(|| day.clone());
        let line = |parts: &[&Option<String>]| parts.iter().filter_map(|part| part.as_deref()).collect::<Vec<_>>().join(" · ");
        let hard = difficulty(record);
        let mut details = vec![line(&[&kind, &side, &hard, &length, &day]), line(&[&kind, &hard, &length, &day]), line(&[&kind, &length, &ago]), line(&[&length, &ago]), line(&[&length])];
        details.dedup();
        Told {
            name: called(record, campaigns),
            word,
            lamp,
            details,
            figures: tf("{kills} destroyed · {built} built · {captured} captured", &[("kills", &grouped(c.kills)), ("built", &grouped(c.units_built)), ("captured", &grouped(c.units_captured))]),
            xp: tf("+{xp} XP", &[("xp", &grouped(record.earned_xp))]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::profiles::{CampaignMission, MatchContext, MatchCounters, MatchMode};

    fn battle(id: &str, mode: MatchMode, map: &str, won: bool, finished: bool) -> MatchRecord {
        MatchRecord { id: id.into(), context: MatchContext { mode, map: map.into(), faction: "ARM".into(), ..Default::default() }, counters: MatchCounters { won, finished, played_seconds: 3_700, ..Default::default() }, earned_xp: 400, started_at: 1_709_164_800, updated_at: 1_709_164_900 }
    }

    /// The battles chosen and looked for are listed: by their battlefield, their mission's name, their kind.
    #[test]
    fn battles_are_found_by_what_is_said_of_them() {
        let mut mission = battle("c", MatchMode::Campaign, "AC04", false, true);
        mission.context.mission = Some(CampaignMission { campaign: "arm campaign".into(), index: 1 });
        let campaigns = [CampaignSummary { id: "ARM Campaign".into(), title: "The Arm".into(), missions: vec!["A Hero Returns".into(), "Enemy at the Gates".into()], ..Default::default() }];
        let history = [battle("a", MatchMode::Skirmish, "Highland Rift", true, true), battle("b", MatchMode::Multiplayer, "Mossvale", false, false), mission];
        let ids = |annals: &Annals| annals.of(&history, &campaigns).into_iter().map(|place| history[place].id.as_str()).collect::<Vec<_>>();
        let mut annals = Annals::default();
        assert_eq!(ids(&annals), ["a", "b", "c"]);
        annals.shown = Shown::Won;
        assert_eq!(ids(&annals), ["a"]);
        annals.shown = Shown::Lost;
        assert_eq!(ids(&annals), ["c"], "one left before its end was not lost");
        annals.shown = Shown::All;
        for (query, found) in [("gates enemy", "c"), ("ac04", "c"), ("rift skirm", "a"), ("multi", "b")] {
            annals.query = query.into();
            assert_eq!(ids(&annals), [found], "{query}");
        }
        annals.query = "nowhere".into();
        assert!(ids(&annals).is_empty());
    }

    /// Laid out are the strips in sight, those about them, and the one that has the keys with its neighbours: each
    /// once, in the list's order, which the keys go by.
    #[test]
    fn the_strips_about_those_in_sight_are_laid_out_and_the_one_with_the_keys() {
        let all = |first, last, count, held| rows(first, last, count, held).collect::<Vec<_>>();
        assert_eq!(all(0, 3, 3, None), [0, 1, 2]);
        assert_eq!(all(0, 3, 3, Some(2)), [0, 1, 2]);
        assert_eq!(all(0, 9, 500, None).last(), Some(&(9 + ABOUT - 1)));
        for held in [None, Some(0), Some(1), Some(58), Some(59), Some(60), Some(61), Some(105), Some(149), Some(150), Some(151), Some(499)] {
            let laid = all(100, 110, 500, held);
            assert!(laid.windows(2).all(|two| two[0] < two[1]), "{held:?}: {laid:?}");
            assert!((100 - ABOUT..110 + ABOUT).all(|k| laid.contains(&k)), "{held:?}");
            assert!(held.is_none_or(|held| (held.saturating_sub(1)..(held + 2).min(500)).all(|k| laid.contains(&k))), "{held:?}: {laid:?}");
            assert!(laid.len() <= 10 + 2 * ABOUT + 3);
        }
    }

    /// What is said of a battle whose record knows little is what it knows.
    #[test]
    fn an_old_record_is_told_as_far_as_it_goes() {
        let mut old = battle("a", MatchMode::Unknown, "", false, false);
        (old.started_at, old.updated_at) = (0, 0);
        let told = Told::of(&old, &[]);
        assert_eq!((told.name.as_str(), told.word), ("Legacy match", "UNFINISHED"));
        assert_eq!(told.details.first().map(String::as_str), Some("ARM · 1:01:40"));
        let new = Told::of(&battle("b", MatchMode::Skirmish, "Mossvale", true, true), &[]);
        assert_eq!(new.name, "Mossvale");
        assert_eq!(new.details[0], "Skirmish · ARM · 1:01:40 · 2024-02-29");
        assert!(new.details.iter().zip(new.details.iter().skip(1)).all(|(a, b)| a.len() >= b.len()));
    }
}
