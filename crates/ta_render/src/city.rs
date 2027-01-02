//! A city's buildings: models of TA Reborn's own (tools/features/city.py) standing in for the paintings
//! TA's city maps are built of, each of the fifteen whole, as the wreck it leaves and as the bare frame
//! that is left of that.
//!
//! They are features like the trees and rocks, in the same library after those ([`FoliageLibrary`]) and
//! drawn in the same passes from the same lists ([`FoliageRenderer`]), but of files of their own, some 27
//! MB on the card, and with pipelines of their own, which only a map with a city needs: the renderer
//! raises them as such a map loads ([`crate::Renderer::raise_city`]). Their surfaces (city.wgsl) are six
//! reliefs without colour, laid on by texture coordinates; a building's own two colours, its stone and
//! its paint, are in its model ([`Built`]).
//!
//! [`FoliageLibrary`]: crate::foliage::FoliageLibrary
//! [`FoliageRenderer`]: crate::foliage::FoliageRenderer
//! [`Built`]: crate::foliage::Built

use anyhow::{Context as _, Result, ensure};

use crate::compiling::Pipelines as _;
use crate::foliage::{FoliageModel, MadeFor, Materials, VERTEX_BUFFERS, Vertex, feature_file, layer_textures, parse, rock_mips, texels};
use crate::gpu::CheckedBufferInit;

/// What they are made of, as the models name it, in the order of city.wgsl's constants.
const MATERIALS: Materials = Materials { layers: &["concrete", "masonry", "plating", "rubble", "steel", "panes"], first_opaque: 0 };

/// Each material's picture.
fn picture(layer: usize) -> std::borrow::Cow<'static, [u8]> {
    match layer {
        0 => feature_file("city/concrete.png", include_bytes!("../features/city/concrete.png")),
        1 => feature_file("city/masonry.png", include_bytes!("../features/city/masonry.png")),
        2 => feature_file("city/plating.png", include_bytes!("../features/city/plating.png")),
        3 => feature_file("city/rubble.png", include_bytes!("../features/city/rubble.png")),
        4 => feature_file("city/steel.png", include_bytes!("../features/city/steel.png")),
        _ => feature_file("city/panes.png", include_bytes!("../features/city/panes.png")),
    }
}

/// The models, with their vertices and indices.
pub(crate) fn models() -> Result<(Vec<FoliageModel>, Vec<Vertex>, Vec<u32>)> {
    let made = parse(&feature_file("city/city.glb", include_bytes!("../features/city/city.glb")), &MATERIALS).context("city.glb")?;
    ensure!(made.0.iter().all(|m| m.built.is_some()), "city.glb: a model without its colours");
    Ok(made)
}

/// Their shader: the scenery's, whose instances, hand-over and light they share, and their own after it.
pub(crate) fn shader_source() -> String {
    format!("{}\n{}", crate::wgsl!("foliage.wgsl"), crate::wgsl!("city.wgsl"))
}

/// The buildings on the card.
pub(crate) struct City {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub layers: wgpu::TextureView,
    /// The scenery's, with these layers in place of its own (bound by the one who holds the rest of it).
    pub bind_group: Option<wgpu::BindGroup>,
    pub scene: wgpu::RenderPipeline,
    /// Mirrored in the water.
    pub reflection: wgpu::RenderPipeline,
}

impl City {
    /// The buildings brought to the card, and their models for the library.
    pub fn raise(device: &wgpu::Device, queue: &wgpu::Queue, made_for: &MadeFor) -> Result<(City, Vec<FoliageModel>)> {
        // (The models read on one core, the pictures on the others.)
        let (read, pictures) = rayon::join(models, || {
            use rayon::prelude::*;
            (0..MATERIALS.layers.len()).into_par_iter().map(|layer| Ok(rock_mips(&texels(&picture(layer)).with_context(|| MATERIALS.layers[layer])?))).collect::<Result<Vec<_>>>()
        });
        let ((models, vertices, indices), pictures) = (read?, pictures?);
        let layers = layer_textures(device, queue, "city layers", pictures);
        let shader = crate::util::shader(device, "city", &shader_source());
        let pipeline = |label: &str, fs: &str, primitive: wgpu::PrimitiveState, samples: u32| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&made_for.layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_city"), buffers: &VERTEX_BUFFERS, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..primitive },
                depth_stencil: Some(crate::util::depth_state(true)),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format: made_for.hdr, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &[("SCENE_SAMPLES", samples as f64)], ..Default::default() },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let city = City {
            vertices: device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("city vertices"), contents: bytemuck::cast_slice(&vertices), usage: wgpu::BufferUsages::VERTEX }),
            indices: device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("city indices"), contents: bytemuck::cast_slice(&indices), usage: wgpu::BufferUsages::INDEX }),
            layers,
            bind_group: None,
            scene: pipeline("city", "fs_city", Default::default(), made_for.samples),
            reflection: pipeline("city reflection", "fs_city_reflection", crate::reflection::primitive(), 1),
        };
        log::info!("a city: {} models, {} vertices, {} triangles", models.len(), vertices.len(), indices.len() / 3);
        Ok((city, models))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foliage::{FoliageLibrary, LODS};
    use glam::Vec3;

    /// The name of building `n` (1..=15), whole (""), wrecked ("b") or a bare frame ("c"), as the game asks for it.
    fn every_name() -> Vec<String> {
        (1..=15).flat_map(|n| ["", "b", "c"].map(|state| format!("city_{n:02}{state}"))).collect()
    }

    #[test]
    fn the_buildings_shipped_load() {
        let (models, vertices, indices) = models().unwrap();
        let names: Vec<&str> = models.iter().map(|m| m.name.as_str()).collect();
        let mut want = every_name();
        want.sort();
        let mut have = names.clone();
        have.sort();
        assert_eq!(have, want, "fifteen buildings, each whole, wrecked and a bare frame");
        assert!(vertices.iter().all(|v| (v.layer as usize) < MATERIALS.layers.len()));
        // (The shader bends by the green what the wind moves: no house.)
        assert!(vertices.iter().all(|v| v.color[1] == 0), "the wind bends no building");
        assert!(vertices.iter().all(|v| v.uv.iter().all(|t| t.abs() < 64.0)), "texture coordinates in tiles, not in the file's steps");
        for m in &models {
            let triangles: Vec<usize> = (0..LODS).map(|lod| m.opaque(lod).1.len() / 3).collect();
            assert!(triangles.windows(2).all(|w| w[1] < w[0]), "{}: fewer and fewer triangles, {triangles:?}", m.name);
            assert!(m.width > 40.0 && m.height > 20.0, "{}: {} by {}", m.name, m.width, m.height);
            let built = m.built.unwrap();
            assert!(built.stone.iter().chain(&built.paint).all(|&c| c > 0.02 && c < 0.6), "{}: {built:?}", m.name);
            assert!(m.footprint.is_some(), "{}: it shades the ground it stands on", m.name);
            // (The game sets one on sloping ground by this: `CITY_FOOT` in its features.rs.)
            let (base, range) = m.opaque(0);
            let lowest = indices[range.start as usize..range.end as usize].iter().map(|&i| vertices[(base as i64 + i as i64) as usize].pos[1]).fold(f32::INFINITY, f32::min);
            assert!(lowest < -3.9, "{}: its walls go on for four units under its foot, {lowest}", m.name);
            for lod in 0..LODS {
                let (base, range) = m.opaque(lod);
                assert!(!range.is_empty() && m.cutout(lod).is_empty(), "{}: nothing of it is cut out", m.name);
                assert!(indices[range.start as usize..range.end as usize].iter().all(|&i| ((base as i64 + i as i64) as usize) < vertices.len()));
            }
        }
    }

    /// A wall broken open shows the inside of the wall behind it, and that has a side there: of all one sees of a
    /// building, from about it and from above, next to nothing is the back of a face, which is not drawn.
    #[test]
    fn nobody_sees_through_a_wall() {
        const ACROSS: usize = 200;
        let (models, vertices, indices) = models().unwrap();
        for m in &models {
            for lod in 0..LODS {
                let (base, range) = m.opaque(lod);
                let at: Vec<Vec3> = indices[range.start as usize..range.end as usize].iter().map(|&i| Vec3::from(vertices[(base as i64 + i as i64) as usize].pos)).collect();
                let (lo, hi) = at.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
                let (middle, scale) = ((lo + hi) * 0.5, ACROSS as f32 / (hi - lo).length());
                for side in 0..8 {
                    let (up, about) = ([0.25f32, 0.75][side / 4], std::f32::consts::FRAC_PI_2 * (side % 4) as f32 + 0.4 + 0.5 * (side / 4) as f32);
                    let way = Vec3::new(up.cos() * about.sin(), up.sin(), up.cos() * about.cos());
                    let right = Vec3::new(about.cos(), 0.0, -about.sin());
                    let high = way.cross(right);
                    // The nearest face at each place of a picture: how near, and whether it is its front that is seen.
                    let mut nearest = vec![(f32::MIN, true); ACROSS * ACROSS];
                    for t in at.chunks_exact(3) {
                        let [a, b, c] = [t[0], t[1], t[2]].map(|p| Vec3::new((p - middle).dot(right), (p - middle).dot(high), (p - middle).dot(way)) * scale + Vec3::new(ACROSS as f32 * 0.5, ACROSS as f32 * 0.5, 0.0));
                        let area = (b - a).truncate().perp_dot((c - a).truncate());
                        if area.abs() < 1e-6 {
                            continue;
                        }
                        let (from, to) = ((a.min(b).min(c) - 0.5).ceil().max(Vec3::ZERO), (a.max(b).max(c) - 0.5).floor());
                        for y in from.y as usize..(to.y + 1.0).clamp(0.0, ACROSS as f32) as usize {
                            for x in from.x as usize..(to.x + 1.0).clamp(0.0, ACROSS as f32) as usize {
                                let p = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                                let (u, v) = (p.perp_dot((c - a).truncate()) / area, (b - a).truncate().perp_dot(p) / area);
                                // (Of a wall's two sides, which lie in one place, the front.)
                                let near = a.z + u * (b.z - a.z) + v * (c.z - a.z) + if area > 0.0 { 0.05 } else { 0.0 };
                                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && near > nearest[y * ACROSS + x].0 {
                                    nearest[y * ACROSS + x] = (near, area > 0.0);
                                }
                            }
                        }
                    }
                    let (seen, backs) = nearest.iter().filter(|(near, _)| *near > f32::MIN).fold((0, 0), |(seen, backs), &(_, front)| (seen + 1, backs + !front as usize));
                    assert!(seen > 2000, "{}", m.name);
                    assert!(backs * 100 < seen, "{}, level {lod}, from side {side}: {backs} of {seen} seen are backs of walls", m.name);
                }
            }
        }
    }

    /// The shader knows each material by its place among them.
    #[test]
    fn the_shader_has_the_materials_in_their_order() {
        let shader = include_str!("shaders/city.wgsl");
        for name in ["plating", "rubble", "steel", "panes"] {
            let place = MATERIALS.layers.iter().position(|l| *l == name).unwrap();
            assert!(shader.contains(&format!("const CITY_{}: u32 = {place}u;", name.to_uppercase())), "{name} at {place}");
        }
    }

    #[test]
    fn a_city_comes_after_the_scenery_and_goes_again() {
        let mut library = FoliageLibrary::load().unwrap();
        let scenery = library.models.len();
        assert_eq!(library.scenery(), scenery);
        assert!(library.id("city_01").is_none());
        for _ in 0..2 {
            library.set_buildings(models().unwrap().0);
            assert_eq!((library.scenery(), library.models.len()), (scenery, scenery + 45));
            for name in every_name() {
                let id = library.id(&name).unwrap_or_else(|| panic!("{name}"));
                assert_eq!(library.get(id).name, name);
                assert!(id as usize >= scenery);
            }
        }
        library.set_buildings(Vec::new());
        assert_eq!(library.models.len(), scenery);
        assert!(library.id("city_01").is_none() && library.id("broadleaf_a").is_some());
    }

    /// The reliefs' pictures are of the size the texture takes, and level on average: a slope that leans would turn a
    /// whole wall out of the light.
    #[test]
    fn the_reliefs_are_level() {
        let linear = |v: u8| {
            let c = v as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        for (layer, name) in MATERIALS.layers.iter().enumerate().take(5) {
            let t = texels(&picture(layer)).unwrap();
            let mean = |channel: usize| t.iter().skip(channel).step_by(4).map(|&v| linear(v)).sum::<f32>() / (t.len() / 4) as f32;
            let [light, across, down] = [0, 1, 2].map(mean);
            assert!((light - 0.5).abs() < 0.06, "{name}: as light as its colour, {light}");
            assert!((across - 0.5).abs() < 0.02 && (down - 0.5).abs() < 0.02, "{name}: {across}, {down}");
        }
    }
}
