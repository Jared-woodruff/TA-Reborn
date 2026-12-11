//! The game's data in other languages, as mods give it: a mod's `lang/<code>.toml`, in the
//! format of TA Reborn's own languages, the English text the key:
//!
//! ```toml
//! [language]
//! name = "Deutsch"
//!
//! [strings]
//! "Commander" = "Kommandant"
//! "Light Laser" = "Leichter Laser"
//! ```
//!
//! What a mod's files translate is the text of the game's data that players see
//! ([`data_texts`]): units' names and descriptions (and their enhancements' and weapon
//! toggles'), weapons' names, features' descriptions, sides' names, campaigns' titles, their
//! missions' names and briefings (a paragraph at a time), and a mod's own name and description.
//! By its English words, whatever data it comes from: a mod may translate the original game's
//! units as well as its own. Never the interface's text: that is TA Reborn's own languages'
//! (`ta_ui::i18n::t`), and a mod's files are read apart from them.
//!
//! The interface shows the data in the player's language (`ta_ui::i18n::td`); the data itself,
//! which the simulation, the network, saved games and replays read, stays in English. Each mod's
//! files are read from its folder (not from its archives, nor through the game's files, where
//! two mods' `lang/de.toml` would hide each other); where two mods translate a text, the later in
//! the load order wins ([`merged`]).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use ta_formats::tdf::{self, TdfDocument};
use ta_vfs::Vfs;

/// The folder of a mod's translations, at its top.
pub const FOLDER: &str = "lang";

/// The template `ta-tools i18n mod` writes (every text, none translated): no language.
pub const TEMPLATE: &str = "template";

/// The languages TA Reborn's interface speaks besides English, by the codes its own files are
/// named by (`lang/<code>.toml` beside the programs): the names a mod's files take.
pub const LANGUAGES: [&str; 13] = ["de", "fr", "es", "it", "pt-BR", "pl", "ru", "uk", "tr", "ja", "ko", "zh-Hans", "zh-Hant"];

/// Whether TA Reborn speaks the language of this code (in any case).
pub fn is_language(code: &str) -> bool {
    LANGUAGES.iter().any(|known| known.eq_ignore_ascii_case(code))
}

/// The language a code TA Reborn does not name its files by most likely means ("pt" Brazil's
/// Portuguese, "zh-CN" simplified Chinese, "de-DE" German), where one does.
pub fn meant(code: &str) -> Option<&'static str> {
    let code = code.trim().replace('_', "-").to_ascii_lowercase();
    let mut parts = code.split('-');
    let primary = parts.next().unwrap_or("");
    if primary == "zh" {
        let traditional = parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo"));
        return Some(if traditional { "zh-Hant" } else { "zh-Hans" });
    }
    let by_name = match primary {
        "german" | "deutsch" => "de",
        "french" | "francais" | "français" => "fr",
        "spanish" | "espanol" | "español" => "es",
        "italian" | "italiano" => "it",
        "portuguese" | "portugues" | "português" => "pt-BR",
        "polish" | "polski" => "pl",
        "russian" => "ru",
        "ukrainian" => "uk",
        "turkish" | "turkce" | "türkçe" => "tr",
        "japanese" => "ja",
        "korean" => "ko",
        _ => primary,
    };
    LANGUAGES.iter().copied().find(|known| known.split('-').next().is_some_and(|p| p.eq_ignore_ascii_case(by_name)))
}

/// A language file that does not read: why (the TOML reader's words), and on which line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    pub line: Option<u32>,
}

/// What a language file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Strings {
    /// The language's name (`[language] name`), where it gives one.
    pub name: Option<String>,
    /// Its translations, English to the language, by their English (as written); those left
    /// empty are not among them, as the interface's are not.
    pub strings: Vec<(String, String)>,
    /// Its keys given something other than text (a number, a table): read past.
    pub not_text: Vec<String>,
}

/// A language file's text, read: its `[strings]` (none: no translations).
pub fn parse(text: &str) -> Result<Strings, ParseError> {
    let table: toml::Table = text.parse().map_err(|error: toml::de::Error| ParseError {
        message: error.message().trim().to_string(),
        line: error.span().map(|span| text.get(..span.start).unwrap_or(text).matches('\n').count() as u32 + 1),
    })?;
    let name = table.get("language").and_then(|l| l.get("name")).and_then(|n| n.as_str()).map(str::to_string);
    let mut out = Strings { name, ..Strings::default() };
    let Some(strings) = table.get("strings").and_then(|s| s.as_table()) else { return Ok(out) };
    for (english, value) in strings {
        match value.as_str() {
            Some(translation) if !translation.trim().is_empty() => out.strings.push((english.clone(), translation.to_string())),
            Some(_) => {}
            None => out.not_text.push(english.clone()),
        }
    }
    Ok(out)
}

/// A mod's language files (`lang/<code>.toml` in its folder `dir`; the folder's name and the
/// files' in any case), by the codes their names give, in order; the template not among them.
pub fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Some(folder) = child(dir, FOLDER, true) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&folder) else { return Vec::new() };
    let mut found: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let path = entry.path();
            let toml = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("toml"));
            let code = path.file_stem()?.to_str()?.to_string();
            (toml && !code.eq_ignore_ascii_case(TEMPLATE)).then_some((code, path))
        })
        .collect();
    found.sort();
    found
}

/// A mod's file of the language `code` (named in any case), if it has one.
pub fn file(dir: &Path, code: &str) -> Option<PathBuf> {
    files(dir).into_iter().find(|(named, _)| named.eq_ignore_ascii_case(code)).map(|(_, path)| path)
}

/// The entry of `dir` named `name` in any case: a folder (`folder`), or a file.
fn child(dir: &Path, name: &str, folder: bool) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find(|entry| {
        entry.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(name)) && entry.file_type().is_ok_and(|kind| if folder { kind.is_dir() } else { kind.is_file() })
    }).map(|entry| entry.path())
}

/// The most a language file may weigh to be read: its strings are words, not pictures.
pub const MAX_FILE_BYTES: u64 = 8 << 20;

/// A mod's file read, within [`MAX_FILE_BYTES`].
pub fn read_file(path: &Path) -> Result<Strings, ParseError> {
    let size = std::fs::metadata(path).map_or(0, |m| m.len());
    if size > MAX_FILE_BYTES {
        return Err(ParseError { message: format!("{} bytes: more than a language file may weigh ({MAX_FILE_BYTES})", size), line: None });
    }
    let bytes = std::fs::read(path).map_err(|error| ParseError { message: error.to_string(), line: None })?;
    let text = String::from_utf8(bytes).map_err(|_| ParseError { message: "not UTF-8 text".into(), line: None })?;
    parse(text.strip_prefix('\u{feff}').unwrap_or(&text))
}

/// One mod's translations into `code` (its folder `dir`), by their English as shown (trimmed);
/// none where it has no such file, or one that does not read (logged).
pub fn of_mod(dir: &Path, code: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    add(&mut out, dir, code);
    out
}

/// The translations into `code` of the mods whose folders are `dirs`, in load order: where two
/// translate a text, the later's.
pub fn merged(dirs: &[PathBuf], code: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for dir in dirs {
        add(&mut out, dir, code);
    }
    out
}

fn add(out: &mut HashMap<String, String>, dir: &Path, code: &str) {
    let code = code.trim();
    if code.is_empty() {
        return;
    }
    let Some(path) = file(dir, code) else { return };
    match read_file(&path) {
        Ok(read) => out.extend(read.strings.into_iter().map(|(english, translation)| (english.trim().to_string(), translation))),
        Err(error) => log::warn!("{}: {} (line {:?}): its translations are left out", path.display(), error.message, error.line),
    }
}

/// The `{name}` placeholders in a text (letters, digits and `_` between braces), each once.
pub fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        match after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            Some(end) if end > 0 && after[end..].starts_with('}') => {
                out.insert(&after[..end]);
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    out
}

/// A text of the game's data that players see, and where it is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataText {
    /// As players see it (trimmed): the key a translation gives it by.
    pub text: String,
    /// The file it is read from: its path among the game's files (`units/armcom.fbi`), or
    /// `mod.toml` (a mod's name and description).
    pub file: String,
    /// The layer the file is read from (`base`, `reborn`, a mod's), as the file system names it.
    pub layer: String,
}

/// Every text of the data the game reads from `vfs` that it shows players (each once a file, the
/// files in order: units, weapons, features, sides, then the campaigns with their missions'
/// files and briefings). Read as the game reads it: a unit's name is what its card shows.
pub fn data_texts(vfs: &Vfs) -> Vec<DataText> {
    let mut texts = Texts { vfs, out: Vec::new(), seen: BTreeSet::new() };
    for path in vfs.list("units", Some("fbi"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        let Some(unit) = doc.section("UNITINFO").and_then(crate::UnitDef::from_tdf) else { continue };
        texts.add(&unit.display_name, &path);
        texts.add(&unit.description, &path);
        for enhancement in &unit.enhancements {
            texts.add(&enhancement.name, &path);
            texts.add(&enhancement.description, &path);
        }
        if let Some(toggle) = &unit.toggle {
            // (Its name where it gives one: "Weapons" else, the interface's.)
            let named = doc.section("UNITINFO").and_then(|info| info.sections.iter().find(|s| s.name.eq_ignore_ascii_case("TOGGLE"))).and_then(|s| s.get("Name")).is_some_and(|n| !n.trim().is_empty());
            if named {
                texts.add(&toggle.name, &path);
            }
            texts.add(&toggle.description, &path);
        }
    }
    for path in vfs.list("weapons", Some("tdf"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        for section in &doc.sections {
            texts.add(&crate::WeaponDef::from_tdf(section).display_name, &path);
        }
    }
    for path in vfs.list("features", Some("tdf"), true) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        for section in &doc.sections {
            texts.add(&crate::FeatureDef::from_tdf(section, "").description, &path);
        }
    }
    let side_files = std::iter::once("gamedata/sidedata.tdf".to_string()).chain(crate::side_add_ons(vfs));
    for path in side_files {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        for side in doc.sections.iter().filter(|s| s.name.to_ascii_uppercase().starts_with("SIDE")) {
            texts.add(side.get("name").unwrap_or(""), &path);
        }
    }
    for campaign in crate::mission::campaigns(vfs) {
        let path = ta_vfs::normalize(&format!("camps/{}.tdf", campaign.id));
        texts.add(&campaign.title, &path);
        for entry in &campaign.missions {
            texts.add(&entry.name, &path);
        }
        for entry in &campaign.missions {
            let ota = ta_vfs::normalize(&format!("maps/{}", entry.file));
            let Some(mission) = crate::mission::Mission::load(vfs, &entry.file) else { continue };
            texts.add(&mission.name, &ota);
            if mission.brief.is_empty() {
                continue;
            }
            let brief = crate::mission::briefing_path(&mission.brief);
            for line in crate::mission::briefing_lines(vfs, &mission.brief).unwrap_or_default() {
                texts.add(&line, &brief);
            }
        }
    }
    texts.out
}

/// The texts found so far, each once a file.
struct Texts<'a> {
    vfs: &'a Vfs,
    out: Vec<DataText>,
    seen: BTreeSet<(String, String)>,
}

impl Texts<'_> {
    fn add(&mut self, text: &str, file: &str) {
        let text = text.trim();
        if text.is_empty() || !self.seen.insert((file.to_string(), text.to_string())) {
            return;
        }
        let layer = self.vfs.origin(file).map_or(String::new(), |source| source.layer.clone());
        self.out.push(DataText { text: text.to_string(), file: file.to_string(), layer });
    }
}

fn read_tdf(vfs: &Vfs, path: &str) -> Option<TdfDocument> {
    vfs.read_opt(path).map(|bytes| tdf::parse_bytes(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for a test, gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(tag: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("ta_data_lang_{tag}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn put(&self, path: &str, text: &str) -> &Folder {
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
    fn a_language_file_reads_as_the_interfaces_do() {
        let read = parse("[language]\nname = \"Deutsch\"\n\n[strings]\n\"Commander\" = \"Kommandant\"\n\"Light Laser\" = \"\"\n\"Count\" = 3\n").unwrap();
        assert_eq!(read.name.as_deref(), Some("Deutsch"));
        assert_eq!(read.strings, vec![("Commander".to_string(), "Kommandant".to_string())], "an empty translation is none");
        assert_eq!(read.not_text, vec!["Count".to_string()]);
        assert_eq!(parse("").unwrap(), Strings::default(), "no strings, no translations");
    }

    #[test]
    fn a_file_that_does_not_read_says_where() {
        let error = parse("[strings]\n\"Commander\" = \"Kommandant\"\n\"Tank\" = \"Panzer\n").unwrap_err();
        assert_eq!(error.line, Some(3), "{error:?}");
        assert!(!error.message.is_empty());
    }

    #[test]
    fn a_mods_files_are_found_in_any_case_and_the_template_is_none() {
        let dir = Folder::new("files");
        dir.put("Lang/DE.toml", "").put("Lang/fr.TOML", "").put("Lang/template.toml", "").put("Lang/readme.txt", "").put("lang2/es.toml", "");
        let found: Vec<String> = files(&dir.0).into_iter().map(|(code, _)| code).collect();
        assert_eq!(found, vec!["DE".to_string(), "fr".to_string()]);
        assert!(file(&dir.0, "de").is_some() && file(&dir.0, "FR").is_some());
        assert!(file(&dir.0, "es").is_none() && file(&dir.0, "template").is_none());
        assert!(files(&dir.0.join("nowhere")).is_empty());
    }

    #[test]
    fn later_mods_win_where_two_translate_a_text() {
        let (first, second) = (Folder::new("first"), Folder::new("second"));
        first.put("lang/de.toml", "[strings]\n\"Commander\" = \"Kommandant\"\n\" Tank \" = \"Panzer\"\n");
        second.put("lang/de.toml", "[strings]\n\"Commander\" = \"Befehlshaber\"\n");
        let both = merged(&[first.0.clone(), second.0.clone()], "de");
        assert_eq!(both.get("Commander").map(String::as_str), Some("Befehlshaber"));
        assert_eq!(both.get("Tank").map(String::as_str), Some("Panzer"), "keys as the text is shown, trimmed");
        assert_eq!(merged(&[second.0.clone(), first.0.clone()], "de").get("Commander").map(String::as_str), Some("Kommandant"));
        assert!(merged(&[first.0.clone()], "fr").is_empty() && merged(&[first.0.clone()], "").is_empty());
        // (A file that does not read is passed over: the others still translate.)
        second.put("lang/de.toml", "[strings\n");
        assert_eq!(merged(&[first.0.clone(), second.0.clone()], "de").get("Commander").map(String::as_str), Some("Kommandant"));
    }

    #[test]
    fn placeholders_are_names_in_braces() {
        assert_eq!(placeholders("{count} units of {name}, {count} again"), BTreeSet::from(["count", "name"]));
        assert!(placeholders("{} {not a name} { x } plain").is_empty());
        assert_eq!(placeholders("{{a}}"), BTreeSet::from(["a"]));
    }

    #[test]
    fn codes_are_the_games_and_near_misses_are_told() {
        assert!(is_language("de") && is_language("pt-br") && is_language("zh-Hant") && !is_language("en") && !is_language("nl"));
        assert_eq!(meant("pt"), Some("pt-BR"));
        assert_eq!(meant("zh-CN"), Some("zh-Hans"));
        assert_eq!(meant("zh_TW"), Some("zh-Hant"));
        assert_eq!(meant("de-DE"), Some("de"));
        assert_eq!(meant("German"), Some("de"));
        assert_eq!(meant("nl"), None);
    }

    #[test]
    fn the_datas_texts_are_those_players_see() {
        let game = Folder::new("game");
        game.put("units/armtank.fbi", "[UNITINFO]{UnitName=ARMTANK;Name= Tank ;Description=Light Tank;[TOGGLE]{Weapon1=GUN;Description=Swaps its gun;}}")
            .put("units/armcom.fbi", "[UNITINFO]{UnitName=ARMCOM;Name=Commander;Description=Commander;[TOGGLE]{Name=Long Gun;Weapon1=LONG;}}")
            .put("weapons/guns.tdf", "[GUN]{name=Light Laser;}[LONG]{name=;}")
            .put("features/all worlds/rocks.tdf", "[ROCK1]{description=Rock;}")
            .put("gamedata/sidedata.tdf", "[SIDE0]{name=ARM;}[SIDE1]{name=CORE;}")
            .put("camps/arm campaign.tdf", "[HEADER]{campaignside=ARM;}[MISSION1]{missionfile=ac01.ota;missionname=Start Here;}")
            .put("maps/ac01.ota", "[GlobalHeader]{missionname=Start Here;brief=ac01;}")
            .put("camps/briefs/ac01.txt", "MISSION 1\r\nThe &YCore& is near.\r\n\r\nGo north.\r\nEND\r\n");
        let addon = Folder::new("addon");
        addon.put("units/armtank.fbi", "[UNITINFO]{UnitName=ARMTANK;Name=Heavy Tank;}");
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&game.0, "base").unwrap();
        vfs.mount_mod_dir(&addon.0, "mod:addon").unwrap();
        let texts = data_texts(&vfs);
        let of = |file: &str| texts.iter().filter(|t| t.file == file).map(|t| t.text.as_str()).collect::<Vec<_>>();
        assert_eq!(of("units/armtank.fbi"), ["Heavy Tank"], "the winning file's, as the game reads it");
        assert_eq!(texts.iter().find(|t| t.text == "Heavy Tank").map(|t| t.layer.as_str()), Some("mod:addon"));
        assert_eq!(of("units/armcom.fbi"), ["Commander", "Long Gun"], "each once a file; a toggle's name where given");
        assert_eq!(of("weapons/guns.tdf"), ["Light Laser"]);
        assert_eq!(of("features/all worlds/rocks.tdf"), ["Rock"]);
        assert_eq!(of("gamedata/sidedata.tdf"), ["ARM", "CORE"]);
        assert_eq!(of("camps/arm campaign.tdf"), ["Arm Campaign", "Start Here"]);
        assert_eq!(of("maps/ac01.ota"), ["Start Here"]);
        assert_eq!(of("camps/briefs/ac01.txt"), ["The &YCore& is near.", "Go north."], "a briefing a paragraph at a time, its markup kept");
    }
}
