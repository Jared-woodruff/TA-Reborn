//! TA's ground art as HD surfaces draw it up close (`hd_ground`, terrain.wgsl), run on the card over small paintings made
//! here: the dither's weave goes, and what TA drew stays as crisp as it was drawn.

use crate::compiling::Pipelines;

/// The side of a painting, in pixels.
const SIDE: usize = 24;

/// A graphics card, and the shader's function on it.
struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
}

/// `None` without a graphics card.
fn bench() -> Option<Bench> {
    let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("no graphics card: skipped");
        return None;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
    let terrain = include_str!("shaders/terrain.wgsl");
    let from = terrain.find("const PLATE_RELIEF").expect("how high plating stands");
    let own = &terrain[from..from + terrain[from..].find("// The art at mip `lod`").expect("the end of `hd_ground`")];
    let source = format!(
        r#"
const PLATED: bool = false;
@group(0) @binding(0) var<storage, read_write> at: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> painting: array<vec4<f32>, {texels}>;
struct ArtBlock {{ lod: u32 }};
fn art_block(first: vec2<i32>, span: i32, lod: u32) -> ArtBlock {{ return ArtBlock(lod); }}
fn art_block_texel(b: ArtBlock, p: vec2<i32>) -> vec4<f32> {{
    let t = vec2<u32>(clamp(p, vec2<i32>(0), vec2<i32>({last})));
    return painting[t.y * {SIDE}u + t.x];
}}
fn luminance(c: vec3<f32>) -> f32 {{ return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }}
{own}
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    let p = at[id.x];
    at[id.x] = vec4<f32>(hd_ground(p.xy, p.z, p.w, 0.0).color, 1.0);
}}
"#,
        texels = SIDE * SIDE,
        last = SIDE - 1,
    );
    let module = crate::util::shader_standalone(&device, "the ground's paint", &source);
    let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
    Some(Bench { device, queue, pipeline })
}

/// The art as `paint` has it at each pixel, seen at `points` (in art pixels, a pixel's middle at a half), `large` magnified
/// and with outlines: the colours there.
fn seen(bench: &Bench, paint: impl Fn(usize, usize) -> [f32; 3], points: &[[f32; 2]], large: f32) -> Vec<[f32; 3]> {
    let Bench { device, queue, pipeline } = bench;
    let places: Vec<[f32; 4]> = points.iter().map(|p| [p[0], p[1], large, large]).collect();
    let texels: Vec<[f32; 4]> = (0..SIDE * SIDE).map(|i| paint(i % SIDE, i / SIDE)).map(|c| [c[0], c[1], c[2], 1.0]).collect();
    let buffer = |bytes: &[u8], usage: wgpu::BufferUsages| {
        let made = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&made, 0, bytes);
        made
    };
    let at = buffer(bytemuck::cast_slice(&places), wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let painting = buffer(bytemuck::cast_slice(&texels), wgpu::BufferUsages::STORAGE);
    let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: at.size(), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let entries = [wgpu::BindGroupEntry { binding: 0, resource: at.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: painting.as_entire_binding() }];
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &entries });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(points.len() as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&at, 0, &read, 0, at.size());
    queue.submit([encoder.finish()]);
    read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    let mapped = read.get_mapped_range(..).unwrap();
    let colours: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&mapped);
    colours.iter().map(|c| [c[0], c[1], c[2]]).collect()
}

/// Places all over the middle of a painting, at every part of a pixel.
fn everywhere() -> Vec<[f32; 2]> {
    (0..400).map(|i| [6.0 + (i % 20) as f32 * 0.57, 6.0 + (i / 20) as f32 * 0.61]).collect()
}

/// How far `c` is from grey `want`, at most.
fn off(c: [f32; 3], want: f32) -> f32 {
    c.iter().map(|v| (v - want).abs()).fold(0.0, f32::max)
}

/// Two tones in turn stand for the one between them, woven whichever way: near to, and as a battle opens.
#[test]
fn gpu_a_dithers_weave_is_taken_out() {
    const TONES: [f32; 2] = [0.17, 0.23];
    let Some(bench) = bench() else { return };
    let weaves: [(&str, fn(usize, usize) -> usize); 3] = [("a chessboard", |x, y| (x + y) % 2), ("columns", |x, _| x % 2), ("rows", |_, y| y % 2)];
    for (name, weave) in weaves {
        for large in [0.0, 0.6, 1.0] {
            let got = seen(&bench, |x, y| [TONES[weave(x, y)]; 3], &everywhere(), large);
            let worst = got.iter().map(|&c| off(c, 0.2)).fold(0.0, f32::max);
            assert!(worst < 0.006, "{name}, {large} magnified: {worst} of a weave of 0.03 is left");
        }
    }
}

/// What TA drew keeps its strength: a crack two pixels wide is as dark as it was painted, a pebble as light, and the plain
/// ground beside them is as it was.
#[test]
fn gpu_what_is_drawn_stays_crisp() {
    let Some(bench) = bench() else { return };
    let crack = |x: usize, _: usize| if (11..13).contains(&x) { [0.06; 3] } else { [0.24; 3] };
    let pebble = |x: usize, y: usize| if (10..13).contains(&x) && (10..13).contains(&y) { [0.4; 3] } else { [0.2; 3] };
    for large in [0.0, 0.6, 1.0] {
        let got = seen(&bench, crack, &[[12.0, 12.3], [12.0, 9.0], [5.0, 12.0], [19.0, 7.5]], large);
        assert!(got[..2].iter().all(|&c| off(c, 0.06) < 0.02), "{large} magnified, in the crack: {:?}", &got[..2]);
        assert!(got[2..].iter().all(|&c| off(c, 0.24) < 0.004), "{large} magnified, beside it: {:?}", &got[2..]);
        let got = seen(&bench, pebble, &[[11.5, 11.5], [5.0, 5.0]], large);
        assert!(off(got[0], 0.4) < 0.03, "{large} magnified, on the pebble: {:?}", got[0]);
        assert!(off(got[1], 0.2) < 0.004, "{large} magnified, beside it: {:?}", got[1]);
    }
}

/// Magnified, a shape's edge takes less of the way from dark to light than the pixel's width it is painted over.
#[test]
fn gpu_a_magnified_shape_has_an_outline() {
    let Some(bench) = bench() else { return };
    let edge = |x: usize, _: usize| if x < 12 { [0.08; 3] } else { [0.3; 3] };
    let across: Vec<[f32; 2]> = (0..=40).map(|i| [11.0 + i as f32 * 0.05, 12.2]).collect();
    // (Of the way across, the part where it is neither nearly dark nor nearly light.)
    let width = |got: &[[f32; 3]]| got.iter().filter(|c| (0.11..0.27).contains(&c[0])).count();
    let (far, near) = (seen(&bench, edge, &across, 0.0), seen(&bench, edge, &across, 1.0));
    println!("an edge over {} and {} of 41 steps", width(&far), width(&near));
    assert!(width(&near) * 4 < width(&far) * 3, "{} steps wide magnified, {} not", width(&near), width(&far));
    assert!(near.windows(2).all(|w| w[1][0] > w[0][0] - 0.004), "from dark to light, without a ripple: {near:?}");
}
