//! Water surface at sea level.
//!
//! TA has one global sea level per map (`TntMap::sea_level`); all terrain below it is under
//! water. The painted tile art already depicts the sea bed and the water colour, so the
//! surface is drawn as a translucent layer over the finished opaque scene: per-fragment
//! depth from the heightmap, procedural band-limited waves, Fresnel reflection of the sky and
//! (perspective camera) of the world above the water (see [`crate::reflection`]), sun
//! glitter, point light sparkle, a depth-based tint that keeps shallow water clear, and foam
//! along the waterline (see `shaders/water.wgsl`). The terrain shader adds the matching
//! caustics on the sea bed.
//!
//! Geometry: one quad per terrain chunk that has any ground below sea level, culled with the
//! terrain's visible chunk range. Quads share the terrain's vertex grid and all shading is a
//! function of world position only, so chunk borders are seamless.
//!
//! The water is drawn after the opaque geometry (terrain, decals, units, billboards) and
//! before smoke and additive effects, with the depth test on and depth writes off, in a pass
//! of its own that reads the finished opaque scene ([`WaterScene`]): the water column's depth
//! comes from the heightmap, and what stands in the water (a hull, a pontoon, a wading unit)
//! from the scene's depth, which works with MSAA and in both camera modes; what lies under the
//! surface is shown bent by the waves.
//!
//! Not every TA "sea" is water. At load time the renderer measures the painted colour of the
//! sea and of the beach next to it ([`PaintedSea`]): the beach colour lets the foam follow the
//! painted shoreline (where it agrees with the heightmap's waterline), and the sea colour
//! classifies the [`Fluid`]. Red-orange seas are lava (TA's lava worlds) and get an emissive
//! crust-and-cracks surface; near-white ones are the cloud/mist voids of slate worlds and get
//! no surface; every other colour is water whose body colour follows the painting (blue seas,
//! green acid, purple crystal pools...). The game turns the water of acid worlds into
//! [`Fluid::Acid`], from their map's flag (the paint cannot tell acid from a dark green sea).

use glam::{UVec2, Vec2, Vec3};
use ta_formats::image::Palette;
use ta_formats::tnt::{TILE_SIZE, TntMap};

use crate::compiling::Pipelines as _;
use crate::terrain::{CHUNK_CELLS, HeightField, TerrainGpu};
use crate::util::{Target, srgb_to_linear_lut};

/// What fills a map below its sea level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fluid {
    /// Water of any painted hue.
    Water,
    /// The acid of TA's acid worlds (the OTA's `waterdoesdamage`): shaded like water, but its
    /// own colour tints what it mirrors, it is murkier, its waves are slower and heavier, and
    /// rafts of scum drift on it. Never classified from the paint.
    Acid,
    /// Molten rock (TA's lava worlds): emissive crust and cracks, glow on the nearby rock.
    Lava,
    /// A painted void such as the mist seas of slate worlds: no surface is drawn.
    Void,
}

impl Fluid {
    /// Classifies a painted sea colour (linear RGB).
    pub fn classify(sea: [f32; 3]) -> Fluid {
        // Hue / saturation / value of the displayed (sRGB) colour.
        let s = sea.map(|c| crate::util::linear_to_srgb(c) as f32 / 255.0);
        let max = s[0].max(s[1]).max(s[2]);
        let min = s[0].min(s[1]).min(s[2]);
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let hue = if max == min {
            0.0
        } else if max == s[0] {
            (60.0 * (s[1] - s[2]) / (max - min)).rem_euclid(360.0)
        } else if max == s[1] {
            60.0 * (s[2] - s[0]) / (max - min) + 120.0
        } else {
            60.0 * (s[0] - s[1]) / (max - min) + 240.0
        };
        if max > 0.35 && sat > 0.6 && !(45.0..=340.0).contains(&hue) {
            Fluid::Lava
        } else if max > 0.8 && sat < 0.3 {
            Fluid::Void
        } else {
            Fluid::Water
        }
    }
}

/// Appearance of the water surface. Part of [`Lighting`](crate::Lighting).
#[derive(Clone, Debug)]
pub struct WaterSettings {
    /// Draw the water surface (and the sea bed effects) on maps that have water.
    pub enabled: bool,
    /// What fills the map below sea level. `None` classifies it from the painted art (see
    /// [`Fluid::classify`]); the game can force it, e.g. from the OTA's `lavaworld=1`.
    pub fluid: Option<Fluid>,
    /// Colour of light scattered back out of deep water, or the melt colour of lava (linear
    /// RGB). `None` derives it from the map's painted sea, so every world keeps its hue.
    pub color: Option<[f32; 3]>,
    /// View-path distance through the water (world units) over which ~63% of the light
    /// from the sea bed is absorbed. Smaller values give murkier water.
    pub clarity: f32,
    /// Upper bound on how much the water body covers the painted sea bed (0..1). Keeps the
    /// original art readable in deep water.
    pub opacity: f32,
    /// Wave normal strength: 0 = mirror-flat, 1 = default breeze, 2 = rough sea.
    pub wave_strength: f32,
    /// Shoreline foam intensity (0 disables foam).
    pub foam: f32,
    /// Strength of the refraction (what lies under the water shifted by the waves) and of the
    /// caustics on the sea bed (0 disables both).
    pub caustics: f32,
    /// How strongly the water mirrors the world above it (with
    /// [`Lighting::water_reflections`](crate::Lighting::water_reflections) on): reflectance added
    /// to the Fresnel term where something is mirrored, 0..1. At 0 the reflections are
    /// physically faint from TA's steep views (a few percent); 1 is a mirror. The sky's
    /// reflection keeps the Fresnel term alone, so the sea's colour does not change.
    pub reflectivity: f32,
}

impl Default for WaterSettings {
    fn default() -> Self {
        WaterSettings {
            enabled: true,
            fluid: None,
            color: None,
            clarity: 38.0,
            opacity: 0.5,
            wave_strength: 1.0,
            foam: 1.0,
            caustics: 1.0,
            reflectivity: 0.35,
        }
    }
}

/// Body colour used when a map's painted sea could not be measured.
const DEFAULT_WATER_COLOR: [f32; 3] = [0.012, 0.066, 0.16];

/// The water render pipelines (share the terrain bind group layout as group 1; group 2 holds
/// the reflection, see reflection.rs; group 3 the scene behind the water, see [`WaterScene`]).
pub struct WaterPipeline {
    pub(crate) pipeline: wgpu::RenderPipeline,
    /// Sea level over the extended ground beyond the map (sky.rs), drawn with the skirt mesh.
    pub(crate) outer: wgpu::RenderPipeline,
    /// Those two where the shores are drawn: for the chunks that have one near, and beyond the map. (Not
    /// there yet on Direct3D 12: [`crate::Renderer::make_ground`].)
    pub(crate) by_shores: std::sync::Arc<crate::util::Later<[wgpu::RenderPipeline; 2]>>,
    /// The heat haze's hot air over lava, on the map and beyond it (alpha only, see heat.rs).
    pub(crate) heat: wgpu::RenderPipeline,
    pub(crate) heat_outer: wgpu::RenderPipeline,
}

/// Water shader: terrain bindings (heightmap for the water depth, art for the painted
/// shoreline), noise, procedural waves and foam, the sky model (reflections), then the water
/// entry points. `common.wgsl` is prepended by [`crate::util::shader`].
///
/// The water shader for the water beyond the map's edges (`far_land`: the outer pipelines) or
/// for the map's own, without what only the water beyond it needs; and with the shores drawn
/// (`shores`) or as TA painted them (as [`crate::terrain::shader_source_for`]).
pub(crate) fn shader_source_for(far_land: bool, shores: bool) -> String {
    format!(
        "const FAR_LAND: bool = {far_land};\nconst SHORES: bool = {shores};\nconst WATER: bool = true;\nconst DEEP: bool = false;\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        crate::wgsl!("ground_mesh.wgsl"),
        crate::wgsl!("terrain_common.wgsl"),
        crate::wgsl!("noise.wgsl"),
        crate::wgsl!("water_common.wgsl"),
        crate::wgsl!("clouds.wgsl"),
        crate::wgsl!("sky_common.wgsl"),
        crate::wgsl!("water.wgsl")
    )
}

/// `source` (the water shader) for a scene drawn with `samples` antialiasing samples: the
/// scene's depth it reads is multisampled, or not (its pipelines set `SCENE_SAMPLES`).
pub(crate) fn scene_source(source: &str, samples: u32) -> String {
    if samples > 1 { source.to_string() } else { source.replace("texture_depth_multisampled_2d", "texture_depth_2d") }
}

/// What the water reads of the scene behind it (group 3 of the water pipelines): the opaque
/// scene's depth as drawn, every sample of it, and its colour resolved into a copy. With the
/// water in view the renderer finishes the opaque scene in a pass of its own, resolved into the
/// copy (copied into it, without antialiasing), and draws the water and everything after it in
/// a second pass that keeps the depth read-only (`Renderer::draw`): so the water knows what
/// lies how far under it at each pixel, and shows it bent by the waves. Beside them the wake
/// map, half the scene's size, which the wakes of ships and hovercraft are drawn into before
/// the water (see [`crate::wakes`]).
pub(crate) struct WaterScene {
    pub layout: wgpu::BindGroupLayout,
    sized: Option<SceneTargets>,
}

/// What [`WaterScene`] made for a scene: the copy of its colour, the wake map, their bind group
/// with the depth, and the depth target and scene size they were made for.
struct SceneTargets {
    color: Target,
    wakes: Target,
    group: wgpu::BindGroup,
    depth: wgpu::TextureView,
    size: (u32, u32),
}

impl WaterScene {
    pub fn new(device: &wgpu::Device, samples: u32) -> Self {
        let texture = |binding, sample_type, multisampled| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water scene"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Depth, samples > 1),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }, false),
                texture(2, wgpu::TextureSampleType::Float { filterable: true }, false),
            ],
        });
        WaterScene { layout, sized: None }
    }

    /// Makes the copy of the colour and the wake map for a scene of `size` whose depth target
    /// is `depth` (again when either changed).
    pub fn prepare(&mut self, device: &wgpu::Device, depth: &wgpu::TextureView, size: (u32, u32)) {
        if self.sized.as_ref().is_some_and(|s| s.size == size && s.depth == *depth) {
            return;
        }
        use wgpu::TextureUsages as U;
        let color = Target::new(device, "water scene", size.0, size.1, crate::util::HDR_FORMAT, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_DST);
        let wakes = Target::new(device, "wake map", size.0.div_ceil(2), size.1.div_ceil(2), crate::wakes::WAKE_FORMAT, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water scene"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&color.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&wakes.view) },
            ],
        });
        self.sized = Some(SceneTargets { color, wakes, group, depth: depth.clone(), size });
    }

    /// The copy of the scene's colour, the bind group and the wake map (once prepared).
    pub fn prepared(&self) -> Option<(&Target, &wgpu::BindGroup, &Target)> {
        self.sized.as_ref().map(|s| (&s.color, &s.group, &s.wakes))
    }
}

/// Colours measured from a map's painted art at load time.
///
/// The shaders project art colours onto the axis between `sea` and `shore` (in a roughly
/// perceptual space) to find the *painted* shoreline, which the foam follows: the heightmap's
/// sea-level contour is quantised to 16 px cells and may sit a few pixels off the painting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedSea {
    /// Mean painted colour of the sea well away from any shore, deep where the map has deep
    /// water (linear RGB).
    pub sea: [f32; 3],
    /// Mean painted colour of the beach 2-4 cells from the waterline (linear RGB), when it
    /// differs enough from the sea to locate the painted shoreline.
    pub shore: Option<[f32; 3]>,
    /// The liquid, classified from `sea`.
    pub fluid: Fluid,
}

/// How far over its level lava is drawn (world units). Two of TA's maps have lakes of it lying at the very level, in part (Spire
/// Sports) or nearly whole (Capture Hanan Base), painted as one with what is deeper. At the level the ground is dry: such a
/// lake ended along a chunk's edge, in flat red paint. (Nothing passes there either: `ta_sim`'s `World::in_lava`.)
const LAVA_STANDS: f32 = 0.5;

/// The level `map`'s sea is drawn at, and what it is painted as (see [`LAVA_STANDS`]).
pub(crate) fn drawn_sea(map: &TntMap, palette: &Palette) -> (f32, Option<PaintedSea>) {
    let level = map.sea_level as f32;
    if level <= 0.0 {
        return (level, None);
    }
    let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: level, display: Vec::new() };
    let painted = PaintedSea::measure(map, palette, &field);
    (level + if painted.is_some_and(|p| p.fluid == Fluid::Lava) { LAVA_STANDS } else { 0.0 }, painted)
}

/// Minimum distance between the sea and beach colours in sqrt-linear space for the painted
/// shoreline to be trusted (the darkest stock worlds, lush and acid, measure 0.16 to 0.3).
const MIN_SHORE_CONTRAST: f32 = 0.12;

impl PaintedSea {
    /// Measures the reference colours. `None` when too little open sea is visible in the art.
    pub fn measure(map: &TntMap, palette: &Palette, field: &HeightField) -> Option<PaintedSea> {
        let lut = srgb_to_linear_lut();
        let linear: Vec<Vec3> = (0..=255u8)
            .map(|i| {
                let [r, g, b] = palette.rgb(i);
                Vec3::new(lut[r as usize], lut[g as usize], lut[b as usize])
            })
            .collect();
        let (art_w, art_h) = ((map.width / 2) as i32 * TILE_SIZE as i32, (map.height / 2) as i32 * TILE_SIZE as i32);
        let tiles_x = (map.width / 2) as usize;
        // Mean colour of the 8x8 art block centred on art pixel (ax, ay).
        let block = |ax: i32, ay: i32| -> Option<Vec3> {
            if ax < 4 || ay < 4 || ax + 4 > art_w || ay + 4 > art_h {
                return None;
            }
            let mut sum = Vec3::ZERO;
            for y in ay - 4..ay + 4 {
                for x in ax - 4..ax + 4 {
                    let tile = map.tile_map[(y as usize / TILE_SIZE) * tiles_x + x as usize / TILE_SIZE] as usize;
                    let index = map.tiles.get(tile)?[(y as usize % TILE_SIZE) * TILE_SIZE + x as usize % TILE_SIZE];
                    sum += linear[index as usize];
                }
            }
            Some(sum / 64.0)
        };
        let sea_level = field.sea_level;
        let (w, h) = (field.width as usize, field.height as usize);
        use rayon::prelude::*;
        let wet: Vec<bool> = field.heights.par_iter().map(|&v| (v as f32) < sea_level).collect();
        let dist = shore_distance(&wet, w, h, 6);
        // Deep sea well away from any shore, and beach 2-4 cells from the waterline (past the
        // mixed pixels of the painted edge itself). Every other vertex is plenty for a mean.
        // Shallow seas have no deep water (Cluster Freak and Temblorian Mist paint their mist on
        // a bed at height 0 under a sea level of 10): there the open sea away from the shore, at
        // any depth, stands in for it.
        // (Each row's blocks on a core of its own, then taken in their order: the sums below are
        // the same, to the bit.)
        enum Sample {
            Deep(Vec3),
            Open(Vec3),
            Shore(Vec3),
        }
        let rows: Vec<usize> = (0..h).step_by(2).collect();
        let samples: Vec<Vec<Sample>> = rows
            .par_iter()
            .map(|&z| {
                let mut row = Vec::new();
                for x in (0..w).step_by(2) {
                    let i = z * w + x;
                    let height = field.heights[i] as f32;
                    let art = (x as i32 * 16, z as i32 * 16 - (height * 0.5) as i32);
                    if wet[i] && dist[i] >= 3 {
                        row.extend(block(art.0, art.1).map(|b| if height < sea_level - 12.0 { Sample::Deep(b) } else { Sample::Open(b) }));
                    } else if !wet[i] && (2..=4).contains(&dist[i]) {
                        row.extend(block(art.0, art.1).map(Sample::Shore));
                    }
                }
                row
            })
            .collect();
        let mut sea = Vec::new();
        let mut open = Vec::new();
        let mut shore = Vec::new();
        for sample in samples.into_iter().flatten() {
            match sample {
                Sample::Deep(b) => {
                    sea.push(b);
                    open.push(b);
                }
                Sample::Open(b) => open.push(b),
                Sample::Shore(b) => shore.push(b),
            }
        }
        let sea = if sea.len() >= 8 { sea } else { open };
        if sea.len() < 8 {
            return None;
        }
        let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len() as f32;
        let sea = mean(&sea);
        let shore = (shore.len() >= 8)
            .then(|| mean(&shore))
            .filter(|&s| (sqrt3(sea) - sqrt3(s)).length() > MIN_SHORE_CONTRAST)
            .map(|s| s.to_array());
        Some(PaintedSea { sea: sea.to_array(), shore, fluid: Fluid::classify(sea.to_array()) })
    }

    /// Reference colours for the shader's painted-water mask: (sea, scale) and (shore, 1),
    /// both in sqrt-linear space; zeros when the shoreline cannot be located. The scale makes
    /// the mask reach 1 at 70% of the way from the beach to the deep-sea colour, so lighter
    /// painted shallows still count as water.
    pub(crate) fn shore_uniforms(&self) -> ([f32; 4], [f32; 4]) {
        match self.shore {
            Some(shore) => {
                let (a, b) = (sqrt3(Vec3::from(self.sea)), sqrt3(Vec3::from(shore)));
                let inv = 1.0 / (0.7 * (a - b).length_squared().max(1e-4));
                ([a.x, a.y, a.z, inv], [b.x, b.y, b.z, 1.0])
            }
            None => ([0.0; 4], [0.0; 4]),
        }
    }
}

fn sqrt3(v: Vec3) -> Vec3 {
    Vec3::new(v.x.max(0.0).sqrt(), v.y.max(0.0).sqrt(), v.z.max(0.0).sqrt())
}

/// What the water's pipelines are made with.
#[derive(Clone)]
struct WaterPipelines {
    device: wgpu::Device,
    layout: wgpu::PipelineLayout,
    hdr_format: wgpu::TextureFormat,
    samples: u32,
}

impl WaterPipelines {
    fn shader(&self, label: &str, far_land: bool, shores: bool) -> wgpu::ShaderModule {
        crate::util::shader(&self.device, label, &scene_source(&shader_source_for(far_land, shores), self.samples))
    }

    /// A pipeline of the map's water or (`outer`) of the water beyond it, whose shader `shader` is: the
    /// water's own or, with `heat`, the hot air over lava.
    fn make(&self, label: &str, shader: &wgpu::ShaderModule, outer: bool, heat: bool) -> wgpu::RenderPipeline {
        let buffers = [Some(if outer { crate::sky::SKIRT_VERTEX_LAYOUT } else { crate::terrain::CHUNK_INSTANCES })];
        let (blend, write_mask) = if heat { (crate::heat::HEAT_BLEND, wgpu::ColorWrites::ALPHA) } else { (wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, wgpu::ColorWrites::ALL) };
        self.device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some(if outer { "vs_water_outer" } else { "vs_water" }), buffers: &buffers, compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            // Depth test against the opaque scene, but never occlude what is drawn later.
            depth_stencil: Some(crate::util::depth_state(false)),
            multisample: wgpu::MultisampleState { count: self.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(match (heat, outer) {
                    (false, false) => "fs_water",
                    (false, true) => "fs_water_outer",
                    (true, false) => "fs_heat_water",
                    (true, true) => "fs_heat_outer",
                }),
                targets: &[Some(wgpu::ColorTargetState { format: self.hdr_format, blend: Some(blend), write_mask })],
                compilation_options: wgpu::PipelineCompilationOptions { constants: &[("SCENE_SAMPLES", self.samples as f64)], ..Default::default() },
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl WaterPipeline {
    /// The water's pipelines; `terrain_layout`: the terrain's bind group's (see
    /// [`crate::terrain::TerrainPipeline::bind_group_layout`]), which they share; `shores`: as there.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        terrain_layout: &wgpu::BindGroupLayout,
        reflection_layout: &wgpu::BindGroupLayout,
        scene_layout: &wgpu::BindGroupLayout,
        hdr_format: wgpu::TextureFormat,
        samples: u32,
        shores: bool,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(frame_layout), Some(terrain_layout), Some(reflection_layout), Some(scene_layout)],
            immediate_size: 0,
        });
        let water = WaterPipelines { device: device.clone(), layout, hdr_format, samples };
        let shader = water.shader("water", false, false);
        let outer_shader = water.shader("water beyond the map", true, false);
        // (Side by side where their shaders take long to compile: see `util::side_by_side`.)
        let builds: [&(dyn Fn() -> wgpu::RenderPipeline + Sync); 4] = [
            &|| water.make("water", &shader, false, false),
            &|| water.make("water beyond the map", &outer_shader, true, false),
            &|| water.make("lava heat", &shader, false, true),
            &|| water.make("lava heat beyond the map", &outer_shader, true, true),
        ];
        let by_shores = {
            let water = water.clone();
            std::sync::Arc::new(crate::util::Later::new(Box::new(move || {
                crate::util::side_by_side([
                    &|| water.make("water by a shore", &water.shader("water by a shore", false, true), false, false),
                    &|| water.make("water beyond the map with shores", &water.shader("water beyond the map with shores", true, true), true, false),
                ])
            })))
        };
        let build = || crate::util::side_by_side(builds);
        let [pipeline, outer, heat, heat_outer] = if shores { crate::util::with_laters(&[&*by_shores], build) } else { build() };
        WaterPipeline { pipeline, outer, by_shores, heat, heat_outer }
    }
}

/// Per-map water geometry: which terrain chunks are (partly) under water.
pub struct WaterSurface {
    pub sea_level: f32,
    /// Colours measured from the painted sea and beach (`None` if too little sea is painted).
    pub painted: Option<PaintedSea>,
    chunks: UVec2,
    wet: Vec<bool>,
    /// This frame's visible chunks, those drawn with their shores last (from `plain` on).
    instance_buffer: wgpu::Buffer,
    visible: u32,
    plain: u32,
}

impl WaterSurface {
    /// Returns `None` when the map has no water (sea level ≤ 0 or no ground below it). `painted`: as its sea is painted.
    pub fn new(device: &wgpu::Device, field: &HeightField, painted: Option<PaintedSea>) -> Option<Self> {
        let wet = wet_chunks(field)?;
        let chunks = UVec2::new(field.width.div_ceil(CHUNK_CELLS), field.height.div_ceil(CHUNK_CELLS));
        let count = wet.iter().filter(|&&w| w).count();
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water chunks"),
            size: (chunks.x * chunks.y * 8) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        log::info!("water: sea level {}, {count} of {} chunks under water, painted {:?}", field.sea_level, wet.len(), painted);
        Some(WaterSurface { sea_level: field.sea_level, painted, chunks, wet, instance_buffer, visible: 0, plain: 0 })
    }

    /// The liquid to render: the settings' override, else the painted classification.
    pub fn fluid(&self, settings: &WaterSettings) -> Fluid {
        settings.fluid.or(self.painted.map(|p| p.fluid)).unwrap_or(Fluid::Water)
    }

    /// How much the painted sea is a flat, bright, electric fill rather than a sea's colour
    /// (0..1; Brain Coral's and the ice worlds' royal blue 1, every other stock sea 0): such a
    /// sea's body is graded to a deep version of its hue and covers more of the painted bed.
    pub fn paint_fill(&self) -> f32 {
        self.painted.filter(|p| p.fluid != Fluid::Lava).map_or(0.0, |p| paint_fill(p.sea))
    }

    /// Upper bound on how much the water body covers the painted bed (see
    /// [`WaterSettings::opacity`]), raised for electric painted seas ([`Self::paint_fill`]).
    pub fn opacity(&self, settings: &WaterSettings) -> f32 {
        let o = settings.opacity.clamp(0.0, 1.0);
        o + (0.75 - o).max(0.0) * self.paint_fill()
    }

    /// Body colour (water) or melt colour normalised to a peak of 1 (lava), linear RGB.
    pub fn body_color(&self, settings: &WaterSettings) -> [f32; 3] {
        let painted = self.painted.map(|p| p.sea);
        match self.fluid(settings) {
            Fluid::Lava => {
                let c = Vec3::from(settings.color.or(painted).unwrap_or([0.46, 0.012, 0.0]));
                (c / c.max_element().max(1e-3)).to_array()
            }
            // Slightly deeper than the painted average: the body adds depth, not a new hue (an
            // electric fill is graded to a deep version of it).
            _ => settings.color.or(painted.map(|c| graded_sea(c).map(|v| v * 0.8))).unwrap_or(DEFAULT_WATER_COLOR),
        }
    }

    /// Number of chunks drawn this frame.
    pub fn visible_chunks(&self) -> u32 {
        self.visible
    }

    /// Selects wet chunks overlapping the visible ground rectangle (same rule as the terrain); where
    /// the shores are drawn, those with one near (`by_shore`, a chunk each) apart from the others.
    pub fn cull(&mut self, queue: &wgpu::Queue, min: Vec2, max: Vec2, by_shore: Option<&[bool]>) {
        let size = CHUNK_CELLS as f32 * 16.0;
        let x0 = ((min.x / size).floor() as i32).clamp(0, self.chunks.x as i32) as u32;
        let x1 = ((max.x / size).ceil() as i32).clamp(0, self.chunks.x as i32) as u32;
        let z0 = ((min.y / size).floor() as i32 - 1).clamp(0, self.chunks.y as i32) as u32;
        let z1 = ((max.y / size).ceil() as i32 + 1).clamp(0, self.chunks.y as i32) as u32;
        let mut list: Vec<[u32; 2]> = Vec::new();
        let mut shores: Vec<[u32; 2]> = Vec::new();
        for z in z0..z1 {
            for x in x0..x1 {
                let i = (z * self.chunks.x + x) as usize;
                if self.wet[i] {
                    if by_shore.is_some_and(|by| by[i]) { &mut shores } else { &mut list }.push([x, z]);
                }
            }
        }
        self.plain = list.len() as u32;
        list.append(&mut shores);
        if !list.is_empty() {
            queue.write_buffer(&self.instance_buffer, 0, bytemuck::cast_slice(&list));
        }
        self.visible = list.len() as u32;
    }

    /// Draws the wet chunks with `pipeline` (the water's own, or the lava heat's); where the shores are
    /// drawn, those that have one near with `by_shores`'.
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline, by_shores: Option<&'a wgpu::RenderPipeline>, terrain: &'a TerrainGpu) {
        for (pipeline, chunks) in [(pipeline, 0..self.plain), (by_shores.unwrap_or(pipeline), self.plain..self.visible)] {
            if chunks.is_empty() {
                continue;
            }
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, terrain.bind_group(), &[]);
            pass.set_vertex_buffer(0, self.instance_buffer.slice(chunks.start as u64 * 8..));
            pass.draw(0..6, 0..chunks.end - chunks.start);
        }
    }
}

/// The displayed (sRGB, 0..1) hue, saturation and value of a linear colour.
fn hsv(c: [f32; 3]) -> (f32, f32, f32) {
    let s = c.map(|v| crate::util::linear_to_srgb(v) as f32 / 255.0);
    let max = s[0].max(s[1]).max(s[2]);
    let min = s[0].min(s[1]).min(s[2]);
    let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
    let hue = if max == min {
        0.0
    } else if max == s[0] {
        (60.0 * (s[1] - s[2]) / (max - min)).rem_euclid(360.0)
    } else if max == s[1] {
        60.0 * (s[2] - s[0]) / (max - min) + 120.0
    } else {
        60.0 * (s[0] - s[1]) / (max - min) + 240.0
    };
    (hue, sat, max)
}

/// How much a painted sea colour (linear) is a flat, bright, saturated fill (see
/// [`WaterSurface::paint_fill`]): saturated and bright at once, as no deep sea is.
fn paint_fill(sea: [f32; 3]) -> f32 {
    let (_, sat, value) = hsv(sea);
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    step(0.65, 0.8, sat) * step(0.6, 0.85, value)
}

/// A painted sea colour (linear) as a sea's body: an electric fill becomes a deep, less
/// saturated version of its hue; any other colour is kept.
fn graded_sea(sea: [f32; 3]) -> [f32; 3] {
    let k = paint_fill(sea);
    if k <= 0.0 {
        return sea;
    }
    let (hue, sat, value) = hsv(sea);
    let (sat, value) = (sat + (0.72 - sat) * k, value + (0.45 - value) * k);
    // HSV to sRGB, then linear.
    let f = |n: f32| {
        let k = (n + hue / 60.0).rem_euclid(6.0);
        value - value * sat * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    let lut = srgb_to_linear_lut();
    [f(5.0), f(3.0), f(1.0)].map(|v| lut[(v.clamp(0.0, 1.0) * 255.0).round() as usize])
}

/// How far (world units) [`shore_distances`] measures: further from the waterline they read
/// as this.
pub(crate) const SHORE_REACH: f32 = 32.0;

/// How far (cells) from a vertex [`shores`] looks for the shore; over how many cells round it the
/// lie and the colour of a shore are measured; and over how many, from vertex to vertex, evened out.
const SHORE_CELLS: i32 = 16;
const SHORE_LIE: i32 = 2;
const SHORE_EVEN: i32 = 2;
/// How far from a vertex a change of its height reaches in [`shores`] (cells; [`shore_distances`]
/// itself looks two cells round).
pub(crate) const SHORE_SPREAD: u32 = (SHORE_CELLS + SHORE_LIE + SHORE_EVEN + 2) as u32;
/// How wide a stretch of water a shore lies open to is judged over (cells, either way).
const OPEN_CELLS: i32 = 24;

/// A map's ground as [`shores`] reads it.
pub(crate) struct ShoreGround<'a> {
    pub width: u32,
    pub height: u32,
    /// The drawn heights, a vertex a cell.
    pub heights: &'a [f32],
    pub sea: f32,
}

/// The shores of the vertices of a rectangle, row by row (see [`shores`]).
pub(crate) struct Shores {
    /// How far each vertex lies from the waterline near it, signed ([`shore_distances`]); how far
    /// further away, on either side (a unit a step, up to 255); and how the nearest shore lies: 0 a
    /// cliff, some 100 a beach falling steeply away under the water, 255 one that goes on as gently.
    pub lie: Vec<[u8; 3]>,
    /// What the nearest shore is made of (the square root of its linear colour), and the share of
    /// water in what lies round.
    pub strand: Vec<[u8; 4]>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What the shaders know of the shore at each vertex of `rect` (x0, z0, x1, z1), row by row.
///
/// `paint`: the mean colours of the map's tiles (32 px each, linear, row by row), for the strands;
/// none, and they are left out.
pub(crate) fn shores(ground: &ShoreGround, paint: Option<&[[f32; 3]]>, rect: [u32; 4]) -> Shores {
    use rayon::prelude::*;
    let &ShoreGround { width, height, heights, sea } = ground;
    let grown = |r: [u32; 4], by: i32| [r[0].saturating_sub(by as u32), r[1].saturating_sub(by as u32), (r[2] + by as u32).min(width), (r[3] + by as u32).min(height)];
    // The vertices whose nearest shore is asked for, those among which it may lie, and those its lie
    // is measured by.
    let asked = grown(rect, SHORE_EVEN);
    let among = grown(asked, SHORE_CELLS);
    let known = grown(among, SHORE_LIE);
    let size = |r: [u32; 4]| ((r[2].saturating_sub(r[0])) as usize, (r[3].saturating_sub(r[1])) as usize);
    let ((rw, rh), (aw, ah), (nw, nh), (kw, _)) = (size(rect), size(asked), size(among), size(known));
    let level = |x: u32, z: u32| heights[(z * width + x) as usize] - sea;
    let painted = paint.and_then(|p| PaintedLand::measure(ground, p));
    // (What the sea painted far from any shore gives way to: the map's low land.)
    let none_near = painted.map_or([0.0; 3], |p| p.low.to_array());
    let texel = |c: [f32; 3], open: u8| {
        let c = c.map(|v| (v.max(0.0).sqrt() * 255.0).round().min(255.0) as u8);
        [c[0], c[1], c[2], open]
    };
    // (All dry, or all under water: no shore near.)
    let first = level(known[0].min(width - 1), known[1].min(height - 1)) < 0.0;
    if (known[1]..known[3]).into_par_iter().all(|z| (known[0]..known[2]).all(|x| (level(x, z) < 0.0) == first)) {
        let far = [if first { 255 } else { 0 }, 255, 255];
        return Shores { lie: vec![far; rw * rh], strand: if paint.is_some() { vec![texel(none_near, if first { 255 } else { 0 }); rw * rh] } else { Vec::new() } };
    }
    let near = shore_distances(width, height, heights, sea, known);
    let near_at = |x: u32, z: u32| near[(z - known[1]) as usize * kw + (x - known[0]) as usize];
    let wet = |x: u32, z: u32| level(x, z) < 0.0;

    // Along each row: how far to the nearest vertex on dry land, and to the nearest under water
    // (`FAR`: none within reach).
    const FAR: i8 = i8::MAX;
    let mut along = vec![[FAR; 2]; aw * nh];
    along.par_chunks_mut(aw.max(1)).enumerate().for_each(|(row, out)| {
        let z = among[1] + row as u32;
        for side in [false, true] {
            let k = side as usize;
            let mut last = i32::MIN / 2;
            for x in among[0]..among[2] {
                if wet(x, z) == side {
                    last = x as i32;
                }
                if x >= asked[0] && x < asked[2] && x as i32 - last <= SHORE_CELLS {
                    out[(x - asked[0]) as usize][k] = (last - x as i32) as i8;
                }
            }
            let mut next = i32::MAX / 2;
            for x in (among[0]..among[2]).rev() {
                if wet(x, z) == side {
                    next = x as i32;
                }
                if x >= asked[0] && x < asked[2] {
                    let out = &mut out[(x - asked[0]) as usize][k];
                    if next - x as i32 <= SHORE_CELLS.min((*out as i32).abs() - 1) {
                        *out = (next - x as i32) as i8;
                    }
                }
            }
        }
    });

    // The shore by each vertex that has the waterline next to it.
    let edge = |x: u32, z: u32| {
        let w = wet(x, z);
        (z.saturating_sub(1)..(z + 2).min(height)).any(|vz| (x.saturating_sub(1)..(x + 2).min(width)).any(|vx| wet(vx, vz) != w))
    };
    let mut by_shore = vec![([0.0f32; 3], 0.0f32); nw * nh];
    by_shore.par_chunks_mut(nw.max(1)).enumerate().for_each(|(row, out)| {
        let z = among[1] + row as u32;
        for (k, out) in out.iter_mut().enumerate() {
            let x = among[0] + k as u32;
            if !edge(x, z) {
                continue;
            }
            let round = |v: u32, end: u32| v.saturating_sub(SHORE_LIE as u32)..(v + SHORE_LIE as u32 + 1).min(end);
            // How steeply the land rises from the waterline, and the bed falls.
            let (mut land, mut bed) = ([0.0f32; 2], [0.0f32; 2]);
            for vz in round(z, height) {
                for vx in round(x, width) {
                    let from = ((near_at(vx, vz) as f32 - 128.0).abs() * 0.25).max(4.0);
                    let h = level(vx, vz);
                    let side = if h < 0.0 { &mut bed } else { &mut land };
                    side[0] += h.abs();
                    side[1] += from;
                }
            }
            let flat = 1.0 - smooth(0.2, 0.8, land[0] / land[1].max(1.0));
            let shelving = 1.0 - smooth(0.3, 1.5, bed[0] / bed[1].max(1.0));
            out.1 = flat * (0.4 + 0.6 * shelving);
            out.0 = paint.map_or([0.0; 3], |p| strand_paint(ground, p, painted, x, z));
        }
    });

    // The nearest vertex on the other side of the waterline, over the rows round each: the shore
    // lies that far less what it is from it itself.
    let mut found = vec![(255u8, u32::MAX); aw * ah];
    found.par_chunks_mut(aw.max(1)).enumerate().for_each(|(row, out)| {
        let z = asked[1] + row as u32;
        let around = z.saturating_sub(SHORE_CELLS as u32).max(among[1])..(z + SHORE_CELLS as u32 + 1).min(among[3]);
        for (k, out) in out.iter_mut().enumerate() {
            let x = asked[0] + k as u32;
            let other = !wet(x, z) as usize;
            let mut best = (SHORE_CELLS * SHORE_CELLS + 1, 0, 0);
            for r in around.clone() {
                let dx = along[(r - among[1]) as usize * aw + k][other] as i32;
                let dz = r as i32 - z as i32;
                let d = dx * dx + dz * dz;
                if d < best.0 {
                    best = (d, dx, r);
                }
            }
            if best.0 > SHORE_CELLS * SHORE_CELLS {
                continue;
            }
            let at = (x as i32 + best.1) as u32;
            let from = |x: u32, z: u32| (near_at(x, z) as f32 - 128.0).abs() * 0.25;
            let far = ((best.0 as f32).sqrt() * 16.0 - from(at, best.2)).max(from(x, z));
            *out = (far.round().clamp(0.0, 255.0) as u8, (best.2 - among[1]) * nw as u32 + (at - among[0]));
        }
    });

    // Evened out: where one stretch of shore hands over to the next they would jump.
    let mut lie = vec![[0u8; 3]; rw * rh];
    let mut strand = vec![[0u8; 4]; if paint.is_some() { rw * rh } else { 0 }];
    let even = |x: u32, z: u32| -> ([f32; 3], f32) {
        let (mut colour, mut gentle, mut n) = ([0.0f32; 3], 0.0, 0.0);
        for vz in z.saturating_sub(SHORE_EVEN as u32).max(asked[1])..(z + SHORE_EVEN as u32 + 1).min(asked[3]) {
            for vx in x.saturating_sub(SHORE_EVEN as u32).max(asked[0])..(x + SHORE_EVEN as u32 + 1).min(asked[2]) {
                let at = found[(vz - asked[1]) as usize * aw + (vx - asked[0]) as usize].1;
                if at != u32::MAX {
                    let (c, g) = by_shore[at as usize];
                    colour = std::array::from_fn(|k| colour[k] + c[k]);
                    gentle += g;
                    n += 1.0;
                }
            }
        }
        if n > 0.0 { (colour.map(|c| c / n), gentle / n) } else { (none_near, 1.0) }
    };
    let evened: Vec<([f32; 3], f32)> = (0..rw * rh).into_par_iter().map(|i| even(rect[0] + (i % rw) as u32, rect[1] + (i / rw) as u32)).collect();
    lie.par_iter_mut().enumerate().for_each(|(i, out)| {
        let (x, z) = (rect[0] + (i % rw) as u32, rect[1] + (i / rw) as u32);
        let far = found[(z - asked[1]) as usize * aw + (x - asked[0]) as usize].0;
        *out = [near_at(x, z), far, (evened[i].1 * 255.0).round() as u8];
    });
    if paint.is_some() {
        let open = open_water(ground, rect);
        strand.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = texel(evened[i].0, open[i]);
        });
    }
    Shores { lie, strand }
}

/// The mean colour of the tile painted where vertex (`x`, `z`) of `ground` stands (TA's camera sees
/// the ground half its height further up the picture).
fn paint_at(ground: &ShoreGround, paint: &[[f32; 3]], x: u32, z: u32) -> [f32; 3] {
    let (tw, th) = ((ground.width / 2).max(1), (ground.height / 2).max(1));
    let up = (ground.heights[(z * ground.width + x) as usize] * 0.5 / 16.0) as u32;
    let (tx, tz) = ((x / 2).min(tw - 1), (z.saturating_sub(up) / 2).min(th - 1));
    paint.get((tz * tw + tx) as usize).copied().unwrap_or([0.0; 3])
}

/// The mean colours a map is painted in: its sea, where it is deep, its dry land, and the lowest of
/// that, bare rather than green and not painted as the sea (sampled over the whole map).
#[derive(Clone, Copy)]
struct PaintedLand {
    sea: Vec3,
    land: Vec3,
    low: Vec3,
}

impl PaintedLand {
    fn measure(ground: &ShoreGround, paint: &[[f32; 3]]) -> Option<PaintedLand> {
        let places = || (0..ground.height).step_by(4).flat_map(|z| (0..ground.width).step_by(4).map(move |x| (x, z)));
        let level = |x: u32, z: u32| ground.heights[(z * ground.width + x) as usize] - ground.sea;
        let mean = |weight: &dyn Fn(f32, Vec3) -> f32| {
            let (mut sum, mut n) = (Vec3::ZERO, 0.0f32);
            for (x, z) in places() {
                let c = Vec3::from_array(paint_at(ground, paint, x, z));
                let w = weight(level(x, z), c);
                (sum, n) = (sum + c * w, n + w);
            }
            (n > 8.0).then(|| sum / n)
        };
        let sea = mean(&|above, _| (above < -12.0) as u32 as f32)?;
        let land = mean(&|above, _| (above >= 12.0) as u32 as f32)?;
        let own = PaintedLand { sea, land, low: land };
        let low = mean(&|above, c| if (0.0..24.0).contains(&above) { own.bare(c) } else { 0.0 }).unwrap_or(land);
        Some(PaintedLand { low, ..own })
    }

    /// How much a painted colour has the sea's hue rather than the land's (0..1), as light or as dark
    /// as it may be: water TA painted, its shallows too (`sea_hued` in terrain.wgsl).
    fn sea_hued(&self, c: Vec3) -> f32 {
        let hue = |c: Vec3| sqrt3(c.max(Vec3::ZERO)).normalize_or_zero();
        let (own, sea, land) = (hue(c), hue(self.sea), hue(self.land));
        let axis = sea - land;
        smooth(0.25, 0.5, (own - land).dot(axis) / axis.length_squared().max(1e-4)) * (1.0 - smooth(0.3, 0.45, own.distance(sea))) * smooth(0.15, 0.3, axis.length())
    }

    /// How much it tells what a shore is made of (1 a colour half as light again as the sea's and
    /// more): none of the sea's own, little of a meadow's.
    fn bare(&self, c: Vec3) -> f32 {
        let unlike = sqrt3(c).distance(sqrt3(self.sea)) / 0.8;
        unlike.min(1.25).powi(4) * (1.0 - 0.998 * self.sea_hued(c)) * (1.0 - 0.85 * smooth(0.01, 0.07, green(c)))
    }
}

/// How much greener than anything else a colour is (of its square roots).
fn green(c: Vec3) -> f32 {
    let r = sqrt3(c);
    r.y - r.x.max(r.z)
}

/// What the shore by vertex (`x`, `z`) is made of: the mean colour the dry land within six cells is
/// painted in, that of its nearest, barest, lowest ground above all, least like the sea's (a beach
/// rather than the meadow behind it, and not the sea painted over its rim, nor its shallows: half of
/// them in a tile turned the sand grey); where the sea is painted as far as that, what the map's low
/// land is. All green, a green world's banks: earth and gravel as light as it.
fn strand_paint(ground: &ShoreGround, paint: &[[f32; 3]], painted: Option<PaintedLand>, x: u32, z: u32) -> [f32; 3] {
    let (mut sum, mut total) = (Vec3::ZERO, 0.0f32);
    // (Every other vertex: the paint is known a tile of two cells at a time.)
    for dz in (-6..=6i32).step_by(2) {
        for dx in (-6..=6i32).step_by(2) {
            let (vx, vz) = (x as i32 + dx, z as i32 + dz);
            if vx < 0 || vz < 0 || vx >= ground.width as i32 || vz >= ground.height as i32 {
                continue;
            }
            let above = ground.heights[(vz as u32 * ground.width + vx as u32) as usize] - ground.sea;
            if above < 0.0 {
                continue;
            }
            let c = Vec3::from_array(paint_at(ground, paint, vx as u32, vz as u32));
            let bare = painted.map_or_else(|| 1.0 - 0.85 * smooth(0.01, 0.07, green(c)), |p| p.bare(c));
            let w = bare * (1.0 - 0.8 * smooth(8.0, 40.0, above)) / (1.0 + (dx * dx + dz * dz) as f32 / 6.0);
            (sum, total) = (sum + c * w, total + w);
        }
    }
    let own = sum / total.max(1e-6);
    let c = match painted {
        Some(p) => p.low.lerp(own, smooth(0.0, 0.25, total)),
        None => own,
    };
    let light = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let earth = Vec3::new(1.32, 0.96, 0.6) * light * 1.15;
    c.lerp(earth, 0.75 * smooth(0.0, 0.06, green(c))).to_array()
}

/// The share of water round each vertex of `rect`, row by row (255: all of it), over a square
/// [`OPEN_CELLS`] either way: what a shore there lies open to.
fn open_water(ground: &ShoreGround, rect: [u32; 4]) -> Vec<u8> {
    use rayon::prelude::*;
    let by = OPEN_CELLS as u32;
    let (x0, z0) = (rect[0].saturating_sub(by), rect[1].saturating_sub(by));
    let (x1, z1) = ((rect[2] + by).min(ground.width), (rect[3] + by).min(ground.height));
    let w = (x1 - x0) as usize + 1;
    // (How much of it lies up and to the left of each corner.)
    let mut sums = vec![0u32; w * ((z1 - z0) as usize + 1)];
    for z in z0..z1 {
        let (above, row) = sums[(z - z0) as usize * w..].split_at_mut(w);
        let mut run = 0;
        for x in x0..x1 {
            run += (ground.heights[(z * ground.width + x) as usize] < ground.sea) as u32;
            let i = (x - x0) as usize + 1;
            row[i] = above[i] + run;
        }
    }
    let across = (rect[2] - rect[0]) as usize;
    (0..across * (rect[3] - rect[1]) as usize)
        .into_par_iter()
        .map(|i| {
            let (x, z) = (rect[0] + (i % across) as u32, rect[1] + (i / across) as u32);
            let (l, r) = ((x.saturating_sub(by) - x0) as usize, ((x + by + 1).min(x1) - x0) as usize);
            let (t, b) = ((z.saturating_sub(by) - z0) as usize, ((z + by + 1).min(z1) - z0) as usize);
            let wet = sums[b * w + r] + sums[t * w + l] - sums[t * w + r] - sums[b * w + l];
            (wet as f32 * 255.0 / ((r - l) * (b - t)) as f32).round() as u8
        })
        .collect()
}

/// Signed distance from heightmap vertices to the waterline: the sea-level contour of the
/// terrain mesh (each cell split along its (0,0)-(1,1) diagonal, as the mesh and
/// `mesh_height` are), in world units, positive under water and negative on land, saturating
/// at ±[`SHORE_REACH`]. Encoded for the shaders as 128 + 4 × distance (a quarter unit a step).
/// The vertices of `rect` (x0, z0, x1, z1), row by row, of a `width` × `height` map whose
/// heights are `heights` (all of them: a vertex's distance depends on the cells around it).
///
/// The shaders filter this bilinearly: across a coast the distance is about linear, so the
/// filtered field keeps both its zero on the mesh's waterline and its unit slope, where the
/// water depth over the ground's slope (what the shaders had before) runs away on flat
/// shelves just under the water.
pub(crate) fn shore_distances(width: u32, height: u32, heights: &[f32], sea: f32, rect: [u32; 4]) -> Vec<u8> {
    let (w, h) = (width as i32, height as i32);
    let level = |x: i32, z: i32| heights[(z * w + x) as usize] - sea;
    // The contour's segment across a triangle (corners in cells), if the water meets it.
    let segment = |tri: [(i32, i32); 3]| -> Option<(Vec2, Vec2)> {
        let mut ends = [Vec2::ZERO; 2];
        let mut found = 0;
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let (va, vb) = (level(a.0, a.1), level(b.0, b.1));
            if (va < 0.0) != (vb < 0.0) && found < 2 {
                let (pa, pb) = (Vec2::new(a.0 as f32, a.1 as f32), Vec2::new(b.0 as f32, b.1 as f32));
                ends[found] = pa + (pb - pa) * (va / (va - vb));
                found += 1;
            }
        }
        (found == 2).then_some((ends[0], ends[1]))
    };
    // (Each vertex on its own: a row at a time, on every core.)
    use rayon::prelude::*;
    let across = rect[2].saturating_sub(rect[0]) as usize;
    let mut out = vec![0u8; across * rect[3].saturating_sub(rect[1]) as usize];
    out.par_chunks_mut(across.max(1)).enumerate().for_each(|(row, out)| {
        let z = rect[1] as i32 + row as i32;
        for (out, x) in out.iter_mut().zip(rect[0] as i32..rect[2] as i32) {
            let wet = level(x, z) < 0.0;
            // Segments within reach lie in the 4 x 4 cells around the vertex, and only where
            // their corners are not all on one side.
            let (x0, x1, z0, z1) = ((x - 2).max(0), (x + 2).min(w - 1), (z - 2).max(0), (z + 2).min(h - 1));
            let mixed = (z0..=z1).any(|vz| (x0..=x1).any(|vx| (level(vx, vz) < 0.0) != wet));
            let mut best = SHORE_REACH;
            if mixed {
                let p = Vec2::new(x as f32, z as f32);
                for cz in z0..z1 {
                    for cx in x0..x1 {
                        let c = [(cx, cz), (cx + 1, cz), (cx + 1, cz + 1), (cx, cz + 1)];
                        for tri in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
                            if let Some((a, b)) = segment(tri) {
                                let ab = b - a;
                                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                                best = best.min(p.distance(a + ab * t) * 16.0);
                            }
                        }
                    }
                }
            }
            let d = if wet { best } else { -best };
            *out = (128.0 + d * 4.0).round().clamp(0.0, 255.0) as u8;
        }
    });
    out
}

/// Chebyshev distance in cells (1 = next to it, capped at `cap`) from every heightmap vertex
/// to the nearest vertex on the other side of sea level: the vertices next to one (1), then
/// how far each is from the nearest of those, along its row, then up and down its column
/// (the furthest of the two ways), each row on a core of its own.
fn shore_distance(wet: &[bool], w: usize, h: usize, cap: u8) -> Vec<u8> {
    use rayon::prelude::*;
    let at = |x: i64, z: i64| (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h).then(|| z as usize * w + x as usize);
    // (Next to a vertex on the other side.)
    let mut next = vec![false; w * h];
    next.par_chunks_mut(w.max(1)).enumerate().for_each(|(z, row)| {
        for (x, next) in row.iter_mut().enumerate() {
            let (x, z) = (x as i64, z as i64);
            let i = z as usize * w + x as usize;
            *next = (-1..=1).any(|dz| (-1..=1).any(|dx| at(x + dx, z + dz).is_some_and(|j| wet[j] != wet[i])));
        }
    });
    // (Nothing further than `cap` counts: it is `cap` away.)
    let far = cap as usize;
    let mut along = vec![cap; w * h];
    along.par_chunks_mut(w.max(1)).enumerate().for_each(|(z, row)| {
        let next = &next[z * w..(z + 1) * w];
        let mut last = None;
        for (x, along) in row.iter_mut().enumerate() {
            last = if next[x] { Some(x) } else { last };
            *along = last.map_or(far, |l| (x - l).min(far)) as u8;
        }
        let mut first = None;
        for (x, along) in row.iter_mut().enumerate().rev() {
            first = if next[x] { Some(x) } else { first };
            *along = (*along).min(first.map_or(far, |f| (f - x).min(far)) as u8);
        }
    });
    let mut d = vec![cap; w * h];
    d.par_chunks_mut(w.max(1)).enumerate().for_each(|(z, row)| {
        let rows = z.saturating_sub(far)..(z + far + 1).min(h);
        for (x, d) in row.iter_mut().enumerate() {
            *d = if next[z * w + x] {
                1
            } else {
                let nearest = rows.clone().map(|r| r.abs_diff(z).max(along[r * w + x] as usize)).min().unwrap_or(far);
                (nearest + 1).min(far) as u8
            };
        }
    });
    d
}

/// Per chunk (row-major, `CHUNK_CELLS` cells square): does any mesh vertex of the chunk lie
/// below sea level? `None` if no chunk does.
pub fn wet_chunks(field: &HeightField) -> Option<Vec<bool>> {
    if field.sea_level <= 0.0 || field.width == 0 || field.height == 0 {
        return None;
    }
    let (cx, cz) = (field.width.div_ceil(CHUNK_CELLS), field.height.div_ceil(CHUNK_CELLS));
    let mut wet = vec![false; (cx * cz) as usize];
    for z in 0..cz {
        for x in 0..cx {
            // The chunk's vertices span cells [c * CHUNK_CELLS, c * CHUNK_CELLS + CHUNK_CELLS].
            let below = (z * CHUNK_CELLS..=(z + 1) * CHUNK_CELLS).any(|vz| {
                (x * CHUNK_CELLS..=(x + 1) * CHUNK_CELLS).any(|vx| field.vertex(vx as i32, vz as i32) < field.sea_level)
            });
            wet[(z * cx + x) as usize] = below;
        }
    }
    wet.iter().any(|&w| w).then_some(wet)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the shore is, how it lies and what it is made of, from any vertex: the same whether
    /// the whole map is asked about or a part of it.
    #[test]
    fn shores_know_how_far_how_steep_and_of_what() {
        // Land in the west, sea in the east, a beach in the north and a cliff in the south.
        let (w, h) = (80u32, 80u32);
        let heights: Vec<f32> = (0..h)
            .flat_map(|z| {
                (0..w).map(move |x| {
                    let steep = if z < 40 { 2.0 } else { 20.0 };
                    (50.0 + (30.5 - x as f32) * steep).clamp(0.0, 255.0)
                })
            })
            .collect();
        // Sand along the northern shore before a meadow, grass down to the water in the south.
        let paint: Vec<[f32; 3]> = (0..h / 2)
            .flat_map(|z| (0..w / 2).map(move |x| if x >= 15 { [0.01, 0.03, 0.2] } else if z < 20 && x >= 13 { [0.6, 0.5, 0.3] } else { [0.05, 0.2, 0.03] }))
            .collect();
        let ground = ShoreGround { width: w, height: h, heights: &heights, sea: 50.0 };
        let all = shores(&ground, Some(&paint), [0, 0, w, h]);
        let at = |x: u32, z: u32| all.lie[(z * w + x) as usize];
        let of = |x: u32, z: u32| all.strand[(z * w + x) as usize];
        // The waterline runs through x = 30.5: 8 units from the vertices beside it.
        for z in [4, 74] {
            assert_eq!(at(31, z)[0], 128 + 4 * 8, "{z}");
            assert_eq!(at(30, z)[0], 128 - 4 * 8, "{z}");
            for n in 0..15 {
                assert_eq!(at(31 + n, z)[1] as u32, 8 + 16 * n, "{n} cells out to sea at {z}");
                assert_eq!(at(30 - n, z)[1] as u32, 8 + 16 * n, "{n} cells inland at {z}");
            }
            assert_eq!(at(60, z)[1], 255, "nothing near");
        }
        assert!(at(34, 8)[2] > 250, "a slope of an eighth is a beach: {}", at(34, 8)[2]);
        assert!(at(34, 70)[2] < 5, "one of more than one is a cliff: {}", at(34, 70)[2]);
        assert!((20..235).contains(&at(31, 40)[2]), "between them: {}", at(31, 40)[2]);
        // The strand: sand, and earth where the grass comes down to the water, never the sea's blue.
        let (sand, bank) = (of(36, 8), of(36, 70));
        assert!(sand[0] > 170 && sand[0] > sand[1] && sand[1] > sand[2], "sand: {sand:?}");
        assert!(bank[0] >= bank[1] && bank[1] > bank[2], "earth: {bank:?}");
        // How open the water is: a straight coast has it on one side; out at sea it is all there is.
        assert!((110..150).contains(&of(30, 40)[3]), "{}", of(30, 40)[3]);
        assert_eq!((of(79, 40)[3], of(2, 40)[3]), (255, 0));
        // Far from any shore: the map's low land (all of it, on this one, the sand and the meadow's edge).
        assert_eq!(of(79, 40)[..3], of(2, 40)[..3]);
        assert!(of(2, 40)[0] > of(2, 40)[2] && of(2, 40)[2] > 20, "{:?}", of(2, 40));
        // A part of it is as the whole has it.
        for rect in [[20, 30, 50, 60], [31, 40, 32, 41], [0, 0, 5, 80], [70, 70, 80, 80]] {
            let part = shores(&ground, Some(&paint), rect);
            assert_eq!(part.lie.len(), part.strand.len());
            for (k, v) in part.lie.iter().enumerate() {
                let (x, z) = (rect[0] + k as u32 % (rect[2] - rect[0]), rect[1] + k as u32 / (rect[2] - rect[0]));
                assert_eq!(*v, at(x, z), "{x}, {z} of {rect:?}");
                // (The colour of a strand counts where there is one.)
                if v[1] < 255 {
                    assert_eq!(part.strand[k], of(x, z), "{x}, {z} of {rect:?}");
                }
            }
            assert!(shores(&ground, None, rect).strand.is_empty());
        }
        // No sea, no shore; nor any where all is sea.
        for (level, expected) in [(60.0, [0, 255, 255]), (40.0, [255, 255, 255])] {
            let flat = shores(&ShoreGround { width: 8, height: 8, heights: &[level; 64], sea: 50.0 }, Some(&[[0.1; 3]; 16]), [0, 0, 8, 8]);
            assert!(flat.lie.iter().all(|v| *v == expected) && flat.strand.len() == 64);
        }
    }

    /// TA's coasts and its heights' differ: the sea, its shallows above all, is painted some cells up the
    /// beach. A strand is made of the sand beside that, or, where there is none as near, of what the
    /// map's low land is; never of the sea, nor of the two mixed to a grey.
    #[test]
    fn a_strand_is_not_made_of_the_sea_painted_over_it() {
        // A beach along x = 30.5, rising two units a cell.
        let (w, h) = (80u32, 80u32);
        let heights: Vec<f32> = (0..h).flat_map(|_| (0..w).map(|x| 50.0 + (30.5 - x as f32) * 2.0)).collect();
        let (deep, shallows, sand, meadow) = ([0.02, 0.05, 0.25], [0.15, 0.35, 0.5], [0.6, 0.5, 0.3], [0.05, 0.2, 0.03]);
        // (A tile two cells wide: in the north the shallows reach seven cells up the beach, in the south two.)
        let paint: Vec<[f32; 3]> = (0..h / 2)
            .flat_map(|z| {
                (0..w / 2).map(move |x| {
                    let rim = if z < 20 { 12 } else { 14 };
                    if x >= 20 { deep } else if x >= rim { shallows } else if x >= 8 { sand } else { meadow }
                })
            })
            .collect();
        let ground = ShoreGround { width: w, height: h, heights: &heights, sea: 50.0 };
        let all = shores(&ground, Some(&paint), [0, 0, w, h]);
        let own = sand.map(|v: f32| v.sqrt() * 255.0);
        for (place, z) in [("none of the sand near", 8), ("the sand two cells up", 70)] {
            for x in [24, 30, 31, 38] {
                let s = all.strand[(z * w + x) as usize];
                assert!((0..3).all(|k| (s[k] as f32 - own[k]).abs() < 12.0), "{place}, at {x}: {s:?}, not {own:?}");
            }
        }
        // (A sea as grey as its land has no hue to tell the two by: nothing is made up.)
        let grey = vec![[0.2; 3]; paint.len()];
        let s = shores(&ground, Some(&grey), [0, 0, w, h]).strand[(8 * w + 30) as usize];
        assert!(s[0].abs_diff(114) < 3 && s[0] == s[1] && s[1] == s[2], "{s:?}");
    }

    fn field(width: u32, height: u32, sea: f32, f: impl Fn(u32, u32) -> u8) -> HeightField {
        let heights = (0..height).flat_map(|z| (0..width).map(move |x| (x, z))).map(|(x, z)| f(x, z)).collect();
        HeightField { width, height, heights, sea_level: sea, display: Vec::new() }
    }

    fn floats(heights: &[u8]) -> Vec<f32> {
        heights.iter().map(|&v| v as f32).collect()
    }

    /// A 64x64-cell map: land (height 90, palette index 1) west of x = 32 cells, sea bed
    /// (height 10, index 2) east of it, sea level 50.
    fn beach_map(land_rgb: [u8; 3], water_rgb: [u8; 3]) -> (TntMap, Palette, HeightField) {
        let (w, h) = (64u32, 64u32);
        let heights: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| if x < 32 { 90 } else { 10 })).collect();
        let mut palette = Palette::default();
        palette.colors[1] = land_rgb;
        palette.colors[2] = water_rgb;
        let tiles = vec![Box::new([1u8; TILE_SIZE * TILE_SIZE]), Box::new([2u8; TILE_SIZE * TILE_SIZE])];
        // Tiles are 2x2 cells; ground at x < 32 cells is art x < 512 px = tile column < 16.
        let tile_map = (0..h / 2).flat_map(|_| (0..w / 2).map(|tx| if tx < 16 { 0u16 } else { 1 })).collect();
        let map = TntMap {
            width: w,
            height: h,
            sea_level: 50,
            tiles,
            tile_map,
            heights: heights.clone(),
            features: vec![ta_formats::tnt::FEATURE_NONE; (w * h) as usize],
            feature_names: Vec::new(),
            minimap: Default::default(),
            flags: Vec::new(),
        };
        let field = HeightField { width: w, height: h, heights, sea_level: 50.0, display: Vec::new() };
        (map, palette, field)
    }

    #[test]
    fn painted_sea_colours_are_measured_from_the_art() {
        let (map, palette, field) = beach_map([200, 190, 150], [20, 70, 120]);
        let painted = PaintedSea::measure(&map, &palette, &field).expect("sea is painted");
        let lut = srgb_to_linear_lut();
        let lin = |c: [u8; 3]| c.map(|v| lut[v as usize]);
        let shore = painted.shore.expect("distinct beach");
        for (got, want) in painted.sea.iter().zip(lin([20, 70, 120])).chain(shore.iter().zip(lin([200, 190, 150]))) {
            assert!((got - want).abs() < 1e-4, "{painted:?}");
        }
        assert_eq!(painted.fluid, Fluid::Water);
        // Water and beach painted alike: the painted edge cannot be located, the sea still can.
        let (map, palette, field) = beach_map([60, 70, 80], [62, 70, 84]);
        let painted = PaintedSea::measure(&map, &palette, &field).expect("sea is painted");
        assert!(painted.shore.is_none());
    }

    #[test]
    fn shallow_seas_are_still_measured() {
        // Cluster Freak: a mist sea painted on a bed at height 0 under a sea level of 10, so no
        // water is deep. Its mist must still be measured (unmeasured, the sea would be taken
        // for water, and the map's lava world flag would turn that into lava).
        let (map, palette, mut field) = beach_map([69, 73, 94], [220, 241, 254]);
        for h in field.heights.iter_mut().filter(|h| **h < 50) {
            *h = 0;
        }
        field.sea_level = 10.0;
        let painted = PaintedSea::measure(&map, &palette, &field).expect("a shallow sea is measured");
        assert_eq!(painted.fluid, Fluid::Void);
        assert!(painted.shore.is_some(), "the slate rock beside the mist is measured too");
    }

    /// A lake of lava in one sheet, half of it lying at the sea's very level, is lava all over (a chunk with nothing under the
    /// level was drawn dry); water at its level is the wet edge of the land, as it was.
    #[test]
    fn lava_lying_at_its_level_is_drawn_as_lava() {
        for (rgb, fluid, whole) in [([255, 60, 10], Fluid::Lava, true), ([20, 70, 120], Fluid::Water, false)] {
            let (mut map, palette, _) = beach_map([90, 80, 70], rgb);
            // (The southern half of the sea bed: two chunks, which share their vertices of row 32 with the northern two.)
            for (i, h) in map.heights.iter_mut().enumerate().filter(|(_, h)| **h < 50) {
                if i / 64 >= CHUNK_CELLS as usize { *h = 50 }
            }
            let (sea_level, painted) = drawn_sea(&map, &palette);
            assert_eq!(painted.expect("the sea is painted").fluid, fluid);
            assert!((50.0..51.0).contains(&sea_level), "nothing else goes under: {sea_level}");
            let field = HeightField { width: 64, height: 64, heights: map.heights.clone(), sea_level, display: Vec::new() };
            let wet = wet_chunks(&field).expect("some of it is under the level");
            assert_eq!(wet, [true, true, whole, whole], "{fluid:?}, the deep half and the one at its level");
        }
        let (mut dry, palette, _) = beach_map([90, 80, 70], [255, 60, 10]);
        dry.sea_level = 0;
        assert_eq!(drawn_sea(&dry, &palette).0, 0.0, "a map without a sea has none");
    }

    #[test]
    fn electric_seas_are_graded_and_natural_ones_kept() {
        let lut = srgb_to_linear_lut();
        let lin = |c: [u8; 3]| c.map(|v| lut[v as usize]);
        // Brain Coral's royal blue: graded to a deep blue of the same hue.
        let brain = lin([42, 76, 225]);
        assert!(paint_fill(brain) > 0.99);
        let (hue, sat, value) = hsv(graded_sea(brain));
        let (hue0, _, _) = hsv(brain);
        assert!((hue - hue0).abs() < 3.0 && (sat - 0.72).abs() < 0.03 && (value - 0.45).abs() < 0.03, "{hue} {sat} {value}");
        // Every other stock sea is left as painted.
        for c in [[31, 81, 124], [13, 53, 90], [4, 50, 34], [23, 25, 45], [5, 17, 6], [57, 44, 105], [110, 67, 133]] {
            assert_eq!(paint_fill(lin(c)), 0.0, "{c:?}");
            assert_eq!(graded_sea(lin(c)), lin(c));
        }
    }

    #[test]
    fn fluids_are_classified_like_the_stock_worlds() {
        // Mean painted sea colours (sRGB) measured on the GOG maps.
        let lut = srgb_to_linear_lut();
        let lin = |c: [u8; 3]| c.map(|v| lut[v as usize]);
        let cases = [
            ([31, 81, 124], Fluid::Water),   // archipelago (Coast To Coast)
            ([42, 76, 225], Fluid::Water),   // green planet, ice
            ([13, 53, 90], Fluid::Water),    // lush
            ([4, 50, 34], Fluid::Water),     // acid
            ([23, 25, 45], Fluid::Water),    // crystal
            ([5, 17, 6], Fluid::Water),      // metal
            ([57, 44, 105], Fluid::Water),   // red planet
            ([110, 67, 133], Fluid::Water),  // red planet (Raid on Vetes)
            ([180, 29, 0], Fluid::Lava),     // lava worlds
            ([220, 241, 254], Fluid::Void),  // slate worlds' mist
        ];
        for (rgb, fluid) in cases {
            assert_eq!(Fluid::classify(lin(rgb)), fluid, "{rgb:?}");
        }
    }

    /// What lies exactly at the level of the sea on every installed map (`TA_TEST_LAVA=1`: on lava worlds alone): how many cells,
    /// how many of them painted as the sea, as the shore, and as the shore well away from it (`cargo test --release -p ta_render --lib
    /// what_lies_at_the_seas_level -- --ignored --nocapture`).
    #[test]
    #[ignore = "surveys every map of the install"]
    fn what_lies_at_the_seas_level() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        vfs.mount_builtin();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let lut = srgb_to_linear_lut();
        let root: Vec<Vec3> = (0..=255u8).map(|i| sqrt3(Vec3::from(palette.rgb(i).map(|c| lut[c as usize])))).collect();
        let lava_only = std::env::var("TA_TEST_LAVA").is_ok();
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        println!("{:<44} {:<14} {:>5} {:>4} {:>6} {:>7} {:>7} {:>7} {:>7}", "map", "planet", "lava", "sea", "sea is", "at it", "as sea", "as land", "far");
        for path in maps {
            let Some(map) = vfs.read_opt(&path).and_then(|b| TntMap::parse(&b).ok()) else { continue };
            let ota = vfs.read_opt(&path.replace(".tnt", ".ota")).map(|b| String::from_utf8_lossy(&b).to_ascii_lowercase()).unwrap_or_default();
            let word = |key: &str| ota.split(key).nth(1).and_then(|rest| rest.trim_start().strip_prefix('=')).and_then(|v| v.split(';').next()).unwrap_or("-").trim().to_owned();
            let lava = word("lavaworld") == "1";
            if lava_only && !lava || map.sea_level == 0 { continue }
            let (w, h) = (map.width as usize, map.height as usize);
            let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: map.sea_level as f32, display: Vec::new() };
            let Some(painted) = PaintedSea::measure(&map, &palette, &field) else { continue };
            let Some(shore) = painted.shore else { continue };
            let (sea, shore) = (sqrt3(Vec3::from(painted.sea)), sqrt3(Vec3::from(shore)));
            let under: Vec<bool> = map.heights.iter().map(|&v| (v as i32) < map.sea_level).collect();
            let away = shore_distance(&under, w, h, 6);
            let (mut at, mut as_sea, mut far) = (0, 0, 0);
            let mut example = None;
            for k in (0..w * h).filter(|&k| map.heights[k] as i32 == map.sea_level && map.features[k] != ta_formats::tnt::FEATURE_VOID) {
                let (x, z) = (k % w * 16 + 8, (k / w * 16 + 8) as i32 - map.sea_level / 2);
                if z < 8 { continue }
                let of = |x: usize, z: usize| {
                    let tile = map.tile_map.get(z / TILE_SIZE * (w / 2) + x / TILE_SIZE).and_then(|&t| map.tiles.get(t as usize))?;
                    Some(root[tile[z % TILE_SIZE * TILE_SIZE + x % TILE_SIZE] as usize])
                };
                let mean = (0..64).filter_map(|i| of(x - 7 + i % 8 * 2, z as usize - 7 + i / 8 * 2)).sum::<Vec3>() / 64.0;
                at += 1;
                if (mean - shore).dot(sea - shore) > 0.5 * (sea - shore).length_squared() {
                    as_sea += 1;
                } else if away[k] >= 3 {
                    far += 1;
                    example.get_or_insert((k % w * 16, k / w * 16));
                }
            }
            if at > 0 {
                println!("{:<44} {:<14} {:>5} {:>4} {:>6} {at:>7} {as_sea:>7} {:>7} {far:>7} {}", path.trim_start_matches("maps/"), word("planet"), lava as u8, map.sea_level, format!("{:?}", painted.fluid), at - as_sea, example.map_or(String::new(), |e| format!("{e:?}")));
            }
        }
    }

    /// Every installed map whose sea is painted as lava, or whose file says its sea is (`lavaworld`), and those with glowing ground
    /// above the level of their sea: what its file says, how many cells lie under it, and how many painted red-hot do not
    /// (`cargo test --release -p ta_render --lib the_lava_of_every_installed_map -- --ignored --nocapture`; `TA_TEST_MOD=<absolute mod
    /// folder>` a mod's maps alone).
    #[test]
    #[ignore = "surveys every map of the install"]
    fn the_lava_of_every_installed_map() {
        let mut vfs = ta_vfs::Vfs::new();
        if let Ok(folder) = std::env::var("TA_TEST_MOD") {
            vfs.mount_mod_dir(std::path::Path::new(&folder), "mod").unwrap();
        } else {
            let Ok(install) = ta_vfs::install::discover(None) else { return };
            vfs.mount_game_dir(&install.root, "original").unwrap();
            vfs.mount_builtin();
        }
        let original = {
            let mut game = ta_vfs::Vfs::new();
            let Ok(install) = ta_vfs::install::discover(None) else { return };
            game.mount_game_dir(&install.root, "original").unwrap();
            game
        };
        let palette = Palette::parse(&original.read("palettes/palette.pal").unwrap()).unwrap();
        // (A glow of lava: red, or orange to yellow, bright and strong.)
        let hot: Vec<bool> = (0..=255u8)
            .map(|i| {
                let [r, g, b] = palette.rgb(i).map(i32::from);
                r > 130 && r > b * 3 && r - g > 50 && b < 90
            })
            .collect();
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        println!("{:<44} {:<14} {:>5} {:>4} {:>6} {:>8} {:>8} {:>8}", "map", "planet", "lava", "sea", "sea is", "wet", "hot wet", "hot dry");
        for path in maps {
            let Some(map) = vfs.read_opt(&path).and_then(|b| TntMap::parse(&b).ok()) else { continue };
            let ota = vfs.read_opt(&path.replace(".tnt", ".ota")).map(|b| String::from_utf8_lossy(&b).to_ascii_lowercase()).unwrap_or_default();
            let word = |key: &str| ota.split(key).nth(1).and_then(|rest| rest.trim_start().strip_prefix('=')).and_then(|v| v.split(';').next()).unwrap_or("-").trim().to_owned();
            let (w, h) = (map.width as usize, map.height as usize);
            let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), sea_level: map.sea_level as f32, display: Vec::new() };
            let painted = PaintedSea::measure(&map, &palette, &field);
            let (mut wet, mut hot_wet, mut hot_dry) = (0, 0, 0);
            let mut glowing = vec![false; w * h];
            for (k, &height) in map.heights.iter().enumerate() {
                let (x, z) = (k % w * 16 + 8, (k / w * 16 + 8) as i32 - height as i32 / 2);
                let under = (height as i32) < map.sea_level;
                wet += under as usize;
                if z < 0 || map.features[k] == ta_formats::tnt::FEATURE_VOID {
                    continue;
                }
                let of = |x: usize, z: usize| {
                    let tile = map.tile_map.get(z / TILE_SIZE * (w / 2) + x / TILE_SIZE).and_then(|&t| map.tiles.get(t as usize))?;
                    Some(tile[z % TILE_SIZE * TILE_SIZE + x % TILE_SIZE])
                };
                let glow = (0..16).filter(|i| of(x - 6 + i % 4 * 4, (z - 6).max(0) as usize + i / 4 * 4).is_some_and(|c| hot[c as usize])).count();
                glowing[k] = glow >= 9;
                if glow >= 9 {
                    if under { hot_wet += 1 } else { hot_dry += 1 }
                }
            }
            // (Glowing ground well away from the lava that bars the way: its biggest patch, and where.)
            let far = {
                let bars = |k: usize| (map.heights[k] as i32) < map.sea_level || map.features[k] == ta_formats::tnt::FEATURE_VOID;
                let wet: Vec<bool> = (0..w * h).map(bars).collect();
                let away = shore_distance(&wet, w, h, 6);
                let mut seen = vec![false; w * h];
                let mut best = (0usize, 0usize);
                let mut all = 0;
                let lit = |k: usize| glowing[k] && !wet[k] && away[k] >= 2;
                for from in (0..w * h).filter(|&k| lit(k)) {
                    all += 1;
                    if std::mem::replace(&mut seen[from], true) { continue }
                    let (mut list, mut at) = (vec![from], 0);
                    while let Some(&k) = list.get(at) {
                        at += 1;
                        for (dx, dz) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                            let (x, z) = ((k % w) as i64 + dx, (k / w) as i64 + dz);
                            if x < 0 || z < 0 || x >= w as i64 || z >= h as i64 { continue }
                            let n = z as usize * w + x as usize;
                            if lit(n) && !std::mem::replace(&mut seen[n], true) { list.push(n) }
                        }
                    }
                    if list.len() > best.0 { best = (list.len(), list[list.len() / 2]) }
                }
                format!("{all:>6} {:>5} at {},{}", best.0, best.1 % w * 16, best.1 / w * 16)
            };
            let lava = word("lavaworld");
            if lava == "1" || painted.is_some_and(|p| p.fluid == Fluid::Lava) || (hot_wet + hot_dry) * 500 > w * h {
                let fluid = painted.map_or("-".into(), |p| format!("{:?}", p.fluid));
                println!("{:<44} {:<14} {lava:>5} {:>4} {fluid:>6} {wet:>8} {hot_wet:>8} {hot_dry:>8} {far}", path.trim_start_matches("maps/"), word("planet"), map.sea_level);
            }
        }
    }

    #[test]
    fn shore_distances_measure_to_the_mesh_waterline() {
        // Land at 90 west of vertex column 32, sea bed at 10 from it, sea level 50: the mesh
        // meets the water half way between columns 31 and 32.
        let f = field(64, 8, 50.0, |x, _| if x < 32 { 90 } else { 10 });
        let all = [0, 0, 64, 8];
        let d = shore_distances(64, 8, &floats(&f.heights), 50.0, all);
        let at = |x: usize| (d[4 * 64 + x] as f32 - 128.0) / 4.0;
        assert_eq!(at(32), 8.0, "half a cell out to sea");
        assert_eq!(at(31), -8.0, "half a cell up the beach");
        assert_eq!(at(33), 24.0);
        assert_eq!(at(36), 31.75, "saturated out at sea");
        assert_eq!(at(10), -32.0, "saturated inland");
        // A gentle shelf: the depth over the slope would put this vertex 200 units out.
        let f = field(64, 8, 50.0, |x, _| if x < 32 { 51 } else { 49 });
        let d = shore_distances(64, 8, &floats(&f.heights), 50.0, all);
        assert_eq!((d[4 * 64 + 33] as f32 - 128.0) / 4.0, 24.0);
        // A window of the map gives the same values as the whole map.
        let f = field(40, 40, 50.0, |x, z| if (x as i32 - 20).pow(2) + (z as i32 - 18).pow(2) < 60 { 80 } else { 20 });
        let whole = shore_distances(40, 40, &floats(&f.heights), 50.0, [0, 0, 40, 40]);
        let part = shore_distances(40, 40, &floats(&f.heights), 50.0, [10, 12, 30, 25]);
        for z in 12..25 {
            assert_eq!(&part[(z - 12) * 20..(z - 12) * 20 + 20], &whole[z * 40 + 10..z * 40 + 30]);
        }
    }

    /// The distances as the two-pass transform found them (each vertex relaxed from those it
    /// had passed, forwards, then backwards).
    fn shore_distance_in_two_passes(wet: &[bool], w: usize, h: usize, cap: u8) -> Vec<u8> {
        let at = |x: i64, z: i64| (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h).then(|| z as usize * w + x as usize);
        let mut d = vec![cap; w * h];
        for z in 0..h as i64 {
            for x in 0..w as i64 {
                let i = at(x, z).unwrap_or(0);
                let differs = (-1..=1).any(|dz| (-1..=1).any(|dx| at(x + dx, z + dz).is_some_and(|j| wet[j] != wet[i])));
                if differs {
                    d[i] = 1;
                }
            }
        }
        let mut relax = |x: i64, z: i64, neighbours: [(i64, i64); 4]| {
            let i = at(x, z).unwrap_or(0);
            for (dx, dz) in neighbours {
                if let Some(j) = at(x + dx, z + dz) {
                    d[i] = d[i].min(d[j].saturating_add(1));
                }
            }
        };
        for z in 0..h as i64 {
            for x in 0..w as i64 {
                relax(x, z, [(-1, 0), (-1, -1), (0, -1), (1, -1)]);
            }
        }
        for z in (0..h as i64).rev() {
            for x in (0..w as i64).rev() {
                relax(x, z, [(1, 0), (1, 1), (0, 1), (-1, 1)]);
            }
        }
        d
    }

    /// Found row by row, then column by column, the distances are the two passes': on seas and
    /// lands of every shape and size, a vertex to a map and a line to a grid, with every cap.
    #[test]
    fn shore_distances_by_rows_and_columns_are_the_two_passes() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (w, h) in [(0usize, 0usize), (1, 1), (1, 7), (7, 1), (2, 3), (16, 9), (40, 33), (97, 61)] {
            let mut grids: Vec<Vec<bool>> = [0, 3, 30, 50, 70, 97, 100].iter().map(|&share| (0..w * h).map(|_| random() % 100 < share).collect()).collect();
            grids.push((0..w * h).map(|i| (i % w.max(1)) * 3 < w).collect());
            grids.push((0..w * h).map(|i| (i % w.max(1) + i / w.max(1)) % 2 == 0).collect());
            grids.push((0..w * h).map(|i| (i % w.max(1)).abs_diff(w / 2) + (i / w.max(1)).abs_diff(h / 2) < 5).collect());
            for wet in &grids {
                for cap in [0, 1, 2, 3, 6, 9, 255] {
                    assert_eq!(shore_distance(wet, w, h, cap), shore_distance_in_two_passes(wet, w, h, cap), "{w}x{h}, cap {cap}: {wet:?}");
                }
            }
        }
    }

    #[test]
    fn shore_distance_counts_cells_to_the_other_side() {
        // One wet column at x = 3 in a 7x3 grid.
        let wet: Vec<bool> = (0..3).flat_map(|_| (0..7).map(|x| x == 3)).collect();
        let d = shore_distance(&wet, 7, 3, 6);
        assert_eq!(&d[0..7], &[3, 2, 1, 1, 1, 2, 3]);
    }

    #[test]
    fn dry_maps_have_no_water() {
        assert!(wet_chunks(&field(64, 64, 0.0, |_, _| 0)).is_none(), "sea level 0 means no water");
        assert!(wet_chunks(&field(64, 64, 40.0, |_, _| 50)).is_none(), "all ground above the sea");
    }

    #[test]
    fn only_chunks_touching_low_ground_are_wet() {
        // 96x64 cells = 3x2 chunks; a lake in the middle of chunk (1, 1).
        let f = field(96, 64, 40.0, |x, z| if (44..52).contains(&x) && (40..50).contains(&z) { 10 } else { 60 });
        let wet = wet_chunks(&f).unwrap();
        assert_eq!(wet, vec![false, false, false, false, true, false]);
        // A lake cell on a chunk border marks both neighbours (they share the vertex row).
        let f = field(96, 64, 40.0, |x, z| if x == 32 && z == 10 { 10 } else { 60 });
        let wet = wet_chunks(&f).unwrap();
        assert_eq!(wet, vec![true, true, false, false, false, false]);
    }
}
