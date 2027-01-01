//! The map library: every map the game can find, on a great screen of bays with pictures of their own terrain
//! (or the rows of a list), to search, filter and order; the player's favourites first, then TA
//! Reborn's own maps, then the rest for battles, the campaigns' missions
//! last, each under its heading. Beside it (in its place on a narrow page) the chosen map: its land in relief with
//! the start positions, its facts, and on the wall under them what can be done with it:
//! QUICK BATTLE (its ▾: the opponents and their difficulty, SURPRISE ME), or what puts right why
//! it cannot be played. A card's star (or F) marks a favourite; a right-click on a card or a row
//! (or Shift+F10) opens what can be done with that map.
use egui::{Align, Color32, Id, Layout, Rect, RichText, Sense, TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_ui::i18n::{n, of_map, t, td, tf, upper_name};
use ta_ui::steel::{self, Works};
use ta_ui::tooltip::TooltipExt as _;
use crate::app::{Action, LauncherApp};
use crate::library::head::{self, Count, Head, Went};
use crate::library::menu::{self, Icon, Menu};
use crate::library::screen::{self, Screen, Share, Stand, by};
use crate::library::{self, Card, Fact, Section};
use crate::maps::{self, Entry, Filter, Players, Size, Sort, View};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// From this width the details stand beside the library; below it they take its place.
const SPLIT: f32 = 760.0;
/// How tall a card's picture is, by its width.
const WELL: f32 = 0.6;

/// What of the library its head shows at a press: all of it, TA Reborn's own maps, the campaigns' missions, the
/// player's favourites.
const SHELVES: [&str; 4] = [n("ALL"), n("REBORN"), n("CAMPAIGN"), n("FAVOURITES")];

/// Which maps the library shows, by name.
const FILTERS: [(Filter, &str); 4] = [(Filter::All, n("ALL")), (Filter::Available, n("AVAILABLE")), (Filter::Unavailable, n("UNAVAILABLE")), (Filter::Campaign, n("CAMPAIGN"))];

/// The room the cross that lets go of every filter has at their row's end.
const CLEAR_ROOM: f32 = 26.0;

fn players_named(players: Players) -> &'static str {
    match players { Players::Any => t("Any"), Players::Two => "2", Players::Four => "3–4", Players::Many => "5+" }
}

fn size_named(size: Size) -> &'static str {
    t(match size { Size::Any => "Any", Size::Small => "Small", Size::Medium => "Medium", Size::Large => "Large", Size::Huge => "Huge" })
}

fn maps_head_id() -> Id {
    Id::new("maps_head")
}

fn map_menu_id() -> Id {
    Id::new("map_library_menu")
}

/// The chosen map's menu in its details: all that has no button of its own there.
fn map_more_id() -> Id {
    Id::new("map_details_menu")
}

/// The maps as cards, or as the rows of a list, `width` across.
fn map_layout(view: View, weight: f32, width: f32) -> library::Layout {
    match view {
        View::Grid => library::layout(width, library::card_least(width, by(weight, 170.0, 200.0)), WELL, card_words(weight)),
        View::List => library::rows(width, 58.0),
    }
}

/// The room a card has under its picture for its name and its line.
fn card_words(weight: f32) -> f32 { by(weight, 46.0, 61.0).round() }

/// How its screen is shared between the chosen map's land and its facts.
const SHARE: Share = Share { words: (132.0, 160.0), shape: 0.86, least: 0.42, between: screen::Between::Frames, lone: false, notice: None };

/// The widget of the card (or list row) of the map `key`.
fn map_card_id(key: &str) -> Id {
    Id::new(("map_card", key))
}

/// Why a map whose terrain could not be read cannot be played or edited.
const UNREADABLE: &str = n("This map's terrain could not be read: it cannot be played or edited.");

/// What a map's context menu does: open its details (in the library's place on a narrow page),
/// or what its buttons do.
#[derive(Clone, Debug)]
pub(super) enum MapChoice {
    Details,
    Do(Action),
}

/// What puts right why a map cannot be played, offered where its battles would be
/// ([`LauncherApp::map_fix`]): its words and tip (translated) and what it does.
struct Fix {
    label: String,
    tip: String,
    action: Action,
    /// It starts the game (its campaign's page): not while no game can start.
    starts_game: bool,
}

/// A map's editor button: one of the player's own is edited itself (the editor saves over it),
/// any other as a copy.
fn edit_label(entry: &Entry) -> &'static str {
    if entry.own { n("EDIT MAP") } else { n("EDIT A COPY") }
}

/// What removing a map removes: an imported pack, or one of the player's own maps.
fn remove_label(entry: &Entry) -> &'static str {
    if entry.own { n("REMOVE MAP") } else { n("REMOVE MAP PACK") }
}

/// The QUICK BATTLE ▾'s options (opponents, difficulty, SURPRISE ME).
fn quick_battle_menu_id() -> Id {
    Id::new("map_quick_battle_options")
}

/// A difficulty's name (`easy`, `normal`, `hard`), to translate.
fn difficulty_name(level: &str) -> &'static str {
    match level { "easy" => n("Easy"), "hard" => n("Hard"), _ => n("Normal") }
}

/// A computer player's bonus as the game's skirmish page names it (through `t`): OFF, or how
/// much more, from its percent.
fn bonus_name(percent: u8) -> &'static str {
    match percent { 25 => n("+25%"), 50 => n("+50%"), 100 => n("+100%"), _ => n("OFF") }
}

impl LauncherApp {
    pub(crate) fn maps_page(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() >= SPLIT;
        // (A wide page shows the details beside the library: a map opened there stays so. One still asked for
        // keeps its place until it is there.)
        if wide && !self.maps.awaiting() { self.maps.details_open = false; }
        let details = !wide && self.maps.details_open && !self.maps.selected.is_empty();
        let (went, back) = self.maps_head(ui, details, wide);
        widgets::passing(ui, |ui| self.maps_feedback(ui));
        if details {
            let escape = self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if back || escape {
                self.maps.details_open = false;
                self.maps.reveal(self.maps.selected.clone());
                // (The keys go back to the map's card, drawn again next frame.)
                ui.memory_mut(|memory| memory.request_focus(map_card_id(&self.maps.selected)));
            }
            // (No more than the lowest window has: its name at its land's foot is seen there without the wheel.)
            library::needs(ui, crate::app::Page::Maps, library::ALONE);
            let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
            let stand = Stand::of(ui.ctx(), room, true, SHARE);
            self.map_details(ui, &stand, true);
            screen::taken(ui, room);
            self.map_menu(ui, wide);
            return;
        }
        // F marks the chosen map a favourite, or no longer one (not while a field is typed in).
        if self.search_shortcuts_allowed(ui) && !ui.ctx().text_edit_focused() && !self.maps.selected.is_empty()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
            self.push(Action::Maps(maps::Action::Favourite(self.maps.selected.clone())));
        }
        let visible = self.maps.visible(&self.config.maps);
        // (A map that leaves the list hands the keys its card had to the one that has its place.)
        let keys = ui.memory(|memory| memory.focused()) == Some(map_card_id(&self.maps.selected));
        if self.maps.reconcile_selection(&self.config.maps) && keys {
            ui.memory_mut(|memory| memory.request_focus(map_card_id(&self.maps.selected)));
        }
        self.maps_searched(ui, went, &visible, wide);
        let ctx = ui.ctx().clone();
        let weight = screen::weight(&ctx);
        let room = |ui: &Ui| Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
        let across = if wide { library::side_by_side(&ctx, room(ui)).0.width() } else { ui.available_width() };
        library::needs(ui, crate::app::Page::Maps, library::least_under(weight, map_layout(self.maps.view, weight, across)));
        let room = room(ui);
        if wide {
            let (left, right) = library::side_by_side(&ctx, room);
            let stand = Stand::of(&ctx, right, false, SHARE);
            let some = self.maps.catalogue.entries.iter().any(|entry| entry.key == self.maps.selected);
            screen::links(ui, &stand.joints(some), (left.max.x, right.min.x), Some(right.max.x));
            // (Right, off the last column, goes on to the map's battle; left, from there, back to the map.)
            if self.map_ready() { library::leads_on(ui); }
            self.map_library(ui, &visible, left);
            if library::gone_on(ui) { self.maps.to_battle = true; }
            self.map_details(ui, &stand, false);
            let listed = || visible.iter().any(|index| self.maps.catalogue.entries[*index].key == self.maps.selected).then(|| map_card_id(&self.maps.selected));
            if library::goes_back(ui, right, listed) { self.maps.reveal(self.maps.selected.clone()); }
        } else {
            self.map_library(ui, &visible, room);
        }
        screen::taken(ui, room);
        self.map_menu(ui, wide);
    }

    /// Whether the chosen map's great button can be pressed now: its battle, or what puts right why it has none.
    fn map_ready(&self) -> bool {
        self.maps.catalogue.entries.iter().find(|entry| entry.key == self.maps.selected).is_some_and(|entry| match self.map_fix(entry) {
            Some(fix) => self.fix_blocked(&fix).is_none(),
            None => self.map_blocked(entry).is_none(),
        })
    }

    /// Where the keys go from the search: Down, to the first map it found; Enter, to that one's battle
    /// (the first that can be played), so that a name, Enter and Enter start one.
    fn maps_searched(&mut self, ui: &Ui, went: Option<Went>, visible: &[usize], wide: bool) {
        let Some(went) = went else { return };
        let entries = &self.maps.catalogue.entries;
        let query = self.maps.query.trim().to_lowercase();
        let first = match went {
            // (The one named that, or that begins so, before one that only has it in its name.)
            Went::Enter => visible.iter().min_by_key(|index| (!entries[**index].available(&self.config.maps), library::nearness(&entries[**index].title.to_lowercase(), &query))),
            Went::Down => visible.first(),
        };
        let Some(entry) = first.map(|index| &entries[*index]) else { return };
        let (key, playable) = (entry.key.clone(), entry.available(&self.config.maps));
        self.maps.selected = key.clone();
        self.maps.reveal(key.clone());
        if went == Went::Enter && playable {
            self.maps.to_battle = true;
            self.maps.details_open = !wide;
        } else {
            ui.memory_mut(|memory| memory.request_focus(map_card_id(&key)));
        }
    }

    /// The map menu while it is open, a card's or the details': built from the map as it is now, what it says
    /// done.
    fn map_menu(&mut self, ui: &Ui, wide: bool) {
        let ctx = ui.ctx().clone();
        for id in [map_menu_id(), map_more_id()] {
            let Some(key) = menu::target(&ctx, id) else { continue };
            let Some(entry) = self.maps.catalogue.entries.iter().find(|entry| entry.key == key).cloned() else {
                menu::close(&ctx, id);
                continue;
            };
            let entries = if id == map_more_id() {
                // (Its name, its battle and its star stand right beside it.)
                let mut menu = Menu::bare();
                self.map_menu_rest(&mut menu, &entry, false);
                menu
            } else { self.map_menu_entries(&entry, wide) };
            match menu::show(ui, id, &entries) {
                Some(MapChoice::Details) => self.maps.details_open = true,
                Some(MapChoice::Do(action)) => self.push(action),
                None => {}
            }
        }
    }

    /// What can be done with a map, as its details offer it: play it (or what puts right why it
    /// cannot be played), set up a skirmish on it, edit it or a copy; favourite it, offer it in
    /// battles or not; its source, its files; remove its pack, or the player's own map. What
    /// cannot apply to it is left out (a campaign map is never offered in battles); what cannot
    /// be done now says why.
    pub(super) fn map_menu_entries(&self, entry: &Entry, wide: bool) -> Menu<MapChoice> {
        let preferences = &self.config.maps;
        let mut menu = Menu::new(entry.title.clone(), format!("{} · {}", map_detail(entry, self.maps.size_of(entry)), t(entry.status(preferences))));
        if !wide {
            menu.add(n("VIEW DETAILS"), Icon::Details, MapChoice::Details).keys("Enter");
            menu.rule();
        }
        match self.map_fix(entry) {
            // (What puts it right, in the place of the battles it cannot have.)
            Some(fix) => {
                let blocked = self.fix_blocked(&fix);
                let icon = match &fix.action { Action::EnableMod(_) => Icon::Switch(true), Action::Maps(maps::Action::Toggle(_)) => Icon::Eye(true), Action::Maps(maps::Action::Show(_)) => Icon::Details, _ => Icon::Play };
                menu.add_text(fix.label, icon, MapChoice::Do(fix.action)).main().unless(blocked);
            }
            None => {
                let why = self.map_blocked(entry);
                menu.add(n("QUICK BATTLE"), Icon::Play, MapChoice::Do(Action::Maps(maps::Action::Play(entry.key.clone())))).main().unless(why);
                menu.add(n("SET UP SKIRMISH"), Icon::Setup, MapChoice::Do(Action::Maps(maps::Action::Skirmish(entry.key.clone())))).unless(why);
            }
        }
        self.map_menu_rest(&mut menu, entry, true);
        menu
    }

    /// What else a map's menu holds, after its battles; its `favourite` mark where that has no star beside it.
    fn map_menu_rest(&self, menu: &mut Menu<MapChoice>, entry: &Entry, favourite: bool) {
        let preferences = &self.config.maps;
        menu.add(edit_label(entry), Icon::Edit, MapChoice::Do(Action::Maps(maps::Action::Edit(entry.key.clone())))).unless(self.edit_blocked(entry));
        if favourite {
            menu.rule();
            let (label, star) = if preferences.is_favourite(&entry.stem) { (n("Remove from favourites"), false) } else { (n("Add to favourites"), true) };
            menu.add(label, Icon::Star(star), MapChoice::Do(Action::Maps(maps::Action::Favourite(entry.key.clone())))).keys("F");
        }
        // (Hidden from battles: a map for battles only, its source on; offered again, above.)
        if !entry.campaign && entry.players >= 2 && entry.active && !entry.shadowed && preferences.is_enabled(&entry.layer, &entry.stem) {
            menu.add(n("HIDE FROM BATTLES"), Icon::Eye(false), MapChoice::Do(Action::Maps(maps::Action::Toggle(entry.key.clone())))).unless(self.offers_blocked());
        }
        menu.rule();
        let installed = self.mods.get(&entry.layer).is_some();
        if installed {
            menu.add(n("MANAGE SOURCE IN MODS"), Icon::Goto, MapChoice::Do(Action::Maps(maps::Action::ManageSource(entry.layer.clone()))));
        }
        let path = if entry.path.is_file() { entry.path.parent().unwrap_or(&entry.path).to_path_buf() } else { entry.path.clone() };
        menu.add(n("SHOW SOURCE FILES"), Icon::Folder, MapChoice::Do(Action::OpenPath(path)));
        if entry.removable() && installed {
            menu.rule();
            let note = if entry.own { t("This map of yours goes to the Recycle Bin: put it back from there if you change your mind.") }
                else { t("The imported map pack goes to the Recycle Bin, with every map in it.") };
            menu.add(remove_label(entry), Icon::Remove, MapChoice::Do(Action::Maps(maps::Action::RemovePack(entry.layer.clone())))).danger().note(note).unless(self.removal_blocked_for(&entry.layer));
        }
    }

    /// Why no battle can start on `entry` now: what holds every start back ([`Self::no_start`]; a download, or a
    /// look through the maps, does not), then the map's own state.
    fn map_blocked(&self, entry: &Entry) -> Option<&'static str> {
        let mounted = entry.active && !entry.shadowed;
        self.no_start()
            .or_else(|| (mounted && entry.unreadable.is_some()).then(|| t(UNREADABLE)))
            .or_else(|| (!entry.available(&self.config.maps)).then(|| t(entry.status(&self.config.maps))))
    }

    /// Why `entry` cannot be opened in the editor now (which is the game's own).
    fn edit_blocked(&self, entry: &Entry) -> Option<&'static str> {
        self.no_start()
            .or_else(|| (!entry.active || entry.shadowed).then(|| t(entry.status(&self.config.maps))))
            .or_else(|| entry.unreadable.is_some().then(|| t(UNREADABLE)))
    }

    /// Why which maps are offered in battles stays as it is now: the game running has been told of it, and an
    /// import turns the maps it brings on as it ends.
    fn offers_blocked(&self) -> Option<&'static str> {
        if self.game_running() { Some(t("The game is running.")) }
            else if self.maps.importing() { Some(t("Wait for the map import to finish.")) }
            else { None }
    }

    /// What puts right why `entry` cannot be played, where it can be put right from here: its
    /// source turned on, it offered in battles again, its campaign opened, the version of it the
    /// game plays shown.
    fn map_fix(&self, entry: &Entry) -> Option<Fix> {
        let preferences = &self.config.maps;
        if !entry.active {
            // (Off, not on and held back by the load order: that is put right in Mods.)
            if self.config.mods.enabled.contains(&entry.layer) { return None; }
            let name = self.mods.get(&entry.layer).map(|source| crate::supcom::mod_name(&source.info.manifest).to_string())?;
            return Some(Fix { label: tf("TURN ON {name}", &[("name", &ta_ui::i18n::upper(&name))]), tip: tf("{name} is off: turn it on to play its maps.", &[("name", &name)]),
                action: Action::EnableMod(entry.layer.clone()), starts_game: false });
        }
        if entry.shadowed {
            let key = ta_config::maps::Maps::key(entry.replaced_by.as_deref()?, &entry.stem);
            return self.maps.catalogue.entries.iter().any(|other| other.key == key).then(|| Fix { label: t("SHOW THE VERSION PLAYED").into(),
                tip: t("The map of this name that battles use, from the source the game loads it from").into(), action: Action::Maps(maps::Action::Show(key)), starts_game: false });
        }
        if entry.unreadable.is_some() { return None; }
        if entry.campaign {
            return Some(Fix { label: t("OPEN THE CAMPAIGN").into(), tip: t("Play it as its mission: the game opens on its campaign's page").into(),
                action: Action::Maps(maps::Action::Campaign(entry.key.clone())), starts_game: true });
        }
        (entry.players >= 2 && !preferences.is_enabled(&entry.layer, &entry.stem)).then(|| Fix { label: t("OFFER IN BATTLES").into(),
            tip: t("Offer it again when you choose a map for a battle (this commander only)").into(), action: Action::Maps(maps::Action::Toggle(entry.key.clone())), starts_game: false })
    }

    /// Why `fix` cannot be done now: the game cannot start (for a campaign), or what is on or offered waits. (The
    /// version of it that is played can always be shown.)
    fn fix_blocked(&self, fix: &Fix) -> Option<&'static str> {
        if fix.starts_game { self.no_start() }
            else if matches!(fix.action, Action::Maps(maps::Action::Show(_))) { None }
            else { self.offers_blocked() }
    }

    /// The page's head: its name and how many maps it lists; its shelves, a press each; the filters, the order and
    /// the view, unfolded under it ([`Self::maps_filters`]); a die; the search; IMPORT MAPS…, and the rest of what is
    /// done to the library as a whole in the menu after it. With a map's `details` in the library's place (a narrow
    /// page), the way back to it in the name's. `wide`: they stand beside it. Where the keys went from the search,
    /// and whether the way back was taken.
    fn maps_head(&mut self, ui: &mut Ui, details: bool, wide: bool) -> (Option<head::Went>, bool) {
        let id = maps_head_id();
        let (shown, total) = (self.maps.visible(&self.config.maps).len(), self.maps.catalogue.entries.len());
        // What is done to the library as a whole.
        let mut menu = Menu::bare();
        // (Open whatever else is under way: the dialog says why an import cannot start.)
        menu.add(n("SUPREME COMMANDER…"), Icon::Planet, Action::SupcomOpen(crate::supcom::Tab::Maps)).note(t(crate::supcom::BUTTON_NOTE));
        menu.add(n("NEW MAP"), Icon::New, Action::Maps(maps::Action::New)).note(t("Open the map editor on a new map.")).unless(self.no_start());
        menu.rule();
        menu.add(n("RANDOM"), Icon::Dice, Action::Maps(maps::Action::Random)).keys("R").note(t("Choose one of these maps at random"))
            .unless((shown == 0).then(|| t("Nothing matches these filters.")));
        menu.add(n("RESCAN"), Icon::Again, Action::Maps(maps::Action::Rescan)).keys("F5").note(t("Look through your game, mods and map packs again"))
            .unless(self.maps.busy().then(|| t(if self.maps.importing() { "Wait for the map import to finish." } else { "Looking for installed maps…" })));
        // (An import says itself what goes on, on a line of its own: a look through is told by the count.)
        let looking = self.maps.status().filter(|_| !self.maps.importing()).map(t);
        let count = Count::of(shown, total, tf("{n} of {total} maps", &[("n", &shown), ("total", &total)])).working(looking);
        let (mut back, back_width) = (false, ta_ui::panel::back_button_width(ui, "ALL MAPS"));
        let mut draw_back = |ui: &mut Ui| back = ta_ui::panel::back_button(ui, "ALL MAPS").clicked();
        let lead = if details { head::Lead::Own { width: back_width, draw: &mut draw_back } }
            else { head::Lead::Title { title: n("MAPS"), about: n("Explore your installed worlds, manage battle maps and create your own."), count: Some(count) } };
        let set = self.maps_filters_set();
        let mut open = self.maps.filters_open.unwrap_or(false);
        let was_open = open;
        let shelf = self.maps_shelf();
        let mut chosen = shelf;
        let shortcuts = self.search_shortcuts_allowed(ui);
        let why_not = self.map_import_blocked();
        let asked = Head {
            id, beside: wide, lead, menu, list: None,
            choice: (!details).then_some(head::Choice { at: &mut chosen, names: &SHELVES }),
            search: (!details).then(|| head::Search { query: &mut self.maps.query, id: Id::new("map_library_search"), hint: t("Search maps…"), about: t("Search maps, worlds or sources…"), shortcuts, among: false }),
            filters: (!details).then_some(head::Filters { open: &mut open, set: &set }),
            dice: (!details).then(|| head::Die { label: n("RANDOM"), tip: t("Choose one of these maps at random") }),
            main: Some(head::Main { label: n("IMPORT MAPS…"), short: n("IMPORT…"), why_not, lit: false, on: false, adds: true,
                tip: t("Add maps from map archives (UFO, HPI, ZIP, 7z or RAR), one or several. You can also drop them on this page.") }),
        }.show(ui);
        if chosen != shelf { self.show_maps_shelf(chosen); }
        if open != was_open { self.maps.filters_open = Some(open); }
        if asked.main { self.push(Action::Maps(maps::Action::Browse)); }
        // R throws the die too (not while a field is typed in).
        let key = !details && shortcuts && !ui.ctx().text_edit_focused() && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::R));
        let thrown = matches!(asked.chosen, Some(Action::Maps(maps::Action::Random)));
        if key || thrown { head::throw(ui.ctx(), id); }
        if key || asked.dice { self.push(Action::Maps(maps::Action::Random)); }
        if let Some(action) = asked.chosen { self.push(action); }
        if details { ui.add_space(space::S - ui.spacing().item_spacing.y); } else { head::drawer(ui, id, open, |ui| self.maps_filters(ui, shown)); }
        (asked.went, back)
    }

    /// The one of [`SHELVES`] shown.
    fn maps_shelf(&self) -> usize {
        let maps = &self.maps;
        if maps.favourites { 3 } else if maps.filter == Filter::Campaign { 2 } else if !maps.source.is_empty() && self.reborn_source() == Some(maps.source.as_str()) { 1 } else { 0 }
    }

    /// Shows the shelf `at` of [`SHELVES`], as the filters narrow it.
    fn show_maps_shelf(&mut self, at: usize) {
        let source = if at == 1 { self.reborn_source().map(str::to_string) } else { None };
        let left = self.maps_shelf();
        let maps = &mut self.maps;
        maps.favourites = at == 3;
        if at == 2 { maps.filter = Filter::Campaign; } else if left == 2 { maps.filter = Filter::All; }
        if let Some(source) = source { maps.source = source; } else if left == 1 { maps.source.clear(); }
    }

    /// What TA Reborn's own maps are said to come from, among the library's sources.
    fn reborn_source(&self) -> Option<&str> { self.maps.catalogue.entries.iter().find(|entry| entry.reborn()).map(|entry| entry.source.as_str()) }

    /// The filters set, by name, for the head to count and to tell (the shelf shown is told by its button).
    fn maps_filters_set(&self) -> Vec<String> {
        let maps = &self.maps;
        let shelf = self.maps_shelf();
        let mut set = Vec::new();
        if maps.filter != Filter::All && shelf != 2 { set.push(FILTERS.iter().find(|(filter, _)| *filter == maps.filter).map_or("", |(_, name)| t(name)).to_string()); }
        if maps.players != Players::Any { set.push(tf("{n} players", &[("n", &players_named(maps.players))])); }
        if maps.size != Size::Any { set.push(size_named(maps.size).to_string()); }
        if !maps.world.is_empty() { set.push(td(&maps.world).to_string()); }
        if !maps.source.is_empty() && shelf != 1 { set.push(maps.source.clone()); }
        set
    }

    /// What the head's drawer holds, on one row where it fits on it: which maps, for how many players, how large,
    /// whose world, from where; in what order, as cards or a list; the filters all let go of at the row's end while
    /// any is set.
    fn maps_filters(&mut self, ui: &mut Ui, shown: usize) {
        const GAP: f32 = 8.0;
        let width = ui.available_width();
        let mut worlds: Vec<String> = self.maps.catalogue.entries.iter().map(|entry| entry.planet.clone()).filter(|planet| !planet.is_empty()).collect();
        worlds.sort_by_key(|world| (td(world).to_lowercase(), world.clone()));
        worlds.dedup();
        // (The sources by name: the game's own maps by where they come from, Core Contingency's
        // and Battle Tactics' apart from TA's.)
        let sources: Vec<String> = self.maps.catalogue.entries.iter().map(|entry| entry.source.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let states = FILTERS.map(|(filter, name)| (filter, t(name).to_string()));
        let players = [Players::Any, Players::Two, Players::Four, Players::Many].map(|players| (players, players_named(players).to_string()));
        let sizes = [Size::Any, Size::Small, Size::Medium, Size::Large, Size::Huge].map(|size| (size, size_named(size).to_string()));
        // (Worlds and sources by their place in the list, the first being all of them.)
        let numbered = |names: &[String]| -> Vec<(usize, String)> { std::iter::once((0, t("All").to_string())).chain(names.iter().cloned().enumerate().map(|(at, name)| (at + 1, name))).collect() };
        let (world_choices, source_choices) = (numbered(&worlds.iter().map(|world| td(world).to_string()).collect::<Vec<_>>()), numbered(&sources));
        let sorts = [Sort::Name, Sort::Players, Sort::Size, Sort::Recent, Sort::Source];
        let orders: Vec<(usize, String)> = [t("Name"), t("Players"), t("Size"), t("Last played"), t("Source")].into_iter().map(str::to_string).enumerate().collect();
        let wide = |ui: &Ui, label: &str, names: Vec<&String>| widgets::combo_width(ui, names.into_iter().map(|name| format!("{label}  {name}")), 84.0);
        let mut rooms = [
            wide(ui, t("SHOW"), states.iter().map(|(_, name)| name).collect()),
            wide(ui, t("PLAYERS"), players.iter().map(|(_, name)| name).collect()),
            wide(ui, t("SIZE"), sizes.iter().map(|(_, name)| name).collect()),
            wide(ui, t("WORLD"), world_choices.iter().map(|(_, name)| name).collect()).min(150.0),
            wide(ui, t("SOURCE"), source_choices.iter().map(|(_, name)| name).collect()).min(170.0),
            wide(ui, t("ORDER"), orders.iter().map(|(_, name)| name).collect()),
        ];
        let fixed = head::VIEW.x + CLEAR_ROOM + 7.0 * GAP;
        // (Over by a little: they give way alike, rather than the last of them on a row of its own.)
        let (wanted, spare) = (rooms.iter().sum::<f32>(), (width - fixed).floor());
        if wanted > spare && wanted * 0.8 <= spare {
            for room in &mut rooms { *room = (*room * spare / wanted).floor(); }
        }
        let mut tools: Vec<library::Tool> = rooms.iter().map(|room| library::Tool::new(*room).grow(library::Grow::Full)).collect();
        tools.push(library::Tool::new(head::VIEW.x));
        tools.push(library::Tool::new(CLEAR_ROOM).right());
        // (Not while the library itself says nothing matches: its CLEAR FILTERS is there.)
        let filtered = self.maps.filtered() && shown > 0;
        ui.spacing_mut().item_spacing.y = 6.0;
        library::toolbar(ui, &tools, GAP, |ui, at, room| match at {
            0 => { library::choice(ui, "map_state", room, t("SHOW"), &mut self.maps.filter, &states); }
            1 => { library::choice(ui, "map_players", room, t("PLAYERS"), &mut self.maps.players, &players); }
            2 => {
                library::choice(ui, "map_size", room, t("SIZE"), &mut self.maps.size, &sizes)
                    .hover_tip(t("By the longer side: small up to 8, medium up to 12, large up to 20, huge beyond."));
            }
            3 => {
                let mut world = worlds.iter().position(|world| *world == self.maps.world).map_or(0, |at| at + 1);
                if library::choice(ui, "map_world", room, t("WORLD"), &mut world, &world_choices).changed() {
                    self.maps.world = world.checked_sub(1).and_then(|at| worlds.get(at)).cloned().unwrap_or_default();
                }
            }
            4 => {
                let mut source = sources.iter().position(|name| *name == self.maps.source).map_or(0, |at| at + 1);
                if library::choice(ui, "map_source", room, t("SOURCE"), &mut source, &source_choices).changed() {
                    self.maps.source = source.checked_sub(1).and_then(|at| sources.get(at)).cloned().unwrap_or_default();
                }
            }
            5 => {
                let mut order = sorts.iter().position(|sort| *sort == self.maps.sort).unwrap_or(0);
                if library::choice(ui, "map_order", room, t("ORDER"), &mut order, &orders).changed() { self.maps.sort = sorts[order.min(sorts.len() - 1)]; }
            }
            6 => {
                let mut list = self.maps.view == View::List;
                head::view(ui, maps_head_id(), &mut list);
                self.maps.view = if list { View::List } else { View::Grid };
            }
            _ => {
                ui.allocate_ui_with_layout(vec2(room, widgets::CONTROL_HEIGHT), Layout::right_to_left(Align::Center), |ui| {
                    if filtered && widgets::mark_button(ui, widgets::Glyph::Close, CLEAR_ROOM, t("CLEAR FILTERS")).clicked() { self.maps.clear_filters(); }
                });
            }
        });
    }

    /// What an import is about, and what it or a look through came to (until dismissed); sources that could
    /// not be read.
    fn maps_feedback(&mut self, ui: &mut Ui) {
        if self.maps.importing() && let Some(status) = self.maps.status() {
            widgets::busy_line(ui, t(status));
            ui.add_space(space::XS);
        }
        if let Some((message, error)) = self.maps.feedback.clone() {
            ui.horizontal_top(|ui| {
                let link = widgets::galley(ui, RichText::new(t("DISMISS")).font(strong(11.5))).size().x + 16.0;
                ui.allocate_ui_with_layout(vec2((ui.available_width() - link).max(1.0), 0.0), Layout::top_down(Align::Min), |ui| {
                    super::wrapped(ui, &message, if error { RED } else { GREEN });
                });
                if widgets::text_link(ui, "DISMISS").clicked() { self.maps.feedback = None; }
            });
        }
        if !self.maps.catalogue.warnings.is_empty() {
            let count = self.maps.catalogue.warnings.len();
            let heading = if count == 1 { t("A map source needs attention").to_string() } else { tf("{n} map sources need attention", &[("n", &count)]) };
            ui.collapsing(heading, |ui| {
                for warning in &self.maps.catalogue.warnings { super::wrapped(ui, warning, WARN); }
            });
        }
    }

    /// The maps on show in `room`, on their screen, as cards or as the rows of a list.
    fn map_library(&mut self, ui: &mut Ui, visible: &[usize], room: Rect) {
        let screen = screen::of(ui.ctx(), room);
        let view = self.maps.view;
        let layout = |counts: &[usize]| library::bays(&screen, counts, |width| map_layout(view, screen.weight, width));
        // (Still being looked through: the cards to come, not a word that there are none.)
        if visible.is_empty() && self.maps.catalogue.entries.is_empty() && (self.maps.busy() || self.maps.loaded_for.is_none()) {
            library::skeleton(ui, &screen, layout(&[200]), card_words(screen.weight));
            return;
        }
        if visible.is_empty() {
            // (As the other libraries say it: what was asked for, then CLEAR FILTERS under it.)
            let query = self.maps.query.trim().to_string();
            let none = self.maps.catalogue.entries.is_empty();
            let no_favourites = self.maps.favourites && query.is_empty() && self.config.maps.favourites.is_empty();
            let (mark, words) = if none { (library::Empty::Collection, t("Install your Total Annihilation data or import a map archive to begin.").to_string()) }
                else if no_favourites { (library::Empty::Favourites, t("You have no favourite maps yet: star one (or press F on it) to keep it here, at the top of the library.").to_string()) }
                else if query.is_empty() { (library::Empty::Search, t("Nothing matches these filters.").to_string()) }
                else { (library::Empty::Search, tf("Nothing matches “{search}”.", &[("search", &query)])) };
            let (filtered, why) = (self.maps.filtered(), self.map_import_blocked());
            let clear = library::nothing_in(ui, &screen, mark, &words, filtered, |ui| {
                // (With no maps at all, what brings some: the header's IMPORT MAPS… again.)
                if none && ui.add_enabled(why.is_none(), ActionButton::primary("IMPORT MAPS…").height(widgets::CONTROL_HEIGHT))
                    .hover_tip(t("Add maps from map archives (UFO, HPI, ZIP, 7z or RAR), one or several. You can also drop them on this page."))
                    .disabled_tip(why.unwrap_or_default()).clicked() {
                    self.push(Action::Maps(maps::Action::Browse));
                }
            });
            if clear { self.maps.clear_filters(); }
            return;
        }
        let reveal = self.maps.take_selection_to_reveal().and_then(|key| visible.iter().position(|index| self.maps.catalogue.entries[*index].key == key));
        // The favourites first, then TA Reborn's own maps, then the rest for battles, the
        // campaigns' missions last (`visible`'s order).
        let [favourites, reborn, others, missions] = self.maps.groups(visible, &self.config.maps);
        let sections = [
            Section { title: n("YOUR FAVOURITES"), note: None, count: favourites, star: true, tally: &[] },
            Section { title: n("TA REBORN MAPS"), note: Some(n("Made for TA Reborn, fair from every start")), count: reborn, star: false, tally: &[] },
            Section { title: n("MORE MAPS"), note: None, count: others, star: false, tally: &[] },
            Section { title: n("CAMPAIGN MISSIONS"), note: Some(n("Played through their campaigns")), count: missions, star: false, tally: &[] },
        ];
        let layout = layout(&[favourites, reborn, others, missions]);
        let well = layout.card.y - card_words(screen.weight);
        // (A heading says of its maps what a card's ribbon would.)
        let headed = [favourites, reborn, others, missions].into_iter().filter(|count| *count > 0).count() > 1;
        let mut chosen = None;
        let mut opened = false;
        let mut focused = None;
        let mut starred = None;
        let mut asked = None;
        let (mut to_battle, mut played) = (false, None);
        library::sections(ui, Id::new("map_library_grid"), &screen, &sections, layout, reveal, |ui, at, rect| {
            let index = visible[at];
            let (picture, failed) = self.maps.thumb(index);
            let entry = &self.maps.catalogue.entries[index];
            let preferences = &self.config.maps;
            let size = self.maps.size_of(entry);
            let facts = map_line(entry, size);
            let status = t(entry.status(preferences));
            let favourite = preferences.is_favourite(&entry.stem);
            let spoken = format!("{}, {facts}, {status}", entry.title);
            // (A wide list's rows: the facts in columns lined up down the list, the map's own
            // words under its name.)
            let players = if entry.players >= 2 { tf("{n} players", &[("n", &entry.players)]) } else { t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string() };
            let cells = size.map(|(w, h)| format!("{w} × {h}")).unwrap_or_default();
            let columns = [
                library::Column { text: &players, width: 104.0 },
                library::Column { text: &cells, width: 82.0 },
                library::Column { text: td(&entry.planet), width: 150.0 },
                library::Column { text: &entry.source, width: 190.0 },
            ];
            let wide = view == View::List && library::shows_columns(rect.width(), 1.3, &columns);
            let detail = if wide && !entry.blurb.is_empty() { of_map(&entry.blurb) } else { facts.clone() };
            // (On a card the star is its own button, over the picture. A lamp only for what is wrong with a map; one
            // that is out of the way, hidden or off, is dim.)
            let fault = [RED];
            let card = Card { title: &entry.title, detail: &detail, lamps: if lamp(entry, preferences) == RED { &fault } else { &[] },
                star: favourite && view == View::List, selected: entry.key == self.maps.selected, spoken: &spoken,
                dim: !entry.available(preferences) && !(entry.campaign && entry.active && !entry.shadowed),
                ribbon: entry.ribbon().filter(|_| !headed || at < favourites), ..Default::default() };
            let id = map_card_id(&entry.key);
            let paint = |ui: &Ui, frame: Rect| library::picture(ui, frame, picture.as_ref(), failed);
            let response = match view {
                View::Grid => library::card(ui, id, rect, well, card, paint),
                View::List => library::picture_row_columns(ui, id, rect, 1.3, card, &columns, paint),
            };
            if view == View::Grid && favourite_star(ui, id, rect.with_max_y(rect.min.y + well), favourite, response.hovered()) {
                starred = Some(entry.key.clone());
            }
            if let Some((at, keys)) = menu::asked(ui, &response) {
                asked = Some((entry.key.clone(), at, keys.then_some(response.id)));
            }
            if response.clicked() { chosen = Some(entry.key.clone()); opened = true; }
            if response.double_clicked() { played = Some(entry.key.clone()); }
            if response.has_focus() {
                // (egui moves the keys between cards at the end of a frame and reports no
                // gained focus for it: the card that has them is followed instead.)
                if self.maps.focused.as_ref() != Some(&entry.key) { response.scroll_to_me(None); }
                focused = Some(entry.key.clone());
                // (Enter goes on to the map's battle: its button has the keys next, and a second Enter fights it.)
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) { (opened, to_battle) = (true, true); }
            }
            response.hover_tip(format!("{}\n{} · {status}", entry.title, entry.source))
        });
        if focused != self.maps.focused {
            if let Some(key) = &focused { self.maps.selected = key.clone(); }
            self.maps.focused = focused;
        }
        if let Some(key) = chosen { self.maps.selected = key; }
        if opened { self.maps.details_open = true; }
        if to_battle { self.maps.to_battle = true; }
        // A double click plays it, where its details beside the library say QUICK BATTLE.
        if let Some(key) = played {
            let ready = self.maps.catalogue.entries.iter().find(|entry| entry.key == key).is_some_and(|entry| self.map_blocked(entry).is_none() && self.map_fix(entry).is_none());
            if ready { self.push(Action::Maps(maps::Action::Play(key))); }
        }
        if let Some(key) = starred { self.push(Action::Maps(maps::Action::Favourite(key))); }
        // A right-click (or Shift+F10) chooses the map and opens what can be done with it.
        if let Some((key, at, from)) = asked {
            self.maps.selected = key.clone();
            menu::open(ui.ctx(), map_menu_id(), &key, at, from);
        }
    }

    /// The chosen map as it `stand`s: its land in relief, its name on it; what it is, what its ground is like, and its
    /// own words; under them its battle, and quieter the game's skirmish page, its star and the menu of all else.
    /// `alone`: it has taken the library's place on a narrow page.
    fn map_details(&mut self, ui: &mut Ui, stand: &Stand, alone: bool) {
        let Some(entry) = self.maps.catalogue.entries.iter().find(|entry| entry.key == self.maps.selected).cloned() else {
            // (An unlit screen, and no word on it beside a library that shows none: that says why.)
            let some = !self.maps.visible(&self.config.maps).is_empty();
            screen::unlit(ui, &stand.screen, some.then(|| t("Choose a map to see it here.")));
            return;
        };
        let (picture, failed) = self.maps.details_picture();
        // (Its card's small one till it is there: going from one map to the next leaves no hole.)
        let picture = picture.or_else(|| self.maps.thumbs.get(&entry.picture));
        let cells = self.maps.details.size(&entry.picture).or_else(|| self.maps.thumbs.size(&entry.picture));
        let (id, offset) = (Id::new(("map_details", &entry.key)), self.capture_scroll);
        // (What is drawn there is two parts of the page: its land, then the words.)
        let this = std::cell::RefCell::new(&mut *self);
        let land = |ui: &mut Ui, rect: Rect| this.borrow_mut().map_table(ui, &entry, picture.as_ref(), failed, cells, rect);
        let words = |ui: &mut Ui| {
            let this = &mut *this.borrow_mut();
            if let Some((main, rest)) = stand.among(ui) {
                this.map_actions(ui, &entry, main, rest, None, alone);
                ui.add_space(space::XS);
            }
            this.map_words(ui, &entry, cells);
        };
        stand.show(ui, id, offset, land, words);
        if let Some((main, rest)) = stand.hung { self.map_actions(ui, &entry, main, rest, Some(stand.screen), alone); }
    }

    /// The map itself in `rect`, a part of its screen's glass: its land on the war room's table, its name on it.
    fn map_table(&mut self, ui: &mut Ui, entry: &Entry, picture: Option<&TextureHandle>, failed: bool, cells: Option<(u32, u32)>, rect: Rect) {
        // (The ground its flat picture shows: the minimap's window, as the game's own pickers place the start
        // positions on it.)
        let area = cells.map(|(w, h)| {
            let (ww, wh) = ta_formats::tnt::minimap_window(w, h);
            ((ww.min(w) * 16) as f32, (wh.min(h) * 16) as f32)
        });
        let weight = screen::weight(ui.ctx());
        let (inset, foot) = (by(weight, 10.0, 16.0), by(weight, 11.0, 18.0));
        let title = upper_name(&entry.title);
        let name = widgets::fitted_galley(ui, |size| RichText::new(&title).font(display(size)), by(weight, 23.0, 34.0), (rect.width() - 2.0 * inset - 6.0).max(1.0), 0.55);
        // (The land stands clear of its name.)
        let band = (name.size().y * 0.62 + foot).round();
        self.map_on_table(ui, entry, super::table::Flat { texture: picture, failed, area }, rect, band);
        let at = screen::standing_on(&name, rect.min.x + inset, rect.max.y - foot);
        let label = ui.interact(Rect::from_min_size(at, name.size()), Id::new("map_details_name"), Sense::hover());
        label.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &entry.title));
        ta_ui::metal::embossed(ui.painter(), at, name, TEXT_BRIGHT);
    }

    /// All that is said of a map under its land (or beside it): why there is no battle on it now, how large it is and
    /// for how many, what its ground is like, its own words; where it comes from.
    fn map_words(&mut self, ui: &mut Ui, entry: &Entry, cells: Option<(u32, u32)>) {
        // (A button held back says why in its tip; why battles cannot start at all is said here.)
        if let Some(why) = self.no_start() { super::wrapped(ui, why, STEEL); }
        self.map_state(ui, entry);
        let size = cells.map(maps::units).or(entry.typed).map(|(w, h)| format!("{w} × {h}")).unwrap_or_else(|| entry.size.clone());
        let players = match entry.players {
            0 | 1 => t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string(),
            2 => "2".to_string(),
            most => tf("Up to {n}", &[("n", &most)]),
        };
        let mut facts = Vec::new();
        if !size.is_empty() { facts.push(Fact::new(n("SIZE"), size)); }
        facts.push(Fact::new(n("PLAYERS"), players));
        // (As the game's skirmish page tells them.)
        facts.extend(ta_ui::screen::climate((entry.min_wind / 100.0, entry.max_wind / 100.0), entry.tidal, entry.gravity));
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
        library::facts(ui, &facts);
        ui.spacing_mut().item_spacing.y = gap;
        ui.add_space(space::S);
        if !entry.blurb.is_empty() { super::wrapped(ui, &of_map(&entry.blurb), TEXT); }
        self.map_marks(ui, entry);
        ui.add_space(space::XS);
        let mut facts = Vec::new();
        if !entry.planet.is_empty() { facts.push(Fact::new(n("WORLD"), td(&entry.planet))); }
        facts.push(Fact::new(n("SOURCE"), entry.source.clone()));
        ui.spacing_mut().item_spacing.y = 0.0;
        library::facts(ui, &facts);
        ui.spacing_mut().item_spacing.y = gap;
    }

    /// How a map stands that is not simply there to be played, and why.
    fn map_state(&mut self, ui: &mut Ui, entry: &Entry) {
        let preferences = &self.config.maps;
        if entry.available(preferences) { return; }
        widgets::pill(ui, entry.status(preferences), lamp(entry, preferences));
        if let Some(why) = &entry.unreadable {
            super::wrapped(ui, &tf("This map's terrain could not be read: {why}", &[("why", why)]), RED);
        }
        self.map_notes(ui, entry);
        ui.add_space(space::XS);
    }

    /// What sets a map apart, as tags on one line, what each means under the pointer: made for TA Reborn, made from
    /// one of Supreme Commander's, an acid sea, lava. Nothing for a map there is nothing to say of.
    fn map_marks(&self, ui: &mut Ui, entry: &Entry) {
        let supcom = entry.origin == ta_data::map::Origin::SupremeCommander;
        if !entry.reborn() && !supcom && entry.water_damage <= 0.0 && !entry.lava { return; }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if entry.reborn() {
                widgets::tag(ui, n("TA REBORN MAP"), CREAM_BRIGHT).hover_tip(t("Built for TA Reborn: optimised for its engine and balanced for every start. The best maps to play."));
            }
            if supcom {
                widgets::tag(ui, n("SUPREME COMMANDER MAP"), STEEL).hover_tip(t("Made from a map of Supreme Commander: Forged Alliance, from your own copy of the game: its land, cliffs, forests, rocks, metal deposits and starts."));
            }
            if entry.water_damage > 0.0 { widgets::tag_words(ui, &tf("ACID SEA · {n} DAMAGE A SECOND", &[("n", &format!("{:.0}", entry.water_damage))]), RED); }
            if entry.lava { widgets::tag(ui, n("LAVA WORLD"), WARN); }
        });
    }

    /// What can be done with the map: in `main` QUICK BATTLE (its ▾ joined to it), or in its place what puts right why
    /// the map cannot be played; in `rest` SET UP SKIRMISH (EDIT MAP too, on one of the player's own; alone where no
    /// battle can be had on it), its star, and the menu of all else. Why battles cannot start (no game found, a battle
    /// under way) is said with the map's facts, not only in their tips. `over`: the screen they hang under, where they do.
    /// `alone`: the map has only just taken the library's place, and the second click of the double click on its
    /// card there starts nothing here.
    fn map_actions(&mut self, ui: &mut Ui, entry: &Entry, main: Rect, rest: Rect, over: Option<Screen>, alone: bool) {
        let options = self.maps.take_quick_battle();
        let fresh = library::clicked_early(ui.ctx(), alone && ta_ui::fresh::just_up(ui.ctx(), Id::new("map_details_alone")));
        let why = self.map_blocked(entry);
        // (The keys come only where they are sent to it now: a map chosen later takes them nowhere.)
        let to_battle = std::mem::take(&mut self.maps.to_battle);
        let fix = self.map_fix(entry);
        if let Some(fix) = &fix {
            let blocked = self.fix_blocked(fix);
            screen::placed(ui, Id::new("map_main"), main, |ui| {
                let button = ui.add_enabled(blocked.is_none(), ActionButton::primary(&fix.label).great(false).size(main.width(), main.height()).answers(fresh));
                if to_battle && blocked.is_none() { button.request_focus(); }
                if button.hover_tip(&fix.tip).disabled_tip(blocked.unwrap_or_default()).clicked() { self.push(fix.action.clone()); }
            });
        } else {
            self.quick_battle_button(ui, entry, why, main, over, options, to_battle, fresh);
        }
        let weight = screen::weight(ui.ctx());
        let (tall, gap) = (rest.height(), screen::between(weight));
        let square = (tall + 4.0).round();
        let wide = |label: &str| ActionButton::secondary(label).height(tall).width_in(ui).ceil();
        let edit = wide(edit_label(entry));
        let both = fix.is_none() && entry.own && wide("SET UP SKIRMISH") + edit + 2.0 * square + 3.0 * gap <= rest.width();
        let places = if both { screen::joined(ui, rest, &[edit, square, square]) } else { screen::joined(ui, rest, &[square, square]) };
        // (In a word where the whole of it would be set small, or not fit.)
        let label = if wide("SET UP SKIRMISH") * 0.85 <= places[0].width() { n("SET UP SKIRMISH") } else { n("SKIRMISH") };
        if fix.is_none() {
            screen::placed(ui, Id::new("map_setup"), places[0], |ui| {
                let setup = ui.add_enabled(why.is_none(), ActionButton::secondary(label).size(places[0].width(), tall).answers(fresh));
                let setup = match why { Some(why) => setup.disabled_tip(why), None => setup.hover_tip(t("Choose the players, teams and rules on the game's skirmish page, with this map chosen")) };
                if setup.clicked() { self.push(Action::Maps(maps::Action::Skirmish(entry.key.clone()))); }
            });
        }
        if both || fix.is_some() {
            let at = places[usize::from(both)];
            let why = self.edit_blocked(entry);
            screen::placed(ui, Id::new("map_edit"), at, |ui| {
                let edit = ui.add_enabled(why.is_none(), ActionButton::secondary(edit_label(entry)).size(at.width(), tall));
                let tip = if entry.own { t("Open this map of yours in the map editor: saving it saves over it") } else { t("Open a copy of this map in the map editor") };
                if edit.hover_tip(tip).disabled_tip(why.unwrap_or_default()).clicked() { self.push(Action::Maps(maps::Action::Edit(entry.key.clone()))); }
            });
        }
        let [star, more] = [places[places.len() - 2], places[places.len() - 1]];
        screen::placed(ui, Id::new("map_star"), star, |ui| {
            let mut favourite = self.config.maps.is_favourite(&entry.stem);
            let label = t(if favourite { "Remove from favourites" } else { "Add to favourites" });
            if library::star_button_sized(ui, &mut favourite, label, star.size()).hover_tip(format!("{label} (F)")).changed() {
                self.push(Action::Maps(maps::Action::Favourite(entry.key.clone())));
            }
        });
        screen::placed(ui, Id::new("map_more"), more, |ui| head::more_menu(ui, map_more_id(), &entry.key, &entry.title, more.size(), t("Edit it, hide it, find its files")));
    }

    /// QUICK BATTLE and its ▾ (the opponents, their difficulty and bonus, SURPRISE ME), joined side by
    /// side across `at`, under the screen `over` it where there is one; its `options` opened now, where they were asked for
    /// with the map (the Play page's map of the day). `to_battle`: the keys are sent to it; `fresh`: it has only
    /// just come up under the pointer.
    #[allow(clippy::too_many_arguments)]
    fn quick_battle_button(&mut self, ui: &mut Ui, entry: &Entry, why: Option<&str>, at: Rect, over: Option<Screen>, options: bool, to_battle: bool, fresh: bool) {
        let row = at;
        let places = screen::joined(ui, at, &[(at.height() * 0.76).round().max(32.0)]);
        let (at, side) = (places[0], places[1]);
        let play = screen::placed(ui, Id::new("map_main"), at, |ui| {
            // (An Enter still held down since the search, or the card, is not its answer.)
            let play = ui.add_enabled(why.is_none(), ActionButton::primary("QUICK BATTLE").great(true).size(at.width(), at.height()).answers(fresh));
            // (Held back it takes no keys: they stay where they are.)
            if to_battle && why.is_none() { play.request_focus(); }
            let play = match why { Some(why) => play.disabled_tip(why), None => play.hover_tip(self.quick_battle_tip(entry.players)) };
            if play.clicked() { self.push(Action::Maps(maps::Action::Play(entry.key.clone()))); }
            play
        });
        screen::placed(ui, Id::new("map_main_more"), side, |ui| {
            // (Held back with QUICK BATTLE: its options are that battle's.)
            let more = widgets::glyph_button(ui, widgets::Glyph::Down, side.size(), widgets::Tone::Secondary, why.is_none());
            ui.ctx().accesskit_node_builder(more.id, |node| node.set_label(t("Quick battle options")));
            let more = match why { Some(why) => more.disabled_tip(why), None => more.hover_tip(t("Opponents, difficulty and bonus, and SURPRISE ME")) };
            if options && why.is_none() {
                egui::Popup::open_id(ui.ctx(), quick_battle_menu_id());
                // (With the keys or a pad, Enter or A then fights it.)
                if crate::pad::keys_in_use(ui.ctx()) { play.request_focus(); }
            }
            // They come up on the foot of the screen over the button, conduit on conduit; of a button that hangs under none, by it.
            let reach = steel::reach(screen::weight(ui.ctx()));
            let (by_it, most) = match over {
                Some(screen) => (Rect::from_min_size(pos2(row.min.x - reach, screen.path.max.y + reach), Vec2::ZERO), screen.path.height()),
                None => (row.expand2(vec2(reach, 3.0)), (ui.ctx().content_rect().height() - 2.0 * reach - 16.0).max(1.0)),
            };
            const BELOW: [egui::RectAlign; 1] = [egui::RectAlign::BOTTOM_START];
            egui::Popup::menu(&more).id(quick_battle_menu_id()).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .anchor(egui::PopupAnchor::ParentRect(by_it)).align(egui::RectAlign::TOP_START).align_alternatives(if over.is_some() { &[] } else { &BELOW })
                .frame(egui::Frame::NONE)
                .show(|ui| self.quick_battle_panel(ui, row.width(), most, over.is_some(), entry.players));
        });
    }

    /// QUICK BATTLE's tip: who fights whom on a map of `starts` start positions (their
    /// difficulty with their bonus, where they have one, as a battle's players are named).
    pub(super) fn quick_battle_tip(&self, starts: usize) -> String {
        let quick = &self.config.maps.quick_battle;
        let side = t(self.allegiance().label());
        let level = t(difficulty_name(quick.level()));
        let level = match quick.bonus() {
            0 => level.to_string(),
            bonus => tf("{level} {bonus}", &[("level", &level), ("bonus", &t(bonus_name(bonus)))]),
        };
        match quick.opponents_on(starts) {
            1 => tf("You ({side}) against a computer player ({level}) on this map, each starting where chance puts you", &[("side", &side), ("level", &level)]),
            count => tf("You ({side}) against {n} computer players ({level}) allied on this map, each starting where chance puts you", &[("side", &side), ("n", &count), ("level", &level)]),
        }
    }

    /// The ▾'s options on a screen of their own, `wide` from conduit to conduit and no taller than `most` (longer, they are
    /// scrolled); SURPRISE ME in the bay at its foot. Where it lies on another screen (`over`, that tall) it covers that one
    /// whole rather than leave a strip of it, what it has over shared out between its choices.
    fn quick_battle_panel(&mut self, ui: &mut Ui, wide: f32, most: f32, over: bool, starts: usize) {
        let weight = screen::weight(ui.ctx());
        let (reach, half, bar) = (steel::reach(weight), steel::half(weight), steel::rib_half(weight));
        let (around, tall) = (by(weight, 8.0, 14.0).round(), by(weight, 30.0, 36.0).round());
        let from = ui.max_rect().min + Vec2::splat(reach);
        let behind = ui.painter().add(egui::Shape::Noop);
        // (Its words stand as far in as those of the screen it lies on.)
        let across = { let screen = Screen { path: Rect::from_min_size(from, Vec2::splat(wide)), weight }; screen.view().x_range().shrink(screen.inset()) };
        let top = from.y + half + around;
        let foot = bar + around + tall + around + half;
        let room = (most - (top - from.y) - around - bar - foot).max(60.0);
        let mut own = ui.new_child(UiBuilder::new().id_salt("quick_battle").max_rect(Rect::from_x_y_ranges(across, top..=top + room)).layout(Layout::top_down(Align::Min)));
        let area = egui::ScrollArea::vertical().id_salt("quick_battle_options").max_height(room).min_scrolled_height(0.0).auto_shrink([false, true]);
        // (As the last frame found it.)
        let apart_id = Id::new("quick_battle_apart");
        let apart = ui.data(|data| data.get_temp::<f32>(apart_id)).unwrap_or(0.0);
        ta_ui::scroll::show(&mut own, area, ta_ui::scroll::Behind::Sheet, |ui| self.quick_battle_options(ui, starts, apart));
        let mut split = (own.min_rect().bottom() + around + bar).round();
        let left = from.y + most - split - foot + 3.0 * apart;
        let covers = over && left < most * 0.25;
        let share = if covers { (left / 3.0).floor().max(0.0) } else { 0.0 };
        if share != apart {
            ui.data_mut(|data| data.insert_temp(apart_id, share));
            ui.ctx().request_discard("the quick battle's choices shared out");
        }
        if covers { split = split.max(from.y + most - foot); }
        let path = Rect::from_min_max(from, pos2(from.x + wide, split + foot));
        let button = Rect::from_x_y_ranges(across, split + bar + around..=split + bar + around + tall);
        let why = self.no_start();
        let surprise = screen::placed(ui, Id::new("quick_battle_surprise"), button, |ui| {
            ui.add_enabled(why.is_none(), ActionButton::secondary("SURPRISE ME").size(button.width(), button.height()))
                .hover_tip(t("A quick battle on a random map: one of your favourites, if you have any"))
                .disabled_tip(why.unwrap_or_default()).clicked()
        });
        if surprise {
            self.push(Action::Maps(maps::Action::Surprise));
            ui.close();
        }
        ui.allocate_rect(path.expand(reach), Sense::hover());
        let mut glass = Works::new(ui.ctx(), weight);
        glass.of(path.expand(reach)).pane(path, PANEL);
        ui.painter().set(behind, glass.done());
        Screen { path, weight }.bolted(ui, |works| works.divider_across(split, path.min.x, path.max.x));
    }

    /// The opponents (as many as a map of `starts` start positions has room for), their difficulty and their bonus, kept for
    /// this commander: each a row of plates across the whole of `ui`, `apart` more than usual over each.
    fn quick_battle_options(&mut self, ui: &mut Ui, starts: usize, apart: f32) {
        let weight = screen::weight(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;
        let caption = |ui: &mut Ui, words: &str| {
            ui.add_space(by(weight, 6.0, 11.0) + apart);
            let caption = ui.label(widgets::caption(words));
            ui.add_space(by(weight, 3.0, 5.0));
            caption.id
        };
        let side = t(self.allegiance().label());
        widgets::pretty_label(ui, RichText::new(tf("You play {side}, your commander's side.", &[("side", &side)])).color(TEXT));
        let named = caption(ui, "OPPONENTS");
        let most = starts.saturating_sub(1).clamp(1, 9);
        if most == 1 {
            // (No choice to make: said, the choice kept for maps with room for more.)
            ui.add(egui::Label::new(RichText::new(t("One: this map has room for no more.")).color(STEEL)).wrap());
        } else {
            let mut opponents = self.config.maps.quick_battle.opponents_on(starts);
            if widgets::segmented_count(ui, &mut opponents, most).labelled_by(named).hover_tip(t("Computer players, allied against you (as many as this map has room for)")).changed() {
                self.config.maps.quick_battle.opponents = opponents as u8;
            }
        }
        let named = caption(ui, "DIFFICULTY");
        let mut level = self.config.maps.quick_battle.level();
        if widgets::segmented_fill(ui, &mut level, &[("easy", "EASY"), ("normal", "NORMAL"), ("hard", "HARD")]).labelled_by(named).changed() {
            self.config.maps.quick_battle.difficulty = level.to_string();
        }
        // (Their bonus, as the skirmish page gives each computer player one: every opponent's.)
        let named = caption(ui, "BONUS");
        let mut bonus = self.config.maps.quick_battle.bonus();
        let options = ta_config::maps::BONUSES.map(|percent| (percent, bonus_name(percent)));
        if widgets::segmented_fill(ui, &mut bonus, &options).labelled_by(named).hover_tip(t("Extra income and build power for the computer players, for a harder fight: they make this much more metal and energy, from their buildings and from what they reclaim, and their builders and factories build this much faster, at the same prices. Their storage and their units' health, speed and weapons are unchanged. A bonus is shown with the battle's results and statistics and in its saved games and replays.")).changed() {
            self.config.maps.quick_battle.bonus = bonus;
        }
        ui.add_space(by(weight, 4.0, 7.0));
        widgets::pretty_label(ui, RichText::new(t("Kept for this commander's quick battles.")).small().color(STEEL));
    }

    /// Why a map is not simply there to be played, in words, with the way to what keeps it from it.
    fn map_notes(&mut self, ui: &mut Ui, entry: &Entry) {
        if entry.shadowed {
            super::wrapped(ui, &self.override_note(entry), WARN);
            // (The mod whose version is played, where one is: what can be turned off.)
            let replacing = entry.replaced_by.as_deref().and_then(|layer| self.mods.get(layer).map(|source| (layer.to_string(), crate::supcom::mod_name(&source.info.manifest).to_string())));
            if let Some((layer, name)) = &replacing
                && widgets::text_link(ui, &tf("MANAGE {name} IN MODS", &[("name", &ta_ui::i18n::upper(name))])).clicked() {
                self.push(Action::Maps(maps::Action::ManageSource(layer.clone())));
            }
        } else if !entry.active && self.config.mods.enabled.contains(&entry.layer) {
            super::wrapped(ui, t("This map's mod or map pack is on, but the mods that are on cannot be loaded together: the LOAD ORDER on the Mods page says why."), WARN);
        } else if !entry.active {
            super::wrapped(ui, t("This map belongs to a mod or map pack that is off. Turn it on to play or edit the map."), WARN);
        } else if entry.campaign {
            super::wrapped(ui, t("Play this map through its campaign. You can open a copy in the editor."), STEEL);
        }
    }

    /// Why an overridden map is not the one played, by the source whose map of its name is, and
    /// what would play this one: that source off, or (both mods) this one loaded after it.
    fn override_note(&self, entry: &Entry) -> String {
        let winner = entry.replaced_by.as_deref().unwrap_or_default();
        let name_of = |layer: &str| -> String {
            match self.mods.get(layer) {
                Some(source) => crate::supcom::mod_name(&source.info.manifest).to_string(),
                None if layer == ta_vfs::BUILTIN_LAYER => t("TA Reborn").to_string(),
                None => t("Total Annihilation").to_string(),
            }
        };
        let (by, this) = (name_of(winner), name_of(&entry.layer));
        match (self.mods.get(winner).is_some(), self.mods.get(&entry.layer).is_some()) {
            (true, true) => tf("{mod} has a map of this name too, and loads after {source}: battles use its version. To play this one, load {source} after it in the LOAD ORDER, or turn {mod} off.", &[("mod", &by), ("source", &this)]),
            (true, false) => tf("{mod} has a map of this name too: battles use its version while it is on. Turn {mod} off to play this one.", &[("mod", &by)]),
            _ => tf("{mod} has a map of this name too: battles use its version.", &[("mod", &by)]),
        }
    }
}

/// A card's favourite star on its `picture`'s corner (on a favourite's always, on the others' under
/// the pointer): whether it was clicked (a double click counts once: where only the favourites are
/// listed, its second would be on the next card's). The mouse's alone: the keys have F on the card,
/// its menu and the details' star, and go from card to card.
fn favourite_star(ui: &mut Ui, card: Id, picture: Rect, favourite: bool, hovered: bool) -> bool {
    let spot = Rect::from_center_size(pos2(picture.right() - 21.0, picture.top() + 21.0), vec2(28.0, 28.0));
    let response = ui.interact(spot, card.with("star"), Sense::CLICK);
    let label = t(if favourite { "Remove from favourites" } else { "Add to favourites" });
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, favourite, label));
    let hot = response.hovered();
    if (favourite || hovered || hot) && ui.is_rect_visible(spot) {
        let (painter, c) = (ui.painter(), spot.center());
        // (Straight on the picture, whatever that is: a dark star under it.)
        library::star(painter, c + vec2(0.5, 1.0), if hot { 11.0 } else { 10.0 }, Color32::from_black_alpha(215));
        library::star(painter, c, if hot { 7.8 } else { 7.0 }, if favourite || hot { CREAM_BRIGHT } else { STEEL });
    }
    let clicked = response.clicked() && !response.double_clicked();
    if clicked { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(format!("{label} (F)"));
    clicked
}

/// A card's line under its name: how large the map is, and for how many; first, where another source has a map of its
/// name, where it comes from.
fn map_line(entry: &Entry, size: Option<(u32, u32)>) -> String {
    let size = size.map(|(w, h)| format!("{w} × {h}")).unwrap_or_else(|| entry.size.clone());
    let line = match entry.players {
        0 | 1 if size.is_empty() => t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string(),
        0 | 1 if entry.campaign => tf("{size}, a campaign's mission", &[("size", &size)]),
        0 | 1 => tf("{size}, for the editor only", &[("size", &size)]),
        most if size.is_empty() => tf("{n} players", &[("n", &most)]),
        2 => tf("{size}, {n} players", &[("size", &size), ("n", &2)]),
        most => tf("{size}, up to {n} players", &[("size", &size), ("n", &most)]),
    };
    if entry.namesake { format!("{} · {line}", entry.source) } else { line }
}

/// A map's line in a menu's head and among what a search finds: players, size and world; first, where another source
/// has a map of its name, where it comes from.
pub(super) fn map_detail(entry: &Entry, size: Option<(u32, u32)>) -> String {
    let facts = map_facts(entry, size);
    if entry.namesake { format!("{} · {facts}", entry.source) } else { facts }
}

/// What a map is, in a line: players, size and world.
fn map_facts(entry: &Entry, size: Option<(u32, u32)>) -> String {
    let mut parts = Vec::new();
    if entry.players >= 2 { parts.push(tf("{n} players", &[("n", &entry.players)])); }
    else { parts.push(t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string()); }
    if let Some((w, h)) = size { parts.push(format!("{w} × {h}")); } else if !entry.size.is_empty() { parts.push(entry.size.clone()); }
    if !entry.planet.is_empty() { parts.push(td(&entry.planet).to_string()); }
    parts.join(" · ")
}

/// The lamp of a map's state: playable, its terrain unreadable, a campaign's, deactivated by you,
/// or out of reach.
fn lamp(entry: &Entry, preferences: &ta_config::maps::Maps) -> Color32 {
    if entry.available(preferences) { GREEN }
    else if entry.unreadable.is_some() && entry.active && !entry.shadowed { RED }
    else if entry.campaign { SKY }
    else if entry.active && !entry.shadowed && entry.players >= 2 { CREAM }
    else { STEEL_DIM }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// A map's menu, from a right-click on its card or its row: what its details offer (to play
    /// it, set up a skirmish, edit a copy, favourite it, offer it in battles or not, its files),
    /// what cannot be done now saying why (no game found here); a choice asked for, and the map
    /// chosen.
    #[test]
    fn a_maps_menu_offers_its_actions_and_says_why_not() {
        let root = std::env::temp_dir().join(format!("ta_map_menu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        let frame = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.maps_page(ui));
            output.textures_delta.clear();
            let mut texts = Vec::new();
            fn walk(shape: &egui::Shape, into: &mut Vec<(String, Rect)>) {
                match shape {
                    egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
                    egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, into); },
                    _ => {}
                }
            }
            for shape in &output.shapes { walk(&shape.shape, &mut texts); }
            texts
        };
        let find = |texts: &[(String, Rect)], label: &str| texts.iter().find(|(text, _)| text == label).map(|(_, rect)| *rect);
        let click = |app: &mut LauncherApp, at: egui::Pos2, button| {
            frame(app, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: Default::default() }]);
            frame(app, vec![egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: Default::default() }]);
            frame(app, Vec::new())
        };
        for view in [View::Grid, View::List] {
            app.maps.view = view;
            frame(&mut app, Vec::new());
            frame(&mut app, Vec::new());
            let key = app.maps.catalogue.entries.iter().find(|entry| entry.stem == "moon").unwrap().key.clone();
            let card = ctx.read_response(Id::new(("map_card", &key))).expect("the map's card").rect;
            let shown = click(&mut app, card.center() + vec2(0.0, 10.0), egui::PointerButton::Secondary);
            assert_eq!(app.maps.selected, key, "a right-click chooses it ({view:?})");
            for words in ["QUICK BATTLE", "SET UP SKIRMISH", "EDIT A COPY", "ADD TO FAVOURITES", "HIDE FROM BATTLES", "SHOW SOURCE FILES",
                "Find your Total Annihilation install on the Play page first."] {
                assert!(find(&shown, words).is_some(), "{words} in its menu ({view:?}): {:?}", shown.iter().map(|(t, _)| t).collect::<Vec<_>>());
            }
            let favourite = find(&shown, "ADD TO FAVOURITES").unwrap().center();
            click(&mut app, favourite, egui::PointerButton::Primary);
            let asked = std::mem::take(&mut app.actions);
            assert!(matches!(asked.as_slice(), [Action::Maps(maps::Action::Favourite(chosen))] if *chosen == key), "{asked:?}");
            frame(&mut app, Vec::new());
            assert!(menu::target(&ctx, map_menu_id()).is_none(), "choosing closes it");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A launcher in a folder of its own whose game is made up there (empty files where TA's
    /// are), so that what a map's details offer is not held back for want of the game.
    fn launcher_with_game(name: &str) -> (std::path::PathBuf, egui::Context, LauncherApp) {
        let root = std::env::temp_dir().join(format!("ta_map_page_{name}_{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        let game = root.join("fake_game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        app.config.game_dir = Some(game.clone());
        app.detection = crate::detect::detect(Some(&game), true);
        assert!(app.detection.install().is_some());
        (root, ctx, app)
    }

    /// A frame of the Maps page `size` points large: the words drawn, where, in how many lines.
    fn page(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<(String, Rect, usize)> {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.maps_page(ui));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        fn walk(shape: &egui::Shape, into: &mut Vec<(String, Rect, usize)>) {
            match shape {
                egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()), text.galley.rows.len())),
                egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, into); },
                _ => {}
            }
        }
        for shape in &output.shapes { walk(&shape.shape, &mut texts); }
        texts
    }

    /// Clicks at `at`, then draws the page again: what it shows then.
    fn click(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, at: egui::Pos2) -> Vec<(String, Rect, usize)> {
        page(ctx, app, size, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        page(ctx, app, size, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        page(ctx, app, size, vec![egui::Event::PointerMoved(egui::pos2(1.0, 1.0))])
    }

    /// Opens the "..." of the map chosen, as a click on it does: what the page shows then.
    fn more(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2) -> Vec<(String, Rect, usize)> {
        let at = ctx.read_response(head::more_id(map_more_id(), &app.maps.selected)).expect("the button of three dots").rect.center();
        click(ctx, app, size, at);
        assert!(menu::target(ctx, map_more_id()).is_some(), "its menu is open");
        page(ctx, app, size, Vec::new())
    }

    fn rect_of(texts: &[(String, Rect, usize)], words: &str) -> Rect {
        texts.iter().find(|(text, _, _)| text == words).map(|(_, rect, _)| *rect).unwrap_or_else(|| panic!("{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
    }

    /// A map whose terrain does not read says so, with why, and is neither played nor edited;
    /// a readable map is, but not while Supreme Commander's maps are being made.
    #[test]
    fn an_unreadable_map_says_why_and_is_not_played_nor_edited() {
        let (root, ctx, mut app) = launcher_with_game("unreadable");
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        let key = |app: &LauncherApp, stem: &str| app.maps.catalogue.entries.iter().find(|entry| entry.stem == stem).unwrap().key.clone();
        let moon = key(&app, "moon");
        app.maps.catalogue.entries.iter_mut().find(|entry| entry.key == moon).unwrap().unreadable = Some("invalid TNT: unsupported version 0x1".into());
        app.maps.selected = moon.clone();
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        rect_of(&shown, "UNREADABLE");
        rect_of(&shown, "This map's terrain could not be read: invalid TNT: unsupported version 0x1");
        for button in ["QUICK BATTLE", "SET UP SKIRMISH"] {
            click(&ctx, &mut app, size, rect_of(&shown, button).center());
            assert!(app.actions.is_empty(), "{button} does nothing: {:?}", app.actions);
        }
        let shown = more(&ctx, &mut app, size);
        click(&ctx, &mut app, size, rect_of(&shown, "EDIT A COPY").center());
        assert!(app.actions.is_empty(), "nor does EDIT A COPY: {:?}", app.actions);
        menu::close(&ctx, map_more_id());
        // A readable map plays; not while Supreme Commander's maps are being made.
        app.maps.selected = key(&app, "coast");
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "QUICK BATTLE").center());
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Play(_))]));
        app.supcom.pretend_importing(&[]);
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "QUICK BATTLE").center());
        assert!(app.actions.is_empty(), "not while the maps are made: {:?}", app.actions);
        app.supcom.stop();
        while app.supcom.importing() {
            app.supcom.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A mod that downloads holds nothing of the maps up but what installs maps itself, which takes its turn: a
    /// battle starts, a new map opens, and the maps are looked through, as on every other page.
    #[test]
    fn a_download_holds_no_map_up() {
        let (root, ctx, mut app) = launcher_with_game("downloading");
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        app.maps.selected = app.maps.catalogue.entries.iter().find(|entry| entry.stem == "coast").unwrap().key.clone();
        app.installer.stages.insert("updating-mod".into(), crate::getmods::Stage::Downloading { got: 40, total: 100, since: std::time::Instant::now() });
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "QUICK BATTLE").center());
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Play(_))]));
        click(&ctx, &mut app, size, rect_of(&shown, "IMPORT MAPS…").center());
        assert!(app.actions.is_empty(), "an import waits for the installs: {:?}", app.actions);
        app.page = crate::app::Page::Maps;
        app.maps.needs_scan = true;
        app.maps_tick(&ctx);
        assert!(app.maps.busy(), "they are looked through meanwhile");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A map pack's "..." in a narrow pane: each of its lines whole, and REMOVE MAP PACK held back while
    /// Supreme Commander's maps are being made (then it removes it).
    #[test]
    fn a_map_packs_links_stay_whole_and_its_removal_waits_for_work_under_way() {
        let (root, ctx, mut app) = launcher_with_game("pack");
        crate::maps::tests::sample_catalogue(&root);
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::rename(root.join("source"), root.join("mods/map-pack-test")).unwrap();
        std::fs::write(root.join("mods/map-pack-test/mod.toml"), "id = \"map-pack-test\"\nname = \"Test maps\"\n").unwrap();
        app.refresh_mods();
        assert!(app.mods.get("map-pack-test").is_some());
        app.maps.catalogue = crate::maps::scan(crate::maps::Request { game_dir: None, builtin: None, mods: app.mods.mods.iter().map(|m| m.info.clone()).collect(), enabled: vec!["map-pack-test".into()], user_mods: None }).unwrap();
        app.maps.selected = app.maps.catalogue.entries.iter().find(|entry| entry.stem == "moon").unwrap().key.clone();
        let size = egui::vec2(800.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = more(&ctx, &mut app, size);
        for words in ["MANAGE SOURCE IN MODS", "SHOW SOURCE FILES", "REMOVE MAP PACK"] {
            let lines = shown.iter().find(|(text, _, _)| text == words).map(|(_, _, lines)| *lines);
            assert_eq!(lines, Some(1), "{words} whole on its line");
        }
        app.supcom.pretend_importing(&[]);
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "REMOVE MAP PACK").center());
        assert!(app.actions.is_empty(), "not while Supreme Commander's maps are made: {:?}", app.actions);
        app.supcom.stop();
        while app.supcom.importing() {
            app.supcom.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if menu::target(&ctx, map_more_id()).is_none() { more(&ctx, &mut app, size); }
        // (Its red line takes no click in its first half second.)
        for _ in 0..36 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "REMOVE MAP PACK").center());
        assert!(matches!(app.actions.as_slice(), [Action::Maps(maps::Action::RemovePack(layer))] if layer == "map-pack-test"), "{:?}", app.actions);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Writes a map pack `id` named `name` with the maps `maps` (stem, title) into the launcher's
    /// mods folder; `manifest` heads its `mod.toml` (the map editor's own line, or nothing).
    fn pack(root: &std::path::Path, id: &str, name: &str, maps: &[(&str, &str)], manifest: &str) {
        let dir = root.join("mods").join(id);
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        for (stem, title) in maps {
            std::fs::write(dir.join("maps").join(format!("{stem}.tnt")), crate::maps::tests::terrain()).unwrap();
            std::fs::write(dir.join("maps").join(format!("{stem}.ota")), format!(
                "[GlobalHeader]{{missionname={title}; numplayers=2,3,4; planet=Moon; [Schema 0]{{[specials]{{[special0]{{specialwhat=StartPos1;XPos=32;ZPos=32;}} [special1]{{specialwhat=StartPos2;XPos=128;ZPos=128;}} [special2]{{specialwhat=StartPos3;XPos=64;ZPos=64;}} [special3]{{specialwhat=StartPos4;XPos=96;ZPos=96;}}}}}}}}")).unwrap();
        }
        std::fs::write(dir.join("mod.toml"), format!("{manifest}id = \"{id}\"\nname = \"{name}\"\n")).unwrap();
    }

    /// The launcher's catalogue of the mods folder's maps, with `enabled` on, as the page has it.
    fn scan_mods(app: &mut LauncherApp, enabled: &[&str]) {
        app.config.mods.enabled = enabled.iter().map(|id| id.to_string()).collect();
        app.refresh_mods();
        app.maps.catalogue = crate::maps::scan(crate::maps::Request { game_dir: None, builtin: None, mods: app.mods.mods.iter().map(|m| m.info.clone()).collect(),
            enabled: app.config.mods.enabled.clone(), user_mods: Some(app.store.dir().join("mods")) }).unwrap();
    }

    fn key_of(app: &LauncherApp, layer: &str, stem: &str) -> String {
        app.maps.catalogue.entries.iter().find(|entry| entry.layer == layer && entry.stem == stem).unwrap_or_else(|| panic!("{layer} {stem}")).key.clone()
    }

    /// A map that cannot be played offers what puts it right where its battles would be: its
    /// pack turned on, it offered in battles again, its campaign opened, the version played shown
    /// (the pack that replaces it named, with what would play this one). Each does it.
    #[test]
    fn a_map_that_cannot_be_played_offers_what_puts_it_right() {
        let (root, ctx, mut app) = launcher_with_game("fixes");
        pack(&root, "map-pack-a", "Valley Pack", &[("coast", "Coast"), ("ac01", "First Mission"), ("moon", "Moon Base")], "");
        pack(&root, "map-pack-b", "Coast Remix", &[("coast", "Coast")], "");
        pack(&root, "map-pack-off", "Old Pack", &[("oldgate", "Oldgate")], "");
        scan_mods(&mut app, &["map-pack-a", "map-pack-b"]);
        app.config.maps.set_enabled("map-pack-a", "moon", false);
        let size = egui::vec2(1280.0, 1800.0);
        let fix = |app: &mut LauncherApp, key: String, words: &str, said: &[&str]| -> Vec<Action> {
            app.maps.selected = key;
            for _ in 0..3 { page(&ctx, app, size, Vec::new()); }
            let shown = page(&ctx, app, size, Vec::new());
            for words in said { rect_of(&shown, words); }
            assert!(!shown.iter().any(|(text, _, _)| text == "QUICK BATTLE"), "{words} in its place: {:?}", shown.iter().map(|t| &t.0).collect::<Vec<_>>());
            click(&ctx, app, size, rect_of(&shown, words).center());
            std::mem::take(&mut app.actions)
        };
        let oldgate = key_of(&app, "map-pack-off", "oldgate");
        let actions = fix(&mut app, oldgate, "TURN ON OLD PACK", &[]);
        assert!(matches!(actions.as_slice(), [Action::EnableMod(id)] if id == "map-pack-off"), "{actions:?}");
        let moon = key_of(&app, "map-pack-a", "moon");
        let actions = fix(&mut app, moon.clone(), "OFFER IN BATTLES", &[]);
        assert!(matches!(actions.as_slice(), [Action::Maps(maps::Action::Toggle(key))] if *key == moon), "{actions:?}");
        let mission = key_of(&app, "map-pack-a", "ac01");
        let actions = fix(&mut app, mission.clone(), "OPEN THE CAMPAIGN", &[]);
        assert!(matches!(actions.as_slice(), [Action::Maps(maps::Action::Campaign(key))] if *key == mission), "{actions:?}");
        let played = key_of(&app, "map-pack-b", "coast");
        let note = "Coast Remix has a map of this name too, and loads after Valley Pack: battles use its version. To play this one, load Valley Pack after it in the LOAD ORDER, or turn Coast Remix off.";
        let replaced = key_of(&app, "map-pack-a", "coast");
        let actions = fix(&mut app, replaced, "SHOW THE VERSION PLAYED", &[note, "MANAGE COAST REMIX IN MODS"]);
        assert!(matches!(actions.as_slice(), [Action::Maps(maps::Action::Show(key))] if *key == played), "{actions:?}");
        // A map that can be played offers its battles, and none of those.
        app.maps.selected = played;
        let shown = page(&ctx, &mut app, size, Vec::new());
        rect_of(&shown, "QUICK BATTLE");
        assert!(!shown.iter().any(|(text, _, _)| ["OFFER IN BATTLES", "SHOW THE VERSION PLAYED"].contains(&text.as_str())));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A map the player made in the map editor is edited itself (the button says so), and can
    /// be removed (to the Recycle Bin, after asking, as a map pack is).
    #[test]
    fn the_players_own_map_is_edited_itself_and_can_be_removed() {
        let (root, ctx, mut app) = launcher_with_game("own");
        pack(&root, "map-ridgeback-a1d62ec2d7a0f9ad", "Ridgeback (map)", &[("ridgeback", "Ridgeback")], "# Written by the TA Reborn map editor.\n");
        pack(&root, "map-pack-a", "Valley Pack", &[("coast", "Coast")], "");
        scan_mods(&mut app, &["map-ridgeback-a1d62ec2d7a0f9ad", "map-pack-a"]);
        let size = egui::vec2(1280.0, 1800.0);
        app.maps.selected = key_of(&app, "map-ridgeback-a1d62ec2d7a0f9ad", "ridgeback");
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = more(&ctx, &mut app, size);
        assert!(!shown.iter().any(|(text, _, _)| text == "EDIT A COPY" || text == "REMOVE MAP PACK"));
        click(&ctx, &mut app, size, rect_of(&shown, "EDIT MAP").center());
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Edit(_))]));
        more(&ctx, &mut app, size);
        // (Its red line takes no click in its first half second.)
        for _ in 0..36 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "REMOVE MAP").center());
        let actions = std::mem::take(&mut app.actions);
        assert!(matches!(actions.as_slice(), [Action::Maps(maps::Action::RemovePack(layer))] if layer == "map-ridgeback-a1d62ec2d7a0f9ad"), "{actions:?}");
        app.apply(actions.into_iter().next().unwrap(), &eframe::Frame::_new_kittest());
        let uninstall = std::mem::take(&mut app.actions).into_iter().next().expect("asked to remove it");
        app.apply(uninstall, &eframe::Frame::_new_kittest());
        assert_eq!(app.confirm_uninstall.as_deref(), Some("map-ridgeback-a1d62ec2d7a0f9ad"), "asked first, as a map pack is");
        // Another's map, a copy.
        app.confirm_uninstall = None;
        app.maps.selected = key_of(&app, "map-pack-a", "coast");
        page(&ctx, &mut app, size, Vec::new());
        let shown = more(&ctx, &mut app, size);
        rect_of(&shown, "EDIT A COPY");
        rect_of(&shown, "REMOVE MAP PACK");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// QUICK BATTLE's ▾: the opponents (as many as the map has room for) and their difficulty,
    /// kept for the commander; SURPRISE ME starts one.
    #[test]
    fn quick_battles_options_are_kept_and_surprise_me_asks_for_one() {
        let (root, ctx, mut app) = launcher_with_game("quick");
        pack(&root, "map-pack-a", "Valley Pack", &[("coast", "Coast")], "");
        scan_mods(&mut app, &["map-pack-a"]);
        app.maps.selected = key_of(&app, "map-pack-a", "coast");
        let size = egui::vec2(1280.0, 1100.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        // (The ▾ found by its name, as a screen reader finds it: QUICK BATTLE takes what its row
        // has spare, so the ▾ is wherever the row ends.)
        ctx.enable_accesskit();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.maps_page(ui));
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("accesskit is on");
        let bounds = update.nodes.iter().find(|(_, node)| node.label() == Some("Quick battle options")).and_then(|(_, node)| node.bounds()).expect("the ▾");
        let more = egui::pos2(((bounds.x0 + bounds.x1) * 0.5) as f32, ((bounds.y0 + bounds.y1) * 0.5) as f32);
        let opened = click(&ctx, &mut app, size, more);
        let (opponents, difficulty) = (rect_of(&opened, "OPPONENTS"), rect_of(&opened, "DIFFICULTY"));
        rect_of(&opened, "You play ARM, your commander's side.");
        // (The map's four starts: three opponents at most.)
        let figure = |shown: &[(String, Rect, usize)], words: &str| shown.iter().find(|(text, rect, _)| text == words && rect.top() > opponents.bottom() && rect.bottom() < difficulty.top()).map(|(_, rect, _)| *rect);
        assert!(figure(&opened, "3").is_some() && figure(&opened, "4").is_none());
        let shown = click(&ctx, &mut app, size, figure(&opened, "3").unwrap().center());
        assert_eq!(app.config.maps.quick_battle.opponents, 3);
        let shown = click(&ctx, &mut app, size, rect_of(&shown, "HARD").center());
        assert_eq!(app.config.maps.quick_battle.level(), "hard");
        click(&ctx, &mut app, size, rect_of(&shown, "SURPRISE ME").center());
        assert!(matches!(app.actions.as_slice(), [Action::Maps(maps::Action::Surprise)]), "{:?}", app.actions);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What a screen reader has of a frame of the page: each control's name, and where it is. (With some wall beside it, as
    /// in the launcher: what comes up over it is not pushed in from the window's edge.)
    fn controls(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        const WALL: f32 = 20.0;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size + vec2(2.0 * WALL, 0.0))), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            let room = ui.max_rect().shrink2(vec2(WALL, 0.0));
            app.maps_page(&mut ui.new_child(UiBuilder::new().max_rect(room)));
        });
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("accesskit is on");
        update.nodes.iter().filter_map(|(_, node)| {
            let at = node.bounds()?;
            Some((node.label()?.to_string(), Rect::from_min_max(pos2(at.x0 as f32, at.y0 as f32), pos2(at.x1 as f32, at.y1 as f32))))
        }).collect()
    }

    /// The ▾'s choices stand in a panel over the button, each row of them as wide as the others and as SURPRISE ME, as far in
    /// from the button's own two sides, whatever the window and however many opponents there may be.
    #[test]
    fn quick_battles_options_are_on_one_measure() {
        for (size, starts) in [(vec2(1280.0, 1100.0), 4), (vec2(1060.0, 640.0), 2), (vec2(1060.0, 640.0), 10), (vec2(960.0, 560.0), 10), (vec2(700.0, 620.0), 10)] {
            let (root, ctx, mut app) = launcher_with_game("quick_measure");
            pack(&root, "map-pack-a", "Valley Pack", &[("coast", "Coast")], "");
            scan_mods(&mut app, &["map-pack-a"]);
            app.maps.selected = key_of(&app, "map-pack-a", "coast");
            app.maps.catalogue.entries.iter_mut().for_each(|entry| entry.players = starts);
            app.maps.details_open = true;
            ta_ui::motion::set_reduced(&ctx, true);
            ctx.enable_accesskit();
            for _ in 0..3 { controls(&ctx, &mut app, size, Vec::new()); }
            let named = |all: &[(String, Rect)], name: &str| all.iter().find(|(label, _)| label == name).unwrap_or_else(|| panic!("{size} {starts}: no {name} in {all:?}")).1;
            let more = named(&controls(&ctx, &mut app, size, Vec::new()), "Quick battle options").center();
            for pressed in [true, false] {
                let button = egui::Event::PointerButton { pos: more, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                controls(&ctx, &mut app, size, vec![egui::Event::PointerMoved(more), button]);
            }
            for _ in 0..2 { controls(&ctx, &mut app, size, Vec::new()); }
            let all = controls(&ctx, &mut app, size, Vec::new());
            let button = named(&all, "QUICK BATTLE").union(named(&all, "Quick battle options"));
            let surprise = named(&all, "SURPRISE ME");
            let across = |from: &str, to: &str| named(&all, from).union(named(&all, to));
            let mut rows = vec![across("EASY", "HARD"), across("OFF", "+100%")];
            if starts > 2 { rows.push(across("1", &(starts - 1).to_string())); }
            for row in rows {
                assert!((row.min.x - surprise.min.x).abs() < 1.0 && (row.max.x - surprise.max.x).abs() < 1.0, "{size} {starts}: {row:?} {surprise:?}");
                assert!(row.max.y < surprise.min.y && (surprise.max.y < button.min.y || row.min.y > button.max.y), "{size} {starts}: {row:?} {button:?}");
            }
            let (left, right) = (surprise.min.x - button.min.x, button.max.x - surprise.max.x);
            assert!(left > 4.0 && (left - right).abs() < 1.5, "{size} {starts}: {left} {right}");
            drop(app);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// Nothing matching says what was asked for, CLEAR FILTERS under it (and not beside the count
    /// as well), and nothing beside it in the details.
    #[test]
    fn nothing_matching_says_what_was_asked_and_clears_the_filters() {
        let (root, ctx, mut app) = launcher_with_game("nothing");
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        app.maps.query = "zzqx".into();
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..2 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        let said = rect_of(&shown, "Nothing matches “zzqx”.");
        // (A button's lettering is drawn over its shadow, a point off: one button, one place.)
        let mut links: Vec<Rect> = Vec::new();
        for (_, rect, _) in shown.iter().filter(|(text, _, _)| text == "CLEAR FILTERS") {
            if !links.iter().any(|seen| seen.intersects(*rect)) { links.push(*rect); }
        }
        assert_eq!(links.len(), 1, "one CLEAR FILTERS");
        assert!(links[0].top() > said.top(), "under the words");
        assert!(!shown.iter().any(|(text, _, _)| text == "Choose a map to see it here."));
        click(&ctx, &mut app, size, links[0].center());
        assert!(app.maps.query.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A key pressed on the page and let go of (egui moves the keys at the end of the frame it is
    /// pressed in).
    fn press(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, key: egui::Key) {
        for pressed in [true, false] {
            page(ctx, app, size, vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }]);
        }
    }

    /// The key of the map `at` of `crate::maps::tests::catalogue_of`.
    fn nth(at: usize) -> String { ta_config::maps::Maps::key("base", &format!("map{at:02}")) }

    /// The arrows go from card to card, a favourite's as any other's, whichever way, and so does Tab.
    /// (A favourite's star, nearer than the next card, took the keys: Down went from star to star, and
    /// the map chosen stayed the same.)
    #[test]
    fn the_arrows_go_from_card_to_card_past_the_stars() {
        use egui::Key;
        let (root, ctx, mut app) = launcher_with_game("arrows");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 14);
        for at in 0..14 { app.config.maps.set_favourite(&format!("map{at:02}"), true); }
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let top = |at: usize| ctx.read_response(map_card_id(&nth(at))).map(|card| card.rect.top());
        let across = (0..14).take_while(|at| top(*at) == top(0)).count();
        assert!((2..=7).contains(&across), "{across} cards in a row");
        ctx.memory_mut(|memory| memory.request_focus(map_card_id(&nth(0))));
        page(&ctx, &mut app, size, Vec::new());
        for (key, to) in [(Key::ArrowDown, across), (Key::ArrowRight, across + 1), (Key::ArrowUp, 1), (Key::ArrowLeft, 0), (Key::Tab, 1)] {
            press(&ctx, &mut app, size, key);
            assert_eq!(ctx.memory(|memory| memory.focused()), Some(map_card_id(&nth(to))), "{key:?} goes to the card {to}");
            assert_eq!(app.maps.selected, nth(to), "which is the map chosen");
        }
        // Up from its first row to what stands over the list, and down from there into it again: to a
        // card, not to the list as a whole.
        let on = |ctx: &egui::Context| (0..14).find(|at| ctx.memory(|memory| memory.focused()) == Some(map_card_id(&nth(*at))));
        press(&ctx, &mut app, size, Key::ArrowUp);
        assert_eq!(on(&ctx), None);
        press(&ctx, &mut app, size, Key::ArrowDown);
        assert!(on(&ctx).is_some_and(|at| at < across), "{:?}", on(&ctx));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Whether the button lettered `words` has the keys.
    fn keys_on(ctx: &egui::Context, shown: &[(String, Rect, usize)], words: &str) -> bool {
        let at = rect_of(shown, words).center();
        ctx.memory(|memory| memory.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|on| on.rect.contains(at))
    }

    /// Right, off the last column, goes on to the battle of the map there, whatever stands level with its card; Left
    /// from there back to that card, scrolled away since or not (egui's own way is to the card level with the
    /// battle, and that would be the map chosen then), as from what stands first in the row under it. Between the battle
    /// and its options, and along that row to its star, they go as ever.
    #[test]
    fn right_leads_to_a_maps_battle_and_left_back_to_the_map() {
        use egui::Key;
        let (root, ctx, mut app) = launcher_with_game("right_and_left");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 60);
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let top = |at: usize| ctx.read_response(map_card_id(&nth(at))).map(|card| card.rect.top());
        let across = (0..60).take_while(|at| top(*at) == top(0)).count();
        for (row, under, away) in [(0, false, false), (1, false, false), (1, true, false), (1, false, true)] {
            let last = (row + 1) * across - 1;
            let card = map_card_id(&nth(last));
            ctx.memory_mut(|memory| memory.request_focus(card));
            for _ in 0..30 { page(&ctx, &mut app, size, Vec::new()); }
            press(&ctx, &mut app, size, Key::ArrowRight);
            let shown = page(&ctx, &mut app, size, Vec::new());
            assert!(keys_on(&ctx, &shown, "QUICK BATTLE"), "from the row {row}");
            for key in [Key::ArrowRight, Key::ArrowLeft] { press(&ctx, &mut app, size, key); }
            let shown = page(&ctx, &mut app, size, Vec::new());
            assert!(keys_on(&ctx, &shown, "QUICK BATTLE"), "its options and back");
            if under {
                // (Down into the row under it, along that to its star, and back along it: only its first leads to the
                // card.)
                let on = || ctx.memory(|memory| memory.focused()).and_then(|on| ctx.read_response(on)).expect("the keys are on something").rect;
                let row = rect_of(&shown, "SET UP SKIRMISH");
                let star = ctx.read_response(Id::new("map_star")).expect("its star").rect;
                press(&ctx, &mut app, size, Key::ArrowDown);
                assert!(on().y_range().contains(row.center().y), "down to the row under it: {:?}, {row:?}", on());
                for (key, to) in [(Key::ArrowRight, star), (Key::ArrowLeft, row)] {
                    for _ in 0..4 {
                        if on().contains(to.center()) { break; }
                        press(&ctx, &mut app, size, key);
                        assert!(on().y_range().contains(row.center().y) && on().left() > stood_at(&ctx, card).right(), "{key:?} along the row: {:?}", on());
                    }
                    assert!(on().contains(to.center()), "{key:?} to {to:?}: {:?}", on());
                }
            }
            let stood = ctx.read_response(card).unwrap().rect;
            if away {
                let over = stood.center();
                let turn = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -2400.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE };
                page(&ctx, &mut app, size, vec![egui::Event::PointerMoved(over), turn]);
                for _ in 0..60 { page(&ctx, &mut app, size, Vec::new()); }
                assert!(!card_in_sight(&ctx, card, size), "the card has gone out of sight");
            }
            press(&ctx, &mut app, size, Key::ArrowLeft);
            for _ in 0..30 { page(&ctx, &mut app, size, Vec::new()); }
            let on = ctx.memory(|memory| memory.focused());
            assert_eq!(on, Some(card), "back to the card, away: {away}, not to {:?}", on.and_then(|on| ctx.read_response(on)));
            assert!(card_in_sight(&ctx, card, size) && app.maps.selected == nth(last));
            if !away { assert_eq!(ctx.read_response(card).unwrap().rect, stood, "in sight, the list stays where it is"); }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Where the card stands.
    fn stood_at(ctx: &egui::Context, card: Id) -> Rect { ctx.read_response(card).expect("its card").rect }

    /// Whether the card is drawn in the window's height, all of it.
    fn card_in_sight(ctx: &egui::Context, card: Id, size: egui::Vec2) -> bool {
        ctx.read_response(card).is_some_and(|card| card.rect.top() >= 0.0 && card.rect.bottom() <= size.y)
    }

    /// A name and two Enters start a map's battle: typed into the search, Enter goes on to the battle of the map
    /// of that name (of several, the one whose whole name it is, or that begins so), and Enter fights it. One held
    /// down since the first is no second; with nothing found the search keeps the keys, to try another word.
    /// Beside the library, and in a small window, where the map's details take its place.
    #[test]
    fn a_name_and_two_enters_start_a_maps_battle() {
        use egui::Key;
        let (root, ctx, mut app) = launcher_with_game("three_keys");
        pack(&root, "map-pack-a", "Pack", &[("lava", "Lava Run"), ("water", "Running Water"), ("run", "Run"), ("east", "East Gate")], "");
        scan_mods(&mut app, &["map-pack-a"]);
        let search = Id::new("map_library_search");
        let enter = |pressed| egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        for size in [egui::vec2(1280.0, 900.0), egui::vec2(700.0, 560.0)] {
            for (typed, found) in [("run", "run"), ("runn", "water"), ("lava", "lava"), ("East g", "east")] {
                let found = key_of(&app, "map-pack-a", found);
                (app.maps.details_open, app.maps.query) = (false, String::new());
                page(&ctx, &mut app, size, Vec::new());
                ctx.memory_mut(|memory| memory.request_focus(search));
                page(&ctx, &mut app, size, vec![egui::Event::Text(typed.into())]);
                assert_eq!(app.maps.query, typed);
                page(&ctx, &mut app, size, vec![enter(true)]);
                assert_eq!(app.maps.selected, found, "{typed}");
                // (The key still down: Windows sends it again and again.)
                for _ in 0..3 { page(&ctx, &mut app, size, vec![enter(true)]); }
                let shown = page(&ctx, &mut app, size, vec![enter(false)]);
                assert!(keys_on(&ctx, &shown, "QUICK BATTLE"), "{typed}: on its battle");
                assert!(app.actions.is_empty(), "{typed}, held down: {:?}", app.actions);
                press(&ctx, &mut app, size, Key::Enter);
                assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Play(key))] if *key == found), "{typed}: {:?}", app.actions);
            }
            // (Nothing of that name.)
            (app.maps.details_open, app.maps.query) = (false, "zzqx".into());
            page(&ctx, &mut app, size, Vec::new());
            ctx.memory_mut(|memory| memory.request_focus(search));
            page(&ctx, &mut app, size, Vec::new());
            press(&ctx, &mut app, size, Key::Enter);
            page(&ctx, &mut app, size, Vec::new());
            assert!(ctx.memory(|memory| memory.has_focus(search)) && app.actions.is_empty());
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// From its card too: Enter to its battle, Enter to fight it, and a double click at once. Down leads from the
    /// search to the first map it found.
    #[test]
    fn a_cards_enter_and_its_double_click_lead_to_its_battle() {
        use egui::Key;
        let (root, ctx, mut app) = launcher_with_game("card_battle");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 14);
        app.maps.query = "map 1".into();
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        ctx.memory_mut(|memory| memory.request_focus(Id::new("map_library_search")));
        page(&ctx, &mut app, size, Vec::new());
        press(&ctx, &mut app, size, Key::ArrowDown);
        assert_eq!((ctx.memory(|memory| memory.focused()), app.maps.selected.clone()), (Some(map_card_id(&nth(10))), nth(10)));
        press(&ctx, &mut app, size, Key::ArrowRight);
        press(&ctx, &mut app, size, Key::Enter);
        let shown = page(&ctx, &mut app, size, Vec::new());
        assert!(keys_on(&ctx, &shown, "QUICK BATTLE") && app.actions.is_empty(), "{:?}", app.actions);
        press(&ctx, &mut app, size, Key::Enter);
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Play(key))] if *key == nth(11)));
        let card = ctx.read_response(map_card_id(&nth(12))).expect("its card").rect.center();
        for pressed in [true, false, true, false] {
            page(&ctx, &mut app, size, vec![egui::Event::PointerMoved(card), egui::Event::PointerButton { pos: card, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Play(key))] if *key == nth(12)), "{:?}", app.actions);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A map's battle is in sight without the wheel, its name over it, however little height its page has: in the
    /// window as it opens, the smallest, and with large lettering; and so are two rows of maps beside it, but where
    /// the details take the library's place.
    #[test]
    fn a_maps_battle_is_in_sight_in_every_window() {
        let (root, ctx, mut app) = launcher_with_game("in_sight");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 14);
        app.maps.selected = nth(3);
        // (The window as it opens, 940x600 and 1600x900; the first at scales of 1.5 and 2, and the smallest at 2, where
        // the page scrolls: there the battle is seen before it does.)
        for (window, alone) in [((1120.0, 720.0), false), ((940.0, 600.0), false), ((1600.0, 900.0), false), ((746.0, 480.0), true), ((560.0, 360.0), true), ((470.0, 300.0), true)] {
            let window = egui::vec2(window.0, window.1);
            app.maps.details_open = alone;
            // (In the program's own frame: what is seen of the page, which is as tall as it asks to be.)
            let mut seen = Rect::NOTHING;
            let mut shown = Vec::new();
            for _ in 0..4 {
                let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, window)), ..Default::default() }, |ui| {
                    let plan = crate::app::FramePlan::of(ui.ctx());
                    seen = plan.page.shrink(crate::app::page_margin(plan.compact));
                    let tall = seen.height().max(library::needed(ui.ctx(), crate::app::Page::Maps));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(seen.min, egui::vec2(seen.width(), tall))), |ui| app.maps_page(ui));
                });
                output.textures_delta.clear();
                shown.clear();
                for shape in &output.shapes {
                    crate::app::driven::each_word(&shape.shape, &mut |text| shown.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()), text.galley.rows.len())));
                }
            }
            assert_eq!(app.maps.details_open, alone, "{window:?}");
            // (Whole, its plate and all.)
            let (words, plate) = (rect_of(&shown, "QUICK BATTLE"), ctx.read_response(Id::new("map_main")).expect("its plate").rect);
            assert!(plate.contains_rect(words) && seen.contains_rect(plate), "{window:?}: {plate:?} in {seen:?}");
            let names: Vec<Rect> = shown.iter().filter(|(text, rect, _)| text == "MAP 03" && (alone || rect.right() > plate.left())).map(|(_, rect, _)| *rect).collect();
            // (Over it; or in a low window, where its land stands beside its words, at the foot of that.)
            assert!(names.iter().any(|name| (name.top() < plate.bottom() || alone && name.right() < plate.left()) && seen.contains_rect(*name)), "{window:?}: its name, {names:?} beside {plate:?}");
            if alone { continue; }
            let rows: std::collections::BTreeSet<i32> = shown.iter().filter(|(text, rect, _)| text.starts_with("MAP ") && rect.bottom() < seen.bottom() && rect.right() < plate.left()).map(|(_, rect, _)| rect.top() as i32).collect();
            assert!(rows.len() >= 2 || window.y < 640.0, "{window:?}: {rows:?}");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// FILTERS says how many are set, and names them; unfolded, they stand on one row in the window as it opens,
    /// where they stay open till they are folded away, set or not.
    #[test]
    fn the_filters_are_counted_and_keep_to_a_row() {
        let (root, ctx, mut app) = launcher_with_game("filters");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 14);
        assert!(app.maps_filters_set().is_empty());
        (app.maps.filter, app.maps.players, app.maps.size, app.maps.favourites) = (Filter::Available, Players::Four, Size::Small, true);
        app.maps.world = "Moon".into();
        app.maps.source = app.maps.catalogue.entries[0].source.clone();
        // (The favourites are a shelf of the library, chosen in the page's head: no filter to count.)
        let set = app.maps_filters_set();
        assert_eq!((set.len(), set.contains(&"Moon".to_string())), (5, true), "{set:?}");
        let size = egui::vec2(863.0, 597.0);
        app.maps.filters_open = Some(true);
        for _ in 0..40 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        let row = |label: &str| shown.iter().find(|(text, _, _)| text.starts_with(label)).unwrap_or_else(|| panic!("{label}: {:?}", shown.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center().y;
        let first = row("PLAYERS  ");
        for label in ["SIZE  ", "WORLD  ", "SOURCE  "] { assert!((row(label) - first).abs() < 2.0, "{label} beside PLAYERS"); }
        // The number stands on the button, folded away or not.
        app.maps.filters_open = Some(false);
        for _ in 0..40 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        assert!(!shown.iter().any(|(text, _, _)| text.starts_with("PLAYERS  ")), "folded away");
        assert!(shown.iter().any(|(text, _, _)| text == "5"), "{:?}", shown.iter().map(|t| &t.0).collect::<Vec<_>>());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A map that leaves the list hands its place and its card's keys to the next: hidden where only
    /// maps for battles are listed, or taken off the favourites where only those are, a double click on
    /// its star taking off no other.
    #[test]
    fn a_map_that_leaves_the_list_hands_on_its_place_and_its_keys() {
        let (root, ctx, mut app) = launcher_with_game("hands_on");
        app.maps.catalogue = crate::maps::tests::catalogue_of(&root, 40);
        app.maps.filter = Filter::Available;
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        // (Down the list: at its top, a list that goes there does not show.)
        app.maps.selected = nth(25);
        app.maps.reveal(nth(25));
        ctx.memory_mut(|memory| memory.request_focus(map_card_id(&nth(25))));
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let place = |ctx: &egui::Context, at: usize| ctx.read_response(map_card_id(&nth(at))).map(|card| card.rect);
        let (stood, first) = (place(&ctx, 25).expect("its card"), place(&ctx, 0));
        assert!(first.is_none(), "well down the list");
        app.apply(Action::Maps(maps::Action::Toggle(nth(25))), &eframe::Frame::_new_kittest());
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        assert_eq!((app.maps.selected.clone(), place(&ctx, 25)), (nth(26), None));
        assert_eq!(place(&ctx, 26), Some(stood), "where the one before it stood");
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(map_card_id(&nth(26))), "with the keys");
        // The favourites alone.
        for at in 0..3 { app.config.maps.set_favourite(&format!("map{at:02}"), true); }
        app.maps.filter = Filter::All;
        app.maps.favourites = true;
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let card = place(&ctx, 0).expect("the first favourite");
        let star = pos2(card.right() - 22.0, card.top() + 22.0);
        let button = |pressed| egui::Event::PointerButton { pos: star, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let clicks = |app: &mut LauncherApp, times: usize| for pressed in [true, false].repeat(times) {
            page(&ctx, app, size, vec![egui::Event::PointerMoved(star), button(pressed)]);
            for action in std::mem::take(&mut app.actions) { app.apply(action, &eframe::Frame::_new_kittest()); }
        };
        clicks(&mut app, 2);
        assert_eq!(app.config.maps.favourites, ["map01", "map02"], "one taken off, by the first click");
        for _ in 0..60 { page(&ctx, &mut app, size, Vec::new()); }
        clicks(&mut app, 1);
        assert_eq!(app.config.maps.favourites, ["map02"], "a click of its own takes off the next");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Where the details take the library's place, those of a map removed since give way to it again,
    /// the map that has its place chosen: "Choose a map to see it here." was left, and nothing to
    /// choose from.
    #[test]
    fn the_details_of_a_map_removed_give_way_to_the_library() {
        let (root, ctx, mut app) = launcher_with_game("removed");
        crate::maps::tests::catalogue_of(&root, 4);
        let look = |app: &mut LauncherApp| {
            app.maps.scan(maps::Request { game_dir: Some(root.join("many")), builtin: None, mods: Vec::new(), enabled: Vec::new(), user_mods: None });
            while app.maps.busy() {
                app.maps.poll(&ctx);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            app.maps.loaded_for = Some(String::new());
        };
        look(&mut app);
        let size = egui::vec2(700.0, 900.0);
        app.maps.selected = nth(1);
        page(&ctx, &mut app, size, Vec::new());
        app.maps.details_open = true;
        let shown = page(&ctx, &mut app, size, Vec::new());
        rect_of(&shown, "MAP 01");
        assert!(app.maps.details_open);
        for file in ["map01.tnt", "map01.ota"] { std::fs::remove_file(root.join("many/maps").join(file)).unwrap(); }
        look(&mut app);
        let shown = page(&ctx, &mut app, size, Vec::new());
        assert!(!app.maps.details_open);
        assert_eq!(app.maps.selected, nth(2));
        rect_of(&shown, "MAP 00");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// On a narrow page a map's details take the library's place: leaving them (Escape) gives the
    /// keys back to the map's card.
    #[test]
    fn leaving_a_maps_details_gives_the_keys_back_to_its_card() {
        let (root, ctx, mut app) = launcher_with_game("back");
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        let moon = app.maps.catalogue.entries.iter().find(|entry| entry.stem == "moon").unwrap().key.clone();
        app.maps.selected = moon.clone();
        app.maps.details_open = true;
        let size = egui::vec2(700.0, 900.0);
        for _ in 0..2 { page(&ctx, &mut app, size, Vec::new()); }
        let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        page(&ctx, &mut app, size, vec![escape]);
        assert!(!app.maps.details_open);
        for _ in 0..2 { page(&ctx, &mut app, size, Vec::new()); }
        assert_eq!(ctx.memory(|m| m.focused()), Some(map_card_id(&moon)), "the keys on the map's card");
        assert_eq!(app.maps.selected, moon);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
