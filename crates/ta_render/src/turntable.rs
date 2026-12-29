//! The paint shop, for the launcher's skins: two units, each on a steel turntable let into the floor of a dark
//! hall. The one in front stands large under a spotlight; the other waits behind it at the right, and comes
//! forward when it is asked for, both discs going round the middle between them ([`Shot::round`]). The units are
//! the battle's own, with its shader ([`crate::preview::UnitStudio`] holds them); the hall is cast pixel by pixel
//! round them (`shaders/turntable.wgsl`).
//!
//! A picture is made of what lies low over the discs (their shade), the shadows the key light throws, the units
//! seen by a camera mirrored under the discs (what steel and floor mirror), the scene, and a finish that brings
//! it down to its size. Every unit fills its disc about alike, whatever its size in the game, and the camera
//! stands where the picture's shape puts it, and how tall the units are ([`Shot::tall`]): from one skin to the
//! next nothing jumps, and from tanks to Commanders it only sinks and draws back a little.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::compiling::Pipelines as _;
use crate::lights::GpuLight;
use crate::model::{DrawInstance, ModelId, ModelRenderer};
use crate::util::{self, Target};
use crate::{FrameResources, FrameUniform, frame_group, portrait};

/// A disc's radius, and how far its top stands over the floor (world units).
const RADIUS: f32 = 40.0;
const STEP: f32 = 2.6;
/// How far from its disc's middle a unit reaches at the most, and how high it stands (of a disc's radius).
const REACH: f32 = 0.84;
const HEIGHT: f32 = 1.12;
/// The camera's vertical field of view (degrees), and how high it stands over the floor (radians): as it does
/// left to itself, at the least and at the most.
const FOV: f32 = 24.0;
pub const PITCH: f32 = 0.34;
/// The same before tall units, which are the more imposing seen from lower down.
pub const PITCH_TALL: f32 = 0.19;
pub const LOWEST: f32 = 0.12;
pub const HIGHEST: f32 = 1.02;
/// Units as low as this are as low as any, for the camera (of a disc's radius).
const LOW: f32 = 0.62;
/// How much of the picture's height is left free over tall units: a page lays its own things there.
const OVER: f32 = 0.13;
/// How far behind the one in front the other stands (of a disc's radius); how far to its right depends on the
/// picture's shape ([`Hall::new`]).
const BEHIND: f32 = 2.75;
/// The texels of the shadow map, and of the shade under the units.
const SHADOWS: u32 = 2048;
const SHADE: u32 = 512;
/// How high over the discs what throws the shade is looked for (of a disc's radius).
const SHADE_REACH: f32 = 0.5;
/// How much light is left outside the spotlight.
const OUTSIDE: f32 = 0.34;

/// What a picture of the shop shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// How far each unit has turned on its disc (radians; 0 faces the camera, growing it turns to the right).
    pub turned: [f32; 2],
    /// How far the two have gone round each other, in half turns: even, the first stands in front; odd, the
    /// second.
    pub round: f32,
    /// How high the camera stands ([`PITCH`]).
    pub pitch: f32,
    /// How much light the one behind has of its own (0 to 1: it is pointed at).
    pub behind: f32,
    /// How tall the units are taken to be, from a tank (0) to a kbot (1): the taller, the more room is left over
    /// them. ([`crate::preview::ShopPicture::tall`] says how tall those in a picture are.)
    pub tall: f32,
}

impl Default for Shot {
    fn default() -> Self {
        Shot { turned: [0.0; 2], round: 0.0, pitch: PITCH, behind: 0.0, tall: 0.0 }
    }
}

/// Which of the two stands in front of the other after `round` half turns.
pub fn in_front(round: f32) -> usize {
    (round.round() as i64).rem_euclid(2) as usize
}

/// The hall as a picture of one shape has it: where the discs stand, and the camera.
#[derive(Clone, Copy, Debug)]
pub struct Hall {
    aspect: f32,
    /// How far to the right the one behind stands (world units).
    aside: f32,
}

/// Where the camera stands and what it sees.
struct View {
    eye: Vec3,
    seen: Mat4,
    /// The same mirrored under the discs' tops.
    mirrored_eye: Vec3,
    mirrored: Mat4,
}

impl Hall {
    /// The hall for pictures `aspect` times as wide as they are high.
    pub fn new(aspect: f32) -> Hall {
        let aspect = if aspect.is_finite() { aspect.clamp(0.4, 4.0) } else { 1.0 };
        Hall { aspect, aside: RADIUS * (1.15 + 0.75 * (aspect - 1.0)).clamp(0.85, 2.3) }
    }

    /// Where the discs' middles are on the floor (world xz) after `round` half turns, the first unit's and the
    /// second's: the front one leaves to the right, and half way they pass each other closer than they stand, so
    /// that neither is lost out of the picture.
    fn stands(&self, round: f32) -> [Vec2; 2] {
        let between = Vec2::new(self.aside, -BEHIND * RADIUS) * 0.5;
        let (sin, cos) = (round.rem_euclid(2.0) * std::f32::consts::PI).sin_cos();
        let arm = Vec2::new(-between.x * cos - between.y * sin, between.x * sin - between.y * cos) * (1.0 - 0.22 * sin * sin);
        [between + arm, between - arm]
    }

    /// The camera `pitch` over the floor, as near as leaves the disc in front in the picture, a unit's height over
    /// it (so `tall`), and most of what stands on the other: wherever it stands and whichever units they are.
    fn view(&self, pitch: f32, tall: f32) -> View {
        let pitch = if pitch.is_finite() { pitch.clamp(LOWEST, HIGHEST) } else { PITCH };
        let tall = if tall.is_finite() { tall.clamp(0.0, 1.0) } else { 0.0 };
        let between = |low: f32, high: f32| low + (high - low) * tall;
        let [front, behind] = self.stands(0.0);
        let ring = |middle: Vec2, r: f32, y: f32| (0..24).map(move |k| {
            let a = std::f32::consts::TAU * k as f32 / 24.0;
            Vec3::new(middle.x + a.cos() * RADIUS * r, y, middle.y + a.sin() * RADIUS * r)
        });
        let points: Vec<Vec3> = ring(front, between(1.03, 0.96), -STEP).chain(ring(front, between(0.35, 0.3), RADIUS * between(0.86, HEIGHT)))
            .chain(ring(behind, between(0.55, 0.42), 0.0)).chain(ring(behind, 0.3, RADIUS * between(0.6, HEIGHT * 0.94))).collect();
        // (The room over them: they are fitted into what is under it, and the picture is taken from that lower
        // down in it, as a lens shifted does.)
        let over = OVER * tall;
        let tan = (FOV.to_radians() * 0.5).tan();
        let (target, distance) = portrait::fit(&points, to_eye(pitch), Vec2::new(tan * self.aspect * 0.97, tan * (0.95 - over)));
        let eye = target + to_eye(pitch) * distance;
        let proj = glam::camera::rh::proj::directx::perspective(FOV.to_radians(), self.aspect, distance * 0.2, distance + RADIUS * 16.0);
        let look = |eye: Vec3, target: Vec3, shift: f32| Mat4::from_translation(Vec3::new(0.0, shift, 0.0)) * proj * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let under = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
        View { eye, seen: look(eye, target, -over), mirrored_eye: under(eye), mirrored: look(under(eye), under(target), over) }
    }

    /// Where a unit's stand is in the picture (0 to 1 across and down), from its left and top to its right and
    /// bottom, a unit on it: what a click there means.
    pub fn stand_at(&self, shot: &Shot, which: usize) -> [f32; 4] {
        let seen = self.view(shot.pitch, shot.tall).seen;
        let middle = self.stands(shot.round)[which.min(1)];
        let mut at = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for k in 0..16 {
            let a = std::f32::consts::TAU * k as f32 / 16.0;
            for (r, y) in [(RADIUS, 0.0), (RADIUS * 0.6, RADIUS * (0.7 + 0.3 * shot.tall.clamp(0.0, 1.0)))] {
                let p = seen.project_point3(Vec3::new(middle.x + a.cos() * r, y, middle.y + a.sin() * r));
                let (x, y) = (p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
                at = [at[0].min(x), at[1].min(y), at[2].max(x), at[3].max(y)];
            }
        }
        at
    }
}

/// The way from what is looked at to a camera `pitch` over the floor.
fn to_eye(pitch: f32) -> Vec3 {
    Vec3::new(0.0, pitch.sin(), pitch.cos())
}

/// The way to the key light: high over the camera's left shoulder.
fn key_light() -> Vec3 {
    Vec3::new(-0.68, 1.0, 0.42).normalize()
}

/// How a unit is set on its disc: its middle over the disc's, brought to a size that fills it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Set {
    middle: Vec3,
    scale: f32,
    /// How tall it stands on it, as [`Shot::tall`] counts.
    pub(crate) tall: f32,
}

impl Set {
    /// For a unit whose posed corners are `corners` (`ground`: what of it is under the ground is not seen; else
    /// all of it is lifted onto the disc). None for one with nothing to see.
    pub(crate) fn new(corners: impl Iterator<Item = Vec3>, ground: bool) -> Option<Set> {
        let corners: Vec<Vec3> = corners.map(|p| if ground { p.with_y(p.y.max(0.0)) } else { p }).collect();
        let (lo, hi) = corners.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        if corners.is_empty() || (hi - lo).max_element() <= 0.0 { return None; }
        let middle = Vec3::new((lo.x + hi.x) * 0.5, if ground { 0.0 } else { lo.y }, (lo.z + hi.z) * 0.5);
        let reach = corners.iter().map(|p| Vec2::new(p.x - middle.x, p.z - middle.z).length()).fold(0.0f32, f32::max);
        let scale = (RADIUS * REACH / reach.max(1e-3)).min(RADIUS * HEIGHT / (hi.y - middle.y).max(1e-3));
        let tall = ((hi.y - middle.y) * scale / RADIUS - LOW) / (HEIGHT - LOW);
        scale.is_finite().then_some(Set { middle, scale, tall: tall.clamp(0.0, 1.0) })
    }

    /// Where it stands, `turned` on a disc whose middle is at `stand` (world xz).
    fn at(&self, stand: Vec2, turned: f32) -> Mat4 {
        Mat4::from_translation(Vec3::new(stand.x, 0.0, stand.y)) * Mat4::from_rotation_y(if turned.is_finite() { turned } else { 0.0 })
            * Mat4::from_scale(Vec3::splat(self.scale)) * Mat4::from_translation(-self.middle)
    }
}

/// A unit in the shop: its model, its pieces as posed, whether it stands on land, and how it is set on its disc.
pub(crate) struct Exhibit<'a> {
    pub model: ModelId,
    pub pieces: &'a [Mat4],
    pub ground: bool,
    pub set: Set,
}

/// Mirrors `Shop` in `shaders/turntable.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    stands: [[f32; 4]; 2],
    size: [f32; 4],
    spot: [f32; 4],
    under: [f32; 4],
    mirror: [[f32; 4]; 4],
}

/// What the shop is drawn with.
pub(crate) struct Shop {
    uniform: wgpu::Buffer,
    /// The frames the battle's shader is given: the scene's (and its shadows'), the mirrored camera's, and that
    /// of the look from straight below.
    frames: [wgpu::Buffer; 3],
    shadows: Target,
    below: Target,
    shade: Target,
    /// The frames as each pass binds them: the shadows' and the look from below (which draw what the others
    /// read), the mirrored camera's, the scene's.
    throwing: wgpu::BindGroup,
    from_below: wgpu::BindGroup,
    mirroring: wgpu::BindGroup,
    seeing: wgpu::BindGroup,
    shading: (wgpu::RenderPipeline, wgpu::BindGroup),
    ground: (wgpu::RenderPipeline, wgpu::BindGroupLayout),
    finish: (wgpu::RenderPipeline, wgpu::BindGroupLayout),
    smooth: wgpu::Sampler,
    sized: Option<Sized>,
}

/// The targets of pictures of one size, and what reads them.
struct Sized {
    size: (u32, u32),
    fine: u32,
    colour: Target,
    depth: Target,
    mirror: Target,
    mirror_depth: Target,
    picture: Target,
    ground: wgpu::BindGroup,
    finish: wgpu::BindGroup,
}

const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Shop {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_layout: &wgpu::BindGroupLayout) -> Shop {
        let buffer = |label: &str, size: usize| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let frames = ["shop frame", "shop frame (mirrored)", "shop frame (from below)"].map(|label| buffer(label, std::mem::size_of::<FrameUniform>()));
        let uniform = buffer("shop", std::mem::size_of::<Uniform>());
        let read = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let shadows = Target::new(device, "shop shadows", SHADOWS, SHADOWS, util::DEPTH_FORMAT, 1, read);
        let below = Target::new(device, "shop from below", SHADE, SHADE, util::DEPTH_FORMAT, 1, read);
        let shade = Target::new(device, "shop shade", SHADE, SHADE, wgpu::TextureFormat::Rgba8Unorm, 1, read);
        let no_depth = Target::new(device, "shop no shadows", 1, 1, util::DEPTH_FORMAT, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let nothing = Target::new(device, "shop nothing", 1, 1, wgpu::TextureFormat::Rgba8Unorm, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let comparison = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        // The lamps: a cool one behind at the right and a warm one behind at the left, which draw the units' edges
        // out of the dark, and a faint one low in front.
        let lamp = |at: [f32; 3], colour: [f32; 3], reach: f32| GpuLight {
            pos_radius: [at[0] * RADIUS, at[1] * RADIUS, at[2] * RADIUS, reach * RADIUS],
            color: [colour[0], colour[1], colour[2], 1.0 / (reach * RADIUS).powi(2)],
        };
        let lamps = [
            lamp([2.0, 1.7, -1.9], [1.5, 2.0, 2.7], 6.5),
            lamp([-2.5, 1.7, -1.5], [2.9, 2.0, 1.1], 6.5),
            lamp([1.1, 0.7, 3.2], [0.5, 0.52, 0.6], 6.5),
        ];
        let storage = |label: &str, bytes: &[u8]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.len() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let light_buffer = storage("shop lamps", bytemuck::cast_slice(&lamps));
        // (One cell for the whole hall: its lamps from the second word on.)
        let light_grid_buffer = storage("shop lamps' cell", bytemuck::cast_slice(&[1 | (lamps.len() as u32) << 16, 0, 1, 2]));
        let group = |label: &str, frame: &wgpu::Buffer, shadow: &Target, shade: &Target| frame_group(device, label, frame_layout, &FrameResources {
            frame_buffer: frame, shadow_view: &shadow.view, shadow_sampler: &comparison, light_buffer: &light_buffer, light_grid_buffer: &light_grid_buffer,
            los_view: &nothing.view, los_sampler: &smooth, occlusion_view: &shade.view, cloud_view: &nothing.view, ground_view: &nothing.view, rt_views: None,
        });
        let throwing = group("shop shadows", &frames[0], &no_depth, &nothing);
        let from_below = group("shop from below", &frames[2], &no_depth, &nothing);
        let mirroring = group("shop mirrored", &frames[1], &shadows, &shade);
        let seeing = group("shop", &frames[0], &shadows, &shade);

        let shader = util::shader(device, "turntable", crate::wgsl!("turntable.wgsl"));
        let texture = |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let ours = wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let sampler = wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let layout = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let pipeline = |label: &str, entry: &str, layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, depth: bool| device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(frame_layout), Some(layout)], immediate_size: 0 })),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_whole"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth.then(|| util::depth_state(true)),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            multiview_mask: None,
            cache: None,
        });
        let depth = wgpu::TextureSampleType::Depth;
        let shading_layout = layout("shop shade", &[ours, texture(3, depth)]);
        let ground_layout = layout("shop ground", &[ours, texture(1, wgpu::TextureSampleType::Float { filterable: true }), sampler]);
        let finish_layout = layout("shop finish", &[ours, texture(4, wgpu::TextureSampleType::Float { filterable: false }), texture(5, depth)]);
        let shading = pipeline("shop shade", "fs_under", &shading_layout, wgpu::TextureFormat::Rgba8Unorm, false);
        let shading_group = bind(device, "shop shade", &shading_layout, &uniform, &[(3, wgpu::BindingResource::TextureView(&below.view))]);
        let ground = pipeline("shop ground", "fs_ground", &ground_layout, util::HDR_FORMAT, true);
        let finish = pipeline("shop finish", "fs_finish", &finish_layout, PICTURE, false);
        Shop { uniform, frames, shadows, below, shade, throwing, from_below, mirroring, seeing, shading: (shading, shading_group),
            ground: (ground, ground_layout), finish: (finish, finish_layout), smooth, sized: None }
    }

    /// Draws the shop with `exhibits` (one or two), Reborn's or TA's own, as `shot` has it, `size` pixels across
    /// and high, each made of `fine` times `fine`: into the texture handed back, once what `encoder` holds is
    /// submitted.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, models: &mut ModelRenderer,
        reborn: bool, exhibits: &[Exhibit], shot: &Shot, size: (u32, u32), fine: u32) -> &wgpu::Texture {
        let size = (size.0.clamp(8, 4096), size.1.clamp(8, 4096));
        let fine = fine.clamp(1, 2);
        if self.sized.as_ref().is_none_or(|sized| sized.size != size || sized.fine != fine) {
            self.sized = None;
            self.sized = Some(self.sized_for(device, size, fine));
        }
        let hall = Hall::new(size.0 as f32 / size.1 as f32);
        let stands = hall.stands(shot.round);
        let view = hall.view(shot.pitch, shot.tall);
        self.write(queue, &hall, &view, &stands, exhibits.len(), shot, (size.0 * fine, size.1 * fine), fine, reborn);

        // The units, each on its disc.
        let posed: Vec<Vec<Mat4>> = exhibits.iter().zip(stands).zip(shot.turned)
            .map(|((exhibit, stand), turned)| { let at = exhibit.set.at(stand, turned); exhibit.pieces.iter().map(|piece| at * *piece).collect() }).collect();
        models.set_art_style(reborn);
        models.prepare(device, queue, exhibits.iter().zip(&posed).enumerate().map(|(i, (exhibit, pieces))| DrawInstance {
            model: exhibit.model, pieces, team: i.min(1) as u32, flags: if exhibit.ground { crate::model::FLAG_ABOVE_GROUND } else { 0 },
            build: 1.0, damage: 0.0, piece: None, travel: [0.0; 2], playing: crate::model::PLAYING_ALL, key: 0,
        }), None, false);
        models.wait_for_paint(device, queue);

        let sized = self.sized.as_ref().expect("made above");
        let clear = wgpu::Color::TRANSPARENT;
        for (label, target, group) in [("shop shadows", &self.shadows, &self.throwing), ("shop from below", &self.below, &self.from_below)] {
            let mut pass = begin(encoder, label, None, Some(&target.view));
            pass.set_bind_group(0, group, &[]);
            models.draw_shadow(&mut pass);
        }
        {
            let mut pass = begin(encoder, "shop shade", Some((&self.shade.view, clear)), None);
            pass.set_pipeline(&self.shading.0);
            pass.set_bind_group(0, &self.throwing, &[]);
            pass.set_bind_group(1, &self.shading.1, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = begin(encoder, "shop mirrored", Some((&sized.mirror.view, clear)), Some(&sized.mirror_depth.view));
            pass.set_bind_group(0, &self.mirroring, &[]);
            models.draw(&mut pass);
        }
        {
            let mut pass = begin(encoder, "shop", Some((&sized.colour.view, clear)), Some(&sized.depth.view));
            pass.set_bind_group(0, &self.seeing, &[]);
            models.draw(&mut pass);
            pass.set_pipeline(&self.ground.0);
            pass.set_bind_group(1, &sized.ground, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = begin(encoder, "shop finish", Some((&sized.picture.view, clear)), None);
            pass.set_pipeline(&self.finish.0);
            pass.set_bind_group(0, &self.seeing, &[]);
            pass.set_bind_group(1, &sized.finish, &[]);
            pass.draw(0..3, 0..1);
        }
        &sized.picture.texture
    }

    fn sized_for(&self, device: &wgpu::Device, size: (u32, u32), fine: u32) -> Sized {
        let read = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let (w, h) = (size.0 * fine, size.1 * fine);
        let colour = Target::new(device, "shop colour", w, h, util::HDR_FORMAT, 1, read);
        let depth = Target::new(device, "shop depth", w, h, util::DEPTH_FORMAT, 1, read);
        // (What the floor mirrors is smeared: half as fine does.)
        let (mw, mh) = ((w / 2).max(8), (h / 2).max(8));
        let mirror = Target::new(device, "shop mirrored", mw, mh, util::HDR_FORMAT, 1, read);
        let mirror_depth = Target::new(device, "shop mirrored depth", mw, mh, util::DEPTH_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let picture = Target::new(device, "shop picture", size.0, size.1, PICTURE, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        use wgpu::BindingResource::{Sampler, TextureView};
        let ground = bind(device, "shop ground", &self.ground.1, &self.uniform, &[(1, TextureView(&mirror.view)), (2, Sampler(&self.smooth))]);
        let finish = bind(device, "shop finish", &self.finish.1, &self.uniform, &[(4, TextureView(&colour.view)), (5, TextureView(&depth.view))]);
        Sized { size, fine, colour, depth, mirror, mirror_depth, picture, ground, finish }
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&self, queue: &wgpu::Queue, hall: &Hall, view: &View, stands: &[Vec2; 2], shown: usize, shot: &Shot, pixels: (u32, u32), fine: u32, reborn: bool) {
        let between = (stands[0] + stands[1]) * 0.5;
        let light = key_light();
        // What the shadows and the shade are looked for in: both discs, wherever they are on their way round.
        let half = (stands[0] - stands[1]).length() * 0.5 + RADIUS * 1.6;
        let far = RADIUS * 8.0;
        let middle = Vec3::new(between.x, 0.0, between.y);
        let thrown = {
            let s = 1.0 / (half * 1.12);
            let proj = Mat4::from_cols_array(&[s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, -1.0 / far, 0.0, 0.0, 0.0, 0.0, 1.0]);
            proj * glam::camera::rh::view::look_at_mat4(middle + light * (far * 0.5), middle, Vec3::Y)
        };
        let reach = RADIUS * SHADE_REACH;
        let side = half * 2.0;
        // (From straight below: across the picture is x, down it z, and the nearest what is lowest.)
        let below = Mat4::from_cols_array(&[1.0 / half, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0 / reach, 0.0, 0.0, -1.0 / half, 0.0, 0.0, -between.x / half, between.y / half, 0.0, 1.0]);

        let mut scene = portrait::studio_uniform(view.seen, view.eye, light, pixels.0, reborn, false, 1.0);
        scene.screen = [pixels.0 as f32, pixels.1 as f32, 1.0, 1.0];
        scene.sun_dir[3] = 1.5;
        scene.sun_color = [1.0, 0.955, 0.875, 0.0];
        scene.ambient = [0.27, 0.285, 0.32, 1.0];
        scene.fog = [0.36, 0.36, 0.37, 0.0];
        scene.sky_zenith = [0.30, 0.34, 0.41, 0.0];
        scene.shadow_view_proj = thrown.to_cols_array_2d();
        let texel = half * 1.12 * 2.0 / SHADOWS as f32;
        scene.shadow_soft = [0.07, 26.0, far, texel];
        scene.terrain_shadow = [0.0, 0.0, 0.0, 0.75];
        scene.ao = [0.0, 1.0, 0.9, 1.0];
        scene.ao_map = [between.x - half, between.y - half, 1.0 / side, if reborn { 1.0 } else { 0.0 }];
        scene.light_grid_origin = [between.x - 1000.0, between.y - 1000.0, 1.0 / 2000.0, 0.0];
        scene.light_grid_dims = [1, 1, 3, 0];
        let mut mirrored = scene;
        mirrored.view_proj = view.mirrored.to_cols_array_2d();
        mirrored.inv_view_proj = view.mirrored.inverse().to_cols_array_2d();
        mirrored.camera_pos = [view.mirrored_eye.x, view.mirrored_eye.y, view.mirrored_eye.z, 1.0];
        let mut from_below = scene;
        from_below.shadow_view_proj = below.to_cols_array_2d();
        for (buffer, frame) in self.frames.iter().zip([&scene, &mirrored, &from_below]) {
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(frame));
        }
        let front = in_front(shot.round);
        let stand = |i: usize| [stands[i].x, stands[i].y, shot.turned[i],
            if i >= shown { -1.0 } else if i == front { 0.0 } else { shot.behind.clamp(0.0, 1.0) }];
        let per_unit = 2.0 * (FOV.to_radians() * 0.5).tan() / pixels.1 as f32;
        let place = hall.stands(0.0)[0];
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform {
            stands: [stand(0), stand(1)],
            size: [RADIUS, STEP, per_unit, 1.0],
            spot: [place.x, place.y, OUTSIDE, fine as f32],
            under: [between.x - half, between.y - half, side, reach],
            mirror: view.mirrored.to_cols_array_2d(),
        }));
    }
}

fn bind(device: &wgpu::Device, label: &str, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer, rest: &[(u32, wgpu::BindingResource)]) -> wgpu::BindGroup {
    let entries: Vec<_> = std::iter::once(wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() })
        .chain(rest.iter().map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() })).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
}

/// A pass into `colour` (cleared to what comes with it) and `depth` (cleared to the farthest).
fn begin<'a>(encoder: &'a mut wgpu::CommandEncoder, label: &str, colour: Option<(&wgpu::TextureView, wgpu::Color)>, depth: Option<&wgpu::TextureView>) -> wgpu::RenderPass<'a> {
    let colour = colour.map(|(view, clear)| wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None,
        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store } });
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: if colour.is_some() { std::slice::from_ref(&colour) } else { &[] },
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment { view,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_shader_is_sound() {
        use wgpu::naga;
        let source = util::with_common_for(include_str!("shaders/turntable.wgsl"), false);
        let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        let size = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Shop")).map(|(_, t)| t.inner.size(module.to_ctx()));
        assert_eq!(size, Some(std::mem::size_of::<Uniform>() as u32), "the shader's Shop is this file's Uniform");
    }

    /// The two change places, half a turn at a time and always the same way round, the front one leaving to the
    /// right; on the way neither runs into the other.
    #[test]
    fn the_two_change_places() {
        for aspect in [0.7, 1.0, 1.6, 2.4] {
            let hall = Hall::new(aspect);
            let [front, behind] = hall.stands(0.0);
            assert!(front.length() < 1e-3 && behind.y < -RADIUS && behind.x > 0.0, "{front} {behind}");
            let close = |a: Vec2, b: Vec2| (a - b).length() < 1e-2;
            let [first, second] = hall.stands(1.0);
            assert!(close(first, behind) && close(second, front));
            assert!(close(hall.stands(2.0)[0], front) && close(hall.stands(-1.0)[1], front));
            assert!(hall.stands(0.3)[0].x > front.x + RADIUS * 0.3, "it leaves to the right");
            for step in 0..=20 {
                let [a, b] = hall.stands(step as f32 / 10.0);
                assert!((a - b).length() > RADIUS * 2.2, "clear of each other");
            }
        }
        assert_eq!([0.0, 0.4, 0.6, 1.0, 2.0, 3.0, -1.0].map(in_front), [0, 0, 1, 1, 0, 1, 1]);
    }

    /// In pictures of every shape the one in front stands whole and large, the other behind it and to its right,
    /// for the most part in view; and no height of the camera takes the one in front out of it.
    #[test]
    fn both_stand_in_the_picture() {
        for aspect in [0.8, 1.0, 1.15, 1.4, 1.8, 2.4] {
            let hall = Hall::new(aspect);
            let [left, top, right, bottom] = hall.stand_at(&Shot::default(), 0);
            assert!(left > 0.0 && top > 0.0 && right < 1.0 && bottom < 1.0, "{aspect}: {left} {top} {right} {bottom}");
            assert!((right - left) * aspect.min(1.6) > 0.55 || (bottom - top) > 0.5, "{aspect}: large: {left}..{right}, {top}..{bottom}");
            let [l2, t2, r2, b2] = hall.stand_at(&Shot::default(), 1);
            assert!(l2 > left && b2 < bottom && r2 < 1.12 && t2 > -0.05, "{aspect}: behind it: {l2} {t2} {r2} {b2}");
            for pitch in [LOWEST, 0.25, 0.7, HIGHEST] {
                let [left, top, right, bottom] = hall.stand_at(&Shot { pitch, ..Shot::default() }, 0);
                assert!(left > -0.05 && top > -0.1 && right < 1.05 && bottom < 1.1, "{aspect} at {pitch}: {left} {top} {right} {bottom}");
            }
            // (Changed over, each has the other's place.)
            let gone = Shot { round: 1.0, ..Shot::default() };
            assert!((hall.stand_at(&gone, 1)[0] - left).abs() < 1e-3 && (hall.stand_at(&gone, 0)[0] - l2).abs() < 1e-3);
        }
        assert!(Hall::new(f32::NAN).view(f32::NAN, f32::NAN).seen.is_finite());
    }

    /// A Commander has his head in the picture, under what a page lays over its top, and so has the other behind
    /// him; from tanks to him the camera only draws back a little.
    #[test]
    fn tall_units_have_their_heads_in_the_picture() {
        for aspect in [0.8, 1.0, 1.4, 1.8, 2.4] {
            let hall = Hall::new(aspect);
            let view = hall.view(PITCH_TALL, 1.0).seen;
            let up = |middle: Vec2, y: f32| 0.5 - view.project_point3(Vec3::new(middle.x, y, middle.y)).y * 0.5;
            let [front, behind] = hall.stands(0.0);
            let (head, feet) = (up(front, RADIUS * HEIGHT), up(front, 0.0));
            assert!(head > OVER && feet < 0.93, "{aspect}: {head} to {feet}");
            assert!(feet - head > if aspect < 1.2 { 0.38 } else { 0.5 }, "{aspect}: and he is large: {}", feet - head);
            assert!(up(behind, RADIUS * HEIGHT) > 0.02, "{aspect}: {}", up(behind, RADIUS * HEIGHT));
            let wide = |tall: f32| { let [left, _, right, _] = hall.stand_at(&Shot { tall, pitch: PITCH, ..Shot::default() }, 0); right - left };
            assert!((0.6..1.1).contains(&(wide(1.0) / wide(0.0))) && wide(1.0) < 0.97, "{aspect}: {} {}", wide(0.0), wide(1.0));
        }
        let block = |tall: f32| (0..8).map(move |k| Vec3::new(if k & 1 == 0 { -10.0 } else { 10.0 }, if k & 2 == 0 { 0.0 } else { tall }, if k & 4 == 0 { -10.0 } else { 10.0 }));
        assert_eq!([4.0, 80.0].map(|tall| Set::new(block(tall), true).unwrap().tall), [0.0, 1.0]);
    }

    /// A unit of any size fills its disc and stays on it; a tall one is as high as it may be; what does not stand
    /// on land is lifted onto it.
    #[test]
    fn a_unit_fills_its_disc() {
        let block = |lo: [f32; 3], hi: [f32; 3]| (0..8).map(move |k| Vec3::from(std::array::from_fn(|axis| if k >> axis & 1 == 0 { lo[axis] } else { hi[axis] })));
        for (lo, hi) in [([-3.0, 0.0, -4.0], [3.0, 2.0, 9.0]), ([-60.0, -5.0, -80.0], [60.0, 30.0, 80.0]), ([-8.0, 0.0, -8.0], [8.0, 90.0, 8.0])] {
            for ground in [true, false] {
                let set = Set::new(block(lo, hi), ground).expect("there is something to see");
                let at = set.at(Vec2::new(7.0, -3.0), 1.3);
                let seen: Vec<Vec3> = block(lo, hi).map(|p| if ground { p.with_y(p.y.max(0.0)) } else { p }).map(|p| at.transform_point3(p)).collect();
                let reach = seen.iter().map(|p| Vec2::new(p.x - 7.0, p.z + 3.0).length()).fold(0.0, f32::max);
                let (low, high) = seen.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p.y), high.max(p.y)));
                assert!(reach <= RADIUS * REACH + 0.01 && high <= RADIUS * HEIGHT + 0.01, "{reach} {high}");
                assert!((reach - RADIUS * REACH).abs() < 0.01 || (high - RADIUS * HEIGHT).abs() < 0.01, "as large as it may be: {reach} {high}");
                assert!(low.abs() < 0.01, "on the disc: {low}");
            }
        }
        assert!(Set::new(std::iter::empty(), true).is_none());
        assert!(Set::new([Vec3::ONE, Vec3::ONE].into_iter(), true).is_none());
    }
}
