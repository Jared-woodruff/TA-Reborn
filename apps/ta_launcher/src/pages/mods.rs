//! The Mods page: one library of the catalogue's mods and those installed, as rows (or cards) on
//! its great screen, to search, filter and order, each with the plate that turns it on and off; the
//! chosen mod on a screen beside them (in their place on a narrow page): its picture, what it is and
//! what it changes, what can be done with it on the wall under that, and what its check came to on a
//! small screen last. A right-click on a card or a row (or Shift+F10) opens what can
//! be done with that mod. Mods the player hid leave the library (and its counts) for its HIDDEN
//! view, as they were otherwise: installed, on or off. The load order of the mods that are on is
//! the page's other view (`mod_order.rs`); the mod folders open in a dialog.

use std::cell::RefCell;

use egui::{Align, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::rows::{Row, Rows, Under};
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::getmods::{self, Deed, Does};
use super::{mod_wall, path_label, sentence};
use crate::app::{Action, LauncherApp, ModsTab};
use crate::catalogue::{CatalogueSort, Entry, Fit};
use crate::getmods::Stage;
use crate::library::head::{self, Count, Head};
use crate::library::menu::{self, Icon, Menu};
use crate::library::screen::{self, Screen, Share, Stand, by};
use crate::library::{self, Fact, Section};
use crate::mod_library::{self, Filter, Item, Sort, View};
use crate::modlist::{self, Resolution};
use crate::theme::*;
use crate::widgets::{self, ActionButton, Glyph, Mark};

/// From this width the details stand beside the library; below it they take its place.
pub(super) const SPLIT: f32 = 760.0;
/// A card's picture, over its width.
const WELL: f32 = 0.55;
/// How its screen is shared between the chosen mod's picture and what is said of it.
const SHARE: Share = Share { words: (150.0, 216.0), shape: 0.57, least: 0.3, between: screen::Between::Bar, lone: false, notice: Some(screen::Notice::line((330.0, 380.0))) };

/// Which mods the library lists, by name.
const MOD_FILTERS: [(Filter, &str); 5] = [(Filter::All, n("ALL")), (Filter::Installed, n("INSTALLED")), (Filter::Enabled, n("ON")), (Filter::Updates, n("UPDATES")), (Filter::PlaysWell, n("PLAYS WELL"))];

fn mods_head_id() -> Id {
    Id::new("mods_head")
}

/// What the menu in the page's head does.
#[derive(Clone, Debug)]
enum HeadChoice {
    Do(Action),
    /// The dialog of the folders mods are looked for in.
    Folders,
}

/// The Mods page's context menu (the library's cards and rows, the load order's rows).
pub(super) fn mod_menu_id() -> Id {
    Id::new("mod_library_menu")
}

/// What a mod's context menu does.
#[derive(Clone, Debug)]
pub(super) enum ModChoice {
    /// Its details: in the library's place on a narrow page (from the load order, the library's).
    Details,
    /// What its buttons do.
    Do(Action),
    /// To this place in the load order.
    Move(usize),
}

const MANIFEST_EXAMPLE: &str = "id = \"my_mod\"\nname = \"My Mod\"\nversion = \"1.0\"\nauthors = [\"You\"]\ndescription = \"What it changes\"\ndepends = []      # ids that must be enabled too\nload_after = []   # ids to load before this one, if enabled";

/// A mod's version, where it says something to the player: not a package's that was checked against nothing, nor
/// an import's (its converter's).
pub(super) fn version_told(manifest: &ta_vfs::mods::ModManifest) -> Option<&str> {
    Some(manifest.version.trim()).filter(|version| getmods::known(version) && crate::supcom::import_tab(manifest).is_none())
}

impl LauncherApp {
    pub(crate) fn mods_page(&mut self, ui: &mut Ui) {
        self.media.start(self.store.dir().join("cache").join("moddb"), self.offline);
        let ctx = ui.ctx().clone();
        // (The window back in front: mods changed by hand meanwhile, an update unpacked into a mods
        // folder, are found, and their versions seen.)
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let was = ctx.data(|data| data.get_temp::<bool>(Id::new("mods_page_focused")));
        ctx.data_mut(|data| data.insert_temp(Id::new("mods_page_focused"), focused));
        if focused && was == Some(false) { self.discover_mods(); }
        // (The installs' news is taken in by the app, whatever the page.)
        if self.media.poll(&ctx) { ctx.request_repaint(); }
        self.mod_media.get_mut().poll(&ctx);
        self.mod_library.changes.poll(&ctx);
        self.mod_library.shares.poll();
        // (A mod's screenshots on the whole window, over the page: first, to take its keys. Closed
        // as asked, the keys go back to the screenshot they were opened from once the page takes
        // them again, a frame after: egui lets go of the keys of a widget under a dialog.)
        let back = ctx.data_mut(|data| {
            let back = data.get_temp::<Id>(lightbox_back_id());
            data.remove::<Id>(lightbox_back_id());
            back
        });
        if let Some(back) = back.filter(|_| self.mod_lightbox.is_none()) { ctx.memory_mut(|memory| memory.request_focus(back)); }
        self.mod_lightbox_ui(ui);
        let now = ctx.input(|i| i.time);
        if self.celebrate.as_ref().and_then(|(_, seen)| *seen).is_some_and(|seen| ((now - seen) as f32) < getmods::CELEBRATION) {
            ta_ui::motion::next_frame(&ctx, std::time::Duration::from_millis(33));
        }
        let back = self.mods_head(ui);
        widgets::passing(ui, |ui| {
            self.mod_problems(ui);
            self.hidden_note(ui);
            self.game_folder_offers(ui);
            // (The Supreme Commander imports made by an older TA Reborn: UPDATE ALL; or, once, the
            // import offered where the game is found and nothing of it is imported.)
            self.supcom_offers(ui);
        });
        match self.mods_tab {
            ModsTab::Library => self.mod_library_view(ui, back),
            ModsTab::LoadOrder => self.load_order_view(ui),
        }
    }

    /// The page's head: its name; its two views as tabs, the library and the load order of the mods that are on
    /// (with a lamp while they cannot be loaded together); the mark that unfolds the last scan's problems, where it
    /// found any; over the library its search and its filters (unfolded under it: [`Self::mod_filters`]); UPDATE ALL
    /// while updates wait, else INSTALL FROM FILE…, and in the menu after it all that is done to the mods as a whole.
    /// A mod's details in the library's place (a narrow page): the way back to it in the tabs' place, true once it is
    /// taken.
    fn mods_head(&mut self, ui: &mut Ui) -> bool {
        let id = mods_head_id();
        let library = self.mods_tab == ModsTab::Library;
        let details = library && ui.available_width() < SPLIT && self.mod_library.details_open && !self.mod_library.selected.is_empty();
        let mut menu = Menu::bare();
        menu.add(n("INSTALL FROM FILE…"), Icon::File, HeadChoice::Do(Action::BrowsePackage)).note(t("Install a mod you have downloaded (or drop it on this window)"));
        menu.add(n("SUPREME COMMANDER…"), Icon::Planet, HeadChoice::Do(Action::SupcomOpen(crate::supcom::Tab::Factions))).note(t(crate::supcom::BUTTON_NOTE));
        menu.rule();
        menu.add(n("MOD FOLDERS…"), Icon::Folder, HeadChoice::Folders).note(t("The folders mods are looked for in"));
        menu.add(n("RESCAN"), Icon::Again, HeadChoice::Do(Action::RescanMods)).keys("F5").note(t("Look for new or changed mods (F5)"));
        // The library's number: how many of its mods are listed, while a search or a filter leaves some out.
        let hidden_view = self.mod_library.hidden_view;
        let total = mod_library::counts(&self.mods, &self.config.mods.hidden).0;
        let shown = if library && !hidden_view && self.mod_library.filters_set() { self.visible_mods().len() } else { total };
        let count = Count::of(shown, total, String::new());
        // (Mods that cannot be loaded together: LOAD ORDER marked with a lamp, as the rail's MODS is with its "!".)
        let wrong = self.load_order_broken().then(|| t("The mods that are on cannot be loaded together: what is wrong is shown here, with what puts it right"));
        let tabs = [head::Tab { label: tf("LIBRARY · {n}", &[("n", &count.shown)]), some: count.some, wrong: None },
            head::Tab { label: tf("LOAD ORDER · {n}", &[("n", &self.config.mods.enabled.len())]), some: false, wrong }];
        let mut tab = if library { 0 } else { 1 };
        let (mut problems, problems_label) = (problems_open(ui.ctx()), tf("PROBLEMS · {n}", &[("n", &self.mods.problems.len())]));
        let was_open = problems;
        let trouble = (!self.mods.problems.is_empty()).then(|| head::Trouble { label: &problems_label, count: self.mods.problems.len(), open: &mut problems,
            tip: t(if was_open { "Fold the problems away" } else { "What the last look through the mod folders found wrong" }) });
        let (mut back, back_width) = (false, ta_ui::panel::back_button_width(ui, "ALL MODS"));
        let mut draw_back = |ui: &mut Ui| back = ta_ui::panel::back_button(ui, "ALL MODS").clicked();
        let lead = if details { head::Lead::Own { width: back_width, draw: &mut draw_back } } else { head::Lead::Tabs { title: t(n("MODS")), tabs: &tabs, at: &mut tab, trouble, apart: false } };
        let set = self.mod_filters_set();
        let mut open = self.mod_library.filters_open.unwrap_or(false);
        let was = open;
        let updates = if hidden_view { 0 } else { self.updates_offered() };
        let update_all = tf("UPDATE ALL · {n}", &[("n", &updates)]);
        let main = if updates > 0 { head::Main { label: &update_all, short: &update_all, tip: t("Download and install the tested releases newer than yours"), why_not: None, lit: true, on: false, adds: true } }
            else { head::Main { label: n("INSTALL FROM FILE…"), short: n("INSTALL…"), tip: t("Install a mod you have downloaded (or drop it on this window)"), why_not: None, lit: false, on: false, adds: true } };
        let tools = library && !details;
        let shortcuts = tools && self.search_shortcuts_allowed(ui);
        let asked = Head {
            id, beside: library && ui.available_width() >= SPLIT, lead, menu, choice: None, dice: None, main: Some(main), list: None,
            search: tools.then(|| head::Search { query: &mut self.mod_library.query, id: Id::new("mod_library_search"), hint: t("Search mods"), about: t("Search mods"), shortcuts, among: false }),
            filters: tools.then_some(head::Filters { open: &mut open, set: &set }),
        }.show(ui);
        self.mods_tab = if tab == 0 { ModsTab::Library } else { ModsTab::LoadOrder };
        if open != was { self.mod_library.filters_open = Some(open); }
        if problems != was_open { ui.ctx().data_mut(|data| data.insert_temp(problems_id(), problems)); }
        if asked.main { self.push(if updates > 0 { Action::UpdateAll } else { Action::BrowsePackage }); }
        // (Down, or Enter, from the search: to the first mod it found.)
        if asked.went.is_some() && let Some(first) = self.visible_mods().first() {
            self.mod_library.choose(&first.id);
            ui.memory_mut(|memory| memory.request_focus(Id::new(("mod_card", &first.id))));
        }
        match asked.chosen {
            Some(HeadChoice::Do(action)) => self.push(action),
            Some(HeadChoice::Folders) => self.show_mod_folders = true,
            None => {}
        }
        head::drawer(ui, id, open && tools, |ui| self.mod_filters(ui));
        back
    }

    /// The library's filters set, by name, for the head to count and to tell.
    fn mod_filters_set(&self) -> Vec<String> {
        let mut set = Vec::new();
        if self.mod_library.filter != Filter::All { set.push(MOD_FILTERS.iter().find(|(filter, _)| *filter == self.mod_library.filter).map_or("", |(_, name)| t(name)).to_string()); }
        if self.mod_library.computers { set.push(t("COMPUTER PLAYERS").to_string()); }
        if self.mod_library.hidden_view { set.push(hidden_label()); }
        set
    }

    /// How many mods UPDATE ALL would update, where it can be offered now. A hidden mod's update is on its own
    /// card, in HIDDEN: UPDATE ALL leaves it.
    fn updates_offered(&mut self) -> usize {
        // (Not while the Supreme Commander imports an older TA Reborn made have their UPDATE ALL under the head: one
        // UPDATE ALL at a time, as `supcom_offers` shows its line, till NOT NOW puts it away. Nor while ModDB does
        // not answer.)
        let supcom = !(self.supcom.any_importing() || self.supcom.wizard.running()) && !self.supcom_outdated().is_empty()
            && !self.supcom.offer.update_later(&self.store.dir());
        if supcom || self.downloads_wait().is_some() { return 0; }
        crate::catalogue::MODS.iter().filter(|entry| {
            self.installer.stages.get(entry.id).is_none_or(|stage| !stage.active())
                && mod_library::waiting_update(entry, self.mods.updatable_version(entry.id), self.config.mods.rolled_back.get(entry.id)).is_some() && !self.config.mods.is_hidden(entry.id)
        }).count()
    }

    /// The library's filters, in the head's drawer: which mods; only those that bring computer players, and those
    /// the player hid (each once there are any), as chips; their order, and whether they are rows or cards; the
    /// filters let go of at the row's end while any is set.
    fn mod_filters(&mut self, ui: &mut Ui) {
        const GAP: f32 = 8.0;
        const CLEAR: f32 = 26.0;
        let width = ui.available_width();
        let hidden = mod_library::counts(&self.mods, &self.config.mods.hidden).1;
        let hidden_view = self.mod_library.hidden_view;
        // (The mods in this view that bring computer players.)
        let computers = self.mods.mods.iter()
            .filter(|entry| !entry.info.manifest.computer_players.is_empty() && self.config.mods.is_hidden(&entry.info.manifest.id) == hidden_view).count();
        let computers = (computers > 0 || self.mod_library.computers).then(|| tf("COMPUTER PLAYERS · {n}", &[("n", &computers)]));
        let hidden = (hidden > 0 || hidden_view).then(|| tf("HIDDEN · {n}", &[("n", &hidden)]));
        let chip = |ui: &Ui, label: &str| widgets::galley(ui, RichText::new(label).font(strong(11.0))).size().x + 40.0;
        let (least, most) = library::segmented_width(ui, &MOD_FILTERS.map(|(_, name)| name));
        let mut tools = vec![library::Tool::new(least.min(width)).grow(library::Grow::Up(most))];
        let mut chips: Vec<(bool, String)> = Vec::new();
        for (is_hidden, label) in [(false, computers), (true, hidden)] {
            if let Some(label) = label {
                tools.push(library::Tool::new(chip(ui, &label)));
                chips.push((is_hidden, label));
            }
        }
        let sorts = [Sort::Spotlight, Sort::Name, Sort::Newest, Sort::Oldest, Sort::Smallest, Sort::Largest];
        let orders: Vec<(usize, String)> = [CatalogueSort::Spotlight.label(), n("Name"), CatalogueSort::Newest.label(), CatalogueSort::Oldest.label(), CatalogueSort::Smallest.label(), CatalogueSort::Largest.label()]
            .into_iter().map(|name| t(name).to_string()).enumerate().collect();
        tools.push(library::Tool::new(widgets::combo_width(ui, orders.iter().map(|(_, name)| format!("{}  {name}", t("ORDER"))), 84.0)));
        tools.push(library::Tool::new(head::VIEW.x));
        tools.push(library::Tool::new(CLEAR).right());
        // (With nothing shown, the library's own CLEAR FILTERS says it, under its words.)
        let clear = self.mod_library.filters_set() && !self.visible_mods().is_empty();
        ui.spacing_mut().item_spacing.y = 6.0;
        library::toolbar(ui, &tools, GAP, |ui, at, room| {
            if at == 0 {
                ui.allocate_ui(vec2(room, widgets::CONTROL_HEIGHT), |ui| widgets::segmented_fill(ui, &mut self.mod_library.filter, &MOD_FILTERS));
            } else if let Some((is_hidden, label)) = chips.get(at - 1) {
                if *is_hidden {
                    let tip = if hidden_view { t("Back to the library") } else { t("List the mods you hid from the library, to put them back") };
                    if widgets::chip(ui, label, hidden_view).hover_tip(tip).clicked() { self.mod_library.show_hidden(!hidden_view); }
                } else {
                    let on = self.mod_library.computers;
                    let tip = if on { t("Back to every mod") } else { t("Only the mods that bring computer players: opponents and allies of their own for the skirmish page and multiplayer lobbies") };
                    if widgets::chip(ui, label, on).hover_tip(tip).clicked() { self.mod_library.computers = !on; }
                }
            } else if at == chips.len() + 1 {
                let mut order = sorts.iter().position(|sort| *sort == self.mod_library.sort).unwrap_or(0);
                if library::choice(ui, "mod_order", room, t("ORDER"), &mut order, &orders).changed() { self.mod_library.sort = sorts[order.min(sorts.len() - 1)]; }
            } else if at == chips.len() + 2 {
                let mut list = self.mod_library.view == View::List;
                head::view(ui, mods_head_id(), &mut list);
                self.mod_library.view = if list { View::List } else { View::Grid };
            } else {
                ui.allocate_ui_with_layout(vec2(room, widgets::CONTROL_HEIGHT), Layout::right_to_left(Align::Center), |ui| {
                    if clear && widgets::mark_button(ui, Glyph::Close, CLEAR, t("CLEAR FILTERS")).clicked() { self.mod_library.clear_filters(); }
                });
            }
        });
    }

    /// Over the hidden mods: how many of them are listed, what hiding one does, and every one of them put back.
    fn hidden_note(&mut self, ui: &mut Ui) {
        let hidden = mod_library::counts(&self.mods, &self.config.mods.hidden).1;
        if self.mods_tab != ModsTab::Library || !self.mod_library.hidden_view || hidden == 0 { return; }
        let count = tf("{shown} of {total} hidden mods", &[("shown", &self.visible_mods().len()), ("total", &hidden)]);
        let asked = super::note_bar(ui, STEEL, Some(&count), t("Hidden mods that are on still load."), |ui| {
            if ui.add(ActionButton::secondary("UNHIDE ALL").height(24.0)).hover_tip(t("Put every hidden mod back in the library")).clicked() { return Some(true); }
            widgets::mark_button(ui, Glyph::Close, 24.0, t("Back to the library")).clicked().then_some(false)
        });
        match asked {
            Some(true) => self.push(Action::UnhideAllMods),
            Some(false) => self.mod_library.show_hidden(false),
            None => {}
        }
    }

    /// Mods that could not be read in the last scan (and downloads left in a mods folder), as the
    /// switch beside the tabs unfolds them.
    fn mod_problems(&mut self, ui: &mut Ui) {
        if self.mods.problems.is_empty() || !problems_open(ui.ctx()) { return; }
        egui::ScrollArea::vertical().id_salt("mod_problems_list").max_height(160.0).show(ui, |ui| {
            for problem in &self.mods.problems {
                ui.horizontal_top(|ui| {
                    widgets::status_mark(ui, Mark::Error);
                    // Multi-line messages (TOML errors) point at columns with `^`; keep them aligned.
                    let text = RichText::new(sentence(problem)).color(TEXT);
                    let text = if problem.contains('\n') { text.font(mono(12.0)) } else { text };
                    ui.add(egui::Label::new(text).wrap());
                });
            }
        });
        ui.label(RichText::new(t("Fix the files, then press Rescan. Broken mods are skipped.")).color(STEEL));
        ui.add_space(space::S);
    }

    /// The mods in the original game's folder that are not installed as mods (nor being so): their
    /// ids, names and how many archives they are.
    fn game_folder_found(&self) -> Vec<(String, String, usize)> {
        self.game_folder_mods.iter()
            .filter(|m| self.mods.get(&m.id).is_none() && !self.installer.stages.get(&m.id).is_some_and(Stage::active))
            .map(|m| (m.id.clone(), m.name.clone(), m.archives.len()))
            .collect()
    }

    /// The mods the original game's folder holds, made for engines of their own, that are not
    /// installed as mods: TA Reborn plays the original game without them, and adds them as mods
    /// (their archives linked from there) at a click. Not those put away (NOT NOW): MOD FOLDERS…
    /// has them all.
    fn game_folder_offers(&mut self, ui: &mut Ui) {
        let mut offers = self.game_folder_found();
        offers.retain(|(id, ..)| !self.config.mods.put_away.contains(id));
        if offers.is_empty() { return; }
        widgets::card(ui, |ui| {
            let top = ui.cursor().top();
            widgets::card_title(ui, "IN YOUR TOTAL ANNIHILATION FOLDER");
            ui.add(egui::Label::new(RichText::new(t("These mods' own installers put them in the original game's folder, for engines of their own. TA Reborn plays the original game without them: add one to play it.")).color(STEEL)).wrap());
            ui.add_space(space::XS);
            for (id, name, archives) in &offers {
                if game_folder_row(ui, id, name, *archives) { self.push(Action::AddGameFolderMod(id.clone())); }
            }
            // (Who keeps them there on purpose has the card out of the way: these mods', not one
            // that is put there later. At the end of the heading's line, no line of its own taken.)
            let line = Rect::from_x_y_ranges(ui.max_rect().x_range(), top - 4.5..=top + 21.5);
            let mut line = ui.new_child(egui::UiBuilder::new().max_rect(line).layout(Layout::right_to_left(Align::Center)));
            if line.add(ActionButton::secondary("NOT NOW").height(26.0)).hover_tip(t("These are not offered here again: MOD FOLDERS…, in the menu above, adds them whenever you like.")).clicked() {
                self.config.mods.put_away.extend(offers.iter().map(|(id, ..)| id.clone()));
            }
        });
        ui.add_space(space::S);
    }

    /// The library; `back`: the way back to it, from a mod's details in its place, was taken.
    fn mod_library_view(&mut self, ui: &mut Ui, back: bool) {
        self.mod_library.opened(ui.ctx().cumulative_frame_nr(), &self.config.mods.enabled);
        let wide = ui.available_width() >= SPLIT;
        if wide { self.mod_library.details_open = false; }
        self.mod_library.details_shown = wide || self.mod_library.details_open;
        if !wide && self.mod_library.details_open && !self.mod_library.selected.is_empty() {
            let escape = self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if back || escape {
                self.mod_library.details_open = false;
                let selected = self.mod_library.selected.clone();
                self.mod_library.choose(&selected);
            }
            library::needs(ui, crate::app::Page::Mods, library::ALONE);
            let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
            self.mod_details(ui, &Stand::of(ui.ctx(), room, true, SHARE), true);
            screen::taken(ui, room);
            self.mod_menu(ui, wide, false);
            return;
        }
        // (Nothing hidden any more: the library as it was.)
        if self.mod_library.hidden_view && mod_library::counts(&self.mods, &self.config.mods.hidden).1 == 0 {
            self.mod_library.show_hidden(false);
        }
        // (ModDB not answering: said before GET is pressed, with a way to ask again.)
        widgets::passing(ui, |ui| if !self.offline && self.media.reachable == Some(false) {
            let probing = self.media.probing();
            let asked = super::supcom_wizard::offer_bar(ui, WARN, t("ModDB cannot be reached: GET and UPDATE wait for it. Check your connection, then try again."), |ui| {
                let button = ui.add_enabled(!probing, ActionButton::secondary("TRY AGAIN").height(28.0));
                let button = if probing { button.disabled_tip(t("Asking ModDB…")) } else { button.hover_tip(t("Ask ModDB again")) };
                button.clicked().then_some(Action::RetryModDb)
            });
            if let Some(action) = asked { self.push(action); }
        });
        let visible = self.visible_mods();
        self.mod_library.reconcile(&visible);
        let ctx = ui.ctx().clone();
        let weight = screen::weight(&ctx);
        let room = |ui: &Ui| Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
        let across = if wide { library::side_by_side(&ctx, room(ui)).0.width() } else { ui.available_width() };
        library::needs(ui, crate::app::Page::Mods, library::least_under(weight, mod_layout(self.mod_library.view, weight, across)));
        let room = room(ui);
        if wide {
            let (left, right) = library::side_by_side(&ctx, room);
            let stand = Stand::of(&ctx, right, false, SHARE);
            let some = mod_library::items(&self.mods).iter().any(|item| item.id == self.mod_library.selected);
            screen::links(ui, &stand.joints(some), (left.max.x, right.min.x), Some(right.max.x));
            self.mod_grid(ui, &visible, left);
            self.mod_details(ui, &stand, false);
            // (Left, from what is done with the chosen one: back to it in the library.)
            let listed = || visible.iter().any(|item| item.id == self.mod_library.selected).then(|| Id::new(("mod_card", &self.mod_library.selected)));
            if library::goes_back(ui, right, listed) { let selected = self.mod_library.selected.clone(); self.mod_library.choose(&selected); }
        } else {
            self.mod_grid(ui, &visible, room);
        }
        screen::taken(ui, room);
        self.mod_menu(ui, wide, false);
    }

    /// The library's mods on show, in order (the hidden ones in HIDDEN, the others otherwise).
    pub(crate) fn visible_mods(&self) -> Vec<Item> {
        let status = |id: &str| self.mod_validation.status(id);
        let facts = mod_library::Facts { mods: &self.mods, enabled: &self.config.mods.enabled, status: &status, hidden: &self.config.mods.hidden, rolled_back: &self.config.mods.rolled_back };
        self.mod_library.visible(&facts)
    }

    /// Whether mods the player hid pass the library's search and filter as they are set now
    /// (HIDDEN would list them).
    fn hidden_mods_match(&self) -> bool {
        let status = |id: &str| self.mod_validation.status(id);
        let facts = mod_library::Facts { mods: &self.mods, enabled: &self.config.mods.enabled, status: &status, hidden: &self.config.mods.hidden, rolled_back: &self.config.mods.rolled_back };
        mod_library::items(&self.mods).iter().any(|item| mod_library::accepts(item, &self.mod_library.query, self.mod_library.filter, self.mod_library.computers, true, &facts))
    }

    /// Hides a mod from the library, or puts it back: nothing else of it changes (installed, on
    /// or off, its place in the load order). The one after it in the list is chosen in its place,
    /// and a notice says where it went.
    pub(crate) fn set_mod_hidden(&mut self, id: &str, hidden: bool) {
        if self.config.mods.is_hidden(id) == hidden { return; }
        let before = self.visible_mods();
        self.config.mods.set_hidden(id, hidden);
        let after = self.visible_mods();
        if self.mod_library.selected == id && !after.iter().any(|item| item.id == id) {
            let at = before.iter().position(|item| item.id == id).unwrap_or(0);
            let next = before.iter().skip(at + 1).chain(before.iter().take(at).rev()).find(|item| after.iter().any(|shown| shown.id == item.id));
            if let Some(next) = next { self.mod_library.choose(&next.id.clone()); }
            // (Its details, in the library's place on a narrow page, leave with it.)
            self.mod_library.details_open = false;
        }
        let name = mod_library::items(&self.mods).into_iter().find(|item| item.id == id).map_or_else(|| id.to_string(), |item| item.name);
        let on = self.config.mods.enabled.iter().any(|enabled| enabled == id);
        let text = match (hidden, on) {
            (true, true) => tf("{name} is hidden from the library. It is still on: the load order lists it.", &[("name", &name)]),
            (true, false) => tf("{name} is hidden from the library: HIDDEN, under FILTERS, lists it.", &[("name", &name)]),
            (false, _) => tf("{name} is back in the library", &[("name", &name)]),
        };
        self.notify(text, GREEN);
        // (The last one put back: the library again, at it.)
        if self.mod_library.hidden_view && mod_library::counts(&self.mods, &self.config.mods.hidden).1 == 0 {
            self.mod_library.show_hidden(false);
            self.mod_library.choose(id);
        }
    }

    /// Every hidden mod back in the library.
    pub(crate) fn unhide_all_mods(&mut self) {
        if self.config.mods.hidden.is_empty() { return; }
        self.config.mods.hidden.clear();
        self.mod_library.show_hidden(false);
        self.notify("Every hidden mod is back in the library", GREEN);
    }

    /// The mods on show, as the rows or the bays of a great screen in `room`.
    fn mod_grid(&mut self, ui: &mut Ui, visible: &[Item], room: Rect) {
        let ctx = ui.ctx().clone();
        let whole = screen::of(&ctx, room);
        let searching = !self.mod_library.query.trim().is_empty();
        let filter = self.mod_library.filter;
        // (Only what comes with the game is installed: how to get some is told, on a screen under it.)
        let none_yet = !self.mod_library.hidden_view && filter == Filter::Installed && !searching && !self.mod_library.computers
            && self.mods.mods.iter().all(|entry| self.mods.comes_with_the_game(entry.id()));
        if visible.is_empty() {
            if none_yet {
                no_mods_on(ui, &whole);
                return;
            }
            // (Mods the player hid are out of the library, but not out of the game: where they
            // would have matched, said, and the way to them.)
            let hidden_match = !self.mod_library.hidden_view && self.hidden_mods_match();
            let words = if self.mod_library.hidden_view {
                n("No hidden mods match this search. Try another name or clear the filters.")
            } else if hidden_match && filter == Filter::Enabled && !searching {
                n("No mods in the library are on, but mods you hid are: they load all the same. SHOW HIDDEN lists them.")
            } else if hidden_match {
                n("No mods in the library match, but mods you hid do. SHOW HIDDEN lists them.")
            } else {
                // (Each filter empty says what that means, unless a search emptied it.)
                match filter {
                    _ if searching => n("No mods match this search. Try another name or clear the filters."),
                    _ if self.mod_library.computers => n("None of these mods brings computer players. Those that do add opponents and allies of their own to the skirmish page and multiplayer lobbies."),
                    Filter::Enabled => n("No mods are on: the game plays as it came."),
                    Filter::Updates => n("Everything is up to date."),
                    Filter::PlaysWell => n("None of your mods has passed its check yet: MOD INFO checks one."),
                    _ => n("No mods match this search. Try another name or clear the filters."),
                }
            };
            let mut show_hidden = false;
            let clear = library::nothing_in(ui, &whole, library::Empty::Search, t(words), self.mod_library.filters_set(), |ui| {
                show_hidden = hidden_match && ui.add(ActionButton::secondary("SHOW HIDDEN").height(widgets::CONTROL_HEIGHT))
                    .hover_tip(t("List the mods you hid from the library, as searched and filtered here")).clicked();
            });
            if clear {
                self.mod_library.clear_filters();
            }
            if show_hidden { self.mod_library.show_hidden(true); }
            return;
        }
        let (view, weight) = (self.mod_library.view, whole.weight);
        // (Those the player has, and those to get, each under its heading while both are shown.)
        let yours = visible.iter().filter(|item| item.installed).count();
        let counts = [yours, visible.len() - yours];
        let make = |width: f32| mod_layout(view, weight, width);
        let mut screen = whole;
        let mut under = None;
        if none_yet {
            // (No taller than what it holds.)
            let layout = library::bays(&whole, &counts, make);
            let rows = (visible.len().div_ceil(layout.columns) as f32 * layout.card.y + 2.0 * ta_ui::steel::half(weight)).ceil();
            let foot = whole.path.min.y + rows;
            let rest = Rect::from_min_max(pos2(room.min.x, foot + screen::apart(weight)), room.max);
            if rest.height() >= 120.0 {
                screen = Screen { path: whole.path.with_max_y(foot), weight };
                under = Some(Screen { path: rest, weight });
            }
        }
        let layout = library::bays(&screen, &counts, make);
        let well = layout.card.y - card_words(weight);
        let now = ui.input(|i| i.time);
        // (Brought into view again while the page settles round it: whole points, so that only
        // a grid laid out otherwise counts.)
        let laid = |at: usize| [at as u32, layout.columns as u32, screen.path.height().round() as u32, layout.card.y.round() as u32];
        let reveal = self.mod_library.reveal_in(visible, laid, now);
        let this = &*self;
        let hidden_view = this.mod_library.hidden_view;
        let mut chosen = None;
        let mut opened = false;
        let mut focused = None;
        let mut asked = None;
        let mut unhide = None;
        let mut toggled = None;
        let mut got = None;
        let mut brought = None;
        let mut first_seen = false;
        // (A click chooses a card and leaves the keys where they were, on nothing as a rule: the arrows then go on
        // from the card chosen.)
        const ARROWS: [egui::Key; 4] = [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::ArrowLeft, egui::Key::ArrowRight];
        let from_chosen = ui.is_enabled() && ui.memory(|memory| memory.focused().is_none()) && !this.modal_open(ui.ctx())
            && ui.input(|input| input.modifiers.is_none() && ARROWS.iter().any(|arrow| input.key_pressed(*arrow)))
            && visible.iter().any(|item| item.id == this.mod_library.selected);
        if from_chosen { ui.memory_mut(|memory| memory.request_focus(Id::new(("mod_card", &this.mod_library.selected)))); }
        let mut chosen_seen = false;
        // (The first on show: as the page is first opened its lights come on, and then the others' in turn.)
        let brought_at = self.mod_library.first_shown.get();
        self.mod_library.first_shown.set(usize::MAX);
        let on = visible.iter().filter(|item| item.installed && this.config.mods.enabled.contains(&item.id)).count();
        let on = (on > 0).then(|| tf("{n} on", &[("n", &on)]));
        let sections = [
            Section { title: n("YOUR MODS"), note: on.as_deref(), count: yours, star: false, tally: &[] },
            Section { title: n("MORE TO GET"), note: Some(n("Made by players, free to download")), count: visible.len() - yours, star: false, tally: &[] },
        ];
        // (Its switch, or what gets it: as tall as reads well on a row, or beside a card's two lines.)
        let tall = match view { View::Grid => 24.0, View::List => by(weight, 26.0, 33.0).round() };
        let switch = widgets::toggle_size_of(ui, tall);
        library::sections(ui, Id::new("mod_library_grid"), &screen, &sections, layout, reveal.map(|reveal| reveal.at), |ui, at, rect| {
            if reveal.is_some_and(|reveal| reveal.follow && reveal.at == at) { brought = Some(rect); }
            if ui.is_rect_visible(rect) { this.mod_library.first_shown.set(this.mod_library.first_shown.get().min(at)); }
            let item = &visible[at];
            let (detail, _, check) = this.mod_card_words(item);
            // (To screen readers, whether it is on, as its switch shows.)
            let on = this.config.mods.enabled.contains(&item.id);
            let state = t(if on { "ON" } else if item.installed { "OFF" } else { "NOT INSTALLED" });
            let spoken = match check { Some(check) => format!("{}, {state}, {detail}, {}", item.name, t(check)), None => format!("{}, {state}, {detail}", item.name) };
            let id = Id::new(("mod_card", &item.id));
            let selected = item.id == this.mod_library.selected;
            chosen_seen |= selected && ui.clip_rect().contains_rect(rect);
            let turn = at.saturating_sub(brought_at);
            // (How long ago it came in, where that is still news.)
            let fresh = |this: &Self| this.celebrate.as_ref().filter(|(fresh, _)| *fresh == item.id).map(|(_, seen)| seen.map_or(0.0, |seen| (now - seen) as f32));
            // (One that cannot come on is dark, its switch's lamps red, and says why.)
            let blocked = if item.installed { this.switch_blocked(&item.id) } else { None };
            let working = this.installer.stages.get(&item.id).is_some_and(|stage| stage.active());
            let get = (!item.installed).then(|| mod_wall::ToGet::of(ui, item, working, tall)).flatten();
            let keep = if item.installed { switch.x + 8.0 } else { get.as_ref().map_or(0.0, |get| get.wide() + 8.0) };
            let stands = this.mod_stands(item, &detail, check);
            let ink = stands.as_ref().map(|(_, colour)| *colour);
            let import = this.mods.get(&item.id).and_then(|entry| crate::supcom::import_tab(&entry.info.manifest)).is_some();
            let picture = |ui: &Ui, frame: Rect, seen: &mod_wall::Seen| {
                // (Hidden, it has its way back where its mark would be. That it is hidden is said over them
                // all: on each, a long language's word lay under the button.)
                let shown = this.mod_picture(ui, frame, item, &mod_wall::Seen { unmarked: hidden_view, ..*seen });
                this.mod_coming(ui, frame, frame.max.y, &item.id, fresh(this));
                // (An import's row has its name whole beside it.)
                this.mod_marks(ui, frame, item, shown, view == View::Grid || !import);
            };
            let (response, frame) = match view {
                View::Grid => {
                    // (The imports from Supreme Commander are told apart by the word over each picture: by
                    // their names, cut alike, they could not be.)
                    let name = if import && !hidden_view { "Supreme Commander" } else { &item.name };
                    let line = stands.as_ref().map_or(detail.as_str(), |(words, _)| words);
                    let words = mod_wall::Words { name, caption: "", line, ink, spoken: &spoken, chosen: selected, dim: blocked.is_some(), keep, turn, press: None };
                    mod_wall::card(ui, id, rect, well, &words, picture)
                }
                View::List => {
                    let (caption, line) = this.mod_row_words(item, blocked.as_deref());
                    let caption = stands.as_ref().map_or(caption, |(words, _)| ta_ui::i18n::upper(words));
                    let words = mod_wall::Words { name: &item.name, caption: &caption, line: &line, ink, spoken: &spoken, chosen: selected, dim: blocked.is_some(), keep, turn, press: None };
                    mod_wall::row(ui, id, rect, &words, picture)
                }
            };
            // (Got from here, or given up: the one thing its button is there for.)
            if let Some(get) = get && get.button(ui, mod_wall::control(rect, frame, get.wide(), weight), item, this.downloads_wait()) { got = get.action(item); }
            if item.installed {
                let spot = Rect::from_center_size(mod_wall::control(rect, frame, switch.x, weight), switch);
                let mut turned = on;
                // (The mod's own, wherever it stands: as the library scrolls, those before it come and go.)
                let own = egui::UiBuilder::new().id(id.with("switch")).max_rect(spot).layout(Layout::centered_and_justified(egui::Direction::TopDown));
                let response = ui.scope_builder(own, |ui| ui.add_enabled_ui(blocked.is_none(), |ui| widgets::toggle_tall(ui, &mut turned, &item.name, tall, blocked.is_some())).inner).inner;
                let response = match &blocked { Some(why) => response.disabled_tip(why.as_str()), None => response.hover_tip(t("Turn the mod on or off for the next game")) };
                if response.changed() { toggled = Some((item.id.clone(), turned)); }
            }
            if hidden_view && unhide_button(ui, id, frame) {
                unhide = Some(item.id.clone());
            }
            if let Some((at, keys)) = menu::asked(ui, &response) {
                asked = Some((item.id.clone(), at, keys.then_some(response.id)));
            }
            // A mod that came in glows as its card is first seen since, its confetti flying (it may
            // have come in behind another page, or the window minimised).
            if let Some((_, seen)) = this.celebrate.as_ref().filter(|(fresh, _)| *fresh == item.id) && ui.is_rect_visible(rect) {
                first_seen |= seen.is_none();
                let age = seen.map_or(0.0, |seen| (now - seen) as f32);
                if (0.0..getmods::CELEBRATION).contains(&age) && !ta_ui::motion::still(ui.ctx()) {
                    let glow = 1.0 - age / getmods::CELEBRATION;
                    ui.painter().rect_stroke(rect.shrink(ta_ui::steel::rib_half(weight)), 0.0, Stroke::new(2.0, LIVE.gamma_multiply(glow)), StrokeKind::Inside);
                    getmods::confetti(ui.painter(), frame.left_bottom() + vec2(40.0, -20.0), age, &item.id);
                }
            }
            if response.clicked() { chosen = Some(item.id.clone()); opened = true; }
            if response.has_focus() {
                // (egui moves the keys between cards at the end of a frame and reports no
                // gained focus for it: the card that has them is followed instead, by the page
                // too where it scrolls.)
                if this.mod_library.focused.as_ref() != Some(&item.id) {
                    response.scroll_to_me(None);
                    brought = Some(rect);
                }
                focused = Some(item.id.clone());
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) { opened = true; }
            }
            response
        });
        if let Some(under) = under { no_mods_on(ui, &under); }
        if first_seen && let Some((_, seen)) = &mut self.celebrate {
            *seen = Some(now);
            ui.ctx().request_repaint();
        }
        // (The grid brings a card into view within itself. In a window too short for the page,
        // the page scrolls as well, the grid running on below the window's edge: the page then
        // follows a mod chosen other than by clicking it and the card the keys move to, or the
        // card was left half under the edge (at 940×600, or with a large interface in a small
        // window). A page that does not scroll leaves this to nothing.)
        if let Some(rect) = brought {
            ui.scroll_to_rect_animation(rect.expand(7.0), None, egui::style::ScrollAnimation::none());
        }
        if focused != self.mod_library.focused {
            if let Some(id) = &focused { self.mod_library.selected = id.clone(); }
            self.mod_library.focused = focused;
        }
        // (The wheel has turned the library on from it: back to it.)
        if from_chosen && !chosen_seen {
            let id = self.mod_library.selected.clone();
            self.mod_library.choose(&id);
            ui.ctx().request_repaint();
        }
        if let Some(id) = chosen { self.mod_library.selected = id; }
        if opened { self.mod_library.details_open = true; }
        if let Some(id) = unhide { self.push(Action::HideMod(id, false)); }
        if let Some((id, on)) = toggled { self.push(if on { Action::EnableMod(id) } else { Action::DisableMod(id) }); }
        if let Some(action) = got { self.push(action); }
        // A right-click (or Shift+F10) chooses the mod and opens what can be done with it.
        if let Some((id, at, from)) = asked {
            self.mod_library.selected = id.clone();
            menu::open(ui.ctx(), mod_menu_id(), &id, at, from);
        }
    }

    /// The mod menu while it is open: built from the mod as it is now, what it says done.
    /// `wide`: the details stand beside the library; `in_order`: opened from the load order.
    pub(super) fn mod_menu(&mut self, ui: &Ui, wide: bool, in_order: bool) {
        let ctx = ui.ctx().clone();
        let Some(id) = menu::target(&ctx, mod_menu_id()) else { return };
        let item = mod_library::items(&self.mods).into_iter().find(|item| item.id == id);
        if item.is_none() && !self.config.mods.enabled.contains(&id) {
            menu::close(&ctx, mod_menu_id());
            return;
        }
        let entries = self.mod_menu_entries(&id, item.as_ref(), wide, in_order);
        let Some(choice) = menu::show(ui, mod_menu_id(), &entries) else { return };
        match choice {
            ModChoice::Details => {
                self.show_mod_details(&id);
                // (Beside the library, the details are there already.)
                if wide { self.mod_library.details_open = false; }
            }
            ModChoice::Do(action) => self.push(action),
            ModChoice::Move(to) => {
                if let Some(from) = self.config.mods.enabled.iter().position(|enabled| *enabled == id) {
                    modlist::move_to(&mut self.config.mods.enabled, from, to);
                    self.mods.refresh(&self.config.mods.enabled);
                    self.mod_library.order.rows.raise(&id, super::mod_order::HOP);
                    self.mod_library.order.reveal = Some(id);
                }
            }
        }
    }

    /// What can be done with the mod `id` (`item`: the library's, when it has it), in the order
    /// its details offer it: its details; get, update, play or install it; on or off; its place
    /// in the load order; its report, its files, its pages; hide it; remove it. What cannot apply
    /// to it is left out (moves for a mod that is off); what cannot be done now says why.
    pub(super) fn mod_menu_entries(&self, id: &str, item: Option<&Item>, wide: bool, in_order: bool) -> Menu<ModChoice> {
        let installed = self.mods.get(id).cloned();
        let on = self.config.mods.enabled.iter().any(|enabled| enabled == id);
        let hidden = self.config.mods.is_hidden(id);
        let name = item.map(|item| item.name.clone()).or_else(|| installed.as_ref().map(|entry| crate::supcom::mod_name(&entry.info.manifest).to_string())).unwrap_or_else(|| id.to_string());
        let mut words = Vec::new();
        if let Some(item) = item { words.push(t(item.kind(&self.mods).label()).to_string()); }
        words.push(t(if on { n("ON") } else if installed.is_some() { n("INSTALLED") } else if item.is_some() { n("NOT INSTALLED") } else { n("NOT FOUND") }).to_string());
        if hidden { words.push(hidden_label()); }
        let mut menu = Menu::new(name, words.join(" · "));
        if in_order || !wide {
            let details = menu.add(n("VIEW DETAILS"), Icon::Details, ModChoice::Details);
            if !in_order { details.keys("Enter"); }
            menu.rule();
        }
        let game = self.detection.install().is_some();
        let running = self.game_running();
        let catalogue = item.and_then(|item| item.catalogue);
        // (A release only its creator's site hands out leads with that site, as its card does.)
        let manual = catalogue.is_some_and(|entry| entry.fit == Fit::Unverified || entry.file.is_some_and(|file| !file.can_download())) && installed.is_none();
        let website = |entry: &Entry| t(if entry.project.is_none() && entry.moddb().is_some() { n("MODDB ↗") } else { n("WEBSITE ↗") }).trim_end_matches('↗').trim_end().to_string();
        if let Some(entry) = catalogue {
            let stage = self.installer.stages.get(entry.id).filter(|stage| stage.active());
            let version = installed.as_ref().map(|entry| entry.info.manifest.version.clone());
            let offline = self.downloads_wait();
            let held = self.mods.not_updated_here(id);
            let update = entry.file.filter(|file| file.can_download() && mod_library::update(entry, version.as_deref()).is_some());
            // (Over a copy of unknown version it is offered, and PLAY leads: as on its details.)
            let leads = update.is_some() && version.as_deref().is_some_and(getmods::known);
            if manual {
                menu.add_text(website(entry), Icon::Web, ModChoice::Do(Action::OpenUrl(entry.page()))).main();
            }
            if stage.is_some() {
                menu.add(n("CANCEL"), Icon::Cancel, ModChoice::Do(Action::CancelInstall(entry.id.into())));
            } else {
                if let (Some(_), Some(file)) = (&version, update) {
                    let entry = menu.add_text(tf("UPDATE · {size}", &[("size", &getmods::megabytes(file.bytes))]), Icon::Download, ModChoice::Do(Action::GetMod(entry.id)));
                    entry.unless(offline.or(held));
                    if leads { entry.main(); }
                } else if let (None, Some(file)) = (&version, entry.file) && file.can_download() {
                    menu.add_text(tf("GET · {size}", &[("size", &getmods::megabytes(file.bytes))]), Icon::Download, ModChoice::Do(Action::GetMod(entry.id))).main().unless(offline);
                }
                if installed.is_some() {
                    let why = if !game { Some(t("Find your Total Annihilation install on the Play page first.")) } else if running { Some(t("The game is running.")) } else { None };
                    let play = menu.add(n("PLAY"), Icon::Play, ModChoice::Do(Action::PlayMod(id.into())));
                    play.unless(why);
                    if !leads { play.main(); }
                }
                if entry.can_import() && entry.file.is_none_or(|file| version.as_deref() != Some(file.version)) && (installed.is_none() || held.is_none()) {
                    menu.add(n("INSTALL FROM FILE…"), Icon::File, ModChoice::Do(Action::InstallModFromFile(entry.id)));
                }
            }
        }
        if installed.is_some()
            && let Some(tab) = self.supcom_update(id)
        {
            menu.add(n("UPDATE…"), Icon::Download, ModChoice::Do(Action::SupcomOpen(tab))).main();
        }
        // (Its computer players: one to play against, the mod turned on first; the menu's main
        // choice for a mod of computer players alone.)
        if installed.is_some() {
            let (players, held) = self.opponents(id);
            let alone = item.is_some_and(|item| item.kind(&self.mods) == mod_library::Kind::ComputerPlayer);
            for (player, name, why) in &players {
                let label = if players.len() == 1 { t("PLAY AGAINST IT").to_string() } else { tf("PLAY AGAINST {name}", &[("name", &ta_ui::i18n::upper(name))]) };
                let entry = menu.add_text(label, Icon::Play, ModChoice::Do(Action::PlayAgainst(id.into(), player.clone())));
                entry.unless(held.as_deref().or(why.map(|why| t(why))));
                if alone && players.len() == 1 { entry.main(); }
            }
            // (One of the player's own: the game with it on.)
            if catalogue.is_none() && !alone {
                let play = menu.add(n("PLAY"), Icon::Play, ModChoice::Do(Action::PlayMod(id.into())));
                play.unless(held.as_deref());
                if self.supcom_update(id).is_none() { play.main(); }
            }
        }
        if installed.is_some() {
            if on {
                menu.add(n("TURN OFF"), Icon::Switch(false), ModChoice::Do(Action::DisableMod(id.into())));
            } else {
                let why = self.switch_blocked(id);
                menu.add(n("TURN ON"), Icon::Switch(true), ModChoice::Do(Action::EnableMod(id.into()))).unless(why.as_deref());
            }
        } else if on {
            // (On in the settings, installed nowhere: the load order's NOT FOUND.)
            menu.add(n("Remove from the load order"), Icon::Cancel, ModChoice::Do(Action::DisableMod(id.into())));
        }
        // Its place in the load order, for a mod that is on (Alt with the arrows in the order).
        let order = &self.config.mods.enabled;
        if let Some(at) = order.iter().position(|enabled| enabled == id) {
            let last = order.len() - 1;
            let first = if last == 0 { Some(t("It is the only mod that is on.")) } else { (at == 0).then(|| t("It loads first already.")) };
            let end = if last == 0 { first } else { (at == last).then(|| t("It loads last already.")) };
            menu.rule();
            // (As the load order's buttons stand: to the top, up, down, to the bottom; a reason
            // said once for the two it holds back.)
            let moves = [(n("Move to the top"), Icon::Top, 0, first, "Alt+Home"), (n("Load earlier"), Icon::Up, at.saturating_sub(1), first, "Alt+↑"),
                (n("Load later"), Icon::Down, (at + 1).min(last), end, "Alt+↓"), (n("Move to the bottom"), Icon::Bottom, last, end, "Alt+End")];
            for (label, icon, to, why, keys) in moves {
                let entry = menu.add(label, icon, ModChoice::Move(to));
                entry.unless(why);
                if in_order { entry.keys(keys); }
            }
        }
        menu.rule();
        if item.is_some() {
            menu.add(n("MOD INFO"), Icon::Report, ModChoice::Do(Action::ShowModReport(id.into())));
        }
        if let Some(entry) = &installed {
            let place = if entry.is_archive() { entry.info.path.parent().map(|p| p.to_path_buf()) } else { Some(entry.info.path.clone()) };
            if let Some(place) = place {
                menu.add(n("SHOW SOURCE FILES"), Icon::Folder, ModChoice::Do(Action::OpenPath(place)));
            }
            if let Some(version) = self.mods.previous.get(id) {
                let label = tf("ROLL BACK TO {version}", &[("version", &super::version_shown(version))]);
                menu.add_text(label, Icon::Copy, ModChoice::Do(Action::RollBack(id.into()))).unless(self.removal_blocked_for(id));
            }
        }
        if let Some(entry) = catalogue {
            if !manual {
                menu.add_text(website(entry), Icon::Web, ModChoice::Do(Action::OpenUrl(entry.page())));
            }
            // (The tested release's host, credited beside the creator's own page.)
            if entry.project.is_some() && entry.moddb().is_some() {
                menu.add_text(t(n("MODDB ↗")).trim_end_matches('↗').trim_end().to_string(), Icon::Web, ModChoice::Do(Action::OpenUrl(entry.source_page())));
            }
        }
        if item.is_some() {
            menu.rule();
            if hidden {
                menu.add(n("UNHIDE"), Icon::Eye(true), ModChoice::Do(Action::HideMod(id.into(), false)));
            } else {
                menu.add(n("HIDE FROM LIBRARY"), Icon::Eye(false), ModChoice::Do(Action::HideMod(id.into(), true)));
            }
        }
        if installed.is_some() {
            menu.rule();
            menu.add(n("REMOVE"), Icon::Remove, ModChoice::Do(Action::Uninstall(id.into()))).danger().unless(self.removal_blocked_for(id));
        }
        menu
    }

    /// A card's words under its name, in parts by what they are worth (the last left out first where they
    /// do not fit), its lamps (its state; then red when the check found errors) and what the check found, for
    /// screen readers. (Warnings are common, and amber is an update's.)
    fn mod_card_words(&self, item: &Item) -> (String, Vec<Color32>, Option<&'static str>) {
        let installed = self.mods.get(&item.id);
        let update = item.catalogue.and_then(|entry| mod_library::waiting_update(entry, self.mods.updatable_version(&item.id), self.config.mods.rolled_back.get(&item.id)));
        // (Supreme Commander's maps, factions, music or menus made by an older converter: made again in their dialog.)
        let remake = self.supcom_update(&item.id);
        let on = self.config.mods.enabled.contains(&item.id);
        let stage = self.installer.stages.get(&item.id).filter(|stage| stage.active());
        // (Its last install failed: said on its card too, its reason on the details. An update that
        // failed left the mod as it was, playing: its lamp stays the one of on or off.)
        let failed = matches!(self.installer.stages.get(&item.id), Some(Stage::Failed(_)));
        let detail = if let Some(stage) = stage {
            getmods::stage_progress(stage, self.installer.own(&item.id)).1
        } else if failed {
            if installed.is_some() { t("UPDATE FAILED").to_string() } else { t("INSTALL FAILED").to_string() }
        } else if let Some(newer) = update {
            tf("Update: {version}", &[("version", &newer)])
        } else if remake.is_some() {
            t("Update: import it again").to_string()
        } else if let Some(entry) = item.catalogue {
            tf("by {team}", &[("team", &entry.team)])
        } else {
            let mut words = Vec::new();
            match installed.map(|entry| &entry.info.manifest) {
                // (A mod of computer players alone says how many it brings: one, or more.)
                Some(_) if item.kind(&self.mods) == mod_library::Kind::ComputerPlayer => words.push(t(mod_library::computer_players_word(mod_library::computer_players(&self.mods, &item.id))).to_string()),
                // (Who made it, and what it holds, once its check has counted that; else what kind of mod it is.)
                Some(manifest) if !manifest.authors.is_empty() => {
                    words.push(tf("by {team}", &[("team", &super::listed(&manifest.authors))]));
                    words.extend(self.mod_holds(&item.id));
                }
                _ => words.extend(self.mod_holds(&item.id)),
            }
            let told = !words.is_empty();
            if !told { words.push(t(item.kind(&self.mods).label()).to_string()); }
            // (One that comes with TA Reborn says so: it is the game's, updated with it.)
            if self.mods.comes_with_the_game(&item.id) { words.push(t("COMES WITH TA REBORN").to_string()); }
            else if !told { words.extend(installed.and_then(|entry| version_told(&entry.info.manifest)).map(str::to_string)); }
            words.join(" · ")
        };
        let lamp = if stage.is_some() { Some(LIVE) } else if failed && installed.is_none() { Some(RED) } else if on { Some(GREEN) } else if update.is_some() || remake.is_some() { Some(WARN) } else if item.installed { Some(STEEL) } else { None };
        // (A mod that needs a newer TA Reborn than this is not mounted: as grave as errors.)
        let newer = installed.is_some_and(|entry| ta_vfs::mods::version_older(ta_vfs::mods::REBORN_VERSION, &entry.info.manifest.requires_reborn) == Some(true));
        let check = if !item.installed { None } else if newer { Some((RED, n("NEEDS A NEWER TA REBORN"))) } else {
            match self.mod_validation.status(&item.id) {
                crate::validation::ValidationStatus::Ready(ta_data::validation::Status::Errors) => Some((RED, n("ERRORS FOUND"))),
                _ => None,
            }
        };
        let lamps = lamp.into_iter().chain(check.map(|(colour, _)| colour)).collect();
        (detail, lamps, check.map(|(_, words)| words))
    }

    /// How a mod stands, where there is something to say of that, and in what colour: what is under way with it, what
    /// is wrong with it, what waits for it (`detail` and `check`: [`Self::mod_card_words`]').
    fn mod_stands(&self, item: &Item, detail: &str, check: Option<&'static str>) -> Option<(String, Color32)> {
        let stage = self.installer.stages.get(&item.id);
        let waits = || self.supcom_update(&item.id).is_some() || item.catalogue.is_some_and(|entry|
            mod_library::waiting_update(entry, self.mods.updatable_version(&item.id), self.config.mods.rolled_back.get(&item.id)).is_some());
        match (stage, check) {
            (Some(stage), _) if stage.active() => Some((detail.to_string(), LIVE_BRIGHT)),
            (Some(Stage::Failed(_)), _) => Some((detail.to_string(), RED)),
            (_, Some(check)) => Some((t(check).to_string(), RED)),
            _ => waits().then(|| (detail.to_string(), WARN)),
        }
    }

    /// What a mod's row says: what it is or brings, beside its name; under it who made it and what it does, or why it
    /// cannot come on (`blocked`).
    pub(super) fn mod_row_words(&self, item: &Item, blocked: Option<&str>) -> (String, String) {
        let caption = match item.kind(&self.mods) {
            mod_library::Kind::Mod => ta_ui::i18n::upper(&self.mod_holds(&item.id).join(" · ")),
            mod_library::Kind::ComputerPlayer => t(mod_library::computer_players_word(mod_library::computer_players(&self.mods, &item.id))).to_string(),
            kind => t(kind.label()).to_string(),
        };
        if let Some(why) = blocked { return (caption, why.to_string()); }
        let (team, words) = match (item.catalogue, self.mods.get(&item.id).map(|entry| &entry.info.manifest)) {
            (Some(entry), _) => (entry.team.to_string(), t(entry.pitch).to_string()),
            (None, Some(manifest)) => (super::listed(&manifest.authors), crate::supcom::mod_description(manifest).trim().to_string()),
            (None, None) => (String::new(), String::new()),
        };
        let line = match (team.trim_end_matches('.'), words.as_str()) {
            ("", words) => words.to_string(),
            (team, "") => tf("by {team}", &[("team", &team)]),
            (team, words) => tf("{team}. {words}", &[("team", &team), ("words", &words)]),
        };
        (caption, line)
    }

    /// What a mod brings of its own, as its check counted it: its units, its maps.
    pub(super) fn mod_holds(&self, id: &str) -> Vec<String> {
        let own = self.mod_validation.report(id).and_then(|saved| saved.report.counts.own.as_ref());
        own.map_or_else(Vec::new, |own| mod_library::counted(own.units, own.maps))
    }

    /// The factions the factions' mod in `dir` holds (their sides' names, in the game's order), read
    /// again only when its side add-on changes.
    fn held_factions(&mut self, dir: &std::path::Path) -> Vec<String> {
        let stamp = std::fs::metadata(dir.join("gamedata").join("sidedata_supcom.tdf")).and_then(|m| m.modified()).ok();
        if let Some((at, when, sides)) = &self.held_factions
            && at == dir && *when == stamp
        {
            return sides.clone();
        }
        let held = crate::supcom_factions::installed_sides(dir);
        let sides: Vec<String> = ta_supcom::unit::Faction::PLAYABLE.iter().map(|f| ta_supcom::factions::units::side(f).to_string()).filter(|side| held.contains(side)).collect();
        self.held_factions = Some((dir.to_path_buf(), stamp, sides.clone()));
        sides
    }

    /// How a mod fared: this copy's own check once installed, else the catalogue's review.
    pub(super) fn fit_badge(&self, item: &Item) -> (&'static str, Color32) {
        if item.installed { return super::mod_report::validation_badge(&self.mod_validation.status(&item.id)); }
        match item.catalogue.map(|entry| entry.fit) {
            Some(Fit::Plays) => (n("REVIEW: PLAYS WELL"), GREEN),
            Some(Fit::Partly) => (n("REVIEW: KNOWN GAPS"), WARN),
            Some(Fit::Unverified) => (n("NOT VERIFIED"), WARN),
            Some(Fit::NoFile) => (n("ON MODDB ONLY"), STEEL),
            None => (n("NOT CHECKED"), STEEL),
        }
    }

    /// Why the catalogue's downloads (GET, UPDATE) wait, when they do: the launcher is offline, or
    /// ModDB did not answer when last asked.
    pub(crate) fn downloads_wait(&self) -> Option<&'static str> {
        if self.offline { Some(t("The launcher is offline.")) }
        else if self.media.reachable == Some(false) { Some(t("ModDB cannot be reached: check your connection.")) }
        else { None }
    }

    /// Why maps cannot be imported now, if they cannot: an import puts a mod in its place, as an install does,
    /// and the two take turns. (Not for a look through the maps: an import asked for goes on after it.)
    pub(crate) fn map_import_blocked(&self) -> Option<&'static str> {
        if self.game_running() { Some(t("The game is running.")) }
        else if self.installer.busy() { Some(t("Wait for the installs to finish.")) }
        else { None }
    }

    /// Why a mod cannot be removed now, if it cannot.
    pub(crate) fn removal_blocked(&self) -> Option<&'static str> {
        if self.game_running() { Some(t("The game is running.")) }
        else if self.installer.publishing() { Some(t("Wait for the installs to finish.")) }
        else { self.import_under_way() }
    }

    /// Why the mods wait for an import, when one is under way.
    fn import_under_way(&self) -> Option<&'static str> {
        if self.maps.importing() { Some(t("Wait for the map import to finish.")) }
        // (An import installs its mod again as it ends, and turns it on.)
        else if self.supcom.importing() { Some(t("Wait for the Supreme Commander maps being made, then try again.")) }
        else if self.supcom.factions.importing() { Some(t("Wait for the Supreme Commander factions being made, then try again.")) }
        else if self.supcom.music.importing() { Some(t("Wait for the Supreme Commander music being made, then try again.")) }
        else if self.supcom.menus.importing() { Some(t("Wait for the Supreme Commander menus being made, then try again.")) }
        else { None }
    }

    /// Why the mod `id` cannot be removed now, if it cannot: [`Self::removal_blocked`], it is being
    /// installed itself, or its copy is the game's own (it comes with TA Reborn, or is in its
    /// program folder, which only an administrator may change).
    pub(crate) fn removal_blocked_for(&self, id: &str) -> Option<&'static str> {
        self.removal_blocked()
            .or_else(|| self.installer.at_work_on(id).then(|| t("Wait for the mod being installed")))
            .or_else(|| self.mods.not_removed_here(id))
    }

    /// The chosen mod where the page has it (`stand`; `alone`: in the library's place): its picture, what it is and
    /// what it changes on its screen, what is done with it on the wall under that, and last what its check came to.
    fn mod_details(&mut self, ui: &mut Ui, stand: &Stand, alone: bool) {
        let Some(item) = mod_library::items(&self.mods).into_iter().find(|item| item.id == self.mod_library.selected) else {
            // (An unlit screen, and no word on it beside a library that shows none: that says why.)
            let some = !self.visible_mods().is_empty();
            screen::unlit(ui, &stand.screen, some.then(|| t("Choose a mod to see it here.")));
            return;
        };
        // (What the player asked of another mod's preview is forgotten as this one is shown.)
        if self.preview_choice.as_ref().is_some_and(|(id, _)| *id != item.id) { self.preview_choice = None; }
        let (id, offset) = (Id::new(("mod_details", &item.id)), self.capture_scroll);
        let (play, actions) = (std::cell::Cell::new(None), RefCell::new(Vec::new()));
        // (What is drawn there is two parts of the page: its picture, then the words.)
        let this = RefCell::new(&mut *self);
        let picture = |ui: &mut Ui, rect: Rect| play.set(this.borrow().mod_stage(ui, rect, &item, stand.notice.is_none()));
        let words = |ui: &mut Ui| {
            let (this, actions) = (&mut *this.borrow_mut(), &mut *actions.borrow_mut());
            ui.spacing_mut().item_spacing.y = 7.0;
            this.mod_title(ui, &item);
            if let Some((main, rest)) = stand.among(ui) {
                this.mod_does(ui, &item, main, rest, alone, actions);
                ui.add_space(space::XS);
            }
            this.mod_about(ui, &item, actions);
            this.mod_files(ui, &item, actions);
        };
        stand.show(ui, id, offset, picture, words);
        let mut actions = actions.into_inner();
        if let Some((main, rest)) = stand.hung { self.mod_does(ui, &item, main, rest, alone, &mut actions); }
        if let Some(notice) = &stand.notice && self.mod_notice(ui, &item, notice) { actions.push(Action::ShowModReport(item.id.clone())); }
        // (Played where it waits to be asked, motion reduced; stopped where it plays of itself.
        // Otherwise, as it was.)
        if let Some(play) = play.get() {
            let reduced = ta_ui::motion::reduced(ui.ctx());
            self.preview_choice = (play == reduced).then(|| (item.id.clone(), play));
        }
        for action in actions { self.push(action); }
    }

    /// The chosen mod's name in worn metal, its icon before it where it has one; under it what it is, and which version
    /// of it the player has.
    fn mod_title(&self, ui: &mut Ui, item: &Item) {
        let weight = screen::weight(ui.ctx());
        let manifest = self.mods.get(&item.id).map(|entry| &entry.info.manifest);
        let icon = self.mods.get(&item.id).and_then(|entry| self.mod_media.borrow_mut().icon(&entry.info));
        let side = (screen::title_size(weight) * 1.2).round();
        let rect = screen::title(ui, &item.name, if icon.is_some() { vec2(side + 10.0, side) } else { vec2(0.0, 0.0) }).rect;
        if let Some(icon) = icon {
            let at = Rect::from_center_size(pos2(rect.min.x + side / 2.0, rect.center().y), vec2(side, side));
            ui.painter().rect_filled(at.expand(1.0), 0.0, LINE_HI);
            ui.painter().image(icon.id(), at, getmods::square_uv(&icon), Color32::WHITE);
        }
        // (That it is a mod goes without saying here: what else it is does not.)
        let kind = item.kind(&self.mods);
        let parts = [(kind != mod_library::Kind::Mod).then(|| t(kind.label()).to_string()),
            manifest.and_then(version_told).map(|version| ta_ui::i18n::upper(&tf("Version: {version}", &[("version", &version)]))),
            self.config.mods.is_hidden(&item.id).then(hidden_label)];
        let parts = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        if !parts.is_empty() {
            ui.add_space(-3.0);
            ui.add(egui::Label::new(RichText::new(parts).font(label(by(weight, 12.0, 13.0))).color(CREAM_DIM)).wrap());
        }
    }

    /// What can be done with a mod, what most came for first: the catalogue's rules for its own
    /// ([`getmods::offered`]); an import made by an older converter made again; turned on or off, played (or one of
    /// its computer players played against), its check, taken away.
    fn mod_deeds(&self, item: &Item) -> Vec<Deed> {
        let installed = self.mods.get(&item.id);
        let on = self.config.mods.enabled.contains(&item.id);
        let stage = self.installer.stages.get(&item.id);
        let switch = || getmods::switch_deed(&item.id, on).unless(self.switch_blocked(&item.id));
        let mut deeds = Vec::new();
        if stage.is_some_and(|stage| stage.active()) {
            // (Its install has its rail in the first one's place.)
            if installed.is_some() { deeds.push(switch()); }
            deeds.push(getmods::info_deed(&item.id));
            return deeds;
        }
        match (item.catalogue, installed) {
            (Some(entry), _) => {
                let version = installed.map(|entry| entry.info.manifest.version.as_str());
                deeds = getmods::offered(entry, version, on, matches!(stage, Some(Stage::Failed(_))), self.downloads_wait(), self.game_running(), self.mods.not_updated_here(&item.id), self.installer.kept(entry.id));
                for deed in &mut deeds {
                    if deed.key == getmods::SWITCH { *deed = switch(); }
                }
            }
            (None, Some(_)) => {
                // (Made by an older converter: made again from the player's copy of the game.)
                if let Some(tab) = self.supcom_update(&item.id) {
                    deeds.push(Deed::new("remake", t("UPDATE…"), t("Made by an older TA Reborn: import it again from your copy of the game to bring it up to date."), Action::SupcomOpen(tab)));
                }
                deeds.push(switch());
                // (A mod's computer players: one to play against, the mod turned on first; else the
                // game with the mod on.)
                deeds.push(self.play_against(&item.id).unwrap_or_else(|| {
                    let tip = if on { n("Start the game with the mods that are on") } else { n("Turn this mod on and start the game") };
                    Deed::new("play", t("PLAY"), t(tip), Action::PlayMod(item.id.clone())).unless(self.play_held(&item.id))
                }));
                deeds.push(getmods::info_deed(&item.id));
            }
            (None, None) => {}
        }
        // (Not one that is the game's own: it is turned off, never taken away.)
        if installed.is_some() && self.mods.not_removed_here(&item.id).is_none() {
            deeds.push(Deed::new("remove", t("REMOVE"), t("Move it to the Recycle Bin"), Action::Uninstall(item.id.clone())).unless(self.removal_blocked_for(&item.id)));
        }
        deeds
    }

    /// What can be done with the chosen mod, on the wall under its screen: what most came for in `main`, the rest side
    /// by side in `rest`, as many of them as there is room for (the menu in its picture's corner has them all). An
    /// install of it under way has its rail in the first one's place.
    fn mod_does(&self, ui: &mut Ui, item: &Item, main: Rect, rest: Rect, alone: bool, actions: &mut Vec<Action>) {
        let fresh = library::clicked_early(ui.ctx(), alone && ta_ui::fresh::just_up(ui.ctx(), Id::new("mod_details_alone")));
        let mut deeds = self.mod_deeds(item);
        if let Some(stage) = self.installer.stages.get(&item.id).filter(|stage| stage.active()) {
            let (fraction, label) = getmods::stage_progress(stage, self.installer.own(&item.id));
            screen::placed(ui, Id::new("mod_install"), main, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(((main.height() - getmods::PROGRESS_HEIGHT) * 0.5).max(0.0));
                let (_, cancel) = getmods::progress_with_cross(ui, None, fraction, &label);
                if cancel.hover_tip(t("Cancel")).clicked() { actions.push(Action::CancelInstall(item.id.clone())); }
            });
        } else if !deeds.is_empty() {
            let deed = deeds.remove(0);
            screen::placed(ui, Id::new(("mod_deed", deed.key)), main, |ui| self.deed_button(ui, item, &deed, ActionButton::primary(&deed.label).great(false).size(main.width(), main.height()).answers(fresh), actions));
        }
        let (tall, gap) = (rest.height(), screen::between(screen::weight(ui.ctx())));
        let wide: Vec<f32> = deeds.iter().map(|deed| ActionButton::secondary(&deed.label).height(tall).width_in(ui).ceil()).collect();
        let taken = |shown: usize| wide[..shown].iter().sum::<f32>() + gap * shown.saturating_sub(1) as f32;
        let mut shown = deeds.len();
        while shown > 1 && taken(shown) > rest.width() { shown -= 1; }
        if shown == 0 { return; }
        // (What they leave is shared out among them.)
        let spare = ((rest.width() - taken(shown)) / shown as f32).max(0.0).floor();
        let places = screen::joined(ui, rest, &wide[1..shown].iter().map(|wide| wide + spare).collect::<Vec<_>>());
        for (deed, place) in deeds.iter().zip(places) {
            screen::placed(ui, Id::new(("mod_deed", deed.key)), place, |ui| self.deed_button(ui, item, deed, ActionButton::secondary(&deed.label).size(place.width(), tall).answers(fresh), actions));
        }
    }

    /// The button of a [`Deed`].
    fn deed_button(&self, ui: &mut Ui, item: &Item, deed: &Deed, button: ActionButton<'_>, actions: &mut Vec<Action>) {
        let response = ui.add_enabled(deed.why_not.is_none(), button);
        let response = match &deed.why_not { Some(why) => response.disabled_tip(why.as_str()), None => response.hover_tip(deed.tip.as_str()) };
        match &deed.does {
            Does::Act(action) => if response.clicked() { actions.push(action.clone()); },
            Does::Against => self.against_menu(&response, &item.id, actions),
        }
    }

    /// What a mod's check came to (its review, for one that is not installed), on a small warm screen: a click on it
    /// opens all there is to know of that. Whether there was one.
    fn mod_notice(&self, ui: &mut Ui, item: &Item, notice: &Screen) -> bool {
        use crate::validation::ValidationStatus;
        let (weight, rect) = (notice.weight, notice.path);
        let status = self.mod_validation.status(&item.id);
        let (words, colour) = self.fit_badge(item);
        let clean = item.installed && matches!(status, ValidationStatus::Ready(ta_data::validation::Status::Clean));
        let title = if clean { ta_ui::i18n::upper(t("No problems found")) } else { t(words).to_string() };
        let under = if !item.installed { t("What TA Reborn's review says of this release").to_string() } else {
            match &status {
                ValidationStatus::Unknown => t("Press to check it against your game").to_string(),
                ValidationStatus::Queued => t("It waits its turn").to_string(),
                ValidationStatus::Checking => self.mod_validation.progress(&item.id).map_or_else(|| t("Reading its files…").to_string(), |(words, _)| words),
                ValidationStatus::Stale => t("It has changed since its last check: press to check it again").to_string(),
                ValidationStatus::Failed(why) => sentence(why),
                ValidationStatus::Ready(_) => {
                    let when = self.mod_validation.report(&item.id).and_then(|saved| std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(saved.checked_unix))).map_or_else(String::new, crate::battles::age);
                    tf("Checked {when} against your game", &[("when", &when)])
                }
            }
        };
        let response = ui.interact(rect, Id::new("mod_notice"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{title}. {under}")));
        widgets::reveal_focus(ui, &response);
        if response.clicked() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button); }
        let hot = screen::heat(ui, &response);
        let mut works = Works::new(ui.ctx(), weight);
        works.of(rect.expand(ta_ui::steel::reach(weight))).glass(rect, INSET);
        ui.painter().add(works.done());
        if hot > 0.01 { ui.painter().add(screen::wash(rect, 0.6 * hot)); }
        // (Four lamps at its right, in the colour of how it came out; dark where it has not been looked at.)
        let lamps = Rect::from_center_size(pos2(rect.max.x - by(weight, 14.0, 20.0) - 13.0, rect.center().y), vec2(26.0, by(weight, 13.0, 17.0).round()));
        let (left, room) = (rect.min.x + by(weight, 14.0, 20.0), lamps.min.x - rect.min.x - by(weight, 14.0, 20.0) - 12.0);
        let title = widgets::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)), by(weight, 13.5, 15.0), room, 0.75);
        let under = library::parts_in(ui, &under, by(weight, 12.0, 13.2), room);
        screen::lettered(ui, screen::standing_on(&title, left, rect.min.y + rect.height() * 0.46), title, if colour == RED { RED } else { TEXT_BRIGHT.lerp_to_gamma(CREAM_BRIGHT, hot) });
        ui.painter().galley_with_override_text_color(screen::standing_on(&under, left, rect.min.y + rect.height() * 0.77), under, library::said(hot, false));
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lamps(lamps, 4, if colour == STEEL { 0.0 } else { 4.0 }, Lamp::of(colour));
        ui.painter().add(works.done());
        notice.steel(ui, |_| {});
        widgets::focus_ring(ui, &response, rect.shrink(ta_ui::steel::half(weight) + 3.0));
        response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("View validation results and known compatibility issues")).clicked()
    }

    /// What there is to know of a mod at a glance: who made it; the release there is to get; what it adds and changes,
    /// and who needs it in a multiplayer battle, once that is worked out.
    fn mod_facts(&mut self, item: &Item) -> Vec<Fact<'static>> {
        let manifest = self.mods.get(&item.id).map(|entry| entry.info.manifest.clone());
        let mut facts = Vec::new();
        let team = item.catalogue.map(|entry| entry.team.to_string()).or_else(|| manifest.as_ref().map(|manifest| super::listed(&manifest.authors))).unwrap_or_default();
        if !team.is_empty() { facts.push(Fact::new(n("MADE BY"), team)); }
        if let Some(entry) = item.catalogue && (manifest.is_none() || mod_library::update(entry, self.mods.updatable_version(&item.id)).is_some()) {
            facts.extend(getmods::release_facts(entry));
        }
        let Some(manifest) = manifest else { return facts };
        let mut adds = self.mod_holds(&item.id);
        match manifest.computer_players.len() {
            0 => {}
            1 => adds.push(t("1 computer player").to_string()),
            many => adds.push(tf("{n} computer players", &[("n", &many)])),
        }
        let some = !adds.is_empty();
        if some { facts.push(Fact::new(n("ADDS"), super::listed(&adds))); }
        match self.changes_of(&item.id) {
            None => facts.push(Fact::new(n("CHANGES"), t("Working it out…").to_string())),
            // (Why it could not be: said below, where what it changes is told in full.)
            Some(Err(_)) => {}
            Some(Ok(changes)) => {
                let changed: usize = changes.overrides.iter().map(|(_, count)| count).sum();
                let words = match changed {
                    0 if !changes.replaces.is_empty() => None,
                    0 => Some(t(if some { "Nothing else" } else { "Nothing" }).to_string()),
                    1 => Some(t("1 file").to_string()),
                    many => Some(tf("{n} files", &[("n", &ta_ui::i18n::grouped(many as u64))])),
                };
                if let Some(words) = words { facts.push(Fact::new(n("CHANGES"), words)); }
                facts.push(Fact::new(n("MULTIPLAYER"), t(if changes.everyone { "Everyone needs it" } else { "Only you need it" }).to_string()));
            }
        }
        facts
    }

    /// What the mod `id` changes, once it is worked out (asked for with this): against the game, Reborn's own and the
    /// mods on, in the order the game will load them.
    fn changes_of(&mut self, id: &str) -> Option<Result<mod_library::Changes, String>> {
        let (mods, game) = (&self.mods, self.detection.install().map(|install| install.root.as_path()));
        let order = match &mods.resolution { Resolution::Ok(order) => order, Resolution::Err(_) => &self.config.mods.enabled };
        let request = || mod_library::ChangesRequest {
            game_dir: game.map(std::path::Path::to_path_buf),
            builtin: ta_vfs::builtin_dir(),
            mods: mods.mods.iter().map(|entry| entry.info.clone()).collect(),
            order: order.clone(),
            target: id.to_string(),
        };
        self.mod_library.changes.get(mod_library::Question { target: id, look: mods.look, order, game }, request).cloned()
    }

    /// What a mod is: its last install's failure, where that is news; its words; what there is to know of it at a
    /// glance, and then the rest.
    fn mod_about(&mut self, ui: &mut Ui, item: &Item, actions: &mut Vec<Action>) {
        let installed = self.mods.get(&item.id).cloned();
        // (A failed install says why where it is seen first, under what tries it again. Its cross where a rail's is: the
        // mod is as it was before.)
        if let Some(Stage::Failed(why)) = self.installer.stages.get(&item.id) {
            ui.horizontal_top(|ui| {
                let room = getmods::rail_width(ui);
                ui.allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(room);
                    super::mod_order::marked_lines(ui, Mark::Error, None, RichText::new(why).color(RED));
                });
                if widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked() { actions.push(Action::DismissInstall(item.id.clone())); }
            });
        }
        let words = |ui: &mut Ui, words: &str| ui.add(egui::Label::new(RichText::new(words).font(body(14.3)).color(TEXT)).wrap());
        let facts = |ui: &mut Ui, facts: &[Fact<'_>]| {
            if facts.is_empty() { return; }
            ui.add_space(space::XS);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                library::facts(ui, facts);
            });
            ui.add_space(space::XS);
        };
        let told = self.mod_facts(item);
        match (item.catalogue, &installed) {
            (Some(entry), _) => {
                words(ui, t(entry.pitch));
                facts(ui, &told);
                self.roll_back_link(ui, item, actions);
                if (installed.is_some() && entry.fit == Fit::Partly) || !entry.tags.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if installed.is_some() && entry.fit == Fit::Partly { widgets::tag(ui, "KNOWN GAPS", WARN); }
                        for tag in entry.tags { widgets::tag(ui, tag, STEEL); }
                    });
                }
                if let Some(page) = getmods::links_ui(ui, entry, installed.is_some()) { actions.push(Action::OpenUrl(page)); }
                if !entry.note.is_empty() {
                    ui.add(egui::Label::new(RichText::new(t(entry.note)).font(body(12.5)).color(if entry.fit == Fit::Partly { WARN } else { STEEL })).wrap());
                }
                if let Some(newer) = self.media.newer(entry)
                    && ui.link(RichText::new(tf("Newer on ModDB: {title} (not tried here yet)", &[("title", &newer.title)])).font(body(12.5))).clicked() {
                    actions.push(Action::OpenUrl(newer.link.clone()));
                }
                let issues = entry.review_issues();
                if !issues.is_empty() {
                    ui.add_space(space::XS);
                    ui.label(widgets::caption("KNOWN ISSUES"));
                    for issue in issues {
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new("·").color(CREAM_DIM));
                            ui.add(egui::Label::new(RichText::new(t(issue.title)).color(TEXT)).wrap());
                        });
                    }
                }
            }
            (None, Some(entry)) => {
                let manifest = &entry.info.manifest;
                if self.supcom_update(&item.id).is_some() {
                    ui.add(egui::Label::new(RichText::new(t("Made by an older TA Reborn: UPDATE… imports it again from your copy of the game.")).color(WARN)).wrap());
                }
                let bundled = self.mods.comes_with_the_game(&item.id);
                if !manifest.description.is_empty() { words(ui, crate::supcom::mod_description(manifest)); }
                facts(ui, &told);
                self.roll_back_link(ui, item, actions);
                ui.horizontal_wrapped(|ui| {
                    // (One that comes with TA Reborn: the game's own, turned off rather than removed.)
                    if bundled {
                        widgets::tag(ui, "COMES WITH TA REBORN", GREEN).on_hover_text(t("This mod comes with TA Reborn and is updated with it. Turn it off if you would rather not have it."));
                    }
                    // (A mod that brings computer players among other things: its kind does not say so.)
                    if !manifest.computer_players.is_empty() && item.kind(&self.mods) != mod_library::Kind::ComputerPlayer {
                        widgets::tag(ui, mod_library::computer_players_word(manifest.computer_players.len()), STEEL);
                    }
                    // (Its own words for what it is: as written, but for its kind, said already.)
                    let kind = item.kind(&self.mods).label();
                    for tag in manifest.tags.iter().map(|tag| tag.trim().to_uppercase()).filter(|tag| !tag.is_empty() && tag != kind).take(12) {
                        widgets::tag(ui, &tag, STEEL);
                    }
                });
                // (Its computer players: a card each, what it plays like, its options, how the game
                // takes it; how to play with them.)
                self.computer_players_section(ui, &item.id);
                // (The factions' mod: those it holds, which its banner shows.)
                if crate::supcom::import_tab(manifest) == Some(crate::supcom::Tab::Factions) {
                    let sides = self.held_factions(&entry.info.path);
                    if !sides.is_empty() {
                        ui.add(egui::Label::new(RichText::new(tf("Its factions: {factions}", &[("factions", &super::listed(&sides))])).color(STEEL)).wrap());
                    }
                }
                // (The mods by their names: the installed copy's, else the catalogue's.)
                if !manifest.depends.is_empty() {
                    let names: Vec<String> = manifest.depends.iter().map(|id| self.mod_name(id)).collect();
                    ui.add(egui::Label::new(RichText::new(tf("requires {mods}", &[("mods", &super::listed(&names))])).color(STEEL)).wrap());
                }
                if !manifest.conflicts.is_empty() {
                    let names: Vec<String> = manifest.conflicts.iter().map(|id| self.mod_name(id)).collect();
                    ui.add(egui::Label::new(RichText::new(tf("cannot be on with {mods}", &[("mods", &super::listed(&names))])).color(STEEL)).wrap());
                }
                if !manifest.requires_reborn.trim().is_empty() {
                    let older = ta_vfs::mods::version_older(ta_vfs::mods::REBORN_VERSION, &manifest.requires_reborn) == Some(true);
                    let words = if older { tf("needs TA Reborn {version} or later: this is {current}", &[("version", &manifest.requires_reborn.trim()), ("current", &ta_vfs::mods::REBORN_VERSION)]) }
                        else { tf("needs TA Reborn {version} or later", &[("version", &manifest.requires_reborn.trim())]) };
                    ui.add(egui::Label::new(RichText::new(words).color(if older { RED } else { STEEL })).wrap());
                }
            }
            (None, None) => {}
        }
        self.mod_presentation(ui, item, actions);
    }

    /// The version its last update replaced, kept to go back to (asked first: the one installed now goes).
    fn roll_back_link(&self, ui: &mut Ui, item: &Item, actions: &mut Vec<Action>) {
        let Some(version) = self.mods.previous.get(&item.id).filter(|_| item.installed) else { return };
        let blocked = self.removal_blocked_for(&item.id);
        let words = tf("ROLL BACK TO {version}", &[("version", &super::version_shown(version))]);
        let link = ui.add_enabled_ui(blocked.is_none(), |ui| widgets::text_link(ui, &words)).inner;
        let link = match blocked { Some(why) => link.disabled_tip(why), None => link.hover_tip(t("Put back the version its last update replaced")) };
        if link.clicked() { actions.push(Action::RollBack(item.id.clone())); }
    }

    /// What an installed mod shows of itself beyond its words: its web pages (its manifest's
    /// `source`, where the catalogue does not give one, and `links`) and its screenshots, a click
    /// on one showing them on the whole window.
    fn mod_presentation(&mut self, ui: &mut Ui, item: &Item, actions: &mut Vec<Action>) {
        let Some(info) = self.mods.get(&item.id).map(|entry| entry.info.clone()) else { return };
        let manifest = &info.manifest;
        let mut links: Vec<(String, String)> = Vec::new();
        if item.catalogue.is_none() && ta_vfs::mods::web_address(&manifest.source) {
            links.push((t("MOD PAGE").to_string(), manifest.source.trim().to_string()));
        }
        links.extend(manifest.links.iter().filter(|(label, url)| !label.trim().is_empty() && ta_vfs::mods::web_address(url))
            .map(|(label, url)| (label.trim().to_uppercase(), url.trim().to_string())));
        if !links.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
                for (label, url) in links {
                    // (Links, to screen readers and the keys too: underlined as the keys come.)
                    let response = ui.link(RichText::new(format!("{label} ↗")).font(strong(12.0)).color(CREAM)).hover_tip(url.as_str());
                    widgets::reveal_focus(ui, &response);
                    if response.clicked() { actions.push(Action::OpenUrl(url)); }
                }
            });
        }
        if !manifest.theme.is_empty() {
            self.mod_theme_preview(ui, &info);
        }
        let count = crate::mod_media::ModMedia::screenshots(&info);
        if count == 0 { return; }
        ui.add_space(space::XS);
        ui.label(widgets::caption("SCREENSHOTS"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for index in 0..count {
                let (rect, _) = ui.allocate_exact_size(vec2(112.0, 63.0), Sense::hover());
                let id = Id::new(("mod_screenshot", &item.id, index));
                let response = ui.interact(rect, id, Sense::click());
                let shot = self.mod_media.borrow_mut().screenshot(&info, index, false);
                let label = tf("Screenshot {n} of {count}", &[("n", &(index + 1)), ("count", &count)]);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
                widgets::reveal_focus(ui, &response);
                library::picture(ui, rect, shot.texture(), shot.failed());
                if response.hovered() || response.has_focus() { ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.5, LIVE), StrokeKind::Inside); }
                widgets::focus_ring(ui, &response, rect);
                let response = response.on_hover_cursor(egui::CursorIcon::ZoomIn);
                // (One that cannot be shown says so, to the pointer and to screen readers.)
                let response = if shot.failed() {
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(t("This picture could not be shown.")));
                    response.hover_tip(t("This picture could not be shown."))
                } else { response };
                if response.clicked() { self.mod_lightbox = Some(crate::mod_media::Lightbox::new(&item.id, index, Some(id))); }
            }
        });
    }

    /// A mod's interface theme, as its battles' HUD shows it: a corner of that HUD in its colours
    /// and pictures ([`crate::theme_preview`]), its colours (each named, with its value), the
    /// sides of its own.
    fn mod_theme_preview(&mut self, ui: &mut Ui, info: &ta_vfs::mods::ModInfo) {
        let theme = &info.manifest.theme;
        let p = ta_ui::theme::Palette::REBORN.themed(&|key| theme.colour("", key).and_then(ta_ui::theme::parse_colour));
        ui.add_space(space::XS);
        ui.label(widgets::caption("INTERFACE THEME"));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(460.0), crate::theme_preview::HEIGHT), Sense::hover());
        let (bar, column) = {
            let mut media = self.mod_media.borrow_mut();
            (media.theme_picture(info, "bar"), media.theme_picture(info, "panel"))
        };
        crate::theme_preview::paint(ui, rect, &p, crate::theme_preview::Pictures { column: column.as_ref(), bar: bar.as_ref() });
        // Its colours, each with its name in mod.toml and its value (to screen readers too).
        let colours = [("accent", p.accent), ("text", p.text), ("dim", p.steel), ("panel", p.panel), ("metal", p.metal_bar), ("energy", p.energy_bar), ("good", p.good), ("bad", p.bad), ("info", p.info)];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 5.0);
            for (key, colour) in colours {
                let words = format!("{key} #{:02x}{:02x}{:02x}", colour.r(), colour.g(), colour.b());
                let text = widgets::galley(ui, RichText::new(&words).font(mono(11.0)).color(STEEL));
                let (at, response) = ui.allocate_exact_size(vec2(18.0 + 6.0 + text.size().x, 18.0), Sense::hover());
                let chip = Rect::from_min_size(at.min, vec2(18.0, 18.0));
                ui.painter().rect(chip, CornerRadius::ZERO, colour, Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
                ui.painter().galley(pos2(chip.right() + 6.0, at.center().y - text.size().y / 2.0), text, STEEL);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
            }
            // (Sides with colours of their own: each in its accent.)
            for (side, look) in &theme.sides {
                let accent = look.colour("accent").and_then(ta_ui::theme::parse_colour).unwrap_or(p.accent);
                ui.label(RichText::new(side.to_uppercase()).font(strong(11.5)).color(accent));
            }
        });
        use ta_data::words::{Fill, Words};
        let mut extras = Vec::new();
        if !theme.font.trim().is_empty() { extras.push(Fill::Words(Words::text(n("its own font")))); }
        if theme.texture("", "panel").is_some() { extras.push(Fill::Words(Words::text(n("pictures behind its panels")))); }
        // (Listed as the language lists things: "A and B".)
        let listed = Words { text: "{extras}".into(), fills: vec![("extras".into(), Fill::List(extras.clone()))], raw: true }.render(&|text| t(text).to_string());
        let what = if extras.is_empty() { t("Battles played with this mod show the HUD in these colours.").to_string() }
            else { tf("Battles played with this mod show the HUD in these colours, with {extras}.", &[("extras", &listed)]) };
        ui.add(egui::Label::new(RichText::new(what).font(body(12.5)).color(STEEL)).wrap())
            .hover_tip(t("A player may turn mods' themes off: MODS' INTERFACE THEMES, in the game's Interface options."));
    }

    /// A mod's screenshots on the whole window, while one is chosen: a dialog over the page (which
    /// takes no clicks, keys or focus under it), the keys put on its close button as it opens;
    /// the arrows (and the keys ← →) step through them; Escape, the cross or a click beside the
    /// picture closes it, the keys going back to the screenshot it opened from. A question the
    /// launcher asks meanwhile stands over it, and takes the keys. It closes too as the details
    /// show another mod.
    fn mod_lightbox_ui(&mut self, ui: &mut Ui) {
        let Some(lightbox) = self.mod_lightbox.clone() else { return };
        let ctx = ui.ctx().clone();
        let info = (self.mods_tab == ModsTab::Library && self.mod_library.selected == lightbox.id)
            .then(|| self.mods.get(&lightbox.id).map(|entry| entry.info.clone())).flatten();
        let count = info.as_ref().map_or(0, crate::mod_media::ModMedia::screenshots);
        let Some(info) = info.filter(|_| count > 0) else {
            self.close_lightbox(&ctx, None);
            return;
        };
        let index = lightbox.index.min(count - 1);
        // The keys its own, unless a question stands over it.
        let layer = egui::LayerId::new(egui::Order::Foreground, Id::new("mod_lightbox"));
        let on_top = ctx.memory(|memory| memory.top_modal_layer().is_none_or(|top| top == layer))
            && !self.question_open() && !egui::Popup::is_any_open(&ctx);
        let (mut close, mut step) = (false, 0i32);
        let mut arrows = false;
        if on_top {
            ctx.input_mut(|input| {
                // (Seen before they are taken: egui moves the focus with them otherwise, ← and → too.)
                arrows = input.events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight, pressed: true, .. }));
                close |= input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
                if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) { step -= 1; }
                if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) { step += 1; }
            });
        }
        let screen = ctx.content_rect();
        let shot = self.mod_media.borrow_mut().screenshot(&info, index, true);
        let title = format!("{} · {}", crate::supcom::mod_name(&info.manifest).to_uppercase(), tf("{n} of {count}", &[("n", &(index + 1)), ("count", &count)]));
        let mut focused_close = false;
        egui::Area::new(layer.id).order(egui::Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
            ui.set_min_size(screen.size());
            // (To screen readers, a dialog named as its title.)
            ctx.accesskit_node_builder(layer.id.with("move"), |node| {
                node.set_role(egui::accesskit::Role::Dialog);
                node.set_modal();
                node.set_label(title.as_str());
            });
            let painter = ui.painter().clone();
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(232));
            // (The backdrop and the picture take clicks, never the keys.)
            if ui.interact(screen, Id::new("mod_lightbox_back"), Sense::CLICK).clicked() { close = true; }
            let area = Rect::from_min_max(screen.min + vec2(72.0, 56.0), screen.max - vec2(72.0, 40.0));
            // Its title, kept clear of the close button and cut short on a small window; its
            // buttons. (Before what changes from frame to frame, so that they keep the widget
            // ids egui gives them, and the close button the keys.)
            let room = (screen.width() - 2.0 * 64.0).max(1.0);
            ui.put(Rect::from_center_size(pos2(screen.center().x, screen.top() + 28.0), vec2(room, 24.0)),
                egui::Label::new(RichText::new(&title).font(strong(14.0)).color(TEXT_BRIGHT)).truncate());
            let button = |ui: &mut Ui, at: Pos2, glyph: widgets::Glyph| {
                ui.put(Rect::from_center_size(at, vec2(36.0, 36.0)), |ui: &mut Ui| widgets::glyph_button(ui, glyph, vec2(36.0, 36.0), widgets::Tone::Secondary, true))
            };
            let close_button = button(ui, pos2(screen.right() - 30.0, screen.top() + 28.0), widgets::Glyph::Close);
            if lightbox.focus && on_top {
                close_button.request_focus();
                focused_close = true;
            }
            if close_button.clicked() { close = true; }
            if count > 1 {
                for (glyph, x, by, name) in [(widgets::Glyph::Left, screen.left() + 36.0, -1, n("Previous")), (widgets::Glyph::Right, screen.right() - 36.0, 1, n("Next"))] {
                    let response = button(ui, pos2(x, area.center().y), glyph);
                    ctx.accesskit_node_builder(response.id, |node| node.set_label(t(name)));
                    if response.clicked() { step += by; }
                }
            }
            // The picture, as large as fits between the arrows.
            match shot.texture() {
                Some(texture) => {
                    let size = texture.size_vec2();
                    let scale = (area.width() / size.x.max(1.0)).min(area.height() / size.y.max(1.0));
                    let shown = Rect::from_center_size(area.center(), size * scale);
                    painter.image(texture.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    painter.rect_stroke(shown, CornerRadius::ZERO, Stroke::new(1.0, LINE), StrokeKind::Outside);
                    let picture = ui.interact(shown, Id::new("mod_lightbox_picture"), Sense::CLICK);
                    picture.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, tf("Screenshot {n} of {count}", &[("n", &(index + 1)), ("count", &count)])));
                }
                None => {
                    let well = Rect::from_center_size(area.center(), vec2(320.0, 180.0));
                    library::picture(ui, well, None, shot.failed());
                    if shot.failed() {
                        let words = Rect::from_min_size(pos2(well.left() - 80.0, well.bottom() + 10.0), vec2(well.width() + 160.0, 24.0));
                        ui.put(words, egui::Label::new(RichText::new(t("This picture could not be shown.")).color(STEEL)).truncate());
                    }
                }
            }
        });
        // (egui moves the keys at the frame's end to whatever lies the arrows' way, the page
        // behind too: here they step through the screenshots instead.)
        if arrows { ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None)); }
        if close {
            self.close_lightbox(&ctx, lightbox.from);
        } else {
            // Over the page, whose widgets take no clicks, keys or focus under it (from the next
            // frame: egui's modal layer; not set as it closes, so that the page takes them at once).
            ctx.memory_mut(|memory| memory.set_modal_layer(layer));
            self.mod_lightbox = Some(crate::mod_media::Lightbox {
                index: (index as i32 + step).rem_euclid(count as i32) as usize,
                focus: lightbox.focus && !focused_close,
                ..lightbox
            });
        }
    }

    /// The screenshots on the whole window closed, their pictures let go; the keys back on the
    /// screenshot they were opened from (`from`), when they close as asked.
    fn close_lightbox(&mut self, ctx: &egui::Context, from: Option<Id>) {
        self.mod_lightbox = None;
        self.mod_media.get_mut().close_full();
        if let Some(from) = from { ctx.data_mut(|data| data.insert_temp(lightbox_back_id(), from)); }
    }

    /// The Mods library left (another page, the load order): its screenshots on the whole window
    /// closed, what the player asked of a preview forgotten, and what only the library shows let
    /// go (the previews, read and being read, and the pictures on the whole window).
    pub(crate) fn leave_mod_library(&mut self) {
        self.mod_lightbox = None;
        self.preview_choice = None;
        self.mod_media.get_mut().release();
    }

    /// What an installed mod changes, its documents and where it is.
    fn mod_files(&mut self, ui: &mut Ui, item: &Item, actions: &mut Vec<Action>) {
        let Some(entry) = self.mods.get(&item.id).cloned() else { return };
        let on = self.config.mods.enabled.contains(&item.id);
        // (Its check in brief, once there is one: a click opens the report.)
        widgets::passing(ui, |ui| if let Some(saved) = self.mod_validation.report(&item.id) {
            ui.add_space(space::S);
            ui.label(widgets::caption("COMPATIBILITY"));
            if super::mod_report::report_brief(ui, saved) { actions.push(Action::ShowModReport(item.id.clone())); }
        });
        ui.add_space(space::S);
        // (Its lines come once they are worked out: what is under them stays who it is.)
        ui.scope(|ui| self.mod_changes(ui, &item.id, on));
        ui.add_space(space::XS);
        let place = if entry.is_archive() { entry.info.path.parent().map(|p| p.to_path_buf()) } else { Some(entry.info.path.clone()) };
        ui.label(widgets::caption(&ta_ui::i18n::upper(folder_label(self.mods.folder_label(&entry)))));
        path_label(ui, &entry.info.path, STEEL);
        if let Some(place) = place && widgets::text_link(ui, "SHOW SOURCE FILES").hover_tip(place.display().to_string()).clicked() {
            actions.push(Action::OpenPath(place));
        }
    }

    /// What the mod changes of the game and of the other mods on (worked out in the
    /// background), and its documents.
    fn mod_changes(&mut self, ui: &mut Ui, id: &str, on: bool) {
        ui.label(widgets::caption("WHAT IT CHANGES"));
        match self.changes_of(id) {
            None => widgets::busy_line(ui, t("Working it out…")),
            Some(Err(error)) => { super::wrapped(ui, &sentence(&error), RED); }
            Some(Ok(changes)) => {
                if !on { ui.label(RichText::new(t("When it is on:")).color(STEEL)); }
                ui.label(RichText::new(tf("Its files: {n}", &[("n", &changes.files)])).color(TEXT));
                if changes.overrides.is_empty() && changes.loses_to.is_empty() && changes.replaces.is_empty() {
                    ui.label(RichText::new(t("It replaces nothing of the game's or of the other mods'.")).color(STEEL));
                }
                if !changes.replaces.is_empty() {
                    let archives = super::listed(&changes.replaces);
                    super::wrapped(ui, &tf("Archives of {source} it takes the place of: {archives}", &[("source", &t("Total Annihilation")), ("archives", &archives)]), TEXT)
                        .hover_tip(t("With the mod on, these are not read at all, as installing the mod in TA's folder overwrote them"));
                }
                for (source, count) in &changes.overrides {
                    ui.label(RichText::new(tf("Files of {source} it replaces: {n}", &[("n", count), ("source", source)])).color(TEXT));
                }
                for (source, count) in &changes.loses_to {
                    ui.label(RichText::new(tf("Its files {source} replaces (loaded later): {n}", &[("n", count), ("source", source)])).color(WARN));
                }
                if !changes.docs.is_empty() {
                    ui.add_space(space::XS);
                    ui.label(widgets::caption("DOCUMENTS"));
                    let docs = changes.docs.clone();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(14.0, 4.0);
                        for path in docs {
                            let name = path.file_name().map_or(String::new(), |name| name.to_string_lossy().to_string());
                            if ui.link(RichText::new(name).font(body(12.5))).hover_tip(path.display().to_string()).clicked() { self.push(Action::OpenPath(path)); }
                        }
                    });
                }
            }
        }
    }

    /// The folders mods are looked for in, in a dialog.
    pub(crate) fn mod_folders_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_mod_folders { return; }
        let folders = self.mods.folders.clone();
        let packages = self.mods.packages.clone();
        let found = self.game_folder_found();
        let blocked = self.import_under_way();
        let extra = self.config.mods.extra_dir.clone();
        let mut actions = Vec::new();
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 700.0);
        let height = (ctx.content_rect().height() - 24.0).max(1.0);
        let title = t("MOD FOLDERS").to_string();
        let response = ta_ui::panel::modal(ctx, "launcher_mod_folders", Panel::new(&title).exit(Exit::Close).width(width).max_height(height), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            widgets::pretty_label(ui, RichText::new(t("Mods are found in these folders, looked through in this order: where two hold a mod of the same id, the first one wins.")).color(TEXT));
            Rows::show(ui, |ui, rows| {
                for (index, folder) in folders.iter().enumerate() {
                    // (The extra folder was there when it was chosen: gone, its drive is away, and an empty folder made
                    // there would hold none of its mods.)
                    let away = !folder.exists && folder.label == modlist::EXTRA_FOLDER_LABEL;
                    let name = ta_ui::i18n::upper(folder_label(folder.label));
                    let holds = super::mods_counted(self.mods.mods.iter().filter(|entry| entry.folder == index).count());
                    let (lamp, lit, word) = if folder.exists { (Lamp::Green, true, (holds.as_str(), STEEL)) }
                        else if away { (Lamp::Red, true, (t("CANNOT BE REACHED"), RED)) }
                        else { (Lamp::Green, false, (t("NOT CREATED"), STEEL_DIM)) };
                    // The program's own folders may need admin rights, so they are never created here.
                    let can_open = folder.exists || !matches!(folder.label, modlist::APP_FOLDER_LABEL | modlist::BUNDLED_FOLDER_LABEL);
                    rows.row(ui, &Row { word: Some(word), under: Under::Path(&folder.path), ..Row::of(lamp, lit, &name) }, |ui| {
                        if can_open && !away && ui.add(ActionButton::secondary("OPEN").height(28.0)).clicked() { actions.push(Action::OpenFolder(folder.path.clone())); }
                    });
                    // (Downloads put in it as they came: not mods until installed. Each with its INSTALL.)
                    for (_, package) in packages.iter().filter(|(at, _)| *at == index) {
                        let file = package.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                        let line = tf("{file}: a mod's download, not a mod", &[("file", &file)]);
                        let (name, said) = ta_ui::rows::parted(&line);
                        rows.row(ui, &Row { word: Some((said, WARN)), inside: true, ..Row::of(Lamp::Amber, true, name) }, |ui| {
                            let install = ui.add_enabled(blocked.is_none(), ActionButton::primary("INSTALL").height(28.0));
                            let install = match blocked { Some(why) => install.disabled_tip(why), None => install.hover_tip(t("Install it as a mod (the download is left where it is)")) };
                            if install.clicked() { actions.push(Action::InstallPackage(package.clone())); }
                        });
                    }
                }
                if extra.is_none() {
                    let row = Row { under: Under::Words(t("Not set — add one to use mods stored elsewhere")), ..Row::of(Lamp::Green, false, t("EXTRA FOLDER")) };
                    rows.row(ui, &row, |ui| if ui.add(ActionButton::secondary("ADD EXTRA FOLDER…").height(28.0)).clicked() { actions.push(Action::BrowseExtraModsDir); });
                }
            });
            // (The mods in the original game's folder: offered over the library until put away
            // there, here always.)
            if !found.is_empty() {
                ui.add_space(space::S);
                ui.label(widgets::caption("IN YOUR TOTAL ANNIHILATION FOLDER"));
                Rows::show(ui, |ui, rows| for (id, name, archives) in &found {
                    let holds = tf("{n} archives in the game's folder", &[("n", archives)]);
                    rows.row(ui, &Row { under: Under::Line(&holds), ..Row::of(Lamp::Green, false, name) }, |ui| {
                        if add_as_mod(ui).clicked() { actions.push(Action::AddGameFolderMod(id.clone())); }
                    });
                });
            }
            if extra.is_some() {
                ui.add_space(space::XS);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(ActionButton::secondary("CHANGE EXTRA FOLDER…")).clicked() { actions.push(Action::BrowseExtraModsDir); }
                    if ui.add(ActionButton::secondary("REMOVE EXTRA FOLDER")).clicked() { actions.push(Action::ClearExtraModsDir); }
                });
            }
        });
        if response.exit { self.show_mod_folders = false; }
        for action in actions { self.push(action); }
    }

    /// The mods of the extra folder that are on, and the mods on that need them: what removing the
    /// folder turns off (none of them would be found). The folder away, its mods are found nowhere:
    /// those known to have been in it, or (settings of a version that did not keep which) any on that
    /// is found nowhere.
    fn extra_folder_mods_on(&self) -> (Vec<String>, Vec<String>) {
        let enabled = &self.config.mods.enabled;
        let known = &self.config.mods.in_extra;
        let away = self.mods.extra_away().is_some();
        let theirs: Vec<String> = enabled.iter()
            .filter(|id| match self.mods.get(id) {
                Some(entry) => self.mods.folder_label(entry) == modlist::EXTRA_FOLDER_LABEL,
                None => away && (known.is_empty() || known.contains_key(*id)),
            })
            .cloned().collect();
        let mut needing: Vec<String> = Vec::new();
        for id in &theirs {
            for other in self.mods.dependents_on(id, enabled) {
                if !theirs.contains(&other) && !needing.contains(&other) { needing.push(other); }
            }
        }
        (theirs, needing)
    }

    /// REMOVE EXTRA FOLDER's question: the folder is no longer looked in (what is in it stays where
    /// it is), and its mods that are on go off, with the mods that need them, as it says.
    pub(crate) fn clear_extra_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_clear_extra { return; }
        let Some(folder) = self.config.mods.extra_dir.clone() else {
            self.confirm_clear_extra = false;
            return;
        };
        let (theirs, needing) = self.extra_folder_mods_on();
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 560.0);
        let (mut remove, mut keep) = (false, false);
        let title = t("REMOVE THE EXTRA FOLDER?").to_string();
        let response = ta_ui::panel::modal(ctx, "launcher_clear_extra", Panel::new(&title).exit(Exit::Close).width(width), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            widgets::pretty_label(ui, RichText::new(t("TA Reborn stops looking for mods in this folder. Nothing in it is moved or deleted: add it again to use its mods.")).color(TEXT));
            Rows::show(ui, |ui, rows| {
                let (name, away) = (ta_ui::i18n::upper(folder_label(modlist::EXTRA_FOLDER_LABEL)), self.mods.extra_away().is_some());
                let holds = super::mods_counted(self.mods.mods.iter().filter(|entry| self.mods.folder_label(entry) == modlist::EXTRA_FOLDER_LABEL).count());
                let word = if away { (t("CANNOT BE REACHED"), RED) } else { (holds.as_str(), STEEL) };
                rows.row(ui, &Row { word: Some(word), under: Under::Path(&folder), ..Row::of(if away { Lamp::Red } else { Lamp::Green }, true, &name) }, |_| {});
                let goes = [(&theirs, n("Its mods that are on go off: {mods}.")), (&needing, n("What needs them goes off too: {mods}."))];
                for (mods, said) in goes.into_iter().filter(|(mods, _)| !mods.is_empty()) {
                    rows.row(ui, &Row::said(Lamp::Amber, true, &tf(said, &[("mods", &names(mods))]), WARN), |_| {});
                }
            });
            ui.add_space(space::XS);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                remove = ui.add(ActionButton::danger("REMOVE")).clicked();
                keep = ui.add(ActionButton::primary("KEEP")).clicked();
            });
        });
        if keep {
            self.confirm_clear_extra = false;
        } else if remove {
            self.confirm_clear_extra = false;
            let off: Vec<String> = theirs.into_iter().chain(needing).collect();
            modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
            self.config.mods.extra_dir = None;
            self.refresh_mods();
            self.notify(t("The extra folder is removed: its mods are no longer looked for."), GREEN);
        } else if response.exit {
            self.confirm_clear_extra = false;
        }
    }

    /// Why the mod `id`, off, cannot be switched on: it needs a newer TA Reborn than this (the
    /// game would leave it out). None for a mod that is on, or that can be.
    pub(crate) fn switch_blocked(&self, id: &str) -> Option<String> {
        if self.config.mods.enabled.iter().any(|on| on == id) { return None; }
        let needs = self.mods.get(id)?.info.manifest.requires_reborn.trim().to_string();
        (ta_vfs::mods::version_older(ta_vfs::mods::REBORN_VERSION, &needs) == Some(true))
            .then(|| tf("It needs TA Reborn {version} or later: this is {current}. Update TA Reborn to play it.", &[("version", &needs), ("current", &ta_vfs::mods::REBORN_VERSION)]))
    }

    /// A mod's name as the library shows it, found or not ([`modlist::ModList::name`]).
    pub(crate) fn mod_name(&self, id: &str) -> String { self.mods.name(id) }

    /// Before a mod goes on while mods it should not be on with are on: a second total conversion
    /// (turn the other off, or keep both), or a mod it cannot be on with (turn that off). What
    /// goes off with them (the mods on that need them) and what comes on with it (what it needs)
    /// are said.
    pub(crate) fn turn_on_dialog(&mut self, ctx: &egui::Context) {
        let Some(question) = self.turn_on_prompt.clone() else { return };
        let enabled = self.config.mods.enabled.clone();
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        let new = self.mod_name(&question.id);
        let others = question.others();
        let needs = self.mods.turn_on(&question.id, &enabled).needs;
        // (The mods on that need those going off go with them.)
        let mut going: Vec<String> = Vec::new();
        for other in &others {
            for dependent in self.mods.dependents_on(other, &enabled) {
                if dependent != question.id && !needs.contains(&dependent) && !others.contains(&dependent) && !going.contains(&dependent) { going.push(dependent); }
            }
        }
        let title = tf("TURN ON {name}?", &[("name", &ta_ui::i18n::upper(&new))]);
        let (mut choice, mut cancel) = (None, false);
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 560.0);
        let accent = if question.conflicts.is_empty() { WARN } else { RED };
        let response = ta_ui::panel::modal(ctx, "launcher_conversion", Panel::new(&title).exit(Exit::Close).width(width).max_height((ctx.content_rect().height() - 24.0).max(1.0)).lamps(Lamp::of(accent)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // (The mods it is about, then why not, and what else a switch does: each by its lamp.)
            Rows::show(ui, |ui, rows| {
                self.mod_told(ui, rows, &question.id);
                for other in &others { self.mod_told(ui, rows, other); }
                let line = |ui: &mut Ui, lamp: Lamp, lit: bool, text: String, colour: Color32| rows.row(ui, &Row::said(lamp, lit, &text, colour), |_| {});
                if !question.conflicts.is_empty() {
                    line(ui, Lamp::Red, true, tf("{name} cannot be on with {others}: they change the same things in ways that break each other.", &[("name", &new), ("others", &names(&question.conflicts))]), TEXT);
                }
                let conversions: Vec<String> = question.conversions.iter().filter(|id| !question.conflicts.contains(id)).cloned().collect();
                if !conversions.is_empty() {
                    line(ui, Lamp::Amber, true, tf("{name} remakes the whole game, as {others} does: such mods are rarely made to be played together.", &[("name", &new), ("others", &names(&conversions))]), TEXT);
                }
                if !going.is_empty() {
                    line(ui, Lamp::Amber, true, tf("Switching also turns off {mods} (needing {others}).", &[("mods", &names(&going)), ("others", &names(&others))]), WARN);
                }
                if !needs.is_empty() {
                    line(ui, Lamp::Green, true, tf("What it needs comes on with it: {mods}.", &[("mods", &names(&needs))]), STEEL);
                }
            });
            ui.add_space(space::XS);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if ui.add(ActionButton::primary(&tf("SWITCH TO {name}", &[("name", &ta_ui::i18n::upper(&new))]))).hover_tip(tf("Turn {others} off", &[("others", &names(&others))])).clicked() { choice = Some(true); }
                // (Two conversions may stay on together; mods that cannot be on together may not.)
                if question.conflicts.is_empty() && ui.add(ActionButton::secondary("KEEP BOTH ON")).clicked() { choice = Some(false); }
                if ui.add(ActionButton::secondary("CANCEL")).clicked() { cancel = true; }
            });
        });
        if cancel {
            self.turn_on_prompt = None;
        } else if let Some(switch) = choice {
            self.turn_on_prompt = None;
            if switch {
                let (off, _) = self.mods.switch_to(&mut self.config.mods.enabled, &mut self.config.mods.places, &question.id, &others);
                self.tell_in_place(&question.id, &off, enabled);
            } else {
                self.turn_on_with_needs(&question.id, &needs);
            }
        } else if response.exit {
            self.turn_on_prompt = None;
        }
    }
}

/// Where the screenshots on the whole window keep, as they close, the screenshot of the details'
/// row to give the keys back to.
fn lightbox_back_id() -> Id {
    Id::new("mod_lightbox_back_to")
}

/// A mod folder's label, translated (`ta_vfs` names them in English).
pub(super) fn folder_label(label: &str) -> &str {
    match label {
        "Comes with TA Reborn" => t("Comes with TA Reborn"),
        "Program folder" => t("Program folder"),
        "User folder" => t("User folder"),
        "Extra folder" => t("Extra folder"),
        other => other,
    }
}

/// A mod's mark as hidden, in capitals. (Its own word: a map's HIDDEN agrees with a map where
/// languages mark it, and a mod is not always of a map's gender.)
pub(super) fn hidden_label() -> String {
    ta_ui::i18n::upper(t("Hidden"))
}

/// A hidden mod's way back, on a button in the middle of its `picture`: an open eye and UNHIDE. Whether it was
/// clicked.
fn unhide_button(ui: &mut Ui, card: Id, picture: Rect) -> bool {
    let word = t("UNHIDE");
    let text = widgets::galley(ui, RichText::new(word).font(strong(12.0)));
    let size = vec2(text.size().x + 20.0 + 2.0 * (ta_ui::metal::slab_inset(vec2(f32::INFINITY, 24.0)) + 1.0), 24.0);
    let spot = Rect::from_center_size(picture.center(), size);
    let response = ui.interact(spot, card.with("unhide"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, word));
    glass_button(ui, ui.painter(), &response, text, |painter, at, colour| menu::paint_icon(painter, Icon::Eye(true), at, colour));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Put this mod back in the library"));
    let clicked = response.clicked();
    if clicked { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    clicked
}

/// A small button of glass over a picture, where `response` senses it: its mark (`mark`, at a place in a colour) and
/// its word.
fn glass_button(ui: &Ui, painter: &egui::Painter, response: &egui::Response, text: std::sync::Arc<egui::Galley>, mark: impl FnOnce(&egui::Painter, Pos2, Color32)) {
    widgets::reveal_focus(ui, response);
    if !ui.is_rect_visible(response.rect) { return; }
    let (rect, plain) = (response.rect, ta_ui::metal::Slab::Plain);
    let (hot, down) = (screen::heat(ui, response), response.is_pointer_button_down_on());
    painter.add(ta_ui::metal::slab(ui.ctx(), rect, plain, hot, down));
    let colour = if down { ON_LIVE } else { plain.text(hot) };
    let left = rect.center().x - (text.size().x + 20.0) / 2.0;
    mark(painter, pos2(left + 7.0, rect.center().y), colour);
    painter.galley_with_override_text_color(screen::level_with(&text, left + 20.0, rect.center().y), text, colour);
    widgets::focus_ring(ui, response, rect);
}

/// A button in a picture's lower right corner (the details' PLAY PREVIEW and STOP PREVIEW), as the
/// widget `id`: `glyph` and `label` (translated here); named for screen readers, kept in sight and
/// ringed when the keys come to it. `painter` paints in the picture.
pub(super) fn banner_button(ui: &Ui, painter: &egui::Painter, frame: Rect, id: Id, glyph: Glyph, label: &str) -> egui::Response {
    let label = t(label);
    let text = widgets::galley(ui, RichText::new(label).font(strong(12.5)));
    let size = vec2(text.size().x + 20.0 + 2.0 * (ta_ui::metal::slab_inset(vec2(f32::INFINITY, 28.0)) + 2.0), 28.0);
    let response = ui.interact(Rect::from_min_size(frame.right_bottom() - size - vec2(12.0, 12.0), size), id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    if response.clicked() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button); }
    glass_button(ui, painter, &response, text, |painter, at, colour| widgets::paint_glyph(painter, glyph, at, 0.7, colour));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// How the library lays its mods out `width` wide, its steel as heavy as `weight`: as the rows of a list, each with
/// its picture, or as bays.
pub(super) fn mod_layout(view: View, weight: f32, width: f32) -> library::Layout {
    match view {
        View::Grid => library::layout(width, library::card_least(width, by(weight, 190.0, 230.0)), WELL, card_words(weight)),
        View::List => library::rows(width, by(weight, 76.0, 106.0).round()),
    }
}

/// The room a card has under its picture for its name and its line.
pub(super) fn card_words(weight: f32) -> f32 { by(weight, 46.0, 61.0).round() }

/// A mod in the original game's folder: its name at the left, how many archives under the pointer,
/// ADD AS A MOD at the right. True when that is pressed.
fn game_folder_row(ui: &mut Ui, id: &str, name: &str, archives: usize) -> bool {
    ui.push_id(("game_folder_mod", id), |ui| {
        ui.horizontal(|ui| {
            let room = (ui.available_width() - 190.0).max(80.0);
            ui.allocate_ui_with_layout(vec2(room, 26.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(room);
                ui.add(egui::Label::new(RichText::new(name).font(strong(14.0)).color(TEXT_BRIGHT)).truncate())
                    .on_hover_text(tf("{n} archives in the game's folder", &[("n", &archives)]));
            });
            add_as_mod(ui).clicked()
        }).inner
    }).inner
}

/// The button that makes a mod of what is in the game's folder.
fn add_as_mod(ui: &mut Ui) -> egui::Response {
    ui.add(ActionButton::primary("ADD AS A MOD").height(26.0)).hover_tip(t("Add it to your mods, its files linked from the game's folder (which is left as it is)"))
}

/// [`no_mods_yet`] on a screen of its own.
fn no_mods_on(ui: &mut Ui, screen: &Screen) {
    screen.glass(ui);
    let area = egui::ScrollArea::vertical().id_salt("mods_none_yet").min_scrolled_height(0.0).auto_shrink([false, false]);
    library::words_in(ui, screen, screen.view().with_max_x(screen.path.max.x), area, no_mods_yet);
    screen.steel(ui, |_| {});
}

/// What a player with no mods of their own is told where they would be: how to get some, and how
/// one is made.
fn no_mods_yet(ui: &mut Ui) {
    super::wrapped(ui, t("No mods of your own yet. GET one from ALL, drop a mod's archive on this window, or put a mod folder (with a mod.toml) or a classic .ufo, .hpi, .ccx or .gp3 archive in one of your MOD FOLDERS… and press RESCAN."), STEEL);
    ui.add_space(space::S);
    ui.label(widgets::caption("MOD.TOML EXAMPLE"));
    egui::Frame::new().fill(INSET).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(MANIFEST_EXAMPLE).font(mono(12.0)).color(TEXT)).wrap());
    });
}

/// Where the page keeps whether its problems are unfolded.
fn problems_id() -> Id {
    Id::new("mod_problems_open")
}

/// Whether the page's problems are unfolded (folded when it opens).
fn problems_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(problems_id())).unwrap_or(false)
}

#[cfg(test)]
pub(in crate::pages) mod tests {
    use super::*;
    use crate::app::Page;

    fn collect(shape: &egui::Shape, text: &mut String) {
        match shape {
            egui::Shape::Text(item) => { text.push_str(&item.galley.job.text); text.push('\n'); }
            egui::Shape::Vec(items) => for item in items { collect(item, text); },
            _ => {}
        }
    }

    /// The library shows the player's mods and the catalogue; a card opens its details on a
    /// narrow page; a second total conversion asks first; the load order moves with the keys.
    #[test]
    fn the_library_shows_every_mod_and_the_load_order_moves_with_the_keys() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ta_mod_library_page_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, name) in [("naval", "Naval Additions"), ("tweaks", "Ship Tweaks")] {
            std::fs::create_dir_all(dir.join("mods").join(id)).unwrap();
            std::fs::write(dir.join("mods").join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\n")).unwrap();
        }
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.config.mods.enabled = vec!["naval".into(), "tweaks".into(), "missing-mod".into()];
        app.mods.refresh(&app.config.mods.enabled);
        let narrow = |events: Vec<egui::Event>| egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(700.0, 900.0))), events, ..Default::default() };
        let run = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(narrow(events), |ui| app.mods_page(ui));
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in output.shapes { collect(&shape.shape, &mut text); }
            text
        };
        run(&mut app, Vec::new());
        let text = run(&mut app, Vec::new());
        assert!(text.contains("NAVAL ADDITIONS") && text.contains("SHIP TWEAKS"), "the player's own lead");
        // The catalogue's come after them: choosing one brings it into view.
        let last = app.visible_mods().into_iter().last().filter(|item| !item.installed).expect("one to get");
        assert!(!text.contains(&last.name.to_uppercase()), "{}, at the end", last.name);
        app.mod_library.choose(&last.id);
        run(&mut app, Vec::new());
        assert!(run(&mut app, Vec::new()).contains(&last.name.to_uppercase()), "{}", last.name);
        app.mod_library.choose("naval");
        run(&mut app, Vec::new());
        let text = run(&mut app, Vec::new());
        assert!(text.contains("NAVAL ADDITIONS"));
        // A card opens its details in the library's place.
        let card = ctx.read_response(Id::new(("mod_card", "naval"))).expect("the mod's card is drawn");
        let at = card.rect.center();
        for pressed in [true, false] {
            run(&mut app, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        assert!(app.mod_library.details_open && app.mod_library.selected == "naval");
        let text = run(&mut app, Vec::new());
        assert!(text.contains("WHAT IT CHANGES"));
        // A second total conversion asks first; a mod of the player's own does not.
        app.config.mods.enabled.push("escalation".into());
        app.enable_mod("totalmayhem");
        assert_eq!(app.turn_on_prompt, Some(modlist::TurnOnQuestion { id: "totalmayhem".into(), conversions: vec!["escalation".into()], conflicts: Vec::new() }));
        app.turn_on_prompt = None;
        app.config.mods.enabled.retain(|id| id != "escalation");
        app.config.mods.enabled.retain(|id| id != "tweaks");
        app.enable_mod("tweaks");
        assert!(app.turn_on_prompt.is_none() && app.config.mods.enabled.iter().any(|id| id == "tweaks"));
        // The load order: Alt with the arrow keys moves the mod with the keys; a mod that is not
        // installed stays listed until it is taken out.
        app.mods_tab = ModsTab::LoadOrder;
        app.mods.refresh(&app.config.mods.enabled);
        let text = run(&mut app, Vec::new());
        assert!(text.contains("MISSING-MOD") && text.contains("NOT FOUND"));
        assert_eq!(app.config.mods.enabled, ["naval", "missing-mod", "tweaks"]);
        ctx.memory_mut(|memory| memory.request_focus(Id::new(("load_order_row", "naval"))));
        run(&mut app, Vec::new());
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::ALT };
        run(&mut app, vec![key(egui::Key::ArrowDown)]);
        assert_eq!(app.config.mods.enabled, ["missing-mod", "naval", "tweaks"]);
        run(&mut app, vec![key(egui::Key::End)]);
        assert_eq!(app.config.mods.enabled, ["missing-mod", "tweaks", "naval"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mods made for other engines in the original game's folder are offered at the top of the
    /// page until they are added; ADD AS A MOD installs one, its files linked from there.
    #[test]
    fn the_game_folders_mods_are_offered_until_added() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ta_mod_page_game_folder_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("game");
        ta_vfs::test_archive::write(&game.join("TAESC.gp3"), &[("unitse/armcom.fbi", b"escalation"), ("guie/armcom1.gui", b"escalation")]);
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.game_folder_mods = ta_vfs::mods::game_folder_mods(&game);
        let screen = |events: Vec<egui::Event>| egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 900.0))), events, ..Default::default() };
        let run = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(screen(events), |ui| app.mods_page(ui));
            output.textures_delta.clear();
            texts(&output)
        };
        run(&mut app, Vec::new());
        let shown = run(&mut app, Vec::new());
        assert!(shown.iter().any(|(text, _)| text == "IN YOUR TOTAL ANNIHILATION FOLDER"), "{shown:?}");
        let add = shown.iter().find(|(text, _)| text == "ADD AS A MOD").map(|(_, rect)| rect.center()).expect("its button");
        for pressed in [true, false] {
            run(&mut app, vec![egui::Event::PointerMoved(add), egui::Event::PointerButton { pos: add, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        let actions = std::mem::take(&mut app.actions);
        assert!(matches!(actions.as_slice(), [Action::AddGameFolderMod(id)] if id == "escalation"), "{actions:?}");
        app.apply(Action::AddGameFolderMod("escalation".into()), &eframe::Frame::_new_kittest());
        let deadline = std::time::Instant::now() + crate::PATIENCE;
        while app.installer.stages.get("escalation").is_some_and(Stage::active) && std::time::Instant::now() < deadline {
            app.installer.poll();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(matches!(app.installer.stages.get("escalation"), Some(Stage::Done { .. })), "{:?}", app.installer.stages.get("escalation"));
        app.refresh_mods();
        assert!(app.mods.get("escalation").is_some(), "installed as the catalogue's TA: Escalation");
        assert!(game.join("TAESC.gp3").is_file(), "the game's folder is left as it is");
        run(&mut app, Vec::new());
        assert!(!run(&mut app, Vec::new()).iter().any(|(text, _)| text == "ADD AS A MOD"), "offered no more");
        app.installer.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The text shown and where, from a frame's shapes.
    pub(in crate::pages) fn texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
        fn walk(shape: &egui::Shape, into: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
                egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, into); },
                _ => {}
            }
        }
        let mut found = Vec::new();
        for shape in &output.shapes { walk(&shape.shape, &mut found); }
        found
    }

    /// A right-click on a mod's card opens its menu (its moves, on or off, its report, its files,
    /// HIDE FROM LIBRARY, removal); HIDE takes it out of the library and its counts, kept in the
    /// settings, and nothing else (it stays on, the load order lists it); HIDDEN lists it with its
    /// UNHIDE, which puts it back.
    #[test]
    fn a_mods_menu_hides_it_and_the_hidden_view_puts_it_back() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ta_mod_menu_hide_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, name) in [("naval", "Naval Additions"), ("tweaks", "Ship Tweaks")] {
            std::fs::create_dir_all(dir.join("mods").join(id)).unwrap();
            std::fs::write(dir.join("mods").join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\n")).unwrap();
        }
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.config.mods.enabled = vec!["naval".into()];
        app.mods.refresh(&app.config.mods.enabled);
        app.mod_library.view = View::List;
        let run = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 1000.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.mods_page(ui));
            output.textures_delta.clear();
            texts(&output)
        };
        let click = |app: &mut LauncherApp, at: egui::Pos2, button: egui::PointerButton| {
            run(app, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: Default::default() }]);
            run(app, vec![egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: Default::default() }]);
            run(app, Vec::new());
            run(app, Vec::new())
        };
        let find = |texts: &[(String, Rect)], label: &str| texts.iter().find(|(text, _)| text == label).map(|(_, rect)| *rect);
        let all = mod_library::items(&app.mods).len();
        app.mod_library.choose("naval");
        run(&mut app, Vec::new());
        let shown = run(&mut app, Vec::new());
        assert!(find(&shown, &format!("LIBRARY · {all}")).is_some(), "every mod counted");
        let row = ctx.read_response(Id::new(("mod_card", "naval"))).expect("the mod's row is drawn").rect;
        let shown = click(&mut app, row.center(), egui::PointerButton::Secondary);
        for words in ["NAVAL ADDITIONS", "TURN OFF", "MOVE TO THE TOP", "It is the only mod that is on.", "MOD INFO", "SHOW SOURCE FILES", "HIDE FROM LIBRARY", "REMOVE"] {
            assert!(find(&shown, words).is_some(), "{words} in the menu: {:?}", shown.iter().map(|(t, _)| t).collect::<Vec<_>>());
        }
        assert_eq!(app.mod_library.selected, "naval", "a right-click chooses it");
        let hide = find(&shown, "HIDE FROM LIBRARY").unwrap();
        click(&mut app, hide.center(), egui::PointerButton::Primary);
        let asked: Vec<Action> = std::mem::take(&mut app.actions);
        assert!(matches!(asked.as_slice(), [Action::HideMod(id, true)] if id == "naval"), "{asked:?}");
        app.set_mod_hidden("naval", true);
        assert_eq!(app.config.mods.hidden, ["naval"]);
        assert_eq!(app.config.mods.enabled, ["naval"], "hiding never turns a mod off");
        assert_ne!(app.mod_library.selected, "naval", "another mod is chosen in its place");
        // (The filters' drawer open, where the hidden are.)
        app.mod_library.filters_open = Some(true);
        run(&mut app, Vec::new());
        let shown = run(&mut app, Vec::new());
        assert!(find(&shown, &format!("LIBRARY · {}", all - 1)).is_some(), "the library's count leaves it out");
        assert!(find(&shown, "NAVAL ADDITIONS").is_none(), "its row is gone");
        assert!(find(&shown, "HIDDEN · 1").is_some(), "the filters list the hidden");
        // Kept in the settings (the profile's, as the maps' favourites).
        app.store.flush(&mut app.config).unwrap();
        assert_eq!(ta_config::Config::load_from(&app.store.path).mods.hidden, ["naval"]);
        // The load order still lists it, marked.
        app.mods_tab = ModsTab::LoadOrder;
        let order = run(&mut app, Vec::new());
        assert!(find(&order, "NAVAL ADDITIONS").is_some() && find(&order, "HIDDEN").is_some(), "on, and in the load order");
        app.mods_tab = ModsTab::Library;
        for _ in 0..30 { run(&mut app, Vec::new()); }
        let shown = run(&mut app, Vec::new());
        let switch = find(&shown, "HIDDEN · 1").expect("and still do, back from there");
        let shown = click(&mut app, switch.center(), egui::PointerButton::Primary);
        assert!(app.mod_library.hidden_view && app.mod_library.selected == "naval");
        assert!(find(&shown, "1 of 1 hidden mods").is_some() && find(&shown, "UNHIDE ALL").is_some());
        let row = ctx.read_response(Id::new(("mod_card", "naval"))).expect("its row in the hidden view").rect;
        let unhide = shown.iter().filter(|(text, _)| text == "UNHIDE").map(|(_, rect)| *rect).find(|rect| row.contains(rect.center()))
            .expect("its row's UNHIDE");
        click(&mut app, unhide.center(), egui::PointerButton::Primary);
        let asked: Vec<Action> = std::mem::take(&mut app.actions);
        assert!(matches!(asked.as_slice(), [Action::HideMod(id, false)] if id == "naval"), "{asked:?}");
        app.set_mod_hidden("naval", false);
        assert!(app.config.mods.hidden.is_empty() && !app.mod_library.hidden_view, "the last put back: the library again");
        assert_eq!(app.mod_library.selected, "naval", "at it");
        let shown = run(&mut app, Vec::new());
        assert!(find(&shown, &format!("LIBRARY · {all}")).is_some() && find(&shown, "HIDDEN · 1").is_none());
        // UNHIDE ALL puts every one back.
        app.set_mod_hidden("naval", true);
        app.set_mod_hidden("tweaks", true);
        app.unhide_all_mods();
        assert!(app.config.mods.hidden.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// In the hidden mods' view a card has UNHIDE in the middle of its picture, its mark not under it.
    #[test]
    fn a_hidden_mods_card_has_its_way_back_in_its_marks_place() {
        let (ctx, mut app, dir) = launcher("unhide", &[("naval", "", &[]), ("tweaks", "", &[])]);
        let on_it = |shown: &[(String, Rect)]| -> Vec<String> {
            let card = ctx.read_response(Id::new(("mod_card", "naval"))).expect("its card").rect;
            shown.iter().filter(|(_, at)| card.contains(at.center())).map(|(text, _)| text.clone()).collect()
        };
        let before = on_it(&settle(&ctx, &mut app));
        assert!(before.iter().any(|text| text == "NM") && !before.iter().any(|text| text == "UNHIDE"), "{before:?}");
        app.set_mod_hidden("naval", true);
        app.mod_library.show_hidden(true);
        let hidden = on_it(&settle(&ctx, &mut app));
        assert!(["UNHIDE", "NAVAL MOD"].iter().all(|words| hidden.iter().any(|text| text == words)) && !hidden.iter().any(|text| text == "NM" || text == "HIDDEN"), "{hidden:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A launcher on the Mods page over a folder of its own whose mods folder holds `mods` (id,
    /// manifest lines after its id and name, the pictures it names made as PNGs of their names).
    pub(in crate::pages) fn launcher(name: &str, mods: &[(&str, &str, &[&str])]) -> (egui::Context, LauncherApp, std::path::PathBuf) {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ta_mod_page_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, manifest, pictures) in mods {
            let folder = dir.join("mods").join(id);
            std::fs::create_dir_all(folder.join("media")).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id} mod\"\n{manifest}")).unwrap();
            for picture in *pictures {
                image::RgbImage::from_pixel(640, 360, image::Rgb([30, 60, 90])).save(folder.join("media").join(picture)).unwrap();
            }
        }
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--page", "mods", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.refresh_mods();
        (ctx, app, dir)
    }

    /// A mod of computer players alone is a COMPUTER PLAYER in the library (one that brings units
    /// too, a mod as any other), COMPUTER PLAYERS lists only the mods that bring them, and a search
    /// finds them by their players' names; the details show each player: what it plays like, its
    /// options with the choice a seat starts with, what it does as an ally, whether the game offers
    /// it, and PLAY AGAINST IT for one it does; the load order says what such a mod is.
    #[test]
    fn computer_players_have_a_kind_a_filter_and_details_of_their_own() {
        let player = "[[computer_player]]\nid = \"wave\"\nname = \"Wave Rider\"\ndescription = \"Sends ever larger waves.\"\nmodule = \"ai/wave.wasm\"\nfollows_signals = true\n\n[[computer_player.option]]\nid = \"size\"\nname = \"Wave\"\ndescription = \"How many units a wave holds.\"\nchoices = [\"4\", \"8\", \"16\"]\ndefault = \"8\"\n\n[computer_player.lines]\nready = \"Ready.\"\n";
        let ghost = "[[computer_player]]\nid = \"ghost\"\nname = \"Ghost\"\nmodule = \"ai/ghost.wasm\"\n";
        let (ctx, mut app, dir) = launcher("computers", &[("waves", player, &[]), ("army", player, &[]), ("ghosts", ghost, &[]), ("plain", "", &[])]);
        // (Its folder in capitals: found all the same, as the game finds it.)
        for (path, bytes) in [("waves/AI/Wave.wasm", &b"\0asm"[..]), ("army/ai/wave.wasm", b"\0asm"), ("army/units/tank.fbi", b"[UNITINFO]{}")] {
            let file = dir.join("mods").join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        app.refresh_mods();
        let kind = |app: &LauncherApp, id: &str| mod_library::items(&app.mods).into_iter().find(|item| item.id == id).unwrap().kind(&app.mods);
        assert_eq!([kind(&app, "waves"), kind(&app, "ghosts"), kind(&app, "army"), kind(&app, "plain")],
            [mod_library::Kind::ComputerPlayer, mod_library::Kind::ComputerPlayer, mod_library::Kind::Mod, mod_library::Kind::Mod]);
        let shown = |app: &LauncherApp| { let mut ids: Vec<String> = app.visible_mods().into_iter().map(|item| item.id).filter(|id| ["waves", "ghosts", "army", "plain"].contains(&id.as_str())).collect(); ids.sort(); ids };
        app.mod_library.computers = true;
        assert_eq!(shown(&app), ["army", "ghosts", "waves"], "the mods that bring computer players");
        assert!(app.mod_library.filters_set());
        app.mod_library.computers = false;
        app.mod_library.query = "wave rider".into();
        assert_eq!(shown(&app), ["army", "waves"], "found by their players' names");
        app.mod_library.clear_filters();
        assert!(!app.mod_library.filters_set() && !app.mod_library.computers);
        // (A window tall enough for the whole of the details.)
        let tall = |ctx: &egui::Context, app: &mut LauncherApp| -> Vec<String> {
            use eframe::App as _;
            let mut frame = eframe::Frame::_new_kittest();
            let mut words = Vec::new();
            for _ in 0..4 {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 2600.0))), ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| {
                    app.logic(ui.ctx(), &mut frame);
                    app.ui(ui, &mut frame);
                });
                output.textures_delta.clear();
                words = texts(&output).into_iter().map(|(text, _)| text).collect();
            }
            words
        };
        app.show_mod_details("waves");
        app.mod_library.filters_open = Some(true);
        let words = tall(&ctx, &mut app);
        let has = |words: &[String], text: &str| words.iter().any(|word| word == text);
        assert!(has(&words, "COMPUTER PLAYERS · 3"), "the filters' switch, with how many: {words:?}");
        for text in ["Wave Rider", "Sends ever larger waves.", "WAVE", "4", "8", "16", "FOLLOWS YOUR SIGNALS", "TALKS IN THE CHAT",
            "Offered for every computer's seat once this mod is on.", "PLAY AGAINST IT"] {
            assert!(has(&words, text), "{text}: {words:?}");
        }
        app.show_mod_details("ghosts");
        let words = tall(&ctx, &mut app);
        assert!(has(&words, "Its module is not among the mod's files, so the game does not offer it: MOD INFO says what."), "{words:?}");
        assert!(!has(&words, "PLAY AGAINST IT"), "none to play against: {words:?}");
        // (On, said so; the load order says what it is.)
        app.config.mods.enabled = vec!["waves".into()];
        app.show_mod_details("waves");
        let words = tall(&ctx, &mut app);
        assert!(has(&words, "Offered for every computer's seat."), "{words:?}");
        app.mods_tab = crate::app::ModsTab::LoadOrder;
        let words = tall(&ctx, &mut app);
        assert!(has(&words, "COMPUTER PLAYER"), "{words:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A Supreme Commander import's mod shows its words as this TA Reborn has them (an older
    /// import's manifest said "four factions" whatever it held) and names the factions it holds,
    /// in the game's order.
    #[test]
    fn an_imports_mod_shows_this_versions_words_and_its_factions() {
        use clap::Parser;
        let (id, name) = (crate::supcom_factions::MOD_ID, crate::supcom_factions::MOD_NAME);
        let dir = std::env::temp_dir().join(format!("ta_mod_page_supcom_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.join("mods").join(id);
        std::fs::create_dir_all(folder.join("gamedata")).unwrap();
        // (Made by this converter: one older would be offered as an update, above the library.)
        std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"{}\"\ndescription = \"Supreme Commander: Forged Alliance's four factions, their units and buildings, made from your own copy of the game.\"\n", crate::supcom_factions::VERSION)).unwrap();
        std::fs::write(folder.join("gamedata").join("sidedata_supcom.tdf"), "[SIDE0]\n\t{\n\tname=SERAPHIM;\n\t}\n[SIDE1]\n\t{\n\tname=UEF;\n\t}\n").unwrap();
        let ctx = egui::Context::default();
        let config = dir.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--page", "mods", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.refresh_mods();
        app.show_mod_details(id);
        for _ in 0..3 { whole_frame(&ctx, &mut app, Vec::new()); }
        let (shown, _) = whole_frame(&ctx, &mut app, Vec::new());
        assert!(shown.iter().any(|(text, _)| text == crate::supcom_factions::MOD_DESCRIPTION), "this version's words: {shown:?}");
        assert!(!shown.iter().any(|(text, _)| text.contains("four factions")), "{shown:?}");
        assert!(shown.iter().any(|(text, _)| text == "Its factions: UEF and SERAPHIM"), "in the game's order: {shown:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A catalogue mod whose install failed says so on its card, its lamp red, as long as the
    /// failure stands (its reason is on the details); the next try shows its progress again. An
    /// update that failed leaves the mod its lamp, on or off as it is; the reason's cross puts
    /// either away.
    #[test]
    fn a_failed_install_is_said_on_its_card() {
        let (ctx, mut app, dir) = launcher("failed_card", &[("escalation", "version = \"1.0\"\n", &[])]);
        let item = mod_library::items(&app.mods).into_iter().find(|item| item.id == "totalmayhem").expect("Total Mayhem in the catalogue");
        let (detail, lamps, _) = app.mod_card_words(&item);
        assert!(!lamps.contains(&RED) && detail != "INSTALL FAILED", "{detail}");
        app.installer.stages.insert("totalmayhem".into(), Stage::Failed("Connection interrupted".into()));
        let (detail, lamps, _) = app.mod_card_words(&item);
        assert_eq!(detail, "INSTALL FAILED");
        assert_eq!(lamps, vec![RED]);
        app.installer.stages.insert("totalmayhem".into(), Stage::Connecting);
        let (detail, lamps, _) = app.mod_card_words(&item);
        assert_eq!((detail.as_str(), lamps), ("CONNECTING…", vec![LIVE]));
        app.installer.stages.remove("totalmayhem");
        app.config.mods.enabled = ids(&["escalation"]);
        app.installer.stages.insert("escalation".into(), Stage::Failed("Connection interrupted".into()));
        let item = mod_library::items(&app.mods).into_iter().find(|item| item.id == "escalation").expect("TA: Escalation, installed");
        let (detail, lamps, _) = app.mod_card_words(&item);
        assert_eq!((detail.as_str(), lamps[0]), ("UPDATE FAILED", GREEN));
        app.show_mod_details("escalation");
        let shown = settle(&ctx, &mut app);
        let why = shown.iter().find(|(text, _)| text == "Connection interrupted").map(|(_, rect)| *rect).expect("the reason on the details");
        // (Its cross, at the details' right, level with the reason's first line.)
        let mut gone = false;
        for x in 1..60 {
            for events in click(Pos2::new(why.right() + x as f32 * 6.0, why.top() + 9.0)) { whole_frame(&ctx, &mut app, events); }
            gone = !app.installer.stages.contains_key("escalation");
            if gone { break; }
        }
        assert!(gone, "its cross puts it away");
        assert_ne!(app.mod_card_words(&item).0, "UPDATE FAILED");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What can be done with a catalogue mod stands under its screen: what most came for on the great button, the others
    /// in one row at one height, side by side across the whole of it. One is left out of the row only where it has no
    /// room for it, and is in the picture's menu then as the others are.
    #[test]
    fn a_mods_actions_are_one_row_at_one_height() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let (mut launcher, _, _) = crate::app::driven::Driven::new("mod_actions", &["First"], vec2(1120.0, 720.0));
        for (id, installed, first) in [("escalation", true, "TURN ON"), ("totalmayhem", true, "TURN ON"), ("totalmayhem", false, "GET · "), ("finalfrontier", false, "WEBSITE ↗")] {
            let folder = launcher.root.join("mods").join(id);
            if installed {
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{}\"\n", crate::catalogue::get(id).unwrap().release().version)).unwrap();
            } else {
                let _ = std::fs::remove_dir_all(&folder);
            }
            launcher.app.refresh_mods();
            launcher.app.show_wanted_mod(id);
            let item = Item::of(&launcher.app.mods, id).unwrap();
            let deeds: Vec<String> = launcher.app.mod_deeds(&item).into_iter().map(|deed| deed.label).collect();
            assert!(deeds[0].starts_with(first), "{id}: what most came for first: {deeds:?}");
            for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1600.0, 900.0)] {
                launcher.pixels = size;
                launcher.settle();
                let great = launcher.named(&deeds[0]).unwrap_or_else(|| panic!("{id} {size:?}: {}", deeds[0])).rect;
                // (Under it: the rail has a PLAY of its own, the head an INSTALL FROM FILE.)
                let under = |label: &String| launcher.spoken.iter().find(|control| control.name == *label && control.rect.top() > great.center().y && control.rect.left() > great.left() - 1.0).map(|control| control.rect);
                let row: Vec<(&String, Rect)> = deeds[1..].iter().map_while(|label| Some((label, under(label)?))).collect();
                assert!(!row.is_empty(), "{id} {size:?}: {deeds:?}");
                let (top, tall) = (row[0].1.top(), row[0].1.height());
                assert!(top > great.bottom() && tall < great.height(), "{id} {size:?}: under it, and smaller: {great:?} {row:?}");
                assert!(row.iter().all(|(_, rect)| (rect.top() - top).abs() < 0.5 && (rect.height() - tall).abs() < 0.5), "{id} {size:?}: at one height: {row:?}");
                assert!(row.windows(2).all(|two| (4.0..40.0).contains(&(two[1].1.left() - two[0].1.right()))), "{id} {size:?}: side by side: {row:?}");
                let (from, to) = (row[0].1.left(), row[row.len() - 1].1.right());
                assert!((from - great.left()).abs() < 1.0 && (to - great.right()).abs() < 2.0, "{id} {size:?}: across the whole of it: {great:?} {row:?}");
                let Some(out) = deeds.get(1 + row.len()) else { continue };
                let natural = |label: &str| {
                    let mut wide = 0.0;
                    ctx.run_ui(egui::RawInput::default(), |ui| wide = ActionButton::secondary(label).height(tall).width_in(ui).ceil()).drop_without_applying_deltas();
                    wide
                };
                let gap = crate::library::screen::between(crate::library::screen::weight(&launcher.ctx));
                let wide = row.iter().map(|(label, _)| natural(label) + gap).sum::<f32>() + natural(out);
                assert!(wide > great.width() - 0.5, "{id} {size:?}: {out} had room: {wide} of {}: {row:?}", great.width());
                let menu = launcher.app.mod_menu_entries(id, Some(&item), true, false);
                assert!(deeds[1 + row.len()..].iter().all(|label| menu.entries().any(|entry| entry.label() == label)), "{id} {size:?}: the rest are in its menu: {deeds:?}");
            }
        }
        launcher.done();
    }

    /// One whole frame of the launcher (as eframe runs it) in a window 1280 × 900: what is shown,
    /// and the name screen readers are given of the widget with the keys.
    pub(in crate::pages) fn whole_frame(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>) -> (Vec<(String, Rect)>, Option<String>) {
        frame_of(ctx, app, events, true)
    }

    /// [`whole_frame`], the window in the foreground (`focused`) or in the background.
    fn frame_of(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>, focused: bool) -> (Vec<(String, Rect)>, Option<String>) {
        use eframe::App as _;
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))), events, focused, ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().focused = Some(focused);
        let mut output = ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        });
        output.textures_delta.clear();
        let shown = texts(&output);
        let focused = output.platform_output.accesskit_update.and_then(|tree| {
            let focus = tree.focus;
            tree.nodes.into_iter().find(|(id, _)| *id == focus).and_then(|(_, node)| node.label().or(node.value()).map(str::to_string))
        });
        (shown, focused)
    }

    pub(in crate::pages) fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    pub(in crate::pages) fn click(at: Pos2) -> Vec<Vec<egui::Event>> {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        vec![vec![egui::Event::PointerMoved(at), button(true)], vec![button(false)], Vec::new()]
    }

    /// A mod's screenshots on the whole window are a dialog over the page: the keys go to its
    /// close button as it opens, Tab goes round its own buttons only, the arrows step through the
    /// screenshots (never moving the keys onto the page behind), the page's keys (Ctrl+F, the
    /// pages' Ctrl+number) are not taken under it, and Escape closes it, the keys back on the
    /// screenshot it opened from. A question over it takes Escape first. It closes as the details
    /// show another mod, and when the page is left (coming back does not bring it up again).
    #[test]
    fn the_screenshots_on_the_whole_window_are_a_dialog_over_the_page() {
        let shots: &[&str] = &["one.png", "two.png", "three.png"];
        let (ctx, mut app, dir) = launcher("lightbox", &[("shots", "[media]\nscreenshots = [\"media/one.png\", \"media/two.png\", \"media/three.png\"]\n", shots), ("other", "", &[])]);
        app.show_mod_details("shots");
        let thumb = Id::new(("mod_screenshot", "shots", 1));
        for _ in 0..4 { whole_frame(&ctx, &mut app, Vec::new()); }
        let at = ctx.read_response(thumb).expect("the screenshots' row is drawn").rect.center();
        for events in click(at) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.mod_lightbox.as_ref().map(|lightbox| (lightbox.id.as_str(), lightbox.index)), Some(("shots", 1)));
        assert!(app.dialog_open() && !app.question_open(), "a dialog of the page's");
        let (shown, focused) = whole_frame(&ctx, &mut app, Vec::new());
        assert!(shown.iter().any(|(text, _)| text == "SHOTS MOD · 2 of 3"), "its title");
        assert_eq!(focused.as_deref(), Some("Close"), "the keys on its close button");
        // Tab goes round its own buttons, never onto the page behind.
        // (Round from the last to the first, egui gives the keys on in the frame after.)
        let mut met = Vec::new();
        for _ in 0..4 {
            whole_frame(&ctx, &mut app, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
            met.push(whole_frame(&ctx, &mut app, Vec::new()).1);
        }
        assert_eq!(met, [Some("Previous"), Some("Next"), Some("Close"), Some("Previous")].map(|name| name.map(String::from)), "round its own buttons");
        for _ in 0..3 {
            if whole_frame(&ctx, &mut app, Vec::new()).1.as_deref() == Some("Close") { break; }
            whole_frame(&ctx, &mut app, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        // The arrows step; the keys stay where they are.
        let (_, focused) = whole_frame(&ctx, &mut app, vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
        let (_, after) = whole_frame(&ctx, &mut app, Vec::new());
        assert_eq!(app.mod_lightbox.as_ref().map(|lightbox| lightbox.index), Some(2));
        assert_eq!((focused.as_deref(), after.as_deref()), (Some("Close"), Some("Close")), "the keys not moved by the arrows");
        whole_frame(&ctx, &mut app, vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE)]);
        let down = whole_frame(&ctx, &mut app, Vec::new()).1;
        assert!(matches!(down.as_deref(), Some("Close" | "Next")), "nor by the arrows up and down, but to its own button below: {down:?}");
        // With the keys on Next, ← steps back and they stay on Next: egui's own move to the button
        // on its left is cancelled for ← and → too, which the screenshots take.
        for _ in 0..4 {
            if whole_frame(&ctx, &mut app, Vec::new()).1.as_deref() == Some("Next") { break; }
            whole_frame(&ctx, &mut app, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert_eq!(whole_frame(&ctx, &mut app, Vec::new()).1.as_deref(), Some("Next"));
        let (_, focused) = whole_frame(&ctx, &mut app, vec![key(egui::Key::ArrowLeft, egui::Modifiers::NONE)]);
        let (_, after) = whole_frame(&ctx, &mut app, Vec::new());
        assert_eq!(app.mod_lightbox.as_ref().map(|lightbox| lightbox.index), Some(1), "stepped back");
        assert_eq!((focused.as_deref(), after.as_deref()), (Some("Next"), Some("Next")), "the keys not moved by ←");
        // The page's keys are not taken under it.
        whole_frame(&ctx, &mut app, vec![key(egui::Key::F, egui::Modifiers::COMMAND)]);
        assert!(!ctx.memory(|memory| memory.has_focus(Id::new("mod_library_search"))), "Ctrl+F finds nothing behind it");
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Num1, egui::Modifiers::COMMAND)]);
        assert_eq!(app.page, crate::app::Page::Mods, "Ctrl+1 changes no page under it");
        // A question over it takes Escape first; then it closes, the keys back on its screenshot.
        app.show_shortcuts = true;
        for _ in 0..2 { whole_frame(&ctx, &mut app, Vec::new()); }
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(!app.show_shortcuts && app.mod_lightbox.is_some(), "the question closed, the screenshots still open");
        for _ in 0..2 { whole_frame(&ctx, &mut app, Vec::new()); }
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.mod_lightbox.is_none(), "Escape closes it");
        whole_frame(&ctx, &mut app, Vec::new());
        assert!(ctx.memory(|memory| memory.has_focus(thumb)), "the keys back on the screenshot it opened from");
        // Another mod's details close it.
        for events in click(ctx.read_response(thumb).unwrap().rect.center()) { whole_frame(&ctx, &mut app, events); }
        assert!(app.mod_lightbox.is_some());
        app.show_wanted_mod("other");
        whole_frame(&ctx, &mut app, Vec::new());
        assert!(app.mod_lightbox.is_none(), "another mod shown: closed");
        // Leaving the page closes it; coming back does not bring it up again.
        app.show_mod_details("shots");
        for _ in 0..3 { whole_frame(&ctx, &mut app, Vec::new()); }
        for events in click(ctx.read_response(thumb).unwrap().rect.center()) { whole_frame(&ctx, &mut app, events); }
        assert!(app.mod_lightbox.is_some());
        app.open_page(crate::app::Page::Play);
        whole_frame(&ctx, &mut app, Vec::new());
        app.open_page(crate::app::Page::Mods);
        whole_frame(&ctx, &mut app, Vec::new());
        assert!(app.mod_lightbox.is_none() && !app.dialog_open(), "left with the page");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With motion reduced, a mod's preview waits in its details for PLAY PREVIEW (a button by that
    /// name, the keys' to reach), which becomes STOP PREVIEW as it plays; STOP forgets it, and so
    /// do another mod and leaving the library. Without, it plays of itself, and STOP stops it.
    #[test]
    fn a_preview_plays_and_stops_at_the_players_word() {
        let (ctx, mut app, dir) = launcher("preview", &[("moving", "[media]\npreview = \"media/moving.gif\"\n", &[]), ("other", "", &[])]);
        let gif = dir.join("mods/moving/media/moving.gif");
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif).unwrap());
        encoder.encode_frames((0..4).map(|n| image::Frame::from_parts(image::RgbaImage::from_pixel(64, 36, image::Rgba([n * 60, 0, 0, 255])), 0, 0, image::Delay::from_numer_denom_ms(100, 1)))).unwrap();
        drop(encoder);
        app.config.gameplay.reduced_motion = true;
        app.show_mod_details("moving");
        let button = Id::new(("mod_preview_button", "moving"));
        let find = |shown: &[(String, Rect)], label: &str| shown.iter().any(|(text, _)| text == label);
        let mut shown = Vec::new();
        for _ in 0..200 {
            shown = whole_frame(&ctx, &mut app, Vec::new()).0;
            if find(&shown, "PLAY PREVIEW") { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(find(&shown, "PLAY PREVIEW"), "motion reduced: it waits to be asked");
        // The keys reach it, by its name.
        ctx.memory_mut(|memory| memory.request_focus(button));
        let (_, focused) = whole_frame(&ctx, &mut app, Vec::new());
        assert_eq!(focused.as_deref(), Some("PLAY PREVIEW"));
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert_eq!(app.preview_choice, Some(("moving".to_string(), true)), "asked to play");
        let shown = whole_frame(&ctx, &mut app, Vec::new()).0;
        assert!(find(&shown, "STOP PREVIEW") && !find(&shown, "PLAY PREVIEW"), "it can be stopped as it plays");
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert_eq!(app.preview_choice, None, "stopped: forgotten");
        // Asked again, then another mod chosen, or the library left: forgotten.
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(app.preview_choice.is_some());
        app.show_mod_details("other");
        whole_frame(&ctx, &mut app, Vec::new());
        assert_eq!(app.preview_choice, None, "another mod's details: forgotten");
        app.show_mod_details("moving");
        whole_frame(&ctx, &mut app, Vec::new());
        app.preview_choice = Some(("moving".into(), true));
        app.mods_tab = ModsTab::LoadOrder;
        whole_frame(&ctx, &mut app, Vec::new());
        assert_eq!(app.preview_choice, None, "the library left: forgotten");
        // Motion not reduced: it plays of itself, and STOP PREVIEW stops it.
        app.mods_tab = ModsTab::Library;
        app.config.gameplay.reduced_motion = false;
        let mut shown = Vec::new();
        for _ in 0..200 {
            shown = whole_frame(&ctx, &mut app, Vec::new()).0;
            if find(&shown, "STOP PREVIEW") { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(find(&shown, "STOP PREVIEW"), "it plays of itself");
        let at = ctx.read_response(button).unwrap().rect.center();
        for events in click(at) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.preview_choice, Some(("moving".to_string(), false)), "stopped");
        assert!(find(&whole_frame(&ctx, &mut app, Vec::new()).0, "PLAY PREVIEW"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// While motion is held (the window in the background), no preview plays or is read, on a
    /// card the pointer rests on or in the details, and the details offer no button for it; in
    /// the foreground it plays, the details offering to stop it.
    #[test]
    fn no_preview_plays_or_is_read_while_motion_is_held() {
        let (ctx, mut app, dir) = launcher("held", &[("moving", "[media]
preview = \"media/moving.gif\"
", &[])]);
        let gif = dir.join("mods/moving/media/moving.gif");
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif).unwrap());
        encoder.encode_frames((0..4u8).map(|n| image::Frame::from_parts(image::RgbaImage::from_pixel(64, 36, image::Rgba([n * 60, 0, 0, 255])), 0, 0, image::Delay::from_numer_denom_ms(100, 1)))).unwrap();
        drop(encoder);
        app.mod_library.query = "moving".into();
        app.show_mod_details("moving");
        let buttons = |shown: &[(String, Rect)]| shown.iter().any(|(text, _)| text == "PLAY PREVIEW" || text == "STOP PREVIEW");
        for _ in 0..5 { frame_of(&ctx, &mut app, Vec::new(), false); }
        let card = ctx.read_response(Id::new(("mod_card", "moving"))).expect("its card").rect.center();
        // (The pointer at rest on its card well past the moment a preview would play.)
        let mut shown = Vec::new();
        for frame in 0..60 {
            let events = if frame == 0 { vec![egui::Event::PointerMoved(card)] } else { Vec::new() };
            shown = frame_of(&ctx, &mut app, events, false).0;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(app.mod_media.borrow().previews_held(), 0, "nothing read while motion is held");
        assert!(!buttons(&shown), "no button for it either");
        let mut playing = false;
        for _ in 0..300 {
            shown = frame_of(&ctx, &mut app, Vec::new(), true).0;
            playing = app.mod_media.borrow().previews_held() > 0 && buttons(&shown);
            if playing { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(playing && shown.iter().any(|(text, _)| text == "STOP PREVIEW"), "in the foreground it plays, to be stopped");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A load order that does not resolve offers what puts it right: to turn off either of two
    /// mods that cannot be on together, the mod that needs a newer TA Reborn, and the one that
    /// needs a mod installed nowhere (said to be not installed, nothing offered to turn on); that
    /// mod named as the catalogue names it, its card offered, or, unknown to the catalogue, a
    /// file to install it from.
    #[test]
    fn a_load_order_that_does_not_resolve_offers_to_turn_mods_off() {
        let (ctx, mut app, dir) = launcher("order_fixes", &[("clash-a", "conflicts = [\"clash-b\"]\n", &[]), ("clash-b", "", &[]),
            ("future", "requires_reborn = \"99.0\"\n", &[]), ("lonely", "depends = [\"ghost-mod\"]\n", &[]),
            ("addon", "depends = [\"escalation\"]\n", &[])]);
        app.mods_tab = ModsTab::LoadOrder;
        let shown_with = |app: &mut LauncherApp, enabled: &[&str]| {
            app.config.mods.enabled = enabled.iter().map(|id| id.to_string()).collect();
            whole_frame(&ctx, app, Vec::new());
            whole_frame(&ctx, app, Vec::new()).0
        };
        let has = |shown: &[(String, Rect)], label: &str| shown.iter().any(|(text, _)| text == label);
        let shown = shown_with(&mut app, &["clash-b", "clash-a"]);
        assert!(has(&shown, "TURN OFF CLASH-A MOD") && has(&shown, "TURN OFF CLASH-B MOD"), "either of the two");
        let shown = shown_with(&mut app, &["future"]);
        assert!(has(&shown, "TURN OFF FUTURE MOD"), "the one that needs a newer TA Reborn");
        let shown = shown_with(&mut app, &["lonely"]);
        assert!(shown.iter().any(|(text, _)| text.contains("needs ghost-mod, which is not installed")), "{shown:?}");
        assert!(has(&shown, "TURN OFF LONELY MOD") && !shown.iter().any(|(text, _)| text.starts_with("ENABLE")), "nothing to turn on");
        let problem = shown.iter().find(|(text, _)| text.contains("needs ghost-mod")).unwrap().1;
        assert!(shown.iter().any(|(text, rect)| text == "INSTALL FROM FILE…" && rect.min.y > problem.min.y), "with its fixes: {shown:?}");
        let addon = shown_with(&mut app, &["addon"]);
        assert!(addon.iter().any(|(text, _)| text.contains("needs TA: Escalation, which is not installed")), "{addon:?}");
        assert!(has(&addon, "SHOW TA: ESCALATION") && has(&addon, "TURN OFF ADDON MOD"), "{addon:?}");
        shown_with(&mut app, &["lonely"]);
        let at = shown.iter().find(|(text, _)| text == "TURN OFF LONELY MOD").unwrap().1.center();
        for events in click(at) { whole_frame(&ctx, &mut app, events); }
        assert!(app.config.mods.enabled.is_empty(), "turned off");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The words shown, as a list, and where the first of `label` is.
    pub(in crate::pages) fn at(shown: &[(String, Rect)], label: &str) -> Option<Pos2> {
        shown.iter().find(|(text, _)| text == label).map(|(_, rect)| rect.center())
    }

    /// A few whole frames, the last one's words.
    pub(in crate::pages) fn settle(ctx: &egui::Context, app: &mut LauncherApp) -> Vec<(String, Rect)> {
        for _ in 0..3 { whole_frame(ctx, app, Vec::new()); }
        whole_frame(ctx, app, Vec::new()).0
    }

    pub(in crate::pages) fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    /// A mod to be shown is chosen in the library and brought into view: a search or a filter that
    /// would leave it out cleared, the grid scrolled to its card.
    #[test]
    fn a_mod_shown_is_chosen_and_brought_into_view() {
        let names: Vec<String> = (0..30).map(|i| format!("filler{i:02}")).collect();
        let mut mods: Vec<(&str, &str, &[&str])> = names.iter().map(|id| (id.as_str(), "", &[][..])).collect();
        mods.push(("zulu", "", &[]));
        let (ctx, mut app, dir) = launcher("reveal", &mods);
        let card = |ctx: &egui::Context| ctx.read_response(Id::new(("mod_card", "zulu"))).map(|response| response.rect);
        settle(&ctx, &mut app);
        assert!(card(&ctx).is_none_or(|rect| rect.min.y >= 900.0), "out of view at first: {:?}", card(&ctx));
        app.mod_library.query = "filler".into();
        app.mod_library.filter = Filter::Enabled;
        settle(&ctx, &mut app);
        app.show_mod_details("zulu");
        assert_eq!(app.mod_library.selected, "zulu");
        assert!(app.mod_library.query.is_empty() && app.mod_library.filter == Filter::All, "what left it out cleared");
        settle(&ctx, &mut app);
        let rect = card(&ctx).expect("its card drawn");
        assert!(rect.min.y >= 0.0 && rect.max.y <= 900.0, "in view: {rect:?}");
        // (A search it passes stays.)
        app.mod_library.query = "zulu".into();
        app.show_mod_details("zulu");
        assert_eq!(app.mod_library.query, "zulu");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The install asked for as `key` ends as the mod `id`: told by the next frame.
    pub(in crate::pages) fn ends(app: &mut LauncherApp, key: &str, id: &str) {
        app.installer.stages.insert(key.into(), Stage::Done { units: 3, maps: 1, id: id.into() });
        app.installer.finished.push(key.into());
    }

    /// A mod that comes in while the library is on show leaves it as the player has it: the mod
    /// they read about, their search and filter; the notice has what comes next. While it is not on
    /// show, that mod is the one chosen as it opens, where the search and the filter list it.
    #[test]
    fn an_install_that_ends_leaves_the_library_as_it_is() {
        let names: Vec<String> = (0..12).map(|i| format!("filler{i:02}")).collect();
        let mut mods: Vec<(&str, &str, &[&str])> = names.iter().map(|id| (id.as_str(), "", &[][..])).collect();
        mods.push(("zulu", "", &[]));
        let (ctx, mut app, dir) = launcher("ends", &mods);
        app.config.mods.enabled = names.clone();
        app.installer.packages.insert("zulu".into(), "zulu.zip".into());
        app.mod_library.query = "filler".into();
        app.mod_library.filter = Filter::Enabled;
        app.mod_library.choose("filler03");
        settle(&ctx, &mut app);
        ends(&mut app, "zulu", "zulu");
        settle(&ctx, &mut app);
        assert_eq!(app.mod_library.selected, "filler03", "the one being read stays");
        assert!(app.mod_library.query == "filler" && app.mod_library.filter == Filter::Enabled, "the search and the filter stay");
        assert_eq!(app.last_notice_words(), Some(("zulu mod is installed: 3 units and 1 map. Turn it on to play with it.".into(), Some("TURN ON"))));
        // (On already: nothing to turn on, but it is not the one on show.)
        app.config.mods.enabled.push("zulu".into());
        ends(&mut app, "zulu", "zulu");
        settle(&ctx, &mut app);
        assert_eq!((app.mod_library.selected.as_str(), app.mod_library.query.as_str()), ("filler03", "filler"));
        assert_eq!(app.last_notice_words(), Some(("zulu mod is installed and on: 3 units and 1 map".into(), Some("SHOW"))));
        // Another page shown: chosen for when the library opens, never at the price of the search.
        app.page = Page::Play;
        ends(&mut app, "zulu", "zulu");
        settle(&ctx, &mut app);
        assert_eq!((app.mod_library.selected.as_str(), app.mod_library.query.as_str()), ("filler03", "filler"));
        app.mod_library.clear_filters();
        ends(&mut app, "zulu", "zulu");
        settle(&ctx, &mut app);
        app.page = Page::Mods;
        settle(&ctx, &mut app);
        assert_eq!(app.mod_library.selected, "zulu", "the one that came in, as the library opens");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An install that fails is said in a notice wherever its own card or row, which says why, is
    /// not what the player has before them.
    #[test]
    fn a_failure_out_of_sight_is_said() {
        let (ctx, mut app, dir) = launcher("out_of_sight", &[("other", "", &[]), ("extras", "depends = [\"totalmayhem\"]\n", &[])]);
        // (Told of the failure called `why`, by its last notice?)
        let told = |app: &mut LauncherApp, why: &str| {
            settle(&ctx, app);
            app.installer.stages.insert("totalmayhem".into(), Stage::Failed(why.into()));
            app.installer.failed.push("totalmayhem".into());
            settle(&ctx, app);
            app.last_notice_words().is_some_and(|(text, _)| text == format!("Could not install Total Mayhem: {why}"))
        };
        app.show_mod_details("totalmayhem");
        assert!(!told(&mut app, "the first"), "its details say so");
        app.show_mod_details("other");
        assert!(told(&mut app, "the second"), "another mod's details are shown");
        app.show_mod_details("totalmayhem");
        app.mods_tab = ModsTab::LoadOrder;
        assert!(told(&mut app, "the third"), "the load order, which has no need of it");
        app.config.mods.enabled = ids(&["extras"]);
        app.mods.refresh(&app.config.mods.enabled);
        assert!(!told(&mut app, "the fourth"), "over the order that needs it, where it was asked for");
        app.page = Page::Play;
        assert!(told(&mut app, "the fifth"), "another page");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A third of a second of the whole launcher in a window too short for the Mods page (940×400, as with
    /// large lettering): the page scrolls as well as its grid, the grid running on below the window's edge.
    fn short_frames(ctx: &egui::Context, app: &mut LauncherApp) {
        use eframe::App as _;
        let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..20 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940.0, 400.0))), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
        }
    }

    /// Whether all of a card shows: its rectangle as the grid and the page clip it.
    fn wholly_shown(card: &egui::Response) -> bool {
        card.interact_rect.height() >= card.rect.height() - 0.5
    }

    /// In a window too short for the page, a mod brought into view at the grid's foot comes
    /// wholly into the window, the page following the grid (it was left half under the edge).
    #[test]
    fn a_mod_brought_into_view_in_a_short_window_is_wholly_in_it() {
        let names: Vec<String> = (0..30).map(|i| format!("filler{i:02}")).collect();
        let mut mods: Vec<(&str, &str, &[&str])> = names.iter().map(|id| (id.as_str(), "", &[][..])).collect();
        mods.push(("zulu", "", &[]));
        let (ctx, mut app, dir) = launcher("reveal_short", &mods);
        short_frames(&ctx, &mut app);
        app.show_mod_details("zulu");
        short_frames(&ctx, &mut app);
        let card = ctx.read_response(Id::new(("mod_card", "zulu"))).expect("its card drawn");
        assert!(wholly_shown(&card), "wholly in view: {:?} of {:?}", card.interact_rect, card.rect);
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// In a window too short for the page, the keys moving onto a card cut by the window's edge
    /// bring the page along to it, as they bring its grid.
    #[test]
    fn the_card_the_keys_move_to_comes_wholly_into_a_short_window() {
        let names: Vec<String> = (0..30).map(|i| format!("filler{i:02}")).collect();
        let mods: Vec<(&str, &str, &[&str])> = names.iter().map(|id| (id.as_str(), "", &[][..])).collect();
        let (ctx, mut app, dir) = launcher("keys_short", &mods);
        short_frames(&ctx, &mut app);
        let card = |id: &str| ctx.read_response(Id::new(("mod_card", id)));
        // (The catalogue's mods come first in the library, then these.)
        let shown: Vec<String> = app.visible_mods().into_iter().map(|item| item.id).collect();
        let cut = shown.iter().find(|id| card(id).is_some_and(|card| card.interact_rect.height() > 1.0 && !wholly_shown(&card)))
            .expect("a card cut by the window's edge").clone();
        // (The keys put on it, as the arrows would move them there.)
        ctx.memory_mut(|memory| memory.request_focus(Id::new(("mod_card", cut.as_str()))));
        // (The grid glides there over a moment.)
        for _ in 0..6 { short_frames(&ctx, &mut app); }
        let card = card(&cut).expect("its card drawn");
        assert!(ctx.memory(|memory| memory.has_focus(card.id)), "the keys on {cut}");
        assert!(wholly_shown(&card), "{cut} wholly in view: {:?} of {:?}", card.interact_rect, card.rect);
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The problems unfolded over the library in a window too short for the page (as Supreme
    /// Commander's offer does with a large interface): the grid keeps room for a whole card, the
    /// page running on below the window for it, and a mod brought into view shows whole.
    #[test]
    fn the_grid_keeps_room_for_a_whole_card_where_the_page_scrolls() {
        let names: Vec<String> = (0..12).map(|at| format!("filler{at:02}")).collect();
        let broken: Vec<String> = (0..4).map(|at| format!("broken{at}")).collect();
        let mut mods: Vec<(&str, &str, &[&str])> = names.iter().map(|id| (id.as_str(), "", &[][..])).collect();
        // (Their problems unfolded take the most room they may: TOML's errors run to a few lines.)
        mods.extend(broken.iter().map(|id| (id.as_str(), "version = [", &[][..])));
        let (ctx, mut app, dir) = launcher("roomy", &mods);
        assert_eq!(app.mods.problems.len(), broken.len(), "the broken mods are problems");
        short_frames(&ctx, &mut app);
        ctx.data_mut(|data| data.insert_temp(problems_id(), true));
        short_frames(&ctx, &mut app);
        app.show_mod_details("filler07");
        short_frames(&ctx, &mut app);
        let card = ctx.read_response(Id::new(("mod_card", "filler07"))).expect("the card drawn");
        assert!(wholly_shown(&card), "wholly in view: {:?} of {:?}", card.interact_rect, card.rect);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Where the Supreme Commander imports an older TA Reborn made offer their UPDATE ALL over the
    /// library, the toolbar's (the catalogue's updates) gives way: one UPDATE ALL at a time.
    #[test]
    fn one_update_all_shows_at_a_time() {
        let (ctx, mut app, dir) = launcher("update_all", &[("totalmayhem", "version = \"1.0\"\n", &[])]);
        // (Started as offline: nothing is asked of the network here; then taken to be online.)
        app.media.start(dir.join("cache"), true);
        app.offline = false;
        app.media.reachable = Some(true);
        let page = |app: &mut LauncherApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))), ..Default::default() };
            let mut shown = Vec::new();
            for _ in 0..4 {
                let mut output = ctx.run_ui(input.clone(), |ui| app.mods_page(ui));
                output.textures_delta.clear();
                shown = texts(&output);
            }
            shown
        };
        // (The buttons, each once: a button's words are drawn twice, embossed.)
        let update_all = |shown: &[(String, Rect)]| {
            let mut buttons: Vec<Pos2> = Vec::new();
            for (_, rect) in shown.iter().filter(|(text, _)| text.starts_with("UPDATE ALL")) {
                if !buttons.iter().any(|at| at.distance(rect.center()) < 4.0) { buttons.push(rect.center()); }
            }
            buttons.len()
        };
        assert_eq!(update_all(&page(&mut app)), 1, "the catalogue's");
        let (id, name) = (crate::supcom_factions::MOD_ID, crate::supcom_factions::MOD_NAME);
        let folder = dir.join("mods").join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"0\"\n")).unwrap();
        app.refresh_mods();
        let shown = page(&mut app);
        assert!(shown.iter().any(|(text, _)| text.starts_with("Made by an older TA Reborn")), "the imports' line: {shown:?}");
        assert_eq!(update_all(&shown), 1, "its UPDATE ALL alone: {shown:?}");
        // Its line put away: the catalogue's UPDATE ALL is the one again.
        let store = app.store.dir();
        app.supcom.offer.put_away_update(&store).unwrap();
        let shown = page(&mut app);
        assert!(!shown.iter().any(|(text, _)| text.starts_with("Made by an older TA Reborn")), "the line put away: {shown:?}");
        assert_eq!(update_all(&shown), 1, "the catalogue's again: {shown:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A catalogue mod updated by hand while the launcher waits behind (the release copied over
    /// in a file manager) is seen as the window comes back to the front: no update offered over it.
    #[test]
    fn an_update_made_by_hand_is_seen_as_the_window_comes_back() {
        let entry = crate::catalogue::get("totalmayhem").unwrap();
        let tested = entry.file.unwrap().version;
        let (ctx, mut app, dir) = launcher("by_hand", &[("totalmayhem", "version = \"1.0\"\n", &[])]);
        let offered = |app: &LauncherApp| mod_library::update(entry, app.mods.updatable_version("totalmayhem"));
        // (The page alone, the window in front or behind: nothing else of the launcher's looks
        // through the mods meanwhile.)
        let page = |app: &mut LauncherApp, focused: bool| {
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))), focused, ..Default::default() };
            input.viewports.entry(input.viewport_id).or_default().focused = Some(focused);
            ctx.run_ui(input, |ui| app.mods_page(ui)).textures_delta.clear();
        };
        page(&mut app, true);
        assert_eq!(offered(&app), Some(tested), "an older copy is offered its update");
        page(&mut app, false);
        std::fs::write(dir.join("mods/totalmayhem/mod.toml"), format!("id = \"totalmayhem\"\nname = \"Total Mayhem\"\nversion = \"{tested}\"\n")).unwrap();
        page(&mut app, false);
        assert_eq!(offered(&app), Some(tested), "not looked for while the window is behind");
        page(&mut app, true);
        assert_eq!(offered(&app), None, "seen as the window comes back");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Turning a mod off takes the mods on that need it with it, and says so; turning one on brings
    /// what it needs, each back in its place. SWITCH TO a second conversion takes the add-ons of the
    /// one it turns off too: the load order stays whole, and no fix leads back to the question. A
    /// mod it cannot be on with asks first (no KEEP BOTH ON); one that needs a newer TA Reborn, or a
    /// mod installed nowhere, stays off and says why, its switch held.
    #[test]
    fn turning_mods_on_and_off_keeps_the_load_order_whole() {
        let (ctx, mut app, dir) = launcher("on_off", &[("escalation", "", &[]), ("escaddon", "depends = [\"escalation\"]\n", &[]), ("totalmayhem", "", &[]),
            ("rival", "conflicts = [\"escaddon\"]\n", &[]), ("future", "requires_reborn = \"99.0\"\n", &[]), ("maps", "", &[]), ("lonely", "depends = [\"ghost-mod\"]\n", &[])]);
        app.config.mods.enabled = ids(&["maps", "escalation", "escaddon"]);
        app.disable_mod("escalation");
        assert_eq!(app.config.mods.enabled, ["maps"], "its add-on went off with it");
        assert!(app.last_notice_words().is_some_and(|(text, _)| text == "escalation mod is off, with what needs it: escaddon mod."), "{:?}", app.last_notice_words());
        app.enable_mod("escaddon");
        assert_eq!(app.config.mods.enabled, ["maps", "escalation", "escaddon"], "what it needs comes on with it, each in its place");
        assert!(app.last_notice_words().is_some_and(|(text, _)| text == "escaddon mod is on, and with it escalation mod, which it needs."), "{:?}", app.last_notice_words());
        app.mods.refresh(&app.config.mods.enabled);
        assert!(matches!(app.mods.resolution, Resolution::Ok(_)));
        // A second conversion asks; SWITCH TO turns the first off with its add-on.
        app.enable_mod("totalmayhem");
        assert_eq!(app.turn_on_prompt, Some(modlist::TurnOnQuestion { id: "totalmayhem".into(), conversions: ids(&["escalation"]), conflicts: Vec::new() }));
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "Switching also turns off escaddon mod (needing escalation mod).").is_some(), "said before it is done: {shown:?}");
        let switch = at(&shown, "SWITCH TO TOTALMAYHEM MOD").expect("its switch");
        for events in click(switch) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["maps", "totalmayhem"]);
        app.mods.refresh(&app.config.mods.enabled);
        assert!(matches!(app.mods.resolution, Resolution::Ok(_)), "no add-on left without what it needs: {:?}", app.mods.resolution);
        // A mod it cannot be on with: asked, and no keeping both.
        app.config.mods.enabled = ids(&["escalation", "escaddon"]);
        app.enable_mod("rival");
        assert_eq!(app.turn_on_prompt.as_ref().map(|q| q.conflicts.clone()), Some(ids(&["escaddon"])));
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "KEEP BOTH ON").is_none() && at(&shown, "SWITCH TO RIVAL MOD").is_some(), "{shown:?}");
        for events in click(at(&shown, "CANCEL").unwrap()) { whole_frame(&ctx, &mut app, events); }
        assert!(app.turn_on_prompt.is_none() && app.config.mods.enabled == ["escalation", "escaddon"], "cancelled: as it was");
        // A newer TA Reborn wanted, or a mod installed nowhere: it stays off, and says why.
        app.enable_mod("future");
        assert!(!app.config.mods.enabled.iter().any(|id| id == "future"));
        assert!(app.last_notice_words().is_some_and(|(text, _)| text.contains("needs TA Reborn 99.0 or later")), "{:?}", app.last_notice_words());
        assert!(app.switch_blocked("future").is_some() && app.switch_blocked("maps").is_none());
        app.enable_mod("lonely");
        assert!(!app.config.mods.enabled.iter().any(|id| id == "lonely"));
        assert!(app.last_notice_words().is_some_and(|(text, _)| text == "lonely mod needs ghost-mod, which is not installed: install it, then turn lonely mod on."), "{:?}", app.last_notice_words());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// REMOVE EXTRA FOLDER asks first, naming the mods there that are on (and those needing them),
    /// which go off as it is removed: none is left on and not found, blamed on another. A mod's
    /// download left in a mods folder is said, with its INSTALL.
    #[test]
    fn removing_the_extra_folder_asks_and_turns_its_mods_off() {
        let (ctx, mut app, dir) = launcher("extra", &[("broken", "depends = 5\n", &[]), ("addon", "depends = [\"extramod\"]\n", &[])]);
        let extra = dir.join("extra");
        std::fs::create_dir_all(extra.join("extramod")).unwrap();
        std::fs::write(extra.join("extramod/mod.toml"), "id = \"extramod\"\nname = \"Extra Mod\"\n").unwrap();
        std::fs::write(extra.join("Downloaded.zip"), ta_vfs::test_archive::zip(&[("units/a.fbi", b"{}")])).unwrap();
        app.config.mods.extra_dir = Some(extra.clone());
        app.refresh_mods();
        app.config.mods.enabled = ids(&["extramod", "addon"]);
        assert_eq!(app.mods.packages.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>(), [extra.join("Downloaded.zip")]);
        assert!(app.mods.problems.iter().any(|problem| problem.starts_with("Downloaded.zip is a mod's download")), "{:?}", app.mods.problems);
        app.show_mod_folders = true;
        let shown = settle(&ctx, &mut app);
        assert!(["Downloaded.zip", "a mod's download, not a mod", "INSTALL", "1 mod"].iter().all(|words| at(&shown, words).is_some()), "its INSTALL: {shown:?}");
        app.apply(Action::ClearExtraModsDir, &eframe::Frame::_new_kittest());
        assert!(app.confirm_clear_extra && app.config.mods.extra_dir.is_some(), "asked first");
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "Its mods that are on go off: Extra Mod.").is_some() && at(&shown, "What needs them goes off too: addon mod.").is_some(), "{shown:?}");
        let remove = shown.iter().rfind(|(text, _)| text == "REMOVE").map(|(_, rect)| rect.center()).expect("its REMOVE");
        // (A red button takes no click in its first half second.)
        for _ in 0..36 { whole_frame(&ctx, &mut app, Vec::new()); }
        for events in click(remove) { whole_frame(&ctx, &mut app, events); }
        assert!(app.config.mods.extra_dir.is_none() && app.config.mods.enabled.is_empty(), "{:?}", app.config.mods.enabled);
        app.mods.refresh(&app.config.mods.enabled);
        assert!(matches!(app.mods.resolution, Resolution::Ok(_)), "nothing on and not found, blamed on the broken manifest: {:?}", app.mods.resolution);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod that comes in where its card is not to be seen (behind another page, the window
    /// minimised, the library scrolled elsewhere) glows as the card first is, for its moment.
    #[test]
    fn a_mod_that_came_in_glows_as_its_card_is_first_seen() {
        let (ctx, mut app, dir) = launcher("glows", &[("tanks", "", &[])]);
        app.mod_library.filter = Filter::Installed;
        app.page = Page::Play;
        app.installer.packages.insert("tanks".into(), "tanks.zip".into());
        ends(&mut app, "tanks", "tanks");
        for _ in 0..300 { whole_frame(&ctx, &mut app, Vec::new()); }
        assert_eq!(app.celebrate, Some(("tanks".into(), None)), "five seconds on the Play page: still to come");
        app.page = Page::Mods;
        settle(&ctx, &mut app);
        let now = ctx.input(|i| i.time);
        assert!(matches!(&app.celebrate, Some((id, Some(seen))) if id == "tanks" && now - seen < 0.2), "{:?}", app.celebrate);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod's download that lies in the mods folder is done with once it is installed from there: no
    /// problem of the folder's any more, nor offered to be installed again.
    #[test]
    fn a_download_installed_from_where_it_lies_is_offered_no_more() {
        let (ctx, mut app, dir) = launcher("lies", &[("tanks", "", &[])]);
        let download = dir.join("mods").join("Tanks.zip");
        std::fs::write(&download, b"tanks").unwrap();
        app.refresh_mods();
        assert_eq!((app.mods.packages.len(), app.mods.problems.len()), (1, 1), "a download, not a mod");
        app.installer.from.insert("tanks".into(), download.clone());
        ends(&mut app, "tanks", "tanks");
        settle(&ctx, &mut app);
        assert_eq!((app.mods.packages.len(), app.mods.problems.len()), (0, 0));
        assert_eq!(app.config.mods.downloads.len(), 1);
        // (Installed from anywhere else, there is nothing to note.)
        app.installer.from.insert("tanks".into(), dir.join("Downloads").join("Tanks.zip"));
        ends(&mut app, "tanks", "tanks");
        settle(&ctx, &mut app);
        assert_eq!(app.config.mods.downloads.len(), 1);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// How many buttons say `label` (their words are painted several times over, as if cut in metal).
    fn buttons(shown: &[(String, Rect)], label: &str) -> usize {
        let mut found: Vec<Pos2> = Vec::new();
        for (_, rect) in shown.iter().filter(|(text, _)| text == label) {
            if !found.iter().any(|at| at.distance(rect.center()) < 8.0) { found.push(rect.center()); }
        }
        found.len()
    }

    /// The extra folder away (its drive unplugged), MOD FOLDERS says that it cannot be reached, with
    /// no OPEN, which would make an empty one there; its mods that are on are one fault of the load
    /// order, that says so too; and REMOVE EXTRA FOLDER turns them off (they are found nowhere, and
    /// it named none): what is left is an order the game can use.
    #[test]
    fn an_extra_folder_away_is_said_and_goes_with_its_mods() {
        let (ctx, mut app, dir) = launcher("extra_away", &[("naval", "", &[]), ("addon", "depends = [\"extramod\"]\n", &[])]);
        let extra = dir.join("extra");
        for (id, name) in [("extramod", "Extra Mod"), ("othermod", "Other Mod")] {
            std::fs::create_dir_all(extra.join(id)).unwrap();
            std::fs::write(extra.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\n")).unwrap();
        }
        app.config.mods.extra_dir = Some(extra.clone());
        app.refresh_mods();
        app.config.mods.enabled = ids(&["extramod", "naval", "othermod", "addon"]);
        app.show_mod_folders = true;
        let shown = settle(&ctx, &mut app);
        let before = buttons(&shown, "OPEN");
        assert!(at(&shown, "CANNOT BE REACHED").is_none());
        // (A row a folder: how many mods it holds beside its name, its path under that on one line.)
        let row = |words: &str| shown.iter().find(|(text, _)| text.as_str() == words).map(|(_, rect)| *rect).unwrap_or_else(|| panic!("{words}: {shown:?}"));
        let (name, held) = (row("EXTRA FOLDER"), row("2 mods"));
        let path = shown.iter().filter(|(text, _)| text.ends_with("extra")).map(|(_, rect)| *rect).find(|path| path.top() > name.top()).unwrap_or_else(|| panic!("its path: {shown:?}"));
        assert!(held.left() > name.right() && held.center().y < path.top(), "{name:?} {held:?} {path:?}");
        assert!(path.height() < 1.5 * held.height(), "one line: {path:?}");
        // (Its names are known from when it was there. Windows moves no folder while a file in it is being read, as these
        // mods may still be.)
        let since = std::time::Instant::now();
        while let Err(error) = std::fs::rename(&extra, dir.join("unplugged")) {
            assert!(since.elapsed() < crate::PATIENCE, "{error}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        app.refresh_mods();
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "CANNOT BE REACHED").is_some(), "{shown:?}");
        assert_eq!(buttons(&shown, "OPEN"), before - 1, "none for it");
        app.show_mod_folders = false;
        app.mods_tab = ModsTab::LoadOrder;
        let shown = settle(&ctx, &mut app);
        let fault = shown.iter().find(|(text, _)| text.starts_with("2 mods that are on are not there: Extra Mod and Other Mod. Your extra folder, ")).map(|(text, _)| text.clone());
        assert!(fault.is_some_and(|text| text.contains("cannot be reached")), "{shown:?}");
        app.apply(Action::ClearExtraModsDir, &eframe::Frame::_new_kittest());
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "Its mods that are on go off: Extra Mod and Other Mod.").is_some() && at(&shown, "What needs them goes off too: addon mod.").is_some(), "{shown:?}");
        let remove = shown.iter().rfind(|(text, _)| text == "REMOVE").map(|(_, rect)| rect.center()).expect("its REMOVE");
        // (A red button takes no click in its first half second.)
        for _ in 0..36 { whole_frame(&ctx, &mut app, Vec::new()); }
        for events in click(remove) { whole_frame(&ctx, &mut app, events); }
        assert!(app.config.mods.extra_dir.is_none());
        assert_eq!(app.config.mods.enabled, ["naval"]);
        app.mods.refresh(&app.config.mods.enabled);
        assert!(matches!(app.mods.resolution, Resolution::Ok(_)), "{:?}", app.mods.resolution);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With no mods of their own, only what comes with TA Reborn, a player is told under INSTALLED
    /// how to get some; with one of their own, no longer.
    #[test]
    fn a_player_with_no_mods_of_their_own_is_told_how_to_get_some() {
        let (ctx, mut app, dir) = launcher("none_yet", &[]);
        let bundled = dir.join("bundled");
        std::fs::create_dir_all(bundled.join("rival")).unwrap();
        std::fs::write(bundled.join("rival/mod.toml"), "id = \"rival\"\nname = \"Rival\"\n").unwrap();
        let folder = |label, path: std::path::PathBuf| modlist::ModFolder { label, path, exists: true };
        let folders = vec![folder(ta_vfs::mods::USER_FOLDER_LABEL, dir.join("mods")), folder(modlist::BUNDLED_FOLDER_LABEL, bundled)];
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        app.mods = modlist::ModList::scan_for(folders.clone(), &app.config.mods);
        app.mod_library.filter = Filter::Installed;
        let told = |shown: &[(String, Rect)]| shown.iter().find(|(text, _)| text.starts_with("No mods of your own yet.")).map(|(_, rect)| *rect);
        let shown = settle(&ctx, &mut app);
        let card = ctx.read_response(Id::new(("mod_card", "rival"))).expect("the game's own").rect;
        assert!(told(&shown).is_some_and(|rect| rect.top() > card.bottom()), "under it: {shown:?}");
        app.mod_library.filter = Filter::All;
        assert!(told(&settle(&ctx, &mut app)).is_none(), "ALL has them to GET");
        std::fs::create_dir_all(dir.join("mods/naval")).unwrap();
        std::fs::write(dir.join("mods/naval/mod.toml"), "id = \"naval\"\nname = \"Naval\"\n").unwrap();
        app.mods = modlist::ModList::scan_for(folders, &app.config.mods);
        app.mod_library.filter = Filter::Installed;
        assert!(told(&settle(&ctx, &mut app)).is_none(), "one of their own");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The offer of the mods in the game's own folder is put away for good by NOT NOW (it lay over
    /// the library for ever), not that of one put there since; MOD FOLDERS… has them all.
    #[test]
    fn the_game_folders_offer_can_be_put_away() {
        let (ctx, mut app, dir) = launcher("put_away", &[]);
        let game = dir.join("game");
        ta_vfs::test_archive::write(&game.join("TAESC.gp3"), &[("unitse/armcom.fbi", b"escalation"), ("guie/armcom1.gui", b"escalation")]);
        app.game_folder_mods = ta_vfs::mods::game_folder_mods(&game);
        let shown = settle(&ctx, &mut app);
        for events in click(at(&shown, "NOT NOW").expect("the offer's")) { whole_frame(&ctx, &mut app, events); }
        assert!(at(&settle(&ctx, &mut app), "ADD AS A MOD").is_none(), "put away");
        assert_eq!(app.config.mods.put_away, ["escalation"]);
        app.show_mod_folders = true;
        assert!(at(&settle(&ctx, &mut app), "ADD AS A MOD").is_some(), "here all the same");
        app.show_mod_folders = false;
        ta_vfs::test_archive::write(&game.join("mayhem.gp3"), &[("units/armcom.fbi", b"mayhem"), ("guim/armcom1.gui", b"mayhem"), ("weaponm/weapons.tdf", b"mayhem")]);
        app.game_folder_mods = ta_vfs::mods::game_folder_mods(&game);
        assert_eq!(app.game_folder_mods.len(), 2);
        let shown = settle(&ctx, &mut app);
        assert_eq!(buttons(&shown, "ADD AS A MOD"), 1, "the new one: {shown:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mods the player hid are out of the library, not out of the game: the ON filter with only
    /// hidden ones on, or a search only hidden ones match, says so, with SHOW HIDDEN, which lists
    /// them as searched and filtered. Every library's "nothing matches" has its CLEAR FILTERS there.
    #[test]
    fn hidden_mods_are_said_where_the_library_finds_nothing() {
        let (ctx, mut app, dir) = launcher("hidden_empty", &[("naval", "", &[]), ("tweaks", "", &[])]);
        app.config.mods.enabled = ids(&["naval"]);
        app.config.mods.set_hidden("naval", true);
        app.mod_library.filter = Filter::Enabled;
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "No mods in the library are on, but mods you hid are: they load all the same. SHOW HIDDEN lists them.").is_some(), "{shown:?}");
        assert!(at(&shown, "CLEAR FILTERS").is_some());
        for events in click(at(&shown, "SHOW HIDDEN").expect("its way to them")) { whole_frame(&ctx, &mut app, events); }
        assert!(app.mod_library.hidden_view && app.mod_library.filter == Filter::Enabled, "listed, as filtered");
        app.mod_library.show_hidden(false);
        app.mod_library.filter = Filter::All;
        app.mod_library.query = "naval".into();
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "No mods in the library match, but mods you hid do. SHOW HIDDEN lists them.").is_some(), "{shown:?}");
        app.mod_library.query = "nothing like it".into();
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "No mods match this search. Try another name or clear the filters.").is_some() && at(&shown, "SHOW HIDDEN").is_none());
        // (The button in the grid's place: the toolbar has a link of that name too.)
        let clear = shown.iter().rfind(|(text, _)| text == "CLEAR FILTERS").map(|(_, rect)| rect.center()).unwrap();
        for events in click(clear) { whole_frame(&ctx, &mut app, events); }
        assert!(app.mod_library.query.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// In the list each installed mod's row has its switch, named for screen readers by the mod
    /// (its card says whether it is on); and the last scan's problems unfold from beside the tabs.
    #[test]
    fn a_rows_switch_turns_its_mod_on_or_off_and_problems_unfold_beside_the_tabs() {
        let (ctx, mut app, dir) = launcher("rows", &[("naval", "", &[]), ("broken", "depends = 5\n", &[])]);
        app.config.mods.enabled = ids(&["naval"]);
        app.mod_library.view = View::List;
        app.mod_library.query = "naval".into();
        let shown = settle(&ctx, &mut app);
        let row = ctx.read_response(Id::new(("mod_card", "naval"))).expect("its row").rect;
        let switch = pos2(row.right() - 36.0, row.center().y);
        for events in click(switch) { whole_frame(&ctx, &mut app, events); }
        assert!(app.config.mods.enabled.is_empty(), "turned off by its row's switch: {:?}", app.config.mods.enabled);
        assert_eq!(app.mod_library.selected, "naval");
        // Folded by the switch beside the tabs.
        assert!(at(&shown, "Fix the files, then press Rescan. Broken mods are skipped.").is_none());
        let problems = at(&shown, "PROBLEMS · 1").expect("beside the tabs");
        for events in click(problems) { whole_frame(&ctx, &mut app, events); }
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "Fix the files, then press Rescan. Broken mods are skipped.").is_some(), "unfolded");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What the details say is under the mod's picture, not over it, in a pane of any height: where
    /// they scroll as one with it (a low pane), the button in the picture's corner took what follows
    /// back up with it.
    #[test]
    fn the_details_words_are_under_the_picture_however_low_the_pane() {
        let (ctx, mut app, dir) = launcher("low_stage", &[("naval", "", &[])]);
        app.show_mod_details("naval");
        settle(&ctx, &mut app);
        for height in (180..=700).rev().step_by(40) {
            let mut shown = Vec::new();
            for _ in 0..3 {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360.0, 720.0))), ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| {
                    let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height as f32));
                    let stand = Stand::of(ui.ctx(), room, false, SHARE);
                    app.mod_details(ui, &stand, false);
                });
                output.textures_delta.clear();
                shown = texts(&output);
            }
            let picture = ctx.read_response(Id::new(("mod_stage", "naval"))).expect("its picture").rect;
            // (Its name in the worn metal of a heading, and what turns it on: among its words, or on the wall under its screen.)
            for wanted in ["NAVAL MOD", "TURN ON"] {
                let words = shown.iter().find(|(words, _)| words == wanted).unwrap_or_else(|| panic!("{height} high: {wanted}, in {shown:?}")).1;
                assert!(words.top() >= picture.bottom(), "{height} high: {wanted} at {words:?}, over the picture {picture:?}");
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// PLAY on one of the player's own mods, first among its buttons, turns it on as its switch does, for
    /// good, and starts the game; one that cannot come on says why and starts nothing.
    #[test]
    fn play_on_a_mod_of_ones_own_turns_it_on() {
        let (ctx, mut app, dir) = launcher("play_own", &[("naval", "", &[]), ("future", "requires_reborn = \"99.0\"\n", &[])]);
        app.show_mod_details("naval");
        let shown = settle(&ctx, &mut app);
        assert!(app.play_held("naval").is_some_and(|why| why.starts_with("Find your Total Annihilation")), "no game here to start: {:?}", app.play_held("naval"));
        let row = at(&shown, "MOD INFO").expect("its buttons").y;
        assert!(shown.iter().any(|(text, rect)| text == "PLAY" && (rect.center().y - row).abs() < 6.0), "PLAY in the row of them: {shown:?}");
        app.apply(Action::PlayMod("naval".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["naval"], "on, as its switch turns it on");
        app.apply(Action::PlayMod("future".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["naval"], "one for a newer TA Reborn stays off");
        assert!(app.last_notice_words().is_some_and(|(text, _)| text.contains("99.0")), "{:?}", app.last_notice_words());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A card of the grid has the switch of an installed mod beside its words, as a row of the list
    /// does at its end; one that cannot come on says so in the switch's place.
    #[test]
    fn a_cards_switch_turns_its_mod_on_or_off() {
        let (ctx, mut app, dir) = launcher("cards", &[("naval", "", &[])]);
        app.config.mods.enabled = ids(&["naval"]);
        app.mod_library.view = View::Grid;
        app.mod_library.query = "naval".into();
        settle(&ctx, &mut app);
        let card = ctx.read_response(Id::new(("mod_card", "naval"))).expect("its card").rect;
        // (The switch where the card keeps room for it, beside its words, under its picture.)
        let weight = screen::weight(&ctx);
        let picture = card.with_max_y(card.max.y - card_words(weight));
        let switch = mod_wall::control(card, picture, 48.0, weight);
        assert!(card.contains(switch) && !picture.contains(switch));
        for events in click(switch) { whole_frame(&ctx, &mut app, events); }
        assert!(app.config.mods.enabled.is_empty(), "turned off by its card's switch: {:?}", app.config.mods.enabled);
        settle(&ctx, &mut app);
        for events in click(switch) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["naval"], "and on again");
        // (Under MORE TO GET no switch: what it downloads. Under a heading each, both shown.)
        app.mod_library.query = "a".into();
        let shown = settle(&ctx, &mut app);
        let (yours, more) = (at(&shown, "YOUR MODS").expect("the player's own"), at(&shown, "MORE TO GET").expect("those to get"));
        let card = |id: &str| ctx.read_response(Id::new(("mod_card", id))).map(|card| card.rect);
        assert!(card("naval").is_some_and(|card| yours.y < card.top() && card.bottom() < more.y), "{:?} between {yours:?} and {more:?}", card("naval"));
        assert!(card("totalmayhem").is_some_and(|card| more.y < card.top()), "{:?} under {more:?}", card("totalmayhem"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Each plate of the load order says which of the other mods on it shares files with: a mod
    /// replacing files of one before it names that one, one whose files a later mod replaces names
    /// the later one, and a mod sharing none says nothing; the game itself heads the order.
    #[test]
    fn the_load_order_names_the_mods_sharing_files() {
        let (ctx, mut app, dir) = launcher("shared", &[("hulls", "", &[]), ("naval", "", &[]), ("tweaks", "", &[])]);
        for (id, files) in [("hulls", &["units/hull.fbi"][..]), ("naval", &["units/hull.fbi", "units/boat.fbi"]), ("tweaks", &["units/other.fbi"])] {
            for file in files {
                let path = dir.join("mods").join(id).join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, id).unwrap();
            }
        }
        app.refresh_mods();
        app.config.mods.enabled = ids(&["hulls", "naval", "tweaks"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        // (Each mod's changes are worked out on a worker, one at a time.)
        settle(&ctx, &mut app);
        for _ in 0..500 {
            if app.mod_library.shares.idle() && app.mod_library.shares.whole(&app.mods, &app.config.mods.enabled) { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
            settle(&ctx, &mut app);
        }
        // (What was found comes up in the frames after it is.)
        let shown = settle(&ctx, &mut app);
        let row = |id: &str| ctx.read_response(Id::new(("load_order_row", id))).expect("its row").rect;
        let base = shown.iter().find(|(text, _)| text.starts_with("Base game")).expect("the game heads the order").1;
        assert!(base.bottom() < row("hulls").top(), "{base:?}");
        let named_in = |name: &str, id: &str| shown.iter().any(|(text, rect)| text == name && row(id).contains(rect.center()));
        assert!(named_in("hulls mod", "naval"), "naval replaces a file of hulls, before it: {shown:?}");
        assert!(named_in("naval mod", "hulls"), "hulls loses a file to naval, after it");
        let said: Vec<&str> = shown.iter().filter(|(_, rect)| row("tweaks").contains(rect.center())).map(|(text, _)| text.as_str()).collect();
        // (Its number, its name and what it is: of no other mod a word.)
        let others = ["WINS OVER", "GIVES WAY TO", "hulls mod", "naval mod"];
        assert!(said.contains(&"03") && said.contains(&"TWEAKS MOD") && !said.iter().any(|text| others.contains(text)), "tweaks shares nothing: {said:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The arrows go from mod to mod, past the cards' switches; in the list, right goes in to a mod's
    /// switch and left back to it. (Left went from a card to the switch of the one before, down and up
    /// from switch to switch.)
    #[test]
    fn the_arrows_go_from_mod_to_mod_and_in_to_a_rows_switch() {
        use egui::{Key, Modifiers};
        let names: Vec<String> = (0..12).map(|at| format!("mod-{at:02}")).collect();
        let mods: Vec<(&str, &str, &[&str])> = names.iter().map(|name| (name.as_str(), "", &[][..])).collect();
        let (ctx, mut app, dir) = launcher("arrows", &mods);
        app.mod_library.view = View::Grid;
        app.mod_library.query = "mod-".into();
        settle(&ctx, &mut app);
        let card = |at: usize| Id::new(("mod_card", &names[at]));
        let focused = |ctx: &egui::Context| ctx.memory(|memory| memory.focused());
        let press = |app: &mut LauncherApp, k: Key| for events in [vec![key(k, Modifiers::NONE)], Vec::new()] { whole_frame(&ctx, app, events); };
        let top = |at: usize| ctx.read_response(card(at)).map(|card| card.rect.top());
        let across = (0..12).take_while(|at| top(*at) == top(0)).count();
        assert!((2..=5).contains(&across), "{across} cards in a row");
        ctx.memory_mut(|memory| memory.request_focus(card(0)));
        whole_frame(&ctx, &mut app, Vec::new());
        for (k, to) in [(Key::ArrowRight, 1), (Key::ArrowDown, across + 1), (Key::ArrowLeft, across), (Key::ArrowUp, 0)] {
            press(&mut app, k);
            assert_eq!(focused(&ctx), Some(card(to)), "{k:?} to the card {to}");
            assert_eq!(app.mod_library.selected, names[to]);
        }
        // (Out of it, and into it again: to a card, not to the list as a whole.)
        press(&mut app, Key::ArrowUp);
        assert!(!(0..12).any(|at| focused(&ctx) == Some(card(at))));
        press(&mut app, Key::ArrowDown);
        assert!((0..across).any(|at| focused(&ctx) == Some(card(at))), "{:?}", focused(&ctx).and_then(|id| ctx.read_response(id)).map(|on| on.rect));
        // The list: a row each.
        app.mod_library.view = View::List;
        settle(&ctx, &mut app);
        ctx.memory_mut(|memory| memory.request_focus(card(0)));
        whole_frame(&ctx, &mut app, Vec::new());
        press(&mut app, Key::ArrowDown);
        assert_eq!(focused(&ctx), Some(card(1)));
        press(&mut app, Key::ArrowRight);
        let switch = focused(&ctx).expect("its switch");
        let (row, at) = (ctx.read_response(card(1)).unwrap().rect, ctx.read_response(switch).unwrap().rect);
        assert!(switch != card(1) && row.contains_rect(at), "{at:?} in {row:?}");
        press(&mut app, Key::Enter);
        settle(&ctx, &mut app);
        assert_eq!(app.config.mods.enabled, ids(&["mod-01"]), "Enter turns it on");
        press(&mut app, Key::ArrowLeft);
        assert_eq!(focused(&ctx), Some(card(1)));
        press(&mut app, Key::ArrowDown);
        assert_eq!(focused(&ctx), Some(card(2)));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A version is told where it says something: not one never checked, nor an import's, which is its
    /// converter's.
    #[test]
    fn a_version_is_told_where_it_says_something() {
        let mod_of = |id: &str, name: &str, version: &str| ta_vfs::mods::ModManifest { id: id.into(), name: name.into(), version: version.into(), ..Default::default() };
        assert_eq!(version_told(&mod_of("navy", "Navy", " 2.1 ")), Some("2.1"));
        for none in ["", "  ", "unverified"] { assert_eq!(version_told(&mod_of("navy", "Navy", none)), None, "{none:?}"); }
        assert_eq!(version_told(&mod_of(crate::supcom::PACK_ID, crate::supcom::PACK_NAME, "28")), None);
        assert_eq!(version_told(&mod_of(crate::supcom::PACK_ID, "Maps of my own", "28")), Some("28"), "a mod of the player's that took its id");
    }

    /// The arrows go on from the card that was clicked, though a click gives it no focus; back to it first where
    /// the wheel has turned the library on from it. Not while something else has the keys.
    #[test]
    fn the_arrows_go_on_from_the_card_that_was_clicked() {
        use egui::{Key, Modifiers};
        let names: Vec<String> = (0..60).map(|at| format!("mod-{at:02}")).collect();
        let mods: Vec<(&str, &str, &[&str])> = names.iter().map(|name| (name.as_str(), "", &[][..])).collect();
        let (ctx, mut app, dir) = launcher("arrows_click", &mods);
        app.mod_library.query = "mod-".into();
        settle(&ctx, &mut app);
        let card = |at: usize| Id::new(("mod_card", &names[at]));
        let focused = |ctx: &egui::Context| ctx.memory(|memory| memory.focused());
        let rect = |at: usize| ctx.read_response(card(at)).map(|card| card.rect);
        // (As much of it as the grid shows.)
        let seen = |at: usize| ctx.read_response(card(at)).map_or(0.0, |card| card.interact_rect.height().max(0.0) / card.rect.height());
        let press = |app: &mut LauncherApp, k: Key| for events in [vec![key(k, Modifiers::NONE)], Vec::new()] { whole_frame(&ctx, app, events); };
        let across = (0..12).take_while(|at| rect(*at).map(|r| r.top()) == rect(0).map(|r| r.top())).count();
        for events in click(rect(1).unwrap().center()) { whole_frame(&ctx, &mut app, events); }
        assert_eq!((app.mod_library.selected.as_str(), focused(&ctx)), (names[1].as_str(), None), "chosen, the keys on nothing");
        press(&mut app, Key::ArrowDown);
        assert_eq!(focused(&ctx), Some(card(across + 1)), "a row on from it");
        // (Turned on a long way: it is not there to go on from.)
        ctx.memory_mut(|memory| memory.surrender_focus(card(across + 1)));
        let over = rect(across + 1).unwrap().center();
        for _ in 0..12 {
            whole_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(over), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -400.0), phase: egui::TouchPhase::Move, modifiers: Modifiers::NONE }]);
        }
        // (Until the wheel has run out.)
        for _ in 0..90 { whole_frame(&ctx, &mut app, Vec::new()); }
        assert_eq!(seen(across + 1), 0.0, "{:?}", rect(across + 1));
        press(&mut app, Key::ArrowDown);
        settle(&ctx, &mut app);
        assert_eq!(focused(&ctx), Some(card(across + 1)), "back to it");
        assert_eq!(seen(across + 1), 1.0, "in sight, whole: {:?}", rect(across + 1));
        press(&mut app, Key::ArrowUp);
        assert_eq!(focused(&ctx), Some(card(1)), "and on from there");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// In the load order the arrows go from mod to mod, on into those that are off, and right in to a
    /// row's buttons and back.
    #[test]
    fn the_arrows_go_down_the_load_order_and_in_to_a_rows_buttons() {
        use egui::{Key, Modifiers};
        let (ctx, mut app, dir) = launcher("order_arrows", &[("first", "", &[]), ("second", "", &[]), ("spare", "", &[])]);
        app.config.mods.enabled = ids(&["first", "second"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        settle(&ctx, &mut app);
        let (row, off) = (|id: &str| Id::new(("load_order_row", id)), |id: &str| Id::new(("load_order_off", id)));
        let focused = |ctx: &egui::Context| ctx.memory(|memory| memory.focused());
        let press = |app: &mut LauncherApp, k: Key| for events in [vec![key(k, Modifiers::NONE)], Vec::new()] { whole_frame(&ctx, app, events); };
        ctx.memory_mut(|memory| memory.request_focus(row("first")));
        whole_frame(&ctx, &mut app, Vec::new());
        for (k, to) in [(Key::ArrowDown, row("second")), (Key::ArrowDown, off("spare")), (Key::ArrowUp, row("second")), (Key::ArrowUp, row("first"))] {
            press(&mut app, k);
            assert_eq!(focused(&ctx), Some(to), "{k:?}");
        }
        press(&mut app, Key::ArrowRight);
        let button = focused(&ctx).expect("a button of its row");
        let rect = |id: Id| ctx.read_response(id).unwrap().rect;
        assert!(button != row("first") && rect(row("first")).contains_rect(rect(button)), "{:?} in {:?}", rect(button), rect(row("first")));
        press(&mut app, Key::ArrowDown);
        assert_eq!(focused(&ctx), Some(row("second")), "down from it, to the next mod");
        assert_eq!(app.config.mods.enabled, ids(&["first", "second"]), "nothing moved");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The mods installed but off are listed under the load order, each with its switch: turned on
    /// there, a mod joins the order at its end (and leaves the list); with no mod on, the list is
    /// there all the same, under the words that say so.
    #[test]
    fn the_mods_installed_but_off_wait_under_the_load_order() {
        let (ctx, mut app, dir) = launcher("off_tray", &[("first", "", &[]), ("second", "", &[]), ("spare", "", &[])]);
        app.config.mods.enabled = ids(&["first", "second"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "OFF · 1").is_some(), "the heading counts them: {shown:?}");
        let tray = |ctx: &egui::Context, id: &str| ctx.read_response(Id::new(("load_order_off", id))).map(|response| response.rect);
        let order = ctx.read_response(Id::new(("load_order_row", "second"))).expect("the last row of the order").rect;
        let spare = tray(&ctx, "spare").expect("the mod off, in the tray");
        assert!(spare.top() > order.bottom(), "under the order");
        assert!(tray(&ctx, "first").is_none(), "a mod on is in the order only");
        for events in click(pos2(spare.right() - 32.0, spare.center().y)) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ids(&["first", "second", "spare"]), "turned on, at the end of the order");
        settle(&ctx, &mut app);
        assert!(tray(&ctx, "spare").is_none(), "and out of the tray");
        // (No mod on: the tray under the words saying so.)
        app.config.mods.enabled.clear();
        app.mods.refresh(&app.config.mods.enabled);
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "OFF · 3").is_some(), "every mod installed: {shown:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// SAVE AS SET… keeps the load order by a name (Enter or SAVE), the same name saving over it;
    /// choosing one makes it the order on (the mods not in it off), and the notice's UNDO puts the
    /// order back. The Play page has a line for the mod set once one is saved.
    #[test]
    fn mod_sets_keep_load_orders_by_name() {
        use super::super::play::Line;
        let (ctx, mut app, dir) = launcher("sets", &[("naval", "", &[]), ("tweaks", "", &[]), ("hulls", "", &[]), ("ghostship", "depends = [\"ghost\"]
", &[])]);
        app.config.mods.enabled = ids(&["hulls", "naval"]);
        app.apply(Action::SaveModSetAs(app.config.mods.enabled.clone()), &eframe::Frame::_new_kittest());
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "SAVE AS SET").is_some(), "{shown:?}");
        whole_frame(&ctx, &mut app, vec![egui::Event::Text("Naval nights".into())]);
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(app.mod_set_dialog.is_none(), "Enter saves");
        assert_eq!(app.config.mods.sets, [ta_config::ModSet { name: "Naval nights".into(), mods: ids(&["hulls", "naval"]) }]);
        app.config.mods.save_set("Tweaks", &ids(&["tweaks"]));
        app.use_mod_set("Tweaks");
        assert_eq!(app.config.mods.enabled, ["tweaks"]);
        let (words, button) = app.last_notice_words().unwrap();
        assert_eq!((words.as_str(), button), ("The mod set Tweaks is on: its mods, in its order.", Some("UNDO")));
        app.apply(Action::UseModOrder(ids(&["hulls", "naval"])), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["hulls", "naval"], "UNDO: the order as it was");
        // A mod of a set removed since stays off (on, it would stop the game), and is said.
        app.config.mods.save_set("Old", &ids(&["ghost", "tweaks"]));
        app.use_mod_set("Old");
        assert_eq!(app.config.mods.enabled, ["tweaks"]);
        let (words, button) = app.last_notice_words().unwrap();
        assert_eq!((words.as_str(), button), ("The mod set Old is on, but for what is no longer installed: ghost.", Some("UNDO")));
        // And so does an add-on of the set that needs it (on without it, it stopped the game too).
        app.config.mods.save_set("Haunted", &ids(&["ghost", "ghostship", "tweaks"]));
        app.use_mod_set("Haunted");
        assert_eq!(app.config.mods.enabled, ["tweaks"]);
        let (words, _) = app.last_notice_words().unwrap();
        assert_eq!(words, "The mod set Haunted is on, but for what is no longer installed, ghost, and what needs it: ghostship mod.");
        app.apply(Action::UseModOrder(ids(&["hulls", "naval"])), &eframe::Frame::_new_kittest());
        // The load order's page says which set the order is; the Play page has a line for it too.
        app.mods_tab = ModsTab::LoadOrder;
        let shown = settle(&ctx, &mut app);
        assert!(shown.iter().any(|(text, _)| text.contains("Naval nights")), "the set this order is: {shown:?}");
        // (The Play page's is a line of what the game starts with: there once a set is saved.)
        let line = |app: &LauncherApp| app.starts_with().contains(&Line::Set).then(|| app.line_of(Line::Set, |_| true).0);
        assert_eq!(line(&app).as_deref(), Some("Naval nights"), "on the Play page");
        app.config.mods.sets.clear();
        assert_eq!(line(&app), None, "none without a set");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An update keeps the version it replaced: the mod's details offer ROLL BACK TO it, which asks
    /// first, then puts it back (the version left goes, to the Recycle Bin); the removal of the mod
    /// takes the version kept with it, as its question says. A package brought by hand asks before
    /// it takes the installed one's place: that one is kept too, where an archive's is not.
    #[test]
    fn a_mod_rolls_back_to_the_version_its_update_replaced() {
        let (ctx, mut app, dir) = launcher("roll_back", &[]);
        let mods = dir.join("mods");
        let source = |version: &str| {
            let folder = dir.join(format!("source-{version}"));
            std::fs::create_dir_all(folder.join("units")).unwrap();
            std::fs::write(folder.join("units/ship.fbi"), version).unwrap();
            ta_vfs::package::plan(&folder).unwrap()
        };
        let manifest = |version: &str| ta_vfs::mods::ModManifest { id: "navy".into(), name: "Navy".into(), version: version.into(), ..Default::default() };
        for version in ["1.0", "2.0"] {
            ta_vfs::package::install_keeping_previous(&source(version), &manifest(version), &mods, || Ok(())).unwrap();
        }
        app.refresh_mods();
        assert_eq!(app.mods.previous.get("navy").map(String::as_str), Some("1.0"));
        app.show_mod_details("navy");
        // (What it changes is worked out beside the page, and the link moves as that is told above it.)
        for _ in 0..400 {
            if at(&settle(&ctx, &mut app), "Working it out…").is_none() { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(at(&settle(&ctx, &mut app), "ROLL BACK TO 1.0").is_some(), "offered in its details");
        crate::library::menu::open(&ctx, mod_menu_id(), "navy", Pos2::new(300.0, 300.0), None);
        assert_eq!(buttons(&settle(&ctx, &mut app), "ROLL BACK TO 1.0"), 2, "and in its menu");
        whole_frame(&ctx, &mut app, vec![key(egui::Key::Escape, Default::default())]);
        let shown = settle(&ctx, &mut app);
        assert_eq!(buttons(&shown, "ROLL BACK TO 1.0"), 1, "its menu closed");
        for events in click(at(&shown, "ROLL BACK TO 1.0").unwrap()) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.confirm_roll_back.as_deref(), Some("navy"), "asked first");
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "Navy goes back to the version its last update replaced (1.0). The version installed now (2.0) goes to the Recycle Bin.").is_some(), "{shown:?}");
        let roll = shown.iter().rfind(|(text, _)| text == "ROLL BACK").map(|(_, rect)| rect.center()).unwrap();
        // (A red button takes no click in its first half second.)
        for _ in 0..36 { whole_frame(&ctx, &mut app, Vec::new()); }
        for events in click(roll) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.mods.get("navy").map(|m| m.info.manifest.version.as_str()), Some("1.0"), "back to the version before");
        assert!(app.mods.previous.is_empty() && app.confirm_roll_back.is_none());
        let folders = || {
            let mut names: Vec<String> = std::fs::read_dir(&mods).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        };
        assert_eq!(folders(), ["navy"], "the version left is gone from the mods folder");
        // Updated again, then removed: the version kept goes with it, and the question says so.
        ta_vfs::package::install_keeping_previous(&source("3.0"), &manifest("3.0"), &mods, || Ok(())).unwrap();
        app.refresh_mods();
        assert_eq!(folders(), [".navy.previous", "navy"]);
        let package = |app: &mut LauncherApp, source| {
            app.ask_to_replace(source);
            let shown = settle(&ctx, app);
            app.confirm_replace.clear();
            shown
        };
        let path = dir.join("Navy.zip");
        let (id, name) = ("navy".to_string(), "Navy".to_string());
        let shown = package(&mut app, crate::getmods::Source::Package { path: path.clone(), id: id.clone(), name: name.clone() });
        assert!(at(&shown, "Navy.zip would take the place of the Navy installed now (version 3.0), which is kept to roll back to.").is_some(), "{shown:?}");
        let shown = package(&mut app, crate::getmods::Source::Classic { path, id, name });
        assert!(at(&shown, "Navy.zip would take the place of the Navy installed now (version 3.0): its files would be removed.").is_some(), "{shown:?}");
        app.apply(Action::Uninstall("navy".into()), &eframe::Frame::_new_kittest());
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "The version kept from before its last update (1.0) goes with it.").is_some(), "{shown:?}");
        let remove = shown.iter().rfind(|(text, _)| text == "REMOVE").map(|(_, rect)| rect.center()).unwrap();
        for _ in 0..36 { whole_frame(&ctx, &mut app, Vec::new()); }
        for events in click(remove) { whole_frame(&ctx, &mut app, events); }
        assert!(app.mods.get("navy").is_none() && folders().is_empty(), "{:?}", folders());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The update a player went back from waits no more: UPDATE ALL, with the next press, brought it
    /// back. The mod's details still have it; installed again, or the mod removed, its updates wait
    /// as any other's.
    #[test]
    fn an_update_rolled_back_from_waits_no_more() {
        let (ctx, mut app, dir) = launcher("rolled_back", &[]);
        let entry = crate::catalogue::get("totalmayhem").unwrap();
        for version in ["11.2.0", entry.file.unwrap().version] {
            let folder = dir.join(format!("source-{version}"));
            std::fs::create_dir_all(folder.join("units")).unwrap();
            std::fs::write(folder.join("units/tank.fbi"), version).unwrap();
            let manifest = ta_vfs::mods::ModManifest { id: entry.id.into(), name: entry.name.into(), version: version.into(), ..Default::default() };
            ta_vfs::package::install_keeping_previous(&ta_vfs::package::plan(&folder).unwrap(), &manifest, &dir.join("mods"), || Ok(())).unwrap();
        }
        app.refresh_mods();
        app.mod_library.filter = Filter::Updates;
        assert!(app.visible_mods().is_empty(), "the newest");
        app.roll_back(entry.id);
        assert_eq!(app.mods.get(entry.id).map(|m| m.info.manifest.version.as_str()), Some("11.2.0"));
        assert!(app.visible_mods().is_empty(), "nor is there an update now");
        assert!(mod_library::update(entry, app.mods.updatable_version(entry.id)).is_some(), "its details have it");
        app.downloads_wait().expect("offline: UPDATE ALL does nothing here");
        // Installed once more: what is newer than it from then on is an update.
        ends(&mut app, entry.id, entry.id);
        settle(&ctx, &mut app);
        assert!(app.config.mods.rolled_back.is_empty());
        app.mod_library.filter = Filter::Updates;
        assert_eq!(app.visible_mods().len(), 1);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Another release of an installed catalogue mod (named as its releases are, not the one tested
    /// here) asks as an update of it, with a way to install it as a mod of its own instead.
    #[test]
    fn another_release_of_an_installed_mod_asks_as_its_update() {
        let (ctx, mut app, dir) = launcher("release", &[("totalmayhem", "version = \"11.2.0\"\n", &[])]);
        let package = dir.join("TotalM1140.zip");
        std::fs::write(&package, b"a newer release").unwrap();
        app.apply(Action::InstallPackage(package.clone()), &eframe::Frame::_new_kittest());
        assert!(matches!(app.confirm_replace.front().map(|question| &question.source), Some(crate::getmods::Source::Release(entry, _)) if entry.id == "totalmayhem"), "asked first");
        assert!(!app.installer.stages.contains_key("totalmayhem"), "nothing installed meanwhile");
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "UPDATE TOTAL MAYHEM?").is_some() && at(&shown, "AS A MOD OF ITS OWN").is_some(), "{shown:?}");
        assert!(shown.iter().any(|(text, _)| text.starts_with("TotalM1140.zip is not the release of Total Mayhem tested here")), "{shown:?}");
        for events in click(at(&shown, "CANCEL").unwrap()) { whole_frame(&ctx, &mut app, events); }
        assert!(app.confirm_replace.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Where ModDB did not answer, the library says so before GET is pressed, with TRY AGAIN; GET
    /// waits, saying why.
    #[test]
    fn moddb_not_answering_is_said_before_get() {
        let (ctx, mut app, dir) = launcher("unreachable", &[("mayhemaddon", "depends = [\"totalmayhem\"]\n", &[])]);
        // (Started as offline: nothing is asked of the network here.)
        app.media.start(dir.join("cache"), true);
        app.offline = false;
        app.media.reachable = Some(false);
        app.show_mod_details("totalmayhem");
        // (The page alone: what it asks for is not done, nothing asked of ModDB.)
        let page = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.mods_page(ui));
            output.textures_delta.clear();
            texts(&output)
        };
        for _ in 0..3 { page(&mut app, Vec::new()); }
        let shown = page(&mut app, Vec::new());
        assert!(at(&shown, "ModDB cannot be reached: GET and UPDATE wait for it. Check your connection, then try again.").is_some(), "{shown:?}");
        assert_eq!(app.downloads_wait(), Some("ModDB cannot be reached: check your connection."));
        for events in click(at(&shown, "TRY AGAIN").unwrap()) { page(&mut app, events); }
        let asked = std::mem::take(&mut app.actions);
        assert!(asked.iter().any(|action| matches!(action, Action::RetryModDb)), "{asked:?}");
        // (The load order's GET waits too, with its own TRY AGAIN beside it.)
        app.config.mods.enabled = ids(&["mayhemaddon"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        page(&mut app, Vec::new());
        let shown = page(&mut app, Vec::new());
        assert!(at(&shown, "GET TOTAL MAYHEM").is_some(), "{shown:?}");
        for events in click(at(&shown, "TRY AGAIN").unwrap()) { page(&mut app, events); }
        let asked = std::mem::take(&mut app.actions);
        assert!(asked.iter().any(|action| matches!(action, Action::RetryModDb)), "{asked:?}");
        for events in click(at(&shown, "GET TOTAL MAYHEM").unwrap()) { page(&mut app, events); }
        assert!(app.actions.is_empty(), "{:?}", app.actions);
        // (The window back in front: it is asked again, whatever the page.)
        app.page = Page::Play;
        settle(&ctx, &mut app);
        assert_eq!(app.media.asked, 0);
        whole_frame(&ctx, &mut app, vec![egui::Event::WindowFocused(true)]);
        assert_eq!(app.media.asked, 1);
        app.media.reachable = Some(true);
        whole_frame(&ctx, &mut app, vec![egui::Event::WindowFocused(true)]);
        assert_eq!(app.media.asked, 1, "it answers: nothing to ask");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn find_focuses_search_and_escape_clears_only_when_shortcuts_are_available() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut query = String::from("naval");
        let input = |key, modifiers| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 500.0))),
            events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }],
            ..Default::default()
        };
        let id = egui::Id::new("test_mod_search");
        ctx.run_ui(input(egui::Key::F, egui::Modifiers::COMMAND), |ui| {
            library::search(ui, &mut query, id, "Search mods", 300.0, true);
        }).drop_without_applying_deltas();
        assert!(ctx.memory(|memory| memory.has_focus(id)));
        ctx.run_ui(input(egui::Key::Escape, egui::Modifiers::NONE), |ui| {
            library::search(ui, &mut query, id, "Search mods", 300.0, false);
        }).drop_without_applying_deltas();
        assert_eq!(query, "naval", "a dialog's Escape must not clear the underlying search");
        ctx.memory_mut(|memory| memory.request_focus(id));
        ctx.run_ui(input(egui::Key::Escape, egui::Modifiers::NONE), |ui| {
            library::search(ui, &mut query, id, "Search mods", 300.0, true);
        }).drop_without_applying_deltas();
        assert!(query.is_empty());
    }

    /// A mod switched to in another's place: said, with UNDO, which brings the other back as it was.
    #[test]
    fn a_mod_switched_to_can_be_undone() {
        let (ctx, mut app, dir) = launcher("switch_undo", &[("first", "", &[]), ("rival", "conflicts = [\"first\"]\n", &[]), ("addon", "depends = [\"first\"]\n", &[])]);
        app.config.mods.enabled = ids(&["first", "addon"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.enable_mod("rival");
        assert!(app.turn_on_prompt.is_some(), "asked first");
        let mut shown = settle(&ctx, &mut app);
        for _ in 0..60 { shown = whole_frame(&ctx, &mut app, Vec::new()).0; }
        for events in click(at(&shown, "SWITCH TO RIVAL MOD").expect("the switch")) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["rival"]);
        assert_eq!(app.last_notice_words(), Some(("rival mod is on in place of first mod and addon mod.".into(), Some("UNDO"))));
        app.apply(Action::UseModOrder(ids(&["first", "addon"])), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["first", "addon"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
