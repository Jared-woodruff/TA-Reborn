//! Terrain, passability, occupancy and resources on TA's 16-pixel cell grid.

use std::sync::Arc;

use rustc_hash::FxHashMap;
use ta_formats::tnt::{FEATURE_VOID, TntMap};

use crate::defs::{Locomotion, UnitType};
use crate::fixed::{Fx, FxVec3};

pub use ta_ai_api::world::{CELL, MoveSpec, Occupant, PlacementError, Region};

/// The movement type of a unit type (`MoveSpec` itself is `ta_ai_api`'s: the computer players
/// read it too).
pub trait MoveSpecExt {
    fn for_type(t: &UnitType, classes: &[ta_data::MoveClass]) -> MoveSpec;
}

impl MoveSpecExt for MoveSpec {
    fn for_type(t: &UnitType, classes: &[ta_data::MoveClass]) -> MoveSpec {
        let (max_slope, max_depth, min_depth) = match t.move_class.and_then(|c| classes.get(c)) {
            Some(mc) => (mc.max_slope, mc.max_water_depth, mc.min_water_depth),
            None => (t.def.max_slope, t.def.max_water_depth, t.def.min_water_depth),
        };
        let hover = t.locomotion == Locomotion::Hover;
        // (The draft its file gives a ship. A submarine that is given none goes wherever its class lets it,
        // on the sea bed where the water is less deep than it runs.)
        let draft = Fx(Fx::from_f64(t.def.water_line).0.saturating_add(Fx::ONE.0 - 1)).to_int().min(i32::MAX as i64) as i32;
        MoveSpec {
            footprint: t.footprint,
            max_slope: max_slope as i32,
            // Water-only units commonly omit MaxWaterDepth, as water buildings do.
            // Zero there means no maximum, rather than a contradictory dry-only limit.
            max_depth: if hover || t.locomotion == Locomotion::Naval && max_depth <= 0.0 { 10_000 } else { max_depth as i32 },
            // (A ship needs some water, a submarine enough to be under it; one that goes ashore goes
            // as far up the land as its class lets it.)
            min_depth: match t.locomotion {
                Locomotion::Naval if t.goes_ashore => min_depth as i32,
                Locomotion::Naval => (min_depth as i32).max(draft).max(1),
                _ => -10_000,
            },
            hover,
        }
    }
}

/// What of a movement type its terrain passability depends on: all but its footprint, with its
/// slope limit under water (`World::water_slope`).
type TerrainKey = (i32, i32, i32, i32, bool);

/// What a cell of a building's site is to the building ([`crate::Sim::placement_cells`]), from the
/// best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SiteCell {
    /// It may stand there.
    Free,
    /// It may, once its builder has cleared away what stands there (a tree, a rock, a wreck).
    Cleared,
    /// It may not: the cell is taken, off the map, too steep, too deep, or dry where it needs water.
    Barred,
}

/// Plain ground this rich in metal (TA's metal worlds give 250 and more; ordinary ground 1 to
/// 5, lava 20 to 40) can be mined anywhere; elsewhere extractors go on deposits.
pub const METAL_WORLD: u32 = 100;

/// How far the ground under a landed aircraft may rise and fall, for each cell of its footprint's
/// longer side (px): 3 in 16, about 10 degrees (6 px under a fighter's 2 × 2 cells, 9 under a
/// bomber's 3 × 3). An aircraft sits level on its footprint's highest point (the renderer levels
/// no pad under it, as it does under a building), so over steeper ground it hung in the air on
/// the low side and cut into the hill on the high side. TA's own rule for aircraft is a
/// building's (every aircraft says `MaxSlope=10`: each cell's corners within 10 px, a 2 × 2
/// footprint up to 20 px across, 32 degrees), which its flat pictures never showed.
pub const LANDING_RISE_PER_CELL: i64 = 3;

/// Where an aircraft of a kind may set down (see `World::air_landing_height`;
/// `UnitType::landing` gives a kind's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    pub footprint: (u32, u32),
    /// How far its model reaches from its middle across the ground (px): its wings, nose and
    /// tail, under which the ground may not rise into them.
    pub reach: i64,
    /// Its `MaxSlope`: no cell under it steeper (each cell's corners within this, px).
    pub max_slope: i64,
    /// A seaplane (`Amphibious`) also sets down on water this deep at most (its `MaxWaterDepth`).
    pub water: Option<i64>,
}

impl Landing {
    /// How far the ground under it may rise and fall (px): [`LANDING_RISE_PER_CELL`] for each
    /// cell of its footprint's longer side.
    pub fn rise(&self) -> i64 {
        self.footprint.0.max(self.footprint.1) as i64 * LANDING_RISE_PER_CELL
    }
}

/// A change to the cells' occupants: the [`World::occupancy_version`] it made and the cells
/// it covered (`from` up to, not including, `to`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OccupancyChange {
    pub version: u64,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

/// Changes to the occupants kept (see [`World::changes_since`]): a distance field further
/// behind than this is built again rather than brought up to date.
const CHANGES_KEPT: usize = 4096;

/// Where a movement class may stand over the whole map, as [`World::passable_all`] finds it:
/// kept from one distance field's build to the next (`Sim::footing`) and brought up to date
/// from the world's changes to its occupants rather than worked out again.
#[derive(Clone)]
pub struct Footing {
    /// Each anchor cell, row by row.
    pub open: Vec<bool>,
    /// The [`World::occupancy_version`] it is up to date with.
    pub version: u64,
    /// [`World::closed_yards`] then.
    closed_yards: bool,
}

/// Changes to the occupants past which a footing is worked out again whole: each is looked at
/// over a window of its own.
const FOOTING_CHANGES: usize = 512;

impl Footing {
    /// Worked out whole, in bands of rows (`parallel`: side by side; what an anchor gets
    /// doesn't depend on the window it is looked at in).
    pub fn new(world: &World, spec: &MoveSpec, parallel: bool) -> Footing {
        use rayon::prelude::*;
        const BAND: usize = 64;
        let (w, h) = (world.width as usize, world.height as usize);
        let mut open = vec![false; w * h];
        let band = |(i, band): (usize, &mut [bool])| {
            let z0 = (i * BAND) as i32;
            band.copy_from_slice(&world.passable_window(spec, (0, z0), (w as i32, z0 + (band.len() / w) as i32)));
        };
        if w > 0 && parallel {
            open.par_chunks_mut(BAND * w).enumerate().for_each(band);
        } else if w > 0 {
            open.chunks_mut(BAND * w).enumerate().for_each(band);
        }
        Footing { open, version: world.occupancy_version, closed_yards: world.closed_yards }
    }

    /// Brings it up to date with `world`: the anchors whose footprint covers a cell changed
    /// since are looked at again, as [`World::passable_window`] finds them (what it finds for an
    /// anchor doesn't depend on the window); all of them when the changes are many, the world
    /// no longer knows them all, or open yards changed meaning.
    pub fn update(&mut self, world: &World, spec: &MoveSpec, parallel: bool) {
        if self.open.len() != (world.width * world.height) as usize {
            *self = Footing::new(world, spec, parallel);
            return;
        }
        if self.version == world.occupancy_version && self.closed_yards == world.closed_yards {
            return;
        }
        let changes: Option<Vec<OccupancyChange>> = world.changes_since(self.version).filter(|_| self.closed_yards == world.closed_yards).map(|c| c.copied().collect());
        let Some(changes) = changes.filter(|c| c.len() <= FOOTING_CHANGES) else {
            *self = Footing::new(world, spec, parallel);
            return;
        };
        let (w, h) = (world.width as i32, world.height as i32);
        let (fx, fz) = (spec.footprint.0 as i32, spec.footprint.1 as i32);
        for c in changes {
            let (x0, z0) = ((c.from.0 + fx / 2 - fx + 1).clamp(0, w), (c.from.1 + fz / 2 - fz + 1).clamp(0, h));
            let (x1, z1) = ((c.to.0 + fx / 2).clamp(x0, w), (c.to.1 + fz / 2).clamp(z0, h));
            let ww = (x1 - x0) as usize;
            if ww == 0 {
                continue;
            }
            for (j, row) in world.passable_window(spec, (x0, z0), (x1, z1)).chunks_exact(ww).enumerate() {
                let at = (z0 as usize + j) * w as usize + x0 as usize;
                self.open[at..at + ww].copy_from_slice(row);
            }
        }
        self.version = world.occupancy_version;
    }
}

/// The map's cells. What never changes after the map is set up (the terrain, the regions
/// and passability computed from it) is shared between copies (`Arc`), so a copy of the
/// game (the battle highlights keep a few) costs little more than its buildings and units.
pub struct World {
    pub width: u32,
    pub height: u32,
    heights: Arc<Vec<u8>>,
    pub sea_level: Fx,
    /// A lava world (its OTA's `lavaworld`): its sea is lava, which nothing crosses or stands
    /// in, however shallow, as in TA: no unit walks, hovers or sails on it, no aircraft lands on
    /// it, and nothing is built in it ([`World::in_lava`]). Set before the movement types are
    /// prepared (`World::prepare_all`).
    pub lava: bool,
    /// Factories' open yards (TA's `YardMap` `c`, open while they build) are their products' way
    /// out and nobody else's (`World::reserved`): under the rule "modern movement"
    /// (`Sim::group_formations`, copied here as each tick starts). With TA's movement an open
    /// yard is open ground, as in TA.
    pub closed_yards: bool,
    void: Arc<Vec<bool>>,
    /// Per-cell slope: max minus min of the cell's four corner heights.
    slope: Arc<Vec<u8>>,
    /// Per-cell extractable metal value.
    pub metal: Arc<Vec<u32>>,
    /// The map's plain ground metal (`SurfaceMetal`); richer cells are deposits.
    pub surface_metal: u32,
    occupancy: Vec<Occupant>,
    /// Building cells reserved for construction even while a factory yard is open.
    reservations: Vec<Option<u32>>,
    /// Cells over a geothermal vent.
    geo: Arc<Vec<bool>>,
    /// Incremented whenever buildings or blocking features change (path cache key).
    pub occupancy_version: u64,
    /// Incremented only when cells become blocked. Routes planned before stay valid when
    /// cells merely open up (a destroyed building, a reclaimed rock), so shared paths and
    /// flow fields key on this.
    pub blocking_version: u64,
    /// The latest changes to the occupants, oldest first (at most [`CHANGES_KEPT`]): what a
    /// shared route's distance field catches up on (`FlowField::repair`).
    changes: std::collections::VecDeque<OccupancyChange>,
    /// Cell passability bitmaps keyed by terrain constraints.
    terrain_ok: FxHashMap<TerrainKey, Arc<Vec<u64>>>,
    /// The slopes the movement types cross under water, of those whose limit there is another
    /// than on land (`MaxWaterSlope`: [`World::set_water_slope`]).
    water_slopes: FxHashMap<MoveSpec, i32>,
    /// Connected regions of anchor cells per movement spec (0 = impassable), computed on
    /// static terrain. Lets path requests to unreachable goals resolve instantly.
    components: FxHashMap<MoveSpec, Arc<Vec<Region>>>,
    /// Footprint-expanded terrain passability per spec (bit per anchor cell), so a path
    /// step costs one bit test plus the dynamic occupancy check.
    anchor_ok: FxHashMap<MoveSpec, Arc<Vec<u64>>>,
    /// Its own number, which no other world has, and a new one each time it is made a copy of another
    /// ([`copy_number`]); and the number of the world it was last made a copy of, with the version of
    /// the occupants then: at that version the two were the same. (No part of the battle's state.)
    number: u64,
    copy_of: Option<(u64, u64)>,
}

/// The number of a world just made, or just made a copy of another (`World::number`).
fn copy_number() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Clone for World {
    fn clone(&self) -> World {
        World {
            width: self.width,
            height: self.height,
            heights: self.heights.clone(),
            sea_level: self.sea_level,
            lava: self.lava,
            closed_yards: self.closed_yards,
            void: self.void.clone(),
            slope: self.slope.clone(),
            metal: self.metal.clone(),
            surface_metal: self.surface_metal,
            occupancy: self.occupancy.clone(),
            reservations: self.reservations.clone(),
            geo: self.geo.clone(),
            occupancy_version: self.occupancy_version,
            blocking_version: self.blocking_version,
            changes: self.changes.clone(),
            terrain_ok: self.terrain_ok.clone(),
            water_slopes: self.water_slopes.clone(),
            components: self.components.clone(),
            anchor_ok: self.anchor_ok.clone(),
            number: copy_number(),
            copy_of: Some((self.number, self.occupancy_version)),
        }
    }

    /// Over an older copy, in its memory. Of the occupants, a cell each over the whole map, only those
    /// changed in either of the two since they were the same are copied, when one was last made a copy
    /// of the other: the battle's next tick is stepped on a copy, tick after tick (the game's
    /// `game/next_tick.rs`), and few cells change in one.
    fn clone_from(&mut self, from: &World) {
        // (Taken apart whole: a field added to the world has to be dealt with here.)
        let World {
            width, height, heights, sea_level, lava, closed_yards, void, slope, metal, surface_metal, occupancy, reservations, geo,
            occupancy_version, blocking_version, changes, terrain_ok, water_slopes, components, anchor_ok, number, copy_of: _,
        } = from;
        if let Some(changed) = self.apart(from) {
            let (across, down) = (*width as i32, *height as i32);
            for c in changed {
                let (x0, x1) = (c.from.0.clamp(0, across), c.to.0.clamp(0, across));
                for z in c.from.1.clamp(0, down)..c.to.1.clamp(0, down) {
                    let row = self.idx(x0, z)..self.idx(x0, z) + (x1 - x0).max(0) as usize;
                    self.occupancy[row.clone()].copy_from_slice(&occupancy[row.clone()]);
                    self.reservations[row.clone()].copy_from_slice(&reservations[row]);
                }
            }
            debug_assert!(self.occupancy == *occupancy && self.reservations == *reservations, "a cell changed and not noted (World::note_change)");
        } else {
            self.occupancy.clone_from(occupancy);
            self.reservations.clone_from(reservations);
        }
        (self.width, self.height, self.sea_level, self.lava, self.closed_yards) = (*width, *height, *sea_level, *lava, *closed_yards);
        (self.surface_metal, self.occupancy_version, self.blocking_version) = (*surface_metal, *occupancy_version, *blocking_version);
        self.heights.clone_from(heights);
        self.void.clone_from(void);
        self.slope.clone_from(slope);
        self.metal.clone_from(metal);
        self.geo.clone_from(geo);
        self.changes.clone_from(changes);
        self.terrain_ok.clone_from(terrain_ok);
        self.water_slopes.clone_from(water_slopes);
        self.components.clone_from(components);
        self.anchor_ok.clone_from(anchor_ok);
        (self.number, self.copy_of) = (copy_number(), Some((*number, *occupancy_version)));
    }
}

impl World {
    pub fn new(map: &TntMap) -> World {
        let (w, h) = (map.width, map.height);
        let heights = map.heights.clone();
        let void: Vec<bool> = map.features.iter().map(|&f| f == FEATURE_VOID).collect();
        let cells = w as usize * h as usize;
        let mut slope = vec![0u8; cells];
        let hv = |x: u32, z: u32| heights[z.min(h - 1) as usize * w as usize + x.min(w - 1) as usize];
        for z in 0..h {
            for x in 0..w {
                let c = [hv(x, z), hv(x + 1, z), hv(x, z + 1), hv(x + 1, z + 1)];
                // A cliff the map marks (one converted from another game, its heights pressed
                // into TA's) is as steep as a slope can be: nothing that minds slopes crosses
                // it or builds on it.
                slope[z as usize * w as usize + x as usize] =
                    if map.flags_at(x, z) & ta_formats::tnt::CELL_CLIFF != 0 { u8::MAX } else { c.iter().max().unwrap() - c.iter().min().unwrap() };
            }
        }
        World {
            width: w,
            height: h,
            heights: Arc::new(heights),
            sea_level: Fx::from_int(map.sea_level as i64),
            lava: false,
            closed_yards: false,
            void: Arc::new(void),
            slope: Arc::new(slope),
            metal: Arc::new(vec![0; cells]),
            surface_metal: 0,
            occupancy: vec![Occupant::Free; cells],
            reservations: vec![None; cells],
            geo: Arc::new(vec![false; cells]),
            occupancy_version: 0,
            blocking_version: 0,
            changes: Default::default(),
            terrain_ok: FxHashMap::default(),
            water_slopes: FxHashMap::default(),
            components: FxHashMap::default(),
            anchor_ok: FxHashMap::default(),
            number: copy_number(),
            copy_of: None,
        }
    }

    pub fn size_px(&self) -> (Fx, Fx) {
        ta_ai_api::world::size_px(self.width, self.height)
    }

    #[inline]
    pub fn in_bounds(&self, cx: i32, cz: i32) -> bool {
        cx >= 0 && cz >= 0 && (cx as u32) < self.width && (cz as u32) < self.height
    }

    #[inline]
    fn idx(&self, cx: i32, cz: i32) -> usize {
        cz as usize * self.width as usize + cx as usize
    }

    #[inline]
    pub fn cell_of(pos: FxVec3) -> (i32, i32) {
        ta_ai_api::world::cell_of(pos)
    }

    /// Height of the grid vertex (cx, cz), clamped to the map (matches the render mesh).
    #[inline]
    pub fn vertex_height(&self, cx: i32, cz: i32) -> Fx {
        let x = cx.clamp(0, self.width as i32 - 1);
        let z = cz.clamp(0, self.height as i32 - 1);
        Fx::from_int(self.heights[self.idx(x, z)] as i64)
    }

    /// The highest ground under a footprint (its cells' corners). Buildings sit there: TA drew
    /// them over a flat picture of the map, so their pads never met the ground; on the 3D
    /// ground any bump under a flat pad would poke through it.
    pub fn footprint_top(&self, origin: (i32, i32), fp: (u32, u32)) -> Fx {
        let mut top = self.vertex_height(origin.0, origin.1);
        for z in origin.1..=origin.1 + fp.1 as i32 {
            for x in origin.0..=origin.0 + fp.0 as i32 {
                top = top.max(self.vertex_height(x, z));
            }
        }
        top
    }

    /// Where an aircraft of kind `l` may set down with its footprint about `pos` (flight and the
    /// crowd's separation of landed aircraft ask, and a scenario parking its aircraft at the
    /// start): the height it rests at, its footprint's highest point, or `None`. Its cells must
    /// be on the map, ground (not a space map's void) and free of buildings and features. Under it
    /// the ground must be dry, or for a seaplane water no deeper than it takes (it rests on the
    /// surface), varying by no more than [`Landing::rise`] and with no cell steeper than its
    /// `MaxSlope`; and round it, as far as its model reaches, no ground may stand more than that
    /// over where it rests: its wings, nose and tail would cut into the hillside, or the foot of
    /// the cliff, beside a flat place.
    pub fn air_landing_height(&self, pos: FxVec3, l: &Landing) -> Option<Fx> {
        let fp = l.footprint;
        let (x0, z0) = Self::footprint_origin(Self::pos_to_anchor(pos, fp), fp);
        let (x1, z1) = (x0 + fp.0 as i32, z0 + fp.1 as i32);
        for z in z0..z1 {
            for x in x0..x1 {
                if !self.in_bounds(x, z) || self.void[self.idx(x, z)] || self.occupancy[self.idx(x, z)] != Occupant::Free {
                    return None;
                }
            }
        }
        let sea = self.sea_level.to_int();
        // What it rests on at a corner: the ground, or a seaplane's water.
        let surface = |x: i32, z: i32| {
            let h = self.vertex_height(x, z).to_int();
            if self.in_lava((sea - h) as i32) { return None; }
            if h >= sea { Some(h) } else { l.water.filter(|&deep| sea - h <= deep).map(|_| sea) }
        };
        let (mut top, mut low) = (i64::MIN, i64::MAX);
        for z in z0..=z1 {
            for x in x0..=x1 {
                let s = surface(x, z)?;
                top = top.max(s);
                low = low.min(s);
            }
        }
        let rise = l.rise();
        if top - low > rise {
            return None;
        }
        // (A cell can be steeper than the whole only for a kind whose own limit is stricter.)
        if l.max_slope < rise {
            for z in z0..z1 {
                for x in x0..x1 {
                    let c = [surface(x, z)?, surface(x + 1, z)?, surface(x, z + 1)?, surface(x + 1, z + 1)?];
                    if c.iter().max()? - c.iter().min()? > l.max_slope {
                        return None;
                    }
                }
            }
        }
        // Under its wings, nose and tail (the corners within its reach of its middle, and half a
        // cell more: the ground between them is drawn from them).
        let (mx, mz) = (x0 as i64 * CELL + fp.0 as i64 * CELL / 2, z0 as i64 * CELL + fp.1 as i64 * CELL / 2);
        let near = l.reach + CELL / 2;
        let beyond = |side: u32| ((l.reach - side as i64 * CELL / 2).max(0) + CELL - 1) / CELL;
        let (bx, bz) = (beyond(fp.0) as i32, beyond(fp.1) as i32);
        for z in z0 - bz..=z1 + bz {
            for x in x0 - bx..=x1 + bx {
                let (dx, dz) = (x as i64 * CELL - mx, z as i64 * CELL - mz);
                if (x0..=x1).contains(&x) && (z0..=z1).contains(&z) || dx * dx + dz * dz > near * near {
                    continue;
                }
                if self.vertex_height(x, z).to_int() > top + rise {
                    return None;
                }
            }
        }
        Some(Fx::from_int(top))
    }

    /// Ground height at a world position, interpolated on the same triangles the renderer
    /// draws (quads split along the (0,0)-(1,1) diagonal).
    pub fn height_at(&self, x: Fx, z: Fx) -> Fx {
        let cx = (x.0 >> 20) as i32;
        let cz = (z.0 >> 20) as i32;
        let tx = Fx((x.0 & 0xF_FFFF) >> 4);
        let tz = Fx((z.0 & 0xF_FFFF) >> 4);
        let h00 = self.vertex_height(cx, cz);
        let h11 = self.vertex_height(cx + 1, cz + 1);
        if tx >= tz {
            let h10 = self.vertex_height(cx + 1, cz);
            h00 + (h10 - h00) * tx + (h11 - h10) * tz
        } else {
            let h01 = self.vertex_height(cx, cz + 1);
            h00 + (h11 - h01) * tx + (h01 - h00) * tz
        }
    }

    /// Whether the straight line from `from` to `to` passes over the ground all the way: hills and
    /// ridges between them are in the way; water, and what stands on the ground, are not. (The
    /// ground is read every half cell along it, between its ends, as [`World::height_at`] has it.)
    pub fn line_over_ground(&self, from: FxVec3, to: FxVec3) -> bool {
        let d = to - from;
        let steps = d.length_xz().0 / (Fx::from_int(CELL).0 / 2) + 1;
        (1..steps).all(|i| {
            let (x, z) = (Fx(from.x.0 + d.x.0 * i / steps), Fx(from.z.0 + d.z.0 * i / steps));
            self.height_at(x, z) <= Fx(from.y.0 + d.y.0 * i / steps)
        })
    }

    /// Water depth at a position (positive under water).
    pub fn depth_at(&self, x: Fx, z: Fx) -> Fx {
        self.sea_level - self.height_at(x, z)
    }

    /// Whether a place lies in the sea: under its level, or in lava at it already ([`World::in_lava`]).
    pub fn in_sea(&self, x: Fx, z: Fx) -> bool {
        let depth = self.depth_at(x, z);
        depth > Fx::ZERO || depth == Fx::ZERO && self.in_lava(0)
    }

    pub fn cell_depth(&self, cx: i32, cz: i32) -> i32 {
        (self.sea_level.to_int() - self.vertex_height(cx, cz).to_int()) as i32
    }

    pub fn slope(&self, cx: i32, cz: i32) -> u8 {
        if self.in_bounds(cx, cz) { self.slope[self.idx(cx, cz)] } else { 255 }
    }

    pub fn is_void(&self, cx: i32, cz: i32) -> bool {
        !self.in_bounds(cx, cz) || self.void[self.idx(cx, cz)]
    }

    /// Whether ground `depth` under the level of its sea is in a lava world's lava: at the level itself it is already. TA's
    /// maps have lakes of it lying there in whole or in part, painted as one with what is deeper (Spire Sports', Capture Hanan
    /// Base's), and units drove across those as over dry ground.
    fn in_lava(&self, depth: i32) -> bool {
        self.lava && depth >= 0 && self.sea_level > Fx::ZERO
    }

    fn cell_terrain_ok(&self, spec: &MoveSpec, cx: i32, cz: i32) -> bool {
        if self.is_void(cx, cz) {
            return false;
        }
        let depth = self.cell_depth(cx, cz);
        if depth < spec.min_depth || depth > spec.max_depth || self.in_lava(depth) {
            return false;
        }
        // Hovercraft ignore slope on water; everything else is limited on land and seabed.
        let max_slope = if depth > 0 { self.water_slope(spec) } else { spec.max_slope };
        (spec.hover && depth > 0) || spec.min_depth > 0 || self.slope(cx, cz) as i32 <= max_slope
    }

    /// The steepest sea bed a movement type crosses: its movement class's `MaxWaterSlope`, or,
    /// with none, what it crosses on land.
    fn water_slope(&self, spec: &MoveSpec) -> i32 {
        self.water_slopes.get(spec).copied().unwrap_or(spec.max_slope)
    }

    /// Sets a movement type's [`World::water_slope`], before it is prepared ([`World::prepare`]).
    /// (Kept here and not in `MoveSpec`, whose fields are in the computer players' contract: of two
    /// movement classes alike in all but this, both take the lower.)
    pub fn set_water_slope(&mut self, spec: &MoveSpec, max_slope: i32) {
        let slope = self.water_slopes.get(spec).map_or(max_slope, |&s| s.min(max_slope));
        self.water_slopes.insert(*spec, slope);
    }

    fn terrain_key(&self, spec: &MoveSpec) -> TerrainKey {
        (spec.max_slope, self.water_slope(spec), spec.max_depth, spec.min_depth, spec.hover)
    }

    /// Precomputes terrain passability and connected regions for a movement spec.
    pub fn prepare(&mut self, spec: &MoveSpec) {
        self.prepare_all(std::slice::from_ref(spec));
    }

    /// [`World::prepare`] for many specs at once, on all cores (every spec's regions are
    /// independent of the others'; the results are the same as preparing them one by one).
    pub fn prepare_all(&mut self, specs: &[MoveSpec]) {
        use rayon::prelude::*;
        let mut terrain: Vec<MoveSpec> = Vec::new();
        for s in specs {
            if !self.terrain_ok.contains_key(&self.terrain_key(s)) && !terrain.iter().any(|t| self.terrain_key(t) == self.terrain_key(s)) {
                terrain.push(*s);
            }
        }
        let bits: Vec<_> = terrain.par_iter().map(|s| (self.terrain_key(s), Arc::new(self.terrain_bits(s)))).collect();
        self.terrain_ok.extend(bits);
        let mut todo: Vec<MoveSpec> = Vec::new();
        for s in specs {
            if !self.components.contains_key(s) && !todo.contains(s) {
                todo.push(*s);
            }
        }
        let regions: Vec<_> = todo.par_iter().map(|s| (*s, self.regions(s))).collect();
        for (s, (comp, anchor_bits)) in regions {
            self.anchor_ok.insert(s, Arc::new(anchor_bits));
            self.components.insert(s, Arc::new(comp));
        }
    }

    /// Anchor cells whose whole footprint is terrain-passable for `spec` (row by row), the map's
    /// outside unsuitable: from the runs of suitable cells along each row, then of anchors
    /// suitable in their rows down each column.
    fn terrain_open(&self, spec: &MoveSpec) -> Vec<bool> {
        let (w, h) = (self.width as usize, self.height as usize);
        let Some(bits) = self.terrain_ok.get(&self.terrain_key(spec)) else { return vec![false; w * h] };
        let (fx, fz) = (spec.footprint.0 as usize, spec.footprint.1 as usize);
        // (A footprint no rows deep stands anywhere; none wide, anywhere its rows reach.)
        if fz == 0 {
            return vec![true; w * h];
        }
        let good = |i: usize| bits[i >> 6] >> (i & 63) & 1 != 0;
        let mut open = vec![false; w * h];
        // Each anchor's footprint suitable in this row (the row's suitable cells running on for
        // its width), and suitable in the rows down to this one (running on for its depth).
        let mut row = vec![fx == 0; w];
        let mut down = vec![0u32; w];
        for r in 0..h {
            if fx > 0 {
                row.fill(false);
                let mut run = 0;
                for c in 0..w {
                    run = if good(r * w + c) { run + 1 } else { 0 };
                    // (The footprint ending at column `c`: its anchor `fx / 2` from its start.)
                    if run >= fx {
                        row[c + 1 - fx + fx / 2] = true;
                    }
                }
            }
            for (down, &ok) in down.iter_mut().zip(&row) {
                *down = if ok { *down + 1 } else { 0 };
            }
            // (The footprint ending at row `r`.)
            if r + 1 >= fz {
                let z = r + 1 - fz + fz / 2;
                for (open, &down) in open[z * w..(z + 1) * w].iter_mut().zip(&down) {
                    *open = down as usize >= fz;
                }
            }
        }
        open
    }

    /// Connected regions of anchor cells (8-connected, no corner cutting, like the
    /// pathfinder), and the bitmap of cells in any region.
    fn regions(&self, spec: &MoveSpec) -> (Vec<Region>, Vec<u64>) {
        let open = self.terrain_open(spec);
        let comp = label_regions(&open, self.width as usize);
        let mut bits = vec![0u64; comp.len().div_ceil(64)];
        for (i, &c) in comp.iter().enumerate() {
            if c != 0 {
                bits[i >> 6] |= 1 << (i & 63);
            }
        }
        (comp, bits)
    }

    /// How many anchor cells each region of a spec has, by region id (`[0]`: those it cannot
    /// stand on); none for a spec without regions.
    pub fn region_sizes(&self, spec: &MoveSpec) -> Vec<usize> {
        let Some(comp) = self.components.get(spec) else { return Vec::new() };
        let mut sizes = vec![0; comp.iter().copied().max().unwrap_or(0) as usize + 1];
        for &region in comp.iter() {
            sizes[region as usize] += 1;
        }
        sizes
    }

    /// Region id of an anchor cell for a spec (0 = impassable or unknown).
    pub fn component(&self, spec: &MoveSpec, anchor: (i32, i32)) -> Region {
        if !self.in_bounds(anchor.0, anchor.1) {
            return 0;
        }
        self.components.get(spec).map_or(0, |c| c[self.idx(anchor.0, anchor.1)])
    }

    /// Row `z` of `spec`'s regions: [`World::component`] of each cell of the row, west to east;
    /// none for a row off the map, or a spec whose regions are not made. (A computer player made
    /// as a mod keeps them: they never change once made.)
    pub fn component_row(&self, spec: &MoveSpec, z: i32) -> Option<&[Region]> {
        if z < 0 || z as u32 >= self.height {
            return None;
        }
        let width = self.width as usize;
        let start = z as usize * width;
        self.components.get(spec)?.get(start..start + width)
    }

    /// Every anchor cell's region for a spec, row by row (as [`World::component`] gives them one
    /// at a time), when they have been worked out for it.
    pub(crate) fn components_of(&self, spec: &MoveSpec) -> Option<&[Region]> {
        self.components.get(spec).map(|c| &c[..])
    }

    /// Whether a cell of `region` lies within `slack` cells (Chebyshev) of `anchor`: the anchor
    /// first, then ring by ring ([`ring`]: `(2 slack + 1)²` cells looked at, at most), no farther than
    /// the map's farthest edge.
    pub fn region_within(&self, spec: &MoveSpec, region: Region, anchor: (i32, i32), slack: i32) -> bool {
        let Some(comp) = self.components.get(spec) else { return false };
        let at = |c: (i32, i32)| self.in_bounds(c.0, c.1) && comp[self.idx(c.0, c.1)] == region;
        let (w, h) = (self.width as i32, self.height as i32);
        let farthest = anchor.0.max(w - 1 - anchor.0).max(anchor.1).max(h - 1 - anchor.1);
        (0..=slack.min(farthest)).any(|r| ring(anchor, r).any(at))
    }

    /// Nearest anchor cell to `goal` inside region `region` (spiral search).
    pub fn nearest_in_component(&self, spec: &MoveSpec, region: Region, goal: (i32, i32), max_radius: i32) -> Option<(i32, i32)> {
        let comp = self.components.get(spec)?;
        for r in 0..=max_radius {
            let mut best: Option<(i32, (i32, i32))> = None;
            for c in ring(goal, r) {
                if self.in_bounds(c.0, c.1) && comp[self.idx(c.0, c.1)] == region {
                    let (dx, dz) = (c.0 - goal.0, c.1 - goal.1);
                    let d = dx * dx + dz * dz;
                    if best.is_none_or(|(bd, bc)| d < bd || d == bd && c < bc) {
                        best = Some((d, c));
                    }
                }
            }
            if let Some((_, c)) = best {
                return Some(c);
            }
        }
        None
    }

    #[cfg(test)]
    fn prepare_terrain(&mut self, spec: &MoveSpec) {
        let key = self.terrain_key(spec);
        if !self.terrain_ok.contains_key(&key) {
            let bits = self.terrain_bits(spec);
            self.terrain_ok.insert(key, Arc::new(bits));
        }
    }

    /// Cells whose terrain (depth, slope, void) suits a spec.
    fn terrain_bits(&self, spec: &MoveSpec) -> Vec<u64> {
        let n = self.width as usize * self.height as usize;
        let mut bits = vec![0u64; n.div_ceil(64)];
        for cz in 0..self.height as i32 {
            for cx in 0..self.width as i32 {
                if self.cell_terrain_ok(spec, cx, cz) {
                    let i = self.idx(cx, cz);
                    bits[i >> 6] |= 1 << (i & 63);
                }
            }
        }
        bits
    }

    #[inline]
    fn terrain_bit(&self, bits: &[u64], cx: i32, cz: i32) -> bool {
        self.in_bounds(cx, cz) && {
            let i = self.idx(cx, cz);
            bits[i >> 6] & (1 << (i & 63)) != 0
        }
    }

    /// Top-left cell of a footprint centred at an anchor cell.
    #[inline]
    pub fn footprint_origin(anchor: (i32, i32), fp: (u32, u32)) -> (i32, i32) {
        ta_ai_api::world::footprint_origin(anchor, fp)
    }

    /// Can a unit of this spec stand with its footprint anchored at `anchor`?
    /// `ignore` excludes one building (the unit itself / its factory).
    pub fn passable(&self, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool {
        self.passable_with(self.anchor_ok.get(spec).map(|b| &b[..]), spec, anchor, ignore)
    }

    /// Check each anchor crossed by a physical step, in exact boundary order.
    /// Simultaneous diagonal crossings need an open orthogonal side, as sliding
    /// routes do. A unit escaping occupancy may cross its original obstacles,
    /// but never new obstacles, invalid terrain or map bounds.
    pub(crate) fn ground_segment_open(&self, spec: &MoveSpec, from: FxVec3, to: FxVec3, ignore: Option<u32>, escaping: bool) -> bool {
        let start = Self::pos_to_anchor(from, spec.footprint);
        let mut obstacles = Vec::new();
        if escaping {
            let (x0, z0) = Self::footprint_origin(start, spec.footprint);
            for z in z0..z0 + spec.footprint.1 as i32 { for x in x0..x0 + spec.footprint.0 as i32 {
                let who = self.occupant(x, z);
                if self.in_bounds(x, z) && who != Occupant::Free && !obstacles.contains(&who) { obstacles.push(who); }
            } }
        }
        let open = |c| {
            if self.passable(spec, c, ignore) { return true; }
            if !escaping || !self.terrain_passable(spec, c) { return false; }
            let (x0, z0) = Self::footprint_origin(c, spec.footprint);
            (z0..z0 + spec.footprint.1 as i32).all(|z| (x0..x0 + spec.footprint.0 as i32).all(|x| {
                let who = self.occupant(x, z);
                who == Occupant::Free || matches!(who, Occupant::Unit(id) if Some(id) == ignore) || obstacles.contains(&who)
            }))
        };
        let end = Self::pos_to_anchor(to, spec.footprint);
        if !open(end) { return false; }
        if start == end { return true; }
        let (dx, dz) = (to.x.0 as i128 - from.x.0 as i128, to.z.0 as i128 - from.z.0 as i128);
        let (sx, sz) = (dx.signum() as i32, dz.signum() as i32);
        let cell_raw = CELL as i128 * Fx::ONE.0 as i128;
        // pos_to_anchor rounds before dividing: its cell boundary is half a pixel
        // before the footprint's grid line. Compare crossing times as fractions,
        // without division or floating point (including negative-direction steps).
        let boundary = |anchor: i32, fp: u32, step: i32| {
            (anchor as i128 - fp as i128 / 2 + i128::from(step > 0)) * cell_raw
                + fp as i128 * cell_raw / 2 - Fx::ONE.0 as i128 / 2
        };
        let mut nx = (boundary(start.0, spec.footprint.0, sx) - from.x.0 as i128).abs();
        let mut nz = (boundary(start.1, spec.footprint.1, sz) - from.z.0 as i128).abs();
        let mut at = start;
        while at != end {
            let tx = if at.0 == end.0 { i128::MAX } else { nx * dz.abs() };
            let tz = if at.1 == end.1 { i128::MAX } else { nz * dx.abs() };
            let (cross_x, cross_z) = (tx <= tz, tz <= tx);
            if cross_x && cross_z && !open((at.0 + sx, at.1)) && !open((at.0, at.1 + sz)) { return false; }
            if cross_x { at.0 += sx; nx += cell_raw; }
            if cross_z { at.1 += sz; nz += cell_raw; }
            if !open(at) { return false; }
        }
        true
    }

    /// [`World::passable`] for many cells of one movement class (a search's): its tables
    /// looked up once.
    pub(crate) fn passable_for<'a>(&'a self, spec: &'a MoveSpec) -> impl Fn((i32, i32), Option<u32>) -> bool + 'a {
        let bits = self.anchor_ok.get(spec).map(|b| &b[..]);
        move |anchor, ignore| self.passable_with(bits, spec, anchor, ignore)
    }

    #[inline]
    fn passable_with(&self, bits: Option<&[u64]>, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool {
        if let Some(bits) = bits {
            if !self.terrain_bit(bits, anchor.0, anchor.1) {
                return false;
            }
        } else if !self.terrain_passable(spec, anchor) {
            return false;
        }
        let (x0, z0) = Self::footprint_origin(anchor, spec.footprint);
        for z in z0..z0 + spec.footprint.1 as i32 {
            for x in x0..x0 + spec.footprint.0 as i32 {
                let i = self.idx(x, z);
                match self.occupancy[i] {
                    // (Under modern movement a factory's yard, open, is its products' way out and
                    // nobody else's: see `World::reserved`.)
                    Occupant::Free if self.closed_yards && self.reservations[i].is_some_and(|r| Some(r) != ignore) => return false,
                    Occupant::Free => {}
                    Occupant::Unit(u) if Some(u) == ignore => {}
                    _ => return false,
                }
            }
        }
        true
    }

    /// Whether a cell is a building's, though nothing stands on it now: a factory's yard while it
    /// is open (TA's `YardMap` `c`). Under modern movement (`World::closed_yards`) no unit goes
    /// through it but those the factory makes, on their way out (the factory `ignore`d): others
    /// went through an open K-Bot lab or vehicle plant as over open ground, and stood in its way,
    /// as they still do with TA's movement.
    pub fn reserved(&self, cx: i32, cz: i32) -> bool {
        self.in_bounds(cx, cz) && self.reservations[self.idx(cx, cz)].is_some()
    }

    /// `passable(spec, c, None)` for every anchor cell, row by row — the same answers at a
    /// fraction of the cost of asking cell by cell (flow fields need the whole map). The
    /// footprint test becomes two sliding-window sums over the occupied cells.
    pub fn passable_all(&self, spec: &MoveSpec) -> Vec<bool> {
        self.passable_window(spec, (0, 0), (self.width as i32, self.height as i32))
    }

    /// [`World::passable_all`] for the anchor cells of a window of the map, from `from` up to
    /// (not including) `to`, row by row; the sums cover the window and the footprints' reach
    /// around it.
    pub fn passable_window(&self, spec: &MoveSpec, from: (i32, i32), to: (i32, i32)) -> Vec<bool> {
        let (w, h) = (self.width as i32, self.height as i32);
        let (fx, fz) = (spec.footprint.0 as i32, spec.footprint.1 as i32);
        let (x0, z0) = (from.0.clamp(0, w), from.1.clamp(0, h));
        let (x1, z1) = (to.0.clamp(x0, w), to.1.clamp(z0, h));
        let (ww, wh) = ((x1 - x0) as usize, (z1 - z0) as usize);
        let mut open = vec![false; ww * wh];
        if ww == 0 || wh == 0 {
            return open;
        }
        // The columns and rows the window's footprints reach.
        let (cx0, rz0) = ((x0 - fx / 2).max(0), (z0 - fz / 2).max(0));
        let cx1 = (x1 - 1 - fx / 2 + fx).min(w).max(cx0);
        let rz1 = (z1 - 1 - fz / 2 + fz).min(h).max(rz0);
        let cols = (cx1 - cx0) as usize;
        // Each anchor's footprint columns, as a span of a row's running count of occupied cells.
        let spans: Vec<(usize, usize)> = (x0..x1)
            .map(|x| {
                let s = x - fx / 2;
                ((s.clamp(cx0, cx1) - cx0) as usize, ((s + fx).clamp(cx0, cx1) - cx0) as usize)
            })
            .collect();
        // The occupied cells under each anchor's footprint, counted as the footprint slides down
        // the window: a row's counts (`hits`, kept in a ring of the rows the footprint covers)
        // are added as it reaches the row and taken away as it leaves.
        let ring_rows = fz.max(0) as usize + 1;
        let mut hits = vec![0u32; ring_rows * ww];
        let mut under = vec![0u32; ww];
        let mut prefix = vec![0u32; cols + 1];
        let (mut added, mut taken) = (0usize, 0usize);
        let anchor_bits = self.anchor_ok.get(spec);
        for (j, z) in (z0..z1).enumerate() {
            let s = z - fz / 2;
            let (a, b) = ((s.clamp(rz0, rz1) - rz0) as usize, ((s + fz).clamp(rz0, rz1) - rz0) as usize);
            while taken < a {
                let row = &hits[(taken % ring_rows) * ww..][..ww];
                for (n, &k) in under.iter_mut().zip(row) {
                    *n -= k;
                }
                taken += 1;
            }
            while added < b {
                let line = (rz0 as usize + added) * w as usize + cx0 as usize;
                for i in 0..cols {
                    prefix[i + 1] = prefix[i] + (self.occupancy[line + i] != Occupant::Free || self.closed_yards && self.reservations[line + i].is_some()) as u32;
                }
                let row = &mut hits[(added % ring_rows) * ww..][..ww];
                for ((k, n), &(a, b)) in row.iter_mut().zip(under.iter_mut()).zip(&spans) {
                    *k = prefix[b] - prefix[a];
                    *n += *k;
                }
                added += 1;
            }
            let line = z as usize * w as usize + x0 as usize;
            for (k, (open, &n)) in open[j * ww..][..ww].iter_mut().zip(&under).enumerate() {
                let terrain = match anchor_bits {
                    Some(bits) => {
                        let i = line + k;
                        bits[i >> 6] & (1 << (i & 63)) != 0
                    }
                    None => self.terrain_passable(spec, (x0 + k as i32, z)),
                };
                // Terrain-passable anchors have their whole footprint on the map, so the
                // clamped spans above are exact for them.
                *open = terrain && n == 0;
            }
        }
        open
    }

    /// Terrain-only passability (ignores buildings), used to decide whether a goal is
    /// reachable at all.
    pub fn terrain_passable(&self, spec: &MoveSpec, anchor: (i32, i32)) -> bool {
        let Some(bits) = self.terrain_ok.get(&self.terrain_key(spec)) else { return false };
        let (x0, z0) = Self::footprint_origin(anchor, spec.footprint);
        (z0..z0 + spec.footprint.1 as i32).all(|z| (x0..x0 + spec.footprint.0 as i32).all(|x| self.terrain_bit(bits, x, z)))
    }

    pub fn occupant(&self, cx: i32, cz: i32) -> Occupant {
        if self.in_bounds(cx, cz) { self.occupancy[self.idx(cx, cz)] } else { Occupant::Unit(u32::MAX) }
    }

    /// The building whose footprint holds the cell, if any (its unit slot): the one it is
    /// reserved for, or that blocks it.
    pub fn building_at(&self, cx: i32, cz: i32) -> Option<u32> {
        if !self.in_bounds(cx, cz) {
            return None;
        }
        let i = self.idx(cx, cz);
        self.reservations[i].or(match self.occupancy[i] {
            Occupant::Unit(slot) => Some(slot),
            _ => None,
        })
    }

    /// Notes a change to the occupants of a footprint (see [`World::changes_since`]).
    fn note_change(&mut self, origin: (i32, i32), fp: (u32, u32)) {
        if self.changes.len() >= CHANGES_KEPT {
            self.changes.pop_front();
        }
        self.changes.push_back(OccupancyChange { version: self.occupancy_version, from: origin, to: (origin.0 + fp.0 as i32, origin.1 + fp.1 as i32) });
    }

    /// The changes to the occupants after `version` (oldest first), or None when they are no
    /// longer all known.
    pub fn changes_since(&self, version: u64) -> Option<impl Iterator<Item = &OccupancyChange>> {
        let first = self.changes.front().map_or(self.occupancy_version + 1, |c| c.version);
        if version + 1 < first {
            return None;
        }
        // (Every change made a version of its own, one after another.)
        let skip = (version + 1 - first) as usize;
        Some(self.changes.iter().skip(skip))
    }

    /// Where the occupants of this world and `other`'s can differ: the footprints changed in either
    /// since they were the same, when one was last made a copy of the other. None: anywhere.
    fn apart(&self, other: &World) -> Option<Vec<OccupancyChange>> {
        let (_, same) = self.copy_of.filter(|c| c.0 == other.number).or(other.copy_of.filter(|c| c.0 == self.number))?;
        Some(self.changes_since(same)?.chain(other.changes_since(same)?).copied().collect())
    }

    /// Forgets the changes made so far (a new world's buildings and features are where it
    /// starts from).
    pub fn forget_changes(&mut self) {
        self.changes.clear();
    }

    /// Marks a building's blocking cells.
    pub fn occupy(&mut self, who: Occupant, origin: (i32, i32), fp: (u32, u32), blocking: &[bool]) {
        self.occupancy_version += 1;
        self.blocking_version += 1;
        self.note_change(origin, fp);
        for dz in 0..fp.1 as i32 {
            for dx in 0..fp.0 as i32 {
                let (x, z) = (origin.0 + dx, origin.1 + dz);
                let solid = blocking.get((dz as u32 * fp.0 + dx as u32) as usize).copied().unwrap_or(true);
                if solid && self.in_bounds(x, z) {
                    let i = self.idx(x, z);
                    // Features/wrecks must not overwrite a live building's occupancy or reservation,
                    // or reclaiming the wreck later punches a passable hole in the building.
                    if matches!(who, Occupant::Feature(_)) && (matches!(self.occupancy[i], Occupant::Unit(_)) || self.reservations[i].is_some()) {
                        continue;
                    }
                    self.occupancy[i] = who;
                }
            }
        }
    }

    /// Apply a building's yard state without giving up its construction reservation.
    pub(crate) fn occupy_yard(&mut self, slot: u32, origin: (i32, i32), fp: (u32, u32), closed: &[bool], open: &[bool], opened: bool) {
        self.occupancy_version += 1;
        self.blocking_version += 1;
        self.note_change(origin, fp);
        let who = Occupant::Unit(slot);
        for dz in 0..fp.1 as i32 {
            for dx in 0..fp.0 as i32 {
                let (x, z) = (origin.0 + dx, origin.1 + dz);
                if !self.in_bounds(x, z) { continue; }
                let cell = (dz as u32 * fp.0 + dx as u32) as usize;
                let (closed, open) = (closed.get(cell).copied().unwrap_or(true), open.get(cell).copied().unwrap_or(true));
                let i = self.idx(x, z);
                if closed || open { self.reservations[i] = Some(slot); }
                if self.occupancy[i] == who || self.occupancy[i] == Occupant::Free {
                    let blocks = if opened { open } else { closed };
                    self.occupancy[i] = if blocks { who } else { Occupant::Free };
                }
            }
        }
    }

    pub fn release(&mut self, who: Occupant, origin: (i32, i32), fp: (u32, u32)) {
        self.occupancy_version += 1;
        self.note_change(origin, fp);
        for dz in 0..fp.1 as i32 {
            for dx in 0..fp.0 as i32 {
                let (x, z) = (origin.0 + dx, origin.1 + dz);
                if self.in_bounds(x, z) {
                    let i = self.idx(x, z);
                    if self.occupancy[i] == who {
                        self.occupancy[i] = Occupant::Free;
                    }
                    if matches!(who, Occupant::Unit(slot) if self.reservations[i] == Some(slot)) {
                        self.reservations[i] = None;
                    }
                }
            }
        }
    }

    /// Why a building of type `t` cannot be placed with its footprint's top-left at
    /// `origin`, or `None` if it fits.
    pub fn placement_error(&self, t: &UnitType, max_slope: i32, origin: (i32, i32)) -> Option<PlacementError> {
        self.placement_error_unless(t, max_slope, origin, |_| false)
    }

    /// As [`World::placement_error`], with the cells of the building in slot `gone` taken to be
    /// free: whether a building could stand there once that one is taken down (an extractor
    /// replaced with a better one).
    pub fn placement_error_without(&self, t: &UnitType, max_slope: i32, origin: (i32, i32), gone: u32) -> Option<PlacementError> {
        self.placement_error_unless(t, max_slope, origin, |o| o == Occupant::Unit(gone))
    }

    /// As [`World::placement_error`], with the cells of the features `cleared` takes (by slot) taken
    /// to be free: whether a building could stand there once its builder has cleared them away.
    pub fn placement_error_cleared(&self, t: &UnitType, max_slope: i32, origin: (i32, i32), cleared: impl Fn(u32) -> bool) -> Option<PlacementError> {
        self.placement_error_unless(t, max_slope, origin, |o| matches!(o, Occupant::Feature(slot) if cleared(slot)))
    }

    /// [`World::placement_error`], with the cells of what `gone` takes free.
    fn placement_error_unless(&self, t: &UnitType, max_slope: i32, origin: (i32, i32), gone: impl Fn(Occupant) -> bool) -> Option<PlacementError> {
        let (fx, fz) = t.footprint;
        for z in origin.1..origin.1 + fz as i32 {
            for x in origin.0..origin.0 + fx as i32 {
                if let Some(error) = self.cell_error(t, max_slope, x, z, &gone) {
                    return Some(error);
                }
            }
        }
        if t.needs_geo && !self.geo_under(origin, t.footprint) {
            return Some(PlacementError::NeedsGeothermal);
        }
        if t.extracts_metal > Fx::ZERO && !t.needs_geo && !self.metal_world() && !self.ore_under(origin, t.footprint) {
            return Some(PlacementError::NeedsMetal);
        }
        None
    }

    /// Why a building of type `t` cannot have the cell (x, z) under it, or `None` if that cell
    /// will do: free, on the map, dry or as deep as it needs, and flat enough. (What it needs under
    /// it as a whole, a vent or a deposit, is [`World::placement_error`]'s.)
    pub fn cell_placement_error(&self, t: &UnitType, max_slope: i32, x: i32, z: i32) -> Option<PlacementError> {
        self.cell_error(t, max_slope, x, z, &|_| false)
    }

    /// [`World::cell_placement_error`], with the cells of the features `cleared` takes (by slot)
    /// free.
    pub fn cell_placement_error_cleared(&self, t: &UnitType, max_slope: i32, x: i32, z: i32, cleared: impl Fn(u32) -> bool) -> Option<PlacementError> {
        self.cell_error(t, max_slope, x, z, &|o| matches!(o, Occupant::Feature(slot) if cleared(slot)))
    }

    /// [`World::cell_placement_error`], with the cells of what `gone` takes (a building, some
    /// features) free.
    fn cell_error(&self, t: &UnitType, max_slope: i32, x: i32, z: i32, gone: &impl Fn(Occupant) -> bool) -> Option<PlacementError> {
        let d = &t.def;
        // Land buildings say `MaxWaterDepth=0` (dry land only); water buildings (shipyards,
        // tidal generators, underwater extractors, platforms) give a minimum depth and leave
        // the maximum out or at 0, which puts no limit on it.
        let max_depth = if d.min_water_depth > 0.0 && d.max_water_depth <= d.min_water_depth { i32::MAX } else { d.max_water_depth as i32 };
        if self.is_void(x, z) {
            return Some(PlacementError::OutOfBounds);
        }
        if self.reservations[self.idx(x, z)].is_some_and(|slot| !gone(Occupant::Unit(slot))) {
            return Some(PlacementError::Occupied);
        }
        match self.occupancy[self.idx(x, z)] {
            Occupant::Free => {}
            taken if gone(taken) => {}
            Occupant::Unit(_) => return Some(PlacementError::Occupied),
            Occupant::Feature(_) => return Some(PlacementError::Feature),
        }
        let depth = self.cell_depth(x, z);
        if depth > max_depth || self.in_lava(depth) {
            return Some(PlacementError::TooDeep);
        }
        if depth < d.min_water_depth as i32 {
            return Some(PlacementError::NeedsWater);
        }
        if depth <= 0 && self.slope(x, z) as i32 > max_slope {
            return Some(PlacementError::TooSteep);
        }
        None
    }

    /// Whether plain ground is worth mining (a metal world).
    pub fn metal_world(&self) -> bool {
        self.surface_metal >= METAL_WORLD
    }

    /// Whether a footprint covers any deposit cell (richer than plain ground).
    pub fn ore_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool {
        (origin.1..origin.1 + fp.1 as i32).any(|z| (origin.0..origin.0 + fp.0 as i32).any(|x| self.in_bounds(x, z) && self.metal[self.idx(x, z)] > self.surface_metal))
    }

    /// Marks a geothermal vent's cells.
    pub fn mark_geo(&mut self, origin: (i32, i32), fp: (u32, u32)) {
        for z in origin.1..origin.1 + fp.1 as i32 {
            for x in origin.0..origin.0 + fp.0 as i32 {
                if self.in_bounds(x, z) {
                    let i = self.idx(x, z);
                    Arc::make_mut(&mut self.geo)[i] = true;
                }
            }
        }
    }

    /// Whether any cell of a footprint lies over a geothermal vent.
    pub fn geo_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool {
        (origin.1..origin.1 + fp.1 as i32).any(|z| (origin.0..origin.0 + fp.0 as i32).any(|x| self.in_bounds(x, z) && self.geo[self.idx(x, z)]))
    }

    pub fn can_place(&self, t: &UnitType, max_slope: i32, origin: (i32, i32)) -> bool {
        self.placement_error(t, max_slope, origin).is_none()
    }

    /// Sum of metal values under a footprint.
    pub fn metal_under(&self, origin: (i32, i32), fp: (u32, u32)) -> i64 {
        let mut sum = 0i64;
        for z in origin.1..origin.1 + fp.1 as i32 {
            for x in origin.0..origin.0 + fp.0 as i32 {
                if self.in_bounds(x, z) {
                    sum += self.metal[self.idx(x, z)] as i64;
                }
            }
        }
        sum
    }

    pub fn set_metal(&mut self, cx: i32, cz: i32, value: u32) {
        if self.in_bounds(cx, cz) {
            let i = self.idx(cx, cz);
            let metal = Arc::make_mut(&mut self.metal);
            metal[i] = metal[i].max(value);
        }
    }

    /// World position of a footprint anchored at `anchor` (centre of the footprint).
    pub fn anchor_to_pos(&self, anchor: (i32, i32), fp: (u32, u32)) -> FxVec3 {
        let (x, z) = ta_ai_api::world::anchor_xz(anchor, fp);
        // Where a building of that footprint stands (see `footprint_top`).
        FxVec3::new(x, self.footprint_top(Self::footprint_origin(anchor, fp), fp), z)
    }

    /// Anchor cell for a unit centred at `pos` with footprint `fp` (inverse of anchor_to_pos).
    pub fn pos_to_anchor(pos: FxVec3, fp: (u32, u32)) -> (i32, i32) {
        ta_ai_api::world::pos_to_anchor(pos, fp)
    }
}

/// The cells `r` from `c` (Chebyshev), row by row (the cell itself for 0): the edge of the square
/// alone, as the cells of the whole square on it come in its rows, so that a search ring by ring
/// out to `r` looks at `(2r + 1)²` cells all told, not a whole square for every ring.
pub(crate) fn ring(c: (i32, i32), r: i32) -> impl Iterator<Item = (i32, i32)> {
    (-r..=r).flat_map(move |dz| {
        // (A row inside the square has two cells on its edge: its ends.)
        let step = if dz.abs() == r { 1 } else { 2 * r as usize };
        (-r..=r).step_by(step).map(move |dx| (c.0 + dx, c.1 + dz))
    })
}

/// The connected regions of the `open` cells (`width` a row): each cell's region, numbered 1, 2...
/// in the order of the first cell of each, row by row, as a flood fill from every cell not yet
/// reached, in that order, numbers them (0: not open). A step goes to any of the eight cells
/// round, but not between two cells only their corners join (the pathfinder's rule): so a
/// diagonal step is taken only where both cells beside it are open, and joins nothing that two
/// straight steps through them do not. The regions are those of straight steps alone, found a
/// run of open cells at a time: each run joined to those it touches in the row above.
fn label_regions(open: &[bool], width: usize) -> Vec<Region> {
    let height = open.len().checked_div(width).unwrap_or(0);
    // Each row's runs of open cells (first and last column, the last one past), and the first
    // run of each row.
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut rows: Vec<usize> = Vec::with_capacity(height + 1);
    for row in open.chunks_exact(width.max(1)).take(height) {
        rows.push(runs.len());
        let mut x = 0;
        while let Some(start) = row[x..].iter().position(|&o| o).map(|at| x + at) {
            let end = row[start..].iter().position(|&o| !o).map_or(width, |at| start + at);
            runs.push((start as u32, end as u32));
            x = end;
        }
    }
    rows.push(runs.len());
    // The runs joined: each points to another of its region, down to the first (a union-find).
    let mut joined: Vec<u32> = (0..runs.len() as u32).collect();
    fn first(joined: &mut [u32], mut run: u32) -> u32 {
        while joined[run as usize] != run {
            let up = joined[joined[run as usize] as usize];
            joined[run as usize] = up;
            run = up;
        }
        run
    }
    for z in 1..height {
        let above = rows[z - 1]..rows[z];
        let mut from = above.start;
        for run in rows[z]..rows[z + 1] {
            let (start, end) = runs[run];
            // (The runs above ending before this one starts are behind it, and the next.)
            while from < above.end && runs[from].1 <= start {
                from += 1;
            }
            for over in from..above.end {
                if runs[over].0 >= end {
                    break;
                }
                let (a, b) = (first(&mut joined, run as u32), first(&mut joined, over as u32));
                joined[a.max(b) as usize] = a.min(b);
            }
        }
    }
    // Numbered by their first runs, row by row.
    let mut number: Vec<Region> = vec![0; runs.len()];
    let mut next: Region = 1;
    let mut comp: Vec<Region> = vec![0; open.len()];
    for z in 0..height {
        for run in rows[z]..rows[z + 1] {
            let region = first(&mut joined, run as u32) as usize;
            if number[region] == 0 {
                // (Every region has a cell of its own: the numbers never run out.)
                number[region] = next;
                next += 1;
            }
            let (start, end) = runs[run];
            comp[z * width + start as usize..z * width + end as usize].fill(number[region]);
        }
    }
    comp
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_ring_is_the_squares_edge_in_its_order() {
        for c in [(0, 0), (5, -3), (-40, 17)] {
            for r in 0..40i32 {
                let edge: Vec<(i32, i32)> = (-r..=r)
                    .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
                    .filter(|&(dx, dz)| dx.abs() == r || dz.abs() == r)
                    .map(|(dx, dz)| (c.0 + dx, c.1 + dz))
                    .collect();
                assert_eq!(ring(c, r).collect::<Vec<_>>(), edge, "ring {r} round {c:?}");
            }
            assert_eq!((0..=30).map(|r| ring(c, r).count()).sum::<usize>(), 61 * 61);
        }
    }

    /// Copies made over older ones, whatever has happened to either since and whichever was the
    /// other's copy, are whole; between two that were the same once, only what changed is copied.
    #[test]
    fn a_copy_over_an_older_one_is_whole() {
        let mut rng = crate::rng::Rng::new(7);
        let mut below = |n: u32| rng.next_u32() % n;
        let mut worlds = vec![test_world(), test_world(), test_world()];
        let (w, h) = (worlds[0].width as i32, worlds[0].height as i32);
        assert!(worlds[0].apart(&worlds[2]).is_none(), "two worlds made on their own");
        let mut standing: Vec<Vec<(Occupant, (i32, i32), (u32, u32))>> = vec![Vec::new(); 3];
        let (mut some, mut all) = (0, 0);
        for round in 0..4000u32 {
            let k = below(3) as usize;
            // (Footprints over the map's edge too.)
            let (origin, fp) = ((below(w as u32 + 6) as i32 - 3, below(h as u32 + 6) as i32 - 3), (1 + below(6), 1 + below(6)));
            match below(8) {
                0..=2 => {
                    let who = if below(2) == 0 { Occupant::Unit(round) } else { Occupant::Feature(round) };
                    worlds[k].occupy(who, origin, fp, &[]);
                    standing[k].push((who, origin, fp));
                }
                3 => {
                    let open: Vec<bool> = (0..fp.0 * fp.1).map(|_| below(2) == 0).collect();
                    worlds[k].occupy_yard(round, origin, fp, &[], &open, below(2) == 0);
                    standing[k].push((Occupant::Unit(round), origin, fp));
                }
                4 | 5 => {
                    if let Some((who, origin, fp)) = standing[k].pop() {
                        worlds[k].release(who, origin, fp);
                    }
                }
                _ => {
                    let from = (k + 1 + below(2) as usize) % 3;
                    let there = worlds[from].clone();
                    let mut over = std::mem::replace(&mut worlds[k], test_world());
                    let apart = over.apart(&worlds[from]);
                    match &apart {
                        Some(changed) => { some += 1; assert!(changed.len() < 4000, "{}", changed.len()); }
                        None => all += 1,
                    }
                    over.clone_from(&worlds[from]);
                    assert!(over.occupancy == there.occupancy && over.reservations == there.reservations, "round {round}: {k} over {from}, apart {:?}", apart.map(|a| a.len()));
                    assert_eq!((over.occupancy_version, over.blocking_version, over.changes.len()), (there.occupancy_version, there.blocking_version, there.changes.len()));
                    assert_eq!(over.apart(&worlds[from]).map(|a| a.len()), Some(0), "the same now");
                    worlds[k] = over;
                    standing[k] = standing[from].clone();
                }
            }
        }
        assert!(some > 50 && all > 50, "{some} brought up to date, {all} copied whole");
    }

    /// Whether a region lies within so many cells is answered as by a look at every cell, on the map and
    /// off it, and for a builder that reaches "from anywhere" (a mod's `BuildDistance` of any size) as
    /// soon as the map ends.
    #[test]
    fn a_region_within_reach_is_looked_for_on_the_map_alone() {
        let mut world = test_world();
        let spec = MoveSpec { footprint: (2, 2), max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false };
        world.prepare(&spec);
        let regions: Vec<Region> = world.components_of(&spec).unwrap().to_vec();
        let (w, h) = (world.width as i32, world.height as i32);
        let most = regions.iter().copied().max().unwrap();
        assert!(most >= 1);
        for anchor in [(20, 10), (0, 0), (63, 47), (40, 5), (-6, 20), (70, 60)] {
            for region in 1..=most + 1 {
                for slack in [0, 1, 3, 9, 30, 100] {
                    let there = (0..h).any(|z| (0..w).any(|x| (x - anchor.0).abs() <= slack && (z - anchor.1).abs() <= slack && regions[(z * w + x) as usize] == region));
                    assert_eq!(world.region_within(&spec, region, anchor, slack), there, "region {region} within {slack} of {anchor:?}");
                }
                assert_eq!(world.region_within(&spec, region, anchor, i32::MAX), region <= most, "region {region} from {anchor:?} within any distance");
            }
        }
    }

    /// A 64×48-cell test world: gentle slopes, a ridge, a sea along the east edge, void
    /// cells and a few buildings (one with a non-blocking yard cell).
    pub(crate) fn test_world() -> World {
        let (w, h) = (64u32, 48u32);
        // Gentle slopes, a steep ridge (x 36..38, z < 30) to walk around, sea from x 52.
        let heights = (0..h)
            .flat_map(|z| (0..w).map(move |x| if x >= 52 { 5 } else if (36..38).contains(&x) && z < 30 { 140 } else { (60 + (x / 3 + z / 4) % 4) as u8 }))
            .collect();
        let mut features = vec![ta_formats::tnt::FEATURE_NONE; (w * h) as usize];
        for z in 30..34 {
            features[(z * w + 10) as usize] = FEATURE_VOID;
        }
        let map = TntMap {
            width: w,
            height: h,
            sea_level: 40,
            tiles: Vec::new(),
            tile_map: Vec::new(),
            heights,
            features,
            feature_names: Vec::new(),
            minimap: Default::default(),
            flags: Vec::new(),
        };
        let mut world = World::new(&map);
        world.occupy(Occupant::Unit(1), (20, 10), (4, 4), &[]);
        world.occupy(Occupant::Unit(2), (30, 20), (3, 2), &[true, false, true, true, true, true]);
        world.occupy(Occupant::Feature(3), (5, 40), (2, 2), &[]);
        world
    }

    /// Regions as the original cell-by-cell flood fill found them.
    fn reference_regions(world: &World, spec: &MoveSpec) -> Vec<Region> {
        let (w, h) = (world.width as i32, world.height as i32);
        let mut comp = vec![0; (w * h) as usize];
        let mut next: Region = 1;
        let mut stack = Vec::new();
        for start in 0..(w * h) {
            if comp[start as usize] != 0 || !world.terrain_passable(spec, (start % w, start / w)) {
                continue;
            }
            let id = next;
            next += 1;
            comp[start as usize] = id;
            stack.push((start % w, start / w));
            while let Some((x, z)) = stack.pop() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let n = (x + dx, z + dz);
                    if n.0 < 0 || n.1 < 0 || n.0 >= w || n.1 >= h || comp[(n.1 * w + n.0) as usize] != 0 || !world.terrain_passable(spec, n) {
                        continue;
                    }
                    if dx != 0 && dz != 0 && (!world.terrain_passable(spec, (x + dx, z)) || !world.terrain_passable(spec, (x, z + dz))) {
                        continue;
                    }
                    comp[(n.1 * w + n.0) as usize] = id;
                    stack.push(n);
                }
            }
        }
        comp
    }

    #[test]
    fn regions_match_the_cell_by_cell_flood_fill() {
        let mut world = test_world();
        let specs: Vec<MoveSpec> = [(1, 1), (2, 2), (3, 3), (4, 4), (3, 2), (2, 5), (0, 0)]
            .into_iter()
            .flat_map(|footprint| {
                [
                    MoveSpec { footprint, max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false },
                    MoveSpec { footprint, max_slope: 12, max_depth: 255, min_depth: 20, hover: false },
                    MoveSpec { footprint, max_slope: 12, max_depth: 255, min_depth: -10_000, hover: true },
                ]
            })
            .collect();
        world.prepare_all(&specs);
        for spec in &specs {
            let want = reference_regions(&world, spec);
            assert_eq!(*world.components[spec], want, "{spec:?}");
            assert!(want.iter().any(|&c| c != 0) || spec.min_depth > 0, "{spec:?} reaches somewhere");
        }
    }

    /// Regions of open cells as the flood fill found them, cell by cell ([`reference_regions`]
    /// over the cells themselves).
    fn flooded(open: &[bool], w: i32) -> Vec<Region> {
        let h = open.len() as i32 / w;
        let passable = |(x, z): (i32, i32)| x >= 0 && z >= 0 && x < w && z < h && open[(z * w + x) as usize];
        let mut comp = vec![0; open.len()];
        let mut next: Region = 1;
        let mut stack = Vec::new();
        for start in 0..w * h {
            if comp[start as usize] != 0 || !passable((start % w, start / w)) {
                continue;
            }
            comp[start as usize] = next;
            stack.push((start % w, start / w));
            while let Some((x, z)) = stack.pop() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let n = (x + dx, z + dz);
                    if !passable(n) || comp[(n.1 * w + n.0) as usize] != 0 || dx != 0 && dz != 0 && !(passable((x + dx, z)) && passable((x, z + dz))) {
                        continue;
                    }
                    comp[(n.1 * w + n.0) as usize] = next;
                    stack.push(n);
                }
            }
            next += 1;
        }
        comp
    }

    /// [`World::terrain_open`] as it was: the unsuitable cells counted along each row, then down
    /// each column.
    fn open_by_counts(world: &World, spec: &MoveSpec) -> Vec<bool> {
        let (w, h) = (world.width as usize, world.height as usize);
        let Some(bits) = world.terrain_ok.get(&world.terrain_key(spec)) else { return vec![false; w * h] };
        let bad = |i: usize| bits[i >> 6] & (1 << (i & 63)) == 0;
        let (fx, fz) = (spec.footprint.0 as i64, spec.footprint.1 as i64);
        let mut row_bad = vec![0u32; w * h];
        let mut prefix = vec![0u32; w + 1];
        for z in 0..h {
            for x in 0..w {
                prefix[x + 1] = prefix[x] + bad(z * w + x) as u32;
            }
            for x in 0..w {
                let x0 = x as i64 - fx / 2;
                let (a, b) = (x0.clamp(0, w as i64) as usize, (x0 + fx).clamp(0, w as i64) as usize);
                let outside = (x0 < 0) as u32 + (x0 + fx > w as i64) as u32;
                row_bad[z * w + x] = prefix[b] - prefix[a] + outside;
            }
        }
        let mut column = vec![0u32; (h + 1) * w];
        for z in 0..h {
            for x in 0..w {
                column[(z + 1) * w + x] = column[z * w + x] + row_bad[z * w + x];
            }
        }
        let mut open = vec![false; w * h];
        for z in 0..h {
            let z0 = z as i64 - fz / 2;
            let (a, b) = (z0.clamp(0, h as i64) as usize, (z0 + fz).clamp(0, h as i64) as usize);
            let outside = z0 < 0 || z0 + fz > h as i64;
            for x in 0..w {
                open[z * w + x] = !outside && column[b * w + x] == column[a * w + x];
            }
        }
        open
    }

    /// The anchors whose footprints are suitable, found from the runs of suitable cells, are
    /// those the counts of unsuitable ones found: footprints of every size, none wide or deep,
    /// as wide or deep as the map and wider, on land, sea and void.
    #[test]
    fn open_anchors_from_runs_are_those_counted() {
        let mut world = test_world();
        let mut specs = Vec::new();
        for footprint in [(0, 0), (0, 3), (3, 0), (1, 1), (1, 4), (2, 2), (3, 2), (2, 5), (4, 4), (6, 6), (7, 9), (64, 1), (65, 2), (1, 48), (2, 49), (70, 70)] {
            specs.push(MoveSpec { footprint, max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false });
            specs.push(MoveSpec { footprint, max_slope: 12, max_depth: 255, min_depth: 20, hover: false });
            specs.push(MoveSpec { footprint, max_slope: 12, max_depth: 255, min_depth: -10_000, hover: true });
        }
        for spec in &specs {
            world.prepare_terrain(spec);
            assert_eq!(world.terrain_open(spec), open_by_counts(&world, spec), "{spec:?}");
        }
    }

    /// Run by run, the regions are numbered as the flood fill numbered them, cell by cell: on
    /// grids open here and there, as mazes, checkerboards (corners join nothing) and stripes,
    /// a cell to a row and a row to a grid.
    #[test]
    fn regions_found_run_by_run_are_the_flood_fills() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut grids: Vec<(i32, Vec<bool>)> = Vec::new();
        for (w, h) in [(1, 1), (1, 9), (9, 1), (2, 2), (7, 5), (33, 17), (64, 64), (100, 37)] {
            for share in [0, 20, 45, 55, 60, 80, 100] {
                grids.push((w, (0..w * h).map(|_| (random() % 100) < share).collect()));
            }
            grids.push((w, (0..w * h).map(|i| (i % w + i / w) % 2 == 0).collect()));
            grids.push((w, (0..w * h).map(|i| (i / w) % 3 != 1).collect()));
            grids.push((w, (0..w * h).map(|i| (i % w) % 4 != 2 || (i / w) % 6 == 0).collect()));
        }
        for (w, open) in grids {
            assert_eq!(label_regions(&open, w as usize), flooded(&open, w), "{w} wide: {open:?}");
        }
        assert!(label_regions(&[], 0).is_empty());
    }

    /// Every installed map's regions, for every way the game's units move, found from runs as
    /// the counts and the flood fill found them (TA's maps and TA Reborn's; `TA_TEST_MAPS=a,b`
    /// for some).
    #[test]
    #[ignore = "reads every map of the install"]
    fn every_installed_maps_regions_are_found_as_they_were() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        vfs.mount_builtin();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        let types = crate::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        let mut specs: Vec<MoveSpec> = Vec::new();
        for t in types.types.iter().filter(|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval)) {
            let spec = MoveSpec::for_type(t, &data.move_classes);
            if !specs.contains(&spec) {
                specs.push(spec);
            }
        }
        let only: Option<Vec<String>> = std::env::var("TA_TEST_MAPS").ok().map(|v| v.split(',').map(|m| format!("maps/{}.tnt", m.trim()).to_ascii_lowercase()).collect());
        let mut maps = 0;
        for path in vfs.list("maps", Some("tnt"), false) {
            if only.as_ref().is_some_and(|only| !only.contains(&path.to_ascii_lowercase())) {
                continue;
            }
            let Some(map) = vfs.read_opt(&path).and_then(|b| TntMap::parse(&b).ok()) else { continue };
            let mut world = World::new(&map);
            world.prepare_all(&specs);
            for spec in &specs {
                let open = open_by_counts(&world, spec);
                assert_eq!(world.terrain_open(spec), open, "{path}: {spec:?}'s anchors");
                assert_eq!(*world.components[spec], flooded(&open, world.width as i32), "{path}: {spec:?}'s regions");
            }
            maps += 1;
        }
        eprintln!("{maps} maps, {} ways of moving: the same regions", specs.len());
    }

    /// A map of 67,600 islands (each a cell walled off by void): every island its own region,
    /// past the 65,535 a 16-bit label held (the last of which used to merge).
    #[test]
    fn regions_past_sixty_five_thousand_stay_apart() {
        let (w, h) = (520u32, 520u32);
        let island = |x: u32, z: u32| x.is_multiple_of(2) && z.is_multiple_of(2);
        let features = (0..h).flat_map(|z| (0..w).map(move |x| if island(x, z) { ta_formats::tnt::FEATURE_NONE } else { FEATURE_VOID })).collect();
        let map = TntMap { width: w, height: h, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; (w * h) as usize], features, feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let mut world = World::new(&map);
        let spec = MoveSpec { footprint: (1, 1), max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false };
        world.prepare(&spec);
        let mut seen = std::collections::BTreeSet::new();
        for z in (0..h as i32).step_by(2) {
            for x in (0..w as i32).step_by(2) {
                let r = world.component(&spec, (x, z));
                assert!(r != 0 && seen.insert(r), "island ({x}, {z}) shares region {r}");
            }
        }
        assert_eq!(seen.len(), 260 * 260);
        assert!(*seen.last().unwrap() > u16::MAX as Region);
        // The last island is found by its own region, and no other.
        let last = (w as i32 - 2, h as i32 - 2);
        let r = world.component(&spec, last);
        assert_eq!(world.nearest_in_component(&spec, r, (w as i32 - 1, h as i32 - 1), 4), Some(last));
        assert_ne!(world.component(&spec, (w as i32 - 4, h as i32 - 2)), r);
    }

    /// A wall of cells marked as cliffs across flat ground (a converted map's): a tank, and a
    /// kbot that climbs anything TA's do, keep to its own side and cannot build on it; a ship
    /// (on water, slopes are nothing to it) and a unit that minds no slope cross as before.
    #[test]
    fn a_maps_cliffs_are_too_steep_to_cross_or_build_on() {
        let (w, h) = (24u32, 12u32);
        let mut flags = vec![0u8; (w * h) as usize];
        for z in 0..h {
            flags[(z * w + 12) as usize] = ta_formats::tnt::CELL_CLIFF;
        }
        let map = TntMap { width: w, height: h, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; (w * h) as usize],
            features: vec![ta_formats::tnt::FEATURE_NONE; (w * h) as usize], feature_names: Vec::new(), minimap: Default::default(), flags };
        let mut world = World::new(&map);
        assert_eq!((world.slope(12, 5), world.slope(11, 5)), (u8::MAX, 0));
        let tank = MoveSpec { footprint: (2, 2), max_slope: 15, max_depth: 12, min_depth: -10_000, hover: false };
        let climber = MoveSpec { footprint: (2, 2), max_slope: 254, max_depth: 12, min_depth: -10_000, hover: false };
        let anything = MoveSpec { footprint: (2, 2), max_slope: 255, max_depth: 12, min_depth: -10_000, hover: false };
        world.prepare_all(&[tank, climber, anything]);
        for spec in [tank, climber] {
            assert_ne!(world.component(&spec, (4, 5)), world.component(&spec, (20, 5)), "{spec:?} crossed the cliff");
            assert!(!world.passable(&spec, (12, 5), None));
        }
        assert_eq!(world.component(&anything, (4, 5)), world.component(&anything, (20, 5)));
        assert_ne!(world.component(&anything, (4, 5)), 0);
        // (Building goes by the same slope: `placement_error` refuses dry cells steeper than
        // the builder's limit, and no limit of TA's is past 254.)
        assert!(world.slope(12, 0) as i32 > 254 && world.slope(10, 0) == 0);
    }

    /// A slope of 20 px a cell across a map, half of it under water: a class that crosses 15 on
    /// land and 30 on the sea bed (the Triton's) crosses it under water alone, one that says
    /// nothing of the sea bed crosses it nowhere.
    #[test]
    fn a_sea_bed_is_crossed_as_steep_as_the_class_allows_under_water() {
        let (w, h) = (24u32, 24u32);
        let heights = (0..h).flat_map(|z| (0..w).map(move |x| (if z < 12 { 20 } else { 100 }) + if x >= 12 { 20 } else { 0 })).collect();
        let map = TntMap { width: w, height: h, sea_level: 60, tiles: Vec::new(), tile_map: Vec::new(), heights,
            features: vec![ta_formats::tnt::FEATURE_NONE; (w * h) as usize], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let mut world = World::new(&map);
        assert_eq!((world.slope(11, 5), world.slope(11, 18)), (20, 20));
        let triton = MoveSpec { footprint: (3, 3), max_slope: 15, max_depth: 100, min_depth: -10_000, hover: false };
        let other = MoveSpec { footprint: (2, 2), ..triton };
        world.set_water_slope(&triton, 30);
        world.prepare_all(&[triton, other]);
        let crossed = |spec: &MoveSpec, z: i32| world.component(spec, (5, z)) == world.component(spec, (18, z));
        assert!(world.passable(&triton, (11, 5), None) && crossed(&triton, 5));
        assert!(!world.passable(&triton, (11, 18), None) && !crossed(&triton, 18));
        assert!(!crossed(&other, 5) && !crossed(&other, 18));
    }

    /// A lava world's sea, a shallow strip across dry ground (4 px deep, the shallowest a kbot
    /// wades, or lying at its very level, as some of TA's lakes of lava do): no kbot, hovercraft or
    /// ship crosses it, no aircraft lands on it, and nothing is built in it. The same strip of water
    /// on another world is crossed as before, and so is the lowest ground of a lava world with no sea
    /// (its level 0). (Building in it: `building_tests`.)
    #[test]
    fn nothing_crosses_or_is_built_in_a_lava_worlds_sea() {
        let (w, h) = (24u32, 12u32);
        let kbot = MoveSpec { footprint: (2, 2), max_slope: 255, max_depth: 12, min_depth: -10_000, hover: false };
        let hover = MoveSpec { footprint: (2, 2), max_slope: 255, max_depth: 10_000, min_depth: -10_000, hover: true };
        let ship = MoveSpec { footprint: (2, 2), max_slope: 255, max_depth: 10_000, min_depth: 1, hover: false };
        for (sea_level, strip) in [(40, 36u8), (40, 40), (0, 0)] {
            let heights = (0..h).flat_map(|_| (0..w).map(move |x| if (11..=13).contains(&x) { strip } else { strip + 24 })).collect();
            let map = TntMap { width: w, height: h, sea_level, tiles: Vec::new(), tile_map: Vec::new(), heights,
                features: vec![ta_formats::tnt::FEATURE_NONE; (w * h) as usize], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
            for lava in [false, true] {
                let mut world = World::new(&map);
                world.lava = lava;
                world.prepare_all(&[kbot, hover, ship]);
                let depth = world.cell_depth(12, 5);
                assert_eq!(depth, sea_level - strip as i32);
                let open = !lava || sea_level == 0;
                for spec in [kbot, hover] {
                    let crossed = world.component(&spec, (4, 5)) == world.component(&spec, (20, 5));
                    assert_eq!(crossed, open, "{spec:?} on lava {lava}, {depth} deep");
                }
                assert_eq!(world.passable(&ship, (12, 5), None), !lava && depth > 0, "a ship in it, on lava {lava}, {depth} deep");
                let hit = |x: i64| world.in_sea(Fx::from_int(x * CELL), Fx::from_int(5 * CELL));
                assert_eq!((hit(12), hit(4)), (depth > 0 || !open, false), "a shot into it, and one beside it, on lava {lava}, {depth} deep");
                // (A seaplane small enough to lie in the strip.)
                let plane = Landing { footprint: (1, 1), reach: 0, max_slope: 255, water: Some(20) };
                let at = FxVec3::from_ints(12 * CELL + 8, 0, 5 * CELL + 8);
                assert_eq!(world.air_landing_height(at, &plane).is_some(), open, "an aircraft on it, on lava {lava}, {depth} deep");
            }
        }
    }

    #[test]
    fn passable_windows_match_the_whole_map() {
        let mut world = test_world();
        let (w, h) = (world.width as i32, world.height as i32);
        for footprint in [(1, 1), (2, 2), (3, 3), (4, 2)] {
            let spec = MoveSpec { footprint, max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false };
            world.prepare(&spec);
            let all = world.passable_all(&spec);
            for (from, to) in [((0, 0), (w, h)), ((5, 7), (30, 22)), ((0, 10), (12, h)), ((w - 9, 0), (w, 9)), ((20, 20), (20, 25)), ((-4, -4), (6, 6))] {
                let window = world.passable_window(&spec, from, to);
                let (x0, z0, x1, z1) = (from.0.clamp(0, w), from.1.clamp(0, h), to.0.clamp(0, w), to.1.clamp(0, h));
                assert_eq!(window.len(), ((x1 - x0) * (z1 - z0)) as usize);
                for z in z0..z1 {
                    for x in x0..x1 {
                        let got = window[((z - z0) * (x1 - x0) + (x - x0)) as usize];
                        assert_eq!(got, all[(z * w + x) as usize], "{footprint:?} window {from:?}..{to:?} at ({x}, {z})");
                    }
                }
            }
        }
    }

    #[test]
    fn passable_all_matches_passable_everywhere() {
        let mut world = test_world();
        let specs = [(1, 1), (2, 2), (3, 3), (4, 4), (3, 2), (2, 5)].map(|footprint| MoveSpec { footprint, max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false });
        for spec in &specs {
            // Before and after the spec's anchor bits are prepared (two code paths).
            world.prepare_terrain(spec);
            for _ in 0..2 {
                let all = world.passable_all(spec);
                assert!(all.iter().filter(|&&ok| ok).count() > 1500, "{spec:?}: most of the land is open");
                for z in 0..world.height as i32 {
                    for x in 0..world.width as i32 {
                        assert_eq!(all[(z as u32 * world.width + x as u32) as usize], world.passable(spec, (x, z), None), "{spec:?} at ({x}, {z})");
                    }
                }
                world.prepare(spec);
            }
        }
    }

    /// A footing kept up to date as buildings and features come and go, yards open and close and
    /// modern movement comes and goes (and with updates now and then, many changes at a time)
    /// holds what the whole map's passability says now.
    #[test]
    fn kept_footings_match_the_whole_map() {
        let mut world = test_world();
        let (w, h) = (world.width as i32, world.height as i32);
        let specs = [(1, 1), (2, 2), (3, 3), (4, 2)].map(|footprint| MoveSpec { footprint, max_slope: 12, max_depth: 12, min_depth: -10_000, hover: false });
        for spec in &specs {
            world.prepare(spec);
        }
        let mut kept: Vec<Footing> = specs.iter().enumerate().map(|(k, spec)| Footing::new(&world, spec, k % 2 == 0)).collect();
        let mut rng = crate::rng::Rng::new(11);
        let mut placed: Vec<(Occupant, (i32, i32), (u32, u32))> = Vec::new();
        for step in 0..1500u32 {
            if placed.is_empty() || rng.range_i32(0, 2) > 0 {
                let fp = (rng.range_i32(1, 4) as u32, rng.range_i32(1, 4) as u32);
                let at = (rng.range_i32(-2, w), rng.range_i32(-2, h));
                let who = match rng.range_i32(0, 2) {
                    0 => Occupant::Feature(step),
                    1 => Occupant::Unit(step),
                    _ => {
                        // A factory: its yard (the middle) closed or open, its cells reserved.
                        let cells = (fp.0 * fp.1) as usize;
                        let closed = vec![true; cells];
                        let open: Vec<bool> = (0..cells).map(|i| i % 2 == 0).collect();
                        world.occupy_yard(step, at, fp, &closed, &open, rng.range_i32(0, 1) == 0);
                        placed.push((Occupant::Unit(step), at, fp));
                        continue;
                    }
                };
                world.occupy(who, at, fp, &[]);
                placed.push((who, at, fp));
            } else {
                let (who, at, fp) = placed.swap_remove(rng.range_i32(0, placed.len() as i32 - 1) as usize);
                world.release(who, at, fp);
            }
            if step % 400 == 200 {
                world.closed_yards = !world.closed_yards;
            }
            if step == 900 {
                world.forget_changes();
            }
            // (The first brought up to date every step, the others now and then.)
            for (k, (spec, footing)) in specs.iter().zip(&mut kept).enumerate() {
                if step % [1, 7, 60, 700][k] == 0 {
                    footing.update(&world, spec, k % 2 == 1);
                    assert!(footing.open == world.passable_all(spec), "{spec:?} after step {step}");
                }
            }
        }
    }
}
