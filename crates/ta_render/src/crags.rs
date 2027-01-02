//! The rock that stands out of a map's hills. TA's ground has one height every sixteen units, so that a cliff on it is a
//! smooth slope with rock painted on: seen from near, a slide. Crags of our own (original models, `features/crags.glb`, by
//! `tools/features/crags.py`) are set into those slopes as a battle loads (the game's crags.rs says where), blocks and
//! ledges and broken stone, one over another where a cliff is high.
//!
//! They are drawn by the ground's own shader (`ROCKWORK` in terrain.wgsl): each place of a crag takes its colour from the
//! hill behind it, whatever the world, the hour and the weather, and its light, its grain and the moss on its ledges from
//! its own shape. Only what the eye sees changes: the battle goes by TA's heights as ever, and they stand where its units
//! do not go. The plain ground lies behind them all the same. As the camera rises they go back into their hills, and the
//! cliffs are the painted ones again.

use std::ops::Range;
use std::sync::{Arc, LazyLock};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::compiling::Pipelines;
use crate::camera::shadow_caster_offset;
use crate::foliage::LODS;
use crate::gpu::CheckedBufferInit;
use crate::kept::clip_planes;
use crate::terrain::{GroundKind, Sea};
use crate::util::Later;

/// The side (world units) of a square of the map whose crags are looked at together.
const SQUARE: f32 = 256.0;

/// From how many pixels a world unit on, at the crag, its finer meshes are drawn: a coarser one is within a pixel or so of
/// it there (`THIN` in crags.py).
const FINE: [f32; LODS - 1] = [1.3, 0.55];

/// How high (pixels) a crag is on the screen when it begins to come out of its hill, and when it stands there whole.
const COMES: (f32, f32) = (7.0, 14.0);

/// How much of its height one that is still in its hill stands lower, and how far back it is (units of its model's).
pub const SINKS: f32 = 0.35;
const RETIRES: f32 = 26.0;

/// A model of the crags' kit, in its own units: y up, its foot's middle at the origin, its front towards +z and its back in
/// the hill.
pub struct CragModel {
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Some of its points.
    pub points: Vec<Vec3>,
    lods: [(i32, Range<u32>); LODS],
}

/// How far before its middle a model's front stands (crags.py).
pub const FRONT: f32 = 9.0;

/// A crag in its place.
#[derive(Clone, Copy, Debug)]
pub struct Crag {
    /// Its place among [`Crags::models`].
    pub model: u16,
    /// Where its foot's middle is.
    pub at: Vec3,
    /// The way the hill falls there (a unit vector, world x and z), which it faces.
    pub down: Vec2,
    /// The model stretched across, up and out.
    pub scale: Vec3,
    /// How much its tops rise for a unit back into the hill, from its front on ([`FRONT`], stretched): it lies with a slope.
    pub lean: f32,
    /// How high it stands in all, its back with it.
    pub tall: f32,
    /// The hill's foot and its brink along that way: where, and how high.
    pub foot: (Vec2, f32),
    pub brink: (Vec2, f32),
}

/// A crag as the card has it (`Crag` in crags.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Set {
    at: [f32; 3],
    yaw: f32,
    scale: [f32; 3],
    steep: f32,
    foot: [f32; 2],
    brink: [f32; 2],
    low: f32,
    high: f32,
    lean: f32,
    tall: f32,
}

/// What the shader goes by (`Crags` there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Uniform {
    eye: [f32; 4],
    comes: [f32; 4],
}

/// From where the crags are seen, and how far they have come out of their hills.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CragsSeen {
    pub eye: Vec3,
    /// World units a pixel spans, one unit from the eye.
    pub pixel: f32,
    /// How far they have come out as the view came near, 0 to 1; each does on its own as well, by how large it looks.
    pub out: f32,
}

impl CragsSeen {
    /// How far one `tall` high at `at` still is in its hill: 1, all of it, to 0, it stands there whole. (`crag_point` in
    /// crags.wgsl.)
    pub fn back(&self, at: Vec3, tall: f32) -> f32 {
        let t = ((tall / (self.pixel * self.eye.distance(at)).max(1e-4) - COMES.0) / (COMES.1 - COMES.0)).clamp(0.0, 1.0);
        1.0 - self.out * t * t * (3.0 - 2.0 * t)
    }

    /// Where the middle of `crag`'s foot is drawn.
    pub fn foot(&self, crag: &Crag) -> Vec3 {
        let back = self.back(crag.at, crag.tall);
        crag.at - Vec3::new(crag.down.x * RETIRES * crag.scale.z, SINKS * crag.tall, crag.down.y * RETIRES * crag.scale.z) * back
    }
}

/// How a frame sees them.
pub(crate) struct CragView {
    pub seen: CragsSeen,
    pub view_proj: Mat4,
    /// Towards the sun or the moon, where they cast shadows.
    pub light: Option<Vec3>,
}

/// What a crag is looked at by: a ball round it, and which it is.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// Whether it stands there ([`Crags::stands`]).
    there: bool,
    middle: Vec3,
    radius: f32,
    /// How large it is beside its model (its meshes' detail grows with it).
    large: f32,
    tall: f32,
    model: u16,
    /// Whether it stands on dry land, with no water near ([`Crags::tell`]).
    dry: bool,
}

/// The crags of a square of the map: theirs in the list, and the box round them.
#[derive(Clone, Debug)]
struct Square {
    crags: Range<u32>,
    low: Vec3,
    high: Vec3,
}

/// Crags of one mesh drawn together: its index range and first vertex, and their places among the frame's.
#[derive(Clone, Debug, PartialEq)]
struct Batch {
    mesh: usize,
    slots: Range<u32>,
}

/// The kinds of ground they are drawn as: on dry land, and by the sea without and with its shores drawn.
const KINDS: [Sea; 3] = [Sea::None, Sea::Any, Sea::Drawn];

/// The frame's: those in the picture on dry land and by the sea, and those out of it whose shadows may fall into it.
type Order = [Vec<(u32, u32)>; 3];

struct Made {
    /// Their depth in the scene; and all of them, of [`KINDS`].
    depth: wgpu::RenderPipeline,
    scene: [wgpu::RenderPipeline; KINDS.len()],
    prepass: Option<wgpu::RenderPipeline>,
    shadow: wgpu::RenderPipeline,
}

pub struct Crags {
    pub models: Vec<CragModel>,
    device: wgpu::Device,
    made: Arc<Later<Made>>,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    group: Option<wgpu::BindGroup>,
    squares: Vec<Square>,
    looks: Vec<Look>,
    /// Where in the list each crag is, as they were given ([`Crags::set`]).
    places: Vec<u32>,
    /// The places of those drawn this frame in the list, mesh by mesh.
    slots: wgpu::Buffer,
    batches: [Vec<Batch>; 3],
    order: Order,
    /// The lowest their shadows fall.
    lowest: f32,
    /// What they were told by, where they stand ([`Crags::tell`]).
    told: Option<u32>,
}

const VERTICES: [wgpu::VertexBufferLayout<'static>; 2] = [
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<crate::foliage::Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Unorm8x4, offset: 24, shader_location: 2 },
        ],
    },
    wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Instance, attributes: &[wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 0, shader_location: 3 }] },
];

/// The shader of the ground with the crags.
pub(crate) fn source(kind: GroundKind) -> String {
    crate::terrain::shader_with(kind, true)
}

/// The kit's models, without a graphics card (the game sets them into its hills).
pub fn models() -> anyhow::Result<Vec<CragModel>> {
    Ok(read()?.0)
}

fn read() -> anyhow::Result<(Vec<CragModel>, Vec<crate::foliage::Vertex>, Vec<u32>)> {
    let (models, vertices, indices) = crate::foliage::parse(&crate::foliage::feature_file("crags.glb", include_bytes!("../features/crags.glb")), &crate::foliage::SCENERY)?;
    let models = models.into_iter().map(|m| CragModel { lods: std::array::from_fn(|k| m.opaque(k)), name: m.name, width: m.width, height: m.height, points: m.points }).collect();
    Ok((models, vertices, indices))
}

impl Crags {
    pub(crate) fn new(device: &wgpu::Device, frame: &wgpu::BindGroupLayout, terrain: &wgpu::BindGroupLayout, detail: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> anyhow::Result<Crags> {
        let (models, vertices, indices) = read()?;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crags"),
            entries: &[entry(0, wgpu::BufferBindingType::Uniform), entry(1, wgpu::BufferBindingType::Storage { read_only: true })],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("crags"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(detail), Some(&layout)],
            immediate_size: 0,
        });
        let made = {
            let (device, pl) = (device.clone(), pl.clone());
            Arc::new(Later::new(Box::new(move || Made::new(&device, &pl, hdr, samples)) as Box<dyn FnOnce() -> _ + Send>))
        };
        let buffer = |label, contents: &[u8], usage| device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        Ok(Crags {
            device: device.clone(),
            made,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("crags' view"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            vertices: buffer("crags' vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("crags' indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            models,
            group: None,
            squares: Vec::new(),
            looks: Vec::new(),
            places: Vec::new(),
            slots: Self::room(device, 1),
            batches: Default::default(),
            order: Default::default(),
            lowest: 0.0,
            told: None,
        })
    }

    fn room(device: &wgpu::Device, slots: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("crags drawn"), size: slots.max(1) as u64 * 4, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    /// The crags of another map (none: it has none), whose lowest ground, or its sea's level, is `lowest`.
    pub(crate) fn set(&mut self, crags: &[Crag], lowest: f32) {
        self.squares.clear();
        self.looks.clear();
        self.places = vec![u32::MAX; crags.len()];
        self.batches = Default::default();
        self.lowest = lowest;
        self.told = None;
        self.group = None;
        if crags.is_empty() {
            return;
        }
        let square = |c: &Crag| ((c.at.z / SQUARE).floor() as i32, (c.at.x / SQUARE).floor() as i32);
        let mut order: Vec<(usize, &Crag)> = crags.iter().enumerate().filter(|(_, c)| (c.model as usize) < self.models.len()).collect();
        order.sort_by_key(|(_, c)| square(c));
        let mut sets = Vec::with_capacity(order.len());
        let mut last = None;
        for (i, c) in order {
            self.places[i] = sets.len() as u32;
            let model = &self.models[c.model as usize];
            let size = Vec3::new(model.width * c.scale.x, c.tall, 46.0 * c.scale.z);
            let look = Look { there: true, middle: c.at + Vec3::Y * (0.5 * size.y), radius: 0.5 * size.length() + 4.0, large: c.scale.element_sum() / 3.0, tall: size.y, model: c.model, dry: false };
            if last != Some(square(c)) {
                last = Some(square(c));
                self.squares.push(Square { crags: self.looks.len() as u32..self.looks.len() as u32, low: Vec3::INFINITY, high: Vec3::NEG_INFINITY });
            }
            if let Some(s) = self.squares.last_mut() {
                s.crags.end += 1;
                s.low = s.low.min(look.middle - look.radius);
                s.high = s.high.max(look.middle + look.radius);
            }
            self.looks.push(look);
            let steep = (c.brink.1 - c.foot.1) / c.brink.0.distance(c.foot.0).max(1.0);
            sets.push(Set {
                at: c.at.to_array(),
                yaw: c.down.x.atan2(c.down.y),
                scale: c.scale.to_array(),
                steep,
                foot: c.foot.0.to_array(),
                brink: c.brink.0.to_array(),
                low: c.foot.1,
                high: c.brink.1,
                lean: c.lean,
                tall: size.y,
            });
        }
        let list = self.device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("crags"), contents: bytemuck::cast_slice(&sets), usage: wgpu::BufferUsages::STORAGE });
        self.slots = Self::room(&self.device, sets.len());
        self.group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crags"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: list.as_entire_binding() }],
        }));
    }

    /// Whether the `crag`th of those it was given stands there: one gives way to what is built on it.
    pub(crate) fn stands(&mut self, crag: usize, there: bool) {
        if let Some(look) = self.places.get(crag).and_then(|&place| self.looks.get_mut(place as usize)) {
            look.there = there;
        }
    }

    /// Tells which stand on dry land, by whether all of it within so far of a place is; `told`, how often that changed
    /// before ([`crate::terrain::TerrainGpu::told`]).
    pub(crate) fn tell(&mut self, told: u32, dry: impl Fn(Vec2, f32) -> bool) {
        if self.told != Some(told) {
            self.told = Some(told);
            for look in &mut self.looks {
                look.dry = dry(Vec2::new(look.middle.x, look.middle.z), look.radius);
            }
        }
    }

    /// Whether the map has any.
    pub(crate) fn any(&self) -> bool {
        self.group.is_some()
    }

    /// Whether what draws them is there.
    pub(crate) fn made(&self) -> bool {
        LazyLock::get(&*self.made).is_some()
    }

    /// What makes it, on whatever thread it is called.
    pub(crate) fn maker(&self) -> impl FnOnce() + Send + 'static {
        let made = self.made.clone();
        move || {
            LazyLock::force(&*made);
        }
    }

    /// Lists the crags seen this frame; whether there are any.
    pub(crate) fn prepare(&mut self, queue: &wgpu::Queue, view: &CragView) -> bool {
        self.batches = Default::default();
        let CragsSeen { eye, pixel, out } = view.seen;
        if self.group.is_none() || !self.made() {
            return false;
        }
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform { eye: [eye.x, eye.y, eye.z, pixel], comes: [out, COMES.0, COMES.1, 0.0] }));
        see(&self.squares, &self.looks, view, self.lowest, &mut self.order);
        let meshes = self.models.len() * LODS;
        let mut slots = vec![0u32; self.order.iter().map(Vec::len).sum()];
        let mut first = 0;
        for (order, batches) in self.order.iter().zip(&mut self.batches) {
            batch(order, meshes, first, batches);
            first += order.len() as u32;
            // (Each mesh's one after another, the nearest first.)
            let mut next: Vec<u32> = vec![0; meshes];
            for b in &*batches {
                next[b.mesh] = b.slots.start;
            }
            for &(mesh, crag) in order {
                let at = &mut next[mesh as usize];
                slots[*at as usize] = crag;
                *at += 1;
            }
        }
        if slots.is_empty() {
            return false;
        }
        queue.write_buffer(&self.slots, 0, bytemuck::cast_slice(&slots));
        true
    }

    fn draw_with<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline, [terrain, detail]: [&'a wgpu::BindGroup; 2], batches: &[Batch], coarser: usize) {
        let Some(group) = self.group.as_ref().filter(|_| !batches.is_empty()) else { return };
        pass.set_pipeline(pipeline);
        for (k, group) in [terrain, detail, group].into_iter().enumerate() {
            pass.set_bind_group(k as u32 + 1, group, &[]);
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.slots.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for b in batches {
            let (model, lod) = (b.mesh / LODS, b.mesh % LODS);
            let (base, range) = &self.models[model].lods[(lod + coarser).min(LODS - 1)];
            pass.draw_indexed(range.clone(), *base, b.slots.clone());
        }
    }

    fn drawn(&self) -> Option<&Made> {
        LazyLock::get(&*self.made).filter(|_| self.batches[..2].iter().any(|b| !b.is_empty()))
    }

    /// Their depth in the scene, before anything else of it: the ground behind them is then not shaded, and once the
    /// ground is there as well, [`Crags::draw`] shades each place that is seen once, and nothing of what is in the hill.
    /// (Shading is what they cost.)
    pub(crate) fn draw_depth<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, groups: [&'a wgpu::BindGroup; 2]) {
        if let Some(made) = self.drawn() {
            for batches in &self.batches[..2] {
                self.draw_with(pass, &made.depth, groups, batches, 0);
            }
        }
    }

    /// Draws them; with `shores`, those by the sea with its shores drawn.
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, groups: [&'a wgpu::BindGroup; 2], shores: bool) {
        if let Some(made) = self.drawn() {
            self.draw_with(pass, &made.scene[0], groups, &self.batches[0], 0);
            self.draw_with(pass, &made.scene[1 + shores as usize], groups, &self.batches[1], 0);
        }
    }

    /// Their depth, for ray tracing.
    pub(crate) fn draw_prepass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, groups: [&'a wgpu::BindGroup; 2]) {
        if let Some(prepass) = self.drawn().and_then(|made| made.prepass.as_ref()) {
            for batches in &self.batches[..2] {
                self.draw_with(pass, prepass, groups, batches, 0);
            }
        }
    }

    /// Their depth as the light sees them, a little coarser, and with them those whose shadows alone are seen.
    pub(crate) fn draw_shadow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, groups: [&'a wgpu::BindGroup; 2]) {
        if let Some(made) = LazyLock::get(&*self.made) {
            for batches in self.batches.iter().filter(|b| !b.is_empty()) {
                self.draw_with(pass, &made.shadow, groups, batches, 1);
            }
        }
    }
}

/// The crags seen from `view`, the nearest squares' first, and those out of its sight whose shadows may fall into it, down to
/// the `lowest` ground: the mesh each is drawn with, and its place in the list.
fn see(squares: &[Square], looks: &[Look], view: &CragView, lowest: f32, order: &mut Order) {
    order.iter_mut().for_each(Vec::clear);
    let [dry, wet, shade] = order;
    let planes = clip_planes(view.view_proj);
    let (eye, pixel) = (view.seen.eye, view.seen.pixel);
    // (Whether what is `round` about `at` is in sight, somewhere on its `way`.)
    let inside = |at: Vec3, way: Vec3, round: &dyn Fn(Vec3) -> f32| planes.iter().map(|p| (p.truncate(), p.w)).all(|(n, w)| n.dot(at) + n.dot(way).max(0.0) + w >= -round(n));
    let shadow = |high: f32| view.light.map(|light| -shadow_caster_offset(light, high - lowest));
    let mut near: Vec<(f32, bool, &Square)> = squares
        .iter()
        .filter_map(|s| {
            let (middle, half) = ((s.low + s.high) * 0.5, (s.high - s.low) * 0.5);
            let round = |n: Vec3| n.abs().dot(half);
            let there = inside(middle, Vec3::ZERO, &round);
            let shows = there || shadow(s.high.y).is_some_and(|way| inside(middle, way, &round));
            shows.then(|| (eye.distance(eye.clamp(s.low, s.high)), there, s))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, there, s) in near {
        for i in s.crags.clone() {
            let look = &looks[i as usize];
            let unit = 1.0 / (pixel * eye.distance(look.middle).max(1.0));
            // (So small that it has not come out yet.)
            if !look.there || look.tall * unit <= COMES.0 {
                continue;
            }
            let round = |_: Vec3| look.radius;
            let list = if there && inside(look.middle, Vec3::ZERO, &round) {
                if look.dry { &mut *dry } else { &mut *wet }
            } else if shadow(look.middle.y + 0.5 * look.tall).is_some_and(|way| inside(look.middle, way, &round)) {
                &mut *shade
            } else {
                continue;
            };
            let lod = FINE.iter().position(|&f| unit * look.large >= f).unwrap_or(LODS - 1);
            list.push((look.model as u32 * LODS as u32 + lod as u32, i));
        }
    }
}

/// Where each of `meshes` meshes' crags come among the frame's, these from the `first` on.
fn batch(order: &[(u32, u32)], meshes: usize, mut first: u32, batches: &mut Vec<Batch>) {
    let mut count = vec![0u32; meshes];
    for &(mesh, _) in order {
        count[mesh as usize] += 1;
    }
    batches.clear();
    for (mesh, &n) in count.iter().enumerate().filter(|&(_, &n)| n > 0) {
        batches.push(Batch { mesh, slots: first..first + n });
        first += n;
    }
}

impl Made {
    fn new(device: &wgpu::Device, layout: &wgpu::PipelineLayout, hdr: wgpu::TextureFormat, samples: u32) -> Made {
        let modules = KINDS.map(|sea| GroundKind { sea, ..GroundKind::PLAIN }).map(|kind| crate::util::shader(device, &format!("{} (crags)", kind.name()), &source(kind)));
        let writes = |write_mask| [Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask })];
        let (all, none) = (writes(wgpu::ColorWrites::ALL), writes(wgpu::ColorWrites::empty()));
        let buffers = VERTICES.map(Some);
        // (`fs`: what of the scene it draws; none: a depth of its own.)
        let pipeline = |label: &str, module: &wgpu::ShaderModule, vs: &str, fs: Option<&str>, cull_mode: Option<wgpu::Face>, bias: wgpu::DepthBiasState| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState { module, entry_point: Some(vs), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { bias, ..crate::util::depth_state(true) }),
                multisample: wgpu::MultisampleState { count: if fs.is_some() { samples } else { 1 }, ..Default::default() },
                fragment: fs.map(|fs| wgpu::FragmentState { module, entry_point: Some(fs), targets: if fs == "fs_main" { &all } else { &none }, compilation_options: Default::default() }),
                multiview_mask: None,
                cache: None,
            })
        };
        let front = Some(wgpu::Face::Back);
        // (Side by side where the driver makes them so: these are what takes long. Where each is waited for, that of dry
        // land is done without: the next draws the same, though not as fast.)
        let scene = |k: usize| pipeline("crags", &modules[k], "vs_crag", Some("fs_main"), front, Default::default());
        let scene = if crate::util::builds_side_by_side() {
            crate::util::side_by_side([&|| scene(0), &|| scene(1), &|| scene(2)])
        } else {
            let any = scene(1);
            [any.clone(), any, scene(2)]
        };
        Made {
            // (A hair behind where they are: what is drawn there after them is never just behind their own depth.)
            depth: pipeline("crags' depth", &modules[0], "vs_crag_depth", Some("fs_crag_depth"), front, wgpu::DepthBiasState { constant: 4, slope_scale: 1.0, clamp: 0.0 }),
            scene,
            prepass: crate::util::ray_traced().then(|| pipeline("crags' depth for ray tracing", &modules[0], "vs_crag_depth", None, front, Default::default())),
            // (From behind, the light sees a hill's crags by the faces that are there: their backs are left out.)
            shadow: pipeline("crags' shadow", &modules[0], "vs_crag_shadow", None, None, wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each kind of stone has walls and ledges, every one of them in three meshes, each much lighter than the one before; their
    /// feet are in the ground and their fronts before their middles.
    #[test]
    fn the_kit_is_whole() {
        let models = models().unwrap();
        for kind in ["crag_wall_", "crag_ledge_", "bed_wall_", "bed_ledge_", "column_wall_"] {
            assert!(models.iter().filter(|m| m.name.starts_with(kind)).count() >= 2, "{kind}");
        }
        for m in &models {
            let count = |k: usize| m.lods[k].1.len() / 3;
            assert!(count(0) > 2 * count(1) && count(1) > count(2) && count(2) > 0, "{}: {} {} {}", m.name, count(0), count(1), count(2));
            assert!(count(0) < 6_500, "{}: {} triangles", m.name, count(0));
            assert!((40.0..100.0).contains(&m.width) && (5.0..60.0).contains(&m.height), "{}: {} x {}", m.name, m.width, m.height);
            let (low, high) = m.points.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
            assert!(low.y < -2.0 && high.z > 0.3 * FRONT && low.z < -10.0, "{}: {low} to {high}", m.name);
        }
    }

    /// A row of crags along x, each 40 units from the next (the fiftieth gave way), looked at from before its middle.
    fn row(n: usize, view: &CragView) -> [Vec<(u32, u32)>; 2] {
        // (The first half of them by the sea.)
        let looks: Vec<Look> = (0..n).map(|i| Look { there: i != 50, middle: Vec3::new(40.0 * i as f32, 15.0, 0.0), radius: 40.0, large: 1.0, tall: 30.0, model: (i % 3) as u16, dry: 2 * i >= n }).collect();
        let squares: Vec<Square> = (0..n)
            .step_by(6)
            .map(|i| {
                let crags = i as u32..(i + 6).min(n) as u32;
                let round = |sign: f32, k: u32| looks[k as usize].middle + Vec3::splat(40.0 * sign);
                Square { low: round(-1.0, crags.start), high: round(1.0, crags.end - 1), crags }
            })
            .collect();
        let mut order = Default::default();
        see(&squares, &looks, view, 0.0, &mut order);
        let [dry, wet, shade] = order;
        assert!(dry.iter().all(|&(_, i)| 2 * i as usize >= n) && wet.iter().all(|&(_, i)| 2 * (i as usize) < n), "each where it stands");
        [[dry, wet].concat(), shade]
    }

    fn from(eye: Vec3, at: Vec3) -> CragView {
        let fov = 40f32.to_radians();
        let view_proj = glam::camera::rh::proj::directx::perspective(fov, 16.0 / 9.0, 1.0, 20_000.0) * glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Y);
        CragView { seen: CragsSeen { eye, pixel: 2.0 * (0.5 * fov).tan() / 1080.0, out: 1.0 }, view_proj, light: None }
    }

    /// Those in view are drawn, the near ones by finer meshes; those behind it, and those that are specks, are not.
    #[test]
    fn what_is_seen_is_drawn_as_fine_as_it_looks() {
        let middle = Vec3::new(2000.0, 0.0, 0.0);
        let [near, _] = row(100, &from(middle + Vec3::new(0.0, 120.0, 400.0), middle));
        assert!(!near.is_empty() && near.len() < 40, "{} of a hundred", near.len());
        assert!(near.iter().all(|&(_, i)| (40.0 * i as f32 - 2000.0).abs() < 700.0));
        assert!(near.iter().all(|&(mesh, i)| mesh / LODS as u32 == i % 3));
        assert!([49, 51].iter().all(|i| near.iter().any(|n| n.1 == *i)) && near.iter().all(|n| n.1 != 50), "but the one that is gone");
        let fine = |order: &[(u32, u32)]| order.iter().map(|&(mesh, _)| mesh as usize % LODS).min().unwrap();
        assert_eq!(fine(&near), 0, "near, in full");
        let [far, _] = row(100, &from(middle + Vec3::new(0.0, 1500.0, 3000.0), middle));
        assert!(far.len() > near.len() && fine(&far) > 0, "further off, more of them, and coarser");
        assert!(row(100, &from(middle + Vec3::new(0.0, 12_000.0, 9_000.0), middle))[0].is_empty(), "specks");
        assert!(row(100, &from(middle + Vec3::new(0.0, 120.0, 400.0), middle + Vec3::new(0.0, 120.0, 2_000.0)))[0].is_empty(), "behind the view");
    }

    /// Those out of the picture cast their shadows into it: as many more as the light is lower, and none of them twice.
    #[test]
    fn shadows_come_from_out_of_sight() {
        let middle = Vec3::new(2000.0, 0.0, 0.0);
        let shaded = |up: f32| {
            let view = from(middle + Vec3::new(0.0, 120.0, 400.0), middle);
            let [seen, shade] = row(100, &CragView { light: Some(Vec3::new(-1.0, up, 0.0)), ..view });
            assert_eq!(seen, row(100, &view)[0], "the picture is the same");
            assert!(shade.iter().all(|s| seen.iter().all(|o| o.1 != s.1)));
            let last = seen.iter().map(|o| o.1).min().unwrap();
            assert!(shade.iter().all(|s| s.1 < last), "only from where the light comes");
            shade.len()
        };
        assert!(shaded(10.0) <= 2 && shaded(0.5) >= 2, "{} by noon, {} in the evening", shaded(10.0), shaded(0.5));
        assert!(shaded(0.1) > shaded(0.5) + 4, "{} at its end", shaded(0.1));
        // A cliff behind the eye, the sun behind it.
        let view = CragView { light: Some(Vec3::new(0.0, 0.15, -1.0)), ..from(middle + Vec3::new(0.0, 60.0, 90.0), middle + Vec3::new(0.0, 0.0, 400.0)) };
        let [seen, shade] = row(100, &view);
        assert!(seen.is_empty() && !shade.is_empty(), "{} seen, {} by their shadows", seen.len(), shade.len());
    }

    /// The shader and the game go by the same figures.
    #[test]
    fn the_shader_moves_them_as_told_here() {
        let shader = crate::wgsl!("crags.wgsl");
        for line in [format!("const CRAG_FRONT: f32 = {FRONT:?};"), format!("const CRAG_SINKS: f32 = {SINKS:?};"), format!("const CRAG_RETIRES: f32 = {RETIRES:?};")] {
            assert!(shader.contains(&line), "{line}");
        }
        let seen = CragsSeen { eye: Vec3::ZERO, pixel: 0.001, out: 1.0 };
        let at = |far: f32| seen.back(Vec3::new(0.0, 0.0, far), 30.0);
        assert!(at(2000.0) == 0.0 && at(4400.0) == 1.0 && (0.2..0.8).contains(&at(2900.0)), "{} {} {}", at(2000.0), at(2900.0), at(4400.0));
        assert_eq!(CragsSeen { out: 0.25, ..seen }.back(Vec3::ZERO, 30.0), 0.75);
    }

    /// Each mesh's crags come one after another among the frame's, and all of them do.
    #[test]
    fn crags_of_a_mesh_are_drawn_together() {
        let order = [(4, 9), (0, 1), (4, 2), (7, 3), (0, 5), (4, 6)];
        let mut batches = Vec::new();
        batch(&order, 9, 3, &mut batches);
        assert_eq!(batches, [Batch { mesh: 0, slots: 3..5 }, Batch { mesh: 4, slots: 5..8 }, Batch { mesh: 7, slots: 8..9 }]);
        batch(&[], 9, 0, &mut batches);
        assert!(batches.is_empty());
    }
}
