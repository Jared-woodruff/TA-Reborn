//! Who made TA Reborn, for its credits: the game's roll (`apps/ta_game/src/credits.rs`) and
//! the launcher's About page.

use crate::i18n::{n, tf};

/// The project lead.
pub const PROJECT_LEAD: &str = "Jared Woodruff";
/// The project lead's page.
pub const PROJECT_LEAD_URL: &str = "https://github.com/Jared-woodruff";
/// TA Reborn's website as the game's credits give it, under the team: an address that stays
/// (a repository's may move).
pub const WEBSITE: &str = "ta-reborn.com";

/// The band whose song the credits play, and the song (the game's credits film plays it):
/// names, never translated.
pub const BAND: &str = "Hadal Static";
pub const SONG: &str = "The War Reborn";

/// A credit of TA Reborn's team: its role and who has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Credit {
    /// The role alone, as a caption over the name (the About page's plaques; translated where
    /// it is shown). Credits of one role follow one another.
    pub role: &'static str,
    /// The credit as a line, `{name}` where the name goes (translated where it is shown: its
    /// role is).
    pub line: &'static str,
    /// Who: names and model designations stay exactly as credited, in any language.
    pub name: &'static str,
}

impl Credit {
    /// The credit in the interface's language: "Project Lead: Jared Woodruff".
    pub fn text(&self) -> String {
        tf(self.line, &[("name", &self.name)])
    }
}

/// TA Reborn's team, in the order the credits name them (both credits screens), each role written
/// out.
pub const TEAM: [Credit; 5] = [
    Credit { role: n("PROJECT LEAD"), line: n("Project Lead: {name}"), name: PROJECT_LEAD },
    Credit { role: n("DEVELOPMENT"), line: n("Development: {name}"), name: "Claude Opus 5.6 by Anthropic" },
    Credit { role: n("QUALITY ASSURANCE"), line: n("Quality Assurance: {name}"), name: "GPT-6.3 Astra by OpenAI" },
    Credit { role: n("VOICE"), line: n("Voice: {name}"), name: "Kokoro-82M by Hexgrad" },
    Credit { role: n("VOICE"), line: n("Voice: {name}"), name: "Chatterbox by Resemble AI" },
];

/// Who else wrote code for TA Reborn, in the order their first changes went in: as they are called on
/// GitHub, never translated.
pub const CONTRIBUTORS: [&str; 4] = ["Hendar23", "nl-saw", "RosTeHeA", "theykeeponrising"];

/// A model's time at work on TA Reborn (the About page tells of them behind the plaques of their roles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    /// Its role, as [`TEAM`] has it.
    pub role: &'static str,
    /// The model and who makes it: names, never translated.
    pub name: &'static str,
    pub maker: &'static str,
    /// The days it came and went ([`day`]); none: from before that was written down, and still at work.
    pub from: Option<i32>,
    pub until: Option<i32>,
    /// When that was, and what came of it (translated where they are shown).
    pub when: &'static str,
    pub did: &'static str,
}

/// The models that have written TA Reborn's code and checked it, a role's the newest first: the first of them is the one
/// [`TEAM`] credits. (The days as the repository's history has them, and as the models came out.)
pub const SHIFTS: [Shift; 5] = [
    Shift {
        role: "DEVELOPMENT", name: "Claude Opus 5.6", maker: "Anthropic", from: Some(day(2026, 12, 22)), until: None,
        when: n("Since December 2026"),
        did: n("Release 1.1.6 and since: maps on a sand table, the loading screens, and the new look of the launcher and the game."),
    },
    Shift {
        role: "DEVELOPMENT", name: "Claude Opus 5.5", maker: "Anthropic", from: Some(0), until: Some(day(2026, 12, 22)),
        when: n("September to December 2026"),
        did: n("From the first line of code to release 1.1.5: the engine, the campaigns, multiplayer, Conquest and this launcher."),
    },
    Shift {
        role: "DEVELOPMENT", name: "Claude Fable 5.2", maker: "Anthropic", from: Some(day(2026, 11, 10)), until: Some(day(2026, 11, 10)),
        when: n("10 November 2026"),
        did: n("A day's work: the project's page on GitHub, and the first frame of a battle."),
    },
    Shift {
        role: "QUALITY ASSURANCE", name: "GPT-6.3 Astra", maker: "OpenAI", from: Some(day(2026, 12, 11)), until: None,
        when: n("Since December 2026"),
        did: n("Reviews the changes before they go in, from release 1.1.4 on."),
    },
    Shift {
        role: "QUALITY ASSURANCE", name: "GPT-6 Astra", maker: "OpenAI", from: None, until: Some(day(2026, 12, 11)),
        when: n("Until December 2026"),
        did: n("Reviewed the changes, up to release 1.1.3."),
    },
];

/// How many days after TA Reborn's first line of code a date is: that was written on 28 September 2026.
pub const fn day(year: i32, month: i32, day: i32) -> i32 {
    // (Counted from the first of March, so that a leap day is a year's last.)
    const fn since_year_0(year: i32, month: i32, day: i32) -> i32 {
        let year = if month <= 2 { year - 1 } else { year };
        year * 365 + year / 4 - year / 100 + year / 400 + (153 * ((month + 9) % 12) + 2) / 5 + day
    }
    since_year_0(year, month, day) - since_year_0(2026, 9, 28)
}

/// [`day`] of a date as the changelog writes it, "2026-12-23".
pub fn day_of(date: &str) -> Option<i32> {
    let mut parts = date.split('-').map(|part| part.parse::<i32>().ok());
    let (Some(Some(year)), Some(Some(month @ 1..=12)), Some(Some(of_it @ 1..=31)), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return None };
    (1997..=9999).contains(&year).then(|| day(year, month, of_it))
}

/// The team as the credits list it, a line each.
pub fn contributors() -> Vec<String> {
    TEAM.iter().map(Credit::text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_team_reads_as_credited() {
        assert_eq!(
            contributors(),
            [
                "Project Lead: Jared Woodruff",
                "Development: Claude Opus 5.6 by Anthropic",
                "Quality Assurance: GPT-6.3 Astra by OpenAI",
                "Voice: Kokoro-82M by Hexgrad",
                "Voice: Chatterbox by Resemble AI",
            ]
        );
        // (Every role written out, never an abbreviation beside PROJECT LEAD.)
        assert!(TEAM.iter().all(|credit| credit.role.split(' ').all(|word| word.len() > 3)), "{:?}", TEAM.map(|c| c.role));
        assert_eq!(TEAM[0].name, PROJECT_LEAD);
        // (A role's credits together: the About page gives each role one plaque.)
        let mut roles: Vec<&str> = TEAM.iter().map(|c| c.role).collect();
        roles.dedup();
        let mut each = roles.clone();
        each.sort();
        each.dedup();
        assert_eq!(roles.len(), each.len(), "a role's credits follow one another: {roles:?}");
    }

    /// Whoever the credits name for a role is the model at work in it now; the others of it went before, one after another.
    #[test]
    fn the_models_have_their_days() {
        assert_eq!([(2026, 9, 28), (2026, 10, 1), (2026, 12, 23), (2027, 1, 1), (2028, 2, 29), (2028, 3, 1)].map(|(y, m, d)| day(y, m, d)), [0, 3, 86, 95, 519, 520]);
        assert_eq!((day_of("2026-11-09"), day_of("2026-12-01")), (Some(42), Some(64)));
        assert!(["", "2026-11", "2026-13-01", "2026-11-09-1", "soon", "2026-00-10", "2026-11-00"].iter().all(|date| day_of(date).is_none()));
        for role in ["DEVELOPMENT", "QUALITY ASSURANCE"] {
            let shifts: Vec<&Shift> = SHIFTS.iter().filter(|shift| shift.role == role).collect();
            let credited: Vec<&str> = TEAM.iter().filter(|credit| credit.role == role).map(|credit| credit.name).collect();
            assert_eq!(credited, [format!("{} by {}", shifts[0].name, shifts[0].maker)], "{role}");
            assert!(shifts[0].until.is_none() && shifts[1..].iter().all(|shift| shift.until.is_some()), "{role}: one at work now");
            assert!(shifts.windows(2).all(|pair| pair[0].from > pair[1].from || pair[0].until.is_some_and(|until| Some(until) > pair[1].until)), "{role}: the newest first");
            assert!(shifts.iter().all(|shift| shift.until.is_none_or(|until| shift.from.is_none_or(|from| (0..=until).contains(&from)))), "{role}");
        }
        assert_eq!(SHIFTS.iter().filter(|shift| shift.from == Some(0)).count(), 1, "one wrote the first line");
    }
}
