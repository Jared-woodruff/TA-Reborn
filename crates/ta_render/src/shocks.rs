//! Shock fronts running out over the ground from big blasts (see `shaders/shock.wgsl`): a band
//! of dust thrown up off the ground, as wide as the world says, in the ground's own colour: a
//! rolling front of billows lit by the sun, thinning behind it into rays and breaking up as it
//! goes, with a blast's light caught along its front for its first moments. Drawn with the opaque
//! scene after the ground and what lies on it, as the selection's rings are, so that what stands
//! in front of a front hides it; blended over the picture and its depth not kept (it is dust, not
//! a surface: the smoke and the water drawn later go over it as they would over the ground).
//! With the heat haze on, the air each front pushes out is drawn with the blasts' hot air
//! ([`ShockRenderer::draw_air`], see `heat.rs`), shimmering just ahead of its dust.
//!
//! The game hands a front for each blast every frame, grown and faded as it runs out:
//!
//! ```ignore
//! renderer.prepare_shocks(&[ShockInstance::new([x, z], sea_level, front, trail, age, seed)
//!     .dust([1.4, 1.35, 1.25], 0.5)
//!     .glow([2.4, 1.4, 0.6])
//!     .air(0.8)]);
//! ```

use bytemuck::{Pod, Zeroable};

use crate::compiling::Pipelines as _;
use crate::util::depth_state;

/// A shock front this frame (see the module's notes and `shock.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct ShockInstance {
    /// The middle (x, z), the lowest it lies (y: the sea's surface: over the water it lies on it)
    /// and the front's radius (w), world units.
    pub centre: [f32; 4],
    /// The dust's tint on the painted ground's colour (rgb, linear: over 1 lightens it) and its
    /// opacity at the front (a); a front of light alone has none.
    pub dust: [f32; 4],
    /// Light caught along the front (rgb, linear HDR, added) and the heat of the air it pushes
    /// out (a: as a heat source's strength, see `heat.rs`).
    pub glow: [f32; 4],
    /// How far the band trails behind its front (x, world units), how far through its life it is
    /// (y, 0..1: it breaks up and thins as it goes), its seed (z, 0..1: where it breaks) and how
    /// much its front wanders round the ring (w, 0..1).
    pub shape: [f32; 4],
}

impl ShockInstance {
    /// A front `front` out from `centre` (world x, z), lying no lower than `lowest`, trailing
    /// `trail` behind, `age` (0..1) through its life, its pattern `seed` (0..1); no dust and no
    /// light yet (see [`ShockInstance::dust`], [`ShockInstance::glow`]); its front wanders.
    pub fn new(centre: [f32; 2], lowest: f32, front: f32, trail: f32, age: f32, seed: f32) -> Self {
        ShockInstance { centre: [centre[0], lowest, centre[1], front], dust: [0.0; 4], glow: [0.0; 4], shape: [trail, age, seed, 1.0] }
    }

    /// Its dust: the tint on the ground's colour and the opacity at the front.
    pub fn dust(mut self, tint: [f32; 3], opacity: f32) -> Self {
        self.dust = [tint[0], tint[1], tint[2], opacity];
        self
    }

    /// The light caught along its front (linear HDR).
    pub fn glow(mut self, light: [f32; 3]) -> Self {
        self.glow = [light[0], light[1], light[2], self.glow[3]];
        self
    }

    /// The heat of the air it pushes out, shimmering along its front with the heat haze (as a
    /// heat source's strength: 1 a big blast's fireball).
    pub fn air(mut self, heat: f32) -> Self {
        self.glow[3] = heat;
        self
    }

    /// How much its front wanders round the ring (0: a true circle).
    pub fn wander(mut self, share: f32) -> Self {
        self.shape[3] = share;
        self
    }
}

/// Sides round a band, and rows of them across it (as in the shader).
const SEGMENTS: u32 = 96;
const ROWS: u32 = 4;

/// The shader's source: the shared noise ahead of it (the common declarations go on in
/// `util::shader`).
pub(crate) fn shader_source() -> String {
    format!("{}\n{}", crate::wgsl!("noise.wgsl"), crate::wgsl!("shock.wgsl"))
}

pub struct ShockRenderer {
    pipeline: wgpu::RenderPipeline,
    /// The air they push out, into the heat haze's alpha (see `heat.rs`).
    air: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The painted ground's colours, a texel to a 32 px tile (a stand-in before a map is loaded).
    ground: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    count: u32,
}

impl ShockRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_layout: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> Self {
        let shader = crate::util::shader(device, "shock fronts", &shader_source());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shock fronts' ground"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("shock fronts"), bind_group_layouts: &[Some(frame_layout), Some(&layout)], immediate_size: 0 });
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ShockInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
        })];
        let make = |label: &str, entry: &str, target: wgpu::ColorTargetState| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_shock"), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(depth_state(false)),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(entry), targets: &[Some(target)], compilation_options: Default::default() }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make(
            "shock fronts",
            "fs_shock",
            wgpu::ColorTargetState {
                format: hdr,
                // Over the picture (premultiplied, the light added); the target's alpha (the
                // heat's) kept.
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
                    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            },
        );
        // (Into the heat alone, as the heat sources are.)
        let air = make("shock fronts' air", "fs_shock_air", wgpu::ColorTargetState { format: hdr, blend: Some(crate::heat::HEAT_BLEND), write_mask: wgpu::ColorWrites::ALPHA });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shock fronts' ground"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // (Before a map: sandy ground, as the particles' stand-in.)
        let stand_in = crate::util::Target::new(device, "shock fronts' ground stand-in", 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        crate::util::write_texture_level(queue, &stand_in.texture, 0, 1, 1, &[196, 178, 146, 255], 4);
        let ground = Self::ground_group(device, &layout, &sampler, &stand_in.view);
        ShockRenderer { pipeline, air, layout, sampler, ground, buffer: Self::make_buffer(device, 16), count: 0 }
    }

    fn ground_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, colors: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shock fronts' ground"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(colors) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }],
        })
    }

    /// A new map's painted ground: its tiles' colours (see `TerrainGpu::tile_colors`).
    pub fn set_ground(&mut self, device: &wgpu::Device, colors: &wgpu::TextureView) {
        self.ground = Self::ground_group(device, &self.layout, &self.sampler, colors);
    }

    fn make_buffer(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("shock fronts"), size: (n * std::mem::size_of::<ShockInstance>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shocks: &[ShockInstance]) {
        self.count = shocks.len() as u32;
        if shocks.is_empty() {
            return;
        }
        let bytes = std::mem::size_of_val(shocks) as u64;
        if bytes > self.buffer.size() {
            self.buffer = Self::make_buffer(device, shocks.len().next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(shocks));
    }

    /// Draws them (the frame's group bound at 0).
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_with(pass, &self.pipeline);
    }

    /// Draws the air they push out into the heat haze (with the heat sources, at the end of the
    /// scene pass: see `heat.rs`; the frame's group bound at 0).
    pub fn draw_air<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_with(pass, &self.air);
    }

    fn draw_with<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.ground, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..SEGMENTS * ROWS * 6, 0..self.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fronts_light_and_air_are_set_in_any_order() {
        let a = ShockInstance::new([1.0, 2.0], 3.0, 40.0, 8.0, 0.25, 0.5).glow([1.0, 0.5, 0.25]).air(0.8).dust([1.4; 3], 0.6).wander(0.3);
        let b = ShockInstance::new([1.0, 2.0], 3.0, 40.0, 8.0, 0.25, 0.5).wander(0.3).air(0.8).dust([1.4; 3], 0.6).glow([1.0, 0.5, 0.25]);
        assert_eq!(a, b);
        assert_eq!(a.glow, [1.0, 0.5, 0.25, 0.8]);
        assert_eq!(a.centre, [1.0, 3.0, 2.0, 40.0]);
        assert_eq!(a.shape, [8.0, 0.25, 0.5, 0.3]);
    }
}
