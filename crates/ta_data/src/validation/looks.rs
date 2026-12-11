//! The mod check of how a mod's units and maps are drawn (TA Reborn's own keys, presentation
//! only): a unit's strategic icon (`IconType`) and the mod's icon types (`gamedata/icontypes.tdf`:
//! [`crate::icon`]), and a map's atmosphere (`reborntime`, `rebornweather`, `rebornworld`:
//! [`crate::map::Atmosphere`]), each read as the game reads it.

use super::*;

/// What to do about a shape the icons do not draw (the list is [`crate::icon::SHAPES`]: a test holds
/// the two together).
const SHAPES_HOW: &str = en("Give one of the shapes: circle, square, triangle, diamond, star, hexagon, hollowsquare, hollowcircle, cross, chevron, octagon or bar.");

/// What to do about a unit's `IconType` naming nothing there is (the shapes as [`SHAPES_HOW`]'s).
const UNIT_ICON_HOW: &str = en("Define the type in gamedata/icontypes.tdf, or name a shape: circle, square, triangle, diamond, star, hexagon, hollowsquare, hollowcircle, cross, chevron, octagon or bar.");

/// What to do about a world the game does not draw (the list is [`crate::map::WORLDS`]: a test holds
/// the two together).
const WORLDS_HOW: &str = en("Give one of the worlds: Green Planet, Lush, Archipelago, Water World, Wet Desert, Desert, Red Planet, Lava, Metal, Urban, Ice, Slate, Lunar, Crystal, Acid, Earth or Asteroid Belt.");

impl Scan<'_> {
    /// The mod's icon types (`gamedata/icontypes.tdf`), each read as the game reads it (`icon.*`)
    /// and kept for the units naming them.
    pub(super) fn icon_types(&mut self, path: &str, doc: &TdfDocument) {
        for s in &doc.sections {
            let name = s.name.trim();
            if name.is_empty() {
                continue;
            }
            let first = self.report.issues.len();
            for problem in crate::icon::read(s).1 {
                self.icon_problem(path, name, problem);
                if self.halted {
                    return;
                }
            }
            self.attribute(first, &key("icon", name));
            self.record(key("icon", name), Record { path: path.into(), ..Default::default() });
            if self.halted {
                break;
            }
        }
    }

    fn icon_problem(&mut self, path: &str, name: &str, problem: crate::icon::IconProblem) {
        use crate::icon::{IconProblem, MAX_SIZE, MIN_SIZE};
        let name = || Fill::name(name);
        let (severity, code, words, how) = match problem {
            IconProblem::UnknownShape(shape) => (Severity::Warning, "icon.shape", enf("Icon type {name}'s shape={shape} is none the game draws: its units keep their own shapes.", [("name", name()), ("shape", Fill::name(shape))]), SHAPES_HOW),
            IconProblem::BadSize(size) => (Severity::Warning, "icon.size", enf("Icon type {name}'s size={size} is no number above 0: its units' icons keep their own size.", [("name", name()), ("size", Fill::name(size))]), en("Give how many times its units' own icons it is: size=1.5 makes them half as large again.")),
            IconProblem::SizeOutside(size) => (Severity::Warning, "icon.size", enf("Icon type {name}'s size={size} is held to {min} to {max} times its units' own icons.", [("name", name()), ("size", Fill::number(size)), ("min", Fill::number(MIN_SIZE)), ("max", Fill::number(MAX_SIZE))]), en("Give a size from 0.25 to 4.")),
            IconProblem::UnknownKey(key) => (Severity::Info, "icon.key", enf("Icon type {name}'s {key} is not read: TA Reborn draws its icons in shapes of its own, from shape and size alone.", [("name", name()), ("key", Fill::name(key))]), en("Nothing to do if it is meant for another engine; else leave it out.")),
            IconProblem::Empty => (Severity::Warning, "icon.empty", enf("Icon type {name} gives neither a shape nor a size: it changes nothing.", [("name", name())]), en("Give it a shape, a size or both.")),
        };
        self.issue(severity, code, path, words, how);
    }

    /// A unit's `IconType`: one of the mod's icon types (what is wrong with it then counts where
    /// the unit does), else a shape the game draws, else nothing there is (`unit.icon_type`).
    pub(super) fn unit_icon(&mut self, record_key: &str, path: &str, unit: &UnitFacts, records: &BTreeMap<String, Record>) {
        let name = unit.icon_type.trim();
        if name.is_empty() {
            return;
        }
        let type_key = key("icon", name);
        if records.contains_key(&type_key) {
            if self.retain(160 + record_key.len() + type_key.len(), path) {
                self.uses.entry(record_key.to_string()).or_default().push(Use::Record(type_key));
            }
        } else if crate::icon::shape(name).is_none() {
            let first = self.report.issues.len();
            let words = enf("{unit}'s IconType={name} is no icon type of the mod's ({file}) nor a shape the game draws: it keeps the icon the game gives it.", [("unit", Fill::name(&unit.name)), ("name", Fill::name(name)), ("file", Fill::name(crate::icon::ICON_TYPES))]);
            self.issue(Severity::Warning, "unit.icon_type", path, words, UNIT_ICON_HOW);
            self.attribute(first, record_key);
        }
    }

    /// A map's atmosphere keys that read as none (`map.atmosphere`): the map is drawn as though it
    /// named none.
    pub(super) fn map_atmosphere(&mut self, path: &str, doc: &TdfDocument) {
        use crate::map::{TIME_KEY, WEATHER_KEY};
        let Some(header) = doc.section("GlobalHeader") else { return };
        for problem in crate::map::Atmosphere::read(header).1 {
            let value = || Fill::name(problem.value.as_str());
            let (words, how) = match problem.key {
                TIME_KEY => (enf("reborntime={value} is no time of day the game reads: the map is drawn at the time its players choose.", [("value", value())]), en("Give the hours from midnight, 0 to 24 (reborntime=21.5), or dawn, day, dusk, night or cycle.")),
                WEATHER_KEY => (enf("rebornweather={value} is no weather the game draws: the map has its world's own.", [("value", value())]), en("Give clear, showers or rain.")),
                _ => (enf("rebornworld={value} is no world the game draws: the map is drawn as its planet.", [("value", value())]), WORLDS_HOW),
            };
            self.issue(Severity::Warning, "map.atmosphere", path, words, how);
            if self.halted {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the check offers in place of a shape or a world it does not know names every one the
    /// game draws, in its order.
    #[test]
    fn the_shapes_and_worlds_offered_are_the_games() {
        let listed = |how: &str, names: &[&str]| {
            let mut at = 0;
            for name in names {
                let found = how[at..].find(&format!(" {name}")).unwrap_or_else(|| panic!("{name} missing from {how:?}, or out of order"));
                at += found + name.len();
            }
        };
        listed(SHAPES_HOW, &crate::icon::SHAPES);
        listed(UNIT_ICON_HOW, &crate::icon::SHAPES);
        listed(WORLDS_HOW, &crate::map::WORLDS);
    }
}
