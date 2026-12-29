//! Metal deposits under the perspective camera: native metal breaking through the ground.
//!
//! TA paints a deposit as nuggets, veins and splashes of glittering metal lying in the ground, a
//! stain of the world's own earth round them, and every world has its own. So each kind is grown
//! from its own painting, when a battle loads, from the player's own game: which of its texels are
//! metal and which are stain is told apart ([`assay`]), the outlines are drawn smooth, and the
//! metal within them is made a solid mass, cleft into blocks as galena is ([`grow`]). On the
//! battlefield a deposit lies exactly where its painting lay, in its shape and its colours; from
//! TA's own height it is TA's deposit, and from close by it is metal (`shaders/ore.wgsl`).
//!
//! (The classic camera shows the paintings themselves, and so does the perspective camera over a
//! world drawn as TA painted it.)

pub mod assay;
mod grow;

use bytemuck::{Pod, Zeroable};

use crate::compiling::Pipelines as _;

pub use grow::{Lode, grow};

/// Texels a bed's picture is across.
pub const SIDE: usize = 128;

/// A corner of a face of the metal's blocks.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// From the deposit's place, over the ground there.
    pub pos: [f32; 3],
    /// The middle of its block (x, z).
    pub foot: [f32; 2],
    /// The way its face looks; the last, how open that lies (0..127).
    pub normal: [i8; 4],
    /// How far the side of its face is, and how far what is across that lies under it (over it:
    /// less than none).
    pub edge: [f32; 2],
    /// Along the face towards that side.
    pub away: [i8; 4],
    /// Its block's light over the metal's mean (halved), its grain's hue, the way that is cleft (of
    /// a right angle), and a number of its own.
    pub look: [u8; 4],
}

/// A deposit seen this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deposit {
    /// Which of the kinds there are ([`crate::Renderer::set_lodes`]).
    pub kind: u32,
    pub pos: [f32; 3],
    /// How far its metal stands out of the ground (0..1; at 0 its bed alone is drawn).
    pub out: f32,
    /// The ground a building takes (world x and z, the low corner and the high), and how far the
    /// metal there is gone (0..1).
    pub taken: [f32; 4],
    pub gone: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DepositGpu {
    at: [f32; 4],
    taken: [f32; 4],
    gone: f32,
    picture: [f32; 4],
    bounds: [f32; 4],
}

struct Kind {
    picture: [f32; 4],
    bounds: [f32; 4],
    triangles: std::ops::Range<u32>,
    corners: i32,
}

/// The kinds of deposit on the map.
struct Lodes {
    beds: wgpu::TextureView,
    /// (None while there is no ground.)
    group: Option<wgpu::BindGroup>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    kinds: Vec<Kind>,
}

/// Corners of the ground's cells a bed may lie on (the shader's `CELLS` along each side).
const BED_CORNERS: u32 = 16 * 16 * 6;

/// Draws them.
pub struct OreRenderer {
    bed: wgpu::RenderPipeline,
    mass: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The map's heights.
    ground: Option<wgpu::TextureView>,
    lodes: Option<Lodes>,
    deposits: wgpu::Buffer,
    /// How many are seen this frame; and of each kind that has some with their metal out, which.
    seen: u32,
    out: Vec<(usize, std::ops::Range<u32>)>,
    /// Kept from frame to frame.
    scratch: Vec<DepositGpu>,
}

/// The shader's whole source but what every shader has.
pub(crate) fn shader_source() -> String {
    format!("{}\n{}\n{}", crate::wgsl!("noise.wgsl"), crate::wgsl!("ground_mesh.wgsl"), crate::util::with_surfaces(crate::wgsl!("ore.wgsl")))
}

impl OreRenderer {
    pub(crate) fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout, detail: &crate::terrain_detail::TerrainDetail, hdr: wgpu::TextureFormat, samples: u32) -> OreRenderer {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ore"),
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
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ore"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let shader = crate::util::shader(device, "ore", &shader_source());
        let deposits = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<DepositGpu>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32, 3 => Float32x4, 4 => Float32x4],
        };
        let corners = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![5 => Float32x3, 6 => Float32x2, 7 => Snorm8x4, 8 => Float32x2, 9 => Snorm8x4, 10 => Unorm8x4],
        };
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ore"), bind_group_layouts: &[Some(frame_layout), Some(&layout), Some(&detail.layout)], immediate_size: 0 });
        let drawn = |label: &str, entry: [&str; 2], buffers: &[Option<wgpu::VertexBufferLayout>], depth: wgpu::DepthStencilState, blend: Option<wgpu::BlendState>| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&groups),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(entry[0]), buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry[1]),
                    targets: &[Some(wgpu::ColorTargetState { format: hdr, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mass = drawn("ore mass", ["vs_mass", "fs_mass"], &[Some(deposits.clone()), Some(corners)], crate::util::depth_state(true), None);
        let bed = drawn(
            "ore bed",
            ["vs_bed", "fs_bed"],
            &[Some(deposits)],
            // Over the ground as the words on it are: nearer to the eye by a little, written nowhere.
            wgpu::DepthStencilState { bias: wgpu::DepthBiasState { constant: -16, slope_scale: -2.0, clamp: 0.0 }, ..crate::util::depth_state(false) },
            // (Premultiplied; the target's own alpha, the heat's, kept.)
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            }),
        );
        OreRenderer { bed, mass, layout, sampler, ground: None, lodes: None, deposits: Self::room_for(device, 64), seen: 0, out: Vec::new(), scratch: Vec::new() }
    }

    fn room_for(device: &wgpu::Device, deposits: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ore deposits"),
            size: (deposits * std::mem::size_of::<DepositGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// What the shader reads: a kind's `beds`, and the ground they lie on.
    fn group(&self, device: &wgpu::Device, beds: &wgpu::TextureView) -> Option<wgpu::BindGroup> {
        let ground = self.ground.as_ref()?;
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ore"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(beds) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(ground) },
            ],
        }))
    }

    /// The ground there is from now on: its heights.
    pub(crate) fn set_ground(&mut self, device: &wgpu::Device, heights: &wgpu::TextureView) {
        self.ground = Some(heights.clone());
        if let Some(beds) = self.lodes.as_ref().map(|l| l.beds.clone()) {
            let group = self.group(device, &beds);
            if let Some(lodes) = &mut self.lodes { lodes.group = group; }
        }
    }

    /// The kinds of deposit there are from now on, in place of those there were.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, lodes: &[Lode]) {
        self.seen = 0;
        self.out.clear();
        self.lodes = None;
        // (Two layers each: as many as a texture may have.)
        let most = device.limits().max_texture_array_layers as usize / 2;
        if lodes.len() > most { log::warn!("{} kinds of metal deposit, {most} of them drawn", lodes.len()); }
        let lodes = &lodes[..lodes.len().min(most)];
        if lodes.is_empty() { return; }
        let levels = SIDE.ilog2() + 1;
        let beds = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ore beds"),
            size: wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: lodes.len() as u32 * 2 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (mut vertices, mut indices, mut kinds): (Vec<Vertex>, Vec<u32>, Vec<Kind>) = Default::default();
        for (k, lode) in lodes.iter().enumerate() {
            for (layer, texels) in lode.bed.chunks_exact(SIDE * SIDE * 4).enumerate() {
                for (level, (w, h, texels)) in crate::terrain::byte_mips(SIDE as u32, SIDE as u32, 4, texels).iter().enumerate() {
                    crate::util::write_texture_layer(queue, &beds, level as u32, (k * 2 + layer) as u32, *w, *h, texels, 4);
                }
            }
            let first = indices.len() as u32;
            kinds.push(Kind {
                picture: [lode.corner[0], lode.corner[1], lode.span, k as f32 * 2.0],
                bounds: lode.bounds,
                triangles: first..first + lode.indices.len() as u32,
                corners: vertices.len() as i32,
            });
            vertices.extend_from_slice(&lode.vertices);
            indices.extend_from_slice(&lode.indices);
        }
        let held = |label: &str, usage: wgpu::BufferUsages, bytes: &[u8]| {
            // (Never empty: a buffer has to hold something.)
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.len().max(4) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            if !bytes.is_empty() { queue.write_buffer(&buffer, 0, bytes); }
            buffer
        };
        let beds = beds.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        self.lodes = Some(Lodes {
            group: self.group(device, &beds),
            beds,
            vertices: held("ore corners", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices)),
            indices: held("ore triangles", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
            kinds,
        });
    }

    /// The deposits seen this frame.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, deposits: &[Deposit]) {
        self.seen = 0;
        self.out.clear();
        let Some(lodes) = &self.lodes else { return };
        self.scratch.clear();
        for (k, kind) in lodes.kinds.iter().enumerate() {
            // (Those with their metal out first: one draw for them.)
            let first = self.scratch.len() as u32;
            for out in [true, false] {
                for d in deposits.iter().filter(|d| d.kind as usize == k && (d.out > 0.0) == out) {
                    self.scratch.push(DepositGpu {
                        at: [d.pos[0], d.pos[1], d.pos[2], d.out],
                        taken: [d.taken[0] - d.pos[0], d.taken[1] - d.pos[2], d.taken[2] - d.pos[0], d.taken[3] - d.pos[2]],
                        gone: d.gone,
                        picture: kind.picture,
                        bounds: kind.bounds,
                    });
                }
                let last = self.scratch.len() as u32;
                if out && last > first && !kind.triangles.is_empty() { self.out.push((k, first..last)); }
            }
        }
        if self.scratch.is_empty() { return; }
        if (self.deposits.size() as usize) < std::mem::size_of_val(&self.scratch[..]) { self.deposits = Self::room_for(device, self.scratch.len().next_power_of_two()); }
        queue.write_buffer(&self.deposits, 0, bytemuck::cast_slice(&self.scratch));
        self.seen = self.scratch.len() as u32;
    }

    /// The metal, with what stands on the ground; `detail`: the ground's materials.
    pub(crate) fn draw_mass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, detail: &'a wgpu::BindGroup) {
        let Some(lodes) = self.lodes.as_ref().filter(|_| !self.out.is_empty()) else { return };
        let Some(group) = &lodes.group else { return };
        pass.set_pipeline(&self.mass);
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(2, detail, &[]);
        pass.set_vertex_buffer(0, self.deposits.slice(..));
        pass.set_vertex_buffer(1, lodes.vertices.slice(..));
        pass.set_index_buffer(lodes.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, deposits) in &self.out {
            pass.draw_indexed(lodes.kinds[*k].triangles.clone(), lodes.kinds[*k].corners, deposits.clone());
        }
    }

    /// The beds, right after the ground they lie on; `detail`: its materials.
    pub(crate) fn draw_beds<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, detail: &'a wgpu::BindGroup) {
        let Some(group) = self.lodes.as_ref().filter(|_| self.seen > 0).and_then(|l| l.group.as_ref()) else { return };
        pass.set_pipeline(&self.bed);
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(2, detail, &[]);
        pass.set_vertex_buffer(0, self.deposits.slice(..));
        pass.draw(0..BED_CORNERS, 0..self.seen);
    }
}
