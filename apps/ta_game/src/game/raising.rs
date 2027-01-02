//! Who goes into which wreck, of units that raise one by going into it (`RaisesWrecks`, `ta_sim`'s
//! `sim/raise.rs`): one unit a wreck, the nearest, as each is used up by it. One that is to raise a wreck
//! already, by its orders or by one still on its way to it, goes on with that while there are others.

use rustc_hash::{FxHashMap, FxHashSet};
use ta_ui::i18n::{t, tf};

use super::*;

/// As many wrecks as one order sends units into.
const MOST: usize = 256;

/// The wreck that each of `units` is to raise, of those that are to raise one: by the orders it has, then by
/// those on their way to it (`waiting`, in the order they were given).
pub(crate) fn promised<'a>(sim: &Sim, units: &[UnitId], waiting: impl Iterator<Item = &'a Command>) -> FxHashMap<UnitId, usize> {
    let wreck = |o: &Order| if let Order::Resurrect(f) = o { Some(*f) } else { None };
    let asked: FxHashSet<UnitId> = units.iter().copied().collect();
    let mut out: FxHashMap<UnitId, usize> = units.iter().filter_map(|&id| Some((id, sim.unit(id)?.orders.iter().find_map(wreck)?))).collect();
    for c in waiting {
        let (Command::Order { units, order, queue, .. } | Command::Formation { units, order, queue, .. }) = c else { continue };
        for id in units.iter().filter(|id| asked.contains(id)) {
            match wreck(order) {
                Some(f) if !queue || !out.contains_key(id) => {
                    out.insert(*id, f);
                }
                None if !queue => {
                    out.remove(id);
                }
                _ => {}
            }
        }
    }
    out
}

/// Which of `raisers` go into which of `wrecks`, one each, with the wrecks they are to raise already
/// ([`promised`]). An order that comes after others (`queue`) is for those that no wreck uses up before it; one
/// that comes at once takes one off another wreck only when none of them is free, and goes to the one that is to
/// raise the wreck already, if any is.
pub(crate) fn sent(sim: &Sim, raisers: &[UnitId], wrecks: &[usize], queue: bool, promised: &FxHashMap<UnitId, usize>) -> Vec<(UnitId, usize)> {
    let holders: FxHashMap<usize, UnitId> = raisers.iter().filter_map(|id| Some((*promised.get(id)?, *id))).collect();
    let (held, open): (Vec<usize>, Vec<usize>) = wrecks.iter().partition(|w| holders.contains_key(w));
    let mut out: Vec<(UnitId, usize)> = if queue { Vec::new() } else { held.iter().take(MOST).map(|w| (holders[w], *w)).collect() };
    let mut free: Vec<UnitId> = raisers.iter().copied().filter(|id| !promised.contains_key(id)).collect();
    if free.is_empty() && !queue {
        let again: FxHashSet<UnitId> = out.iter().map(|(id, _)| *id).collect();
        free = raisers.iter().copied().filter(|id| !again.contains(id)).collect();
    }
    out.extend(pairs(sim, &free, &open));
    out
}

/// One of `units` for each of `wrecks`, as far as they go: into the wreck nearest to them all the nearest of
/// them, then into the next the nearest of those left. (Wreck by wreck: every pair at once would be millions,
/// with an army on a great battlefield.)
fn pairs(sim: &Sim, units: &[UnitId], wrecks: &[usize]) -> Vec<(UnitId, usize)> {
    let mut left: Vec<(UnitId, Vec3)> = units.iter().filter_map(|&id| Some((id, Vec3::from_array(sim.unit(id)?.pos.to_f32())))).collect();
    let middle = left.iter().map(|(_, at)| *at).sum::<Vec3>() / left.len().max(1) as f32;
    let far = |a: Vec3, b: Vec3| (a.x - b.x).powi(2) + (a.z - b.z).powi(2);
    let mut order: Vec<(usize, Vec3)> = wrecks.iter().filter_map(|&w| Some((w, Vec3::from_array(sim.features.get(w)?.pos.to_f32())))).collect();
    order.sort_by(|(_, a), (_, b)| far(*a, middle).total_cmp(&far(*b, middle)));
    order.truncate(MOST);
    order
        .into_iter()
        .map_while(|(wreck, at)| {
            let nearest = left.iter().enumerate().min_by(|(_, (_, a)), (_, (_, b))| far(*a, at).total_cmp(&far(*b, at))).map(|(k, _)| k)?;
            Some((left.swap_remove(nearest).0, wreck))
        })
        .collect()
}

impl Game {
    /// Those of the selection that raise `wreck` when told to (`queue`: after what they are at): all that do it
    /// with their nanolathes, and one of those that are used up by it.
    pub(super) fn raise_wreck(&mut self, wreck: usize, queue: bool) -> Vec<UnitId> {
        let raises = |id: &UnitId| self.sim.unit(*id).is_some_and(|u| self.sim.unit_type(u).raises.is_some());
        let (raisers, mut units): (Vec<UnitId>, Vec<UnitId>) = self.units_for(&Order::Resurrect(wreck), None).into_iter().partition(raises);
        let sent = self.sent_into(&raisers, &[wreck], queue, units.is_empty());
        units.extend(sent.into_iter().map(|(id, _)| id));
        units
    }

    /// Wrecks to raise in an area (`targets`): sends one of the selection that are used up by it into
    /// each, as far as they go. What is left of the targets is for the others, who are returned.
    pub(super) fn raise_area(&mut self, targets: &mut Vec<(Vec3, Order)>, queue: bool) -> Vec<UnitId> {
        let wrecks: Vec<usize> = targets.iter().filter_map(|(_, o)| if let Order::Resurrect(f) = o { Some(*f) } else { None }).collect();
        let can = |id: &UnitId, f: &dyn Fn(&ta_sim::UnitType) -> bool| self.sim.unit(*id).is_some_and(|u| f(self.sim.unit_type(u)));
        let raisers: Vec<UnitId> = self.selection.iter().copied().filter(|id| can(id, &|t| t.raises.is_some())).collect();
        let others: Vec<UnitId> = self.selection.iter().copied().filter(|id| can(id, &|t| t.def.can_resurrect && t.raises.is_none())).collect();
        let whole: Vec<usize> = wrecks.into_iter().filter(|&w| self.sim.raised_from(w).is_some()).collect();
        let sent = self.sent_into(&raisers, &whole, queue, others.is_empty());
        if let Some(&(first, _)) = sent.first() {
            self.voices.push((first, ta_audio::SoundEvent::Ok));
        }
        for &(id, wreck) in &sent {
            self.issue(Command::Order { player: self.local_player, units: vec![id], order: Order::Resurrect(wreck), queue });
        }
        if whole.is_empty() && others.is_empty() && !raisers.is_empty() {
            self.message(tf("Nothing to {order} there", &[("order", &t(CommandMode::Resurrect.label()).to_lowercase())]));
        }
        let gone: FxHashSet<usize> = sent.iter().map(|(_, wreck)| *wreck).collect();
        targets.retain(|(_, o)| !matches!(o, Order::Resurrect(f) if gone.contains(f)));
        others
    }

    /// Which of `raisers` go into which of `wrecks` ([`sent`]). Where none of them is left for any, and nobody
    /// else is told to raise it (`alone`), it says why nothing happens.
    fn sent_into(&mut self, raisers: &[UnitId], wrecks: &[usize], queue: bool, alone: bool) -> Vec<(UnitId, usize)> {
        let waiting = self.commands.iter().chain(self.in_flight.iter().map(|(c, _)| c));
        let promised = promised(&self.sim, raisers, waiting);
        let sent = sent(&self.sim, raisers, wrecks, queue, &promised);
        if alone && sent.is_empty() && !raisers.is_empty() && wrecks.iter().any(|w| !promised.values().any(|p| p == w)) {
            self.message(t("Each of these units can raise only one wreck").to_string());
        }
        sent
    }
}
