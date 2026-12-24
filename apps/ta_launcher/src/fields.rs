//! Where the battlefields are: on the game's own maps and TA Reborn's, else among the mods a battle was
//! fought with (a map pack's, a conversion's, those made from Supreme Commander's). A mod's files are opened
//! for one map of it at a time and let go of at once, and not while a mod's folder is being moved: an open
//! archive would keep it where it is ([`ta_vfs::package::replacing`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use ta_vfs::mods::{ModInfo, ModKind};
use ta_vfs::{Vfs, package};

use crate::modlist::ModList;

/// A battlefield: its map, by its file's name, and the ids of the mods it was fought with, in the order they
/// loaded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub map: String,
    pub mods: Vec<String>,
}

impl Field {
    /// A map of the game's own, or of TA Reborn's.
    pub fn own(map: impl Into<String>) -> Field {
        Field { map: map.into(), mods: Vec::new() }
    }

    /// Those of its mods that are here.
    pub fn packs(&self, mods: &ModList) -> Vec<ModInfo> {
        self.mods.iter().filter_map(|id| mods.get(id)).map(|found| found.info.clone()).collect()
    }
}

/// What a picture of `map` is kept by, wherever the map is found: in the game (nothing, for a map of its own:
/// they do not change) or among TA Reborn's (its file's size and time); and, last, among the battle's mods
/// `packs` (theirs: a mod updated is pictured anew).
pub fn stamps(builtin: Option<&Path>, map: &str, packs: &[ModInfo]) -> Vec<String> {
    let modded = (!packs.is_empty()).then(|| packs.iter().map(|pack| {
        let archives = match pack.kind {
            ModKind::Archive => vec![pack.path.clone()],
            ModKind::Directory => ta_vfs::archive_files(&pack.path).unwrap_or_default(),
        };
        let loose = crate::hero::stamp(Some(&pack.path), map);
        let marks: Vec<String> = archives.iter().map(|archive| crate::hero::size_and_time(archive)).chain([loose]).collect();
        format!("{}@{}:{}", pack.manifest.id, pack.manifest.version, marks.join(","))
    }).collect::<Vec<_>>().join("|"));
    std::iter::once(crate::hero::stamp(builtin, map)).chain(modded).collect()
}

/// The files the maps of one install are read from. The game's own are opened once, for as long as this is
/// kept.
pub struct Files {
    root: PathBuf,
    builtin: Option<PathBuf>,
    game: Option<Vfs>,
}

impl Files {
    pub fn new(root: &Path, builtin: Option<PathBuf>) -> Files {
        Files { root: root.to_path_buf(), builtin, game: None }
    }

    /// Has `map` read, with the game's files round it: the game's own and TA Reborn's, or, where they have
    /// no such map, with the mods `packs` over them (`read` is told so). None: there is no such map here.
    pub fn read<T>(&mut self, map: &str, packs: &[ModInfo], read: impl FnOnce(&Vfs, bool) -> T) -> anyhow::Result<Option<T>> {
        let path = format!("maps/{map}.tnt");
        let game = match self.game.take() {
            Some(game) => game,
            None => self.open()?,
        };
        if packs.is_empty() || game.exists(&path) {
            let read = game.exists(&path).then(|| read(&game, false));
            self.game = Some(game);
            return Ok(read);
        }
        while package::replacing() {
            std::thread::sleep(Duration::from_millis(20));
        }
        // (The mods over the game's own files, and all of them let go of together.)
        let mut files = game;
        for pack in packs {
            if let Err(error) = crate::maps::mount(&mut files, pack) {
                log::info!("a battlefield of {}: {error:#}", pack.manifest.id);
            }
        }
        Ok(files.exists(&path).then(|| read(&files, true)))
    }

    /// The game's own files, and TA Reborn's over them.
    fn open(&self) -> anyhow::Result<Vfs> {
        let mut game = Vfs::new();
        game.mount_game_dir(&self.root, "base")?;
        if let Some(dir) = &self.builtin
            && let Err(error) = game.mount_mod_dir(dir, ta_vfs::BUILTIN_LAYER)
        {
            log::warn!("TA Reborn's own maps: {error}");
        }
        Ok(game)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A mod's folder `id` in `mods`, holding the maps `maps`, loose or in an archive.
    pub(crate) fn map_pack(mods: &Path, id: &str, maps: &[&str], archive: bool) -> ModInfo {
        let folder = mods.join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n")).unwrap();
        let terrain = crate::maps::tests::terrain();
        let files: Vec<(String, &[u8])> = maps.iter().map(|map| (format!("maps/{map}.tnt"), terrain.as_slice())).collect();
        if archive {
            ta_vfs::test_archive::write(&folder.join("maps.ufo"), &files.iter().map(|(path, bytes)| (path.as_str(), *bytes)).collect::<Vec<_>>());
        } else {
            std::fs::create_dir_all(folder.join("maps")).unwrap();
            for (path, bytes) in &files { std::fs::write(folder.join(path), bytes).unwrap(); }
        }
        ta_vfs::mods::read_mod(&folder).unwrap().unwrap()
    }

    /// A map is read from the game where the game has it; else from the battle's mods, whichever of them it
    /// is in, loose or in an archive; and nothing of a mod's is held open after: its folder can be moved.
    #[test]
    fn a_map_is_found_in_the_game_or_in_the_battles_mods() {
        let folder = std::env::temp_dir().join(format!("ta_launcher_fields_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (game, mods) = (folder.join("game"), folder.join("mods"));
        std::fs::create_dir_all(game.join("maps")).unwrap();
        std::fs::write(game.join("maps/Meadow.tnt"), crate::maps::tests::terrain()).unwrap();
        let packs = [map_pack(&mods, "pack", &["Marsh"], true), map_pack(&mods, "mine", &["Meadow", "Moor"], false)];
        let mut files = Files::new(&game, None);
        let mut found = |map: &str, packs: &[ModInfo]| {
            files.read(map, packs, |vfs, modded| (modded, vfs.origin(&format!("maps/{map}.tnt")).unwrap().layer.clone())).unwrap()
        };
        assert_eq!(found("Meadow", &packs), Some((false, "base".into())), "the game's own, whatever mods were on");
        assert_eq!(found("Marsh", &packs), Some((true, "pack".into())));
        assert_eq!(found("moor", &packs), Some((true, "mine".into())), "whatever its case");
        assert_eq!(found("Marsh", &packs[1..]), None, "fought without the mod it is in");
        assert_eq!(found("Marsh", &[]), None);
        assert_eq!(found("Meadow", &[]), Some((false, "base".into())), "the game's files opened again");
        for pack in &packs {
            std::fs::rename(&pack.path, pack.path.with_extension("moved")).expect("held open by nobody");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A picture of a mod's map is another once the mod is updated, and one of the game's own is not.
    #[test]
    fn a_picture_goes_by_the_mods_files() {
        let folder = std::env::temp_dir().join(format!("ta_launcher_fields_stamps_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let packs = [map_pack(&folder, "pack", &["Marsh"], true), map_pack(&folder, "mine", &["Moor"], false)];
        let before = stamps(None, "Moor", &packs);
        assert_eq!((before.len(), before[0].as_str()), (2, ""), "{before:?}");
        assert_eq!(stamps(None, "Moor", &packs), before);
        assert_eq!(stamps(None, "Moor", &[]), before[..1]);
        std::fs::write(folder.join("mine/maps/Moor.tnt"), b"another moor").unwrap();
        let loose = stamps(None, "Moor", &packs);
        assert_ne!(loose[1], before[1], "the map edited");
        std::fs::write(folder.join("pack/maps.ufo"), b"another pack").unwrap();
        assert_ne!(stamps(None, "Moor", &packs)[1], loose[1]);
        assert_eq!(stamps(None, "Moor", &packs)[0], before[0]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
