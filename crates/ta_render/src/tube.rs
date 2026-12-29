//! The battle on the tube of the room of 1997 (`room.rs`), as the credits' film opens and ends on it: each frame drawn
//! as the window would show it, made into the picture a monitor of the day had ([`PICTURE`], with its smaller copies: the
//! room's glossy things mirror it blurred), and its colours read back a frame or two later, for the light the tube
//! throws round the room.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::compiling::Pipelines as _;
use crate::gpu::CheckedBufferInit;

/// The picture's size: a monitor's of 1997.
pub const PICTURE: (u32, u32) = (640, 480);
/// Its copies, each half the one before; the one its colours are read from (ten pixels by seven).
const LEVELS: u32 = 10;
const READ: u32 = 6;
/// The bytes of a row as it is read back.
const ROW: u32 = 256;

/// Reading back: nothing under way, on its way, there, or refused.
const IDLE: u8 = 0;
const COMING: u8 = 1;
const THERE: u8 = 2;
const REFUSED: u8 = 3;

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

/// The whole frame the battle is drawn into, and the way from it to the picture.
struct Whole {
    texture: wgpu::Texture,
    size: (u32, u32),
    step: wgpu::BindGroup,
}

pub struct Tube {
    whole: Option<Whole>,
    picture: wgpu::Texture,
    view: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    /// Each level from the one over it (the first level's is the whole frame's).
    steps: Vec<wgpu::BindGroup>,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    readbacks: [Readback; 3],
    colours: Option<[[f32; 3]; 9]>,
}

impl Tube {
    pub fn new(device: &wgpu::Device) -> Tube {
        let picture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tube picture"),
            size: wgpu::Extent3d { width: PICTURE.0, height: PICTURE.1, depth_or_array_layers: 1 },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let level = |k: u32| picture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: k, mip_level_count: Some(1), ..Default::default() });
        let levels: Vec<wgpu::TextureView> = (0..LEVELS).map(level).collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tube"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("tube"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let shader = crate::util::shader_standalone(device, "tube", crate::wgsl!("tube.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("tube"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tube"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8UnormSrgb, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let steps = (1..LEVELS as usize)
            .map(|k| {
                let (w, h) = level_size(k as u32);
                step(device, &layout, &sampler, &levels[k - 1], [0.0, 0.0, 1.0, 1.0, 0.5 / w as f32, 0.5 / h as f32])
            })
            .collect();
        let (_, rows) = level_size(READ);
        let readbacks = std::array::from_fn(|_| Readback {
            buffer: device.create_buffer(&wgpu::BufferDescriptor { label: Some("tube colours"), size: (ROW * rows) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }),
            state: Arc::new(AtomicU8::new(IDLE)),
        });
        let view = picture.create_view(&Default::default());
        Tube { whole: None, picture, view, levels, steps, pipeline, layout, sampler, readbacks, colours: None }
    }

    /// What to draw the battle's frame into: as large as the window, in its format (`view`: the format its picture is
    /// written and read through).
    pub fn whole(&mut self, device: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat, view: wgpu::TextureFormat) -> wgpu::Texture {
        if self.whole.as_ref().is_none_or(|w| w.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("battle for the tube"),
                size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[view],
            });
            let from = texture.create_view(&wgpu::TextureViewDescriptor { format: Some(view), ..Default::default() });
            let [x, y, w, h] = middle(size);
            let step = step(device, &self.layout, &self.sampler, &from, [x, y, w, h, 0.5 * w / PICTURE.0 as f32, 0.5 * h / PICTURE.1 as f32]);
            self.whole = Some(Whole { texture, size, step });
        }
        self.whole.as_ref().map(|w| w.texture.clone()).expect("just made")
    }

    /// The picture made from the whole frame, its copies, and its colours on their way.
    pub fn make(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(whole) = &self.whole else { return };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tube") });
        for (level, from) in self.levels.iter().zip(std::iter::once(&whole.step).chain(&self.steps)) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tube"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: level, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store }, depth_slice: None })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, from, &[]);
            pass.draw(0..3, 0..1);
        }
        let free = self.readbacks.iter().position(|r| r.state.load(Ordering::Acquire) == IDLE);
        let (w, h) = level_size(READ);
        if let Some(k) = free {
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: &self.picture, mip_level: READ, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo { buffer: &self.readbacks[k].buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ROW), rows_per_image: Some(h) } },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        queue.submit(Some(encoder.finish()));
        if let Some(k) = free {
            let r = &self.readbacks[k];
            r.state.store(COMING, Ordering::Release);
            let state = r.state.clone();
            r.buffer.map_async(wgpu::MapMode::Read, .., move |result| state.store(if result.is_ok() { THERE } else { REFUSED }, Ordering::Release));
        }
    }

    /// Picks up the colours that have come (never waits for them).
    pub fn collect(&mut self, device: &wgpu::Device) {
        if self.readbacks.iter().any(|r| r.state.load(Ordering::Acquire) == COMING) {
            let _ = device.poll(wgpu::PollType::Poll);
        }
        for r in &self.readbacks {
            match r.state.load(Ordering::Acquire) {
                THERE => {
                    if let Ok(data) = r.buffer.slice(..).get_mapped_range() {
                        let (w, h) = level_size(READ);
                        self.colours = Some(ninths(w as usize, h as usize, ROW as usize, &data));
                    }
                    r.buffer.unmap();
                    r.state.store(IDLE, Ordering::Release);
                }
                REFUSED => r.state.store(IDLE, Ordering::Release),
                _ => {}
            }
        }
    }

    pub fn picture(&self) -> (&wgpu::Texture, &wgpu::TextureView) {
        (&self.picture, &self.view)
    }

    /// The mean colour of each ninth of the picture (linear, row by row from the top left), as it last came back.
    pub fn colours(&self) -> Option<[[f32; 3]; 9]> {
        self.colours
    }
}

fn level_size(k: u32) -> (u32, u32) {
    ((PICTURE.0 >> k).max(1), (PICTURE.1 >> k).max(1))
}

/// The part of a frame `size` large that is on the tube: its middle, as wide to its height as the tube is
/// (left, top, width, height, each a share of the frame).
fn middle(size: (u32, u32)) -> [f32; 4] {
    let wide = size.0.max(1) as f32 / size.1.max(1) as f32;
    let tube = PICTURE.0 as f32 / PICTURE.1 as f32;
    let (w, h) = if wide > tube { (tube / wide, 1.0) } else { (1.0, wide / tube) };
    [(1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h]
}

/// The way from `from` to the next smaller picture: the part of it taken (`[left, top, width, height]`), and how far
/// apart its samples are.
fn step(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, from: &wgpu::TextureView, [x, y, w, h, tap_x, tap_y]: [f32; 6]) -> wgpu::BindGroup {
    let way = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("tube"), contents: bytemuck::cast_slice(&[x, y, w, h, tap_x, tap_y, 0.0, 0.0f32]), usage: wgpu::BufferUsages::UNIFORM });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tube"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: way.as_entire_binding() },
        ],
    })
}

/// The mean colour of each ninth of a picture (linear), its rows `row` bytes apart.
fn ninths(w: usize, h: usize, row: usize, data: &[u8]) -> [[f32; 3]; 9] {
    let mut out = [[0.0f32; 3]; 9];
    for (k, ninth) in out.iter_mut().enumerate() {
        let part = |i: usize, all: usize| (i * all / 3)..((i + 1) * all).div_ceil(3);
        let mut count = 0.0;
        for y in part(k / 3, h) {
            for x in part(k % 3, w) {
                let at = y * row + x * 4;
                let Some(texel) = data.get(at..at + 3) else { continue };
                for (c, v) in ninth.iter_mut().zip(texel) { *c += (*v as f32 / 255.0).powf(2.2); }
                count += 1.0;
            }
        }
        for c in ninth.iter_mut() { *c /= f32::max(count, 1.0); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_the_frame_is_on_the_tube() {
        assert_eq!(middle((1920, 1080)), [0.125, 0.0, 0.75, 1.0]);
        assert_eq!(middle((1024, 768)), [0.0, 0.0, 1.0, 1.0]);
        let tall = middle((1000, 1500));
        assert!(tall[2] == 1.0 && (tall[3] - 0.5).abs() < 1e-5 && (tall[1] - 0.25).abs() < 1e-5, "{tall:?}");
    }

    #[test]
    fn each_ninth_has_its_own_colour() {
        let (w, h) = level_size(READ);
        let (w, h, row) = (w as usize, h as usize, ROW as usize);
        let mut data = vec![0u8; row * h];
        // The left third red.
        for y in 0..h { for x in 0..w / 3 { data[y * row + x * 4] = 255; } }
        let n = ninths(w, h, row, &data);
        for k in [0, 3, 6] { assert!(n[k][0] > 0.6 && n[k][1] == 0.0, "{:?}", n[k]); }
        for k in [2, 5, 8] { assert_eq!(n[k], [0.0; 3]); }
    }

    /// The picture made on the graphics card, of a frame all of one colour: that colour comes back.
    #[test]
    #[ignore = "requires a GPU; run with --ignored"]
    fn a_frame_becomes_the_tubes_picture() {
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
        let mut tube = Tube::new(&device);
        let (written, seen) = (wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Bgra8UnormSrgb);
        let whole = tube.whole(&device, (1280, 720), written, seen);
        let view = whole.create_view(&wgpu::TextureViewDescriptor { format: Some(seen), ..Default::default() });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.5, g: 0.2, b: 0.05, a: 1.0 }), store: wgpu::StoreOp::Store }, depth_slice: None })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        queue.submit([encoder.finish()]);
        assert!(tube.colours().is_none());
        tube.make(&device, &queue);
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        tube.collect(&device);
        for ninth in tube.colours().expect("read back") {
            for (c, want) in ninth.iter().zip([0.5, 0.2, 0.05]) { assert!((c - want).abs() < 0.02, "{ninth:?}"); }
        }
    }
}
