//! The launcher application: state, the frame layout (header, navigation rail, status bar)
//! and the actions the pages request.

use ta_ui::tooltip::TooltipExt as _;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, ScrollArea, Ui,
    UiBuilder, pos2, vec2,
};
use ta_config::Config;

use crate::Args;
use crate::battles::Battles;
use crate::capture::Capture;
use crate::detect::{self, Detection, Picked};
use crate::getmods::{Question, Source, Terms};
use crate::launch::{self, GameState};
use crate::modlist::{self, ModFolder, ModList};
use crate::persist::{ConfigStore, SaveStatus};
use crate::theme::{self, *};
use crate::update::{Step, UpdateState};
use crate::widgets::{self, NavIcon};
use ta_ui::metal;

#[cfg(test)]
pub(crate) mod clear;
#[cfg(test)]
pub(crate) mod driven;
#[cfg(test)]
mod rest;
mod events;
pub(crate) use events::UpdateWait;
mod profile_page;
mod profiles;
mod polish;
pub(crate) use polish::keys;
mod maps;

/// Width of the navigation rail.
const NAV_WIDTH: f32 = 208.0;
pub(crate) const PROJECT_URL: &str = "https://github.com/Jared-woodruff/TA-Reborn";
/// TA Reborn's website, where the header's logo leads; and its name as the logo shows it.
pub(crate) const WEBSITE_URL: &str = "https://ta-reborn.com/";
const WEBSITE_LABEL: &str = "TA-REBORN.COM";
/// How long the footer says the settings were saved.
const SAVED_SHOWN: Duration = Duration::from_secs(4);
/// Width of the narrow rail of icons in a small window.
const COMPACT_NAV_WIDTH: f32 = 58.0;
/// How far in from the rail the tray of what is under way comes up, and its chip stands under it.
const TRAY_IN: f32 = 8.0;
/// Height of a small window's header (its pipe at the foot, the profile control's 52 points over
/// it), and its emblem.
const COMPACT_HEADER: f32 = 72.0;
const COMPACT_EMBLEM: f32 = 34.0;
/// The steel pipes between the header, the navigation rail, the status bar and the page:
/// their thickness, and how far their centre lines are from the panels' edges.
const FRAME_PIPE: f32 = 5.0;
const FRAME_PIPE_AT: f32 = 6.0;
/// How wide a page grows in a big window (wider, it is centred in the room the frame leaves): the
/// libraries' grids and lists take all of it, the pages of cards (Play, the benchmark, the profile,
/// About) one column that fills a 1920-point window, and the settings' form a narrower one, so its
/// rows' names and controls stay within a glance of each other.
fn content_width(page: Page) -> f32 {
    match page {
        Page::Mods | Page::Maps | Page::Skins => f32::INFINITY,
        Page::Play | Page::Benchmark | Page::Profile | Page::About => 1600.0,
        Page::Settings => 1280.0,
    }
}

/// The room round a page, between it and the frame's pipes (and the window's edge): the same on
/// every side, [`space::XL`], or [`space::M`] in a small window.
pub(crate) fn page_margin(compact: bool) -> f32 {
    if compact { space::M } else { space::XL }
}

/// A page as it comes, moved by its `entrance`; as it is, once it has come. (Moved by nothing, egui would go
/// through every shape and every letter of it all the same, each frame.)
fn arriving<R>(ui: &mut Ui, entrance: egui::emath::TSTransform, page: impl FnOnce(&mut Ui) -> R) -> R {
    if entrance == egui::emath::TSTransform::IDENTITY { ui.scope(page).inner } else { ui.with_visual_transform(entrance, page).inner }
}

/// Where a page goes in the central area `room` (inside the frame): the margin all round, at most
/// its width wide and centred.
fn page_bounds(page: Page, room: Rect, compact: bool) -> Rect {
    let inner = room.shrink(page_margin(compact));
    let width = inner.width().max(1.0).min(content_width(page));
    Rect::from_min_size(pos2(inner.center().x - width / 2.0, inner.min.y), vec2(width, inner.height().max(1.0)))
}
/// A page comes in over this long, rising this far (from below when it is further down the rail
/// than the page before, from above when further up).
const PAGE_TIME: f64 = 0.26;
const PAGE_RISE: f32 = 14.0;
/// After this long with nothing touched (seconds), the idle animations (the banner's drift and
/// scan, the brass's gleam, the lamps' pulse) hold still until the mouse or the keys are touched
/// again: a window left open in front draws nothing more. Not while work is under way.
const SETTLE: f64 = 60.0;
/// At enlarged UI scales the navigation moves above the page, leaving its full width for
/// readable settings. Pages with fixed-width cards retain horizontal scrolling.
pub(crate) fn compact_layout(size: egui::Vec2) -> bool {
    size.x < 900.0 || size.y < 640.0
}
/// How long transient notices stay visible, in seconds.
const NOTICE_TIME: f64 = 5.0;
/// How many notices may wait behind the one shown.
const NOTICES_WAITING: usize = 4;

/// Why the game cannot start as an installed mod is just being replaced (marked for translation).
const MOD_GOES_IN: &str = ta_ui::i18n::n("Wait for mod installations to finish before starting the game.");
/// What closing the launcher does to a mod under way (marked for translation).
const INSTALL_AT_RISK: &str = ta_ui::i18n::n("A mod is still downloading or installing: closing stops it. A download goes on from there the next time.");
/// How long a mod's download broken off or cancelled is kept to go on from: a week, as one over a
/// slow line comes in several evenings.
const DOWNLOADS_KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

/// What the first start found and set (see [`ta_config::hardware`]).
pub(crate) struct FirstRun {
    /// The computer: the card says it in a line, in the menus' language ("NVIDIA GeForce RTX
    /// 3050 (8 GB) · 8 threads · 32 GB").
    pub computer: ta_config::hardware::Hardware,
    pub level: ta_config::Preset,
    pub size: (u32, u32),
    /// The language the menus were set to, as Windows' own (its name).
    pub language: Option<String>,
}

/// Pages of the launcher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum Page {
    #[default]
    Play,
    Mods,
    Maps,
    Skins,
    Profile,
    Settings,
    Benchmark,
    About,
}

/// The pages in the rail's order: Ctrl+1 to Ctrl+8 and the shortcuts list follow it.
pub(crate) const PAGES: [Page; 8] = [Page::Play, Page::Mods, Page::Maps, Page::Skins, Page::Profile, Page::Settings, Page::Benchmark, Page::About];

/// A page's icon in the rail.
pub(crate) fn page_icon(page: Page) -> NavIcon {
    match page {
        Page::Play => NavIcon::Play,
        Page::Mods => NavIcon::Mods,
        Page::Maps => NavIcon::Maps,
        Page::Skins => NavIcon::Graphics,
        Page::Profile => NavIcon::Profile,
        Page::Settings => NavIcon::Settings,
        Page::Benchmark => NavIcon::Benchmark,
        Page::About => NavIcon::About,
    }
}

/// The rail's groups: playing; the libraries; you; the launcher itself. These pages begin one.
fn starts_group(page: Page) -> bool {
    matches!(page, Page::Mods | Page::Profile | Page::Settings)
}

pub(crate) fn page_label(page: Page) -> &'static str {
    match page {
        Page::Play => ta_ui::i18n::n("PLAY"),
        Page::Mods => ta_ui::i18n::n("MODS"),
        Page::Maps => ta_ui::i18n::n("MAPS"),
        Page::Skins => ta_ui::i18n::n("SKINS"),
        Page::Profile => ta_ui::i18n::n("PROFILE"),
        Page::Settings => ta_ui::i18n::n("SETTINGS"),
        Page::Benchmark => ta_ui::i18n::n("BENCHMARK"),
        Page::About => ta_ui::i18n::n("ABOUT"),
    }
}

/// Something requested from a page; applied after the frame's UI has been built, so page
/// code never has to juggle borrows of the app state.
#[derive(Clone, Debug)]
pub enum Action {
    Play,
    Maps(crate::maps::Action),
    /// Opens the dialog that imports Supreme Commander's maps and factions at this tab (or at the
    /// other, where only its import is under way), looking for the game.
    SupcomOpen(crate::supcom::Tab),
    /// Picks the folder Supreme Commander: Forged Alliance is installed in (checked on a worker).
    SupcomBrowse,
    /// Uses this copy of the game of those found (GOG's, Steam's...).
    SupcomUse(std::path::PathBuf),
    /// Looks for the game again (not found, or the look failed): installed since, perhaps.
    SupcomLookAgain,
    /// Makes the chosen Supreme Commander maps into TA maps.
    SupcomImport,
    /// Stops the import after the map being made.
    SupcomStop,
    /// Makes the chosen factions into the mod `supcom-factions`.
    SupcomFactionsImport,
    /// Stops the factions' import: nothing is installed.
    SupcomFactionsStop,
    /// Makes the game's soundtrack into the mod `supcom-music`.
    SupcomMusicImport,
    /// Stops the music's import: nothing is installed.
    SupcomMusicStop,
    /// Makes the game's look for the menus into the mod `supcom-menus`.
    SupcomMenusImport,
    /// Stops the menus' import: nothing is installed.
    SupcomMenusStop,
    /// The import asked about goes ahead over another mod of its id (REPLACE AND IMPORT).
    SupcomReplace,
    /// Opens the Supreme Commander dialog at its wizard, to make in one go every part, the parts
    /// not imported yet, or those an older TA Reborn made (UPDATE ALL).
    SupcomWizard(crate::supcom_wizard::Kind),
    /// The wizard's IMPORT: the parts ticked made one after another.
    SupcomWizardImport,
    /// The wizard's STOP: its import ends once the part in hand is made.
    SupcomWizardStop,
    /// The dialog's tabs in the wizard's place (CHOOSE IN DETAIL…).
    SupcomTabs,
    /// The Mods page's offer of the wizard taken up (it opens) or put away (NOT NOW): not made
    /// again either way.
    SupcomOffer(bool),
    /// The Mods page's word on the wizard's parts left waiting as the launcher last closed taken
    /// up (the wizard opens, those parts ticked) or put away (NOT NOW): forgotten either way.
    SupcomPending(bool),
    /// The Mods page's UPDATE ALL bar put away (NOT NOW) until the next version of TA Reborn.
    SupcomUpdateLater,
    Rescan,
    BrowseInstall,
    /// Forgets the configured game folder and detects the install automatically.
    UseAutoDetect,
    OpenUrl(String),
    /// Shows the game in its store's app: GOG Galaxy's, or Steam's library.
    OpenGalaxy,
    OpenSteam,
    /// Asks the update source again.
    CheckUpdates,
    /// Applies the automatic check preference or a changed source.
    RefreshUpdates,
    /// Gets the new version: its setup downloaded, checked and run (the launcher closes for
    /// it), or its page opened for a copy Setup did not install.
    Update,
    /// Stops the new version's download.
    CancelUpdate,
    /// The new version's notes, in the dialog.
    ReleaseNotes,
    /// Shows the new version's card (on the Play page).
    ShowUpdate,
    /// Opens an existing file or folder in the system file manager.
    OpenPath(PathBuf),
    /// Creates a folder if needed, then opens it.
    OpenFolder(PathBuf),
    RescanMods,
    /// END GAME: the question first.
    EndGame,
    ShowModReport(String),
    ValidateMod(String),
    RescanSkins,
    SelectSkin(String),
    SelectEnemySkin(String),
    BrowseSkin,
    ImportSkin(PathBuf),
    ExportSkin(String),
    /// Goes where something found leads ([`LauncherApp::go_to`]), searching there for these words.
    GoTo(crate::pages::Place, String),
    /// Opens the editor on a new skin.
    NewSkin,
    /// A livery drawn by lot: another, kept, or taken to the editor.
    SurpriseSkin(crate::skins::Surprising),
    /// Opens the editor on a copy of a built-in skin, to save as one's own.
    CustomizeSkin(String),
    /// Opens the editor on one of one's own skins.
    EditSkin(String),
    /// Saves the editor's skin (in place, or as new when never saved).
    SaveSkin,
    /// Saves the editor's skin as a new one under this name.
    SaveSkinAs(String),
    /// A picture of one's own for a texture slot of the editor's skin (for one unit, or all).
    AssignSkinImage { scope: Option<String>, texture: String },
    BrowseExtraModsDir,
    ClearExtraModsDir,
    RetrySave,
    /// Installs a catalogue mod from a file the player picks.
    InstallModFromFile(&'static str),
    /// Starts the game with these arguments too (a saved game to continue, a replay to watch).
    PlayWith(Vec<OsString>),
    /// Starts the game drawing with this graphics API, for that start alone (after a crash).
    PlayOn(crate::launch::GraphicsApi),
    /// The Maps page on this map (by its name), chosen: the banner's, of the last battle.
    ShowMap(String),
    /// The Maps page on this map (by its name), QUICK BATTLE's options open: the map of the day.
    QuickBattle(String),
    /// Asks whether to remove an installed mod (by id).
    Uninstall(String),
    /// Installs a mod from an archive or a folder the player brought.
    InstallPackage(PathBuf),
    /// Adds a mod found in the original game's folder (by id) as a mod of its own.
    AddGameFolderMod(String),
    /// Picks a mod archive to install.
    BrowsePackage,
    /// Turns a mod on (asking first when it is a second total conversion).
    EnableMod(String),
    DisableMod(String),
    /// Hides a mod from the Mods library, or puts it back (it stays as it is, on or off).
    HideMod(String, bool),
    /// Puts every hidden mod back in the library.
    UnhideAllMods,
    /// The Mods library at this mod, its details open (a notice's SHOW).
    ShowMod(String),
    /// The Mods library's mods that are on, the first with errors chosen (a notice's SHOW).
    ShowModsWithErrors,
    /// The Play page's word on the last game, which went wrong, and its ways back in (a notice's
    /// SHOW).
    ShowOutcome,
    /// Turns a mod on and starts the game: a catalogue mod with the other conversions off, one of the
    /// player's own as TURN ON does (asking first where it would).
    PlayMod(String),
    /// Turns a mod on (as TURN ON does, asking first where it would), and opens the game's
    /// skirmish page with its computer player (the mod's id, the player's) in the seats against
    /// the player: PLAY AGAINST IT.
    PlayAgainst(String, String),
    /// Downloads and installs a catalogue mod's tested release.
    GetMod(&'static str),
    /// Gets every tested release newer than the one installed.
    UpdateAll,
    /// Asks ModDB again whether it answers (the library's TRY AGAIN).
    RetryModDb,
    /// Puts back the version of a mod (by id) its last update replaced.
    RollBack(String),
    /// Makes the load order the mod set of this name's.
    UseModSet(String),
    /// Makes it that, and starts the game.
    PlayModSet(String),
    /// Saves the order on over the mod set of this name; makes one saved over what it was again.
    SaveOverModSet(String),
    PutBackModSet(ta_config::ModSet),
    /// Forgets the mod set of this name.
    ForgetModSet(String),
    /// Makes the load order this one again (UNDO: a mod set's, a battle's mods').
    UseModOrder(Vec<String>),
    /// Turns off the mods on that are found nowhere, and those that need them, in one go.
    TurnOffGone(Vec<String>),
    /// Looks through the mods folders again (RESCAN checks every mod again too).
    LookForMods,
    /// Puts mod sets forgotten back where they were (`ta_config::Mods::remove_set`).
    RestoreModSets(Vec<(usize, ta_config::ModSet)>),
    /// Opens SAVE AS SET…'s dialog on this load order.
    SaveModSetAs(Vec<String>),
    CancelInstall(String),
    /// Forgets a failed install.
    DismissInstall(String),
    /// Puts text on the clipboard (a crash's details, for a report).
    Copy(String),
    /// Runs the game's benchmark (its report comes to the Benchmark page).
    Benchmark,
    /// Its quick run: what the scores are made of.
    QuickBenchmark,
    /// The settings the run of this report file recommends, put into the player's (those before
    /// kept for UNDO); not a run of another graphics card or version.
    ApplyRecommendation(PathBuf),
    /// UNDO: the settings as they were before APPLY, while nothing changed since.
    UndoRecommendation,
    /// RESET ALL SETTINGS' UNDO: every setting as it was before it, for the commander (by id) whose
    /// settings they are.
    UndoReset(Option<String>, Box<ta_config::Config>),
    /// STOP: the benchmark under way ended, its game closed.
    StopBenchmark,
}

/// The Mods page's views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum ModsTab {
    /// The library: the catalogue's mods and those installed.
    #[default]
    #[value(alias = "get")]
    Library,
    /// The load order of the mods that are on.
    #[value(alias = "installed")]
    LoadOrder,
}

/// A short message shown in the corner of the page.
struct Notice {
    text: String,
    color: Color32,
    /// When it was first shown (egui's clock).
    since: Option<f64>,
    /// A button on it (its label, marked for translation) and what it does: the notice goes as
    /// it is pressed.
    action: Option<(&'static str, Action)>,
    /// Said of the game running: it goes as that ends, read or not.
    with_game: bool,
    /// Stays until it is dismissed or its button is pressed, as an error does.
    held: bool,
}

impl Notice {
    /// `text` (translated here), for a few seconds; an error, until it is dismissed.
    fn new(text: impl Into<String>, color: Color32) -> Notice {
        let text = ta_ui::i18n::t(&text.into()).to_string();
        Notice { text, color, since: None, action: None, with_game: false, held: false }
    }

    /// Whether it stays until it is dismissed or its button is pressed.
    fn stays(&self) -> bool {
        self.color == RED || self.held
    }
}

pub struct LauncherApp {
    pub(crate) page: Page,
    /// The settings being edited; saved by [`ConfigStore`] shortly after each change.
    pub(crate) config: Config,
    pub(crate) store: ConfigStore,
    profiles: profiles::Profiles,
    pub(crate) detection: Detection,
    pub(crate) mods: ModList,
    /// Mods made for other engines in the original game's folder, as their own installers had
    /// players put them there (`ta_vfs::mods::game_folder_mods`): never part of the original game,
    /// offered on the Mods page to be added as mods.
    pub(crate) game_folder_mods: Vec<ta_vfs::mods::GameFolderMod>,
    pub(crate) mod_validation: crate::validation::ModValidation,
    pub(crate) maps: crate::maps::Library,
    /// Supreme Commander: Forged Alliance's maps, imported.
    pub(crate) supcom: crate::supcom::Import,
    /// Whether the Supreme Commander menus' and music's mods were on: MENU THEME and SOUNDTRACK
    /// follow them as they are turned on or off.
    pub(crate) followed_mods: crate::supcom::Followed,
    /// Banners being made for the Supreme Commander imports' mods installed without one.
    pub(crate) supcom_banners: crate::supcom_banners::Banners,
    /// The soundtracks the mods on bring, by name (SOUNDTRACK offers them).
    pub(crate) soundtracks: crate::soundtracks::Names,
    /// The factions the factions' mod holds, as its page names them: its folder, its side
    /// add-on's time, and the sides (read again when that changes).
    pub(crate) held_factions: Option<(PathBuf, Option<std::time::SystemTime>, Vec<String>)>,
    pub(crate) skins: crate::skins::Library,
    pub(crate) game: GameState,
    /// Why the start that `game` tells of was refused, where the launcher refused it: what is put
    /// right since is no longer told.
    refused: Option<Refusal>,
    /// The last folder picked with "Browse…" that is not a valid install, and what it lacks.
    pub(crate) browse_error: Option<(PathBuf, Vec<String>)>,
    /// Actions requested during this frame.
    pub(crate) actions: Vec<Action>,
    /// Settings page: "Reset all" awaiting confirmation.
    pub(crate) confirm_reset: bool,
    /// Settings page: the settings screen (shared with the game's options).
    pub(crate) settings_view: ta_ui::settings::SettingsView,
    pub(crate) pretend_missing: bool,
    /// The experimental features shown this run whatever the settings say (`--experimental`, or
    /// `--show` at an experimental dialog): [`LauncherApp::experimental`]. (None is being tried
    /// out at the moment: `crate::experimental`.)
    #[allow(dead_code)]
    pub(crate) experimental_forced: bool,
    notice: Option<Notice>,
    /// Notices waiting their turn (a few at most).
    notices: std::collections::VecDeque<Notice>,
    /// `--show achievement-toast:<ids>`: a capture of the notices of achievements earned.
    toasts_in_capture: bool,
    pub(crate) capture: Option<Capture>,
    /// `--scroll`: page offset applied while capturing a screenshot.
    pub(crate) capture_scroll: Option<f32>,
    /// `--show mod-report:<id>:<tab>`: the report's tab to open (`overview`, `findings`, `review`).
    pub(crate) report_start: Option<String>,
    /// The interface scale the window was last fitted to the screen at (see
    /// [`LauncherApp::fit_to_screen`]; never, for a size given on the command line), and its size as
    /// the player left it with the size it was given then, both without the scale.
    fitted: Option<f32>,
    fit: bool,
    sizes: Option<(egui::Vec2, egui::Vec2)>,
    /// The update check (see [`crate::update`]), and when it was last asked for: while the
    /// launcher stays open it is asked again now and then ([`UpdateState::asks_again_in`]).
    pub(crate) update: UpdateState,
    update_asked: Instant,
    /// The source asked again with a new version on offer, which stands meanwhile: now and then,
    /// and before another try at an update that failed ([`LauncherApp::take_update_again`]).
    pub(crate) update_again: Option<UpdateState>,
    /// The map the Maps page is to choose once it has read its maps (the banner's, clicked:
    /// [`LauncherApp::show_map`]).
    map_wanted: Option<String>,
    /// The new version on its way, whether its setup runs once it is ready (asked for), why it
    /// did not start, and its card put away until the next start.
    pub(crate) download: Option<crate::update::Download>,
    pub(crate) update_go: bool,
    pub(crate) update_error: Option<String>,
    pub(crate) update_hidden: bool,
    /// `--show update`: the launcher drawn as Setup's (UPDATE NOW), for captures.
    pub(crate) pretend_installed: bool,
    /// `--autoupdate`: the update started as soon as one is found.
    autoupdate: bool,
    /// Where interface languages are found, and those found: (code, name).
    pub(crate) language_dirs: Vec<PathBuf>,
    pub(crate) languages: Vec<(String, String)>,
    /// Mods page: the tab shown, the mod installs, ModDB's pictures and feeds, and the mod that
    /// came in last with when its card was first seen since (celebrated there for a moment).
    pub(crate) mods_tab: ModsTab,
    pub(crate) mod_library: crate::mod_library::Library,
    /// A mod to turn on while mods it should not be on with are on (another total conversion, a
    /// mod it cannot be on with), awaiting the player's word.
    pub(crate) turn_on_prompt: Option<modlist::TurnOnQuestion>,
    /// A battle of Your battles made with other mods, asked about before it opens.
    pub(crate) battle_prompt: Option<crate::battles::BattlePrompt>,
    /// SAVE AS SET…'s dialog, while it is open.
    pub(crate) mod_set_dialog: Option<crate::mod_library::SetDialog>,
    /// The mod folders' dialog is open; REMOVE EXTRA FOLDER's question is up.
    pub(crate) show_mod_folders: bool,
    pub(crate) confirm_clear_extra: bool,
    pub(crate) show_shortcuts: bool,
    /// `--show progress`: every kind of progress rail on show, for captures.
    pub(crate) show_progress: bool,
    pub(crate) focus_update: bool,
    reset_activity_scroll: bool,
    pub(crate) installer: crate::getmods::Installer,
    pub(crate) media: crate::getmods::Media,
    /// The mods' own pictures and gameplay previews (`mod_media`), read as the Mods page shows
    /// them (painted from within the library's grid, which holds the app as it draws).
    pub(crate) mod_media: std::cell::RefCell<crate::mod_media::ModMedia>,
    /// Who stands for the mods with no picture of their own, and the hangar they stand in (painted
    /// from within the grid too).
    pub(crate) mod_faces: std::cell::RefCell<crate::mod_faces::Faces>,
    pub(crate) hangar: crate::pages::Hangar,
    /// What is under way, on the tray over the footer.
    pub(crate) tray: crate::pages::Tray,
    /// A mod's screenshots on the whole window (a dialog over the Mods library).
    pub(crate) mod_lightbox: Option<crate::mod_media::Lightbox>,
    /// The mod whose gameplay preview, in its details, the player started (true: with motion
    /// reduced, where it waits to be asked) or stopped (false), until another mod is chosen or the
    /// library is left.
    pub(crate) preview_choice: Option<(String, bool)>,
    pub(crate) celebrate: Option<(String, Option<f64>)>,
    /// A mod the player asked to remove, awaiting confirmation (by id).
    pub(crate) confirm_uninstall: Option<String>,
    /// A mod the player asked to roll back to the version its last update replaced, awaiting
    /// confirmation (by id).
    pub(crate) confirm_roll_back: Option<String>,
    /// A check finished lately found errors in a mod that is on: told once the checks are done.
    errors_to_tell: bool,
    /// Packages the player brought, each of the id of a mod installed already: asked about one at
    /// a time, the first first, before it takes that mod's place (one dropped by its name over the
    /// player's own, or over a catalogue mod's tested release). Several dropped at once each wait
    /// their turn: none is left uninstalled unasked.
    pub(crate) confirm_replace: std::collections::VecDeque<crate::getmods::Question>,
    /// The load order as it was before a PLAY that changes it for its game (a battle's mods,
    /// USE ITS MODS): put back if the game does not start, the change being that game's.
    pub(crate) order_before_play: Option<Vec<String>>,
    /// The player's own load order while a battle's stands in its place for the game running (USE
    /// ITS MODS, or the same in the game, which starts itself again with them): offered back as
    /// that game ends.
    order_before_battle: Option<Vec<String>>,
    /// The window was closed with work at risk: the question is up; and the answer was to
    /// close anyway.
    confirm_close: bool,
    close_confirmed: bool,
    /// CLOSE ANYWAY during a Supreme Commander import: the launcher closes once it has stopped.
    close_after_import: bool,
    /// END GAME's question is up; and the game was ended so (not a crash to report).
    confirm_end_game: bool,
    ending_game: bool,
    /// A game this launcher did not start (one running when it was opened), or its own that
    /// started itself again with a battle's mods, followed by its lock: [`LauncherApp::game_running`].
    elsewhere: Elsewhere,
    elsewhere_checked: Option<Instant>,
    /// `--show close`: as if a mod were downloading.
    pretend_at_risk: bool,
    /// Catalogue mods asked for while installed (updates: they keep their on or off).
    updates_requested: std::collections::BTreeSet<String>,
    /// The player's newest saved game, replay and picture (the Play page).
    pub(crate) battles: Battles,
    /// The benchmark's reports, and the run under way (the Benchmark page).
    pub(crate) benchmarks: crate::benchmarks::Benchmarks,
    /// What is new in this version, shown once after an update (until dismissed).
    pub(crate) news: Option<crate::news::Release>,
    /// The changelog's notes for a version, in a dialog: (version, its section).
    pub(crate) whats_new: Option<(String, String)>,
    /// One launcher at a time: this one's claim (`None` in captures and tests).
    instance: Option<crate::instance::Instance>,
    /// The window's inside and whether it is maximised, as last seen (kept when it closes);
    /// `None` when the window's size is not the player's to keep (captures, `--window-size`).
    window: Option<([f32; 2], bool)>,
    /// The launcher went down to the taskbar as the game started (it comes back when it ends).
    minimised_for_game: bool,
    /// What the window does once the frame is drawn, the game having started (minimise, close).
    after_launch: Option<ta_config::OnPlay>,
    /// Text to put on the clipboard with the frame.
    copy: Option<String>,
    /// `--show drop`: files held over the window, for a capture.
    show_drop: bool,
    /// Files dropped on the window being looked at, to go where what they hold belongs.
    pub(crate) drops: Vec<events::Look>,
    /// No network (tests): the mods page shows what is cached.
    pub(crate) offline: bool,
    /// The first start set the game up for this computer: what it found (the Play page says
    /// so until dismissed).
    pub(crate) first_run: Option<FirstRun>,
    /// TA's interface sounds and the launcher's music, once the install's archives are open;
    /// the header's music control.
    pub(crate) sounds: crate::sounds::Sounds,
    music_control: crate::music_control::MusicControl,
    /// The page shown last, when the one shown now came in, and from where (1: it rises from
    /// below, -1: it settles from above).
    shown_page: Page,
    pub(crate) page_since: f64,
    page_from: f32,
    /// The Play banner's map (when the player has no photo of their own), and the map of the day as
    /// the page offers a battle on it.
    pub(crate) hero: crate::hero::Hero,
    pub(crate) day: crate::hero::Day,
    /// The picture of the map a battle under the Play button is on.
    pub(crate) way: crate::hero::Worlds,
    /// The battlefields of the battles last fought, in relief.
    pub(crate) stills: crate::stills::Stills,
    /// Maps in relief, on the graphics card, and how the Play page's banner stands on one.
    pub(crate) reliefs: crate::relief::Reliefs,
    pub(crate) land: crate::pages::Land,
    /// How the Maps page's chosen map stands on its table.
    pub(crate) map_table: crate::pages::MapTable,
    /// The pictures of the ways into the game.
    pub(crate) posters: crate::pages::Posters,
    /// The box for everything (Ctrl+K).
    pub(crate) finder: crate::pages::Finder,
    /// The page with no game found, and the moment it is.
    pub(crate) start: crate::pages::Start,
    /// Medals and insignia as pieces of metal, on the pages that show one large.
    pub(crate) foundry: crate::foundry::Foundry,
    /// The commander's plate on the Profile page.
    pub(crate) plate: crate::pages::Plate,
    /// The case of medals (the Profile page's achievements).
    pub(crate) case: crate::pages::Case,
    /// Which battles its match history lists.
    pub(crate) annals: crate::pages::Annals,
    /// The Benchmark page's plate and tabs.
    pub(crate) bench: crate::pages::Bench,
    /// The About page's, likewise.
    pub(crate) about: crate::pages::About,
    /// How the battle just fought came out, and which saved games' battles are over.
    pub(crate) debriefs: crate::pages::Debriefs,
    /// When a game followed by its lock was first seen, once it has ended.
    followed_since: Option<SystemTime>,
    /// The idle animations' clock (seconds): it runs only while they may move, so they hold
    /// where they were rather than jumping back to a resting pose; and egui's time it last
    /// moved at, and when the mouse or the keys were last touched.
    pub(crate) ambient: f64,
    ambient_frame: f64,
    last_input: f64,
    /// The Play button was pressed: the deployment's moment on screen, from then.
    pub(crate) launching: Option<f64>,
    /// When that ends, once it is known: the game's window has come in front of this one.
    launch_ends: Option<f64>,
    /// `--film`: the launcher filmed from a script (see [`crate::film`]).
    pub(crate) film: Option<crate::film::Film>,
    /// When the last frame began, while the window's frames are paced here ([`MAX_FPS`]).
    paced: Option<Instant>,
    /// The Menu key was down as the last frame began (it opens a library's context menu).
    menu_key: bool,
    /// Its button on the taskbar (`crate::taskbar`), and whether the window has the focus: asked of
    /// the window itself, minimised or not (egui's own word is that of the last frame drawn).
    taskbar: crate::taskbar::Taskbar,
    pub(crate) in_front: bool,
    /// The menu of that button (`crate::jump_list`), and the battle to go on with that the launcher
    /// was started for from there (or called: `crate::instance`).
    jump_list: crate::jump_list::JumpList,
    pub(crate) go: Option<crate::jump_list::Go>,
    /// The gamepads, read while the settings have them on (not in captures, films or tests).
    pad: Option<crate::pad::Pad>,
    /// Steam's on-screen keyboard, brought up for the text fields in gamescope (SteamOS's Game
    /// Mode; never in tests).
    pub(crate) steam_keyboard: Option<crate::pad::SteamKeyboard>,
    /// Pages the pad's bumpers turned, for the next shortcuts (back is negative).
    pad_pages: i32,
    /// The copy of an unreadable settings file the player was told of (see `tell_recovery`).
    backup_told: Option<PathBuf>,
}

/// The most frames a second the launcher draws. Its window does not wait for the screen
/// (vsync): NVIDIA's OpenGL spends that wait spinning the processor, up to sixteen
/// milliseconds a frame against the two the frame itself takes. Frames asked for sooner
/// (an animation's, the pointer's) wait here instead, asleep.
pub const MAX_FPS: f64 = 120.0;

/// A game running that is not this launcher's own child (see [`LauncherApp::game_running`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Elsewhere {
    None,
    /// One holds the lock, seen first then (a crash report written since is its own).
    Running(SystemTime),
    /// This launcher's game started itself again, then (the new one has not the lock yet).
    Restarting(Instant, SystemTime),
    /// `--show running`: as if one held it, for captures.
    Shown,
}

/// What the launcher refused to start the game for ([`LauncherApp::play_on`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// The profile cannot be read.
    Profile,
    /// The service record cannot be read.
    Career,
    /// The settings cannot be saved.
    Settings,
    /// The mods that are on cannot be loaded together.
    LoadOrder,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Self {
        if !theme::install(&cc.egui_ctx) {
            log::info!("Bahnschrift not found: the interface is in Sofia Sans");
        }
        let legacy_path = args.config.clone().unwrap_or_else(|| ta_config::config_dir().join("config.toml"));
        let legacy_path = std::path::absolute(&legacy_path).unwrap_or(legacy_path);
        let device_root = legacy_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        let profiles = profiles::Profiles::open(device_root.clone(), !cfg!(test) && args.screenshot.is_none() && args.film.is_none());
        let config_path = profiles.store.as_ref().zip(profiles.active.as_ref())
            .and_then(|(s, p)| s.config_path(&p.id).ok()).unwrap_or(legacy_path);
        let (store, mut config) = ConfigStore::open_in(config_path, device_root);
        log::info!("settings file: {}", store.path.display());
        // Recover preferences without replacing the player's established identity.
        if store.load_error.is_some() && let Some(profile) = &profiles.active {
            config.gameplay.player_name = profile.name.clone();
        }
        // The first start: set up for this computer (its graphics level, the screen's own
        // size, full screen; on a handheld the interface's scale and this window maximised:
        // `Config::set_up_for`). After that the settings are the player's. (`TA_FIRST_RUN`
        // shows it in a capture; a film's settings are never set up: they stay as it has them.)
        // A level put back to Auto waits for the game, as it says.
        let first_run = (config.first_start() && ((args.screenshot.is_none() && args.film.is_none()) || std::env::var_os("TA_FIRST_RUN").is_some())).then(|| {
            let hw = ta_config::hardware::Hardware::detect();
            config.set_up_for(&hw);
            log::info!("first start on {}: {} graphics", hw.summary(), config.graphics.preset.label());
            FirstRun { computer: hw, level: config.graphics.preset, size: (config.graphics.width, config.graphics.height), language: None }
        });
        let detection = detect::detect(config.game_dir.as_deref(), args.pretend_missing);
        match &detection.result {
            Ok(install) => log::info!("original game found at {} ({})", install.root.display(), install.source),
            Err(e) => log::warn!("{e}"),
        }
        let language_dirs = ta_ui::i18n::language_dirs(&store.dir());
        // (A test has the source tree's in every build: by itself only a debug one looks there.)
        #[cfg(test)]
        let language_dirs = [language_dirs, vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang")]].concat();
        let language = std::env::var("TA_LANG").unwrap_or_else(|_| config.gameplay.language.clone());
        if let Err(e) = ta_ui::i18n::set_language(&language, &language_dirs) {
            log::warn!("{e}");
        }
        let languages = ta_ui::i18n::languages(&language_dirs);
        // The first start: the menus in the computer's own language, when there is a
        // translation of it.
        let mut first_run = first_run;
        if let Some(first) = first_run.as_mut()
            && config.gameplay.language.is_empty()
            && std::env::var_os("TA_LANG").is_none()
            && let Some(code) = ta_config::hardware::system_language().and_then(|l| ta_ui::i18n::closest(&l, &languages))
        {
            log::info!("first start: the menus in {code}, as the computer's");
            config.gameplay.language = code.clone();
            if let Err(e) = ta_ui::i18n::set_language(&code, &language_dirs) {
                log::warn!("{e}");
            }
            first.language = languages.iter().find(|(c, _)| *c == code).map(|(_, name)| name.clone());
        }
        // (An update cut off between its two steps is put right before the mods are looked at: the
        // mod is there again, not "on, but not installed" until some page looks a second time.
        // With nothing to put right it is a look at what the folders hold. A capture or a film
        // leaves them as they are.)
        let capture = args.screenshot.is_some() || args.film.is_some();
        if !capture { recover_mods(&store.dir().join("mods"), config.mods.extra_dir.as_deref()); }
        // (Scanned in the menus' language: a mod's problems are told in it.)
        let mut mods = ModList::scan_for(mod_folders(&config, &store), &config.mods);
        // The mods that come with TA Reborn, on once for these settings (turned off since, they
        // stay off: `ta_config::Mods::adopt`; saved as any change of the settings is). Not in a
        // capture or a film: they show the settings as they are.
        let bundled = mods.bundled_ids();
        if !capture && config.mods.adopt(&bundled) {
            log::info!("the mods that come with TA Reborn turned on: {bundled:?}");
            mods.refresh(&config.mods.enabled);
        }
        let game_folder_mods = detection.install().map(|i| ta_vfs::mods::game_folder_mods(&i.root)).unwrap_or_default();
        let mut mod_validation = crate::validation::ModValidation::new(store.dir().join("cache/mod-validation"));
        mod_validation.sync(detection.install().map(|i| i.root.clone()), mods.mods.iter().map(|m| m.info.clone()).collect(), false);
        // (Captures and tests stay off the network; a local file source is fine.)
        let offline = capture || args.offline || std::env::var_os("TA_LAUNCHER_OFFLINE").is_some();
        // (A capture asks no one: it shows what the launcher would without a source.)
        let update = update_check(&config, capture || offline, false);
        let mut installer = crate::getmods::Installer::new(store.dir().join("mods"), store.dir().join("cache").join("moddb"));
        installer.set_installed(mods.mods.iter().map(|m| m.info.manifest.id.clone()));
        // Working folders an earlier run left behind (closed mid-download, an update's setup
        // long since run) go, on a thread of their own.
        if !capture {
            let cache = store.dir().join("cache");
            let mods_dir = store.dir().join("mods");
            let sweep = std::thread::Builder::new().name("sweep".into())
                .spawn(move || sweep_working_folders(&cache, &mods_dir, Duration::from_secs(600)));
            if let Err(e) = sweep { log::warn!("could not sweep old working folders: {e}"); }
        }
        if !offline && let Some(entry) = args.get_mod.as_deref().and_then(crate::catalogue::get) {
            installer.install(entry, None);
        }
        // What is new, once after an update: not on the first start (everything is new), but
        // for a player who had an earlier version (whose settings named none).
        let here = env!("CARGO_PKG_VERSION");
        let seen = config.launcher.seen_version.clone();
        let news = if seen.is_empty() && first_run.is_some() {
            config.launcher.seen_version = here.to_string();
            None
        } else if seen.is_empty() || crate::update::newer(here, &seen) {
            let release = launch::app_dir().and_then(|dir| crate::news::changelog(&dir)).and_then(|path| std::fs::read_to_string(path).ok()).and_then(|text| crate::news::newest(&text));
            match release {
                Some(release) if release.version == here => Some(release),
                // (No notes for this version: nothing to show.)
                _ => {
                    config.launcher.seen_version = here.to_string();
                    None
                }
            }
        } else {
            None
        };
        // (Where Supreme Commander: Forged Alliance is, as the player chose it before, and whether
        // the Mods page offered its import's wizard.)
        let supcom_choice = crate::supcom::load_choice(&store.dir());
        let supcom_offered = crate::supcom::load_offered(&store.dir());
        let supcom_pending = crate::supcom::load_pending(&store.dir());
        let supcom_pending_maps = crate::supcom::load_pending_maps(&store.dir());
        let unattended = args.screenshot.is_some() || args.film.is_some();
        let window = (!unattended && args.window_size.is_none()).then(|| (config.launcher.window.unwrap_or([1120.0, 720.0]), config.launcher.maximized));
        // A handheld's first start maximises this window too (it opened before the settings
        // were set up; from then on it opens as it was left).
        if first_run.is_some() && window.is_some_and(|(_, maximized)| maximized) {
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        // (The Supreme Commander menus' and music's mods as the settings have them: only a change
        // from here on moves MENU THEME and SOUNDTRACK.)
        let followed_mods = crate::supcom::Followed::of(&config);
        let game = unseen_crash(&store.dir());
        let reliefs = crate::relief::Reliefs::new(&store.dir());
        // (The first start with the game there opens as the page with no game found goes on once it is.)
        let mut start = crate::pages::Start::default();
        if first_run.is_some() && detection.install().is_some() && args.page == Page::Play && args.screenshot.is_none() && !cfg!(test) {
            start.game_found(config.gameplay.reduced_motion);
        }
        let mod_faces = crate::mod_faces::Faces::new(&store.dir()).into();
        LauncherApp {
            skins: crate::skins::Library::new(store.dir().join("skins"), [config.graphics.unit_skin.clone(), config.graphics.enemy_skin().to_string()]),
            confirm_uninstall: None,
            confirm_roll_back: None,
            errors_to_tell: false,
            confirm_replace: std::collections::VecDeque::new(),
            elsewhere: Elsewhere::None,
            elsewhere_checked: None,
            order_before_play: None,
            order_before_battle: None,
            confirm_close: false,
            close_confirmed: false,
            close_after_import: false,
            confirm_end_game: false,
            ending_game: false,
            pretend_at_risk: false,
            updates_requested: std::collections::BTreeSet::new(),
            battles: Battles::scan(&profiles.data_dir(store.dir()), ta_config::pictures_dir()),
            benchmarks: crate::benchmarks::Benchmarks::scan(&store.dir()),
            news,
            whats_new: None,
            instance: None,
            window,
            minimised_for_game: false,
            after_launch: None,
            copy: None,
            show_drop: false,
            drops: Vec::new(),
            page: args.page,
            mods_tab: args.mods_tab,
            mod_library: Default::default(),
            turn_on_prompt: None,
            battle_prompt: None,
            show_mod_folders: false,
            confirm_clear_extra: false,
            mod_set_dialog: None,
            show_shortcuts: false,
            show_progress: false,
            focus_update: false,
            reset_activity_scroll: false,
            installer,
            media: crate::getmods::Media::new(),
            mod_media: Default::default(),
            mod_faces,
            hangar: Default::default(),
            tray: Default::default(),
            mod_lightbox: None,
            preview_choice: None,
            celebrate: None,
            offline,
            first_run,
            sounds: crate::sounds::Sounds::start(detection.install().map(|i| i.root.clone()).filter(|_| args.screenshot.is_none()), args.film.is_some()),
            music_control: Default::default(),
            shown_page: args.page,
            page_since: 0.0,
            page_from: 1.0,
            hero: Default::default(),
            day: Default::default(),
            way: Default::default(),
            stills: Default::default(),
            reliefs,
            land: Default::default(),
            map_table: Default::default(),
            posters: Default::default(),
            finder: Default::default(),
            start,
            foundry: Default::default(),
            plate: Default::default(),
            case: Default::default(),
            annals: Default::default(),
            bench: Default::default(),
            about: Default::default(),
            debriefs: Default::default(),
            followed_since: None,
            ambient: 0.0,
            ambient_frame: 0.0,
            last_input: 0.0,
            launching: None,
            launch_ends: None,
            film: None,
            paced: None,
            menu_key: false,
            taskbar: crate::taskbar::Taskbar::default(),
            in_front: true,
            jump_list: crate::jump_list::JumpList::default(),
            go: args.go,
            pad: None,
            steam_keyboard: (ta_config::hardware::gamescope() && !cfg!(test)).then(Default::default),
            pad_pages: 0,
            backup_told: None,
            config,
            store,
            profiles,
            detection,
            game_folder_mods,
            mods,
            mod_validation,
            maps: Default::default(),
            supcom: crate::supcom::Import::new(supcom_choice, supcom_offered, supcom_pending, supcom_pending_maps),
            followed_mods,
            supcom_banners: Default::default(),
            soundtracks: Default::default(),
            held_factions: None,
            game,
            refused: None,
            browse_error: None,
            actions: match (args.autoplay, args.autobenchmark) {
                (true, _) => vec![Action::Play],
                (_, true) => vec![Action::Benchmark],
                _ => Vec::new(),
            },
            confirm_reset: false,
            settings_view: {
                let mut view = ta_ui::settings::SettingsView::default();
                if let Some(c) = args.settings_category.as_deref().and_then(|name| ta_ui::settings::Category::ALL.into_iter().find(|c| c.label().eq_ignore_ascii_case(name))) {
                    view.open(c);
                }
                view
            },
            pretend_missing: args.pretend_missing,
            experimental_forced: args.experimental,
            notice: None,
            notices: std::collections::VecDeque::new(),
            toasts_in_capture: false,
            capture_scroll: args.scroll.filter(|_| args.screenshot.is_some()),
            report_start: None,
            // (A size given on the command line stays as it is.)
            fitted: None,
            fit: args.window_size.is_none() && args.film.is_none(),
            sizes: None,
            capture: args.screenshot.map(|path| Capture::new(path, args.screenshot_frames)),
            update,
            update_asked: Instant::now(),
            update_again: None,
            map_wanted: None,
            download: None,
            update_go: false,
            update_error: None,
            update_hidden: false,
            pretend_installed: false,
            autoupdate: args.autoupdate,
            language_dirs,
            languages,
        }
    }

    pub(crate) fn push(&mut self, action: Action) {
        self.actions.push(action);
    }

    /// The Mods page on the mod `id` (`--mod`: the game asks for one a battle needs), its details
    /// open where it is in the library.
    pub fn open_mod(&mut self, id: &str) {
        log::info!("showing the mod {id} (asked for)");
        self.show_wanted_mod(id);
    }

    /// The Mods page on a mod a battle needs (the game's GET IT IN THE LAUNCHER, the battles'
    /// SHOW IN MODS), its details open; whether the library has a card of it. A mod neither
    /// installed nor in the catalogue (a player's own, from elsewhere) has none: the library
    /// opened on the first card instead, another mod's, as if that were the one to get. The page
    /// now says so.
    pub(crate) fn show_wanted_mod(&mut self, id: &str) -> bool {
        self.page = Page::Mods;
        // (Installed since the library was last looked through: found.)
        self.discover_mods();
        if self.mods.get(id).is_none() && crate::catalogue::get(id).is_none() {
            self.mods_tab = ModsTab::Library;
            self.mod_library.details_open = false;
            self.notify(ta_ui::i18n::tf("{mod} is not installed, and not a mod the launcher can get: install it from a file you have (INSTALL FROM FILE…)", &[("mod", &id)]), AMBER);
            return false;
        }
        self.show_mod_details(id);
        true
    }

    /// The Mods library at the mod `id`, its card brought into view and its details open (in
    /// HIDDEN when it is hidden); a search or a filter that would leave it out cleared.
    pub(crate) fn show_mod_details(&mut self, id: &str) {
        self.mods_tab = ModsTab::Library;
        self.mod_library.show_hidden(self.config.mods.is_hidden(id));
        if crate::mod_library::Item::of(&self.mods, id).is_some() && !self.visible_mods().iter().any(|item| item.id == id) {
            self.mod_library.clear_filters();
        }
        self.mod_library.choose(id);
        self.mod_library.details_open = true;
    }

    /// `--show`: a dialog or a state put up for a capture.
    pub fn show(&mut self, what: &str) {
        match what.split_once(':').unwrap_or((what, "")) {
            // (The moment the game is found, so many seconds into it.)
            ("found", at) => {
                self.page = Page::Play;
                self.start.captured = Some(at.parse().unwrap_or(2.4));
            }
            // (The box for everything, with that typed in it.)
            ("find", text) => self.find_for(text),
            // (The page with no game found, that folder held over the window; and an installer at work.)
            ("held", folder) => {
                self.page = Page::Play;
                self.start.captured_over = Some(PathBuf::from(folder));
            }
            ("installing", _) => {
                self.page = Page::Play;
                self.start.captured_coming = true;
            }
            // (The library's COMPUTER PLAYERS on: only the mods that bring computer players.)
            ("computer-players", _) => {
                self.page = Page::Mods;
                self.mods_tab = ModsTab::Library;
                self.mod_library.computers = true;
            }
            ("mod-report", rest) => {
                let (id, tab) = rest.split_once(':').unwrap_or((rest, ""));
                self.mod_validation.selected = Some(id.to_string());
                if !tab.is_empty() { self.report_start = Some(tab.to_string()); }
                if let Some(capture) = &mut self.capture { capture.wait_for_validation(); }
            }
            ("shortcuts", _) => self.show_shortcuts = true,
            ("mod-folders", _) => self.show_mod_folders = true,
            // (REMOVE EXTRA FOLDER's question, over the folders.)
            ("clear-extra", _) => {
                self.show_mod_folders = true;
                self.confirm_clear_extra = self.config.mods.extra_dir.is_some();
            }
            ("mod-details", id) => self.show_mod_details(id),
            // A mod's screenshots on the whole window (`mod-screenshot:<id>[:<n>]`, from 1).
            ("mod-screenshot", rest) => {
                let (id, n) = rest.split_once(':').unwrap_or((rest, "1"));
                self.show_mod_details(id);
                self.mod_lightbox = Some(crate::mod_media::Lightbox::new(id, n.parse::<usize>().unwrap_or(1).saturating_sub(1), None));
            }
            // The mods the player hid, listed (`hidden:<id>,<id>` hides those first).
            ("hidden", ids) => {
                for id in ids.split(',').filter(|id| !id.trim().is_empty()) {
                    self.config.mods.set_hidden(id.trim(), true);
                }
                self.mod_library.show_hidden(true);
            }
            ("mods-list", _) => self.mod_library.view = crate::mod_library::View::List,
            // (SAVE AS SET…'s dialog on the load order on.)
            ("mod-set", _) => self.push(Action::SaveModSetAs(self.config.mods.enabled.clone())),
            ("conversion", id) => {
                let conflicts = self.mods.turn_on(id, &self.config.mods.enabled).conflicts;
                self.turn_on_prompt = Some(modlist::TurnOnQuestion { id: id.to_string(), conversions: modlist::other_conversions(&self.config.mods.enabled, id), conflicts });
            }
            // (The newest saved game or replay asked about, as CONTINUE or WATCH would.)
            ("battle-mods", which) => {
                let (record, flag) = if which == "replay" { (self.battles.replay.clone(), "--replay") } else { (self.battles.save.clone(), "--load") };
                if let Some(record) = record { self.open_battle(record, flag); }
            }
            ("maps-list", _) => self.maps.view = crate::maps::View::List,
            // (The dialog that imports Supreme Commander's maps, the game looked for.)
            ("supcom", maps) => {
                self.open_supcom(crate::supcom::Tab::Maps);
                if !maps.is_empty() {
                    self.supcom.auto_start = Some(maps.split(',').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect());
                    if let Some(capture) = &mut self.capture { capture.wait_for_validation(); }
                }
            }
            // (The same dialog at the game's factions; those named imported once listed: `all`.)
            ("supcom-factions", sides) => {
                self.open_supcom(crate::supcom::Tab::Factions);
                if !sides.is_empty() {
                    self.supcom.factions.auto_start = Some(sides.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
                    if let Some(capture) = &mut self.capture { capture.wait_for_validation(); }
                }
            }
            // (The same dialog at the game's look for the menus; imported once listed with `:all`.)
            ("supcom-menus", all) => {
                self.open_supcom(crate::supcom::Tab::Menus);
                if all.eq_ignore_ascii_case("all") {
                    self.supcom.menus.auto_start = true;
                    if let Some(capture) = &mut self.capture { capture.wait_for_validation(); }
                }
            }
            // (The same dialog at the game's music; imported once listed with `:all`.)
            ("supcom-music", all) => {
                self.open_supcom(crate::supcom::Tab::Music);
                if all.eq_ignore_ascii_case("all") {
                    self.supcom.music.auto_start = true;
                    if let Some(capture) = &mut self.capture { capture.wait_for_validation(); }
                }
            }
            // (The dialog's wizard, whatever is imported: at its first step, gone on by itself to
            // what to make (`:choose`), or its import of every part begun (`:import`, the picture
            // taken during it with TA_SUPCOM_SHOT_IMPORTING=1; `:done`, once made), the maps'
            // part making only the maps named after (`supcom-wizard:done:SCMP_009,SCMP_003`).
            // `supcom-rest`: the wizard for the parts not imported yet; `supcom-update`: UPDATE
            // ALL, its maps' part likewise (`supcom-update:SCMP_009`).)
            ("supcom-wizard" | "supcom-rest" | "supcom-update", rest) => {
                let (kind, (step, maps)) = match what.split_once(':').map_or(what, |(name, _)| name) {
                    "supcom-update" => (crate::supcom_wizard::Kind::Update, ("", rest)),
                    "supcom-rest" => (crate::supcom_wizard::Kind::Rest, rest.split_once(':').unwrap_or((rest, ""))),
                    _ => (crate::supcom_wizard::Kind::First, rest.split_once(':').unwrap_or((rest, ""))),
                };
                if self.show_supcom_wizard(kind, step, maps)
                    && let Some(capture) = &mut self.capture
                {
                    capture.wait_for_import();
                }
            }
            // (A map's details, in the library's place where the window is small: the map named, once it is there.)
            ("maps-details", name) => {
                if !name.is_empty() { self.maps.want(name); }
                self.maps.details_open = true;
            }
            // (A map chosen by its name or its file's, once the maps are looked through; QUICK
            // BATTLE's ▾ open.)
            ("map", name) => self.maps.want(name),
            ("quick-battle", name) => {
                if !name.is_empty() { self.maps.want(name); }
                self.maps.open_quick_battle = true;
            }
            ("progress", _) => self.show_progress = true,
            ("search", query) => match self.page {
                Page::Mods => self.mod_library.query = query.to_string(),
                Page::Skins => self.skins.browser.query = query.to_string(),
                Page::Maps => self.maps.query = query.to_string(),
                Page::Settings => self.settings_view.set_search(query),
                _ => {}
            },
            ("profile", _) => self.profiles.edit(false),
            ("profile-edit", _) => self.profiles.edit(true),
            ("career", _) => self.profiles.show_career(),
            ("achievements", _) => self.profiles.show_achievements(),
            ("achievement", id) => self.profiles.show_achievement(id),
            ("achievement-toast", ids) => {
                let ids: Vec<String> = ids.split(',').map(str::to_string).collect();
                self.profiles.toasts.push(&ids, &[]);
                self.toasts_in_capture = true;
            }
            ("career-campaign", _) => self.profiles.show_campaign(),
            ("career-history", _) => self.profiles.show_history(),
            // (Back from a run of the game begun so many hours ago, twelve at first.)
            ("debrief", hours) => self.look_at_battles(SystemTime::now().checked_sub(Duration::from_secs(3600 * hours.parse().unwrap_or(12)))),
            ("commanders", _) => self.profiles.show_page(profiles::ProfileTab::Commanders),
            ("profile-delete", id) => {
                let id = if id.is_empty() { self.profiles.active.as_ref().map_or(String::new(), |p| p.id.clone()) } else { id.to_string() };
                self.profiles.show_page(profiles::ProfileTab::Commanders);
                self.profiles.confirm_delete = Some(id);
            }
            ("profile-menu", _) => self.profiles.show_menu(),
            ("whats-new", _) => self.open_whats_new(),
            // The music control as if a track played (captures are silent), its panel open.
            ("music", track) => {
                self.sounds.preview_music(if track.is_empty() { "music/14.mp3" } else { track });
                self.music_control.open();
            }
            ("remove", id) => self.confirm_uninstall = Some(id.to_string()),
            // (The notice of mods on whose checks found errors, for those named.)
            ("errors-notice", ids) => {
                let ids: Vec<String> = ids.split(',').map(|id| id.trim().to_string()).filter(|id| !id.is_empty()).collect();
                self.tell_mod_errors(&ids);
            }
            ("roll-back", id) => self.confirm_roll_back = Some(id.to_string()),
            // (A package installed for real, as INSTALL FROM FILE… does: under way, or the question
            // it stops to ask.)
            ("install", file) => self.push(Action::InstallPackage(PathBuf::from(file))),
            // (What is under way, as if it were: the tray up.)
            ("tray", how) => self.show_tray(how),
            // (A package named like an installed mod, as dropped: the question before it replaces it.)
            ("replace", file) => self.confirm_replace.extend(crate::getmods::Source::package(Path::new(file)).map(crate::getmods::Question::from)),
            ("crash", _) => {
                // (As if the battle that crashed had left the newest autosave and replay listed,
                // drawn on Vulkan: the ways back in shown whole.)
                let autosave = self.battles.save.iter().chain(&self.battles.older_saves).filter(|r| r.autosave).map(|r| r.when).max();
                self.game = GameState::Exited {
                    code: Some(101),
                    success: false,
                    ran_for: Duration::from_secs(754),
                    started: autosave.map_or_else(|| SystemTime::now() - Duration::from_secs(754), |when| when - Duration::from_secs(60)),
                    log: Some(self.log_dir().join("game.log")),
                    crash: Some(launch::Crash {
                        report: self.log_dir().join("crash.txt"),
                        message: "panicked at apps\\ta_game\\src\\app.rs:3386:21: called `Option::unwrap()` on a `None` value".into(),
                        replay: self.battles.replay.as_ref().map(|r| r.path.clone()),
                    }),
                    error: None,
                    api: Some(launch::GraphicsApi::Vulkan),
                };
            }
            ("drop", _) => self.show_drop = true,
            // The game running, as one the launcher follows by its lock shows it.
            ("running", _) => self.elsewhere = Elsewhere::Shown,
            // A run of the benchmark under way (`benchmark-running:quick`: a quick run), its game
            // shown running as above.
            ("benchmark-running", mode) => {
                self.benchmarks.running = Some(self.benchmarks.next_file());
                self.benchmarks.running_mode = if mode == "quick" { ta_config::benchmark::Mode::Quick } else { ta_config::benchmark::Mode::Full };
                self.elsewhere = Elsewhere::Shown;
            }
            // The newest run of the benchmark as one that has just come in.
            ("benchmark-scored", _) => self.benchmarks.scored = self.benchmarks.report_path().map(std::path::Path::to_path_buf),
            // Its card to be shown around.
            ("benchmark-share", _) => self.bench.asks_to_share(),
            // The question closing the window asks with work under way (as if a mod downloaded).
            ("close", _) => {
                self.pretend_at_risk = true;
                self.confirm_close = true;
            }
            // The copy found shown as a Steam one (its store and build on the Play page).
            ("steam-install", _) => {
                if let Ok(install) = &mut self.detection.result {
                    install.source = ta_vfs::install::InstallSource::Steam;
                    install.store = ta_vfs::install::Store::Steam;
                    install.build = Some("15829472".into());
                }
            }
            ("skin", id) => {
                // (`skin:<id>@commanders`: its preview on those units.)
                let (id, units) = id.split_once('@').unwrap_or((id, ""));
                if let Some(subjects) = crate::skins::Subjects::ALL.into_iter().find(|s| s.label().eq_ignore_ascii_case(units)) {
                    self.skins.browser.subjects = subjects;
                }
                self.skins.browser.inspecting = id.to_string();
                self.skins.browser.details_open = true;
                self.skins.browser.reveal = Some(id.to_string());
            }
            ("skin-new", _) => self.push(Action::NewSkin),
            // (`skin-surprise:12`: the livery the lot falls on from that number.)
            ("skin-surprise", seed) => {
                self.skins.browser.details_open = true;
                self.skins.throw(seed.parse().unwrap_or(1), String::new());
            }
            ("skin-customize", id) => self.push(Action::CustomizeSkin(id.to_string())),
            // (The name its first SAVE offers to type over: the copy's.)
            ("skin-save-as", id) => {
                self.push(Action::CustomizeSkin(id.to_string()));
                let name = crate::pages::builtin_skin_name(id).map_or_else(|| ta_ui::i18n::t("My unit skin").to_string(), |name| crate::skin_editor::copy_name(&name));
                self.skins.ask = Some(crate::skins::Ask::SaveAs(name));
            }
            ("skin-leave", id) => {
                self.push(Action::CustomizeSkin(id.to_string()));
                self.skins.ask = Some(crate::skins::Ask::Leave);
            }
            ("skin-list", _) => self.skins.browser.view = crate::skins::View::List,
            ("update" | "updating" | "update-failed" | "update-notes", _) => {
                let size = 48_091_444;
                self.update = UpdateState::Available(crate::update::Release {
                    version: "v2.2.0".into(),
                    url: "https://github.com/Jared-woodruff/TA-Reborn/releases/tag/v2.2.0".into(),
                    title: "TA Reborn 2.2.0".into(),
                    notes: "**TA Reborn 2.2.0** makes the launcher new: your battles a click away, mods that come and go, crashes told, and updates that install themselves.\n\n### Highlights\n- **The launcher:**\n  - The last saved game and replay on the Play page, a click from going on.\n  - Mods removed to the Recycle Bin, or installed by dropping them on the window.\n  - New versions downloaded, checked and installed from here.\n- **The licence:** TA Reborn is free software under the [GNU GPL](https://www.gnu.org/licenses/gpl-3.0.html), version 3 or later.".into(),
                    setup: Some(crate::update::Asset { name: "TA-Reborn-2.2.0-setup.exe".into(), url: String::new(), size }),
                    // (A release with its sums to check it against, in a copy Setup installed, as
                    // offline captures cannot have: UPDATE NOW shown, never the real download.)
                    sums: Some(crate::update::Asset { name: "TA-Reborn-2.2.0-SHA256SUMS.txt".into(), url: String::new(), size: 192 }),
                    local_files: false,
                });
                self.pretend_installed = true;
                let since = Instant::now().checked_sub(Duration::from_secs(6)).unwrap_or_else(Instant::now);
                match what {
                    "updating" => self.download = Some(crate::update::Download::shown("2.2.0", Step::Downloading { got: size * 9 / 20, total: size, since })),
                    "update-failed" => self.download = Some(crate::update::Download::shown("2.2.0", Step::Failed(ta_ui::i18n::t("the download does not match the release's SHA-256").into()))),
                    "update-notes" => self.push(Action::ReleaseNotes),
                    _ => {}
                }
            }
            (other, _) => log::warn!("--show: nothing called {other}"),
        }
    }

    /// Opens the dialog with what is new in this version (the newest release in the changelog
    /// that ships with it).
    pub(crate) fn open_whats_new(&mut self) {
        let text = launch::app_dir().and_then(|dir| crate::news::changelog(&dir)).and_then(|path| std::fs::read_to_string(path).ok());
        let notes = text.as_deref().and_then(|text| {
            let release = crate::news::newest(text)?;
            Some((crate::update::display_version(&release.version), crate::news::section(text, &release.version)?))
        });
        match notes {
            Some(notes) => self.whats_new = Some(notes),
            None => self.notify("The changelog is not in this installation", RED),
        }
    }

    /// Keeps this launcher's claim to be the only one, and listens for others' calls.
    pub fn instance(&mut self, instance: crate::instance::Instance, ctx: &egui::Context) {
        instance.listen(ctx.clone());
        self.instance = Some(instance);
    }

    /// Paces the window's frames ([`MAX_FPS`]): its own, not a test's.
    pub fn pace_frames(&mut self) {
        self.paced = Some(Instant::now());
    }

    /// Films the launcher (`--film`): the mods' pictures are fetched from the start, so they are
    /// in before the first frame.
    pub fn film(&mut self, film: crate::film::Film) {
        self.media.start(self.store.dir().join("cache").join("moddb"), self.offline);
        self.film = Some(film);
    }

    /// `--film`, once a frame before the pages: the pages and downloads the script has due.
    fn film_steps(&mut self, ctx: &egui::Context) {
        use crate::film::Step;
        let Some(due) = self.film.as_mut().map(crate::film::Film::take_due) else { return };
        for step in due {
            match step {
                Step::Page { page, tab, .. } => {
                    use clap::ValueEnum as _;
                    match Page::from_str(&page, true) {
                        Ok(page) => self.page = page,
                        Err(e) => log::warn!("film: {e}"),
                    }
                    if let Some(tab) = tab.as_deref().map(|t| ModsTab::from_str(t, true)) {
                        match tab {
                            Ok(tab) => self.mods_tab = tab,
                            Err(e) => log::warn!("film: {e}"),
                        }
                    }
                    if self.page == Page::Mods {
                        self.discover_mods();
                    }
                }
                Step::Download { id, file, seconds, .. } => {
                    if let Some(film) = &mut self.film {
                        film.download(&id, file, seconds);
                    }
                }
                // (`--pretend-missing` until now: the game is there.)
                Step::Find { .. } => {
                    self.pretend_missing = false;
                    self.rescan();
                }
                _ => {}
            }
        }
        if let Some(film) = &mut self.film {
            film.play_downloads(&mut self.installer);
        }
        if self.media.poll(ctx) {
            ctx.request_repaint();
        }
    }

    /// A notice for a few seconds (its text translated).
    /// A notice at the foot of the page: shown now, or after those before it (the same words
    /// twice are one notice; the oldest waiting goes when too many wait, but for errors).
    pub(crate) fn notify(&mut self, text: impl Into<String>, color: Color32) {
        self.notice_of(Notice::new(text, color));
    }

    /// [`Self::notify`] with a button on the notice (`label`, marked for translation) that asks
    /// for `action` (and puts the notice away).
    pub(crate) fn notify_with(&mut self, text: impl Into<String>, color: Color32, label: &'static str, action: Action) {
        self.notice_of(Notice { action: Some((label, action)), ..Notice::new(text, color) });
    }

    fn notice_of(&mut self, notice: Notice) {
        // (The same words with a button: the later one, whose button is for how things are now.)
        if let Some(same) = self.notice.iter_mut().chain(&mut self.notices).find(|other| other.text == notice.text) {
            if notice.action.is_some() { *same = notice; }
            return;
        }
        if self.notice.is_none() {
            self.notice = Some(notice);
            return;
        }
        // (Not one that stays until it is dismissed: it may be on show, over the first.)
        if self.notices.len() >= NOTICES_WAITING
            && let Some(oldest) = self.notices.iter().position(|waiting| !waiting.stays())
        {
            self.notices.remove(oldest);
        }
        self.notices.push_back(notice);
    }

    /// Puts away the notices, shown and waiting, that `keep` does not hold for.
    fn keep_notices(&mut self, keep: impl FnMut(&Notice) -> bool) {
        let mut notices: std::collections::VecDeque<Notice> = self.notice.take().into_iter().chain(self.notices.drain(..)).collect();
        notices.retain(keep);
        self.notice = notices.pop_front();
        self.notices = notices;
    }

    /// The last notice given (shown or waiting).
    #[cfg(test)]
    fn last_notice(&self) -> Option<&Notice> {
        self.notices.back().or(self.notice.as_ref())
    }

    /// The last notice's words, and its button's label (the pages' tests).
    #[cfg(test)]
    pub(crate) fn last_notice_words(&self) -> Option<(String, Option<&'static str>)> {
        self.last_notice().map(|notice| (notice.text.clone(), notice.action.as_ref().map(|(label, _)| *label)))
    }

    pub(crate) fn rescan(&mut self) {
        let previous = self.detection.install().map(|i| i.root.clone());
        self.detection = detect::detect(self.config.game_dir.as_deref(), self.pretend_missing);
        let root = self.detection.install().map(|i| i.root.clone());
        // (Looked for by itself again, with the settings as they are now, where it is still missing.)
        self.start.seeker = None;
        // (Shown where the page it was missing on is; on any other a notice says it.)
        if root.is_some() && previous.is_none() && self.page == Page::Play {
            self.start.game_found(self.config.gameplay.reduced_motion || self.capture.is_some());
            self.reset_activity_scroll = true;
        } else if root.is_none() && previous.is_some() {
            self.start.leave();
        }
        if root != previous {
            self.scan_game_folder();
            self.sync_mod_validation();
            self.skins.invalidate_preview();
            self.sounds = crate::sounds::Sounds::start(root.filter(|_| self.capture.is_none()), self.film.is_some());
        }
    }

    /// The window back in front while Total Annihilation is missing: looked for again (installed,
    /// or its drive put back, meanwhile), and said so when it is found.
    fn look_again_for_the_game(&mut self, ctx: &egui::Context) {
        // (Not where it is looked for all the time: that waits for an installer at work to be done.)
        if self.detection.install().is_some() || self.start.seeker.is_some() || !ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            return;
        }
        self.rescan();
        if self.detection.install().is_some() {
            self.tell_found();
        }
    }

    /// The window back in front while ModDB does not answer: asked again, the network looked at
    /// meanwhile.
    fn look_again_for_moddb(&mut self, ctx: &egui::Context) {
        if !self.offline && self.media.reachable == Some(false) && ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            self.media.probe();
        }
    }

    /// Looks again for mods made for other engines in the original game's folder.
    fn scan_game_folder(&mut self) {
        self.game_folder_mods = self.detection.install().map(|i| ta_vfs::mods::game_folder_mods(&i.root)).unwrap_or_default();
    }

    /// The mods in their folders as they are now.
    fn look_for_mods(&self) -> ModList {
        ModList::scan_for(mod_folders(&self.config, &self.store), &self.config.mods)
    }

    /// What the settings keep of the mods beside those on, after a scan or a change of the load
    /// order: which of them are the extra folder's (should its drive be away at the next start,
    /// they are told by name), and no place for one that is on again.
    fn note_mods(&mut self) {
        // (A capture or a film shows the settings as they are.)
        if !self.mods.resolved_anew() || self.capture.is_some() || self.film.is_some() { return; }
        let in_extra = self.mods.in_extra();
        if *in_extra != self.config.mods.in_extra { self.config.mods.in_extra = in_extra.clone(); }
        let mods = &mut self.config.mods;
        mods.places.retain(|id, _| !mods.enabled.contains(id));
    }

    pub(crate) fn rescan_mods(&mut self) {
        self.rescan_maps();
        self.skins.invalidate_preview();
        self.scan_game_folder();
        self.mods = self.look_for_mods();
        self.installer.set_installed(self.mods.mods.iter().map(|m| m.info.manifest.id.clone()));
        self.sync_mod_validation();
        self.mod_library.changes.clear();
        // (The mods' pictures looked for again, and those that could not be read tried again: one
        // read as it was being written, or locked a moment, is put right.)
        self.mod_media.get_mut().forget_failures();
    }

    /// After an install, a removal or a game: the mods looked through again, and only those
    /// new or changed (and those needing them) checked again. F5 checks them all.
    pub(crate) fn refresh_mods(&mut self) {
        self.rescan_maps();
        self.skins.invalidate_preview();
        self.scan_game_folder();
        self.mods = self.look_for_mods();
        self.installer.set_installed(self.mods.mods.iter().map(|m| m.info.manifest.id.clone()));
        self.mod_validation.sync_changed(self.detection.install().map(|i| i.root.clone()),
            self.mods.mods.iter().map(|m| m.info.clone()).collect());
        self.mod_library.changes.clear();
    }

    /// Turns a mod on, with the installed mods it needs (each back in its place in the load order,
    /// else last). One that needs a newer TA Reborn, or a mod installed nowhere, stays off, and the
    /// player is told why; one that cannot be on with a mod that is on, or a second total
    /// conversion, asks first.
    pub(crate) fn enable_mod(&mut self, id: &str) {
        if self.config.mods.enabled.iter().any(|on| on == id) { return; }
        let plan = self.mods.turn_on(id, &self.config.mods.enabled);
        let name = self.mod_name(id);
        if let Some(version) = &plan.newer {
            self.notify(ta_ui::i18n::tf("{name} needs TA Reborn {version} or later: this is {current}. Update TA Reborn to play it.",
                &[("name", &name), ("version", version), ("current", &ta_vfs::mods::REBORN_VERSION)]), AMBER);
            return;
        }
        if let Some(missing) = plan.missing.first() {
            let text = ta_ui::i18n::tf("{name} needs {other}, which is not installed: install it, then turn {name} on.", &[("name", &name), ("other", &self.mod_name(missing))]);
            // (One the catalogue has: its card says how to get it.)
            match crate::catalogue::get(missing) {
                Some(entry) => self.notify_with(text, AMBER, ta_ui::i18n::n("SHOW"), Action::ShowMod(entry.id.to_string())),
                None => self.notify(text, AMBER),
            }
            return;
        }
        // (A second conversion, the mod's own or one it needs; or a mod it cannot be on with.)
        let enabled = &self.config.mods.enabled;
        let coming: Vec<&str> = std::iter::once(id).chain(plan.needs.iter().map(String::as_str)).collect();
        let mut conversions: Vec<String> = Vec::new();
        for one in &coming {
            for other in modlist::other_conversions(enabled, one) {
                if !coming.contains(&other.as_str()) && !conversions.contains(&other) { conversions.push(other); }
            }
        }
        conversions.retain(|other| !plan.conflicts.contains(other));
        if (!conversions.is_empty() || !plan.conflicts.is_empty()) && self.film.is_none() {
            self.turn_on_prompt = Some(modlist::TurnOnQuestion { id: id.to_string(), conversions, conflicts: plan.conflicts });
            return;
        }
        self.turn_on_with_needs(id, &plan.needs);
    }

    /// `id` on (back in its place, else last), the mods it needs before it; said when it needed any.
    pub(crate) fn turn_on_with_needs(&mut self, id: &str, needs: &[String]) {
        for need in needs {
            modlist::turn_on_at(&mut self.config.mods.enabled, need, &mut self.config.mods.places);
        }
        modlist::turn_on_at(&mut self.config.mods.enabled, id, &mut self.config.mods.places);
        if !needs.is_empty() {
            let names: Vec<String> = needs.iter().map(|need| self.mod_name(need)).collect();
            self.notify(ta_ui::i18n::tf("{name} is on, and with it {mods}, which it needs.", &[("name", &self.mod_name(id)), ("mods", &crate::pages::listed(&names))]), GREEN);
        }
    }

    /// The mods that are on whose data check found errors (`broken`), in one timed notice: the mod
    /// by its name, or how many; SHOW leads to it (to them: the library's ON).
    fn tell_mod_errors(&mut self, broken: &[String]) {
        match broken {
            [] => {}
            [one] => {
                let text = ta_ui::i18n::tf("{mod} is on, and its data check found errors.", &[("mod", &self.mod_name(one))]);
                self.notify_with(text, AMBER, ta_ui::i18n::n("SHOW"), Action::ShowMod(one.clone()));
            }
            several => {
                let text = ta_ui::i18n::tf("{n} mods that are on have errors in their data check.", &[("n", &several.len())]);
                self.notify_with(text, AMBER, ta_ui::i18n::n("SHOW"), Action::ShowModsWithErrors);
            }
        }
    }

    /// Turns a mod off, and the mods on that need it with it (they cannot load without it), each
    /// one's place in the load order kept for when it comes back; says which went with it, and says
    /// it of a mod whose switch went with it from where it was, with UNDO.
    pub(crate) fn disable_mod(&mut self, id: &str) {
        let before = self.config.mods.enabled.clone();
        let dependents = self.mods.dependents_on(id, &before);
        let off: Vec<String> = std::iter::once(id.to_string()).chain(dependents.iter().cloned()).collect();
        modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
        // (Its card in the library stays, and its switch turns it on again.)
        let left = self.page == Page::Mods && (self.mods_tab == ModsTab::LoadOrder || self.mod_library.filter == crate::mod_library::Filter::Enabled);
        let name = self.mod_name(id);
        let text = if !dependents.is_empty() {
            let names: Vec<String> = dependents.iter().map(|other| self.mod_name(other)).collect();
            ta_ui::i18n::tf("{name} is off, with what needs it: {mods}.", &[("mods", &crate::pages::listed(&names)), ("name", &name)])
        } else if left && before != self.config.mods.enabled {
            ta_ui::i18n::tf("{name} is off.", &[("name", &name)])
        } else {
            return;
        };
        self.notify_with(text, AMBER, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
    }

    /// The mod `id` is on, and `off` went off for it (`before`: the order until then): said, with UNDO.
    /// Nothing where none did.
    pub(crate) fn tell_in_place(&mut self, id: &str, off: &[String], before: Vec<String>) {
        if off.is_empty() { return; }
        let names: Vec<String> = off.iter().map(|other| self.mod_name(other)).collect();
        let text = ta_ui::i18n::tf("{name} is on in place of {others}.", &[("name", &self.mod_name(id)), ("others", &crate::pages::listed(&names))]);
        self.notify_with(text, GREEN, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
    }

    /// Nothing that was changed about the mods is to be undone any more: another commander's settings are
    /// in use.
    pub(crate) fn forget_mod_changes(&mut self) {
        self.mod_library.order.seen.0 = 0;
        self.keep_notices(|notice| !matches!(&notice.action, Some((_, Action::UseModOrder(_) | Action::RestoreModSets(_) | Action::PutBackModSet(_)))));
    }

    /// The mods `ids` turned off in one go (those on that are found nowhere, as the load order's
    /// fault has it), with the mods on that need them: the rest loads in its order, and each has its
    /// place kept, for when it is back. Said, with UNDO.
    fn turn_off_gone(&mut self, ids: &[String]) {
        let before = self.config.mods.enabled.clone();
        let mut off: Vec<String> = ids.to_vec();
        for id in ids {
            for other in self.mods.dependents_on(id, &before) {
                if !off.contains(&other) { off.push(other); }
            }
        }
        modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
        let names: Vec<String> = off.iter().map(|id| self.mod_name(id)).collect();
        self.notify_with(ta_ui::i18n::tf("Turned off: {mods}. Turned on again, each goes back to its place in the order.", &[("mods", &crate::pages::listed(&names))]),
            AMBER, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
    }

    /// Navigation picks up newly added mods without restarting validation of an
    /// unchanged library. Explicit refreshes still recheck the installed bytes.
    pub(crate) fn discover_mods(&mut self) {
        let mods = self.look_for_mods();
        // (The skins' preview reads the game with the mods: read again only when they changed, not
        // at every visit to the Mods page.)
        if !mods.mods.iter().map(|m| &m.info).eq(self.mods.mods.iter().map(|m| &m.info)) {
            self.skins.invalidate_preview();
        }
        self.mods = mods;
        self.installer.set_installed(self.mods.mods.iter().map(|m| m.info.manifest.id.clone()));
        self.mod_validation.sync_discovered(self.detection.install().map(|i| i.root.clone()),
            self.mods.mods.iter().map(|m| m.info.clone()).collect());
        self.mod_library.changes.clear();
    }

    /// An explicit rescan, or a new install folder: every file read again.
    fn sync_mod_validation(&mut self) {
        self.mod_validation.sync(self.detection.install().map(|i| i.root.clone()),
            self.mods.mods.iter().map(|m| m.info.clone()).collect(), true);
    }

    /// Opens the editor on `pack`, a skin not saved yet (a new one, or a built-in's copy).
    pub(crate) fn open_skin_editor(&mut self, pack: ta_skins::Pack) {
        self.page = Page::Skins;
        self.skins.feedback = None;
        self.skins.editor = Some(crate::skin_editor::Editor::open(pack, None));
    }

    /// Whether the skin in the editor has changes that `next` would lose: they are asked about then, as they
    /// are on leaving it, and `next` goes on once they are saved, or let go of.
    pub(crate) fn skin_at_risk(&mut self, next: Action) -> bool {
        if !self.skins.editor.as_ref().is_some_and(|editor| editor.changed()) { return false; }
        self.page = Page::Skins;
        self.skins.ask = Some(crate::skins::Ask::Leave);
        self.skins.then = Some(next);
        true
    }

    pub(crate) fn rescan_skins(&mut self) {
        if !self.skins.busy() {
            self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Scan([self.config.graphics.unit_skin.clone(), self.config.graphics.enemy_skin().to_string()]));
        }
    }

    /// Folder for logs written on behalf of the game.
    pub(crate) fn log_dir(&self) -> PathBuf {
        self.store.dir().join("logs")
    }

    pub(crate) fn apply(&mut self, action: Action, frame: &eframe::Frame) {
        // A film launches, opens and asks for nothing. (A map pressed on the Play page turns to
        // the launcher's own Maps page.)
        if self.film.is_some() && !matches!(action, Action::Rescan | Action::RescanMods | Action::LookForMods | Action::RescanSkins | Action::UseAutoDetect | Action::ClearExtraModsDir
            | Action::EnableMod(_) | Action::DisableMod(_) | Action::TurnOffGone(_) | Action::UseModOrder(_) | Action::UseModSet(_) | Action::SaveModSetAs(_) | Action::RestoreModSets(_)
            | Action::HideMod(..) | Action::UnhideAllMods | Action::ShowMap(_) | Action::QuickBattle(_) | Action::SurpriseSkin(_) | Action::SelectSkin(_) | Action::SelectEnemySkin(_)) {
            return;
        }
        match action {
            Action::Maps(action) => self.maps_action(action, frame),
            Action::SupcomOpen(tab) => self.open_supcom(tab),
            Action::SupcomBrowse => {
                // (Not while an import reads the game, nor while a folder chosen is looked through.)
                if self.supcom.any_importing() || self.supcom.checking().is_some() { return; }
                if let Some(dir) = rfd::FileDialog::new().set_title(ta_ui::i18n::t("Supreme Commander: Forged Alliance's folder")).set_parent(frame).pick_folder() {
                    self.supcom.check_folder(dir);
                }
            }
            Action::SupcomUse(root) => {
                if !self.supcom.any_importing() {
                    self.supcom.pick(root);
                }
            }
            Action::SupcomLookAgain => {
                if !self.supcom.any_importing() && self.supcom.checking().is_none() {
                    self.supcom.look_again();
                }
            }
            Action::SupcomImport => self.start_supcom_import(crate::supcom::Tab::Maps, false),
            Action::SupcomStop => self.supcom.stop(),
            Action::SupcomFactionsImport => self.start_supcom_import(crate::supcom::Tab::Factions, false),
            Action::SupcomFactionsStop => self.supcom.factions.stop(),
            Action::SupcomMusicImport => self.start_supcom_import(crate::supcom::Tab::Music, false),
            Action::SupcomMusicStop => self.supcom.music.stop(),
            Action::SupcomMenusImport => self.start_supcom_import(crate::supcom::Tab::Menus, false),
            Action::SupcomMenusStop => self.supcom.menus.stop(),
            Action::SupcomReplace => {
                if let Some((tab, _)) = self.supcom.confirm_replace.take() {
                    // (A part of the wizard's asked about is under way from here, what it comes to
                    // read once its import ends, even where that is before the wizard looks again:
                    // never taken for KEEP; failed, said why, where it cannot start.)
                    if self.supcom.wizard.fate(tab) == Some(&crate::supcom_wizard::Fate::Asking) {
                        let fate = match self.begin_supcom_import(tab, true) {
                            Ok(()) => crate::supcom_wizard::Fate::Making,
                            Err(why) => crate::supcom_wizard::Fate::Failed(why.to_string()),
                        };
                        self.supcom.wizard.set(tab, fate);
                    } else {
                        self.start_supcom_import(tab, true);
                    }
                }
            }
            Action::SupcomWizard(kind) => self.open_supcom_wizard(kind),
            Action::SupcomWizardImport => self.begin_wizard_import(),
            Action::SupcomWizardStop => self.stop_wizard(),
            Action::SupcomTabs => self.supcom_tabs(),
            Action::SupcomOffer(take) => self.take_supcom_offer(take),
            Action::SupcomUpdateLater => self.put_away_supcom_update(),
            Action::SupcomPending(take) => self.take_supcom_pending(take),
            Action::ShowModReport(id) => self.mod_validation.selected = Some(id),
            Action::ValidateMod(id) => {
                // Mod authors may have just changed a manifest or added a dependency.
                // Refresh discovery before requesting a fresh content scan.
                self.refresh_mods();
                self.mod_validation.request(&id);
            }
            Action::Play => self.play(&[]),
            Action::Benchmark => self.run_benchmark(ta_config::benchmark::Mode::Full),
            Action::QuickBenchmark => self.run_benchmark(ta_config::benchmark::Mode::Quick),
            Action::ApplyRecommendation(file) => self.apply_recommendation(&file),
            Action::UndoRecommendation => self.undo_recommendation(),
            Action::UndoReset(commander, before) => {
                // (Another commander's settings are not made these.)
                if commander == self.commander() {
                    ta_ui::settings::take_all(&mut self.config, &before);
                }
            }
            Action::StopBenchmark => self.stop_benchmark(),
            Action::PlayWith(args) => {
                let was_running = self.game_running();
                // (A battle's USE ITS MODS turned its order on for it: offered as a mod set once the
                // game has started with it, and the player's own back once that has ended.)
                let battle_order = self.order_before_play.is_some().then(|| self.config.mods.enabled.clone());
                self.play(&args);
                if let Some(before) = self.keep_order_if_started(was_running) {
                    self.keep_order_before_battle(before);
                    // (Closed, the launcher could not give it back: it goes down to the taskbar.)
                    if matches!(self.after_launch, Some(ta_config::OnPlay::Close)) {
                        self.after_launch = Some(ta_config::OnPlay::Minimise);
                    }
                }
                if let Some(order) = battle_order.filter(|order| !order.is_empty() && self.game.is_running() && self.config.mods.enabled == *order && self.config.mods.set_of(order).is_none()) {
                    self.notify_with(ta_ui::i18n::t("The battle's mods are on, in its order: keep them as a mod set to come back to them."), GREEN, ta_ui::i18n::n("SAVE AS SET…"), Action::SaveModSetAs(order));
                }
            }
            Action::PlayOn(api) => self.play_on(&[], Some(api)),
            Action::ShowMap(name) => self.show_map(&name),
            Action::QuickBattle(name) => self.quick_battle_on(&name),
            Action::Uninstall(id) => {
                // (Not a copy in TA Reborn's program folder: changing it needs an administrator.)
                if self.removal_blocked_for(&id).is_none() && !self.map_import_blocks_mod_changes() {
                    self.confirm_uninstall = Some(id);
                }
            }
            Action::InstallPackage(path) => self.install_package(&path, Terms::default()),
            Action::AddGameFolderMod(id) => {
                if !self.map_import_blocks_mod_changes()
                    && let Some(found) = self.game_folder_mods.iter().find(|m| m.id == id).cloned()
                {
                    self.installer.start(Source::GameFolder(found));
                }
            }
            Action::EnableMod(id) => self.enable_mod(&id),
            Action::DisableMod(id) => self.disable_mod(&id),
            Action::TurnOffGone(ids) => self.turn_off_gone(&ids),
            Action::ShowMod(id) => {
                self.page = Page::Mods;
                self.show_mod_details(&id);
            }
            Action::ShowModsWithErrors => {
                self.page = Page::Mods;
                self.mods_tab = ModsTab::Library;
                self.mod_library.show_hidden(false);
                self.mod_library.clear_filters();
                self.mod_library.filter = crate::mod_library::Filter::Enabled;
                let first = self.config.mods.enabled.iter().find(|id| matches!(self.mod_validation.status(id), crate::validation::ValidationStatus::Ready(ta_data::validation::Status::Errors))).cloned();
                if let Some(first) = first { self.mod_library.choose(&first); }
            }
            Action::ShowOutcome => self.show_outcome(),
            Action::HideMod(id, hidden) => self.set_mod_hidden(&id, hidden),
            Action::UnhideAllMods => self.unhide_all_mods(),
            Action::PlayMod(id) if crate::catalogue::get(&id).is_none() => {
                // (On, it stays on, as TURN ON leaves it; a question asked first, or a reason it
                // cannot be, and the game waits for another press.)
                self.enable_mod(&id);
                if self.config.mods.enabled.contains(&id) { self.play(&[]); }
            }
            Action::PlayMod(id) => {
                // (The mod is turned on for this game, the other conversions off with the mods that
                // need them: if it does not start, the order stays as it was.)
                let was_running = self.game_running();
                self.order_before_play = Some(self.config.mods.enabled.clone());
                let off = self.mods.play_conversion(&mut self.config.mods.enabled, &mut self.config.mods.places, &id);
                self.play(&[]);
                if let Some(before) = self.keep_order_if_started(was_running) { self.tell_in_place(&id, &off, before); }
            }
            Action::PlayAgainst(id, computer) => {
                // (Off, it is turned on and stays on, as TURN ON leaves it; a question asked first,
                // or a reason it cannot be, and the game waits for another press.)
                self.enable_mod(&id);
                if !self.config.mods.enabled.contains(&id) { return; }
                // (Straight to the skirmish page, as SET UP SKIRMISH goes.)
                self.play(&["--skirmish-ai".into(), format!("{id}/{computer}").into(), "--skip-intro".into()]);
            }
            Action::GetMod(id) => {
                if !self.offline && !self.map_import_blocks_mod_changes() && let Some(entry) = crate::catalogue::get(id) {
                    self.install_catalogue(entry, None, Terms::default());
                }
            }
            Action::UpdateAll => {
                if self.downloads_wait().is_some() || self.map_import_blocks_mod_changes() { return; }
                // (Those the library shows: a hidden mod's update is on its own card, in HIDDEN.)
                let shown: Vec<&'static crate::catalogue::Entry> = crate::catalogue::MODS.iter().filter(|entry| !self.config.mods.is_hidden(entry.id)).collect();
                for entry in shown {
                    let installed = self.mods.updatable_version(entry.id);
                    if crate::mod_library::waiting_update(entry, installed, self.config.mods.rolled_back.get(entry.id)).is_some() {
                        self.install_catalogue(entry, None, Terms::default());
                    }
                }
            }
            Action::RetryModDb => self.media.probe(),
            Action::UseModSet(name) => self.use_mod_set(&name),
            Action::PlayModSet(name) => {
                // (On for this game, and after it: unless it does not start.)
                let was_running = self.game_running();
                self.order_before_play = Some(self.config.mods.enabled.clone());
                let said = self.turn_to_set(&name);
                self.play(&[]);
                let before = self.keep_order_if_started(was_running);
                if let Some((text, colour)) = said && let Some(before) = before {
                    self.notify_with(text, colour, ta_ui::i18n::n("UNDO"), Action::UseModOrder(before));
                }
            }
            Action::SaveOverModSet(name) => self.save_over_mod_set(&name),
            Action::PutBackModSet(set) => { self.config.mods.save_set(&set.name, &set.mods); }
            Action::ForgetModSet(name) => self.forget_mod_set(&name),
            Action::UseModOrder(order) => self.use_mod_order(order),
            Action::RestoreModSets(sets) => for (at, set) in sets { self.config.mods.restore_set(at, set); },
            Action::SaveModSetAs(mods) => {
                // (The name of the set this order is, to keep it up to date; else none yet.)
                let name = self.config.mods.set_of(&mods).map_or_else(String::new, |set| set.name.clone());
                self.mod_set_dialog = Some(crate::mod_library::SetDialog { name, mods, focus: true, sets: self.config.mods.sets.clone(), forgotten: Vec::new() });
            }
            // (Asked first: the version installed now goes.)
            Action::RollBack(id) => if self.mods.previous.contains_key(&id) { self.confirm_roll_back = Some(id); },
            Action::CancelInstall(id) => self.installer.cancel(&id),
            Action::DismissInstall(id) => {
                self.installer.stages.remove(&id);
                self.installer.packages.remove(&id);
            }
            Action::RescanSkins => self.rescan_skins(),
            Action::SelectSkin(id) => self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Select(id)),
            Action::SelectEnemySkin(id) => {
                if self.skins.busy() { return; }
                if id.is_empty() { self.config.graphics.enemy_unit_skin.clear(); }
                else { self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::SelectEnemy(id)); }
            }
            Action::BrowseSkin => {
                if self.skins.busy() { return; }
                let dialog = rfd::FileDialog::new()
                    .set_title(ta_ui::i18n::t("Choose skins to import"))
                    .add_filter(ta_ui::i18n::t("TA Reborn skin"), &["taskin"])
                    .set_parent(frame);
                // (Several at once: each imported in turn.)
                for path in dialog.pick_files().unwrap_or_default() {
                    self.skins.import(self.store.dir().join("skins"), path);
                }
            }
            Action::ImportSkin(path) => {
                self.page = Page::Skins;
                self.skins.import(self.store.dir().join("skins"), path);
            }
            Action::ExportSkin(id) => {
                if self.skins.busy() { return; }
                let dialog = rfd::FileDialog::new()
                    .set_title(ta_ui::i18n::t("Export a skin to share"))
                    .add_filter(ta_ui::i18n::t("TA Reborn skin"), &["taskin"])
                    .set_file_name(format!("{}.taskin", id.strip_prefix("builtin:").unwrap_or(&id)))
                    .set_parent(frame);
                if let Some(path) = dialog.save_file() {
                    self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Export { id, to: path });
                }
            }
            Action::GoTo(place, text) => self.go_to(place, &text),
            Action::NewSkin => {
                if self.skins.editing_pending() || self.skin_at_risk(Action::NewSkin) { return; }
                let author = self.profiles.active.as_ref().map(|profile| profile.name.clone()).unwrap_or_default();
                let manifest = ta_skins::Manifest {
                    format: ta_skins::FORMAT, id: "new-skin".into(), name: ta_ui::i18n::t("My unit skin").into(), author,
                    description: String::new(), livery: Some(crate::skin_editor::starting_livery()), textures: Default::default(), units: Default::default(),
                };
                self.open_skin_editor(ta_skins::Pack { manifest, images: Default::default() });
            }
            Action::SurpriseSkin(what) => {
                let author = self.profiles.active.as_ref().map(|profile| profile.name.clone()).unwrap_or_default();
                self.surprise_skin(what, author);
            }
            Action::CustomizeSkin(id) => {
                if self.skins.editing_pending() || self.skin_at_risk(Action::CustomizeSkin(id.clone())) { return; }
                let root = self.store.dir().join("skins");
                match ta_skins::load(&id, &root) {
                    Ok(mut pack) => {
                        let name = crate::pages::builtin_skin_name(&id).unwrap_or_else(|| pack.manifest.name.clone());
                        pack.manifest.id = "new-skin".into();
                        pack.manifest.name = crate::skin_editor::copy_name(&name);
                        pack.manifest.author = self.profiles.active.as_ref().map(|profile| profile.name.clone()).unwrap_or_default();
                        pack.manifest.description = String::new();
                        self.open_skin_editor(pack);
                    }
                    Err(error) => self.notify(error.to_string(), RED),
                }
            }
            Action::EditSkin(id) => {
                if self.skins.busy() { return; }
                self.page = Page::Skins;
                // (The very one that is open: it is there, its changes with it.)
                if self.skins.editor.as_ref().is_some_and(|editor| editor.id.as_deref() == Some(id.as_str())) { return; }
                if self.skin_at_risk(Action::EditSkin(id.clone())) { return; }
                self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Open(id));
            }
            Action::SaveSkin => {
                if self.skins.busy() { return; }
                let Some(editor) = self.skins.editor.as_ref() else { return };
                let operation = match &editor.id {
                    Some(_) => crate::skins::Operation::Update { manifest: editor.manifest.clone(), added: editor.added() },
                    // (Saved for the first time: named first, the name it has offered to type over.)
                    None => {
                        self.skins.ask = Some(crate::skins::Ask::SaveAs(editor.manifest.name.clone()));
                        return;
                    }
                };
                self.skins.start(self.store.dir().join("skins"), operation);
            }
            Action::SaveSkinAs(name) => {
                if self.skins.busy() { return; }
                let Some(editor) = self.skins.editor.as_ref() else { return };
                let mut pack = editor.pack();
                pack.manifest.name = name;
                // (Saved as new: what it was opened from stays as it is.)
                let reference = self.skin_reference();
                self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::Add { pack, reference });
            }
            Action::AssignSkinImage { scope, texture } => {
                if self.skins.busy() || self.skins.editor.is_none() { return; }
                let dialog = rfd::FileDialog::new()
                    .set_title(ta_ui::i18n::t("Choose a picture for this texture"))
                    .add_filter(ta_ui::i18n::t("Pictures"), &["png", "jpg", "jpeg"])
                    .set_parent(frame);
                if let Some(path) = dialog.pick_file() {
                    self.skins.start(self.store.dir().join("skins"), crate::skins::Operation::ReadImage { path, scope, texture });
                }
            }
            Action::BrowsePackage => {
                if self.map_import_blocks_mod_changes() { return; }
                let dialog = rfd::FileDialog::new()
                    .set_title(ta_ui::i18n::t("Choose a mod to install"))
                    .add_filter(ta_ui::i18n::t("Mod archive"), &[ta_vfs::PACKAGE_EXTENSIONS.as_slice(), ta_vfs::ARCHIVE_EXTENSIONS.as_slice()].concat())
                    .set_parent(frame);
                if let Some(path) = dialog.pick_file() {
                    self.install_package(&path, Terms::default());
                }
            }
            Action::Copy(text) => {
                self.copy = Some(text);
                self.notify("Copied", GREEN);
            }
            Action::Rescan => {
                self.rescan();
                self.browse_error = None;
                // (Your battles too: saved games and replays moved, deleted or copied in meanwhile.)
                self.battles.refresh();
                self.tell_found();
            }
            Action::BrowseInstall => self.browse_install(frame),
            Action::UseAutoDetect => {
                self.config.game_dir = None;
                self.browse_error = None;
                self.rescan();
                if self.detection.install().is_some() && !self.start.tells() {
                    self.notify("Switched to automatic detection", GREEN);
                }
            }
            Action::OpenUrl(url) => self.open_web(&url),
            Action::OpenGalaxy => self.open(OsStr::new(ta_vfs::install::GOG_GALAXY_URL)),
            Action::OpenSteam => self.open(OsStr::new(ta_vfs::install::STEAM_LIBRARY_URL)),
            // (Not while an update is on its way: its release stays as it was found.)
            Action::CheckUpdates | Action::RefreshUpdates if self.download.is_none() => {
                self.update = update_check(&self.config, self.offline || self.capture.is_some() || self.film.is_some(), matches!(action, Action::CheckUpdates));
                self.update_asked = Instant::now();
                self.update_again = None;
            }
            Action::CheckUpdates | Action::RefreshUpdates => {}
            Action::Update => self.start_update(),
            Action::CancelUpdate => {
                self.download = None;
                self.update_go = false;
            }
            Action::ReleaseNotes => {
                if let UpdateState::Available(release) = &self.update {
                    if release.notes.trim().is_empty() {
                        let url = release.url.clone();
                        self.open_web(&url);
                    } else {
                        self.whats_new = Some((crate::update::display_version(&release.version), release.notes.clone()));
                    }
                }
            }
            Action::ShowUpdate => {
                self.focus_update = true;
                self.page = Page::Play;
                self.update_hidden = false;
            }
            Action::OpenPath(path) => self.open(path.as_os_str()),
            Action::OpenFolder(path) => {
                if let Err(e) = std::fs::create_dir_all(&path) {
                    self.notify(ta_ui::i18n::tf("Could not create {path}: {error}", &[("path", &path.display()), ("error", &e)]), RED);
                } else {
                    self.open(path.as_os_str());
                    // (A mods folder may just have been made: what is put in it is found.)
                    if mod_folders(&self.config, &self.store).iter().any(|folder| folder.path == path) {
                        self.discover_mods();
                    }
                }
            }
            Action::RescanMods | Action::LookForMods => {
                let before: std::collections::BTreeSet<String> = self.mods.mods.iter().map(|m| m.info.manifest.id.clone()).collect();
                if matches!(action, Action::LookForMods) { self.refresh_mods(); } else { self.rescan_mods(); }
                let found = self.mods.mods.len();
                let new = self.mods.mods.iter().filter(|m| !before.contains(&m.info.manifest.id)).count();
                let gone = before.iter().filter(|id| self.mods.get(id).is_none()).count();
                if self.film.is_none() {
                    self.notify(ta_ui::i18n::tf("Mods looked through again: {found} found, {new} new, {gone} gone", &[("found", &found), ("new", &new), ("gone", &gone)]), GREEN);
                }
            }
            Action::EndGame => {
                if self.game.is_running() { self.confirm_end_game = true; }
            }
            Action::BrowseExtraModsDir => {
                let mut dialog = rfd::FileDialog::new().set_title(ta_ui::i18n::t("Choose an extra mods folder")).set_parent(frame);
                if let Some(current) = &self.config.mods.extra_dir {
                    dialog = dialog.set_directory(current);
                }
                if let Some(dir) = dialog.pick_folder() {
                    // (Total Annihilation's own folder holds TA's archives, every one of which would
                    // show as a mod: the mods its installers put there are offered as they are.)
                    let same = |a: &Path, b: &Path| std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b);
                    if self.detection.install().is_some_and(|install| same(&install.root, &dir)) {
                        self.notify(ta_ui::i18n::t("Total Annihilation's own folder cannot be a mods folder: the mods its installers put there are offered on the Mods page."), AMBER);
                        return;
                    }
                    // (Nor one holding other things, a library of games: each folder in it would
                    // be a mod.)
                    if !modlist::holds_mods(&dir) {
                        self.notify(ta_ui::i18n::tf("Most of the folders in {folder} are not mods: choose the folder your mods are kept in.", &[("folder", &dir.display())]), AMBER);
                        return;
                    }
                    self.config.mods.extra_dir = Some(dir);
                    self.refresh_mods();
                }
            }
            // (Asked first: what it does to the mods there that are on.)
            Action::ClearExtraModsDir => self.confirm_clear_extra = self.config.mods.extra_dir.is_some(),
            Action::RetrySave => self.store.save_now(&mut self.config),
            Action::InstallModFromFile(id) => {
                if self.map_import_blocks_mod_changes() { return; }
                let Some(entry) = crate::catalogue::get(id) else { return };
                if !entry.can_import() { return; }
                let name = entry.file.map_or(entry.name, |f| f.name);
                let dialog = rfd::FileDialog::new()
                    .set_title(ta_ui::i18n::tf("Choose {file}", &[("file", &name)]))
                    .add_filter(ta_ui::i18n::t("Mod archive"), &ta_vfs::PACKAGE_EXTENSIONS)
                    .set_parent(frame);
                if let Some(path) = dialog.pick_file() {
                    // (Not the release tested here, by its size: another of the mod's, a newer one
                    // from its site most likely. Installed as the mod once the player says so.)
                    let tested = entry.file.is_none_or(|file| std::fs::metadata(&path).is_ok_and(|meta| meta.len() == file.bytes));
                    if tested { self.install_catalogue(entry, Some(path), Terms::default()); }
                    else { self.ask_to_replace(Source::Release(entry, path)); }
                }
            }
        }
    }

    /// Where the launcher finds mods and installs them, for the Supreme Commander dialog.
    pub(crate) fn supcom_roots(&self) -> crate::supcom::Roots {
        crate::supcom::Roots { folders: mod_folders(&self.config, &self.store), mods_dir: self.store.dir().join("mods") }
    }

    /// Opens the Supreme Commander dialog at `tab` (or at the other, where only its import is under
    /// way), looking for the game where the tab's look is not current; at its wizard where none of
    /// the four imports is made nor being made (from its first step), and where the wizard's import
    /// is under way, or what it came to has not been seen yet.
    pub(crate) fn open_supcom(&mut self, tab: crate::supcom::Tab) {
        let roots = self.supcom_roots();
        if self.supcom.wizard.running() || self.supcom.wizard.unseen {
            self.supcom.show_wizard_again(tab, roots);
        } else if !self.supcom.any_importing() && self.supcom_missing().len() == crate::supcom::Tab::ALL.len() {
            self.supcom.show_wizard(crate::supcom_wizard::Kind::First, &crate::supcom_wizard::ORDER, tab, roots);
        } else {
            self.supcom.wizard = Default::default();
            self.supcom.show(tab, roots);
        }
    }

    /// The tab of the Supreme Commander dialog that makes the mod `id` again: one of its imports'
    /// made by an older converter ([`crate::supcom::update_tab`]); else none, the mod listed as
    /// any other.
    pub(crate) fn supcom_update(&self, id: &str) -> Option<crate::supcom::Tab> {
        crate::supcom::update_tab(&self.mods, id)
    }

    /// IMPORT on a tab of the Supreme Commander dialog: started, unless something keeps it from
    /// starting now (said in the dialog, or in a notice with it closed), or the mod of its id
    /// installed is another's, one an import did not make: asked about first, unless the player
    /// said to replace it (`replace`). The mod is found where the launcher finds mods, looked
    /// through afresh, and made again where it is.
    fn start_supcom_import(&mut self, tab: crate::supcom::Tab, replace: bool) {
        use crate::supcom::Tab;
        let Err(why) = self.begin_supcom_import(tab, replace) else { return };
        if !self.supcom.open {
            self.notify(why, AMBER);
        } else {
            let error = Some(why.to_string());
            match tab {
                Tab::Maps => self.supcom.outcome = Some(crate::supcom::Outcome { error, ..Default::default() }),
                Tab::Factions => self.supcom.factions.outcome = Some(crate::supcom_factions::Outcome { error, ..Default::default() }),
                Tab::Music => self.supcom.music.outcome = Some(crate::supcom_music::Outcome { error, ..Default::default() }),
                Tab::Menus => self.supcom.menus.outcome = Some(crate::supcom_menus::Outcome { error, ..Default::default() }),
            }
        }
    }

    /// The tab `tab`'s import started, or asked about first over another mod of its id (unless
    /// `replace`); what keeps it from starting now, where something does (the tab's own words for
    /// it, or the copy installed's). The wizard's parts start so, telling it in their own row.
    pub(crate) fn begin_supcom_import(&mut self, tab: crate::supcom::Tab, replace: bool) -> Result<(), &'static str> {
        use crate::supcom::Tab;
        let roots = self.supcom_roots();
        let place = match tab {
            Tab::Maps => crate::supcom::pack_place(&roots),
            Tab::Factions => crate::supcom_factions::mod_place(&roots),
            Tab::Music => crate::supcom_music::mod_place(&roots),
            Tab::Menus => crate::supcom_menus::mod_place(&roots),
        };
        let blocked = match tab {
            Tab::Maps => self.supcom_blocked(),
            Tab::Factions => self.factions_blocked(),
            Tab::Music => self.music_blocked(),
            Tab::Menus => self.menus_blocked(),
        }.or_else(|| place.copy.as_ref().and_then(|copy| copy.blocks()));
        if let Some(why) = blocked {
            return Err(why);
        }
        if let Some(copy) = place.copy.as_ref().filter(|copy| !copy.ours && !replace) {
            self.supcom.confirm_replace = Some((tab, copy.clone()));
            return Ok(());
        }
        #[cfg(test)]
        if let Some(pretend) = self.supcom.pretend_start {
            pretend(&mut self.supcom, tab);
            return Ok(());
        }
        match tab {
            Tab::Maps => {
                if let Some(ta) = self.detection.install().map(|i| i.root.clone()) {
                    self.supcom.start(ta, self.store.dir(), place);
                }
            }
            Tab::Factions => self.supcom.factions.start(self.detection.install().map(|i| i.root.clone()), self.store.dir(), place),
            Tab::Music => self.supcom.music.start(self.store.dir(), place),
            Tab::Menus => self.supcom.menus.start(self.store.dir(), place),
        }
        Ok(())
    }

    /// Starts the game (with `extra` arguments), then does as the player has the launcher do
    /// when the game starts.
    /// Whether a game is running: this launcher's own, or another seen by its lock (one running
    /// when the launcher was opened, its own started again with a battle's mods). While one runs
    /// the mods, maps and profiles are left as they are, and no other game is started.
    pub(crate) fn game_running(&self) -> bool {
        self.game.is_running() || self.elsewhere != Elsewhere::None
    }

    /// A game this launcher did not start, or its own started again, followed by its lock
    /// (`ta_config::running`), a second at a time: when it ends, as when its own does.
    fn follow_game_elsewhere(&mut self, ctx: &egui::Context) {
        // (The new game takes the lock once the one before has ended: given a few seconds.)
        const RESTART_GRACE: Duration = Duration::from_secs(8);
        if self.game.is_running() {
            self.elsewhere = Elsewhere::None;
            return;
        }
        if self.elsewhere_checked.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            self.elsewhere_checked = Some(Instant::now());
            let held = ta_config::running::held(&self.store.dir());
            // (`ended`: when the game that ended was first seen.)
            let (next, ended) = match self.elsewhere {
                Elsewhere::Shown => (Elsewhere::Shown, None),
                Elsewhere::Running(seen) | Elsewhere::Restarting(_, seen) if held => (Elsewhere::Running(seen), None),
                Elsewhere::None if held => (Elsewhere::Running(SystemTime::now()), None),
                Elsewhere::Restarting(at, seen) if at.elapsed() < RESTART_GRACE => (Elsewhere::Restarting(at, seen), None),
                Elsewhere::None => (Elsewhere::None, None),
                Elsewhere::Running(seen) | Elsewhere::Restarting(_, seen) => (Elsewhere::None, Some(seen)),
            };
            self.elsewhere = next;
            if let Some(seen) = ended {
                self.followed_since = Some(seen);
                // It crashed: told as a crash of the launcher's own game is (by the report it
                // wrote: no exit code comes from a game the launcher did not start).
                let logs = self.log_dir();
                if let Some(crash) = launch::crash_report(&logs, seen) {
                    log::warn!("the game followed by its lock crashed: {}", crash.message);
                    let ran_for = SystemTime::now().duration_since(seen).unwrap_or_default();
                    self.game = launch::gone_wrong(&logs, None, ran_for, seen, launch::log_written_since(&logs, seen), Some(crash), None);
                } else if self.game.went_wrong() {
                    // (The last game is this one now: one before it that went wrong is not told of
                    // again.)
                    self.game = GameState::Idle;
                }
                launch::forget_start(&logs);
                self.game_ended(ctx);
            }
        }
        if self.elsewhere != Elsewhere::None {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// After a PLAY that changed the load order for its game: the order is kept if the game
    /// started (the one from before is returned), else put back as it was (`was_running`: a game
    /// ran as PLAY was pressed, so none started, whatever runs now).
    fn keep_order_if_started(&mut self, was_running: bool) -> Option<Vec<String>> {
        let before = self.order_before_play.take().filter(|before| self.config.mods.enabled != *before)?;
        if !was_running && self.game.is_running() {
            return Some(before);
        }
        self.config.mods.enabled = before;
        self.mods.refresh(&self.config.mods.enabled);
        None
    }

    /// A battle's mods are on for the game running in place of the order `before`: offered back
    /// as it ends ([`LauncherApp::game_ended`]). After one battle's mods another's, the first's
    /// offer still up: the order it holds is the player's own, and comes back with this one's.
    fn keep_order_before_battle(&mut self, before: Vec<String>) {
        let mut own = self.order_before_battle.take();
        self.keep_notices(|notice| match &notice.action {
            Some((_, Action::UseModOrder(order))) if notice.held => {
                own.get_or_insert_with(|| order.clone());
                false
            }
            _ => true,
        });
        self.order_before_battle = Some(own.unwrap_or(before));
    }

    /// Makes the load order `order`; the mods on that are not in it go off as the library turns
    /// them off, their places kept.
    pub(crate) fn use_mod_order(&mut self, order: Vec<String>) {
        let off: Vec<String> = self.config.mods.enabled.iter().filter(|id| !order.contains(id)).cloned().collect();
        modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
        self.config.mods.enabled = order;
    }

    /// What keeps the game from starting now, as a press of PLAY is told it (marked for
    /// translation): a mod just being replaced, a skin's or the map library's work, or a Supreme
    /// Commander import, each of which replaces what the game would read. None: it can start.
    pub(crate) fn start_waits_for(&self) -> Option<&'static str> {
        use ta_ui::i18n::n;
        // (Mods that download or unpack hold nothing up: they change nothing the game reads until
        // they are put in place, and that waits for it, `crate::gate`.)
        if self.installer.publishing() {
            Some(MOD_GOES_IN)
        } else if self.skins.selection_pending() {
            Some(n("Wait for the current skin operation to finish, then try again."))
        // (A mere look through the maps changes none.)
        } else if self.maps.importing() {
            Some(n("Wait for map operations to finish before starting the game."))
        // (The pack of Supreme Commander's maps is replaced when they are made: not while the
        // game reads it. Nor the factions' mod, the music's or the menus'.)
        } else if self.supcom.importing() {
            Some(n("Wait for the Supreme Commander maps being made, then start the game."))
        } else if self.supcom.factions.importing() {
            Some(n("Wait for the Supreme Commander factions being made, then start the game."))
        } else if self.supcom.music.importing() {
            Some(n("Wait for the Supreme Commander music being made, then start the game."))
        } else if self.supcom.menus.importing() {
            Some(n("Wait for the Supreme Commander menus being made, then start the game."))
        // (Nor while the wizard's next part is about to start: it would be made under the game. A
        // part only waiting, for the game to be found say, holds nothing up.)
        } else if self.supcom.wizard.at_work() {
            Some(n("Wait for the Supreme Commander imports being made, then start the game."))
        } else {
            None
        }
    }

    fn play(&mut self, extra: &[OsString]) {
        self.play_on(extra, None);
    }

    /// Starts the game with `extra` arguments, drawing with `api` (`None`: as it chooses), once
    /// nothing holds it back; TA's intro movies skipped where the settings say so.
    fn play_on(&mut self, extra: &[OsString], api: Option<launch::GraphicsApi>) {
        // (Before all else: whatever would be refused, the game that runs is left as it is.)
        if self.game_running() {
            self.notify("The game is already running: close it to start another", AMBER);
            return;
        }
        // (A profile that cannot be read is said first: where it is the profile list, no
        // commander can be made, and the editor would be no way on.)
        if self.profiles.error.is_some() {
            self.profiles.refresh();
        }
        if let Some(error) = self.profiles.error.clone() {
            self.refuse_start(Refusal::Profile, ta_ui::i18n::tf("Your profile could not be read, so the game has not started: {error}. Switch commanders on the Profile page, or restart the launcher.", &[("error", &ta_ui::profiles::first_line(&error))]));
            return;
        }
        if self.profiles.active.is_none() && self.profiles.required {
            self.profiles.edit(false);
            return;
        }
        // (Battles are recorded in the career: one that cannot be read keeps the game from
        // starting, but for the benchmark, which records none. It is known, or read now.)
        if !extra.iter().any(|a| a == "--benchmark") {
            self.profiles.settle_career();
            if self.career_unreadable() {
                self.refuse_start(Refusal::Career, ta_ui::i18n::t("Your service record could not be read, so the game has not started: its battles could not be recorded. Put it right on the Profile page: start a fresh career there (the damaged file is kept), or repair the file and try again.").to_string());
                return;
            }
        }
        if let Some(why) = self.start_waits_for() {
            self.notify(why, AMBER);
            return;
        }
        // From here on no installed mod is replaced, until the game has closed; or, where it does
        // not start after all, once this is let go of.
        let Some(start) = self.installer.game_starts() else {
            self.notify(MOD_GOES_IN, AMBER);
            return;
        };
        // The game reads config.toml when it starts, so write pending edits first.
        let saved = self.store.flush(&mut self.config).and_then(|()| {
            self.sync_profile_name();
            self.store.flush(&mut self.config)
        });
        if let Err(error) = saved {
            self.refuse_start(Refusal::Settings, ta_ui::i18n::tf("Your settings could not be saved, so the game has not started. Use Retry in the status bar, then launch again. {error}", &[("error", &error)]));
            return;
        }
        if let Some(error) = self.profiles.error.clone() {
            self.refuse_start(Refusal::Profile, ta_ui::i18n::tf("Your profile could not be read, so the game has not started: {error}. Switch commanders on the Profile page, or restart the launcher.", &[("error", &ta_ui::profiles::first_line(&error))]));
            return;
        }
        // Flush may adopt external changes to the install or enabled mods. Resolve
        // the exact settings the child will read, including manifests edited on disk.
        self.rescan();
        self.discover_mods();
        if !extra.iter().any(|a| a == "--no-mods")
            && let modlist::Resolution::Err(problem) = &self.mods.resolution
        {
            let message = ta_ui::i18n::tf("The mods that are on cannot be loaded together, so the game has not started: {problem}. Put it right in the load order, or turn them off.", &[("problem", problem)]);
            self.refuse_start(Refusal::LoadOrder, message);
            return;
        }
        let Some(root) = self.detection.install().map(|i| i.root.clone()) else {
            // (Gone since it was found, or never found: a battle dropped on the window, say.)
            log::warn!("the game was not started: Total Annihilation was not found");
            self.page = Page::Play;
            self.notify("Total Annihilation was not found, so the game has not started: the Play page shows how to find it.", AMBER);
            return;
        };
        let extra = self.start_args(extra);
        // (Only here is what the last start was refused for over with: a start that something holds back
        // leaves it said, and it goes once it is put right.)
        self.refused = None;
        self.game = launch::launch(&root, &self.log_dir(), &self.store.dir(), self.profiles.active.as_ref().map(|p| p.id.as_str()), &extra, api);
        if !self.game.is_running() {
            self.show_outcome();
            return;
        }
        start.went();
        self.tell_started(extra.iter().any(|a| a == "--benchmark"));
        match self.config.launcher.on_play {
            ta_config::OnPlay::Stay => {}
            // (Closing would lose work under way, an unsaved skin, a download: the launcher goes
            // down to the taskbar then. And from a skin seen in battle the player comes back to it.)
            ta_config::OnPlay::Close if self.film.is_none() && (!self.work_at_risk().is_empty() || extra.iter().any(|a| a == "--skin-in-battle")) => {
                self.after_launch = Some(ta_config::OnPlay::Minimise);
            }
            ta_config::OnPlay::Minimise | ta_config::OnPlay::Close if self.film.is_none() => {
                self.after_launch = Some(self.config.launcher.on_play);
            }
            _ => {}
        }
    }

    /// What is said of the game that has started: one notice, gone as it ends ("Press Esc in the
    /// game", told over a benchmark's results, had the player press it in the launcher).
    fn tell_started(&mut self, benchmark: bool) {
        let words = if benchmark { ta_ui::i18n::n("Benchmark started. Press Esc in the game to cancel.").to_string() } else { self.launched_words() };
        self.notice_of(Notice { with_game: true, ..Notice::new(words, AMBER) });
    }

    /// The game not started: for what, and in the words the Play page tells it with, for as long
    /// as that stands in the way ([`Self::still_refused`]).
    fn refuse_start(&mut self, why: Refusal, message: String) {
        self.game = launch::failed(message);
        self.refused = Some(why);
        self.show_outcome();
    }

    /// Whether what the last start was refused for would refuse the next. (Settings waiting to be
    /// saved may fail to be again: known once they were tried.)
    fn still_refused(&self, why: Refusal) -> bool {
        match why {
            Refusal::Profile => self.profiles.error.is_some(),
            Refusal::Career => self.career_unreadable(),
            Refusal::Settings => matches!(self.store.status, SaveStatus::Failed(_) | SaveStatus::Pending),
            Refusal::LoadOrder => self.load_order_broken(),
        }
    }

    /// The Play page from its top, where it tells what the last game came to and the ways back in.
    fn show_outcome(&mut self) {
        self.page = Page::Play;
        self.reset_activity_scroll = true;
    }

    /// The notice of a game started: with the mods that go on installing behind it, where there are.
    fn launched_words(&self) -> String {
        let under_way: Vec<&String> = self.installer.stages.iter().filter(|(_, stage)| stage.active()).map(|(id, _)| id).collect();
        match under_way.as_slice() {
            [] => ta_ui::i18n::t("Game launched — good hunting, Commander").to_string(),
            [id] => ta_ui::i18n::tf("Game launched. {name} goes on installing while you play.", &[("name", &self.install_name(id))]),
            several => ta_ui::i18n::tf("Game launched. {count} mods go on installing while you play.", &[("count", &several.len())]),
        }
    }

    /// What a start passes the game: `extra`, and `--skip-intro` where Settings, LAUNCHER: SKIP
    /// THE INTRO has it (once).
    fn start_args(&self, extra: &[OsString]) -> Vec<OsString> {
        let mut args = extra.to_vec();
        if self.config.launcher.skip_intro && !args.iter().any(|a| a == "--skip-intro") {
            args.push("--skip-intro".into());
        }
        args
    }

    /// The benchmark: the game started with it (no mods: every run the same game), its report to
    /// come to the Benchmark page when it ends. The launcher goes down to the taskbar meanwhile
    /// (never closes: it waits for the report).
    fn run_benchmark(&mut self, mode: ta_config::benchmark::Mode) {
        if self.game_running() || self.detection.install().is_none() {
            return;
        }
        // (What keeps it from starting is said on the Benchmark page, where its buttons say it
        // too: not in a notice, nor on the Play page.)
        if let Some(why) = self.start_waits_for() {
            self.benchmark_not_started(ta_ui::i18n::t(why).to_string());
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&self.benchmarks.dir) {
            self.benchmark_not_started(ta_ui::i18n::tf("Could not create {path}: {error}", &[("path", &self.benchmarks.dir.display()), ("error", &e)]));
            return;
        }
        // (The game starts in its own folder: the report's path whole.)
        let file = self.benchmarks.next_file();
        let file = std::path::absolute(&file).unwrap_or(file);
        self.benchmarks.stopped = None;
        self.benchmarks.not_started = false;
        self.play(&[OsString::from("--benchmark"), file.clone().into_os_string(), OsString::from("--benchmark-mode"), OsString::from(mode.name()), OsString::from("--no-mods")]);
        if self.game.is_running() {
            self.benchmarks.running = Some(file);
            self.benchmarks.running_mode = mode;
            if self.film.is_none() {
                self.after_launch = Some(ta_config::OnPlay::Minimise);
            }
        } else if !self.profiles.dialog_open() {
            // (A start that failed says why on the Benchmark page, not on Play's. A commander to
            // make first is asked for by the profile's dialog.)
            let why = match &self.game {
                GameState::Failed(why) => why.clone(),
                _ => ta_ui::i18n::t("The game did not start.").to_string(),
            };
            self.benchmark_not_started(why);
        }
    }

    /// The run asked for did not start: why, on the Benchmark page (where it was asked for, or
    /// from the settings' OPTIMISE FOR THIS PC).
    fn benchmark_not_started(&mut self, why: String) {
        log::info!("benchmark: not started ({why})");
        self.benchmarks.stopped = Some(why);
        self.benchmarks.not_started = true;
        self.page = Page::Benchmark;
    }

    /// STOP: the benchmark under way ended, the game it started closed at once (no report: the
    /// Benchmark page says it was stopped).
    fn stop_benchmark(&mut self) {
        if self.benchmarks.running.is_some() && self.game.is_running() {
            self.ending_game = true;
            self.game.end();
        }
    }

    /// The new version asked for: its setup downloaded, checked and run (the launcher closes for
    /// it: [`LauncherApp::updates`]); a copy Setup did not install opens the release's page.
    fn start_update(&mut self) {
        let UpdateState::Available(release) = &self.update else { return };
        if !(self.pretend_installed || crate::update::installed()) || release.setup.is_none() || release.sums.is_none() || (self.offline && !release.available_offline()) {
            let url = release.url.clone();
            if !url.is_empty() {
                self.open_web(&url);
            }
            return;
        }
        self.update_error = None;
        self.update_go = true;
        // (Another try after a failure: the source is asked first, which may have taken the
        // version back since, put its files right or named the next. The same files failed again.)
        if matches!(self.download.as_ref().map(|d| &d.step), Some(Step::Failed(_))) {
            self.download = None;
            self.update_again = Some(update_check(&self.config, self.offline, true));
            self.update_asked = Instant::now();
            return;
        }
        if !matches!(self.download.as_ref().map(|d| &d.step), Some(Step::Downloading { .. } | Step::Checking | Step::Ready(_))) {
            self.download = Some(crate::update::Download::start(release, &self.store.dir().join("cache").join("updates")));
        }
    }

    /// A mod brought by the player (an archive or a folder dropped on the window, or picked):
    /// a classic TA archive is copied into the mods folder as it is (it is a mod by itself);
    /// anything else is unpacked and installed by the installer. The Mods page's installed
    /// list shows it coming. (`terms`: unpacked already, where it was looked into.)
    pub(crate) fn install_package(&mut self, path: &Path, terms: Terms) {
        if self.map_import_blocks_mod_changes() { return; }
        match Source::package(path) {
            // (Dropped again while it installs: said, not left silent.)
            Some(source) if self.installer.at_work_on(source.id()) => {
                self.notify(ta_ui::i18n::t("Wait for the mod being installed"), AMBER);
                return;
            }
            // A catalogue mod's tested release installs as the card installs it: an update when
            // the mod is installed (its on or off kept, the other conversions left alone), and
            // never behind the game folder's copy, which would hide it.
            Some(Source::Catalogue(entry, from)) => {
                if let Some(why) = self.mods.not_updated_here(entry.id) {
                    self.notify(why, AMBER);
                    return;
                }
                self.install_catalogue(entry, from, terms);
            }
            // Another release of a catalogue mod (a newer one, by its name): asked about first, as an
            // update of the mod where it is installed.
            Some(source @ Source::Release(..)) => {
                if let Some(why) = self.mods.not_updated_here(source.id()) {
                    self.notify(why, AMBER);
                    return;
                }
                self.ask_to_replace(Question { terms, ..Question::from(source) });
            }
            // (Behind the game folder's copy of its id it would change nothing: replaced there.)
            Some(source) if self.mods.in_game_folder(source.id()) => {
                if let Some(why) = self.mods.not_updated_here(source.id()) {
                    self.notify(why, AMBER);
                }
                return;
            }
            // (Over an installed mod of its id: asked first.)
            Some(source) if self.mods.get(source.id()).is_some() => self.ask_to_replace(Question { terms, ..Question::from(source) }),
            Some(source) => self.installer.start_with(source, terms),
            None => {
                self.notify(ta_ui::i18n::tf("{path} has no name to install it by", &[("path", &path.display())]), RED);
                return;
            }
        }
        self.page = Page::Mods;
        self.mods_tab = ModsTab::Library;
    }

    /// A question before an install goes on (before it takes the place of the installed mod of its
    /// id, or goes in without what of it does not read): after those asked already (the same one
    /// about the same package asked once).
    pub(crate) fn ask_to_replace(&mut self, question: impl Into<Question>) {
        let question = question.into();
        let same = |asked: &Question| asked.id() == question.id() && asked.source.path() == question.source.path() && asked.damaged.is_empty() == question.damaged.is_empty();
        if !self.confirm_replace.iter().any(same) {
            self.confirm_replace.push_back(question);
        }
    }

    /// Installs a catalogue mod (from a file the player has, or downloaded), noting whether it
    /// is an update (installed already: it keeps its on or off when it is done).
    fn install_catalogue(&mut self, entry: &'static crate::catalogue::Entry, from: Option<PathBuf>, terms: Terms) {
        if self.mods.get(entry.id).is_some() {
            self.updates_requested.insert(entry.id.to_string());
        } else {
            self.updates_requested.remove(entry.id);
        }
        let into = self.mods.update_folder(entry.id);
        self.installer.start_with(Source::Catalogue(entry, from), Terms { into, ..terms });
    }

    /// Nothing the launcher keeps holds the mods' archives open from here on: Windows neither moves
    /// nor removes a folder with an open file in it, and an update, a roll back or a removal would
    /// fail. What is kept is the map library's; with a `patience` (a mod's folder is to go now, not
    /// at some moment of an install) the check reading the mods is stopped too, and waited for so
    /// long. What reads them for a moment on a thread of its own (the look through the maps, the
    /// skins' preview) is not kept here: it lets go as a folder is moved
    /// ([`ta_vfs::package::replacing`]).
    fn let_go_of_mods(&mut self, patience: Option<Duration>) {
        self.maps.release();
        if let Some(patience) = patience { self.mod_validation.stop_active(patience); }
    }

    /// The version of the mod `id` its last update replaced put back in its place, the version left
    /// to the Recycle Bin; said, with what it is now.
    pub(crate) fn roll_back(&mut self, id: &str) {
        if let Some(why) = self.removal_blocked_for(id) {
            self.notify(why, AMBER);
            return;
        }
        let Some(folder) = self.mods.folder_of(id).map(Path::to_path_buf) else { return };
        let name = self.mod_name(id);
        let now = self.mods.get(id).map(|m| m.info.manifest.version.clone()).unwrap_or_default();
        self.let_go_of_mods(Some(Duration::from_secs(3)));
        match ta_vfs::package::roll_back(&folder, id) {
            Ok((target, gone)) => {
                // (Where it cannot go there it stays beside the mod, a second copy of it: the Mods
                // page says so.)
                let gone = name_version(&target, gone, &now);
                match to_recycle_bin(&gone) {
                    Ok(outcome) => log::info!("the {id} rolled back from, {}: {outcome:?}", gone.display()),
                    Err(error) => log::warn!("the {id} rolled back from, {}: {error}", gone.display()),
                }
                self.refresh_mods();
                // (The version left is no update waiting: UPDATE ALL would bring it back.)
                if !now.is_empty() { self.config.mods.rolled_back.insert(id.to_string(), now); }
                let version = crate::pages::version_shown(self.mods.get(id).map_or("", |m| &m.info.manifest.version));
                log::info!("{id} rolled back to {version}");
                self.notify(ta_ui::i18n::tf("{name} is back to the version before its update: {version}", &[("name", &name), ("version", &version)]), GREEN);
            }
            Err(error) => {
                log::warn!("rolling {id} back: {error}");
                self.notify(ta_ui::i18n::tf("Could not roll {name} back: {error}", &[("name", &name), ("error", &crate::getmods::package_error(&error))]), RED);
            }
        }
    }

    /// The mod `id` removed: its folder (or archive) to the Recycle Bin, the version kept from
    /// before its last update with it, and out of the load order.
    fn uninstall(&mut self, id: &str) {
        use ta_ui::recycle::Outcome;
        if self.removal_blocked_for(id).is_some() || self.map_import_blocks_mod_changes() { return; }
        let Some(entry) = self.mods.get(id) else { return };
        let (path, name) = (entry.info.path.clone(), entry.info.manifest.name.clone());
        let folder = self.mods.folder_of(id).map(Path::to_path_buf);
        self.let_go_of_mods(Some(Duration::from_secs(3)));
        match remove_installed(&path) {
            Ok(Outcome::Kept) => self.notify(ta_ui::i18n::tf("{name} is left where it is", &[("name", &name)]), AMBER),
            Ok(outcome) => {
                log::info!("removed {name}: {} ({outcome:?})", path.display());
                // (Out of the load order, and the mods on that need it with it, as its question said.)
                let mut off = vec![id.to_string()];
                off.extend(self.mods.dependents_on(id, &self.config.mods.enabled));
                modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
                self.config.mods.places.remove(id);
                self.config.mods.rolled_back.remove(id);
                // (No order with them on is one to go back to.)
                self.mod_library.order.seen.0 = 0;
                for notice in self.notice.iter_mut().chain(&mut self.notices) {
                    if let Some((_, Action::UseModOrder(order))) = &mut notice.action { order.retain(|other| !off.contains(other)); }
                }
                // (The version its last update replaced goes with it: nothing to roll back to.)
                if let Some(folder) = &folder && let Some((previous, _)) = ta_vfs::package::previous_version(folder, id)
                    && let Err(error) = to_recycle_bin(&previous).map(|_| ()).or_else(|_| ta_vfs::package::forget_previous(folder, id)) {
                    log::warn!("removing the version {id} had before its update: {error}");
                }
                self.refresh_mods();
                let text = match outcome {
                    Outcome::Recycled => ta_ui::i18n::tf("{name} is removed (it is in the Recycle Bin)", &[("name", &name)]),
                    _ => ta_ui::i18n::tf("{name} is deleted (it could not go to the Recycle Bin)", &[("name", &name)]),
                };
                self.notify(text, AMBER);
            }
            Err(e) => {
                log::warn!("removing {}: {e}", path.display());
                self.notify(ta_ui::i18n::tf("Could not remove {name}: {error}", &[("name", &name), ("error", &e)]), RED);
            }
        }
    }

    fn browse_install(&mut self, frame: &eframe::Frame) {
        let mut dialog = rfd::FileDialog::new().set_title(ta_ui::i18n::t("Select your Total Annihilation folder")).set_parent(frame);
        if let Some(start) = detect::browse_start_dir() {
            dialog = dialog.set_directory(start);
        }
        let Some(folder) = dialog.pick_folder() else { return };
        self.use_install_folder(&folder);
    }

    /// A folder the player picked (or dropped on the window) as the game's: used when it holds
    /// the game (or a folder in it does), else what it lacks is shown.
    pub(crate) fn use_install_folder(&mut self, folder: &Path) {
        match detect::validate_picked(folder) {
            Picked::Valid { root, nested } => {
                self.browse_error = None;
                self.config.game_dir = Some(root.clone());
                self.rescan();
                // (Found where there was none: the page shows it.)
                if self.start.tells() && self.page == Page::Play { return; }
                let text = if nested {
                    ta_ui::i18n::tf("Found Total Annihilation in {path}", &[("path", &root.display())])
                } else {
                    ta_ui::i18n::t("Install folder set").to_owned()
                };
                self.notify(text, GREEN);
            }
            Picked::Invalid { path, missing } => self.browse_error = Some((path, missing)),
        }
    }

    fn open_web(&mut self, target: &str) {
        match crate::http::address(target, crate::http::Policy::Web) {
            Ok(url) => self.open(OsStr::new(&url)),
            Err(error) => self.notify(error, RED),
        }
    }

    fn open(&mut self, target: &OsStr) {
        if let Err(e) = open::that_detached(target) {
            log::warn!("could not open {}: {e}", target.to_string_lossy());
            self.notify(ta_ui::i18n::tf("Could not open {path}: {error}", &[("path", &target.to_string_lossy()), ("error", &e)]), RED);
        }
    }

    // ---- Frame layout ----------------------------------------------------------------------

    fn compact_header(&mut self, ui: &mut Ui) {
        egui::Panel::top("compact_header").exact_size(COMPACT_HEADER).resizable(false).show_separator_line(false)
            .frame(Frame::NONE).show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().add(metal::backdrop(ui.ctx(), full, BG_DEEP));
                // The pipe along its foot meets the narrow rail's at a joint, as the full header's does.
                let y = full.max.y - FRAME_PIPE_AT;
                ui.painter().add(metal::pipe(pos2(full.min.x, y), pos2(full.max.x, y), FRAME_PIPE));
                ui.painter().add(metal::joint(pos2(full.min.x + COMPACT_NAV_WIDTH - FRAME_PIPE_AT, y), FRAME_PIPE + 6.0));
                ta_ui::seasonal::trim(ui.painter(), full.min.x, full.max.x, y - FRAME_PIPE * 0.5, FRAME_PIPE, 3.0);
                let band = Rect::from_min_max(full.min, pos2(full.max.x, y - FRAME_PIPE)).shrink2(vec2(space::M, 0.0));
                let cy = band.center().y;
                // Right to left, as in the full header: the profile control (as wide as its name and
                // rank want, a share of the window at least), PLAY on every page but Play's own (whose
                // banner has it), the music's control. The name at the left has what they leave.
                let play = self.page != Page::Play && self.detection.install().is_some();
                let (music_size, play_width, glass) = (vec2(70.0, 30.0), 92.0, 34.0);
                let name = widgets::galley(ui, RichText::new("TA REBORN").font(strong(16.0))).size().x;
                let least = (band.width() * 0.46).clamp(180.0, 250.0);
                let room = band.width() - (COMPACT_EMBLEM + space::S + name + space::L) - (glass + space::S + music_size.x + space::M) - if play { play_width + space::M } else { 0.0 };
                let profile_width = self.profile_widget_width(ui).clamp(least, room.max(least));
                let profile_rect = Rect::from_min_max(pos2(band.max.x - profile_width, cy - 26.0), pos2(band.max.x, cy + 26.0));
                let mut profile = ui.new_child(UiBuilder::new().max_rect(profile_rect).layout(Layout::top_down(Align::Min)));
                self.profile_widget(&mut profile);
                let mut right = profile_rect.min.x - space::M;
                if play {
                    let at = Rect::from_min_max(pos2(right - play_width, cy - 17.0), pos2(right, cy + 17.0));
                    let mut slot = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)));
                    let running = self.game_running();
                    let button = slot.add_enabled(!running, widgets::ActionButton::primary("PLAY").size(at.width(), at.height()));
                    if button.hover_tip(ta_ui::i18n::t("Start the game")).disabled_tip(ta_ui::i18n::t("The game is running")).clicked() {
                        self.actions.push(Action::Play);
                    }
                    right = at.min.x - space::M;
                }
                let music = Rect::from_min_max(pos2(right - music_size.x, cy - music_size.y / 2.0), pos2(right, cy + music_size.y / 2.0));
                self.music_switch(ui, music);
                // The box for everything: a line, or its glass alone.
                let right = music.min.x - space::S;
                let words = band.min.x + COMPACT_EMBLEM + space::S + name.max(150.0) + space::L;
                let width = Self::finder_plate_width(right - words, glass);
                let finder = Rect::from_min_max(pos2(right - width, music.min.y), pos2(right, music.max.y));
                self.finder_plate(ui, finder);
                // The emblem and the name, the website's link (brass under the pointer, as the full
                // header's logo is), the page shown under the name (the rail of icons chooses). Short
                // of room, the name shortens to TA, then the emblem goes.
                let left = Rect::from_min_max(band.min, pos2(finder.min.x - space::L, band.max.y));
                let title = widgets::galley(ui, RichText::new("TA REBORN").font(strong(16.0)));
                let emblem_room = COMPACT_EMBLEM + space::S;
                let (title, emblem) = if emblem_room + title.size().x <= left.width() {
                    (title, true)
                } else {
                    let short = widgets::galley(ui, RichText::new("TA").font(strong(16.0)));
                    let emblem = emblem_room + short.size().x <= left.width();
                    (short, emblem)
                };
                let x = left.min.x + if emblem { emblem_room } else { 0.0 };
                // (On one line, smaller where it must be; left out where that does not hold it either, the
                // rail and the page's own heading saying it: wrapped, its words broke into letters.)
                let page = [13.0, 12.0, 11.0, 10.0].into_iter()
                    .map(|size| widgets::galley(ui, RichText::new(ta_ui::i18n::t(page_label(self.page))).font(strong(size)).color(AMBER).extra_letter_spacing(ta_ui::i18n::tracking(1.6))))
                    .find(|page| page.size().x <= left.max.x - x);
                let top = cy - (title.size().y + page.as_ref().map_or(0.0, |page| 2.0 + page.size().y)) / 2.0;
                let emblem_rect = Rect::from_center_size(pos2(left.min.x + COMPACT_EMBLEM / 2.0, cy), vec2(COMPACT_EMBLEM, COMPACT_EMBLEM));
                let words = Rect::from_min_size(pos2(x, top), title.size());
                let logo_bounds = if emblem { emblem_rect.union(words) } else { words };
                let logo = ui.interact(logo_bounds, ui.id().with("compact_logo"), egui::Sense::click());
                let hot = link_heat(ui, &logo);
                let painter = ui.painter();
                if emblem {
                    if hot > 0.0 {
                        widgets::soft_glow(painter, emblem_rect.center(), 12.0, 24.0, AMBER.gamma_multiply(0.22 * hot));
                    }
                    widgets::paint_emblem(painter, emblem_rect);
                    ta_ui::seasonal::logo(painter, emblem_rect);
                }
                painter.galley_with_override_text_color(words.min, title.clone(), TEXT_BRIGHT.lerp_to_gamma(AMBER_BRIGHT, hot));
                if hot > 0.0 {
                    painter.hline(words.x_range(), words.max.y + 1.0, egui::Stroke::new(1.0, AMBER.gamma_multiply(hot)));
                }
                if let Some(page) = page {
                    painter.galley(pos2(x, words.max.y + 2.0), page, AMBER);
                }
                widgets::focus_ring(ui, &logo, logo_bounds.expand(2.0));
                self.website_link(logo);
            });
    }

    /// The narrow rail of a small window: the pages' icons, their lamps and badges, the names
    /// and keys in their tooltips.
    fn nav_compact(&mut self, ui: &mut Ui) {
        egui::Panel::left("nav_compact")
            .exact_size(COMPACT_NAV_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().add(metal::backdrop(ui.ctx(), rect, BG_DEEP));
                // The steel pipe down its edge, as the full rail's (the header and the footer joint it).
                let x = rect.max.x - FRAME_PIPE_AT;
                ui.painter().add(metal::pipe(pos2(x, rect.min.y), pos2(x, rect.max.y), FRAME_PIPE));
                let inside = Rect::from_min_max(rect.min, pos2(rect.max.x - 2.0 * FRAME_PIPE_AT - 2.0, rect.max.y));
                // Items as tall as the window leaves room for, 44 points at most: every page in
                // reach, whatever the interface's scale. Short of 30, the gaps between the groups and
                // over them go first, and the items shrink to 20 (twice that in pixels at 200%);
                // shorter still (the footer's chips taking a row), the rail scrolls.
                const SPACING: f32 = 1.0;
                const GAP: f32 = 4.0;
                const SMALLEST: f32 = 20.0;
                let (count, groups) = (PAGES.len() as f32, PAGES.iter().filter(|&&page| starts_group(page)).count() as f32);
                let fit = |top: f32, gap: f32| (inside.height() - top - groups * gap - count * SPACING) / count;
                let (top, gap) = if fit(space::S, GAP) >= 30.0 { (space::S, GAP) } else { (2.0, 0.0) };
                let size = fit(top, gap).clamp(SMALLEST, 44.0);
                let scroll = top + groups * gap + count * (size + SPACING) > inside.height() + 0.5;
                let ui = &mut ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::top_down(Align::Min)));
                ui.set_clip_rect(ui.clip_rect().intersect(inside));
                ui.add_space(top);
                ui.spacing_mut().item_spacing.y = SPACING;
                // (Scrolling, the page shown is brought into view as it changes, or as the rail
                // comes to scroll.)
                let reveal = scroll && ui.ctx().data(|d| d.get_temp::<(Page, bool)>(egui::Id::new("nav_compact_shown"))) != Some((self.page, true));
                let mut pages = |ui: &mut Ui| {
                    let mut shown_at = None;
                    for page in PAGES {
                        if starts_group(page) && gap > 0.0 {
                            ui.add_space(gap);
                        }
                        let (badge, why) = self.nav_badge(page);
                        let hint = polish::page_shortcut(ui.ctx(), page);
                        let hint = match why { Some(why) => format!("{hint} · {why}"), None => hint };
                        let item = widgets::nav_icon_item(ui, page_icon(page), page_label(page), badge, self.page == page, size, Some(&hint));
                        if self.page == page {
                            shown_at = Some(item.rect);
                            // (Where a pad's first move puts the focus, when the page has no main
                            // action of its own.)
                            crate::pad::page_anchor(ui.ctx(), item.id);
                            if reveal {
                                item.scroll_to_me(None);
                            }
                        }
                        if item.clicked() {
                            self.open_page(page);
                        }
                    }
                    if let Some(at) = shown_at {
                        widgets::nav_marker(ui, "pages_compact", at);
                    }
                };
                if scroll {
                    ScrollArea::vertical().id_salt("nav_compact_pages").auto_shrink([false, false]).show(ui, |ui| pages(ui));
                } else {
                    pages(ui);
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("nav_compact_shown"), (self.page, scroll)));
            });
    }

    /// What closing the launcher now would lose or cut short, said in the question before it
    /// closes.
    pub(crate) fn work_at_risk(&self) -> Vec<&'static str> {
        use ta_ui::i18n::n;
        let mut risks = Vec::new();
        if matches!(self.store.status, SaveStatus::Failed(_)) {
            risks.push(n("Your settings could not be saved. Your changes are still kept in the launcher."));
        }
        if self.profiles.unsaved_edits() {
            risks.push(n("The profile you are editing has changes that are not saved."));
        }
        if self.skins.editor.as_ref().is_some_and(|e| e.changed()) {
            risks.push(n("The skin you are editing has changes that are not saved."));
        }
        if self.installer.busy() {
            risks.push(INSTALL_AT_RISK);
        }
        if self.download.as_ref().is_some_and(|download| matches!(download.step, Step::Downloading { .. } | Step::Checking)) {
            risks.push(n("The update is still downloading."));
        }
        // (A look through the maps is no work at risk: closing lets it go.)
        if self.maps.importing() {
            risks.push(n("Maps are still being imported."));
        }
        if self.skins.importing() {
            risks.push(n("Skins are still being imported."));
        }
        if self.supcom.importing() {
            risks.push(n("Supreme Commander maps are still being made: closing keeps the maps made so far, and leaves out the one in hand."));
        }
        if self.supcom.factions.importing() {
            if self.supcom.factions.progress.lock().unwrap().phase == crate::supcom::Phase::Installing {
                risks.push(n("Supreme Commander factions are being installed: closing waits a moment for that to finish."));
            } else {
                risks.push(n("Supreme Commander factions are still being made: closing stops them, and the factions stay as they were."));
            }
        }
        if self.supcom.music.importing() {
            if self.supcom.music.progress.lock().unwrap().phase == crate::supcom::Phase::Installing {
                risks.push(n("Supreme Commander's music is being installed: closing waits a moment for that to finish."));
            } else {
                risks.push(n("Supreme Commander's music is still being made: closing stops it, and the music stays as it was."));
            }
        }
        if self.supcom.menus.importing() {
            if self.supcom.menus.progress.lock().unwrap().phase == crate::supcom::Phase::Installing {
                risks.push(n("Supreme Commander's look for the menus is being installed: closing waits a moment for that to finish."));
            } else {
                risks.push(n("Supreme Commander's look for the menus is still being made: closing stops it, and the menus stay as they were."));
            }
        }
        if self.pretend_at_risk && risks.is_empty() {
            risks.push(INSTALL_AT_RISK);
        }
        risks
    }

    /// END GAME's question: the game closed at once, or kept.
    fn end_game_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_end_game {
            return;
        }
        if !self.game.is_running() {
            self.confirm_end_game = false;
            return;
        }
        let mut end = false;
        let response = ta_ui::panel::modal(ctx, "launcher_end_game", ta_ui::panel::Panel::new("END THE GAME?").exit(ta_ui::panel::Exit::Close).width(440.0).accent(RED), true, |ui| {
            ui.add(egui::Label::new(RichText::new(ta_ui::i18n::t("The game is closed at once: anything not saved in it is lost. Use this when it has stopped responding.")).color(TEXT)).wrap());
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                if ui.add(widgets::ActionButton::danger("END GAME")).clicked() {
                    end = true;
                }
                if ui.add(widgets::ActionButton::secondary("KEEP PLAYING")).clicked() {
                    self.confirm_end_game = false;
                }
            });
        });
        if response.exit {
            self.confirm_end_game = false;
        }
        if end {
            self.confirm_end_game = false;
            self.ending_game = true;
            self.game.end();
            ctx.request_repaint();
        }
    }

    /// The question when the window is closed with work at risk: CLOSE ANYWAY or KEEP OPEN (as
    /// every question of the launcher's, what cannot be undone first, the way out last).
    fn close_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_close {
            return;
        }
        let risks = self.work_at_risk();
        if risks.is_empty() {
            // (Done meanwhile: nothing to ask any more, and the launcher closes, as asked.)
            self.confirm_close = false;
            self.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let mut close = false;
        let response = ta_ui::panel::modal(ctx, "launcher_close", ta_ui::panel::Panel::new("CLOSE THE LAUNCHER?").exit(ta_ui::panel::Exit::Close).width(440.0), true, |ui| {
            for risk in &risks {
                ui.add(egui::Label::new(RichText::new(ta_ui::i18n::t(risk)).color(TEXT)).wrap());
            }
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                if ui.add(widgets::ActionButton::danger("CLOSE ANYWAY")).clicked() {
                    close = true;
                }
                if ui.add(widgets::ActionButton::secondary("KEEP OPEN")).clicked() {
                    self.confirm_close = false;
                }
            });
        });
        if response.exit {
            self.confirm_close = false;
        }
        if close {
            self.close_anyway(ctx);
        }
    }

    /// CLOSE ANYWAY: the launcher closes; during a Supreme Commander import, once the maps made
    /// are installed (the one in hand left out), and during a map import once the map pack in hand
    /// is, the window answering meanwhile.
    /// Whether the launcher is closing: CLOSE ANYWAY said, waiting for an import to stop first.
    pub(crate) fn closing(&self) -> bool {
        self.close_confirmed || self.close_after_import
    }

    fn close_anyway(&mut self, ctx: &egui::Context) {
        self.confirm_close = false;
        // (The wizard's parts after the one in hand are left: none starts as the launcher closes.
        // Those not made are kept, to be offered again at the next start.)
        self.keep_wizard_pending();
        self.supcom.wizard.stop();
        // (Map imports not started are dropped; the one under way is waited for, below.)
        self.maps.drop_waiting();
        if self.supcom.importing() {
            self.supcom.abandon();
            self.supcom.factions.stop();
            self.supcom.music.stop();
            self.supcom.menus.stop();
            self.close_after_import = true;
            self.notify("Closing once the Supreme Commander maps made so far are installed.", AMBER);
        } else if self.supcom.menus.importing() {
            let installing = self.supcom.menus.progress.lock().unwrap().phase == crate::supcom::Phase::Installing;
            self.supcom.menus.stop();
            self.close_after_import = true;
            self.notify(if installing { ta_ui::i18n::n("Closing once Supreme Commander's look for the menus is installed.") } else { ta_ui::i18n::n("Closing once Supreme Commander's look for the menus has stopped.") }, AMBER);
        } else if self.supcom.music.importing() {
            let installing = self.supcom.music.progress.lock().unwrap().phase == crate::supcom::Phase::Installing;
            self.supcom.music.stop();
            self.close_after_import = true;
            self.notify(if installing { ta_ui::i18n::n("Closing once Supreme Commander's music is installed.") } else { ta_ui::i18n::n("Closing once Supreme Commander's music has stopped.") }, AMBER);
        } else if self.supcom.factions.importing() {
            let installing = self.supcom.factions.progress.lock().unwrap().phase == crate::supcom::Phase::Installing;
            self.supcom.factions.stop();
            self.close_after_import = true;
            self.notify(if installing { ta_ui::i18n::n("Closing once the Supreme Commander factions are installed.") } else { ta_ui::i18n::n("Closing once the Supreme Commander factions have stopped.") }, AMBER);
        } else if self.maps.importing() {
            // (It cannot be stopped half way: its pack is installed whole, or not at all.)
            self.close_after_import = true;
            self.notify("Closing once the maps being imported are installed.", AMBER);
        } else {
            self.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// A settings file that could not be read is copied aside as the defaults are first saved
    /// over it, and the footer's warning goes with that save (a commander's name is saved at
    /// once, so it was gone before it could be read): the player is told where the copy is, in a
    /// notice that stays until dismissed.
    fn tell_recovery(&mut self) {
        let Some(backup) = self.store.backup.clone() else { return };
        if self.backup_told.as_ref() == Some(&backup) { return; }
        self.notify(ta_ui::i18n::tf("Defaults are in use. The unreadable file was backed up to {path}.", &[("path", &backup.display())]), RED);
        self.backup_told = Some(backup);
    }

    /// The active commander has not finished a battle yet.
    pub(crate) fn newcomer(&self) -> bool {
        self.profiles.newcomer()
    }

    /// The active commander is known to have finished a battle.
    pub(crate) fn veteran(&self) -> bool {
        self.profiles.active.is_some() && self.profiles.newcomer_known() && !self.profiles.newcomer()
    }

    /// The active commander's name.
    pub(crate) fn commanders_name(&self) -> Option<&str> {
        self.profiles.active.as_ref().map(|profile| profile.name.as_str())
    }

    /// The mods that are on cannot be loaded together (one missing, one needing another that is
    /// off...): PLAY will not start the game with them. Said on the Play banner, the rail and the
    /// LOAD ORDER tab.
    pub(crate) fn load_order_broken(&self) -> bool {
        !self.config.mods.enabled.is_empty() && matches!(self.mods.resolution, modlist::Resolution::Err(_))
    }

    /// The Maps page on the map named `name` (the banner's), chosen once its maps are read: shown
    /// by a search for it, which brings it into sight whatever was chosen before.
    pub(crate) fn show_map(&mut self, name: &str) {
        self.open_page(Page::Maps);
        self.maps.query = name.to_string();
        self.map_wanted = Some(name.to_string());
    }

    /// The Maps page on the map named `name` (the map of the day), QUICK BATTLE's options open on
    /// it once its maps are read: the opponents chosen, and off to it.
    pub(crate) fn quick_battle_on(&mut self, name: &str) {
        self.open_page(Page::Maps);
        self.map_wanted = None;
        self.maps.want_battle(name);
    }

    /// The map asked for ([`Self::show_map`]) chosen, once the library has read its maps.
    fn choose_wanted_map(&mut self) {
        let Some(name) = &self.map_wanted else { return };
        if self.maps.loaded_for.is_none() || self.maps.busy() {
            return;
        }
        // (The copy the game plays first, where a mod's or a pack's has the same name.)
        let entries = &self.maps.catalogue.entries;
        let wanted = |entry: &&crate::maps::Entry| entry.stem.eq_ignore_ascii_case(name) || entry.title.eq_ignore_ascii_case(name);
        let found = entries.iter().filter(wanted).find(|entry| entry.active && !entry.shadowed).or_else(|| entries.iter().find(wanted));
        if let Some(key) = found.map(|entry| entry.key.clone()) {
            self.maps.selected = key.clone();
            self.maps.reveal(key);
        }
        self.map_wanted = None;
    }

    /// Asks for the campaign mission to play next (YOUR BATTLES' NEXT MISSION), from the active
    /// commander's career and campaign progress and the install's campaigns with the mods on: on
    /// a thread of its own, again only when these change ([`crate::battles::Battles::want_next_mission`]).
    pub(crate) fn want_next_mission(&mut self) {
        let store = self.profiles.store.clone();
        let id = self.profiles.active.as_ref().map(|p| p.id.clone());
        let install = self.detection.install().map(|i| i.root.clone());
        let mods = &self.mods;
        self.battles.want_next_mission(store.zip(id), install, &self.config.mods.enabled, || mods.mods.iter().map(|m| m.info.clone()).collect());
    }

    /// Shows `page`, catching up on what may have changed while it was away (mods dropped in
    /// a folder, skins, maps).
    pub(super) fn open_page(&mut self, page: Page) {
        if page == self.page {
            return;
        }
        self.page = page;
        if page == Page::Mods {
            // Pick up mods dropped into a folder while the launcher was open.
            self.discover_mods();
        }
        if page == Page::Skins {
            self.rescan_skins();
        }
        if page == Page::Maps {
            self.visit_maps();
        }
        if page == Page::Profile {
            self.refresh_profile();
        }
    }

    /// What a page's item in the rail flags, and why (its tooltip says): the game not found, or
    /// the last one gone wrong; a mod that is on with errors, else mods that cannot be loaded
    /// together, else updates waiting; the benchmark running.
    fn nav_badge(&self, page: Page) -> (Option<(String, egui::Color32)>, Option<String>) {
        use ta_ui::i18n::{t, tf};
        match page {
            Page::Play if self.detection.install().is_none() => (Some(("!".to_owned(), RED)), Some(t("Total Annihilation was not found").to_string())),
            Page::Play => match self.outcome() {
                Some(outcome) => (Some(("!".to_owned(), RED)), Some(t(outcome).to_string())),
                None => (None, None),
            },
            Page::Mods => {
                let broken = self.config.mods.enabled.iter().filter(|id| matches!(self.mod_validation.status(id), crate::validation::ValidationStatus::Ready(ta_data::validation::Status::Errors))).count();
                if broken > 0 {
                    return (Some(("!".to_owned(), RED)), Some(t("A mod that is on has errors: its MOD INFO lists them").to_string()));
                }
                // (A load order that does not resolve: PLAY will not start the game with it.)
                if self.load_order_broken() {
                    return (Some(("!".to_owned(), AMBER)), Some(t("The mods that are on cannot be loaded together: LOAD ORDER shows why").to_string()));
                }
                // (A hidden mod's update waits in HIDDEN, uncounted, as UPDATE ALL leaves it. The
                // Supreme Commander imports' mods made by an older converter count: they are made
                // again in their dialog.)
                let updates = self.mods.mods.iter()
                    .filter(|m| !self.config.mods.is_hidden(m.id()))
                    .filter(|m| crate::catalogue::get(m.id()).is_some_and(|entry| crate::mod_library::waiting_update(entry, self.mods.updatable_version(m.id()), self.config.mods.rolled_back.get(m.id())).is_some())
                        || self.supcom_update(m.id()).is_some())
                    .count();
                if updates > 0 {
                    (Some((updates.to_string(), AMBER)), Some(tf("Updates waiting: {n}", &[("n", &updates)])))
                } else {
                    (None, None)
                }
            }
            Page::Benchmark if self.benchmarks.running.is_some() => (Some(("●".to_owned(), AMBER)), Some(t("The benchmark is running").to_string())),
            _ => (None, None),
        }
    }

    /// The Play banner's map (asked for while the page shows; where it can only be shown flat, only when
    /// the player has no photo of their own, looked for first), then the pictures of the maps under the
    /// Play button; taken in once made.
    fn banner_picture(&mut self, ctx: &egui::Context) {
        if self.hero.poll(ctx) | self.day.poll(ctx) | self.way.poll(ctx) {
            ctx.request_repaint();
        }
        self.debriefs.poll(ctx);
        self.look_at_battles(None);
        self.rest_the_land(ctx);
        let flat = self.reliefs.refused();
        if self.page != Page::Play || flat && self.battles.loading() {
            return;
        }
        self.posters.poll(ctx);
        let (cache, today) = (crate::library::cache_dir(&self.store.dir(), "banner"), crate::hero::today());
        let root = self.detection.install().map(|install| install.root.clone());
        let newcomer = self.newcomer();
        if !flat || self.battles.backdrop.is_none() {
            // (The battle just told of, whatever the newest record is titled: a mission's names no map.)
            // (Fought a moment ago, with the mods that are on.)
            let told = self.debriefs.shown().map(|debrief| debrief.battle.context.map.clone()).filter(|map| !map.is_empty()).map(|map| self.field_now(map));
            let newest = [&self.battles.save, &self.battles.replay].into_iter().flatten().max_by_key(|record| record.when);
            let field = told.or_else(|| self.field_of(newest?));
            // (A newcomer's map of the day is another: it is known in a moment which it is.)
            if field.is_none() && !self.profiles.newcomer_known() { return; }
            self.hero.want(root.as_deref(), field.as_ref(), &self.mods, cache.clone(), today, newcomer);
        }
        // (One after the other: the banner's is what the eye goes to.)
        self.day.want(root.as_deref(), self.hero.shown.as_ref(), (!self.hero.loading()).then(|| cache.clone()), today, newcomer);
        if !self.hero.loading() {
            let mut maps = self.way_maps();
            // (Where there are no reliefs the wall of battles has its lands from above as well.)
            if flat {
                maps.extend(self.wall_maps());
                maps.sort_unstable_by(|a, b| a.map.cmp(&b.map));
                maps.dedup_by(|a, b| a.map == b.map);
            }
            self.way.want_fields(root.as_deref(), &maps, Some(&self.mods), cache);
        }
        self.want_battlefields(ctx, root.as_deref());
    }

    /// Work under way whose progress moves on screen: a download, an install, an import, a
    /// check, the game starting. (The idle animations never settle meanwhile.)
    fn working(&self) -> bool {
        self.installer.moving() || !self.drops.is_empty() || self.maps.busy() || self.skins.busy() || self.mod_validation.busy() || self.launching.is_some()
            || self.supcom.any_importing()
            || self.download.as_ref().is_some_and(|download| matches!(download.step, Step::Downloading { .. } | Step::Checking))
    }

    /// The logo is the website's link: a click (or Enter, with the keys on it) opens
    /// ta-reborn.com in the browser, as the launcher opens every link.
    fn website_link(&mut self, response: egui::Response) {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, ta_ui::i18n::t("TA Reborn's website")));
        let response = response.hover_tip(ta_ui::i18n::t("Visit ta-reborn.com, TA Reborn's website, in your browser")).on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            ta_ui::sound::play(&response.ctx, ta_ui::sound::UiSound::Button);
            self.actions.push(Action::OpenUrl(WEBSITE_URL.into()));
        }
    }

    fn compact_status(&mut self, ui: &mut Ui) { self.footer(ui, true); }

    /// The footer's word on the settings: saving, just saved, could not save, unreadable;
    /// nothing otherwise (they save by themselves, as the Settings page says).
    fn save_status_label(&self) -> Option<(&'static str, Color32)> {
        use ta_ui::i18n::n;
        match &self.store.status {
            SaveStatus::Failed(_) => Some((n("COULD NOT SAVE SETTINGS"), RED)),
            SaveStatus::Pending => Some((n("SAVING CHANGES…"), AMBER)),
            SaveStatus::Saved(at) if at.elapsed() < SAVED_SHOWN => Some((n("ALL CHANGES SAVED"), GREEN)),
            SaveStatus::Unchanged | SaveStatus::Saved(_) if self.store.load_error.is_some() => Some((n("SETTINGS FILE UNREADABLE — DEFAULTS IN USE"), AMBER)),
            SaveStatus::Unchanged | SaveStatus::Saved(_) => None,
        }
    }

    fn save_status_ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            self.shortcuts_button(ui);
            // (What the focused control is for, keys or a pad in use: the rest of the row, less
            // what the settings' word takes when there is one; never wrapped under it.)
            let room = ui.available_size_before_wrap().x * if self.save_status_label().is_some() { 0.55 } else { 1.0 } - 8.0;
            self.focus_hint_ui(ui, room);
            self.save_word_ui(ui);
        });
    }

    /// The footer's word on the settings, where there is one.
    fn save_word_ui(&mut self, ui: &mut Ui) {
        use ta_ui::i18n::t;
        // ("Saved" goes again after a moment. The clock is read once: read again, it may have
        // passed the moment, and a duration cannot go below nothing.)
        if let SaveStatus::Saved(at) = &self.store.status && let Some(left) = saved_left(*at) {
            ui.ctx().request_repaint_after(left);
        }
        let Some((label, color)) = self.save_status_label() else { return };
        let mark = match &self.store.status {
            SaveStatus::Failed(_) => '×', SaveStatus::Saved(_) if self.store.load_error.is_none() => '✓',
            SaveStatus::Unchanged | SaveStatus::Saved(_) if self.store.load_error.is_some() => '!', _ => '●',
        };
        let response = widgets::status_label(ui, t(label), color, mark);
        if let SaveStatus::Failed(error) = &self.store.status {
            response.hover_tip(error);
            // (An id of its own: what the control with the focus is for stands before it, and goes as it takes that.)
            let retry = ui.scope_builder(UiBuilder::new().id(egui::Id::new("launcher_save_retry")), |ui| ui.link(t("Retry"))).inner;
            if retry.clicked() { self.push(Action::RetrySave); }
        }
    }

    /// How wide that word is, its Retry with it; 0 where there is none.
    fn save_word_width(&self, ui: &Ui) -> f32 {
        let retry = if matches!(self.store.status, SaveStatus::Failed(_)) { 56.0 } else { 0.0 };
        self.save_status_label().map_or(0.0, |(label, _)| 17.0 + widgets::galley(ui, RichText::new(ta_ui::i18n::t(label)).font(strong(10.0))).size().x + retry)
    }

    /// The footer's row while something is under way, in `room`: its chip `from` there on, beside the
    /// rail, where the tray it opens comes up. Before it the F1 key, with the settings' word where that
    /// fits; after it the other chips, that word where it did not, and what the control with the focus
    /// is for. The chip leaves them their room.
    fn footer_under_way(&mut self, ui: &mut Ui, room: Rect, from: f32) {
        let row = |ui: &mut Ui, rect: Rect| {
            let mut row = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
            row.set_clip_rect(row.clip_rect().intersect(rect.expand2(vec2(6.0, 12.0))));
            row
        };
        let mut before = row(ui, Rect::from_min_max(room.min, pos2(from - 10.0, room.max.y)));
        self.shortcuts_button(&mut before);
        let word = self.save_word_width(ui);
        let fits = word <= before.available_width();
        if fits { self.save_word_ui(&mut before); }
        let mut chips = row(ui, Rect::from_min_max(pos2(from, room.min.y), pos2(room.max.x - if fits { 0.0 } else { word + 12.0 }, room.max.y)));
        chips.spacing_mut().item_spacing.x = 8.0;
        let others = self.chips_width(ui);
        let most = chips.available_width() - if others > 0.0 { others + 8.0 } else { 0.0 };
        self.tray_chip(&mut chips, most);
        self.activity_chips(&mut chips);
        let mut after = row(ui, Rect::from_min_max(pos2(chips.min_rect().right() + 12.0, room.min.y), room.max));
        if !fits { self.save_word_ui(&mut after); }
        let left = after.available_width() - 8.0;
        self.focus_hint_ui(&mut after, left);
    }

    /// One row at every width: a small window (or a large INTERFACE SCALE) has no height for more. The
    /// owners' line gives way there while the rest of the row needs its room (it stands on About as well).
    fn footer(&mut self, ui: &mut Ui, compact: bool) {
        use ta_ui::i18n::t;
        let narrow = ui.available_width() < 700.0;
        let available = (ui.available_width() - 40.0).max(1.0);
        let copyright = widgets::wrapped_galley(ui, RichText::new(t("Total Annihilation is © its respective owners.")).font(body(10.0)),
            if narrow { available } else { available * 0.48 });
        let status_words = |width: f32| widgets::wrapped_galley(ui, RichText::new(self.save_status_label().map_or(String::new(), |(label, _)| t(label).to_string())).font(strong(10.0)), width.max(1.0));
        // (F1's key and the status' mark stand before its words, Retry after those of a save that failed: what is
        // going on has the room they leave.)
        const MARKS: f32 = 56.0;
        let said = MARKS + status_words(f32::INFINITY).size().x + if matches!(self.store.status, SaveStatus::Failed(_)) { 56.0 } else { 0.0 };
        let loads = self.has_loads();
        let chips = if narrow { (self.chips_width(ui) + self.tray_chip_width(ui)).min(available - said - 24.0) } else { 0.0 };
        let chips = if chips > 0.0 { chips + 20.0 } else { 0.0 };
        // (The keys in use, what they are on is told there: `focus_hint_ui`.)
        let owners = !narrow || (!crate::pad::keys_in_use(ui.ctx()) && said + chips + 24.0 + copyright.size().x <= available);
        let status = status_words(if narrow { available - MARKS - chips - if owners { copyright.size().x + 20.0 } else { 0.0 } } else { available * 0.52 - 96.0 });
        let height = (if owners { copyright.size().y } else { 0.0 }.max(status.size().y) + 28.0).max(44.0);
        let rail = if compact { COMPACT_NAV_WIDTH } else { NAV_WIDTH };
        let pipe = egui::Panel::bottom("launcher_footer").exact_size(height).resizable(false).show_separator_line(false)
            .frame(Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 4 })).show(ui, |ui| {
                let rect = ui.max_rect().expand2(vec2(16.0, 0.0)).with_min_y(ui.max_rect().min.y - 12.0);
                ui.painter().add(metal::backdrop(ui.ctx(), rect, BG_DEEP));
                let y = rect.min.y + FRAME_PIPE_AT;
                ui.painter().add(metal::pipe(pos2(rect.min.x, y), pos2(rect.max.x, y), FRAME_PIPE));
                // (The footer's words sit just under its pipe: nothing may hang down to them.)
                ta_ui::seasonal::trim(ui.painter(), rect.min.x, rect.max.x, y - FRAME_PIPE * 0.5, FRAME_PIPE, 2.0);
                ui.painter().add(metal::joint(pos2(rect.min.x + rail - FRAME_PIPE_AT, y), FRAME_PIPE + 6.0));
                // Fixed child rectangles keep the copyright anchored to the window edge; the
                // save status at the left, and what is going on (the activities' chips) in the
                // room between them.
                let bounds = ui.available_rect_before_wrap();
                let split = bounds.right() - if owners { copyright.size().x + 8.0 } else { -16.0 };
                let split = if narrow { split } else { split.max(bounds.left() + bounds.width() * 0.52) };
                let right = Rect::from_min_max(pos2(split, bounds.top()), bounds.max);
                if loads {
                    self.footer_under_way(ui, Rect::from_min_max(bounds.min, pos2(split - 16.0, bounds.bottom())), rect.min.x + rail + TRAY_IN);
                } else {
                    let left = Rect::from_min_max(bounds.min, pos2(split - 16.0 - chips, bounds.bottom()));
                    let mut status = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::top_down(Align::Min)));
                    self.save_status_ui(&mut status);
                    let used = status.min_rect().right();
                    let activities = Rect::from_min_max(pos2(used + 20.0, bounds.top()), pos2(split - 16.0, bounds.bottom()));
                    if activities.width() >= 80.0 {
                        let mut chips = ui.new_child(UiBuilder::new().max_rect(activities).layout(Layout::left_to_right(Align::Center)));
                        chips.set_clip_rect(chips.clip_rect().intersect(activities));
                        self.activity_chips(&mut chips);
                    }
                }
                if owners {
                    let mut copyright = ui.new_child(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)));
                    copyright.add(egui::Label::new(RichText::new(t("Total Annihilation is © its respective owners.")).font(body(10.0)).color(STEEL)).wrap());
                }
                pos2(rect.min.x, y - FRAME_PIPE * 0.5)
            }).inner;
        // (After the footer's own controls, so that Tab goes from the chip on into its tray.)
        let ctx = ui.ctx().clone();
        self.tray_ui(&ctx, pipe.x + rail + TRAY_IN, pipe.y);
    }

    fn header(&mut self, ui: &mut Ui) {
        egui::Panel::top("header")
            .exact_size(84.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                // Dark plates, the pipe along the bottom meeting the rail's at a joint.
                painter.add(metal::backdrop(ui.ctx(), rect, BG_DEEP));
                let y = rect.max.y - FRAME_PIPE_AT;
                painter.add(metal::pipe(pos2(rect.min.x, y), pos2(rect.max.x, y), FRAME_PIPE));
                painter.add(metal::joint(pos2(rect.min.x + NAV_WIDTH - FRAME_PIPE_AT, y), FRAME_PIPE + 6.0));
                // (The header sits above the pipe: centred in what is left.)
                let band = Rect::from_min_max(rect.min, pos2(rect.max.x, y - FRAME_PIPE));
                let emblem = Rect::from_center_size(pos2(rect.min.x + 46.0, band.center().y), vec2(48.0, 48.0));
                let title = widgets::galley(ui, RichText::new("TA REBORN").font(display(31.0)).extra_letter_spacing(ta_ui::i18n::tracking(2.6)));
                let subtitle = |text: String| widgets::galley(ui, RichText::new(text).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(3.0)));
                let version = subtitle(ta_ui::i18n::tf("COMMAND LAUNCHER  ·  v{version}", &[("version", &env!("CARGO_PKG_VERSION"))]));
                // (Under the pointer the subtitle says where the logo leads, an arrow out after it.)
                let address = subtitle(WEBSITE_LABEL.to_string());
                let x = rect.min.x + 86.0;
                let top = band.center().y - (title.size().y + version.size().y - 2.0) / 2.0;
                let title_height = title.size().y;
                let words = Rect::from_min_size(pos2(x, top), vec2(title.size().x.max(version.size().x).max(address.size().x + 16.0), title_height + version.size().y - 2.0));
                let logo_bounds = emblem.union(words);
                // The emblem and the name are the website's link: they warm to brass under the
                // pointer (or with the keys), the emblem in a glow of its own.
                let logo = ui.interact(logo_bounds, ui.id().with("project_logo"), egui::Sense::click());
                let hot = link_heat(ui, &logo);
                let painter = ui.painter();
                if hot > 0.0 {
                    widgets::soft_glow(painter, emblem.center(), 18.0, 36.0, AMBER.gamma_multiply(0.22 * hot));
                }
                widgets::paint_emblem(painter, emblem);
                ta_ui::seasonal::logo(painter, emblem);
                // (The header ends 3.5 points under its pipe: what hangs from it stays inside.)
                ta_ui::seasonal::trim(painter, rect.min.x, rect.max.x, y - FRAME_PIPE * 0.5, FRAME_PIPE, 3.0);
                metal::embossed(painter, pos2(x, top), title, TEXT_BRIGHT.lerp_to_gamma(AMBER_BRIGHT, hot));
                let below = pos2(x + 1.0, top + title_height - 2.0);
                if hot < 1.0 {
                    painter.galley_with_override_text_color(below, version, STEEL.gamma_multiply(1.0 - hot));
                }
                if hot > 0.0 {
                    let (cap_top, cap_bottom) = metal::cap_band(&address);
                    let arrow = pos2(below.x + address.size().x + 10.0, below.y + (cap_top + cap_bottom) / 2.0);
                    painter.galley_with_override_text_color(below, address, AMBER.gamma_multiply(hot));
                    out_arrow(painter, arrow, 3.6, AMBER.gamma_multiply(hot));
                }
                widgets::focus_ring(ui, &logo, logo_bounds.expand(3.0));
                self.website_link(logo);

                // The profile control as wide as its name and rank want, in the room between the
                // logo and the music's control (and the box's glass beside that): 264 points at least.
                let room = band.max.x - 24.0 - (logo_bounds.max.x + 32.0) - (84.0 + 16.0) - (40.0 + 12.0);
                let width = self.profile_widget_width(ui).clamp(264.0, room.clamp(264.0, 440.0));
                let profile_rect = Rect::from_min_max(pos2(band.max.x - 24.0 - width, band.center().y - 26.0), pos2(band.max.x - 24.0, band.center().y + 26.0));
                let mut profile = ui.new_child(UiBuilder::new().max_rect(profile_rect).layout(Layout::top_down(Align::Min)));
                self.profile_widget(&mut profile);
                // The music, a click away.
                let music = Rect::from_min_max(pos2(profile_rect.min.x - 16.0 - 84.0, band.center().y - 20.0), pos2(profile_rect.min.x - 16.0, band.center().y + 20.0));
                self.music_switch(ui, music);
                // The box for everything, in the room that is left.
                let right = music.min.x - 12.0;
                let width = Self::finder_plate_width(right - (logo_bounds.max.x + 32.0), music.height());
                self.finder_plate(ui, Rect::from_min_max(pos2(right - width, music.min.y), pos2(right, music.max.y)));
            });
    }

    /// Whether the player's copy of the game has music for the launcher to play.
    pub(crate) fn has_music(&self) -> bool {
        self.sounds.has_music()
    }

    /// The header's music control at `rect`, doing what it is asked.
    fn music_switch(&mut self, ui: &mut Ui, rect: Rect) {
        let playing = self.sounds.now_playing().map(str::to_string);
        let (on, available) = (self.config.audio.launcher_music, self.sounds.has_music());
        match self.music_control.show(ui, rect, on, playing.as_deref(), &mut self.config.audio.launcher_music_volume, available) {
            Some(crate::music_control::MusicAction::Toggle) => self.config.audio.launcher_music = !on,
            Some(crate::music_control::MusicAction::Skip) => self.sounds.skip_track(),
            None => {}
        }
    }

    fn nav(&mut self, ui: &mut Ui) {
        egui::Panel::left("nav")
            .exact_size(NAV_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().add(metal::backdrop(ui.ctx(), rect, BG_DEEP));
                let x = rect.max.x - FRAME_PIPE_AT;
                ui.painter().add(metal::pipe(pos2(x, rect.min.y), pos2(x, rect.max.y), FRAME_PIPE));
                // (The items stop short of the pipe.)
                let inside = Rect::from_min_max(rect.min, pos2(rect.max.x - 2.0 * FRAME_PIPE_AT - 2.0, rect.max.y));
                let missing = self.detection.install().is_none();
                // One unified launch control includes readiness on every page: PLAY at the foot of
                // the rail (on every page but Play's own, whose banner has it), laid out first, the
                // pages in the room above it. They never go under it, however short the window.
                let mut room = inside;
                if self.page != Page::Play && !missing {
                    let mut foot = ui.new_child(UiBuilder::new().id(egui::Id::new("launcher_rail_play")).max_rect(inside).layout(Layout::bottom_up(Align::Min)));
                    foot.add_space(space::L);
                    let play = Frame::NONE.inner_margin(Margin { left: 16, right: 12, top: 0, bottom: 14 }).show(&mut foot, |ui| {
                        let running = self.game_running();
                        // (Mods that cannot be loaded together, as the Play banner says.)
                        let broken = !running && self.load_order_broken();
                        let state = if running { widgets::PlayState::Running } else if broken { widgets::PlayState::Attention(ta_ui::i18n::n("CHECK THE LOAD ORDER")) }
                            else { self.outcome().map_or(widgets::PlayState::Ready, widgets::PlayState::Attention) };
                        let button = widgets::play_button_width(ui, state, ui.available_width());
                        // (While the game runs, it says so, as the compact header's does.)
                        let tip = if running { "The game is running" } else if broken { "The mods that are on cannot be loaded together: LOAD ORDER shows why" } else { "Start the game" };
                        if button.hover_tip(ta_ui::i18n::t(tip)).clicked() {
                            self.actions.push(Action::Play);
                        }
                    });
                    room.max.y = (play.response.rect.min.y - space::S).max(room.min.y);
                }
                // The pages as tall as that room leaves them: 46 points, less in a short window (the
                // space over them going first), 32 at the least; shorter still, the rail scrolls.
                const SPACING: f32 = 2.0;
                const SEAM: f32 = 9.0;
                const SMALLEST: f32 = 32.0;
                let (count, groups) = (PAGES.len() as f32, PAGES.iter().filter(|&&page| starts_group(page)).count() as f32);
                let fixed = groups * (SEAM + SPACING) + count * SPACING;
                let roomy = (room.height() - space::XL - fixed) / count >= widgets::NAV_ITEM_HEIGHT;
                let top = if roomy { space::XL } else { space::S };
                let height = ((room.height() - top - fixed) / count).clamp(SMALLEST, widgets::NAV_ITEM_HEIGHT);
                let scroll = top + fixed + count * height > room.height() + 0.5;
                // (By a name of their own: whether PLAY stands under them or not, a page's item is the same one, and
                // keeps the keys that opened it.)
                let ui = &mut ui.new_child(UiBuilder::new().id(egui::Id::new("launcher_rail_pages")).max_rect(room).layout(Layout::top_down(Align::Min)));
                ui.set_clip_rect(ui.clip_rect().intersect(room));
                if roomy {
                    ta_ui::seasonal::navigation(ui.painter(), Rect::from_min_size(room.min + vec2(0.0, 6.0), vec2(room.width(), space::XL)));
                }
                ui.add_space(top);
                ui.spacing_mut().item_spacing.y = SPACING;
                let mut pages = |ui: &mut Ui| {
                    let mut shown_at = None;
                    for page in PAGES {
                        if starts_group(page) {
                            // (A seam between the groups.)
                            let (seam, _) = ui.allocate_exact_size(vec2(ui.available_width(), SEAM), egui::Sense::hover());
                            ui.painter().hline(seam.x_range().shrink(18.0), seam.center().y, egui::Stroke::new(1.0, LINE));
                        }
                        let (badge, why) = self.nav_badge(page);
                        let shortcut = polish::page_shortcut(ui.ctx(), page);
                        let hint = match why { Some(why) => format!("{shortcut} · {why}"), None => shortcut };
                        let item = widgets::nav_item_hinted(ui, page_icon(page), page_label(page), badge, self.page == page, height, Some(&hint));
                        if self.page == page {
                            shown_at = Some(item.rect);
                            // (Where a pad's first move puts the focus, when the page has no main
                            // action of its own.)
                            crate::pad::page_anchor(ui.ctx(), item.id);
                        }
                        if item.clicked() {
                            self.open_page(page);
                        }
                    }
                    if let Some(at) = shown_at {
                        widgets::nav_marker(ui, "pages", at);
                    }
                };
                if scroll {
                    ScrollArea::vertical().id_salt("nav_pages").auto_shrink([false, false]).show(ui, |ui| pages(ui));
                } else {
                    pages(ui);
                }
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) { self.footer(ui, false); }

    fn central(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter().add(metal::backdrop(ui.ctx(), rect, BG));
            ta_ui::seasonal::background(ui.painter(), rect);
            // The header, the rail and the footer stand over the page: their shadows fall on it.
            widgets::gradient_v(ui.painter(), Rect::from_min_size(rect.min, vec2(rect.width(), 20.0)), Color32::from_black_alpha(120), Color32::TRANSPARENT);
            widgets::gradient_h(ui.painter(), Rect::from_min_size(rect.min, vec2(16.0, rect.height())), Color32::from_black_alpha(100), Color32::TRANSPARENT);
            widgets::gradient_v(ui.painter(), Rect::from_min_max(pos2(rect.min.x, rect.max.y - 12.0), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(90));
            let compact = compact_layout(ui.ctx().content_rect().size());
            // A new page fades in as it rises from below (further down the rail than the page
            // before) or settles from above (further up), on every page alike.
            let now = ui.input(|i| i.time);
            if self.shown_page != self.page {
                let place = |page: Page| PAGES.iter().position(|&p| p == page).unwrap_or(0);
                self.page_from = if place(self.page) >= place(self.shown_page) { 1.0 } else { -1.0 };
                if self.shown_page == Page::Play {
                    self.debriefs.leave();
                    self.start.leave();
                }
                if matches!(self.shown_page, Page::Profile | Page::Benchmark | Page::About) { self.foundry.rest(); }
                if self.shown_page == Page::Benchmark { self.benchmarks.rest(); }
                self.shown_page = self.page;
                self.page_since = now;
            }
            let t = if ta_ui::motion::reduced(ui.ctx()) { 1.0 } else { ((now - self.page_since) / PAGE_TIME).clamp(0.0, 1.0) as f32 };
            if t < 1.0 {
                ui.ctx().request_repaint();
            }
            let eased = egui::emath::easing::cubic_out(t);
            let entrance = egui::emath::TSTransform::from_translation(vec2(0.0, PAGE_RISE * self.page_from * (1.0 - eased)));
            // (Faint at once, never a blank frame between two pages.)
            let eased = 0.2 + 0.8 * eased;
            if matches!(self.page, Page::Skins | Page::Maps | Page::Mods | Page::Profile) {
                let bounds = page_bounds(self.page, rect, compact);
                let mut page = ui.new_child(UiBuilder::new().max_rect(bounds).layout(Layout::top_down(Align::Min)));
                page.set_clip_rect(page.clip_rect().intersect(bounds));
                page.multiply_opacity(eased);
                // At large interface scales, a library's toolbar can consume the
                // entire viewport. Give its inner panes finite working room and
                // let the whole page scroll instead of clipping them out forever.
                let page_id = self.page;
                let offset = self.capture_scroll;
                // (528: a window under 704 points tall at the default scale, the page's margins
                // counted. The load order says what it needs itself: its list is one to scroll; so do the
                // libraries, whose heads take one row or two, and a notice or none.)
                const MIN_LIBRARY_HEIGHT: f32 = 528.0;
                // (The Profile page keeps its tabs in sight, and the tools of a list with them, as long as there
                // is the room for two rows of it under them.)
                const MIN_RECORD_HEIGHT: f32 = 320.0;
                let least = match page_id {
                    Page::Mods if self.mods_tab == ModsTab::LoadOrder => self.mod_library.order.least,
                    Page::Skins if self.skins.editor.is_some() => MIN_LIBRARY_HEIGHT,
                    Page::Mods | Page::Maps | Page::Skins => crate::library::needed(ui.ctx(), page_id),
                    Page::Profile => MIN_RECORD_HEIGHT,
                    _ => MIN_LIBRARY_HEIGHT,
                };
                // (Shorter, it runs on at its own height, its tabs' lists in the page's scroll rather than in
                // short scrolls of their own.)
                let natural = page_id == Page::Profile && bounds.height() < least;
                self.profiles.natural = natural;
                let mut draw = |ui: &mut Ui| match page_id {
                    Page::Maps => self.maps_page(ui),
                    Page::Mods => self.mods_page(ui),
                    Page::Profile => self.profile_page(ui),
                    _ => self.skins_page(ui),
                };
                if bounds.height() < least {
                    let mut area = ScrollArea::vertical().id_salt(("launcher_library_page", page_id))
                        .max_height(bounds.height()).auto_shrink([false, false]);
                    if let Some(offset) = offset { area = area.vertical_scroll_offset(offset); }
                    ta_ui::scroll::show(&mut page, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
                        arriving(ui, entrance, |ui| {
                            if natural { draw(ui); } else {
                                ui.allocate_ui_with_layout(vec2(ui.available_width(), least), Layout::top_down(Align::Min), &mut draw);
                            }
                        });
                    });
                } else {
                    arriving(&mut page, entrance, |ui| draw(ui));
                }
                self.paint_notice(ui);
                self.paint_launch(ui, rect);
                return;
            }
            let mut scroll_area = ScrollArea::vertical().id_salt(("launcher_page", self.page)).auto_shrink([false, false]);
            if std::mem::take(&mut self.reset_activity_scroll) {
                scroll_area = scroll_area.vertical_scroll_offset(0.0);
            } else if let Some(offset) = self.capture_scroll {
                scroll_area = scroll_area.vertical_scroll_offset(offset);
            }
            ta_ui::scroll::show(ui, scroll_area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
                // A centred column, the page's margin from the frame, at most the page's width wide.
                let width = ui.available_width();
                let margin = page_margin(compact);
                let column = (width - 2.0 * margin).clamp(200.0, content_width(self.page));
                ui.add_space(margin);
                ui.horizontal(|ui| {
                    ui.add_space(((width - column) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(column);
                        ui.multiply_opacity(eased);
                        arriving(ui, entrance, |ui| match self.page {
                            Page::Play => self.play_page(ui),
                            Page::Mods => self.mods_page(ui),
                            Page::Maps => self.maps_page(ui),
                            Page::Skins => self.skins_page(ui),
                            Page::Profile => self.profile_page(ui),
                            Page::Settings => self.settings_page(ui),
                            Page::Benchmark => self.benchmark_page(ui),
                            Page::About => self.about_page(ui),
                        });
                    });
                });
                ui.add_space(margin);
            });
            self.paint_notice(ui);
            self.paint_launch(ui, rect);
        });
    }

    /// The game has started: the window goes down to the taskbar, or closes, as the player has it
    /// (after the deployment's moment on screen: behind the game's own window).
    fn give_way_to_the_game(&mut self, ctx: &egui::Context) {
        if let Some(then) = self.after_launch
            && self.launching.is_none()
        {
            self.after_launch = None;
            match then {
                ta_config::OnPlay::Close if self.game_running() && self.work_at_risk().is_empty() => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                ta_config::OnPlay::Close | ta_config::OnPlay::Minimise if self.game_running() => {
                    self.minimised_for_game = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                _ => {}
            }
        }
    }

    /// The Play button was pressed: the battle station powers up (a lamp, the words, a brass
    /// bar filling) while the game starts, until its window has come in front of this one: ended
    /// before, it left the page as if nothing had been pressed.
    fn paint_launch(&mut self, ui: &mut Ui, area: Rect) {
        let Some(since) = self.launching else { return };
        let now = ui.input(|i| i.time);
        let t = (now - since) as f32;
        // (At the least, and at the most: a game slow to open its window, or that opened it behind.)
        const LENGTH: f32 = 1.8;
        const LONGEST: f32 = 10.0;
        // (On the Play page the banner tells of it, with its land: the night comes down on it, and the
        // armies' light goes out over it.)
        let told = self.page == Page::Play && self.land_tells();
        // (The page under the plate is not clicked through it; after its moment, a click puts it away.)
        let clicked = !told && ui.interact(area, ui.id().with("deploying"), egui::Sense::CLICK | egui::Sense::DRAG).clicked() && t > LENGTH;
        if self.launch_ends.is_none() && (clicked || self.film.is_some() || ui.input(|i| i.viewport().focused) != Some(true)) {
            self.launch_ends = Some((since + f64::from(LENGTH)).max(now + 0.3));
        }
        let left = (self.launch_ends.unwrap_or(since + f64::from(LONGEST)) - now) as f32;
        if left <= 0.0 || (!self.game.is_running() && self.film.is_none()) {
            self.launching = None;
            return;
        }
        let still = ta_ui::motion::still(ui.ctx());
        if still {
            ui.ctx().request_repaint_after(Duration::from_secs_f32(left));
        } else if t < LENGTH || left < 0.3 {
            ui.ctx().request_repaint();
        } else {
            // (Standing: only the bar moves.)
            ta_ui::motion::next_frame(ui.ctx(), Duration::from_millis(33));
        }
        if told {
            return;
        }
        let fade = if still { 1.0 } else { (t / 0.2).min(1.0).min(left / 0.3) };
        // A plated band across the page, opening from its middle line (at once when still), the
        // emblem beside the words, a scan crossing it once.
        let open = if still { 1.0 } else { egui::emath::easing::cubic_out((t / 0.32).min(1.0)) * (left / 0.3).min(1.0) };
        let painter = ui.painter();
        painter.rect_filled(area, CornerRadius::ZERO, Color32::from_black_alpha((215.0 * fade) as u8));
        let c = area.center();
        let room = (area.width() - 48.0).max(1.0);
        let title = widgets::wrapped_galley(ui, RichText::new(ta_ui::i18n::t("DEPLOYING COMMANDER")).font(display(34.0)).color(TEXT_BRIGHT).extra_letter_spacing(ta_ui::i18n::tracking(2.0)), (room - 90.0).max(1.0));
        let sub = widgets::wrapped_galley(ui, RichText::new(ta_ui::i18n::t("TA REBORN IS STARTING")).font(strong(12.5)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(2.4)), (room - 90.0).max(1.0));
        let words = vec2(title.size().x.max(sub.size().x).max(240.0), title.size().y + 6.0 + sub.size().y + 22.0 + 10.0);
        let band = Rect::from_center_size(c, vec2(area.width(), (words.y + 56.0) * open));
        let ui_painter = ui.painter();
        ui_painter.add(egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha((170.0 * fade) as u8) }.as_shape(band, CornerRadius::ZERO));
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(band));
        painter.add(metal::plate(ui.ctx(), band, PANEL));
        for y in [band.min.y, band.max.y] {
            ui_painter.hline(band.x_range(), y, egui::Stroke::new(2.0, AMBER_DIM.gamma_multiply(fade)));
        }
        let content = fade * ((open - 0.5) / 0.5).clamp(0.0, 1.0);
        // (The scan: across the band in a second, its afterglow behind it, and gone.)
        let x = band.min.x + band.width() * ((t - 0.15) / 1.1).max(0.0);
        if !still && open > 0.05 && x - 180.0 < band.max.x {
            let trail = Rect::from_min_max(pos2(x - 180.0, band.min.y), pos2(x, band.max.y));
            painter.add(metal::hgrad(trail, Color32::TRANSPARENT, GREEN.gamma_multiply(0.12 * fade)));
            painter.vline(x, band.y_range(), egui::Stroke::new(1.5, GREEN.gamma_multiply(0.43 * fade)));
        }
        let emblem = 64.0;
        let left = c.x - (emblem + 22.0 + words.x) / 2.0;
        let top = c.y - words.y / 2.0;
        let emblem_rect = Rect::from_center_size(pos2(left + emblem / 2.0, c.y), vec2(emblem, emblem));
        let mut faded = painter.clone();
        faded.set_opacity(content);
        widgets::paint_emblem(&faded, emblem_rect);
        let lamp = if still || t > LENGTH || self.config.gameplay.reduced_flashes { 1.0 } else { 0.5 + 0.5 * (t * 14.0).sin().abs() };
        let x = emblem_rect.max.x + 22.0;
        faded.add(metal::lamp(pos2(emblem_rect.max.x - 4.0, emblem_rect.max.y - 4.0), 5.0, GREEN, lamp));
        metal::embossed(&faded, pos2(x, top), title.clone(), TEXT_BRIGHT);
        faded.galley(pos2(x + 1.0, top + title.size().y + 6.0), sub.clone(), STEEL);
        let bar = Rect::from_min_size(pos2(x + 1.0, top + words.y - 10.0), vec2(words.x.min(360.0), 10.0));
        let mut progress_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar));
        progress_ui.set_clip_rect(progress_ui.clip_rect().intersect(band));
        progress_ui.set_opacity(content);
        ta_ui::progress::paint(&progress_ui, bar, None, true);
    }

    /// The notices at the foot of the window: the first given, and while those shown are errors
    /// (which stay until they are dismissed) the next as well, over them: a notice given after an
    /// error is not held back behind it. They stand over the footer's right end, where the status
    /// line says less than they do, rather than over the page: one line of notice covers the page
    /// by a few points, where it hid its last row before (each in a layer of its own, above the
    /// page and the frame, under the dialogs). Each is told to screen readers as it comes (a live
    /// region; an error, an alert).
    fn paint_notice(&mut self, ui: &mut Ui) {
        if self.notice.is_none() && self.notices.is_empty() {
            return;
        }
        let now = ui.input(|i| i.time);
        let mut list: Vec<Notice> = self.notice.take().into_iter().chain(self.notices.drain(..)).collect();
        // (Each sounds as it first shows; but for errors, each goes after its time, the next after.)
        let mut index = 0;
        while index < notices_shown(&list) {
            let notice = &mut list[index];
            if notice.since.is_none() {
                let sound = match notice.color {
                    RED => Some(ta_ui::sound::UiSound::Refuse),
                    GREEN => Some(ta_ui::sound::UiSound::Done),
                    AMBER => Some(ta_ui::sound::UiSound::Message),
                    _ => None,
                };
                if let Some(sound) = sound {
                    ta_ui::sound::play(ui.ctx(), sound);
                }
            }
            let age = now - *notice.since.get_or_insert(now);
            // (Undone by hand meanwhile: the order its UNDO would bring is on.)
            let moot = matches!(&notice.action, Some((_, Action::UseModOrder(order))) if *order == self.config.mods.enabled);
            if moot || age >= NOTICE_TIME && !notice.stays() {
                list.remove(index);
                ui.ctx().request_repaint();
                continue;
            }
            index += 1;
        }
        let shown = notices_shown(&list);
        let waiting = list.len() - shown;
        let screen = ui.ctx().content_rect();
        let (width, mut room) = notice_room(screen);
        let mut dismissed = None;
        let mut asked = Vec::new();
        let ctx = ui.ctx().clone();
        for (index, notice) in list.iter_mut().enumerate().take(shown) {
            let age = now - notice.since.unwrap_or(now);
            // (It slides in from the right.)
            let slide = if ta_ui::motion::reduced(ui.ctx()) { 0.0 } else { 1.0 - (age as f32 / 0.25).clamp(0.0, 1.0) };
            let (error, stays) = (notice.color == RED, notice.stays());
            if slide > 0.0 {
                ui.ctx().request_repaint();
            } else if !stays {
                ui.ctx().request_repaint_after(Duration::from_secs_f64((NOTICE_TIME - age).max(0.0)));
            }
            // (Room at its right for the close button, its own button, and on the top one how many
            // more wait.)
            let more = (index + 1 == shown && waiting > 0).then(|| ta_ui::i18n::tf("+{n} MORE", &[("n", &waiting)]));
            let button = notice.action.as_ref().map(|(label, _)| widgets::galley(ui, RichText::new(ta_ui::i18n::t(label)).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.8))).size().x + 30.0);
            let right = 44.0 + if more.is_some() { 64.0 } else { 0.0 } + button.map_or(0.0, |width| width + 8.0);
            let text = widgets::wrapped_galley(ui, RichText::new(&notice.text).font(strong(13.0)).color(TEXT_BRIGHT), (width - 40.0 - right).max(1.0));
            let size = vec2((text.size().x + 40.0 + right).min(width), (text.size().y + 24.0).max(44.0));
            let rect = Align2::RIGHT_BOTTOM.align_size_within_rect(size, room).translate(vec2(slide.powi(2) * (size.x + 40.0), 0.0));
            room.max.y = rect.min.y - space::S;
            let colour = notice.color;
            // (Its own layer, as big as it is: what is beside it on the page stays in reach.)
            let mut gone = false;
            egui::Area::new(egui::Id::new(("launcher_notice_layer", notice.text.as_str())))
                .order(egui::Order::Middle).fixed_pos(rect.min).constrain(false)
                .show(&ctx, |ui| {
                    ui.set_clip_rect(screen);
                    ui.allocate_space(rect.size());
                    let painter = ui.painter().clone();
                    painter.add(egui::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(150) }.as_shape(rect, CornerRadius::same(3)));
                    painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL_HI, 0.0));
                    painter.add(metal::lamp(pos2(rect.min.x + 24.0, rect.center().y), 4.5, colour, 1.0));
                    painter.galley(pos2(rect.min.x + 40.0, rect.center().y - text.size().y / 2.0), text, TEXT_BRIGHT);
                    if let Some(more) = &more {
                        painter.text(pos2(rect.max.x - 44.0, rect.center().y), Align2::RIGHT_CENTER, more, strong(10.5), STEEL);
                    }
                    // Its button (SHOW, ROLL BACK...): what it asks for is done, and the notice goes.
                    if let (Some(width), Some((label, action))) = (button, &notice.action) {
                        let x = rect.max.x - 44.0 - if more.is_some() { 64.0 } else { 0.0 };
                        let at = Rect::from_min_max(pos2(x - width, rect.center().y - 14.0), pos2(x, rect.center().y + 14.0));
                        let pressed = ui.scope_builder(egui::UiBuilder::new().max_rect(at).id_salt(("launcher_notice_action", notice.text.as_str())), |ui| {
                            ui.add(widgets::ActionButton::secondary(label).height(28.0)).clicked()
                        }).inner;
                        if pressed {
                            asked.push(action.clone());
                            gone = true;
                        }
                    }
                    // Painted words are nothing to a screen reader: each notice is a node of its own,
                    // by its words (moving up or down the pile, it is not told again), a live region.
                    ui.ctx().accesskit_node_builder(egui::Id::new(("launcher_notice", notice.text.as_str())), |node| {
                        node.set_role(if error { egui::accesskit::Role::Alert } else { egui::accesskit::Role::Status });
                        node.set_label(notice.text.as_str());
                        node.set_live(if error { egui::accesskit::Live::Assertive } else { egui::accesskit::Live::Polite });
                        node.set_live_atomic();
                        node.set_bounds(egui::accesskit::Rect { x0: rect.min.x as f64, y0: rect.min.y as f64, x1: rect.max.x as f64, y1: rect.max.y as f64 });
                    });
                    // Its close button; the pointer over it holds it (one that stays does anyway).
                    let close = Rect::from_center_size(pos2(rect.max.x - 22.0, rect.center().y), vec2(26.0, 26.0));
                    let closed = ui.scope_builder(egui::UiBuilder::new().max_rect(close).id_salt(("launcher_notice_close", notice.text.as_str())), |ui| {
                        widgets::icon_button(ui, widgets::Glyph::Close, true).hover_tip(ta_ui::i18n::t("Dismiss")).clicked()
                    }).inner;
                    if closed {
                        gone = true;
                    } else if !gone && !stays && ui.rect_contains_pointer(rect) {
                        notice.since = Some(now - age.min(NOTICE_TIME * 0.5));
                        ui.ctx().request_repaint_after(Duration::from_millis(250));
                    }
                });
            if gone {
                dismissed = Some(index);
            }
        }
        if let Some(index) = dismissed {
            list.remove(index);
            ui.ctx().request_repaint();
        }
        let mut list = list.into_iter();
        self.notice = list.next();
        self.notices = list.collect();
        self.actions.extend(asked);
    }
}

/// The notices' width at most and the room they stack up in (from its foot) in a window `screen`:
/// over the footer's right end, a little in from the window's edge and above its foot, so the
/// footer's status and chips at its left stay in sight in a small window.
fn notice_room(screen: Rect) -> (f32, Rect) {
    let width = (screen.width() * 0.55).clamp(1.0, 560.0);
    let room = Rect::from_min_max(pos2(screen.min.x + space::L, screen.min.y + space::L), pos2(screen.max.x - space::L, screen.max.y - space::S));
    (width, room)
}

/// How many notices show at once, at most: those held (errors, until dismissed) and the notice
/// given after them.
const NOTICES_SHOWN: usize = 3;

/// How many of `notices` (the first, then those waiting) show: the first, and while those shown
/// stay until they are dismissed, the next as well.
fn notices_shown(notices: &[Notice]) -> usize {
    let mut shown = 0;
    while shown < notices.len().min(NOTICES_SHOWN) {
        shown += 1;
        if !notices[shown - 1].stays() {
            break;
        }
    }
    shown
}

/// How long the footer still says the settings were saved at `at`: None once it no longer does.
/// (The clock read once, the time left never below nothing.)
fn saved_left(at: Instant) -> Option<Duration> {
    Some(SAVED_SHOWN.saturating_sub(at.elapsed())).filter(|left| !left.is_zero())
}

/// How warm a link is (0 at rest, 1 under the pointer or with the keys): it warms over a moment,
/// at once under reduced motion.
fn link_heat(ui: &Ui, response: &egui::Response) -> f32 {
    let hot = response.hovered() || response.has_focus();
    if ta_ui::motion::reduced(ui.ctx()) {
        return if hot { 1.0 } else { 0.0 };
    }
    ui.ctx().animate_bool_with_time(response.id.with("hot"), hot, 0.12)
}

/// An arrow up and out to the right (a link that leaves the launcher), `reach` from its centre
/// to its tip.
fn out_arrow(painter: &egui::Painter, centre: egui::Pos2, reach: f32, colour: Color32) {
    let stroke = egui::Stroke::new(1.4, colour);
    let (tail, tip) = (centre + vec2(-reach, reach), centre + vec2(reach, -reach));
    painter.line_segment([tail, tip], stroke);
    painter.add(egui::Shape::line(vec![tip + vec2(-reach * 1.2, 0.0), tip, tip + vec2(0.0, reach * 1.2)], stroke));
}

/// An install or an update stopped half way (closed by force, the power gone) put right, in the
/// mods folder and the extra one (where a mod kept there is updated): before the mods are first
/// looked at ([`ta_vfs::package::recover`]).
fn recover_mods(mods_dir: &Path, extra: Option<&Path>) {
    for done in ta_vfs::package::recover(mods_dir) { log::info!("mods folder: {done}"); }
    if let Some(extra) = extra {
        for done in ta_vfs::package::recover(extra) { log::info!("extra mods folder: {done}"); }
    }
}

/// Something of a mod's (its folder or archive) to the Recycle Bin.
fn to_recycle_bin(path: &Path) -> Result<ta_ui::recycle::Outcome, String> {
    if !cfg!(test) { return ta_ui::recycle::recycle(path); }
    // (Tests leave this computer's Recycle Bin alone.)
    let gone = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    gone.map(|()| ta_ui::recycle::Outcome::Deleted).map_err(|e| e.to_string())
}

/// [`to_recycle_bin`] for a mod where it is installed, tried for a few seconds: what is reading the
/// mods on a thread of its own lets go of them meanwhile ([`ta_vfs::package::Replacing`]).
fn remove_installed(path: &Path) -> Result<ta_ui::recycle::Outcome, String> {
    let _replacing = ta_vfs::package::Replacing::begin();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match to_recycle_bin(path) {
            Err(_) if path.exists() && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            outcome => return outcome,
        }
    }
}

/// The version of a mod rolled back from (`gone`, under the installer's hidden name:
/// `ta_vfs::package::roll_back`) named as a mod's folder is, beside `target`, the mod's own, with
/// its version: put back from the Recycle Bin it is a mod again, where one under the hidden name
/// would not be seen, and be swept away at the next start. Where it is now.
fn name_version(target: &Path, gone: PathBuf, version: &str) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let versioned = (!version.trim().is_empty() && version != "unverified").then(|| format!("{name} {}", version.trim()));
    let free = versioned.into_iter().chain((2..100).map(|n| format!("{name} ({n})")))
        .filter(|name| ta_vfs::package::safe_component(name)).map(|name| target.with_file_name(name)).find(|path| !path.exists());
    match free {
        Some(free) if std::fs::rename(&gone, &free).is_ok() => free,
        _ => gone,
    }
}

/// Working folders an earlier run left behind, untouched for `age` (closed mid-download, an
/// update's setup long since run, an import cut short: each can hold gigabytes). Never this
/// run's own.
fn sweep_working_folders(cache: &Path, mods_dir: &Path, age: Duration) {
    crate::getmods::sweep_stale(&cache.join("updates"), "setup", age);
    crate::getmods::sweep_stale(&cache.join("moddb").join("catalogue"), "install", age);
    crate::getmods::sweep_stale(&cache.join("moddb").join("unpack"), "install", age);
    crate::getmods::sweep_kept_downloads(&cache.join("moddb"), DOWNLOADS_KEPT.max(age));
    for folder in crate::maps::working_folders::ALL {
        crate::getmods::sweep_stale(&cache.join(folder), ".maps", age);
    }
    crate::getmods::sweep_stale(&cache.join("drop-looks"), "look", age);
    crate::getmods::sweep_stale_imports(mods_dir, age);
}

/// Mod folders for the current settings.
pub(crate) fn mod_folders(config: &Config, store: &ConfigStore) -> Vec<ModFolder> {
    let mut folders = modlist::mod_folders(launch::app_dir().as_deref(), &store.dir(), config.mods.extra_dir.as_deref());
    // (The launcher's tests see their own mods alone, not those that come with the game in the
    // source tree above them.)
    if cfg!(test) {
        folders.retain(|f| f.label != modlist::BUNDLED_FOLDER_LABEL);
    }
    folders
}

/// The game this launcher last started, when it crashed while no launcher watched (the launcher
/// closed as the game started, as "When the game starts: Close" has it, or was closed): told at
/// this start as the crash it was, once. A game still running (its lock held) is followed as it
/// ends instead.
fn unseen_crash(root: &Path) -> GameState {
    let logs = root.join("logs");
    if ta_config::running::held(root) {
        return GameState::Idle;
    }
    match launch::unseen_end(&logs) {
        Some((started, Some(crash))) => {
            log::warn!("the game crashed while no launcher watched: {}", crash.message);
            let ended = std::fs::metadata(&crash.report).and_then(|m| m.modified()).ok();
            let ran_for = ended.and_then(|at| at.duration_since(started).ok()).unwrap_or_default();
            launch::gone_wrong(&logs, None, ran_for, started, launch::log_written_since(&logs, started), Some(crash), None)
        }
        _ => GameState::Idle,
    }
}

/// Offline sessions may inspect a deliberately configured local release, but never contact
/// a remote source, including after the source or the check preference changes in About.
fn update_check(config: &Config, offline: bool, manual: bool) -> UpdateState {
    let local = config.updates.url.trim_start().starts_with("file:");
    let enabled = manual || config.updates.check;
    match (offline && !local, enabled) {
        (true, true) => UpdateState::NoSource,
        (true, false) => UpdateState::Off,
        (false, _) => UpdateState::start(enabled, &config.updates.url),
    }
}

impl LauncherApp {
    /// As the window first shows, and again when the interface's scale has changed: a window taller or
    /// wider than the screen leaves (a small or scaled-up display: 1280 × 720 points on a 1080p laptop
    /// at 150%) shrinks to fit above the taskbar; one smaller than the pages are laid out for in that
    /// scale grows to that, as far as the screen lets it (at 200% the window it opens with left them
    /// half the room they need), and is as the player left it again once the scale comes down.
    fn fit_to_screen(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let zoom = ctx.zoom_factor();
        if !self.fit || self.fitted == Some(zoom) {
            return;
        }
        let (monitor, outer, inner, maximized, fullscreen) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect, i.viewport().inner_rect, i.viewport().maximized, i.viewport().fullscreen));
        let (Some(monitor), Some(outer), Some(inner)) = (monitor, outer, inner) else { return };
        // (A window full screen fills the screen as it should.)
        if fullscreen == Some(true) {
            self.fitted = Some(zoom);
            return;
        }
        // (In a new scale's first frame the window's measures are still in the old one's points.)
        if (inner.size() - ctx.content_rect().size()).abs().max_elem() > 1.0 {
            return;
        }
        self.fitted = Some(zoom);
        // (The monitor's size includes the taskbar; the window's frame and title bar come on top
        // of its inside.)
        let chrome = outer.size() - inner.size();
        let room = (monitor - chrome - egui::vec2(16.0, 64.0) / zoom).max(egui::vec2(1.0, 1.0));
        let least = egui::Vec2::from(ta_config::limits::LAUNCHER_POINTS).min(room);
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(least));
        // (And so does a maximised one.)
        if maximized == Some(true) {
            return;
        }
        let size = inner.size();
        let own = self.sizes.filter(|(_, given)| (*given - size * zoom).abs().max_elem() < 2.0).map_or(size * zoom, |(own, _)| own);
        let fit = (own / zoom).min(room).max(least);
        self.sizes = Some((own, fit * zoom));
        if (fit - size).abs().max_elem() < 1.0 {
            return;
        }
        log::info!("window {:.0} x {:.0} at {:.0}% on a screen of {:.0} x {:.0}: made {:.0} x {:.0}", size.x, size.y, zoom * 100.0, monitor.x, monitor.y, fit.x, fit.y);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(fit));
        // Round its middle, and whole on the display it is on: where that is on the desktop only the
        // window system tells (the size alone, taken from the corner of the desktop, moved a window on
        // the second display to the first). Clear of the taskbar at its foot, or the Mac's menu bar.
        let screen = frame.winit_window().and_then(|window| window.current_monitor()).map(|monitor| {
            let (at, points) = (monitor.position(), ctx.pixels_per_point());
            Rect::from_min_size(pos2(at.x as f32, at.y as f32) / points, vec2(monitor.size().width as f32, monitor.size().height as f32) / points)
        });
        if let Some(screen) = screen {
            let (head, foot) = if cfg!(target_os = "macos") { (40.0, 0.0) } else { (0.0, 48.0) };
            let at = outer.center() - (fit + chrome) / 2.0;
            let last = screen.max - (fit + chrome) - vec2(0.0, foot / zoom);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(at.min(last).max(screen.min + vec2(0.0, head / zoom))));
        }
    }
}

impl eframe::App for LauncherApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(last) = &mut self.paced {
            let gap = Duration::from_secs_f64(1.0 / MAX_FPS);
            let since = last.elapsed();
            if since < gap {
                std::thread::sleep(gap - since);
                repaint_slept(ctx, gap - since);
            }
            *last = Instant::now();
        }
        repaint_causes(ctx);
        // The window closed with work at risk: asked first (the question in `close_dialog`).
        let mut closing = ctx.input(|i| i.viewport().close_requested());
        if closing && !self.close_confirmed && self.film.is_none() && self.capture.is_none() {
            // on_exit cannot keep the window open after a failed write. Save here,
            // before accepting the close, while Retry can still preserve the edits.
            if self.store.flush(&mut self.config).is_ok() { self.sync_profile_name(); }
            if !self.work_at_risk().is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.confirm_close = true;
                closing = false;
            }
        }
        // (It closes: out of sight at once, whatever is still to be ended (`on_exit`), not a
        // window that no longer answers.)
        if closing { ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false)); }
        // Another launcher was started: this one comes to the front instead (minimised too:
        // then this is all that runs).
        if self.instance.as_ref().is_some_and(crate::instance::Instance::take_wanted) {
            log::info!("another launcher was started: this one comes to the front");
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            // (Started for something: the game asked for a mod a battle needs, or the player for a
            // battle, from the button on the taskbar.)
            match crate::instance::take_request() {
                Some(crate::instance::Request::Mod(id)) => self.open_mod(&id),
                Some(crate::instance::Request::Go(way)) => self.go = Some(way),
                None => {}
            }
        }
        let was_running = matches!(self.game, launch::GameState::Running { .. });
        let logs = self.log_dir();
        if launch::poll(&mut self.game, &logs) {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if was_running {
            // (Ended from here: no crash to report.)
            if std::mem::take(&mut self.ending_game) {
                self.game = GameState::Idle;
                launch::forget_start(&logs);
                self.notify("The game was ended", AMBER);
                self.game_ended(ctx);
            } else if ta_config::running::take_restart(&self.store.dir()) {
                // (It started itself again, with a battle's mods: the new one is followed, its
                // start still noted, as the game the launcher started goes on in it. The order
                // here is still the player's own: the game's is read as it ends.)
                self.elsewhere = Elsewhere::Restarting(Instant::now(), SystemTime::now());
                self.elsewhere_checked = None;
                self.keep_order_before_battle(self.config.mods.enabled.clone());
            } else {
                // (Its end seen, and told: nothing to tell at the next start.)
                launch::forget_start(&logs);
                self.game_ended(ctx);
            }
        }
        self.follow_game_elsewhere(ctx);
        self.store.tick(&mut self.config, ctx);
        // (What a start was refused for, put right: the Play page no longer says it failed.)
        if self.refused.is_some_and(|why| !self.still_refused(why)) {
            self.refused = None;
            if matches!(self.game, GameState::Failed(_)) { self.game = GameState::Idle; }
        }
        self.tell_recovery();
        self.rest_the_world(ctx);
        self.seek_the_game(ctx);
        self.first_commander();
        self.installer.set_game_running(self.game_running());
        // logic runs even with the window minimized: completed installs must stop blocking
        // a ready update and make their results available when the launcher comes back.
        self.installs(ctx);
        self.mod_validation.set_paused(self.game_running() || self.installer.busy() || self.maps.busy() || self.supcom.any_importing());
        // (While a mod is put in its place, not all the time it downloads: until then nothing of it moves.)
        if self.installer.publishing() || ta_vfs::package::replacing() { self.let_go_of_mods(None); }
        let minimised = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.skins.browser.preview.set_unseen(minimised || self.game_running());
        // A check just made that found errors in a mod that is on: said, not only badged; once the
        // checks under way are done, in one notice for every mod on that has errors.
        if let Some(done) = self.mod_validation.tick(ctx)
            && done.status == ta_data::validation::Status::Errors
            && self.config.mods.enabled.contains(&done.id)
        {
            self.errors_to_tell = true;
        }
        if self.errors_to_tell && !self.mod_validation.busy() {
            self.errors_to_tell = false;
            let broken: Vec<String> = self.config.mods.enabled.iter()
                .filter(|id| matches!(self.mod_validation.status(id), crate::validation::ValidationStatus::Ready(ta_data::validation::Status::Errors)))
                .cloned().collect();
            self.tell_mod_errors(&broken);
        }
        self.maps_tick(ctx);
        // (The map pack is on from its first maps in place, the rest being made for minutes yet:
        // whatever stops the import, those are in the library and in skirmish.)
        if self.supcom.take_placed() {
            modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom::PACK_ID, true);
            self.refresh_mods();
            self.maps.needs_scan = true;
        }
        // (A part of the wizard's import is told by the wizard, in its own row, and in one notice
        // once all are made: not by its tab's news, nor by a notice of its own.)
        if let Some(outcome) = self.supcom.poll(ctx) {
            if !outcome.imported.is_empty() {
                if self.supcom.to_turn_on() { modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom::PACK_ID, true); }
                self.refresh_mods();
                self.maps.needs_scan = true;
            }
            // (The dialog says what it came to, and lists its maps again; shown at the other tab,
            // that tab says it ended. Closed, a notice says it, failures and all, and the dialog
            // looks again when next opened.)
            let wizard = self.supcom.wizard.holds(crate::supcom::Tab::Maps);
            if self.supcom.open {
                self.supcom.rescan();
                self.supcom.unseen = !wizard && self.supcom.tab != crate::supcom::Tab::Maps;
            } else {
                self.supcom.look.outdate();
                if let Some(text) = outcome.notice().filter(|_| !wizard) {
                    self.notify(text, outcome.went().colour());
                }
            }
        }
        if let Some(outcome) = self.supcom.factions.poll(ctx, self.supcom.open) {
            if !outcome.factions.is_empty() {
                modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_factions::MOD_ID, true);
                self.refresh_mods();
            }
            let wizard = self.supcom.wizard.holds(crate::supcom::Tab::Factions);
            if self.supcom.open {
                self.supcom.factions.rescan(self.supcom.picked.clone(), &self.supcom.roots);
                self.supcom.factions.unseen = !wizard && self.supcom.tab != crate::supcom::Tab::Factions;
            } else {
                self.supcom.factions.look.outdate();
                if let Some(text) = outcome.notice().filter(|_| !wizard) {
                    self.notify(text, outcome.went().colour());
                }
            }
        }
        // (A look or music imported is turned on, and shown or played: MENU THEME and SOUNDTRACK
        // set for it, so that the player sees and hears it without a visit to the game's Options.
        // Only as it is turned on: made again, the mod on, what the player chose since stays.)
        if let Some(outcome) = self.supcom.menus.poll(ctx, self.supcom.open) {
            if outcome.made {
                let was_on = self.config.mods.enabled.iter().any(|on| on == crate::supcom_menus::MOD_ID);
                modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_menus::MOD_ID, true);
                if !was_on { crate::supcom_menus::switch_on(&mut self.config.gameplay.menu_theme); }
                self.refresh_mods();
            }
            let wizard = self.supcom.wizard.holds(crate::supcom::Tab::Menus);
            if self.supcom.open {
                self.supcom.menus.rescan(self.supcom.picked.clone(), &self.supcom.roots);
                self.supcom.menus.unseen = !wizard && self.supcom.tab != crate::supcom::Tab::Menus;
            } else {
                self.supcom.menus.look.outdate();
                if let Some(text) = outcome.notice().filter(|_| !wizard) {
                    self.notify(text, outcome.went().colour());
                }
            }
        }
        if let Some(mut outcome) = self.supcom.music.poll(ctx, self.supcom.open) {
            if outcome.tracks > 0 {
                let was_on = self.config.mods.enabled.iter().any(|on| on == crate::supcom_music::MOD_ID);
                modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_music::MOD_ID, true);
                if !was_on { outcome.switched = self.supcom.music.switch_on(&mut self.config.audio.soundtrack); }
                self.refresh_mods();
            }
            let wizard = self.supcom.wizard.holds(crate::supcom::Tab::Music);
            if self.supcom.open {
                self.supcom.music.rescan(self.supcom.picked.clone(), &self.supcom.roots);
                self.supcom.music.unseen = !wizard && self.supcom.tab != crate::supcom::Tab::Music;
            } else {
                self.supcom.music.look.outdate();
                if let Some(text) = outcome.notice().filter(|_| !wizard) {
                    self.notify(text, outcome.went().colour());
                }
            }
        }
        self.followed_mods.follow(&mut self.config);
        // (The wizard's next part started once the one before has ended: its choice set, as its
        // tab's would be, and its tab's own import started.)
        self.wizard_tick();
        // (The imports' mods installed before imports made banners get theirs, from the player's
        // copy, once a launch, while no import or install is at work: read again once made. Not
        // in the launcher's tests, which never look for this computer's copy of the game.)
        if cfg!(not(test)) && !self.supcom.any_importing() && !self.installer.busy() {
            self.supcom_banners.start(crate::supcom_banners::wanted(&self.mods), &self.store.dir());
        }
        if self.supcom_banners.poll().is_some_and(|made| made > 0) {
            self.refresh_mods();
        }
        // (The game's folder as the player chose it, kept for the next start.)
        if let Some(choice) = self.supcom.take_choice()
            && let Err(e) = crate::supcom::save_choice(&self.store.dir(), choice.as_deref())
        {
            log::warn!("Supreme Commander's folder could not be kept in the settings: {e}");
        }
        // CLOSE ANYWAY during the import: closed now it has stopped (its maps turned on above, a
        // map import's as it is taken in or on exit).
        if self.close_after_import && !self.supcom.any_importing() && !self.maps.importing() {
            self.close_after_import = false;
            self.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.supcom_blocked().is_none() && self.supcom.take_auto_start() {
            self.actions.push(Action::SupcomImport);
        }
        if self.factions_blocked().is_none() && self.supcom.factions.take_auto_start() {
            self.actions.push(Action::SupcomFactionsImport);
        }
        if self.music_blocked().is_none() && self.supcom.music.take_auto_start() {
            self.actions.push(Action::SupcomMusicImport);
        }
        if self.menus_blocked().is_none() && self.supcom.menus.take_auto_start() {
            self.actions.push(Action::SupcomMenusImport);
        }
        if self.skins.poll() {
            if let Some((side, id)) = self.skins.take_selected() {
                match side {
                    crate::skins::Side::Friendly => self.config.graphics.unit_skin = id,
                    crate::skins::Side::Enemy => self.config.graphics.enemy_unit_skin = id,
                }
            }
            ctx.request_repaint();
        }
        // What was asked for over a skin with changes goes on once the editor is left, and is forgotten where
        // the player stays in it (KEEP EDITING, a save that failed or was not named).
        if self.skins.then.is_some() && self.skins.ask.is_none() {
            if self.skins.editor.is_some() {
                if !self.skins.leaving { self.skins.then = None; }
            } else if !self.skins.busy() {
                self.actions.extend(self.skins.then.take());
                ctx.request_repaint();
            }
        }
        if self.skins.busy() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if self.update.poll() {
            ctx.request_repaint();
        } else if matches!(self.update, UpdateState::Checking(_)) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.take_update_again(ctx);
        // (A launcher left open for days learns of a new version as one started would: asked
        // again now and then, as the start asks, while the settings have it look. A window left
        // alone draws nothing: it is woken for it.)
        if let Some(left) = self.update.asks_again_in(self.update_asked.elapsed())
            && self.config.updates.check && self.update_again.is_none() && !self.update_coming() && self.capture.is_none() && self.film.is_none()
        {
            if left.is_zero() {
                log::info!("update check: asked again");
                let asked = update_check(&self.config, self.offline, false);
                if matches!(self.update, UpdateState::Available(_)) { self.update_again = Some(asked); } else { self.update = asked; }
                self.update_asked = Instant::now();
            } else {
                ctx.request_repaint_after(left);
            }
        }
        self.updates(ctx);
        self.tray_tick(ctx);
        self.follow_on_the_taskbar(ctx);
        // (Covered by the game's window, as some systems tell it, or minimised, the launcher is
        // not drawn and this is all that runs: the deployment is over, nobody sees it.)
        if self.launching.is_some() && ctx.input(|i| i.viewport().visible()) == Some(false) {
            self.launching = None;
            self.give_way_to_the_game(ctx);
        }
        // (Here, not in `ui`: the music fades out as the window goes down to the taskbar, and
        // goes on to its next track while nothing is drawn.)
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.sounds.music(ctx, &self.config.audio, minimized || self.game_running());
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(film) = &mut self.film {
            film.input(raw_input);
            return;
        }
        self.in_front = raw_input.focused;
        // (INTERFACE SCALE let go of with the mouse still: the pointer is where it was in the window.)
        ta_ui::zoom::keep_pointer(ctx, raw_input);
        // The Menu key reaches egui as no key at all: it is read here, and given as Shift+F10
        // (which opens a library's context menu on the card or row with the keys).
        if crate::library::menu::menu_key(&mut self.menu_key, raw_input.focused) {
            raw_input.events.push(egui::Event::Key { key: egui::Key::F10, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::SHIFT });
        }
        self.pad_input(ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // (The settings' and the profile editor's file dialogs stand over this window, never behind it.)
        ta_ui::settings::set_dialog_parent(ui.ctx(), rfd::FileDialog::new().set_parent(&*frame));
        repaint_cost(ui.ctx(), frame.info().cpu_usage);
        let ctx = ui.ctx().clone();
        if self.film.is_none() {
            let scale = self.config.gameplay.ui_scale.clamp(*ta_config::limits::UI_SCALE.start(), *ta_config::limits::UI_SCALE.end());
            if (ctx.zoom_factor() - scale).abs() > 0.001 {
                ctx.set_zoom_factor(scale);
            }
        }
        // The radar's sweep and the lamps' pulse hold still while the window is in the
        // background or minimised (the game is usually in front, and each frame drawn here
        // would be one taken from it).
        let (focused, minimized) = ui.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false)));
        // (And after a minute with nothing touched: see SETTLE.)
        let now = ctx.input(|i| i.time);
        if ctx.input(|i| i.raw.events.iter().any(|e| !matches!(e, egui::Event::Screenshot { .. }))) {
            self.last_input = now;
        }
        let settled = self.film.is_none() && self.capture.is_none() && now - self.last_input > SETTLE && !self.working();
        ta_ui::motion::set_still(&ctx, minimized || !focused || settled);
        ta_ui::motion::set_reduced(&ctx, self.config.gameplay.reduced_motion);
        // The idle animations' clock moves on while they may move (a long frame counts short).
        if !ta_ui::motion::still(&ctx) {
            self.ambient += (now - self.ambient_frame).clamp(0.0, 0.1);
        }
        self.ambient_frame = now;
        ta_ui::tooltip::set_pointer_clearance(&ctx, crate::cursor::tooltip_clearance(&ctx, &self.config));
        // The hints follow the keyboard's focus here (the footer says what the focused control is
        // for, the keys or a pad in use), disabled buttons taking the focus too.
        ta_ui::tooltip::follow_focus(&ctx, true);
        crate::pad::note_input(&ctx);
        ta_ui::seasonal::begin(&ctx, &self.config.launcher, self.config.gameplay.reduced_flashes);
        self.film_steps(&ctx);
        self.fit_to_screen(&ctx, frame);
        self.keep_window(&ctx);
        self.sounds.begin_frame(&ctx, &self.config.audio);
        self.skins.browser.preview.begin_frame();
        self.look_again_for_the_game(&ctx);
        self.look_again_for_moddb(&ctx);
        if self.battles.poll(&ctx) {
            ctx.request_repaint();
        }
        self.banner_picture(&ctx);
        self.choose_wanted_map();
        self.dropped_files(&ctx);
        self.tray_keys(&ctx);
        self.shortcuts(&ctx);
        self.find_anywhere(&ctx);
        // (Away from the Mods library: its screenshots on the whole window close, the preview the
        // player started or stopped is forgotten, and what only the library shows is let go.)
        if self.page != Page::Mods || self.mods_tab != ModsTab::Library {
            self.leave_mod_library();
        }
        self.mods.refresh(&self.config.mods.enabled);
        self.note_mods();
        // (The mods' faces: what the page asks for of them is handed over once it is drawn, below.)
        let reborn = self.units_reborn();
        self.mod_faces.get_mut().begin(self.detection.install().map(|install| install.root.as_path()), &self.mods, reborn);
        if self.page == Page::Mods { self.hangar.poll(&ctx); }
        if compact_layout(ctx.content_rect().size()) {
            self.compact_header(ui);
            crate::pad::only_from_below(ui);
            self.compact_status(ui);
            self.nav_compact(ui);
        } else {
            self.header(ui);
            crate::pad::only_from_below(ui);
            self.status_bar(ui);
            self.nav(ui);
        }
        self.central(ui);
        self.go_on(&ctx);
        if self.instance.is_some() && let Some(ways) = self.ways_to_go() { self.jump_list.offer(ways); }
        self.finder_dialog(&ctx);
        self.shortcuts_dialog(&ctx);
        self.end_game_dialog(&ctx);
        self.progress_gallery(&ctx);
        self.uninstall_dialog(&ctx);
        self.roll_back_dialog(&ctx);
        self.replace_dialog(&ctx);
        self.skin_dialogs(&ctx);
        self.turn_on_dialog(&ctx);
        self.battle_dialog(&ctx);
        self.mod_folders_dialog(&ctx);
        self.clear_extra_dialog(&ctx);
        self.mod_set_dialog(&ctx);
        self.supcom_dialog(&ctx);
        self.supcom_replace_dialog(&ctx);
        self.whats_new_dialog(&ctx);
        self.mod_report_dialog(&ctx);
        self.share_dialog(&ctx);
        self.paint_drop_target(&ctx);
        self.profile_dialog(&ctx);
        // Closing must remain actionable above any editor or other open dialog.
        self.close_dialog(&ctx);
        // (The profile menu and the captures ask for the Profile page at a tab.)
        if let Some(tab) = self.profiles.open_page.take() {
            self.open_page(Page::Profile);
            self.profiles.tab = tab;
        }
        // Achievements earned from the service record: their notices under the profile card.
        if !self.profiles.toasts.is_empty() && !self.profiles.dialog_open() && (self.capture.is_none() || self.toasts_in_capture) {
            let r = ctx.content_rect();
            self.profiles.toasts.show(&ctx, Rect::from_min_max(pos2(r.min.x, r.min.y + 76.0), r.max));
        }
        let actions = std::mem::take(&mut self.actions);
        if !actions.is_empty() {
            // Show the outcome right away rather than on the next input event.
            ctx.request_repaint();
        }
        let was_running = self.game.is_running();
        // Filming previews the same feedback without starting an actual game.
        let preview_launch = self.film.is_some() && actions.iter().any(|action| matches!(action, Action::Play | Action::PlayWith(_) | Action::Benchmark | Action::QuickBenchmark));
        for action in actions {
            self.apply(action, frame);
            // (MENU THEME and SOUNDTRACK follow the Supreme Commander menus' and music's mods as an
            // action turns them on or off: before the next one, a start of the game among them.)
            self.followed_mods.follow(&mut self.config);
        }
        self.sounds.update(&ctx, &self.config.audio);
        if preview_launch || (!was_running && self.game.is_running()) {
            self.launching = Some(ctx.input(|i| i.time));
            self.launch_ends = None;
            self.debriefs.dismiss();
        }
        if let Some(text) = self.copy.take() {
            ctx.copy_text(text);
        }
        self.give_way_to_the_game(&ctx);
        self.store.tick(&mut self.config, &ctx);
        // (Steam's on-screen keyboard for the text field with the focus, in gamescope.)
        if let Some(keyboard) = &mut self.steam_keyboard {
            keyboard.frame(&ctx, |url| {
                if let Err(error) = open::that_detached(url) {
                    log::warn!("Steam's on-screen keyboard could not be asked for ({url}): {error}");
                }
            });
        }
        // (A name being typed on the Settings page is not taken back half typed: it becomes
        // the profile's once the page is left, the game starts or the launcher closes.)
        if self.page != Page::Settings {
            self.sync_profile_name();
        }
        crate::cursor::show(&ctx, &self.config);
        // (Not while a game has the graphics card: they come once it is over.)
        if !self.game_running() { self.mod_faces.get_mut().hand_over(&ctx); }
        // A drag in the load order ends where the button is let go, whatever was shown then: one
        // let go while the order was out of sight moves nothing (the order's view has dropped one
        // let go over it, this frame).
        if self.mod_library.order.rows.hand.is_some() && ctx.input(|i| !i.pointer.any_down()) {
            self.mod_library.order.rows.put_back();
        }
        let bundled_pictures_ready = self.page != Page::Mods || self.mods_tab != ModsTab::Library || crate::catalogue::MODS.iter()
            .filter(|entry| entry.bundled_image().is_some()).all(|entry| self.media.pictures.contains_key(entry.id))
            && (self.page != Page::Mods || self.mod_library.changes.idle() && self.mod_library.shares.idle() && self.mod_media.borrow().idle() && self.mod_faces.borrow().idle() && !self.hangar.loading());
        let play_ready = match self.page {
            // (The banner is not there yet while the page shows that the game was found.)
            Page::Play if self.start.tells() => !self.posters.loading() && self.start.ready(),
            Page::Play => !self.way.loading() && !self.posters.loading() && self.start.ready() && !self.debriefs.reading() && self.land_ready() && self.wall_ready(),
            Page::Maps => self.table_ready(),
            Page::Skins => self.skins.preview_ready(),
            Page::Profile => !self.posters.loading() && !self.stills.loading() && self.foundry.idle(),
            Page::About => !self.posters.loading() && self.foundry.idle(),
            Page::Benchmark => !self.benchmarks.loading() && !self.bench.busy() && !self.stills.loading() && self.foundry.idle(),
            _ => true,
        } && self.finder_ready() && self.import_as_far() && self.tray_ready();
        if let Some(capture) = &mut self.capture {
            capture.tick(&ctx, !self.battles.loading() && !self.hero.loading() && !self.day.loading() && play_ready && !self.skins.busy() && self.mod_validation.selected.as_ref().is_none_or(|id| !matches!(self.mod_validation.status(id), crate::validation::ValidationStatus::Queued | crate::validation::ValidationStatus::Checking)) && (self.page != Page::Maps || self.maps.ready()) && self.profiles.capture_ready(self.page == Page::Profile) && bundled_pictures_ready && self.supcom.capture_ready());
        }
        let pictures = crate::catalogue::MODS.iter().filter(|e| !e.image.is_empty() || e.bundled_image().is_some()).count();
        let ready = self.sounds.ready() && self.media.pictures.len() >= pictures && !self.battles.loading() && !self.hero.loading() && !self.day.loading() && play_ready
            && (self.page != Page::Maps || self.maps.ready()) && self.profiles.capture_ready(self.page == Page::Profile);
        if let Some(film) = &mut self.film {
            let sound = self.sounds.take_named(ui.ctx());
            film.after(ui.ctx(), ready, sound);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // (A launcher started from now on waits for this one's work to end, and opens then.)
        if let Some(instance) = &self.instance { instance.leaving(); }
        self.mod_validation.shutdown();
        // (The wizard's parts not made yet, the launcher closing under it, an update's say:
        // kept, to be offered again at the next start.)
        self.keep_wizard_pending();
        // (An import under way installs the maps it made: they are turned on, as in logic().)
        if self.supcom.finish_on_exit().is_some_and(|outcome| !outcome.imported.is_empty()) && self.supcom.to_turn_on() {
            modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom::PACK_ID, true);
        }
        // (The factions' import stops at the unit in hand, or ends its install once begun.)
        if self.supcom.factions.finish_on_exit().is_some_and(|outcome| !outcome.factions.is_empty()) {
            modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_factions::MOD_ID, true);
        }
        // (The music's likewise, at the track in hand: SOUNDTRACK and MENU THEME set only as their
        // mods are turned on, as in logic().)
        if self.supcom.music.finish_on_exit().is_some_and(|outcome| outcome.tracks > 0) {
            let was_on = self.config.mods.enabled.iter().any(|on| on == crate::supcom_music::MOD_ID);
            modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_music::MOD_ID, true);
            if !was_on { crate::supcom_music::switch_on(&mut self.config.audio.soundtrack); }
        }
        if self.supcom.menus.finish_on_exit().is_some_and(|outcome| outcome.made) {
            let was_on = self.config.mods.enabled.iter().any(|on| on == crate::supcom_menus::MOD_ID);
            modlist::set_enabled(&mut self.config.mods.enabled, crate::supcom_menus::MOD_ID, true);
            if !was_on { crate::supcom_menus::switch_on(&mut self.config.gameplay.menu_theme); }
        }
        self.followed_mods.follow(&mut self.config);
        self.installer.shutdown();
        // A publication may finish after the final UI frame or while shutdown waits.
        // Apply its on/off decision before flushing the profile, just as in logic().
        self.installs(&egui::Context::default());
        for id in self.maps.finish(&egui::Context::default()) {
            modlist::set_enabled(&mut self.config.mods.enabled, &id, true);
        }
        self.skins.shutdown();
        if let Some((side, id)) = self.skins.take_selected() {
            match side {
                crate::skins::Side::Friendly => self.config.graphics.unit_skin = id,
                crate::skins::Side::Enemy => self.config.graphics.enemy_unit_skin = id,
            }
        }
        // (An update's download stops; a setup already started goes on.)
        self.download = None;
        // The window as the player left it, for the next start.
        if let Some((size, maximized)) = self.window {
            self.config.launcher.window = Some(size);
            self.config.launcher.maximized = maximized;
        }
        if self.store.flush(&mut self.config).is_ok() {
            self.sync_profile_name();
        }
    }
}

/// `TA_REPAINT_CAUSES=1`: what the frames cost the interface's thread (seconds, summed; eframe's
/// measure of the frame before), logged with the causes (see [`repaint_causes`]).
fn repaint_cost(ctx: &egui::Context, cpu: Option<f32>) {
    if std::env::var_os("TA_REPAINT_CAUSES").is_some() {
        let id = egui::Id::new("repaint_cost");
        ctx.data_mut(|d| *d.get_temp_mut_or_default::<f32>(id) += cpu.unwrap_or(0.0));
    }
}

/// `TA_REPAINT_CAUSES=1`: time the frames spent asleep, paced ([`MAX_FPS`]): not their cost.
fn repaint_slept(ctx: &egui::Context, slept: Duration) {
    if std::env::var_os("TA_REPAINT_CAUSES").is_some() {
        ctx.data_mut(|d| *d.get_temp_mut_or_default::<f32>(egui::Id::new("repaint_cost")) -= slept.as_secs_f32());
    }
}

/// `TA_REPAINT_CAUSES=1`: every two seconds, how many frames were drawn and what asked for the
/// last of them (a window left open should draw next to nothing).
fn repaint_causes(ctx: &egui::Context) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("TA_REPAINT_CAUSES").is_some()) {
        return;
    }
    let id = egui::Id::new("repaint_causes");
    let now = ctx.input(|i| i.time);
    let (since, frames) = ctx.data_mut(|d| {
        let entry = d.get_temp_mut_or_insert_with(id, || (now, 0u32));
        entry.1 += 1;
        *entry
    });
    if now - since >= 2.0 {
        let cost = ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<f32>(egui::Id::new("repaint_cost"))));
        log::info!("{frames} frames in {:.1} s, {:.1} ms each in the interface; the last asked for by {:?}", now - since, cost * 1000.0 / frames.max(1) as f32, ctx.repaint_causes());
        ctx.data_mut(|d| d.insert_temp(id, (now, 0u32)));
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use clap::Parser as _;
    use ta_vfs::install::InstallError;
    use eframe::App as _;
    use egui::{Pos2, RawInput};

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_app_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A settings file that could not be read: once the defaults are saved over it (with a
    /// commander's profile that is at once, their name saved), the footer's warning goes, and the
    /// player is told where the unreadable file was kept, until they dismiss it.
    #[test]
    fn a_settings_file_replaced_by_defaults_is_told_with_its_copy_until_dismissed() {
        let dir = temp_dir("recovery_notice");
        std::fs::write(dir.join("config.toml"), "graphics = [[[ broken by hand").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        assert!(app.store.load_error.is_some());
        app.config.audio.music = 0.3;
        app.store.flush(&mut app.config).unwrap();
        assert!(app.store.load_error.is_none(), "the footer's warning goes with the save");
        let backup = app.store.backup.clone().expect("the unreadable file is kept");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "graphics = [[[ broken by hand");
        let told = |app: &LauncherApp| app.notice.iter().chain(&app.notices)
            .any(|notice| notice.color == RED && notice.text.contains(&backup.display().to_string()));
        let mut input = RawInput { time: Some(1.0), ..Default::default() };
        frame(&ctx, &mut app, input.clone());
        assert!(told(&app), "the player is told where the unreadable file is");
        input.time = Some(1.0 + NOTICE_TIME * 3.0);
        frame(&ctx, &mut app, input.clone());
        assert!(told(&app), "and it stays until dismissed");
        app.notice = None;
        input.time = Some(2.0 + NOTICE_TIME * 3.0);
        frame(&ctx, &mut app, input);
        assert!(!told(&app), "once");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A map import cut short (the launcher killed, the power gone) leaves its private copy of the
    /// archive and what it unpacked, an import of Supreme Commander's factions, music or menus its
    /// mod half made (some 400 MB): the next start sweeps them away, as it does a mod's download.
    #[test]
    fn working_folders_left_by_an_import_are_swept() {
        let dir = temp_dir("sweep_map_imports");
        for kind in ["map-imports", "faction-imports", "music-imports", "menus-imports"] {
            let imports = dir.join("cache").join(kind);
            let left = imports.join(".maps-1-1793000000000000000-0");
            let ours = imports.join(format!(".maps-{}-1793000000000000000-0", std::process::id()));
            let unrelated = imports.join("notes");
            for folder in [&left, &ours, &unrelated] {
                std::fs::create_dir_all(folder.join("payload")).unwrap();
                std::fs::write(folder.join("payload").join("big.ufo"), b"HAPI").unwrap();
            }
            sweep_working_folders(&dir.join("cache"), &dir.join("mods"), Duration::ZERO);
            assert!(!left.exists(), "{kind}: another run's import workspace is removed");
            assert!(ours.exists(), "{kind}: an import under way in this run is left alone");
            assert!(unrelated.exists(), "{kind}: only the imports' own folders are touched");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An update cut off between its two steps (the version installed moved aside, the new one not
    /// yet in its place) is put right before the mods are looked at: the mod is on and there, in
    /// the mods folder and in the player's own extra one, and nothing says it is not installed.
    #[test]
    fn a_mod_whose_update_was_cut_off_is_there_at_the_next_start() {
        let dir = temp_dir("cut_off_update");
        let extra = dir.join("extra");
        for (folder, id) in [(dir.join("mods"), "demo"), (extra.clone(), "other")] {
            let aside = folder.join(format!(".{id}.old"));
            std::fs::create_dir_all(aside.join("units")).unwrap();
            std::fs::write(aside.join("units").join("NEW.FBI"), b"[UNITINFO]{UnitName=NEW;}").unwrap();
            std::fs::write(aside.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n")).unwrap();
        }
        let mut config = Config::default();
        config.mods.enabled = vec!["demo".into(), "other".into()];
        config.mods.extra_dir = Some(extra.clone());
        std::fs::write(dir.join("config.toml"), toml::to_string(&config).unwrap()).unwrap();
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        assert!(app.mods.get("demo").is_some() && app.mods.get("other").is_some(), "both are back at once");
        assert!(!app.load_order_broken());
        assert!(dir.join("mods").join("demo").join("units").join("NEW.FBI").is_file() && !dir.join("mods").join(".demo.old").exists());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The version of a mod rolled back from goes to the Recycle Bin named as a mod's folder, with
    /// its version: put back from there it is seen (a second copy of the mod, after the one in
    /// use), where the installer's own hidden name would not be. A name taken, or a version no
    /// folder can be named by, gives a number in its place.
    #[test]
    fn the_version_rolled_back_from_is_named_as_a_mods_folder() {
        let dir = temp_dir("rolled_back_name");
        let target = dir.join("Navy War");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("mod.toml"), "id = \"navy\"\nname = \"Navy War\"\nversion = \"1.0\"\n").unwrap();
        let left = |version: &str| {
            let gone = dir.join(".navy.old");
            std::fs::create_dir_all(&gone).unwrap();
            std::fs::write(gone.join("mod.toml"), format!("id = \"navy\"\nname = \"Navy War\"\nversion = \"{version}\"\n")).unwrap();
            let named = name_version(&target, gone.clone(), version);
            assert!(named.is_dir() && !gone.exists());
            named.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(left("2.0"), "Navy War 2.0");
        let (found, _) = ta_vfs::mods::scan(&dir);
        assert_eq!(found.iter().map(|m| m.manifest.version.as_str()).collect::<Vec<_>>(), ["1.0", "2.0"], "the one in use first");
        assert_eq!(left("2.0"), "Navy War (2)", "the name is taken");
        assert_eq!(left("3/4"), "Navy War (3)", "no folder's name");
        assert_eq!(left("unverified"), "Navy War (4)");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn launcher(config: &Path, extra: &[&str]) -> (egui::Context, LauncherApp) {
        let mut argv = vec!["ta-launcher", "--offline", "--config", config.to_str().unwrap()];
        argv.extend_from_slice(extra);
        let ctx = egui::Context::default();
        let app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), Args::parse_from(argv));
        (ctx, app)
    }

    /// The mods on whose data checks found errors are told in one amber notice, which goes in its
    /// time (not a red one each that stays over every page): how many, or the one by its name,
    /// with SHOW leading to them.
    #[test]
    fn mods_on_with_errors_are_told_in_one_amber_notice() {
        let dir = temp_dir("mod_errors");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.notice = None;
        app.notices.clear();
        app.tell_mod_errors(&["alpha".to_string(), "beta".to_string(), "gamma".to_string()]);
        assert!(app.notices.is_empty(), "one notice for them all");
        let notice = app.notice.take().expect("told");
        assert_eq!(notice.text, "3 mods that are on have errors in their data check.");
        assert_eq!(notice.color, AMBER, "a warning that goes in its time, not an error that stays");
        assert!(matches!(notice.action, Some(("SHOW", Action::ShowModsWithErrors))));
        app.tell_mod_errors(&["alpha".to_string()]);
        let notice = app.notice.take().expect("told");
        assert_eq!(notice.text, "alpha is on, and its data check found errors.");
        assert!(matches!(notice.action, Some(("SHOW", Action::ShowMod(ref id))) if id == "alpha"));
        app.tell_mod_errors(&[]);
        assert!(app.notice.is_none() && app.notices.is_empty(), "nothing to tell");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod a battle needs that the library has no card of (not installed, not in the catalogue:
    /// a player's own) is said so; the library no longer opens on its first card, another mod's,
    /// as if that were the one to get. One installed, or in the catalogue, is shown as before.
    #[test]
    fn a_wanted_mod_the_launcher_cannot_get_is_said_so_not_shown_as_another() {
        let dir = temp_dir("wanted_mod");
        std::fs::create_dir_all(dir.join("mods/mine")).unwrap();
        std::fs::write(dir.join("mods/mine/mod.toml"), "id = \"mine\"\nname = \"Mine\"\n").unwrap();
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let told = |app: &LauncherApp, id: &str| app.notice.iter().chain(&app.notices).any(|notice| notice.text.contains(id));
        app.open_mod("qa_private_mod");
        assert_eq!(app.page, Page::Mods);
        assert!(!app.mod_library.details_open, "no other mod's card opened in its place");
        assert!(told(&app, "qa_private_mod"), "the player is told");
        app.notice = None;
        app.notices.clear();
        // Installed since the launcher looked through the library: found.
        std::fs::create_dir_all(dir.join("mods/late")).unwrap();
        std::fs::write(dir.join("mods/late/mod.toml"), "id = \"late\"\nname = \"Late\"\n").unwrap();
        for id in ["mine", "late", "escalation"] {
            assert!(app.show_wanted_mod(id), "{id}");
            assert_eq!((app.mod_library.selected.as_str(), app.mod_library.details_open), (id, true));
            assert!(!told(&app, id));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn launcher_qa_close_preserves_settings_after_a_failed_save() {
        let dir = temp_dir("qa_close_save_failure");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let blocked = dir.join("blocked");
        std::fs::write(&blocked, b"not a directory").unwrap();
        app.store.path = blocked.join("config.toml");
        app.config.audio.master = 0.17;
        let mut input = RawInput::default();
        input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let output = frame(&ctx, &mut app, input);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose), "a failed exit save must leave the edits available to retry");
        assert!(app.confirm_close);
        assert!(matches!(app.store.status, SaveStatus::Failed(_)));
        assert_eq!(app.config.audio.master, 0.17);
        app.store.path = dir.join("config.toml");
        app.store.flush(&mut app.config).unwrap();
        app.close_dialog(&ctx);
        assert!(!app.confirm_close, "a successful retry removes the reason to keep the window open");
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_qa_manual_update_check_works_when_startup_checks_are_off() {
        let dir = temp_dir("qa_manual_update");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let source = dir.join("release.toml");
        std::fs::write(&source, "version = '99.0.0'\nurl = 'https://example.invalid/release'\n").unwrap();
        app.config.updates.check = false;
        app.config.updates.url = url::Url::from_file_path(&source).unwrap().to_string();
        app.push(Action::CheckUpdates);
        frame(&ctx, &mut app, RawInput::default());
        let until = Instant::now() + Duration::from_secs(5);
        while matches!(app.update, UpdateState::Checking(_)) && Instant::now() < until {
            app.update.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(app.update, UpdateState::Available(_)), "an explicit Check now must work independently of automatic startup checks");
        assert!(!app.config.updates.check, "a manual check must not enable future automatic checks");
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_qa_revisiting_profile_refreshes_campaigns_for_the_enabled_mods() {
        use ta_config::profiles::{Allegiance, ProfileStore};
        let dir = temp_dir("qa_profile_campaigns");
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for name in ta_vfs::install::REQUIRED_FILES { crate::maps::tests::write_map_archive(&game.join(name)); }
        let profiles = ProfileStore::open(&dir).unwrap();
        let profile = profiles.create("Commander", Allegiance::Arm, None, &Config { game_dir: Some(game), ..Default::default() }).unwrap();
        profiles.select(&profile.id).unwrap();
        let campaign = dir.join("mods/custom/camps");
        std::fs::create_dir_all(&campaign).unwrap();
        std::fs::write(campaign.join("qa campaign.tdf"), b"[HEADER]{campaignside=ARM;}[MISSION0]{missionfile=QA.ota;missionname=QA Mission;}").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.skins.shutdown();
        let load = |app: &mut LauncherApp| {
            let until = Instant::now() + Duration::from_secs(5);
            while !app.profiles.record_read() && Instant::now() < until {
                frame(&ctx, app, RawInput::default());
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(app.profiles.record_read(), "profile details must finish loading");
        };
        app.open_page(Page::Profile);
        load(&mut app);
        assert!(!app.profiles.details.as_ref().unwrap().record.campaigns.iter().any(|c| c.id == "qa campaign"));
        app.open_page(Page::Mods);
        app.enable_mod("custom");
        app.open_page(Page::Profile);
        load(&mut app);
        let campaigns = &app.profiles.details.as_ref().unwrap().record.campaigns;
        assert!(campaigns.iter().any(|c| c.id == "qa campaign" && c.missions == ["QA Mission"]), "the service record must use the current load order");
        app.skins.shutdown();
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_maps_refresh_changed_manifests_at_the_same_path() {
        for explicit_rescan in [false, true] {
            let dir = temp_dir(if explicit_rescan { "review_map_key" } else { "review_map_visit" });
            let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--page", "maps", "--pretend-missing"]);
            app.skins.shutdown();
            let source = app.store.dir().join("mods/manifest-change");
            std::fs::create_dir_all(&source).unwrap();
            let manifest = source.join("mod.toml");
            std::fs::write(&manifest, "id = 'manifest-change'\nname = 'Test'\nversion = '1'").unwrap();
            app.discover_mods();
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                app.maps_tick(&ctx);
                if app.maps.loaded_for.is_some() && !app.maps.busy() { break; }
                assert!(Instant::now() < deadline, "initial map scan must finish");
                std::thread::sleep(Duration::from_millis(5));
            }
            let old_key = app.maps.loaded_for.clone();
            std::fs::write(&manifest, "id = 'manifest-change'\nname = 'Test'\nversion = '2'\nload_after = ['base']\n[rename]\ncustom = 'maps'").unwrap();
            if explicit_rescan { app.discover_mods(); } else { app.visit_maps(); }
            assert_eq!(app.mods.get("manifest-change").unwrap().info.manifest.version, "2");
            app.maps_tick(&ctx);
            assert_ne!(app.maps.loaded_for, old_key, "manifest changes must invalidate the map source cache");
            drop(app);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// Both headers' logos are the website's link: a pointing hand and a tooltip over them, a
    /// click (or Enter, with the keys on them) asks for ta-reborn.com to open, nothing else.
    #[test]
    fn both_header_logos_open_the_website_and_nothing_else() {
        let dir = temp_dir("project_logo");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        let opened = |app: &LauncherApp| app.actions.iter().filter(|action| matches!(action, Action::OpenUrl(url) if url == WEBSITE_URL)).count();
        for compact in [false, true] {
            let draw = |ui: &mut Ui, app: &mut LauncherApp| {
                if compact { app.compact_header(ui); } else { app.header(ui); }
            };
            let at = if compact { pos2(55., 15.) } else { pos2(46., 36.) };
            app.page = Page::About;
            app.actions.clear();
            let raw = || RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120., 850.))), ..Default::default() };
            ctx.run_ui(raw(), |ui| draw(ui, &mut app)).drop_without_applying_deltas();
            let mut hover = raw();
            hover.events = vec![egui::Event::PointerMoved(at)];
            let output = ctx.run_ui(hover, |ui| draw(ui, &mut app));
            assert_eq!(output.platform_output.cursor_icon, egui::CursorIcon::PointingHand, "the logo shows it is a link");
            output.drop_without_applying_deltas();
            for pressed in [true, false] {
                let mut input = raw();
                input.events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }];
                ctx.run_ui(input, |ui| draw(ui, &mut app)).drop_without_applying_deltas();
            }
            assert_eq!(opened(&app), 1, "the logo opens the website");
            assert_eq!(app.actions.len(), 1, "and launches nothing: {:?}", app.actions);
            assert_eq!(app.page, Page::About, "the page stays as it was");
        }
        // With the keys: Tab comes to the full header's logo first, Enter opens the website.
        app.actions.clear();
        let raw = |events: Vec<egui::Event>| RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120., 850.))), events, ..Default::default() };
        let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        ctx.run_ui(raw(vec![egui::Event::PointerGone]), |ui| app.header(ui)).drop_without_applying_deltas();
        ctx.run_ui(raw(vec![press(egui::Key::Tab)]), |ui| app.header(ui)).drop_without_applying_deltas();
        ctx.run_ui(raw(Vec::new()), |ui| app.header(ui)).drop_without_applying_deltas();
        ctx.run_ui(raw(vec![press(egui::Key::Enter)]), |ui| app.header(ui)).drop_without_applying_deltas();
        assert_eq!(opened(&app), 1, "Tab reaches the logo and Enter opens the website: {:?}", app.actions);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn first_launch_creation_selects_profile_and_later_profiles_start_fresh() {
        use ta_config::profiles::Allegiance;
        let root = temp_dir("profile_creation");
        let (ctx, mut app) = launcher(&root.join("config.toml"), &[]);
        app.skins.shutdown();
        app.config.audio.music = 0.25;
        app.profiles.edit(false);
        app.save_profile(ta_ui::profiles::ProfileDraft { name: "ARM Commander".into(), motto: String::new(), allegiance: Allegiance::Arm, avatar_png: None, clear_avatar: true });
        let first = app.profiles.active.as_ref().unwrap().id.clone();
        assert!(!app.profiles.dialog_open());
        assert_eq!(app.config.gameplay.player_name, "ARM Commander");
        assert_eq!(app.store.path, root.join("profiles").join(&first).join("config.toml"));
        std::fs::write(app.profiles.data_dir(root.clone()).join("progress.toml"), "marker = true").unwrap();
        app.skins.shutdown();
        app.profiles.edit(false);
        app.save_profile(ta_ui::profiles::ProfileDraft { name: "CORE Commander".into(), motto: "For the Core".into(), allegiance: Allegiance::Core, avatar_png: None, clear_avatar: true });
        let second = app.profiles.active.as_ref().unwrap();
        assert_ne!(second.id, first);
        assert_eq!(second.allegiance, Allegiance::Core);
        assert_eq!(second.motto, "For the Core", "a new profile keeps its motto");
        assert!(!app.profiles.data_dir(root.clone()).join("progress.toml").exists());
        assert_eq!(app.config.audio.music, 0.25, "new profiles inherit preferences, not progress");
        app.skins.shutdown();
        drop((ctx, app));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn switching_profiles_keeps_settings_and_shared_content_separate() {
        use ta_config::profiles::{Allegiance, ProfileStore};
        let root = temp_dir("profile_switch");
        let profiles = ProfileStore::open(&root).unwrap();
        let mut seed = Config::default();
        seed.audio.music = 0.2;
        let first = profiles.create("First", Allegiance::Arm, None, &seed).unwrap();
        seed.audio.music = 0.8;
        let second = profiles.create("Second", Allegiance::Core, None, &seed).unwrap();
        profiles.select(&first.id).unwrap();
        let (ctx, mut app) = launcher(&root.join("config.toml"), &[]);
        app.skins.shutdown();
        assert_eq!(app.config.audio.music, 0.2);
        app.config.audio.music = 0.3;
        assert!(app.switch_profile(&second.id));
        assert_eq!(app.config.audio.music, 0.8);
        assert_eq!(app.config.gameplay.player_name, "Second");
        assert_eq!(app.store.dir(), root);
        assert_eq!(app.profiles.data_dir(root.clone()), profiles.data_dir(&second.id).unwrap());
        assert_eq!(Config::try_load_from(&profiles.config_path(&first.id).unwrap()).unwrap().audio.music, 0.3);
        app.skins.shutdown();
        assert!(app.switch_profile(&first.id));
        assert_eq!(app.config.audio.music, 0.3);
        assert_eq!(app.profiles.active.as_ref().unwrap().allegiance, Allegiance::Arm);
        let before = app.store.path.clone();
        assert!(!app.switch_profile("../bad-id"));
        assert_eq!(app.store.path, before);
        app.skins.shutdown();
        drop((ctx, app));
        std::fs::remove_dir_all(root).unwrap();
    }

    fn text_shapes(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => texts.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
            egui::Shape::Vec(shapes) => for shape in shapes { text_shapes(shape, texts); },
            _ => {}
        }
    }

    /// The Supreme Commander import is offered to every player: the Maps and Mods pages have their
    /// SUPREME COMMANDER… behind the "..." with experimental features off, as they come, and the
    /// dialog opens at either tab (and from `--show`).
    #[test]
    fn the_supreme_commander_import_is_shown_to_every_player() {
        let dir = temp_dir("supcom_for_everyone");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let (mut player, _, _) = driven::Driven::new("supcom_for_everyone", &["First"], vec2(1120.0, 720.0));
        assert!(!player.app.config.launcher.experimental_features, "off as they come");
        for page in [Page::Maps, Page::Mods] {
            player.app.open_page(page);
            player.settle();
            assert!(!player.says("SUPREME COMMANDER…"));
            player.click("MORE");
            player.settle();
            assert!(player.says("RESCAN") && player.says("SUPREME COMMANDER…"), "{page:?}: {:?}", player.words.iter().map(|word| &word.text).collect::<Vec<_>>());
            player.tap(egui::Key::Escape);
        }
        player.done();
        let open = |app: &mut LauncherApp, tab: crate::supcom::Tab| app.apply(Action::SupcomOpen(tab), &eframe::Frame::_new_kittest());
        for tab in crate::supcom::Tab::ALL {
            open(&mut app, tab);
            assert!(app.supcom.open && app.supcom.tab == tab, "{tab:?}");
            app.supcom.close();
        }
        app.skins.shutdown();
        drop((ctx, app));
        let (_ctx, mut app) = launcher(&dir.join("config_run.toml"), &["--pretend-missing", "--page", "maps", "--show", "supcom"]);
        app.skins.shutdown();
        app.show("supcom");
        assert!(app.supcom.open);
        app.supcom.close();
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn footer_places_copyright_at_right_without_showing_configuration_paths() {
        let dir = temp_dir("footer_layout");
        let (ctx, mut app) = launcher(&dir.join("private-player-config.toml"), &["--pretend-missing"]);
        // (Nothing going on, the skins' loading neither: a narrow footer has its row for that first,
        // `the_footer_is_one_row_at_every_width`.)
        app.skins.shutdown();
        for width in [470.0, 700.0, 1120.0] {
            let mut texts = Vec::new();
            for _ in 0..3 {
                let mut output = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 700.0))), ..Default::default() }, |ui| app.footer(ui, width < 900.0));
                output.textures_delta.clear();
                texts.clear();
                for shape in output.shapes { text_shapes(&shape.shape, &mut texts); }
            }
            let (_, copyright) = texts.iter().find(|(text, _)| text == "Total Annihilation is © its respective owners.").expect("copyright stays visible");
            assert!(copyright.max.x <= width - 8.0 && copyright.max.x >= width - 45.0, "copyright aligned to right at {width}: {copyright:?}");
            assert!(copyright.max.y <= 700.0, "copyright clipped: {copyright:?}");
            assert!(!texts.iter().any(|(text, _)| text.contains("private-player-config") || text == "CONFIG"));
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One row at every width, whatever there is to say in it: with little width the owners' line gives way to
    /// what is going on, and comes back once there is room for it again.
    #[test]
    fn the_footer_is_one_row_at_every_width() {
        let dir = temp_dir("footer_row");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let frame = |app: &mut LauncherApp, width: f32| {
            let (mut texts, mut tall) = (Vec::new(), 0.0);
            for _ in 0..3 {
                let mut output = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 400.0))), ..Default::default() }, |ui| {
                    let before = ui.available_height();
                    app.tray_tick(&ctx);
                    app.footer(ui, width < 900.0);
                    tall = before - ui.available_height();
                });
                output.textures_delta.clear();
                texts.clear();
                for shape in output.shapes { text_shapes(&shape.shape, &mut texts); }
            }
            (texts, tall)
        };
        for busy in [false, true] {
            if busy {
                app.supcom.look.canned = Some(std::sync::Arc::new(|| (crate::supcom::Found::default(), Default::default())));
                app.supcom.pretend_importing(&[]);
            }
            for width in [420.0, 470.0, 560.0, 626.0, 684.0, 760.0, 1120.0] {
                app.store.status = SaveStatus::Saved(std::time::Instant::now());
                let (texts, tall) = frame(&mut app, width);
                assert!(tall <= 48.5, "{width}, busy {busy}: {tall} tall");
                let has = |words: &str| texts.iter().any(|(text, _)| text.contains(words));
                assert!(has("ALL CHANGES SAVED") && has("SUPREME") == busy, "{width}, busy {busy}: {texts:?}");
                assert!(has("respective owners") || (busy && width < 700.0) || width < 470.0, "{width}, busy {busy}: {texts:?}");
                for (i, (one, at)) in texts.iter().enumerate() {
                    assert!(at.right() <= width, "{width}, busy {busy}: {one} at {at:?} is cut");
                    for (other, there) in &texts[i + 1..] {
                        assert!(one == other || !at.shrink(0.5).intersects(there.shrink(0.5)), "{width}, busy {busy}: {one} at {at:?} over {other} at {there:?}");
                    }
                }
            }
        }
        app.supcom.stop();
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unified_play_control_keeps_readiness_inside_its_target() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for width in [168.0, 214.0, 270.0] {
            for state in [widgets::PlayState::Ready, widgets::PlayState::Starting, widgets::PlayState::Running, widgets::PlayState::Unavailable] {
                let mut button = Rect::NOTHING;
                let mut output = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 180.0))), ..Default::default() }, |ui| {
                    button = widgets::play_button_width(ui, state, width).rect;
                });
                output.textures_delta.clear();
                let mut texts = Vec::new();
                for shape in output.shapes { text_shapes(&shape.shape, &mut texts); }
                let expected = match state { widgets::PlayState::Ready => "GAME DATA VERIFIED", widgets::PlayState::Starting => "DEPLOYING", widgets::PlayState::Running => "GAME RUNNING", _ => "ORIGINAL GAME NOT FOUND" };
                let (_, bounds) = texts.iter().find(|(text, _)| text == expected).expect("readiness inside the button");
                assert!(button.contains_rect(*bounds), "{width}: readiness {bounds:?} outside button {button:?}");
            }
        }
    }

    #[test]
    fn enlarged_launcher_uses_compact_navigation_and_keeps_settings_reachable() {
        let dir = temp_dir("accessibility_scale");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        // (A game found: the rail's PLAY is there, under the pages.)
        use_fake_game(&mut app, &dir);
        app.config.gameplay.ui_scale = 2.0;
        app.config.gameplay.reduced_motion = true;
        app.page = Page::Settings;
        app.settings_view.open(ta_ui::settings::Category::Accessibility);
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..4 {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(470.0, 300.0))), ..Default::default() };
            ctx.run_ui(raw, |ui| app.ui(ui, &mut frame)).drop_without_applying_deltas();
        }
        assert_eq!(ctx.zoom_factor(), 2.0);
        assert!(compact_layout(vec2(470.0, 300.0)));
        assert!(!compact_layout(vec2(1120.0, 720.0)));
        assert_eq!(app.settings_view.category(), ta_ui::settings::Category::Accessibility);
        // Every page's item in the rail is in view and answers a click, the scale changed back on
        // Settings among them: in the compact rail at 200% (the smallest window, 940 x 600 pixels,
        // and a 1080p laptop's at 150% maximised), and in the full one where it gets short, PLAY
        // under the pages (never over them: ABOUT under it launched the game), either side of the
        // compact layout's threshold.
        let mut run = |app: &mut LauncherApp, screen: Rect, events: Vec<egui::Event>| {
            let raw = RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
            output
        };
        // (The page shown: its item in the rail, as the rail marks it for a pad, whole in view: what
        // egui lets the pointer reach of it is all of it.)
        let shown_whole = |ctx: &egui::Context| {
            // (The rail's own item: the pad's first focus is the page's main action where it has
            // one, PLAY on the Play page, which may be below the fold of a small window.)
            let item = crate::pad::shown_page_item(ctx).and_then(|id| ctx.read_response(id)).expect("the rail's item of the page shown");
            (item.interact_rect.height() >= item.rect.height() - 0.5 && item.rect.height() >= 19.5, item.rect)
        };
        for (scale, size) in [(2.0, vec2(470.0, 300.0)), (2.0, vec2(640.0, 333.0)), (1.0, vec2(1120.0, 639.0)),
            (1.0, vec2(900.0, 640.0)), (1.0, vec2(1280.0, 650.0)), (1.0, vec2(1280.0, 667.0)), (1.0, vec2(1120.0, 680.0)), (1.0, vec2(1120.0, 720.0))]
        {
            app.config.gameplay.ui_scale = scale;
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            for page in PAGES {
                // (No work under way: the footer's chips take no row of their own; see below.)
                app.skins.shutdown();
                // (From another page: the rail's PLAY shows on any but Play's own.)
                app.page = if page == Page::Settings { Page::Benchmark } else { Page::Settings };
                let mut output = run(&mut app, screen, Vec::new());
                for _ in 0..2 {
                    output = run(&mut app, screen, Vec::new());
                }
                let nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
                let bounds = |node: &egui::accesskit::Node| node.bounds().map(|b| Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)));
                let labels: Vec<&str> = PAGES.iter().map(|&p| page_label(p)).collect();
                let items: Vec<(String, Rect)> = nodes.iter()
                    .filter(|(_, node)| node.toggled().is_some() && node.label().is_some_and(|label| labels.contains(&label)))
                    .filter_map(|(_, node)| Some((node.label()?.to_string(), bounds(node)?))).collect();
                assert_eq!(items.len(), PAGES.len(), "{size:?} at {scale}: every page in the rail: {items:?}");
                let (_, item) = items.iter().find(|(label, _)| label == page_label(page)).expect("the page's item");
                assert!(item.height() >= 19.5 && screen.contains_rect(*item), "{page:?} at {size:?}, {scale}: whole and in the window: {item:?}");
                for (_, other) in &items {
                    assert!(other == item || !other.intersects(item.shrink(0.5)), "{page:?} at {size:?}: apart from the others");
                }
                // (The rail's PLAY, where it is, is apart from every page.)
                if let Some(play) = nodes.iter().find(|(_, node)| node.label().is_some_and(|label| label.starts_with("Play · "))).and_then(|(_, node)| bounds(node)) {
                    assert!(!play.intersects(item.shrink(0.5)), "{page:?} at {size:?}, {scale}: under PLAY: {item:?} {play:?}");
                }
                let at = item.center();
                run(&mut app, screen, vec![egui::Event::PointerMoved(at)]);
                run(&mut app, screen, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
                run(&mut app, screen, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
                assert_eq!(app.page, page, "a click on {page:?} at {size:?}, {scale} opens it");
                assert!(!app.game.is_running() && !matches!(app.game, GameState::Failed(_)), "nothing launched");
                let (whole, rect) = shown_whole(&ctx);
                assert!(whole, "{page:?} at {size:?}, {scale}: its item in view, whole: {rect:?}");
            }
        }
        // Shorter still (200% in the smallest window, the footer's chips on a row of their own as a
        // mod downloads): the rail scrolls, the page shown brought into view whole.
        app.config.gameplay.ui_scale = 2.0;
        app.skins.shutdown();
        app.installer.stages.insert("catalogue".into(), crate::getmods::Stage::Downloading { got: 40, total: 100, since: Instant::now() });
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(470.0, 300.0));
        for page in PAGES.into_iter().rev().chain(PAGES) {
            app.page = page;
            // (The scroll glides there over a moment.)
            for _ in 0..30 {
                run(&mut app, screen, Vec::new());
            }
            let (whole, rect) = shown_whole(&ctx);
            assert!(whole, "{page:?}: its item scrolled into view, whole: {rect:?}");
        }
        app.installer.stages.clear();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn enlarged_library_pages_can_scroll_past_the_toolbar_to_reach_their_cards() {
        let dir = temp_dir("library_accessibility_scale");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.config.gameplay.ui_scale = 2.0;
        app.config.gameplay.reduced_motion = true;
        ctx.set_zoom_factor(2.0);
        // The same page offset is available to ordinary mouse/touch scrolling.
        app.capture_scroll = Some(220.0);
        // (Of the mods to get, those the launcher can download come first.)
        for (page, card) in [(Page::Mods, ("mod_card", "totalmayhem")), (Page::Skins, ("skin_card", "reborn"))] {
            app.page = page;
            for _ in 0..5 {
                frame(&ctx, &mut app, RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(470.0, 300.0))), ..Default::default()
                });
            }
            let response = ctx.read_response(egui::Id::new(card)).expect("a card below the toolbar is rendered after scrolling");
            assert!(response.interact_rect.height() > 10.0 && response.interact_rect.width() > 10.0,
                "{page:?}: a card is visible and clickable inside the clipped viewport: {response:?}");
        }
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Runs every page for a few frames; a panic anywhere in the UI code fails the test.
    fn render_all_pages(ctx: &egui::Context, app: &mut LauncherApp) {
        let mut frame = eframe::Frame::_new_kittest();
        for (page, tab) in [(Page::Play, ModsTab::Library), (Page::Mods, ModsTab::Library), (Page::Mods, ModsTab::LoadOrder), (Page::Maps, ModsTab::Library), (Page::Skins, ModsTab::Library), (Page::Profile, ModsTab::Library), (Page::Settings, ModsTab::Library), (Page::Benchmark, ModsTab::Library), (Page::About, ModsTab::Library)] {
            app.page = page;
            app.mods_tab = tab;
            for _ in 0..3 {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))),
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| app.ui(ui, &mut frame)).drop_without_applying_deltas();
            }
        }
    }

    /// A launcher left alone in front settles (its idle animations still: no more frames asked
    /// for them) after a minute, and wakes at the next touch of the mouse; its ambient clock
    /// holds meanwhile, so nothing jumps when it wakes.
    #[test]
    fn a_launcher_left_alone_settles_and_wakes_at_a_touch() {
        let dir = temp_dir("settle");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut LauncherApp, time: f64, events: Vec<egui::Event>| {
            let raw = RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))), events, ..Default::default() };
            ctx.run_ui(raw, |ui| app.ui(ui, &mut frame)).drop_without_applying_deltas();
        };
        let moved = || vec![egui::Event::PointerMoved(pos2(600.0, 400.0))];
        run(&mut app, 0.0, moved());
        for k in 1..=20 {
            run(&mut app, k as f64 * 0.05, Vec::new());
        }
        assert!(!ta_ui::motion::still(&ctx), "moving a second after a touch");
        let ambient = app.ambient;
        assert!(ambient > 0.9, "its clock runs: {ambient}");
        run(&mut app, 30.0, Vec::new());
        assert!(!ta_ui::motion::still(&ctx), "still moving half a minute on");
        run(&mut app, SETTLE + 5.0, Vec::new());
        assert!(ta_ui::motion::still(&ctx), "settled after a minute alone");
        let held = app.ambient;
        run(&mut app, SETTLE + 9.0, Vec::new());
        assert_eq!(app.ambient, held, "its clock holds while settled");
        run(&mut app, SETTLE + 10.0, moved());
        assert!(!ta_ui::motion::still(&ctx), "awake at a touch");
        run(&mut app, SETTLE + 10.05, Vec::new());
        assert!(app.ambient > held && app.ambient - held < 0.2, "on from where it held: {held} -> {}", app.ambient);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_window_taller_than_the_screen_shrinks_to_fit() {
        let dir = temp_dir("fit");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        let mut frame = eframe::Frame::_new_kittest();
        // A 1080p laptop at 150%: 1280 x 720 points, the window's inside as tall as the screen.
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))), ..Default::default() };
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.monitor_size = Some(vec2(1280.0, 720.0));
        info.inner_rect = Some(Rect::from_min_size(egui::pos2(80.0, 31.0), vec2(1120.0, 720.0)));
        info.outer_rect = Some(Rect::from_min_size(egui::pos2(72.0, 0.0), vec2(1136.0, 759.0)));
        let mut run = |input: RawInput| {
            let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].commands.clone()
        };
        let commands = run(input);
        let size = commands.iter().find_map(|c| if let egui::ViewportCommand::InnerSize(s) = c { Some(*s) } else { None }).expect("resized");
        assert!(size.y + 39.0 + 56.0 <= 720.0 && size.y >= 600.0, "{size:?}");
        assert!(!commands.iter().any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_))), "fitting must keep the window on its current monitor");
        // Once only.
        assert!(!run(RawInput::default()).iter().any(|c| matches!(c, egui::ViewportCommand::InnerSize(_))));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fitting_an_enlarged_interface_keeps_native_window_bounds() {
        let dir = temp_dir("fit_scaled");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.config.gameplay.ui_scale = 2.0;
        ctx.set_zoom_factor(2.0);
        frame(&ctx, &mut app, RawInput::default());
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(560.0, 360.0))), ..Default::default() };
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.monitor_size = Some(vec2(640.0, 360.0));
        info.inner_rect = Some(Rect::from_min_size(pos2(700.0, 15.5), vec2(560.0, 360.0)));
        info.outer_rect = Some(Rect::from_min_size(pos2(696.0, 0.0), vec2(568.0, 379.5)));
        let output = frame(&ctx, &mut app, input);
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        let size = commands.iter().find_map(|c| if let egui::ViewportCommand::InnerSize(size) = c { Some(*size) } else { None }).expect("resized");
        assert!(size.x <= 624.0 && size.y <= 308.5, "must fit at 200%: {size:?}");
        assert!(!commands.iter().any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_))));
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A higher interface scale raises the window, and the least it may be made, to what the pages are laid
    /// out for in it, as far as the screen has room (at 200% the window it opens with left them half of
    /// that). The scale back down, it is as the player had it; one made another size meanwhile stays so. A
    /// maximised window stays as it is.
    #[test]
    fn the_window_grows_with_the_interface() {
        let dir = temp_dir("window_grows");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        // The window as its system has it, in pixels: the inside, the least it may be, and the screen it is
        // on, round it a frame 16 across and 39 down. It is told in the points of the frame before.
        struct Window { inside: egui::Vec2, least: egui::Vec2, screen: egui::Vec2, maximized: bool, asked: u32 }
        let run = |app: &mut LauncherApp, window: &mut Window, scale: f32| {
            app.config.gameplay.ui_scale = scale;
            for _ in 0..8 {
                let points = |pixels: egui::Vec2| pixels / ctx.zoom_factor();
                let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, points(window.inside))), ..Default::default() };
                let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
                info.monitor_size = Some(points(window.screen));
                info.inner_rect = Some(Rect::from_min_size(points(vec2(108.0, 131.0)).to_pos2(), points(window.inside)));
                info.outer_rect = Some(Rect::from_min_size(points(vec2(100.0, 100.0)).to_pos2(), points(window.inside + vec2(16.0, 39.0))));
                info.maximized = Some(window.maximized);
                let output = frame(&ctx, app, input);
                for command in &output.viewport_output[&egui::ViewportId::ROOT].commands {
                    match command {
                        egui::ViewportCommand::InnerSize(size) => (window.inside, window.asked) = (*size * ctx.zoom_factor(), window.asked + 1),
                        egui::ViewportCommand::MinInnerSize(size) => window.least = *size * ctx.zoom_factor(),
                        _ => {}
                    }
                }
            }
            (window.inside, window.least)
        };
        let mut window = Window { inside: vec2(1120.0, 720.0), least: egui::Vec2::ZERO, screen: vec2(2560.0, 1440.0), maximized: false, asked: 0 };
        let near = |(inside, least): (egui::Vec2, egui::Vec2), size: [f32; 2], at_least: [f32; 2]| {
            assert!((inside - egui::Vec2::from(size)).abs().max_elem() < 1.0 && (least - egui::Vec2::from(at_least)).abs().max_elem() < 1.0, "{inside:?}, at least {least:?}: not {size:?}, at least {at_least:?}");
        };
        near(run(&mut app, &mut window, 1.0), [1120.0, 720.0], [940.0, 600.0]);
        assert_eq!(window.asked, 0, "it fits");
        near(run(&mut app, &mut window, 2.0), [1880.0, 1200.0], [1880.0, 1200.0]);
        assert_eq!(window.asked, 1, "asked for once, by the new scale's own measures");
        near(run(&mut app, &mut window, 1.5), [1410.0, 900.0], [1410.0, 900.0]);
        near(run(&mut app, &mut window, 1.0), [1120.0, 720.0], [940.0, 600.0]);
        // Made another size at 200%: that is the player's own now.
        run(&mut app, &mut window, 2.0);
        window.inside = vec2(2000.0, 1250.0);
        near(run(&mut app, &mut window, 1.0), [2000.0, 1250.0], [940.0, 600.0]);
        // On a smaller screen it grows as far as there is room, above the taskbar.
        (window.inside, window.screen) = (vec2(1120.0, 720.0), vec2(1920.0, 1080.0));
        run(&mut app, &mut window, 1.25);
        near(run(&mut app, &mut window, 2.0), [1880.0, 977.0], [1880.0, 977.0]);
        // Maximised, only the least it may be made, for when it is no longer.
        (window.inside, window.maximized) = (vec2(1920.0, 1017.0), true);
        near(run(&mut app, &mut window, 1.0), [1920.0, 1017.0], [940.0, 600.0]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// In the narrow header (the smallest window; the interface at twice its size in one that cannot grow) the
    /// page's name is on one line or not there: wrapped, its words broke into letters, over the pipe and out
    /// at the top. In every language, on every page, with PLAY beside it.
    #[test]
    fn the_narrow_header_breaks_no_word() {
        driven::in_every_language("app::tests::the_narrow_header_breaks_no_word", || {
            let (mut launcher, _, _) = driven::Driven::new("narrow_header", &["Commander"], vec2(1120.0, 720.0));
            let folder = launcher.root.clone();
            use_fake_game(&mut launcher.app, &folder);
            launcher.app.config.gameplay.ui_scale = 2.0;
            for pixels in [vec2(1120.0, 720.0), vec2(1880.0, 1200.0)] {
                launcher.pixels = pixels;
                for page in PAGES {
                    launcher.app.open_page(page);
                    launcher.settle();
                    let header: Vec<_> = launcher.words.iter().filter(|word| word.rect.min.y < COMPACT_HEADER && !word.text.trim().is_empty()).collect();
                    assert!(page == Page::Play || header.iter().any(|word| word.text == ta_ui::i18n::t("PLAY")), "{page:?} at {pixels:?}: the header drawn: {header:?}");
                    for word in &header {
                        assert!(word.lines == 1 && word.rect.min.y >= 0.0 && word.rect.max.y <= COMPACT_HEADER, "{page:?} at {pixels:?}: {word:?}");
                    }
                    // (Embossed, a word is painted twice, a point apart.)
                    for (i, word) in header.iter().enumerate() {
                        let over = header[i + 1..].iter().find(|other| other.text != word.text && other.rect.shrink(1.0).intersects(word.rect.shrink(1.0)));
                        assert!(over.is_none(), "{page:?} at {pixels:?}: {over:?} over {word:?}");
                    }
                }
            }
            launcher.done();
        });
    }

    #[test]
    fn closing_retains_a_skin_selection_that_finishes_after_the_last_frame() {
        let dir = temp_dir("close_skin_selection");
        let path = dir.join("config.toml");
        let (_, mut app) = launcher(&path, &[]);
        app.skins.shutdown();
        app.skins.start(dir.join("skins"), crate::skins::Operation::SelectEnemy("builtin:navy".into()));
        app.on_exit(None);
        assert_eq!(Config::try_load_from(&path).unwrap().graphics.enemy_unit_skin, "builtin:navy");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn closing_applies_completed_mod_installs_before_saving_the_enabled_list() {
        use crate::getmods::Stage;
        for updated in [false, true] {
            let dir = temp_dir(if updated { "close_mod_update" } else { "close_mod_install" });
            let path = dir.join("config.toml");
            let (_, mut app) = launcher(&path, &["--pretend-missing"]);
            app.skins.shutdown();
            let entry = crate::catalogue::get("totalmayhem").unwrap();
            app.config.mods.enabled = vec!["unrelated-addon".into()];
            let folder = dir.join("mods").join(entry.id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = {:?}\nname = {:?}\n", entry.id, entry.name)).unwrap();
            if updated { app.updates_requested.insert(entry.id.into()); }
            // The install finished after the last UI frame; its completion has not yet
            // reached installs(), just as when shutdown waits for final publication.
            app.installer.stages.insert(entry.id.into(), Stage::Done { units: 3, maps: 0, id: entry.id.into() });
            app.installer.finished.push(entry.id.into());
            app.on_exit(None);
            let config = Config::try_load_from(&path).unwrap();
            assert_eq!(config.mods.enabled.contains(&entry.id.to_string()), !updated, "a first install turns on; an update preserves off");
            assert!(config.mods.enabled.contains(&"unrelated-addon".to_string()));
            drop(app);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn offline_startup_keeps_other_updates_and_does_not_start_requested_downloads() {
        let dir = temp_dir("offline_startup");
        let cache = dir.join("cache/updates");
        std::fs::create_dir_all(&cache).unwrap();
        let pending = cache.join("another-launcher.part");
        std::fs::write(&pending, "an active download").unwrap();
        let (_, mut app) = launcher(&dir.join("config.toml"), &["--get-mod", "totalmayhem"]);
        assert!(!app.installer.busy());
        assert!(pending.is_file(), "startup cannot delete another process's files");
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A report as a run of the benchmark writes one: the parts in turn on its timeline (the
    /// scenes' passes, the effects test), the settings test's levels, the reference pass; or as
    /// the first benchmark wrote one (`first`: three battles).
    fn sample_report(when: u64, first: bool) -> ta_config::benchmark::Report {
        use ta_config::benchmark::{CONTENT, Effect, EffectRun, FIRST_PARTS, FULL_PARTS, LEVELS, LevelRun, Memory, Part, PassTime, Report, Sample, Stats, System};
        let stats = |fps: f32, units: u32| Stats { frames: 4000, fps, low1: fps * 0.7, low01: fps * 0.6, frame_ms: 1000.0 / fps, frame_p99: 1400.0 / fps, frame_p50: 1000.0 / fps, frame_p90: 1200.0 / fps, hitches: (fps < 80.0) as u32 * 3, cpu_ms: 4.0, gpu_ms: 900.0 / fps, tick_ms: units as f32 / 900.0, ticks_per_second: 30.0, units };
        let ids: &[&str] = if first { &FIRST_PARTS } else { &FULL_PARTS };
        let passes = |fps: f32| ["shadow", "scene", "reflection", "water and effects", "bloom"].iter().zip([0.1, 0.55, 0.12, 0.08, 0.02]).map(|(pass, share)| PassTime { pass: pass.to_string(), ms: 900.0 / fps * share }).collect();
        let parts: Vec<Part> = ids.iter().enumerate().map(|(i, id)| {
            let fps = 60.0 + i as f32 * 10.0;
            Part { id: id.to_string(), start: i as f32 * 30.0, seconds: 30.0, stats: stats(fps, match *id { "cinder" => 3544, "swarm" => 20_000, _ => 213 }), passes: if first { Vec::new() } else { passes(fps) }, picture: None }
        }).collect();
        let timeline = (0..640).map(|k| Sample { t: k as f32 * 0.25, part: (k * ids.len() / 640) as u8, fps: 80.0 + (k % 37) as f32, low: 60.0, cpu_ms: 4.0, gpu_ms: 9.0, tick_ms: 0.5, units: 213 }).collect();
        let effects = if first { Vec::new() } else { Effect::ALL.iter().zip([10.0, 8.6, 9.2, 8.1, 10.3, 7.1, 9.1, 10.2, 10.3, 7.9]).map(|(&effect, gpu_ms)| EffectRun { effect, stats: Stats { gpu_ms, frame_ms: gpu_ms + 1.0, ..stats(90.0, 199) } }).collect() };
        Report {
            format: if first { 1 } else { 2 },
            content: if first { 0 } else { CONTENT },
            version: env!("CARGO_PKG_VERSION").into(),
            when,
            effects,
            histogram: if first { Vec::new() } else { vec![900, 1400, 800, 120, 40, 10, 3] },
            system: System { gpu: "NVIDIA GeForce RTX 4080".into(), backend: "Vulkan".into(), driver: "NVIDIA 617.42".into(), cpu: "AMD Ryzen 9 5950X 16-Core Processor".into(), threads: 32, ram_mb: 65_461, vram_mb: 16_048 },
            width: 3840,
            height: 2160,
            refresh_hz: 120.0,
            parts,
            timeline,
            levels: LEVELS.iter().zip([200.0, 90.0, 72.0, 66.0]).map(|(&level, fps)| LevelRun { level, stats: stats(fps, 199) }).collect(),
            reference: stats(146.0, 199),
            reference_scale: 0.5,
            tested_msaa: 8,
            memory: Memory { peak_mb: 1_575, bandwidth_gbs: 40.6, latency_ns: 100.0 },
            gpu_timed: true,
            ..Default::default()
        }
    }

    /// The Benchmark page with reports (one shown, the others earlier), while a run is under
    /// way, and after one that left none; its recommendation applied.
    #[test]
    fn the_benchmark_page_shows_its_reports() {
        let dir = temp_dir("benchmark");
        std::fs::create_dir_all(dir.join("benchmarks")).unwrap();
        for when in [1_790_000_000, 1_791_000_000] {
            std::fs::write(dir.join("benchmarks").join(format!("benchmark-{when}.json")), serde_json::to_string(&sample_report(when, when == 1_790_000_000)).unwrap()).unwrap();
        }
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        assert_eq!(app.benchmarks.runs.len(), 2);
        assert_eq!(app.benchmarks.report().map(|r| r.when), Some(1_791_000_000), "the newest shown");
        app.page = Page::Benchmark;
        for _ in 0..3 {
            frame(&ctx, &mut app, RawInput::default());
        }
        // A pointer over the run's chart: its values.
        frame(&ctx, &mut app, RawInput { events: vec![egui::Event::PointerMoved(egui::pos2(700.0, 900.0))], ..Default::default() });
        app.benchmarks.shown = 1;
        app.benchmarks.stopped = Some("The benchmark was stopped before its end.".into());
        frame(&ctx, &mut app, RawInput::default());
        // A computer that told nothing of its memory or processor (outside Windows, some of it):
        // shown as not known, scored as enough memory.
        if let Some((_, r)) = app.benchmarks.runs.get_mut(1) {
            (r.system.ram_mb, r.system.cpu, r.memory.peak_mb) = (0, String::new(), 0);
            let mut enough = r.clone();
            enough.system.ram_mb = 32_768;
            assert_eq!(r.scores().ram, enough.scores().ram);
        }
        frame(&ctx, &mut app, RawInput::default());
        // The recommendation applied: Ultra's and High's slowest frames (46 and 50 a second)
        // fall short of 60, Medium's (63) hold: Medium; the unit limit no higher than it was.
        let rec = app.benchmarks.report().unwrap().recommend();
        assert_eq!(rec.level, ta_config::Preset::Medium);
        let limit = app.config.gameplay.unit_limit;
        let file = app.benchmarks.report_path().unwrap().to_path_buf();
        // (The run's graphics card is the one the game last started on: its settings apply.)
        app.config.graphics.gpu = app.benchmarks.report().unwrap().system.gpu.clone();
        app.push(Action::ApplyRecommendation(file));
        frame(&ctx, &mut app, RawInput::default());
        assert!(rec.applied(&app.config.graphics, app.config.gameplay.unit_limit));
        assert_eq!(app.config.graphics.preset, ta_config::Preset::Medium);
        assert_eq!(app.config.gameplay.unit_limit, limit.min(rec.unit_limit));
        // No reports: what the benchmark does.
        let empty = temp_dir("benchmark_none");
        let (ctx, mut app) = launcher(&empty.join("config.toml"), &["--pretend-missing"]);
        app.page = Page::Benchmark;
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.benchmarks.report().is_none());
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(empty);
    }

    #[test]
    fn pages_render_without_an_install() {
        let dir = temp_dir("missing");
        let path = dir.join("config.toml");
        let show = |app: &mut LauncherApp| app.settings_view.open(ta_ui::settings::Category::Display);
        // The first start sets up for this computer (written once that settles, however long
        // the pages take to draw): showing them changes nothing more.
        let (ctx, mut app) = launcher(&path, &["--pretend-missing"]);
        assert!(app.detection.install().is_none());
        show(&mut app);
        let set_up = app.config.clone();
        render_all_pages(&ctx, &mut app);
        assert!(app.config == set_up, "merely showing the pages must not change settings");
        app.store.save_now(&mut app.config);
        // A later start has nothing to set up: past the save delay, nothing has been written.
        let written = std::fs::read(&path).unwrap();
        let (ctx, mut app) = launcher(&path, &["--pretend-missing"]);
        show(&mut app);
        render_all_pages(&ctx, &mut app);
        std::thread::sleep(crate::persist::SAVE_DELAY);
        render_all_pages(&ctx, &mut app);
        assert_eq!(app.store.status, SaveStatus::Unchanged);
        assert!(std::fs::read(&path).unwrap() == written, "merely showing the pages must not write settings");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pages_render_with_invalid_folder_mod_problems_and_launch_errors() {
        let dir = temp_dir("problems");
        let empty_game = dir.join("empty_game");
        std::fs::create_dir_all(&empty_game).unwrap();
        let mods = dir.join("mods");
        for (name, manifest) in [
            ("needs_base", "id = \"needs_base\"\nname = \"Needs Base\"\ndepends = [\"basics\"]\n"),
            ("basics", "id = \"basics\"\nname = \"Basics\"\n"),
            ("broken", "id = \n"),
        ] {
            std::fs::create_dir_all(mods.join(name)).unwrap();
            std::fs::write(mods.join(name).join("mod.toml"), manifest).unwrap();
        }
        std::fs::write(
            dir.join("config.toml"),
            format!("game_dir = '{}'\n[mods]\nenabled = [\"needs_base\", \"gone\"]\n", empty_game.display()),
        )
        .unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        assert!(matches!(app.detection.result, Err(InstallError::Invalid { .. })));
        assert_eq!(app.mods.problems.len(), 1, "{:?}", app.mods.problems);
        assert!(matches!(app.mods.resolution, modlist::Resolution::Err(_)));
        app.browse_error = Some((dir.clone(), vec!["totala1.hpi".into()]));
        app.notify("Test notice", GREEN);
        render_all_pages(&ctx, &mut app);

        // Launch feedback cards are shown on the Play page of a valid install.
        let fake_game = dir.join("fake_game");
        std::fs::create_dir_all(&fake_game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(fake_game.join(file), b"").unwrap();
        }
        app.detection = detect::detect(Some(&fake_game), true);
        assert!(app.detection.install().is_some());
        app.game = GameState::Failed("ta-reborn.exe was not found".into());
        render_all_pages(&ctx, &mut app);
        app.game = GameState::Exited { code: Some(3), success: false, ran_for: Duration::from_secs(2), started: SystemTime::now(), log: None, crash: None, error: Some("no suitable GPU adapter found".into()), api: None };
        render_all_pages(&ctx, &mut app);
        // A crash, with its report: the card says so and offers the report.
        app.game = GameState::Exited {
            code: Some(101),
            success: false,
            ran_for: Duration::from_secs(600),
            started: SystemTime::now(),
            log: Some(dir.join("game.log")),
            crash: Some(launch::Crash { report: dir.join("crash.txt"), message: "panicked at src/app.rs:1:1: boom".into(), replay: None }),
            error: None,
            api: Some(launch::GraphicsApi::Vulkan),
        };
        render_all_pages(&ctx, &mut app);

        // An unreadable settings file is reported on the Settings page and in the status bar.
        // (The launcher above let go first: a save of its settings under way on its worker
        // would write over the broken file.)
        drop(app);
        std::fs::write(dir.join("config.toml"), "vsync = = maybe").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        assert!(app.store.load_error.is_some());
        render_all_pages(&ctx, &mut app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One frame with `input` (the screen's size filled in).
    fn frame(ctx: &egui::Context, app: &mut LauncherApp, mut input: RawInput) -> egui::FullOutput {
        let mut frame = eframe::Frame::_new_kittest();
        input.screen_rect.get_or_insert(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0)));
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        });
        output.textures_delta.clear();
        output
    }

    /// `key` pressed and let go (held down since the last time, an Escape closes no dialog).
    fn key(key: egui::Key, modifiers: egui::Modifiers) -> RawInput {
        RawInput { events: [true, false].map(|pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }).to_vec(), ..Default::default() }
    }

    /// `key` going down, or let go of: down again without that it is taken for held, and repeating.
    fn key_down(key: egui::Key) -> RawInput {
        RawInput { events: vec![egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], ..Default::default() }
    }

    fn key_up(key: egui::Key) -> RawInput {
        RawInput { events: vec![egui::Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: egui::Modifiers::NONE }], ..Default::default() }
    }

    /// A file dropped on the window, as the backend hands it over.
    #[derive(Debug)]
    struct Dropped(PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }

    fn dropped(path: &Path) -> RawInput {
        RawInput { dropped_files: vec![std::sync::Arc::new(Dropped(path.to_path_buf()))], ..Default::default() }
    }

    /// Ctrl+2 goes to the mods, Ctrl+4 to About; F5 on the Play page looks for the game again;
    /// nothing is taken while a text field has the keyboard.
    #[test]
    fn shortcut_help_blocks_navigation_and_page_search_until_dismissed() {
        let dir = temp_dir("shortcut_help");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        frame(&ctx, &mut app, RawInput::default());
        frame(&ctx, &mut app, key(egui::Key::F1, egui::Modifiers::NONE));
        assert!(app.show_shortcuts);
        frame(&ctx, &mut app, key(egui::Key::Num2, egui::Modifiers::COMMAND));
        assert_eq!(app.page, Page::Play);
        frame(&ctx, &mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        assert!(!app.show_shortcuts);
        frame(&ctx, &mut app, RawInput::default());
        frame(&ctx, &mut app, key(egui::Key::Num2, egui::Modifiers::COMMAND));
        assert_eq!(app.page, Page::Mods);
        frame(&ctx, &mut app, key(egui::Key::F, egui::Modifiers::COMMAND));
        assert!(ctx.egui_wants_keyboard_input());
        frame(&ctx, &mut app, key(egui::Key::F1, egui::Modifiers::NONE));
        assert!(app.show_shortcuts, "F1 remains available while searching");
        app.mod_library.query = "keep this search".into();
        frame(&ctx, &mut app, key(egui::Key::F, egui::Modifiers::COMMAND));
        frame(&ctx, &mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        assert!(!app.show_shortcuts);
        assert_eq!(app.mod_library.query, "keep this search");
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn help_does_not_focus_settings_search_and_missing_game_keeps_update_controls() {
        let dir = temp_dir("help_settings_update");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.page = Page::Settings;
        app.show_shortcuts = true;
        frame(&ctx, &mut app, key(egui::Key::F, egui::Modifiers::COMMAND));
        assert!(!ctx.egui_wants_keyboard_input(), "the covered settings search must not acquire focus");
        frame(&ctx, &mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        assert!(!app.show_shortcuts);
        app.show("update");
        app.push(Action::ShowUpdate);
        frame(&ctx, &mut app, RawInput::default());
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.page, Page::Play);
        assert!(!app.focus_update, "the update card must be rendered and consume the reveal request even without game data");
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A pad works the launcher (its state as the pads' thread feeds it, the frames as the input
    /// hook runs them): the bumpers turn the pages, not under a dialog; the d-pad moves the
    /// focus down a long page, each control it reaches scrolled into view; B goes back.
    #[test]
    fn a_pad_turns_the_pages_and_keeps_the_focus_in_view() {
        use crate::pad::Reading;
        use gilrs::Button;
        let dir = temp_dir("pad");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0));
        let mut pad = crate::pad::State::default();
        let mut time = 0.0;
        let mut step = |app: &mut LauncherApp, readings: &[Reading]| {
            time += 0.05;
            let focused = ctx.memory(|m| m.focused());
            // (As the input hook has it: the first move to the page's main action, but under a dialog.)
            let first = if app.modal_open(&ctx) { None } else { crate::pad::first_focus(&ctx) };
            let f = pad.frame(readings, time, None, None, screen.size(), focused, first, ctx.text_edit_focused(), 0.18, 1.0);
            app.pad_pages += f.pages;
            frame(&ctx, app, RawInput { events: f.events, screen_rect: Some(screen), ..Default::default() });
        };
        let press = |button| [Reading::Pressed(button), Reading::Released(button)];
        step(&mut app, &[]);
        for _ in 0..3 {
            step(&mut app, &press(Button::RightTrigger));
        }
        assert_eq!(app.page, Page::Skins);
        step(&mut app, &press(Button::LeftTrigger));
        assert_eq!(app.page, Page::Maps);
        for _ in 0..12 {
            step(&mut app, &press(Button::RightTrigger));
        }
        assert_eq!(app.page, Page::About, "the last page: no further");
        // Under a dialog the bumpers do nothing.
        app.show_shortcuts = true;
        step(&mut app, &press(Button::LeftTrigger));
        assert_eq!(app.page, Page::About);
        step(&mut app, &press(Button::East));
        assert!(!app.show_shortcuts, "B closes the dialog");
        // Into the graphics settings (down the categories, right into their controls), then down
        // them, far past the window's foot: every control the focus reaches is in view.
        app.open_page(Page::Settings);
        app.settings_view.open(ta_ui::settings::Category::Graphics);
        step(&mut app, &[]);
        let mut go = |app: &mut LauncherApp, button| {
            step(app, &press(button));
            for _ in 0..3 {
                step(app, &[]);
            }
            let id = ctx.memory(|m| m.focused())?;
            let rect = ctx.read_response(id).map(|r| r.rect).expect("the focused control is laid out");
            assert!(rect.top() >= -1.0 && rect.bottom() <= screen.bottom() + 1.0, "the control with the focus is in view: {rect:?}");
            Some((id, rect))
        };
        // (From nothing to the page's item in the rail, never the header's link out; right into the
        // page, up to the settings' search: a text field, which the d-pad leaves with Tab, to the
        // first category; right into its controls.)
        let anchor = crate::pad::first_focus(&ctx).expect("the rail marks the page shown");
        let (first, at) = go(&mut app, Button::DPadDown).expect("the first move gives a control the focus");
        assert_eq!(first, anchor, "the page's own item in the rail");
        assert!(at.right() <= NAV_WIDTH && at.top() > 84.0, "in the rail, not the header: {at:?}");
        go(&mut app, Button::DPadRight).expect("into the page");
        for _ in 0..12 {
            if ctx.text_edit_focused() {
                break;
            }
            go(&mut app, Button::DPadUp);
        }
        assert!(ctx.text_edit_focused(), "the settings' search");
        let (_, category) = go(&mut app, Button::DPadDown).expect("the first category");
        assert!(!ctx.text_edit_focused(), "the d-pad left the search");
        go(&mut app, Button::DPadRight).expect("a control has the focus");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..30 {
            if let Some((id, rect)) = go(&mut app, Button::DPadDown) {
                // (From the last of them on to the category that stands lower, beside them.)
                if rect.left() <= category.right() {
                    break;
                }
                seen.insert(id);
            }
        }
        assert!(seen.len() > 12, "the d-pad went down the controls: {}", seen.len());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keys_go_to_the_pages() {
        let dir = temp_dir("keys");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        frame(&ctx, &mut app, RawInput::default());
        // (Ctrl and the page's place in the rail.)
        for (k, page) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8].into_iter().zip(PAGES).rev() {
            frame(&ctx, &mut app, key(k, egui::Modifiers::COMMAND));
            assert_eq!(app.page, page, "{k:?}");
        }
        assert_eq!(app.page, Page::Play);
        frame(&ctx, &mut app, key(egui::Key::F5, egui::Modifiers::NONE));
        assert!(app.last_notice().is_some_and(|n| n.color == RED), "rescanned: still not found");
        // (Enter plays only with the game found.)
        frame(&ctx, &mut app, key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(matches!(app.game, GameState::Idle));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_map_library_shows_cards_and_rows_and_the_keys_and_clicks_choose_and_open_maps() {
        let dir = temp_dir("map_library_page");
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        crate::maps::tests::write_map_archive(&dir.join("mods/new-maps.ufo"));
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.page = Page::Maps;
        app.visit_maps();
        // (A narrow page: the details take the library's place when a map is opened.)
        let narrow = || RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720.0, 640.0))), ..Default::default() };
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < deadline && !(app.maps.ready() && !app.maps.selected.is_empty()) {
            frame(&ctx, &mut app, narrow());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.maps.ready() && !app.maps.selected.is_empty(), "the maps, their pictures and the chosen one's come in");
        assert!(app.maps.catalogue.entries.iter().any(|entry| entry.layer == "new-maps" && entry.stem == "moon"));
        frame(&ctx, &mut app, narrow());
        let visible = app.maps.visible(&app.config.maps);
        let card = |app: &LauncherApp, at: usize| egui::Id::new(("map_card", &app.maps.catalogue.entries[visible[at]].key));
        let first = ctx.read_response(card(&app, 0)).expect("the first card is drawn");
        assert!(first.rect.width() >= 160.0, "cards keep their least width: {:?}", first.rect);
        // The keys move from card to card, choosing each.
        ctx.memory_mut(|memory| memory.request_focus(card(&app, 0)));
        frame(&ctx, &mut app, narrow());
        frame(&ctx, &mut app, RawInput { screen_rect: narrow().screen_rect, ..key(egui::Key::ArrowRight, egui::Modifiers::NONE) });
        frame(&ctx, &mut app, narrow());
        assert_eq!(app.maps.selected, app.maps.catalogue.entries[visible[1]].key, "the arrow keys choose the next card");
        assert!(!app.maps.details_open, "moving with the keys does not open a map");
        // A click opens the map's details in the library's place; Escape goes back.
        let second = ctx.read_response(card(&app, 1)).unwrap().rect.center();
        for pressed in [true, false] {
            frame(&ctx, &mut app, RawInput { events: vec![egui::Event::PointerMoved(second), egui::Event::PointerButton { pos: second, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }],
                screen_rect: narrow().screen_rect, ..Default::default() });
        }
        assert!(app.maps.details_open);
        ctx.memory_mut(|memory| memory.stop_text_input());
        ctx.memory_mut(|memory| if let Some(id) = memory.focused() { memory.surrender_focus(id) });
        frame(&ctx, &mut app, RawInput { screen_rect: narrow().screen_rect, ..key(egui::Key::Escape, egui::Modifiers::NONE) });
        assert!(!app.maps.details_open, "Escape goes back to the library");
        // The list draws a row for each map.
        app.maps.view = crate::maps::View::List;
        frame(&ctx, &mut app, narrow());
        frame(&ctx, &mut app, narrow());
        let row = ctx.read_response(card(&app, 0)).expect("the first row is drawn");
        assert!((row.rect.height() - 58.0).abs() < 0.5, "{:?}", row.rect);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The tested release of an installed catalogue mod, dropped on the window (to repair or
    /// re-import it, as a failed download advises), is an update of it: it keeps its on or off
    /// and leaves the other conversions as they are, as an update from the card does.
    #[test]
    fn a_dropped_release_of_an_installed_mod_is_its_update() {
        let dir = temp_dir("dropped_release_update");
        let entry = crate::catalogue::MODS.iter().find(|entry| entry.file.is_some()).unwrap();
        let folder = dir.join("mods").join(entry.id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{}\"\nname = \"{}\"\nversion = \"0.1\"\n", entry.id, entry.name)).unwrap();
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        assert!(app.mods.get(entry.id).is_some());
        let release = dir.join("downloaded release.zip");
        std::fs::File::create(&release).unwrap().set_len(entry.file.unwrap().bytes).unwrap();
        app.install_package(&release, Terms::default());
        assert!(app.updates_requested.contains(entry.id), "an update, as the card's");
        app.installer.cancel(entry.id);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package the player brings, named like a mod installed already (their own hand-made
    /// folder, or a catalogue mod's tested release that this file is not), takes its place only
    /// once asked: nothing is installed meanwhile. One of a new id installs at once.
    #[test]
    fn a_dropped_package_over_an_installed_mod_asks_first() {
        let dir = temp_dir("dropped_package_replace");
        let folder = dir.join("mods").join("myunits");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), "id = \"myunits\"
name = \"My Units\"
version = \"2\"
").unwrap();
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let package = dir.join("MyUnits.zip");
        std::fs::write(&package, b"not opened before it is asked").unwrap();
        app.install_package(&package, Terms::default());
        assert!(app.confirm_replace.front().is_some_and(|question| question.id() == "myunits"), "asked first");
        assert!(!app.installer.stages.contains_key("myunits"), "nothing installed meanwhile");
        app.confirm_replace.clear();
        let other = dir.join("Other Units.zip");
        std::fs::write(&other, b"x").unwrap();
        app.install_package(&other, Terms::default());
        assert!(app.confirm_replace.is_empty(), "a new mod is not asked about");
        app.installer.cancel("otherunits");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_update_keeps_a_mod_on_or_off_and_a_first_install_turns_it_on() {
        use crate::getmods::Stage;
        let dir = temp_dir("install_on_off");
        let entry = crate::catalogue::get("totalmayhem").unwrap();
        let folder = dir.join("mods").join(entry.id);
        let install = |folder: &Path| {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{}\"
name = \"{}\"
", entry.id, entry.name)).unwrap();
        };
        install(&folder);
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.config.mods.enabled.clear();
        assert!(app.mods.get(entry.id).is_some());
        let finish = |app: &mut LauncherApp| {
            // (As asked for: an update while installed.)
            if app.mods.get(entry.id).is_some() {
                app.updates_requested.insert(entry.id.to_string());
            }
            app.installer.stages.insert(entry.id.into(), Stage::Done { units: 3, maps: 1, id: entry.id.into() });
            app.installer.finished.push(entry.id.into());
            app.installs(&ctx);
        };
        // Updated while off: still off, and said to be updated.
        finish(&mut app);
        assert!(!app.config.mods.enabled.iter().any(|id| id == entry.id), "an update does not turn a mod on");
        assert!(app.last_notice().is_some_and(|n| n.text.contains("updated")), "{:?}", app.last_notice().map(|n| &n.text));
        // Updated while on: still on.
        modlist::set_enabled(&mut app.config.mods.enabled, entry.id, true);
        finish(&mut app);
        assert!(app.config.mods.enabled.iter().any(|id| id == entry.id));
        // Installed for the first time: turned on.
        std::fs::remove_dir_all(&folder).unwrap();
        app.refresh_mods();
        app.config.mods.enabled.clear();
        assert!(app.mods.get(entry.id).is_none());
        install(&folder);
        finish(&mut app);
        assert!(app.config.mods.enabled.iter().any(|id| id == entry.id), "a first install is on for the next game");
        assert!(app.last_notice().is_some_and(|n| n.text.contains("installed and on")));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn end_game_asks_first_and_a_game_ended_so_is_not_a_crash_to_report() {
        let dir = temp_dir("end_game");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        // (Its settings saved, as a game started from here has them.)
        app.store.flush(&mut app.config).unwrap();
        // (A stand-in for a game that stopped responding.)
        let child = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        app.game = GameState::Running { child, since: Instant::now(), started: std::time::SystemTime::now(), log: None, api: None };
        app.push(Action::EndGame);
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.confirm_end_game, "asked first");
        assert!(app.game.is_running(), "and nothing ended yet");
        // END GAME answered: the game goes, and the Play page has no crash to show.
        app.confirm_end_game = false;
        app.ending_game = true;
        app.game.end();
        let until = Instant::now() + Duration::from_secs(10);
        while app.game.is_running() && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(matches!(app.game, GameState::Idle), "ended, not crashed");
        assert!(!app.game.went_wrong());
        assert!(app.last_notice().is_some_and(|n| n.text.contains("ended")), "{:?}", app.last_notice().map(|n| &n.text));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// PLAY on a mod's card while the game runs starts nothing, and leaves the load order as it
    /// was (the conversion was switched for the next game, and kept).
    #[cfg(windows)]
    #[test]
    fn play_on_a_mod_while_the_game_runs_leaves_the_order_alone() {
        let dir = temp_dir("play_mod_running");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.config.mods.enabled = vec!["escalation".into()];
        let child = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        app.game = GameState::Running { child, since: Instant::now(), started: std::time::SystemTime::now(), log: None, api: None };
        app.push(Action::PlayMod("totalmayhem".into()));
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.config.mods.enabled, ["escalation"], "the order as it was");
        assert!(app.last_notice().is_some_and(|n| n.text.contains("already running")), "{:?}", app.last_notice().map(|n| &n.text));
        app.game.end();
        let until = Instant::now() + Duration::from_secs(10);
        while app.game.is_running() && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn notices_wait_their_turn_and_an_error_stays_until_dismissed() {
        let dir = temp_dir("notices");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        // (Words of no language: never sent for translation.)
        let (first, second, trouble) = (String::from("First"), String::from("Second"), String::from("Trouble"));
        app.notify(first.clone(), GREEN);
        app.notify(first, GREEN);
        app.notify(second, AMBER);
        app.notify(trouble.clone(), RED);
        assert_eq!(app.notice.as_ref().map(|n| n.text.as_str()), Some("First"));
        assert_eq!(app.notices.len(), 2, "the same words twice are one notice");
        for _ in 0..(NOTICES_WAITING + 3) {
            app.notify(format!("Busy {}", app.notices.len()), AMBER);
        }
        assert!(app.notices.len() <= NOTICES_WAITING, "a few at most wait");
        // An error does not go by itself.
        app.notices.clear();
        app.notice = None;
        app.notify(trouble, RED);
        let mut input = RawInput { time: Some(1.0), ..Default::default() };
        frame(&ctx, &mut app, input.clone());
        input.time = Some(1.0 + NOTICE_TIME * 3.0);
        frame(&ctx, &mut app, input.clone());
        assert_eq!(app.notice.as_ref().map(|n| n.text.as_str()), Some("Trouble"), "an error stays until dismissed");
        // A notice given after the error (PLAY pressed while a mod installs, under an install's
        // failure) shows at once, over it, and goes after its time; the error stays.
        app.notify(String::from("Later"), AMBER);
        input.time = Some(2.0 + NOTICE_TIME * 3.0);
        frame(&ctx, &mut app, input.clone());
        assert!(app.notices.front().is_some_and(|n| n.text == "Later" && n.since == Some(2.0 + NOTICE_TIME * 3.0)), "not held back by the error");
        input.time = Some(2.1 + NOTICE_TIME * 4.0);
        frame(&ctx, &mut app, input);
        assert!(app.notices.is_empty(), "it goes after its time");
        assert_eq!(app.notice.as_ref().map(|n| n.text.as_str()), Some("Trouble"), "the error stays");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Notices are painted words: a screen reader is told each as it comes, an error as an alert,
    /// the notice shown over it as a status.
    #[test]
    fn notices_are_told_to_screen_readers() {
        use egui::accesskit::{Live, Role};
        let dir = temp_dir("notices_spoken");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        // (Words of no language: never sent for translation.)
        app.notify(String::from("Trouble"), RED);
        app.notify(String::from("Later"), AMBER);
        let mut nodes = Vec::new();
        for time in [1.0, 1.1] {
            let output = frame(&ctx, &mut app, RawInput { time: Some(time), ..Default::default() });
            nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
        }
        let told = |words: &str| nodes.iter().find(|(_, node)| node.label() == Some(words)).map(|(_, node)| (node.role(), node.live(), node.bounds().is_some()));
        assert_eq!(told("Trouble"), Some((Role::Alert, Some(Live::Assertive), true)), "the error, as an alert");
        assert_eq!(told("Later"), Some((Role::Status, Some(Live::Polite), true)), "the notice over it, as a status");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Every page has the same room round it on every side (XL; M in a small window); the
    /// libraries take all the width there is, the pages of cards a column that fills a 1920-point
    /// window, the settings' form a narrower one, each centred.
    #[test]
    fn pages_sit_in_the_frame_by_one_rule() {
        for (size, compact) in [(vec2(940.0, 600.0), true), (vec2(1120.0, 720.0), false), (vec2(1920.0, 1080.0), false), (vec2(2560.0, 1440.0), false)] {
            assert_eq!(compact_layout(size), compact, "{size:?}");
            // The room inside the frame: the rail at the left, the header over it, the footer under.
            let (rail, header) = if compact { (COMPACT_NAV_WIDTH, COMPACT_HEADER) } else { (NAV_WIDTH, 84.0) };
            let room = Rect::from_min_max(pos2(rail, header), pos2(size.x, size.y - 44.0));
            let margin = page_margin(compact);
            for page in PAGES {
                let bounds = page_bounds(page, room, compact);
                assert_eq!((bounds.min.y - room.min.y, room.max.y - bounds.max.y), (margin, margin), "{page:?} at {size:?}: above and below");
                let (left, right) = (bounds.min.x - room.min.x, room.max.x - bounds.max.x);
                assert!((left - right).abs() < 0.01 && left >= margin - 0.01, "{page:?} at {size:?}: centred, {left} and {right}");
                if matches!(page, Page::Mods | Page::Maps | Page::Skins) {
                    assert!((left - margin).abs() < 0.01, "{page:?} at {size:?}: a library takes all the width");
                }
            }
        }
        // In a 1920-point window the pages of cards leave no bands to speak of; the form keeps its
        // measure.
        let room = Rect::from_min_max(pos2(NAV_WIDTH, 84.0), pos2(1920.0, 1036.0));
        assert!(page_bounds(Page::Play, room, false).width() >= room.width() - 2.0 * space::XL - 80.0);
        assert_eq!(page_bounds(Page::Settings, room, false).width(), 1280.0);
    }

    /// The notices keep to the footer's right end, inside the window and just over its foot, never
    /// wider than a little over half of it: the footer's F1, status and chips stay in sight.
    #[test]
    fn notices_stand_over_the_footers_right_end() {
        for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(2560.0, 1440.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let (width, room) = notice_room(screen);
            assert!(screen.contains_rect(room), "{size:?}");
            assert!(width <= size.x * 0.55 + 0.01 && width <= 560.0, "{size:?}: {width}");
            assert_eq!(screen.max.y - room.max.y, space::S, "{size:?}: their foot just over the window's");
            assert!(room.max.x - width >= size.x * 0.4, "{size:?}: the footer's left end in sight");
        }
    }

    #[test]
    fn closing_with_work_at_risk_asks_first_and_otherwise_closes() {
        let dir = temp_dir("close_question");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let close = || {
            let mut input = RawInput::default();
            input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { events: vec![egui::ViewportEvent::Close], ..Default::default() });
            input
        };
        let cancelled = |output: &egui::FullOutput| output.viewport_output.get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::CancelClose));
        // Nothing at risk: the window closes.
        assert!(app.work_at_risk().is_empty());
        let output = frame(&ctx, &mut app, close());
        assert!(!cancelled(&output) && !app.confirm_close);
        // A skin with changes not saved: the close waits for an answer.
        let pack = ta_skins::load("builtin:desert", &dir.join("skins")).unwrap();
        let mut editor = crate::skin_editor::Editor::open(pack, Some("desert-copy".into()));
        editor.livery("wear", 0.0, |livery| livery.wear = 0.9);
        app.skins.editor = Some(editor);
        assert_eq!(app.work_at_risk().len(), 1);
        let output = frame(&ctx, &mut app, close());
        assert!(cancelled(&output), "the close is held back");
        assert!(app.confirm_close, "and the question is up");
        // CLOSE ANYWAY: the next close goes through.
        app.confirm_close = false;
        app.close_confirmed = true;
        let output = frame(&ctx, &mut app, close());
        assert!(!cancelled(&output));
        // Skins dropped on the window and still coming in: named too (those waiting would be left out).
        app.skins.editor = None;
        app.skins.import(dir.join("skins"), dir.join("a.zip"));
        assert_eq!(app.work_at_risk(), ["Skins are still being imported."]);
        app.skins.shutdown();
        assert!(app.work_at_risk().is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Closing during a Supreme Commander import: asked first; CLOSE ANYWAY ends it (the map in
    /// hand left out) and closes once it has, its maps turned on, the window answering meanwhile.
    #[test]
    fn closing_during_a_supreme_commander_import_closes_once_it_has_stopped() {
        let dir = temp_dir("close_supcom_import");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let close = || {
            let mut input = RawInput::default();
            input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { events: vec![egui::ViewportEvent::Close], ..Default::default() });
            input
        };
        let sent = |output: &egui::FullOutput, command: &egui::ViewportCommand| output.viewport_output.get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(command));
        app.supcom.pretend_importing(&["scmp_009"]);
        assert_eq!(app.work_at_risk().len(), 1);
        let output = frame(&ctx, &mut app, close());
        assert!(sent(&output, &egui::ViewportCommand::CancelClose) && app.confirm_close, "the close waits for an answer");
        app.close_anyway(&ctx);
        assert!(!app.close_confirmed && app.close_after_import, "not closed before the maps made are installed");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = frame(&ctx, &mut app, RawInput::default());
        while !sent(&output, &egui::ViewportCommand::Close) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            output = frame(&ctx, &mut app, RawInput::default());
        }
        assert!(sent(&output, &egui::ViewportCommand::Close), "closed once the import stopped");
        assert!(app.close_confirmed && !app.supcom.importing());
        assert!(app.config.mods.enabled.iter().any(|id| id == crate::supcom::PACK_ID), "the maps made are turned on");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The map pack of a Supreme Commander import is on from its first maps in place, minutes before
    /// the last are made (whatever stops the import, those are played): turned on once, so that it
    /// stays off if the player turns it off meanwhile, once the rest are in too.
    #[test]
    fn a_growing_map_pack_is_on_from_its_first_maps() {
        let dir = temp_dir("growing_pack");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let on = |app: &LauncherApp| app.config.mods.enabled.iter().any(|id| id == crate::supcom::PACK_ID);
        app.supcom.pretend_importing(&["scmp_009"]);
        frame(&ctx, &mut app, RawInput::default());
        assert!(!on(&app), "nothing is in place yet");
        app.supcom.pretend_placed();
        frame(&ctx, &mut app, RawInput::default());
        assert!(on(&app) && app.supcom.importing(), "on, the rest still being made");
        app.config.mods.enabled.clear();
        frame(&ctx, &mut app, RawInput::default());
        assert!(!on(&app), "told once");
        app.supcom.stop();
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.supcom.importing() && Instant::now() < deadline {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!app.supcom.importing() && !on(&app), "nor as the import ends");
        // (One closed under, its first maps in and the pack turned off since, leaves it off as well.)
        app.supcom.pretend_importing(&["scmp_009"]);
        app.supcom.pretend_placed();
        frame(&ctx, &mut app, RawInput::default());
        assert!(on(&app));
        app.config.mods.enabled.clear();
        eframe::App::on_exit(&mut app, None);
        assert!(!on(&app));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Closing during a map import: CLOSE ANYWAY waits for the pack in hand to be installed (it
    /// cannot be stopped half way), the window answering meanwhile (it closed, and the launcher
    /// stayed behind it until the import ended), then closes, the pack turned on.
    #[test]
    fn closing_during_a_map_import_closes_once_it_is_installed() {
        let dir = temp_dir("close_map_import");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let sent = |output: &egui::FullOutput, command: &egui::ViewportCommand| output.viewport_output.get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(command));
        let end = app.maps.pretend_importing("map-pack-test");
        assert!(!app.work_at_risk().is_empty());
        app.close_anyway(&ctx);
        assert!(!app.close_confirmed && app.close_after_import, "not closed while the maps are imported");
        let output = frame(&ctx, &mut app, RawInput::default());
        assert!(!sent(&output, &egui::ViewportCommand::Close), "the window answers meanwhile");
        end();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = frame(&ctx, &mut app, RawInput::default());
        while !sent(&output, &egui::ViewportCommand::Close) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            output = frame(&ctx, &mut app, RawInput::default());
        }
        assert!(sent(&output, &egui::ViewportCommand::Close), "closed once the import ended");
        assert!(app.close_confirmed && !app.maps.importing());
        assert!(app.config.mods.enabled.iter().any(|id| id == "map-pack-test"), "the pack imported is turned on");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Closing while the Supreme Commander factions are made: asked first; CLOSE ANYWAY stops the
    /// making (nothing installed) and closes once it has, the window answering meanwhile; the
    /// game does not start meanwhile.
    #[test]
    fn closing_during_a_factions_import_closes_once_it_has_stopped() {
        let dir = temp_dir("close_factions_import");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let close = || {
            let mut input = RawInput::default();
            input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { events: vec![egui::ViewportEvent::Close], ..Default::default() });
            input
        };
        let sent = |output: &egui::FullOutput, command: &egui::ViewportCommand| output.viewport_output.get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(command));
        app.supcom.factions.pretend_importing();
        assert!(app.supcom_blocked().is_some(), "no maps made meanwhile");
        assert_eq!(app.work_at_risk().len(), 1);
        let output = frame(&ctx, &mut app, close());
        assert!(sent(&output, &egui::ViewportCommand::CancelClose) && app.confirm_close, "the close waits for an answer");
        app.close_anyway(&ctx);
        assert!(!app.close_confirmed && app.close_after_import, "not closed before the making has stopped");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = frame(&ctx, &mut app, RawInput::default());
        while !sent(&output, &egui::ViewportCommand::Close) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            output = frame(&ctx, &mut app, RawInput::default());
        }
        assert!(sent(&output, &egui::ViewportCommand::Close), "closed once the making stopped");
        assert!(app.close_confirmed && !app.supcom.factions.importing());
        assert!(!app.config.mods.enabled.iter().any(|id| id == crate::supcom_factions::MOD_ID), "nothing was installed, nothing turned on");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Closing during the Supreme Commander wizard's import: CLOSE ANYWAY stops the part in hand
    /// as its own import stops, starts none of the parts after it, and closes.
    #[test]
    fn closing_during_the_wizards_import_starts_no_part_after_the_one_in_hand() {
        use crate::supcom::Tab;
        use crate::supcom_wizard::{Fate, Kind};
        let dir = temp_dir("close_wizard_import");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let sent = |output: &egui::FullOutput, command: &egui::ViewportCommand| output.viewport_output.get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(command));
        // (Never this computer's copy of the game: the looks canned, finding one.)
        let game = ta_supcom::install::Install { root: dir.join("game"), store: ta_supcom::install::Store::Folder };
        let factions = crate::supcom_factions::Found {
            install: Some(game.clone()),
            factions: ta_supcom::unit::Faction::PLAYABLE.into_iter().map(|faction| crate::supcom_factions::Entry { faction, buildings: 1, land: 1, air: 1, naval: 1, state: crate::supcom::State::New }).collect(),
            ..Default::default()
        };
        let track = ta_supcom::soundtrack::Track { part: ta_supcom::soundtrack::Part::Menu, number: 1, stem: "menu".into(), bank: "Music.xwb", wave: 0, seconds: 60.0, bytes: 1_000_000 };
        let music = crate::supcom_music::Found { install: Some(game), tracks: vec![track], ..Default::default() };
        app.supcom.factions.look.canned = Some(std::sync::Arc::new(move || (factions.clone(), Default::default())));
        app.supcom.music.look.canned = Some(std::sync::Arc::new(move || (music.clone(), Default::default())));
        fn pretend(import: &mut crate::supcom::Import, tab: Tab) {
            match tab {
                Tab::Factions => import.factions.pretend_importing(),
                _ => import.music.pretend_imported(crate::supcom_music::Outcome { tracks: 1, ..Default::default() }),
            }
        }
        app.supcom.pretend_start = Some(pretend);
        app.supcom.wizard.open(Kind::First, &[Tab::Factions, Tab::Music]);
        app.supcom.wizard.begin(vec![Tab::Factions, Tab::Music]);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !app.supcom.factions.importing() && Instant::now() < deadline {
            frame(&ctx, &mut app, RawInput::default());
        }
        assert!(app.supcom.factions.importing(), "the first part under way");
        app.close_anyway(&ctx);
        let mut output = frame(&ctx, &mut app, RawInput::default());
        while !sent(&output, &egui::ViewportCommand::Close) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            output = frame(&ctx, &mut app, RawInput::default());
        }
        assert!(sent(&output, &egui::ViewportCommand::Close), "closed once the part in hand stopped");
        assert!(!app.supcom.music.importing() && app.supcom.wizard.fate(Tab::Music) == Some(&Fate::Left), "the music never started");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An update asked for waits for a Supreme Commander import (Setup would close the launcher and
    /// cut it short): UPDATE NOW says why, the update installs nothing and closes nothing meanwhile.
    #[test]
    fn an_update_waits_for_a_supreme_commander_import() {
        let dir = temp_dir("update_waits_supcom");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.download = Some(crate::update::Download::shown("2.2.0", Step::Ready(dir.join("setup.exe"))));
        app.update_go = true;
        for tab in crate::supcom::Tab::ALL {
            let waits = match tab {
                crate::supcom::Tab::Maps => { app.supcom.pretend_importing(&[]); UpdateWait::SupcomMaps }
                crate::supcom::Tab::Factions => { app.supcom.factions.pretend_importing(); UpdateWait::SupcomFactions }
                crate::supcom::Tab::Music => { app.supcom.music.pretend_importing(); UpdateWait::SupcomMusic }
                crate::supcom::Tab::Menus => { app.supcom.menus.pretend_importing(); UpdateWait::SupcomMenus }
            };
            assert_eq!(app.update_blocked(), Some(waits));
            assert!(waits.why().contains("Supreme Commander") && waits.queued().contains("SUPREME COMMANDER"));
            for _ in 0..3 {
                frame(&ctx, &mut app, RawInput::default());
            }
            assert!(app.update_go && !app.close_confirmed && app.update_error.is_none(), "the update waits: nothing run, nothing closed");
            app.supcom.stop();
            app.supcom.factions.stop();
            app.supcom.music.stop();
            app.supcom.menus.stop();
            let until = Instant::now() + Duration::from_secs(10);
            while app.supcom.any_importing() && Instant::now() < until {
                app.supcom.poll(&ctx);
                app.supcom.factions.poll(&ctx, false);
                app.supcom.music.poll(&ctx, false);
                app.supcom.menus.poll(&ctx, false);
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        assert_eq!(app.update_blocked(), None);
        app.download = None;
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The music or the menus' look imported is turned on and played or shown: SOUNDTRACK goes
    /// from TA's music alone to Forged Alliance's (another choice of the player's stays), MENU
    /// THEME to Forged Alliance's look, and the dialog says so. An import that made nothing
    /// changes neither.
    #[test]
    fn an_import_is_turned_on_and_played_or_shown() {
        let dir = temp_dir("supcom_switch_on");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let until_done = |app: &mut LauncherApp, ctx: &egui::Context| {
            let until = Instant::now() + Duration::from_secs(10);
            while app.supcom.any_importing() && Instant::now() < until {
                frame(ctx, app, RawInput::default());
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(!app.supcom.any_importing());
        };
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation);
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);

        // Stopped, nothing installed: nothing changes.
        app.supcom.music.pretend_imported(crate::supcom_music::Outcome { stopped: true, ..Default::default() });
        app.supcom.menus.pretend_imported(crate::supcom_menus::Outcome { stopped: true, ..Default::default() });
        until_done(&mut app, &ctx);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation);
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);

        app.supcom.music.pretend_imported(crate::supcom_music::Outcome { tracks: 21, ..Default::default() });
        app.supcom.menus.pretend_imported(crate::supcom_menus::Outcome { made: true, ..Default::default() });
        until_done(&mut app, &ctx);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::ForgedAlliance);
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::ForgedAlliance);
        for id in [crate::supcom_music::MOD_ID, crate::supcom_menus::MOD_ID] {
            assert!(app.config.mods.enabled.iter().any(|on| on == id), "{id} on: {:?}", app.config.mods.enabled);
        }
        assert!(app.supcom.music.outcome.as_ref().is_some_and(|o| o.switched && o.summary().contains("SOUNDTRACK is now FORGED ALLIANCE")));

        // The player's own choice stays, and the dialog says where to choose.
        app.config.audio.soundtrack = ta_config::Soundtrack::Both;
        app.supcom.music.pretend_imported(crate::supcom_music::Outcome { tracks: 21, ..Default::default() });
        until_done(&mut app, &ctx);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::Both);
        assert!(app.supcom.music.outcome.as_ref().is_some_and(|o| !o.switched && o.summary().contains("choose SOUNDTRACK")));
        // Made again, the mods on: what the player set back by hand stays (TA's music, Reborn's look).
        app.config.audio.soundtrack = ta_config::Soundtrack::TotalAnnihilation;
        app.config.gameplay.menu_theme = ta_config::MenuTheme::Reborn;
        app.supcom.music.pretend_imported(crate::supcom_music::Outcome { tracks: 21, ..Default::default() });
        app.supcom.menus.pretend_imported(crate::supcom_menus::Outcome { made: true, ..Default::default() });
        until_done(&mut app, &ctx);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation);
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
        assert!(app.supcom.music.outcome.as_ref().is_some_and(|o| !o.switched));

        // Turned off on the Mods page: TA Reborn's own look, and TA's music where Forged
        // Alliance's alone played (a mix stays the player's); turned on again, theirs again.
        app.config.audio.soundtrack = ta_config::Soundtrack::ForgedAlliance;
        for id in [crate::supcom_menus::MOD_ID, crate::supcom_music::MOD_ID] {
            app.actions.push(Action::DisableMod(id.into()));
        }
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation);
        for id in [crate::supcom_menus::MOD_ID, crate::supcom_music::MOD_ID] {
            app.actions.push(Action::EnableMod(id.into()));
        }
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::ForgedAlliance);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::ForgedAlliance);
        app.config.audio.soundtrack = ta_config::Soundtrack::BySide;
        app.actions.push(Action::DisableMod(crate::supcom_music::MOD_ID.into()));
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::BySide);
        // (Nothing turned on or off: a choice made with the mod on stays.)
        app.config.gameplay.menu_theme = ta_config::MenuTheme::Reborn;
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Another commander's settings are taken up as they were left: their mods are not "turned on"
    /// by the switch, so their MENU THEME and SOUNDTRACK stay theirs.
    #[test]
    fn another_commanders_look_and_music_stay_theirs() {
        use ta_config::profiles::{Allegiance, ProfileStore};
        let root = temp_dir("profile_switch_follow");
        let profiles = ProfileStore::open(&root).unwrap();
        let first = profiles.create("First", Allegiance::Arm, None, &Config::default()).unwrap();
        let mut seed = Config::default();
        seed.mods.enabled = vec![crate::supcom_menus::MOD_ID.into(), crate::supcom_music::MOD_ID.into()];
        let second = profiles.create("Second", Allegiance::Core, None, &seed).unwrap();
        profiles.select(&first.id).unwrap();
        let (ctx, mut app) = launcher(&root.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        assert!(app.switch_profile(&second.id));
        frame(&ctx, &mut app, RawInput::default());
        // (The frame began reading the commander's career on a thread of its own, which takes the
        // profiles' lock file: it is waited for, or it could make that file again in the folder
        // being deleted below, as it did on a busy test runner.)
        app.profiles.settle_career();
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation);
        app.skins.shutdown();
        assert!(app.switch_profile(&first.id));
        frame(&ctx, &mut app, RawInput::default());
        app.profiles.settle_career();
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
        app.skins.shutdown();
        drop((ctx, app));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// An import over another mod of its id (not one an import made) asks first, as installing a
    /// package over a mod does; REPLACE AND IMPORT goes ahead, KEEP does not.
    #[test]
    fn an_import_over_another_mod_of_its_id_asks_first() {
        let dir = temp_dir("supcom_replace");
        let theirs = dir.join("mods").join(crate::supcom_factions::MOD_ID);
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join("mod.toml"), format!("id = \"{}\"\nname = \"Bob's factions\"\nversion = \"2\"\n", crate::supcom_factions::MOD_ID)).unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.refresh_mods();
        app.supcom.open = true;
        app.supcom.tab = crate::supcom::Tab::Factions;
        // (A copy of the game nowhere: the import, let go, fails as it reads it, nothing made.)
        let install = ta_supcom::install::Install { root: dir.join("no game here"), store: ta_supcom::install::Store::Folder };
        let factions = ta_supcom::unit::Faction::PLAYABLE.into_iter().map(|faction| crate::supcom_factions::Entry { faction, buildings: 1, land: 1, air: 1, naval: 1, state: crate::supcom::State::New }).collect();
        app.supcom.factions.pretend_found(crate::supcom_factions::Found { install: Some(install), factions, ..Default::default() }, Default::default());
        app.supcom.factions.poll(&ctx, true);
        app.apply(Action::SupcomFactionsImport, &eframe::Frame::_new_kittest());
        let (tab, copy) = app.supcom.confirm_replace.clone().expect("asked first");
        assert!(tab == crate::supcom::Tab::Factions && copy.name == "Bob's factions" && !copy.ours);
        assert!(!app.supcom.factions.importing(), "nothing started before the answer");
        // KEEP: nothing.
        app.supcom.confirm_replace = None;
        assert!(!app.supcom.factions.importing());
        // REPLACE AND IMPORT: it goes ahead (and fails here, reading no game: their mod is left).
        app.apply(Action::SupcomFactionsImport, &eframe::Frame::_new_kittest());
        app.apply(Action::SupcomReplace, &eframe::Frame::_new_kittest());
        assert!(app.supcom.confirm_replace.is_none() && app.supcom.factions.importing(), "started as the player agreed");
        let until = Instant::now() + Duration::from_secs(10);
        while app.supcom.factions.importing() && Instant::now() < until {
            app.supcom.factions.poll(&ctx, true);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(app.supcom.factions.outcome.as_ref().is_some_and(|o| o.error.is_some()));
        assert!(theirs.join("mod.toml").exists(), "nothing replaced when nothing was made");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The close question late in a factions import says what closing does then: the mod being
    /// installed is waited for (it cannot be stopped), not that the factions stay as they were.
    #[test]
    fn the_close_question_says_an_install_under_way_is_waited_for() {
        let dir = temp_dir("close_factions_installing");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        app.supcom.factions.pretend_installing(done.clone());
        let risks = app.work_at_risk();
        assert!(risks.len() == 1 && risks[0].contains("being installed") && !risks[0].contains("stay as they were"), "{risks:?}");
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        app.supcom.factions.finish_on_exit();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Closed without the question (the system shutting down) during an import: on_exit waits for
    /// it and turns on the maps it made.
    #[test]
    fn an_import_ending_at_exit_turns_its_maps_on() {
        let dir = temp_dir("exit_supcom_import");
        let path = dir.join("config.toml");
        let (_, mut app) = launcher(&path, &["--pretend-missing"]);
        app.skins.shutdown();
        app.supcom.pretend_importing(&["scmp_009"]);
        app.on_exit(None);
        assert!(Config::try_load_from(&path).unwrap().mods.enabled.iter().any(|id| id == crate::supcom::PACK_ID));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn maps_f5_discovers_map_packs_installed_since_the_last_scan() {
        let dir = temp_dir("maps_refresh_key");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.page = Page::Maps;
        frame(&ctx, &mut app, RawInput::default());
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        crate::maps::tests::write_map_archive(&dir.join("mods/new-maps.ufo"));
        frame(&ctx, &mut app, key(egui::Key::F5, egui::Modifiers::NONE));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            app.maps_tick(&ctx);
            if !app.maps.busy() && !app.maps.needs_scan { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.mods.get("new-maps").is_some(), "F5 must refresh installed sources, just like the RESCAN button");
        assert!(app.maps.catalogue.entries.iter().any(|entry| entry.layer == "new-maps" && entry.stem == "moon"));
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// F5 looks again whatever has the keyboard's focus, which stays there: the search just typed in, a button
    /// come to with the keys. (Any control's focus kept it from the page, so it did nothing after a search, nor
    /// ever for a player on the keys.)
    #[test]
    fn f5_looks_again_whatever_has_the_focus() {
        use egui::accesskit::Role;
        let (mut launcher, _, _) = driven::Driven::new("f5_focus", &["First"], vec2(1120.0, 720.0));
        launcher.app.open_page(Page::Maps);
        // (Its pictures too: a map whose terrain cannot be read is told of as it is found.)
        launcher.until(|launcher| launcher.app.maps.ready() && !launcher.app.maps.needs_scan);
        launcher.settle();
        let folder = launcher.root.join("mods");
        std::fs::create_dir_all(&folder).unwrap();
        for (id, roles) in [("after-a-search", [Role::TextInput, Role::SearchInput]), ("on-a-button", [Role::Button, Role::RadioButton])] {
            let on = launcher.spoken.iter().find(|control| roles.contains(&control.role) && control.rect.min.x > NAV_WIDTH && control.rect.min.y > 84.0 && !control.name.is_empty()).unwrap_or_else(|| panic!("{roles:?}: {:?}", launcher.spoken)).name.clone();
            launcher.focus_on(&on);
            crate::maps::tests::write_map_archive(&folder.join(format!("{id}.ufo")));
            launcher.tap(egui::Key::F5);
            let stays = |launcher: &driven::Driven| assert_eq!(launcher.focused().as_deref(), Some(&*on), "the keys stay there");
            launcher.until(|launcher| { stays(launcher); launcher.app.mods.get(id).is_some() });
            launcher.until(|launcher| { stays(launcher); launcher.app.maps.ready() && !launcher.app.maps.needs_scan });
            launcher.settle();
            stays(&launcher);
        }
        launcher.done();
    }

    /// The keys stay where they are on a page while something comes over its cards and goes again: what came of
    /// an import. (Each control under it was another one then, and the way began again at the top of the window.)
    /// The page's head stands over it, and does not move. A mod being installed is on the tray, which comes up over
    /// the page: nothing on it moves, nor the keys.
    #[test]
    fn the_keys_stay_put_as_a_line_comes_and_goes_over_a_page() {
        let (mut launcher, _, _) = driven::Driven::new("line_over", &["First"], vec2(1120.0, 720.0));
        // (The page, a control of its head, how a card's name begins, whether its cards make room for the line.)
        let pages: [(Page, &str, &str, bool, fn(&mut LauncherApp, bool)); 3] = [
            (Page::Maps, "FILTERS", "Cinder Basin", true, |app, there| app.maps.feedback = there.then(|| ("Moon is imported.".into(), false))),
            (Page::Skins, "LIST", "Desert", true, |app, there| app.skins.feedback = there.then(|| crate::skins::Feedback::said("Dune is imported.".into(), false))),
            (Page::Mods, "FILTERS", "Total Mayhem", false, |app, there| if there {
                app.installer.packages.insert("new".into(), "New Mod".into());
                app.installer.stages.insert("new".into(), crate::getmods::Stage::Unpacking);
            } else {
                app.installer.packages.clear();
                app.installer.stages.clear();
            }),
        ];
        for (page, head, card, over, line) in pages {
            launcher.app.open_page(page);
            launcher.until(driven::Driven::read);
            launcher.settle();
            let card = launcher.spoken.iter().find(|control| control.role != egui::accesskit::Role::Label && control.name.starts_with(card)).unwrap_or_else(|| panic!("{card} on {page:?}: {:?}", launcher.spoken.iter().map(|c| &c.name).collect::<Vec<_>>())).name.clone();
            for (on, down) in [(head, false), (card.as_str(), over)] {
                launcher.focus_on(on);
                let at = launcher.named(on).unwrap().rect;
                line(&mut launcher.app, true);
                launcher.settle();
                let moved = launcher.named(on).unwrap().rect.min.y - at.min.y;
                assert!(if down { moved > 10.0 } else { moved == 0.0 }, "{page:?}, {on}: {moved} down as a line comes");
                assert!(over || launcher.app.tray.tells(), "on the tray");
                assert_eq!(launcher.focused().as_deref(), Some(on), "as it comes");
                line(&mut launcher.app, false);
                launcher.settle();
                assert_eq!(launcher.named(on).unwrap().rect, at, "{on}: where it was");
                assert_eq!(launcher.focused().as_deref(), Some(on), "and as it goes");
            }
        }
        launcher.done();
    }

    /// The keys stay on the rail's item that opened a page, and go on from there to the next: PLAY stands at the
    /// rail's foot on every page but Play's own, and the items over it were others as it came and went.
    #[test]
    fn the_keys_stay_on_the_rail_from_page_to_page() {
        let (mut launcher, _, _) = driven::Driven::new("rail_keys", &["First"], vec2(1120.0, 720.0));
        launcher.with_a_game();
        assert_eq!(launcher.app.page, Page::Play);
        launcher.focus_on("PLAY");
        for (at, page) in PAGES.into_iter().enumerate().skip(1) {
            launcher.press(egui::Key::ArrowDown);
            assert_eq!(launcher.focused().as_deref(), Some(page_label(page)), "{at}: the next one down");
            launcher.tap(egui::Key::Enter);
            assert_eq!((launcher.app.page, launcher.focused().as_deref()), (page, Some(page_label(page))), "opened, and still there");
        }
        for page in PAGES.into_iter().rev().skip(1) {
            launcher.press(egui::Key::ArrowUp);
            launcher.tap(egui::Key::Enter);
            assert_eq!((launcher.app.page, launcher.focused().as_deref()), (page, Some(page_label(page))), "and back up");
        }
        launcher.done();
    }

    #[test]
    fn every_launch_route_waits_for_pending_friendly_and_enemy_skin_assignments() {
        let dir = temp_dir("launch_pending_skin");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        let frame = eframe::Frame::_new_kittest();
        for enemy in [false, true] {
            for route in 0..3 {
                app.game = GameState::Idle;
                let operation = if enemy { crate::skins::Operation::SelectEnemy("builtin:navy".into()) }
                    else { crate::skins::Operation::Select("builtin:desert".into()) };
                app.skins.start(dir.join("skins"), operation);
                assert!(app.skins.busy());
                app.apply(match route {
                    0 => Action::Play,
                    1 => Action::PlayWith(vec!["--open-skirmish".into()]),
                    _ => Action::Benchmark,
                }, &frame);
                assert!(matches!(app.game, GameState::Idle), "a pending assignment cannot launch with the previous skin: {:?}", app.game);
                assert!(app.last_notice().is_some_and(|notice| notice.text.contains("skin operation")));
                assert!(app.benchmarks.running.is_none());
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                while app.skins.busy() && std::time::Instant::now() < deadline {
                    app.logic(&ctx, &mut eframe::Frame::_new_kittest());
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(!app.skins.busy());
                assert_eq!(if enemy { &app.config.graphics.enemy_unit_skin } else { &app.config.graphics.unit_skin },
                    if enemy { "builtin:navy" } else { "builtin:desert" });
            }
        }
        app.play(&[]);
        assert!(matches!(app.game, GameState::Failed(_)), "once validation completes the launcher reaches the test fixture's missing game executable");
        let saved = Config::try_load_from(&app.store.path).unwrap();
        assert_eq!(saved.graphics.unit_skin, "builtin:desert");
        assert_eq!(saved.graphics.enemy_unit_skin, "builtin:navy");
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dropped_skin_uses_its_library_and_selection_is_saved_after_validation() {
        let dir = temp_dir("skin_drop");
        let config = dir.join("config.toml");
        let package = dir.join("winter.taskin");
        ta_skins::export("christmas", &dir.join("source"), &package).unwrap();
        let (ctx, mut app) = launcher(&config, &["--pretend-missing"]);
        let finish = |app: &mut LauncherApp| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.skins.busy() {
                frame(&ctx, app, RawInput::default());
                assert!(Instant::now() < deadline, "skin worker did not finish");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        finish(&mut app);
        frame(&ctx, &mut app, dropped(&package));
        finish(&mut app);
        assert_eq!(app.page, Page::Skins);
        assert!(app.installer.packages.is_empty(), "skin packs must not reach the mod installer");
        assert_eq!(app.config.graphics.unit_skin, "reborn", "import must not activate a skin");
        assert!(app.skins.catalog.entries.iter().any(|entry| entry.id == "christmas-copy"));
        app.apply(Action::SelectSkin("christmas-copy".into()), &eframe::Frame::_new_kittest());
        finish(&mut app);
        assert_eq!(app.config.graphics.unit_skin, "christmas-copy");
        app.apply(Action::SelectEnemySkin("builtin:desert".into()), &eframe::Frame::_new_kittest());
        finish(&mut app);
        assert_eq!(app.config.graphics.enemy_skin(), "builtin:desert");
        assert_eq!(app.config.graphics.unit_skin, "christmas-copy");
        app.store.flush(&mut app.config).unwrap();
        let saved = Config::try_load_from(&config).unwrap();
        assert_eq!(saved.graphics.unit_skin, "christmas-copy");
        assert_eq!(saved.graphics.enemy_skin(), "builtin:desert");
        app.apply(Action::SelectEnemySkin(String::new()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.graphics.enemy_skin(), "christmas-copy");
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The keys wait while a key is awaited for an action (Ctrl+1 is then that key, not a page)
    /// and while a dialog is open (Enter is not Play under it).
    #[test]
    fn keys_wait_for_the_key_capture_and_dialogs() {
        let dir = temp_dir("keys_wait");
        let game = dir.join("TA");
        std::fs::create_dir_all(&game).unwrap();
        for f in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(f), b"").unwrap();
        }
        let config = dir.join("config.toml");
        ta_config::Config { game_dir: Some(game), ..Default::default() }.save_to(&config).unwrap();
        let (ctx, mut app) = launcher(&config, &[]);
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.detection.install().is_some(), "the made-up install is taken for the game");
        app.page = Page::Settings;
        app.settings_view.open(ta_ui::settings::Category::Controls);
        app.settings_view.capture("chat");
        frame(&ctx, &mut app, key(egui::Key::Num1, egui::Modifiers::COMMAND));
        assert_eq!(app.page, Page::Settings, "Ctrl+1 is the key wanted, not a page");
        assert!(!app.settings_view.capturing(), "the key was taken");
        app.page = Page::Play;
        app.whats_new = Some(("2.1.0".into(), "Notes.".into()));
        frame(&ctx, &mut app, key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(app.launching.is_none(), "Enter is not Play under a dialog");
        app.whats_new = None;
        app.mod_validation.selected = Some("escalation".into());
        frame(&ctx, &mut app, key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(app.launching.is_none() && matches!(app.game, GameState::Idle), "the report must not launch a game underneath it");
        app.mod_validation.selected = None;
        egui::Popup::open_id(&ctx, egui::Id::new("test_profile_menu"));
        frame(&ctx, &mut app, key(egui::Key::Num6, egui::Modifiers::COMMAND));
        assert_eq!(app.page, Page::Play, "page shortcuts wait for the open menu");
        egui::Popup::close_all(&ctx);
        frame(&ctx, &mut app, key_up(egui::Key::Enter));
        frame(&ctx, &mut app, key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(matches!(app.game, GameState::Failed(_)), "Enter attempts to launch otherwise (the game executable is not built here)");
        assert!(app.launching.is_none(), "a failed start does not show a deployment animation");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The skins' preview is told when nobody can see it, whatever page is up: the window minimised,
    /// of which no frame is drawn, or the game running.
    #[test]
    fn the_skins_preview_rests_minimised_and_under_the_game() {
        let dir = temp_dir("preview_unseen");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing", "--page", "skins"]);
        frame(&ctx, &mut app, RawInput::default());
        assert!(!app.skins.browser.preview.is_unseen(), "its page in front of the player");
        let logic = |app: &mut LauncherApp, minimised: bool| {
            let mut input = RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().minimized = Some(minimised);
            let _ = ctx.run_logic(&input, |ctx| app.logic(ctx, &mut eframe::Frame::_new_kittest()));
            app.skins.browser.preview.is_unseen()
        };
        assert!(logic(&mut app, true), "minimised");
        assert!(!logic(&mut app, false), "and back");
        app.elsewhere = Elsewhere::Shown;
        assert!(logic(&mut app, false), "the game running, the launcher open beside it");
        app.elsewhere = Elsewhere::None;
        assert!(!logic(&mut app, false), "and over");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Dropping: a folder of mod content is installed (shown coming on the Mods page's
    /// installed list), a classic TA archive copied in as a mod, a saved game handed to the
    /// game (which is not built here: the launch fails, and says so).
    #[test]
    fn dropped_files_do_what_they_are() {
        let dir = temp_dir("drop");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        let package = dir.join("Some Units");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units").join("one.fbi"), "[UNITINFO]\n{\n}\n").unwrap();
        frame(&ctx, &mut app, dropped(&package));
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!((app.page, app.mods_tab), (Page::Mods, ModsTab::Library));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while app.mods.get("someunits").is_none() && std::time::Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(app.mods.get("someunits").is_some(), "installed and found");
        assert!(!app.config.mods.enabled.iter().any(|e| e == "someunits"), "a mod of the player's own is not turned on by itself");
        // A classic archive of units: a mod, copied in as it is (looked at first, whatever the page).
        let ufo = dir.join("Extra Units.ufo");
        std::fs::write(&ufo, ta_vfs::test_archive::bytes(&[("units/extra.fbi", b"[UNITINFO]{}")])).unwrap();
        app.page = Page::Maps;
        frame(&ctx, &mut app, dropped(&ufo));
        let until = Instant::now() + Duration::from_secs(20);
        while !app.installer.busy() && app.mods.get("extra units").is_none() && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        // No painted frames while minimized: logic alone must finish and discover the import.
        let until = Instant::now() + Duration::from_secs(20);
        let mut hidden_frame = eframe::Frame::_new_kittest();
        while app.installer.busy() && Instant::now() < until {
            app.logic(&ctx, &mut hidden_frame);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(dir.join("mods").join("Extra Units.ufo").is_file(), "a mod's archive dropped on the Maps page is installed as a mod");
        assert!(app.mods.get("extra units").is_some(), "the import is discovered without painting the launcher");
        assert!(!matches!(app.mod_validation.status("extra units"), crate::validation::ValidationStatus::Unknown), "completed imports automatically enter validation");
        assert!(!app.installer.busy(), "a completed hidden import no longer blocks an application update");
        // A map archive, dropped on the Mods page: its maps imported as a map pack, on the Maps page.
        let maps = dir.join("Some Maps.ufo");
        crate::maps::tests::write_map_archive(&maps);
        app.page = Page::Mods;
        frame(&ctx, &mut app, dropped(&maps));
        let until = Instant::now() + Duration::from_secs(20);
        while app.page != Page::Maps && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.page, Page::Maps, "a map archive goes to the map import");
        assert!(!dir.join("mods").join("Some Maps.ufo").exists(), "not copied in as a mod");
        let until = Instant::now() + Duration::from_secs(20);
        while app.maps.busy() && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(app.config.mods.enabled.iter().any(|id| id.starts_with("map-pack-")), "imported as a map pack: {:?}", app.config.mods.enabled);
        // (Away from the Maps page, its library done reading the pack: a game may start.)
        app.page = Page::Play;
        let until = Instant::now() + Duration::from_secs(20);
        while app.maps.busy() && Instant::now() < until {
            frame(&ctx, &mut app, RawInput::default());
            std::thread::sleep(Duration::from_millis(20));
        }
        // A saved game: the game is not built here.
        let save = dir.join("game.tasav");
        std::fs::write(&save, b"").unwrap();
        use_fake_game(&mut app, &dir);
        frame(&ctx, &mut app, dropped(&save));
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(&app.game, GameState::Failed(m) if m.contains(launch::GAME_EXE)), "{:?}", app.game);
        // Files held over the window: the drop target shows (no panic, nothing done).
        let hovering = RawInput { hovered_files: vec![egui::HoveredFile { path: Some(save.clone()), mime: String::new() }], ..Default::default() };
        frame(&ctx, &mut app, hovering);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// PLAY AGAINST IT turns its mod on, as TURN ON does, and starts the game with the computer
    /// player named for the skirmish page's seats (`--skirmish-ai <mod>/<id>`); a mod that cannot
    /// come on (it needs a newer TA Reborn) starts nothing and stays off, said why.
    #[test]
    fn play_against_it_turns_its_mod_on_and_starts_the_game() {
        let dir = temp_dir("play_against");
        for (id, needs) in [("waves", ""), ("future", "requires_reborn = \"99.0\"\n")] {
            let folder = dir.join("mods").join(id);
            std::fs::create_dir_all(folder.join("ai")).unwrap();
            std::fs::write(folder.join("ai").join("wave.wasm"), b"\0asm").unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\n{needs}[[computer_player]]\nid = \"wave\"\nmodule = \"ai/wave.wasm\"\n")).unwrap();
        }
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.refresh_mods();
        assert!(app.mods.get("waves").is_some_and(|entry| entry.computer_players_only), "a mod of a computer player alone");
        app.apply(Action::PlayAgainst("future".into(), "wave".into()), &eframe::Frame::_new_kittest());
        assert!(matches!(app.game, GameState::Idle), "nothing started: {:?}", app.game);
        assert!(app.config.mods.enabled.is_empty(), "{:?}", app.config.mods.enabled);
        assert!(app.last_notice().is_some_and(|n| n.text.contains("99.0")), "{:?}", app.last_notice().map(|n| &n.text));
        app.apply(Action::PlayAgainst("waves".into(), "wave".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["waves"], "turned on, and kept on");
        // (The game is not beside the test's launcher: the launch got as far as looking for it.)
        assert!(matches!(&app.game, GameState::Failed(m) if m.contains(launch::GAME_EXE)), "{:?}", app.game);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn drop_instructions_draw_above_their_dimmer() {
        let dir = temp_dir("drop_layer");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.show_drop = true;
        for _ in 0..4 { frame(&ctx, &mut app, RawInput::default()); }
        let output = frame(&ctx, &mut app, RawInput::default());
        fn inspect(shape: &egui::Shape, seen_dimmer: &mut bool, saw_title: &mut bool) {
            match shape {
                egui::Shape::Vec(shapes) => for shape in shapes { inspect(shape, seen_dimmer, saw_title); },
                egui::Shape::Rect(rect) if rect.fill == Color32::from_black_alpha(225) => {
                    assert!(!*saw_title, "the dimmer must not be painted over the instructions");
                    *seen_dimmer = true;
                }
                egui::Shape::Text(text) if text.galley.job.text.contains("DROP TO INSTALL") => {
                    assert!(*seen_dimmer, "instructions paint after their backdrop");
                    *saw_title = true;
                }
                _ => {}
            }
        }
        let (mut dimmer, mut title) = (false, false);
        for shape in output.shapes { inspect(&shape.shape, &mut dimmer, &mut title); }
        assert!(dimmer && title);
        app.skins.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    fn fake_game(dir: &Path) -> PathBuf {
        let game = dir.join("fake_game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        game
    }

    /// The fixture's game as the launcher's own: in the settings, where a launch looks again
    /// (`play` rescans before it starts the game), and detected. Set in `detection` alone, a
    /// rescan lost it on a machine without TA installed (the release runners), and found the
    /// computer's own copy on one with it. (The tests that launch also start the launcher with
    /// `--pretend-missing`, so a computer's own TA is never found in the fixture's place.)
    fn use_fake_game(app: &mut LauncherApp, dir: &Path) {
        let game = fake_game(dir);
        app.config.game_dir = Some(game.clone());
        app.detection = detect::detect(Some(&game), true);
    }

    #[test]
    fn launch_rechecks_external_settings_and_changed_mod_manifests_after_flushing() {
        let dir = temp_dir("launch_external_changes");
        let path = dir.join("config.toml");
        let config = Config { game_dir: Some(fake_game(&dir)), ..Config::default() };
        config.save_to(&path).unwrap();
        let (_ctx, mut app) = launcher(&path, &["--pretend-missing"]);
        app.skins.shutdown();

        let mut external = Config::try_load_from(&app.store.path).unwrap();
        external.mods.enabled = vec!["missing-after-save".into()];
        external.save_to(&app.store.path).unwrap();
        app.play(&[]);
        assert!(matches!(&app.game, GameState::Failed(message) if message.contains("missing-after-save")), "{:?}", app.game);

        external.mods.enabled.clear();
        external.game_dir = Some(dir.join("missing-install"));
        external.save_to(&app.store.path).unwrap();
        app.game = GameState::Idle;
        app.play(&[]);
        assert!(app.detection.install().is_none(), "the old install must not override the settings the child reads");
        assert!(!app.game.is_running());

        // Discovery must also see a dependency added without changing enabled IDs.
        let mod_dir = dir.join("mods/local");
        std::fs::create_dir_all(&mod_dir).unwrap();
        let manifest = mod_dir.join("mod.toml");
        std::fs::write(&manifest, "id = 'local'\nname = 'Local mod'\n").unwrap();
        app.config.game_dir = config.game_dir;
        app.config.mods.enabled = vec!["local".into()];
        app.discover_mods();
        assert!(matches!(app.mods.resolution, modlist::Resolution::Ok(_)));
        std::fs::write(&manifest, "id = 'local'\nname = 'Local mod'\ndepends = ['new-dependency']\n").unwrap();
        app.play(&[]);
        assert!(matches!(&app.game, GameState::Failed(message) if message.contains("new-dependency")), "{:?}", app.game);
        // (Held back the next time by a mod just being replaced, it is still told as refused: what puts it right
        // clears it then, too.)
        let gate = app.installer.gate();
        let swap = gate.swap(true).unwrap();
        app.play(&[]);
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("Wait for mod installations")), "{:?}", app.last_notice_words());
        assert!(app.refused.is_some() && matches!(&app.game, GameState::Failed(message) if message.contains("new-dependency")), "{:?}", app.game);
        drop(swap);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A game this launcher did not start (one running when it was opened, or its own started
    /// again with a battle's mods) is seen by its lock: while it runs, no mod is removed and no
    /// other game started.
    #[test]
    fn a_game_this_launcher_did_not_start_holds_its_mods() {
        let dir = temp_dir("game_elsewhere");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.config.game_dir = Some(fake_game(&dir));
        app.rescan();
        app.follow_game_elsewhere(&ctx);
        assert!(!app.game_running(), "no game");
        // (A game takes the lock in the folder of the launcher's settings.)
        ta_config::running::hold(&app.store.dir());
        let start = Instant::now();
        while !ta_config::running::held(&app.store.dir()) {
            assert!(start.elapsed() < Duration::from_secs(10), "the lock is taken");
            std::thread::sleep(Duration::from_millis(10));
        }
        app.elsewhere_checked = None;
        app.follow_game_elsewhere(&ctx);
        assert!(app.game_running(), "a game holds the lock");
        // (The pages' buttons wait for it, as their actions do; the update tells what it waits for.)
        assert!(app.removal_blocked().is_some() && app.map_import_blocked().is_some(), "REMOVE and the maps' imports wait");
        assert_eq!(app.update_blocked(), Some(UpdateWait::Game));
        assert_eq!(app.update_waits_for().map(UpdateWait::queued), Some("READY · IT INSTALLS WHEN THE GAME CLOSES"));
        app.apply(Action::Uninstall("escalation".into()), &eframe::Frame::_new_kittest());
        assert!(app.confirm_uninstall.is_none(), "no mod is removed while it runs");
        app.apply(Action::Play, &eframe::Frame::_new_kittest());
        assert!(matches!(app.game, GameState::Idle), "no second game");
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("already running")));
        drop(ctx);
        drop(app);
        // (The lock stays held by this test's process until it ends: its folder is left.)
    }

    /// A game the launcher follows by its lock (one running when it was opened, its own started
    /// again with a battle's mods) that crashes is told as a crash of its own game is, with its
    /// report and its log; one that ends cleanly is not, nor is a report from before it was seen.
    #[test]
    fn a_crash_of_a_game_followed_by_its_lock_is_told() {
        let dir = temp_dir("game_elsewhere_crash");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let logs = app.log_dir();
        std::fs::create_dir_all(&logs).unwrap();
        let crash = |words: &str| std::fs::write(logs.join("crash.txt"), format!("TA Reborn 1.0.6 (qa) crashed: panicked at apps\\ta_game\\src\\app.rs:1:1: {words}\nthread: main\n")).unwrap();
        // (A report of a game before this one.)
        crash("an older crash");
        std::fs::File::options().write(true).open(logs.join("crash.txt")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
        let lock = app.store.dir().join("game.lock");
        let hold = || {
            let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock).unwrap();
            file.lock().unwrap();
            file
        };
        let follow = |app: &mut LauncherApp| {
            app.elsewhere_checked = None;
            app.follow_game_elsewhere(&ctx);
        };
        // A game runs, and ends cleanly: nothing to tell.
        let game = hold();
        follow(&mut app);
        assert!(app.game_running());
        drop(game);
        follow(&mut app);
        assert!(!app.game_running());
        assert!(matches!(app.game, GameState::Idle), "the report from before it is not its crash: {:?}", app.game);
        // Another, which crashes: told, its report and log offered.
        let game = hold();
        follow(&mut app);
        std::fs::write(logs.join("game.log"), "INFO TA Reborn 1.0.6\n").unwrap();
        crash("a crash for QA");
        drop(game);
        follow(&mut app);
        match &app.game {
            GameState::Exited { success: false, crash: Some(crash), log, .. } => {
                assert!(crash.message.contains("a crash for QA"), "{}", crash.message);
                // (Its log kept beside the report: a game started again writes `game.log` anew.)
                assert_eq!(log.as_deref(), Some(logs.join("crash-game.log").as_path()));
                assert_eq!(std::fs::read_to_string(logs.join("crash-game.log")).unwrap(), "INFO TA Reborn 1.0.6\n");
            }
            other => panic!("the crash is told: {other:?}"),
        }
        assert!(app.game.went_wrong() && !app.game_running());
        // The launcher's own game started itself again, the new one crashing before it took the
        // lock: told too.
        app.game = GameState::Idle;
        let restarted = Instant::now().checked_sub(Duration::from_secs(9)).expect("the computer up for longer than that");
        app.elsewhere = Elsewhere::Restarting(restarted, SystemTime::now());
        crash("a crash on the way up");
        follow(&mut app);
        assert!(matches!(&app.game, GameState::Exited { crash: Some(crash), .. } if crash.message.contains("on the way up")), "{:?}", app.game);
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `--show running`: the launcher as a game running shows it (one it follows by its lock),
    /// for captures; it stays so.
    #[test]
    fn show_running_holds_the_running_state() {
        let dir = temp_dir("show_running");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.show("running");
        for _ in 0..3 {
            app.elsewhere_checked = None;
            app.follow_game_elsewhere(&ctx);
        }
        assert!(app.game_running() && matches!(app.game, GameState::Idle));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Frames until the game started has been seen to end (one that runs on is ended).
    fn until_ended(ctx: &egui::Context, app: &mut LauncherApp) {
        let until = Instant::now() + Duration::from_secs(10);
        while app.game.is_running() && Instant::now() < until {
            frame(ctx, app, RawInput::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!app.game.is_running(), "ended");
    }

    /// A game that will not start, or stops with an error, is told of on the Play page with its
    /// ways back in, whichever page it was started from (from another, nothing on screen said so);
    /// the rail says so for as long as that stands. One that ended as it should moves nobody.
    #[test]
    fn a_game_gone_wrong_is_told_whichever_page_it_was_started_from() {
        let dir = temp_dir("gone_wrong_told");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.config.launcher.on_play = ta_config::OnPlay::Stay;
        // The game played from `page`, ending well or not.
        let play = |app: &mut LauncherApp, page: Page, well: bool| {
            launch::stand_in::game_that_ends(well);
            app.page = page;
            // (The Maps page reads its maps first: a start waits for that.)
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                frame(&ctx, app, RawInput::default());
                if app.start_waits_for().is_none() || Instant::now() > until { break; }
                std::thread::sleep(Duration::from_millis(10));
            }
            app.push(Action::Play);
            frame(&ctx, app, RawInput::default());
            assert!(app.game.is_running(), "{page:?}: {:?}, {:?}", app.game, app.last_notice_words());
            until_ended(&ctx, app);
        };
        for page in [Page::Maps, Page::Mods, Page::Settings] {
            play(&mut app, page, true);
            assert_eq!(app.page, page, "it ended as it should: the player stays where they are");
            assert_eq!((app.outcome(), app.nav_badge(Page::Play)), (None, (None, None)));
            play(&mut app, page, false);
            assert!(app.game.went_wrong());
            assert_eq!(app.page, Page::Play, "started from {page:?}, told on the Play page");
            assert_eq!(app.nav_badge(Page::Play), (Some(("!".to_owned(), RED)), Some("LAUNCH FAILED".to_owned())), "and by the rail, from any page");
        }
        // Not from under a dialog: a notice leads there.
        app.page = Page::Mods;
        app.whats_new = Some(("2.1.0".into(), "Notes.".into()));
        app.game_ended(&ctx);
        assert_eq!(app.page, Page::Mods, "the page under the dialog stays");
        let notice = app.last_notice().expect("told");
        assert_eq!((notice.text.as_str(), notice.color), ("LAUNCH FAILED", RED));
        assert!(matches!(notice.action, Some(("SHOW", Action::ShowOutcome))));
        app.whats_new = None;
        app.apply(Action::ShowOutcome, &eframe::Frame::_new_kittest());
        assert_eq!(app.page, Page::Play);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A game the launcher only follows (started by itself, or again with a battle's mods) that
    /// ends as it should is the last one: a failure before it is no longer told.
    #[test]
    fn a_game_elsewhere_that_ends_well_takes_an_older_failure_away() {
        let dir = temp_dir("elsewhere_clears");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.game = GameState::Failed("an older failure".into());
        let lock = std::fs::File::create(app.store.dir().join("game.lock")).unwrap();
        lock.lock().unwrap();
        for running in [true, false] {
            if !running { lock.unlock().unwrap(); }
            app.elsewhere_checked = None;
            app.follow_game_elsewhere(&ctx);
            assert_eq!(app.game_running(), running);
            assert!(app.outcome().is_none(), "not while another runs, nor once that has ended");
        }
        assert!(matches!(app.game, GameState::Idle), "{:?}", app.game);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The game's start is told in one notice, the benchmark's too (which had "good hunting"
    /// before how to stop it), and gone as the game ends: "Press Esc in the game" told over the
    /// results had the player press Esc in the launcher.
    #[test]
    fn what_is_said_of_a_start_is_one_notice_that_goes_with_the_game() {
        let dir = temp_dir("start_told_once");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        launch::stand_in::game_that_ends(true);
        for (action, words) in [(Action::QuickBenchmark, "Benchmark started. Press Esc in the game to cancel."), (Action::Play, "Game launched — good hunting, Commander")] {
            app.notice = None;
            app.notices.clear();
            app.apply(action, &eframe::Frame::_new_kittest());
            assert!(app.game.is_running(), "{:?}", app.game);
            let told: Vec<&str> = app.notice.iter().chain(&app.notices).map(|notice| notice.text.as_str()).collect();
            assert_eq!(told, [words]);
            until_ended(&ctx, &mut app);
            assert!(app.notice.iter().chain(&app.notices).all(|notice| notice.text != words), "gone with the game");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An error still waiting its turn is not dropped for the notices given after it (three
    /// installs that failed behind a busy moment); and the same words said again with a button
    /// have it.
    #[test]
    fn an_error_waiting_is_not_dropped_for_the_notices_after_it() {
        let dir = temp_dir("errors_wait");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.notice = None;
        app.notices.clear();
        // (Words of no language: never sent for translation.)
        app.notify(String::from("First"), GREEN);
        for n in 0..3 { app.notify(format!("Trouble {n}"), RED); }
        for n in 0..NOTICES_WAITING * 2 { app.notify(format!("Busy {n}"), AMBER); }
        let errors = app.notices.iter().filter(|notice| notice.color == RED).count();
        assert_eq!(errors, 3, "{:?}", app.notices.iter().map(|notice| &notice.text).collect::<Vec<_>>());
        assert_eq!(app.notices.len(), NOTICES_WAITING, "a few at most wait");
        assert_eq!(app.notices.back().map(|notice| notice.text.clone()), Some(format!("Busy {}", NOTICES_WAITING * 2 - 1)), "the newest among them");
        app.notify_with(String::from("Trouble 1"), RED, "SHOW", Action::ShowOutcome);
        let trouble = app.notices.iter().filter(|notice| notice.text == "Trouble 1").collect::<Vec<_>>();
        assert!(trouble.len() == 1 && trouble[0].action.is_some(), "one notice, with the button");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What a start was refused for, put right: the Play page is ready again by itself, with
    /// nothing left to say it failed. Until then it says so.
    #[test]
    fn a_refusal_put_right_is_no_longer_told() {
        let dir = temp_dir("refusal_put_right");
        std::fs::write(dir.join("config.toml"), "[mods]\nenabled = [\"gone\"]\n").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.play(&[]);
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.outcome(), Some("LAUNCH FAILED"), "the order is as it was");
        app.config.mods.enabled.clear();
        app.mods.refresh(&app.config.mods.enabled);
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(app.game, GameState::Idle), "put right in the load order: {:?}", app.game);
        // The settings that could not be saved, saved since (RETRY).
        let path = app.store.path.clone();
        std::fs::write(dir.join("blocked"), "a file cannot hold config.toml").unwrap();
        app.store.path = dir.join("blocked/config.toml");
        app.config.audio.master = 0.17;
        app.play(&[]);
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.outcome(), Some("LAUNCH FAILED"), "{:?}", app.store.status);
        app.store.path = path;
        app.store.flush(&mut app.config).unwrap();
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(app.game, GameState::Idle), "{:?}", app.game);
        // A game that did not start for another reason (its program gone) is told as before.
        app.play(&[]);
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.outcome(), Some("LAUNCH FAILED"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// PLAY while a game runs is answered by that, and leaves the game as it is known, whatever
    /// else would have refused the start (a profile that cannot be read had it forgotten: still
    /// running, and no longer watched).
    #[test]
    fn play_while_a_game_runs_leaves_that_game_known() {
        let dir = temp_dir("running_first");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.game = launch::stand_in::game_running();
        app.profiles.error = Some("damaged".into());
        app.play(&[]);
        assert!(app.game.is_running(), "{:?}", app.game);
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("already running")));
        app.game.end();
        until_ended(&ctx, &mut app);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// WHEN THE GAME STARTS: CLOSE closes the launcher when nothing would be lost by it: an
    /// update that failed is no work under way. One that is keeps it, down on the taskbar.
    #[test]
    fn a_failed_update_does_not_keep_the_launcher_from_closing() {
        let dir = temp_dir("close_after_failed_update");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.store.flush(&mut app.config).unwrap();
        app.game = launch::stand_in::game_running();
        let mut goes = |step: Step| {
            app.download = Some(crate::update::Download::shown("9.9.9", step));
            app.after_launch = Some(ta_config::OnPlay::Close);
            let output = frame(&ctx, &mut app, RawInput::default());
            let commands: Vec<_> = output.viewport_output.into_values().flat_map(|viewport| viewport.commands).collect();
            (commands.contains(&egui::ViewportCommand::Close), commands.contains(&egui::ViewportCommand::Minimized(true)))
        };
        assert_eq!(goes(Step::Downloading { got: 1, total: 2, since: Instant::now() }), (false, true), "a download would be lost");
        assert_eq!(goes(Step::Failed("no connection".into())), (true, false), "a failed one would not");
        app.game.end();
        until_ended(&ctx, &mut app);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// DEPLOYING COMMANDER stands until the game's window is in front of the launcher's (the page
    /// came back for a second or two, as if nothing had been pressed), and the launcher goes down
    /// then: not before its own moment is over, nor for ever where no window comes.
    #[test]
    fn the_deployment_stands_until_the_games_window_is_in_front() {
        let dir = temp_dir("deployment_stands");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.game = launch::stand_in::game_running();
        // A frame at `time`, the launcher's window in front or not: whether the scene stands, and
        // whether the launcher goes down to the taskbar.
        let at = |app: &mut LauncherApp, time: f64, front: bool, events: Vec<egui::Event>| {
            let mut input = RawInput { time: Some(time), events, ..Default::default() };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(front);
            let output = frame(&ctx, app, input);
            (app.launching.is_some(), output.viewport_output.values().flat_map(|viewport| &viewport.commands).any(|command| *command == egui::ViewportCommand::Minimized(true)))
        };
        let start = |app: &mut LauncherApp, time: f64| {
            app.launching = Some(time);
            app.launch_ends = None;
            app.after_launch = Some(ta_config::OnPlay::Minimise);
        };
        start(&mut app, 10.0);
        for time in [10.0, 11.9, 14.0] {
            assert_eq!(at(&mut app, time, true, Vec::new()), (true, false), "the game's window is not there yet ({time})");
        }
        assert_eq!(at(&mut app, 14.1, false, Vec::new()), (true, false), "it is: the scene closes");
        assert_eq!(at(&mut app, 14.5, false, Vec::new()), (false, true), "and the launcher goes down behind it");
        // The game's window there at once: the scene has its moment.
        start(&mut app, 20.0);
        assert_eq!(at(&mut app, 20.5, false, Vec::new()), (true, false));
        assert_eq!(at(&mut app, 21.7, false, Vec::new()), (true, false));
        assert_eq!(at(&mut app, 21.9, false, Vec::new()), (false, true));
        // None at all: not for ever; and a click puts it away, without reaching the page under it.
        start(&mut app, 30.0);
        assert_eq!(at(&mut app, 39.9, true, Vec::new()), (true, false));
        assert_eq!(at(&mut app, 40.1, true, Vec::new()), (false, true));
        start(&mut app, 50.0);
        let pos = pos2(600.0, 400.0);
        let button = |pressed| vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
        at(&mut app, 53.0, true, Vec::new());
        at(&mut app, 53.1, true, button(true));
        assert_eq!(at(&mut app, 53.2, true, button(false)), (true, false));
        assert_eq!(at(&mut app, 53.6, true, Vec::new()), (false, true));
        // The game's window over the whole of the launcher's, which is not drawn any more (told so
        // on macOS and X11), or the launcher minimised by hand: down it goes, or closed, at once.
        for (then, command) in [(ta_config::OnPlay::Minimise, egui::ViewportCommand::Minimized(true)), (ta_config::OnPlay::Close, egui::ViewportCommand::Close)] {
            start(&mut app, 60.0);
            app.after_launch = Some(then);
            assert_eq!(at(&mut app, 60.2, true, Vec::new()), (true, false));
            let mut input = RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().occluded = Some(true);
            let output = ctx.run_logic(&input, |ctx| app.logic(ctx, &mut eframe::Frame::_new_kittest()));
            assert!(app.launching.is_none() && app.after_launch.is_none());
            assert!(output.viewport_commands.values().flatten().any(|sent| *sent == command), "{then:?}: {:?}", output.viewport_commands);
        }
        app.game.end();
        until_ended(&ctx, &mut app);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Enter plays as it goes down, not as it repeats: held from a dialog it answered, it started
    /// the game.
    #[test]
    fn enter_held_from_a_dialog_does_not_play() {
        let dir = temp_dir("enter_held");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.store.flush(&mut app.config).unwrap();
        frame(&ctx, &mut app, RawInput::default());
        app.whats_new = Some(("2.1.0".into(), "Notes.".into()));
        frame(&ctx, &mut app, key_down(egui::Key::Enter));
        app.whats_new = None;
        for _ in 0..3 {
            frame(&ctx, &mut app, key_down(egui::Key::Enter));
            assert!(matches!(app.game, GameState::Idle), "{:?}", app.game);
        }
        frame(&ctx, &mut app, key_up(egui::Key::Enter));
        frame(&ctx, &mut app, key_down(egui::Key::Enter));
        assert!(matches!(app.game, GameState::Failed(_)), "pressed anew, it plays (no game is built here)");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The window goes as its close is taken, not once the work under way has ended (up to 45
    /// seconds of a window that no longer answers); not while it asks first.
    #[test]
    fn the_window_is_gone_as_soon_as_it_is_closed() {
        let dir = temp_dir("closed_hidden");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.store.flush(&mut app.config).unwrap();
        // Closed: whether the window goes, and whether the close is put off.
        let close = |app: &mut LauncherApp| {
            let mut input = RawInput::default();
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
            let commands = frame(&ctx, app, input).viewport_output.remove(&egui::ViewportId::ROOT).unwrap().commands;
            (commands.contains(&egui::ViewportCommand::Visible(false)), commands.contains(&egui::ViewportCommand::CancelClose))
        };
        assert_eq!(close(&mut app), (true, false));
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Downloading { got: 1, total: 2, since: Instant::now() }));
        assert_eq!(close(&mut app), (false, true), "asked first: it stays up");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An update that failed is tried again with what the source names now: the files that failed
    /// are not fetched again where the release has been put right or followed by another; one
    /// taken back is offered no more. (No setup is run here: none of these can be fetched. On
    /// Windows, the one system that updates itself: the others are shown the release's page.)
    #[cfg(windows)]
    #[test]
    fn a_failed_update_is_tried_again_with_what_is_released_now() {
        let dir = temp_dir("update_again");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.pretend_installed = true;
        let source = dir.join("release.toml");
        let release = |version: &str| {
            let file = |name: &str| url::Url::from_file_path(dir.join(format!("{version}-{name}"))).unwrap();
            let (setup, sums) = (file("setup.exe"), file("SHA256SUMS.txt"));
            std::fs::write(&source, format!("version = '{version}'\nurl = ''\nsetup_windows_x64 = '{setup}'\nsetup_windows_arm64 = '{setup}'\nsums = '{sums}'\n")).unwrap();
        };
        app.config.updates.url = format!("file:{}", source.display());
        let until = |app: &mut LauncherApp, what: &dyn Fn(&LauncherApp) -> bool| {
            let end = Instant::now() + Duration::from_secs(10);
            while !what(app) && Instant::now() < end {
                frame(&ctx, app, RawInput::default());
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(what(app));
        };
        let failed = |version: &'static str| move |app: &LauncherApp| app.download.as_ref().is_some_and(|d| d.version == version && matches!(d.step, Step::Failed(_)));
        release("99.0.0");
        app.push(Action::CheckUpdates);
        until(&mut app, &|app| matches!(app.update, UpdateState::Available(_)));
        app.push(Action::Update);
        until(&mut app, &failed("99.0.0"));
        assert!(!app.update_coming() && !app.update_go);
        release("99.0.1");
        app.push(Action::Update);
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.update_coming() && matches!(&app.update, UpdateState::Available(release) if release.version == "99.0.0"), "asked first, the offer standing");
        until(&mut app, &failed("99.0.1"));
        // Taken back: said so, and nothing fetched.
        release("0.0.1");
        app.push(Action::Update);
        until(&mut app, &|app| matches!(app.update, UpdateState::UpToDate));
        assert!(app.download.is_none() && !app.update_go && app.update_again.is_none());
        assert_eq!(app.last_notice().map(|notice| notice.text.clone()), Some(app.update.describe()));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A launcher left open with a version on offer hears of the next one: offered in its place,
    /// though the first was put away; the same again changes nothing; no answer, the offer stands.
    #[test]
    fn the_version_on_offer_gives_way_to_the_next() {
        let dir = temp_dir("update_next");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let release = |version: &str| UpdateState::Available(crate::update::Release { version: version.into(), ..Default::default() });
        let offered = |app: &LauncherApp| match &app.update { UpdateState::Available(release) => release.version.clone(), other => other.describe() };
        app.update = release("99.0.0");
        app.update_hidden = true;
        for (answer, version, hidden) in [(release("99.0.0"), "99.0.0", true), (UpdateState::Failed("no connection".into()), "99.0.0", true), (release("99.0.1"), "99.0.1", false)] {
            app.update_again = Some(answer);
            frame(&ctx, &mut app, RawInput::default());
            assert_eq!((offered(&app).as_str(), app.update_hidden), (version, hidden));
            assert!(app.update_again.is_none() && app.download.is_none(), "nothing is fetched unasked");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A film (`--film`) leaves its settings as it has them: never set up for the computer it is
    /// made on (its graphics level, screen size), as a capture is not.
    #[test]
    fn a_film_does_not_set_its_settings_up_for_the_computer() {
        let dir = temp_dir("film_first_start");
        let path = dir.join("config.toml");
        Config::default().save_to(&path).unwrap();
        let film = dir.join("film.toml");
        let (_ctx, mut app) = launcher(&path, &["--pretend-missing", "--film", film.to_str().unwrap()]);
        app.skins.shutdown();
        assert!(app.first_run.is_none());
        assert!(app.config.first_start() && app.config.graphics == Config::default().graphics, "the graphics as the film has them");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A film shows what stays in the launcher: a map pressed on the Play page opens the Maps page.
    /// What would open anything else it leaves out.
    #[test]
    fn a_film_turns_the_launchers_own_pages() {
        let dir = temp_dir("film_pages");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let script = dir.join("film.toml");
        std::fs::write(&script, "fps = 10\nseconds = 1.0\npixels = [800,600]\npoints = [800.0,600.0]\npointer = [50.0,60.0]\n").unwrap();
        app.film = Some(crate::film::Film::open(&script).unwrap());
        let folder = dir.join("opened");
        app.apply(Action::OpenFolder(folder.clone()), &eframe::Frame::_new_kittest());
        assert!(!folder.exists());
        for action in [Action::ShowMap("Moon Base".into()), Action::QuickBattle("Moon Base".into())] {
            app.page = Page::Play;
            app.apply(action, &eframe::Frame::_new_kittest());
            assert_eq!(app.page, Page::Maps);
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The game started before the launcher ever was takes its version as seen (its first start
    /// set the game up): the launcher opened then tells of no update. (The settings of a player
    /// of an earlier version, which name none, still tell of this one.)
    #[test]
    fn the_launcher_opened_after_the_games_first_start_tells_of_no_update() {
        let dir = temp_dir("game_first");
        let path = dir.join("config.toml");
        let mut game_first = Config::default();
        game_first.graphics.preset = ta_config::Preset::Ultra;
        game_first.graphics.set_up = true;
        game_first.launcher.seen_version = env!("CARGO_PKG_VERSION").into();
        game_first.save_to(&path).unwrap();
        let (_ctx, mut app) = launcher(&path, &["--pretend-missing"]);
        app.skins.shutdown();
        assert!(app.news.is_none() && app.first_run.is_none(), "{:?}", app.news);
        drop(app);
        // (Without the version, as an earlier version's settings: what is new is told, where the
        // changelog of this version is found.)
        game_first.launcher.seen_version.clear();
        game_first.save_to(&path).unwrap();
        let (_ctx, mut app) = launcher(&path, &["--pretend-missing"]);
        app.skins.shutdown();
        let notes = launch::app_dir().and_then(|dir| crate::news::changelog(&dir)).and_then(|path| std::fs::read_to_string(path).ok()).and_then(|text| crate::news::newest(&text));
        if notes.is_some_and(|release| release.version == env!("CARGO_PKG_VERSION")) {
            assert!(app.news.is_some());
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A saved game or replay of Your battles deleted (or moved) since the list was made is said
    /// so when chosen, not handed to the game to fail with an exit code; the list is made again.
    #[test]
    fn a_battle_gone_since_it_was_listed_is_said_so() {
        let dir = temp_dir("battle_gone");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let gone = crate::battles::Record { path: dir.join("saves").join("gone.tasav"), title: "Gone".into(), length: 60, when: SystemTime::now(), autosave: false, playable: true, current: true, mods: None };
        app.open_battle(gone.clone(), "--load");
        assert!(app.actions.is_empty(), "nothing handed to the game");
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("saved game is no longer there") && notice.color == AMBER));
        app.open_battle(crate::battles::Record { path: dir.join("replays").join("gone.tarep"), ..gone }, "--replay");
        assert!(app.actions.is_empty());
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("replay is no longer there")));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A saved game or replay dropped on the window with no original game found says so (the
    /// drop's words promise the game opens it), on the Play page, which shows how to find it;
    /// PLAY by any way then says why nothing starts.
    #[test]
    fn a_battle_dropped_with_no_install_found_says_so() {
        let dir = temp_dir("drop_no_install");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        for name in ["battle.tasav", "battle.tarep"] {
            app.page = Page::Mods;
            app.notice = None;
            app.notices.clear();
            let file = dir.join(name);
            std::fs::write(&file, b"").unwrap();
            frame(&ctx, &mut app, dropped(&file));
            frame(&ctx, &mut app, RawInput::default());
            assert_eq!(app.page, Page::Play, "{name}");
            assert!(matches!(app.game, GameState::Idle));
            assert!(app.last_notice().is_some_and(|notice| notice.text.contains(name) && notice.color == AMBER), "{name}");
        }
        app.notice = None;
        app.notices.clear();
        app.apply(Action::PlayWith(vec!["--skip-intro".into()]), &eframe::Frame::_new_kittest());
        assert!(matches!(app.game, GameState::Idle));
        assert!(app.last_notice().is_some_and(|notice| notice.text.contains("Total Annihilation was not found")));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mods that download, unpack or wait for the game to close hold no start up: nothing the game
    /// reads changes before the gate lets it. A start that comes to nothing opens the gate again.
    #[test]
    fn a_game_starts_while_mods_download() {
        use crate::getmods::Stage;
        let dir = temp_dir("launch_downloading");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        for stage in [Stage::Queued, Stage::Downloading { got: 40, total: 100, since: Instant::now() }, Stage::Unpacking, Stage::Waiting] {
            app.installer.stages.insert("updating-mod".into(), stage.clone());
            for action in [Action::Play, Action::PlayWith(vec!["--open-skirmish".into()])] {
                app.game = GameState::Idle;
                app.apply(action, &eframe::Frame::_new_kittest());
                assert!(matches!(&app.game, GameState::Failed(why) if why.contains(launch::GAME_EXE)), "{stage:?}: it went as far as the game's program");
                assert!(app.installer.gate().swap(true).is_ok(), "{stage:?}: no game runs after all");
            }
        }
        // The words of a start with a mod under way: which, or how many.
        assert_eq!(app.launched_words(), "Game launched. updating-mod goes on installing while you play.");
        app.installer.stages.insert("totalmayhem".into(), Stage::Queued);
        assert_eq!(app.launched_words(), "Game launched. 2 mods go on installing while you play.");
        app.installer.stages.remove("updating-mod");
        assert_eq!(app.launched_words(), "Game launched. Total Mayhem goes on installing while you play.");
        app.installer.stages.clear();
        assert!(!app.launched_words().contains("installing"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Within a swap that takes long (a virus scanner on the mod's files) no way to start a game
    /// starts one, nor changes anything for it.
    #[test]
    fn every_launch_route_waits_for_a_mod_being_replaced() {
        let dir = temp_dir("launch_install_busy");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.config.game_dir = Some(fake_game(&dir));
        app.rescan();
        let gate = app.installer.gate();
        let swap = gate.swap(true).unwrap();
        // (One of a moment is waited for: only then is it one that takes long.)
        assert_eq!(app.start_waits_for(), None);
        assert!(app.installer.game_starts().is_none());
        assert!(app.start_waits_for().is_some() && app.removal_blocked().is_some());
        app.config.mods.enabled = vec!["escalation".into(), "my-addon".into()];
        for action in [Action::Play, Action::PlayWith(vec!["--open-skirmish".into()]), Action::Benchmark, Action::QuickBenchmark, Action::PlayMod("totalmayhem".into())] {
            let benchmark = matches!(action, Action::Benchmark | Action::QuickBenchmark);
            app.notice = None;
            app.notices.clear();
            app.apply(action, &eframe::Frame::_new_kittest());
            assert!(matches!(app.game, GameState::Idle), "no child may read files during replacement");
            // (The benchmark's own page says why, where its buttons say it too.)
            if benchmark {
                assert!(app.benchmarks.not_started && app.benchmarks.stopped.as_deref().is_some_and(|why| why.contains("Wait for mod installations")));
                assert_eq!(app.page, Page::Benchmark);
            } else {
                assert!(app.last_notice().is_some_and(|notice| notice.text.contains("Wait for mod installations")));
            }
            assert!(app.benchmarks.running.is_none());
            // (The card's PLAY turns its mod on for its game: refused, the order stays as it was.)
            assert_eq!(app.config.mods.enabled, ["escalation", "my-addon"]);
        }
        drop(swap);
        assert_eq!(app.start_waits_for(), None);
        drop(ctx); drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_skin_save_as_retains_the_original_edit_target() {
        let dir = temp_dir("skin_save_as_failure");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let mut pack = ta_skins::load("builtin:desert", &dir).unwrap();
        pack.manifest.id = "existing-skin".into();
        app.skins.editor = Some(crate::skin_editor::Editor::open(pack, Some("existing-skin".into())));
        // An unwritable library path makes the asynchronous save fail.
        let root = dir.join("skins");
        std::fs::write(&root, b"not a directory").unwrap();
        app.apply(Action::SaveSkinAs("Copy".into()), &eframe::Frame::_new_kittest());
        app.skins.shutdown();
        assert!(app.skins.feedback.as_ref().is_some_and(|feedback| feedback.error));
        assert_eq!(app.skins.editor.as_ref().unwrap().id.as_deref(), Some("existing-skin"), "a failed copy must not redirect the next Save");
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pending_skin_operations_cannot_complete_into_a_replacement_editor() {
        let dir = temp_dir("skin_pending_editor");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        // A passive startup scan may finish after a new editor is opened.
        app.apply(Action::NewSkin, &eframe::Frame::_new_kittest());
        let serial = app.skins.editor.as_ref().unwrap().serial;
        app.skins.shutdown();
        app.skins.start(dir.join("skins"), crate::skins::Operation::ReadImage {
            path: dir.join("missing.png"), scope: None, texture: "armour".into(),
        });
        app.apply(Action::NewSkin, &eframe::Frame::_new_kittest());
        app.apply(Action::CustomizeSkin("builtin:desert".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.skins.editor.as_ref().unwrap().serial, serial, "the pending image belongs to this editor");
        app.skins.shutdown();
        assert_eq!(app.skins.editor.as_ref().unwrap().serial, serial);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mods_that_cannot_be_loaded_together_are_refused_at_play() {
        let dir = temp_dir("launch_mods_refused");
        std::fs::write(dir.join("config.toml"), "[mods]\nenabled = [\"gone\"]\n").unwrap();
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.play(&[]);
        assert!(matches!(&app.game, GameState::Failed(message) if message.contains("cannot be loaded together") && message.contains("gone")), "{:?}", app.game);
        // Without mods (the benchmark's runs), it goes on to start the game (not built here).
        app.game = GameState::Idle;
        app.play(&[OsString::from("--no-mods")]);
        assert!(matches!(&app.game, GameState::Failed(message) if !message.contains("cannot be loaded together")), "{:?}", app.game);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_launch_route_stops_when_settings_cannot_be_saved() {
        let dir = temp_dir("launch_save_failure");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        use_fake_game(&mut app, &dir);
        let blocked = dir.join("blocked");
        std::fs::write(&blocked, "a file cannot hold config.toml").unwrap();
        app.store.path = blocked.join("config.toml");
        app.config.audio.master = 0.17;
        for action in [Action::Play, Action::PlayWith(vec!["--open-skirmish".into()]), Action::Benchmark] {
            let benchmark = matches!(action, Action::Benchmark);
            app.page = Page::Benchmark;
            app.push(action);
            frame(&ctx, &mut app, RawInput::default());
            assert!(matches!(&app.game, GameState::Failed(message) if message.contains("Retry")), "{:?}", app.game);
            assert!(matches!(app.store.status, SaveStatus::Failed(_)), "the save error stays actionable");
            // (The benchmark's start that failed stays on its page, saying why; the others go to
            // Play's, where it is said.)
            if benchmark {
                assert_eq!(app.page, Page::Benchmark, "a benchmark that did not start says so on its page");
                assert!(app.benchmarks.not_started && app.benchmarks.stopped.as_deref().is_some_and(|why| why.contains("Retry")));
            } else {
                assert_eq!(app.page, Page::Play, "the persistent explanation is visible from every launch route");
            }
            assert!(app.launching.is_none() && app.after_launch.is_none() && app.benchmarks.running.is_none());
            assert_eq!(app.config.audio.master, 0.17);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_start_keeps_the_launcher_open() {
        let dir = temp_dir("failed_start_stays");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.game = GameState::Exited { code: Some(1), success: false, ran_for: Duration::from_millis(100), started: SystemTime::now(), log: None, crash: None, error: None, api: None };
        app.after_launch = Some(ta_config::OnPlay::Close);
        let output = frame(&ctx, &mut app, RawInput::default());
        assert!(!output.viewport_output.values().flat_map(|v| &v.commands).any(|c| matches!(c, egui::ViewportCommand::Close | egui::ViewportCommand::Minimized(true))));
        app.after_launch = Some(ta_config::OnPlay::Close);
        app.launching = Some(0.0);
        app.game_ended(&ctx);
        assert!(app.after_launch.is_none() && app.launching.is_none(), "an early exit cancels deferred window actions and the animation");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn offline_mode_also_applies_to_manual_update_checks() {
        let dir = temp_dir("offline_check");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.config.updates.url = "https://example.invalid/releases".into();
        app.config.updates.check = true;
        app.push(Action::CheckUpdates);
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(app.update, UpdateState::NoSource));
        app.config.updates.check = false;
        app.push(Action::RefreshUpdates);
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(app.update, UpdateState::Off));
        app.push(Action::CheckUpdates);
        frame(&ctx, &mut app, RawInput::default());
        assert!(matches!(app.update, UpdateState::NoSource), "manual checks still honor offline mode");
        // A local source remains useful for offline setup testing.
        app.config.updates.check = true;
        let source = dir.join("release.toml");
        std::fs::write(&source, "version = '0.0.1'\nurl = 'https://example.invalid/release'\n").unwrap();
        app.config.updates.url = format!("file:{}", source.display());
        app.push(Action::CheckUpdates);
        frame(&ctx, &mut app, RawInput::default());
        let until = Instant::now() + Duration::from_secs(5);
        while matches!(app.update, UpdateState::Checking(_)) && Instant::now() < until {
            app.update.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(app.update, UpdateState::UpToDate));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Removing a mod asks first; KEEP leaves it, REMOVE takes it out of the load order (its
    /// folder to the Recycle Bin: not done here, the dialog only).
    #[test]
    fn removing_a_mod_asks_first() {
        let dir = temp_dir("remove");
        std::fs::create_dir_all(dir.join("mods").join("keepme")).unwrap();
        std::fs::write(dir.join("mods").join("keepme").join("mod.toml"), "id = \"keepme\"\nname = \"Keep Me\"\n").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.page = Page::Mods;
        app.mods_tab = ModsTab::LoadOrder;
        app.push(Action::Uninstall("keepme".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app, RawInput::default());
        }
        assert_eq!(app.confirm_uninstall.as_deref(), Some("keepme"), "the dialog stays up");
        // Escape closes it, keeping the mod.
        frame(&ctx, &mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.confirm_uninstall.is_none());
        assert!(dir.join("mods").join("keepme").is_dir());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod removed is in no order there is to go back to: UNDO brings back the others, and goes once that
    /// leaves nothing to bring.
    #[test]
    fn a_mod_removed_is_in_no_order_to_go_back_to() {
        let dir = temp_dir("removed_undo");
        for id in ["first", "second", "third"] {
            std::fs::create_dir_all(dir.join("mods").join(id)).unwrap();
            std::fs::write(dir.join("mods").join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\n")).unwrap();
        }
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.page = Page::Mods;
        app.mods_tab = ModsTab::LoadOrder;
        app.config.mods.enabled = ["first", "second", "third"].map(String::from).to_vec();
        app.config.mods.save_set("Alone", &["first".to_string()]);
        app.refresh_mods();
        app.use_mod_set("Alone");
        let order = |app: &LauncherApp| app.notice.iter().chain(&app.notices).find_map(|notice| match &notice.action { Some((_, Action::UseModOrder(order))) => Some(order.clone()), _ => None });
        assert_eq!(order(&app), Some(["first", "second", "third"].map(String::from).to_vec()));
        app.uninstall("second");
        assert!(!dir.join("mods").join("second").exists());
        assert_eq!(order(&app), Some(["first", "third"].map(String::from).to_vec()));
        app.uninstall("third");
        for _ in 0..3 { frame(&ctx, &mut app, RawInput::default()); }
        assert_eq!((order(&app), app.config.mods.enabled.as_slice()), (None, &["first".to_string()][..]), "nothing left to undo");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Every state of the Play page draws: the player's battles, what is new after an update
    /// and its dialog, packages being installed and one that failed.
    #[test]
    fn pages_render_with_battles_news_and_installs() {
        let dir = temp_dir("battles");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        use_fake_game(&mut app, &dir);
        let record = |title: &str, autosave: bool, playable: bool| crate::battles::Record {
            path: dir.join("x.tasav"),
            title: title.into(),
            length: 754,
            when: std::time::SystemTime::now() - Duration::from_secs(3000),
            autosave,
            playable,
            current: playable,
            mods: None,
        };
        app.battles.save = Some(record("Coast To Coast — 2 players", true, true));
        app.battles.replay = Some(record("The Pass — 4 players", false, false));
        app.news = Some(crate::news::Release { version: "2.1.0".into(), date: "2026-10-20".into(), summary: "A. B. C. D.".into() });
        app.whats_new = Some(("2.1.0".into(), "Intro.\n\n### Part\n\n**The world**\n- A fix,\n  running on.\n\nA paragraph.".into()));
        app.installer.packages.insert("brought".into(), "Brought".into());
        app.installer.stages.insert("brought".into(), crate::getmods::Stage::Unpacking);
        app.installer.packages.insert("broken".into(), "Broken".into());
        app.installer.stages.insert("broken".into(), crate::getmods::Stage::Failed("no Total Annihilation content was found in the package".into()));
        render_all_pages(&ctx, &mut app);
        // The game running: its time on the banner, the buttons to continue and watch held.
        app.whats_new = None;
        render_all_pages(&ctx, &mut app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The game ending: the settings it wrote taken in as they are (nothing saved again), and
    /// the launcher's own kept.
    #[test]
    fn the_game_ending_takes_in_its_settings() {
        let dir = temp_dir("ended");
        let path = dir.join("config.toml");
        let (ctx, mut app) = launcher(&path, &[]);
        app.config.launcher.on_play = ta_config::OnPlay::Minimise;
        app.store.flush(&mut app.config).unwrap();
        // The game changed the unit limit in its options, and saved.
        let mut theirs = ta_config::Config::try_load_from(&path).unwrap();
        theirs.gameplay.unit_limit = 777;
        theirs.game_dir = Some(fake_game(&dir));
        let extra = dir.join("additional-mods");
        std::fs::create_dir_all(extra.join("after-game")).unwrap();
        std::fs::write(extra.join("after-game/mod.toml"), "id = 'after-game'\nname = 'After game'\n").unwrap();
        theirs.mods.extra_dir = Some(extra);
        theirs.save_to(&path).unwrap();
        app.game_ended(&ctx);
        assert_eq!(app.config.gameplay.unit_limit, 777);
        assert!(app.detection.install().is_some());
        assert!(app.mods.get("after-game").is_some(), "external mod folders refreshed after returning from game");
        app.skins.shutdown();
        assert_eq!(app.config.launcher.on_play, ta_config::OnPlay::Minimise);
        assert_eq!(app.store.status, SaveStatus::Unchanged, "nothing to save: the file is what the game wrote");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The window's size is kept as the player leaves it (not when maximised), and written
    /// when the launcher closes.
    #[test]
    fn the_window_size_is_kept() {
        let dir = temp_dir("window");
        let path = dir.join("config.toml");
        let (ctx, mut app) = launcher(&path, &[]);
        let mut input = RawInput::default();
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1300.0, 800.0)));
        info.maximized = Some(false);
        frame(&ctx, &mut app, input);
        let mut input = RawInput::default();
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(2560.0, 1400.0)));
        info.maximized = Some(true);
        frame(&ctx, &mut app, input);
        app.on_exit(None);
        let saved = ta_config::Config::try_load_from(&path).unwrap();
        assert_eq!(saved.launcher.window, Some([1300.0, 800.0]));
        assert!(saved.launcher.maximized);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn enlarged_interface_does_not_shrink_the_saved_window_size() {
        let dir = temp_dir("scaled_window");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.config.gameplay.ui_scale = 2.0;
        ctx.set_zoom_factor(2.0);
        frame(&ctx, &mut app, RawInput::default());
        let mut input = RawInput::default();
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(650.0, 400.0)));
        info.maximized = Some(false);
        frame(&ctx, &mut app, input);
        assert_eq!(app.window, Some(([1300.0, 800.0], false)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A window full screen (inside gamescope, SteamOS's Game Mode) keeps the size and the
    /// maximising it has on the desktop, and is not fitted to the screen as a window is.
    #[test]
    fn a_full_screen_window_keeps_its_desktop_size() {
        let dir = temp_dir("fullscreen_window");
        let path = dir.join("config.toml");
        let (ctx, mut app) = launcher(&path, &[]);
        app.window = Some(([1120.0, 720.0], true));
        let mut input = RawInput::default();
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.monitor_size = Some(vec2(1280.0, 800.0));
        info.outer_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
        info.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
        (info.maximized, info.fullscreen) = (Some(false), Some(true));
        let output = frame(&ctx, &mut app, input);
        assert_eq!(app.window, Some(([1120.0, 720.0], true)));
        assert!(app.fitted.is_some(), "looked at once");
        let resized = output.viewport_output.values().flat_map(|v| &v.commands).any(|c| matches!(c, egui::ViewportCommand::InnerSize(_) | egui::ViewportCommand::MinInnerSize(_)));
        assert!(!resized, "a full screen is left as it is");
        app.on_exit(None);
        let saved = ta_config::Config::try_load_from(&path).unwrap();
        assert_eq!((saved.launcher.window, saved.launcher.maximized), (Some([1120.0, 720.0]), true));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A new version: its card on the Play page and the About page's controls draw in each of
    /// its states, its notes open in the dialog, the header's pill brings back a card put away,
    /// and cancelling drops the download.
    #[test]
    fn an_update_shows_in_each_state() {
        let dir = temp_dir("update");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        for what in ["update", "updating", "update-failed"] {
            app.download = None;
            app.show(what);
            render_all_pages(&ctx, &mut app);
        }
        app.download = None;
        app.push(Action::ReleaseNotes);
        frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.whats_new.as_ref().map(|(version, _)| version.as_str()), Some("v2.2.0"), "the version as everywhere else");
        frame(&ctx, &mut app, RawInput::default());
        app.whats_new = None;
        app.update_hidden = true;
        app.page = Page::About;
        app.push(Action::ShowUpdate);
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.page == Page::Play && !app.update_hidden);
        app.show("updating");
        app.push(Action::CancelUpdate);
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.download.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_ready_update_waits_for_unsaved_profile_edits() {
        let dir = temp_dir("update_profile_editor");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.skins.shutdown();
        app.profiles.edit(false);
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Ready(dir.join("not-started.exe"))));
        app.update_go = true;
        app.updates(&ctx);
        assert!(app.update_go, "editing identity must not be interrupted by setup closing the launcher");
        assert!(app.update_error.is_none());
        app.download = None;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_ready_update_preserves_settings_when_saving_fails() {
        let dir = temp_dir("update_save_failure");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        app.skins.shutdown();
        let blocked = dir.join("blocked");
        std::fs::write(&blocked, "not a directory").unwrap();
        app.store.path = blocked.join("config.toml");
        app.config.audio.master = 0.17;
        app.download = Some(crate::update::Download::shown("9.9.9", Step::Ready(dir.join("not-started.exe"))));
        app.update_go = true;
        let output = ctx.run_ui(RawInput::default(), |ui| app.updates(ui.ctx()));
        let SaveStatus::Failed(error) = &app.store.status else { panic!("save failure must remain actionable"); };
        assert_eq!(app.update_error.as_ref(), Some(error), "setup must not run after the failed preflight");
        assert!(!app.update_go, "retry is explicit, not repeated every frame");
        assert_eq!(app.config.audio.master, 0.17);
        assert!(!output.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|c| matches!(c, egui::ViewportCommand::Close)));
        output.drop_without_applying_deltas();
        app.download = None;
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_drops_do_not_launch_or_import_behind_a_dialog() {
        let dir = temp_dir("modal_drop");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let install = fake_game(&dir);
        for dialog in 0..11 {
            match dialog {
                0 => app.show_shortcuts = true,
                1 => app.whats_new = Some(("test".into(), "notes".into())),
                2 => app.confirm_uninstall = Some("test".into()),
                3 => app.mod_validation.selected = Some("test".into()),
                4 => { app.page = Page::Settings; app.settings_view.capture("chat"); }
                5 => egui::Popup::open_id(&ctx, egui::Id::new("drop_menu")),
                6 => app.confirm_close = true,
                7 => app.confirm_end_game = true,
                8 => app.show_progress = true,
                // (The Supreme Commander import's dialog: a modal of its own, not a popup.)
                9 => app.supcom.open = true,
                _ => app.profiles.edit(false),
            }
            for path in [&install, &dir.join("game.tasav"), &dir.join("units.zip"), &dir.join("skin.taskin")] {
                ctx.run_ui(dropped(path), |ui| {
                    // A real menu is kept open by its widget on each frame.
                    if dialog == 5 { egui::Popup::open_id(ui.ctx(), egui::Id::new("drop_menu")); }
                    app.dropped_files(ui.ctx());
                }).drop_without_applying_deltas();
                assert!(app.actions.is_empty(), "no launch or import behind dialog {dialog}");
                assert!(app.config.game_dir.is_none(), "a drop cannot change the installation behind a dialog");
                assert!(app.last_notice().is_some_and(|n| n.text.contains("File drops are unavailable")));
            }
            app.show_shortcuts = false;
            app.whats_new = None;
            app.confirm_uninstall = None;
            app.mod_validation.selected = None;
            app.confirm_close = false;
            app.confirm_end_game = false;
            app.show_progress = false;
            app.supcom.open = false;
            app.settings_view = Default::default();
            egui::Popup::close_all(&ctx);
        }
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A file dropped on the window is on its way at once, on the footer's chip and on the tray, which
    /// comes up for it while it is looked into; dropped again meanwhile, it is not looked into twice.
    /// It goes on in the same row as the mod it is installed as.
    #[test]
    fn a_file_dropped_is_on_its_way_at_once() {
        let dir = temp_dir("drop_seen");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing", "--page", "mods"]);
        app.skins.shutdown();
        let file = dir.join("Big Mod.zip");
        std::fs::write(&file, b"PK").unwrap();
        frame(&ctx, &mut app, RawInput::default());
        let output = frame(&ctx, &mut app, RawInput { dropped_files: vec![std::sync::Arc::new(Dropped(file.clone())), std::sync::Arc::new(Dropped(file))], ..Default::default() });
        assert_eq!(app.drops.len(), 1);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].repaint_delay.is_zero(), "drawn again at once");
        let texts = |output: &egui::FullOutput| {
            let mut shown = Vec::new();
            for shape in &output.shapes { text_shapes(&shape.shape, &mut shown); }
            shown
        };
        // (It is no package: looked into, then installed as a mod, which fails. The tray says so in one row.)
        let (mut on_chip, mut most) = (false, 0);
        let failed = |app: &LauncherApp| app.drops.is_empty() && !app.installer.stages.is_empty() && app.installer.stages.values().all(|stage| matches!(stage, crate::getmods::Stage::Failed(_)));
        let until = Instant::now() + Duration::from_secs(20);
        let mut after = 0;
        while after < 30 && Instant::now() < until {
            let shown = texts(&frame(&ctx, &mut app, RawInput::default()));
            on_chip |= shown.iter().any(|(text, rect)| text == "Big Mod.zip" && rect.min.y > 680.0);
            most = most.max(app.tray.rows());
            if failed(&app) { after += 1; } else { std::thread::sleep(Duration::from_millis(2)); }
        }
        assert!(on_chip && most == 1, "by its name in the footer, one row from first to last: {on_chip} {most}");
        let shown = texts(&frame(&ctx, &mut app, RawInput::default()));
        for words in ["INSTALL FAILED", "Big Mod", "TRY AGAIN"] { assert!(shown.iter().any(|(text, _)| text == words), "{words}: {shown:?}"); }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn closing_ending_and_progress_dialogs_block_navigation_and_page_shortcuts() {
        let dir = temp_dir("modal_shortcuts");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        for dialog in 0..4 {
            app.confirm_close = dialog == 0;
            app.confirm_end_game = dialog == 1;
            app.show_progress = dialog == 2;
            app.supcom.open = dialog == 3;
            app.page = Page::Settings;
            ctx.run_ui(key(egui::Key::Num2, egui::Modifiers::COMMAND), |ui| app.shortcuts(ui.ctx())).drop_without_applying_deltas();
            assert_eq!(app.page, Page::Settings);
            // (Nor a pad's bumpers, nor F5.)
            app.pad_pages = 1;
            ctx.run_ui(key(egui::Key::F5, egui::Modifiers::NONE), |ui| app.shortcuts(ui.ctx())).drop_without_applying_deltas();
            assert_eq!(app.page, Page::Settings, "dialog {dialog}");
            assert!(app.actions.is_empty(), "dialog {dialog}");
            ctx.run_ui(key(egui::Key::F, egui::Modifiers::COMMAND), |ui| app.settings_page(ui)).drop_without_applying_deltas();
            assert!(!ctx.egui_wants_keyboard_input(), "a covered search must not steal the dialog's keys");
            ctx.run_ui(key(egui::Key::F1, egui::Modifiers::NONE), |ui| app.shortcuts(ui.ctx())).drop_without_applying_deltas();
            assert!(!app.show_shortcuts, "a second modal must not open over the current question");
        }
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A window opened maximised (as it was left) stays so: it fills the screen, which is not
    /// taken for a window too big for it.
    #[test]
    fn a_maximised_window_stays_maximised() {
        let dir = temp_dir("maximised");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        let screen = |maximized: bool, inner: egui::Vec2| {
            let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, inner)), ..Default::default() };
            let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            info.monitor_size = Some(vec2(1920.0, 1080.0));
            info.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, inner));
            info.outer_rect = Some(Rect::from_min_size(Pos2::ZERO, inner + vec2(0.0, 31.0)));
            info.maximized = Some(maximized);
            input
        };
        let resized = |output: &egui::FullOutput| output.viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|v| v.commands.iter().any(|c| matches!(c, egui::ViewportCommand::InnerSize(_))));
        let output = frame(&ctx, &mut app, screen(true, vec2(1920.0, 1017.0)));
        assert!(!resized(&output), "left maximised");
        // (Too big a window that is not maximised is fitted.)
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &[]);
        let output = frame(&ctx, &mut app, screen(false, vec2(1920.0, 1040.0)));
        assert!(resized(&output));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The footer's word that the settings were saved reads the clock once: past its time, it asks
    /// for nothing more (read again after the check, the clock could have passed it, and the time
    /// left gone below nothing: a panic).
    #[test]
    fn the_saved_timer_never_goes_below_nothing() {
        if let Some(long_ago) = Instant::now().checked_sub(SAVED_SHOWN + Duration::from_millis(1)) {
            assert_eq!(saved_left(long_ago), None);
        }
        if let Some(just_now) = Instant::now().checked_sub(SAVED_SHOWN - Duration::from_nanos(1)) {
            assert!(saved_left(just_now).is_none_or(|left| left <= Duration::from_millis(1)), "at its end: nothing, or next to nothing");
        }
        assert!(saved_left(Instant::now()).is_some_and(|left| left <= SAVED_SHOWN));
    }

    /// The accessibility tree of the frame `output` ended, and where the control a screen reader
    /// names `label` (or a name starting so) is: its centre.
    fn spoken_centre(output: egui::FullOutput, label: &str) -> Option<Pos2> {
        let nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
        let b = nodes.iter().find(|(_, node)| node.label().is_some_and(|name| name.starts_with(label)))?.1.bounds()?;
        Some(pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
    }

    /// Packages dropped together over installed mods are each asked about in turn (a second
    /// question took the place of the first, whose package was then never installed), the same
    /// package once.
    #[test]
    fn replace_questions_wait_their_turn() {
        let dir = temp_dir("replace_queue");
        for (id, name) in [("myunits", "My Units"), ("mymaps", "My Maps")] {
            let folder = dir.join("mods").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"2\"\n")).unwrap();
        }
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        for file in ["MyUnits.zip", "MyMaps.zip", "MyUnits.zip"] {
            let package = dir.join(file);
            std::fs::write(&package, b"not opened before it is asked").unwrap();
            app.install_package(&package, Terms::default());
        }
        let asked = |app: &LauncherApp| app.confirm_replace.iter().map(|question| question.id().to_string()).collect::<Vec<_>>();
        assert_eq!(asked(&app), ["myunits", "mymaps"], "each asked about once, in turn");
        frame(&ctx, &mut app, RawInput::default());
        let keep = spoken_centre(frame(&ctx, &mut app, RawInput::default()), "KEEP").expect("the first question's KEEP");
        click(&ctx, &mut app, keep);
        assert_eq!(asked(&app), ["mymaps"], "the next asked once the first is answered");
        assert!(!app.installer.stages.contains_key("myunits") && !app.installer.stages.contains_key("mymaps"), "nothing installed unasked");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Such a question is answered while other mods install, and joins them; only the mod's own
    /// install holds it back.
    #[test]
    fn a_question_is_answered_while_other_mods_install() {
        let dir = temp_dir("replace_while_busy");
        let folder = dir.join("mods/mymaps");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), "id = \"mymaps\"\nname = \"My Maps\"\nversion = \"2\"\n").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        let package = dir.join("MyMaps.zip");
        std::fs::write(&package, b"not opened before it is asked").unwrap();
        app.install_package(&package, Terms::default());
        let replace = |app: &mut LauncherApp| {
            // (A red button takes no click in its first half second.)
            for _ in 0..36 { frame(&ctx, app, RawInput::default()); }
            let nodes = frame(&ctx, app, RawInput::default()).platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
            let at = nodes.iter().find(|(_, node)| node.label() == Some("REPLACE")).and_then(|(_, node)| node.bounds()).expect("its REPLACE");
            click(&ctx, app, pos2(((at.x0 + at.x1) / 2.0) as f32, ((at.y0 + at.y1) / 2.0) as f32));
        };
        let under_way = || crate::getmods::Stage::Downloading { got: 40, total: 100, since: Instant::now() };
        app.installer.stages.insert("mymaps".into(), under_way());
        replace(&mut app);
        assert_eq!(app.confirm_replace.len(), 1, "held by its own install");
        app.installer.stages.remove("mymaps");
        app.installer.stages.insert("another".into(), under_way());
        replace(&mut app);
        assert!(app.confirm_replace.is_empty() && app.installer.stages.contains_key("mymaps"), "asked for beside the other");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A click at `at`, as the mouse makes it (moved there, pressed, let go).
    fn click(ctx: &egui::Context, app: &mut LauncherApp, at: Pos2) {
        frame(ctx, app, RawInput { events: vec![egui::Event::PointerMoved(at)], ..Default::default() });
        for pressed in [true, false] {
            frame(ctx, app, RawInput { events: vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }], ..Default::default() });
        }
    }

    /// An update downloaded and checked, waiting to install (here for a mod being installed: Setup
    /// would close the launcher), can be put off: the download is kept, INSTALL NOW installs it
    /// later, and nothing runs by itself once the mod is in.
    #[test]
    fn a_waiting_update_can_be_put_off_and_kept_for_later() {
        let dir = temp_dir("update_put_off");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        app.show("update");
        app.download = Some(crate::update::Download::shown("2.2.0", Step::Ready(dir.join("setup.exe"))));
        app.update_go = true;
        app.installer.stages.insert("catalogue".into(), crate::getmods::Stage::Downloading { got: 40, total: 100, since: Instant::now() });
        app.config.gameplay.reduced_motion = true;
        app.push(Action::ShowUpdate);
        let later = ta_ui::i18n::t("Not now: the download is kept, and INSTALL NOW installs it later");
        let mut output = frame(&ctx, &mut app, RawInput::default());
        // (The page brought to the update's card: the scroll glides there.)
        for _ in 0..30 {
            output = frame(&ctx, &mut app, RawInput::default());
        }
        let at = spoken_centre(output, later).expect("the way to put the update off");
        click(&ctx, &mut app, at);
        assert!(!app.update_go, "put off");
        assert!(matches!(app.download.as_ref().map(|d| &d.step), Some(Step::Ready(_))), "the download kept for later");
        assert!(app.update_error.is_none());
        let output = frame(&ctx, &mut app, RawInput::default());
        assert!(spoken_centre(output, "INSTALL NOW").is_some(), "INSTALL NOW installs it later");
        app.installer.stages.clear();
        frame(&ctx, &mut app, RawInput::default());
        assert!(app.download.is_some() && !app.update_go && !app.close_confirmed, "nothing runs by itself");
        app.download = None;
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `--show update` pictures the update as one this copy installs (UPDATE NOW), offline as the
    /// captures are; pressing it downloads nothing and opens nothing.
    #[test]
    fn a_pictured_update_offers_update_now_and_downloads_nothing() {
        let dir = temp_dir("update_pictured");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        app.show("update");
        app.config.gameplay.reduced_motion = true;
        app.push(Action::ShowUpdate);
        let mut output = frame(&ctx, &mut app, RawInput::default());
        for _ in 0..30 {
            output = frame(&ctx, &mut app, RawInput::default());
        }
        let nodes = output.platform_output.accesskit_update.clone().map(|tree| tree.nodes).unwrap_or_default();
        assert!(!nodes.iter().any(|(_, node)| node.label() == Some(ta_ui::i18n::t("GET THE UPDATE"))), "not the release's page");
        let at = spoken_centre(output, "UPDATE NOW").expect("UPDATE NOW");
        click(&ctx, &mut app, at);
        assert!(app.download.is_none() && !app.update_go, "a picture downloads nothing");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The footer's chip opens the tray over any page, and a row of that leads to its page as the rail
    /// does: the Mods page looks again for mods (one put into the folder meanwhile is there), with the
    /// mod that comes in chosen.
    #[test]
    fn a_row_of_the_tray_opens_its_page_as_the_rail_does() {
        let dir = temp_dir("activity_chip");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        ctx.enable_accesskit();
        app.page = Page::Settings;
        app.installer.stages.insert("talon".into(), crate::getmods::Stage::Downloading { got: 40, total: 100, since: Instant::now() });
        std::fs::create_dir_all(dir.join("mods/dropped")).unwrap();
        std::fs::write(dir.join("mods/dropped/mod.toml"), "id = 'dropped'\nname = 'Dropped'\n").unwrap();
        assert!(app.mods.get("dropped").is_none());
        let mut output = frame(&ctx, &mut app, RawInput::default());
        for _ in 0..2 {
            output = frame(&ctx, &mut app, RawInput::default());
        }
        let at = spoken_centre(output, "Talon · 36%").expect("the chip");
        click(&ctx, &mut app, at);
        for _ in 0..24 { frame(&ctx, &mut app, RawInput::default()); }
        let output = frame(&ctx, &mut app, RawInput::default());
        assert_eq!(app.page, Page::Settings, "the tray comes up over whatever page is shown");
        let row = output.platform_output.accesskit_update.as_ref().and_then(|tree| tree.nodes.iter().find_map(|(_, node)| node.label().filter(|label| label.starts_with("Talon, ") && label.ends_with(", 36%")).map(str::to_string))).expect("its row");
        let at = spoken_centre(output, &row).unwrap();
        click(&ctx, &mut app, at);
        assert_eq!((app.page, app.mod_library.selected.as_str()), (Page::Mods, "talon"));
        assert!(app.mods.get("dropped").is_some(), "the page looked again for mods, as the rail's opening does");
        assert!(!app.tray.tells(), "and the tray is out of the way");
        app.installer.stages.clear();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mods that come in while the game is played are told of once it is over: one, by its name with
    /// PLAY beside it; several, on the tray, which stays until it is put away. What waited for the
    /// game to close counts as come in while it was played, though that ends first.
    #[test]
    fn what_came_in_while_the_game_was_played_is_told_after_it() {
        use crate::getmods::Stage;
        let dir = temp_dir("arrivals");
        for id in ["alpha", "beta"] {
            std::fs::create_dir_all(dir.join("mods").join(id)).unwrap();
            std::fs::write(dir.join("mods").join(id).join("mod.toml"), format!("id = '{id}'\nname = '{id} mod'\n")).unwrap();
        }
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.refresh_mods();
        let run = |app: &mut LauncherApp| for _ in 0..24 { frame(&ctx, app, RawInput::default()); };
        let comes = |app: &mut LauncherApp, id: &str| {
            app.installer.stages.insert(id.into(), Stage::Done { units: 3, maps: 1, id: id.into() });
            app.installer.finished.push(id.into());
        };
        let asked = |app: &mut LauncherApp, id: &str| {
            app.installer.packages.insert(id.into(), format!("{id}.zip"));
            app.installer.stages.insert(id.into(), Stage::Unpacking);
        };

        // (With the tray out of sight: it would say so itself.)
        app.elsewhere = Elsewhere::Shown;
        asked(&mut app, "alpha");
        run(&mut app);
        app.tray = Default::default();
        comes(&mut app, "alpha");
        run(&mut app);
        assert!(app.last_notice().is_none(), "nobody sees it behind the game: {:?}", app.last_notice_words());
        app.elsewhere = Elsewhere::None;
        run(&mut app);
        assert_eq!(app.last_notice_words(), Some(("alpha mod arrived while you were fighting.".into(), Some("PLAY"))));
        (app.notice, app.notices) = (None, Default::default());

        // Two of them, one of which had to wait for the game to close: on the tray, once both are in.
        app.installer.stages.clear();
        app.installer.packages.clear();
        app.elsewhere = Elsewhere::Shown;
        for id in ["alpha", "beta"] { asked(&mut app, id); }
        run(&mut app);
        comes(&mut app, "alpha");
        app.installer.stages.insert("beta".into(), Stage::Waiting);
        run(&mut app);
        app.elsewhere = Elsewhere::None;
        run(&mut app);
        assert!(app.last_notice().is_none(), "the other goes in first: {:?}", app.last_notice_words());
        comes(&mut app, "beta");
        run(&mut app);
        let mut shown = Vec::new();
        for shape in &frame(&ctx, &mut app, RawInput::default()).shapes { text_shapes(&shape.shape, &mut shown); }
        for words in ["ARRIVED WHILE YOU WERE FIGHTING", "alpha mod", "beta mod", "Installed · 3 units · 1 map"] {
            assert!(shown.iter().any(|(text, _)| text == words), "{words}: {shown:?}");
        }
        let tray = app.tray.place().expect("it is up");
        let mut plays: Vec<f32> = shown.iter().filter(|(text, rect)| text == "PLAY" && tray.contains_rect(*rect)).map(|(_, rect)| rect.min.y).collect();
        plays.sort_by(f32::total_cmp);
        // (Lettered as if cut in metal, each is painted several times over.)
        plays.dedup_by(|y, before| (*y - *before).abs() < 10.0);
        assert_eq!(plays.len(), 2, "a PLAY each: {shown:?}");
        assert!(app.last_notice().is_none(), "told on the tray alone: {:?}", app.last_notice_words());

        // One that waited, and was called off: installed another day, no game played, it is news as any other.
        app.tray = Default::default();
        app.installer.stages.clear();
        app.installer.packages.clear();
        asked(&mut app, "alpha");
        app.installer.stages.insert("alpha".into(), Stage::Waiting);
        run(&mut app);
        app.installer.stages.insert("alpha".into(), Stage::Cancelled);
        run(&mut app);
        asked(&mut app, "alpha");
        run(&mut app);
        app.tray.put_away();
        comes(&mut app, "alpha");
        run(&mut app);
        assert!(app.last_notice_words().is_some_and(|(text, _)| text.starts_with("alpha mod is installed")), "{:?}", app.last_notice_words());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Play page's words, and the frame's output, after a few frames at the window's usual
    /// size (its entrance over, the measured heights settled; [`click`] clicks at that size).
    fn play_page_words(ctx: &egui::Context, app: &mut LauncherApp) -> (Vec<String>, egui::FullOutput) {
        app.page = Page::Play;
        app.config.gameplay.reduced_motion = true;
        let mut output = frame(ctx, app, RawInput::default());
        for _ in 0..4 {
            output = frame(ctx, app, RawInput::default());
        }
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            text_shapes(&clipped.shape, &mut texts);
        }
        (texts.into_iter().map(|(text, _)| text).collect(), output)
    }

    /// Mods that cannot be loaded together (one on needs another that is off) keep PLAY from
    /// starting the game: the Play page no longer says ALL SYSTEMS GO and GAME DATA VERIFIED, but
    /// what is wrong, with FIX IT to the load order; the rail's MODS has a "!" for it (not a count
    /// of updates).
    #[test]
    fn mods_that_cannot_be_loaded_together_are_said_on_the_banner_and_the_rail() {
        let dir = temp_dir("load_order_banner");
        for (id, manifest) in [("needs_base", "id = 'needs_base'\nname = 'Needs Base'\ndepends = ['basics']\n"), ("basics", "id = 'basics'\nname = 'Basics'\n")] {
            std::fs::create_dir_all(dir.join("mods").join(id)).unwrap();
            std::fs::write(dir.join("mods").join(id).join("mod.toml"), manifest).unwrap();
        }
        std::fs::write(dir.join("config.toml"), "[mods]\nenabled = ['needs_base']\n").unwrap();
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        ctx.enable_accesskit();
        assert!(matches!(app.mods.resolution, modlist::Resolution::Err(_)), "the fixture's order does not resolve");
        assert_eq!(app.nav_badge(Page::Mods).0.map(|(mark, _)| mark).as_deref(), Some("!"), "the rail says so");
        let (words, output) = play_page_words(&ctx, &mut app);
        for all_clear in ["ALL SYSTEMS GO", "READY FOR DEPLOYMENT", "GAME DATA VERIFIED"] {
            assert!(!words.iter().any(|w| w == all_clear), "{all_clear} while the mods cannot load: {words:?}");
        }
        let at = spoken_centre(output, "FIX IT").expect("the way to put it right");
        click(&ctx, &mut app, at);
        assert_eq!((app.page, app.mods_tab), (Page::Mods, ModsTab::LoadOrder));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With "When the game starts: Close" the launcher is gone as the game runs: a crash then was
    /// never told. The launcher noted the game's start in the logs; at its next start a crash
    /// report written since is the crash card, once.
    #[test]
    fn a_crash_while_the_launcher_was_closed_is_told_at_its_next_start() {
        let dir = temp_dir("unseen_crash");
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        // (The launcher started the game and closed; the game crashed after.)
        std::fs::write(logs.join("game-started"), b"").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(logs.join("game.log"), "[t INFO  ta_render::gpu] GPU: Test card (Vulkan, driver 1)\n").unwrap();
        std::fs::write(logs.join("crash.txt"), "TA Reborn 1.0.9 crashed: panicked at src/app.rs:1:1:\nboom\nthread: main\n").unwrap();
        let (_ctx, app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        assert!(matches!(&app.game, GameState::Exited { crash: Some(crash), success: false, .. } if crash.message == "panicked at src/app.rs:1:1: boom"), "{:?}", app.game);
        drop(app);
        let (_ctx, app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        assert!(matches!(app.game, GameState::Idle), "told once: {:?}", app.game);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A crash told at the next start keeps the game's log beside its report and reads it: the
    /// graphics API it drew with (the other is offered), and none of it written over by a start.
    #[test]
    fn a_crash_told_at_the_next_start_keeps_its_log() {
        let dir = temp_dir("unseen_crash_log");
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("game-started"), b"").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(logs.join("game.log"), "[t INFO  ta_render::gpu] GPU: Test card (Vulkan, driver 1)\n").unwrap();
        std::fs::write(logs.join("crash.txt"), "TA Reborn 1.0.9 crashed: boom\nthread: main\n").unwrap();
        let (_ctx, app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        let GameState::Exited { log: Some(log), api, .. } = &app.game else { panic!("{:?}", app.game) };
        assert_eq!((log.clone(), *api), (logs.join("crash-game.log"), Some(launch::GraphicsApi::Vulkan)));
        assert!(std::fs::read_to_string(log).unwrap().contains("Test card"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Settings, LAUNCHER: SKIP THE INTRO puts `--skip-intro` on every start (once).
    #[test]
    fn skip_the_intro_takes_play_past_the_movies() {
        let dir = temp_dir("skip_intro");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        let args = |app: &LauncherApp, extra: &[&str]| app.start_args(&extra.iter().map(OsString::from).collect::<Vec<_>>());
        assert_eq!(args(&app, &[]), Vec::<OsString>::new(), "off, as it comes");
        app.config.launcher.skip_intro = true;
        assert_eq!(args(&app, &[]), [OsString::from("--skip-intro")]);
        assert_eq!(args(&app, &["--skip-intro", "--open-skirmish"]), ["--skip-intro", "--open-skirmish"].map(OsString::from), "said once");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The window back in front while Total Annihilation is missing: it is looked for again
    /// (installed meanwhile), and said found, by the page it was missing on or, on any other, in a
    /// notice.
    #[test]
    fn the_game_is_looked_for_again_as_the_window_comes_back() {
        for page in [Page::Play, Page::Settings] {
            let dir = temp_dir("refocus_detect");
            let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
            app.skins.shutdown();
            app.page = page;
            assert!(app.detection.install().is_none());
            app.config.game_dir = Some(fake_game(&dir));
            frame(&ctx, &mut app, RawInput::default());
            assert!(app.detection.install().is_none(), "not looked for while the window stays");
            frame(&ctx, &mut app, RawInput { events: vec![egui::Event::WindowFocused(true)], ..Default::default() });
            assert!(app.detection.install().is_some(), "found as the window came back");
            assert_eq!(app.last_notice().is_some_and(|n| n.color == GREEN), page != Page::Play, "{page:?}");
            assert_eq!(app.start.tells(), page == Page::Play);
            drop(app);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// The banner's map of the day, clicked: the Maps page, the map chosen once its maps are read.
    #[test]
    fn the_map_of_the_day_opens_on_the_maps_page() {
        let dir = temp_dir("map_of_the_day");
        let (_ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.apply(Action::ShowMap("moon base".into()), &eframe::Frame::_new_kittest());
        assert_eq!((app.page, app.maps.query.as_str()), (Page::Maps, "moon base"));
        app.choose_wanted_map();
        assert!(app.map_wanted.is_some(), "waits for the maps to be read");
        // (Its maps read: the map chosen, by its name in any case.)
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&dir);
        app.maps.loaded_for = Some(String::new());
        let wanted = app.maps.catalogue.entries.iter().find(|e| e.title == "Moon Base").map(|e| e.key.clone());
        assert!(wanted.is_some());
        app.choose_wanted_map();
        assert_eq!(Some(app.maps.selected.clone()), wanted);
        assert!(app.map_wanted.is_none());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The map of the day pressed on the Play page: the Maps page with that map chosen once the
    /// maps are read, whatever was chosen there before, and QUICK BATTLE's options open on it,
    /// once; not on another map where it is not to be found, nor later, once the player has gone
    /// on to another page.
    #[test]
    fn a_quick_battle_on_the_map_of_the_day_opens_with_it_chosen() {
        let dir = temp_dir("quick_battle_of_the_day");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        app.maps.query = "coast".into();
        app.apply(Action::QuickBattle("Moon Base".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.page, Page::Maps);
        app.maps.choose_wanted(&app.config.maps);
        assert!(!app.maps.take_quick_battle(), "not before its map is there");
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&dir);
        app.maps.loaded_for = Some(String::new());
        app.maps.needs_scan = false;
        let key = |app: &LauncherApp, title: &str| app.maps.catalogue.entries.iter().find(|entry| entry.title == title).map(|entry| entry.key.clone()).expect("the map");
        app.maps.selected = key(&app, "Coast");
        app.maps.choose_wanted(&app.config.maps);
        assert_eq!(app.maps.selected, key(&app, "Moon Base"));
        assert!(app.maps.take_quick_battle() && !app.maps.take_quick_battle(), "open on it, once");
        // (A map that is not there: no battle on the one that is chosen in its place.)
        app.apply(Action::QuickBattle("Nowhere".into()), &eframe::Frame::_new_kittest());
        app.maps.choose_wanted(&app.config.maps);
        assert!(!app.maps.take_quick_battle());
        // (Off to another page before it was: nothing opens on the way back.)
        app.apply(Action::QuickBattle("Moon Base".into()), &eframe::Frame::_new_kittest());
        app.page = Page::Play;
        app.maps_tick(&ctx);
        assert!(!app.maps.open_quick_battle);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The first screen of the launcher in its window as it comes: every way into the game in
    /// sight, both rows of them whole, right after an update too, with what is new told.
    #[test]
    fn every_way_into_the_game_is_on_the_first_screen() {
        let dir = temp_dir("first_screen");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        app.config.gameplay.reduced_motion = true;
        // (The very first start has a card of its own there, and nothing it was updated from.)
        app.first_run = None;
        ctx.enable_accesskit();
        let summary = "Far more can be given a key of your own, turning and moving the view among them, and buildings can be planned over trees, rocks and wrecks, which the constructor reclaims first. On a Mac, two fingers on the trackpad pan and pinch.";
        for news in [true, false] {
            app.news = news.then(|| crate::news::Release { version: "9.9.9".into(), date: String::new(), summary: summary.into() });
            app.page = Page::Play;
            let mut output = frame(&ctx, &mut app, RawInput::default());
            for _ in 0..4 {
                output = frame(&ctx, &mut app, RawInput::default());
            }
            let nodes = output.platform_output.accesskit_update.expect("a tree").nodes;
            let place = |name: &str| nodes.iter().find(|(_, node)| node.role() == egui::accesskit::Role::Button && node.label() == Some(name)).and_then(|(_, node)| node.bounds()).unwrap_or_else(|| panic!("{name}"));
            for name in ["PLAY", "SKIRMISH", "CAMPAIGN", "SCENARIOS", "CONQUEST", "MULTIPLAYER", "TUTORIAL"] {
                let bounds = place(name);
                // (Over the footer, 44 points of the window's 720, and the page's fade above it.)
                assert!(bounds.y0 >= 84.0 && bounds.y1 <= 720.0 - 44.0 - 20.0, "{name} with news={news}: {bounds:?}");
            }
            assert_eq!(nodes.iter().any(|(_, node)| node.label() == Some("WHAT'S NEW")), news);
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The first start's card: SETTINGS opens the Settings page at Graphics, which it is about.
    #[test]
    fn the_first_starts_settings_open_on_graphics() {
        let dir = temp_dir("first_run_settings");
        let (ctx, mut app) = launcher(&dir.join("config.toml"), &["--pretend-missing"]);
        app.skins.shutdown();
        use_fake_game(&mut app, &dir);
        ctx.enable_accesskit();
        let computer = ta_config::hardware::Hardware { gpu: "Test GPU".into(), threads: 8, ..Default::default() };
        app.first_run = Some(FirstRun { computer, level: ta_config::Preset::High, size: (1920, 1080), language: None });
        app.settings_view.open(ta_ui::settings::Category::Sound);
        let (_, output) = play_page_words(&ctx, &mut app);
        // (The card's, in the page: not the rail's SETTINGS.)
        let nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
        let b = nodes.iter().filter(|(_, node)| node.role() == egui::accesskit::Role::Button && node.label() == Some("SETTINGS"))
            .filter_map(|(_, node)| node.bounds()).find(|b| b.x0 > f64::from(NAV_WIDTH)).expect("the card's SETTINGS");
        click(&ctx, &mut app, pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32));
        assert_eq!((app.page, app.settings_view.category()), (Page::Settings, ta_ui::settings::Category::Graphics));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
