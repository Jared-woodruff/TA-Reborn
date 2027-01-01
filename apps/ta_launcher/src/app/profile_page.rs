//! The Profile page: the active commander's service record and the commanders of this device, to switch between,
//! edit, delete or add to. Their name and the parts of the record at its head; under it at the left the commander's
//! plate (`pages::plate`) and a screen with what the part holds, at the right what is chosen of that.
//! What it shows is read off the interface's thread when the page is shown.

use std::collections::HashMap;

use egui::{Align, Id, Layout, Rect, RichText, Ui, UiBuilder, pos2, vec2};
use ta_config::profiles::{Career, Profile};
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::panel::{Exit, Panel};
use ta_ui::steel;
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::profiles::CareerData;

use super::profiles::{CareerFile, Details, DetailsFailed, DetailsRead, ProfileTab};
use super::{LauncherApp, Page};
use crate::library::head::{self, Head, Lead, Main, Tab};
use crate::library::menu::{Icon, Menu};
use crate::library::screen::{self, Between, Notice, Screen, Share, Stand, by};
use crate::library;
use crate::pages::{Asked, Who, medals, plate, roster};
use crate::pages::roster::{Invitation, Known, Rank, RowAction, Ways};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The least width for what is chosen to stand beside the record.
const SPLIT: f32 = 760.0;
/// The least the screen under the commander's plate has of the page, with the wall over it: a row of medals and the
/// next one's head.
const LIST: f32 = 240.0;
/// The parts of a service record, in the order of their buttons.
const PARTS: [(ProfileTab, &str); 4] = [(ProfileTab::Overview, n("OVERVIEW")), (ProfileTab::Achievements, n("MEDALS")), (ProfileTab::Campaign, n("CAMPAIGN")), (ProfileTab::History, n("BATTLES"))];

/// What can be done with a profile, in the menu at the page's edge.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice { Edit, Folder, New }

/// How what is chosen in a part of the record shares its screen: a picture, what there is to say of it, one thing to do
/// with it, and under that what is nearly earned. None: the part has nothing beside it.
fn share(tab: ProfileTab, weight: f32) -> Option<Share> {
    let near = Some(Notice { least: (230.0, 290.0), tall: (132.0, 178.0), named: true });
    let share = |words, between, notice| Share { words, shape: 0.8, least: 0.4, between, lone: true, notice };
    match tab {
        ProfileTab::Overview => Some(share((96.0, 124.0), Between::Bar, near)),
        ProfileTab::Achievements => Some(share((126.0, 166.0), Between::Glass, near)),
        ProfileTab::History => Some(share((160.0, 200.0), Between::Bar, None)),
        // (A briefing is to be read: its picture is a wide one, but where a large window has the room for both.)
        ProfileTab::Campaign => Some(Share { shape: if weight < 0.95 { 0.64 } else { 0.84 }, least: 0.34, ..share((150.0, 216.0), Between::Bar, None) }),
        ProfileTab::Commanders => Some(Share { lone: false, ..share((172.0, 218.0), Between::Bar, None) }),
    }
}

/// The campaigns in the player's language as the game tells them: in the words of the mods that translate them, else in
/// TA Reborn's own, else in those the player's copy has (German, French, Spanish and Italian).
struct Told { code: String, mods: HashMap<String, String>, own: HashMap<String, String> }

impl Told {
    /// Of the game mounted in `vfs` with the mods `enabled`.
    fn of(vfs: &ta_vfs::Vfs, enabled: &[String], available: &[ta_vfs::mods::ModInfo]) -> Told {
        let code = ta_ui::i18n::language();
        let order = ta_vfs::mods::resolve_load_order(enabled, available).unwrap_or_default();
        let folders: Vec<_> = order.iter().filter(|m| m.kind == ta_vfs::mods::ModKind::Directory).map(|m| m.path.clone()).collect();
        Told { mods: ta_data::lang::merged(&folders, &code), own: ta_data::lang::own(vfs, &code), code }
    }

    fn say(&self, text: &str) -> String {
        let text = text.trim();
        self.mods.get(text).cloned().unwrap_or_else(|| match ta_ui::i18n::td(text) {
            same if same == text => self.own.get(text).cloned().unwrap_or_else(|| text.to_string()),
            said => said.to_string(),
        })
    }

    /// What the briefing of the mission in `file` says: nothing where there is none.
    fn briefing(&self, vfs: &ta_vfs::Vfs, file: &str) -> ta_ui::profiles::Briefing {
        use ta_data::mission::{Mission, briefing_in};
        Mission::load(vfs, file).and_then(|mission| briefing_in(vfs, &mission.brief, &self.code, &|line| self.say(line))).unwrap_or_default().into()
    }
}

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
        let ctx = ui.ctx().clone();
        let wide = ui.available_width() >= SPLIT;
        let tab = self.profile_head(ui, &profile, wide);
        widgets::passing(ui, |ui| {
            if let CareerFile::Damaged(error) = self.profiles.career_file.clone() { self.career_problem(ui, &error); }
            self.record_problem(ui);
        });
        // (With a record that cannot be read there is nothing to show but the commanders.)
        let damaged = matches!(self.profiles.career_file, CareerFile::Damaged(_));
        if damaged && tab != ProfileTab::Commanders {
            library::needs(ui, Page::Profile, 0.0);
            return;
        }

        // The commander's plate over every part of their record as long as the window has the height for a list under it;
        // else over the overview alone, the page scrolling as a whole. (By the window's own height: the page's goes by
        // what was asked for the frame before.)
        let weight = screen::weight(&ctx);
        let (over, tall, gap) = (Screen::over(weight), plate::tall(weight), by(weight, 6.0, 10.0).round());
        // (Which of the list is shown, and what is looked for in it, on the wall over its screen.)
        let sifted = matches!(tab, ProfileTab::Achievements | ProfileTab::History);
        let control = head::control(weight).round();
        let clear = (steel::reach(weight) + 4.0).round();
        let list = LIST + match tab {
            ProfileTab::Achievements => medals::strip_room(wide, weight),
            // (With no room beside the list, what can be done with a commander is under it.)
            ProfileTab::Commanders if !wide => control + deeds_clear(weight),
            _ => 0.0,
        };
        let whole = over + tall + if sifted { clear + control } else { gap } + list;
        let frame = super::FramePlan::of(&ctx);
        let sight = super::page_bounds(Page::Profile, frame.page, frame.compact).height() - (ui.cursor().top() - ui.max_rect().top());
        let plated = !damaged && (tab == ProfileTab::Overview || sight >= whole);
        let open = by(weight, 2.0, 6.0).round();
        library::needs(ui, Page::Profile, if plated { whole } else { list + if sifted { open + control } else { 0.0 } });
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
        let (left, stand) = match share(tab, weight).filter(|_| wide) {
            Some(share) => {
                let (left, right) = library::side_by_side(&ctx, room);
                (left, Some(Stand::of(&ctx, right, false, share)))
            }
            None => (room, None),
        };
        let screened = plated.then(|| screen::of(&ctx, left.with_max_y((left.min.y + over + tall).min(left.max.y))));
        let tools = sifted.then(|| {
            let top = screened.map_or(left.min.y + open, |screen| screen.path.max.y + clear);
            Rect::from_min_size(pos2(left.min.x, top), vec2(left.width(), control))
        });
        let top = tools.map_or(screened.map_or(left.min.y, |screen| screen.path.max.y + gap), |tools| tools.max.y).min(left.max.y - over - 40.0);
        let list = screen::of(&ctx, left.with_min_y(top));

        // (The conduits first, only where there is a screen at both their ends.)
        if let Some(stand) = &stand {
            let clear = steel::reach(weight) + 4.0;
            let meets = |screen: &Screen, y: f32| (screen.path.min.y + clear..=screen.path.max.y - clear).contains(&y);
            let heights: Vec<f32> = stand.joints(true).into_iter().filter(|&y| meets(&list, y) || screened.as_ref().is_some_and(|screen| meets(screen, y))).collect();
            screen::links(ui, &heights, (left.max.x, stand.screen.path.min.x), Some(stand.screen.path.max.x));
        }
        if let Some(screen) = &screened { self.profile_plate(ui, &profile, screen); }
        let mut under = ui.new_child(UiBuilder::new().id_salt("record").max_rect(left.with_min_y(top)).layout(Layout::top_down(Align::Min)));
        if tab == ProfileTab::Commanders {
            self.commanders(&mut under, &list, stand.as_ref());
        } else {
            self.record(&mut under, &profile, tab, &list, stand.as_ref(), tools.unwrap_or(left));
        }
        screen::taken(ui, room);
    }

    /// The page's head: whose record it is and its parts as buttons; over what is chosen the way to this device's other
    /// commanders, and in a menu what else can be done with a profile. In a page too narrow for that, all of it side by
    /// side. The part shown.
    fn profile_head(&mut self, ui: &mut Ui, profile: &Profile, wide: bool) -> ProfileTab {
        let blocked = self.profile_blocked();
        let mut tab = self.profiles.tab;
        let commanders = tab == ProfileTab::Commanders;
        let tabs = PARTS.map(|(_, label)| Tab { label: t(label).to_string(), some: false, wrong: None });
        let mut at = PARTS.iter().position(|(part, _)| *part == tab).unwrap_or(PARTS.len());
        let mut menu = Menu::bare();
        menu.add(n("EDIT PROFILE"), Icon::Edit, Choice::Edit).unless(blocked);
        menu.add(n("OPEN PROFILE FOLDER"), Icon::Folder, Choice::Folder);
        menu.rule();
        menu.add(n("NEW PROFILE"), Icon::New, Choice::New).unless(blocked);
        let name = upper_name(&profile.name);
        let fits = head::tabs_fit(ui, &tabs, n("COMMANDERS"), ui.available_width());
        let mut all = |ui: &mut Ui| {
            let [a, b, c, d] = PARTS;
            widgets::segmented_fill(ui, &mut tab, &[a, b, c, d, (ProfileTab::Commanders, n("COMMANDERS"))]);
        };
        let lead = if fits { Lead::Tabs { title: &name, tabs: &tabs, at: &mut at, trouble: None, apart: true } } else { Lead::Own { width: f32::INFINITY, draw: &mut all } };
        let main = fits.then(|| Main {
            label: n("CHANGE COMMANDER"), short: n("COMMANDERS"), tip: t("The commanders of this device: switch to another, make a new one"), why_not: None, lit: false, on: commanders, adds: false,
        });
        let asked = Head { id: Id::new("profile_head"), beside: wide && fits, lead, search: None, choice: None, filters: None, list: None, dice: None, main, menu }.show(ui);
        if fits && let Some((part, _)) = PARTS.get(at) { tab = *part; }
        if asked.main { tab = if commanders { ProfileTab::Overview } else { ProfileTab::Commanders }; }
        match asked.chosen {
            Some(Choice::Edit) => self.profiles.edit(true),
            Some(Choice::New) => self.profiles.edit(false),
            Some(Choice::Folder) => if let Some(dir) = self.profiles.store.as_ref().and_then(|store| store.data_dir(&profile.id).ok()) {
                self.push(super::Action::OpenFolder(dir));
            },
            None => {}
        }
        self.profiles.tab = tab;
        tab
    }

    /// The commander's plate on its `screen`, by what is known of them until their record is read.
    fn profile_plate(&mut self, ui: &mut Ui, profile: &Profile, screen: &Screen) {
        let career = self.career_of(profile);
        let portrait = self.profiles.picture(profile).and_then(|path| ta_ui::portrait::texture_at(ui.ctx(), path));
        let who = Who { profile, career: career.as_ref(), portrait };
        let asked = self.plate.show(ui, &mut self.foundry, &who, screen, self.capture.is_some());
        self.record_asked(asked);
    }

    /// The career of the commander on show: as the record has it, else as it was last known.
    fn career_of(&self, profile: &Profile) -> Option<Career> {
        self.profiles.details.as_ref().map(|details| &details.record.career).or_else(|| self.profiles.known_career(&profile.id)).cloned()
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

    /// Does what the player `asked` for in the service record.
    fn record_asked(&mut self, asked: Option<Asked>) {
        match asked {
            Some(Asked::Edit) => self.profiles.edit(true),
            Some(Asked::Battles) => self.profiles.tab = ProfileTab::History,
            Some(Asked::Battle(id)) => {
                self.annals.choose(&id);
                self.profiles.tab = ProfileTab::History;
            }
            Some(Asked::Achievements) => self.profiles.tab = ProfileTab::Achievements,
            Some(Asked::ToEarn) => {
                self.case.still_to_earn();
                self.profiles.tab = ProfileTab::Achievements;
            }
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

    /// A part of the service record, once it is read: what it holds on the `list`'s screen, over that its `tools`, what is
    /// chosen of it where that `stand`s.
    fn record(&mut self, ui: &mut Ui, profile: &Profile, tab: ProfileTab, list: &Screen, stand: Option<&Stand>, tools: Rect) {
        // (One asked for from elsewhere: a notice, the plate, a capture.)
        if tab == ProfileTab::Achievements && let Some(a) = self.profiles.view.take_achievement().and_then(ta_config::achievements::find) {
            self.case.choose(a.index());
        }
        // (Out of its place while it is drawn: what is drawn of it asks the launcher for pictures.)
        let Some(details) = self.profiles.details.take() else {
            record_loading(ui, list, self.profiles.details_error.is_none());
            if let Some(stand) = stand { stand.unlit(ui); }
            return;
        };
        let asked = match tab {
            ProfileTab::Achievements => self.medals(ui, profile, &details.record, list, stand, tools),
            ProfileTab::History => self.annals(ui, &details.record, details.read(), list, stand, tools),
            // (The campaigns come after the rest of it.)
            ProfileTab::Campaign if !details.campaigns_read() => {
                record_loading(ui, list, true);
                if let Some(stand) = stand { stand.unlit(ui); }
                None
            }
            ProfileTab::Campaign => self.campaigns(ui, &details.record, details.read(), list, stand),
            ProfileTab::Overview | ProfileTab::Commanders => self.overview(ui, profile, &details.record, list, stand),
        };
        self.profiles.details = Some(details);
        self.record_asked(asked);
    }

    /// WATCH on a match in the history: its replay, asked about first when it was made with other
    /// mods, as the Play page's WATCH is. One gone since the record was read is said so, and the
    /// record read again.
    fn watch_replay(&mut self, path: &std::path::Path) {
        match crate::battles::read_record(path) {
            Some(record) => self.open_battle(record, "--replay"),
            None => {
                let gone = !path.is_file();
                self.notify(if gone { t("That replay is no longer there: it was moved or deleted.") } else { t("That replay could not be read.") }, WARN);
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
                ui.label(RichText::new(t("YOUR SERVICE RECORD COULD NOT BE READ")).font(strong(13.0)).color(RED));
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

    /// Nobody commands: on a device with profiles, one of them to choose or to see to; else an invitation to make the
    /// first.
    fn no_profile(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let weight = screen::weight(&ctx);
        let some = !self.profiles.list.is_empty() || !self.profiles.unreadable.is_empty();
        let (title, about) = if some {
            (n("COMMANDERS"), n("The commanders of this device: switch to another, make a new one"))
        } else {
            (n("PROFILE"), n("Your profile keeps your settings, saves and career separate from other players on this device."))
        };
        let menu: Menu<Choice> = Menu::bare();
        Head { id: Id::new("profile_head"), beside: false, lead: Lead::Title { title, about, count: None }, search: None, choice: None, filters: None, list: None, dice: None, main: None, menu }.show(ui);
        let problem = self.profiles.error.as_ref().map(|error| tf("Could not load profile: {error}", &[("error", &ta_ui::profiles::first_line(error))]));
        let over = Screen::over(weight);
        if some {
            let wide = ui.available_width() >= SPLIT;
            library::needs(ui, Page::Profile, over + LIST + if wide { 0.0 } else { head::control(weight).round() + deeds_clear(weight) });
            let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
            let (left, stand) = match share(ProfileTab::Commanders, weight).filter(|_| wide) {
                Some(share) => {
                    let (left, right) = library::side_by_side(&ctx, room);
                    (left, Some(Stand::of(&ctx, right, false, share)))
                }
                None => (room, None),
            };
            let mut list = screen::of(&ctx, left);
            if let Some(problem) = &problem { screen::noted(ui, &mut list, problem, WARN); }
            if let Some(stand) = &stand { screen::links(ui, &stand.joints(true), (left.max.x, stand.screen.path.min.x), Some(stand.screen.path.max.x)); }
            let mut under = ui.new_child(UiBuilder::new().id_salt("record").max_rect(left).layout(Layout::top_down(Align::Min)));
            self.commanders(&mut under, &list, stand.as_ref());
            screen::taken(ui, room);
            return;
        }
        let invitation = Invitation::of(ui, ui.available_width(), weight, problem.as_deref());
        library::needs(ui, Page::Profile, over + invitation.least());
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
        let world = self.posters.world(&ctx);
        if invitation.show(ui, &screen::of(&ctx, room), world, self.profile_blocked()) { self.profiles.edit(false); }
        screen::taken(ui, room);
    }

    /// Reads the record and the careers of this device's commanders on a worker: once, and again
    /// when they may have changed ([`super::profiles::Profiles::stale_details`]) or the language has (the campaigns are
    /// told in it), one read at a time.
    fn load_profile_details(&mut self, ctx: &egui::Context) {
        let language = ta_ui::i18n::generation();
        let due = self.profiles.details.is_none() || self.profiles.details_stale || self.profiles.details_language.is_some_and(|read| read != language);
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
        self.profiles.details_language = Some(language);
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
                let told = Told::of(&game.vfs, &enabled, &available);
                Ok(ta_data::mission::campaigns(&game.vfs).into_iter().map(|c|
                    ta_ui::profiles::CampaignSummary { id: c.id, title: told.say(&c.title).replace(" - ", " \u{2013} "),
                        briefings: c.missions.iter().map(|m| told.briefing(&game.vfs, &m.file)).collect(),
                        maps: c.missions.iter().map(|m| m.file.rsplit_once('.').map_or(m.file.as_str(), |(stem, _)| stem).to_string()).collect(),
                        missions: c.missions.into_iter().map(|m| told.say(&m.name)).collect() }).collect())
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

    /// The commanders of this device on the `list`'s screen, then its profiles that cannot be read; the chosen one where they
    /// `stand`, else what can be done with them in a row under the list.
    fn commanders(&mut self, ui: &mut Ui, list: &Screen, stand: Option<&Stand>) {
        let blocked = self.profile_blocked();
        let mut screen = *list;
        let row = stand.is_none().then(|| {
            let row = screen.path.with_min_y(screen.path.max.y - head::control(screen.weight).round());
            screen.path.max.y = (row.min.y - deeds_clear(screen.weight)).max(screen.path.min.y + 40.0);
            row
        });
        if let Some(error) = &self.profiles.list_error {
            screen::noted(ui, &mut screen, &tf("The profiles' folder could not be read: {error}", &[("error", &ta_ui::profiles::first_line(error))]), WARN);
        }
        let active = self.profiles.active.as_ref().map(|p| p.id.clone());
        let (entries, unreadable) = (self.profiles.list.clone(), self.profiles.unreadable.clone());
        let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).chain(unreadable.iter().map(|entry| entry.id.as_str())).collect();
        let place = |id: &Option<String>| id.as_deref().and_then(|id| ids.iter().position(|other| *other == id));
        let mut chosen = place(&self.profiles.looked).or(place(&active)).unwrap_or(0);
        let (careers, lost) = self.profiles.details.as_ref().map_or((&self.profiles.known.0, &self.profiles.known.1), |details| (&details.careers, &details.unreadable));
        let ranked = |entry: &Profile| {
            let own = active.as_deref() == Some(entry.id.as_str());
            if lost.contains(&entry.id) || (own && matches!(self.profiles.career_file, CareerFile::Damaged(_))) { return Rank::Unreadable; }
            let career = careers.get(&entry.id).or_else(|| (own && self.profiles.career_file == CareerFile::Read).then_some(&self.profiles.career));
            career.map_or(Rank::Unknown, Rank::Of)
        };
        let pictured = |ctx: &egui::Context, entry: &Profile| self.profiles.picture(entry).and_then(|path| ta_ui::portrait::texture_at(ctx, path));

        let headed = [(n("COMMANDERS ON THIS DEVICE"), entries.len()), (n("PROFILES THAT CANNOT BE READ"), unreadable.len())];
        let sections: Vec<library::Section<'_>> = headed.into_iter().filter(|(_, count)| *count > 0)
            .map(|(title, count)| library::Section { title, note: None, count, star: false, tally: &[] }).collect();
        let counts: Vec<usize> = sections.iter().map(|section| section.count).collect();
        let high = roster::row_height(screen.weight, screen.view().height(), ids.len());
        let layout = library::bays(&screen, &counts, |width| library::rows(width, high));
        let reveal = self.capture_scroll.map(|offset| ((offset / high) as usize).min(ids.len().saturating_sub(1)));
        let mut pressed = None;
        library::sections(ui, Id::new("commander_list"), &screen, &sections, layout, reveal, |ui, at, rect| {
            let response = match entries.get(at) {
                Some(entry) => {
                    let known = Known { entry, rank: ranked(entry), portrait: pictured(ui.ctx(), entry), active: active.as_deref() == Some(entry.id.as_str()) };
                    roster::commander_row(ui, rect, &known, at == chosen)
                }
                None => roster::unreadable_row(ui, rect, &unreadable[at - entries.len()], at == chosen),
            };
            if response.clicked() { pressed = Some(at); }
            response
        });
        if let Some(at) = pressed { chosen = at; }

        // What can be done with the chosen one. (The last readable commander stays: another, readable, takes over first.)
        let only = match (entries.len() <= 1, unreadable.is_empty()) {
            (false, _) => None,
            (true, true) => Some(t("The only profile cannot be deleted: create another first.")),
            (true, false) => Some(t("Create another profile first: the other profiles on this device cannot be read, so none can take over.")),
        };
        // (Chosen, a commander has EDIT where SWITCH TO was: not for the second click of a double click.)
        let place = Id::new("profile_commanders");
        let fresh = ta_ui::fresh::turned(ui.ctx(), place, place.with(&active));
        let ways = Ways { blocked, only, fresh };
        let asked = match entries.get(chosen) {
            Some(entry) => {
                let rank = ranked(entry);
                let career = if let Rank::Of(career) = rank { Some(career.clone()) } else { None };
                let rank = match &career { Some(career) => Rank::Of(career), None if matches!(rank, Rank::Unreadable) => Rank::Unreadable, None => Rank::Unknown };
                let known = Known { entry, rank, portrait: pictured(ui.ctx(), entry), active: active.as_deref() == Some(entry.id.as_str()) };
                match (stand, row) {
                    (Some(stand), _) => self.told_commander(ui, &known, ways, stand),
                    (None, Some(row)) => roster::commander_deeds(ui, &known, ways, (row, None)),
                    (None, None) => None,
                }
            }
            None => match (unreadable.get(chosen.saturating_sub(entries.len())), stand, row) {
                (Some(entry), Some(stand), _) => self.told_unreadable(ui, entry, blocked, stand),
                (Some(entry), None, Some(row)) => roster::unreadable_deeds(ui, entry, blocked, (row, None)),
                _ => None,
            },
        };
        let id = ids.get(chosen).map(|id| id.to_string());
        self.profiles.looked = id.clone();
        let (Some(asked), Some(id)) = (asked, id) else { return };
        match asked {
            RowAction::Switch => { self.switch_profile(&id); }
            RowAction::Edit => self.profiles.edit(true),
            RowAction::New => self.profiles.edit(false),
            RowAction::Delete => self.profiles.confirm_delete = Some(id),
            RowAction::Open => if let Some(entry) = unreadable.iter().find(|entry| entry.id == id) { self.push(super::Action::OpenFolder(entry.folder.clone())); },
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
        let response = ta_ui::panel::modal(ctx, "launcher_profile_delete", Panel::new(&title).exit(Exit::Close).width(width).max_height(max_height).lamps(ta_ui::steel::Lamp::Red), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(t("Their settings, saved games, replays, career and achievements go to the Recycle Bin: put them back from there if you change your mind. Their pictures stay in your Pictures folder."))
                .color(TEXT)).wrap());
            if let Some(folder) = &folder { ui.add(egui::Label::new(RichText::new(folder.display().to_string()).font(mono(12.0)).color(STEEL)).wrap()); }
            if let Some(why) = blocked { ui.add(egui::Label::new(RichText::new(why).color(WARN).size(12.0)).wrap()); }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                delete = ui.add_enabled(blocked.is_none(), ActionButton::danger("DELETE")).clicked();
                if ui.add(ActionButton::primary("KEEP")).clicked() { self.profiles.confirm_delete = None; }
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
        if let Some(why) = self.profile_blocked() { self.notify(why.to_string(), WARN); return; }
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
            Ok(Outcome::Kept) => self.notify(tf("{name} is left where it is", &[("name", &name)]), WARN),
            Ok(outcome) => {
                log::info!("removed profile {id} ({outcome:?})");
                let text = match outcome {
                    Outcome::Recycled => tf("{name} is removed (it is in the Recycle Bin)", &[("name", &name)]),
                    _ => tf("{name} is deleted (it could not go to the Recycle Bin)", &[("name", &name)]),
                };
                self.notify(text, WARN);
            }
            Err(error) => {
                log::warn!("removing profile {id}: {error}");
                self.notify(tf("Could not remove {name}: {error}", &[("name", &name), ("error", &error)]), RED);
            }
        }
        self.profiles.refresh();
    }
}

/// Between the list of commanders and the row of buttons under it.
fn deeds_clear(weight: f32) -> f32 {
    (steel::reach(weight) + 6.0).round()
}

/// The record, or its campaigns, on their way to the `screen` they will be on (`busy`); or nothing of them to come.
fn record_loading(ui: &Ui, screen: &Screen, busy: bool) {
    screen::unlit(ui, screen, busy.then(|| t("Loading service record…")));
    if busy {
        let (view, inset) = (screen.view(), screen.inset());
        let rail = Rect::from_min_size(view.min + vec2(inset, inset + 26.0), vec2((view.width() - 2.0 * inset).clamp(20.0, 320.0), 10.0));
        ta_ui::progress::paint(ui, rail, None, true);
    }
}
