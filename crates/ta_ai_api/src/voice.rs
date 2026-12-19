//! What a computer player says in the battle's chat: answers to its allies' signals, which the game
//! words in each player's language ([`Answer`]), and a mod's computer player's lines of its own,
//! keyed in its mod's `mod.toml` and translated by its `lang/` ([`Line`]). Nothing said changes the
//! battle; each computer shows what its player hears.

/// How an ally's signal was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Units are on their way to defend the spot `to` asked about.
    Defending { to: u8 },
    /// Nothing to send to defend it (no army at hand, or not enough to hold it).
    CannotDefend { to: u8 },
    /// Our army cannot get there (across water, up a cliff).
    CannotReach { to: u8 },
    /// Our next attack goes where `to` asked; and now it does.
    WillAttack { to: u8 },
    Attacking { to: u8 },
    /// Sent `to` so much metal and energy (the answer says so; [`Command::Share`](crate::Command::Share)
    /// sends them).
    Sent { to: u8, metal: i32, energy: i32 },
    /// Nothing of what `to` needs to spare.
    NothingToSpare { to: u8 },
}

impl Answer {
    /// The ally it answers.
    pub fn to(&self) -> u8 {
        match *self {
            Answer::Defending { to }
            | Answer::CannotDefend { to }
            | Answer::CannotReach { to }
            | Answer::WillAttack { to }
            | Answer::Attacking { to }
            | Answer::Sent { to, .. }
            | Answer::NothingToSpare { to } => to,
        }
    }
}

/// Whom a line is said to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// One ally (said to anyone else, nobody hears it).
    Ally(u8),
    /// Its allies.
    Allies,
    /// Everyone in the battle (a player who turned the ENEMY TRANSMISSIONS setting off hears no
    /// enemy's).
    Everyone,
}

/// What fills a blank of a line (`{name}` in its words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blank {
    /// A whole number.
    Number(i64),
    /// A unit type, by its name as the player's language has it.
    UnitType(usize),
    /// A player, as the interface names them ("You", their name, "AI (Hard)").
    Player(u8),
}

/// A line of the computer player's own: the key its mod's `mod.toml` gives it among the computer
/// player's lines (`[computer_player.lines]`), whom it is said to, and what fills its blanks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub to: Audience,
    pub key: String,
    pub blanks: Vec<(String, Blank)>,
}

/// Things said in a call (a think, or the start: answers and lines together), at most; and by a
/// computer player in a minute of battle. Past either, they are not heard.
pub const SAID_A_CALL: usize = 4;
pub const SAID_A_MINUTE: usize = 12;
/// A line's key, at most (bytes), its blanks, and a blank's name: past them, it is not heard.
pub const KEY_MAX: usize = 64;
pub const BLANKS_MAX: usize = 8;
pub const BLANK_NAME_MAX: usize = 32;

/// Whether `key` may name a line: 1 to [`KEY_MAX`] letters (a to z, either case), digits, hyphens
/// and underscores. The same rule for a blank's name, to [`BLANK_NAME_MAX`].
pub fn is_key(key: &str, most: usize) -> bool {
    (1..=most).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The names of the blanks a line's words have (`{name}`), in order, each once; and whether every
/// brace is part of one (an unclosed `{`, a stray `}` or a blank of no name is shown as written).
pub fn blanks(words: &str) -> (Vec<&str>, bool) {
    let mut names: Vec<&str> = Vec::new();
    let mut whole = true;
    let mut rest = words;
    while let Some(i) = rest.find(['{', '}']) {
        if rest[i..].starts_with('}') {
            whole = false;
            rest = &rest[i + 1..];
            continue;
        }
        let after = &rest[i + 1..];
        match after.find(['{', '}']) {
            Some(j) if after[j..].starts_with('}') && is_key(&after[..j], BLANK_NAME_MAX) => {
                if !names.contains(&&after[..j]) {
                    names.push(&after[..j]);
                }
                rest = &after[j + 1..];
            }
            _ => {
                whole = false;
                rest = after;
            }
        }
    }
    (names, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lines_blanks_are_read_from_its_words() {
        assert_eq!(blanks("Wave {n} of {count} on its way, {n}!"), (vec!["n", "count"], true));
        assert_eq!(blanks("No blanks."), (vec![], true));
        assert_eq!(blanks("{who} {"), (vec!["who"], false));
        assert_eq!(blanks("} {a b} {} {x}"), (vec!["x"], false));
        assert_eq!(blanks("{{x}}"), (vec!["x"], false));
        assert!(is_key("attack-1_ok", KEY_MAX) && !is_key("", KEY_MAX) && !is_key("é", KEY_MAX) && !is_key(&"a".repeat(65), KEY_MAX));
    }

    #[test]
    fn an_answer_knows_whom_it_answers() {
        assert_eq!(Answer::Sent { to: 3, metal: 10, energy: 0 }.to(), 3);
        assert_eq!(Answer::Attacking { to: 1 }.to(), 1);
    }
}
