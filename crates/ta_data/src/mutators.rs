//! Mutators, as the skirmish page and the lobby offer them and as presets give them: their names
//! (`ta_sim::Mutators::parse`'s, which the game reads them with), the values the page offers, and
//! a mod's presets (`mutators/*.toml`), listed after TA Reborn's own:
//!
//! ```toml
//! name = "Long Siege"
//! description = "Twice the resources, tougher units, and ten minutes to dig in."
//!
//! [mutators]
//! resources = 8
//! toughness = 8
//! no_rush = 10
//! no_air = true
//! ```

use serde::Deserialize;

use crate::scenario::Unread;

/// Income, in quarters of TA's, as the page offers it (×0.5 to ×4).
pub const RESOURCES: [u8; 6] = [2, 4, 6, 8, 12, 16];
/// Build power, as many times TA's.
pub const BUILD_SPEEDS: [u8; 4] = [1, 2, 3, 4];
/// How tough units are, in quarters (×0.5 to ×3).
pub const TOUGHNESS: [u8; 5] = [2, 4, 6, 8, 12];
/// The ceasefire's minutes (0: none).
pub const NO_RUSH: [u8; 7] = [0, 3, 5, 10, 15, 20, 30];

/// A mutator a preset names: its value a number (one of the page's choices) or a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number(&'static [u8]),
    Switch,
}

/// The mutators by the names `ta_sim::Mutators::parse` reads (`no_rush_minutes` too, for
/// `no_rush`), with what each takes.
pub const NAMES: [(&str, Kind); 10] = [
    ("resources", Kind::Number(&RESOURCES)),
    ("build_speed", Kind::Number(&BUILD_SPEEDS)),
    ("toughness", Kind::Number(&TOUGHNESS)),
    ("no_rush", Kind::Number(&NO_RUSH)),
    ("no_rush_minutes", Kind::Number(&NO_RUSH)),
    ("no_air", Kind::Switch),
    ("no_naval", Kind::Switch),
    ("no_nukes", Kind::Switch),
    ("no_artillery", Kind::Switch),
    ("no_experimentals", Kind::Switch),
];

/// What a mutator `name` takes, where it is one.
pub fn kind(name: &str) -> Option<Kind> {
    NAMES.iter().find(|(n, _)| *n == name).map(|&(_, kind)| kind)
}

/// A mod's preset as its file gives it: its name and words (English), and its mutators in the
/// file's order, each with its value as written.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub description: String,
    pub mutators: Vec<(String, toml::Value)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    mutators: toml::Table,
}

/// A fault in a preset: what is wrong with a mutator it names (its name), told by the mod check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No mutator of this name: the game passes it over.
    Unknown(String),
    /// A value the game cannot take at all (a list, a table, words with a comma): it keeps the
    /// mutator as TA has it.
    Unreadable(String),
    /// A number of a mutator that takes one, not a whole number from 0 to 255: the game keeps
    /// the mutator as TA has it.
    NotNumber(String),
    /// A number the page does not offer: it plays, the page's list shows it as it is.
    Unoffered(String, u64),
    /// A switch's value that is not true or false (nor 1 or 0): the game takes it as on.
    NotSwitch(String),
}

impl Fault {
    /// The mutator it is about, as the preset names it.
    pub fn name(&self) -> &str {
        match self {
            Fault::Unknown(name) | Fault::Unreadable(name) | Fault::NotNumber(name) | Fault::Unoffered(name, _) | Fault::NotSwitch(name) => name,
        }
    }
}

/// A value as the game reads it (`Mutators::parse` takes words): a string's words, a number's
/// digits, true or false; none for a list or a table, or words with a comma, which it cannot take.
fn text(value: &toml::Value) -> Option<String> {
    let text = match value {
        toml::Value::String(words) => words.trim().to_string(),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        _ => return None,
    };
    (!text.contains(',')).then_some(text)
}

impl Preset {
    /// A preset's file, as the game reads it: a name it must have, words it may have, and its
    /// `[mutators]`.
    pub fn parse(text: &str) -> Result<Preset, Unread> {
        let file: File = toml::from_str(text).map_err(|e| Unread::of(&e, text))?;
        if file.name.trim().is_empty() {
            return Err(Unread { message: "a preset needs a name".into(), line: None });
        }
        // (The file's order: `toml::Table` keeps its keys sorted, so they are put back in it.)
        let mut mutators: Vec<(String, toml::Value)> = file.mutators.into_iter().collect();
        mutators.sort_by_key(|(name, _)| key_line(text, name).unwrap_or(usize::MAX));
        // (A name of TA Reborn's own presets' is theirs: one of a mod's is told apart by its mod.)
        Ok(Preset { name: file.name.trim().to_string(), description: file.description.trim().to_string(), mutators })
    }

    /// Its mutators as `ta_sim::Mutators::parse` reads them: `resources=8,no_rush=10,no_air=true`
    /// (a value it cannot take left out: the mutator as TA has it).
    pub fn spec(&self) -> String {
        self.mutators.iter().filter_map(|(name, value)| Some(format!("{name}={}", text(value)?))).collect::<Vec<_>>().join(",")
    }

    /// What the game would not read as written (see [`Fault`]), as `Mutators::parse` reads each
    /// value.
    pub fn faults(&self) -> Vec<Fault> {
        let mut out = Vec::new();
        for (name, value) in &self.mutators {
            let Some(kind) = kind(name) else {
                out.push(Fault::Unknown(name.clone()));
                continue;
            };
            let Some(text) = text(value) else {
                out.push(Fault::Unreadable(name.clone()));
                continue;
            };
            match kind {
                Kind::Number(offered) => match text.parse::<u8>() {
                    Ok(n) if offered.contains(&n) => {}
                    Ok(n) => out.push(Fault::Unoffered(name.clone(), u64::from(n))),
                    Err(_) => out.push(Fault::NotNumber(name.clone())),
                },
                Kind::Switch => {
                    if !matches!(text.as_str(), "true" | "false" | "1" | "0") {
                        out.push(Fault::NotSwitch(name.clone()));
                    }
                }
            }
        }
        out
    }
}

/// The line (from 1) that sets the mutator `key` in a preset's text: in its `[mutators]`, else
/// the first line that sets it (`key = ...`).
pub fn key_line(text: &str, key: &str) -> Option<usize> {
    crate::scenario::table_key_line(text, "mutators", key).or_else(|| {
        text.lines().position(|line| {
            let line = line.trim_start();
            line.strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('='))
        }).map(|i| i + 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIEGE: &str = "name = \"Long Siege\"\ndescription = \"Dig in.\"\n\n[mutators]\nresources = 8\nno_rush = 10\nno_air = true\n";

    /// A preset read as the game reads it: its name, words and mutators in the file's order, as
    /// `Mutators::parse` takes them.
    #[test]
    fn a_preset_is_read_into_the_mutators_words() {
        let preset = Preset::parse(SIEGE).unwrap();
        assert_eq!((preset.name.as_str(), preset.description.as_str()), ("Long Siege", "Dig in."));
        assert_eq!(preset.spec(), "resources=8,no_rush=10,no_air=true");
        assert!(preset.faults().is_empty());
        assert_eq!(Preset::parse("description = \"x\"").unwrap_err().line, Some(1), "a preset needs a name");
        assert_eq!(Preset::parse("name = \" \"").unwrap_err().message, "a preset needs a name");
        assert!(Preset::parse("name = \"x\"\ncolour = \"red\"\n").is_err(), "a key presets have not");
    }

    /// What the game would not read as written: a name it does not know, a number that is none
    /// or one the page does not offer, a switch that is neither true nor false.
    #[test]
    fn a_presets_faults_are_its_mutators_the_game_does_not_read() {
        let preset = Preset::parse("name = \"x\"\n[mutators]\nno_tanks = true\nresources = 5\ntoughness = 300\nno_air = \"yes\"\nbuild_speed = 2\nno_naval = 1\nno_rush = \"10\"\nno_nukes = [true]\n").unwrap();
        assert_eq!(preset.faults(), [
            Fault::Unknown("no_tanks".into()),
            Fault::Unoffered("resources".into(), 5),
            Fault::NotNumber("toughness".into()),
            Fault::NotSwitch("no_air".into()),
            Fault::Unreadable("no_nukes".into()),
        ]);
        assert_eq!(preset.spec(), "no_tanks=true,resources=5,toughness=300,no_air=yes,build_speed=2,no_naval=1,no_rush=10", "as the game reads them: a list it cannot take left out");
        assert_eq!(key_line("name = \"x\"\n[mutators]\n  resources= 5\n", "resources"), Some(3));
    }
}
