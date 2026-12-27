//! What a battle did for the career, as its result's page tells it.

use ta_config::profiles::XpBreakdown;

use crate::i18n::n;

/// A battle's part in the career: the game keeps it up to date at each checkpoint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BattleRecord {
    /// The career's XP of every kind when the battle began, and now.
    pub xp_before: u64,
    pub xp_now: u64,
    /// The battle's own XP, by source when it was followed from its beginning.
    pub battle_xp: u64,
    pub breakdown: Option<XpBreakdown>,
    /// The achievements earned in it, and their XP.
    pub achievements: Vec<String>,
    pub achievement_xp: u64,
    /// Cheats were used in it: it earned nothing, and what it had was taken back.
    pub voided: bool,
}

impl BattleRecord {
    /// Its XP by source, those that earned any: (label, XP).
    pub fn sources(&self) -> Vec<(&'static str, u64)> {
        let mut out = Vec::new();
        if let Some(b) = &self.breakdown {
            out.extend([(n("Kills"), b.combat), (n("Construction"), b.construction), (n("Captures"), b.captures),
                (n("Economy"), b.economy), (n("Time played"), b.time), (n("Result"), b.completion + b.victory)]);
        } else if self.battle_xp > 0 {
            out.push((n("Battle"), self.battle_xp));
        }
        out.push((n("Achievements"), self.achievement_xp));
        out.retain(|(_, xp)| *xp > 0);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_list_what_earned_xp() {
        let record = BattleRecord { battle_xp: 575, achievement_xp: 250, breakdown: Some(XpBreakdown { combat: 400, time: 75, completion: 100, ..Default::default() }), ..Default::default() };
        assert_eq!(record.sources(), [("Kills", 400), ("Time played", 75), ("Result", 100), ("Achievements", 250)]);
        let resumed = BattleRecord { battle_xp: 120, ..Default::default() };
        assert_eq!(resumed.sources(), [("Battle", 120)]);
    }
}
