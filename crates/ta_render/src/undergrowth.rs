//! What grows low over the ground and lies loose on it, where the eye comes close to it: tufts of grass on a
//! meadow and dry ones on bare soil, ferns on a wood's floor, flowers where a meadow has them, stones under cliffs
//! and on ground of rock. All of it original, made here ([`Mesh`]).
//!
//! None of it is kept anywhere: the ground says at every place what grows there, by what it is made of and what it
//! lies in, exactly as its own shader sees it (`ground_material` in terrain.wgsl, `ground_lies` in
//! terrain_common.wgsl). The land is cut into patches ([`PATCH`]) of [`THINGS`] places each, the same places in
//! every patch, turned and shifted from patch to patch. A frame lists the patches in its view and near enough
//! ([`Undergrowth::prepare`]); a compute pass (undergrowth_grow.wgsl) looks at each of their places, and writes
//! down what stands there, in the ground's own colour and light; the scene pass draws what it wrote
//! (undergrowth.wgsl). The places are in order of rank: the further off a patch lies, the fewer of its first
//! ones still have anything, and what goes shrinks into the ground first, so nothing comes or goes at once.
//!
//! Nothing grows under buildings or on metal deposits, and what a blast burnt comes back as its mark fades
//! ([`Undergrowth::burn`]).

use std::sync::{Arc, LazyLock};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::compiling::Pipelines;
use crate::kept::clip_planes;
use crate::marks::Marks;
use crate::ore::{Deposit, Lode};
use crate::sprites::{SpriteAtlas, SpriteId};
use crate::terrain::HeightField;
use crate::terrain_pads::GroundPad;
use crate::util::Later;

/// World units along each side of a patch.
const PATCH: f32 = 64.0;

/// Places in a patch where something may stand (whole workgroups of [`GROUP`]).
const THINGS: usize = 384;
const GROUP: usize = 64;

/// How far from the eye (world units) all of it stands, and where the last of it is gone.
const NEAR: f32 = 190.0;
const REACH: f32 = 900.0;

/// How far from the eye grass is drawn blade by blade; past it, a tuft is a few broad ones.
const BLADES: f32 = 260.0;

/// The most workgroups a frame asks for: from a unit's eyes some 300, looking straight down some 500.
const MOST_JOBS: usize = 1024;

/// The most places kept bare that a frame tells of.
const MOST_SPOTS: usize = 2048;

/// The kinds of things, each with a mesh and its part of the buffer they are written to (its room).
const KINDS: usize = 5;
const ROOM: [u32; KINDS] = [16384, 32768, 8192, 8192, 16384];

/// A vertex of a thing's mesh. (`GrownIn` in undergrowth.wgsl.)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct GrownVertex {
    /// The line down the middle of its blade (world units / 16), and how far up that is: 0 the foot, 1 the tip.
    spine: [i16; 4],
    /// From there to this side of it (world units / 4); w: 1 for a blade only seen from close up.
    side: [i8; 4],
    /// w: 1 for what the sun shines through.
    normal: [i8; 4],
    /// How light its blade is, how dry, when it flutters, and whether it is a petal (1) or a flower's middle (0.5).
    tone: [u8; 4],
}

const GROWN_VERTEX: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 20,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Unorm8x4],
};

/// Bytes of a thing as the compute pass writes it down (`Thing` in undergrowth_grow.wgsl).
const THING: u64 = 48;

const THING_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: THING,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float16x4, 6 => Float16x4, 7 => Float16x4, 8 => Float16x4],
};

/// What the compute pass goes by (`Growth` there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Growth {
    planes: [[f32; 4]; 6],
    /// x how many world units a pixel spans, one unit from the eye.
    view: [f32; 4],
}

/// A place kept bare (`Spot` there): round (a burn, a deposit) or square (a building's), its middle and its reach.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Spot {
    place: [f32; 4],
    /// x 1 for a round one, y how bare.
    what: [f32; 4],
}

impl Spot {
    fn round(at: Vec2, reach: Vec2, bare: f32) -> Spot {
        Spot { place: [at.x, at.y, reach.x, reach.y], what: [1.0, bare, 0.0, 0.0] }
    }

    /// The ground a building levelled for itself.
    fn under(pad: &GroundPad) -> Spot {
        let [x0, z0, x1, z1] = pad.cells.map(|c| c as f32 * 16.0);
        Spot { place: [0.5 * (x0 + x1), 0.5 * (z0 + z1), 0.5 * (x1 - x0) + 2.0, 0.5 * (z1 - z0) + 2.0], what: [0.0, 1.0, 0.0, 0.0] }
    }

    /// Whether any of it lies within `reach` of `at` each way.
    fn meets(&self, at: Vec2, reach: f32) -> bool {
        let [x, z, rx, rz] = self.place;
        (x - at.x).abs() < rx + reach && (z - at.y).abs() < rz + reach
    }
}

/// An indexed draw as the card reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct DrawArgs {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

/// From where the land is seen this frame.
pub(crate) struct GrowthView {
    pub eye: Vec3,
    pub view_proj: Mat4,
    /// World units a pixel spans, one unit from the eye.
    pub pixel: f32,
}

pub(crate) struct Undergrowth {
    grow: Arc<Later<wgpu::ComputePipeline>>,
    draw: Arc<Later<wgpu::RenderPipeline>>,
    group: wgpu::BindGroup,
    growth: wgpu::Buffer,
    jobs: wgpu::Buffer,
    spots: wgpu::Buffer,
    things: wgpu::Buffer,
    draws: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    args: [DrawArgs; KINDS],
    /// Where the ground is burnt.
    burnt: Vec<Spot>,
    /// The kinds of metal deposit there are, the rectangle each lies in round its place; and where those in view are.
    lodes: Vec<[f32; 4]>,
    deposits: Vec<Spot>,
    /// How many workgroups this frame has.
    listed: u32,
}

impl Undergrowth {
    pub fn new(device: &wgpu::Device, frame: &wgpu::BindGroupLayout, terrain: &wgpu::BindGroupLayout, detail: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> Undergrowth {
        use wgpu::util::DeviceExt;
        use wgpu::{BufferBindingType as T, BufferUsages as U};
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("undergrowth"),
            entries: &[
                entry(0, T::Uniform),
                entry(1, T::Storage { read_only: true }),
                entry(2, T::Storage { read_only: true }),
                entry(3, T::Storage { read_only: true }),
                entry(4, T::Storage { read_only: false }),
                entry(5, T::Storage { read_only: false }),
            ],
        });
        let grow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("undergrowth grows"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(detail), Some(&layout)],
            immediate_size: 0,
        });
        let draw_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("undergrowth"), bind_group_layouts: &[Some(frame)], immediate_size: 0 });
        let grow = {
            let device = device.clone();
            Later::new(Box::new(move || {
                let module = crate::util::shader(&device, "undergrowth grows", &grow_source());
                device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("undergrowth grows"),
                    layout: Some(&grow_layout),
                    module: &module,
                    entry_point: Some("cs_grow"),
                    compilation_options: Default::default(),
                    cache: None,
                })
            }) as Box<dyn FnOnce() -> _ + Send>)
        };
        let draw = {
            let device = device.clone();
            Later::new(Box::new(move || {
                let module = crate::util::shader(&device, "undergrowth", &draw_source());
                device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("undergrowth"),
                    layout: Some(&draw_layout),
                    vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_undergrowth"), buffers: &[Some(GROWN_VERTEX), Some(THING_LAYOUT)], compilation_options: Default::default() },
                    // (Blades are seen from both sides.)
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: Some(crate::util::depth_state(true)),
                    multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_undergrowth"),
                        targets: &[Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            }) as Box<dyn FnOnce() -> _ + Send>)
        };
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let growth = buffer("undergrowth's view", std::mem::size_of::<Growth>() as u64, U::UNIFORM | U::COPY_DST);
        let jobs = buffer("undergrowth's patches", MOST_JOBS as u64 * 16, U::STORAGE | U::COPY_DST);
        let spots = buffer("undergrowth's bare places", (MOST_SPOTS * std::mem::size_of::<Spot>()) as u64, U::STORAGE | U::COPY_DST);
        let things = buffer("undergrowth", ROOM.iter().map(|&n| n as u64).sum::<u64>() * THING, U::STORAGE | U::VERTEX);
        let draws = buffer("undergrowth's draws", (KINDS * std::mem::size_of::<DrawArgs>()) as u64, U::STORAGE | U::INDIRECT | U::COPY_DST);
        let filled = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let (mesh, args) = every_mesh();
        let roots = filled("undergrowth's places", bytemuck::cast_slice(places()), U::STORAGE);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("undergrowth"),
            layout: &layout,
            entries: &[&growth, &roots, &jobs, &spots, &things, &draws].iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>(),
        });
        Undergrowth {
            grow: Arc::new(grow),
            draw: Arc::new(draw),
            group,
            growth,
            jobs,
            spots,
            things,
            draws,
            vertices: filled("undergrowth's meshes", bytemuck::cast_slice(&mesh.vertices), U::VERTEX),
            indices: filled("undergrowth's triangles", bytemuck::cast_slice(&mesh.indices), U::INDEX),
            args,
            burnt: Vec::new(),
            lodes: Vec::new(),
            deposits: Vec::new(),
            listed: 0,
        }
    }

    /// Whether what grows it and draws it is there.
    pub fn made(&self) -> bool {
        LazyLock::get(&*self.grow).is_some() && LazyLock::get(&*self.draw).is_some()
    }

    /// What makes both, on whatever thread it is called.
    pub fn maker(&self) -> impl FnOnce() + Send + 'static {
        let (grow, draw) = (self.grow.clone(), self.draw.clone());
        move || {
            LazyLock::force(&*grow);
            LazyLock::force(&*draw);
        }
    }

    /// Where blasts burnt the ground (`marks`, their pictures in `atlas`, at `now` game seconds): nothing grows there
    /// until their marks fade.
    pub fn burn(&mut self, marks: &Marks, atlas: &SpriteAtlas, now: f32) {
        self.burnt.clear();
        self.burnt.extend(marks.iter().filter_map(|m| {
            let left = marks.left(m, now);
            let p = &m.picture;
            let across = atlas.frame(SpriteId(p.frame)).geom[0] * p.params[1].abs();
            (left > 0.02).then(|| Spot::round(Vec2::new(p.pos[0], p.pos[2]), Vec2::splat(0.5 * across), left))
        }));
    }

    /// The kinds of metal deposit there are from now on.
    pub fn set_lodes(&mut self, lodes: &[Lode]) {
        self.lodes = lodes.iter().map(|l| l.bounds).collect();
        self.deposits.clear();
    }

    /// The deposits seen this frame: their beds are bare stone.
    pub fn keep_off(&mut self, deposits: &[Deposit]) {
        self.deposits.clear();
        self.deposits.extend(deposits.iter().filter_map(|d| {
            let [x0, z0, x1, z1] = *self.lodes.get(d.kind as usize)?;
            let middle = Vec2::new(d.pos[0], d.pos[2]) + 0.5 * Vec2::new(x0 + x1, z0 + z1);
            // (A round place is bare to about half its reach: see `kept_bare`.)
            Some(Spot::round(middle, 0.75 * Vec2::new(x1 - x0, z1 - z0) + 4.0, 1.0))
        }));
    }

    /// Lists what of the land grows this frame; whether any does. (While what grows it is not made yet, none.)
    pub fn prepare(&mut self, queue: &wgpu::Queue, view: &GrowthView, land: &HeightField, pads: &[GroundPad]) -> bool {
        self.listed = 0;
        if !self.made() {
            return false;
        }
        let planes = clip_planes(view.view_proj);
        // (Of all the buildings of a battle and all its burns, those round the eye.)
        let eye = Vec2::new(view.eye.x, view.eye.z);
        let bare: Vec<Spot> = pads.iter().map(Spot::under).chain(self.deposits.iter().copied()).chain(self.burnt.iter().copied()).filter(|s| s.meets(eye, REACH + PATCH)).collect();
        let (jobs, spots) = patches(view.eye, &planes, land, &bare);
        self.listed = jobs.len() as u32;
        if jobs.is_empty() {
            return false;
        }
        queue.write_buffer(&self.growth, 0, bytemuck::bytes_of(&Growth { planes: planes.map(|p| p.to_array()), view: [view.pixel, 0.0, 0.0, 0.0] }));
        queue.write_buffer(&self.jobs, 0, bytemuck::cast_slice(&jobs));
        if !spots.is_empty() {
            queue.write_buffer(&self.spots, 0, bytemuck::cast_slice(&spots));
        }
        queue.write_buffer(&self.draws, 0, bytemuck::cast_slice(&self.args));
        true
    }

    /// Has the card look at every place listed (after the shadows, the clouds' and what stands on the ground were
    /// drawn, whose shade it reads).
    pub fn grow(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup, terrain: &wgpu::BindGroup, detail: &wgpu::BindGroup) {
        let Some(pipeline) = LazyLock::get(&*self.grow).filter(|_| self.listed > 0) else { return };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("undergrowth"), timestamp_writes: None });
        pass.set_pipeline(pipeline);
        for (k, group) in [frame, terrain, detail, &self.group].into_iter().enumerate() {
            pass.set_bind_group(k as u32, group, &[]);
        }
        pass.dispatch_workgroups(self.listed, 1, 1);
    }

    /// Draws what grew.
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        let Some(pipeline) = LazyLock::get(&*self.draw).filter(|_| self.listed > 0) else { return };
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        let mut first = 0u64;
        for (kind, &room) in ROOM.iter().enumerate() {
            let bytes = room as u64 * THING;
            pass.set_vertex_buffer(1, self.things.slice(first..first + bytes));
            pass.draw_indexed_indirect(&self.draws, (kind * std::mem::size_of::<DrawArgs>()) as u64);
            first += bytes;
        }
    }
}

/// How much of what may stand on the ground does, `d` units from the eye: 1 to 0. (`share_at` in
/// undergrowth_grow.wgsl.)
fn share_at(d: f32) -> f32 {
    let far = ((d / REACH - 0.8) / 0.2).clamp(0.0, 1.0);
    (NEAR / d.max(NEAR)).powf(1.5) * (1.0 - far * far * (3.0 - 2.0 * far))
}

/// How many of a patch's places can have anything `d` units from the eye: whole workgroups of them.
fn groups_at(d: f32) -> usize {
    // (The last ones shrink away, see `grown` there.)
    let ranks = 1.1 * share_at(d);
    ((ranks.min(1.0) * THINGS as f32) / GROUP as f32).ceil() as usize
}

/// The workgroups for the patches seen from `eye` between `planes`, the nearest first (the patch, the first of its
/// places, and those of the `bare` places that lie on it: the first of them, how many above sixteen bits), and those.
fn patches(eye: Vec3, planes: &[Vec4; 6], land: &HeightField, bare: &[Spot]) -> (Vec<[i32; 4]>, Vec<Spot>) {
    // (TA's ground is 255 high at the most.)
    if eye.y - 255.0 > REACH {
        return (Vec::new(), Vec::new());
    }
    let (w, h) = (land.width as f32 * 16.0, land.height as f32 * 16.0);
    let index = |v: f32, most: f32| (v.clamp(0.0, most) / PATCH).floor() as i32;
    let (x0, x1) = (index(eye.x - REACH, w), index(eye.x + REACH, w));
    let (z0, z1) = (index(eye.z - REACH, h), index(eye.z + REACH, h));
    let mut seen: Vec<(f32, [i32; 2])> = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let low = Vec2::new(x as f32, z as f32) * PATCH;
            let middle = low + Vec2::splat(0.5 * PATCH);
            if middle.x > w + 0.5 * PATCH || middle.y > h + 0.5 * PATCH {
                continue;
            }
            // (The ground in it, by its middle and its corners.)
            let near = Vec2::new(eye.x, eye.z).clamp(low, low + Vec2::splat(PATCH));
            let heights = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)].map(|(u, v)| land.sample(low.x + u * PATCH, low.y + v * PATCH));
            let (bottom, top) = heights.iter().fold((f32::MAX, f32::MIN), |(b, t), &y| (b.min(y), t.max(y)));
            let centre = Vec3::new(middle.x, 0.5 * (bottom + top), middle.y);
            let radius = Vec3::new(0.5 * PATCH, 0.5 * (top - bottom) + 8.0, 0.5 * PATCH).length();
            if planes.iter().any(|p| p.truncate().dot(centre) + p.w < -radius) {
                continue;
            }
            let d = Vec3::new(near.x, eye.y.clamp(bottom, top), near.y).distance(eye);
            if share_at(d) > 0.0 {
                seen.push((d, [x, z]));
            }
        }
    }
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut jobs = Vec::new();
    let mut spots: Vec<Spot> = Vec::new();
    for (d, [x, z]) in seen {
        let middle = (Vec2::new(x as f32, z as f32) + 0.5) * PATCH;
        let first = spots.len();
        spots.extend(bare.iter().filter(|s| s.meets(middle, 0.5 * PATCH)).take(MOST_SPOTS - first));
        let bare = (first | (spots.len() - first) << 16) as i32;
        for g in 0..groups_at(d) {
            if jobs.len() == MOST_JOBS {
                return (jobs, spots);
            }
            jobs.push([x, z, (g * GROUP) as i32, bare]);
        }
    }
    (jobs, spots)
}

/// The distances both shaders go by.
fn distances() -> String {
    format!("const REACH: f32 = {REACH:?};\nconst BLADES: f32 = {BLADES:?};\n")
}

/// The compute pass's shader: the ground's own, plain as it lies on the map, and what grows on it.
pub(crate) fn grow_source() -> String {
    let kind = crate::terrain::GroundKind { beyond: false, shores: false, plated: false, space: false };
    let list = |of: [u32; KINDS]| of.map(|n| format!("{n}u")).join(", ");
    let mut first = [0; KINDS];
    for k in 1..KINDS {
        first[k] = first[k - 1] + ROOM[k - 1];
    }
    format!(
        "{}\n{}const PATCH: f32 = {PATCH:?};\nconst THINGS: f32 = {:?};\nconst NEAR: f32 = {NEAR:?};\nvar<private> ROOM: array<u32, {KINDS}> = array<u32, {KINDS}>({});\nvar<private> FIRST: array<u32, {KINDS}> = array<u32, {KINDS}>({});\n{}",
        crate::terrain::shader_source_for(kind),
        distances(),
        THINGS as f32,
        list(ROOM),
        list(first),
        crate::wgsl!("undergrowth_grow.wgsl")
    )
}

/// The shader that draws it.
pub(crate) fn draw_source() -> String {
    format!("{}{}", distances(), crate::wgsl!("undergrowth.wgsl"))
}

/// A patch's places (0 to 1 each way), in order of rank: however many of the first are taken, they lie evenly apart,
/// across the patch's edges too.
fn places() -> &'static [[f32; 2]] {
    static PLACES: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
        let mut dice = Dice(0x5eed_1997);
        let mut all: Vec<Vec2> = Vec::with_capacity(THINGS);
        while all.len() < THINGS {
            // (Of some tries the one furthest from all there are.)
            let away = |p: Vec2| {
                all.iter().map(|&q| {
                    let d = (p - q).abs();
                    d.min(Vec2::ONE - d).length_squared()
                }).fold(f32::MAX, f32::min)
            };
            let tries: Vec<Vec2> = (0..24).map(|_| Vec2::new(dice.unit(), dice.unit())).collect();
            let best = tries.into_iter().map(|p| (away(p), p)).max_by(|a, b| a.0.total_cmp(&b.0));
            all.extend(best.map(|(_, p)| p));
        }
        all.into_iter().map(|p| p.to_array()).collect()
    });
    &PLACES
}

/// Numbers without a pattern, the same every time.
struct Dice(u32);

impl Dice {
    /// From 0 to 1.
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<GrownVertex>,
    indices: Vec<u16>,
}

/// A blade, a frond or a stalk: from `foot` it leans out by `out` over its height `tall`.
struct Blade {
    foot: Vec2,
    out: Vec2,
    tall: f32,
    /// How far up its length each of its rows is (the tip has none), how high that is of `tall`, and half its
    /// width there.
    rows: &'static [[f32; 3]],
    /// How high its tip hangs, of `tall`.
    tip: f32,
    /// Its width's direction turned from across its lean (radians).
    twist: f32,
    /// How light, how dry, when it flutters (0 to 1).
    tone: [f32; 3],
    /// Only there from close up.
    close: bool,
}

const GRASS_ROWS: [[f32; 3]; 2] = [[0.0, 0.0, 0.2], [0.42, 0.62, 0.17]];
const FAR_GRASS_ROWS: [[f32; 3]; 1] = [[0.0, 0.0, 0.3]];
const FROND_ROWS: [[f32; 3]; 3] = [[0.0, 0.0, 0.1], [0.36, 0.72, 0.62], [0.74, 1.0, 0.5]];
const STALK_ROWS: [[f32; 3]; 1] = [[0.0, 0.0, 0.09]];

impl Mesh {
    fn vertex(&mut self, spine: Vec3, up: f32, side: Vec3, close: bool, normal: Vec3, lit_through: bool, tone: [f32; 4]) -> u16 {
        let s16 = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let s8 = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
        debug_assert!(spine.abs().max_element() <= 16.0 && side.abs().max_element() <= 4.0);
        self.vertices.push(GrownVertex {
            spine: [s16(spine.x / 16.0), s16(spine.y / 16.0), s16(spine.z / 16.0), s16(up)],
            side: [s8(side.x / 4.0), s8(side.y / 4.0), s8(side.z / 4.0), if close { 127 } else { 0 }],
            normal: [s8(normal.x), s8(normal.y), s8(normal.z), if lit_through { 127 } else { 0 }],
            tone: tone.map(|t| (t.clamp(0.0, 1.0) * 255.0).round() as u8),
        });
        (self.vertices.len() - 1) as u16
    }

    fn blade(&mut self, b: &Blade) {
        let lean = b.out.normalize_or(Vec2::X);
        let across = Vec2::from_angle(b.twist).rotate(lean.perp());
        let side = Vec3::new(across.x, 0.0, across.y);
        let at = |along: f32, high: f32| Vec3::new(b.foot.x + b.out.x * along, b.tall * high, b.foot.y + b.out.y * along);
        let tip = at(1.0, b.tip);
        // (Its foot a little under the ground: that is no plane between its vertices.)
        let points: Vec<(Vec3, f32, f32)> = b.rows.iter().map(|&[along, high, half]| (at(along, high) - if along == 0.0 { Vec3::Y * 0.5 } else { Vec3::ZERO }, along, half)).collect();
        let tone = [b.tone[0], b.tone[1], b.tone[2], 0.0];
        let facing = |from: Vec3, to: Vec3| {
            let n = side.cross(to - from).normalize_or(Vec3::Y);
            if n.y < 0.0 { -n } else { n }
        };
        let mut rows = Vec::new();
        for (k, &(p, along, half)) in points.iter().enumerate() {
            let next = points.get(k + 1).map_or(tip, |n| n.0);
            let n = facing(p, next);
            rows.push([-1.0, 1.0].map(|s: f32| self.vertex(p, along, side * half * s, b.close, n, true, tone)));
        }
        for pair in rows.windows(2) {
            let ([a, b], [c, d]) = (pair[0], pair[1]);
            self.indices.extend([a, b, c, b, d, c]);
        }
        let last = points.last().map_or(Vec3::ZERO, |p| p.0);
        let end = self.vertex(tip, 1.0, Vec3::ZERO, b.close, facing(last, tip), true, tone);
        if let Some(&[a, b]) = rows.last() {
            self.indices.extend([a, b, end]);
        }
    }

    /// A facet of its own, not shared with its neighbours.
    fn facet(&mut self, corners: [Vec3; 3], up: [f32; 3], lit_through: bool, tone: [[f32; 4]; 3]) {
        let mut n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        if n.dot(corners[0] + corners[1] + corners[2] + Vec3::Y * 0.3) < 0.0 {
            n = -n;
        }
        let ids = [0, 1, 2].map(|k| self.vertex(corners[k], up[k], Vec3::ZERO, false, n, lit_through, tone[k]));
        self.indices.extend(ids);
    }
}

/// A tuft's blades: where each stands and leans, the first [`FAR_BLADES`] of them all that is left of it from afar.
fn tuft() -> Vec<(Vec2, Vec2, f32, f32, [f32; 3])> {
    let mut dice = Dice(0x6a55_0001);
    (0..9)
        .map(|k| {
            let angle = (k as f32 * 0.382 + dice.within(-0.06, 0.06)) * std::f32::consts::TAU;
            let away = Vec2::from_angle(angle);
            let foot = away * dice.within(0.2, 1.5);
            let out = Vec2::from_angle(angle + dice.within(-0.7, 0.7)) * dice.within(0.9, 2.9);
            (foot, out, dice.within(2.9, 5.0), dice.within(-0.7, 0.7), [dice.unit(), dice.unit(), dice.unit()])
        })
        .collect()
}

const FAR_BLADES: usize = 4;

fn grass() -> Mesh {
    let mut mesh = Mesh::default();
    for (k, (foot, out, tall, twist, tone)) in tuft().into_iter().enumerate() {
        mesh.blade(&Blade { foot, out, tall, rows: &GRASS_ROWS, tip: 0.86, twist, tone, close: k >= FAR_BLADES });
    }
    mesh
}

fn far_grass() -> Mesh {
    let mut mesh = Mesh::default();
    for (foot, out, tall, twist, tone) in tuft().into_iter().take(FAR_BLADES) {
        mesh.blade(&Blade { foot, out, tall, rows: &FAR_GRASS_ROWS, tip: 0.86, twist, tone, close: false });
    }
    mesh
}

/// A fern: fronds arching out of one crown.
fn fern() -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice(0xfe41_0003);
    for k in 0..8 {
        let angle = (k as f32 / 8.0 + dice.within(-0.04, 0.04)) * std::f32::consts::TAU;
        let long = dice.within(2.9, 4.9);
        let tone = [dice.unit(), dice.within(0.0, 0.5), dice.unit()];
        mesh.blade(&Blade { foot: Vec2::from_angle(angle) * 0.25, out: Vec2::from_angle(angle) * long, tall: long * dice.within(0.5, 0.72), rows: &FROND_ROWS, tip: 0.7, twist: dice.within(-0.2, 0.2), tone, close: false });
    }
    mesh
}

/// Flowers: five stalks among a few blades, each with a head: a cup of petals, darker down in it, round a yellow
/// middle.
fn flowers() -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice(0xf10e_0007);
    for (foot, out, tall, twist, tone) in tuft().into_iter().take(3) {
        mesh.blade(&Blade { foot, out, tall: tall * 0.8, rows: &FAR_GRASS_ROWS, tip: 0.86, twist, tone, close: false });
    }
    for k in 0..5 {
        let angle = (k as f32 / 5.0 + dice.within(-0.08, 0.08)) * std::f32::consts::TAU;
        let foot = Vec2::from_angle(angle) * dice.within(0.4, 2.2);
        let out = Vec2::from_angle(angle + dice.within(-0.6, 0.6)) * dice.within(0.3, 1.3);
        let tall = dice.within(2.6, 4.9);
        mesh.blade(&Blade { foot, out, tall, rows: &STALK_ROWS, tip: 1.0, twist: 0.4, tone: [0.4, 0.2, 0.5], close: false });
        // (Turned a little the way its stalk leans.)
        let head = Vec3::new(foot.x + out.x, tall, foot.y + out.y);
        let tilt = out.normalize_or(Vec2::X) * dice.within(0.15, 0.6);
        let wide = dice.within(0.3, 0.46);
        let (light, turned) = (dice.within(0.7, 1.0), dice.unit());
        let on = |v: Vec2, high: f32| head + Vec3::new(v.x, high - v.dot(tilt), v.y);
        for p in 0..5 {
            let at = |turn: f32, far: f32| Vec2::from_angle((p as f32 + turned + turn) / 5.0 * std::f32::consts::TAU) * wide * far;
            let petal = |light: f32| [light, 0.0, 0.5, 1.0];
            mesh.facet([on(at(0.0, 0.1), 0.0), on(at(-0.38, 0.95), 0.15), on(at(0.38, 0.95), 0.15)], [1.0; 3], true, [petal(0.2), petal(light), petal(light * 0.92)]);
        }
        let eye = |turn: f32| on(Vec2::from_angle((turn + turned) * std::f32::consts::TAU) * 0.3 * wide, 0.12);
        mesh.facet([eye(0.0), eye(1.0 / 3.0), eye(2.0 / 3.0)], [1.0; 3], true, [[0.9, 0.0, 0.5, 0.5]; 3]);
    }
    mesh
}

/// A stone: a dome of facets round nothing in particular, its foot in the ground.
fn stone() -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice(0x570e_000b);
    const ROUND: usize = 7;
    let mut ring = |high: f32, wide: f32, turn: f32| -> Vec<Vec3> {
        (0..ROUND)
            .map(|k| {
                let v = Vec2::from_angle((k as f32 + turn + dice.within(-0.22, 0.22)) / ROUND as f32 * std::f32::consts::TAU) * wide * dice.within(0.8, 1.16);
                Vec3::new(v.x, high + dice.within(-0.09, 0.09), v.y)
            })
            .collect()
    };
    let rings = [ring(-0.5, 1.02, 0.0), ring(0.34, 1.0, 0.5), ring(0.78, 0.56, 0.1)];
    let top = Vec3::new(0.12, 0.93, -0.08);
    let mut shade = Dice(0x570e_00ff);
    let up = |p: Vec3| ((p.y + 0.5) / 1.4).clamp(0.0, 1.0);
    let mut lay = |mesh: &mut Mesh, c: [Vec3; 3]| {
        let tone = [shade.unit(), 0.0, 0.0, 0.0];
        mesh.facet(c, c.map(up), false, [tone; 3]);
    };
    for k in 0..ROUND {
        let j = (k + 1) % ROUND;
        for pair in rings.windows(2) {
            lay(&mut mesh, [pair[0][k], pair[0][j], pair[1][k]]);
            lay(&mut mesh, [pair[0][j], pair[1][j], pair[1][k]]);
        }
        lay(&mut mesh, [rings[2][k], rings[2][j], top]);
    }
    mesh
}

/// Every kind's mesh, one after another, and the draw of each, with none of it yet.
fn every_mesh() -> (Mesh, [DrawArgs; KINDS]) {
    let mut all = Mesh::default();
    let args = [grass(), far_grass(), fern(), flowers(), stone()].map(|mesh| {
        let args = DrawArgs { index_count: mesh.indices.len() as u32, instance_count: 0, first_index: all.indices.len() as u32, base_vertex: all.vertices.len() as i32, first_instance: 0 };
        all.vertices.extend(mesh.vertices);
        all.indices.extend(mesh.indices);
        args
    });
    // (An index buffer is written in whole fours of bytes.)
    if all.indices.len() % 2 == 1 {
        all.indices.push(0);
    }
    (all, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32) -> HeightField {
        HeightField { width, height, heights: vec![0; (width * height) as usize], sea_level: -100.0, display: vec![0.0; (width * height) as usize] }
    }

    fn looking(eye: Vec3, at: Vec3) -> [Vec4; 6] {
        clip_planes(glam::camera::rh::proj::directx::perspective(1.0, 1.6, 1.0, 8000.0) * glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Y))
    }

    #[test]
    fn what_the_card_reads_is_laid_out_as_it_expects() {
        let module = crate::tests::validated("undergrowth grows", &grow_source());
        let size = |name| crate::tests::type_size(&module, name);
        assert_eq!(size("Growth"), std::mem::size_of::<Growth>());
        assert_eq!(size("Spot"), std::mem::size_of::<Spot>());
        assert_eq!(size("Thing") as u64, THING);
        assert_eq!(size("Draw"), std::mem::size_of::<DrawArgs>());
        assert_eq!(std::mem::size_of::<GrownVertex>() as u64, GROWN_VERTEX.array_stride);
    }

    #[test]
    fn a_patchs_first_places_lie_apart_however_many() {
        let all = places();
        assert_eq!(all.len(), THINGS);
        for (n, least) in [(16, 0.12), (64, 0.055), (THINGS, 0.02)] {
            let some: Vec<Vec2> = all[..n].iter().map(|&p| p.into()).collect();
            for (i, p) in some.iter().enumerate() {
                assert!(p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all());
                for q in &some[..i] {
                    let d = (*p - *q).abs();
                    assert!(d.min(Vec2::ONE - d).length() > least, "{n}: {p} and {q}");
                }
            }
        }
    }

    #[test]
    fn every_mesh_is_whole_and_small() {
        for (mesh, most) in [(grass(), 45), (far_grass(), 12), (fern(), 60), (flowers(), 120), (stone(), 110)] {
            assert!(mesh.vertices.len() <= most, "{} vertices", mesh.vertices.len());
            assert!(!mesh.indices.is_empty() && mesh.indices.len() % 3 == 0);
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
            // (Each stands in the ground and out of it.)
            let y = |v: &GrownVertex| v.spine[1];
            assert!(mesh.vertices.iter().any(|v| y(v) < 0) && mesh.vertices.iter().any(|v| y(v) > 0));
        }
        let (all, args) = every_mesh();
        assert_eq!(args[1].first_index, args[0].index_count);
        assert!(all.vertices.len() < u16::MAX as usize && all.indices.len() % 2 == 0);
    }

    #[test]
    fn near_patches_have_all_their_places_and_far_ones_fewer() {
        let land = flat(200, 200);
        let eye = Vec3::new(1600.0, 40.0, 1600.0);
        let (jobs, spots) = patches(eye, &looking(eye, Vec3::new(1600.0, 0.0, 1200.0)), &land, &[]);
        assert!(spots.is_empty() && jobs.len() < MOST_JOBS / 2, "{} workgroups", jobs.len());
        let of = |x: i32, z: i32| jobs.iter().filter(|j| j[0] == x && j[1] == z).count();
        assert_eq!(of(25, 23), THINGS / GROUP);
        assert_eq!(of(25, 13), 1, "some 700 units out");
        assert_eq!(of(25, 30), 0, "behind the eye");
        assert_eq!(of(25, 9), 0, "too far");
        // The nearest first.
        assert!((jobs[0][1] - 24).abs() <= 1, "{:?}", jobs[0]);
        // Looked straight down on from as high as the game's camera comes, there is room for all of it.
        let high = Vec3::new(1600.0, 300.0, 1600.0);
        let (jobs, _) = patches(high, &looking(high, Vec3::new(1600.0, 0.0, 1599.0)), &land, &[]);
        assert!(jobs.len() < MOST_JOBS, "{} workgroups", jobs.len());
        // From far above there is nothing to look for.
        let above = Vec3::new(1600.0, 1400.0, 1600.0);
        assert!(patches(above, &looking(above, Vec3::new(1600.0, 0.0, 1599.0)), &land, &[]).0.is_empty());
    }

    #[test]
    fn a_patch_is_told_of_the_buildings_and_burns_on_it_alone() {
        let land = flat(200, 200);
        let eye = Vec3::new(1600.0, 200.0, 1600.0);
        let planes = looking(eye, Vec3::new(1600.0, 0.0, 1400.0));
        let pad = GroundPad { cells: [96, 88, 100, 92], height: 0.0, tick: 0 };
        let bare = [Spot::under(&pad), Spot::round(Vec2::new(1480.0, 1430.0), Vec2::splat(20.0), 0.5)];
        let (jobs, spots) = patches(eye, &planes, &land, &bare);
        let bare = |x: i32, z: i32| {
            let job = jobs.iter().find(|j| j[0] == x && j[1] == z).expect("in view");
            let (first, count) = (job[3] as usize & 0xffff, job[3] as usize >> 16);
            spots[first..first + count].to_vec()
        };
        // (The pad from 1536 to 1600 across and 1408 to 1472 down: patch 24, 22. The burn round 1480, 1430: 23, 22.)
        assert_eq!(bare(24, 22).len(), 1);
        assert_eq!(bare(24, 22)[0].what[0], 0.0);
        assert!(bare(23, 22).iter().any(|s| s.what == [1.0, 0.5, 0.0, 0.0]));
        assert!(bare(27, 21).is_empty());
    }

    #[test]
    fn what_stands_thins_out_steadily() {
        assert_eq!(share_at(0.0), 1.0);
        assert_eq!(share_at(NEAR), 1.0);
        assert_eq!(share_at(REACH), 0.0);
        let mut was = 1.0;
        for d in (0..=REACH as i32).step_by(10) {
            let k = share_at(d as f32);
            assert!(k <= was && was - k < 0.09, "{d}: {k} after {was}");
            was = k;
        }
    }
}
