//! Terrain resources: heightmap, tile map, tile atlas with per-tile mips, and chunked drawing.

use bytemuck::{Pod, Zeroable};
use glam::{UVec2, Vec2, Vec3};
use ta_formats::image::Palette;
use ta_formats::tnt::{TILE_SIZE, TntMap};
use wgpu::util::DeviceExt;
use crate::compiling::Pipelines as _;
use crate::gpu::CheckedBufferInit;

use crate::ground_cover::{PlainTiles, Standing};
use crate::ground_mesh::{Mesh, Part, Run, Sight};
use crate::ground_places::{self, Liquid, PaintedTiles, Place};
use crate::terrain_detail::WorldLook;
use crate::terrain_pads::GroundPad;
use crate::terrain_painting::{SmallTile, small_tile};
use crate::util::{linear_to_srgb, srgb_to_linear_lut};

/// Cells per chunk edge: the ground is culled, and its triangles made, chunk by chunk (see ground_mesh.rs).
pub const CHUNK_CELLS: u32 = 32;
/// Atlas mip levels stored (32 px down to 2 px per tile); from level 5 on the painting's (terrain_painting.rs).
const ATLAS_LEVELS: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct TerrainParams {
    cells: [u32; 2],
    tiles: [u32; 2],
    atlas_cols: u32,
    chunk_cells: u32,
    detail: f32,
    /// 1 where the tiles are shown as plating ([`TileLook::Plated`]): their alpha is then their height.
    plated: f32,
    /// The art's mip that the painting put together begins with (see terrain_painting.rs).
    painting_from: u32,
    /// The sea's level as drawn; 0: the map has none.
    sea: f32,
    _pad: [u32; 2],
}

/// How the map's tiles are shown (see [`TerrainGpu::show_tiles`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TileLook {
    /// As TA painted them.
    Painted,
    /// With TA's hair-like strands painted over (terrain_strands.rs).
    Combed,
    /// A metal world's, as plating (terrain_plating.rs).
    Plated,
}

/// CPU copy of the heightmap for picking and placement.
#[derive(Clone)]
pub struct HeightField {
    pub width: u32,
    pub height: u32,
    /// TA's heights (whole units), as the simulation has them.
    pub heights: Vec<u8>,
    /// The level its sea is drawn at: its own, or a little over it (see [`crate::water::drawn_sea`]).
    pub sea_level: f32,
    /// The heights the ground is drawn at (see [`crate::terrain_surface`]); empty: TA's.
    pub display: Vec<f32>,
}

impl HeightField {
    /// The sea's level as the map has it, a whole number as its heights are. (By that the land further out beyond the map
    /// has its seas: a lake of lava that only lies at the level would be one there.)
    pub(crate) fn level(&self) -> f32 {
        self.sea_level.floor()
    }

    /// Whether the ground of tile position (`tx`, `ty`), two cells a side, stands above the sea on average.
    pub(crate) fn tile_on_land(&self, tx: usize, ty: usize) -> bool {
        let h: f32 = (0..4).map(|k| self.heights.get((ty * 2 + k / 2) * self.width as usize + tx * 2 + k % 2).copied().unwrap_or(0) as f32).sum();
        h >= self.sea_level * 4.0
    }

    /// Height at a vertex of the cell grid as it is drawn (clamped at the edges).
    #[inline]
    pub fn vertex(&self, x: i32, z: i32) -> f32 {
        let x = x.clamp(0, self.width as i32 - 1) as u32;
        let z = z.clamp(0, self.height as i32 - 1) as u32;
        let i = (z * self.width + x) as usize;
        self.display.get(i).copied().unwrap_or_else(|| self.heights[i] as f32)
    }

    /// The highest ground as drawn.
    pub fn highest(&self) -> f32 {
        if self.display.is_empty() {
            return self.heights.iter().copied().max().unwrap_or(0) as f32;
        }
        self.display.iter().copied().fold(0.0, f32::max)
    }

    /// Ground height at a world position, exactly as the mesh is drawn (see [`cell_height`]).
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let (fx, fz) = (x / 16.0, z / 16.0);
        let (x0, z0) = (fx.floor(), fz.floor());
        let (cx, cz) = (x0 as i32, z0 as i32);
        let h = [self.vertex(cx, cz), self.vertex(cx + 1, cz), self.vertex(cx, cz + 1), self.vertex(cx + 1, cz + 1)];
        cell_height(h, fx - x0, fz - z0)
    }

    pub fn size_px(&self) -> Vec2 {
        Vec2::new(self.width as f32 * 16.0, self.height as f32 * 16.0)
    }

    /// Intersects a ray with the terrain by marching and refining. Returns the hit point.
    pub fn raycast(&self, origin: glam::Vec3, dir: glam::Vec3) -> Option<glam::Vec3> {
        let size = self.size_px();
        // Start where the ray enters the height band [0, 300].
        let mut t = if dir.y < -1e-5 { ((origin.y - 300.0) / -dir.y).max(0.0) } else { 0.0 };
        let step = 4.0;
        let mut prev_t = t;
        for _ in 0..20000 {
            let p = origin + dir * t;
            if p.y < -50.0 {
                break;
            }
            let inside = p.x >= -64.0 && p.z >= -64.0 && p.x <= size.x + 64.0 && p.z <= size.y + 64.0;
            if inside && p.y <= self.sample(p.x, p.z) {
                // Binary refinement between prev_t and t.
                let (mut lo, mut hi) = (prev_t, t);
                for _ in 0..16 {
                    let mid = 0.5 * (lo + hi);
                    let q = origin + dir * mid;
                    if q.y <= self.sample(q.x, q.z) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(origin + dir * hi);
            }
            prev_t = t;
            t += step;
        }
        None
    }
}

/// The current map's ground as it is drawn ([`HeightField::display`]), for what stands on it to
/// be drawn there (`ta_game::scene::drawn_ground`, which has only the simulation's world to go
/// on): set when a map's terrain is loaded and when it is edited.
static DRAWN: std::sync::RwLock<Option<std::sync::Arc<HeightField>>> = std::sync::RwLock::new(None);

fn set_drawn(field: &HeightField) {
    if let Ok(mut drawn) = DRAWN.write() {
        *drawn = Some(std::sync::Arc::new(field.clone()));
    }
}

/// [`set_drawn`] after the drawn heights of the vertices of `rect` alone changed (a building's
/// pad): those copied in place (a whole map's copy for each building would be a megabyte or so).
fn update_drawn(field: &HeightField, [x0, z0, x1, z1]: [u32; 4]) {
    let Ok(mut drawn) = DRAWN.write() else { return };
    let same = |d: &HeightField| d.width == field.width && d.height == field.height && d.display.len() == field.display.len() && d.heights == field.heights;
    if let Some(d) = drawn.as_mut().and_then(std::sync::Arc::get_mut).filter(|d| same(d)) {
        for z in z0..z1 {
            let row = (z * field.width) as usize;
            d.display[row + x0 as usize..row + x1 as usize].copy_from_slice(&field.display[row + x0 as usize..row + x1 as usize]);
        }
        return;
    }
    *drawn = Some(std::sync::Arc::new(field.clone()));
}

/// The ground's height at world (`x`, `z`) as it is drawn, on the map of `width` × `height`
/// cells whose terrain was loaded last; none when no such map's terrain is.
pub fn drawn_height(width: u32, height: u32, x: f32, z: f32) -> Option<f32> {
    let drawn = DRAWN.read().ok()?;
    drawn.as_ref().filter(|f| f.width == width && f.height == height && !f.display.is_empty()).map(|f| f.sample(x, z))
}

/// The ground as it is drawn ([`drawn_height`]'s), to sample many times over without asking
/// each time: what poses every unit of a battle at once takes it once. (Held only while it is
/// used: a building's pad changes it in place when nothing else holds it.)
pub fn drawn_field(width: u32, height: u32) -> Option<std::sync::Arc<HeightField>> {
    let drawn = DRAWN.read().ok()?;
    drawn.as_ref().filter(|f| f.width == width && f.height == height && !f.display.is_empty()).cloned()
}

/// Whether a cell with corner heights `[h00, h10, h01, h11]` is drawn split along its
/// (1,0)-(0,1) diagonal rather than (0,0)-(1,1): a steep cell (corners 16 units or more apart)
/// is split along the diagonal whose ends differ less, so a slope running across the other
/// diagonal is drawn as the straight slope it is, not as a step a cell (a cliff's lip running
/// from south-west to north-east was a staircase); gentle ground keeps the one split. The
/// terrain shaders (`split_flipped` in ground_mesh.wgsl) and TA Reborn's map generator
/// (`Field::sample_tri`) use the same rule. (The simulation keeps the one split: things
/// standing on a flipped cell are drawn at the drawn ground's height.)
pub fn split_flipped([h00, h10, h01, h11]: [f32; 4]) -> bool {
    let range = h00.max(h10).max(h01).max(h11) - h00.min(h10).min(h01).min(h11);
    range >= 16.0 && (h10 - h01).abs() < (h00 - h11).abs()
}

/// Height at fraction (`tx`, `tz`) of a cell with corner heights `[h00, h10, h01, h11]`, on the
/// two triangles it is drawn as (split as [`split_flipped`] says).
pub fn cell_height(h: [f32; 4], tx: f32, tz: f32) -> f32 {
    let [h00, h10, h01, h11] = h;
    if split_flipped(h) {
        if tx + tz <= 1.0 {
            h00 + (h10 - h00) * tx + (h01 - h00) * tz
        } else {
            h11 + (h01 - h11) * (1.0 - tx) + (h10 - h11) * (1.0 - tz)
        }
    } else if tx >= tz {
        h00 + (h10 - h00) * tx + (h11 - h10) * tz
    } else {
        h00 + (h11 - h01) * tx + (h01 - h00) * tz
    }
}

/// The key of a map's land (linear luminance): the log-average of its tiles' mean painted
/// luminance (`means`, by the tiles `shown` at each tile position) over those standing above the
/// sea, or over all of them on a map under water; and its colour balance, the mean of those
/// tiles' colours brought to luminance 1. What a world's colour grade draws towards its own key and
/// balance (`terrain_detail::WorldGrade`): the sea, painted dark, would make a coast look dimmer
/// than its land is.
fn land_key(field: &HeightField, shown: &[u16], means: &[[f32; 3]]) -> (f32, [f32; 3]) {
    let (tiles_x, tiles_y) = ((field.width / 2) as usize, (field.height / 2) as usize);
    // (Sums of ln luminance, of the colours, and counts: [under the sea, above it].)
    let mut sums = [(0.0f64, [0.0f64; 3], 0u32); 2];
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let c = shown.get(ty * tiles_x + tx).and_then(|&t| means.get(t as usize)).copied().unwrap_or([0.0; 3]);
            let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).max(1e-4);
            let s = &mut sums[usize::from(field.tile_on_land(tx, ty))];
            s.0 += (l as f64).ln();
            for (b, v) in s.1.iter_mut().zip(c) {
                *b += v as f64;
            }
            s.2 += 1;
        }
    }
    let (sum, balance, n) = if sums[1].2 > 0 {
        sums[1]
    } else {
        (sums[0].0 + sums[1].0, [0, 1, 2].map(|i| sums[0].1[i] + sums[1].1[i]), sums[0].2 + sums[1].2)
    };
    let l = 0.2126 * balance[0] + 0.7152 * balance[1] + 0.0722 * balance[2];
    if n == 0 || l <= 0.0 {
        return (0.05, [1.0; 3]);
    }
    ((sum / n as f64).exp() as f32, balance.map(|b| (b / l) as f32))
}

pub struct TerrainGpu {
    pub field: HeightField,
    /// Mean painted colour of the whole map (linear RGB).
    pub(crate) average_color: [f32; 3],
    /// The key of the map's land: the log-average luminance of its painted ground above the sea,
    /// and its colour balance (rgb at luminance 1; see [`land_key`]).
    pub(crate) land_key: f32,
    pub(crate) land_balance: [f32; 3],
    /// The heightmap (r = height / 255 per cell, g = under sea level), for the frame bind
    /// group's ground heights.
    pub(crate) height_view: wgpu::TextureView,
    /// Mean painted colour of each 32 px tile, indexed by map tile position (an sRGB texture),
    /// for the particles that take the ground's colour.
    pub(crate) tile_colors: wgpu::TextureView,
    /// Whether the map has ground under sea level, i.e. whether a sea may continue beyond it.
    pub(crate) sea_beyond: bool,
    /// What lies round the map, for the ground beyond it (see surroundings.rs), and its shape
    /// kept here for what comes down on that ground ([`TerrainGpu::land_beyond`]).
    around: wgpu::Buffer,
    around_shape: [[f32; 4]; crate::surroundings::AROUND],
    bind_group: wgpu::BindGroup,
    /// The triangles it is drawn in, and of those this frame's, in the order they are drawn in, by the kind of ground they
    /// are; and those of the reflection.
    mesh: Mesh,
    drawn: Vec<(GroundKind, Vec<Run>)>,
    reflected: Vec<Run>,
    chunks: UVec2,
    /// Highest vertex of each chunk (row-major): chunks entirely under the sea mirror nothing.
    chunk_tops: Vec<u8>,
    /// Where its ground lies, square by square, row by row (ground_places.rs), and how often that changed; what its sea is
    /// drawn as, and the painted land's and sea's colours they were told by (as the shaders have them,
    /// `PaintedSea::shore_uniforms`).
    places: Vec<Place>,
    /// The places that any of it lies in.
    there: Vec<Place>,
    told: u32,
    liquid: Liquid,
    painted: Option<[Vec3; 2]>,
    /// Which chunks have a square by a shore (row-major).
    by_shore: Vec<bool>,
    /// Map overlay colours, one RGBA texel per heightmap cell (see `set_overlay`).
    overlay: wgpu::Texture,
    cells: (u32, u32),
    /// What the map editor's in-place updates need (see [`TerrainGpu::update_heights`]).
    edit: TerrainEdit,
    /// The ground levelled under buildings (see [`TerrainGpu::add_pads`]).
    pads: crate::terrain_pads::Pads,
    /// The ground at large (see ground_cover.rs).
    cover: GroundCover,
}

/// What the ground at large is worked out from beside the land itself, and how much of it is to be worked
/// out (again) before the next frame ([`TerrainGpu::lay_cover`]).
struct GroundCover {
    plain: PlainTiles,
    look: WorldLook,
    /// The world's weights for grass and snow.
    grass: f32,
    snow: f32,
    /// The floor of the woods and the stones round the rocks, at each vertex.
    woods: Vec<f32>,
    stones: Vec<f32>,
    /// The vertices it is out of date for, area by area (`[x0, z0, x1, z1)`), and those a building levelled, where
    /// only what lies on the ground changes (`ground_cover::lies`).
    stale: Vec<[u32; 4]>,
    levelled: Vec<[u32; 4]>,
}

/// What laying or taking up pads changed (see [`TerrainGpu::add_pads`]): the ground's area
/// (world units: x0, z0, x1, z1) and the highest pad laid.
#[derive(Clone, Copy, Debug)]
pub struct PadChange {
    pub area: [f32; 4],
    pub top: f32,
}

/// The textures an edited map changes, and the CPU copies their mips are made from.
struct TerrainEdit {
    heightmap: wgpu::Texture,
    /// The heightmap's levels (drawn height / 255, under-sea mask) as uploaded.
    height_mips: Vec<(u32, u32, Vec<f32>)>,
    /// Whether the drawn heights are a metal or urban world's (see `set_built`).
    built: bool,
    /// The map's void cells (TA's impassable cells, `FEATURE_VOID`), whether its world is one in space (see
    /// `set_space`), and whether any of them are drawn as nothing then.
    void: Vec<bool>,
    sky: bool,
    space: bool,
    /// Its vertices' [`void_marks`], once it is, and whether they are those of a `built` world.
    marks: Vec<f32>,
    marks_built: bool,
    /// The tile atlas, its tiles a row, and what showing the tiles otherwise than painted needs (see
    /// `show_tiles`): the tiles (palette indices) and the palette, the tile shown at each tile
    /// position, and the tiles whose strands are painted over (once asked for).
    atlas: wgpu::Texture,
    atlas_cols: u32,
    tiles: Vec<[u8; TILE_SIZE * TILE_SIZE]>,
    palette: Palette,
    shown: Vec<u16>,
    strands: Option<Vec<(u32, Box<crate::terrain_strands::TilePixels>)>>,
    /// The tiles as plating (once asked for), how they are shown now, and the shaders' word on it.
    plates: Option<Vec<crate::terrain_plating::PlateTexels>>,
    look: TileLook,
    params: wgpu::Buffer,
    occlusion: wgpu::Texture,
    /// The relief's ambient occlusion as baked (each vertex's sky visibility), which shares
    /// `occlusion` with the shores (see `water::shores`).
    visibility: Vec<u8>,
    tile_map: wgpu::Texture,
    /// The painting put together, from a quarter of its size down to one texel.
    painting: crate::terrain_painting::Painting,
    /// Mean colour of every tile (linear RGB).
    tile_means: Vec<[f32; 3]>,
    /// The painting's levels from a texel a tile on (linear RGB) as uploaded.
    avg_levels: Vec<(u32, u32, Vec<[f32; 3]>)>,
}

/// What the shader of a stretch of ground has in it of the map's sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sea {
    /// All there is: shores as TA painted them, its bed however deep, the melt of a lava world.
    Any,
    /// Its shores drawn (see "The shore as drawn" in water_common.wgsl), not as TA painted them: for what has one near.
    /// (A lava world's never are.)
    Drawn,
    /// Nothing: the ground is dry, and none of it is near ([`Place::Dry`]).
    None,
    /// The ground lies so deep in it that nothing of what it is made of shows ([`Place::Deep`]).
    Deep,
}

/// What a stretch of ground is, as far as its shader goes: what only some of it needs is in the code of
/// that kind's pipelines alone (see [`shader_source_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroundKind {
    /// It lies beyond the map's edges (the skirt, sky.rs: the same fragment shader, the skirt mesh's
    /// vertices); the map's own ground has none that does.
    pub beyond: bool,
    pub sea: Sea,
    /// It is a metal world's, shown as plating (see terrain_plating.rs).
    pub plated: bool,
    /// It is seen from so far off that nothing of what it is made of shows ([`crate::ground_mesh::Seen::afar`]).
    pub afar: bool,
    /// It is that of rocks adrift in space ([`TerrainGpu::in_space`]): their edges are ragged, and what is built across
    /// the void is of steel. (No ground lies beyond such a map.)
    pub space: bool,
}

impl GroundKind {
    /// The map's own ground, with all that any of it needs but shores drawn and plating.
    pub(crate) const PLAIN: GroundKind = GroundKind { beyond: false, sea: Sea::Any, plated: false, afar: false, space: false };

    /// Every kind there is a shader for.
    pub(crate) fn all() -> Vec<GroundKind> {
        let plain = GroundKind::PLAIN;
        // (The deep's bed is the same on a metal world, and from however far; few maps in space have a sea.)
        let mut all = vec![GroundKind { space: true, ..plain }, GroundKind { space: true, sea: Sea::None, ..plain }, GroundKind { sea: Sea::Deep, ..plain }];
        for sea in [Sea::Any, Sea::Drawn, Sea::None] {
            for (beyond, afar) in [(false, false), (true, false), (false, true)] {
                all.extend([false, true].map(|plated| GroundKind { beyond, sea, plated, afar, space: false }));
            }
        }
        all
    }

    /// The map's ground with all in it that any of it may need, but shores drawn; `space`, a map's adrift in it.
    pub(crate) fn whole(shown: &GroundShown, space: bool) -> GroundKind {
        GroundKind { sea: if shown.sea { Sea::Any } else { Sea::None }, plated: shown.plated && !space, space, ..GroundKind::PLAIN }
    }

    /// The map's ground that lies in `place`, seen from `afar` or from nearer.
    fn lying(place: Place, afar: bool, shown: &GroundShown, space: bool) -> GroundKind {
        let whole = GroundKind { afar: afar && !space, ..GroundKind::whole(shown, space) };
        match place {
            _ if space => whole,
            Place::Dry => GroundKind { sea: Sea::None, ..whole },
            Place::Shore if shown.shores => GroundKind { sea: Sea::Drawn, ..whole },
            Place::Deep if shown.murky => GroundKind { sea: Sea::Deep, ..GroundKind::PLAIN },
            _ => whole,
        }
    }

    /// Whether another kind draws the same ground as well, though not as fast: what it is for is then not waited for.
    pub(crate) fn leaner(self) -> bool {
        !self.space && (self.afar || matches!(self.sea, Sea::None | Sea::Deep))
    }

    /// The kinds that may draw its ground until it is there itself, the best of them first. The first two draw it just the
    /// same; those after them as TA painted it, without plating.
    fn instead(self) -> [GroundKind; 4] {
        let near = GroundKind { afar: false, ..self };
        let whole = GroundKind { sea: if self.sea == Sea::Drawn { Sea::Drawn } else { Sea::Any }, ..near };
        [near, whole, GroundKind { plated: false, ..near }, GroundKind { plated: false, ..whole }]
    }

    /// Its name, for its pipeline's label and its shader's in the tests.
    pub(crate) fn name(self) -> String {
        let sea = match self.sea {
            Sea::Any => "",
            Sea::Drawn => "_shores",
            Sea::None => "_dry",
            Sea::Deep => "_deep",
        };
        let told = [(self.space, "_space"), (self.beyond, "_far"), (true, sea), (self.plated, "_plated"), (self.afar, "_afar")];
        told.iter().filter(|(is, _)| *is).fold("terrain".to_owned(), |name, (_, word)| name + word)
    }
}

/// How a frame shows the map's ground.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GroundShown {
    /// It has a sea, of water or of lava.
    pub sea: bool,
    /// Its shores are drawn, not as TA painted them.
    pub shores: bool,
    /// It is a metal world's, shown as plating.
    pub plated: bool,
    /// Its void is the sky's, not as TA painted it.
    pub open: bool,
    /// The deep's murk hides its bed (it does, but where the water's caustics are turned down).
    pub murky: bool,
}

/// Pipelines by the kind of ground they draw.
type ByKind = Vec<(GroundKind, std::sync::Arc<crate::util::Later<wgpu::RenderPipeline>>)>;

pub struct TerrainPipeline {
    pub layout: wgpu::BindGroupLayout,
    /// The scene pass's, one for each [`GroundKind`]: the plain ones and, but on Direct3D 12, the shores'
    /// are made with the renderer, the rest for the first map that needs them ([`crate::Renderer::make_ground`]), and
    /// those that only draw faster what others draw as well beside its first frames ([`crate::Renderer::want_ground`]).
    scene: ByKind,
    /// The map's ground and the ground beyond it mirrored in the water (reflection.rs): only what
    /// stands above it, its shores as TA painted them.
    pub(crate) reflection: wgpu::RenderPipeline,
    pub(crate) skirt_reflection: wgpu::RenderPipeline,
    /// Ray tracing's depth prepass (raytrace.rs): the map's ground, depth only, single-sampled; and a world's in
    /// space, made for the first one.
    pub(crate) prepass: Option<wgpu::RenderPipeline>,
    space_prepass: Option<std::sync::Arc<crate::util::Later<wgpu::RenderPipeline>>>,
    /// The ground's detail materials (group 2 of the terrain's pipelines).
    pub detail: wgpu::BindGroup,
}

/// Terrain shader: shared terrain bindings and sampling, noise, procedural water (the sea
/// bed's caustics, shoreline foam), then the terrain and skirt entry
/// points. `common.wgsl` is prepended by [`crate::util::shader`].
///
/// The terrain shader for one kind of ground: with what only the ground beyond the map's edges needs,
/// or its shores drawn, or a metal world's plating, or a world in space, or without; and without what ground with no water
/// near never shows, nor the bed of the deep, nor any ground from afar. Only the pipelines that need it carry
/// that code: a fragment shader runs as slowly as its longest path makes it, however rarely taken (what may be needed at
/// its worst is kept free for every pixel), and the map's ground drew some tenth slower for the far land's, again for the
/// shores' and a twentieth for the plating's; dry ground a quarter slower for the sea's.
pub(crate) fn shader_source_for(kind: GroundKind) -> String {
    shader_with(kind, false)
}

/// The same, or with `rock` the shader of the crags set into its hills (crags.rs).
pub(crate) fn shader_with(GroundKind { beyond, sea, plated, afar, space }: GroundKind, rock: bool) -> String {
    let (shores, water, deep) = (sea == Sea::Drawn, sea != Sea::None, sea == Sea::Deep);
    format!(
        "const FAR_LAND: bool = {beyond};\nconst SHORES: bool = {shores};\nconst WATER: bool = {water};\nconst DEEP: bool = {deep};\nconst AFAR: bool = {afar};\nconst PLATED: bool = {plated};\nconst SPACE: bool = {space};\nconst ROCKWORK: bool = {rock};\n{}\n{}\n{}\n{}\n{}\n{}",
        crate::ground_mesh::shader_constants() + crate::wgsl!("ground_mesh.wgsl"),
        crate::wgsl!("terrain_common.wgsl"),
        crate::wgsl!("noise.wgsl"),
        crate::wgsl!("water_common.wgsl"),
        crate::wgsl!("terrain.wgsl"),
        if rock { crate::wgsl!("crags.wgsl") } else { "" }
    )
}

/// Box-filtered mip chain of a `width` x `height` image of `channels` interleaved bytes per
/// texel, level 0 first (odd edges reuse their last texel).
pub(crate) fn byte_mips(width: u32, height: u32, channels: usize, level0: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![(width, height, level0.to_vec())];
    while let Some(&(w, h, ref src)) = levels.last().filter(|(w, h, _)| *w > 1 || *h > 1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut dst = vec![0u8; (nw * nh) as usize * channels];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..channels {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                        sum += src[(sy * w + sx) as usize * channels + c] as u32;
                    }
                    dst[(y * nw + x) as usize * channels + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push((nw, nh, dst));
    }
    levels
}

/// Uploads tile `t`'s pixels (sRGB) into the atlas (`cols` tiles a row), all its levels; those of them that the
/// painting is put together from.
fn upload_tile(queue: &wgpu::Queue, atlas: &wgpu::Texture, cols: u32, t: u32, pixels: &crate::terrain_strands::TilePixels) -> SmallTile {
    let lut = srgb_to_linear_lut();
    let mut own: Vec<Vec<u8>> = Vec::with_capacity(ATLAS_LEVELS as usize);
    let mut level: Vec<[f32; 3]> = pixels.iter().map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]).collect();
    for l in 0..ATLAS_LEVELS {
        let ts = (TILE_SIZE as u32) >> l;
        if l > 0 {
            let src = ts * 2;
            level = (0..ts * ts)
                .map(|i| {
                    let (x, y) = (i % ts, i / ts);
                    let at = |dx: u32, dy: u32| level[((y * 2 + dy) * src + x * 2 + dx) as usize];
                    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                    std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) * 0.25)
                })
                .collect();
        }
        let bytes: Vec<u8> = level.iter().flat_map(|c| [linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255]).collect();
        write_packed(queue, atlas, l, [(t % cols) * ts, (t / cols) * ts, (t % cols + 1) * ts, (t / cols + 1) * ts], &bytes, 4);
        own.push(bytes);
    }
    small_tile(|l, i| std::array::from_fn(|k| own[l as usize][i * 4 + k]))
}

/// Uploads all `count` tiles' texels (sRGB, the alpha as it is) into the atlas (`cols` tiles a row), all its
/// levels, a row of tiles at a time on every core; their mean colours (linear), and those of their levels that the
/// painting is put together from.
fn fill_atlas(queue: &wgpu::Queue, atlas: &wgpu::Texture, cols: u32, count: usize, texels: impl Fn(usize) -> crate::terrain_plating::PlateTexels + Sync) -> (Vec<[f32; 3]>, Vec<SmallTile>) {
    use rayon::prelude::*;
    let lut = srgb_to_linear_lut();
    let (cols, tile) = (cols as usize, TILE_SIZE);
    let rows = count.div_ceil(cols);
    // (A row's levels one after another, and its tiles' means.)
    let made: Vec<(Vec<Vec<u8>>, Vec<[f32; 3]>)> = (0..rows)
        .into_par_iter()
        .map(|row| {
            let mut levels: Vec<Vec<u8>> = (0..ATLAS_LEVELS).map(|l| vec![0u8; cols * (tile >> l) * (tile >> l) * 4]).collect();
            let mut means = Vec::with_capacity(cols);
            for col in 0..cols.min(count - row * cols) {
                let mut level: Vec<[f32; 4]> = texels(row * cols + col).iter().map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize], p[3] as f32]).collect();
                for l in 0..=ATLAS_LEVELS {
                    let size = tile >> l;
                    if l > 0 {
                        level = (0..size * size)
                            .map(|i| {
                                let at = |dx: usize, dy: usize| level[(i / size * 2 + dy) * size * 2 + i % size * 2 + dx];
                                let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                                std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) * 0.25)
                            })
                            .collect();
                    }
                    if l == ATLAS_LEVELS {
                        means.push([level[0][0], level[0][1], level[0][2]]);
                        break;
                    }
                    for (y, line) in level.chunks_exact(size).enumerate() {
                        let o = (y * cols * size + col * size) * 4;
                        for (out, c) in levels[l as usize][o..o + size * 4].chunks_exact_mut(4).zip(line) {
                            out.copy_from_slice(&[linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), (c[3] + 0.5) as u8]);
                        }
                    }
                }
            }
            (levels, means)
        })
        .collect();
    for l in 0..ATLAS_LEVELS {
        let size = (tile >> l) as u32;
        let bytes: Vec<u8> = made.iter().flat_map(|(levels, _)| &levels[l as usize]).copied().collect();
        write_packed(queue, atlas, l, [0, 0, cols as u32 * size, rows as u32 * size], &bytes, 4);
    }
    // (Each tile's own texels out of its row's.)
    let small = (0..count)
        .into_par_iter()
        .map(|t| {
            let (levels, _) = &made[t / cols];
            small_tile(|l, i| {
                let size = tile >> l;
                let at = (i / size * cols * size + t % cols * size + i % size) * 4;
                std::array::from_fn(|k| levels[l as usize][at + k])
            })
        })
        .collect();
    (made.into_iter().flat_map(|(_, means)| means).collect(), small)
}

/// How far (cells) a change to TA's heights changes the drawn ones (the smoothing's passes and
/// the spline's reach, see terrain_surface.rs).
const DRAWN_REACH: u32 = 27;

/// The heightmap texture's texels: each vertex's drawn height / 255 and whether it lies under
/// the sea (1).
pub(crate) fn height_texels(display: &[f32], sea: f32) -> Vec<f32> {
    display.iter().flat_map(|&h| [h / 255.0, if h < sea { 1.0 } else { 0.0 }]).collect()
}

/// On a world in space: how far below what is built across the void (see [`bridges`]) its sides are
/// drawn, and what a void vertex is marked with in the heightmap's second channel, over the under-sea
/// mask: the terrain's vertex shader (`vs_main`) leaves out the triangles whose three corners are all
/// void. (By the triangle, not by the cell: beside a rock's edge that runs aslant half a cell of nothing
/// hung under every step of it, a row of teeth.) [`BUILT_MARK`] is added to it by what is built.
pub const VOID_SLAB: f32 = 30.0;
pub const VOID_MARK: f32 = 2.0;
pub const BUILT_MARK: f32 = 4.0;

/// How thick a rock is drawn at its edge over the void at vertex (`x`, `z`): between 22 and 66 units, wandering
/// from place to place, so that it ends below as broken as above.
fn rock_slab(x: i64, z: i64) -> f32 {
    let at = |x: i64, z: i64| {
        let v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
        let v = (v ^ v >> 15).wrapping_mul(0x2C1B_3C6D);
        ((v ^ v >> 13) & 0xFFFF) as f32 / 65535.0
    };
    // (Forms some five cells wide, and each cell's own.)
    let (cx, cz) = (x.div_euclid(5), z.div_euclid(5));
    let (s, t) = (x.rem_euclid(5) as f32 / 5.0, z.rem_euclid(5) as f32 / 5.0);
    let (s, t) = (s * s * (3.0 - 2.0 * s), t * t * (3.0 - 2.0 * t));
    let row = |z: i64| at(cx, z) + (at(cx + 1, z) - at(cx, z)) * s;
    22.0 + 34.0 * (row(cz) + (row(cz + 1) - row(cz)) * t) + 10.0 * at(x + 7919, z)
}

/// The patches of void of a metal world that are open, of its `void` cells (`w` x `h`): those painted `black` for the most
/// part, as space is. TA's designers marked the rims of shafts, the slopes of walls and whole lower decks as void too, to
/// keep units off them, and painted them in full: those are as much there as the rest of the map. (Of the void of TA's own
/// metal worlds next to none is open.)
fn open_void(void: &[bool], w: usize, h: usize, mut black: impl FnMut(usize) -> bool) -> Vec<bool> {
    let mut open = void.to_vec();
    let mut seen = vec![false; w * h];
    let mut patch = Vec::new();
    for from in (0..w * h).filter(|&k| void[k]) {
        if std::mem::replace(&mut seen[from], true) {
            continue;
        }
        patch.clear();
        patch.push(from);
        let (mut at, mut dark) = (0, 0);
        while let Some(&k) = patch.get(at) {
            at += 1;
            dark += black(k) as usize;
            for n in ground_round(|k| void[k], (k % w) as i64, (k / w) as i64, w as i64, h as i64) {
                if !std::mem::replace(&mut seen[n], true) {
                    patch.push(n);
                }
            }
        }
        if dark * 4 < patch.len() * 3 {
            patch.iter().for_each(|&k| open[k] = false);
        }
    }
    open
}

/// What is built across the void, as far as a map tells: ground no wider than a bridge, void on both its sides, its
/// edges straight for eight cells or more (along the map's axes or aslant). No rock is as straight.
fn bridges(void: &[bool], w: usize, h: usize) -> Vec<bool> {
    const WIDE: usize = 14;
    const LONG: usize = 8;
    let mut built = vec![false; w * h];
    // (Along x, then along z; `at` the vertex `k` along and `j` across.)
    for (along, across, turned) in [(w, h, false), (h, w, true)] {
        let at = |k: usize, j: usize| if turned { k * w + j } else { j * w + k };
        // The narrow stretches of ground across at each place along: from where to where.
        let runs: Vec<Vec<(i64, i64)>> = (0..along)
            .map(|k| {
                let mut list = Vec::new();
                let mut from = None;
                for j in 1..across {
                    let (now, before) = (void[at(k, j)], void[at(k, j - 1)]);
                    if before && !now {
                        from = Some(j);
                    } else if now && !before && let Some(a) = from.take() && j - a <= WIDE * 3 / 2 {
                        list.push((a as i64, j as i64));
                    }
                }
                list
            })
            .collect();
        for lean in [0i64, 1, -1] {
            // (Those aslant are found along x alone: they are the same along z.)
            if lean != 0 && turned {
                continue;
            }
            let wide = if lean == 0 { WIDE } else { WIDE * 3 / 2 } as i64;
            let mut k = 0;
            // How long each stretch runs on straight: counted from its first place along.
            let mut seen: Vec<Vec<bool>> = runs.iter().map(|r| vec![false; r.len()]).collect();
            while k < along {
                for n in 0..runs[k].len() {
                    if seen[k][n] || runs[k][n].1 - runs[k][n].0 > wide {
                        continue;
                    }
                    let mut chain = vec![(k, runs[k][n])];
                    seen[k][n] = true;
                    while let Some(&(at, (a, b))) = chain.last()
                        && let Some(m) = runs.get(at + 1).and_then(|r| r.iter().position(|&r| r == (a + lean, b + lean)))
                    {
                        seen[at + 1][m] = true;
                        chain.push((at + 1, runs[at + 1][m]));
                    }
                    if chain.len() >= LONG {
                        for (k, (a, b)) in chain {
                            (a..b).for_each(|j| built[at(k, j as usize)] = true);
                        }
                    }
                }
                k += 1;
            }
        }
    }
    built
}

/// The marks of a world in space's vertices (`void`, the void cells of its `w` x `h`): 0, [`VOID_MARK`] on the
/// void, [`BUILT_MARK`] more on what is built across it and on the void beside that. (A metal world, `metal`, is all
/// built, its shafts cut square: nothing there is told from anything.)
fn void_marks(void: &[bool], w: usize, h: usize, metal: bool) -> Vec<f32> {
    if metal {
        return void.iter().map(|&v| if v { VOID_MARK } else { 0.0 }).collect();
    }
    let built = bridges(void, w, h);
    let (wi, hi) = (w as i64, h as i64);
    (0..w * h)
        .map(|i| {
            if !void[i] {
                return if built[i] { BUILT_MARK } else { 0.0 };
            }
            let round = ground_round(|k| !void[k], (i % w) as i64, (i / w) as i64, wi, hi);
            let (n, laid) = round.fold((0, 0), |(n, laid), k| (n + 1, laid + built[k] as i32));
            VOID_MARK + if laid * 2 > n { BUILT_MARK } else { 0.0 }
        })
        .collect()
}

/// The quarter of a tile that cell `k` of a map `w` cells wide shows (`shown`, the tile at each place of it): the tile, and
/// which of its four.
fn cell_quarter(shown: &[u16], w: usize, k: usize) -> Option<(usize, usize)> {
    let (x, z) = (k % w, k / w);
    shown.get(z / 2 * (w / 2) + x / 2).map(|&tile| (tile as usize, z % 2 * 2 + x % 2))
}

/// How light a quarter of a tile is painted: its pixels' mean, 0 to 255.
fn quarter_light(tile: &[u8; TILE_SIZE * TILE_SIZE], quarter: usize, palette: &Palette) -> f32 {
    const SIDE: usize = TILE_SIZE / 2;
    let sum: u32 = (0..SIDE * SIDE)
        .map(|i| palette.rgb(tile[(quarter / 2 * SIDE + i / SIDE) * TILE_SIZE + quarter % 2 * SIDE + i % SIDE]))
        .map(|rgb| rgb.iter().map(|&c| c as u32).sum::<u32>())
        .sum();
    sum as f32 / (3 * SIDE * SIDE) as f32
}

/// Painted no lighter than this, a cell shows space: black, with a star or two.
const BLACK: f32 = 16.0;

/// The vertices round (`x`, `z`) that `ground` says are ground.
fn ground_round(ground: impl Fn(usize) -> bool, x: i64, z: i64, w: i64, h: i64) -> impl Iterator<Item = usize> {
    [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
        .into_iter()
        .map(move |(dx, dz)| ((z + dz).clamp(0, h - 1) * w + (x + dx).clamp(0, w - 1)) as usize)
        .filter(move |&k| ground(k))
}

/// A world in space's ground (`drawn`, the heights as drawn, `w` x `h` vertices, the first of them the map's vertex
/// `first`; `marks`, theirs, see [`void_marks`]): each void vertex beside the rock drawn a slab's thickness below the
/// rock round it (the rock's edge a slab, not dropping to the void's own height).
fn space_ground(drawn: &mut [f32], marks: &[f32], w: usize, h: usize, first: [u32; 2], metal: bool) {
    let rock = drawn.to_vec();
    let is_void = |k: usize| marks[k] % BUILT_MARK >= VOID_MARK;
    for i in (0..w * h).filter(|&i| is_void(i)) {
        let (x, z) = (i % w, i / w);
        let (sum, n) = ground_round(|k| !is_void(k), x as i64, z as i64, w as i64, h as i64).fold((0.0f32, 0.0f32), |(sum, n), k| (sum + rock[k], n + 1.0));
        if n > 0.0 {
            drawn[i] = sum / n - if metal || marks[i] > BUILT_MARK { VOID_SLAB } else { rock_slab(first[0] as i64 + x as i64, first[1] as i64 + z as i64) };
        }
    }
}

/// Box-filtered mip chain of a `width` x `height` image of `channels` interleaved floats per
/// texel, level 0 first (as [`byte_mips`]).
pub(crate) fn float_mips(width: u32, height: u32, channels: usize, level0: &[f32]) -> Vec<(u32, u32, Vec<f32>)> {
    let mut levels = vec![(width, height, level0.to_vec())];
    while let Some(&(w, h, _)) = levels.last().filter(|(w, h, _)| *w > 1 || *h > 1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        levels.push((nw, nh, vec![0.0; (nw * nh) as usize * channels]));
    }
    update_float_mips(&mut levels, channels, [0, 0, width, height]);
    levels
}

/// Refilters the coarser levels of `levels` (as [`float_mips`] made them) under `rect` of level
/// 0; returns the rectangle changed at each level.
fn update_float_mips(levels: &mut [(u32, u32, Vec<f32>)], channels: usize, rect: [u32; 4]) -> Vec<[u32; 4]> {
    let mut rects = vec![rect];
    for level in 1..levels.len() {
        let (pw, ph) = (levels[level - 1].0, levels[level - 1].1);
        let (lw, lh) = (levels[level].0, levels[level].1);
        let r = parent_rect(rects[level - 1], lw, lh);
        let (upper, lower) = levels.split_at_mut(level);
        let (src, dst) = (&upper[level - 1].2, &mut lower[0].2);
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                for c in 0..channels {
                    let mut sum = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(pw - 1), (y * 2 + dy).min(ph - 1));
                        sum += src[(sy * pw + sx) as usize * channels + c];
                    }
                    dst[(y * lw + x) as usize * channels + c] = sum * 0.25;
                }
            }
        }
        rects.push(r);
    }
    rects
}

/// Writes the drawn heights of the vertices of `rect` (`[x0, z0, x1, z1)` of `display`, `width`
/// a row) into the heightmap's levels (level 0 as [`height_texels`] lays it out) and filters the
/// coarser ones again; the rectangle changed at each level. The void's vertices in space keep
/// their [`VOID_MARK`], and what is built there its own: which they are is the map's void, not its
/// heights (see [`TerrainGpu::redraw`]).
fn update_height_mips(levels: &mut [(u32, u32, Vec<f32>)], display: &[f32], width: u32, rect: [u32; 4], sea: f32) -> Vec<[u32; 4]> {
    let [x0, z0, x1, z1] = rect;
    for z in z0..z1 {
        for x in x0..x1 {
            let i = (z * width + x) as usize;
            let d = display[i];
            let texel = &mut levels[0].2[i * 2..i * 2 + 2];
            texel[0] = d / 255.0;
            if texel[1] < VOID_MARK {
                texel[1] = if d < sea { 1.0 } else { 0.0 };
            }
        }
    }
    update_float_mips(levels, 2, rect)
}

/// `values` as half floats (little-endian), rounded to the nearest.
/// The heightmap's floats (a height over 255, the under-sea mark) as half-precision bits, each
/// the largest half not above it: a half holds a height to 0.12 units at worst (heights from 128
/// up), and rounded to the nearest the ground levelled under a building (`terrain_pads`, at its
/// base) could be drawn up to 0.06 over the base, through the faces of the building lifted 0.06
/// over it (an air plant's runway, `model::lift_ground_pads`), which flickered. Rounded down the
/// ground is never over what it is meant to be at: lower by 0.12 at most, which nothing sees.
pub(crate) fn halves(values: &[f32]) -> Vec<u8> {
    use rayon::prelude::*;
    // (A big map's heightmap is millions of them: on every core.)
    const RUN: usize = 1 << 14;
    let mut out = vec![0u8; values.len() * 2];
    out.par_chunks_mut(RUN * 2).zip(values.par_chunks(RUN)).for_each(|(out, values)| {
        for (out, &v) in out.as_chunks_mut::<2>().0.iter_mut().zip(values) {
            *out = half_bits_floor(v).to_le_bytes();
        }
    });
    out
}

/// Height `h` as the card has it: see [`halves`].
pub(crate) fn card_height(h: f32) -> f32 {
    let x = h / 255.0;
    // (A half keeps ten bits of the mantissa: the largest not above a number over nothing is that with the others off.)
    if x >= 1.0 / 16384.0 { f32::from_bits(x.to_bits() & !0x1FFF) * 255.0 } else { half_value(half_bits_floor(x)) * 255.0 }
}

/// `x` (0 or a normal number below 65504) as the bits of the largest half-precision number not
/// above it.
fn half_bits_floor(x: f32) -> u16 {
    let bits = half_bits(x);
    if half_value(bits) <= x {
        return bits;
    }
    // (The next half down: the bits of halves of one sign are in order of size, from zero out.)
    match bits {
        0 => 0x8001,
        0x8000.. => bits + 1,
        _ => bits - 1,
    }
}

/// The number half-precision `bits` hold (normal numbers and zero, as [`half_bits`] writes).
fn half_value(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (e, m) = (((bits >> 10) & 0x1F) as i32, (bits & 0x3FF) as f32);
    let magnitude = if e == 0 { m / 1024.0 * 2f32.powi(-14) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    sign * magnitude
}

/// `x` (0 or a normal number below 65504) as IEEE half-precision bits, rounded to the nearest
/// (a carry out of the mantissa raises the exponent, as it should).
fn half_bits(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return sign;
    }
    if exp >= 31 {
        return sign | 0x7BFF;
    }
    let mantissa = (bits & 0x7F_FFFF) + 0x1000;
    sign | (((exp as u32) << 10) + (mantissa >> 13)).min(0x7BFF) as u16
}

/// Uploads the texels of `rect` of a level `width` wide holding `channels` floats a texel, as
/// half floats.
fn write_float_region(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, width: u32, data: &[f32], channels: usize, rect: [u32; 4]) {
    let [x0, y0, x1, y1] = rect;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let mut packed = Vec::with_capacity((x1 - x0) as usize * (y1 - y0) as usize * channels * 2);
    for y in y0..y1 {
        let start = (y * width + x0) as usize * channels;
        packed.extend(halves(&data[start..start + (x1 - x0) as usize * channels]));
    }
    write_packed(queue, texture, level, rect, &packed, channels as u32 * 2);
}

/// Which layer of the occlusion's texture has the ground's normals.
const NORMALS: u32 = 4;

/// The ground's normals at the vertices of `rect` (`[x0, z0, x1, z1)`) of a map `w` by `h`, as `ground_normal` in
/// terrain_common.wgsl reads them: where each, seen from the lowest point of a ball it is a point of, lies on the ball's
/// middle plane, x and z in sixteen bits each. (The ground's triangles are as large as it is even, ground_mesh.rs: its
/// light cannot go by their corners.) They are the slopes over two cells, the land carried on as its mirror image beyond
/// the west and the north edges, as the ground beyond them is; past the east and south edges the last vertex repeats.
pub(crate) fn normals(heights: &[f32], w: u32, h: u32, [x0, z0, x1, z1]: [u32; 4]) -> Vec<[u8; 4]> {
    use rayon::prelude::*;
    let at = |x: u32, z: u32| heights[(z.min(h - 1) * w + x.min(w - 1)) as usize];
    let normal = |x: u32, z: u32| {
        let (dx, dz) = (at(x.abs_diff(1), z) - at(x + 1, z), at(x, z.abs_diff(1)) - at(x, z + 1));
        let long = (dx * dx + dz * dz + 32.0 * 32.0).sqrt() + 32.0;
        let [a, b] = [dx, dz].map(|d| ((d / long * 0.5 + 0.5) * 65535.0).round() as u16).map(u16::to_be_bytes);
        [a[0], a[1], b[0], b[1]]
    };
    let across = (x1 - x0) as usize;
    let mut out = vec![[0; 4]; across * (z1 - z0) as usize];
    let row = |(z, row): (usize, &mut [[u8; 4]])| row.iter_mut().zip(x0..).for_each(|(n, x)| *n = normal(x, z0 + z as u32));
    // (A whole map's on every core; a building's sooner than the others wake.)
    if out.len() > 1 << 15 { out.par_chunks_mut(across).enumerate().for_each(row) } else { out.chunks_mut(across.max(1)).enumerate().for_each(row) }
    out
}

/// What the ground's pipelines are made with.
#[derive(Clone)]
struct GroundPipelines {
    device: wgpu::Device,
    layout: wgpu::PipelineLayout,
    hdr_format: wgpu::TextureFormat,
    samples: u32,
}

/// A chunk an instance: how the water is drawn.
pub(crate) const CHUNK_INSTANCES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 8,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Uint32x2],
};

impl GroundPipelines {
    fn shader(&self, kind: GroundKind) -> wgpu::ShaderModule {
        crate::util::shader(&self.device, &kind.name(), &shader_source_for(kind))
    }

    /// A pipeline of the scene pass, or with `mirrored` of the reflection pass, for the map's ground or
    /// (`skirt`) for the ground beyond it, whose shader `shader` is. The skirt's is blended by its
    /// alpha: 1 but where a battle's shelf dissolves into the clouds (see `shelf` in
    /// terrain_common.wgsl). In `space` it picks the samples it covers: its rocks' edges are ragged.
    fn make(&self, label: &str, shader: &wgpu::ShaderModule, skirt: bool, mirrored: bool, space: bool) -> wgpu::RenderPipeline {
        let blended = skirt && !mirrored;
        // (The map's own takes its vertices from the heightmap: see ground_mesh.rs.)
        let buffers: &[_] = if skirt { &[Some(crate::sky::SKIRT_VERTEX_LAYOUT)] } else { &[] };
        let constants = [("SCENE_SAMPLES", self.samples as f64)];
        self.device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some(if skirt { "vs_skirt" } else { "vs_main" }), buffers, compilation_options: Default::default() },
            primitive: if mirrored { crate::reflection::primitive() } else { wgpu::PrimitiveState { cull_mode: None, ..Default::default() } },
            depth_stencil: Some(crate::util::depth_state(true)),
            multisample: wgpu::MultisampleState { count: if mirrored { 1 } else { self.samples }, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(if mirrored { "fs_reflection" } else if space { "fs_space" } else { "fs_main" }),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.hdr_format,
                    blend: blended.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: if blended { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL },
                })],
                compilation_options: wgpu::PipelineCompilationOptions { constants: if space { &constants } else { &[] }, ..Default::default() },
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The depth prepass of the map's ground (in `space`, its rocks' edges ragged as in the scene).
    fn make_prepass(&self, shader: &wgpu::ShaderModule, space: bool) -> wgpu::RenderPipeline {
        self.device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain depth prepass"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(crate::util::depth_state(true)),
            multisample: wgpu::MultisampleState::default(),
            fragment: space.then(|| wgpu::FragmentState { module: shader, entry_point: Some("fs_space_depth"), targets: &[], compilation_options: Default::default() }),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl TerrainPipeline {
    fn of_kind(&self, kind: GroundKind) -> &std::sync::Arc<crate::util::Later<wgpu::RenderPipeline>> {
        // (One of `GroundKind::all`, each of which has its own.)
        let at = self.scene.iter().position(|(k, _)| *k == kind);
        debug_assert!(at.is_some(), "{kind:?}");
        &self.scene[at.unwrap_or(0)].1
    }

    /// Whether what draws ground of this kind is there.
    pub(crate) fn made(&self, kind: GroundKind) -> bool {
        std::sync::LazyLock::get(&**self.of_kind(kind)).is_some()
    }

    /// What draws ground of this kind, to make it (`LazyLock::force`).
    pub(crate) fn later(&self, kind: GroundKind) -> std::sync::Arc<crate::util::Later<wgpu::RenderPipeline>> {
        self.of_kind(kind).clone()
    }

    /// What draws the depth of ground in space for ray tracing, where rays are traced, to make it.
    pub(crate) fn space_depth(&self) -> Option<std::sync::Arc<crate::util::Later<wgpu::RenderPipeline>>> {
        self.space_prepass.clone()
    }

    /// The pipeline that draws ground of this kind, or while that is not there another ([`GroundKind::instead`]). (But in
    /// space, where none other will do.)
    pub(crate) fn of(&self, kind: GroundKind) -> &wgpu::RenderPipeline {
        if kind.space {
            return std::sync::LazyLock::force(self.of_kind(kind));
        }
        let there = |kind: GroundKind| std::sync::LazyLock::get(&**self.of_kind(kind));
        let other = || kind.instead().into_iter().find_map(there);
        there(kind).or_else(other).unwrap_or_else(|| std::sync::LazyLock::force(self.of_kind(GroundKind { beyond: kind.beyond, ..GroundKind::PLAIN })))
    }

    /// The layout of the terrain's own bind group (group 1 of its pipelines and the water's).
    pub fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        use wgpu::{BindingType as B, TextureSampleType as T};
        let tex = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: crate::FRAME_STAGES,
            ty: B::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: crate::FRAME_STAGES,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                tex(1, T::Float { filterable: true }),
                tex(2, T::Uint),
                tex(3, T::Float { filterable: true }),
                tex(4, T::Float { filterable: true }),
                // Vertex stage too: the extended ground samples the heightmap's mips.
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: crate::FRAME_STAGES,
                    ty: B::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // What lies round the map (`Surroundings`): the far land's heights, coasts and
                // colours.
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: crate::FRAME_STAGES,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                // The terrain's ambient occlusion (sky visibility per heightmap vertex), the
                // shores (`water::shores`) and the ground at large (ground_cover.rs), in layers.
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: crate::FRAME_STAGES,
                    ty: B::Texture { sample_type: T::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                // Map overlays (metal, movement, sight): a colour per heightmap cell.
                tex(12, T::Float { filterable: true }),
            ],
        })
    }

    /// The terrain's pipelines, its bind group's layout `layout` (see [`TerrainPipeline::bind_group_layout`]);
    /// with `shores`, those that draw the shores too, else they wait for [`crate::Renderer::make_ground`].
    pub fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout, layout: wgpu::BindGroupLayout, detail: &crate::terrain_detail::TerrainDetail, hdr_format: wgpu::TextureFormat, samples: u32, shores: bool) -> Self {
        // (The detail materials in a group of their own: the water's pipeline shares the
        // terrain's group, and already binds all the textures a stage may have.)
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout), Some(&detail.layout)],
            immediate_size: 0,
        });
        let ground = GroundPipelines { device: device.clone(), layout: pl, hdr_format, samples };
        let [map, beyond] = [false, true].map(|beyond| GroundKind { beyond, ..GroundKind::PLAIN });
        let (shader, skirt_shader) = (ground.shader(map), ground.shader(beyond));
        let prepass = crate::util::ray_traced().then(|| ground.make_prepass(&shader, false));
        let space_prepass = crate::util::ray_traced().then(|| {
            let ground = ground.clone();
            std::sync::Arc::new(crate::util::Later::new(Box::new(move || ground.make_prepass(&ground.shader(GroundKind { space: true, ..map }), true))))
        });
        let scene: ByKind = GroundKind::all()
            .into_iter()
            .map(|kind| {
                let ground = ground.clone();
                // (The plain kinds' shaders are the reflection's as well.)
                let shared = [(map, &shader), (beyond, &skirt_shader)].into_iter().find(|&(k, _)| k == kind).map(|(_, module)| module.clone());
                let make = move || ground.make(&kind.name(), &shared.unwrap_or_else(|| ground.shader(kind)), kind.beyond, false, kind.space);
                (kind, std::sync::Arc::new(crate::util::Later::new(Box::new(make) as Box<dyn FnOnce() -> _ + Send>)))
            })
            .collect();
        // (Side by side where their shaders take long to compile: see `util::side_by_side`.)
        let first = |kind: GroundKind| !kind.plated && !kind.space && !kind.leaner() && (shores || kind.sea != Sea::Drawn);
        let now: Vec<_> = scene.iter().filter(|(kind, _)| first(*kind)).map(|(_, later)| &**later).collect();
        let [reflection, skirt_reflection] = crate::util::with_laters(&now, || {
            crate::util::side_by_side([&|| ground.make("terrain reflection", &shader, false, true, false), &|| ground.make("terrain skirt reflection", &skirt_shader, true, true, false)])
        });
        TerrainPipeline { layout, scene, reflection, skirt_reflection, prepass, space_prepass, detail: detail.bind_group.clone() }
    }
}

impl TerrainGpu {
    /// Why `map`'s ground can't be drawn with textures of at most `max` texels a side, if so:
    /// its heightmap (and the maps beside it) take a texel a cell, its tile atlas 128 tiles of
    /// 32 px across. (Maps go to 16384 cells a side; some cards take 8192.)
    pub fn fits(map: &TntMap, max: u32) -> Result<(), String> {
        let tiles = map.tiles.len().max(1) as u32;
        let atlas_height = tiles.div_ceil(tiles.min(128)) * TILE_SIZE as u32;
        if map.width.max(map.height) > max {
            return Err(format!("the map is {} x {} cells, and this graphics card draws ground of at most {max} cells a side", map.width, map.height));
        }
        if atlas_height > max {
            return Err(format!("the map has {tiles} tiles, and this graphics card holds at most {}", max / TILE_SIZE as u32 * 128));
        }
        Ok(())
    }

    /// `map`'s ground, its sea drawn at the level `sea` (see [`crate::water::drawn_sea`]).
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, pipeline: &TerrainPipeline, map: &TntMap, palette: &Palette, sea: f32) -> Self {
        let lut = srgb_to_linear_lut();
        let tiles_x = map.width / 2;
        let tiles_y = map.height / 2;
        let tile_count = map.tiles.len().max(1) as u32;
        let atlas_cols = tile_count.min(128);
        let atlas_rows = tile_count.div_ceil(atlas_cols);
        let (aw, ah) = (atlas_cols * TILE_SIZE as u32, atlas_rows * TILE_SIZE as u32);

        // Per-tile colour pyramid in linear space: levels 1..=5 (16 px .. 1 px), a tile at a time
        // on every core. (Level 0, the tiles' own pixels in linear colour, is not kept: a big
        // map's was a hundred megabytes of floats, made only to be averaged. Level 1 takes them
        // from the pixels, the same sums.)
        use rayon::prelude::*;
        let linear: [[f32; 3]; 256] = std::array::from_fn(|i| {
            let [r, g, b] = palette.rgb(i as u8);
            [lut[r as usize], lut[g as usize], lut[b as usize]]
        });
        let mut levels: Vec<Vec<[f32; 3]>> = vec![Vec::new()];
        for l in 1..=5u32 {
            let src_size = (TILE_SIZE as u32) >> (l - 1);
            let dst_size = src_size / 2;
            let src = &levels[l as usize - 1];
            let mut dst = vec![[0f32; 3]; map.tiles.len() * (dst_size * dst_size) as usize];
            dst.par_chunks_mut((dst_size * dst_size) as usize).enumerate().for_each(|(t, dst)| {
                let so = t * (src_size * src_size) as usize;
                let at = |i: usize| if l == 1 { linear[map.tiles[t][i] as usize] } else { src[so + i] };
                for y in 0..dst_size as usize {
                    for x in 0..dst_size as usize {
                        let s = |dx: usize, dy: usize| at((y * 2 + dy) * src_size as usize + x * 2 + dx);
                        let (a, b, c, d) = (s(0, 0), s(1, 0), s(0, 1), s(1, 1));
                        dst[y * dst_size as usize + x] = std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) * 0.25);
                    }
                }
            });
            levels.push(dst);
        }

        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tile atlas"),
            size: wgpu::Extent3d { width: aw, height: ah, depth_or_array_layers: 1 },
            mip_level_count: ATLAS_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // (The first level's texels are the palette's colours there and back: a table of them
        // gives the same bytes. A row of tiles at a time, on every core.)
        let palette_srgb: [[u8; 4]; 256] = std::array::from_fn(|i| {
            let [r, g, b] = palette.rgb(i as u8);
            [linear_to_srgb(lut[r as usize]), linear_to_srgb(lut[g as usize]), linear_to_srgb(lut[b as usize]), 255]
        });
        for l in 0..ATLAS_LEVELS {
            let ts = (TILE_SIZE as u32) >> l;
            let (lw, lh) = (aw >> l, ah >> l);
            let mut rgba = vec![0u8; (lw * lh * 4) as usize];
            let src = &levels[l as usize];
            rgba.par_chunks_mut((lw * ts * 4) as usize).enumerate().for_each(|(row, rgba)| {
                for col in 0..atlas_cols {
                    let t = row as u32 * atlas_cols + col;
                    if t as usize >= map.tiles.len() {
                        break;
                    }
                    let sx = col * ts;
                    for y in 0..ts {
                        for x in 0..ts {
                            let o = ((y * lw + sx + x) * 4) as usize;
                            rgba[o..o + 4].copy_from_slice(&if l == 0 {
                                palette_srgb[map.tiles[t as usize][(y * ts + x) as usize] as usize]
                            } else {
                                let c = src[(t * ts * ts + y * ts + x) as usize];
                                [linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255]
                            });
                        }
                    }
                }
            });
            crate::util::write_texture_level(queue, &atlas, l, lw, lh, &rgba, 4);
        }

        // The tiles as shown: TA's unseen strip cleared of junk (see `shown_tiles`).
        let shown = shown_tiles(&map.tile_map, tiles_x as usize, tiles_y as usize, &levels[5]);

        // The painting put together at a quarter of its size and smaller (see terrain_painting.rs), and
        // from a texel a tile on (virtual mip level 5) its tiles' average colours.
        let small: Vec<SmallTile> = (0..map.tiles.len())
            .into_par_iter()
            .map(|t| {
                small_tile(|l, i| {
                    let c = levels[l as usize][(t << (2 * (5 - l))) + i];
                    [linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255]
                })
            })
            .collect();
        let painting = crate::terrain_painting::Painting::new(device, [tiles_x, tiles_y], small);
        painting.lay(queue, &shown, [0, 0, tiles_x, tiles_y]);
        let avg_levels = 32 - tiles_x.max(tiles_y).max(1).leading_zeros();
        let mut cur: Vec<[f32; 3]> =
            shown.iter().map(|&t| levels[5].get(t as usize).copied().unwrap_or([0.0; 3])).collect();
        let (mut cw, mut ch) = (tiles_x, tiles_y);
        let mut avg_store = Vec::with_capacity(avg_levels as usize);
        for l in 0..avg_levels {
            avg_store.push((cw, ch, cur.clone()));
            let rgba: Vec<u8> = cur
                .par_iter()
                .flat_map_iter(|c| [linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255])
                .collect();
            crate::util::write_texture_level(queue, &painting.texture, painting.averages() + l, cw, ch, &rgba, 4);
            let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1));
            let mut next = vec![[0f32; 3]; (nw * nh) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    let mut acc = [0f32; 3];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(cw - 1);
                        let sy = (y * 2 + dy).min(ch - 1);
                        let c = cur[(sy * cw + sx) as usize];
                        for k in 0..3 {
                            acc[k] += c[k] * 0.25;
                        }
                    }
                    next[(y * nw + x) as usize] = acc;
                }
            }
            cur = next;
            (cw, ch) = (nw, nh);
        }
        // The last level is the mean colour of the whole map.
        let average_color = cur.first().copied().unwrap_or([0.0; 3]);
        // The heights the ground is drawn at (see terrain_surface.rs; a metal or urban world's
        // squarer ones are set by `set_built`).
        let started = std::time::Instant::now();
        let display = crate::terrain_surface::display_heights(map.width, map.height, &map.heights, sea, false);
        log::info!("terrain surface smoothed in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        // Heightmap (r = the drawn height / 255, in half floats: drawn heights are not whole
        // units) and "under sea level" mask (g) with box-filtered mips: the terrain reads the
        // heights of level 0 exactly; the extended ground beyond the map samples coarser levels
        // further out, where g is the fraction of the filtered area under water.
        let height_mips = float_mips(map.width, map.height, 2, &height_texels(&display, sea));
        let heightmap = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("heightmap"),
            size: wgpu::Extent3d { width: map.width, height: map.height, depth_or_array_layers: 1 },
            mip_level_count: height_mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, (w, h, data)) in height_mips.iter().enumerate() {
            crate::util::write_texture_level(queue, &heightmap, level as u32, *w, *h, &halves(data), 4);
        }
        // Ambient occlusion of the relief, baked once (see occlusion.rs), and next to it where the
        // shore is from each vertex and how it lies (`water::shores`); what it is made of in a second
        // layer. (A texture of their own would be one more than the water's shaders may bind.)
        let started = std::time::Instant::now();
        let visibility = crate::occlusion::terrain_visibility(map.width, map.height, &map.heights);
        let ground = crate::water::ShoreGround { width: map.width, height: map.height, heights: &display, sea };
        let shore = crate::water::shores(&ground, Some(&avg_store[0].2), [0, 0, map.width, map.height]);
        log::info!("terrain occlusion and shores baked in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        let mut occlusion_texels: Vec<u8> = visibility.iter().zip(&shore.lie).flat_map(|(&v, s)| [v, s[0], s[1], s[2]]).collect();
        occlusion_texels.extend(shore.strand.as_flattened());
        // (The ground at large, once its world and what stands on it are known: `lay_cover`.)
        occlusion_texels.resize(occlusion_texels.len() * 2, 0);
        occlusion_texels.extend(normals(&display, map.width, map.height, [0, 0, map.width, map.height]).as_flattened());
        let occlusion = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("terrain occlusion"),
                size: wgpu::Extent3d { width: map.width, height: map.height, depth_or_array_layers: NORMALS + 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &occlusion_texels,
        );

        let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: sea, display };
        let (land_key, land_balance) = land_key(&field, &shown, &levels[5]);
        set_drawn(&field);
        // The ground beyond the map mirrors the map's next to it, seas and all; further out its
        // seas are those round the map's edges.
        let sea_beyond = map.heights.iter().any(|&h| (h as f32) < sea);
        let surroundings = crate::surroundings::Surroundings::measure(map.width, map.height, &field.display, field.level(), &avg_store[0].2);
        let around = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor {
            label: Some("surroundings"),
            contents: bytemuck::bytes_of(&surroundings),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // The map's plain ground tiles: the most used tiles that are flat at a 4x4 texel scale,
        // i.e. carry texture but no feature (the broad look recolours the ground showing them).
        let mut uses = vec![0u32; map.tiles.len()];
        for &t in &shown {
            if let Some(n) = uses.get_mut(t as usize) {
                *n += 1;
            }
        }
        let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let plain = |t: usize| {
            let mean = luminance(levels[5][t]).max(0.02);
            levels[3][t * 16..t * 16 + 16].iter().all(|&c| (luminance(c) - mean).abs() < 0.2 * mean)
        };
        let mut order: Vec<usize> = (0..map.tiles.len()).filter(|&t| uses[t] >= 3 && plain(t)).collect();
        order.sort_by(|&a, &b| uses[b].cmp(&uses[a]).then(a.cmp(&b)));
        let plain_tiles = PlainTiles::new(order.iter().map(|&t| levels[5][t]));
        let tile_map = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("tile map"),
                size: wgpu::Extent3d { width: tiles_x, height: tiles_y, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R16Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&shown),
        );

        let params = TerrainParams {
            cells: [map.width, map.height],
            tiles: [tiles_x, tiles_y],
            atlas_cols,
            chunk_cells: CHUNK_CELLS,
            detail: 0.6,
            plated: 0.0,
            painting_from: painting.from,
            sea,
            _pad: [0; 2],
        };
        let params_buf = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain linear clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let overlay = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("map overlay"),
            size: wgpu::Extent3d { width: map.width, height: map.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let height_view = view(&heightmap);
        let tile_colors = painting.texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: painting.averages(), ..Default::default() });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view(&heightmap)) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view(&tile_map)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&view(&atlas)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&view(&painting.texture)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 6, resource: around.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&view(&occlusion)) },
                wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&view(&overlay)) },
            ],
        });

        let chunks = UVec2::new(map.width.div_ceil(CHUNK_CELLS), map.height.div_ceil(CHUNK_CELLS));
        let chunk_tops = chunk_tops(&field, chunks);
        let by_shore = vec![false; (chunks.x * chunks.y) as usize];
        let places = ground_places::places(&field, Liquid::Nothing, None, ground_places::within(&field, [0, 0, map.width, map.height]));
        let edit = TerrainEdit {
            heightmap,
            height_mips,
            built: false,
            void: map.features.iter().map(|&f| f == ta_formats::tnt::FEATURE_VOID).collect(),
            sky: false,
            space: false,
            marks: Vec::new(),
            marks_built: false,
            atlas,
            atlas_cols,
            tiles: map.tiles.iter().map(|t| **t).collect(),
            palette: palette.clone(),
            shown: shown.clone(),
            strands: None,
            plates: None,
            look: TileLook::Painted,
            params: params_buf,
            occlusion,
            visibility,
            tile_map,
            painting,
            tile_means: levels.swap_remove(5),
            avg_levels: avg_store,
        };

        log::info!(
            "terrain: {}x{} cells, {} tiles (atlas {aw}x{ah}), {} chunks",
            map.width,
            map.height,
            map.tiles.len(),
            chunks.x * chunks.y
        );
        TerrainGpu {
            field,
            average_color,
            land_key,
            land_balance,
            height_view,
            tile_colors,
            sea_beyond,
            around,
            around_shape: surroundings.shape,
            bind_group,
            mesh: Mesh::new(chunks.to_array()),
            drawn: Vec::new(),
            reflected: Vec::new(),
            chunks,
            chunk_tops,
            places,
            there: vec![Place::Dry],
            told: 0,
            liquid: Liquid::Nothing,
            painted: None,
            by_shore,
            overlay,
            cells: (map.width, map.height),
            edit,
            pads: crate::terrain_pads::Pads::new(map.width, map.height, sea),
            cover: GroundCover { plain: plain_tiles, look: WorldLook::NONE, grass: 0.0, snow: 0.0, woods: Vec::new(), stones: Vec::new(), stale: vec![[0, 0, map.width, map.height]], levelled: Vec::new() },
        }
    }

    /// The map's world: its broad look, and the weights its materials have (`terrain_detail::world_weights`).
    pub(crate) fn set_look(&mut self, look: &WorldLook, weights: &[f32; 10]) {
        let c = &mut self.cover;
        if c.look != *look || [c.grass, c.snow] != [weights[2], weights[5]] {
            (c.look, c.grass, c.snow) = (*look, weights[2], weights[5]);
            self.cover_changed([0, 0, self.field.width, self.field.height]);
        }
    }

    /// The trees and the rocks that stand on the map, for the ground round them.
    pub(crate) fn set_standing(&mut self, standing: &Standing) {
        let [w, h] = [self.field.width, self.field.height];
        (self.cover.woods, self.cover.stones) = crate::ground_cover::standing_round(standing, w, h);
        self.cover_changed([0, 0, w, h]);
    }

    /// The ground at large is to be worked out again for the vertices of `rect` (`[x0, z0, x1, z1)`).
    fn cover_changed(&mut self, rect: [u32; 4]) {
        self.cover.stale.push(rect);
    }

    /// Works out the ground at large where the land, its painting, its world or what stands on it changed since
    /// the last frame.
    pub(crate) fn lay_cover(&mut self, queue: &wgpu::Queue) {
        let c = &mut self.cover;
        if c.stale.is_empty() && c.levelled.is_empty() {
            return;
        }
        let started = std::time::Instant::now();
        let (stale, mut levelled) = (merged_rects(std::mem::take(&mut c.stale)), merged_rects(std::mem::take(&mut c.levelled)));
        levelled.retain(|l| !stale.iter().any(|s| s[0] <= l[0] && s[1] <= l[1] && s[2] >= l[2] && s[3] >= l[3]));
        let (e, land) = (&self.edit, self.land());
        for &rect in &stale {
            let cover = crate::ground_cover::cover(&land, rect);
            write_packed_layer(queue, &e.occlusion, 0, 2, rect, cover.looks.as_flattened(), 4);
            write_packed_layer(queue, &e.occlusion, 0, 3, rect, cover.lies.as_flattened(), 4);
        }
        for &rect in &levelled {
            write_packed_layer(queue, &e.occlusion, 0, 3, rect, crate::ground_cover::lies(&land, rect).as_flattened(), 4);
        }
        let vertices: u32 = stale.iter().chain(&levelled).map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
        log::debug!("the ground at large over {vertices} vertices ({} areas and {} levelled) in {:.2} ms", stale.len(), levelled.len(), started.elapsed().as_secs_f64() * 1000.0);
    }

    /// The land as the ground at large is worked out from it.
    fn land(&self) -> crate::ground_cover::Land<'_> {
        let (e, c) = (&self.edit, &self.cover);
        crate::ground_cover::Land {
            width: self.field.width,
            height: self.field.height,
            heights: &self.field.display,
            sea: self.field.sea_level,
            mips: &e.height_mips,
            shown: &e.shown,
            small: &e.painting.small,
            means: &e.avg_levels[0].2,
            plain: &c.plain,
            woods: &c.woods,
            stones: &c.stones,
            look: &c.look,
            grass: c.grass,
            snow: c.snow,
        }
    }

    /// How much of a hillside of stone TA painted at each vertex, row by row (0 to 255), its world known ([`TerrainGpu::set_look`]).
    pub(crate) fn painted_rock(&self) -> Vec<u8> {
        crate::ground_cover::painted_rock(&self.land())
    }

    /// Uploads a map overlay: one RGBA colour (straight alpha) per heightmap cell, row by row
    /// (`width × height` cells of the map). Shown while [`crate::Renderer::set_overlay`] says so.
    pub fn set_overlay(&self, queue: &wgpu::Queue, rgba: &[u8]) {
        let (w, h) = self.cells;
        if rgba.len() >= (w * h * 4) as usize {
            crate::util::write_texture_level(queue, &self.overlay, 0, w, h, &rgba[..(w * h * 4) as usize], 4);
        }
    }

    /// Heightmap cells per axis.
    pub fn cells(&self) -> (u32, u32) {
        self.cells
    }

    /// Chunks overlapping the ground rectangle `min`..`max` that `keep` (row-major chunk
    /// index) accepts.
    fn chunks_in(&self, min: Vec2, max: Vec2, keep: impl Fn(usize) -> bool) -> Vec<[u32; 2]> {
        let size = CHUNK_CELLS as f32 * 16.0;
        let x0 = ((min.x / size).floor() as i32).clamp(0, self.chunks.x as i32);
        let x1 = ((max.x / size).ceil() as i32).clamp(0, self.chunks.x as i32);
        // Tall terrain near the far edge can poke into view: widen north/south by one chunk.
        let z0 = ((min.y / size).floor() as i32 - 1).clamp(0, self.chunks.y as i32);
        let z1 = ((max.y / size).ceil() as i32 + 1).clamp(0, self.chunks.y as i32);
        let mut list: Vec<[u32; 2]> = Vec::new();
        for z in z0..z1 {
            for x in x0..x1 {
                if keep((z as u32 * self.chunks.x + x as u32) as usize) {
                    list.push([x as u32, z as u32]);
                }
            }
        }
        list
    }

    /// Makes the triangles of the ground that changed since the last frame (ground_mesh.rs).
    pub(crate) fn lay_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let marks: &[f32] = if self.edit.space { &self.edit.marks } else { &[] };
        self.mesh.lay(device, queue, &crate::ground_mesh::Ground::of(&self.field, marks, &self.places));
    }

    /// Selects the chunks overlapping the visible ground rectangle that `sight` sees, and sorts their ground by the kind it
    /// is, as the frame shows it.
    pub(crate) fn cull(&mut self, sight: &Sight, [min, max]: [Vec2; 2], shown: &GroundShown) {
        let seen = self.mesh.seen(sight, self.chunks_in(min, max, |_| true));
        self.drawn.iter_mut().for_each(|(_, runs)| runs.clear());
        let mut lists = std::mem::take(&mut self.drawn).into_iter();
        let mut list = |kind| (kind, lists.next().map_or_else(Vec::new, |(_, runs)| runs));
        let mut drawn = Vec::with_capacity(11);
        let space = self.in_space();
        let whole = GroundKind::whole(shown, space);
        for afar in [false, true] {
            let those = || seen.iter().filter(|s| s.afar == afar);
            for place in Place::ALL {
                let (kind, mut runs) = list(GroundKind::lying(place, afar, shown, space));
                self.mesh.add(Part::Ground(place), those(), &mut runs);
                drawn.push((kind, runs));
            }
        }
        if !shown.open {
            let (kind, mut runs) = list(whole);
            self.mesh.add(Part::Void, seen.iter(), &mut runs);
            drawn.push((kind, runs));
        }
        // (The hems last, each chunk's by what has all in it that any of its ground has.)
        for (near, kind) in [(true, GroundKind::lying(Place::Shore, false, shown, space)), (false, whole)] {
            let (kind, mut runs) = list(kind);
            self.mesh.add(Part::Hem, seen.iter().filter(|s| self.by_shore[s.chunk] == near), &mut runs);
            drawn.push((kind, runs));
        }
        self.drawn = drawn;
    }

    /// The kinds of ground that are drawn faster by a shader of their own: those of this map near by, as it is `shown`, and
    /// those the last frame saw from afar.
    pub(crate) fn leaner_kinds(&self, shown: &GroundShown) -> Vec<GroundKind> {
        let near = self.there.iter().map(|&place| GroundKind::lying(place, false, shown, self.in_space()));
        let afar = self.drawn.iter().filter(|(_, runs)| !runs.is_empty()).map(|(kind, _)| *kind);
        let mut kinds: Vec<GroundKind> = Vec::new();
        for kind in near.chain(afar).filter(|kind| kind.leaner()) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        kinds
    }

    /// Which chunks (row-major) have a shore near.
    pub(crate) fn chunks_by_shores(&self) -> &[bool] {
        &self.by_shore
    }

    /// What the map's sea was told to be drawn as ([`TerrainGpu::tell_sea`]).
    pub(crate) fn liquid(&self) -> Liquid {
        self.liquid
    }

    /// Tells where the ground lies by what the map's sea is drawn as, and by the colours of its painted land and sea
    /// (`PaintedSea::shore_uniforms`, `None` where they are not known): once the map is loaded, and when they change.
    pub(crate) fn tell_sea(&mut self, liquid: Liquid, painted: Option<[Vec3; 2]>) {
        (self.liquid, self.painted) = (liquid, painted);
        self.mark_places([0, 0, self.field.width, self.field.height]);
    }

    /// Tells where the ground lies near the vertices of `rect` (`[x0, z0, x1, z1)`), whose heights or painting changed.
    fn mark_places(&mut self, rect: [u32; 4]) {
        let near = ground_places::within(&self.field, self.round(rect, ground_places::REACH));
        let (tw, th, tiles) = &self.edit.avg_levels[0];
        let painted = self.painted.map(|[land, sea]| PaintedTiles { land, sea, width: *tw, height: *th, tiles });
        let told = ground_places::places(&self.field, self.liquid, painted.as_ref(), near);
        let across = ground_places::squares(&self.field)[0] as usize;
        let per_chunk = CHUNK_CELLS / ground_places::SQUARE;
        let mut changed = std::collections::BTreeSet::new();
        for (k, place) in told.into_iter().enumerate() {
            let wide = (near[2] - near[0]) as usize;
            let (x, z) = (near[0] as usize + k % wide, near[1] as usize + k / wide);
            let was = &mut self.places[z * across + x];
            if *was != place {
                *was = place;
                changed.insert([x as u32 / per_chunk, z as u32 / per_chunk]);
            }
        }
        for &[cx, cz] in &changed {
            let i = (cz * self.chunks.x + cx) as usize;
            let row = |z: usize| &self.places[z * across..][..across];
            let (x, z) = ((cx * per_chunk) as usize, (cz * per_chunk) as usize);
            let n = per_chunk as usize;
            self.by_shore[i] = (z..(z + n).min(self.places.len() / across)).any(|z| row(z)[x..(x + n).min(across)].contains(&Place::Shore));
            self.mesh.anew(i);
        }
        if !changed.is_empty() {
            self.told += 1;
            self.there = Place::ALL.into_iter().filter(|place| self.places.contains(place)).collect();
        }
    }

    /// How often it was told otherwise where the ground lies.
    pub(crate) fn told(&self) -> u32 {
        self.told
    }

    /// Whether all the ground within `reach` of `at` is dry, with no water near.
    pub(crate) fn dry(&self, at: Vec2, reach: f32) -> bool {
        let size = (ground_places::SQUARE * 16) as f32;
        let [w, h] = ground_places::squares(&self.field);
        let span = |v: f32, most: u32| ((v - reach) / size).floor().max(0.0) as u32..=(((v + reach) / size).floor().max(0.0) as u32).min(most.saturating_sub(1));
        span(at.y, h).all(|z| span(at.x, w).all(|x| self.places[(z * w + x) as usize] == Place::Dry))
    }

    /// Selects the chunks the reflection pass mirrors: those overlapping the ground rectangle
    /// the mirrored view can see (`min`..`max`), which is `sight`, with ground above the sea.
    pub(crate) fn cull_reflection(&mut self, sight: &Sight, [min, max]: [Vec2; 2], open: bool) {
        let sea = self.field.sea_level;
        let seen = self.mesh.seen(sight, self.chunks_in(min, max, |i| self.chunk_tops[i] as f32 > sea));
        self.reflected.clear();
        for part in Part::ALL {
            if part != Part::Void || !open {
                self.mesh.add(part, seen.iter(), &mut self.reflected);
            }
        }
    }

    /// Heightmap, tile map and atlas bindings (group 1), shared with the water pass.
    pub(crate) fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Draws the map's ground as [`TerrainGpu::cull`] has it.
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a TerrainPipeline) {
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_bind_group(2, &pipeline.detail, &[]);
        for (kind, runs) in self.drawn.iter().filter(|(_, runs)| !runs.is_empty()) {
            pass.set_pipeline(pipeline.of(*kind));
            self.mesh.draw(pass, runs);
        }
    }

    /// Draws the visible chunks' depth for ray tracing (raytrace.rs).
    pub(crate) fn draw_prepass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a TerrainPipeline) {
        let Some(prepass) = &pipeline.prepass else { return };
        pass.set_pipeline(match &pipeline.space_prepass {
            Some(space) if self.in_space() => std::sync::LazyLock::force(space),
            _ => prepass,
        });
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_bind_group(2, &pipeline.detail, &[]);
        for (_, runs) in &self.drawn {
            self.mesh.draw(pass, runs);
        }
    }

    /// Draws the chunks chosen by [`TerrainGpu::cull_reflection`] into the reflection.
    pub(crate) fn draw_reflection<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a TerrainPipeline) {
        if self.reflected.is_empty() {
            return;
        }
        pass.set_pipeline(&pipeline.reflection);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_bind_group(2, &pipeline.detail, &[]);
        self.mesh.draw(pass, &self.reflected);
    }
}

/// Map editing: the heightmap and the tile map change in place, a region at a time, without
/// rebuilding the terrain. What is derived from the whole map when it loads (the ground beyond
/// the edges, the painted sea's colours, the water surface's chunks, the map's mean colour)
/// keeps its load-time state; [`crate::Renderer::load_map`] refreshes everything.
impl TerrainGpu {
    /// Number of tiles in the atlas: [`TerrainGpu::update_tiles`] can show these only.
    pub fn tile_count(&self) -> usize {
        self.edit.tile_means.len()
    }

    /// Copies the heights of cells `x0..x1` × `z0..z1` from `heights` (the whole map's,
    /// row-major) into the height field, the heightmap texture and its mips, the terrain's
    /// ambient occlusion, the shores and the chunk bounds.
    pub fn update_heights(&mut self, queue: &wgpu::Queue, heights: &[u8], x0: u32, z0: u32, x1: u32, z1: u32) {
        let (w, h) = (self.field.width, self.field.height);
        let (x0, z0, x1, z1) = (x0.min(w), z0.min(h), x1.min(w), z1.min(h));
        if x0 >= x1 || z0 >= z1 || heights.len() < (w * h) as usize {
            return;
        }
        let sea = self.field.sea_level;
        for z in z0..z1 {
            for x in x0..x1 {
                let i = (z * w + x) as usize;
                self.field.heights[i] = heights[i];
            }
        }
        // The drawn heights change as far as the smoothing reaches (see `drawn_around`).
        let void = self.edit.space.then_some(&self.edit.marks[..]);
        let (changed, drawn) = drawn_around(w, h, &self.field.heights, sea, self.edit.built, void, [x0, z0, x1, z1]);
        let [ix0, iz0, ix1, iz1] = changed;
        // (Under the pads, if any, the ground without them: they are laid on it again.)
        let natural = match self.pads.natural_mut() {
            Some(natural) => natural,
            None => &mut self.field.display,
        };
        let cw = (ix1 - ix0) as usize;
        for z in iz0..iz1 {
            let at = (z * w + ix0) as usize;
            natural[at..at + cw].copy_from_slice(&drawn[(z - iz0) as usize * cw..][..cw]);
        }
        self.pads.apply(changed.map(|v| v as i32), &mut self.field.display);
        let e = &mut self.edit;
        for (level, rect) in update_height_mips(&mut e.height_mips, &self.field.display, w, changed, sea).into_iter().enumerate() {
            write_float_region(queue, &e.heightmap, level as u32, e.height_mips[level].0, &e.height_mips[level].2, 2, rect);
        }
        // (The occlusion of the relief, from TA's heights, reaches further than the change, and the
        // shores, from the drawn ones, further still.)
        let (rect, occlusion) = occlusion_around(w, h, &self.field.heights, changed);
        for z in rect[1]..rect[3] {
            let (row, at) = (((z - rect[1]) * (rect[2] - rect[0])) as usize, (z * w + rect[0]) as usize);
            let n = (rect[2] - rect[0]) as usize;
            e.visibility[at..at + n].copy_from_slice(&occlusion[row..row + n]);
        }
        self.cover_changed(self.round(changed, crate::ground_cover::REACH));
        self.push_normals(queue, changed);
        self.mesh.changed(changed);
        let shores = self.round(changed, crate::water::SHORE_SPREAD);
        self.push_shores(queue, [rect[0].min(shores[0]), rect[1].min(shores[1]), rect[2].max(shores[2]), rect[3].max(shores[3])], true);
        set_drawn(&self.field);
        self.measure_surroundings(queue);
        self.bound_chunks(changed);
    }

    /// What is known of the chunks round the vertices of `rect` (`[x0, z0, x1, z1)`), whose drawn
    /// heights changed: their highest vertices and whether they have a shore near.
    fn bound_chunks(&mut self, rect: [u32; 4]) {
        let [x0, z0, x1, z1] = rect;
        // (A chunk's vertices include its far edges.)
        let (cx0, cz0) = (x0.saturating_sub(1) / CHUNK_CELLS, z0.saturating_sub(1) / CHUNK_CELLS);
        let (cx1, cz1) = ((x1 / CHUNK_CELLS + 1).min(self.chunks.x), (z1 / CHUNK_CELLS + 1).min(self.chunks.y));
        for cz in cz0..cz1 {
            for cx in cx0..cx1 {
                let mut top = 0.0f32;
                for z in cz * CHUNK_CELLS..=(cz + 1) * CHUNK_CELLS {
                    for x in cx * CHUNK_CELLS..=(cx + 1) * CHUNK_CELLS {
                        top = top.max(self.field.vertex(x as i32, z as i32));
                    }
                }
                self.chunk_tops[(cz * self.chunks.x + cx) as usize] = top as u8;
            }
        }
        self.mark_places(rect);
    }

    /// Draws the ground as a metal or urban world's (`built`: walls and terraces built square,
    /// smoothed less, see terrain_surface.rs) or as any other world's. Whether it was drawn again
    /// (the ground map every pass reads is then to be filled again).
    pub fn set_built(&mut self, queue: &wgpu::Queue, built: bool) -> bool {
        if self.edit.built == built {
            return false;
        }
        self.edit.built = built;
        self.redraw(queue);
        true
    }

    /// Whether the map is a world in space: its void cells drawn as nothing (the sky showing through;
    /// on a metal world those that are open, [`open_void`]), the edges round them as a slab's
    /// ([`rock_slab`], or [`VOID_SLAB`] thick), rather than as their painting (the classic view still
    /// draws that). To be told after [`Self::set_built`]. Whether it was drawn again (as there).
    pub fn set_space(&mut self, queue: &wgpu::Queue, space: bool) -> bool {
        let e = &mut self.edit;
        e.sky = space;
        let unmarked = space && e.void.iter().any(|&v| v) && (e.marks.is_empty() || e.marks_built != e.built);
        let marks = unmarked.then(|| self.open_marks());
        self.open_to_sky(queue, marks)
    }

    /// The marks ([`void_marks`]) of the void cells that are open: all of them, or on a metal world those its tiles, as
    /// they are now, are painted black on ([`open_void`]).
    fn open_marks(&self) -> Vec<f32> {
        let e = &self.edit;
        let (w, h) = (self.field.width as usize, self.field.height as usize);
        if !e.built {
            return void_marks(&e.void, w, h, false);
        }
        // (Each quarter of a tile judged once: a map shows most of them over and over.)
        let mut known = vec![None; e.tiles.len() * 4];
        let black = |k: usize| {
            let Some((tile, quarter)) = cell_quarter(&e.shown, w, k).filter(|&(tile, _)| tile < e.tiles.len()) else { return true };
            *known[tile * 4 + quarter].get_or_insert_with(|| quarter_light(&e.tiles[tile], quarter, &e.palette) < BLACK)
        };
        void_marks(&open_void(&e.void, w, h, black), w, h, true)
    }

    /// Opens its void, or closes it, as its world is and as it is marked (`marks`, where that is found anew). Whether it
    /// was drawn again.
    fn open_to_sky(&mut self, queue: &wgpu::Queue, marks: Option<Vec<f32>>) -> bool {
        let e = &mut self.edit;
        let mut other = false;
        if let Some(marks) = marks {
            other = marks != e.marks;
            (e.marks, e.marks_built) = (marks, e.built);
        }
        let space = e.sky && e.marks.iter().any(|&m| m > 0.0);
        if e.space == space && !(space && other) {
            return false;
        }
        e.space = space;
        self.redraw(queue);
        true
    }

    /// Whether it is rocks adrift in space ([`Self::set_space`]), ground of a kind of its own
    /// ([`GroundKind::space`]); not a metal world, whose shafts are cut square.
    pub(crate) fn in_space(&self) -> bool {
        self.edit.space && !self.edit.built
    }

    /// The drawn heights made again from the map's (as built and in space or not), and
    /// everything that follows them uploaded.
    fn redraw(&mut self, queue: &wgpu::Queue) {
        let built = self.edit.built;
        let (w, h) = (self.field.width, self.field.height);
        let sea = self.field.sea_level;
        let mut drawn = crate::terrain_surface::display_heights(w, h, &self.field.heights, sea, built);
        let marks: &[f32] = if self.edit.space { &self.edit.marks } else { &[] };
        if self.edit.space {
            space_ground(&mut drawn, marks, w as usize, h as usize, [0, 0], built);
        }
        // (The pads, if any, laid on it again.)
        match self.pads.natural_mut() {
            Some(natural) => {
                *natural = drawn;
                self.pads.apply([0, 0, w as i32, h as i32], &mut self.field.display);
            }
            None => self.field.display = drawn,
        }
        let mut texels = height_texels(&self.field.display, sea);
        for (i, &m) in marks.iter().enumerate().filter(|m| *m.1 > 0.0) {
            texels[i * 2 + 1] = m;
        }
        let e = &mut self.edit;
        e.height_mips = float_mips(w, h, 2, &texels);
        for (level, (lw, lh, data)) in e.height_mips.iter().enumerate() {
            crate::util::write_texture_level(queue, &e.heightmap, level as u32, *lw, *lh, &halves(data), 4);
        }
        e.visibility = crate::occlusion::terrain_visibility(w, h, &self.field.heights);
        self.push_shores(queue, [0, 0, w, h], true);
        self.push_normals(queue, [0, 0, w, h]);
        self.mesh.changed([0, 0, w, h]);
        self.chunk_tops = chunk_tops(&self.field, self.chunks);
        self.mark_places([0, 0, w, h]);
        self.cover_changed([0, 0, w, h]);
        set_drawn(&self.field);
        self.measure_surroundings(queue);
    }

    /// Measures what lies round the map again (see surroundings.rs), after its heights or its
    /// tiles changed.
    fn measure_surroundings(&mut self, queue: &wgpu::Queue) {
        let around = crate::surroundings::Surroundings::measure(self.field.width, self.field.height, &self.field.display, self.field.level(), &self.edit.avg_levels[0].2);
        queue.write_buffer(&self.around, 0, bytemuck::bytes_of(&around));
        self.around_shape = around.shape;
    }

    /// The land carried on beyond the map's edges, as the extended ground is drawn (sky.rs).
    pub(crate) fn land_beyond(&self) -> crate::LandBeyond<'_> {
        crate::LandBeyond::new(self.field.size_px(), self.field.sea_level, &self.edit.height_mips, &self.around_shape)
    }

    /// Levels the drawn ground under buildings (see terrain_pads.rs): each pad's footprint drawn
    /// at its base, the ground round it banked away to its own. Only the ground the new pads
    /// reach changes: in the height field, the heightmap and its levels, the waterline's
    /// distances, the chunk bounds and what stands on the ground ([`drawn_height`]). What
    /// changed, if anything did (the ground map every pass reads is to be filled again there).
    pub fn add_pads(&mut self, queue: &wgpu::Queue, pads: &[GroundPad]) -> Option<PadChange> {
        let mut rects = Vec::new();
        for &pad in pads {
            if let Some(rect) = self.pads.add(&self.field.display, pad) {
                rects.push(rect);
            }
        }
        let top = pads.iter().map(|p| p.height).fold(f32::MIN, f32::max);
        self.relevel(queue, rects, top)
    }

    /// The pads there are.
    pub(crate) fn pads(&self) -> &[GroundPad] {
        self.pads.list()
    }

    /// Takes up the pads laid after `tick` (the game went back to it, see [`Self::add_pads`]).
    pub fn forget_pads_after(&mut self, queue: &wgpu::Queue, tick: u64) -> Option<PadChange> {
        let rects = self.pads.retain_until(tick);
        self.relevel(queue, rects, f32::MIN)
    }

    /// Draws the ground with the pads again over `rects` (vertices, `[x0, z0, x1, z1)`), and
    /// pushes what changed everywhere it is drawn.
    fn relevel(&mut self, queue: &wgpu::Queue, rects: Vec<[i32; 4]>, top: f32) -> Option<PadChange> {
        if rects.is_empty() {
            return None;
        }
        let rects = merged_rects(rects);
        let started = std::time::Instant::now();
        let (mut rise, mut area) = (0.0f32, [f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
        for rect in &rects {
            rise = rise.max(self.pads.apply(*rect, &mut self.field.display));
            let r = rect.map(|v| v.max(0) as u32);
            self.push_drawn(queue, [r[0], r[1], r[2].min(self.field.width), r[3].min(self.field.height)]);
            area = [area[0].min(r[0] as f32 * 16.0), area[1].min(r[1] as f32 * 16.0), area[2].max(r[2] as f32 * 16.0), area[3].max(r[3] as f32 * 16.0)];
        }
        log::debug!("{} pads: {} areas levelled (by up to {rise:.1}) in {:.2} ms", self.pads.len(), rects.len(), started.elapsed().as_secs_f64() * 1000.0);
        Some(PadChange { area, top })
    }

    /// The vertices up to `cells` round those of `rect` (`[x0, z0, x1, z1)`), on the map.
    fn round(&self, rect: [u32; 4], cells: u32) -> [u32; 4] {
        [rect[0].saturating_sub(cells), rect[1].saturating_sub(cells), (rect[2] + cells).min(self.field.width), (rect[3] + cells).min(self.field.height)]
    }

    /// The shores of the vertices of `rect` (`[x0, z0, x1, z1)`), measured again from the drawn heights
    /// and pushed, with the occlusion that shares their texture; and, `strands`, what they are made of
    /// (from the map's painting; a building's levelled ground leaves that as it is).
    fn push_shores(&self, queue: &wgpu::Queue, rect: [u32; 4], strands: bool) {
        let (w, e) = (self.field.width, &self.edit);
        let ground = crate::water::ShoreGround { width: w, height: self.field.height, heights: &self.field.display, sea: self.field.sea_level };
        let shore = crate::water::shores(&ground, strands.then_some(&e.avg_levels[0].2), rect);
        let across = (rect[2] - rect[0]) as usize;
        let mut texels = Vec::with_capacity(shore.lie.len() * 4);
        for (k, s) in shore.lie.iter().enumerate() {
            let (x, z) = (rect[0] as usize + k % across, rect[1] as usize + k / across);
            texels.extend_from_slice(&[e.visibility[z * w as usize + x], s[0], s[1], s[2]]);
        }
        write_packed(queue, &e.occlusion, 0, rect, &texels, 4);
        if strands {
            write_packed_layer(queue, &e.occlusion, 0, 1, rect, shore.strand.as_flattened(), 4);
        }
    }

    /// Pushes the ground's normals round the vertices of `rect` (`[x0, z0, x1, z1)`), whose drawn heights changed.
    fn push_normals(&self, queue: &wgpu::Queue, rect: [u32; 4]) {
        let rect = self.round(rect, 1);
        write_packed_layer(queue, &self.edit.occlusion, 0, NORMALS, rect, normals(&self.field.display, self.field.width, self.field.height, rect).as_flattened(), 4);
    }

    /// Pushes the drawn heights of the vertices of `rect` (`[x0, z0, x1, z1)`, changed in the
    /// height field) to the heightmap and its levels, the shores round them, what lies on the
    /// ground (stones, by the slopes), the chunk bounds and what stands on it.
    fn push_drawn(&mut self, queue: &wgpu::Queue, rect: [u32; 4]) {
        let w = self.field.width;
        let [x0, z0, x1, z1] = rect;
        if x0 >= x1 || z0 >= z1 {
            return;
        }
        let sea = self.field.sea_level;
        let e = &mut self.edit;
        for (level, r) in update_height_mips(&mut e.height_mips, &self.field.display, w, rect, sea).into_iter().enumerate() {
            write_float_region(queue, &e.heightmap, level as u32, e.height_mips[level].0, &e.height_mips[level].2, 2, r);
        }
        self.push_shores(queue, self.round(rect, crate::water::SHORE_SPREAD), false);
        self.push_normals(queue, rect);
        self.mesh.changed(rect);
        self.cover.levelled.push(self.round(rect, crate::ground_cover::ROLL as u32));
        self.bound_chunks(rect);
        update_drawn(&self.field, rect);
    }

    /// Shows the map's tiles as `look` has them, each look made the first time it is asked for. Whether
    /// the ground's colours changed with it (its average, its land's, see [`TerrainGpu::average_color`]).
    pub(crate) fn show_tiles(&mut self, queue: &wgpu::Queue, look: TileLook) -> bool {
        let was = std::mem::replace(&mut self.edit.look, look);
        if was == look {
            return false;
        }
        if was == TileLook::Combed {
            self.show_combed(queue, false);
        }
        let plated = look == TileLook::Plated;
        let turned = plated != (was == TileLook::Plated);
        if turned {
            self.show_plated(queue, plated);
        }
        if look == TileLook::Combed {
            self.show_combed(queue, true);
        }
        turned
    }

    /// The tiles as plating (see terrain_plating.rs), or as painted again.
    fn show_plated(&mut self, queue: &wgpu::Queue, plated: bool) {
        use rayon::prelude::*;
        let started = std::time::Instant::now();
        let e = &mut self.edit;
        let pixels = |tile: &[u8; TILE_SIZE * TILE_SIZE]| -> crate::terrain_strands::TilePixels { std::array::from_fn(|i| e.palette.rgb(tile[i])) };
        if plated && e.plates.is_none() {
            let tiles: Vec<crate::terrain_strands::TilePixels> = e.tiles.par_iter().map(pixels).collect();
            let (across, down) = (e.avg_levels[0].0 as usize, e.avg_levels[0].1 as usize);
            let land: Vec<bool> = (0..across * down).map(|p| self.field.tile_on_land(p % across, p / across)).collect();
            let sea = self.painted.map(|[_, sea]| crate::terrain_plating::painted_colour(sea));
            let painting = crate::terrain_plating::Painting { tiles: &tiles, shown: &e.shown, across, down, land: &land, sea };
            e.plates = Some(crate::terrain_plating::forge(&painting));
            log::info!("{} tiles made plating in {:.1} ms", tiles.len(), started.elapsed().as_secs_f64() * 1000.0);
        }
        let (means, small) = match e.plates.as_deref().filter(|_| plated) {
            Some(plates) => fill_atlas(queue, &e.atlas, e.atlas_cols, plates.len(), |t| plates[t]),
            None => fill_atlas(queue, &e.atlas, e.atlas_cols, e.tiles.len(), |t| pixels(&e.tiles[t]).map(|[r, g, b]| [r, g, b, 255])),
        };
        queue.write_buffer(&e.params, std::mem::offset_of!(TerrainParams, plated) as u64, bytemuck::bytes_of(&f32::from(plated)));
        // Everything made of the tiles' mean colours, again.
        e.tile_means = means;
        let (tw, th) = (e.avg_levels[0].0, e.avg_levels[0].1);
        e.painting.small = small;
        e.painting.lay(queue, &e.shown, [0, 0, tw, th]);
        for (c, &t) in e.avg_levels[0].2.iter_mut().zip(&e.shown) {
            *c = e.tile_means.get(t as usize).copied().unwrap_or([0.0; 3]);
        }
        self.push_means(queue, [0, 0, tw, th]);
        self.average_color = self.edit.avg_levels.last().and_then(|l| l.2.first()).copied().unwrap_or([0.0; 3]);
        (self.land_key, self.land_balance) = land_key(&self.field, &self.edit.shown, &self.edit.tile_means);
        log::debug!("tiles shown {} in {:.1} ms", if plated { "as plating" } else { "as painted" }, started.elapsed().as_secs_f64() * 1000.0);
    }

    /// The tiles with TA's hair-like strands painted over (see terrain_strands.rs), or as painted.
    fn show_combed(&mut self, queue: &wgpu::Queue, combed: bool) {
        let e = &mut self.edit;
        let pixels = |tile: &[u8; TILE_SIZE * TILE_SIZE]| -> crate::terrain_strands::TilePixels { std::array::from_fn(|i| e.palette.rgb(tile[i])) };
        if e.strands.is_none() {
            let started = std::time::Instant::now();
            let tiles: Vec<crate::terrain_strands::TilePixels> = e.tiles.iter().map(&pixels).collect();
            let (w, h) = (self.field.width as usize, self.field.height as usize);
            let found = crate::terrain_strands::clean_strands(&tiles, &e.shown, w / 2, h / 2, &self.field.heights, w, h, self.field.sea_level.clamp(0.0, 255.0) as u8);
            log::info!("strands painted over in {} of {} tiles in {:.1} ms", found.len(), tiles.len(), started.elapsed().as_secs_f64() * 1000.0);
            e.strands = Some(found);
        }
        for (t, clean) in e.strands.as_deref().unwrap_or_default() {
            let shown = if combed { **clean } else { pixels(&e.tiles[*t as usize]) };
            e.painting.small[*t as usize] = upload_tile(queue, &e.atlas, e.atlas_cols, *t, &shown);
        }
        if e.strands.as_deref().is_some_and(|s| !s.is_empty()) {
            e.painting.lay(queue, &e.shown, [0, 0, e.avg_levels[0].0, e.avg_levels[0].1]);
        }
    }

    /// Copies the tile indices of 32 px tiles `x0..x1` × `z0..z1` from `tile_map` (the whole
    /// map's, row-major) into the tile map texture and the tile-average image. Tiles past
    /// [`TerrainGpu::tile_count`] show as tile 0 until the map is loaded again. TA's unseen
    /// strip shows as loading the map shows it (see `shown_tiles`): a change at its edge, or in
    /// it, shows the whole strip again. Whether the ground was drawn again with them: what is painted over a metal
    /// world's void says whether it is open (see [`Self::set_space`]).
    pub fn update_tiles(&mut self, queue: &wgpu::Queue, tile_map: &[u16], x0: u32, z0: u32, x1: u32, z1: u32) -> bool {
        let (tw, th) = (self.edit.avg_levels[0].0, self.edit.avg_levels[0].1);
        if tile_map.len() < (tw * th) as usize {
            return false;
        }
        let strip = x1 + 1 >= tw || z1 + 5 >= th;
        if strip {
            let shown = shown_tiles(tile_map, tw as usize, th as usize, &self.edit.tile_means);
            self.upload_tiles(queue, &shown, x0, z0, x1, z1);
            self.upload_tiles(queue, &shown, tw.saturating_sub(1), 0, tw, th);
            self.upload_tiles(queue, &shown, 0, th.saturating_sub(4), tw, th);
        } else {
            self.upload_tiles(queue, tile_map, x0, z0, x1, z1);
        }
        let (e, w) = (&self.edit, self.field.width as usize);
        let [x0, x1] = [x0, x1].map(|x| (x.min(tw) * 2) as usize);
        let over_void = || strip || (z0.min(th) * 2..z1.min(th) * 2).any(|z| (x0..x1).any(|x| e.void[z as usize * w + x]));
        if !(e.sky && e.built && over_void()) {
            return false;
        }
        let marks = self.open_marks();
        self.open_to_sky(queue, Some(marks))
    }

    fn upload_tiles(&mut self, queue: &wgpu::Queue, tile_map: &[u16], x0: u32, z0: u32, x1: u32, z1: u32) {
        let e = &mut self.edit;
        let (tw, th) = (e.avg_levels[0].0, e.avg_levels[0].1);
        let (x0, z0, x1, z1) = (x0.min(tw), z0.min(th), x1.min(tw), z1.min(th));
        if x0 >= x1 || z0 >= z1 {
            return;
        }
        let count = e.tile_means.len();
        let mut indices = Vec::with_capacity(((x1 - x0) * (z1 - z0)) as usize * 2);
        for z in z0..z1 {
            for x in x0..x1 {
                let i = (z * tw + x) as usize;
                let t = if (tile_map[i] as usize) < count { tile_map[i] } else { 0 };
                indices.extend_from_slice(&t.to_le_bytes());
                e.shown[i] = t;
                e.avg_levels[0].2[i] = e.tile_means[t as usize];
            }
        }
        write_packed(queue, &e.tile_map, 0, [x0, z0, x1, z1], &indices, 2);
        e.painting.lay(queue, &e.shown, [x0, z0, x1, z1]);
        self.push_means(queue, [x0, z0, x1, z1]);
    }

    /// Pushes the mean colours of the tiles at tile positions `[x0, z0, x1, z1)`, changed in the first
    /// level of the tile averages: their coarser levels, the shores and what lies round the map with them.
    fn push_means(&mut self, queue: &wgpu::Queue, [x0, z0, x1, z1]: [u32; 4]) {
        let e = &mut self.edit;
        // The changed texels of a level as sRGB, row by row.
        let pack = |level: &[[f32; 3]], width: u32, [x0, y0, x1, y1]: [u32; 4]| -> Vec<u8> {
            let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
            for y in y0..y1 {
                for c in &level[(y * width + x0) as usize..(y * width + x1) as usize] {
                    out.extend_from_slice(&[linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255]);
                }
            }
            out
        };
        for (level, rect) in update_color_mips(&mut e.avg_levels, [x0, z0, x1, z1]).into_iter().enumerate() {
            let (width, texels) = (e.avg_levels[level].0, &e.avg_levels[level].2);
            write_packed(queue, &e.painting.texture, e.painting.averages() + level as u32, rect, &pack(texels, width, rect), 4);
        }
        // (The shores whose land is painted there: a tile shows on ground up to eight cells further
        // down the map, by its height.)
        let shown = self.round([x0 * 2, z0 * 2, x1 * 2, z1 * 2 + 8], 0);
        self.cover_changed(self.round(shown, 2));
        if self.field.sea_level > 0.0 {
            self.push_shores(queue, self.round(shown, crate::water::SHORE_SPREAD), true);
            self.mark_places(shown);
        }
        self.measure_surroundings(queue);
    }
}

/// Rectangles to draw the ground again over (`[x0, z0, x1, z1)`), those that overlap or touch
/// made one (their bounding rectangle) until none do: each is drawn and pushed to the GPU on
/// its own, a pad or a few at a time. Many at once (a game loaded, caught up, gone back in) are
/// the one rectangle round them all.
fn merged_rects<T: Copy + Ord + Default>(mut rects: Vec<[T; 4]>) -> Vec<[T; 4]> {
    const MANY: usize = 32;
    let union = |a: [T; 4], b: [T; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    if rects.len() <= MANY {
        let mut merging = true;
        while merging {
            merging = false;
            let mut i = 0;
            while i < rects.len() {
                let mut j = i + 1;
                while j < rects.len() {
                    let (a, b) = (rects[i], rects[j]);
                    if a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3] {
                        rects[i] = union(a, b);
                        rects.swap_remove(j);
                        merging = true;
                    } else {
                        j += 1;
                    }
                }
                i += 1;
            }
        }
    }
    if rects.len() > MANY / 4 * 3 {
        rects = vec![rects.iter().copied().reduce(union).unwrap_or_default()];
    }
    rects
}

/// The texels of the next level down over the changed texels `rect` of a `w` × `h` level
/// (each texel averages a 2 × 2 block), clipped to the next level's `lw` × `lh`.
fn parent_rect([x0, y0, x1, y1]: [u32; 4], lw: u32, lh: u32) -> [u32; 4] {
    [x0 / 2, y0 / 2, x1.div_ceil(2).min(lw), y1.div_ceil(2).min(lh)]
}


/// The same for the tile-average image's levels (linear colours, as `TerrainGpu::new` makes
/// them).
fn update_color_mips(levels: &mut [(u32, u32, Vec<[f32; 3]>)], rect: [u32; 4]) -> Vec<[u32; 4]> {
    let mut rects = vec![rect];
    for level in 1..levels.len() {
        let (pw, ph) = (levels[level - 1].0, levels[level - 1].1);
        let (lw, lh) = (levels[level].0, levels[level].1);
        let r = parent_rect(rects[level - 1], lw, lh);
        let (upper, lower) = levels.split_at_mut(level);
        let (src, dst) = (&upper[level - 1].2, &mut lower[0].2);
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                let mut acc = [0f32; 3];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let c = src[((y * 2 + dy).min(ph - 1) * pw + (x * 2 + dx).min(pw - 1)) as usize];
                    for k in 0..3 {
                        acc[k] += c[k] * 0.25;
                    }
                }
                dst[(y * lw + x) as usize] = acc;
            }
        }
        rects.push(r);
    }
    rects
}

/// Ambient occlusion around a change to cells `rect` of a `width` × `height` heightmap: the
/// vertices whose occlusion can change, and their values row by row, equal to a bake of the
/// whole map. A height reaches 16 cells (15 horizon steps and the tangent, then the blur), so
/// the vertices 17 cells around the change are baked again, from a window 17 cells wider still
/// (at the map's edges the window stops there, clamping as the whole map's bake does).
fn occlusion_around(width: u32, height: u32, heights: &[u8], rect: [u32; 4]) -> ([u32; 4], Vec<u8>) {
    const REACH: u32 = 17;
    let grow = |[x0, z0, x1, z1]: [u32; 4]| [x0.saturating_sub(REACH), z0.saturating_sub(REACH), (x1 + REACH).min(width), (z1 + REACH).min(height)];
    let out = grow(rect);
    let win = grow(out);
    let ww = win[2] - win[0];
    let mut window = Vec::with_capacity((ww * (win[3] - win[1])) as usize);
    for z in win[1]..win[3] {
        window.extend_from_slice(&heights[(z * width + win[0]) as usize..(z * width + win[2]) as usize]);
    }
    let visibility = crate::occlusion::terrain_visibility(ww, win[3] - win[1], &window);
    let ow = (out[2] - out[0]) as usize;
    let mut values = Vec::with_capacity(ow * (out[3] - out[1]) as usize);
    for z in out[1]..out[3] {
        let row = ((z - win[1]) * ww + out[0] - win[0]) as usize;
        values.extend_from_slice(&visibility[row..row + ow]);
    }
    (out, values)
}

/// The drawn heights round a change to cells `rect` of a `width` × `height` heightmap (TA's
/// `heights`, drawn as [`TerrainGpu::redraw`] draws the whole map: `built` or not, and in space
/// with the map's [`void_marks`]): the vertices whose drawn heights can change, and their heights
/// row by row, equal to drawing the whole map again. A height reaches [`DRAWN_REACH`] cells (in
/// space a cell further: the void beside a rock is drawn a slab under it, see [`space_ground`]),
/// so the vertices that far round the change are drawn again, from a window as far again round
/// them (at the map's edges the window stops there, clamping as the whole map's drawing does).
fn drawn_around(width: u32, height: u32, heights: &[u8], sea: f32, built: bool, marks: Option<&[f32]>, rect: [u32; 4]) -> ([u32; 4], Vec<f32>) {
    let reach = DRAWN_REACH + marks.is_some() as u32;
    let grow = |[x0, z0, x1, z1]: [u32; 4]| [x0.saturating_sub(reach), z0.saturating_sub(reach), (x1 + reach).min(width), (z1 + reach).min(height)];
    let out = grow(rect);
    let win = grow(out);
    let (ww, wh) = (win[2] - win[0], win[3] - win[1]);
    let row = |z: u32| (z * width + win[0]) as usize..(z * width + win[2]) as usize;
    let window: Vec<u8> = (win[1]..win[3]).flat_map(|z| heights[row(z)].iter().copied()).collect();
    let mut drawn = crate::terrain_surface::display_heights(ww, wh, &window, sea, built);
    if let Some(marks) = marks {
        // (The marks do not change with the heights: the heightmap keeps them, see `update_height_mips`.)
        let marks: Vec<f32> = (win[1]..win[3]).flat_map(|z| marks[row(z)].iter().copied()).collect();
        space_ground(&mut drawn, &marks, ww as usize, wh as usize, [win[0], win[1]], built);
    }
    let ow = (out[2] - out[0]) as usize;
    let mut values = Vec::with_capacity(ow * (out[3] - out[1]) as usize);
    for z in out[1]..out[3] {
        let at = ((z - win[1]) * ww + out[0] - win[0]) as usize;
        values.extend_from_slice(&drawn[at..at + ow]);
    }
    (out, values)
}

/// Uploads `packed`, the texels of `rect` (x0, y0, x1, y1) row by row, `bytes` per texel.
pub(crate) fn write_packed(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, rect: [u32; 4], packed: &[u8], bytes: u32) {
    write_packed_layer(queue, texture, level, 0, rect, packed, bytes);
}

/// [`write_packed`] into layer `layer` of a texture that has several.
fn write_packed_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, layer: u32, rect: [u32; 4], packed: &[u8], bytes: u32) {
    let [x0, y0, x1, y1] = rect;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin: wgpu::Origin3d { x: x0, y: y0, z: layer }, aspect: wgpu::TextureAspect::All },
        packed,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((x1 - x0) * bytes), rows_per_image: Some(y1 - y0) },
        wgpu::Extent3d { width: x1 - x0, height: y1 - y0, depth_or_array_layers: 1 },
    );
}

/// Tiles' mean colours, and how far apart tiles look by them: in linear light, as the strip's
/// junk has been judged from the first, and as the screen shows them (sRGB-encoded, worked out
/// when first wanted). In linear light every dark colour lies close to every other: Shore To
/// Shore's grey junk lay 0.180 from its deep sea there, the distance of two sands a shade apart
/// and a hair's breadth either side of [`JUNK_LINEAR`], so most of it was cleared and a tile in
/// eight left (grey rectangles in the water along the map's foot).
struct TileColours<'a> {
    /// Each tile's mean colour (linear), and as the screen shows it once asked for.
    means: &'a [[f32; 3]],
    shown: Vec<Option<[f32; 3]>>,
}

impl<'a> TileColours<'a> {
    fn new(means: &'a [[f32; 3]]) -> TileColours<'a> {
        TileColours { means, shown: vec![None; means.len()] }
    }

    /// Tile `t`'s colour as the screen shows it (black for a tile `means` has none of).
    fn shown(&mut self, t: u16) -> [f32; 3] {
        let Some(slot) = self.shown.get_mut(t as usize) else { return [0.0; 3] };
        *slot.get_or_insert_with(|| self.means[t as usize].map(srgb_encode))
    }

    /// The distance between tiles `a` and `b`'s mean colours in linear light.
    fn linear_distance(&self, a: u16, b: u16) -> f32 {
        let mean = |t: u16| self.means.get(t as usize).copied().unwrap_or([0.0; 3]);
        let (a, b) = (mean(a), mean(b));
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
    }

    /// How far apart tiles `a` and `b` look: 0 alike, about 1.7 black against white.
    fn distance(&mut self, a: u16, b: u16) -> f32 {
        let (a, b) = (self.shown(a), self.shown(b));
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
    }
}

/// A linear colour channel as the screen shows it (0..1).
fn srgb_encode(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// Linear-RGB distance past which a tile in TA's unseen strip is junk next to the shown tile
/// beside it (neighbouring painted ground differs by a tenth or so).
const JUNK_LINEAR: f32 = 0.18;

/// [`TileColours::distance`] past which a tile in the strip is junk too if it looks like none of
/// the shown ground round it: the dark ground a linear distance cannot tell apart (Shore To
/// Shore's flat grey lies 0.35 from its sea's blues, two shades of one sea 0.01). High, so that
/// only what is plainly foreign goes: across the install's 275 maps, 0.18 would clear 629 more
/// tiles in 69 maps, 0.26 324 in 21 (a coast crossing the strip, painted as it runs, among
/// them), 0.30 262 in 10 (247 of them Shore To Shore's).
const JUNK_DISTANCE: f32 = 0.30;

/// How many tiles either side of a tile of the unseen strip are looked at for the shown ground
/// like it, in each of the last [`JUNK_ROWS`] shown rows (or columns).
const JUNK_REACH: usize = 2;
const JUNK_ROWS: usize = 2;

/// The tile map as the terrain shows it (`tw` × `th` tiles; `means`: each tile's linear
/// colour). TA never showed the last 2 columns and the last 8 rows of cells (one tile
/// column, four tile rows): its scrolling and its minimaps stop short of them, and many maps
/// leave junk there (Painted Desert's last column is tile 0, flat blue, from its 32nd row
/// down). A tile in the last column is junk when its colour is far from the shown tile to its left
/// ([`JUNK_LINEAR`]), or when it looks like none of the shown ground near it (within
/// [`JUNK_REACH`] tiles either way in the last [`JUNK_ROWS`] shown columns:
/// [`TileColours::distance`] past [`JUNK_DISTANCE`] from every one). A tile in the last rows is
/// junk when it is far, by either measure, from every tile near it in the [`JUNK_ROWS`] rows above
/// as they are shown, the strip's own among them: a coast that wanders on down the strip stays as
/// painted. (Judged by the one tile above it, sea under land was junk, and The Gauntlet's south
/// shore was cut into squares.) Junk is replaced by the shown ground mirrored at the edge
/// (the tile to its left; in the last rows, the tile as far above the edge as it lies below),
/// tile by tile; the rest, painted like the ground beside them, stay.
fn shown_tiles(tile_map: &[u16], tw: usize, th: usize, means: &[[f32; 3]]) -> Vec<u16> {
    shown_tiles_with(tile_map, tw, th, means, JUNK_DISTANCE)
}

/// [`shown_tiles`] with its own [`JUNK_DISTANCE`] (the survey in the tests tries several).
fn shown_tiles_with(tile_map: &[u16], tw: usize, th: usize, means: &[[f32; 3]], junk_distance: f32) -> Vec<u16> {
    let mut out = tile_map.to_vec();
    if tw < 2 || th < 5 || out.len() < tw * th {
        return out;
    }
    let mut colours = TileColours::new(means);
    // (The shown ground is never changed here, so it is always read from the map as it came.)
    let mut near = Vec::with_capacity(JUNK_ROWS * (2 * JUNK_REACH + 1));
    let (shown_rows, last) = (th - 4, tw - 1);
    for y in 0..shown_rows {
        near.clear();
        for x in last.saturating_sub(JUNK_ROWS)..last {
            for yy in y.saturating_sub(JUNK_REACH)..=(y + JUNK_REACH).min(shown_rows - 1) {
                near.push(tile_map[yy * tw + x]);
            }
        }
        let (strip, beside) = (tile_map[y * tw + last], tile_map[y * tw + last - 1]);
        if colours.linear_distance(strip, beside) > JUNK_LINEAR || near.iter().all(|&n| colours.distance(strip, n) > junk_distance) {
            out[y * tw + last] = out[y * tw + last - 1];
        }
    }
    for (k, y) in (th - 4..th).enumerate() {
        for x in 0..tw {
            let x_shown = x.min(tw - 2);
            near.clear();
            // (The rows above as they are now shown: a coast wanders on down the strip.)
            for yy in y.saturating_sub(JUNK_ROWS)..y {
                for xx in x_shown.saturating_sub(JUNK_REACH)..=(x_shown + JUNK_REACH).min(tw - 2) {
                    near.push(out[yy * tw + xx]);
                }
            }
            let strip = tile_map[y * tw + x];
            if near.iter().all(|&n| colours.linear_distance(strip, n) > JUNK_LINEAR || colours.distance(strip, n) > junk_distance) {
                out[y * tw + x] = out[(shown_rows - 1).saturating_sub(k) * tw + x_shown];
            }
        }
    }
    out
}

/// Highest vertex of every chunk, row-major (a chunk's vertices include its far edges, which
/// it shares with its neighbours).
fn chunk_tops(field: &HeightField, chunks: UVec2) -> Vec<u8> {
    let mut tops = Vec::with_capacity((chunks.x * chunks.y) as usize);
    for cz in 0..chunks.y {
        for cx in 0..chunks.x {
            let mut top = 0.0f32;
            for z in cz * CHUNK_CELLS..=(cz + 1) * CHUNK_CELLS {
                for x in cx * CHUNK_CELLS..=(cx + 1) * CHUNK_CELLS {
                    top = top.max(field.vertex(x as i32, z as i32));
                }
            }
            tops.push(top as u8);
        }
    }
    tops
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    /// Every kind of ground that a frame may have has a shader of its own, and what is drawn in its place until that is
    /// there lacks nothing that its ground needs but the plating.
    #[test]
    fn every_kind_of_ground_has_its_shader() {
        let all = GroundKind::all();
        for (i, kind) in all.iter().enumerate() {
            assert!(!all[..i].contains(kind), "{kind:?} twice");
            assert_eq!(all.iter().filter(|k| k.name() == kind.name()).count(), 1, "{}", kind.name());
            for other in kind.instead().into_iter().filter(|_| !kind.space) {
                assert!(all.contains(&other), "{other:?} for {kind:?}");
                assert!(other.beyond == kind.beyond && !other.afar && !other.space && (!other.plated || kind.plated));
                assert!(other.sea == kind.sea || other.sea == Sea::Any, "{other:?} for {kind:?}");
            }
            // (Those that only draw faster may always be done without.)
            assert!(!kind.leaner() || kind.instead().iter().any(|o| !o.leaner() && o.plated == kind.plated), "{kind:?}");
        }
        for bits in 0..128 {
            let [sea, shores, plated, open, murky, afar, space] = std::array::from_fn(|k| bits >> k & 1 == 1);
            let shown = GroundShown { sea, shores, plated, open, murky };
            assert!(all.contains(&GroundKind::whole(&shown, space)));
            // (Without a sea all of it is dry.)
            for place in Place::ALL.into_iter().filter(|&place| sea || place == Place::Dry) {
                let kind = GroundKind::lying(place, afar, &shown, space);
                assert!(all.contains(&kind), "{kind:?} in {place:?}, {shown:?}");
                let sea = match place {
                    _ if space && sea => Sea::Any,
                    Place::Dry => Sea::None,
                    Place::Shore if shores => Sea::Drawn,
                    Place::Deep if murky => Sea::Deep,
                    _ => Sea::Any,
                };
                assert_eq!((kind.sea, kind.space, kind.beyond), (sea, space, false));
            }
        }
    }
}

#[cfg(test)]
mod space_tests {
    use super::*;

    #[test]
    fn a_rock_in_space_ends_in_a_slab() {
        // A 6 x 6 map, a rock of 2 x 2 at 100 in the middle, the rest void.
        let (w, h) = (6usize, 6usize);
        let void: Vec<bool> = (0..w * h).map(|i| !((2..4).contains(&(i % w)) && (2..4).contains(&(i / w)))).collect();
        let mut drawn: Vec<f32> = void.iter().map(|&v| if v { 0.0 } else { 100.0 }).collect();
        let marks = void_marks(&void, w, h, false);
        space_ground(&mut drawn, &marks, w, h, [0, 0], false);
        // The rock as it was, the void round it a slab below it, the void beyond as it was.
        assert_eq!(drawn[2 * w + 2], 100.0);
        assert!((100.0 - 66.0..=100.0 - 22.0).contains(&drawn[w + 1]), "{}", drawn[w + 1]);
        assert_eq!(drawn[0], 0.0);
        // The void is told from the rock, and so small a rock is no bridge.
        assert!(marks.iter().zip(&void).all(|(&m, &v)| m == if v { VOID_MARK } else { 0.0 }));
        // On a metal world it is cut square: a slab as thick all round.
        assert!(void_marks(&void, w, h, true) == marks);
        let mut drawn: Vec<f32> = void.iter().map(|&v| if v { 0.0 } else { 100.0 }).collect();
        space_ground(&mut drawn, &marks, w, h, [0, 0], true);
        let beside = |i: usize| (1..5).contains(&(i % w)) && (1..5).contains(&(i / w));
        assert!((0..w * h).all(|i| drawn[i] == if !void[i] { 100.0 } else if beside(i) { 100.0 - VOID_SLAB } else { 0.0 }));
    }

    #[test]
    fn a_bridge_across_the_void_is_told_from_the_rocks_by_its_straight_edges() {
        // Two rocks either side of a map 60 x 60, their shores bent; from one to the other a bridge 9 wide, and one
        // aslant, 45 degrees.
        let (w, h) = (60usize, 60usize);
        let shore = |z: usize| 10 + (z * 7 % 5) + z % 3;
        let level = |x: usize, z: usize| (20..29).contains(&z) && x < 58;
        let aslant = |x: usize, z: usize| (x as i64 - z as i64 + 30).abs() <= 5 && x < 40;
        let rock = |x: usize, z: usize| x < shore(z) || x >= 60 - shore(59 - z);
        let void: Vec<bool> = (0..w * h).map(|i| (i % w, i / w)).map(|(x, z)| !(rock(x, z) || level(x, z) || aslant(x, z))).collect();
        let marks = void_marks(&void, w, h, false);
        let built = |x: usize, z: usize| marks[z * w + x] >= BUILT_MARK;
        // The bridge from edge to edge and the void beside it; not the rocks.
        assert!((22..38).all(|x| built(x, 20) && built(x, 28) && built(x, 19) && built(x, 29)));
        assert!((0..60).filter(|z| !(18..31).contains(z)).all(|z| !built(3, z) && !built(56, z)));
        // The one aslant, where nothing else is near.
        assert!((18..22).all(|x| built(x, x + 30) && built(x, x + 35) && built(x, x + 25)));
        // Its sides hang as thick as what is built, the rocks' as they will.
        let mut drawn: Vec<f32> = void.iter().map(|&v| if v { 0.0 } else { 100.0 }).collect();
        space_ground(&mut drawn, &marks, w, h, [0, 0], false);
        assert_eq!(drawn[29 * w + 30], 100.0 - VOID_SLAB);
    }

    /// A building by a rock's edge in space: the ground its pad levels goes to the heightmap as
    /// drawing the whole map again with the pad draws it, and the void round it stays nothing
    /// (its marks kept), not ground.
    #[test]
    fn a_building_by_a_rock_s_edge_in_space_leaves_the_void_round_it_out() {
        // A 24 x 24 map: a rock at 100 west of x = 12, the void east of it.
        let (w, h) = (24u32, 24u32);
        let void: Vec<bool> = (0..w * h).map(|i| i % w >= 12).collect();
        let mut drawn: Vec<f32> = void.iter().map(|&v| if v { 0.0 } else { 100.0 }).collect();
        let marks = void_marks(&void, w as usize, h as usize, false);
        space_ground(&mut drawn, &marks, w as usize, h as usize, [0, 0], false);
        // The heightmap's levels as `TerrainGpu::redraw` makes them.
        let levels_of = |display: &[f32]| {
            let mut texels = height_texels(display, 0.0);
            for (i, &m) in marks.iter().enumerate().filter(|m| *m.1 > 0.0) {
                texels[i * 2 + 1] = m;
            }
            float_mips(w, h, 2, &texels)
        };
        let mut levels = levels_of(&drawn);
        // A building of 3 x 3 cells against the rock's edge, its base 4 over the rock: the bank
        // round its pad reaches out over the void.
        let mut pads = crate::terrain_pads::Pads::new(w, h, 0.0);
        let mut display = drawn.clone();
        let reach = pads.add(&display, GroundPad { cells: [8, 10, 11, 13], height: 104.0, tick: 0 }).expect("a pad laid");
        pads.apply(reach, &mut display);
        assert!(display != drawn, "the pad levels the ground");
        let reach = reach.map(|v| v as u32);
        assert!(marks[(12 * w + 14) as usize] == VOID_MARK && reach[0] <= 14 && 14 < reach[2], "the void lies in the pad's reach");
        update_height_mips(&mut levels, &display, w, reach, 0.0);
        assert!(levels == levels_of(&display), "the heightmap as drawing the whole map again with the pad makes it");
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    #[test]
    fn steep_cells_split_along_their_level_diagonal() {
        // A lip rising from the north-west corner to the south-east one (running south-west to
        // north-east): split along the other diagonal, the slope is a plane through the cell.
        let lip = [0.0, 20.0, 20.0, 40.0];
        assert!(split_flipped(lip));
        for (tx, tz) in [(0.5f32, 0.5f32), (0.25, 0.75), (0.9, 0.3), (0.1, 0.2)] {
            assert!((cell_height(lip, tx, tz) - 40.0 * (tx + tz) / 2.0).abs() < 1e-4, "{tx}, {tz}");
        }
        // Gentle ground, and a slope the first split already draws, keep it.
        assert!(!split_flipped([0.0, 4.0, 4.0, 14.0]));
        assert!(!split_flipped([20.0, 0.0, 40.0, 20.0]));
        // Both splits meet every corner, and agree along the cell's sides (no cracks).
        for h in [lip, [5.0, 60.0, 9.0, 31.0], [80.0, 10.0, 12.0, 79.0]] {
            for (tx, tz, want) in [(0.0, 0.0, h[0]), (1.0, 0.0, h[1]), (0.0, 1.0, h[2]), (1.0, 1.0, h[3])] {
                assert!((cell_height(h, tx, tz) - want).abs() < 1e-4);
            }
            for t in [0.2f32, 0.5, 0.8] {
                assert!((cell_height(h, t, 0.0) - (h[0] + (h[1] - h[0]) * t)).abs() < 1e-4);
                assert!((cell_height(h, 1.0, t) - (h[1] + (h[3] - h[1]) * t)).abs() < 1e-4);
            }
        }
        // The height field draws the same.
        let field = HeightField { width: 2, height: 2, heights: vec![0, 20, 20, 40], sea_level: 0.0, display: Vec::new() };
        assert!((field.sample(8.0, 8.0) - 20.0).abs() < 1e-4);
    }

    #[test]
    fn junk_in_the_strip_ta_never_showed_becomes_the_ground_beside_it() {
        // 4 x 7 tiles: 0 sand, 1 darker sand, 2 blue junk. The last column and the last
        // four rows are the unseen strip.
        let means = [[0.35, 0.22, 0.12], [0.30, 0.20, 0.11], [0.09, 0.14, 0.47]];
        #[rustfmt::skip]
        let map = [
            1, 0, 1, 2,
            0, 1, 0, 2,
            1, 0, 1, 1,
            0, 0, 1, 2,
            0, 2, 0, 0,
            2, 2, 1, 2,
            0, 0, 0, 0,
        ];
        let shown = shown_tiles(&map, 4, 7, &means);
        assert_eq!(&shown[..8], &[1, 0, 1, 1, 0, 1, 0, 0], "junk in the last column: the tile to its left");
        assert_eq!(&shown[8..12], &[1, 0, 1, 1], "ground like its neighbour stays");
        // The last four rows, junk judged against the last shown row (1, 0, 1, 1) and
        // replaced by the rows above mirrored at the edge: the first by that row, the second
        // by the one above it, and so on.
        #[rustfmt::skip]
        assert_eq!(&shown[12..], &[
            0, 0, 1, 1,
            0, 1, 0, 0,
            1, 0, 1, 1,
            0, 0, 0, 0,
        ]);
    }

    /// Shore To Shore's foot, 12 x 9 tiles: five rows of deep sea (tiles 0 and 1, two shades of
    /// it) over four rows of grey junk (tiles 2 and 3, a shade apart), the means as measured
    /// there: the grey lies 0.1800 to 0.1810 from the sea in linear light.
    fn shore_to_shore() -> (Vec<u16>, [[f32; 3]; 4]) {
        let means = [[0.015, 0.085, 0.207], [0.014, 0.083, 0.204], [0.164, 0.168, 0.150], [0.163, 0.167, 0.149]];
        let mut map = Vec::new();
        for y in 0..9 {
            for x in 0..12 {
                map.push(if y < 5 { (x % 2) as u16 } else { 2 + (x % 8 == 0) as u16 });
            }
        }
        (map, means)
    }

    #[test]
    fn grey_junk_by_a_dark_sea_is_cleared_whatever_its_hair_of_distance() {
        let (map, means) = shore_to_shore();
        let linear = |a: u16, b: u16| (0..3).map(|k| (means[a as usize][k] - means[b as usize][k]).powi(2)).sum::<f32>().sqrt();
        assert!((0.175..0.185).contains(&linear(0, 2)) && (0.175..0.185).contains(&linear(1, 3)), "the knife edge the old threshold sat on");
        let shown = shown_tiles(&map, 12, 9, &means);
        assert!(shown[..5 * 12] == map[..5 * 12], "the shown ground is not touched");
        for (i, &t) in shown.iter().enumerate().skip(5 * 12) {
            assert!(t < 2, "tile {} of the strip (row {}) is still junk: {t}", i % 12, i / 12);
        }
        // Mirrored at the edge: the first strip row is the last shown one, the second the one
        // above it (and the last column's tile is its neighbour's).
        let mirrored = |row: usize| (0..12).map(|x| map[row * 12 + x.min(10)]).collect::<Vec<_>>();
        assert_eq!(&shown[5 * 12..6 * 12], &mirrored(4)[..]);
        assert_eq!(&shown[6 * 12..7 * 12], &mirrored(3)[..]);
    }

    #[test]
    fn a_strip_painted_like_the_ground_round_it_stays() {
        // 0 and 1 dark sea, 2 grey rock, 3 grey junk: the rock and the sea are 0.17 apart in
        // linear light (under the old threshold) and 0.33 as the screen shows them. A coast
        // reaching the foot, rock on the left of the shown rows and sea on the right; in the strip
        // the coast runs on two tiles further east, so rock lies under sea (unlike the tile above
        // it, like the rock a tile or two off). And one grey tile among the sea.
        let means = [[0.015, 0.085, 0.207], [0.014, 0.083, 0.204], [0.15, 0.15, 0.13], [0.164, 0.168, 0.150]];
        #[rustfmt::skip]
        let map = [
            2, 2, 2, 2, 2, 2, 0, 1, 0, 1, 0, 1,
            2, 2, 2, 2, 2, 2, 1, 0, 1, 0, 1, 0,
            2, 2, 2, 2, 2, 2, 0, 1, 0, 1, 0, 1,
            2, 2, 2, 2, 2, 2, 1, 0, 1, 0, 1, 0,
            2, 2, 2, 2, 2, 2, 0, 1, 0, 1, 0, 1,
            2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 1, 0,
            2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 0, 1,
            2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 3, 0,
            2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 0, 1,
        ];
        let mut colours = TileColours::new(&means);
        assert!(colours.linear_distance(0, 2) < JUNK_LINEAR, "the old rule leaves the rock under the sea");
        assert!(colours.distance(0, 2) > JUNK_DISTANCE, "the rock looks unlike the sea");
        let shown = shown_tiles(&map, 12, 9, &means);
        let mut want = map;
        // (The junk: the tile three rows into the strip, so the shown row three above the edge
        // mirrored: the sea tile at (4 - 2, 10).)
        want[7 * 12 + 10] = map[2 * 12 + 10];
        assert_eq!(shown, want, "the strip as painted stays, bar the junk");
        // The same rock under a sea with no rock near it is junk.
        let mut far = map;
        for row in far.chunks_mut(12).take(5) {
            row.fill(0);
        }
        let shown = shown_tiles(&far, 12, 9, &means);
        assert!(shown[5 * 12..].iter().all(|&t| t < 2), "a rock far from any is junk in a sea");
    }

    /// The Gauntlet's south shore: the coast slants on down the strip, further from where it
    /// left the shown rows with every row, sea under sand all along it.
    #[test]
    fn a_coast_slanting_down_the_strip_stays_as_painted() {
        let means = [[0.015, 0.085, 0.207], [0.45, 0.30, 0.20]];
        let map: Vec<u16> = (0..9).flat_map(|y: usize| (0..16).map(move |x: usize| u16::from(x < 14 - y.saturating_sub(3) * 2))).collect();
        assert!(TileColours::new(&means).linear_distance(0, 1) > JUNK_LINEAR, "sand and sea are far apart");
        assert_eq!(shown_tiles(&map, 16, 9, &means), map);
    }

    /// A metal world's void is open where it is painted as space is, and there alone: not along the rim of a shaft, nor on a
    /// lower deck, dark as its shadows are.
    #[test]
    fn a_metal_worlds_painted_void_is_closed() {
        const W: usize = 12;
        let map: Vec<char> = "\
            ............\
            .####..vvv..\
            .####..v.v..\
            .####..vvv..\
            .##b#.......\
            ........dddd\
            ..d.....bbbb"
            .chars()
            .collect();
        // (`#` space, `b` a shadow or a star's light in it, `v` a rim, `d` a deck.)
        let void: Vec<bool> = map.iter().map(|&c| c != '.').collect();
        let open = open_void(&void, W, map.len() / W, |k| map[k] == '#' || map[k] == 'b' && k / W == 6);
        for (k, &c) in map.iter().enumerate() {
            let space = c == '#' || c == 'b' && k / W == 4;
            assert_eq!(open[k], space, "{c} at {}, {}", k % W, k / W);
        }
    }

    /// A quarter of a tile is found and judged by its own pixels.
    #[test]
    fn a_cell_shows_its_quarter_of_the_tile() {
        let palette = Palette::parse(&(0..256u32).flat_map(|i| [i as u8, i as u8, i as u8, 0]).collect::<Vec<u8>>()).unwrap();
        let tile: [u8; TILE_SIZE * TILE_SIZE] = std::array::from_fn(|i| [10, 60, 110, 160][i / TILE_SIZE / 16 * 2 + i % TILE_SIZE / 16]);
        let shown = [7, 3, 5, 9];
        assert_eq!(cell_quarter(&shown, 4, 4 * 2 + 3), Some((9, 1)));
        assert_eq!(cell_quarter(&shown, 4, 4), Some((7, 2)));
        assert_eq!(cell_quarter(&shown, 4, 4 * 4), None);
        assert_eq!([0, 1, 2, 3].map(|quarter| quarter_light(&tile, quarter, &palette)), [10.0, 60.0, 110.0, 160.0]);
    }

    /// Every installed map's void that would not be open on a metal world ([`open_void`]): its patches, how high their cells
    /// lie beside those round them, and how light they are painted (`cargo test --release -p ta_render --lib the_closed_voids -- --ignored
    /// --nocapture`; `TA_VOID_MAPS=metal isles,...` each patch of those maps, the open ones too).
    #[test]
    #[ignore = "surveys every map of the install"]
    fn the_closed_voids_of_every_installed_map() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        vfs.mount_builtin();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let only = std::env::var("TA_VOID_MAPS").unwrap_or_default();
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        for path in maps.iter().filter(|p| only.is_empty() || only.split(',').any(|o| p.contains(o))) {
            let Ok(map) = ta_formats::tnt::TntMap::parse(&vfs.read(path).unwrap()) else { continue };
            let (w, h) = (map.width as usize, map.height as usize);
            let void: Vec<bool> = map.features.iter().map(|&f| f == ta_formats::tnt::FEATURE_VOID).collect();
            let all = void.iter().filter(|&&v| v).count();
            if all == 0 {
                continue;
            }
            let tiles: Vec<[u8; TILE_SIZE * TILE_SIZE]> = map.tiles.iter().map(|t| **t).collect();
            let light = |k: usize| cell_quarter(&map.tile_map, w, k).map_or(0.0, |(tile, quarter)| quarter_light(&tiles[tile], quarter, &palette));
            let started = std::time::Instant::now();
            let open = open_void(&void, w, h, |k| light(k) < BLACK);
            let took = started.elapsed();
            let closed = (0..w * h).filter(|&k| void[k] && !open[k]).count();
            // (Of the open ones: how many are painted black, and how many light.)
            let lights: Vec<f32> = (0..w * h).filter(|&k| open[k]).map(light).collect();
            let (dark, lit) = (lights.iter().filter(|&&l| l < BLACK).count(), lights.iter().filter(|&&l| l > 40.0).count());
            eprintln!("{path}: {closed} of {all} void cells closed, found in {took:?}; of the {} open {dark} black, {lit} light", lights.len());
            let mut seen = vec![false; w * h];
            let mut told = 0;
            for from in (0..w * h).filter(|&k| void[k]) {
                if std::mem::replace(&mut seen[from], true) {
                    continue;
                }
                let (mut patch, mut round, mut at) = (vec![from], Vec::new(), 0);
                while let Some(&k) = patch.get(at) {
                    at += 1;
                    for n in ground_round(|_| true, (k % w) as i64, (k / w) as i64, w as i64, h as i64) {
                        if !void[n] {
                            round.push(n);
                        } else if !std::mem::replace(&mut seen[n], true) {
                            patch.push(n);
                        }
                    }
                }
                if open[from] && only.is_empty() || told >= 60 {
                    continue;
                }
                told += 1;
                let span = |values: &mut dyn Iterator<Item = f32>| values.fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
                let (ours, theirs) = (span(&mut patch.iter().map(|&k| map.heights[k] as f32)), span(&mut round.iter().map(|&k| map.heights[k] as f32)));
                let lit = span(&mut patch.iter().map(|&k| light(k)));
                let (x, z) = (span(&mut patch.iter().map(|&k| (k % w * 16) as f32)), span(&mut patch.iter().map(|&k| (k / w * 16) as f32)));
                eprintln!("  {} {} at {x:?}, {z:?}: high {ours:?}, round it {theirs:?}; painted {lit:?}, {} black", if open[from] { "open" } else { "closed" }, patch.len(), patch.iter().filter(|&&k| light(k) < BLACK).count());
            }
        }
    }

    /// Every installed map's unseen strip, judged as the terrain does and as it was (linear
    /// light, the tile beside it alone): how many tiles each clears, and how many more the
    /// terrain clears at other `JUNK_DISTANCE`s (`cargo test --release -p ta_render --lib
    /// the_unseen_strips -- --ignored --nocapture`).
    #[test]
    #[ignore = "surveys every map of the install"]
    fn the_unseen_strips_of_every_installed_map() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let lut = srgb_to_linear_lut();
        let old = |tile_map: &[u16], tw: usize, th: usize, means: &[[f32; 3]]| {
            let colours = TileColours::new(means);
            let mut out = tile_map.to_vec();
            for y in 0..th - 4 {
                let (strip, beside) = (y * tw + tw - 1, y * tw + tw - 2);
                if colours.linear_distance(out[strip], out[beside]) > JUNK_LINEAR {
                    out[strip] = out[beside];
                }
            }
            for (k, y) in (th - 4..th).enumerate() {
                for x in 0..tw {
                    let x_shown = x.min(tw - 2);
                    let (strip, above, mirrored) = (y * tw + x, (th - 5) * tw + x_shown, (th - 5).saturating_sub(k) * tw + x_shown);
                    if colours.linear_distance(out[strip], out[above]) > JUNK_LINEAR {
                        out[strip] = out[mirrored];
                    }
                }
            }
            out
        };
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        let tries = [0.18f32, 0.22, 0.26, 0.30, 0.36, 0.45];
        let mut added = [0usize; 6];
        let mut changed = [0usize; 6];
        let mut lost = 0usize;
        for path in &maps {
            let Ok(map) = ta_formats::tnt::TntMap::parse(&vfs.read(path).unwrap()) else { continue };
            let (tw, th) = ((map.width / 2) as usize, (map.height / 2) as usize);
            if tw < 4 || th < 6 || map.tile_map.len() < tw * th {
                continue;
            }
            let means: Vec<[f32; 3]> = map
                .tiles
                .iter()
                .map(|t| {
                    let mut sum = [0f32; 3];
                    for &i in t.iter() {
                        let [r, g, b] = palette.rgb(i);
                        sum = [sum[0] + lut[r as usize], sum[1] + lut[g as usize], sum[2] + lut[b as usize]];
                    }
                    sum.map(|s| s / (t.len() as f32))
                })
                .collect();
            let was = old(&map.tile_map, tw, th, &means);
            let mut line = format!("{path}: {tw}x{th} tiles, cleared {} before;", (0..tw * th).filter(|&i| was[i] != map.tile_map[i]).count());
            let mut any = false;
            for (n, &t) in tries.iter().enumerate() {
                let now = shown_tiles_with(&map.tile_map, tw, th, &means, t);
                // (Tiles the old rule cleared and this one leaves: a coast running on down the
                // strip, unlike the tile above it but like one a tile or two off.)
                if t == JUNK_DISTANCE {
                    let kept = (0..tw * th).filter(|&i| was[i] != map.tile_map[i] && now[i] == map.tile_map[i]).count();
                    lost += kept;
                    line += &format!(" -{kept} kept again;");
                    any |= kept > 0;
                }
                let more = (0..tw * th).filter(|&i| now[i] != map.tile_map[i] && was[i] == map.tile_map[i]).count();
                added[n] += more;
                changed[n] += (more > 0) as usize;
                any |= more > 0;
                line += &format!(" +{more} at {t}");
            }
            if any {
                eprintln!("{line}");
            }
        }
        eprintln!("{} maps; tiles the old rule cleared and a new one left: {lost}", maps.len());
        for (n, &t) in tries.iter().enumerate() {
            eprintln!("JUNK_DISTANCE {t}: {} more tiles cleared, in {} maps", added[n], changed[n]);
        }
    }

    /// The foot of the maps in `TA_STRIP_MAPS` (names as the install lists them, lower case,
    /// comma apart), as stored, as the strip was shown and as it is, each a picture in
    /// `TA_STRIP_OUT` (the last eight rows of tiles, eight pixels a tile).
    #[test]
    #[ignore = "writes pictures of the maps' unseen strips"]
    fn the_unseen_strips_as_pictures() {
        let (Ok(maps), Some(out)) = (std::env::var("TA_STRIP_MAPS"), std::env::var_os("TA_STRIP_OUT")) else { return };
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let lut = srgb_to_linear_lut();
        for name in maps.split(',') {
            let Some(map) = vfs.read_opt(&format!("maps/{}.tnt", name.trim())).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok()) else {
                eprintln!("{name}: not found");
                continue;
            };
            let (tw, th) = ((map.width / 2) as usize, (map.height / 2) as usize);
            let means: Vec<[f32; 3]> = map
                .tiles
                .iter()
                .map(|t| {
                    let mut sum = [0f32; 3];
                    for &i in t.iter() {
                        let [r, g, b] = palette.rgb(i);
                        sum = [sum[0] + lut[r as usize], sum[1] + lut[g as usize], sum[2] + lut[b as usize]];
                    }
                    sum.map(|s| s / (t.len() as f32))
                })
                .collect();
            // The strip as it was shown: the tile beside it alone, in linear light.
            let colours = TileColours::new(&means);
            let mut was = map.tile_map.clone();
            for y in 0..th - 4 {
                let (strip, beside) = (y * tw + tw - 1, y * tw + tw - 2);
                if colours.linear_distance(was[strip], was[beside]) > JUNK_LINEAR {
                    was[strip] = was[beside];
                }
            }
            for (k, y) in (th - 4..th).enumerate() {
                for x in 0..tw {
                    let x_shown = x.min(tw - 2);
                    let (strip, above, mirrored) = (y * tw + x, (th - 5) * tw + x_shown, (th - 5).saturating_sub(k) * tw + x_shown);
                    if colours.linear_distance(was[strip], was[above]) > JUNK_LINEAR {
                        was[strip] = was[mirrored];
                    }
                }
            }
            let now = shown_tiles(&map.tile_map, tw, th, &means);
            for (label, tiles) in [("stored", &map.tile_map), ("before", &was), ("after", &now)] {
                let marked: Vec<bool> = (0..tw * th).map(|i| label == "after" && now[i] != map.tile_map[i] && was[i] == map.tile_map[i]).collect();
                let rows = 8.min(th);
                let (w, h) = (tw * 8, rows * 8);
                let mut rgb = vec![0u8; w * h * 3];
                for ty in 0..rows {
                    for tx in 0..tw {
                        let tile = &map.tiles[tiles[(th - rows + ty) * tw + tx] as usize];
                        for y in 0..8 {
                            for x in 0..8 {
                                let mut c = palette.rgb(tile[(y * 4 + 2) * 32 + x * 4 + 2]);
                                if marked[(th - rows + ty) * tw + tx] && (x == 0 || y == 0 || x == 7 || y == 7) {
                                    c = [255, 0, 0];
                                }
                                let o = ((ty * 8 + y) * w + tx * 8 + x) * 3;
                                rgb[o..o + 3].copy_from_slice(&c);
                            }
                        }
                    }
                }
                let file = std::path::Path::new(&out).join(format!("{}_{label}.png", name.trim().replace(' ', "_")));
                image::save_buffer(&file, &rgb, w as u32, h as u32, image::ColorType::Rgb8).unwrap();
            }
            eprintln!("{name}: {tw}x{th} tiles, pictures written");
        }
    }

    /// Deterministic noise bytes.
    fn noise(n: usize, seed: u64) -> Vec<u8> {
        let mut x = seed | 1;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    }

    #[test]
    fn edited_mips_equal_a_rebuild() {
        // Odd sizes: the mip chain drops a row or column on the way down.
        let (w, h) = (37u32, 29u32);
        let mut level0: Vec<f32> = noise((w * h * 2) as usize, 3).iter().map(|&b| b as f32 / 255.0).collect();
        let mut levels = float_mips(w, h, 2, &level0);
        let rect = [5, 7, 16, 11];
        for (y, x) in (rect[1]..rect[3]).flat_map(|y| (rect[0]..rect[2]).map(move |x| (y, x))) {
            for c in 0..2 {
                level0[((y * w + x) * 2 + c) as usize] = 1.0 - level0[((y * w + x) * 2 + c) as usize];
            }
        }
        levels[0].2.clone_from(&level0);
        let rects = update_float_mips(&mut levels, 2, rect);
        assert_eq!(levels, float_mips(w, h, 2, &level0), "every level as a rebuild makes it");
        assert_eq!(rects[1], [2, 3, 8, 6]);
        assert_eq!(rects.len(), levels.len());
    }

    #[test]
    fn pads_far_apart_are_levelled_apart_and_many_at_once_together() {
        // Two that overlap and one that touches them become one; one far off stays its own.
        let rects = merged_rects(vec![[0, 0, 10, 10], [8, 8, 20, 20], [20, 0, 30, 8], [100, 100, 110, 110]]);
        assert_eq!(rects.len(), 2);
        assert!(rects.contains(&[0, 0, 30, 20]) && rects.contains(&[100, 100, 110, 110]));
        // Many: the one rectangle round them all.
        let many: Vec<[i32; 4]> = (0..40).map(|i| [i * 50, 0, i * 50 + 10, 10]).collect();
        assert_eq!(merged_rects(many), vec![[0, 0, 39 * 50 + 10, 10]]);
    }

    /// The ground's heights go to the graphics card rounded down, never up: the ground levelled
    /// under a building (at its base) never comes up through the faces lifted just over it.
    #[test]
    fn heights_are_never_drawn_above_where_they_are() {
        for h in [0.0f32, 1.0, 37.25, 64.0, 85.0, 100.3, 127.9, 128.0, 128.6, 150.07, 200.0, 254.9, 255.0] {
            let bits = half_bits_floor(h / 255.0);
            let back = half_value(bits) * 255.0;
            assert!(back <= h, "{h}: drawn at {back}, above it");
            assert!(h - back <= 0.125, "{h}: drawn at {back}, more than a half's step under it");
        }
        // (The marks beside them, kept exactly.)
        for mark in [0.0f32, 1.0, VOID_MARK, BUILT_MARK, VOID_MARK + BUILT_MARK] {
            assert_eq!(half_value(half_bits_floor(mark)), mark);
        }
    }

    #[test]
    fn half_floats_keep_the_drawn_heights() {
        for h in [0.0f32, 1.0, 37.25, 85.0, 128.6, 200.0, 254.9, 255.0] {
            let bits = half_bits(h / 255.0);
            // Back from the bits: sign 0, exponent, mantissa.
            let (e, m) = ((bits >> 10) as i32, (bits & 0x3FF) as f32);
            let back = if e == 0 { 0.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) * 255.0 };
            assert!((back - h).abs() <= 0.07, "{h}: {back}");
        }
    }

    #[test]
    fn edited_tile_averages_equal_a_rebuild() {
        let (w, h) = (13u32, 10u32);
        let colour = |b: &[u8]| [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0];
        let rebuild = |level0: &[[f32; 3]]| {
            // As `TerrainGpu::new` builds the tile-average levels.
            let mut out = Vec::new();
            let (mut cur, mut cw, mut ch) = (level0.to_vec(), w, h);
            let count = 32 - w.max(h).leading_zeros();
            for _ in 0..count {
                out.push((cw, ch, cur.clone()));
                let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1));
                let mut next = vec![[0f32; 3]; (nw * nh) as usize];
                for y in 0..nh {
                    for x in 0..nw {
                        let mut acc = [0f32; 3];
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let c = cur[((y * 2 + dy).min(ch - 1) * cw + (x * 2 + dx).min(cw - 1)) as usize];
                            for k in 0..3 {
                                acc[k] += c[k] * 0.25;
                            }
                        }
                        next[(y * nw + x) as usize] = acc;
                    }
                }
                (cur, cw, ch) = (next, nw, nh);
            }
            out
        };
        let mut level0: Vec<[f32; 3]> = noise((w * h * 3) as usize, 9).chunks(3).map(colour).collect();
        let mut levels = rebuild(&level0);
        for i in [3usize, 4, 16, 17, 120] {
            level0[i] = [0.9, 0.1, 0.4];
        }
        levels[0].2.clone_from(&level0);
        update_color_mips(&mut levels, [3, 0, 5, 10]);
        assert_eq!(levels, rebuild(&level0));
    }

    #[test]
    fn occlusion_around_a_change_equals_a_bake_of_the_whole_map() {
        let (w, h) = (96u32, 80u32);
        // Rolling hills, so the occlusion is far from uniform.
        let mut heights: Vec<u8> = (0..w * h).map(|i| ((((i % w) as f32 * 0.21).sin() + ((i / w) as f32 * 0.17).cos()) * 50.0 + 110.0) as u8).collect();
        for rect in [[40u32, 30, 47, 38], [0, 0, 6, 5], [90, 70, 96, 80]] {
            let before = crate::occlusion::terrain_visibility(w, h, &heights);
            let mut edited = heights.clone();
            for z in rect[1]..rect[3] {
                for x in rect[0]..rect[2] {
                    edited[(z * w + x) as usize] = 250;
                }
            }
            let after = crate::occlusion::terrain_visibility(w, h, &edited);
            let (out, values) = occlusion_around(w, h, &edited, rect);
            let inside = |x: u32, z: u32| x >= out[0] && x < out[2] && z >= out[1] && z < out[3];
            for z in 0..h {
                for x in 0..w {
                    let i = (z * w + x) as usize;
                    if inside(x, z) {
                        assert_eq!(values[((z - out[1]) * (out[2] - out[0]) + x - out[0]) as usize], after[i], "baked again at ({x}, {z}) for {rect:?}");
                    } else {
                        assert_eq!(before[i], after[i], "({x}, {z}) is out of reach of {rect:?}");
                    }
                }
            }
            heights = edited;
        }
    }

    #[test]
    fn the_ground_drawn_round_a_change_equals_the_whole_map_drawn_again() {
        let (w, h) = (96u32, 80u32);
        let hills: Vec<u8> = (0..w * h).map(|i| ((((i % w) as f32 * 0.21).sin() + ((i / w) as f32 * 0.17).cos()) * 50.0 + 110.0) as u8).collect();
        // In space: a rock west of x = 48 (a hole in it) in the void; the same of steel.
        let void: Vec<bool> = (0..w * h).map(|i| (i % w) >= 48 || ((20..26).contains(&(i % w)) && (50..55).contains(&(i / w)))).collect();
        for (space, built) in [(false, false), (false, true), (true, false), (true, true)] {
            let marks = void_marks(&void, w as usize, h as usize, built);
            let void = space.then_some(&marks[..]);
            // As `TerrainGpu::redraw` draws it.
            let whole = |heights: &[u8]| {
                let mut drawn = crate::terrain_surface::display_heights(w, h, heights, 0.0, built);
                if let Some(marks) = void {
                    space_ground(&mut drawn, marks, w as usize, h as usize, [0, 0], built);
                }
                drawn
            };
            let mut heights = hills.clone();
            // By the rock's edge, in the void beside it, at the map's corners.
            for rect in [[40u32, 30, 48, 38], [48, 10, 52, 14], [0, 0, 6, 5], [90, 70, 96, 80]] {
                let before = whole(&heights);
                let mut edited = heights.clone();
                for z in rect[1]..rect[3] {
                    for x in rect[0]..rect[2] {
                        edited[(z * w + x) as usize] = 250;
                    }
                }
                let after = whole(&edited);
                let (out, values) = drawn_around(w, h, &edited, 0.0, built, void, rect);
                let inside = |x: u32, z: u32| x >= out[0] && x < out[2] && z >= out[1] && z < out[3];
                for z in 0..h {
                    for x in 0..w {
                        let i = (z * w + x) as usize;
                        if inside(x, z) {
                            assert_eq!(values[((z - out[1]) * (out[2] - out[0]) + x - out[0]) as usize], after[i], "drawn again at ({x}, {z}) for {rect:?}, in space {space}");
                        } else {
                            assert_eq!(before[i], after[i], "({x}, {z}) is out of reach of {rect:?}, in space {space}");
                        }
                    }
                }
                heights = edited;
            }
        }
    }
}
