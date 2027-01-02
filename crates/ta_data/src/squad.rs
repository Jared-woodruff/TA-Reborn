//! Units that come by the squad: TA Reborn's own keys, for mods' small ones in numbers. None of TA's
//! units gives any.
//!
//! ```text
//! [UNITINFO]
//! {
//!     UnitName=MYCRAWLER;
//!     ...
//!     SquadSize=10;                    (a factory's order makes ten, which count as one)
//!     LooseOrder=1;                    (its side's like it pass through each other)
//!     Weave=20;                        (degrees its course swings to either side)
//!     RaisesWrecks=1;                  (it goes into a wreck and brings that back, used up by it)
//!     RaiseHealth=0.5;                 (the share of its most health the unit brought back has)
//!     RaiseRange=160;                  (pixels from which it goes for a wreck by itself)
//!     RaiseColors=1;                   (the unit keeps the colours it fell in)
//! }
//! ```

use ta_formats::tdf::TdfSection;

/// The most units of a squad, and the widest a course swings (degrees to either side).
pub const MAX_SQUAD: u32 = 32;
pub const MAX_WEAVE: f64 = 45.0;
/// The farthest a unit looks for a wreck to bring back by itself (px).
pub const MAX_RAISE_RANGE: f64 = 1024.0;

/// How a unit keeps with others of its kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadDef {
    /// How many a factory's order for it makes, one after another: they count as one under the
    /// unit limit, and are selected together (`SquadSize`, 1 to 32; 1, none given: one by one).
    pub size: u32,
    /// The units of its side that say so too pass through each other, where either moves
    /// (`LooseOrder=1`).
    pub loose: bool,
    /// How far its course swings to either side of its way as it goes (`Weave`, degrees, up to 45;
    /// none: it goes straight).
    pub weave: f64,
}

impl Default for SquadDef {
    fn default() -> SquadDef {
        SquadDef { size: 1, loose: false, weave: 0.0 }
    }
}

impl SquadDef {
    /// The unit's (`s`: its `[UNITINFO]`).
    pub fn of(s: &TdfSection) -> SquadDef {
        SquadDef {
            size: s.get_i64_or("SquadSize", 1).clamp(1, MAX_SQUAD as i64) as u32,
            loose: s.get_bool_or("LooseOrder", false),
            weave: s.get_f64("Weave").filter(|w| w.is_finite()).unwrap_or(0.0).clamp(0.0, MAX_WEAVE),
        }
    }
}

/// How a unit brings wrecks back by going into them (`RaisesWrecks=1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaiseDef {
    /// The share of its most health the unit brought back has (`RaiseHealth`, 0.01 to 1; a half
    /// where none is given).
    pub health: f64,
    /// How near a wreck it goes for by itself, with nothing else to do, on an attack-move or on
    /// patrol (`RaiseRange`, px; none: only when told).
    pub range: f64,
    /// The unit brought back keeps the colours it fell in (`RaiseColors=1`): a look alone.
    pub colors: bool,
}

impl RaiseDef {
    /// The unit's (`s`: its `[UNITINFO]`), where it says `RaisesWrecks`.
    pub fn of(s: &TdfSection) -> Option<RaiseDef> {
        s.get_bool_or("RaisesWrecks", false).then(|| RaiseDef {
            health: s.get_f64("RaiseHealth").filter(|h| h.is_finite()).unwrap_or(0.5).clamp(0.01, 1.0),
            range: s.get_f64("RaiseRange").filter(|r| r.is_finite()).unwrap_or(0.0).clamp(0.0, MAX_RAISE_RANGE),
            colors: s.get_bool_or("RaiseColors", false),
        })
    }

    /// Whether the unit's file gives what goes with `RaisesWrecks` (the mod check tells of one
    /// without it).
    pub fn parts(s: &TdfSection) -> bool {
        ["RaiseHealth", "RaiseRange", "RaiseColors"].iter().any(|k| s.get(k).is_some_and(|v| !v.trim().is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::tdf;

    #[test]
    fn how_a_unit_keeps_with_its_like_is_read() {
        let doc = tdf::parse("[A]{SquadSize=10; LooseOrder=1; Weave=20;}\n[B]{SquadSize=900; Weave=170;}\n[C]{SquadSize=-4; Weave=-3;}\n[ARMPW]{MaxVelocity=2;}");
        let of = |name: &str| SquadDef::of(doc.section(name).unwrap());
        assert_eq!(of("A"), SquadDef { size: 10, loose: true, weave: 20.0 });
        assert_eq!(of("B"), SquadDef { size: MAX_SQUAD, loose: false, weave: MAX_WEAVE });
        assert_eq!((of("C"), of("ARMPW")), (SquadDef::default(), SquadDef::default()));
    }

    #[test]
    fn one_that_raises_wrecks_is_read_with_all_that_goes_with_it() {
        let doc = tdf::parse("[A]{RaisesWrecks=1; RaiseHealth=0.25; RaiseRange=160; RaiseColors=1;}\n[B]{RaisesWrecks=1; RaiseHealth=9; RaiseRange=99999;}\n[C]{RaiseRange=100;}\n[ARMPW]{MaxVelocity=2;}");
        let of = |name: &str| RaiseDef::of(doc.section(name).unwrap());
        assert_eq!(of("A"), Some(RaiseDef { health: 0.25, range: 160.0, colors: true }));
        assert_eq!(of("B"), Some(RaiseDef { health: 1.0, range: MAX_RAISE_RANGE, colors: false }));
        assert_eq!(RaiseDef::of(tdf::parse("[D]{RaisesWrecks=1;}").section("D").unwrap()), Some(RaiseDef { health: 0.5, range: 0.0, colors: false }), "only when told");
        assert!(of("C").is_none() && RaiseDef::parts(doc.section("C").unwrap()) && !RaiseDef::parts(doc.section("ARMPW").unwrap()));
    }
}
