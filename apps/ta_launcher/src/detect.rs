//! Locating the original game: a UI-oriented wrapper around [`ta_vfs::install`].

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use ta_vfs::install::{self, Content, InstallError, InstallSource, TaInstall};

/// Result of a detection pass.
pub struct Detection {
    pub result: Result<TaInstall, InstallError>,
    /// When the configured folder is invalid: a valid install found by auto-detection, offered
    /// to the user as a one-click fix.
    pub suggestion: Option<TaInstall>,
}

impl Detection {
    pub fn install(&self) -> Option<&TaInstall> {
        self.result.as_ref().ok()
    }
}

/// Detects the install. A configured folder is authoritative (an invalid one is reported, not
/// silently replaced); otherwise the registry, Steam and default folders are searched.
/// `pretend_missing` (a debug switch) makes auto-detection find nothing.
pub fn detect(configured: Option<&Path>, pretend_missing: bool) -> Detection {
    match configured {
        Some(dir) => {
            let result = install::discover(Some(dir));
            let suggestion = match &result {
                Err(_) if !pretend_missing => install::discover(None).ok(),
                _ => None,
            };
            Detection { result, suggestion }
        }
        None if pretend_missing => {
            Detection { result: Err(InstallError::NotFound { searched: searched_locations() }), suggestion: None }
        }
        None => Detection { result: install::discover(None), suggestion: None },
    }
}

/// What RESCAN says it found, and in what colour: the game; a valid install found by itself
/// while the folder in the settings still is not one (the page offers it: USE DETECTED INSTALL);
/// or nothing.
pub fn rescan_notice(detection: &Detection) -> (String, egui::Color32) {
    use crate::theme::{AMBER, GREEN, RED};
    match (&detection.result, &detection.suggestion) {
        (Ok(install), _) => (ta_ui::i18n::tf("Found Total Annihilation in {path}", &[("path", &install.root.display())]), GREEN),
        (Err(_), Some(found)) => (
            ta_ui::i18n::tf("The folder in your settings still has no Total Annihilation, but there is a copy in {path}: USE DETECTED INSTALL switches to it.", &[("path", &found.root.display())]),
            AMBER,
        ),
        (Err(_), None) => (ta_ui::i18n::t("Still no Total Annihilation install found").to_string(), RED),
    }
}

/// The candidate folders auto-detection looks at, without duplicates.
fn searched_locations() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for (path, _) in install::candidates(None) {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Outcome of validating a folder chosen in the folder picker.
#[derive(Debug)]
pub enum Picked {
    /// `root` is a valid install; `nested` if it is a sub-folder of what the user picked.
    Valid { root: PathBuf, nested: bool },
    Invalid { path: PathBuf, missing: Vec<String> },
}

/// Validates a picked folder. Users often select the parent (e.g. `C:\GOG Games`), so one
/// level of sub-folders is searched as well.
pub fn validate_picked(path: &Path) -> Picked {
    match install::validate(path) {
        Ok(_) => Picked::Valid { root: path.to_path_buf(), nested: false },
        Err(missing) => match find_in_children(path) {
            Some(root) => Picked::Valid { root, nested: true },
            None => Picked::Invalid { path: path.to_path_buf(), missing },
        },
    }
}

fn find_in_children(dir: &Path) -> Option<PathBuf> {
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .take(512)
        .collect();
    children.sort();
    children.into_iter().find(|child| install::validate(child).is_ok())
}

/// Looks for the game now and again while it is missing, on a thread of its own: installed meanwhile, or its
/// drive there again, it is found by itself. A copy still being made is none yet, only on its way.
pub struct Seeker {
    /// Asks for a look now; dropped with this, the thread ends.
    now: Sender<()>,
    told: Receiver<Sight>,
    sight: Sight,
}

/// What it sees of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sight {
    #[default]
    Nothing,
    /// Its files are there, and more of them are coming: an installer is at work.
    Coming,
    /// All of it.
    Found,
}

/// How often it looks: at first, after ten minutes, and after an hour (a drive asleep is woken by a look).
const LOOKS: [(Duration, Duration); 3] = [
    (Duration::from_secs(600), Duration::from_secs(4)),
    (Duration::from_secs(3600), Duration::from_secs(15)),
    (Duration::MAX, Duration::from_secs(60)),
];
/// A copy is whole once its files have stood still so long, or none of them was made or written that lately.
const STANDS: (Duration, Duration) = (Duration::from_secs(6), Duration::from_secs(15));

/// What stands in the game's folder: each file with its size and time, and the last time one was made or
/// written (none where the disk does not say when a file was made).
type Listing = (Vec<(OsString, u64, Option<SystemTime>)>, Option<SystemTime>);

/// What a look at `now` makes of the game's folder and the files in it (none: no game), after what the `last`
/// one saw and since when it has stood just so: each file that comes or grows begins that anew.
fn made_of(there: Option<(PathBuf, Listing)>, last: &mut Option<(PathBuf, Listing, Instant)>, stands: (Duration, Duration), now: Instant) -> Sight {
    *last = there.map(|(root, files)| match last.take() {
        Some((was, had, stood)) if was == root && had == files => (root, files, stood),
        _ => (root, files, now),
    });
    let Some((_, (_, lately), stood)) = last else { return Sight::Nothing };
    let old = lately.is_some_and(|time| SystemTime::now().duration_since(time).is_ok_and(|age| age >= stands.1));
    if old || now.duration_since(*stood) >= stands.0 { Sight::Found } else { Sight::Coming }
}

impl Seeker {
    /// Looks for the game in the folder the settings have (`configured`) and, unless one was found besides it
    /// already (`other`), wherever the launcher looks by itself; `wake` is drawn again as what it sees changes.
    pub fn start(configured: Option<PathBuf>, other: bool, wake: egui::Context) -> Option<Seeker> {
        Self::every(LOOKS, STANDS, wake, move || {
            let there = configured.as_deref().filter(|dir| install::validate(dir).is_ok()).map(Path::to_path_buf);
            there.or_else(|| if other { None } else { install::discover(None).ok().map(|found| found.root) })
        })
    }

    fn every(looks: [(Duration, Duration); 3], stands: (Duration, Duration), wake: egui::Context, look: impl Fn() -> Option<PathBuf> + Send + 'static) -> Option<Seeker> {
        let ((now, asked), (tell, told)) = (channel::<()>(), channel());
        let looks_for_it = move || {
            let since = Instant::now();
            let mut last = None;
            loop {
                let wait = if last.is_some() { stands.0 / 3 } else { looks.iter().find(|(until, _)| since.elapsed() < *until).map_or(looks[2].1, |(_, wait)| *wait) };
                if matches!(asked.recv_timeout(wait), Err(RecvTimeoutError::Disconnected)) {
                    return;
                }
                let before = last.is_some();
                let there = look().map(|root| (listing(&root), root)).map(|(files, root)| (root, files));
                let sight = made_of(there, &mut last, stands, Instant::now());
                if (before || sight != Sight::Nothing) && tell.send(sight).is_ok() {
                    wake.request_repaint();
                }
                if sight == Sight::Found {
                    return;
                }
            }
        };
        match std::thread::Builder::new().name("looks for the game".into()).spawn(looks_for_it) {
            Ok(_) => Some(Seeker { now, told, sight: Sight::Nothing }),
            Err(error) => {
                log::warn!("the game is not looked for by itself: {error}");
                None
            }
        }
    }

    /// Looks now, whenever it was going to: somebody is back at the window.
    pub fn look_now(&self) {
        let _ = self.now.send(());
    }

    /// What it sees of the game now.
    pub fn sees(&mut self) -> Sight {
        self.sight = self.told.try_iter().last().unwrap_or(self.sight);
        self.sight
    }
}

/// The files of the game in `root` as they are now.
fn listing(root: &Path) -> Listing {
    let mut files = Vec::new();
    let mut lately = Some(SystemTime::UNIX_EPOCH);
    for folder in [root.to_path_buf(), root.join("music"), root.join("data")] {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for path in entries.flatten().map(|entry| entry.path()) {
            // (Asked of the file itself: on Windows its folder has the size it had when it was last closed,
            // not that of one an installer is writing.)
            if let Ok(meta) = std::fs::metadata(&path)
                && meta.is_file()
            {
                let written = meta.modified().ok();
                lately = lately.zip(meta.created().ok().zip(written)).map(|(last, (made, written))| last.max(made).max(written));
                files.push((path.into_os_string(), meta.len(), written));
            }
        }
    }
    files.sort_unstable();
    (files, lately)
}

/// Where the folder picker starts: the usual GOG or Steam install parents, if present.
pub fn browse_start_dir() -> Option<PathBuf> {
    [r"C:\GOG Games", r"C:\Program Files (x86)\GOG Galaxy\Games", r"C:\Program Files (x86)\Steam\steamapps\common", r"C:\Program Files (x86)", r"C:\"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_dir())
}

/// Human-readable detection source.
pub fn source_label(source: InstallSource) -> &'static str {
    match source {
        InstallSource::Explicit => ta_ui::i18n::n("Game folder set in your settings"),
        InstallSource::Environment => ta_ui::i18n::n("TA_REBORN_GAME_DIR environment variable"),
        InstallSource::GogRegistry => ta_ui::i18n::n("GOG installation (registry)"),
        InstallSource::Steam => ta_ui::i18n::n("Steam library"),
        InstallSource::CommonLocation => ta_ui::i18n::n("Default install folder"),
    }
}

/// One line of the detected-content checklist.
pub struct ContentItem {
    /// (Marked for translation; `t` it where it is shown.)
    pub label: &'static str,
    /// The files that indicate this content.
    pub files: &'static str,
    pub present: bool,
}

pub fn content_items(content: &Content) -> [ContentItem; 7] {
    let item = |label, files, present| ContentItem { label, files, present };
    [
        item(ta_ui::i18n::n("Base game"), "totala1.hpi · totala2.hpi", content.base_game),
        item(ta_ui::i18n::n("Campaigns"), "totala4.hpi", content.campaigns),
        item(ta_ui::i18n::n("The Core Contingency"), "ccdata.ccx · ccmaps.ccx", content.core_contingency),
        item(ta_ui::i18n::n("Battle Tactics"), "btdata.ccx", content.battle_tactics),
        item(ta_ui::i18n::n("3.1 patch"), "rev31.gp3", content.patch_3_1),
        item(ta_ui::i18n::n("Music"), r"music\*.mp3 · *.ogg", content.music),
        item(ta_ui::i18n::n("Movies"), r"data\*.zrb", content.movies),
    ]
}

/// Short edition name for the detected content, e.g. "Commander Pack".
pub fn edition_name(content: &Content) -> &'static str {
    match (content.core_contingency, content.battle_tactics) {
        (true, true) => ta_ui::i18n::n("Commander Pack (both expansions)"),
        (true, false) => ta_ui::i18n::n("Base game + The Core Contingency"),
        (false, true) => ta_ui::i18n::n("Base game + Battle Tactics"),
        (false, false) => ta_ui::i18n::n("Base game"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_test_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_install(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        for f in install::REQUIRED_FILES {
            std::fs::write(dir.join(f), b"").unwrap();
        }
    }

    #[test]
    fn picked_parent_folder_finds_install_below() {
        let root = temp_dir("nested");
        fake_install(&root.join("Total Annihilation"));
        match validate_picked(&root) {
            Picked::Valid { root: found, nested } => {
                assert!(nested);
                assert!(found.ends_with("Total Annihilation"));
            }
            other => panic!("expected a nested install, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn picked_empty_folder_reports_missing_files() {
        let root = temp_dir("empty");
        match validate_picked(&root) {
            Picked::Invalid { missing, .. } => assert_eq!(missing, install::REQUIRED_FILES),
            other => panic!("expected invalid, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// RESCAN's notice says what the page shows: the folder in the settings still not one, but a
    /// valid install found by itself, is not "still no install found" (the page offers it).
    #[test]
    fn rescan_tells_of_an_install_found_besides_a_folder_that_is_not_one() {
        let found = TaInstall { root: PathBuf::from(r"C:\GOG Games\Total Annihilation"), source: InstallSource::GogRegistry, content: Content::default(), store: install::Store::Gog, build: None };
        let invalid = || Err(InstallError::Invalid { path: PathBuf::from(r"D:\Old\TA"), missing: vec!["totala1.hpi".into()] });
        let (text, color) = rescan_notice(&Detection { result: invalid(), suggestion: Some(found.clone()) });
        assert_eq!(color, crate::theme::AMBER);
        assert!(text.contains("USE DETECTED INSTALL") && text.contains(r"C:\GOG Games\Total Annihilation") && !text.contains("Still no"), "{text}");
        let (text, color) = rescan_notice(&Detection { result: invalid(), suggestion: None });
        assert_eq!((text.as_str(), color), ("Still no Total Annihilation install found", crate::theme::RED));
        let (text, color) = rescan_notice(&Detection { result: Ok(found), suggestion: None });
        assert_eq!(color, crate::theme::GREEN);
        assert!(text.starts_with("Found Total Annihilation in"), "{text}");
    }

    /// Frames of a page that has the seeker, until it sees `what`.
    fn until(seeker: &mut Seeker, what: Sight) {
        let since = Instant::now();
        while seeker.sees() != what {
            assert!(since.elapsed() < Duration::from_secs(20), "{:?} is all it sees", seeker.sight);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A copy is whole once its files have stood still for a while: another file, one grown longer, another
    /// folder or a game gone in between begin that anew. One that has long been there is whole at once.
    #[test]
    fn a_copy_still_being_made_is_only_coming() {
        let files = |sizes: &[u64], lately| -> Listing { (sizes.iter().enumerate().map(|(n, size)| (format!("totala{n}.hpi").into(), *size, None)).collect(), lately) };
        let (start, mut last) = (Instant::now(), None);
        let mut look = |seconds: u64, there: Option<(&str, &[u64])>| made_of(there.map(|(folder, sizes)| (folder.into(), files(sizes, None))), &mut last, STANDS, start + Duration::from_secs(seconds));
        for (seconds, there, sight) in [
            (0, None, Sight::Nothing),
            (4, Some(("TA", &[7][..])), Sight::Coming),
            (9, Some(("TA", &[7])), Sight::Coming),
            (11, Some(("TA", &[7, 0])), Sight::Coming),
            (16, Some(("TA", &[7, 90])), Sight::Coming),
            (21, Some(("TA", &[7, 90])), Sight::Coming),
            (22, Some(("Elsewhere", &[7, 90])), Sight::Coming),
            (27, Some(("Elsewhere", &[7, 90])), Sight::Coming),
            (28, None, Sight::Nothing),
            (29, Some(("Elsewhere", &[7, 90])), Sight::Coming),
            (34, Some(("Elsewhere", &[7, 90])), Sight::Coming),
            (35, Some(("Elsewhere", &[7, 90])), Sight::Found),
        ] {
            assert_eq!(look(seconds, there), sight, "after {seconds} s");
        }
        for (age, sight) in [(STANDS.1, Sight::Found), (STANDS.1 / 2, Sight::Coming)] {
            assert_eq!(made_of(Some(("TA".into(), files(&[7], Some(SystemTime::now() - age)))), &mut None, STANDS, start), sight, "written {age:?} ago");
        }
    }

    /// The game is found by itself as it is installed: on its way as soon as the files it is known by are
    /// there, and whole once they stand still. Gone again before that, it is looked for further.
    #[test]
    fn the_game_is_found_once_it_has_been_copied_whole() {
        let root = temp_dir("seeker");
        let game = root.join("Total Annihilation");
        let hour = Duration::from_secs(3600);
        let seeks = |stands| {
            let there = game.clone();
            Seeker::every([(Duration::MAX, Duration::from_millis(5)); 3], (stands, hour), egui::Context::default(), move || install::validate(&there).is_ok().then(|| there.clone())).unwrap()
        };
        let mut seeker = seeks(hour);
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(seeker.sees(), Sight::Nothing);
        fake_install(&game);
        until(&mut seeker, Sight::Coming);
        std::fs::remove_dir_all(&game).unwrap();
        seeker.look_now();
        until(&mut seeker, Sight::Nothing);
        fake_install(&game);
        until(&mut seeker, Sight::Coming);
        until(&mut seeks(Duration::from_millis(20)), Sight::Found);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A game that was there before (its drive is back) is found at the first look, and asked to look now the
    /// seeker does; let go of, its thread ends.
    #[test]
    fn a_game_that_stands_there_is_found_at_once_and_the_seeker_ends() {
        let root = temp_dir("seeker_there");
        fake_install(&root);
        let (seldom, here) = ([(Duration::MAX, Duration::from_secs(3600)); 3], root.clone());
        let mut seeker = Seeker::every(seldom, (Duration::from_secs(3600), Duration::ZERO), egui::Context::default(), move || Some(here.clone())).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(seeker.sees(), Sight::Nothing, "in an hour");
        seeker.look_now();
        until(&mut seeker, Sight::Found);

        let held = std::sync::Arc::new(());
        let holds = held.clone();
        let seeker = Seeker::every(seldom, STANDS, egui::Context::default(), move || {
            let _ = &holds;
            None
        });
        drop(seeker);
        let since = Instant::now();
        while std::sync::Arc::strong_count(&held) > 1 {
            assert!(since.elapsed() < Duration::from_secs(20), "it looks on");
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pretend_missing_finds_nothing_but_honors_configured_folder() {
        let detection = detect(None, true);
        assert!(matches!(detection.result, Err(InstallError::NotFound { .. })));

        let root = temp_dir("configured");
        fake_install(&root);
        let detection = detect(Some(&root), true);
        assert_eq!(detection.install().map(|i| i.source), Some(InstallSource::Explicit));
        let _ = std::fs::remove_dir_all(root);
    }
}
