//! How near a name comes to what was typed into the box for everything (`crate::pages`' `finder`): the whole
//! of it, its start, the start of its words, their initials, the middle of one; and, once nothing at all is
//! found, a name a letter or two off. Names and what is typed are compared in a plain form: in lower case,
//! without accents, apostrophes and marks ("Seton’s Clutch" is found by "setons cl", "Fjörd" by "fjord").

use std::ops::Range;

/// How near a name comes, 0 the nearest ([`Asked::rank`]).
pub type Rank = u8;
/// A name that is typed whole, or whose start is; the start of one of its words, or of several; its initials;
/// letters inside it; the words it goes by besides its name.
pub const WHOLE: Rank = 0;
pub const START: Rank = 1;
pub const WORD: Rank = 2;
pub const WORDS: Rank = 3;
pub const INITIALS: Rank = 4;
pub const INSIDE: Rank = 5;
pub const KNOWN: Rank = 6;
/// A letter or two off ([`Asked::nearly`]).
pub const NEARLY: Rank = 7;

/// The plain letters of a letter with an accent, or of two written as one.
fn folded(letter: char) -> Option<&'static str> {
    Some(match letter {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' | 'ė' => "e",
        'ğ' => "g",
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => "i",
        'ł' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ő' | 'ō' => "o",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'ť' | 'ţ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ů' | 'ű' | 'ū' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ž' | 'ż' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'ё' => "е",
        _ => return None,
    })
}

/// The letters `text` is compared by, each with the bytes of `text` it is written with: one space between
/// words, none at either end.
fn letters(text: &str) -> Vec<(char, Range<usize>)> {
    let mut letters: Vec<(char, Range<usize>)> = Vec::with_capacity(text.len());
    for (at, written) in text.char_indices() {
        if matches!(written, '\'' | '’' | '‘' | '`') {
            continue;
        }
        let bytes = at..at + written.len_utf8();
        for letter in written.to_lowercase() {
            match folded(letter) {
                Some(plain) => letters.extend(plain.chars().map(|plain| (plain, bytes.clone()))),
                None if letter.is_alphanumeric() => letters.push((letter, bytes.clone())),
                // (An accent written after its letter.)
                None if ('\u{300}'..='\u{36f}').contains(&letter) => {}
                None if letters.last().is_some_and(|(last, _)| *last != ' ') => letters.push((' ', bytes.clone())),
                None => {}
            }
        }
    }
    if letters.last().is_some_and(|(last, _)| *last == ' ') {
        letters.pop();
    }
    letters
}

/// `text` as it is compared.
pub fn plain(text: &str) -> String {
    letters(text).into_iter().map(|(letter, _)| letter).collect()
}

/// What was typed, ready to be looked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    whole: String,
    words: Vec<String>,
}

impl Asked {
    pub fn new(text: &str) -> Asked {
        let whole = plain(text);
        Asked { words: whole.split(' ').filter(|word| !word.is_empty()).map(str::to_string).collect(), whole }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Its words, in the form they are compared in.
    pub fn text(&self) -> &str {
        &self.whole
    }

    /// Its words of more than `letters` letters, where it has shorter ones besides.
    pub fn longer_than(&self, letters: usize) -> Option<Asked> {
        self.only(|_, word| word.chars().count() > letters)
    }

    /// What is left of it with only the words `keep` keeps, where that is some of them.
    fn only(&self, keep: impl Fn(usize, &str) -> bool) -> Option<Asked> {
        let words: Vec<String> = self.words.iter().enumerate().filter(|(at, word)| keep(*at, word)).map(|(_, word)| word.clone()).collect();
        (!words.is_empty() && words.len() < self.words.len()).then(|| Asked { whole: words.join(" "), words })
    }

    /// How near the nearest of `names` comes to it (one thing's: as the player reads it, and in English), or
    /// else the words it is `known` by besides. None: this is another. A single letter finds only what has a
    /// word beginning with it.
    pub fn rank(&self, names: &[&str], known: &str) -> Option<Rank> {
        if self.is_empty() {
            return None;
        }
        let near = names.iter().filter_map(|name| self.near(&plain(name))).min();
        if near.is_some() || known.is_empty() || self.whole.chars().count() < 2 {
            return near;
        }
        let all = plain(&format!("{} {known}", names.join(" ")));
        self.words.iter().all(|word| all.split(' ').any(|known| known.starts_with(word.as_str()))).then_some(KNOWN)
    }

    fn near(&self, name: &str) -> Option<Rank> {
        if name.is_empty() {
            return None;
        }
        if name == self.whole {
            return Some(WHOLE);
        }
        if name.starts_with(&self.whole) {
            return Some(START);
        }
        if name.contains(&format!(" {}", self.whole)) {
            return Some(WORD);
        }
        if self.starts_words_of(name) {
            return Some(WORDS);
        }
        if self.whole.chars().count() < 2 {
            return None;
        }
        if self.words.len() == 1 && initials(name).starts_with(&self.whole) {
            return Some(INITIALS);
        }
        self.words.iter().all(|word| name.contains(word.as_str())).then_some(INSIDE)
    }

    /// Whether each word typed starts a word of `name`, each another one.
    fn starts_words_of(&self, name: &str) -> bool {
        let mut words: Vec<&str> = name.split(' ').collect();
        self.words.iter().all(|word| {
            let at = words.iter().position(|known| known.starts_with(word.as_str()));
            at.map(|at| words.remove(at)).is_some()
        })
    }

    /// Whether one of `names` is it but for a slip: each word typed a letter off one of the name's (or off
    /// how it starts), two letters from eight on; shorter ones as they are.
    pub fn nearly(&self, names: &[&str]) -> bool {
        self.words.iter().any(|word| slips(word) > 0) && names.iter().any(|name| {
            let name = plain(name);
            self.words.iter().all(|word| name.split(' ').any(|known| off_by(word, known) <= slips(word)))
        })
    }

    /// What is left of it without the words of `verb` ("turn off naval" without "turn off disable"), where
    /// it has some of them and more besides. The last word typed may be one of the verb's still being
    /// written (from its second letter on: the first is as good as any other's).
    pub fn without(&self, verb: &str) -> Option<Asked> {
        let verb = plain(verb);
        let last = self.words.len().saturating_sub(1);
        self.only(|at, word| !verb.split(' ').any(|known| known == word || at == last && word.chars().nth(1).is_some() && known.starts_with(word)))
    }

    /// The parts of `name` that answer it (bytes), for its letters to be lit; none where it was found by
    /// something else.
    pub fn marks(&self, name: &str) -> Vec<Range<usize>> {
        let letters = letters(name);
        let text: Vec<char> = letters.iter().map(|(letter, _)| *letter).collect();
        // (Its first letter's bytes to its last's.)
        let run = |from: usize, len: usize| letters[from].1.start..letters[from + len - 1].1.end;
        let find = |word: &str, begins: bool, taken: &[(usize, usize)]| {
            let word: Vec<char> = word.chars().collect();
            (0..(text.len() + 1).saturating_sub(word.len()))
                .filter(|&at| !word.is_empty() && text[at..at + word.len()] == word[..] && (!begins || at == 0 || text[at - 1] == ' '))
                .find(|&at| !taken.iter().any(|&(from, len)| at < from + len && from < at + word.len()))
                .map(|at| (at, word.len()))
        };
        if let Some((at, len)) = find(&self.whole, true, &[]) {
            return vec![run(at, len)];
        }
        let mut found: Vec<(usize, usize)> = Vec::new();
        for word in &self.words {
            match find(word, true, &found).or_else(|| find(word, false, &found)) {
                Some(at) => found.push(at),
                None => {
                    found.clear();
                    break;
                }
            }
        }
        if found.is_empty() && self.words.len() == 1 {
            let begins: Vec<usize> = (0..text.len()).filter(|&at| at == 0 || text[at - 1] == ' ').collect();
            if self.whole.chars().count() > 1 && initials(&text.iter().collect::<String>()).starts_with(&self.whole) {
                found = begins.into_iter().take(self.whole.chars().count()).map(|at| (at, 1)).collect();
            }
        }
        found.sort_unstable();
        found.into_iter().map(|(at, len)| run(at, len)).collect()
    }
}

/// The first letters of the words of `name` (plain): "ctc" of "coast to coast".
fn initials(name: &str) -> String {
    name.split(' ').filter_map(|word| word.chars().next()).collect()
}

/// How many letters may be off in a word typed.
fn slips(word: &str) -> usize {
    match word.chars().count() {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// How many letters `typed` is off `known`, or how `known` starts, whichever is less: one left out, one too
/// many, one for another, or two the wrong way round.
fn off_by(typed: &str, known: &str) -> usize {
    let (typed, known): (Vec<char>, Vec<char>) = (typed.chars().collect(), known.chars().collect());
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=known.len()).collect();
    for (i, &letter) in typed.iter().enumerate() {
        let mut row = vec![i + 1; known.len() + 1];
        for (j, &other) in known.iter().enumerate() {
            row[j + 1] = (last[j] + usize::from(letter != other)).min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && letter == known[j - 1] && typed[i - 1] == other {
                row[j + 1] = row[j + 1].min(before[j - 1] + 1);
            }
        }
        before = std::mem::replace(&mut last, row);
    }
    last.into_iter().min().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(typed: &str, name: &str) -> Option<Rank> {
        Asked::new(typed).rank(&[name], "")
    }

    /// The nearer a name comes to what was typed the lower its rank, whatever the capitals, the accents and
    /// the marks.
    #[test]
    fn names_are_ranked_by_how_near_they_come() {
        assert_eq!(rank("coast to coast", "Coast To Coast"), Some(WHOLE));
        assert_eq!(rank("Coast", "Coast To Coast"), Some(START));
        assert_eq!(rank("to c", "Coast To Coast"), Some(WORD));
        assert_eq!(rank("coast coast", "Coast To Coast"), Some(WORDS));
        assert_eq!(rank("tr sup", "Supply Train"), Some(WORDS), "in any order");
        assert_eq!(rank("ctc", "Coast To Coast"), Some(INITIALS));
        assert_eq!(rank("oast", "Coast To Coast"), Some(INSIDE));
        assert_eq!(rank("coast three", "Coast To Coast"), None);
        assert_eq!(rank("setons", "Seton’s Clutch (SC)"), Some(START));
        assert_eq!(rank("seton's cl", "Seton’s Clutch (SC)"), Some(START));
        assert_eq!(rank("fjord", "Fjörd-Pass"), Some(START));
        assert_eq!(rank("fjord pass", "Fjörd-Pass"), Some(WHOLE));
        assert_eq!(rank("strasse", "Straße"), Some(WHOLE));
        assert_eq!(rank("  ", "Coast To Coast"), None);
        assert_eq!(rank("", ""), None);
    }

    /// One letter finds what begins with it, not everything it is in.
    #[test]
    fn a_letter_finds_what_begins_with_it() {
        assert_eq!(rank("c", "Coast To Coast"), Some(START));
        assert_eq!(rank("t", "Coast To Coast"), Some(WORD));
        assert_eq!(rank("a", "Coast To Coast"), None);
        assert_eq!(Asked::new("g").rank(&["Coast To Coast"], "green"), None);
    }

    /// What it goes by besides its name comes after every name; the nearest of its names counts.
    #[test]
    fn other_words_come_last() {
        assert_eq!(Asked::new("fps").rank(&["BENCHMARK"], "performance test fps"), Some(KNOWN));
        assert_eq!(Asked::new("bench fps").rank(&["BENCHMARK"], "performance test fps"), Some(KNOWN));
        assert_eq!(Asked::new("formance").rank(&["BENCHMARK"], "performance test fps"), None, "by their start");
        assert_eq!(Asked::new("maps").rank(&["KARTEN", "MAPS"], ""), Some(WHOLE));
    }

    /// A slip of the finger is forgiven in a word of four letters, two in one of eight; a short word is taken
    /// at its word.
    #[test]
    fn a_letter_off_is_nearly_it() {
        let nearly = |typed: &str, name: &str| Asked::new(typed).nearly(&[name]);
        for typed in ["caost", "coats", "coas", "cooast", "coqst", "coast to caost"] {
            assert!(nearly(typed, "Coast To Coast"), "{typed}");
        }
        assert!(nearly("strategc", "Strategic Icons") && nearly("startegci", "Strategic Icons"));
        assert!(!nearly("cxxst", "Coast To Coast"));
        assert!(!nearly("tx", "Coast To Coast"), "two letters are what they are");
        assert!(!nearly("caost tx", "Coast To Coast"));
    }

    /// A verb typed with a name is taken out of it, before it or after, the last word as far as it is written.
    #[test]
    fn a_verb_is_taken_out_of_what_was_typed() {
        let left = |typed: &str, verb: &str| Asked::new(typed).without(verb).map(|asked| asked.whole);
        assert_eq!(left("turn off naval", "turn off disable").as_deref(), Some("naval"));
        assert_eq!(left("naval off", "turn off disable").as_deref(), Some("naval"));
        assert_eq!(left("coast ed", "edit").as_deref(), Some("coast"));
        assert_eq!(left("ed coast", "edit"), None, "only the last word may be half written");
        assert_eq!(left("naval o", "on off"), None, "one letter is no verb yet");
        assert_eq!(left("turn off", "turn off disable"), None, "nothing left to do it to");
        assert_eq!(left("coast", "edit"), None);
        assert_eq!(Asked::new("auf der metal heck").longer_than(3).map(|asked| asked.whole).as_deref(), Some("metal heck"));
        assert_eq!(Asked::new("metal heck").longer_than(3), None);
    }

    /// The letters of a name that answer what was typed, in its own writing.
    #[test]
    fn the_letters_that_answer_are_marked() {
        let marked = |typed: &str, name: &'static str| Asked::new(typed).marks(name).into_iter().map(|range| &name[range]).collect::<Vec<_>>();
        assert_eq!(marked("coast", "Coast To Coast"), ["Coast"]);
        assert_eq!(marked("coast coast", "Coast To Coast"), ["Coast", "Coast"]);
        assert_eq!(marked("ctc", "Coast To Coast"), ["C", "T", "C"]);
        assert_eq!(marked("setons c", "Seton’s Clutch"), ["Seton’s C"]);
        assert_eq!(marked("strasse", "Lange Straße"), ["Straße"]);
        assert_eq!(marked("oast", "Coast To Coast"), ["oast"]);
        assert_eq!(marked("fps", "BENCHMARK"), Vec::<&str>::new());
        assert_eq!(marked("", "Coast"), Vec::<&str>::new());
    }
}
