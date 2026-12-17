//! A building's site, cleared by its builder before it builds there. In TA a building cannot be put
//! where a tree, a rock or a wreck stands: the player has each reclaimed first, and then builds. Here
//! one may be planned over them, and its builder, once it has come to the site, reclaims what stands
//! there, the nearest before the rest, and then builds. It is ordinary reclaiming, at the same pace
//! and for the same pay: an order to reclaim, put in front of the order to build, which comes round
//! again when that is done.
//!
//! Only what a builder may take unasked goes ([`clearable`]): a wall of dragon's teeth stands until
//! it is reclaimed by order, and a site with one on it is refused, as is one with anything on it that
//! cannot be reclaimed (a crystal spire, a ruin, a moon crater).
//!
//! The computer players choose clear ground ([`Sim::can_place`] and the rest judge a site as it is);
//! the player's sites are judged as they will be once cleared ([`Sim::placement_error_cleared`]). A
//! builder of either's clears what has come down on its site since it was chosen, a wreck above all.

use super::*;
use crate::world::{PlacementError, SiteCell};
use ta_data::FeatureDef;

/// The most things one may leave after another as each is reclaimed (a wreck its heap, the heap a
/// smudge) for the first to count as cleared away. TA's leave one, which blocks nothing.
const REMAINS_MOST: usize = 8;

/// By feature definition, whether a builder clears it from the site of the building it is to put
/// there: what can be reclaimed and may be taken unasked, with nothing left in the way once it, and
/// whatever it leaves in turn, has been. (Nothing that cannot be got rid of for good: a mod's rock
/// that turns into itself again would keep its builder at it for ever.)
pub(super) fn clearable(data: &GameData) -> Vec<bool> {
    let in_the_way = |d: &FeatureDef| d.blocking && !d.is_metal_deposit();
    let goes = |def: usize| {
        let mut at = def;
        for _ in 0..REMAINS_MOST {
            let d = &data.features[at];
            if !d.reclaimable || !d.auto_reclaimable {
                return false;
            }
            match data.feature_id(&d.feature_reclamate).filter(|&left| in_the_way(&data.features[left])) {
                Some(left) => at = left,
                None => return true,
            }
        }
        false
    };
    (0..data.features.len()).map(goes).collect()
}

impl Sim {
    /// Where a building of `type_id` put at `pos` goes: its type, the steepest ground it takes, and
    /// the first cell of its footprint.
    pub(super) fn site_of(&self, type_id: usize, pos: FxVec3) -> (&UnitType, i32, (i32, i32)) {
        let t = self.types.get(type_id);
        let origin = World::footprint_origin(World::pos_to_anchor(pos, t.footprint), t.footprint);
        (t, self.move_specs[type_id].max_slope.max(t.def.max_slope as i32), origin)
    }

    /// Whether a builder clears the feature in slot `slot` from a building's site.
    fn cleared_from_sites(&self, slot: u32) -> bool {
        self.features.get(slot as usize).is_some_and(|f| f.alive && self.clearable.get(f.def).copied().unwrap_or(false))
    }

    /// Why a building of `type_id` could not stand at `pos` once its builder has cleared the site of
    /// the trees, rocks and wrecks there, or `None` if it could: [`Sim::placement_error`] with them
    /// gone.
    pub fn placement_error_cleared(&self, type_id: usize, pos: FxVec3) -> Option<PlacementError> {
        let (t, slope, origin) = self.site_of(type_id, pos);
        self.world.placement_error_cleared(t, slope, origin, |slot| self.cleared_from_sites(slot))
    }

    /// What stands in the way on the site of a building of `type_id` at `pos` (trees, rocks, wrecks,
    /// walls), by index.
    fn features_on_site(&self, type_id: usize, pos: FxVec3) -> Vec<usize> {
        let (t, _, origin) = self.site_of(type_id, pos);
        let cells = (origin.1..origin.1 + t.footprint.1 as i32).flat_map(|z| (origin.0..origin.0 + t.footprint.0 as i32).map(move |x| (x, z)));
        let mut found: Vec<usize> = cells
            .filter_map(|(x, z)| match self.world.occupant(x, z) {
                Occupant::Feature(slot) => Some(slot as usize),
                _ => None,
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// What its builder clears from the site of a building of `type_id` at `pos` before it builds
    /// there, by index, whatever else is on the site.
    pub fn to_clear(&self, type_id: usize, pos: FxVec3) -> Vec<usize> {
        let mut found = self.features_on_site(type_id, pos);
        found.retain(|&index| self.cleared_from_sites(index as u32));
        found
    }

    /// Whether something that can never be reclaimed (a crystal spire, a ruin) stands on the site of
    /// a building of `type_id` at `pos`: no order clears it, as one does a wall of dragon's teeth.
    pub fn barred_for_good(&self, type_id: usize, pos: FxVec3) -> bool {
        self.features_on_site(type_id, pos).into_iter().filter_map(|index| self.features.get(index)).any(|f| f.alive && !self.data.features[f.def].reclaimable)
    }

    /// What each cell of the footprint of a building of `type_id` centred at `pos` is to it, row by
    /// row from its north-west corner (a building being placed shows them, each in its colour): free,
    /// barred (taken, off the map, too steep, too deep or dry where it needs water) or, for a builder
    /// that clears its site first (`clearing`), to be cleared of what stands there; for one that does
    /// not, that is barred. Where the site will not do as a whole (a geothermal plant off a vent, an
    /// extractor off metal), every cell is barred.
    pub fn placement_cells(&self, type_id: usize, pos: FxVec3, clearing: bool) -> Vec<SiteCell> {
        let (t, slope, origin) = self.site_of(type_id, pos);
        let (fx, fz) = (t.footprint.0 as i32, t.footprint.1 as i32);
        let cell = |x: i32, z: i32| {
            if self.world.cell_placement_error(t, slope, x, z).is_none() {
                SiteCell::Free
            } else if clearing && self.world.cell_placement_error_cleared(t, slope, x, z, |slot| self.cleared_from_sites(slot)).is_none() {
                SiteCell::Cleared
            } else {
                SiteCell::Barred
            }
        };
        let mut cells: Vec<SiteCell> = (0..fz).flat_map(|dz| (0..fx).map(move |dx| (dx, dz))).map(|(dx, dz)| cell(origin.0 + dx, origin.1 + dz)).collect();
        let whole = if clearing { self.placement_error_cleared(type_id, pos) } else { self.placement_error(type_id, pos) };
        if whole.is_some() && !cells.contains(&SiteCell::Barred) {
            cells.fill(SiteCell::Barred);
        }
        cells
    }

    /// What the builder `id`, come to the site of the building of `type_id` at `pos`, clears from it
    /// next: the nearest to it of what stands there, if it can reclaim and nothing else keeps the
    /// building from going there.
    pub(super) fn next_to_clear(&self, id: UnitId, t: &UnitType, type_id: usize, pos: FxVec3) -> Option<usize> {
        let u = self.unit(id).filter(|_| t.def.can_reclaim)?;
        if self.placement_error_cleared(type_id, pos).is_some() {
            return None;
        }
        self.to_clear(type_id, pos).into_iter().min_by_key(|&index| {
            let (f, def) = (&self.features[index], &self.data.features[self.features[index].def]);
            (Self::distance_to_footprint(u.pos, f.pos, (def.footprint_x, def.footprint_z)), index)
        })
    }

    /// The building whose site a unit is clearing, if it is at that: its type and where it goes. (It
    /// is reclaiming something that stands where its next order builds.)
    pub fn clearing_for(&self, u: &Unit) -> Option<(usize, FxVec3)> {
        let (Some(&Order::Reclaim(index)), Some(&Order::Build { type_id, pos })) = (u.orders.front(), u.orders.get(1)) else { return None };
        self.to_clear(type_id, pos).contains(&index).then_some((type_id, pos))
    }
}
