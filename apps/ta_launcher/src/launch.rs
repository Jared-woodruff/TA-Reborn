//! Starting `ta-reborn.exe` (which sits next to the launcher) and tracking the process.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// File name of the game executable.
pub const GAME_EXE: &str = if cfg!(windows) { "ta-reborn.exe" } else { "ta-reborn" };

/// The file in the logs the launcher leaves as it starts the game and takes away once it has
/// seen the game end: still there at the next start, the game ended while no launcher watched (it
/// closed as the game started, or was closed), and a crash report written since is told then.
const STARTED: &str = "game-started";
/// The game's log of a crash, kept beside its report: a game started again (to try once more)
/// writes `game.log` anew.
const CRASH_LOG: &str = "crash-game.log";

/// Folder containing the launcher executable (and the game, mods and assets beside it).
pub fn app_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Where the game executable is expected.
pub fn game_exe() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(program) = stand_in::GAME.with_borrow(Clone::clone) {
        return Some(program);
    }
    app_dir().map(|dir| dir.join(GAME_EXE))
}

/// The game's crash report, when it crashed: where, what went wrong (its first line), and the
/// battle under way's replay when the game kept it (the report says where, at its end).
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub report: PathBuf,
    pub message: String,
    pub replay: Option<PathBuf>,
}

/// The graphics API the game draws with (wgpu's backend), as `WGPU_BACKEND` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsApi {
    Direct3d12,
    Vulkan,
}

impl GraphicsApi {
    /// `WGPU_BACKEND`'s word for it.
    fn backend(self) -> &'static str {
        match self {
            GraphicsApi::Direct3d12 => "dx12",
            GraphicsApi::Vulkan => "vulkan",
        }
    }

    /// The API a game's log says it drew with, by its line "GPU: <card> (Vulkan, driver …)".
    pub fn in_log(text: &str) -> Option<GraphicsApi> {
        let line = text.lines().find(|line| line.contains("] GPU: "))?;
        if line.contains("(Vulkan,") {
            Some(GraphicsApi::Vulkan)
        } else if line.contains("(Dx12,") {
            Some(GraphicsApi::Direct3d12)
        } else {
            None
        }
    }

    /// The API to try after the game went wrong drawing with `used`: the other of the two
    /// Windows has (not known: Direct3D 12, as the game takes Vulkan first where the card has
    /// both). None elsewhere: macOS draws with Metal alone, Linux with Vulkan alone.
    pub fn other(used: Option<GraphicsApi>) -> Option<GraphicsApi> {
        if !cfg!(windows) {
            return None;
        }
        Some(match used {
            Some(GraphicsApi::Direct3d12) => GraphicsApi::Vulkan,
            _ => GraphicsApi::Direct3d12,
        })
    }
}

/// Lifecycle of the game process.
#[derive(Debug, Default)]
pub enum GameState {
    #[default]
    Idle,
    Running {
        child: Child,
        since: Instant,
        /// When it started, by the clock (to tell a crash report written since).
        started: SystemTime,
        log: Option<PathBuf>,
        /// The graphics API it was told to draw with, for this start (`None`: its own choice).
        api: Option<GraphicsApi>,
    },
    Exited {
        code: Option<i32>,
        success: bool,
        ran_for: Duration,
        /// When it started, by the clock (an autosave written since is the game's own).
        started: SystemTime,
        log: Option<PathBuf>,
        crash: Option<Crash>,
        /// The game's own last error line, from its log (a game that would not start says why).
        error: Option<String>,
        /// The graphics API it drew with, as its log says, else as it was told to.
        api: Option<GraphicsApi>,
    },
    Failed(String),
}

impl GameState {
    pub fn is_running(&self) -> bool {
        matches!(self, GameState::Running { .. })
    }

    /// Ends the game at once (the player asked: it stopped responding); the next [`poll`]
    /// finds it gone.
    pub fn end(&mut self) {
        if let GameState::Running { child, .. } = self
            && let Err(e) = child.kill()
        {
            log::warn!("could not end the game: {e}");
        }
    }

    /// The last game crashed, stopped with an error or failed to start (the Play page says
    /// what happened).
    pub fn went_wrong(&self) -> bool {
        matches!(self, GameState::Failed(_) | GameState::Exited { success: false, .. })
    }

    /// How long the game has been running.
    pub fn running_for(&self) -> Option<Duration> {
        match self {
            GameState::Running { since, .. } => Some(since.elapsed()),
            _ => None,
        }
    }
}

/// Starts the game for the install at `game_dir`, with `extra` arguments (a saved game to
/// load...), drawing with `api` (`None`: as it chooses). Its console output goes to
/// `<log_dir>/game.log` (the launcher has no console to show it in).
pub fn launch(game_dir: &Path, log_dir: &Path, profile_root: &Path, profile_id: Option<&str>, extra: &[OsString], api: Option<GraphicsApi>) -> GameState {
    let Some(exe) = game_exe() else {
        return failed(ta_ui::i18n::t("Could not tell where the launcher is installed.").to_string());
    };
    if !exe.is_file() {
        return failed(missing_exe(&exe, cfg!(debug_assertions)));
    }

    let mut command = match game_command(&exe, game_dir, profile_root, profile_id, extra, api) {
        Ok(command) => command,
        Err(e) => return failed(ta_ui::i18n::tf("Could not start {exe}: {error}", &[("exe", &exe.display()), ("error", &e)])),
    };
    #[cfg(test)]
    if let Some(instead) = stand_in::that_runs_on() { command = instead; }
    let log = match open_log(log_dir) {
        Some((file, path)) => match file.try_clone() {
            Ok(copy) => {
                command.stdout(copy).stderr(file);
                Some(path)
            }
            Err(_) => {
                command.stdout(Stdio::null()).stderr(file);
                Some(path)
            }
        },
        None => {
            command.stdout(Stdio::null()).stderr(Stdio::null());
            None
        }
    };
    #[cfg(windows)]
    {
        // The game is a console-subsystem program; don't flash a console window.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let backend = api.map_or(String::new(), |api| format!(" (WGPU_BACKEND={})", api.backend()));
    log::info!("launching {} --game-dir {} {}{backend}", exe.display(), game_dir.display(), extra.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
    match command.spawn() {
        Ok(child) => {
            mark_start(log_dir);
            GameState::Running { child, since: Instant::now(), started: SystemTime::now(), log, api }
        }
        Err(e) => failed(ta_ui::i18n::tf("Could not start {exe}: {error}", &[("exe", &exe.display()), ("error", &e)])),
    }
}

/// Starts the game unseen, for the pictures `order` asks for (`scenes`): no battle of the player's, so nothing of it is
/// kept as one, and behind whatever the player is at. It writes a log of its own (`pictures.log`, beside `game.log`).
pub fn take_pictures(order: &crate::scenes::Order) -> std::io::Result<Box<dyn crate::scenes::Game>> {
    let shots: Vec<String> = order.shots.iter().map(ToString::to_string).collect();
    let extra = ["--launcher-pictures".into(), order.folder.clone().into_os_string(), "--shots".into(), shots.join(",").into()];
    let mut command = game_command(&order.exe, &order.game_dir, &order.profile_root, order.profile_id.as_deref(), &extra, None)?;
    command.env_remove("TA_LOG_REDIRECTED").stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    Ok(Box::new(command.spawn()?))
}

/// Notes in the logs that the game was started now ([`STARTED`]).
fn mark_start(log_dir: &Path) {
    if let Err(e) = File::create(log_dir.join(STARTED)) {
        log::warn!("could not note the game's start: {e}");
    }
}

/// The game's end has been seen (and told): its start is forgotten ([`STARTED`]).
pub fn forget_start(log_dir: &Path) {
    let _ = std::fs::remove_file(log_dir.join(STARTED));
}

/// The game the launcher last started ended while no launcher watched: when it was started, and
/// its crash report when it crashed (written since then). Its start is forgotten with this (asked
/// again, nothing). Not for a game still running.
pub fn unseen_end(log_dir: &Path) -> Option<(SystemTime, Option<Crash>)> {
    let started = std::fs::metadata(log_dir.join(STARTED)).ok()?.modified().ok()?;
    forget_start(log_dir);
    Some((started, crash_report(log_dir, started)))
}

/// A launch that went wrong, as the Play page says it: written in the log too (what a report
/// has to go on).
pub fn failed(message: String) -> GameState {
    log::warn!("the game was not started: {message}");
    GameState::Failed(message)
}

/// The game's program is not beside the launcher: reinstall it (a `developer`'s build of the
/// launcher is told how to build it, as no player's need be).
fn missing_exe(exe: &Path, developer: bool) -> String {
    if developer {
        ta_ui::i18n::tf(
            "{exe} was not found next to the launcher (expected {path}). Reinstall TA Reborn, or build it with `cargo build -p ta_game`.",
            &[("exe", &GAME_EXE), ("path", &exe.display())],
        )
    } else {
        ta_ui::i18n::tf("{exe} was not found next to the launcher (expected {path}). Reinstall TA Reborn to put it back.", &[("exe", &GAME_EXE), ("path", &exe.display())])
    }
}

/// Resolve launcher-relative paths before changing the child's working directory to the
/// installed executable folder, which may be different from where the launcher started.
fn game_command(exe: &Path, game_dir: &Path, profile_root: &Path, profile_id: Option<&str>, extra: &[OsString], api: Option<GraphicsApi>) -> std::io::Result<Command> {
    let mut command = Command::new(exe);
    command.arg("--game-dir").arg(std::path::absolute(game_dir)?).args(extra).stdin(Stdio::null());
    // We capture the game's output into game.log; tell it not to write its own.
    command.env("TA_LOG_REDIRECTED", "1");
    command.env("TA_PROFILE_ROOT", std::path::absolute(profile_root)?);
    if let Some(id) = profile_id { command.env("TA_PROFILE_ID", id); }
    else { command.env_remove("TA_PROFILE_ID"); }
    // (The graphics API asked for, for this start alone: wgpu reads it as the game opens the card.)
    if let Some(api) = api { command.env("WGPU_BACKEND", api.backend()); }
    if let Some(dir) = exe.parent() { command.current_dir(dir); }
    Ok(command)
}

fn open_log(dir: &Path) -> Option<(File, PathBuf)> {
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join("game.log");
    match File::create(&path) {
        Ok(file) => Some((file, path)),
        Err(e) => {
            log::warn!("cannot create {}: {e}", path.display());
            None
        }
    }
}

/// Updates `state` if the game has exited (when it failed: its crash report looked for in
/// `log_dir`, and its log read: [`gone_wrong`]). Returns `true` while it is still running.
pub fn poll(state: &mut GameState, log_dir: &Path) -> bool {
    let GameState::Running { child, since, started, log, api } = state else { return false };
    let next = match child.try_wait() {
        Ok(None) => return true,
        Ok(Some(status)) => {
            log::info!("game exited: {status}");
            let (code, ran_for, started, told) = (status.code(), since.elapsed(), *started, *api);
            if status.success() {
                GameState::Exited { code, success: true, ran_for, started, log: log.take(), crash: None, error: None, api: told }
            } else {
                gone_wrong(log_dir, code, ran_for, started, log.take(), crash_report(log_dir, started), told)
            }
        }
        Err(e) => {
            log::warn!("lost track of the game process: {e}");
            GameState::Failed(ta_ui::i18n::tf("Lost track of the game process: {error}", &[("error", &e)]))
        }
    };
    *state = next;
    false
}

/// A game that went wrong, as the Play page tells it: a crash's log kept beside its report (a
/// game started again writes `game.log` anew), and what the log says of it: the game's own last
/// error, and the graphics API it drew with (else the one it was `told` to).
pub fn gone_wrong(log_dir: &Path, code: Option<i32>, ran_for: Duration, started: SystemTime, log: Option<PathBuf>, crash: Option<Crash>, told: Option<GraphicsApi>) -> GameState {
    let log = match (&crash, log) {
        (Some(_), Some(log)) => Some(keep_log(log_dir, &log).unwrap_or(log)),
        (_, log) => log,
    };
    let api = log.as_deref().and_then(|log| GraphicsApi::in_log(&read_end(log, false, LOG_HEAD))).or(told);
    let error = log.as_deref().filter(|_| crash.is_none()).and_then(|log| error_line(&read_end(log, true, LOG_TAIL)));
    GameState::Exited { code, success: false, ran_for, started, log, crash, error, api }
}

/// How much of the game's log is read for the graphics API (named as the game opens the card,
/// near its start) and for its last error (near its end).
const LOG_HEAD: u64 = 96 << 10;
const LOG_TAIL: u64 = 16 << 10;

/// The first `bytes` of the file at `path` (or, `last`, its final ones), as text.
fn read_end(path: &Path, last: bool, bytes: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = File::open(path) else { return String::new() };
    let size = file.metadata().map_or(0, |m| m.len());
    if last && size > bytes && file.seek(SeekFrom::Start(size - bytes)).is_err() {
        return String::new();
    }
    let mut read = Vec::new();
    let _ = file.take(bytes).read_to_end(&mut read);
    String::from_utf8_lossy(&read).into_owned()
}

/// The game's own last error in its log (`[time ERROR target] what`, with the lines it ran on to),
/// on one line: what a game that would not start says of why.
fn error_line(log: &str) -> Option<String> {
    const MAX_CHARS: usize = 400;
    let lines: Vec<&str> = log.lines().collect();
    let at = lines.iter().rposition(|line| line.starts_with('[') && line.contains(" ERROR "))?;
    let first = lines[at].split_once("] ").map_or(lines[at], |(_, what)| what);
    let more = lines[at + 1..].iter().take_while(|line| !line.starts_with('['));
    let text = std::iter::once(first).chain(more.copied()).map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
    let mut chars = text.chars();
    let mut shown: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.next().is_some() { shown.push('…'); }
    (!shown.is_empty()).then_some(shown)
}

/// The crash's log kept beside its report ([`CRASH_LOG`]); where it is.
fn keep_log(log_dir: &Path, log: &Path) -> Option<PathBuf> {
    let kept = log_dir.join(CRASH_LOG);
    match std::fs::copy(log, &kept) {
        Ok(_) => Some(kept),
        Err(e) => {
            log::warn!("could not keep the crash's log: {e}");
            None
        }
    }
}

/// The game's log (`game.log` in the logs), if it was written since `since`: a game the launcher
/// follows but did not start (its own, started again with a battle's mods) writes it too.
pub fn log_written_since(log_dir: &Path, since: SystemTime) -> Option<PathBuf> {
    let log = log_dir.join("game.log");
    let metadata = std::fs::metadata(&log).ok().filter(std::fs::Metadata::is_file)?;
    let written = metadata.modified().ok()?;
    // (A second's grace, as for the crash report.)
    (!since.duration_since(written).is_ok_and(|age| age > Duration::from_secs(1))).then_some(log)
}

/// The game's crash report (`crash.txt` in the logs), if it was written since `since`: its
/// message, from "crashed: " on its first line to the line naming the thread, on one line; and
/// the battle's replay, which the game names at the report's end when it kept it.
pub fn crash_report(log_dir: &Path, since: SystemTime) -> Option<Crash> {
    use std::io::Read;
    // This preview is read on the launcher thread after the game exits. Keep an
    // oversized/damaged log out of the UI; Open report still exposes the full file.
    const MAX_PREVIEW_BYTES: u64 = 16 << 10;
    const MAX_MESSAGE_CHARS: usize = 2048;
    let report = log_dir.join("crash.txt");
    let metadata = std::fs::metadata(&report).ok()?;
    if !metadata.is_file() { return None; }
    let written = metadata.modified().ok()?;
    // (A second's grace: file times are coarse on some file systems.)
    if since.duration_since(written).is_ok_and(|age| age > Duration::from_secs(1)) {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(&report).ok()?.take(MAX_PREVIEW_BYTES).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let from = text.split_once("crashed: ").map_or(text.as_ref(), |(_, m)| m);
    let message = from.lines().take_while(|l| !l.starts_with("thread:") && !l.trim().is_empty()).map(str::trim).collect::<Vec<_>>().join(" ");
    let mut chars = message.chars();
    let mut message: String = chars.by_ref().take(MAX_MESSAGE_CHARS).collect();
    if chars.next().is_some() { message.push('…'); }
    // (The game's last word, after the backtrace: `ta_game`'s `keep_crashed_battle`.)
    let replay = read_end(&report, true, 4 << 10).lines().rev()
        .find_map(|line| line.trim().strip_prefix("the battle's replay was kept: ").map(|path| PathBuf::from(path.trim())));
    Some(Crash { report, message, replay })
}

/// A program in the game's place, for tests of all that a start does (none is built beside them).
#[cfg(test)]
pub(crate) mod stand_in {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    thread_local!(pub(super) static GAME: RefCell<Option<PathBuf>> = const { RefCell::new(None) });
    thread_local!(static RUNS_ON: Cell<bool> = const { Cell::new(false) });

    /// This thread's starts run one of the system's programs from here on, which takes whatever
    /// it is given and ends at once: `well`, or with an error.
    pub(crate) fn game_that_ends(well: bool) {
        let program = if cfg!(windows) {
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join(if well { "cmd.exe" } else { "where.exe" })
        } else {
            let name = if well { "true" } else { "false" };
            ["/bin", "/usr/bin"].iter().map(|dir| PathBuf::from(dir).join(name)).find(|program| program.is_file()).unwrap()
        };
        GAME.set(Some(program));
        RUNS_ON.set(false);
    }

    /// The same with a game that runs until it is ended ([`super::GameState::end`]): the one that ends at once is
    /// over, on a quick computer, by the frame after its start.
    pub(crate) fn game_that_runs_on() {
        game_that_ends(true);
        RUNS_ON.set(true);
    }

    /// What is started in the game's place, where it is to run on.
    pub(super) fn that_runs_on() -> Option<Command> {
        RUNS_ON.get().then(runs_on)
    }

    fn runs_on() -> Command {
        let (program, args): (&str, &[&str]) = if cfg!(windows) { ("ping", &["-n", "60", "127.0.0.1"]) } else { ("sleep", &["60"]) };
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null());
        command
    }

    /// One that runs until it is ended ([`super::GameState::end`]), as if it had just been started.
    pub(crate) fn game_running() -> super::GameState {
        let child = runs_on().stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        super::GameState::Running { child, since: std::time::Instant::now(), started: std::time::SystemTime::now(), log: None, api: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_exe_is_next_to_the_running_binary() {
        let exe = game_exe().unwrap();
        assert_eq!(exe.parent(), std::env::current_exe().unwrap().parent());
        assert_eq!(exe.file_name().unwrap(), GAME_EXE);
    }

    #[test]
    fn missing_game_executable_is_reported() {
        // Test binaries live in target/<profile>/deps, where no game executable is built.
        let state = launch(Path::new(r"C:\GOG Games\Total Annihilation"), &std::env::temp_dir(), &std::env::temp_dir(), None, &[], None);
        match state {
            GameState::Failed(message) => assert!(message.contains(GAME_EXE), "{message}"),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    /// A player's launcher without its game is told to reinstall, never to build it (a
    /// developer's build is told that too).
    #[test]
    fn a_missing_game_is_told_to_players_as_players_mend_it() {
        let exe = Path::new(r"C:\Program Files\TA Reborn").join(GAME_EXE);
        let player = missing_exe(&exe, false);
        assert!(player.contains(GAME_EXE) && player.contains("Reinstall TA Reborn") && !player.contains("cargo"), "{player}");
        assert!(missing_exe(&exe, true).contains("cargo build -p ta_game"));
        assert!(matches!(failed(player.clone()), GameState::Failed(message) if message == player));
    }

    /// The game's log is offered for a game followed but not started here when it was written
    /// since that game was seen; an older one is another game's.
    #[test]
    fn a_followed_games_log_is_the_one_written_since_it_was_seen() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_log_since_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let seen = SystemTime::now();
        assert_eq!(log_written_since(&dir, seen), None, "no log");
        std::fs::write(dir.join("game.log"), "INFO TA Reborn\n").unwrap();
        assert_eq!(log_written_since(&dir, seen), Some(dir.join("game.log")));
        assert_eq!(log_written_since(&dir, seen + Duration::from_secs(60)), None, "written before the game was seen");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn child_paths_stay_anchored_when_its_working_directory_changes() {
        let exe = std::env::temp_dir().join("Reborn install").join(GAME_EXE);
        let extra = [OsString::from("--load"), OsString::from("save with spaces.tasav")];
        let command = game_command(&exe, Path::new("original game"), Path::new("player data"), Some("selected-profile"), &extra, None).unwrap();
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args[1], std::path::absolute("original game").unwrap());
        assert_eq!(&args[2..], &[extra[0].as_os_str(), extra[1].as_os_str()]);
        assert_eq!(command.get_current_dir(), exe.parent());
        assert_eq!(command.get_envs().find(|(key, _)| *key == "TA_PROFILE_ROOT").unwrap().1.unwrap(), std::path::absolute("player data").unwrap());
        assert_eq!(command.get_envs().find(|(key, _)| *key == "TA_PROFILE_ID").unwrap().1.unwrap(), "selected-profile");
        let command = game_command(&exe, Path::new("original game"), Path::new("player data"), None, &[], None).unwrap();
        assert_eq!(command.get_envs().find(|(key, _)| *key == "TA_PROFILE_ID").unwrap().1, None, "no inherited profile leaks into a launch without one");
        assert!(command.get_envs().all(|(key, _)| key != "WGPU_BACKEND"), "the game chooses its graphics API itself");
        // (Started again on the other graphics API: told it for that start.)
        for (api, word) in [(GraphicsApi::Direct3d12, "dx12"), (GraphicsApi::Vulkan, "vulkan")] {
            let command = game_command(&exe, Path::new("original game"), Path::new("player data"), None, &[], Some(api)).unwrap();
            assert_eq!(command.get_envs().find(|(key, _)| *key == "WGPU_BACKEND").and_then(|(_, value)| value), Some(std::ffi::OsStr::new(word)));
        }
    }

    #[test]
    fn idle_state_is_not_running() {
        let mut state = GameState::Idle;
        assert!(!poll(&mut state, &std::env::temp_dir()));
        assert!(matches!(state, GameState::Idle));
    }

    /// A crash report written since the game started is read; an older one is not this crash.
    #[test]
    fn a_crash_report_is_read_when_it_is_new() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_crash_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let started = SystemTime::now();
        std::fs::write(dir.join("crash.txt"), "TA Reborn 2.1.0 (abc) crashed: panicked at src/app.rs:10:5:\nindex out of bounds\nthread: main\n").unwrap();
        let crash = crash_report(&dir, started).expect("read");
        assert_eq!(crash.message, "panicked at src/app.rs:10:5: index out of bounds");
        assert_eq!(crash.report, dir.join("crash.txt"));
        assert!(crash_report(&dir, started + Duration::from_secs(60)).is_none(), "written before the game started");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn crash_preview_is_bounded_without_truncating_the_original_report() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_crash_bounded_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let report = dir.join("crash.txt");
        let text = format!("TA Reborn crashed: {}\nthread: main\n", "界".repeat(1 << 18));
        std::fs::write(&report, text.as_bytes()).unwrap();
        let preview = crash_report(&dir, SystemTime::now()).unwrap();
        assert_eq!(preview.message.chars().count(), 2049);
        assert!(preview.message.ends_with('…'));
        assert!(preview.message.chars().take(2048).all(|ch| ch == '界'), "truncate Unicode by characters");
        assert_eq!(std::fs::metadata(&report).unwrap().len(), text.len() as u64, "the full report is still available to open");
        std::fs::remove_file(&report).unwrap();
        std::fs::create_dir(&report).unwrap();
        assert!(crash_report(&dir, SystemTime::now()).is_none(), "non-files are not read as crash previews");
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_launch_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The battle's replay the game kept as it crashed is named at the report's end, after a
    /// backtrace far longer than the preview read of its start.
    #[test]
    fn the_crashed_battles_replay_is_read_from_the_reports_end() {
        let dir = temp_dir("crash_replay");
        let backtrace = "   0: std::backtrace\n             at library/std/src/backtrace.rs:331\n".repeat(600);
        let replay = dir.join("replays").join("1795989106-Metal_Heck.tarep");
        std::fs::write(dir.join("crash.txt"), format!("TA Reborn 1.0.9 crashed: panicked at src/app.rs:1:1:\nboom\nthread: main\n{backtrace}\nthe battle's replay was kept: {}\n", replay.display())).unwrap();
        let crash = crash_report(&dir, SystemTime::now() - Duration::from_secs(5)).unwrap();
        assert_eq!((crash.message.as_str(), crash.replay.as_deref()), ("panicked at src/app.rs:1:1: boom", Some(replay.as_path())));
        std::fs::write(dir.join("crash.txt"), format!("TA Reborn 1.0.9 crashed: the graphics driver (nvwgf2umx.dll) failed\nthread: main\n{backtrace}")).unwrap();
        assert_eq!(crash_report(&dir, SystemTime::now() - Duration::from_secs(5)).unwrap().replay, None, "no battle under way: none kept");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A game that would not start says why in its log: its last error, the lines it ran on to
    /// with it, on one line (the timestamps and the warnings before it left out).
    #[test]
    fn the_games_own_last_error_is_read_from_its_log() {
        let log = "[2026-11-30T10:00:00Z INFO  ta_reborn] TA Reborn 1.0.9\n\
            [2026-11-30T10:00:00Z ERROR ta_reborn::app] mods not loaded: a mod is missing\n\
            [2026-11-30T10:00:01Z WARN  ta_render::gpu] slow\n\
            [2026-11-30T10:00:02Z ERROR ta_reborn] Total Annihilation was not found\n\
            \n\
            TA Reborn needs the original Total Annihilation data.\n";
        assert_eq!(error_line(log).as_deref(), Some("Total Annihilation was not found TA Reborn needs the original Total Annihilation data."));
        assert_eq!(error_line("[2026-11-30T10:00:00Z INFO  ta_reborn] all well\n"), None);
        let long = format!("[t ERROR ta_reborn] {}", "x".repeat(1000));
        assert_eq!(error_line(&long).unwrap().chars().count(), 401, "kept to a line or two");
    }

    /// The graphics API the game drew with is read from its log; the one to try instead is the
    /// other of the two Windows has, Direct3D 12 when it is not known; elsewhere there is none.
    #[test]
    fn the_graphics_api_is_read_from_the_log_and_the_other_offered() {
        let log = "[t INFO  ta_reborn] TA Reborn 1.0.9\n[t INFO  ta_render::gpu] GPU: NVIDIA GeForce RTX 4080 (Vulkan, driver 621.40)\n";
        assert_eq!(GraphicsApi::in_log(log), Some(GraphicsApi::Vulkan));
        assert_eq!(GraphicsApi::in_log(&log.replace("Vulkan", "Dx12")), Some(GraphicsApi::Direct3d12));
        assert_eq!(GraphicsApi::in_log(&log.replace("Vulkan", "Metal")), None);
        assert_eq!(GraphicsApi::in_log("[t INFO  ta_reborn] TA Reborn 1.0.9\n"), None, "it crashed before it opened the card");
        if cfg!(windows) {
            assert_eq!(GraphicsApi::other(Some(GraphicsApi::Vulkan)), Some(GraphicsApi::Direct3d12));
            assert_eq!(GraphicsApi::other(Some(GraphicsApi::Direct3d12)), Some(GraphicsApi::Vulkan));
            assert_eq!(GraphicsApi::other(None), Some(GraphicsApi::Direct3d12));
        } else {
            assert_eq!(GraphicsApi::other(Some(GraphicsApi::Vulkan)), None, "one API alone: nothing else to try");
        }
    }

    /// A game the launcher started that ended while no launcher watched (it closed as the game
    /// started): its crash is told at the next start, once; one that ended well, nothing.
    #[test]
    fn a_crash_while_no_launcher_watched_is_told_once_at_the_next_start() {
        let dir = temp_dir("unseen");
        assert_eq!(unseen_end(&dir), None, "no game was started");
        mark_start(&dir);
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(dir.join("crash.txt"), "TA Reborn 1.0.9 crashed: panicked at src/app.rs:1:1:\nboom\nthread: main\n").unwrap();
        let (_, crash) = unseen_end(&dir).expect("the game's start was left noted");
        assert_eq!(crash.map(|c| c.message).as_deref(), Some("panicked at src/app.rs:1:1: boom"));
        assert_eq!(unseen_end(&dir), None, "told once");
        // (A crash from before the start is an older game's.)
        std::fs::File::options().write(true).open(dir.join("crash.txt")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        mark_start(&dir);
        assert!(matches!(unseen_end(&dir), Some((_, None))));
        // Seen to end by the launcher, it is forgotten there.
        mark_start(&dir);
        forget_start(&dir);
        assert_eq!(unseen_end(&dir), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A crash's log is kept beside its report (a game started again to try once more writes
    /// `game.log` anew), and what the log says is read: the graphics API, and for a game that
    /// stopped without crashing, its own last error.
    #[test]
    fn a_crashs_log_is_kept_beside_its_report() {
        let dir = temp_dir("kept_log");
        let log = dir.join("game.log");
        std::fs::write(&log, "[t INFO  ta_render::gpu] GPU: Radeon (Dx12, driver 1)\n[t ERROR ta_reborn] the card was lost\n").unwrap();
        let crash = Crash { report: dir.join("crash.txt"), message: "boom".into(), replay: None };
        let state = gone_wrong(&dir, Some(101), Duration::from_secs(30), SystemTime::now(), Some(log.clone()), Some(crash), None);
        let GameState::Exited { log: Some(kept), error, api, .. } = state else { panic!("{state:?}") };
        assert_eq!((kept.clone(), error, api), (dir.join(CRASH_LOG), None, Some(GraphicsApi::Direct3d12)));
        std::fs::write(&log, "started again").unwrap();
        assert!(std::fs::read_to_string(&kept).unwrap().contains("the card was lost"), "the crash's log stays as it was");
        // (No crash: its log is the game's own, and its last error is said.)
        std::fs::write(&log, "[t ERROR ta_reborn] no suitable GPU adapter found\n").unwrap();
        let state = gone_wrong(&dir, Some(1), Duration::from_secs(2), SystemTime::now(), Some(log.clone()), None, Some(GraphicsApi::Vulkan));
        let GameState::Exited { log: Some(shown), error, api, .. } = state else { panic!("{state:?}") };
        assert_eq!((shown, error.as_deref(), api), (log, Some("no suitable GPU adapter found"), Some(GraphicsApi::Vulkan)), "the API it was told to draw with");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
