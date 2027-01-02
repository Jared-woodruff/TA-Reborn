//! The mod check of a unit's making and its end (docs/MODDING.md, "A unit's making and its end"):
//! what comes out of it as it is destroyed, each a reference as a drone's unit is; the sides that
//! alone may build it, references too; that nobody captures it. And of weapons that take over what
//! they would destroy, and those that use up their unit ("Weapons that take over"). A part that does
//! nothing is told, and what the mod's own units and weapons use of them is told among how TA Reborn
//! plays the mod (`engine.fates`, `engine.captures`).

use super::*;

/// What the mod's own units use of these: units that let others out, units of some sides alone,
/// units nobody captures; weapons that take over, weapons that use up their unit.
#[derive(Default)]
pub(super) struct FateUses {
    spawns: usize,
    sides: usize,
    kept: usize,
    captures: usize,
    spent: usize,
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

    /// A weapon (`s`: its section) that takes over what it would destroy: the units that come out of what
    /// it took (references), and what goes with it but does nothing.
    pub(super) fn weapon_takes_over(&mut self, path: &str, s: &TdfSection, weapon: &crate::WeaponDef, refs: &mut Vec<Reference>) {
        let name = || Fill::name(&weapon.name);
        let takes = weapon.capture.is_some() && !weapon.paralyzer && !weapon.harms_nothing();
        if self.own(path) {
            self.engine.fates.captures += takes as usize;
            self.engine.fates.spent += weapon.dies_on_hit as usize;
        }
        for d in weapon.capture.iter().flat_map(|c| &c.spawns) {
            refs.push(Reference::new("unit", &d.unit, enf("{name} took it over, what comes out of it", [("name", name())]), Severity::Error));
        }
        let (words, fix) = if weapon.capture.is_none() && crate::CaptureDef::parts(s) {
            (enf("{name} gives what goes with a weapon that takes over (capturehealth, captureexempt, capturecolors or [CAPTURESPAWN]) but no captureonkill: it destroys as any weapon does.", [("name", name())]),
                en("Give it captureonkill=1, or leave the other keys out."))
        } else if weapon.capture.is_some() && weapon.paralyzer {
            (enf("{name} is one of TA's paralyzers (paralyzer=1), which destroy nothing: it takes nothing over.", [("name", name())]),
                en("Leave out paralyzer=1, or captureonkill."))
        } else if weapon.capture.is_some() && weapon.harms_nothing() {
            (enf("{name} takes over what it would destroy (captureonkill=1), but does no damage: it takes nothing.", [("name", name())]),
                en("Give it a [DAMAGE]: it takes over a unit whose health it brings down to nothing."))
        } else if weapon.capture.is_some() && crate::SpawnDef::empty(s, "CAPTURESPAWN") {
            (enf("{name} has a [CAPTURESPAWN] section that gives no unit (no Unit, or a Count of none): nothing comes out of what it took.", [("name", name())]),
                en("Give each kind of unit that comes out its Unit, and a Count of one or more."))
        } else {
            return;
        };
        self.issue(Severity::Warning, "weapon.capture", path, words, fix);
    }

    /// What the mod's own weapons use of these, for how TA Reborn plays it.
    pub(super) fn capture_uses(uses: &FateUses) -> Option<(Words, &'static str)> {
        (uses.captures + uses.spent > 0).then(|| {
            let words = enf("TA Reborn's keys for what a hit comes to. Weapons that take over what they would destroy: {captures}; that use up the unit firing them: {spent}.", [
                ("captures", Fill::number(uses.captures)),
                ("spent", Fill::number(uses.spent)),
            ]);
            (words, en("Played as docs/MODDING.md tells them (captureonkill, diesonhit). TA's own engine never read these keys."))
        })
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
