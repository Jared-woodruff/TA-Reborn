//! Great letters of steel standing on the battlefield: the names of the credits' film
//! (`apps/ta_game/src/steel_letters.rs` moves them). Each is put together of plates, cut from the
//! interface's own letters (`ta_ui::mint::armour::pieces`) and made solid here ([`Shapes::plate`]):
//! as thick as armour, its edges taken off, a gap where one plate meets the next, rivets' heads
//! standing on it. A sign's frame (rails, posts, braces) is bars of steel ([`Shapes::bar`]).
//!
//! Every part has a place of its own each frame ([`Part`]), so that a word can fly together out of
//! the wreckage and be blown apart again. All of them are drawn in one call: a vertex knows its
//! part, whose place and looks are read from a buffer. They stand in the battle's light as the
//! trees and rocks do (`shaders/letters.wgsl`, `common.wgsl`), cast its shadows and stand mirrored
//! in its water, in the units' own worn paint (`model/material.rs`).

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use crate::compiling::Pipelines as _;

/// What a face of a part is, which is what it is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Face {
    /// A plate's front, painted.
    Front = 0,
    /// Its edge, taken off: rubbed to the steel.
    Edge = 1,
    /// How thick it is, seen from the side.
    Side = 2,
    Back = 3,
    /// A rivet's head.
    Rivet = 4,
    /// The frame it stands in.
    Frame = 5,
    /// The side of a cut through a letter, where one plate meets the next.
    Seam = 6,
}

/// A corner of a part.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    /// From the part's own middle.
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    /// Where on the sheet it was cut from (world units): the paint and what has worn of it go on
    /// from plate to plate.
    pub at: [f32; 2],
    /// Which part it is of (the lower twenty bits) and which [`Face`] (the bits over them).
    pub word: u32,
}

/// Where a part is this frame, and how it looks.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub place: Affine3A,
    /// Its paint (linear), and how worn that is (0..1).
    pub paint: [f32; 3],
    pub worn: f32,
    /// What its edges and cuts glow with (linear; the nanolathe's green, a hit's heat).
    pub glow: [f32; 3],
    /// How much of its face glows with them.
    pub face: f32,
    /// How sooty it is (0..1).
    pub soot: f32,
    /// How much of it is there yet, from its foot up (0..1): over that, the nanolathe's lattice.
    pub built: f32,
    /// The heights (world) that is told between.
    pub foot: f32,
    pub head: f32,
}

impl Default for Part {
    fn default() -> Part {
        Part { place: Affine3A::IDENTITY, paint: [0.6; 3], worn: 1.0, glow: [0.0; 3], face: 0.0, soot: 0.0, built: 1.0, foot: 0.0, head: 1.0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PartGpu {
    rows: [[f32; 4]; 3],
    paint: [f32; 4],
    glow: [f32; 4],
    state: [f32; 4],
}

impl From<&Part> for PartGpu {
    fn from(p: &Part) -> PartGpu {
        let (m, t) = (p.place.matrix3, p.place.translation);
        let row = |k: usize| [m.x_axis[k], m.y_axis[k], m.z_axis[k], t[k]];
        PartGpu {
            rows: [row(0), row(1), row(2)],
            paint: [p.paint[0], p.paint[1], p.paint[2], p.worn],
            glow: [p.glow[0], p.glow[1], p.glow[2], p.face],
            state: [p.soot, p.built, p.foot, p.head],
        }
    }
}

/// How a plate is made solid, in the units its outline is in.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    /// How thick it is.
    pub deep: f32,
    /// How much of its front's edge is taken off.
    pub bevel: f32,
    /// How far it keeps from a cut, where the next plate is.
    pub gap: f32,
}

/// The shapes of a sign's parts.
#[derive(Clone, Default)]
pub struct Shapes {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub parts: u32,
}

/// Some of the parts, one after the other, that are seen this frame.
#[derive(Clone, Debug, Default)]
pub struct Run {
    /// The first of them, and where and how each is.
    pub first: u32,
    pub parts: Vec<Part>,
    /// Their triangles among all there are.
    pub triangles: std::ops::Range<u32>,
}

impl Shapes {
    /// A plate, its outline given as ways round it and round the holes in it, `right` being what is
    /// solid and up being less (as `ta_ui::mint::armour::Piece` has them): each corner with whether
    /// the edge from it to the next is a cut. `scale` makes world units of its units, `base` is the
    /// height of what stands at none. The part's number, and where its middle is (right and up of
    /// the letters' beginning and base, world units).
    pub fn plate(&mut self, loops: &[Vec<(Vec2, bool)>], rivets: &[Vec2], solid: Solid, scale: f32, base: f32) -> (u32, Vec2) {
        // Up being more, the way round turned about: what is solid lies to the left.
        let up = |p: Vec2| vec2(p.x, base - p.y);
        let loops: Vec<Vec<(Vec2, bool)>> = loops.iter().map(|l| {
            let n = l.len();
            (0..n).map(|j| (up(l[(n - j) % n].0), l[(n - j - 1) % n].1)).collect()
        }).collect();
        let points = |l: &[Vec<(Vec2, bool)>]| l.iter().map(|l| l.iter().map(|c| c.0).collect::<Vec<Vec2>>()).collect::<Vec<_>>();
        let outline = points(&loops);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for p in outline.iter().flatten() { (low, high) = (low.min(*p), high.max(*p)); }
        let middle = (low + high) / 2.0;

        // Its side goes round a gap in from the cuts; its front, a bevel in from that.
        let cut = |l: usize, k: usize| loops[l][k].1;
        let round = inset(&outline, |l, k| if cut(l, k) { solid.gap } else { 0.0 });
        let face = inset(&round, |l, k| if cut(l, k) { solid.bevel * 0.6 } else { solid.bevel });
        // (How much was taken off there: less on a plate too small for all of it.)
        let taken = outline[0].iter().zip(&face[0]).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
        let taken = if taken < 1e-3 { 0.0 } else { solid.bevel.min(taken) };

        let part = self.parts;
        self.parts += 1;
        let word = |face: Face| part | (face as u32) << 20;
        let (front, back) = (solid.deep / 2.0, -solid.deep / 2.0);
        let at = |p: Vec2, z: f32| (vec3(p.x - middle.x, p.y - middle.y, z) * scale).to_array();
        let sheet = |p: Vec2| (p * scale).to_array();

        let mut flat = |outline: &[Vec<Vec2>], z: f32, faces: f32, kind: Face| {
            let first = self.vertices.len() as u32;
            for p in outline.iter().flatten() {
                self.vertices.push(Vertex { pos: at(*p, z), normal: snorm(vec3(0.0, 0.0, faces)), at: sheet(*p), word: word(kind) });
            }
            for [a, b, c] in triangles(outline) {
                let [a, b, c] = [a, b, c].map(|k| first + k);
                self.indices.extend(if faces > 0.0 { [a, b, c] } else { [a, c, b] });
            }
        };
        flat(&face, front, 1.0, Face::Front);
        flat(&round, back, -1.0, Face::Back);
        // Its edges: what was taken off, and its thickness, every one flat.
        for (l, corners) in round.iter().enumerate() {
            let n = corners.len();
            let mut far = 0.0;
            for k in 0..n {
                let j = (k + 1) % n;
                let (a, b) = (corners[k], corners[j]);
                let along = b - a;
                if along.length_squared() < 1e-6 { continue; }
                let out = vec2(along.y, -along.x).normalize();
                let next = far + along.length();
                let mut quad = |corners: [(Vec2, f32); 4], normal: Vec3, sheet: [[f32; 2]; 4], kind: Face| {
                    let first = self.vertices.len() as u32;
                    for ((p, z), sheet) in corners.into_iter().zip(sheet) {
                        self.vertices.push(Vertex { pos: at(p, z), normal: snorm(normal), at: sheet, word: word(kind) });
                    }
                    self.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
                };
                // (Along the way round and across it on the sheet: scratches run on over the edge.)
                let lie = |from: f32, to: f32| [[far * scale, from * scale], [next * scale, from * scale], [next * scale, to * scale], [far * scale, to * scale]];
                let shoulder = front - taken;
                if taken > 0.0 {
                    let (c, d) = (face[l][j], face[l][k]);
                    let inward = (c.midpoint(d) - a.midpoint(b)).dot(-out).max(1e-3);
                    quad([(a, shoulder), (b, shoulder), (c, front), (d, front)], vec3(out.x * taken, out.y * taken, inward).normalize(), lie(shoulder, front), Face::Edge);
                }
                quad([(a, back), (b, back), (b, shoulder), (a, shoulder)], vec3(out.x, out.y, 0.0), lie(back, shoulder), if cut(l, k) { Face::Seam } else { Face::Side });
                far = next;
            }
        }
        // The rivets' heads: a ring at their foot, one over it, and a flat top.
        const SIDES: usize = 8;
        for rivet in rivets.iter().map(|r| up(*r)) {
            let first = self.vertices.len() as u32;
            for (wide, high, leans) in [(2.9, 0.0, 0.35), (2.3, 1.1, 0.75), (1.0, 1.65, 0.97)] {
                for k in 0..SIDES {
                    let way = Vec2::from_angle(k as f32 / SIDES as f32 * std::f32::consts::TAU);
                    let normal = (way * (1.0f32 - leans * leans).sqrt()).extend(leans);
                    self.vertices.push(Vertex { pos: at(rivet + way * wide, front + high), normal: snorm(normal), at: sheet(rivet + way * wide), word: word(Face::Rivet) });
                }
            }
            for ring in 0..2 {
                for k in 0..SIDES {
                    let [a, b] = [k, (k + 1) % SIDES].map(|k| first + (ring * SIDES + k) as u32);
                    self.indices.extend([a, b, b + SIDES as u32, a, b + SIDES as u32, a + SIDES as u32]);
                }
            }
            let top = first + 2 * SIDES as u32;
            for k in 1..SIDES as u32 - 1 { self.indices.extend([top, top + k, top + k + 1]); }
        }
        (part, middle * scale)
    }

    /// A bar of steel `half` as long, high and deep each way from its middle, its edges taken off by `bevel` (world
    /// units). The part's number.
    pub fn bar(&mut self, half: Vec3, bevel: f32) -> u32 {
        let part = self.parts;
        self.parts += 1;
        let word = part | (Face::Frame as u32) << 20;
        let bevel = bevel.min(half.min_element() * 0.8);
        let mut quad = |corners: [Vec3; 4], normal: Vec3| {
            let first = self.vertices.len() as u32;
            for p in corners {
                // (Along its length and round it.)
                let at = if half.x >= half.y && half.x >= half.z { [p.x, p.y + p.z] } else if half.y >= half.z { [p.y, p.x + p.z] } else { [p.z, p.x + p.y] };
                self.vertices.push(Vertex { pos: p.to_array(), normal: snorm(normal), at, word });
            }
            self.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        };
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |su: f32, sv: f32| {
                    let mut p = Vec3::ZERO;
                    p[axis] = half[axis] * sign;
                    p[u] = (half[u] - bevel) * su;
                    p[v] = (half[v] - bevel) * sv;
                    p
                };
                let mut normal = Vec3::ZERO;
                normal[axis] = sign;
                // (Counter-clockwise from outside: u to v is, about the axis.)
                let round = if sign > 0.0 { [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)] } else { [corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)] };
                quad(round, normal);
                // The edges of this face with the next about, once each.
                for other in [-1.0f32, 1.0] {
                    let mut a = Vec3::ZERO;
                    (a[axis], a[u]) = (half[axis] * sign, (half[u] - bevel) * other);
                    let mut b = Vec3::ZERO;
                    (b[axis], b[u]) = ((half[axis] - bevel) * sign, half[u] * other);
                    let mut normal = Vec3::ZERO;
                    (normal[axis], normal[u]) = (sign, other);
                    let ends = [a, b].map(|p| [-1.0f32, 1.0].map(|s| { let mut p = p; p[v] = (half[v] - bevel) * s; p }));
                    let round = [ends[0][0], ends[1][0], ends[1][1], ends[0][1]];
                    let turned = (round[1] - round[0]).cross(round[2] - round[0]).dot(normal) < 0.0;
                    quad(if turned { [round[0], round[3], round[2], round[1]] } else { round }, normal.normalize());
                }
            }
        }
        // Its eight corners.
        for k in 0..8 {
            let sign = Vec3::from([1, 2, 4].map(|bit| if k & bit == 0 { -1.0f32 } else { 1.0 }));
            let first = self.vertices.len() as u32;
            for axis in 0..3 {
                let mut p = half - Vec3::splat(bevel);
                p[axis] = half[axis];
                self.vertices.push(Vertex { pos: (p * sign).to_array(), normal: snorm(sign.normalize()), at: [p.x, p.y], word });
            }
            self.indices.extend(if sign.element_product() > 0.0 { [first, first + 1, first + 2] } else { [first, first + 2, first + 1] });
        }
        part
    }
}

fn snorm(n: Vec3) -> [i8; 4] {
    let n = n.to_array().map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8);
    [n[0], n[1], n[2], 0]
}

/// Ways round (what is solid to the left), each edge moved in by `by(way, edge)`; less, all over, where that would turn
/// an edge about or eat what there is.
fn inset(loops: &[Vec<Vec2>], by: impl Fn(usize, usize) -> f32) -> Vec<Vec<Vec2>> {
    let area = |l: &[Vec2]| l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum::<f32>() / 2.0;
    let whole: f32 = loops.iter().map(|l| area(l)).sum();
    let mut share = 1.0;
    for _ in 0..7 {
        let moved: Vec<Vec<Vec2>> = loops.iter().enumerate().map(|(l, corners)| {
            let n = corners.len();
            (0..n).map(|k| {
                let (before, this, after) = (corners[(k + n - 1) % n], corners[k], corners[(k + 1) % n]);
                let (come, go) = ((this - before).normalize_or_zero(), (after - this).normalize_or_zero());
                let (a, b) = (come.perp(), go.perp());
                let (far, near) = (by(l, (k + n - 1) % n) * share, by(l, k) * share);
                let det = a.perp_dot(b);
                let off = if det.abs() < 0.08 { (a * far + b * near) / 2.0 } else { vec2(far * b.y - near * a.y, a.x * near - b.x * far) / det };
                // (A sharp corner's goes no farther than this.)
                this + off.clamp_length_max(far.max(near) * 2.6)
            }).collect()
        }).collect();
        let turned = moved.iter().zip(loops).any(|(m, l)| {
            let n = l.len();
            (0..n).any(|k| (m[(k + 1) % n] - m[k]).dot(l[(k + 1) % n] - l[k]) <= 0.0)
        });
        let left: f32 = moved.iter().map(|l| area(l)).sum();
        if !turned && left > whole * 0.35 { return moved; }
        share *= 0.6;
    }
    loops.to_vec()
}

/// What is within ways round (the first round what is solid, to the left, the others round holes in it) in triangles,
/// all of them the same way round; their corners are the ways' own, counted on from one to the next.
fn triangles(loops: &[Vec<Vec2>]) -> Vec<[u32; 3]> {
    let all: Vec<Vec2> = loops.iter().flatten().copied().collect();
    let mut starts = vec![0usize];
    for l in loops { starts.push(starts[starts.len() - 1] + l.len()); }
    let mut round: Vec<usize> = (0..loops.first().map_or(0, Vec::len)).collect();
    // The holes, the farthest right first, joined to what is round them by a cut there and back.
    let mut holes: Vec<Vec<usize>> = (1..loops.len()).map(|l| {
        let ring: Vec<usize> = (starts[l]..starts[l + 1]).collect();
        let right = (0..ring.len()).max_by(|a, b| all[ring[*a]].x.total_cmp(&all[ring[*b]].x)).unwrap_or(0);
        ring.iter().cycle().skip(right).take(ring.len()).copied().collect()
    }).filter(|h: &Vec<usize>| !h.is_empty()).collect();
    holes.sort_by(|a, b| all[b[0]].x.total_cmp(&all[a[0]].x));
    for hole in holes {
        let from = all[hole[0]];
        // The corner of what is round it that is nearest and seen from there.
        let mut ways: Vec<usize> = (0..round.len()).collect();
        ways.sort_by(|a, b| all[round[*a]].distance_squared(from).total_cmp(&all[round[*b]].distance_squared(from)));
        let seen = |k: usize| {
            let to = all[round[k]];
            let n = round.len();
            // (Going out into the solid, not across a corner of it.)
            let (before, after) = (all[round[(k + n - 1) % n]], all[round[(k + 1) % n]]);
            let inward = |p: Vec2| {
                let (a, b) = ((to - before).perp_dot(p - to) > 0.0, (after - to).perp_dot(p - to) > 0.0);
                if (to - before).perp_dot(after - to) >= 0.0 { a && b } else { a || b }
            };
            let crosses = |a: Vec2, b: Vec2| a != to && b != to && a != from && b != from && {
                let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
                side(from, to, a) * side(from, to, b) < 0.0 && side(a, b, from) * side(a, b, to) < 0.0
            };
            inward(from)
                && (0..n).all(|j| !crosses(all[round[j]], all[round[(j + 1) % n]]))
                && (0..hole.len()).all(|j| !crosses(all[hole[j]], all[hole[(j + 1) % hole.len()]]))
        };
        let Some(k) = ways.iter().copied().find(|k| seen(*k)).or(ways.first().copied()) else { continue };
        let way: Vec<usize> = hole.iter().copied().chain([hole[0], round[k]]).collect();
        round.splice(k + 1..k + 1, way);
    }
    // Ears cut off one after the other, the roundest there is each time.
    let mut out = Vec::new();
    while round.len() > 3 {
        let n = round.len();
        let ear = (0..n).filter_map(|k| {
            let [a, b, c] = [(k + n - 1) % n, k, (k + 1) % n].map(|k| all[round[k]]);
            let area = (b - a).perp_dot(c - b);
            if area <= 1e-6 { return None; }
            let held = round.iter().map(|k| all[*k]).filter(|p| *p != a && *p != b && *p != c).any(|p| {
                (b - a).perp_dot(p - a) >= -1e-6 && (c - b).perp_dot(p - b) >= -1e-6 && (a - c).perp_dot(p - c) >= -1e-6
            });
            let longest = (b - a).length_squared().max((c - b).length_squared()).max((a - c).length_squared());
            (!held).then_some((area / longest, k))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        match ear {
            Some((_, k)) => {
                out.push([round[(k + n - 1) % n] as u32, round[k] as u32, round[(k + 1) % n] as u32]);
                round.remove(k);
            }
            // (Nothing left but corners on a line, or on top of each other.)
            None => {
                let flat = (0..n).min_by(|a, b| {
                    let bend = |k: usize| { let [a, b, c] = [(k + n - 1) % n, k, (k + 1) % n].map(|k| all[round[k]]); (b - a).perp_dot(c - b).abs() };
                    bend(*a).total_cmp(&bend(*b))
                }).unwrap_or(0);
                round.remove(flat);
            }
        }
    }
    if let [a, b, c] = round[..] { if (all[b] - all[a]).perp_dot(all[c] - all[b]) > 1e-6 { out.push([a as u32, b as u32, c as u32]); } }
    out
}

/// Draws them.
pub struct LettersRenderer {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    parts: wgpu::Buffer,
    material: wgpu::TextureView,
    sampler: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    scene: wgpu::RenderPipeline,
    reflection: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// What is seen this frame: triangles among all there are.
    seen: Vec<std::ops::Range<u32>>,
    /// Kept from frame to frame.
    scratch: Vec<PartGpu>,
}

impl LettersRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_layout: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> LettersRenderer {
        let material = crate::model::material::upload(device, queue);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("letters"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("letters"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let parts = Self::buffer(device, "letters' parts", wgpu::BufferUsages::STORAGE, 64 * std::mem::size_of::<PartGpu>());
        let group = Self::group(device, &layout, &parts, &material, &sampler);
        let shader = crate::util::shader(device, "letters", &crate::util::with_surfaces(crate::wgsl!("letters.wgsl")));
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("letters"), bind_group_layouts: &[Some(frame_layout), Some(&layout)], immediate_size: 0 });
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Uint32],
        })];
        let drawn = |label: &str, fs: &str, primitive: wgpu::PrimitiveState, samples: u32| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), buffers: &buffers, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..primitive },
                depth_stencil: Some(crate::util::depth_state(true)),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let scene = drawn("letters", "fs_main", Default::default(), samples);
        let reflection = drawn("letters reflection", "fs_reflection", crate::reflection::primitive(), 1);
        let shadow = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("letters shadow"),
            layout: Some(&pipelines),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_shadow"), buffers: &buffers, compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }, ..crate::util::depth_state(true) }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_shadow"), targets: &[], compilation_options: Default::default() }),
            multiview_mask: None,
            cache: None,
        });
        LettersRenderer {
            vertices: Self::buffer(device, "letters' corners", wgpu::BufferUsages::VERTEX, 4096),
            indices: Self::buffer(device, "letters' triangles", wgpu::BufferUsages::INDEX, 4096),
            parts,
            material,
            sampler,
            layout,
            group,
            scene,
            reflection,
            shadow,
            seen: Vec::new(),
            scratch: Vec::new(),
        }
    }

    fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, parts: &wgpu::Buffer, material: &wgpu::TextureView, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("letters"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: parts.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(material) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }

    fn buffer(device: &wgpu::Device, label: &str, usage: wgpu::BufferUsages, size: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    /// The shapes there are from now on, in place of those there were; none of them is seen until [`Self::place`] says
    /// where it is.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shapes: &Shapes) {
        let (corners, triangles): (&[u8], &[u8]) = (bytemuck::cast_slice(&shapes.vertices), bytemuck::cast_slice(&shapes.indices));
        if (self.vertices.size() as usize) < corners.len() { self.vertices = Self::buffer(device, "letters' corners", wgpu::BufferUsages::VERTEX, corners.len().next_power_of_two()); }
        if (self.indices.size() as usize) < triangles.len() { self.indices = Self::buffer(device, "letters' triangles", wgpu::BufferUsages::INDEX, triangles.len().next_power_of_two()); }
        let places = shapes.parts as usize * std::mem::size_of::<PartGpu>();
        if (self.parts.size() as usize) < places {
            self.parts = Self::buffer(device, "letters' parts", wgpu::BufferUsages::STORAGE, places);
            self.group = Self::group(device, &self.layout, &self.parts, &self.material, &self.sampler);
        }
        if !corners.is_empty() { queue.write_buffer(&self.vertices, 0, corners); }
        if !triangles.is_empty() { queue.write_buffer(&self.indices, 0, triangles); }
        self.seen.clear();
    }

    /// What is seen of them this frame, and where.
    pub fn place(&mut self, queue: &wgpu::Queue, runs: &[Run]) {
        self.seen.clear();
        for run in runs.iter().filter(|r| !r.parts.is_empty() && !r.triangles.is_empty()) {
            self.scratch.clear();
            self.scratch.extend(run.parts.iter().map(PartGpu::from));
            let at = run.first as u64 * std::mem::size_of::<PartGpu>() as u64;
            let bytes: &[u8] = bytemuck::cast_slice(&self.scratch);
            // (Shapes of an act gone by are not there to be placed.)
            if at + bytes.len() as u64 > self.parts.size() || run.triangles.end as u64 * 4 > self.indices.size() { continue; }
            queue.write_buffer(&self.parts, at, bytes);
            self.seen.push(run.triangles.clone());
        }
    }

    fn drawn<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline) {
        if self.seen.is_empty() { return; }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for triangles in &self.seen { pass.draw_indexed(triangles.clone(), 0, 0..1); }
    }

    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.drawn(pass, &self.scene);
    }

    pub fn draw_reflection<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.drawn(pass, &self.reflection);
    }

    pub fn draw_shadow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.drawn(pass, &self.shadow);
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(points: &[[f32; 2]]) -> Vec<Vec2> {
        points.iter().map(|p| vec2(p[0], p[1])).collect()
    }

    fn sum(triangles: &[[u32; 3]], all: &[Vec2]) -> f32 {
        triangles.iter().map(|t| {
            let [a, b, c] = t.map(|k| all[k as usize]);
            let area = (b - a).perp_dot(c - a) / 2.0;
            assert!(area > -1e-3, "a triangle the wrong way round: {a} {b} {c}");
            area
        }).sum()
    }

    /// What is within an outline comes out in triangles whole, without its holes, and once.
    #[test]
    fn outlines_come_out_in_triangles() {
        let square = ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        let hole = |x: f32, y: f32| ring(&[[x, y], [x, y + 2.0], [x + 2.0, y + 2.0], [x + 2.0, y]]);
        // (An L, a U with a slot, and squares with none to three holes in them.)
        let l = ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]]);
        let u = ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [7.0, 10.0], [7.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]]);
        for (loops, area) in [
            (vec![square.clone()], 100.0),
            (vec![l], 51.0),
            (vec![u], 72.0),
            (vec![square.clone(), hole(4.0, 4.0)], 96.0),
            (vec![square.clone(), hole(1.0, 1.0), hole(6.0, 6.0)], 92.0),
            (vec![square, hole(1.0, 1.0), hole(6.0, 1.0), hole(3.5, 6.0)], 88.0),
        ] {
            let all: Vec<Vec2> = loops.iter().flatten().copied().collect();
            let made = triangles(&loops);
            assert!((sum(&made, &all) - area).abs() < 1e-3, "{} of {area}", sum(&made, &all));
        }
    }

    /// Moved in, an outline is smaller by as much all round and still itself; too small for it, it is moved in less.
    #[test]
    fn an_outline_moves_in_evenly() {
        let square = vec![ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]])];
        assert_eq!(inset(&square, |_, _| 1.0)[0], ring(&[[1.0, 1.0], [9.0, 1.0], [9.0, 9.0], [1.0, 9.0]]));
        // (One edge alone: the others go on to it.)
        assert_eq!(inset(&square, |_, k| if k == 0 { 2.0 } else { 0.0 })[0], ring(&[[0.0, 2.0], [10.0, 2.0], [10.0, 10.0], [0.0, 10.0]]));
        let small = inset(&square, |_, _| 8.0);
        assert!(small[0][0].x > 0.5 && small[0][0].x < 3.0, "{}", small[0][0]);
    }

    /// A plate and a bar are closed: every edge of theirs is some other triangle's the other way round, and all of their
    /// faces look out.
    #[test]
    fn plates_and_bars_are_closed_and_look_out() {
        let mut shapes = Shapes::default();
        // (As the cutting gives it: down is more, what is solid to the right.)
        let way = |points: &[[f32; 2]]| points.iter().enumerate().map(|(k, p)| (vec2(p[0], p[1]), k == 1)).collect::<Vec<_>>();
        let outer = way(&[[0.0, 0.0], [100.0, 0.0], [100.0, 200.0], [0.0, 200.0]]);
        let hole = way(&[[30.0, 50.0], [30.0, 150.0], [70.0, 150.0], [70.0, 50.0]]);
        let (part, middle) = shapes.plate(&[outer, hole], &[vec2(15.0, 15.0)], Solid { deep: 30.0, bevel: 3.0, gap: 1.0 }, 0.5, 200.0);
        assert_eq!((part, middle), (0, vec2(25.0, 50.0)));
        assert_eq!(shapes.bar(vec3(50.0, 3.0, 2.0), 0.5), 1);
        for part in 0..2 {
            let of: Vec<[u32; 3]> = shapes.indices.as_chunks::<3>().0.iter().copied().filter(|t| {
                let word = shapes.vertices[t[0] as usize].word;
                word & 0xFFFFF == part && word >> 20 != Face::Rivet as u32
            }).collect();
            assert!(!of.is_empty());
            let key = |k: u32| shapes.vertices[k as usize].pos.map(|v| (v * 256.0).round() as i32);
            let mut edges = std::collections::HashMap::new();
            let mut volume = 0.0;
            for t in &of {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] { *edges.entry((key(a), key(b))).or_insert(0) += 1; }
                let [a, b, c] = t.map(|k| Vec3::from(shapes.vertices[k as usize].pos));
                volume += a.dot(b.cross(c)) / 6.0;
                let faces = Vec3::from(shapes.vertices[t[0] as usize].normal.first_chunk::<3>().unwrap().map(f32::from)).normalize();
                assert!((b - a).cross(c - a).normalize_or_zero().dot(faces) > 0.7, "part {part}: a face the wrong way round, {faces}");
            }
            assert!(volume > 0.0);
            let open = edges.iter().filter(|((a, b), n)| edges.get(&(*b, *a)) != Some(n)).count();
            assert_eq!(open, 0, "part {part}");
        }
    }
}
