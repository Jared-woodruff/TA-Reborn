//! The material of Reborn's units (TA Reborn's own art, drawn by `tools/units/material.py`): what
//! matte paint on worn steel looks like close up, laid over the paint TA gave each face by its
//! place in the piece (`war_paint` in unit.wgsl). TA stretched each of its small textures over a
//! whole face, a hinge's as coarse as a hull's: the grain, the scratches and the chips along the
//! edges are the material's instead, as fine everywhere, running on from face to face.
//!
//! Two tileable maps, the layers of one array: `paint` for what shows close up (grain, where the
//! paint gives way first, scratches, smudges) and `weather` for what shows of a whole hull
//! (fading, where wear gathers, streaks, stains). What each channel holds is told at the top of
//! the script; the mips average it, so from far off it is plain, matte paint and nothing glitters.

use std::path::Path;
use std::sync::OnceLock;

use crate::terrain::byte_mips;

const SIZE: u32 = 512;
/// The maps, in the order of the array's layers.
const MAPS: [(&str, &[u8]); 2] = [("paint", include_bytes!("../../unit_material/paint.png")), ("weather", include_bytes!("../../unit_material/weather.png"))];

/// One map's levels, the largest first: its width, height and texels.
type Levels = Vec<(u32, u32, Vec<u8>)>;

/// The maps with their mips, decoded once (at a load, beside the units' paint: see
/// `TexturePaint::make`). `TA_UNIT_MATERIAL=<folder>` reads them from there instead of the ones
/// built in, while they are being drawn.
pub(super) fn maps() -> &'static [Levels] {
    static LEVELS: OnceLock<Vec<Levels>> = OnceLock::new();
    LEVELS.get_or_init(read)
}

/// The maps read, on threads of their own and never on rayon's: whoever asks waits for them, and a
/// worker of rayon's that waits takes up other work meanwhile; work that asks for the maps as well
/// (two loads side by side) then waited for itself, for ever.
fn read() -> Vec<Levels> {
    let folder = std::env::var_os("TA_UNIT_MATERIAL").map(std::path::PathBuf::from);
    std::thread::scope(|scope| {
        let reading = MAPS.map(|(name, built_in)| {
            let folder = folder.as_deref();
            scope.spawn(move || levels(name, built_in, folder))
        });
        reading.map(|map| map.join().expect("a map of the units' material")).into()
    })
}

/// One map's levels: from `folder`, if it holds a picture of the map, else the one built in.
fn levels(name: &str, built_in: &[u8], folder: Option<&Path>) -> Levels {
    let own = folder.and_then(|f| std::fs::read(f.join(format!("{name}.png"))).ok());
    let texels = image::load_from_memory_with_format(own.as_deref().unwrap_or(built_in), image::ImageFormat::Png).map(|i| i.into_rgba8()).ok().filter(|i| i.dimensions() == (SIZE, SIZE));
    match texels {
        Some(image) => byte_mips(SIZE, SIZE, 4, image.as_raw()),
        None => {
            log::warn!("unit material {name}: not a picture of {SIZE} x {SIZE}; left out");
            // (Plain paint: no grain, nothing worn, scratched or streaked.)
            byte_mips(SIZE, SIZE, 4, &[128, 255, 0, 0].repeat((SIZE * SIZE) as usize))
        }
    }
}

/// The maps on the card.
pub(crate) fn upload(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let maps = maps();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("unit material"),
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: maps.len() as u32 },
        mip_level_count: SIZE.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, levels) in maps.iter().enumerate() {
        for (level, (w, h, texels)) in levels.iter().enumerate() {
            crate::util::write_texture_layer(queue, &texture, level as u32, layer as u32, *w, *h, texels, 4);
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}

/// How it is read: tiled, from any distance.
pub(super) fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("unit material"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiling::Pipelines as _;

    /// Asked for from several of rayon's jobs at once, the maps are read once and everyone gets
    /// them (see `read`).
    #[test]
    fn maps_asked_for_side_by_side_keep_nobody_waiting() {
        let (done, waiting) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
            for _ in 0..6 {
                let maps: OnceLock<Vec<Levels>> = OnceLock::new();
                pool.scope(|jobs| (0..32).for_each(|_| jobs.spawn(|_| assert_eq!(maps.get_or_init(read).len(), MAPS.len()))));
            }
            done.send(()).unwrap();
        });
        assert!(waiting.recv_timeout(std::time::Duration::from_secs(60)).is_ok(), "a worker waits for itself");
    }

    /// The maps are what the shader takes them for: the paint as TA drew it on average, where it
    /// wears spread evenly over all shares (a share of 0.3 takes three texels in ten), scratches
    /// and stains few; and they tile without a seam.
    #[test]
    fn the_material_is_even_and_tiles() {
        let maps = maps();
        let channel = |map: usize, k: usize| -> Vec<f32> { maps[map][0].2.iter().skip(k).step_by(4).map(|&v| f32::from(v) / 255.0).collect() };
        let mean = |data: &[f32]| data.iter().sum::<f32>() / data.len() as f32;
        let n = SIZE as usize;
        for (map, name) in [(0, "paint"), (1, "weather")] {
            assert!((mean(&channel(map, 0)) - 0.5).abs() < 0.03, "{name}: the paint is neither lightened nor darkened: {}", mean(&channel(map, 0)));
            let mut wears = channel(map, 1);
            wears.sort_by(f32::total_cmp);
            for share in [0.1, 0.3, 0.5, 0.7, 0.9] {
                let at = wears[(share * wears.len() as f32) as usize];
                assert!((at - share).abs() < 0.04, "{name}: a share of {share} takes {at}");
            }
            for k in 0..4 {
                let data = channel(map, k);
                // (How far neighbours differ across the tile's edge, and inside it.)
                let step = |a: usize, b: usize| (data[a] - data[b]).abs();
                let across = (0..n).map(|i| step(i * n, i * n + n - 1) + step(i, (n - 1) * n + i)).sum::<f32>() / (2 * n) as f32;
                let inside = (0..n).flat_map(|i| (1..n).map(move |j| (i, j))).map(|(i, j)| step(i * n + j, i * n + j - 1) + step(j * n + i, (j - 1) * n + i)).sum::<f32>() / (2 * n * (n - 1)) as f32;
                assert!(across < inside * 1.6 + 0.004, "{name}, channel {k}: a seam of {across} where it steps by {inside}");
            }
        }
        assert!(mean(&channel(0, 2)) < 0.12, "scratches are few: {}", mean(&channel(0, 2)));
        assert!(mean(&channel(1, 3)) < 0.35, "stains are few: {}", mean(&channel(1, 3)));
        assert_eq!(maps.iter().map(Vec::len).collect::<Vec<_>>(), [10, 10], "mips down to a texel");
    }

    /// `war_paint`, run as the shader has it, over the edges of a face: no line is drawn where two
    /// faces lie in one plane, a hard outer edge comes out lighter than the paint and no darker
    /// round it but for the primer of a few chips, dirt lies in a crease alone, and from a battle's
    /// height an edge shows as nothing but its light. (The dark line and the lit bevel round every
    /// face were what made Reborn's first units toys.) And from there the paint's lights and darks
    /// stand a little further apart (`DEPTH_FAR`), as far as they may without shimmering, while the
    /// players' colours keep the light they have.
    #[test]
    #[ignore = "requires a GPU; run with --ignored"]
    fn no_face_is_outlined_on_gpu() {
        use crate::gpu::CheckedBufferInit;
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
        let shader = include_str!("../shaders/unit.wgsl");
        let part = |from: &str, to: &str| {
            let start = shader.find(from).unwrap_or_else(|| panic!("unit.wgsl's {from}"));
            &shader[start..start + shader[start..].find(to).unwrap() + to.len()]
        };
        // Each sample: the maps' texels there, how far the edge is, how it folds, a pixel's size.
        let source = format!(
            "{}\n{}\n{}\n{}\nfn ground_dust() -> vec3<f32> {{ return vec3<f32>(0.15, 0.125, 0.095); }}\n{}\n{}",
            part("struct Surface {", "};"),
            part("struct Plate {", "};"),
            part("const GAP:", "\n"),
            part("const RUB:", "const MIDDLING: f32 = 0.22;"),
            part("fn war_paint(", "\n}"),
            r#"
struct Sample { close: vec4<f32>, broad: vec4<f32>, edge: vec4<f32>, team: vec4<f32> };
@group(0) @binding(0) var<storage, read> samples: array<Sample>;
@group(0) @binding(1) var<storage, read_write> lights: array<f32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&samples)) { return; }
    let it = samples[id.x];
    var s: Surface;
    s.albedo = vec3<f32>(0.95, 1.0, 0.65) * it.edge.w;
    s.material = vec2<f32>(0.74, 0.04);
    s.occlusion = 1.0;
    let far = vec4<f32>(1e4);
    let dist = vec4<f32>(it.edge.x, far.yzw);
    let weight = vec4<f32>(it.edge.y, 0.0, 0.0, 0.0);
    war_paint(&s, it.close, it.broad, 1.0, dist, weight, vec4<f32>(it.edge.z), it.edge.z, Plate(1e4, 0.0, 0.0, 0.0, vec2<f32>(0.0)), vec2<f32>(0.0), false, it.team.x > 0.5, false, 1.0);
    lights[id.x] = dot(s.albedo, vec3<f32>(0.2126, 0.7152, 0.0722)) * s.occlusion;
}
"#
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("war paint fixture"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        // (The maps' texels, all over them, from a level as fine as the pixel.)
        const SAMPLES: usize = 4096;
        let maps = maps();
        let texels = |pixel: f32| -> Vec<[f32; 8]> {
            let texel = |map: usize, tile: f32, k: usize| -> [f32; 4] {
                let level = (pixel * SIZE as f32 / tile).max(1.0).log2().round() as usize;
                let (w, h, data) = &maps[map][level.min(maps[map].len() - 1)];
                let i = (k * 7919 + k / 61) % (*w as usize * *h as usize) * 4;
                std::array::from_fn(|c| f32::from(data[i + c]) / 255.0)
            };
            (0..SAMPLES).map(|k| { let (a, b) = (texel(0, 14.0, k), texel(1, 56.0, k * 31)); [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]] }).collect()
        };
        // How light a paint of this light comes out at `edge` from an edge folding by `fold` (1: a
        // hard outer one, -1 a crease, 0 none), and after those the same places far from any.
        let lit = |paint: f32, edge: f32, fold: f32, pixel: f32, team: bool| -> Vec<f32> {
            let texels = texels(pixel);
            let team = f32::from(team);
            let samples: Vec<[f32; 16]> = [edge, 1e4]
                .iter()
                .flat_map(|&d| texels.iter().map(move |t| [t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], d, fold, pixel, paint, team, 0.0, 0.0, 0.0]))
                .collect();
            let input = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&samples), usage: wgpu::BufferUsages::STORAGE });
            let bytes = (samples.len() * 4) as u64;
            let output = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
            let readback = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: input.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: output.as_entire_binding() }],
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups((samples.len() as u32).div_ceil(64), 1, 1);
            }
            encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, bytes);
            queue.submit([encoder.finish()]);
            readback.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("war paint fixture readback"));
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let lights: Vec<f32> = bytemuck::cast_slice(&readback.slice(..).get_mapped_range().unwrap()).to_vec();
            lights[..2 * SAMPLES].to_vec()
        };
        let beside = |paint: f32, edge: f32, fold: f32, pixel: f32| -> Vec<f32> {
            let lights = lit(paint, edge, fold, pixel, false);
            (0..SAMPLES).map(|k| lights[k] / lights[k + SAMPLES]).collect()
        };
        let mean = |data: &[f32]| data.iter().sum::<f32>() / data.len() as f32;
        let darker = |data: &[f32]| data.iter().filter(|&&v| v < 0.85).count() as f32 / data.len() as f32;
        // (Close up a pixel is some 0.03 units, from a battle's height half a unit and more.)
        let (close_up, battle) = (0.03, 0.55);
        for paint in [0.03, 0.2, 0.5] {
            for edge in [0.0, 0.05, 0.2, 0.6, 1.5] {
                let [seam, outer, crease] = [0.0, 1.0, -1.0].map(|fold| beside(paint, edge, fold, close_up));
                eprintln!("paint {paint}, {edge:.2} units from an edge: a seam {:.3}, outer {:.3} ({:.1}% darker), a crease {:.3}", mean(&seam), mean(&outer), darker(&outer) * 100.0, mean(&crease));
                assert!(seam.iter().all(|&v| v == 1.0), "a line where two faces are one plate");
                // (Chips here and there to the steel, which is darker than a white paint.)
                let (most, least) = if paint > 0.4 { (0.2, 0.9) } else { (0.08, 0.98) };
                assert!(darker(&outer) < most && mean(&outer) > least, "an outer edge outlined on paint {paint}, {edge} from it: {}, {} darker", mean(&outer), darker(&outer));
                if edge < 0.1 {
                    assert!(mean(&crease) < 0.6, "no dirt in a crease: {}", mean(&crease));
                }
            }
            assert!(paint > 0.1 || mean(&beside(paint, 0.0, 1.0, close_up)) > 1.5, "a dark paint's edges are worn to the steel");
            for edge in [0.0, 0.3, 1.0] {
                let outer = beside(paint, edge, 1.0, battle);
                eprintln!("paint {paint}, from a battle's height, {edge:.2} units from an outer edge: {:.3} ({:.1}% darker)", mean(&outer), darker(&outer) * 100.0);
                assert!(darker(&outer) < 0.06 && (0.97..1.2).contains(&mean(&outer)), "an edge drawn from a battle's height on paint {paint}: {}", mean(&outer));
            }
        }
        // How many times as light as a dark paint a pale one is, close up and from a battle's height.
        for (team, least, most) in [(false, 1.2, 1.5), (true, 0.95, 1.05)] {
            let [near, far] = [close_up, battle].map(|pixel| mean(&lit(0.5, 1e4, 0.0, pixel, team)) / mean(&lit(0.05, 1e4, 0.0, pixel, team)));
            eprintln!("a pale paint beside a dark one: {near:.2} times as light close up, {far:.2} from a battle's height (a player's colour: {team})");
            assert!((least..most).contains(&(far / near)), "the lights and darks from a battle's height: {near} times close up, {far} from there (a player's colour: {team})");
        }
    }
}
