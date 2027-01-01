//! A world at war seen from orbit by night, the sun about to come over its limb: what the game's
//! loading screen shows while the game itself starts (`ta_game::loading`), before there is a map to
//! show. The loading brings the sun up: a thread of blue along the limb at first, then fire in the
//! air over it, and its disc clear of the ground as the game is ready.
//!
//! It is the space scenes' world (`space.rs`) made small: its weather, its lands and its cities' lights are
//! painted (`tools/orbit/world.py`, `orbit/art.rs`), its clouds marched through as they stand over the ground, and
//! the air is lit as there (single scattering marched along each pixel's ray), all of it one full-screen shader
//! (`shaders/orbit.wgsl`). The war (`orbit/war.rs`) is ribbons of smoke and fire and the clouds of fire where its
//! warheads come down (`shaders/orbit_war.wgsl`), laid over it in light itself; the last of them makes that the picture
//! that is shown. The pictures are read while the pipelines are made, a few tenths of a second on threads of their own,
//! so that the screen is never held up for it. The clouds the eye falls through at the end are a deck of their own over
//! it all, marched through, and a pipeline of their own, made after the rest ([`Orbit::make_clouds`]).
//!
//! [`View::sunrise`] is the shot: where the eye is, how high the sun and what flies, for how far the
//! loading has come and how long it has been going ([`Shot`]).

mod art;
mod war;

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};

use crate::compiling::Pipelines as _;
use crate::daylight::Daylight;
use crate::util::Target;
use war::{Corner, HITS, War};

/// The picture's format: the interface's own colours as displayed (as the sand table's picture); and that of the light
/// it is made from.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// How high over the world the eye is (its radii), and how wide it sees (up and down).
const HIGH: f32 = 0.075;
const FOV: f32 = 40.0 * PI / 180.0;
/// How fast the ground goes by under it (radians a second: it is in orbit, and hurries a little).
const SPEED: f32 = 0.0042;
/// The pictures' square on the ground, which repeats (radians; as in the shader): how wide it is, and where its corner
/// lies, to the right of the eye's course and along it from half way to the limb.
const SIDE: f32 = 0.64;
const CORNER: Vec2 = Vec2::new(-0.31, -0.115);
/// The sun's light, how much brighter than it its disc is, and its disc's radius.
const LIGHT: Vec3 = Vec3::new(3.1, 2.98, 2.80);
const DISC: f32 = 26.0;
const RADIUS: f32 = 0.60 * PI / 180.0;
/// The air's depth straight up in each colour and the height it thins over; the haze's depth, how far
/// it leans the light forward and the height it thins over.
const AIR: Vec4 = Vec4::new(0.060, 0.140, 0.330, 0.0052);
const HAZE: Vec3 = Vec3::new(0.050, 0.76, 0.0022);

/// Towards the moon: low over the limb at the upper left, out of the picture; its light is on the clouds
/// and on the water under it.
const MOON: Vec3 = Vec3::new(-0.262, 0.105, -0.959);
/// How far through the clouds the eye is as there is nothing else to be seen: what was over them is gone
/// from there on.
pub const CLOSED: f32 = 0.5;
/// The moment of the war that stands still with reduced motion (seconds into it).
const STILL: f32 = 21.0;
/// How far the eye falls in the dive at the end: how much of its height, and how far it tips down.
const FALL: f32 = 0.58;
const TIP: f32 = 13.0 * PI / 180.0;

/// How the pictures' square lies on the ground.
#[derive(Clone, Copy, Debug)]
struct Lies {
    corner: Vec2,
    side: f32,
    /// How far along the eye's course the place under it is from where the square is measured from (radians).
    gone: f32,
}

/// The light of what is under the clouds, which they part in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    /// What comes from all of the sky, and what the sun or the moon adds to it where it falls.
    pub shade: Vec3,
    pub lit: Vec3,
}

impl Default for Under {
    fn default() -> Under {
        Under::DAY
    }
}

impl Under {
    /// By day, as TA lights its maps; and by night, or over what is dark itself.
    pub const DAY: Under = Under { shade: Vec3::new(0.152, 0.218, 0.322), lit: Vec3::new(0.832, 0.857, 0.864) };
    pub const NIGHT: Under = Under { shade: Vec3::new(0.012, 0.015, 0.025), lit: Vec3::new(0.066, 0.078, 0.112) };
    /// Over a map on its table, lit by a lamp in a dark room.
    pub const TABLE: Under = Under { shade: Vec3::new(0.066, 0.092, 0.138), lit: Vec3::new(0.400, 0.420, 0.440) };

    /// As a battlefield is lit at its time of day (none: TA's own light).
    pub fn of(day: Option<&Daylight>) -> Under {
        day.map_or(Under::DAY, |d| Under { shade: d.zenith * 0.34 + d.horizon * 0.12 + Vec3::new(0.010, 0.012, 0.018), lit: d.horizon * 0.60 + d.light_color * d.light_intensity * 0.40 })
    }
}

/// What the shot is taken for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shot {
    /// How far the loading has come (0 to 1).
    pub come: f32,
    /// How long it has been going (seconds).
    pub time: f32,
    /// How wide the picture is for its height.
    pub aspect: f32,
    /// How far the eye has fallen towards the world, the loading over (0 to 1).
    pub dive: f32,
    /// How far through the clouds over the lands it has fallen (0 over them, 1 under them): they close
    /// over the world, are all there is at [`CLOSED`], and part from there on over what is under the
    /// picture, which is clear wherever there are none.
    pub clouds: f32,
    pub under: Under,
    /// With reduced motion only the sun moves.
    pub still: bool,
    /// With reduced flashes nothing flashes: what comes down glows.
    pub gentle: bool,
}

/// The world from orbit at one moment.
#[derive(Clone, Debug)]
pub struct View {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    ahead: Vec3,
    sun: Vec3,
    gone: f32,
    time: f32,
    exposure: f32,
    glare: f32,
    war: f32,
    flashes: f32,
    clouds: f32,
    under: Under,
    fought: War,
}

/// How far under the level the limb is, from an eye so `high` over the ground.
fn dip(high: f32) -> f32 {
    (1.0 / (1.0 + high)).acos()
}

impl View {
    /// The shot: over the world's night with the sun under its limb, coming up as the loading does.
    pub fn sunrise(shot: &Shot) -> View {
        let come = shot.come.clamp(0.0, 1.0);
        let dive = shot.dive.clamp(0.0, 1.0);
        let going = if shot.still { STILL } else { shot.time };
        // Over the world's north pole, looking along -z and down at the limb, which lies across the
        // picture under its middle (lower in a narrow window, where the words are over it).
        let high = HIGH * (1.0 - FALL * dive);
        let eye = Vec3::Y * (1.0 + high);
        let low = if shot.aspect >= 1.2 { 0.20 } else { 0.05 };
        let pitch = -(dip(HIGH) - (low * (FOV * 0.5).tan()).atan()) - TIP * dive;
        // (The eye leans into its orbit a little: the limb is never quite level.)
        let roll = (-2.4f32).to_radians();
        let ahead = Vec3::new(0.0, pitch.sin(), -pitch.cos());
        let level = Vec3::X;
        let over = level.cross(ahead);
        let (s, c) = roll.sin_cos();
        let (right, up) = (level * c + over * s, over * c - level * s);
        // The sun from under the limb to clear of it, a third of the way in from the right. (The eye
        // falling, the limb comes up, and the sun over it with it.)
        let height = -dip(high) + (-6.2 + 8.1 * come).to_radians();
        let aside = 9.5f32.to_radians();
        let sun = Vec3::new(aside.sin() * height.cos(), height.sin(), -aside.cos() * height.cos());
        // The ground comes towards the eye, measured from half way to the limb.
        let gone = SPEED * going - 0.5 * dip(HIGH);
        let fought = war::war(going, Lies { corner: CORNER, side: SIDE, gone });
        View { eye, right, up, ahead, sun, gone, time: going, exposure: 1.15, glare: 1.0, war: 1.0, flashes: if shot.gentle { 0.0 } else { 1.0 }, clouds: shot.clouds.clamp(0.0, 1.0), under: shot.under, fought }
    }

    /// Where `p` is in a picture `width` × `height` (pixels), how many of its pixels a radius of the
    /// world is there, and whether it is seen (the world itself is not before it).
    fn seen_at(&self, p: Vec3, width: f32, height: f32) -> (f32, f32, f32, bool) {
        let half = (FOV * 0.5).tan();
        let v = p - self.eye;
        let z = v.dot(self.ahead);
        let scale = height * 0.5 / (half * z.max(1e-3));
        let (off, d) = (v.length(), v.normalize());
        let b = self.eye.dot(d);
        let low = (self.eye.length_squared() - b * b).max(0.0).sqrt();
        let hidden = low < 0.9998 && -b < off - 1e-3;
        (width * 0.5 + v.dot(self.right) * scale, height * 0.5 - v.dot(self.up) * scale, scale, z > 0.01 && !hidden)
    }

    /// Where on the picture (0 to 1 across and down) the sun is, over the limb or under it.
    pub fn sun_at(&self, aspect: f32) -> (f32, f32) {
        let half = (FOV * 0.5).tan();
        let z = self.sun.dot(self.ahead).max(1e-3);
        (0.5 + self.sun.dot(self.right) / (z * half * aspect) * 0.5, 0.5 - self.sun.dot(self.up) / (z * half) * 0.5)
    }

    /// How much of the sun the eye sees, in each colour: what of its disc is over the ground, through
    /// the air it stands in.
    pub fn sun_seen(&self) -> Vec3 {
        const ROUND: usize = 8;
        const OUT: usize = 3;
        let side = self.sun.any_orthonormal_vector();
        let other = self.sun.cross(side);
        let mut sum = Vec3::ZERO;
        for k in 0..ROUND * OUT {
            let (s, c) = ((k % ROUND) as f32 / ROUND as f32 * TAU).sin_cos();
            // (As many points in each ring of the same area.)
            let r = RADIUS * (((k / ROUND) as f32 + 0.5) / OUT as f32).sqrt();
            sum += through_the_air(self.eye, (self.sun + (side * c + other * s) * r).normalize());
        }
        sum / (ROUND * OUT) as f32
    }
}

/// What comes through the air of light from along `d` to an eye at `o` (none through the ground).
fn through_the_air(o: Vec3, d: Vec3) -> Vec3 {
    let b = o.dot(d);
    let low = (o.length_squared() - b * b).max(0.0).sqrt();
    if b < 0.0 && low < 1.0 {
        return Vec3::ZERO;
    }
    let top = 1.0 + AIR.w * 9.0;
    let half = (top * top - low * low).max(0.0).sqrt();
    let (from, to) = ((-b - half).max(0.0), (-b + half).max(0.0));
    const STEPS: usize = 32;
    let step = (to - from) / STEPS as f32;
    let mut depth = Vec3::ZERO;
    for k in 0..STEPS {
        let h = ((o + d * (from + (k as f32 + 0.5) * step)).length() - 1.0).max(0.0);
        depth += (AIR.truncate() / AIR.w * (-h / AIR.w).exp() + Vec3::splat(HAZE.x * 1.11 / HAZE.z * (-h / HAZE.z).exp())) * step;
    }
    Vec3::new((-depth.x).exp(), (-depth.y).exp(), (-depth.z).exp())
}

/// Mirrors `Orbit` in `shaders/orbit_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    right: [f32; 4],
    up: [f32; 4],
    ahead: [f32; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    light: [f32; 4],
    air: [f32; 4],
    haze: [f32; 4],
    seen: [f32; 4],
    size: [f32; 4],
    gone: [f32; 4],
    moon: [f32; 4],
    shade: [f32; 4],
    lit: [f32; 4],
    hits: [[f32; 4]; HITS],
    great: [[f32; 4]; HITS],
}

/// The most corners of ribbons there are at once.
const CORNERS: usize = 24 * 1024;

/// What draws it.
pub struct Orbit {
    world: wgpu::RenderPipeline,
    fire: wgpu::RenderPipeline,
    bursts: wgpu::RenderPipeline,
    shown: wgpu::RenderPipeline,
    /// The clouds' march, and what takes its grain out of their picture.
    clouds: OnceLock<[wgpu::RenderPipeline; 2]>,
    layout: wgpu::PipelineLayout,
    /// The latter's, which reads the march's picture (and that of what makes the light the picture shown).
    evens: wgpu::PipelineLayout,
    grainy: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    corners: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The world's pictures.
    art: wgpu::BindGroup,
}

/// Whether its pipelines may be made on a thread of their own while the game's are made elsewhere (see
/// [`crate::util::builds_side_by_side`]).
pub fn may_be_made_aside() -> bool {
    crate::util::builds_side_by_side()
}

/// What there is to be drawn, and seen, with the eye so far through the clouds ([`Shot::clouds`]): the
/// world, which they hide from where they close, and the clouds.
pub fn shows(clouds: f32) -> (bool, bool) {
    (clouds < CLOSED, clouds > 0.0 && clouds < 1.0)
}

/// What it is drawn into ([`Orbit::pictures`]): the world, and over it the clouds, which are soft, half as
/// large each way (they are the dearer by far for a graphics card).
pub struct Pictures {
    pub world: Target,
    pub clouds: Target,
    /// The world's light before it is the picture that is shown, and that as the shader reads it.
    light: Target,
    lit: wgpu::BindGroup,
    /// The clouds as their march leaves them, grain and all, and that picture as the shader reads it.
    grainy: Target,
    march: wgpu::BindGroup,
}

impl Pictures {
    /// How large the world's is.
    pub fn size(&self) -> (u32, u32) {
        (self.world.texture.width(), self.world.texture.height())
    }
}

impl Orbit {
    /// Makes its pipelines and reads its pictures: a few tenths of a second, on a thread of its own where it can be
    /// ([`may_be_made_aside`]). An error where the graphics card refuses them: the screen goes on
    /// without.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Orbit> {
        let packed = device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        std::thread::scope(|threads| {
            let reading: Vec<_> = (0..art::NAMES.len()).map(|nth| threads.spawn(move || art::read(nth, packed))).collect();
            let made = crate::sand_table::checked(device, "the world from orbit", || Made::new(device));
            let pictures = reading.into_iter().map(|r| r.join().map_err(|_| anyhow::anyhow!("the world's pictures"))?).collect::<Result<Vec<_>>>()?;
            let made = made?;
            let art = crate::sand_table::checked(device, "the pictures of the world from orbit", || made.hang(device, queue, &pictures, packed))?;
            Ok(made.done(art))
        })
    }

    /// What it is drawn into, `width` × `height` pixels.
    pub fn pictures(&self, device: &wgpu::Device, width: u32, height: u32) -> Result<Pictures> {
        let picture = |w: u32, h: u32| crate::sand_table::picture(device, w.max(1), h.max(1));
        let (w, h) = (width.div_ceil(2), height.div_ceil(2));
        let grainy = picture(w, h)?;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let light = crate::sand_table::checked(device, "the world's light", || Target::new(device, "orbit: light", width.max(1), height.max(1), LIGHT_FORMAT, 1, usage))?;
        let read = |label: &str, of: &Target| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: &self.grainy, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&of.view) }] });
        let (march, lit) = (read("orbit: the clouds' march", &grainy), read("orbit: the world's light", &light));
        Ok(Pictures { world: picture(width, height)?, clouds: picture(w, h)?, light, lit, grainy, march })
    }

    /// Makes what draws the clouds the eye falls through. It takes a graphics driver as long again as all
    /// the rest the first time, and is wanted only once the loading is over: the world's own picture does
    /// not wait for it, so it is made after, on the same thread ([`may_be_made_aside`]).
    pub fn make_clouds(&self, device: &wgpu::Device) -> Result<()> {
        let made = crate::sand_table::checked(device, "the clouds over the world", || {
            let shader = shader(device, "orbit: the clouds", crate::wgsl!("orbit_deck.wgsl"));
            [
                pipeline(device, &shader, &self.layout, "orbit: the clouds", ["vs_veil", "fs_clouds"], FORMAT, &[], None),
                pipeline(device, &shader, &self.evens, "orbit: the clouds made even", ["vs_veil", "fs_even"], FORMAT, &[], None),
            ]
        })?;
        self.clouds.set(made).ok();
        Ok(())
    }

    /// Whether there are clouds to fall through ([`Shot::clouds`]): not before they are made, nor where the
    /// graphics card refuses them.
    pub fn has_clouds(&self) -> bool {
        self.clouds.get().is_some()
    }

    /// Draws `view` into those of its `pictures` it has anything for ([`shows`]); `times`: where a GPU
    /// timer has its passes written down.
    pub fn draw(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &View, pictures: &Pictures, times: Option<wgpu::RenderPassTimestampWrites<'_>>) {
        let (w, h) = pictures.size();
        let (w, h) = (w as f32, h as f32);
        let half = (FOV * 0.5).tan();
        let mut u = Uniform::zeroed();
        u.right = view.right.extend(half * w / h).to_array();
        u.up = view.up.extend(half).to_array();
        u.ahead = view.ahead.extend(view.time).to_array();
        u.eye = view.eye.extend(2.0 * half / h).to_array();
        u.sun = view.sun.extend(RADIUS).to_array();
        u.light = LIGHT.extend(DISC).to_array();
        u.air = AIR.to_array();
        u.haze = HAZE.extend(0.0).to_array();
        u.seen = view.sun_seen().extend(view.glare).to_array();
        u.size = [w, h, view.exposure, view.war];
        u.gone = [view.gone, 0.0, 0.0, view.clouds];
        u.moon = MOON.normalize().extend(view.flashes).to_array();
        u.shade = view.under.shade.extend(0.0).to_array();
        u.lit = view.under.lit.extend(0.0).to_array();
        u.hits = [[0.0, 1.0, 0.0, -1.0]; HITS];
        for (k, hit) in view.fought.hits.iter().enumerate() {
            u.hits[k] = hit.at.extend(hit.age).to_array();
            u.great[k] = [hit.great, hit.own, if hit.aloft { 1.0 } else { 0.0 }, 0.0];
        }
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let (world, clouds) = shows(view.clouds);
        let mut corners = if world { view.fought.ribbons(view, (w, h)) } else { Vec::new() };
        corners.truncate(CORNERS);
        if !corners.is_empty() {
            queue.write_buffer(&self.corners, 0, bytemuck::cast_slice(&corners));
        }
        let clouds = self.clouds.get().filter(|_| clouds);
        let (begins, ends) = times.as_ref().map_or((None, None), |t| (t.beginning_of_pass_write_index, t.end_of_pass_write_index));
        let mut pass = |label: &str, picture: &Target, first: bool, last: bool| {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &picture.view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store }, depth_slice: None })],
                    depth_stencil_attachment: None,
                    timestamp_writes: times.as_ref().filter(|_| first || last).map(|t| wgpu::RenderPassTimestampWrites { query_set: t.query_set, beginning_of_pass_write_index: begins.filter(|_| first), end_of_pass_write_index: ends.filter(|_| last) }),
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            pass.set_bind_group(0, &self.group, &[]);
            pass
        };
        if world {
            let mut light = pass("orbit", &pictures.light, true, false);
            light.set_pipeline(&self.world);
            light.set_bind_group(1, &self.art, &[]);
            light.draw(0..3, 0..1);
            if !corners.is_empty() {
                light.set_pipeline(&self.fire);
                light.set_vertex_buffer(0, self.corners.slice(..));
                light.draw(0..corners.len() as u32, 0..1);
            }
            light.set_pipeline(&self.bursts);
            // (The oldest first: the newest stand before them.)
            for k in (0..view.fought.hits.len() as u32).rev() {
                light.draw(0..4, k..k + 1);
            }
            drop(light);
            let mut pass = pass("orbit: as it is shown", &pictures.world, false, clouds.is_none());
            pass.set_pipeline(&self.shown);
            pass.set_bind_group(1, &pictures.lit, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some([march, even]) = clouds {
            let mut marched = pass("orbit: the clouds", &pictures.grainy, !world, false);
            marched.set_pipeline(march);
            marched.draw(0..3, 0..1);
            drop(marched);
            let mut pass = pass("orbit: the clouds made even", &pictures.clouds, false, true);
            pass.set_pipeline(even);
            pass.set_bind_group(1, &pictures.march, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Its pipelines and its layouts, before its pictures are there.
struct Made {
    pipelines: [wgpu::RenderPipeline; 4],
    layout: wgpu::PipelineLayout,
    evens: wgpu::PipelineLayout,
    grainy: wgpu::BindGroupLayout,
    hung: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    corners: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Made {
    fn new(device: &wgpu::Device) -> Made {
        use wgpu::{BindGroupLayoutEntry as Entry, BindingType as Type, ShaderStages as Stages};
        let of = |label: &str, entries: &[Entry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let texture = |binding: u32, filterable: bool| Entry { binding, visibility: Stages::FRAGMENT, ty: Type::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let uniforms = of("orbit", &[Entry { binding: 0, visibility: Stages::VERTEX_FRAGMENT, ty: Type::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }]);
        let grainy = of("orbit: a picture of its own", &[texture(0, false)]);
        let mut entries = vec![Entry { binding: 0, visibility: Stages::FRAGMENT, ty: Type::Sampler(wgpu::SamplerBindingType::Filtering), count: None }];
        entries.extend((1..=art::NAMES.len() as u32).map(|n| texture(n, true)));
        let hung = of("orbit: the world's pictures", &entries);
        let laid = |groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("orbit"), bind_group_layouts: groups, immediate_size: 0 });
        let (layout, evens, pictured) = (laid(&[Some(&uniforms)]), laid(&[Some(&uniforms), Some(&grainy)]), laid(&[Some(&uniforms), Some(&hung)]));
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("orbit"), size: std::mem::size_of::<Uniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let corners = device.create_buffer(&wgpu::BufferDescriptor { label: Some("orbit: smoke and fire"), size: (CORNERS * std::mem::size_of::<Corner>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("orbit"), layout: &uniforms, entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }] });
        let (world, war) = (shader(device, "orbit", crate::wgsl!("orbit.wgsl")), shader(device, "orbit: the war", crate::wgsl!("orbit_war.wgsl")));
        // (Light added to what is there, and smoke before it.)
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let corner = [wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Corner>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4] }];
        let pipelines = [
            pipeline(device, &world, &pictured, "orbit: the world", ["vs_whole", "fs_orbit"], LIGHT_FORMAT, &[], None),
            pipeline(device, &war, &layout, "orbit: smoke and fire", ["vs_fire", "fs_fire"], LIGHT_FORMAT, &corner, over),
            pipeline(device, &war, &layout, "orbit: where warheads come down", ["vs_burst", "fs_burst"], LIGHT_FORMAT, &[], over),
            pipeline(device, &war, &evens, "orbit: as it is shown", ["vs_whole", "fs_shown"], FORMAT, &[], None),
        ];
        Made { pipelines, layout, evens, grainy, hung, uniform, corners, group }
    }

    /// Its pictures on the graphics card.
    fn hang(&self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[art::Read], packed: bool) -> wgpu::BindGroup {
        let format = if packed { wgpu::TextureFormat::Bc4RUnorm } else { wgpu::TextureFormat::R8Unorm };
        let views: Vec<wgpu::TextureView> = pictures.iter().zip(art::NAMES).map(|(picture, name)| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(name), size: wgpu::Extent3d { width: picture.side, height: picture.side, depth_or_array_layers: 1 }, mip_level_count: picture.levels.len() as u32, sample_count: 1,
                dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
            });
            for (level, texels) in picture.levels.iter().enumerate() {
                let side = picture.side >> level;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    texels,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(if packed { side * 2 } else { side }), rows_per_image: None },
                    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                );
            }
            texture.create_view(&Default::default())
        }).collect();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("orbit: the world's pictures"), address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default()
        });
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(&sampler) }];
        entries.extend(views.iter().enumerate().map(|(n, view)| wgpu::BindGroupEntry { binding: n as u32 + 1, resource: wgpu::BindingResource::TextureView(view) }));
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("orbit: the world's pictures"), layout: &self.hung, entries: &entries })
    }

    fn done(self, art: wgpu::BindGroup) -> Orbit {
        let [world, fire, bursts, shown] = self.pipelines;
        Orbit { world, fire, bursts, shown, clouds: OnceLock::new(), layout: self.layout, evens: self.evens, grainy: self.grainy, uniform: self.uniform, corners: self.corners, group: self.group, art }
    }
}

/// One of its shaders, what they share before it.
fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    crate::util::shader_standalone(device, label, &[crate::wgsl!("orbit_common.wgsl"), source].concat())
}

/// One of its pipelines: its vertex and its fragment stage's names, what it draws into and from.
#[allow(clippy::too_many_arguments)]
fn pipeline(device: &wgpu::Device, shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, label: &str, [vertex, fragment]: [&str; 2], format: wgpu::TextureFormat, buffers: &[wgpu::VertexBufferLayout<'_>], blend: Option<wgpu::BlendState>) -> wgpu::RenderPipeline {
    let topology = if vertex == "vs_burst" { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList };
    let buffers: Vec<Option<wgpu::VertexBufferLayout<'_>>> = buffers.iter().cloned().map(Some).collect();
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(vertex), buffers: &buffers, compilation_options: Default::default() },
        primitive: wgpu::PrimitiveState { topology, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(fragment), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(come: f32, time: f32) -> Shot {
        Shot { come, time, aspect: 16.0 / 9.0, ..Default::default() }
    }

    /// The sun comes up as the loading does: under the limb to begin with, none of it seen for half of
    /// the way, and clear of the ground by the end; redder than white while it is low in the air.
    #[test]
    fn the_sun_comes_up_with_the_loading() {
        let seen = |come: f32| View::sunrise(&shot(come, 1.0)).sun_seen();
        assert_eq!(seen(0.0), Vec3::ZERO);
        assert_eq!(seen(0.5), Vec3::ZERO);
        let clear = seen(1.0);
        assert!(clear.x > 0.75 && clear.z > 0.25, "{clear}");
        let mut last = Vec3::ZERO;
        for k in 0..=100 {
            let now = seen(k as f32 / 100.0);
            assert!((now - last).min_element() > -1e-4, "it never goes back");
            assert!(now.x >= now.z - 1e-4, "through the air it is red, never blue");
            last = now;
        }
        // (In the picture it goes straight up.)
        let (a, b) = (View::sunrise(&shot(0.0, 0.0)).sun_at(16.0 / 9.0), View::sunrise(&shot(1.0, 0.0)).sun_at(16.0 / 9.0));
        assert!(b.1 < a.1 - 0.1 && (0.55..0.85).contains(&b.0), "{a:?} to {b:?}");
    }

    /// With reduced motion nothing goes by and nothing flies about: the sun alone comes up.
    #[test]
    fn with_reduced_motion_only_the_sun_moves() {
        let still = |come: f32, time: f32| View::sunrise(&Shot { still: true, ..shot(come, time) });
        let (a, b) = (still(0.2, 0.5), still(0.8, 7.0));
        assert_eq!((a.gone, a.time, a.fought), (b.gone, b.time, b.fought));
        assert!(b.sun.y > a.sun.y);
    }

    /// Each of its shaders is whole, and has the same measures as this file.
    #[test]
    fn its_shaders_are_sound() {
        use wgpu::naga;
        let common = include_str!("shaders/orbit_common.wgsl");
        let stages: [(&str, &[&str]); 3] = [
            (include_str!("shaders/orbit.wgsl"), &["vs_whole", "fs_orbit"]),
            (include_str!("shaders/orbit_war.wgsl"), &["vs_whole", "vs_fire", "fs_fire", "vs_burst", "fs_burst", "fs_shown"]),
            (include_str!("shaders/orbit_deck.wgsl"), &["vs_veil", "fs_clouds", "fs_even"]),
        ];
        for (source, names) in stages {
            let source = &[common, source].concat();
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
            let size = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Orbit")).map(|(_, t)| t.inner.size(module.to_ctx()));
            assert_eq!(size, Some(std::mem::size_of::<Uniform>() as u32), "the shaders' Orbit is this file's Uniform");
            assert!(names.iter().all(|n| module.entry_points.iter().any(|e| e.name == *n)), "{names:?}");
        }
        let world = include_str!("shaders/orbit.wgsl");
        assert!(world.contains(&format!("const SIDE = {SIDE};")) && world.contains(&format!("const CORNER = vec2<f32>({}, {});", CORNER.x, CORNER.y)), "the pictures' square lies where the war has it");
        for (n, name) in art::NAMES.iter().enumerate() {
            assert!(world.contains(&format!("@group(1) @binding({}) var {name}: texture_2d<f32>;", n + 1)), "{name}");
        }
    }

    /// The dive goes down towards the ground, and the ground fills the picture by its end.
    #[test]
    fn the_dive_goes_down() {
        let at = |dive: f32| View::sunrise(&Shot { dive, ..shot(1.0, 5.0) });
        let limb = |v: &View| {
            // (Where along the picture's middle the ground begins, 0 its top and 1 its foot.)
            (0..=1000).map(|k| k as f32 / 1000.0).find(|y| {
                let d = (v.ahead + v.up * ((1.0 - 2.0 * y) * (FOV * 0.5).tan())).normalize();
                let b = v.eye.dot(d);
                b < 0.0 && v.eye.length_squared() - b * b < 1.0
            })
        };
        assert!(at(1.0).eye.y < at(0.0).eye.y - 0.03 && at(1.0).eye.y > 1.01);
        let (before, after) = (limb(&at(0.0)).unwrap(), limb(&at(1.0)).unwrap());
        assert!((0.5..0.7).contains(&before) && after < before - 0.15, "{before} to {after}");
        // (The sun stays as far over the limb, and seen whole.)
        let over = |v: &View| v.sun.y.asin() + dip(v.eye.length() - 1.0);
        assert!((over(&at(0.0)) - over(&at(1.0))).abs() < 1e-3 && over(&at(1.0)) > RADIUS);
        // (Redder, from lower down: it is seen through more of the air.)
        let (high, low) = (at(0.0).sun_seen(), at(1.0).sun_seen());
        assert!(low.x > 0.5 && low.x < high.x && low.z / low.x < high.z / high.x, "{high} to {low}");
    }

    /// The clouds part in the light of what is there: bright by day, red at sunset, and at night not much
    /// brighter than the dark.
    #[test]
    fn the_clouds_part_in_the_light_of_the_day() {
        let noon = crate::daylight::Noon {
            sun_dir: Vec3::new(0.4, 0.8, 0.3),
            sun_color: Vec3::new(1.0, 0.95, 0.86),
            sun_intensity: 1.0,
            ambient: Vec3::splat(0.5),
            horizon: Vec3::new(0.62, 0.70, 0.78),
            zenith: Vec3::new(0.20, 0.36, 0.62),
            shadow: 0.6,
            moon_dir: None,
        };
        let at = |hours: f32| Under::of(Some(&crate::daylight::at(hours, &noon)));
        let (day, dusk, night) = (at(12.0), at(17.8), at(0.0));
        assert!(day.lit.min_element() > 0.7 && (day.lit - Under::DAY.lit).abs().max_element() < 0.1, "{day:?}");
        assert!(dusk.lit.x > 1.3 * dusk.lit.z && dusk.lit.x > 0.5, "{dusk:?}");
        assert!(night.lit.max_element() < 0.15 && night.lit.z > night.lit.x && (night.lit - Under::NIGHT.lit).abs().max_element() < 0.02, "{night:?}");
        assert_eq!(Under::of(None), Under::default());
    }

    /// What is seen of `view`: the clouds' picture over the world's, clear (premultiplied) where neither is.
    fn drawn(orbit: &Orbit, device: &wgpu::Device, queue: &wgpu::Queue, view: &View, pictures: &Pictures) -> image::RgbaImage {
        let mut encoder = device.create_command_encoder(&Default::default());
        orbit.draw(queue, &mut encoder, view, pictures, None);
        queue.submit([encoder.finish()]);
        let read = |picture: &Target| crate::sand_table::tests::pixels(device, queue, picture);
        let (w, h) = pictures.size();
        let (world, clouds) = shows(view.clouds);
        let mut seen = if world { read(&pictures.world) } else { image::RgbaImage::new(w, h) };
        if clouds {
            let over = image::imageops::resize(&read(&pictures.clouds), w, h, image::imageops::FilterType::Triangle);
            for (to, from) in seen.pixels_mut().zip(over.pixels()) {
                let left = 1.0 - from.0[3] as f32 / 255.0;
                to.0 = std::array::from_fn(|k| (from.0[k] as f32 + to.0[k] as f32 * left).round().min(255.0) as u8);
            }
        }
        seen
    }

    /// Pictures of it on the GPU (`TA_TABLE_SIZE`): `TA_ORBIT="come,seconds[,dive[,clouds]];..."`, saved to
    /// `TA_TABLE_OUT` where that is given, and how long its pipelines and each picture take; the clouds part by
    /// day, or with `TA_ORBIT_NIGHT=1` by night. `TA_SHADERS=<folder>` tries a changed shader.
    #[test]
    #[ignore = "requires a GPU"]
    fn a_world_from_orbit() {
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let size = var("TA_TABLE_SIZE", "1600x900").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        let out = std::env::var_os("TA_TABLE_OUT").map(std::path::PathBuf::from);
        if let Some(out) = &out {
            std::fs::create_dir_all(out).unwrap();
        }
        let card = crate::sand_table::tests::card();
        let (device, queue, _) = &card;
        let started = std::time::Instant::now();
        let orbit = Orbit::new(device, queue).unwrap();
        println!("its pipelines in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
        let started = std::time::Instant::now();
        orbit.make_clouds(device).unwrap();
        println!("its clouds' in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
        for (k, shot) in var("TA_ORBIT", "0,1.5;0.45,4.5;0.75,7;1,9").split(';').enumerate() {
            let v: Vec<f32> = shot.split(',').map(|v| v.trim().parse().unwrap()).collect();
            let view = View::sunrise(&Shot { come: v[0], time: v.get(1).copied().unwrap_or(1.0), aspect: size.0 as f32 / size.1 as f32, dive: v.get(2).copied().unwrap_or(0.0), clouds: v.get(3).copied().unwrap_or(0.0), under: if std::env::var_os("TA_ORBIT_NIGHT").is_some() { Under::NIGHT } else { Under::DAY }, ..Default::default() });
            let pictures = orbit.pictures(device, size.0, size.1).unwrap();
            let picture = drawn(&orbit, device, queue, &view, &pictures);
            if let Some(out) = &out {
                picture.save(out.join(format!("orbit_{k}.png"))).unwrap();
            }
            let ms = crate::sand_table::tests::timed(&card, |encoder, times| orbit.draw(queue, encoder, &view, &pictures, Some(times)));
            println!("{} come, {} s: drawn at {} × {} in {ms:.3} ms", v[0], v.get(1).copied().unwrap_or(1.0), size.0, size.1);
        }
    }

    /// The clouds are all there is where one picture gives way to the other, and none of them is left at the
    /// end: nothing jumps at either.
    #[test]
    #[ignore = "requires a GPU"]
    fn the_clouds_close_and_open() {
        let (device, queue, _) = &crate::sand_table::tests::card();
        let orbit = Orbit::new(device, queue).unwrap();
        assert!(!orbit.has_clouds());
        orbit.make_clouds(device).unwrap();
        assert!(orbit.has_clouds());
        let pictures = orbit.pictures(device, 480, 270).unwrap();
        let drawn = |clouds: f32| drawn(&orbit, device, queue, &View::sunrise(&Shot { dive: 0.4, clouds, ..shot(1.0, 5.0) }), &pictures);
        let (before, after) = (drawn(CLOSED - 1e-4), drawn(CLOSED));
        assert!(before.pixels().chain(after.pixels()).all(|p| p.0[3] == 255), "all of it is covered");
        let step = before.pixels().zip(after.pixels()).flat_map(|(a, b)| (0..3).map(move |k| a.0[k].abs_diff(b.0[k]))).max().unwrap();
        assert!(step <= 3, "{step}");
        let open = |clouds: f32| drawn(clouds).pixels().map(|p| 1.0 - p.0[3] as f64 / 255.0).sum::<f64>() / (480.0 * 270.0);
        let mut last = 0.0;
        for clouds in [0.55, 0.65, 0.75, 0.85, 0.95, 0.99] {
            let now = open(clouds);
            assert!(now >= last - 0.08, "they part: {now} after {last}");
            last = now;
        }
        assert!(last > 0.97, "{last}");
    }

    /// How much of a picture follows the noise the clouds' march sets off by, in levels of its alpha: from piece
    /// to piece, as it may go either way.
    fn grain(picture: &image::RgbaImage) -> f64 {
        const PIECE: u32 = 24;
        let fract = |v: f64| v - v.floor();
        let noise = |x: u32, y: u32| fract(52.9829189 * fract(0.06711056 * (x as f64 + 0.5) + 0.00583715 * (y as f64 + 0.5)));
        let alpha = |x: u32, y: u32| picture.get_pixel(x, y).0[3] as f64;
        // (Each pixel against the middle of those about it, which leaves little of the clouds' own shapes.)
        let own = |of: &dyn Fn(u32, u32) -> f64, x: u32, y: u32| of(x, y) - (of(x - 1, y) + of(x + 1, y) + of(x, y - 1) + of(x, y + 1)) / 4.0;
        let (mut sum, mut pieces) = (0.0, 0);
        for top in (1..picture.height() - PIECE).step_by(PIECE as usize) {
            for left in (1..picture.width() - PIECE).step_by(PIECE as usize) {
                let (mut both, mut noises) = (0.0, 0.0);
                for (x, y) in (top..top + PIECE).flat_map(|y| (left..left + PIECE).map(move |x| (x, y))) {
                    let n = own(&noise, x, y);
                    both += own(&alpha, x, y) * n;
                    noises += n * n;
                }
                sum += (both / noises).abs();
                pieces += 1;
            }
        }
        sum / pieces as f64
    }

    /// Their march leaves a grain on the clouds, which would be a comb along their edges at twice its size:
    /// less than can be seen of it is left in the picture that is shown, and nothing else of them is lost.
    #[test]
    #[ignore = "requires a GPU"]
    fn the_clouds_have_no_grain() {
        let (device, queue, _) = &crate::sand_table::tests::card();
        let orbit = Orbit::new(device, queue).unwrap();
        orbit.make_clouds(device).unwrap();
        let pictures = orbit.pictures(device, 960, 540).unwrap();
        // (Once they have closed there is no edge of theirs left for it to show on.)
        for (clouds, edges) in [(0.2, true), (0.3, true), (0.6, false)] {
            drawn(&orbit, device, queue, &View::sunrise(&Shot { dive: 0.2, clouds, ..shot(1.0, 5.0) }), &pictures);
            let [grainy, even] = [&pictures.grainy, &pictures.clouds].map(|p| crate::sand_table::tests::pixels(device, queue, p));
            let whole = |p: &image::RgbaImage| p.pixels().map(|p| p.0[3] as f64).sum::<f64>() / (p.width() * p.height()) as f64;
            println!("the clouds {clouds} closed: a grain of {:.3} levels, {:.3} in their march", grain(&even), grain(&grainy));
            assert!(!edges || grain(&grainy) > 2.0, "{clouds}: their march has the grain this looks for: {}", grain(&grainy));
            assert!(grain(&even) < 0.25, "{clouds}: {} of {}", grain(&even), grain(&grainy));
            assert!((whole(&even) - whole(&grainy)).abs() < 1.0, "{clouds}: {} of {}", whole(&even), whole(&grainy));
        }
    }
}
