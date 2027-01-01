//! The mods a battle is played with, as its saved games and replays keep them (record version
//! 46: `ta_config::records::RecordMod`, in load order, each with the digest of its files), and
//! what the mods of now make of a record's (`ta_config::records::mods`): what the saved games and
//! replays page says of each, and what is asked as one is opened (the menu's prompt). Mods mount
//! as the game starts, so a record's are turned on by starting again ([`restart`]); one not
//! installed is got in the launcher ([`open_launcher_on`]). A mod that gives a battle nothing
//! (translations, a menu theme: `ta_vfs::mods::gives_battle_nothing`) is named too, by the digest
//! of nothing, and no record needs it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ta_config::records::RecordMod;
use ta_config::records::mods::ModCheck;
use ta_vfs::mods::ModInfo;

/// The mods mounted, in load order, and their digests: worked out on a thread of their own from
/// when they are mounted (a few hundred megabytes of mods take a fraction of a second), and waited
/// for by a record written before they are done.
/// (Each with its digest by the rule records were made with before, by which those know it.)
#[derive(Clone, Default)]
pub struct InPlay {
    mods: Arc<Vec<ModInfo>>,
    /// Which of them give a battle nothing (`ta_vfs::mods::gives_battle_nothing`), known before
    /// their digests are worked out ([`InPlay::gives_nothing`]).
    nothing: Arc<Vec<bool>>,
    /// Which of them count only in a battle that seats one of their computer players
    /// (`ta_vfs::mods::counts_only_where_seated`): left out of the game's data, named by a record
    /// only when its battle seats one ([`InPlay::record_for`], [`InPlay::seated_digest`]).
    seated_only: Arc<Vec<bool>>,
    digests: Arc<OnceLock<Vec<([u8; 16], [u8; 16])>>>,
    worker: Arc<Mutex<Option<std::thread::JoinHandle<Vec<([u8; 16], [u8; 16])>>>>>,
    /// Their mutator presets, read from the game's files the first time asked for.
    presets: Arc<OnceLock<Vec<crate::menu::ModPreset>>>,
    /// The computer players they bring that the game offers, found the first time asked for.
    computers: Arc<OnceLock<Vec<crate::mod_ai::Offered>>>,
    /// What multiplayer peers compare of those computer players ([`InPlay::network_hash`]),
    /// worked out the first time asked for.
    computers_digest: Arc<OnceLock<Option<[u8; 32]>>>,
}

impl InPlay {
    pub fn new(mods: Vec<ModInfo>) -> InPlay {
        // (By their files' names, nothing read: a moment.)
        let nothing = Arc::new(mods.iter().map(ta_vfs::mods::gives_battle_nothing).collect());
        let seated_only = Arc::new(mods.iter().map(ta_vfs::mods::counts_only_where_seated).collect());
        let mods = Arc::new(mods);
        let list = mods.clone();
        let worker = if mods.is_empty() {
            None
        } else {
            std::thread::Builder::new().name("mod digests".into()).spawn(move || digests(&list)).ok()
        };
        InPlay { mods, nothing, seated_only, digests: Default::default(), worker: Arc::new(Mutex::new(worker)), presets: Default::default(), computers: Default::default(), computers_digest: Default::default() }
    }

    /// The mods mounted, in load order (their manifests and folders).
    pub fn mods(&self) -> &[ModInfo] {
        &self.mods
    }

    /// The mutator presets they bring (`crate::menu::read_mod_presets`), from `vfs`, the game's
    /// files they are mounted in: read once.
    pub fn presets(&self, vfs: &ta_vfs::Vfs) -> &[crate::menu::ModPreset] {
        self.presets.get_or_init(|| crate::menu::read_mod_presets(vfs, &self.mods))
    }

    /// The computer players they bring that the game offers (`crate::mod_ai::offered`), from
    /// `vfs`, the game's files they are mounted in: found once.
    pub fn computer_players(&self, vfs: &ta_vfs::Vfs) -> &[crate::mod_ai::Offered] {
        self.computers.get_or_init(|| crate::mod_ai::offered(&self.mods, &self.seated_only, vfs))
    }

    /// Has the interface show the game's data in the player's language where these mods translate
    /// it: their `lang/` folders, a later mod's word over an earlier's; and where the files they are
    /// mounted in, `vfs`, have it in that language themselves (`ta_ui::i18n::td`, at display only:
    /// the simulation, records and multiplayer read the data as it is).
    pub fn translate(&self, vfs: &Arc<ta_vfs::Vfs>) {
        let folders = self.mods.iter().filter(|m| m.kind == ta_vfs::mods::ModKind::Directory).map(|m| m.path.clone()).collect();
        ta_ui::i18n::set_data_sources(folders);
        let vfs = vfs.clone();
        ta_ui::i18n::set_game_words(Some(Arc::new(move |code: &str| ta_data::lang::own(&vfs, code))));
    }

    /// Their digests, in load order (waiting for them if they are not done).
    fn digests_now(&self) -> &[([u8; 16], [u8; 16])] {
        self.digests.get_or_init(|| {
            let worker = self.worker.lock().ok().and_then(|mut w| w.take());
            worker.and_then(|w| w.join().ok()).unwrap_or_else(|| digests(&self.mods))
        })
    }

    /// What a record made now keeps of them all (waiting for their digests if they are not done).
    pub fn record(&self) -> Vec<RecordMod> {
        self.mods.iter().zip(self.digests_now()).map(|(m, (digest, _))| as_record(m, *digest)).collect()
    }

    /// What a record of the battle `setup` keeps of them: every mod but those that count only where
    /// a battle seats one of their computer players and that this one does not, unless a mod it
    /// keeps depends on one (the record's mods, put back on, must mount: `resolve_load_order`).
    pub fn record_for(&self, setup: &crate::setup::GameSetup) -> Vec<RecordMod> {
        let kept = kept_for(&self.mods, &self.seated_only, &setup.seated_mods());
        self.record().into_iter().zip(kept).filter(|(_, kept)| *kept).map(|(m, _)| m).collect()
    }

    /// The mods that are the game's data wherever they are on: all but those that count only where
    /// a battle seats one of their computer players (what a lobby refusing another's data names).
    pub fn counted(&self) -> Vec<RecordMod> {
        self.record().into_iter().zip(self.seated_only.iter()).filter(|(_, only)| !**only).map(|(m, _)| m).collect()
    }

    /// The ids of the mods that count only where a battle seats one of their computer players
    /// (`ta_vfs::mods::counts_only_where_seated`): the game's data leaves them out.
    pub fn seated_only(&self) -> std::collections::BTreeSet<String> {
        self.mods.iter().zip(self.seated_only.iter()).filter(|(_, only)| **only).map(|(m, _)| m.manifest.id.clone()).collect()
    }

    /// Whether the mod `id` in play counts only where a battle seats one of its computer players.
    pub fn counts_only_where_seated(&self, id: &str) -> bool {
        self.mods.iter().zip(self.seated_only.iter()).any(|(m, only)| *only && m.manifest.id == id)
    }

    /// `battle`, a record's data hash of the battle `setup` (its rules, map and mission), with the
    /// mods it seats computer players of that count only where seated: each by its digest, or as
    /// not in play (a record seating one opened without it is not this battle). As it is for a
    /// battle that seats none, or only computer players of mods that count wherever they are on
    /// (the game's data has those).
    pub fn seated_digest(&self, battle: u64, setup: &crate::setup::GameSetup) -> u64 {
        use sha2::{Digest, Sha256};
        let seated: Vec<(&str, Option<usize>)> = setup.seated_mods().into_iter().filter_map(|id| match self.mods.iter().position(|m| m.manifest.id == id) {
            Some(i) if self.seated_only[i] => Some((id, Some(i))),
            Some(_) => None,
            None => Some((id, None)),
        }).collect();
        if seated.is_empty() {
            return battle;
        }
        let digests = self.digests_now();
        let mut hash = Sha256::new();
        hash.update(b"TA Reborn battle and its computer players' mods v1\0");
        hash.update(battle.to_le_bytes());
        for (id, index) in seated {
            hash.update((id.len() as u64).to_le_bytes());
            hash.update(id.as_bytes());
            match index.and_then(|i| digests.get(i)) {
                Some((digest, _)) => { hash.update([1]); hash.update(digest); }
                None => hash.update([0]),
            }
        }
        u64::from_le_bytes(hash.finalize()[..8].try_into().expect("eight bytes"))
    }

    /// What multiplayer peers compare, the game's data without its maps (`network`, `ta_data`'s
    /// `Compatibility::network`), with these mods' computer players when any brings one: what a
    /// battle goes by of each (`ta_vfs::mods::computer_players_identity`, from its manifest, which
    /// the game's data leaves out) and its module as a battle reads it, from its own mod's files
    /// (`vfs`), read once. Two players whose copies of a mod differ only there would otherwise
    /// start other modules, or settle a seat's options otherwise, and fall out of step.
    pub fn network_hash(&self, network: u64, vfs: &ta_vfs::Vfs) -> u64 {
        use sha2::{Digest, Sha256};
        let computers = self.computers_digest.get_or_init(|| {
            // (Those of mods that count only where seated: a lobby checks them seat by seat.)
            let bringing: Vec<&ModInfo> = self.mods.iter().zip(self.seated_only.iter()).filter(|(m, only)| !**only && !m.manifest.computer_players.is_empty()).map(|(m, _)| m).collect();
            if bringing.is_empty() {
                return None;
            }
            let mut hash = Sha256::new();
            hash.update(b"TA Reborn computer players v1\0");
            let feed = |hash: &mut Sha256, bytes: &[u8]| {
                hash.update((bytes.len() as u64).to_le_bytes());
                hash.update(bytes);
            };
            for m in bringing {
                feed(&mut hash, m.manifest.id.as_bytes());
                feed(&mut hash, &ta_vfs::mods::computer_players_identity(&m.manifest.computer_players));
                for player in &m.manifest.computer_players {
                    match player.module_path().map(|path| vfs.read_layer(&m.manifest.id, &path)) {
                        Some(Ok(module)) => feed(&mut hash, &Sha256::digest(&module)),
                        Some(Err(_)) => feed(&mut hash, b"unreadable"),
                        None => feed(&mut hash, b""),
                    }
                }
            }
            Some(hash.finalize().into())
        });
        // (As it always was when no mod brings one.)
        let Some(computers) = computers else { return network };
        let mut hash = Sha256::new();
        hash.update(b"TA Reborn network inputs and computer players v1\0");
        hash.update(network.to_le_bytes());
        hash.update(computers);
        u64::from_le_bytes(hash.finalize()[..8].try_into().expect("eight bytes"))
    }

    /// Their digests by the rule records were made with before, by id: those done (none while
    /// they are being worked out, as [`InPlay::known`] has them unknown).
    pub fn earlier(&self) -> Vec<(String, [u8; 16])> {
        // (`known` takes them in once they are done.)
        let _ = self.known();
        let Some(digests) = self.digests.get() else { return Vec::new() };
        self.mods.iter().zip(digests).filter(|(_, (_, before))| *before != [0; 16]).map(|(m, (_, before))| (m.manifest.id.clone(), *before)).collect()
    }

    /// The same, now: their digests if they are done, unknown if not (for a list, which must not
    /// wait).
    pub fn known(&self) -> Vec<RecordMod> {
        if self.digests.get().is_none() {
            let done = self.worker.lock().map_or(true, |w| w.as_ref().is_none_or(|w| w.is_finished()));
            if !done {
                return self.mods.iter().map(|m| as_record(m, [0; 16])).collect();
            }
        }
        self.record()
    }

    /// Whether the mod `id` in play gives a battle nothing (translations, a menu theme): by its
    /// files' names, known before its digest is worked out.
    pub fn gives_nothing(&self, id: &str) -> bool {
        self.mods.iter().zip(self.nothing.iter()).any(|(m, nothing)| *nothing && m.manifest.id == id)
    }

    /// What the mod `id` in play asks of the mods on with it: its manifest's `depends` and
    /// `conflicts` (a record's mods put back keep a mod on only with them,
    /// `ModCheck::load_order`; the mods kept on are among those in play). `None` for a mod not in
    /// play.
    pub fn ties(&self, id: &str) -> Option<ta_config::records::mods::Ties> {
        self.mods.iter().find(|m| m.manifest.id == id).map(|m| ta_config::records::mods::Ties { depends: m.manifest.depends.clone(), conflicts: m.manifest.conflicts.clone() })
    }
}

/// Which of `mods` (in load order; `seated_only[i]`: whether mod i counts only where seated) a
/// record of a battle seating the computer players of the mods `seated` keeps: those that count
/// wherever they are on, those it seats, and what the mods kept depend on, all the way down.
fn kept_for(mods: &[ModInfo], seated_only: &[bool], seated: &[&str]) -> Vec<bool> {
    let mut kept: Vec<bool> = mods.iter().zip(seated_only).map(|(m, only)| !*only || seated.contains(&m.manifest.id.as_str())).collect();
    loop {
        let wanted: Vec<usize> = (0..mods.len())
            .filter(|&i| kept[i])
            .flat_map(|i| mods[i].manifest.depends.iter())
            .filter_map(|dep| mods.iter().position(|m| m.manifest.id == *dep))
            .filter(|&j| !kept[j])
            .collect();
        if wanted.is_empty() {
            return kept;
        }
        for j in wanted {
            kept[j] = true;
        }
    }
}

fn as_record(m: &ModInfo, digest: [u8; 16]) -> RecordMod {
    RecordMod { id: m.manifest.id.clone(), name: m.manifest.name.clone(), version: m.manifest.version.clone(), digest }
}

fn digests(mods: &[ModInfo]) -> Vec<([u8; 16], [u8; 16])> {
    let start = std::time::Instant::now();
    let digests = mods.iter().map(|m| ta_vfs::mods::content_digests(m).unwrap_or_else(|e| {
        log::warn!("mod {}: its files could not be read for its digest: {e}", m.manifest.id);
        ([0; 16], [0; 16])
    })).collect();
    if !mods.is_empty() {
        log::info!("mods' digests in {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
    digests
}

/// Every mod installed (on or off), as a record names them (their digests unknown: those off are
/// told by their version).
pub fn installed(settings: &ta_config::Config) -> Vec<RecordMod> {
    let app_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let folders = ta_vfs::mods::default_folders(app_dir.as_deref(), &ta_config::config_dir(), settings.mods.extra_dir.as_deref());
    ta_vfs::mods::scan_folders(&folders).0.iter().map(|m| as_record(m, [0; 16])).collect()
}

/// What a saved game or replay is to the game of now.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// Its battle's data is today's (its data hash): it plays back as it was.
    pub data: bool,
    /// Made by this simulation (a saved game can carry on only then; a replay of another plays
    /// approximately).
    pub simulation: bool,
    /// Its mods against today's (`None`: made before records kept their mods).
    pub mods: Option<ModCheck>,
}

impl Verdict {
    /// A saved game's or replay's facts against `assets`' data and mods, and the mods `installed`.
    pub fn of(version: u32, metadata: Option<&ta_config::records::RecordMetadata>, data_hash: u64, setup: &crate::setup::GameSetup, mods: Option<&[RecordMod]>, assets: &crate::setup::Assets, installed: &[RecordMod]) -> Verdict {
        let recorded = metadata.map_or(data_hash, |m| m.match_data_hash);
        Verdict {
            data: recorded == assets.expected_record_hash(version, setup),
            simulation: ta_config::records::simulation_compatible(version, metadata),
            mods: mods.map(|mods| ta_config::records::mods::check_against(mods, &assets.mods.known(), installed, &assets.mods.earlier()).knowing_what_gives_nothing(|id| assets.mods.gives_nothing(id)).knowing_what_counts_only_where_seated(|id| assets.mods.counts_only_where_seated(id))),
        }
    }

    /// Opened as it is, nothing asked: its data is today's (a replay of another simulation is
    /// watched approximately, as before).
    pub fn opens(&self) -> bool {
        self.data
    }
}

/// The arguments the game starts again with to open `record` (`replay`: watch it): those that
/// choose the install, the profile and a capture of the first run, the rest left behind (what it
/// was opened with, a battle to start...).
pub fn restart_args(original: impl IntoIterator<Item = OsString>, record: &Path, replay: bool) -> Vec<OsString> {
    let mut args = kept_args(original);
    args.push(if replay { "--replay" } else { "--load" }.into());
    args.push(record.as_os_str().to_os_string());
    args
}

/// Of the arguments the game was started with, those a game started again keeps: the install,
/// the profile and a capture of the first run.
fn kept_args(original: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    const KEPT: &[&str] = &["--profile", "--game-dir", "--screenshot", "--frames"];
    let mut args: Vec<OsString> = Vec::new();
    let mut original = original.into_iter().skip(1);
    while let Some(arg) = original.next() {
        let text = arg.to_string_lossy().to_string();
        let (name, value) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name.to_string(), Some(OsString::from(value))),
            _ => (text.clone(), None),
        };
        if KEPT.contains(&name.as_str()) {
            args.push(name.into());
            if let Some(value) = value.or_else(|| original.next()) {
                args.push(value);
            }
        }
    }
    args
}

/// The interface's scripted input of a capture (left out of a game started again: it was this
/// run's).
const SCRIPTED_INPUT: &[&str] = &["TA_UI_CLICKS", "TA_UI_TEXT", "TA_UI_KEYS", "TA_UI_PAD", "TA_UI_HOVER", "TA_UI_MOUSE"];

/// Starts the game again (it opens `record`; `replay`: to watch); the caller then closes this one.
pub fn restart(record: &Path, replay: bool) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut command = std::process::Command::new(exe);
    command.args(restart_args(std::env::args_os(), record, replay));
    for name in SCRIPTED_INPUT {
        command.env_remove(name);
    }
    no_console(&mut command);
    // (The launcher that started this game follows the new one: `ta_config::running`.)
    let root = ta_config::running::profile_root();
    ta_config::running::mark_restart(&root);
    command.spawn().map(|_| ()).inspect_err(|_| {
        ta_config::running::take_restart(&root);
    })
}

/// Starts the game again joining the multiplayer game at `address` (`password`: its password,
/// handed over as `--join` takes it); the caller then closes this one.
pub fn restart_to_join(address: &str, password: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut command = std::process::Command::new(exe);
    let mut args = kept_args(std::env::args_os());
    args.extend([OsString::from("--join"), OsString::from(address)]);
    command.args(args);
    for name in SCRIPTED_INPUT {
        command.env_remove(name);
    }
    if password.is_empty() {
        command.env_remove("TA_LOBBY_PASSWORD");
    } else {
        command.env("TA_LOBBY_PASSWORD", password);
    }
    no_console(&mut command);
    // (The launcher that started this game follows the new one: `ta_config::running`.)
    let root = ta_config::running::profile_root();
    ta_config::running::mark_restart(&root);
    command.spawn().map(|_| ()).inspect_err(|_| {
        ta_config::running::take_restart(&root);
    })
}

/// The launcher beside the game, on its Mods page at the mod `id` (to get it there): started, or,
/// where one runs already, asked to show it.
pub fn open_launcher_on(id: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let name = if cfg!(windows) { "ta-launcher.exe" } else { "ta-launcher" };
    let launcher: PathBuf = exe.parent().map(|dir| dir.join(name)).unwrap_or_else(|| PathBuf::from(name));
    if !launcher.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, launcher.display().to_string()));
    }
    let mut command = std::process::Command::new(launcher);
    command.args(["--mod", id]);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    command.spawn().map(|_| ())
}

/// (The game is a console program: started from a game that has none, it would open one.)
fn no_console(command: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_keeps_what_its_mods_depend_on_though_it_counts_only_where_seated() {
        let m = |id: &str, depends: &[&str]| {
            let mut manifest: ta_vfs::mods::ModManifest = toml::from_str(&format!("id = \"{id}\"\nname = \"{id}\"\n")).unwrap();
            manifest.depends = depends.iter().map(|d| d.to_string()).collect();
            ModInfo { manifest, path: PathBuf::from(id), kind: ta_vfs::mods::ModKind::Directory }
        };
        // `tuned` depends on `bots`, whose computer players this battle does not seat; `spare`
        // counts only where seated too, and nothing needs it; `base` needs `tuned`.
        let mods = [m("bots", &[]), m("spare", &[]), m("tuned", &["bots"]), m("base", &["tuned"])];
        let only = [true, true, false, false];
        assert_eq!(kept_for(&mods, &only, &[]), [true, false, true, true]);
        // Seated, a mod is kept whatever needs it; a chain of them is followed all the way down.
        assert_eq!(kept_for(&mods, &only, &["spare"]), [true, true, true, true]);
        let chain = [m("a", &[]), m("b", &["a"]), m("c", &["b"])];
        assert_eq!(kept_for(&chain, &[true, true, false], &[]), [true, true, true]);
        assert_eq!(kept_for(&chain, &[true, true, true], &[]), [false, false, false]);
    }

    #[test]
    fn starting_again_keeps_the_install_and_profile_and_opens_the_record() {
        let original = ["ta-reborn", "--game-dir", "C:\\TA", "--profile=abc", "--map", "Coast To Coast", "--load", "old.tasav", "--skip-intro"].map(OsString::from);
        let args = restart_args(original, Path::new("D:\\saves\\new.tasav"), false);
        assert_eq!(args, ["--game-dir", "C:\\TA", "--profile", "abc", "--load", "D:\\saves\\new.tasav"].map(OsString::from));
        let replay = restart_args(["ta-reborn".into(), "x.tarep".into()], Path::new("x.tarep"), true);
        assert_eq!(replay, ["--replay", "x.tarep"].map(OsString::from), "what it was opened with is left behind");
    }

    #[test]
    fn records_made_now_name_the_mods_in_play_in_their_order() {
        let root = std::env::temp_dir().join(format!("ta-in-play-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut mods = Vec::new();
        for (id, version) in [("b", "2.0"), ("a", "")] {
            let dir = root.join(id);
            std::fs::create_dir_all(dir.join("units")).unwrap();
            std::fs::write(dir.join("mod.toml"), format!("id = \"{id}\"\nname = \"Mod {id}\"\nversion = \"{version}\"\n")).unwrap();
            std::fs::write(dir.join("units/x.fbi"), id).unwrap();
            mods.push(ta_vfs::mods::read_mod(&dir).unwrap().unwrap());
        }
        let in_play = InPlay::new(mods);
        let record = in_play.record();
        assert_eq!(record.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.version.as_str())).collect::<Vec<_>>(), [("b", "Mod b", "2.0"), ("a", "Mod a", "")]);
        assert!(record.iter().all(RecordMod::digest_known) && record[0].digest != record[1].digest);
        assert_eq!(in_play.known(), record);
        assert!(InPlay::default().record().is_empty(), "no mods: none named");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The mods in play give their ties by id: a record's mods put back keep translations that
    /// depend on a gameplay mod only with it.
    #[test]
    fn the_mods_in_play_tell_what_they_depend_on() {
        let root = std::env::temp_dir().join(format!("ta-record-ties-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut mods = Vec::new();
        for (id, file, more) in [("gameplay", "units/tank.fbi", ""), ("translations", "lang/de.toml", "depends = [\"gameplay\"]\nconflicts = [\"rival\"]\n")] {
            let folder = root.join(id);
            std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.join(file), "[strings]\n").unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n{more}")).unwrap();
            mods.push(ta_vfs::mods::read_mod(&folder).unwrap().unwrap());
        }
        let in_play = InPlay::new(mods);
        let ties = in_play.ties("translations").unwrap();
        assert_eq!((ties.depends, ties.conflicts), (vec!["gameplay".to_string()], vec!["rival".to_string()]));
        assert!(in_play.ties("elsewhere").is_none());
        let on = in_play.record();
        let without = ta_config::records::mods::check(&[], &on, &on);
        assert!(without.load_order(|id| in_play.ties(id)).is_empty(), "made without mods: both off");
        let with = ta_config::records::mods::check(&on[..1], &on, &on);
        assert!(with.matches(), "the translations give nothing: nothing asked");
        assert_eq!(with.load_order(|id| in_play.ties(id)), ["gameplay", "translations"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A record made with a mod of translations alone opens without it, nothing asked: its
    /// battle's data is the same, and no mod it needs is missing (the mod is named by the digest
    /// of nothing). A mod with a unit file as well as translations is still needed.
    #[test]
    fn a_record_made_with_translations_alone_opens_without_them() {
        let root = std::env::temp_dir().join(format!("ta-record-nothing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, text: &str| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        put("base/units/armcom.fbi", "[UNITINFO]{UnitName=ARMCOM;Name=Commander;}");
        put("base/maps/battle.tnt", "terrain");
        put("base/maps/battle.ota", "[GlobalHeader]{missionname=Battle;numplayers=2;}");
        put("words/mod.toml", "id = \"words\"\nname = \"Words\"\nversion = \"1\"\n");
        put("words/lang/de.toml", "[strings]\n\"Commander\" = \"Kommandant\"\n");
        put("unit/mod.toml", "id = \"unit\"\nname = \"Unit\"\nversion = \"1\"\n");
        put("unit/lang/de.toml", "[strings]\n\"Tank\" = \"Panzer\"\n");
        put("unit/units/tank.fbi", "[UNITINFO]{UnitName=TANK;Name=Tank;}");
        // (The game's data with these mods on, as the game mounts it.)
        let assets = |ids: &[&str]| {
            let mut vfs = ta_vfs::Vfs::new();
            vfs.mount_mod_dir(&root.join("base"), "base").unwrap();
            let mut mods = Vec::new();
            for id in ids {
                vfs.mount_mod_dir(&root.join(id), id).unwrap();
                mods.push(ta_vfs::mods::read_mod(&root.join(id)).unwrap().unwrap());
            }
            let vfs = Arc::new(vfs);
            let data = Arc::new(ta_data::GameData::load(&vfs));
            let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
            let compatibility = ta_data::Compatibility::load(&vfs);
            let maps = crate::setup::MapEntry::catalogue(&vfs);
            crate::setup::Assets { vfs, data, types, maps: maps.clone(), selectable_maps: maps, campaigns: Vec::new(), data_hash: compatibility.global(), compatibility, mods: InPlay::new(mods) }
        };
        let setup = crate::setup::GameSetup { map: "battle".into(), players: Vec::new(), local_player: None, seed: 1, mission: None, rules: Default::default(), conquest: None, scenario: None };
        let without = assets(&[]);
        let words = assets(&["words"]);
        assert!(words.mods.gives_nothing("words"), "known at once");
        assert_eq!(words.mods.record()[0].digest, ta_config::records::mods::GIVES_NOTHING, "the digest of nothing");
        for (id, with) in [("words", words), ("unit", assets(&["unit"]))] {
            // Recorded with it, opened without it (nor installed).
            let recorded = with.mods.record();
            let verdict = Verdict::of(ta_config::RECORD_VERSION, None, with.record_data_hash(&setup), &setup, Some(&recorded), &without, &[]);
            let check = verdict.mods.clone().expect("a record naming its mods");
            let opens = id == "words";
            assert_eq!(verdict.opens(), opens, "{id}: the battle's data without it");
            assert_eq!(check.matches(), opens, "{id}: {check:?}");
            assert_eq!(check.missing().count(), usize::from(!opens), "{id}: needed or not");
            // Recorded without it, opened with it on.
            let verdict = Verdict::of(ta_config::RECORD_VERSION, None, without.record_data_hash(&setup), &setup, Some(&[]), &with, &with.mods.record());
            assert_eq!(verdict.opens() && verdict.mods.as_ref().unwrap().matches(), opens, "{id} on: {:?}", verdict.mods);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
