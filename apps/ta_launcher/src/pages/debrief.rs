//! What the Play page tells as the player comes back from the game: the last battle fought to its end in it, as
//! the commander's service record keeps it (won or lost, where, how long, what it came to and earned),
//! how many there were, and the battle's replay to watch. What a battle fought to its end leaves among
//! the saved games is nothing to go on with, either: CONTINUE passes over it.
//!
//! The record is read on a thread of its own: at the start, and as each run of the game ends.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::{Color32, RichText, Sense, Ui, pos2, vec2};
use ta_config::profiles::{MatchMode, MatchRecord, ProfileStore};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::motion;
use ta_ui::theme::*;
use ta_ui::tooltip::TooltipExt as _;

use crate::app::LauncherApp;
use crate::battles::{self, Record};
use crate::widgets;

/// How long after it is told its numbers begin to count up, and how long they take (seconds).
const COUNT_FROM: f32 = 0.25;
const COUNTS: f32 = 1.1;

/// The last run of the game, by its battles.
#[derive(Clone, Debug)]
pub(crate) struct Debrief {
    /// The last battle fought to its end.
    pub battle: MatchRecord,
    /// Its replay, while that is in the commander's folder.
    pub replay: Option<Record>,
    /// How many battles were fought to their end, how many of them won, and what they all earned.
    fought: usize,
    won: usize,
    xp: u64,
}

impl Debrief {
    /// The battles of a `history` (newest first) fought to their end since then; none: nothing to tell.
    fn of(history: &[MatchRecord], since: SystemTime) -> Option<Debrief> {
        // (The service record counts whole seconds.)
        let since = since.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let fought: Vec<&MatchRecord> = history.iter().filter(|battle| battle.counters.finished && battle.updated_at >= since).collect();
        Some(Debrief {
            battle: (*fought.first()?).clone(),
            replay: None,
            fought: fought.len(),
            won: fought.iter().filter(|battle| battle.counters.won).count(),
            xp: fought.iter().map(|battle| battle.earned_xp).sum(),
        })
    }

    /// What the whole run of the game came to, where more than one battle was fought in it.
    pub fn run_words(&self) -> Option<String> {
        (self.fought > 1).then(|| tf("{n} battles this time · {won} won · +{xp} XP in all", &[("n", &self.fought), ("won", &self.won), ("xp", &grouped(self.xp))]))
    }

    /// When the battle ended.
    pub fn ended(&self) -> SystemTime {
        UNIX_EPOCH.checked_add(Duration::from_secs(self.battle.updated_at)).unwrap_or(UNIX_EPOCH)
    }

    /// How it came out, in a word, and the colour of that.
    pub fn outcome(&self) -> (&'static str, Color32) {
        match (self.battle.context.mode, self.battle.counters.won) {
            (MatchMode::Tutorial, true) => (t("LESSON COMPLETE"), LIVE),
            (_, true) => (t("VICTORY"), LIVE),
            (_, false) => (t("DEFEAT"), RED),
        }
    }

    /// What battle it was: "SKIRMISH · COAST TO COAST · 24:14"; a mission by its name, as its replay is
    /// titled, or by its place in the campaign (its map's name is a file's: AC01).
    pub fn heading(&self) -> String {
        let context = &self.battle.context;
        let place = match (&context.mission, &self.replay) {
            (None, _) => context.map.clone(),
            (Some(_), Some(replay)) if !replay.title.is_empty() => replay.title.clone(),
            (Some(mission), _) => tf("Mission {n}", &[("n", &(mission.index + 1))]),
        };
        [t(ta_ui::profiles::mode_label(context.mode)), place.as_str()].into_iter().filter(|part| !part.is_empty()).map(|part| ta_ui::i18n::upper(part).to_string())
            .chain([battles::length(self.battle.counters.played_seconds)]).collect::<Vec<_>>().join(" · ")
    }

    /// Whether `next` is the very mission that was fought, and lost.
    pub fn lost_mission(&self, next: &battles::NextMission) -> bool {
        !self.battle.counters.won && self.battle.context.mission.as_ref().is_some_and(|fought| fought.index as usize == next.index && fought.campaign.eq_ignore_ascii_case(&next.campaign))
    }
}

/// What the service record knows of the battle a saved game or a replay is of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fought {
    /// The battle: all that is left of it names the same one.
    pub battle: String,
    /// Its map, by its file's name, and what kind of battle it was; none of one the record has not.
    pub map: Option<String>,
    pub mode: Option<MatchMode>,
    /// Whether it was won, once it was fought to its end.
    pub won: Option<bool>,
}

/// How many of a commander's newest saved games, and of their newest replays, their battles are looked up
/// for: more than the page shows.
const LOOKED_UP: usize = 32;

/// The battles that the newest of what is in a commander's `folder` is of.
fn fought(history: &[MatchRecord], folder: &Path) -> BTreeMap<PathBuf, Fought> {
    let known: BTreeMap<&str, &MatchRecord> = history.iter().map(|battle| (battle.id.as_str(), battle)).collect();
    [("saves", "tasav"), ("replays", "tarep")].into_iter()
        .flat_map(|(kind, extension)| battles::newest_first(&folder.join(kind), &[extension]).into_iter().take(LOOKED_UP))
        .filter_map(|path| {
            let battle = ta_ui::profiles::match_of(&path)?;
            let record = known.get(battle.as_str());
            Some((path, Fought {
                map: record.map(|record| record.context.map.clone()).filter(|map| !map.is_empty()),
                mode: record.map(|record| record.context.mode),
                won: record.filter(|record| record.counters.finished).map(|record| record.counters.won),
                battle,
            }))
        })
        .collect()
}

/// What the service record says, read for the page.
#[derive(Default)]
struct Read {
    debrief: Option<Debrief>,
    over: BTreeSet<PathBuf>,
    fought: BTreeMap<PathBuf, Fought>,
}

impl Read {
    fn of(store: &ProfileStore, id: &str, since: Option<SystemTime>) -> Read {
        let (history, folder) = match (store.history(id), store.data_dir(id)) {
            (Ok(history), Ok(folder)) => (history, folder),
            (Err(error), _) | (_, Err(error)) => {
                log::warn!("the battles fought: {error}");
                return Read::default();
            }
        };
        let mut debrief = since.and_then(|since| Debrief::of(&history, since));
        if let Some(debrief) = &mut debrief {
            debrief.replay = ta_ui::profiles::replay_of(&folder.join("replays"), &debrief.battle.id).and_then(|path| battles::read_record(&path));
        }
        Read { debrief, over: over(&history, &folder.join("saves")), fought: fought(&history, &folder) }
    }
}

/// The saved games in `folder` with nothing left to go on with.
fn over(history: &[MatchRecord], folder: &Path) -> BTreeSet<PathBuf> {
    let finished = ta_ui::profiles::Finished::of(history);
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|x| x.eq_ignore_ascii_case("tasav")))
        .filter(|path| finished.over(path))
        .collect()
}

/// The debrief on show, and what is known of the battles that are over.
#[derive(Default)]
pub(crate) struct Debriefs {
    shown: Option<Debrief>,
    /// When it was first drawn (egui's time): its numbers count up from then.
    since: Option<f64>,
    over: BTreeSet<PathBuf>,
    fought: BTreeMap<PathBuf, Fought>,
    /// The record has been asked for; the read under way, and whether it is of a run just ended.
    asked: bool,
    pending: Option<(Receiver<Read>, bool)>,
}

impl Debriefs {
    /// Reads what the commander `id` has fought: with `since`, the run of the game begun then is told of.
    pub fn look(&mut self, store: ProfileStore, id: String, since: Option<SystemTime>) {
        self.dismiss();
        self.asked = true;
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("launcher debrief".into()).spawn(move || {
            let _ = tx.send(Read::of(&store, &id, since));
        });
        match spawned {
            Ok(_) => self.pending = Some((rx, since.is_some())),
            Err(error) => log::warn!("the battles fought: {error}"),
        }
    }

    /// Takes in what was read.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some((rx, _)) = &self.pending else { return };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(25)),
            read => {
                self.pending = None;
                if let Ok(read) = read {
                    (self.shown, self.over, self.fought) = (read.debrief, read.over, read.fought);
                }
                ctx.request_repaint();
            }
        }
    }

    pub fn shown(&self) -> Option<&Debrief> {
        self.shown.as_ref()
    }

    /// Whether the commander's record has been asked for.
    pub fn asked(&self) -> bool {
        self.asked
    }

    /// Whether the record is being read, and whether for a run just ended.
    pub fn reading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn reading_a_run(&self) -> bool {
        self.pending.as_ref().is_some_and(|(_, run)| *run)
    }

    /// Whether there is nothing left to go on with in the saved game: its battle has since been fought to
    /// its end ([`ta_ui::profiles::Finished::over`]).
    pub fn is_over(&self, save: &Record) -> bool {
        self.over.contains(&save.path)
    }

    /// What is known of the battle that `record` is of.
    pub fn fought(&self, record: &Record) -> Option<&Fought> {
        self.fought.get(&record.path)
    }

    /// The map `record` was fought on, by its file's name: as the service record has it, else as the game
    /// titled it.
    pub fn map_of(&self, record: &Record) -> Option<String> {
        self.fought(record).and_then(|fought| fought.map.clone()).or_else(|| crate::hero::map_of_record(&record.title))
    }

    /// The debrief put away: another battle, or the player gone on to other things.
    pub fn dismiss(&mut self) {
        (self.shown, self.since) = (None, None);
    }

    /// [`Self::dismiss`], once it has been seen.
    pub fn leave(&mut self) {
        if self.since.is_some() {
            self.dismiss();
        }
    }

    /// Another commander: nothing is known of theirs.
    pub fn forget(&mut self) {
        *self = Debriefs::default();
    }

    /// How far its numbers have counted up, `now` being the page's time (0..1).
    fn counted(&mut self, now: f64) -> f32 {
        let told = (now - *self.since.get_or_insert(now)) as f32;
        motion::out_cubic(motion::clamp01((told - COUNT_FROM) / COUNTS))
    }
}

/// One of the figures of a battle: what it counts, how many, the sign before them, its colour and how wide it is.
struct Figure {
    name: &'static str,
    of: u64,
    sign: &'static str,
    colour: Color32,
    wide: f32,
}

impl Figure {
    /// Between two of them.
    const GAP: f32 = 30.0;

    fn number(&self, ui: &Ui, of: u64, colour: Color32) -> std::sync::Arc<egui::Galley> {
        ui.painter().layout_no_wrap(format!("{}{}", self.sign, grouped(of)), display(27.0), colour)
    }

    fn label(&self, ui: &Ui) -> std::sync::Arc<egui::Galley> {
        widgets::galley(ui, RichText::new(t(self.name)).font(label(10.5)).color(STEEL))
    }

    /// All of `figures` in a row.
    fn across(figures: &[Figure]) -> f32 {
        figures.iter().map(|figure| figure.wide).sum::<f32>() + Self::GAP * figures.len().saturating_sub(1) as f32
    }
}

impl LauncherApp {
    /// The figures of the battle just fought that have the room, most to say first.
    fn figures(&self, ui: &Ui, room: f32) -> Vec<Figure> {
        let Some(debrief) = self.debriefs.shown() else { return Vec::new() };
        let c = &debrief.battle.counters;
        let numbers = [(n("KILLS"), c.kills, "", TEXT_BRIGHT), (n("LOST"), c.losses, "", TEXT_BRIGHT), (n("BUILT"), c.units_built, "", TEXT_BRIGHT), (n("XP"), debrief.battle.earned_xp, "+", LIVE_BRIGHT)];
        let mut figures: Vec<Figure> = numbers.into_iter()
            // (One that earned nothing, for its cheats, says nothing of it.)
            .filter(|(name, of, ..)| *name != "XP" || *of > 0)
            .map(|(name, of, sign, colour)| {
                let mut figure = Figure { name, of, sign, colour, wide: 0.0 };
                figure.wide = figure.number(ui, of, colour).size().x.max(figure.label(ui).size().x);
                figure
            }).collect();
        for spare in ["BUILT", "LOST"] {
            if Figure::across(&figures) > room { figures.retain(|figure| figure.name != spare); }
        }
        figures
    }

    /// How wide they are, with `room` for them.
    pub(super) fn figures_width(&self, ui: &Ui, room: f32) -> f32 {
        Figure::across(&self.figures(ui, room)).min(room)
    }

    /// What the battle came to: its numbers, counting up as they come, a way to the player's battles in the service
    /// record.
    pub(super) fn debrief_figures(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        let counted = self.debriefs.counted(now);
        let counted = if self.capture.is_some() || motion::still(ui.ctx()) { 1.0 } else { counted };
        if counted < 1.0 {
            ui.ctx().request_repaint();
        }
        let figures = self.figures(ui, ui.available_width());
        let (rect, response) = ui.allocate_exact_size(vec2(Figure::across(&figures).min(ui.available_width()), super::ready::FIGURES), Sense::click());
        let said = figures.iter().map(|figure| format!("{} {}{}", t(figure.name), figure.sign, grouped(figure.of))).collect::<Vec<_>>().join(" · ");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &said));
        widgets::reveal_focus(ui, &response);
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
        let mut left = rect.left();
        for (k, figure) in figures.iter().enumerate() {
            if k > 0 {
                ui.painter().vline(left - Figure::GAP / 2.0, rect.top() + 6.0..=rect.bottom() - 6.0, egui::Stroke::new(1.0, LINE));
            }
            let shown = figure.number(ui, (figure.of as f64 * counted as f64).round() as u64, Color32::PLACEHOLDER);
            let at = pos2(left, rect.top());
            ui.painter().galley(at + vec2(0.0, 1.5), shown.clone(), Color32::from_black_alpha(190));
            ui.painter().galley(at, shown, figure.colour.lerp_to_gamma(Color32::WHITE, 0.35 * hot));
            let name = figure.label(ui);
            ui.painter().galley(pos2(left, rect.bottom() - name.size().y), name, STEEL);
            left += figure.wide + Figure::GAP;
        }
        widgets::focus_ring(ui, &response, rect.expand(4.0));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Your battles, in your service record")).clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            self.show_battles_fought();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ta_config::profiles::{MatchContext, MatchCounters};

    impl Debriefs {
        /// Told of at once, with nothing read.
        pub fn tell(&mut self, battle: MatchRecord, replay: Option<Record>) {
            self.forget();
            self.asked = true;
            self.shown = Some(Debrief { replay, fought: 1, won: usize::from(battle.counters.won), xp: battle.earned_xp, battle });
        }

        pub fn set_over(&mut self, saves: &[&Path]) {
            self.asked = true;
            self.over = saves.iter().map(|path| path.to_path_buf()).collect();
        }

        pub fn set_fought(&mut self, record: &Path, fought: Fought) {
            self.asked = true;
            self.fought.insert(record.to_path_buf(), fought);
        }
    }

    pub(crate) fn battle(id: &str, mode: MatchMode, at: u64, finished: bool, won: bool) -> MatchRecord {
        MatchRecord {
            id: id.into(),
            context: MatchContext { mode, map: "Coast To Coast".into(), faction: "ARM".into(), ..Default::default() },
            counters: MatchCounters { played_seconds: 1454, kills: 212, losses: 87, units_built: 340, finished, won, ..Default::default() },
            earned_xp: 340,
            started_at: at.saturating_sub(1500),
            updated_at: at,
        }
    }

    /// A mission goes by its name, as its replay is titled, never by its map's file; the one that was lost
    /// is told from the campaign's next.
    #[test]
    fn a_mission_goes_by_its_name() {
        let mut fought = battle("m", MatchMode::Campaign, 100, true, false);
        fought.context.map = "AC05".into();
        fought.context.mission = Some(ta_config::profiles::CampaignMission { campaign: "arm campaign".into(), index: 4 });
        let mut debriefs = Debriefs::default();
        debriefs.tell(fought, None);
        assert_eq!(debriefs.shown().unwrap().heading(), "CAMPAIGN · MISSION 5 · 24:14");
        let replay = Record { path: "a.tarep".into(), title: "The Defence of Larab Harbour".into(), length: 1454, when: UNIX_EPOCH, autosave: false, playable: true, current: true, mods: None };
        debriefs.shown.as_mut().unwrap().replay = Some(replay);
        let told = debriefs.shown().unwrap();
        assert_eq!(told.heading(), "CAMPAIGN · THE DEFENCE OF LARAB HARBOUR · 24:14");
        let next = |campaign: &str, index| battles::NextMission { campaign: campaign.into(), title: "Arm Campaign".into(), index, missions: 25 };
        assert!(told.lost_mission(&next("ARM Campaign", 4)));
        assert!(!told.lost_mission(&next("ARM Campaign", 5)) && !told.lost_mission(&next("core campaign", 4)));
    }

    /// Told of are the battles fought to their end in that run: the last of them, and how many.
    #[test]
    fn a_run_is_told_by_the_battles_fought_to_their_end_in_it() {
        let fought = |id: &str, at, finished, won| battle(id, MatchMode::Skirmish, at, finished, won);
        let began = UNIX_EPOCH + Duration::from_millis(1_000_500);
        let history = [fought("left", 1900, false, false), fought("last", 1800, true, true), fought("lost", 1400, true, false), fought("that second", 1000, true, true), fought("before", 900, true, true)];
        let told = Debrief::of(&history, began).unwrap();
        assert_eq!((told.battle.id.as_str(), told.fought, told.won, told.xp), ("last", 3, 2, 1020));
        assert_eq!(told.heading(), "SKIRMISH · COAST TO COAST · 24:14");
        // (Only one left in the middle, or none at all: nothing to tell.)
        assert!(Debrief::of(&history[..1], began).is_none());
        assert!(Debrief::of(&history[4..], began).is_none());
        assert!(Debrief::of(&[], began).is_none());
    }

    /// The saved games of battles won, by the match each names, and what the game saved by itself of one
    /// lost; not what the player saved of that, nor a battle left in the middle, nor a file that names none.
    #[test]
    fn a_battle_fought_to_its_end_leaves_nothing_to_go_on_with() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_over_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let id = |k: u8| format!("{k:032x}");
        let save = |name: &str, id: Option<&str>| {
            let mut bytes = b"a battle".to_vec();
            if let Some(id) = id { ta_config::profiles::append_record_metadata(&mut bytes, id, false).unwrap(); }
            std::fs::write(dir.join(name), bytes).unwrap();
            dir.join(name)
        };
        let won = save("before the landing.tasav", Some(&id(1)));
        save("left.tasav", Some(&id(2)));
        save("unnamed.tasav", None);
        save("a replay.tarep", Some(&id(1)));
        save("before the end.tasav", Some(&id(3)));
        let autosaved = save("autosave.tasav", Some(&id(3)));
        let fought = |k, finished, won| battle(&id(k), MatchMode::Skirmish, 10, finished, won);
        let history = [fought(2, false, false), fought(3, true, false), fought(1, true, true)];
        assert_eq!(over(&history, &dir), BTreeSet::from([won.clone(), autosaved]));
        assert_eq!(over(&[fought(3, false, false), fought(1, true, true)], &dir), BTreeSet::from([won]));
        assert!(over(&history[..1], &dir).is_empty() && over(&history, &dir.join("none")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
