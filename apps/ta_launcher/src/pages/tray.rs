//! What is under way, all of it in one place: the mods coming in, files dropped on the window, maps and
//! Supreme Commander's parts being made, the check of the mods, the launcher's own update. The bar of lights in
//! the footer stands for it, with the whole queue's share. It opens a tray that comes up over the footer: a row
//! for each, in the order they were asked for, its picture built from the ground up as it comes in
//! (`lathe.rs`), what it is at and how long that takes still, what comes next, and PLAY once it is in.
//!
//! It comes up by itself only for what has no card of its own to be seen on (a package of the player's own, a
//! file dropped on the window), and goes again once that is in; and after a game, where several mods came in
//! while it was played.

use std::path::PathBuf;
use std::time::Duration;

use egui::text::LayoutJob;
use egui::{Align, Color32, CornerRadius, FontId, Id, Layout, Order, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::sound::UiSound;
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::mod_wall::Seen;
use super::{getmods, lathe};
use crate::app::{Action, LauncherApp, ModsTab, Page, page_icon};
use crate::getmods::Stage;
use crate::library::screen;
use crate::mod_library::Item;
use crate::supcom::{self, Tab};
use crate::theme::*;
use crate::update::Step;
use crate::widgets::{self, ActionButton, Glyph};

/// How wide the tray is, where the window has the room; its heading, a row, what is between two, and the line
/// at its foot.
const WIDTH: f32 = 470.0;
const HEAD: f32 = 38.0;
const ROW: f32 = 68.0;
/// Over how many lines a row says why it failed, at most: it is as tall as they take.
const WHY: usize = 8;
/// How tall what is asked of a row is, and how far under its words where it stands under them.
const ASKED: f32 = 28.0;
const UNDER: f32 = 6.0;
/// Between a row's name and the line under it, whose capitals may have marks over them.
const LINES: f32 = 2.0;
const GAP: f32 = 1.0;
const FOOT: f32 = 34.0;
/// Its margin at its sides, where its steel ends and its rows begin, and a row's picture, so far in from there.
const SIDE: f32 = 12.0;
const EDGE: f32 = 5.0;
const PICTURE: Vec2 = vec2(112.0, 60.0);
const PICTURE_AT: f32 = 7.0;
/// How much of the window it takes at most, down the page: the rest of its rows scroll.
const MOST: f32 = 0.64;
/// How long one that came up by itself stays once all of it is in (seconds).
const STAYS: f64 = 7.0;
/// How long a page's own work (its maps or skins looked for) goes on before it is worth telling (seconds):
/// most of it is over as the page opens.
const WORTH: f64 = 0.6;
/// How wide the words beside the footer's bar may be.
const CHIP_WORDS: f32 = 230.0;
/// How much room the arrow after them takes.
const CHIP_ARROW: f32 = 12.0;

/// Something under way.
#[derive(Clone, Debug, PartialEq)]
enum Key {
    /// A mod, by the id it was asked for by.
    Mod(String),
    /// A file dropped on the window, while it is looked into.
    File(PathBuf),
    Maps,
    Supcom(Tab),
    /// The check of the mods.
    Check,
    Skins,
    /// The Play page's battles, photographed by the game (`crate::scenes`).
    Scenes,
    /// The launcher's own.
    Update,
}

/// How it stands with it.
#[derive(Clone, Debug, PartialEq)]
enum At {
    /// It goes on: how far it has come (None: no telling), and what it is at.
    Working(Option<f32>, String),
    /// It waits for those before it.
    Waiting,
    /// Ready: it goes in once the game has closed.
    Ready,
    /// In, as the mod `id`.
    In { id: String, units: usize, maps: usize },
    Failed(String),
}

/// One of what was asked for since nothing was under way.
#[derive(Clone, Debug)]
struct Load {
    key: Key,
    /// How much of the work it is: in megabytes, or what takes about as long.
    weight: f32,
    /// How far it had come when last looked at; whether it can tell.
    share: f32,
    tells: bool,
    /// Since when it has been here, and since when it has been over (egui's time), if it is.
    since: f64,
    over: Option<f64>,
    /// It took the place of a copy that was there.
    updated: bool,
}

/// The tray, and what was asked for since nothing was under way.
#[derive(Debug, Default)]
pub(crate) struct Tray {
    loads: Vec<Load>,
    open: bool,
    /// It came up by itself: it goes by itself too.
    by_itself: bool,
    /// It is to be seen, up or on its way.
    showing: bool,
    /// Where it is, and its chip.
    at: Option<Rect>,
    chip: Option<(Id, Rect)>,
    /// Opened with the keys: its first row takes them, and the chip gets them back.
    keys: bool,
    focus: bool,
    /// Since when the chip has been there (egui's time).
    since: f64,
    /// The mods that waited for the game to close; and those that came in while it was played, for the player
    /// to be told of once it is over: their ids, and what there is to tell of each besides.
    waited: Vec<String>,
    arrived: Vec<(String, Vec<String>)>,
    /// What is on it came in while they fought.
    fought: bool,
    /// The pages' own work seen, and since when: told of once it is [`WORTH`] it.
    brief: Vec<(Key, f64)>,
}

impl Tray {
    fn rise(&mut self) {
        (self.open, self.by_itself, self.keys, self.focus) = (true, true, false, false);
    }

    /// Whether it is up: what becomes of what is on it is told there.
    pub(crate) fn tells(&self) -> bool { self.open }

    /// Where it stands, and how many rows are on it (tests).
    #[cfg(test)]
    pub(crate) fn place(&self) -> Option<Rect> { self.at.filter(|_| self.open) }
    #[cfg(test)]
    pub(crate) fn rows(&self) -> usize { self.loads.len() }
    #[cfg(test)]
    pub(crate) fn put_away(&mut self) { self.open = false; }

    /// How far all of it has come (0 to 1), by how much work each is; None where none of it can tell. (Of one
    /// that goes on alone, how far that has, as its row says: the chip has its name.)
    pub(crate) fn share(&self) -> Option<f32> {
        let mut going = self.loads.iter().filter(|load| load.over.is_none());
        if let (Some(one), None) = (going.next(), going.next()) { return one.tells.then_some(one.share); }
        if !self.loads.iter().any(|load| load.tells && load.over.is_none()) { return None; }
        let (done, all) = self.loads.iter().fold((0.0, 0.0), |(done, all), load| (done + load.weight * load.share, all + load.weight));
        Some(done / all.max(0.001))
    }

    /// How many of it still go on.
    fn going(&self) -> usize { self.loads.iter().filter(|load| load.over.is_none()).count() }

    /// The mod asked for as `key` took the place of a copy that was there.
    pub(crate) fn updated(&mut self, key: &str) {
        if let Some(load) = self.loads.iter_mut().find(|load| matches!(&load.key, Key::Mod(id) if id == key)) { load.updated = true; }
    }
}

/// What is said beside the footer's bar, and how wide that is.
struct ChipSays {
    words: String,
    text: std::sync::Arc<egui::Galley>,
    share: Option<f32>,
    percent: Option<std::sync::Arc<egui::Galley>>,
    working: bool,
    failed: bool,
    width: f32,
}

/// What was asked of a row.
enum Asked {
    Do(Action),
    /// Given up, or put away.
    Away(Key),
    /// Its page, or its card on it.
    Show(Key),
}

impl LauncherApp {
    /// What is under way now, each kind in the order it was asked for.
    fn under_way(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = self.drops.iter().map(|look| Key::File(look.path().to_path_buf())).collect();
        let mut mods: Vec<(u64, &String)> = self.installer.stages.iter().filter(|(_, stage)| stage.active()).map(|(id, _)| (self.installer.turn(id), id)).collect();
        mods.sort();
        keys.extend(mods.into_iter().map(|(_, id)| Key::Mod(id.clone())));
        keys.extend([Key::Maps, Key::Supcom(Tab::Maps), Key::Supcom(Tab::Factions), Key::Supcom(Tab::Music), Key::Supcom(Tab::Menus), Key::Check, Key::Skins, Key::Scenes, Key::Update]
            .into_iter().filter(|key| self.stands(key).is_some()));
        keys
    }

    /// How it stands with `key`; None once there is nothing to it any more.
    fn stands(&self, key: &Key) -> Option<At> {
        let count = |what: &str, at: usize, all: usize| if what.is_empty() { tf("{n} of {count}", &[("n", &at), ("count", &all)]) }
            else { tf("{what} · {n} of {count}", &[("what", &what), ("n", &at), ("count", &all)]) };
        Some(match key {
            Key::Mod(id) => match self.installer.stages.get(id)? {
                Stage::Queued => At::Waiting,
                Stage::Waiting => At::Ready,
                Stage::Done { units, maps, id } => At::In { id: id.clone(), units: *units, maps: *maps },
                Stage::Failed(why) => At::Failed(why.clone()),
                Stage::Cancelled | Stage::Asked => return None,
                stage => { let (share, words) = getmods::stage_progress(stage, self.installer.own(id)); At::Working(share, words) }
            },
            Key::File(path) => {
                self.drops.iter().find(|look| look.path() == path)?;
                At::Working(None, t("LOOKING INSIDE…").to_string())
            }
            Key::Maps => At::Working(None, t(self.maps.status()?).to_string()),
            Key::Supcom(tab) => {
                let progress = match tab {
                    Tab::Maps => self.supcom.importing().then_some(&self.supcom.progress),
                    Tab::Factions => self.supcom.factions.importing().then_some(&self.supcom.factions.progress),
                    Tab::Music => self.supcom.music.importing().then_some(&self.supcom.music.progress),
                    Tab::Menus => self.supcom.menus.importing().then_some(&self.supcom.menus.progress),
                }?.lock().ok()?.clone();
                At::Working(progress.fraction(), if progress.total > 0 { count(&progress.current, progress.number(), progress.total) } else { progress.current.clone() })
            }
            // (Only while there is something to check: at most starts the kept checks are compared with the mods
            // as they are, in seconds, and hold.)
            Key::Check => {
                let held = self.game_running() || self.installer.busy() || self.maps.busy() || self.supcom.any_importing();
                if held || !self.mod_validation.checking() { return None; }
                let name = self.mod_validation.at().map(|id| self.mod_name(id)).unwrap_or_default();
                At::Working(self.mod_validation.fraction(), match self.mod_validation.round() { (_, 0 | 1) => name, (at, all) => count(&name, at, all) })
            }
            Key::Skins => At::Working(None, t(self.skins.status()?).to_string()),
            Key::Scenes => {
                let (at, all) = self.scenes.under_way()?;
                At::Working(Some(at as f32 / all.max(1) as f32), count("", at, all))
            }
            Key::Update => match &self.download.as_ref()?.step {
                Step::Downloading { got, total, since } => {
                    let stage = Stage::Downloading { got: *got, total: *total, since: *since };
                    At::Working((*total > 0).then(|| (*got as f64 / *total as f64).clamp(0.0, 1.0) as f32), getmods::stage_progress(&stage, false).1)
                }
                Step::Checking => At::Working(Some(1.0), t("CHECKING THE DOWNLOAD…").to_string()),
                // (A setup that did not start, Windows' question answered no, waits for INSTALL NOW, as one put
                // off till later does: the update's own chip says so.)
                Step::Ready(_) if self.update_go => At::Working(Some(1.0), t("STARTING THE UPDATE…").to_string()),
                Step::Ready(_) | Step::Failed(_) => return None,
            },
        })
    }

    /// About how much of the work `key` is, in megabytes.
    fn weight(&self, key: &Key) -> f32 {
        let megabytes = |bytes: u64| bytes as f32 / (1024.0 * 1024.0);
        match key {
            // (From the player's own disk it is unpacked alone.)
            Key::Mod(id) => match self.installer.from.get(id) {
                Some(file) => std::fs::metadata(file).map_or(6.0, |file| megabytes(file.len()) * 0.2),
                None => crate::catalogue::get(id).and_then(|entry| entry.file).map_or(6.0, |file| megabytes(file.bytes)),
            }.max(3.0),
            Key::File(_) => 1.0,
            Key::Skins => 2.0,
            Key::Maps | Key::Check | Key::Scenes => 6.0,
            Key::Supcom(_) => 60.0,
            Key::Update => 48.0,
        }
    }

    /// What it is called.
    fn load_name(&self, key: &Key) -> String {
        match key {
            Key::Mod(id) => self.install_name(id),
            Key::File(path) => path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned()),
            Key::Maps => t("MAPS").to_string(),
            Key::Supcom(tab) => t(match tab {
                Tab::Maps => n("SUPREME COMMANDER MAPS"),
                Tab::Factions => n("SUPREME COMMANDER FACTIONS"),
                Tab::Music => n("SUPREME COMMANDER MUSIC"),
                Tab::Menus => n("SUPREME COMMANDER MENUS"),
            }).to_string(),
            Key::Check => t("Checking your mods").to_string(),
            Key::Skins => t("SKINS").to_string(),
            Key::Scenes => t("BATTLE PICTURES").to_string(),
            Key::Update => format!("TA Reborn {}", self.download.as_ref().map_or("", |download| download.version.as_str())).trim_end().to_string(),
        }
    }

    /// Once a frame, whether the window is seen or not: what is under way taken in, the tray up where that has
    /// no other place to be seen, and the player told of what came in while they fought.
    pub(crate) fn tray_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // (One that waited for the game and did not come after all is waited for no more: asked for again, with no
        // game played, it is told of as any other.)
        self.tray.waited.retain(|id| !matches!(self.installer.stages.get(id), None | Some(Stage::Failed(_) | Stage::Cancelled | Stage::Asked)));
        let going = self.tray.going() > 0;
        let mut rise = false;
        let (mut brief, mut again) = (Vec::new(), Vec::new());
        for key in self.under_way() {
            if let Key::Mod(id) = &key && self.installer.stages.get(id) == Some(&Stage::Waiting) && !self.tray.waited.contains(id) { self.tray.waited.push(id.clone()); }
            if let Some(load) = self.tray.loads.iter_mut().find(|load| load.key == key) {
                // (Asked for again.)
                if load.over.take().is_some() { again.push(key); }
                continue;
            }
            if matches!(key, Key::Maps | Key::Skins) {
                let since = self.tray.brief.iter().find(|(seen, _)| *seen == key).map_or(now, |(_, since)| *since);
                if now - since < WORTH {
                    ctx.request_repaint_after(Duration::from_secs_f64(WORTH - (now - since)));
                    brief.push((key, since));
                    continue;
                }
            }
            rise |= match &key { Key::File(_) => true, Key::Mod(id) => self.installer.packages.contains_key(id), _ => false };
            let load = Load { weight: self.weight(&key), share: 0.0, tells: false, since: now, over: None, updated: false, key };
            // (A file that was looked into goes on as the mod it holds: in its place.)
            let file = match &load.key { Key::Mod(id) => self.installer.from.get(id).cloned().map(Key::File), _ => None };
            match file.and_then(|file| self.tray.loads.iter_mut().find(|load| load.key == file)) {
                Some(was) => *was = Load { since: was.since, ..load },
                None => self.tray.loads.push(load),
            }
            if !going { self.tray.since = now; }
        }
        self.tray.brief = brief;
        for key in again {
            let weight = self.weight(&key);
            if let Some(load) = self.tray.loads.iter_mut().find(|load| load.key == key) { (load.weight, load.share, load.updated) = (weight, 0.0, false); }
        }
        let mut loads = std::mem::take(&mut self.tray.loads);
        loads.retain_mut(|load| {
            match self.stands(&load.key) {
                None => return false,
                Some(At::Working(share, _)) => { load.tells = share.is_some(); if let Some(share) = share { load.share = share; } }
                Some(At::Waiting) => (load.share, load.tells) = (0.0, true),
                Some(At::Ready) => (load.share, load.tells) = (1.0, true),
                // (One that failed is no part of what is to come.)
                Some(stands @ (At::In { .. } | At::Failed(_))) => {
                    (load.share, load.tells) = (if matches!(stands, At::In { .. }) { 1.0 } else { 0.0 }, true);
                    if load.share == 0.0 { load.weight = 0.0; }
                    load.over.get_or_insert(now);
                }
            }
            true
        });
        self.tray.loads = loads;
        if rise && !self.tray.open && !self.dialog_open() {
            self.tray.rise();
            ta_ui::sound::play(ctx, UiSound::Panel);
            ctx.request_repaint();
        }
        self.tell_arrivals(ctx);
        // (Closed, what is over has been told of in a notice, or was seen here. What came in while the game
        // was played waits for its end.)
        if self.tray.loads.is_empty() { (self.tray.open, self.tray.fought) = (false, false); }
        else if !self.tray.open && !self.tray.showing && self.tray.going() == 0 && self.tray.arrived.is_empty() {
            self.put_failed_away();
            self.tray.loads.clear();
            self.tray.fought = false;
        }
    }

    /// The installs of the player's own files that failed, and were told of, forgotten: they have no card to be
    /// told on. (A mod of the library's says so on its card.)
    fn put_failed_away(&mut self) {
        for load in &self.tray.loads {
            if let Key::Mod(id) = &load.key && load.over.is_some() && self.installer.packages.contains_key(id) && matches!(self.installer.stages.get(id), Some(Stage::Failed(_))) {
                self.installer.stages.remove(id);
                self.installer.packages.remove(id);
            }
        }
    }

    /// A mod that came in while the game was played, or waited for its end (`key`: as it was asked for): kept to
    /// tell of once it is over, with what there is to say `besides`. False where no game was played: it is told
    /// of now.
    pub(crate) fn came_in_while_playing(&mut self, key: &str, id: &str, besides: &[String]) -> bool {
        let waited = self.tray.waited.iter().position(|waited| waited == key).map(|at| self.tray.waited.remove(at)).is_some();
        if !waited && !self.game_running() { return false; }
        self.tray.arrived.push((id.to_string(), besides.to_vec()));
        true
    }

    /// The game over, and what waited for that in: the one mod that came in meanwhile told of, PLAY beside it;
    /// several, on the tray.
    fn tell_arrivals(&mut self, ctx: &egui::Context) {
        if self.tray.arrived.is_empty() || self.game_running() || self.installer.stages.values().any(|stage| *stage == Stage::Waiting) { return; }
        let arrived = std::mem::take(&mut self.tray.arrived);
        let there: Vec<&(String, Vec<String>)> = arrived.iter().filter(|(id, _)| self.mods.get(id).is_some()).collect();
        if let [(id, besides)] = there.as_slice() {
            let text = tf("{name} arrived while you were fighting.", &[("name", &self.mod_name(id))]);
            let text = std::iter::once(text).chain(besides.iter().cloned()).collect::<Vec<_>>().join("\n");
            if self.play_held(id).is_none() { self.notify_with(text, GREEN, n("PLAY"), Action::PlayMod(id.clone())); }
            else { self.notify_with(text, GREEN, n("SHOW"), Action::ShowMod(id.clone())); }
        } else if !there.is_empty() {
            let said: Vec<String> = there.iter().filter(|(_, besides)| !besides.is_empty()).map(|(id, besides)| format!("{}\n{}", self.mod_name(id), besides.join("\n"))).collect();
            for text in said { self.notify(text, WARN); }
            // (It stays until the player has seen to it.)
            (self.tray.open, self.tray.by_itself, self.tray.keys, self.tray.fought) = (true, false, false, true);
            ta_ui::sound::play(ctx, UiSound::Done);
        }
        ctx.request_repaint();
    }

    /// Whether anything is under way for the footer to tell of.
    pub(crate) fn has_loads(&self) -> bool { self.tray.going() > 0 || self.tray.showing }

    /// What the footer says of all that is under way, in at most `most` across. None with nothing under way.
    fn chip_says(&self, ui: &Ui, most: f32) -> Option<ChipSays> {
        if !self.has_loads() { return None; }
        let going: Vec<Load> = self.tray.loads.iter().filter(|load| load.over.is_none()).cloned().collect();
        let failed = going.is_empty() && self.tray.loads.iter().any(|load| matches!(self.stands(&load.key), Some(At::Failed(_))));
        let words = match going.as_slice() {
            [] if failed => t("INSTALL FAILED").to_string(),
            [] => t("ALL IN").to_string(),
            [Load { key: Key::Check, .. }] => t("VALIDATING MODS…").to_string(),
            [Load { key: Key::Update, .. }] => tf("UPDATING TO v{version}", &[("version", &self.download.as_ref().map_or("", |download| download.version.as_str()))]),
            [Load { key: Key::Maps, .. }] => t(self.maps.status().unwrap_or("MAPS")).to_string(),
            [Load { key: Key::Skins, .. }] => t(self.skins.status().unwrap_or("SKINS")).to_string(),
            [one] => self.load_name(&one.key),
            many => tf("{n} UNDER WAY", &[("n", &many.len())]),
        };
        let share = self.tray.share();
        let ready = !going.is_empty() && going.iter().all(|load| self.stands(&load.key) == Some(At::Ready));
        let working = !going.is_empty() && !ready;
        let percent = share.filter(|_| working).map(|share| widgets::galley(ui, RichText::new(format!("{:.0}%", (share * 100.0).floor())).font(value(13.0))));

        // (The figure and the arrow after them.)
        let around = percent.as_ref().map_or(0.0, |percent| percent.size().x + 9.0) + CHIP_ARROW;
        let text = widgets::fitted_galley(ui, |size| RichText::new(&words).font(strong(size)), 12.5, (most - around).clamp(30.0, CHIP_WORDS), 0.84);
        let width = (around + text.size().x).ceil();
        Some(ChipSays { words, text, share, percent, working, failed, width })
    }

    /// How wide the footer's words for it are where they have all the room they want; 0 with nothing under way.
    pub(crate) fn tray_chip_width(&self, ui: &Ui) -> f32 { self.chip_says(ui, f32::INFINITY).map_or(0.0, |says| says.width) }

    /// The footer's `bar` of lights with all that is under way (where there is room for one), and in `room` beside it what
    /// that is: one thing by its name, several by how many, and the whole queue's figure. It opens the tray, and closes
    /// it. Where its words end.
    pub(crate) fn tray_chip(&mut self, ui: &mut Ui, bar: Option<Rect>, room: Rect) -> f32 {
        let Some(ChipSays { words, text, share, percent, working, failed, width }) = self.chip_says(ui, room.width()) else { self.tray.chip = None; return room.min.x };
        let ctx = ui.ctx().clone();
        let said = Rect::from_min_size(pos2(room.min.x, room.center().y - 12.0), vec2(width, 24.0));
        let rect = bar.map_or(said, |bar| bar.union(said));
        let response = ui.interact(rect, Id::new("launcher_tray_chip"), Sense::click());
        let spoken = match &percent { Some(percent) => format!("{words} · {}", percent.text()), None => words.clone() };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &spoken));
        ctx.accesskit_node_builder(response.id, |node| node.set_expanded(self.tray.open));
        if ui.is_rect_visible(rect) {
            if let Some(bar) = bar { ta_ui::progress::great(ui.painter(), bar, if working { share } else { Some(1.0) }, ta_ui::progress::Burn::Working); }
            // (They come up as the first of it is asked for.)
            let come = if motion::reduced(&ctx) { 1.0 } else { motion::out_cubic(motion::progress(ui.input(|i| i.time), self.tray.since, 0.3)) };
            if come < 1.0 { ctx.request_repaint(); }
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(come);
            let hot = response.hovered() || response.has_focus() || self.tray.open;
            let ink = if failed { RED } else if hot { CREAM_BRIGHT } else { CREAM };
            let mut x = said.min.x;
            let middle = said.center().y;
            let mut say = |galley: &std::sync::Arc<egui::Galley>, ink: Color32| {
                metal::outlined(&painter, pos2(x, middle - galley.size().y / 2.0).round(), galley.clone(), ink);
                x += galley.size().x + 9.0;
            };
            say(&text, ink);
            if let Some(percent) = &percent { say(percent, LIVE_BRIGHT); }
            // (Which way the tray goes.)
            widgets::paint_glyph(&painter, if self.tray.open { Glyph::Down } else { Glyph::Up }, pos2(x + 3.0, middle), 0.8, if hot { CREAM_BRIGHT } else { STEEL_DIM });
            widgets::focus_ring(ui, &response, rect.expand(1.0));
        }
        self.tray.chip = Some((response.id, rect));
        let lines: Vec<String> = if self.tray.open { Vec::new() } else { self.tray.loads.iter().map(|load| self.load_line(load)).collect() };
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let response = if lines.is_empty() { response } else { response.hover_tip(lines.join("\n")) };
        if response.clicked() {
            let keys = response.has_focus() && !response.clicked_by(egui::PointerButton::Primary);
            if self.tray.open { self.close_tray(&ctx); }
            else {
                (self.tray.open, self.tray.by_itself, self.tray.keys, self.tray.focus) = (true, false, keys, keys);
                ta_ui::sound::play(&ctx, UiSound::Panel);
            }
            ctx.request_repaint();
        }
        said.max.x
    }

    /// One of them in a line: its name and how far it has come.
    fn load_line(&self, load: &Load) -> String {
        let name = self.load_name(&load.key);
        match self.stands(&load.key) {
            Some(At::Working(Some(share), _)) => format!("{name} · {:.0}%", (share * 100.0).floor()),
            Some(At::Working(None, words)) if !words.is_empty() => format!("{name} · {words}"),
            Some(At::Failed(_)) => format!("{name} · {}", t("INSTALL FAILED")),
            _ => name,
        }
    }

    /// Puts the tray away; the keys go back to its chip where they opened it.
    fn close_tray(&mut self, ctx: &egui::Context) {
        if !self.tray.open { return; }
        self.tray.open = false;
        if self.tray.keys && let Some((chip, _)) = self.tray.chip { ctx.memory_mut(|memory| memory.request_focus(chip)); }
        self.put_failed_away();
        ctx.request_repaint();
    }

    /// Escape puts the tray away before it does anything else, but for a dialog, or a field being typed in.
    pub(crate) fn tray_keys(&mut self, ctx: &egui::Context) {
        if self.tray.open && !self.modal_open(ctx) && !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            ta_ui::sound::play(ctx, UiSound::Back);
            self.close_tray(ctx);
        }
    }

    /// The tray, where it is up: its foot on the `floor`, just over the footer's bar, its left side at `left`.
    pub(crate) fn tray_ui(&mut self, ctx: &egui::Context, left: f32, floor: f32) {
        let id = Id::new("launcher_tray");
        let up = motion::glide(ctx, id, if self.tray.open { 1.0 } else { 0.0 }, 0.26);
        let was = std::mem::replace(&mut self.tray.showing, up > 0.0);
        if !self.tray.showing { self.tray.at = None; return; }
        // (What stands in its rows: the hangar the mods wait in, their own pictures and the catalogue's.)
        self.hangar.poll(ctx);
        self.mod_media.get_mut().poll(ctx);
        self.media.start(self.store.dir().join("cache").join("moddb"), self.offline);
        if self.media.poll(ctx) { ctx.request_repaint(); }

        let loads = self.tray.loads.clone();
        let screen = ctx.content_rect();
        let foot = self.tray_foot();
        let under = if foot.is_some() { FOOT } else { SIDE };
        let width = WIDTH.min(screen.max.x - left - 8.0).max(1.0);
        let heights = self.row_heights(ctx, &loads, width - 2.0 * EDGE);
        let list = heights.iter().sum::<f32>() + GAP * heights.len().saturating_sub(1) as f32;
        let shown = list.min((screen.height() * MOST - HEAD - under).max(ROW)).round();
        // (Taller as more is asked for, shorter as it goes; as it comes up, as tall as it is.)
        let tall = id.with("tall");
        if !was { motion::glide_at(ctx, tall, HEAD + shown + under); }
        let tall = motion::glide(ctx, tall, HEAD + shown + under, 0.18);
        let size = vec2(width, tall);
        let rect = Rect::from_min_size(pos2(left, floor - size.y + (1.0 - up) * 18.0), size);
        self.tray.at = Some(rect);
        let lone = loads.iter().filter(|load| matches!(self.stands(&load.key), Some(At::In { .. }))).count() < 2;
        let mut asked = None;
        egui::Area::new(id).order(Order::Middle).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(up);
            ui.allocate_space(rect.size());
            self.tray_plate(ui, rect);
            if let Some(words) = &foot {
                let line = Rect::from_min_max(pos2(rect.min.x + SIDE, rect.max.y - FOOT), pos2(rect.max.x - SIDE, rect.max.y));
                ui.painter().add(metal::seam(line.x_range(), line.min.y + 7.0));
                let middle = line.min.y + 7.0 + (line.height() - 7.0) * 0.5;
                widgets::paint_glyph(ui.painter(), Glyph::Play, pos2(line.min.x + 7.0, middle), 0.5, LIVE);
                let words = widgets::fitted_galley(ui, |size| RichText::new(words).font(body(size)).color(STEEL), 11.5, line.width() - 20.0, 0.86);
                ui.painter().galley(pos2(line.min.x + 19.0, middle - words.size().y * 0.5), words, STEEL);
            }
            let rows = Rect::from_min_size(rect.min + vec2(EDGE, HEAD), vec2(rect.width() - 2.0 * EDGE, shown.max(1.0)));
            let mut inner = ui.new_child(UiBuilder::new().id_salt("tray_rows").max_rect(rows));
            inner.set_clip_rect(ui.clip_rect().intersect(rect.shrink2(vec2(EDGE, 0.0))));
            egui::ScrollArea::vertical().id_salt("tray_scroll").auto_shrink([false, false]).max_height(shown).show(&mut inner, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut before: Option<&Key> = None;
                for (at, (load, tall)) in loads.iter().zip(&heights).enumerate() {
                    if at > 0 {
                        let (seam, _) = ui.allocate_exact_size(vec2(ui.available_width(), GAP), Sense::hover());
                        ui.painter().add(metal::seam(seam.x_range(), seam.min.y));
                    }
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), *tall), Sense::hover());
                    let focus = at == 0 && std::mem::take(&mut self.tray.focus);
                    if let Some(what) = self.tray_row(ui, row, load, before, lone, focus) { asked = Some(what); }
                    if load.over.is_none() { before = Some(&load.key); }
                }
            });
            // Painted words are nothing to a screen reader: the tray by its name, its rows in it.
            ui.ctx().accesskit_node_builder(id, |node| { node.set_role(egui::accesskit::Role::Group); node.set_label(t("UNDER WAY")); });
        });
        if let Some(asked) = asked { self.tray_asked(ctx, asked); }

        // It goes as it is clicked away from (what was clicked is done all the same); and, come up by itself, a
        // few seconds after all of it is in, unless it is looked at.
        if !self.tray.open || self.dialog_open() { return; }
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
        if pressed.is_some_and(|at| !rect.contains(at) && !self.tray.chip.is_some_and(|(_, chip)| chip.contains(at))) { self.close_tray(ctx); return; }
        // (The check of what came in is no reason to stay.)
        let last = loads.iter().filter(|load| load.key != Key::Check).map(|load| load.over).collect::<Option<Vec<f64>>>().and_then(|over| over.into_iter().reduce(f64::max));
        let failed = loads.iter().any(|load| matches!(self.stands(&load.key), Some(At::Failed(_))));
        if self.tray.by_itself && !failed && let Some(last) = last {
            let left = last + STAYS - ctx.input(|i| i.time);
            if ctx.pointer_hover_pos().is_some_and(|at| rect.contains(at)) { ctx.request_repaint_after(Duration::from_millis(500)); }
            else if left <= 0.0 { self.close_tray(ctx); }
            else { ctx.request_repaint_after(Duration::from_secs_f64(left)); }
        }
    }

    /// Why the install of a row `width` across failed, as it is set there, and whether TRY AGAIN stands under that:
    /// beside it there is room for a line or two of it.
    fn why_it_failed(&self, ui: &Ui, key: &Key, why: &str, width: f32) -> (std::sync::Arc<egui::Galley>, bool) {
        // (Its picture before them, and the cross that puts it away after.)
        let room = width - (PICTURE_AT + PICTURE.x + 12.0) - (10.0 + 26.0 + 8.0);
        let set = |room: f32| lines(ui, why, body(11.5), room, WHY);
        if !matches!(key, Key::Mod(id) if self.install_again(id).is_some()) { return (set(room), false); }
        let beside = set(room - ActionButton::secondary(n("TRY AGAIN")).height(ASKED).width_in(ui) - 8.0);
        if beside.rows.len() <= 2 { (beside, false) } else { (set(room), true) }
    }

    /// How tall each of the rows is, `width` across: one that failed as tall as why takes, with what can be done
    /// about it.
    fn row_heights(&self, ctx: &egui::Context, loads: &[Load], width: f32) -> Vec<f32> {
        let mut measure = None;
        loads.iter().map(|load| {
            let Some(At::Failed(why)) = self.stands(&load.key) else { return ROW };
            let ui: &Ui = measure.get_or_insert_with(|| Ui::new(ctx.clone(), Id::new("launcher_tray_measure"), UiBuilder::new().max_rect(ctx.content_rect()).invisible()));
            let (why, under) = self.why_it_failed(ui, &load.key, &why, width);
            let name = lines(ui, "M", strong(14.0), width, 1);
            (name.size().y + LINES + why.size().y + if under { UNDER + ASKED } else { 0.0 } + 16.0).max(ROW).round()
        }).collect()
    }

    /// The plate the rows stand on, and its heading: what it is, and how long all of it takes still.
    fn tray_plate(&self, ui: &Ui, rect: Rect) {
        let ctx = ui.ctx();
        let painter = ui.painter();
        painter.add(egui::Shadow { offset: [0, 6], blur: 26, spread: 2, color: Color32::from_black_alpha(215) }.as_shape(rect, CornerRadius::ZERO));
        painter.add(metal::riveted_plate(ctx, rect, PANEL, 0.0));
        let going = self.tray.going();
        let failed = self.tray.loads.iter().any(|load| matches!(self.stands(&load.key), Some(At::Failed(_))));
        let title = if self.tray.fought { n("ARRIVED WHILE YOU WERE FIGHTING") } else if going > 0 { n("UNDER WAY") } else if failed { n("INSTALL FAILED") } else { n("ALL IN") };
        widgets::card_title_at(ui, painter, rect.min + vec2(SIDE, 12.0), title);
        painter.add(metal::seam((rect.min.x + EDGE..=rect.max.x - EDGE).into(), rect.min.y + HEAD - 1.0));
        if let Some(left) = self.time_left_in_all() {
            let left = widgets::galley(ui, RichText::new(left).font(strong(11.5)).color(CREAM));
            ui.painter().galley(pos2(rect.max.x - SIDE - left.size().x, rect.min.y + 13.0), left, CREAM);
        }
    }

    /// How long the downloads asked for take still, all of them, as fast as they come now; None where something
    /// else is under way, or nobody can tell yet, or it is the one whose own row says it.
    fn time_left_in_all(&self) -> Option<String> {
        if self.tray.going() < 2 { return None; }
        let (mut bytes, mut speed) = (0.0f64, None);
        for load in self.tray.loads.iter().filter(|load| load.over.is_none()) {
            let Key::Mod(id) = &load.key else { return None };
            match self.installer.stages.get(id)? {
                Stage::Downloading { got, total, since } => {
                    let gone = since.elapsed().as_secs_f64();
                    if *got == 0 || gone < 1.0 { return None; }
                    bytes += total.saturating_sub(*got) as f64;
                    speed = Some(*got as f64 / gone);
                }
                Stage::Queued if !self.installer.own(id) => bytes += crate::catalogue::get(id)?.file?.bytes as f64,
                Stage::Queued | Stage::Waiting => {}
                _ => return None,
            }
        }
        speed.map(|speed| getmods::time_left((bytes / speed) as f32))
    }

    /// The line at its foot while mods come in: that one can play meanwhile; or that what is ready waits for the
    /// game to close.
    fn tray_foot(&self) -> Option<String> {
        let coming = |load: &&Load| load.over.is_none() && matches!(load.key, Key::Mod(_));
        if self.detection.install().is_none() || !self.tray.loads.iter().any(|load| coming(&load)) { return None; }
        if self.tray.loads.iter().filter(coming).any(|load| self.stands(&load.key) == Some(At::Ready)) {
            return Some(t("The game is running: what is ready goes in when it closes.").to_string());
        }
        (!self.game_running()).then(|| t("You can play meanwhile: downloads go on while the game runs.").to_string())
    }

    /// A row, at `rect`: what was asked of it. `before`: what it waits for, if it waits; `lone`: no other mod
    /// came in; `focus`: the keys are to be on it.
    fn tray_row(&self, ui: &mut Ui, rect: Rect, load: &Load, before: Option<&Key>, lone: bool, mut focus: bool) -> Option<Asked> {
        let stands = self.stands(&load.key)?;
        let id = Id::new(("tray_row", format!("{:?}", load.key)));
        // (It comes in as it is asked for.)
        let come = if motion::reduced(ui.ctx()) { 1.0 } else { motion::out_cubic(motion::progress(ui.input(|i| i.time), load.since, 0.25)) };
        if come < 1.0 { ui.ctx().request_repaint(); }
        // (Its controls are its own, whatever rows are over it: the keys stay on them as one goes.)
        let ui = &mut ui.new_child(UiBuilder::new().id(id.with("row")).max_rect(rect));
        ui.multiply_opacity(come);
        let shows = self.load_shows(&load.key, &stands);
        // (In, it goes by its own name, whatever its file was called.)
        let name = &match &stands { At::In { id, .. } => self.mod_name(id), _ => self.load_name(&load.key) };
        let (line, ink) = self.load_words(load, &stands, before);
        let percent = match &stands { At::Working(Some(share), _) => Some(format!("{:.0}%", (share * 100.0).floor())), _ => None };
        let response = ui.interact(rect, id, if shows { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(if shows { WidgetType::Button } else { WidgetType::Label }, true, [Some(name.as_str()), Some(line.as_str()), percent.as_deref()].into_iter().flatten().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(", ")));
        if shows && std::mem::take(&mut focus) { response.request_focus(); }
        widgets::reveal_focus(ui, &response);

        // Green under the pointer; a red edge on what went wrong.
        let lit = if shows { screen::heat(ui, &response) } else { 0.0 };
        if lit > 0.0 { ui.painter().add(screen::wash(rect, lit)); }
        if matches!(stands, At::Failed(_)) { ui.painter().rect_filled(rect.with_max_x(rect.min.x + 3.0), CornerRadius::ZERO, RED); }

        // Its picture, built as far as it has come.
        let frame = Rect::from_min_size(pos2(rect.min.x + PICTURE_AT, (rect.center().y - PICTURE.y * 0.5).round()), PICTURE);
        self.load_picture(ui, frame, load, &stands);
        ui.painter().rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, metal::STEEL_EDGE), StrokeKind::Outside);

        // What can be done with it, at its right. (The keys go to the first of it where the row leads nowhere.)
        let failed = match &stands { At::Failed(why) => Some(self.why_it_failed(ui, &load.key, why, rect.width())), _ => None };
        let (mut asked, mut again_under) = (None, None);
        let mut right = rect.max.x - 10.0;
        let mut cross = |ui: &mut Ui, right: &mut f32, tip: &str| {
            let at = Rect::from_min_size(pos2(*right - 26.0, rect.center().y - 13.0), vec2(26.0, 26.0));
            *right -= 26.0 + 8.0;
            let cross = widgets::icon_button(&mut ui.new_child(UiBuilder::new().max_rect(at).id_salt("cross")), Glyph::Close, true);
            // (Not "Close", its mark's name: what it does, and to what.)
            cross.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{tip}: {name}")));
            let cross = cross.hover_tip(tip);
            if std::mem::take(&mut focus) { cross.request_focus(); }
            cross.clicked()
        };
        let button = |ui: &mut Ui, right: &mut f32, label: &str, main: bool, held: Option<&str>| {
            let at = Rect::from_min_max(pos2(frame.max.x, rect.min.y), pos2(*right, rect.max.y));
            let button = if main { ActionButton::primary(label) } else { ActionButton::secondary(label) };
            let button = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::right_to_left(Align::Center)).id_salt(label)).add_enabled(held.is_none(), button.height(ASKED));
            *right = button.rect.min.x - 8.0;
            match held { Some(why) => button.disabled_tip(why), None => button }.clicked()
        };
        match &stands {
            At::In { id, .. } => {
                let held = self.play_held(id);
                if button(ui, &mut right, n("PLAY"), lone, held.as_deref()) { asked = Some(Asked::Do(Action::PlayMod(id.clone()))); }
            }
            At::Failed(_) => {
                if cross(ui, &mut right, t("Dismiss")) { asked = Some(Asked::Away(load.key.clone())); }
                if let Key::Mod(id) = &load.key && let Some((again, held)) = self.install_again(id) {
                    if failed.as_ref().is_some_and(|(_, under)| *under) { again_under = Some((again, held)); }
                    else if button(ui, &mut right, n("TRY AGAIN"), false, held) { asked = Some(Asked::Do(again)); }
                }
            }
            _ if matches!(load.key, Key::Mod(_) | Key::File(_)) || load.key == Key::Update && !self.update_go => {
                if cross(ui, &mut right, t("Cancel")) { asked = Some(Asked::Away(load.key.clone())); }
            }
            _ => {}
        }

        // Its name, how far it has come, what it is at, and the rail.
        let left = frame.max.x + 12.0;
        let room = (right - left).max(1.0);
        let percent = percent.map(|percent| widgets::galley(ui, RichText::new(percent).font(strong(12.5)).color(CREAM_BRIGHT)));
        let name_room = room - percent.as_ref().map_or(0.0, |percent| percent.size().x + 8.0);
        let name = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).color(TEXT_BRIGHT), 14.0, name_room, 0.86);
        let rail = matches!(&stands, At::Working(..));
        // (A state in capitals is lettered as such; what counts, or tells, in the page's own words.)
        let state = !line.contains(|c: char| c.is_lowercase() || c.is_ascii_digit()) && line.contains(char::is_uppercase);
        let words = match failed { Some((why, _)) => why, None => lines(ui, &line, if state { strong(10.0) } else { body(11.5) }, room, 1) };
        let down = (name.size().y + LINES).max(screen::clear_of(&name, &words));
        let tall = down + words.size().y + if rail { 6.0 + 9.0 } else if again_under.is_some() { UNDER + ASKED } else { 0.0 };
        let top = (rect.center().y - tall * 0.5).round();
        let painter = ui.painter();
        metal::embossed(painter, pos2(left, top), name.clone(), TEXT_BRIGHT);
        if let Some(percent) = percent { painter.galley(pos2(left + room - percent.size().x, top + 1.0), percent, CREAM_BRIGHT); }
        let under = top + down;
        let cut = words.elided;
        painter.galley(pos2(left, under), words.clone(), ink);
        if rail && let At::Working(share, _) = &stands {
            let y = under + words.size().y + 6.0;
            ta_ui::progress::paint(ui, Rect::from_min_max(pos2(left, y), pos2(left + room, y + 9.0)), *share, true);
        }
        if let Some((again, held)) = again_under {
            let at = Rect::from_min_size(pos2(left, under + words.size().y + UNDER), vec2(room, ASKED));
            let button = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)).id_salt("TRY AGAIN")).add_enabled(held.is_none(), ActionButton::secondary(n("TRY AGAIN")).height(ASKED));
            if match held { Some(why) => button.disabled_tip(why), None => button }.clicked() { asked = Some(Asked::Do(again)); }
        }
        widgets::focus_ring(ui, &response, rect);
        let response = if cut { response.hover_tip(line) } else { response };
        let response = if shows { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        if response.clicked() && asked.is_none() { asked = Some(Asked::Show(load.key.clone())); }
        asked
    }

    /// Whether a row leads anywhere: to its page, or the mod's card on it.
    fn load_shows(&self, key: &Key, stands: &At) -> bool {
        match (key, stands) {
            (Key::File(_), _) => false,
            (Key::Mod(_), At::In { .. }) => true,
            // (A package on its way has no card yet.)
            (Key::Mod(id), _) => crate::catalogue::get(id).is_some() || self.mods.get(id).is_some(),
            _ => true,
        }
    }

    /// What it is at, and in what colour.
    fn load_words(&self, load: &Load, stands: &At, before: Option<&Key>) -> (String, Color32) {
        match stands {
            At::Working(_, words) => (words.clone(), TEXT),
            At::Ready => (t("Ready: it goes in when the game closes").to_string(), GREEN),
            At::Failed(why) => (why.clone(), RED),
            At::Waiting => {
                let size = match &load.key { Key::Mod(id) if !self.installer.own(id) => crate::catalogue::get(id).and_then(|entry| entry.file).map(|file| getmods::megabytes(file.bytes)), _ => None };
                // (The one it waits for goes on, or waits itself.)
                let next = before.is_none_or(|before| self.stands(before) != Some(At::Waiting));
                let turn = match before { Some(before) if !next => tf("After {name}", &[("name", &self.load_name(before))]), _ => t("Up next").to_string() };
                (std::iter::once(turn).chain(size).collect::<Vec<_>>().join(" · "), STEEL)
            }
            At::In { id, units, maps } => {
                let on = self.config.mods.enabled.contains(id);
                let mut words = vec![t(match (load.updated, on) { (true, true) => n("Updated and on"), (true, false) => n("Updated"), (false, true) => n("Installed and on"), (false, false) => n("Installed") }).to_string()];
                words.extend(crate::mod_library::counted(*units as u64, *maps as u64));
                (words.join(" · "), GREEN)
            }
        }
    }

    /// Its picture in `frame`: a mod's own, as on its card; else what stands for its page, in a well.
    fn load_picture(&self, ui: &Ui, frame: Rect, load: &Load, stands: &At) {
        let item = match (&load.key, stands) {
            (Key::Mod(_), At::In { id, .. }) => Item::of(&self.mods, id),
            (Key::Mod(id), _) => Some(Item::of(&self.mods, id).unwrap_or_else(|| Item::coming(id, &self.install_name(id)))),
            (Key::File(_), _) => Some(Item::coming("", &self.load_name(&load.key))),
            (Key::Supcom(tab), _) => Some(Item::of(&self.mods, supcom_mod(*tab)).unwrap_or_else(|| Item::coming(supcom_mod(*tab), "Supreme Commander"))),
            (Key::Check, _) => self.mod_validation.at().and_then(|id| Item::of(&self.mods, id)),
            _ => None,
        };
        match &item {
            Some(item) => { self.mod_picture(ui, frame, item, &Seen::small(frame, 0)); }
            None => {
                let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
                painter.add(metal::vgrad(frame, BG_DEEP, PANEL));
                widgets::soft_glow(&painter, frame.center(), 8.0, 44.0, LIVE.gamma_multiply(0.16));
                match &load.key {
                    Key::Update => widgets::paint_emblem(&painter, Rect::from_center_size(frame.center(), Vec2::splat(46.0))),
                    key => widgets::paint_nav_icon(&painter, page_icon(page_of(key)), Rect::from_center_size(frame.center(), Vec2::splat(30.0)), CREAM),
                }
            }
        }
        match stands {
            // (The check builds nothing: its mod is there.)
            At::Working(share, _) if load.key != Key::Check => lathe::over(ui, frame, frame.max.y, share.unwrap_or(0.0), true),
            At::Waiting => lathe::over(ui, frame, frame.max.y, 0.0, false),
            At::In { .. } => if let Some(over) = load.over { lathe::whole(ui, frame, (ui.input(|i| i.time) - over) as f32); },
            _ => {}
        }
    }

    /// How the install asked for as `id`, which failed, is asked for again, and why that waits, if it does; None
    /// where it cannot be.
    pub(crate) fn install_again(&self, id: &str) -> Option<(Action, Option<&'static str>)> {
        // (The catalogue's is downloaded, whatever file of the player's was tried: that was not it.)
        if let Some(entry) = crate::catalogue::get(id).filter(|entry| entry.file.is_some_and(|file| file.can_download())) { return Some((Action::GetMod(entry.id), self.downloads_wait())); }
        self.installer.from.get(id).map(|file| (Action::InstallPackage(file.clone()), None))
    }

    /// `--show tray[:all|in|failed|arrived]`: the tray up, as if these were under way (for captures).
    pub(crate) fn show_tray(&mut self, how: &str) {
        let since = |seconds| std::time::Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap_or_else(std::time::Instant::now);
        let bytes = |id: &str| crate::catalogue::get(id).and_then(|entry| entry.file).map_or(1 << 24, |file| file.bytes);
        let coming = |id: &str, share: f64, seconds| (id.to_string(), Stage::Downloading { got: (bytes(id) as f64 * share) as u64, total: bytes(id), since: since(seconds) });
        let next = |id: &str| (id.to_string(), Stage::Queued);
        let there: Vec<(String, Stage)> = self.mods.mods.iter().map(|entry| &entry.info.manifest.id).filter(|id| !id.starts_with("supcom") && !self.mods.comes_with_the_game(id)).zip([(312, 4), (48, 0)])
            .map(|(id, (units, maps))| (id.clone(), Stage::Done { units, maps, id: id.clone() })).collect();
        let own = |stage| ("my-tanks-2".to_string(), stage);
        self.installer.packages.insert("my-tanks-2".into(), "My Tanks 2.zip".into());
        self.installer.from.insert("my-tanks-2".into(), PathBuf::from("My Tanks 2.zip"));
        let stages = match how {
            "in" => there.into_iter().take(1).chain([coming("totalmayhem", 0.31, 14), next("talon")]).collect(),
            "failed" => vec![own(Stage::Failed(tf("{path} holds much more than a mod: drop the mod's own folder", &[("path", &"D:/Downloads/My Tanks 2")]))), coming("totalmayhem", 0.31, 14)],
            "arrived" => there,
            "all" => vec![own(Stage::Unpacking), coming("totalmayhem", 0.62, 21), next("talon"), next("battletech"), next("twilight")],
            _ => vec![coming("totalmayhem", 0.62, 21), next("talon"), own(Stage::Queued)],
        };
        if how == "all" { self.download = Some(crate::update::Download::shown("2.2.0", Step::Downloading { got: 21_600_000, total: 48_091_444, since: since(9) })); }
        for (id, stage) in stages {
            let key = Key::Mod(id.clone());
            self.tray.loads.push(Load { weight: self.weight(&key), share: 0.0, tells: false, since: 0.0, over: None, updated: false, key });
            self.installer.stages.insert(id, stage);
        }
        (self.tray.open, self.tray.fought) = (true, how == "arrived");
    }

    /// Whether what the tray shows is all there (for captures).
    pub(crate) fn tray_ready(&self) -> bool { !self.tray.showing || !self.hangar.loading() && self.mod_media.borrow().idle() && self.mod_faces.borrow().idle() }

    /// Does what was asked of a row.
    fn tray_asked(&mut self, ctx: &egui::Context, asked: Asked) {
        match asked {
            Asked::Do(action) => {
                if matches!(action, Action::PlayMod(_)) { self.close_tray(ctx); }
                self.push(action);
            }
            Asked::Away(Key::File(path)) => self.drops.retain(|look| look.path() != path),
            Asked::Away(Key::Update) => self.push(Action::CancelUpdate),
            Asked::Away(Key::Mod(id)) => {
                let failed = matches!(self.installer.stages.get(&id), Some(Stage::Failed(_)));
                self.push(if failed { Action::DismissInstall(id) } else { Action::CancelInstall(id) });
            }
            Asked::Away(_) => {}
            Asked::Show(key) => {
                self.close_tray(ctx);
                match key {
                    Key::Mod(id) => {
                        let id = match self.installer.stages.get(&id) { Some(Stage::Done { id, .. }) => id.clone(), _ => id };
                        self.open_page(Page::Mods);
                        self.push(Action::ShowMod(id));
                    }
                    Key::Update => self.push(Action::ShowUpdate),
                    // (An import's dialog, over the page it was opened from.)
                    Key::Supcom(tab) => {
                        self.open_page(page_of(&key));
                        self.push(Action::SupcomOpen(tab));
                    }
                    // As the rail opens it (a page's scan or refresh with it).
                    _ => {
                        self.open_page(page_of(&key));
                        if key == Key::Check { self.mods_tab = ModsTab::Library; }
                    }
                }
            }
        }
        ctx.request_repaint();
    }
}

/// The page it belongs to.
fn page_of(key: &Key) -> Page {
    match key {
        Key::Maps | Key::Supcom(Tab::Maps) => Page::Maps,
        Key::Skins => Page::Skins,
        Key::Scenes | Key::Update => Page::Play,
        Key::Mod(_) | Key::File(_) | Key::Check | Key::Supcom(_) => Page::Mods,
    }
}

/// The mod a part of Supreme Commander's becomes.
fn supcom_mod(tab: Tab) -> &'static str {
    match tab {
        Tab::Maps => supcom::PACK_ID,
        Tab::Factions => crate::supcom_factions::MOD_ID,
        Tab::Music => crate::supcom_music::MOD_ID,
        Tab::Menus => crate::supcom_menus::MOD_ID,
    }
}

/// `words` in `most` lines, `room` wide, the rest cut.
fn lines(ui: &Ui, words: &str, font: FontId, room: f32, most: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple(words.to_string(), font, Color32::PLACEHOLDER, room.max(1.0));
    job.wrap.max_rows = most;
    job.wrap.break_anywhere = most == 1;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

#[cfg(test)]
mod tests {
    use egui::{Event, Key as Button, Modifiers, PointerButton, Pos2};

    use super::super::mods::tests::{at, ends, key, launcher, texts};
    use super::*;
    use crate::supcom::Phase;

    /// The launcher's frames at a time of the test's own, in a window of 1280 by 900.
    struct Run { ctx: egui::Context, time: f64 }

    impl Run {
        fn frame(&mut self, app: &mut LauncherApp, events: Vec<Event>) -> (Vec<(String, Rect)>, Option<String>) {
            use eframe::App as _;
            self.ctx.enable_accesskit();
            self.time += 1.0 / 60.0;
            let mut frame = eframe::Frame::_new_kittest();
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))), events, focused: true, time: Some(self.time), ..Default::default() };
            raw.viewports.entry(raw.viewport_id).or_default().focused = Some(true);
            let mut output = self.ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
            let focused = output.platform_output.accesskit_update.as_ref().and_then(|tree| tree.nodes.iter().find(|(id, _)| *id == tree.focus).and_then(|(_, node)| node.label().map(str::to_string)));
            (texts(&output), focused)
        }

        /// Until what moves has come to rest: what is shown then.
        fn rest(&mut self, app: &mut LauncherApp) -> Vec<(String, Rect)> {
            for _ in 0..29 { self.frame(app, Vec::new()); }
            self.frame(app, Vec::new()).0
        }

        fn click(&mut self, app: &mut LauncherApp, at: Pos2) {
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            for events in [vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![Event::PointerGone]] { self.frame(app, events); }
        }
    }

    fn start(name: &str, mods: &[(&str, &str, &[&str])]) -> (Run, LauncherApp, std::path::PathBuf) {
        let (ctx, mut app, dir) = launcher(name, mods);
        app.page = Page::Settings;
        (Run { ctx, time: 10.0 }, app, dir)
    }

    fn end(app: LauncherApp, dir: std::path::PathBuf) {
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn has(shown: &[(String, Rect)], words: &str) -> bool { shown.iter().any(|(text, _)| text == words) }

    fn coming(got: u64) -> Stage { Stage::Downloading { got, total: 100, since: std::time::Instant::now() } }

    /// One chip stands for all that is under way, with the whole queue's share, and a thing that goes on alone
    /// by its name with its own; it opens the tray, whose rows say what each is at and what comes next, and
    /// closes it again, as Escape and a click beside it do.
    #[test]
    fn one_chip_counts_all_that_is_under_way_and_opens_the_tray() {
        let (mut run, mut app, dir) = start("tray_chip", &[]);
        assert!(!run.rest(&mut app).iter().any(|(text, _)| text.contains("UNDER WAY")) && !app.has_loads());
        app.installer.stages.insert("totalmayhem".into(), coming(40));
        let shown = run.rest(&mut app);
        assert!(has(&shown, "Total Mayhem") && has(&shown, "36%"), "by its name, its share of its own work: {shown:?}");
        app.installer.stages.insert("talon".into(), Stage::Queued);
        let shown = run.rest(&mut app);
        // (24.8 MB of which it has 36.6%, and 45.6 MB still to come.)
        assert!(has(&shown, "2 UNDER WAY") && has(&shown, "12%"), "the whole queue's: {shown:?}");
        assert!(!app.tray.open && !has(&shown, "Talon"), "a card tells of each: the tray stays down");

        let chip = at(&shown, "2 UNDER WAY").unwrap();
        run.click(&mut app, chip);
        let shown = run.rest(&mut app);
        for words in ["UNDER WAY", "Total Mayhem", "36%", "Talon", "Up next · 46 MB"] { assert!(has(&shown, words), "{words}: {shown:?}"); }
        assert!(at(&shown, "Total Mayhem").unwrap().y < at(&shown, "Talon").unwrap().y);
        let tray = app.tray.at.unwrap();
        assert!(tray.max.y < app.tray.chip.unwrap().1.min.y && tray.min.x < chip.x && tray.max.x > chip.x, "over its chip: {tray:?}");

        run.click(&mut app, chip);
        assert!(!app.tray.open, "its chip puts it away");
        assert!(!has(&run.rest(&mut app), "Talon") && app.has_loads(), "the chip stays");
        for how in ["escape", "beside"] {
            run.click(&mut app, chip);
            run.rest(&mut app);
            assert!(app.tray.open);
            if how == "escape" { run.frame(&mut app, vec![key(Button::Escape, Modifiers::NONE)]); } else { run.click(&mut app, pos2(1200.0, 200.0)); }
            assert!(!app.tray.open, "{how}");
            run.rest(&mut app);
        }

        // One given up is off the tray, and out of the share.
        run.click(&mut app, chip);
        let shown = run.rest(&mut app);
        let row = shown.iter().find(|(text, _)| text == "Talon").unwrap().1;
        run.click(&mut app, pos2(tray.max.x - SIDE - 10.0 - 13.0, row.min.y + 14.0));
        let shown = run.rest(&mut app);
        assert_eq!(app.installer.stages.get("talon"), Some(&Stage::Cancelled));
        assert!(!has(&shown, "Talon") && has(&shown, "Total Mayhem") && app.tray.open, "{shown:?}");
        app.installer.stages.clear();
        end(app, dir);
    }

    /// The keys: the chip takes them, Enter opens the tray and they go to its first row, Escape puts it away
    /// and they are on the chip again.
    #[test]
    fn the_tray_takes_the_keys_and_gives_them_back() {
        let (mut run, mut app, dir) = start("tray_keys", &[]);
        app.installer.stages.insert("totalmayhem".into(), coming(40));
        run.rest(&mut app);
        app.installer.stages.insert("talon".into(), Stage::Queued);
        run.rest(&mut app);
        let chip = app.tray.chip.unwrap().0;
        run.ctx.memory_mut(|memory| memory.request_focus(chip));
        let (_, on) = run.frame(&mut app, Vec::new());
        assert_eq!(on.as_deref(), Some("2 UNDER WAY · 12%"));
        run.frame(&mut app, vec![key(Button::Enter, Modifiers::NONE)]);
        run.rest(&mut app);
        let (_, on) = run.frame(&mut app, Vec::new());
        assert!(app.tray.open && on.as_deref().is_some_and(|on| on.starts_with("Total Mayhem, ") && on.ends_with(", 36%")), "{on:?}");
        let (_, on) = run.frame(&mut app, vec![key(Button::Tab, Modifiers::NONE)]);
        let on = on.or_else(|| run.frame(&mut app, Vec::new()).1);
        assert_eq!(on.as_deref(), Some("Cancel: Total Mayhem"), "from the row to what can be done with it");
        run.frame(&mut app, vec![key(Button::Escape, Modifiers::NONE)]);
        let (_, on) = run.frame(&mut app, Vec::new());
        assert!(!app.tray.open);
        assert_eq!(on.as_deref(), Some("2 UNDER WAY · 12%"));
        app.installer.stages.clear();
        end(app, dir);
    }

    /// The tray comes up by itself for what has no card of its own, says how that ended, with PLAY, and no notice
    /// beside it, and goes again a few seconds later, but not from under the pointer.
    #[test]
    fn the_tray_comes_up_for_what_has_no_card_and_goes_again() {
        let (mut run, mut app, dir) = start("tray_itself", &[("zulu", "", &[])]);
        run.rest(&mut app);
        app.installer.packages.insert("zulu".into(), "zulu.zip".into());
        app.installer.stages.insert("zulu".into(), Stage::Unpacking);
        let shown = run.rest(&mut app);
        assert!(app.tray.open && has(&shown, "UNPACKING AND INSTALLING…") && has(&shown, "zulu.zip"), "{shown:?}");
        ends(&mut app, "zulu", "zulu");
        let shown = run.rest(&mut app);
        assert!(has(&shown, "ALL IN") && has(&shown, "Installed · 3 units · 1 map") && has(&shown, "PLAY"), "{shown:?}");
        let row = app.tray.at.unwrap();
        assert!(shown.iter().any(|(text, at)| text == "zulu mod" && row.contains_rect(*at)), "by its own name now: {shown:?}");
        assert_eq!(app.last_notice_words(), None, "its row says so");
        let over = app.tray.at.unwrap().center();
        run.frame(&mut app, vec![Event::PointerMoved(over)]);
        run.time += STAYS + 5.0;
        run.rest(&mut app);
        assert!(app.tray.open, "looked at");
        run.frame(&mut app, vec![Event::PointerGone]);
        run.rest(&mut app);
        assert!(!app.tray.open && !app.has_loads(), "gone, and its chip with it");
        assert!(app.tray.loads.is_empty());
        end(app, dir);
    }

    /// An install of the player's own file that failed stays on the tray, which says why, until it is put away:
    /// then it is forgotten. With the tray down, a notice says so, and asks for it again.
    #[test]
    fn a_failed_file_is_told_until_it_is_put_away_and_can_be_tried_again() {
        let (mut run, mut app, dir) = start("tray_failed", &[]);
        run.rest(&mut app);
        let file = dir.join("zulu.zip");
        let fails = |app: &mut LauncherApp| {
            app.installer.stages.insert("zulu".into(), Stage::Failed("not a mod".into()));
            app.installer.failed.push("zulu".into());
        };
        let asked = |app: &mut LauncherApp| {
            app.installer.packages.insert("zulu".into(), "zulu.zip".into());
            app.installer.from.insert("zulu".into(), file.clone());
            app.installer.stages.insert("zulu".into(), Stage::Unpacking);
        };
        asked(&mut app);
        run.rest(&mut app);
        fails(&mut app);
        run.time += STAYS * 4.0;
        let shown = run.rest(&mut app);
        for words in ["INSTALL FAILED", "not a mod", "TRY AGAIN"] { assert!(has(&shown, words), "{words}: {shown:?}"); }
        assert_eq!(app.last_notice_words(), None);
        assert!(!app.tray.loads.is_empty() && app.tray.loads.iter().all(|load| load.weight == 0.0), "no part of what is to come");
        run.frame(&mut app, vec![key(Button::Escape, Modifiers::NONE)]);
        run.rest(&mut app);
        assert!(app.installer.stages.is_empty() && app.installer.packages.is_empty() && !app.has_loads(), "seen, and forgotten");

        asked(&mut app);
        run.rest(&mut app);
        run.frame(&mut app, vec![key(Button::Escape, Modifiers::NONE)]);
        run.rest(&mut app);
        assert!(!app.tray.open, "put away, it does not come up again for the same one");
        fails(&mut app);
        run.rest(&mut app);
        assert_eq!(app.last_notice_words(), Some(("Could not install zulu.zip: not a mod".into(), Some("TRY AGAIN"))));
        assert!(matches!(app.install_again("zulu"), Some((Action::InstallPackage(again), None)) if again == file) || app.installer.stages.is_empty());
        run.rest(&mut app);
        assert!(app.installer.stages.is_empty() && !app.has_loads());
        end(app, dir);
    }

    /// Why an install failed is told whole, its row as tall as that takes; and what has the keys in a row keeps
    /// them as the row over it goes.
    #[test]
    fn a_row_tells_all_of_why_it_failed_and_keeps_the_keys() {
        let (mut launcher, _, _) = crate::app::driven::Driven::new("tray_rows", &["First"], vec2(1120.0, 720.0));
        launcher.app.installer.stages.insert("totalmayhem".into(), coming(40));
        launcher.settle();
        launcher.app.installer.stages.insert("talon".into(), Stage::Queued);
        launcher.settle();
        launcher.app.tray.open = true;
        launcher.settle();
        launcher.focus_on("Cancel: Talon");
        launcher.app.installer.stages.remove("totalmayhem");
        launcher.settle();
        assert!(launcher.named("Cancel: Total Mayhem").is_none());
        assert_eq!(launcher.focused().as_deref(), Some("Cancel: Talon"));
        let why = "This package holds no mod: there is no mod.toml in it, and none of the folders the game reads (units, weapons, features, scripts, objects3d, textures, maps), neither at its top nor in the folders in it.";
        launcher.app.installer.stages.insert("talon".into(), Stage::Failed(why.into()));
        launcher.settle();
        launcher.wait(0.5);
        let told = launcher.words.iter().find(|word| word.text == why).unwrap_or_else(|| panic!("{:?}", launcher.words.iter().map(|word| &word.text).collect::<Vec<_>>()));
        assert!(!told.short && told.lines > 2 && told.seen.contains_rect(told.rect.shrink(0.5)) && launcher.app.tray.at.unwrap().contains_rect(told.rect), "{told:?} in {:?}", launcher.app.tray.at);
        // (What tries it again is under that; beside it where it is a line or two.)
        let (told, again) = (told.rect, launcher.named("TRY AGAIN").expect("it can be tried again").rect);
        assert!(again.min.y >= told.max.y && launcher.app.tray.at.unwrap().contains_rect(again), "{again:?} under {told:?}");
        launcher.app.installer.stages.insert("talon".into(), Stage::Failed("The disk is full.".into()));
        launcher.settle();
        launcher.wait(0.5);
        let told = launcher.words.iter().find(|word| word.text == "The disk is full.").expect("why").rect;
        let again = launcher.named("TRY AGAIN").unwrap().rect;
        assert!(again.min.x >= told.max.x && again.y_range().contains(told.center().y), "{again:?} beside {told:?}");
        launcher.app.installer.stages.clear();
        launcher.done();
    }

    /// A Supreme Commander import has its row, its dialog open or not: how far it has come; the row opens the
    /// dialog at its tab. The launcher's own update has one while it comes, and none once it waits.
    #[test]
    fn imports_and_the_launchers_own_update_have_their_rows() {
        let (mut run, mut app, dir) = start("tray_imports", &[]);
        app.supcom.look.canned = Some(std::sync::Arc::new(|| (crate::supcom::Found::default(), Default::default())));
        app.supcom.pretend_importing(&[]);
        {
            let mut p = app.supcom.progress.lock().unwrap();
            (p.phase, p.done, p.total) = (Phase::Making, 3, 12);
        }
        let shown = run.rest(&mut app);
        assert!(has(&shown, "SUPREME COMMANDER MAPS") && has(&shown, "25%"), "{shown:?}");
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Downloading { got: 50, total: 100, since: std::time::Instant::now() }));
        let shown = run.rest(&mut app);
        run.click(&mut app, at(&shown, "2 UNDER WAY").expect("the two of them"));
        let shown = run.rest(&mut app);
        assert!(has(&shown, "TA Reborn 9.9.9") && has(&shown, "50%"), "{shown:?}");
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Ready(dir.join("setup.exe"))));
        let shown = run.rest(&mut app);
        assert!(!has(&shown, "TA Reborn 9.9.9") && has(&shown, "UPDATE v9.9.9"), "it waits for the player: {shown:?}");
        let row = shown.iter().filter(|(text, _)| text == "SUPREME COMMANDER MAPS").map(|(_, rect)| *rect).min_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap();
        run.click(&mut app, row.center());
        run.rest(&mut app);
        assert!(app.supcom.open && app.supcom.tab == Tab::Maps && app.page == Page::Maps && !app.tray.open);
        app.supcom.open = false;
        app.supcom.stop();
        let until = std::time::Instant::now() + crate::PATIENCE;
        while (app.supcom.importing() || app.maps.busy()) && std::time::Instant::now() < until {
            run.frame(&mut app, Vec::new());
            std::thread::sleep(Duration::from_millis(2));
        }
        run.rest(&mut app);
        assert!(!app.has_loads());
        app.download = None;
        end(app, dir);
    }

    /// A page's own work (its maps looked for as it opens) is not told of where it is over in a moment; what
    /// takes longer is.
    #[test]
    fn a_pages_short_work_is_not_told_of() {
        let (mut run, mut app, dir) = start("tray_brief", &[]);
        run.rest(&mut app);
        let ends = |run: &mut Run, app: &mut LauncherApp, hold: std::sync::mpsc::Sender<()>| {
            drop(hold);
            let until = std::time::Instant::now() + crate::PATIENCE;
            while app.maps.busy() && std::time::Instant::now() < until {
                // (Its last frames, however slow this computer, are no time of the test's.)
                run.time -= 1.0 / 60.0;
                run.frame(app, Vec::new());
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let hold = app.maps.pretend_scanning();
        for _ in 0..20 {
            run.frame(&mut app, Vec::new());
            assert!(!app.has_loads());
        }
        ends(&mut run, &mut app, hold);
        run.rest(&mut app);
        assert!(!app.has_loads() && app.tray.brief.is_empty());
        let hold = app.maps.pretend_scanning();
        for _ in 0..60 { run.frame(&mut app, Vec::new()); }
        assert!(app.has_loads() && !app.tray.open, "on the chip");
        ends(&mut run, &mut app, hold);
        run.rest(&mut app);
        assert!(!app.has_loads());
        end(app, dir);
    }

    /// The share of all of it goes by how much work each is, never counts one that failed, and does not wait for
    /// one that cannot tell.
    #[test]
    fn the_whole_share_goes_by_the_work() {
        let load = |id: &str, weight: f32, share: f32, over: bool| Load { key: Key::Mod(id.into()), weight, share, tells: true, since: 0.0, over: over.then_some(0.0), updated: false };
        let tray = |loads: Vec<Load>| Tray { loads, ..Default::default() };
        assert_eq!(tray(vec![load("a", 30.0, 0.5, false), load("b", 10.0, 0.1, false)]).share(), Some(16.0 / 40.0));
        assert_eq!(tray(vec![load("a", 30.0, 1.0, true), load("b", 10.0, 0.0, false), load("c", 10.0, 0.0, false)]).share(), Some(0.6), "what is in counts");
        assert_eq!(tray(vec![load("a", 30.0, 1.0, true), load("b", 10.0, 0.2, false)]).share(), Some(0.2), "the last by its own");
        assert_eq!(tray(vec![load("a", 0.0, 0.0, true), load("b", 10.0, 0.5, false), load("c", 10.0, 0.0, false)]).share(), Some(0.25), "one that failed does not");
        let silent = Load { tells: false, ..load("a", 5.0, 0.0, false) };
        assert_eq!(tray(vec![silent.clone()]).share(), None);
        assert!(tray(vec![silent, load("b", 5.0, 0.5, false), load("c", 5.0, 0.5, false)]).share().is_some());
        assert_eq!(tray(Vec::new()).share(), None);
    }
}
