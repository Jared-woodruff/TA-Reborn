//! Interface translations. English text is the key: `t("SKIRMISH")` gives the current
//! language's text for it, or the English when it has none, so untranslated text still
//! reads. A language is a TOML file, `lang/<code>.toml`, beside the programs or in the
//! settings folder:
//!
//! ```toml
//! [language]
//! name = "Deutsch"
//!
//! [strings]
//! "SKIRMISH" = "GEFECHT"
//! "{done} of {total} done" = "{done} von {total} erledigt"
//! ```
//!
//! The shared widgets (`panel`, `widgets`) translate the labels they are given; other text
//! goes through [`t`], or [`tf`] when it carries values. `ta-tools i18n` writes a template
//! with every string it finds in the sources. The language `pseudo` brackets every string
//! that passes through here and accents its vowels, which shows the text that is not
//! translatable yet (it stays plain).
//!
//! The game's data (units' names, briefings...) is translated apart, by [`td`]: from the mods'
//! own language files (`lang/<code>.toml` in a mod's folder, `ta_data::lang`), in the same
//! format, for the same language; the original game's plain words ("Metal Extractor") from the
//! interface's own (`ta_data::game_words`), so that both say the same; and what neither has from
//! what the original's files say themselves in German, French, Spanish and Italian
//! ([`set_game_words`]). A mod's file never changes the interface's text: the two catalogues are
//! read and looked in apart.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, RwLock};

#[derive(PartialEq)]
struct Catalog {
    code: String,
    strings: HashMap<String, &'static str>,
    pseudo: bool,
}

/// A language other than English is loaded (the fast path skips the lookup otherwise).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static CATALOG: RwLock<Option<Catalog>> = RwLock::new(None);
/// Counts the changes of language (the fonts follow: [`crate::theme`]).
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// The language is Chinese, Japanese or Korean (set solid: [`tracking`]).
static CJK: AtomicBool = AtomicBool::new(false);
/// Pseudo-language strings made so far (bounded: text that changes every frame would
/// otherwise pile up).
static PSEUDO: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
const PSEUDO_MAX: usize = 20_000;

/// The pseudo-language's code.
pub const PSEUDO_CODE: &str = "pseudo";

/// The game's data in the language in use ([`td`]'s), by its English: the mods' translations, the
/// interface's words for the original's plain ones, and the original's own; none in English.
static DATA: RwLock<Option<HashMap<String, &'static str>>> = RwLock::new(None);
/// [`DATA`] holds translations (the fast path skips the lookup otherwise).
static DATA_ACTIVE: AtomicBool = AtomicBool::new(false);
/// The folders of the mods in play, in load order, whose `lang/` translate the game's data.
static DATA_SOURCES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// Counts the changes of the data's translations: the language's, or the mods' in play.
static DATA_GENERATION: AtomicU32 = AtomicU32::new(0);

/// What the game's own files call things in a language, by the English (`ta_data::lang::own`).
pub type GameWords = std::sync::Arc<dyn Fn(&str) -> HashMap<String, String> + Send + Sync>;

/// Where the original's own words are read from ([`set_game_words`]), and the last read: the
/// language and its words (reading them opens every unit's file).
struct Own {
    read: Option<GameWords>,
    last: Option<(String, HashMap<String, String>)>,
}
static OWN: Mutex<Own> = Mutex::new(Own { read: None, last: None });

/// A text of the game's data (a unit's name, a weapon's, a briefing's paragraph...) in the
/// current language: as the mods in play translate it ([`set_data_sources`]), else as the
/// interface does (the original game's plain words, `ta_data::game_words`), else as the original's
/// files have it themselves ([`set_game_words`]); the text itself where none does. Never the
/// interface's text: that is [`t`]'s, which a mod does not change. The data itself stays in
/// English: this is for what the interface shows, never for what the simulation, the network or a
/// saved game reads.
pub fn td(text: &str) -> &str {
    if !DATA_ACTIVE.load(Ordering::Relaxed) {
        return text;
    }
    let key = text.trim();
    if key.is_empty() {
        return text;
    }
    let Ok(guard) = DATA.read() else { return text };
    guard.as_ref().and_then(|strings| strings.get(key).copied()).unwrap_or(text)
}

/// What is said of a map (`ta_data::map::blurb`) in the current language ([`td`]), with how many it is for.
pub fn of_map(blurb: &str) -> String {
    match ta_data::map::for_up_to(blurb) {
        (words, Some(players)) => {
            let (said, many) = (td(words), tf("Up to {n} players.", &[("n", &players)]));
            // (Chinese and Japanese leave nothing between two sentences.)
            format!("{said}{}{many}", if said.ends_with('。') { "" } else { " " })
        }
        (words, None) => td(words).to_string(),
    }
}

/// The mods in play, by their folders in load order: their `lang/<code>.toml` translate the
/// game's data ([`td`]) from now on, in the current language and every language set after.
/// Mods that are archives give none (their folder is not one).
pub fn set_data_sources(folders: Vec<PathBuf>) {
    *DATA_SOURCES.lock().unwrap_or_else(|e| e.into_inner()) = folders;
    reload_data(true);
}

/// Where the game's own files' words are read from, a language at a time ([`td`] shows them where
/// neither a mod nor the interface has a text).
pub fn set_game_words(read: Option<GameWords>) {
    *OWN.lock().unwrap_or_else(|e| e.into_inner()) = Own { read, last: None };
    reload_data(true);
}

/// The original's own words in the language `code` ([`set_game_words`]), read once a language.
fn own_words(code: &str) -> HashMap<String, String> {
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(read) = own.read.clone() else { return HashMap::new() };
    match &own.last {
        Some((last, words)) if last == code => words.clone(),
        _ => {
            let words = read(code);
            own.last = Some((code.to_string(), words.clone()));
            words
        }
    }
}

/// Goes up each time the data's translations change (with the language, or the mods in play):
/// what keeps translated data text (a sorted list, a briefing) reads it again then.
pub fn data_generation() -> u32 {
    DATA_GENERATION.load(Ordering::Relaxed)
}

/// Puts the data's texts in the language in use together again: a change (`turned`: the language's, or the
/// mods' in play), or else only where they come out otherwise than they were.
fn reload_data(turned: bool) {
    let code = language();
    let strings = if code.is_empty() {
        None
    } else {
        let marked = code == PSEUDO_CODE;
        let mut words: HashMap<String, &'static str> = HashMap::new();
        if !marked {
            words.extend(own_words(&code).into_iter().map(|(english, said)| (english, kept(&said))));
        }
        for (text, key) in ta_data::game_words::all() {
            let said = t(key);
            if said != key {
                words.insert(text.to_string(), said);
            }
        }
        if !marked {
            let folders = DATA_SOURCES.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let merged = ta_data::lang::merged(&folders, &code);
            if !merged.is_empty() {
                log::info!("language {code}: {} of the game's data's texts translated by its mods", merged.len());
            }
            words.extend(merged.into_iter().map(|(english, said)| (english, kept(&said))));
        }
        (!words.is_empty()).then_some(words)
    };
    let active = strings.is_some();
    let mut changed = turned;
    if let Ok(mut guard) = DATA.write() {
        changed |= *guard != strings;
        *guard = strings;
    }
    DATA_ACTIVE.store(active, Ordering::Relaxed);
    if changed {
        DATA_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// Words of a file kept for the program's life (a translation [`t`] and [`td`] hand out, a line a mod gives
/// its computer players), once however often they are read: reading the same files again (another
/// language and back, the mods mounted again) keeps nothing more.
pub fn kept(text: &str) -> &'static str {
    static KEPT: Mutex<Option<std::collections::HashSet<&'static str>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_with(Default::default);
    if let Some(&known) = kept.get(text) {
        return known;
    }
    let made: &'static str = Box::leak(text.to_string().into_boxed_str());
    kept.insert(made);
    made
}

/// `text` in the current language (the English itself when there is no translation).
pub fn t(text: &str) -> &str {
    if !ACTIVE.load(Ordering::Relaxed) || text.trim().is_empty() {
        return text;
    }
    let pseudo = {
        let Ok(guard) = CATALOG.read() else { return text };
        let Some(c) = guard.as_ref() else { return text };
        if let Some(&s) = c.strings.get(text) {
            return s;
        }
        if !c.pseudo {
            note_missing(text);
        }
        c.pseudo
    };
    if pseudo {
        let mut made = PSEUDO.lock().unwrap_or_else(|e| e.into_inner());
        let made = made.get_or_insert_with(HashMap::new);
        if let Some(&s) = made.get(text) {
            return s;
        }
        if made.len() < PSEUDO_MAX {
            let s: &'static str = Box::leak(pseudo_text(text).into_boxed_str());
            made.insert(text.to_string(), s);
            return s;
        }
    }
    text
}

/// `TA_I18N_MISSING=1`: each text shown without a translation in the language in use is
/// logged once (finding what the template lacks; names from the game's data are among them).
fn note_missing(text: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static SEEN: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    if !*ON.get_or_init(|| std::env::var_os("TA_I18N_MISSING").is_some()) {
        return;
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.get_or_insert_with(Default::default).insert(text.to_string()) {
        log::info!("i18n: no translation for {text:?}");
    }
}

/// Marks text kept in constants (tips, lesson steps) for `ta-tools i18n`; it is
/// translated where it is shown, with [`t`].
pub const fn n(text: &str) -> &str {
    text
}

/// `text` in the current language with `{name}` placeholders filled in:
/// `tf("{n} units", &[("n", &count)])`.
pub fn tf(text: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(t(text), args)
}

/// `text` as it is, with its `{name}` placeholders filled in.
pub fn fill(text: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = text.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// A whole number with its digits in threes, as the language in use writes them: 1,250,000
/// in English, 1.250.000 in German, 1 250 000 in French (as the translations of the
/// achievements write theirs).
pub fn grouped(value: u64) -> String {
    grouped_in(value, &language())
}

/// What stands between a number's thousands in the language `code`.
fn thousands(code: &str) -> char {
    match code.split('-').next().unwrap_or("") {
        "da" | "de" | "el" | "es" | "hr" | "it" | "nl" | "pt" | "ro" | "tr" => '.',
        "bg" | "cs" | "fi" | "fr" | "hu" | "nb" | "pl" | "ru" | "sk" | "sv" | "uk" => '\u{a0}',
        _ => ',',
    }
}

/// Whether the language `code` ("" English) writes a comma before a number's decimals: those that
/// do not write one between its thousands.
pub fn decimal_comma(code: &str) -> bool {
    thousands(code) != ','
}

fn grouped_in(value: u64, code: &str) -> String {
    let separator = thousands(code);
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * 2);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) { out.push(separator); }
        out.push(c);
    }
    out
}

/// The code of the language in use ("" for English).
pub fn language() -> String {
    CATALOG.read().ok().and_then(|g| g.as_ref().map(|c| c.code.clone())).unwrap_or_default()
}

/// The letters the interface is written in beside A to Z, in the language in use: those that stand in its translations
/// more than now and then (a name in one of them is no reason), small and capital. Not Chinese, Japanese or Korean, which
/// have faces of their own whatever the rest is set in.
pub fn letters() -> Vec<char> {
    const OFTEN: u32 = 12;
    let mut seen = std::collections::BTreeMap::<char, u32>::new();
    if let Ok(catalog) = CATALOG.read() {
        for text in catalog.iter().flat_map(|c| c.strings.values()) {
            for c in text.chars().filter(|c| !c.is_ascii() && c.is_alphabetic() && u32::from(*c) < 0x2E80) {
                *seen.entry(c).or_default() += 1;
            }
        }
    }
    let often = seen.into_iter().filter(|(_, times)| *times >= OFTEN).map(|(c, _)| c);
    let mut letters: Vec<char> = often.flat_map(|c| [Some(c), c.to_uppercase().next().filter(|_| c.to_uppercase().count() == 1)]).flatten().collect();
    letters.sort_unstable();
    letters.dedup();
    letters
}

/// Goes up each time the language changes, and as it is first set (0: it was not yet).
pub fn generation() -> u32 {
    GENERATION.load(Ordering::Relaxed)
}

/// The letter spacing of the interface's stencil-like capitals: `px` in Latin, Greek and
/// Cyrillic letters; Chinese, Japanese and Korean are set solid.
pub fn tracking(px: f32) -> f32 {
    if CJK.load(Ordering::Relaxed) { 0.0 } else { px }
}

/// Translated text in capitals, as the language writes them: in Turkish and Azerbaijani
/// i is İ (Rust's `to_uppercase` gives I), and Greek capitals bear no accents.
pub fn upper(text: &str) -> String {
    match language().split('-').next() {
        Some("tr" | "az") => text.replace('i', "İ").to_uppercase(),
        Some("el") => greek_capitals(text),
        _ => text.to_uppercase(),
    }
}

/// A name in capitals that may be one of our words (a skin's, a campaign's) or anyone's in any language (a map's, a
/// mod's, a player's): as [`upper`], but that a name which is no word of ours keeps its own i in Turkish ("TIMBERLINE").
pub fn upper_name(text: &str) -> String {
    match language().split('-').next() {
        Some("tr" | "az") if !translation(text) => text.to_uppercase(),
        _ => upper(text),
    }
}

/// Whether `text` is how the language in use says something (they are gathered once a language).
fn translation(text: &str) -> bool {
    type Said = (u32, std::collections::HashSet<&'static str>);
    static SAID: Mutex<Option<Said>> = Mutex::new(None);
    let now = generation();
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.as_ref().is_none_or(|(of, _)| *of != now) {
        *said = Some((now, CATALOG.read().ok().and_then(|c| c.as_ref().map(|c| c.strings.values().copied().collect())).unwrap_or_default()));
    }
    said.as_ref().is_some_and(|(_, words)| words.contains(text))
}

/// Text in Greek capitals: without the accents ("Ναυπηγείο" is ΝΑΥΠΗΓΕΙΟ), but for the word ή alone
/// ("or", which would read as "the"); a diaeresis stays, and one comes where only the accent told two
/// vowels apart ("Μάιος", ΜΑΪΟΣ).
fn greek_capitals(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut stressed = false;
    let letters: Vec<char> = text.chars().collect();
    for (i, &c) in letters.iter().enumerate() {
        let after_stress = std::mem::take(&mut stressed);
        let alone = || !(i > 0 && letters[i - 1].is_alphabetic()) && !letters.get(i + 1).is_some_and(|n| n.is_alphabetic());
        let plain = match c {
            'ή' | 'Ή' if alone() => 'Ή',
            'ά' | 'Ά' => 'Α',
            'έ' | 'Έ' => 'Ε',
            'ή' | 'Ή' => 'Η',
            'ί' | 'Ί' => 'Ι',
            'ό' | 'Ό' => 'Ο',
            'ύ' | 'Ύ' => 'Υ',
            'ώ' | 'Ώ' => 'Ω',
            'ΐ' => 'Ϊ',
            'ΰ' => 'Ϋ',
            'ι' if after_stress => 'Ϊ',
            'υ' if after_stress => 'Ϋ',
            _ => {
                out.extend(c.to_uppercase());
                continue;
            }
        };
        stressed = matches!(c, 'ά' | 'έ' | 'ή' | 'ό' | 'ύ' | 'ώ');
        out.push(plain);
    }
    out
}

/// A key to sort names by as a reader would, whatever language they are shown in: case and the
/// accents of Latin and Greek letters left out ("Ärger" among the A's, "Éclair" among the E's; ß as ss, æ
/// as ae, œ as oe, þ as th), other scripts by their characters. For lists of names that a mod may
/// translate ([`td`]) or the player's language changes.
pub fn sort_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let base = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
            'ď' | 'đ' | 'ð' => 'd',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
            'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
            'ĺ' | 'ļ' | 'ľ' | 'ł' => 'l',
            'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ŕ' | 'ř' => 'r',
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
            'ţ' | 'ť' | 'ț' => 't',
            'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            'ά' => 'α',
            'έ' => 'ε',
            'ή' => 'η',
            'ί' | 'ϊ' | 'ΐ' => 'ι',
            'ό' => 'ο',
            'ύ' | 'ϋ' | 'ΰ' => 'υ',
            'ώ' => 'ω',
            'ς' => 'σ',
            'ß' => { key.push_str("ss"); continue; }
            'æ' => { key.push_str("ae"); continue; }
            'œ' => { key.push_str("oe"); continue; }
            'þ' => { key.push_str("th"); continue; }
            // (Accents written apart, after their letter: left out too.)
            '\u{300}'..='\u{36f}' => continue,
            other => other,
        };
        key.push(base);
    }
    key
}

/// Whether a language's code is Chinese, Japanese or Korean ("zh-Hans", "ja", "ko").
pub fn is_cjk(code: &str) -> bool {
    matches!(code.split('-').next().map(str::to_ascii_lowercase).as_deref(), Some("zh" | "ja" | "ko"))
}

/// Of `available` (from [`languages`]), the one for the computer's language `system` (a
/// tag such as "de-DE", "pt_PT.UTF-8" or "zh-TW"): the same tag, else the same language
/// (Portugal's Portuguese reads Brazil's, every Norwegian the Bokmål); Chinese by its script,
/// Taiwan's, Hong Kong's and Macao's traditional. None for English, or a language without a
/// translation.
pub fn closest(system: &str, available: &[(String, String)]) -> Option<String> {
    let tag = system.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let mut parts = tag.split('-');
    let primary = match parts.next().unwrap_or("") {
        "no" | "nn" => "nb",
        primary => primary,
    };
    if primary.is_empty() || primary == "en" {
        return None;
    }
    let want = if primary == "zh" {
        if parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo")) { "zh-hant".to_string() } else { "zh-hans".to_string() }
    } else {
        tag.clone()
    };
    let codes = || available.iter().map(|(c, _)| c).filter(|c| *c != "en" && *c != PSEUDO_CODE);
    codes().find(|c| c.to_ascii_lowercase() == want).or_else(|| codes().find(|c| c.split('-').next().is_some_and(|p| p.eq_ignore_ascii_case(primary)))).cloned()
}

/// Where languages are looked for: in macOS bundle Resources or beside the program,
/// in the settings folder (players' translations), and in a debug build the source tree.
pub fn language_dirs(settings_dir: &Path) -> Vec<PathBuf> {
    language_dirs_from_exe(settings_dir, std::env::current_exe().ok().as_deref())
}

fn language_dirs_from_exe(settings_dir: &Path, exe: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = exe.and_then(Path::parent) {
        // Match ta_vfs's bundle layout without introducing a UI -> VFS dependency.
        if let Some(contents) = dir.parent()
            && dir.file_name().is_some_and(|n| n == "MacOS")
            && contents.file_name().is_some_and(|n| n == "Contents")
            && contents.parent().and_then(Path::extension).is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            dirs.push(contents.join("Resources/lang"));
        }
        dirs.push(dir.join("lang"));
    }
    dirs.push(settings_dir.join("lang"));
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang"));
    }
    dirs
}

/// The languages available: (code, name), English first, then by name. The template the
/// tools write (`template.toml`) is not one.
pub fn languages(dirs: &[PathBuf]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let Some(code) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            if path.extension().and_then(|x| x.to_str()) != Some("toml") || code == "template" || found.iter().any(|(c, _)| *c == code) {
                continue;
            }
            // (Only the head is read: thousands of strings follow it.)
            let name = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| text.split("\n[strings]").next().and_then(|head| head.parse::<toml::Table>().ok()))
                .and_then(|t| t.get("language")?.get("name")?.as_str().map(str::to_string))
                .unwrap_or_else(|| code.clone());
            found.push((code, name));
        }
    }
    found.sort_by_key(|a| a.1.to_lowercase());
    let mut all = vec![("en".to_string(), "English".to_string())];
    all.extend(found);
    if cfg!(debug_assertions) {
        all.push((PSEUDO_CODE.to_string(), "Pseudo (marks translatable text)".to_string()));
    }
    all
}

/// Switches the interface to `code` ("" or "en": English), read from the first of `dirs`
/// that has it. Unknown or unreadable languages leave English in place.
pub fn set_language(code: &str, dirs: &[PathBuf]) -> Result<(), String> {
    let code = code.trim();
    if code.is_empty() || code.eq_ignore_ascii_case("en") {
        install(None);
        return Ok(());
    }
    if code == PSEUDO_CODE {
        install(Some(Catalog { code: code.to_string(), strings: HashMap::new(), pseudo: true }));
        return Ok(());
    }
    let Some(path) = dirs.iter().map(|d| d.join(format!("{code}.toml"))).find(|p| p.is_file()) else {
        install(None);
        return Err(format!("language '{code}' not found"));
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    match parse(&text) {
        Ok(strings) => {
            log::info!("language {code}: {} strings from {}", strings.len(), path.display());
            install(Some(Catalog { code: code.to_string(), strings, pseudo: false }));
            Ok(())
        }
        Err(e) => {
            install(None);
            Err(format!("{}: {e}", path.display()))
        }
    }
}

/// The `[strings]` of a language file (translations left empty are skipped).
fn parse(text: &str) -> Result<HashMap<String, &'static str>, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.message().to_string())?;
    let Some(strings) = table.get("strings").and_then(|s| s.as_table()) else { return Ok(HashMap::new()) };
    Ok(strings
        .iter()
        .filter_map(|(k, v)| v.as_str().filter(|v| !v.trim().is_empty()).map(|v| (k.clone(), kept(v))))
        .collect())
}

/// A drop-down of `languages` (from [`languages`]) editing a language code ("" = English).
/// Returns whether the choice changed.
pub fn picker(ui: &mut egui::Ui, id: &str, code: &mut String, languages: &[(String, String)]) -> bool {
    use crate::widgets::ListLook as _;
    let current = if code.is_empty() { "en".to_string() } else { code.clone() };
    let shown = languages.iter().find(|(c, _)| *c == current).map_or(current.clone(), |(_, n)| n.clone());
    let mut changed = false;
    let list = egui::ComboBox::from_id_salt(id).selected_text(shown).width(ui.available_width()).show_list(ui, |ui| {
        for (c, name) in languages {
            if ui.selectable_label(*c == current, name).clicked() && *c != current {
                *code = if c == "en" { String::new() } else { c.clone() };
                changed = true;
            }
        }
    });
    let list = crate::widgets::named_by_row(list.response);
    // (A list's row, as the interface's others sound.)
    if changed || list.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
    }
    changed
}

/// "[Skírmísh]": the pseudo-language's version of a string.
fn pseudo_text(text: &str) -> String {
    // (`{name}` placeholders stay as they are, or `tf` would not find them.)
    let mut placeholder = false;
    let accented: String = text
        .chars()
        .map(|c| match c {
            '{' => {
                placeholder = true;
                c
            }
            '}' => {
                placeholder = false;
                c
            }
            c if placeholder => c,
            'a' => 'á',
            'e' => 'é',
            'i' => 'í',
            'o' => 'ó',
            'u' => 'ú',
            'A' => 'Á',
            'E' => 'É',
            'I' => 'Í',
            'O' => 'Ó',
            'U' => 'Ú',
            c => c,
        })
        .collect();
    format!("[{accented}]")
}

fn install(catalog: Option<Catalog>) {
    let active = catalog.is_some();
    CJK.store(catalog.as_ref().is_some_and(|c| is_cjk(&c.code)), Ordering::Relaxed);
    let mut changed = true;
    if let Ok(mut guard) = CATALOG.write() {
        changed = *guard != catalog;
        *guard = catalog;
    }
    ACTIVE.store(active, Ordering::Relaxed);
    // (Set again as it was, as after every battle, nothing that follows it has anything to do anew. The first
    // counts whatever it is.)
    changed |= generation() == 0;
    if changed {
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    // (The data's translations follow the language at once: the mods' files for it.)
    reload_data(changed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_with_their_accents_and_case_left_out() {
        let mut names = ["Zeus", "wombat", "Wächter-Späher", "Äther", "Éclair", "Straße", "Œuvre", "Panzer", "танк", "Ağır Tank"];
        names.sort_by_cached_key(|name| sort_key(name));
        assert_eq!(names, ["Ağır Tank", "Äther", "Éclair", "Œuvre", "Panzer", "Straße", "Wächter-Späher", "wombat", "Zeus", "танк"]);
        assert_eq!(sort_key("Straße"), "strasse");
        assert_eq!(sort_key("A\u{308}rger"), sort_key("Ärger"), "an accent written apart");
        assert_eq!(sort_key("İzmir"), "izmir");
    }

    #[test]
    fn app_bundle_languages_resolve_without_the_working_directory() {
        let settings = Path::new("players/settings");
        let app = Path::new("Applications/TA Reborn.app/Contents");
        let dirs = language_dirs_from_exe(settings, Some(&app.join("MacOS/ta-launcher")));
        assert_eq!(&dirs[..3], &[app.join("Resources/lang"), app.join("MacOS/lang"), settings.join("lang")]);
        let portable = language_dirs_from_exe(settings, Some(Path::new("opt/ta-reborn/ta-launcher")));
        assert_eq!(&portable[..2], &[PathBuf::from("opt/ta-reborn/lang"), settings.join("lang")]);
    }

    #[test]
    fn numbers_are_grouped_as_each_language_writes_them() {
        assert_eq!(grouped_in(0, ""), "0");
        assert_eq!(grouped_in(999, ""), "999");
        assert_eq!(grouped_in(1000, ""), "1,000");
        assert_eq!(grouped_in(1_250_000, "en"), "1,250,000");
        assert_eq!(grouped_in(1_250_000, "de"), "1.250.000");
        assert_eq!(grouped_in(275_800, "pt-BR"), "275.800");
        assert_eq!(grouped_in(10_000, "fr"), "10\u{a0}000");
        assert_eq!(grouped_in(10_000, "nl"), "10.000");
        assert_eq!(grouped_in(10_000, "nb"), "10\u{a0}000");
        assert_eq!(grouped_in(10_000, "ja"), "10,000");
        // (Every language but English and those of Chinese characters writes its decimals after a comma.)
        assert!(ta_data::lang::LANGUAGES.iter().all(|code| decimal_comma(code) != is_cjk(code)) && !decimal_comma(""));
        assert_eq!(grouped_in(u64::MAX, ""), "18,446,744,073,709,551,615");
    }

    #[test]
    fn greek_capitals_bear_no_accents() {
        for (said, capitals) in [("Ναυπηγείο", "ΝΑΥΠΗΓΕΙΟ"), ("Όπλα ή κτίρια", "ΟΠΛΑ Ή ΚΤΙΡΙΑ"), ("Μάιος", "ΜΑΪΟΣ"), ("προϋπόθεση", "ΠΡΟΫΠΟΘΕΣΗ"), ("Ταΐστε", "ΤΑΪΣΤΕ"), ("εύκολο", "ΕΥΚΟΛΟ"), ("Kbot ή Core", "KBOT Ή CORE")] {
            assert_eq!(greek_capitals(said), capitals);
        }
    }

    // (Switching the language is tests/i18n.rs's, in a process of its own: the language is the
    // process's, and the tests here, side by side on its threads, read their text in English.)

    #[test]
    fn the_computers_language_finds_its_translation() {
        let available: Vec<(String, String)> = ["en", "de", "pt-BR", "nb", "zh-Hans", "zh-Hant", "ja", PSEUDO_CODE].iter().map(|c| (c.to_string(), c.to_string())).collect();
        assert_eq!(closest("de-DE", &available).as_deref(), Some("de"));
        assert_eq!(closest("de_AT.UTF-8", &available).as_deref(), Some("de"));
        assert_eq!(closest("pt-BR", &available).as_deref(), Some("pt-BR"));
        assert_eq!(closest("pt-PT", &available).as_deref(), Some("pt-BR"));
        assert_eq!(closest("zh-CN", &available).as_deref(), Some("zh-Hans"));
        assert_eq!(closest("zh-TW", &available).as_deref(), Some("zh-Hant"));
        assert_eq!(closest("zh-Hant-HK", &available).as_deref(), Some("zh-Hant"));
        assert_eq!(closest("ja-JP", &available).as_deref(), Some("ja"));
        assert_eq!(closest("en-AU", &available), None);
        assert_eq!(closest("nb-NO", &available).as_deref(), Some("nb"));
        assert_eq!(closest("nn-NO", &available).as_deref(), Some("nb"));
        assert_eq!(closest("no", &available).as_deref(), Some("nb"));
        assert_eq!(closest("th-TH", &available), None);
        assert_eq!(closest("", &available), None);
    }
}
