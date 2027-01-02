//! The settings screen the game's options and the launcher share: the categories down the side,
//! each setting on a row of its own (its name on the left, the control on the right, and an arrow
//! back where it is not as it came), and a [`plaque`] that says what the one looked at does; in
//! CONTROLS the keyboard, drawn ([`board`]). A search goes over every setting. Changes are made to
//! the [`Config`] at once; the host applies what [`SettingsView::show`] says changed and saves.

mod board;
mod own;
mod plaque;
mod wall;

use crate::tooltip::TooltipExt as _;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use egui::emath::TSTransform;
use egui::{
    Align, Color32, CornerRadius, DragValue, Frame, Id, Key, Label, Layout, Margin, Modifiers, Rect, Response, RichText, ScrollArea, Sense, Shape,
    Slider, TextEdit, Ui, UiBuilder, Vec2, pos2, vec2,
};
use ta_config::{
    ArtStyle, Audio, BuildTooltips, CameraStyle, Config, Driving, Experience, Gameplay, Graphics, HealthBars, Keys, Launcher, MenuBackdrop, MenuTheme, Movement, OnPlay, OrderButton, Preset, Quality,
    RadialOpens, RangeOverlays, Reflections, SeasonalTheme, Soundtrack, TimeOfDay, UserMusic, WindowMode, limits,
};

use crate::i18n::{n, t, tf};
use crate::keys::{self, Capture, Caught};
use crate::theme::*;
use crate::widgets::{self, ActionButton, ListLook as _, NavIcon, caption};
use crate::screen::{self, Screen, by};
use crate::steel::{self, Works};
use crate::{metal, motion};

use board::{Asked, Board};
use own::Changed;
use plaque::{Said, Told};
use wall::Wall;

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
            Category::Gameplay => n("Classic TA or TA Reborn, your name, how units move and how many there may be, saving and the coach"),
            Category::Controls => n("Mouse buttons, scrolling, the gamepad and every key"),
            Category::Interface => n("Language, health bars, icons, the classic interface and the seasons"),
            Category::Accessibility => n("Readability, motion, flashes, cursors and message timing"),
            Category::Graphics => n("Detail, antialiasing, effects, lighting and the camera"),
            Category::Display => n("Resolution, window and frame rate"),
            Category::Sound => n("Volumes, units' replies, and how many sounds play at once"),
            Category::Launcher => n("When the game starts, the launcher's music and sounds, updates and its pointers"),
        }
    }

    pub fn icon(self) -> NavIcon {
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
    /// The height of the whole screen, its list scrolling within it; None: as tall as all of its
    /// settings, for the host to scroll (as it does below [`compact`]'s width).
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

/// How a host with a page of its own for the settings has them stand on it: their categories on the wall, the settings
/// on a great screen, what they do on another ([`SettingsView::stand`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// How heavy the page's steel is ([`crate::screen`]).
    pub weight: f32,
    /// How wide the screen beside the list is ([`stands_beside`]); None: it stands under the list.
    pub aside: Option<f32>,
    /// The host has a picture to show with what is told of GRAPHICS ([`SettingsView::pictured`]).
    pub picture: bool,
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
    /// A volume was set and let go of: the host may let it be heard.
    pub heard: Option<Volume>,
}

/// A volume of SOUND's, or the launcher's music's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Master,
    Music,
    Effects,
    Voices,
    Launcher,
}

/// Width of the categories' column, at least; wider, up to SIDEBAR_MOST, for a name that would
/// be shrunk to fit (a language's long word: BARRIEREFREIHEIT), where the list keeps LIST_LEAST
/// beside it ([`SettingsView::sidebar_width`]).
const SIDEBAR: f32 = 204.0;
const SIDEBAR_MOST: f32 = 256.0;
const LIST_LEAST: f32 = 560.0;
/// From this width the categories have their names beside the list; below it their signs alone, in
/// a column this wide.
const NAMED: f32 = 760.0;
const SIGNS: f32 = 52.0;
/// A list this wide has the plaque beside it in place of under it, a third of the room.
const BESIDE: f32 = 824.0;
/// Between the list and what stands under it.
const GAP: f32 = space::S;
/// The plaque under the list, at least and at most, and in the search and CHANGED, where any
/// setting may come next.
const STRIP: RangeInclusive<f32> = 42.0..=84.0;
const STRIP_OF_ANY: f32 = 74.0;
/// Between the categories and CHANGED, and the least of the column's foot, RESTORE DEFAULTS there.
const SEAM: f32 = 14.0;
const FOOT: f32 = 40.0;
/// The categories' column for names the longest of which is `longest` wide at full size, beside a
/// list in what is left of `room` ([`SettingsView::sidebar_width`]).
fn sidebar_width(longest: f32, room: f32) -> f32 {
    (longest.ceil() + 92.0).clamp(SIDEBAR, SIDEBAR_MOST).min(room - space::XXL - LIST_LEAST).max(SIDEBAR)
}
/// Below this width categories become a selector above the settings, whose words stand under their
/// names. Hosts then scroll the complete page, so increasing the UI scale never leaves a fixed
/// sidebar over the controls.
pub fn compact(width: f32) -> bool {
    width < 600.0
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
    /// The action whose button the wait began on with the keys: it has the focus back as that ends.
    waited_on: Option<&'static str>,
    /// Editing a resolution of one's own.
    custom_resolution: bool,
    /// "Restore defaults" clicked once, for this category, and whether all of its question has been brought into sight.
    confirm_reset: Option<Category>,
    question_seen: bool,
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
    /// What is not as it came, as this frame began.
    changed: Changed,
    /// CHANGED is shown: what was changed as it was opened, so that a setting put back stays in
    /// sight, its mark gone.
    only: Option<Vec<&'static str>>,
    /// The frame a host last drew the search box itself ([`SettingsView::search_box`]).
    search_hosted: Option<u64>,
    /// What the plaque speaks of: the row the pointer or the keys were last on (none yet: what is
    /// listed); what it says, and since when.
    told: Option<Told>,
    says: Told,
    says_since: f64,
    /// The keys chose it last, not the pointer; and what they were on.
    by_keys: bool,
    keys_on: Option<Id>,
    /// How tall the plaque under the list is for a category's words, by how wide.
    strip: Option<(Category, f32, f32)>,
    /// The categories stand beside the list as signs alone (too narrow a page for their names).
    signs_alone: bool,
    board: Board,
    /// The row the drawn keyboard led to: to be brought into sight, and lit since when.
    go: Option<&'static str>,
    led: Option<(&'static str, f64)>,
    /// A volume set with the keys or typed, to be heard once they rest; one to be heard now.
    hearing: Option<(Volume, f64)>,
    heard: Option<Volume>,
    /// The settings are only being listed ([`SettingsView::every`]): each is noted here, none drawn.
    listing: Option<Vec<Setting>>,
    /// How they stand on their host's page this frame ([`SettingsView::stand`]), and where its picture goes.
    standing: Option<Standing>,
    pictured: Option<Screen>,
    /// RESTORE DEFAULTS is the host's, in its page's head ([`SettingsView::leave_restoring`]).
    host_restores: bool,
    /// The keys go into the list, to the first thing in it.
    enters: bool,
}

/// A setting (or an action's key), for a host that has a search of its own ([`SettingsView::every`]):
/// where it is, its name as shown, what its row says it does (an action's: its key; may be empty), and
/// all it is found by, in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub category: Category,
    pub name: String,
    pub hint: String,
    pub words: String,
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
        (self.confirm_reset, self.confirm_keys) = (None, false);
        (self.only, self.told) = (None, None);
        self.board.rest();
    }

    /// Shows what the player changed, whatever its category.
    pub fn show_changed(&mut self) {
        self.open(self.category);
        self.only = Some(self.changed.names());
    }

    /// The search box, `width` wide, for a host that has it in its page's head: the settings leave
    /// out their own in the frame it is drawn.
    pub fn search_box(&mut self, ui: &mut Ui, width: f32) -> Response {
        self.search_hosted = Some(ui.ctx().cumulative_frame_nr());
        self.search_field(ui, width)
    }

    /// Searches for `text` (captures).
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    /// What a host's own search field, drawn this frame under the settings' name for it ([`search_id`]), has in it.
    pub fn searched(&mut self, ctx: &egui::Context, text: &str) {
        self.search_hosted = Some(ctx.cumulative_frame_nr());
        if text != self.search {
            self.search = text.to_string();
            self.only = None;
            self.switched(ctx);
        }
        self.search_focused = ctx.memory(|m| m.has_focus(search_id()));
    }

    /// The keys go on into the list, to the first thing in it (from a host's search field).
    pub fn enter_the_list(&mut self) {
        self.enters = true;
    }

    /// The settings stand on a page of their host's own in the frame to come: as `standing` says.
    pub fn stand(&mut self, standing: Standing) {
        self.standing = Some(standing);
    }

    /// Where the host's picture goes ([`Standing::picture`]), as the settings were just drawn: a screen for it to draw.
    pub fn pictured(&self) -> Option<Screen> {
        self.pictured
    }

    /// RESTORE DEFAULTS is the host's, who asks itself whether a category is to be put back ([`SettingsView::restorable`],
    /// [`restore_category`]): the settings have none of their own.
    pub fn leave_restoring(&mut self) {
        self.host_restores = true;
    }

    /// The category RESTORE DEFAULTS would put back: the one shown, not among a search's settings or CHANGED's.
    pub fn restorable(&self) -> Option<Category> {
        (!self.apart()).then_some(self.category)
    }

    /// Settings were put back by the host: a key being waited for is waited for no more.
    pub fn put_back(&mut self) {
        (self.waiting, self.waited_on) = (None, None);
    }

    /// What is in the search field, as typed.
    pub fn typed(&self) -> &str {
        &self.search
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

    /// Every setting there is, as the search finds them, for a host's own. Nothing is drawn, nor changed.
    pub fn every(ui: &mut Ui, config: &Config, host: &Host) -> Vec<Setting> {
        let mut view = SettingsView { listing: Some(Vec::new()), ..Default::default() };
        // (In a ui of its own, not one of `ui`'s: the controls after it there would be others for this frame, and
        // the one with the keys lose them.)
        let mut apart = Ui::new(ui.ctx().clone(), egui::Id::new("ta_ui::settings::every"), egui::UiBuilder::new().layer_id(ui.layer_id()).max_rect(ui.max_rect()).invisible());
        view.rows(&mut apart, &mut config.clone(), host, config, None, Fit::LISTED);
        view.listing.unwrap_or_default()
    }

    /// A key is awaited for an action: the keyboard is the settings' until it comes.
    pub fn capturing(&self) -> bool {
        self.waiting.is_some()
    }

    /// Awaits a key for `action`.
    pub fn capture(&mut self, action: &'static str) {
        self.waiting = Some(Capture::new(action));
        (self.waiting_shown, self.waited_on) = (None, None);
    }

    /// Draws the screen; returns what changed.
    pub fn show(&mut self, ui: &mut Ui, config: &mut Config, host: &Host) -> Changes {
        let before = config.clone();
        let came = config.as_it_came(host.native, host.gpu_kind);
        self.changed = Changed::of(config, &came, !host.in_game, host.experimental);
        self.in_launcher = !host.in_game;
        if host.in_game && self.category == Category::Launcher {
            self.category = Category::default();
        }
        let frame = ui.ctx().cumulative_frame_nr();
        if self.waiting_shown.is_some_and(|shown| shown + 1 < frame) {
            (self.waiting, self.waited_on) = (None, None);
        }
        // (A question is not left open behind the player's back: come back to, the page asks anew.)
        if crate::fresh::anew(ui.ctx(), Id::new("ta_ui::settings::shown")) {
            (self.confirm_reset, self.confirm_keys, self.told) = (None, false, None);
            self.board.rest();
            if let Some(only) = &mut self.only {
                *only = self.changed.names();
            }
        }
        let pressed = self.pressed(ui);
        self.keyboard(ui, &mut config.keys);
        self.looks_by(ui);
        self.pictured = None;
        self.signs_alone = false;
        match (host.height.filter(|_| !compact(ui.available_width())), self.standing.take()) {
            (Some(height), Some(standing)) => self.on_the_wall(ui, config, host, &came, standing, height, pressed),
            (Some(height), None) => self.fitted(ui, config, host, &came, height, pressed),
            (None, _) => {
                self.compact_navigation(ui);
                ui.add_space(space::XS);
                self.entering(ui, |view, ui| view.rows(ui, config, host, &came, None, Fit::LISTED));
                if !self.apart() && !self.host_restores {
                    ui.add_space(space::L);
                    self.restore_controls(ui, config, &came, ui.available_width());
                }
            }
        }
        if self.waiting_shown != Some(frame) {
            (self.waiting, self.waited_on) = (None, None);
        }
        // (Set with the keys a volume is heard once they rest, not at each of their steps.)
        let now = ui.input(|i| i.time);
        if let Some((volume, at)) = self.hearing {
            if now >= at {
                (self.hearing, self.heard) = (None, Some(volume));
            } else {
                ui.ctx().request_repaint_after_secs((at - now) as f32);
            }
        }
        // (Made whole one of the two by hand, they are of that one from now on.)
        if *config != before {
            config.note_experience();
        }
        let (g0, g1) = (&before.graphics, &config.graphics);
        Changes {
            audio: before.audio != config.audio,
            graphics: g0 != g1,
            display: (g0.width, g0.height, g0.window_mode, g0.vsync, g0.fps_limit) != (g1.width, g1.height, g1.window_mode, g1.vsync, g1.fps_limit),
            camera: g0.camera != g1.camera,
            optimise: self.optimised.take(),
            heard: self.heard.take(),
        }
    }

    /// The key the player just pressed, for what it does to be told: where CONTROLS is listed, no
    /// action waits for one, nothing is typed, and the key does nothing to the page itself.
    fn pressed(&mut self, ui: &Ui) -> Option<&'static str> {
        const THE_PAGES_OWN: [&str; 9] = ["Up", "Down", "Left", "Right", "Tab", "Enter", "Space", "PageUp", "PageDown"];
        let pressed = self.board.listen(ui)?;
        let free = self.lists_keys() && self.waiting.is_none() && !ui.ctx().text_edit_focused() && !THE_PAGES_OWN.contains(&pressed);
        let ours = ui.is_enabled() && ui.memory(|memory| memory.is_above_modal_layer(ui.layer_id()));
        (free && ours).then_some(pressed)
    }

    /// Takes note of which looks now, the pointer or the keys: the one that moved last.
    fn looks_by(&mut self, ui: &Ui) {
        let focused = ui.memory(|m| m.focused());
        if ui.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_pressed()) {
            self.by_keys = false;
        } else if focused != self.keys_on && focused.is_some() {
            self.by_keys = true;
        }
        self.keys_on = focused;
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
        self.empties(&ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(search_id()));
        }
    }

    /// Escape in the search box empties it.
    fn empties(&mut self, ctx: &egui::Context) {
        if self.search_focused && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.search.clear();
            self.switched(ctx);
        }
    }

    fn switched(&mut self, ctx: &egui::Context) {
        self.switched_at = ctx.input(|i| i.time);
        (self.confirm_reset, self.confirm_keys) = (None, false);
        self.told = None;
        self.board.rest();
    }

    fn searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    /// Settings of any category are listed (found by the search, or CHANGED's), under the headings
    /// of theirs.
    fn apart(&self) -> bool {
        self.searching() || self.only.is_some()
    }

    /// CONTROLS is listed, and the keyboard drawn under it.
    fn lists_keys(&self) -> bool {
        self.category == Category::Controls && !self.apart()
    }

    fn search_field(&mut self, ui: &mut Ui, width: f32) -> Response {
        self.empties(&ui.ctx().clone());
        let hint = tf("Search settings  ({key})", &[("key", &keys::named(ui.ctx(), egui::Modifiers::COMMAND, "F"))]);
        let search = widgets::search_field(ui, &mut self.search, &hint, width, Some(search_id()));
        if search.changed() {
            self.only = None;
            self.switched(ui.ctx());
        }
        self.search_focused = search.has_focus();
        search
    }

    fn compact_navigation(&mut self, ui: &mut Ui) {
        // (One over the other where they would be too narrow side by side.)
        let hosted = self.search_hosted == Some(ui.ctx().cumulative_frame_nr());
        let room = ui.available_width();
        let beside = !hosted && room >= 480.0;
        let half = ((room - space::S) / 2.0).floor();
        let mut navigation = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            if !hosted {
                self.search_field(ui, if beside { room - half - space::S } else { room });
            }
            let changed = |count: usize| if count == 0 { t("CHANGED").to_string() } else { format!("{}  ({count})", t("CHANGED")) };
            let shown = if self.only.is_some() { changed(self.changed.count()) } else { t(self.category.label()).to_string() };
            let list = egui::ComboBox::from_id_salt("ta_ui::settings::category").selected_text(shown).width(if beside { half } else { room }).height(420.0).show_list(ui, |ui| {
                for choice in Category::shown(self.in_launcher) {
                    if ui.selectable_label(!self.apart() && self.category == choice, t(choice.label())).clicked() {
                        self.open(choice);
                        self.switched(ui.ctx());
                    }
                }
                if ui.selectable_label(self.only.is_some(), changed(self.changed.count())).clicked() {
                    self.show_changed();
                    self.switched(ui.ctx());
                }
            });
            widgets::name_field(&list.response, "SETTINGS");
        };
        if beside {
            ui.horizontal(navigation);
        } else {
            navigation(ui);
        }
    }

    /// The screen in a height of its own: the categories down the side, and beside them the list to
    /// its foot with what stands under it.
    fn fitted(&mut self, ui: &mut Ui, config: &mut Config, host: &Host, came: &Config, height: f32, pressed: Option<&'static str>) {
        let room = ui.available_width();
        let named = room >= NAMED;
        self.signs_alone = !named;
        let (side, gap) = if named { (self.sidebar_width(ui), space::XXL) } else { (SIGNS, space::L) };
        // (Never so low that the categories have no room at their closest.)
        let hosted = self.search_hosted == Some(ui.ctx().cumulative_frame_nr());
        let least = self.categories() * 26.0 + SEAM + if named { FOOT + if hosted { 0.0 } else { 42.0 } } else { 0.0 };
        let (whole, _) = ui.allocate_exact_size(vec2(room, height.max(least).round()), Sense::hover());
        let column = Rect::from_min_max(whole.min, pos2(whole.min.x + side, whole.max.y));
        let mut list = Rect::from_min_max(pos2(column.max.x + gap, whole.min.y), whole.max);
        let mut sidebar = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::side").max_rect(column).layout(Layout::top_down(Align::Min)));
        let pointed = self.sidebar(&mut sidebar, config, came, named, hosted);
        // A seam between the categories and the list.
        ui.painter().add(metal::seam_down(column.max.x + gap / 2.0, whole.y_range()));
        if !named && !hosted {
            let mut over = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::over").max_rect(list).layout(Layout::top_down(Align::Min)));
            self.search_field(&mut over, list.width());
            list.min.y = over.min_rect().max.y + space::S;
        }
        self.sheet(ui, list, config, host, came, pointed, pressed);
    }

    /// How many entries the categories' column has, CHANGED's with them.
    fn categories(&self) -> f32 {
        Category::shown(self.in_launcher).count() as f32 + 1.0
    }

    /// The list of settings in `room`; under it (or beside it, with the width for that) the plaque
    /// that says what the one looked at does, and in CONTROLS the keyboard, drawn. `pointed`: what
    /// is looked at outside of it, told while it is; `pressed`: the key that just went down.
    #[allow(clippy::too_many_arguments)]
    fn sheet(&mut self, ui: &mut Ui, room: Rect, config: &mut Config, host: &Host, came: &Config, pointed: Option<Told>, pressed: Option<&'static str>) {
        let mut list = room;
        let beside = (room.width() >= BESIDE).then(|| {
            let wide = (room.width() * 0.32).clamp(280.0, 340.0).round();
            list.max.x -= wide + space::XL;
            Rect::from_min_max(pos2(room.max.x - wide, room.min.y), room.max)
        });
        // From the foot up: the keyboard, the plaque, and the list in the rest.
        let strip = if beside.is_some() { 0.0 } else { self.strip_height(list.width()) };
        let under = GAP + if strip > 0.0 { strip + GAP } else { 0.0 };
        let board = self.lists_keys().then(|| Board::height(list.size(), under)).flatten();
        let mut from_the_foot = |tall: f32| {
            let at = Rect::from_min_max(pos2(list.min.x, list.max.y - tall), list.max);
            list.max.y = at.min.y - GAP;
            at
        };
        let board = board.map(&mut from_the_foot);
        let strip = (strip > 0.0).then(|| from_the_foot(strip));

        let mut child = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::sheet").max_rect(list).layout(Layout::top_down(Align::Min)));
        // (Each category keeps its own scroll position.)
        let id = ("ta_ui::settings::list", self.category, self.searching(), self.only.is_some());
        let area = ScrollArea::vertical().id_salt(id).max_height(list.height()).min_scrolled_height(list.height()).auto_shrink([false, false]);
        let measured = strip.map(|at| at.width());
        let (looked, tallest) = crate::scroll::show(&mut child, area, crate::scroll::Behind::Sheet, |ui| self.entering(ui, |view, ui| view.rows(ui, config, host, came, Some(measured), Fit::LISTED))).inner;
        if looked.is_some() {
            self.told = looked;
        }
        if let Some(at) = strip
            && !self.apart()
        {
            let tall = tallest.max(plaque::height(ui, &self.introduction(), at.width())).clamp(*STRIP.start(), *STRIP.end()).round();
            if self.strip != Some((self.category, at.width(), tall)) {
                self.strip = Some((self.category, at.width(), tall));
                ui.ctx().request_discard("the plaque is as tall as its words");
            }
        }

        self.tells(ui, board, config, pointed, pressed);
        if let Some(at) = strip {
            plaque::strip(ui, at, &self.says, self.says_since);
        }
        if let Some(at) = beside {
            let sign = if self.only.is_some() { NavIcon::Changed } else { self.category.icon() };
            plaque::column(ui, at, sign, &self.says, self.says_since);
        }
    }

    /// The drawn keyboard (in `board`, where CONTROLS has it), and what is told of now: what is looked at outside of the
    /// list (`pointed`, or a key on the keyboard), the action waiting for its key, the row last looked at, or what is
    /// listed.
    fn tells(&mut self, ui: &mut Ui, board: Option<Rect>, config: &mut Config, pointed: Option<Told>, pressed: Option<&'static str>) {
        let mut over = pointed;
        if let Some(at) = board {
            let looked = self.told.as_ref().map_or("", |told| told.key);
            let waiting = self.waiting.as_ref().map(|waiting| waiting.action);
            let (told, asked) = self.board.show(ui, at, &config.keys, looked, waiting, pressed);
            if pressed.is_some() && told.is_some() {
                self.told = told.clone();
            }
            over = told.or(over);
            match asked {
                Some(Asked::Row(action)) => {
                    (self.go, self.led) = (Some(action), Some((action, ui.input(|i| i.time))));
                    self.told = keys_told(action, false);
                    ui.ctx().request_repaint();
                }
                Some(Asked::Key(binding)) => {
                    if let Some(waiting) = self.waiting.take() {
                        config.keys.set(waiting.action, &binding);
                        ui.ctx().request_repaint();
                    }
                }
                None => {}
            }
        }
        let waiting = self.waiting.as_ref().and_then(|waiting| keys_told(waiting.action, true));
        let says = over.or(waiting).or_else(|| self.told.clone()).unwrap_or_else(|| self.introduction());
        if says != self.says {
            (self.says, self.says_since) = (says, ui.input(|i| i.time));
            // (The row it speaks of now is lit in the frame to come.)
            ui.ctx().request_repaint();
        }
    }

    /// The settings on a page of their host's, `height` of it ([`Wall`]): the categories down the wall, the settings on
    /// a great screen, what they do on another.
    #[allow(clippy::too_many_arguments)]
    fn on_the_wall(&mut self, ui: &mut Ui, config: &mut Config, host: &Host, came: &Config, standing: Standing, height: f32, pressed: Option<&'static str>) {
        let Standing { weight, aside, picture } = standing;
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        ui.allocate_rect(room, Sense::hover());
        let picture = picture && self.category == Category::Graphics && !self.apart();
        let categories = Category::shown(self.in_launcher).count();
        let wall = Wall::of(&wall::Asked { room, weight, categories, longest: longest(ui, weight, self.in_launcher), aside, picture });
        let (list, says) = (wall.list, wall.says);
        // The conduits first: what they join lies over their ends.
        let mut works = Works::new(ui.ctx(), weight);
        for button in &wall.buttons {
            screen::link(&mut works, &[button.center().y.round()], (button.max.x, list.path.min.x), None);
        }
        screen::link(&mut works, &wall.joints(), (list.path.max.x, says.path.min.x), None);
        screen::link_down(&mut works, &wall.joints_down(), (list.path.max.y, says.path.min.y));
        ui.painter().add(works.done());
        let pointed = self.categories_on_the_wall(ui, &wall);

        // The great screen: the settings, and in CONTROLS the keyboard under them.
        list.glass(ui);
        let view = list.view();
        let half = steel::half(weight);
        let board = self.lists_keys().then(|| Board::height(view.size(), half + steel::rib_half(weight))).flatten().map(|tall| view.with_min_y(view.max.y - tall - half));
        let split = board.map(|at| (at.min.y - steel::rib_half(weight)).round());
        let place = Rect::from_x_y_ranges(list.path.x_range(), view.min.y..=split.map_or(view.max.y, |y| y - steel::rib_half(weight)));
        let mut child = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::sheet").max_rect(place).layout(Layout::top_down(Align::Min)));
        // (Each category keeps its own scroll position.)
        let id = ("ta_ui::settings::list", self.category, self.searching(), self.only.is_some());
        let area = ScrollArea::vertical().id_salt(id).max_height(place.height()).min_scrolled_height(place.height()).auto_shrink([false, false]);
        let measured = (!wall.beside).then(|| says.view().width());
        // (Its words stand in from the conduits, its controls end at one line whether there is a bar beside them or not.)
        let (left, right) = ((half + list.inset()).round(), (half + crate::scroll::LANE + by(weight, 4.0, 7.0)).round());
        let (looked, _) = crate::scroll::show_framed(&mut child, area, crate::scroll::Behind::Sheet, half, |ui| {
            let whole = ui.available_rect_before_wrap();
            let within = Rect::from_min_max(pos2(place.min.x + left, whole.min.y), pos2(place.max.x - right, whole.max.y));
            let fit = Fit::on_the_wall(weight, left, whole.max.x - within.max.x, half);
            ui.scope_builder(UiBuilder::new().max_rect(within).layout(Layout::top_down(Align::Min)), |ui| {
                // (The first row's light goes up to the conduit; words that begin a list stand clear of it.)
                self.entering(ui, |view, ui| view.rows(ui, config, host, came, Some(measured), fit))
            })
            .inner
        })
        .inner;
        if looked.is_some() {
            self.told = looked;
        }
        self.board.bare = true;
        self.tells(ui, board, config, pointed, pressed);
        self.board.bare = false;
        list.steel(ui, |works| {
            if let Some(y) = split {
                works.divider_across(y, list.path.min.x, list.path.max.x);
            }
        });

        // What is told of: under the list in a line or two, beside it with the room to say more.
        says.glass(ui);
        let inset = says.inset();
        if wall.beside {
            let mut inside = says.view().shrink2(vec2(inset, inset - 1.0));
            let (report, effects) = host.optimise.as_ref().map_or((None, None), |optimise| (optimise.report, optimise.effects));
            let costs = effects.and_then(|report| crate::benchmark::cost(report, self.says.key));
            let shown = self.category == Category::Graphics && !self.apart();
            if let Some(report) = report.filter(|_| shown) {
                inside.max.y -= crate::benchmark::levels_at_the_foot(ui, inside, report, config.graphics.matching_preset());
            } else {
                let sign = if self.only.is_some() { NavIcon::Changed } else { self.category.icon() };
                let size = (inside.width() * 0.5).min(inside.height() * 0.3);
                plaque::stamped(ui, pos2(inside.center().x, inside.max.y - size / 2.0 - 6.0), size, sign);
            }
            plaque::tall(ui, inside, &self.says, self.says_since, by(weight, 23.0, 31.0), costs.as_deref());
        } else {
            plaque::low(ui, says.view().shrink2(vec2(inset, by(weight, 6.0, 8.0))), &self.says, self.says_since);
        }
        says.steel(ui, |_| {});
        self.pictured = wall.picture;
    }

    /// The categories' buttons on the wall, and CHANGED's, with how many settings of each are not as they came on a plate
    /// on its conduit. What the pointer or the keys are on, to be told of.
    fn categories_on_the_wall(&mut self, ui: &mut Ui, wall: &Wall) -> Option<Told> {
        let apart = self.apart();
        let mut pointed = None;
        let all: Vec<Option<Category>> = Category::shown(self.in_launcher).map(Some).chain([None]).collect();
        for (category, &at) in all.into_iter().zip(&wall.buttons) {
            let (icon, name, changed) = category.map_or((NavIcon::Changed, n("CHANGED"), self.changed.count()), |c| (c.icon(), c.label(), self.changed.count_in(c)));
            let shown = category.map_or(self.only.is_some(), |category| !apart && self.category == category);
            let count = (changed > 0).then(|| tf("{count} changed", &[("count", &changed)]));
            let button = category_button(ui, at, icon, name, wall.named, count.as_deref(), shown);
            let counted = changed > 0 && {
                let between = egui::Rangef::new(at.max.x, wall.list.path.min.x - steel::half(wall.list.weight));
                let plate = count_plate(ui, button.id.with("count"), at, between, changed);
                plate.hover_tip(tf("Settings you changed: {count}", &[("count", &changed)])).clicked()
            };
            if shown {
                crate::pad::main_control(&button);
            }
            // (Up from the first of them to the search in the host's head, not to what stands beside the page.)
            if at == wall.buttons[0] && self.search_hosted == Some(ui.ctx().cumulative_frame_nr()) && button.has_focus()
                && ui.input(|i| i.modifiers.is_none() && i.key_pressed(egui::Key::ArrowUp))
            {
                ui.memory_mut(|m| {
                    m.move_focus(egui::FocusDirection::None);
                    m.request_focus(search_id());
                });
            }
            if if self.by_keys { button.has_focus() } else { button.hovered() } && !shown {
                pointed = Some(self.told_of(category));
            }
            if (button.clicked() || counted) && !shown {
                match category {
                    Some(category) => self.open(category),
                    None => self.show_changed(),
                }
                self.switched(ui.ctx());
            }
        }
        pointed
    }

    /// What is told of a category (CHANGED: none) pointed at.
    fn told_of(&self, category: Option<Category>) -> Told {
        match category {
            Some(category) => Told::plain("", t(category.label()), t(category.blurb())),
            None if self.changed.count() == 0 => Told::plain("", t("CHANGED"), t("Every setting is as it came.")),
            None => Told::plain("", t("CHANGED"), t("Every setting you changed. The arrow beside one puts it back to how it came.")),
        }
    }

    /// How tall the plaque under a list `width` wide is: as the category's longest words need, so
    /// that the list's foot stays where it is from row to row.
    fn strip_height(&self, width: f32) -> f32 {
        if self.apart() {
            return STRIP_OF_ANY;
        }
        self.strip.filter(|(category, wide, _)| *category == self.category && (wide - width).abs() < 0.5).map_or(60.0, |(.., tall)| tall)
    }

    /// What the plaque says before anything is looked at: what is listed.
    fn introduction(&self) -> Told {
        if self.searching() {
            Told::plain("", t("SEARCH"), tf("Settings about “{text}”", &[("text", &self.search.trim())]))
        } else if self.only.is_some() {
            Told::plain("", t("CHANGED"), t("Every setting you changed. The arrow beside one puts it back to how it came."))
        } else {
            Told::plain("", t(self.category.label()), t(self.category.blurb()))
        }
    }

    /// The categories, and what the player changed of them all, down `ui`'s column to its foot, the
    /// shown category's RESTORE DEFAULTS there; `named`: their names beside their signs. What the
    /// pointer or the keys are on, for the plaque.
    fn sidebar(&mut self, ui: &mut Ui, config: &mut Config, came: &Config, named: bool, hosted: bool) -> Option<Told> {
        let column = ui.max_rect();
        let apart = self.apart();
        ui.spacing_mut().item_spacing.y = 2.0;
        if named && !hosted {
            self.search_field(ui, column.width());
            ui.add_space(space::S);
        }
        // (The categories share what the search box and RESTORE DEFAULTS leave of the column: its
        // question, as tall as it was last, takes more of it, and they stand closer for as long.)
        let asked = Id::new("ta_ui::settings::question");
        let asking = named && !apart && self.confirm_reset == Some(self.category);
        let foot = if !named { 0.0 } else if asking { ui.data(|d| d.get_temp::<f32>(asked)).unwrap_or(FOOT - 10.0) } else { FOOT - 10.0 };
        let room = column.max.y - ui.cursor().min.y - SEAM - if named { foot + 10.0 } else { 0.0 };
        let item = (room / self.categories() - 2.0).clamp(if asking { 18.0 } else { 24.0 }, widgets::NAV_ITEM_HEIGHT).floor();
        let count = |count: usize| (count > 0).then(|| (count.to_string(), tf("{count} changed", &[("count", &count)])));
        let mut pointed = None;
        let mut entry = |view: &mut SettingsView, ui: &mut Ui, category: Option<Category>| {
            let selected = match category {
                Some(category) => !apart && view.category == category,
                None => view.only.is_some(),
            };
            let (icon, label, changed) = category.map_or((NavIcon::Changed, n("CHANGED"), view.changed.count()), |c| (c.icon(), c.label(), view.changed.count_in(c)));
            let entry = if named {
                widgets::nav_item_counted(ui, label, count(changed), selected, item)
            } else {
                let more = count(changed).map(|(_, words)| words);
                widgets::nav_icon_item(ui, icon, label, None, selected, item, more.as_deref())
            };
            if selected {
                crate::pad::main_control(&entry);
            }
            if if view.by_keys { entry.has_focus() } else { entry.hovered() } && !selected {
                pointed = Some(view.told_of(category));
            }
            if entry.clicked() && !selected {
                match category {
                    Some(category) => view.open(category),
                    None => view.show_changed(),
                }
                view.switched(ui.ctx());
            }
        };
        for category in Category::shown(self.in_launcher) {
            entry(self, ui, Some(category));
        }
        ui.add_space(4.0);
        ui.painter().add(metal::seam(egui::Rangef::new(column.min.x + 6.0, column.max.x - 6.0), ui.cursor().min.y.round()));
        ui.add_space(SEAM - 6.0);
        entry(self, ui, None);
        if named && !apart {
            let at = Rect::from_min_max(pos2(column.min.x, column.max.y - foot), column.max);
            let mut below = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::restore").max_rect(at).layout(Layout::top_down(Align::Min)));
            self.restore_controls(&mut below, config, came, column.width());
            let tall = below.min_rect().height();
            if asking && (tall - foot).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(asked, tall));
                ui.ctx().request_discard("the categories make room for the question");
            }
        }
        pointed
    }

    /// How wide the categories' column is: [`SIDEBAR`], or as wide as the longest name needs at
    /// its full size ([`widgets::nav_item`]'s: 15 points, its name 60 in, and room for how many of
    /// its settings are changed) up to [`SIDEBAR_MOST`], as long as the list keeps [`LIST_LEAST`]
    /// beside it.
    fn sidebar_width(&self, ui: &Ui) -> f32 {
        let longest = Category::shown(self.in_launcher)
            .map(|category| widgets::galley(ui, RichText::new(t(category.label())).font(strong(16.0))).size().x)
            .fold(0.0, f32::max);
        sidebar_width(longest, ui.available_width())
    }

    fn restore_controls(&mut self, ui: &mut Ui, config: &mut Config, came: &Config, width: f32) {
        let category = self.category;
        // (Its question comes up where the button is, and the button where the question was: with the
        // keys, the focus goes to KEEP, and back.)
        let place = Id::new("ta_ui::settings::restore_defaults");
        if self.confirm_reset == Some(category) {
            let fresh = crate::fresh::just_up(ui.ctx(), place);
            let from = ui.cursor().min;
            let kept = kept(category);
            ui.add(Label::new(RichText::new(tf("Restore every {category} setting to its default?", &[("category", &t(category.label()))])).font(body(12.5)).color(TEXT)).wrap());
            if !kept.is_empty() {
                ui.label(RichText::new(kept).font(body(12.0)).color(STEEL_DIM));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let yes = ui.add(ActionButton::danger("RESTORE"));
                let no = ui.add(ActionButton::secondary("KEEP").answers(fresh));
                crate::pad::takes_over(&no, place);
                if yes.clicked() {
                    restore(category, config, came);
                    self.waiting = None;
                }
                if let Some(answer) = [yes, no].iter().find(|answer| answer.clicked()) {
                    self.confirm_reset = None;
                    crate::pad::gives_way(answer, place);
                }
            });
            // (Taller than the button it came up for, at a list's foot it has its answers below the edge: the list goes
            // on to them. Not at once: the second click of a double click would be on what has come to lie there.)
            if fresh {
                ui.ctx().request_repaint_after_secs(0.05);
            } else if !std::mem::replace(&mut self.question_seen, true) {
                let how = if motion::reduced(ui.ctx()) { egui::style::ScrollAnimation::none() } else { ui.style().scroll_animation };
                let across = ui.max_rect().x_range();
                ui.scroll_to_rect_animation(Rect::from_x_y_ranges(across, from.y..=ui.cursor().min.y + space::S), None, how);
            }
        } else {
            let ask = ui.add(ActionButton::secondary("RESTORE DEFAULTS").size(width, 30.0)).hover_tip(t("This category's settings back to how they came"));
            crate::pad::takes_over(&ask, place);
            if ask.clicked() {
                (self.confirm_reset, self.question_seen) = (Some(category), false);
                crate::pad::gives_way(&ask, place);
            }
        }
    }

    /// What is listed comes in (fades, rises) whenever it changes.
    fn entering<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Self, &mut Ui) -> R) -> R {
        let now = ui.input(|i| i.time);
        let t = if motion::reduced(ui.ctx()) { 1.0 } else { (((now - self.switched_at) as f32) / SWITCH_TIME).clamp(0.0, 1.0) };
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let t = egui::emath::easing::cubic_out(t);
        ui.scope(|ui| {
            ui.multiply_opacity(t);
            ui.with_visual_transform(TSTransform::from_translation(vec2(0.0, 10.0 * (1.0 - t))), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                add(self, ui)
            })
            .inner
        })
        .inner
    }

    /// The rows of the shown category, or of every category matching the search, or of what was
    /// changed. `plaque`: a plaque says what each does, and how wide where it stands under them (None:
    /// each says so itself, under its name). What the pointer or the keys are on, and how tall the
    /// plaque has to be.
    fn rows(&mut self, ui: &mut Ui, config: &mut Config, host: &Host, came: &Config, plaque: Option<Option<f32>>, fit: Fit) -> (Option<Told>, f32) {
        crate::pad::by_rows(ui.ctx());
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(str::to_owned).collect();
        // Every slider's value in a box of one width, wide enough for the widest value.
        let value_box = widgets::value_box_width(ui, &[t("Unlimited"), "480 fps", "20000", "100%", "0.00×"]).min(fit.control(fit.inside(ui.available_width())) * 0.4);
        let mut rows = Rows {
            only: self.only.clone().filter(|_| words.is_empty()),
            words,
            listing: self.listing.take(),
            pending: None,
            shown: 0,
            jump: None,
            value_box,
            lead: false,
            keys: config.keys.clone(),
            changed: self.changed.clone(),
            undo: None,
            worded: plaque.is_none(),
            measured: plaque.flatten(),
            tallest: 0.0,
            on: self.told.as_ref().map_or("", |told| told.key),
            looked: None,
            by_keys: self.by_keys,
            focused: ui.memory(|m| m.focused()),
            go: self.go.take(),
            led: self.led,
            heard: None,
            fit,
            enter: std::mem::take(&mut self.enters),
        };
        // What the host found elsewhere first: a page, a mod, a map is what a name is looked for as.
        let elsewhere = rows.searching() && !self.found.is_empty();
        if elsewhere && let Some(clicked) = found_links(ui, &self.found, std::mem::take(&mut rows.enter)) {
            self.found_clicked = Some(clicked);
        }
        rows.lead = elsewhere;
        let categories: Vec<Category> = if rows.apart() { Category::shown(!host.in_game).collect() } else { vec![self.category] };
        let graphics_before = config.graphics.clone();
        let (mut level_picked, mut chosen) = (false, false);
        for category in categories {
            rows.begin(category);
            match category {
                Category::Gameplay => {
                    chosen = experience(ui, &mut rows, config);
                    gameplay(ui, &mut rows, &mut config.gameplay, &self.taken_names);
                }
                Category::Controls => self.controls(ui, &mut rows, &mut config.gameplay, &mut config.keys),
                Category::Interface => interface(ui, &mut rows, &mut config.gameplay, &mut config.launcher, host),
                Category::Accessibility => accessibility(ui, &mut rows, &mut config.gameplay),
                Category::Graphics => {
                    // (The launcher's OPTIMISE FOR THIS PC first: the benchmark's settings for
                    // this computer, which its host applies or puts back.)
                    if let Some(optimise) = &host.optimise
                        && rows.show(ui, "OPTIMISE FOR THIS PC", &[n("OPTIMISE FOR THIS PC"), n("benchmark recommended settings performance frames fps speed this computer optimize quick run apply undo")])
                    {
                        // (On a great screen it is a part of the list as the rows are, with a hairline under it.)
                        let column = rows.fit.column(ui.available_width());
                        ui.add_space(space::S);
                        self.optimised = crate::benchmark::optimise_card(ui, optimise, &config.graphics, config.gameplay.unit_limit, column).or(self.optimised);
                        ui.add_space(space::M);
                        if column.is_some() {
                            let y = ui.cursor().min.y - 1.0;
                            ui.painter().add(metal::seam(egui::Rangef::new(ui.min_rect().min.x - 4.0, ui.min_rect().max.x + 4.0), y));
                        }
                    }
                    level_picked = graphics(ui, &mut rows, &mut config.graphics, host);
                }
                Category::Display => self.display(ui, &mut rows, &mut config.graphics, host),
                Category::Sound => sound(ui, &mut rows, &mut config.audio, host.soundtracks),
                Category::Launcher => launcher(ui, &mut rows, &mut config.launcher, &mut config.audio, &mut config.updates, host.experimental),
            }
        }
        if rows.listing.is_some() {
            self.listing = rows.listing;
            return (None, 0.0);
        }
        // Nothing to list: said so, under what was found elsewhere if anything was (a look among
        // the maps, offered for any word, is not a match).
        if rows.apart() && rows.shown == 0 {
            ui.add_space(if elsewhere { space::S } else { space::XL });
            let words = if rows.only.is_some() {
                t("Every setting is as it came.")
            } else if elsewhere {
                t("No setting matches. Try another word, or pick a category.")
            } else {
                t("Nothing matches. Try another word, or pick a category.")
            };
            ui.add(Label::new(RichText::new(words).font(body(13.5)).color(STEEL)).wrap());
        }
        // (Where the categories are signs alone, their column has no room for it.)
        if plaque.is_some() && self.signs_alone && !rows.apart() {
            ui.add_space(space::L);
            self.restore_controls(ui, config, came, ui.available_width());
            ui.add_space(space::S);
        }
        if let Some(category) = rows.jump {
            self.open(category);
            self.switched(ui.ctx());
        }
        if let Some(setting) = rows.undo {
            own::put_back(setting, config, came);
            ui.ctx().request_repaint();
        }
        match rows.heard {
            Some((volume, true)) => (self.hearing, self.heard) = (None, Some(volume)),
            Some((volume, false)) => self.hearing = Some((volume, ui.input(|i| i.time) + 0.4)),
            None => {}
        }
        if self.led.is_some_and(|(_, since)| ui.input(|i| i.time) > since + LED) {
            self.led = None;
        }
        // An option of the graphics level set on its own makes the level Custom (or the one
        // the options now match). (An experience chosen sees to its level itself.)
        if !level_picked && !chosen && config.graphics.level_options_differ(&graphics_before) {
            config.graphics.preset = config.graphics.matching_preset();
        }
        (rows.looked, rows.tallest)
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
        if !rows.apart() && rows.worded {
            ui.label(RichText::new(t(PRESS_FIRST)).font(body(12.5)).color(STEEL_DIM));
        }
        let clashes = keys.conflicts();
        let mut last = None;
        for (group, colour) in Keys::GROUPS.iter().zip(board::KINDS) {
            if !rows.apart() {
                ui.add_space(12.0);
                // (Its colour as the drawn keyboard has it on its keys.)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    let (mark, _) = ui.allocate_exact_size(vec2(10.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(Rect::from_center_size(mark.center() + vec2(2.0, 0.5), vec2(8.0, 3.0)), CornerRadius::ZERO, colour);
                    ui.label(caption(group.title).color(CREAM));
                });
                ui.add_space(2.0);
            }
            for action in group.actions {
                let &(id, what, own) = action;
                let (bound, name) = (keys.get(id).to_string(), keys::what(action));
                let english = Keys::number(id).map_or_else(|| what.to_string(), |number| what.replace("{n}", &number.to_string()));
                let key = if rows.listing.is_some() { keys::shown(&bound) } else { String::new() };
                if !rows.show_as(ui, id, &name, &key, || [&english, &name, &bound, &keys::shown(&bound), group.title, t(group.title), "key keys shortcut hotkey bind rebind", t("KEYS")].join(" ")) {
                    continue;
                }
                let waiting = self.waiting.as_ref().filter(|waiting| waiting.action == id).map(Capture::held);
                // (Found by a search, an action is out of its group: its row says which.)
                let row = Row {
                    label: RichText::new(&name).font(body(13.0)),
                    under: if rows.searching() { t(group.title).to_string() } else { String::new() },
                    told: keys_told(id, false).unwrap_or_default(),
                    undo: (bound != own).then(|| tf("Back to the default: {key}", &[("key", &keys::shown(own))])),
                    pad: (rows.fit.pad * 0.55).round(),
                };
                let back = row_with(ui, rows, row, |ui| {
                    ui.horizontal(|ui| {
                        const MARK: f32 = 24.0;
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let room = ui.available_width() - (MARK + 4.0);
                        let button = widgets::key_binding(ui, &bound, waiting.as_deref(), room.min(190.0), room);
                        last = Some(button.id);
                        if waiting.is_some() {
                            self.waiting_shown = Some(ui.ctx().cumulative_frame_nr());
                        } else if self.waited_on.take_if(|action| *action == id).is_some() {
                            crate::pad::comes_back(ui.ctx(), button.id);
                        }
                        if button.clicked() {
                            if waiting.is_some() {
                                self.waiting = None;
                            } else {
                                self.capture(id);
                                self.waiting_shown = Some(ui.ctx().cumulative_frame_nr());
                                self.waited_on = button.has_focus().then_some(id);
                            }
                            // Space or Enter must not "click" the button again while it has focus.
                            button.surrender_focus();
                        }
                        if !bound.is_empty() {
                            let none = widgets::mark_button(ui, widgets::Glyph::Close, MARK, t("Leave it without a key"));
                            if none.clicked() {
                                keys.set(id, "");
                                self.waiting.take_if(|waiting| waiting.action == id);
                                // (The mark goes with the key: the keyboard's focus stays in the row.)
                                if none.has_focus() {
                                    button.request_focus();
                                }
                            }
                        }
                    });
                    if let Some(others) = clashes.get(id) {
                        let others = others.iter().map(|action| keys::what(action)).collect::<Vec<_>>().join(" · ");
                        ui.label(RichText::new(tf("also: {actions}", &[("actions", &others)])).font(body(12.0)).color(WARN));
                    }
                });
                if back {
                    keys.set(id, own);
                    self.waiting.take_if(|waiting| waiting.action == id);
                }
            }
        }
        if !rows.apart() && !keys.bindings.is_empty() {
            ui.add_space(10.0);
            let armed = self.confirm_keys;
            let label = if armed { n("REALLY RESTORE DEFAULT KEYS?") } else { n("RESTORE DEFAULT KEYS") };
            let button = if armed { ActionButton::danger(label) } else { ActionButton::secondary(label) };
            let button = ui.add(button).on_hover_text(t("Every key you changed goes back to TA's own"));
            if button.clicked() {
                if armed {
                    keys.bindings.clear();
                    self.waiting = None;
                    // (It goes with what it was for: the keys' focus to the row over it.)
                    if let Some(row) = last.filter(|_| button.has_focus()) {
                        crate::pad::comes_back(ui.ctx(), row);
                    }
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
        setting_row(ui, rows, "WINDOW MODE", "In a window of its own, or over the whole screen", "fullscreen full screen borderless windowed", |ui| {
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

/// The search field's, a host's own too ([`SettingsView::searched`]).
pub fn search_id() -> Id {
    Id::new("ta_ui::settings::search")
}

/// How large the letters of a category's button are, `tall` as it is.
fn letters(tall: f32) -> f32 {
    if tall >= 36.0 { 15.5 } else if tall >= 25.0 { 14.0 } else { 12.5 }
}

/// How wide the longest of the categories' names is on a page of steel of this `weight`.
fn longest(ui: &Ui, weight: f32, in_launcher: bool) -> f32 {
    let size = letters(wall::tall(weight));
    Category::shown(in_launcher).map(Category::label).chain([n("CHANGED")])
        .map(|name| widgets::galley(ui, RichText::new(t(name)).font(strong(size))).size().x).fold(0.0, f32::max)
}

/// Whether the settings, on a page `width` wide of a launcher's own ([`SettingsView::stand`]), have the room for a screen
/// `aside` wide beside their list, for what they do.
pub fn stands_beside(ui: &Ui, width: f32, weight: f32, aside: f32) -> bool {
    wall::stands_beside(width, weight, longest(ui, weight, true), aside)
}

/// The least height they need there, with that screen `beside` the list or under it.
pub fn least(weight: f32, beside: bool) -> f32 {
    wall::least(weight, beside)
}

/// A category's button on the wall, at `rect`: its name (or its sign alone), the one shown on lit glass; `count`: how
/// many of its settings are changed, in words.
fn category_button(ui: &mut Ui, rect: Rect, icon: NavIcon, name: &'static str, named: bool, count: Option<&str>, shown: bool) -> Response {
    let id = Id::new(("ta_ui::settings::category", name));
    if !named {
        return screen::placed(ui, id, rect, |ui| widgets::nav_icon_item(ui, icon, name, None, shown, rect.height(), count));
    }
    let words = t(name);
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), shown, count.map_or_else(|| words.to_string(), |count| format!("{words}, {count}"))));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !shown {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Tab);
    }
    let hot = screen::heat(ui, &response).max(widgets::press_light(ui, &response));
    let down = response.is_pointer_button_down_on() && !shown;
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, if shown { metal::Slab::Main } else { metal::Slab::Plain }, if shown { 0.0 } else { hot }, down));
    let room = (rect.width() - 2.0 * metal::slab_inset(rect.size()) - 4.0).max(1.0);
    let galley = widgets::fitted_galley(ui, |size| RichText::new(words).font(strong(size)), letters(rect.height()), room, 0.6);
    let cut = galley.elided;
    metal::slab_text(painter, rect.center(), galley, if shown { CREAM_BRIGHT } else { metal::Slab::Plain.text(hot) }, down);
    widgets::focus_ring(ui, &response, rect);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cut { response.hover_tip(words) } else { response }
}

/// How many, on a small worn plate that sits on the conduit `between` a category's button (`of`) and the great screen. Part of
/// that button to the mouse; to the keys and to who hears it the button has it.
fn count_plate(ui: &mut Ui, id: Id, of: Rect, between: egui::Rangef, count: usize) -> Response {
    let figure = widgets::galley(ui, RichText::new(count.to_string()).font(strong(12.5)));
    let size = vec2((figure.size().x + 12.0).max(20.0).min(between.span() - 5.0), (of.height() * 0.6).clamp(15.0, 20.0)).round();
    let plate = Rect::from_min_size(pos2(between.center() - size.x / 2.0, of.center().y.round() - size.y / 2.0).round(), size);
    let response = ui.interact(plate, id, Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = if response.hovered() { 1.0 } else { 0.0 };
    ui.painter().add(metal::slab(ui.ctx(), plate, metal::Slab::Plate, hot, false));
    metal::slab_text(ui.painter(), plate.center(), figure, metal::Slab::Plate.text(hot), false);
    response
}

/// What of a category stays as it is when it is put back, in a sentence (nothing: "").
pub fn kept(category: Category) -> &'static str {
    match category {
        Category::Gameplay => t("Your name is kept."),
        Category::Interface => t("The language is kept."),
        _ => "",
    }
}

/// A category's settings back to how they came, as RESTORE DEFAULTS has them, for a host that asked itself
/// ([`SettingsView::leave_restoring`]); `screen`: the display's own size, `gpu`: the kind of graphics, where they are known.
pub fn restore_category(category: Category, config: &mut Config, screen: Option<(u32, u32)>, gpu: Option<ta_config::GpuKind>) {
    let came = config.as_it_came(screen, gpu);
    restore(category, config, &came);
}

/// The settings [`restore_category`] puts back, and no others, as they are in `from`: its UNDO.
pub fn take_category(category: Category, config: &mut Config, from: &Config) {
    take(category, config, from.clone());
}

/// How long the row the drawn keyboard led to stays lit, in seconds.
const LED: f64 = 1.6;

const PRESS_FIRST: &str = n("Click a key, then press the new one, alone or with Ctrl, Alt or Shift: a key, or the mouse's middle button or one at its side. Esc cancels.");

/// What the plaque says of an action: its kind, and how to give it a key (`waiting`: it waits for
/// one).
fn keys_told(action: &str, waiting: bool) -> Option<Told> {
    let action = Keys::actions().find(|known| known.0 == action)?;
    let words = if waiting { t("Press the new key, alone or with Ctrl, Alt or Shift, or click it on the keyboard. Esc cancels.") } else { t(PRESS_FIRST) };
    Some(Told { key: action.0, name: keys::what(action), said: vec![Said { kind: board::kind_of(action.0), words: words.to_string() }] })
}

/// The rows being drawn: every row of the category, or with a search those that match it, or of
/// CHANGED those that are in it, under the heading of their category.
struct Rows {
    /// The search, in lower-case words; empty: no search.
    words: Vec<String>,
    /// The rows are only being listed, as a search that finds them all would: none is drawn.
    listing: Option<Vec<Setting>>,
    /// CHANGED: the settings it lists, by their labels, and actions by their ids.
    only: Option<Vec<&'static str>>,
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
    /// What is not as it came: marked, with an arrow back; and the one whose arrow was clicked.
    changed: Changed,
    undo: Option<&'static str>,
    /// Each setting says what it does under its own name: there is no plaque for it.
    worded: bool,
    /// How wide the plaque under them is, and how tall it has to be for the longest words.
    measured: Option<f32>,
    tallest: f32,
    /// The row the plaque speaks of; and what the one looked at now has for it.
    on: &'static str,
    looked: Option<Told>,
    /// The keys look, not the pointer; what they are on.
    by_keys: bool,
    focused: Option<Id>,
    /// The row to bring into sight, and the one to light, since when.
    go: Option<&'static str>,
    led: Option<(&'static str, f64)>,
    /// A volume changed: let go of (true), or stepped or typed.
    heard: Option<(Volume, bool)>,
    /// How they stand in their list.
    fit: Fit,
    /// The keys go to the first of them.
    enter: bool,
}

/// How the rows of a list stand in it.
#[derive(Clone, Copy, Debug)]
struct Fit {
    /// The room at a row's sides, within the light that lies on it.
    margin: f32,
    /// How far that light goes on past the rows' own room, at its left and at its right, and how much of its left end
    /// lies under a conduit.
    past: (f32, f32),
    under: f32,
    /// The room over and under a setting.
    pad: f32,
    /// How much of a row its control takes, and at most.
    share: f32,
    most: f32,
    /// On a great screen: how large a switch is. The controls end where the rows do, the switches too, and the arrow back
    /// stands before them.
    switch: Option<egui::Vec2>,
}

impl Fit {
    /// In a list of its own room (the game's Options), or on a narrow page.
    const LISTED: Fit = Fit { margin: 12.0, past: (0.0, 0.0), under: 0.0, pad: 5.0, share: 0.48, most: 400.0, switch: None };

    /// On a great screen: their light goes from conduit to conduit, `left` and `right` of what is in them.
    fn on_the_wall(weight: f32, left: f32, right: f32, under: f32) -> Fit {
        Fit { margin: 0.0, past: (left, right), under, pad: by(weight, 6.0, 10.0).round(), share: 0.63, most: 420.0, switch: Some(vec2(by(weight, 84.0, 112.0).round(), by(weight, 26.0, 32.0).round())) }
    }

    /// What a row `width` wide has for its name and its control.
    fn inside(&self, width: f32) -> f32 {
        width - 2.0 * self.margin
    }

    fn control(&self, width: f32) -> f32 {
        (width * self.share).clamp(210.0, self.most)
    }

    /// How wide the controls' column is at the end of a row `width` wide, on a great screen.
    fn column(&self, width: f32) -> Option<f32> {
        self.switch.map(|_| self.control(self.inside(width) - BACK - 4.0))
    }
}

impl Rows {
    fn searching(&self) -> bool {
        !self.words.is_empty() || self.listing.is_some()
    }

    /// Rows of any category are listed, each category's under its heading.
    fn apart(&self) -> bool {
        self.searching() || self.only.is_some()
    }

    fn begin(&mut self, category: Category) {
        if self.apart() {
            self.pending = Some(category);
        }
    }

    /// Whether the row of `key` with these texts (English, looked up translated too) shows; the
    /// first shown of a category brings its heading.
    fn show(&mut self, ui: &mut Ui, key: &str, texts: &[&str]) -> bool {
        // (The second says what it does, where there are three.)
        let hint = match (&self.listing, texts) {
            (Some(_), [_, hint, _]) => keys::fill(hint, &self.keys),
            _ => String::new(),
        };
        self.show_as(ui, key, t(texts.first().copied().unwrap_or_default()), &hint, || texts.iter().flat_map(|s| [s, t(s)]).collect::<Vec<_>>().join(" "))
    }

    /// [`Rows::show`] for a row called `name` that says `hint`, with `texts` in every language it is looked up in.
    fn show_as(&mut self, ui: &mut Ui, key: &str, name: &str, hint: &str, texts: impl FnOnce() -> String) -> bool {
        if let Some(only) = &self.only {
            if !only.contains(&key) {
                return false;
            }
        } else if self.searching() {
            let hay = texts().to_lowercase();
            if let (Some(listing), Some(category)) = (&mut self.listing, self.pending) {
                listing.push(Setting { category, name: name.to_owned(), hint: hint.to_owned(), words: hay });
                return false;
            }
            if !self.words.iter().all(|w| hay.contains(w.as_str())) {
                return false;
            }
        }
        if let Some(category) = self.pending.take()
            && search_heading(ui, category, self.shown == 0 && !self.lead)
        {
            self.jump = Some(category);
        }
        self.shown += 1;
        true
    }

    /// A heading within a category (not among rows of others).
    fn group(&self, ui: &mut Ui, title: &str) {
        if !self.apart() {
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
            let label = ui.add(Label::new(RichText::new(format!("{}  ›", t(category.label()))).font(strong(14.5)).color(CREAM_BRIGHT)).sense(Sense::click()));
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
/// it; the keys `enter` at the first. The one clicked (or given Enter), if any.
fn found_links(ui: &mut Ui, found: &[Found], enter: bool) -> Option<usize> {
    ui.add_space(space::S);
    ui.label(caption("ELSEWHERE IN THE LAUNCHER"));
    ui.add_space(4.0);
    let mut clicked = None;
    for (i, place) in found.iter().enumerate() {
        let link = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (mark, _) = ui.allocate_exact_size(vec2(8.0, 15.0), Sense::hover());
                ui.painter().add(metal::rivet(mark.center(), 3.2));
                let link = ui.add(Label::new(RichText::new(format!("{}  ›", place.name)).font(strong(13.5)).color(CREAM_BRIGHT)).truncate().sense(Sense::click()));
                widgets::focus_ring(ui, &link, link.rect.expand(1.0));
                let kind = if place.detail.is_empty() { t(place.kind).to_string() } else { format!("{} · {}", t(place.kind), place.detail) };
                ui.add(Label::new(RichText::new(kind).font(body(12.0)).color(STEEL)).truncate());
                link.on_hover_cursor(egui::CursorIcon::PointingHand)
            })
            .inner;
        ui.add_space(2.0);
        if enter && i == 0 {
            link.request_focus();
        }
        if link.clicked() {
            clicked = Some(i);
        }
    }
    ui.add_space(10.0);
    clicked
}

/// A setting: its name on the left, the control on the right, and what it does (`hint`) told by the
/// plaque. Nothing is drawn when a search leaves it out; `keywords` are other words it is found by.
fn setting_row(ui: &mut Ui, rows: &mut Rows, label: &'static str, hint: &str, keywords: &str, add: impl FnOnce(&mut Ui)) {
    if !rows.show(ui, label, &[label, hint, keywords]) {
        return;
    }
    let words = keys::fill(hint, &rows.keys);
    let row = Row {
        label: RichText::new(t(label)).font(strong(13.0)),
        under: if rows.worded { words.clone() } else { String::new() },
        told: Told::plain(label, t(label), words),
        undo: rows.changed.has(label).then(|| t("Back to how it came").to_string()),
        pad: if rows.worded { 9.0 } else { rows.fit.pad },
    };
    if row_with(ui, rows, row, add) {
        rows.undo = Some(label);
    }
}

/// A setting that is on or off.
fn toggle_row(ui: &mut Ui, rows: &mut Rows, label: &'static str, hint: &str, keywords: &str, value: &mut bool) {
    let switch = rows.fit.switch;
    setting_row(ui, rows, label, hint, keywords, |ui| toggle_control(ui, switch, value, label));
}

/// A volume: a slider in percent, heard as it is let go of.
fn volume_row(ui: &mut Ui, rows: &mut Rows, label: &'static str, hint: &str, keywords: &str, volume: Volume, value: &mut f32) {
    let (value_box, mut heard) = (rows.value_box, None);
    setting_row(ui, rows, label, hint, keywords, |ui| {
        let slider = percent(ui, value, limits::VOLUME, value_box);
        if slider.drag_stopped() {
            heard = Some((volume, true));
        } else if slider.changed() && !slider.dragged() {
            heard = Some((volume, false));
        }
    });
    rows.heard = rows.heard.or(heard);
}

/// The switch of a [`toggle_row`]: it says itself whether it is on. On a great screen it is this large, at the row's end.
fn toggle_control(ui: &mut Ui, size: Option<egui::Vec2>, value: &mut bool, label: &str) {
    ui.horizontal(|ui| match size {
        Some(size) => {
            let size = size.max(widgets::toggle_size_of(ui, size.y));
            ui.add_space((ui.available_width() - size.x).max(0.0));
            widgets::toggle_sized(ui, value, label, size, false)
        }
        None => widgets::toggle_named(ui, value, label),
    });
}

/// Width of a settings row's control column in a list `width` wide: enough for a slider and
/// its value, and for a row of five choices in equal segments; the rest for the name and what
/// it does.
pub fn control_width(width: f32) -> f32 {
    Fit::LISTED.control(width)
}

/// Below this width a row's control goes under its name instead of beside it (the name and
/// what it does would otherwise wrap into a narrow column).
pub(crate) const SIDE_BY_SIDE: f32 = 460.0;

/// A row of the list.
struct Row {
    /// Its name.
    label: RichText,
    /// Words under the name ("" for none).
    under: String,
    /// What the plaque says of it.
    told: Told,
    /// It is not as it came: marked at its edge, an arrow at its end puts it back (what the arrow says).
    undo: Option<String>,
    /// The room over and under what is in it.
    pad: f32,
}

/// The column of the arrows back at the rows' ends.
const BACK: f32 = 24.0;

/// Draws a row: the name on the left, the control on the right (or below the name, when narrow), the
/// arrow back at its end; it is lit under the pointer and while the plaque speaks of it, and a seam
/// runs under it. Whether its arrow was clicked.
fn row_with(ui: &mut Ui, rows: &mut Rows, row: Row, add: impl FnOnce(&mut Ui)) -> bool {
    let Row { label, under, told, undo, pad } = row;
    let key = told.key;
    let on = rows.on == key && !rows.worded;
    let label = label.color(if on { TEXT_BRIGHT } else { TEXT });
    let background = ui.painter().add(Shape::Noop);
    let width = ui.available_width();
    let fit = rows.fit;
    let inside = fit.inside(width);
    let control = fit.control(inside - BACK - 4.0);
    // (Its label names its control, for a screen reader.)
    let words = label.text().to_owned();
    let mut back = false;
    // (What is laid out from here on is in it.)
    let layer = ui.layer_id();
    let before = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let describe = |ui: &mut Ui, label: RichText| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let label = ui.label(label).id;
        if !under.is_empty() {
            widgets::pretty_label(ui, RichText::new(&under).font(body(12.5)).color(STEEL_DIM));
        }
        label
    };
    let arrow = |ui: &mut Ui, label: Id| undo.as_deref().is_some_and(|tip| {
        let mut clicked = false;
        widgets::in_row(ui, label, &words, |ui| clicked = widgets::mark_button(ui, widgets::Glyph::Undo, BACK, tip).clicked());
        clicked
    });
    let inner = Frame::new().inner_margin(Margin::symmetric(fit.margin as i8, pad as i8)).show(ui, |ui| {
        ui.set_width(inside);
        if inside < SIDE_BY_SIDE {
            ui.vertical(|ui| {
                let label = describe(ui, label);
                ui.add_space(space::S);
                ui.spacing_mut().item_spacing.y = 4.0;
                let control = (inside - BACK - 4.0).min(330.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.vertical(|ui| {
                        ui.set_width(control);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        widgets::in_row(ui, label, &words, add);
                    });
                    back = arrow(ui, label);
                });
            });
            return;
        }
        // The name and what it does centred on the control, or the control on them, whichever
        // is shorter (by the heights they took last frame: the first is hidden by the list's
        // fade).
        let id = ui.id().with(("ta_ui::settings::row", key));
        let (text_height, control_height) = ui.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((widgets::CONTROL_HEIGHT, widgets::CONTROL_HEIGHT));
        let tall = text_height.max(control_height);
        let mut measured = (text_height, control_height);
        ui.horizontal_top(|ui| {
            // (No gaps between the columns but the one put in; the control's own keep theirs.)
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 0.0;
            // (The arrow back after the control; on a great screen before it, in the room between the two.)
            let (between, after) = if fit.switch.is_some() { (BACK + 8.0, 0.0) } else { (space::L, BACK + 4.0) };
            let text = (ui.available_width() - control - after - between).max(110.0);
            let label = ui.vertical(|ui| {
                ui.set_width(text);
                let pad = ((tall - text_height) / 2.0).floor();
                ui.add_space(pad);
                let top = ui.cursor().min.y;
                let label = describe(ui, label);
                measured.0 = ui.min_rect().max.y - top;
                label
            });
            let beside = ui.cursor().min;
            ui.add_space(between);
            ui.vertical(|ui| {
                ui.set_width(control);
                ui.spacing_mut().item_spacing = vec2(gap, 4.0);
                let pad = ((tall - control_height) / 2.0).floor();
                ui.add_space(pad);
                let top = ui.cursor().min.y;
                widgets::in_row(ui, label.inner, &words, add);
                measured.1 = ui.min_rect().max.y - top;
            });
            let down = ((tall - widgets::CONTROL_HEIGHT) / 2.0).max(0.0).floor();
            if after > 0.0 {
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add_space(down);
                    back = arrow(ui, label.inner);
                });
            } else {
                // (Drawn after its control all the same: the keys come to that first.)
                let at = Rect::from_min_size(beside + vec2(4.0, down), vec2(BACK, widgets::CONTROL_HEIGHT));
                let mut own = ui.new_child(UiBuilder::new().id_salt("ta_ui::settings::back").max_rect(at).layout(Layout::top_down(Align::Min)));
                back = arrow(&mut own, label.inner);
            }
        });
        if (measured.0 - text_height).abs() > 0.5 || (measured.1 - control_height).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, measured));
            ui.ctx().request_repaint();
        }
    });
    let rect = inner.response.rect;
    crate::scroll::keep_together(ui, rect);

    // Whether the keys are in it; its first control has them back when its arrow, clicked, goes.
    let (within, first) = ui.ctx().viewport(|v| {
        let mut own = v.this_pass.widgets.get_layer(layer).skip(before).filter(|w| w.sense.is_focusable() && w.enabled).map(|w| w.id);
        let first = own.next();
        (rows.focused.is_some_and(|focused| first == Some(focused) || own.any(|id| id == focused)), first)
    });
    if back && within && let Some(first) = first {
        crate::pad::comes_back(ui.ctx(), first);
    }
    if rows.enter && let Some(first) = first {
        rows.enter = false;
        ui.memory_mut(|m| m.request_focus(first));
    }
    if within && !rows.worded && let Some(focused) = rows.focused {
        // (What it does is told beside it: a screen reader says so after its name.)
        ui.ctx().accesskit_node_builder(focused, |node| node.set_description(told.words()));
    }
    // (Its light may go on past the room of what is in it, to the conduits at the list's sides.)
    let whole = Rect::from_min_max(pos2(rect.min.x - fit.past.0, rect.min.y), pos2(rect.max.x + fit.past.1, rect.max.y));
    let over = ui.rect_contains_pointer(whole);
    if let Some(width) = rows.measured {
        rows.tallest = rows.tallest.max(plaque::height(ui, &told, width));
    }
    if if rows.by_keys { within } else { over } {
        rows.looked = Some(told);
    }
    if rows.go == Some(key) {
        let how = if motion::reduced(ui.ctx()) { egui::style::ScrollAnimation::none() } else { ui.style().scroll_animation };
        ui.scroll_to_rect_animation(rect, Some(Align::Center), how);
    }

    let painter = ui.painter();
    let mut light = vec![];
    let lit = if motion::reduced(ui.ctx()) { if over || on { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(Id::new(("ta_ui::settings::lit", key)), over || on, 0.12) };
    if lit > 0.0 {
        light.push(screen::wash(whole, lit));
    }
    if let Some((_, since)) = rows.led.filter(|(led, _)| *led == key) {
        let left = 1.0 - motion::progress(ui.input(|i| i.time), since, LED as f32);
        if left > 0.0 {
            light.push(metal::hgrad(whole, LIVE.gamma_multiply(0.34 * left), LIVE.gamma_multiply(0.05 * left)));
            ui.ctx().request_repaint();
        }
    }
    painter.set(background, Shape::Vec(light));
    // Not as it came: a green light at its edge, that grows as it is changed.
    let marked = Id::new(("ta_ui::settings::changed", key));
    let changed = if motion::reduced(ui.ctx()) { if undo.is_some() { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(marked, undo.is_some(), 0.18) };
    if changed > 0.0 {
        let bar = Rect::from_center_size(pos2(whole.min.x + fit.under + if fit.under > 0.0 { 5.0 } else { 2.5 }, rect.center().y - 0.5), vec2(3.0, (rect.height() - 11.0) * motion::out_cubic(changed)));
        painter.rect_filled(bar.expand(1.0), CornerRadius::ZERO, Color32::from_black_alpha(150));
        painter.add(metal::vgrad(bar, LIVE_BRIGHT, LIVE_DIM));
    }
    painter.add(metal::seam(egui::Rangef::new(rect.min.x + fit.margin - 4.0, rect.max.x - fit.margin + 4.0), rect.max.y - 1.0));
    back
}

/// A volume or similar: a slider in percent.
fn percent(ui: &mut Ui, value: &mut f32, range: RangeInclusive<f32>, value_box: f32) -> Response {
    widgets::value_slider(ui, in_percent(Slider::new(value, range)), value_box)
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
    crate::pad::stays_in(&response);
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

/// The experiences there are to choose between, each with its name and what it is.
pub const EXPERIENCES: [(Experience, &str, &str); 3] = [
    (Experience::Classic, n("CLASSIC TA"), n("Total Annihilation as it was in 1997: seen from above, in its own art and light, with its interface, its left mouse button, its movement and 250 units a player. A setting changed against it makes this CUSTOM.")),
    (Experience::Reborn, n("TA REBORN"), n("TA Reborn with everything it brings: the free camera, units and worlds painted anew, today's light and effects, its own interface and armies that march in formation. A setting changed against it makes this CUSTOM.")),
    (Experience::Custom, n("CUSTOM"), n("Your own mixture of the two. CLASSIC TA and TA REBORN come back as you left them, and so does this.")),
];

/// The experience: 1997's, TA Reborn's or a mixture. What a player changes below, on whichever page, makes it CUSTOM where
/// it is against the one chosen. Whether one was chosen.
fn experience(ui: &mut Ui, rows: &mut Rows, config: &mut Config) -> bool {
    let now = config.experience();
    let mut choice = now;
    let hint = EXPERIENCES.iter().find(|(experience, ..)| *experience == now).map_or("", |(_, _, hint)| hint);
    setting_row(ui, rows, "EXPERIENCE", hint, "experience classic original 1997 old school retro nostalgia vanilla authentic modern reborn custom mixture mode preset style top down", |ui| {
        widgets::segmented_fill(ui, &mut choice, &EXPERIENCES.map(|(experience, name, _)| (experience, name)));
    });
    choice != now && config.choose_experience(choice)
}

fn gameplay(ui: &mut Ui, rows: &mut Rows, p: &mut Gameplay, taken: &[String]) {
    setting_row(ui, rows, "COMMANDER NAME", "Your name in multiplayer games", "player name multiplayer nickname", |ui| {
        let field = widgets::field(ui, TextEdit::singleline(&mut p.player_name).char_limit(limits::PLAYER_NAME_CHARS).hint_text(t("Commander")).margin(Margin::symmetric(10, 6)).min_size(vec2(0.0, widgets::CONTROL_HEIGHT)).vertical_align(egui::Align::Center).desired_width(ui.available_width()));
        crate::pad::stays_in(&widgets::named_by_row(field));
        // (A name the profile cannot take is said at once: it would be put back, unsaid.)
        if let Some(problem) = name_problem(&p.player_name, taken) {
            ui.add(Label::new(RichText::new(problem).font(body(12.0)).color(WARN)).wrap());
        }
    });
    setting_row(ui, rows, "YOUR PICTURE", "Beside your lines on the chat and in the players panel (the computer players show their side's Commander)", "portrait avatar profile picture image photo", |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            // The picture in a slot as tall as the buttons beside it; none yet: a figure's
            // outline in its place.
            let picture = crate::portrait::texture(ui.ctx());
            let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
            ui.painter().add(metal::slab(ui.ctx(), rect, metal::Slab::Field, 0.0, false));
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
    let moves = match p.movement {
        Movement::Modern => n("Groups march in formation, and units make way for each other. New battles are played so (the campaigns' missions always as in 1997); a skirmish's own rules may have it otherwise."),
        Movement::Classic => n("As in Total Annihilation: each unit finds its own way, and they queue where it is narrow. New battles are played so; a skirmish's own rules may have it otherwise."),
    };
    setting_row(ui, rows, "HOW UNITS MOVE", moves, "movement formation formations march pathfinding path group give way queue classic modern 1997", |ui| {
        widgets::segmented_fill(ui, &mut p.movement, &[(Movement::Modern, n("IN FORMATION")), (Movement::Classic, n("AS IN TA"))]);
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
    setting_row(ui, rows, "BUILD TOOLTIPS", "How soon the card with a unit's cost shows over its picture in the build menu: as soon as the pointer is on it, or once it has rested there for 0.8 seconds, as for every other hint in battle. Off: never", "tooltip hint popup hover delay instant wait card build menu cost off hide disable", |ui| {
        widgets::segmented_fill(ui, &mut p.build_tooltips, &[(BuildTooltips::Instant, n("INSTANT")), (BuildTooltips::Rested, n("0.8 SECONDS")), (BuildTooltips::Off, n("OFF"))]);
    });
    toggle_row(ui, rows, "STRATEGIC ICONS", "Far out, where units are a few pixels across, each one shows as an icon in its owner's colour, its shape saying what it is. Off: the units themselves at every height.", "zoom out icons strategic overview symbols far units", &mut p.strategic_icons);
    toggle_row(ui, rows, "MARKS OVER UNITS", "In battle, IDLE stands over constructors and factories with nothing to do, with an arrow to those out of view, and the time left over what you are building. Off: none of it, as in 1997.", "idle tag arrow time left eta countdown building overlay marks", &mut p.unit_marks);
    toggle_row(ui, rows, "MINIMALIST FIRST-PERSON VIEW", "Riding in a unit: only its sight, its health and a radar, without the cockpit round them", "perspective cockpit hud first person unit eye minimal crosshair health", &mut p.minimalist_first_person);
    toggle_row(ui, rows, "CLASSIC INTERFACE", "TA's own 1997 side panel, resource bar and build menus in battle", "hud old original panel", &mut p.classic_interface);
    let switch = rows.fit.switch;
    setting_row(ui, rows, "ORIGINAL PIXELS", "The classic interface's art and lettering in TA's own square pixels, enlarged as they are. Off: smoothed for your screen, sharp at any size", "classic interface hud pixels pixelated pixel art sharp smooth blurry retro scaling filter", |ui| {
        let classic = p.classic_interface;
        ui.add_enabled_ui(classic, |ui| toggle_control(ui, switch, &mut p.classic_pixels, "ORIGINAL PIXELS"));
    });
    toggle_row(ui, rows, "MODS' INTERFACE THEMES", "Battles played with a mod that has an interface theme show the HUD in the mod's colours, pictures and font. Off: TA Reborn's own always.", "mod theme hud colours colors skin look interface style font", &mut p.mod_themes);
    toggle_row(ui, rows, "COMPANION SCREEN", "Every battle opens the companion screen on your second display: the map and intel beside the battle. Its key ({companion}) opens and closes it at any time.", "second monitor display screen map intel window dual", &mut p.companion);
    setting_row(ui, rows, "COMPANION DISPLAY", "The display the companion screen fills: AUTOMATIC takes one other than the battle's. It moves to another when its display is unplugged or the battle's window moves onto it.", "companion second monitor display screen which choose dual automatic", |ui| {
        companion_display(ui, &mut p.companion_display, host.displays);
    });
    // (Forged Alliance's look once its mod is installed; before, said where it comes from. Its
    // pictures take the backdrop's place behind the menus.)
    let fa_menus = host.fa_menus && p.menu_theme == MenuTheme::ForgedAlliance;
    setting_row(ui, rows, "MENU THEME", "How the game looks in its menus and battles: TA Reborn's own look, or Supreme Commander: Forged Alliance's, with its film and pictures behind the menus, its panels and buttons in the light of your side, its lettering, its interface sounds and its menu music. The menus and the battle keep their layout.", "menu theme look skin style supreme commander forged alliance colours colors pictures background sounds music interface", |ui| {
        ui.add_enabled_ui(host.fa_menus, |ui| {
            widgets::segmented_fill(ui, &mut p.menu_theme, &[(MenuTheme::Reborn, n("TA REBORN")), (MenuTheme::ForgedAlliance, n("FORGED ALLIANCE"))]);
        });
        if !host.fa_menus {
            ui.add(Label::new(RichText::new(t("Forged Alliance's look is made from your own copy of the game: the launcher's Mods page, SUPREME COMMANDER…, MENUS.")).font(body(12.0)).color(STEEL)).wrap());
        }
    });
    setting_row(ui, rows, "MENU BACKDROP", "Behind the game's title menu: the wall with both sides' signs (left alone a while, the menu steps aside for the film), a film of short scenes staged on TA Reborn's worlds (the season's at Halloween, Christmas and the New Year), or a battle between computer players as it plays", "title main menu background wall scene film cinematic attract battle", |ui| {
        ui.add_enabled_ui(!fa_menus, |ui| {
            widgets::segmented_fill(ui, &mut p.menu_backdrop, &[(MenuBackdrop::Wall, n("WALL")), (MenuBackdrop::Film, n("FILM")), (MenuBackdrop::Battle, n("BATTLE"))]);
        });
        if fa_menus {
            ui.add(Label::new(RichText::new(t("Forged Alliance's menus have its own film and pictures.")).font(body(12.0)).color(STEEL)).wrap());
        }
    });
    // (The seasons are the launcher's settings, kept in its section, but they deck the game's
    // loading screens and title menu too: both show them here.)
    toggle_row(ui, rows, "SEASONAL EFFECTS", "Celebrate the season with festive launcher and loading screen decorations, the season's own field notes while loading, and its own scenes behind the game's title menu. Reduced motion keeps them still.", "launcher loading christmas new year halloween snow confetti balloons pumpkins bats spooky festive holiday animation tips notes menu film", &mut launcher.seasonal_effects);
    setting_row(ui, rows, "SEASONAL THEME", "Automatic celebrates Halloween from 24 October to 1 November, Christmas from 1 to 30 December and New Year on 31 December and 1 January. Choose a theme to enjoy it at any time.", "launcher christmas new year halloween snow confetti pumpkins bats spooky festive holiday calendar automatic preview", |ui| {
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
    let list = egui::ComboBox::from_id_salt("ta_ui::settings::companion_display").selected_text(current).width(ui.available_width()).show_list(ui, |ui| {
        for (name, label) in options {
            ui.selectable_value(chosen, name, label);
        }
    });
    widgets::named_by_row(list.response);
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
    setting_row(ui, rows, "WHEN THE GAME STARTS", "What the launcher does once you press Play (minimised, it comes back when the game ends)", "launcher minimise minimize close hide stay open taskbar", |ui| {
        widgets::segmented_fill(ui, &mut launcher.on_play, &[(OnPlay::Stay, n("STAY OPEN")), (OnPlay::Minimise, n("MINIMISE")), (OnPlay::Close, n("CLOSE"))]);
    });
    toggle_row(ui, rows, "SKIP THE INTRO", "Play goes straight to the game's menus, past TA's intro movies (Escape skips them in the game too)", "launcher intro movies video cutscene skip menu start quick", &mut launcher.skip_intro);
    toggle_row(ui, rows, "LAUNCHER MUSIC", "TA's calmer music, quietly, while the launcher is open; it fades out while you play. The note at the top of the launcher turns it on and off", "launcher background music soundtrack quiet ambient", &mut a.launcher_music);
    volume_row(ui, rows, "LAUNCHER MUSIC VOLUME", "A share of the music volume", "launcher background music loudness quiet", Volume::Launcher, &mut a.launcher_music_volume);
    toggle_row(ui, rows, "LAUNCHER SOUNDS", "TA's own button sounds in the launcher, from your install", "launcher clicks ui sound effects", &mut a.launcher_sounds);
    toggle_row(ui, rows, "LOOK FOR UPDATES", "Ask for a newer version of TA Reborn each time the launcher starts (About has CHECK NOW)", "update version new release download automatic check", &mut updates.check);
    toggle_row(ui, rows, "THEMED LAUNCHER CURSORS", "Use Reborn cursors in the launcher. Turn off to use your system pointer.", "launcher mouse pointer cursor accessibility", &mut launcher.themed_cursor);
    toggle_row(ui, rows, "BATTLE PICTURES", "The Play page shows battles from your own game, in the look you play in. The launcher has the game take these pictures in the background, while you are not playing.", "launcher play page pictures battle photo screenshot background", &mut launcher.battle_pictures);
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
    let switch = rows.fit.switch;
    setting_row(ui, rows, "SCREEN SHAKE", "Big blasts shake the view (TA's +noshake stops it for one battle). Reduced motion leaves it out too.", "camera shake explosion blast noshake motion sickness", |ui| {
        ui.add_enabled_ui(!reduced, |ui| toggle_control(ui, switch, &mut p.screen_shake, "SCREEN SHAKE"));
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
    const STYLES: [(ArtStyle, &str); 2] = [(ArtStyle::Reborn, n("REBORN")), (ArtStyle::Classic, n("ENHANCED CLASSIC"))];
    setting_row(ui, rows, "UNIT STYLE", "Reborn paints TA's units anew: worn, matte paint over cold steel, true curves and real road wheels; Enhanced Classic keeps TA's own paint, smoothed and with finer edges", "reborn enhanced classic art style models textures units buildings paint", |ui| {
        widgets::segmented_fill(ui, &mut g.unit_style, &STYLES);
    });
    setting_row(ui, rows, "WORLD STYLE", "Enhanced Classic shows the maps as TA painted them; Reborn lays grass, rock, sand and snow in fine detail over that paint and gives each world colours of its own", "reborn enhanced classic art style worlds maps ground terrain trees palette grade", |ui| {
        widgets::segmented_fill(ui, &mut g.world_style, &STYLES);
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
    let switch = rows.fit.switch;
    setting_row(ui, rows, "GROUND IN THE WIND", "Up close, grass waves, sand streams and snow drifts in the wind (modern camera, with HD surfaces and High or Ultra effects; reduced motion keeps it still)", "grass sand snow wind animated terrain ground moving", |ui| {
        ui.add_enabled_ui(can_move, |ui| toggle_control(ui, switch, &mut g.ground_life, "GROUND IN THE WIND"));
    });
    toggle_row(ui, rows, "3D TREES AND ROCKS", "Close to the ground, trees, bushes and rocks are modelled in 3D, swaying in the wind and casting shadows; with HD surfaces and High or Ultra effects, grass and flowers grow between them. The buildings of the city maps are 3D models from any height (modern camera)", "trees forest foliage bushes rocks models 3d grass flowers meadow undergrowth city urban buildings houses", &mut g.trees_3d);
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
        let list = egui::ComboBox::from_id_salt("ta_ui::settings::time_of_day").selected_text(t(current)).width(ui.available_width()).show_list(ui, |ui| {
            for (value, label) in options {
                ui.selectable_value(&mut g.time_of_day, value, t(label));
            }
        });
        widgets::named_by_row(list.response);
    });
    picked
}

fn sound(ui: &mut Ui, rows: &mut Rows, a: &mut Audio, soundtracks: &[String]) {
    let value_box = rows.value_box;
    volume_row(ui, rows, "MASTER VOLUME", "Everything the game plays, all together", "sound audio loudness mute", Volume::Master, &mut a.master);
    volume_row(ui, rows, "MUSIC", "The soundtrack, in the menus and in battle", "soundtrack volume", Volume::Music, &mut a.music);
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
    volume_row(ui, rows, "SOUND EFFECTS", "Weapons, explosions, machines and the interface", "sfx volume", Volume::Effects, &mut a.effects);
    volume_row(ui, rows, "UNIT VOICES", "Units answering orders, and briefings", "speech acknowledgements volume", Volume::Voices, &mut a.voice);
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
        let list = egui::ComboBox::from_id_salt("ta_ui::settings::resolution").selected_text(selected).width(ui.available_width() - fields).show_list(ui, |ui| {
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
        widgets::named_by_row(list.response);
        if *custom || !is_preset {
            when_let_go(ui, "WINDOW WIDTH", &mut g.width, |ui, width| widgets::named_in_row(ui.add(DragValue::new(width).range(limits::WIDTH).speed(4).update_while_editing(false)), n("WIDTH")));
            ui.label(RichText::new("×").color(STEEL));
            when_let_go(ui, "WINDOW HEIGHT", &mut g.height, |ui, height| widgets::named_in_row(ui.add(DragValue::new(height).range(limits::HEIGHT).speed(4).update_while_editing(false)), n("HEIGHT")));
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
/// category's RESTORE DEFAULTS puts back, the keys included, and nothing else, in the experience the game
/// comes in, TA REBORN (CLASSIC TA and a mixture of the player's own forgotten as they were). The player's name and
/// language stay, and so does what is not a setting here: the game folder, the mods, the units'
/// skins (the Skins page's), the graphics card found and whether it traces rays, the multiplayer
/// games joined lately, the launcher's window. `screen`: the display's own size, where it is known.
pub fn restore_all(config: &mut Config, screen: Option<(u32, u32)>) {
    // (Not known, the display's go to before the first start, which sets them up for it.)
    let came = if screen.is_some() { config.as_it_comes(Experience::Reborn, screen, None) } else { Config::default() };
    for category in Category::ALL {
        restore(category, config, &came);
    }
    config.forget_experiences();
}

/// The settings [`restore_all`] puts back, and no others, as they are in `from`: its UNDO, from the
/// settings as they were before it.
pub fn take_all(config: &mut Config, from: &Config) {
    for category in Category::ALL {
        take(category, config, from.clone());
    }
    config.experiences = from.experiences.clone();
}

/// Puts a category's settings back to how they `came` (the player's name and the language stay):
/// the display to the screen's own size, and the graphics' to before the first start, for the game to
/// set them up for the card again, in the same experience.
fn restore(category: Category, config: &mut Config, came: &Config) {
    let mut back = came.clone();
    if category == Category::Graphics {
        back = Config::default();
        back.put_experience(came.experience_from());
    }
    take(category, config, back);
}

/// A category's settings as they are in `d`.
fn take(category: Category, config: &mut Config, d: Config) {
    match category {
        Category::Gameplay => {
            let p = &mut config.gameplay;
            p.movement = d.gameplay.movement;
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
            p.build_tooltips = d.gameplay.build_tooltips;
            p.strategic_icons = d.gameplay.strategic_icons;
            p.unit_marks = d.gameplay.unit_marks;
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
            config.launcher.battle_pictures = d.launcher.battle_pictures;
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

    /// A category back to its defaults, as a computer the first start knows nothing of has them.
    fn restore(category: Category, config: &mut Config) {
        super::restore(category, config, &Config::default());
    }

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

    /// A host with a search of its own has every setting by the name the search here finds it by, and where it
    /// is; listing them draws nothing.
    #[test]
    fn every_setting_is_there_by_its_name() {
        let (mut config, launcher) = (Config::default(), Host { in_game: false, ..host() });
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut every = Vec::new();
        let output = ctx.run_ui(egui::RawInput::default(), |ui| every = SettingsView::every(ui, &config, &launcher));
        assert!(!output.shapes.iter().any(|clipped| matches!(clipped.shape, Shape::Text(_))));
        output.drop_without_applying_deltas();
        let at = |name: &str| every.iter().find(|setting| setting.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(at("VERTICAL SYNC").category == Category::Display && at("VERTICAL SYNC").words.contains("vsync"));
        assert_eq!(at("Patrol").category, Category::Controls);
        assert_eq!(at("Patrol").hint, keys::shown(config.keys.get("patrol")), "its key");
        assert!(!at("VERTICAL SYNC").hint.is_empty() && !every.iter().any(|setting| setting.hint.contains('{')), "with the player's keys");
        assert!(Category::ALL.iter().all(|category| every.iter().any(|setting| setting.category == *category)));
        for setting in &every {
            let mut view = SettingsView { search: setting.name.clone(), ..Default::default() };
            let (_, texts) = frame(&mut view, &mut config, &launcher);
            assert!(texts.contains(&setting.name), "{} is not found by its name", setting.name);
        }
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
        assert_eq!(sidebar_width(110.0, 1000.0), SIDEBAR, "short names have the least");
        assert_eq!(sidebar_width(149.4, 1000.0), 242.0, "as wide as the name needs, with how many are changed beside it");
        assert_eq!(sidebar_width(400.0, 1200.0), SIDEBAR_MOST, "never wider than its most");
        assert_eq!(sidebar_width(178.4, 820.0), 820.0 - space::XXL - LIST_LEAST, "the list keeps its least");
        assert_eq!(sidebar_width(178.4, 780.0), SIDEBAR, "nor narrower than its least");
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

    #[test]
    fn build_tooltips_are_found_as_tooltips_and_reset_with_interface() {
        let mut config = Config::default();
        config.gameplay.build_tooltips = BuildTooltips::Rested;
        let mut view = SettingsView { search: "tooltip".into(), ..Default::default() };
        let (_, texts) = frame(&mut view, &mut config, &host());
        for text in ["BUILD TOOLTIPS", "INSTANT", "0.8 SECONDS", "OFF"] {
            assert!(texts.iter().any(|t| t == text), "{text}: {texts:?}");
        }
        restore(Category::Interface, &mut config);
        assert_eq!(config.gameplay.build_tooltips, BuildTooltips::Instant);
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
    fn the_art_styles_are_in_the_games_and_the_launchers_settings() {
        for in_game in [false, true] {
            let mut host = host();
            host.in_game = in_game;
            let mut config = Config::default();
            (config.graphics.unit_style, config.graphics.world_style) = (ArtStyle::Classic, ArtStyle::Reborn);
            let before = config.clone();
            let mut view = SettingsView { search: "art style".into(), ..Default::default() };
            let (changes, texts) = frame(&mut view, &mut config, &host);
            assert_eq!(changes, Changes::default());
            assert_eq!(config, before);
            let at = |words: &str| texts.iter().position(|t| t == words).unwrap_or_else(|| panic!("no {words}: {texts:?}"));
            let (units, worlds) = (at("UNIT STYLE"), at("WORLD STYLE"));
            assert!(units < worlds, "the units' first: {texts:?}");
            // (Each with both choices, the default first.)
            for row in [&texts[units..worlds], &texts[worlds..]] {
                let choice = |words: &str| row.iter().position(|t| t == words).unwrap_or_else(|| panic!("no {words}: {row:?}"));
                assert!(choice("REBORN") < choice("ENHANCED CLASSIC"), "{row:?}");
            }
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
        for row in ["WHEN THE GAME STARTS", "SKIP THE INTRO", "LAUNCHER MUSIC", "LOOK FOR UPDATES", "THEMED LAUNCHER CURSORS", "BATTLE PICTURES", "ENABLE EXPERIMENTAL FEATURES"] {
            assert!(texts.iter().any(|text| text == row), "{row}: {texts:?}");
        }
        config.audio.launcher_music = !config.audio.launcher_music;
        config.audio.master = 0.25;
        config.updates.check = !config.updates.check;
        config.launcher.skip_intro = !config.launcher.skip_intro;
        config.launcher.battle_pictures = false;
        restore(Category::Sound, &mut config);
        assert_eq!(config.audio.master, Config::default().audio.master);
        assert_ne!(config.audio.launcher_music, Config::default().audio.launcher_music, "the Sound category's defaults leave the launcher's music");
        restore(Category::Launcher, &mut config);
        assert_eq!(config.audio.launcher_music, Config::default().audio.launcher_music);
        assert_eq!(config.updates.check, Config::default().updates.check);
        assert_eq!(config.launcher.skip_intro, Config::default().launcher.skip_intro);
        assert!(config.launcher.battle_pictures);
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
            (Category::Interface, "MARKS OVER UNITS", "idle"),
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
        config.gameplay.unit_marks = false;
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
        restore_all(&mut config, None);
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
                restore_all(&mut config, None);
                if KEPT.contains(&(section, key.as_str())) {
                    assert_eq!(config, changed, "{section}.{key} is no setting of these pages: it stays");
                } else {
                    assert_eq!(config, Config::default(), "{section}.{key} goes back to its default");
                }
                take_all(&mut config, &changed);
                assert_eq!(config, changed, "{section}.{key} is as it was again, taken back from the settings before");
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
        /// The screen fills the window in a height of its own, as in the launcher (else it scrolls in it); the
        /// search stands over it, in its host's head.
        fitted: bool,
        headed: bool,
        /// They stand on the launcher's page ([`SettingsView::stand`]), its steel this heavy; what its own search field
        /// has in it; and where everything stood as last drawn.
        standing: Option<f32>,
        searches: Option<String>,
        wall: Option<Wall>,
        /// The controls as last drawn ([`Spoken`]), and the volumes there were to hear so far.
        spoken: Vec<Spoken>,
        heard: Vec<Volume>,
    }

    /// A control as a screen reader has it: what it is and is called, its place in the window's pixels, and
    /// whether it can be used and has the keyboard's focus.
    #[derive(Clone, Debug)]
    struct Spoken {
        id: egui::accesskit::NodeId,
        role: egui::accesskit::Role,
        name: String,
        rect: egui::Rect,
        works: bool,
        focused: bool,
    }

    /// A control with a number as last drawn: what it is, its number and its place in the window's pixels.
    #[derive(Clone, Copy, Debug)]
    struct Numbered {
        role: egui::accesskit::Role,
        value: f64,
        rect: egui::Rect,
    }

    impl Window {
        fn new(category: Category, pixels: egui::Vec2) -> Window {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            ctx.enable_accesskit();
            let mut view = SettingsView::default();
            view.open(category);
            let mut window = Window { ctx, view, config: Config::default(), pixels, time: 1.0, fitted: false, headed: false, standing: None, searches: None, wall: None, spoken: Vec::new(), heard: Vec::new() };
            window.settle();
            window
        }

        /// The launcher's: the screen in a height of its own, everything as it came.
        fn fitted(category: Category, pixels: egui::Vec2) -> Window {
            let mut window = Window::new(category, pixels);
            crate::pad::keep_focus(&window.ctx);
            window.config = Config::default().as_it_came(host().native, host().gpu_kind);
            window.fitted = true;
            window.settle();
            window
        }

        /// On the launcher's page: the categories on the wall, the screens the settings stand on beside them.
        fn on_the_wall(category: Category, weight: f32, pixels: egui::Vec2) -> Window {
            let mut window = Window::fitted(category, pixels);
            window.standing = Some(weight);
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
            (host.height, host.in_game) = (None, !self.fitted);
            let (view, config) = (&mut self.view, &mut self.config);
            let (fitted, headed, standing, searches) = (self.fitted, self.headed, self.standing, self.searches.clone());
            let (mut heard, mut wall) = (None, None);
            let mut output = self.ctx.run_ui(raw, |ui| {
                if !fitted {
                    crate::scroll::show(ui, ScrollArea::vertical().auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| view.show(ui, config, &host));
                    return;
                }
                if headed {
                    view.search_box(ui, 300.0);
                }
                if let Some(text) = &searches {
                    view.searched(ui.ctx(), text);
                }
                host.height = Some(ui.available_height());
                if let Some(weight) = standing {
                    let room = Rect::from_min_size(ui.cursor().min, ui.available_size());
                    let aside = (room.width() * 0.31).clamp(300.0, 620.0).min(room.width() * 0.5).floor();
                    let aside = stands_beside(ui, room.width(), weight, aside).then_some(aside);
                    view.stand(Standing { weight, aside, picture: false });
                    wall = Some(Wall::of(&wall::Asked { room, weight, categories: Category::shown(true).count(), longest: longest(ui, weight, true), aside, picture: false }));
                }
                heard = view.show(ui, config, &host).heard.or(heard);
            });
            self.wall = wall;
            self.heard.extend(heard);
            output.textures_delta.clear();
            let zoom = self.ctx.zoom_factor();
            let tree = output.platform_output.accesskit_update.expect("an accessibility tree");
            let nodes = tree.nodes;
            let place = |node: &egui::accesskit::Node| node.bounds().map(|at| egui::Rect::from_min_max(egui::pos2(at.x0 as f32, at.y0 as f32), egui::pos2(at.x1 as f32, at.y1 as f32)) * zoom);
            let words = |id| nodes.iter().find(|(other, _)| other == id).and_then(|(_, label)| label.value().or(label.label()));
            self.spoken = nodes
                .iter()
                .filter_map(|(id, node)| {
                    let name = node.label().map_or_else(|| node.labelled_by().iter().filter_map(words).collect::<Vec<_>>().join(" "), str::to_owned);
                    Some(Spoken { id: *id, role: node.role(), name, rect: place(node)?, works: !node.is_disabled(), focused: *id == tree.focus })
                })
                .collect();
            let mut found: Vec<Numbered> = nodes
                .iter()
                .filter_map(|(_, node)| Some(Numbered { role: node.role(), value: node.numeric_value()?, rect: place(node)? }))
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
            self.frame(vec![egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE }])
        }

        fn tap(&mut self, key: Key) {
            self.key(key, true);
            self.key(key, false);
            self.frame(Vec::new());
        }

        fn wait(&mut self, seconds: f64) {
            self.time += seconds;
            self.frame(Vec::new());
        }

        /// The control called `name` in the last frame.
        fn named(&self, name: &str) -> Option<&Spoken> {
            self.spoken.iter().find(|control| control.role != Role::Label && control.name == name)
        }

        fn click(&mut self, name: &str) {
            let at = self.named(name).unwrap_or_else(|| panic!("{name} is there: {:?}", self.spoken)).rect.center();
            self.pointer(at, Some(true));
            self.pointer(at, Some(false));
            self.frame(Vec::new());
        }

        /// Gives the keyboard's focus to the control `id`, as Tab would.
        fn focus(&mut self, id: egui::accesskit::NodeId) {
            use egui::accesskit::{Action, ActionRequest, TreeId};
            self.frame(vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Action::Focus, target_tree: TreeId::ROOT, target_node: id, data: None })]);
            self.frame(Vec::new());
        }

        fn focus_on(&mut self, name: &str) {
            let id = self.named(name).unwrap_or_else(|| panic!("{name} is there: {:?}", self.spoken)).id;
            self.focus(id);
            assert_eq!(self.focused().map(|control| control.name.as_str()), Some(name));
        }

        /// The control that has the keyboard's focus in the last frame.
        fn focused(&self) -> Option<&Spoken> {
            self.spoken.iter().find(|control| control.focused && control.role != Role::Window)
        }

        /// A page come back to: a frame that does not draw it, and one that does.
        fn leave_and_come_back(&mut self) {
            self.time += 1.0;
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.pixels)), time: Some(self.time), ..Default::default() };
            self.ctx.run_ui(raw, |_| ()).drop_without_applying_deltas();
            self.settle();
        }
    }

    use egui::accesskit::Role;

    /// A setting changed is marked and counted; its arrow, by the pointer or the keys, puts back that one alone,
    /// the keys left on the setting. CHANGED lists what is not as it came, and goes on listing what was put back
    /// until it is come back to.
    #[test]
    fn what_was_changed_is_marked_and_goes_back_one_by_one() {
        let back = |name: &str| format!("{}, {name}", t("Back to how it came"));
        let mut window = Window::fitted(Category::Gameplay, vec2(1100.0, 640.0));
        assert_eq!(window.view.changed.count(), 0, "{:?}", window.view.changed.names());
        window.click("AUTOSAVE");
        window.click("BATTLE TIPS");
        assert!(!window.config.gameplay.autosave && window.view.changed.names() == ["AUTOSAVE", "BATTLE TIPS"]);
        assert!(window.named(&back("UNIT LIMIT")).is_none());
        window.click(&back("AUTOSAVE"));
        assert!(window.config.gameplay.autosave && !window.config.gameplay.start_tips, "that one alone");
        window.focus_on(&back("BATTLE TIPS"));
        window.tap(Key::Enter);
        assert!(window.config.gameplay.start_tips);
        assert_eq!(window.focused().map(|control| control.name.as_str()), Some("BATTLE TIPS"), "the keys stay on the setting");

        // Of every category, a key too.
        window.click("AUTOSAVE");
        window.config.graphics.bloom = false;
        window.config.keys.set("move", "K");
        window.settle();
        window.view.show_changed();
        window.settle();
        // (A key's arrow says which key it gives back.)
        let listed = |window: &Window| window.spoken.iter().filter(|c| c.role == Role::Button && c.name.starts_with("Back to ")).count();
        assert_eq!((window.view.changed.count(), listed(&window)), (3, 3), "{:?}", window.view.changed.names());
        assert!(window.named("UNIT LIMIT").is_none(), "nothing that is as it came");
        window.click(&back("AUTOSAVE"));
        assert!(window.config.gameplay.autosave && window.named("AUTOSAVE").is_some() && listed(&window) == 2, "put back in sight");
        window.leave_and_come_back();
        assert!(window.named("AUTOSAVE").is_none() && listed(&window) == 2);
        // RESTORE DEFAULTS and RESET ALL leave nothing changed.
        restore_all(&mut window.config, host().native);
        window.settle();
        assert_eq!(window.view.changed.count(), 0, "{:?}", window.view.changed.names());
    }

    /// Every switch turns the setting it names, that one alone, and turned again puts it back; one that has no use as
    /// the others stand turns nothing.
    #[test]
    fn a_switch_turns_what_it_names() {
        let mut turned = Vec::new();
        for category in Category::ALL {
            let mut window = Window::fitted(category, vec2(1100.0, 4000.0));
            // (As after the first start, which sets them up for the computer before anybody sees them.)
            window.config.graphics.set_up = true;
            window.config = window.config.as_it_came(host().native, host().gpu_kind);
            window.settle();
            let switches: Vec<_> = window.spoken.iter().filter(|control| control.role == Role::CheckBox).map(|control| (control.name.clone(), control.works)).collect();
            for (name, works) in switches {
                window.click(&name);
                assert_eq!(window.view.changed.names(), if works { vec![name.as_str()] } else { vec![] }, "{name}, in {category:?}");
                window.click(&name);
                assert_eq!(window.view.changed.count(), 0, "{name}, turned back: {:?}", window.view.changed.names());
                turned.extend(works.then_some(name));
            }
        }
        for name in ["AUTOSAVE", "EDGE SCROLLING", "STRATEGIC ICONS", "MARKS OVER UNITS", "REDUCED MOTION", "BLOOM", "VERTICAL SYNC"] {
            assert!(turned.iter().any(|other| other == name), "{name} has a switch: {turned:?}");
        }
    }

    /// CLASSIC TA chosen, everything is 1997's and nothing is marked as changed; a setting changed against it, on
    /// whichever page, makes it CUSTOM, and changed back CLASSIC TA again. TA REBORN comes back as it was left, and so
    /// does the mixture.
    #[test]
    fn the_experience_goes_with_the_settings() {
        use ta_config::Experience;
        let choice = |window: &Window, name: &str| window.spoken.iter().find(|c| c.role != Role::Label && c.name.starts_with(name)).unwrap_or_else(|| panic!("{name}: {:?}", window.spoken)).name.clone();
        let mut window = Window::fitted(Category::Gameplay, vec2(1280.0, 900.0));
        window.config.gameplay.player_name = "Kestrel".into();
        window.config.gameplay.autosave = false;
        window.config.gameplay.unit_limit = 2000;
        window.settle();
        let mine = window.config.clone();
        assert_eq!(window.config.experience(), Experience::Reborn);
        window.click(&choice(&window, "CLASSIC TA"));
        assert_eq!(window.config.experience(), Experience::Classic);
        let p = &window.config.gameplay;
        assert_eq!((p.player_name.as_str(), p.autosave, p.unit_limit, p.movement), ("Kestrel", false, 250, Movement::Classic), "what it has no say in stays");
        window.settle();
        assert_eq!(window.view.changed.names(), ["AUTOSAVE"], "the experience is nothing changed");

        window.click(&choice(&window, "IN FORMATION"));
        assert_eq!(window.config.experience(), Experience::Custom);
        window.settle();
        assert_eq!(window.view.changed.names(), ["HOW UNITS MOVE", "AUTOSAVE"]);
        window.click(&choice(&window, "AS IN TA"));
        assert_eq!(window.config.experience(), Experience::Classic);
        window.view.open(Category::Graphics);
        window.settle();
        window.config.graphics.bloom = true;
        window.settle();
        assert_eq!(window.config.experience(), Experience::Custom);
        window.view.open(Category::Gameplay);
        window.settle();

        window.click(&choice(&window, "TA REBORN"));
        let mut there = window.config.clone();
        there.experiences = mine.experiences.clone();
        assert_eq!(there, mine, "as it was left");
        window.click(&choice(&window, "CUSTOM"));
        assert_eq!((window.config.experience(), window.config.graphics.bloom, window.config.graphics.camera), (Experience::Custom, true, CameraStyle::Classic));
    }

    /// RESTORE DEFAULTS puts a page back to how it came in the experience it is in; RESET ALL SETTINGS puts all of it
    /// back to TA REBORN, and its UNDO brings the player's back.
    #[test]
    fn restoring_goes_by_the_experience() {
        use ta_config::Experience;
        let mut config = Config::default().as_it_came(host().native, host().gpu_kind);
        assert!(config.choose_experience(Experience::Classic));
        let classic = config.clone();
        config.gameplay.speed = 1.5;
        config.gameplay.classic_interface = false;
        config.graphics.camera = CameraStyle::Modern;
        config.gameplay.order_button = OrderButton::Right;
        config.gameplay.movement = Movement::Modern;
        config.note_experience();
        for category in Category::ALL {
            restore_category(category, &mut config, host().native, host().gpu_kind);
        }
        assert_eq!(config.experience(), Experience::Classic);
        assert_eq!((&config.gameplay, config.graphics.camera, config.graphics.unlit()), (&classic.gameplay, CameraStyle::Classic, true));

        let before = config.clone();
        restore_all(&mut config, host().native);
        assert_eq!(config.experience(), Experience::Reborn);
        assert_eq!(config.gameplay, Config::default().gameplay);
        // (CLASSIC TA is forgotten as it was left: chosen again it is as it comes.)
        take_all(&mut config, &before);
        assert_eq!(config, before);
    }

    /// The plaque tells of what the pointer is on, or the keys, whichever moved last; of a category that is
    /// pointed at; and of what was looked at last while nothing is.
    #[test]
    fn the_plaque_tells_of_what_is_looked_at() {
        // (On a sheet, and on the launcher's page; and where nothing is to be told of in each.)
        let sheet = Window::fitted(Category::Gameplay, vec2(1100.0, 640.0));
        let page = Window::on_the_wall(Category::Gameplay, 1.0, vec2(1156.0, 668.0));
        for (mut window, nothing) in [(sheet, pos2(700.0, 636.0)), (page, pos2(1100.0, 640.0))] {
            assert_eq!(window.view.says.name, "GAMEPLAY", "what is listed, to begin with");
            let at = window.named("AUTOSAVE").unwrap().rect.center();
            window.pointer(at - vec2(200.0, 0.0), None);
            window.frame(Vec::new());
            assert_eq!(window.view.says.key, "AUTOSAVE", "anywhere on its row");
            assert!(!window.view.says.words().is_empty());
            window.focus_on("BATTLE TIPS");
            assert_eq!(window.view.says.key, "BATTLE TIPS", "the keys moved last");
            window.pointer(at, None);
            window.frame(Vec::new());
            assert_eq!(window.view.says.key, "AUTOSAVE", "the pointer did");
            let sound = window.named("SOUND").unwrap().rect.center();
            window.pointer(sound, None);
            window.frame(Vec::new());
            assert_eq!(window.view.says.name, "SOUND");
            window.pointer(nothing, None);
            window.frame(Vec::new());
            assert_eq!(window.view.says.key, "AUTOSAVE", "looked at last");
            window.view.open(Category::Sound);
            window.settle();
            assert_eq!(window.view.says.name, "SOUND", "another category begins with itself");
        }
    }

    /// On the launcher's page, in a large window and a small one, every category has its button where the wall has room for
    /// it, and every control of its settings is on the great screen: none under the steel at its sides, none over another.
    #[test]
    fn on_the_wall_every_control_has_its_place() {
        for (weight, wide, high) in [(1.0, 1156.0, 668.0), (0.74, 808.0, 506.0), (0.62, 616.0, 330.0)] {
            for category in Category::shown(true) {
                let window = Window::on_the_wall(category, weight, vec2(wide, high));
                let wall = window.wall.as_ref().unwrap();
                let at = format!("{} at {wide}x{high}", category.label());
                for (name, button) in Category::shown(true).map(Category::label).chain(["CHANGED"]).zip(&wall.buttons) {
                    let place = window.named(name).unwrap_or_else(|| panic!("{at}: no {name}")).rect;
                    assert!((place.min - button.min).abs().max_elem() < 1.5 && (place.max - button.max).abs().max_elem() < 1.5, "{at}: {name} at {place:?}, not {button:?}");
                }
                let path = wall.list.path;
                let glass = path.shrink(steel::half(weight) - 0.5);
                let controls = [Role::Slider, Role::SpinButton, Role::ComboBox, Role::TextInput, Role::Button, Role::RadioButton, Role::CheckBox, Role::Switch];
                let listed: Vec<&Spoken> = window.spoken.iter().filter(|c| controls.contains(&c.role) && path.contains(c.rect.center())).collect();
                assert!(listed.len() > 2, "{at}: {listed:?}");
                for (i, a) in listed.iter().enumerate() {
                    assert!(a.rect.min.x >= glass.min.x && a.rect.max.x <= glass.max.x, "{at}: {a:?} runs under the steel of {path:?}");
                    for b in &listed[i + 1..] {
                        assert!(!a.rect.shrink(1.0).intersects(b.rect.shrink(1.0)), "{at}: {a:?} over {b:?}");
                    }
                }
            }
        }
    }

    /// A search field of the host's own: what it has in it is searched for over every category, the keys go on from it
    /// into the list, and there is no category for RESTORE DEFAULTS to put back while a search lists the settings, or
    /// CHANGED does.
    #[test]
    fn a_hosts_own_search_is_over_every_category() {
        let mut window = Window::on_the_wall(Category::Sound, 1.0, vec2(1156.0, 668.0));
        assert_eq!(window.view.restorable(), Some(Category::Sound));
        window.searches = Some("autosave".into());
        window.settle();
        assert!(window.named("AUTOSAVE").is_some() && window.named("UNIT LIMIT").is_none(), "{:?}", window.spoken);
        assert_eq!((window.view.typed(), window.view.restorable()), ("autosave", None));
        window.view.enter_the_list();
        window.settle();
        assert_eq!(window.focused().map(|control| control.name.as_str()), Some("AUTOSAVE"), "the first thing in it");
        window.searches = Some(String::new());
        window.settle();
        assert_eq!(window.view.restorable(), Some(Category::Sound), "the one that was shown");
        window.view.show_changed();
        window.settle();
        assert_eq!(window.view.restorable(), None);
    }

    /// Up from the first category is the search over the page, and down from there the categories again.
    #[test]
    fn up_from_the_first_category_is_the_search() {
        let mut window = Window::on_the_wall(Category::Gameplay, 1.0, vec2(1156.0, 720.0));
        window.headed = true;
        window.settle();
        window.focus_on("GAMEPLAY");
        window.tap(Key::ArrowUp);
        assert!(window.focused().is_some_and(|control| control.name.contains("Search settings")), "{:?}", window.focused());
    }

    /// What the benchmark measured of a setting is told by the setting's name: each of those names is a setting's.
    #[test]
    fn what_a_setting_costs_is_told_by_its_name() {
        use ta_config::benchmark::{Effect, EffectRun, Report, Stats};
        let run = |effect: Effect| EffectRun { effect, stats: Stats { gpu_ms: if effect == Effect::High { 10.0 } else { 8.0 }, ..Stats::default() } };
        let report = Report { gpu_timed: true, effects: Effect::ALL.map(run).to_vec(), ..Report::default() };
        let (config, launcher) = (Config::default(), Host { in_game: false, ..host() });
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut every = Vec::new();
        ctx.run_ui(egui::RawInput::default(), |ui| every = SettingsView::every(ui, &config, &launcher)).drop_without_applying_deltas();
        let told = every.iter().filter(|setting| crate::benchmark::cost(&report, &setting.name).is_some()).count();
        assert_eq!(told, Effect::ALL.len() - 1, "every effect it plays but High itself");
    }

    /// The plaque under the list is as tall from row to row as the category's longest words need: the list's
    /// foot stays where it is under the pointer.
    #[test]
    fn the_plaque_is_as_tall_from_row_to_row() {
        for category in Category::shown(true) {
            let mut window = Window::fitted(category, vec2(780.0, 700.0));
            let tall = window.view.strip.expect("a plaque under the list").2;
            assert!(STRIP.contains(&tall), "{}: {tall}", category.label());
            let list = |at: egui::Rect| at.min.x > 300.0 && at.min.y > 0.0 && at.max.y < 700.0 - tall - GAP;
            let rows: Vec<egui::Pos2> = window.spoken.iter().filter(|c| list(c.rect) && !matches!(c.role, Role::Label | Role::Window)).map(|c| c.rect.center()).collect();
            assert!(rows.len() > 2, "{}: {:?}", category.label(), window.spoken);
            for at in rows {
                window.pointer(at, None);
                window.frame(Vec::new());
                assert_eq!(window.view.strip.unwrap().2, tall, "{}: {}", category.label(), window.view.says.name);
            }
        }
    }

    /// The keyboard drawn under CONTROLS: the key under the pointer is told of; a click leads to its action's
    /// row, another to the next of its actions; with Ctrl clicked down, to what it does with Ctrl; and it gives
    /// the action that waits for a key the one clicked, but none the left mouse button.
    #[test]
    fn the_drawn_keyboard_leads_to_its_actions_and_binds_them() {
        let mut window = Window::fitted(Category::Controls, vec2(1100.0, 640.0));
        let on = |window: &Window, name: &str| board::drawn(&window.ctx, name).center();
        let press = |window: &mut Window, name: &str| {
            let at = on(window, name);
            window.pointer(at, Some(true));
            window.pointer(at, Some(false));
            window.settle();
        };
        window.config.keys = Keys::default();
        window.config.keys.set("move", "B");
        window.settle();
        let at = on(&window, "B");
        window.pointer(at, None);
        window.frame(Vec::new());
        assert_eq!((window.view.says.key, window.view.says.name.as_str()), ("B", "B"));
        let name = crate::keys::what(Keys::actions().find(|action| action.0 == "move").unwrap());
        assert!(window.view.says.words().contains(&name), "{:?}", window.view.says);
        // To its row, scrolled into the list.
        press(&mut window, "B");
        assert_eq!(window.view.told.as_ref().map(|told| told.key), Some("move"));
        let list = board::drawn(&window.ctx, "Backtick").min.y;
        let row = window.spoken.iter().find(|c| c.role == Role::Button && c.name.ends_with(&format!(", {name}"))).unwrap_or_else(|| panic!("its row: {:?}", window.spoken)).rect;
        assert!(row.min.y > 0.0 && row.max.y < list, "in sight, over the keyboard: {row:?}");
        // Two actions on one key: one after the other.
        window.config.keys.set("stop", "B");
        window.settle();
        press(&mut window, "B");
        let first = window.view.told.as_ref().unwrap().key;
        press(&mut window, "B");
        let second = window.view.told.as_ref().unwrap().key;
        assert!(first != second && ["move", "stop"].contains(&first) && ["move", "stop"].contains(&second), "{first} {second}");
        // Ctrl clicked down, and up again.
        window.config.keys.set("guard", "Ctrl+B");
        press(&mut window, "Ctrl");
        press(&mut window, "B");
        assert_eq!(window.view.told.as_ref().unwrap().key, "guard");
        press(&mut window, "Ctrl");
        // A key for the action that waits for one.
        window.view.capture("attack");
        window.settle();
        press(&mut window, "MouseLeft");
        assert!(window.view.capturing(), "no order has the left button");
        press(&mut window, "Y");
        assert_eq!((window.config.keys.get("attack"), window.view.capturing()), ("Y", false));
        // The rest of the page keeps its keys: Tab goes on, a letter tells of its key.
        window.tap(Key::T);
        assert_eq!(window.view.told.as_ref().map(|told| told.key), Some("T"));
        // Left for another category, nothing stays held down on it.
        press(&mut window, "Shift");
        window.view.open(Category::Gameplay);
        window.view.switched(&window.ctx.clone());
        window.view.open(Category::Controls);
        window.settle();
        press(&mut window, "Y");
        assert_eq!(window.view.told.as_ref().unwrap().key, "attack");
    }

    /// A volume is heard once, as its slider is let go of; by the keys or typed, once they rest.
    #[test]
    fn a_volume_is_heard_once_as_it_is_let_go_of() {
        let mut window = Window::fitted(Category::Sound, vec2(1100.0, 640.0));
        let slider = window.spoken.iter().find(|c| c.role == Role::Slider && c.name.contains("UNIT VOICES")).expect("the slider").clone();
        window.pointer(slider.rect.center(), Some(true));
        for step in 1..6 {
            window.pointer(slider.rect.center() + vec2(4.0 * step as f32, 0.0), None);
        }
        assert!(window.heard.is_empty(), "not on its way");
        window.pointer(slider.rect.center() + vec2(20.0, 0.0), Some(false));
        window.settle();
        assert_eq!(std::mem::take(&mut window.heard), [Volume::Voices]);
        window.focus(slider.id);
        for _ in 0..3 {
            window.tap(Key::ArrowLeft);
        }
        assert!(window.heard.is_empty(), "not at every step");
        window.wait(0.5);
        window.settle();
        assert_eq!(window.heard, [Volume::Voices]);
        // (Any other setting is no volume.)
        window.click("UNIT REPLIES");
        window.wait(0.5);
        assert_eq!(window.heard.len(), 1);
    }

    /// With the search in its host's head there is the one, over every category, CHANGED too; and the
    /// categories have its room.
    #[test]
    fn a_search_in_the_hosts_head_is_the_only_one() {
        let mut window = Window::fitted(Category::Gameplay, vec2(1100.0, 640.0));
        let search = |window: &Window| window.spoken.iter().filter(|c| c.name.contains("Search settings")).map(|c| c.id).collect::<Vec<_>>();
        let fields = |window: &Window| search(window).len();
        assert_eq!(fields(&window), 1);
        window.headed = true;
        window.settle();
        assert_eq!(fields(&window), 1);
        window.view.show_changed();
        window.settle();
        window.focus(search(&window)[0]);
        window.frame(vec![egui::Event::Text("autosave".into())]);
        window.settle();
        assert!(window.named("AUTOSAVE").is_some() && window.named("UNIT LIMIT").is_none() && window.view.only.is_none(), "the search is over all of them");
        window.tap(Key::Escape);
        assert!(window.view.search_text().is_empty() && window.named("UNIT LIMIT").is_some());
    }

    /// Every control says which setting it is, by its row's label, beside it and under it: a screen reader
    /// had a percentage to read out, a letter for a key, "OFF" or nothing at all, and no more. No two of a
    /// kind on a page are called the same.
    #[test]
    fn every_control_is_named_by_its_row() {
        let mut count = std::collections::BTreeMap::<String, usize>::new();
        for category in Category::shown(true) {
            for width in [1200.0, 420.0] {
                let mut window = Window::new(category, vec2(width, 9000.0));
                // (The boxes of a window's size of one's own, and a key of the player's own, whose row has all its marks.)
                (window.config.graphics.width, window.config.graphics.height) = (1700, 900);
                window.config.keys.set("move", "K");
                window.settle();
                let mut called = std::collections::HashSet::new();
                for control in &window.spoken {
                    if !matches!(control.role, Role::Slider | Role::SpinButton | Role::ComboBox | Role::TextInput | Role::SearchInput | Role::Button | Role::RadioButton | Role::CheckBox | Role::Switch) {
                        continue;
                    }
                    let role = format!("{:?}", control.role);
                    assert!(!control.name.trim().is_empty(), "{} at {width}: {control:?}", category.label());
                    assert!(called.insert((role.clone(), control.name.clone())), "{} at {width}: two of {control:?}", category.label());
                    *count.entry(role).or_default() += 1;
                }
            }
        }
        for (role, least) in [("Slider", 20), ("SpinButton", 20), ("ComboBox", 6), ("Button", 200)] {
            assert!(count.get(role).is_some_and(|n| *n >= least), "{role}: {count:?}");
        }
    }

    /// The second click of a double click on RESTORE DEFAULTS, or RESTORE DEFAULT KEYS, answers nothing: every
    /// key of the player's own went with it, in a third of a second. A yes once the question has been up for
    /// half a second is one. Nor is a question left open behind the player's back.
    #[test]
    fn a_double_click_restores_nothing() {
        for pixels in [vec2(1120.0, 720.0), vec2(1120.0, 9000.0), vec2(600.0, 9000.0)] {
            for (category, ask, yes) in [(Category::Controls, "RESTORE DEFAULT KEYS", "REALLY RESTORE DEFAULT KEYS?"), (Category::Controls, "RESTORE DEFAULTS", "RESTORE"), (Category::Gameplay, "RESTORE DEFAULTS", "RESTORE")] {
                let mut window = Window::new(category, pixels);
                window.config.keys.set("move", "K");
                window.config.keys.set("attack", "J");
                window.config.gameplay.unit_limit = 700;
                let own = window.config.clone();
                window.settle();
                let there = window.named(ask).unwrap_or_else(|| panic!("{ask} at {pixels:?}")).rect;
                if !egui::Rect::from_min_size(egui::Pos2::ZERO, pixels).contains_rect(there) {
                    continue;
                }
                window.click(ask);
                for _ in 0..3 {
                    window.wait(0.06);
                }
                // (Where the answer is now, a quarter of a second after the first click; and where that was made.)
                window.click(yes);
                assert_eq!(window.config, own, "{ask} at {pixels:?}: nothing goes with the second click");
                window.pointer(there.center(), Some(true));
                window.pointer(there.center(), Some(false));
                window.frame(Vec::new());
                assert_eq!(window.config, own, "{ask} at {pixels:?}");
                assert!(window.named(yes).is_some(), "{ask} at {pixels:?}: still asked");
                // The page left and come back to asks nothing.
                window.leave_and_come_back();
                assert!(window.named(yes).is_none() && window.named(ask).is_some(), "{ask} at {pixels:?}: asked anew");
                window.click(ask);
                window.wait(0.6);
                // (All of the question is in sight by then, wherever its button was.)
                window.settle();
                window.click(yes);
                assert_ne!(window.config, own, "{ask} at {pixels:?}: a yes is a yes");
                assert_eq!(window.config.keys.bindings.is_empty(), category == Category::Controls);
            }
        }
    }

    /// With the keys (or a pad) the player's place on the page is kept: on a key's button once its new key is
    /// caught or refused, whatever key that was; on KEEP as RESTORE DEFAULTS asks, and on RESTORE DEFAULTS
    /// once that is answered. egui let go of it, and the way began again at the top: about forty Tabs from
    /// one key to the next.
    #[test]
    fn the_keys_keep_their_place_on_the_page() {
        let on = |window: &Window| window.focused().map(|control| control.name.clone());
        let with_keys = |category: Category| {
            let mut window = Window::new(category, vec2(1120.0, 9000.0));
            crate::pad::keep_focus(&window.ctx);
            window.settle();
            window
        };
        for (key, after) in [(Key::K, "Move, K"), (Key::Escape, "Move, M"), (Key::ArrowDown, "Move, Down"), (Key::Tab, "Move, Tab")] {
            let mut window = with_keys(Category::Controls);
            window.focus_on("Move, M");
            window.tap(Key::Enter);
            assert!(window.view.capturing());
            window.tap(key);
            window.settle();
            assert!(!window.view.capturing());
            assert_eq!(on(&window).as_deref(), Some(after), "{key:?} pressed for it");
            // (And Enter asks for the next one.)
            window.tap(Key::Enter);
            assert!(window.view.capturing(), "{key:?}");
        }
        for (answer, restored) in [("KEEP", false), ("RESTORE", true)] {
            let mut window = with_keys(Category::Gameplay);
            window.config.gameplay.unit_limit = 700;
            window.settle();
            window.focus_on("RESTORE DEFAULTS");
            window.tap(Key::Enter);
            window.settle();
            assert_eq!(on(&window).as_deref(), Some("KEEP"), "the question opens on what changes nothing");
            window.wait(0.6);
            window.focus_on(answer);
            window.tap(Key::Enter);
            window.settle();
            assert_eq!((on(&window).as_deref(), window.config.gameplay.unit_limit != 700), (Some("RESTORE DEFAULTS"), restored), "{answer}");
        }
        // RESTORE DEFAULT KEYS goes with the keys it was for: the row over it has the focus.
        let mut window = with_keys(Category::Controls);
        window.config.keys.set("move", "K");
        window.settle();
        window.focus_on("RESTORE DEFAULT KEYS");
        window.tap(Key::Enter);
        assert_eq!(on(&window).as_deref(), Some("REALLY RESTORE DEFAULT KEYS?"));
        window.wait(0.6);
        window.tap(Key::Enter);
        window.settle();
        assert!(window.config.keys.bindings.is_empty());
        assert!(on(&window).is_some_and(|name| name.contains(", ")), "a key's button: {:?}", window.focused());
    }

    /// Enter in a field takes what was typed and the field keeps the keyboard's focus: a number's box, the
    /// player's name. Not one clicked into: there Enter is the end of it, as it was.
    #[test]
    fn enter_in_a_field_keeps_the_keys_there() {
        for (field, typed) in [("UNIT LIMIT", "700"), ("COMMANDER NAME", "Kestrel")] {
            for clicked in [false, true] {
                let mut window = Window::new(Category::Gameplay, vec2(1120.0, 9000.0));
                crate::pad::keep_focus(&window.ctx);
                window.settle();
                let own = window.spoken.iter().find(|c| c.name == field && matches!(c.role, Role::SpinButton | Role::TextInput)).unwrap_or_else(|| panic!("{field}: {:?}", window.spoken)).clone();
                if clicked {
                    window.pointer(own.rect.center(), Some(true));
                    window.pointer(own.rect.center(), Some(false));
                    window.frame(Vec::new());
                } else {
                    window.focus(own.id);
                }
                assert_eq!(window.focused().map(|control| control.id), Some(own.id), "{field}");
                window.frame(vec![egui::Event::Text(typed.into())]);
                window.tap(Key::Enter);
                window.settle();
                let taken = match field {
                    "UNIT LIMIT" => window.config.gameplay.unit_limit.to_string(),
                    _ => window.config.gameplay.player_name.clone(),
                };
                assert!(taken.contains(typed), "{field}: {taken}");
                assert_eq!(window.focused().map(|control| control.id), (!clicked).then_some(own.id), "{field}, clicked into: {clicked}");
            }
        }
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
        launcher.optimise = Some(Optimise { recommendation: Some((&rec, words)), none: "", undo: None, held: None, report: None, effects: None });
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
        launcher.optimise = Some(Optimise { recommendation: Some((&rec, words)), none: "", undo: Some((&before, config.gameplay.unit_limit)), held: None, report: None, effects: None });
        let (_, texts) = frame(&mut view, &mut config, &launcher);
        for words in ["WHAT APPLY CHANGED", "✔ APPLIED", "UNDO"] {
            assert!(has(&texts, words), "{words}: {texts:?}");
        }
        assert!(!has(&texts, "APPLY THESE SETTINGS"));
        // No run of this computer: why, and QUICK RUN, held with why it cannot run now.
        launcher.optimise = Some(Optimise { recommendation: None, none: "No benchmark of this computer yet.", undo: None, held: Some("The game is running. Close it to run the benchmark."), report: None, effects: None });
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
