//! The skins library: every skin (the built-ins and yours) as the bays of a great screen, a picture of units wearing
//! it in each (or a list's rows), to search and filter; the chosen skin on a screen beside it (in its place on a
//! narrow page): its units large on the paint shop's turntable, what it is painted in; on the wall under that what
//! dresses the armies in it, and what each of them wears now. A right-click on a card or a row (or Shift+F10) opens
//! what can be done with that skin. The editor takes the page (`skin_editor.rs`).

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, CursorIcon, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use ta_skins::{Entry, Pattern};
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::metal::{self, Slab};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use crate::app::{Action, LauncherApp};
use crate::library::head::{self, Count, Head, Went};
use crate::library::menu::{self, Icon, Menu};
use crate::library::screen::{self, Screen, Share, Stand, by};
use crate::library::{self, Card, Fact};
use crate::skins::{Ask, Filter, Subjects, Surprising, View};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// From this width the details stand beside the library; below it they take its place.
const SPLIT: f32 = 760.0;
/// A card's picture well, over its width.
const WELL: f32 = 0.6;
/// How its screen is shared between the chosen skin's units and its words; what the armies wear on a small one of
/// its own at the column's foot.
const SHARE: Share = Share { words: (108.0, 128.0), shape: 0.9, least: 0.5, between: screen::Between::Bar, lone: false, notice: Some(screen::Notice::line((236.0, 330.0))) };
/// The widest a card grows on a page with the room to show every skin at once.
const LARGE: f32 = 300.0;
/// What the armies wear, where that stands among the words.
const ARMIES: f32 = 46.0;

fn skins_head_id() -> Id {
    Id::new("skins_head")
}

fn skin_menu_id() -> Id {
    Id::new("skin_library_menu")
}

/// The chosen skin's menu in its details: all that has no button of its own there.
fn skin_more_id() -> Id {
    Id::new("skin_details_menu")
}

/// The skins as cards, or as the rows of a list, `width` across: on a large page the cards are as large as still
/// shows all `count` of them in its `height`.
fn skin_layout(view: View, weight: f32, width: f32, height: f32, count: usize) -> library::Layout {
    if view == View::List { return library::rows(width, 58.0); }
    let across = |least: f32| library::layout(width, least, WELL, card_words(weight));
    let mut grid = across(library::card_least(width, 150.0));
    while grid.columns > 1 {
        let larger = across(width / (grid.columns - 1) as f32 - 0.01);
        let rows = count.div_ceil(larger.columns.max(1)) as f32;
        if larger.card.x > LARGE || rows * larger.card.y > height { break; }
        grid = larger;
    }
    grid
}

/// The room a card has under its picture for its name and its line.
fn card_words(weight: f32) -> f32 { by(weight, 45.0, 54.0).round() }

/// What a skin's context menu does: open its details (in the library's place on a narrow page),
/// what its buttons do, or ask before removing it.
#[derive(Clone, Debug)]
pub(super) enum SkinChoice {
    Details,
    Do(Action),
    Remove,
}

impl LauncherApp {
    pub(crate) fn skins_page(&mut self, ui: &mut Ui) {
        if self.skins.editor.is_some() {
            self.skin_editor_page(ui);
            return;
        }
        // (A skin removed gives way to the one that has its place in the library now, the keys its
        // card had with it; and a page that showed its details goes back to the library.)
        if !self.skins.catalog.entries.is_empty() && !self.skins.catalog.entries.iter().any(|entry| entry.id == self.skins.browser.inspecting) {
            let keys = ui.memory(|memory| memory.focused()) == Some(skin_card_id(&self.skins.browser.inspecting));
            let visible = self.matching_skins();
            let next = visible.get(self.skins.browser.place).or(visible.last()).map_or(0, |index| *index);
            self.skins.browser.inspecting = self.skins.catalog.entries[next].id.clone();
            self.skins.browser.details_open = false;
            if keys { ui.memory_mut(|memory| memory.request_focus(skin_card_id(&self.skins.browser.inspecting))); }
        }
        self.skins.drop_left_draft();
        let wide = ui.available_width() >= SPLIT;
        // (A wide page shows the details beside the library: a skin opened there stays so.)
        if wide { self.skins.browser.details_open = false; }
        let details = !wide && self.skins.browser.details_open;
        let (went, back) = self.skins_head(ui, details, wide);
        widgets::passing(ui, |ui| self.skins_feedback(ui));
        if details {
            let escape = self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if back || escape {
                (self.skins.browser.details_open, self.skins.browser.draft) = (false, None);
                self.skins.browser.reveal = Some(self.skins.browser.inspecting.clone());
                // (The keys go back to the skin's card, drawn again next frame.)
                ui.memory_mut(|memory| memory.request_focus(skin_card_id(&self.skins.browser.inspecting)));
            }
            library::needs(ui, crate::app::Page::Skins, library::ALONE);
            let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
            let stand = Stand::of(ui.ctx(), room, true, SHARE);
            self.skin_details(ui, &stand, true);
            screen::taken(ui, room);
            self.skin_menu(ui, wide);
            return;
        }
        // (Beside the library Escape puts a surprise away.)
        if self.skins.browser.draft.is_some() && self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.skins.browser.draft = None;
        }
        let visible = self.matching_skins();
        self.skins_searched(ui, went, &visible, wide);
        let ctx = ui.ctx().clone();
        let weight = screen::weight(&ctx);
        let room = |ui: &Ui| Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(80.0)));
        let across = if wide { library::side_by_side(&ctx, room(ui)).0.width() } else { ui.available_width() };
        library::needs(ui, crate::app::Page::Skins, library::least_under(weight, skin_layout(self.skins.browser.view, weight, across, 0.0, 0)));
        let room = room(ui);
        if wide {
            let (left, right) = library::side_by_side(&ctx, room);
            let stand = Stand::of(&ctx, right, false, SHARE);
            // (Nothing beside a library that shows none: not the skin chosen before, which the
            // search left out. It is chosen still, for when the search is cleared.)
            let some = !visible.is_empty() || self.skins.browser.draft.is_some();
            screen::links(ui, &stand.joints(some), (left.max.x, right.min.x), Some(right.max.x));
            // (Right, off the last column, goes on to dressing your units in the skin; left, from there, back to it.)
            let leads = self.skins.browser.draft.is_none() && !self.skins.busy() && self.config.graphics.unit_skin != self.skins.browser.inspecting;
            if leads { library::leads_on(ui); }
            self.skin_library(ui, &visible, left);
            if library::gone_on(ui) { self.skins.browser.to_use = true; }
            if some {
                self.skin_details(ui, &stand, false);
                let listed = || visible.iter().any(|index| self.skins.catalog.entries[*index].id == self.skins.browser.inspecting).then(|| skin_card_id(&self.skins.browser.inspecting));
                if library::goes_back(ui, right, listed) { self.skins.browser.reveal = Some(self.skins.browser.inspecting.clone()); }
            } else {
                screen::unlit(ui, &stand.screen, None);
                // (What the armies wear is so whichever is looked at.)
                if let Some(notice) = &stand.notice { self.skin_armies(ui, notice.path, Some(notice)); }
            }
        } else {
            self.skin_library(ui, &visible, room);
        }
        screen::taken(ui, room);
        // (As the library left it: a card the keys came to is the one looked at now.)
        if let Some(at) = visible.iter().position(|index| self.skins.catalog.entries[*index].id == self.skins.browser.inspecting) { self.skins.browser.place = at; }
        self.skin_menu(ui, wide);
    }

    /// Where the keys go from the search: Down, to the first skin it found; Enter, to dressing your units
    /// in the one that is meant, so that a name, Enter and Enter are all it takes.
    fn skins_searched(&mut self, ui: &Ui, went: Option<Went>, visible: &[usize], wide: bool) {
        let Some(went) = went else { return };
        let entries = &self.skins.catalog.entries;
        let query = self.skins.browser.query.trim().to_lowercase();
        let first = match went {
            // (The one named that, or that begins so, before one that only has it in its words.)
            Went::Enter => visible.iter().min_by_key(|index| library::nearness(&skin_name(&entries[**index]).to_lowercase(), &query)),
            Went::Down => visible.first(),
        };
        let Some(id) = first.map(|index| entries[*index].id.clone()) else { return };
        self.skins.browser.look_at(id.clone());
        self.skins.browser.reveal = Some(id.clone());
        if went == Went::Enter && self.config.graphics.unit_skin != id {
            self.skins.browser.to_use = true;
            self.skins.browser.details_open = !wide;
        } else {
            ui.memory_mut(|memory| memory.request_focus(skin_card_id(&id)));
        }
    }

    /// The skin menu while it is open, a card's or the details': built from the skin as it is now, what it says
    /// done.
    fn skin_menu(&mut self, ui: &Ui, wide: bool) {
        let ctx = ui.ctx().clone();
        for menu_id in [skin_menu_id(), skin_more_id()] {
            let Some(id) = menu::target(&ctx, menu_id) else { continue };
            let Some(entry) = self.skins.catalog.entries.iter().find(|entry| entry.id == id).cloned() else {
                menu::close(&ctx, menu_id);
                continue;
            };
            let entries = if menu_id == skin_more_id() {
                // (Its name and what dresses the armies stand right beside it.)
                let mut menu = Menu::bare();
                self.skin_menu_rest(&mut menu, &entry);
                menu
            } else { self.skin_menu_entries(&entry, wide) };
            match menu::show(ui, menu_id, &entries) {
                Some(SkinChoice::Details) => self.skins.browser.details_open = true,
                Some(SkinChoice::Do(action)) => self.push(action),
                Some(SkinChoice::Remove) => self.skins.ask = Some(Ask::Delete(entry.id.clone())),
                None => {}
            }
        }
    }

    /// What can be done with a skin, as its details offer it: dress your units or the enemy's in
    /// it, see it in battle; change it (a built-in's copy, or your own), share it; its folder; remove it (your own).
    /// What cannot apply to it is left out (a built-in has no folder and stays); what cannot be
    /// done now says why.
    pub(super) fn skin_menu_entries(&self, entry: &Entry, wide: bool) -> Menu<SkinChoice> {
        let own = self.config.graphics.unit_skin == entry.id;
        let enemy = self.config.graphics.enemy_skin() == entry.id;
        let caption = [card_detail(entry).as_str(), armies(own, enemy)].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
        let mut menu = Menu::new(skin_name(entry), caption);
        if !wide {
            menu.add(n("VIEW DETAILS"), Icon::Details, SkinChoice::Details).keys("Enter");
            menu.rule();
        }
        let busy = self.skins.busy().then(|| t("Wait for the skin being read or saved."));
        menu.add(n("USE FOR YOUR UNITS"), Icon::Yours(own), SkinChoice::Do(Action::SelectSkin(entry.id.clone()))).main()
            .unless(own.then(|| t("Your units wear it now.")).or(busy));
        menu.add(n("USE FOR ENEMIES"), Icon::Enemy(enemy), SkinChoice::Do(Action::SelectEnemySkin(entry.id.clone())))
            .unless(enemy.then(|| t("The enemy's units wear it now.")).or(busy));
        if self.detection.install().is_some() {
            menu.add(n("SEE IT IN BATTLE"), Icon::Play, SkinChoice::Do(Action::PlayWith(self.skin_battle_args(&entry.id))))
                .unless(self.game_running().then(|| t("The game is running. Close it to launch again.")));
        }
        menu.rule();
        self.skin_menu_rest(&mut menu, entry);
        menu
    }

    /// What else a skin's menu holds, after the armies.
    fn skin_menu_rest(&self, menu: &mut Menu<SkinChoice>, entry: &Entry) {
        let busy = self.skins.busy().then(|| t("Wait for the skin being read or saved."));
        if entry.builtin {
            menu.add(n("CUSTOMIZE"), Icon::Copy, SkinChoice::Do(Action::CustomizeSkin(entry.id.clone()))).unless(busy);
        } else {
            menu.add(n("EDIT"), Icon::Edit, SkinChoice::Do(Action::EditSkin(entry.id.clone()))).unless(busy);
        }
        menu.add(n("EXPORT…"), Icon::Export, SkinChoice::Do(Action::ExportSkin(entry.id.clone()))).unless(busy);
        if let Some(path) = &entry.path {
            menu.add(n("OPEN SKIN FOLDER"), Icon::Folder, SkinChoice::Do(Action::OpenPath(path.clone())));
        }
        if !entry.builtin {
            menu.rule();
            menu.add(n("REMOVE"), Icon::Remove, SkinChoice::Remove).danger().unless(busy);
        }
    }

    /// The page's head: its name and how many skins it lists, the search, which of them, how they show;
    /// NEW SKIN, and the rest of what is done to the collection as a whole in the menu after it. With a skin's
    /// `details` in the library's place (a narrow page), the way back to it in the name's. Where the keys went
    /// from the search, and whether the way back was taken.
    fn skins_head(&mut self, ui: &mut Ui, details: bool, wide: bool) -> (Option<Went>, bool) {
        let busy = self.skins.busy().then(|| t("Wait for the skin being read or saved."));
        let (shown, total) = (self.matching_skins().len(), self.skins.catalog.entries.len());
        let mut menu = Menu::bare();
        menu.add(n("SURPRISE ME"), Icon::Dice, Action::SurpriseSkin(Surprising::Throw)).keys("R").note(t("Colours, pattern and finish drawn by lot, to keep or throw again"));
        menu.rule();
        menu.add(n("IMPORT SKIN…"), Icon::File, Action::BrowseSkin).note(t("Add a skin someone shared (a .taskin file). You can also drop one on this page.")).unless(busy);
        menu.rule();
        menu.add(n("RESCAN"), Icon::Again, Action::RescanSkins).keys("F5").note(t("Look for new or changed skins")).unless(busy);
        menu.add(n("OPEN SKINS FOLDER"), Icon::Folder, Action::OpenFolder(self.store.dir().join("skins"))).note(t("Where your skins are kept"));
        let count = Count::of(shown, total, tf("{n} of {total} skins", &[("n", &shown), ("total", &total)])).working(self.skins.status().map(t));
        let (mut back, back_width) = (false, ta_ui::panel::back_button_width(ui, "ALL SKINS"));
        let mut draw_back = |ui: &mut Ui| back = ta_ui::panel::back_button(ui, "ALL SKINS").clicked();
        let lead = if details { head::Lead::Own { width: back_width, draw: &mut draw_back } }
            else { head::Lead::Title { title: n("SKINS"), about: n("Browse your collection, preview the finish and outfit each army."), count: Some(count) } };
        // (The skins of one's own: words of their own, not the jukebox's YOURS, "your music".)
        const FILTERS: [Filter; 3] = [Filter::All, Filter::Builtin, Filter::Custom];
        const NAMES: [&str; 3] = [n("ALL"), n("BUILT IN"), n("YOUR SKINS")];
        let mut filter = FILTERS.iter().position(|filter| *filter == self.skins.browser.filter).unwrap_or(0);
        let mut list = self.skins.browser.view == View::List;
        let shortcuts = self.search_shortcuts_allowed(ui);
        let asked = Head {
            id: skins_head_id(), beside: wide, lead, menu, filters: None,
            dice: (!details).then(|| head::Die { label: n("SURPRISE ME"), tip: t("Colours, pattern and finish drawn by lot, to keep or throw again") }),
            search: (!details).then(|| head::Search { query: &mut self.skins.browser.query, id: skin_search_id(), hint: t("Search skins…"), about: t("Search skins or creators…"), shortcuts, among: false }),
            choice: (!details).then_some(head::Choice { at: &mut filter, names: &NAMES }),
            list: (!details).then_some(&mut list),
            main: Some(head::Main { label: n("NEW SKIN"), short: "", why_not: busy, lit: false, on: false, adds: true, tip: t("Paint a skin of your own in the editor") }),
        }.show(ui);
        self.skins.browser.filter = FILTERS[filter.min(FILTERS.len() - 1)];
        self.skins.browser.view = if list { View::List } else { View::Grid };
        if asked.main { self.push(Action::NewSkin); }
        // R throws the die too (not while a field is typed in).
        let key = shortcuts && (!details || self.skins.browser.draft.is_some()) && !ui.ctx().text_edit_focused()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::R));
        if key || matches!(asked.chosen, Some(Action::SurpriseSkin(_))) { head::throw(ui.ctx(), skins_head_id()); }
        if key || asked.dice { self.push(Action::SurpriseSkin(Surprising::Throw)); }
        if let Some(action) = asked.chosen { self.push(action); }
        ui.add_space(space::S - ui.spacing().item_spacing.y);
        (asked.went, back)
    }

    /// What an import, an export or a save came to (until dismissed): a skin just imported or
    /// saved offered to either army. (That an army wears another is seen: on its button, on its card and under
    /// them. With a game running, which goes on in the old, it is said.)
    fn skins_feedback(&mut self, ui: &mut Ui) {
        let Some(feedback) = self.skins.feedback.as_ref().filter(|feedback| !feedback.worn || self.game_running()) else { return };
        let (message, warning, path, error, skin) = (feedback.message.clone(), feedback.warning.clone(), feedback.path.clone(), feedback.error, feedback.skin.clone());
        ui.horizontal_top(|ui| {
            let link = widgets::galley(ui, RichText::new(t("DISMISS")).font(strong(11.5))).size().x + 16.0;
            ui.allocate_ui_with_layout(vec2((ui.available_width() - link).max(1.0), 0.0), Layout::top_down(Align::Min), |ui| {
                super::wrapped(ui, &message, if error { RED } else { GREEN });
                if let Some(warning) = &warning { super::wrapped(ui, warning, WARN); }
                if let Some(path) = &path && widgets::text_link(ui, "OPEN FOLDER").clicked() {
                    let folder = if path.is_dir() { path.clone() } else { path.parent().unwrap_or(path).to_path_buf() };
                    self.push(Action::OpenPath(folder));
                }
                if let Some(id) = skin.filter(|_| !error) { self.skin_use_links(ui, &id); }
            });
            if widgets::text_link(ui, "DISMISS").clicked() { self.skins.feedback = None; }
        });
        ui.add_space(space::XS);
    }

    /// USE FOR YOUR UNITS and USE FOR ENEMIES for the skin `id` (one just imported or saved), as
    /// links: those it is not used for already.
    pub(super) fn skin_use_links(&mut self, ui: &mut Ui, id: &str) {
        let (own, enemy) = (self.config.graphics.unit_skin == id, self.config.graphics.enemy_skin() == id);
        if own && enemy { return; }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let idle = !self.skins.busy();
            if !own && ui.add_enabled_ui(idle, |ui| widgets::text_link(ui, "USE FOR YOUR UNITS")).inner.clicked() { self.push(Action::SelectSkin(id.to_string())); }
            if !enemy && ui.add_enabled_ui(idle, |ui| widgets::text_link(ui, "USE FOR ENEMIES")).inner.clicked() { self.push(Action::SelectEnemySkin(id.to_string())); }
        });
    }

    pub(super) fn matching_skins(&self) -> Vec<usize> {
        let query = self.skins.browser.query.trim().to_lowercase();
        self.skins.catalog.entries.iter().enumerate().filter_map(|(index, entry)| {
            let translated_match = entry.builtin && builtin_name(&entry.id).is_some_and(|name| name.to_lowercase().contains(&query));
            (crate::skins::matches(entry, self.skins.browser.filter, &query)
                || (translated_match && self.skins.browser.filter != Filter::Custom)).then_some(index)
        }).collect()
    }

    /// What the preview and the thumbnails are made from: the game and its mods, and the units' style.
    pub(crate) fn skin_reference(&self) -> crate::skins::Reference {
        crate::skins::Reference {
            game_dir: self.detection.install().map(|install| install.root.clone()),
            enabled: self.config.mods.enabled.clone(),
            available: self.mods.mods.iter().map(|m| m.info.clone()).collect(),
            reborn: self.units_reborn(),
        }
    }

    /// Whether the game draws the units in Reborn's style: so do the launcher's pictures of them.
    pub(crate) fn units_reborn(&self) -> bool { self.config.graphics.unit_style == ta_config::ArtStyle::Reborn }

    /// The skins on show, as cards or as the rows of a list.
    fn skin_library(&mut self, ui: &mut Ui, visible: &[usize], room: Rect) {
        let screen = screen::of(ui.ctx(), room);
        if visible.is_empty() {
            let query = self.skins.browser.query.trim().to_string();
            // (None of one's own yet is no search gone wrong: how to have one. Else, as the other
            // libraries say it: what was asked for, then CLEAR FILTERS under it.)
            let none_of_yours = self.skins.browser.filter == Filter::Custom && !self.skins.catalog.entries.iter().any(|entry| !entry.builtin);
            let idle = !self.skins.busy();
            if none_of_yours && query.is_empty() {
                library::nothing_in(ui, &screen, library::Empty::Collection, t("You have no skins of your own yet. Paint one, or import one someone shared; CUSTOMIZE on a built-in skin makes a copy of it to change."), false, |ui| {
                    if ui.add_enabled(idle, ActionButton::primary("NEW SKIN").height(widgets::CONTROL_HEIGHT)).hover_tip(t("Paint a skin of your own in the editor")).clicked() { self.push(Action::NewSkin); }
                    if ui.add_enabled(idle, ActionButton::secondary("IMPORT SKIN…").height(widgets::CONTROL_HEIGHT)).hover_tip(t("Add a skin someone shared (a .taskin file). You can also drop one on this page.")).clicked() { self.push(Action::BrowseSkin); }
                });
                return;
            }
            let words = if query.is_empty() { t("Nothing matches these filters.").to_string() } else { tf("Nothing matches “{search}”.", &[("search", &query)]) };
            if library::nothing_in(ui, &screen, library::Empty::Search, &words, true, |_| {}) {
                self.skins.browser.query.clear();
                self.skins.browser.filter = Filter::All;
            }
            return;
        }
        let reveal = self.skins.browser.reveal.take().and_then(|id| visible.iter().position(|index| self.skins.catalog.entries[*index].id == id));
        let (view, total) = (self.skins.browser.view, self.skins.catalog.entries.len());
        let layout = library::bays(&screen, &[visible.len()], |width| skin_layout(view, screen.weight, width, screen.path.height() - 2.0 * steel::half(screen.weight), total));
        let well = layout.card.y - card_words(screen.weight);
        let reference = self.skin_reference();
        let (root, cache, revision) = (self.store.dir().join("skins"), library::cache_dir(&self.store.dir(), "skins"), self.skins.preview_revision);
        let ctx = ui.ctx().clone();
        self.skins.browser.preview.poll_thumbnails(&ctx, revision);
        let (own, enemy) = (self.config.graphics.unit_skin.clone(), self.config.graphics.enemy_skin().to_owned());
        let entries = &self.skins.catalog.entries;
        let browser = &mut self.skins.browser;
        // (A long list's rows show each skin's own words under its name, and its livery and where
        // it came from in columns.)
        const LIVERY_COLUMN: f32 = 170.0;
        const SOURCE_COLUMN: f32 = 200.0;
        let probe = [library::Column { text: "", width: LIVERY_COLUMN }, library::Column { text: "", width: SOURCE_COLUMN }];
        let wide = view == View::List && library::shows_columns(layout.card.x, 1.5, &probe);
        let (mut chosen, mut opened, mut focused, mut asked) = (None, false, None, None);
        library::grid(ui, Id::new("skin_library_grid"), &screen, visible.len(), layout, reveal, |ui, at, rect| {
            let entry = &entries[visible[at]];
            let name = skin_name(entry);
            let detail = card_detail(entry);
            let (livery, source) = if wide {
                let livery = if entry.livery.is_some() { livery_fact(entry) } else { String::new() };
                (livery, if entry.builtin { t("TA Reborn").to_string() } else { detail.clone() })
            } else { (String::new(), String::new()) };
            let words = if wide { description(entry) } else { String::new() };
            let line = if !wide { detail.clone() } else if !words.is_empty() { words } else if entry.builtin { detail.clone() } else { String::new() };
            let armies = armies(own == entry.id, enemy == entry.id);
            let worn = ta_ui::i18n::upper(armies);
            let spoken = [name.as_str(), detail.as_str(), armies].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
            let card = Card { title: &name, detail: &line, selected: entry.id == browser.inspecting && browser.draft.is_none(), spoken: &spoken, ribbon: (!worn.is_empty()).then_some(worn.as_str()), ..Default::default() };
            let columns = [library::Column { text: &livery, width: LIVERY_COLUMN }, library::Column { text: &source, width: SOURCE_COLUMN }];
            let id = skin_card_id(&entry.id);
            let (picture, failed) = if ui.is_rect_visible(rect) {
                browser.preview.thumbnail(&ctx, &entry.id, entry.version, revision, root.clone(), &reference, cache.clone())
            } else { (None, false) };
            // (No picture to be made, as with no game found: the skin's colours in its place.)
            let colours: Vec<Color32> = entry.livery.as_ref().map(|livery| livery.colours.iter().map(|colour| Color32::from_rgb(colour.0[0], colour.0[1], colour.0[2])).collect()).unwrap_or_default();
            let paint = |ui: &Ui, frame: Rect| {
                if failed && picture.is_none() && !colours.is_empty() {
                    library::colour_chips(ui, frame, &colours);
                } else {
                    library::picture(ui, frame, picture.as_ref(), failed);
                }
            };
            let response = match view {
                View::Grid => library::card(ui, id, rect, well, card, paint),
                View::List if wide => library::picture_row_columns(ui, id, rect, 1.5, card, &columns, paint),
                View::List => library::picture_row(ui, id, rect, 1.5, card, paint),
            };
            if let Some((at, keys)) = menu::asked(ui, &response) {
                asked = Some((entry.id.clone(), at, keys.then_some(response.id)));
            }
            if response.clicked() { chosen = Some(entry.id.clone()); opened = true; }
            if response.has_focus() {
                // (egui moves the keys between cards at the end of a frame and reports no
                // gained focus for it: the card that has them is followed instead.)
                if browser.focused.as_ref() != Some(&entry.id) { response.scroll_to_me(None); }
                focused = Some(entry.id.clone());
                // (Enter goes on to dressing your units in it, as from the search.)
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                    chosen = Some(entry.id.clone());
                    (opened, browser.to_use) = (true, true);
                }
            }
            let tip = if armies.is_empty() { format!("{name}\n{detail}") } else { format!("{name}\n{detail} · {armies}") };
            response.hover_tip(tip)
        });
        if focused != browser.focused {
            if let Some(id) = &focused { browser.look_at(id.clone()); }
            browser.focused = focused;
        }
        if let Some(id) = chosen { browser.look_at(id); }
        if opened { browser.details_open = true; }
        // A right-click (or Shift+F10) chooses the skin and opens what can be done with it.
        if let Some((id, at, from)) = asked {
            browser.look_at(id.clone());
            menu::open(ui.ctx(), skin_menu_id(), &id, at, from);
        }
    }

    /// The chosen skin, or the surprise drawn in its place, where the page has it (`stand`; `alone`: in the library's
    /// place): its units on their turntable and what it is painted in on its screen, what dresses the armies in it on
    /// the wall under that, and what they wear now.
    fn skin_details(&mut self, ui: &mut Ui, stand: &Stand, alone: bool) {
        let draft = self.skins.browser.draft.as_ref().map(crate::skins::Draft::entry);
        let Some(entry) = draft.or_else(|| self.skins.catalog.entries.iter().find(|entry| entry.id == self.skins.browser.inspecting).cloned()) else {
            screen::unlit(ui, &stand.screen, (!self.skins.catalog.entries.is_empty()).then(|| t("Choose a skin to see it here.")));
            return;
        };
        let (id, offset) = (Id::new(("skin_details", &entry.id)), self.capture_scroll);
        // (What is drawn there is two parts of the page: the units, then the words.)
        let this = std::cell::RefCell::new(&mut *self);
        let units = |ui: &mut Ui, rect: Rect| this.borrow_mut().skin_stand(ui, &entry, rect);
        let words = |ui: &mut Ui| this.borrow_mut().skin_words(ui, &entry, stand, alone);
        stand.show(ui, id, offset, units, words);
        if let Some((main, rest)) = stand.hung { self.skin_does(ui, &entry, main, rest, alone); }
        if let Some(notice) = &stand.notice { self.skin_armies(ui, notice.path, Some(notice)); }
    }

    /// Two units in the skin, in `rect`, on their turntables, and over them the kinds of units there are to see it
    /// on.
    fn skin_stand(&mut self, ui: &mut Ui, entry: &Entry, rect: Rect) {
        let reference = self.skin_reference();
        let units = self.skins.browser.subjects.asked();
        use crate::skins::preview::Paint;
        let paint = match &self.skins.browser.draft {
            Some(draft) => Paint::Editing { pack: draft.pack.clone(), serial: draft.serial, revision: 0, livery: entry.livery.clone(), name: entry.name.clone() },
            None => Paint::Saved { id: entry.id.clone(), name: skin_name(entry), version: entry.version },
        };
        let held = self.capture.is_some();
        // (Not of a surprise: the game finds it among the skins once it is kept.)
        let battle = self.skins.browser.draft.is_none() && self.detection.install().is_some();
        // (In a low picture, the smallest window's, they lay on most of the tank: the kinds stand at its foot there, and
        // beside them its mark alone.)
        use crate::skins::preview::Preview;
        let low = rect.height() < Preview::LOW;
        let plate = if !battle { 0.0 } else if low { KIND.x } else { battle_plate(ui, rect.width()) };
        const IN: f32 = 14.0;
        let foot = rect.bottom() - Preview::FOOT;
        self.skins.browser.preview.aside = if battle { plate + 12.0 } else { 0.0 };
        self.skins.browser.preview.show(ui, rect, reference, self.store.dir().join("skins"), paint, self.skins.preview_revision, &units, held);
        let mut subjects = self.skins.browser.subjects;
        kinds(ui, pos2(rect.left() + IN, if low { foot - KIND.y / 2.0 } else { rect.top() + IN - 1.0 }), &mut subjects);
        self.skins.browser.subjects = subjects;
        if battle {
            self.skin_battle(ui, entry, Rect::from_center_size(pos2(rect.right() - IN - plate * 0.5, foot), vec2(plate, KIND.y)));
        }
    }

    /// SEE IT IN BATTLE, at the picture's foot beside the unit's name: the game on a battle staged for it.
    fn skin_battle(&mut self, ui: &mut Ui, entry: &Entry, plate: Rect) {
        let running = self.game_running();
        let response = in_battle(ui, plate, !running);
        let response = if running { response.hover_tip(t("The game is running. Close it to launch again.")) } else {
            response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(t("The game opens on a battle with your units in this skin. Esc or a click there comes back here."))
        };
        if response.clicked() { self.push(Action::PlayWith(self.skin_battle_args(&entry.id))); }
    }

    /// What starts the game on that battle: the skin, on the units of the commander's side.
    fn skin_battle_args(&self, id: &str) -> Vec<std::ffi::OsString> { ["--skin-in-battle", id, "--side", self.allegiance().label()].map(Into::into).to_vec() }

    /// All the details say of a skin, under its units (or beside them); and what is done with it, where that does not
    /// hang on the wall under them. `alone`: they have taken the library's place.
    fn skin_words(&mut self, ui: &mut Ui, entry: &Entry, stand: &Stand, alone: bool) {
        let drawn = self.skins.browser.draft.is_some();
        let weight = screen::weight(ui.ctx());
        ui.spacing_mut().item_spacing.y = 6.0;
        let title = screen::title(ui, &skin_name(entry), Vec2::ZERO);
        // (Each that is drawn is said: nothing else tells of it.)
        if drawn { ui.ctx().accesskit_node_builder(title.id, |node| node.set_live(egui::accesskit::Live::Polite)); }
        // What it is painted in: its colours, then whether it is TA Reborn's own or just drawn, and its pattern in a
        // word (and whose it is).
        let painted = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.set_height(by(weight, 15.0, 18.0));
                ui.spacing_mut().item_spacing.x = space::S;
                if let Some(livery) = entry.livery.as_ref().filter(|livery| livery.coverage > 0.0) { swatches(ui, livery); }
                let tag = if drawn { Some(n("SURPRISE")) } else if entry.builtin { Some(n("BUILT IN")) } else { None };
                let words = tag.map(|tag| t(tag).to_string()).into_iter().chain([ta_ui::i18n::upper(&painted_in(entry))]).collect::<Vec<_>>().join(" · ");
                ui.add(egui::Label::new(RichText::new(words).font(label(by(weight, 12.0, 13.0))).color(CREAM_DIM)).truncate());
            });
        };
        // (After what is done with it in the lowest window, so that that is in sight without the wheel.)
        let low = stand.screen.view().height() < 110.0;
        if !low { painted(ui); }
        if let Some((main, rest)) = stand.among(ui) { self.skin_does(ui, entry, main, rest, alone); }
        if low { painted(ui); }
        if stand.notice.is_none() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ARMIES), Sense::hover());
            self.skin_armies(ui, rect, None);
        }
        if !self.skins.busy() && !self.skins.catalog.entries.is_empty() && [self.config.graphics.unit_skin.as_str(), self.config.graphics.enemy_skin()].iter()
            .any(|id| !self.skins.catalog.entries.iter().any(|entry| entry.id == *id)) {
            super::wrapped(ui, t("A selected skin is unavailable. That side will use Reborn until you choose an available skin."), WARN);
        }
        let words = description(entry);
        if !words.is_empty() { ui.add(egui::Label::new(RichText::new(words).font(body(14.3)).color(TEXT)).wrap()); }
        // (What of it was made by hand, where any of it was.)
        let made = [(entry.texture_count, n("IMAGES")), (entry.unit_count, n("UNITS OF THEIR OWN"))];
        if made.iter().any(|(count, _)| *count > 0) {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                library::facts(ui, &made.map(|(count, caption)| Fact::new(caption, count.to_string())));
            });
        }
        if !self.skins.catalog.errors.is_empty() {
            ui.add_space(space::XS);
            egui::CollapsingHeader::new(RichText::new(tf("{n} skins need attention", &[("n", &self.skins.catalog.errors.len())])).color(RED)).show(ui, |ui| {
                for problem in &self.skins.catalog.errors { super::wrapped(ui, &crate::skins::problem_text(problem), RED); }
            });
        }
    }

    /// What is done with a skin, on the wall under its screen: what dresses the armies in it, or what becomes of a
    /// surprise.
    fn skin_does(&mut self, ui: &mut Ui, entry: &Entry, main: Rect, rest: Rect, alone: bool) {
        if self.skins.browser.draft.is_some() { self.skin_drawn(ui, main, rest, alone); } else { self.skin_wearing(ui, entry, main, rest, alone); }
    }

    /// What dresses the armies in a skin: USE FOR YOUR UNITS (`main`), and side by side in `rest` USE FOR ENEMIES,
    /// CUSTOMIZE where there is the room, and the menu of all else. Where an army wears it already a lit plate stands
    /// in its button's place, so that nothing moves from one skin to the next. `alone`: the details have only just
    /// taken the library's place, and the second click of the double click on the skin's card there does nothing here.
    fn skin_wearing(&mut self, ui: &mut Ui, entry: &Entry, main: Rect, rest: Rect, alone: bool) {
        let own = self.config.graphics.unit_skin == entry.id;
        let enemy = self.config.graphics.enemy_skin() == entry.id;
        let idle = !self.skins.busy();
        let busy = t("Wait for the skin being read or saved.");
        let when = t("Applies when you next launch the game or benchmark.");
        // (Nor the second of a double click on a surprise's KEEP THIS SKIN, whose place this takes.)
        let fresh = ta_ui::fresh::just_up(ui.ctx(), Id::new("skin_wearing")) | (alone && ta_ui::fresh::just_up(ui.ctx(), Id::new("skin_details_alone")));
        let fresh = library::clicked_early(ui.ctx(), fresh);
        // (The keys come only where they are sent to it now: a skin chosen later takes them nowhere.)
        let to_use = std::mem::take(&mut self.skins.browser.to_use);
        // (A lit plate takes the pressed button's place: with the keys, they go back to the skin's card.)
        let to_card = |ui: &Ui, button: &egui::Response| if !alone && button.has_focus() {
            ui.memory_mut(|memory| memory.request_focus(skin_card_id(&entry.id)));
        };
        screen::placed(ui, Id::new("skin_main"), main, |ui| {
            if own { return worn(ui, main.size(), n("USED FOR YOUR UNITS"), t("Your units wear it now.")); }
            let button = ui.add_enabled(idle, ActionButton::primary("USE FOR YOUR UNITS").great(false).size(main.width(), main.height()).answers(fresh));
            if to_use && idle { button.request_focus(); }
            let button = button.hover_tip(when).disabled_tip(busy);
            if button.clicked() {
                to_card(ui, &button);
                self.push(Action::SelectSkin(entry.id.clone()));
            }
        });
        let (tall, gap) = (rest.height(), screen::between(screen::weight(ui.ctx())));
        let square = (tall + 4.0).round();
        let wide = |label: &str| ActionButton::secondary(label).height(tall).width_in(ui).ceil();
        let (change, tip) = if entry.builtin { (n("CUSTOMIZE"), t("Make a copy of your own to change in the editor")) } else { (n("EDIT"), t("Change this skin in the editor")) };
        let change_width = wide(change);
        let least = if enemy { worn_width(ui, n("USED FOR ENEMIES"), tall) } else { wide("USE FOR ENEMIES") };
        let changes = least + change_width + square + 2.0 * gap <= rest.width();
        let places = if changes { screen::joined(ui, rest, &[change_width, square]) } else { screen::joined(ui, rest, &[square]) };
        screen::placed(ui, Id::new("skin_enemies"), places[0], |ui| {
            if enemy { return worn(ui, places[0].size(), n("USED FOR ENEMIES"), t("The enemy's units wear it now.")); }
            let button = ui.add_enabled(idle, ActionButton::secondary("USE FOR ENEMIES").size(places[0].width(), tall).answers(fresh)).hover_tip(when).disabled_tip(busy);
            if button.clicked() {
                to_card(ui, &button);
                self.push(Action::SelectEnemySkin(entry.id.clone()));
            }
        });
        if changes {
            screen::placed(ui, Id::new("skin_change"), places[1], |ui| {
                if ui.add_enabled(idle, ActionButton::secondary(change).size(places[1].width(), tall)).hover_tip(tip).disabled_tip(busy).clicked() {
                    self.push(if entry.builtin { Action::CustomizeSkin(entry.id.clone()) } else { Action::EditSkin(entry.id.clone()) });
                }
            });
        }
        let more = places[places.len() - 1];
        screen::placed(ui, Id::new("skin_more"), more, |ui| head::more_menu(ui, skin_more_id(), &entry.id, &entry.name, more.size(), t("Change it, share it, find its files")));
    }

    /// What becomes of a surprise: KEEP THIS SKIN (`main`) puts it among them, and what dresses the armies comes in that
    /// button's place; in `rest` ANOTHER draws again; it may go to the editor first; the cross puts it away.
    fn skin_drawn(&mut self, ui: &mut Ui, main: Rect, rest: Rect, alone: bool) {
        let idle = !self.skins.busy();
        let busy = t("Wait for the skin being read or saved.");
        let fresh = library::clicked_early(ui.ctx(), alone && ta_ui::fresh::just_up(ui.ctx(), Id::new("skin_details_alone")));
        if idle { self.skins.browser.to_use = false; }
        // (The same buttons for each that is drawn: the keys stay on ANOTHER from one to the next.)
        screen::placed(ui, Id::new("skin_keep"), main, |ui| {
            let keep = ui.add_enabled(idle, ActionButton::primary("KEEP THIS SKIN").great(false).size(main.width(), main.height()).answers(fresh)).hover_tip(t("Put it among your skins")).disabled_tip(busy);
            if keep.clicked() {
                // (With the keys, they go on to what stands in its place then.)
                self.skins.browser.to_use = keep.has_focus();
                self.push(Action::SurpriseSkin(Surprising::Keep));
            }
        });
        let tall = rest.height();
        let square = (tall + 4.0).round();
        let [another, change] = ["ANOTHER", "EDIT"].map(|label| ActionButton::secondary(label).height(tall).width_in(ui).ceil());
        // (ANOTHER as wide as there is room for; where its word needs more than EDIT's leaves it, a pencil says EDIT.)
        let worded = another + change + square + 2.0 * screen::between(screen::weight(ui.ctx())) <= rest.width();
        let places = screen::joined(ui, rest, &[if worded { change } else { square }, square]);
        screen::placed(ui, Id::new("skin_another"), places[0], |ui| {
            if ui.add_enabled(idle, ActionButton::secondary("ANOTHER").size(places[0].width(), tall)).disabled_tip(busy).clicked() {
                head::throw(ui.ctx(), skins_head_id());
                self.push(Action::SurpriseSkin(Surprising::Throw));
            }
        });
        screen::placed(ui, Id::new("skin_drawn_edit"), places[1], |ui| {
            let edit = if worded { ui.add_enabled(idle, ActionButton::secondary("EDIT").size(places[1].width(), tall)) } else { widgets::glyph_button(ui, widgets::Glyph::Pencil, places[1].size(), widgets::Tone::Secondary, idle) };
            if edit.hover_tip(t("Change this skin in the editor")).disabled_tip(busy).clicked() {
                self.push(Action::SurpriseSkin(Surprising::Change));
            }
        });
        screen::placed(ui, Id::new("skin_drawn_away"), places[2], |ui| {
            let away = widgets::glyph_button(ui, widgets::Glyph::Close, places[2].size(), widgets::Tone::Secondary, idle);
            ui.ctx().accesskit_node_builder(away.id, |node| node.set_label(t("Put it away")));
            if away.hover_tip(t("Put it away")).clicked() {
                (self.skins.browser.draft, self.skins.browser.details_open) = (None, false);
                // (The keys go back to the card of the skin that shows in its place.)
                let card = skin_card_id(&self.skins.browser.inspecting);
                ui.memory_mut(|memory| if memory.focused().is_some() { memory.request_focus(card) });
            }
        });
    }

    /// A surprise: drawn by lot as `author`'s (on a narrow page it takes the library's place), kept, or taken to the
    /// editor.
    pub(crate) fn surprise_skin(&mut self, what: Surprising, author: String) {
        if self.skins.busy() { return; }
        if what == Surprising::Throw {
            self.skins.throw(crate::maps::random(usize::MAX) as u64, author);
            self.skins.browser.details_open = true;
            return;
        }
        let Some(pack) = self.skins.browser.draft.as_ref().map(|draft| draft.pack.to_pack()) else { return };
        if what == Surprising::Change { self.open_skin_editor(pack); return; }
        let reference = self.skin_reference();
        self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Add { pack, reference });
    }

    /// What each army wears, side by side in `rect` on warm glass (a click shows that skin), a chain between them:
    /// closed while the enemy's follows yours. On a screen of its own (`framed`), else in a small frame. (The same
    /// controls whichever skin is on show: they keep the keys as they change it.)
    fn skin_armies(&mut self, ui: &mut Ui, rect: Rect, framed: Option<&Screen>) {
        const CHAIN: Vec2 = vec2(34.0, 28.0);
        let ctx = ui.ctx().clone();
        let linked = self.config.graphics.enemy_unit_skin.is_empty();
        let idle = !self.skins.busy();
        match framed {
            Some(screen) => {
                let mut works = Works::new(&ctx, screen.weight);
                works.of(rect.expand(steel::reach(screen.weight))).glass(rect, INSET);
                ui.painter().add(works.done());
            }
            None => { ui.painter().add(metal::slab_slim(&ctx, rect, Slab::Field, 0.0, false)); }
        }
        let (edge, inset) = framed.map_or((4.0, 9.0), |screen| (steel::half(screen.weight) + 1.0, by(screen.weight, 12.0, 17.0)));
        let half = (rect.width() / 2.0).floor();
        let sides = [(n("YOURS AND ALLIES"), self.config.graphics.unit_skin.clone(), rect.left(), inset, CHAIN.x * 0.5 + 6.0), (n("ENEMY UNITS"), self.config.graphics.enemy_skin().to_owned(), rect.right() - half, CHAIN.x * 0.5 + 8.0, inset)];
        let mut show = None;
        for (title, id, left, before, after) in sides {
            let at = Rect::from_min_size(pos2(left, rect.top()), vec2(half, rect.height())).shrink(edge);
            let name = selected_name(&self.skins.catalog, &id);
            let there = self.skins.catalog.entries.iter().any(|entry| entry.id == id);
            let response = ui.interact(at, Id::new(("skin_army", title)), if there { Sense::click() } else { Sense::hover() });
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, there, format!("{}: {name}", t(title))));
            let hot = if there { screen::heat(ui, &response) } else { 0.0 };
            if hot > 0.01 { ui.painter().add(screen::wash(at, 0.7 * hot)); }
            let (x, room) = (left + before, (half - before - after).max(1.0));
            let caption = widgets::fitted_galley(ui, |size| RichText::new(t(title)).font(label(size)), 12.0, room, 0.7);
            let worn = widgets::fitted_galley(ui, |size| RichText::new(upper_name(&name)).font(strong(size)), 14.5, room, 0.7);
            let ink = if there { TEXT_BRIGHT.lerp_to_gamma(CREAM_BRIGHT, hot) } else { STEEL_DIM };
            ui.painter().galley_with_override_text_color(screen::standing_on(&caption, x, rect.top() + rect.height() * 0.41), caption, CREAM_DIM);
            screen::lettered(ui, screen::standing_on(&worn, x, rect.top() + rect.height() * 0.77), worn, ink);
            widgets::focus_ring(ui, &response, at);
            if there && response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(t("Preview this skin")).clicked() { show = Some(id); }
        }
        // The chain between them, on the bar that parts them.
        match framed {
            Some(screen) => screen.steel(ui, |works| works.divider(rect.center().x, rect.min.y, rect.max.y)),
            None => { ui.painter().vline(rect.center().x, rect.y_range().shrink(6.0), Stroke::new(1.0, LINE)); }
        }
        let at = Rect::from_center_size(rect.center(), CHAIN).round_ui();
        let words = t("Use the same skin for both sides");
        let response = ui.interact(at, Id::new("skin_armies_chain"), if idle { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, idle, linked, words));
        let hot = if idle { screen::heat(ui, &response) } else { 0.0 };
        ui.painter().add(metal::slab_slim(&ctx, at, if linked { Slab::Main } else { Slab::Plain }, hot, idle && response.is_pointer_button_down_on()));
        chain(ui, at.center(), linked, hot);
        widgets::focus_ring(ui, &response, at);
        let response = if idle { response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(words) } else { response.hover_tip(t("Wait for the skin being read or saved.")) };
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            self.push(Action::SelectEnemySkin(if linked { self.config.graphics.unit_skin.clone() } else { String::new() }));
        }
        if let Some(id) = show {
            self.skins.browser.look_at(id.clone());
            self.skins.browser.reveal = Some(id);
        }
    }

    /// The Skins page's questions: remove a skin, leave the editor with changes, a new skin's name,
    /// a skin imported whose id is installed already.
    pub(crate) fn skin_dialogs(&mut self, ctx: &egui::Context) {
        // (SAVE AS's name takes the keys as the question opens: once.)
        if !matches!(self.skins.ask, Some(Ask::SaveAs(_))) { self.skins.save_as_focused = false; }
        let Some(ask) = self.skins.ask.clone() else { return };
        use ta_ui::panel::{Exit, Panel};
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 520.0);
        let max_height = (ctx.content_rect().height() - 24.0).max(1.0);
        match ask {
            Ask::Delete(id) => {
                let Some(entry) = self.skins.catalog.entries.iter().find(|entry| entry.id == id).cloned() else { self.skins.ask = None; return };
                let title = tf("REMOVE {name}?", &[("name", &ta_ui::i18n::upper(&entry.name))]);
                let mut remove = false;
                let response = ta_ui::panel::modal(ctx, "launcher_skin_delete", Panel::new(&title).exit(Exit::Close).width(width).max_height(max_height).lamps(ta_ui::steel::Lamp::Red), true, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add(egui::Label::new(RichText::new(t("It goes to the Recycle Bin: put it back from there if you change your mind. An army wearing it goes back to Reborn.")).color(TEXT)).wrap());
                    if let Some(path) = &entry.path { ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap()); }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        // (Not while a skin is read or saved: it would be left as it is.)
                        remove = ui.add_enabled(!self.skins.busy(), ActionButton::danger("REMOVE")).disabled_tip(t("Wait for the skin being read or saved.")).clicked();
                        if ui.add(ActionButton::primary("KEEP")).clicked() { self.skins.ask = None; }
                    });
                });
                if remove {
                    self.skins.ask = None;
                    self.delete_skin(&entry);
                } else if response.exit {
                    self.skins.ask = None;
                }
            }
            Ask::Leave => {
                let name = self.skins.editor.as_ref().map_or(String::new(), |editor| editor.manifest.name.clone());
                let title = tf("SAVE {name}?", &[("name", &ta_ui::i18n::upper(&name))]);
                let (mut save, mut discard) = (false, false);
                let response = ta_ui::panel::modal(ctx, "launcher_skin_leave", Panel::new(&title).exit(Exit::Close).width(width).max_height(max_height), true, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add(egui::Label::new(RichText::new(t("This skin has changes that are not saved.")).color(TEXT)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        // (What cannot be undone first, the way out last, as in every question.)
                        discard = ui.add(ActionButton::danger("DISCARD CHANGES")).clicked();
                        save = ui.add_enabled(!self.skins.busy(), ActionButton::primary("SAVE")).clicked();
                        if ui.add(ActionButton::secondary("KEEP EDITING")).clicked() { self.skins.ask = None; }
                    });
                });
                if save {
                    // (Saved, the editor closes, back to the library; should the save fail, it
                    // stays open with what went wrong.)
                    self.skins.ask = None;
                    self.skins.leaving = true;
                    self.push(Action::SaveSkin);
                } else if discard {
                    self.skins.ask = None;
                    self.skins.editor = None;
                } else if response.exit {
                    self.skins.ask = None;
                }
            }
            Ask::SaveAs(mut name) => {
                let mut save = false;
                let focus = !std::mem::replace(&mut self.skins.save_as_focused, true);
                let response = ta_ui::panel::modal(ctx, "launcher_skin_save_as", Panel::new(t("SAVE AS A NEW SKIN")).exit(Exit::Close).width(width).max_height(max_height), true, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(widgets::caption("SKIN NAME"));
                    let field = widgets::field(ui, egui::TextEdit::singleline(&mut name).char_limit(ta_skins::MAX_NAME).desired_width(ui.available_width()).hint_text(t("My unit skin")));
                    ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(t("SKIN NAME")));
                    // The name has the keys as the question opens, the name offered chosen to type
                    // over; after that Tab takes them on, empty or not.
                    if focus {
                        field.request_focus();
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field.id) {
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()))));
                            state.store(ui.ctx(), field.id);
                        }
                    }
                    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        // (Enter as SAVE is: not while a skin is read or saved, which would leave it unsaved.)
                        save = (ui.add_enabled(!name.trim().is_empty() && !self.skins.busy(), ActionButton::primary("SAVE")).clicked() || enter) && !name.trim().is_empty() && !self.skins.busy();
                        if ui.add(ActionButton::secondary("CANCEL")).clicked() { self.skins.ask = None; }
                    });
                });
                if save {
                    self.skins.ask = None;
                    self.push(Action::SaveSkinAs(name.trim().to_string()));
                } else if response.exit || self.skins.ask.is_none() {
                    // (Not named, not saved: leaving the editor, asked for, does not happen either.)
                    self.skins.ask = None;
                    self.skins.leaving = false;
                } else if self.skins.ask.is_some() {
                    self.skins.ask = Some(Ask::SaveAs(name));
                }
            }
            Ask::Replace { file, id, name } => {
                let installed = selected_name(&self.skins.catalog, &id);
                // (The editor's own skin is not replaced under it.)
                let open = self.skins.editor.as_ref().is_some_and(|editor| editor.id.as_deref() == Some(id.as_str()));
                let idle = !self.skins.busy();
                let title = tf("{name} IS INSTALLED ALREADY", &[("name", &ta_ui::i18n::upper(&installed))]);
                let (mut replace, mut both) = (false, false);
                let response = ta_ui::panel::modal(ctx, "launcher_skin_replace", Panel::new(&title).exit(Exit::Close).width(width).max_height(max_height), true, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let text = tf("{name}, in {file}, has the id of a skin you have: {installed}. Replace that skin with it (yours goes to the Recycle Bin), or keep both: the new one goes in under an id of its own.",
                        &[("name", &name), ("file", &ta_skins::shown(&file)), ("installed", &installed)]);
                    ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        replace = ui.add_enabled(idle && !open, ActionButton::danger("REPLACE")).hover_tip(t("Put the imported skin in place of yours, which goes to the Recycle Bin"))
                            .disabled_tip(if open { t("Close the editor first: it has this skin open.") } else { t("Wait for the skin being read or saved.") }).clicked();
                        both = ui.add_enabled(idle, ActionButton::primary("KEEP BOTH")).hover_tip(t("Import it beside yours, under an id of its own")).disabled_tip(t("Wait for the skin being read or saved.")).clicked();
                        if ui.add(ActionButton::secondary("CANCEL")).clicked() { self.skins.ask = None; }
                    });
                });
                let root = self.store.dir().join("skins");
                if replace {
                    self.skins.ask = None;
                    self.skins.start(root, crate::skins::Operation::ImportReplacing(file));
                } else if both {
                    self.skins.ask = None;
                    self.skins.start(root, crate::skins::Operation::ImportKeepingBoth(file));
                } else if response.exit {
                    self.skins.ask = None;
                }
            }
        }
    }

    /// A skin of one's own to the Recycle Bin; an army wearing it back to Reborn.
    fn delete_skin(&mut self, entry: &Entry) {
        use ta_ui::recycle::Outcome;
        let Some(path) = entry.path.clone() else { return };
        if self.skins.busy() { return; }
        match ta_ui::recycle::recycle(&path) {
            Ok(Outcome::Kept) => self.notify(tf("{name} is left where it is", &[("name", &entry.name)]), WARN),
            Ok(outcome) => {
                log::info!("removed skin {}: {} ({outcome:?})", entry.id, path.display());
                if self.config.graphics.unit_skin == entry.id { self.config.graphics.unit_skin = "reborn".into(); }
                if self.config.graphics.enemy_unit_skin == entry.id { self.config.graphics.enemy_unit_skin = "reborn".into(); }
                if self.skins.editor.as_ref().is_some_and(|editor| editor.id.as_deref() == Some(entry.id.as_str())) { self.skins.editor = None; }
                let text = match outcome {
                    Outcome::Recycled => tf("{name} is removed (it is in the Recycle Bin)", &[("name", &entry.name)]),
                    _ => tf("{name} is deleted (it could not go to the Recycle Bin)", &[("name", &entry.name)]),
                };
                self.notify(text, WARN);
                self.rescan_skins();
            }
            Err(e) => {
                log::warn!("removing {}: {e}", path.display());
                self.notify(tf("Could not remove {name}: {error}", &[("name", &entry.name), ("error", &e)]), RED);
            }
        }
    }
}

pub(super) fn skin_search_id() -> egui::Id { egui::Id::new("launcher_skin_search") }

/// The widget of the card (or list row) of the skin `id`.
fn skin_card_id(id: &str) -> Id { Id::new(("skin_card", id)) }

/// A skin's name, a built-in's in the interface's language.
pub(super) fn skin_name(entry: &Entry) -> String { builtin_name(&entry.id).unwrap_or_else(|| entry.name.clone()) }

/// The armies that wear a skin, in a word or two; nothing where none does.
pub(super) fn armies(own: bool, enemy: bool) -> &'static str {
    match (own, enemy) { (true, true) => t("Both armies"), (true, false) => t("Your army"), (false, true) => t("Enemy"), _ => "" }
}

/// What a skin is painted in, in a line beside its colours: a built-in as its card says it, else its pattern and
/// who painted it.
fn painted_in(entry: &Entry) -> String {
    if entry.builtin { return card_detail(entry); }
    let pattern = entry.livery.as_ref().filter(|livery| livery.coverage > 0.0).map(|livery| t(pattern_label(livery.pattern)).to_string());
    pattern.into_iter().chain([card_detail(entry)]).collect::<Vec<_>>().join(" · ")
}

/// A [`worn`] plate's words, how high its lamps are and what it takes besides its words, `tall` as it is.
fn worn_words(ui: &Ui, label: &str, tall: f32, room: f32) -> (std::sync::Arc<egui::Galley>, Vec2, f32) {
    let lamps = vec2(19.0, (tall * 0.36).clamp(10.0, 17.0).round());
    let rest = lamps.x + 9.0 + 2.0 * (metal::slab_inset(vec2(1.0, 1.0)) + 7.0);
    let words = widgets::fitted_galley(ui, |size| RichText::new(t(label)).font(strong(size)), (tall * 0.33).clamp(12.5, 17.0), (room - rest).max(1.0), 0.62);
    (words, lamps, rest)
}

/// The least a [`worn`] plate of `label` is wide.
fn worn_width(ui: &Ui, label: &str, tall: f32) -> f32 {
    let (words, _, rest) = worn_words(ui, label, tall, f32::INFINITY);
    words.size().x.ceil() + rest
}

/// A lit plate in a button's place, `size` large: that an army wears it is so already (`label`, to translate; `tip`
/// translated).
fn worn(ui: &mut Ui, size: Vec2, label: &str, tip: &str) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t(label)));
    let (words, lamps, _) = worn_words(ui, label, size.y, size.x);
    ui.painter().add(metal::slab_slim(ui.ctx(), rect, Slab::Main, 0.0, false));
    let left = rect.center().x - (words.size().x + lamps.x + 9.0) / 2.0;
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect).lamps(Rect::from_min_size(pos2(left, rect.center().y - lamps.y / 2.0).round_ui(), lamps), 3, 3.0, Lamp::Green);
    ui.painter().add(works.done());
    screen::lettered(ui, screen::level_with(&words, left + lamps.x + 9.0, rect.center().y), words, CREAM_BRIGHT);
    response.hover_tip(tip);
}

/// One of the kinds in their rack.
const KIND: Vec2 = vec2(34.0, 30.0);

pub(super) fn skin_battle_id() -> Id { Id::new("skin_in_battle") }

fn battle_words() -> RichText { RichText::new(t("SEE IT IN BATTLE")).font(strong(12.0)) }

/// What its button's words have before them (its mark), past its end.
const BATTLE_MARK: f32 = 22.0;

/// How wide SEE IT IN BATTLE is at the foot of a picture `wide`: its words with its mark, or the mark alone where the
/// unit's name would have next to nothing left.
fn battle_plate(ui: &Ui, wide: f32) -> f32 {
    const NAME: f32 = 104.0;
    let whole = (BATTLE_MARK + widgets::galley(ui, battle_words()).size().x + 2.0 * (metal::slab_inset(vec2(f32::INFINITY, KIND.y)) + 2.0)).ceil();
    if whole <= wide - 3.0 * 12.0 - NAME { whole } else { KIND.x }
}

/// SEE IT IN BATTLE in `rect`, a button over the picture ([`battle_plate`]).
fn in_battle(ui: &mut Ui, rect: Rect, enabled: bool) -> egui::Response {
    let rect = rect.round_ui();
    let said = rect.width() > KIND.x + 1.0;
    let response = ui.interact(rect, skin_battle_id(), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, t("SEE IT IN BATTLE")));
    let (hot, down) = (if enabled { screen::heat(ui, &response) } else { 0.0 }, enabled && response.is_pointer_button_down_on());
    let painter = ui.painter();
    painter.add(if enabled { metal::slab(ui.ctx(), rect, Slab::Plain, hot, down) } else { metal::slab_off(ui.ctx(), rect, Slab::Plain) });
    let ink = if !enabled { STEEL_DIM } else if down { ON_LIVE } else { Slab::Plain.text(hot) };
    let left = rect.left() + metal::slab_inset(rect.size()) + 2.0;
    let mark = pos2(if said { left + 7.0 } else { rect.center().x }, rect.center().y);
    widgets::paint_nav_icon(painter, widgets::NavIcon::Gameplay, Rect::from_center_size(mark, vec2(16.0, 16.0)), ink);
    if said {
        let words = widgets::galley(ui, battle_words());
        painter.galley_with_override_text_color(screen::level_with(&words, left + BATTLE_MARK, rect.center().y), words, ink);
    }
    widgets::focus_ring(ui, &response, rect);
    response
}

/// The kinds of units there are to see a skin on, from `at` on: a rack of small silhouettes over the picture, the
/// one on the turntables lit.
fn kinds(ui: &mut Ui, at: Pos2, chosen: &mut Subjects) {
    let rack = Rect::from_min_size(at, vec2(KIND.x * Subjects::ALL.len() as f32, KIND.y)).round_ui();
    let painter = ui.painter().clone();
    painter.add(metal::slab_slim(ui.ctx(), rack, Slab::Plain, 0.0, false));
    for (i, kind) in Subjects::ALL.into_iter().enumerate() {
        let rect = Rect::from_min_size(rack.min + vec2(KIND.x * i as f32, 0.0), KIND);
        let response = ui.interact(rect, Id::new("skin_kinds").with(i), Sense::click());
        let set = *chosen == kind;
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, set, t(kind.label())));
        if response.clicked() && !set {
            *chosen = kind;
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
        }
        let lit = ta_ui::motion::glide(ui.ctx(), response.id.with("lit"), if set { 1.0 } else { 0.0 }, 0.16);
        let ink = if response.hovered() || response.has_focus() { TEXT_BRIGHT } else { STEEL }.lerp_to_gamma(CREAM_BRIGHT, lit);
        // (The chosen one's glass is lit, a lamp along its foot.)
        let glass = Rect::from_x_y_ranges(rect.x_range().shrink(1.0), rect.y_range().shrink(steel::SLIM_INSET));
        let glass = glass.intersect(rack.shrink(steel::SLIM_INSET));
        painter.rect_filled(glass, 0.0, LIVE_DEEP.gamma_multiply(lit));
        painter.rect_filled(Rect::from_center_size(pos2(glass.center().x, glass.bottom() - 1.5), vec2(glass.width() * lit, 3.0)), 0.0, LIVE.gamma_multiply(lit));
        silhouette(&painter, kind, rect.center() - vec2(0.0, 1.5), ink);
        widgets::focus_ring(ui, &response, rect.shrink(3.0));
        response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(t(kind.label()));
    }
}

/// A kind of unit's silhouette, 22 points wide round `at`: a tank and a kbot from the side and the front, a
/// Commander's star, an aircraft from above, a factory.
fn silhouette(painter: &egui::Painter, kind: Subjects, at: Pos2, ink: Color32) {
    let part = |points: &[(f32, f32)]| { painter.add(Shape::convex_polygon(points.iter().map(|&(x, y)| at + vec2(x, y)).collect(), ink, Stroke::NONE)); };
    let block = |x0: f32, y0: f32, x1: f32, y1: f32| part(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    let hole = |x: f32, y: f32, r: f32| { painter.circle_filled(at + vec2(x, y), r, Color32::from_rgb(12, 12, 11)); };
    match kind {
        Subjects::Tanks => {
            part(&[(-10.5, 3.4), (-8.6, 1.4), (8.6, 1.4), (10.5, 3.4), (8.6, 6.6), (-8.6, 6.6)]);
            for x in [-6.6, -2.2, 2.2, 6.6] { hole(x, 4.0, 1.15); }
            part(&[(-8.8, 0.8), (-7.0, -1.8), (6.4, -1.8), (9.6, 0.8)]);
            part(&[(-5.0, -2.4), (-3.8, -5.8), (2.2, -5.8), (3.8, -2.4)]);
            block(3.0, -5.0, 11.0, -3.4);
        }
        Subjects::Kbots => {
            block(-1.9, -8.6, 1.9, -6.6);
            part(&[(-5.0, -6.2), (5.0, -6.2), (3.6, 0.4), (-3.6, 0.4)]);
            for side in [-1.0f32, 1.0] {
                let (x0, x1) = if side < 0.0 { (-9.0, -5.9) } else { (5.9, 9.0) };
                block(x0, -6.4, x1, 1.4);
                let (x0, x1) = if side < 0.0 { (-3.9, -1.0) } else { (1.0, 3.9) };
                block(x0, 1.2, x1, 6.0);
                let (x0, x1) = if side < 0.0 { (-5.2, -0.9) } else { (0.9, 5.2) };
                block(x0, 5.6, x1, 7.8);
            }
        }
        Subjects::Commanders => {
            let point = |k: usize| {
                let (r, a) = (if k % 2 == 0 { 9.0 } else { 3.9 }, k as f32 * std::f32::consts::PI / 5.0);
                at + vec2(a.sin() * r, 0.6 - a.cos() * r)
            };
            let mut star = egui::Mesh::default();
            star.colored_vertex(at + vec2(0.0, 0.6), ink);
            for k in 0..10 { star.colored_vertex(point(k), ink); }
            for k in 0..10u32 { star.add_triangle(0, k + 1, (k + 1) % 10 + 1); }
            painter.add(Shape::mesh(star));
            // (Its edge again as a line, which is drawn smooth.)
            painter.add(Shape::closed_line((0..10).map(point).collect(), Stroke::new(1.0, ink)));
        }
        Subjects::Aircraft => {
            part(&[(0.0, -9.0), (1.7, -4.0), (1.7, 5.6), (0.0, 7.6), (-1.7, 5.6), (-1.7, -4.0)]);
            for side in [-1.0f32, 1.0] {
                let mut wing = [(1.7, -2.6), (10.6, 3.6), (10.6, 5.0), (1.7, 3.4)].map(|(x, y)| (x * side, y));
                let mut tail = [(1.7, 4.6), (5.0, 7.0), (5.0, 8.0), (1.0, 7.2)].map(|(x, y)| (x * side, y));
                if side < 0.0 { wing.reverse(); tail.reverse(); }
                part(&wing);
                part(&tail);
            }
        }
        Subjects::Buildings => {
            for x in [-9.6, -3.2, 3.2] { part(&[(x, -5.6), (x + 6.4, -1.6), (x, -1.6)]); }
            block(-9.6, -1.4, 9.6, 7.2);
            painter.rect_filled(Rect::from_min_max(at + vec2(-2.6, 2.0), at + vec2(2.6, 7.2)), 0.0, Color32::from_rgb(12, 12, 11));
            for x in [-6.4, 6.4] { painter.rect_filled(Rect::from_center_size(at + vec2(x, 1.6), vec2(3.0, 1.6)), 0.0, Color32::from_rgb(12, 12, 11)); }
        }
    }
}

/// Two links of a chain at `at`: through each other and lit while what stands either side of it goes together, else
/// apart and of steel; `hot` (0 to 1) brighter.
fn chain(ui: &Ui, at: egui::Pos2, closed: bool, hot: f32) {
    let shut = ta_ui::motion::glide(ui.ctx(), ui.id().with("chain_shut"), if closed { 1.0 } else { 0.0 }, 0.18);
    let size = vec2(11.0, 7.0);
    let apart = egui::lerp(7.2..=3.7, shut);
    let ink = STEEL.lerp_to_gamma(CREAM_BRIGHT, shut.max(hot));
    for side in [-1.0, 1.0] {
        let link = Rect::from_center_size(at + vec2(side * apart, 0.0), size);
        ui.painter().rect_stroke(link.translate(vec2(0.0, 1.0)), 3.5, Stroke::new(2.0, Color32::from_black_alpha(140)), StrokeKind::Middle);
        ui.painter().rect_stroke(link, 3.5, Stroke::new(2.0, ink), StrokeKind::Middle);
    }
}

/// A skin's livery in a word or two: its pattern, TA's originals, TA's own colours, or none.
fn livery_fact(entry: &Entry) -> String {
    match entry.livery.as_ref() {
        Some(livery) if livery.coverage > 0.0 => t(pattern_label(livery.pattern)).to_string(),
        Some(livery) if livery.original => t("TA's originals").to_string(),
        Some(_) => t("TA's own colours").to_string(),
        None => t("None").to_string(),
    }
}

/// A card's line under its name: whose it is, or what its livery is.
pub(super) fn card_detail(entry: &Entry) -> String {
    if entry.builtin {
        return match entry.livery.as_ref() {
            Some(livery) if livery.coverage > 0.0 => t(pattern_label(livery.pattern)).to_string(),
            Some(livery) if livery.original => t("TA as it was").to_string(),
            Some(_) => t("TA's own colours").to_string(),
            None => t("Rebuilt in detail").to_string(),
        };
    }
    if entry.author.is_empty() { t("Yours").to_string() } else { tf("By {author}", &[("author", &entry.author)]) }
}

/// A pattern's name, to translate.
pub(super) fn pattern_label(pattern: Pattern) -> &'static str {
    match pattern {
        Pattern::Solid => n("Solid"),
        Pattern::Blotch => n("Blotches"),
        Pattern::Splinter => n("Splinter"),
        Pattern::Digital => n("Digital"),
        Pattern::Stripes => n("Stripes"),
        Pattern::Hex => n("Hex plates"),
        Pattern::Festive => n("Festive"),
        Pattern::Tricolour => n("Tricolour"),
        Pattern::Union => n("Union"),
        Pattern::Stars => n("Stars"),
    }
}

pub(super) fn description(entry: &Entry) -> String {
    if !entry.builtin { return entry.description.clone(); }
    match entry.id.as_str() {
        "reborn" => t("TA's designs as they would stand in the field: worn, matte paint over cold steel, crisp lines, and real road wheels in the tracks.").into(),
        "builtin:heritage" => t("TA as it was: its own shapes and paint as TA drew them, battle-worn, chipped and grimy.").into(),
        "christmas" => t("Evergreen and festive red with snowflakes and gold trim.").into(),
        "builtin:halloween" => t("Witching purple and black splinters, trimmed in pumpkin orange.").into(),
        "builtin:desert" => t("Sand, ochre and earth blotches for desert operations.").into(),
        "builtin:winter" => t("Worn whitewash over grey for winter operations.").into(),
        "builtin:woodlands" => t("Hard-edged green, brown and black for woodland operations.").into(),
        "builtin:navy" => t("Splinters of haze and ocean grey, as a warship's dazzle paint.").into(),
        "builtin:urban" => t("Pixelated greys for fighting among the buildings.").into(),
        "builtin:midnight" => t("Dark gunmetal hex plating that disappears at night.").into(),
        "builtin:tiger" => t("Burnt orange slashed with black stripes.").into(),
        "builtin:ceremonial" => t("Parade white with polished gold edges.").into(),
        "builtin:uk" => t("Navy blue crossed with white and red, as the Union flag.").into(),
        "builtin:usa" => t("Stars and stripes in red, white and blue.").into(),
        "builtin:australia" => t("Green and gold, with stars of the Southern Cross.").into(),
        "builtin:new-zealand" => t("All black, trimmed in silver.").into(),
        "builtin:italy" => t("Il Tricolore: bands of green, white and red.").into(),
        "builtin:france" => t("Le Tricolore: bands of blue, white and red.").into(),
        "builtin:germany" => t("Bands of black, red and gold.").into(),
        _ => entry.description.clone(),
    }
}

/// A built-in skin's name in the interface's language.
pub(super) fn builtin_name(id: &str) -> Option<String> {
    Some(match id {
        "reborn" => t("Reborn"), "christmas" => t("Christmas"), "builtin:halloween" => t("Halloween"),
        "builtin:heritage" => t("Heritage"),
        "builtin:desert" => t("Desert"), "builtin:winter" => t("Winter"),
        "builtin:woodlands" => t("Woodlands"), "builtin:navy" => t("Navy"),
        "builtin:urban" => t("Urban"), "builtin:midnight" => t("Midnight"),
        "builtin:tiger" => t("Tiger"), "builtin:ceremonial" => t("Ceremonial"),
        "builtin:uk" => t("United Kingdom"), "builtin:usa" => t("United States"),
        "builtin:australia" => t("Australia"), "builtin:new-zealand" => t("New Zealand"),
        "builtin:italy" => t("Italy"), "builtin:france" => t("France"), "builtin:germany" => t("Germany"),
        _ => return None,
    }.to_string())
}

fn selected_name(catalog: &ta_skins::Catalog, id: &str) -> String {
    builtin_name(id).unwrap_or_else(|| catalog.entries.iter().find(|entry| entry.id == id).map_or_else(|| id.to_string(), |entry| entry.name.clone()))
}

/// A livery's colours (and its trim) as chips.
pub(super) fn swatches(ui: &mut Ui, livery: &ta_skins::Livery) {
    let colours: Vec<[u8; 3]> = livery.colours.iter().chain(&livery.trim).map(|colour| colour.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(colours.len() as f32 * 30.0, 12.0), Sense::hover());
    for (i, [r, g, b]) in colours.into_iter().enumerate() {
        let chip = Rect::from_min_size(rect.min + vec2(i as f32 * 30.0, 0.0), vec2(26.0, 12.0));
        ui.painter().rect_filled(chip, 0.0, Color32::from_rgb(r, g, b));
        ui.painter().rect_stroke(chip, 0.0, egui::Stroke::new(1.0, Color32::from_black_alpha(120)), egui::StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;
    use crate::app::driven::Driven;
    use clap::Parser;
    use egui::{Event, Key};

    fn app(name: &str) -> (std::path::PathBuf, egui::Context, LauncherApp) {
        let folder = std::env::temp_dir().join(format!("ta_skin_page_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let config = folder.join("config.toml");
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        (folder, ctx, app)
    }

    fn render(ctx: &egui::Context, app: &mut LauncherApp, width: f32, height: f32, events: Vec<egui::Event>) -> String {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))), events, ..Default::default() };
        let mut bounds = egui::Rect::NOTHING;
        let mut output = ctx.run_ui(input, |ui| { app.skins_page(ui); bounds = ui.min_rect(); });
        output.textures_delta.clear();
        assert!(bounds.max.y <= height + 1.0, "the page must stay inside its viewport: {bounds:?}, height={height}");
        fn text(shape: &egui::Shape, into: &mut String) {
            match shape { egui::Shape::Text(t) => { into.push_str(&t.galley.job.text); into.push('\n'); },
                egui::Shape::Vec(items) => for item in items { text(item, into); }, _ => {} }
        }
        let mut labels = String::new();
        for shape in &output.shapes { text(&shape.shape, &mut labels); }
        labels
    }

    /// SEE IT IN BATTLE starts the game on the skin's battle, its army of the commander's side: with a game to
    /// start, and a skin the game can find. Its words are there in the window as it opens; where they have no room
    /// beside the unit's name, or would lie on the unit, its mark stands alone.
    #[test]
    fn a_skin_is_seen_in_battle_from_its_picture() {
        let (folder, ctx, mut app) = app("in_battle");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.skins.browser.look_at("builtin:tiger".into());
        for _ in 0..2 { render(&ctx, &mut app, 1200.0, 800.0, Vec::new()); }
        assert!(ctx.read_response(skin_battle_id()).is_none(), "no game to see it in");
        let game = folder.join("fake_game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES { std::fs::write(game.join(file), b"").unwrap(); }
        app.detection = crate::detect::detect(Some(&game), true);
        let words = render(&ctx, &mut app, 1200.0, 800.0, Vec::new());
        assert!(words.contains("SEE IT IN BATTLE"), "{words}");
        // (The page's room in the smallest window, where the picture is low and the kinds stand at its foot beside the
        // mark; and in the one it opens in.)
        for (size, low) in [((860.0, 480.0), true), ((863.0, 597.0), false)] {
            let [.., words] = [(); 3].map(|_| render(&ctx, &mut app, size.0, size.1, Vec::new()));
            assert_eq!(words.contains("SEE IT IN BATTLE"), !low, "{size:?}: {words}");
            let plate = ctx.read_response(skin_battle_id()).expect("it is in the picture").rect;
            let last = ctx.read_response(Id::new("skin_kinds").with(Subjects::ALL.len() - 1)).expect("the kinds").rect;
            assert!(!plate.intersects(last) && ((plate.center().y - last.center().y).abs() < 1.0) == low, "{size:?}: {plate:?} beside {last:?}");
        }
        // (Twice: the page is laid out by what it measured the pass before.)
        for _ in 0..2 { render(&ctx, &mut app, 1200.0, 800.0, Vec::new()); }
        let rect = ctx.read_response(skin_battle_id()).expect("it is in the picture").rect;
        assert!(rect.height() >= 24.0 && rect.width() > 80.0, "{rect:?}");
        let press = |pressed| vec![Event::PointerMoved(rect.center()), Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }];
        app.actions.clear();
        for events in [press(true), press(false)] { render(&ctx, &mut app, 1200.0, 800.0, events); }
        let started = app.actions.drain(..).find_map(|action| match action { Action::PlayWith(args) => Some(args), _ => None }).expect("the game starts");
        assert_eq!(started, ["--skin-in-battle", "builtin:tiger", "--side", "ARM"]);
        // (In the skin's own page: its words, off the kinds; where the page is so low that the picture stands beside what
        // is said of the skin, in half its width, the mark alone.)
        app.skins.browser.details_open = true;
        for (size, said) in [((740.0, 420.0), true), ((640.0, 480.0), true), ((558.0, 560.0), true), ((558.0, 420.0), true), ((520.0, 360.0), false), ((420.0, 300.0), false)] {
            for _ in 0..3 { render(&ctx, &mut app, size.0, size.1, Vec::new()); }
            let plate = ctx.read_response(skin_battle_id()).expect("still there").rect;
            let last = ctx.read_response(Id::new("skin_kinds").with(Subjects::ALL.len() - 1)).expect("the kinds").rect;
            assert!(!plate.intersects(last) && plate.right() < size.0 && (plate.width() > 80.0) == said, "{size:?}: {plate:?} over {last:?}");
        }
        // A surprise is nothing the game could find yet.
        app.surprise_skin(Surprising::Throw, "Kestrel".into());
        for _ in 0..2 { render(&ctx, &mut app, 1200.0, 800.0, Vec::new()); }
        assert!(ctx.read_response(skin_battle_id()).is_none());
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// However wide the page, "Use the same skin for both sides" goes on whole, after the armies'
    /// skins or on a line of its own, and the search and the cards stay below it, in reach. (At
    /// some widths it was squeezed into what was left of the line: its words in a column a letter
    /// wide, or out of sight with the page below it.)
    #[test]
    fn the_same_skin_box_never_pushes_the_page_out_of_reach() {
        let (folder, ctx, mut app) = app("narrow_armies");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        for width in (420..=760).step_by(10) {
            let width = width as f32;
            for _ in 0..2 {
                render(&ctx, &mut app, width, 2400.0, Vec::new());
            }
            let search = ctx.read_response(skin_search_id()).unwrap_or_else(|| panic!("{width}: the search is laid out"));
            assert!(search.rect.top() < 600.0, "{width}: the search is below the armies, in reach: {:?}", search.rect);
            assert!(search.rect.right() <= width + 1.0, "{width}: the search is on the page: {:?}", search.rect);
        }
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_library_shows_cards_and_details_and_search_never_assigns() {
        let (folder, ctx, mut app) = app("library");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.config.graphics.unit_skin = "builtin:desert".into();
        app.config.graphics.enemy_unit_skin = "builtin:navy".into();
        app.skins.browser.inspecting = "builtin:tiger".into();
        let labels = render(&ctx, &mut app, 1280.0, 1600.0, Vec::new());
        assert!(labels.contains("WOODLANDS\n") && labels.contains("CEREMONIAL\n"), "cards for the built-ins");
        assert!(labels.contains("Burnt orange slashed with black stripes."), "the chosen skin's details beside them");
        assert!(labels.contains("CUSTOMIZE") && !labels.contains("DELETE"), "a built-in is copied, not deleted");
        assert!(labels.contains("Rebuilt in detail") && labels.contains("TA as it was"), "Reborn and Heritage say how they differ");
        app.skins.browser.query = "tiger".into();
        let labels = render(&ctx, &mut app, 1280.0, 800.0, Vec::new());
        assert!(labels.contains("1 / 19"), "how many are left, by the page's name");
        assert!(!labels.contains("WOODLANDS\n"));
        assert_eq!(app.config.graphics.unit_skin, "builtin:desert");
        assert_eq!(app.config.graphics.enemy_skin(), "builtin:navy");
        // A narrow page: the cards, then the details in their place, and back.
        app.skins.browser.query.clear();
        app.skins.browser.details_open = true;
        let labels = render(&ctx, &mut app, 600.0, 760.0, Vec::new());
        assert!(labels.contains("ALL SKINS") && labels.contains("USE FOR YOUR UNITS") && !labels.contains("WOODLANDS"), "{labels}");
        let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        render(&ctx, &mut app, 600.0, 760.0, vec![escape]);
        assert!(!app.skins.browser.details_open);
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn driven(name: &str, pixels: Vec2) -> Driven {
        let (mut player, _, _) = Driven::new(name, &["First"], pixels);
        player.app.open_page(Page::Skins);
        player.until(|player| !player.app.skins.busy() && !player.app.skins.catalog.entries.is_empty());
        player.settle();
        player
    }

    /// Whether the details have this name at their top, in capitals.
    fn titled(player: &Driven, name: &str) -> bool {
        let said = name.to_uppercase();
        player.spoken.iter().filter(|control| control.role == egui::accesskit::Role::Label && control.name == name)
            .any(|title| player.words.iter().any(|word| word.text == said && title.rect.expand(2.0).contains_rect(word.rect)))
    }

    /// The skins' cards on the page as they are spoken of, row by row.
    fn rows(player: &Driven) -> Vec<Vec<String>> {
        let mut cards: Vec<(Rect, String)> = player.app.skins.catalog.entries.iter().filter_map(|entry| {
            let at = player.ctx.read_response(skin_card_id(&entry.id))?.rect;
            let begins = format!("{}, ", skin_name(entry));
            Some((at, player.spoken.iter().find(|control| control.name.starts_with(&begins))?.name.clone()))
        }).collect();
        cards.sort_by(|(a, _), (b, _)| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        cards.chunk_by(|(a, _), (b, _)| (a.top() - b.top()).abs() < 1.0).map(|row| row.iter().map(|(_, name)| name.clone()).collect()).collect()
    }

    /// A skin's name, Enter and Enter are all it takes to dress your units in it. A name that begins so is
    /// meant before one that only has it in its words, and one that finds nothing sends the keys nowhere.
    #[test]
    fn a_name_and_two_enters_dress_your_units() {
        let mut player = driven("skins_two_enters", vec2(1120.0, 720.0));
        assert_eq!(player.app.config.graphics.unit_skin, "reborn");
        let search = "Search skins…";
        player.focus_on(search);
        player.frame(vec![Event::Text("no such skin".into())]);
        player.tap(Key::Enter);
        assert_eq!(player.focused().as_deref(), Some(search));
        player.app.skins.browser.query.clear();
        // ("ur": Urban, not Australia, which has it in its words before it in the library.)
        player.frame(vec![Event::Text("ur".into())]);
        player.settle();
        assert!(player.named("Urban, Digital").is_some(), "{:?}", player.spoken.iter().map(|control| &control.name).collect::<Vec<_>>());
        player.tap(Key::Enter);
        assert!(titled(&player, "Urban"));
        assert_eq!((player.focused().as_deref(), player.app.config.graphics.unit_skin.as_str()), (Some("USE FOR YOUR UNITS"), "reborn"), "nothing is changed by looking");
        player.tap(Key::Enter);
        player.until(|player| player.app.config.graphics.unit_skin == "builtin:urban");
        player.settle();
        assert!(player.says("USED FOR YOUR UNITS") && player.named("YOURS AND ALLIES: Urban").is_some() && player.named("ENEMY UNITS: Urban").is_some(), "both armies, the chain closed");
        assert!(player.named("Urban, Digital, Both armies").is_some(), "and its card says so");
        // The chain opened: the enemy keeps it, whatever yours wear next.
        player.click("Use the same skin for both sides");
        player.until(|player| player.app.config.graphics.enemy_unit_skin == "builtin:urban");
        player.app.skins.browser.query.clear();
        player.settle();
        player.bring("Desert, Blotches");
        player.click("Desert, Blotches");
        player.settle();
        player.click("USE FOR YOUR UNITS");
        player.until(|player| player.app.config.graphics.unit_skin == "builtin:desert");
        player.settle();
        assert_eq!(player.app.config.graphics.enemy_skin(), "builtin:urban");
        assert!(player.named("ENEMY UNITS: Urban").is_some() && player.named("USE FOR ENEMIES").is_some());
        // From what one army wears to the other's with the keys, which stay on what they press.
        for (army, skin) in [("ENEMY UNITS: Urban", "Urban"), ("YOURS AND ALLIES: Desert", "Desert")] {
            player.focus_on(army);
            player.tap(Key::Enter);
            player.settle();
            assert!(titled(&player, skin), "{army}");
            assert_eq!(player.focused().as_deref(), Some(army));
        }
        player.done();
    }

    /// Enter on a skin's card, or Right off the last column, goes on to dressing your units in it, whatever stands
    /// level with the card, and Left from there back to it (not to the card level with the button, which would be
    /// the one chosen then). Once they wear it the keys are on its card again, to go on from.
    #[test]
    fn enter_and_right_lead_to_wearing_a_skin_and_left_back_to_it() {
        let mut player = driven("skins_right_and_left", vec2(1120.0, 720.0));
        let wear = "USE FOR YOUR UNITS";
        // (The last card of each of the first two rows.)
        let rows = rows(&player);
        assert!(rows.len() > 1 && rows[0].len() > 1 && rows[0].len() == rows[1].len(), "{rows:?}");
        let [above, below] = [0, 1].map(|row| rows[row].last().unwrap().as_str());
        let name = |card: &str| card.split(", ").next().unwrap().to_owned();
        for card in [above, below] {
            for way in [Key::ArrowRight, Key::Enter] {
                player.focus_on(card);
                player.settle();
                player.tap(way);
                player.settle();
                assert_eq!(player.focused().as_deref(), Some(wear), "{way:?} from {card}");
                assert!(titled(&player, &name(card)));
                player.tap(Key::ArrowLeft);
                player.settle();
                assert_eq!(player.focused().as_deref(), Some(card), "and back");
                assert!(titled(&player, &name(card)), "it is still the one chosen");
            }
        }
        player.tap(Key::Enter);
        player.tap(Key::Enter);
        let id = player.app.skins.catalog.entries.iter().find(|entry| skin_name(entry) == name(below)).unwrap().id.clone();
        player.until(|player| player.app.config.graphics.unit_skin == id);
        player.settle();
        assert_eq!(player.focused(), Some(format!("{below}, Both armies")));
        // (Worn already, there is nothing to go on to: Right goes where it did.)
        player.tap(Key::ArrowUp);
        player.settle();
        assert_eq!(player.focused().as_deref(), Some(above));
        player.done();
    }

    /// A skin put on is seen, not said: nothing on the page moves for it. With a game running, which goes on in the
    /// skin it began with, it is said.
    #[test]
    fn a_skin_put_on_moves_nothing() {
        let mut player = driven("skins_put_on", vec2(1120.0, 720.0));
        let foot = |player: &Driven, own: &str| player.named(&format!("YOURS AND ALLIES: {own}")).map(|control| control.rect.top());
        player.focus_on("Halloween, Splinter");
        player.settle();
        let stood = foot(&player, "Reborn");
        assert!(stood.is_some());
        // (Not a double click's second: the button has been there for a while.)
        player.wait(1.0);
        player.click("USE FOR YOUR UNITS");
        player.until(|player| player.app.config.graphics.unit_skin == "builtin:halloween");
        player.settle();
        let said = "Your units wear Halloween from the next game or benchmark.";
        assert!(foot(&player, "Halloween") == stood && !player.says(said));
        player.app.show("running");
        player.settle();
        assert!(player.says(said), "the game goes on in the old one");
        player.done();
    }

    /// The kinds of units there are to see a skin on, over its picture: each by its name, one of them set.
    #[test]
    fn the_kinds_of_units_are_chosen_over_the_picture() {
        let mut player = driven("skins_kinds", vec2(1120.0, 720.0));
        for kind in Subjects::ALL {
            let at = player.named(kind.label()).unwrap_or_else(|| panic!("{kind:?}")).rect;
            assert!(at.width() >= 24.0 && at.height() >= 24.0, "{kind:?}: {at:?}");
            player.click(kind.label());
            assert_eq!(player.app.skins.browser.subjects, kind);
        }
        player.done();
    }

    /// A surprise stands in the details until it is kept (it is one of your skins then, and what dresses the
    /// armies has KEEP THIS SKIN's place, which the second of a double click does not press), thrown again, put away, or
    /// left for another skin.
    #[test]
    fn a_surprise_is_thrown_kept_and_left() {
        let mut player = driven("skins_surprise", vec2(1120.0, 720.0));
        let drawn = |player: &Driven| player.app.skins.browser.draft.as_ref().map(|draft| draft.entry().name);
        let cards = player.app.skins.catalog.entries.len();
        // (From the die on the head, or where that has no room for it from the head's menu.)
        player.pixels = vec2(1600.0, 900.0);
        player.settle();
        player.click("SURPRISE ME");
        player.settle();
        let on_the_head = drawn(&player).expect("one is thrown");
        player.pixels = vec2(1120.0, 720.0);
        player.settle();
        assert!(titled(&player, &on_the_head) && player.named("SURPRISE ME").is_none());
        player.click("MORE");
        player.settle();
        player.click("SURPRISE ME");
        player.settle();
        let first = drawn(&player).expect("one is thrown");
        assert_ne!(first, on_the_head);
        let told = |player: &Driven| player.words.iter().any(|word| word.text.starts_with("SURPRISE · "));
        assert!(titled(&player, &first) && told(&player) && player.named("USE FOR YOUR UNITS").is_none());
        // R throws again, and so does ANOTHER.
        player.tap(Key::R);
        let second = drawn(&player).unwrap();
        player.click("ANOTHER");
        player.settle();
        let third = drawn(&player).unwrap();
        assert!(first != second && second != third && titled(&player, &third), "{first}, {second}, {third}");
        // With the keys, as often as one likes: they stay on it.
        player.focus_on("ANOTHER");
        for n in 0..3 {
            let before = drawn(&player).unwrap();
            player.tap(Key::Enter);
            player.settle();
            assert!(drawn(&player).is_some_and(|now| now != before), "{n}: another is drawn");
            assert_eq!(player.focused().as_deref(), Some("ANOTHER"), "{n}");
        }
        // Left for a skin of the library, by Escape, or by its cross.
        let away: [fn(&mut Driven); 3] = [|player| player.click("Heritage, TA as it was"), |player| player.tap(Key::Escape), |player| player.click("Put it away")];
        for (n, put_away) in away.into_iter().enumerate() {
            put_away(&mut player);
            player.settle();
            assert!(drawn(&player).is_none() && titled(&player, "Heritage") && player.named("KEEP THIS SKIN").is_none(), "{n}");
            player.ctx.memory_mut(|memory| if let Some(focused) = memory.focused() { memory.surrender_focus(focused) });
            player.tap(Key::R);
            assert!(drawn(&player).is_some());
        }
        assert_eq!(player.app.skins.catalog.entries.len(), cards, "none of them was kept");
        // Kept.
        let name = drawn(&player).unwrap();
        let keep = player.named("KEEP THIS SKIN").unwrap().rect.center();
        player.click_at(keep);
        player.until(|player| !player.app.skins.busy());
        player.frame(Vec::new());
        player.click_at(keep);
        player.settle();
        let entry = player.app.skins.catalog.entries.iter().find(|entry| entry.name == name).expect("it is one of your skins").clone();
        assert!(!entry.builtin && entry.author == "First" && entry.livery.is_some() && entry.path.as_ref().is_some_and(|path| path.is_dir()), "{entry:?}");
        assert_eq!((player.app.skins.catalog.entries.len(), player.app.skins.browser.inspecting.as_str()), (cards + 1, entry.id.as_str()));
        assert!(titled(&player, &name) && drawn(&player).is_none() && player.app.skins.feedback.is_none());
        assert_eq!(player.app.config.graphics.unit_skin, "reborn", "nor worn at the same press");
        assert_eq!(player.named("USE FOR YOUR UNITS").unwrap().rect.center().round(), keep.round(), "what dresses the armies in it stands there");
        // With the keys, they go on to it.
        player.tap(Key::R);
        player.focus_on("KEEP THIS SKIN");
        player.tap(Key::Enter);
        player.until(|player| !player.app.skins.busy());
        player.settle();
        assert_eq!((player.focused().as_deref(), player.app.skins.catalog.entries.len()), (Some("USE FOR YOUR UNITS"), cards + 2));
        player.done();
    }

    /// Taken to the editor and left there unsaved, a surprise stands in the details as it did; saved, it is the
    /// chosen skin. On a narrow page it takes the library's place, and the way back leaves it.
    #[test]
    fn a_surprise_goes_through_the_editor_and_shows_on_a_narrow_page() {
        let mut player = driven("skins_surprise_editor", vec2(1120.0, 720.0));
        player.tap(Key::R);
        let name = player.app.skins.browser.draft.as_ref().unwrap().entry().name;
        player.click("EDIT");
        player.settle();
        assert!(player.app.skins.editor.as_ref().is_some_and(|editor| editor.manifest.name == name));
        let before = player.app.skins.editor.as_ref().unwrap().manifest.livery.clone();
        player.click("SURPRISE ME");
        assert_ne!(player.app.skins.editor.as_ref().unwrap().manifest.livery, before);
        player.click("UNDO");
        assert_eq!(player.app.skins.editor.as_ref().unwrap().manifest.livery, before, "a throw is one step to undo");
        player.app.skins.editor = None;
        player.settle();
        assert!(titled(&player, &name) && player.named("KEEP THIS SKIN").is_some());
        player.pixels = vec2(700.0, 760.0);
        player.settle();
        player.app.skins.browser.draft = None;
        player.settle();
        assert!(player.named("ALL SKINS").is_none(), "the library");
        // (By its key: where the head has little room the die is in its menu.)
        player.tap(Key::R);
        player.settle();
        assert!(player.named("ALL SKINS").is_some() && player.named("KEEP THIS SKIN").is_some());
        player.click("ALL SKINS");
        player.settle();
        assert!(player.app.skins.browser.draft.is_none() && player.named("ALL SKINS").is_none(), "the library again");
        player.done();
    }

    /// In the editor the keys stay on what they press through what it changes: on UNDO, as the state beside it goes
    /// from unsaved to saved and back; on + COLOUR for as long as there is room for another, then on the cross that
    /// takes one away, until there is one left.
    #[test]
    fn the_editors_keys_stay_on_what_they_press() {
        let mut player = driven("skins_editor_keys", vec2(1600.0, 900.0));
        // (A skin of one's own: opened, it is saved.)
        player.tap(Key::R);
        player.click("KEEP THIS SKIN");
        player.until(|player| !player.app.skins.busy());
        player.settle();
        player.click("EDIT");
        player.until(|player| player.app.skins.editor.is_some());
        player.settle();
        assert!(player.says("Saved"));
        for _ in 0..2 {
            player.click("SURPRISE ME");
            player.wait(2.0);
        }
        player.focus_on("UNDO");
        for saved in [false, true] {
            player.tap(Key::Enter);
            assert_eq!((player.says("Saved"), player.focused().as_deref()), (saved, Some("UNDO")));
        }
        player.focus_on("REDO");
        for more in [true, false] {
            player.tap(Key::Enter);
            assert_eq!((player.says("Unsaved changes"), player.focused().as_deref()), (true, Some("REDO")), "more to do again: {more}");
        }
        let colours = |player: &Driven| player.app.skins.editor.as_ref().and_then(|editor| editor.manifest.livery.as_ref()).map_or(0, |livery| livery.colours.len());
        let (more, fewer) = ("+ COLOUR", "Take the last colour away");
        while colours(&player) > 1 {
            player.bring(fewer);
            player.click(fewer);
        }
        player.focus_on(more);
        for (count, on) in [(2, more), (3, fewer), (2, fewer), (1, more), (2, more)] {
            player.tap(Key::Enter);
            assert_eq!((colours(&player), player.focused().as_deref()), (count, Some(on)));
        }
        player.done();
    }

    /// A skin whose changes are not saved is never replaced unasked: whatever opens another in the editor, or goes
    /// to one in the library, asks first. KEEP EDITING forgets what was asked for; it goes on once the changes are
    /// let go of, or saved.
    #[test]
    fn changes_not_saved_are_asked_about_before_another_skin_takes_their_place() {
        let mut player = driven("skins_at_risk", vec2(1120.0, 720.0));
        let change = |player: &mut Driven| {
            player.app.skins.browser.draft = None;
            player.settle();
            player.tap(Key::R);
            player.click("EDIT");
            player.settle();
            player.click("SURPRISE ME");
            player.settle();
            assert!(player.app.skins.editor.as_ref().is_some_and(|editor| editor.changed()));
        };
        let edited = |player: &Driven| player.app.skins.editor.as_ref().map(|editor| editor.manifest.name.clone());
        let asks = |player: &mut Driven, next: &Action| {
            player.app.push(next.clone());
            player.settle();
            assert_eq!(player.app.skins.ask, Some(Ask::Leave), "{next:?}");
            player.wait(0.6);
        };
        // (A button of the question, not the editor's of the same name under it.)
        let answer = |player: &mut Driven, name: &str| {
            let over = player.named("KEEP EDITING").expect("the question").layer;
            let at = player.spoken.iter().find(|control| control.name == name && control.layer == over).unwrap_or_else(|| panic!("{name}")).rect.center();
            player.click_at(at);
            player.settle();
        };
        let tiger = Action::GoTo(crate::pages::Place::Skin("builtin:tiger".into()), String::new());
        let others = [Action::NewSkin, Action::CustomizeSkin("builtin:desert".into()), tiger.clone()];
        change(&mut player);
        let mine = edited(&player);
        for next in &others {
            asks(&mut player, next);
            assert_eq!(edited(&player), mine, "{next:?}: untouched meanwhile");
            answer(&mut player, "KEEP EDITING");
            assert!(player.app.skins.ask.is_none() && player.app.skins.then.is_none(), "{next:?}: forgotten");
            assert_eq!(edited(&player), mine);
        }
        // Let go of, what was asked for goes on.
        for next in &others {
            asks(&mut player, next);
            answer(&mut player, "DISCARD CHANGES");
            if matches!(next, Action::GoTo(..)) {
                assert!(player.app.skins.editor.is_none() && player.app.skins.browser.inspecting == "builtin:tiger", "it is shown in the library");
            } else {
                player.until(|player| player.app.skins.editor.as_ref().is_some_and(|editor| !editor.changed()));
                assert_ne!(edited(&player), mine, "{next:?}");
            }
            player.app.skins.editor = None;
            player.settle();
            change(&mut player);
        }
        // Saved, too, once it has a name; the name not given, the player stays in the editor.
        let next = Action::CustomizeSkin("builtin:desert".into());
        let mine = edited(&player);
        asks(&mut player, &next);
        answer(&mut player, "SAVE");
        assert!(matches!(player.app.skins.ask, Some(Ask::SaveAs(_))), "{:?}", player.app.skins.ask);
        player.click("CANCEL");
        player.settle();
        assert!(player.app.skins.ask.is_none() && player.app.skins.then.is_none() && edited(&player) == mine);
        asks(&mut player, &next);
        answer(&mut player, "SAVE");
        player.frame(vec![Event::Text("Saved first".into())]);
        player.tap(Key::Enter);
        player.until(|player| edited(player).is_some_and(|name| name.starts_with("Desert")));
        assert!(player.app.skins.catalog.entries.iter().any(|entry| entry.name == "Saved first"), "{:?}", player.app.skins.catalog.entries.iter().map(|entry| &entry.name).collect::<Vec<_>>());
        player.done();
    }

    /// A skin's menu, from a right-click or Shift+F10 on its card: what its details offer (to
    /// dress either army, customize, export), what cannot be done now said so (the army that
    /// wears it already), Escape closing it with the keys back on the card, a choice asked for.
    #[test]
    fn a_skins_menu_offers_its_actions_by_pointer_and_keys() {
        let (folder, ctx, mut app) = app("menu");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.config.graphics.unit_skin = "builtin:desert".into();
        app.config.graphics.enemy_unit_skin = "builtin:navy".into();
        app.skins.browser.inspecting = "builtin:tiger".into();
        let frame = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.skins_page(ui));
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
        // (The menu's, painted over the details that say the same.)
        let find = |texts: &[(String, Rect)], label: &str| texts.iter().rfind(|(text, _)| text == label).map(|(_, rect)| *rect);
        frame(&mut app, Vec::new());
        frame(&mut app, Vec::new());
        let desert = ctx.read_response(Id::new(("skin_card", "builtin:desert"))).expect("the Desert card").rect;
        let at = desert.center();
        frame(&mut app, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: Default::default() }]);
        frame(&mut app, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: Default::default() }]);
        let shown = frame(&mut app, Vec::new());
        assert_eq!(app.skins.browser.inspecting, "builtin:desert", "a right-click chooses it");
        for words in ["USE FOR YOUR UNITS", "Your units wear it now.", "USE FOR ENEMIES", "CUSTOMIZE", "EXPORT…"] {
            assert!(find(&shown, words).is_some(), "{words} in its menu");
        }
        assert!(find(&shown, "REMOVE").is_none(), "a built-in is never removed: nothing to offer");
        let enemies = find(&shown, "USE FOR ENEMIES").unwrap().center();
        frame(&mut app, vec![egui::Event::PointerMoved(enemies), egui::Event::PointerButton { pos: enemies, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        frame(&mut app, vec![egui::Event::PointerButton { pos: enemies, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        assert!(matches!(app.actions.as_slice(), [Action::SelectEnemySkin(id)] if id == "builtin:desert"), "{:?}", app.actions);
        app.actions.clear();
        // With the keys: Shift+F10 on the card with them; Escape gives them back.
        let key = |key, modifiers| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
        let card = Id::new(("skin_card", "builtin:tiger"));
        frame(&mut app, vec![egui::Event::PointerGone]);
        ctx.memory_mut(|m| m.request_focus(card));
        frame(&mut app, Vec::new());
        frame(&mut app, key(egui::Key::F10, egui::Modifiers::SHIFT));
        let shown = frame(&mut app, Vec::new());
        assert_eq!(app.skins.browser.inspecting, "builtin:tiger");
        assert!(find(&shown, "CUSTOMIZE").is_some(), "the menu opens on the card with the keys");
        assert!(ctx.memory(|m| m.focused()).is_some_and(|focused| focused != card), "its first entry takes the keys");
        frame(&mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        frame(&mut app, Vec::new());
        frame(&mut app, Vec::new());
        assert_eq!(ctx.memory(|m| m.focused()), Some(card), "Escape closes it, the keys back on the card");
        assert!(app.actions.is_empty() && app.skins.browser.details_open == false);
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn frame_with_dialogs(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| { app.skins_page(ui); app.skin_dialogs(ui.ctx()); });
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
    }

    fn click(at: egui::Pos2) -> [Vec<egui::Event>; 2] {
        [vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
            vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]]
    }

    /// SAVE AS's name has the keys as it opens, empty or not, and gives them up to Tab (empty, it
    /// took them back every frame; offered a name, it never had them).
    #[test]
    fn the_save_as_name_has_the_keys_once_and_gives_them_up() {
        let (folder, ctx, mut app) = app("save_as_keys");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load("builtin:desert", &folder).unwrap(), None));
        for offered in ["Desert copy", ""] {
            app.skins.ask = Some(Ask::SaveAs(offered.into()));
            frame_with_dialogs(&ctx, &mut app, Vec::new());
            frame_with_dialogs(&ctx, &mut app, Vec::new());
            let field = ctx.memory(|memory| memory.focused()).unwrap_or_else(|| panic!("{offered:?}: the name has the keys"));
            assert!(ctx.text_edit_focused(), "{offered:?}: the name has the keys");
            let tab = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
            frame_with_dialogs(&ctx, &mut app, vec![tab]);
            for _ in 0..3 { frame_with_dialogs(&ctx, &mut app, Vec::new()); }
            assert_ne!(ctx.memory(|memory| memory.focused()), Some(field), "{offered:?}: Tab took the keys on, and they stay there");
            assert_eq!(app.skins.ask, Some(Ask::SaveAs(offered.into())));
            app.skins.ask = None;
            frame_with_dialogs(&ctx, &mut app, Vec::new());
        }
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// While a skin is read or saved, REMOVE waits (pressed, it closed the question and left the
    /// skin as it was), and so does Enter in SAVE AS's name, as its SAVE does (nothing was saved,
    /// and nothing said).
    #[test]
    fn remove_and_save_as_wait_while_a_skin_is_read_or_saved() {
        let (folder, ctx, mut app) = app("busy_dialogs");
        let mine = folder.join("skins").join("mine");
        std::fs::create_dir_all(&mine).unwrap();
        app.skins.catalog.entries.push(Entry { id: "mine".into(), name: "Mine".into(), author: String::new(), description: String::new(), builtin: false,
            path: Some(mine.clone()), livery: None, texture_count: 1, unit_count: 0, version: 0 });
        let busy = app.skins.pretend_busy();
        let find = |texts: &[(String, Rect)], label: &str| texts.iter().find(|(text, _)| text == label).map(|(_, rect)| rect.center());
        app.skins.ask = Some(Ask::Delete("mine".into()));
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        let [press, release] = click(find(&shown, "REMOVE").expect("REMOVE"));
        frame_with_dialogs(&ctx, &mut app, press);
        frame_with_dialogs(&ctx, &mut app, release);
        assert_eq!(app.skins.ask, Some(Ask::Delete("mine".into())), "the question stays while REMOVE waits");
        assert!(mine.is_dir());
        app.skins.ask = None;
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load("builtin:desert", &folder).unwrap(), None));
        app.skins.ask = Some(Ask::SaveAs("Desert copy".into()));
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        assert!(ctx.text_edit_focused(), "the name has the keys");
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        frame_with_dialogs(&ctx, &mut app, vec![enter]);
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        assert_eq!(app.skins.ask, Some(Ask::SaveAs("Desert copy".into())), "Enter waits too");
        assert!(app.actions.is_empty(), "{:?}", app.actions);
        drop(busy);
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The skins of one's own have a filter of their own words (not the jukebox's YOURS); the
    /// armies' captions are translatable words.
    #[test]
    fn the_libraries_words_are_their_own() {
        let (folder, ctx, mut app) = app("words");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        let labels = render(&ctx, &mut app, 1280.0, 900.0, Vec::new());
        assert!(labels.contains("YOUR SKINS") && labels.contains("YOURS AND ALLIES") && labels.contains("ENEMY UNITS"), "{labels}");
        // (A row of choices too narrow for its segments becomes a list, named by its choices.)
        ctx.enable_accesskit();
        let mut subjects = crate::skins::Subjects::Tanks;
        let options: Vec<_> = crate::skins::Subjects::ALL.iter().map(|s| (*s, s.label())).collect();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 200.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| { widgets::segmented_fill(ui, &mut subjects, &options); });
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("accesskit is on");
        assert!(update.nodes.iter().any(|(_, node)| node.role() == egui::accesskit::Role::ComboBox && node.label() == Some("TANKS, KBOTS, COMMANDERS, AIRCRAFT, BUILDINGS")),
            "{:?}", update.nodes.iter().map(|(_, node)| (node.role(), node.label().map(str::to_string))).collect::<Vec<_>>());
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Importing a skin whose id is installed puts the question, and KEEP BOTH installs it beside
    /// the one installed.
    #[test]
    fn a_skin_imported_again_is_kept_beside_the_installed_one() {
        let (folder, ctx, mut app) = app("import_again");
        let root = folder.join("skins");
        let mut pack = ta_skins::load("builtin:navy", &root).unwrap();
        (pack.manifest.id, pack.manifest.name) = ("harbour".into(), "Harbour".into());
        ta_skins::add(&pack, &root).unwrap();
        let file = folder.join("harbour.taskin");
        ta_skins::export("harbour", &root, &file).unwrap();
        app.skins.catalog = ta_skins::list(&root);
        app.skins.start(root.clone(), crate::skins::Operation::Import(file.clone()));
        app.skins.shutdown();
        assert!(matches!(&app.skins.ask, Some(Ask::Replace { id, .. }) if id == "harbour"));
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        for words in ["HARBOUR IS INSTALLED ALREADY", "REPLACE", "KEEP BOTH", "CANCEL"] {
            assert!(shown.iter().any(|(text, _)| text == words), "{words}: {:?}", shown.iter().map(|(t, _)| t).collect::<Vec<_>>());
        }
        let both = shown.iter().find(|(text, _)| text == "KEEP BOTH").unwrap().1.center();
        for events in click(both) { frame_with_dialogs(&ctx, &mut app, events); }
        assert_eq!(app.skins.ask, None);
        app.skins.shutdown();
        assert_eq!(app.skins.browser.inspecting, "harbour-2");
        assert!(ta_skins::load("harbour-2", &root).is_ok() && ta_skins::load("harbour", &root).is_ok());
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A skin just imported (or saved) is offered to either army from what says so, not its
    /// folder; one an army wears already is offered to the other alone.
    #[test]
    fn a_skin_just_imported_is_offered_to_either_army() {
        let (folder, ctx, mut app) = app("use_after_import");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.config.graphics.enemy_unit_skin = "builtin:navy".into();
        app.skins.feedback = Some(crate::skins::Feedback { skin: Some("builtin:navy".into()), ..crate::skins::Feedback::said("Navy is imported.".into(), false) });
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        // (What the notice offers: between its words and DISMISS.)
        let words: Vec<&str> = shown.iter().map(|(text, _)| text.as_str()).collect();
        let from = words.iter().position(|text| *text == "Navy is imported.").expect("the notice");
        let to = from + words[from..].iter().position(|text| *text == "DISMISS").expect("DISMISS");
        assert_eq!(words[from + 1..to], ["USE FOR YOUR UNITS"], "not its folder, nor the army that wears it already");
        let at = shown[from + 1].1.center();
        for events in click(at) { frame_with_dialogs(&ctx, &mut app, events); }
        assert!(matches!(app.actions.as_slice(), [Action::SelectSkin(id)] if id == "builtin:navy"), "{:?}", app.actions);
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// YOUR SKINS with none of one's own says so, and how to have one (no search gone wrong); a
    /// search that finds nothing says what was asked for, CLEAR FILTERS under it, and the details
    /// of the skin chosen before are not left beside it.
    #[test]
    fn an_empty_library_says_why_and_keeps_no_details() {
        let (folder, ctx, mut app) = app("empty_views");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        app.skins.browser.inspecting = "builtin:tiger".into();
        app.skins.browser.filter = Filter::Custom;
        let labels = render(&ctx, &mut app, 1280.0, 900.0, Vec::new());
        assert!(labels.contains("You have no skins of your own yet."), "{labels}");
        let after = labels.split("You have no skins of your own yet.").nth(1).unwrap_or_default();
        assert!(after.contains("NEW SKIN\nIMPORT SKIN…\n"), "offered there: {after}");
        assert!(!labels.contains("Nothing matches") && !labels.contains("CLEAR FILTERS"));
        app.skins.browser.filter = Filter::All;
        app.skins.browser.query = "zzqx".into();
        let labels = render(&ctx, &mut app, 1280.0, 900.0, Vec::new());
        assert!(labels.contains("Nothing matches “zzqx”.\nCLEAR FILTERS"), "{labels}");
        assert!(!labels.contains("Burnt orange slashed with black stripes.") && !labels.contains("CUSTOMIZE"), "no details of the skin chosen before");
        assert_eq!(app.skins.browser.inspecting, "builtin:tiger", "still chosen, for when the search is cleared");
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A new skin's first SAVE asks for its name (the one it has, to type over), as SAVE AS does
    /// on it, never "Desert copy copy"; once saved, SAVE AS offers a numbered copy.
    #[test]
    fn a_new_skins_first_save_asks_for_its_name() {
        let (folder, ctx, mut app) = app("first_save");
        app.skins.catalog = ta_skins::list(&folder.join("skins"));
        let mut pack = ta_skins::load("builtin:desert", &folder).unwrap();
        pack.manifest.name = crate::skin_editor::copy_name("Desert");
        app.skins.editor = Some(crate::skin_editor::Editor::open(pack, None));
        app.apply(Action::SaveSkin, &eframe::Frame::_new_kittest());
        assert_eq!(app.skins.ask, Some(Ask::SaveAs("Desert copy".into())), "named first");
        assert!(!app.skins.busy(), "nothing saved yet");
        app.skins.ask = None;
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        let save_as = shown.iter().find(|(text, _)| text == "SAVE AS…").expect("SAVE AS…").1.center();
        for events in click(save_as) { frame_with_dialogs(&ctx, &mut app, events); }
        assert_eq!(app.skins.ask, Some(Ask::SaveAs("Desert copy".into())), "the name it has, not a copy of it");
        // Leaving with SAVE, the name asked and the question then cancelled: still in the editor.
        app.skins.ask = Some(Ask::Leave);
        app.skins.leaving = true;
        app.apply(Action::SaveSkin, &eframe::Frame::_new_kittest());
        app.skins.ask = None;
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        app.skins.ask = Some(Ask::SaveAs("Desert copy".into()));
        frame_with_dialogs(&ctx, &mut app, Vec::new());
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        let cancel = shown.iter().find(|(text, _)| text == "CANCEL").expect("CANCEL").1.center();
        for events in click(cancel) { frame_with_dialogs(&ctx, &mut app, events); }
        assert!(app.skins.ask.is_none() && !app.skins.leaving && app.skins.editor.is_some(), "not named, not saved, not left");
        // Saved once: SAVE AS offers a numbered copy.
        if let Some(editor) = app.skins.editor.as_mut() { editor.id = Some("desert-copy".into()); }
        for _ in 0..2 { frame_with_dialogs(&ctx, &mut app, Vec::new()); }
        let shown = frame_with_dialogs(&ctx, &mut app, Vec::new());
        let save_as = shown.iter().find(|(text, _)| text == "SAVE AS…").expect("SAVE AS…").1.center();
        for events in click(save_as) { frame_with_dialogs(&ctx, &mut app, events); }
        assert_eq!(app.skins.ask, Some(Ask::SaveAs("Desert copy 2".into())));
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Up goes to the card above from any row, not past the rows between to the page's controls; a
    /// skin removed gives its place, and the keys its card had, to the next (the last to the one
    /// before), the details it showed on a narrow page to the library.
    #[test]
    fn up_goes_to_the_card_above_and_a_skin_removed_gives_way_to_the_next() {
        let (folder, ctx, mut app) = app("up_and_removed");
        app.skins.catalog.entries = (0..24).map(|i| Entry { id: format!("skin-{i:02}"), name: format!("Skin {i:02}"),
            author: String::new(), description: String::new(), builtin: false, path: None, livery: None, texture_count: 1, unit_count: 0, version: 0 }).collect();
        app.skins.browser.inspecting = "skin-00".into();
        let id = |at: usize| skin_card_id(&format!("skin-{at:02}"));
        for _ in 0..3 { render(&ctx, &mut app, 1280.0, 900.0, Vec::new()); }
        let top = |at: usize| ctx.read_response(id(at)).map(|card| card.rect.top());
        let across = (0..24).take_while(|at| top(*at) == top(0)).count();
        assert!((2..=6).contains(&across), "{across} cards in a row");
        let from = 2 * across + 1;
        app.skins.browser.reveal = Some(format!("skin-{from:02}"));
        ctx.memory_mut(|memory| memory.request_focus(id(from)));
        for _ in 0..3 { render(&ctx, &mut app, 1280.0, 900.0, Vec::new()); }
        let press = |app: &mut LauncherApp, key: egui::Key| {
            for pressed in [true, false] {
                render(&ctx, app, 1280.0, 900.0, vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }]);
            }
            (0..24).find(|at| ctx.memory(|memory| memory.focused()) == Some(id(*at)))
        };
        for to in [across + 1, 1] {
            assert_eq!(press(&mut app, egui::Key::ArrowUp), Some(to));
        }
        // (Out of the list. And from the search field down to what it found, a card: not nowhere, and
        // not to the list as a whole.)
        assert_eq!(press(&mut app, egui::Key::ArrowUp), None);
        let on = ctx.memory(|memory| memory.focused()).and_then(|on| ctx.read_response(on)).expect("the keys are on what stands over it").rect;
        assert!(on.bottom() < 40.0, "in the page's head: {on:?}");
        ctx.memory_mut(|memory| memory.request_focus(skin_search_id()));
        // (The list comes to rest at its top.)
        for _ in 0..40 { render(&ctx, &mut app, 1280.0, 900.0, Vec::new()); }
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(skin_search_id()));
        while press(&mut app, egui::Key::ArrowDown).is_none_or(|at| at >= across) {
            let over = ctx.memory(|memory| memory.focused()).filter(|on| *on != skin_search_id()).and_then(|on| ctx.read_response(on)).expect("on from the field").rect;
            assert!(over.bottom() <= top(0).unwrap(), "{over:?} is over the list, {:?}", top(0));
        }
        ctx.memory_mut(|memory| memory.request_focus(id(1)));
        render(&ctx, &mut app, 1280.0, 900.0, Vec::new());
        app.skins.catalog.entries.retain(|entry| entry.id != "skin-01");
        for _ in 0..2 { render(&ctx, &mut app, 1280.0, 900.0, Vec::new()); }
        assert_eq!(app.skins.browser.inspecting, "skin-02");
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(id(2)));
        app.skins.browser.inspecting = "skin-23".into();
        render(&ctx, &mut app, 600.0, 760.0, Vec::new());
        app.skins.browser.details_open = true;
        render(&ctx, &mut app, 600.0, 760.0, Vec::new());
        assert!(app.skins.browser.details_open);
        app.skins.catalog.entries.retain(|entry| entry.id != "skin-23");
        render(&ctx, &mut app, 600.0, 760.0, Vec::new());
        assert_eq!((app.skins.browser.inspecting.as_str(), app.skins.browser.details_open), ("skin-22", false));
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_large_library_draws_only_the_cards_in_view() {
        let (folder, ctx, mut app) = app("large");
        app.skins.catalog.entries = (0..2000).map(|i| Entry { id: format!("skin-{i:04}"), name: format!("Skin {i:04}"),
            author: format!("Maker {i:04}"), description: "Custom paint".into(), builtin: false, path: None, livery: None, texture_count: 1, unit_count: 0, version: 0 }).collect();
        app.config.graphics.unit_skin = "skin-0000".into();
        app.skins.browser.inspecting = "skin-0000".into();
        let labels = render(&ctx, &mut app, 1120.0, 720.0, Vec::new());
        assert!(labels.contains("SKIN 0000"));
        assert!(!labels.contains("SKIN 1999"), "offscreen cards must not be drawn");
        app.skins.browser.query = "maker 1999".into();
        let labels = render(&ctx, &mut app, 1120.0, 720.0, Vec::new());
        assert!(labels.contains("SKIN 1999"));
        assert_eq!(app.skins.browser.inspecting, "skin-0000", "filtering must not change the inspected skin");
        for (width, height) in [(470.0, 400.0), (720.0, 500.0), (1120.0, 560.0)] {
            render(&ctx, &mut app, width, height, Vec::new());
        }
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
