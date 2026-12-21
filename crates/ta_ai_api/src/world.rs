//! The map's grid: its cells, the movement types whose regions divide it, what stands on a cell,
//! why a building may not stand somewhere, and the grid's arithmetic. The simulation's own types
//! and functions (`ta_sim::world` re-exports them, and its `World` computes with them).

use ta_fixed::{Fx, FxVec3};

pub const CELL: i64 = 16;

/// A connected region of a movement class (see [`World::component`]); 0 is none. Maps have
/// at most 2^28 cells, so labels never run out.
pub type Region = u32;

/// Terrain constraints of a movement type; unit types sharing one share passability data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MoveSpec {
    pub footprint: (u32, u32),
    pub max_slope: i32,
    pub max_depth: i32,
    pub min_depth: i32,
    pub hover: bool,
}

/// What occupies a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupant {
    Free,
    /// A building (unit slot).
    Unit(u32),
    /// A blocking feature (feature slot).
    Feature(u32),
}

/// Reasons a building cannot be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    OutOfBounds,
    Occupied,
    Feature,
    TooDeep,
    NeedsWater,
    TooSteep,
    /// Geothermal plants must stand on a vent.
    NeedsGeothermal,
    /// Extractors must cover a metal deposit (on a metal world, anywhere).
    NeedsMetal,
}

/// The world's size in pixels, of a map `width` by `height` cells.
pub fn size_px(width: u32, height: u32) -> (Fx, Fx) {
    (Fx::from_int(width as i64 * CELL), Fx::from_int(height as i64 * CELL))
}

/// The cell a position lies in.
#[inline]
pub fn cell_of(pos: FxVec3) -> (i32, i32) {
    ((pos.x.0 >> 20) as i32, (pos.z.0 >> 20) as i32) // 16.16 / 16 px
}

/// Top-left cell of a footprint centred at an anchor cell.
#[inline]
pub fn footprint_origin(anchor: (i32, i32), fp: (u32, u32)) -> (i32, i32) {
    (anchor.0 - fp.0 as i32 / 2, anchor.1 - fp.1 as i32 / 2)
}

/// The middle of a footprint anchored at `anchor`, across the map: `World::anchor_to_pos` without
/// the height, which is the ground's to say.
pub fn anchor_xz(anchor: (i32, i32), fp: (u32, u32)) -> (Fx, Fx) {
    let (x0, z0) = footprint_origin(anchor, fp);
    (Fx::from_int(x0 as i64 * CELL) + Fx::from_int(fp.0 as i64 * CELL) / 2, Fx::from_int(z0 as i64 * CELL) + Fx::from_int(fp.1 as i64 * CELL) / 2)
}

/// Anchor cell for a unit centred at `pos` with footprint `fp` (inverse of `World::anchor_to_pos`).
pub fn pos_to_anchor(pos: FxVec3, fp: (u32, u32)) -> (i32, i32) {
    let x0 = ((pos.x - Fx::from_int(fp.0 as i64 * CELL) / 2).round_int()).div_euclid(CELL) as i32;
    let z0 = ((pos.z - Fx::from_int(fp.1 as i64 * CELL) / 2).round_int()).div_euclid(CELL) as i32;
    (x0 + fp.0 as i32 / 2, z0 + fp.1 as i32 / 2)
}

/// The map as a computer player reads it (the simulation's `World`, under its names): its size and
/// sea level, the grid's arithmetic and, through [`crate::Queries`], its ground.
#[derive(Clone, Copy)]
pub struct World<'a> {
    /// In cells.
    pub width: u32,
    pub height: u32,
    pub sea_level: Fx,
    metal_world: bool,
    queries: &'a dyn crate::Queries,
}

impl<'a> World<'a> {
    pub fn new(map: crate::MapFigures, queries: &'a dyn crate::Queries) -> World<'a> {
        World { width: map.width, height: map.height, sea_level: map.sea_level, metal_world: map.metal_world, queries }
    }

    pub fn size_px(&self) -> (Fx, Fx) {
        size_px(self.width, self.height)
    }

    /// Whether plain ground is worth mining (a metal world).
    pub fn metal_world(&self) -> bool {
        self.metal_world
    }

    #[inline]
    pub fn cell_of(pos: FxVec3) -> (i32, i32) {
        cell_of(pos)
    }

    #[inline]
    pub fn footprint_origin(anchor: (i32, i32), fp: (u32, u32)) -> (i32, i32) {
        footprint_origin(anchor, fp)
    }

    pub fn pos_to_anchor(pos: FxVec3, fp: (u32, u32)) -> (i32, i32) {
        pos_to_anchor(pos, fp)
    }

    /// [`World::anchor_to_pos`] across the map alone (x and z), worked out without asking: for a
    /// check of many places that needs no height, the height asked of those it keeps.
    #[inline]
    pub fn anchor_xz(anchor: (i32, i32), fp: (u32, u32)) -> (Fx, Fx) {
        anchor_xz(anchor, fp)
    }

    /// The region of `spec`'s movement type an anchor cell is in (0: none, it cannot stand there).
    pub fn component(&self, spec: &MoveSpec, anchor: (i32, i32)) -> Region {
        self.queries.component(spec, anchor)
    }

    /// The region of every anchor cell of row `z`, west to east, into `row` (cleared first): what
    /// [`World::component`] gives each, for a sweep of the whole map. A module's sweep cell by cell
    /// is a call each, a million on the largest maps (most of a think's allowance); a row is read
    /// whole from those the module keeps.
    pub fn component_row(&self, spec: &MoveSpec, z: i32, row: &mut Vec<Region>) {
        self.queries.component_row(spec, z, self.width, row)
    }

    /// Can a unit of this spec stand with its footprint anchored at `anchor`? `ignore` excludes
    /// one building.
    pub fn passable(&self, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool {
        self.queries.passable(spec, anchor, ignore)
    }

    /// Whether a cell of `region` lies within `slack` cells of `anchor`.
    pub fn region_within(&self, spec: &MoveSpec, region: Region, anchor: (i32, i32), slack: i32) -> bool {
        self.queries.region_within(spec, region, anchor, slack)
    }

    /// The nearest anchor cell of `region` to `goal`, within `max_radius` cells.
    pub fn nearest_in_component(&self, spec: &MoveSpec, region: Region, goal: (i32, i32), max_radius: i32) -> Option<(i32, i32)> {
        self.queries.nearest_in_component(spec, region, goal, max_radius)
    }

    pub fn occupant(&self, cx: i32, cz: i32) -> Occupant {
        self.queries.occupant(cx, cz)
    }

    /// The building (unit slot) on a cell, if one is.
    pub fn building_at(&self, cx: i32, cz: i32) -> Option<u32> {
        self.queries.building_at(cx, cz)
    }

    /// Sum of metal values under a footprint.
    pub fn metal_under(&self, origin: (i32, i32), fp: (u32, u32)) -> i64 {
        self.queries.metal_under(origin, fp)
    }

    /// Whether a footprint covers any deposit cell (richer than plain ground).
    pub fn ore_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool {
        self.queries.ore_under(origin, fp)
    }

    pub fn height_at(&self, x: Fx, z: Fx) -> Fx {
        self.queries.height_at(x, z)
    }

    pub fn depth_at(&self, x: Fx, z: Fx) -> Fx {
        self.queries.depth_at(x, z)
    }

    /// World position of a footprint anchored at `anchor` (centre of the footprint, on the ground
    /// a building of it stands on).
    pub fn anchor_to_pos(&self, anchor: (i32, i32), fp: (u32, u32)) -> FxVec3 {
        self.queries.anchor_to_pos(anchor, fp)
    }
}
