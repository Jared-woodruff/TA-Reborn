//! TA Reborn — entry point.

// Release builds are windowed programs: no console window (the log goes to a file).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(all(feature = "memtrack", windows))]
mod memtrack;
/// `--features memtrack`: the heap profiler (`memtrack.rs`).
#[cfg(all(feature = "memtrack", windows))]
#[global_allocator]
static TRACKER: memtrack::Tracker = memtrack::Tracker;
/// The heap: the system's, but that the big blocks a frame gives back are kept for the next (`ta_heap`).
#[cfg(not(all(feature = "memtrack", windows)))]
#[global_allocator]
static HEAP: ta_heap::Heap = ta_heap::Heap::new();
mod accessibility;
mod audio;
mod backdrop;
mod benchmark;
mod battle_history;
mod briefing;
mod campaign;
mod chat;
mod chatter;
mod chronicle;
mod clip_dialog;
mod clips;
mod conquest;
mod conquest_ui;
mod controls;
mod crags;
mod credits;
mod credits_show;
mod credits_song;
mod encyclopaedia;
mod cursor;
mod editor;
mod effects;
#[cfg(any(target_os = "macos", test))]
mod event_gap;
mod feature_strokes;
mod features;
mod fog;
mod game;
mod gamepad;
mod highlights;
mod hint;
mod hud;
mod coach;
mod hud_classic;
mod hud_classic_art;
mod hud_classic_scale;
mod hud_icons;
mod hud_skin;
mod input;
mod instruments;
mod keys;
mod keyboard_pointer;
mod intro;
mod intro_room;
mod intro_room_art;
mod jukebox;
mod lobby;
mod loading;
mod lore;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod pointer_refresh;
mod map_dialog;
mod map_list;
mod map_preview;
mod many;
mod menu;
mod menu_theme;
mod minimap;
mod mod_ai;
mod mod_theme;
mod night;
mod ore;
mod orders;
mod overlay;
mod palette;
mod perspective;
mod perspective_hud;
mod photo;
mod radial;
mod radial_motion;
mod profile_progress;
mod picture;
mod planet;
mod record_mods;
mod replay;
mod replay_scan;
mod film;
mod companion;
mod result;
mod rivals;
mod page_fit;
mod sand_table;
mod scenario;
mod scene;
mod setup;
mod shields;
mod signals;
mod showroom;
mod sound_log;
mod space;
mod stage;
mod steel_letters;
mod stats;
mod steam;
mod strategic;
mod team_markers;
mod theme;
mod timeline;
mod tips;
mod tutorial;
mod ui_walk;
mod world_text;
mod wreck_pose;

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

/// How long a test waits for another thread, or another player on this computer, to do something: longer than any of it takes
/// on the slowest computer the tests run on, all its cores busy. Only a test that fails uses it up.
#[cfg(test)]
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

#[derive(Parser, Debug, Clone)]
#[command(name = "ta-reborn", about = "Total Annihilation Reborn")]
#[command(group(clap::ArgGroup::new("sided").args(["map", "skin_in_battle", "scenario"]).multiple(true)))]
pub struct Args {
    /// Local player profile ID (normally selected in the launcher).
    #[arg(long)]
    pub profile: Option<String>,
    /// Path to the original Total Annihilation install (auto-detected when omitted).
    #[arg(long)]
    pub game_dir: Option<PathBuf>,
    /// Start a skirmish on this map directly (name without extension, e.g. "Coast To
    /// Coast"), skipping the intro and menu.
    #[arg(long)]
    pub map: Option<String>,
    /// With --map: the player's side (ARM, CORE, or another of the game data's), as the
    /// launcher's QUICK BATTLE gives the commander's allegiance; ARM when left out. With
    /// --skin-in-battle: whose units wear the skin. With --scenario: the player's side, where
    /// the scenario offers it.
    #[arg(long, requires = "sided", value_name = "SIDE")]
    pub side: Option<String>,
    /// With --map: how many computer players the player faces, allied against them (one when
    /// left out; at most the map's start positions less the player's).
    #[arg(long, requires = "map", value_name = "N")]
    pub opponents: Option<usize>,
    /// With --map: how well the computer players play: easy, normal (when left out) or hard.
    #[arg(long, requires = "map", value_name = "LEVEL", value_parser = ["easy", "normal", "hard"])]
    pub difficulty: Option<String>,
    /// With --map: the computer players' bonus, in percent: 0 (none, when left out), 25, 50 or
    /// 100 more income and build power each.
    #[arg(long, requires = "map", value_name = "PERCENT", value_parser = bonus_percent)]
    pub bonus: Option<u8>,
    /// With --map: the battle's seed (where the players start, and every chance in it), as the
    /// launcher's QUICK BATTLE draws a new one for each battle. With none of these five, --map
    /// plays the same duel every time (captures).
    #[arg(long, requires = "map", value_name = "N")]
    pub seed: Option<u64>,
    /// Plays the benchmark (its scenes and tests, measured), writes its report to this file and
    /// closes: the launcher's BENCHMARK.
    #[arg(long, value_name = "FILE")]
    pub benchmark: Option<PathBuf>,
    /// The benchmark's kind: `full` (every scene and both tests, about five minutes), `quick`
    /// (what the scores are made of, about a minute and a half) or `stress` (the storm over and over
    /// for ten minutes: whether the computer keeps its pace).
    #[arg(long, value_name = "MODE", default_value = "full", value_parser = ["full", "quick", "stress"])]
    pub benchmark_mode: String,
    /// Photographs staged battles into this folder, for the launcher's Play page, and closes: no window shown, no sound,
    /// nothing else written (`app/launcher_pictures.rs`). Which: `--shots`.
    #[arg(long, hide = true, requires = "shots", value_name = "FOLDER")]
    pub launcher_pictures: Option<PathBuf>,
    /// With --launcher-pictures: the pictures wanted, `<set>/<picture>` each, commas between them (`ta_config::pictures`).
    #[arg(long, hide = true, requires = "launcher_pictures", value_name = "SET/PICTURE", value_delimiter = ',')]
    pub shots: Vec<ta_config::pictures::Shot>,
    /// Skip the intro movies.
    #[arg(long)]
    pub skip_intro: bool,
    /// Open the skirmish setup page directly (for captures and testing).
    #[arg(long, hide = true)]
    pub open_skirmish: bool,
    /// Open the skirmish setup page with this map chosen (name without extension, e.g.
    /// "Coast To Coast"): the launcher's SET UP SKIRMISH.
    #[arg(long, value_name = "MAP")]
    pub skirmish_map: Option<String>,
    /// Open the skirmish setup page with this computer player of a mod (`<mod id>/<its id>`, its
    /// mod on) in the computers' seats against the player: the launcher's PLAY AGAINST IT.
    #[arg(long, value_name = "MOD/ID")]
    pub skirmish_ai: Option<String>,
    /// Open the campaign page directly, at this campaign (its id or title) or the first: the
    /// launcher's OPEN THE CAMPAIGN, for a campaign's map; with `--mission`, at that mission's
    /// briefing (the launcher's NEXT MISSION) rather than starting it.
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "", value_name = "CAMPAIGN")]
    pub open_campaign: Option<String>,
    /// Start a campaign mission directly: "<campaign>:<mission index>", e.g. "arm campaign:0".
    #[arg(long)]
    pub mission: Option<String>,
    /// Start the skirmish last set up again, straight into battle (the launcher's REMATCH); the
    /// skirmish page when there is none to play again.
    #[arg(long, hide = true)]
    pub rematch: bool,
    /// Start in a window at the Low graphics level, without ray tracing and with vsync, for this
    /// run only: the settings are not changed (the launcher's SAFE GRAPHICS, after a crash).
    #[arg(long)]
    pub safe_graphics: bool,
    /// See a unit skin (its id) in battle: an army in it against one in the enemy's skin, over and over,
    /// until a click or Escape closes the game. For this run only: the settings are not changed (the
    /// launcher's SEE IT IN BATTLE).
    #[arg(long, value_name = "SKIN", conflicts_with = "map")]
    pub skin_in_battle: Option<String>,
    /// Start a scenario directly, by its id ("last-stand"); `TA_SCENARIO_DIFFICULTY`
    /// easy|normal|hard.
    #[arg(long)]
    pub scenario: Option<String>,
    /// Start a tutorial lesson directly (1 to 3).
    #[arg(long)]
    pub tutorial: Option<usize>,
    /// Host a multiplayer lobby on this port.
    #[arg(long)]
    pub host: Option<u16>,
    /// Join a multiplayer lobby at "host[:port]".
    #[arg(long)]
    pub join: Option<String>,
    /// With --join: watch the game as a spectator instead of playing.
    #[arg(long)]
    pub watch: bool,
    /// Load a saved game (.tasav) and continue playing it.
    #[arg(long)]
    pub load: Option<std::path::PathBuf>,
    /// Watch a replay (.tarep).
    #[arg(long)]
    pub replay: Option<std::path::PathBuf>,
    /// A replay (.tarep) or saved game (.tasav) to open, as Explorer passes it when one is
    /// double-clicked or dropped on the program.
    #[arg(value_name = "FILE")]
    pub file: Option<PathBuf>,
    /// With --load or --replay: open it as it is, though it was made with other mods or game
    /// data (the launcher asked the player first): a saved game plays its orders over with
    /// today's data, a replay plays back approximately.
    #[arg(long, hide = true)]
    pub anyway: bool,
    /// Hosting: start automatically once this many players are in and ready (testing).
    #[arg(long, hide = true)]
    pub auto_start: Option<usize>,
    /// Print the simulation checksum at this tick, then exit (lockstep testing).
    #[arg(long, hide = true)]
    pub net_check_tick: Option<u64>,
    /// Start in TA's classic oblique projection instead of the perspective camera.
    #[arg(long)]
    pub classic: bool,
    /// Capture a screenshot to this path after `--frames` frames, then exit.
    #[arg(long)]
    pub screenshot: Option<PathBuf>,
    /// Frames to render before taking the screenshot.
    #[arg(long, default_value_t = 20)]
    pub frames: u32,
    /// Window size (defaults to the launcher settings).
    #[arg(long)]
    pub width: Option<u32>,
    #[arg(long)]
    pub height: Option<u32>,
    /// Ignore mods enabled in the launcher.
    #[arg(long)]
    pub no_mods: bool,
    /// Initial camera: focus x,z (map pixels), zoom, yaw and pitch (degrees), e.g. "1500,1200,1.5,0,63".
    #[arg(long)]
    pub camera: Option<String>,
    /// Scripted demo for automated captures ("build", "factory").
    #[arg(long)]
    pub demo: Option<String>,
    /// Open the developer panel (Ctrl+F1) at start, with GPU pass timing on (captures).
    #[arg(long, hide = true)]
    pub dev_panel: bool,
    /// Use the classic interface whatever the settings say (captures).
    #[arg(long, hide = true)]
    pub classic_ui: bool,
    /// Open a page or dialog at start (captures): records, multiplayer, options, loading,
    /// tutorial, space (a scene of the film's, `TA_SPACE=<scene.toml>`);
    /// in a battle also pause, stats, controls, victory, defeat.
    #[arg(long, hide = true)]
    pub open: Option<String>,
    /// Open the map editor on this map (saving writes a new map to the mods folder), or on
    /// a new map when no name follows.
    #[arg(long, num_args = 0..=1, default_missing_value = "")]
    pub editor: Option<String>,
    /// With --editor: open one of its dialogs or tools at start (captures): new, open,
    /// properties, picker, tileset, heights, tiles, copy, features, starts, or demo (every
    /// tool used once through scripted mouse input; demo-save then saves it as a mod).
    #[arg(long, hide = true)]
    pub editor_open: Option<String>,
}

/// Log lines to stderr and to our own log file.
/// The log's file, and whether what is written to it goes to the error output as well.
struct Tee(std::fs::File, bool);

impl std::io::Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.1 {
            let _ = std::io::stderr().write_all(buf);
        }
        self.0.write_all(buf)?;
        // A line is on its way out the moment it is written: the process can end between two
        // writes — a closing window ends it at once on Unix — and the log must not lose the
        // last word.
        self.0.flush()?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if self.1 {
            let _ = std::io::stderr().flush();
        }
        self.0.flush()
    }
}

/// Points this process's error output at `file` when it has none (a release build started
/// without a console and not by the launcher, which gives it the log): whether it did. The
/// runtime's last words (memory run out) are then in the log, not lost.
fn error_output_to(file: &std::fs::File) -> bool {
    #[cfg(all(windows, not(debug_assertions)))]
    {
        use std::os::windows::io::IntoRawHandle;
        use windows::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, SetStdHandle};
        // SAFETY: a query of this process's standard handles.
        let none = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.map_or(true, |h| h.is_invalid() || h.0.is_null());
        if none && let Ok(copy) = file.try_clone() {
            // SAFETY: a file of ours, open for writing, its handle kept open for good.
            return unsafe { SetStdHandle(STD_ERROR_HANDLE, windows::Win32::Foundation::HANDLE(copy.into_raw_handle())) }.is_ok();
        }
        false
    }
    #[cfg(not(all(windows, not(debug_assertions))))]
    {
        let _ = file;
        false
    }
}

/// `--bonus`: a computer player's bonus in percent (0, 25, 50 or 100; a percent sign after it is
/// let be).
fn bonus_percent(text: &str) -> Result<u8, String> {
    text.trim().trim_end_matches('%').parse::<u8>().ok().filter(|&p| ta_sim::AiBonus::from_percent(p).is_some()).ok_or_else(|| "0, 25, 50 or 100".to_string())
}

impl Args {
    /// Automated captures, network probes and launcher benchmarks report errors without
    /// a native dialog that would leave their parent waiting for the process forever.
    fn unattended(&self) -> bool {
        self.capture() || self.net_check_tick.is_some() || self.auto_start.is_some() || self.benchmark.is_some()
    }

    /// A run that only makes pictures (`--screenshot`, the launcher's): its window is not one the player chose, and nothing
    /// it changes is kept.
    pub fn capture(&self) -> bool {
        self.screenshot.is_some() || self.launcher_pictures.is_some()
    }

    /// `--map` with the player's side, opponents, their difficulty or bonus, or a seed: a battle
    /// set up as the launcher's QUICK BATTLE sets it up, not the same duel every time.
    pub fn quick_battle(&self) -> bool {
        self.side.is_some() || self.opponents.is_some() || self.difficulty.is_some() || self.bonus.is_some() || self.seed.is_some()
    }

    fn resolve_record_file(&mut self) -> Result<()> {
        if let Some(file) = self.file.take() {
            match file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).as_deref() {
                Some("tarep") => self.replay = Some(file),
                Some("tasav") => self.load = Some(file),
                _ => anyhow::bail!(ta_ui::i18n::tf("{file} is not a replay (.tarep) or a saved game (.tasav).", &[("file", &file.display())])),
            }
        }
        Ok(())
    }
}

/// Scripted runs (screenshots, network checks, benchmarks) must never stop at a dialog.
static UNATTENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The names of the mods the game runs with (shown on the title screen).
static MOD_NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

pub fn mod_names() -> &'static [String] {
    MOD_NAMES.get().map_or(&[], |v| v.as_slice())
}

/// Why the mods that are on were not loaded, when they were not (the title screen says so).
static MOD_PROBLEM: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn mod_problem() -> Option<&'static str> {
    MOD_PROBLEM.get().map(String::as_str)
}

/// A load order's problem in the player's words, the mods by their names (as the launcher
/// tells it). `problems` are the scan's: a mod "not installed" may be one whose manifest does
/// not read.
fn describe_mod_problem(e: &ta_vfs::mods::ModError, available: &[ta_vfs::mods::ModInfo], problems: &[ta_vfs::mods::ModError]) -> String {
    use ta_ui::i18n::tf;
    use ta_vfs::mods::ModError;
    let name = |id: &str| available.iter().find(|m| m.manifest.id == id).map_or(id.to_string(), |m| m.manifest.name.clone());
    match e {
        ModError::Missing(id) => match ta_vfs::mods::broken_manifest(id, problems) {
            Some(ModError::Manifest { path, message }) => tf("{name} is on, but its manifest {file} does not read: {error}", &[("name", &name(id)), ("file", &ta_vfs::mods::shown_path(path)), ("error", &ta_vfs::mods::error_line(message))]),
            _ => tf("{name} is on, but it is not installed", &[("name", &name(id))]),
        },
        ModError::MissingDependency { module, dependency } => tf("{name} needs {other}, which is not on", &[("name", &name(module)), ("other", &name(dependency))]),
        ModError::Cycle(ids) => tf("These mods each need another loaded before them: {mods}", &[("mods", ids)]),
        ModError::Unreadable { id, message } => tf("{name} could not be read: {error}", &[("name", &name(id)), ("error", message)]),
        ModError::Conflict { module, other } => tf("{name} cannot be on with {other}: turn one of them off", &[("name", &name(module)), ("other", &name(other))]),
        ModError::NeedsNewer { module, version } => tf("{name} needs TA Reborn {version} or later: update TA Reborn, or turn the mod off", &[("name", &name(module)), ("version", version)]),
        ModError::Manifest { .. } | ModError::Depth(_) | ModError::Duplicate { .. } => e.to_string(),
    }
}

/// The graphics a crash is least likely in (`--safe-graphics`): a window, the Low level, no ray
/// tracing, and vsync.
fn safe_graphics(g: &mut ta_config::Graphics) {
    g.window_mode = ta_config::WindowMode::Windowed;
    ta_config::Preset::Low.apply(g);
    g.preset = ta_config::Preset::Low;
    g.ray_tracing = false;
    g.vsync = true;
}

/// The settings a skin is seen in battle with (`--skin-in-battle`): it on the player's units, the enemy's
/// as they are (in Reborn where that is the same skin, for the two to be told apart), and the menus in TA
/// Reborn's own look: the other's pictures would stand before the scene.
fn wear(c: &mut ta_config::Config, skin: &str) {
    let enemy = c.graphics.enemy_skin().to_string();
    c.graphics.enemy_unit_skin = if enemy == skin { "reborn".to_string() } else { enemy };
    c.graphics.unit_skin = skin.to_string();
    c.gameplay.menu_theme = ta_config::MenuTheme::Reborn;
}

/// The original game's folder (its loose files: the readmes the credits come from).
static INSTALL_ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn install_root() -> Option<&'static std::path::Path> {
    INSTALL_ROOT.get().map(|p| p.as_path())
}

pub fn version_label() -> String {
    match env!("TA_BUILD_COMMIT") {
        "" => env!("CARGO_PKG_VERSION").to_string(),
        commit => format!("{} ({commit})", env!("CARGO_PKG_VERSION")),
    }
}

/// Where the executable was loaded. An installed build has no symbols, so a crash report's
/// frames are bare addresses: less this, they are offsets into the release's symbols.
fn image_base() -> usize {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut core::ffi::c_void;
        }
        unsafe { GetModuleHandleW(std::ptr::null()) as usize }
    }
    #[cfg(not(windows))]
    0
}

/// The memory as a crash report gives it (empty where it is not known).
fn memory_line() -> String {
    ta_config::hardware::process_memory().map_or_else(String::new, |m| {
        let (total, free) = ta_config::hardware::system_memory_mb().unwrap_or((0, 0));
        format!("memory: the game's own {} MB (in use {} MB, the most {} MB), the computer's {free} MB free of {total} MB\n", m.private_mb, m.working_set_mb, m.peak_working_set_mb)
    })
}

/// Whether a module (its file's name, lower case) is part of a graphics driver or the graphics
/// system: what a crash in it most likely means for the player.
#[cfg(any(windows, test))]
fn graphics_module(name: &str) -> bool {
    ["amdvlk", "amdxc", "amdxx", "atiumd", "atidxx", "atig6", "nvoglv", "nvwgf2", "nvd3dum", "nvldumd", "nvgpucomp", "igvk", "igd1", "igd12", "igdumd", "igc64", "intelocl", "vulkan-1", "d3d12", "dxgi", "dxcompiler", "d3dcompiler"]
        .iter()
        .any(|k| name.starts_with(k))
}

/// A crash the panic hook never sees (Windows: an access violation in a graphics driver as it
/// compiles a shader, say): `crash.txt` and the log name the module that failed and what the
/// renderer was building then (`ta_render::startup_step`), with the memory and the stack, the
/// launcher shows its first line, and the player is told; then Windows ends the game as it
/// would have.
#[cfg(windows)]
fn report_native_crashes(path: std::path::PathBuf) {
    use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    static PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let _ = PATH.set(path);

    /// The module holding `address` (its file's name) and how far into it the address is.
    fn module_of(address: usize) -> (String, usize) {
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
        let mut module = HMODULE::default();
        // SAFETY: a query of the module an address lies in, its count of users left alone.
        let found = unsafe {
            GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(address as *const u16), &mut module)
        };
        if found.is_err() || module.is_invalid() {
            return ("an unknown module".into(), address);
        }
        let mut name = [0u16; 260];
        // SAFETY: the module's file name into a buffer of our own.
        let len = unsafe { GetModuleFileNameW(Some(module), &mut name) } as usize;
        let file = String::from_utf16_lossy(&name[..len.min(name.len())]);
        (file.rsplit(['\\', '/']).next().unwrap_or(&file).to_string(), address.wrapping_sub(module.0 as usize))
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system's own record of the exception, valid while this runs.
        let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
        let (code, address) = record.map_or((0, 0), |r| (r.ExceptionCode.0 as u32, r.ExceptionAddress as usize));
        let (module, offset) = module_of(address);
        let step = ta_render::startup_step();
        let during = if step.is_empty() { String::new() } else { format!(" while building {step}") };
        let what = if graphics_module(&module.to_ascii_lowercase()) {
            format!("the graphics driver ({module}) failed{during}")
        } else {
            format!("exception {code:#010x} in {module}{during}")
        };
        let thread = std::thread::current();
        let report = format!(
            "TA Reborn {} crashed: {what}\nthread: {}\nloaded at: {:#x}\n{}exception {code:#010x} at {module}+{offset:#x}\n\n{:#}",
            version_label(),
            thread.name().unwrap_or("unnamed"),
            image_base(),
            memory_line(),
            std::backtrace::Backtrace::force_capture()
        );
        log::error!("{report}");
        if let Some(path) = PATH.get() {
            let _ = std::fs::write(path, &report);
        }
        let advice = if graphics_module(&module.to_ascii_lowercase()) { "\n\nUpdating the graphics driver may help." } else { "" };
        message_box("TA Reborn crashed", &format!("{what}.{advice}\n\nThe details were saved to {}.", PATH.get().map_or_else(String::new, |p| p.display().to_string())));
        // EXCEPTION_CONTINUE_SEARCH: Windows goes on as it would have (and ends the game).
        0
    }
    // SAFETY: a filter of our own, set once as the game starts.
    unsafe { SetUnhandledExceptionFilter(Some(filter)) };
}

/// A native error box (Windows); elsewhere, or in scripted runs, the message goes to
/// stderr only.
fn message_box(title: &str, text: &str) {
    if UNATTENDED.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!("{title}: {text}");
        return;
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (t, c) = (wide(text), wide(title));
        // MB_ICONERROR | MB_SETFOREGROUND
        unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10 | 0x1_0000) };
    }
    #[cfg(not(windows))]
    eprintln!("{title}: {text}");
}

fn main() {
    // (To compare: every block goes back to the system at once.)
    #[cfg(not(all(feature = "memtrack", windows)))]
    if std::env::var_os("TA_KEEP_BLOCKS").is_some_and(|v| v == "0") {
        HEAP.keep_nothing();
    }
    // The settings folder kept under the game's old name moves to the new one first.
    let moved = ta_config::adopt_old_folder();
    // (The logs of the settings the game plays with: the launcher's folder, `TA_PROFILE_ROOT`,
    // where it looks for the crash report, else the usual one.)
    let log_dir = ta_config::running::profile_root().join("logs");
    // (The launcher's pictures' run is no game of the player's: what it logs, and how it crashed, is not the game's.)
    let unseen = std::env::args_os().any(|a| a.to_string_lossy().starts_with("--launcher-pictures"));
    let (log_name, crash_name) = if unseen { ("pictures.log", "crash-pictures.txt") } else { ("game.log", "crash.txt") };
    let mut logger = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu_core=warn,wgpu_hal=warn,naga=warn,symphonia=error"));
    // The launcher captures our output into logs\game.log itself; started any other way,
    // we write it.
    if std::env::var_os("TA_LOG_REDIRECTED").is_none() {
        let file = std::fs::create_dir_all(&log_dir).and_then(|_| std::fs::File::create(log_dir.join(log_name)));
        if let Ok(file) = file {
            // (Started with nowhere for its error output: what the runtime itself says on its way
            // out, out of memory, goes to the log too, and the log is written once.)
            let echo = !error_output_to(&file);
            logger.target(env_logger::Target::Pipe(Box::new(Tee(file, echo))));
        }
    }
    logger.init();
    log::info!("TA Reborn {}", version_label());
    if let Some(note) = moved {
        log::info!("{note}");
    }
    // Crashes: the message and a backtrace go to the log and logs\crash.txt, and the
    // player gets a box saying where. (Frames with their addresses: see `image_base`.)
    let crash_path = log_dir.join(crash_name);
    std::panic::set_hook(Box::new(move |info| {
        // (A damaged music file, caught where it was read: it is skipped, nothing crashed.)
        if ta_audio::guarded_panic() {
            log::warn!("a music file could not be read: {info}");
            return;
        }
        // (The graphics card refused an interface's drawing its memory: the frame went without it.)
        if ta_render::gpu::short_of_memory_panic() {
            log::warn!("graphics memory: {info}");
            return;
        }
        let backtrace = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current();
        // (The memory then: a crash of memory run out shows as one.)
        let memory = memory_line();
        let report = format!(
            "TA Reborn {} crashed: {info}\nthread: {}\nloaded at: {:#x}\n{memory}\n{backtrace:#}",
            version_label(),
            thread.name().unwrap_or("unnamed"),
            image_base()
        );
        log::error!("{report}");
        let _ = std::fs::write(&crash_path, &report);
        message_box("TA Reborn crashed", &format!("{info}\n\nThe details were saved to {}.", crash_path.display()));
    }));
    // (And the crashes the panic hook never sees: a graphics driver failing as it compiles a shader.)
    #[cfg(windows)]
    report_native_crashes(log_dir.join(crash_name));
    if let Err(e) = run() {
        log::error!("{e:#}");
        message_box("TA Reborn", &format!("{e:#}"));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = Args::parse();
    UNATTENDED.store(args.unattended(), std::sync::atomic::Ordering::Relaxed);
    args.resolve_record_file()?;
    // (What the first frame of the loading screen is drawn with, read meanwhile.)
    ta_ui::steel::read_ahead();
    // `--demo stage`: the scene file (`TA_STAGE`), read before anything asks for it.
    stage::init(args.demo.as_deref())?;
    let profile_root = ta_config::running::profile_root();
    // (A launcher knows a game runs by this, though it did not start it: `ta_config::running`. Its pictures' run is no game.)
    if args.launcher_pictures.is_none() {
        ta_config::running::hold(&profile_root);
    }
    let profile_id = args.profile.clone().or_else(|| std::env::var("TA_PROFILE_ID").ok());
    let profile = ta_config::profiles::initialize(profile_root, profile_id.as_deref())?;
    let mut config = ta_config::Config::load();
    if config.sanitize() { log::warn!("invalid settings were restored to supported ranges"); }
    if let Some(profile) = &profile { config.gameplay.player_name = profile.name.clone(); }
    // (The graphics a crash is least likely in, for this run alone: the player's are kept.)
    if args.safe_graphics {
        config.change_for_this_run(|c| safe_graphics(&mut c.graphics));
        log::info!("safe graphics for this run: in a window, the Low level, no ray tracing, vsync");
    }
    if let Some(skin) = &args.skin_in_battle {
        config.change_for_this_run(|c| wear(c, skin));
    }
    // (A benchmark is TA Reborn's whatever the player likes better, its camera, art, light and interface: every score is for
    // the same picture.)
    if args.benchmark.is_some() {
        config.change_for_this_run(|c| c.put_experience(ta_config::Experience::Reborn));
    }
    // The launcher's pictures: in the looks asked for, whatever the player's is.
    let sitting = app::launcher_pictures::Sitting::of(&args, &config)?;
    if let Some(sitting) = &sitting {
        config.change_for_this_run(|c| sitting.settings(c));
    }
    // (Computer players made as mods: compiled once, kept for the next battles and runs.)
    ta_ai_host::compiled::keep_in(ta_config::config_dir().join("cache").join("computer-players"));
    // The interface's language (`TA_LANG` overrides it, e.g. for captures).
    let language = std::env::var("TA_LANG").unwrap_or_else(|_| config.gameplay.language.clone());
    if let Err(e) = ta_ui::i18n::set_language(&language, &ta_ui::i18n::language_dirs(&ta_config::config_dir())) {
        log::warn!("{e}");
    }
    let game_dir = args.game_dir.clone().or_else(|| config.game_dir.clone());
    let install = ta_vfs::install::discover(game_dir.as_deref()).map_err(|e| {
        anyhow::anyhow!(
            "{e}\n\nTA Reborn needs the original Total Annihilation data. Install \
             'Total Annihilation: Commander Pack' from GOG ({}) or Steam ({}), or pass --game-dir.",
            ta_vfs::install::GOG_STORE_URL,
            ta_vfs::install::STEAM_STORE_URL
        )
    })?;
    log::info!("using TA install at {} ({})", install.root.display(), install.source);
    let _ = INSTALL_ROOT.set(install.root.clone());
    let app_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    // The mods that come with TA Reborn, on once for these settings (as the launcher turns them
    // on; turned off since, they stay off). Not in a capture: it plays with the settings as they are.
    if !args.capture() {
        let bundled: Vec<String> = ta_vfs::mods::bundled_dir(app_dir.as_deref()).map_or_else(Vec::new, |dir| ta_vfs::mods::scan_folders(&[dir]).0.into_iter().map(|m| m.manifest.id).collect());
        if config.mods.adopt(&bundled) {
            log::info!("the mods that come with TA Reborn turned on: {bundled:?}");
            if let Err(e) = config.save() {
                log::warn!("settings not saved: {e}");
            }
        }
    }
    // (The benchmark plays without mods: every run the same game. The launcher's pictures show TA's own units.)
    let (enabled, available, problems) = if !args.no_mods && args.benchmark.is_none() && args.launcher_pictures.is_none() && !config.mods.enabled.is_empty() {
        let folders = ta_vfs::mods::default_folders(app_dir.as_deref(), &ta_config::config_dir(), config.mods.extra_dir.as_deref());
        let (available, problems) = ta_vfs::mods::scan_folders(&folders);
        for p in &problems {
            log::warn!("mods: {p}");
        }
        (config.mods.enabled.clone(), available, problems)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    // The install (less the archives the mods replace), TA Reborn's own maps over it and under
    // the mods, then the mods.
    let builtin = ta_vfs::builtin_dir();
    let mounted = ta_vfs::mods::mount_enabled(Some(&install.root), builtin.as_deref(), &enabled, &available);
    mounted.install?;
    match (&builtin, &mounted.builtin) {
        (Some(dir), Ok(())) => log::info!("built-in content from {}", dir.display()),
        (Some(dir), Err(e)) => log::warn!("built-in content {}: {e}", dir.display()),
        (None, _) => {}
    }
    let mut in_play = record_mods::InPlay::default();
    if !enabled.is_empty() {
        match mounted.mods {
            Ok(ids) => {
                log::info!("mods mounted: {ids:?}");
                if !mounted.replaced.is_empty() {
                    log::info!("the install's archives the mods replace: {:?}", mounted.replaced);
                }
                let on: Vec<ta_vfs::mods::ModInfo> = ids.iter().filter_map(|id| available.iter().find(|m| m.manifest.id == *id)).cloned().collect();
                let _ = MOD_NAMES.set(on.iter().map(|m| m.manifest.name.clone()).collect());
                // (What saved games and replays made in this session name: their digests worked
                // out meanwhile.)
                in_play = record_mods::InPlay::new(on);
            }
            Err(e) => {
                log::error!("mods not loaded: {e}");
                let _ = MOD_PROBLEM.set(describe_mod_problem(&e, &available, &problems));
            }
        }
    }
    // (The mods' and the original's own translations of the data, shown in the language picked.)
    let vfs = std::sync::Arc::new(mounted.vfs);
    in_play.translate(&vfs);
    if let Some(sitting) = sitting {
        return app::launcher_pictures::run(args, vfs, in_play, config, sitting);
    }
    app::run(args, vfs, in_play, config, profile)
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    #[test]
    fn automated_runs_suppress_error_dialogs_including_launcher_benchmarks() {
        for flags in [vec!["--benchmark", "report.json"], vec!["--screenshot", "frame.png"],
            vec!["--net-check-tick", "30"], vec!["--auto-start", "2"], vec!["--launcher-pictures", "pictures", "--shots", "classic/battle"]]
        {
            let args = Args::try_parse_from(std::iter::once("ta-reborn").chain(flags)).unwrap();
            assert!(args.unattended());
        }
        assert!(!Args::try_parse_from(["ta-reborn"]).unwrap().unattended());
    }

    /// A crash in a graphics driver is told as one (the players' AMD, NVIDIA and Intel drivers,
    /// the Vulkan loader, Direct3D and its shader compilers); anything else by its module.
    #[test]
    fn crashes_in_graphics_drivers_are_told_as_such() {
        for driver in ["amdvlk64.dll", "amdxc64.dll", "atiumd64.dll", "nvoglv64.dll", "nvwgf2umx.dll", "igvk64.dll", "igd12umd64.dll", "vulkan-1.dll", "d3d12core.dll", "dxgi.dll", "dxcompiler.dll", "d3dcompiler_47.dll"] {
            assert!(graphics_module(driver), "{driver}");
        }
        for other in ["ta-reborn.exe", "ntdll.dll", "kernelbase.dll", "ucrtbase.dll", "xaudio2_9.dll"] {
            assert!(!graphics_module(other), "{other}");
        }
    }

    #[test]
    fn invalid_positional_files_are_rejected_under_the_unattended_error_policy() {
        let mut args = Args::try_parse_from(["ta-reborn", "--screenshot", "frame.png", "invalid.txt"]).unwrap();
        assert!(args.unattended(), "error policy must be available before resolving the file");
        assert!(args.resolve_record_file().unwrap_err().to_string().contains("invalid.txt"));
    }

    /// Why the mods are not loaded, as the title screen tells it: a manifest that does not read
    /// is named as that, not as a mod not installed; a mod that does not read says why.
    #[test]
    fn a_mods_problem_is_told_as_it_is() {
        use ta_vfs::mods::ModError;
        let broken = [ModError::Manifest { path: PathBuf::from("mods/mymod/mod.toml"), message: "invalid type: floating point `1.0`, expected a string\n".into() }];
        let text = describe_mod_problem(&ModError::Missing("mymod".into()), &[], &broken);
        assert!(text.contains("does not read") && text.contains("floating point"), "{text}");
        assert!(text.contains(&PathBuf::from("mymod").join("mod.toml").display().to_string()) && !text.contains("mods"), "the mod's folder, not where it is: {text}");
        assert!(describe_mod_problem(&ModError::Missing("mymod".into()), &[], &[]).contains("not installed"));
        let text = describe_mod_problem(&ModError::Unreadable { id: "pack".into(), message: "bad header".into() }, &[], &[]);
        assert!(text.contains("could not be read") && text.contains("bad header"), "{text}");
    }

    /// The launcher's QUICK BATTLE: the side, the opponents, their difficulty and a seed, each with
    /// `--map` only; `--map` alone stays the same duel. OPEN THE CAMPAIGN names its campaign, or
    /// none (the first, as the Play page opens it).
    #[test]
    fn a_quick_battle_is_asked_for_with_the_map_and_the_campaign_page_by_name() {
        let args = Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast", "--side", "CORE", "--opponents", "2", "--difficulty", "hard", "--bonus", "50", "--seed", "1234"]).unwrap();
        assert!(args.quick_battle());
        assert_eq!((args.side.as_deref(), args.opponents, args.difficulty.as_deref(), args.bonus, args.seed), (Some("CORE"), Some(2), Some("hard"), Some(50), Some(1234)));
        let quick = crate::setup::QuickBattle::from_args(&args);
        assert_eq!((quick.difficulty, quick.bonus), (ta_ai::Difficulty::Hard, ta_sim::AiBonus::Plus50));
        assert!(!Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast"]).unwrap().quick_battle(), "--map alone is the duel of the captures");
        assert!(Args::try_parse_from(["ta-reborn", "--side", "CORE"]).is_err(), "only with a map");
        assert!(Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast", "--difficulty", "brutal"]).is_err());
        // (A bonus of its own: off, a quarter, a half or all as much again; none unless asked for.)
        let bonus = |text: &str| Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast", "--bonus", text]).map(|a| crate::setup::QuickBattle::from_args(&a).bonus);
        assert_eq!(["0", "25", "50%", "100"].map(|p| bonus(p).unwrap()), ta_sim::AiBonus::ALL);
        assert!(bonus("30").is_err() && bonus("-25").is_err() && bonus("lots").is_err());
        assert!(Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast", "--bonus", "25"]).unwrap().quick_battle());
        assert!(Args::try_parse_from(["ta-reborn", "--bonus", "25"]).is_err(), "only with a map");
        assert_eq!(crate::setup::QuickBattle::from_args(&Args::try_parse_from(["ta-reborn", "--map", "Coast To Coast", "--difficulty", "hard"]).unwrap()).bonus, ta_sim::AiBonus::Off);
        assert_eq!(Args::try_parse_from(["ta-reborn", "--skip-intro", "--open-campaign"]).unwrap().open_campaign.as_deref(), Some(""));
        assert_eq!(Args::try_parse_from(["ta-reborn", "--open-campaign", "core campaign", "--skip-intro"]).unwrap().open_campaign.as_deref(), Some("core campaign"));
        assert_eq!(Args::try_parse_from(["ta-reborn"]).unwrap().open_campaign, None);
    }

    /// The launcher's SAFE GRAPHICS: a window, the Low level, no ray tracing, vsync, over the
    /// player's settings for the run (none of it saved: `Config::change_for_this_run`).
    #[test]
    fn safe_graphics_are_a_window_at_low_without_ray_tracing() {
        let args = Args::try_parse_from(["ta-reborn", "--safe-graphics"]).unwrap();
        assert!(args.safe_graphics && !Args::try_parse_from(["ta-reborn"]).unwrap().safe_graphics);
        let mut g = ta_config::Graphics { window_mode: ta_config::WindowMode::Fullscreen, ray_tracing: true, vsync: false, ..Default::default() };
        ta_config::Preset::Ultra.apply(&mut g);
        g.preset = ta_config::Preset::Ultra;
        safe_graphics(&mut g);
        assert_eq!((g.window_mode, g.preset, g.ray_tracing, g.vsync), (ta_config::WindowMode::Windowed, ta_config::Preset::Low, false, true));
        assert_eq!(g.matching_preset(), ta_config::Preset::Low, "the Low level's options with it");
    }

    /// The launcher's SEE IT IN BATTLE: the skin on the player's units and never on both armies, in TA
    /// Reborn's own menus, with the side whose units wear it.
    #[test]
    fn a_skin_seen_in_battle_is_worn_for_the_run() {
        let args = Args::try_parse_from(["ta-reborn", "--skin-in-battle", "builtin:tiger", "--side", "CORE"]).unwrap();
        assert_eq!((args.skin_in_battle.as_deref(), args.side.as_deref()), (Some("builtin:tiger"), Some("CORE")));
        assert!(Args::try_parse_from(["ta-reborn", "--skin-in-battle", "builtin:tiger", "--map", "Mossvale"]).is_err());
        let worn = |own: &str, enemy: &str, skin: &str| {
            let mut c = ta_config::Config::default();
            c.gameplay.menu_theme = ta_config::MenuTheme::ForgedAlliance;
            (c.graphics.unit_skin, c.graphics.enemy_unit_skin) = (own.to_string(), enemy.to_string());
            wear(&mut c, skin);
            assert_eq!(c.gameplay.menu_theme, ta_config::MenuTheme::Reborn);
            (c.graphics.unit_skin.clone(), c.graphics.enemy_skin().to_string())
        };
        let both = |own: &str, enemy: &str| (own.to_string(), enemy.to_string());
        assert_eq!(worn("builtin:navy", "builtin:winter", "builtin:tiger"), both("builtin:tiger", "builtin:winter"));
        // (An enemy with none of its own wears what the player does: today's, not the one tried.)
        assert_eq!(worn("builtin:navy", "", "builtin:tiger"), both("builtin:tiger", "builtin:navy"));
        assert_eq!(worn("builtin:tiger", "", "builtin:tiger"), both("builtin:tiger", "reborn"));
        assert_eq!(worn("reborn", "builtin:tiger", "builtin:tiger"), both("builtin:tiger", "reborn"));
        assert_eq!(worn("reborn", "", "reborn"), both("reborn", "reborn"));
    }

    #[test]
    fn file_associations_accept_mixed_case_record_extensions() {
        for (path, replay) in [("Battle.TaReP", true), ("Battle.TaSaV", false)] {
            let mut args = Args::try_parse_from(["ta-reborn", path]).unwrap();
            args.resolve_record_file().unwrap();
            assert!(args.file.is_none());
            assert_eq!(if replay { args.replay } else { args.load }, Some(PathBuf::from(path)));
        }
    }
}
