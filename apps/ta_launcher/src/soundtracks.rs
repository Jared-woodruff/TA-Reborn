//! The soundtracks the mods that are on bring beside TA's music (`ta_data::soundtrack`: Forged
//! Alliance's, imported, and any mod's `music/<folder>/soundtrack.toml`), by name, as Settings'
//! SOUNDTRACK offers them: read from the mods' files mounted together, as the game mounts them
//! (a later mod's list of a folder taking the place of an earlier one's), so the names and their
//! order are the game's Options' own. Read once for each set of mods on, not every frame.

use std::path::PathBuf;

use crate::modlist::ModList;

/// The names, and the mods on they were read for (each its id, place and version).
#[derive(Default)]
pub struct Names {
    read_for: Option<Vec<(String, PathBuf, String)>>,
    names: Vec<String>,
}

impl Names {
    /// Read again where the mods on (`enabled`, as `mods` has them) are not those last read.
    pub fn refresh(&mut self, mods: &ModList, enabled: &[String]) {
        let on: Vec<_> = enabled.iter().filter_map(|id| mods.get(id)).collect();
        let key: Vec<(String, PathBuf, String)> = on.iter().map(|m| (m.id().to_string(), m.info.path.clone(), m.info.manifest.version.clone())).collect();
        if self.read_for.as_ref() == Some(&key) {
            return;
        }
        self.names = offered(&on.iter().map(|m| &m.info).collect::<Vec<_>>());
        self.read_for = Some(key);
    }

    /// The soundtracks' names, as their lists give them, in the order of their folders (the
    /// game's).
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// The soundtracks the mods bring that SOUNDTRACK offers (those not in TA's place, with tracks),
/// read from their files mounted together (what of them mounts: the game's log tells what does
/// not).
fn offered(mods: &[&ta_vfs::mods::ModInfo]) -> Vec<String> {
    if mods.is_empty() {
        return Vec::new();
    }
    let mounted = ta_vfs::mods::mount(None, None, mods, &|m| m.manifest.id.clone());
    ta_data::soundtrack::read(&mounted.vfs).into_iter().filter(|s| !s.replaces_ta && !s.tracks.is_empty()).map(|s| s.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod's soundtracks by their names, those in TA's place left out (SOUNDTRACK does not
    /// offer them: they are TA's); read once for the mods on, again once they change; several
    /// mods' as the game reads them, mounted together: by folder, a later mod's list of a folder
    /// in the place of an earlier one's.
    #[test]
    fn the_mods_soundtracks_are_named_as_their_lists_name_them() {
        let dir = std::env::temp_dir().join(format!("ta-launcher-soundtracks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let list = |name: &str, folder: &str, extra: &str| format!("name = \"{name}\"\n{extra}[[track]]\nfile = \"music/{folder}/battle.ogg\"\npart = \"battle\"\n");
        let module = dir.join("ashes");
        std::fs::create_dir_all(module.join("music/ashes")).unwrap();
        std::fs::create_dir_all(module.join("music/core")).unwrap();
        std::fs::write(module.join("mod.toml"), "id = \"ashes\"\nname = \"Ashes\"\n").unwrap();
        std::fs::write(module.join("music/ashes/soundtrack.toml"), list("Ashes of the Core", "ashes", "")).unwrap();
        std::fs::write(module.join("music/core/soundtrack.toml"), list("Core Anthems", "core", "replaces_ta = true\n")).unwrap();
        let later = dir.join("embers");
        std::fs::create_dir_all(later.join("music/ashes")).unwrap();
        std::fs::create_dir_all(later.join("music/amber")).unwrap();
        std::fs::write(later.join("mod.toml"), "id = \"embers\"\nname = \"Embers\"\n").unwrap();
        std::fs::write(later.join("music/ashes/soundtrack.toml"), list("Ashes Remastered", "ashes", "")).unwrap();
        std::fs::write(later.join("music/amber/soundtrack.toml"), list("Amber", "amber", "")).unwrap();
        let mods = ModList::scan(vec![crate::modlist::ModFolder { label: "User folder", path: dir.clone(), exists: true }], &[]);
        let mut names = Names::default();
        names.refresh(&mods, &[]);
        assert!(names.names().is_empty(), "none on");
        names.refresh(&mods, &["ashes".to_string()]);
        assert_eq!(names.names(), ["Ashes of the Core"]);
        names.refresh(&mods, &["ashes".to_string(), "embers".to_string()]);
        assert_eq!(names.names(), ["Amber", "Ashes Remastered"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
