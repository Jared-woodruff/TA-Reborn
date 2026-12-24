//! The Profile page: the active commander's service record (its head, with their picture,
//! motto, rank and showcase; its tabs: the overview, the achievements, the campaigns, the
//! battles) and the commanders of this device, to switch between, edit, delete or add to.
//! What it shows is read off the interface's thread when the page is shown.

use egui::{Align, Layout, RichText, Ui, UiBuilder};
use ta_config::profiles::Profile;
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::profiles::{CareerAction, CareerData, CareerTab};

use super::LauncherApp;
use super::profiles::{CareerFile, Details, DetailsFailed, DetailsRead, ProfileTab};
use crate::pages::{Asked, Who, roster};
use crate::pages::roster::{Rank, RowAction, UnreadableAction, unreadable_profiles};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

impl LauncherApp {
    /// Why profiles cannot be switched, edited or deleted now, if they cannot.
    pub(crate) fn profile_blocked(&self) -> Option<&'static str> {
        if self.game_running() {
            Some(t("Close the game first: commanders are switched between games."))
        } else if self.installer.busy() {
            Some(t("Wait for the mod being installed"))
        } else if self.maps.importing() {
            // (A look through the maps, which writes nothing, is begun again for the next commander.)
            Some(t("Wait for the maps being imported"))
        } else if self.supcom.importing() {
            // (What a Supreme Commander import makes is turned on for the commander who asked for
            // it, once made.)
            Some(t("Wait for the Supreme Commander maps being made, then try again."))
        } else if self.supcom.factions.importing() {
            Some(t("Wait for the Supreme Commander factions being made, then try again."))
        } else if self.supcom.music.importing() {
            Some(t("Wait for the Supreme Commander music being made, then try again."))
        } else if self.supcom.menus.importing() {
            Some(t("Wait for the Supreme Commander menus being made, then try again."))
        } else if self.skins.working() {
            // (Every switch begins a look through the skins: were it waited for, the rows would go down a
            // line and up again under the pointer.)
            Some(t("Wait for the current skin operation to finish, then try again."))
        } else if self.skins.editor.as_ref().is_some_and(|e| e.changed()) {
            Some(t("Save or close the skin you are editing first"))
        } else { None }
    }

    /// Whether the active commander's record is read, or cannot be.
    #[cfg(test)]
    pub(super) fn profile_read(&self) -> bool {
        self.profiles.active.is_none() || self.profiles.details.is_some() || self.profiles.details_error.is_some()
    }

    pub(super) fn profile_page(&mut self, ui: &mut Ui) {
        self.take_in_pictures(ui.ctx());
        let Some(profile) = self.profiles.active.clone() else {
            self.no_profile(ui);
            return;
        };
        self.load_profile_details(ui.ctx());
        self.profiles.poll_details();
        // (In a page that scrolls whole, a short window or a large interface, everything is laid out at its
        // own height, without scrolls of its own.)
        let natural = self.profiles.natural;
        let tall = if natural { 420.0 } else { ui.available_height() };
        let tab = self.profile_tabs(ui);
        let sight = if natural { tall } else { ui.available_height() };
        match tab {
            // (These two have the commander's plate at their head, and scroll as one with it.)
            ProfileTab::Overview | ProfileTab::Commanders => {
                let whole = |ui: &mut Ui, app: &mut Self| {
                    let top = ui.cursor().min.y;
                    app.profile_plate(ui, &profile, tall);
                    ui.add_space(space::S);
                    if tab == ProfileTab::Commanders { app.commanders(ui) } else { app.record(ui, &profile, tab, true, sight - (ui.cursor().min.y - top)) }
                };
                if natural {
                    whole(ui, self);
                } else {
                    let area = self.record_scroll(ui, if tab == ProfileTab::Commanders { "commanders" } else { "overview" });
                    ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| whole(ui, self));
                }
            }
            _ => {
                if let CareerFile::Damaged(error) = self.profiles.career_file.clone() {
                    self.career_problem(ui, &error);
                }
                self.record_problem(ui);
                self.record(ui, &profile, tab, natural, sight);
            }
        }
    }

    /// The page's heading and its tabs, in one row (the tabs alone where the two do not fit).
    fn profile_tabs(&mut self, ui: &mut Ui) -> ProfileTab {
        let mut tab = self.profiles.tab;
        crate::pages::page_head(ui, n("PROFILE"), |ui| {
            widgets::segmented_fill(ui, &mut tab, &[(ProfileTab::Overview, n("OVERVIEW")), (ProfileTab::Achievements, n("ACHIEVEMENTS")),
                (ProfileTab::Campaign, n("CAMPAIGN")), (ProfileTab::History, n("MATCH HISTORY")), (ProfileTab::Commanders, n("COMMANDERS"))]);
        });
        self.profiles.tab = tab;
        tab
    }

    /// The commander's plate, by what is known of them until their record is read; or what is wrong with it.
    fn profile_plate(&mut self, ui: &mut Ui, profile: &Profile, tall: f32) {
        if let CareerFile::Damaged(error) = self.profiles.career_file.clone() {
            self.career_problem(ui, &error);
            return;
        }
        let career = self.profiles.details.as_ref().map(|details| &details.record.career).or_else(|| self.profiles.known_career(&profile.id)).cloned();
        let portrait = self.profiles.picture(profile).and_then(|path| ta_ui::portrait::texture_at(ui.ctx(), path));
        let ground = self.home_ground(ui.ctx(), career.as_ref());
        let who = Who { profile, career: career.as_ref(), portrait, ground, blocked: self.profile_blocked() };
        let asked = self.plate.show(ui, &mut self.foundry, &who, tall, self.capture.is_some());
        self.record_problem(ui);
        self.record_asked(profile, asked);
    }

    /// Why the record could not be read, where it could not, and another try.
    fn record_problem(&mut self, ui: &mut Ui) {
        let (None, Some(error)) = (&self.profiles.details, &self.profiles.details_error) else { return };
        let mut retry = false;
        widgets::card(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(tf("Could not load profile: {error}", &[("error", &ta_ui::profiles::first_line(error))])).color(RED)).wrap());
            retry = ui.add(ActionButton::secondary("TRY AGAIN")).clicked();
        });
        if retry { self.profiles.details_error = None; }
    }

    /// Does what the player `asked` for in the service record of `profile`.
    fn record_asked(&mut self, profile: &Profile, asked: Option<Asked>) {
        match asked {
            Some(Asked::Edit) => self.profiles.edit(true),
            Some(Asked::Folder) => if let Some(dir) = self.profiles.store.as_ref().and_then(|s| s.data_dir(&profile.id).ok()) {
                self.push(super::Action::OpenFolder(dir));
            },
            Some(Asked::Battles) => self.profiles.tab = ProfileTab::History,
            Some(Asked::Achievements) => self.profiles.tab = ProfileTab::Achievements,
            Some(Asked::Achievement(index)) => if let Some(a) = ta_config::achievements::ALL.get(index) {
                self.profiles.view.achievement(a.id);
                self.profiles.tab = ProfileTab::Achievements;
            },
            Some(Asked::Showcase(list)) => self.set_showcase(&list),
            Some(Asked::Watch(path)) => self.watch_replay(&path),
            Some(Asked::Picture(path)) => self.push(super::Action::OpenPath(path)),
            Some(Asked::Play(args)) => self.push(super::Action::PlayWith(args)),
            None => {}
        }
    }

    /// The part of the service record the `tab` shows, once it is read; `natural`: at its own height, with no
    /// scroll of its own. `room`: how much of the page's height is left for what is in sight at first.
    fn record(&mut self, ui: &mut Ui, profile: &Profile, tab: ProfileTab, natural: bool, room: f32) {
        self.profiles.view.tab = match tab {
            ProfileTab::Achievements => CareerTab::Achievements,
            ProfileTab::Campaign => CareerTab::Campaign,
            ProfileTab::History => CareerTab::History,
            _ => CareerTab::Overview,
        };
        self.profiles.view.natural = natural;
        // (One asked for from elsewhere: a notice, the plate, a capture.)
        if tab == ProfileTab::Achievements && let Some(a) = self.profiles.view.take_achievement().and_then(ta_config::achievements::find) {
            self.case.choose(a.index());
        }
        // (Its cards lie on the page's backdrop: cut at the scroll's edges as a page's are.)
        self.profiles.view.backdrop = Some(BG);
        // (Out of its place while it is drawn: what is drawn of it asks the launcher for pictures.)
        let Some(details) = self.profiles.details.take() else {
            if self.profiles.details_error.is_none() && !matches!(self.profiles.career_file, CareerFile::Damaged(_)) { record_loading(ui); }
            return;
        };
        let asked = match tab {
            ProfileTab::Overview => self.overview(ui, &details.record, room),
            ProfileTab::Achievements => self.medals(ui, profile, &details.record, natural),
            ProfileTab::History => self.annals(ui, &details.record, details.read(), natural),
            // (The campaigns come after the rest of it.)
            ProfileTab::Campaign if !details.campaigns_read() => {
                record_loading(ui);
                None
            }
            ProfileTab::Campaign => self.campaigns(ui, &details.record, natural),
            _ => self.profiles.view.body(ui, profile, &details.record).map(|action| match action {
                CareerAction::Showcase(list) => Asked::Showcase(list),
                CareerAction::Watch(path) => Asked::Watch(path),
            }),
        };
        self.profiles.details = Some(details);
        self.record_asked(profile, asked);
    }

    /// WATCH on a match in the history: its replay, asked about first when it was made with other
    /// mods, as the Play page's WATCH is. One gone since the record was read is said so, and the
    /// record read again.
    fn watch_replay(&mut self, path: &std::path::Path) {
        match crate::battles::read_record(path) {
            Some(record) => self.open_battle(record, "--replay"),
            None => {
                let gone = !path.is_file();
                self.notify(if gone { t("That replay is no longer there: it was moved or deleted.") } else { t("That replay could not be read.") }, AMBER);
                if gone { self.profiles.stale_details(); }
            }
        }
    }

    /// The commander's service record cannot be read: what that means, the file's own words, and
    /// the ways out (a fresh career, the damaged one kept; the folder, to repair it; reading it
    /// again).
    fn career_problem(&mut self, ui: &mut Ui, error: &str) {
        let blocked = self.profile_blocked();
        let folder = self.profiles.store.as_ref().zip(self.profiles.active.as_ref()).and_then(|(s, p)| s.data_dir(&p.id).ok());
        let (mut fresh, mut retry, mut open) = (false, false, false);
        widgets::card_accent(ui, Some(RED), |ui| {
            ui.horizontal(|ui| {
                widgets::status_mark(ui, widgets::Mark::Error);
                ui.label(RichText::new(t("YOUR SERVICE RECORD COULD NOT BE READ")).font(strong(13.0)).color(RED).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
            });
            ui.add(egui::Label::new(RichText::new(t("Your career file (career.toml) is damaged: your rank, XP, achievements and match history cannot be shown, and battles cannot start, as they could not be recorded. Start a fresh career (the damaged file is kept in your profile folder), or repair the file or put back a copy of it, and try again."))
                .color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(ta_ui::profiles::first_line(error)).font(mono(11.5)).color(STEEL)).wrap())
                .hover_tip(error);
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let start = ui.add_enabled(blocked.is_none(), ActionButton::primary("START A FRESH CAREER…"));
                fresh = match blocked { Some(why) => start.disabled_tip(why), None => start.hover_tip(t("Asked first: the damaged file is kept")) }.clicked();
                open = folder.is_some() && ui.add(ActionButton::secondary("OPEN PROFILE FOLDER")).clicked();
                retry = ui.add(ActionButton::secondary("TRY AGAIN")).hover_tip(t("Read your service record again, if you have repaired it")).clicked();
            });
        });
        if fresh { self.profiles.confirm_fresh = true; }
        if open && let Some(dir) = folder { self.push(super::Action::OpenFolder(dir)); }
        if retry { self.profiles.reread_career(); }
    }

    /// No profile chosen: an invitation to make one, and what a commander's record holds; with this device's
    /// profiles that cannot be read, and what can be done with them.
    fn no_profile(&mut self, ui: &mut Ui) {
        crate::pages::page_head(ui, n("PROFILE"), |_| {});
        let whole = |ui: &mut Ui, app: &mut Self| {
            let world = app.posters.world(ui.ctx());
            let error = app.profiles.error.as_ref().map(|error| tf("Could not load profile: {error}", &[("error", &ta_ui::profiles::first_line(error))]));
            if roster::invitation(ui, world, error.as_deref(), app.profile_blocked()) {
                app.profiles.edit(false);
            }
            if !app.profiles.unreadable.is_empty() {
                ui.add_space(space::M);
                let picked = unreadable_profiles(ui, &app.profiles.unreadable, app.profile_blocked());
                app.unreadable_picked(picked);
            }
            ui.add_space(space::M);
            roster::promises(ui);
        };
        if self.profiles.natural {
            whole(ui, self);
        } else {
            let area = self.record_scroll(ui, "no_profile");
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| whole(ui, self));
        }
    }

    /// The scroll of a part of the record, down to the page's foot (a capture's, as far down as it asks for).
    pub(crate) fn record_scroll(&self, ui: &Ui, part: &str) -> egui::ScrollArea {
        let area = egui::ScrollArea::vertical().id_salt(("record", part)).max_height(ui.available_height()).auto_shrink([false, false]);
        match self.capture_scroll {
            Some(offset) => area.vertical_scroll_offset(offset),
            None => area,
        }
    }

    /// Reads the record and the careers of this device's commanders on a worker: once, and again
    /// when they may have changed ([`super::profiles::Profiles::stale_details`]), one read at a time.
    fn load_profile_details(&mut self, ctx: &egui::Context) {
        let due = self.profiles.details.is_none() || self.profiles.details_stale;
        if !due || self.profiles.details_error.is_some() || self.profiles.details_pending.is_some() { return; }
        let Some(store) = self.profiles.store.clone() else {
            self.profiles.details_error = Some(t("Choose a profile first.").to_string());
            return;
        };
        let Some(id) = self.profiles.active.as_ref().map(|p| p.id.clone()) else { return };
        let others: Vec<String> = self.profiles.list.iter().map(|p| p.id.clone()).collect();
        let install = self.detection.install().map(|i| i.root.clone());
        let enabled = self.config.mods.enabled.clone();
        let available: Vec<_> = self.mods.mods.iter().map(|m| m.info.clone()).collect();
        self.profiles.details_stale = false;
        let (send, receive) = std::sync::mpsc::channel();
        let context = ctx.clone();
        std::thread::spawn(move || {
            // (Whether it is still waited for: not once another commander has taken over.)
            let tell = |read: DetailsRead| {
                let heard = send.send(read).is_ok();
                context.request_repaint();
                heard
            };
            let record = (|| -> Result<Details, DetailsFailed> {
                // (The career first, read once: it is the commander's too, and one that cannot be
                // read is told apart from their other files.)
                let (career, history) = store.career_with_history(&id).map_err(|e| DetailsFailed { career: true, error: e.to_string() })?;
                let record = CareerData::around(&store, &id, career, history).map_err(|e| DetailsFailed { career: false, error: e.to_string() })?;
                // (The other commanders' ranks; the active one's career is the record's.)
                let mut careers = std::collections::BTreeMap::new();
                let mut unreadable = std::collections::BTreeSet::new();
                for other in others.iter().filter(|other| **other != id) {
                    match store.career(other) {
                        Ok(career) => { careers.insert(other.clone(), career); }
                        Err(_) => { unreadable.insert(other.clone()); }
                    }
                }
                careers.insert(id.clone(), record.career.clone());
                Ok(Details::new(record, careers, unreadable))
            })();
            let heard = match record {
                Ok(details) => tell(DetailsRead::Record(Box::new(details))),
                Err(failed) => { tell(DetailsRead::Failed(failed)); false }
            };
            if !heard { return; }
            // (The campaigns after it: the game is mounted with its mods for them, which takes
            // longer than all the rest.)
            let campaigns = install.map_or(Ok(Vec::new()), |install| {
                let game = ta_vfs::mods::mount_enabled(Some(&install), ta_vfs::builtin_dir().as_deref(), &enabled, &available);
                game.install.map_err(|e| e.to_string())?;
                game.mods.map_err(|e| e.to_string())?;
                Ok(ta_data::mission::campaigns(&game.vfs).into_iter().map(|c|
                    ta_ui::profiles::CampaignSummary { id: c.id, title: c.title,
                        maps: c.missions.iter().map(|m| m.file.rsplit_once('.').map_or(m.file.as_str(), |(stem, _)| stem).to_string()).collect(),
                        missions: c.missions.into_iter().map(|m| m.name).collect() }).collect())
            });
            tell(DetailsRead::Campaigns(campaigns));
        });
        self.profiles.details_pending = Some(receive);
    }

    /// The achievements the active profile shows, as they are now to be.
    fn set_showcase(&mut self, list: &[String]) {
        let (Some(store), Some(id)) = (self.profiles.store.clone(), self.profiles.active.as_ref().map(|p| p.id.clone())) else { return };
        match store.set_showcase(&id, list) {
            Ok(profile) => self.profiles.active = Some(profile),
            Err(error) => self.notify(tf("Could not update profile: {error}", &[("error", &ta_ui::profiles::error_text(&error))]), RED),
        }
    }

    /// The commanders of this device, a row each, and a new one.
    fn commanders(&mut self, ui: &mut Ui) {
        let blocked = self.profile_blocked();
        ui.horizontal(|ui| {
            ui.label(widgets::caption("COMMANDERS ON THIS DEVICE"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let new = ui.add_enabled(blocked.is_none(), ActionButton::secondary("NEW PROFILE").height(30.0));
                let new = match blocked { Some(why) => new.disabled_tip(why), None => new.hover_tip(t("Someone else playing here keeps their own settings, saves and career")) };
                if new.clicked() { self.profiles.edit(false); }
            });
        });
        if let Some(why) = blocked { ui.add(egui::Label::new(RichText::new(why).color(STEEL).size(12.0)).wrap()); }
        if let Some(error) = &self.profiles.list_error {
            ui.add(egui::Label::new(RichText::new(tf("The profiles' folder could not be read: {error}", &[("error", &ta_ui::profiles::first_line(error))])).color(AMBER).size(12.0)).wrap());
        }
        let active = self.profiles.active.as_ref().map(|p| p.id.clone());
        let list = self.profiles.list.clone();
        // (The last readable commander stays: another, readable, takes over first.)
        let only = match (list.len() <= 1, self.profiles.unreadable.is_empty()) {
            (false, _) => None,
            (true, true) => Some(t("The only profile cannot be deleted: create another first.")),
            (true, false) => Some(t("Create another profile first: the other profiles on this device cannot be read, so none can take over.")),
        };
        // (Chosen, a commander has EDIT where SWITCH TO was: not for the second click of a double click.)
        let place = egui::Id::new("profile_commanders");
        let fresh = ta_ui::fresh::turned(ui.ctx(), place, place.with(&active));
        let mut chosen = None;
        // (The lands of those in sight.)
        let careers = self.profiles.details.as_ref().map_or(&self.profiles.known.0, |d| &d.careers);
        let (top, sight) = (ui.cursor().min.y, ui.clip_rect());
        let in_sight = |k: usize| sight.y_range().intersects(egui::Rangef::from(top + k as f32 * (roster::ROW + roster::APART)..=top + (k + 1) as f32 * (roster::ROW + roster::APART)));
        let lands: Vec<String> = list.iter().enumerate().filter(|(k, _)| in_sight(*k)).filter_map(|(_, entry)| careers.get(&entry.id).and_then(roster::homeland)).map(str::to_string).collect();
        self.want_lands(ui.ctx(), lands);
        let (foundry, stills) = (&mut self.foundry, &self.stills);
        let mut rows = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = roster::APART;
            for entry in &list {
                let is_active = active.as_deref() == Some(entry.id.as_str());
                let details = self.profiles.details.as_ref();
                let career = details.map_or(&self.profiles.known.0, |d| &d.careers).get(&entry.id)
                    .or_else(|| (is_active && self.profiles.career_file == CareerFile::Read).then_some(&self.profiles.career));
                let unreadable = details.map_or(&self.profiles.known.1, |d| &d.unreadable).contains(&entry.id)
                    || (is_active && matches!(self.profiles.career_file, CareerFile::Damaged(_)));
                let rank = if unreadable { Rank::Unreadable } else { career.map_or(Rank::Unknown, Rank::Of) };
                let picture = self.profiles.picture(entry);
                // (A row's buttons are known by whose they are, not by their place among the rows made:
                // the keyboard's focus stays with its commander as the list goes by.)
                let place = UiBuilder::new().id(ui.id().with(("commander", &entry.id)));
                let land = career.and_then(roster::homeland).and_then(|map| crate::pages::land_of(ui.ctx(), stills, map));
                let row = roster::Row { entry, rank, picture, land, active: is_active, blocked, only, fresh };
                if let Some(action) = ui.scope_builder(place, |ui| roster::commander_row(ui, foundry, &row)).inner {
                    chosen = Some((entry.id.clone(), action));
                }
            }
        };
        // (Those that cannot be read after them.)
        let unreadable = &self.profiles.unreadable;
        let mut picked = None;
        let mut all = |ui: &mut Ui| {
            rows(ui);
            if !unreadable.is_empty() {
                ui.add_space(6.0);
                picked = unreadable_profiles(ui, unreadable, blocked);
            }
        };
        all(ui);
        match chosen {
            Some((id, RowAction::Switch)) => { self.switch_profile(&id); }
            Some((_, RowAction::Edit)) => self.profiles.edit(true),
            Some((id, RowAction::Delete)) => self.profiles.confirm_delete = Some(id),
            None => {}
        }
        self.unreadable_picked(picked);
    }

    /// What was asked of a profile that cannot be read: its folder opened, or it removed (asked
    /// first).
    fn unreadable_picked(&mut self, picked: Option<(String, std::path::PathBuf, UnreadableAction)>) {
        match picked {
            Some((_, folder, UnreadableAction::Open)) => self.push(super::Action::OpenFolder(folder)),
            Some((id, _, UnreadableAction::Remove)) => self.profiles.confirm_delete = Some(id),
            None => {}
        }
    }

    /// Asks before a profile goes to the Recycle Bin.
    pub(super) fn delete_profile_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.profiles.confirm_delete.clone() else { return };
        // (A commander, or a profile that cannot be read: its folder is all there is of it.)
        let (name, title, folder) = if let Some(entry) = self.profiles.list.iter().find(|p| p.id == id) {
            (entry.name.clone(), tf("DELETE {name}?", &[("name", &ta_ui::i18n::upper(&entry.name))]), self.profiles.store.as_ref().and_then(|s| s.data_dir(&entry.id).ok()))
        } else if let Some(entry) = self.profiles.unreadable.iter().find(|p| p.id == id) {
            (t("The unreadable profile").to_string(), t("DELETE THE UNREADABLE PROFILE?").to_string(), Some(entry.folder.clone()))
        } else {
            self.profiles.confirm_delete = None;
            return;
        };
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 520.0);
        let max_height = (ctx.content_rect().height() - 24.0).max(1.0);
        let blocked = self.profile_blocked();
        let mut delete = false;
        let response = ta_ui::panel::modal(ctx, "launcher_profile_delete", Panel::new(&title).exit(Exit::Close).width(width).max_height(max_height).accent(RED), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(t("Their settings, saved games, replays, career and achievements go to the Recycle Bin: put them back from there if you change your mind. Their pictures stay in your Pictures folder."))
                .color(TEXT)).wrap());
            if let Some(folder) = &folder { ui.add(egui::Label::new(RichText::new(folder.display().to_string()).font(mono(12.0)).color(STEEL)).wrap()); }
            if let Some(why) = blocked { ui.add(egui::Label::new(RichText::new(why).color(AMBER).size(12.0)).wrap()); }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                delete = ui.add_enabled(blocked.is_none(), ActionButton::danger("DELETE")).clicked();
                if ui.add(ActionButton::secondary("KEEP")).clicked() { self.profiles.confirm_delete = None; }
            });
        });
        if delete {
            self.profiles.confirm_delete = None;
            self.delete_profile(&id, &name);
        } else if response.exit {
            self.profiles.confirm_delete = None;
        }
    }

    /// Moves a profile to the Recycle Bin (one that cannot be read too); the active one hands over
    /// to another commander first. (The last one stays: the launcher's settings are a commander's.)
    pub(super) fn delete_profile(&mut self, id: &str, name: &str) {
        use ta_ui::recycle::Outcome;
        if let Some(why) = self.profile_blocked() { self.notify(why.to_string(), AMBER); return; }
        let Some(store) = self.profiles.store.clone() else { return };
        if self.profiles.active.as_ref().is_some_and(|p| p.id == id) {
            // (Each of the others in turn, until one takes over: one whose settings cannot be read
            // is passed over.)
            let others: Vec<String> = self.profiles.list.iter().filter(|p| p.id != id).map(|p| p.id.clone()).collect();
            if !others.iter().any(|next| self.switch_profile(next)) { return; }
        }
        let remove = |dir: std::path::PathBuf| if cfg!(test) {
            // (Tests leave this computer's Recycle Bin alone.)
            std::fs::remove_dir_all(&dir).map(|()| Outcome::Deleted).map_err(|e| e.to_string())
        } else { ta_ui::recycle::recycle(&dir) };
        match store.release(id).map_err(|e| ta_ui::profiles::error_text(&e)).and_then(remove) {
            Ok(Outcome::Kept) => self.notify(tf("{name} is left where it is", &[("name", &name)]), AMBER),
            Ok(outcome) => {
                log::info!("removed profile {id} ({outcome:?})");
                let text = match outcome {
                    Outcome::Recycled => tf("{name} is removed (it is in the Recycle Bin)", &[("name", &name)]),
                    _ => tf("{name} is deleted (it could not go to the Recycle Bin)", &[("name", &name)]),
                };
                self.notify(text, AMBER);
            }
            Err(error) => {
                log::warn!("removing profile {id}: {error}");
                self.notify(tf("Could not remove {name}: {error}", &[("name", &name), ("error", &error)]), RED);
            }
        }
        self.profiles.refresh();
    }
}

/// The record, or its campaigns, on their way.
fn record_loading(ui: &mut Ui) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new(t("Loading service record…")).color(STEEL));
        ta_ui::panel::busy_bar(ui);
    });
}
