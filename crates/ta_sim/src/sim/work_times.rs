//! How long reclaiming and capturing take: Total Annihilation's times, as the TA guide of Core Prime
//! (Open Annihilation's) gives them:
//!
//! * <https://guide.coreprime.net/en/ta/mechanics/reclaim/>
//! * <https://guide.coreprime.net/en/ta/mechanics/capture/>
//!
//! (Both read on 2026-12-22. The rules below are the guide's; its own tables of times are what the
//! tests check them against.) TA Reborn departs from it in three places, each on purpose: the
//! campaigns' Galactic Gate ([`UNBUILT_CAPTURE_TICKS`]); work left unfinished stays on a feature or
//! a unit, and builders share it, where in TA it is lost and each works alone; and a unit is worn down
//! every tick rather than every sixteenth, at the same pace.

use crate::cob::TICKS_PER_SECOND;
use crate::fixed::Fx;

/// The guide's ticks between two bites a reclaimer takes out of a unit.
pub(crate) const PULSE_TICKS: u64 = 16;
/// The least metal a unit counts as costing when it is reclaimed.
const LEAST_METAL: i64 = 10;
/// The most a capture takes, before the target's health and kills.
const CAPTURE_TICKS_MOST: i64 = 60 * TICKS_PER_SECOND;
/// The same for what costs more than [`UNBUILT_METAL`] and no player can field
/// (`UnitType::fieldable`): TA's Galactic Gate (197,485 metal), a campaign building never meant to be
/// built. TA Reborn's own: by the guide it takes the full minute, as the largest of the mods' units
/// do, which cost as much and are built.
const UNBUILT_CAPTURE_TICKS: i64 = 30 * TICKS_PER_SECOND;
const UNBUILT_METAL: i64 = 100_000;

/// The ticks a feature of `metal` and `energy` takes to reclaim: "half of its metal plus energy,
/// plus 15", whatever the builder's power; "construction aircraft take half a second longer".
pub(crate) fn feature_ticks(metal: Fx, energy: Fx, by_air: bool) -> u64 {
    let worth = (metal.max(Fx::ZERO) + energy.max(Fx::ZERO)).to_int() as u64;
    worth / 2 + 15 + if by_air { TICKS_PER_SECOND as u64 / 2 } else { 0 }
}

/// The health a builder of build power `power` (raw 16.16) with `kills` takes off a unit of
/// `max_health` and `metal` every [`PULSE_TICKS`]: "build power x the unit's maximum hit points / (20 x
/// the unit's metal cost)", rounded down, at least 1, a cost below 10 counting as 10; times "1 + its
/// kills / 5, rounded down".
pub(crate) fn reclaim_pulse(power: u64, max_health: Fx, metal: Fx, kills: u64) -> Fx {
    let metal = metal.max(Fx::from_int(LEAST_METAL));
    let one = Fx::ONE.0 as u128;
    let bite = (power as u128 * max_health.0.max(0) as u128 / (20 * metal.0 as u128) / one).max(1);
    let times = 1 + kills as u128 / 5;
    Fx(bite.saturating_mul(times).min(i32::MAX as u128) as i64 * Fx::ONE.0)
}

/// The ticks capturing a unit takes, whoever does it: its energy / 2000 + its metal / 140 + 5
/// seconds, a minute at the most ([`UNBUILT_CAPTURE_TICKS`] aside); times (its health + its most) /
/// (2 x its most), as it is when the capture starts; and a tenth more for every five kills it has.
pub(crate) fn capture_ticks(metal: Fx, energy: Fx, fieldable: bool, health: Fx, max_health: Fx, kills: u64) -> u64 {
    let unbuilt = !fieldable && metal > Fx::from_int(UNBUILT_METAL);
    let most = if unbuilt { UNBUILT_CAPTURE_TICKS } else { CAPTURE_TICKS_MOST };
    let seconds = energy.max(Fx::ZERO) / 2000 + metal.max(Fx::ZERO) / 140 + Fx::from_int(5);
    let ticks = (seconds * TICKS_PER_SECOND).min(Fx::from_int(most)).0 as u128;
    let full = max_health.max(Fx::ONE).0 as u128;
    let health = (health.max(Fx::ZERO).0 as u128).min(full);
    let tenths = 10 + kills.min(1_000_000) as u128 / 5;
    let (whole, parts) = (ticks * (health + full) * tenths, full * 2 * 10 * Fx::ONE.0 as u128);
    ((whole + parts / 2) / parts).max(1) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(ticks: u64) -> f64 { ticks as f64 / TICKS_PER_SECOND as f64 }

    /// The guide's table of features.
    #[test]
    fn features_take_the_guides_times() {
        for (name, metal, energy, expected) in [
            ("Peewee heap", 21, 0, 0.8), ("Peewee wreck", 42, 0, 1.2), ("rock", 100, 0, 2.2),
            ("tree", 0, 250, 4.7), ("Bulldog wreck", 374, 0, 6.7), ("Big Bertha wreck", 4147, 0, 69.6),
        ] {
            let time = seconds(feature_ticks(Fx::from_int(metal), Fx::from_int(energy), false));
            assert!((time - expected).abs() <= 0.06, "{name}: {time:.2} s, {expected} in the guide");
        }
        assert_eq!(feature_ticks(Fx::from_int(100), Fx::ZERO, true) - feature_ticks(Fx::from_int(100), Fx::ZERO, false), 15);
    }

    /// The guide's table of captures, whole and at half health, and what it says of kills.
    #[test]
    fn captures_take_the_guides_times() {
        for (name, energy, metal, whole, half) in [
            ("Peewee", 697, 53, 5.7, 4.3), ("Bulldog", 2994, 467, 9.8, 7.3), ("Fusion Reactor", 36_058, 5130, 59.7, 44.7),
            ("Big Bertha", 64_680, 4184, 60.0, 45.0), ("Krogoth", 116_664, 29_489, 60.0, 45.0),
        ] {
            let time = |health, kills| seconds(capture_ticks(Fx::from_int(metal), Fx::from_int(energy), true, Fx::from_int(health), Fx::from_int(100), kills));
            assert!((time(100, 0) - whole).abs() <= 0.07, "{name}: {:.2} s, {whole} in the guide", time(100, 0));
            assert!((time(50, 0) - half).abs() <= 0.07, "{name} at half health: {:.2} s, {half} in the guide", time(50, 0));
            assert!((time(100, 25) / time(100, 0) - 1.5).abs() < 0.01, "{name} with 25 kills: half as long again");
            assert_eq!(time(100, 4), time(100, 0));
        }
        // TA Reborn's own: the campaigns' Galactic Gate in half a minute. Not a unit of a mod's that
        // costs as much and is built, nor what else only a campaign has (an Implosion Device).
        let time = |metal, energy, fieldable| capture_ticks(Fx::from_int(metal), Fx::from_int(energy), fieldable, Fx::ONE, Fx::ONE, 0);
        assert_eq!(time(197_485, 1_982_431, false), 30 * 30);
        assert_eq!(time(197_485, 1_982_431, true), 60 * 30);
        assert_eq!(time(8545, 132_500, false), 60 * 30);
    }

    /// The guide's rule for units: "about 10.7 x its metal cost / build power seconds", twice as fast
    /// for a builder with five kills.
    #[test]
    fn units_are_worn_down_at_the_guides_pace() {
        let time = |power: u64, health: i64, metal: i64, kills| {
            let most = Fx::from_int(health);
            most.to_f32() as f64 / reclaim_pulse(power << 16, most, Fx::from_int(metal), kills).to_f32() as f64 * PULSE_TICKS as f64 / 30.0
        };
        assert!((time(300, 100_000, 467, 0) - 10.667 * 467.0 / 300.0).abs() < 0.05);
        assert!((time(80, 100_000, 53, 0) - 10.667 * 53.0 / 80.0).abs() < 0.05);
        assert!((time(300, 100_000, 467, 0) / time(300, 100_000, 467, 5) - 2.0).abs() < 0.01);
        assert_eq!(time(300, 1000, 0, 0), time(300, 1000, 10, 0), "one of no metal counts as ten");
        assert_eq!(reclaim_pulse(1 << 16, Fx::ONE, Fx::from_int(5000), 0), Fx::ONE, "at least 1");
    }
}
