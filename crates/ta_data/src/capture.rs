//! Weapons that take over what they would destroy (`captureonkill=1`): TA Reborn's own, for mods. A
//! parasite's bite, a hacker's beam, a boarding party: the blow that would have destroyed a unit
//! leaves it standing, worn down, on the side that struck it. What the weapon never takes is
//! destroyed as by any other.
//!
//! ```text
//! [MY_BITE]
//! {
//!     range=40;
//!     ...
//!     captureonkill=1;
//!     capturehealth=0.5;               (of its most health, what it has then: a half without)
//!     captureexempt=VTOL SHIP;         (`Category` tokens: what it destroys instead)
//!     capturecolors=1;                 (it keeps the colours it had)
//!     [CAPTURESPAWN]                   (what comes out of it, destroyed on its new side)
//!     {
//!         After=60;                    (from so many seconds after it was taken)
//!         Unit=MYCRAWLER;
//!         Count=5;
//!         Scatter=200;
//!     }
//! }
//! ```

use ta_formats::tdf::TdfSection;

use crate::SpawnDef;

/// How a weapon takes over what it would destroy.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureDef {
    /// The share of its most health a unit taken over has (`capturehealth`, 0.01 to 1; a half).
    pub health: f64,
    /// The categories of the units it destroys as any weapon does (`captureexempt`, `Category`
    /// tokens: any one of them; empty, none).
    pub exempt: String,
    /// What it takes keeps the colours it had (`capturecolors=1`): a look alone.
    pub colors: bool,
    /// What comes out of a unit it took once that is destroyed in its turn (`[CAPTURESPAWN]`, as a
    /// unit's `[DEATHSPAWN]`), each kind from its `After` on.
    pub spawns: Vec<SpawnDef>,
}

impl CaptureDef {
    /// The weapon section `s`'s, where it says `captureonkill`.
    pub fn of(s: &TdfSection) -> Option<CaptureDef> {
        s.get_bool_or("captureonkill", false).then(|| CaptureDef {
            health: s.get_f64("capturehealth").filter(|h| h.is_finite()).unwrap_or(0.5).clamp(0.01, 1.0),
            exempt: s.get("captureexempt").unwrap_or("").trim().to_ascii_uppercase(),
            colors: s.get_bool_or("capturecolors", false),
            spawns: SpawnDef::of(s, "CAPTURESPAWN"),
        })
    }

    /// Whether a weapon's section gives what goes with `captureonkill` (the mod check tells of one
    /// without it).
    pub fn parts(s: &TdfSection) -> bool {
        ["capturehealth", "captureexempt", "capturecolors"].iter().any(|k| s.get(k).is_some_and(|v| !v.trim().is_empty()))
            || s.sections.iter().any(|s| s.name.eq_ignore_ascii_case("CAPTURESPAWN"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::tdf;

    #[test]
    fn a_weapon_that_takes_over_is_read_with_all_that_goes_with_it() {
        let doc = tdf::parse(
            "[BITE]{captureonkill=1; capturehealth=0.25; captureexempt= vtol Ship ; capturecolors=1; [CAPTURESPAWN]{ After=60; [Brood]{ Unit=crawler; Count=5; Scatter=200; } [Late]{ Unit=KITE; After=90; } }}\n\
             [PLAIN]{captureonkill=1; capturehealth=7;}\n[GUN]{range=300;}\n[HALF]{capturehealth=0.5;}",
        );
        let of = |name: &str| CaptureDef::of(doc.section(name).unwrap());
        let bite = of("BITE").unwrap();
        assert_eq!((bite.health, bite.exempt.as_str(), bite.colors), (0.25, "VTOL SHIP", true));
        assert_eq!(bite.spawns.iter().map(|s| (s.unit.as_str(), s.count, s.after)).collect::<Vec<_>>(), [("CRAWLER", 5, 60.0), ("KITE", 1, 90.0)], "the section's time, or a kind's own");
        let plain = of("PLAIN").unwrap();
        assert_eq!((plain.health, plain.colors, plain.spawns.len()), (1.0, false, 0), "never more than whole");
        assert!(of("GUN").is_none() && of("HALF").is_none());
        assert!(CaptureDef::parts(doc.section("HALF").unwrap()) && !CaptureDef::parts(doc.section("GUN").unwrap()));
        assert_eq!(CaptureDef::of(tdf::parse("[W]{captureonkill=1;}").section("W").unwrap()).unwrap().health, 0.5);
    }
}
