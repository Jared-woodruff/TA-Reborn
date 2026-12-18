//! A mod's name and description as the launcher shows them: in the player's language where the
//! mod's own `lang/<code>.toml` translates them (by the words its `mod.toml` has, as the game's
//! data is translated: `ta_data::lang`). Read from the installed mods' folders as the mods are
//! looked through ([`learn`], with each scan: again after the language changes), never from the
//! network.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, RwLock};

use ta_vfs::mods::{ModInfo, ModKind, ModManifest};

/// Each mod's translations of its own name and description into the language in use: by its
/// id, then by the English its manifest has.
static WORDS: RwLock<Option<HashMap<String, HashMap<String, &'static str>>>> = RwLock::new(None);

/// What the mods `mods` (those installed) call themselves in the language in use, from their
/// `lang/` folders; in English, or the pseudo-language, nothing.
pub fn learn(mods: &[&ModInfo]) {
    let code = ta_ui::i18n::language();
    let mut words = HashMap::new();
    if !code.is_empty() && code != ta_ui::i18n::PSEUDO_CODE {
        for info in mods {
            let own = own_words(info, &code);
            if !own.is_empty() {
                words.insert(info.manifest.id.clone(), own);
            }
        }
    }
    if let Ok(mut guard) = WORDS.write() {
        *guard = Some(words);
    }
}

/// A mod's name and description as its own `lang/<code>.toml` translates them, by the English its
/// manifest has, and its computer players' names and descriptions (none for a mod that is an
/// archive: its folder is not one).
fn own_words(info: &ModInfo, code: &str) -> HashMap<String, &'static str> {
    if info.kind != ModKind::Directory {
        return HashMap::new();
    }
    let translated = ta_data::lang::of_mod(&info.path, code);
    let computers = info.manifest.computer_players.iter().flat_map(|p| [p.name.trim(), p.description.trim()]);
    [info.manifest.name.trim(), info.manifest.description.trim()]
        .into_iter()
        .chain(computers)
        .filter(|english| !english.is_empty())
        .filter_map(|english| translated.get(english).map(|words| (english.to_string(), kept(words))))
        .collect()
}

/// `english` (a mod's name or description, as its manifest has it) as mod `id`'s own language
/// files put it in the language in use; none where they do not.
pub fn translated(id: &str, english: &str) -> Option<&'static str> {
    let guard = WORDS.read().ok()?;
    guard.as_ref()?.get(id)?.get(english.trim()).copied()
}

/// Words of mod `id`'s own (a computer player's name or description), as it puts them in the
/// language in use (as its manifest has them where it does not).
pub fn own<'a>(id: &str, english: &'a str) -> &'a str {
    translated(id, english).unwrap_or(english)
}

/// A mod's name, as it puts it in the language in use (as its manifest has it where it does not).
pub fn name(manifest: &ModManifest) -> &str {
    translated(&manifest.id, &manifest.name).unwrap_or(&manifest.name)
}

/// A mod's description, as it puts it in the language in use (else as the interface's own
/// languages translate it, if they do: the words of TA Reborn's own mods).
pub fn description(manifest: &ModManifest) -> &str {
    translated(&manifest.id, &manifest.description).unwrap_or_else(|| ta_ui::i18n::t(&manifest.description))
}

/// A mod's translation, kept for the program's life once however often it is read (each scan
/// reads the files again).
fn kept(text: &str) -> &'static str {
    static KEPT: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_with(Default::default);
    if let Some(&known) = kept.get(text) {
        return known;
    }
    let made: &'static str = Box::leak(text.to_string().into_boxed_str());
    kept.insert(made);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(dir: &std::path::Path, id: &str, name: &str, description: &str) -> ModInfo {
        let folder = dir.join(id);
        std::fs::create_dir_all(folder.join("lang")).unwrap();
        let manifest = ModManifest { id: id.into(), name: name.into(), description: description.into(), ..Default::default() };
        ModInfo { manifest, path: folder, kind: ModKind::Directory }
    }

    #[test]
    fn a_mod_names_itself_in_the_players_language_from_its_own_files() {
        let dir = std::env::temp_dir().join(format!("ta_mod_words_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mine = installed(&dir, "tanks", "Heavy Tanks", "More tanks for both sides.");
        std::fs::write(
            mine.path.join("lang/de.toml"),
            "[strings]\n\"Heavy Tanks\" = \"Schwere Panzer\"\n\"More tanks for both sides.\" = \"Mehr Panzer für beide Seiten.\"\n\"Commander\" = \"Kommandant\"\n",
        )
        .unwrap();
        let words = own_words(&mine, "de");
        assert_eq!(words.len(), 2, "its name and description, not the data's words: {words:?}");
        assert_eq!(words.get("Heavy Tanks"), Some(&"Schwere Panzer"));
        assert_eq!(words.get("More tanks for both sides."), Some(&"Mehr Panzer für beide Seiten."));
        assert!(own_words(&mine, "fr").is_empty(), "no French");
        let other = installed(&dir, "other", "Heavy Tanks", "Not translated.");
        assert!(own_words(&other, "de").is_empty(), "another mod's files say nothing of this one");
        let archive = ModInfo { kind: ModKind::Archive, ..mine.clone() };
        assert!(own_words(&archive, "de").is_empty());
        // (The interface is in English here: the manifests' words.)
        learn(&[&mine, &other]);
        assert_eq!((name(&mine.manifest), description(&mine.manifest)), ("Heavy Tanks", "More tanks for both sides."));
        std::fs::remove_dir_all(&dir).ok();
    }
}
