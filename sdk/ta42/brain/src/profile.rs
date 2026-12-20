//! The unit limits of a map's AI profile: the file its schema names for TA's computer players
//! (`aiprofile`: `DEFAULT`, `SeaBattle`...), `ai/<profile>.txt` in the battle's content, read
//! through [`Battle::read_ai_file`]. TA42 AI keeps to its limits: no more of a kind standing than
//! the profile allows for its difficulty.
//!
//! What it reads, by its own rules (the files are plain text, a line each):
//!
//! - `plan easy`, `plan medium` and `plan hard` each begin the lines for that difficulty (TA42
//!   AI's Normal reads `medium`'s). Lines before the first `plan` are for every difficulty, and
//!   those after a `plan` of another word for none.
//! - `Limit <name> <count>`: at most that many of what it names standing, finished or not (0: none
//!   at all; below 0: no limit). `<name>` is a unit's name, or a word its category lists (`CONSTR`,
//!   `PLANT`, `ARM`...): every unit whose category does. A line naming a unit outranks one naming a
//!   word of its category; of two of the same kind, the later counts. A line whose count is no
//!   whole number is passed over.
//! - Everything else, `Weight` lines among it, is passed over: TA42 AI chooses what to build by
//!   its own scores.
//! - Words are matched whatever their case; `//` begins a comment, to the end of its line.

/// The difficulty a profile's lines are for, as its `plan` lines name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Easy,
    Medium,
    Hard,
}

impl Plan {
    fn of(word: &str) -> Option<Plan> {
        match word.to_ascii_lowercase().as_str() {
            "easy" => Some(Plan::Easy),
            "medium" => Some(Plan::Medium),
            "hard" => Some(Plan::Hard),
            _ => None,
        }
    }
}

/// A profile's `Limit` lines for one difficulty, in the file's order: what each names (in
/// capitals), and its count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    lines: Vec<(String, i64)>,
}

impl Limits {
    /// The `Limit` lines of `text` for `plan`.
    pub fn read(text: &str, plan: Plan) -> Limits {
        let mut lines = Vec::new();
        // (Before the first `plan` line: every difficulty's.)
        let mut ours = true;
        for line in text.lines() {
            let line = line.split("//").next().unwrap_or("");
            let mut words = line.split_whitespace();
            let Some(first) = words.next() else { continue };
            if first.eq_ignore_ascii_case("plan") {
                ours = words.next().and_then(Plan::of) == Some(plan);
                continue;
            }
            if !ours || !first.eq_ignore_ascii_case("limit") {
                continue;
            }
            let (Some(name), Some(count)) = (words.next(), words.next()) else { continue };
            let Ok(count) = count.parse::<i64>() else { continue };
            lines.push((name.to_ascii_uppercase(), count));
        }
        Limits { lines }
    }

    /// Whether it limits nothing.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The most of a unit standing (`name`, and the words of its `category`), or `None` for no
    /// limit.
    pub fn of(&self, name: &str, category: &str) -> Option<u32> {
        let name = name.to_ascii_uppercase();
        let own = self.lines.iter().rev().find(|(n, _)| *n == name);
        let by_category = || self.lines.iter().rev().find(|(n, _)| category.split_whitespace().any(|w| w.eq_ignore_ascii_case(n)));
        let (_, count) = own.or_else(by_category)?;
        u32::try_from(*count).ok()
    }
}

/// Whether the profile is one of a war at sea, its maps mostly water (TA's `SeaBattle` and
/// `Waterwrld`): the yards are built wherever they can stand, not only where the sea reaches
/// the enemy, and more of them.
pub fn at_sea(profile: &str) -> bool {
    ["seabattle", "waterwrld"].iter().any(|p| profile.trim().eq_ignore_ascii_case(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "// a profile\nLimit ARMFAV 4\nplan easy\nWeight ARMRAD 0.25\nLimit constr 3\nLimit ARMCK 1 // one\nplan medium\nLimit CONSTR 5\nLimit armck -1\nLimit ARMSTUMP x\nplan any\nLimit ARMBULL 0\n";

    #[test]
    fn a_profiles_limits_are_its_difficultys_a_units_own_first() {
        let easy = Limits::read(PROFILE, Plan::Easy);
        // (Before the first plan: every difficulty's.)
        assert_eq!(easy.of("ARMFAV", "ARM"), Some(4));
        assert_eq!(easy.of("armck", "ARM CONSTR LEVEL1"), Some(1), "a unit's own line outranks its category's");
        assert_eq!(easy.of("ARMCV", "ARM CONSTR"), Some(3));
        assert_eq!(easy.of("ARMBULL", "ARM"), None, "a plan of another word is for no difficulty");
        let medium = Limits::read(PROFILE, Plan::Medium);
        assert_eq!(medium.of("ARMCK", "ARM CONSTR"), None, "below 0: no limit");
        assert_eq!(medium.of("ARMCV", "arm constr"), Some(5));
        assert_eq!(medium.of("ARMSTUMP", "ARM"), None, "a count that is no whole number is passed over");
        assert!(Limits::read(PROFILE, Plan::Hard).of("ARMCV", "ARM CONSTR").is_none());
        assert!(Limits::read("", Plan::Hard).is_empty());
        assert!(at_sea("SeaBattle") && at_sea("waterwrld") && !at_sea("DEFAULT"));
    }
}
