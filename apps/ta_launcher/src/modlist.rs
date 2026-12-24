//! Mod discovery across the launcher's mod folders and editing of the enabled list
//! (`config.mods.enabled`, in load order: later entries win).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ta_config::InstalledDownload;
use ta_ui::i18n::{t, tf};
use ta_vfs::mods::{self, ModError, ModInfo, ModKind};

pub use ta_config::{ModPlace as Place, ModPlaces as Places};
pub use ta_vfs::mods::{APP_FOLDER_LABEL, BUNDLED_FOLDER_LABEL, EXTRA_FOLDER_LABEL};

/// A folder scanned for mods.
#[derive(Clone, Debug)]
pub struct ModFolder {
    /// Short label shown in the UI.
    pub label: &'static str,
    pub path: PathBuf,
    pub exists: bool,
}

/// A mod found in one of the folders.
#[derive(Clone, Debug)]
pub struct ModEntry {
    pub info: ModInfo,
    /// Index into [`ModList::folders`].
    pub folder: usize,
    /// It gives a battle nothing (`ta_vfs::mods::gives_battle_nothing`: translations, a menu
    /// theme...): no saved game or replay needs it ([`crate::battles::mod_check`]).
    pub gives_battle_nothing: bool,
    /// It brings computer players and nothing else of a battle's
    /// (`ta_vfs::mods::brings_only_computer_players`): the library's COMPUTER PLAYER kind.
    pub computer_players_only: bool,
    /// It counts only in a battle that seats one of its computer players
    /// (`ta_vfs::mods::counts_only_where_seated`): a saved game or replay that does not name it
    /// did not seat one, and needs it no more than one it gives nothing ([`crate::battles::mod_check`]).
    pub counts_only_where_seated: bool,
    /// Whether each of its computer players' modules (`[[computer_player]]`, in order) was among
    /// its files as the game mounts them when it was scanned (`ta_vfs::mods::computer_player_modules`):
    /// the game offers none whose module is not.
    pub modules_found: Vec<bool>,
}

impl ModEntry {
    pub fn id(&self) -> &str {
        &self.info.manifest.id
    }

    pub fn is_archive(&self) -> bool {
        self.info.kind == ModKind::Archive
    }
}

/// Result of resolving the enabled list for the current scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Mod ids in the order the game will mount them.
    Ok(Vec<String>),
    Err(String),
}

/// What keeps the load order from resolving, as its quick fixes need it (by the mods' ids;
/// [`Resolution::Err`] says it in words).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// These mods are on and found in none of the folders: all of them, in the load order (or one
    /// whose manifest does not read, where no other is missing).
    Gone(Vec<String>),
    /// `module` needs `dependency`, which is off (or installed nowhere).
    Dependency { module: String, dependency: String },
    /// `module` cannot be on with `other`, which is on.
    Conflict { module: String, other: String },
    /// `module` needs a newer TA Reborn than this.
    Newer { module: String },
    /// Anything else (dependencies in a circle...).
    Other,
}

impl Blocker {
    fn of(e: &ModError) -> Blocker {
        match e {
            ModError::MissingDependency { module, dependency } => Blocker::Dependency { module: module.clone(), dependency: dependency.clone() },
            ModError::Conflict { module, other } => Blocker::Conflict { module: module.clone(), other: other.clone() },
            ModError::NeedsNewer { module, .. } => Blocker::Newer { module: module.clone() },
            _ => Blocker::Other,
        }
    }
}

/// The mods found on disk plus the resolved load order of the enabled ones.
#[derive(Debug)]
pub struct ModList {
    pub folders: Vec<ModFolder>,
    pub mods: Vec<ModEntry>,
    /// Manifest errors and duplicate ids from the last scan, ready for display.
    pub problems: Vec<String>,
    /// Mods' downloads (.zip, .7z, .rar) left at the top of a mods folder (by the folder's index):
    /// the game reads none of them as they are, so they are said to be there, to install.
    pub packages: Vec<(usize, PathBuf)>,
    /// The versions updates set aside, to roll back to (`ta_vfs::package::previous_version`), by
    /// the mod's id: each its version as its manifest says (empty where it says none).
    pub previous: std::collections::BTreeMap<String, String>,
    /// The scan's manifests that do not read, as found (a mod "not installed" may be one).
    broken: Vec<ModError>,
    /// The mods on last found in the extra folder, by id, with their names
    /// (`ta_config::Mods::in_extra`): one found nowhere now is told by its name.
    in_extra: BTreeMap<String, String>,
    pub resolution: Resolution,
    /// What keeps [`Self::resolution`] from resolving, where it does not.
    pub blocker: Option<Blocker>,
    /// The enabled list [`Self::resolution`] was computed for, and in which of the interface's
    /// languages (its problem is told in it: [`ta_ui::i18n::generation`]).
    resolved_for: Vec<String>,
    resolved_in: u32,
    /// Resolved since [`Self::resolved_anew`] was last asked.
    anew: bool,
    /// The mods' downloads installed from where they lie in a mods folder
    /// (`ta_config::Mods::downloads`).
    downloads: Vec<InstalledDownload>,
    /// Which look through the folders this is: no two are the same one.
    pub look: u64,
}

/// The folders to scan: next to the launcher, in the user's config folder, and the optional
/// extra folder from the config. Duplicates (e.g. an extra folder equal to another) are dropped.
pub fn mod_folders(app_dir: Option<&Path>, user_config_dir: &Path, extra: Option<&Path>) -> Vec<ModFolder> {
    mods::standard_folders(app_dir, user_config_dir, extra)
        .into_iter()
        .map(|f| ModFolder { label: f.label, exists: f.path.is_dir(), path: f.path })
        .collect()
}

/// Whether a folder chosen as the extra mods folder holds mods, or nothing yet: of the folders
/// in it, no more are something else than are mods (a manifest, TA's archives or one of TA's data
/// folders at their top). A folder of other things (a library of games, a drive) made every
/// folder in it a mod, each one removable, and all of them walked at every look through the mods.
pub fn holds_mods(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return true };
    let (mut mods, mut others) = (0usize, 0usize);
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') { continue; }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => if holds_mod(&path) { mods += 1 } else { others += 1 },
            Ok(kind) if kind.is_file() && ta_vfs::is_archive_name(&path) => mods += 1,
            _ => {}
        }
    }
    others <= mods
}

/// Whether a folder is a mod: its manifest, a TA archive or one of the game's data folders at its
/// top, or a folder of its own standing in for one (`unitse` for `units`, as the mods' discovery
/// reads them).
fn holds_mod(dir: &Path) -> bool {
    if std::fs::symlink_metadata(mods::manifest_path(dir)).is_ok() { return true; }
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => ta_vfs::package::game_folder(&name) || ta_vfs::package::renamed_data_folder(&entry.path()),
            Ok(kind) if kind.is_file() => ta_vfs::is_archive_name(&entry.path()),
            _ => false,
        }
    })
}

/// A mod's problem in the player's words (and language): `name` names a mod by its id (`None`
/// when it is installed nowhere), and `broken` holds the scan's problems (a manifest that does
/// not read tells why a mod is not found).
fn problem_words(e: &ModError, broken: &[ModError], name: &dyn Fn(&str) -> Option<String>) -> String {
    let named = |id: &str| name(id).unwrap_or_else(|| id.to_string());
    match e {
        ModError::Missing(id) => match mods::broken_manifest(id, broken) {
            Some(ModError::Manifest { path, message }) => tf("{name} is on, but its manifest {file} does not read: {error}", &[("name", &named(id)), ("file", &mods::shown_path(path)), ("error", &mods::error_line(message))]),
            _ => tf("{name} is on, but it is not installed", &[("name", &named(id))]),
        },
        // (One installed nowhere has nothing to turn on: it is to be installed, or the mod off.)
        ModError::MissingDependency { module, dependency } => match name(dependency) {
            Some(other) => tf("{name} needs {other}, which is not on", &[("name", &named(module)), ("other", &other)]),
            None => {
                let other = crate::catalogue::get(dependency).map_or_else(|| dependency.clone(), |entry| entry.name.to_string());
                tf("{name} needs {other}, which is not installed", &[("name", &named(module)), ("other", &other)])
            }
        },
        ModError::Cycle(ids) => tf("These mods each need another loaded before them: {mods}", &[("mods", ids)]),
        ModError::Depth(ids) => tf("These mods need one another more than 64 deep: {mods}", &[("mods", ids)]),
        ModError::Unreadable { id, message } => tf("{name} could not be read: {error}", &[("name", &named(id)), ("error", message)]),
        ModError::Manifest { path, message } => tf("The manifest {file} does not read: {error}", &[("file", &mods::shown_path(path)), ("error", &message.trim())]),
        ModError::Duplicate { id, path } => tf("Two mods in one folder are called {id}: {ignored} is left out", &[("id", id), ("ignored", &path.display())]),
        ModError::Conflict { module, other } => tf("{name} cannot be on with {other}: turn one of them off", &[("name", &named(module)), ("other", &named(other))]),
        ModError::NeedsNewer { module, version } => tf("{name} needs TA Reborn {version} or later: update TA Reborn, or turn the mod off", &[("name", &named(module)), ("version", version)]),
    }
}

impl ModList {
    /// Scans `folders` (earlier folders win when two mods share an id).
    pub fn scan(folders: Vec<ModFolder>, enabled: &[String]) -> ModList {
        ModList::scan_for(folders, &ta_config::Mods { enabled: enabled.to_vec(), ..Default::default() })
    }

    /// [`ModList::scan`] for the settings `kept`: with the names of the mods on that were last in
    /// the extra folder (away, they are told by name), and the downloads installed from where they
    /// lie, which are nothing to tell of.
    pub fn scan_for(folders: Vec<ModFolder>, kept: &ta_config::Mods) -> ModList {
        static LOOKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mut mods: Vec<ModEntry> = Vec::new();
        let mut problems = Vec::new();
        let mut broken = Vec::new();
        for (index, folder) in folders.iter().enumerate() {
            if !folder.exists {
                continue;
            }
            let (found, errors) = mods::scan(&folder.path);
            // (The mods by their ids: their names are not known yet.)
            problems.extend(errors.iter().map(|e| problem_words(e, &[], &|id| Some(id.to_string()))));
            broken.extend(errors);
            for info in found {
                if let Some(first) = mods.iter().find(|m| m.info.manifest.id == info.manifest.id) {
                    problems.push(tf(
                        "Two mods are called {id}: {used} is used, {ignored} left out",
                        &[("id", &info.manifest.id), ("used", &first.info.path.display()), ("ignored", &info.path.display())],
                    ));
                    continue;
                }
                let modules_found = ta_vfs::mods::computer_player_modules(&info);
                mods.push(ModEntry {
                    gives_battle_nothing: ta_vfs::mods::gives_battle_nothing(&info),
                    computer_players_only: ta_vfs::mods::brings_only_computer_players(&info),
                    counts_only_where_seated: ta_vfs::mods::counts_only_where_seated(&info),
                    modules_found,
                    info,
                    folder: index,
                });
            }
        }
        // (Their names in the language in use, where their own files translate them.)
        crate::mod_words::learn(&mods.iter().map(|m| &m.info).collect::<Vec<_>>());
        mods.sort_by_cached_key(|m| ta_ui::i18n::sort_key(crate::supcom::mod_name(&m.info.manifest)));
        // (A download put in a mods folder as it came: not a mod until it is installed.)
        let mut packages = Vec::new();
        for (index, folder) in folders.iter().enumerate().filter(|(_, folder)| folder.exists) {
            let mut found: Vec<PathBuf> = std::fs::read_dir(&folder.path).into_iter().flatten().flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()) && !entry.file_name().to_string_lossy().starts_with('.'))
                .map(|entry| entry.path())
                .filter(|path| path.extension().and_then(|e| e.to_str()).is_some_and(|e| ta_vfs::PACKAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())))
                .collect();
            found.sort();
            // (One installed from here is done with, for as long as a mod it brought is there.)
            found.retain(|path| !kept.downloads.iter().any(|done| done.path == *path && done.mods.iter().any(|id| mods.iter().any(|m| m.id() == id)) && done.still_there()));
            for path in found {
                let file = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                problems.push(tf("{file} is a mod's download, not a mod: install it to play it (MOD FOLDERS… lists it, with INSTALL)", &[("file", &file)]));
                packages.push((index, path));
            }
        }
        // (What updates set aside beside the folder mods, to roll back to.)
        let previous = mods.iter().filter(|m| m.info.kind == ModKind::Directory)
            .filter_map(|m| ta_vfs::package::previous_version(&folders[m.folder].path, m.id()).map(|(_, version)| (m.id().to_string(), version)))
            .collect();
        let mut list = ModList { folders, mods, problems, packages, previous, broken, in_extra: kept.in_extra.clone(), resolution: Resolution::Ok(Vec::new()), blocker: None, resolved_for: Vec::new(), resolved_in: 0, anew: false,
            downloads: kept.downloads.clone(), look: LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) };
        list.resolve(&kept.enabled);
        list
    }

    pub fn get(&self, id: &str) -> Option<&ModEntry> {
        self.mods.iter().find(|m| m.id() == id)
    }

    /// The name of the mod `id`, found or not: its own (a Supreme Commander import's in this
    /// language), else the one it had when it was last found in the extra folder, else the
    /// catalogue's, else its id.
    pub fn name(&self, id: &str) -> String {
        match self.get(id) {
            Some(entry) => crate::supcom::mod_name(&entry.info.manifest).to_string(),
            None => self.in_extra.get(id).cloned().or_else(|| crate::catalogue::get(id).map(|entry| entry.name.to_string())).unwrap_or_else(|| id.to_string()),
        }
    }

    /// The extra folder, where it is set and not there: its drive unplugged, its share out of
    /// reach, or the folder moved.
    pub fn extra_away(&self) -> Option<&Path> {
        self.folders.iter().find(|folder| folder.label == EXTRA_FOLDER_LABEL && !folder.exists).map(|folder| folder.path.as_path())
    }

    /// Which mods on are the extra folder's, by id, with their names, as `ta_config::Mods::in_extra`
    /// keeps them: those found in it now, and those known to have been in it that are found nowhere.
    /// The folder away, all that is known; none set, none.
    pub fn in_extra(&mut self) -> &BTreeMap<String, String> {
        match self.folders.iter().position(|folder| folder.label == EXTRA_FOLDER_LABEL) {
            None => self.in_extra.clear(),
            Some(extra) if self.folders[extra].exists => {
                let known = std::mem::take(&mut self.in_extra);
                self.in_extra = self.resolved_for.iter().filter_map(|id| match self.get(id) {
                    Some(entry) => (entry.folder == extra).then(|| (id.clone(), self.name(id))),
                    None => known.get(id).map(|name| (id.clone(), name.clone())),
                }).collect();
            }
            Some(_) => {}
        }
        &self.in_extra
    }

    /// Whether the load order was resolved again since this was last asked (another scan, other
    /// mods on).
    pub fn resolved_anew(&mut self) -> bool { std::mem::take(&mut self.anew) }

    /// What the mod `id` asks of the mods on with it, if it is installed: its manifest's
    /// `depends` and `conflicts` (a record's mods put back keep a mod on only with them,
    /// `ModCheck::load_order`).
    pub fn ties(&self, id: &str) -> Option<ta_config::records::mods::Ties> {
        self.get(id).map(|m| ta_config::records::mods::Ties { depends: m.info.manifest.depends.clone(), conflicts: m.info.manifest.conflicts.clone() })
    }

    /// The folder of mods the mod `id` is installed in (where an update of it keeps the version it
    /// replaced).
    pub fn folder_of(&self, id: &str) -> Option<&Path> {
        self.get(id).and_then(|m| self.folders.get(m.folder)).map(|folder| folder.path.as_path())
    }

    /// Label of the folder `entry` was found in.
    pub fn folder_label(&self, entry: &ModEntry) -> &'static str {
        self.folders.get(entry.folder).map_or("", |f| f.label)
    }

    /// Whether the copy of `id` in use is the game's own: one that comes with TA Reborn
    /// ([`ModList::comes_with_the_game`]), or one in its program folder. Either comes before the mods
    /// folder, where an update is installed (one there would change nothing), and neither is the
    /// launcher's to remove.
    pub fn in_game_folder(&self, id: &str) -> bool {
        self.get(id).is_some_and(|m| matches!(self.folder_label(m), APP_FOLDER_LABEL | BUNDLED_FOLDER_LABEL))
    }

    /// Whether the copy of `id` in use comes with TA Reborn (`ta_vfs::mods::bundled_dir`): the
    /// game's, updated with it, turned off rather than removed.
    pub fn comes_with_the_game(&self, id: &str) -> bool {
        self.get(id).is_some_and(|m| self.folder_label(m) == BUNDLED_FOLDER_LABEL)
    }

    /// The ids of the mods that come with TA Reborn ([`ModList::comes_with_the_game`]): those
    /// settings turn on once (`ta_config::Mods::adopt`).
    pub fn bundled_ids(&self) -> Vec<String> {
        self.mods.iter().filter(|m| self.comes_with_the_game(m.id())).map(|m| m.id().to_string()).collect()
    }

    /// Why an update of `id` is not installed here, in the player's words: its copy in use is the
    /// game's own ([`ModList::in_game_folder`]); none where it would be.
    pub fn not_updated_here(&self, id: &str) -> Option<&'static str> {
        let entry = self.get(id)?;
        match self.folder_label(entry) {
            BUNDLED_FOLDER_LABEL => Some(t("This mod comes with TA Reborn, and is updated with it.")),
            APP_FOLDER_LABEL => Some(t("This copy is in TA Reborn's program folder, which comes before your mods folder: replace it there to update it.")),
            _ => None,
        }
    }

    /// Why `id` is not removed here, in the player's words: its copy in use is the game's own
    /// ([`ModList::in_game_folder`]); none where it may be.
    pub fn not_removed_here(&self, id: &str) -> Option<&'static str> {
        let entry = self.get(id)?;
        match self.folder_label(entry) {
            BUNDLED_FOLDER_LABEL => Some(t("This mod comes with TA Reborn: turn it off instead.")),
            APP_FOLDER_LABEL => Some(t("This copy is in TA Reborn's program folder, which only an administrator may change: remove it there.")),
            _ => None,
        }
    }

    /// The folder an update of `id` goes to when it is not the mods folder: the extra folder, where
    /// the copy in use is a mod folder kept there (installed in the mods folder, the update would
    /// leave the old copy behind it, two mods of one id, and a REMOVE would bring the old one
    /// back). A copy that is an archive is not replaced by a folder beside it (the installer
    /// refuses to: it would be two mods of one id in one folder): its update goes to the mods
    /// folder, which comes before the extra one, as before.
    pub fn update_folder(&self, id: &str) -> Option<std::path::PathBuf> {
        self.get(id)
            .filter(|m| m.info.kind == ta_vfs::mods::ModKind::Directory)
            .and_then(|m| self.folders.get(m.folder))
            .filter(|folder| folder.label == EXTRA_FOLDER_LABEL)
            .map(|folder| folder.path.clone())
    }

    /// The mods that need `id` (installed, their names), and those of them that are on.
    pub fn needed_by(&self, id: &str, enabled: &[String]) -> (Vec<String>, Vec<String>) {
        let needing: Vec<&ModEntry> = self.mods.iter().filter(|m| m.id() != id && m.info.manifest.depends.iter().any(|d| d == id)).collect();
        let names = |list: &[&ModEntry]| list.iter().map(|m| crate::supcom::mod_name(&m.info.manifest).to_string()).collect::<Vec<_>>();
        let on: Vec<&ModEntry> = needing.iter().copied().filter(|m| enabled.iter().any(|e| e == m.id())).collect();
        (names(&needing), names(&on))
    }

    /// The version of `id` an update would replace: none when it is not installed, or when the
    /// copy in use is the game folder's ([`ModList::in_game_folder`]).
    pub fn updatable_version(&self, id: &str) -> Option<&str> {
        self.get(id).filter(|m| !matches!(self.folder_label(m), APP_FOLDER_LABEL | BUNDLED_FOLDER_LABEL)).map(|m| m.info.manifest.version.as_str())
    }

    /// Recomputes the load order if `enabled` changed since the last call. After a change of the
    /// interface's language it scans again: the problems are told in it.
    pub fn refresh(&mut self, enabled: &[String]) {
        if self.resolved_in != ta_ui::i18n::generation() {
            let kept = ta_config::Mods { enabled: enabled.to_vec(), in_extra: std::mem::take(&mut self.in_extra), downloads: std::mem::take(&mut self.downloads), ..Default::default() };
            *self = ModList::scan_for(std::mem::take(&mut self.folders), &kept);
        } else if self.resolved_for != enabled {
            self.resolve(enabled);
        }
    }

    fn resolve(&mut self, enabled: &[String]) {
        let infos: Vec<ModInfo> = self.mods.iter().map(|m| m.info.clone()).collect();
        let gone = self.gone(enabled);
        (self.resolution, self.blocker) = match mods::resolve_load_order(enabled, &infos) {
            _ if !gone.is_empty() => (Resolution::Err(self.gone_words(&gone)), Some(Blocker::Gone(gone))),
            Ok(order) => (Resolution::Ok(order.iter().map(|m| m.manifest.id.clone()).collect()), None),
            Err(e) => (Resolution::Err(self.describe(&e)), Some(Blocker::of(&e))),
        };
        self.resolved_for = enabled.to_vec();
        self.resolved_in = ta_ui::i18n::generation();
        self.anew = true;
    }

    /// The order the game would load `enabled` in; as it stands, where the game could not use it.
    pub fn loads(&self, enabled: &[String]) -> Vec<String> {
        let infos: Vec<ModInfo> = self.mods.iter().map(|m| m.info.clone()).collect();
        mods::resolve_load_order(enabled, &infos).map_or_else(|_| enabled.to_vec(), |order| order.iter().map(|m| m.manifest.id.clone()).collect())
    }

    /// The mods on that are in none of the folders, all of them (one named after the other, each
    /// was a fault of its own to put right). One whose manifest does not read is there: told as
    /// that, once no other is missing.
    fn gone(&self, enabled: &[String]) -> Vec<String> {
        let (mut unread, missing): (Vec<String>, Vec<String>) = enabled.iter().filter(|id| self.get(id).is_none()).cloned()
            .partition(|id| mods::broken_manifest(id, &self.broken).is_some());
        unread.truncate(1);
        if missing.is_empty() { unread } else { missing }
    }

    /// That the mods `gone` are not there, by their names, and why, where they were in an extra
    /// folder that is away now.
    fn gone_words(&self, gone: &[String]) -> String {
        let problem = match gone {
            [one] => problem_words(&ModError::Missing(one.clone()), &self.broken, &|id| Some(self.name(id))),
            _ => tf("{n} mods that are on are not there: {mods}", &[("n", &gone.len()), ("mods", &crate::pages::listed(&gone.iter().map(|id| self.name(id)).collect::<Vec<_>>()))]),
        };
        match self.extra_away().filter(|_| gone.iter().any(|id| self.may_be_away(id))) {
            Some(folder) => tf("{problem}. Your extra folder, {folder}, cannot be reached", &[("problem", &problem), ("folder", &folder.display())]),
            None => problem,
        }
    }

    /// Whether the mod `id`, found nowhere, is away with the extra folder: that is not there, and
    /// the mod was in it (or may have been: settings of a version that did not keep which were).
    pub fn may_be_away(&self, id: &str) -> bool {
        self.extra_away().is_some() && self.get(id).is_none() && (self.in_extra.is_empty() || self.in_extra.contains_key(id))
    }

    /// A load order's problem in the player's words (and language), the mods by their names.
    fn describe(&self, e: &ModError) -> String {
        problem_words(e, &self.broken, &|id| self.get(id).map(|m| crate::supcom::mod_name(&m.info.manifest).to_string()))
    }

    /// Dependencies of `id` that are installed but not enabled (candidates for a quick fix).
    pub fn disabled_dependencies(&self, id: &str, enabled: &[String]) -> Vec<String> {
        self.get(id)
            .map(|m| {
                m.info
                    .manifest
                    .depends
                    .iter()
                    .filter(|dep| !enabled.contains(dep) && self.get(dep).is_some())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What turning `id` on brings with it, as the installed mods' manifests say: the mods it
    /// needs that are off (and those they need), those it needs that are installed nowhere, the
    /// mods on that it cannot be on with, and a TA Reborn newer than this one that it (or a mod it
    /// needs) wants.
    pub fn turn_on(&self, id: &str, enabled: &[String]) -> TurnOn {
        let mut plan = TurnOn::default();
        // (Each mod it needs before the mods that need it: in the order they are turned on.)
        fn visit(list: &ModList, id: &str, enabled: &[String], plan: &mut TurnOn, seen: &mut Vec<String>) {
            if seen.iter().any(|s| s == id) { return; }
            seen.push(id.to_string());
            let Some(entry) = list.get(id) else { return };
            for dependency in &entry.info.manifest.depends {
                if dependency == id || enabled.contains(dependency) { continue; }
                if list.get(dependency).is_some() {
                    visit(list, dependency, enabled, plan, seen);
                    if !plan.needs.contains(dependency) { plan.needs.push(dependency.clone()); }
                } else if !plan.missing.contains(dependency) {
                    plan.missing.push(dependency.clone());
                }
            }
        }
        visit(self, id, enabled, &mut plan, &mut Vec::new());
        let coming: Vec<&str> = std::iter::once(id).chain(plan.needs.iter().map(String::as_str)).collect();
        plan.newer = coming.iter().filter_map(|id| self.get(id)).map(|m| m.info.manifest.requires_reborn.trim())
            .find(|need| mods::version_older(mods::REBORN_VERSION, need) == Some(true)).map(str::to_string);
        for on in enabled.iter().filter(|on| !coming.contains(&on.as_str())) {
            let named = |a: &str, b: &str| self.get(a).is_some_and(|m| m.info.manifest.conflicts.iter().any(|c| c == b));
            if coming.iter().any(|c| named(c, on) || named(on, c)) && !plan.conflicts.contains(on) {
                plan.conflicts.push(on.clone());
            }
        }
        plan
    }

    /// The mods on that need `id`, however indirectly (they cannot load without it), in the
    /// load order.
    pub fn dependents_on(&self, id: &str, enabled: &[String]) -> Vec<String> {
        let mut gone = vec![id.to_string()];
        loop {
            let more: Vec<String> = enabled.iter()
                .filter(|on| !gone.contains(on))
                .filter(|on| self.get(on).is_some_and(|m| m.info.manifest.depends.iter().any(|d| gone.contains(d))))
                .cloned().collect();
            if more.is_empty() { break; }
            gone.extend(more);
        }
        enabled.iter().filter(|on| *on != id && gone.contains(on)).cloned().collect()
    }

    /// `others` turned off, with the mods on that need them; then `id` on, with the installed mods
    /// it needs (each back in its place, else last). The mods turned off, and those turned on
    /// beside `id`.
    pub fn switch_to(&self, enabled: &mut Vec<String>, places: &mut Places, id: &str, others: &[String]) -> (Vec<String>, Vec<String>) {
        let needs = self.turn_on(id, enabled).needs;
        let mut off: Vec<String> = Vec::new();
        for other in others.iter().filter(|other| *other != id && !needs.contains(other)) {
            for gone in std::iter::once(other.clone()).chain(self.dependents_on(other, enabled)) {
                if gone != id && !needs.contains(&gone) && !off.contains(&gone) { off.push(gone); }
            }
        }
        turn_off(enabled, &off, places);
        for need in &needs { turn_on_at(enabled, need, places); }
        turn_on_at(enabled, id, places);
        (off, needs)
    }

    /// A catalogue mod on for a game of its own, as its PLAY has it: the other catalogue mods off
    /// (each remakes the whole game), with the mods on that need them; other mods (map packs, a
    /// player's own) as they are. The mods turned off.
    pub fn play_conversion(&self, enabled: &mut Vec<String>, places: &mut Places, id: &str) -> Vec<String> {
        let others = other_conversions(enabled, id);
        self.switch_to(enabled, places, id, &others).0
    }
}

/// A mod to turn on while mods it should not be on with are on, asked about first: the catalogue's
/// other conversions on (each remakes the whole game: both may stay on), and the mods it cannot be
/// on with (its manifest's or theirs: one has to go).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOnQuestion {
    pub id: String,
    pub conversions: Vec<String>,
    pub conflicts: Vec<String>,
}

impl TurnOnQuestion {
    /// The mods the switch turns off (before those that need them).
    pub fn others(&self) -> Vec<String> {
        let mut others = self.conflicts.clone();
        others.extend(self.conversions.iter().filter(|id| !self.conflicts.contains(id)).cloned());
        others
    }
}

/// What turning a mod on brings with it ([`ModList::turn_on`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnOn {
    /// The installed mods it needs that are off, however indirectly: turned on with it, each
    /// before the mods that need it.
    pub needs: Vec<String>,
    /// Mods it needs (or that a mod it needs needs) installed nowhere: it cannot load without them.
    pub missing: Vec<String>,
    /// The mods on that it (or a mod it needs) cannot be on with: its own `conflicts`, and those
    /// naming it in theirs.
    pub conflicts: Vec<String>,
    /// The TA Reborn it (or a mod it needs) wants, where that is newer than this one.
    pub newer: Option<String>,
}

/// Turns `ids` off, each one's place in the load order kept in `places` ([`turn_on_at`]).
pub fn turn_off(enabled: &mut Vec<String>, ids: &[String], places: &mut Places) {
    for id in ids {
        if let Some(index) = enabled.iter().position(|e| e == id) {
            places.insert(id.clone(), Place { after: index.checked_sub(1).map(|before| enabled[before].clone()), index });
        }
    }
    enabled.retain(|e| !ids.contains(e));
}

/// Turns `id` on where it was before it went off: after the mod that was before it, where that is
/// still on (where it is off too, after the one before that, as its own place says); else at the
/// place it had. Last when it has no place kept.
pub fn turn_on_at(enabled: &mut Vec<String>, id: &str, places: &mut Places) {
    let place = places.remove(id);
    if enabled.iter().any(|e| e == id) { return; }
    let Some(place) = place else {
        enabled.push(id.to_string());
        return;
    };
    let mut after = place.after;
    // (Each step to a mod that is off as well; a circle of them, or one without a place, ends it.)
    let mut steps = places.len() + 1;
    let at = loop {
        match after {
            None => break 0,
            Some(before) => match enabled.iter().position(|e| *e == before) {
                Some(at) => break at + 1,
                None => match places.get(&before) {
                    Some(earlier) if steps > 0 => {
                        steps -= 1;
                        after = earlier.after.clone();
                    }
                    _ => break place.index.min(enabled.len()),
                },
            },
        }
    };
    enabled.insert(at, id.to_string());
}

/// Enables (appends to the end of the load order) or disables a mod.
pub fn set_enabled(enabled: &mut Vec<String>, id: &str, on: bool) {
    let present = enabled.iter().any(|e| e == id);
    if on && !present {
        enabled.push(id.to_owned());
    } else if !on {
        enabled.retain(|e| e != id);
    }
}

/// The catalogue's mods other than `id` that are on: each remakes the whole game, so turning
/// on another asks first.
pub fn other_conversions(enabled: &[String], id: &str) -> Vec<String> {
    if crate::catalogue::get(id).is_none() { return Vec::new(); }
    enabled.iter().filter(|e| *e != id && crate::catalogue::get(e).is_some()).cloned().collect()
}

/// Moves the entry at `from` to `to` in the load order (the others closing up behind it).
pub fn move_to(enabled: &mut Vec<String>, from: usize, to: usize) {
    if from >= enabled.len() { return; }
    let id = enabled.remove(from);
    enabled.insert(to.min(enabled.len()), id);
}


#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn scan_knowing(folders: Vec<ModFolder>, enabled: &[String], in_extra: &BTreeMap<String, String>) -> ModList {
        ModList::scan_for(folders, &ta_config::Mods { enabled: enabled.to_vec(), in_extra: in_extra.clone(), ..Default::default() })
    }

    #[test]
    fn enable_disable_and_reorder() {
        let mut enabled = ids(&["a", "b"]);
        set_enabled(&mut enabled, "c", true);
        set_enabled(&mut enabled, "a", true);
        assert_eq!(enabled, ids(&["a", "b", "c"]));
        move_to(&mut enabled, 2, 1);
        assert_eq!(enabled, ids(&["a", "c", "b"]));
        move_to(&mut enabled, 0, 1);
        assert_eq!(enabled, ids(&["c", "a", "b"]));
        set_enabled(&mut enabled, "a", false);
        assert_eq!(enabled, ids(&["c", "b"]));
    }

    #[test]
    fn moves_to_any_place_and_names_the_other_conversions() {
        let mut enabled = ids(&["a", "b", "c", "d"]);
        move_to(&mut enabled, 3, 0);
        assert_eq!(enabled, ids(&["d", "a", "b", "c"]));
        move_to(&mut enabled, 0, 9);
        assert_eq!(enabled, ids(&["a", "b", "c", "d"]), "past the end is the end");
        move_to(&mut enabled, 1, 2);
        assert_eq!(enabled, ids(&["a", "c", "b", "d"]));
        move_to(&mut enabled, 7, 0);
        assert_eq!(enabled, ids(&["a", "c", "b", "d"]), "out of range: ignored");
        let on = ids(&["maps_pack", "escalation", "totalmayhem"]);
        assert_eq!(other_conversions(&on, "totalmayhem"), ids(&["escalation"]));
        assert!(other_conversions(&on, "maps_pack").is_empty(), "a mod of the player's own asks nothing");
    }

    #[test]
    fn one_conversion_at_a_time() {
        let list = ModList::scan(Vec::new(), &[]);
        let mut places = Places::new();
        let mut enabled = ids(&["maps_pack", "escalation"]);
        list.play_conversion(&mut enabled, &mut places, "totalmayhem");
        assert_eq!(enabled, ids(&["maps_pack", "totalmayhem"]), "other mods stay, other conversions go");
        list.play_conversion(&mut enabled, &mut places, "totalmayhem");
        assert_eq!(enabled.len(), 2);
    }

    #[test]
    fn playing_an_addon_keeps_the_conversion_it_extends() {
        let list = ModList::scan(Vec::new(), &[]);
        let mut enabled = ids(&["escalation", "map-pack-test"]);
        list.play_conversion(&mut enabled, &mut Places::new(), "custom-addon");
        assert_eq!(enabled, ids(&["escalation", "map-pack-test", "custom-addon"]));
    }

    /// Mods installed in a folder of their own for a test: (id, the lines after its id and name).
    fn installed(name: &str, mods: &[(&str, &str)]) -> (ModList, PathBuf) {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (id, more) in mods {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id} mod\"\n{more}")).unwrap();
        }
        (ModList::scan(vec![ModFolder { label: "User folder", path: root.clone(), exists: true }], &[]), root)
    }

    /// Turning a mod on brings the installed mods it needs (those they need first), says which it
    /// needs that are installed nowhere, which mods on it cannot be on with (whichever names the
    /// other), and the newer TA Reborn it or a mod it needs wants.
    #[test]
    fn turning_a_mod_on_knows_what_comes_with_it() {
        let (list, root) = installed("turn_on", &[("groundwork", ""), ("middle", "depends = [\"groundwork\"]\n"), ("addon", "depends = [\"middle\", \"ghost\"]\n"),
            ("rival", "conflicts = [\"addon\"]\n"), ("picky", "conflicts = [\"groundwork\"]\n"), ("future", "requires_reborn = \"99.0\"\n"), ("old-friend", "depends = [\"future\"]\n")]);
        let plan = list.turn_on("addon", &ids(&["rival", "picky"]));
        assert_eq!(plan.needs, ids(&["groundwork", "middle"]), "each before the mod that needs it");
        assert_eq!(plan.missing, ids(&["ghost"]));
        assert_eq!(plan.conflicts, ids(&["rival", "picky"]), "the mod's own and those naming it, or a mod it needs");
        assert_eq!(plan.newer, None);
        let plan = list.turn_on("addon", &ids(&["groundwork", "middle"]));
        assert!(plan.needs.is_empty() && plan.conflicts.is_empty(), "what is on already comes with nothing");
        assert_eq!(list.turn_on("old-friend", &[]).newer, Some("99.0".to_string()), "a mod it needs wants a newer TA Reborn");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A mod turned off takes the mods on that need it with it (however indirectly); switching to
    /// another turns those off too, and brings what the new one needs; and a mod turned off and on
    /// again goes back to its place in the load order.
    #[test]
    fn a_mod_goes_off_with_those_that_need_it_and_comes_back_to_its_place() {
        let (list, root) = installed("off", &[("escalation", ""), ("escaddon", "depends = [\"escalation\"]\n"), ("addon-plus", "depends = [\"escaddon\"]\n"),
            ("totalmayhem", ""), ("maps", "")]);
        let enabled = ids(&["maps", "escalation", "escaddon", "addon-plus"]);
        assert_eq!(list.dependents_on("escalation", &enabled), ids(&["escaddon", "addon-plus"]));
        assert!(list.dependents_on("maps", &enabled).is_empty());
        // SWITCH TO TOTAL MAYHEM: TA: Escalation off, and the add-ons that need it with it.
        let (mut switched, mut places) = (enabled.clone(), Places::new());
        let (off, on) = list.switch_to(&mut switched, &mut places, "totalmayhem", &ids(&["escalation"]));
        assert_eq!((off, on), (ids(&["escalation", "escaddon", "addon-plus"]), Vec::new()));
        assert_eq!(switched, ids(&["maps", "totalmayhem"]));
        assert_eq!(list.play_conversion(&mut enabled.clone(), &mut Places::new(), "totalmayhem"), ids(&["escalation", "escaddon", "addon-plus"]), "PLAY on its card likewise");
        // Back on: each in its place, the add-on after the mod it was after.
        turn_on_at(&mut switched, "escalation", &mut places);
        turn_on_at(&mut switched, "escaddon", &mut places);
        assert_eq!(switched, ids(&["maps", "escalation", "escaddon", "totalmayhem"]));
        // Off and on again: back where it was, not at the end.
        let mut order = ids(&["a", "b", "c", "d"]);
        turn_off(&mut order, &ids(&["b"]), &mut places);
        turn_on_at(&mut order, "b", &mut places);
        assert_eq!(order, ids(&["a", "b", "c", "d"]));
        turn_off(&mut order, &ids(&["a"]), &mut places);
        turn_on_at(&mut order, "a", &mut places);
        assert_eq!(order, ids(&["a", "b", "c", "d"]), "the first, first again");
        turn_off(&mut order, &ids(&["c"]), &mut places);
        turn_off(&mut order, &ids(&["b"]), &mut places);
        turn_on_at(&mut order, "c", &mut places);
        assert_eq!(order, ids(&["a", "c", "d"]), "the mod before it gone: at its place");
        turn_on_at(&mut order, "new", &mut places);
        assert_eq!(order, ids(&["a", "c", "d", "new"]), "a mod without a place: last");
        // Switching to a mod that needs another turns that one on before it.
        let (list, other) = installed("switch_needs", &[("escalation", ""), ("escaddon", "depends = [\"escalation\"]\n"), ("totalmayhem", "")]);
        let mut order = ids(&["totalmayhem"]);
        let (off, on) = list.switch_to(&mut order, &mut Places::new(), "escaddon", &ids(&["totalmayhem"]));
        assert_eq!((off, on, order), (ids(&["totalmayhem"]), ids(&["escalation"]), ids(&["escalation", "escaddon"])));
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(other);
    }

    #[test]
    fn scans_folders_reports_problems_and_resolves() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (one, two) = (root.join("one"), root.join("two"));
        for dir in [&one, &two] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::create_dir_all(one.join("base_units")).unwrap();
        std::fs::write(one.join("base_units/mod.toml"), "id = \"base_units\"\nname = \"Base Units\"\n").unwrap();
        std::fs::create_dir_all(one.join("big")).unwrap();
        std::fs::write(one.join("big/mod.toml"), "id = \"big\"\nname = \"Big\"\ndepends = [\"base_units\"]\n").unwrap();
        std::fs::create_dir_all(one.join("broken")).unwrap();
        std::fs::write(one.join("broken/mod.toml"), "this is not toml = = =").unwrap();
        std::fs::create_dir_all(two.join("big_copy")).unwrap();
        std::fs::write(two.join("big_copy/mod.toml"), "id = \"big\"\nname = \"Big again\"\n").unwrap();
        std::fs::write(two.join("Legacy.ufo"), b"").unwrap();

        let folders = mod_folders(None, &root, Some(&two));
        // The user folder is `<root>/mods`, which does not exist; `two` is the extra folder.
        let folders: Vec<ModFolder> =
            std::iter::once(ModFolder { label: "One", path: one.clone(), exists: true }).chain(folders).collect();
        let mut list = ModList::scan(folders, &ids(&["big"]));
        assert_eq!(list.mods.len(), 3, "base_units, big, legacy: {:?}", list.mods);
        assert!(list.get("legacy").is_some_and(|m| m.is_archive()));
        assert_eq!(list.problems.len(), 2, "broken manifest + duplicate id: {:?}", list.problems);
        assert!(matches!(list.resolution, Resolution::Err(_)), "dependency not enabled");
        assert_eq!(list.disabled_dependencies("big", &ids(&["big"])), ids(&["base_units"]));

        list.refresh(&ids(&["big", "base_units"]));
        assert_eq!(list.resolution, Resolution::Ok(ids(&["base_units", "big"])));
        list.refresh(&ids(&["base_units", "big", "gone"]));
        assert!(matches!(list.resolution, Resolution::Err(ref e) if e.contains("gone")));
        list.refresh(&ids(&["big"]));
        assert_eq!(list.resolution, Resolution::Err("Big needs Base Units, which is not on".into()), "named, not by id");
        let _ = std::fs::remove_dir_all(root);
    }

    /// What keeps a load order from resolving is known by the mods it concerns, for its quick
    /// fixes: a dependency off (said so) or installed nowhere (said so: nothing to turn on), two
    /// mods that cannot be on together, a mod that needs a newer TA Reborn.
    #[test]
    fn what_keeps_the_order_from_resolving_is_known_by_its_mods() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_blockers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (id, more) in [("basics", ""), ("addon", "depends = [\"basics\"]\n"), ("lonely", "depends = [\"ghost\"]\n"), ("clash-a", "conflicts = [\"clash-b\"]\n"),
            ("clash-b", ""), ("future", "requires_reborn = \"99.0\"\n")] {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id} mod\"\n{more}")).unwrap();
        }
        let folders = vec![ModFolder { label: "User folder", path: root.clone(), exists: true }];
        let mut list = ModList::scan(folders, &ids(&["addon"]));
        assert_eq!(list.blocker, Some(Blocker::Dependency { module: "addon".into(), dependency: "basics".into() }));
        assert_eq!(list.resolution, Resolution::Err("addon mod needs basics mod, which is not on".into()));
        list.refresh(&ids(&["lonely"]));
        assert_eq!(list.blocker, Some(Blocker::Dependency { module: "lonely".into(), dependency: "ghost".into() }));
        assert_eq!(list.resolution, Resolution::Err("lonely mod needs ghost, which is not installed".into()), "nothing to turn on");
        list.refresh(&ids(&["clash-b", "clash-a"]));
        assert_eq!(list.blocker, Some(Blocker::Conflict { module: "clash-a".into(), other: "clash-b".into() }));
        list.refresh(&ids(&["future"]));
        assert_eq!(list.blocker, Some(Blocker::Newer { module: "future".into() }));
        list.refresh(&ids(&["gone"]));
        assert_eq!(list.blocker, Some(Blocker::Gone(ids(&["gone"]))));
        list.refresh(&ids(&["basics", "addon"]));
        assert_eq!((list.blocker.clone(), list.resolution.clone()), (None, Resolution::Ok(ids(&["basics", "addon"]))));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The mods on that are found nowhere are one fault, all of them named (by the names they had in
    /// the extra folder), with the cause where that folder is away; one whose manifest does not
    /// read is told as that once no other is missing. What the extra folder holds is known while it
    /// is there, and stays known while it is away.
    #[test]
    fn mods_found_nowhere_are_one_fault_and_the_extra_folder_away_is_its_cause() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_gone_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (user, extra) = (root.join("user"), root.join("extra"));
        for (dir, id, name, more) in [(&user, "here", "Here", ""), (&extra, "usb-tanks", "Usb Tanks", ""), (&extra, "usb-ships", "Usb Ships", ""), (&user, "torn", "Torn", "depends = 1.0\n")] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\n{more}")).unwrap();
        }
        let folders = |away: bool| vec![ModFolder { label: "User folder", path: user.clone(), exists: true }, ModFolder { label: EXTRA_FOLDER_LABEL, path: extra.clone(), exists: !away }];
        let on = ids(&["usb-ships", "here", "usb-tanks"]);
        let mut list = ModList::scan(folders(false), &on);
        assert_eq!(list.resolution, Resolution::Ok(on.clone()));
        let kept = list.in_extra().clone();
        assert_eq!(kept.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect::<Vec<_>>(), [("usb-ships", "Usb Ships"), ("usb-tanks", "Usb Tanks")], "the extra folder's alone");
        // Its drive away: both in one fault, by their names, and where they were.
        let mut list = scan_knowing(folders(true), &on, &kept);
        assert_eq!(list.blocker, Some(Blocker::Gone(ids(&["usb-ships", "usb-tanks"]))));
        assert_eq!(list.resolution, Resolution::Err(format!("2 mods that are on are not there: Usb Ships and Usb Tanks. Your extra folder, {}, cannot be reached", extra.display())));
        assert_eq!(list.in_extra(), &kept, "known as long as it is away");
        list.refresh(&ids(&["here", "usb-tanks"]));
        assert_eq!(list.resolution, Resolution::Err(format!("Usb Tanks is on, but it is not installed. Your extra folder, {}, cannot be reached", extra.display())));
        // (Settings that never noted which they are: the folder is still the likely cause.)
        let list = ModList::scan(folders(true), &on);
        assert!(matches!(&list.resolution, Resolution::Err(e) if e.contains("usb-ships and usb-tanks") && e.contains("cannot be reached")), "{:?}", list.resolution);
        // A mod known not to be the folder's is not laid to it; with the folder there, no cause is made up.
        let list = scan_knowing(folders(true), &ids(&["here", "deleted"]), &kept);
        assert_eq!(list.resolution, Resolution::Err("deleted is on, but it is not installed".into()));
        let mut list = scan_knowing(folders(false), &ids(&["usb-tanks", "deleted"]), &[("deleted".to_string(), "Deleted Mod".to_string())].into());
        assert_eq!(list.resolution, Resolution::Err("Deleted Mod is on, but it is not installed".into()), "by the name it had there");
        assert_eq!(list.in_extra().len(), 2, "still told by it");
        // A manifest that does not read, beside a missing mod: the missing one first, then that.
        let mut list = ModList::scan(folders(false), &ids(&["torn", "deleted"]));
        assert_eq!(list.blocker, Some(Blocker::Gone(ids(&["deleted"]))));
        list.refresh(&ids(&["torn", "here"]));
        assert_eq!(list.blocker, Some(Blocker::Gone(ids(&["torn"]))));
        assert!(matches!(&list.resolution, Resolution::Err(e) if e.contains("does not read")), "{:?}", list.resolution);
        // No extra folder: nothing is kept of one.
        let mut list = scan_knowing(vec![ModFolder { label: "User folder", path: user.clone(), exists: true }], &ids(&["here"]), &kept);
        assert!(list.in_extra().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    /// A mod's download in a mods folder that was installed from there is no problem any more, nor
    /// offered to be installed, as long as a mod it brought is there and it is still that file; the
    /// others are.
    #[test]
    fn a_download_installed_from_the_mods_folder_is_done_with() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_downloads_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |id: &str| {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\n")).unwrap();
        };
        write("tanks");
        let (tanks, ships) = (root.join("Tanks.zip"), root.join("Ships.zip"));
        for (file, words) in [(&tanks, "tanks, first release"), (&ships, "ships")] { std::fs::write(file, words).unwrap(); }
        let folders = || vec![ModFolder { label: "User folder", path: root.clone(), exists: true }];
        let kept = ta_config::Mods { downloads: vec![InstalledDownload::of(&tanks, ids(&["tanks", "more-tanks"])).unwrap()], ..Default::default() };
        let packages = |list: &ModList| list.packages.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>();
        assert_eq!(packages(&ModList::scan(folders(), &[])), [ships.clone(), tanks.clone()]);
        let mut list = ModList::scan_for(folders(), &kept);
        assert_eq!(packages(&list), [ships.clone()]);
        assert!(list.problems.len() == 1 && list.problems[0].starts_with("Ships.zip"), "{:?}", list.problems);
        // (A change of language looks through the folders again: it is still known.)
        list.resolved_in = list.resolved_in.wrapping_sub(1);
        list.refresh(&[]);
        assert_eq!(packages(&list), [ships.clone()]);
        // Another release put in its place, or its mods gone: one to install again.
        std::fs::write(&tanks, "tanks, second release").unwrap();
        assert_eq!(packages(&ModList::scan_for(folders(), &kept)), [ships.clone(), tanks.clone()]);
        std::fs::write(&tanks, "tanks, first release").unwrap();
        let kept = ta_config::Mods { downloads: vec![InstalledDownload::of(&tanks, ids(&["tanks"])).unwrap()], ..Default::default() };
        assert_eq!(packages(&ModList::scan_for(folders(), &kept)), [ships.clone()]);
        std::fs::remove_dir_all(root.join("tanks")).unwrap();
        assert_eq!(packages(&ModList::scan_for(folders(), &kept)), [ships, tanks]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A mod that is on and whose manifest no longer reads is told as that, not as missing.
    #[test]
    fn a_mod_whose_manifest_does_not_read_is_told_so() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_broken_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("mymod")).unwrap();
        // (A wrong kind where it decides whether the mod is mounted: what it needs.)
        std::fs::write(root.join("mymod/mod.toml"), "id = \"mymod\"\nname = \"Mine\"\ndepends = 1.0\n").unwrap();
        let folders = vec![ModFolder { label: "User folder", path: root.clone(), exists: true }];
        let list = ModList::scan(folders.clone(), &ids(&["mymod"]));
        match &list.resolution {
            Resolution::Err(e) => assert!(e.contains("mod.toml") && e.contains("does not read"), "{e}"),
            other => panic!("{other:?}"),
        }
        // (One where it only presents the mod reads, without it: its version written as a number.)
        std::fs::write(root.join("mymod/mod.toml"), "id = \"mymod\"\nname = \"Mine\"\nversion = 1.0\n").unwrap();
        let list = ModList::scan(folders, &ids(&["mymod"]));
        assert!(!matches!(&list.resolution, Resolution::Err(_)), "{:?}", list.resolution);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The game folder's copy of a mod comes before the mods folder's: no update is offered for
    /// it (one would go to the mods folder, behind it).
    #[test]
    fn a_mod_in_the_game_folder_is_not_updated_from_the_mods_folder() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_game_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (game, user) = (root.join("game"), root.join("user"));
        for (dir, id, version) in [(&game, "Shared", "1.0"), (&user, "shared", "0.9"), (&user, "mine", "2.0")] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\n")).unwrap();
        }
        let folders = vec![ModFolder { label: APP_FOLDER_LABEL, path: game.clone(), exists: true }, ModFolder { label: "User folder", path: user.clone(), exists: true }];
        let list = ModList::scan(folders, &[]);
        assert_eq!(list.get("shared").map(|m| m.info.manifest.version.as_str()), Some("1.0"), "the game folder's, whatever the case of its id");
        assert!(list.in_game_folder("shared") && !list.in_game_folder("mine"));
        assert_eq!((list.updatable_version("shared"), list.updatable_version("mine"), list.updatable_version("gone")), (None, Some("2.0"), None));
        let _ = std::fs::remove_dir_all(root);
    }

    /// A mod kept in the extra folder is updated there (in the mods folder the update would leave
    /// the old copy behind it); one in the mods folder where it is. And the mods needing one are
    /// known, those on apart.
    #[test]
    fn a_mod_in_the_extra_folder_is_updated_there_and_who_needs_a_mod_is_known() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_extra_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (user, extra) = (root.join("user"), root.join("extra"));
        for (dir, id, depends) in [(&user, "base", ""), (&user, "addon", "depends = [\"base\"]\n"), (&extra, "kept", ""), (&extra, "other", "depends = [\"base\"]\n")] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0\"\n{depends}")).unwrap();
        }
        std::fs::write(extra.join("packed.ufo"), b"an archive mod").unwrap();
        let folders = vec![ModFolder { label: "User folder", path: user.clone(), exists: true }, ModFolder { label: EXTRA_FOLDER_LABEL, path: extra.clone(), exists: true }];
        let list = ModList::scan(folders, &[]);
        assert_eq!(list.update_folder("kept"), Some(extra.clone()), "updated where it is kept");
        assert_eq!(list.update_folder("packed"), None, "an archive is not replaced by a folder beside it: the mods folder's update comes first");
        assert_eq!((list.update_folder("base"), list.update_folder("gone")), (None, None), "the mods folder's: the installer's own");
        let (needing, on) = list.needed_by("base", &ids(&["base", "addon"]));
        assert_eq!((needing, on), (vec!["addon".to_string(), "other".to_string()], vec!["addon".to_string()]));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The extra mods folder chosen must hold mods, or nothing yet: a folder of other things (a
    /// library of games) is refused, each folder in it taken for a mod and walked at every scan.
    #[test]
    fn a_folder_of_other_things_is_no_extra_mods_folder() {
        let root = std::env::temp_dir().join(format!("ta_launcher_mods_holds_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(holds_mods(&root), "an empty folder, for mods to come");
        // (A mod without a manifest whose units are in a folder of its own name, as discovery
        // reads it: a mod, not something else.)
        std::fs::create_dir_all(root.join("Mod R").join("unitse")).unwrap();
        std::fs::write(root.join("Mod R").join("unitse").join("armcom.fbi"), b"[UNITINFO]{}").unwrap();
        assert!(holds_mods(&root), "a mod of renamed folders alone");
        std::fs::create_dir_all(root.join("Mod A").join("units")).unwrap();
        std::fs::create_dir_all(root.join("Mod B")).unwrap();
        std::fs::write(root.join("Mod B").join("mod.toml"), "id = \"b\"
name = \"B\"
").unwrap();
        std::fs::write(root.join("pack.ufo"), b"an archive mod").unwrap();
        std::fs::write(root.join("readme.txt"), b"notes").unwrap();
        std::fs::create_dir_all(root.join("Screenshots")).unwrap();
        assert!(holds_mods(&root), "mods, beside a folder of something else");
        for game in ["Game One/bin", "Game Two/data", "Game Three/Engine", "Game Four/x"] {
            std::fs::create_dir_all(root.join(game)).unwrap();
        }
        // (Another game's folder named as one of TA's may be, holding none of its files: no mod.)
        std::fs::create_dir_all(root.join("Game Five").join("game")).unwrap();
        std::fs::write(root.join("Game Five").join("game").join("engine.dll"), b"another game's").unwrap();
        assert!(!holds_mod(&root.join("Game Five")), "a game's folder named like TA's is no mod");
        assert!(!holds_mods(&root), "a library of games");
        let _ = std::fs::remove_dir_all(root);
    }

    /// The order the game would load mods in is known for an order that is not the one on: what one asks to
    /// come after is before it. An order the game could not use stands as it is.
    #[test]
    fn the_game_loads_an_order_that_is_not_on_yet_as_its_mods_ask() {
        let root = std::env::temp_dir().join(format!("ta-modlist-loads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (id, asks) in [("a", "load_after = [\"c\"]\n"), ("b", ""), ("c", ""), ("needs", "depends = [\"nowhere\"]\n")] {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\n{asks}")).unwrap();
        }
        let list = ModList::scan(vec![ModFolder { label: "User folder", path: root.clone(), exists: true }], &[]);
        let order = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert_eq!(list.loads(&order(&["b", "c", "a"])), ["b", "c", "a"]);
        let loads = list.loads(&order(&["a", "b", "c"]));
        assert!(loads.iter().position(|id| id == "c") < loads.iter().position(|id| id == "a"), "{loads:?}");
        assert_eq!(list.loads(&order(&["needs", "a"])), ["needs", "a"], "as it stands");
        let _ = std::fs::remove_dir_all(root);
    }
}
