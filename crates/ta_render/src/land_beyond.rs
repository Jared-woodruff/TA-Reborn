//! The height of the land beyond the map's edges (the films' world, see sky.rs), for what comes
//! down on it there: the game's rain, snow and lightning. The graphics card lays that land's
//! vertices itself (`skirt_height` in terrain_common.wgsl), from the heightmap's levels and what
//! lies round the map (surroundings.rs); this is the same function over the same levels and
//! measures, each of its parts under the shader's name for it. Change the two together:
//! `gpu_the_land_beyond_is_the_shaders` runs both over the same ground.

use glam::{IVec2, Vec2, Vec3, Vec4};

use crate::surroundings::AROUND;

/// The land beyond the map's edges, where a frame draws it ([`crate::Renderer::land_beyond`]).
#[derive(Clone, Copy)]
pub struct LandBeyond<'a> {
    /// The map's size and its sea level (world units; no sea at 0).
    size: Vec2,
    sea: f32,
    /// The heightmap's levels, as the shader reads them: each its width, its height and a pair a
    /// texel, the drawn height over 255 and the share of it under the sea.
    levels: &'a [(u32, u32, Vec<f32>)],
    /// What lies round the map (`Surroundings::shape`).
    around: &'a [[f32; 4]; AROUND],
}

impl<'a> LandBeyond<'a> {
    pub(crate) fn new(size: Vec2, sea: f32, levels: &'a [(u32, u32, Vec<f32>)], around: &'a [[f32; 4]; AROUND]) -> Self {
        LandBeyond { size, sea, levels, around }
    }

    /// The land's height at world (`x`, `z`); none on the map, whose ground is its own.
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let xz = Vec2::new(x, z);
        let d = xz.distance(xz.clamp(Vec2::ZERO, self.size));
        (d > 0.0).then(|| self.skirt_height(xz, d))
    }

    fn skirt_height(&self, xz: Vec2, d: f32) -> f32 {
        let sea = self.sea;
        let g = self.beyond_ground_relief(xz, d);
        if sea <= 0.0 {
            return g.x;
        }
        let k = beyond_coast_mix(d);
        let w = beyond_wet_from(g.y, xz, d);
        let land = g.x.max(sea + 0.3 + 0.7 * k);
        let bed = g.x.min(sea - 0.5 - 5.5 * k);
        let near = mix(land, bed, smoothstep(0.3, 0.7, w));
        let coast = sea - 0.4;
        let far = if w < 0.25 {
            mix(land, coast, smoothstep(0.1, 0.25, w))
        } else if w > 0.9 {
            mix(coast, bed, smoothstep(0.9, 0.98, w))
        } else {
            coast
        };
        mix(near, far, k)
    }

    /// The ground's mean height (x) and how much of it lies under the sea (y): the map's mirror
    /// image next to it, further out the far land's.
    fn beyond_ground_relief(&self, xz: Vec2, d: f32) -> Vec2 {
        let k = far_mix(xz, d);
        if k >= 1.0 {
            return self.far_ground(xz, d);
        }
        let near = self.height_mip(self.mirror_point(xz, d), mix(beyond_lod(d), 5.0, k));
        if k <= 0.0 { near } else { near.lerp(self.far_ground(xz, d), k) }
    }

    fn mirror_warp(&self, xz: Vec2, d: f32) -> Vec2 {
        let (q, s) = (xz / 1100.0, xz / 4800.0);
        let wiggle = Vec2::new(noise(q + Vec2::new(3.1, 7.7)), noise(q + Vec2::new(-5.3, 1.9)));
        let sway = Vec2::new(noise(s + Vec2::new(-1.7, 4.3)), noise(s + Vec2::new(6.2, -2.8)));
        wiggle * (d * d / (d + 600.0) * 0.2).min(192.0) + sway * (d * d / (d + 1200.0) * 0.12).min(self.size.min_element() / 6.0)
    }

    fn mirror_point(&self, xz: Vec2, d: f32) -> Vec2 {
        let p = (xz + self.mirror_warp(xz, d)) / (2.0 * self.size);
        let f = (p - p.floor()) * 2.0;
        (Vec2::ONE - (f - Vec2::ONE).abs()) * self.size
    }

    fn round_the_edge(&self, xz: Vec2) -> f32 {
        let (size, half) = (self.size, self.size * 0.5);
        let v = xz - half;
        let s = if v.x.abs() * half.y > v.y.abs() * half.x {
            let z = half.y + v.y * half.x / v.x.abs();
            if v.x > 0.0 { size.x + z } else { 2.0 * (size.x + size.y) - z }
        } else {
            let x = half.x + v.x * half.y / v.y.abs().max(1e-3);
            if v.y > 0.0 { 2.0 * size.x + size.y - x } else { x }
        };
        s / (2.0 * (size.x + size.y))
    }

    /// `around_at` of the shape (its field 0): the share under the sea, the land's height, the
    /// sea bed's and how much the land's heights vary.
    fn around_at(&self, s: f32, width: f32) -> Vec4 {
        let step = 0.25 * width / (2.0 * (self.size.x + self.size.y));
        let mut sum = Vec4::ZERO;
        for t in -1..=1i32 {
            let p = (s + t as f32 * step) * AROUND as f32 - 0.5;
            let a = (p.floor() as i32).rem_euclid(AROUND as i32) as usize;
            let (lo, hi) = (Vec4::from(self.around[a]), Vec4::from(self.around[(a + 1) % AROUND]));
            sum += lo.lerp(hi, p - p.floor()) * (2 - t.abs()) as f32;
        }
        sum * 0.25
    }

    /// `far_ground` with its hills (`relief`).
    fn far_ground(&self, xz: Vec2, d: f32) -> Vec2 {
        let a = self.around_at(self.round_the_edge(xz), d.max(800.0) * 1.5);
        let sea = self.sea;
        let hills = noise(xz / 1800.0 + Vec2::new(4.2, -1.3)) + 0.5 * noise(xz / 760.0 - Vec2::new(2.7, 6.1));
        let rise = (a.w * 1.5).clamp(6.0, 80.0).max(50.0 * smoothstep(1500.0, 8000.0, d));
        let land = (a.y + hills * rise).max(0.0);
        if sea <= 0.0 {
            return Vec2::new(land, 0.0);
        }
        let mixed = smoothstep(0.0, 0.1, a.x) * smoothstep(0.0, 0.1, 1.0 - a.x);
        let (mut raw, mut slope) = (a.x, 0.0);
        if mixed > 0.0 {
            let mut coast = Vec3::ZERO;
            for (scale, shift, weight) in [(5200.0, Vec2::new(1.3, -4.1), 1.0), (2300.0, Vec2::new(-6.2, 2.9), 0.5), (1000.0, Vec2::new(3.7, 8.1), 0.25)] {
                let n = noise_d(xz / scale + shift);
                coast += Vec3::new(n.x, n.y / scale, n.z / scale) * weight;
            }
            raw += coast.x * 1.6 * mixed;
            slope = Vec2::new(coast.y, coast.z).length() * 1.6 * mixed;
        }
        let spacing = (0.2 * d).max(16.0);
        let inland = (0.5 - raw) / slope.max(1e-7) / spacing;
        let w = if inland >= 0.0 {
            (0.5 - 0.25 * inland / 1.5).max(0.25 - 0.15 * (inland - 1.5) / 2.5).max(0.0)
        } else {
            (0.5 - 0.2 * inland).min(1.0)
        };
        let land = mix(sea + 2.0, land.max(sea + 2.0), smoothstep(0.5, 0.3, raw));
        let bed = mix(sea - 4.0, a.z.min(sea - 4.0), smoothstep(0.5, 0.7, raw));
        Vec2::new(mix(land, bed, w), w)
    }

    /// The heightmap's mip `lod` round map position `at`, as the card's sampler reads it: linear
    /// between the texels and between the levels, clamped at the edges.
    fn height_mip(&self, at: Vec2, lod: f32) -> Vec2 {
        let uv = (at / 16.0 + 0.5) / (self.size / 16.0);
        let lod = lod.clamp(0.0, (self.levels.len() - 1) as f32);
        let level = lod as usize;
        let s = self.level_at(uv, level);
        let s = if lod > level as f32 { s.lerp(self.level_at(uv, level + 1), lod - level as f32) } else { s };
        Vec2::new(s.x * 255.0, s.y)
    }

    fn level_at(&self, uv: Vec2, level: usize) -> Vec2 {
        let (w, h, texels) = &self.levels[level];
        let p = uv * Vec2::new(*w as f32, *h as f32) - 0.5;
        let (i, f) = (p.floor().as_ivec2(), p - p.floor());
        let texel = |dx: i32, dz: i32| {
            let (x, z) = ((i.x + dx).clamp(0, *w as i32 - 1), (i.y + dz).clamp(0, *h as i32 - 1));
            let at = (z as usize * *w as usize + x as usize) * 2;
            Vec2::new(texels[at], texels[at + 1])
        };
        texel(0, 0).lerp(texel(1, 0), f.x).lerp(texel(0, 1).lerp(texel(1, 1), f.x), f.y)
    }
}

/// How much of the ground `d` beyond the map is the far land's rather than the map's mirror image.
fn far_mix(xz: Vec2, d: f32) -> f32 {
    const FAR_FROM: f32 = 160.0;
    const FAR_FULL: f32 = 700.0;
    if d * 1.55 <= FAR_FROM {
        return 0.0;
    }
    if d * 0.45 >= FAR_FULL {
        return 1.0;
    }
    let wobble = 1.0 + 0.5 * noise(xz / 1300.0 + Vec2::new(2.3, 5.9)) + 0.25 * noise(xz / 420.0 + Vec2::new(-7.1, 1.4));
    smoothstep(FAR_FROM, FAR_FULL, d * wobble)
}

fn beyond_lod(d: f32) -> f32 {
    (d * 0.15 / 16.0).max(1.0).log2().clamp(0.0, 9.0)
}

fn beyond_coast_mix(d: f32) -> f32 {
    smoothstep(8.0, 128.0, d)
}

fn beyond_wet_from(w: f32, xz: Vec2, d: f32) -> f32 {
    let n = noise(xz / 190.0) + 0.5 * noise(xz / 73.0 + Vec2::new(5.3, 1.7));
    w + n * 0.12 * beyond_coast_mix(d)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// WGSL's, either way round (`low` over `high` falls).
fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// The shaders' noise (noise.wgsl), bit for bit at the lattice.

fn hash_u32(x: u32) -> u32 {
    let h = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (h >> 22) ^ h
}

fn lattice_gradient(i: IVec2) -> Vec2 {
    let h = hash_u32(i.x as u32 ^ hash_u32((i.y as u32).wrapping_add(0x9E37_79B9)));
    Vec2::new((h & 0xFFFF) as f32, (h >> 16) as f32) * (2.0 / 65535.0) - 1.0
}

fn noise_d(p: Vec2) -> Vec3 {
    noise_on(p, lattice_gradient)
}

/// Their `noise` on a lattice that begins again after so many `cells`.
pub(crate) fn noise_within(p: Vec2, cells: i32) -> f32 {
    noise_on(p, |i| lattice_gradient(i.rem_euclid(IVec2::splat(cells)))).x
}

fn noise_on(p: Vec2, gradient: impl Fn(IVec2) -> Vec2) -> Vec3 {
    let fl = p.floor();
    let (i, f) = (fl.as_ivec2(), p - fl);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let [ga, gb, gc, gd] = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|c| gradient(i + c));
    let (va, vb, vc, vd) = (ga.dot(f), gb.dot(f - Vec2::X), gc.dot(f - Vec2::Y), gd.dot(f - Vec2::ONE));
    let k = va - vb - vc + vd;
    let value = va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * k;
    let grad = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd) + du * (Vec2::new(u.y, u.x) * k + Vec2::new(vb, vc) - va);
    Vec3::new(value, grad.x, grad.y)
}

fn noise(p: Vec2) -> f32 {
    noise_d(p).x
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiling::Pipelines as _;
    use crate::surroundings::Surroundings;

    /// A made-up map 160 x 112 cells: rolling hills with a cliff across them, its south-western
    /// part a bay when `sea` is over 0; its heights' levels and what lies round it.
    struct Map {
        cells: (u32, u32),
        sea: f32,
        drawn: Vec<f32>,
        levels: Vec<(u32, u32, Vec<f32>)>,
        around: Surroundings,
    }

    impl Map {
        fn new(sea: f32) -> Map {
            let (w, h) = (160u32, 112u32);
            let drawn: Vec<f32> = (0..w * h)
                .map(|i| {
                    let (x, z) = ((i % w) as f32, (i / w) as f32);
                    let hills = 70.0 + 26.0 * (x * 0.11).sin() * (z * 0.083).cos() + 14.0 * (x * 0.031 + z * 0.19).sin();
                    let cliff = if x + z * 0.6 > 130.0 { 45.0 } else { 0.0 };
                    let bay = (1.0 - Vec2::new(x / 90.0, (h as f32 - z) / 80.0).length()).max(0.0) * 130.0;
                    (hills + cliff - bay).max(4.0)
                })
                .collect();
            let levels = crate::terrain::float_mips(w, h, 2, &crate::terrain::height_texels(&drawn, sea));
            let around = Surroundings::measure(w, h, &drawn, sea, &[]);
            Map { cells: (w, h), sea, drawn, levels, around }
        }

        fn size(&self) -> Vec2 {
            Vec2::new(self.cells.0 as f32, self.cells.1 as f32) * 16.0
        }

        fn land(&self) -> LandBeyond<'_> {
            LandBeyond::new(self.size(), self.sea, &self.levels, &self.around.shape)
        }

        /// Points all round the map, from its edges to `reach` beyond them (a fixed scatter).
        fn points(&self, count: u32, reach: f32) -> Vec<Vec2> {
            let size = self.size();
            let random = |i: u32| hash_u32(i) as f32 / u32::MAX as f32;
            (0..)
                .map(|i| Vec2::new(random(i * 2), random(i * 2 + 1)) * (size + 2.0 * reach) - reach)
                .filter(|p| p.x < 0.0 || p.y < 0.0 || p.x > size.x || p.y > size.y)
                .take(count as usize)
                .collect()
        }
    }

    /// The map's own ground is not the land beyond it; next to the edges the land stands as high
    /// as the map does there, and goes on without a step.
    #[test]
    fn the_land_carries_on_from_the_maps_edges() {
        let map = Map::new(0.0);
        let (land, size) = (map.land(), map.size());
        assert_eq!(land.height(0.0, 0.0), None);
        assert_eq!(land.height(size.x * 0.5, size.y * 0.5), None);
        let (w, h) = map.cells;
        let drawn = |x: u32, z: u32| map.drawn[(z * w + x) as usize];
        for x in 2..w - 2 {
            let north = land.height(x as f32 * 16.0, -0.5).unwrap();
            assert!((north - drawn(x, 0)).abs() < 2.0, "north edge, cell {x}: {north} by {}", drawn(x, 0));
        }
        for z in 2..h - 2 {
            let west = land.height(-0.5, z as f32 * 16.0).unwrap();
            assert!((west - drawn(0, z)).abs() < 2.0, "west edge, cell {z}: {west} by {}", drawn(0, z));
        }
        // (Out from each edge's middle, a unit at a time.)
        for (from, way) in [(Vec2::new(size.x * 0.5, 0.0), -Vec2::Y), (Vec2::new(size.x * 0.5, size.y), Vec2::Y), (Vec2::new(0.0, size.y * 0.5), -Vec2::X), (Vec2::new(size.x, size.y * 0.5), Vec2::X)] {
            let heights: Vec<f32> = (1..2500).map(|d| from + way * d as f32).map(|p| land.height(p.x, p.y).unwrap()).collect();
            let step = heights.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!(step < 4.0, "a step of {step} on the way {way}");
        }
    }

    /// Round a bay some of the land beyond lies under the sea and some over it, its coasts just
    /// under the water (the shoreline is drawn in the water, see terrain_common.wgsl).
    #[test]
    fn the_land_beyond_a_coast_has_its_sea() {
        let map = Map::new(50.0);
        let land = map.land();
        let heights: Vec<f32> = map.points(4000, 1700.0).iter().map(|p| land.height(p.x, p.y).unwrap()).collect();
        assert!(heights.iter().all(|h| h.is_finite() && (0.0..255.0).contains(h)));
        let under = heights.iter().filter(|&&h| h < map.sea - 2.0).count();
        assert!((200..3800).contains(&under), "{under} of 4000 under the sea");
    }

    /// The shader's own `skirt_height` on the graphics card and this module's, over two made-up
    /// maps (one with a bay, one dry), out past where any weather falls.
    #[test]
    #[ignore = "requires a GPU; run with --ignored"]
    fn gpu_the_land_beyond_is_the_shaders() {
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        println!("land beyond: {}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let source = format!(
            "{}\n{}",
            crate::terrain::shader_source_for(crate::terrain::GroundKind { beyond: true, ..crate::terrain::GroundKind::PLAIN }),
            r#"
@group(2) @binding(20) var<storage, read> points: array<vec2<f32>>;
@group(2) @binding(21) var<storage, read_write> heights: array<f32>;
@compute @workgroup_size(64)
fn cs_heights(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&points)) {
        let p = points[id.x];
        heights[id.x] = skirt_height(p, beyond_distance(p));
    }
}
"#
        );
        let module = crate::util::shader(&device, "land beyond", &source);
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("cs_heights"), compilation_options: Default::default(), cache: None });
        let buffer = |bytes: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&b, 0, bytes);
            b
        };
        for (name, sea) in [("bay", 50.0), ("dry", 0.0)] {
            let map = Map::new(sea);
            let (w, h) = map.cells;
            let points = map.points(20_000, 3000.0);
            let mut frame: crate::FrameUniform = bytemuck::Zeroable::zeroed();
            frame.world = [0.0, sea, map.size().x, map.size().y];
            let frame = buffer(bytemuck::bytes_of(&frame), wgpu::BufferUsages::UNIFORM);
            let params = buffer(bytemuck::cast_slice(&[w, h, w / 2, h / 2, 1, 1, 0, 0]), wgpu::BufferUsages::UNIFORM);
            let around = buffer(bytemuck::bytes_of(&map.around), wgpu::BufferUsages::UNIFORM);
            let places = buffer(bytemuck::cast_slice(&points), wgpu::BufferUsages::STORAGE);
            let bytes = points.len() as u64 * 4;
            let heights = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
            let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let heightmap = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: map.levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (level, (lw, lh, texels)) in map.levels.iter().enumerate() {
                crate::util::write_texture_level(&queue, &heightmap, level as u32, *lw, *lh, &crate::terrain::halves(texels), 4);
            }
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
            let group = |index: u32, entries: &[(u32, wgpu::BindingResource<'_>)]| {
                let entries: Vec<wgpu::BindGroupEntry<'_>> = entries.iter().map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() }).collect();
                device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(index), entries: &entries })
            };
            let view = heightmap.create_view(&Default::default());
            let groups = [
                group(0, &[(0, frame.as_entire_binding())]),
                group(1, &[(0, params.as_entire_binding()), (1, wgpu::BindingResource::TextureView(&view)), (5, wgpu::BindingResource::Sampler(&sampler)), (6, around.as_entire_binding())]),
                group(2, &[(20, places.as_entire_binding()), (21, heights.as_entire_binding())]),
            ];
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&pipeline);
                for (i, g) in groups.iter().enumerate() {
                    pass.set_bind_group(i as u32, g, &[]);
                }
                pass.dispatch_workgroups(points.len().div_ceil(64) as u32, 1, 1);
            }
            encoder.copy_buffer_to_buffer(&heights, 0, &read, 0, bytes);
            queue.submit([encoder.finish()]);
            read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
            device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let data = read.get_mapped_range(..).unwrap();
            let drawn: &[f32] = bytemuck::cast_slice(&data);
            let land = map.land();
            let started = std::time::Instant::now();
            let here: Vec<f32> = points.iter().map(|p| land.height(p.x, p.y).unwrap()).collect();
            let each = started.elapsed().as_secs_f64() * 1e9 / points.len() as f64;
            let mut off: Vec<(f32, usize)> = here.iter().zip(drawn).enumerate().map(|(i, (a, b))| ((a - b).abs(), i)).collect();
            off.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mean = off.iter().map(|o| o.0 as f64).sum::<f64>() / off.len() as f64;
            let (most, at) = off[0];
            println!("{name}: {mean:.4} units off in the mean, {most:.3} at most (at {}: {} for {}); {each:.0} ns a point", points[at], here[at], drawn[at]);
            assert!(mean < 0.1 && most < 1.0, "{name}: the land here is not the one drawn");
        }
    }
}
