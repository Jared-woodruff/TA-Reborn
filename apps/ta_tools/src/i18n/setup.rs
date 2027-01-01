//! What the installers say (`installer/texts.toml`) in every language: `ta-tools i18n lang` takes the English there
//! among the interface's strings, and from their translations writes `installer/texts.nsh`, which the Windows setup is
//! built with, and the comments of the Linux desktop entry. Both are kept in the repository, so that packaging needs
//! no tool of ours; a test holds them to the languages.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};

/// The texts, from the repository root.
pub const TEXTS: &str = "installer/texts.toml";
const NSH: &str = "installer/texts.nsh";
const DESKTOP: &str = "installer/linux/ta-reborn.desktop";

/// The languages NSIS knows ours as (its files' names), the numbers Windows has for them, and the keys NSIS's own buttons
/// take in them (Back, Browse, Cancel, Install and Next, in its `.nlf` files).
const LANGUAGES: [(&str, &str, u16, &str); 25] = [
    ("de", "German", 1031, "zdiw"), ("fr", "French", 1036, "pais"), ("es", "SpanishInternational", 3082, "aeis"), ("it", "Italian", 1040, "ifta"),
    ("pt-BR", "PortugueseBR", 1046, "vrip"), ("nl", "Dutch", 1043, "obiv"), ("sv", "Swedish", 1053, "tlin"), ("da", "Danish", 1030, "tein"),
    ("nb", "Norwegian", 1044, "tgin"), ("fi", "Finnish", 1035, "eas"), ("pl", "Polish", 1045, "wpzd"), ("cs", "Czech", 1029, "zrid"),
    ("sk", "Slovak", 1051, "spna"), ("hu", "Hungarian", 1038, "vtm"), ("ro", "Romanian", 1048, "pari"), ("hr", "Croatian", 1050, "npid"),
    ("bg", "Bulgarian", 1026, "нроиа"), ("el", "Greek", 1032, "πνε"), ("ru", "Russian", 1049, "нбуд"), ("uk", "Ukrainian", 1058, "нгвд"),
    ("tr", "Turkish", 1055, "gkl"), ("ja", "Japanese", 1041, "brin"), ("ko", "Korean", 1042, ""), ("zh-Hans", "SimpChinese", 2052, "pbcin"),
    ("zh-Hant", "TradChinese", 1028, "brin"),
];
/// Those of its English ones.
const ENGLISH_KEYS: &str = "brin";

/// The font the setup's pages are set in, by the language's number: Windows' own, which stays as crisp as the artwork at
/// any size of the desktop; for the scripts that one lacks, the one Windows itself has in them. (Each language is given
/// its own, as NSIS passes over those once one is set for all: Segoe UI then borrowed each letter wherever Windows found
/// it, two of a word from two fonts.)
fn font(language: u16) -> &'static str {
    match language {
        1041 => "Yu Gothic UI",
        1042 => "Malgun Gothic",
        2052 => "Microsoft YaHei UI",
        1028 => "Microsoft JhengHei UI",
        _ => "Segoe UI",
    }
}

/// A text of the installers'.
pub struct Text {
    id: String,
    pub text: String,
    /// What the setup fills in, by the names in the text: as NSIS has it.
    fills: Vec<(String, String)>,
    /// A button or a choice, with a key of its own.
    key: bool,
    /// The desktop entry's comment.
    desktop: bool,
}

/// The installers' texts in the repository at `root`, as they stand in their file.
pub fn read(root: &Path) -> Result<Vec<Text>> {
    parse(&std::fs::read_to_string(root.join(TEXTS)).with_context(|| TEXTS.to_string())?)
}

fn parse(toml: &str) -> Result<Vec<Text>> {
    let table: toml::Table = toml.parse().with_context(|| TEXTS.to_string())?;
    let mut texts = Vec::new();
    for entry in table.get("text").and_then(|t| t.as_array()).into_iter().flatten().filter_map(|t| t.as_table()) {
        let of = |key: &str| entry.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let id = of("id").context("a text of the installers' without an id")?;
        let text = of("text").with_context(|| format!("{id} has no text"))?;
        let fills: Vec<(String, String)> = entry.iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "text")).filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
        for name in placeholders(&text) {
            ensure!(fills.iter().any(|(k, _)| *k == name), "{id}: nothing is said of what {{{name}}} stands for");
        }
        ensure!(id.chars().all(|c| c.is_ascii_alphanumeric()) && !texts.iter().any(|t: &Text| t.id == id), "{id}: letters alone, and once");
        let is = |key: &str| entry.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
        texts.push(Text { id, text, fills, key: is("key"), desktop: is("desktop") });
    }
    Ok(texts)
}

/// The names between braces in `text`, sorted.
fn placeholders(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text.split('{').skip(1).filter_map(|part| part.split_once('}').map(|(name, _)| name.to_string())).collect();
    names.sort();
    names
}

/// Writes the installers' texts out in every language of `languages` (each language's strings, by its code).
pub fn write(root: &Path, languages: &BTreeMap<String, BTreeMap<String, String>>) -> Result<()> {
    let texts = read(root)?;
    std::fs::write(root.join(NSH), nsh(&texts, languages))?;
    let desktop = root.join(DESKTOP);
    let old = std::fs::read_to_string(&desktop).with_context(|| DESKTOP.to_string())?;
    std::fs::write(desktop, desktop_entry(&old, &texts, languages))?;
    println!("{} texts of the installers' -> {NSH}, {DESKTOP}", texts.len());
    Ok(())
}

/// `text` in a language with these strings: in English where it has no translation, or one that leaves out what the
/// setup fills in.
fn said<'a>(text: &'a Text, strings: Option<&'a BTreeMap<String, String>>) -> &'a str {
    strings.and_then(|s| s.get(&text.text)).filter(|t| !t.trim().is_empty() && placeholders(t) == placeholders(&text.text)).unwrap_or(&text.text)
}

/// The Windows setup's: its languages, then each text in each.
fn nsh(texts: &[Text], languages: &BTreeMap<String, BTreeMap<String, String>>) -> String {
    let mut out = String::from(
        "; What the setup says, in every language: written by `ta-tools i18n lang` from installer\\texts.toml and\n\
         ; lang\\*.toml, not by hand. (Windows' language picks; English, the first, where there is none of it.)\n\n",
    );
    let known = || LANGUAGES.iter().filter(|(code, ..)| languages.contains_key(*code));
    for (name, id) in std::iter::once(("English", 1033)).chain(known().map(|&(_, name, id, _)| (name, id))) {
        out.push_str(&format!("!insertmacro MUI_LANGUAGE \"{name}\"\nSetFont /LANG={id} \"{}\" 9\n", font(id)));
    }
    let every: Vec<(Option<&BTreeMap<String, String>>, u16, &str)> =
        std::iter::once((None, 1033, ENGLISH_KEYS)).chain(known().map(|(code, _, id, taken)| (languages.get(*code), *id, *taken))).collect();
    // (The buttons and choices stand on one page: each has a key of its own there.)
    let buttons: Vec<Vec<(&str, String)>> = every.iter().map(|(strings, _, taken)| keyed(texts, *strings, taken)).collect();
    for text in texts.iter().filter(|t| !t.desktop) {
        out.push('\n');
        for (strings, id, _) in &every {
            out.push_str(&format!("LangString TXT_{} {id} \"{}\"\n", text.id, nsis(text, said(text, *strings))));
        }
        for ((_, id, _), buttons) in every.iter().zip(&buttons) {
            if let Some((_, said)) = buttons.iter().find(|(button, _)| *button == text.id) {
                out.push_str(&format!("LangString KEY_{} {id} \"{}\"\n", text.id, nsis(text, said)));
            }
        }
    }
    out
}

/// A text as NSIS has it between quotes, what the setup fills in put in its place.
fn nsis(text: &Text, said: &str) -> String {
    let mut out = said.replace('$', "$$").replace('"', "$\\\"").replace('\n', "$\\r$\\n");
    for (name, value) in &text.fills {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// The buttons and choices in a language with these strings, by their texts' ids, each with an `&` before the letter of
/// the key that presses it: one no other of them has, nor NSIS's own buttons (`taken`). The first letter of a word, a
/// capital sooner than another, else any letter of theirs. In Chinese, Japanese and Korean the English one's, in brackets
/// after the words, as Windows' own programs have it.
fn keyed<'a>(texts: &'a [Text], strings: Option<&BTreeMap<String, String>>, taken: &str) -> Vec<(&'a str, String)> {
    let mut taken: Vec<char> = taken.chars().collect();
    let mut keyed = Vec::new();
    for text in texts.iter().filter(|t| t.key) {
        let said = said(text, strings);
        let brackets = said.chars().any(|c| c as u32 >= 0x1100);
        let from: Vec<char> = if brackets { text.text.chars().collect() } else { said.chars().collect() };
        let begins = |i: usize| i == 0 || !from[i - 1].is_alphabetic();
        let mut letters: Vec<usize> = (0..from.len()).filter(|&i| pressed(from[i]).is_some()).collect();
        letters.sort_by_key(|&i| (!begins(i), !from[i].is_uppercase()));
        let key = letters.into_iter().find(|&i| pressed(from[i]).is_some_and(|k| !taken.contains(&k)));
        taken.extend(key.and_then(|i| pressed(from[i])));
        let words = match key {
            Some(i) if brackets => format!("{said}(&{})", from[i].to_ascii_uppercase()),
            Some(i) => from[..i].iter().chain(&['&']).chain(&from[i..]).collect(),
            None => said.to_string(),
        };
        keyed.push((text.id.as_str(), words));
    }
    keyed
}

/// The key `c` is on, where every keyboard of its script has one for it alone.
fn pressed(c: char) -> Option<char> {
    let c = c.to_lowercase().next()?;
    (c.is_ascii_lowercase() || ('α'..='ω').contains(&c) && c != 'ς' || ('а'..='я').contains(&c)).then_some(c)
}

/// The desktop entry with its comment in every language (`Comment[de]=`), after the English one.
fn desktop_entry(old: &str, texts: &[Text], languages: &BTreeMap<String, BTreeMap<String, String>>) -> String {
    let mut out = String::new();
    for line in old.lines().filter(|l| !l.starts_with("Comment[")) {
        let Some(text) = texts.iter().find(|t| t.desktop).filter(|_| line.starts_with("Comment=")) else {
            out.push_str(&format!("{line}\n"));
            continue;
        };
        out.push_str(&format!("Comment={}\n", text.text));
        for (code, ..) in LANGUAGES {
            let Some(strings) = languages.get(code) else { continue };
            let said = said(text, Some(strings));
            if said != text.text {
                let locale = match code { "zh-Hans" => "zh_CN", "zh-Hant" => "zh_TW", "pt-BR" => "pt_BR", code => code };
                out.push_str(&format!("Comment[{locale}]={said}\n"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every language of the repository's, by its code.
    fn languages() -> BTreeMap<String, BTreeMap<String, String>> {
        let mut all = BTreeMap::new();
        for file in std::fs::read_dir(root().join("lang")).unwrap().flatten() {
            let path = file.path();
            let code = path.file_stem().unwrap().to_string_lossy().into_owned();
            if code == "template" || path.extension().is_none_or(|x| x != "toml") { continue; }
            let table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
            all.insert(code, table["strings"].as_table().unwrap().iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect());
        }
        all
    }

    #[test]
    fn a_text_as_the_setup_has_it() {
        let texts = parse("[[text]]\nid = \"Gone\"\ntext = \"{folder}\\nis gone: \\\"{again}\\\" for $5.\"\nfolder = \"$0\"\nagain = \"$(TXT_Again)\"\n\n[[text]]\nid = \"Again\"\ntext = \"Look again\"\nkey = true\n").unwrap();
        let german = BTreeMap::from([("Look again".to_string(), "Nochmals suchen".to_string()), (texts[0].text.clone(), "{folder} ist weg".to_string())]);
        let japanese = BTreeMap::from([("Look again".to_string(), "再検索".to_string())]);
        let out = nsh(&texts, &BTreeMap::from([("de".to_string(), german), ("ja".to_string(), japanese)]));
        assert!(out.contains("LangString TXT_Gone 1033 \"$0$\\r$\\nis gone: $\\\"$(TXT_Again)$\\\" for $$5.\"\n"), "{out}");
        // (A translation that leaves out what is filled in is none.)
        assert!(out.contains("LangString TXT_Gone 1031 \"$0$\\r$\\nis gone"), "{out}");
        assert!(out.contains("LangString KEY_Again 1033 \"&Look again\"\n") && out.contains("LangString KEY_Again 1031 \"&Nochmals suchen\"\n") && out.contains("LangString KEY_Again 1041 \"再検索(&L)\"\n"), "{out}");
        assert!(out.find("\"English\"").unwrap() < out.find("\"German\"").unwrap() && !out.contains("\"French\""));
        assert!(parse("[[text]]\nid = \"A\"\ntext = \"{what} is missing\"\n").is_err(), "nothing told of {{what}}");
    }

    /// Every button and choice of the setup's page has a key of its own, in every language.
    #[test]
    fn a_key_for_every_button() {
        let english = |ids: &[&str]| parse(&ids.iter().enumerate().map(|(i, t)| format!("[[text]]\nid = \"{}\"\ntext = \"{t}\"\nkey = true\n", (b'A' + i as u8) as char)).collect::<String>()).unwrap();
        let said = |texts: &[Text], taken| keyed(texts, None, taken).into_iter().map(|(_, said)| said).collect::<Vec<_>>();
        assert_eq!(said(&english(&["Get it on GOG.com", "Get it on Steam", "Get it again"]), ENGLISH_KEYS), ["&Get it on GOG.com", "Get it on &Steam", "Get it &again"]);
        assert_eq!(said(&english(&["Ähnlich", "né"]), "n"), ["Ä&hnlich", "né"], "letters with accents have no key of their own everywhere");
        let (texts, languages) = (read(&root()).unwrap(), languages());
        for (code, .., taken) in LANGUAGES {
            let mut keys: Vec<char> = taken.chars().collect();
            for (id, said) in keyed(&texts, languages.get(code), taken) {
                let key = said.split_once('&').and_then(|(_, after)| pressed(after.chars().next()?));
                let key = key.unwrap_or_else(|| panic!("{code}: no key left for {id}: {said}"));
                assert!(!keys.contains(&key), "{code}: {said}: the key is another's already");
                keys.push(key);
            }
        }
    }

    /// The setup has every language the game has, the texts it asks for are all there and none is there for nothing, and the
    /// files written from them are as the languages have them now.
    #[test]
    fn the_setup_speaks_every_language() {
        assert!(LANGUAGES.iter().map(|l| l.0).eq(ta_data::lang::LANGUAGES), "the languages, in the game's order");
        let (texts, languages) = (read(&root()).unwrap(), languages());
        let script = std::fs::read_to_string(root().join("installer/ta_reborn.nsi")).unwrap();
        let script = script.lines().filter(|l| !l.trim_start().starts_with(';')).collect::<Vec<_>>().join("\n");
        for text in &texts {
            let asked = [format!("$(TXT_{})", text.id), format!("$(KEY_{})", text.id)].iter().any(|name| script.contains(name));
            assert!(asked != text.desktop, "{}: said by the setup, or by the desktop entry", text.id);
        }
        for name in script.split("$(TXT_").skip(1).chain(script.split("$(KEY_").skip(1)).filter_map(|s| s.split_once(')')) {
            assert!(texts.iter().any(|t| t.id == name.0), "{} is asked for by the setup", name.0);
        }
        let written = |file: &str| std::fs::read_to_string(root().join(file)).unwrap().replace("\r\n", "\n");
        assert!(written(NSH) == nsh(&texts, &languages), "{NSH}: run `ta-tools i18n lang`");
        assert!(written(DESKTOP) == desktop_entry(&written(DESKTOP), &texts, &languages), "{DESKTOP}: run `ta-tools i18n lang`");
    }
}
