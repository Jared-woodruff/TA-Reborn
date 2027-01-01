//! The mod browser's background work: the mods' pictures and optional ModDB feeds ([`Media`]),
//! and installing the mods players pick ([`Installer`]): a catalogue mod is downloaded from
//! its provider, checked against its pinned size and digest, unpacked, installed as a mod folder
//! (`ta_vfs::package`) and its archive deleted. Website-only entries import a player-chosen
//! archive without a release-verification claim. A package the player brings (an archive or a
//! folder dropped on the window) is unpacked and installed the same way. One at a time.
//!
//! An install changes nothing the game reads until its last step: its version lies whole beside the
//! mods, and takes the installed one's place in one short swap, while no game runs or is being
//! started ([`Gate`]). So a game can be started, and played, while mods download and unpack; an
//! update made ready meanwhile goes in once it has closed ([`Stage::Waiting`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use ta_vfs::package::FileLock;

use crate::catalogue::{self, Entry};
use crate::gate::{Gate, Refused, Swap};
use crate::moddb::{self, FeedItem};

/// Where an install is.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Waiting for the one before it.
    Queued,
    /// Connecting to the mod's download provider.
    Connecting,
    /// (`since`: when it would have begun to have come this far as fast as it comes now, however
    /// much of it was here before. The time left goes by it.)
    Downloading { got: u64, total: u64, since: Instant },
    /// Copying a classic TA archive from the player's disk.
    Copying { got: u64, total: u64 },
    /// Checking the file against its pinned checksum.
    Checking,
    Unpacking,
    /// Looking through a package of many files for what is the mod's.
    Sorting { looked: usize, total: usize },
    /// Ready beside the mods: it takes the installed version's place once the game has closed.
    Waiting,
    /// Cancelled by the player, and stopping.
    Cancelling,
    /// Installed (as the mod `id`: a package's own manifest may name it otherwise).
    Done { units: usize, maps: usize, id: String },
    /// Stopped by the player: as if never started.
    Cancelled,
    Failed(String),
    /// Stopped before anything was installed, for the player to be asked first
    /// ([`Installer::questions`]).
    Asked,
}

impl Stage {
    /// Still going (queued or under way, or waiting for the game to close).
    pub fn active(&self) -> bool {
        !matches!(self, Stage::Done { .. } | Stage::Cancelled | Stage::Failed(_) | Stage::Asked)
    }
}

/// How an install goes about it, where it is not as usual.
#[derive(Clone, Debug, Default)]
pub struct Terms {
    /// The folder it goes into where it is not the mods folder (an update of a mod kept in the
    /// extra folder, `ModList::update_folder`).
    pub into: Option<PathBuf>,
    /// Of a package holding several mods, the one asked for alone.
    pub alone: bool,
    /// Without the archives that do not read, the player told of them.
    pub as_it_is: bool,
    /// The package unpacked already: by the look at what it is, or before the player was asked.
    pub unpacked: Option<Arc<Unpacked>>,
}

/// What the player is asked before an install goes on: whether it takes the place of the mod
/// installed under its id; or, with `damaged`, whether it goes in without those archives.
#[derive(Clone, Debug)]
pub struct Question {
    pub source: Source,
    pub terms: Terms,
    /// The package's archives that do not read, as it names them.
    pub damaged: Vec<String>,
}

impl Question {
    /// The mod it is about.
    pub fn id(&self) -> &str {
        self.source.id()
    }

    /// Answered no: what was unpacked for it goes, on a thread of its own (files by the thousand
    /// take a while to delete).
    pub fn let_go(self) {
        if self.terms.unpacked.is_some() { let _ = std::thread::Builder::new().name("package let go".into()).spawn(move || drop(self)); }
    }
}

impl From<Source> for Question {
    fn from(source: Source) -> Question {
        Question { source, terms: Terms::default(), damaged: Vec::new() }
    }
}

/// What an install brought besides the mod asked for, and what of its package it left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brought {
    /// The mod took the place of a copy installed before.
    pub replaced: bool,
    /// The package's other mods, installed with it: their ids and names.
    pub with: Vec<(String, String)>,
    /// What is in the package and not installed, as it names it.
    pub extras: Vec<String>,
    /// The archives of it that do not read.
    pub damaged: Vec<String>,
}

/// What to install.
#[derive(Clone, Debug)]
pub enum Source {
    /// A curated catalogue mod: downloaded from its provider, or from the selected local file.
    Catalogue(&'static Entry, Option<PathBuf>),
    /// A release of a catalogue mod other than the one tested here (a newer one, from the mod's
    /// site): installed as that mod, its version its package's own (else not known), nothing
    /// checked against the tested release.
    Release(&'static Entry, PathBuf),
    /// A package the player brought (an archive or a folder), installed as the mod `id`.
    Package { path: PathBuf, id: String, name: String },
    /// A classic TA archive, kept as a single file in the mods folder.
    Classic { path: PathBuf, id: String, name: String },
    /// A mod its own installer put in the original game's folder, made for an engine of its own
    /// (`ta_vfs::mods::game_folder_mods`): installed as a mod with its archives linked from there
    /// (copied where a link cannot be made), the game's folder left as it is.
    GameFolder(ta_vfs::mods::GameFolderMod),
}

impl Source {
    /// The mod's id once installed.
    pub fn id(&self) -> &str {
        match self {
            Source::Catalogue(entry, _) | Source::Release(entry, _) => entry.id,
            Source::Package { id, .. } | Source::Classic { id, .. } => id,
            Source::GameFolder(found) => &found.id,
        }
    }

    /// The name it goes by until it is installed.
    pub fn name(&self) -> &str {
        match self {
            Source::Catalogue(entry, _) | Source::Release(entry, _) => entry.name,
            Source::Package { name, .. } | Source::Classic { name, .. } => name,
            Source::GameFolder(found) => &found.name,
        }
    }

    /// The player's own file or folder it comes from, where it does.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Source::Catalogue(_, path) => path.as_deref(),
            Source::Release(_, path) | Source::Package { path, .. } | Source::Classic { path, .. } => Some(path),
            Source::GameFolder(_) => None,
        }
    }

    /// A package as the mod it becomes. A folder laid out as a mod already (its `mod.toml`)
    /// keeps its id and name; anything else is named after the file or folder: the id its
    /// letters and digits in lower case, in any script, the first 64, `-mod` after one no mod may
    /// take (`ta_vfs::mods::package_id`, as `ta-tools mod-install` makes it), the name as it came.
    /// None when nothing of the name is left to make an id of. (An archive's own manifest is found
    /// once it is unpacked, and names it then.)
    pub fn package(path: &Path) -> Option<Source> {
        if path.is_dir()
            && let Some((own, _)) = own_manifest(path).ok().flatten()
        {
            return Some(Source::Package { path: path.to_path_buf(), id: own.id, name: own.name });
        }
        // The archive of a catalogue mod's tested release (its exact size: the installer checks
        // its digest) installs as that mod, with its name, version and page.
        if let Some(entry) = catalogue_release(path) {
            return Some(Source::Catalogue(entry, Some(path.to_path_buf())));
        }
        // One named as a catalogue mod's releases are (another release of it, a newer one most
        // likely): as that mod, asked about first.
        if let Some(entry) = catalogue_named(path) {
            return Some(Source::Release(entry, path.to_path_buf()));
        }
        let stem = if path.is_dir() { path.file_name() } else { path.file_stem() }?.to_string_lossy().to_string();
        if !path.is_dir() && path.extension().and_then(|e| e.to_str()).is_some_and(|e| ta_vfs::ARCHIVE_EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x))) {
            // Match ta_vfs::mods' implicit manifest, including spaces and underscores (and
            // in lower case as it is, any letter).
            return Some(Source::Classic { path: path.to_path_buf(), id: stem.to_lowercase(), name: stem });
        }
        let id = ta_vfs::mods::package_id(&stem)?;
        Some(Source::Package { path: path.to_path_buf(), id, name: stem.trim().to_string() })
    }
}

/// The catalogue mod whose tested release `path` is, by its exact size (a package, not a
/// folder): the installer checks its digest before anything is installed.
pub fn catalogue_release(path: &Path) -> Option<&'static Entry> {
    if path.is_dir() { return None; }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !ta_vfs::PACKAGE_EXTENSIONS.contains(&extension.as_str()) { return None; }
    let bytes = std::fs::metadata(path).ok()?.len();
    catalogue::MODS.iter().find(|entry| entry.file.is_some_and(|file| file.bytes == bytes))
}

/// The catalogue mod a package (not a folder) seems to be a release of, by its file's name: the
/// letters before its first figure those of the tested release's file (`TotalM1140.zip` beside
/// `TotalM1130.zip`), or its name starting with the mod's own name or id (`Total Mayhem 11.4.zip`).
pub fn catalogue_named(path: &Path) -> Option<&'static Entry> {
    if path.is_dir() { return None; }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !ta_vfs::PACKAGE_EXTENSIONS.contains(&extension.as_str()) { return None; }
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let leading = |name: &str| name.chars().take_while(|c| !c.is_ascii_digit()).filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let plain = |name: &str| name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let (mine, whole) = (leading(&stem), plain(&stem));
    catalogue::MODS.iter().filter(|entry| entry.can_import()).find(|entry| {
        let tested = entry.file.map(|file| leading(Path::new(file.name).file_stem().map_or(file.name, |s| s.to_str().unwrap_or(file.name))));
        tested.is_some_and(|tested| tested.len() >= 3 && tested == mine)
            || [entry.name, entry.id].iter().map(|name| plain(name)).any(|name| name.len() >= 4 && whole.starts_with(&name))
    })
}

/// The manifest of a mod laid out as one already (`mod.toml` in `dir`), when it reads and its
/// id can name a folder, with its text (the installed copy's is written over it). Invalid metadata
/// must not silently become an implicit manifest.
fn own_manifest(dir: &Path) -> Result<Option<(ta_vfs::mods::ModManifest, String)>, String> {
    use std::io::Read;
    use ta_ui::i18n::{t, tf};
    const LIMIT: u64 = 1 << 20;
    let path = ta_vfs::mods::manifest_path(dir);
    let invalid = |error: &dyn std::fmt::Display| tf("Invalid manifest {path}: {error}", &[("path", &path.display()), ("error", error)]);
    // This also runs on the UI thread for dropped folders, before package planning.
    let mut text = String::new();
    let file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(&error)),
    };
    file.take(LIMIT + 1).read_to_string(&mut text).map_err(|error| invalid(&error))?;
    if text.len() > LIMIT as usize {
        return Err(invalid(&t("mod manifest exceeds 1 MiB")));
    }
    let manifest: ta_vfs::mods::ModManifest = toml::from_str(&text).map_err(|error| invalid(&error))?;
    if !ta_vfs::mods::valid_id(&manifest.id) {
        return Err(invalid(&refused_id(&manifest.id)));
    }
    if manifest.rename.iter().any(|(from, to)| !ta_vfs::mods::valid_rename(from, to)) {
        return Err(invalid(&t("a renamed folder may stand only for one of TA's own")));
    }
    Ok(Some((manifest, text)))
}

/// Why a mod cannot be installed as `id`: one the original game's or TA Reborn's own content goes
/// by (`ta_vfs::mods::RESERVED_IDS`) said so, with what to do; any other, no name it can take.
fn refused_id(id: &str) -> String {
    if ta_vfs::mods::reserved_id(id) {
        ta_ui::i18n::tf("{id} is the name of the original game's or TA Reborn's own content: give the mod another name, then install it again.", &[("id", &id)])
    } else {
        ta_ui::i18n::t("invalid mod id").to_string()
    }
}

/// Why an install did not finish.
#[derive(Debug)]
enum Failure {
    Cancelled,
    Error(String),
    /// The player is asked first, nothing installed meanwhile.
    Ask(Vec<Question>),
}

impl From<String> for Failure {
    fn from(e: String) -> Failure {
        Failure::Error(e)
    }
}

/// An ask for an install, as the worker takes it.
struct Job {
    /// Its number: an install cancelled and asked for again is another ask.
    number: u64,
    source: Source,
    terms: Terms,
}

/// What the worker says of an ask.
struct News {
    number: u64,
    /// The mod asked for.
    id: String,
    what: What,
}

enum What {
    /// Where it is now.
    At(Stage),
    /// What the player is asked.
    Ask(Question),
    /// What there is to tell of it besides, before it is said to be done.
    Brought(Brought),
}

/// An install at work, on the worker or waiting for the game to close: whom it tells, and what
/// stops it.
struct Errand {
    number: u64,
    id: String,
    report: Sender<News>,
    cancelled: Arc<Mutex<BTreeSet<u64>>>,
    gate: Arc<Gate>,
    working: Arc<AtomicUsize>,
}

impl Errand {
    fn tell(&self, what: What) {
        let _ = self.report.send(News { number: self.number, id: self.id.clone(), what });
    }

    /// The player has cancelled it.
    fn cancelled(&self) -> bool {
        self.cancelled.lock().is_ok_and(|cancelled| cancelled.contains(&self.number))
    }

    /// Cancelled, or the launcher closes.
    fn stopped(&self) -> bool {
        self.gate.closing() || self.cancelled()
    }

    /// Its last news.
    fn finished(self, result: Result<Prepared, Failure>) {
        let stage = match result {
            Ok(done) => {
                if let Some(download) = done.download { download.used(); }
                for question in done.questions { self.tell(What::Ask(question)); }
                self.tell(What::Brought(done.brought));
                Stage::Done { units: done.units, maps: done.maps, id: done.id }
            }
            Err(Failure::Cancelled) => Stage::Cancelled,
            Err(Failure::Ask(questions)) => {
                for question in questions { self.tell(What::Ask(question)); }
                Stage::Asked
            }
            Err(Failure::Error(error)) => {
                log::warn!("installing {}: {error}", self.id);
                Stage::Failed(error)
            }
        };
        self.tell(What::At(stage));
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        if let Ok(mut cancelled) = self.cancelled.lock() { cancelled.remove(&self.number); }
        self.working.fetch_sub(1, Ordering::Release);
    }
}

pub struct Installer {
    requests: Sender<Job>,
    updates: Receiver<News>,
    /// The asks the player has cancelled, by number, until the worker has let go of them.
    cancelled: Arc<Mutex<BTreeSet<u64>>>,
    /// The download under way, to stop when the launcher closes.
    current: Arc<Mutex<Option<moddb::Stopper>>>,
    /// An installed mod is replaced only while no game runs or is being started.
    gate: Arc<Gate>,
    /// How many installs are at work (closing waits a moment for them to stop).
    working: Arc<AtomicUsize>,
    pub stages: BTreeMap<String, Stage>,
    /// The packages asked for (their names), by id: those the catalogue does not name.
    pub packages: BTreeMap<String, String>,
    /// Installs finished since the page last looked (it rescans the mods).
    pub finished: Vec<String>,
    /// Installs that failed since the launcher last looked (it says so where the mod's own card or
    /// row is not in sight).
    pub failed: Vec<String>,
    /// What the player has to be asked before an install goes on, since the launcher last looked.
    pub questions: Vec<Question>,
    /// What there is to tell of the installs finished besides their mod, by the id asked for.
    pub brought: BTreeMap<String, Brought>,
    /// The player's own file each mod's last install was asked from, where it was one.
    pub from: BTreeMap<String, PathBuf>,
    /// The newest ask for each mod: its number, by the id asked for.
    asks: BTreeMap<String, u64>,
    /// The mods installed now, in any of the mods folders (by id): a package naming one of them
    /// in its own manifest is not installed over it unasked.
    installed: Arc<Mutex<BTreeSet<String>>>,
    /// How much of a download broken off is kept, by the mod's id ([`KeptDownload`]).
    kept: BTreeMap<String, u64>,
    cache: PathBuf,
}

impl Installer {
    /// Installs into `mods_dir`; downloads and unpacks under `cache`.
    pub fn new(mods_dir: PathBuf, cache: PathBuf) -> Installer {
        let (requests, jobs) = channel::<Job>();
        let (report, updates) = channel();
        let cancelled: Arc<Mutex<BTreeSet<u64>>> = Arc::default();
        let current: Arc<Mutex<Option<moddb::Stopper>>> = Arc::default();
        // (The mods folder is in the launcher's own, where a game started without it holds a lock.)
        let gate = Arc::new(Gate::new(mods_dir.parent()));
        let working: Arc<AtomicUsize> = Arc::default();
        let installed: Arc<Mutex<BTreeSet<String>>> = Arc::default();
        let kept = catalogue::MODS.iter().filter_map(|entry| Some((entry.id.to_string(), kept_bytes(entry, &cache)?))).collect();
        let worker = std::thread::Builder::new()
            .name("mod installs".into())
            .spawn({
                let (cancelled, running, gate, working, known, cache) = (cancelled.clone(), current.clone(), gate.clone(), working.clone(), installed.clone(), cache.clone());
                move || for Job { number, source, terms } in jobs {
                    working.fetch_add(1, Ordering::AcqRel);
                    let errand = Errand { number, id: source.id().to_string(), report: report.clone(), cancelled: cancelled.clone(), gate: gate.clone(), working: working.clone() };
                    let (send, stopped) = (|stage| errand.tell(What::At(stage)), || errand.stopped());
                    let work = Work { mods_dir: terms.into.as_deref().unwrap_or(&mods_dir), cache: &cache, send: &send, cancelled: &stopped, running: &running, installed: &known };
                    let result = if stopped() { Err(Failure::Cancelled) } else { prepare(&source, &terms, &work) };
                    match result.and_then(|mut prepared| prepared.put_in_place(&gate, &stopped).map(|()| prepared)) {
                        Ok(prepared) if !prepared.ready.is_empty() => wait_for_the_game(errand, prepared),
                        result => errand.finished(result),
                    }
                }
            });
        if let Err(error) = worker { log::error!("could not start mod installs: {error}"); }
        Installer { requests, updates, cancelled, current, gate, working, stages: BTreeMap::new(), packages: BTreeMap::new(), finished: Vec::new(), failed: Vec::new(),
            questions: Vec::new(), brought: BTreeMap::new(), from: BTreeMap::new(), asks: BTreeMap::new(), installed, kept, cache }
    }

    /// The mods installed now, by id, in any of the mods folders (kept up to date by the
    /// launcher as it finds them).
    pub fn set_installed(&self, ids: impl IntoIterator<Item = String>) {
        if let Ok(mut installed) = self.installed.lock() { *installed = ids.into_iter().collect(); }
    }

    /// Whether the game runs now: an installed mod is not replaced under it. What was made ready
    /// meanwhile goes in once it has closed.
    pub fn set_game_running(&self, running: bool) {
        self.gate.set_game(running);
    }

    /// Before a game is started: from here on no installed mod is replaced, for as long as what
    /// comes back is kept ([`crate::gate::Start::went`] once the game runs). None: one is just
    /// being replaced, and takes longer than a moment.
    pub fn game_starts(&self) -> Option<crate::gate::Start> {
        self.gate.start()
    }

    /// The gate itself, for the tests to hold.
    #[cfg(test)]
    pub(crate) fn gate(&self) -> Arc<Gate> { self.gate.clone() }

    /// Whether a mod is just being replaced, and takes longer than a moment: no game starts, and
    /// no other mod changes, until it is.
    pub fn publishing(&self) -> bool {
        self.gate.swapping()
    }

    /// Stops the download and waits for any short installation publication to finish.
    /// Unpacking/copying never holds the gate, so closing does not wait for it.
    pub fn shutdown(&self) {
        let first = !self.gate.closing();
        self.gate.close();
        if let Ok(current) = self.current.lock()
            && let Some(stopper) = current.as_ref()
        {
            stopper.stop();
        }
        // (The install under way stops at its next check, an unpacker killed: a moment's wait
        // lets it take its working folder with it rather than leave it behind.)
        let until = Instant::now() + Duration::from_secs(3);
        while first && self.working.load(Ordering::Acquire) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Installs a catalogue mod (downloading it, or from a file the player has).
    pub fn install(&mut self, entry: &'static Entry, from: Option<PathBuf>) {
        self.start(Source::Catalogue(entry, from));
    }

    /// Installs a mod (unless it is already under way).
    pub fn start(&mut self, source: Source) {
        self.start_with(source, Terms::default());
    }

    /// [`Installer::start`], on these terms.
    pub fn start_with(&mut self, source: Source, terms: Terms) {
        let id = source.id().to_string();
        if self.stages.get(&id).is_some_and(Stage::active) {
            return;
        }
        self.brought.remove(&id);
        self.from.remove(&id);
        if let Some(file) = source.path().filter(|path| path.is_file()) { self.from.insert(id.clone(), file.to_path_buf()); }
        if let Source::Catalogue(entry, None) = &source
            && entry.can_import() && entry.file.is_none_or(|file| !file.can_download())
        {
            self.stages.insert(id, Stage::Failed(manual_install_message()));
            return;
        }
        if let Source::Package { name, .. } | Source::Classic { name, .. } | Source::GameFolder(ta_vfs::mods::GameFolderMod { name, .. }) = &source {
            self.packages.insert(id.clone(), name.clone());
        } else {
            self.packages.remove(&id);
        }
        let number = self.asks.values().max().map_or(0, |last| last + 1);
        self.asks.insert(id.clone(), number);
        let stage = if self.requests.send(Job { number, source, terms }).is_ok() { Stage::Queued }
            else { Stage::Failed(installer_stopped_message()) };
        self.stages.insert(id, stage);
    }

    /// Stops the install of `id`. One still waiting for its turn is off at once, as if never asked
    /// for (the worker passes over it, whatever is asked for meanwhile); one under way stops as soon
    /// as it can.
    pub fn cancel(&mut self, id: &str) {
        let Some(stage) = self.stages.get_mut(id).filter(|stage| stage.active()) else { return };
        if let Some(&number) = self.asks.get(id) && let Ok(mut cancelled) = self.cancelled.lock() { cancelled.insert(number); }
        *stage = if *stage == Stage::Queued { Stage::Cancelled } else { Stage::Cancelling };
        self.gate.wake();
    }

    /// Takes in the worker's news; true when something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            let News { number, id, what } = match self.updates.try_recv() {
                Ok(news) => news,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // A panicked or unstartable worker must not leave every queued
                    // import active forever, blocking profiles and application updates.
                    for stage in self.stages.values_mut().filter(|stage| stage.active()) {
                        *stage = Stage::Failed(installer_stopped_message());
                        changed = true;
                    }
                    break;
                }
            };
            let newest = self.asks.get(&id).is_none_or(|&newest| newest == number);
            let stopping = matches!(self.stages.get(&id), Some(Stage::Cancelling | Stage::Cancelled));
            let stage = match what {
                What::Ask(question) => {
                    if newest && !stopping { self.questions.push(question); }
                    continue;
                }
                What::Brought(brought) => {
                    self.brought.insert(id, brought);
                    continue;
                }
                What::At(stage) => stage,
            };
            let stage = match stage {
                // (Cancelled as it went in, and asked for again since: it is in, and the later ask
                // has nothing left to do.)
                Stage::Done { .. } if !newest => {
                    if let Some(later) = self.asks.insert(id.clone(), number) && let Ok(mut cancelled) = self.cancelled.lock() { cancelled.insert(later); }
                    stage
                }
                _ if !newest => continue,
                stage if stopping && stage.active() => continue,
                Stage::Failed(_) if stopping => Stage::Cancelled,
                stage => stage,
            };
            match stage {
                Stage::Done { .. } => self.finished.push(id.clone()),
                Stage::Failed(_) => self.failed.push(id.clone()),
                _ => {}
            }
            if !stage.active() && let Some(entry) = catalogue::get(&id) {
                match kept_bytes(entry, &self.cache) { Some(bytes) => { self.kept.insert(id.clone(), bytes); } None => { self.kept.remove(&id); } }
            }
            self.stages.insert(id, stage);
            changed = true;
        }
        changed
    }

    /// When the mod `id` was asked for, among the others: the newest ask's number.
    pub fn turn(&self, id: &str) -> u64 {
        self.asks.get(id).copied().unwrap_or(0)
    }

    /// Whether the last install of the mod `id` is from a file of the player's own: nothing of it is downloaded.
    pub fn own(&self, id: &str) -> bool {
        self.from.contains_key(id) || self.packages.contains_key(id)
    }

    /// Something is queued, under way, or waiting for the game to close.
    pub fn busy(&self) -> bool {
        self.stages.values().any(Stage::active)
    }

    /// Something is queued or under way that goes on by itself: not one ready and only waiting for
    /// the game to close.
    pub fn moving(&self) -> bool {
        self.stages.values().any(|stage| stage.active() && *stage != Stage::Waiting)
    }

    /// Whether the mod `id` is being installed or updated now, or waits to be.
    pub fn at_work_on(&self, id: &str) -> bool {
        let id = id.to_lowercase();
        self.stages.iter().any(|(key, stage)| stage.active() && key.to_lowercase() == id)
    }

    /// How much of the catalogue mod `id`'s download is kept from one that broke off or was
    /// cancelled: it goes on from there.
    pub fn kept(&self, id: &str) -> Option<u64> {
        self.kept.get(id).copied()
    }
}

impl Drop for Installer {
    fn drop(&mut self) { self.shutdown(); }
}

fn installer_stopped_message() -> String {
    ta_ui::i18n::t("The mod installer stopped unexpectedly. Restart the launcher and try again.").into()
}

/// The versions of `prepared` still to be put in place take that of mods the game may be reading:
/// they go in once it has closed, on a thread of their own, the installs after them going on
/// meanwhile.
fn wait_for_the_game(errand: Errand, mut prepared: Prepared) {
    log::info!("{} is ready: it goes in once the game has closed", errand.id);
    errand.tell(What::At(Stage::Waiting));
    let (number, id, report) = (errand.number, errand.id.clone(), errand.report.clone());
    let started = std::thread::Builder::new().name("mod waiting for the game".into()).spawn(move || {
        let result = prepared.put_in_place_after_the_game(&errand.gate, &|| errand.cancelled());
        errand.finished(result.map(|()| prepared));
    });
    if let Err(error) = started {
        let _ = report.send(News { number, id, what: What::At(Stage::Failed(error.to_string())) });
    }
}

/// An install done but for its last step: each of its versions lies whole beside the mods, one
/// swap away from its place.
#[derive(Default)]
struct Prepared {
    /// The mods still to be put in place: the one asked for, then its package's others.
    ready: Vec<Ready>,
    /// The mod installed, and the units and maps it brought (its package's other mods' with them).
    id: String,
    units: usize,
    maps: usize,
    brought: Brought,
    /// The package's mods that are installed already: asked about, each by itself.
    questions: Vec<Question>,
    /// The download it was made from, which goes once it is in.
    download: Option<KeptDownload>,
}

/// A mod made ready: what it is called and brings, and its version, one swap away from its place.
struct Ready {
    id: String,
    name: String,
    units: usize,
    maps: usize,
    version: Version,
}

enum Version {
    Folder(ta_vfs::package::Staged),
    Archive(ArchiveCopy),
}

impl Version {
    /// Whether it takes the place of an installed one.
    fn replaces(&self) -> bool {
        match self {
            Version::Folder(staged) => staged.replaces(),
            Version::Archive(copy) => copy.destination.exists(),
        }
    }

    /// `swap`: the gate's, let go of once it is in (None: another of its package's mods keeps it).
    fn put_in_place(self, swap: Option<Swap<'_>>) -> Result<(), Failure> {
        match self {
            // (An update keeps the version it replaces, to roll back to: `ta_vfs::package::roll_back`.)
            Version::Folder(staged) => staged.publish(swap).map(|_| ()).map_err(|error| Failure::Error(package_error(&error))),
            Version::Archive(copy) => {
                let done = copy.publish().map_err(|error| Failure::Error(error.to_string()));
                drop(swap);
                done
            }
        }
    }
}

impl Prepared {
    /// Puts it in place, where that may be now. Where it takes the place of a mod the running game
    /// may be reading it is left in `ready`, a package's other mods with it.
    fn put_in_place(&mut self, gate: &Gate, stopped: &dyn Fn() -> bool) -> Result<(), Failure> {
        if self.ready.is_empty() { return Ok(()); }
        match gate.swap(self.ready.iter().any(|ready| ready.version.replaces())) {
            // (Cancelled as it was laid out: nothing goes in.)
            Ok(_) if stopped() => Err(Failure::Cancelled),
            Ok(swap) => self.go_in(swap),
            Err(Refused::Closing) => Err(Failure::Cancelled),
            Err(Refused::Game) => Ok(()),
        }
    }

    /// Puts in place what waits for the game to close, once it has. (`cancelled` is asked with the
    /// gate held: it must not ask the gate.)
    fn put_in_place_after_the_game(&mut self, gate: &Gate, cancelled: &dyn Fn() -> bool) -> Result<(), Failure> {
        let swap = gate.swap_after_the_game(cancelled).ok_or(Failure::Cancelled)?;
        self.go_in(swap)
    }

    /// Puts them all in place within one swap: the mod asked for first, and without it nothing goes
    /// in. One of its package's others that does not go in holds none of the rest up: it is told
    /// among what was left out.
    fn go_in(&mut self, swap: Swap<'_>) -> Result<(), Failure> {
        let mut swap = Some(swap);
        let last = self.ready.len().saturating_sub(1);
        for (n, Ready { id, name, units, maps, version }) in std::mem::take(&mut self.ready).into_iter().enumerate() {
            match version.put_in_place(if n == last { swap.take() } else { None }) {
                Ok(()) => {
                    (self.units, self.maps) = (self.units + units, self.maps + maps);
                    if n > 0 { self.brought.with.push((id, name)); }
                }
                Err(Failure::Error(why)) if n > 0 => {
                    log::warn!("{}: {id} is left out: {why}", self.id);
                    self.brought.extras.push(name);
                }
                Err(failure) => return Err(failure),
            }
        }
        Ok(())
    }
}

/// What an install works with.
#[derive(Clone, Copy)]
struct Work<'a> {
    /// Where the mod goes.
    mods_dir: &'a Path,
    /// Where it downloads and unpacks.
    cache: &'a Path,
    /// Told where it is.
    send: &'a dyn Fn(Stage),
    /// Asked at every step whether to stop.
    cancelled: &'a dyn Fn() -> bool,
    /// The download under way.
    running: &'a Mutex<Option<moddb::Stopper>>,
    /// The mods installed now, by id.
    installed: &'a Mutex<BTreeSet<String>>,
}

/// An install from start to end while no game runs, as the tests ask for one; the units and maps
/// it brought, and the id it was installed as.
#[cfg(test)]
fn install(source: &Source, mods_dir: &Path, cache: &Path, send: &dyn Fn(Stage), cancelled: &dyn Fn() -> bool, running: &Mutex<Option<moddb::Stopper>>,
    installed: &Mutex<BTreeSet<String>>) -> Result<(usize, usize, String), Failure> {
    let mut prepared = prepare(source, &Terms::default(), &Work { mods_dir, cache, send, cancelled, running, installed })?;
    prepared.put_in_place(&Gate::default(), cancelled)?;
    if let Some(download) = prepared.download { download.used(); }
    Ok((prepared.units, prepared.maps, prepared.id))
}

/// Makes one install ready: what it takes fetched, checked, unpacked and laid out beside the mods.
/// Nothing installed changes.
fn prepare(source: &Source, terms: &Terms, work: &Work<'_>) -> Result<Prepared, Failure> {
    match source {
        Source::Classic { path, id, .. } => prepare_archive(path, id, work),
        Source::Catalogue(entry, from) => prepare_catalogue(entry, from.as_deref(), source, terms, work),
        Source::Release(entry, from) => prepare_catalogue(entry, Some(from), source, terms, work),
        Source::GameFolder(found) => prepare_from_game_folder(found, work),
        Source::Package { path, .. } => prepare_package(path, source, terms, work),
    }
}

fn prepare_archive(path: &Path, id: &str, work: &Work<'_>) -> Result<Prepared, Failure> {
    use ta_ui::i18n::tf;
    // (Refused before it is copied: installed, it could not be found as a mod.)
    if !ta_vfs::mods::valid_id(id) { return Err(refused_id(id).into()); }
    archive_destination(path, work.mods_dir).map_err(|error| error.to_string())?;
    ta_formats::hpi::HpiArchive::open(path).map_err(|error| tf("{file} cannot be read as a Total Annihilation archive: {error}", &[("file", &path.display()), ("error", &error)]))?;
    let copy = stage_archive(path, work.mods_dir, &|got, total| (work.send)(Stage::Copying { got, total }), work.cancelled).map_err(io_failure)?;
    // (None: it is the installed archive itself.)
    let ready: Vec<Ready> = copy.into_iter().map(|copy| Ready { id: id.to_string(), name: id.to_string(), units: 0, maps: 0, version: Version::Archive(copy) }).collect();
    let brought = Brought { replaced: ready.iter().any(|ready| ready.version.replaces()), ..Brought::default() };
    Ok(Prepared { ready, id: id.to_string(), brought, ..Prepared::default() })
}

/// A file system's failure as an install's (a cancel stays a cancel).
fn io_failure(error: std::io::Error) -> Failure {
    if error.kind() == std::io::ErrorKind::Interrupted { Failure::Cancelled } else { Failure::Error(error.to_string()) }
}

/// A package unpacked into a working folder of its own, which goes with the last who holds it: the
/// look at what a dropped file is hands it to the install, a question to the install it asks about.
#[derive(Debug)]
pub struct Unpacked(InstallWorkspace);

impl Unpacked {
    /// Unpacks `package` into a working folder under `cache`, named `<prefix>-…` ([`sweep_stale`]).
    pub fn new(package: &Path, cache: &Path, prefix: &str, cancelled: &dyn Fn() -> bool) -> Result<Unpacked, ta_vfs::package::PackageError> {
        let workspace = InstallWorkspace::named(cache, prefix).map_err(|error| ta_vfs::package::PackageError::Io { path: cache.display().to_string(), source: std::io::Error::other(error) })?;
        let unpacked = Unpacked(workspace);
        ta_vfs::package::Unpacker::find().ok_or(ta_vfs::package::PackageError::NoUnpacker)?.unpack_cancellable(package, &unpacked.content(), cancelled)?;
        Ok(unpacked)
    }

    /// The folder the package's content is in.
    pub fn content(&self) -> PathBuf {
        self.0.0.join("content")
    }
}

/// One mod of a package: what of it is installed, and its own manifest, where it has one, with its
/// text.
struct Content {
    plan: ta_vfs::package::Plan,
    own: Option<(ta_vfs::mods::ModManifest, String)>,
}

/// What of the package in `top` is a mod's ([`ta_vfs::package::plan`]).
fn planned(top: &Path, work: &Work<'_>) -> Result<ta_vfs::package::Plan, Failure> {
    // (Files by the thousand take a while to look through: how far it is.)
    const MANY: usize = 200;
    let told = std::cell::Cell::new(None::<Instant>);
    let plan = ta_vfs::package::plan_cancellable(top, work.cancelled, &|looked, total| {
        if total >= MANY && told.get().is_none_or(|at| at.elapsed() >= Duration::from_millis(100)) {
            told.set(Some(Instant::now()));
            (work.send)(Stage::Sorting { looked, total });
        }
    }).map_err(unpack_failure)?;
    if told.get().is_some() { (work.send)(Stage::Unpacking); }
    Ok(plan)
}

impl Content {
    /// The mod in the folder `top` (the first of a package's, where it holds several).
    fn of(top: &Path, work: &Work<'_>) -> Result<Content, Failure> {
        let plan = planned(top, work)?;
        let own = match own_manifest(&plan.root)? { Some(own) => Some(own), None => own_manifest(top)? };
        Ok(Content { plan, own })
    }

    /// Its id: its own manifest's, else the one it is asked for as.
    fn id<'a>(&'a self, asked: &'a str) -> &'a str {
        self.own.as_ref().map_or(asked, |(own, _)| own.id.as_str())
    }

    /// Lays it out beside the mods as `manifest` says it is, else as its own does, else as the mod
    /// asked for (`asked`: its id and name). `copy`: the player's own folder, copied there first.
    fn lay_out(mut self, manifest: Option<ta_vfs::mods::ModManifest>, asked: (&str, &str), copy: Option<&Path>, work: &Work<'_>) -> Result<(ta_vfs::package::Staged, ta_vfs::mods::ModManifest), Failure> {
        // (Its own manifest from the package's top, over its content's folder: the installed
        // copy's is written over that one, its comments and keys TA Reborn does not know kept.)
        let own = self.own.take().map(|(own, text)| {
            if self.plan.authored_text.is_none() { self.plan.authored_text = Some(text); }
            own
        });
        let manifest = manifest.or(own).unwrap_or_else(|| ta_vfs::mods::ModManifest {
            id: asked.0.to_string(),
            name: asked.1.to_string(),
            // (Unknown: a package says what it is in a mod.toml of its own.)
            version: String::new(),
            description: String::new(),
            authors: Vec::new(),
            depends: Vec::new(),
            load_after: Vec::new(),
            source: String::new(),
            rename: BTreeMap::new(),
            replaces: Vec::new(), ..Default::default()
        });
        // (Named after its file, or its own manifest: refused here, before anything changes.)
        if !ta_vfs::mods::valid_id(&manifest.id) { return Err(refused_id(&manifest.id).into()); }
        if let Some(to) = copy { self.plan = copy_planned(&self.plan, to, work.cancelled).map_err(io_failure)?; }
        // (Cancelled while it was being unpacked: nothing is installed.)
        if (work.cancelled)() { return Err(Failure::Cancelled); }
        let staged = ta_vfs::package::stage_keeping_previous(&self.plan, &manifest, work.mods_dir).map_err(unpack_failure)?;
        log::info!("{} {}: {} units, {} maps; left out: {}", manifest.name, manifest.version, self.plan.units, self.plan.maps, self.plan.skipped.join(", "));
        Ok((staged, manifest))
    }
}

/// A package the player brought: an archive, unpacked; or a folder, planned where it is and what
/// goes into the mod copied out of it (the player's folder stays as it was).
fn prepare_package(path: &Path, source: &Source, terms: &Terms, work: &Work<'_>) -> Result<Prepared, Failure> {
    use ta_ui::i18n::{t, tf};
    let (cache, mods_dir) = (work.cache, work.mods_dir);
    if (work.cancelled)() {
        return Err(Failure::Cancelled);
    }
    // (TA Reborn's own download, by its name: said at once. By any other name it is known once unpacked; and so is a
    // folder, whatever its name: unpacked, a mod may lie in its `mods` folder.)
    if path.is_file() && ta_vfs::package::reborn_download(&file_name(path)) { return Err(package_error(&ta_vfs::package::PackageError::Reborn).into()); }
    (work.send)(Stage::Unpacking);
    // (The id asked for is checked once the package is read: its own manifest may name it
    // otherwise, whatever its file is called.)
    let legacy_temp = ta_vfs::package::safe_component(source.id()).then(|| cache.join("unpack").join(source.id()));
    // A recovered old staging folder may contain unfinished files. Preserve it and
    // ask the player to move it before importing; never clear it as scratch space.
    if legacy_temp.as_ref().is_some_and(|legacy_temp| within(path, legacy_temp) || within(legacy_temp, path)) {
        return Err(t("the source overlaps the install staging folder; move it outside the cache first").to_string().into());
    }
    if path.is_dir() {
        // (Not a drive, nor a folder holding the launcher's own: it would be copied into itself.)
        if path.parent().is_none() || within(cache, path) || within(mods_dir, path) {
            return Err(tf("{path} holds much more than a mod: drop the mod's own folder", &[("path", &path.display())]).into());
        }
        // A mod in the mods folder is installed already: copied out and back, what the
        // install leaves out (its sources, anything of its author's) would be lost.
        if within(path, mods_dir) {
            return Err(tf("{path} is in your mods folder already, so it is installed: turn it on in the library", &[("path", &path.display())]).into());
        }
        return prepare_mods(Content::of(path, work)?, None, None, source, terms, work);
    }
    let unpacked = match &terms.unpacked {
        Some(unpacked) => unpacked.clone(),
        None => unpack(path, &cache.join("unpack"), work)?,
    };
    prepare_mods(Content::of(&unpacked.content(), work)?, None, Some(unpacked), source, terms, work)
}

/// Makes a package's mods ready: `first`, the one its planner goes by (as `manifest` says it is,
/// where it is the catalogue's), and with it the others the package holds, each in a folder with a
/// manifest of its own ([`ta_vfs::package::Plan::others`]). One of another id than was asked for
/// that is installed now is asked about, as a package named after it would be (where it is, and
/// that it goes, are the player's to agree to); so is a package with an archive that does not read.
/// `unpacked`, the package as it was unpacked: None for the player's own folder, copied out of.
fn prepare_mods(first: Content, manifest: Option<ta_vfs::mods::ModManifest>, unpacked: Option<Arc<Unpacked>>, source: &Source, terms: &Terms, work: &Work<'_>) -> Result<Prepared, Failure> {
    let asked = (source.id(), source.name());
    let named = manifest.is_some();
    let mut prepared = Prepared::default();
    // (A mod of the package's that cannot be installed holds none of the others up: it is told
    // among what was left out.)
    let left_out = |brought: &mut Brought, what: String, why: &dyn std::fmt::Display| {
        log::warn!("{}: {what} is left out: {why}", source.name());
        brought.extras.push(what);
    };
    let others = first.plan.others.clone();
    let mut mods = vec![first];
    for folder in &others {
        match Content::of(folder, work) {
            Ok(other) if other.own.is_some() => mods.push(other),
            Ok(_) => {}
            Err(Failure::Cancelled) => return Err(Failure::Cancelled),
            Err(error) => left_out(&mut prepared.brought, file_name(folder), &format!("{error:?}")),
        }
    }
    let several = mods.len() > 1;
    if terms.alone && !named { mods.retain(|content| content.own.as_ref().is_some_and(|(own, _)| own.id == asked.0)); }
    let mut seen = BTreeSet::new();
    let mut at = 0;
    mods.retain(|content| {
        let first = at == 0;
        at += 1;
        // (The catalogue's is the mod asked for, whatever its package calls it.)
        let id = if first && named { asked.0 } else { content.id(asked.0) };
        if !seen.insert(id.to_string()) {
            left_out(&mut prepared.brought, file_name(&content.plan.root), &"another of the package's mods has its id");
            return false;
        }
        if id == asked.0 || !work.installed.lock().is_ok_and(|installed| installed.contains(id)) { return true; }
        let name = content.own.as_ref().map_or(id, |(own, _)| own.name.as_str());
        if let Some(path) = source.path() {
            prepared.questions.push(Question {
                source: Source::Package { path: path.to_path_buf(), id: id.to_string(), name: name.to_string() },
                terms: Terms { into: None, alone: several || terms.alone, as_it_is: terms.as_it_is, unpacked: unpacked.clone() },
                damaged: Vec::new(),
            });
        }
        false
    });
    if mods.is_empty() {
        if prepared.questions.is_empty() { return Err(package_error(&ta_vfs::package::PackageError::NoContent).into()); }
        return Err(Failure::Ask(prepared.questions));
    }
    prepared.brought.damaged = mods.iter().flat_map(|content| content.plan.damaged.iter().cloned()).collect();
    if !prepared.brought.damaged.is_empty() && !terms.as_it_is {
        return Err(Failure::Ask(vec![Question { source: source.clone(), terms: Terms { unpacked, ..terms.clone() }, damaged: prepared.brought.damaged }]));
    }
    // (One of a package's mods by itself: what the package holds besides was told with the others.)
    if !terms.alone { prepared.brought.extras.splice(0..0, mods.iter().flat_map(|content| content.plan.extras.iter().cloned())); }
    // The player's own folder is copied into a private one before anything is moved.
    let workspace = if unpacked.is_none() { Some(InstallWorkspace::create(&work.cache.join("unpack"))?) } else { None };
    let mut manifest = manifest;
    for (n, content) in mods.into_iter().enumerate() {
        let (units, maps, folder) = (content.plan.units, content.plan.maps, file_name(&content.plan.root));
        let copy = workspace.as_ref().map(|workspace| workspace.0.join(if n == 0 { "content".to_string() } else { format!("content-{n}") }));
        match content.lay_out(manifest.take(), asked, copy.as_deref(), work) {
            Ok((staged, installed)) => {
                if n == 0 { (prepared.brought.replaced, prepared.id) = (staged.replaces(), installed.id.clone()); }
                prepared.ready.push(Ready { id: installed.id, name: installed.name, units, maps, version: Version::Folder(staged) });
            }
            Err(Failure::Error(why)) if n > 0 => left_out(&mut prepared.brought, folder, &why),
            Err(failure) => return Err(failure),
        }
    }
    Ok(prepared)
}

/// A file's or folder's own name.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A mod found in the original game's folder made ready as a mod of its own: its archives linked
/// into a work folder from the game's (copied where they cannot be: another drive), then laid out
/// as any install is. The catalogue's mods keep their name, team and page; which release the
/// game's folder holds is not known, so neither is its version.
fn prepare_from_game_folder(found: &ta_vfs::mods::GameFolderMod, work: &Work<'_>) -> Result<Prepared, Failure> {
    let entry = catalogue::get(&found.id);
    let manifest = ta_vfs::mods::ModManifest {
        id: found.id.clone(),
        name: entry.map_or_else(|| found.name.clone(), |entry| entry.name.to_string()),
        version: String::new(),
        description: entry.map_or_else(String::new, |entry| entry.pitch.to_string()),
        authors: entry.map(|entry| vec![entry.team.to_string()]).unwrap_or_default(),
        depends: Vec::new(),
        load_after: Vec::new(),
        source: entry.map_or_else(String::new, |entry| entry.page()),
        rename: found.rename.clone(),
        replaces: Vec::new(), ..Default::default()
    };
    if !ta_vfs::mods::valid_id(&manifest.id) {
        return Err(ta_ui::i18n::t("invalid mod id").to_string().into());
    }
    let plan = ta_vfs::package::game_folder_plan(found);
    if plan.archives.is_empty() || plan.archives.iter().any(|path| !path.is_file()) {
        return Err(ta_ui::i18n::tf("{name} is no longer in the game's folder", &[("name", &manifest.name)]).into());
    }
    let total: u64 = plan.archives.iter().map(|path| std::fs::metadata(path).map_or(0, |m| m.len())).sum();
    (work.send)(Stage::Copying { got: 0, total });
    let workspace = InstallWorkspace::create(&work.cache.join("unpack"))?;
    let temp = workspace.0.join("content");
    let linked = link_planned(&plan, &temp, &|got| (work.send)(Stage::Copying { got, total }), work.cancelled).map_err(io_failure)?;
    if (work.cancelled)() {
        return Err(Failure::Cancelled);
    }
    let staged = ta_vfs::package::stage_keeping_previous(&linked, &manifest, work.mods_dir).map_err(unpack_failure)?;
    log::info!("{} from the game's folder: {} units, {} maps; {}", manifest.name, plan.units, plan.maps,
        plan.archives.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect::<Vec<_>>().join(", "));
    let brought = Brought { replaced: staged.replaces(), ..Brought::default() };
    let ready = Ready { id: manifest.id.clone(), name: manifest.name, units: plan.units, maps: plan.maps, version: Version::Folder(staged) };
    Ok(Prepared { ready: vec![ready], id: manifest.id, brought, ..Prepared::default() })
}

/// The plan's archives in `to` (made): each a hard link to the original (the same file in two
/// folders, taking no more room), or a copy where the disk makes none (another drive); `progress`
/// told the bytes done.
fn link_planned(plan: &ta_vfs::package::Plan, to: &Path, progress: &dyn Fn(u64), cancelled: &dyn Fn() -> bool) -> std::io::Result<ta_vfs::package::Plan> {
    std::fs::create_dir_all(to)?;
    let mut done = 0u64;
    let mut archives = Vec::new();
    for from in &plan.archives {
        if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
        let target = to.join(from.file_name().unwrap_or_default());
        if std::fs::hard_link(from, &target).is_err() {
            copy_file(from, &target, cancelled)?;
        }
        done += std::fs::metadata(&target).map_or(0, |m| m.len());
        progress(done);
        archives.push(target);
    }
    Ok(ta_vfs::package::Plan { root: to.to_path_buf(), archives, ..plan.clone() })
}

/// An unpacker's failure as an install's (a cancel stays a cancel).
fn unpack_failure(e: ta_vfs::package::PackageError) -> Failure {
    match e {
        ta_vfs::package::PackageError::Cancelled => Failure::Cancelled,
        e => Failure::Error(package_error(&e)),
    }
}

/// A package's failure in the interface's language: those a player meets (no program to unpack
/// it, an archive only partly unpacked, none of TA's content in it, the unpacker's own failure,
/// a refusal of what an unsafe package holds, the check's own words after it). Others are as
/// they are: a file system's error, in the system's words.
pub fn package_error(e: &ta_vfs::package::PackageError) -> String {
    use ta_ui::i18n::{t, tf};
    use ta_vfs::package::PackageError as E;
    match e {
        E::NoUnpacker => t("No program to unpack archives was found: install 7-Zip from 7-zip.org.").to_string(),
        E::Incomplete { file } => tf("Only part of {file} could be unpacked: install 7-Zip (7-zip.org) and try again.", &[("file", file)]),
        E::NoContent => t("No Total Annihilation content was found in the package.").to_string(),
        E::Reborn => t("This is Total Annihilation Reborn itself, not a mod for it: there is nothing in it to install.").to_string(),
        E::Manifest { path, message } => tf("The manifest {file} does not read: {error}", &[("file", path), ("error", &message.trim())]),
        E::Unpack { tool, file, message } => tf("{tool} could not unpack {file}: {message}", &[("tool", tool), ("file", file), ("message", message)]),
        // (What is unsafe about it in the words of the check that found it.)
        E::Unsafe(why) => tf("The package cannot be installed safely: {why}", &[("why", why)]),
        other => other.to_string(),
    }
}

/// The lock the run working in a working folder holds on its `.held` file: another run's sweep
/// leaves a folder so held, whatever its age (a long download writes into a file of it, which
/// leaves the folder's own time as it was; on Linux and macOS a folder in use can be deleted).
const HELD: &str = ".held";

/// Removes working folders (`<prefix>-<pid>-<n>`) another run of the launcher left behind in
/// `dir`: none of this one's, none another run still works in (its `.held` locked), nor any
/// touched in the last `min_age` (a setup may still be reading its own).
pub fn sweep_stale(dir: &Path, prefix: &str, min_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let ours = std::process::id().to_string();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix(prefix).and_then(|r| r.strip_prefix('-')) else { continue };
        if rest.split('-').next() == Some(ours.as_str()) {
            continue;
        }
        if std::fs::File::open(entry.path().join(HELD)).is_ok_and(|held| held.try_lock().is_err()) {
            continue;
        }
        let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= min_age));
        if old && entry.file_type().is_ok_and(|t| t.is_dir()) {
            match std::fs::remove_dir_all(entry.path()) {
                Ok(()) => log::info!("removed a working folder left behind: {}", entry.path().display()),
                Err(e) => log::warn!("could not remove {}: {e}", entry.path().display()),
            }
        }
    }
}

/// Removes the part-copied classic archives (`.import-<pid>-<n>.part`) another run of the
/// launcher left in the mods folder, untouched for `min_age`.
pub fn sweep_stale_imports(mods_dir: &Path, min_age: Duration) {
    let Ok(entries) = std::fs::read_dir(mods_dir) else { return };
    let ours = std::process::id().to_string();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix(".import-").and_then(|r| r.strip_suffix(".part")) else { continue };
        if rest.split('-').next() == Some(ours.as_str()) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        if entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= min_age)) {
            match std::fs::remove_file(entry.path()) {
                Ok(()) => log::info!("removed a part-copied archive left behind: {}", entry.path().display()),
                Err(e) => log::warn!("could not remove {}: {e}", entry.path().display()),
            }
        }
    }
}

/// What an install's working folders are named after ([`sweep_stale`]).
const INSTALL: &str = "install";

/// A private workspace keeps concurrent launcher instances and cancelled installs apart. Its
/// `.held` locked while it lasts: no other run's sweep takes it (`sweep_stale`).
#[derive(Debug)]
struct InstallWorkspace(PathBuf, Option<FileLock>);

impl InstallWorkspace {
    fn create(parent: &Path) -> Result<Self, String> {
        Self::named(parent, INSTALL)
    }

    fn named(parent: &Path, prefix: &str) -> Result<Self, String> {
        use std::sync::atomic::AtomicU64;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        for _ in 0..100 {
            let path = parent.join(format!("{prefix}-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
            match std::fs::create_dir(&path) {
                Ok(()) => {
                    let held = std::fs::File::create(path.join(HELD)).ok().and_then(|file| FileLock::wait(file).ok());
                    return Ok(Self(path, held));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {},
                Err(e) => return Err(e.to_string()),
            }
        }
        Err(ta_ui::i18n::t("could not create a temporary install folder").into())
    }
}

impl Drop for InstallWorkspace {
    fn drop(&mut self) {
        // (Let go of first: its lock file goes with the folder.)
        self.1.take();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Curated downloads use a private workspace and the same verification for manual import.
/// Website-only entries accept a player-selected package through the same safe unpacker
/// and content planner, without claiming a pinned version or a verified release digest.
/// The installed version is replaced only after the checked package has unpacked and planned.
/// Another release than the tested one ([`Source::Release`]: a newer one the player brought)
/// installs as the mod all the same, unchecked, its version its package's own, else not known.
fn prepare_catalogue(entry: &'static Entry, from: Option<&Path>, source: &Source, terms: &Terms, work: &Work<'_>) -> Result<Prepared, Failure> {
    use ta_ui::i18n::{t, tf};
    let tested = !matches!(source, Source::Release(..));
    // (Another release than the tested one is checked against nothing.)
    let file = entry.file.filter(|_| tested);
    if !entry.can_import() { return Err(t("There is nothing to download for this mod.").to_string().into()); }
    if from.is_none() && file.is_none_or(|file| !file.can_download()) { return Err(manual_install_message().into()); }
    if file.is_some_and(|file| !ta_vfs::package::safe_component(file.name)) { return Err(t("archive has an invalid file name").to_string().into()); }
    if (work.cancelled)() { return Err(Failure::Cancelled); }
    let working = work.cache.join("catalogue");
    let mut kept = None;
    // (One unpacked before it was checked is of no use to a release that is checked here.)
    let unpacked = if let Some(unpacked) = terms.unpacked.as_ref().filter(|_| file.is_none()) {
        unpacked.clone()
    } else if let Some(source) = from {
        // Pinned releases check size before copying and hash the private copy before use.
        // Website-only imports still copy into a private workspace and use the safe planner.
        let meta = std::fs::metadata(source).map_err(|e| e.to_string())?;
        if !meta.is_file() { return Err(t("archive is not a file").to_string().into()); }
        if let Some(file) = file && meta.len() != file.bytes {
            return Err(tf("{file} does not match the verified release. Download it again from the mod's website.", &[("file", &file.name)]).into());
        }
        let workspace = InstallWorkspace::create(&working)?;
        let downloads = workspace.0.join("downloads");
        copy_archive(source, &downloads, &|got, total| (work.send)(Stage::Copying { got, total }), work.cancelled).map_err(io_failure)?;
        let path = downloads.join(source.file_name().ok_or_else(|| t("archive has no file name").to_string())?);
        if let Some(file) = file {
            (work.send)(Stage::Checking);
            verify_file(&path, &file, work.cancelled)?;
        }
        unpack(&path, &working, work)?
    } else {
        let file = file.expect("downloadable release checked above");
        let download = kept.insert(KeptDownload::of(entry.id, &file, work.cache)?);
        let path = fetch(entry, &file, download, work)?;
        unpack(&path, &working, work)?
    };
    let mut plan = planned(&unpacked.content(), work)?;
    // (Another release's version is its package's own, else not known: never the tested one's.)
    let version = match file {
        Some(file) => file.version.to_string(),
        None if !tested => plan.authored.as_ref().map_or_else(String::new, |own| own.version.trim().to_string()),
        None => "unverified".to_string(),
    };
    let catalogue = ta_vfs::mods::ModManifest {
        id: entry.id.into(), name: entry.name.into(), version,
        description: entry.pitch.into(), authors: vec![entry.team.into()],
        depends: Vec::new(), load_after: Vec::new(), source: entry.page(), rename: BTreeMap::new(), replaces: Vec::new(), ..Default::default()
    };
    // The catalogue names it: its id (the settings', records' and other mods' name for it), name,
    // the version it tested, its pitch, its team and its page. The rest is the package's own
    // manifest's: what it needs and loads after, what it must not be on with, the TA Reborn it
    // plays in, the archives it replaces, how it presents itself (its pictures, links, tags and
    // interface theme), and what this TA Reborn does not know of it (the installed manifest is
    // written over the package's: `Plan::authored_text`).
    let manifest = match &plan.authored {
        Some(own) => ta_vfs::mods::ModManifest {
            id: catalogue.id, name: catalogue.name, version: catalogue.version, description: catalogue.description,
            authors: catalogue.authors, source: catalogue.source, ..own.clone()
        },
        None => catalogue,
    };
    // (A release verified here is whole, and was tested without what it leaves out: nothing to ask
    // about it, nor to tell but in the log.)
    if file.is_some() {
        plan.others.clear();
        plan.extras.clear();
        plan.damaged.clear();
    }
    let mut prepared = prepare_mods(Content { plan, own: None }, Some(manifest), Some(unpacked), source, terms, work)?;
    prepared.download = kept;
    Ok(prepared)
}

/// A package unpacked for an install into a working folder of its own in `working`.
fn unpack(package: &Path, working: &Path, work: &Work<'_>) -> Result<Arc<Unpacked>, Failure> {
    if (work.cancelled)() { return Err(Failure::Cancelled); }
    (work.send)(Stage::Unpacking);
    Unpacked::new(package, working, INSTALL, work.cancelled).map(Arc::new).map_err(unpack_failure)
}

fn digest(path: &Path, sha256: bool, cancelled: &dyn Fn() -> bool) -> Result<String, Failure> {
    use sha2::Digest;
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut sha = sha2::Sha256::new();
    let mut md5 = md5::Md5::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        if cancelled() { return Err(Failure::Cancelled); }
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 { break; }
        if sha256 { sha.update(&buffer[..count]); } else { md5.update(&buffer[..count]); }
    }
    Ok(if sha256 { format!("{:x}", sha.finalize()) } else { format!("{:x}", md5.finalize()) })
}

fn verify_file(path: &Path, file: &catalogue::File, cancelled: &dyn Fn() -> bool) -> Result<(), Failure> {
    let expected = if file.sha256.is_empty() { file.md5 } else { file.sha256 };
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size != file.bytes || digest(path, !file.sha256.is_empty(), cancelled)? != expected {
        return Err(ta_ui::i18n::tf("{file} does not match the verified release. Download it again from the mod's website.", &[("file", &file.name)]).into());
    }
    Ok(())
}

fn manual_install_message() -> String {
    ta_ui::i18n::t("Open the mod's website, then choose INSTALL FROM FILE… to install your downloaded archive.").into()
}

/// Where a catalogue mod's download is kept until the mod is in. What came of one that broke off,
/// was cancelled or was under way as the launcher closed stays there, and the next goes on from it.
/// The folder is named after the tested file's digest: nothing of another release is ever taken for
/// part of this one.
struct KeptDownload {
    folder: PathBuf,
    /// Its lock ([`HELD`]): no other run of the launcher downloads into it or sweeps it away.
    held: Option<FileLock>,
    /// While another run has it: a working folder of this one's own in its place.
    own: Option<InstallWorkspace>,
}

impl KeptDownload {
    fn of(id: &str, file: &catalogue::File, cache: &Path) -> Result<KeptDownload, String> {
        let folder = kept_folder(id, file, cache);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let held = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(folder.join(HELD)).ok().and_then(FileLock::now);
        if held.is_some() { return Ok(KeptDownload { folder, held, own: None }); }
        let own = InstallWorkspace::create(&cache.join("catalogue"))?;
        Ok(KeptDownload { folder: own.0.clone(), held: None, own: Some(own) })
    }

    /// What has come of the file so far.
    fn part(&self, file: &catalogue::File) -> PathBuf {
        self.folder.join(format!("{}.part", file.name))
    }

    /// The file whole.
    fn whole(&self, file: &catalogue::File) -> PathBuf {
        self.folder.join(file.name)
    }

    /// The file where all of it is here from the last time (stopped as it was checked or unpacked,
    /// or no program found to unpack it with), checked again.
    fn checked(&self, file: &catalogue::File, work: &Work<'_>) -> Result<Option<PathBuf>, Failure> {
        let whole = self.whole(file);
        if size_of(&self.part(file)) == file.bytes { let _ = std::fs::rename(self.part(file), &whole); }
        if !whole.is_file() { return Ok(None); }
        (work.send)(Stage::Checking);
        match verify_file(&whole, file, work.cancelled) {
            Ok(()) => Ok(Some(whole)),
            Err(Failure::Cancelled) => Err(Failure::Cancelled),
            Err(_) => {
                let _ = std::fs::remove_file(&whole);
                Ok(None)
            }
        }
    }

    /// The mod is in: the file goes.
    fn used(mut self) {
        // (Let go of first: its lock file goes with the folder.)
        self.held.take();
        if self.own.is_none() && let Err(error) = std::fs::remove_dir_all(&self.folder) {
            log::warn!("could not remove {}: {error}", self.folder.display());
        }
    }
}

/// Where the downloads of `file`, of the catalogue mod `id`, are kept ([`KeptDownload`]).
fn kept_folder(id: &str, file: &catalogue::File, cache: &Path) -> PathBuf {
    let digest = if file.sha256.is_empty() { file.md5 } else { file.sha256 };
    cache.join("parts").join(format!("{id}-{}", digest.get(..16).unwrap_or(digest)))
}

/// How much of the catalogue mod's download is kept, where some of it is.
fn kept_bytes(entry: &Entry, cache: &Path) -> Option<u64> {
    let file = entry.file.filter(|file| file.can_download())?;
    let folder = kept_folder(entry.id, &file, cache);
    let bytes = size_of(&folder.join(file.name)).max(size_of(&folder.join(format!("{}.part", file.name))));
    (bytes > 0).then_some(bytes.min(file.bytes))
}

/// A file's bytes; none where it is not there.
fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

/// Takes away the downloads kept and not gone on with for `min_age` ([`KeptDownload`]): all but
/// those another run of the launcher is at.
pub fn sweep_kept_downloads(cache: &Path, min_age: Duration) {
    let Ok(folders) = std::fs::read_dir(cache.join("parts")) else { return };
    for folder in folders.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()) {
        if std::fs::File::open(folder.join(HELD)).is_ok_and(|held| held.try_lock().is_err()) { continue; }
        let touched = std::fs::read_dir(&folder).into_iter().flatten().flatten().filter_map(|entry| entry.metadata().ok()?.modified().ok()).max();
        if touched.is_none_or(|at| at.elapsed().is_ok_and(|age| age >= min_age)) {
            match std::fs::remove_dir_all(&folder) {
                Ok(()) => log::info!("removed a download not gone on with: {}", folder.display()),
                Err(e) => log::warn!("could not remove {}: {e}", folder.display()),
            }
        }
    }
}

/// How long a download whose connection broke waits before it goes on.
const GO_ON_AFTER: Duration = Duration::from_secs(3);

/// What a connection has to have brought for the download to go on by itself once it broke: one
/// that brings less is not getting anywhere, and the player is told.
const GETTING_ON: u64 = 64 << 10;

/// Downloads a catalogue mod's file into its kept place and checks it; returns the file. A
/// connection that breaks is taken up again by itself, for as long as something comes; whatever
/// else stops it (the player's cancel too), what has come is kept for the next time.
fn fetch(entry: &'static Entry, file: &catalogue::File, kept: &KeptDownload, work: &Work<'_>) -> Result<PathBuf, Failure> {
    use ta_ui::i18n::{t, tf};
    if let Some(whole) = kept.checked(file, work)? { return Ok(whole); }
    let round = || -> Result<PathBuf, Failure> {
        let (urls, referer, policy) = match file.download {
            catalogue::Download::ManualOnly => return Err(manual_install_message().into()),
            catalogue::Download::ModDb { page, start } => {
                (work.send)(Stage::Connecting);
                let slug = entry.moddb().ok_or_else(|| t("invalid download address").to_string())?;
                let start = moddb::start_url(start);
                let page = fetch_page(&start, &moddb::file_page(slug, page), &kept.folder.join("page.part"), work)?;
                let mirror = moddb::parse_mirror(&page).ok_or_else(|| t("ModDB's download page has changed. Get the file from the mod's page, then install it from the file.").to_string())?;
                (vec![mirror], start, crate::http::Policy::Web)
            }
            catalogue::Download::Direct(urls) => (urls.iter().map(|url| (*url).to_string()).collect(), entry.page(), crate::http::Policy::Update { local_files: false }),
        };
        let urls: Vec<_> = urls.iter().map(String::as_str).collect();
        fetch_from(file, &urls, &referer, policy, kept, work)
    };
    let result = going_on(&round, &|| size_of(&kept.part(file)), GO_ON_AFTER, work);
    match result {
        Err(Failure::Error(error)) if matches!(file.download, catalogue::Download::Direct(_)) =>
            Err(tf("The download could not be completed: {error}. Open the mod's website or download link in your browser, then choose INSTALL FROM FILE… to install it.", &[("error", &error)]).into()),
        other => other,
    }
}

/// `round` again and again, for as long as each brings the download further before it breaks off
/// (`come`: how much there is of it), `pause` between them.
fn going_on<T>(round: &dyn Fn() -> Result<T, Failure>, come: &dyn Fn() -> u64, pause: Duration, work: &Work<'_>) -> Result<T, Failure> {
    loop {
        let had = come();
        match round() {
            Err(Failure::Error(error)) if come() >= had + GETTING_ON => {
                log::info!("the download goes on from {} bytes: {error}", come());
                (work.send)(Stage::Connecting);
                let again = Instant::now() + pause;
                while Instant::now() < again {
                    if (work.cancelled)() { return Err(Failure::Cancelled); }
                    std::thread::sleep(Duration::from_millis(50).min(pause));
                }
            }
            other => return other,
        }
    }
}

/// Try each curated mirror in order, each going on from what the one before it brought, and
/// rejecting changed bytes before trying the next. The policy is explicit so direct releases
/// cannot redirect to plaintext HTTP.
fn fetch_from(file: &catalogue::File, urls: &[&str], referer: &str, policy: crate::http::Policy, kept: &KeptDownload, work: &Work<'_>) -> Result<PathBuf, Failure> {
    let (part, whole) = (kept.part(file), kept.whole(file));
    let mut last = ta_ui::i18n::t("There is nothing to download for this mod.").to_string();
    loop {
        let here = size_of(&part);
        let mut of_no_use = false;
        for url in urls {
            if (work.cancelled)() { return Err(Failure::Cancelled); }
            (work.send)(Stage::Connecting);
            let error = match fetch_part(file, url, referer, policy, &part, work) {
                Ok(()) => {
                    std::fs::rename(&part, &whole).map_err(|e| e.to_string())?;
                    return Ok(whole);
                }
                Err(Short::OfNoUse(error)) => {
                    of_no_use = true;
                    error
                }
                Err(Short::Failed(Failure::Error(error))) => error,
                Err(Short::Failed(failure)) => return Err(failure),
            };
            log::info!("{}: mirror {url}: {error}", file.name);
            last = error;
        }
        // (What was here goes only once every mirror has been asked to go on with it, none has, and
        // one of them would send all of the file: then they are asked for that.)
        if here == 0 || !of_no_use || size_of(&part) > here { return Err(Failure::Error(last)); }
        let _ = std::fs::remove_file(&part);
    }
}

/// Why a mirror has not brought the whole file.
enum Short {
    Failed(Failure),
    /// It cannot go on with what is here, or it all comes to something else than the release.
    OfNoUse(String),
}

impl<F: Into<Failure>> From<F> for Short {
    fn from(failure: F) -> Short { Short::Failed(failure.into()) }
}

/// The file's bytes from `url` into `part`, after those there, and all of them checked. What does
/// not come to the release is thrown away; where the mirror cannot go on with what was there, that
/// stays as it was, for another.
fn fetch_part(file: &catalogue::File, url: &str, referer: &str, policy: crate::http::Policy, part: &Path, work: &Work<'_>) -> Result<(), Short> {
    let had = size_of(part);
    let mut transfer = moddb::Transfer::go_on(url, referer, part, policy, file.bytes)?;
    let began = Instant::now();
    let result = follow(&mut transfer, work, &|got| {
        // (The time left goes by what comes now, not by what was here before.)
        let spent = began.elapsed();
        let since = if had == 0 { Some(began) }
            else if got > had && spent > Duration::from_secs(1) { Instant::now().checked_sub(spent.mul_f64(got as f64 / (got - had) as f64)) }
            else { None };
        (work.send)(Stage::Downloading { got, total: file.bytes, since: since.unwrap_or_else(Instant::now) });
    });
    let useless = transfer.useless();
    drop(transfer);
    match result {
        Err(Failure::Error(error)) if useless => {
            if had == 0 { let _ = std::fs::remove_file(part); }
            else if let Ok(part) = std::fs::OpenOptions::new().write(true).open(part) { let _ = part.set_len(had); }
            return Err(Short::OfNoUse(error));
        }
        // (All of it has come, however its connection ended: a server may break it off with the last byte.)
        Err(Failure::Error(_)) if size_of(part) == file.bytes => {}
        other => other?,
    }
    (work.send)(Stage::Checking);
    match verify_file(part, file, work.cancelled) {
        Err(Failure::Error(error)) => {
            let _ = std::fs::remove_file(part);
            Err(Short::OfNoUse(error))
        }
        checked => Ok(checked?),
    }
}

/// A page of the provider's, as text: fetched as the file is, for a cancel to stop it at once
/// (`into`: a file for it, taken away again).
fn fetch_page(url: &str, referer: &str, into: &Path, work: &Work<'_>) -> Result<String, Failure> {
    let result = follow(&mut moddb::Transfer::page(url, referer, into)?, work, &|_| {});
    let page = std::fs::read(into);
    let _ = std::fs::remove_file(into);
    result?;
    Ok(String::from_utf8_lossy(&page.map_err(|e| e.to_string())?).into_owned())
}

/// Follows a transfer to its end, `came` told how much is there meanwhile. A cancel stops it, what
/// came left where it is.
fn follow(transfer: &mut moddb::Transfer, work: &Work<'_>, came: &dyn Fn(u64)) -> Result<(), Failure> {
    if let Ok(mut running) = work.running.lock() { *running = Some(transfer.stopper()); }
    let mut told = None::<Instant>;
    let result = loop {
        if (work.cancelled)() {
            transfer.stopper().stop();
            break Err(Failure::Cancelled);
        }
        if let Some(result) = transfer.poll() { break result.map_err(Failure::Error); }
        if told.is_none_or(|at| at.elapsed() >= Duration::from_millis(150)) {
            told = Some(Instant::now());
            came(transfer.received());
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    if let Ok(mut running) = work.running.lock() { *running = None; }
    result
}

/// Copies what `plan` takes from a folder (its archives, folders, documents and pictures) into
/// `to`, and returns the plan for the copy.
fn copy_planned(plan: &ta_vfs::package::Plan, to: &Path, cancelled: &dyn Fn() -> bool) -> std::io::Result<ta_vfs::package::Plan> {
    std::fs::create_dir_all(to)?;
    let copy = |from: &PathBuf| -> std::io::Result<PathBuf> {
        let target = to.join(from.file_name().unwrap_or_default());
        if from.is_dir() {
            copy_dir(from, &target, cancelled)?;
        } else {
            copy_file(from, &target, cancelled)?;
        }
        Ok(target)
    };
    Ok(ta_vfs::package::Plan {
        root: to.to_path_buf(),
        archives: plan.archives.iter().map(copy).collect::<Result<_, _>>()?,
        folders: plan.folders.iter().map(copy).collect::<Result<_, _>>()?,
        docs: plan.docs.iter().map(copy).collect::<Result<_, _>>()?,
        // (Each to its place, folders and all: `media/hud/panel.png`.)
        media: plan.media.iter().map(|(from, place)| {
            let target = to.join(place);
            if let Some(folder) = target.parent() { std::fs::create_dir_all(folder)?; }
            copy_file(from, &target, cancelled)?;
            Ok((target, place.clone()))
        }).collect::<std::io::Result<_>>()?,
        ..plan.clone()
    })
}

/// Whether `place` is `folder` or in it, as the file system has them (links and the case of
/// letters aside; `place` need not be there yet).
fn within(place: &Path, folder: &Path) -> bool {
    let real = |p: &Path| p.ancestors().find_map(|a| Some(std::fs::canonicalize(a).ok()?.join(p.strip_prefix(a).ok()?)));
    matches!((real(place), real(folder)), (Some(p), Some(f)) if p.starts_with(&f))
}

/// Copies the folder `from` into `to` (created), files and folders alike.
fn copy_dir(from: &Path, to: &Path, cancelled: &dyn Fn() -> bool) -> std::io::Result<()> {
    if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target, cancelled)?;
        } else {
            copy_file(&entry.path(), &target, cancelled)?;
        }
    }
    Ok(())
}

/// Folder imports also need cancellation within a large file, not only after all
/// their assets have copied. The destination belongs to this request's workspace.
fn copy_file(from: &Path, to: &Path, cancelled: &dyn Fn() -> bool) -> std::io::Result<()> {
    use std::io::{Read, Write};
    if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
    let mut input = std::fs::File::open(from)?;
    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let mut buffer = vec![0; 256 << 10];
    loop {
        if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
        let count = input.read(&mut buffer)?;
        if count == 0 { return Ok(()); }
        output.write_all(&buffer[..count])?;
    }
}

/// Import a classic archive without truncating the source or a previously installed copy.
/// Only a completed copy replaces the old file; create_new also refuses a staged symlink.
#[cfg(test)]
fn import_archive(source: &Path, mods: &Path) -> std::io::Result<()> {
    copy_archive(source, mods, &|_, _| {}, &|| false)
}

/// Classic imports update the installed identity even if its filename/extension differs.
/// Packages used as private catalogue downloads keep their download filename.
fn archive_destination(source: &Path, mods: &Path) -> std::io::Result<PathBuf> {
    use std::io;
    use ta_ui::i18n::{t, tf};
    let name = source.file_name().ok_or_else(|| io::Error::other(t("archive has no file name")))?;
    if !name.to_str().is_some_and(ta_vfs::package::safe_component) {
        return Err(io::Error::other(t("archive has an invalid file name")));
    }
    if source.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ta_vfs::ARCHIVE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())) {
        let id = source.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let matching: Vec<_> = ta_vfs::mods::scan(mods).0.into_iter().filter(|info| info.manifest.id == id).collect();
        if matching.len() > 1 || matching.iter().any(|info| info.kind != ta_vfs::mods::ModKind::Archive) {
            return Err(io::Error::other(tf("Mod {id} has a conflicting installation; remove it in the mod library before importing this archive", &[("id", &id)])));
        }
        if let Some(info) = matching.into_iter().next() { return Ok(info.path); }
    }
    let destination = mods.join(name);
    if destination.is_dir() {
        return Err(io::Error::other(tf("Mod {id} has a conflicting installation; remove it in the mod library before importing this archive", &[("id", &name.to_string_lossy())])));
    }
    Ok(destination)
}

/// Copies an archive whole into `mods` and puts it in its place there at once (a private copy of a
/// package chosen; an import as the tests make one).
fn copy_archive(source: &Path, mods: &Path, progress: &dyn Fn(u64, u64), cancelled: &dyn Fn() -> bool) -> std::io::Result<()> {
    stage_archive(source, mods, progress, cancelled)?.map_or(Ok(()), ArchiveCopy::publish)
}

/// A classic archive copied whole into the mods folder under a working name, one rename away from
/// its place ([`stage_archive`]). Let go of, it leaves nothing.
struct ArchiveCopy {
    temporary: PathBuf,
    destination: PathBuf,
}

impl ArchiveCopy {
    fn publish(self) -> std::io::Result<()> {
        // (What reads the mods' files lets go of them for as long: Windows renames nothing over an open one.)
        let _replacing = ta_vfs::package::Replacing::begin();
        // (A copy installed before and marked read-only, as files from a CD often are, is replaced
        // all the same: Windows refuses to rename over a read-only file.)
        ta_vfs::package::clear_read_only(&self.destination);
        ta_vfs::package::rename_patiently(&self.temporary, &self.destination)
    }
}

impl Drop for ArchiveCopy {
    fn drop(&mut self) {
        // (Put in its place, nothing is there any more.)
        let _ = std::fs::remove_file(&self.temporary);
    }
}

/// Copy in bounded chunks so cancellation also works on slow disks. The temporary file
/// lives beside the destination: committing the completed copy is a single rename. None: it is
/// the installed archive itself.
fn stage_archive(source: &Path, mods: &Path, progress: &dyn Fn(u64, u64), cancelled: &dyn Fn() -> bool) -> std::io::Result<Option<ArchiveCopy>> {
    use std::io::{self, Read, Write};
    use std::sync::atomic::AtomicU64;
    use ta_ui::i18n::t;
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let check_cancelled = || if cancelled() { Err(io::Error::from(io::ErrorKind::Interrupted)) } else { Ok(()) };
    check_cancelled()?;
    let destination = archive_destination(source, mods)?;
    std::fs::create_dir_all(mods)?;
    let source_real = std::fs::canonicalize(source)?;
    if std::fs::canonicalize(&destination).is_ok_and(|path| path == source_real) {
        return Ok(None);
    }
    let mut input = std::fs::File::open(&source_real)?;
    let metadata = input.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::other(t("archive is not a file")));
    }
    let total = metadata.len();
    progress(0, total);
    let temporary = mods.join(format!(".import-{}-{}.part", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    let output = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    // (Whatever stops it from here takes the part copied with it, once the file is closed.)
    let copy = ArchiveCopy { temporary, destination };
    let mut output = output;
    let mut buffer = vec![0; 256 << 10];
    let mut got = 0u64;
    let mut shown = Instant::now();
    loop {
        check_cancelled()?;
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        got += count as u64;
        if shown.elapsed() >= Duration::from_millis(120) {
            progress(got, total);
            shown = Instant::now();
        }
    }
    // A source that changed while copying is not a complete import of the chosen file.
    if got != total {
        return Err(io::Error::other(t("the archive changed while it was being copied; try importing it again")));
    }
    check_cancelled()?;
    output.sync_all()?;
    progress(got, total);
    check_cancelled()?;
    Ok(Some(copy))
}

/// The mods' pictures and their newest files on ModDB, fetched in the background (from the
/// cache when fresh: pictures for a month, feeds for a day).
pub struct Media {
    updates: Option<Receiver<MediaUpdate>>,
    started: bool,
    wake: Arc<Mutex<Option<egui::Context>>>,
    pub pictures: BTreeMap<&'static str, egui::TextureHandle>,
    /// Each mod's files on ModDB, newest first.
    pub files: BTreeMap<&'static str, Vec<FeedItem>>,
    /// Whether ModDB answered when last asked ([`Media::probe`]): None until it is known (and
    /// always, offline: nothing is asked).
    pub reachable: Option<bool>,
    probe: Option<Receiver<bool>>,
    /// Where they are kept, when some could not be fetched; and that ModDB answers again, having
    /// not: they are fetched then.
    missing: Option<PathBuf>,
    back: bool,
    /// How many times ModDB was asked whether it answers, in the tests (which ask nothing of the
    /// network).
    #[cfg(test)]
    pub asked: usize,
}

enum MediaUpdate {
    Picture(&'static str, egui::ColorImage),
    Feed(&'static str, Vec<FeedItem>),
    /// All have been gone through: the cache's folder, where some could not be fetched.
    Finished(Option<PathBuf>),
}

const PICTURE_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
const FEED_AGE: Duration = Duration::from_secs(24 * 3600);

impl Media {
    pub fn new() -> Media {
        Media { updates: None, started: false, wake: Arc::default(), pictures: BTreeMap::new(), files: BTreeMap::new(), reachable: None, probe: None, missing: None, back: false,
            #[cfg(test)]
            asked: 0 }
    }

    /// Asks ModDB, where the catalogue's mods are downloaded from, whether it answers (its feed of
    /// the first mod there), on a thread of its own: the library says so before GET is pressed
    /// when it does not, and its TRY AGAIN asks again.
    pub fn probe(&mut self) {
        if self.probe.is_some() { return; }
        #[cfg(test)]
        { self.asked += 1; }
        if cfg!(test) { return; }
        let (tx, rx) = channel();
        self.probe = Some(rx);
        let wake = self.wake.clone();
        let asked = std::thread::Builder::new().name("moddb probe".into()).spawn(move || {
            let answered = catalogue::MODS.iter().find_map(Entry::moddb)
                .is_some_and(|slug| moddb::fetch_text(&moddb::feed_url(slug), None).map_err(|e| log::info!("ModDB does not answer: {e}")).is_ok());
            let _ = tx.send(answered);
            if let Ok(wake) = wake.lock() && let Some(ctx) = wake.as_ref() { ctx.request_repaint(); }
        });
        if asked.is_err() { self.probe = None; }
    }

    /// ModDB is being asked whether it answers.
    pub fn probing(&self) -> bool { self.probe.is_some() }

    /// It answered, or not.
    fn answered(&mut self, reachable: bool) {
        self.back |= reachable && self.reachable == Some(false);
        self.reachable = Some(reachable);
        self.probe = None;
    }

    /// The cache's folder, when what could not be fetched while ModDB did not answer is to be now.
    fn due(&mut self) -> Option<PathBuf> {
        if !self.back || self.updates.is_some() { return None; }
        self.back = false;
        self.missing.take()
    }

    /// Starts fetching (once); `offline` keeps to the cache.
    pub fn start(&mut self, cache: PathBuf, offline: bool) {
        if self.started {
            return;
        }
        self.started = true;
        if !offline { self.probe(); }
        self.fetch(cache, offline);
    }

    /// All there is to fetch has been gone through, whether it came or not (offline, only what is kept does).
    pub fn over(&self) -> bool { self.started && self.updates.is_none() }

    /// Fetches what the cache does not have, or has too old, on a thread of its own.
    fn fetch(&mut self, cache: PathBuf, offline: bool) {
        self.missing = None;
        let known: Vec<&'static str> = self.pictures.keys().copied().collect();
        let (tx, rx) = channel();
        self.updates = Some(rx);
        let wake = self.wake.clone();
        let worker = std::thread::Builder::new().name("mod pictures".into()).spawn(move || {
            let send = |update| {
                let sent = tx.send(update).is_ok();
                if let Ok(wake) = wake.lock() && let Some(ctx) = wake.as_ref() {
                    ctx.request_repaint();
                }
                sent
            };
            let failed = std::cell::Cell::new(false);
            // Bundled art must not wait behind a slow or unavailable remote image host.
            for entry in catalogue::MODS.iter().filter(|e| e.bundled_image().is_some() && !known.contains(&e.id)) {
                if let Some(image) = picture(entry, &cache.join("pictures"), offline, &failed)
                    && !send(MediaUpdate::Picture(entry.id, image))
                {
                    return;
                }
            }
            for entry in catalogue::MODS.iter().filter(|e| !e.image.is_empty() && e.bundled_image().is_none() && !known.contains(&e.id)) {
                if let Some(image) = picture(entry, &cache.join("pictures"), offline, &failed)
                    && !send(MediaUpdate::Picture(entry.id, image))
                {
                    return;
                }
            }
            for entry in catalogue::MODS.iter().filter(|e| e.file.is_some() && e.moddb().is_some()) {
                let path = cache.join("feeds").join(format!("{}.xml", entry.id));
                let Some(xml) = cached(&path, FEED_AGE, offline, &failed, |to| {
                    let xml = moddb::fetch_text(&moddb::feed_url(entry.moddb().expect("ModDB entries only")), None)?;
                    std::fs::create_dir_all(to.parent().unwrap_or(to)).map_err(|e| e.to_string())?;
                    std::fs::write(to, xml).map_err(|e| e.to_string())
                }) else {
                    continue;
                };
                let items = moddb::parse_feed(&String::from_utf8_lossy(&xml));
                if !items.is_empty() && !send(MediaUpdate::Feed(entry.id, items)) {
                    return;
                }
            }
            send(MediaUpdate::Finished(failed.get().then_some(cache)));
        });
        if let Err(e) = worker {
            log::warn!("could not start mod pictures: {e}");
            self.updates = None;
        }
    }

    /// Takes in what has come; true when something did.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        // Register before draining: a result sent before registration is taken below;
        // anything sent afterwards wakes the idle UI immediately.
        if let Ok(mut wake) = self.wake.lock() && wake.is_none() {
            *wake = Some(ctx.clone());
        }
        let mut answered = false;
        if let Some(probe) = &self.probe {
            match probe.try_recv() {
                Ok(reachable) => { self.answered(reachable); answered = true; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.probe = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(cache) = self.due() { self.fetch(cache, false); }
        let Some(rx) = &self.updates else { return answered };
        let mut changed = false;
        let mut finished = false;
        loop {
            let update = match rx.try_recv() {
                Ok(update) => update,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            };
            match update {
                MediaUpdate::Picture(id, image) => {
                    self.pictures.insert(id, ctx.load_texture(format!("mod-{id}"), image, egui::TextureOptions::LINEAR));
                }
                MediaUpdate::Feed(id, items) => {
                    self.files.insert(id, items);
                }
                MediaUpdate::Finished(missing) => {
                    self.missing = missing;
                    finished = true;
                    break;
                }
            }
            changed = true;
        }
        if finished {
            self.updates = None;
            // (Asked again meanwhile, and it answers: on to what is missing, the next frame.)
            changed |= self.back;
        }
        changed || answered
    }

    /// A file on ModDB newer than the one offered, if any.
    pub fn newer(&self, entry: &Entry) -> Option<&FeedItem> {
        entry.moddb()?;
        let catalogue::Download::ModDb { page, .. } = entry.file?.download else { return None };
        let items = self.files.get(entry.id)?;
        let ours = items.iter().position(|i| i.file() == page)?;
        items[..ours].first()
    }
}

/// A file from the cache when young enough, else fetched with `fetch` into it (never when
/// offline; `failed` says when it could not be); a stale copy beats nothing.
fn cached(path: &Path, max_age: Duration, offline: bool, failed: &std::cell::Cell<bool>, fetch: impl FnOnce(&Path) -> Result<(), String>) -> Option<Vec<u8>> {
    use std::io::Read;
    const LIMIT: u64 = 16 << 20;
    let fresh = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age < max_age);
    if !fresh && !offline {
        // Refresh beside the cached file. A timeout must not truncate/delete the
        // stale image or feed that we can still show while the service is down.
        use std::sync::atomic::AtomicU64;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let temporary = path.with_file_name(format!(".media-{}-{}.part", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
        let refreshed = fetch(&temporary).and_then(|()| {
            let size = std::fs::metadata(&temporary).map_err(|e| e.to_string())?.len();
            if size > LIMIT {
                return Err(ta_ui::i18n::t("the server's response is too large or could not be read").into());
            }
            std::fs::rename(&temporary, path).map_err(|e| e.to_string())
        });
        if let Err(e) = refreshed {
            log::info!("{}: {e}", path.display());
            failed.set(true);
        }
        let _ = std::fs::remove_file(temporary);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= LIMIT as usize).then_some(bytes)
}

fn picture(entry: &Entry, dir: &Path, offline: bool, failed: &std::cell::Cell<bool>) -> Option<egui::ColorImage> {
    if let Some(bytes) = entry.bundled_image() {
        return bounded_picture(bytes, 1600, 1000).map_err(|e| log::warn!("{} bundled banner: {e}", entry.id)).ok();
    }
    let ext = entry.image.rsplit('.').next().unwrap_or("png");
    let path = dir.join(format!("{}.{ext}", entry.id));
    let bytes = cached(&path, PICTURE_AGE, offline, failed, |to| moddb::fetch_file(entry.image, to))?;
    thumbnail(&bytes).map_err(|e| log::info!("{}: {e}", path.display())).ok()
}

/// ModDB's images are thumbnails. Bound decoding before expanding pixels or creating a
/// texture, including when an old or replaced cache file bypasses the download size limit.
fn thumbnail(bytes: &[u8]) -> image::ImageResult<egui::ColorImage> {
    bounded_picture(bytes, 620, 2000)
}

fn bounded_picture(bytes: &[u8], width: u32, height: u32) -> image::ImageResult<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let image = reader.decode()?.thumbnail(width, height).into_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_release_of_a_catalogue_mod_installs_as_that_mod() {
        let dir = std::env::temp_dir().join(format!("ta-dropped-release-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = catalogue::MODS.iter().find(|entry| entry.file.is_some()).unwrap();
        let bytes = entry.file.unwrap().bytes;
        let path = dir.join("renamed download.zip");
        std::fs::File::create(&path).unwrap().set_len(bytes).unwrap();
        assert!(matches!(Source::package(&path), Some(Source::Catalogue(found, Some(_))) if found.id == entry.id),
            "the release's exact size names the mod: the installer checks its digest");
        std::fs::File::create(&path).unwrap().set_len(bytes + 1).unwrap();
        assert!(matches!(Source::package(&path), Some(Source::Package { .. })), "any other package is a mod of its own");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package named as a catalogue mod's releases are, but not the release tested here (a newer
    /// one from the mod's site, most likely), installs as that mod once asked: unchecked, its
    /// version its own manifest's, else not known (never the tested one's, so no update waits).
    #[test]
    fn another_release_of_a_catalogue_mod_installs_as_that_mod() {
        let dir = temp_dir("another_release");
        for (name, id) in [("TotalM1140.zip", Some("totalmayhem")), ("Total Mayhem 11.4.zip", Some("totalmayhem")), ("TAESC_GOLD_10_3_0_FULL.rar", Some("escalation")),
            ("Talon_v1.04.zip", Some("talon")), ("TA_Frenzy_1_50.7z", Some("tafrenzy")), ("naval-additions.zip", None), ("my maps.zip", None), ("TotalM1140.ufo", None)] {
            let path = dir.join(name);
            std::fs::write(&path, b"a newer release").unwrap();
            assert_eq!(catalogue_named(&path).map(|entry| entry.id), id, "{name}");
            match id {
                Some(id) => assert!(matches!(Source::package(&path), Some(Source::Release(entry, _)) if entry.id == id), "{name}: asked about as the mod"),
                None => assert!(!matches!(Source::package(&path), Some(Source::Release(..))), "{name}"),
            }
        }
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        // Installed over an older copy: as the mod, its version not known (the package says none).
        let entry = catalogue::get("totalmayhem").unwrap();
        let old = dir.join("mods/totalmayhem");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("mod.toml"), "id = \"totalmayhem\"\nname = \"Total Mayhem\"\nversion = \"11.2.0\"\n").unwrap();
        let source = dir.join("TotalM1140.zip");
        std::fs::write(&source, unit_zip()).unwrap();
        let job = Source::Release(entry, source.clone());
        let result = install(&job, &dir.join("mods"), &dir.join("cache"), &|stage| assert!(!matches!(stage, Stage::Checking | Stage::Connecting)), &|| false, &Mutex::default(), &Mutex::default()).unwrap();
        assert_eq!(result, (1, 0, "totalmayhem".into()));
        let manifest: ta_vfs::mods::ModManifest = toml::from_str(&std::fs::read_to_string(old.join("mod.toml")).unwrap()).unwrap();
        assert_eq!((manifest.id.as_str(), manifest.name.as_str(), manifest.version.as_str()), ("totalmayhem", "Total Mayhem", ""));
        assert_eq!(crate::mod_library::waiting_update(entry, Some(&manifest.version), None), None, "no update waits over it");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_getmods_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn wait(installer: &mut Installer, id: &str) -> Stage {
        let until = Instant::now() + crate::PATIENCE;
        while Instant::now() < until {
            installer.poll();
            if let Some(stage) = installer.stages.get(id).filter(|s| !s.active()) {
                return stage.clone();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("{id} never finished");
    }

    fn pinned_file(bytes: &[u8]) -> catalogue::File {
        use sha2::Digest;
        catalogue::File {
            name: "test.zip", version: "test", bytes: bytes.len() as u64,
            md5: "", sha256: Box::leak(format!("{:x}", sha2::Sha256::digest(bytes)).into_boxed_str()),
            download: catalogue::Download::Direct(&["https://example.invalid/test.zip"]),
            ..catalogue::get("totalmayhem").unwrap().file.unwrap()
        }
    }

    fn website_entry(file: catalogue::File) -> &'static Entry {
        Box::leak(Box::new(Entry {
            id: "verifiedtest", name: "Verified test", image: "", file: Some(file),
            source: catalogue::Provider::Website { url: "https://example.invalid/mod", name: "Test site" },
            project: None,
            ..*catalogue::get("totalmayhem").unwrap()
        }))
    }

    /// A small stored ZIP containing one loose TA unit, with no external test assets.
    fn unit_zip() -> Vec<u8> {
        let name = b"units/TEST.FBI";
        let content = b"[UNITINFO]{UnitName=TEST;}";
        let mut crc = !0u32;
        for byte in content {
            crc ^= *byte as u32;
            for _ in 0..8 { crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1)); }
        }
        crc = !crc;
        let mut out = Vec::new();
        let word = |out: &mut Vec<u8>, n: u16| out.extend_from_slice(&n.to_le_bytes());
        let long = |out: &mut Vec<u8>, n: u32| out.extend_from_slice(&n.to_le_bytes());
        long(&mut out, 0x0403_4b50);
        for n in [20, 0, 0, 0, 0] { word(&mut out, n); }
        long(&mut out, crc); long(&mut out, content.len() as u32); long(&mut out, content.len() as u32);
        word(&mut out, name.len() as u16); word(&mut out, 0);
        out.extend_from_slice(name); out.extend_from_slice(content);
        let central = out.len() as u32;
        long(&mut out, 0x0201_4b50);
        for n in [20, 20, 0, 0, 0, 0] { word(&mut out, n); }
        long(&mut out, crc); long(&mut out, content.len() as u32); long(&mut out, content.len() as u32);
        for n in [name.len() as u16, 0, 0, 0, 0] { word(&mut out, n); }
        long(&mut out, 0); long(&mut out, 0); out.extend_from_slice(name);
        let size = out.len() as u32 - central;
        long(&mut out, 0x0605_4b50);
        for n in [0, 0, 1, 1] { word(&mut out, n); }
        long(&mut out, size); long(&mut out, central); word(&mut out, 0);
        out
    }

    #[test]
    fn final_frontier_rejects_automatic_install_without_network_or_disk_work() {
        let dir = temp_dir("manual_only");
        let entry = catalogue::get("finalfrontier").unwrap();
        let file = entry.file.unwrap();
        let mods = dir.join("mods");
        let cache = dir.join("cache");
        let mut installer = Installer::new(mods.clone(), cache.clone());
        installer.install(entry, None);
        assert!(!installer.busy(), "manual-only requests never enter the install queue");
        assert!(matches!(installer.stages.get(entry.id), Some(Stage::Failed(why)) if why.contains("INSTALL FROM FILE…")));
        assert!(installer.finished.is_empty());
        let stages = std::cell::RefCell::new(Vec::new());
        let send = |stage| stages.borrow_mut().push(stage);
        let running = Mutex::default();
        assert!(!file.can_download());
        let result = install(&Source::Catalogue(entry, None), &mods, &cache, &send, &|| false, &running, &Mutex::default());
        assert!(matches!(result, Err(Failure::Error(why)) if why.contains("INSTALL FROM FILE…")));
        assert!(stages.borrow().is_empty(), "no connecting, downloading or unpacking progress may start");
        assert!(running.lock().unwrap().is_none());
        assert!(!cache.exists() && !mods.exists(), "no download cache or install workspace is created");
        installer.shutdown();
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn final_frontier_banner_loads_offline_without_a_cache() {
        let dir = temp_dir("bundled_frontier");
        let cache = dir.join("missing-cache");
        let entry = catalogue::get("finalfrontier").unwrap();
        let image = picture(entry, &cache, true, &Default::default()).expect("the bundled banner needs no network or cache");
        assert!(image.width() >= 620 && image.width() <= 1600);
        assert!(image.height() > 0 && image.height() <= 1000);
        assert!(!cache.exists(), "bundled art never writes into the remote cache");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn direct_mirrors_retry_changed_files_and_keep_only_verified_bytes() {
        let dir = temp_dir("direct_mirrors");
        let bytes = b"verified bytes";
        let file = pinned_file(bytes);
        let bad = dir.join("bad.zip");
        let good = dir.join("good.zip");
        std::fs::write(&bad, b"different data").unwrap();
        std::fs::write(&good, bytes).unwrap();
        let urls = [url::Url::from_file_path(&bad).unwrap(), url::Url::from_file_path(&good).unwrap()];
        let attempts = std::cell::Cell::new(0);
        let kept = KeptDownload::of("verifiedtest", &file, &dir.join("cache")).unwrap();
        let work = Work { mods_dir: &dir, cache: &dir.join("cache"), send: &|stage| if stage == Stage::Connecting { attempts.set(attempts.get() + 1); }, cancelled: &|| false,
            running: &Mutex::default(), installed: &Mutex::default() };
        let downloaded = fetch_from(&file, &[urls[0].as_str(), urls[1].as_str()], "", crate::http::Policy::Update { local_files: true }, &kept, &work).unwrap();
        assert_eq!(attempts.get(), 2);
        assert_eq!(std::fs::read(downloaded).unwrap(), bytes);
        assert!(!kept.part(&file).exists());
        assert!(work.running.lock().unwrap().is_none());
        kept.used();
        assert_eq!(std::fs::read_dir(dir.join("cache/parts")).unwrap().count(), 0, "once the mod is in, the file goes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn direct_downloads_require_https_and_explain_manual_recovery() {
        let dir = temp_dir("direct_protocol");
        let source = dir.join("source.zip");
        std::fs::write(&source, b"test").unwrap();
        let url = Box::leak(url::Url::from_file_path(&source).unwrap().to_string().into_boxed_str());
        let file = catalogue::File { download: catalogue::Download::Direct(Box::leak(Box::new([url as &str, "http://example.invalid/test.zip"]))), ..pinned_file(b"test") };
        let kept = KeptDownload::of("verifiedtest", &file, &dir.join("cache")).unwrap();
        let work = Work { mods_dir: &dir, cache: &dir.join("cache"), send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() };
        let result = fetch(website_entry(file), &file, &kept, &work);
        assert!(matches!(result, Err(Failure::Error(error)) if error.contains("INSTALL FROM FILE…")));
        assert!(!kept.part(&file).exists() && !kept.whole(&file).exists(), "unsupported URLs must not read or write download files");
        drop(kept);
        assert_eq!(std::fs::read(source).unwrap(), b"test");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_moddb_checksums_still_verify_and_can_be_cancelled() {
        let dir = temp_dir("legacy_digest");
        let source = dir.join("source.zip");
        std::fs::write(&source, b"The quick brown fox jumps over the lazy dog").unwrap();
        let file = catalogue::File { bytes: 43, sha256: "", md5: "9e107d9d372bb6826bd81d3542a419d6", ..catalogue::get("totalmayhem").unwrap().file.unwrap() };
        verify_file(&source, &file, &|| false).unwrap();
        assert!(matches!(verify_file(&source, &file, &|| true), Err(Failure::Cancelled)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Cancelled as it is checked: no other mirror is tried, and what has come is kept for the
    /// next time (whole here, so nothing at all is asked for then).
    #[test]
    fn cancelled_direct_verification_does_not_try_another_mirror_and_keeps_what_came() {
        let dir = temp_dir("cancel_direct");
        let bytes = b"verified bytes";
        let source = dir.join("source.zip");
        std::fs::write(&source, bytes).unwrap();
        let url = url::Url::from_file_path(&source).unwrap();
        let stop = std::cell::Cell::new(false);
        let attempts = std::cell::Cell::new(0);
        let (file, cache) = (pinned_file(bytes), dir.join("cache"));
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        let work = Work { mods_dir: &dir, cache: &cache, send: &|stage| {
            if stage == Stage::Connecting { attempts.set(attempts.get() + 1); }
            if stage == Stage::Checking { stop.set(true); }
        }, cancelled: &|| stop.get(), running: &Mutex::default(), installed: &Mutex::default() };
        let urls = [url.as_str(), url.as_str()];
        let result = fetch_from(&file, &urls, "", crate::http::Policy::Update { local_files: true }, &kept, &work);
        assert!(matches!(result, Err(Failure::Cancelled)));
        assert_eq!(attempts.get(), 1);
        assert!(work.running.lock().unwrap().is_none());
        assert_eq!(kept_bytes(website_entry(file), &cache), Some(bytes.len() as u64));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        let unasked = Work { send: &|stage| assert_eq!(stage, Stage::Checking), cancelled: &|| false, ..work };
        assert_eq!(kept.checked(&file, &unasked).unwrap().map(|whole| std::fs::read(whole).unwrap()).as_deref(), Some(bytes.as_slice()));
        // (Not gone on with for a week, it is swept; never while a run of the launcher is at it.)
        sweep_kept_downloads(&cache, Duration::ZERO);
        assert!(kept.whole(&file).is_file(), "one at work is left");
        drop(kept);
        sweep_kept_downloads(&cache, Duration::from_secs(600));
        assert!(kept_bytes(website_entry(file), &cache).is_some(), "too young");
        sweep_kept_downloads(&cache, Duration::ZERO);
        assert_eq!(kept_bytes(website_entry(file), &cache), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Serves `bytes` as `test.zip` on this computer alone, one connection after another, each as
    /// `answers` has it: whole or from where it is asked to (`ranges`), broken off after so many
    /// bytes. The address, and the byte each request asked to go on from.
    fn serving(bytes: Vec<u8>, ranges: bool, answers: Vec<usize>) -> (String, Receiver<Option<usize>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/test.zip", listener.local_addr().unwrap());
        let (tell, told) = channel();
        std::thread::spawn(move || for most in answers {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let (mut head, mut buffer) = (Vec::new(), [0u8; 1024]);
            while !head.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut buffer) { Ok(n) if n > 0 => head.extend_from_slice(&buffer[..n]), _ => break }
            }
            let head = String::from_utf8_lossy(&head).to_lowercase();
            let from = head.lines().find_map(|line| line.strip_prefix("range: bytes=")?.split('-').next()?.parse::<usize>().ok());
            let _ = tell.send(from);
            let at = from.filter(|_| ranges).unwrap_or(0).min(bytes.len());
            let first = if at > 0 { format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {at}-{}/{}\r\n", bytes.len() - 1, bytes.len()) } else { "HTTP/1.1 200 OK\r\n".to_string() };
            let _ = stream.write_all(format!("{first}Content-Length: {}\r\nConnection: close\r\n\r\n", bytes.len() - at).as_bytes());
            let _ = stream.write_all(&bytes[at..bytes.len().min(at.saturating_add(most))]);
        });
        (address, told)
    }

    /// Bytes no two places of which are easily taken for each other.
    fn some_bytes(count: usize) -> Vec<u8> {
        let mut state = 0x9e37_79b9u32;
        (0..count).map(|_| { state ^= state << 13; state ^= state >> 17; state ^= state << 5; state as u8 }).collect()
    }

    /// A download whose connection breaks half way goes on where it broke, by itself: what has come
    /// is asked for once. One that brings nothing more is given up, what came kept for the next time.
    #[test]
    fn a_download_that_breaks_off_goes_on_from_there() {
        let dir = temp_dir("goes_on");
        let bytes = some_bytes(400_000);
        let (file, cache) = (pinned_file(&bytes), dir.join("cache"));
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        let work = Work { mods_dir: &dir, cache: &cache, send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() };
        let (address, asked) = serving(bytes.clone(), true, vec![150_000, 200_000, usize::MAX]);
        let round = || fetch_from(&file, &[&address], "", crate::http::Policy::Web, &kept, &work);
        let whole = going_on(&round, &|| size_of(&kept.part(&file)), Duration::ZERO, &work).unwrap();
        assert!(std::fs::read(whole).unwrap() == bytes, "its digest holds, and its bytes are the file's");
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [None, Some(150_000), Some(350_000)]);
        kept.used();
        // Broken off, then nothing more: it fails, and the next time asks for the rest alone.
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        let (address, _asked) = serving(bytes.clone(), true, vec![250_000, 0]);
        let round = || fetch_from(&file, &[&address], "", crate::http::Policy::Web, &kept, &work);
        assert!(matches!(going_on(&round, &|| size_of(&kept.part(&file)), Duration::ZERO, &work), Err(Failure::Error(_))));
        drop(kept);
        assert_eq!(kept_bytes(website_entry(file), &cache), Some(250_000));
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        let (address, asked) = serving(bytes.clone(), true, vec![usize::MAX]);
        let whole = fetch_from(&file, &[&address], "", crate::http::Policy::Web, &kept, &work).unwrap();
        assert!(std::fs::read(whole).unwrap() == bytes);
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [Some(250_000)]);
        kept.used();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What is kept and cannot be gone on with is thrown away and the file asked for whole: where
    /// the server sends no file from its middle, and where it comes to something else than the
    /// release. Another release's part is never looked at: it is kept under its own digest.
    #[test]
    fn a_part_that_is_of_no_use_is_thrown_away() {
        let dir = temp_dir("no_use");
        let bytes = some_bytes(300_000);
        let (file, cache) = (pinned_file(&bytes), dir.join("cache"));
        let work = Work { mods_dir: &dir, cache: &cache, send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() };
        for (ranges, part) in [(false, &bytes[..100_000]), (true, &some_bytes(200_000)[90_000..190_000])] {
            let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
            std::fs::write(kept.part(&file), part).unwrap();
            let (address, asked) = serving(bytes.clone(), ranges, vec![usize::MAX, usize::MAX]);
            let whole = fetch_from(&file, &[&address], "", crate::http::Policy::Web, &kept, &work).unwrap();
            assert!(std::fs::read(whole).unwrap() == bytes);
            assert_eq!(asked.try_iter().collect::<Vec<_>>(), [Some(100_000), None], "ranges: {ranges}");
            kept.used();
        }
        let other = pinned_file(b"another release");
        assert_ne!(kept_folder("verifiedtest", &file, &cache), kept_folder("verifiedtest", &other, &cache));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A mirror that sends no file from its middle costs nothing of what is kept: the next goes on
    /// with it. One that is not there is no reason to throw it away for good either, where another
    /// would send all of the file: that one is asked for it.
    #[test]
    fn a_mirror_that_cannot_go_on_leaves_what_is_kept_to_the_next() {
        let dir = temp_dir("mirrors_go_on");
        let bytes = some_bytes(300_000);
        let (file, cache) = (pinned_file(&bytes), dir.join("cache"));
        let work = Work { mods_dir: &dir, cache: &cache, send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() };
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        std::fs::write(kept.part(&file), &bytes[..100_000]).unwrap();
        let (whole_only, first) = serving(bytes.clone(), false, vec![usize::MAX, usize::MAX]);
        let (ranges, second) = serving(bytes.clone(), true, vec![usize::MAX]);
        let whole = fetch_from(&file, &[&whole_only, &ranges], "", crate::http::Policy::Web, &kept, &work).unwrap();
        assert!(std::fs::read(whole).unwrap() == bytes);
        assert_eq!((first.try_iter().collect::<Vec<_>>(), second.try_iter().collect::<Vec<_>>()), (vec![Some(100_000)], vec![Some(100_000)]));
        kept.used();
        // The one that could go on is away (nobody listens there): all of it from the other.
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        std::fs::write(kept.part(&file), &bytes[..100_000]).unwrap();
        let away = { let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port(); format!("http://127.0.0.1:{port}/test.zip") };
        let (whole_only, first) = serving(bytes.clone(), false, vec![usize::MAX, usize::MAX]);
        let whole = fetch_from(&file, &[&whole_only, &away], "", crate::http::Policy::Web, &kept, &work).unwrap();
        assert!(std::fs::read(whole).unwrap() == bytes);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), [Some(100_000), None]);
        kept.used();
        // Both away: it stays, for the next time.
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        std::fs::write(kept.part(&file), &bytes[..100_000]).unwrap();
        assert!(matches!(fetch_from(&file, &[&away, &away], "", crate::http::Policy::Web, &kept, &work), Err(Failure::Error(_))));
        assert_eq!(size_of(&kept.part(&file)), 100_000);
        drop(kept);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A download whose every byte has come is one, though its connection was broken off after the
    /// last of them: it is checked, and nothing is asked for again.
    #[test]
    fn a_download_broken_off_after_its_last_byte_is_whole() {
        use std::io::{Read, Write};
        let dir = temp_dir("last_byte");
        let bytes = some_bytes(200_000);
        let (file, cache) = (pinned_file(&bytes), dir.join("cache"));
        let work = Work { mods_dir: &dir, cache: &cache, send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/test.zip", listener.local_addr().unwrap());
        let sent = bytes.clone();
        // (In one chunk, and never the empty one that ends them: curl takes it for broken off.)
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut head, mut buffer) = (Vec::new(), [0u8; 1024]);
            while !head.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut buffer) { Ok(n) if n > 0 => head.extend_from_slice(&buffer[..n]), _ => break }
            }
            let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n", sent.len()).as_bytes());
            let _ = stream.write_all(&sent);
            let _ = stream.write_all(b"\r\n");
        });
        let kept = KeptDownload::of("verifiedtest", &file, &cache).unwrap();
        let whole = fetch_from(&file, &[&address], "", crate::http::Policy::Web, &kept, &work).unwrap();
        assert!(std::fs::read(whole).unwrap() == bytes);
        server.join().unwrap();
        kept.used();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn manual_catalogue_import_verifies_before_replacing_the_previous_install() {
        let dir = temp_dir("verified_import");
        let bytes = unit_zip();
        let entry = website_entry(catalogue::File { download: catalogue::Download::ManualOnly, ..pinned_file(&bytes) });
        let source = dir.join("test.zip");
        let old = dir.join("mods/verifiedtest");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("canary"), b"previous install").unwrap();
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        std::fs::write(&source, &changed).unwrap();
        let result = install(&Source::Catalogue(entry, Some(source.clone())), &dir.join("mods"), &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(result, Err(Failure::Error(_))));
        assert_eq!(std::fs::read(old.join("canary")).unwrap(), b"previous install");
        assert_eq!(std::fs::read(&source).unwrap(), changed);
        assert_eq!(std::fs::read_dir(dir.join("cache/catalogue")).unwrap().count(), 0);
        std::fs::write(&source, &bytes).unwrap();
        if ta_vfs::package::Unpacker::find().is_some() {
            let result = install(&Source::Catalogue(entry, Some(source.clone())), &dir.join("mods"), &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default()).unwrap();
            assert_eq!(result, (1, 0, "verifiedtest".into()));
            assert_eq!(std::fs::read(old.join("units/TEST.FBI")).unwrap(), b"[UNITINFO]{UnitName=TEST;}");
            assert!(!old.join("canary").exists());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            assert_eq!(std::fs::read_dir(dir.join("cache/catalogue")).unwrap().count(), 0);
            let manifest: ta_vfs::mods::ModManifest = toml::from_str(&std::fs::read_to_string(old.join("mod.toml")).unwrap()).unwrap();
            assert_eq!(manifest.source, "https://example.invalid/mod");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn project_only_releases_never_queue_a_download_or_offer_a_moddb_update() {
        let dir = temp_dir("project_only");
        let entry = catalogue::get("escalation").unwrap();
        let cache = dir.join("cache");
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), cache.clone());
        installer.install(entry, None);
        assert!(!installer.busy());
        assert!(matches!(installer.stages.get(entry.id), Some(Stage::Failed(why)) if why.contains("INSTALL FROM FILE…")));
        assert!(matches!(install(&Source::Catalogue(entry, None), &mods, &cache, &|_| panic!("no work before a local file is selected"), &|| false, &Mutex::default(), &Mutex::default()), Err(Failure::Error(_))));
        assert!(!cache.exists() && !mods.exists());
        let mut media = Media::new();
        media.files.insert(entry.id, vec![
            FeedItem { title: "Old ModDB update".into(), link: "https://www.moddb.com/mods/total-annihilation-escalation/downloads/taesc-old".into(), date: String::new(), image: None },
            FeedItem { title: "Gold 9.4.0".into(), link: "https://www.moddb.com/mods/total-annihilation-escalation/downloads/taesc-gold-9-4-0".into(), date: String::new(), image: None },
        ]);
        assert!(media.newer(entry).is_none(), "cached ModDB feeds are not the project's current releases");
        installer.shutdown();
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn project_import_uses_safe_staging_and_does_not_claim_a_pinned_release() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("project_import");
        // Unpinned project imports remain supported independently of the current
        // Escalation release, which now has a verified manual archive.
        let entry = Box::leak(Box::new(Entry { file: None, fit: catalogue::Fit::Unverified, ..*catalogue::get("escalation").unwrap() }));
        let old = dir.join("mods/escalation");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("canary"), b"previous install").unwrap();
        let source = dir.join("user-chosen.zip");
        std::fs::write(&source, b"not an archive").unwrap();
        let job = Source::Catalogue(entry, Some(source.clone()));
        let install = |send: &dyn Fn(Stage), cancelled: &dyn Fn() -> bool| super::install(&job, &dir.join("mods"), &dir.join("cache"), send, cancelled, &Mutex::default(), &Mutex::default());
        assert!(install(&|_| {}, &|| false).is_err());
        assert_eq!(std::fs::read(old.join("canary")).unwrap(), b"previous install");
        assert_eq!(std::fs::read(&source).unwrap(), b"not an archive");
        let bytes = unit_zip();
        std::fs::write(&source, &bytes).unwrap();
        assert!(matches!(install(&|_| panic!("cancelled before work"), &|| true), Err(Failure::Cancelled)));
        assert!(old.join("canary").exists());
        let result = install(&|stage| assert!(!matches!(stage, Stage::Checking | Stage::Connecting | Stage::Downloading { .. })), &|| false).unwrap();
        assert_eq!(result, (1, 0, "escalation".into()));
        assert!(!old.join("canary").exists());
        assert!(old.join("units/TEST.FBI").is_file());
        let manifest: ta_vfs::mods::ModManifest = toml::from_str(&std::fs::read_to_string(old.join("mod.toml")).unwrap()).unwrap();
        assert_eq!((manifest.id.as_str(), manifest.version.as_str()), (entry.id, "unverified"));
        assert_eq!(manifest.source, "https://taesc.tauniverse.com/?p=downloads");
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(dir.join("cache/catalogue")).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn install_workspaces_are_exclusive_and_cleanup_only_their_own_files() {
        let dir = temp_dir("private_workspaces");
        let one = InstallWorkspace::create(&dir).unwrap();
        let two = InstallWorkspace::create(&dir).unwrap();
        assert_ne!(one.0, two.0);
        std::fs::write(two.0.join("canary"), b"another install").unwrap();
        drop(one);
        assert_eq!(std::fs::read(two.0.join("canary")).unwrap(), b"another install");
        drop(two);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lost_installer_worker_fails_active_jobs_without_losing_completed_results() {
        let (requests, jobs) = channel();
        let (report, updates) = channel();
        drop(jobs);
        let mut installer = Installer { requests, updates, cancelled: Arc::default(), current: Arc::default(),
            gate: Arc::default(), working: Arc::default(), stages: BTreeMap::new(), packages: BTreeMap::new(), finished: Vec::new(), failed: Vec::new(),
            questions: Vec::new(), brought: BTreeMap::new(), from: BTreeMap::new(), asks: BTreeMap::new(), installed: Arc::default(), kept: BTreeMap::new(), cache: PathBuf::new() };
        installer.stages.insert("done".into(), Stage::Unpacking);
        installer.stages.insert("waiting".into(), Stage::Queued);
        installer.stages.insert("working".into(), Stage::Checking);
        let done = Stage::Done { units: 1, maps: 0, id: "done".into() };
        report.send(News { number: 0, id: "done".into(), what: What::At(done.clone()) }).unwrap();
        drop(report);
        assert!(installer.poll());
        assert_eq!(installer.stages["done"], done);
        assert_eq!(installer.finished, ["done"]);
        for id in ["waiting", "working"] {
            assert!(matches!(&installer.stages[id], Stage::Failed(error) if error.contains("Restart the launcher")));
        }
        assert!(!installer.busy(), "worker failure must release profile/update busy gates");
        assert!(!installer.poll(), "disconnection should not keep changing terminal states");
        installer.start(Source::Package { path: "retry.zip".into(), id: "retry".into(), name: "Retry".into() });
        assert!(matches!(&installer.stages["retry"], Stage::Failed(_)), "failed queue sends are immediately actionable");
        assert!(!installer.busy());
    }

    #[test]
    fn an_installed_mod_is_not_replaced_while_the_game_runs() {
        let dir = temp_dir("game_holds");
        let mods = dir.join("mods");
        let cache = dir.join("cache");
        let source = dir.join("incoming");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::write(source.join("units/test.fbi"), "[UNITINFO]{UnitName=TEST;}").unwrap();
        let package = Source::Package { path: source.clone(), id: "myunits".into(), name: "My units".into() };
        let mut installer = Installer::new(mods.clone(), cache);
        installer.set_game_running(true);
        // Not installed yet: it installs, the game running or not.
        installer.start(package.clone());
        assert!(matches!(wait(&mut installer, "myunits"), Stage::Done { .. }));
        assert_eq!(installer.brought.remove("myunits"), Some(Brought::default()));
        // Installed: made ready, and not put in its place while the game runs. (Another comes in
        // meanwhile.)
        std::fs::write(source.join("units/test.fbi"), "[UNITINFO]{UnitName=TEST;Name=Second;}").unwrap();
        installer.start(package.clone());
        until(&mut installer, "myunits", &Stage::Waiting);
        assert!(installer.busy() && !installer.moving() && installer.at_work_on("MyUnits"));
        installer.start(Source::Package { path: source.clone(), id: "others".into(), name: "Others".into() });
        assert!(matches!(wait(&mut installer, "others"), Stage::Done { .. }), "what waits holds up no other");
        assert_eq!(std::fs::read_to_string(mods.join("myunits/units/test.fbi")).unwrap(), "[UNITINFO]{UnitName=TEST;}", "the installed copy is left as it was");
        installer.set_game_running(false);
        assert!(matches!(wait(&mut installer, "myunits"), Stage::Done { .. }), "once it closed");
        assert_eq!(std::fs::read_to_string(mods.join("myunits/units/test.fbi")).unwrap(), "[UNITINFO]{UnitName=TEST;Name=Second;}");
        assert!(installer.brought.remove("myunits").is_some_and(|brought| brought.replaced));
        // Cancelled while it waits: the installed copy stays, nothing is left beside it.
        installer.set_game_running(true);
        std::fs::write(source.join("units/test.fbi"), "[UNITINFO]{UnitName=TEST;Name=Third;}").unwrap();
        installer.start(package);
        until(&mut installer, "myunits", &Stage::Waiting);
        installer.cancel("myunits");
        assert_eq!(installer.stages["myunits"], Stage::Cancelling);
        assert_eq!(wait(&mut installer, "myunits"), Stage::Cancelled);
        assert!(!mods.join(".myunits.installing").exists());
        assert_eq!(std::fs::read_to_string(mods.join("myunits/units/test.fbi")).unwrap(), "[UNITINFO]{UnitName=TEST;Name=Second;}");
        drop(installer);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Waits until the install of `id` has come to `stage`.
    fn until(installer: &mut Installer, id: &str, stage: &Stage) {
        let end = Instant::now() + crate::PATIENCE;
        while Instant::now() < end {
            installer.poll();
            if installer.stages.get(id) == Some(stage) { return; }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{id} never came to {stage:?}: {:?}", installer.stages);
    }

    /// The game started while an update is being laid out beside the mods (its copy staged, not
    /// swapped in yet): the version the game reads stays as it is for as long as it runs, and the
    /// update goes in once it has closed, from the copy that was made.
    #[test]
    fn a_game_started_while_an_update_is_laid_out_keeps_the_version_it_reads() {
        let dir = temp_dir("start_while_staged");
        let mods = dir.join("mods");
        let installed = mods.join("myunits");
        std::fs::create_dir_all(installed.join("units")).unwrap();
        std::fs::write(installed.join("mod.toml"), "id = \"myunits\"\nname = \"My units\"\nversion = \"1\"\n").unwrap();
        std::fs::write(installed.join("units/old.fbi"), b"the version the game reads").unwrap();
        // (Files enough that laying them out takes a while.)
        let source = dir.join("incoming");
        std::fs::create_dir_all(source.join("units")).unwrap();
        for n in 0..400 { std::fs::write(source.join(format!("units/u{n}.fbi")), "[UNITINFO]{UnitName=TEST;}").unwrap(); }
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::Package { path: source.clone(), id: "myunits".into(), name: "My units".into() });
        let staging = mods.join(".myunits.installing");
        let until = Instant::now() + crate::PATIENCE;
        while !staging.exists() && Instant::now() < until { std::thread::sleep(Duration::from_millis(1)); }
        assert!(staging.exists(), "being laid out");
        installer.set_game_running(true);
        // (All there is to do under a running game is done by then.)
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            installer.poll();
            assert!(installed.join("units/old.fbi").is_file(), "never swapped under the running game");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(installer.busy(), "it waits: {:?}", installer.stages);
        std::fs::remove_dir_all(&source).unwrap();
        installer.set_game_running(false);
        assert!(matches!(wait(&mut installer, "myunits"), Stage::Done { units: 400, .. }), "{:?}", installer.stages);
        assert!(!installed.join("units/old.fbi").exists() && installed.join("units/u1.fbi").is_file(), "in its place once the game has closed");
        assert!(!staging.exists());
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn working_folders_left_behind_by_other_runs_are_swept() {
        let dir = temp_dir("sweep");
        let ours = dir.join(format!("install-{}-0", std::process::id()));
        let theirs = dir.join(format!("install-{}-3", std::process::id().wrapping_add(1)));
        let unrelated = dir.join("installer-notes");
        for folder in [&ours, &theirs, &unrelated] {
            std::fs::create_dir_all(folder.join("downloads")).unwrap();
            std::fs::write(folder.join("downloads/mod.zip.part"), b"partial").unwrap();
        }
        let file = dir.join("install-1-1");
        std::fs::write(&file, b"a file, not a working folder").unwrap();
        // (Another run working in its own, a long download: its lock held.)
        let working = dir.join(format!("install-{}-5", std::process::id().wrapping_add(2)));
        std::fs::create_dir_all(&working).unwrap();
        let held = FileLock::wait(std::fs::File::create(working.join(HELD)).unwrap()).unwrap();
        // (Too young: left, a setup may be reading it.)
        sweep_stale(&dir, "install", Duration::from_secs(600));
        assert!(theirs.is_dir());
        sweep_stale(&dir, "install", Duration::ZERO);
        assert!(!theirs.exists(), "another run's folder goes");
        assert!(working.is_dir(), "one another run works in stays, however old");
        drop(held);
        sweep_stale(&dir, "install", Duration::ZERO);
        assert!(!working.exists(), "let go of, it goes");
        assert!(ours.is_dir(), "this run's stays");
        assert!(unrelated.is_dir() && file.is_file(), "nothing else is touched");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shutdown_cancels_a_staged_install_waiting_to_publish() {
        let dir = temp_dir("shutdown_publication");
        let mods = dir.join("mods");
        let source = dir.join("source");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::write(source.join("units/test.fbi"), b"new version").unwrap();
        std::fs::create_dir_all(mods.join("testmod")).unwrap();
        std::fs::write(mods.join("testmod/canary"), b"previous version").unwrap();
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        let gate = installer.gate.clone();
        // (Another mod's swap under way, held up.)
        let held = gate.swap(true).unwrap();
        installer.start(Source::Package { path: source, id: "testmod".into(), name: "Test".into() });
        let until = Instant::now() + crate::PATIENCE;
        while !mods.join(".testmod.installing/mod.toml").is_file() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(mods.join(".testmod.installing/mod.toml").is_file(), "staging must not hold the publication gate");
        let (closed_tx, closed_rx) = channel();
        let closer = std::thread::spawn(move || { installer.shutdown(); closed_tx.send(()).unwrap(); });
        let until = Instant::now() + crate::PATIENCE;
        while !gate.closing() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(gate.closing());
        assert!(matches!(closed_rx.try_recv(), Err(TryRecvError::Empty)), "shutdown waits for the publication gate");
        drop(held);
        closed_rx.recv_timeout(crate::PATIENCE).expect("the install gives up at once: publication cannot start after shutdown");
        closer.join().unwrap();
        assert_eq!(std::fs::read(mods.join("testmod/canary")).unwrap(), b"previous version");
        assert!(!mods.join(".testmod.installing").exists());
        assert!(!mods.join(".testmod.old").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generic_import_never_deletes_another_instances_staging_directory() {
        let dir = temp_dir("generic_private_workspace");
        let cache = dir.join("cache");
        let previous = cache.join("unpack/myunits");
        std::fs::create_dir_all(&previous).unwrap();
        std::fs::write(previous.join("canary"), b"another instance or interrupted import").unwrap();
        let source = dir.join("incoming");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::write(source.join("units/test.fbi"), "[UNITINFO]{UnitName=TEST;}").unwrap();
        let package = Source::Package { path: source.clone(), id: "myunits".into(), name: "My units".into() };
        let mods = dir.join("mods");
        assert_eq!(install(&package, &mods, &cache, &|_| {}, &|| false, &Mutex::default(), &Mutex::default()).unwrap(), (1, 0, "myunits".into()));
        assert_eq!(std::fs::read(previous.join("canary")).unwrap(), b"another instance or interrupted import");
        assert!(mods.join("myunits/units/test.fbi").is_file());
        assert!(source.join("units/test.fbi").is_file());
        assert_eq!(std::fs::read_dir(cache.join("unpack")).unwrap().count(), 1, "only this invocation's private workspace is removed");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn website_releases_ignore_moddb_feed_updates() {
        let entry = website_entry(pinned_file(b"test"));
        assert!(entry.moddb().is_none());
        let mut media = Media::new();
        media.files.insert(entry.id, vec![FeedItem { title: "Unrelated update".into(), link: "https://www.moddb.com/mods/unrelated/downloads/other".into(), date: String::new(), image: None }]);
        assert!(media.newer(entry).is_none());
        let frontier = catalogue::get("finalfrontier").expect("The Final Frontier is in the catalogue");
        assert!(frontier.file.is_some() && frontier.moddb().is_none());
        assert!(!catalogue::MODS.iter().filter(|e| e.file.is_some() && e.moddb().is_some()).any(|e| e.id == frontier.id));
    }

    /// TA Reborn has a page among ModDB's mods: its download, dropped on the launcher, is told for what
    /// it is, by its name or by what is in it, and nothing is installed.
    #[test]
    fn ta_reborn_is_not_installed_in_itself() {
        let dir = temp_dir("itself");
        let mods = dir.join("mods");
        let refused = |path: &Path| match install(&Source::package(path).unwrap(), &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()) {
            Err(Failure::Error(why)) => why,
            other => panic!("{}: {other:?}", path.display()),
        };
        // (Not even a package: never opened.)
        for name in ["TA-Reborn-1.2.0-windows-x64.zip", "TA-Reborn-1.2.0-setup.exe"] {
            std::fs::write(dir.join(name), b"not read").unwrap();
            assert!(refused(&dir.join(name)).contains("not a mod"), "{name}");
        }
        let unpacked = dir.join("Something/TA Reborn");
        std::fs::create_dir_all(unpacked.join("assets/mods/ta42/ai")).unwrap();
        std::fs::write(unpacked.join("assets/mods/ta42/mod.toml"), "id = \"ta42\"\nname = \"TA42 AI\"\n").unwrap();
        for program in ["ta-launcher.exe", "ta-reborn.exe"] { std::fs::write(unpacked.join(program), b"program").unwrap(); }
        for path in [dir.join("Something"), unpacked] { assert!(refused(&path).contains("not a mod"), "{}", path.display()); }
        assert!(ta_vfs::mods::scan(&mods).0.is_empty());
        // A release unpacked under its own name, as Linux's archive has it: none either, but for the mod somebody
        // packed with it.
        let release = dir.join("TA-Reborn-1.2.0-linux-x64");
        std::fs::create_dir_all(release.join("mods")).unwrap();
        for program in ["ta-launcher", "ta-reborn"] { std::fs::write(release.join(program), b"program").unwrap(); }
        assert!(refused(&release).contains("not a mod"));
        std::fs::create_dir_all(release.join("mods/mine/units")).unwrap();
        std::fs::write(release.join("mods/mine/mod.toml"), "id = \"mine\"\nname = \"Mine\"\n").unwrap();
        std::fs::write(release.join("mods/mine/units/new.fbi"), b"[UNITINFO]{UnitName=NEW;}").unwrap();
        install(&Source::package(&release).unwrap(), &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()).unwrap();
        assert!(ta_vfs::mods::scan(&mods).0.iter().map(|m| m.manifest.id.as_str()).eq(["mine"]));
        // Unpacked into the mods folder by hand, it is not taken for one either.
        assert!(ta_vfs::mods::scan(&dir).0.iter().all(|m| m.manifest.name != "Something"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_package_is_named_after_its_file() {
        match Source::package(&Path::new("Downloads").join("Mega_Units_1.41.rar")) {
            Some(Source::Package { id, name, .. }) => assert_eq!((id.as_str(), name.as_str()), ("megaunits141", "Mega_Units_1.41")),
            other => panic!("{other:?}"),
        }
        // (Names in other scripts keep their letters.)
        match Source::package(&Path::new("Downloads").join("Моды 2.zip")) {
            Some(Source::Package { id, name, .. }) => assert_eq!((id.as_str(), name.as_str()), ("моды2", "Моды 2")),
            other => panic!("{other:?}"),
        }
        assert!(Source::package(Path::new("___.zip")).is_none(), "nothing to make an id of");
        // An id any mod may take, whatever the file is called: the first 64 letters and digits,
        // and not one of the game's own content's (its own manifest, once unpacked, may name it
        // otherwise).
        let long = format!("{}.zip", "Very Long Name ".repeat(8));
        for (file, id) in [("base.zip", "base-mod"), ("Reborn.7z", "reborn-mod"), ("con.rar", "con-mod"), (long.as_str(), "verylongname".repeat(6).get(..64).unwrap())] {
            match Source::package(&Path::new("Downloads").join(file)) {
                Some(Source::Package { id: made, .. }) => assert_eq!(made, id, "{file}"),
                other => panic!("{file}: {other:?}"),
            }
            assert!(ta_vfs::mods::valid_id(id));
        }
        // A classic archive is the mod the game reads it as (its id in lower case, any letter:
        // as the settings keep it).
        match Source::package(&Path::new("Downloads").join("Übermacht Karten.UFO")) {
            Some(Source::Classic { id, .. }) => assert_eq!(id, "übermacht karten"),
            other => panic!("{other:?}"),
        }
    }

    /// A folder dropped on the window is installed as a mod (copied: the folder stays), its
    /// units counted; one without TA content fails with the package's reason.
    #[test]
    fn a_dropped_folder_is_installed_and_kept() {
        let dir = temp_dir("folder");
        let package = dir.join("My Units");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units").join("myunit.fbi"), "[UNITINFO]\n{\nUnitName=MYUNIT;\n}\n").unwrap();
        let empty = dir.join("Holiday Photos");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(empty.join("beach.jpg"), b"not a unit").unwrap();
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&package).unwrap());
        assert_eq!(wait(&mut installer, "myunits"), Stage::Done { units: 1, maps: 0, id: "myunits".into() });
        assert!(mods.join("myunits").join("mod.toml").is_file() && mods.join("myunits").join("units").join("myunit.fbi").is_file());
        assert!(package.join("units").join("myunit.fbi").is_file(), "the player's folder stays as it was");
        assert_eq!(installer.finished, ["myunits"]);
        installer.start(Source::package(&empty).unwrap());
        assert!(matches!(wait(&mut installer, "holidayphotos"), Stage::Failed(_)));
        assert!(!mods.join("holidayphotos").exists());
        assert!(!dir.join("cache").join("unpack").join("holidayphotos").exists(), "nothing left in the cache");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_install_never_clears_its_own_source_or_an_invalid_id_target() {
        let dir = temp_dir("staging_source");
        let cache = dir.join("cache");
        let source = cache.join("unpack").join("my_mod");
        std::fs::create_dir_all(source.join("units")).unwrap();
        let content = source.join("units").join("unit.fbi");
        std::fs::write(&content, "[UNITINFO]{UnitName=TEST;}").unwrap();
        let package = Source::Package { path: source.clone(), id: "my_mod".into(), name: "My mod".into() };
        assert!(install(&package, &dir.join("mods"), &cache, &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()).is_err());
        assert!(content.is_file(), "refusing the install must preserve the dropped source");
        let valuable = dir.join("valuable");
        std::fs::create_dir_all(&valuable).unwrap();
        std::fs::write(valuable.join("keep"), b"kept").unwrap();
        let package = Source::Package { path: source, id: "../../valuable".into(), name: "Invalid".into() };
        assert!(install(&package, &dir.join("mods"), &cache, &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()).is_err());
        assert_eq!(std::fs::read(valuable.join("keep")).unwrap(), b"kept");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod folder already in the mods folder, dropped on the window, is installed: copying it
    /// out and back would leave behind what an install does not take (its author's sources).
    #[test]
    fn a_dropped_folder_already_in_the_mods_folder_is_left_as_it_is() {
        let dir = temp_dir("in_mods");
        let mods = dir.join("mods");
        let work = mods.join("mywork");
        std::fs::create_dir_all(work.join("units")).unwrap();
        std::fs::create_dir_all(work.join("src")).unwrap();
        std::fs::write(work.join("mod.toml"), "id = \"mywork\"\nname = \"My work\"\n").unwrap();
        std::fs::write(work.join("units/unit.fbi"), "[UNITINFO]{UnitName=TEST;}").unwrap();
        std::fs::write(work.join("src/unit.bos"), b"the author's script source").unwrap();
        let source = Source::package(&work).unwrap();
        assert!(install(&source, &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()).is_err());
        assert_eq!(std::fs::read(work.join("src/unit.bos")).unwrap(), b"the author's script source");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package named like a folder of the mods folder holding another mod (the map the editor
    /// saved as "Islands") goes in beside it: the map is kept.
    #[test]
    fn a_package_never_replaces_another_mods_folder() {
        let dir = temp_dir("beside");
        let mods = dir.join("mods");
        std::fs::create_dir_all(mods.join("islands/maps")).unwrap();
        std::fs::write(mods.join("islands/mod.toml"), "# Written by the TA Reborn map editor.\nid = \"map-islands-0123456789abcdef\"\nname = \"Islands (map)\"\n").unwrap();
        std::fs::write(mods.join("islands/maps/Islands.tnt"), b"the player's map").unwrap();
        let package = dir.join("Islands");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units/unit.fbi"), "[UNITINFO]{UnitName=TEST;}").unwrap();
        let source = Source::package(&package).unwrap();
        assert_eq!(source.id(), "islands");
        let (_, _, id) = install(&source, &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::new(None), &Mutex::default()).map_err(|e| format!("{e:?}")).unwrap();
        assert_eq!(id, "islands");
        assert_eq!(std::fs::read(mods.join("islands/maps/Islands.tnt")).unwrap(), b"the player's map");
        let mut ids: Vec<String> = ta_vfs::mods::scan(&mods).0.into_iter().map(|m| m.manifest.id).collect();
        ids.sort();
        assert_eq!(ids, ["islands", "map-islands-0123456789abcdef"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn part_copied_archives_left_behind_are_swept() {
        let dir = temp_dir("imports");
        let ours = dir.join(format!(".import-{}-0.part", std::process::id()));
        let theirs = dir.join(format!(".import-{}-4.part", std::process::id().wrapping_add(1)));
        let archive = dir.join("pack.ufo");
        for file in [&ours, &theirs, &archive] { std::fs::write(file, b"bytes").unwrap(); }
        sweep_stale_imports(&dir, Duration::from_secs(600));
        assert!(theirs.is_file(), "too young: another launcher may be copying it");
        sweep_stale_imports(&dir, Duration::ZERO);
        assert!(!theirs.exists() && ours.is_file() && archive.is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dropped_manifest_reads_are_bounded() {
        let dir = temp_dir("large_manifest");
        std::fs::write(dir.join("mod.toml"), format!("id = \"oversized\"\nname = \"Too large\"\n#{}", "x".repeat(1 << 20))).unwrap();
        assert!(own_manifest(&dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_media_refresh_preserves_the_stale_cache() {
        let dir = temp_dir("stale_media");
        let path = dir.join("picture.png");
        std::fs::write(&path, b"last complete picture").unwrap();
        let failed = std::cell::Cell::new(false);
        let bytes = cached(&path, Duration::ZERO, false, &failed, |to| {
            std::fs::write(to, b"incomplete replacement").unwrap();
            Err("connection reset".into())
        }).unwrap();
        assert_eq!(bytes, b"last complete picture");
        assert!(failed.replace(false), "to be fetched again once it can be");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let bytes = cached(&path, Duration::ZERO, false, &failed, |to| {
            std::fs::write(to, b"new complete picture").map_err(|e| e.to_string())
        }).unwrap();
        assert_eq!(bytes, b"new complete picture");
        assert!(!failed.get());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_media_refresh_keeps_the_previous_cache() {
        let dir = temp_dir("oversized_refresh");
        let path = dir.join("picture.png");
        std::fs::write(&path, b"previous picture").unwrap();
        let bytes = cached(&path, Duration::ZERO, false, &Default::default(), |to| {
            std::fs::File::create(to).unwrap().set_len((16 << 20) + 1).unwrap();
            Ok(())
        }).unwrap();
        assert_eq!(bytes, b"previous picture");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn thumbnail_decode_and_texture_dimensions_are_bounded() {
        let png = |width, height| {
            let image = image::DynamicImage::new_luma8(width, height);
            let mut bytes = std::io::Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            bytes.into_inner()
        };
        assert!(thumbnail(&png(4097, 1)).is_err());
        assert!(thumbnail(&png(1, 4097)).is_err());
        let image = thumbnail(&png(2048, 32)).unwrap();
        assert!(image.size[0] <= 620 && image.size[1] <= 2000);
        let dir = temp_dir("oversized_cached_image");
        let path = dir.join("old.png");
        std::fs::File::create(&path).unwrap().set_len((16 << 20) + 1).unwrap();
        assert!(cached(&path, PICTURE_AGE, true, &Default::default(), |_| unreachable!()).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The pictures and feeds that could not be fetched while ModDB did not answer are, once,
    /// when it answers again; those missing for a reason of their own are not asked for at every
    /// answer.
    #[test]
    fn what_could_not_be_fetched_is_once_moddb_answers() {
        let mut media = Media::new();
        media.answered(false);
        media.missing = Some("cache".into());
        assert_eq!(media.due(), None, "it does not answer");
        media.answered(true);
        // (Not while the first ones are still being gone through: what is missing is not known.)
        let (tx, rx) = channel();
        media.updates = Some(rx);
        assert_eq!(media.due(), None);
        drop(tx);
        media.updates = None;
        assert_eq!(media.due(), Some("cache".into()));
        assert_eq!(media.due(), None, "once");
        media.missing = Some("cache".into());
        media.answered(true);
        assert_eq!(media.due(), None, "it answered all along: a picture its host has no more");
    }

    #[test]
    fn classic_archive_import_preserves_sources_and_failed_replacements() {
        let dir = temp_dir("archive_import");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let installed = mods.join("test.ufo");
        std::fs::write(&installed, b"original archive").unwrap();
        import_archive(&installed, &mods).unwrap();
        assert_eq!(std::fs::read(&installed).unwrap(), b"original archive");
        let source = dir.join("test.ufo");
        std::fs::write(&source, b"replacement archive").unwrap();
        import_archive(&source, &mods).unwrap();
        assert_eq!(std::fs::read(&installed).unwrap(), b"replacement archive");
        assert_eq!(std::fs::read(&source).unwrap(), b"replacement archive");
        std::fs::remove_file(&source).unwrap();
        assert!(import_archive(&source, &mods).is_err());
        assert_eq!(std::fs::read(&installed).unwrap(), b"replacement archive");
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1, "no incomplete import remains");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn classic_archives_use_the_installer_and_keep_their_original_names() {
        let dir = temp_dir("classic_worker");
        let source = dir.join("My_Map Pack.UFO");
        crate::maps::tests::write_map_archive(&source);
        let original = std::fs::read(&source).unwrap();
        let job = Source::package(&source).unwrap();
        assert!(matches!(&job, Source::Classic { id, name, .. } if id == "my_map pack" && name == "My_Map Pack"));
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(job);
        assert_eq!(wait(&mut installer, "my_map pack"), Stage::Done { units: 0, maps: 0, id: "my_map pack".into() });
        assert_eq!(std::fs::read(mods.join("My_Map Pack.UFO")).unwrap(), original);
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(ta_vfs::mods::scan(&mods).0[0].manifest.id, "my_map pack");
        assert_eq!(installer.finished, ["my_map pack"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cancelling_a_classic_copy_preserves_the_installed_archive_and_removes_staging() {
        let dir = temp_dir("classic_cancel");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let destination = mods.join("test.ufo");
        let source = dir.join("test.ufo");
        let original = vec![7; 1 << 20];
        std::fs::write(&source, &original).unwrap();
        std::fs::write(&destination, b"previous version").unwrap();
        let checks = std::cell::Cell::new(0);
        let cancelled = || {
            checks.set(checks.get() + 1);
            checks.get() >= 4 // The first two chunks have been copied.
        };
        let result = copy_archive(&source, &mods, &|_, _| {}, &cancelled);
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(std::fs::read(&destination).unwrap(), b"previous version");
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1);
        // Cancellation reported after the final progress update still prevents replacement.
        let stop = std::cell::Cell::new(false);
        let result = copy_archive(&source, &mods, &|got, total| stop.set(got == total), &|| stop.get());
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(std::fs::read(&destination).unwrap(), b"previous version");
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cancelling_a_folder_import_stops_within_a_large_asset_and_preserves_both_copies() {
        let dir = temp_dir("folder_cancel");
        let source = dir.join("incoming");
        let cache = dir.join("cache");
        let mods = dir.join("mods");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::create_dir_all(mods.join("incoming")).unwrap();
        let content = vec![7u8; 2 << 20];
        std::fs::write(source.join("units/test.fbi"), &content).unwrap();
        std::fs::write(mods.join("incoming/canary"), b"previous installed version").unwrap();
        let copied_when_cancelled = std::cell::Cell::new(0);
        let cancelled = || {
            let copied = std::fs::read_dir(cache.join("unpack")).ok().into_iter().flatten().filter_map(Result::ok)
                .filter_map(|entry| std::fs::metadata(entry.path().join("content/units/test.fbi")).ok())
                .map(|metadata| metadata.len()).max().unwrap_or(0);
            if copied > 0 { copied_when_cancelled.set(copied); true } else { false }
        };
        let result = install(&Source::package(&source).unwrap(), &mods, &cache, &|_| {}, &cancelled, &Mutex::default(), &Mutex::default());
        assert!(matches!(result, Err(Failure::Cancelled)), "cancellation is not a failed install");
        assert!((1..content.len() as u64).contains(&copied_when_cancelled.get()), "stop before copying the remainder of the asset");
        assert_eq!(std::fs::read(source.join("units/test.fbi")).unwrap(), content);
        assert_eq!(std::fs::read(mods.join("incoming/canary")).unwrap(), b"previous installed version");
        assert_eq!(std::fs::read_dir(cache.join("unpack")).unwrap().count(), 0, "private partial copies are cleaned up");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shutting_down_cancels_queued_classic_imports() {
        let dir = temp_dir("classic_shutdown");
        let source = dir.join("stopped.ufo");
        std::fs::write(&source, b"kept").unwrap();
        let mut installer = Installer::new(dir.join("mods"), dir.join("cache"));
        installer.shutdown();
        installer.start(Source::package(&source).unwrap());
        assert_eq!(wait(&mut installer, "stopped"), Stage::Cancelled);
        assert!(!dir.join("mods").join("stopped.ufo").exists());
        assert_eq!(std::fs::read(&source).unwrap(), b"kept");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn media_wakes_an_idle_ui_and_finishes_without_restarting() {
        let dir = temp_dir("media_wake");
        let entry = catalogue::MODS.iter().find(|e| !e.image.is_empty()).unwrap();
        let pictures = dir.join("pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        let ext = entry.image.rsplit('.').next().unwrap();
        image::RgbImage::new(8, 8).save(pictures.join(format!("{}.{}", entry.id, ext))).unwrap();
        let ctx = egui::Context::default();
        let (tx, rx) = channel();
        ctx.set_request_repaint_callback(move |_| { let _ = tx.send(()); });
        let mut media = Media::new();
        media.poll(&ctx); // Register before starting, then do not poll until woken.
        media.start(dir.clone(), true);
        rx.recv_timeout(crate::PATIENCE).expect("worker wakes the idle UI without mouse input");
        let until = Instant::now() + crate::PATIENCE;
        while media.updates.is_some() && Instant::now() < until {
            media.poll(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(media.pictures.contains_key(entry.id));
        assert!(media.updates.is_none(), "finished workers do not need periodic UI polling");
        media.start(dir.clone(), true);
        assert!(media.updates.is_none(), "opening the page again does not refetch everything");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod laid out as one already (its own `mod.toml`) keeps its id and what it needs, and
    /// only its content is copied out of the folder; a folder holding the launcher's own is
    /// not installed at all.
    #[test]
    fn a_dropped_mod_keeps_its_manifest() {
        let dir = temp_dir("manifest");
        let package = dir.join("My Mod v2");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units").join("a.fbi"), "[UNITINFO]\n{\n}\n").unwrap();
        std::fs::write(package.join("mod.toml"), "id = \"my_mod\"\nname = \"My Mod\"\nversion = \"2.0\"\ndepends = [\"base_units\"]\n").unwrap();
        std::fs::create_dir_all(package.join("videos")).unwrap();
        std::fs::write(package.join("videos").join("trailer.mp4"), b"not content").unwrap();
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        let source = Source::package(&package).unwrap();
        assert_eq!(source.id(), "my_mod");
        installer.start(source);
        assert_eq!(wait(&mut installer, "my_mod"), Stage::Done { units: 1, maps: 0, id: "my_mod".into() });
        let manifest: ta_vfs::mods::ModManifest = toml::from_str(&std::fs::read_to_string(mods.join("my_mod").join("mod.toml")).unwrap()).unwrap();
        assert_eq!((manifest.name.as_str(), manifest.version.as_str()), ("My Mod", "2.0"));
        assert_eq!(manifest.depends, ["base_units"]);
        assert!(!mods.join("my_mod").join("videos").exists(), "only the mod's content");
        assert!(package.join("videos").join("trailer.mp4").is_file(), "the player's folder stays as it was");
        // The folder holding the mods and the cache.
        let source = Source::package(&dir).unwrap();
        let id = source.id().to_string();
        installer.start(source);
        assert!(matches!(wait(&mut installer, &id), Stage::Failed(_)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package whose own manifest names another mod than its file's name, one installed now,
    /// is not installed over it unasked: it stops, nothing changed, for the player to be asked as
    /// for a package of that mod's id; agreed, it installs over it. (Windows' own tar makes it.)
    #[cfg(windows)]
    #[test]
    fn a_package_of_an_installed_mod_by_its_own_manifest_asks_first() {
        let Some(tar) = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("tar.exe")).filter(|p| p.is_file()) else { return };
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("own_id");
        let content = dir.join("content");
        std::fs::create_dir_all(content.join("units")).unwrap();
        std::fs::write(content.join("units").join("a.fbi"), "[UNITINFO]
{
}
").unwrap();
        std::fs::write(content.join("mod.toml"), "id = \"mymod\"
name = \"My Mod\"
version = \"1.2\"
").unwrap();
        let zip = dir.join("MyMod_v1.2.zip");
        assert!(std::process::Command::new(&tar).arg("-a").arg("-cf").arg(&zip).arg("-C").arg(&content).arg("units").arg("mod.toml").status().unwrap().success());
        let mods = dir.join("mods");
        let installed = mods.join("mymod");
        std::fs::create_dir_all(installed.join("units")).unwrap();
        std::fs::write(installed.join("mod.toml"), "id = \"mymod\"
name = \"My Mod\"
version = \"1.1\"
").unwrap();
        std::fs::write(installed.join("units").join("old.fbi"), "old").unwrap();
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.set_installed(["mymod".to_string()]);
        let source = Source::package(&zip).unwrap();
        assert_eq!(source.id(), "mymodv12", "named after the file until it is unpacked");
        installer.start(source);
        assert_eq!(wait(&mut installer, "mymodv12"), Stage::Asked);
        assert!(installed.join("units").join("old.fbi").is_file(), "nothing is replaced unasked");
        let question = installer.questions.pop().expect("asked about");
        assert!(installer.questions.is_empty() && question.damaged.is_empty());
        assert!(matches!(&question.source, Source::Package { path, id, name } if *path == zip && id == "mymod" && name == "My Mod"), "{question:?}");
        assert!(!mods.join("mymodv12").exists());
        // Asked, and agreed: it takes the installed copy's place, as a package of its id does. (As
        // it was unpacked to be asked about: not unpacked again.)
        let unpacked = question.terms.unpacked.clone().expect("kept for the answer");
        assert!(unpacked.content().join("mod.toml").is_file());
        drop(unpacked);
        std::fs::remove_file(&zip).unwrap();
        installer.start_with(question.source, question.terms);
        assert!(matches!(wait(&mut installer, "mymod"), Stage::Done { .. }));
        assert!(!installed.join("units").join("old.fbi").exists() && installed.join("units").join("a.fbi").is_file());
        drop(installer);
        // (The thread that put it in place may hold it a moment longer than it takes to say so.)
        let left = || std::fs::read_dir(dir.join("cache/unpack")).unwrap().count();
        for _ in 0..200 { if left() == 0 { break; } std::thread::sleep(Duration::from_millis(10)); }
        assert_eq!(left(), 0, "what was unpacked goes with the last who held it");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An archive named like the original game's or TA Reborn's own content (`base`, `reborn`) is
    /// refused before it is copied, saying what to do: installed, it could not be found as a mod.
    #[test]
    fn an_archive_named_like_the_games_own_content_is_refused_before_it_is_copied() {
        let dir = temp_dir("reserved_archive");
        let mods = dir.join("mods");
        for name in ["Base.ufo", "reborn.hpi"] {
            let archive = dir.join(name);
            std::fs::write(&archive, b"HAPI").unwrap();
            let source = Source::package(&archive).unwrap();
            assert!(matches!(&source, Source::Classic { .. }));
            let result = install(&source, &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
            assert!(matches!(&result, Err(Failure::Error(why)) if why.contains(source.id()) && why.contains("another name")), "{name}: {result:?}");
            assert!(std::fs::read_dir(&mods).map_or(true, |mut entries| entries.next().is_none()), "nothing is copied for {name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn launcher_review_invalid_manifests_fail_without_replacing_the_installed_mod() {
        for invalid in ["not TOML".to_string(), " ".repeat((1 << 20) + 1), "id = '../escape'\nname = 'Unsafe'".to_string()] {
            let dir = temp_dir("review_invalid_manifest");
            let source = dir.join("testmod");
            std::fs::create_dir_all(source.join("units")).unwrap();
            std::fs::write(source.join("units/a.fbi"), b"new").unwrap();
            std::fs::write(source.join("mod.toml"), &invalid).unwrap();
            let mods = dir.join("mods");
            let installed = mods.join("testmod");
            std::fs::create_dir_all(&installed).unwrap();
            std::fs::write(installed.join("mod.toml"), "id = 'testmod'\nname = 'Previous'\nversion = '1'").unwrap();
            std::fs::write(installed.join("canary"), b"previous").unwrap();
            let mut installer = Installer::new(mods.clone(), dir.join("cache"));
            let job = Source::package(&source).unwrap();
            let id = job.id().to_string();
            installer.start(job);
            assert!(matches!(wait(&mut installer, &id), Stage::Failed(_)));
            assert_eq!(std::fs::read(installed.join("canary")).unwrap(), b"previous");
            assert_eq!(std::fs::read_to_string(source.join("mod.toml")).unwrap(), invalid);
            assert_eq!(ta_vfs::mods::scan(&mods).0.len(), 1);
            drop(installer);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn planner_review_imports_legacy_content_with_a_broken_optional_manifest() {
        let dir = temp_dir("planner_review_optional_manifest");
        let source = dir.join("legacy");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::write(source.join("units/tank.fbi"), b"[UNITINFO]{UnitName=TANK;}").unwrap();
        std::fs::create_dir_all(source.join("examples")).unwrap();
        std::fs::write(source.join("examples/mod.toml"), "not TOML").unwrap();
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&source).unwrap());
        assert_eq!(wait(&mut installer, "legacy"), Stage::Done { units: 1, maps: 0, id: "legacy".into() });
        assert_eq!(std::fs::read(mods.join("legacy/units/tank.fbi")).unwrap(), b"[UNITINFO]{UnitName=TANK;}");
        assert!(!mods.join("legacy/examples").exists());
        assert_eq!(std::fs::read_to_string(source.join("examples/mod.toml")).unwrap(), "not TOML");
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_safe_dotted_and_unicode_manifest_ids_keep_their_identity() {
        let dir = temp_dir("review_manifest_id");
        let source = dir.join("download folder");
        std::fs::create_dir_all(source.join("units")).unwrap();
        std::fs::write(source.join("units/a.fbi"), b"unit").unwrap();
        std::fs::write(source.join("mod.toml"), "id = '作者.mod v2'\nname = 'My Mod'\nversion = '2'\ndepends = ['base.units']").unwrap();
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        let job = Source::package(&source).unwrap();
        assert_eq!(job.id(), "作者.mod v2");
        installer.start(job);
        assert!(matches!(wait(&mut installer, "作者.mod v2"), Stage::Done { .. }));
        let info = ta_vfs::mods::scan(&mods).0.pop().unwrap();
        assert_eq!(info.manifest.id, "作者.mod v2");
        assert_eq!(info.manifest.depends, ["base.units"]);
        assert_eq!(info.manifest.version, "2");
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_classic_archive_replaces_the_existing_id_across_extensions() {
        let dir = temp_dir("review_classic_id");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let installed = mods.join("mymod.gp3");
        std::fs::write(&installed, b"previous").unwrap();
        let source = dir.join("MyMod.UFO");
        crate::maps::tests::write_map_archive(&source);
        let bytes = std::fs::read(&source).unwrap();
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&source).unwrap());
        assert!(matches!(wait(&mut installer, "mymod"), Stage::Done { .. }));
        assert_eq!(std::fs::read(&installed).unwrap(), bytes);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        assert!(!mods.join("MyMod.UFO").exists());
        assert_eq!(ta_vfs::mods::scan(&mods).0.len(), 1);
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_classic_archive_cannot_shadow_an_installed_directory() {
        let dir = temp_dir("review_classic_directory");
        let mods = dir.join("mods");
        let installed = mods.join("mymod");
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(installed.join("mod.toml"), "id = 'mymod'\nname = 'Installed'").unwrap();
        std::fs::write(installed.join("canary"), b"previous").unwrap();
        let source = dir.join("MyMod.UFO");
        crate::maps::tests::write_map_archive(&source);
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&source).unwrap());
        assert!(matches!(wait(&mut installer, "mymod"), Stage::Failed(_)));
        assert_eq!(std::fs::read(installed.join("canary")).unwrap(), b"previous");
        assert!(!mods.join("MyMod.UFO").exists());
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_corrupt_classic_archive_cannot_replace_a_working_copy() {
        let dir = temp_dir("review_corrupt_archive");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let installed = mods.join("mymod.ufo");
        crate::maps::tests::write_map_archive(&installed);
        let before = std::fs::read(&installed).unwrap();
        let source = dir.join("mymod.ufo");
        std::fs::write(&source, b"not an archive").unwrap();
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&source).unwrap());
        assert!(matches!(wait(&mut installer, "mymod"), Stage::Failed(_)));
        assert_eq!(std::fs::read(installed).unwrap(), before);
        assert_eq!(std::fs::read(source).unwrap(), b"not an archive");
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_review_classic_archive_identity_updates_wait_for_the_running_game() {
        let dir = temp_dir("review_classic_running");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let installed = mods.join("mymod.gp3");
        crate::maps::tests::write_map_archive(&installed);
        let before = std::fs::read(&installed).unwrap();
        let source = dir.join("MyMod.UFO");
        crate::maps::tests::write_map_archive(&source);
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.set_game_running(true);
        installer.start(Source::package(&source).unwrap());
        until(&mut installer, "mymod", &Stage::Waiting);
        assert_eq!(std::fs::read(&installed).unwrap(), before);
        assert!(!mods.join("MyMod.UFO").exists());
        installer.set_game_running(false);
        assert!(matches!(wait(&mut installer, "mymod"), Stage::Done { .. }));
        assert_eq!(ta_vfs::mods::scan(&mods).0.len(), 1);
        drop(installer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A cancel that comes while the package is being unpacked is honoured: nothing is installed,
    /// and nothing is left in the cache.
    #[test]
    fn a_cancel_while_unpacking_installs_nothing() {
        let dir = temp_dir("cancel_unpacking");
        let package = dir.join("Late");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units").join("a.fbi"), "[UNITINFO]
{
}
").unwrap();
        let (mods, cache) = (dir.join("mods"), dir.join("cache"));
        // (Not cancelled when it starts; cancelled by the time it is unpacked.)
        let asked = std::cell::Cell::new(0);
        let cancelled = || {
            asked.set(asked.get() + 1);
            asked.get() > 1
        };
        let result = install(&Source::package(&package).unwrap(), &mods, &cache, &|_| {}, &cancelled, &Mutex::new(None), &Mutex::default());
        assert!(matches!(result, Err(Failure::Cancelled)));
        assert!(!mods.join("late").exists(), "nothing installed");
        assert!(!cache.join("unpack").join("late").exists(), "nothing left in the cache");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package asked for under an id no mod may take (one named after its file by an older
    /// launcher: `base`, or more than 64 letters) is installed as its own manifest names it: the
    /// id asked is checked only where nothing replaces it, and then refused before anything
    /// changes.
    #[test]
    fn a_packages_own_manifest_names_it_whatever_it_was_asked_as() {
        let dir = temp_dir("own_names_it");
        let package = dir.join("base");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units/a.fbi"), b"[UNITINFO]{UnitName=A;}").unwrap();
        std::fs::write(package.join("mod.toml"), "id = \"own-id\"\nname = \"Own\"\n").unwrap();
        let mods = dir.join("mods");
        for asked in ["base".to_string(), "x".repeat(70)] {
            let source = Source::Package { path: package.clone(), id: asked.clone(), name: "base".into() };
            let result = install(&source, &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
            assert!(matches!(&result, Ok((1, 0, id)) if id == "own-id"), "{asked}: {result:?}");
        }
        std::fs::remove_file(package.join("mod.toml")).unwrap();
        let source = Source::Package { path: package.clone(), id: "base".into(), name: "base".into() };
        let result = install(&source, &dir.join("mods2"), &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(&result, Err(Failure::Error(why)) if why.contains("another name")), "{result:?}");
        assert!(!dir.join("mods2").exists() || ta_vfs::mods::scan(&dir.join("mods2")).0.is_empty(), "nothing installed");
        // (Named as the launcher names it now: a mod of its own.)
        let source = Source::package(&package).unwrap();
        assert_eq!(source.id(), "base-mod");
        let result = install(&source, &dir.join("mods2"), &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(&result, Ok((1, 0, id)) if id == "base-mod"), "{result:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A dropped folder naming a file in another case than the disk's, in a folder of TA's kept
    /// whole (`font = "Fonts/hud.ttf"` for `fonts/hud.ttf`), installs: it was copied twice, and
    /// the second copy failed. One that brings only an interface theme installs too.
    #[test]
    fn a_dropped_folder_naming_its_files_in_any_case_or_only_theming_installs() {
        let dir = temp_dir("dropped_case");
        let package = dir.join("Cased");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::create_dir_all(package.join("fonts")).unwrap();
        std::fs::write(package.join("units/a.fbi"), b"[UNITINFO]{UnitName=A;}").unwrap();
        std::fs::write(package.join("fonts/hud.ttf"), b"ttf").unwrap();
        std::fs::write(package.join("mod.toml"), "id = \"cased\"\nname = \"Cased\"\n[theme]\nfont = \"Fonts/hud.ttf\"\n").unwrap();
        let mods = dir.join("mods");
        let result = install(&Source::package(&package).unwrap(), &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(&result, Ok((1, 0, id)) if id == "cased"), "{result:?}");
        assert!(mods.join("cased/fonts/hud.ttf").is_file());
        let themed = dir.join("Blue HUD");
        std::fs::create_dir_all(themed.join("media/hud")).unwrap();
        std::fs::write(themed.join("media/hud/panel.png"), b"png").unwrap();
        std::fs::write(themed.join("mod.toml"), "id = \"blue-hud\"\nname = \"Blue HUD\"\n[theme]\naccent = \"#5ab4ff\"\npanel_texture = \"media/hud/panel.png\"\n").unwrap();
        let result = install(&Source::package(&themed).unwrap(), &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(&result, Ok((0, 0, id)) if id == "blue-hud"), "{result:?}");
        let installed = ta_vfs::mods::read_mod(&mods.join("blue-hud")).unwrap().unwrap();
        assert_eq!(installed.manifest.theme.colour("arm", "accent"), Some("#5ab4ff"));
        assert!(mods.join("blue-hud/media/hud/panel.png").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A catalogue install is named by the catalogue (its id, name, version, pitch, team and
    /// page), and keeps the rest of its package's own manifest: what it needs and loads after, what
    /// it must not be on with, the TA Reborn it plays in, the archives it replaces, and the keys
    /// and comments this TA Reborn does not know.
    #[test]
    fn a_catalogue_install_keeps_its_packages_guards() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("catalogue_guards");
        let manifest = b"# The package's own.\nid = \"taesc\"\nname = \"Escalation\"\nversion = \"9.4\"\ndepends = [\"core-units\"]\nload_after = [\"maps\"]\nconflicts = [\"old-navy\"]\nrequires_reborn = \"1.0.7\"\nreplaces = [\"btdata.ccx\"]\nfuture_key = \"kept\"\n";
        let files: [(&str, &[u8]); 2] = [("units/TEST.FBI", b"[UNITINFO]{UnitName=TEST;}"), ("mod.toml", manifest)];
        let bytes = ta_vfs::test_archive::zip(&files);
        let entry = website_entry(catalogue::File { download: catalogue::Download::ManualOnly, ..pinned_file(&bytes) });
        let source = dir.join("test.zip");
        std::fs::write(&source, &bytes).unwrap();
        let mods = dir.join("mods");
        let result = install(&Source::Catalogue(entry, Some(source)), &mods, &dir.join("cache"), &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert!(matches!(&result, Ok((1, 0, id)) if id == "verifiedtest"), "{result:?}");
        let installed = ta_vfs::mods::read_mod(&mods.join("verifiedtest")).unwrap().unwrap().manifest;
        assert_eq!((installed.id.as_str(), installed.name.as_str(), installed.version.as_str(), installed.source.as_str()), ("verifiedtest", "Verified test", "test", "https://example.invalid/mod"));
        assert_eq!((installed.depends.as_slice(), installed.load_after.as_slice(), installed.conflicts.as_slice()), (["core-units".to_string()].as_slice(), ["maps".to_string()].as_slice(), ["old-navy".to_string()].as_slice()));
        assert_eq!((installed.requires_reborn.as_str(), installed.replaces.as_slice()), ("1.0.7", ["btdata.ccx".to_string()].as_slice()));
        let text = std::fs::read_to_string(mods.join("verifiedtest/mod.toml")).unwrap();
        assert!(text.contains("# The package's own.") && text.contains("future_key = \"kept\""), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package's manifest that does not read is said as that, where the package has it.
    #[test]
    fn a_packages_manifest_that_does_not_read_is_said_to() {
        let said = package_error(&ta_vfs::package::PackageError::Manifest { path: "My Mod/mod.toml".into(), message: "expected `=`\n".into() });
        assert_eq!(said, "The manifest My Mod/mod.toml does not read: expected `=`");
    }

    /// Cancelling an install before it starts leaves it as if never asked for (no failure).
    #[test]
    fn a_cancelled_install_is_no_failure() {
        let dir = temp_dir("cancel");
        let package = dir.join("Slow");
        std::fs::create_dir_all(package.join("units")).unwrap();
        std::fs::write(package.join("units").join("a.fbi"), "[UNITINFO]\n{\n}\n").unwrap();
        let mut installer = Installer::new(dir.join("mods"), dir.join("cache"));
        // (The worker takes the second job only once the first is through.)
        installer.start(Source::package(&package).unwrap());
        let second = dir.join("Second");
        std::fs::create_dir_all(second.join("units")).unwrap();
        std::fs::write(second.join("units").join("b.fbi"), "[UNITINFO]\n{\n}\n").unwrap();
        installer.start(Source::package(&second).unwrap());
        installer.cancel("second");
        wait(&mut installer, "slow");
        assert_eq!(wait(&mut installer, "second"), Stage::Cancelled);
        assert!(!dir.join("mods").join("second").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two installs asked for and both cancelled: the one that waited for its turn is off at once,
    /// not when the first has let go; asked for again it installs, whatever is left of the first ask.
    #[test]
    fn a_queued_install_cancelled_is_off_at_once_and_can_be_asked_for_again() {
        let dir = temp_dir("cancel_queued");
        let package = |name: &str, units: usize| {
            let folder = dir.join(name);
            std::fs::create_dir_all(folder.join("units")).unwrap();
            for n in 0..units { std::fs::write(folder.join(format!("units/{name}{n}.fbi")), "[UNITINFO]{UnitName=A;}").unwrap(); }
            Source::package(&folder).unwrap()
        };
        let (first, second) = (package("first", 300), package("second", 1));
        let mut installer = Installer::new(dir.join("mods"), dir.join("cache"));
        // (Held up as it goes in, so that the second waits for as long as it takes to look.)
        let gate = installer.gate.clone();
        let held = gate.swap(true).unwrap();
        installer.start(first);
        installer.start(second.clone());
        installer.cancel("first");
        installer.cancel("second");
        assert_eq!(installer.stages["second"], Stage::Cancelled, "at once, nothing said of the first yet");
        assert!(!installer.at_work_on("second"));
        installer.start(second.clone());
        assert_eq!(installer.stages["second"], Stage::Queued);
        drop(held);
        assert_eq!(wait(&mut installer, "first"), Stage::Cancelled);
        assert!(matches!(wait(&mut installer, "second"), Stage::Done { units: 1, .. }), "{:?}", installer.stages);
        assert!(!dir.join("mods/first").exists() && dir.join("mods/second/units/second0.fbi").is_file());
        assert_eq!(installer.finished, ["second"]);
        drop(installer);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package with several mods in it, each in a folder with a manifest of its own, brings them
    /// all; one of them that is installed already is asked about by itself, and what else is in the
    /// package is told.
    #[test]
    fn a_package_of_several_mods_brings_them_all() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("several");
        let manifest = |id: &str, name: &str| format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"2\"\n");
        let (one, two, three) = (manifest("one", "One"), manifest("two", "Two"), manifest("three", "Three"));
        let fbi: &[u8] = b"[UNITINFO]{UnitName=A;}";
        let zip = dir.join("Three Mods.zip");
        std::fs::write(&zip, ta_vfs::test_archive::zip(&[("One/mod.toml", one.as_bytes()), ("One/units/a.fbi", fbi), ("Two/mod.toml", two.as_bytes()), ("Two/units/b.fbi", fbi), ("Two/units/c.fbi", fbi),
            ("Three/mod.toml", three.as_bytes()), ("Three/units/d.fbi", fbi)])).unwrap();
        let mods = dir.join("mods");
        std::fs::create_dir_all(mods.join("three/units")).unwrap();
        std::fs::write(mods.join("three/mod.toml"), "id = \"three\"\nname = \"Three\"\nversion = \"1\"\n").unwrap();
        std::fs::write(mods.join("three/units/old.fbi"), fbi).unwrap();
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.set_installed(["three".to_string()]);
        installer.start(Source::package(&zip).unwrap());
        let done = wait(&mut installer, "threemods");
        let Stage::Done { units: 3, maps: 0, id } = done else { panic!("{done:?}") };
        assert!(mods.join("one/units/a.fbi").is_file() && mods.join("two/units/c.fbi").is_file());
        let brought = installer.brought.remove("threemods").unwrap();
        assert!(!brought.replaced);
        let mut all: Vec<String> = brought.with.iter().map(|(id, _)| id.clone()).chain([id]).collect();
        all.sort();
        assert_eq!(all, ["one", "two"]);
        assert!(mods.join("three/units/old.fbi").is_file(), "not replaced unasked");
        let question = installer.questions.pop().unwrap();
        assert!(installer.questions.is_empty());
        assert_eq!((question.id(), question.terms.alone), ("three", true));
        // Agreed: that one alone.
        std::fs::remove_dir_all(mods.join("one")).unwrap();
        installer.start_with(question.source, question.terms);
        assert_eq!(wait(&mut installer, "three"), Stage::Done { units: 1, maps: 0, id: "three".into() });
        assert!(mods.join("three/units/d.fbi").is_file() && !mods.join("three/units/old.fbi").exists());
        assert!(!mods.join("one").exists(), "the others are not installed again");
        let brought = installer.brought.remove("three").unwrap();
        assert!(brought.replaced && brought.with.is_empty() && brought.extras.is_empty(), "{brought:?}");
        drop(installer);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package of three mods, `one` of them installed already where it `updates`, made ready.
    fn three_made_ready(dir: &Path, updates: bool) -> Prepared {
        let manifest = |id: &str, name: &str| format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"2\"\n");
        let (one, two, three) = (manifest("one", "One"), manifest("two", "Two"), manifest("three", "Three"));
        let fbi: &[u8] = b"[UNITINFO]{UnitName=A;}";
        let zip = dir.join("Three Mods.zip");
        std::fs::write(&zip, ta_vfs::test_archive::zip(&[("One/mod.toml", one.as_bytes()), ("One/units/a.fbi", fbi), ("Two/mod.toml", two.as_bytes()), ("Two/units/b.fbi", fbi), ("Two/units/c.fbi", fbi),
            ("Three/mod.toml", three.as_bytes()), ("Three/units/d.fbi", fbi)])).unwrap();
        let (mods, cache) = (dir.join("mods"), dir.join("cache"));
        if updates {
            std::fs::create_dir_all(mods.join("one/units")).unwrap();
            std::fs::write(mods.join("one/mod.toml"), "id = \"one\"\nname = \"One\"\nversion = \"1\"\n").unwrap();
            std::fs::write(mods.join("one/units/old.fbi"), fbi).unwrap();
        }
        let source = Source::Package { path: zip, id: "one".into(), name: "One".into() };
        let prepared = prepare(&source, &Terms::default(), &Work { mods_dir: &mods, cache: &cache, send: &|_| {}, cancelled: &|| false, running: &Mutex::default(), installed: &Mutex::default() })
            .unwrap_or_else(|failure| panic!("{failure:?}"));
        assert_eq!((prepared.ready.len(), prepared.brought.replaced), (3, updates));
        prepared
    }

    /// One of a package's mods that does not go in holds none of the others up: they are in, and
    /// told of, and it is told among what was left out. Without the one asked for nothing goes in.
    #[test]
    fn a_mod_of_a_package_that_does_not_go_in_leaves_the_others_in() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("two_of_three");
        let mods = dir.join("mods");
        let mut prepared = three_made_ready(&dir, false);
        let (first, second) = (prepared.ready[0].id.clone(), prepared.ready[1].id.clone());
        let left_out = prepared.ready[1].name.clone();
        let units: usize = prepared.ready.iter().filter(|ready| ready.id != second).map(|ready| ready.units).sum();
        // (Its version is taken away before it goes in.)
        std::fs::remove_dir_all(mods.join(format!(".{second}.installing"))).unwrap();
        prepared.put_in_place(&Gate::default(), &|| false).unwrap_or_else(|failure| panic!("{failure:?}"));
        assert!(prepared.ready.is_empty() && prepared.id == first);
        assert_eq!(["one", "two", "three"].map(|id| mods.join(id).is_dir()), ["one", "two", "three"].map(|id| id != second));
        assert_eq!((prepared.units, prepared.brought.with.len(), prepared.brought.extras), (units, 1, vec![left_out]));
        std::fs::remove_dir_all(dir).unwrap();
        // The one asked for.
        let dir = temp_dir("none_of_three");
        let mods = dir.join("mods");
        let mut prepared = three_made_ready(&dir, false);
        std::fs::remove_dir_all(mods.join(format!(".{}.installing", prepared.ready[0].id))).unwrap();
        assert!(matches!(prepared.put_in_place(&Gate::default(), &|| false), Err(Failure::Error(_))));
        assert!(["one", "two", "three"].iter().all(|id| !mods.join(id).exists()), "nothing is in unsaid");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A package whose mod is an update that waits for the game to close has its others wait with
    /// it: none is in unsaid, and cancelled, none is in at all.
    #[test]
    fn a_packages_mods_wait_for_the_game_together() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        for cancelled in [false, true] {
            let dir = temp_dir(if cancelled { "three_cancelled" } else { "three_wait" });
            let mods = dir.join("mods");
            let mut prepared = three_made_ready(&dir, true);
            let gate = Gate::default();
            gate.set_game(true);
            prepared.put_in_place(&gate, &|| false).unwrap_or_else(|failure| panic!("{failure:?}"));
            assert_eq!(prepared.ready.len(), 3);
            assert!(mods.join("one/units/old.fbi").is_file() && !mods.join("two").exists() && !mods.join("three").exists(), "all wait");
            gate.set_game(false);
            let put = prepared.put_in_place_after_the_game(&gate, &|| cancelled);
            assert_eq!(matches!(put, Err(Failure::Cancelled)), cancelled);
            assert_eq!([mods.join("one/units/a.fbi").is_file(), mods.join("two").exists(), mods.join("three").exists()], [!cancelled; 3]);
            if !cancelled { assert_eq!((prepared.units, prepared.maps, prepared.brought.with.len()), (4, 0, 2)); }
            drop(prepared);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A package with an archive in it that does not read stops before anything is installed, for
    /// the player to be told: without it the mod may lack its units. Installed as it is, what was
    /// left out is told; so is what a package holds that is no mod's.
    #[test]
    fn a_damaged_package_is_asked_about() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let dir = temp_dir("damaged");
        ta_vfs::test_archive::write(&dir.join("maps.ufo"), &[("maps/moon.tnt", b"map"), ("maps/moon.ota", b"[GlobalHeader]{}")]);
        let whole = std::fs::read(dir.join("maps.ufo")).unwrap();
        let mut cut = b"HAPI".to_vec();
        cut.extend_from_slice(&[7; 400]);
        let zip = dir.join("Damaged Main.zip");
        std::fs::write(&zip, ta_vfs::test_archive::zip(&[("main.ufo", &cut), ("maps.ufo", &whole)])).unwrap();
        let mods = dir.join("mods");
        let mut installer = Installer::new(mods.clone(), dir.join("cache"));
        installer.start(Source::package(&zip).unwrap());
        assert_eq!(wait(&mut installer, "damagedmain"), Stage::Asked);
        assert!(!mods.join("damagedmain").exists(), "nothing installed unasked");
        let question = installer.questions.pop().unwrap();
        assert_eq!(question.damaged, ["main.ufo"]);
        installer.start_with(question.source, Terms { as_it_is: true, ..question.terms });
        assert!(matches!(wait(&mut installer, "damagedmain"), Stage::Done { .. }));
        assert!(mods.join("damagedmain/maps.ufo").is_file() && !mods.join("damagedmain/main.ufo").exists());
        assert_eq!(installer.brought["damagedmain"].damaged, ["main.ufo"]);
        drop(installer);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod game_folder_tests {
    use super::*;

    /// A mod its own installer put in the original game's folder is added as a mod of its own:
    /// its archive in the mod's folder (linked: the same file), the game's folder left as it is,
    /// the folders of its own in its manifest, and the catalogue's name, team and page for a mod
    /// the catalogue has (which release it is, no one can say).
    #[test]
    fn a_mod_in_the_game_folder_is_added_with_its_files_left_there() {
        let dir = std::env::temp_dir().join(format!("ta_game_folder_install_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("game");
        ta_vfs::test_archive::write(&game.join("totala1.hpi"), &[("units/armcom.fbi", b"base")]);
        ta_vfs::test_archive::write(&game.join("mayhem.gp3"), &[("units/armcom.fbi", b"mayhem"), ("guim/armcom1.gui", b"mayhem"), ("weaponm/weapons.tdf", b"mayhem")]);
        let found = ta_vfs::mods::game_folder_mods(&game);
        assert_eq!(found.len(), 1, "TA's own archive is no mod's");
        let (mods, cache) = (dir.join("mods"), dir.join("cache"));
        let result = install(&Source::GameFolder(found[0].clone()), &mods, &cache, &|_| {}, &|| false, &Mutex::default(), &Mutex::default());
        assert_eq!(result.unwrap(), (1, 0, "totalmayhem".to_string()));
        let installed = ta_vfs::mods::read_mod(&mods.join("totalmayhem")).unwrap().unwrap();
        assert_eq!((installed.manifest.name.as_str(), installed.manifest.version.as_str()), ("Total Mayhem", ""));
        assert_eq!(installed.manifest.source, "https://mayhem.tauniverse.com/totalm.htm");
        assert_eq!(installed.manifest.rename, BTreeMap::from([("guim".to_string(), "guis".to_string()), ("weaponm".to_string(), "weapons".to_string())]));
        assert!(game.join("mayhem.gp3").is_file(), "the game's folder is left as it is");
        assert_eq!(std::fs::read(mods.join("totalmayhem").join("mayhem.gp3")).unwrap(), std::fs::read(game.join("mayhem.gp3")).unwrap());
        // Played, it is the mod: its menus and weapons where TA reads them.
        let mounted = ta_vfs::mods::mount(Some(&game), None, &[&installed], &|m| m.manifest.id.clone());
        assert_eq!(mounted.vfs.read("guis/armcom1.gui").unwrap(), b"mayhem");
        assert_eq!(mounted.vfs.read("units/armcom.fbi").unwrap(), b"mayhem");
        // One that has gone from the game's folder meanwhile is not installed.
        std::fs::remove_file(game.join("mayhem.gp3")).unwrap();
        assert!(install(&Source::GameFolder(found[0].clone()), &dir.join("mods2"), &cache, &|_| {}, &|| false, &Mutex::default(), &Mutex::default()).is_err());
        assert!(!dir.join("mods2").join("totalmayhem").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
