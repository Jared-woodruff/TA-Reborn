//! Retail-style computer-player profiles (`ai/*.txt`): `Weight` and `Limit` lines grouped under
//! `plan` blocks, saying how strongly a computer player builds each unit and how many of one may
//! stand. A map's schema names one (`aiprofile`, [`MapSchema::ai_profile`](crate::map::MapSchema::ai_profile));
//! the battle reads it through the VFS and resolves it against its units.
//!
//! The mechanics are retail's, down to its quirks:
//!
//! - A `plan` line opens the gate for its difficulty (`plan any` opens it for all; `plan easy`,
//!   `plan medium`, `plan hard` for that one). Retail reads only the first argument, a `plan` line
//!   with no argument or an unknown one closes the gate, and every `plan` line resets it — so
//!   lines before any `plan` line, and lines under a closed gate, apply nowhere.
//! - `Weight <name> <float>` multiplies the matched units' build weight; `Limit <name> <int>`
//!   sets theirs (0 bans the unit, -1 leaves it unlimited). Both read their value the way
//!   retail's C runtime does: `atof`/`atoi` on the token — a missing or malformed value reads 0,
//!   and a valueless `Limit` genuinely bans the unit, as `ai/missions.txt`'s does in retail.
//! - A name resolves against the units: an exact unit name hits that one unit; a miss falls back
//!   to every unit whose TDF `Category=` lists the name as a word (`ARM`, `PLANT`, `CONSTR`,
//!   `LEVEL3`, ...), with no lock on them. An exact hit locks the unit against later lines, and
//!   weights and limits keep separate locks, so `Weight ARM 0.2` followed by `Weight ARMRAD
//!   0.25` multiplies the radars twice and then locks them.
//! - Weights are applied in file order, each `clamp(trunc(current × value), 0, 100)`: the
//!   clamping makes them non-commutative. The product of a weight (u8) and a float32 value is
//!   exact in f64, so the truncation below is bit-for-bit retail's 80-bit result.
//!
//! Keywords, difficulties, unit names and category words are all matched case-insensitively, as
//! retail's comparator is. `//` starts a comment to the end of the line.

/// A retail profile difficulty, as the `plan` lines of `ai/*.txt` name them. (TA Reborn's
/// [`Difficulty`](ta_ai::Difficulty) maps onto it: Normal plays Medium's plans.)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiDifficulty {
    Easy,
    Medium,
    Hard,
}

const DIFFICULTIES: [AiDifficulty; 3] = [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard];

impl AiDifficulty {
    /// The word a `plan` line uses for it.
    pub fn word(self) -> &'static str {
        match self {
            AiDifficulty::Easy => "easy",
            AiDifficulty::Medium => "medium",
            AiDifficulty::Hard => "hard",
        }
    }
}

/// Which `plan` block a directive fell under. Retail clears its gate at every `plan` line and
/// opens it only for a matching difficulty (or `any`); directives before any `plan` line, or
/// under a closed gate, apply at no difficulty.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    /// `plan any`: applies at every difficulty.
    Any,
    /// `plan easy`/`medium`/`hard`: applies at that difficulty only.
    Only(AiDifficulty),
    /// No open gate: `plan` with no argument, an unknown one, or no `plan` line yet.
    Closed,
}

impl Gate {
    fn opens_for(self, difficulty: AiDifficulty) -> bool {
        match self {
            Gate::Any => true,
            Gate::Only(d) => d == difficulty,
            Gate::Closed => false,
        }
    }
}

/// One `Weight`/`Limit` line of a profile, with the gate of the `plan` block it fell under.
#[derive(Clone, Debug)]
pub enum Directive {
    /// `Weight <name> <float>`: multiplies the matched units' build weight.
    Weight { name: String, value: f32, gate: Gate },
    /// `Limit <name> <int>`: sets the matched units' build limit (0 bans; -1 unlimited).
    Limit { name: String, value: i32, gate: Gate },
}

impl Directive {
    /// The name as written (resolution is case-insensitive).
    pub fn name(&self) -> &str {
        match self {
            Directive::Weight { name, .. } | Directive::Limit { name, .. } => name,
        }
    }

    /// The gate of its `plan` block.
    pub fn gate(&self) -> Gate {
        match self {
            Directive::Weight { gate, .. } | Directive::Limit { gate, .. } => *gate,
        }
    }
}

/// A parsed `ai/*.txt`: its directives in file order (order matters: retail applies them one by
/// one, and the clamping makes the multiplications non-commutative).
#[derive(Clone, Debug, Default)]
pub struct AiProfile {
    directives: Vec<Directive>,
}

/// The units a profile's names resolve against: each unit's name (its TDF key) and its raw
/// `Category=` line, in the same order.
pub struct ProfileUnits<'a> {
    pub names: Vec<&'a str>,
    pub categories: Vec<&'a str>,
}

/// Whether a profile's name marks a sea-centric map (SeaBattle, Waterwrld), where the navy
/// is the war: the computers' yard gates look past where the sea reaches there and keep room
/// for more yards than a land-war map allows.
pub fn is_sea(name: &str) -> bool {
    matches!(name.trim().to_ascii_lowercase().as_str(), "seabattle" | "waterwrld")
}

/// What a profile resolves to, per unit (in [`ProfileUnits`]' order): the build weight (0..=100,
/// default 100) and the build limit (-1 unlimited, 0 banned, n = at most n standing; default
/// -1). Units the profile does not name keep the defaults, as in retail.
#[derive(Clone, Debug, Default)]
pub struct AiProfileTables {
    pub weights: Vec<u8>,
    pub limits: Vec<i32>,
    /// Names no unit and no category word matched (retail skips them silently; we report them).
    pub unknown: Vec<String>,
}

impl AiProfile {
    /// Parse a profile's text: whitespace-separated words, `//` running to the end of its line,
    /// keywords matched case-insensitively.
    pub fn parse(text: &str) -> AiProfile {
        let words = tokenize(text);
        let mut directives = Vec::new();
        let mut gate = Gate::Closed;
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            i += 1;
            if word.eq_ignore_ascii_case("plan") {
                // Retail reads only the first argument; any other one (or none) closes the
                // gate, and every `plan` line resets it.
                gate = match words.get(i) {
                    Some(arg) => {
                        i += 1;
                        if arg.eq_ignore_ascii_case("any") {
                            Gate::Any
                        } else {
                            DIFFICULTIES.iter().copied().find(|&d| arg.eq_ignore_ascii_case(d.word())).map_or(Gate::Closed, Gate::Only)
                        }
                    }
                    None => Gate::Closed,
                };
            } else if word.eq_ignore_ascii_case("weight") || word.eq_ignore_ascii_case("limit") {
                let weight = word.eq_ignore_ascii_case("weight");
                // The name and value words are taken as they come; a missing one reads the
                // empty word, whose `atof`/`atoi` is 0 (a valueless `Limit` bans, as in retail).
                let name = words.get(i).copied().unwrap_or("");
                let value = words.get(i + 1).copied().unwrap_or("");
                i += 2;
                if weight {
                    directives.push(Directive::Weight { name: name.to_string(), value: parse_atof(value), gate });
                } else {
                    directives.push(Directive::Limit { name: name.to_string(), value: parse_atoi(value), gate });
                }
            }
            // Any other word is skipped, as retail's dispatch skips what it does not know.
        }
        AiProfile { directives }
    }

    /// The directives that apply at a difficulty: those under a `plan` line naming it, or `any`.
    pub fn directives(&self) -> &[Directive] {
        &self.directives
    }

    /// Resolve the profile's directives for a difficulty against a battle's units, in file
    /// order: each multiplies (Weight) or sets (Limit) the units its name matches, an exact unit
    /// name locking them against later lines and category words locking nothing.
    pub fn tables(&self, difficulty: AiDifficulty, units: &ProfileUnits) -> AiProfileTables {
        let n = units.names.len();
        debug_assert_eq!(n, units.categories.len());
        let mut tables = AiProfileTables { weights: vec![100; n], limits: vec![-1; n], unknown: Vec::new() };
        // Retail keeps the locks of weights and limits apart: an exact line locks the unit
        // against later lines of its own kind, not the other's.
        let mut weight_locked = vec![false; n];
        let mut limit_locked = vec![false; n];
        for directive in &self.directives {
            let (name, gate) = match directive {
                Directive::Weight { name, gate, .. } => (name.as_str(), *gate),
                Directive::Limit { name, gate, .. } => (name.as_str(), *gate),
            };
            if !gate.opens_for(difficulty) {
                continue;
            }
            // An exact unit name hits that unit; a miss falls back to the units whose category
            // words list the name, which lock nothing.
            let exact = units.names.iter().position(|u| u.eq_ignore_ascii_case(name));
            let hits: Vec<usize> = match exact {
                Some(i) => vec![i],
                None => (0..n).filter(|&i| units.categories[i].split_whitespace().any(|w| w.eq_ignore_ascii_case(name))).collect(),
            };
            if hits.is_empty() {
                // An empty name (a bare `Weight`/`Limit` line) matches nothing and is not a
                // name worth reporting.
                if !name.is_empty() && !tables.unknown.iter().any(|u| u.eq_ignore_ascii_case(name)) {
                    tables.unknown.push(name.to_string());
                }
                continue;
            }
            let lock = exact.is_some();
            match directive {
                Directive::Weight { value, .. } => {
                    for &i in &hits {
                        if weight_locked[i] {
                            continue;
                        }
                        // Retail multiplies in 80-bit float, truncates toward zero (its FPU
                        // control word asks for it) and clamps to 0..100. The product of a u8
                        // and a float32 is exact in f64, so this is retail's result exactly.
                        let product = f64::from(tables.weights[i]) * f64::from(*value);
                        let truncated = product.trunc();
                        tables.weights[i] = if truncated <= 0.0 { 0 } else if truncated >= 100.0 { 100 } else { truncated as u8 };
                        weight_locked[i] |= lock;
                    }
                }
                Directive::Limit { value, .. } => {
                    for &i in &hits {
                        if limit_locked[i] {
                            continue;
                        }
                        tables.limits[i] = *value;
                        limit_locked[i] |= lock;
                    }
                }
            }
        }
        tables
    }
}

/// The words of a profile: whitespace-separated, with `//` running to the end of its line.
fn tokenize(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    for line in text.lines() {
        let code = match line.find("//") {
            Some(i) => &line[..i],
            None => line,
        };
        words.extend(code.split_whitespace());
    }
    words
}

/// Retail's `atof` on a token: the longest valid numeric prefix, stored as a float32 (retail
/// parses a double and keeps it in a float); nothing valid reads 0.
fn parse_atof(word: &str) -> f32 {
    let Some(prefix) = numeric_prefix(word) else {
        return 0.0;
    };
    // Rust's parsers take no trailing dot, the C runtime's do (`5.` is 5).
    let prefix = prefix.strip_suffix('.').filter(|p| !p.is_empty()).unwrap_or(prefix);
    prefix.parse().unwrap_or(0.0)
}

/// Retail's `atoi` on a token: an optional sign and digits, saturating; nothing valid reads 0
/// (which for a Limit bans the unit).
fn parse_atoi(word: &str) -> i32 {
    let bytes = word.as_bytes();
    let mut i = 0;
    let mut negative = false;
    if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i64 = 0;
    let mut digits = 0;
    while let Some(&c) = bytes.get(i) {
        if !c.is_ascii_digit() {
            break;
        }
        value = value.saturating_mul(10).saturating_add(i64::from(c - b'0'));
        i += 1;
        digits += 1;
    }
    if digits == 0 {
        return 0;
    }
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// The longest numeric prefix of a word (`[+-]?digits[.digits][eExponents]`, at least one
/// digit), as retail's CRT parsers take it.
fn numeric_prefix(word: &str) -> Option<&str> {
    let bytes = word.as_bytes();
    let mut i = 0;
    if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let mut digits = 0;
    while matches!(bytes.get(i), Some(&c) if c.is_ascii_digit()) {
        i += 1;
        digits += 1;
    }
    if matches!(bytes.get(i), Some(b'.')) {
        i += 1;
        while matches!(bytes.get(i), Some(&c) if c.is_ascii_digit()) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e') | Some(b'E')) {
        let mut j = i + 1;
        if matches!(bytes.get(j), Some(b'+') | Some(b'-')) {
            j += 1;
        }
        let mut exponent = 0;
        while matches!(bytes.get(j), Some(&c) if c.is_ascii_digit()) {
            j += 1;
            exponent += 1;
        }
        if exponent > 0 {
            i = j;
        }
    }
    Some(&word[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic units (no retail data): names and category words to resolve against.
    fn units() -> ProfileUnits<'static> {
        ProfileUnits {
            names: vec!["ALPHA", "BETA", "GAMMA", "DELTA"],
            categories: vec!["ARM TANK LEVEL1", "ARM TANK LEVEL2", "CORE TANK", "ARM PLANT"],
        }
    }

    fn weight_of(tables: &AiProfileTables, name: &str) -> u8 {
        tables.weights[units().names.iter().position(|n| *n == name).unwrap()]
    }

    fn limit_of(tables: &AiProfileTables, name: &str) -> i32 {
        tables.limits[units().names.iter().position(|n| *n == name).unwrap()]
    }

    #[test]
    fn tokenize_strips_comments_and_case() {
        let words = tokenize("Weight ARM 0.2 // halve the side\r\nLimit  ARM  3\r\nweight BETA 2");
        assert_eq!(words, ["Weight", "ARM", "0.2", "Limit", "ARM", "3", "weight", "BETA", "2"]);
    }

    #[test]
    fn plan_gate_any_opens_everywhere() {
        let profile = AiProfile::parse("plan any\nWeight ALPHA 2");
        for d in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
            let tables = profile.tables(d, &units());
            assert_eq!(weight_of(&tables, "ALPHA"), 100, "{d:?}"); // clamped: 100 x 2 = 200
        }
    }

    #[test]
    fn plan_gate_difficulty_only() {
        let profile = AiProfile::parse("plan easy\nWeight ALPHA 2\nplan hard\nWeight BETA 2");
        let easy = profile.tables(AiDifficulty::Easy, &units());
        let medium = profile.tables(AiDifficulty::Medium, &units());
        let hard = profile.tables(AiDifficulty::Hard, &units());
        assert_eq!(weight_of(&easy, "ALPHA"), 100); // 100 x 2 clamped
        assert_eq!(weight_of(&easy, "BETA"), 100); // the hard line does not apply
        assert_eq!(weight_of(&medium, "ALPHA"), 100);
        assert_eq!(weight_of(&medium, "BETA"), 100);
        assert_eq!(weight_of(&hard, "BETA"), 100); // 100 x 2 clamped
    }

    #[test]
    fn plan_gate_resets_and_closes() {
        // Every `plan` line resets the gate; no argument or an unknown one closes it; lines
        // before any `plan` line apply nowhere.
        let profile = AiProfile::parse("Weight ALPHA 2\nplan easy\nWeight BETA 2\nplan\nWeight GAMMA 2\nplan nonsense\nWeight DELTA 2\nplan easy\nWeight ALPHA 0");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // ALPHA: the first line is before any plan (inert); the last (`Weight ALPHA 0`) applies.
        assert_eq!(weight_of(&tables, "ALPHA"), 0);
        // BETA: under `plan easy`, applies.
        assert_eq!(weight_of(&tables, "BETA"), 100); // 100 x 2 clamped
        // GAMMA and DELTA: under closed gates, inert.
        assert_eq!(weight_of(&tables, "GAMMA"), 100);
        assert_eq!(weight_of(&tables, "DELTA"), 100);
    }

    #[test]
    fn plan_reads_only_first_argument() {
        // `plan any extra` opens (the first argument is `any`); the rest are skipped words.
        let profile = AiProfile::parse("plan any nonsense\nWeight ALPHA 2");
        let tables = profile.tables(AiDifficulty::Hard, &units());
        assert_eq!(weight_of(&tables, "ALPHA"), 100);
        // `plan easy hard` opens for easy only (`hard` is skipped, not matched).
        let profile = AiProfile::parse("plan easy hard\nWeight ALPHA 2");
        assert_eq!(weight_of(&profile.tables(AiDifficulty::Easy, &units()), "ALPHA"), 100);
        assert_eq!(weight_of(&profile.tables(AiDifficulty::Hard, &units()), "ALPHA"), 100);
    }

    #[test]
    fn weight_truncates_toward_zero_and_clamps() {
        let profile = AiProfile::parse("plan any\nWeight ALPHA 0.07\nWeight BETA 3\nWeight GAMMA -1\nWeight DELTA 0");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // 100 x 0.07 truncates to 7 (the float32 0.07 is a hair below, never above, 0.07).
        assert_eq!(weight_of(&tables, "ALPHA"), 7);
        // 100 x 3 clamps to 100.
        assert_eq!(weight_of(&tables, "BETA"), 100);
        // Negative and zero read 0: the unit is never built.
        assert_eq!(weight_of(&tables, "GAMMA"), 0);
        assert_eq!(weight_of(&tables, "DELTA"), 0);
    }

    #[test]
    fn weight_float32_rounding() {
        // 10 x the float32 0.7 (0.69999998...) truncates to 6, not 7: the retail result. The
        // 10 comes from 100 x 0.1 (the float32 0.1 is a hair above 0.1, truncating to 10);
        // category lines lock nothing, so both apply in order.
        let units = ProfileUnits { names: vec!["ALPHA"], categories: vec!["TANK"] };
        let profile = AiProfile::parse("plan any\nWeight TANK 0.1\nWeight TANK 0.7");
        let tables = profile.tables(AiDifficulty::Easy, &units);
        assert_eq!(tables.weights, [6u8]);
    }

    #[test]
    fn weight_order_is_not_commutative_under_clamping() {
        // `Weight TANK 3` then `Weight TANK 0.5`: 100 x 3 clamps to 100, x 0.5 gives 50. The
        // other order: 100 x 0.5 = 50, x 3 = 150 clamps to 100. (Category lines, which lock
        // nothing; exact lines would lock the unit after the first.)
        let one = AiProfile::parse("plan any\nWeight TANK 3\nWeight TANK 0.5");
        let other = AiProfile::parse("plan any\nWeight TANK 0.5\nWeight TANK 3");
        assert_eq!(weight_of(&one.tables(AiDifficulty::Easy, &units()), "ALPHA"), 50);
        assert_eq!(weight_of(&other.tables(AiDifficulty::Easy, &units()), "ALPHA"), 100);
    }

    #[test]
    fn exact_name_locks_against_later_lines_of_its_kind() {
        // The category line first, then the exact one: the exact one applies (nothing locks it
        // yet) and locks; a later category line cannot touch it, and a later exact line cannot.
        let profile = AiProfile::parse("plan any\nWeight TANK 2\nWeight ALPHA 0\nWeight TANK 3\nWeight ALPHA 5");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // ALPHA: 100 x 2 (TANK) = 100 (clamped), x 0 = 0, locked; the last two lines skip it.
        assert_eq!(weight_of(&tables, "ALPHA"), 0);
        // BETA and GAMMA: TANK hits them (100 x 2 clamped, x 3 clamped), never locked.
        assert_eq!(weight_of(&tables, "BETA"), 100);
        assert_eq!(weight_of(&tables, "GAMMA"), 100);
    }

    #[test]
    fn category_lines_lock_nothing() {
        // Category lines never lock: every one applies, in order.
        let profile = AiProfile::parse("plan any\nWeight TANK 0.5\nWeight TANK 0.5");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // 100 x 0.5 = 50, x 0.5 = 25.
        assert_eq!(weight_of(&tables, "ALPHA"), 25);
        assert_eq!(weight_of(&tables, "BETA"), 25);
        // DELTA (ARM PLANT, no TANK) keeps the default.
        assert_eq!(weight_of(&tables, "DELTA"), 100);
    }

    #[test]
    fn weight_and_limit_locks_are_separate() {
        // An exact Weight line locks the unit's weight, not its limit; the limit line still
        // applies and locks the limit.
        let profile = AiProfile::parse("plan any\nWeight ALPHA 0\nLimit ALPHA 3\nWeight ALPHA 5\nLimit ALPHA 9");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        assert_eq!(weight_of(&tables, "ALPHA"), 0);
        assert_eq!(limit_of(&tables, "ALPHA"), 3);
    }

    #[test]
    fn limit_overwrites_last_wins_and_bans() {
        let profile = AiProfile::parse("plan any\nLimit TANK 5\nLimit ALPHA 0\nLimit ALPHA 2\nLimit GAMMA -1\nLimit DELTA");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // TANK: 5, then ALPHA's lines do not touch it; last wins among the unlocked.
        assert_eq!(limit_of(&tables, "ALPHA"), 0); // locked by its first exact line
        assert_eq!(limit_of(&tables, "BETA"), 5);
        assert_eq!(limit_of(&tables, "GAMMA"), -1);
        // A valueless Limit reads 0: banned, as `ai/missions.txt`'s valueless line bans in
        // retail.
        assert_eq!(limit_of(&tables, "DELTA"), 0);
    }

    #[test]
    fn valueless_and_malformed_values_read_zero() {
        let profile = AiProfile::parse("plan any\nWeight ALPHA garbage\nLimit BETA nonsense\nLimit GAMMA -3\nLimit DELTA +7\nLimit ALPHA 2x");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        // atof("garbage") = 0: the weight is zeroed.
        assert_eq!(weight_of(&tables, "ALPHA"), 0);
        // atoi("nonsense") = 0: banned. atoi takes the numeric prefix ("2x" is 2).
        assert_eq!(limit_of(&tables, "BETA"), 0);
        assert_eq!(limit_of(&tables, "GAMMA"), -3);
        assert_eq!(limit_of(&tables, "DELTA"), 7);
    }

    #[test]
    fn names_and_keywords_are_case_insensitive() {
        let profile = AiProfile::parse("PLAN ANY\nweight alpha 2\nLIMIT beta 3");
        let tables = profile.tables(AiDifficulty::Hard, &units());
        assert_eq!(weight_of(&tables, "ALPHA"), 100); // 100 x 2 clamped
        assert_eq!(limit_of(&tables, "BETA"), 3);
    }

    #[test]
    fn unknown_names_are_reported_once() {
        let profile = AiProfile::parse("plan any\nWeight NOSUCH 2\nWeight nosuch 3\nLimit ALSO_MISSING 1\nWeight TANK 2");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        assert_eq!(tables.unknown, ["NOSUCH", "ALSO_MISSING"]);
        // The known line still applies.
        assert_eq!(weight_of(&tables, "ALPHA"), 100);
    }

    #[test]
    fn bare_directive_line_matches_nothing_and_reports_nothing() {
        // A `Weight`/`Limit` with nothing after it reads the empty name, which resolves to
        // nothing and is not a name worth reporting.
        let profile = AiProfile::parse("plan any\nWeight");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        assert!(tables.unknown.is_empty());
        assert_eq!(weight_of(&tables, "ALPHA"), 100);
    }

    #[test]
    fn a_valueless_directive_eats_the_next_word() {
        // As in retail's token fetchers, which take the next word whatever it is: `Weight` with
        // no value takes the following word as its name, and the line after it is eaten.
        let profile = AiProfile::parse("plan any\nWeight\nLimit ALPHA 3");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        assert_eq!(tables.unknown, ["Limit"]);
        assert_eq!(limit_of(&tables, "ALPHA"), -1);
    }

    #[test]
    fn category_words_match_exactly_not_substrings() {
        // TANK matches the TANK word, not a word merely containing it.
        let units = ProfileUnits { names: vec!["ALPHA", "BETA"], categories: vec!["TANKS", "MY TANK"] };
        let profile = AiProfile::parse("plan any\nWeight TANK 0");
        let tables = profile.tables(AiDifficulty::Easy, &units);
        assert_eq!(tables.weights, [100u8, 0]);
    }

    #[test]
    fn defaults_are_weight_100_and_limit_unlimited() {
        let profile = AiProfile::parse("");
        let tables = profile.tables(AiDifficulty::Easy, &units());
        assert_eq!(tables.weights, [100u8; 4]);
        assert_eq!(tables.limits, [-1; 4]);
    }
}
