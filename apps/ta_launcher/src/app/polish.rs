//! Discoverable shortcuts, and the footer's word on how things stand, shared by every launcher page.
use ta_ui::tooltip::TooltipExt as _;
use egui::{Color32, Modifiers, Rect, RichText, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::caps::{self, Cap, Pad, Ways, either};
use ta_ui::panel::{Exit, Panel};
use super::{Action, LauncherApp, Page, page_label};
use crate::getmods::Stage;
use crate::taskbar::Work;
use crate::theme::*;
use crate::widgets;
use crate::update::Step;
pub(crate) use ta_ui::keys::named as keys;

/// A page's key: Ctrl (a Mac's Cmd) and its place in the rail.
pub(super) fn page_shortcut(ctx: &egui::Context, page: Page) -> String {
    let place = super::PAGES.iter().position(|&p| p == page).unwrap_or(0) + 1;
    keys(ctx, Modifiers::COMMAND, &place.to_string())
}

/// `key` with `modifiers` held, as caps of a keyboard.
fn chord(ctx: &egui::Context, modifiers: Modifiers, key: &str) -> Ways {
    vec![ta_ui::keys::caps(ctx, modifiers, key).into_iter().map(Cap::Key).collect()]
}

/// How something stands, for the footer (an update waiting, the game running): the page it is told on,
/// its words and their colour, and whether it is the update. (What is under way has the tray's chip:
/// `pages/tray.rs`.)
struct Activity { page: Page, text: String, color: Color32, update: bool }

/// How far something has come, where it is known what all of it is.
fn fraction(got: u64, total: u64) -> Option<f32> {
    (total > 0).then(|| (got as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

impl LauncherApp {
    pub(crate) fn search_shortcuts_allowed(&self, ui: &Ui) -> bool {
        ui.is_enabled() && !self.modal_open(ui.ctx()) && self.film.is_none()
            && ui.ctx().memory(|m| m.is_above_modal_layer(ui.layer_id()))
    }

    /// Ctrl+K on any page, and Ctrl+F (a pad's Y) on one with no search of its own (Play, Profile,
    /// Benchmark, About): the box for everything (`crate::pages`' `finder`), the keys in it. Not under
    /// a dialog, nor while a key is awaited for an action.
    pub(super) fn find_anywhere(&mut self, ctx: &egui::Context) {
        if self.modal_open(ctx) || self.page == Page::Settings && self.settings_view.capturing() {
            return;
        }
        // (The case of medals and the match history have searches of their own.)
        let own = self.page == Page::Profile && matches!(self.profiles.tab, super::profiles::ProfileTab::Achievements | super::profiles::ProfileTab::History);
        let no_search = !own && matches!(self.page, Page::Play | Page::Profile | Page::Benchmark | Page::About);
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, egui::Key::K) || no_search && i.consume_key(Modifiers::COMMAND, egui::Key::F)) {
            self.open_finder(ctx);
        }
    }

    pub(super) fn shortcuts_button(&mut self, ui: &mut Ui) {
        let ready = !self.modal_open(ui.ctx()) && !self.settings_view.capturing();
        // (An id of its own: the footer's row is laid out another way while something is under way.)
        let key = ui.scope_builder(egui::UiBuilder::new().id(egui::Id::new("launcher_shortcuts_key")), |ui| {
            if !ready { ui.disable(); }
            keycap(ui, "F1")
        });
        if key.inner.hover_tip(t("KEYBOARD SHORTCUTS")).clicked() { self.show_shortcuts = true; }
    }

    /// Beside the F1 key, while the keys or a pad work the launcher (the mouse has the hints under
    /// the pointer): what the control with the focus is for, and first why it is off when it is
    /// (its hints, `ta_ui::tooltip::focus_hint`); on a text field in gamescope, with no hint of its
    /// own, that Steam+X brings up the on-screen keyboard. One line, at most `room` wide.
    pub(super) fn focus_hint_ui(&self, ui: &mut Ui, room: f32) {
        if room < 60.0 || !crate::pad::keys_in_use(ui.ctx()) {
            return;
        }
        let (reason, mut hint) = ta_ui::tooltip::focus_hint(ui.ctx()).map_or((None, None), |focused| (focused.reason, focused.hint));
        if hint.is_none() && self.steam_keyboard.is_some() && ui.ctx().text_edit_focused() {
            hint = Some(t("Steam+X brings up Steam's on-screen keyboard").to_string());
        }
        if reason.is_none() && hint.is_none() {
            return;
        }
        let mut job = egui::text::LayoutJob::default();
        let font = body(11.5);
        if let Some(reason) = &reason {
            job.append(reason, 0.0, egui::TextFormat::simple(font.clone(), WARN));
        }
        // (Its first line: a tooltip may go on with a list.)
        if let Some(hint) = hint.as_deref().and_then(|hint| hint.lines().next()) {
            job.append(hint, if reason.is_some() { 12.0 } else { 0.0 }, egui::TextFormat::simple(font, TEXT));
        }
        ui.allocate_ui(vec2(room, 20.0), |ui| ui.add(egui::Label::new(job).truncate()));
    }

    pub(super) fn shortcuts_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_shortcuts { return; }
        // (Two columns under the pages where the window has the room, the keyboard's keys and the controller's buttons
        // side by side: the list then fits a window of the launcher's first size unscrolled.)
        let room = ctx.content_rect().width() - 64.0;
        let two = room >= SHORTCUTS_TWO_COLUMNS;
        let response = ta_ui::panel::modal(ctx, "launcher_shortcuts",
            Panel::new("KEYBOARD SHORTCUTS").exit(Exit::Close)
                .width(room.clamp(1.0, if two { SHORTCUTS_TWO_COLUMNS } else { 460.0 }))
                .max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            let ctx = ui.ctx().clone();
            page_caps(ui, if two { 4 } else { 2 });
            let mut keyboard: Vec<(&str, KeyRows)> = vec![(n("KEYS"), vec![
                (caps::key(t("Enter")), n("Start the game from the Play page")),
                (caps::key("F5"), n("Refresh game files, mods, maps or skins on the current page")),
                (chord(&ctx, Modifiers::COMMAND, "K"), n("Find anything: a map, a mod, a setting, what to do")),
                (chord(&ctx, Modifiers::COMMAND, "F"), n("Search mods, maps, skins or settings")),
                (caps::key(t("Esc")), n("Clear the focused search or close a dialog")),
                (either(caps::key(t("Tab")), chord(&ctx, Modifiers::SHIFT, t("Tab"))), n("Move keyboard focus")),
                (caps::key("F1"), n("Open this list")),
            ])];
            let here = self.page_keys(&ctx);
            if !here.is_empty() {
                keyboard.push((n("ON THIS PAGE"), here));
            }
            let controller = [(n("CONTROLLER"), controller_rows())];
            ta_ui::panel::rule(ui);
            if two {
                // The keyboard's at the left, the controller's at the right, a hairline down the gutter between them.
                let (top, middle) = (ui.cursor().min.y, ui.available_rect_before_wrap().center().x);
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = space::XXL;
                    ui.columns(2, |columns| {
                        shortcut_groups(&mut columns[0], &keyboard);
                        shortcut_groups(&mut columns[1], &controller);
                    });
                });
                ui.painter().add(ta_ui::metal::seam_down(middle, egui::Rangef::new(top + 4.0, ui.min_rect().max.y)));
            } else {
                shortcut_groups(ui, &keyboard);
                ta_ui::panel::rule(ui);
                shortcut_groups(ui, &controller);
            }
        });
        if response.exit { self.show_shortcuts = false; }
    }

    /// The keys of the page shown (its library, the load order, the skin editor), named as this
    /// computer's keyboard has them.
    fn page_keys(&self, ctx: &egui::Context) -> KeyRows {
        let menu = chord(ctx, Modifiers::SHIFT, "F10");
        let library = |favourite: bool| {
            let mut keys = vec![
                (vec![["←", "↑", "→", "↓"].map(|arrow| Cap::Key(arrow.to_string())).to_vec()], n("Move from one to the next")),
                (caps::key(t("Enter")), n("Open the chosen one's details")),
                (menu.clone(), n("Open its menu, as a right-click does (the Menu key too)")),
                (caps::key(t("Esc")), n("Back to the library")),
            ];
            if favourite {
                keys.push((caps::key("F"), n("Mark the chosen map a favourite, or not")));
            }
            keys
        };
        match self.page {
            Page::Mods if self.mods_tab == super::ModsTab::LoadOrder => vec![
                (either(chord(ctx, Modifiers::ALT, "↑"), chord(ctx, Modifiers::ALT, "↓")), n("Move the chosen mod up or down the load order")),
                (either(chord(ctx, Modifiers::ALT, t("Home")), chord(ctx, Modifiers::ALT, t("End"))), n("Move it to the top or the bottom")),
                (either(chord(ctx, Modifiers::COMMAND, "Z"), chord(ctx, Modifiers::COMMAND, "Y")), n("Undo, redo")),
                (menu.clone(), n("Open its menu, as a right-click does (the Menu key too)")),
            ],
            Page::Skins if self.skins.editor.is_some() => vec![
                (either(chord(ctx, Modifiers::COMMAND, "Z"), chord(ctx, Modifiers::COMMAND, "Y")), n("Undo, redo")),
                (chord(ctx, Modifiers::COMMAND, "S"), n("Save the skin")),
                (caps::key(t("Esc")), n("Leave the editor")),
            ],
            Page::Mods | Page::Skins => library(false),
            Page::Maps => library(true),
            _ => Vec::new(),
        }
    }

    /// `--show progress`: the construction rails in every state the launcher draws them in,
    /// at their sizes (a capture's check, not a page of the launcher).
    pub(super) fn progress_gallery(&mut self, ctx: &egui::Context) {
        if !self.show_progress { return; }
        let response = ta_ui::panel::modal(ctx, "launcher_progress_gallery",
            Panel::new("PROGRESS").exit(Exit::Close).width((ctx.content_rect().width() - 64.0).clamp(1.0, 720.0))
                .max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            let rows: [(&str, Option<f32>, bool, f32); 11] = [
                ("downloading 0%", Some(0.0), true, 22.0),
                ("downloading 4%", Some(0.04), true, 22.0),
                ("downloading 38%", Some(0.38), true, 22.0),
                ("downloading 77%", Some(0.77), true, 22.0),
                ("complete", Some(1.0), true, 22.0),
                ("unpacking (unknown length)", None, true, 22.0),
                ("waiting (inactive)", Some(0.45), false, 22.0),
                ("launch overlay (10 px)", None, true, 10.0),
                ("activity rail (8 px)", Some(0.6), true, 8.0),
                ("profile meter (5 px, quiet)", Some(0.52), false, 5.0),
                ("thin rail (3 px)", Some(0.3), true, 3.0),
            ];
            for (label, value, active, height) in rows {
                ui.label(RichText::new(label).font(strong(11.0)).color(STEEL));
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
                ta_ui::progress::paint(ui, rect, value, active);
                ui.add_space(6.0);
            }
        });
        if response.exit { self.show_progress = false; }
    }

    /// How wide what is going on is in the footer (its first chip, and how many more there are): 0 with
    /// nothing going on.
    pub(super) fn chips_width(&self, ui: &Ui) -> f32 {
        let items = self.activities();
        items.first().map_or(0.0, |first| chip_width(ui, first) + if items.len() > 1 { 52.0 } else { 0.0 })
    }

    fn activities(&self) -> Vec<Activity> {
        let mut items = Vec::new();
        if let Some(download) = &self.download {
            // (A setup that did not start, Windows' question answered no, waits for INSTALL NOW:
            // nothing is under way. Nor is anything while one checked is put off till later.)
            let waiting = matches!(download.step, Step::Ready(_)) && !self.update_go;
            let failed = matches!(download.step, Step::Failed(_)) || (waiting && self.update_error.is_some());
            if failed {
                items.push(Activity { page: Page::Play, text: t("UPDATE FAILED").to_string(), color: RED, update: true });
            } else if waiting {
                items.push(Activity { page: Page::Play, text: tf("UPDATE v{version}", &[("version", &download.version)]), color: LIVE, update: true });
            }
        }
        if self.download.is_none() && let crate::update::UpdateState::Available(release) = &self.update {
            items.push(Activity { page: Page::Play, text: tf("UPDATE v{version}", &[("version", &release.number())]), color: LIVE, update: true });
        }
        if self.game_running() {
            let benchmark = self.benchmarks.running.is_some();
            items.push(Activity { page: if benchmark { Page::Benchmark } else { Page::Play },
                text: t(if benchmark { "BENCHMARK RUNNING" } else { "GAME RUNNING" }).to_string(), color: LIVE, update: false });
        }
        items
    }

    /// What the player set going and waits for, each with how far it has got: of the activities
    /// above, neither what goes on unasked nor what waits for the player.
    fn waited_for(&self) -> Vec<(Work, Option<f32>)> {
        let mut going = Vec::new();
        match self.download.as_ref().map(|download| &download.step) {
            Some(Step::Downloading { got, total, .. }) => going.push((Work::Update, fraction(*got, *total).map(|share| share * 0.95))),
            Some(Step::Checking) => going.push((Work::Update, Some(0.97))),
            _ => {}
        }
        let installs = self.installer.stages.iter().filter(|(_, stage)| stage.active() && **stage != Stage::Waiting);
        going.extend(installs.map(|(key, stage)| (Work::Mod(key.clone()), crate::pages::getmods::share(stage, self.installer.own(key)))));
        if self.maps.importing() { going.push((Work::Maps, None)); }
        for tab in crate::supcom::Tab::ALL {
            if self.supcom.importing_at(tab) { going.push((Work::Supcom(tab), self.supcom.progress_at(tab).fraction())); }
        }
        going
    }

    /// Whether `work`, which has just ended, came to nothing.
    fn came_to_nothing(&self, work: &Work) -> bool {
        use crate::supcom::{Tab, Went};
        let badly = |went: Option<Went>| went == Some(Went::Badly);
        match work {
            Work::Update => self.update_error.is_some() || self.download.as_ref().is_some_and(|download| matches!(download.step, Step::Failed(_))),
            Work::Mod(key) => matches!(self.installer.stages.get(key), Some(Stage::Failed(_))),
            Work::Maps => self.maps.feedback.as_ref().is_some_and(|(_, bad)| *bad),
            Work::Supcom(Tab::Maps) => badly(self.supcom.outcome.as_ref().map(|outcome| outcome.went())),
            Work::Supcom(Tab::Factions) => badly(self.supcom.factions.outcome.as_ref().map(|outcome| outcome.went())),
            Work::Supcom(Tab::Music) => badly(self.supcom.music.outcome.as_ref().map(|outcome| outcome.went())),
            Work::Supcom(Tab::Menus) => badly(self.supcom.menus.outcome.as_ref().map(|outcome| outcome.went())),
        }
    }

    /// The launcher's button on the taskbar follows what the player waits for (`crate::taskbar`),
    /// the window minimised or not.
    pub(super) fn follow_on_the_taskbar(&mut self, ctx: &egui::Context) {
        if self.capture.is_some() || self.film.is_some() { return; }
        let mut taskbar = std::mem::take(&mut self.taskbar);
        let told = taskbar.follow(&self.waited_for(), |work| self.came_to_nothing(work), self.in_front, self.game_running(), std::time::Instant::now());
        taskbar.show(told.bar);
        self.taskbar = taskbar;
        if told.call {
            log::debug!("all is done: the player is called");
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        if let Some(again) = told.again { ctx.request_repaint_after(again); }
    }

    /// The activities as chips in the footer (`ui`: the room between the save status and the
    /// copyright): a lamp and what is going on; a click opens its page. Those that do not fit are
    /// counted on a last chip.
    pub(super) fn activity_chips(&mut self, ui: &mut Ui) {
        let items = self.activities();
        if items.is_empty() { return; }
        let room = ui.available_width();
        let widths: Vec<f32> = items.iter().map(|item| chip_width(ui, item)).collect();
        let more_width = 44.0;
        let mut shown = 0;
        let mut used = 0.0;
        for (i, w) in widths.iter().enumerate() {
            let rest = if i + 1 < items.len() { more_width + 8.0 } else { 0.0 };
            if used + w + rest > room && shown > 0 { break; }
            used += w + 8.0;
            shown += 1;
        }
        ui.spacing_mut().item_spacing.x = 8.0;
        let hidden: Vec<String> = items[shown..].iter().map(|item| item.text.clone()).collect();
        for item in items.into_iter().take(shown) {
            // (Each with an id of its own: they come and go before one another.)
            let chip = egui::UiBuilder::new().id(egui::Id::new(("launcher_activity", item.page, item.update)));
            if ui.scope_builder(chip, |ui| activity_chip(ui, &item)).inner.clicked() {
                if item.update { self.push(Action::ShowUpdate); }
                else {
                    // As the rail opens it, shown from its top.
                    self.open_page(item.page);
                    self.reset_activity_scroll = true;
                }
            }
        }
        if !hidden.is_empty() {
            let (rect, response) = ui.allocate_exact_size(vec2(more_width, 24.0), egui::Sense::hover());
            let more = widgets::galley(ui, RichText::new(format!("+{}", hidden.len())).font(value(13.0)));
            ta_ui::metal::outlined(ui.painter(), rect.center() - more.size() / 2.0, more, STEEL);
            response.hover_tip(hidden.join("\n"));
        }
    }
}

/// What a chip needs across: its lamp and its words.
fn chip_width(ui: &Ui, item: &Activity) -> f32 {
    (CHIP_WORDS_AT + widgets::galley(ui, chip_words(&item.text)).size().x + 12.0).ceil()
}

/// Where a chip's words begin: past its frame and its lamp.
const CHIP_WORDS_AT: f32 = 22.0;

fn chip_words(words: &str) -> RichText {
    RichText::new(words).font(strong(11.5))
}

/// An activity's chip: a small button, a lamp in it that says how it stands, and its words.
fn activity_chip(ui: &mut Ui, item: &Activity) -> egui::Response {
    let width = chip_width(ui, item).min(ui.available_width().max(60.0));
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &item.text));
    if ui.is_rect_visible(rect) {
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
        let down = response.is_pointer_button_down_on();
        let painter = ui.painter();
        painter.add(ta_ui::metal::slab_slim(ui.ctx(), rect, ta_ui::metal::Slab::Plain, hot, down));
        let mut lamp = ta_ui::steel::Works::new(ui.ctx(), 0.74);
        lamp.one_lamp(Rect::from_center_size(pos2(rect.left() + 13.5, rect.center().y), vec2(5.0, 13.0)), 1.0, ta_ui::steel::Lamp::of(item.color));
        painter.add(lamp.done());
        let text = egui::WidgetText::from(chip_words(&item.text)).into_galley(ui, Some(egui::TextWrapMode::Truncate), (rect.width() - CHIP_WORDS_AT - 9.0).max(1.0), egui::TextStyle::Body);
        let center = pos2(rect.left() + CHIP_WORDS_AT + text.size().x / 2.0, rect.center().y);
        ta_ui::metal::slab_text(painter, center, text, CREAM.lerp_to_gamma(CREAM_BRIGHT, hot), down);
        widgets::focus_ring(ui, &response, rect);
    }
    response.hover_tip_ui(|ui| { ui.label(&item.text); ui.label(RichText::new(t("Open activity")).color(STEEL)); })
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A key of a keyboard as a button (the footer's F1): a small worn plate. `key` is not translated.
fn keycap(ui: &mut Ui, key: &str) -> egui::Response {
    let legend = widgets::galley(ui, RichText::new(key).font(strong(12.0)));
    let (rect, response) = ui.allocate_exact_size(vec2((legend.size().x + 14.0).max(30.0), 24.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), t("KEYBOARD SHORTCUTS")));
    if response.clicked() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button); }
    if ui.is_rect_visible(rect) {
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), ui.is_enabled() && (response.hovered() || response.has_focus()), 0.12);
        let down = response.is_pointer_button_down_on();
        let painter = ui.painter();
        painter.add(ta_ui::metal::slab(ui.ctx(), rect, ta_ui::metal::Slab::Plate, hot, down));
        ta_ui::metal::slab_text(painter, rect.center() - vec2(0.0, 0.5), legend, ta_ui::metal::Slab::Plate.text(hot), down);
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A gamepad's buttons in the launcher, as the shortcuts list shows them (`crate::pad`).
fn controller_rows() -> KeyRows {
    use caps::pad;
    vec![
        (either(pad(Pad::Cross), pad(Pad::LeftStick)), n("Move between controls")),
        (pad(Pad::Face('A')), n("Use the control with the focus")),
        (either(pad(Pad::Face('B')), pad(Pad::Start)), n("Go back, or close a dialog")),
        (either(pad(Pad::Bumper("LB")), pad(Pad::Bumper("RB"))), n("The previous or next page")),
        (pad(Pad::RightStick), n("Move the pointer (A then clicks)")),
        (either(pad(Pad::Trigger("LT")), pad(Pad::Trigger("RT"))), n("Scroll")),
        (pad(Pad::Face('X')), n("Open the chosen one's menu")),
        (pad(Pad::Face('Y')), n("Search mods, maps, skins or settings")),
        (pad(Pad::View), n("Open this list")),
    ]
}

/// How wide the shortcuts' list is when it shows in two columns (a window this much wider than
/// the room round a dialog shows it so).
const SHORTCUTS_TWO_COLUMNS: f32 = 860.0;

/// Rows of the shortcuts' list: what is pressed and what it does (translated as shown).
type KeyRows = Vec<(Ways, &'static str)>;

/// The pages' keys over the rest of the shortcuts' list, so many `across`: each page's, and its name after it.
fn page_caps(ui: &mut Ui, across: usize) {
    const HIGH: f32 = caps::HIGH + 8.0;
    widgets::card_title(ui, "PAGES");
    let ctx = ui.ctx().clone();
    let pages: Vec<(Ways, &str)> = super::PAGES.iter().enumerate().map(|(at, &page)| (chord(&ctx, Modifiers::COMMAND, &(at + 1).to_string()), t(page_label(page)))).collect();
    let keys = pages.iter().map(|(ways, _)| caps::width(ui, ways)).fold(0.0, f32::max) + 10.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), pages.len().div_ceil(across) as f32 * HIGH), egui::Sense::hover());
    let wide = rect.width() / across as f32;
    for (at, (ways, name)) in pages.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2((at % across) as f32 * wide, (at / across) as f32 * HIGH), vec2(wide, HIGH));
        let response = ui.interact(cell, ui.id().with(("page", at)), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}: {name}", caps::said(ways))));
        caps::paint(ui, ways, cell.min.x, cell.center().y);
        let words = widgets::fitted_galley(ui, |size| RichText::new(*name).font(strong(size)), 13.5, wide - keys - 8.0, 0.7);
        ta_ui::metal::embossed(ui.painter(), crate::library::screen::level_with(&words, cell.min.x + keys, cell.center().y), words, CREAM);
    }
}

/// Groups of the shortcuts' list down a column, each under its caption, a seam between two: what is pressed in a column
/// as wide as the widest of it.
fn shortcut_groups(ui: &mut Ui, groups: &[(&str, KeyRows)]) {
    let column = groups.iter().flat_map(|(_, rows)| rows.iter().map(|(ways, _)| caps::width(ui, ways))).fold(64.0, f32::max).ceil() + 14.0;
    ui.spacing_mut().item_spacing.y = 0.0;
    for (at, (caption, rows)) in groups.iter().enumerate() {
        if at > 0 { ta_ui::panel::rule(ui); }
        ui.add_space(2.0);
        widgets::card_title(ui, caption);
        for (ways, does) in rows { caps::row(ui, ways, t(does), column); }
        ui.add_space(6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    /// An update on offer has its chip in the footer, its panel on the Play page put away or not.
    #[test]
    fn an_update_on_offer_keeps_its_chip() {
        let (_, mut app, root) = scratch("offer");
        assert!(!app.activities().iter().any(|item| item.update));
        app.show("update");
        app.update_hidden = true;
        assert!(app.activities().iter().any(|item| item.update && item.text.contains("2.2.0")));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The taskbar's button has what the player set going and waits for: neither what waits for the
    /// game to close nor what came to nothing earlier. Once all of it has ended with another window
    /// in front, they are called: once, the window minimised or not.
    #[test]
    fn the_taskbar_has_what_the_player_waits_for() {
        use crate::supcom::Tab;
        let root = std::env::temp_dir().join(format!("ta_on_the_taskbar_{}", std::process::id()));
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]));
        app.skins.shutdown();
        assert_eq!(app.waited_for(), []);
        let mod_ = |key: &str| Work::Mod(key.into());
        app.installer.stages.insert("later".into(), Stage::Queued);
        app.installer.stages.insert("now".into(), Stage::Downloading { got: 40, total: 100, since: std::time::Instant::now() });
        app.installer.stages.insert("old".into(), Stage::Failed("the server did not answer".into()));
        app.installer.stages.insert("ready".into(), Stage::Waiting);
        let mut going = app.waited_for();
        going.sort_by_key(|(work, _)| format!("{work:?}"));
        assert_eq!(going, [(mod_("later"), Some(0.0)), (mod_("now"), Some(0.366))], "most of the way is the download");
        assert!(app.came_to_nothing(&mod_("old")) && !app.came_to_nothing(&mod_("ready")) && !app.came_to_nothing(&mod_("gone")));
        app.installer.stages.clear();

        app.show("updating");
        assert!(matches!(app.waited_for()[..], [(Work::Update, Some(share))] if share > 0.0 && share < 0.95), "{:?}", app.waited_for());
        assert!(!app.came_to_nothing(&Work::Update));
        app.show("update-failed");
        assert_eq!(app.waited_for(), []);
        assert!(app.came_to_nothing(&Work::Update));
        app.download = None;

        app.supcom.look.canned = Some(std::sync::Arc::new(|| (crate::supcom::Found::default(), Default::default())));
        app.supcom.pretend_importing(&[]);
        assert!(matches!(app.waited_for()[..], [(Work::Supcom(Tab::Maps), _)]));
        app.supcom.stop();
        let until = std::time::Instant::now() + crate::PATIENCE;
        while app.supcom.importing() && std::time::Instant::now() < until {
            app.supcom.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(app.waited_for(), []);
        app.supcom.outcome = Some(crate::supcom::Outcome { error: Some("no room on the disk".into()), ..Default::default() });
        assert!(app.came_to_nothing(&Work::Supcom(Tab::Maps)) && !app.came_to_nothing(&Work::Supcom(Tab::Music)));

        // The player elsewhere, an install begun and ended.
        app.in_front = false;
        let calls = |app: &mut LauncherApp| {
            let output = ctx.run_logic(&egui::RawInput::default(), |ctx| app.follow_on_the_taskbar(ctx));
            output.viewport_commands.values().flatten().filter(|command| matches!(command, egui::ViewportCommand::RequestUserAttention(_))).count()
        };
        app.installer.stages.insert("now".into(), Stage::Unpacking);
        let begun = std::time::Instant::now();
        while begun.elapsed().as_secs_f32() < 0.9 {
            assert_eq!(calls(&mut app), 0);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        app.installer.stages.insert("now".into(), Stage::Failed("it is damaged".into()));
        let ended = std::time::Instant::now();
        let mut called = 0;
        while ended.elapsed().as_secs_f32() < 1.2 {
            called += calls(&mut app);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(called, 1, "called once");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The keys are named as the computer's keyboard has them: Ctrl on Windows and Linux; on a Mac
    /// Cmd (or ⌘, where the fonts have it) and Option, never Ctrl. The shortcuts' list names them so.
    #[test]
    fn keys_are_named_as_the_computers_keyboard_has_them() {
        use egui::os::OperatingSystem;
        let root = std::env::temp_dir().join(format!("ta_shortcut_names_{}", std::process::id()));
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]));
        app.skins.shutdown();
        app.show_shortcuts = true;
        // (Every text a frame of the shortcuts' list painted.)
        let painted = |app: &mut LauncherApp| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.shortcuts_dialog(ui.ctx()));
            output.textures_delta.clear();
            fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
                match shape {
                    egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                    _ => {}
                }
            }
            let mut texts = Vec::new();
            output.shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut texts));
            texts
        };
        ctx.set_os(OperatingSystem::Windows);
        painted(&mut app);
        assert_eq!(page_shortcut(&ctx, Page::Mods), "Ctrl+2");
        assert_eq!(keys(&ctx, Modifiers::SHIFT, "F10"), "Shift+F10");
        // (Each key a cap of its own.)
        let texts = painted(&mut app);
        for cap in ["Ctrl", "1", "8", "F", "Tab", "Shift", "Enter", "Esc", "F5"] {
            assert!(texts.iter().any(|text| text == cap), "{cap}: {texts:?}");
        }
        assert_eq!(ta_ui::keys::caps(&ctx, Modifiers::COMMAND, "F"), ["Ctrl", "F"]);
        ctx.set_os(OperatingSystem::Mac);
        let mods = page_shortcut(&ctx, Page::Mods);
        assert!(mods == "Cmd+2" || mods == "⌘2", "{mods}");
        let option = keys(&ctx, Modifiers::ALT, "↑");
        assert!(option == "Option+↑" || option == "⌥↑", "{option}");
        let texts = painted(&mut app);
        assert!(!texts.iter().any(|text| text.contains("Ctrl")), "no Ctrl on a Mac: {texts:?}");
        let held = &ta_ui::keys::caps(&ctx, Modifiers::COMMAND, "F")[0];
        assert!((held == "Cmd" || held == "⌘") && texts.contains(held), "{held}: {texts:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// An update whose setup did not start (Windows' question answered no) is not shown as one
    /// under way: the footer says it failed until INSTALL NOW is pressed again.
    #[test]
    fn an_update_whose_setup_did_not_start_is_not_shown_as_updating() {
        let root = std::env::temp_dir().join(format!("ta_activity_update_{}", std::process::id()));
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]));
        app.skins.shutdown();
        let update = |app: &LauncherApp| app.activities().into_iter().find(|item| item.update);
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Ready(root.join("setup.exe"))));
        app.update_go = true;
        assert!(update(&app).is_none(), "it is under way: on the tray");
        app.update_go = false;
        app.update_error = Some("Windows' permission to install was not given".into());
        let refused = update(&app).expect("its chip");
        assert!(refused.color == RED && !refused.text.contains("9.9.9"), "{}", refused.text);
        app.download = None;
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A launcher in a scratch folder (the game not found).
    fn scratch(name: &str) -> (egui::Context, LauncherApp, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("ta_polish_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        // (The keys named as on Windows and Linux on every computer, Ctrl+2 rather than a Mac's
        // Cmd+2 or ⌘2, so that these tests say the same on a Mac: a test of a Mac's names sets
        // the system itself, as `keys_are_named_as_the_computers_keyboard_has_them` does.)
        ctx.set_os(egui::os::OperatingSystem::Windows);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]));
        app.skins.shutdown();
        (ctx, app, root)
    }

    /// A frame of the launcher at 1120×720 with `events`: every text it painted where it can be
    /// seen (clipped out, left out), and where.
    fn painted(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        painted_at(ctx, app, vec2(1120.0, 720.0), events)
    }

    /// [`painted`] in a window of `size`.
    fn painted_at(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        use eframe::App as _;
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        });
        output.textures_delta.clear();
        fn collect(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    if clip.intersects(rect) { out.push((text.galley.text().to_string(), rect)); }
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        output.shapes.iter().for_each(|clipped| collect(&clipped.shape, clipped.clip_rect, &mut texts));
        texts
    }

    fn key(key: egui::Key, modifiers: Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]
    }

    /// With the keys (or a pad) the footer says, beside F1, what the control with the focus is for,
    /// and why a disabled one is off: Tab stops on the benchmark's FULL RUN, off with the game
    /// missing, and the footer gives its reason. Once the mouse moves the footer says nothing of
    /// it: the pointer has its hints.
    #[test]
    fn the_footer_says_why_the_focused_control_is_off() {
        for size in [vec2(1120.0, 720.0), vec2(1280.0, 800.0), vec2(1920.0, 1080.0)] {
            let (ctx, mut app, root) = scratch("focus_hint");
            app.open_page(Page::Benchmark);
            let reason = "The original game is needed: see the Play page.";
            // (On the footer's row, beside F1: never wrapped under it, out of sight.)
            let beside_f1 = |texts: &[(String, Rect)]| {
                let f1 = texts.iter().find(|(text, rect)| text == "F1" && rect.min.y > size.y - 44.0).map(|(_, rect)| *rect);
                f1.is_some_and(|f1| texts.iter().any(|(text, rect)| text.contains(reason) && (rect.center().y - f1.center().y).abs() < 8.0
                    && rect.left() > f1.right() && rect.max.y <= size.y))
            };
            assert!(!beside_f1(&painted_at(&ctx, &mut app, size, Vec::new())), "nothing has the focus: no hint");
            let mut said = false;
            for _ in 0..80 {
                painted_at(&ctx, &mut app, size, key(egui::Key::Tab, Modifiers::NONE));
                // (The footer is drawn before the page: what the page's control says shows a frame on.)
                if beside_f1(&painted_at(&ctx, &mut app, size, Vec::new())) {
                    said = true;
                    break;
                }
            }
            assert!(said, "{size:?}: Tab reaches FULL RUN, and the footer says beside F1 why it is off");
            assert!(ctx.memory(|m| m.focused()).is_some(), "the disabled button has the focus (its stand-in)");
            let texts = painted_at(&ctx, &mut app, size, key(egui::Key::Enter, Modifiers::NONE));
            assert!(app.actions.is_empty() && app.benchmarks.running.is_none(), "Enter on it does nothing");
            assert!(beside_f1(&texts) || beside_f1(&painted_at(&ctx, &mut app, size, Vec::new())));
            painted_at(&ctx, &mut app, size, vec![egui::Event::PointerMoved(egui::pos2(560.0, 300.0))]);
            assert!(!beside_f1(&painted_at(&ctx, &mut app, size, Vec::new())), "the mouse in use: no hint in the footer");
            drop(app);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// A focused control with a hint of its own (an item of the rail, its key) has it said in the
    /// footer too, not only a disabled one's reason.
    #[test]
    fn the_footer_says_what_a_rail_item_is_for() {
        let (ctx, mut app, root) = scratch("rail_hint");
        app.open_page(Page::Benchmark);
        painted(&ctx, &mut app, Vec::new());
        let mut said = Vec::new();
        for _ in 0..30 {
            painted(&ctx, &mut app, key(egui::Key::Tab, Modifiers::NONE));
            let texts = painted(&ctx, &mut app, Vec::new());
            // (Its name before its key where that is set smaller on it, beside the lamps of the page shown.)
            said.extend(texts.into_iter().filter(|(text, rect)| text.contains("Ctrl+") && rect.min.y > 720.0 - 44.0).map(|(text, _)| text));
        }
        assert!(said.iter().any(|text| text == "Ctrl+2") && said.iter().any(|text| text.ends_with("Ctrl+7")), "the rail's keys said as Tab goes down it: {said:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What the keys do starts at one place down each column, clear of the widest of them. A window of the launcher's
    /// first size shows the pages four across, and under them the keyboard's keys and the controller's buttons side by
    /// side; a narrow one the pages two across, and a single list.
    #[test]
    fn the_shortcuts_stand_in_columns() {
        let (ctx, mut app, root) = scratch("shortcuts_column");
        app.show_shortcuts = true;
        for (size, two) in [(vec2(1120.0, 720.0), true), (vec2(880.0, 1500.0), false)] {
            // (High enough for the single list to be seen whole.)
            for _ in 0..3 { painted_at(&ctx, &mut app, size, Vec::new()); }
            let texts = painted_at(&ctx, &mut app, size, Vec::new());
            let find = |wanted: &str| texts.iter().find(|(text, _)| text == wanted).unwrap_or_else(|| panic!("{size:?}: {wanted:?} shown")).1;
            // (A key's cap is at the left of what it does, on its line.)
            let clear = |does: &str| {
                let words = find(does);
                let caps = texts.iter().filter(|(text, rect)| text.chars().count() <= 5 && (rect.center().y - words.center().y).abs() < 6.0 && rect.right() < words.left());
                assert!(caps.clone().all(|(_, rect)| rect.right() + 6.0 < words.left()), "{size:?}: {does}: {words:?}");
                assert!(caps.count() > 0, "{size:?}: a cap before {does}");
                words.left()
            };
            let keyboard = [clear("Search mods, maps, skins or settings"), clear("Move keyboard focus"), clear("Start the game from the Play page")];
            assert!(keyboard.iter().all(|left| (left - keyboard[0]).abs() < 0.5), "{size:?}: {keyboard:?}");
            let (scroll, back) = (clear("Scroll"), clear("Go back, or close a dialog"));
            assert!((scroll - back).abs() < 0.5, "{size:?}: {scroll} {back}");
            let (focus, first) = (find("Start the game from the Play page"), find("Move between controls"));
            assert_eq!(first.left() > focus.right(), two, "{size:?}: side by side, or one under the other: {focus:?} {first:?}");
            assert_eq!((first.center().y - focus.center().y).abs() < 6.0, two, "{size:?}: {focus:?} {first:?}");
            let (play, skins) = (find("Ctrl"), texts.iter().filter(|(text, _)| text == "4").map(|(_, rect)| *rect).next_back().expect("the fourth page's key"));
            assert_eq!((play.center().y - skins.center().y).abs() < 6.0, two, "{size:?}: the first four pages in a line");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Ctrl+F (a pad's Y) on a page with no search of its own opens the box for everything, the
    /// keys in it; on the libraries it is their own search's, and Ctrl+K opens the box there.
    #[test]
    fn ctrl_f_elsewhere_opens_the_one_search() {
        let (ctx, mut app, root) = scratch("find_anywhere");
        painted(&ctx, &mut app, Vec::new());
        painted(&ctx, &mut app, key(egui::Key::F, Modifiers::COMMAND));
        assert!(app.finder.open && app.page == Page::Play, "over the page it was asked for on");
        painted(&ctx, &mut app, Vec::new());
        assert!(ctx.text_edit_focused(), "the keys in the search");
        painted(&ctx, &mut app, key(egui::Key::Escape, Modifiers::NONE));
        painted(&ctx, &mut app, Vec::new());
        assert!(!app.finder.open);
        app.open_page(Page::Mods);
        painted(&ctx, &mut app, Vec::new());
        painted(&ctx, &mut app, key(egui::Key::F, Modifiers::COMMAND));
        assert!(!app.finder.open && app.page == Page::Mods, "the library's own search");
        painted(&ctx, &mut app, key(egui::Key::K, Modifiers::COMMAND));
        assert!(app.finder.open);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
