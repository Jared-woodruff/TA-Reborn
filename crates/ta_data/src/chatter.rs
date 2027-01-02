//! How a mod's computer players speak (docs/MODDING.md, "Computer players' names and words"): the
//! names, the title and the lines of those of its sides, a way of speaking to a file,
//! `chatter/*.toml`:
//!
//! ```toml
//! sides = ["RAIDERS"]
//! title = "WARLORD"
//! names = ["Old Jack", "Redhand", "The Widow"]
//! like = "brash"
//!
//! [lines]
//! greeting = ["Nice land you have there. Had.", "Nothing personal. It is only the metal."]
//! lost_unit = "That {unit} was borrowed anyway."
//! idle = []
//! ```
//!
//! What it does not give it says as one of TA Reborn's own manners does ([`LIKE`]); at a moment
//! given no lines at all (`idle` above) it holds its tongue. The game draws who speaks how
//! (`apps/ta_game/src/chatter.rs`); nothing of it plays a part in a battle.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::scenario::Unread;

/// TA Reborn's own manners, whose lines stand in for those a file leaves out: an Arm officer's, a
/// Core intelligence's, a mercenary's; and none's.
pub const LIKE: [&str; 4] = ["proud", "cold", "brash", "none"];

/// The manner a file that names none falls back on: the only one that speaks for no side of TA's.
pub const LIKE_WITHOUT: &str = "brash";

/// A moment that may prompt a line: its key in `[lines]`, and the blanks the game fills in a line of it
/// beside `{name}`, the speaker's own, which every line may have.
pub struct Moment {
    pub key: &'static str,
    pub blanks: &'static [&'static str],
}

const fn moment(key: &'static str) -> Moment {
    Moment { key, blanks: &[] }
}

const fn of_a_unit(key: &'static str) -> Moment {
    Moment { key, blanks: &["unit"] }
}

/// An answer to what the player said on the chat.
const fn answer(key: &'static str) -> Moment {
    Moment { key, blanks: &["units"] }
}

/// Every moment, as docs/MODDING.md lists them (a test there holds the two together).
pub const MOMENTS: [Moment; 45] = [
    moment("greeting"),
    moment("rematch_won"),
    moment("rematch_lost"),
    moment("first_contact"),
    of_a_unit("killed_unit"),
    of_a_unit("lost_unit"),
    of_a_unit("killed_experimental"),
    of_a_unit("lost_experimental"),
    moment("took_building"),
    moment("lost_building"),
    moment("battle_won"),
    moment("battle_lost"),
    of_a_unit("captured"),
    of_a_unit("experimental"),
    of_a_unit("enemy_experimental"),
    moment("nuke_launched"),
    moment("nuke_incoming"),
    moment("outnumber"),
    moment("outnumbered"),
    moment("stalling"),
    moment("commander_hit"),
    moment("killed_commander"),
    moment("lost_commander"),
    moment("last_stand"),
    Moment { key: "milestone", blanks: &["minutes"] },
    moment("idle"),
    moment("cheat"),
    moment("won"),
    moment("defeated"),
    answer("hello"),
    answer("good_game"),
    answer("taunted"),
    answer("surrender"),
    answer("truce"),
    answer("compliment"),
    answer("sorry"),
    answer("help"),
    answer("ask_who"),
    answer("ask_where"),
    answer("ask_how_winning"),
    answer("ask_how_losing"),
    answer("ask_building"),
    answer("ask_how_many"),
    answer("question"),
    answer("chat"),
];

/// The blank every line may have.
pub const NAME: &str = "name";

/// The most characters of a line that are read before it is gone: as many as a line of a mod's own
/// computer player.
pub const LONGEST: usize = 200;

/// The moment of that key.
pub fn known(key: &str) -> Option<&'static Moment> {
    MOMENTS.iter().find(|m| m.key == key)
}

/// A way of speaking, as its file gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manner {
    /// The sides (upper case) whose computer players speak so; none: any side's may.
    pub sides: Vec<String>,
    /// What one is, under its name on its card (English).
    pub title: String,
    /// The names they go by: one at least.
    pub names: Vec<String>,
    /// Whose lines stand in for those it does not give: one of [`LIKE`].
    pub like: String,
    /// Its lines (English) by their moments' keys, those of the moments there are; a moment with none
    /// is let pass in silence.
    pub lines: BTreeMap<&'static str, Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    names: Vec<String>,
    #[serde(default)]
    sides: Vec<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    like: Option<String>,
    #[serde(default)]
    lines: toml::Table,
}

/// Something in a file the game reads otherwise than written: the key it is about, as the file has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// `like` is none of [`LIKE`]: [`LIKE_WITHOUT`] is taken.
    Like(String),
    /// No moment of this name: its lines are never said.
    Moment(String),
    /// A moment's lines that are neither words nor a list of them: passed over, as if not given.
    NotWords(String),
    /// A line of a moment with a blank the game does not fill there: it is said with the braces.
    Blank { moment: String, blank: String },
    /// A line of a moment longer than [`LONGEST`].
    Long { moment: String, characters: usize },
}

/// The blanks of a line, `{unit}`'s names.
fn blanks(line: &str) -> Vec<&str> {
    line.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(name, _)| name).collect()
}

/// A moment's lines as its key gives them: a list of words, or the words alone for one; none where it is
/// neither (empty lines left out).
fn words(value: &toml::Value) -> Option<Vec<String>> {
    let line = |v: &toml::Value| v.as_str().map(|s| s.trim().to_string());
    let list = match value {
        toml::Value::Array(list) => list.iter().map(line).collect::<Option<Vec<_>>>()?,
        one => vec![line(one)?],
    };
    Some(list.into_iter().filter(|l| !l.is_empty()).collect())
}

impl Manner {
    /// A file as the game reads it: the names it must have, and what it may have beside.
    pub fn parse(text: &str) -> Result<Manner, Unread> {
        Self::read(text).map(|(manner, _)| manner)
    }

    /// [`Manner::parse`], and what the game reads otherwise than written.
    pub fn read(text: &str) -> Result<(Manner, Vec<Fault>), Unread> {
        let file: File = toml::from_str(text).map_err(|e| Unread::of(&e, text))?;
        let mut names: Vec<String> = Vec::new();
        for name in file.names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
        if names.is_empty() {
            return Err(Unread { message: "it gives no names for its speakers".into(), line: key_line(text, "names") });
        }
        let mut faults = Vec::new();
        let given = file.like.as_deref().map(str::trim).filter(|l| !l.is_empty()).unwrap_or(LIKE_WITHOUT);
        let like = LIKE.iter().find(|l| l.eq_ignore_ascii_case(given)).copied().unwrap_or_else(|| {
            faults.push(Fault::Like(given.to_string()));
            LIKE_WITHOUT
        });
        let mut lines = BTreeMap::new();
        // (In the file's order, for what is told of them: `toml::Table` keeps its keys sorted.)
        let mut entries: Vec<(&String, &toml::Value)> = file.lines.iter().collect();
        entries.sort_by_key(|(key, _)| moment_line(text, key).unwrap_or(usize::MAX));
        for (key, value) in entries {
            let Some(moment) = known(key) else {
                faults.push(Fault::Moment(key.clone()));
                continue;
            };
            let Some(said) = words(value) else {
                faults.push(Fault::NotWords(key.clone()));
                continue;
            };
            for line in &said {
                if let Some(blank) = blanks(line).into_iter().find(|b| *b != NAME && !moment.blanks.contains(b)) {
                    faults.push(Fault::Blank { moment: key.clone(), blank: blank.to_string() });
                }
                let characters = line.chars().count();
                if characters > LONGEST {
                    faults.push(Fault::Long { moment: key.clone(), characters });
                }
            }
            lines.insert(moment.key, said);
        }
        let sides = file.sides.iter().map(|s| s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty()).collect();
        Ok((Manner { sides, title: file.title.trim().to_string(), names, like: like.to_string(), lines }, faults))
    }

    /// Its words the game translates (`lang/`): its title, and every line, each once.
    pub fn words(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for text in std::iter::once(self.title.as_str()).chain(self.lines.values().flatten().map(String::as_str)) {
            if !text.is_empty() && !out.contains(&text) {
                out.push(text);
            }
        }
        out
    }
}

/// The line (from 1) of a file that gives the lines of a moment.
pub fn moment_line(text: &str, key: &str) -> Option<usize> {
    crate::scenario::table_key_line(text, "lines", key)
}

/// The line (from 1) of a file that sets `key` outside its `[lines]`.
pub fn key_line(text: &str, key: &str) -> Option<usize> {
    let outside = text.lines().take_while(|line| !line.trim_start().starts_with('['));
    outside.enumerate().find(|(_, line)| line.trim_start().strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('='))).map(|(i, _)| i + 1)
}

/// The ways of speaking the mods bring, in the order of their files' names (one that does not read is
/// left out, and logged).
pub fn read(vfs: &ta_vfs::Vfs) -> Vec<Manner> {
    let mut out = Vec::new();
    for path in vfs.list("chatter", Some("toml"), false) {
        let Some(bytes) = vfs.read_opt(&path) else { continue };
        match Manner::parse(&String::from_utf8_lossy(&bytes)) {
            Ok(manner) => out.push(manner),
            Err(fault) => log::warn!("{path}: {fault}: nobody speaks so"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAIDERS: &str = "sides = [\"Raiders\"]\ntitle = \"WARLORD\"\nnames = [\"Old Jack\", \" Redhand \", \"Old Jack\", \"\"]\n\n[lines]\ngreeting = [\"Nice land. {name}'s now.\", \"Nothing personal.\"]\nlost_unit = \"That {unit} was borrowed anyway.\"\nidle = []\n";

    /// A file read as the game reads it: its sides in capitals, each name once, lines in a list or one
    /// alone, a moment given none kept as that; without a manner to fall back on, the mercenary's.
    #[test]
    fn a_way_of_speaking_is_read() {
        let (manner, faults) = Manner::read(RAIDERS).unwrap();
        assert!(faults.is_empty(), "{faults:?}");
        assert_eq!((manner.sides, manner.title, manner.like), (vec!["RAIDERS".to_string()], "WARLORD".into(), "brash".into()));
        assert_eq!(manner.names, ["Old Jack", "Redhand"]);
        let lines: Vec<(&str, usize)> = manner.lines.iter().map(|(k, l)| (*k, l.len())).collect();
        assert_eq!(lines, [("greeting", 2), ("idle", 0), ("lost_unit", 1)]);
        assert_eq!(Manner::parse(RAIDERS).unwrap().words(), ["WARLORD", "Nice land. {name}'s now.", "Nothing personal.", "That {unit} was borrowed anyway."]);
        let like = |like: &str| Manner::parse(&format!("names = [\"X\"]\nlike = \"{like}\"")).unwrap().like;
        assert_eq!([like("Cold"), like("none"), like("")], ["cold", "none", "brash"]);
    }

    /// Without names there is nobody to speak; a key the format does not have is told with its line.
    #[test]
    fn a_file_without_names_does_not_read() {
        assert!(Manner::parse("title = \"X\"").is_err());
        let none = Manner::parse("title = \"X\"\nnames = [\" \"]").unwrap_err();
        assert_eq!((none.message.as_str(), none.line), ("it gives no names for its speakers", Some(2)));
        assert_eq!(Manner::parse("names = [\"X\"]\nvoice = \"deep\"").unwrap_err().line, Some(2));
    }

    /// What would not be said as written is told, in the file's order; the rest is read.
    #[test]
    fn what_is_read_otherwise_than_written_is_told() {
        let long = "a".repeat(LONGEST + 1);
        let text = format!("names = [\"X\"]\nlike = \"polite\"\n[lines]\nquestion = \"{long}\"\ngreeting = \"Ours: {{units}}.\"\nfarewell = \"Bye.\"\nhello = 5\nmilestone = [\"{{minutes}} minutes, {{name}}.\", \"{{units}} left.\"]\nask_how_many = \"{{units}}.\"\n");
        let (manner, faults) = Manner::read(&text).unwrap();
        assert_eq!(faults, [
            Fault::Like("polite".into()),
            Fault::Long { moment: "question".into(), characters: LONGEST + 1 },
            Fault::Blank { moment: "greeting".into(), blank: "units".into() },
            Fault::Moment("farewell".into()),
            Fault::NotWords("hello".into()),
            Fault::Blank { moment: "milestone".into(), blank: "units".into() },
        ]);
        assert_eq!(manner.like, LIKE_WITHOUT);
        assert!(!manner.lines.contains_key("hello") && manner.lines["milestone"].len() == 2);
        assert_eq!((moment_line(&text, "farewell"), key_line(&text, "like"), key_line(&text, "greeting")), (Some(6), Some(2), None));
    }

    /// The moments' keys are all different, and the guide lists them all, and no other, with their blanks.
    #[test]
    fn the_guide_lists_every_moment() {
        let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/MODDING.md")).unwrap();
        let section = guide.split("#### Computer players' names and words").nth(1).expect("its section").split("\n#### ").next().unwrap();
        let mut listed: Vec<&str> = section.lines().filter_map(|l| l.strip_prefix("| `")).flat_map(|l| {
            let keys = l.split(" | ").next().unwrap_or("");
            keys.split('`').filter(|k| !k.trim().is_empty() && k.chars().all(|c| c.is_ascii_lowercase() || c == '_')).collect::<Vec<_>>()
        }).collect();
        listed.sort_unstable();
        let mut keys: Vec<&str> = MOMENTS.iter().map(|m| m.key).collect();
        keys.sort_unstable();
        assert_eq!(listed, keys);
        keys.dedup();
        assert_eq!(keys.len(), MOMENTS.len());
    }

    /// The mods' files are read in the order of their names, one that does not read left out.
    #[test]
    fn the_mods_ways_of_speaking_are_read() {
        let root = std::env::temp_dir().join(format!("ta_chatter_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("chatter")).unwrap();
        for (file, text) in [("b.toml", RAIDERS), ("a.toml", "names = [\"X\"]"), ("c.toml", "names = ["), ("notes.txt", "names = [\"Y\"]")] {
            std::fs::write(root.join("chatter").join(file), text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&root, "raiders").unwrap();
        let read = read(&vfs);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(read.iter().map(|m| m.names[0].as_str()).collect::<Vec<_>>(), ["X", "Old Jack"]);
    }
}
