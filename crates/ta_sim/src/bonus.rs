//! A computer player's bonus (Forged Alliance's AIx cheat level): its income and its build power
//! so much more than TA's, chosen for each computer player of a skirmish as it is set up
//! ([`Sim::set_ai_bonus`]) and kept to the battle's end. Its prices stay as they are, so it spends
//! faster too; its storage and its units' health, speed and weapons are untouched. Applied where
//! it changes the rules: the economy's tick (what its units make, `Sim::economy_end`, and the metal
//! and energy of the features it reclaims), build power ([`Sim::build_power`]: construction,
//! repair, factories, upgrades, enhancements, resurrection, air repair pads) and the figures the
//! interface shows (`flows.rs`). What it takes back from its own units (a unit reclaimed, an upgrade
//! called off) is what it paid, as it was: else building and taking apart would make something of
//! nothing.

use crate::sim::Sim;
use crate::{Fx, UnitId};

/// How much more a computer player makes and builds: off (as TA has it), or a quarter, a half or
/// all as much again. Written as its percent (0, 25, 50 or 100) wherever it is kept or sent:
/// saved games and replays, the lobby's messages, the skirmish kept for a rematch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum AiBonus {
    #[default]
    Off,
    Plus25,
    Plus50,
    Plus100,
}

impl AiBonus {
    /// Every bonus, from none to the most.
    pub const ALL: [AiBonus; 4] = [AiBonus::Off, AiBonus::Plus25, AiBonus::Plus50, AiBonus::Plus100];

    /// How much more, in percent (0: off).
    pub const fn percent(self) -> u8 {
        match self {
            AiBonus::Off => 0,
            AiBonus::Plus25 => 25,
            AiBonus::Plus50 => 50,
            AiBonus::Plus100 => 100,
        }
    }

    /// The bonus of `percent` more (0, 25, 50 or 100; none for another number).
    pub fn from_percent(percent: u8) -> Option<AiBonus> {
        AiBonus::ALL.into_iter().find(|b| b.percent() == percent)
    }

    /// Whether it gives anything (not off).
    pub fn any(self) -> bool {
        self != AiBonus::Off
    }

    /// Income `v` (a tick's, from one unit or one feature reclaimed) with the bonus: exact, rounded
    /// towards zero; `v` itself when off.
    pub fn income(self, v: Fx) -> Fx {
        match self {
            AiBonus::Off => v,
            b => v.share(100 + u64::from(b.percent()), 100),
        }
    }

    /// Build power `rate` (work a tick, raw 16.16) with the bonus; `rate` itself when off.
    pub fn work_rate(self, rate: u64) -> u64 {
        match self {
            AiBonus::Off => rate,
            b => (u128::from(rate) * (100 + u128::from(b.percent())) / 100).min(u128::from(u64::MAX)) as u64,
        }
    }
}

impl TryFrom<u8> for AiBonus {
    type Error = String;

    fn try_from(percent: u8) -> Result<AiBonus, String> {
        AiBonus::from_percent(percent).ok_or_else(|| format!("a computer player's bonus of {percent}% (0, 25, 50 or 100)"))
    }
}

impl From<AiBonus> for u8 {
    fn from(bonus: AiBonus) -> u8 {
        bonus.percent()
    }
}

impl Sim {
    /// Gives `player` a computer player's bonus (as a skirmish is made).
    pub fn set_ai_bonus(&mut self, player: u8, bonus: AiBonus) {
        if let Some(p) = self.players.get_mut(player as usize) {
            p.ai_bonus = bonus;
        }
    }

    /// `player`'s bonus (off for a player there is not).
    pub fn ai_bonus(&self, player: u8) -> AiBonus {
        self.players.get(player as usize).map_or(AiBonus::Off, |p| p.ai_bonus)
    }

    /// The build power `builder` puts in a tick at its own `rate` (its `WorkerTime`, with what its
    /// enhancements add): an engineer Commander's perk, the build speed mutator and its player's
    /// bonus.
    pub(crate) fn build_power(&self, builder: UnitId, rate: u64) -> u64 {
        let rate = self.mutator_work_rate(self.perk_work_rate(builder, rate));
        self.unit(builder).map_or(rate, |u| self.ai_bonus(u.owner).work_rate(rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off changes nothing; each level is so much more, exactly where it divides.
    #[test]
    fn each_level_is_so_much_more() {
        let v = Fx::from_int(40);
        assert_eq!(AiBonus::ALL.map(|b| b.income(v)), [v, Fx::from_int(50), Fx::from_int(60), Fx::from_int(80)]);
        assert_eq!(AiBonus::ALL.map(|b| b.work_rate(300 << 16)), [300 << 16, 375 << 16, 450 << 16, 600 << 16]);
        // (Off is the value itself, whatever it is.)
        assert_eq!(AiBonus::Off.income(Fx(-7)), Fx(-7));
        assert_eq!(AiBonus::Off.work_rate(u64::MAX), u64::MAX);
        assert_eq!(AiBonus::Plus100.work_rate(u64::MAX), u64::MAX, "held at the most there is");
        assert!(!AiBonus::Off.any() && AiBonus::ALL[1..].iter().all(|b| b.any()));
    }

    /// Kept and sent as its percent; any other number is no bonus at all, refused. (Records and
    /// the lobby's messages read it so: their tests, in `ta_game` and `ta_net`.)
    #[test]
    fn it_is_written_as_its_percent() {
        for b in AiBonus::ALL {
            assert_eq!(AiBonus::from_percent(b.percent()), Some(b));
            assert_eq!(AiBonus::try_from(u8::from(b)), Ok(b));
        }
        assert_eq!(AiBonus::from_percent(30), None);
        assert!(AiBonus::try_from(200).is_err());
    }
}
