//! Passes over every unit of a battle, shared among the cores.
//!
//! Much of what a frame shows is found by looking at each unit there is: the lamps lit by night,
//! the icons far out, what leaves a tread or a print, what burns, what the pointer is on. A unit
//! is a large thing (nearly two kilobytes), so each look at one waits for the memory it lies in,
//! and with thousands of them a dozen such passes, one unit after another, were a third of a
//! frame. Here the threads kept awake for it ([`ta_crew`]) look at a share each, and what they
//! found is put together in the units' own order: the same, whatever the number of cores, as one
//! after another.

use ta_crew::crew;
use ta_sim::{Sim, Unit};

/// How a pass is shared: from how many slots on, so many to a thread at a time. (A smaller battle's
/// passes are over in a few microseconds: they wake nobody.)
#[derive(Clone, Copy)]
pub(crate) struct Share {
    pub(crate) from: usize,
    pub(crate) at_a_time: usize,
}

/// A look at each unit, some tens of nanoseconds.
pub(crate) const A_LOOK: Share = Share { from: 512, at_a_time: 128 };

/// What `pick` makes of each of `sim`'s units (nothing of those it passes over), in the units'
/// order: `sim.units().filter_map(pick)`, on every core in a great battle.
pub(crate) fn of_units<'a, T: Send>(sim: &'a Sim, pick: impl Fn(&'a Unit) -> Option<T> + Sync) -> Vec<T> {
    of_all(sim.unit_slots(), |slot| pick(slot.as_ref()?))
}

/// What `pick` makes of each of `all`, in their order, on every core where they are many.
pub(crate) fn of_all<'a, S: Sync, T: Send>(all: &'a [S], pick: impl Fn(&'a S) -> Option<T> + Sync) -> Vec<T> {
    if all.len() < A_LOOK.from {
        return all.iter().filter_map(pick).collect();
    }
    let mut found = Vec::new();
    crew().pick(all, A_LOOK.at_a_time, &mut found, pick);
    found
}

/// What `pick` makes of each of `all`, given with its place among them and its alone to change, in
/// their order, `share`d where they are many: what is kept of each unit, by its slot.
pub(crate) fn of_each<'a, A: Send, T: Send>(all: &'a mut [A], share: Share, pick: impl Fn(usize, &'a mut A) -> Option<T> + Sync) -> Vec<T> {
    let of = |first: usize, part: &'a mut [A]| part.iter_mut().enumerate().filter_map(|(i, one)| pick(first + i, one)).collect();
    if all.len() < share.from {
        return of(0, all);
    }
    let mut found = Vec::new();
    crew().gather(crew().parts_mut(all, share.at_a_time, of), &mut found);
    found
}

/// What `pick` makes of each of `all` and what stands beside it in `beside` (as far as both go),
/// in their order, on every core where they are many: what is kept of each unit, brought up to
/// date with the unit.
pub(crate) fn of_pairs<'a, 'b, A: Send, S: Sync, T: Send>(all: &'a mut [A], beside: &'b [S], pick: impl Fn((&'a mut A, &'b S)) -> Option<T> + Sync) -> Vec<T> {
    let both = all.len().min(beside.len());
    of_each(&mut all[..both], A_LOOK, |i, one| pick((one, &beside[i])))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shared among the cores or not, what is found comes in the order it stands in.
    #[test]
    fn what_many_cores_find_is_in_order() {
        let from = A_LOOK.from;
        for n in [0, 1, 7, from - 1, from, from * 5 + 3] {
            let all: Vec<u32> = (0..n as u32).map(|i| i.wrapping_mul(2_654_435_761)).collect();
            let wanted = |&v: &u32| (v % 3 == 0).then_some(v / 3);
            assert_eq!(of_all(&all, wanted), all.iter().filter_map(wanted).collect::<Vec<_>>(), "{n}");
            // (What stands beside them, and more of it: only as far as both go.)
            let mut kept = vec![1u32; n];
            let beside: Vec<u32> = (0..n as u32 + 9).collect();
            let found = of_pairs(&mut kept, &beside, |(kept, &v)| {
                *kept += v;
                (v % 5 == 2).then_some(v)
            });
            assert_eq!(found, (0..n as u32).filter(|v| v % 5 == 2).collect::<Vec<_>>());
            assert!(kept.iter().enumerate().all(|(i, &v)| v == i as u32 + 1), "{n}");
            // (Each with its place, whether they are shared or not.)
            for from in [0, usize::MAX] {
                let places = of_each(&mut kept, Share { from, at_a_time: 32 }, |i, kept| {
                    let right = *kept == i as u32 + 1;
                    (right && i % 7 == 3).then_some(i)
                });
                assert_eq!(places, (0..n).filter(|i| i % 7 == 3).collect::<Vec<_>>(), "{n}");
            }
        }
    }
}
