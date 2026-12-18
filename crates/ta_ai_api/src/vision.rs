//! What a player sees: the flags of its coverage at a place (`Vision::flags_at`) and how a unit
//! appears to it. The simulation's own (`ta_sim::vision` re-exports them).

pub const LOS: u8 = 1;
pub const RADAR: u8 = 2;
pub const SONAR: u8 = 4;
pub const RADAR_JAM: u8 = 8;
pub const SONAR_JAM: u8 = 16;
/// Ever been in line of sight (sticky).
pub const EXPLORED: u8 = 32;
/// TA Reborn's stealth fields (`RadarStealthField`, `SonarStealthField`), stamped for their
/// owner's side as jamming is: its units under them are hidden from enemy radar (sonar) as
/// `Stealth=1` hides one (`Sim::seen_by`). Missiles are not.
pub const RADAR_STEALTH: u8 = 64;
pub const SONAR_STEALTH: u8 = 128;

/// How a unit appears to a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Hidden,
    /// A radar/sonar contact: position known, identity not.
    Radar,
    Visible,
}

/// Every player's coverage (the simulation's `Vision`, under its names).
#[derive(Clone, Copy)]
pub struct Vision<'a> {
    queries: &'a dyn crate::Queries,
}

impl<'a> Vision<'a> {
    pub fn new(queries: &'a dyn crate::Queries) -> Vision<'a> {
        Vision { queries }
    }

    /// Flag bits for a vision slot (`Battle::vision_slot`) at a world position.
    pub fn flags_at(&self, slot: u8, pos: ta_fixed::FxVec3) -> u8 {
        self.queries.flags_at(slot, pos)
    }
}
