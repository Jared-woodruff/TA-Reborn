//! The mod check of a unit's making and its end (docs/MODDING.md, "A unit's making and its end"):
//! what comes out of it as it is destroyed, each a reference as a drone's unit is; the sides that
//! alone may build it, references too; that nobody captures it. A part that does nothing is told,
//! and what the mod's own units use of them is told among how TA Reborn plays the mod
//! (`engine.fates`).

use super::*;

/// What the mod's own units use of these: units that let others out, units of some sides alone,
/// units nobody captures.
#[derive(Default)]
pub(super) struct FateUses {
    spawns: usize,
    sides: usize,
    kept: usize,
}

impl Scan<'_> {
    /// A unit's making and its end (`s`: its `[UNITINFO]`): the units that come out of it and the
    /// sides that may build it (references), a `[DEATHSPAWN]` that gives no unit, or gives the unit
    /// itself.
    pub(super) fn unit_fates(&mut self, path: &str, s: &TdfSection, unit: &crate::UnitDef, refs: &mut Vec<Reference>) {
        let name = || Fill::name(&unit.name);
        if self.own(path) {
            let uses = &mut self.engine.fates;
            uses.spawns += unit.death_spawn.iter().any(|d| !d.unit.eq_ignore_ascii_case(&unit.name)) as usize;
            uses.sides += (!unit.only_side.is_empty()) as usize;
            uses.kept += (!unit.capturable) as usize;
        }
        for d in &unit.death_spawn {
            refs.push(Reference::new("unit", &d.unit, enf("{name} destroyed, what comes out", [("name", name())]), Severity::Error));
        }
        for side in &unit.only_side {
            refs.push(Reference::new("side", side, enf("{name} side that builds it", [("name", name())]), Severity::Warning));
        }
        if crate::SpawnDef::empty(s, "DEATHSPAWN") {
            let words = enf("{unit} has a [DEATHSPAWN] section that gives no unit (no Unit, or a Count of none): nothing comes out of it.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.death_spawn", path, words, en("Give each kind of unit that comes out its Unit, and a Count of one or more."));
        } else if unit.death_spawn.iter().any(|d| d.unit.eq_ignore_ascii_case(&unit.name)) {
            let words = enf("{unit} lets itself out as it is destroyed ([DEATHSPAWN]): it would never be gone, so that kind is left out.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.death_spawn", path, words, en("Name another unit in its [DEATHSPAWN]."));
        }
    }

    /// What the mod's own units use of these, for how TA Reborn plays it.
    pub(super) fn fate_uses(uses: &FateUses) -> Option<(Words, &'static str)> {
        (uses.spawns + uses.sides + uses.kept > 0).then(|| {
            let words = enf("TA Reborn's keys for a unit's making and its end. Units that let others out as they are destroyed: {spawns}; that some sides alone may build: {sides}; that nobody can capture: {kept}.", [
                ("spawns", Fill::number(uses.spawns)),
                ("sides", Fill::number(uses.sides)),
                ("kept", Fill::number(uses.kept)),
            ]);
            (words, en("Played as docs/MODDING.md tells them ([DEATHSPAWN], OnlySide, Capturable). TA's own engine never read these keys."))
        })
    }
}
