//! The Mods page's load order: the mods that are on, in the order the game loads them (where two
//! change the same file, the later one wins), over the game itself, to drag into place or move
//! with the keys or the buttons; each saying which of the others it shares files with, and who
//! wins them (with the pointer on it, those mods' rows are joined to it); under them the order
//! the game will use, or what is wrong with it and its quick fixes.
//! Over them, the mod sets: load orders saved by name, one chosen to make it the order on (the
//! Play page's banner has the chooser too).

use egui::{Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;

use super::sentence;
use crate::app::{Action, LauncherApp, ModsTab};
use crate::modlist::{self, Blocker, Resolution};
use crate::theme::*;
use crate::widgets::{self, Glyph, Mark};

/// A row's height.
const ROW: f32 = 68.0;
/// The game's row's height, over the mods.
const BASE_ROW: f32 = 46.0;
/// A row's picture: the mod's banner, 2:1, past the grip and the number.
const THUMB: egui::Vec2 = vec2(84.0, 42.0);
const THUMB_AT: f32 = 64.0;
/// Where a row's words start, past its picture.
const WORDS_AT: f32 = THUMB_AT + 84.0 + 12.0;
/// A mod's picture in the tray of those off, under the order (in the middle of where a mod's in
/// the order is).
const OFF_THUMB: egui::Vec2 = vec2(64.0, 32.0);

/// Which of the other mods on a mod shares files with, as far as it is known.
enum Shared {
    /// Being worked out.
    Working,
    /// It could not be worked out (the mod could not be read).
    Unknown,
    /// The mods before it whose files it replaces, and those after it replacing its own, by id,
    /// with how many.
    Known { over: Vec<(String, usize)>, under: Vec<(String, usize)> },
}

impl LauncherApp {
    pub(super) fn load_order_view(&mut self, ui: &mut Ui) {
        // (No word alone on its last line: "keys." was, at the default window's size.)
        widgets::pretty_label(ui, RichText::new(t("Mods load from the top down: where two change the same file, the lower one wins. Drag a mod to move it, or use Alt with the arrow keys.")).color(STEEL));
        ui.add_space(space::S);
        // The mod sets: the one this order is (or none), the others to choose; and this order saved
        // as one.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            self.mod_set_chooser(ui, false);
            let save = ui.add_enabled(!self.config.mods.enabled.is_empty(), widgets::ActionButton::secondary("SAVE AS SET…").height(widgets::CONTROL_HEIGHT));
            let save = if self.config.mods.enabled.is_empty() { save.disabled_tip(t("Turn mods on first: a set is the order of the mods that are on.")) }
                else { save.hover_tip(t("Keep this load order by a name, to come back to it in one go")) };
            if save.clicked() { self.push(Action::SaveModSetAs(self.config.mods.enabled.clone())); }
        });
        ui.add_space(space::S);
        let enabled = self.config.mods.enabled.clone();
        if enabled.is_empty() {
            super::wrapped(ui, t("No mods are on: the game runs as it is. Turn mods on in the library."), STEEL);
            if widgets::text_link(ui, "TO THE LIBRARY").clicked() { self.mods_tab = ModsTab::Library; }
            // (Or here: those installed, each with its switch.)
            let mut actions = Vec::new();
            let area = egui::ScrollArea::vertical().id_salt("mod_load_order").auto_shrink([false, true]);
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.off_rows(ui, &enabled, &mut actions);
            });
            for action in actions { self.push(action); }
            self.mod_menu(ui, ui.available_width() >= super::mods::SPLIT, true);
            return;
        }
        // (The order the game will use, or what is wrong, takes the foot of the page.)
        let footer = if matches!(self.mods.resolution, Resolution::Ok(_)) { 64.0 } else { 96.0 };
        let height = (ui.available_height() - footer).max(ROW * 2.0);
        let mut area = egui::ScrollArea::vertical().id_salt("mod_load_order").max_height(height).auto_shrink([false, true]);
        if let Some(offset) = self.capture_scroll { area = area.vertical_scroll_offset(offset); }
        let mut moves = None;
        let mut actions = Vec::new();
        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            base_row(ui);
            let mut rows = Vec::new();
            // (The row the pointer is on, and the mods it shares files with: their rows joined to
            // it once all are drawn.)
            let mut pointed = None;
            for (index, id) in enabled.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                rows.push(rect);
                // (What it shares, asked for the rows in view: worked out one mod at a time.)
                let shared = if ui.is_rect_visible(rect) { self.shared_files(id) } else { Shared::Working };
                if let Some(action) = self.load_order_row(ui, rect, index, id, enabled.len(), &shared, &mut moves) { actions.push(action); }
                if self.mod_library.dragging.is_none() && ui.rect_contains_pointer(rect) && let Shared::Known { over, under } = shared {
                    pointed = Some((index, over, under));
                }
            }
            if let Some((index, over, under)) = pointed { join_shared(ui, &rows, &enabled, index, &over, &under); }
            self.drag_rows(ui, &rows, &mut moves);
            self.off_rows(ui, &enabled, &mut actions);
        });
        if let Some((from, to)) = moves {
            modlist::move_to(&mut self.config.mods.enabled, from, to);
            self.mods.refresh(&self.config.mods.enabled);
            ui.ctx().request_repaint();
        }
        for action in actions { self.push(action); }
        ui.add_space(space::S);
        self.load_order_status(ui, &enabled);
        // (A row's right-click, or Shift+F10: the mod's menu, its moves among the rest.)
        self.mod_menu(ui, ui.available_width() >= super::mods::SPLIT, true);
    }

    /// The mod sets' chooser: the set the load order is now (else UNSAVED ORDER), the sets to make
    /// it, each with its mods on hover. `compact`: the Play page's, there only once a set is saved.
    pub(crate) fn mod_set_chooser(&mut self, ui: &mut Ui, compact: bool) {
        let sets = &self.config.mods.sets;
        if sets.is_empty() && compact { return; }
        let current = self.config.mods.set_of(&self.config.mods.enabled).map(|set| set.name.clone());
        let shown = current.clone().unwrap_or_else(|| t("Unsaved order").to_string());
        let label = t("MOD SET");
        let width = widgets::combo_width(ui, std::iter::once(shown.clone()).chain(sets.iter().map(|set| set.name.clone())).map(|name| format!("{label}  {name}")), if compact { 140.0 } else { 180.0 });
        let mut job = egui::text::LayoutJob::default();
        job.append(&format!("{label}  "), 0.0, egui::TextFormat::simple(strong(10.5), STEEL));
        job.append(&shown, 0.0, egui::TextFormat::simple(body(13.0), if current.is_some() { TEXT } else { STEEL }));
        let mut chosen = None;
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        let response = egui::ComboBox::from_id_salt(("mod_set_chooser", compact)).width(width).wrap_mode(egui::TextWrapMode::Truncate)
            .selected_text(job)
            .show_ui(ui, |ui| {
                if sets.is_empty() {
                    ui.label(RichText::new(t("No sets yet: SAVE AS SET… keeps the order on.")).color(STEEL));
                }
                for set in sets {
                    let mods = if set.mods.is_empty() { t("No mods").to_string() } else { names(&set.mods) };
                    if ui.selectable_label(current.as_deref() == Some(set.name.as_str()), &set.name).on_hover_text(mods).clicked() && current.as_deref() != Some(set.name.as_str()) {
                        chosen = Some(set.name.clone());
                    }
                }
            }).response;
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{label} {shown}")));
        let response = response.hover_tip(t("Load orders you saved by name: choose one to make it the order on"));
        if response.changed() || chosen.is_some() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
        if let Some(name) = chosen { self.push(Action::UseModSet(name)); }
    }

    /// The load order made the set `name`'s: the mods on that are not in it off (their places
    /// kept), its own on in its order, but for those installed nowhere now and those of it that
    /// need them, however indirectly (on, they would stop the game); said, with UNDO.
    pub(crate) fn use_mod_set(&mut self, name: &str) {
        let Some(set) = self.config.mods.set(name).cloned() else { return };
        let (mut mods, gone): (Vec<String>, Vec<String>) = set.mods.iter().cloned().partition(|id| self.mods.get(id).is_some());
        // (An add-on of the set whose base mod is gone, left on, stopped the game: it goes too.)
        let mut needing: Vec<String> = Vec::new();
        for id in &gone {
            for on in self.mods.dependents_on(id, &mods) {
                if !needing.contains(&on) { needing.push(on); }
            }
        }
        mods.retain(|id| !needing.contains(id));
        if self.config.mods.enabled == mods && gone.is_empty() { return; }
        let before = self.config.mods.enabled.clone();
        let off: Vec<String> = before.iter().filter(|id| !mods.contains(id)).cloned().collect();
        modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.mod_library.places);
        self.config.mods.enabled = mods;
        self.mods.refresh(&self.config.mods.enabled);
        if gone.is_empty() {
            self.notify_with(tf("The mod set {name} is on: its mods, in its order.", &[("name", &set.name)]), GREEN, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
        } else {
            let names: Vec<String> = gone.iter().map(|id| self.mod_name(id)).collect();
            let text = if needing.is_empty() {
                tf("The mod set {name} is on, but for what is no longer installed: {mods}.", &[("name", &set.name), ("mods", &super::listed(&names))])
            } else {
                let needs: Vec<String> = needing.iter().map(|id| self.mod_name(id)).collect();
                tf("The mod set {name} is on, but for what is no longer installed, {mods}, and what needs it: {needing}.",
                    &[("name", &set.name), ("mods", &super::listed(&names)), ("needing", &super::listed(&needs))])
            };
            self.notify_with(text, AMBER, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
        }
    }

    /// SAVE AS SET…'s dialog: a name for the order it saves (the set's own where the order is one,
    /// to keep it up to date), the sets saved (each to delete), SAVE (REPLACE where a set has the
    /// name typed) and CANCEL. Enter saves; Escape closes it.
    pub(crate) fn mod_set_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.mod_set_dialog.clone() else { return };
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 520.0);
        let height = (ctx.content_rect().height() - 24.0).max(1.0);
        let title = t("SAVE AS SET").to_string();
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        let order = names(&dialog.mods);
        let sets = self.config.mods.sets.clone();
        let (mut save, mut cancel, mut delete) = (false, false, None);
        let response = ta_ui::panel::modal(ctx, "launcher_mod_set", ta_ui::panel::Panel::new(&title).exit(ta_ui::panel::Exit::Close).width(width).max_height(height), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(tf("A mod set keeps a load order by a name: {mods}.", &[("mods", &order)])).color(TEXT)).wrap());
            ui.label(widgets::caption("NAME"));
            let field = ui.add(egui::TextEdit::singleline(&mut dialog.name).char_limit(ta_config::MOD_SET_NAME).desired_width(ui.available_width().min(360.0)).hint_text(t("Escalation nights, Naval battles…")));
            if std::mem::take(&mut dialog.focus) { field.request_focus(); }
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let named = !dialog.name.trim().is_empty();
            let replaces = sets.iter().any(|set| set.name.trim().to_lowercase() == dialog.name.trim().to_lowercase());
            if !sets.is_empty() {
                ui.add_space(space::XS);
                ui.label(widgets::caption("YOUR SETS"));
                for set in &sets {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mods = if set.mods.is_empty() { t("No mods").to_string() } else { names(&set.mods) };
                        if widgets::icon_button(ui, Glyph::Trash, true).hover_tip(tf("Forget the set {name} (its mods stay as they are)", &[("name", &set.name)])).clicked() {
                            delete = Some(set.name.clone());
                        }
                        ui.add(egui::Label::new(RichText::new(&set.name).font(strong(13.5)).color(TEXT_BRIGHT)).truncate()).on_hover_text(&mods);
                        ui.add(egui::Label::new(RichText::new(mods.clone()).color(STEEL)).truncate());
                    });
                }
            }
            ui.add_space(space::XS);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let label = if replaces { ta_ui::i18n::n("REPLACE") } else { ta_ui::i18n::n("SAVE") };
                let button = ui.add_enabled(named, widgets::ActionButton::primary(label));
                let button = if named { button.hover_tip(if replaces { t("Save this order in place of the set of this name") } else { t("Save this order as a new set") }) } else { button.disabled_tip(t("Give the set a name first.")) };
                save = button.clicked() || entered && named;
                cancel = ui.add(widgets::ActionButton::secondary("CANCEL")).clicked();
            });
        });
        if let Some(name) = delete {
            self.config.mods.remove_set(&name);
            self.notify(tf("The mod set {name} is forgotten: its mods stay as they are.", &[("name", &name)]), AMBER);
        }
        if save {
            let name = dialog.name.trim().to_string();
            if self.config.mods.save_set(&name, &dialog.mods) {
                self.notify(tf("The mod set {name} is saved: choose it on the load order, or on the Play page, to come back to it.", &[("name", &name)]), GREEN);
            }
            self.mod_set_dialog = None;
        } else if cancel || response.exit {
            self.mod_set_dialog = None;
        } else {
            self.mod_set_dialog = Some(dialog);
        }
    }

    /// Which of the other mods on the mod `id` shares files with, asked for if it is not known.
    fn shared_files(&mut self, id: &str) -> Shared {
        if self.mods.get(id).is_none() { return Shared::Unknown; }
        let request = self.changes_request(id);
        let key = request.key();
        match self.mod_library.changes.get(move || request, &key) {
            None => Shared::Working,
            Some(Err(_)) => Shared::Unknown,
            Some(Ok(changes)) => Shared::Known { over: changes.over.clone(), under: changes.under.clone() },
        }
    }

    /// One mod of the order: where it is, its picture, what it is and which of the others it
    /// shares files with, its check, and its moves.
    #[allow(clippy::too_many_arguments)]
    fn load_order_row(&mut self, ui: &mut Ui, rect: Rect, index: usize, id: &str, count: usize, shared: &Shared, moves: &mut Option<(usize, usize)>) -> Option<Action> {
        let row = ui.interact(rect, Id::new(("load_order_row", id)), Sense::click_and_drag());
        let entry = self.mods.get(id).cloned();
        let name = entry.as_ref().map_or(id.to_string(), |entry| crate::supcom::mod_name(&entry.info.manifest).to_string());
        row.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, tf("{n}. {name}", &[("n", &(index + 1)), ("name", &name)])));
        widgets::reveal_focus(ui, &row);
        if let Some((at, keys)) = crate::library::menu::asked(ui, &row) {
            crate::library::menu::open(ui.ctx(), super::mods::mod_menu_id(), id, at, keys.then_some(row.id));
        }
        if row.drag_started() { self.mod_library.dragging = Some((id.to_string(), index)); }
        if self.mod_library.order_reveal.as_deref() == Some(id) {
            self.mod_library.order_reveal = None;
            ui.scroll_to_rect(rect, None);
        }
        // The keys: Alt with Up and Down a step, with Home and End to either end.
        if row.has_focus() && self.search_shortcuts_allowed(ui) {
            let key = ui.input_mut(|input| [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::Home, egui::Key::End]
                .into_iter().find(|key| input.consume_key(egui::Modifiers::ALT, *key)));
            let to = match key {
                Some(egui::Key::ArrowUp) => index.checked_sub(1),
                Some(egui::Key::ArrowDown) => (index + 1 < count).then_some(index + 1),
                Some(egui::Key::Home) => Some(0),
                Some(egui::Key::End) => Some(count - 1),
                _ => None,
            };
            if let Some(to) = to.filter(|to| *to != index) {
                *moves = Some((index, to));
                self.mod_library.order_reveal = Some(id.to_string());
            }
        }
        let mut action = None;
        if ui.is_rect_visible(rect) {
            let dragged = self.mod_library.dragging.as_ref().is_some_and(|(dragged, _)| dragged == id);
            let hot = row.hovered() || dragged;
            let painter = ui.painter();
            ta_ui::panel::row_state(painter, rect, dragged, hot);
            painter.add(ta_ui::metal::seam(rect.x_range().shrink(4.0), rect.bottom() - 1.0));
            // The grip: two columns of dots.
            for column in 0..2 {
                for dot in 0..3 {
                    painter.circle_filled(pos2(rect.left() + 12.0 + column as f32 * 5.0, rect.center().y - 6.0 + dot as f32 * 6.0), 1.6, if hot { STEEL } else { STEEL_DIM });
                }
            }
            painter.text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, format!("{:02}", index + 1), display(22.0), AMBER_DIM);
            self.mod_thumbnail(ui, Rect::from_min_size(pos2(rect.left() + THUMB_AT, rect.center().y - THUMB.y * 0.5), THUMB), id);
            widgets::focus_ring(ui, &row, rect.shrink(3.0));
        }
        // The controls at the right, the words in what is left.
        let controls = Rect::from_min_max(pos2(rect.left() + WORDS_AT, rect.top()), pos2(rect.right() - 8.0, rect.bottom()));
        let mut used = 0.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(controls).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            match &entry {
                Some(_) => {
                    let mut on = true;
                    if widgets::toggle_named(ui, &mut on, &name).hover_tip(t("Turn the mod on or off for the next game")).changed() { action = Some(Action::DisableMod(id.to_string())); }
                }
                None => {
                    if widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Remove from the load order")).clicked() { action = Some(Action::DisableMod(id.to_string())); }
                }
            }
            ui.add_space(6.0);
            for (glyph, to, enabled) in [(Glyph::Bottom, count - 1, index + 1 < count), (Glyph::Down, index + 1, index + 1 < count), (Glyph::Up, index.saturating_sub(1), index > 0), (Glyph::Top, 0, index > 0)] {
                let tip = match glyph { Glyph::Top => t("Move to the top"), Glyph::Up => t("Load earlier"), Glyph::Down => t("Load later"), _ => t("Move to the bottom") };
                if widgets::icon_button(ui, glyph, enabled).hover_tip(tip).clicked() {
                    *moves = Some((index, to));
                    self.mod_library.order_reveal = Some(id.to_string());
                }
            }
            if ui.available_width() > 260.0 {
                ui.add_space(6.0);
                match &entry {
                    Some(_) => {
                        let (label, colour) = super::mod_report::validation_badge(&self.mod_validation.status(id));
                        // (Its click has a place of its own over it: asked of the tag itself, which takes none as
                        // it is drawn, it lost the keyboard's focus every frame.)
                        let badge = widgets::tag(ui, label, colour).rect;
                        let badge = ui.interact(badge, Id::new(("mod_order_report", id)), Sense::click());
                        badge.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(label)));
                        let badge = badge.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Open the mod's report (MOD INFO)"));
                        if badge.clicked() { action = Some(Action::ShowModReport(id.to_string())); }
                    }
                    None => { widgets::tag(ui, "NOT FOUND", RED); }
                }
            }
            // (Hidden from the library, it loads all the same: said here, where it does.)
            if self.config.mods.is_hidden(id) && ui.available_width() > 220.0 {
                ui.add_space(2.0);
                widgets::tag(ui, &super::mods::hidden_label(), AMBER).hover_tip(t("Hidden from the library: it still loads, in this order."));
            }
            used = controls.width() - ui.available_width();
        });
        let words = Rect::from_min_max(pos2(rect.left() + WORDS_AT, rect.top()), pos2((rect.right() - 8.0 - used - 10.0).max(rect.left() + WORDS_AT + 60.0), rect.bottom()));
        if ui.is_rect_visible(words) {
            let detail = match &entry {
                Some(entry) => self.order_detail(entry),
                None => t("Enabled in your settings, but not installed in any mod folder.").to_string(),
            };
            let line = |text: &str, font: egui::FontId, colour| egui::WidgetText::from(RichText::new(text).font(font).color(colour))
                .into_galley(ui, Some(egui::TextWrapMode::Truncate), words.width().max(1.0), egui::TextStyle::Body);
            let title = line(&name, strong(15.0), TEXT_BRIGHT);
            let under = line(&detail, body(12.0), STEEL);
            // (A third line, of the mods it shares files with, for a mod that is installed.)
            let third = if entry.is_some() { CHIP + 4.0 } else { 0.0 };
            let top = words.center().y - (title.size().y + under.size().y + 1.0 + third) * 0.5;
            let below = top + title.size().y + 1.0;
            let chips = below + under.size().y + 4.0;
            ui.painter().galley(pos2(words.left(), top), title, TEXT_BRIGHT);
            ui.painter().galley(pos2(words.left(), below), under, STEEL);
            if entry.is_some() { self.shared_chips(ui, id, pos2(words.left(), chips), words.width(), shared); }
        }
        action
    }

    /// The mods the mod `id` shares files with, as chips from `at` across `width`: those before it
    /// whose files it replaces, green, an arrow up; those after it replacing its own, amber, an
    /// arrow down; how many files each under the pointer. None: said, dim.
    fn shared_chips(&self, ui: &Ui, id: &str, at: Pos2, width: f32, shared: &Shared) {
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(Rect::from_min_size(at, vec2(width, CHIP + 2.0))));
        let (over, under) = match shared {
            Shared::Working => {
                painter.text(pos2(at.x, at.y + CHIP * 0.5), Align2::LEFT_CENTER, t("Working it out…"), body(11.5), STEEL_DIM);
                return;
            }
            Shared::Unknown => return,
            Shared::Known { over, under } => (over, under),
        };
        if over.is_empty() && under.is_empty() {
            painter.text(pos2(at.x, at.y + CHIP * 0.5), Align2::LEFT_CENTER, t("No files in common with the other mods on"), body(11.5), STEEL_DIM);
            return;
        }
        let mut x = at.x;
        let all: Vec<(bool, &String, usize)> = over.iter().map(|(other, n)| (true, other, *n)).chain(under.iter().map(|(other, n)| (false, other, *n))).collect();
        for (k, &(up, other, n)) in all.iter().enumerate() {
            let name = self.mod_name(other);
            let colour = if up { GREEN } else { AMBER };
            let words = widgets::galley(ui, RichText::new(&name).font(body(11.5)).color(TEXT));
            let count = widgets::galley(ui, RichText::new(n.to_string()).font(strong(11.0)).color(colour));
            let wide = 8.0 + 8.0 + 5.0 + words.size().x.min(150.0) + 6.0 + count.size().x + 8.0;
            // (What does not fit: how many more, the rest under the pointer.)
            let left = all.len() - k;
            if x + wide > at.x + width - if left > 1 { 34.0 } else { 0.0 } {
                let more = all[k..].iter().map(|&(up, other, n)| if up {
                    tf("Files of {source} it replaces: {n}", &[("n", &n), ("source", &self.mod_name(other))])
                } else {
                    tf("Its files {source} replaces (loaded later): {n}", &[("n", &n), ("source", &self.mod_name(other))])
                }).collect::<Vec<_>>().join("\n");
                let rect = Rect::from_min_size(pos2(x, at.y), vec2(30.0, CHIP));
                painter.rect_filled(rect, CornerRadius::same(3), Color32::from_black_alpha(90));
                painter.text(rect.center(), Align2::CENTER_CENTER, format!("+{left}"), strong(11.0), STEEL);
                ui.interact(rect, Id::new(("load_order_more", id)), Sense::hover()).hover_tip(more);
                break;
            }
            let rect = Rect::from_min_size(pos2(x, at.y), vec2(wide, CHIP));
            painter.rect_filled(rect, CornerRadius::same(3), Color32::from_black_alpha(110));
            painter.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, colour.gamma_multiply(0.45)), egui::StrokeKind::Inside);
            // (Up: it loads after that mod, and its files win; down: that one's win over its own.)
            let tip = pos2(rect.left() + 12.0, rect.center().y);
            let arrow = if up {
                vec![pos2(tip.x, tip.y - 4.0), pos2(tip.x + 4.0, tip.y + 3.0), pos2(tip.x - 4.0, tip.y + 3.0)]
            } else {
                vec![pos2(tip.x, tip.y + 4.0), pos2(tip.x - 4.0, tip.y - 3.0), pos2(tip.x + 4.0, tip.y - 3.0)]
            };
            painter.add(egui::Shape::convex_polygon(arrow, colour, Stroke::NONE));
            let name_at = pos2(rect.left() + 21.0, rect.center().y - words.size().y * 0.5);
            painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_min_size(name_at, vec2(150.0, CHIP)))).galley(name_at, words.clone(), TEXT);
            painter.galley(pos2(rect.right() - 8.0 - count.size().x, rect.center().y - count.size().y * 0.5), count, colour);
            let tip = if up {
                tf("Files of {source} it replaces: {n}", &[("n", &n), ("source", &name)])
            } else {
                tf("Its files {source} replaces (loaded later): {n}", &[("n", &n), ("source", &name)])
            };
            ui.interact(rect, Id::new(("load_order_shared", id, other.as_str())), Sense::hover()).hover_tip(tip);
            x += wide + 6.0;
        }
    }

    /// What an installed mod is, under its name in the order: where it is installed and its
    /// version; a mod of computer players alone said to be one (the order says little else of it,
    /// as it changes nothing another mod does).
    fn order_detail(&self, entry: &modlist::ModEntry) -> String {
        let mut parts = vec![super::mods::folder_label(self.mods.folder_label(entry)).to_string()];
        if !entry.info.manifest.version.is_empty() { parts.push(entry.info.manifest.version.clone()); }
        if entry.computer_players_only {
            parts.insert(0, ta_ui::i18n::upper(t(crate::mod_library::computer_players_word(entry.info.manifest.computer_players.len()))));
        }
        parts.join(" · ")
    }

    /// The mods installed but off, under the order, by name (those hidden from the library left
    /// out, as there): a heading, then a row each to turn it on from here. Nothing where none is.
    fn off_rows(&mut self, ui: &mut Ui, enabled: &[String], actions: &mut Vec<Action>) {
        let mut off: Vec<(String, String)> = self.mods.mods.iter().map(|entry| entry.id().to_string())
            .filter(|id| !enabled.iter().any(|on| on == id) && !self.config.mods.is_hidden(id))
            .map(|id| (self.mod_name(&id), id))
            .collect();
        if off.is_empty() { return; }
        off.sort_by(|a, b| ta_ui::i18n::sort_key(&a.0).cmp(&ta_ui::i18n::sort_key(&b.0)).then_with(|| a.1.cmp(&b.1)));
        ui.add_space(space::L);
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        if ui.is_rect_visible(head) {
            let width = (head.width() - 24.0).max(1.0);
            let line = |text: RichText| egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), width, egui::TextStyle::Body);
            let title = line(RichText::new(tf("OFF · {n}", &[("n", &off.len())])).font(strong(12.0)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(1.5)));
            let under = line(RichText::new(t("Installed, not loaded: turn one on to add it to the order.")).font(body(12.0)).color(STEEL_DIM));
            let painter = ui.painter();
            painter.add(ta_ui::metal::seam(head.x_range().shrink(4.0), head.top()));
            painter.galley(pos2(head.left() + 12.0, head.top() + 6.0), title, STEEL);
            painter.galley(pos2(head.left() + 12.0, head.top() + 22.0), under, STEEL_DIM);
        }
        for (name, id) in off {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BASE_ROW), Sense::hover());
            if let Some(action) = self.off_row(ui, rect, &id, &name) { actions.push(action); }
        }
    }

    /// A mod installed but off, in the tray under the order: its picture, dimmed, its name and
    /// what it is, its switch at the right to turn it on (back where it was in the order, else at
    /// its end), its menu on a right-click.
    fn off_row(&mut self, ui: &mut Ui, rect: Rect, id: &str, name: &str) -> Option<Action> {
        let row = ui.interact(rect, Id::new(("load_order_off", id)), Sense::click());
        row.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, name));
        widgets::reveal_focus(ui, &row);
        if let Some((at, keys)) = crate::library::menu::asked(ui, &row) {
            crate::library::menu::open(ui.ctx(), super::mods::mod_menu_id(), id, at, keys.then_some(row.id));
        }
        if ui.is_rect_visible(rect) {
            ta_ui::panel::row_state(ui.painter(), rect, false, row.hovered());
            ui.painter().add(ta_ui::metal::seam(rect.x_range().shrink(4.0), rect.bottom() - 1.0));
            let thumb = Rect::from_min_size(pos2(rect.left() + THUMB_AT + (THUMB.x - OFF_THUMB.x) * 0.5, rect.center().y - OFF_THUMB.y * 0.5), OFF_THUMB);
            self.mod_thumbnail(ui, thumb, id);
            ui.painter().rect_filled(thumb, CornerRadius::same(2), Color32::from_black_alpha(110));
            widgets::focus_ring(ui, &row, rect.shrink(3.0));
        }
        // The switch, at the right; the words in what is left.
        let spot = Rect::from_center_size(pos2(rect.right() - 8.0 - 24.0, rect.center().y), vec2(48.0, 22.0));
        let why = self.switch_blocked(id);
        let mut on = false;
        let response = ui.put(spot, |ui: &mut Ui| ui.add_enabled_ui(why.is_none(), |ui| widgets::toggle_named(ui, &mut on, name)).inner);
        let response = match why { Some(why) => response.disabled_tip(why), None => response.hover_tip(t("Turn the mod on or off for the next game")) };
        let words = Rect::from_min_max(pos2(rect.left() + WORDS_AT, rect.top()), pos2((spot.left() - 12.0).max(rect.left() + WORDS_AT + 60.0), rect.bottom()));
        if ui.is_rect_visible(words) {
            let detail = self.mods.get(id).map(|entry| self.order_detail(entry)).unwrap_or_default();
            let line = |text: &str, font: egui::FontId, colour| egui::WidgetText::from(RichText::new(text).font(font).color(colour))
                .into_galley(ui, Some(egui::TextWrapMode::Truncate), words.width().max(1.0), egui::TextStyle::Body);
            let title = line(name, strong(14.0), STEEL);
            let under = line(&detail, body(12.0), STEEL_DIM);
            let top = words.center().y - (title.size().y + under.size().y + 1.0) * 0.5;
            let below = top + title.size().y + 1.0;
            ui.painter().galley(pos2(words.left(), top), title, STEEL);
            ui.painter().galley(pos2(words.left(), below), under, STEEL_DIM);
        }
        (response.changed() && on).then(|| Action::EnableMod(id.to_string()))
    }

    /// A row being dragged: a brass line where it would land, and the move when it is let go.
    fn drag_rows(&mut self, ui: &mut Ui, rows: &[Rect], moves: &mut Option<(usize, usize)>) {
        let Some((id, _)) = self.mod_library.dragging.clone() else { return };
        // (Where the mod is now: the order may have changed under the drag. Gone, the drag is.)
        let Some(from) = self.config.mods.enabled.iter().position(|e| *e == id) else {
            self.mod_library.dragging = None;
            return;
        };
        let Some(pointer) = ui.ctx().pointer_latest_pos() else { return };
        // (The slot: how many rows lie above the pointer.)
        let slot = rows.iter().filter(|row| row.center().y < pointer.y).count();
        let y = if slot == 0 { rows.first().map_or(pointer.y, Rect::top) } else { rows[slot - 1].bottom() };
        if let Some(first) = rows.first() {
            ui.painter().hline(first.x_range().shrink(4.0), y, Stroke::new(3.0, AMBER_BRIGHT));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if ui.input(|input| !input.pointer.any_down()) {
            let to = if slot > from { slot - 1 } else { slot };
            if to != from { *moves = Some((from, to)); }
            self.mod_library.dragging = None;
        }
        ui.ctx().request_repaint();
    }

    /// The order the game will use, or what is wrong with it and how to put it right.
    fn load_order_status(&mut self, ui: &mut Ui, enabled: &[String]) {
        match self.mods.resolution.clone() {
            Resolution::Ok(order) => {
                let mut chain = vec![t("Base game").to_owned()];
                chain.extend(order.iter().map(|id| self.mods.get(id).map_or(id.clone(), |m| crate::supcom::mod_name(&m.info.manifest).to_string())));
                marked_lines(ui, Mark::Ok, Some(n("EFFECTIVE ORDER")), RichText::new(chain.join("  →  ")).color(TEXT));
            }
            Resolution::Err(message) => {
                marked_lines(ui, Mark::Error, None, RichText::new(sentence(&message)).color(RED));
                let mut fixes: Vec<String> = Vec::new();
                for id in enabled {
                    for dependency in self.mods.disabled_dependencies(id, enabled) {
                        if !fixes.contains(&dependency) { fixes.push(dependency); }
                    }
                }
                // (A dependency that is not installed: GET, where the catalogue downloads it; SHOW,
                // where its card says how to get it (its website, a file you have); else INSTALL
                // FROM FILE…, for one the catalogue does not know.)
                let mut downloads: Vec<&'static crate::catalogue::Entry> = Vec::new();
                let mut shown: Vec<&'static crate::catalogue::Entry> = Vec::new();
                let mut unknown = false;
                for id in enabled {
                    let Some(module) = self.mods.get(id) else { continue };
                    for dependency in module.info.manifest.depends.iter().filter(|dependency| self.mods.get(dependency).is_none()) {
                        match crate::catalogue::get(dependency) {
                            Some(entry) if entry.file.is_some_and(|file| file.can_download()) => {
                                if !downloads.iter().any(|d| d.id == entry.id) { downloads.push(entry); }
                            }
                            Some(entry) => if !shown.iter().any(|d| d.id == entry.id) { shown.push(entry); },
                            None => unknown = true,
                        }
                    }
                }
                // (What to turn off: the mod that needs another, or a newer TA Reborn; either of two
                // that cannot be on together.)
                let off: Vec<String> = match &self.mods.blocker {
                    Some(Blocker::Dependency { module, .. }) | Some(Blocker::Newer { module }) => vec![module.clone()],
                    Some(Blocker::Conflict { module, other }) => vec![module.clone(), other.clone()],
                    Some(Blocker::Other) | None => Vec::new(),
                };
                ui.horizontal_wrapped(|ui| {
                    for dependency in fixes {
                        let name = self.mods.get(&dependency).map_or(dependency.clone(), |m| crate::supcom::mod_name(&m.info.manifest).to_string());
                        if ui.add(widgets::ActionButton::primary(&tf("ENABLE {name}", &[("name", &ta_ui::i18n::upper(&name))])).height(28.0)).clicked() {
                            self.push(Action::EnableMod(dependency));
                        }
                    }
                    for entry in downloads {
                        let installing = self.installer.stages.get(entry.id).is_some_and(crate::getmods::Stage::active);
                        let wait = self.downloads_wait();
                        let button = ui.add_enabled(wait.is_none() && !installing, widgets::ActionButton::primary(&tf("GET {name}", &[("name", &ta_ui::i18n::upper(entry.name))])).height(28.0));
                        let button = match wait { Some(why) => button.disabled_tip(why), None => button.hover_tip(t("Download and install it, then turn it on")) };
                        if button.clicked() {
                            self.push(Action::GetMod(entry.id));
                        }
                    }
                    for entry in shown {
                        if ui.add(widgets::ActionButton::primary(&tf("SHOW {name}", &[("name", &ta_ui::i18n::upper(entry.name))])).height(28.0))
                            .hover_tip(t("Its card in the library says how to get it: its website, or a file you have")).clicked() {
                            self.push(Action::ShowMod(entry.id.to_string()));
                        }
                    }
                    if unknown && ui.add(widgets::ActionButton::secondary("INSTALL FROM FILE…").height(28.0)).hover_tip(t("Install a mod you have downloaded (or drop it on this window)")).clicked() {
                        self.push(Action::BrowsePackage);
                    }
                    for id in off.into_iter().filter(|id| enabled.contains(id)) {
                        let name = self.mods.get(&id).map_or(id.clone(), |m| crate::supcom::mod_name(&m.info.manifest).to_string());
                        if ui.add(widgets::ActionButton::secondary(&tf("TURN OFF {name}", &[("name", &ta_ui::i18n::upper(&name))])).height(28.0)).clicked() {
                            self.push(Action::DisableMod(id));
                        }
                    }
                });
            }
        }
    }
}

/// A chip's height, on a row's third line.
const CHIP: f32 = 18.0;

/// The game itself, at the head of the order: what every mod goes over.
fn base_row(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BASE_ROW), Sense::hover());
    if !ui.is_rect_visible(rect) { return; }
    let painter = ui.painter();
    painter.rect_filled(rect.shrink2(vec2(2.0, 3.0)), CornerRadius::same(3), Color32::from_black_alpha(70));
    painter.add(ta_ui::metal::seam(rect.x_range().shrink(4.0), rect.bottom() - 1.0));
    // (Where a mod's number and picture are: a plate of the game's, held in place.)
    let plate = Rect::from_min_size(pos2(rect.left() + THUMB_AT, rect.center().y - 15.0), vec2(THUMB.x, 30.0));
    painter.add(ta_ui::metal::well(plate, INSET));
    painter.text(plate.center(), Align2::CENTER_CENTER, t("BASE"), strong(11.0), STEEL);
    let words = Rect::from_min_max(pos2(rect.left() + WORDS_AT, rect.top()), pos2(rect.right() - 12.0, rect.bottom()));
    let line = |text: &str, font: egui::FontId, colour| egui::WidgetText::from(RichText::new(text).font(font).color(colour))
        .into_galley(ui, Some(egui::TextWrapMode::Truncate), words.width().max(1.0), egui::TextStyle::Body);
    let title = line(t("Base game"), strong(14.0), TEXT);
    let under = line(t("Total Annihilation and TA Reborn's own files, loaded first: every mod goes over them."), body(12.0), STEEL);
    let top = words.center().y - (title.size().y + under.size().y + 1.0) * 0.5;
    let below = top + title.size().y + 1.0;
    painter.galley(pos2(words.left(), top), title, TEXT);
    painter.galley(pos2(words.left(), below), under, STEEL);
}

/// The rows of the mods the pointed mod (the row `index`) shares files with, joined to its own
/// down the rows' left edge: green to those whose files it replaces, amber to those replacing
/// its own; their rows lit a little.
fn join_shared(ui: &Ui, rows: &[Rect], order: &[String], index: usize, over: &[(String, usize)], under: &[(String, usize)]) {
    let Some(&from) = rows.get(index) else { return };
    let painter = ui.painter();
    let x = from.left() + 4.0;
    for (others, colour) in [(over, GREEN), (under, AMBER)] {
        for (other, _) in others {
            let Some(&to) = order.iter().position(|id| id == other).and_then(|at| rows.get(at)) else { continue };
            painter.rect_filled(to.shrink(1.0), CornerRadius::same(2), colour.gamma_multiply(0.07));
            painter.rect_filled(Rect::from_min_size(pos2(to.left() + 1.0, to.top() + 4.0), vec2(3.0, to.height() - 8.0)), CornerRadius::same(1), colour);
            painter.line_segment([pos2(x, from.center().y), pos2(x, to.center().y)], Stroke::new(1.5, colour.gamma_multiply(0.8)));
            for y in [from.center().y, to.center().y] {
                painter.circle_filled(pos2(x, y), 2.5, colour);
            }
        }
    }
}

/// A mark, a caption after it (if any: marked with `n`, translated here) and words wrapped
/// beside them: the words' second line under their first, not under the mark; the mark and the
/// caption level with the first line.
pub(super) fn marked_lines(ui: &mut Ui, mark: Mark, caption: Option<&str>, words: RichText) {
    ui.horizontal_top(|ui| {
        let line = ui.text_style_height(&egui::TextStyle::Body).max(18.0);
        ui.allocate_ui_with_layout(vec2(0.0, line), Layout::left_to_right(Align::Center), |ui| {
            widgets::status_mark(ui, mark);
            if let Some(caption) = caption { ui.label(widgets::caption(caption)); }
        });
        ui.add(egui::Label::new(words).wrap());
    });
}
