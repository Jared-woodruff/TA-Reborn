//! What happens around the pages each frame: the game ending, installs finishing, files
//! dropped on the window, keyboard shortcuts, the window's size kept, and the dialog asking
//! whether to remove a mod.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use egui::{Color32, CornerRadius, Id, Key, LayerId, Modifiers, Order, RichText, Stroke};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::tooltip::TooltipExt as _;

use super::{Action, LauncherApp, ModsTab, Notice, Page};
use crate::getmods::{Brought, Question, Source, Stage, Terms, Unpacked};
use crate::pages::version_shown;
use crate::update::{Step, UpdateState};

/// What a downloaded update waits for before Setup runs ([`LauncherApp::update_waits_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpdateWait {
    /// A game is running: Setup replaces its files.
    Game,
    /// A skin's work, which closing the launcher would stop.
    SkinWork,
    /// A mod's install, likewise.
    Install,
    /// The map library's work (its status).
    Maps(&'static str),
    /// Supreme Commander's maps being made, which closing the launcher would cut short.
    SupcomMaps,
    /// Supreme Commander's factions being made, likewise.
    SupcomFactions,
    /// Supreme Commander's music being made, likewise.
    SupcomMusic,
    /// Supreme Commander's look for the menus being made, likewise.
    SupcomMenus,
    /// The profile being edited, which closing would lose.
    Profile,
    /// The skin editor's unsaved changes, likewise.
    SkinEdits,
}

impl UpdateWait {
    /// Why UPDATE NOW or INSTALL NOW cannot be pressed now.
    pub(crate) fn why(self) -> &'static str {
        match self {
            UpdateWait::Game => t("Close the game first: the update replaces its files"),
            UpdateWait::SkinWork => t("Wait for the current skin operation to finish, then try again."),
            UpdateWait::Install => t("Wait for the mod being installed"),
            UpdateWait::Maps(status) => t(status),
            UpdateWait::SupcomMaps => t("Wait for the Supreme Commander maps being made, then try again."),
            UpdateWait::SupcomFactions => t("Wait for the Supreme Commander factions being made, then try again."),
            UpdateWait::SupcomMusic => t("Wait for the Supreme Commander music being made, then try again."),
            UpdateWait::SupcomMenus => t("Wait for the Supreme Commander menus being made, then try again."),
            UpdateWait::Profile | UpdateWait::SkinEdits => self.queued(),
        }
    }

    /// What an update asked for waits for, over its progress bar.
    pub(crate) fn queued(self) -> &'static str {
        match self {
            UpdateWait::Game => t("READY · IT INSTALLS WHEN THE GAME CLOSES"),
            UpdateWait::SkinWork => t("READY · IT INSTALLS AFTER THE SKIN WORK"),
            UpdateWait::Install => t("READY · IT INSTALLS AFTER THE MOD"),
            UpdateWait::Maps(status) => t(status),
            UpdateWait::SupcomMaps => t("READY · IT INSTALLS AFTER THE SUPREME COMMANDER MAPS"),
            UpdateWait::SupcomFactions => t("READY · IT INSTALLS AFTER THE SUPREME COMMANDER FACTIONS"),
            UpdateWait::SupcomMusic => t("READY · IT INSTALLS AFTER THE SUPREME COMMANDER MUSIC"),
            UpdateWait::SupcomMenus => t("READY · IT INSTALLS AFTER THE SUPREME COMMANDER MENUS"),
            UpdateWait::Profile => t("READY · IT INSTALLS WHEN THE PROFILE IS CLOSED"),
            UpdateWait::SkinEdits => t("READY · IT INSTALLS WHEN THE SKIN IS SAVED"),
        }
    }
}
use crate::theme::*;
use crate::widgets::ActionButton;

impl LauncherApp {
    /// The game has ended: the settings it may have changed (its options) taken in rather than
    /// overwritten, the launcher back up if it went down for the game, the player's battles looked
    /// at again (a new save, a replay, a photo), and the player told where it went wrong.
    pub(super) fn game_ended(&mut self, ctx: &egui::Context) {
        self.after_launch = None;
        self.launching = None;
        self.debriefs.dismiss();
        self.confirm_end_game = false;
        self.keep_notices(|notice| !notice.with_game);
        if let Err(error) = self.store.reload_after_game(&mut self.config) {
            self.notify(error, RED);
        }
        if std::mem::take(&mut self.minimised_for_game) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let language = std::env::var("TA_LANG").unwrap_or_else(|_| self.config.gameplay.language.clone());
        if let Err(error) = ta_ui::i18n::set_language(&language, &self.language_dirs) {
            log::warn!("{error}");
        }
        self.rescan();
        // (A game changes no mod but the map editor's own, which it saves as a new one or
        // over its old self: only what changed is checked again.)
        self.refresh_mods();
        if let Some(before) = self.order_before_battle.take().filter(|before| *before != self.config.mods.enabled) {
            let text = n("Your mods were changed for the battle.");
            let offer = Notice { held: true, action: Some((n("UNDO"), Action::UseModOrder(before))), ..Notice::new(text, WARN) };
            // (Before what was said of them as the battle began, SAVE AS SET…: beside it, not after.)
            if let Some(said) = self.notice.replace(offer) { self.notices.push_front(said); }
        }
        self.rescan_skins();
        // (The battle just fought counts in the maps' order by when they were last played.)
        self.maps.forget_history();
        self.profiles.refresh();
        self.sync_profile_name();
        self.battles.after_game(&self.profiles.data_dir(self.store.dir()), ta_config::pictures_dir());
        // (What it came to, for the Play page to tell: from when the game that has just ended began. One that was
        // followed is not the launcher's own before it, whose end is still known.)
        let began = self.followed_since.take().or(match &self.game { crate::launch::GameState::Exited { started, .. } => Some(*started), _ => None });
        self.look_at_battles(Some(began.unwrap_or_else(std::time::SystemTime::now)));
        // A benchmark's report: shown; none: why.
        let game = &self.game;
        let why_not = || match game {
            crate::launch::GameState::Exited { crash: Some(_), .. } => ta_ui::i18n::t("The game crashed during the benchmark: the Play page has its crash report.").to_string(),
            crate::launch::GameState::Exited { success: false, code: Some(code), .. } => ta_ui::i18n::tf("The game stopped during the benchmark (exit code {code}).", &[("code", code)]),
            crate::launch::GameState::Failed(message) => message.clone(),
            _ => ta_ui::i18n::t("The benchmark was stopped before its end.").to_string(),
        };
        if self.benchmarks.running.is_some() {
            if self.benchmarks.finished(why_not) {
                // (Its game ended as it should: nothing for the Play page to say.)
                self.game = crate::launch::GameState::Idle;
            }
            self.page = Page::Benchmark;
        } else if let Some(outcome) = self.outcome() {
            // It went wrong: told on the Play page, with the ways back in, wherever it was started
            // from. (Not from under a dialog, nor out of the skin editor: a notice leads there.)
            if self.page != Page::Play && (self.dialog_open() || self.page == Page::Skins && self.skins.editor.is_some()) {
                self.notify_with(outcome, RED, n("SHOW"), Action::ShowOutcome);
            } else {
                self.show_outcome();
            }
        }
    }

    /// What keeps UPDATE NOW and INSTALL NOW from being pressed: Setup replaces the game's files,
    /// and closing the launcher for it would stop a skin's work, a mod's install, a Supreme
    /// Commander import or the map library's work.
    pub(crate) fn update_blocked(&self) -> Option<UpdateWait> {
        if self.game_running() { Some(UpdateWait::Game) }
        else if self.skins.busy() { Some(UpdateWait::SkinWork) }
        else if self.installer.busy() { Some(UpdateWait::Install) }
        else if self.supcom.importing() { Some(UpdateWait::SupcomMaps) }
        else if self.supcom.factions.importing() { Some(UpdateWait::SupcomFactions) }
        else if self.supcom.music.importing() { Some(UpdateWait::SupcomMusic) }
        else if self.supcom.menus.importing() { Some(UpdateWait::SupcomMenus) }
        else { self.maps.status().map(UpdateWait::Maps) }
    }

    /// What an update asked for waits for before Setup runs: what keeps it from being asked
    /// for ([`Self::update_blocked`]), then what closing the launcher would lose (the profile
    /// being edited, a skin's unsaved changes). Its progress bar says which.
    pub(crate) fn update_waits_for(&self) -> Option<UpdateWait> {
        self.update_blocked().or_else(|| {
            if self.profiles.dialog_open() { Some(UpdateWait::Profile) }
            else if self.skins.editor.as_ref().is_some_and(|e| e.changed()) { Some(UpdateWait::SkinEdits) }
            else { None }
        })
    }

    /// Whether the new version is on its way: its setup downloading, being checked or ready, or
    /// asked for once more, the source being asked first.
    pub(crate) fn update_coming(&self) -> bool {
        self.update_go && self.update_again.is_some() || self.download.as_ref().is_some_and(|d| !matches!(d.step, Step::Failed(_)))
    }

    /// What the source says when it is asked again with a new version on offer: the version it
    /// names now is the one on offer (another than before is said though that was put away), one
    /// taken back is offered no more, and without an answer the offer stands. An update that was
    /// asked for goes on with that.
    pub(super) fn take_update_again(&mut self, ctx: &egui::Context) {
        let Some(again) = &mut self.update_again else { return };
        again.poll();
        if matches!(again, UpdateState::Checking(_)) {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        let Some(answer) = self.update_again.take() else { return };
        ctx.request_repaint();
        // (Its setup on the way meanwhile: it goes on.)
        if self.update_coming() { return; }
        match answer {
            UpdateState::Available(release) => {
                if let UpdateState::Available(offered) = &self.update
                    && *offered != release
                {
                    // (What failed before was not this one.)
                    if offered.version != release.version { self.update_hidden = false; }
                    self.download = None;
                    self.update_error = None;
                }
                self.update = UpdateState::Available(release);
            }
            UpdateState::UpToDate | UpdateState::Unpublished => {
                self.update = answer;
                self.download = None;
                self.update_error = None;
            }
            _ => {}
        }
        if std::mem::take(&mut self.update_go) {
            if matches!(self.update, UpdateState::Available(_)) { self.start_update(); } else { self.notify(self.update.describe(), WARN); }
        }
    }

    /// The new version on its way: its news taken in, and once its setup is checked and was
    /// asked for, the setup run and the launcher closed for it (not while the game runs or a mod
    /// is being installed: it waits for them, [`Self::update_waits_for`]).
    pub(super) fn updates(&mut self, ctx: &egui::Context) {
        if self.autoupdate && matches!(self.update, UpdateState::Available(_)) {
            self.autoupdate = false;
            self.start_update();
        }
        let waits_for = self.update_waits_for();
        let Some(download) = &mut self.download else { return };
        if download.poll() {
            ctx.request_repaint();
        }
        match &download.step {
            Step::Downloading { .. } | Step::Checking => ctx.request_repaint_after(Duration::from_millis(150)),
            // (Another try is the player's to ask for.)
            Step::Failed(_) => self.update_go = false,
            Step::Ready(_) if self.update_go && waits_for.is_none() => {
                self.update_go = false;
                // Setup closes/replaces this process. Do not rely on on_exit,
                // where a failed save can no longer leave the player a Retry action.
                if let Err(error) = self.store.flush(&mut self.config) {
                    self.update_error = Some(error);
                    return;
                }
                // Only the setup this download checked, held unchanged since, is run.
                let Some(setup) = download.checked_setup() else {
                    log::warn!("the update's setup is not held as checked: not run");
                    self.update_error = Some(t("The downloaded setup is not the one that was checked. Download the update again.").to_string());
                    return;
                };
                let here = crate::launch::app_dir().unwrap_or_default();
                // (Setup finds no game at work on the Play page's pictures.)
                self.scenes.shutdown();
                match crate::update::run_setup(&setup, &here) {
                    Ok(()) => {
                        download.retain_for_setup();
                        log::info!("updating to {}: {} runs, the launcher closes for it", download.version, setup.display());
                        // (Closing for the setup: nothing to ask about.)
                        self.close_confirmed = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => {
                        log::warn!("the update did not start: {e}");
                        self.update_error = Some(e);
                    }
                }
            }
            _ => {}
        }
    }

    /// The window's size as the player leaves it (not while minimised or full screen).
    pub(super) fn keep_window(&mut self, ctx: &egui::Context) {
        let Some((size, maximized)) = &mut self.window else { return };
        // Viewport rectangles are in zoomed egui points. Persist the window's native logical
        // size, or an enlarged interface makes the window shrink again on each launch.
        let zoom = ctx.zoom_factor();
        ctx.input(|i| {
            let v = i.viewport();
            if v.minimized == Some(true) || v.fullscreen == Some(true) {
                return;
            }
            *maximized = v.maximized.unwrap_or(false);
            if let Some(inner) = v.inner_rect.filter(|_| !*maximized) {
                *size = [(inner.width() * zoom).round(), (inner.height() * zoom).round()];
            }
        });
    }

    /// An install's name as the player knows it (`key`: the mod's id as it was asked for).
    pub(crate) fn install_name(&self, key: &str) -> String {
        self.installer.packages.get(key).cloned().unwrap_or_else(|| self.mod_name(key))
    }

    /// Whether what becomes of the install asked for as `key` is said where the player is looking:
    /// on the tray, while it is up; on the details of the mod chosen, in the library; over the load
    /// order that needs it.
    fn install_in_sight(&self, key: &str) -> bool {
        self.tray.tells() || self.page == Page::Mods && !self.installer.packages.contains_key(key)
            && (self.mods_tab == ModsTab::Library && self.mod_library.selected == key && self.mod_library.details_shown
                || self.mods_tab == ModsTab::LoadOrder && self.order_tells_of(key))
    }

    /// Whatever the page: the installs' news taken in, and those finished found (the mods
    /// rescanned), a catalogue mod turned on, and celebrated.
    pub(super) fn installs(&mut self, ctx: &egui::Context) {
        if self.installer.poll() {
            ctx.request_repaint();
        }
        // (One that waits for the game to close moves nothing until it has.)
        if self.installer.moving() || (self.installer.busy() && !self.game_running()) {
            ctx.request_repaint_after(Duration::from_millis(if self.game_running() { 500 } else { 120 }));
        }
        for key in std::mem::take(&mut self.installer.failed) {
            if !self.install_in_sight(&key) && let Some(Stage::Failed(why)) = self.installer.stages.get(&key) {
                let text = tf("Could not install {name}: {error}", &[("name", &self.install_name(&key)), ("error", why)]);
                // (Asked for again from there, but while nothing can be downloaded.)
                match self.install_again(&key) {
                    Some((again, None)) => self.notify_with(text, RED, n("TRY AGAIN"), again),
                    _ => self.notify(text, RED),
                }
            }
        }
        // An install that stopped to ask: a package that turned out to be an installed mod of
        // another id (its own manifest names it), asked about as a package of that id is; or one
        // with archives that do not read. Nothing is installed meanwhile, and its row goes.
        for question in std::mem::take(&mut self.installer.questions) {
            if question.damaged.is_empty() && let Some(why) = self.mods.not_updated_here(question.id()) {
                self.notify(why, WARN);
                question.let_go();
            } else {
                self.ask_to_replace(question);
            }
        }
        let asked: Vec<String> = self.installer.stages.iter().filter(|(_, stage)| **stage == Stage::Asked).map(|(key, _)| key.clone()).collect();
        for key in asked {
            self.installer.stages.remove(&key);
            self.installer.packages.remove(&key);
        }
        for key in std::mem::take(&mut self.installer.finished) {
            // (Installed when it was asked for: an update.)
            let updated = self.updates_requested.remove(&key);
            let brought = self.installer.brought.remove(&key).unwrap_or_default();
            let (units, maps, id) = match self.installer.stages.get(&key) {
                Some(Stage::Done { units, maps, id }) => (*units, *maps, id.clone()),
                _ => (0, 0, key.clone()),
            };
            let ids: Vec<String> = std::iter::once(id.clone()).chain(brought.with.iter().map(|(id, _)| id.clone())).collect();
            if updated || brought.replaced { self.tray.updated(&key); }
            // (Asked for since it was rolled back: no version of it is one left any more.)
            for id in &ids { self.config.mods.rolled_back.remove(id); }
            if let Some(file) = self.installer.from.remove(&key) { self.note_download(&file, ids); }
            self.refresh_mods();
            // (What to press next, where there is something; and what was turned off for it.)
            let mut next = None;
            let mut in_place = None;
            let what = crate::pages::listed(&crate::mod_library::counted(units as u64, maps as u64));
            let text = match crate::catalogue::get(&key).filter(|_| !self.installer.packages.contains_key(&key)) {
                // An update keeps the mod on or off as it was (the next game is the one chosen).
                Some(entry) if updated => with_what(n("{name} is updated: {what}"), n("{name} is updated"), entry.name, &what),
                Some(entry) => {
                    // (The other conversions off, with the mods on that need them.)
                    let off = self.mods.play_conversion(&mut self.config.mods.enabled, &mut self.config.mods.places, entry.id);
                    let off: Vec<String> = off.iter().map(|id| self.mod_name(id)).collect();
                    if self.detection.install().is_some() && !self.game_running() { next = Some((n("PLAY"), Action::PlayMod(id.clone()))); }
                    if off.is_empty() {
                        with_what(n("{name} is installed and on: {what}"), n("{name} is installed, and on."), entry.name, &what)
                    } else {
                        in_place = Some(tf("It is on in place of {others}.", &[("others", &crate::pages::listed(&off))]));
                        tf("{name} is installed and on in place of {others}.", &[("name", &entry.name), ("others", &crate::pages::listed(&off))])
                    }
                }
                None => {
                    let name = self.mods.get(&id).map(|m| crate::supcom::mod_name(&m.info.manifest).to_string()).or_else(|| self.installer.packages.get(&key).cloned()).unwrap_or_else(|| id.clone());
                    // Classic archives are kept intact; their contents are read by the game.
                    let classic = self.mods.get(&id).is_some_and(|m| m.info.path.is_file());
                    // (A mod of computer players alone: no units or maps to count, its players named.)
                    let computers: Vec<String> = self.mods.get(&id).filter(|m| m.computer_players_only)
                        .map(|m| m.info.manifest.computer_players.iter().map(|player| crate::pages::player_name(&m.info.manifest, player).to_string()).collect()).unwrap_or_default();
                    let on = self.config.mods.enabled.contains(&id);
                    if !on { next = Some((n("TURN ON"), Action::EnableMod(id.clone()))); }
                    if classic {
                        if on { tf("{name} is installed, and on.", &[("name", &name)]) }
                            else { tf("{name} is installed: turn it on to play with it", &[("name", &name)]) }
                    } else if let [player] = computers.as_slice() {
                        if on { tf("{name} is installed: {player}, a computer player to choose for any computer's seat.", &[("name", &name), ("player", player)]) }
                            else { tf("{name} is installed: {player}, a computer player to choose for any computer's seat once the mod is on.", &[("name", &name), ("player", player)]) }
                    } else if !computers.is_empty() {
                        let players = crate::pages::listed(&computers);
                        if on { tf("{name} is installed: {players}, computer players to choose for any computer's seat.", &[("name", &name), ("players", &players)]) }
                            else { tf("{name} is installed: {players}, computer players to choose for any computer's seat once the mod is on.", &[("name", &name), ("players", &players)]) }
                    } else {
                        let (with, without) = if brought.replaced { (n("{name} is updated: {what}"), n("{name} is updated")) }
                            else if on { (n("{name} is installed and on: {what}"), n("{name} is installed, and on.")) }
                            else { (n("{name} is installed: {what}. Turn it on to play with it."), n("{name} is installed: turn it on to play with it")) };
                        with_what(with, without, &name, &what)
                    }
                }
            };
            // The mod is the one chosen as the library opens, where it is not on show and lists it.
            // On show, it is as the player has it: what they read, search and scroll to stays, and
            // the card of the mod that came in glows where it is, once they see it.
            let library = self.page == Page::Mods && self.mods_tab == ModsTab::Library;
            let chosen = self.mod_library.selected == id;
            if (!library || chosen) && self.visible_mods().iter().any(|item| item.id == id) { self.mod_library.choose(&id); }
            // (The version it replaced is kept, to roll back to.)
            if (updated || brought.replaced) && self.mods.previous.contains_key(&id) {
                next = Some((n("ROLL BACK"), Action::RollBack(id.clone())));
            } else if next.is_none() && !(library && chosen) {
                next = Some((n("SHOW"), Action::ShowMod(id.clone())));
            }
            let besides: Vec<String> = in_place.into_iter().chain(brought_words(&brought)).collect();
            // (Come in while the game was played: told of once it is over. On the tray, its row says it
            // is in, and has its PLAY: a notice only for what else there is to say.)
            let later = self.came_in_while_playing(&key, &id, &besides);
            if !later && (!self.tray.tells() || !besides.is_empty()) {
                let text = std::iter::once(text).chain(brought_words(&brought)).collect::<Vec<_>>().join("\n");
                let colour = if brought.damaged.is_empty() { GREEN } else { WARN };
                match next {
                    Some((label, action)) => self.notify_with(text, colour, label, action),
                    None => self.notify(text, colour),
                }
            }
            self.celebrate = Some((id, None));
        }
    }

    /// A mod's download installed from where it lies in a mods folder is done with: noted, so that it
    /// is no problem of the folder's from now on, nor offered to be installed again.
    fn note_download(&mut self, file: &Path, mods: Vec<String>) {
        let same = |a: &Path, b: &Path| a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        let (Some(within), Some(name)) = (file.parent(), file.file_name()) else { return };
        let Some(folder) = self.mods.folders.iter().find(|folder| folder.exists && same(&folder.path, within)) else { return };
        let path = folder.path.join(name);
        let downloads = &mut self.config.mods.downloads;
        downloads.retain(|done| done.path != path && done.path.is_file());
        downloads.extend(ta_config::InstalledDownload::of(&path, mods));
    }

    /// Files dropped on the window: a saved game is continued, a replay watched, a skin pack added
    /// to the skins, the game's folder used as the game's; anything else by what it holds, whatever
    /// the page: a map archive's maps imported as a map pack, a mod installed.
    pub(super) fn dropped_files(&mut self, ctx: &egui::Context) {
        self.route_drops(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if self.file_drop_blocked(ctx) {
            if !dropped.is_empty() {
                self.notify("File drops are unavailable while a dialog or key binding is active.", WARN);
            }
            return;
        }
        for path in dropped {
            log::info!("dropped on the window: {}", path.display());
            let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
            match ext.as_str() {
                // (The game opens it once it can be started: until the original game is found,
                // the Play page says how to find it.)
                "tasav" | "tarep" if self.detection.install().is_none() => {
                    let file = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
                    log::info!("{file} not opened: Total Annihilation was not found");
                    self.page = Page::Play;
                    self.notify(tf("{file} opens once Total Annihilation is found: the Play page shows how to find it.", &[("file", &file)]), WARN);
                }
                "tasav" => self.push(Action::PlayWith(vec!["--load".into(), path.into_os_string()])),
                "tarep" => self.push(Action::PlayWith(vec!["--replay".into(), path.into_os_string()])),
                "taskin" => self.push(Action::ImportSkin(path)),
                // The game's folder (or one of its own files' folder: never installed as a mod).
                _ if path.is_dir() && ta_vfs::install::REQUIRED_FILES.iter().any(|f| ta_vfs::install::find_file_ci(&path, f).is_some()) => {
                    self.page = Page::Play;
                    self.use_install_folder(&path);
                }
                _ if path.is_dir() && matches!(crate::detect::validate_picked(&path), crate::detect::Picked::Valid { .. }) => {
                    self.page = Page::Play;
                    self.use_install_folder(&path);
                }
                // Any other folder is a mod; a file is looked at on a thread of its own (an archive
                // opened, a package's listing read), to go where what it holds belongs.
                _ if path.is_dir() => self.push(Action::InstallPackage(path)),
                _ => self.look_at_drop(ctx, path),
            }
        }
    }

    /// A file dropped on the window that is not a battle, a skin pack or the game's folder: what it
    /// holds looked at on a thread of its own, then it goes where that belongs ([`Self::route_drops`]).
    fn look_at_drop(&mut self, ctx: &egui::Context, path: PathBuf) {
        // (Dropped again while it is looked at: it is on its way.)
        if self.drops.iter().any(|look| look.path == path) { return; }
        let (tell, told) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (cache, wake, looked, stopped) = (self.store.dir().join("cache").join("drop-looks"), ctx.clone(), path.clone(), stop.clone());
        let started = std::thread::Builder::new().name("dropped file".into()).spawn(move || {
            let _ = tell.send(dropped_kind(&looked, &cache, &|| stopped.load(Ordering::Relaxed)));
            wake.request_repaint();
        });
        match started {
            // (On the tray in the next frame.)
            Ok(_) => { self.drops.push(Look { path, told, stop }); ctx.request_repaint(); }
            // (Not looked at: installed as a mod, as every file was before they were told apart.)
            Err(_) => self.push(Action::InstallPackage(path)),
        }
    }

    /// The files dropped once looked at: maps alone (a map archive, whatever its name) to the Maps
    /// page's import, as a map pack; anything else installed as a mod.
    fn route_drops(&mut self, ctx: &egui::Context) {
        if self.drops.is_empty() { return; }
        let mut ready = Vec::new();
        self.drops.retain(|look| match look.told.try_recv() {
            Ok((kind, unpacked)) => { ready.push((look.path.clone(), kind, unpacked)); false }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => { ready.push((look.path.clone(), Dropped::Mod, None)); false }
        });
        for (path, kind, unpacked) in ready {
            log::info!("dropped {}: {kind:?}", path.display());
            match kind {
                Dropped::Maps => {
                    self.page = Page::Maps;
                    self.push(Action::Maps(crate::maps::Action::Import(path)));
                }
                // (What was unpacked to look inside goes on to the install.)
                Dropped::Mod => self.install_package(&path, Terms { unpacked, ..Terms::default() }),
            }
        }
        if !self.drops.is_empty() { ctx.request_repaint_after(Duration::from_millis(100)); }
    }

    /// A dialog is open over the page: the launcher's own, or the Mods library's screenshots on
    /// the whole window. (Under one, the page and the shortcuts take no keys.)
    pub(crate) fn dialog_open(&self) -> bool {
        self.mod_lightbox.is_some() || self.question_open()
    }

    /// A dialog of the launcher's own is open: over everything, the Mods library's screenshots on
    /// the whole window too (they are only opened from the page). (Each a modal of its own: not
    /// one of egui's popups, which `modal_open` sees as well.)
    pub(crate) fn question_open(&self) -> bool {
        self.finder.open || self.asking()
    }

    /// One that is not the box for everything, which any of them takes the place of.
    pub(crate) fn asking(&self) -> bool {
        self.profiles.dialog_open() || self.show_shortcuts || self.whats_new.is_some()
            || self.confirm_uninstall.is_some() || self.confirm_roll_back.is_some() || !self.confirm_replace.is_empty() || self.mod_validation.selected.is_some() || self.turn_on_prompt.is_some() || self.battle_prompt.is_some() || self.show_mod_folders || self.confirm_clear_extra || self.mod_set_dialog.is_some()
            || self.confirm_close || self.confirm_end_game || self.confirm_reset.is_some() || self.experience_was.is_some() || self.show_progress
            || self.skins.ask.is_some() || self.supcom.open || self.bench.sharing()
    }

    pub(crate) fn modal_open(&self, ctx: &egui::Context) -> bool {
        self.dialog_open() || egui::Popup::is_any_open(ctx)
    }

    fn file_drop_blocked(&self, ctx: &egui::Context) -> bool {
        self.modal_open(ctx) || (self.page == Page::Settings && self.settings_view.capturing())
    }

    /// A gamepad's input for this frame ([`crate::pad`]): its moves as egui's events, its bumpers'
    /// pages for [`Self::shortcuts`], the system's pointer where its right stick puts it. The pads
    /// are read while the settings have them on, never in a capture, a film or a test; their
    /// input is taken while the window has the focus and no game is running.
    pub(super) fn pad_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let wanted = self.config.gameplay.gamepad && self.capture.is_none() && self.film.is_none() && !cfg!(test);
        if wanted != self.pad.is_some() {
            self.pad = wanted.then(|| crate::pad::Pad::start(ctx));
        }
        let game_running = self.game_running();
        // (Nothing having the focus, the first move goes to the page's main action; under a
        // dialog, to the dialog's first control.)
        let first = if self.modal_open(ctx) { None } else { crate::pad::first_focus(ctx) };
        let Some(pad) = &mut self.pad else { return };
        pad.listen(raw.focused && !game_running);
        let readings = pad.take();
        let moved = crate::pad::mouse_moved(&raw.events);
        let mouse = moved.or_else(|| ctx.input(|i| i.pointer.latest_pos()));
        let screen = raw.screen_rect.map_or_else(|| ctx.content_rect().size(), |r| r.size());
        let time = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
        let focused = ctx.memory(|m| m.focused());
        // (In the box for everything up and down go through what was found, not out of the field.)
        let typing = ctx.text_edit_focused() && !self.finder.open;
        let frame = pad.state.frame(&readings, time, mouse, moved, screen, focused, first, typing, self.config.gameplay.gamepad_deadzone, self.config.gameplay.gamepad_sensitivity);
        raw.events.extend(frame.events);
        self.pad_pages += frame.pages;
        if let Some(at) = frame.cursor {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(at));
        }
        if frame.busy {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    /// Keys: Ctrl+1 to Ctrl+8 the rail's pages in order, Enter plays (on the Play page, while nothing
    /// has the keyboard's focus), F5 looks again (the game, mods, skins, maps or profile of the page
    /// shown). Not while a dialog is open or a key is awaited for an action (Settings, Controls).
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let setting_a_key = self.page == Page::Settings && self.settings_view.capturing();
        // (A pad's bumpers, here as Ctrl+1 to Ctrl+8 are: not under a dialog.)
        let pad_pages = std::mem::take(&mut self.pad_pages);
        if self.modal_open(ctx) || setting_a_key || self.film.is_some() {
            return;
        }
        if pad_pages != 0 {
            let at = super::PAGES.iter().position(|&p| p == self.page).unwrap_or(0) as i32;
            let page = super::PAGES[(at + pad_pages).clamp(0, super::PAGES.len() as i32 - 1) as usize];
            if page != self.page {
                ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Tab);
                self.open_page(page);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.show_shortcuts = true;
            return;
        }
        // Ctrl+1 to Ctrl+8: the rail's pages in order, typing in a box or not (Ctrl and a
        // number type nothing).
        let page = ctx.input_mut(|i| [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8].iter().position(|&k| i.consume_key(Modifiers::COMMAND, k)));
        if let Some(page) = page.map(|n| super::PAGES[n]).filter(|&p| p != self.page) {
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Tab);
            self.open_page(page);
        }
        // (F5 whatever has the focus: it types nothing, and after a search, or for a player on the keys,
        // something always has it.)
        let focused = ctx.memory(|m| m.focused().is_some());
        let telling = self.page == Page::Play && self.start.tells();
        let (enter, f5) = ctx.input_mut(|i| {
            // (As it goes down, not as it repeats: one still held from a dialog's answer starts nothing.)
            let pressed = i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, .. }));
            // (While the page shows that the game was found, a key goes on from there: left to it.)
            let enter = !focused && pressed && !telling && i.consume_key(Modifiers::NONE, Key::Enter);
            (enter, i.consume_key(Modifiers::NONE, Key::F5))
        });
        if enter && self.page == Page::Play && self.detection.install().is_some() && !self.game_running() {
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::BigButton);
            self.push(Action::Play);
        }
        if f5 {
            match self.page {
                Page::Play => self.push(Action::Rescan),
                Page::Mods => self.push(Action::RescanMods),
                Page::Skins => self.push(Action::RescanSkins),
                Page::Maps => self.push(Action::Maps(crate::maps::Action::Rescan)),
                Page::Profile => self.refresh_profile(),
                _ => {}
            }
        }
    }

    /// The question before a mod is removed.
    pub(super) fn uninstall_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_uninstall.clone() else { return };
        let Some(entry) = self.mods.get(&id) else {
            self.confirm_uninstall = None;
            return;
        };
        let (name, path) = (crate::supcom::mod_name(&entry.info.manifest).to_string(), entry.info.path.clone());
        let (needing, _) = self.mods.needed_by(&id, &self.config.mods.enabled);
        // (Those on that need it go off with it, as when it is turned off: said here.)
        let going: Vec<String> = self.mods.dependents_on(&id, &self.config.mods.enabled).iter().map(|other| self.mod_name(other)).collect();
        let needing: Vec<String> = needing.into_iter().filter(|other| !going.contains(other)).collect();
        // (A catalogue mod downloaded by hand has no GET button to install it again.)
        let catalogued = crate::catalogue::get(&id).is_some_and(|entry| entry.file.is_some_and(|file| file.can_download()));
        let before = self.mods.previous.get(&id).map(|version| version_shown(version));
        let title = tf("REMOVE {name}?", &[("name", &name.to_uppercase())]);
        let mut remove = false;
        let response = ta_ui::panel::modal(ctx, "launcher_uninstall", Panel::new(&title).exit(Exit::Close).width((ctx.content_rect().width() - 80.0).clamp(1.0, 560.0)).max_height((ctx.content_rect().height() - 24.0).max(1.0)).lamps(ta_ui::steel::Lamp::Red), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let text = if catalogued {
                t("It goes to the Recycle Bin and out of the load order. Its GET button installs it again.")
            } else {
                t("It goes to the Recycle Bin and out of the load order: put it back from there if you change your mind.")
            };
            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
            // (The version its last update replaced, kept to roll back to, goes there too.)
            if let Some(before) = &before {
                ui.add(egui::Label::new(RichText::new(tf("The version kept from before its last update ({version}) goes with it.", &[("version", before)])).color(TEXT)).wrap());
            }
            // (The mods that need it: those on go off with it; the others cannot come on without it.)
            if !going.is_empty() {
                ui.add(egui::Label::new(RichText::new(tf("What needs it goes off with it: {mods}.", &[("mods", &crate::pages::listed(&going))])).color(WARN)).wrap());
            }
            if !needing.is_empty() {
                ui.add(egui::Label::new(RichText::new(tf("What needs it cannot be turned on without it: {mods}.", &[("mods", &crate::pages::listed(&needing))])).color(STEEL)).wrap());
            }
            ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let blocked = self.removal_blocked_for(&id);
                remove = ui.add_enabled(blocked.is_none(), ActionButton::danger("REMOVE")).disabled_tip(blocked.unwrap_or_default()).clicked();
                if ui.add(ActionButton::primary("KEEP")).clicked() {
                    self.confirm_uninstall = None;
                }
            });
        });
        if remove {
            self.confirm_uninstall = None;
            self.uninstall(&id);
        } else if response.exit {
            self.confirm_uninstall = None;
        }
    }

    /// The question before a mod goes back to the version its last update replaced: the version
    /// installed now goes to the Recycle Bin (no update brings it again where the player installed
    /// it from a file of their own).
    pub(super) fn roll_back_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_roll_back.clone() else { return };
        let (Some(entry), Some(before)) = (self.mods.get(&id), self.mods.previous.get(&id)) else {
            self.confirm_roll_back = None;
            return;
        };
        let (name, now, before) = (crate::supcom::mod_name(&entry.info.manifest).to_string(), version_shown(&entry.info.manifest.version), version_shown(before));
        let title = tf("ROLL BACK {name}?", &[("name", &name.to_uppercase())]);
        let (mut go, mut keep) = (false, false);
        let blocked = self.removal_blocked_for(&id);
        let response = ta_ui::panel::modal(ctx, "launcher_roll_back", Panel::new(&title).exit(Exit::Close).width((ctx.content_rect().width() - 80.0).clamp(1.0, 560.0)).max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let text = tf("{name} goes back to the version its last update replaced ({before}). The version installed now ({now}) goes to the Recycle Bin.", &[("name", &name), ("before", &before), ("now", &now)]);
            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                go = ui.add_enabled(blocked.is_none(), ActionButton::danger("ROLL BACK")).disabled_tip(blocked.unwrap_or_default()).clicked();
                keep = ui.add(ActionButton::primary("KEEP")).clicked();
            });
        });
        if go {
            self.confirm_roll_back = None;
            self.roll_back(&id);
        } else if keep || response.exit {
            self.confirm_roll_back = None;
        }
    }

    /// The question asked now answered no: nothing is installed.
    fn put_question_away(&mut self) {
        if let Some(question) = self.confirm_replace.pop_front() { question.let_go(); }
    }

    /// The question before an install goes on: whether a package the player brought takes the place
    /// of the installed mod of its id, or goes in without what of it does not read. The first of
    /// those waiting, the next asked once it is answered.
    pub(super) fn replace_dialog(&mut self, ctx: &egui::Context) {
        let Some(question) = self.confirm_replace.front().cloned() else { return };
        if !question.damaged.is_empty() {
            return self.damaged_dialog(ctx, question);
        }
        if let Source::Release(entry, path) = &question.source {
            return self.release_dialog(ctx, entry, path.clone(), question.terms);
        }
        let Some(entry) = self.mods.get(question.id()) else {
            // (No longer installed: nothing in its way.)
            self.confirm_replace.pop_front();
            self.installer.start_with(question.source, question.terms);
            return;
        };
        let (name, version, path) = (entry.info.manifest.name.clone(), version_shown(&entry.info.manifest.version), entry.info.path.clone());
        let file = question.source.path().and_then(|path| path.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let title = tf("REPLACE {name}?", &[("name", &name.to_uppercase())]);
        let blocked = self.installer.at_work_on(question.id()).then(|| t("Wait for the mod being installed"));
        let (mut replace, mut keep) = (false, false);
        let response = ta_ui::panel::modal(ctx, "launcher_replace", Panel::new(&title).exit(Exit::Close).width((ctx.content_rect().width() - 80.0).clamp(1.0, 560.0)).max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // (A package is installed as an update is, the version it replaces set aside; an archive
            // of TA's takes the other's place.)
            let args: [(&str, &dyn std::fmt::Display); 3] = [("file", &file), ("name", &name), ("version", &version)];
            let text = if matches!(question.source, Source::Package { .. }) {
                tf("{file} would take the place of the {name} installed now (version {version}), which is kept to roll back to.", &args)
            } else {
                tf("{file} would take the place of the {name} installed now (version {version}): its files would be removed.", &args)
            };
            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                replace = ui.add_enabled(blocked.is_none(), ActionButton::danger("REPLACE")).disabled_tip(blocked.unwrap_or_default()).clicked();
                keep = ui.add(ActionButton::primary("KEEP")).clicked();
            });
        });
        if replace {
            self.confirm_replace.pop_front();
            // (Where the copy it replaces is: the extra folder's in the extra folder.)
            let into = self.mods.update_folder(question.id());
            self.installer.start_with(question.source, Terms { into, ..question.terms });
        } else if keep || response.exit {
            self.put_question_away();
        }
    }

    /// The question before a package goes in without the archives of it that do not read: most
    /// likely a download cut short, whose mod would lack all they hold.
    fn damaged_dialog(&mut self, ctx: &egui::Context, question: Question) {
        let name = self.mods.get(question.id()).map_or_else(|| question.source.name().to_string(), |entry| crate::supcom::mod_name(&entry.info.manifest).to_string());
        let file = question.source.path().and_then(|path| path.file_name()).map_or_else(|| name.clone(), |n| n.to_string_lossy().into_owned());
        let title = tf("INSTALL {name}?", &[("name", &ta_ui::i18n::upper(&name))]);
        let blocked = self.installer.at_work_on(question.id()).then(|| t("Wait for the mod being installed"));
        let (mut go, mut cancel) = (false, false);
        let response = ta_ui::panel::modal(ctx, "launcher_damaged", Panel::new(&title).exit(Exit::Close).width((ctx.content_rect().width() - 80.0).clamp(1.0, 560.0)).max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let line = |ui: &mut egui::Ui, text: String, colour| { ui.add(egui::Label::new(RichText::new(text).color(colour)).wrap()); };
            line(ui, tf("Damaged in {file}: {archives}.", &[("file", &file), ("archives", &few(&question.damaged))]), WARN);
            line(ui, t("The download may be incomplete: get the file again, then install it. What is whole can be installed as it is, but the mod would lack the rest.").to_string(), TEXT);
            if let Some(path) = question.source.path() {
                ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap());
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                go = ui.add_enabled(blocked.is_none(), ActionButton::danger("INSTALL WHAT IS THERE")).disabled_tip(blocked.unwrap_or_default()).clicked();
                cancel = ui.add(ActionButton::primary("CANCEL")).clicked();
            });
        });
        if go {
            self.confirm_replace.pop_front();
            self.installer.start_with(question.source, Terms { as_it_is: true, ..question.terms });
        } else if cancel || response.exit {
            self.put_question_away();
        }
    }

    /// The question before another release of a catalogue mod than the one tested here (one the
    /// player brought, a newer one from its site most likely) installs as that mod: as its update
    /// where it is installed (on or off as it is), else as its install; or, where the file only
    /// looked like one of the mod's, as a mod of its own.
    fn release_dialog(&mut self, ctx: &egui::Context, entry: &'static crate::catalogue::Entry, path: PathBuf, terms: Terms) {
        let installed = self.mods.get(entry.id).map(|m| version_shown(&m.info.manifest.version));
        let file = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let name = entry.name;
        let title = if installed.is_some() { tf("UPDATE {name}?", &[("name", &name.to_uppercase())]) } else { tf("INSTALL {name}?", &[("name", &name.to_uppercase())]) };
        let (mut go, mut own, mut cancel) = (false, false, false);
        let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let own_id = ta_vfs::mods::package_id(&stem);
        let blocked = |id: &str| self.installer.at_work_on(id).then(|| t("Wait for the mod being installed"));
        let (blocked, own_blocked) = (blocked(entry.id), own_id.as_deref().and_then(blocked));
        let response = ta_ui::panel::modal(ctx, "launcher_release", Panel::new(&title).exit(Exit::Close).width((ctx.content_rect().width() - 80.0).clamp(1.0, 560.0)).max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let tried = match entry.file {
                Some(tested) => tf("{file} is not the release of {name} tested here ({version}): TA Reborn has not tried it.", &[("file", &file), ("name", &name), ("version", &tested.version)]),
                None => tf("TA Reborn has not tried {file}.", &[("file", &file)]),
            };
            ui.add(egui::Label::new(RichText::new(tried).color(TEXT)).wrap());
            if let Some(version) = &installed {
                ui.add(egui::Label::new(RichText::new(tf("It takes the place of the {name} installed now (version {version}), on or off as it is.", &[("name", &name), ("version", version)])).color(WARN)).wrap());
            }
            ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                let label = if installed.is_some() { ta_ui::i18n::n("UPDATE") } else { ta_ui::i18n::n("INSTALL") };
                go = ui.add_enabled(blocked.is_none(), ActionButton::primary(label)).disabled_tip(blocked.unwrap_or_default()).clicked();
                own = ui.add_enabled(own_blocked.is_none(), ActionButton::secondary("AS A MOD OF ITS OWN")).hover_tip(tf("Install {file} as a mod by itself, beside {name}", &[("file", &file), ("name", &name)]))
                    .disabled_tip(own_blocked.unwrap_or_default()).clicked();
                cancel = ui.add(ActionButton::secondary("CANCEL")).clicked();
            });
        });
        if go {
            self.confirm_replace.pop_front();
            // (An update keeps the mod on or off; a first install turns it on, as GET does.)
            if installed.is_some() { self.updates_requested.insert(entry.id.to_string()); } else { self.updates_requested.remove(entry.id); }
            let into = self.mods.update_folder(entry.id);
            self.installer.start_with(Source::Release(entry, path), Terms { into, ..terms });
        } else if own {
            self.confirm_replace.pop_front();
            match own_id {
                Some(id) => {
                    let source = Source::Package { path, id, name: stem.trim().to_string() };
                    if self.mods.get(source.id()).is_some() { self.ask_to_replace(Question { terms, ..Question::from(source) }); } else { self.installer.start_with(source, terms); }
                }
                None => self.notify(tf("{path} has no name to install it by", &[("path", &path.display())]), RED),
            }
        } else if cancel || response.exit {
            self.put_question_away();
        }
    }

    /// What is new in a version: the changelog's section for it, in a dialog that scrolls.
    pub(super) fn whats_new_dialog(&mut self, ctx: &egui::Context) {
        let Some((version, notes)) = &self.whats_new else { return };
        let title = tf("WHAT'S NEW IN {version}", &[("version", version)]);
        let height = (ctx.content_rect().height() - 24.0).clamp(1.0, 860.0);
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 820.0);
        let response = ta_ui::panel::modal(ctx, "launcher_whats_new", Panel::new(&title).exit(Exit::Close).width(width).max_height(height), true, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::news::show(ui, notes);
        });
        if response.exit {
            self.whats_new = None;
        }
    }

    /// Files held over the window: what dropping them does, on a plate over everything (the
    /// window behind it dimmed, a dashed green rim breathing round the edge).
    pub(super) fn paint_drop_target(&self, ctx: &egui::Context) {
        if self.file_drop_blocked(ctx) { return; }
        let hovered = ctx.input(|i| i.raw.hovered_files.len());
        if hovered == 0 && !self.show_drop {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("launcher_drop_target")));
        let rim = screen.shrink(12.0);
        let time = ctx.input(|i| i.time) as f32;
        let still = ta_ui::motion::still(ctx) || self.config.gameplay.reduced_flashes;
        let glow = if still { 1.0 } else { 0.7 + 0.3 * (time * 4.0).sin() };
        if !still { ctx.request_repaint(); }
        // (A folder over the page with no game found: that page says what it is.)
        let answered = self.start.answers && self.page == Page::Play;
        if !answered { painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(225)); }
        // The rim: dashes along each side, breathing.
        let dash = Stroke::new(2.0, LIVE.gamma_multiply(glow));
        let step = 22.0;
        let mut x = rim.min.x;
        while x < rim.max.x {
            for y in [rim.min.y, rim.max.y] {
                painter.hline(x..=(x + 12.0).min(rim.max.x), y, dash);
            }
            x += step;
        }
        let mut y = rim.min.y;
        while y < rim.max.y {
            for x in [rim.min.x, rim.max.x] {
                painter.vline(x, y..=(y + 12.0).min(rim.max.y), dash);
            }
            y += step;
        }
        if answered { return; }
        // The plate in the middle: a lamp, the words, what each kind of file does (whatever the
        // page: a file goes where what it holds belongs).
        let lines = [
            t("A skin pack (.taskin): checked and added to your skin library"),
            t("A map archive (.ufo .hpi .zip .7z .rar): its maps imported as a map pack"),
            t("A mod's archive (.zip .rar .7z), a TA archive (.ufo .hpi .gp3) or its folder: installed"),
            t("A saved game or a replay: the game opens it"),
            t("Your Total Annihilation folder: the launcher uses it"),
        ];
        // Keep the backdrop and instructions in one ordered paint layer so the dimmer
        // cannot be sorted above the text on subsequent frames.
        egui::Area::new(Id::new("launcher_drop_target"))
            .order(Order::Foreground).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                Panel::new(t("DROP TO INSTALL"))
                    .width((screen.width() - 96.0).clamp(1.0, 600.0))
                    .max_height((screen.height() - 40.0).max(1.0))
                    .show(ui, |ui| {
                        // Each kind of file in the lettering of a name, what becomes of it under it,
                        // a seam between them. (A line translated without its colon shows whole.)
                        for (i, line) in lines.iter().enumerate() {
                            if i > 0 {
                                let (seam, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), space::M), egui::Sense::hover());
                                ui.painter().add(ta_ui::metal::seam(seam.x_range(), seam.center().y));
                            }
                            let (what, then) = drop_line(line);
                            ui.spacing_mut().item_spacing.y = space::XS;
                            ui.add(egui::Label::new(RichText::new(what).font(strong(14.0)).color(CREAM)).wrap());
                            if let Some(then) = then {
                                ui.add(egui::Label::new(RichText::new(then).font(body(13.5)).color(TEXT)).wrap());
                            }
                        }
                    });
            });
    }
}

/// A line of the drop's plate split at its first colon (a full-width one too) into the kind of
/// file and what becomes of it; whole when it has none.
fn drop_line(line: &str) -> (String, Option<String>) {
    match line.char_indices().find(|&(_, c)| c == ':' || c == '：') {
        Some((at, c)) => {
            let (what, then) = (line[..at].trim(), line[at + c.len_utf8()..].trim());
            if what.is_empty() || then.is_empty() { (line.to_string(), None) } else { (what.to_string(), Some(then.to_string())) }
        }
        None => (line.to_string(), None),
    }
}

/// A sentence about a mod with what it brought (its units and maps, counted), or the one without where it brought
/// neither.
fn with_what(with: &'static str, without: &'static str, name: &str, what: &str) -> String {
    if what.is_empty() { tf(without, &[("name", &name)]) } else { tf(with, &[("name", &name), ("what", &what)]) }
}

/// What to tell of an install besides its mod: the package's other mods that came in with it, and
/// what of it was left out.
fn brought_words(brought: &Brought) -> Vec<String> {
    let mut words = Vec::new();
    if !brought.with.is_empty() {
        let names: Vec<String> = brought.with.iter().map(|(_, name)| name.clone()).collect();
        words.push(tf("With it, from the same package: {mods}.", &[("mods", &few(&names))]));
    }
    if !brought.damaged.is_empty() { words.push(tf("Damaged, and left out: {files}.", &[("files", &few(&brought.damaged))])); }
    if !brought.extras.is_empty() { words.push(tf("In the package, but not installed: {files}.", &[("files", &few(&brought.extras))])); }
    words
}

/// Names listed for a notice: of more than four, the first three, the others counted.
fn few(names: &[String]) -> String {
    if names.len() <= 4 { return crate::pages::listed(names); }
    tf("{names} and {count} more", &[("names", &names[..3].join(", ")), ("count", &(names.len() - 3))])
}

/// A file dropped on the window being looked at, on a thread of its own, to go where what it holds
/// belongs ([`LauncherApp::route_drops`]). Let go of, the look stops.
pub(crate) struct Look {
    path: PathBuf,
    told: std::sync::mpsc::Receiver<(Dropped, Option<Arc<Unpacked>>)>,
    stop: Arc<AtomicBool>,
}

impl Look {
    pub(crate) fn path(&self) -> &Path { &self.path }

    /// What it comes to kept back until the test calls this: so it sees the file being looked into,
    /// however soon the look is done.
    #[cfg(test)]
    pub(crate) fn kept_back(&mut self) -> impl FnOnce() + use<> {
        let (tell, told) = std::sync::mpsc::channel();
        let looked = std::mem::replace(&mut self.told, told);
        move || if let Ok(what) = looked.recv() { let _ = tell.send(what); }
    }
}

impl Drop for Look {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); }
}

/// What a file dropped on the window holds, as it is routed ([`LauncherApp::dropped_files`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dropped {
    /// Maps and what they need alone (their features, those features' pictures, models and
    /// sounds): a map archive, imported as a map pack.
    Maps,
    /// Anything else (or what could not be read): installed as a mod.
    Mod,
}

/// The kinds of file (extensions) the game reads as its data: a package holding one outside what
/// a map needs is a mod. (Its music too: a map pack with a soundtrack beside its maps is a mod, which
/// the map import would refuse.)
const GAME_DATA: &[&str] = &["fbi", "tdf", "gui", "cob", "bos", "3do", "gaf", "wav", "mp3", "ogg", "flac", "pcx", "tnt", "ota", "fnt", "features", "pal", "alp", "lht", "shd"];

/// What a package's listing says it is: maps alone, a mod, or TA archives whose content tells (as
/// map packs are published: an archive of maps, a read-me beside it).
#[derive(Debug, PartialEq, Eq)]
enum Listed { Maps, Mod, Archives }

/// What a package's listing (`paths`, as its unpacker names them) says it is ([`Listed`]).
fn listed_kind(paths: &[String]) -> Listed {
    let (mut maps, mut archives) = (false, false);
    for path in paths {
        let lower = path.to_lowercase().replace('\\', "/");
        let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.last() else { continue };
        // (Its author's manifest: a mod, whatever it holds.)
        if *name == "mod.toml" { return Listed::Mod; }
        let Some((_, extension)) = name.rsplit_once('.') else { continue };
        if ta_vfs::ARCHIVE_EXTENSIONS.contains(&extension) {
            archives = true;
        } else if GAME_DATA.contains(&extension) {
            // (From the last of TA's own folders in its path: `My Maps/maps/moon.tnt`.)
            let data = parts.iter().rposition(|part| ta_vfs::package::TA_FOLDERS.contains(part)).map(|at| parts[at..].join("/"));
            match data {
                Some(data) if crate::maps::map_asset(&data) => maps |= extension == "tnt",
                _ => return Listed::Mod,
            }
        }
    }
    if archives { Listed::Archives } else if maps { Listed::Maps } else { Listed::Mod }
}

/// Whether the TA archive at `path` holds maps and what they need alone (and a map at least).
/// None when it does not open.
fn archive_holds_maps(path: &std::path::Path) -> Option<bool> {
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_archive(path, "dropped").ok()?;
    let mut maps = false;
    for file in vfs.list("", None, true).iter().filter(|file| file.contains('/')) {
        if !crate::maps::map_asset(file) { return Some(false); }
        maps |= file.to_ascii_lowercase().ends_with(".tnt");
    }
    Some(maps)
}

/// The most a package may weigh to be unpacked only to look at what its TA archives hold: a bigger
/// one is taken for a mod (map packs are rarely so big; the installer reads it anyway).
const LOOK_INSIDE: u64 = 256 << 20;

/// What a file dropped on the window is ([`Dropped`]): a TA archive is opened; a package's listing
/// is read, and where it holds TA archives and none of the game's data beside them, it is unpacked
/// into a working folder under `cache` (a package no bigger than [`LOOK_INSIDE`]) and those
/// archives opened: a mod's comes back unpacked, for the install to go on with. A folder is a mod.
fn dropped_kind(path: &std::path::Path, cache: &std::path::Path, stopped: &dyn Fn() -> bool) -> (Dropped, Option<Arc<Unpacked>>) {
    use ta_vfs::package::Unpacker;
    let told = |kind| (kind, None);
    if path.is_dir() { return told(Dropped::Mod); }
    let extension = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if ta_vfs::ARCHIVE_EXTENSIONS.contains(&extension.as_str()) {
        return told(if archive_holds_maps(path) == Some(true) { Dropped::Maps } else { Dropped::Mod });
    }
    if !ta_vfs::PACKAGE_EXTENSIONS.contains(&extension.as_str()) { return told(Dropped::Mod); }
    let Some(unpacker) = Unpacker::find() else { return told(Dropped::Mod) };
    let Ok(paths) = unpacker.list(path) else { return told(Dropped::Mod) };
    match listed_kind(&paths) {
        Listed::Maps => told(Dropped::Maps),
        Listed::Mod => told(Dropped::Mod),
        Listed::Archives => {
            // (A release tested here is a mod: the install checks it before it unpacks it.)
            if std::fs::metadata(path).map_or(true, |meta| meta.len() > LOOK_INSIDE) || crate::getmods::catalogue_release(path).is_some() { return told(Dropped::Mod); }
            let Ok(unpacked) = Unpacked::new(path, cache, "look", stopped) else { return told(Dropped::Mod) };
            let mut found = Vec::new();
            let mut pending = vec![unpacked.content()];
            while let Some(dir) = pending.pop() {
                for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let file = entry.path();
                    if entry.file_type().is_ok_and(|kind| kind.is_dir()) { pending.push(file); }
                    else if ta_vfs::is_archive_name(&file) { found.push(file); }
                }
            }
            // (Every archive maps alone, and a map among them; an empty placeholder or one
            // that does not open makes it a mod's.)
            let all = !found.is_empty() && found.iter().all(|archive| !stopped() && archive_holds_maps(archive) == Some(true));
            if all { told(Dropped::Maps) } else { (Dropped::Mod, Some(Arc::new(unpacked))) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drop's plate shows each kind of file over what becomes of it: split at the first colon,
    /// a full-width one too; a line without one, or with nothing on a side of it, whole.
    #[test]
    fn a_drop_line_is_split_into_the_kind_and_what_becomes_of_it() {
        assert_eq!(drop_line("A saved game or a replay: the game opens it"), ("A saved game or a replay".into(), Some("the game opens it".into())));
        assert_eq!(drop_line("セーブ：ゲームが開きます"), ("セーブ".into(), Some("ゲームが開きます".into())));
        assert_eq!(drop_line("Ein Ordner"), ("Ein Ordner".into(), None));
        assert_eq!(drop_line("Nothing after:"), ("Nothing after:".into(), None));
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|path| path.to_string()).collect()
    }

    /// A package's listing tells a map archive from a mod: maps and their features alone (in any
    /// folder of the package's own), a mod by any other game data or its manifest, and TA archives
    /// alone to be looked inside.
    #[test]
    fn a_packages_listing_tells_maps_from_mods() {
        assert_eq!(listed_kind(&paths(&["Moon Map/maps/Moon.tnt", "Moon Map/maps/Moon.ota", "Moon Map/readme.txt"])), Listed::Maps);
        assert_eq!(listed_kind(&paths(&["maps/moon.tnt", "features/trees/tree.tdf", "anims/trees.gaf", "objects3d/rock.3do"])), Listed::Maps);
        assert_eq!(listed_kind(&paths(&["MapPack.ufo", "readme.txt"])), Listed::Archives, "the archives tell");
        assert_eq!(listed_kind(&paths(&["TotalM/totalm1.ufo", "TotalM/guiM/armcom.gui"])), Listed::Mod, "a folder of its own of game data");
        assert_eq!(listed_kind(&paths(&["units/armcom.fbi", "maps/moon.tnt"])), Listed::Mod);
        assert_eq!(listed_kind(&paths(&["My Maps/mod.toml", "My Maps/maps/moon.tnt"])), Listed::Mod, "its author's manifest");
        assert_eq!(listed_kind(&paths(&["readme.txt", "setup.exe"])), Listed::Mod, "nothing of the game's: the installer says so");
        // (Its music too: maps with a soundtrack are a mod, which the map import would refuse.)
        for track in ["Pack/music/7.mp3", "Pack/music/7.ogg", "Pack/music/7.flac"] {
            assert_eq!(listed_kind(&paths(&["Pack/maps/Moon.tnt", "Pack/maps/Moon.ota", track])), Listed::Mod, "{track}");
        }
    }

    /// A file dropped on the window goes where what it holds belongs, whatever the page: a TA
    /// archive of maps to the map import, one with units (or that does not open) to the mods; a
    /// package of maps likewise, and one whose archives hold maps once looked inside.
    #[test]
    fn a_dropped_file_is_told_by_what_it_holds() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_drops_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("cache");
        let maps = ta_vfs::test_archive::bytes(&[("maps/moon.tnt", b"terrain"), ("maps/moon.ota", b"[GlobalHeader]{}"), ("features/rock.tdf", b"[rock]{}")]);
        let units = ta_vfs::test_archive::bytes(&[("units/armcom.fbi", b"[UNITINFO]{}"), ("maps/moon.tnt", b"terrain")]);
        std::fs::write(dir.join("Moon.ufo"), &maps).unwrap();
        std::fs::write(dir.join("Army.ufo"), &units).unwrap();
        std::fs::write(dir.join("Broken.ufo"), b"not an archive").unwrap();
        let kind = |file: &str| dropped_kind(&dir.join(file), &cache, &|| false).0;
        assert_eq!(kind("Moon.ufo"), Dropped::Maps);
        assert_eq!(kind("Army.ufo"), Dropped::Mod);
        assert_eq!(kind("Broken.ufo"), Dropped::Mod);
        assert_eq!(kind(""), Dropped::Mod, "a folder is a mod");
        if ta_vfs::package::Unpacker::find().is_some() {
            std::fs::write(dir.join("loose.zip"), ta_vfs::test_archive::zip(&[("Moon/maps/moon.tnt", b"terrain"), ("Moon/maps/moon.ota", b"{}")])).unwrap();
            std::fs::write(dir.join("packed.zip"), ta_vfs::test_archive::zip(&[("Moon.ufo", &maps), ("readme.txt", b"a map")])).unwrap();
            std::fs::write(dir.join("army.zip"), ta_vfs::test_archive::zip(&[("Army.ufo", &units)])).unwrap();
            assert_eq!(kind("loose.zip"), Dropped::Maps);
            assert_eq!(kind("packed.zip"), Dropped::Maps, "its archive holds maps alone");
            // (A mod's comes back as it was unpacked, for the install to go on with.)
            let (kind, unpacked) = dropped_kind(&dir.join("army.zip"), &cache, &|| false);
            assert_eq!(kind, Dropped::Mod);
            let unpacked = unpacked.expect("unpacked to look inside");
            assert!(unpacked.content().join("Army.ufo").is_file());
            drop(unpacked);
            assert!(std::fs::read_dir(&cache).map_or(true, |mut entries| entries.next().is_none()), "nothing left of the look inside");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What a package held besides its mod is said with it: its other mods, installed too; what was
    /// left out, the first few by name; in amber where some of it was damaged.
    #[test]
    fn a_finished_install_says_what_was_left_out() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ta_launcher_left_out_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mods/alpha/units")).unwrap();
        std::fs::write(dir.join("mods/alpha/mod.toml"), "id = \"alpha\"\nname = \"Alpha Tanks\"\n").unwrap();
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.config.mods.enabled = vec!["alpha".into()];
        app.installer.packages.insert("alpha".into(), "Three Mods.zip".into());
        let mut said = |brought: Brought| {
            app.installer.brought.insert("alpha".into(), brought);
            app.installer.stages.insert("alpha".into(), Stage::Done { units: 3, maps: 1, id: "alpha".into() });
            app.installer.finished.push("alpha".into());
            app.notice = None;
            app.notices.clear();
            app.installs(&ctx);
            let notice = app.notice.take().or_else(|| app.notices.pop_front()).expect("told");
            (notice.text.lines().map(str::to_string).collect::<Vec<_>>(), notice.color)
        };
        assert_eq!(said(Brought::default()), (paths(&["Alpha Tanks is installed and on: 3 units and 1 map"]), GREEN));
        let (lines, colour) = said(Brought {
            with: vec![("bravo".into(), "Bravo Tanks".into()), ("charlie".into(), "Charlie Ships".into())],
            extras: paths(&["Optional/one.ufo", "Optional/two.ufo", "Optional/three.ufo", "Optional/four.ufo", "Optional/five.ufo"]),
            ..Default::default()
        });
        assert_eq!(lines, ["Alpha Tanks is installed and on: 3 units and 1 map", "With it, from the same package: Bravo Tanks and Charlie Ships.",
            "In the package, but not installed: Optional/one.ufo, Optional/two.ufo, Optional/three.ufo and 2 more."]);
        assert_eq!(colour, GREEN, "nothing wrong with it");
        let (lines, colour) = said(Brought { damaged: paths(&["alpha.ufo"]), ..Default::default() });
        assert_eq!(lines[1..], ["Damaged, and left out: alpha.ufo."]);
        assert_eq!(colour, WARN, "not all is well");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
