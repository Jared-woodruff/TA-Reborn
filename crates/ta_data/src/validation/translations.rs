//! A mod's translations of the game's data (its `lang/<code>.toml`, [`crate::lang`]), checked as
//! the game reads them (`lang.*`): files that do not read, languages the game does not speak,
//! translations that are no text or lose a placeholder, and strings no text of the game matches
//! with the mod; and how many strings each language translates ([`super::Own::translations`]).

use std::collections::BTreeSet;
use std::path::Path;

use ta_vfs::Vfs;
use ta_vfs::mods::ModManifest;

use super::{Issue, Own, Report, Severity, Translated};
use crate::lang;
use crate::words::{en, enf, Fill, Words};

/// How many strings a finding names (the rest counted).
const NAMED: usize = 12;

/// How a language's file is named, with the code of every language ([`lang::LANGUAGES`]).
const NAMED_SO: &str = en("Name the file after the language as the game names it: lang/<code>.toml, the code one of de, fr, es, it, pt-BR, nl, sv, da, nb, fi, pl, cs, sk, hu, ro, hr, bg, el, ru, uk, tr, ja, ko, zh-Hans and zh-Hant.");

/// Checks the translations of the folder mod `dir`, its findings on `layer`, against the text the
/// game shows with it (`vfs`: the original game, the mods it needs and the mod, mounted as the
/// game mounts them) and its own name and description: the findings added to `report`, and the
/// strings each language translates to its own counts. Nothing where it has no `lang/` folder.
pub fn check(report: &mut Report, dir: &Path, manifest: &ModManifest, layer: &str, vfs: &Vfs) {
    let files = lang::files(dir);
    if files.is_empty() {
        return;
    }
    let mut shown: Option<BTreeSet<String>> = None;
    let mut translated = Vec::new();
    for (code, path) in &files {
        let at = path.strip_prefix(dir).map_or_else(|_| format!("{}/{code}.toml", lang::FOLDER), |p| p.to_string_lossy().replace('\\', "/"));
        let mut tell = |severity: Severity, what: &str, line: Option<u32>, words: Words, suggestion: &str| {
            report.issues.push(Issue {
                severity, code: what.into(), path: at.clone(), layer: layer.into(), line,
                message: words.english(), words, suggestion: suggestion.into(), ..Issue::default()
            });
        };
        let file = || Fill::name(&at);
        let Some(language) = lang::LANGUAGES.iter().copied().find(|known| known.eq_ignore_ascii_case(code)) else {
            let words = if code.eq_ignore_ascii_case("en") || code.to_ascii_lowercase().starts_with("en-") {
                enf("{file} would translate into English, the data's own language: no player sees it.", [("file", file())])
            } else if let Some(meant) = lang::meant(code) {
                enf("{file} is named for the language {code}, which the game names otherwise: no player sees it. The game names it {meant}.", [("file", file()), ("code", Fill::name(code)), ("meant", Fill::name(meant))])
            } else {
                enf("{file} is named for the language {code}, which the game does not speak: no player sees it.", [("file", file()), ("code", Fill::name(code))])
            };
            let suggestion = if code.eq_ignore_ascii_case("en") || code.to_ascii_lowercase().starts_with("en-") {
                en("Change the English in the data's own files (a unit's Name and Description in its FBI file), or remove the file.")
            } else {
                NAMED_SO
            };
            tell(Severity::Warning, "lang.language", None, words, suggestion);
            continue;
        };
        let read = match lang::read_file(path) {
            Ok(read) => read,
            Err(error) => {
                tell(Severity::Warning, "lang.unreadable", error.line,
                    enf("{file} does not read as a language file ({error}): players see the mod's text untranslated in that language.", [("file", file()), ("error", Fill::Words(Words::raw(error.message)))]),
                    en("Correct the file: TOML saved as UTF-8, its translations under [strings], each written \"English\" = \"Translation\"."));
                continue;
            }
        };
        translated.push(Translated { language: language.to_string(), strings: read.strings.len() as u64 });
        if !read.not_text.is_empty() {
            tell(Severity::Warning, "lang.not_text", None,
                enf("{file} gives strings something other than text, which the game reads past: {strings}.", [("file", file()), ("strings", named(read.not_text.iter().map(String::as_str)))]),
                en("Write each translation in quotes: \"English\" = \"Translation\"."));
        }
        let changed: Vec<&str> = read.strings.iter().filter(|(english, words)| lang::placeholders(english) != lang::placeholders(words)).map(|(english, _)| english.as_str()).collect();
        if !changed.is_empty() {
            tell(Severity::Warning, "lang.placeholders", None,
                enf("{file} translates texts without the placeholders in braces their English has, or with others: {strings}.", [("file", file()), ("strings", named(changed.iter().copied()))]),
                en("Keep each placeholder of the English in its translation, written as it is there."));
        }
        let shown = shown.get_or_insert_with(|| texts(vfs, manifest));
        let unused: Vec<&str> = read.strings.iter().map(|(english, _)| english.trim()).filter(|english| !shown.contains(*english)).collect();
        if !unused.is_empty() {
            tell(Severity::Info, "lang.unused", None,
                enf("{file} translates texts the game does not show with this mod, which are never used: {strings}.", [("file", file()), ("strings", named(unused.iter().copied()))]),
                en("A text is translated by its English as the data has it: correct those strings, or remove them. ta-tools i18n mod lists every text the mod brings."));
        }
    }
    translated.sort_by(|a, b| a.language.cmp(&b.language));
    report.counts.own.get_or_insert_with(Own::default).translations = translated;
}

/// The text the game shows with the mod: its data's, the mod's own name and description, and its
/// computer players' words (their names, options and lines).
fn texts(vfs: &Vfs, manifest: &ModManifest) -> BTreeSet<String> {
    let mut texts: BTreeSet<String> = lang::data_texts(vfs).into_iter().map(|t| t.text).collect();
    texts.extend([manifest.name.trim(), manifest.description.trim()].into_iter().filter(|t| !t.is_empty()).map(str::to_string));
    texts.extend(manifest.computer_players.iter().flat_map(|p| p.words()).map(str::to_string));
    texts
}

/// Strings a finding names: the first [`NAMED`] of them, and how many more.
fn named<'a>(strings: impl Iterator<Item = &'a str>) -> Fill {
    let all: Vec<&str> = strings.collect();
    let mut named: Vec<Fill> = all.iter().take(NAMED).map(|s| Fill::name(format!("\"{s}\""))).collect();
    if all.len() > NAMED {
        named.push(enf("{n} more", [("n", Fill::number(all.len() - NAMED))]).into());
    }
    Fill::List(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod's folder for a test, gone with it.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(tag: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("ta_data_translations_{tag}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn put(&self, path: &str, text: &[u8]) -> &Folder {
            let file = self.0.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
            self
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_modder_is_told_the_code_of_every_language() {
        let (last, others) = lang::LANGUAGES.split_last().unwrap();
        assert!(NAMED_SO.ends_with(&format!("the code one of {} and {last}.", others.join(", "))), "{NAMED_SO}");
    }

    fn checked(dir: &Folder) -> Report {
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&dir.0, "mod:tanks").unwrap();
        let manifest = ModManifest { id: "tanks".into(), name: "Heavy Tanks".into(), description: "More tanks.".into(), ..ModManifest::default() };
        let mut report = Report { complete: true, ..Report::default() };
        check(&mut report, &dir.0, &manifest, "mod:tanks", &vfs);
        report
    }

    #[test]
    fn a_mods_translations_are_counted_and_their_faults_told() {
        let dir = Folder::new("faults");
        dir.put("units/tank.fbi", b"[UNITINFO]\n{\nUnitName=TANK;\nName=Heavy Tank;\nDescription=Slow Assault Tank;\n}\n")
            .put("lang/de.toml", "[strings]\n\"Heavy Tank\" = \"Schwerer Panzer\"\n\"Slow Assault Tank\" = \"Langsamer Sturmpanzer\"\n\"Heavy Tanks\" = \"Schwere Panzer\"\n\"Old Name\" = \"Alter Name\"\n\"Count\" = 3\n\"{n} tanks\" = \"Panzer\"\n".as_bytes())
            .put("lang/FR.toml", "[strings]\n\"Heavy Tank\" = \"Char lourd\"\n".as_bytes())
            .put("lang/es.toml", b"[strings]\n\"Heavy Tank\" = \"Tanque\n")
            .put("lang/pt.toml", b"")
            .put("lang/en.toml", b"")
            .put("lang/th.toml", b"")
            .put("lang/template.toml", b"[strings]\n\"Heavy Tank\" = \"\"\n");
        let report = checked(&dir);
        let found = |code: &str| report.issues.iter().filter(|i| i.code == code).map(|i| (i.path.as_str(), i.message.as_str(), i.line)).collect::<Vec<_>>();
        let translations = &report.counts.own.as_ref().expect("its counts").translations;
        assert_eq!(translations, &vec![Translated { language: "de".into(), strings: 5 }, Translated { language: "fr".into(), strings: 1 }], "the files that read, by the game's codes");
        let unreadable = found("lang.unreadable");
        assert_eq!(unreadable.len(), 1, "{unreadable:?}");
        assert_eq!((unreadable[0].0, unreadable[0].2), ("lang/es.toml", Some(2)));
        let languages = found("lang.language");
        assert_eq!(languages.len(), 3, "{languages:?}");
        assert!(languages.iter().any(|(path, message, _)| *path == "lang/pt.toml" && message.contains("pt-BR")), "{languages:?}");
        assert!(languages.iter().any(|(path, message, _)| *path == "lang/en.toml" && message.contains("English")), "{languages:?}");
        assert!(languages.iter().any(|(path, _, _)| *path == "lang/th.toml"));
        assert!(found("lang.not_text")[0].1.contains("\"Count\""));
        assert!(found("lang.placeholders")[0].1.contains("\"{n} tanks\""));
        let unused = found("lang.unused");
        assert_eq!(unused.len(), 1, "the mod's own name is no stale string: {unused:?}");
        assert!(unused[0].1.contains("\"Old Name\"") && !unused[0].1.contains("Heavy Tanks\""), "{unused:?}");
        assert!(report.issues.iter().all(|i| i.layer == "mod:tanks"));
        assert!(report.issues.iter().all(|i| i.path != "lang/template.toml"), "the template is no language");
    }

    #[test]
    fn a_long_list_of_strings_is_cut_short() {
        let dir = Folder::new("long");
        let mut file = String::from("[strings]\n");
        for n in 0..30 {
            file.push_str(&format!("\"Gone {n}\" = \"Weg {n}\"\n"));
        }
        dir.put("lang/de.toml", file.as_bytes());
        let report = checked(&dir);
        let unused = report.issues.iter().find(|i| i.code == "lang.unused").expect("stale strings");
        assert!(unused.message.matches("\"Gone ").count() == 12 && unused.message.contains("18 more"), "{}", unused.message);
    }

    /// Its computer players' words are the mod's own to translate: their lines too, each
    /// translation keeping its English's blanks.
    #[test]
    fn a_computer_players_lines_are_translated_with_their_blanks() {
        let dir = Folder::new("computer");
        dir.put("lang/de.toml", "[strings]\n\"Wave {count} on its way.\" = \"Welle {count} unterwegs.\"\n\"Ready.\" = \"Bereit, {who}.\"\n\"Bot\" = \"Bot\"\n\"Gone\" = \"Weg\"\n".as_bytes());
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&dir.0, "mod:tanks").unwrap();
        let manifest: ModManifest = toml::from_str("id = \"tanks\"\nname = \"Tanks\"\n[[computer_player]]\nid = \"a\"\nname = \"Bot\"\nmodule = \"ai/a.wasm\"\n[computer_player.lines]\nwave = \"Wave {count} on its way.\"\nready = \"Ready.\"\n").unwrap();
        let mut report = Report { complete: true, ..Report::default() };
        check(&mut report, &dir.0, &manifest, "mod:tanks", &vfs);
        let said = |code: &str| report.issues.iter().filter(|i| i.code == code).map(|i| i.message.clone()).collect::<Vec<_>>();
        let unused = said("lang.unused");
        assert!(unused.len() == 1 && unused[0].contains("\"Gone\"") && !unused[0].contains("Wave") && !unused[0].contains("Bot"), "{unused:?}");
        let placeholders = said("lang.placeholders");
        assert!(placeholders.len() == 1 && placeholders[0].contains("\"Ready.\"") && !placeholders[0].contains("Wave"), "{placeholders:?}");
    }

    #[test]
    fn a_mod_without_translations_has_nothing_told() {
        let dir = Folder::new("none");
        dir.put("units/tank.fbi", b"[UNITINFO]\n{\nUnitName=TANK;\nName=Heavy Tank;\n}\n");
        let report = checked(&dir);
        assert!(report.issues.is_empty() && report.counts.own.is_none());
    }
}
