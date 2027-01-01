//! The skin editor: the skin being made on two units turning, on a great screen of their own, and joined to it
//! the one that holds the controls that make it, part after part under a strip with its name. Its paint (a
//! livery): a pattern chosen from tiles drawn in its own colours, the colours from swatches (a picker, hex,
//! palettes), the pattern's size and edges, its finish and its wear. Its texture slots: a picture of one's own on
//! the units' armour, for every unit or one.

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Id, Layout, Rangef, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, pos2, vec2};
use ta_ui::metal;
use ta_skins::{Colour, Livery, Pattern};
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::tooltip::TooltipExt as _;

use crate::app::{Action, LauncherApp};
use crate::library::screen::{self, Screen, by};
use crate::library::{self, head};
use crate::skin_editor::{EVERY, PLAIN};
use crate::skins::Ask;
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// From this width the units have a screen of their own beside the controls'.
const SPLIT: f32 = 760.0;
/// From how wide the controls stand in two columns.
const TWO_COLUMNS: f32 = 1200.0;
/// How tall the bay under the units is, with which ones they are.
fn units_tall(weight: f32) -> f32 { by(weight, 44.0, 54.0).round() }
/// A pattern tile, in points.
const TILE: egui::Vec2 = vec2(88.0, 56.0);

/// Colour sets to start a livery from: a name, and its colours.
const PALETTES: [(&str, &[u32]); 20] = [
    (n("Olive drab"), &[0x6b705c, 0x4a5236, 0x2d3021]),
    (n("Desert"), &[0xc4a676, 0x9b7445, 0x5e4630]),
    (n("Arctic"), &[0xe4e7e6, 0xa6adb0, 0x5b646a]),
    (n("Jungle"), &[0x3f5a2b, 0x6b4f2a, 0x1f2a17]),
    (n("Navy"), &[0x8e99a0, 0x5f6c75, 0x333e48]),
    (n("Urban"), &[0xb7b9b8, 0x7f8386, 0x3e4144]),
    (n("Night"), &[0x1b1f27, 0x232a36, 0x12151a]),
    (n("Tiger"), &[0xc86a1e, 0x1c1712]),
    (n("Crimson"), &[0x8e1b1b, 0x2a2a2a, 0xc9a44c]),
    (n("Royal"), &[0x1f3a7a, 0xe8e2d0, 0xc9a44c]),
    (n("Sand and sky"), &[0xd8c8a0, 0x6a8db3, 0x3c4f62]),
    (n("Arm blue"), &[0x3f5f8f, 0xa9b8c8, 0x1e2a3a]),
    (n("Core red"), &[0x7a2a22, 0x3a3a3a, 0xb0a090]),
    (n("United Kingdom"), &[0x0d2a6b, 0xe9e9e4, 0xc8102e]),
    (n("United States"), &[0x2e3a6e, 0xe9e9e4, 0xb22234]),
    (n("Australia"), &[0x00733a, 0xffcd00]),
    (n("New Zealand"), &[0x161616, 0x55595d, 0xc3c7cb]),
    (n("Italy"), &[0x009246, 0xeeeeea, 0xce2b37]),
    (n("France"), &[0x0055a4, 0xeeeeea, 0xef4135]),
    (n("Germany"), &[0x1b1b1b, 0xdd0000, 0xffce00]),
];

/// The colour + COLOUR adds to a livery of `colours`: the next of the palette they are from, else
/// olive drab's.
fn next_colour(colours: &[Colour]) -> Colour {
    let from = |palette: &&[u32]| palette.len() > colours.len() && palette.iter().zip(colours).all(|(&rgb, colour)| Colour::rgb(rgb) == *colour);
    let palette = PALETTES.iter().map(|(_, palette)| *palette).find(|palette| from(palette)).unwrap_or(PALETTES[0].1);
    Colour::rgb(palette.get(colours.len()).copied().unwrap_or(0x808080))
}

/// Which colour of the livery a swatch edits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Swatch { Colour(usize), Trim }

impl LauncherApp {
    pub(crate) fn skin_editor_page(&mut self, ui: &mut Ui) {
        self.skin_editor_keys(ui);
        self.skin_editor_bar(ui);
        widgets::passing(ui, |ui| {
            if let Some(status) = self.skins.status() { widgets::busy_line(ui, t(status)); }
            self.skin_editor_feedback(ui);
        });
        let ctx = ui.ctx().clone();
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height().max(120.0)));
        ui.allocate_rect(room, Sense::hover());
        let (idle, offset) = (!self.skins.busy(), self.capture_scroll);
        if room.width() < SPLIT {
            // (All of it on one screen, the units over what makes them.)
            let all = screen::of(&ctx, room);
            let tall = (all.view().height() * 0.5).clamp(200.0, 360.0).round();
            all.holds(ui, Id::new("skin_editor_page"), false, offset, |ui| {
                let (stand, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
                self.skin_editor_preview(ui, stand);
                let (units, _) = ui.allocate_exact_size(vec2(ui.available_width(), units_tall(all.weight)), Sense::hover());
                self.skin_editor_units(ui, &all, units);
                ui.add_enabled_ui(idle, |ui| self.skin_editor_controls(ui, &all));
            });
            all.steel(ui, |_| {});
            return;
        }
        let weight = screen::weight(&ctx);
        let across = room.min.x + (room.width() * 0.4).clamp(300.0, 620.0).round();
        let (stand, makes) = (screen::of(&ctx, room.with_max_x(across)), screen::of(&ctx, room.with_min_x(across + screen::apart(weight))));
        let heights = [0.22, 0.78].map(|share| (stand.path.min.y + stand.path.height() * share).round());
        screen::links(ui, &heights, (stand.path.max.x, makes.path.min.x), Some(makes.path.max.x));
        stand.glass(ui);
        let foot = stand.path.max.y - units_tall(weight);
        self.skin_editor_preview(ui, stand.path.with_max_y(foot));
        self.skin_editor_units(ui, &stand, stand.path.with_min_y(foot));
        stand.steel(ui, |works| works.divider_across(foot, stand.path.min.x, stand.path.max.x));
        makes.holds(ui, Id::new("skin_editor_controls"), false, offset, |ui| {
            ui.add_enabled_ui(idle, |ui| self.skin_editor_controls(ui, &makes));
        });
        makes.steel(ui, |_| {});
    }

    /// Ctrl+Z undoes, Ctrl+Y (or Ctrl+Shift+Z) redoes: not in a text field, which has an undo of its
    /// own for what is typed in it. Ctrl+S saves, wherever the keys are.
    fn skin_editor_keys(&mut self, ui: &Ui) {
        if !self.search_shortcuts_allowed(ui) || self.skins.busy() { return; }
        let typing = ui.ctx().text_edit_focused();
        // (Ctrl+Shift+Z before Ctrl+Z: egui takes a key with Shift for the same key without.)
        let (redo, undo, save) = ui.input_mut(|input| (
            !typing && (input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || input.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)),
            !typing && input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
        ));
        let Some(editor) = self.skins.editor.as_mut() else { return };
        if undo { editor.undo(); }
        if redo { editor.redo(); }
        if save && editor.dirty() && !self.skins.busy() { self.push(Action::SaveSkin); }
    }

    /// Back to the library; the skin's name and whether it is saved; undo, redo, revert, save.
    fn skin_editor_bar(&mut self, ui: &mut Ui) {
        let Some(editor) = self.skins.editor.as_ref() else { return };
        let (dirty, can_undo, can_redo, saved_once, name) = (editor.dirty(), editor.can_undo(), editor.can_redo(), editor.id.is_some(), editor.manifest.name.clone());
        let idle = !self.skins.busy();
        let mut back = false;
        let status = if !dirty { t("Saved") } else if saved_once { t("Unsaved changes") } else { t("Not saved yet") };
        // (The buttons beside the title where they fit, in a row of their own where not: each as wide as its
        // words in the player's language, the way back too.)
        // (And by the longest of what the state may say: the first change to a skin moves nothing.)
        const APART: f32 = 10.0;
        let said = |words: &str| widgets::galley(ui, RichText::new(words).font(strong(12.0))).size().x;
        let buttons: f32 = ["UNDO", "REDO", "REVERT", "SAVE AS…", "SAVE"].iter().map(|label| APART + ActionButton::secondary(label).height(30.0).width_in(ui)).sum();
        let state = APART + [18.0 + APART + said(t("Saved")), said(t("Unsaved changes")), said(t("Not saved yet"))].into_iter().fold(0.0, f32::max);
        // (In capitals, as every page's name.)
        let (shown, size) = (upper_name(&name), by(screen::weight(ui.ctx()), 22.0, 32.0));
        let title = ta_ui::panel::back_button_width(ui, "ALL SKINS") + APART + widgets::galley(ui, RichText::new(&shown).font(display(size))).size().x + state;
        let one_row = title + 2.0 * APART + buttons <= ui.available_width();
        let mut save_as = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(APART, 8.0);
            back = ui.add_enabled_ui(idle, |ui| ta_ui::panel::back_button(ui, "ALL SKINS")).inner.clicked();
            // (A long name in the room the rest leaves it, smaller, then cut short: a row wider than
            // the page widens all that comes under it, off the window's right-hand edge.)
            let room = (ui.available_width() - state - 4.0).max(60.0);
            let words = widgets::fitted_galley(ui, |size| RichText::new(&shown).font(display(size)), size, room, 0.6);
            let cut = words.elided;
            let label = metal::embossed_galley(ui, words, TEXT_BRIGHT);
            if cut { label.hover_tip(&name); }
            if !dirty { widgets::status_mark(ui, widgets::Mark::Ok); }
            ui.label(RichText::new(status).color(if dirty { WARN } else { GREEN }).font(strong(12.0)));
            if one_row {
                // (By a name of its own: the tick before the state comes and goes, and UNDO keeps the keys.)
                let row = egui::UiBuilder::new().id(egui::Id::new("skin_editor_buttons")).layout(Layout::right_to_left(Align::Center));
                ui.scope_builder(row, |ui| save_as = self.skin_editor_buttons(ui, idle, dirty, saved_once, can_undo, can_redo, true));
            }
        });
        if !one_row {
            ui.horizontal_wrapped(|ui| save_as = self.skin_editor_buttons(ui, idle, dirty, saved_once, can_undo, can_redo, false));
        }
        // (A skin never saved is named as it is, not as a copy of itself.)
        if save_as { self.skins.ask = Some(Ask::SaveAs(if saved_once { crate::skin_editor::copy_name(&name) } else { name.clone() })); }
        let escape = idle && self.search_shortcuts_allowed(ui) && ui.memory(|memory| memory.focused().is_none())
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if back || escape { self.leave_skin_editor(); }
        ui.add_space(space::S);
    }

    /// Undo, redo, revert, save as and save (`reversed`: laid right to left). True when SAVE AS…
    /// was chosen.
    #[allow(clippy::too_many_arguments)]
    fn skin_editor_buttons(&mut self, ui: &mut Ui, idle: bool, dirty: bool, saved_once: bool, can_undo: bool, can_redo: bool, reversed: bool) -> bool {
        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
        let now = ui.input(|input| input.time);
        let ctx = ui.ctx().clone();
        let key = |letter: &str| crate::app::keys(&ctx, egui::Modifiers::COMMAND, letter);
        let mut save_as = false;
        let mut order = [0, 1, 2, 3, 4];
        if reversed { order.reverse(); }
        for button in order {
            match button {
                0 => if ui.add_enabled(idle && can_undo, ActionButton::secondary("UNDO").height(30.0)).hover_tip(tf("Undo ({key})", &[("key", &key("Z"))])).clicked()
                    && let Some(editor) = self.skins.editor.as_mut() { editor.undo(); },
                1 => if ui.add_enabled(idle && can_redo, ActionButton::secondary("REDO").height(30.0)).hover_tip(tf("Redo ({key})", &[("key", &key("Y"))])).clicked()
                    && let Some(editor) = self.skins.editor.as_mut() { editor.redo(); },
                2 => if ui.add_enabled(idle && saved_once && dirty, ActionButton::secondary("REVERT").height(30.0)).hover_tip(t("Back to the skin as last saved")).clicked()
                    && let Some(editor) = self.skins.editor.as_mut() { editor.revert(now); },
                3 => save_as = ui.add_enabled(idle, ActionButton::secondary("SAVE AS…").height(30.0)).hover_tip(t("Save a copy under another name")).clicked(),
                _ => if ui.add_enabled(idle && dirty, ActionButton::primary("SAVE").height(30.0)).hover_tip(tf("Save this skin ({key})", &[("key", &key("S"))])).clicked() { self.push(Action::SaveSkin); },
            }
        }
        save_as
    }

    /// Leaves the editor, asking first when leaving would lose changes (as closing the launcher
    /// does: a copy left as it was opened loses nothing).
    pub(crate) fn leave_skin_editor(&mut self) {
        match self.skins.editor.as_ref() {
            Some(editor) if editor.changed() => self.skins.ask = Some(Ask::Leave),
            Some(editor) => {
                if let Some(id) = editor.id.clone() { self.skins.browser.inspecting = id.clone(); self.skins.browser.reveal = Some(id); }
                self.skins.editor = None;
            }
            None => {}
        }
    }

    /// What a save or a picture came to: a skin saved offered to either army.
    fn skin_editor_feedback(&mut self, ui: &mut Ui) {
        let Some(feedback) = &self.skins.feedback else { return };
        let (message, error, skin) = (feedback.message.clone(), feedback.error, feedback.skin.clone());
        ui.horizontal_top(|ui| {
            let link = widgets::galley(ui, RichText::new(t("DISMISS")).font(strong(11.5))).size().x + 16.0;
            ui.allocate_ui_with_layout(vec2((ui.available_width() - link).max(1.0), 0.0), Layout::top_down(Align::Min), |ui| {
                super::wrapped(ui, &message, if error { RED } else { GREEN });
                if let Some(id) = skin.filter(|_| !error) { self.skin_use_links(ui, &id); }
            });
            if widgets::text_link(ui, "DISMISS").clicked() { self.skins.feedback = None; }
        });
    }

    /// The skin on two units turning, across `rect` of a screen.
    fn skin_editor_preview(&mut self, ui: &mut Ui, rect: Rect) {
        let reference = self.skin_reference();
        let root = self.store.dir().join("skins");
        let revision = self.skins.preview_revision;
        let held = self.capture.is_some();
        let Some(editor) = self.skins.editor.as_mut() else { return };
        let serial = editor.serial;
        let paint = crate::skins::preview::Paint::Editing { pack: editor.preview_pack(), serial, revision: editor.textures, livery: editor.manifest.livery.clone(), name: editor.manifest.name.clone() };
        let units = editor.units.clone();
        // (Nothing stands beside the unit's name here, as SEE IT IN BATTLE does on the library's page.)
        self.skins.browser.preview.aside = 0.0;
        self.skins.browser.preview.show(ui, rect, reference, root, paint, revision, &units, held);
    }

    /// Which units those are, one of either army, in the bay under them.
    fn skin_editor_units(&mut self, ui: &mut Ui, screen: &Screen, bay: Rect) {
        let choices = self.skins.browser.preview.units().to_vec();
        if choices.is_empty() { return; }
        let Some(editor) = self.skins.editor.as_mut() else { return };
        let room = bay.shrink2(vec2(screen.inset(), 0.0));
        let width = ((room.width() - space::S) / 2.0).floor().max(1.0);
        let mut own = ui.new_child(UiBuilder::new().id(Id::new("skin_editor_units")).max_rect(room).layout(Layout::left_to_right(Align::Center)));
        own.spacing_mut().item_spacing.x = space::S;
        for (side, (arm, label)) in [(true, t("ARM")), (false, t("CORE"))].into_iter().enumerate() {
            let mut options: Vec<(usize, String)> = vec![(0, t("Example").to_string())];
            options.extend(choices.iter().filter(|choice| choice.arm == arm).enumerate().map(|(at, choice)| (at + 1, choice.display.clone())));
            let names: Vec<&str> = choices.iter().filter(|choice| choice.arm == arm).map(|choice| choice.name.as_str()).collect();
            let mut chosen = names.iter().position(|name| name.eq_ignore_ascii_case(&editor.units[side])).map_or(0, |at| at + 1);
            if library::choice(&mut own, if arm { "skin_editor_arm" } else { "skin_editor_core" }, width, label, &mut chosen, &options).changed() {
                editor.units[side] = chosen.checked_sub(1).and_then(|at| names.get(at)).map(|name| name.to_string()).unwrap_or_default();
                if editor.scope.is_some() { editor.scope = None; }
                // (The one just chosen is the one to look at.)
                self.skins.browser.preview.bring(side);
            }
        }
    }

    /// The controls: the skin's name, its paint, its finish, its wear, its texture slots; where
    /// they have a very wide screen, in two columns (the paint and its finish beside the texture
    /// slots and the skin's words), so that no slider runs across all of it.
    fn skin_editor_controls(&mut self, ui: &mut Ui, screen: &Screen) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let livery = |app: &Self| app.skins.editor.as_ref().is_some_and(|editor| editor.manifest.livery.is_some());
        if ui.available_width() >= TWO_COLUMNS {
            let (top, middle) = (ui.cursor().min.y, ui.max_rect().center().x);
            ui.columns(2, |columns| {
                let [left, right] = columns else { return };
                self.skin_editor_paint(left, screen);
                if livery(self) { self.skin_editor_finish(left, screen); }
                self.skin_editor_slots(right, screen);
                self.skin_editor_about(right, screen);
            });
            ui.painter().add(metal::seam_down(middle, Rangef::new(top, ui.cursor().min.y)));
            return;
        }
        self.skin_editor_paint(ui, screen);
        if livery(self) { self.skin_editor_finish(ui, screen); }
        self.skin_editor_slots(ui, screen);
        self.skin_editor_about(ui, screen);
    }

    fn skin_editor_about(&mut self, ui: &mut Ui, screen: &Screen) {
        let now = ui.input(|input| input.time);
        let Some(editor) = self.skins.editor.as_mut() else { return };
        part(ui, screen, n("ABOUT"));
        held(ui, screen, |ui| {
            let (mut name, mut author, mut description) = (editor.manifest.name.clone(), editor.manifest.author.clone(), editor.manifest.description.clone());
            let half = ((ui.available_width() - space::M) / 2.0).max(1.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = space::M;
                ui.vertical(|ui| {
                    ui.set_width(half);
                    ui.label(widgets::caption("SKIN NAME"));
                    let field = widgets::field(ui, egui::TextEdit::singleline(&mut name).char_limit(80).desired_width(half).hint_text(t("My unit skin")));
                    ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(t("SKIN NAME")));
                });
                ui.vertical(|ui| {
                    ui.set_width(half);
                    ui.label(widgets::caption("CREATOR"));
                    let field = widgets::field(ui, egui::TextEdit::singleline(&mut author).char_limit(120).desired_width(half).hint_text(t("Your name or alias")));
                    ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(t("CREATOR")));
                });
            });
            ui.label(widgets::caption("DESCRIPTION"));
            let field = widgets::field(ui, egui::TextEdit::multiline(&mut description).char_limit(2000).desired_rows(2).desired_width(ui.available_width()).hint_text(t("What it is, and who it is for")));
            ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(t("DESCRIPTION")));
            // (Names must not be empty: an emptied one stays as it was until something is typed.)
            if name != editor.manifest.name && !name.trim().is_empty() { editor.change("name", now, |manifest| manifest.name = name); }
            if author != editor.manifest.author { editor.change("author", now, |manifest| manifest.author = author); }
            if description != editor.manifest.description { editor.change("description", now, |manifest| manifest.description = description); }
        });
    }

    /// The livery: on or off, its pattern, colours, palettes, size and edges.
    fn skin_editor_paint(&mut self, ui: &mut Ui, screen: &Screen) {
        let now = ui.input(|input| input.time);
        let ctx = ui.ctx().clone();
        let Some(editor) = self.skins.editor.as_mut() else { return };
        // (The switch's words beside it where there is room for them; it says them itself, and its tip does.)
        let rest = part(ui, screen, n("PAINT"));
        let what = t("Paint a livery over the units");
        let size = widgets::toggle_size(ui);
        let spot = Rect::from_min_size(pos2(rest.max.x - size.x, rest.center().y - size.y / 2.0), size).round_ui();
        let words = widgets::galley(ui, RichText::new(what).font(body(13.0)).color(STEEL));
        let words_at = pos2(spot.min.x - space::M - words.size().x, rest.center().y - words.size().y / 2.0);
        if words_at.x >= rest.min.x {
            ui.painter().galley(words_at, words, STEEL);
        }
        let mut on = editor.manifest.livery.is_some();
        if screen::placed(ui, Id::new("skin_editor_painted"), spot, |ui| widgets::toggle_named(ui, &mut on, "Paint a livery over the units")).hover_tip(what).changed() {
            editor.set_livery_on(on, now);
        }
        held(ui, screen, |ui| {
            let Some(livery) = editor.manifest.livery.clone() else {
                super::wrapped(ui, t("The units keep TA Reborn's own paint. Texture slots below still paint over it."), STEEL);
                return;
            };
            // The pattern: a tile for each, in this livery's colours (drawn on a worker: those
            // before stay on show meanwhile).
            ui.label(widgets::caption("PATTERN"));
            let tiles = self.skins.editor_tiles.get(&ctx, &livery, [(TILE.x * 2.0) as usize, (TILE.y * 2.0) as usize]).map(<[TextureHandle]>::to_vec).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (at, pattern) in Pattern::ALL.into_iter().enumerate() {
                    if pattern_tile(ui, tiles.get(at), pattern, livery.pattern == pattern).clicked() {
                        editor.livery("pattern", now, |livery| livery.pattern = pattern);
                    }
                }
                if surprise_tile(ui).clicked() { editor.surprise(crate::maps::random(usize::MAX) as u64, now); }
            });
            // (One colour paints the units flat, whatever the pattern: the tiles show its shapes
            // in shades of it, and this says why the units do not.)
            widgets::passing(ui, |ui| if livery.colours.len() == 1 && livery.pattern != Pattern::Solid {
                ui.add(egui::Label::new(RichText::new(t("Add a second colour to see the pattern on the units.")).color(WARN).size(12.5)).wrap());
            });
            ui.add_space(space::XS);
            // The colours: a swatch each (and one to add), the trim.
            ui.label(widgets::caption("COLOURS"));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let names = [t("Ground"), t("Pattern"), t("Detail")];
                for (at, label) in names.iter().enumerate().take(livery.colours.len()) {
                    let mut colour = livery.colours[at];
                    if colour_swatch(ui, Swatch::Colour(at), label, &mut colour) {
                        editor.livery(if at == 0 { "colour 1" } else if at == 1 { "colour 2" } else { "colour 3" }, now, |livery| livery.colours[at] = colour);
                    }
                }
                // (Each counts for one in the row, there or not: with more colours or fewer what comes after them is
                // the same control, and keeps the keys. Where one of the two goes, they go on to the other.)
                let (count, most) = (livery.colours.len(), ta_skins::MAX_COLOURS);
                ui.skip_ahead_auto_ids(most.saturating_sub(count));
                let there = |ui: &mut Ui, there: bool, button: &dyn Fn(&mut Ui) -> egui::Response| if there { Some(button(ui)) } else { ui.skip_ahead_auto_ids(1); None };
                let add = there(ui, count < most, &|ui| ui.add(ActionButton::secondary("+ COLOUR").height(30.0)).hover_tip(t("Add a colour to the pattern")));
                let remove = there(ui, count > 1, &|ui| {
                    // (Named for what it does: its glyph alone said "Close".)
                    let remove = widgets::icon_button(ui, widgets::Glyph::Close, true);
                    ui.ctx().accesskit_node_builder(remove.id, |node| node.set_label(t("Take the last colour away")));
                    remove.hover_tip(t("Take the last colour away"))
                });
                if let Some(add) = add.as_ref().filter(|add| add.clicked()) {
                    let next = next_colour(&livery.colours);
                    editor.livery("add colour", now, |livery| livery.colours.push(next));
                    if let Some(remove) = remove.as_ref().filter(|_| count + 1 == most && add.has_focus()) { remove.request_focus(); }
                }
                if let Some(remove) = remove.as_ref().filter(|remove| remove.clicked()) {
                    editor.livery("remove colour", now, |livery| { livery.colours.pop(); });
                    if let Some(add) = add.as_ref().filter(|_| count == 2 && remove.has_focus()) { add.request_focus(); }
                }
                ui.add_space(space::M);
                let mut trimmed = livery.trim.is_some();
                if widgets::check_box_named(ui, &mut trimmed, "Trim").hover_tip(t("A band of colour along the convex edges")).changed() {
                    editor.set_trim_on(trimmed, now);
                }
                ui.label(RichText::new(t("Trim")).color(TEXT));
                if let Some(trim) = livery.trim {
                    let mut colour = trim;
                    if colour_swatch(ui, Swatch::Trim, t("Trim"), &mut colour) {
                        editor.livery("trim colour", now, |livery| livery.trim = Some(colour));
                    }
                }
            });
            ui.add_space(space::XS);
            ui.label(widgets::caption("PALETTES"));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (name, colours) in PALETTES {
                    // (Whole, as its chip shows it, however many colours the livery has.)
                    if palette_chip(ui, name, colours).clicked() {
                        let colours: Vec<Colour> = colours.iter().take(ta_skins::MAX_COLOURS).map(|&rgb| Colour::rgb(rgb)).collect();
                        editor.livery("palette", now, |livery| livery.colours = colours);
                    }
                }
            });
            ui.add_space(space::XS);
            let mut value = livery.scale;
            if slider_row(ui, n("PATTERN SIZE"), t("How big the pattern's shapes are"), &mut value, Kind::Scale) {
                editor.livery("scale", now, |livery| livery.scale = value);
            }
            let mut value = livery.sharpness;
            if slider_row(ui, n("SHARPNESS"), t("Soft or crisp edges between the colours"), &mut value, Kind::Share) {
                editor.livery("sharpness", now, |livery| livery.sharpness = value);
            }
            ui.horizontal(|ui| {
                if ui.add(ActionButton::secondary("SHUFFLE").height(28.0)).hover_tip(t("Lay the same pattern out another way")).clicked() {
                    let seed = livery.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345 + (now * 1000.0) as u32) % 100_000;
                    editor.livery("seed", now, |livery| livery.seed = seed);
                }
                ui.label(RichText::new(tf("Layout {n}", &[("n", &livery.seed)])).color(STEEL).size(12.0));
            });
        });
    }

    /// The livery's finish and weathering.
    fn skin_editor_finish(&mut self, ui: &mut Ui, screen: &Screen) {
        let now = ui.input(|input| input.time);
        let Some(editor) = self.skins.editor.as_mut() else { return };
        let Some(livery) = editor.manifest.livery.clone() else { return };
        part(ui, screen, n("FINISH AND WEAR"));
        held(ui, screen, |ui| {
            // (What it is painted on: TA Reborn's units, or TA's own as TA drew them.)
            let mut original = livery.original;
            let tip = t("Paint TA Reborn's units (rebuilt in detail, their paint redrawn) or TA's originals (their shapes and paint as TA drew them)");
            ui.horizontal(|ui| {
                let words = caption_cell(ui, n("UNITS"), tip);
                let response = widgets::segmented_fill(ui, &mut original, &[(false, n("TA REBORN'S")), (true, n("TA'S ORIGINALS"))]).labelled_by(words.id);
                // (Its name where it becomes a list.)
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(t("UNITS")));
                response.hover_tip(tip);
            });
            if original != livery.original {
                editor.livery("original", now, |livery| livery.original = original);
            }
            let rows: [FinishRow; 7] = [
                (n("COVERAGE"), t("How much of the units' own paint it covers: none keeps their colours, worn as below").into(), livery.coverage, |l, v| l.coverage = v, "coverage"),
                (n("DETAIL"), t("How much of the paint's own panel lines and markings shows through").into(), livery.detail, |l, v| l.detail = v, "detail"),
                (n("GLOSS"), t("Matte or glossy").into(), livery.gloss, |l, v| l.gloss = v, "gloss"),
                (n("METAL"), t("Paint or bare metal").into(), livery.metal, |l, v| l.metal = v, "metal"),
                (n("WEAR"), t("Factory fresh or battle-worn: half is TA Reborn's own, more chips the paint to the steel").into(), livery.wear, |l, v| l.wear = v, "wear"),
                (n("GRIME"), t("Dirt in the creases, underneath and in streaks").into(), livery.grime, |l, v| l.grime = v, "grime"),
                (n("FADE"), t("Paint bleached by the sun: its colours washed out, its finish chalky").into(), livery.fade, |l, v| l.fade = v, "fade"),
            ];
            for (label, tip, value, set, control) in rows {
                let mut value = value;
                if slider_row(ui, label, &tip, &mut value, Kind::Share) {
                    editor.livery(control, now, |livery| set(livery, value));
                }
            }
        });
    }

    /// Pictures of one's own on the units' armour: every armour surface, plain-coloured armour,
    /// and each texture of the units shown, for every unit or for one.
    fn skin_editor_slots(&mut self, ui: &mut Ui, screen: &Screen) {
        let now = ui.input(|input| input.time);
        let ctx = ui.ctx().clone();
        let idle = !self.skins.busy();
        let slots = self.skins.browser.preview.slots();
        let units: Vec<(String, String)> = slots.iter().map(|slot| (slot.unit.clone(), slot.display.clone())).collect();
        let Some(editor) = self.skins.editor.as_mut() else { return };
        let mut assign = None;
        part(ui, screen, n("TEXTURE SLOTS"));
        held(ui, screen, |ui| {
            super::wrapped(ui, t("Put a picture of your own on the units' armour. It paints over the livery; team colours, lights and tracks keep theirs."), STEEL);
            // For every unit, or for one of those shown.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(widgets::caption("FOR"));
                if ui.selectable_label(editor.scope.is_none(), t("Every unit")).clicked() { editor.scope = None; }
                for (unit, display) in &units {
                    let chosen = editor.scope.as_deref().is_some_and(|scope| scope.eq_ignore_ascii_case(unit));
                    if ui.selectable_label(chosen, display).clicked() { editor.scope = Some(unit.clone()); }
                }
            });
            let scope = editor.scope.clone();
            let painted = editor.manifest.livery.is_some();
            let mut rows: Vec<(String, String, Option<TextureHandle>)> = vec![
                (EVERY.to_string(), t("Every armour surface").to_string(), None),
                (PLAIN.to_string(), t("Plain-coloured armour").to_string(), None),
            ];
            for slot in slots.iter().filter(|slot| scope.as_deref().is_none_or(|unit| slot.unit.eq_ignore_ascii_case(unit))) {
                for (texture, picture) in &slot.textures {
                    if !rows.iter().any(|(name, _, _)| name.eq_ignore_ascii_case(texture)) { rows.push((texture.clone(), texture.clone(), Some(picture.clone()))); }
                }
            }
            if slots.is_empty() {
                super::wrapped(ui, t("The units' own textures are listed once the preview has loaded them."), STEEL);
            }
            let serial = editor.serial;
            self.skins.slot_pictures.retain(|(opened, _), _| *opened == serial);
            for (texture, label, original) in rows {
                let mapped = editor.mapping(scope.as_deref(), &texture).map(str::to_string);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    let shown = mapped.as_ref().and_then(|path| slot_picture(&ctx, &mut self.skins.slot_pictures, editor.image(path), serial, path)).or(original);
                    match shown {
                        Some(texture) => { ui.painter().image(texture.id(), rect.shrink(2.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
                        None => { ui.painter().rect_filled(rect.shrink(2.0), 0.0, Color32::from_gray(36)); }
                    }
                    ui.painter().rect_stroke(rect.shrink(2.0), 0.0, Stroke::new(1.0, Color32::from_black_alpha(140)), StrokeKind::Inside);
                    let words = ui.available_width() - 210.0;
                    ui.allocate_ui_with_layout(vec2(words.max(80.0), 28.0), Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(&label).color(TEXT)).truncate());
                        let unpainted = if painted { t("Livery") } else { t("Its own paint") };
                        let state = mapped.as_deref().map_or_else(|| unpainted.to_string(), |path| path.rsplit('/').next().unwrap_or(path).to_string());
                        ui.add(egui::Label::new(RichText::new(state).size(11.5).color(if mapped.is_some() { CREAM } else { STEEL })).truncate());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // (Each button named with its slot: a few dozen alike said nothing of which.)
                        if mapped.is_some() {
                            let clear = ui.add(ActionButton::secondary("CLEAR").height(26.0));
                            ui.ctx().accesskit_node_builder(clear.id, |node| node.set_label(tf("CLEAR ({slot})", &[("slot", &label)])));
                            if clear.hover_tip(t("Take the picture away")).clicked() {
                                editor.clear(scope.as_deref(), &texture, now);
                            }
                        }
                        let choose = ui.add_enabled(idle, ActionButton::secondary("ASSIGN IMAGE…").height(26.0));
                        ui.ctx().accesskit_node_builder(choose.id, |node| node.set_label(tf("ASSIGN IMAGE… ({slot})", &[("slot", &label)])));
                        if choose.hover_tip(t("A PNG or JPEG of your own: it is made square and opaque to fit")).clicked() {
                            assign = Some((scope.clone(), texture.clone()));
                        }
                    });
                });
            }
        });
        if let Some((scope, texture)) = assign { self.push(Action::AssignSkinImage { scope, texture }); }
    }
}

/// A part of the controls begins: its name, on a strip across the `screen`'s glass. Where there is room on it still.
fn part(ui: &mut Ui, screen: &Screen, title: &'static str) -> Rect {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), library::HEADING), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t(title)));
    let end = library::strip(ui, screen, rect, title);
    for y in [rect.min.y, rect.max.y - 1.0] { ui.painter().add(metal::seam(rect.x_range(), y)); }
    Rect::from_min_max(pos2(end + space::L, rect.min.y), pos2(rect.max.x - screen.inset(), rect.max.y))
}

/// What a part holds, set in from the `screen`'s sides.
fn held(ui: &mut Ui, screen: &Screen, add: impl FnOnce(&mut Ui)) {
    let side = screen.inset() as i8;
    egui::Frame::NONE.inner_margin(egui::Margin { left: side, right: side, top: 12, bottom: 18 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        add(ui);
    });
}

/// A row's caption, in a cell as wide as every other row's: what stands after it begins under theirs.
fn caption_cell(ui: &mut Ui, label: &'static str, tip: &str) -> egui::Response {
    let across = 150.0f32.min(ui.available_width() * 0.36).round();
    let (cell, _) = ui.allocate_exact_size(vec2(across, widgets::CONTROL_HEIGHT), Sense::hover());
    let mut own = ui.new_child(UiBuilder::new().max_rect(cell).layout(Layout::left_to_right(Align::Center)));
    own.add(egui::Label::new(widgets::caption(label)).truncate()).hover_tip(tip)
}

/// A finish slider: its caption, its tip, its value, how it sets it, and its name to undo by.
type FinishRow = (&'static str, String, f32, fn(&mut Livery, f32), &'static str);

/// How a slider shows its value.
#[derive(Clone, Copy)]
enum Kind { Scale, Share }

/// A slider in a row: its caption at the left, its value at the right. True when it changed.
fn slider_row(ui: &mut Ui, label: &'static str, tip: &str, value: &mut f32, kind: Kind) -> bool {
    let figure = widgets::value_box_width(ui, &["100%", "4.00×"]);
    ui.horizontal(|ui| {
        let words = caption_cell(ui, label, tip);
        let room = ui.available_width();
        let response = ui.allocate_ui(vec2(room, widgets::CONTROL_HEIGHT), |ui| match kind {
            // (Clamped as edited only: always, egui rounds the value to two decimals every frame
            // and calls that a change, marking a skin of a finer scale changed when opened.)
            Kind::Scale => widgets::value_slider(ui, egui::Slider::new(value, *ta_skins::SCALE.start()..=*ta_skins::SCALE.end()).logarithmic(true).clamping(egui::SliderClamping::Edits).fixed_decimals(2).suffix("×"), figure),
            Kind::Share => {
                let mut percent = (*value * 100.0).round();
                let response = widgets::value_slider(ui, egui::Slider::new(&mut percent, 0.0..=100.0).fixed_decimals(0).suffix("%"), figure);
                if response.changed() { *value = (percent / 100.0).clamp(0.0, 1.0); }
                response
            }
        }).inner.labelled_by(words.id);
        response.hover_tip(tip).changed()
    }).inner
}

/// A pattern's tile: its picture in the livery's colours (once drawn) over its name; the chosen
/// one framed.
fn pattern_tile(ui: &mut Ui, texture: Option<&TextureHandle>, pattern: Pattern, chosen: bool) -> egui::Response {
    let label = t(super::skins::pattern_label(pattern));
    let (rect, response) = ui.allocate_exact_size(TILE + vec2(0.0, 18.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, chosen, label));
    widgets::reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let picture = Rect::from_min_size(rect.min, TILE);
        let painter = ui.painter();
        painter.add(metal::well(picture, Color32::from_rgb(9, 10, 8)));
        if let Some(texture) = texture {
            painter.image(texture.id(), picture.shrink(2.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let colour = if chosen { CREAM_BRIGHT } else if response.hovered() { TEXT_BRIGHT } else { TEXT };
        // (No wider than its tile and half the way to the next.)
        let name = widgets::fitted_galley(ui, |size| RichText::new(label).font(body(size)), 11.5, TILE.x + 6.0, 0.8);
        painter.galley_with_override_text_color(pos2(rect.center().x, picture.bottom() + 9.0) - name.size() / 2.0, name, colour);
        if chosen {
            painter.rect_stroke(picture, 0.0, Stroke::new(2.0, LIVE), StrokeKind::Outside);
        } else if response.hovered() {
            painter.rect_stroke(picture, 0.0, Stroke::new(1.0, LIVE_DIM), StrokeKind::Outside);
        }
        widgets::focus_ring(ui, &response, rect);
    }
    if response.clicked() && !chosen { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The tile after the patterns: a die, thrown for the whole livery.
fn surprise_tile(ui: &mut Ui) -> egui::Response {
    let die = Id::new("skin_editor_die");
    let (rect, response) = ui.allocate_exact_size(TILE + vec2(0.0, 18.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t("SURPRISE ME")));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        head::throw(ui.ctx(), die);
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    if ui.is_rect_visible(rect) {
        let picture = Rect::from_min_size(rect.min, TILE);
        let (hot, down) = (response.hovered() || response.has_focus(), response.is_pointer_button_down_on());
        ui.painter().add(metal::slab(ui.ctx(), picture, metal::Slab::Plain, if response.hovered() { 1.0 } else { 0.0 }, down));
        head::thrown_die(ui, die, picture.center() + vec2(0.0, if down { 1.0 } else { 0.0 }), 1.9, if hot { CREAM_BRIGHT } else { TEXT_BRIGHT });
        ui.painter().text(pos2(rect.center().x, picture.bottom() + 9.0), egui::Align2::CENTER_CENTER, t("Surprise"), body(11.5), if hot { TEXT_BRIGHT } else { TEXT });
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Colours, pattern and finish drawn by lot. UNDO brings back the livery before."))
}

/// A picture assigned to a slot, as a small texture (made once per image of this opening of
/// the editor, `serial`).
fn slot_picture(ctx: &egui::Context, cache: &mut std::collections::HashMap<(u64, String), TextureHandle>, image: Option<&image::RgbaImage>, serial: u64, path: &str) -> Option<TextureHandle> {
    let key = (serial, path.to_string());
    if let Some(texture) = cache.get(&key) { return Some(texture.clone()); }
    let image = image?;
    let small = image::imageops::thumbnail(image, 32, 32);
    let picture = egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw());
    let texture = ctx.load_texture(format!("skin slot {serial} {path}"), picture, egui::TextureOptions::LINEAR);
    cache.insert(key, texture.clone());
    Some(texture)
}

/// A colour's swatch: its colour over its name; a click opens its picker (pointer or keys), its
/// hex to type and the palettes' colours. True when the colour changed.
fn colour_swatch(ui: &mut Ui, swatch: Swatch, label: &str, colour: &mut Colour) -> bool {
    let id = ui.id().with(("skin_swatch", match swatch { Swatch::Colour(at) => at, Swatch::Trim => 9 }));
    let (rect, response) = ui.allocate_exact_size(vec2(64.0, 46.0), Sense::click());
    let [r, g, b] = colour.0;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, format!("{label}: {}", colour.hex())));
    widgets::reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let chip = Rect::from_min_size(rect.min, vec2(rect.width(), 28.0));
        let painter = ui.painter();
        painter.rect_filled(chip, 0.0, Color32::from_rgb(r, g, b));
        painter.rect_stroke(chip, 0.0, Stroke::new(if response.hovered() { 2.0 } else { 1.0 }, if response.hovered() { LIVE } else { Color32::from_black_alpha(160) }), StrokeKind::Inside);
        painter.text(pos2(rect.center().x, chip.bottom() + 9.0), egui::Align2::CENTER_CENTER, label, body(11.5), TEXT);
        widgets::focus_ring(ui, &response, rect);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(colour.hex());
    let mut changed = false;
    egui::Popup::menu(&response).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(250.0);
        changed |= colour_picker(ui, id.with("picker"), colour);
        ui.horizontal(|ui| {
            ui.label(widgets::caption("HEX"));
            changed |= hex_field(ui, id.with("hex"), colour);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let mut seen = Vec::new();
            for &(_, colours) in &PALETTES {
                for &rgb in colours {
                    if seen.contains(&rgb) { continue; }
                    seen.push(rgb);
                    let shade = Colour::rgb(rgb);
                    let [r, g, b] = shade.0;
                    let (chip, click) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    // (Named by its colour, for the keys and a screen reader.)
                    click.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, shade.hex()));
                    widgets::reveal_focus(ui, &click);
                    ui.painter().rect_filled(chip, 0.0, Color32::from_rgb(r, g, b));
                    ui.painter().rect_stroke(chip, 0.0, Stroke::new(1.0, if click.hovered() { LIVE } else { Color32::from_black_alpha(160) }), StrokeKind::Inside);
                    widgets::focus_ring(ui, &click, chip);
                    if click.on_hover_text(shade.hex()).clicked() { *colour = shade; changed = true; }
                }
            }
        });
    });
    changed
}

/// A colour's hex to type: the text stays as typed while the field has the keys (half a code, a
/// slip), and the colour follows once it reads as one (`#rrggbb`); leaving the field shows the
/// colour's own again. True when the colour changed.
fn hex_field(ui: &mut Ui, id: egui::Id, colour: &mut Colour) -> bool {
    let typing = ui.memory(|memory| memory.has_focus(id));
    let mut text = if typing { ui.data(|data| data.get_temp::<String>(id)).unwrap_or_else(|| colour.hex()) } else { colour.hex() };
    let field = widgets::field(ui, egui::TextEdit::singleline(&mut text).id(id).char_limit(7).desired_width(90.0).font(mono(13.0)));
    ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(t("HEX")));
    let mut changed = false;
    if field.changed() && let Some(parsed) = Colour::parse(&text) && parsed != *colour {
        *colour = parsed;
        changed = true;
    }
    if field.has_focus() { ui.data_mut(|data| data.insert_temp(id, text)); } else { ui.data_mut(|data| data.remove::<String>(id)); }
    changed
}

/// A colour's hue, saturation and brightness to choose, by pointer or by the keys: a field of
/// saturation (across) and brightness (up), and a band of hues under it. Tab to either, then the
/// arrows (with Shift, ten steps at a time). True when the colour changed.
fn colour_picker(ui: &mut Ui, id: egui::Id, colour: &mut Colour) -> bool {
    use egui::ecolor::HsvaGamma;
    let [r, g, b] = colour.0;
    let current = Color32::from_rgb(r, g, b);
    // (Its hue is kept while the colour is a grey, whose own says nothing of it.)
    let mut hsv = match ui.data(|data| data.get_temp::<(Color32, [f32; 3])>(id)) {
        Some((shown, hsv)) if shown == current => hsv,
        _ => { let HsvaGamma { h, s, v, .. } = HsvaGamma::from(current); [h, s, v] }
    };
    let mut moved = false;
    let width = ui.available_width().max(1.0);
    // (Each press its own step: a hundredth, a tenth with Shift.)
    let steps = |input: &egui::InputState, less: egui::Key, more: egui::Key| -> f32 {
        input.events.iter().map(|event| match event {
            egui::Event::Key { key, pressed: true, modifiers, .. } if *key == more || *key == less => {
                let step = if modifiers.shift { 0.1 } else { 0.01 };
                if *key == more { step } else { -step }
            }
            _ => 0.0,
        }).sum()
    };
    // The field: saturation across, brightness up.
    let (area, _) = ui.allocate_exact_size(vec2(width, (width * 0.6).round()), Sense::hover());
    let field = ui.interact(area, id.with("field"), Sense::click_and_drag());
    if let Some(at) = field.interact_pointer_pos() {
        hsv[1] = ((at.x - area.left()) / area.width()).clamp(0.0, 1.0);
        hsv[2] = ((area.bottom() - at.y) / area.height()).clamp(0.0, 1.0);
        moved = true;
    }
    if field.has_focus() {
        ui.memory_mut(|memory| memory.set_focus_lock_filter(field.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
        let (across, up) = ui.input(|input| (steps(input, egui::Key::ArrowLeft, egui::Key::ArrowRight), steps(input, egui::Key::ArrowDown, egui::Key::ArrowUp)));
        if across != 0.0 || up != 0.0 {
            hsv[1] = (hsv[1] + across).clamp(0.0, 1.0);
            hsv[2] = (hsv[2] + up).clamp(0.0, 1.0);
            moved = true;
        }
    }
    let percent = |share: f32| (share * 100.0).round();
    let value = tf("saturation {s}%, brightness {v}%", &[("s", &percent(hsv[1])), ("v", &percent(hsv[2]))]);
    field.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, t("Saturation and brightness"));
        info.current_text_value = Some(value.clone());
        info
    });
    widgets::reveal_focus(ui, &field);
    // The band of hues (round: past red at one end, red again at the other).
    let (band, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    let hue = ui.interact(band, id.with("hue"), Sense::click_and_drag());
    if let Some(at) = hue.interact_pointer_pos() {
        hsv[0] = ((at.x - band.left()) / band.width()).clamp(0.0, 1.0);
        moved = true;
    }
    if hue.has_focus() {
        ui.memory_mut(|memory| memory.set_focus_lock_filter(hue.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let along = ui.input(|input| steps(input, egui::Key::ArrowLeft, egui::Key::ArrowRight));
        if along != 0.0 {
            hsv[0] = (hsv[0] + along).rem_euclid(1.0);
            moved = true;
        }
    }
    hue.widget_info(|| egui::WidgetInfo::slider(true, f64::from((hsv[0] * 360.0).round()), t("Hue")));
    widgets::reveal_focus(ui, &hue);
    let at = |h: f32, s: f32, v: f32| Color32::from(HsvaGamma { h, s, v, a: 1.0 });
    if ui.is_rect_visible(area) {
        gradient(ui.painter(), area, |x, y| at(hsv[0], x, y));
        let spot = pos2(area.left() + hsv[1] * area.width(), area.bottom() - hsv[2] * area.height());
        let shown = at(hsv[0], hsv[1], hsv[2]);
        let ring = if hsv[2] > 0.6 && hsv[1] < 0.5 { Color32::BLACK } else { Color32::WHITE };
        ui.painter().circle(spot, 5.0, shown, Stroke::new(1.5, ring));
        ui.painter().rect_stroke(area, 0.0, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
        widgets::focus_ring(ui, &field, area);
    }
    if ui.is_rect_visible(band) {
        gradient(ui.painter(), band, |x, _| at(x, 1.0, 1.0));
        let x = band.left() + hsv[0] * band.width();
        ui.painter().rect_stroke(Rect::from_center_size(pos2(x, band.center().y), vec2(5.0, band.height() + 2.0)), 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
        ui.painter().rect_stroke(band, 0.0, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
        widgets::focus_ring(ui, &hue, band);
    }
    let picked = if moved { at(hsv[0], hsv[1], hsv[2]) } else { current };
    ui.data_mut(|data| data.insert_temp(id, (picked, hsv)));
    if picked == current { return false; }
    *colour = Colour([picked.r(), picked.g(), picked.b()]);
    true
}

/// `rect` filled with `colour_at(x, y)` at its shares across and up, as a mesh's colours blend.
fn gradient(painter: &egui::Painter, rect: Rect, colour_at: impl Fn(f32, f32) -> Color32) {
    const STEPS: u32 = 24;
    let mut mesh = egui::Mesh::default();
    for yi in 0..=STEPS {
        for xi in 0..=STEPS {
            let (x, y) = (xi as f32 / STEPS as f32, yi as f32 / STEPS as f32);
            mesh.colored_vertex(pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height()), colour_at(x, y));
            if xi < STEPS && yi < STEPS {
                let (corner, row) = (yi * (STEPS + 1) + xi, STEPS + 1);
                mesh.add_triangle(corner, corner + 1, corner + row);
                mesh.add_triangle(corner + 1, corner + row, corner + row + 1);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A palette's chip: its colours side by side, its name under them.
fn palette_chip(ui: &mut Ui, name: &str, colours: &[u32]) -> egui::Response {
    let label = t(name);
    let width = (widgets::galley(ui, RichText::new(label).size(11.0)).size().x + 12.0).max(66.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    widgets::reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let strip = Rect::from_min_size(rect.min, vec2(rect.width(), 18.0));
        let each = strip.width() / colours.len() as f32;
        for (at, &rgb) in colours.iter().enumerate() {
            let [r, g, b] = Colour::rgb(rgb).0;
            painter.rect_filled(Rect::from_min_size(strip.min + vec2(at as f32 * each, 0.0), vec2(each, strip.height())), 0.0, Color32::from_rgb(r, g, b));
        }
        painter.rect_stroke(strip, 0.0, Stroke::new(1.0, if response.hovered() { LIVE } else { Color32::from_black_alpha(160) }), StrokeKind::Inside);
        painter.text(pos2(rect.center().x, strip.bottom() + 9.0), egui::Align2::CENTER_CENTER, label, body(11.0), if response.hovered() { TEXT_BRIGHT } else { STEEL });
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Use these colours"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn render(ctx: &egui::Context, app: &mut LauncherApp, width: f32, height: f32, events: Vec<egui::Event>) -> String {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.skins_page(ui));
        output.textures_delta.clear();
        fn text(shape: &egui::Shape, into: &mut String) {
            match shape { egui::Shape::Text(t) => { into.push_str(&t.galley.job.text); into.push('\n'); },
                egui::Shape::Vec(items) => for item in items { text(item, into); }, _ => {} }
        }
        let mut labels = String::new();
        for shape in &output.shapes { text(&shape.shape, &mut labels); }
        labels
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    /// A swatch opens its picker, with the colour's hex to type over.
    #[test]
    fn a_swatch_opens_its_picker_with_its_hex() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut colour = Colour::rgb(0x4f5d34);
        let mut changed = false;
        let frame = |ctx: &egui::Context, events: Vec<egui::Event>, colour: &mut Colour, changed: &mut bool| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 600.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { *changed |= colour_swatch(ui, Swatch::Colour(0), "Ground", colour); });
            output.textures_delta.clear();
            let mut words = String::new();
            fn text(shape: &egui::Shape, into: &mut String) {
                match shape { egui::Shape::Text(t) => { into.push_str(&t.galley.job.text); into.push('\n'); },
                    egui::Shape::Vec(items) => for item in items { text(item, into); }, _ => {} }
            }
            for shape in &output.shapes { text(&shape.shape, &mut words); }
            words
        };
        frame(&ctx, Vec::new(), &mut colour, &mut changed);
        let at = egui::pos2(20.0, 12.0);
        let click = vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ];
        frame(&ctx, click, &mut colour, &mut changed);
        let words = frame(&ctx, Vec::new(), &mut colour, &mut changed);
        assert!(words.contains("HEX") && words.contains("#4f5d34"), "the picker opens with the colour's hex: {words}");
        assert!(!changed, "opening the picker changes nothing");
        // (Its palette's colours, a click each.)
        assert!(egui::Popup::is_any_open(&ctx));
    }

    fn labels(output: &egui::FullOutput) -> Vec<String> {
        output.platform_output.accesskit_update.as_ref().expect("accesskit is on").nodes.iter().filter_map(|(_, node)| node.label().map(str::to_string)).collect()
    }

    /// The hex field keeps what is typed while it has the keys (half a code), and the colour
    /// follows once it reads as one: rebuilt from the colour every frame, nothing could be typed.
    #[test]
    fn the_hex_field_keeps_what_is_typed_until_it_reads_as_a_colour() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let id = egui::Id::new("hex under test");
        let mut colour = Colour::rgb(0x4f5d34);
        let frame = |events: Vec<egui::Event>, colour: &mut Colour| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0))), events, ..Default::default() };
            let mut changed = false;
            let mut output = ctx.run_ui(input, |ui| changed = hex_field(ui, id, colour));
            output.textures_delta.clear();
            changed
        };
        frame(Vec::new(), &mut colour);
        ctx.memory_mut(|memory| memory.request_focus(id));
        frame(Vec::new(), &mut colour);
        assert!(!frame(vec![key(egui::Key::A, egui::Modifiers::COMMAND), egui::Event::Text("#12".into())], &mut colour));
        frame(Vec::new(), &mut colour);
        assert_eq!(ctx.data(|data| data.get_temp::<String>(id)).as_deref(), Some("#12"), "half a code stays as typed");
        assert_eq!(colour, Colour::rgb(0x4f5d34), "and changes nothing yet");
        assert!(frame(vec![egui::Event::Text("ab56".into())], &mut colour));
        assert_eq!(colour, Colour::rgb(0x12ab56));
        // (Left, the field shows the colour's own code again.)
        ctx.memory_mut(|memory| memory.surrender_focus(id));
        frame(Vec::new(), &mut colour);
        assert_eq!(ctx.data(|data| data.get_temp::<String>(id)), None);
    }

    /// The picker's hue band and its field answer the arrow keys (with Shift, ten steps).
    #[test]
    fn the_colour_picker_moves_by_the_keys() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let id = egui::Id::new("picker under test");
        let start = Colour::rgb(0x6b705c);
        let mut colour = start;
        let frame = |events: Vec<egui::Event>, colour: &mut Colour| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(250.0, 400.0))), events, ..Default::default() };
            let mut changed = false;
            let mut output = ctx.run_ui(input, |ui| changed = colour_picker(ui, id, colour));
            output.textures_delta.clear();
            changed
        };
        assert!(!frame(Vec::new(), &mut colour) && !frame(Vec::new(), &mut colour), "shown, it changes nothing");
        assert_eq!(colour, start);
        ctx.memory_mut(|memory| memory.request_focus(id.with("hue")));
        frame(Vec::new(), &mut colour);
        assert!(frame(vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)], &mut colour), "the hue moved");
        let hued = colour;
        assert_ne!(hued, start);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(id.with("hue")), "the arrows stay with the band");
        ctx.memory_mut(|memory| memory.request_focus(id.with("field")));
        frame(Vec::new(), &mut colour);
        assert!(frame(vec![key(egui::Key::ArrowUp, egui::Modifiers::SHIFT)], &mut colour));
        let lighter = egui::ecolor::HsvaGamma::from(Color32::from_rgb(colour.0[0], colour.0[1], colour.0[2]));
        let before = egui::ecolor::HsvaGamma::from(Color32::from_rgb(hued.0[0], hued.0[1], hued.0[2]));
        assert!(lighter.v > before.v + 0.05, "brighter: {} from {}", lighter.v, before.v);
        assert!(frame(vec![key(egui::Key::ArrowLeft, egui::Modifiers::NONE)], &mut colour), "less saturated");
    }

    /// Leaving an untouched copy (CUSTOMIZE, nothing changed) loses nothing: no question, as
    /// closing the launcher asks none for it.
    #[test]
    fn an_untouched_copy_leaves_without_asking() {
        let folder = std::env::temp_dir().join(format!("ta_skin_editor_untouched_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", folder.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load("builtin:desert", &folder).unwrap(), None));
        assert!(app.skins.editor.as_ref().unwrap().dirty() && app.work_at_risk().is_empty());
        render(&ctx, &mut app, 1400.0, 900.0, Vec::new());
        render(&ctx, &mut app, 1400.0, 900.0, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert_eq!(app.skins.ask, None, "nothing to lose, nothing asked");
        assert!(app.skins.editor.is_none());
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each slot's buttons are named with their slot, the button taking a colour away for what it
    /// does, and the palettes' colours by their codes.
    #[test]
    fn the_editors_buttons_and_colours_are_named() {
        let folder = std::env::temp_dir().join(format!("ta_skin_editor_names_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", folder.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load("builtin:desert", &folder).unwrap(), None));
        ctx.enable_accesskit();
        let frame = |app: &mut LauncherApp| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 2400.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.skins_page(ui));
            output.textures_delta.clear();
            labels(&output)
        };
        frame(&mut app);
        let named = frame(&mut app);
        for name in ["ASSIGN IMAGE… (Every armour surface)", "ASSIGN IMAGE… (Plain-coloured armour)", "Take the last colour away", "UNITS"] {
            assert!(named.iter().any(|label| label == name), "{name}: {named:?}");
        }
        assert!(!named.iter().any(|label| label == "ASSIGN IMAGE…"), "none named alike");
        // The swatch's picker: the palettes' colours by their codes, the picker's parts by theirs.
        let ground = egui::Id::new("picker colours");
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 600.0))), ..Default::default() };
        let mut colour = Colour::rgb(0x4f5d34);
        let mut output = ctx.run_ui(input.clone(), |ui| { colour_picker(ui, ground, &mut colour); });
        output.textures_delta.clear();
        let named = labels(&output);
        assert!(named.iter().any(|label| label == "Hue") && named.iter().any(|label| label == "Saturation and brightness"), "{named:?}");
        let mut output = ctx.run_ui(input, |ui| { colour_swatch(ui, Swatch::Colour(0), "Ground", &mut colour); });
        output.textures_delta.clear();
        let at = egui::pos2(20.0, 12.0);
        let click = vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ];
        let input = |events| egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 600.0))), events, ..Default::default() };
        ctx.run_ui(input(click), |ui| { colour_swatch(ui, Swatch::Colour(0), "Ground", &mut colour); }).textures_delta.clear();
        let mut output = ctx.run_ui(input(Vec::new()), |ui| { colour_swatch(ui, Swatch::Colour(0), "Ground", &mut colour); });
        output.textures_delta.clear();
        let named = labels(&output);
        for code in ["#6b705c", "#c4a676", "#ffce00"] {
            assert!(named.iter().any(|label| label == code), "{code}: {named:?}");
        }
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A launcher in a folder of its own with `livery` (a built-in's) open in the editor.
    fn editing(name: &str, livery: &str) -> (std::path::PathBuf, egui::Context, LauncherApp) {
        let folder = std::env::temp_dir().join(format!("ta_skin_editor_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let config = folder.join("config.toml");
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load(livery, &folder).unwrap(), None));
        (folder, ctx, app)
    }

    /// Undo, redo and save by the keys wherever these are but in a text field, which has an undo of its
    /// own (and saves all the same): on a slider moved with the arrows, Ctrl+Z did nothing. Ctrl+Shift+Z
    /// redoes: it undid.
    #[test]
    fn the_editors_shortcuts_work_wherever_the_keys_are() {
        let (folder, ctx, mut app) = editing("shortcuts", "builtin:desert");
        let wear = |app: &LauncherApp| app.skins.editor.as_ref().unwrap().manifest.livery.as_ref().unwrap().wear;
        let press = |app: &mut LauncherApp, k: egui::Key, modifiers: egui::Modifiers| { render(&ctx, app, 1400.0, 2400.0, vec![key(k, modifiers)]); render(&ctx, app, 1400.0, 2400.0, Vec::new()); };
        use egui::{Key, Modifiers};
        app.skins.editor.as_mut().unwrap().livery("wear", 0.0, |livery| livery.wear = 1.0);
        press(&mut app, Key::Z, Modifiers::COMMAND);
        assert_eq!(wear(&app), 0.6);
        press(&mut app, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(wear(&app), 1.0, "Ctrl+Shift+Z redoes");
        press(&mut app, Key::Tab, Modifiers::NONE);
        assert!(ctx.memory(|memory| memory.focused()).is_some() && !ctx.text_edit_focused(), "on a button");
        press(&mut app, Key::Z, Modifiers::COMMAND);
        assert_eq!(wear(&app), 0.6);
        press(&mut app, Key::Y, Modifiers::COMMAND);
        assert_eq!(wear(&app), 1.0);
        press(&mut app, Key::S, Modifiers::COMMAND);
        assert!(matches!(std::mem::take(&mut app.actions).as_slice(), [Action::SaveSkin]));
        // In the skin's name: what is typed there is undone there, and saved.
        for _ in 0..200 {
            if ctx.text_edit_focused() { break; }
            press(&mut app, Key::Tab, Modifiers::NONE);
        }
        assert!(ctx.text_edit_focused(), "Tab comes to the name");
        render(&ctx, &mut app, 1400.0, 2400.0, vec![egui::Event::Text("Dunes".into())]);
        press(&mut app, Key::Z, Modifiers::COMMAND);
        assert_eq!(wear(&app), 1.0, "the livery is left as it is");
        press(&mut app, Key::S, Modifiers::COMMAND);
        assert!(matches!(app.actions.as_slice(), [Action::SaveSkin]), "{:?}", app.actions);
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A palette is taken whole, as its chip shows it, however many colours the livery has; + COLOUR
    /// goes on with the palette the colours are from.
    #[test]
    fn a_palette_is_taken_whole_and_a_colour_added_is_its_next() {
        let (folder, ctx, mut app) = editing("palettes", "builtin:desert");
        let palette = |name: &str| -> Vec<Colour> { PALETTES.iter().find(|(label, _)| *label == name).unwrap().1.iter().map(|&rgb| Colour::rgb(rgb)).collect() };
        let colours = |app: &LauncherApp| app.skins.editor.as_ref().unwrap().manifest.livery.as_ref().unwrap().colours.clone();
        let find = |app: &mut LauncherApp, label: &str| -> egui::Pos2 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 2400.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.skins_page(ui));
            output.textures_delta.clear();
            fn at(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
                match shape {
                    egui::Shape::Text(t) => (t.galley.text() == label).then(|| t.galley.rect.translate(t.pos.to_vec2()).center()),
                    egui::Shape::Vec(items) => items.iter().find_map(|item| at(item, label)),
                    _ => None,
                }
            }
            output.shapes.iter().find_map(|shape| at(&shape.shape, label)).unwrap_or_else(|| panic!("{label} on the page"))
        };
        let press = |app: &mut LauncherApp, label: &str| {
            find(app, label);
            let at = find(app, label);
            for pressed in [true, false] {
                render(&ctx, app, 1400.0, 2400.0, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
            }
        };
        // A new skin has one colour.
        app.skins.editor.as_mut().unwrap().livery("palette", 0.0, |livery| livery.colours.truncate(1));
        press(&mut app, "Germany");
        assert_eq!(colours(&app), palette("Germany"));
        press(&mut app, "Tiger");
        assert_eq!(colours(&app), palette("Tiger"), "two of its own");
        press(&mut app, "France");
        assert_eq!(colours(&app), palette("France"), "and three again");
        app.skins.editor.as_mut().unwrap().livery("palette", 100.0, |livery| livery.colours.truncate(2));
        press(&mut app, "+ COLOUR");
        assert_eq!(colours(&app), palette("France"));
        assert_eq!(next_colour(&[Colour::rgb(0x123456)]), palette("Olive drab")[1], "colours of the player's own: olive drab's");
        assert_eq!(next_colour(&palette("Tiger")), palette("Olive drab")[2]);
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The editor's head keeps its name, its state and its buttons apart at every width, in the languages with the
    /// longest words: where they do not fit beside one another the buttons have a row of their own. (Its way back was
    /// taken to be as wide as in English: in French the state went under UNDO.)
    #[test]
    fn the_editors_head_keeps_its_words_apart() {
        crate::app::driven::in_languages("pages::skin_editor::tests::the_editors_head_keeps_its_words_apart", &["en", "fr", "de", "uk"], || {
            let (mut launcher, _, _) = crate::app::driven::Driven::new("editors_head", &["First"], vec2(1120.0, 720.0));
            launcher.with_a_game();
            launcher.app.open_page(crate::app::Page::Skins);
            launcher.settle();
            launcher.app.show("skin-customize:builtin:desert");
            launcher.settle();
            assert!(launcher.app.skins.editor.is_some());
            let mut wrong = Vec::new();
            for width in (940..1700).step_by(20) {
                launcher.pixels = vec2(width as f32, 720.0);
                launcher.settle();
                wrong.extend(crate::app::clear::unclear(&launcher).into_iter().map(|what| format!("{width}: {what}")));
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
            launcher.done();
        });
    }

    /// A skin's name of eighty letters leaves the page as wide as the window: beside it the page went
    /// off the window's right-hand edge, the livery's own switch and the scroll bar with it.
    #[test]
    fn a_long_name_leaves_the_editor_on_the_page() {
        let (folder, ctx, mut app) = editing("long_name", "builtin:desert");
        app.skins.editor.as_mut().unwrap().manifest.name = "WWWWWWWWWW".repeat(8);
        for width in [652.0, 860.0, 1100.0, 1900.0] {
            let mut bounds = egui::Rect::NOTHING;
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| { app.skins_page(ui); bounds = ui.min_rect(); });
                output.textures_delta.clear();
            }
            assert!(bounds.right() <= width + 0.5, "{width}: {bounds:?}");
        }
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_editor_shows_its_paint_undoes_and_asks_before_losing_changes() {
        let folder = std::env::temp_dir().join(format!("ta_skin_editor_page_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let config = folder.join("config.toml");
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.skins.editor = Some(crate::skin_editor::Editor::open(ta_skins::load("builtin:desert", &folder).unwrap(), None));
        // (Text below the fold is not painted: tall enough to see it all.)
        for (width, height) in [(1400.0, 1400.0), (720.0, 2600.0)] {
            let labels = render(&ctx, &mut app, width, height, Vec::new());
            for words in ["PATTERN", "Blotches", "Hex plates", "COLOURS", "PALETTES", "PATTERN SIZE", "ALL SKINS", "Not saved yet"] {
                assert!(labels.contains(words), "{words} at {width}: {labels}");
            }
        }
        let labels = render(&ctx, &mut app, 1400.0, 2400.0, Vec::new());
        assert!(labels.contains("WEAR") && labels.contains("Every armour surface") && labels.contains("Plain-coloured armour"));
        // An edit, undone with Ctrl+Z, redone with Ctrl+Y.
        let editor = app.skins.editor.as_mut().unwrap();
        editor.livery("wear", 0.0, |livery| livery.wear = 1.0);
        app.show_shortcuts = true;
        render(&ctx, &mut app, 1400.0, 900.0, vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
        assert_eq!(app.skins.editor.as_ref().unwrap().manifest.livery.as_ref().unwrap().wear, 1.0, "a modal keeps the editor's undo history untouched");
        app.show_shortcuts = false;
        render(&ctx, &mut app, 1400.0, 900.0, vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
        assert_eq!(app.skins.editor.as_ref().unwrap().manifest.livery.as_ref().unwrap().wear, 0.6);
        render(&ctx, &mut app, 1400.0, 900.0, vec![key(egui::Key::Y, egui::Modifiers::COMMAND)]);
        assert_eq!(app.skins.editor.as_ref().unwrap().manifest.livery.as_ref().unwrap().wear, 1.0);
        // Leaving with changes asks first.
        render(&ctx, &mut app, 1400.0, 900.0, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert_eq!(app.skins.ask, Some(Ask::Leave));
        assert!(app.skins.editor.is_some(), "nothing is lost before the answer");
        // The livery switched off: only the texture slots paint.
        app.skins.ask = None;
        app.skins.editor.as_mut().unwrap().set_livery_on(false, 10.0);
        let labels = render(&ctx, &mut app, 1400.0, 900.0, Vec::new());
        assert!(labels.contains("The units keep TA Reborn's own paint.") && !labels.contains("PATTERN SIZE"));
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
