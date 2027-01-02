//! TA Reborn's own trees, bushes and rocks (original models and textures, `features/`, made by
//! `tools/features/build.py` and `textures.py`): the game draws them in place of TA's painted
//! feature sprites when the camera comes close (the game's `features.rs` picks a model for each
//! feature, fits it to the painting's size and takes its colours), crossfading from the sprite.
//!
//! Every model comes in three levels of detail, its leaves cards cut out of a texture array by
//! alpha (anti-aliased by the samples inside their outline, as the sprites are) and its bark and rock opaque. The
//! wind bends the trees as it sways the painted ones and their leaves flutter; they cast shadows
//! (the shadow map, leaves cut out), are mirrored in the water (reflection.rs), stand in the fog
//! of war, take the sky's and the ground's light, firelight, and darken at their foot. A burning
//! tree chars and glows.
//!
//! TA Reborn's own festive features (`tools/features/festive.py`: snowy and decorated firs,
//! cottages, lanterns...) are among the models, in colours of their own (`FoliageModel::own`):
//! their snow and the festive atlas never tinted, their lights glowing and twinkling, snow lying on
//! a snowy fir's needles where they turn up to the sky (`FoliageInstance::snow`).
//!
//! A city's buildings are drawn by the same passes, from files of their own and by a shader of their
//! own, on the maps that have them (see [`crate::city`]).

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::city::City;
use crate::compiling::Pipelines as _;
use crate::glb::Glb;
use crate::kept::{IN_SHADOW, IN_VIEW, IN_WATER, KeptFeatures, Seen};
use crate::occlusion::Footprint;
use crate::terrain::byte_mips;

/// The texture layers, in the order of the array (and of `tools/features/textures.py`); the
/// models' materials are named after them.
pub const LAYERS: [&str; 19] = ["broadleaf", "needles", "jungle", "tropical", "smallleaf", "twigs", "clump", "bark", "bark_smooth", "rock", "gasbag", "crystal", "tendril", "hull", "metal", "barrier", "trim", "snow", "festive"];
/// Layers before this one are cut out by their alpha (leaves, needles, twigs); the rest are
/// opaque (bark, rock).
pub const FIRST_OPAQUE: usize = 7;
/// Levels of detail per model (0 the finest).
pub const LODS: usize = 3;
/// How much brighter than its instance's colours the shader draws leaves and bark (foliage.wgsl's
/// `LEAF_LIGHT` and `BARK_LIGHT`): a model in its own colours is given them divided by these.
pub const LEAF_LIGHT: f32 = 0.95;
pub const BARK_LIGHT: f32 = 1.2;
const SIZE: u32 = 512;

fn pngs() -> [&'static [u8]; LAYERS.len()] {
    [
        include_bytes!("../features/broadleaf.png"),
        include_bytes!("../features/needles.png"),
        include_bytes!("../features/jungle.png"),
        include_bytes!("../features/tropical.png"),
        include_bytes!("../features/smallleaf.png"),
        include_bytes!("../features/twigs.png"),
        include_bytes!("../features/clump.png"),
        include_bytes!("../features/bark.png"),
        include_bytes!("../features/bark_smooth.png"),
        include_bytes!("../features/rock.png"),
        include_bytes!("../features/gasbag.png"),
        include_bytes!("../features/crystal.png"),
        include_bytes!("../features/tendril.png"),
        include_bytes!("../features/hull.png"),
        include_bytes!("../features/metal.png"),
        include_bytes!("../features/barrier.png"),
        include_bytes!("../features/trim.png"),
        include_bytes!("../features/snow.png"),
        include_bytes!("../features/festive.png"),
    ]
}

/// The picture of layer `i`.
fn layer_png(i: usize) -> Cow<'static, [u8]> {
    feature_file(&format!("{}.png", LAYERS[i]), pngs()[i])
}

fn glb() -> Cow<'static, [u8]> {
    feature_file("features.glb", include_bytes!("../features/features.glb"))
}

/// The file `name` of `features/`: the one built in, or (`TA_FEATURES=<folder>`, to try others
/// without a rebuild) that folder's, where it has one.
pub(crate) fn feature_file(name: &str, built_in: &'static [u8]) -> Cow<'static, [u8]> {
    let tried = std::env::var_os("TA_FEATURES").and_then(|dir| std::fs::read(std::path::Path::new(&dir).join(name)).ok());
    tried.map_or(Cow::Borrowed(built_in), Cow::Owned)
}

/// The materials a file's models are made of, in the order of their textures, and how many of them, the
/// first, are cut out by their alpha.
pub(crate) struct Materials {
    pub layers: &'static [&'static str],
    pub first_opaque: usize,
}

/// The trees', bushes' and rocks'.
pub(crate) const SCENERY: Materials = Materials { layers: &LAYERS, first_opaque: FIRST_OPAQUE };

/// The rock's layer: no colour, but its relief (see [`rock_mips`] and foliage.wgsl's `ROCK_SLOPE`).
const ROCK: usize = 9;
/// What the rock of a model in its own colours is (linear): a warm grey.
const ROCK_COLOUR: [f32; 3] = [0.208, 0.194, 0.175];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub(crate) struct Vertex {
    pub(crate) pos: [f32; 3],
    pub(crate) normal: [i8; 4],
    pub(crate) uv: [f32; 2],
    /// How open to the sky, how far the wind bends it, how much it flutters, a phase of its own.
    pub(crate) color: [u8; 4],
    pub(crate) layer: u32,
}

/// One tree, bush or rock to draw.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct FoliageInstance {
    /// Its foot on the ground (world units).
    pub pos: [f32; 3],
    /// Turned about the vertical (radians).
    pub yaw: f32,
    /// The model stretched across (x, z) and up (y).
    pub scale: [f32; 3],
    /// How much of it is drawn (0..1): the rest is left to the painted sprite it stands in for.
    pub fade: f32,
    /// The colour of its leaves (linear): that of their painting's lit side; a: how charred it is
    /// (0..1).
    pub leaf: [f32; 4],
    /// The colour of its bark or rock (linear): its painting's mean, shade and all; a: how much
    /// embers glow in it (a fire, 0..1).
    pub bark: [f32; 4],
    /// x: its height in the world (how far the wind bends its top); y: 1 when it lies on the
    /// ground following its slope (a Mars plant's tendrils); z, w: the slope of the ground a rock
    /// stands on (its rise for a unit east and south), which its foot follows, upright still.
    pub extra: [f32; 4],
    /// A crystal's light within (linear): what shines through it, and from an energy node's tips.
    /// (Its own colour is `leaf`'s, the rock under it `bark`'s.) a: 1 for rock as dark as painted
    /// (an energy node's mound, darker than the ground round it), not lifted towards the ground's
    /// light as other dark rock is (see the shader's `vs_main`).
    pub light: [f32; 4],
    /// How much snow lies on its leaves (0..1, a snowy fir's): where they turn up to the sky
    /// they are white with it, in clumps.
    pub snow: f32,
}

pub type FoliageModelId = u16;

/// A [`FoliageInstance`] as the graphics card has it (`Planted` in foliage.wgsl), but for how much
/// of it is drawn: that alone changes from frame to frame, and is told with each of its meshes
/// ([`Entry`]).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub(crate) struct Planted {
    pos: [f32; 3],
    yaw: f32,
    scale: [f32; 3],
    snow: f32,
    leaf: [f32; 4],
    bark: [f32; 4],
    extra: [f32; 4],
    light: [f32; 4],
}

impl From<&FoliageInstance> for Planted {
    fn from(i: &FoliageInstance) -> Planted {
        Planted { pos: i.pos, yaw: i.yaw, scale: i.scale, snow: i.snow, leaf: i.leaf, bark: i.bark, extra: i.extra, light: i.light }
    }
}

/// One mesh of a tree or rock in one pass.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
struct Entry {
    /// Its place among the kept ones, or ([`LOOSE`]) among the frame's own.
    slot: u32,
    fade: f32,
    /// Interval within its sample coverage, complementary to the other level's.
    lod_range: [f32; 2],
}

/// Marks a place among the frame's own (`LOOSE` in foliage.wgsl).
const LOOSE: u32 = 1 << 31;

fn detail_levels(detail: f32) -> [(u8, [f32; 2]); 2] {
    let level = detail.clamp(0.0, (LODS - 1) as f32);
    let fine = level.floor() as u8;
    let share = 1.0 - level.fract();
    [(fine, [0.0, share]), (fine + 1, [share, 1.0])]
}

#[derive(Clone, Copy)]
enum DetailPass { Scene, Reflection, Shadow, NearShadow }

impl DetailPass {
    fn detail(self, detail: f32, fade: f32, built: bool) -> (f32, f32) {
        let detail = detail.clamp(0.0, (LODS - 1) as f32);
        match self {
            Self::Scene => (detail, fade),
            // (A building's shadow is the one of what is seen: its coarsest walls stand before the
            // windows and doorways of the finest, which would all lie in their shade.)
            Self::Shadow | Self::NearShadow if built => (detail, fade),
            // Both near meshes reflect as the middle one; every shadow uses the same far
            // mesh. Merge their coverage before batching rather than drawing it twice.
            Self::Reflection => (detail.max(1.0), fade),
            Self::Shadow => ((LODS - 1) as f32, fade),
            Self::NearShadow => ((LODS - 1) as f32, fade * (2.0 - detail).clamp(0.0, 1.0)),
        }
    }
}

/// Models of one mesh in a pass: the model, its level, the first entry and how many.
type Batch = (FoliageModelId, u8, u32, u32);

/// Adds to `entries` the meshes that a pass draws of those `seen` its `way`, mesh by mesh (of
/// `models` models, buildings from the `built`th on), and to `batches` where each mesh's lie.
fn sort_by_mesh(seen: &[Seen], way: u8, pass: DetailPass, [built, models]: [usize; 2], entries: &mut Vec<Entry>, batches: &mut Vec<Batch>) {
    // Model and detail IDs form a small, dense key space. Count into those buckets
    // instead of sorting the entire forest again for each pass.
    let mut ends = vec![0u32; models * LODS];
    let mut order: Vec<(u32, Entry)> = Vec::with_capacity(seen.len());
    for s in seen.iter().filter(|s| s.ways & way != 0) {
        let (detail, fade) = pass.detail(s.detail, s.fade, s.model as usize >= built);
        if fade <= 0.0 {
            continue;
        }
        for (lod, lod_range) in detail_levels(detail) {
            if lod_range[1] > lod_range[0] {
                let mesh = s.model as usize * LODS + lod as usize;
                ends[mesh] += 1;
                order.push((mesh as u32, Entry { slot: s.slot, fade, lod_range }));
            }
        }
    }
    let mut end = entries.len() as u32;
    for (mesh, count) in ends.iter_mut().enumerate() {
        if *count > 0 {
            batches.push(((mesh / LODS) as FoliageModelId, (mesh % LODS) as u8, end, *count));
        }
        // (Each mesh's place for its next one, from its first on.)
        end += std::mem::replace(count, end);
    }
    entries.resize(end as usize, Entry::zeroed());
    for (mesh, entry) in order {
        let next = &mut ends[mesh as usize];
        entries[*next as usize] = entry;
        *next += 1;
    }
}

/// How a binding of [`Planted`]s is laid out.
const fn planted_layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

#[derive(Clone, Debug, Default)]
struct Lod {
    base_vertex: i32,
    opaque: Range<u32>,
    cutout: Range<u32>,
}

/// A model of the library, in its own units (y up, its foot at the origin).
#[derive(Clone, Debug)]
pub struct FoliageModel {
    pub name: String,
    pub height: f32,
    /// Across, as it covers the ground seen from above (leaves and all).
    pub width: f32,
    /// The crown's centre and radius (where a burning tree's fire is).
    pub crown: [f32; 4],
    /// A rock's, a vehicle's or a small building's: its outline on the ground, which darkens
    /// under it (`occlusion::rock_occluder`); none for the rest (trees and bushes).
    pub(crate) footprint: Option<Footprint>,
    /// A vehicle's length (along x, its front at +x) and breadth (along z); 0 for the rest.
    pub length: f32,
    pub breadth: f32,
    /// Some of its points (the middle level of detail's), to fit it to a painting's outline.
    pub points: Vec<Vec3>,
    /// TA Reborn's own feature models' colours (their extras' `own`): drawn as made, not stretched
    /// or tinted to a painting (theirs are drawn from them).
    pub own: Option<Own>,
    /// A building's (their extras' `built`; see [`crate::city`]).
    pub built: Option<Built>,
    lods: [Lod; LODS],
}

/// The colours a building is made in (linear): its stone, and what of it is painted (its plating, its
/// roofs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Built {
    pub stone: [f32; 3],
    pub paint: [f32; 3],
}

/// The colours of one of TA Reborn's own models, as it was made: its needles and bark their
/// textures' own (see `FoliageLibrary::own_colours`; its bark that of another layer, `bark`, a
/// boulder's rock), its ice `leaf` (linear) with `light` within it, and `snow` lying on its
/// needles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub leaf: Option<[f32; 3]>,
    pub bark: Option<usize>,
    pub light: [f32; 3],
    pub snow: f32,
}

impl FoliageModel {
    /// The opaque triangles of its level of detail `lod`: the first vertex they count from, and their indices.
    pub(crate) fn opaque(&self, lod: usize) -> (i32, Range<u32>) {
        (self.lods[lod].base_vertex, self.lods[lod].opaque.clone())
    }

    /// The cut-out triangles' indices of its level of detail `lod`.
    #[cfg(test)]
    pub(crate) fn cutout(&self, lod: usize) -> Range<u32> {
        self.lods[lod].cutout.clone()
    }

    /// How far above its foot TA's oblique view would draw its top (world units, at scale 1 across
    /// and `up` up): TA lifts a point by half its height, and shows ground nearer the viewer
    /// (south, +z) lower on the screen. The painting of a feature this stands in for is that
    /// tall above its anchor.
    pub fn ta_height(&self, across: f32, up: f32) -> f32 {
        self.points.iter().map(|p| p.y * up * 0.5 - p.z * across).fold(0.0, f32::max)
    }
}

pub struct FoliageLibrary {
    pub models: Vec<FoliageModel>,
    by_name: HashMap<String, FoliageModelId>,
    /// Each layer's mean colour (linear, its covered texels; the rock's, how light it is): the
    /// shader takes each texture to its instance's colours by these.
    pub layer_mean: [[f32; 3]; LAYERS.len()],
}

impl FoliageLibrary {
    pub fn id(&self, name: &str) -> Option<FoliageModelId> {
        self.by_name.get(name).copied()
    }

    pub fn get(&self, id: FoliageModelId) -> &FoliageModel {
        &self.models[id as usize]
    }

    /// How many of its models are scenery: a city's buildings, where a map has them, come after those.
    pub fn scenery(&self) -> usize {
        self.models.iter().position(|m| m.built.is_some()).unwrap_or(self.models.len())
    }

    /// Has the city's buildings after the scenery's models, or (none of them) no more.
    pub(crate) fn set_buildings(&mut self, buildings: Vec<FoliageModel>) {
        let scenery = self.scenery();
        for gone in self.models.drain(scenery..) {
            self.by_name.remove(&gone.name);
        }
        for model in buildings {
            self.by_name.insert(model.name.clone(), self.models.len() as FoliageModelId);
            self.models.push(model);
        }
    }

    /// The library shipped, without a GPU (the game picks and fits models with it; tests).
    pub fn load() -> Result<FoliageLibrary> {
        let (models, _, _) = parse(&glb(), &SCENERY).context("features.glb")?;
        let mut layer_mean = [[0.5f32; 3]; LAYERS.len()];
        for (layer, mean) in layer_mean.iter_mut().enumerate() {
            *mean = layer_colour(layer, &texels(&layer_png(layer)).with_context(|| LAYERS[layer])?);
        }
        Ok(FoliageLibrary::new(models, layer_mean))
    }

    /// The same with the city's buildings, as on a map that has them (tests).
    pub fn load_with_city() -> Result<FoliageLibrary> {
        let mut library = Self::load()?;
        library.set_buildings(crate::city::models()?.0);
        Ok(library)
    }

    fn new(models: Vec<FoliageModel>, layer_mean: [[f32; 3]; LAYERS.len()]) -> FoliageLibrary {
        let by_name = models.iter().enumerate().map(|(i, m)| (m.name.clone(), i as FoliageModelId)).collect();
        FoliageLibrary { models, by_name, layer_mean }
    }

    /// The colours to give an own model's instance (`leaf`, `bark`) so that the shader draws its
    /// needles and bark in their textures' own colours, or its crystal in its own (`Own::leaf`).
    pub fn own_colours(&self, own: &Own) -> ([f32; 3], [f32; 3]) {
        let mean = |name: &str| LAYERS.iter().position(|l| *l == name).map_or([0.5; 3], |i| self.layer_mean[i]);
        let leaf = own.leaf.unwrap_or_else(|| mean("needles").map(|c| c / LEAF_LIGHT));
        let bark = own.bark.map_or_else(|| mean("bark"), |i| if i == ROCK { ROCK_COLOUR } else { self.layer_mean[i] });
        (leaf, bark.map(|c| c / BARK_LIGHT))
    }

    /// The models whose names start with `prefix` (a kind's variants). Not TA Reborn's own
    /// festive ones, which only the winter maps ask for, by name: an ice world's chunks of ice
    /// (`ice_`) are no place for its ice star or its lanterns.
    pub fn variants(&self, prefix: &str) -> Vec<FoliageModelId> {
        let mut v: Vec<FoliageModelId> = self.models.iter().enumerate().filter(|(_, m)| m.own.is_none() && m.name.starts_with(prefix)).map(|(i, _)| i as FoliageModelId).collect();
        v.sort_by(|&a, &b| self.models[a as usize].name.cmp(&self.models[b as usize].name));
        v
    }
}

/// Reads a library's models from its GLB, made of these `materials`: their vertices and indices for the
/// GPU, and each level's ranges (opaque triangles first, then the cut-out ones).
pub(crate) fn parse(bytes: &[u8], materials_known: &Materials) -> Result<(Vec<FoliageModel>, Vec<Vertex>, Vec<u32>)> {
    let glb = Glb::parse(bytes)?;
    let materials: Vec<String> = glb.doc["materials"].as_array().map(|m| m.iter().map(|x| x["name"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut models: Vec<FoliageModel> = Vec::new();
    let mut index_of: HashMap<String, usize> = HashMap::new();
    // Those that meet the ground with more than a trunk (their extras' `contact`).
    let mut grounded = Vec::new();
    for (node, matrix) in glb.walk() {
        let n = glb.node(node);
        let Some((name, lod)) = n["name"].as_str().and_then(|s| s.rsplit_once(".lod")) else { continue };
        let lod: usize = lod.parse().context("level of detail")?;
        anyhow::ensure!(lod < LODS, "{name}: level {lod}");
        let Some(mesh) = n["mesh"].as_u64() else { continue };
        let k = *index_of.entry(name.to_string()).or_insert_with(|| {
            models.push(FoliageModel { name: name.to_string(), height: 1.0, width: 1.0, crown: [0.0, 0.5, 0.0, 0.5], footprint: None, length: 0.0, breadth: 0.0, points: Vec::new(), own: None, built: None, lods: Default::default() });
            models.len() - 1
        });
        let e = &n["extras"];
        let num = |v: &serde_json::Value| v.as_f64().map(|x| x as f32);
        let rgb = |v: &serde_json::Value| v.as_array().filter(|c| c.len() == 3).map(|c| [0, 1, 2].map(|i| num(&c[i]).unwrap_or(0.0)));
        // (Texture coordinates written as whole numbers: how much each is.)
        let uv_unit = num(&e["uv"]).unwrap_or(1.0);
        if lod == 0 {
            let m = &mut models[k];
            m.height = num(&e["height"]).ok_or_else(|| anyhow!("{name}: no height"))?;
            m.width = num(&e["width"]).ok_or_else(|| anyhow!("{name}: no width"))?;
            if let Some(c) = e["crown"].as_array().filter(|c| c.len() == 4) {
                m.crown = [0, 1, 2, 3].map(|i| num(&c[i]).unwrap_or(0.0));
            }
            if num(&e["contact"]).is_some_and(|c| c > 0.0) {
                grounded.push(k);
            }
            m.length = num(&e["length"]).unwrap_or(0.0);
            m.breadth = num(&e["breadth"]).unwrap_or(0.0);
            if let Some(built) = e["built"].as_object() {
                let of = |key: &str| built.get(key).and_then(rgb).ok_or_else(|| anyhow!("{name}: no colour of its {key}"));
                m.built = Some(Built { stone: of("stone")?, paint: of("paint")? });
            }
            if let Some(own) = e["own"].as_object() {
                let bark = own.get("bark").and_then(|b| b.as_str()).and_then(|b| LAYERS.iter().position(|l| *l == b));
                m.own = Some(Own { leaf: own.get("leaf").and_then(rgb), bark, light: own.get("light").and_then(rgb).unwrap_or([0.0; 3]), snow: own.get("snow").and_then(num).unwrap_or(0.0) });
            }
        }
        // The level's triangles: opaque layers first, then the cut-out ones.
        let base = vertices.len();
        let mut opaque = Vec::new();
        let mut cutout = Vec::new();
        let normal_matrix = matrix.inverse().transpose();
        for prim in glb.doc["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
            let a = &prim["attributes"];
            let material = prim["material"].as_u64().and_then(|m| materials.get(m as usize)).ok_or_else(|| anyhow!("{name}: a primitive without a material"))?;
            let layer = materials_known.layers.iter().position(|l| l == material).ok_or_else(|| anyhow!("{name}: unknown layer {material}"))?;
            let read = |key: &str, width: usize| -> Result<Vec<f32>> { glb.read_vec(a[key].as_u64().ok_or_else(|| anyhow!("{name}: no {key}"))? as usize, width) };
            let pos = read("POSITION", 3)?;
            let nrm = read("NORMAL", 3)?;
            let uv = read("TEXCOORD_0", 2)?;
            let col = read("COLOR_0", 4)?;
            let count = pos.len() / 3;
            anyhow::ensure!(nrm.len() == count * 3 && uv.len() == count * 2 && col.len() == count * 4, "{name}: attribute counts differ");
            let first = (vertices.len() - base) as u32;
            for i in 0..count {
                let p = matrix.transform_point3(Vec3::new(pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]));
                let q = normal_matrix.transform_vector3(Vec3::new(nrm[i * 3], nrm[i * 3 + 1], nrm[i * 3 + 2])).normalize_or(Vec3::Y);
                let snorm = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
                let unorm = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                vertices.push(Vertex {
                    pos: p.to_array(),
                    normal: [snorm(q.x), snorm(q.y), snorm(q.z), 0],
                    uv: [uv[i * 2] * uv_unit, uv[i * 2 + 1] * uv_unit],
                    color: [unorm(col[i * 4]), unorm(col[i * 4 + 1]), unorm(col[i * 4 + 2]), unorm(col[i * 4 + 3])],
                    layer: layer as u32,
                });
                if lod == 1 && i % 3 == 0 {
                    models[k].points.push(p);
                }
            }
            let tris = glb.read_indices(prim["indices"].as_u64().ok_or_else(|| anyhow!("{name}: no indices"))? as usize)?;
            let into = if layer < materials_known.first_opaque { &mut cutout } else { &mut opaque };
            into.extend(tris.into_iter().map(|t| t + first));
        }
        let start = indices.len() as u32;
        indices.extend_from_slice(&opaque);
        let mid = indices.len() as u32;
        indices.extend_from_slice(&cutout);
        models[k].lods[lod] = Lod { base_vertex: base as i32, opaque: start..mid, cutout: mid..indices.len() as u32 };
    }
    for m in &mut models {
        anyhow::ensure!(m.lods.iter().all(|l| !l.opaque.is_empty() || !l.cutout.is_empty()), "{}: a level of detail is missing", m.name);
        // Its width as it covers the ground seen from above (leaf sprays reach past the crown's
        // shape): the distance from its axis that all but the farthest twentieth of its points
        // keep within, twice.
        let mut r: Vec<f32> = m.points.iter().map(|p| (p.x * p.x + p.z * p.z).sqrt()).collect();
        if r.len() >= 20 && m.built.is_none() {
            r.sort_by(f32::total_cmp);
            m.width = 2.0 * r[r.len() * 95 / 100];
        }
    }
    // (The middle level of detail's outline: near enough the finest's, of a third the faces.)
    for k in grounded {
        let lod = &models[k].lods[1];
        let corner = |i: u32| Vec3::from_array(vertices[(lod.base_vertex + i as i32) as usize].pos);
        let faces: Vec<Vec<Vec3>> = [lod.opaque.clone(), lod.cutout.clone()].into_iter().flat_map(|r| indices[r.start as usize..r.end as usize].as_chunks::<3>().0).map(|t| t.map(corner).to_vec()).collect();
        models[k].footprint = Some(Footprint::of_rock(&faces));
    }
    Ok((models, vertices, indices))
}

/// A model's finest level as a mesh of its own (in the model's units, y up, its foot at the
/// origin): its corners welded where they meet, and its triangles. Space's asteroids are the
/// rocks scaled up (see [`crate::space`]).
pub(crate) fn model_mesh(name: &str) -> Result<(Vec<Vec3>, Vec<[u32; 3]>)> {
    let (models, vertices, indices) = parse(&glb(), &SCENERY).context("features.glb")?;
    let model = models.iter().find(|m| m.name == name).ok_or_else(|| anyhow!("features.glb has no {name}"))?;
    let lod = &model.lods[0];
    let mut points: Vec<Vec3> = Vec::new();
    let mut welded: HashMap<[i32; 3], u32> = HashMap::new();
    let mut corner = |i: u32| {
        let v = &vertices[(lod.base_vertex + i as i32) as usize];
        let p = Vec3::from_array(v.pos);
        let key = [(p.x * 1e3).round() as i32, (p.y * 1e3).round() as i32, (p.z * 1e3).round() as i32];
        *welded.entry(key).or_insert_with(|| {
            points.push(p);
            points.len() as u32 - 1
        })
    };
    let mut triangles = Vec::new();
    for range in [lod.opaque.clone(), lod.cutout.clone()] {
        for t in indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
            let tri = [corner(t[0]), corner(t[1]), corner(t[2])];
            if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                triangles.push(tri);
            }
        }
    }
    Ok((points, triangles))
}

/// The texture of space's asteroids (RGBA, sRGB, [`SIZE`] square) and its mean colour (linear).
pub(crate) fn asteroid_texture() -> Result<(Vec<u8>, [f32; 3])> {
    let level0 = texels(&feature_file("asteroid.png", include_bytes!("../features/asteroid.png"))).context("asteroid")?;
    let mean = mean_colour(&level0);
    Ok((level0, mean))
}

/// The layers' textures' size (texels square).
pub(crate) const TEXTURE_SIZE: u32 = SIZE;

/// A layer's texels (RGBA, sRGB) from its PNG.
pub(crate) fn texels(png: &[u8]) -> Result<Vec<u8>> {
    let img = image::load_from_memory(png)?.to_rgba8();
    anyhow::ensure!(img.width() == SIZE && img.height() == SIZE, "{}x{}, not {SIZE}x{SIZE}", img.width(), img.height());
    Ok(img.into_raw())
}

/// A cut-out layer's mips with as much of each covered (alpha at least half) as of the full
/// texture: averaged alpha would thin the foliage out as it recedes, so each level's alpha is
/// scaled until its coverage matches.
fn cutout_mips(level0: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let covered = |data: &[u8], scale: f32| data.as_chunks::<4>().0.iter().filter(|p| p[3] as f32 * scale >= 127.5).count() as f32 / (data.len() / 4) as f32;
    let target = covered(level0, 1.0);
    let mut levels = byte_mips(SIZE, SIZE, 4, level0);
    for (_, _, data) in levels.iter_mut().skip(1) {
        let (mut lo, mut hi) = (0.25f32, 16.0f32);
        for _ in 0..16 {
            let mid = (lo * hi).sqrt();
            if covered(data, mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let scale = (lo * hi).sqrt();
        for p in data.as_chunks_mut::<4>().0 {
            p[3] = (p[3] as f32 * scale).round().min(255.0) as u8;
        }
    }
    levels
}

/// The mean linear colour of a layer's covered texels.
fn mean_colour(texels: &[u8]) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    let mut weight = 0.0f64;
    for p in texels.as_chunks::<4>().0 {
        let a = p[3] as f64 / 255.0;
        for c in 0..3 {
            sum[c] += crate::util::srgb_to_linear(p[c] as f32 / 255.0) as f64 * a;
        }
        weight += a;
    }
    sum.map(|s| (s / weight.max(1e-9)) as f32)
}

/// What the shader divides layer `i`'s texels by, to take them to an instance's colour: its mean
/// colour, or the rock's mean light (its red: the rest is its slope).
fn layer_colour(i: usize, texels: &[u8]) -> [f32; 3] {
    let mean = mean_colour(texels);
    if i == ROCK { [light_of(texels); 3] } else { mean }
}

/// How light the rock's texels are on average (their red, linear).
fn light_of(texels: &[u8]) -> f32 {
    let sum: f64 = texels.as_chunks::<4>().0.iter().map(|p| crate::util::srgb_to_linear(p[0] as f32 / 255.0) as f64).sum();
    (sum / (texels.len() / 4).max(1) as f64) as f32
}

/// The mips of the rock's relief: averaged as what the shader reads (its slopes are held about
/// the middle of a texture that is decoded from sRGB: averaged as they are written, the rock far
/// off would lean).
pub(crate) fn rock_mips(level0: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let read: Vec<f32> = (0..=255).map(|v| crate::util::srgb_to_linear(v as f32 / 255.0)).collect();
    let mut levels = vec![(SIZE, SIZE, level0.to_vec())];
    let mut last: Vec<[f32; 4]> = level0.as_chunks::<4>().0.iter().map(|p| [read[p[0] as usize], read[p[1] as usize], read[p[2] as usize], p[3] as f32 / 255.0]).collect();
    let mut size = SIZE as usize;
    while size > 1 {
        let half = size / 2;
        last = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let four = [last[y * size + x], last[y * size + x + 1], last[(y + 1) * size + x], last[(y + 1) * size + x + 1]];
                std::array::from_fn(|c| four.iter().map(|t| t[c]).sum::<f32>() * 0.25)
            })
            .collect();
        size = half;
        let written = crate::util::linear_to_srgb;
        levels.push((size as u32, size as u32, last.iter().flat_map(|t| [written(t[0]), written(t[1]), written(t[2]), (t[3] * 255.0).round() as u8]).collect()));
    }
    levels
}

pub struct FoliageRenderer {
    pub library: FoliageLibrary,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    /// What its bind group is made of again for another map's ground (`set_ground`): its layout,
    /// the texture layers, their sampler and mean colours.
    layout: wgpu::BindGroupLayout,
    layers: wgpu::TextureView,
    sampler: wgpu::Sampler,
    means: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    opaque: wgpu::RenderPipeline,
    cutout: wgpu::RenderPipeline,
    shadow_opaque: wgpu::RenderPipeline,
    shadow_cutout: wgpu::RenderPipeline,
    /// Mirrored in the water (reflection.rs): one sample a pixel, triangles turned over.
    opaque_reflection: wgpu::RenderPipeline,
    cutout_reflection: wgpu::RenderPipeline,
    /// This frame's meshes, pass by pass (see `prepare`).
    entries: Vec<Entry>,
    instance_buffer: wgpu::Buffer,
    /// The trees and rocks they are of: those kept from frame to frame (by whose serial,
    /// `KeptFeatures::serial`; 0 and one that is never drawn while there are none), and the
    /// frame's own.
    kept: (u64, wgpu::Buffer),
    loose: wgpu::Buffer,
    /// The painted ground's colours, as bound.
    ground: wgpu::TextureView,
    /// (model, level, first instance, count), this frame.
    batches: Vec<Batch>,
    reflection_batches: Vec<Batch>,
    shadow_batches: Vec<Batch>,
    /// The point the leaves give way to (xyz) and how far round the line to it (w; 0 none).
    sight: wgpu::Buffer,
    /// The city's buildings, where the map has them.
    city: Option<City>,
    /// What a city's pipelines are made for, when one is first raised.
    made_for: MadeFor,
}

/// How the pipelines of what stands on the ground are laid out, and what they draw into.
pub(crate) struct MadeFor {
    pub layout: wgpu::PipelineLayout,
    pub hdr: wgpu::TextureFormat,
    pub samples: u32,
}

/// What a vertex and a mesh of an instance have for the shaders.
pub(crate) const VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint32],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Entry>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![5 => Uint32, 6 => Float32, 7 => Float32x2],
    }),
];

/// The textures of `layers` layers ([`SIZE`] square) on the card, each with the mips given of it.
pub(crate) fn layer_textures(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: Vec<Vec<(u32, u32, Vec<u8>)>>) -> wgpu::TextureView {
    let levels = SIZE.ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: layers.len() as u32 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, mips) in layers.into_iter().enumerate() {
        for (level, (w, h, data)) in mips.into_iter().enumerate().take(levels as usize) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
                &data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}

impl FoliageRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_layout: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> Result<FoliageRenderer> {
        let (models, vertices, indices) = parse(&glb(), &SCENERY).context("features.glb")?;
        use crate::gpu::CheckedBufferInit;
        let vertex_buffer = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("foliage vertices"), contents: bytemuck::cast_slice(&vertices), usage: wgpu::BufferUsages::VERTEX });
        let index_buffer = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("foliage indices"), contents: bytemuck::cast_slice(&indices), usage: wgpu::BufferUsages::INDEX });
        // The texture layers, with their mips (the cut-out ones keeping their coverage).
        let mut layer_mean = [[0.5f32; 3]; LAYERS.len()];
        // (Each layer decoded, its colour measured and its mips made on every core, then uploaded
        // in order.)
        let layers: Vec<Result<([f32; 3], Vec<(u32, u32, Vec<u8>)>)>> = {
            use rayon::prelude::*;
            (0..LAYERS.len())
                .into_par_iter()
                .map(|layer| {
                    let level0 = texels(&layer_png(layer)).with_context(|| LAYERS[layer])?;
                    let mips = match layer {
                        ROCK => rock_mips(&level0),
                        l if l < FIRST_OPAQUE => cutout_mips(&level0),
                        _ => byte_mips(SIZE, SIZE, 4, &level0),
                    };
                    Ok((layer_colour(layer, &level0), mips))
                })
                .collect()
        };
        let mut pictures = Vec::with_capacity(LAYERS.len());
        for (layer, made) in layers.into_iter().enumerate() {
            let (mean, mips) = made?;
            layer_mean[layer] = mean;
            pictures.push(mips);
        }
        let view = layer_textures(device, queue, "foliage layers", pictures);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("foliage"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("foliage"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                // The painted ground's colours, for the dust on the rocks.
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                // The trees and rocks: those kept on the card, and the frame's own.
                planted_layout(5),
                planted_layout(6),
            ],
        });
        let sight = device.create_buffer(&wgpu::BufferDescriptor { label: Some("foliage sight"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let means: Vec<[f32; 4]> = layer_mean.iter().map(|m| [m[0], m[1], m[2], 1.0]).collect();
        let means = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("foliage layer means"), contents: bytemuck::cast_slice(&means), usage: wgpu::BufferUsages::UNIFORM });
        // (Before a map: sandy ground, as the particles' stand-in.)
        let stand_in = crate::util::Target::new(device, "foliage ground stand-in", 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        crate::util::write_texture_level(queue, &stand_in.texture, 0, 1, 1, &[196, 178, 146, 255], 4);
        let (none, loose) = (Self::make_planted(device, 1), Self::make_planted(device, 256));
        let bind_group = Self::group(device, &layout, [&view, &stand_in.view], &sampler, [&means, &sight, &none, &loose]);
        let shader = crate::util::shader(device, "foliage", crate::wgsl!("foliage.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("foliage"), bind_group_layouts: &[Some(frame_layout), Some(&layout)], immediate_size: 0 });
        let buffers = VERTEX_BUFFERS;
        // Both scene pipelines' fragments pick their samples: the leaves' edges (`outline_mask`), and
        // in the crossfade with the sprite (`fade`), which shares each pixel's out (`handover_mask`).
        let scene = |label: &str, fs: &str, cull: Option<wgpu::Face>| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(crate::util::depth_state(true)),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    // (How many samples a model taking over from its painting shares them out of.)
                    targets: &[Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &[("SCENE_SAMPLES", samples as f64)], ..Default::default() },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque = scene("foliage opaque", "fs_opaque", Some(wgpu::Face::Back));
        let cutout = scene("foliage cutout", "fs_cutout", None);
        // The reflection pass's: clockwise triangles face the camera after the mirror.
        let mirrored = |label: &str, fs: &str, cull: Option<wgpu::Face>| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..crate::reflection::primitive() },
                depth_stencil: Some(crate::util::depth_state(true)),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque_reflection = mirrored("foliage opaque reflection", "fs_opaque_reflection", Some(wgpu::Face::Back));
        let cutout_reflection = mirrored("foliage cutout reflection", "fs_cutout_reflection", None);
        let shadow = |label: &str, fs: &str| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_shadow"), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }, ..crate::util::depth_state(true) }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(fs), targets: &[], compilation_options: Default::default() }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadow_opaque = shadow("foliage shadow", "fs_shadow_opaque");
        let shadow_cutout = shadow("foliage shadow cutout", "fs_shadow_cutout");
        let instance_buffer = Self::make_instances(device, 1024);
        log::info!("foliage: {} models, {} vertices, {} triangles", models.len(), vertices.len(), indices.len() / 3);
        Ok(FoliageRenderer {
            library: FoliageLibrary::new(models, layer_mean),
            vertex_buffer,
            index_buffer,
            layout,
            layers: view,
            sampler,
            means,
            bind_group,
            opaque,
            cutout,
            shadow_opaque,
            shadow_cutout,
            opaque_reflection,
            cutout_reflection,
            entries: Vec::new(),
            instance_buffer,
            kept: (0, none),
            loose,
            ground: stand_in.view,
            batches: Vec::new(),
            reflection_batches: Vec::new(),
            shadow_batches: Vec::new(),
            sight,
            city: None,
            made_for: MadeFor { layout: pl, hdr, samples },
        })
    }

    /// Whether the city's buildings are there.
    pub(crate) fn has_city(&self) -> bool {
        self.city.is_some()
    }

    /// Has the city's buildings in its library and on the card (`wanted`: the map has them), or takes
    /// them off it. What is kept of another map's features is forgotten before (their models go by
    /// their places in the library).
    pub(crate) fn raise_city(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, wanted: bool) {
        if wanted == self.city.is_some() {
            return;
        }
        self.show_none();
        self.city = None;
        self.library.set_buildings(Vec::new());
        if !wanted {
            return;
        }
        match City::raise(device, queue, &self.made_for) {
            Ok((mut city, models)) => {
                city.bind_group = Some(Self::group(device, &self.layout, [&city.layers, &self.ground], &self.sampler, [&self.means, &self.sight, &self.kept.1, &self.loose]));
                self.city = Some(city);
                self.library.set_buildings(models);
            }
            Err(e) => log::error!("the city's buildings: {e:#}"),
        }
    }

    /// Its bind group: the texture `layers` and the ground's colours, the layers' sampler, their
    /// mean colours, where the leaves give way, and the trees and rocks, kept ones and loose.
    fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, [layers, ground]: [&wgpu::TextureView; 2], sampler: &wgpu::Sampler, [means, sight, kept, loose]: [&wgpu::Buffer; 4]) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("foliage"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(layers) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: means.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: sight.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(ground) },
                wgpu::BindGroupEntry { binding: 5, resource: kept.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: loose.as_entire_binding() },
            ],
        })
    }

    /// Its bind group anew, one of what it holds having been made anew.
    fn rebind(&mut self, device: &wgpu::Device) {
        self.bind_group = Self::group(device, &self.layout, [&self.layers, &self.ground], &self.sampler, [&self.means, &self.sight, &self.kept.1, &self.loose]);
        if let Some(city) = &mut self.city {
            city.bind_group = Some(Self::group(device, &self.layout, [&city.layers, &self.ground], &self.sampler, [&self.means, &self.sight, &self.kept.1, &self.loose]));
        }
    }

    /// A new map's painted ground: its tiles' colours (see `TerrainGpu::tile_colors`), which its
    /// rocks take a little of.
    pub(crate) fn set_ground(&mut self, device: &wgpu::Device, colors: &wgpu::TextureView) {
        self.ground = colors.clone();
        self.rebind(device);
    }

    /// The features kept on the card are none any more: nothing of theirs is drawn or held on to.
    pub(crate) fn forget_kept(&mut self, device: &wgpu::Device) {
        self.show_none();
        if self.kept.0 != 0 {
            self.kept = (0, Self::make_planted(device, 1));
            self.rebind(device);
        }
    }

    /// None of them is drawn until they are prepared again.
    pub(crate) fn show_none(&mut self) {
        for batches in [&mut self.batches, &mut self.reflection_batches, &mut self.shadow_batches] {
            batches.clear();
        }
    }

    /// Room for `count` trees and rocks (never drawn before they are written).
    fn make_planted(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("foliage"),
            size: (count * std::mem::size_of::<Planted>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn make_instances(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("foliage instances"),
            size: (count * std::mem::size_of::<Entry>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// This frame's trees and rocks: its own, each with its model and continuous level of detail
    /// (`list`), and of those kept on the card (`kept`) the ones seen; and the point they give way
    /// to (see `Renderer::prepare_features`). `far_shadows` includes distant trees in the shadow
    /// pass (soft shadows, High and Ultra).
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &[(FoliageModelId, f32, FoliageInstance)],
        kept: Option<(&KeptFeatures, Vec<Seen>)>,
        sight: Option<(Vec3, f32)>,
        far_shadows: bool,
    ) {
        let s = sight.map_or([0.0; 4], |(p, r)| [p.x, p.y, p.z, r]);
        queue.write_buffer(&self.sight, 0, bytemuck::cast_slice(&s));
        self.show_none();
        self.entries.clear();
        let mut rebind = false;
        let mut seen = Vec::new();
        if let Some((kept, of_kept)) = kept {
            seen = of_kept;
            if self.kept.0 != kept.serial {
                self.kept = (kept.serial, kept.models.clone());
                rebind = true;
            }
        }
        if !list.is_empty() {
            if self.loose.size() < std::mem::size_of_val(list) as u64 {
                self.loose = Self::make_planted(device, list.len().next_power_of_two());
                rebind = true;
            }
            let planted: Vec<Planted> = list.iter().map(|(_, _, instance)| Planted::from(instance)).collect();
            queue.write_buffer(&self.loose, 0, bytemuck::cast_slice(&planted));
            seen.extend(list.iter().enumerate().map(|(i, (model, detail, instance))| Seen { slot: LOOSE | i as u32, model: *model, ways: IN_VIEW | IN_WATER | IN_SHADOW, detail: *detail, fade: instance.fade }));
        }
        if rebind {
            self.rebind(device);
        }
        let models = [self.library.scenery(), self.library.models.len()];
        seen.retain(|s| (s.model as usize) < models[1] && s.detail.is_finite() && s.fade > 0.0);
        let shadows = if far_shadows { DetailPass::Shadow } else { DetailPass::NearShadow };
        for (way, pass, batches) in [(IN_VIEW, DetailPass::Scene, &mut self.batches), (IN_WATER, DetailPass::Reflection, &mut self.reflection_batches), (IN_SHADOW, shadows, &mut self.shadow_batches)] {
            sort_by_mesh(&seen, way, pass, models, &mut self.entries, batches);
        }
        if self.entries.is_empty() {
            return;
        }
        if self.instance_buffer.size() < std::mem::size_of_val(self.entries.as_slice()) as u64 {
            self.instance_buffer = Self::make_instances(device, self.entries.len().next_power_of_two());
        }
        queue.write_buffer(&self.instance_buffer, 0, bytemuck::cast_slice(&self.entries));
    }

    /// Draws a pass's batches, already merged where adjacent levels use the same mesh: the scenery's with
    /// these pipelines, and after them the city's with its `built` one.
    fn draw_with<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, opaque: &'a wgpu::RenderPipeline, cutout: &'a wgpu::RenderPipeline, built: Option<&'a wgpu::RenderPipeline>, batches: &[Batch]) {
        // (The batches lie in the order of the models, the city's buildings last.)
        let (batches, buildings) = batches.split_at(batches.partition_point(|b| self.library.get(b.0).built.is_none()));
        self.draw_scenery(pass, opaque, cutout, batches);
        let (Some(city), Some(pipeline), false) = (&self.city, built, buildings.is_empty()) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &city.bind_group, &[]);
        pass.set_vertex_buffer(0, city.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(city.indices.slice(..), wgpu::IndexFormat::Uint32);
        for &(model, lod, first, count) in buildings {
            let (base, range) = self.library.get(model).opaque(lod as usize);
            pass.draw_indexed(range, base, first..first + count);
        }
    }

    fn draw_scenery<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, opaque: &'a wgpu::RenderPipeline, cutout: &'a wgpu::RenderPipeline, batches: &[Batch]) {
        if batches.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for (pipeline, cut) in [(opaque, false), (cutout, true)] {
            pass.set_pipeline(pipeline);
            for &(model, lod, first, count) in batches {
                let l = &self.library.models[model as usize].lods[lod as usize];
                let range = if cut { l.cutout.clone() } else { l.opaque.clone() };
                if !range.is_empty() {
                    pass.draw_indexed(range, l.base_vertex, first..first + count);
                }
            }
        }
    }

    /// Draws them into the scene (after the models, which are in the depth buffer so that hidden
    /// leaves are skipped, and before the ground, which the leaves then hide from its shading).
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_with(pass, &self.opaque, &self.cutout, self.city.as_ref().map(|c| &c.scene), &self.batches);
    }

    /// Draws them mirrored in the water (inside the reflection pass): each no finer than the
    /// middle level (the reflection is drawn at half resolution or so, and rippled).
    pub(crate) fn draw_reflection<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_with(pass, &self.opaque_reflection, &self.cutout_reflection, self.city.as_ref().map(|c| &c.reflection), &self.reflection_batches);
    }

    /// Draws their prepared shadows into the shadow map, each cast by its coarsest level (seen
    /// from the sun nothing hides the leaves, so every card of every tree is drawn: its few big
    /// cards cast much the same shadow). Soft shadows include distant trees too: their paintings'
    /// shadows are gone once they have taken over.
    pub fn draw_shadow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_with(pass, &self.shadow_opaque, &self.shadow_cutout, Some(&self.shadow_opaque), &self.shadow_batches);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foliage_detail_levels_partition_coverage_and_keep_adjacent_meshes() {
        for step in 0..=200 {
            let detail = step as f32 * 0.01;
            let levels = detail_levels(detail);
            let active: Vec<_> = levels.iter().filter(|(_, r)| r[1] > r[0]).collect();
            assert!(!active.is_empty() && active.len() <= 2);
            assert_eq!(active.first().unwrap().1[0], 0.0);
            assert_eq!(active.last().unwrap().1[1], 1.0);
            assert!(active.iter().all(|(lod, _)| (*lod as usize) < LODS));
            if active.len() == 2 {
                assert_eq!(active[0].0 + 1, active[1].0);
                assert_eq!(active[0].1[1], active[1].1[0]);
            }
            if detail.fract() == 0.0 { assert_eq!(active.len(), 1); }
        }
    }

    #[test]
    fn foliage_passes_do_not_draw_identical_meshes_twice() {
        let active = |detail| detail_levels(detail).into_iter().filter(|(_, r)| r[1] > r[0]).count();
        for step in 0..=200 {
            let detail = step as f32 * 0.01;
            let (shadow, fade) = DetailPass::Shadow.detail(detail, 0.75, false);
            assert_eq!(active(shadow), 1);
            assert_eq!(shadow, 2.0);
            assert_eq!(fade, 0.75);
            let (reflection, fade) = DetailPass::Reflection.detail(detail, 0.75, false);
            assert_eq!(fade, 0.75);
            if detail <= 1.0 { assert_eq!(reflection, 1.0); assert_eq!(active(reflection), 1); }
            let (near_shadow, fade) = DetailPass::NearShadow.detail(detail, 0.75, false);
            assert_eq!(active(near_shadow), 1);
            assert!((fade - 0.75 * (2.0 - detail).clamp(0.0, 1.0)).abs() < 1e-6);
        }
    }

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn gpu_foliage_fades_and_detail_levels_keep_exact_coverage() {
        let source = include_str!("shaders/foliage.wgsl");
        let common = include_str!("shaders/common.wgsl");
        let section = |text: &str, start: &str, end: &str| {
            let at = text.find(start).expect(start);
            text[at..at + text[at..].find(end).expect(end)].to_owned()
        };
        // Render the production fragment shader. Additive grey exposes both gaps and double
        // coverage when adjacent meshes divide a feature's samples, with and without MSAA.
        let shader = format!(r#"
{}
{}
{}
{}
{}
struct Frame {{ camera_pos: vec4<f32> }};
var<private> frame: Frame = Frame(vec4<f32>(0.0, 0.0, 0.0, 1.0));
var<private> sight: vec4<f32>;
override TEST_DISTANCE: f32 = 18.0;
override TEST_COARSE_DISTANCE: f32 = 18.0;
override TEST_FADE: f32 = 1.0;
override TEST_SPLIT: f32 = -1.0;
fn saturate(x: f32) -> f32 {{ return clamp(x, 0.0, 1.0); }}
fn opaque_colour(in: VOut) -> vec3<f32> {{ return vec3<f32>(0.25); }}
@vertex
fn test_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) level: u32) -> VOut {{
    let points = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var out: VOut;
    out.clip = vec4<f32>(points[i], 0.5, 1.0);
    out.world = vec3<f32>(select(TEST_DISTANCE, TEST_COARSE_DISTANCE, level == 1u), 0.0, 0.0);
    out.fade = TEST_FADE;
    out.lod_range = vec2<f32>(0.0, 1.0);
    if (TEST_SPLIT >= 0.0) {{
        out.lod_range = select(vec2<f32>(0.0, TEST_SPLIT), vec2<f32>(TEST_SPLIT, 1.0), level == 1u);
    }}
    return out;
}}
"#,
            section(common, "fn handover_dither", "// Points of a disc"),
            section(source, "struct VOut", "struct Placed"),
            section(source, "fn near_fade", "// The lit colour"),
            section(source, "fn detail_mask", "@fragment"),
            section(source, "@fragment\nfn fs_opaque(in", "// Bark and rock lit"),
        );
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let module = crate::util::shader_standalone(&device, "foliage coverage regression", &shader);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None, size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
        });
        for samples in [1, 4] {
            let multisampled = (samples > 1).then(|| device.create_texture(&wgpu::TextureDescriptor {
                label: None, size: target.size(), mip_level_count: 1, sample_count: samples,
                dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
            }));
            for (distance, coarse_distance, fade, expected) in [(10.0, 10.0, 1.0, 0), (18.0, 18.0, 1.0, 8), (30.0, 30.0, 1.0, 16), (18.0, 18.0, 0.5, 4), (30.0, 30.0, 0.5, 8), (30.0, 18.0, 1.0, 16), (18.0, 30.0, 0.5, 4)] {
                let mut baseline = Vec::new();
                for split in [-1.0, 0.0, 0.125, 0.5, 0.875, 1.0] {
                    let constants = [("TEST_DISTANCE", distance), ("TEST_COARSE_DISTANCE", coarse_distance), ("TEST_FADE", fade), ("TEST_SPLIT", split), ("SCENE_SAMPLES", samples as f64)];
                    let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: None, layout: None,
                        vertex: wgpu::VertexState { module: &module, entry_point: Some("test_vertex"), buffers: &[], compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() } },
                        primitive: Default::default(), depth_stencil: None, multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                        fragment: Some(wgpu::FragmentState {
                            module: &module, entry_point: Some("fs_opaque"),
                            targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                                alpha: wgpu::BlendComponent::REPLACE,
                            }), write_mask: wgpu::ColorWrites::ALL })],
                            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                        }),
                        multiview_mask: None, cache: None,
                    });
                    let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 1024, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                    let mut encoder = device.create_command_encoder(&Default::default());
                    let view = target.create_view(&Default::default());
                    let msaa_view = multisampled.as_ref().map(|t| t.create_view(&Default::default()));
                    {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: msaa_view.as_ref().unwrap_or(&view), depth_slice: None, resolve_target: msaa_view.as_ref().map(|_| &view), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                            ..Default::default()
                        });
                        pass.set_pipeline(&pipeline);
                        pass.draw(0..3, 0..if split < 0.0 { 1 } else { 2 });
                    }
                    encoder.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(4) } }, target.size());
                    queue.submit([encoder.finish()]);
                    read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
                    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                    let bytes = read.get_mapped_range(..).unwrap();
                    let pixels: Vec<u8> = (0..4).flat_map(|y| (0..4).map(move |x| y * 256 + x * 4)).map(|i| bytes[i]).collect();
                    if split < 0.0 {
                        // (That share of the pixels, or of all their samples.)
                        if samples == 1 { assert_eq!(pixels.iter().filter(|&&p| p == 64).count(), expected, "distance {distance}, handover {fade}: single-sample covered pixels"); }
                        assert_eq!(pixels.iter().map(|&p| p as usize).sum::<usize>(), expected * 64, "distance {distance}, handover {fade}, samples {samples}: covered");
                        baseline = pixels;
                    } else if distance == 30.0 && coarse_distance == 30.0 {
                        assert_eq!(pixels, baseline, "handover {fade}, LOD split {split}, samples {samples}: opaque adjacent meshes must cover exactly what one mesh covered");
                    } else {
                        assert!(pixels.iter().all(|&p| p <= 64), "LOD intervals must never overlap, even with different coverage");
                        if samples == 1 {
                            let coverage = |d| if d <= 10.0 { 0.0 } else if d == 18.0 { 0.5 } else { 1.0 };
                            let want = (16.0 * fade * (split * coverage(distance) + (1.0 - split) * coverage(coarse_distance))).round() as i32;
                            let drawn = pixels.iter().filter(|&&p| p == 64).count() as i32;
                            assert!((drawn - want).abs() <= 1, "distance {distance}/{coarse_distance}, handover {fade}, split {split}: coverage {drawn}, expected {want}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_models_shipped_load() {
        let (models, vertices, indices) = parse(&glb(), &SCENERY).unwrap();
        assert!(!models.is_empty());
        for m in &models {
            // (Props fitted to their paintings, a ruin's blocks and stumps, are modelled at about a
            // unit and scaled where they stand.)
            assert!(m.height > 0.5 && m.width > 0.5, "{}: {} x {}", m.name, m.height, m.width);
            assert!(!m.points.is_empty(), "{}: no points", m.name);
            for (k, l) in m.lods.iter().enumerate() {
                let n = (l.opaque.len() + l.cutout.len()) / 3;
                assert!(n > 0, "{} lod {k}: no triangles", m.name);
                for r in [&l.opaque, &l.cutout] {
                    for &i in &indices[r.start as usize..r.end as usize] {
                        assert!(((l.base_vertex as u32) + i) < vertices.len() as u32, "{} lod {k}: index out of range", m.name);
                    }
                }
            }
            // Coarser levels have fewer triangles.
            let tris = |k: usize| m.lods[k].opaque.len() + m.lods[k].cutout.len();
            assert!(tris(0) >= tris(1) && tris(1) >= tris(2), "{}: levels of detail grow", m.name);
        }
        // Every vertex names a layer there is.
        assert!(vertices.iter().all(|v| (v.layer as usize) < LAYERS.len()));
    }

    /// What stands in for a kind of TA's features is never one of the festive models: on an ice
    /// world three chunks of ice in five were ice stars, ice firs and piles of lanterns.
    #[test]
    fn a_kinds_variants_leave_the_festive_models_out() {
        let library = FoliageLibrary::load().unwrap();
        let names = |prefix: &str| library.variants(prefix).into_iter().map(|m| library.get(m).name.clone()).collect::<Vec<_>>();
        assert_eq!(names("ice_"), ["ice_a", "ice_b"]);
        assert!(names("").iter().all(|n| library.get(library.by_name[n]).own.is_none()));
    }

    /// The festive models are TA Reborn's own, in their own colours; the shader's light factors are
    /// those the game divides an own model's colours by.
    #[test]
    fn the_festive_models_keep_their_own_colours() {
        let library = FoliageLibrary::load().unwrap();
        for name in ["snowpine_a", "festive_fir_a", "cottage_a", "clock_tower_a", "ice_star_a", "snowrock_a"] {
            let id = library.id(name).unwrap_or_else(|| panic!("{name} missing"));
            let own = library.get(id).own.unwrap_or_else(|| panic!("{name}: not its own colours"));
            let (leaf, bark) = library.own_colours(&own);
            let needles = library.layer_mean[1];
            if own.leaf.is_none() {
                assert!((0..3).all(|i| (leaf[i] * LEAF_LIGHT - needles[i]).abs() < 1e-5), "{name}");
            }
            // (A boulder's rock is its relief: its colour is a constant.)
            let barked = own.bark.map_or(library.layer_mean[7], |b| if b == ROCK { ROCK_COLOUR } else { library.layer_mean[b] });
            assert!((0..3).all(|i| (bark[i] * BARK_LIGHT - barked[i]).abs() < 1e-5), "{name}");
        }
        assert!(library.get(library.id("snowpine_a").unwrap()).own.unwrap().snow > 0.3);
        assert!(library.get(library.id("ice_star_a").unwrap()).own.unwrap().leaf.is_some());
        // (No model of TA's paintings has colours of its own.)
        assert!(library.get(library.id("conifer_a").unwrap()).own.is_none());
        let shader = include_str!("shaders/foliage.wgsl");
        assert!(shader.contains(&format!("const LEAF_LIGHT: f32 = {LEAF_LIGHT:?};")) && shader.contains(&format!("const BARK_LIGHT: f32 = {BARK_LIGHT:?};")));
        assert!(shader.contains(&format!("array<vec4<f32>, {}>", LAYERS.len())));
        for (i, l) in LAYERS.iter().enumerate() {
            let name = format!("const {}_LAYER: u32 = {i}u;", l.to_ascii_uppercase());
            if ["rock", "crystal", "hull", "metal", "trim", "twigs", "snow", "festive"].contains(l) {
                assert!(shader.contains(&name), "foliage.wgsl: {name}");
            }
        }
    }

    #[test]
    fn the_textures_shipped_load() {
        for (name, png) in LAYERS.iter().zip(pngs()) {
            let t = texels(png).unwrap_or_else(|e| panic!("{name}: {e}"));
            let covered = t.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128).count() as f32 / (t.len() / 4) as f32;
            if LAYERS.iter().position(|l| l == name).unwrap() < FIRST_OPAQUE {
                assert!(covered > 0.05 && covered < 0.95, "{name}: a cut-out covering {covered}");
            } else {
                assert!(covered > 0.999, "{name}: opaque but covering {covered}");
            }
        }
    }

    /// The rock's picture holds its relief: level on average however far off, and as light, so that a
    /// boulder keeps its colour and its shape from any distance.
    #[test]
    fn the_rocks_relief_stays_level_at_every_size() {
        let read = |v: u8| crate::util::srgb_to_linear(v as f32 / 255.0);
        let level0 = texels(pngs()[ROCK]).unwrap();
        let light = light_of(&level0);
        assert!((light - 0.5).abs() < 0.05, "as light as its own colour: {light}");
        let mips = rock_mips(&level0);
        assert_eq!(mips.len(), 10);
        for (w, h, data) in &mips {
            let count = (w * h) as f32;
            let mean = [0, 1, 2].map(|c| data.as_chunks::<4>().0.iter().map(|p| read(p[c])).sum::<f32>() / count);
            assert!((mean[0] - light).abs() < 0.02, "{w}: light {}", mean[0]);
            assert!((mean[1] - 0.5).abs() < 0.02 && (mean[2] - 0.5).abs() < 0.02, "{w}: leaning {mean:?}");
        }
        assert_eq!(layer_colour(ROCK, &level0), [light; 3], "no colour of its own");
        // The slope at a channel's ends as the tool wrote it. (Only where the tools lie beside the
        // crates, as in the repository.)
        let Ok(tool) = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/features/textures.py")) else { return };
        let slope = tool.lines().find_map(|l| l.strip_prefix("ROCK_SLOPE = ")).expect("ROCK_SLOPE").trim();
        assert!(include_str!("shaders/foliage.wgsl").contains(&format!("const ROCK_SLOPE: f32 = {slope};")), "{slope}");
    }

    /// The cut-out mips keep the full texture's coverage, so far trees do not thin out.
    #[test]
    fn cutout_mips_keep_their_coverage() {
        let t = texels(pngs()[0]).unwrap();
        let covered = |d: &[u8]| d.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128).count() as f32 / (d.len() / 4) as f32;
        let target = covered(&t);
        for (w, _, data) in cutout_mips(&t).iter().take(7) {
            assert!((covered(data) - target).abs() < 0.06, "level {w}: {} against {target}", covered(data));
        }
    }

    #[test]
    fn ta_height_lifts_by_half() {
        let m = FoliageModel { name: "pole".into(), height: 100.0, width: 1.0, crown: [0.0; 4], footprint: None, length: 0.0, breadth: 0.0, points: vec![Vec3::ZERO, Vec3::new(0.0, 100.0, 0.0), Vec3::new(0.0, 0.0, -10.0)], own: None, built: None, lods: Default::default() };
        assert_eq!(m.ta_height(1.0, 1.0), 50.0);
        // Ground behind it (north, -z) shows above its foot.
        let m = FoliageModel { points: vec![Vec3::new(0.0, 0.0, -60.0)], ..m };
        assert_eq!(m.ta_height(1.0, 1.0), 60.0);
    }
}
