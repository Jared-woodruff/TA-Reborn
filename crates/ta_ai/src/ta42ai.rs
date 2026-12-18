//! TA42AI personality profile.
//!
//! TA42AI expresses its personalities as a handful of boolean priorities over one shared
//! decision code (air, land, low tech, high tech, defence and navy). TA Reborn already has
//! those personas in [`Persona`], plus the selectable TA42AI variants appended after them; this
//! profile makes the same idea explicit for the decision code that needs a unit-category
//! preference, while [`Params`] keeps the difficulty tuning.

use super::*;

/// The TA42AI-style priorities of one persona, derived once when the brain is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Profile {
    /// Prefer air units and air production.
    pub air: bool,
    /// Prefer land/hover units and land production.
    pub land: bool,
    /// The dedicated Land persona: give land units the full domain preference rather than the
    /// general persona's land lean.
    pub land_strong: bool,
    /// Prefer cheaper units and earlier production.
    pub low_tech: bool,
    /// Prefer advanced units and the higher tiers.
    pub high_tech: bool,
    /// Prefer defences and anti-aircraft.
    pub defence: bool,
    /// Prefer naval units and shipyards.
    pub navy: bool,
    /// This resolved persona is one of the selectable TA42AI variants: use the TA42AI action board
    /// and zone-aware unit management on top of the shared decisions.
    pub ta42ai: bool,
}

impl Profile {
    /// The profile of a resolved persona. `Persona::Random` is resolved by
    /// [`Persona::resolve`] before a brain is created; treating it as Balanced here keeps the
    /// function total for tests and callers that build one directly.
    pub(crate) fn from_persona(persona: Persona) -> Profile {
        match persona {
            Persona::Balanced | Persona::Random => Profile {
                land: true,
                ..Profile::default()
            },
            Persona::Rush => Profile {
                low_tech: true,
                land: true,
                ..Profile::default()
            },
            Persona::Turtle => Profile {
                high_tech: true,
                defence: true,
                ..Profile::default()
            },
            Persona::Tech => Profile {
                high_tech: true,
                ..Profile::default()
            },
            Persona::Air => Profile {
                air: true,
                ..Profile::default()
            },
            Persona::Naval => Profile {
                navy: true,
                ..Profile::default()
            },
            Persona::Ta42Ai | Persona::Ta42AiRandom => Profile {
                land: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiRush => Profile {
                low_tech: true,
                land: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiTurtle => Profile {
                high_tech: true,
                defence: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiTech => Profile {
                high_tech: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiAir => Profile {
                air: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiLand => Profile {
                land: true,
                land_strong: true,
                ta42ai: true,
                ..Profile::default()
            },
            Persona::Ta42AiNaval => Profile {
                navy: true,
                ta42ai: true,
                ..Profile::default()
            },
        }
    }

    /// Priority in percentage points for a unit type as a production choice. Positive values
    /// make the type more attractive; zero leaves the base score unchanged. Uses only
    /// property-derived [`TypeInfo`] fields, so mod units work the same way as TA's.
    pub(crate) fn role_priority(&self, info: &TypeInfo) -> i32 {
        let mut priority = 0i32;
        // Domain: TA42AI's air/land/navy flags lean production toward their own movement class.
        match info.kind {
            Locomotion::Air => priority += if self.air { 25 } else { 0 },
            Locomotion::Naval => priority += if self.navy { 25 } else { 0 },
            Locomotion::Ground | Locomotion::Hover => priority += if self.land_strong { 25 } else if self.land { 10 } else { 0 },
            Locomotion::Static => {}
        }
        // Tech: a rushing/low-tech persona takes the cheaper tiers first; a high-tech one
        // leans toward the top of what its factory offers.
        let tech = info.tech.clamp(1, 3) as i32;
        if self.low_tech {
            priority += match tech {
                1 => 20,
                2 => 10,
                _ => 0,
            };
        }
        if self.high_tech {
            priority += match tech {
                1 => -10,
                2 => 10,
                _ => 25,
            };
        }
        // Defence: towers, anti-aircraft and mobile anti-aircraft are the persona's concern.
        if self.defence && matches!(info.role, Role::Defense | Role::AntiAir | Role::AntiAirUnit) {
            priority += 25;
        }
        priority
    }

    /// Apply the profile's priority to a base score. The base is always kept positive and is
    /// scaled by at most 150% / 60%; integer and saturating so a mod's large values cannot
    /// overflow.
    pub(crate) fn unit_score(&self, base: i64, info: &TypeInfo) -> i64 {
        let base = base.max(1);
        let pct = 100i64
            .saturating_add(self.role_priority(info) as i64)
            .clamp(60, 150);
        base.saturating_mul(pct)
            .checked_div(100)
            .unwrap_or(base)
            .max(1)
    }
}
