//! The battles of a career, the Profile page's BATTLES: each a row with the land it was fought on, what it was and when,
//! and how it came out; beside them the chosen one, its land large, what was destroyed, built and lost in it, the medals
//! earned in it, and its replay to watch where that is still there. Only the lands of the rows in sight are asked for,
//! and only those rows laid out, however long the list. In a page with no room beside the list a press on a row watches
//! its battle.

use std::cell::RefCell;

use egui::{Color32, Id, Rect, RichText, Sense, Ui, Vec2, vec2};
use ta_config::achievements::{self, Achievement};
use ta_config::profiles::{Career, MatchRecord};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, utc_date};
use ta_ui::tooltip::TooltipExt as _;

use super::deck::{self, Mode};
use super::plate::{self, Asked};
use super::service::{called, ended, field, kind, land_name, none_yet, when};
use crate::app::LauncherApp;
use crate::foundry;
use crate::library::screen::{self, Screen, Stand, by};
use crate::library::{self, Card, Column, Empty, Fact};
use crate::theme::*;
use crate::widgets::ActionButton;

/// How tall a row is in a small window and in a large one, and how wide its picture is by that.
const ROW: (f32, f32) = (52.0, 60.0);
const PICTURE: f32 = 1.75;
/// How wide a row has the XP a battle earned.
const XP: f32 = 96.0;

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
    /// The battle told of beside the list, by its record's name; and whether it is to be brought into sight.
    chosen: Option<String>,
    reach: bool,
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
    /// Has the battle of this name told of, in sight among all of them.
    pub(crate) fn choose(&mut self, id: &str) {
        *self = Self { chosen: Some(id.to_owned()), reach: true, ..Self::default() };
    }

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

/// The medals earned in the battle of `record`: on its map, while it was fought.
fn earned_in(record: &MatchRecord, career: &Career) -> Vec<&'static Achievement> {
    // (The record is written down a moment after the medal is.)
    const AFTER: u64 = 5;
    if record.started_at == 0 || record.updated_at < record.started_at { return Vec::new(); }
    let fought = record.started_at..=record.updated_at.saturating_add(AFTER);
    achievements::ALL.iter().filter(|a| {
        let unlock = career.unlocks.get(a.id);
        career.achievements.get(a.id).is_some_and(|at| fought.contains(at)) && unlock.is_some_and(|unlock| !unlock.earlier && unlock.map == record.context.map)
    }).collect()
}

impl LauncherApp {
    /// The battles of `data`, the `read`th reading of the record, on the `list`'s screen, its `tools` over it, the chosen one
    /// where that `stand`s. What was asked for.
    pub(crate) fn annals(&mut self, ui: &mut Ui, data: &CareerData, read: u64, list: &Screen, stand: Option<&Stand>, tools: Rect) -> Option<Asked> {
        if data.history.is_empty() {
            list.glass(ui);
            none_yet(ui, list.path, self.posters.picture(ui.ctx(), Mode::Skirmish));
            list.steel(ui, |_| {});
            if let Some(stand) = stand { stand.unlit(ui); }
            return None;
        }
        let shortcuts = self.search_shortcuts_allowed(ui);
        self.annals.look_through(data, read);
        let options: Vec<(Shown, &str, usize)> = Shown::ALL.into_iter().zip(self.annals.counts).map(|(shown, count)| (shown, t(shown.label()), count)).collect();
        screen::placed(ui, Id::new("battle_tools"), tools, |ui| {
            library::sift(ui, &mut self.annals.shown, &options, &mut self.annals.query, annals_search(), t("Search battles…"), shortcuts);
        });
        // (By what has just been typed or chosen, above.)
        self.annals.look_through(data, read);
        if self.annals.listed.is_empty() {
            if library::nothing_in(ui, list, Empty::Search, t("No battle matches your search."), true, |_| {}) {
                self.annals = Annals { chosen: self.annals.chosen.take(), ..Annals::default() };
            }
            if let Some(stand) = stand { stand.unlit(ui); }
            return None;
        }
        // (Out of its place while it is drawn: what is drawn of it asks the launcher for pictures.)
        let listed = std::mem::take(&mut self.annals.listed);
        let chosen = self.annals.chosen.as_ref().and_then(|id| listed.iter().position(|place| data.history[*place].id == *id)).unwrap_or(0);
        let asked = self.battle_rows(ui, &listed, chosen, data, list, stand.is_some());
        let place = listed[self.annals.chosen.as_ref().and_then(|id| listed.iter().position(|place| data.history[*place].id == *id)).unwrap_or(chosen)];
        self.annals.listed = listed;
        let Some(stand) = stand else { return asked };
        asked.or(self.told_battle(ui, &data.history[place], data, stand))
    }

    /// The battles `listed` (their places in the history), a row each, the `chosen` of them told of `beside` the list; with
    /// nothing beside it a press watches the battle.
    fn battle_rows(&mut self, ui: &mut Ui, listed: &[usize], chosen: usize, data: &CareerData, screen: &Screen, beside: bool) -> Option<Asked> {
        let high = by(screen.weight, ROW.0, ROW.1).round();
        let layout = library::bays(screen, &[listed.len()], |width| library::rows(width, high));
        let reveal = std::mem::take(&mut self.annals.reach).then_some(chosen).or(self.capture_scroll.map(|offset| ((offset / high) as usize).min(listed.len() - 1)));
        // (The page came up under the pointer: the second click of the double click that led here, on SHOW ALL or
        // on a number of the plate, is not for the battle that lies there now.)
        let early = library::clicked_early(ui.ctx(), ta_ui::fresh::just_up(ui.ctx(), Id::new("launcher_annals")));
        let ready = !self.game_running();
        let (mut asked, mut pressed) = (None, None);
        let seen = RefCell::new(Vec::new());
        let this = &*self;
        library::grid(ui, Id::new("battle_list"), screen, listed.len(), layout, reveal, |ui, k, rect| {
            let record = &data.history[listed[k]];
            seen.borrow_mut().push(listed[k]);
            let replay = data.replays.get(&record.id);
            let watches = !beside && replay.is_some();
            let told = Told::of(record, &data.campaigns);
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("battle", &record.id)));
            if watches && !ready { row.disable(); }
            let selected = beside && k == chosen;
            // (What fits of what it was and when, the fullest first.)
            let columns = [Column { text: &told.xp, width: XP }];
            let across = library::name_room(rect.width(), PICTURE * rect.height(), &columns);
            let details = told.details.iter().find(|words| row.painter().layout_no_wrap((*words).clone(), body(12.8), Color32::PLACEHOLDER).size().x <= across).or(told.details.last());
            let details = details.map_or("", String::as_str);
            let spoken = [Some(told.name.as_str()), Some(told.word), Some(details), Some(told.figures.as_str()), Some(told.xp.as_str())].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
            let spoken = if watches { format!("{} · {spoken}", t("WATCH")) } else { spoken };
            let lamps = [told.lamp];
            let card = Card { title: &told.name, detail: details, lamps: if record.counters.finished { &lamps } else { &[] }, selected, spoken: &spoken, ribbon: Some(told.word), ..Default::default() };
            let (map, way) = field(record);
            let response = library::picture_row_columns(&mut row, Id::new(("battle_row", &record.id)), rect, PICTURE, card, &columns, |ui, frame| {
                ui.painter().rect_filled(frame, 0.0, INSET);
                if let Some((picture, come)) = this.battlefield_of(ui.ctx(), map, way) {
                    ui.painter().image(picture.id(), frame, deck::window(picture.size_vec2(), frame, 0.94, Vec2::ZERO), Color32::from_gray((255.0 * come) as u8));
                }
            });
            if response.clicked() && !(watches && early) { pressed = Some(k); }
            if watches { response.hover_tip(t("Watch this battle's replay")).disabled_tip(t("The game is running. Close it to launch again.")) } else { response }
        });
        self.want_fields(ui.ctx(), seen.into_inner().into_iter().map(|place| &data.history[place]));
        if let Some(k) = pressed {
            let record = &data.history[listed[k]];
            if beside {
                self.annals.chosen = Some(record.id.clone());
            } else if let Some(path) = data.replays.get(&record.id) {
                ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
                asked = Some(Asked::Watch(path.clone()));
            }
        }
        asked
    }

    /// The chosen battle where it `stand`s: its land, what there is to say of it, its replay to watch.
    fn told_battle(&mut self, ui: &mut Ui, record: &MatchRecord, data: &CareerData, stand: &Stand) -> Option<Asked> {
        let told = Told::of(record, &data.campaigns);
        let (map, way) = field(record);
        self.want_fields(ui.ctx(), [record]);
        let weight = stand.screen.weight;
        let asked = RefCell::new(None);
        let this = RefCell::new(&mut *self);
        let land = |ui: &mut Ui, rect: Rect| {
            let this = this.borrow();
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, INSET);
            let stance = foundry::follows(ui, Id::new("battle_land"), rect, rect);
            if let Some((picture, come)) = this.battlefield_of(ui.ctx(), map, way) {
                let lean = vec2(-stance.right / 0.44, -stance.down / 0.30) * 0.7;
                painter.image(picture.id(), rect, deck::window(picture.size_vec2(), rect, 0.92, lean), Color32::from_gray((255.0 * come) as u8));
            }
            land_name(ui, rect, weight, &told.name, Id::new("battle_land_name"));
            library::ribbon(ui, rect, told.word);
        };
        let words = |ui: &mut Ui| {
            let mut this = this.borrow_mut();
            if let Some((main, _)) = stand.among(ui) && let Some(watch) = this.watch_button(ui, main, record, data) {
                *asked.borrow_mut() = Some(watch);
            }
            if !told.what.is_empty() {
                ui.add(egui::Label::new(RichText::new(&told.what).font(body(by(weight, 13.0, 14.6))).color(TEXT)).wrap());
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                library::facts(ui, &facts_of(record, &told, &data.career));
            });
            let medals = earned_in(record, &data.career);
            if !medals.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(t("Earned in this battle")).font(body(by(weight, 12.0, 13.0))).color(STEEL));
                let side = by(weight, 38.0, 48.0);
                let most = ((ui.available_width() / (side + 4.0)) as usize).max(1);
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
                if let Some(index) = plate::worn(ui, &mut this.foundry, Id::new("battle_medals"), row, &medals[..medals.len().min(most)]) {
                    *asked.borrow_mut() = Some(Asked::Achievement(index));
                }
            }
        };
        stand.show(ui, Id::new(("battle_told", &record.id)), None, land, words);
        let mut asked = asked.into_inner();
        if let Some((main, _)) = stand.hung {
            asked = asked.or(self.watch_button(ui, main, record, data));
        }
        asked
    }

    /// WATCH at `rect`: the replay of the battle, where there is one.
    fn watch_button(&mut self, ui: &mut Ui, rect: Rect, record: &MatchRecord, data: &CareerData) -> Option<Asked> {
        let replay = data.replays.get(&record.id);
        let why_not = if replay.is_none() { Some(t("There is no replay of this battle.")) } else { self.game_running().then(|| t("The game is running. Close it to launch again.")) };
        screen::placed(ui, Id::new("battle_watch"), rect, |ui| {
            let button = ui.add_enabled(why_not.is_none(), ActionButton::primary("WATCH").great(false).size(rect.width(), rect.height()));
            let button = match why_not { Some(why) => button.disabled_tip(why), None => button.hover_tip(t("Watch this battle's replay")) };
            if !button.clicked() { return None; }
            ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
            replay.map(|path| Asked::Watch(path.clone()))
        })
    }
}

/// What the record of a battle has in figures, those that say how it was fought measured by the best of the career.
fn facts_of<'a>(record: &MatchRecord, told: &Told, career: &Career) -> Vec<Fact<'a>> {
    let c = &record.counters;
    let best = |key: &str| career.feats.get(key).copied().unwrap_or(0).max(1) as f32;
    let measured = |caption: &'a str, count: u64, best: f32| Fact::new(caption, grouped(count)).scale(0.0, (count as f32 / best).min(1.0));
    let mut facts = vec![
        measured(n("KILLS"), c.kills, best("battle_kills").max(c.kills as f32)),
        measured(n("BUILT"), c.units_built, best("battle_built").max(c.units_built as f32)),
        measured(n("LOST"), c.losses, best("battle_built").max(c.losses as f32)),
    ];
    if c.units_captured > 0 { facts.push(Fact::new(n("CAPTURED"), grouped(c.units_captured))); }
    facts.push(Fact::new(n("DURATION"), crate::battles::length(c.played_seconds)));
    if let Some(day) = &told.day { facts.push(Fact::new(n("DATE"), day.clone())); }
    facts.push(Fact::new(n("XP"), told.xp.clone()));
    facts
}

/// What is said of a battle.
struct Told {
    name: String,
    word: &'static str,
    lamp: Color32,
    /// What it was and when, the fullest first: the first that fits is said.
    details: Vec<String>,
    /// What it was, without its length and its day.
    what: String,
    day: Option<String>,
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
            what: line(&[&kind, &side, &hard]),
            day,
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

    /// The medals told of with a battle are those earned while it was fought, on its map.
    #[test]
    fn a_battle_has_the_medals_earned_in_it() {
        let record = battle("a", MatchMode::Skirmish, "Highland Rift", true, true);
        let mut career = Career::default();
        for (id, at, map, earlier) in [("career_kills_1", 1_709_164_850, "Highland Rift", false), ("career_kills_100", 1_709_164_850, "Mossvale", false), ("battle_kills", 1_709_164_700, "Highland Rift", false), ("career_wins_1", 1_709_164_860, "Highland Rift", true)] {
            career.achievements.insert(id.into(), at);
            career.unlocks.insert(id.into(), ta_config::profiles::Unlock { map: map.into(), earlier, ..Default::default() });
        }
        assert_eq!(earned_in(&record, &career).iter().map(|a| a.id).collect::<Vec<_>>(), ["career_kills_1"]);
        // A record that does not know when it was fought has none.
        assert!(earned_in(&MatchRecord { started_at: 0, ..record }, &career).is_empty());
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
