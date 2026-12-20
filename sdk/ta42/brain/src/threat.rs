//! TA42AI unit threat valuations.
//!
//! TA42AI rates a unit by its cost and role, then discounts it for partial health and build
//! progress and raises it for veterancy. Its ratings are split by what the unit threatens
//! (direct fire, indirect fire, aircraft, anti-aircraft, ships). The values are derived from
//! TA Reborn's property-based [`TypeInfo`] and simulation state, never from unit names.

use super::*;

/// A kind of threat used to decompose an enemy force by how it can be answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// Ground direct fire (tanks, kbots, direct-fire towers).
    Direct,
    /// Ground indirect/artillery fire.
    Indirect,
    /// Weapons against aircraft.
    AntiAir,
    /// Aircraft that attack ground targets.
    Air,
    /// Surface ships that attack ground/surface targets.
    Naval,
}

pub(crate) const CLASSES: usize = 5;

impl Class {
    pub(crate) fn index(self) -> usize {
        match self {
            Class::Direct => 0,
            Class::Indirect => 1,
            Class::AntiAir => 2,
            Class::Air => 3,
            Class::Naval => 4,
        }
    }
}

/// The static threat a unit type carries before health/veterancy/build factors.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Profile {
    pub values: [i64; CLASSES],
    /// Longest ground reach and aircraft reach (for range-aware decisions).
    pub range: i64,
    pub air_range: i64,
}

/// Cost multiplier by role (percent). Commanders and experimentals are worth more than their
/// price, builders less; unarmed support types carry no combat threat in this model.
fn role_multiplier(info: &TypeInfo) -> i64 {
    if info.commander {
        180
    } else if info.experimental {
        150
    } else if matches!(info.role, Role::Defense | Role::AntiAir | Role::AntiNuke) {
        120
    } else if matches!(info.role, Role::Combat | Role::AntiAirUnit) {
        100
    } else if info.role == Role::Builder {
        90
    } else {
        50
    }
}

/// Build the static threat table once per game. A unit can threaten more than one class (an
/// anti-aircraft tank threatens Direct and AntiAir; a fighter threatens Air and AntiAir).
pub(crate) fn profiles(_sim: &Battle, info: &[TypeInfo]) -> Vec<Profile> {
    info.iter()
        .map(|i| {
            let mut profile = Profile {
                range: i.range.max(0),
                air_range: i.air_range.max(0),
                ..Profile::default()
            };
            let ground = i.ground_dps > 0;
            let air = i.air_dps > 0;
            if !ground && !air {
                return profile;
            }
            let base = (i.cost.max(1) as i128 * role_multiplier(i) as i128 / 100)
                .max(1)
                .min(i64::MAX as i128) as i64;
            match i.kind {
                Locomotion::Air => {
                    if ground {
                        profile.values[Class::Air.index()] =
                            profile.values[Class::Air.index()].saturating_add(base);
                    }
                    if air {
                        profile.values[Class::AntiAir.index()] =
                            profile.values[Class::AntiAir.index()].saturating_add(base);
                    }
                }
                Locomotion::Naval => {
                    if ground {
                        profile.values[Class::Naval.index()] =
                            profile.values[Class::Naval.index()].saturating_add(base);
                    }
                    if air {
                        profile.values[Class::AntiAir.index()] =
                            profile.values[Class::AntiAir.index()].saturating_add(base);
                    }
                }
                Locomotion::Ground | Locomotion::Hover | Locomotion::Static => {
                    if ground {
                        let class = if i.artillery {
                            Class::Indirect
                        } else {
                            Class::Direct
                        };
                        profile.values[class.index()] =
                            profile.values[class.index()].saturating_add(base);
                    }
                    if air {
                        profile.values[Class::AntiAir.index()] =
                            profile.values[Class::AntiAir.index()].saturating_add(base);
                    }
                }
            }
            profile
        })
        .collect()
}

/// TA42AI-style factors: health keeps 80% + 20% of the remaining hit points, a unit under 75%
/// built counts at 10%, and veterancy adds 10% per rank.
pub(crate) fn scaled(
    values: [i64; CLASSES],
    health_pct: i64,
    build_pct: i64,
    rank: u8,
) -> [i64; CLASSES] {
    let health_pct = health_pct.clamp(0, 100);
    let build_pct = build_pct.clamp(0, 100);
    let health_factor = 80 + health_pct * 20 / 100;
    let build_factor = if build_pct < 75 { 10 } else { 100 };
    let veteran_factor = 100 + 10 * rank.min(3) as i64;
    let factor = (health_factor as i128) * (build_factor as i128) * (veteran_factor as i128);
    values.map(|v| ((v as i128 * factor) / 1_000_000).min(i64::MAX as i128) as i64)
}

/// The threat of a live unit, with its health, build progress and veterancy applied.
pub(crate) fn unit_threat(sim: &Battle, unit: &Unit, profiles: &[Profile]) -> [i64; CLASSES] {
    let Some(profile) = profiles.get(unit.type_id) else {
        return [0; CLASSES];
    };
    let max = unit.max_health(sim.unit_type(unit));
    let health_pct = if max > Fx::ZERO {
        (unit.health.clamp(Fx::ZERO, max) * 100i64 / max)
            .to_int()
            .clamp(0, 100)
    } else {
        100
    };
    let build_pct = (unit.build_progress * 100i64).to_int().clamp(0, 100);
    scaled(profile.values, health_pct, build_pct, unit.rank())
}
