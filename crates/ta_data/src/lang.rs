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
pub const LANGUAGES: [&str; 25] = [
    "de", "fr", "es", "it", "pt-BR", "nl", "sv", "da", "nb", "fi", "pl", "cs", "sk", "hu", "ro", "hr", "bg", "el", "ru", "uk", "tr", "ja", "ko", "zh-Hans", "zh-Hant",
];

/// Every language the interface comes in, English first.
pub const WITH_ENGLISH: [&str; LANGUAGES.len() + 1] = {
    let mut all = ["en"; LANGUAGES.len() + 1];
    let mut i = 0;
    while i < LANGUAGES.len() {
        all[i + 1] = LANGUAGES[i];
        i += 1;
    }
    all
};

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
        "dutch" | "nederlands" | "flemish" => "nl",
        "swedish" | "svenska" => "sv",
        "danish" | "dansk" => "da",
        "no" | "nn" | "norwegian" | "norsk" => "nb",
        "finnish" | "suomi" => "fi",
        "polish" | "polski" => "pl",
        "czech" | "cz" | "cestina" | "čeština" => "cs",
        "slovak" | "slovencina" | "slovenčina" => "sk",
        "hungarian" | "magyar" => "hu",
        "romanian" | "romana" | "română" => "ro",
        "croatian" | "hrvatski" => "hr",
        "bulgarian" => "bg",
        "greek" | "gr" => "el",
        "russian" => "ru",
        "ukrainian" | "ua" => "uk",
        "turkish" | "turkce" | "türkçe" => "tr",
        "japanese" | "jp" => "ja",
        "korean" | "kr" => "ko",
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

/// How the original game's files name one of the four languages it was sold in besides English
/// (`GermanName`, `frenchmissionname`, `camps/briefs-spanish`), in small letters; none for another.
pub fn own_name(code: &str) -> Option<&'static str> {
    match code.split('-').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "de" => Some("german"),
        "fr" => Some("french"),
        "es" => Some("spanish"),
        "it" => Some("italian"),
        _ => None,
    }
}

/// What the original game's own files call things in the language `code`, by the English: its units'
/// names and descriptions and its missions' names, which the player's copy has in German, French,
/// Spanish and Italian (its briefings: `mission::briefing_in`). Empty for any other language.
/// Where the files give two for a text, the first.
pub fn own(vfs: &Vfs, code: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(own) = own_name(code) else { return out };
    // (Some are there without a word in them: a mission's bare number, "3: ".)
    let mut add = |english: Option<&str>, said: Option<&str>| {
        let (Some(english), Some(said)) = (english.map(str::trim), said.map(str::trim)) else { return };
        if !english.is_empty() && said.chars().any(char::is_alphabetic) && said != english {
            out.entry(english.to_string()).or_insert_with(|| said.to_string());
        }
    };
    for path in vfs.list("units", Some("fbi"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        let Some(unit) = doc.section("UNITINFO") else { continue };
        for what in ["name", "description"] {
            add(unit.get(what), unit.get(&format!("{own}{what}")));
        }
    }
    for path in vfs.list("camps", Some("tdf"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        for mission in &doc.sections {
            add(mission.get("missionname"), mission.get(&format!("{own}missionname")));
        }
    }
    out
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
/// files and briefings, then the mods' scenarios (their titles, taglines, briefings and
/// transmissions), mutator presets and soundtracks' names). Read as the game reads it, each as
/// the game looks it up (`ta_ui::i18n::td`): a unit's name is what its card shows, a side's name
/// in capitals, as the game names sides.
pub fn data_texts(vfs: &Vfs) -> Vec<DataText> {
    let mut texts = Texts { vfs, out: Vec::new(), seen: BTreeSet::new() };
    // (The sides the side data names, in capitals: a unit's side is shown apart, in the list of
    // units, where none of them is its own.)
    let sides: BTreeSet<String> = crate::side_names(vfs).into_iter().collect();
    // (The weapons units carry, in their slots, with their toggles and their enhancements: the
    // only ones the game names.)
    let mut carried: BTreeSet<String> = BTreeSet::new();
    for path in vfs.list("units", Some("fbi"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        let Some(unit) = doc.section("UNITINFO").and_then(crate::UnitDef::from_tdf) else { continue };
        texts.add(&unit.display_name, &path);
        texts.add(&unit.description, &path);
        if !sides.contains(unit.side.trim()) {
            texts.add(&unit.side, &path);
        }
        carried.extend(unit.weapons.iter().flatten().cloned());
        for enhancement in &unit.enhancements {
            texts.add(&enhancement.name, &path);
            texts.add(&enhancement.description, &path);
            carried.extend(enhancement.weapons.iter().flatten().cloned());
        }
        if let Some(toggle) = &unit.toggle {
            // (Its name, "Weapons" where it gives none: the game shows and looks up the one as the
            // other. Its description it does not show.)
            texts.add(&toggle.name, &path);
            carried.extend(toggle.weapons.iter().flatten().filter(|w| !w.is_empty()).cloned());
        }
    }
    for path in vfs.list("weapons", Some("tdf"), false) {
        let Some(doc) = read_tdf(vfs, &path) else { continue };
        for section in &doc.sections {
            // (A weapon without a name is shown by its id, as the data has it: no text.)
            let weapon = crate::WeaponDef::from_tdf(section);
            if carried.contains(&weapon.name) {
                texts.add(&weapon.display_name, &path);
            }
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
            // (In capitals, as the game names a side: `SideDef::name`, a player's, a unit's.)
            texts.add(&side.get("name").unwrap_or("").to_ascii_uppercase(), &path);
            // (What its transmissions' cards are headed.)
            if let Some(card) = crate::TransmissionDef::of(side) {
                texts.add(&card.heading, &path);
            }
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
            texts.add(&mission.planet, &ota);
            if mission.brief.is_empty() {
                continue;
            }
            let brief = crate::mission::briefing_path(&mission.brief);
            for line in crate::mission::briefing_lines(vfs, &mission.brief).unwrap_or_default() {
                texts.add(&line, &brief);
            }
        }
    }
    // (TA Reborn's own files in the mods: each mod's scenarios and mutator presets, its own
    // whatever a later mod's file of the same name, as the game lists them; what computer players
    // say, and the soundtracks with tracks, a later mod's file in the place of an earlier one's.)
    for layer in vfs.layers() {
        for path in vfs.layer_list(layer, "scenarios", Some("toml")) {
            let Some(text) = read_layer_text(vfs, layer, &path) else { continue };
            let Ok(scenario) = crate::scenario::Scenario::parse(&text) else { continue };
            for words in [&scenario.title, &scenario.tagline, &scenario.briefing].into_iter().chain(scenario.briefings.values()) {
                texts.add_in(words, &path, layer);
            }
            for message in &scenario.messages {
                texts.add_in(&message.from, &path, layer);
                texts.add_in(&message.text, &path, layer);
            }
        }
        for path in vfs.layer_list(layer, "mutators", Some("toml")) {
            let Some(text) = read_layer_text(vfs, layer, &path) else { continue };
            let Ok(preset) = crate::mutators::Preset::parse(&text) else { continue };
            texts.add_in(&preset.name, &path, layer);
            texts.add_in(&preset.description, &path, layer);
        }
    }
    for path in vfs.list("chatter", Some("toml"), false) {
        let Some(bytes) = vfs.read_opt(&path) else { continue };
        let Ok(manner) = crate::chatter::Manner::parse(&String::from_utf8_lossy(&bytes)) else { continue };
        for words in manner.words() {
            texts.add(words, &path);
        }
    }
    for soundtrack in crate::soundtrack::read(vfs).into_iter().filter(|s| !s.tracks.is_empty()) {
        texts.add(&soundtrack.name, &crate::soundtrack::list_path(&soundtrack.folder));
    }
    texts.out
}

/// The texts found so far, each once a file of a layer.
struct Texts<'a> {
    vfs: &'a Vfs,
    out: Vec<DataText>,
    seen: BTreeSet<(String, String, String)>,
}

impl Texts<'_> {
    /// A text of `file` as the game reads it: the layer that has it on top.
    fn add(&mut self, text: &str, file: &str) {
        let layer = self.vfs.origin(file).map_or(String::new(), |source| source.layer.clone());
        self.add_in(text, file, &layer);
    }

    /// A text of `file` as the layer `layer` has it, whether a later layer's file of the same path
    /// hides it or not (what each mod keeps apart: its scenarios, its presets).
    fn add_in(&mut self, text: &str, file: &str, layer: &str) {
        let text = text.trim();
        if text.is_empty() || !self.seen.insert((layer.to_string(), file.to_string(), text.to_string())) {
            return;
        }
        self.out.push(DataText { text: text.to_string(), file: file.to_string(), layer: layer.to_string() });
    }
}

/// A file as the layer `layer` has it, read as text, as the game reads TA Reborn's own files.
fn read_layer_text(vfs: &Vfs, layer: &str, path: &str) -> Option<String> {
    vfs.read_layer(layer, path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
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

    /// The original's own German, French, Spanish and Italian, as its files write their keys: in any case, with
    /// spaces after some, some left empty.
    #[test]
    fn the_games_own_languages_are_read_from_its_files() {
        let dir = Folder::new("own");
        dir.put("units/armllt.fbi", "[UNITINFO]\n\t{\n\tName=Light Tower;\n\tDescription=Tower;\n\tGermanName=Leichter Turm ;\n\tgermandescription=Turm;\n\tFrenchName=;\n\tSpanishName=Torre;\n\t}\n")
            .put("units/armpw.fbi", "[UNITINFO]\n\t{\n\tName=Peewee;\n\tDescription=Tower;\n\tGermanName=Peewee;\n\tGermanDescription=Anderer Turm;\n\t}\n")
            .put("camps/one.tdf", "[HEADER]\n\t{\n\tcampaignside=ARM;\n\t}\n[MISSION0]\n\t{\n\tmissionfile=a.ota;\n\tmissionname=1: Landing;\n\tGermanmissionname=1: Landung;\n\tItalianmissionname=1: ;\n\t}\n");
        let mut vfs = Vfs::new();
        vfs.mount_game_dir(&dir.0, "base").unwrap();
        let german = own(&vfs, "de");
        assert_eq!(german.get("Light Tower").map(String::as_str), Some("Leichter Turm"));
        assert_eq!(german.get("Tower").map(String::as_str), Some("Turm"), "the first of two");
        assert_eq!(german.get("1: Landing").map(String::as_str), Some("1: Landung"));
        assert!(!german.contains_key("Peewee"), "a name that is the same is no translation");
        assert!(own(&vfs, "fr").is_empty() && own(&vfs, "it").is_empty(), "nothing but empty ones");
        assert_eq!(own(&vfs, "es").len(), 1);
        assert!(own(&vfs, "ja").is_empty() && own(&vfs, "").is_empty(), "the original was not sold in it");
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
        assert!(is_language("de") && is_language("pt-br") && is_language("zh-Hant") && is_language("nl") && !is_language("en") && !is_language("th"));
        assert_eq!(meant("pt"), Some("pt-BR"));
        assert_eq!(meant("zh-CN"), Some("zh-Hans"));
        assert_eq!(meant("zh_TW"), Some("zh-Hant"));
        assert_eq!(meant("de-DE"), Some("de"));
        assert_eq!(meant("German"), Some("de"));
        assert_eq!(meant("no"), Some("nb"));
        assert_eq!(meant("nn-NO"), Some("nb"));
        assert_eq!(meant("cz"), Some("cs"));
        assert_eq!(meant("th"), None);
    }

    /// The list is the languages there are: a file in `lang/` for each, and none besides.
    #[test]
    fn every_language_has_its_file() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang");
        let mut there: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter_map(|name| name.strip_suffix(".toml").map(str::to_string)).filter(|code| code != TEMPLATE).collect();
        there.sort();
        let mut listed = LANGUAGES.map(str::to_string);
        listed.sort();
        assert_eq!(there, listed);
        assert_eq!((WITH_ENGLISH[0], &WITH_ENGLISH[1..]), ("en", &LANGUAGES[..]));
    }

    #[test]
    fn the_datas_texts_are_those_players_see() {
        let game = Folder::new("game");
        game.put("units/armtank.fbi", "[UNITINFO]{UnitName=ARMTANK;Name= Tank ;Description=Light Tank;[TOGGLE]{Weapon1=GUN;Description=Swaps its gun;}}")
            .put("units/armcom.fbi", "[UNITINFO]{UnitName=ARMCOM;Name=Commander;Description=Commander;Weapon1=GUN;[TOGGLE]{Name=Long Gun;Weapon1=LONG;}}")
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

    /// Each kind of text is collected exactly as the game looks it up to show it (`td`, at the
    /// display), nothing more: each key below is what a display site passes, from the data as the
    /// game loads it. A side by its name in capitals (the setup's choices, `td(&s.name)`; the
    /// battle's players, `td(&p.side)`; the units' list, `td(ty.def.side.trim())`), and a unit's
    /// side no side data names; names and descriptions trimmed; a toggle's name, "Weapons" where
    /// it gives none (`weapon_toggle`; its description is not shown); the names of the weapons
    /// units carry (`perspective::weapon_name`; one without a name is shown by its id, and an
    /// explosion nobody carries is not shown); a feature's description; a campaign's title, its
    /// missions' names (the list's and the battle's) and planets; a briefing a paragraph at a time
    /// (`briefing_in`); a scenario's title, tagline, briefing (trimmed) and transmissions, who
    /// speaks and what (`scenario::words`); a mutator preset's name and description
    /// (`ModPreset::words`); the name of a soundtrack with tracks (`audio::soundtrack_name`: one
    /// without is never shown).
    #[test]
    fn each_kind_is_collected_as_the_game_looks_it_up() {
        const SCENARIO: &str = "id = \"hold\"\ntitle = \"Hold the Line\"\ntagline = \" Not a step back. \"\n\
            briefing = \"\"\"\nHold.\n\nThen hold again.\n\"\"\"\nmap = \"Coast To Coast\"\nkind = \"survive\"\nvictory = [{ survive = 60 }]\n\n\
            [player]\nside = \"ARM\"\nstart = \"start 1\"\ncommander = true\n\n[[enemy]]\nside = \"CORE\"\nstart = \"start 2\"\nai = \"chosen\"\n\n\
            [[message]]\nat = 10\nfrom = \"Commander Beta\"\ntext = \"They come.\"\n\n[briefings]\nARM = \" Hold for the Arm. \"\n";
        let game = Folder::new("kinds");
        game.put("gamedata/sidedata.tdf", "[SIDE0]{name=New Faction ;commander=NEWCOM;}")
            .put("units/newcom.fbi", "[UNITINFO]{UnitName=NEWCOM;Name= Commander ;Description=Leads the faction ;Side=New Faction;Weapon1=NEW_GUN;Weapon2=NAMELESS;\
                [TOGGLE]{Weapon1=ALT_GUN;Description=Swaps its guns;}\
                [ENHANCEMENTS]{[Dome]{Name=Shield Dome;Description= Keeps shots off ;Weapon3=ADDON_GUN;}[Plain]{}}}")
            .put("units/gokwalk.fbi", "[UNITINFO]{UnitName=GOKWALK;Name=Walker;Description=Walker;Side=Gok;}")
            .put("weapons/guns.tdf", "[NEW_GUN]{name=New Gun;}[NAMELESS]{}[ALT_GUN]{name=Alt Gun;}[ADDON_GUN]{name=Add-on Gun;}[BOOM]{name=Big Boom;}")
            .put("features/all worlds/rocks.tdf", "[ROCK1]{description= Rock ;}")
            .put("camps/new campaign.tdf", "[HEADER]{campaignside=New Faction;}[MISSION1]{missionfile=nf01.ota;missionname=First Light;}")
            .put("maps/nf01.ota", "[GlobalHeader]{missionname=Landing;planet= Green Planet ;brief=nf01;}")
            .put("camps/briefs/nf01.txt", "MISSION 1\r\n  The &YCore& waits.  \r\n\r\nGo.\r\nEND\r\n")
            .put("scenarios/hold.toml", SCENARIO)
            .put("mutators/dig.toml", "name = \"Long Siege\"\ndescription = \" Dig in. \"\n\n[mutators]\nresources = 8\n")
            .put("music/epic/soundtrack.toml", "name = \"Epic Score\"\n\n[[track]]\nfile = \"one.ogg\"\npart = \"battle\"\n")
            .put("music/quiet/soundtrack.toml", "name = \"Never Heard\"\n");
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&game.0, "base").unwrap();

        // (What the game looks up, from its data, as the display sites do: `td` trims.)
        let data = crate::GameData::load(&vfs);
        let looked_up = std::cell::RefCell::new(BTreeSet::new());
        let look = |key: &str| {
            if !key.trim().is_empty() {
                looked_up.borrow_mut().insert(key.trim().to_string());
            }
        };
        for side in &data.sides {
            look(&side.name);
        }
        for unit in &data.units {
            look(&unit.display_name);
            look(&unit.description);
            look(&unit.side);
            let mut weapons: Vec<&String> = unit.weapons.iter().flatten().collect();
            for enhancement in &unit.enhancements {
                look(&enhancement.name);
                look(&enhancement.description);
                weapons.extend(enhancement.weapons.iter().flatten());
            }
            if let Some(toggle) = &unit.toggle {
                look(&toggle.name);
                weapons.extend(toggle.weapons.iter().flatten().filter(|w| !w.is_empty()));
            }
            for weapon in weapons.into_iter().filter_map(|name| data.weapon(name)) {
                look(&weapon.display_name);
            }
        }
        for feature in &data.features {
            look(&feature.description);
        }
        for campaign in crate::mission::campaigns(&vfs) {
            look(&campaign.title);
            for entry in &campaign.missions {
                look(&entry.name);
                let mission = crate::mission::Mission::load(&vfs, &entry.file).unwrap();
                look(&mission.name);
                look(&mission.planet);
                crate::mission::briefing_in(&vfs, &mission.brief, "", &|line| {
                    look(line);
                    line.to_string()
                })
                .unwrap();
            }
        }
        let scenario = crate::scenario::Scenario::parse(SCENARIO).unwrap();
        look(&scenario.title);
        look(&scenario.tagline);
        look(scenario.briefing.trim());
        look(&scenario.played_as("ARM", &data).briefing);
        for message in &scenario.messages {
            look(&message.from);
            look(&message.text);
        }
        let preset = crate::mutators::Preset::parse(&String::from_utf8_lossy(&vfs.read("mutators/dig.toml").unwrap())).unwrap();
        look(&preset.name);
        look(&preset.description);
        for soundtrack in crate::soundtrack::read(&vfs).iter().filter(|s| !s.tracks.is_empty()) {
            look(&soundtrack.name);
        }
        let looked_up = looked_up.into_inner();

        let collected: BTreeSet<String> = data_texts(&vfs).into_iter().map(|t| t.text).collect();
        assert_eq!(collected, looked_up);
        for (key, why) in [("Hold.\n\nThen hold again.", "a scenario's briefing, whole and trimmed"), ("Hold for the Arm.", "the briefing for a side"), ("Commander Beta", "who speaks in a transmission"), ("They come.", "a transmission"), ("Not a step back.", "a tagline, trimmed"), ("Dig in.", "a preset's description, trimmed"), ("Epic Score", "a soundtrack's name")] {
            assert!(collected.contains(key), "{why}: {key:?} in {collected:?}");
        }
        assert!(!collected.contains("Never Heard"), "a soundtrack without tracks is never shown");
        for (key, why) in [("NEW FACTION", "a side in capitals"), ("GOK", "a side only units name"), ("Weapons", "a toggle without a name"), ("Add-on Gun", "an enhancement's weapon"), ("Green Planet", "a planet"), ("Landing", "the battle's name of a mission"), ("The &YCore& waits.", "a paragraph, trimmed")] {
            assert!(collected.contains(key), "{why}: {key:?} in {collected:?}");
        }
        for (key, why) in [("New Faction", "a side as written"), ("Swaps its guns", "a toggle's description"), ("Big Boom", "an explosion nobody carries"), ("NAMELESS", "a weapon's id")] {
            assert!(!collected.contains(key), "{why}: {key:?} in {collected:?}");
        }
    }

    /// Each mod's scenarios and presets are its own, whatever a later mod's file of the same name
    /// (the game lists them all): both mods' texts are collected, each under its mod, so a mod's
    /// template has its own. A soundtrack's folder is the later mod's.
    #[test]
    fn each_mods_scenarios_and_presets_are_collected_under_it() {
        let scenario = |title: &str| format!("id = \"x\"\ntitle = \"{title}\"\ntagline = \"\"\nbriefing = \"\"\nmap = \"Coast To Coast\"\nkind = \"survive\"\nvictory = [{{ survive = 60 }}]\n\n[player]\nside = \"ARM\"\nstart = \"start 1\"\n");
        let first = Folder::new("first_mod");
        first.put("scenarios/x.toml", &scenario("First Stand")).put("mutators/x.toml", "name = \"Shared Name\"\n").put("music/score/soundtrack.toml", "name = \"Old Score\"\n[[track]]\nfile = \"a.ogg\"\npart = \"battle\"\n");
        let second = Folder::new("second_mod");
        second.put("scenarios/x.toml", &scenario("Second Stand")).put("mutators/x.toml", "name = \"Shared Name\"\n").put("music/score/soundtrack.toml", "name = \"New Score\"\n[[track]]\nfile = \"a.ogg\"\npart = \"battle\"\n");
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&first.0, "first").unwrap();
        vfs.mount_mod_dir(&second.0, "second").unwrap();
        let texts = data_texts(&vfs);
        let of = |layer: &str| texts.iter().filter(|t| t.layer == layer).map(|t| (t.file.as_str(), t.text.as_str())).collect::<Vec<_>>();
        assert_eq!(of("first"), [("scenarios/x.toml", "First Stand"), ("mutators/x.toml", "Shared Name")]);
        assert_eq!(of("second"), [("scenarios/x.toml", "Second Stand"), ("mutators/x.toml", "Shared Name"), ("music/score/soundtrack.toml", "New Score")]);
    }
}
