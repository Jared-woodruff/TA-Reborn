//! The map library: every map the game can find, as cards with pictures of their own terrain
//! (or the rows of a list), to search, filter and order; the player's favourites first, then TA
//! Reborn's own maps (a brass ribbon on each), then the rest for battles, the campaigns' missions
//! last, each under its heading; the chosen map's details beside them (in their place on a narrow
//! page): its large picture with the start positions, its facts and what can be done with it:
//! QUICK BATTLE (its ▾: the opponents and their difficulty, SURPRISE ME), or what puts right why
//! it cannot be played. A card's star (or F) marks a favourite; a right-click on a card or a row
//! (or Shift+F10) opens what can be done with that map.
use egui::{Align, Color32, Id, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use crate::app::{Action, LauncherApp};
use crate::library::menu::{self, Icon, Menu};
use crate::library::{self, Card, Section};
use crate::maps::{self, Entry, Filter, Players, Size, Sort, View};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// From this width the details stand beside the library; below it they take its place.
const SPLIT: f32 = 760.0;
/// A card's picture well, over its width.
const WELL: f32 = 0.66;

fn map_menu_id() -> Id {
    Id::new("map_library_menu")
}

/// The widget of the card (or list row) of the map `key`.
fn map_card_id(key: &str) -> Id {
    Id::new(("map_card", key))
}

/// Why a map whose terrain could not be read cannot be played or edited.
const UNREADABLE: &str = n("This map's terrain could not be read: it cannot be played or edited.");

/// What a map's context menu does: open its details (in the library's place on a narrow page),
/// or what its buttons do.
#[derive(Clone, Debug)]
enum MapChoice {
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

/// How wide QUICK BATTLE's ▾ is.
const MORE: f32 = 30.0;

/// A computer player's bonus as the game's skirmish page names it (through `t`): OFF, or how
/// much more, from its percent.
fn bonus_name(percent: u8) -> &'static str {
    match percent { 25 => n("+25%"), 50 => n("+50%"), 100 => n("+100%"), _ => n("OFF") }
}

impl LauncherApp {
    pub(crate) fn maps_page(&mut self, ui: &mut Ui) {
        let short = ui.available_height() < 600.0;
        let idle = !self.maps.busy() && !self.installer.busy() && !self.game_running();
        self.maps_header(ui, short, idle);
        if let Some(status) = self.maps.status() { widgets::busy_line(ui, t(status)); }
        self.maps_feedback(ui);
        let wide = ui.available_width() >= SPLIT;
        // (A wide page shows the details beside the library: a map opened there stays so.)
        if wide { self.maps.details_open = false; }
        if !wide && self.maps.details_open && !self.maps.selected.is_empty() {
            let back = ta_ui::panel::back_button(ui, "ALL MAPS").clicked();
            let escape = self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if back || escape {
                self.maps.details_open = false;
                self.maps.reveal(self.maps.selected.clone());
                // (The keys go back to the map's card, drawn again next frame.)
                ui.memory_mut(|memory| memory.request_focus(map_card_id(&self.maps.selected)));
            }
            ui.add_space(space::S);
            self.map_details(ui, ui.available_height(), idle);
            return;
        }
        self.maps_toolbar(ui);
        // F marks the chosen map a favourite, or no longer one (not while a field is typed in).
        if self.search_shortcuts_allowed(ui) && !ui.ctx().text_edit_focused() && !self.maps.selected.is_empty()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
            self.push(Action::Maps(maps::Action::Favourite(self.maps.selected.clone())));
        }
        let visible = self.maps.visible(&self.config.maps);
        self.maps.reconcile_selection(&self.config.maps);
        let height = ui.available_height().max(80.0);
        if wide {
            let details = library::details_width(ui.available_width());
            let gap = space::L;
            let library = (ui.available_width() - details - gap).max(1.0);
            let top = ui.cursor().min;
            let left = Rect::from_min_size(top, vec2(library, height));
            let right = Rect::from_min_size(pos2(top.x + library + gap, top.y), vec2(details, height));
            ui.scope_builder(egui::UiBuilder::new().max_rect(left).layout(Layout::top_down(Align::Min)), |ui| self.map_library(ui, &visible, height));
            ui.scope_builder(egui::UiBuilder::new().max_rect(right).layout(Layout::top_down(Align::Min)), |ui| self.map_details(ui, height, idle));
            ui.allocate_rect(left.union(right), Sense::hover());
        } else {
            self.map_library(ui, &visible, height);
        }
        self.map_menu(ui, wide, idle);
    }

    /// The map menu while it is open: built from the map as it is now, what it says done.
    fn map_menu(&mut self, ui: &Ui, wide: bool, idle: bool) {
        let ctx = ui.ctx().clone();
        let Some(key) = menu::target(&ctx, map_menu_id()) else { return };
        let Some(entry) = self.maps.catalogue.entries.iter().find(|entry| entry.key == key).cloned() else {
            menu::close(&ctx, map_menu_id());
            return;
        };
        let entries = self.map_menu_entries(&entry, wide, idle);
        match menu::show(ui, map_menu_id(), &entries) {
            Some(MapChoice::Details) => self.maps.details_open = true,
            Some(MapChoice::Do(action)) => self.push(action),
            None => {}
        }
    }

    /// What can be done with a map, as its details offer it: play it (or what puts right why it
    /// cannot be played), set up a skirmish on it, edit it or a copy; favourite it, offer it in
    /// battles or not; its source, its files; remove its pack, or the player's own map. What
    /// cannot apply to it is left out (a campaign map is never offered in battles); what cannot
    /// be done now says why.
    fn map_menu_entries(&self, entry: &Entry, wide: bool, idle: bool) -> Menu<MapChoice> {
        let preferences = &self.config.maps;
        let mut menu = Menu::new(entry.title.clone(), format!("{} · {}", map_detail(entry, self.maps.size_of(entry)), t(entry.status(preferences))));
        if !wide {
            menu.add(n("VIEW DETAILS"), Icon::Details, MapChoice::Details).keys("Enter");
            menu.rule();
        }
        let mounted = entry.active && !entry.shadowed;
        match self.map_fix(entry) {
            // (What puts it right, in the place of the battles it cannot have.)
            Some(fix) => {
                let blocked = self.fix_blocked(&fix, idle);
                let icon = match &fix.action { Action::EnableMod(_) => Icon::Switch(true), Action::Maps(maps::Action::Toggle(_)) => Icon::Eye(true), Action::Maps(maps::Action::Show(_)) => Icon::Details, _ => Icon::Play };
                menu.add_text(fix.label, icon, MapChoice::Do(fix.action)).main().unless(blocked);
            }
            None => {
                let why = self.map_blocked(entry, idle);
                menu.add(n("QUICK BATTLE"), Icon::Play, MapChoice::Do(Action::Maps(maps::Action::Play(entry.key.clone())))).main().unless(why);
                menu.add(n("SET UP SKIRMISH"), Icon::Setup, MapChoice::Do(Action::Maps(maps::Action::Skirmish(entry.key.clone())))).unless(why);
            }
        }
        menu.add(edit_label(entry), Icon::Edit, MapChoice::Do(Action::Maps(maps::Action::Edit(entry.key.clone())))).unless(self.edit_blocked(entry, idle));
        menu.rule();
        let favourite = preferences.is_favourite(&entry.stem);
        let (label, star) = if favourite { (n("Remove from favourites"), false) } else { (n("Add to favourites"), true) };
        menu.add(label, Icon::Star(star), MapChoice::Do(Action::Maps(maps::Action::Favourite(entry.key.clone())))).keys("F");
        // (Hidden from battles: a map for battles only, its source on; offered again, above.)
        if !entry.campaign && entry.players >= 2 && mounted && preferences.is_enabled(&entry.layer, &entry.stem) {
            menu.add(n("HIDE FROM BATTLES"), Icon::Eye(false), MapChoice::Do(Action::Maps(maps::Action::Toggle(entry.key.clone())))).unless(if idle { None } else { self.maps_busy_reason() });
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
            menu.add(remove_label(entry), Icon::Remove, MapChoice::Do(Action::Maps(maps::Action::RemovePack(entry.layer.clone())))).danger().unless(self.map_work_blocked());
        }
        menu
    }

    /// Why no battle can start now, whatever the map: no game found, the game running, map, mod
    /// or Supreme Commander work under way.
    fn battle_blocked(&self, idle: bool) -> Option<&'static str> {
        if self.detection.install().is_none() { Some(t("Find your Total Annihilation install on the Play page first.")) }
            else if self.game_running() { Some(t("The game is running.")) }
            else if !idle { Some(t("Wait for the current map or mod work to finish.")) }
            else { self.map_work_blocked() }
    }

    /// Why no battle can start on `entry` now: [`Self::battle_blocked`], then the map's own state.
    fn map_blocked(&self, entry: &Entry, idle: bool) -> Option<&'static str> {
        let mounted = entry.active && !entry.shadowed;
        self.battle_blocked(idle)
            .or_else(|| (mounted && entry.unreadable.is_some()).then(|| t(UNREADABLE)))
            .or_else(|| (!entry.available(&self.config.maps)).then(|| t(entry.status(&self.config.maps))))
    }

    /// Why `entry` cannot be opened in the editor now.
    fn edit_blocked(&self, entry: &Entry, idle: bool) -> Option<&'static str> {
        if self.detection.install().is_none() { Some(t("Find your Total Annihilation install on the Play page first.")) }
            else if !idle { self.maps_busy_reason() }
            else if let Some(busy) = self.map_work_blocked() { Some(busy) }
            else if !(entry.active && !entry.shadowed) { Some(t(entry.status(&self.config.maps))) }
            else if entry.unreadable.is_some() { Some(t(UNREADABLE)) }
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

    /// Why `fix` cannot be done now: the game cannot start (for a campaign), or map work under way.
    fn fix_blocked(&self, fix: &Fix, idle: bool) -> Option<&'static str> {
        if fix.starts_game { self.battle_blocked(idle) } else if !idle { self.maps_busy_reason() } else { None }
    }

    /// Why the maps cannot be played or edited now, nor a map pack removed, if they cannot: map or
    /// mod work under way, the game running, or Supreme Commander's maps being made (their pack is
    /// replaced as they finish, and the game does not start meanwhile).
    fn map_work_blocked(&self) -> Option<&'static str> {
        self.maps_busy_reason().or_else(|| self.supcom.importing().then(|| t("Wait for the Supreme Commander maps being made, then try again.")))
    }

    /// The page's title, and what it does to the library as a whole: import maps, make a new
    /// one, look again.
    fn maps_header(&mut self, ui: &mut Ui, short: bool, idle: bool) {
        let game = self.detection.install().is_some();
        let busy = self.maps_busy_reason();
        super::library_header(ui, n("MAPS"), n("Explore your installed worlds, manage battle maps and create your own."), short,
            &["IMPORT MAPS…", "SUPREME COMMANDER…", "NEW MAP", "RESCAN"], |ui, height| {
            if ui.add_enabled(idle, ActionButton::primary("IMPORT MAPS…").height(height)).hover_tip(t("Add maps from map archives (UFO, HPI, ZIP, 7z or RAR), one or several. You can also drop them on this page."))
                .disabled_tip(busy.unwrap_or_default()).clicked() {
                self.push(Action::Maps(maps::Action::Browse));
            }
            // (Open whatever else is under way: the dialog says why an import cannot start.)
            if ui.add(ActionButton::secondary("SUPREME COMMANDER…").height(height))
                .hover_tip(t(crate::supcom::BUTTON_TIP)).clicked() {
                self.push(Action::SupcomOpen(crate::supcom::Tab::Maps));
            }
            let new_map_why = if !game { Some(t("Find your Total Annihilation install on the Play page first.")) } else { self.map_work_blocked() };
            if ui.add_enabled(idle && new_map_why.is_none(), ActionButton::secondary("NEW MAP").height(height)).hover_tip(t("Open the map editor on a new map."))
                .disabled_tip(new_map_why.unwrap_or_default()).clicked() {
                self.push(Action::Maps(maps::Action::New));
            }
            if ui.add_enabled(idle, ActionButton::secondary("RESCAN").height(height)).hover_tip(t("Look through your game, mods and map packs again (F5)."))
                .disabled_tip(busy.unwrap_or_default()).clicked() {
                self.push(Action::Maps(maps::Action::Rescan));
            }
        });
    }

    /// What an import or a scan came to (until dismissed), and sources that could not be read.
    fn maps_feedback(&mut self, ui: &mut Ui) {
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
                for warning in &self.maps.catalogue.warnings { super::wrapped(ui, warning, AMBER); }
            });
        }
    }

    /// The search, the filters, the order and the view, and how many maps they leave. Their rows
    /// reach both edges of the page: on a wide page the search and the states, RANDOM and the
    /// view at its right; under them the filters and the order, the count at its right. Where
    /// there is less room the filters fill a row of their own, the order, RANDOM and the view
    /// after them.
    fn maps_toolbar(&mut self, ui: &mut Ui) {
        let shortcuts = self.search_shortcuts_allowed(ui);
        let width = ui.available_width();
        let filters = [(Filter::All, n("ALL")), (Filter::Available, n("AVAILABLE")), (Filter::Unavailable, n("UNAVAILABLE")), (Filter::Campaign, n("CAMPAIGN"))];
        let views = [(View::Grid, n("CARDS")), (View::List, n("LIST"))];
        let hint = t("Search maps, worlds or sources…");
        let mut worlds: Vec<String> = self.maps.catalogue.entries.iter().map(|entry| entry.planet.clone()).filter(|planet| !planet.is_empty()).collect();
        worlds.sort_by_key(|world| world.to_lowercase());
        worlds.dedup();
        // (The sources by name: the game's own maps by where they come from, Core Contingency's
        // and Battle Tactics' apart from TA's.)
        let sources: Vec<String> = self.maps.catalogue.entries.iter().map(|entry| entry.source.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let shown = self.maps.visible(&self.config.maps).len();
        let total = self.maps.catalogue.entries.len();
        let any = t("Any").to_string();
        let players = [(Players::Any, any.clone()), (Players::Two, "2".into()), (Players::Four, "3–4".into()), (Players::Many, "5+".into())];
        let sizes = [(Size::Any, any.clone()), (Size::Small, t("Small").into()), (Size::Medium, t("Medium").into()), (Size::Large, t("Large").into()), (Size::Huge, t("Huge").into())];
        // (Worlds and sources by their place in the list, the first being all of them.)
        let world_choices: Vec<(usize, String)> = std::iter::once((0, t("All").to_string())).chain(worlds.iter().cloned().enumerate().map(|(at, world)| (at + 1, world))).collect();
        let source_choices: Vec<(usize, String)> = std::iter::once((0, t("All").to_string())).chain(sources.iter().cloned().enumerate().map(|(at, name)| (at + 1, name))).collect();
        let sorts = [(Sort::Name, t("Name").to_string()), (Sort::Players, t("Players").into()), (Sort::Size, t("Size").into()), (Sort::Recent, t("Last played").into()), (Sort::Source, t("Source").into())];
        let wide = |ui: &Ui, label: &str, names: Vec<&String>| widgets::combo_width(ui, names.into_iter().map(|name| format!("{label}  {name}")), 90.0);
        let combo = |width: f32| library::Tool::new(width).grow(library::Grow::Full);
        let count = RichText::new(tf("{n} of {total} maps", &[("n", &shown), ("total", &total)])).color(STEEL).size(12.0);
        // (As wide as it is with every map shown: the count changing never moves the row.)
        let count_room = widgets::galley(ui, RichText::new(tf("{n} of {total} maps", &[("n", &total), ("total", &total)])).size(12.0)).size().x + 4.0;
        let clear_room = widgets::galley(ui, RichText::new(t("CLEAR FILTERS")).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0))).size().x + 4.0;
        let random_room = widgets::galley(ui, RichText::new(t("RANDOM")).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.8))).size().x + 30.0;
        let star_room = widgets::CONTROL_HEIGHT + 2.0;
        let ((tabs_least, tabs_room), (views_least, views_room)) = (library::segmented_width(ui, &filters.map(|(_, label)| label)), library::segmented_width(ui, &views.map(|(_, label)| label)));
        const GAP: f32 = 8.0;
        const SEARCH: f32 = 220.0;
        // Wide: the search, the states, RANDOM and the view on one row.
        let one_row = width >= SEARCH + 80.0 + tabs_room + random_room + views_room + 4.0 * GAP;
        let mut tools = Vec::new();
        let narrow = width < 720.0;
        let search_tool = if narrow { library::Tool::new(width) } else { library::Tool::new(SEARCH).grow(library::Grow::Up(if one_row { 460.0 } else { f32::INFINITY })) };
        tools.push(search_tool); // 0
        tools.push(if narrow { library::Tool::new(width).row() } else { library::Tool::new(tabs_least).grow(library::Grow::Up(tabs_room)) }); // 1
        let first_filter = tools.len();
        tools.push(combo(wide(ui, t("PLAYERS"), players.iter().map(|(_, name)| name).collect())).row()); // 2
        tools.push(combo(wide(ui, t("SIZE"), sizes.iter().map(|(_, name)| name).collect()))); // 3
        tools.push(combo(wide(ui, t("WORLD"), world_choices.iter().map(|(_, name)| name).collect()).min(190.0))); // 4
        tools.push(combo(wide(ui, t("SOURCE"), source_choices.iter().map(|(_, name)| name).collect()).min(210.0))); // 5
        tools.push(library::Tool::new(star_room)); // 6
        tools.push(combo(wide(ui, t("ORDER"), sorts.iter().map(|(_, name)| name).collect()))); // 7
        let (random_at, views_at) = if one_row {
            // (After the states, at the first row's right end.)
            tools.insert(first_filter, library::Tool::new(random_room).right());
            tools.insert(first_filter + 1, library::Tool::new(views_room).right());
            (first_filter, first_filter + 1)
        } else {
            tools.push(library::Tool::new(random_room));
            tools.push(library::Tool::new(views_least).grow(library::Grow::Up(views_room)));
            (tools.len() - 2, tools.len() - 1)
        };
        tools.push(library::Tool::new(clear_room).right());
        tools.push(library::Tool::new(count_room).right());
        let (clear_at, count_at) = (tools.len() - 2, tools.len() - 1);
        // (A filter's place among the tools, from 2 on: shifted where RANDOM and the view went first.)
        let filter = |at: usize| if one_row && at >= first_filter + 2 { at - 2 } else { at };
        let filtered = self.maps.filtered() && shown > 0;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            library::toolbar(ui, &tools, GAP, |ui, at, room| {
                let height = widgets::CONTROL_HEIGHT;
                if at == random_at {
                    if ui.add(ActionButton::secondary("RANDOM").size(room, height)).hover_tip(t("Choose one of these maps at random")).clicked() {
                        self.push(Action::Maps(maps::Action::Random));
                    }
                    return;
                }
                if at == views_at {
                    ui.allocate_ui(vec2(room, height), |ui| widgets::segmented_fill(ui, &mut self.maps.view, &views));
                    return;
                }
                if at == clear_at {
                    ui.allocate_ui_with_layout(vec2(room, height), Layout::right_to_left(Align::Center), |ui| {
                        // (Not while the library itself says nothing matches: its CLEAR FILTERS is there.)
                        if filtered && widgets::text_link(ui, "CLEAR FILTERS").clicked() { self.maps.clear_filters(); }
                    });
                    return;
                }
                if at == count_at {
                    ui.allocate_ui_with_layout(vec2(room, height), Layout::right_to_left(Align::Center), |ui| {
                        ui.add(egui::Label::new(count.clone()).extend());
                    });
                    return;
                }
                match filter(at) {
                    0 => { library::search(ui, &mut self.maps.query, Id::new("map_library_search"), hint, room, shortcuts); }
                    1 => {
                        ui.allocate_ui(vec2(room, height), |ui| widgets::segmented_fill(ui, &mut self.maps.filter, &filters));
                    }
                    2 => { library::choice(ui, "map_players", room, t("PLAYERS"), &mut self.maps.players, &players); }
                    3 => {
                        library::choice(ui, "map_size", room, t("SIZE"), &mut self.maps.size, &sizes)
                            .hover_tip(t("By the longer side: small up to 8, medium up to 12, large up to 20, huge beyond."));
                    }
                    4 => {
                        let mut world = worlds.iter().position(|world| *world == self.maps.world).map_or(0, |at| at + 1);
                        if library::choice(ui, "map_world", room, t("WORLD"), &mut world, &world_choices).changed() {
                            self.maps.world = world.checked_sub(1).and_then(|at| worlds.get(at)).cloned().unwrap_or_default();
                        }
                    }
                    5 => {
                        let mut source = sources.iter().position(|name| *name == self.maps.source).map_or(0, |at| at + 1);
                        if library::choice(ui, "map_source", room, t("SOURCE"), &mut source, &source_choices).changed() {
                            self.maps.source = source.checked_sub(1).and_then(|at| sources.get(at)).cloned().unwrap_or_default();
                        }
                    }
                    6 => { library::star_button(ui, &mut self.maps.favourites, t("Favourites only")).hover_tip(t("Show only your favourite maps")); }
                    _ => { library::choice(ui, "map_sort", room, t("ORDER"), &mut self.maps.sort, &sorts); }
                }
            });
        });
        ui.add_space(space::S);
    }

    /// The maps on show, as cards or as the rows of a list.
    fn map_library(&mut self, ui: &mut Ui, visible: &[usize], height: f32) {
        // (Still being looked through: the cards to come, not a word that there are none.)
        if visible.is_empty() && self.maps.catalogue.entries.is_empty() && (self.maps.busy() || self.maps.loaded_for.is_none()) {
            let width = library::grid_width(ui.available_width());
            library::skeleton(ui, library::layout(width, 170.0, WELL, 50.0, 12.0), height, WELL);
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
            let idle = !self.maps.busy() && !self.installer.busy() && !self.game_running();
            let (filtered, busy) = (self.maps.filtered(), self.maps_busy_reason());
            let clear = library::no_results_with(ui, mark, &words, filtered, |ui| {
                // (With no maps at all, what brings some: the header's IMPORT MAPS… again.)
                if none && ui.add_enabled(idle, ActionButton::primary("IMPORT MAPS…").height(widgets::CONTROL_HEIGHT))
                    .hover_tip(t("Add maps from map archives (UFO, HPI, ZIP, 7z or RAR), one or several. You can also drop them on this page."))
                    .disabled_tip(busy.unwrap_or_default()).clicked() {
                    self.push(Action::Maps(maps::Action::Browse));
                }
            });
            if clear { self.maps.clear_filters(); }
            return;
        }
        let reveal = self.maps.take_selection_to_reveal().and_then(|key| visible.iter().position(|index| self.maps.catalogue.entries[*index].key == key));
        let width = library::grid_width(ui.available_width());
        let view = self.maps.view;
        let layout = match view {
            View::Grid => library::layout(width, library::card_least(width, 170.0), WELL, 50.0, 12.0),
            View::List => library::rows(width, 58.0, 0.0),
        };
        let well = ((layout.card.x - 12.0) * WELL).round();
        // The favourites first, then TA Reborn's own maps, then the rest for battles, the
        // campaigns' missions last (`visible`'s order).
        let [favourites, reborn, others, missions] = self.maps.groups(visible, &self.config.maps);
        let sections = [
            Section { title: n("YOUR FAVOURITES"), note: None, count: favourites, accent: AMBER_BRIGHT, star: true },
            Section { title: n("TA REBORN MAPS"), note: Some(n("Made for TA Reborn: optimised for its engine, balanced for every start")), count: reborn, accent: AMBER, star: false },
            Section { title: n("MORE MAPS"), note: None, count: others, accent: TEXT, star: false },
            Section { title: n("CAMPAIGN MISSIONS"), note: Some(n("Played through their campaigns")), count: missions, accent: SKY, star: false },
        ];
        let mut chosen = None;
        let mut opened = false;
        let mut focused = None;
        let mut starred = None;
        let mut asked = None;
        library::sections(ui, Id::new("map_library_grid"), &sections, layout, height, reveal, |ui, at, rect| {
            let index = visible[at];
            let (picture, failed) = self.maps.thumb(index);
            let entry = &self.maps.catalogue.entries[index];
            let preferences = &self.config.maps;
            let size = self.maps.size_of(entry);
            let facts = map_detail(entry, size);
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
                library::Column { text: &entry.planet, width: 150.0 },
                library::Column { text: &entry.source, width: 190.0 },
            ];
            let wide = view == View::List && library::shows_columns(rect.width(), 1.3, &columns);
            let detail = if wide && !entry.blurb.is_empty() { entry.blurb.clone() } else { facts.clone() };
            // (On a card the star is its own button, over the picture.)
            let card = Card { title: &entry.title, detail: &detail, lamps: &[lamp(entry, preferences)],
                star: favourite && view == View::List, selected: entry.key == self.maps.selected, spoken: &spoken,
                ribbon: entry.ribbon() };
            let id = map_card_id(&entry.key);
            let paint = |ui: &Ui, frame: Rect| library::picture(ui, frame, picture.as_ref(), failed);
            let response = match view {
                View::Grid => library::card(ui, id, rect, well, card, paint),
                View::List => library::picture_row_columns(ui, id, rect, 1.3, card, &columns, paint),
            };
            if view == View::Grid && favourite_star(ui, id, rect, favourite, response.hovered()) {
                starred = Some(entry.key.clone());
            }
            if let Some((at, keys)) = menu::asked(ui, &response) {
                asked = Some((entry.key.clone(), at, keys.then_some(response.id)));
            }
            if response.clicked() { chosen = Some(entry.key.clone()); opened = true; }
            if response.has_focus() {
                // (egui moves the keys between cards at the end of a frame and reports no
                // gained focus for it: the card that has them is followed instead.)
                if self.maps.focused.as_ref() != Some(&entry.key) { response.scroll_to_me(None); }
                focused = Some(entry.key.clone());
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) { opened = true; }
            }
            response.hover_tip(format!("{}\n{} · {status}", entry.title, entry.source))
        });
        if focused != self.maps.focused {
            if let Some(key) = &focused { self.maps.selected = key.clone(); }
            self.maps.focused = focused;
        }
        if let Some(key) = chosen { self.maps.selected = key; }
        if opened { self.maps.details_open = true; }
        if let Some(key) = starred { self.push(Action::Maps(maps::Action::Favourite(key))); }
        // A right-click (or Shift+F10) chooses the map and opens what can be done with it.
        if let Some((key, at, from)) = asked {
            self.maps.selected = key.clone();
            menu::open(ui.ctx(), map_menu_id(), &key, at, from);
        }
    }

    /// The chosen map: its picture with the start positions first, as large as the pane lets it
    /// be, then its name, state and what can be done with it, its facts and words. Taking the
    /// page on a wide narrow window, the picture stands at the left of the rest.
    fn map_details(&mut self, ui: &mut Ui, height: f32, idle: bool) {
        let Some(entry) = self.maps.catalogue.entries.iter().find(|entry| entry.key == self.maps.selected).cloned() else {
            // (Nothing said beside a library that shows none: it says why.)
            if !self.maps.visible(&self.config.maps).is_empty() { super::wrapped(ui, t("Choose a map to see it here."), STEEL); }
            return;
        };
        let (picture, failed) = self.maps.details_picture();
        let cells = self.maps.details.size(&entry.picture).or_else(|| self.maps.thumbs.size(&entry.picture));
        let mut area = egui::ScrollArea::vertical().id_salt(("map_details", &entry.key)).max_height(height).min_scrolled_height(0.0).auto_shrink([false, false]);
        if let Some(offset) = self.capture_scroll { area = area.vertical_scroll_offset(offset); }
        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| widgets::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let width = ui.available_width();
            if width >= 680.0 {
                // (Room for two columns: the picture at the left, the rest beside it.)
                let gap = space::XL;
                let left = ((width - gap) * 0.5).floor();
                let right = (width - gap - left).max(1.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(vec2(left, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(left);
                        map_picture(ui, &entry, picture.as_ref(), failed, cells, (height - 40.0).clamp(150.0, 640.0));
                    });
                    ui.allocate_ui_with_layout(vec2(right, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(right);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        self.map_heading(ui, &entry, idle);
                        ui.add_space(space::M);
                        self.map_about(ui, &entry, cells);
                    });
                });
            } else {
                // (The picture as tall as leaves the name and the buttons in view under it.)
                map_picture(ui, &entry, picture.as_ref(), failed, cells, (height - 230.0).min(height * 0.55 - 20.0).clamp(140.0, 560.0));
                ui.add_space(space::S);
                self.map_heading(ui, &entry, idle);
                ui.add_space(space::M);
                self.map_about(ui, &entry, cells);
            }
        }));
    }

    /// The details' title, state and actions.
    fn map_heading(&mut self, ui: &mut Ui, entry: &Entry, idle: bool) {
        ui.horizontal_top(|ui| {
            let star = widgets::CONTROL_HEIGHT + 2.0;
            let room = (ui.available_width() - star - space::S).max(1.0);
            ui.allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(room);
                ui.add(egui::Label::new(RichText::new(&entry.title).font(display(24.0)).color(TEXT_BRIGHT)).wrap());
            });
            let mut favourite = self.config.maps.is_favourite(&entry.stem);
            let label = t(if favourite { "Remove from favourites" } else { "Add to favourites" });
            if library::star_button(ui, &mut favourite, label).hover_tip(label).clicked() {
                self.push(Action::Maps(maps::Action::Favourite(entry.key.clone())));
            }
        });
        let preferences = &self.config.maps;
        ui.horizontal_wrapped(|ui| {
            widgets::pill(ui, entry.status(preferences), lamp(entry, preferences));
            ui.label(RichText::new(&entry.source).color(STEEL));
        });
        if let Some(why) = &entry.unreadable {
            super::wrapped(ui, &tf("This map's terrain could not be read: {why}", &[("why", why)]), RED);
        }
        ui.add_space(space::S);
        self.map_actions(ui, entry, idle);
    }

    /// The details' facts, the map's own words and where it comes from; first, on TA Reborn's
    /// own maps and those made from Supreme Commander's, what they are.
    fn map_about(&mut self, ui: &mut Ui, entry: &Entry, cells: Option<(u32, u32)>) {
        if entry.reborn() {
            reborn_banner(ui);
            ui.add_space(space::XS);
        } else if entry.origin == ta_data::map::Origin::SupremeCommander {
            supcom_banner(ui);
            ui.add_space(space::XS);
        }
        self.map_facts(ui, entry, cells);
        if !entry.blurb.is_empty() {
            ui.add_space(space::XS);
            super::wrapped(ui, &entry.blurb, TEXT);
        }
        ui.add_space(space::S);
        self.map_notes(ui, entry);
    }

    /// What the details offer: QUICK BATTLE (its ▾ beside it) and SET UP SKIRMISH, or in their
    /// place what puts right why the map cannot be played; the editor; hiding it from battles.
    /// Each row's buttons share it where they fit on it, QUICK BATTLE taking what is spare;
    /// where they do not, each has a row of its own, as wide as the pane. Why battles cannot
    /// start (no game found, a battle under way) is said under them, not only in their tips.
    fn map_actions(&mut self, ui: &mut Ui, entry: &Entry, idle: bool) {
        const GAP: f32 = 8.0;
        const TALL: f32 = 34.0;
        let options = self.maps.take_quick_battle();
        let mounted = entry.active && !entry.shadowed;
        let why = self.map_blocked(entry, idle);
        let fix = self.map_fix(entry);
        let width = ui.available_width();
        let natural = |ui: &Ui, label: &str| widgets::galley(ui, RichText::new(t(label)).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.8))).size().x + 30.0;
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        match &fix {
            Some(fix) => {
                let blocked = self.fix_blocked(fix, idle);
                let button = ui.add_enabled(blocked.is_none(), ActionButton::primary(&fix.label).size(width, TALL));
                if button.hover_tip(&fix.tip).disabled_tip(blocked.unwrap_or_default()).clicked() { self.push(fix.action.clone()); }
            }
            None => {
                // (Side by side where both keep their lettering clear of their ends; SET UP
                // SKIRMISH as wide as it would be alone where there is the room, QUICK BATTLE
                // taking the rest.)
                let (setup_least, battle_least) = (natural(ui, "SET UP SKIRMISH") - 10.0, natural(ui, "QUICK BATTLE") - 10.0 + 2.0 + MORE);
                let paired = battle_least + GAP + setup_least <= width;
                let setup_width = natural(ui, "SET UP SKIRMISH").max(110.0).min(width - GAP - battle_least).max(setup_least);
                let setup = |this: &mut Self, ui: &mut Ui, room: f32| {
                    let setup = ui.add_enabled(why.is_none(), ActionButton::secondary("SET UP SKIRMISH").size(room, TALL));
                    let setup = match why { Some(why) => setup.disabled_tip(why), None => setup.hover_tip(t("Choose the players, teams and rules on the game's skirmish page, with this map chosen")) };
                    if setup.clicked() { this.push(Action::Maps(maps::Action::Skirmish(entry.key.clone()))); }
                };
                if paired {
                    ui.horizontal(|ui| {
                        self.quick_battle_button(ui, entry, why, idle, vec2(width - GAP - setup_width, TALL), options);
                        setup(self, ui, setup_width);
                    });
                } else {
                    self.quick_battle_button(ui, entry, why, idle, vec2(width, TALL), options);
                    setup(self, ui, width);
                }
            }
        }
        // The editor and hiding it from battles, lower: housekeeping, not the battle.
        let edit_why = self.edit_blocked(entry, idle);
        let hide = mounted && !entry.campaign && entry.players >= 2 && self.config.maps.is_enabled(&entry.layer, &entry.stem);
        let (edit_width, hide_width) = (natural(ui, edit_label(entry)), if hide { natural(ui, "HIDE FROM BATTLES") } else { 0.0 });
        let squeezed = edit_width + GAP + hide_width > width;
        let paired = !hide || edit_width + GAP + hide_width - 20.0 <= width;
        let (edit_width, hide_width) = if hide && paired && squeezed { (edit_width - 10.0, hide_width - 10.0) } else { (edit_width, hide_width) };
        let spare = if hide && paired { (width - edit_width - GAP - hide_width) * 0.5 } else { 0.0 };
        let edit = |this: &mut Self, ui: &mut Ui, room: f32| {
            let tip = if entry.own { t("Open this map of yours in the map editor: saving it saves over it") }
                else { t("Open a copy of this map in the map editor: saving it makes a map pack of your own") };
            let edit = ui.add_enabled(edit_why.is_none(), ActionButton::secondary(edit_label(entry)).size(room, widgets::CONTROL_HEIGHT));
            if edit.hover_tip(tip).disabled_tip(edit_why.unwrap_or_default()).clicked() {
                this.push(Action::Maps(maps::Action::Edit(entry.key.clone())));
            }
        };
        // (Hidden, it is offered again where its battles would be: above.)
        let hide_button = |this: &mut Self, ui: &mut Ui, room: f32| {
            let toggle = ui.add_enabled(idle, ActionButton::secondary("HIDE FROM BATTLES").size(room, widgets::CONTROL_HEIGHT));
            if toggle.hover_tip(t("Hidden, this map is not offered when you choose one for a battle (this commander only). Campaigns, saved games and its files are kept."))
                .disabled_tip(this.maps_busy_reason().unwrap_or_default()).clicked() {
                this.push(Action::Maps(maps::Action::Toggle(entry.key.clone())));
            }
        };
        match (hide, paired) {
            (false, _) => edit(self, ui, edit_width.max(if fix.is_some() { 0.0 } else { 110.0 })),
            (true, true) => {
                ui.horizontal(|ui| {
                    edit(self, ui, edit_width + spare);
                    hide_button(self, ui, hide_width + spare);
                });
            }
            (true, false) => {
                edit(self, ui, width);
                hide_button(self, ui, width);
            }
        }
        // (A button held back says why in its tip; why battles cannot start at all is said here.)
        if fix.is_none() && let Some(why) = self.battle_blocked(idle) {
            ui.add(egui::Label::new(RichText::new(why).color(STEEL).size(12.5)).wrap());
        }
    }

    /// QUICK BATTLE and its ▾ (the opponents, their difficulty and bonus, SURPRISE ME), side by
    /// side, `size` across together; its `options` opened now, where they were asked for with the
    /// map (the Play page's map of the day).
    fn quick_battle_button(&mut self, ui: &mut Ui, entry: &Entry, why: Option<&str>, idle: bool, size: egui::Vec2, options: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let play = ui.add_enabled(why.is_none(), ActionButton::primary("QUICK BATTLE").size((size.x - 2.0 - MORE).max(110.0), size.y));
            let play = match why { Some(why) => play.disabled_tip(why), None => play.hover_tip(self.quick_battle_tip(entry.players)) };
            if play.clicked() { self.push(Action::Maps(maps::Action::Play(entry.key.clone()))); }
            // (Held back with QUICK BATTLE: its options are that battle's.)
            let more = widgets::glyph_button(ui, widgets::Glyph::Down, vec2(MORE, play.rect.height()), widgets::Tone::Primary, why.is_none());
            ui.ctx().accesskit_node_builder(more.id, |node| node.set_label(t("Quick battle options")));
            let more = match why { Some(why) => more.disabled_tip(why), None => more.hover_tip(t("Opponents, difficulty and bonus, and SURPRISE ME")) };
            if options && why.is_none() {
                egui::Popup::open_id(ui.ctx(), quick_battle_menu_id());
                // (With the keys or a pad, Enter or A then fights it.)
                if crate::pad::keys_in_use(ui.ctx()) { play.request_focus(); }
            }
            egui::Popup::menu(&more).id(quick_battle_menu_id()).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::BOTTOM_END)
                .width(300.0_f32.min(ui.ctx().content_rect().width() - 24.0))
                .show(|ui| self.quick_battle_options(ui, entry.players, idle));
        });
    }

    /// QUICK BATTLE's tip: who fights whom on a map of `starts` start positions (their
    /// difficulty with their bonus, where they have one, as a battle's players are named).
    fn quick_battle_tip(&self, starts: usize) -> String {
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

    /// The ▾'s options: the opponents (as many as a map of `starts` start positions has room for),
    /// their difficulty and their bonus, kept for this commander; SURPRISE ME.
    fn quick_battle_options(&mut self, ui: &mut Ui, starts: usize, idle: bool) {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            let side = t(self.allegiance().label());
            ui.add(egui::Label::new(RichText::new(tf("You play {side}, your commander's side.", &[("side", &side)])).color(TEXT)).wrap());
            ui.label(widgets::caption("OPPONENTS"));
            let most = starts.saturating_sub(1).clamp(1, 9);
            if most == 1 {
                // (No choice to make: said, the choice kept for maps with room for more.)
                ui.add(egui::Label::new(RichText::new(t("One: this map has room for no more.")).color(STEEL)).wrap());
            } else {
                let labels: Vec<String> = (1..=most).map(|count| count.to_string()).collect();
                let options: Vec<(usize, &str)> = labels.iter().enumerate().map(|(at, label)| (at + 1, label.as_str())).collect();
                let mut opponents = self.config.maps.quick_battle.opponents_on(starts);
                if widgets::segmented_fill(ui, &mut opponents, &options).hover_tip(t("Computer players, allied against you (as many as this map has room for)")).changed() {
                    self.config.maps.quick_battle.opponents = opponents as u8;
                }
            }
            ui.label(widgets::caption("DIFFICULTY"));
            let mut level = self.config.maps.quick_battle.level();
            if widgets::segmented_fill(ui, &mut level, &[("easy", "EASY"), ("normal", "NORMAL"), ("hard", "HARD")]).changed() {
                self.config.maps.quick_battle.difficulty = level.to_string();
            }
            // (Their bonus, as the skirmish page gives each computer player one: every opponent's.)
            ui.label(widgets::caption("BONUS"));
            let mut bonus = self.config.maps.quick_battle.bonus();
            let options = ta_config::maps::BONUSES.map(|percent| (percent, bonus_name(percent)));
            if widgets::segmented_fill(ui, &mut bonus, &options).hover_tip(t("Extra income and build power for the computer players, for a harder fight: they make this much more metal and energy, from their buildings and from what they reclaim, and their builders and factories build this much faster, at the same prices. Their storage and their units' health, speed and weapons are unchanged. A bonus is shown with the battle's results and statistics and in its saved games and replays.")).changed() {
                self.config.maps.quick_battle.bonus = bonus;
            }
            ui.add(egui::Label::new(RichText::new(t("Kept for this commander's quick battles.")).small().color(STEEL)).wrap());
            ui.separator();
            let why = self.battle_blocked(idle);
            if ui.add_enabled(why.is_none(), ActionButton::secondary("SURPRISE ME").size(ui.available_width(), 30.0))
                .hover_tip(t("A quick battle on one of your favourite maps, chosen at random (any map for battles while you have none)"))
                .disabled_tip(why.unwrap_or_default()).clicked() {
                self.push(Action::Maps(maps::Action::Surprise));
                ui.close();
            }
        });
    }

    fn map_facts(&self, ui: &mut Ui, entry: &Entry, cells: Option<(u32, u32)>) {
        let size = cells.map(maps::units).or(entry.typed);
        let dash = "—".to_string();
        // (Whole numbers, as the game's skirmish page shows them.)
        let whole = |value: f64| format!("{value:.0}");
        let facts = [
            (n("PLAYERS"), if entry.players >= 2 { entry.players.to_string() } else { t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string() }),
            (n("SIZE"), size.map_or_else(|| if entry.size.is_empty() { dash.clone() } else { entry.size.clone() }, |(w, h)| format!("{w} × {h}"))),
            (n("WORLD"), if entry.planet.is_empty() { dash.clone() } else { entry.planet.clone() }),
            (n("WIND"), format!("{}–{}", whole(entry.min_wind / 100.0), whole(entry.max_wind / 100.0))),
            (n("TIDAL"), whole(entry.tidal)),
            (n("GRAVITY"), whole(entry.gravity)),
        ];
        let width = ui.available_width();
        let columns = if width >= 330.0 { 3 } else { 2 };
        let gap = space::M;
        let cell = ((width - gap * (columns - 1) as f32) / columns as f32).floor().max(1.0);
        for row in facts.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (caption, value) in row { library::fact(ui, cell, caption, value); }
            });
        }
        if entry.lava || entry.water_damage > 0.0 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if entry.water_damage > 0.0 { widgets::tag(ui, &tf("ACID SEA · {n} DAMAGE A SECOND", &[("n", &whole(entry.water_damage))]), RED); }
                if entry.lava { widgets::tag(ui, n("LAVA WORLD"), AMBER); }
            });
        }
    }

    fn map_notes(&mut self, ui: &mut Ui, entry: &Entry) {
        let replacing = entry.replaced_by.as_deref().filter(|_| entry.shadowed).and_then(|layer| self.mods.get(layer).map(|source| (layer.to_string(), crate::supcom::mod_name(&source.info.manifest).to_string())));
        if entry.shadowed {
            super::wrapped(ui, &self.override_note(entry), AMBER);
        } else if !entry.active && self.config.mods.enabled.contains(&entry.layer) {
            super::wrapped(ui, t("This map's mod or map pack is on, but the mods that are on cannot be loaded together: the LOAD ORDER on the Mods page says why."), AMBER);
        } else if !entry.active {
            super::wrapped(ui, t("This map belongs to a mod or map pack that is off. Turn it on to play or edit the map."), AMBER);
        } else if entry.campaign {
            super::wrapped(ui, t("Play this map through its campaign. You can open a copy in the editor."), STEEL);
        }
        let installed = self.mods.get(&entry.layer).is_some();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
            // (Each link whole: one that does not fit the line's end goes to the next.)
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            // (The mod whose version is played, where one is: what can be turned off.)
            if let Some((layer, name)) = &replacing
                && widgets::text_link(ui, &tf("MANAGE {name} IN MODS", &[("name", &ta_ui::i18n::upper(name))])).clicked() {
                self.push(Action::Maps(maps::Action::ManageSource(layer.clone())));
            }
            if installed && widgets::text_link(ui, "MANAGE SOURCE IN MODS").clicked() {
                self.push(Action::Maps(maps::Action::ManageSource(entry.layer.clone())));
            }
            let path = if entry.path.is_file() { entry.path.parent().unwrap_or(&entry.path).to_path_buf() } else { entry.path.clone() };
            if widgets::text_link(ui, "SHOW SOURCE FILES").hover_tip(path.display().to_string()).clicked() { self.push(Action::OpenPath(path)); }
        });
        if entry.removable() && installed {
            ui.add_space(space::XS);
            let blocked = self.map_work_blocked();
            let tip = if entry.own { t("This map of yours goes to the Recycle Bin: put it back from there if you change your mind.") }
                else { t("The imported map pack goes to the Recycle Bin, with every map in it.") };
            if ui.add_enabled(blocked.is_none(), ActionButton::danger(remove_label(entry)).height(28.0)).hover_tip(tip)
                .disabled_tip(blocked.unwrap_or_default()).clicked() {
                self.push(Action::Maps(maps::Action::RemovePack(entry.layer.clone())));
            }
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

/// A card's favourite star over its picture's corner (on a favourite's always, on the others' under
/// the pointer): whether it was clicked.
fn favourite_star(ui: &mut Ui, card: Id, rect: Rect, favourite: bool, hovered: bool) -> bool {
    let spot = Rect::from_center_size(pos2(rect.right() - 22.0, rect.top() + 22.0), vec2(26.0, 26.0));
    let response = ui.interact(spot, card.with("star"), Sense::click());
    let label = t(if favourite { "Remove from favourites" } else { "Add to favourites" });
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, favourite, label));
    let hot = response.hovered();
    if (favourite || hovered || hot) && ui.is_rect_visible(spot) {
        let painter = ui.painter();
        painter.circle_filled(spot.center(), 12.0, Color32::from_black_alpha(if hot { 210 } else { 160 }));
        painter.circle_stroke(spot.center(), 12.0, Stroke::new(1.0, if favourite { AMBER_DIM } else { LINE }));
        library::star(painter, spot.center(), 7.0, if favourite { AMBER_BRIGHT } else if hot { TEXT_BRIGHT } else { STEEL });
    }
    let clicked = response.clicked();
    if clicked { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(format!("{label} (F)"));
    clicked
}

/// A TA Reborn map's mark in its details: what makes the game's own maps the ones to play.
fn reborn_banner(ui: &mut Ui) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(196, 160, 72, 22))
        .stroke(Stroke::new(1.0, AMBER_DIM))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t("TA REBORN MAP")).font(strong(12.5)).color(AMBER_BRIGHT).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
            super::wrapped(ui, t("Built for TA Reborn: optimised for its engine and balanced for every start. The best maps to play."), TEXT);
        });
}

/// Over a map made from one of Supreme Commander's: what it is, and that it is the player's own
/// making, from their copy of the game (its cliffs, forests and mass points kept).
fn supcom_banner(ui: &mut Ui) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(104, 184, 232, 18))
        .stroke(Stroke::new(1.0, SKY.gamma_multiply(0.55)))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t("SUPREME COMMANDER MAP")).font(strong(12.5)).color(SKY).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
            super::wrapped(ui, t("Made from a map of Supreme Commander: Forged Alliance, from your own copy of the game: its land, cliffs, forests, rocks, metal deposits and starts."), TEXT);
        });
}

/// A card's line under its title: players, size and world; first, where another source has a
/// map of its name, where it comes from.
fn map_detail(entry: &Entry, size: Option<(u32, u32)>) -> String {
    let mut parts = Vec::new();
    if entry.namesake { parts.push(entry.source.clone()); }
    if entry.players >= 2 { parts.push(tf("{n} players", &[("n", &entry.players)])); }
    else { parts.push(t(if entry.campaign { "Campaign" } else { "Editor only" }).to_string()); }
    if let Some((w, h)) = size { parts.push(format!("{w} × {h}")); }
    if !entry.planet.is_empty() { parts.push(entry.planet.clone()); }
    parts.join(" · ")
}

/// The lamp of a map's state: playable, its terrain unreadable, a campaign's, deactivated by you,
/// or out of reach.
fn lamp(entry: &Entry, preferences: &ta_config::maps::Maps) -> Color32 {
    if entry.available(preferences) { GREEN }
    else if entry.unreadable.is_some() && entry.active && !entry.shadowed { RED }
    else if entry.campaign { SKY }
    else if entry.active && !entry.shadowed && entry.players >= 2 { AMBER }
    else { STEEL_DIM }
}

/// The map's large picture in a well, as wide as there is room for (and not too tall), with
/// numbered markers where the players start.
fn map_picture(ui: &mut Ui, entry: &Entry, picture: Option<&TextureHandle>, failed: bool, cells: Option<(u32, u32)>, tallest: f32) {
    let width = ui.available_width();
    // (The ground the picture shows: the minimap's window, as the game's own pickers place
    // the start positions on it.)
    let window = cells.map(|(w, h)| {
        let (ww, wh) = ta_formats::tnt::minimap_window(w, h);
        (((ww * 16).min(w * 16)) as f32, ((wh * 16).min(h * 16)) as f32)
    });
    let aspect = picture.map(|texture| texture.size_vec2().x / texture.size_vec2().y.max(1.0))
        .or(window.map(|(w, h)| w / h.max(1.0))).filter(|aspect| aspect.is_finite() && *aspect > 0.0).unwrap_or(1.3);
    let height = (width / aspect).min(width * 0.85).min(tallest).max(80.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height + 4.0), Sense::hover());
    // (One well across the pane, the picture in its middle: a tall map's sides stay dark.)
    let painter = ui.painter();
    painter.add(ta_ui::metal::well(rect, Color32::from_rgb(9, 10, 8)));
    let frame = Rect::from_center_size(rect.center(), vec2((height * aspect).min(width - 4.0) + 4.0, height + 4.0));
    let inner = frame.shrink(2.0);
    match picture {
        Some(texture) => {
            painter.image(texture.id(), inner, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            painter.rect_stroke(inner, 1.0, Stroke::new(1.0, Color32::from_black_alpha(120)), StrokeKind::Inside);
            if let Some((w, h)) = window {
                for (slot, (x, z)) in entry.starts.iter().enumerate() {
                    let at = inner.min + vec2(x / w * inner.width(), z / h * inner.height());
                    if inner.expand(2.0).contains(at) { start_marker(ui, at, slot + 1); }
                }
            }
        }
        None if failed => {
            painter.text(inner.center(), egui::Align2::CENTER_CENTER, t("Preview unavailable"), body(13.0), STEEL);
        }
        None => {
            let rail = Rect::from_center_size(inner.center(), vec2((inner.width() * 0.4).clamp(40.0, 140.0), 8.0));
            ta_ui::progress::paint(ui, rail, None, true);
        }
    }
}

/// A start position's marker: its slot's number on a dark disc in a brass ring, as TA's
/// pickers number them.
fn start_marker(ui: &Ui, at: egui::Pos2, slot: usize) {
    let painter = ui.painter();
    let radius = 9.0;
    painter.circle_filled(at + vec2(0.0, 1.5), radius + 1.5, Color32::from_black_alpha(120));
    painter.circle(at, radius, Color32::from_rgb(20, 19, 16), Stroke::new(2.0, AMBER));
    let number = widgets::galley(ui, RichText::new(slot.to_string()).font(strong(11.5)).color(AMBER_BRIGHT));
    let size = number.size();
    painter.galley(at - size * 0.5, number, AMBER_BRIGHT);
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
        for button in ["QUICK BATTLE", "SET UP SKIRMISH", "EDIT A COPY"] {
            click(&ctx, &mut app, size, rect_of(&shown, button).center());
            assert!(app.actions.is_empty(), "{button} does nothing: {:?}", app.actions);
        }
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

    /// A map pack's details in a narrow pane: each link whole on its line, and REMOVE MAP PACK
    /// held back while Supreme Commander's maps are being made (then it removes it).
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
        // (The details beside the library, 360 points across: the two links do not fit one line.)
        let size = egui::vec2(800.0, 1400.0);
        for _ in 0..3 { page(&ctx, &mut app, size, Vec::new()); }
        let shown = page(&ctx, &mut app, size, Vec::new());
        rect_of(&shown, "MANAGE SOURCE IN MODS");
        let lines = shown.iter().find(|(text, _, _)| text == "SHOW SOURCE FILES").map(|(_, _, lines)| *lines);
        assert_eq!(lines, Some(1), "SHOW SOURCE FILES whole on its line");
        app.supcom.pretend_importing(&[]);
        let shown = page(&ctx, &mut app, size, Vec::new());
        click(&ctx, &mut app, size, rect_of(&shown, "REMOVE MAP PACK").center());
        assert!(app.actions.is_empty(), "not while Supreme Commander's maps are made: {:?}", app.actions);
        app.supcom.stop();
        while app.supcom.importing() {
            app.supcom.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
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
        let shown = page(&ctx, &mut app, size, Vec::new());
        assert!(!shown.iter().any(|(text, _, _)| text == "EDIT A COPY" || text == "REMOVE MAP PACK"));
        click(&ctx, &mut app, size, rect_of(&shown, "EDIT MAP").center());
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::Maps(maps::Action::Edit(_))]));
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
        let shown = page(&ctx, &mut app, size, Vec::new());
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
