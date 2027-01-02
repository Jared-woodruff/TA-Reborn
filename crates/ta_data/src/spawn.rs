//! Units that come out of another as it is destroyed (`[DEATHSPAWN]` within its `[UNITINFO]`): TA
//! Reborn's own. The crew of a carrier, the brood of a nest, the small ones a large one falls apart
//! into: units of their own, its side's, set down round where it fell once its blast is over. A
//! section a kind of unit (any name), or the keys straight in `[DEATHSPAWN]` for one kind. What a
//! weapon took over lets its own out the same way (`[CAPTURESPAWN]`: [`crate::CaptureDef`]).
//!
//! ```text
//! [UNITINFO]
//! {
//!     UnitName=MYNEST;
//!     ...
//!     [DEATHSPAWN]
//!     {
//!         [Brood]
//!         {
//!             Unit=MYCRAWLER;
//!             Count=5;
//!             Scatter=200;             (pixels they attack-move outwards; none: they stay there)
//!         }
//!     }
//! }
//! ```

use ta_formats::tdf::TdfSection;

/// The most kinds of units a section may give, and the most of a kind.
pub const MAX_SPAWN_KINDS: usize = 16;
pub const MAX_SPAWN: u32 = 64;

/// One kind of unit that comes out, as its section gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpawnDef {
    /// The unit (`Unit`, upper case).
    pub unit: String,
    /// How many (`Count`; 1 where none is given).
    pub count: u32,
    /// How far out they go, attack-moving, where the destroyed one was on no way of its own
    /// (`Scatter`, px; none: they stay where they came out).
    pub scatter: f64,
    /// Of a `[CAPTURESPAWN]`: from how many seconds after the unit was taken over on they come out
    /// of it (`After`, a kind's own or its section's for all; 0: at once).
    pub after: f64,
}

impl SpawnDef {
    fn from_tdf(s: &TdfSection) -> Option<SpawnDef> {
        let unit = s.get("Unit").map(|u| u.trim().to_ascii_uppercase()).filter(|u| !u.is_empty())?;
        Some(SpawnDef {
            unit,
            count: s.get_i64_or("Count", 1).clamp(0, MAX_SPAWN as i64) as u32,
            scatter: s.get_f64("Scatter").filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0),
            after: SpawnDef::after(s).unwrap_or(0.0),
        })
    }

    fn after(s: &TdfSection) -> Option<f64> {
        s.get_f64("After").filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// The units the section `name` of `info` (a unit's `[UNITINFO]`, a weapon's section) gives: its
    /// kinds, each a section of its own, or the keys straight in it for one; none without.
    pub fn of(info: &TdfSection, name: &str) -> Vec<SpawnDef> {
        let Some(list) = info.sections.iter().find(|s| s.name.eq_ignore_ascii_case(name)) else { return Vec::new() };
        let mut out: Vec<SpawnDef> = SpawnDef::from_tdf(list).into_iter().collect();
        let after = SpawnDef::after(list).unwrap_or(0.0);
        out.extend(list.sections.iter().filter_map(|s| SpawnDef::from_tdf(s).map(|d| SpawnDef { after: SpawnDef::after(s).unwrap_or(after), ..d })));
        out.retain(|d| d.count > 0);
        if out.len() > MAX_SPAWN_KINDS {
            log::warn!("{}: more than {MAX_SPAWN_KINDS} kinds of units in [{name}]; the rest are left out", info.get("UnitName").unwrap_or(&info.name));
            out.truncate(MAX_SPAWN_KINDS);
        }
        out
    }

    /// Whether `info` has a section `name` that gives no unit (the mod check tells it).
    pub fn empty(info: &TdfSection, name: &str) -> bool {
        info.sections.iter().any(|s| s.name.eq_ignore_ascii_case(name)) && SpawnDef::of(info, name).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::tdf;

    #[test]
    fn what_comes_out_is_read_kind_by_kind() {
        let doc = tdf::parse("[UNITINFO]{UnitName=NEST; [DEATHSPAWN]{ [Brood]{ Unit= crawler ; Count=5; Scatter=200; } [Bad]{ Count=3; } [None]{ Unit=X; Count=0; } } }");
        let info = doc.section("UNITINFO").unwrap();
        assert_eq!(SpawnDef::of(info, "DEATHSPAWN"), [SpawnDef { unit: "CRAWLER".into(), count: 5, scatter: 200.0, after: 0.0 }], "a kind with no unit, or none of it, left out");
        let flat = tdf::parse("[UNITINFO]{UnitName=APC; [DeathSpawn]{ Unit=TROOPER; } }");
        assert_eq!(SpawnDef::of(flat.section("UNITINFO").unwrap(), "DEATHSPAWN"), [SpawnDef { unit: "TROOPER".into(), count: 1, scatter: 0.0, after: 0.0 }]);
        assert!(SpawnDef::of(tdf::parse("[UNITINFO]{UnitName=ARMCOM;}").section("UNITINFO").unwrap(), "DEATHSPAWN").is_empty());
        let none = tdf::parse("[UNITINFO]{UnitName=E; [DEATHSPAWN]{ Count=2; } }");
        assert!(!SpawnDef::empty(info, "DEATHSPAWN") && SpawnDef::empty(none.section("UNITINFO").unwrap(), "DEATHSPAWN"));
    }
}
