//! The soundtracks the mods that are on bring beside TA's music (`ta_data::soundtrack`: Forged
//! Alliance's, imported, and any mod's `music/<folder>/soundtrack.toml`), by name, as Settings'
//! SOUNDTRACK offers them: read from the mods' files mounted together, as the game mounts them
//! (a later mod's list of a folder taking the place of an earlier one's), so the names and their
//! order are the game's Options' own; in the player's language where the mods on translate them,
//! as the game's `ta_ui::i18n::td` does. Read once for each set of mods on and language, not every
//! frame.

use std::path::PathBuf;

use crate::modlist::ModList;

/// The names, and the mods on and the language they were read for (each mod its id, place and
/// version).
#[derive(Default)]
pub struct Names {
    read_for: Option<(Vec<(String, PathBuf, String)>, String)>,
    names: Vec<String>,
}

impl Names {
    /// Read again where the mods on (`enabled`, as `mods` has them) or the language are not those
    /// last read. The mods are mounted in the game's load order (`ta_vfs::mods::mount_enabled`'s:
    /// what each needs before it, then those it wishes to follow), and none where that order does
    /// not resolve, as the game then mounts none.
    pub fn refresh(&mut self, mods: &ModList, enabled: &[String]) {
        let on: Vec<_> = enabled.iter().filter_map(|id| mods.get(id)).collect();
        let key: Vec<(String, PathBuf, String)> = on.iter().map(|m| (m.id().to_string(), m.info.path.clone(), m.info.manifest.version.clone())).collect();
        let key = (key, ta_ui::i18n::language());
        if self.read_for.as_ref() == Some(&key) {
            return;
        }
        let available: Vec<ta_vfs::mods::ModInfo> = mods.mods.iter().map(|m| m.info.clone()).collect();
        let order = ta_vfs::mods::resolve_load_order(enabled, &available).unwrap_or_default();
        self.names = offered(&order, &key.1);
        self.read_for = Some(key);
    }

    /// The soundtracks' names, as their lists give them or the mods translate them, in the order
    /// of their folders (the game's).
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// The soundtracks the mods bring that SOUNDTRACK offers (those not in TA's place, with tracks),
/// read from their files mounted together (what of them mounts: the game's log tells what does
/// not), in the language `code` where the mods translate their names: their `lang/<code>.toml`,
/// a later mod's word over an earlier one's (`ta_data::lang::merged`, as the game's).
fn offered(mods: &[&ta_vfs::mods::ModInfo], code: &str) -> Vec<String> {
    if mods.is_empty() {
        return Vec::new();
    }
    let mounted = ta_vfs::mods::mount(None, None, mods, &|m| m.manifest.id.clone());
    let names = ta_data::soundtrack::read(&mounted.vfs).into_iter().filter(|s| !s.replaces_ta && !s.tracks.is_empty()).map(|s| s.name);
    let words = if code.is_empty() || code == ta_ui::i18n::PSEUDO_CODE {
        Default::default()
    } else {
        let folders: Vec<PathBuf> = mods.iter().filter(|m| m.kind == ta_vfs::mods::ModKind::Directory).map(|m| m.path.clone()).collect();
        ta_data::lang::merged(&folders, code)
    };
    names.map(|name| words.get(name.trim()).cloned().unwrap_or(name)).collect()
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
        std::fs::write(later.join("music/ashes/soundtrack.toml"), list("Ashes Rekindled", "ashes", "")).unwrap();
        std::fs::write(later.join("music/amber/soundtrack.toml"), list("Amber", "amber", "")).unwrap();
        let mods = ModList::scan(vec![crate::modlist::ModFolder { label: "User folder", path: dir.clone(), exists: true }], &[]);
        let mut names = Names::default();
        names.refresh(&mods, &[]);
        assert!(names.names().is_empty(), "none on");
        names.refresh(&mods, &["ashes".to_string()]);
        assert_eq!(names.names(), ["Ashes of the Core"]);
        names.refresh(&mods, &["ashes".to_string(), "embers".to_string()]);
        assert_eq!(names.names(), ["Amber", "Ashes Rekindled"]);
        // In German where a mod on translates a name (a later mod's word over an earlier one's),
        // as the game's Options show it; as its list gives it where none does.
        std::fs::create_dir_all(module.join("lang")).unwrap();
        std::fs::create_dir_all(later.join("lang")).unwrap();
        std::fs::write(module.join("lang/de.toml"), "[strings]\n\"Amber\" = \"Ambra\"\n\"Ashes Rekindled\" = \"Asche\"\n").unwrap();
        std::fs::write(later.join("lang/de.toml"), "[strings]\n\"Amber\" = \"Bernstein\"\n").unwrap();
        let mods = ModList::scan(vec![crate::modlist::ModFolder { label: "User folder", path: dir.clone(), exists: true }], &[]);
        let on: Vec<_> = ["ashes", "embers"].iter().filter_map(|id| mods.get(id)).map(|m| &m.info).collect();
        assert_eq!(offered(&on, "de"), ["Bernstein", "Asche"]);
        assert_eq!(offered(&on, ""), ["Amber", "Ashes Rekindled"], "English: as their lists give them");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The mods are read in the game's load order, not the settings': a mod that needs another
    /// mounts after it whatever the settings' order, so its list of a folder they share is the one
    /// named; with what it needs off, the game mounts no mod, and no soundtrack is named.
    #[test]
    fn the_soundtracks_are_read_in_the_games_load_order() {
        let dir = std::env::temp_dir().join(format!("ta-launcher-soundtrack-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let list = |name: &str| format!("name = \"{name}\"\n[[track]]\nfile = \"music/shared/battle.ogg\"\npart = \"battle\"\n");
        for (id, extra, name) in [("anthems", "", "Anthems"), ("encore", "depends = [\"anthems\"]\n", "Encore")] {
            std::fs::create_dir_all(dir.join(id).join("music/shared")).unwrap();
            std::fs::write(dir.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\n{extra}")).unwrap();
            std::fs::write(dir.join(id).join("music/shared/soundtrack.toml"), list(name)).unwrap();
        }
        let mods = ModList::scan(vec![crate::modlist::ModFolder { label: "User folder", path: dir.clone(), exists: true }], &[]);
        let mut names = Names::default();
        names.refresh(&mods, &["encore".to_string(), "anthems".to_string()]);
        assert_eq!(names.names(), ["Encore"], "the mod after what it needs, as the game mounts them");
        names.refresh(&mods, &["encore".to_string()]);
        assert!(names.names().is_empty(), "what it needs off: the game mounts none");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
