//! A shared, read-only commander dossier. Hosts load the snapshot off the UI thread.
use std::io::{self, Read};
use egui::{RichText, Ui};
use ta_config::profiles::{Career, MatchMode, MatchRecord, Profile, ProfileStore};
use crate::i18n::{grouped, n, t, tf};
use crate::theme::*;
use crate::tooltip::TooltipExt as _;
use crate::widgets;

/// What a mission's briefing says: its words as its file colours them, one run after another.
pub type Briefing = std::sync::Arc<[(ta_data::mission::BriefColor, String)]>;

#[derive(Clone, Default)]
pub struct CampaignSummary {
    pub id: String,
    pub title: String,
    pub missions: Vec<String>,
    /// Their maps' names, as far as whoever shows them asks for pictures of them.
    pub maps: Vec<String>,
    /// Their briefings, as far as whoever shows them has use for them (an empty one: it has none).
    pub briefings: Vec<Briefing>,
}

#[derive(Clone, Default)]
pub struct CareerData {
    pub career: Career,
    pub history: Vec<MatchRecord>,
    pub progress: ta_config::CampaignProgress,
    pub campaigns: Vec<CampaignSummary>,
    pub avatar_path: Option<std::path::PathBuf>,
    pub warning: Option<String>,
    /// The achievements with a picture of their moment, and the folder they are kept in.
    pub pictures: std::collections::BTreeSet<String>,
    pub picture_folder: Option<std::path::PathBuf>,
    /// The replays still in the profile's folder, by the match they recorded (the newest of a
    /// match's): its row in the history offers WATCH.
    pub replays: std::collections::BTreeMap<String, std::path::PathBuf>,
}

/// How many replays the history looks through, newest first (a folder of many more is left at
/// that: their matches' rows just offer no WATCH).
const REPLAYS_LOOKED_AT: usize = 2000;

impl CareerData {
    /// Read once on opening, never while painting a frame. Legacy campaign unlocks
    /// stay separate from verified wins, which are the achievement source.
    pub fn load(store: &ProfileStore, id: &str) -> io::Result<Self> {
        let (career, history) = store.career_with_history(id)?;
        Self::around(store, id, career, history)
    }

    /// The record around a career and its history read already ([`ProfileStore::career_with_history`]):
    /// its pictures, its campaigns' progress and its matches' replays read with them.
    pub fn around(store: &ProfileStore, id: &str, career: Career, history: Vec<MatchRecord>) -> io::Result<Self> {
        let mut data = Self { career, history,
            avatar_path: store.avatar_path(id).ok(), ..Default::default() };
        match store.achievement_pictures(id) {
            Ok(pictures) => data.pictures = pictures,
            Err(error) => log::warn!("achievement pictures: {error}"),
        }
        data.picture_folder = store.data_dir(id).ok().map(|dir| dir.join("achievements"));
        if let Ok(dir) = store.data_dir(id) {
            data.replays = replays_by_match(&dir.join("replays"));
        }
        let path = store.data_dir(id)?.join("progress.toml");
        match std::fs::File::open(path) {
            Ok(file) => {
                let mut text = String::new();
                match file.take(1024 * 1024 + 1).read_to_string(&mut text)
                    .and_then(|_| if text.len() > 1024 * 1024 { Err(io::Error::other("campaign progress exceeds the size limit")) }
                    else { toml::from_str(&text).map_err(io::Error::other) }) {
                    Ok(progress) => data.progress = progress,
                    Err(error) => data.warning = Some(error.to_string()),
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => data.warning = Some(error.to_string()),
        }
        Ok(data)
    }
}

/// The match a saved game or a replay recorded, as its profile trailer names it
/// ([`ta_config::profiles::record_metadata`]: its last bytes alone are read).
pub fn match_of(record: &std::path::Path) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(record).ok()?;
    let length = ta_config::profiles::RECORD_PROFILE_TRAILER_LEN as u64;
    file.seek(SeekFrom::End(-(length.min(file.metadata().ok()?.len()) as i64))).ok()?;
    let mut tail = Vec::with_capacity(length as usize);
    file.take(length).read_to_end(&mut tail).ok()?;
    ta_config::profiles::record_metadata(&tail).map(|(id, _)| id.to_owned())
}

/// The battles a commander has fought to their end, by their match: whether each was won.
#[derive(Clone, Debug, Default)]
pub struct Finished(std::collections::BTreeMap<String, bool>);

impl Finished {
    pub fn of(history: &[MatchRecord]) -> Finished {
        Finished(history.iter().filter(|battle| battle.counters.finished).map(|battle| (battle.id.clone(), battle.counters.won)).collect())
    }

    /// Whether there is nothing left to go on with in a saved game: its battle has since been won, or it is
    /// what the game saved by itself of one since lost. (What the player saved of a lost one is a place to
    /// try again from.)
    pub fn over(&self, save: &std::path::Path) -> bool {
        let by_itself = save.file_stem().is_some_and(|stem| stem.eq_ignore_ascii_case("autosave"));
        !self.0.is_empty() && match_of(save).and_then(|id| self.0.get(&id).copied()).is_some_and(|won| won || by_itself)
    }
}

/// The replays in `dir`, newest first, each with the match it recorded.
fn matches_recorded(dir: &std::path::Path) -> impl Iterator<Item = (String, std::path::PathBuf)> {
    let mut replays: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|x| x.eq_ignore_ascii_case("tarep")))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect();
    replays.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    replays.into_iter().take(REPLAYS_LOOKED_AT).filter_map(|(_, path)| Some((match_of(&path)?, path)))
}

/// The replays in `dir` by the match they recorded: the newest of a match's.
fn replays_by_match(dir: &std::path::Path) -> std::collections::BTreeMap<String, std::path::PathBuf> {
    let mut found = std::collections::BTreeMap::new();
    for (id, path) in matches_recorded(dir) {
        found.entry(id).or_insert(path);
    }
    found
}

/// The newest replay in `dir` of the match `id`.
pub fn replay_of(dir: &std::path::Path, id: &str) -> Option<std::path::PathBuf> {
    matches_recorded(dir).find(|(recorded, _)| recorded == id).map(|(_, path)| path)
}

/// The parts of a service record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CareerTab { #[default] Overview, Achievements, Campaign, History }

/// What a viewer of a service record asked for, for its host to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CareerAction {
    /// The achievements the profile shows, as they are now to be.
    Showcase(Vec<String>),
    /// A match's replay to watch (WATCH on its row in the history).
    Watch(std::path::PathBuf),
}

#[derive(Default)]
pub struct CareerView {
    pub tab: CareerTab,
    achievements: super::achievements::AchievementsView,
    history_page: usize,
    /// The tabs laid out at their own height, for a page that scrolls whole (the launcher's
    /// Profile page in a short window or at a large interface scale): no scroll of their own.
    pub natural: bool,
    /// The tabs lie straight on a screen's backdrop of this colour (the launcher's Profile page),
    /// not on a panel's plate (the game's dossier): their cards come into sight as they are at
    /// the scroll's edges, cut or not, as a page's do, rather than a card short enough to count
    /// as a row being left out (a blank band that looked like the record's end).
    pub backdrop: Option<egui::Color32>,
    /// The dialog is short (its head compact): the overview's tallies are too.
    pub(super) short: bool,
}

/// From how wide a dialog has the commander's file beside its tabs rather than over them, how wide
/// the file is, and how wide such a dialog gets.
const FILE_BESIDE: f32 = 880.0;
const FILE: f32 = 262.0;
const WIDEST: f32 = 1160.0;

/// How wide the dossier's dialog is in a window with `room` for it.
fn dialog_width(room: f32) -> f32 {
    if room >= FILE_BESIDE { room.min(WIDEST) } else { room.clamp(180.0, 760.0) }
}

/// The game's dossier controller. The launcher supplies its own loading controller
/// because it also discovers installed campaigns; neither host blocks a frame on IO.
#[derive(Default)]
pub struct CareerWindow {
    open: bool,
    view: CareerView,
    data: Option<CareerData>,
    pending: Option<std::sync::mpsc::Receiver<Result<CareerData, String>>>,
    error: Option<String>,
}

impl CareerWindow {
    pub fn is_open(&self) -> bool { self.open }

    pub fn open(&mut self, ctx: &egui::Context, profile: &Profile, campaigns: Vec<CampaignSummary>, achievements: bool) {
        self.open = true;
        self.view = CareerView::default();
        if achievements { self.view.achievements(); }
        self.data = None;
        self.error = None;
        let id = profile.id.clone();
        let root = ta_config::config_dir();
        let ctx = ctx.clone();
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = ProfileStore::open(root).and_then(|s| CareerData::load(&s, &id)).map(|mut d| { d.campaigns = campaigns; d }).map_err(|e| e.to_string());
            let _ = send.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(receive);
    }

    pub fn show(&mut self, ctx: &egui::Context, profile: &Profile) -> Option<CareerAction> {
        if !self.open { return None; }
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(Ok(data)) => { self.data = Some(data); self.pending = None; }
                Ok(Err(error)) => { self.error = Some(error); self.pending = None; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.error = Some(t("Could not load profile.").to_string()); self.pending = None; }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let panel = crate::panel::Panel::new("COMMANDER DOSSIER").width(dialog_width(ctx.content_rect().width() - 76.0))
            .max_height((ctx.content_rect().height() - 30.0).clamp(120.0, 760.0)).exit(crate::panel::Exit::Close);
        let mut action = None;
        let response = crate::panel::modal(ctx, "game_commander_dossier", panel, true, |ui| {
            ui.set_min_height(ui.available_height());
            if let Some(data) = &self.data { action = self.view.show(ui, profile, data); }
            else if let Some(error) = &self.error {
                ui.add(egui::Label::new(RichText::new(tf("Could not load profile: {error}", &[("error", error)])).color(RED)).wrap());
            } else { ui.label(t("Loading service record…")); crate::panel::busy_bar(ui); }
        });
        // (A replay to watch: the dossier makes way for it.)
        if response.exit || matches!(action, Some(CareerAction::Watch(_))) { self.open = false; self.pending = None; }
        action
    }
}

impl CareerView {
    pub fn achievements(&mut self) { self.tab = CareerTab::Achievements; }
    /// Opens the page of one achievement.
    pub fn achievement(&mut self, id: &'static str) { self.tab = CareerTab::Achievements; self.achievements.selected = Some(id); }
    /// The achievement to be opened, taken over by whoever shows them in their own way.
    pub fn take_achievement(&mut self) -> Option<&'static str> { self.achievements.selected.take() }
    pub fn campaign_progress(&mut self) { self.tab = CareerTab::Campaign; }
    pub fn match_history(&mut self) { self.tab = CareerTab::History; }

    /// The whole record in a dialog: its head, its tabs and the tab chosen. In a wide one the
    /// commander's file stands down its left, and the tabs have all the height beside it.
    pub fn show(&mut self, ui: &mut Ui, profile: &Profile, data: &CareerData) -> Option<CareerAction> {
        let (room, tall) = (ui.available_width(), ui.available_height());
        if room >= FILE_BESIDE && !self.natural {
            const GAP: f32 = 20.0;
            self.short = tall < 400.0;
            let side = room - FILE - GAP;
            let column = |ui: &mut Ui, wide: f32, add: &mut dyn FnMut(&mut Ui)| {
                ui.allocate_ui_with_layout(egui::vec2(wide, tall), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(wide);
                    ui.set_min_height(tall);
                    add(ui);
                });
            };
            let mut action = None;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                column(ui, FILE, &mut |ui| {
                    if let Some(id) = super::hero::file(ui, profile, data, tall) { self.achievement(id); }
                });
                column(ui, side, &mut |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, if self.short { 6.0 } else { 10.0 });
                    self.tabs(ui);
                    action = self.body(ui, profile, data);
                });
            });
            return action;
        }
        self.short = tall < 480.0;
        ui.spacing_mut().item_spacing.y = if self.short { 6.0 } else { 10.0 };
        // Reserve the panel body before laying out a tab. Empty records and filtered
        // lists occupy the same window as a full service record; only its contents scroll.
        ui.set_min_height(ui.available_height());
        if let Some(id) = super::hero::hero(ui, profile, data, super::HeroSize::for_dialog(ui.available_height())) { self.achievement(id); }
        self.tabs(ui);
        self.body(ui, profile, data)
    }

    fn tabs(&mut self, ui: &mut Ui) {
        const TABS: [(CareerTab, &str); 4] =
            [(CareerTab::Overview, n("OVERVIEW")), (CareerTab::Achievements, n("ACHIEVEMENTS")), (CareerTab::Campaign, n("CAMPAIGN")), (CareerTab::History, n("MATCH HISTORY"))];
        let tabs = widgets::segmented_fill(ui, &mut self.tab, &TABS);
        // (With a gamepad the record opens on the tab it shows.)
        let chosen = TABS.iter().position(|(tab, _)| *tab == self.tab).and_then(|k| ui.ctx().read_response(tabs.id.with(k)));
        if let Some(chosen) = chosen {
            crate::pad::main_control(&chosen);
        }
    }

    /// The tab chosen, in the room left: its contents scroll, the rest stays in sight.
    pub fn body(&mut self, ui: &mut Ui, profile: &Profile, data: &CareerData) -> Option<CareerAction> {
        if let Some(error) = &data.warning {
            ui.add(egui::Label::new(RichText::new(tf("Some campaign progress could not be loaded: {error}", &[("error", error)]))
                .color(CREAM)).wrap());
        }
        ui.push_id(profile.id.as_str(), |ui| {
            if self.tab == CareerTab::Achievements {
                let record = super::achievements::Record { career: &data.career, pictures: &data.pictures, folder: data.picture_folder.as_deref(), showcase: &profile.showcase };
                self.achievements.natural = self.natural;
                self.achievements.backdrop = self.backdrop;
                self.achievements.show(ui, &record)
            } else if self.natural {
                match self.tab {
                    CareerTab::Overview => { super::overview::overview(ui, data, self.short); None }
                    CareerTab::Campaign => { self.campaign(ui, data); None }
                    CareerTab::History => self.history(ui, data),
                    CareerTab::Achievements => unreachable!(),
                }
            } else {
                // Each tab remembers its own position, while identity and navigation
                // remain visible. On very short screens the outer panel can also scroll.
                let area = content_scroll(ui, ("dossier_tab", self.tab as u8));
                let behind = self.backdrop.map_or(crate::scroll::Behind::Plate, crate::scroll::Behind::Backdrop);
                crate::scroll::show(ui, area, behind, |ui| match self.tab {
                    CareerTab::Overview => { super::overview::overview(ui, data, self.short); None }
                    CareerTab::Campaign => { self.campaign(ui, data); None }
                    CareerTab::History => self.history(ui, data),
                    CareerTab::Achievements => unreachable!(),
                }).inner
            }
        }).inner
    }

    fn campaign(&self, ui: &mut Ui, data: &CareerData) {
        let mut campaigns = data.campaigns.clone();
        for id in data.progress.campaigns().chain(data.career.campaign_completed.keys()) {
            if !campaigns.iter().any(|c| &c.id == id) {
                campaigns.push(CampaignSummary { id: id.clone(), title: id.clone(), ..Default::default() });
            }
        }
        if campaigns.is_empty() {
            empty(ui, n("Your campaign story starts here."), n("Complete a campaign mission to add it to your service record."));
            return;
        }
        ui.add(egui::Label::new(RichText::new(t("Campaign progress includes your existing saves. Verified victories and hard victories are tracked separately for achievements."))
            .color(STEEL).size(12.0)).wrap());
        for campaign in &campaigns {
            let won = data.progress.won(&campaign.id);
            let verified = data.career.campaign_completed.get(&campaign.id).map_or(0, Vec::len);
            let hard = data.career.hard_completed.get(&campaign.id).map_or(0, Vec::len);
            ui.add_space(space::XS);
            super::card(ui, None, |ui| {
                let count = won.min(campaign.missions.len());
                let progress = if campaign.missions.is_empty() { tf("Campaign progress: {count} missions", &[("count", &won)]) }
                    else { tf("{done} / {total} missions complete", &[("done", &count), ("total", &campaign.missions.len())]) };
                // Its head: the side's seal (TA's own two), its name, and how far it has gone.
                let wide = ui.available_width() >= 520.0;
                ui.horizontal(|ui| {
                    if let Some(side) = campaign_side(&campaign.id) {
                        let (seal, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                        super::seal(ui.painter(), seal, side);
                        ui.add_space(space::XS);
                    }
                    if wide {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(&progress).font(strong(13.5)).color(if count == campaign.missions.len() && count > 0 { GREEN } else { TEXT }));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(&campaign.title).font(display(21.0)).color(TEXT_BRIGHT)).truncate());
                            });
                        });
                    } else {
                        ui.add(egui::Label::new(RichText::new(&campaign.title).font(display(19.0)).color(TEXT_BRIGHT)).wrap());
                    }
                });
                if !wide { ui.label(RichText::new(&progress).font(strong(13.0)).color(TEXT)); }
                if !campaign.missions.is_empty() {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 13.0), egui::Sense::hover());
                    super::paint_xp_track(ui, rect, count as f32 / campaign.missions.len() as f32);
                }
                let record = tf("{wins} verified victories · {hard} on Hard", &[("wins", &verified), ("hard", &hard)]);
                let next = data.progress.next(&campaign.id, campaign.missions.len()).map(|next| tf("Next mission: {name}", &[("name", &campaign.missions[next])]));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = space::L;
                    match &next {
                        Some(next) => { ui.label(RichText::new(next).font(body(13.0)).color(STEEL)); }
                        None if !campaign.missions.is_empty() => { ui.label(RichText::new(t("Campaign complete")).font(strong(13.0)).color(GREEN)); }
                        None => {}
                    }
                    ui.label(RichText::new(&record).font(body(12.5)).color(CREAM));
                });
            });
        }
    }

    fn history(&mut self, ui: &mut Ui, data: &CareerData) -> Option<CareerAction> {
        if data.history.is_empty() {
            empty(ui, n("No matches recorded yet."), n("Your battles will appear here as you play, including their results, statistics and earned XP."));
            return None;
        }
        ui.label(RichText::new(t("Most recent matches first")).color(STEEL).size(12.0));
        const PER_PAGE: usize = 25;
        let pages = data.history.len().div_ceil(PER_PAGE).max(1);
        self.history_page = self.history_page.min(pages - 1);
        // (One page: nothing to page through.)
        if pages > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.history_page > 0, widgets::ActionButton::secondary("PREVIOUS").height(28.0)).clicked() { self.history_page -= 1; }
                ui.label(tf("Page {page} of {pages}", &[("page", &(self.history_page + 1)), ("pages", &pages)]));
                if ui.add_enabled(self.history_page + 1 < pages, widgets::ActionButton::secondary("NEXT").height(28.0)).clicked() { self.history_page += 1; }
            });
        }
        let mut action = None;
        for record in data.history.iter().skip(self.history_page * PER_PAGE).take(PER_PAGE) {
            let c = &record.counters;
            let label = if c.won { n("VICTORY") } else if c.finished { n("DEFEAT") } else { n("UNFINISHED") };
            let color = if c.won { GREEN } else if c.finished { RED } else { STEEL };
            let replay = data.replays.get(&record.id);
            ui.add_space(space::XS);
            super::card(ui, Some(color), |ui| {
                // Its head: how it ended and where (the mode where the map is not known), then
                // what it earned and its replay, while that is still in the profile's folder.
                let mode = t(mode_label(record.context.mode));
                let title = if record.context.map.is_empty() { mode } else { record.context.map.as_str() };
                let xp = tf("+{xp} XP", &[("xp", &grouped(record.earned_xp))]);
                let mut watch = |ui: &mut Ui| if let Some(path) = replay
                    && ui.add(widgets::ActionButton::secondary("WATCH").height(26.0)).hover_tip(t("Watch this battle's replay")).clicked()
                {
                    action = Some(CareerAction::Watch(path.clone()));
                };
                if ui.available_width() >= 420.0 {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // (Clear of the lamp in the card's corner.)
                            ui.add_space(space::M);
                            watch(ui);
                            ui.label(RichText::new(&xp).font(strong(14.0)).color(CREAM));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                widgets::tag(ui, label, color);
                                ui.add(egui::Label::new(RichText::new(title).font(strong(15.5)).color(TEXT_BRIGHT)).truncate());
                            });
                        });
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        widgets::tag(ui, label, color);
                        ui.label(RichText::new(&xp).font(strong(13.5)).color(CREAM));
                        watch(ui);
                    });
                    ui.add(egui::Label::new(RichText::new(title).font(strong(15.0)).color(TEXT_BRIGHT)).wrap());
                }
                let mut context = if record.context.map.is_empty() { vec![] } else { vec![mode.to_string()] };
                context.push(duration(c.played_seconds));
                if !record.context.faction.is_empty() { context.push(record.context.faction.clone()); }
                if !record.context.difficulty.is_empty() { context.push(match record.context.difficulty.to_ascii_lowercase().as_str() {
                    "easy" => t("Easy").to_string(), "normal" | "medium" => t("Normal").to_string(),
                    "hard" => t("Hard").to_string(), _ => record.context.difficulty.clone(),
                }); }
                if record.started_at != 0 { context.push(utc_date(record.started_at)); }
                ui.add(egui::Label::new(RichText::new(context.join(" · ")).font(body(12.5)).color(STEEL)).wrap());
                ui.label(RichText::new(tf("{kills} destroyed · {built} built · {captured} captured", &[("kills", &grouped(c.kills)), ("built", &grouped(c.units_built)), ("captured", &grouped(c.units_captured))]))
                    .font(body(13.5)).color(TEXT));
            });
        }
        action
    }
}

fn content_scroll(ui: &Ui, id: impl egui::AsIdSalt) -> egui::ScrollArea {
    egui::ScrollArea::vertical().id_salt(id).max_height(ui.available_height().max(96.0))
        .min_scrolled_height(96.0).auto_shrink([false, false])
}

/// The side a campaign is fought for, where it is one of TA's own ("arm campaign", "core
/// campaign", the first word saying which): its seal goes by its name.
pub fn campaign_side(id: &str) -> Option<ta_config::profiles::Allegiance> {
    match id.split_whitespace().next().map(str::to_ascii_lowercase).as_deref() {
        Some("arm") => Some(ta_config::profiles::Allegiance::Arm),
        Some("core") => Some(ta_config::profiles::Allegiance::Core),
        _ => None,
    }
}

/// What a battle of this kind is called (translated where it is shown).
pub fn mode_label(mode: MatchMode) -> &'static str {
    match mode {
        MatchMode::Unknown => n("Legacy match"), MatchMode::Campaign => n("Campaign"), MatchMode::Skirmish => n("Skirmish"),
        MatchMode::Multiplayer => n("Multiplayer"), MatchMode::Scenario => n("Scenario"), MatchMode::Conquest => n("Conquest"),
        MatchMode::Tutorial => n("Tutorial"),
    }
}

fn empty(ui: &mut Ui, title: &str, detail: &str) {
    widgets::card(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(t(title)).font(strong(17.0)).color(TEXT_BRIGHT)).wrap());
        ui.add(egui::Label::new(RichText::new(t(detail)).color(STEEL)).wrap());
    });
}

pub fn duration(seconds: u64) -> String {
    tf("{hours}h {minutes}m", &[("hours", &(seconds / 3600)), ("minutes", &(seconds / 60 % 60))])
}

/// Civil UTC date without platform APIs or a timezone-dependent ordering. A label
/// names UTC so that a late-night match isn't presented as a local calendar date.
pub fn utc_date(timestamp: u64) -> String {
    let days = (timestamp.min(253402300799) / 86400) as i64 + 719468;
    let era = days / 146097;
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_dates_are_stable_at_month_year_and_leap_boundaries() {
        assert_eq!(utc_date(0), "1970-01-01 UTC");
        assert_eq!(utc_date(1709164800), "2024-02-29 UTC");
        assert_eq!(utc_date(1735689600), "2025-01-01 UTC");
        assert_eq!(utc_date(u64::MAX), "9999-12-31 UTC");
    }

    /// The replays of the profile's folder by the match they recorded (their trailer read): the
    /// newest of a match's; saved games, and files without the trailer, left out.
    #[test]
    fn replays_are_found_by_their_match() {
        let dir = std::env::temp_dir().join(format!("ta_ui_replays_by_match_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, id: Option<&str>, age: u64| {
            let mut bytes = vec![7u8; 100];
            if let Some(id) = id { ta_config::profiles::append_record_metadata(&mut bytes, id, false).unwrap(); }
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            let when = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
            path
        };
        let (one, two) = (ta_config::profiles::new_id(), ta_config::profiles::new_id());
        write("older.tarep", Some(&one), 600);
        let newer = write("newer.tarep", Some(&one), 60);
        let other = write("other.TAREP", Some(&two), 300);
        write("saved.tasav", Some(&ta_config::profiles::new_id()), 30);
        write("plain.tarep", None, 10);
        let found = replays_by_match(&dir);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found.get(&one), Some(&newer), "the newest of the match's");
        assert_eq!(found.get(&two), Some(&other));
        assert!(replays_by_match(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A match whose replay is still in the profile's folder has WATCH on its row, which asks for
    /// that replay; a match without one has none.
    #[test]
    fn a_match_with_its_replay_has_watch() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let profile = Profile { id: "test".into(), name: "Commander".into(), allegiance: ta_config::profiles::Allegiance::Arm, has_avatar: false, created_at: 0, ..Default::default() };
        let mut data = CareerData::default();
        for (id, map) in [("with-replay", "Coast To Coast"), ("without-replay", "Metal Heck")] {
            data.history.push(MatchRecord { id: id.into(), context: ta_config::profiles::MatchContext { mode: MatchMode::Skirmish, map: map.into(), ..Default::default() },
                counters: ta_config::profiles::MatchCounters { won: true, finished: true, ..Default::default() }, earned_xp: 400, started_at: 1709164800, updated_at: 1709164800 });
        }
        let replay = std::path::PathBuf::from("replays/coast.tarep");
        data.replays.insert("with-replay".into(), replay.clone());
        let mut view = CareerView { tab: CareerTab::History, ..Default::default() };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1400.0));
        // (A frame: the WATCH buttons' places, and what the view asked for.)
        let mut frame = |events: Vec<egui::Event>| {
            let mut action = None;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| action = view.body(ui, &profile, &data));
            // (A button's lettering is painted a few times over, a point apart, for its engraving.)
            fn watches(shape: &egui::Shape, out: &mut Vec<egui::Pos2>) {
                match shape {
                    egui::Shape::Text(text) if text.galley.text() == "WATCH" => {
                        let at = egui::Rect::from_min_size(text.pos, text.galley.size()).center();
                        if !out.iter().any(|seen| seen.distance(at) < 4.0) { out.push(at); }
                    }
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| watches(s, out)),
                    _ => {}
                }
            }
            let mut found = Vec::new();
            output.shapes.iter().for_each(|clipped| watches(&clipped.shape, &mut found));
            output.drop_without_applying_deltas();
            (found, action)
        };
        frame(Vec::new());
        let (found, _) = frame(Vec::new());
        assert_eq!(found.len(), 1, "WATCH on the match with its replay alone: {found:?}");
        let at = found[0];
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
        let (_, action) = frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
        assert_eq!(action, Some(CareerAction::Watch(replay)));
    }

    #[test]
    fn dossier_modal_keeps_its_bounds_across_tabs_filters_and_loading() {
        for viewport in [egui::vec2(1280.0, 900.0), egui::vec2(1024.0, 576.0), egui::vec2(720.0, 540.0), egui::vec2(427.0, 360.0)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            let profile = Profile { id: "test".into(), name: "Commander".into(), allegiance: ta_config::profiles::Allegiance::Arm, has_avatar: false, created_at: 0, ..Default::default() };
            let data = CareerData::default();
            let mut view = CareerView::default();
            let mut baseline: Option<egui::Rect> = None;
            // Includes the loading placeholder, all four dossier tabs, and empty
            // achievement results. A short tab must not move the header/close button.
            for state in 0..7 {
                view.tab = match state { 1 => CareerTab::Overview, 2 => CareerTab::Campaign, 3 => CareerTab::History, _ => CareerTab::Achievements };
                view.achievements.category = (state == 5).then_some(ta_config::achievements::Category::Multiplayer);
                view.achievements.status = if state == 6 { super::super::achievements::Status::Earned } else { super::super::achievements::Status::All };
                let mut rect = egui::Rect::NOTHING;
                for _ in 0..4 {
                    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, viewport)), ..Default::default() }, |_| {
                        let panel = crate::panel::Panel::new("COMMANDER DOSSIER")
                            .width(dialog_width(viewport.x - 76.0))
                            .max_height((viewport.y - 30.0).clamp(120.0, 760.0)).exit(crate::panel::Exit::Close);
                        rect = crate::panel::modal(&ctx, "stable_dossier_test", panel, true, |ui| {
                            ui.set_min_height(ui.available_height());
                            if state == 0 { ui.label(t("Loading service record…")); }
                            else { view.show(ui, &profile, &data); }
                        }).rect;
                    }).drop_without_applying_deltas();
                }
                assert!(rect.width() <= viewport.x && rect.height() <= viewport.y, "state {state}: {rect:?} exceeds {viewport:?}");
                if let Some(expected) = baseline {
                    assert!((rect.min - expected.min).length() < 1.0 && (rect.max - expected.max).length() < 1.0,
                        "state {state} at {viewport:?}: {rect:?} moved from {expected:?}");
                } else { baseline = Some(rect); }
            }
        }
    }

    #[test]
    fn compact_achievements_leave_room_for_the_first_result() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let profile = Profile { id: "test".into(), name: "QA Commander".into(), allegiance: ta_config::profiles::Allegiance::Arm, has_avatar: false, created_at: 0, ..Default::default() };
        let mut view = CareerView { tab: CareerTab::Achievements, ..Default::default() };
        let mut visible = false;
        for _ in 0..4 {
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(671.0, 514.0))), ..Default::default() }, |_| {
                let panel = crate::panel::Panel::new("COMMANDER DOSSIER").width(595.0).max_height(484.0).exit(crate::panel::Exit::Close);
                crate::panel::modal(&ctx, "compact_achievements_test", panel, true, |ui| view.show(ui, &profile, &CareerData::default()));
            });
            fn visible_name(shape: &egui::Shape, clip: egui::Rect) -> bool {
                match shape {
                    egui::Shape::Text(text) if text.galley.text() == "First Orders" => clip.contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size())),
                    egui::Shape::Vec(shapes) => shapes.iter().any(|s| visible_name(s, clip)),
                    _ => false,
                }
            }
            visible = output.shapes.iter().any(|s| visible_name(&s.shape, s.clip_rect));
            output.drop_without_applying_deltas();
        }
        assert!(visible, "identity and filters must leave a visible achievement at high UI scale");
    }

    #[test]
    fn dossier_tabs_reflow_without_widening_small_viewports() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let profile = Profile { id: "test".into(), name: "A commander with a name".into(), allegiance: ta_config::profiles::Allegiance::Arm, has_avatar: false, created_at: 0, ..Default::default() };
        let mut data = CareerData::default();
        data.campaigns.push(CampaignSummary { id: "arm campaign".into(), title: "Arm Campaign — Core Contingency".into(), missions: vec!["A Long First Mission Name".into(); 25], ..Default::default() });
        data.history.push(MatchRecord { id: "game".into(), context: ta_config::profiles::MatchContext { mode: MatchMode::Skirmish, map: "A Battlefield With A Long Map Name".into(), faction: "ARM".into(), difficulty: "hard".into(), ..Default::default() },
            counters: ta_config::profiles::MatchCounters { won: true, finished: true, ..Default::default() }, earned_xp: 400, started_at: 1709164800, updated_at: 1709164800 });
        for width in [240.0, 330.0, 520.0, 760.0] {
            for tab in [CareerTab::Overview, CareerTab::Campaign, CareerTab::History, CareerTab::Achievements] {
                let mut view = CareerView { tab, ..Default::default() };
                let mut actual = 0.0;
                for _ in 0..2 {
                    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 700.0))), ..Default::default() }, |ui| {
                        egui::ScrollArea::vertical().max_height(680.0).show(ui, |ui| {
                            view.show(ui, &profile, &data);
                            actual = ui.min_rect().width();
                        });
                    }).drop_without_applying_deltas();
                }
                assert!(actual <= width + 1.0, "tab {} widened {width} to {actual}", tab as u8);
            }
        }
    }
}
