//! Units of one side that stand for units of another: what a scenario written for the Arm places
//! when the player takes the Core ([`crate::scenario::Scenario::played_as`]).
//!
//! Most of TA's units say so themselves: the same letters after their side's prefix (`ARMSOLAR`,
//! `CORSOLAR`), and mods keep to it. The rest are [`PAIRS`]: by what they are for, then by what they
//! cost, as TA's own unit files give it.

use crate::{GameData, SideDef, UnitDef};

/// TA's units whose letters do not say which of the other side's they stand for: the Arm's, the
/// Core's. Of several pairs with a unit the first counts (the Core's Reaper stands for the Bulldog,
/// and so does its Goliath; the Bulldog for the Reaper). What is not here has none: the Krogoth and
/// its gantry, the Core's truck and its hydration plant.
const PAIRS: &[(&str, &str)] = &[
    // Kbots.
    ("ARMPW", "CORAK"),
    ("ARMFLEA", "CORAK"),
    ("ARMHAM", "CORTHUD"),
    ("ARMWAR", "CORTHUD"),
    ("ARMROCK", "CORSTORM"),
    ("ARMJETH", "CORCRASH"),
    ("ARMZEUS", "CORPYRO"),
    ("ARMSPID", "CORPYRO"),
    ("ARMMAV", "CORCAN"),
    ("ARMMAV", "CORSUMO"),
    ("ARMFIDO", "CORMORT"),
    ("ARMSNIPE", "CORHRK"),
    ("ARMFARK", "CORNECRO"),
    ("ARMMARK", "CORVOYR"),
    ("ARMASER", "CORSPEC"),
    ("ARMVADER", "CORROACH"),
    // Vehicles.
    ("ARMFLASH", "CORGATOR"),
    ("ARMSTUMP", "CORRAID"),
    ("ARMSAM", "CORMIST"),
    ("ARMBULL", "CORREAP"),
    ("ARMBULL", "CORGOL"),
    ("ARMMANNI", "CORGOL"),
    ("ARMLATNK", "CORLEVLR"),
    ("ARMCROC", "CORSEAL"),
    ("ARMMERL", "CORVROC"),
    ("ARMYORK", "CORSENT"),
    ("ARMSEER", "CORVRAD"),
    ("ARMJAM", "CORETER"),
    ("ARMSCAB", "CORMABM"),
    ("ARMANAC", "CORSNAP"),
    // Aircraft.
    ("ARMPEEP", "CORFINK"),
    ("ARMFIG", "CORVENG"),
    ("ARMHAWK", "CORVAMP"),
    ("ARMTHUND", "CORSHAD"),
    ("ARMPNIX", "CORHURC"),
    ("ARMBRAWL", "CORAPE"),
    ("ARMLANCE", "CORTITAN"),
    ("ARMSEHAK", "CORHUNT"),
    ("ARMATLAS", "CORVALK"),
    // Ships.
    ("ARMAAS", "CORARCH"),
    ("ARMSUBK", "CORSHARK"),
    ("ARMSUBK", "CORSSUB"),
    ("ARMSCRAM", "CORSJAM"),
    // Buildings.
    ("ARMGUARD", "CORPUN"),
    ("ARMAMB", "CORTOAST"),
    ("ARMANNI", "CORDOOM"),
    ("ARMBRTHA", "CORINT"),
    ("ARMVULC", "CORBUZZ"),
    ("ARMEMP", "CORTRON"),
    ("ARMAMD", "CORFMD"),
    ("ARMHLT", "CORVIPE"),
    ("ARMHLT", "CORPLAS"),
];

/// What stands on the side `to` for the unit `name` of the side `from`: the one side's Commander for
/// the other's, else the unit of the same letters after the side's prefix, else TA's pair, each where
/// the data has it. None for a unit that is not `from`'s by its name, or has no counterpart.
pub fn counterpart<'a>(data: &'a GameData, name: &str, from: &SideDef, to: &SideDef) -> Option<&'a UnitDef> {
    if name.eq_ignore_ascii_case(&from.commander) {
        return data.unit(&to.commander);
    }
    if of_side(name, from) && !to.name_prefix.is_empty() {
        // (Cut at a letter's edge: `of_side` has seen that the prefix is the name's start.)
        let twin = format!("{}{}", to.name_prefix, &name[from.name_prefix.len()..]);
        if let Some(def) = data.unit(&twin) {
            return Some(def);
        }
    }
    PAIRS.iter().find_map(|&(arm, core)| {
        let other = if name.eq_ignore_ascii_case(arm) { core } else if name.eq_ignore_ascii_case(core) { arm } else { return None };
        // (A pair is the Arm's and the Core's: of a third side it says nothing.)
        if to.name_prefix.is_empty() || !other.starts_with(to.name_prefix.as_str()) {
            return None;
        }
        data.unit(other)
    })
}

/// Whether a unit is a side's by its name: the side's prefix before it (its Commander is, whatever it
/// is called).
pub fn of_side(name: &str, side: &SideDef) -> bool {
    let prefix = &side.name_prefix;
    name.eq_ignore_ascii_case(&side.commander) || !prefix.is_empty() && name.len() > prefix.len() && name.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(name: &str, prefix: &str) -> SideDef {
        SideDef { name: name.into(), name_prefix: prefix.into(), commander: format!("{prefix}COM"), ..Default::default() }
    }

    /// The pairs are one of each side's, none twice, and both ways the first that names a unit counts.
    #[test]
    fn each_pair_is_one_of_the_arms_and_one_of_the_cores() {
        for (i, &(arm, core)) in PAIRS.iter().enumerate() {
            assert!(arm.starts_with("ARM") && core.starts_with("COR"), "{arm} {core}");
            assert!(!PAIRS[..i].contains(&(arm, core)), "{arm} {core}: twice");
            assert!(arm[3..] != core[3..], "{arm} {core}: their letters say so already");
        }
    }

    /// Against the installed game: every unit in the pairs is one of TA's, each stands for one of the
    /// same kind (it moves or it does not, it flies or it does not) in both directions; and but for
    /// the few named, every unit of either side has a counterpart.
    #[test]
    fn tas_units_have_counterparts() {
        let Ok(game) = ta_vfs::install::discover(None) else { eprintln!("TA install not found; skipping"); return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&game.root, "base").unwrap();
        let data = GameData::load(&vfs);
        let (arm, core) = (side("ARM", "ARM"), side("CORE", "COR"));
        let mut alone = Vec::new();
        for (from, to) in [(&arm, &core), (&core, &arm)] {
            for unit in data.units.iter().filter(|u| of_side(&u.name, from)) {
                let Some(other) = counterpart(&data, &unit.name, from, to) else {
                    alone.push(unit.name.as_str());
                    continue;
                };
                assert!(of_side(&other.name, to), "{} for {}", other.name, unit.name);
                assert_eq!((unit.max_velocity > 0.0, unit.can_fly), (other.max_velocity > 0.0, other.can_fly), "{} for {}", other.name, unit.name);
            }
        }
        for &(arm, core) in PAIRS {
            assert!(data.unit(arm).is_some() && data.unit(core).is_some(), "{arm} {core}");
        }
        alone.sort_unstable();
        assert_eq!(alone, ["CORBUILD", "CORGANT", "CORKROG", "CORTRUCK"]);
    }
}
