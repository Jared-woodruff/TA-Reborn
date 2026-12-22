//! The settings screen the game's options and the launcher share: the categories down the
//! side under a search over every setting, and each setting on a row of its own (its name
//! and what it does on the left, the control on the right). Changes are made to the
//! [`Config`] at once; the host applies what [`SettingsView::show`] says changed and saves.

use crate::tooltip::TooltipExt as _;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use egui::emath::TSTransform;
use egui::{
    Color32, CornerRadius, DragValue, Frame, Id, Key, Label, Margin, Modifiers, Response, RichText, ScrollArea, Sense, Shape,
    Slider, Stroke, TextEdit, Ui, UiBuilder, vec2,
};
use ta_config::{
    ArtStyle, Audio, CameraStyle, Config, Driving, Gameplay, Graphics, HealthBars, Keys, Launcher, MenuBackdrop, MenuTheme, OnPlay, OrderButton, Preset, Quality, RadialOpens,
    RangeOverlays, Reflections, SeasonalTheme, Soundtrack, TimeOfDay, UserMusic, WindowMode, limits,
};

use crate::i18n::{n, t, tf};
use crate::keys::{self, Capture, Caught};
use crate::metal;
use crate::theme::*;
use crate::widgets::{self, ActionButton, NavIcon, caption};

/// The settings' categories, in the order they are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Category {
    #[default]
    Gameplay,
    Controls,
    Interface,
    Accessibility,
    Graphics,
    Display,
    Sound,
    /// The launcher's own (shown in the launcher only).
    Launcher,
}

impl Category {
    pub const ALL: [Category; 8] =
        [Category::Gameplay, Category::Controls, Category::Interface, Category::Accessibility, Category::Graphics, Category::Display, Category::Sound, Category::Launcher];

    /// The categories shown: the launcher's own only in the launcher.
    pub fn shown(in_launcher: bool) -> impl Iterator<Item = Category> {
        Self::ALL.into_iter().filter(move |c| in_launcher || *c != Category::Launcher)
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Gameplay => n("GAMEPLAY"),
            Category::Controls => n("CONTROLS"),
            Category::Interface => n("INTERFACE"),
            Category::Accessibility => n("ACCESSIBILITY"),
            Category::Graphics => n("GRAPHICS"),
            Category::Display => n("DISPLAY"),
            Category::Sound => n("SOUND"),
            Category::Launcher => n("LAUNCHER"),
        }
    }

    /// What is in it, under its title.
    fn blurb(self) -> &'static str {
        match self {
            Category::Gameplay => n("Your name, new games' unit limit and speed, saving, the enemy's transmissions and the coach"),
            Category::Controls => n("Mouse buttons, scrolling, the gamepad and every key"),
            Category::Interface => n("Language, health bars, icons, the classic interface and the seasons"),
            Category::Accessibility => n("Readability, motion, flashes, cursors and message timing"),
            Category::Graphics => n("Detail, antialiasing, effects, lighting and the camera"),
            Category::Display => n("Resolution, window and frame rate"),
            Category::Sound => n("Volumes, units' replies, and how many sounds play at once"),
            Category::Launcher => n("When the game starts, the launcher's music and sounds, updates and its pointers"),
        }
    }

    fn icon(self) -> NavIcon {
        match self {
            Category::Gameplay => NavIcon::Gameplay,
            Category::Controls => NavIcon::Controls,
            Category::Interface => NavIcon::Interface,
            Category::Accessibility => NavIcon::Accessibility,
            Category::Graphics => NavIcon::Graphics,
            Category::Display => NavIcon::Display,
            Category::Sound => NavIcon::Sound,
            Category::Launcher => NavIcon::Play,
        }
    }
}

/// Where the settings are shown, and what they need from there.
pub struct Host<'a> {
    /// In the game changes take effect at once (antialiasing when it next starts); in the
    /// launcher, when the game next starts.
    pub in_game: bool,
    /// In the game: the antialiasing it started with.
    pub msaa_running: u32,
    /// In the game: whether it traces rays (the device was opened for it).
    pub ray_tracing_running: bool,
    /// The monitor's resolution, when known (offered among the resolutions).
    pub native: Option<(u32, u32)>,
    /// The kind of graphics the game draws on, when known: a level picked on integrated graphics
    /// fits its render scale to the picture's pixels ([`ta_config::Graphics::fit_render_scale`]).
    pub gpu_kind: Option<ta_config::GpuKind>,
    /// Interface languages, (code, name), and the folders their files are in.
    pub languages: &'a [(String, String)],
    pub language_dirs: &'a [PathBuf],
    /// The height the list of settings scrolls in; None: as tall as it needs to be.
    pub height: Option<f32>,
    /// In the launcher: some of its features are still being tried out (its
    /// `experimental::Feature::ALL`), so LAUNCHER shows ENABLE EXPERIMENTAL FEATURES.
    pub experimental: bool,
    /// The soundtracks installed and on beside TA's music, by name (as their lists give them):
    /// Supreme Commander: Forged Alliance's (its music mod, made from the player's own copy), a
    /// mod's. SOUNDTRACK offers them.
    pub soundtracks: &'a [String],
    /// Supreme Commander: Forged Alliance's look for the menus is installed and on (its mod, made
    /// from the player's own copy): MENU THEME offers it.
    pub fa_menus: bool,
    /// In the launcher: OPTIMISE FOR THIS PC at the top of GRAPHICS, the latest benchmark's
    /// recommendation for this computer (the game, which runs no benchmark, has none).
    pub optimise: Option<crate::benchmark::Optimise<'a>>,
    /// The displays connected (the name the system gives each, as COMPANION DISPLAY keeps it, and
    /// how it is shown), where they are known: the game's; the launcher knows none.
    pub displays: &'a [(String, String)],
}

/// What changed, for the host to apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Volumes and voices.
    pub audio: bool,
    /// Graphics options (effects, shadows, lighting...).
    pub graphics: bool,
    /// The window: its size and mode, vertical sync, the frame rate limit.
    pub display: bool,
    /// Modern or classic camera.
    pub camera: bool,
    /// What OPTIMISE FOR THIS PC asked for: the host applies the recommendation, puts the
    /// settings back, runs the benchmark or shows its report.
    pub optimise: Option<crate::benchmark::Optimised>,
}

/// Width of the categories' column, at least; wider, up to SIDEBAR_MOST, for a name that would
/// be shrunk to fit (a language's long word: BARRIEREFREIHEIT), where the list keeps LIST_LEAST
/// beside it ([`SettingsView::sidebar_width`]).
const SIDEBAR: f32 = 204.0;
const SIDEBAR_MOST: f32 = 256.0;
const LIST_LEAST: f32 = 560.0;
/// How tall a list's head is taken to be beside the categories: a title and its line of text,
/// and the room under them (the list's column is the list's height and this).
const HEAD: f32 = 72.0;
/// The categories' column for names the longest of which is `longest` wide at full size, beside a
/// list in what is left of `room` ([`SettingsView::sidebar_width`]).
fn sidebar_width(longest: f32, room: f32) -> f32 {
    (longest.ceil() + 72.0).clamp(SIDEBAR, SIDEBAR_MOST).min(room - space::XXL - LIST_LEAST).max(SIDEBAR)
}
/// Below this width categories become a selector above the settings. Hosts then scroll the
/// complete page, so increasing the UI scale never leaves a fixed sidebar over the controls.
pub fn compact(width: f32) -> bool {
    width < 760.0
}
/// How long the list takes to come in after the category or the search changes.
const SWITCH_TIME: f32 = 0.2;

/// The settings screen's own state: the category shown, the search, a key being changed.
#[derive(Default)]
pub struct SettingsView {
    category: Category,
    search: String,
    /// The wait for an action's new key, and the frame that last showed it: it ends with the page
    /// left, or its row gone from it.
    waiting: Option<Capture>,
    waiting_shown: Option<u64>,
    /// Editing a resolution of one's own.
    custom_resolution: bool,
    /// "Restore defaults" clicked once, for this category.
    confirm_reset: Option<Category>,
    /// When the list last changed (the category or the search), for its entrance.
    switched_at: f64,
    /// The search box had the keyboard last frame (Escape then empties it).
    search_focused: bool,
    /// Shown in the launcher (its own category with the rest).
    in_launcher: bool,
    /// RESTORE DEFAULT KEYS was clicked once (a second click confirms).
    confirm_keys: bool,
    /// The other commanders' names on this device (the launcher's): a name one of them has is
    /// said at once to be one the profile cannot take.
    taken_names: Vec<String>,
    /// Places outside the settings the search finds too, as the host gives them each frame
    /// ([`SettingsView::set_found`]: the launcher's pages, and its mods, maps and skins by name),
    /// listed over the settings that match; and the one clicked, for the host to go to
    /// ([`SettingsView::take_found`]). The game gives none.
    found: Vec<Found>,
    found_clicked: Option<usize>,
    /// What OPTIMISE FOR THIS PC asked for this frame, for [`Changes::optimise`].
    optimised: Option<crate::benchmark::Optimised>,
}

/// A place outside the settings that a search finds ([`SettingsView::set_found`]): what it is
/// (`kind`, translated where it is shown: "PAGE", "MAP"...), its name as shown, and more about it
/// (a map's source; may be empty).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
}

impl SettingsView {
    /// The category shown.
    pub fn category(&self) -> Category {
        self.category
    }

    /// The names of this device's other commanders, which the player's name cannot be.
    pub fn set_taken_names(&mut self, names: Vec<String>) {
        self.taken_names = names;
    }

    /// Shows a category (e.g. Controls from the controls reference), without a search.
    pub fn open(&mut self, category: Category) {
        self.category = category;
        self.search.clear();
        self.waiting = None;
        self.confirm_reset = None;
    }

    /// Searches for `text` (captures).
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    /// What is searched for, as typed (trimmed; empty: no search).
    pub fn search_text(&self) -> &str {
        self.search.trim()
    }

    /// Places outside the settings the search finds too, listed over the settings that match, a
    /// click away ([`SettingsView::take_found`]); given each frame (none: as the game has it).
    pub fn set_found(&mut self, found: Vec<Found>) {
        self.found = found;
    }

    /// The place of those given ([`SettingsView::set_found`]) the player clicked, once.
    pub fn take_found(&mut self) -> Option<usize> {
        self.found_clicked.take()
    }

    /// Puts the keys in the search box (a host's Ctrl+F from elsewhere: the search is laid out
    /// in the frame to come).
    pub fn focus_search(ctx: &egui::Context) {
        ctx.memory_mut(|m| m.request_focus(search_id()));
    }

    /// A key is awaited for an action: the keyboard is the settings' until it comes.
    pub fn capturing(&self) -> bool {
        self.waiting.is_some()
    }

    /// Awaits a key for `action`.
    pub fn capture(&mut self, action: &'static str) {
        self.waiting = Some(Capture::new(action));
        self.waiting_shown = None;
    }

    /// Draws the screen; returns what changed.
    pub fn show(&mut self, ui: &mut Ui, config: &mut Config, host: &Host) -> Changes {
        let before = config.clone();
        self.in_launcher = !host.in_game;
        if host.in_game && self.category == Category::Launcher {
            self.category = Category::default();
        }
        let frame = ui.ctx().cumulative_frame_nr();
        if self.waiting_shown.is_some_and(|shown| shown + 1 < frame) {
            self.waiting = None;
        }
        self.keyboard(ui, &mut config.keys);
        let gap = ui.spacing().item_spacing.x;
        if compact(ui.available_width()) {
            self.compact_navigation(ui);
            ui.add_space(space::L);
            self.list(ui, config, host, None);
            if !self.searching() {
                ui.add_space(space::L);
                self.restore_controls(ui, config, ui.available_width());
            }
        } else {
            let side_width = self.sidebar_width(ui);
            let row = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let side = self.sidebar(ui, config, host.height.map(|height| height + HEAD), side_width);
                ui.add_space(space::XXL);
                ui.vertical(|ui| {
                    // (The controls in a row keep their gaps.)
                    ui.spacing_mut().item_spacing.x = gap;
                    self.list(ui, config, host, Some(side))
                });
            });
            // A seam between the categories and the list.
            let rect = row.response.rect;
            let x = rect.min.x + side_width + space::XXL / 2.0;
            ui.painter().vline(x - 0.5, rect.y_range(), Stroke::new(1.0, Color32::from_black_alpha(150)));
            ui.painter().vline(x + 0.5, rect.y_range(), Stroke::new(1.0, Color32::from_white_alpha(14)));
        }
        if self.waiting_shown != Some(frame) {
            self.waiting = None;
        }
        let (g0, g1) = (&before.graphics, &config.graphics);
        Changes {
            audio: before.audio != config.audio,
            graphics: g0 != g1,
            display: (g0.width, g0.height, g0.window_mode, g0.vsync, g0.fps_limit) != (g1.width, g1.height, g1.window_mode, g1.vsync, g1.fps_limit),
            camera: g0.camera != g1.camera,
            optimise: self.optimised.take(),
        }
    }

    /// Keys before anything is drawn: the key awaited for an action (Escape cancels), Escape
    /// in the search box (it empties the search and does no more), Ctrl+F (search).
    fn keyboard(&mut self, ui: &mut Ui, keys: &mut Keys) {
        let ctx = ui.ctx().clone();
        if !ui.is_enabled() || !ctx.memory(|memory| memory.is_above_modal_layer(ui.layer_id())) { return; }
        if let Some(waiting) = self.waiting.as_mut()
            && let Some(caught) = ctx.input_mut(|i| waiting.poll(i))
        {
            if let Caught::Binding(binding) = caught {
                keys.set(waiting.action, &binding);
            }
            self.waiting = None;
        }
        if self.search_focused && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.search.clear();
            self.switched(&ctx);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(search_id()));
        }
    }

    fn switched(&mut self, ctx: &egui::Context) {
        self.switched_at = ctx.input(|i| i.time);
        self.confirm_reset = None;
    }

    fn searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    fn compact_navigation(&mut self, ui: &mut Ui) {
        let search = widgets::search_field(ui, &mut self.search, t("Search settings  (Ctrl+F)"), ui.available_width(), Some(search_id()));
        if search.changed() {
            self.switched(ui.ctx());
        }
        self.search_focused = search.has_focus();
        let mut category = self.category;
        egui::ComboBox::from_id_salt("ta_ui::settings::category")
            .selected_text(t(category.label()))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for choice in Category::shown(self.in_launcher) {
                    if ui.selectable_value(&mut category, choice, t(choice.label())).clicked() {
                        self.open(choice);
                        self.switched(ui.ctx());
                    }
                }
            });
    }

    /// The search box, the categories, and restoring the shown category's defaults; the
    /// categories closer together when the list is short (a small window), so that the column
    /// is no taller than the list beside it.
    /// The categories beside the list, and its RESTORE DEFAULTS, fitted to `column` (the list's
    /// column, head and all): how tall they came out.
    fn sidebar(&mut self, ui: &mut Ui, config: &mut Config, column: Option<f32>, width: f32) -> f32 {
        let count = Category::shown(self.in_launcher).count() as f32;
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 4.0;
            let top = ui.cursor().min.y;
            let search = widgets::search_field(ui, &mut self.search, t("Search settings  (Ctrl+F)"), width, Some(search_id()));
            if search.changed() {
                self.switched(ui.ctx());
            }
            self.search_focused = search.has_focus();
            ui.add_space(10.0);
            // (The categories share what the search box and RESTORE DEFAULTS, 18 under them and
            // 30 high, leave of the column.)
            let above = ui.cursor().min.y - top;
            let item = column.map_or(widgets::NAV_ITEM_HEIGHT, |c| ((c - above - 18.0 - 30.0) / count - 4.0).clamp(30.0, widgets::NAV_ITEM_HEIGHT));
            let mut chosen = None;
            for category in Category::shown(self.in_launcher) {
                let selected = !self.searching() && self.category == category;
                let item = widgets::nav_item_sized(ui, category.icon(), category.label(), None, selected, item);
                if selected {
                    chosen = Some(item.rect);
                    crate::pad::main_control(&item);
                }
                if item.clicked() && !selected {
                    self.open(category);
                    self.switched(ui.ctx());
                }
            }
            if let Some(at) = chosen {
                widgets::nav_marker(ui, "categories", at);
            }
            if self.searching() {
                // (RESTORE DEFAULTS' room kept, for no category's: the column as tall in the
                // search as beside a category.)
                ui.add_space(18.0 + 30.0);
                return;
            }
            ui.add_space(18.0);
            self.restore_controls(ui, config, width);
        })
        .response
        .rect
        .height()
    }

    /// How wide the categories' column is: [`SIDEBAR`], or as wide as the longest name needs at
    /// its full size ([`widgets::nav_item`]'s: 15 points, its name 60 in and 12 from the edge) up
    /// to [`SIDEBAR_MOST`], as long as the list keeps [`LIST_LEAST`] beside it.
    fn sidebar_width(&self, ui: &Ui) -> f32 {
        let longest = Category::shown(self.in_launcher)
            .map(|category| widgets::galley(ui, RichText::new(t(category.label())).font(strong(15.0)).extra_letter_spacing(crate::i18n::tracking(1.8))).size().x)
            .fold(0.0, f32::max);
        sidebar_width(longest, ui.available_width())
    }

    fn restore_controls(&mut self, ui: &mut Ui, config: &mut Config, width: f32) {
        let category = self.category;
        if self.confirm_reset == Some(category) {
            let kept = match category {
                Category::Gameplay => t("Your name is kept."),
                Category::Interface => t("The language is kept."),
                _ => "",
            };
            ui.add(Label::new(RichText::new(tf("Restore every {category} setting to its default?", &[("category", &t(category.label()))])).font(body(12.5)).color(TEXT)).wrap());
            if !kept.is_empty() {
                ui.label(RichText::new(kept).font(body(12.0)).color(STEEL_DIM));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui.add(ActionButton::danger("RESTORE")).clicked() {
                    restore(category, config);
                    self.waiting = None;
                    self.confirm_reset = None;
                }
                if ui.add(ActionButton::secondary("KEEP")).clicked() {
                    self.confirm_reset = None;
                }
            });
        } else if ui.add(ActionButton::secondary("RESTORE DEFAULTS").size(width, 30.0)).hover_tip(t("This category's settings back to how they came")).clicked() {
            self.confirm_reset = Some(category);
        }
    }

    /// The shown category's title and its settings, or the search's results; beside the
    /// categories (`side`: how tall they came out), the list's foot level with theirs.
    fn list(&mut self, ui: &mut Ui, config: &mut Config, host: &Host, side: Option<f32>) {
        let top = ui.cursor().min.y;
        let searching = self.searching();
        if searching {
            metal::embossed_label(ui, RichText::new(t("SEARCH")).font(display(24.0)).extra_letter_spacing(crate::i18n::tracking(1.4)), TEXT_BRIGHT);
            ui.label(RichText::new(tf("Settings about “{text}”", &[("text", &self.search.trim())])).font(body(13.0)).color(STEEL));
        } else if !compact(ui.available_width()) {
            metal::embossed_label(ui, RichText::new(t(self.category.label())).font(display(24.0)).extra_letter_spacing(crate::i18n::tracking(1.4)), TEXT_BRIGHT);
            ui.label(RichText::new(t(self.category.blurb())).font(body(13.0)).color(STEEL));
        }
        if searching || !compact(ui.available_width()) {
            ui.add_space(space::M);
        }
        // The list comes in (fades, rises) whenever it changes.
        let now = ui.input(|i| i.time);
        let t = if crate::motion::reduced(ui.ctx()) { 1.0 } else { (((now - self.switched_at) as f32) / SWITCH_TIME).clamp(0.0, 1.0) };
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let t = egui::emath::easing::cubic_out(t);
        // (Each category keeps its own scroll position.)
        let list_id = ("ta_ui::settings::list", self.category, searching);
        let mut draw = |ui: &mut Ui| {
            ui.multiply_opacity(t);
            ui.with_visual_transform(TSTransform::from_translation(vec2(0.0, 10.0 * (1.0 - t))), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.rows(ui, config, host);
            });
        };
        match host.height {
            Some(height) => {
                // Beside the categories, the list takes what its head leaves of the column (`height`
                // under a head of HEAD), its foot level with theirs: the column one height whatever
                // its head is (a category's title and line of text, the search's, none where the
                // column is too narrow for them), as a view switches and as it is shown.
                let head = ui.cursor().min.y - top;
                let height = side.map_or(height, |side| (height + HEAD).max(side) - head);
                let area = ScrollArea::vertical().id_salt(list_id).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
                crate::scroll::show(ui, area, crate::scroll::Behind::Plate, draw);
            }
            None => draw(ui),
        }
    }

    /// The rows of the shown category, or of every category matching the search.
    fn rows(&mut self, ui: &mut Ui, config: &mut Config, host: &Host) {
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(str::to_owned).collect();
        // Every slider's value in a box of one width, wide enough for the widest value.
        let value_box = widgets::value_box_width(ui, &[t("Unlimited"), "480 fps", "20000", "100%", "0.00×"]).min(control_width(ui.available_width() - 24.0) * 0.4);
        let mut rows = Rows { words, pending: None, shown: 0, jump: None, value_box, lead: false, keys: config.keys.clone() };
        // What the host found elsewhere first: a page, a mod, a map is what a name is looked for as.
        let elsewhere = rows.searching() && !self.found.is_empty();
        if elsewhere && let Some(clicked) = found_links(ui, &self.found) {
            self.found_clicked = Some(clicked);
        }
        rows.lead = elsewhere;
        let categories: Vec<Category> = if rows.searching() { Category::shown(!host.in_game).collect() } else { vec![self.category] };
        let graphics_before = config.graphics.clone();
        let mut level_picked = false;
        for category in categories {
            rows.begin(category);
            match category {
                Category::Gameplay => gameplay(ui, &mut rows, &mut config.gameplay, &self.taken_names),
                Category::Controls => self.controls(ui, &mut rows, &mut config.gameplay, &mut config.keys),
                Category::Interface => interface(ui, &mut rows, &mut config.gameplay, &mut config.launcher, host),
                Category::Accessibility => accessibility(ui, &mut rows, &mut config.gameplay),
                Category::Graphics => {
                    // (The launcher's OPTIMISE FOR THIS PC first: the benchmark's settings for
                    // this computer, which its host applies or puts back.)
                    if let Some(optimise) = &host.optimise
                        && rows.show(ui, &[n("OPTIMISE FOR THIS PC"), n("benchmark recommended settings performance frames fps speed this computer optimize quick run apply undo")])
                    {
                        ui.add_space(space::S);
                        self.optimised = crate::benchmark::optimise_card(ui, optimise, &config.graphics, config.gameplay.unit_limit).or(self.optimised);
                        ui.add_space(space::M);
                    }
                    level_picked = graphics(ui, &mut rows, &mut config.graphics, host);
                }
                Category::Display => self.display(ui, &mut rows, &mut config.graphics, host),
                Category::Sound => sound(ui, &mut rows, &mut config.audio, host.soundtracks),
                Category::Launcher => launcher(ui, &mut rows, &mut config.launcher, &mut config.audio, &mut config.updates, host.experimental),
            }
        }
        // No setting found: said so, under what was found elsewhere if anything was (a look among
        // the maps, offered for any word, is not a match).
        if rows.searching() && rows.shown == 0 {
            ui.add_space(if elsewhere { space::S } else { space::XL });
            let words = if elsewhere { t("No setting matches. Try another word, or pick a category.") } else { t("Nothing matches. Try another word, or pick a category.") };
            ui.add(Label::new(RichText::new(words).font(body(13.5)).color(STEEL)).wrap());
        }
        if let Some(category) = rows.jump {
            self.open(category);
            self.switched(ui.ctx());
        }
        // An option of the graphics level set on its own makes the level Custom (or the one
        // the options now match).
        if !level_picked && config.graphics.level_options_differ(&graphics_before) {
            config.graphics.preset = config.graphics.matching_preset();
        }
    }

    fn controls(&mut self, ui: &mut Ui, rows: &mut Rows, p: &mut Gameplay, keys: &mut Keys) {
        let orders = match p.order_button {
            OrderButton::Right => n("The left button selects; the right one moves, attacks, repairs and more, by what is under the cursor"),
            OrderButton::Left => n("TA's original: the left button selects and gives orders; the right one clears the selection"),
        };
        setting_row(ui, rows, "GIVE ORDERS WITH", orders, "mouse button click swap left right move attack classic original", |ui| {
            widgets::segmented_fill(ui, &mut p.order_button, &[(OrderButton::Right, "RIGHT BUTTON"), (OrderButton::Left, "LEFT BUTTON")]);
        });
        toggle_row(ui, rows, "RADIAL MENU", "A ring of a unit's orders round the pointer, opened on one of your units by the right button (as set below), its own key ({radial_menu}) or a controller's B. Off: the buttons keep their other uses.", "right middle click hold unit context menu orders ring pie radial controller gamepad", &mut p.radial_menu);
        let opens = match (p.radial_opens, p.order_button) {
            (RadialOpens::ClickOrHold, OrderButton::Right) => n("A right-click on one of your units opens it where it would give no order: with nothing selected, or on a selected unit. Holding the button on the unit opens it at any time."),
            (RadialOpens::ClickOrHold, OrderButton::Left) => n("A right-click on one of your units opens it (elsewhere it clears the selection), and so does holding the button on the unit."),
            (RadialOpens::Hold, OrderButton::Right) => n("The right button opens it only when held on one of your units: a right-click always gives its order."),
            (RadialOpens::Hold, OrderButton::Left) => n("The right button opens it only when held on one of your units: a right-click always clears the selection, as in TA."),
        };
        setting_row(ui, rows, "RADIAL MENU OPENS WITH", opens, "radial ring pie context menu right click hold long press open", |ui| {
            ui.add_enabled_ui(p.radial_menu, |ui| {
                widgets::segmented_fill(ui, &mut p.radial_opens, &[(RadialOpens::ClickOrHold, n("CLICK OR HOLD")), (RadialOpens::Hold, n("HOLD ONLY"))]);
            });
        });
        let value_box = rows.value_box;
        setting_row(ui, rows, "SCROLL SPEED", "How fast the scroll keys and the screen edges move the view", "camera pan move screen", |ui| {
            widgets::value_slider(ui, Slider::new(&mut p.scroll_speed, limits::SCROLL_SPEED).step_by(0.05).custom_formatter(|v, _| format!("{v:.2}×")).custom_parser(times), value_box);
        });
        toggle_row(ui, rows, "EDGE SCROLLING", "Scroll the map when the cursor touches the edge of the screen", "camera pan mouse border", &mut p.edge_scroll);
        toggle_row(ui, rows, "GAMEPAD", "Play with a controller (the Steam Deck's included): sticks scroll and aim, A and B click. Read when the game starts.", "controller joystick xbox steam deck", &mut p.gamepad);

        rows.group(ui, n("RIDING IN A UNIT"));
        let driving = match p.driving {
            Driving::WhereYouLook => n("A unit you took control of ({ride_control}) goes where you look: {ride_forward} ahead, {ride_left} and {ride_right} to either side, {ride_back} back, the unit turning itself that way. Walkers face where you look standing too."),
            Driving::Tank => n("A unit you took control of ({ride_control}) drives like a tank: {ride_forward} and {ride_back} along its hull, {ride_left} and {ride_right} turn it, and the mouse aims its guns alone."),
        };
        setting_row(ui, rows, "DRIVING", driving, "first person perspective drive driving control steer keys wasd mouse look tank hull", |ui| {
            widgets::segmented_fill(ui, &mut p.driving, &[(Driving::WhereYouLook, n("WHERE YOU LOOK")), (Driving::Tank, n("TANK CONTROLS"))]);
        });
        setting_row(ui, rows, "LOOK SENSITIVITY", "How fast the mouse turns the view when you ride in a unit", "first person perspective mouse look aim turn speed sensitivity", |ui| {
            widgets::value_slider(ui, Slider::new(&mut p.look_sensitivity, limits::LOOK_SENSITIVITY).step_by(0.05).custom_formatter(|v, _| format!("{v:.2}×")).custom_parser(times), value_box);
        });
        toggle_row(ui, rows, "INVERT LOOK", "In a unit, pushing the mouse or a controller's right stick forward looks down", "first person perspective mouse look aim invert flip vertical y axis", &mut p.invert_look);

        self.key_rows(ui, rows, keys);
    }

    /// The keys, by kind: each action on a row with its key, which a click there waits to be
    /// pressed anew, and marks to take the key away and to give back the one it began with.
    fn key_rows(&mut self, ui: &mut Ui, rows: &mut Rows, keys: &mut Keys) {
        rows.group(ui, n("KEYS"));
        if !rows.searching() {
            ui.label(RichText::new(t("Click a key, then press the new one, alone or with Ctrl, Alt or Shift: a key, or the mouse's middle button or one at its side. Esc cancels.")).font(body(12.5)).color(STEEL_DIM));
        }
        let clashes = keys.conflicts();
        for group in Keys::GROUPS {
            if !rows.searching() {
                ui.add_space(12.0);
                ui.label(caption(group.title).color(AMBER));
                ui.add_space(2.0);
            }
            for action in group.actions {
                let &(id, what, own) = action;
                let (bound, name) = (keys.get(id).to_string(), keys::what(action));
                let english = Keys::number(id).map_or_else(|| what.to_string(), |number| what.replace("{n}", &number.to_string()));
                if !rows.show_as(ui, || [&english, &name, &bound, &keys::shown(&bound), group.title, t(group.title), "key keys shortcut hotkey bind rebind", t("KEYS")].join(" ")) {
                    continue;
                }
                let waiting = self.waiting.as_ref().filter(|waiting| waiting.action == id).map(Capture::held);
                // (Found by a search, an action is out of its group: its row says which.)
                let hint = if rows.searching() { group.title } else { "" };
                row_with(ui, RichText::new(name).font(body(13.0)).color(TEXT), hint, 5, |ui| {
                    ui.horizontal(|ui| {
                        const MARK: f32 = 24.0;
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let room = ui.available_width() - 2.0 * (MARK + 4.0);
                        let button = widgets::key_binding(ui, &bound, waiting.as_deref(), room.min(190.0), room);
                        if waiting.is_some() {
                            self.waiting_shown = Some(ui.ctx().cumulative_frame_nr());
                        }
                        if button.clicked() {
                            if waiting.is_some() {
                                self.waiting = None;
                            } else {
                                self.capture(id);
                                self.waiting_shown = Some(ui.ctx().cumulative_frame_nr());
                            }
                            // Space or Enter must not "click" the button again while it has focus.
                            button.surrender_focus();
                        }
                        let mut given = |mark: egui::Response, binding: &str| {
                            if mark.clicked() {
                                keys.set(id, binding);
                                self.waiting.take_if(|waiting| waiting.action == id);
                                // (The mark may go with the key: the keyboard's focus stays in the row.)
                                if mark.has_focus() {
                                    button.request_focus();
                                }
                            }
                        };
                        if bound.is_empty() {
                            ui.add_space(MARK + 4.0);
                        } else {
                            given(widgets::mark_button(ui, widgets::Glyph::Close, MARK, t("Leave it without a key")), "");
                        }
                        if bound != own {
                            given(widgets::mark_button(ui, widgets::Glyph::Undo, MARK, &tf("Back to the default: {key}", &[("key", &keys::shown(own))])), own);
                        }
                    });
                    if let Some(others) = clashes.get(id) {
                        let others = others.iter().map(|action| keys::what(action)).collect::<Vec<_>>().join(" · ");
                        ui.label(RichText::new(tf("also: {actions}", &[("actions", &others)])).font(body(12.0)).color(AMBER));
                    }
                });
            }
        }
        if !rows.searching() && !keys.bindings.is_empty() {
            ui.add_space(10.0);
            let armed = self.confirm_keys;
            let label = if armed { n("REALLY RESTORE DEFAULT KEYS?") } else { n("RESTORE DEFAULT KEYS") };
            let button = if armed { ActionButton::danger(label) } else { ActionButton::secondary(label) };
            if ui.add(button).on_hover_text(t("Every key you changed goes back to TA's own")).clicked() {
                if armed {
                    keys.bindings.clear();
                    self.waiting = None;
                }
                self.confirm_keys = !armed;
            }
        }
    }

    fn display(&mut self, ui: &mut Ui, rows: &mut Rows, g: &mut Graphics, host: &Host) {
        let hint = if host.in_game { n("The window's size (full screen uses the screen's own)") } else { "" };
        setting_row(ui, rows, "RESOLUTION", hint, "size window pixels width height 1080p 1440p 4k", |ui| {
            resolution(ui, g, &mut self.custom_resolution, host.native);
        });
        setting_row(ui, rows, "WINDOW MODE", "", "fullscreen full screen borderless windowed", |ui| {
            widgets::segmented_fill(ui, &mut g.window_mode, &[(WindowMode::Windowed, "WINDOWED"), (WindowMode::Borderless, "BORDERLESS"), (WindowMode::Fullscreen, "FULLSCREEN")]);
        });
        toggle_row(ui, rows, "VERTICAL SYNC", "Smooth, tear-free frames at the display's refresh rate", "vsync tearing fps refresh", &mut g.vsync);
        let limit = if g.vsync { n("Only used while vertical sync is off") } else { n("Fewer frames keep a laptop cooler and quieter") };
        let value_box = rows.value_box;
        setting_row(ui, rows, "FRAME RATE LIMIT", limit, "fps cap frames per second", |ui| {
            // Unlimited is the notch past the highest cap, at the right: more to the right is
            // more frames. (0, unlimited, as the settings keep it.)
            const STEP: f64 = 10.0;
            let top = *limits::FPS_LIMIT.end() as f64;
            let unlimited = top + STEP;
            let fps = &mut g.fps_limit;
            let slider = Slider::from_get_set(STEP..=unlimited, move |v| {
                if let Some(v) = v {
                    *fps = if v > top { 0 } else { v as u32 };
                }
                if *fps == 0 { unlimited } else { *fps as f64 }
            })
            .step_by(STEP)
            .custom_formatter(move |v, _| if v > top { t("Unlimited").to_string() } else { format!("{v:.0} fps") })
            .custom_parser(move |text| {
                let text = text.trim().to_ascii_lowercase();
                if text.starts_with("unl") || text == "0" { Some(unlimited) } else { text.trim_end_matches("fps").trim().parse().ok() }
            });
            ui.add_enabled_ui(!g.vsync, |ui| widgets::value_slider(ui, slider, value_box));
        });
        toggle_row(ui, rows, "FRAME RATE COUNTER", "Frames a second, and how long each frame takes, in the corner of the battlefield", "fps counter performance frames per second overlay show", &mut g.show_frame_rate);
        toggle_row(ui, rows, "SAVE POWER IN THE BACKGROUND", "With another window in front, the game draws 30 frames a second", "background power battery unfocused alt-tab fps frame rate", &mut g.save_power_in_background);
    }
}

fn search_id() -> Id {
    Id::new("ta_ui::settings::search")
}

/// The rows being drawn: every row of the category, or with a search those that match it,
/// under the heading of their category.
struct Rows {
    /// The search, in lower-case words; empty: no search.
    words: Vec<String>,
    /// The width of every slider's value box.
    value_box: f32,
    /// Searching: the category whose heading is due before its first row that matches.
    pending: Option<Category>,
    /// Rows shown (settings: not what was found elsewhere).
    shown: usize,
    /// A category heading clicked: open that category.
    jump: Option<Category>,
    /// Something is listed over the first category's heading (what was found elsewhere): that
    /// heading is set apart from it as the others are from the rows over them.
    lead: bool,
    /// The player's keys, for the descriptions that name one.
    keys: Keys,
}

impl Rows {
    fn searching(&self) -> bool {
        !self.words.is_empty()
    }

    fn begin(&mut self, category: Category) {
        if self.searching() {
            self.pending = Some(category);
        }
    }

    /// Whether a row with these texts (English, looked up translated too) shows; the first
    /// found in a category brings its heading.
    fn show(&mut self, ui: &mut Ui, texts: &[&str]) -> bool {
        self.show_as(ui, || texts.iter().flat_map(|s| [s, t(s)]).collect::<Vec<_>>().join(" "))
    }

    /// [`Rows::show`] for a row with `texts`, in every language it is looked up in.
    fn show_as(&mut self, ui: &mut Ui, texts: impl FnOnce() -> String) -> bool {
        if self.searching() {
            let hay = texts().to_lowercase();
            if !self.words.iter().all(|w| hay.contains(w.as_str())) {
                return false;
            }
            if let Some(category) = self.pending.take()
                && search_heading(ui, category, self.shown == 0 && !self.lead)
            {
                self.jump = Some(category);
            }
        }
        self.shown += 1;
        true
    }

    /// A heading within a category (not while searching).
    fn group(&self, ui: &mut Ui, title: &str) {
        if !self.searching() {
            ui.add_space(18.0);
            widgets::card_title(ui, title);
        }
    }
}

/// A category's heading among search results: clicking it opens the category.
fn search_heading(ui: &mut Ui, category: Category, first: bool) -> bool {
    if !first {
        ui.add_space(14.0);
    }
    let response = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (mark, _) = ui.allocate_exact_size(vec2(8.0, 15.0), Sense::hover());
            ui.painter().add(metal::rivet(mark.center(), 3.2));
            let label = ui.add(Label::new(RichText::new(format!("{}  ›", t(category.label()))).font(strong(13.5)).color(AMBER_BRIGHT).extra_letter_spacing(crate::i18n::tracking(1.6))).sense(Sense::click()));
            label.hover_tip(t("Show everything in this category")).on_hover_cursor(egui::CursorIcon::PointingHand)
        })
        .inner;
    ui.add_space(4.0);
    // (Never the last thing in sight: kept with the top of the row that follows.)
    crate::scroll::keep_together(ui, egui::Rect::from_x_y_ranges(response.rect.x_range(), response.rect.min.y..=ui.cursor().min.y + 12.0));
    response.clicked()
}

/// The places outside the settings a search found ([`SettingsView::set_found`]), under a caption:
/// each a link as a category's heading is (a rivet, its name, an arrow) with what it is beside
/// it. The one clicked (or given Enter), if any.
fn found_links(ui: &mut Ui, found: &[Found]) -> Option<usize> {
    ui.label(caption("ELSEWHERE IN THE LAUNCHER"));
    ui.add_space(4.0);
    let mut clicked = None;
    for (i, place) in found.iter().enumerate() {
        let link = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (mark, _) = ui.allocate_exact_size(vec2(8.0, 15.0), Sense::hover());
                ui.painter().add(metal::rivet(mark.center(), 3.2));
                let link = ui.add(Label::new(RichText::new(format!("{}  ›", place.name)).font(strong(13.5)).color(AMBER_BRIGHT)).truncate().sense(Sense::click()));
                widgets::focus_ring(ui, &link, link.rect.expand(1.0));
                let kind = if place.detail.is_empty() { t(place.kind).to_string() } else { format!("{} · {}", t(place.kind), place.detail) };
                ui.add(Label::new(RichText::new(kind).font(body(12.0)).color(STEEL)).truncate());
                link.on_hover_cursor(egui::CursorIcon::PointingHand)
            })
            .inner;
        ui.add_space(2.0);
        if link.clicked() {
            clicked = Some(i);
        }
    }
    ui.add_space(10.0);
    clicked
}

/// A setting: its name and what it does on the left, the control on the right. Nothing is
/// drawn when a search leaves it out; `keywords` are other words it is found by.
fn setting_row(ui: &mut Ui, rows: &mut Rows, label: &str, hint: &str, keywords: &str, add: impl FnOnce(&mut Ui)) {
    if rows.show(ui, &[label, hint, keywords]) {
        row_with(ui, caption(label), &keys::fill(hint, &rows.keys), 9, add);
    }
}

/// A setting that is on or off.
fn toggle_row(ui: &mut Ui, rows: &mut Rows, label: &str, hint: &str, keywords: &str, value: &mut bool) {
    setting_row(ui, rows, label, hint, keywords, |ui| toggle_control(ui, value, label));
}

/// The switch of a [`toggle_row`], and its ON or OFF (dimmed with the rest of a disabled row).
fn toggle_control(ui: &mut Ui, value: &mut bool, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        widgets::toggle_named(ui, value, label);
        let colour = if !ui.is_enabled() { STEEL_DIM } else if *value { GREEN } else { STEEL };
        ui.label(RichText::new(t(if *value { "ON" } else { "OFF" })).font(strong(12.0)).color(colour));
    });
}

/// Width of a settings row's control column in a list `width` wide: enough for a slider and
/// its value, and for a row of five choices in equal segments; the rest for the name and what
/// it does.
pub fn control_width(width: f32) -> f32 {
    (width * 0.48).clamp(210.0, 400.0)
}

/// Below this width a row's control goes under its name instead of beside it (the name and
/// what it does would otherwise wrap into a narrow column).
pub(crate) const SIDE_BY_SIDE: f32 = 460.0;

/// A row: `label` and `hint` on the left, the control on the right (or below them, when
/// narrow); it lights up under the pointer and a seam runs under it.
fn row_with(ui: &mut Ui, label: RichText, hint: &str, pad: i8, add: impl FnOnce(&mut Ui)) {
    let background = ui.painter().add(Shape::Noop);
    let width = ui.available_width();
    let inside = width - 24.0;
    let control = control_width(inside);
    // (Its label names its slider, for a screen reader.)
    let add = |ui: &mut Ui, label: Id| {
        ui.data_mut(|d| d.insert_temp(widgets::row_label(), label));
        add(ui);
        ui.data_mut(|d| d.remove::<Id>(widgets::row_label()));
    };
    let describe = |ui: &mut Ui, label: RichText| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let label = ui.label(label).id;
        if !hint.is_empty() {
            widgets::pretty_label(ui, RichText::new(t(hint)).font(body(12.5)).color(STEEL_DIM));
        }
        label
    };
    let inner = Frame::new().inner_margin(Margin::symmetric(12, pad)).show(ui, |ui| {
        ui.set_width(inside);
        if inside < SIDE_BY_SIDE {
            ui.vertical(|ui| {
                let label = describe(ui, label);
                ui.add_space(space::S);
                ui.spacing_mut().item_spacing.y = 4.0;
                let control = inside.min(330.0);
                ui.scope(|ui| {
                    ui.set_max_width(control);
                    add(ui, label);
                });
            });
            return;
        }
        // The name and what it does centred on the control, or the control on them, whichever
        // is shorter (by the heights they took last frame: the first is hidden by the list's
        // fade).
        let id = ui.id().with(("ta_ui::settings::row", label.text().to_owned()));
        let (text_height, control_height) = ui.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((widgets::CONTROL_HEIGHT, widgets::CONTROL_HEIGHT));
        let tall = text_height.max(control_height);
        let mut measured = (text_height, control_height);
        ui.horizontal_top(|ui| {
            // (No gaps between the columns but the one put in; the control's own keep theirs.)
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 0.0;
            let text = (ui.available_width() - control - space::L).max(120.0);
            let label = ui.vertical(|ui| {
                ui.set_width(text);
                let pad = ((tall - text_height) / 2.0).floor();
                ui.add_space(pad);
                let top = ui.cursor().min.y;
                let label = describe(ui, label);
                measured.0 = ui.min_rect().max.y - top;
                label
            });
            ui.add_space(space::L);
            ui.vertical(|ui| {
                ui.set_width(control);
                ui.spacing_mut().item_spacing = vec2(gap, 4.0);
                let pad = ((tall - control_height) / 2.0).floor();
                ui.add_space(pad);
                let top = ui.cursor().min.y;
                add(ui, label.inner);
                measured.1 = ui.min_rect().max.y - top;
            });
        });
        if (measured.0 - text_height).abs() > 0.5 || (measured.1 - control_height).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, measured));
            ui.ctx().request_repaint();
        }
    });
    let rect = inner.response.rect;
    crate::scroll::keep_together(ui, rect);
    let painter = ui.painter();
    if ui.rect_contains_pointer(rect) {
        painter.set(background, Shape::rect_filled(rect, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 236, 190, 7)));
    }
    painter.add(metal::seam(egui::Rangef::new(rect.min.x + 8.0, rect.max.x - 8.0), rect.max.y - 1.0));
}

/// A volume or similar: a slider in percent.
fn percent(ui: &mut Ui, value: &mut f32, range: RangeInclusive<f32>, value_box: f32) {
    widgets::value_slider(ui, in_percent(Slider::new(value, range)), value_box);
}

/// A slider whose number is shown in percent, and read so when it is typed ("150" is 150%, not
/// 15000% held to the most there is).
fn in_percent(slider: Slider<'_>) -> Slider<'_> {
    slider
        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
        .custom_parser(|text| text.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0))
}

/// A control whose value is taken when it is let go, for what it sets moves the control itself:
/// INTERFACE SCALE lays the whole page out anew, the window's size its width. Taken as they moved,
/// the slider grew and slid under the held pointer, which was then read against the new rail (a
/// nudge ran off to 190%), and the first digit of a width made the window 640 wide, the page turned
/// to its narrow form and the box let go of the rest of the number.
///
/// `control` is given a copy to change, which it shows as it goes. It is let go with the mouse's
/// button, with the arrow key that steps it (a gamepad's d-pad steps it once a press); a number typed
/// is the control's own to take, on Enter or as its box is left (`update_while_editing(false)`).
///
/// It has one id (`name`'s) whatever form the page takes, so the keyboard's focus stays on it as the
/// page turns narrow or wide, and it is kept in sight where the page's new layout would have moved it
/// out.
fn when_let_go<T: Copy + PartialEq + Send + Sync + 'static>(ui: &mut Ui, name: &str, value: &mut T, control: impl FnOnce(&mut Ui, &mut T) -> Response) {
    let id = Id::new("ta_ui::settings::when_let_go").with(name);
    let taken = id.with("taken");
    let frame = ui.ctx().cumulative_frame_nr();
    // (Last frame's copy, or none: a page closed with the slider held leaves the setting as it was.)
    let held = ui.data(|d| d.get_temp::<(u64, T)>(id)).filter(|&(then, _)| then + 1 >= frame);
    let mut shown = held.map_or(*value, |(_, shown)| shown);
    let response = ui.scope_builder(UiBuilder::new().id(id), |ui| control(ui, &mut shown)).inner;
    let stepping = response.has_focus() && ui.input(|i| [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown].into_iter().any(|key| i.key_down(key)));
    if response.is_pointer_button_down_on() || response.dragged() || stepping {
        ui.data_mut(|d| d.insert_temp(id, (frame, shown)));
        return;
    }
    if held.is_some() {
        ui.data_mut(|d| d.remove::<(u64, T)>(id));
    }
    if shown != *value {
        *value = shown;
        ui.data_mut(|d| d.insert_temp(taken, frame));
    }
    // (The new layout settles over a few frames.)
    if ui.data(|d| d.get_temp::<u64>(taken)).is_some_and(|then| frame <= then + 4) {
        ui.scroll_to_rect_animation(response.rect.expand(7.0), None, egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// Reads "1.5x" (or "1.5×", or "1.5") as 1.5.
fn times(text: &str) -> Option<f64> {
    text.trim().trim_end_matches(['x', 'X', '×']).trim().parse().ok()
}

/// Where the settings keep why the last picture chosen could not be used.
fn picture_error_id() -> Id {
    Id::new("ta_ui::settings::picture_error")
}

fn dialog_parent_id() -> Id {
    Id::new("ta_ui::settings::dialog_parent")
}

/// The window the file dialogs of the settings and the profile editor stand over, for the host
/// to give each frame: a dialog built with its `set_parent` (the launcher's frame). Without one
/// a dialog has no parent, and can open behind the window.
pub fn set_dialog_parent(ctx: &egui::Context, dialog: rfd::FileDialog) {
    ctx.data_mut(|d| d.insert_temp(dialog_parent_id(), dialog));
}

/// A file dialog over the host's window ([`set_dialog_parent`]), else a dialog of its own.
pub(crate) fn file_dialog(ctx: &egui::Context) -> rfd::FileDialog {
    ctx.data(|d| d.get_temp::<rfd::FileDialog>(dialog_parent_id())).unwrap_or_default()
}

/// Why `name` cannot be the player's (a profile's) name, if it cannot: none at all, or another
/// commander's (`taken`).
fn name_problem(name: &str, taken: &[String]) -> Option<String> {
    if ta_config::profiles::clean_name(name).is_err() {
        return Some(t("Type your commander's name (1 to 24 characters)").to_string());
    }
    let other = taken.iter().find(|other| ta_config::profiles::same_name(other, name.trim()))?;
    Some(tf("Another commander on this device is called {name}. Choose another: this one is not kept.", &[("name", other)]))
}

fn gameplay(ui: &mut Ui, rows: &mut Rows, p: &mut Gameplay, taken: &[String]) {
    setting_row(ui, rows, "COMMANDER NAME", "Your name in multiplayer games", "player name multiplayer nickname", |ui| {
        ui.add(TextEdit::singleline(&mut p.player_name).char_limit(limits::PLAYER_NAME_CHARS).hint_text(t("Commander")).margin(Margin::symmetric(10, 6)).min_size(vec2(0.0, widgets::CONTROL_HEIGHT)).vertical_align(egui::Align::Center).desired_width(ui.available_width()));
        // (A name the profile cannot take is said at once: it would be put back, unsaid.)
        if let Some(problem) = name_problem(&p.player_name, taken) {
            ui.add(Label::new(RichText::new(problem).font(body(12.0)).color(AMBER)).wrap());
        }
    });
    setting_row(ui, rows, "YOUR PICTURE", "Beside your lines on the chat and in the players panel (the computer players show their side's Commander)", "portrait avatar profile picture image photo", |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            // The picture in a slot as tall as the buttons beside it; none yet: a figure's
            // outline in its place.
            let picture = crate::portrait::texture(ui.ctx());
            let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
            ui.painter().add(metal::slab(ui.ctx(), rect, metal::Slab::Slot, 0.0, false));
            let inside = rect.shrink(2.0);
            match &picture {
                Some(tex) => {
                    ui.painter().image(tex.id(), inside, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    let painter = ui.painter().with_clip_rect(inside);
                    let c = inside.center();
                    painter.circle_filled(c - vec2(0.0, 4.0), 5.0, STEEL_DIM);
                    painter.circle_filled(c + vec2(0.0, 14.0), 11.0, STEEL_DIM);
                }
            }
            if let Some(profile) = crate::profiles::current(ui.ctx()) {
                crate::profiles::badge(ui.painter(), rect, profile.allegiance);
            }
            if ui.add(widgets::ActionButton::secondary("CHOOSE…")).clicked()
                && let Some(file) = file_dialog(ui.ctx()).set_title(crate::i18n::t("Your picture")).add_filter(crate::i18n::t("Pictures"), &["png", "jpg", "jpeg"]).pick_file()
            {
                match crate::portrait::set_from(&file) {
                    Ok(()) => ui.ctx().data_mut(|d| d.remove::<String>(picture_error_id())),
                    Err(e) => {
                        log::warn!("picture {}: {e}", file.display());
                        ui.ctx().data_mut(|d| d.insert_temp(picture_error_id(), tf("That picture could not be used: {error}", &[("error", &e)])));
                    }
                }
            }
            if picture.is_some() && ui.add(widgets::ActionButton::secondary("CLEAR")).clicked() {
                crate::portrait::clear();
                ui.ctx().data_mut(|d| d.remove::<String>(picture_error_id()));
            }
        });
        // (Why the last picture chosen could not be used, until another is.)
        if let Some(error) = ui.ctx().data(|d| d.get_temp::<String>(picture_error_id())) {
            ui.add(Label::new(RichText::new(error).font(body(12.0)).color(RED)).wrap());
        }
    });
    let value_box = rows.value_box;
    setting_row(ui, rows, "UNIT LIMIT", "Units per player that new skirmishes start with. The 1997 original allowed 250.", "cap maximum units population", |ui| {
        widgets::value_slider(ui, Slider::new(&mut p.unit_limit, limits::UNIT_LIMIT).logarithmic(true).step_by(50.0), value_box);
    });
    setting_row(ui, rows, "GAME SPEED", "The speed single-player battles start at: 1.0× is TA's normal 30 simulation ticks a second", "fast slow tempo pace", |ui| {
        widgets::value_slider(ui, Slider::new(&mut p.speed, limits::SPEED).step_by(0.25).custom_formatter(|v, _| format!("{v:.2}×")).custom_parser(times), value_box);
    });
    toggle_row(ui, rows, "AUTOSAVE", "Single-player games save themselves every five minutes", "save load continue", &mut p.autosave);
    toggle_row(ui, rows, "ENEMY TRANSMISSIONS", "In single-player battles the enemy's Commanders greet you, taunt you and answer your messages, their words coming in at the top left. Off: they keep quiet, from that moment on, in a battle under way too. A scenario's story still comes in.", "taunts chat chatter ai computer players enemy commanders messages communications transmissions mute quiet", &mut p.ai_chatter);
    toggle_row(ui, rows, "BATTLE TIPS", "A tip at the start of each battle: a key, a trick or a rule of thumb", "tips hints start loading advice help", &mut p.start_tips);
    setting_row(ui, rows, "COACH", "A word of advice in battle when a store runs dry, a factory waits or your Commander is in danger", "advice help hints tips beginner new", |ui| {
        widgets::segmented_fill(ui, &mut p.coach, &[(ta_config::Coach::FirstBattles, "FIRST BATTLES"), (ta_config::Coach::Always, "ALWAYS"), (ta_config::Coach::Off, "OFF")]);
    });
    setting_row(ui, rows, "HIDDEN ADVICE", "Advice from the coach that you chose not to see again", "coach advice hints hidden reset restore", |ui| {
        let hidden = p.coach_muted.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if ui.add_enabled(hidden > 0, widgets::ActionButton::secondary("SHOW AGAIN")).clicked() {
                p.coach_muted.clear();
            }
            // (How many pieces of advice are hidden, in words: a bare figure read as a value.)
            let (words, colour) = if hidden > 0 { (tf("{count} hidden", &[("count", &hidden)]), TEXT_BRIGHT) } else { (t("None hidden").to_string(), STEEL) };
            ui.label(RichText::new(words).font(strong(12.0)).color(colour));
        });
    });
}

fn interface(ui: &mut Ui, rows: &mut Rows, p: &mut Gameplay, launcher: &mut Launcher, host: &Host) {
    if host.languages.len() > 1 {
        setting_row(ui, rows, "LANGUAGE", "The game's and the launcher's menus and messages", "translation locale", |ui| {
            if crate::i18n::picker(ui, "language", &mut p.language, host.languages)
                && let Err(e) = crate::i18n::set_language(&p.language, host.language_dirs)
            {
                log::warn!("{e}");
            }
        });
    }
    setting_row(ui, rows, "HEALTH BARS", "Selected and hovered units always show theirs", "hp damage life", |ui| {
        widgets::segmented_fill(ui, &mut p.health_bars, &[(HealthBars::Auto, "AUTO"), (HealthBars::Damaged, "DAMAGED"), (HealthBars::Selected, "SELECTED")]);
    });
    setting_row(ui, rows, "RANGES", "The reach shown round the selected units, the building being placed and the unit under the pointer, on the battlefield and the minimap: weapons, sight and sensors; radar, sonar and jammers only; or none. {range_overlays} switches in battle.", "range ranges rings circles radar sonar jammer weapons sight reach coverage overlay", |ui| {
        widgets::segmented_fill(ui, &mut p.range_overlays, &[(RangeOverlays::All, n("ALL")), (RangeOverlays::Sensors, n("SENSORS")), (RangeOverlays::Off, n("OFF"))]);
    });
    toggle_row(ui, rows, "STRATEGIC ICONS", "Far out, where units are a few pixels across, each one shows as an icon in its owner's colour, its shape saying what it is. Off: the units themselves at every height.", "zoom out icons strategic overview symbols far units", &mut p.strategic_icons);
    toggle_row(ui, rows, "MINIMALIST FIRST-PERSON VIEW", "Riding in a unit: only its sight, its health and a radar, without the cockpit round them", "perspective cockpit hud first person unit eye minimal crosshair health", &mut p.minimalist_first_person);
    toggle_row(ui, rows, "CLASSIC INTERFACE", "TA's own 1997 side panel, resource bar and build menus in battle", "hud old original panel", &mut p.classic_interface);
    setting_row(ui, rows, "ORIGINAL PIXELS", "The classic interface's art and lettering in TA's own square pixels, enlarged as they are. Off: smoothed for your screen, sharp at any size", "classic interface hud pixels pixelated pixel art sharp smooth blurry retro scaling filter", |ui| {
        let classic = p.classic_interface;
        ui.add_enabled_ui(classic, |ui| toggle_control(ui, &mut p.classic_pixels, "ORIGINAL PIXELS"));
    });
    toggle_row(ui, rows, "MODS' INTERFACE THEMES", "Battles played with a mod that has an interface theme show the HUD in the mod's colours, pictures and font. Off: TA Reborn's own always.", "mod theme hud colours colors skin look interface style font", &mut p.mod_themes);
    toggle_row(ui, rows, "COMPANION SCREEN", "Every battle opens the companion screen on your second display: the map and intel beside the battle. Its key ({companion}) opens and closes it at any time.", "second monitor display screen map intel window dual", &mut p.companion);
    setting_row(ui, rows, "COMPANION DISPLAY", "The display the companion screen fills: AUTOMATIC takes one other than the battle's. It moves to another when its display is unplugged or the battle's window moves onto it.", "companion second monitor display screen which choose dual automatic", |ui| {
        companion_display(ui, &mut p.companion_display, host.displays);
    });
    // (Forged Alliance's look once its mod is installed; before, said where it comes from. Its
    // pictures take the backdrop's place behind the menus.)
    let fa_menus = host.fa_menus && p.menu_theme == MenuTheme::ForgedAlliance;
    setting_row(ui, rows, "MENU THEME", "How the game's menus look: TA Reborn's own, or Supreme Commander: Forged Alliance's, with its colours, its pictures behind the menus, its panels' border art, its interface sounds and its menu music. The menus are laid out as they are.", "menu theme look skin style supreme commander forged alliance colours colors pictures background sounds music interface", |ui| {
        ui.add_enabled_ui(host.fa_menus, |ui| {
            widgets::segmented_fill(ui, &mut p.menu_theme, &[(MenuTheme::Reborn, n("TA REBORN")), (MenuTheme::ForgedAlliance, n("FORGED ALLIANCE"))]);
        });
        if !host.fa_menus {
            ui.add(Label::new(RichText::new(t("Forged Alliance's look is made from your own copy of the game: the launcher's Mods page, SUPREME COMMANDER…, MENUS.")).font(body(12.0)).color(STEEL)).wrap());
        }
    });
    setting_row(ui, rows, "MENU BACKDROP", "Behind the game's title menu: a film of short scenes staged on TA Reborn's worlds (the season's at Halloween, Christmas and the New Year), or a battle between computer players as it plays", "title main menu background scene film cinematic attract battle", |ui| {
        ui.add_enabled_ui(!fa_menus, |ui| {
            widgets::segmented_fill(ui, &mut p.menu_backdrop, &[(MenuBackdrop::Film, n("FILM")), (MenuBackdrop::Battle, n("BATTLE"))]);
        });
        if fa_menus {
            ui.add(Label::new(RichText::new(t("Forged Alliance's menus show its own pictures.")).font(body(12.0)).color(STEEL)).wrap());
        }
    });
    // (The seasons are the launcher's settings, kept in its section, but they deck the game's
    // loading screens and title menu too: both show them here.)
    toggle_row(ui, rows, "SEASONAL EFFECTS", "Celebrate the season with festive launcher and loading screen decorations, the season's own field notes while loading, and its own scenes behind the game's title menu. Reduced motion keeps them still.", "launcher loading christmas new year halloween snow confetti balloons pumpkins bats spooky festive holiday animation tips notes menu film", &mut launcher.seasonal_effects);
    setting_row(ui, rows, "SEASONAL THEME", "Automatic celebrates Halloween from 24 October to 1 November, and Christmas from 1 December to 6 January, with New Year on 31 December and 1 January. Choose a theme to enjoy it at any time.", "launcher christmas new year halloween snow confetti pumpkins bats spooky festive holiday calendar automatic preview", |ui| {
        ui.add_enabled_ui(launcher.seasonal_effects, |ui| {
            widgets::segmented_fill(ui, &mut launcher.seasonal_theme, &[(SeasonalTheme::Automatic, n("AUTOMATIC")), (SeasonalTheme::Christmas, n("CHRISTMAS")), (SeasonalTheme::NewYear, n("NEW YEAR")), (SeasonalTheme::Halloween, n("HALLOWEEN"))]);
        });
    });
}

/// COMPANION DISPLAY's choice: AUTOMATIC (""), each display connected (`displays`: the name the
/// system gives it, as it is kept, and how it is shown), and the one chosen while it is not
/// connected (the launcher knows of none: the one chosen, and AUTOMATIC to go back to).
fn companion_display(ui: &mut Ui, chosen: &mut String, displays: &[(String, String)]) {
    let mut options: Vec<(String, String)> = vec![(String::new(), t("AUTOMATIC").to_string())];
    options.extend(displays.iter().cloned());
    if !chosen.is_empty() && !displays.iter().any(|(name, _)| name == chosen) {
        options.push((chosen.clone(), tf("{display} (not connected)", &[("display", &display_name(chosen))])));
    }
    let current = options.iter().find(|(name, _)| name == chosen).map_or_else(String::new, |(_, label)| label.clone());
    egui::ComboBox::from_id_salt("ta_ui::settings::companion_display").selected_text(current).width(ui.available_width()).show_ui(ui, |ui| {
        for (name, label) in options {
            ui.selectable_value(chosen, name, label);
        }
    });
}

/// A display's name as the system gives it, as the player knows it: Windows' `\\.\DISPLAY2` is
/// "Display 2" (as its display settings number them); other systems' names are their own (a
/// monitor's model, or its connector's: "DP-1").
pub fn display_name(name: &str) -> String {
    let short = name.strip_prefix(r"\\.\").unwrap_or(name);
    match short.strip_prefix("DISPLAY").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
        Some(number) => tf("Display {number}", &[("number", &number)]),
        None => short.to_string(),
    }
}

/// The launcher's own settings (its category is shown in the launcher only); ENABLE
/// EXPERIMENTAL FEATURES while it has some (`experimental`).
fn launcher(ui: &mut Ui, rows: &mut Rows, launcher: &mut Launcher, a: &mut Audio, updates: &mut ta_config::Updates, experimental: bool) {
    let value_box = rows.value_box;
    setting_row(ui, rows, "WHEN THE GAME STARTS", "What the launcher does once you press Play (minimised, it comes back when the game ends)", "launcher minimise minimize close hide stay open taskbar", |ui| {
        widgets::segmented_fill(ui, &mut launcher.on_play, &[(OnPlay::Stay, n("STAY OPEN")), (OnPlay::Minimise, n("MINIMISE")), (OnPlay::Close, n("CLOSE"))]);
    });
    toggle_row(ui, rows, "SKIP THE INTRO", "Play goes straight to the game's menus, past TA's intro movies (Escape skips them in the game too)", "launcher intro movies video cutscene skip menu start quick", &mut launcher.skip_intro);
    toggle_row(ui, rows, "LAUNCHER MUSIC", "TA's calmer music, quietly, while the launcher is open; it fades out while you play. The note at the top of the launcher turns it on and off", "launcher background music soundtrack quiet ambient", &mut a.launcher_music);
    setting_row(ui, rows, "LAUNCHER MUSIC VOLUME", "A share of the music volume", "launcher background music loudness quiet", |ui| percent(ui, &mut a.launcher_music_volume, limits::VOLUME, value_box));
    toggle_row(ui, rows, "LAUNCHER SOUNDS", "TA's own button sounds in the launcher, from your install", "launcher clicks ui sound effects", &mut a.launcher_sounds);
    toggle_row(ui, rows, "LOOK FOR UPDATES", "Ask for a newer version of TA Reborn each time the launcher starts (About has CHECK NOW)", "update version new release download automatic check", &mut updates.check);
    toggle_row(ui, rows, "THEMED LAUNCHER CURSORS", "Use Reborn cursors in the launcher. Turn off to use your system pointer.", "launcher mouse pointer cursor accessibility", &mut launcher.themed_cursor);
    if experimental {
        toggle_row(ui, rows, "ENABLE EXPERIMENTAL FEATURES", "Try features still being tested before they become a normal part of the game. They may change, or not always work as they should.", "experimental features beta test testing early preview", &mut launcher.experimental_features);
    }
}

fn accessibility(ui: &mut Ui, rows: &mut Rows, p: &mut Gameplay) {
    let value_box = rows.value_box;
    setting_row(ui, rows, "INTERFACE SCALE", "The size of the menus and the battle's panels (for high-resolution screens)", "ui size zoom dpi text big small accessibility", |ui| {
        when_let_go(ui, "INTERFACE SCALE", &mut p.ui_scale, |ui, scale| widgets::value_slider(ui, in_percent(Slider::new(scale, limits::UI_SCALE).step_by(0.05)).update_while_editing(false), value_box));
    });
    toggle_row(ui, rows, "COLOUR-BLIND COLOURS", "Player colours (units included), health bars and map marks in colours that stay apart with colour blindness", "color accessibility deuteranopia protanopia", &mut p.colour_blind);
    toggle_row(ui, rows, "PLAYER MARKERS", "Show player numbers and relation symbols on visible units and the minimap", "accessibility colour color team ally enemy identity", &mut p.team_markers);
    toggle_row(ui, rows, "KEYBOARD POINTER", "Use arrow keys to move the pointer, Enter to select and End to order. Alt+K toggles this mode by default.", "accessibility keyboard mouse pointer navigation", &mut p.keyboard_pointer);
    toggle_row(ui, rows, "SCREEN-READER ANNOUNCEMENTS", "Announce selection changes and battle notices when a screen reader is active", "accessibility screen reader speech alerts", &mut p.screen_reader_announcements);
    toggle_row(ui, rows, "SPOKEN TUTORIAL", "The tutorial reads its instructions and hints aloud, at the unit voices' volume", "accessibility tutorial voice speech narration read aloud", &mut p.tutorial_voice);
    setting_row(ui, rows, "CONTROLLER DEAD ZONE", "Ignore small stick movements; lower values need less movement", "accessibility gamepad controller stick deadzone", |ui| {
        widgets::value_slider(ui, in_percent(Slider::new(&mut p.gamepad_deadzone, limits::GAMEPAD_DEADZONE).step_by(0.01)), value_box);
    });
    setting_row(ui, rows, "CONTROLLER POINTER SPEED", "Adjust how quickly the controller moves the pointer", "accessibility gamepad controller sensitivity speed", |ui| {
        widgets::value_slider(ui, in_percent(Slider::new(&mut p.gamepad_sensitivity, limits::GAMEPAD_SENSITIVITY).step_by(0.05)), value_box);
    });
    toggle_row(ui, rows, "REDUCED MOTION", "Reduce menu animation, camera shake and cockpit movement", "accessibility motion shake recoil sway animation", &mut p.reduced_motion);
    // (Reduced motion leaves the shake out whatever this says: the row is dimmed then.)
    let reduced = p.reduced_motion;
    setting_row(ui, rows, "SCREEN SHAKE", "Big blasts shake the view (TA's +noshake stops it for one battle). Reduced motion leaves it out too.", "camera shake explosion blast noshake motion sickness", |ui| {
        ui.add_enabled_ui(!reduced, |ui| toggle_control(ui, &mut p.screen_shake, "SCREEN SHAKE"));
    });
    toggle_row(ui, rows, "REDUCED FLASHES", "Reduce bright combat effects and pulsing warnings. Some flashes remain.", "accessibility flashes brightness flicker effects", &mut p.reduced_flashes);
    toggle_row(ui, rows, "TA CURSORS", "The original animated cursors in battle (off: the system cursor)", "mouse pointer accessibility", &mut p.ta_cursors);
    setting_row(ui, rows, "CURSOR SIZE", "Enlarge the game and launcher cursors. The system cursor uses your Windows pointer settings.", "accessibility mouse pointer large size", |ui| {
        widgets::value_slider(ui, in_percent(Slider::new(&mut p.cursor_scale, limits::CURSOR_SCALE).step_by(0.25)), value_box);
    });
    toggle_row(ui, rows, "HIGH-CONTRAST CURSOR", "Add a black-and-white marker around the game and launcher cursors", "accessibility mouse pointer visibility contrast", &mut p.high_contrast_cursor);
    setting_row(ui, rows, "MESSAGE DURATION", "Keep battle notices visible for longer. Pausing also pauses their timers.", "accessibility reading time alerts notices", |ui| {
        widgets::value_slider(ui, Slider::new(&mut p.message_duration, limits::MESSAGE_DURATION).step_by(0.5).custom_formatter(|v, _| format!("{v:.1}×")).custom_parser(times), value_box);
    });
}

/// Returns whether a graphics level was picked (it sets the options together).
fn graphics(ui: &mut Ui, rows: &mut Rows, g: &mut Graphics, host: &Host) -> bool {
    const QUALITY: [(Quality, &str); 4] = [(Quality::Low, n("LOW")), (Quality::Medium, n("MEDIUM")), (Quality::High, n("HIGH")), (Quality::Ultra, n("ULTRA"))];
    let mut picked = false;
    // How the battle is seen, first: it changes how the whole game looks and plays.
    let camera = match g.camera {
        CameraStyle::Modern => n("A free 3D camera: turn, tilt and zoom over the battle, with 3D trees, the sky and the time of day ({camera_style} switches)"),
        CameraStyle::Classic => n("TA's own top-down view, as in 1997: the maps as they were painted, never turned or tilted; the wheel still zooms ({camera_style} switches)"),
    };
    setting_row(ui, rows, "CAMERA", camera, "view perspective classic 3d oblique top down original 1997", |ui| {
        widgets::segmented_fill(ui, &mut g.camera, &[(CameraStyle::Modern, n("MODERN 3D")), (CameraStyle::Classic, n("CLASSIC TOP-DOWN"))]);
    });
    setting_row(ui, rows, "ART STYLE", "Reborn rebuilds TA's units with armour plates, bolts, road wheels and repainted metal, rounded edges catching the light; Enhanced Classic keeps TA's own models and paint, smoothed and with finer edges", "reborn enhanced classic art style models textures units buildings worlds palette", |ui| {
        widgets::segmented_fill(ui, &mut g.art_style, &[(ArtStyle::Reborn, n("REBORN")), (ArtStyle::Classic, n("ENHANCED CLASSIC"))]);
    });
    // Auto until the game has picked one for the graphics card, then the level the options
    // match (Custom when none does).
    let current = if g.preset == Preset::Auto { Preset::Auto } else { g.matching_preset() };
    let hint = match current {
        Preset::Auto => t("Picked for your graphics card when the game next starts").to_string(),
        _ if !g.gpu.is_empty() => tf("Graphics card: {gpu}. AUTO picks the level for it again.", &[("gpu", &g.gpu)]),
        _ => t("Low suits integrated graphics").to_string(),
    };
    setting_row(ui, rows, "GRAPHICS LEVEL", &hint, "quality preset detail performance fps low medium high ultra", |ui| {
        let mut options = vec![(Preset::Auto, n("AUTO"))];
        options.extend(Preset::LEVELS.iter().map(|&p| (p, p.label())));
        if current == Preset::Custom {
            options.push((Preset::Custom, n("CUSTOM")));
        }
        let mut choice = current;
        if widgets::segmented_fill(ui, &mut choice, &options).changed() && choice != current {
            match choice {
                // Picked again when the game next starts.
                Preset::Auto => g.preset = Preset::Auto,
                Preset::Custom => {}
                level => {
                    level.apply(g);
                    g.preset = level;
                    if let Some(kind) = host.gpu_kind {
                        let (name, pixels) = (g.gpu.clone(), g.picture_pixels(host.native));
                        g.fit_render_scale(kind, &name, pixels);
                    }
                }
            }
            picked = true;
        }
    });
    let msaa = if host.in_game && g.msaa != host.msaa_running { n("Changes when the game next starts") } else { n("Smooth edges; the largest the graphics card supports up to this") };
    setting_row(ui, rows, "ANTIALIASING", msaa, "msaa aa jaggies smooth edges", |ui| {
        widgets::segmented_fill(ui, &mut g.msaa, &[(1, "OFF"), (2, "2x"), (4, "4x"), (8, "8x")]);
    });
    let value_box = rows.value_box;
    setting_row(ui, rows, "RENDER SCALE", "The battlefield drawn at a lower resolution and scaled up; menus and panels stay sharp", "resolution performance fps upscale", |ui| {
        widgets::value_slider(ui, in_percent(Slider::new(&mut g.render_scale, limits::RENDER_SCALE).step_by(0.05)), value_box);
    });
    setting_row(ui, rows, "SHADOWS", "Low turns them off", "shadow quality sun", |ui| {
        widgets::segmented_fill(ui, &mut g.shadows, &QUALITY);
    });
    // (Without shadows the row is dimmed.)
    let shadows_on = g.shadows != Quality::Low;
    setting_row(ui, rows, "SHADOW DEPTH", "0 keeps the shadows as they were; more makes them darker and sharper-edged", "shadow dark hard sharp contrast deep", |ui| {
        let slider = in_percent(Slider::new(&mut g.shadow_depth, limits::SHADOW_DEPTH).step_by(0.05));
        ui.add_enabled_ui(shadows_on, |ui| widgets::value_slider(ui, slider, value_box));
    });
    setting_row(ui, rows, "EFFECTS", "Explosions, smoke, debris and particles in big battles, tread marks", "particles explosions debris smoke quality", |ui| {
        widgets::segmented_fill(ui, &mut g.effects, &QUALITY);
    });
    toggle_row(ui, rows, "DIRECTIONAL IMPACTS", "A hit's sparks fly on the way the shot was going, so you can see where it came from; off, they spray every way", "impacts hits sparks shots direction explosions pierce combat", &mut g.directional_impacts);
    setting_row(ui, rows, "WATER REFLECTIONS", "Shores, units, ships and explosions mirrored in the sea; Full is sharper and costs more", "sea mirror reflection", |ui| {
        widgets::segmented_fill(ui, &mut g.water_reflections, &[(Reflections::Off, "OFF"), (Reflections::Half, "HALF"), (Reflections::Full, "FULL")]);
    });
    setting_row(ui, rows, "TERRAIN RELIGHTING", "0 keeps the 1997 map artwork as painted; more adds light and shade on slopes", "lighting ground relight original art", |ui| {
        widgets::value_slider(ui, Slider::new(&mut g.terrain_relight, limits::TERRAIN_RELIGHT).step_by(0.05).fixed_decimals(2), value_box);
    });
    toggle_row(ui, rows, "HD SURFACES", "Up close: smooth ground with fine grain and relief; units with worn edges, battle damage, shining metal and glowing lights", "texture detail high definition damage wear", &mut g.hd_surfaces);
    // (It is drawn only with HD surfaces and High or Ultra effects: the row is dimmed without.)
    let can_move = g.hd_surfaces && matches!(g.effects, Quality::High | Quality::Ultra);
    setting_row(ui, rows, "GROUND IN THE WIND", "Up close, grass waves, sand streams and snow drifts in the wind (modern camera, with HD surfaces and High or Ultra effects; reduced motion keeps it still)", "grass sand snow wind animated terrain ground moving", |ui| {
        ui.add_enabled_ui(can_move, |ui| toggle_control(ui, &mut g.ground_life, "GROUND IN THE WIND"));
    });
    toggle_row(ui, rows, "3D TREES AND ROCKS", "Close to the ground, trees, bushes and rocks are modelled in 3D, swaying in the wind and casting shadows (modern camera)", "trees forest foliage bushes rocks models 3d", &mut g.trees_3d);
    let ray_tracing = if !g.gpu.is_empty() && !g.gpu_ray_tracing {
        n("This graphics card has no hardware ray tracing")
    } else if host.in_game && g.ray_tracing && !host.ray_tracing_running {
        n("Starts when the game next starts")
    } else {
        n("Units and buildings ray traced: their shadows from the sun and from fires and explosions, ambient occlusion, reflections in metal and puddles (modern camera; graphics cards with hardware ray tracing)")
    };
    toggle_row(ui, rows, "RAY TRACING", ray_tracing, "rtx raytracing ray traced shadows reflections ambient occlusion", &mut g.ray_tracing);
    toggle_row(ui, rows, "BLOOM", "Glow around bright lasers, explosions and lights", "glow hdr", &mut g.bloom);
    toggle_row(ui, rows, "AMBIENT OCCLUSION", "Soft shading where units, buildings and trees meet the ground", "ao ssao shading", &mut g.ambient_occlusion);
    toggle_row(ui, rows, "CLOUD SHADOWS", "Shadows of the drifting clouds on the battlefield", "clouds", &mut g.cloud_shadows);
    toggle_row(ui, rows, "HEAT HAZE", "Hot air shimmering over explosions, fires and lava", "distortion shimmer", &mut g.heat_haze);
    toggle_row(ui, rows, "WEATHER", "Snow on ice worlds, embers on lava, showers and lightning on green and water worlds, dust on deserts", "rain snow storm lightning", &mut g.weather);
    toggle_row(ui, rows, "INTRO ROOM", "TA's intro plays on an old monitor in a bedroom at night, as it did in 1997; off: full screen", "intro movie video crt monitor nostalgia cutscene", &mut g.intro_room);
    setting_row(ui, rows, "TIME OF DAY", "TA's own light (or the map's own time, where it names one), dawn, dusk, a moonlit night, or a day and a night every twenty minutes of play (modern camera)", "night dusk dawn sunset sun moon stars cycle lighting", |ui| {
        let options = [
            (TimeOfDay::TaDay, n("TA's day")),
            (TimeOfDay::Dawn, n("Dawn")),
            (TimeOfDay::Dusk, n("Dusk")),
            (TimeOfDay::Night, n("Night")),
            (TimeOfDay::Cycle, n("Day and night")),
        ];
        let current = options.iter().find(|(v, _)| *v == g.time_of_day).map_or("", |(_, label)| label);
        egui::ComboBox::from_id_salt("ta_ui::settings::time_of_day").selected_text(t(current)).width(ui.available_width()).show_ui(ui, |ui| {
            for (value, label) in options {
                ui.selectable_value(&mut g.time_of_day, value, t(label));
            }
        });
    });
    picked
}

fn sound(ui: &mut Ui, rows: &mut Rows, a: &mut Audio, soundtracks: &[String]) {
    let value_box = rows.value_box;
    setting_row(ui, rows, "MASTER VOLUME", "", "sound audio loudness mute", |ui| percent(ui, &mut a.master, limits::VOLUME, value_box));
    setting_row(ui, rows, "MUSIC", "", "soundtrack volume", |ui| percent(ui, &mut a.music, limits::VOLUME, value_box));
    // (The others' choices once one is installed, one by its name, several together and named
    // under them; before, said where Forged Alliance's comes from.)
    setting_row(ui, rows, "SOUNDTRACK", "Whose music plays in the menus and battles: Total Annihilation's, another soundtrack's (Supreme Commander: Forged Alliance's, made from your own copy, or a mod's), both, or by side (another's when you command a side it is for). TA's victory and defeat stay unless it has its own. A MENU THEME's own music joins the menus'.", "music soundtrack supreme commander forged alliance mods songs themes side faction", |ui| {
        // (A soundtrack's name as the caller gives it, its list's or as the mods translate it, not
        // looked up among the interface's words: in capitals, as a mod's name is shown.)
        let others = match soundtracks {
            [] => t("FORGED ALLIANCE").to_string(),
            [one] => crate::i18n::upper(one),
            _ => t("OTHERS").to_string(),
        };
        ui.add_enabled_ui(!soundtracks.is_empty(), |ui| {
            widgets::segmented_raw_fill(ui, &mut a.soundtrack, &[(Soundtrack::TotalAnnihilation, t("TA")), (Soundtrack::ForgedAlliance, &others), (Soundtrack::Both, t("BOTH")), (Soundtrack::BySide, t("BY SIDE"))]);
        });
        match soundtracks {
            [] => {
                ui.add(Label::new(RichText::new(t("Forged Alliance's music is made from your own copy of the game: the launcher's Mods page, SUPREME COMMANDER…, MUSIC.")).font(body(12.0)).color(STEEL)).wrap());
            }
            [_] => {}
            several => {
                ui.add(Label::new(RichText::new(tf("The others: {names}", &[("names", &several.join(", "))])).font(body(12.0)).color(STEEL)).wrap());
            }
        }
    });
    setting_row(ui, rows, "SOUND EFFECTS", "Weapons, explosions, machines and the interface", "sfx volume", |ui| percent(ui, &mut a.effects, limits::VOLUME, value_box));
    setting_row(ui, rows, "UNIT VOICES", "Units answering orders, and briefings", "speech acknowledgements volume", |ui| percent(ui, &mut a.voice, limits::VOLUME, value_box));
    toggle_row(ui, rows, "UNIT REPLIES", "Units answer when selected and given orders. Off: they keep quiet; alerts, the self-destruct count, briefings and the tutorial still speak.", "acknowledgements voices speech select order response chatter quiet", &mut a.unit_replies);
    toggle_row(ui, rows, "MUTE IN THE BACKGROUND", "The game is silent while another window is in front", "mute background unfocused alt-tab focus quiet sound", &mut a.mute_in_background);
    setting_row(ui, rows, "SIMULTANEOUS SOUNDS", "More voices keep big battles fuller, at some CPU cost. Takes effect the next time the game starts", "channels voices polyphony", |ui| {
        widgets::value_slider(ui, Slider::new(&mut a.max_voices, limits::MAX_VOICES).step_by(8.0), value_box);
    });
    setting_row(ui, rows, "YOUR MUSIC", "Your own music (the folders below) with the game's soundtrack or in its place; TA's victory and defeat stay. The jukebox (J) plays any track", "jukebox own songs playlist mp3 ogg flac soundtrack", |ui| {
        widgets::segmented_fill(ui, &mut a.user_music, &[(UserMusic::Off, "OFF"), (UserMusic::Mixed, "WITH THE GAME'S"), (UserMusic::Only, "INSTEAD OF THE GAME'S")]);
    });
    setting_row(ui, rows, "MUSIC FOLDER", "MP3, Ogg, FLAC, WAV and M4A files in this folder (and in the settings folder's music folder)", "jukebox own music directory songs", |ui| {
        // The folder from the column's left edge, its buttons at its right.
        // (A folder in the text's colour; none in a quieter one.)
        let (shown, colour) = a.music_folder.as_ref().map_or_else(|| (t("Not set").to_string(), STEEL), |p| (p.display().to_string(), TEXT));
        egui::Sides::new().height(32.0).shrink_left().truncate().show(
            ui,
            |ui| ui.add(Label::new(RichText::new(shown).color(colour)).truncate()),
            |ui| {
                if a.music_folder.is_some() && ui.add(ActionButton::secondary("CLEAR")).clicked() {
                    a.music_folder = None;
                }
                if ui.add(ActionButton::secondary("CHOOSE…")).clicked()
                    && let Some(dir) = file_dialog(ui.ctx()).set_title(t("Your music folder")).pick_folder()
                {
                    a.music_folder = Some(dir);
                }
            },
        );
    });
}

/// Common 16:9, 16:10, 21:9 and 4:3 resolutions, and the monitor's own.
const RESOLUTIONS: &[(u32, u32)] = &[
    (1280, 720),
    (1280, 800),
    (1366, 768),
    (1440, 900),
    (1600, 900),
    (1680, 1050),
    (1920, 1080),
    (1920, 1200),
    (2560, 1080),
    (2560, 1440),
    (2560, 1600),
    (3440, 1440),
    (3840, 2160),
    (1024, 768),
];

fn resolution(ui: &mut Ui, g: &mut Graphics, custom: &mut bool, native: Option<(u32, u32)>) {
    let mut options: Vec<(u32, u32)> = RESOLUTIONS.to_vec();
    if let Some(native) = native.filter(|n| !options.contains(n)) {
        options.push(native);
    }
    options.sort_by_key(|&(w, h)| (w * h, w));
    let current = (g.width, g.height);
    let is_preset = options.contains(&current);
    let selected = if *custom || !is_preset { t("Custom").to_string() } else { resolution_text(g.width, g.height, native) };
    ui.horizontal(|ui| {
        // (Across the column; beside the width and height boxes when they show.)
        let fields = if *custom || !is_preset { 2.0 * ui.spacing().interact_size.x + 3.0 * ui.spacing().item_spacing.x + 12.0 } else { 0.0 };
        egui::ComboBox::from_id_salt("ta_ui::settings::resolution").selected_text(selected).width(ui.available_width() - fields).show_ui(ui, |ui| {
            for &(w, h) in &options {
                if ui.selectable_label(!*custom && current == (w, h), resolution_text(w, h, native)).clicked() {
                    g.width = w;
                    g.height = h;
                    *custom = false;
                }
            }
            if ui.selectable_label(*custom || !is_preset, t("Custom…")).clicked() {
                *custom = true;
            }
        });
        if *custom || !is_preset {
            when_let_go(ui, "WINDOW WIDTH", &mut g.width, |ui, width| ui.add(DragValue::new(width).range(limits::WIDTH).speed(4).update_while_editing(false)));
            ui.label(RichText::new("×").color(STEEL));
            when_let_go(ui, "WINDOW HEIGHT", &mut g.height, |ui, height| ui.add(DragValue::new(height).range(limits::HEIGHT).speed(4).update_while_editing(false)));
        }
    });
}

/// "16:9" and friends, when the ratio is a common one.
pub fn aspect_label(width: u32, height: u32) -> Option<&'static str> {
    let ratio = width as f32 / height.max(1) as f32;
    [(16.0 / 9.0, "16:9"), (16.0 / 10.0, "16:10"), (4.0 / 3.0, "4:3"), (5.0 / 4.0, "5:4"), (21.0 / 9.0, "21:9"), (32.0 / 9.0, "32:9")]
        .into_iter()
        .find(|(r, _)| (ratio - r).abs() < 0.03 || (*r == 21.0 / 9.0 && (ratio - 2.37).abs() < 0.05))
        .map(|(_, label)| label)
}

fn resolution_text(width: u32, height: u32, native: Option<(u32, u32)>) -> String {
    let mut text = format!("{width} × {height}");
    if let Some(aspect) = aspect_label(width, height) {
        text.push_str(&format!("   {aspect}"));
    }
    if native == Some((width, height)) {
        text.push_str(&format!("   · {}", t("native")));
    }
    text
}

/// Every category's settings back to their defaults (the launcher's RESET ALL SETTINGS): what each
/// category's RESTORE DEFAULTS puts back, the keys included, and nothing else. The player's name and
/// language stay, and so does what is not a setting here: the game folder, the mods, the units'
/// skins (the Skins page's), the graphics card found and whether it traces rays, the multiplayer
/// games joined lately, the launcher's window.
pub fn restore_all(config: &mut Config) {
    for category in Category::ALL {
        restore(category, config);
    }
}

/// Puts a category's settings back to their defaults (the player's name and the language
/// stay).
fn restore(category: Category, config: &mut Config) {
    let d = Config::default();
    match category {
        Category::Gameplay => {
            let p = &mut config.gameplay;
            p.unit_limit = d.gameplay.unit_limit;
            p.speed = d.gameplay.speed;
            p.autosave = d.gameplay.autosave;
            p.ai_chatter = d.gameplay.ai_chatter;
            p.coach = d.gameplay.coach;
            p.start_tips = d.gameplay.start_tips;
            p.coach_muted = d.gameplay.coach_muted.clone();
        }
        Category::Controls => {
            let p = &mut config.gameplay;
            p.order_button = d.gameplay.order_button;
            p.radial_menu = d.gameplay.radial_menu;
            p.radial_opens = d.gameplay.radial_opens;
            p.scroll_speed = d.gameplay.scroll_speed;
            p.edge_scroll = d.gameplay.edge_scroll;
            p.gamepad = d.gameplay.gamepad;
            p.driving = d.gameplay.driving;
            p.look_sensitivity = d.gameplay.look_sensitivity;
            p.invert_look = d.gameplay.invert_look;
            config.keys = d.keys;
        }
        Category::Interface => {
            let p = &mut config.gameplay;
            p.health_bars = d.gameplay.health_bars;
            p.range_overlays = d.gameplay.range_overlays;
            p.strategic_icons = d.gameplay.strategic_icons;
            p.classic_interface = d.gameplay.classic_interface;
            p.minimalist_first_person = d.gameplay.minimalist_first_person;
            p.classic_pixels = d.gameplay.classic_pixels;
            p.mod_themes = d.gameplay.mod_themes;
            p.companion = d.gameplay.companion;
            p.companion_display = d.gameplay.companion_display.clone();
            p.menu_backdrop = d.gameplay.menu_backdrop;
            p.menu_theme = d.gameplay.menu_theme;
            config.launcher.seasonal_effects = d.launcher.seasonal_effects;
            config.launcher.seasonal_theme = d.launcher.seasonal_theme;
        }
        Category::Accessibility => {
            let p = &mut config.gameplay;
            p.ui_scale = d.gameplay.ui_scale;
            p.colour_blind = d.gameplay.colour_blind;
            p.team_markers = d.gameplay.team_markers;
            p.keyboard_pointer = d.gameplay.keyboard_pointer;
            p.screen_reader_announcements = d.gameplay.screen_reader_announcements;
            p.tutorial_voice = d.gameplay.tutorial_voice;
            p.gamepad_deadzone = d.gameplay.gamepad_deadzone;
            p.gamepad_sensitivity = d.gameplay.gamepad_sensitivity;
            p.reduced_motion = d.gameplay.reduced_motion;
            p.reduced_flashes = d.gameplay.reduced_flashes;
            p.screen_shake = d.gameplay.screen_shake;
            p.ta_cursors = d.gameplay.ta_cursors;
            p.cursor_scale = d.gameplay.cursor_scale;
            p.high_contrast_cursor = d.gameplay.high_contrast_cursor;
            p.message_duration = d.gameplay.message_duration;
        }
        Category::Graphics => {
            // (The display's settings are Display's, though kept with the graphics; the units'
            // skins are chosen on the launcher's Skins page; what the graphics card found can do
            // is no setting.)
            let g = &config.graphics;
            config.graphics = Graphics {
                gpu: g.gpu.clone(),
                gpu_ray_tracing: g.gpu_ray_tracing,
                unit_skin: g.unit_skin.clone(),
                enemy_unit_skin: g.enemy_unit_skin.clone(),
                width: g.width,
                height: g.height,
                window_mode: g.window_mode,
                vsync: g.vsync,
                fps_limit: g.fps_limit,
                save_power_in_background: g.save_power_in_background,
                show_frame_rate: g.show_frame_rate,
                ..d.graphics
            };
        }
        Category::Display => {
            let g = &mut config.graphics;
            g.width = d.graphics.width;
            g.height = d.graphics.height;
            g.window_mode = d.graphics.window_mode;
            g.vsync = d.graphics.vsync;
            g.fps_limit = d.graphics.fps_limit;
            g.save_power_in_background = d.graphics.save_power_in_background;
            g.show_frame_rate = d.graphics.show_frame_rate;
        }
        Category::Sound => {
            // (The launcher's music and sounds are its own category's.)
            let a = &config.audio;
            let launcher = (a.launcher_sounds, a.launcher_music, a.launcher_music_volume);
            config.audio = d.audio;
            (config.audio.launcher_sounds, config.audio.launcher_music, config.audio.launcher_music_volume) = launcher;
        }
        Category::Launcher => {
            // (The seasons are Interface's: both the game and the launcher show them.)
            config.launcher.on_play = d.launcher.on_play;
            config.launcher.skip_intro = d.launcher.skip_intro;
            config.launcher.themed_cursor = d.launcher.themed_cursor;
            config.launcher.experimental_features = d.launcher.experimental_features;
            config.audio.launcher_sounds = d.audio.launcher_sounds;
            config.audio.launcher_music = d.audio.launcher_music;
            config.audio.launcher_music_volume = d.audio.launcher_music_volume;
            config.updates.check = d.updates.check;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of the screen: what changed, and every text it drew.
    fn frame(view: &mut SettingsView, config: &mut Config, host: &Host) -> (Changes, Vec<String>) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(10.0), ..Default::default() };
        let mut changes = Changes::default();
        let mut output = ctx.run_ui(raw, |ui| changes = view.show(ui, config, host));
        output.textures_delta.clear();
        fn collect(shape: &Shape, out: &mut Vec<String>) {
            match shape {
                Shape::Text(text) => out.push(text.galley.text().to_string()),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        (changes, texts)
    }

    fn host() -> Host<'static> {
        Host { in_game: true, msaa_running: 4, ray_tracing_running: false, native: Some((2560, 1440)), gpu_kind: None, languages: &[], language_dirs: &[], height: Some(600.0), experimental: true, soundtracks: &[], fa_menus: false, optimise: None, displays: &[] }
    }

    /// A key changed in Controls is the one pressed where it is on the keyboard, as the game reads
    /// keys: on AZERTY the key marked A (Q's place) binds Q, and Shift+1 binds Shift+1 (its "!"
    /// bound nothing the game knew). Escape still cancels.
    #[test]
    fn a_key_is_captured_where_it_is_on_the_keyboard() {
        let press = |key: Key, physical_key: Option<Key>, modifiers: Modifiers| {
            let mut config = Config::default();
            let mut view = SettingsView::default();
            view.open(Category::Controls);
            view.capture("chat");
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let events = vec![egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers }];
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(10.0), events, ..Default::default() };
            ctx.run_ui(raw, |ui| { view.show(ui, &mut config, &host()); }).drop_without_applying_deltas();
            assert!(!view.capturing(), "a key ends the wait");
            config.keys.get("chat").to_string()
        };
        assert_eq!(press(Key::A, Some(Key::Q), Modifiers::NONE), "Q");
        assert_eq!(press(Key::Exclamationmark, Some(Key::Num1), Modifiers::SHIFT), "Shift+1");
        assert_eq!(press(Key::Z, Some(Key::Y), Modifiers::CTRL), "Ctrl+Y");
        assert_eq!(press(Key::Escape, Some(Key::Escape), Modifiers::NONE), Config::default().keys.get("chat"), "Escape leaves the key as it was");
        // (A gamepad's B.)
        assert_eq!(press(Key::Escape, None, Modifiers::NONE), Config::default().keys.get("chat"));
    }

    /// A chord comes as the system sends it, its modifiers as keys of their own before it: the wait
    /// goes on past them, and what is bound is the whole chord (binding Ctrl+R bound
    /// "Ctrl+ControlLeft", issue 246).
    #[test]
    fn a_chord_is_bound_whole_not_its_first_modifier() {
        let mut config = Config::default();
        let mut view = SettingsView::default();
        view.open(Category::Controls);
        view.capture("chat");
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let key = |key: Key, pressed: bool, modifiers: Modifiers| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
        let mut frame = |view: &mut SettingsView, events: Vec<egui::Event>| {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(10.0), events, ..Default::default() };
            ctx.run_ui(raw, |ui| { view.show(ui, &mut config, &host()); }).drop_without_applying_deltas();
            config.keys.get("chat").to_string()
        };
        frame(&mut view, vec![key(Key::ControlLeft, true, Modifiers::CTRL)]);
        assert!(view.capturing(), "Ctrl alone is not the key: it may be held for one");
        assert_eq!(frame(&mut view, vec![key(Key::R, true, Modifiers::CTRL)]), "Ctrl+R");
        assert!(!view.capturing());
    }

    /// SOUNDTRACK's second choice is the other soundtracks: greyed, with where Forged Alliance's
    /// comes from, while there is none; named after the soundtrack where there is one, as its list
    /// names it (a mod's not looked up among the interface's words); OTHERS where there are
    /// several, their names under it.
    #[test]
    fn soundtrack_names_the_other_soundtracks() {
        let texts = |soundtracks: &[String]| {
            let mut config = Config::default();
            let mut view = SettingsView::default();
            view.open(Category::Sound);
            let mut host = host();
            host.soundtracks = soundtracks;
            frame(&mut view, &mut config, &host).1
        };
        let none = texts(&[]);
        assert!(none.iter().any(|t| t == "FORGED ALLIANCE") && none.iter().any(|t| t.starts_with("Forged Alliance's music is made from your own copy")), "{none:?}");
        let one = texts(&["Forged Alliance".to_string()]);
        assert!(one.iter().any(|t| t == "FORGED ALLIANCE") && !one.iter().any(|t| t.starts_with("Forged Alliance's music is made")), "{one:?}");
        let mods = texts(&["Ashes of the Core".to_string()]);
        assert!(mods.iter().any(|t| t == "ASHES OF THE CORE"), "{mods:?}");
        let several = texts(&["Forged Alliance".to_string(), "Ashes of the Core".to_string()]);
        assert!(several.iter().any(|t| t == "OTHERS") && several.iter().any(|t| t == "The others: Forged Alliance, Ashes of the Core"), "{several:?}");
    }

    #[test]
    fn every_category_draws() {
        let mut config = Config::default();
        for category in Category::ALL {
            let mut view = SettingsView::default();
            view.open(category);
            // (The launcher's own category in the launcher.)
            let mut host = host();
            host.in_game = category != Category::Launcher;
            let (changes, texts) = frame(&mut view, &mut config, &host);
            assert_eq!(changes, Changes::default(), "showing {category:?} changes nothing");
            assert!(texts.iter().any(|t| t == category.label()), "{category:?} has its title: {texts:?}");
        }
        assert_eq!(config, Config::default());
    }

    #[test]
    fn settings_reflow_at_large_scale_without_widening_the_viewport() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        // 1280 x 720 pixels at Windows 150% and UI 200% leaves 427 x 240 points.
        // Options' frame leaves 330 points for its content; all categories must keep it.
        for width in [330.0, 414.0, 720.0] {
            for category in Category::ALL {
                let mut config = Config::default();
                let mut view = SettingsView::default();
                view.open(category);
                let mut host = host();
                host.height = None;
                let mut content_width = 0.0;
                for _ in 0..3 {
                    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 240.0))), time: Some(10.0), ..Default::default() };
                    ctx.run_ui(raw, |ui| {
                        crate::scroll::show(ui, ScrollArea::vertical().max_height(220.0).auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| {
                            view.show(ui, &mut config, &host);
                            content_width = ui.min_rect().width();
                        });
                    }).drop_without_applying_deltas();
                }
                assert!(content_width <= width + 1.0, "{category:?} at {width}: content widened to {content_width}");
                assert_eq!(config, Config::default());
            }
        }
    }

    #[test]
    fn compact_options_scroll_instead_of_scaling_the_whole_panel_down() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let mut config = Config::default();
        let mut view = SettingsView::default();
        view.open(Category::Accessibility);
        let mut host = host();
        host.height = None;
        for _ in 0..4 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(427.0, 240.0))), time: Some(10.0), ..Default::default() };
            ctx.run_ui(raw, |_| {
                let panel = crate::panel::Panel::new("OPTIONS").subtitle("CHANGES TAKE EFFECT AT ONCE")
                    .exit(crate::panel::Exit::Close).width(330.0).max_height(220.0);
                let response = crate::panel::modal(&ctx, "compact_options_test", panel, true, |ui| {
                    view.show(ui, &mut config, &host);
                });
                assert!(response.rect.width() <= 407.0, "options stays inside the viewport: {:?}", response.rect);
                assert!(response.rect.height() <= 221.0, "body must scroll: {:?}", response.rect);
            }).drop_without_applying_deltas();
        }
        let layer = egui::LayerId::new(egui::Order::Foreground, Id::new("compact_options_test"));
        let scale = ctx.layer_transform_to_global(layer).map_or(1.0, |transform| transform.scaling);
        assert!((scale - 1.0).abs() < 0.001, "requested UI scale must not be reduced to fit: {scale}");
    }

    #[test]
    fn search_finds_settings_in_any_category() {
        let mut config = Config::default();
        let mut view = SettingsView { search: "mouse".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "GIVE ORDERS WITH"), "{texts:?}");
        assert!(!texts.iter().any(|t| t == "MUSIC"));
        view.search = "mouse cursor".into();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "TA CURSORS"), "interface's cursors are about the mouse too: {texts:?}");

        view.search = "vsync".into();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "VERTICAL SYNC"));
        // Keys are found by what they do and by the key.
        view.search = "patrol".into();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "Patrol"));
        view.search = "zzzz".into();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t.starts_with("Nothing matches")));
    }

    /// What a host finds elsewhere for a search (the launcher's pages, mods, maps and skins) is
    /// listed over the settings that match it, and a search that finds only that says no setting
    /// matches, not that nothing does (a look among the maps is offered for any word). The game
    /// gives nothing: its search is as it was.
    #[test]
    fn a_search_lists_what_the_host_found_elsewhere() {
        let mut config = Config::default();
        let mut view = SettingsView { search: "benchmark".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t.starts_with("Nothing matches")), "no setting is about it: {texts:?}");
        assert!(!texts.iter().any(|t| t == "ELSEWHERE IN THE LAUNCHER"));
        view.set_found(vec![Found { kind: "PAGE", name: "BENCHMARK".into(), detail: String::new() }, Found { kind: "MAP", name: "Benchmark Ridge".into(), detail: "TA Reborn".into() }]);
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "ELSEWHERE IN THE LAUNCHER"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "BENCHMARK  ›") && texts.iter().any(|t| t == "Benchmark Ridge  ›"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "MAP · TA Reborn"), "what each is: {texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("Nothing matches")), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("No setting matches")), "no setting is about it, said under them: {texts:?}");
        // (A setting that matches: nothing said of none.)
        view.search = "vsync".into();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "VERTICAL SYNC") && !texts.iter().any(|t| t.starts_with("No setting matches")), "{texts:?}");
        view.search = "benchmark".into();
        assert_eq!(view.take_found(), None, "nothing clicked");
        // (No search, nothing of it shows.)
        view.search.clear();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(!texts.iter().any(|t| t == "ELSEWHERE IN THE LAUNCHER"));
    }

    /// The categories' column widens for a long name (German's BARRIEREFREIHEIT would be shrunk
    /// to fit) where the list keeps its room beside it, and no further than its most.
    #[test]
    fn the_categories_widen_for_a_long_name_where_there_is_room() {
        assert_eq!(sidebar_width(120.0, 1000.0), SIDEBAR, "English fits as it was");
        assert_eq!(sidebar_width(178.4, 1000.0), 251.0, "as wide as the name needs");
        assert_eq!(sidebar_width(400.0, 1200.0), SIDEBAR_MOST, "never wider than its most");
        assert_eq!(sidebar_width(178.4, 820.0), 820.0 - space::XXL - LIST_LEAST, "the list keeps its least");
        assert_eq!(sidebar_width(178.4, 780.0), SIDEBAR, "nor narrower than it was");
    }

    /// The list's column is one height in a category and in the search, the categories beside it
    /// fitted to it: a page sized to it last frame keeps fitting whichever is shown.
    #[test]
    fn the_column_is_one_height_in_every_view() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let mut config = Config::default();
        let mut heights = Vec::new();
        for (category, search) in [(Category::Gameplay, ""), (Category::Graphics, ""), (Category::Sound, ""), (Category::Gameplay, "volume")] {
            let mut view = SettingsView::default();
            view.open(category);
            view.search = search.into();
            let mut host = host();
            host.height = Some(420.0);
            for width in [900.0, 1240.0] {
                let mut height = 0.0;
                for _ in 0..2 {
                    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 900.0))), time: Some(10.0), ..Default::default() };
                    ctx.run_ui(raw, |ui| {
                        height = ui.scope(|ui| view.show(ui, &mut config, &host)).response.rect.height();
                    }).drop_without_applying_deltas();
                }
                heights.push((category, search, width, height));
            }
        }
        for width in [900.0, 1240.0] {
            let at: Vec<_> = heights.iter().filter(|h| h.2 == width).collect();
            assert!(at.iter().all(|h| (h.3 - at[0].3).abs() < 1.0), "at {width}: {at:?}");
        }
    }

    /// HIDDEN ADVICE says how many pieces of advice are hidden in words, not as a bare figure.
    #[test]
    fn hidden_advice_is_counted_in_words() {
        let mut config = Config::default();
        let mut view = SettingsView { search: "hidden advice".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "None hidden") && !texts.iter().any(|t| t == "0"), "{texts:?}");
        config.gameplay.coach_muted = vec!["metal_full".into(), "builders_idle".into()];
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|t| t == "2 hidden") && !texts.iter().any(|t| t == "2"), "{texts:?}");
    }

    #[test]
    fn minimalist_first_person_is_searchable_and_resets_with_interface() {
        let mut config = Config::default();
        config.gameplay.minimalist_first_person = true;
        let mut view = SettingsView { search: "first-person".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(texts.iter().any(|text| text == "MINIMALIST FIRST-PERSON VIEW"));
        restore(Category::Controls, &mut config);
        assert!(config.gameplay.minimalist_first_person);
        restore(Category::Interface, &mut config);
        assert!(!config.gameplay.minimalist_first_person);
    }

    /// The radial menu's two rows, in both hosts, found by searching; Controls' defaults put it
    /// back on, opening on a click or a hold.
    #[test]
    fn the_radial_menu_has_its_rows_and_its_defaults() {
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            let mut config = Config::default();
            let mut view = SettingsView::default();
            view.open(Category::Controls);
            let (_, texts) = frame(&mut view, &mut config, &host);
            for row in ["RADIAL MENU", "RADIAL MENU OPENS WITH", "CLICK OR HOLD", "HOLD ONLY"] {
                assert!(texts.iter().any(|text| text == row), "{row}: {texts:?}");
            }
            for words in ["radial", "middle click", "hold"] {
                view.search = words.into();
                let (_, texts) = frame(&mut view, &mut config, &host);
                assert!(texts.iter().any(|text| text == "RADIAL MENU"), "{words}: {texts:?}");
            }
            assert_eq!(config, Config::default(), "browsing changes nothing");
        }
        let mut config = Config::default();
        config.gameplay.radial_menu = false;
        config.gameplay.radial_opens = RadialOpens::Hold;
        restore(Category::Interface, &mut config);
        assert!(!config.gameplay.radial_menu, "another category's defaults leave it");
        restore(Category::Controls, &mut config);
        assert!(config.gameplay.radial_menu);
        assert_eq!(config.gameplay.radial_opens, RadialOpens::ClickOrHold);
    }

    #[test]
    fn art_style_is_available_in_game_and_launcher_settings() {
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            let mut config = Config::default();
            config.graphics.art_style = ArtStyle::Classic;
            let before = config.clone();
            let mut view = SettingsView { search: "art style".into(), ..Default::default() };
            let (changes, texts) = frame(&mut view, &mut config, &host);
            assert_eq!(changes, Changes::default());
            assert_eq!(config, before);
            assert!(texts.iter().any(|t| t == "ART STYLE"), "{texts:?}");
            assert!(texts.iter().any(|t| t == "ENHANCED CLASSIC"), "{texts:?}");
        }
    }

    #[test]
    fn accessibility_is_available_in_both_hosts_and_search() {
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            host.height = Some(1600.0);
            let mut config = Config::default();
            let mut view = SettingsView::default();
            view.open(Category::Accessibility);
            let (_, texts) = frame(&mut view, &mut config, &host);
            for label in ["ACCESSIBILITY", "REDUCED MOTION", "REDUCED FLASHES", "CURSOR SIZE", "HIGH-CONTRAST CURSOR", "MESSAGE DURATION"] {
                assert!(texts.iter().any(|text| text == label), "missing {label}: {texts:?}");
            }
            view.search = "accessibility".into();
            let (_, texts) = frame(&mut view, &mut config, &host);
            assert!(texts.iter().any(|text| text == "REDUCED MOTION"));
            view.search = "message duration".into();
            let (_, texts) = frame(&mut view, &mut config, &host);
            assert!(texts.iter().any(|text| text == "MESSAGE DURATION"));
            assert_eq!(config, Config::default(), "browsing must not change settings");
        }
    }

    #[test]
    fn restoring_accessibility_preserves_other_preferences() {
        let mut config = Config::default();
        config.gameplay.reduced_motion = true;
        config.gameplay.reduced_flashes = true;
        config.gameplay.high_contrast_cursor = true;
        config.gameplay.cursor_scale = 2.0;
        config.gameplay.message_duration = 3.0;
        config.gameplay.ui_scale = 1.5;
        config.gameplay.colour_blind = true;
        config.gameplay.ta_cursors = false;
        config.gameplay.player_name = "Tester".into();
        config.gameplay.order_button = OrderButton::Left;
        config.audio.music = 0.2;
        config.graphics.bloom = false;
        let mut expected = config.clone();
        restore(Category::Interface, &mut config);
        assert_eq!(config, expected, "interface reset leaves accessibility intact");
        let defaults = Gameplay::default();
        expected.gameplay = Gameplay { player_name: "Tester".into(), order_button: OrderButton::Left, ..defaults };
        restore(Category::Accessibility, &mut config);
        assert_eq!(config, expected);
    }

    #[test]
    fn restoring_a_category_leaves_the_others() {
        let mut config = Config::default();
        config.audio.music = 0.1;
        config.gameplay.order_button = OrderButton::Left;
        config.gameplay.player_name = "Jim".into();
        config.graphics.bloom = false;
        restore(Category::Controls, &mut config);
        assert_eq!(config.gameplay.order_button, OrderButton::Right);
        assert_eq!(config.audio.music, 0.1);
        restore(Category::Gameplay, &mut config);
        assert_eq!(config.gameplay.player_name, "Jim", "the name stays");
        restore(Category::Graphics, &mut config);
        assert!(config.graphics.bloom);
        restore(Category::Sound, &mut config);
        assert_eq!(config.audio, Audio::default());
    }

    #[test]
    fn the_launchers_own_category_is_the_launchers_alone() {
        let mut config = Config::default();
        // In the game: never shown, not even asked for.
        let mut view = SettingsView::default();
        view.open(Category::Launcher);
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(!texts.iter().any(|text| text == "LAUNCHER" || text == "WHEN THE GAME STARTS"), "{texts:?}");
        // In the launcher: its rows, and RESTORE DEFAULTS puts back only its own.
        let mut launcher = host();
        launcher.in_game = false;
        let mut view = SettingsView::default();
        view.open(Category::Launcher);
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        for row in ["WHEN THE GAME STARTS", "SKIP THE INTRO", "LAUNCHER MUSIC", "LOOK FOR UPDATES", "THEMED LAUNCHER CURSORS", "ENABLE EXPERIMENTAL FEATURES"] {
            assert!(texts.iter().any(|text| text == row), "{row}: {texts:?}");
        }
        config.audio.launcher_music = !config.audio.launcher_music;
        config.audio.master = 0.25;
        config.updates.check = !config.updates.check;
        config.launcher.skip_intro = !config.launcher.skip_intro;
        restore(Category::Sound, &mut config);
        assert_eq!(config.audio.master, Config::default().audio.master);
        assert_ne!(config.audio.launcher_music, Config::default().audio.launcher_music, "the Sound category's defaults leave the launcher's music");
        restore(Category::Launcher, &mut config);
        assert_eq!(config.audio.launcher_music, Config::default().audio.launcher_music);
        assert_eq!(config.updates.check, Config::default().updates.check);
        assert_eq!(config.launcher.skip_intro, Config::default().launcher.skip_intro);
        // (Found by what a player would look for.)
        let mut view = SettingsView { search: "intro movies".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        assert!(texts.iter().any(|text| text == "SKIP THE INTRO"), "{texts:?}");
    }

    /// The seasons deck the game's loading screens and title menu as well as the launcher, so
    /// both show them, under Interface, and Interface's defaults put them back (not the
    /// launcher's own category's).
    #[test]
    fn seasonal_settings_are_in_both_hosts_and_reset_with_interface() {
        let mut config = Config::default();
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            for search in ["seasonal", "christmas"] {
                let mut view = SettingsView { search: search.into(), ..Default::default() };
                let (_, texts) = frame(&mut view, &mut config, &host);
                assert!(texts.iter().any(|text| text == "SEASONAL EFFECTS"), "{search} in_game={in_game}: {texts:?}");
                assert!(texts.iter().any(|text| text == "SEASONAL THEME"), "{search} in_game={in_game}");
            }
            let mut view = SettingsView::default();
            view.open(Category::Interface);
            host.height = Some(1600.0);
            let (_, texts) = frame(&mut view, &mut config, &host);
            assert!(texts.iter().any(|text| text == "SEASONAL EFFECTS"), "in_game={in_game}: {texts:?}");
        }
        config.launcher.seasonal_effects = false;
        config.launcher.seasonal_theme = SeasonalTheme::NewYear;
        restore(Category::Launcher, &mut config);
        assert!(!config.launcher.seasonal_effects);
        assert_eq!(config.launcher.seasonal_theme, SeasonalTheme::NewYear);
        restore(Category::Interface, &mut config);
        assert!(config.launcher.seasonal_effects);
        assert_eq!(config.launcher.seasonal_theme, SeasonalTheme::Automatic);
    }

    /// The switches for what used to be fixed: each in its category in both hosts, found by
    /// searching, and put back by its own category's defaults (the frame rate counter by
    /// Display's, though it is kept with the graphics).
    #[test]
    fn the_new_switches_have_rows_search_and_defaults() {
        let rows = [
            (Category::Interface, "STRATEGIC ICONS", "icons"),
            (Category::Interface, "RANGES", "radar"),
            (Category::Accessibility, "SCREEN SHAKE", "shake"),
            (Category::Graphics, "GROUND IN THE WIND", "grass"),
            (Category::Sound, "UNIT REPLIES", "acknowledgements"),
            (Category::Display, "FRAME RATE COUNTER", "fps"),
        ];
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            host.height = Some(2400.0);
            let mut config = Config::default();
            for (category, label, word) in rows {
                let mut view = SettingsView::default();
                view.open(category);
                let (_, texts) = frame(&mut view, &mut config, &host);
                assert!(texts.iter().any(|text| text == label), "{label} in {category:?}: {texts:?}");
                let mut view = SettingsView { search: word.into(), ..Default::default() };
                let (_, texts) = frame(&mut view, &mut config, &host);
                assert!(texts.iter().any(|text| text == label), "{word} finds {label}: {texts:?}");
            }
            assert_eq!(config, Config::default(), "browsing changes nothing");
        }
        let mut config = Config::default();
        config.gameplay.strategic_icons = false;
        config.gameplay.range_overlays = ta_config::RangeOverlays::Sensors;
        config.gameplay.screen_shake = false;
        config.graphics.ground_life = false;
        config.graphics.show_frame_rate = true;
        config.audio.unit_replies = false;
        restore(Category::Graphics, &mut config);
        assert!(config.graphics.ground_life && config.graphics.show_frame_rate, "Graphics' defaults leave Display's counter");
        restore(Category::Display, &mut config);
        assert!(!config.graphics.show_frame_rate);
        for category in [Category::Interface, Category::Accessibility, Category::Sound] {
            restore(category, &mut config);
        }
        assert_eq!(config, Config::default());
    }

    /// ENABLE EXPERIMENTAL FEATURES: the launcher's alone, found by searching for it there and
    /// never in the game's options, and only while the launcher has a feature being tried out;
    /// off as it comes, and off again with the launcher's defaults.
    #[test]
    fn experimental_features_are_the_launchers_and_off_by_default() {
        let mut config = Config::default();
        assert!(!config.launcher.experimental_features);
        for (in_game, experimental) in [(false, true), (true, true), (false, false)] {
            let mut host = host();
            host.in_game = in_game;
            host.experimental = experimental;
            let mut view = SettingsView { search: "experimental".into(), ..Default::default() };
            let (_, texts) = frame(&mut view, &mut config, &host);
            let shown = texts.iter().any(|text| text == "ENABLE EXPERIMENTAL FEATURES");
            assert_eq!(shown, !in_game && experimental, "in_game={in_game} experimental={experimental}: {texts:?}");
        }
        config.launcher.experimental_features = true;
        restore(Category::Interface, &mut config);
        assert!(config.launcher.experimental_features, "not Interface's");
        restore(Category::Launcher, &mut config);
        assert!(!config.launcher.experimental_features);
    }

    #[test]
    fn themed_launcher_cursor_is_searchable_only_in_launcher_and_resets_with_launcher() {
        let mut config = Config::default();
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            let mut view = SettingsView { search: "themed launcher cursors".into(), ..Default::default() };
            let (_, texts) = frame(&mut view, &mut config, &host);
            assert_eq!(texts.iter().any(|text| text == "THEMED LAUNCHER CURSORS"), !in_game);
        }
        config.launcher.themed_cursor = false;
        restore(Category::Interface, &mut config);
        assert!(!config.launcher.themed_cursor);
        restore(Category::Launcher, &mut config);
        assert!(config.launcher.themed_cursor);
    }

    /// The graphics' RESTORE DEFAULTS, and RESET ALL SETTINGS, put the graphics settings back but
    /// keep the units' skins (the Skins page's) and what the graphics card found can do.
    #[test]
    fn graphics_defaults_keep_the_skins_and_the_cards_ray_tracing() {
        let mut config = Config::default();
        config.graphics.unit_skin = "builtin:tiger".into();
        config.graphics.enemy_unit_skin = "builtin:desert".into();
        config.graphics.gpu = "NVIDIA GeForce RTX 4080".into();
        config.graphics.gpu_ray_tracing = true;
        config.graphics.ray_tracing = true;
        config.graphics.bloom = false;
        let kept = |g: &Graphics| (g.unit_skin.clone(), g.enemy_unit_skin.clone(), g.gpu.clone(), g.gpu_ray_tracing);
        let before = kept(&config.graphics);
        restore(Category::Graphics, &mut config);
        assert_eq!(kept(&config.graphics), before);
        assert!(!config.graphics.ray_tracing && config.graphics.bloom, "the settings themselves come back");
        config.graphics.ray_tracing = true;
        restore_all(&mut config);
        assert_eq!(kept(&config.graphics), before);
        assert!(!config.graphics.ray_tracing);
        // (The card's own line is not "no hardware ray tracing" after a reset.)
        let mut view = SettingsView::default();
        view.open(Category::Graphics);
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(!texts.iter().any(|text| text == "This graphics card has no hardware ray tracing"));
    }

    /// Every setting goes back to its default (RESET ALL SETTINGS, each category's RESTORE DEFAULTS
    /// after another): each value of the settings file is made another, one at a time, and comes back,
    /// but for those that are no setting of these pages, which stay as they are. A setting added
    /// later without a place in `restore` fails here.
    #[test]
    fn every_setting_goes_back_to_its_default() {
        use toml::Value;
        // The player's name and language, what the last games joined and hosted were called, what the
        // player has been told; the skins, and what the graphics card found can do; the launcher's
        // window and its news; where updates are asked for.
        const KEPT: [(&str, &str); 14] = [
            ("gameplay", "player_name"), ("gameplay", "language"), ("gameplay", "join_address"), ("gameplay", "host_port"), ("gameplay", "host_title"), ("gameplay", "recent_games"), ("gameplay", "companion_hint_shown"),
            ("graphics", "gpu"), ("graphics", "gpu_ray_tracing"), ("graphics", "unit_skin"), ("graphics", "enemy_unit_skin"),
            ("launcher", "maximized"), ("launcher", "seen_version"),
            ("updates", "url"),
        ];
        let file = Value::try_from(Config::default()).unwrap();
        let with = |section: &str, key: &str, value: Value| -> Result<Config, toml::de::Error> {
            let mut file = file.clone();
            file[section][key] = value;
            file.try_into()
        };
        for section in ["gameplay", "graphics", "audio", "launcher", "updates"] {
            for (key, value) in file[section].as_table().unwrap() {
                let others: Vec<Value> = match value {
                    Value::Boolean(on) => vec![Value::Boolean(!on)],
                    Value::Integer(n) => vec![Value::Integer(n + 1)],
                    Value::Float(x) => vec![Value::Float(x + 0.25)],
                    Value::Array(_) => vec![Value::Array(vec![Value::String("another".into())]), Value::Array(vec![Value::Table(Default::default())])],
                    // (A choice: the ones there are, as reading an unknown one lists them.)
                    Value::String(_) => match with(section, key, Value::String("another".into())) {
                        Ok(_) => vec![Value::String("another".into())],
                        Err(e) => e.to_string().split('`').map(|word| Value::String(word.to_string())).collect(),
                    },
                    other => panic!("{section}.{key}: {other:?}"),
                };
                let changed = others.into_iter().filter_map(|other| with(section, key, other).ok()).find(|config| *config != Config::default());
                let Some(changed) = changed else { panic!("{section}.{key}: no other value of {value:?} found") };
                let mut config = changed.clone();
                restore_all(&mut config);
                if KEPT.contains(&(section, key.as_str())) {
                    assert_eq!(config, changed, "{section}.{key} is no setting of these pages: it stays");
                } else {
                    assert_eq!(config, Config::default(), "{section}.{key} goes back to its default");
                }
            }
        }
    }

    /// The settings in a window `pixels` large, scrolling, as the game and the launcher run them: the
    /// interface's scale is the next frame's zoom, and the pointer's place comes in that zoom's points.
    struct Window {
        ctx: egui::Context,
        view: SettingsView,
        config: Config,
        pixels: egui::Vec2,
        time: f64,
    }

    /// A control with a number as last drawn: what it is, its number and its place in the window's pixels,
    /// and whether a label in words names it.
    #[derive(Clone, Copy, Debug)]
    struct Numbered {
        role: egui::accesskit::Role,
        value: f64,
        rect: egui::Rect,
        named: bool,
    }

    impl Window {
        fn new(category: Category, pixels: egui::Vec2) -> Window {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            ctx.enable_accesskit();
            let mut view = SettingsView::default();
            view.open(category);
            let mut window = Window { ctx, view, config: Config::default(), pixels, time: 1.0 };
            window.settle();
            window
        }

        /// A frame with `events`: its controls with a number, down the page.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Numbered> {
            self.ctx.set_zoom_factor(self.config.gameplay.ui_scale);
            self.time += 1.0 / 60.0;
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.pixels / self.ctx.zoom_factor())),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            };
            let mut host = host();
            host.height = None;
            let (view, config) = (&mut self.view, &mut self.config);
            let mut output = self.ctx.run_ui(raw, |ui| {
                crate::scroll::show(ui, ScrollArea::vertical().auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| view.show(ui, config, &host));
            });
            output.textures_delta.clear();
            let zoom = self.ctx.zoom_factor();
            let nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
            let mut found: Vec<Numbered> = nodes
                .iter()
                .filter_map(|(_, node)| {
                    let at = node.bounds()?;
                    let rect = egui::Rect::from_min_max(egui::pos2(at.x0 as f32, at.y0 as f32), egui::pos2(at.x1 as f32, at.y1 as f32)) * zoom;
                    let words = |id| nodes.iter().find(|(other, _)| other == id).and_then(|(_, label)| label.value().or(label.label()));
                    let named = node.labelled_by().iter().any(|id| words(id).is_some_and(|words| !words.is_empty()));
                    Some(Numbered { role: node.role(), value: node.numeric_value()?, rect, named })
                })
                .collect();
            found.sort_by(|a, b| (a.rect.min.y, a.rect.min.x).partial_cmp(&(b.rect.min.y, b.rect.min.x)).unwrap());
            found
        }

        fn settle(&mut self) -> Vec<Numbered> {
            for _ in 0..5 {
                self.frame(Vec::new());
            }
            self.frame(Vec::new())
        }

        /// The first control of the kind `role` down the page.
        fn first(&mut self, role: egui::accesskit::Role) -> Numbered {
            *self.settle().iter().find(|c| c.role == role).expect("the control is there")
        }

        /// The pointer's events at `at`, in the window's pixels: moved there, and its button as `down` says.
        fn pointer(&mut self, at: egui::Pos2, down: Option<bool>) -> Vec<Numbered> {
            let pos = (at.to_vec2() / self.ctx.zoom_factor()).to_pos2();
            let mut events = vec![egui::Event::PointerMoved(pos)];
            events.extend(down.map(|pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }));
            self.frame(events)
        }

        fn key(&mut self, key: Key, pressed: bool) -> Vec<Numbered> {
            self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }])
        }
    }

    use egui::accesskit::Role;

    /// Every slider says which setting it is, by its row's label, beside it and under it: a screen reader
    /// had a percentage to read out, and nothing more.
    #[test]
    fn every_slider_is_named_by_its_row() {
        let mut sliders = 0;
        for category in Category::shown(true) {
            for width in [1200.0, 420.0] {
                for slider in Window::new(category, vec2(width, 6000.0)).settle().iter().filter(|c| c.role == Role::Slider) {
                    assert!(slider.named, "{} at {width}: {slider:?}", category.label());
                    sliders += 1;
                }
            }
        }
        assert!(sliders > 20, "{sliders} sliders");
    }

    /// INTERFACE SCALE under the mouse: its number goes with the pointer while it is held and the page
    /// stays as it is; let go, the page takes the scale the pointer was at, and keeps it. (A nudge of
    /// 12 pixels ran off to 190% by itself, the page jumping about.)
    #[test]
    fn the_interface_scale_is_taken_as_its_slider_is_let_go() {
        let mut window = Window::new(Category::Accessibility, vec2(1920.0, 1080.0));
        let slider = window.first(Role::Slider);
        assert_eq!(slider.value, 1.0, "the first of ACCESSIBILITY: {slider:?}");
        // (A fifth of the way along it is 100% of 75 to 200%.)
        let knob = egui::pos2(slider.rect.min.x + slider.rect.width() * 0.2, slider.rect.center().y);
        window.pointer(knob, Some(true));
        let mut shown = Vec::new();
        for step in 1..=12 {
            shown.push(window.pointer(knob + vec2(step as f32, 0.0), None).iter().find(|c| c.role == Role::Slider).copied().unwrap());
        }
        let at = shown.last().unwrap().value;
        assert!((1.0..=1.15).contains(&at) && at > 1.0, "12 pixels are a few percent: {shown:?}");
        for _ in 0..10 {
            let held = window.frame(Vec::new());
            assert_eq!(held.iter().find(|c| c.role == Role::Slider).map(|c| (c.value, c.rect)), Some((at, slider.rect)), "held still: still");
            assert_eq!(window.config.gameplay.ui_scale, 1.0, "not taken while it is held");
        }
        window.pointer(knob + vec2(12.0, 0.0), Some(false));
        assert_eq!(window.config.gameplay.ui_scale, at as f32, "taken as it is let go");
        let after = window.settle();
        assert_eq!(window.config.gameplay.ui_scale, at as f32, "and kept");
        assert!((window.ctx.zoom_factor() as f64 - at).abs() < 0.001);
        assert!(after.iter().any(|c| c.role == Role::Slider && (c.value - at).abs() < 0.001));
        // A click on the rail's end goes there and no further.
        let slider = window.first(Role::Slider);
        let end = egui::pos2(slider.rect.max.x - 2.0, slider.rect.center().y);
        window.pointer(end, Some(true));
        for _ in 0..4 {
            window.frame(Vec::new());
        }
        window.pointer(end, Some(false));
        window.settle();
        assert_eq!(window.config.gameplay.ui_scale, 2.0);
    }

    /// With the arrow keys a step is taken as the key is let go, a held key's steps at once; the slider
    /// keeps the keyboard's focus, and stays in sight, as the page turns to its narrow form.
    #[test]
    fn the_interface_scale_is_stepped_with_the_arrow_keys() {
        let mut window = Window::new(Category::Accessibility, vec2(1280.0, 720.0));
        let slider = window.first(Role::Slider);
        // (The focus as a click on the rail leaves it: none. Given here as Tab would.)
        let at = (slider.rect.center().to_vec2() / window.ctx.zoom_factor()).to_pos2();
        let id = window.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, widgets)| widgets.iter()).find(|w| w.sense.senses_drag() && w.rect.center().distance(at) < 1.0).map(|w| w.id)).expect("the slider's own id");
        window.ctx.memory_mut(|m| m.request_focus(id));
        window.frame(Vec::new());
        for step in 1..=20 {
            let was = window.config.gameplay.ui_scale;
            window.key(Key::ArrowRight, true);
            window.frame(Vec::new());
            assert_eq!(window.config.gameplay.ui_scale, was, "not while the key is down");
            window.key(Key::ArrowRight, false);
            let now = window.config.gameplay.ui_scale;
            assert!((now - (1.0 + step as f32 * 0.05)).abs() < 0.001, "step {step}: {now}");
            let slider = *window.settle().iter().find(|c| c.role == Role::Slider).unwrap();
            assert_eq!(window.ctx.memory(|m| m.focused()), Some(id), "the focus stays on it at {now}");
            assert!(slider.rect.min.y >= 0.0 && slider.rect.max.y <= 720.0, "in sight at {now}: {slider:?}");
        }
        assert_eq!(window.config.gameplay.ui_scale, 2.0);
        // Held: its steps are shown as they come and taken together.
        window.key(Key::ArrowLeft, true);
        let repeat = |window: &mut Window| window.key(Key::ArrowLeft, true);
        repeat(&mut window);
        let shown = repeat(&mut window);
        assert!(shown.iter().any(|c| c.role == Role::Slider && (c.value - 1.85).abs() < 0.001), "{shown:?}");
        assert_eq!(window.config.gameplay.ui_scale, 2.0);
        window.key(Key::ArrowLeft, false);
        assert!((window.config.gameplay.ui_scale - 1.85).abs() < 0.001);
    }

    /// A number typed is taken whole, on Enter: 150 in INTERFACE SCALE's box is 150% (it was read as
    /// 15000% and held to 200%), and 1920 a window's width (its first digit made the window 640 wide).
    #[test]
    fn a_number_typed_is_taken_whole() {
        let click = |window: &mut Window, at: egui::Pos2| {
            window.pointer(at, Some(true));
            window.pointer(at, Some(false));
            window.frame(Vec::new());
        };
        let mut window = Window::new(Category::Accessibility, vec2(1920.0, 1080.0));
        let number = window.first(Role::SpinButton);
        click(&mut window, number.rect.center());
        for digit in ["1", "5", "0"] {
            window.frame(vec![egui::Event::Text(digit.into())]);
            assert_eq!(window.config.gameplay.ui_scale, 1.0, "not before it is whole");
        }
        window.key(Key::Enter, true);
        window.key(Key::Enter, false);
        window.settle();
        assert_eq!(window.config.gameplay.ui_scale, 1.5);

        let mut window = Window::new(Category::Display, vec2(1920.0, 1080.0));
        (window.config.graphics.width, window.config.graphics.height) = (1700, 900);
        let number = window.first(Role::SpinButton);
        assert_eq!(number.value, 1700.0);
        click(&mut window, number.rect.center());
        for digit in ["1", "9", "2", "0"] {
            window.frame(vec![egui::Event::Text(digit.into())]);
            assert_eq!(window.config.graphics.width, 1700, "not before it is whole");
        }
        window.key(Key::Enter, true);
        window.key(Key::Enter, false);
        assert_eq!((window.config.graphics.width, window.config.graphics.height), (1920, 900));
        // Dragged: as it is let go.
        let number = window.first(Role::SpinButton);
        let at = number.rect.center();
        window.pointer(at, Some(true));
        for step in 1..=20 {
            window.pointer(at - vec2(step as f32 * 2.0, 0.0), None);
            assert_eq!(window.config.graphics.width, 1920, "not while it is dragged");
        }
        window.pointer(at - vec2(40.0, 0.0), Some(false));
        assert!((1700..1900).contains(&window.config.graphics.width), "about four pixels a point: {}", window.config.graphics.width);
    }

    #[test]
    fn a_name_the_profile_cannot_take_is_said_at_once() {
        let taken = vec!["Second".to_string()];
        assert_eq!(name_problem("First", &taken), None);
        assert!(name_problem("  second ", &taken).is_some_and(|problem| problem.contains("Second")));
        assert!(name_problem("   ", &taken).is_some());
        let mut view = SettingsView::default();
        view.set_taken_names(taken);
        view.open(Category::Gameplay);
        let mut config = Config::default();
        config.gameplay.player_name = "SECOND".into();
        let mut host = host();
        host.in_game = false;
        let (_, texts) = frame(&mut view, &mut config, &host);
        assert!(texts.iter().any(|text| text.starts_with("Another commander on this device is called Second.")), "{texts:?}");
        config.gameplay.player_name = "Third".into();
        let (_, texts) = frame(&mut view, &mut config, &host);
        assert!(!texts.iter().any(|text| text.starts_with("Another commander")));
    }

    /// OPTIMISE FOR THIS PC: at the top of GRAPHICS where its host gives it (the launcher), each
    /// setting APPLY changes listed, found by a search, its APPLY asked of the host; once applied,
    /// what it changed and UNDO; without a run, QUICK RUN, held with why in words. The game's
    /// options show none.
    #[test]
    fn optimise_for_this_pc_is_the_launchers_and_asks_its_host() {
        use ta_config::benchmark::{Note, Recommendation};
        use crate::benchmark::{Optimise, Optimised};
        let rec = Recommendation { level: Preset::Medium, msaa: 2, render_scale: 1.0, vsync: true, unit_limit: 5_000, target_fps: 60.0, expected_fps: 68.0, notes: vec![Note::GpuBound] };
        let words = "The benchmark run yesterday recommends Medium graphics for this computer.";
        let mut launcher = host();
        launcher.in_game = false;
        launcher.optimise = Some(Optimise { recommendation: Some((&rec, words)), none: "", undo: None, held: None });
        let mut view = SettingsView::default();
        view.open(Category::Graphics);
        let mut config = Config::default();
        let has = |texts: &[String], words: &str| texts.iter().any(|text| text == words);
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        for words in ["OPTIMISE FOR THIS PC", words, "WHAT APPLY CHANGES", "SHADOWS", "Medium", "APPLY THESE SETTINGS", "BENCHMARK REPORT"] {
            assert!(has(&texts, words), "{words}: {texts:?}");
        }
        // APPLY is asked of the host (which keeps the settings before it, for UNDO).
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut time = 10.0;
        let mut step = |view: &mut SettingsView, config: &mut Config, events: Vec<egui::Event>| {
            time += 0.1;
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(time), events, ..Default::default() };
            let mut changes = Changes::default();
            let mut output = ctx.run_ui(raw, |ui| changes = view.show(ui, config, &launcher));
            output.textures_delta.clear();
            let button = output.shapes.iter().find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == "APPLY THESE SETTINGS" => Some(text.galley.rect.translate(text.pos.to_vec2()).center()),
                _ => None,
            });
            (changes, button)
        };
        let mut at = None;
        for _ in 0..3 {
            at = step(&mut view, &mut config, Vec::new()).1;
        }
        let at = at.expect("APPLY THESE SETTINGS drawn");
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        step(&mut view, &mut config, vec![egui::Event::PointerMoved(at), press(true)]);
        let (changes, _) = step(&mut view, &mut config, vec![press(false)]);
        assert_eq!(changes.optimise, Some(Optimised::Apply));
        assert_eq!(config.graphics, Config::default().graphics, "the host applies it, not the screen");
        // Found by a search.
        view.set_search("benchmark");
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        assert!(has(&texts, "OPTIMISE FOR THIS PC"), "{texts:?}");
        view.set_search("");
        // Applied, the settings before it kept by the host: what APPLY changed, and UNDO.
        let before = config.graphics.clone();
        rec.apply(&mut config.graphics, &mut config.gameplay.unit_limit);
        launcher.optimise = Some(Optimise { recommendation: Some((&rec, words)), none: "", undo: Some((&before, config.gameplay.unit_limit)), held: None });
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        for words in ["WHAT APPLY CHANGED", "✔ APPLIED", "UNDO"] {
            assert!(has(&texts, words), "{words}: {texts:?}");
        }
        assert!(!has(&texts, "APPLY THESE SETTINGS"));
        // No run of this computer: why, and QUICK RUN, held with why it cannot run now.
        launcher.optimise = Some(Optimise { recommendation: None, none: "No benchmark of this computer yet.", undo: None, held: Some("The game is running. Close it to run the benchmark.") });
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        for words in ["No benchmark of this computer yet.", "QUICK RUN", "The game is running. Close it to run the benchmark."] {
            assert!(has(&texts, words), "{words}: {texts:?}");
        }
        // The game's options: none.
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(!has(&texts, "OPTIMISE FOR THIS PC") && has(&texts, "CAMERA"), "{texts:?}");
    }

    #[test]
    fn file_dialogs_stand_over_the_hosts_window() {
        let ctx = egui::Context::default();
        assert!(!format!("{:?}", file_dialog(&ctx)).contains("over the launcher"), "none given: a dialog of its own");
        set_dialog_parent(&ctx, rfd::FileDialog::new().set_title("over the launcher"));
        assert!(format!("{:?}", file_dialog(&ctx)).contains("over the launcher"), "the host's dialog is the one built on");
    }

    /// Displays as the player knows them: Windows' numbered as its display settings number them,
    /// other systems' names as they are.
    #[test]
    fn displays_are_named_as_the_player_knows_them() {
        assert_eq!(display_name(r"\\.\DISPLAY2"), "Display 2");
        assert_eq!(display_name(r"\\.\DISPLAY12"), "Display 12");
        assert_eq!(display_name("DELL U2720Q"), "DELL U2720Q");
        assert_eq!(display_name("DP-1"), "DP-1");
        assert_eq!(display_name(r"\\.\DISPLAY"), "DISPLAY", "no number: as it is");
    }

    /// COMPANION DISPLAY offers AUTOMATIC and the displays the game knows of; one chosen and since
    /// unplugged is offered still (said so), and so is AUTOMATIC to go back to, in the launcher too.
    #[test]
    fn the_companion_display_is_chosen_among_those_connected() {
        let has = |texts: &[String], words: &str| texts.iter().any(|text| text == words);
        let displays = vec![(r"\\.\DISPLAY1".to_string(), "Display 1 · 2560 × 1440".to_string()), (r"\\.\DISPLAY2".to_string(), "Display 2 · 1920 × 1080".to_string())];
        let mut config = Config::default();
        config.gameplay.companion_display = r"\\.\DISPLAY3".into();
        let mut view = SettingsView::default();
        view.set_search("companion display");
        let mut game = host();
        game.displays = &displays;
        let (_, texts) = frame(&mut view, &mut config, &game);
        assert!(has(&texts, "COMPANION DISPLAY") && has(&texts, "Display 3 (not connected)"), "{texts:?}");
        config.gameplay.companion_display = r"\\.\DISPLAY2".into();
        let (_, texts) = frame(&mut view, &mut config, &game);
        assert!(has(&texts, "Display 2 · 1920 × 1080"), "{texts:?}");
        config.gameplay.companion_display.clear();
        let (_, texts) = frame(&mut view, &mut config, &host());
        assert!(has(&texts, "AUTOMATIC"), "{texts:?}");
    }

    #[test]
    fn aspect_labels() {
        assert_eq!(aspect_label(1920, 1080), Some("16:9"));
        assert_eq!(aspect_label(1366, 768), Some("16:9"));
        assert_eq!(aspect_label(1920, 1200), Some("16:10"));
        assert_eq!(aspect_label(3440, 1440), Some("21:9"));
        assert_eq!(aspect_label(1024, 768), Some("4:3"));
        assert_eq!(aspect_label(1000, 100), None);
    }
}
