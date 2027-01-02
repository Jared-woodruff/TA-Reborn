//! The mod check of units that come in numbers and of those that raise wrecks (docs/MODDING.md, "Units in
//! numbers"): keys that do nothing as they are given are told (`unit.squad`, `unit.raises`), and what the
//! mod's own units use of them is told among how TA Reborn plays the mod (`engine.squads`).

use super::*;

/// What the mod's own units use of these: units that come by the squad, in loose order, that weave; units
/// that raise wrecks by going into them.
#[derive(Default)]
pub(super) struct SquadUses {
    squads: usize,
    loose: usize,
    weave: usize,
    raise: usize,
}

impl Scan<'_> {
    /// How a unit keeps with others of its kind and the wrecks it raises (`s`: its `[UNITINFO]`): what of
    /// it does nothing.
    pub(super) fn unit_squads(&mut self, path: &str, s: &TdfSection, unit: &crate::UnitDef) {
        let name = || Fill::name(&unit.name);
        let moves = unit.can_move && unit.max_velocity > 0.0;
        // (On the ground or the water: what flies neither pushes nor is steered as they are.)
        let goes = moves && !unit.can_fly;
        if self.own(path) {
            let uses = &mut self.engine.squads;
            uses.squads += (unit.squad.size > 1 && moves) as usize;
            uses.loose += (unit.squad.loose && goes) as usize;
            uses.weave += (unit.squad.weave > 0.0 && goes) as usize;
            uses.raise += (unit.raises.is_some() && moves) as usize;
        }
        if unit.squad.size > 1 && !moves {
            let words = enf("{unit} gives a SquadSize but does not move: what stands is made one by one.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.squad", path, words, en("Leave SquadSize to units that move."));
        } else if let Some(size) = s.get_i64("SquadSize").filter(|&n| n > crate::squad::MAX_SQUAD as i64) {
            let words = enf("{unit} gives SquadSize={size}: a squad has {most} units at most, and that many are made.", [("unit", name()), ("size", Fill::number(size)), ("most", Fill::number(crate::squad::MAX_SQUAD))]);
            self.issue(Severity::Warning, "unit.squad", path, words, en("Give a SquadSize of 32 or less."));
        }
        if (unit.squad.loose || unit.squad.weave > 0.0) && !goes {
            let words = enf("{unit} gives LooseOrder or Weave, but does not go on the ground or the water: they change nothing for it.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.squad", path, words, en("Leave them to units that walk, drive, hover or swim."));
        }
        if unit.raises.is_none() && crate::RaiseDef::parts(s) {
            let words = enf("{unit} gives what goes with a unit that raises wrecks (RaiseHealth, RaiseRange or RaiseColors) but no RaisesWrecks: it raises none.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.raises", path, words, en("Give it RaisesWrecks=1, or leave the other keys out."));
        } else if unit.raises.is_some() && !moves {
            let words = enf("{unit} raises wrecks by going into them (RaisesWrecks=1), but does not move.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.raises", path, words, en("Give it CanMove=1 and a MaxVelocity, or CanResurrect=1 to raise what lies within its reach."));
        } else if unit.raises.is_some() && unit.can_resurrect {
            let words = enf("{unit} gives both RaisesWrecks and CanResurrect: it raises wrecks by going into them, never with its nanolathe.", [("unit", name())]);
            self.issue(Severity::Warning, "unit.raises", path, words, en("Leave out the one it is not meant to do."));
        }
    }

    /// What the mod's own units use of these, for how TA Reborn plays it.
    pub(super) fn squad_uses(uses: &SquadUses) -> Option<(Words, &'static str)> {
        (uses.squads + uses.loose + uses.weave + uses.raise > 0).then(|| {
            let words = enf("TA Reborn's keys for units in numbers. Units that come by the squad: {squads}; that go in loose order: {loose}; that weave as they go: {weave}; that raise a wreck by going into it: {raise}.", [
                ("squads", Fill::number(uses.squads)),
                ("loose", Fill::number(uses.loose)),
                ("weave", Fill::number(uses.weave)),
                ("raise", Fill::number(uses.raise)),
            ]);
            (words, en("Played as docs/MODDING.md tells them (SquadSize, LooseOrder, Weave, RaisesWrecks). TA's own engine never read these keys."))
        })
    }
}
