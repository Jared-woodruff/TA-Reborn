//! What is cut out along a painted outline, the billboards (`cutout`, sprite.wgsl) and the 3D trees' leaves (`fs_cutout`,
//! foliage.wgsl), drawn on the card by the shaders the game has: which samples of each pixel they take.

use crate::compiling::Pipelines;

/// The card, drawing pictures of one triangle, 16 pixels square.
struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// With how many samples a pixel it can.
    counts: Vec<u32>,
}

const SIDE: usize = 16;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Bench {
    fn new() -> Bench {
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        // (Two and eight samples a pixel are the card's own to offer.)
        let own = adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: own, ..Default::default() })).unwrap();
        let offered = adapter.get_texture_format_features(FORMAT).flags;
        let counts: Vec<u32> = [1, 2, 4, 8].into_iter().filter(|&n| n == 1 || n == 4 || (!own.is_empty() && offered.sample_count_supported(n))).collect();
        println!("{counts:?} samples a pixel");
        Bench { device, queue, counts }
    }

    /// How much of each pixel (0 to 255) `fragment` covers of the triangle `test_vertex` gives.
    fn covered(&self, module: &wgpu::ShaderModule, fragment: &str, samples: u32, constants: &[(&str, f64)]) -> Vec<u8> {
        let mut constants = constants.to_vec();
        constants.push(("SCENE_SAMPLES", samples as f64));
        let options = || wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
        let pipeline = self.device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState { module, entry_point: Some("test_vertex"), buffers: &[], compilation_options: options() },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module, entry_point: Some(fragment), targets: &[Some(FORMAT.into())], compilation_options: options() }),
            multiview_mask: None,
            cache: None,
        });
        let size = wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 };
        let texture = |sample_count: u32, usage: wgpu::TextureUsages| {
            self.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage, view_formats: &[] })
        };
        let target = texture(1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let view = target.create_view(&Default::default());
        let multisampled = (samples > 1).then(|| texture(samples, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
        let row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let read = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: row as u64 * SIDE as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: multisampled.as_ref().unwrap_or(&view),
                    depth_slice: None,
                    resolve_target: multisampled.as_ref().map(|_| &view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.draw(0..3, 0..1);
        }
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(SIDE as u32) };
        encoder.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout }, size);
        self.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let bytes = read.get_mapped_range(..).unwrap();
        (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| y * row as usize + x * 4)).map(|i| bytes[i]).collect()
    }
}

/// An outline through the picture's middle, off every sample there is (by an odd 32nd): inside it lies to `A` across to the
/// right and `B` down. A painting has it as TA Reborn's have theirs: alpha a half on it, more inside.
const OUTLINE: &str = r#"
override A: f32 = 0.0;
override B: f32 = 1.0;
// Paintings: all of it there, without an outline; how near the eye is; how much of it is drawn (as `SpriteInstance::shown`,
// or as the model's `fade`).
override WHOLE: f32 = -1.0;
override EYE: f32 = 500.0;
override SHOWN: f32 = 1.0;
const MIDDLE = vec2<f32>(8.03125);
fn inside(at: vec2<f32>) -> f32 { return dot(at - MIDDLE, vec2<f32>(A, B)); }
fn all_over(i: u32) -> vec2<f32> { return array<vec2<f32>, 3>(vec2<f32>(-16.0, -16.0), vec2<f32>(64.0, -16.0), vec2<f32>(-16.0, 64.0))[i]; }
fn on_screen(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(at.x / 8.0 - 1.0, 1.0 - at.y / 8.0, 0.5, 1.0); }
fn painted(uv: vec2<f32>) -> vec4<f32> {
    let alpha = clamp(0.5 + 0.04 * inside(uv * 16.0) / length(vec2<f32>(A, B)), 0.0, 1.0);
    return vec4<f32>(1.0, 1.0, 1.0, select(alpha, WHOLE, WHOLE >= 0.0));
}
"#;

/// The ways the outline runs.
const WAYS: [(f64, f64); 11] = [(0.0, 1.0), (1.0, 0.0), (3.0, 4.0), (-3.0, 4.0), (4.0, -3.0), (-4.0, -3.0), (1.0, 2.0), (-2.0, 1.0), (1.0, -6.0), (5.0, 12.0), (-12.0, 5.0)];

/// The shader's text from `start` until `end`.
fn section<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let at = text.find(start).expect(start);
    &text[at..at + text[at..].find(end).expect(end)]
}

/// The masks of common.wgsl.
fn masks() -> &'static str {
    section(include_str!("shaders/common.wgsl"), "fn handover_dither", "// Points of a disc")
}

/// A triangle with the outline for its edge, which the card itself cuts (`edge`); and `outline_mask` alone (`mask`).
fn plain(bench: &Bench) -> wgpu::ShaderModule {
    let shader = r#"
override EDGE: bool = true;
struct Out { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };
@vertex
fn test_vertex(@builtin(vertex_index) i: u32) -> Out {
    let along = vec2<f32>(-B, A) * 40.0;
    let half = array<vec2<f32>, 3>(MIDDLE - along, MIDDLE + along, MIDDLE + vec2<f32>(A, B) * 40.0);
    let at = select(all_over(i), half[i], EDGE);
    return Out(on_screen(at), at);
}
@fragment
fn edge(in: Out) -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
@fragment
fn mask(in: Out) -> Covered {
    let v = inside(in.at);
    let mask = outline_mask(v, vec2<f32>(dpdx(v), dpdy(v)));
    if (mask == 0u) {
        discard;
    }
    return Covered(vec4<f32>(1.0), mask);
}
"#;
    crate::util::shader_standalone(&bench.device, "a triangle's edge", &format!("{}{OUTLINE}{shader}", masks()))
}

/// A billboard's fragments as the game has them, of a painting all over the picture.
fn billboard(bench: &Bench) -> wgpu::ShaderModule {
    let source = include_str!("shaders/sprite.wgsl");
    let production = section(source, "@fragment\nfn fs_cutout(in", "fn cutout_color").replace("textureSample(atlas, atlas_sampler, in.uv)", "painted(in.uv)").replace("textureDimensions(atlas, 0)", "vec2<u32>(16u)");
    let shader = r#"
struct Frame { camera_pos: vec4<f32> };
var<private> frame: Frame;
fn footprint_taps(dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> { return vec2<f32>(1.0); }
fn footprint(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, rect: vec4<f32>, n: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }
fn hd_sprite(uv: vec2<f32>, rect: vec4<f32>) -> vec3<f32> { return vec3<f32>(1.0); }
fn cutout_color(in: VOut, t: vec4<f32>) -> vec4<f32> { return t; }
@vertex
fn test_vertex(@builtin(vertex_index) i: u32) -> VOut {
    var out: VOut;
    let at = all_over(i);
    out.clip = on_screen(at);
    out.uv = at / 16.0;
    out.world = vec3<f32>((at - MIDDLE) * 0.001, 0.0);
    out.params = vec4<f32>(1.0, 1.0, SHOWN, 0.0);
    return out;
}
@fragment
fn test_fragment(in: VOut) -> Covered {
    frame.camera_pos = vec4<f32>(0.0, 0.0, EYE, 1.0);
    return fs_cutout(in);
}
"#;
    // (An entry point cannot be called.)
    let production = production.replacen("@fragment\n", "", 1);
    crate::util::shader_standalone(&bench.device, "a billboard's outline", &format!("{}{OUTLINE}{}{production}{shader}", masks(), section(source, "struct VOut", "fn corner")))
}

/// Leaves' fragments as the game has them, on a card all over the picture, square to the eye.
fn leaves(bench: &Bench) -> wgpu::ShaderModule {
    let source = include_str!("shaders/foliage.wgsl");
    let production = section(source, "@fragment\nfn fs_cutout(in", "@fragment\nfn fs_cutout_reflection").replace("textureSample(layers, layer_sampler, in.uv, in.layer)", "painted(in.uv)");
    let production = production.replacen("@fragment\n", "", 1);
    let shader = r#"
struct Frame { camera_pos: vec4<f32> };
var<private> frame: Frame;
var<private> sight: vec4<f32>;
override LAYER: u32 = 0;
fn saturate(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn view_dir(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0, 0.0, 1.0); }
fn shade(in: VOut, albedo: vec3<f32>, n: vec3<f32>, leaf: bool) -> vec3<f32> { return albedo; }
fn snowed(c: vec3<f32>, in: VOut, across: vec3<f32>) -> vec3<f32> { return c; }
fn charred(c: vec3<f32>, amount: f32) -> vec3<f32> { return c; }
fn char_of(in: VOut) -> f32 { return 0.0; }
@vertex
fn test_vertex(@builtin(vertex_index) i: u32) -> VOut {
    var out: VOut;
    let at = all_over(i);
    out.clip = on_screen(at);
    out.uv = at / 16.0;
    out.world = vec3<f32>((at - MIDDLE) * 0.001, 0.0);
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    out.tint = vec4<f32>(1.0);
    out.layer = LAYER;
    out.fade = SHOWN;
    out.lod_range = vec2<f32>(0.0, 1.0);
    return out;
}
@fragment
fn test_fragment(in: VOut) -> Covered {
    frame.camera_pos = vec4<f32>(0.0, 0.0, EYE, 1.0);
    return fs_cutout(in);
}
"#;
    let parts = [masks(), OUTLINE, section(source, "const TWIGS_LAYER", "\n\n"), section(source, "struct VOut", "struct Placed"), section(source, "fn near_fade", "// The lit colour"), section(source, "fn detail_mask", "@fragment"), &production, shader];
    crate::util::shader_standalone(&bench.device, "leaves' outline", &parts.join("\n"))
}

/// How much of the picture that is, in pixels.
fn pixels(picture: &[u8]) -> f64 {
    picture.iter().map(|&p| p as f64 / 255.0).sum()
}

/// A painted outline covers the very samples of each pixel that a triangle with the same edge covers, whatever way it runs,
/// with one sample a pixel and with as many as the card has: `outline_mask` by itself, a billboard's and the leaves'.
#[test]
#[ignore = "requires a graphics adapter"]
fn gpu_a_painted_outline_is_cut_as_a_triangles_edge() {
    let bench = Bench::new();
    let (plain, billboard, leaves) = (plain(&bench), billboard(&bench), leaves(&bench));
    for &samples in &bench.counts {
        for (a, b) in WAYS {
            let way = [("A", a), ("B", b)];
            let what = format!("{samples} samples, inside to ({a}, {b})");
            let edge = bench.covered(&plain, "edge", samples, &way);
            assert!(edge.contains(&0) && edge.contains(&255), "{what}: there is an edge");
            // (Two samples lie on a diagonal: an edge along it never has one of them alone.)
            assert!(samples < 4 || a == 0.0 || b == 0.0 || edge.iter().filter(|&&p| p != 0 && p != 255).count() > 8, "{what}: a smooth one");
            assert_eq!(bench.covered(&plain, "mask", samples, &[way[0], way[1], ("EDGE", 0.0)]), edge, "{what}: the mask");
            // (As many, and the same ones: of the triangle itself the mask takes nothing away.)
            assert_eq!(bench.covered(&plain, "mask", samples, &way), edge, "{what}: the very samples");
            let (painted, leaf) = (bench.covered(&billboard, "test_fragment", samples, &way), bench.covered(&leaves, "test_fragment", samples, &way));
            if samples > 1 {
                assert_eq!(painted, edge, "{what}: a billboard");
                assert_eq!(leaf, edge, "{what}: leaves");
            } else {
                // One sample a pixel: a billboard has every pixel its outline touches, leaves as many as they cover.
                let inside = |x: usize, y: usize| a * (x as f64 - 8.03125) + b * (y as f64 - 8.03125) > 0.0;
                let touched: Vec<u8> = (0..SIDE * SIDE).map(|i| (i % SIDE, i / SIDE)).map(|(x, y)| if [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().any(|&(x, y)| inside(x, y)) { 255 } else { 0 }).collect();
                assert_eq!(painted, touched, "{what}: a billboard");
                assert!((pixels(&leaf) - pixels(&edge)).abs() <= 8.0, "{what}: leaves, {} pixels of {}", pixels(&leaf), pixels(&edge));
            }
        }
    }
}

/// A painting handing over to its model: the two share every sample between them, no more and no fewer.
#[test]
#[ignore = "requires a graphics adapter"]
fn gpu_a_painting_and_its_model_share_every_sample() {
    let bench = Bench::new();
    let (billboard, leaves) = (billboard(&bench), leaves(&bench));
    for &samples in &bench.counts {
        for taken in [0.0, 0.125, 0.25, 0.5, 0.8125, 1.0] {
            let painting = bench.covered(&billboard, "test_fragment", samples, &[("WHOLE", 1.0), ("SHOWN", 1.0 - taken)]);
            let model = bench.covered(&leaves, "test_fragment", samples, &[("WHOLE", 1.0), ("SHOWN", taken)]);
            assert!(painting.iter().zip(&model).all(|(&p, &m)| (p as i32 + m as i32 - 255).abs() <= 1), "{samples} samples, {taken} taken: {painting:?} and {model:?}");
            assert!((pixels(&model) - taken * 256.0).abs() < 3.0, "{samples} samples, {taken} taken: {} pixels", pixels(&model));
        }
    }
}

/// Before the eye both fade away, over their own way there; twigs thinner than a pixel show as much as they cover.
#[test]
#[ignore = "requires a graphics adapter"]
fn gpu_cut_outs_fade_before_the_eye() {
    let bench = Bench::new();
    let (billboard, leaves) = (billboard(&bench), leaves(&bench));
    for &samples in &bench.counts {
        let of = |module: &wgpu::ShaderModule, eye: f64, shown: f64| pixels(&bench.covered(module, "test_fragment", samples, &[("WHOLE", 1.0), ("EYE", eye), ("SHOWN", shown)])) / 256.0;
        let near = |left: f64, want: f64| (left - want).abs() < 0.01;
        // (With one sample a pixel a painting is there whole until it is gone.)
        let half = if samples == 1 { 1.0 } else { 0.5 };
        assert!(near(of(&billboard, 60.0, 1.0), 1.0) && near(of(&billboard, 29.0, 1.0), half) && near(of(&billboard, 11.0, 1.0), 0.0), "{samples} samples: a billboard");
        assert!(near(of(&billboard, 29.0, 0.5), half / 2.0), "{samples} samples: a billboard handing over, {}", of(&billboard, 29.0, 0.5));
        assert!(near(of(&leaves, 30.0, 1.0), 1.0) && near(of(&leaves, 18.0, 1.0), 0.5) && near(of(&leaves, 13.0, 1.0), 0.0), "{samples} samples: leaves");
        assert!(near(of(&leaves, 18.0, 0.5), 0.25), "{samples} samples: leaves handing over, {}", of(&leaves, 18.0, 0.5));
        let twigs = pixels(&bench.covered(&leaves, "test_fragment", samples, &[("WHOLE", 0.25), ("LAYER", 5.0)])) / 256.0;
        assert!(near(twigs, if samples == 1 { 0.0 } else { 0.25 }), "{samples} samples: twigs, {twigs}");
    }
}
