//! Who goes into which wreck, of units that raise one by going into it (`RaisesWrecks`, `ta_sim`'s
//! `sim/raise.rs`): one unit a wreck, the nearest, as each is used up by it.

use ta_ui::i18n::{t, tf};

use super::*;

/// Of `units`, all told to raise `wreck`: those that do it with their nanolathes, and the nearest of
/// those that would be used up.
pub(crate) fn who_goes(sim: &Sim, units: Vec<UnitId>, wreck: usize) -> Vec<UnitId> {
    let raises = |id: &UnitId| sim.unit(*id).is_some_and(|u| sim.unit_type(u).raises.is_some());
    let (raisers, mut others): (Vec<UnitId>, Vec<UnitId>) = units.into_iter().partition(raises);
    others.extend(pairs(sim, &raisers, &[wreck]).into_iter().map(|(id, _)| id));
    others
}

/// One of `units` for each of `wrecks`, as far as they go: the nearest pair first, then the nearest of
/// those left.
pub(crate) fn pairs(sim: &Sim, units: &[UnitId], wrecks: &[usize]) -> Vec<(UnitId, usize)> {
    let mut all: Vec<(Fx, UnitId, usize)> = Vec::with_capacity(units.len() * wrecks.len());
    for u in units.iter().filter_map(|&id| sim.unit(id)) {
        all.extend(wrecks.iter().filter_map(|&w| Some((sim.features.get(w)?.pos.distance_xz(u.pos), u.id, w))));
    }
    all.sort_unstable();
    let (mut gone, mut taken) = (rustc_hash::FxHashSet::default(), rustc_hash::FxHashSet::default());
    let mut out = Vec::new();
    for (_, id, wreck) in all {
        if !gone.contains(&id) && !taken.contains(&wreck) {
            gone.insert(id);
            taken.insert(wreck);
            out.push((id, wreck));
        }
    }
    out
}

impl Game {
    /// Wrecks to raise in an area (`targets`): sends one of the selection that are used up by it into
    /// each, as far as they go. What is left of the targets is for the others, who are returned.
    pub(super) fn raise_area(&mut self, targets: &mut Vec<(Vec3, Order)>, queue: bool) -> Vec<UnitId> {
        let wrecks: Vec<usize> = targets.iter().filter_map(|(_, o)| if let Order::Resurrect(f) = o { Some(*f) } else { None }).collect();
        let can = |id: &UnitId, f: &dyn Fn(&ta_sim::UnitType) -> bool| self.sim.unit(*id).is_some_and(|u| f(self.sim.unit_type(u)));
        let raisers: Vec<UnitId> = self.selection.iter().copied().filter(|id| can(id, &|t| t.raises.is_some())).collect();
        let others: Vec<UnitId> = self.selection.iter().copied().filter(|id| can(id, &|t| t.def.can_resurrect && t.raises.is_none())).collect();
        let whole: Vec<usize> = wrecks.into_iter().filter(|&w| self.sim.raised_from(w).is_some()).collect();
        let sent = pairs(&self.sim, &raisers, &whole);
        if let Some(&(first, _)) = sent.first() {
            self.voices.push((first, ta_audio::SoundEvent::Ok));
        }
        for &(id, wreck) in &sent {
            self.issue(Command::Order { player: self.local_player, units: vec![id], order: Order::Resurrect(wreck), queue });
        }
        if sent.is_empty() && others.is_empty() && !raisers.is_empty() {
            self.message(tf("Nothing to {order} there", &[("order", &t(CommandMode::Resurrect.label()).to_lowercase())]));
        }
        targets.retain(|(_, o)| !matches!(o, Order::Resurrect(f) if sent.iter().any(|(_, w)| w == f)));
        others
    }
}
