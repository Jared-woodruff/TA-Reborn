//! The way shots leave the pieces they are fired from (`[LAUNCHDIRECTIONS]` in a unit's
//! `[UNITINFO]`): TA Reborn's own. TA sends every shot off at its target, whatever the piece it
//! leaves from points at (a missile launched upright, `vlaunch`, straight up). A unit that names
//! a piece here sends the shots that leave that piece along the way it gives instead, turned as
//! its script turns the piece and every piece it hangs from, and as the unit leans: a missile
//! off a rail tilted towards the front, a torpedo out of a tube in the side. A shot that steers
//! (`tracks`, `guidance`) comes round onto its target from there at its own turn rate, and a
//! missile launched upright (`vlaunch`) climbs out along it, as far as its `weapontimer`, before
//! it turns; one that does not steer flies on along it.
//!
//! A way is three numbers, x, y and z, in the unit's own frame as it stands facing south (its
//! heading 0, as a factory's ways out count them: x east, which is its left, y up, z south, its
//! front), as the piece points with its script's turns none (before any unpacking turns it). Its
//! length does not matter.
//!
//! ```text
//! [UNITINFO]
//! {
//!     UnitName=MYTRUCK;
//!     ...
//!     [LAUNCHDIRECTIONS]
//!     {
//!         RailLeft=0 0.57 0.82;      // up the rail, 35 degrees over level, to the front
//!         TubeRight=-1 0 0;          // straight out of its right side
//!     }
//! }
//! ```

use ta_formats::tdf::TdfSection;

/// The most pieces a unit's file may name ways for (the rest are left out, with a warning).
pub const MAX_LAUNCH_DIRECTIONS: usize = 256;

/// A piece of the unit's model and the way the shots it fires leave it (a unit vector, in the
/// unit's frame: x east, y up, z south at heading 0).
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchDirectionDef {
    pub piece: String,
    pub direction: [f64; 3],
}

impl LaunchDirectionDef {
    /// The ways of a unit's `[UNITINFO]`: its `[LAUNCHDIRECTIONS]` section's entries, a piece's name
    /// and its three numbers (apart by spaces or commas), in the file's order. One that does not
    /// give three numbers, or gives none of any length, is left out (with a warning); a piece named
    /// twice takes its last.
    pub fn of_unit(info: &TdfSection) -> Vec<LaunchDirectionDef> {
        let Some(list) = info.sections.iter().find(|s| s.name.eq_ignore_ascii_case("LAUNCHDIRECTIONS")) else { return Vec::new() };
        let unit = info.get("UnitName").unwrap_or("?");
        let mut out: Vec<LaunchDirectionDef> = Vec::new();
        for (piece, value) in &list.entries {
            let piece = piece.trim();
            let numbers: Vec<f64> = value.split([' ', ',', '\t']).filter(|v| !v.trim().is_empty()).map(|v| v.trim().parse::<f64>().unwrap_or(f64::NAN)).collect();
            let length = numbers.iter().map(|v| v * v).sum::<f64>().sqrt();
            if piece.is_empty() || numbers.len() != 3 || !length.is_finite() || length < 1e-6 {
                log::warn!("{unit}: launch direction {piece}={value} is not three numbers of some length; left out");
                continue;
            }
            let direction = [numbers[0] / length, numbers[1] / length, numbers[2] / length];
            if let Some(d) = out.iter_mut().find(|d| d.piece.eq_ignore_ascii_case(piece)) {
                d.direction = direction;
            } else if out.len() >= MAX_LAUNCH_DIRECTIONS {
                log::warn!("{unit}: more than {MAX_LAUNCH_DIRECTIONS} launch directions; the rest are left out");
                break;
            } else {
                out.push(LaunchDirectionDef { piece: piece.to_string(), direction });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::tdf;

    #[test]
    fn ways_are_read_as_unit_vectors() {
        let doc = tdf::parse("[UNITINFO]{UnitName=TRUCK; [LAUNCHDIRECTIONS]{ Rail= 0 3 4 ; Tube=-2,0,0; Bad=1 2; Zero=0 0 0; Word=a b c; rail=0 0 1; } }");
        let ways = LaunchDirectionDef::of_unit(doc.section("UNITINFO").unwrap());
        let got: Vec<(&str, [f64; 3])> = ways.iter().map(|d| (d.piece.as_str(), d.direction)).collect();
        assert_eq!(got, [("Rail", [0.0, 0.0, 1.0]), ("Tube", [-1.0, 0.0, 0.0])], "made unit length; two numbers, none of any length or words are none; a piece named again takes its last");
        let none = tdf::parse("[UNITINFO]{UnitName=ARMSTUMP;}");
        assert!(LaunchDirectionDef::of_unit(none.section("UNITINFO").unwrap()).is_empty(), "TA's units name none");
    }
}
