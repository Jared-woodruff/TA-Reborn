//! Presentation of combat: projectiles, explosions, smoke, muzzle glows, and the GPU particle
//! bursts (sparks, embers, flames, dust, grit; `effects_particles.rs`) that go with them.
//!
//! Everything here is client-side eye candy driven by simulation events and projectile
//! state; it never feeds back into the deterministic simulation.

use std::collections::{HashMap, VecDeque};

use glam::{Mat4, Quat, Vec2, Vec3};
use ta_data::RenderType;
use ta_render::{BeamInstance, DrawInstance, LandBeyond, Mark, Marks, ModelId, ParticleBurst, Renderer, SpriteId, SpriteInstance};
use ta_sim::{Sim, SimEvent, UnitId};
use ta_vfs::Vfs;

/// A playing sprite animation (explosions).
struct Anim {
    frames: usize,
    start: f32,
    pos: Vec3,
    fps: f32,
    scale: f32,
    brightness: f32,
}

/// A weapon's model in flight (a missile's, a rocket's, a torpedo's, a bomb's) and where its
/// tail is.
struct WeaponModel {
    model: ModelId,
    /// Its pieces' matrices as it rests, in its flight's frame: nose along +z, the body's middle
    /// on the line it flies. (TA's lie off it: the Arm's nuke 6 px up and 5 to one side of its
    /// projectile's place, so its exhaust, put there, came out from under it.)
    pieces: Vec<Mat4>,
    /// Where its tail ends, along its flight from the projectile's place (px; behind it, so less
    /// than nothing), and how thick its body is.
    tail: f32,
    girth: f32,
}

impl WeaponModel {
    /// Its tail and girth, and its body moved onto the flight's line, from its pieces as they rest
    /// (in the flight's frame), their names and its triangles' corners on them. The body is what
    /// is not its flare: TA's rockets and some missiles carry their exhaust as a piece of their
    /// own (`flare`, `missile flare`, `misflare`: the Merl's 35 px long behind a 30 px rocket, a
    /// thin stalk to a yellow-green leaf), the flame starting where the body ends. A missile
    /// drawn with Reborn's flame (`flame`: one with a smoke trail) is drawn without it.
    fn new(model: ModelId, rest: Vec<Mat4>, names: &[&str], corners: impl Iterator<Item = (u32, Vec3)>, flame: bool) -> WeaponModel {
        let flare = |piece: u32| names.get(piece as usize).is_some_and(|n| n.to_ascii_lowercase().contains("flare"));
        let body = names.iter().enumerate().any(|(i, _)| !flare(i as u32));
        let (lo, hi) = corners
            .filter(|&(piece, _)| !body || !flare(piece))
            .filter_map(|(piece, at)| rest.get(piece as usize).map(|m| m.transform_point3(at)))
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        if lo.x > hi.x {
            // (Nothing drawn: a missile's old place for its flame.)
            return WeaponModel { model, pieces: rest, tail: -6.0, girth: 6.0 };
        }
        let middle = Mat4::from_translation(-Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, 0.0));
        // (A piece left out is drawn shrunk to nothing where it was.)
        let gone = Mat4::from_scale(Vec3::splat(1e-4));
        let pieces = rest.iter().enumerate().map(|(i, m)| if flame && body && flare(i as u32) { middle * *m * gone } else { middle * *m }).collect();
        WeaponModel { model, pieces, tail: lo.z, girth: (hi.x - lo.x).min(hi.y - lo.y).max(1.0) }
    }
}

/// How a projectile's model lies along `dir`, the way it flies: its nose along it, its top kept
/// up (no roll; turned from +z the shortest way, a missile rolled as it turned and flew upside
/// down northwards); straight up or down, facing `towards` (the way it is headed for, and turns
/// over to).
fn flight_rotation(dir: Vec3, towards: Vec3) -> Quat {
    let level = if dir.x.abs() + dir.z.abs() > 1e-4 { dir } else { towards };
    Quat::from_rotation_y(level.x.atan2(level.z)) * Quat::from_rotation_x(-dir.y.clamp(-1.0, 1.0).asin())
}

/// What one of TA's explosion animations looks like, measured from its frames when it loads.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AnimLook {
    /// Half the size of its biggest frame (world units at scale 1: a sprite pixel is one).
    radius: f32,
    /// A blast of fire (its painted colours white-hot to red, smoke-grey), rather than a splash,
    /// a shock ring or an energy burst (blue or green). With the perspective camera fire is
    /// drawn as fireballs (`fireball_bursts`) in place of TA's painting, which magnified shows
    /// its pixels.
    fire: bool,
}

/// An [`AnimLook`] measured a frame at a time, as its frames are read (`effects_anims.rs`).
#[derive(Default)]
struct LookSum {
    biggest: f32,
    /// The opaque pixels' colour (each weighted by how bright it is) and their weights, summed.
    sum: [f64; 3],
    weight: f64,
}

impl LookSum {
    /// A frame as painted.
    fn add(&mut self, f: &ta_formats::gaf::GafFrame, palette: &ta_formats::image::Palette) {
        let img = &f.image;
        self.biggest = self.biggest.max((img.width + img.height) as f32 * 0.5);
        for (&p, _) in img.pixels.iter().zip(&img.opaque).filter(|&(_, &o)| o) {
            let [r, g, b, _] = palette.rgba(p);
            self.colour([r, g, b], 1.0);
        }
    }

    /// A frame read reduced: as big as painted, each texel's colour standing for the opaque
    /// pixels it covers.
    fn add_reduced(&mut self, f: &ta_formats::gaf::ReducedFrame) {
        self.biggest = self.biggest.max((f.full_width + f.full_height) as f32 * 0.5);
        let per_alpha = f.scale * f.scale / 255.0;
        for t in f.rgba.as_chunks::<4>().0.iter().filter(|t| t[3] > 0) {
            self.colour([t[0], t[1], t[2]], f64::from(t[3]) * per_alpha);
        }
    }

    /// Another sum's frames as well.
    fn and(&mut self, other: LookSum) {
        self.biggest = self.biggest.max(other.biggest);
        self.weight += other.weight;
        for (sum, theirs) in self.sum.iter_mut().zip(other.sum) {
            *sum += theirs;
        }
    }

    fn colour(&mut self, [r, g, b]: [u8; 3], pixels: f64) {
        let w = (r as f64 + g as f64 + b as f64) / 765.0 * pixels;
        self.sum[0] += r as f64 * w;
        self.sum[1] += g as f64 * w;
        self.sum[2] += b as f64 * w;
        self.weight += w;
    }

    /// The opaque pixels' mean colour, the bright ones counting most: fire is red over blue and
    /// about as red as green, or redder.
    fn look(&self) -> AnimLook {
        let [r, g, b] = self.sum.map(|c| c / self.weight.max(1e-9));
        AnimLook { radius: self.biggest * 0.5, fire: self.weight > 0.0 && r >= b * 1.05 && r >= g * 0.95 }
    }
}

/// A smoke puff / glow particle.
/// An expanding shockwave ring on the ground (large blasts).
/// A destroyed unit's wreck burning, then smouldering: seconds of flames, and of both (the
/// bigger the unit, the longer).
struct Burning {
    pos: Vec3,
    start: f32,
    big: bool,
    next_puff: f32,
    fire: f32,
    smoulder: f32,
}

/// Tint of the smoke of burning fuel and wrecks (on the smoke sprite's grey).
const DARK_SMOKE: [f32; 3] = [0.42, 0.39, 0.36];
/// How charred a flying piece of a destroyed unit is drawn (see `Debris::damage`): as it is
/// thrown off, its cracks glowing, and three seconds on, cooled.
const DEBRIS_DAMAGE: (f32, f32) = (0.95, 0.7);
/// The flags of what is left of the dead (debris, a charred hull): their lights out, their
/// animated textures held (`playing: 0`).
const DEAD_LIGHTS: u32 = 255 << ta_render::model::FLAG_LIGHTS_OUT_SHIFT;

/// How fast smoke drifts on the wind (world units a second at a moderate wind).
const SMOKE_WIND: f32 = 16.0;

/// A D-gun ball running along the ground burns a blackened trail: a mark this far apart, this wide,
/// while it runs no higher than `DGUN_TRAIL_HEIGHT` over the ground (not over water).
const DGUN_TRAIL_STEP: f32 = 9.0;
const DGUN_TRAIL_SIZE: f32 = 26.0;
const DGUN_TRAIL_HEIGHT: f32 = 32.0;

/// The marks of a trail burned from `last` (where its last one is) to `to`, `step` apart along the
/// ground (heights aside): none until it has gone a step, then each step on its way, however far
/// it went since the last frame; and where the last of them now is.
fn dgun_trail(last: Vec3, to: Vec3, step: f32) -> (Vec<Vec3>, Vec3) {
    let flat = Vec3::new(to.x - last.x, 0.0, to.z - last.z);
    let gone = flat.length();
    let n = (gone / step).floor() as usize;
    if n == 0 {
        return (Vec::new(), last);
    }
    let marks: Vec<Vec3> = (1..=n).map(|i| last.lerp(to, i as f32 * step / gone)).collect();
    let end = *marks.last().unwrap();
    (marks, end)
}

/// Seconds scorch marks take to fade away, how they fade (by what is left of that time, to this power)
/// and how many are kept; their picture's side.
const SCORCH_LIFE: f32 = 60.0;
const SCORCH_FADE: f32 = 0.6;
const MAX_SCORCHES: usize = 400;
const SCORCH_TEXELS: u32 = 128;
/// Seconds a wreck burns with flames, and smoulders in total (a unit without a death blast:
/// its fuel; a wreck's own by its size, see `unit_died`), and the most burning at once.
const FIRE_TIME: f32 = 7.0;
const SMOULDER_TIME: f32 = 30.0;
const MOST_BURNING: usize = 160;

/// A short-lived dynamic light (explosion fireball, muzzle flash) that fades out.
struct TimedLight {
    pos: Vec3,
    color: [f32; 3],
    radius: f32,
    start: f32,
    life: f32,
}

/// Hot air over a blast, shimmering for a while (heat haze).
struct TimedHeat {
    pos: Vec3,
    radius: f32,
    strength: f32,
    start: f32,
    life: f32,
}

/// A model piece thrown off by a dying unit.
struct Debris {
    model: ModelId,
    piece: usize,
    /// The flying piece's world matrix.
    matrix: Mat4,
    surface: std::sync::Arc<crate::scene::PieceSurface>,
    pos: Vec3,
    vel: Vec3,
    heading: f32,
    axis: Vec3,
    spin: f32,
    angle: f32,
    start: f32,
    flags: i32,
    /// Time the piece came to rest (it then sinks away).
    landed: Option<f32>,
    trail: f32,
    /// Its unit's player colour, and how charred it is drawn (a unit's battle damage: soot,
    /// and cracks glowing while it is hot, cooling as it flies).
    team: u32,
    damage: f32,
    /// The water's level over a piece thrown off deep under it (a submarine's): it tumbles
    /// slowly down to the sea bed, never out of the water. None in the air.
    under: Option<f32>,
}

/// How far under the water a piece starts that stays under it: a submarine's, not a ship's.
const DEBRIS_UNDER: f32 = 8.0;

impl Debris {
    /// `dt` seconds of the piece's flight, or of its way down through the water.
    fn fly(&mut self, dt: f32) {
        let gravity = match (self.under, self.flags & FALL != 0) {
            (Some(_), _) => 26.0,
            (None, true) => 300.0,
            (None, false) => 220.0,
        };
        self.vel.y -= gravity * dt;
        if self.under.is_some() {
            // (The water's drag: soon sinking at a steady pace.)
            self.vel *= (-1.4 * dt).exp();
        }
        self.pos += self.vel * dt;
        self.angle += self.spin * dt;
        if let Some(level) = self.under {
            let top = level - self.surface.radius.min(DEBRIS_UNDER);
            if self.pos.y > top {
                self.pos.y = top;
                self.vel.y = self.vel.y.min(0.0);
            }
        }
    }

    fn transform(&self) -> Mat4 {
        Mat4::from_translation(self.pos) * Mat4::from_rotation_y(self.heading) * Mat4::from_axis_angle(self.axis, self.angle)
    }
}

/// Clearance of the actual mesh above the terrain and its lowest contact point. The model's
/// pivot can be outside its geometry (arms and guns often are), so stopping the pivot at the
/// terrain leaves some fragments hanging in the air and buries others. Sampling each vertex
/// also seats a tilted piece on sloping ground instead of on a plane through its origin.
fn debris_contact(vertices: &[Vec3], matrix: Mat4, ground: impl Fn(f32, f32) -> f32) -> (f32, Vec3) {
    vertices.iter().map(|&v| {
        let p = matrix.transform_point3(v);
        let floor = ground(p.x, p.z);
        (p.y - floor, Vec3::new(p.x, floor, p.z))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::INFINITY, Vec3::ZERO))
}

/// Live particles above which new ones thin out, and the most there can be (at High effects
/// quality; Low keeps a quarter, Ultra twice as many).
const PARTICLES_SOFT: usize = 16_000;
const PARTICLES_MAX: usize = 32_000;
/// The same for flying debris (each piece is a model instance).
const DEBRIS_SOFT: usize = 600;
const DEBRIS_MAX: usize = 1_500;

/// How much effects detail the player wants.
#[derive(Clone, Copy, Debug)]
pub struct Detail {
    /// Scales the particle and debris budgets.
    pub budget: f32,
    /// Scales weather density (0 = none).
    pub weather: f32,
    pub tracks: bool,
    /// Walkers leave their footprints beside the tanks' tracks (in every battle; not in the
    /// launcher's pictures, where rows of them from above look like a fault).
    pub prints: bool,
    /// Most GPU particles alive at once, and the share of each burst's particles emitted.
    pub particles: u32,
    pub particle_density: f32,
}

impl Detail {
    pub fn from_settings(g: &ta_config::Graphics) -> Detail {
        let (budget, weather, tracks, particles, particle_density) = match g.effects {
            ta_config::Quality::Low => (0.25, 0.4, false, 1 << 15, 0.35),
            ta_config::Quality::Medium => (0.5, 0.7, true, 1 << 16, 0.6),
            ta_config::Quality::High => (1.0, 1.0, true, 1 << 17, 1.0),
            ta_config::Quality::Ultra => (2.0, 1.4, true, 1 << 18, 1.5),
        };
        Detail { budget, weather: if g.weather { weather } else { 0.0 }, tracks, prints: true, particles, particle_density }
    }
}

impl Default for Detail {
    fn default() -> Detail {
        Detail { budget: 1.0, weather: 1.0, tracks: true, prints: true, particles: 1 << 17, particle_density: 1.0 }
    }
}

const EXPLODE_ON_HIT: i32 = 2;
const FALL: i32 = 4;
const SMOKE: i32 = 8;
const FIRE: i32 = 16;
const BITMAPONLY: i32 = 32;

#[derive(Clone)]
struct Particle {
    sprite: SpriteId,
    pos: Vec3,
    vel: Vec3,
    start: f32,
    life: f32,
    size0: f32,
    size1: f32,
    alpha: f32,
    additive: bool,
    /// How fast it falls (units a second, each second): sparks do, a glow or a flame does not.
    gravity: f32,
    tint: [f32; 3],
    brightness: f32,
    rotation: f32,
}

/// Sparks falling (see `Particle::gravity`).
const SPARK_FALL: f32 = 180.0;

/// So many particles to a thread at a time, where there are more than twice as many.
const PARTICLES_AT_A_TIME: usize = 256;

/// How the particles go on in a frame of `dt` seconds: all move, smoke drifting on the `wind` (units a second),
/// and those in `view` are drawn.
struct Drift {
    now: f32,
    dt: f32,
    wind: Vec2,
    view: Option<(Vec2, Vec2)>,
}

impl Drift {
    /// Moves the `particles` and adds the pictures of those in view, in their order, to the additive ones and to the
    /// smoke. (Each particle by itself: many on every core, put back together in their order.)
    fn carry(&self, particles: &mut [Particle], additive: &mut Vec<SpriteInstance>, smoke: &mut Vec<SpriteInstance>) {
        if particles.len() <= PARTICLES_AT_A_TIME * 2 {
            return self.carry_some(particles, additive, smoke);
        }
        let crew = ta_crew::crew();
        let parts = crew.parts_mut(particles, PARTICLES_AT_A_TIME, |_, some| {
            let (mut additive, mut smoke) = (Vec::with_capacity(some.len()), Vec::with_capacity(some.len()));
            self.carry_some(some, &mut additive, &mut smoke);
            (additive, smoke)
        });
        let (some_additive, some_smoke) = parts.into_iter().unzip();
        crew.gather(some_additive, additive);
        crew.gather(some_smoke, smoke);
    }

    fn carry_some(&self, particles: &mut [Particle], additive: &mut Vec<SpriteInstance>, smoke: &mut Vec<SpriteInstance>) {
        let &Drift { now, dt, wind, view } = self;
        for p in particles {
            let age = now - p.start;
            if age < 0.0 {
                continue;
            }
            p.pos += p.vel * dt;
            if !p.additive {
                p.pos.x += wind.x * dt;
                p.pos.z += wind.y * dt;
                p.vel *= 1.0 - (0.6 * dt).min(0.5);
            }
            p.vel.y -= p.gravity * dt;
            if let Some((lo, hi)) = view {
                let m = p.size1 + p.pos.y.max(0.0);
                if p.pos.x < lo.x - m || p.pos.x > hi.x + m || p.pos.z < lo.y - m || p.pos.z > hi.y + m {
                    continue;
                }
            }
            let t = (age / p.life).clamp(0.0, 1.0);
            let size = p.size0 + (p.size1 - p.size0) * t;
            let fade = if p.additive { 1.0 - t } else { (t * 6.0).min(1.0) * (1.0 - t).powf(1.4) };
            let inst = SpriteInstance::new(p.pos.to_array(), p.sprite)
                .scale(size / 64.0)
                .alpha(p.alpha * fade)
                .tint(p.tint)
                .brightness(p.brightness)
                .rotation(p.rotation + age * 0.3);
            if p.additive {
                additive.push(inst);
            } else {
                smoke.push(inst);
            }
        }
    }
}

#[path = "effects_ambient.rs"]
mod ambient;
#[path = "effects_anchor.rs"]
pub(crate) mod anchor;
#[path = "effects_anims.rs"]
mod anims;
pub use ambient::{Weather, WeatherState};
#[path = "effects_fireworks.rs"]
mod fireworks;
#[path = "effects_nano.rs"]
mod nano;
#[path = "effects_damage.rs"]
mod damage;
#[path = "effects_gone.rs"]
mod gone;
#[path = "effects_impacts.rs"]
mod impacts;
#[path = "effects_letters.rs"]
mod letters;
#[path = "effects_mods.rs"]
mod mods;
#[path = "effects_particles.rs"]
mod particles;
#[path = "effects_remains.rs"]
mod remains;
#[path = "effects_teleport.rs"]
mod teleport;
pub(crate) use gone::Goes;
pub use remains::Death;

use particles::{BURST_MARGIN, Blast, Strike};

/// A sound an effect wants played: TA's `name` where it is, at `volume`; or, of a unit (`unit`:
/// its type and the key: a wreck crashing, sinking, a building coming down), that unit's own
/// sound for it where its sound category gives one, `name` where it gives none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectSound {
    pub name: &'static str,
    pub pos: Vec3,
    pub volume: f32,
    pub unit: Option<(usize, ta_audio::SoundEvent)>,
}

impl From<(&'static str, Vec3, f32)> for EffectSound {
    fn from((name, pos, volume): (&'static str, Vec3, f32)) -> Self {
        EffectSound { name, pos, volume, unit: None }
    }
}

impl EffectSound {
    /// A unit's own sound for `event` (its type `type_id`'s), `name` without one.
    pub fn of_unit(type_id: usize, event: ta_audio::SoundEvent, name: &'static str, pos: Vec3, volume: f32) -> Self {
        EffectSound { name, pos, volume, unit: Some((type_id, event)) }
    }
}

pub struct Effects {
    /// TA's explosion animations (`effects_anims.rs`): each one's frames, and what it looks like.
    anims: Vec<Vec<SpriteId>>,
    anim_looks: Vec<AnimLook>,
    /// TA's own blasts Reborn's effects use ("fx/explode3"...), where they are TA's size.
    generic_blasts: HashMap<String, usize>,
    /// Per weapon: (land, water, lava) animation indices.
    weapon_anims: Vec<[Option<usize>; 3]>,
    /// Each weapon's model in flight (missiles, rockets and torpedoes have two or three pieces:
    /// the body, its flare or propeller).
    weapon_models: Vec<Option<WeaponModel>>,
    /// What mods give their weapons and units to play (`effects_mods.rs`).
    mods: mods::ModFx,
    /// Each projectile's velocity a tick ago and now, and the tick of now: its model turns
    /// between them as it is drawn between those ticks (a missile turning over after its climb
    /// turned in steps of 6°, two frames each).
    flight_dirs: HashMap<u32, (u64, Vec3, Vec3)>,
    /// Where each D-gun ball running along the ground last burned its trail ([`dgun_trail`]).
    dgun_trails: HashMap<u32, Vec3>,
    /// How much of each shot in flight the viewer sees (1: in sight), and when that was told: one
    /// gone into the fog of war fades out ([`shot_shown`]).
    shots_shown: rustc_hash::FxHashMap<u32, (f32, f32)>,
    glow: SpriteId,
    /// A snowflake: a small soft white mote.
    flake: SpriteId,
    /// A square (`SpriteInstance::solid`), one world unit a side at scale 1: the nanolathe's.
    square: SpriteId,
    /// Puffs of smoke: billows of four shapes (see `billow_pixels`), one picked for each.
    smoke: [SpriteId; 4],
    /// The map's geothermal vents, which steam.
    vents: crate::steam::Vents,
    /// The perspective camera draws the battle (its effects in 3D: fireballs and spray in place
    /// of TA's painted blasts and splashes); the classic camera keeps TA's.
    pub modern: bool,
    /// Hits throw their sparks on along the way the shot flew, from where they struck
    /// (`effects_particles.rs`, `Strike`): the GRAPHICS page's DIRECTIONAL IMPACTS. Off,
    /// every blast sprays its sparks every way, as before.
    pub directional_impacts: bool,
    active: Vec<Anim>,
    /// What stood on the land and went to pieces this moment: when, and how many (`effects_gone.rs`).
    gone: (f32, u32),
    particles: Vec<Particle>,
    /// Blasts of projectiles that met what they hit partway through a tick, each with the
    /// moment (game seconds) the projectile drawn gets there: they go off then (with how the shot
    /// struck, where known: a mod's hit effect plays back along its way, the sparks on along it).
    due_blasts: Vec<(f32, SimEvent, Strike)>,
    trail_timer: HashMap<u32, f32>,
    rng: u32,
    pub additive: Vec<SpriteInstance>,
    pub smoke_sprites: Vec<SpriteInstance>,
    pub beams: Vec<BeamInstance>,
    /// This frame's lightning bolts (by projectile id) and how each is drawn among the others
    /// crowding it (see [`BoltLook`]).
    bolts: rustc_hash::FxHashMap<u32, BoltLook>,
    model_matrices: Vec<Vec<Mat4>>,
    model_ids: Vec<ModelId>,
    /// Each projectile model's player colour (its owner's).
    model_teams: Vec<u32>,
    /// Fog of war: only effects inside this player's sight are shown, and the blasts over what they
    /// have explored ([`how_shown`]; None = all).
    pub viewer: Option<u8>,
    /// How the event whose effects are being made shows itself ([`Effects::happened`]).
    shown_as: Shown,
    /// Ground rectangle in view (with a margin); particles outside it are not drawn.
    pub view: Option<(glam::Vec2, glam::Vec2)>,
    /// The perspective camera's eye (snowflakes passing close to it are kept to specks).
    pub eye: Option<Vec3>,
    /// How many pixels of the screen a world unit takes, where the camera looks.
    pub pixels: f32,
    /// Where the perspective camera looks, on the ground (the weather falls round it).
    pub focus: Option<glam::Vec2>,
    /// Effects quality from the settings.
    pub detail: Detail,
    /// Presentation only: soften luminous combat effects without hiding projectiles.
    pub reduced_flashes: bool,
    debris: Vec<Debris>,
    timed_lights: Vec<TimedLight>,
    /// This frame's dynamic lights, for `Renderer::set_lights`.
    pub lights: Vec<ta_render::PointLight>,
    timed_heat: Vec<TimedHeat>,
    /// This frame's heat haze sources (position, radius, strength), for
    /// `Renderer::add_heat_source`.
    pub heat: Vec<(Vec3, f32, f32)>,
    /// Sounds the effects want played: thunder, the dead's remains. The app hands them to the
    /// audio engine each frame.
    pub sounds: Vec<EffectSound>,
    scorch_sprite: SpriteId,
    /// The scorch marks explosions and burning wrecks leave on the ground; and over them the tread
    /// marks and footprints.
    pub scorches: Marks,
    pub tracks: Marks,
    burning: Vec<Burning>,
    /// Badly damaged units (see `effects_damage.rs`): when each next gives off flame or smoke;
    /// and where those burning in view are this frame (position, size, how hard: 0..1), for
    /// their firelight.
    damage_fx: rustc_hash::FxHashMap<ta_sim::UnitId, f32>,
    unit_fires: Vec<(Vec3, f32, f32)>,
    /// Burning trees (feature index): when they next give off embers and smoke.
    tree_fires: rustc_hash::FxHashMap<usize, f32>,
    /// Burning trees drawn in 3D (feature index, the middle of the crown): their flames go there.
    pub tree_flames: Vec<(usize, Vec3)>,
    /// Ripples running out over the water where shots splash down, and this frame's rings of
    /// them for the renderer (with the selection's, see `rings.rs`).
    ripples: Vec<impacts::Ripple>,
    pub rings: Vec<ta_render::RingInstance>,
    /// Shock fronts running out over the ground from big blasts (dust thrown up, an EMP's
    /// light), and this frame's of them for the renderer (`ta_render::shocks`).
    shocks: Vec<impacts::Shock>,
    pub shock_fronts: Vec<ta_render::ShockInstance>,
    /// Camera shake to apply this frame (world units) and its decay.
    pub shake: f32,
    /// Weather, wakes and tread marks.
    ambient: ambient::Ambient,
    /// This frame's wakes behind ships and hovercraft, for `Renderer::prepare_wakes`: their
    /// ways' points and the wakes over them.
    pub wake_points: Vec<ta_render::WakePoint>,
    pub wake_trails: Vec<ta_render::WakeTrail>,
    /// The nanolathes' squares in the air, and each unit type's nano emitter piece.
    nano: Vec<nano::Nano>,
    /// Where builders' nano streams land this frame (and how far they spread): each glows
    /// green on what it builds.
    nano_lights: Vec<(Vec3, f32)>,
    nano_pieces: HashMap<usize, Option<usize>>,
    /// This frame's GPU particle bursts (handed over by `submit_particles`).
    bursts: Vec<ParticleBurst>,
    /// Per weapon: some unit blows up with it when it dies (a bigger shower of sparks).
    death_weapons: Vec<bool>,
    /// The map's sea is lava (blasts in it throw up glowing rock, not spray).
    lava_world: bool,
    /// What is left of the dead: falling, sinking, collapsing, dying as its model's clip has it
    /// (`effects_remains.rs`).
    remains: Vec<remains::Remains>,
    /// Wrecks left in the pose their unit's death ended in, by feature: their pieces' matrices
    /// from where the wreck stands, facing its heading (see [`Effects::posed_wrecks`]).
    posed: rustc_hash::FxHashMap<usize, Vec<glam::Mat4>>,
    /// What posing the dying by their clips works in (`scene::clip_pose`).
    clip_scratch: crate::scene::ClipScratch,
    /// Big units' later blasts, due.
    pops: Vec<remains::Pop>,
    /// Fireworks for the New Year (`effects_fireworks.rs`): the shells in flight, when each rack
    /// (feature index) sends up its next, and a volley under way (round where, how far, until).
    shells: Vec<fireworks::Shell>,
    firework_due: rustc_hash::FxHashMap<usize, f32>,
    volley: Option<(Vec3, f32, f32)>,
    /// The shields' looks (`shields.rs`): their hits' ripples, their collapses and comings up.
    pub shields: crate::shields::ShieldFx,
    /// Recent shots and the way they fly (when, weapon, direction, target), the last 96 kept a
    /// moment with directional impacts on: a hit's blast whose spent shot is not found throws its
    /// sparks on along the way the firing nearest it flew.
    recent_shots: VecDeque<(f32, usize, Vec3, Vec3)>,
    /// Shots fired at the last tick, to set off from their muzzles as drawn by the frame that
    /// first shows them ([`Effects::set_off_shots`], `effects_anchor.rs`).
    fired: Vec<anchor::Fired>,
    /// Shots drawn from their muzzles as drawn, by projectile, until they are on their way.
    anchors: rustc_hash::FxHashMap<u32, anchor::Anchor>,
}

impl Effects {
    /// How hard it rains as the world is drawn this frame (0..1): the sky's rain, as much of it
    /// as the WEATHER setting shows (none with it off).
    pub fn rain_shown(&self) -> f32 {
        self.ambient.raining
    }

    /// The weather over the world as it is drawn: snow, embers, showers, dust, spores or glitter,
    /// or none (the cockpit's instruments say so).
    pub fn weather_kind(&self) -> Weather {
        self.ambient.weather
    }

    /// Forgets the battle's effects (the highlights go back in time): whatever burns, flies,
    /// smokes, glows or marks the ground now.
    pub fn clear_battle(&mut self) {
        self.active.clear();
        self.gone = (0.0, 0);
        self.particles.clear();
        self.shells.clear();
        self.firework_due.clear();
        self.volley = None;
        self.trail_timer.clear();
        self.flight_dirs.clear();
        self.dgun_trails.clear();
        self.shots_shown.clear();
        self.additive.clear();
        self.smoke_sprites.clear();
        self.beams.clear();
        self.debris.clear();
        self.timed_lights.clear();
        self.lights.clear();
        self.timed_heat.clear();
        self.heat.clear();
        self.sounds.clear();
        self.scorches.clear();
        self.tracks.clear();
        self.burning.clear();
        self.damage_fx.clear();
        self.unit_fires.clear();
        self.tree_fires.clear();
        self.ripples.clear();
        self.rings.clear();
        self.shocks.clear();
        self.shock_fronts.clear();
        self.shake = 0.0;
        self.nano.clear();
        self.bursts.clear();
        self.ambient.clear_marks();
        self.wake_points.clear();
        self.wake_trails.clear();
        self.remains.clear();
        // (The wrecks lying as their deaths left them: a battle sought back or on has others.)
        self.posed.clear();
        self.pops.clear();
        self.due_blasts.clear();
        self.mods.clear();
        self.shields.clear();
        self.fired.clear();
        self.anchors.clear();
    }
}

/// Where an event happens, for line-of-sight filtering.
fn event_position(e: &SimEvent, sim: &Sim) -> Option<ta_sim::FxVec3> {
    match e {
        SimEvent::Explosion { pos, .. }
        | SimEvent::UnitExploded { pos, .. }
        | SimEvent::WeaponFired { pos, .. }
        | SimEvent::Sfx { pos, .. }
        | SimEvent::PieceExplode { pos, .. }
        | SimEvent::UnitDestroyed { pos, .. }
        | SimEvent::FeatureDestroyed { pos, .. }
        | SimEvent::Intercepted { pos, .. } => Some(*pos),
        SimEvent::NanoSpray { builder, .. } => sim.unit(*builder).map(|u| u.pos),
        _ => None,
    }
}

/// How an event shows itself to the viewer (see [`how_shown`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// In their sight, or without a place.
    InSight,
    /// Out of it, and theirs to see all the same ([`ours`]).
    Ours,
    /// A blast out of their sight, over ground they have explored: as in TA, it is seen going off,
    /// in the fog of war's black and white (the shaders': `fog_on_light` in common.wgsl), but not
    /// what it has done there.
    InFog,
    Not,
}

/// How `e` shows itself to `viewer` (none: everything is seen).
pub(crate) fn how_shown(e: &SimEvent, sim: &Sim, viewer: Option<u8>) -> Shown {
    let (Some(player), Some(pos)) = (viewer, event_position(e, sim)) else { return Shown::InSight };
    if sim.in_sight(player, pos) {
        Shown::InSight
    } else if ours(e, sim, player) {
        Shown::Ours
    } else if matches!(e, SimEvent::Explosion { .. } | SimEvent::UnitExploded { .. } | SimEvent::Intercepted { .. } | SimEvent::FeatureDestroyed { shot: true, .. }) && sim.explored(player, pos) {
        Shown::InFog
    } else {
        Shown::Not
    }
}

/// Whether an event out of `player`'s sight is theirs to see anyway: the blast of a missile of
/// their side's that a defence could shoot at, or of its interceptor, and an interception either
/// side of which was theirs (see `nuclear::strategic`).
fn ours(e: &SimEvent, sim: &Sim, player: u8) -> bool {
    match *e {
        SimEvent::Explosion { weapon, player: Some(owner), .. } => crate::game::nuclear::strategic(&sim.weapon_types.types[weapon]) && sim.allied(player, owner),
        SimEvent::Intercepted { defender, attacker, .. } => sim.allied(player, defender) || sim.allied(player, attacker),
        _ => false,
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise (0..1, a lump a unit across), each `shape` its own.
fn value_noise(shape: u32, x: f32, y: f32) -> f32 {
    let hash = |x: i32, y: i32| {
        let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ shape.wrapping_mul(0xCB1A_B31F);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5BD1_E995);
        h ^= h >> 15;
        (h & 0xFFFF) as f32 / 65535.0
    };
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
    let b = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
    a + (b - a) * sy
}

/// The mark a blast burns into the ground, `size` texels square: charred in the middle, its soot
/// thrown outwards in streaks of every length, patchy where the ground kept it off, and nothing at
/// the square's border.
fn scorch_pixels(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let d = (u * u + v * v).sqrt();
            // (Which way from the middle: noise along a circle, whole all the way round.)
            let (c, s) = (u / d.max(1e-3), v / d.max(1e-3));
            let streaks = value_noise(11, c * 2.6 + 9.0, s * 2.6 + 9.0) * 0.55 + value_noise(12, c * 7.0 + 19.0, s * 7.0 + 19.0) * 0.45;
            let (mut n, mut amplitude, mut frequency) = (0.0, 0.5, 3.2);
            for octave in 0..4 {
                n += value_noise(13 + octave, u * frequency + 17.0, v * frequency + 31.0) * amplitude;
                amplitude *= 0.5;
                frequency *= 2.0;
            }
            let n = n / 0.9375;
            // How far this way the soot went, and how much of it lies here.
            let reach = 0.42 + 0.62 * streaks;
            let char = 1.0 - smooth(0.12, 0.62, d + (n - 0.5) * 0.35);
            let soot = (1.0 - smooth(0.25, reach, d + (n - 0.5) * 0.22)) * (0.45 + 0.75 * n);
            let a = char.max(soot * 0.8) * (1.0 - smooth(0.82, 1.0, d));
            let tone = 0.05 + n * 0.06;
            out.extend_from_slice(&[(tone * 255.0) as u8, (tone * 0.9 * 255.0) as u8, (tone * 0.8 * 255.0) as u8, (a.clamp(0.0, 1.0) * 0.85 * 255.0) as u8]);
        }
    }
    out
}

/// The four shapes of a puff of smoke, in `atlas`; none when it is full.
pub(crate) fn smoke_shapes(atlas: &mut ta_render::sprites::SpriteAtlas) -> Option<[SpriteId; 4]> {
    let mut shape = |n: u32| atlas.add_rgba(64, 64, &billow_pixels(64, n), 31.5, 31.5);
    Some([shape(0)?, shape(1)?, shape(2)?, shape(3)?])
}

/// A puff of smoke `size` texels square, of shape `shape` (each its own lumps): a billow of
/// fractal noise, denser inside and soft-edged, shading itself (its dense heart darker, its
/// thin fringes lighter, as lit smoke is), and nothing at the square's border.
fn billow_pixels(size: u32, shape: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let d = (u * u + v * v).sqrt();
            let (mut n, mut amplitude, mut frequency) = (0.0, 0.5, 2.4);
            for octave in 0..4 {
                n += value_noise(shape, u * frequency + 17.0 + octave as f32 * 5.3, v * frequency + 31.0) * amplitude;
                amplitude *= 0.5;
                frequency *= 2.0;
            }
            let n = n / 0.9375;
            let edge = 1.0 - smooth(0.25, 0.95, d + (n - 0.5) * 0.6);
            let density = (edge * (0.3 + 1.0 * n) * (1.0 - smooth(0.85, 1.0, d))).clamp(0.0, 1.0);
            let shade = 1.12 - 0.4 * density;
            let c = |k: f32| ((k * shade).clamp(0.0, 1.0) * 255.0) as u8;
            out.extend_from_slice(&[c(0.62), c(0.6), c(0.58), (density.powf(1.2) * 0.95 * 255.0) as u8]);
        }
    }
    out
}

fn radial(size: u32, f: impl Fn(f32) -> [f32; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = (((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt() / c).min(1.0);
            let [r, g, b, a] = f(d);
            out.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, (a * 255.0) as u8]);
        }
    }
    out
}

impl Effects {
    pub fn new(vfs: &Vfs, renderer: &mut Renderer, sim: &Sim) -> Effects {
        let palette = &sim.data.palette;
        let atlas = &mut renderer.sprites.atlas;
        let glow = atlas
            .add_rgba(64, 64, &radial(64, |d| {
                let a = (1.0 - d).powf(2.2);
                [1.0, 1.0, 1.0, a]
            }), 31.5, 31.5)
            .expect("atlas");
        let smoke = smoke_shapes(atlas).expect("atlas");
        let flake = atlas.add_rgba(16, 16, &radial(16, |d| [1.0, 1.0, 1.0, (1.0 - d * d).max(0.0).powi(2)]), 7.5, 7.5).expect("atlas");
        let square = atlas.add_rgba(1, 1, &[255; 4], 0.5, 0.5).expect("atlas");
        let scorch_middle = (SCORCH_TEXELS as f32 - 1.0) / 2.0;
        let scorch_sprite = atlas.add_rgba(SCORCH_TEXELS, SCORCH_TEXELS, &scorch_pixels(SCORCH_TEXELS), scorch_middle, scorch_middle).expect("atlas");

        let track_sprite = atlas.add_rgba(32, 16, &ambient::track_pixels(32, 16), 15.5, 7.5).expect("atlas");
        // The soles' prints: one picture for each of a few proportions (a Flea's near-square foot,
        // a Thud's long one), a rectangle's and a round sole's (an oval), each foot drawn with the
        // nearest of its kind.
        let foot_sprites: Vec<(f32, bool, SpriteId)> = [false, true]
            .into_iter()
            .flat_map(|round| ambient::FOOT_SHAPES.iter().map(move |&shape| (shape, round)))
            .map(|(shape, round)| {
                let (w, h) = ambient::foot_size(shape);
                (shape, round, atlas.add_rgba(w, h, &ambient::foot_pixels(w, h, round), (w as f32 - 1.0) * 0.5, (h as f32 - 1.0) * 0.5).expect("atlas"))
            })
            .collect();

        // Explosion animations: the weapons', and TA's own blasts for units dying without an
        // explosion weapon, their pieces and their wrecks.
        let anims::Explosions { anims, looks: anim_looks, weapon_anims, weapon_fire_trail, generic: generic_blasts } = anims::load(vfs, atlas, palette, sim);
        let mods = mods::ModFx::new(sim, &weapon_fire_trail);

        let weapon_models = sim
            .weapon_types
            .types
            .iter()
            .map(|w| {
                if w.def.model.is_empty() || !matches!(w.def.render_type, RenderType::Model | RenderType::Bomb) {
                    return None;
                }
                let models = renderer.models.as_mut()?;
                let name = w.def.model.to_ascii_lowercase();
                let m = ta_formats::model3do::Model3do::parse(&vfs.read_opt(&format!("objects3d/{name}.3do"))?).ok()?;
                let id = crate::scene::add_model(models, &|p| vfs.read_opt(p), &name, &m, palette);
                // (Its paint read now, a model with a surface of its own: the battle's first shots
                // painted, not drawn in their colour on average while it is read.)
                models.want_paint(id);
                // (The root at the projectile's place; the rest where they sit on it. Then the
                // body's middle on the flight's line, see `WeaponModel`.)
                let info = models.library.info(id);
                let rest = info.rest_pose();
                let names: Vec<&str> = info.pieces.iter().map(|p| p.name.as_str()).collect();
                let root = rest.first().copied().unwrap_or(Mat4::IDENTITY).inverse();
                Some(WeaponModel::new(id, rest.iter().map(|m| root * *m).collect(), &names, models.library.corners(id), w.def.smoke_trail))
            })
            .collect();
        let death_weapons = sim
            .weapon_types
            .types
            .iter()
            .map(|w| sim.types.types.iter().any(|t| t.def.explode_as == w.name || t.def.self_destruct_as == w.name))
            .collect();
        Effects {
            anims,
            anim_looks,
            generic_blasts,
            weapon_anims,
            weapon_models,
            mods,
            flight_dirs: HashMap::new(),
            dgun_trails: HashMap::new(),
            shots_shown: Default::default(),
            glow,
            flake,
            square,
            smoke,
            vents: Default::default(),
            modern: false,
            directional_impacts: true,
            active: Vec::new(),
            gone: (0.0, 0),
            particles: Vec::new(),
            due_blasts: Vec::new(),
            trail_timer: HashMap::new(),
            rng: 0x1234_5678,
            additive: Vec::new(),
            smoke_sprites: Vec::new(),
            beams: Vec::new(),
            bolts: Default::default(),
            model_matrices: Vec::new(),
            model_ids: Vec::new(),
            model_teams: Vec::new(),
            viewer: None,
            shown_as: Shown::InSight,
            debris: Vec::new(),
            view: None,
            eye: None,
            pixels: 1.0,
            focus: None,
            detail: Detail::default(),
            timed_lights: Vec::new(),
            timed_heat: Vec::new(),
            heat: Vec::new(),
            lights: Vec::new(),
            scorch_sprite,
            scorches: Marks::new(SCORCH_LIFE, SCORCH_FADE, MAX_SCORCHES),
            tracks: Marks::new(ambient::TRACK_LIFE, ambient::TRACK_FADE, ambient::TRACKS_MAX),
            burning: Vec::new(),
            damage_fx: Default::default(),
            unit_fires: Vec::new(),
            tree_fires: Default::default(),
            tree_flames: Vec::new(),
            ripples: Vec::new(),
            rings: Vec::new(),
            shocks: Vec::new(),
            shock_fronts: Vec::new(),
            shake: 0.0,
            reduced_flashes: false,
            ambient: ambient::Ambient { track_sprite: Some(track_sprite), foot_sprites, ..Default::default() },
            wake_points: Vec::new(),
            wake_trails: Vec::new(),
            nano: Vec::new(),
            nano_lights: Vec::new(),
            nano_pieces: HashMap::new(),
            bursts: Vec::new(),
            death_weapons,
            lava_world: false,
            remains: Vec::new(),
            shields: Default::default(),
            recent_shots: VecDeque::new(),
            fired: Vec::new(),
            anchors: Default::default(),
            posed: Default::default(),
            clip_scratch: Default::default(),
            pops: Vec::new(),
            sounds: Vec::new(),
            shells: Vec::new(),
            firework_due: Default::default(),
            volley: None,
        }
    }

    /// The blackened trail a D-gun ball (shot `id`, drawn at `pos`) burns as it runs along the
    /// ground: a scorch mark every [`DGUN_TRAIL_STEP`], fading as a blast's does. Above the ground
    /// or over water it burns nothing, and starts afresh where it comes down again.
    fn dgun_burn(&mut self, sim: &Sim, id: u32, pos: Vec3, now: f32) {
        let ground = crate::scene::drawn_ground(&sim.world, pos.x, pos.z);
        if pos.y - ground > DGUN_TRAIL_HEIGHT || ground < sim.world.sea_level.to_f32() {
            self.dgun_trails.remove(&id);
            return;
        }
        let Some(&last) = self.dgun_trails.get(&id) else {
            self.dgun_trails.insert(id, pos);
            return;
        };
        let (marks, end) = dgun_trail(last, pos, DGUN_TRAIL_STEP);
        self.dgun_trails.insert(id, end);
        for m in marks {
            let rotation = self.rand() * std::f32::consts::TAU;
            let ground = crate::scene::drawn_ground(&sim.world, m.x, m.z);
            self.scorch(Vec3::new(m.x, ground, m.z), DGUN_TRAIL_SIZE, rotation, now);
        }
    }

    /// A scorch mark `size` across burnt into the ground at `at`, turned by `rotation` (none by a blast
    /// in the fog of war: the ground there is as it was last seen).
    fn scorch(&mut self, at: Vec3, size: f32, rotation: f32, now: f32) {
        if self.shown_as == Shown::InFog {
            return;
        }
        let picture = SpriteInstance::new([at.x, at.y + 0.15, at.z], self.scorch_sprite).scale(size / SCORCH_TEXELS as f32).rotation(rotation);
        self.scorches.add(Mark { picture, born: now });
    }

    /// How much of the shot `id` the viewer sees this frame, 0 to 1 (see `shots_shown`).
    fn shown(&self, id: u32) -> f32 {
        self.shots_shown.get(&id).map_or(0.0, |&(shown, _)| shown)
    }

    fn rand(&mut self) -> f32 {
        // xorshift32: visual randomness only, never used by the simulation.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Keeps a shrinking share of new particles as the pool fills, so huge battles degrade
    /// gracefully instead of stalling the frame.
    fn emit(&mut self, p: Particle) {
        let n = self.particles.len();
        let (soft, max) = ((PARTICLES_SOFT as f32 * self.detail.budget) as usize, (PARTICLES_MAX as f32 * self.detail.budget) as usize);
        if n >= soft {
            if n >= max {
                return;
            }
            let keep = (max - n) as f32 / (max - soft).max(1) as f32;
            if self.rand() > keep {
                return;
            }
        }
        self.particles.push(p);
    }

    fn rand_dir(&mut self) -> Vec3 {
        Vec3::new(self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn puff(&mut self, pos: Vec3, vel: Vec3, now: f32, life: f32, size0: f32, size1: f32, alpha: f32) {
        self.puff_tinted(pos, vel, now, life, size0, size1, alpha, [1.0; 3]);
    }

    /// Smoke of burning fuel and wrecks: dark, brown-black.
    #[allow(clippy::too_many_arguments)]
    fn dark_puff(&mut self, pos: Vec3, vel: Vec3, now: f32, life: f32, size0: f32, size1: f32, alpha: f32) {
        self.puff_tinted(pos, vel, now, life, size0, size1, alpha, DARK_SMOKE);
    }

    /// One of the smoke puff's shapes, at random.
    fn smoke_puff(&mut self) -> SpriteId {
        self.smoke[((self.rand() * 4.0) as usize).min(3)]
    }

    /// TA's explosion animation `anim` at `pos`, or with the perspective camera, in place of a
    /// fiery one, a fireball as big and as long-lived (`fireball_bursts`): magnified, TA's
    /// low-resolution painting showed its pixels.
    fn blast_anim(&mut self, anim: usize, pos: Vec3, fps: f32, scale: f32, brightness: f32, now: f32) {
        let look = self.anim_looks[anim];
        if self.modern && look.fire {
            let life = self.anims[anim].len() as f32 / fps;
            self.fireball(pos, look.radius * scale, life);
            return;
        }
        self.active.push(Anim { frames: anim, start: now, pos, fps, scale, brightness });
    }

    #[allow(clippy::too_many_arguments)]
    fn puff_tinted(&mut self, pos: Vec3, vel: Vec3, now: f32, life: f32, size0: f32, size1: f32, alpha: f32, tint: [f32; 3]) {
        let rotation = self.rand() * std::f32::consts::TAU;
        let sprite = self.smoke_puff();
        self.emit(Particle {
            sprite,
            pos,
            vel,
            start: now,
            life,
            size0,
            size1,
            alpha,
            additive: false,
            gravity: 0.0,
            tint,
            brightness: 1.0,
            rotation,
        });
    }

    /// Bubbles let out at `p` under the sea (at `sea`): they break the surface above it a moment
    /// later as a little froth. (What lies under the water is seen through it, which sprites are
    /// not: drawn on their way up they hung over the water as grey smudges.)
    fn bubbles(&mut self, p: Vec3, sea: f32, now: f32) {
        let depth = sea - p.y;
        if depth < -8.0 {
            return;
        }
        let rise = (depth.max(0.0) / 40.0).min(2.5);
        for k in 0..2 {
            if k == 1 && self.rand() < 0.5 {
                break;
            }
            let off = Vec3::new(self.rand() - 0.5, 0.0, self.rand() - 0.5) * 8.0;
            let size = 2.0 + self.rand() * 2.0;
            let rotation = self.rand() * std::f32::consts::TAU;
            let (start, life) = (now + rise + self.rand() * 0.3, 0.8 + self.rand() * 0.5);
            let sprite = self.smoke_puff();
            self.emit(Particle {
                sprite,
                pos: Vec3::new(p.x, sea + 0.6, p.z) + off,
                vel: Vec3::ZERO,
                start,
                life,
                size0: size,
                size1: size * 3.0,
                alpha: 0.2,
                additive: false,
                gravity: 0.0,
                tint: [1.9, 1.95, 2.0],
                brightness: 1.0,
                rotation,
            });
        }
    }

    fn light(&mut self, pos: Vec3, now: f32, life: f32, radius: f32, color: [f32; 3]) {
        // (A blast's in the fog of war is as grey as the blast is.)
        let color = if matches!(self.shown_as, Shown::InFog | Shown::Ours) { ta_render::drained(color) } else { color };
        self.timed_lights.push(TimedLight { pos, color, radius, start: now, life });
    }

    fn heat(&mut self, pos: Vec3, now: f32, life: f32, radius: f32, strength: f32) {
        if self.timed_heat.len() < 256 {
            self.timed_heat.push(TimedHeat { pos, radius, strength, start: now, life });
        }
    }

    fn flash(&mut self, pos: Vec3, now: f32, life: f32, size: f32, tint: [f32; 3], brightness: f32) {
        self.flash_moving(pos, Vec3::ZERO, now, life, size, tint, brightness);
    }

    /// [`Effects::flash`], going at `vel` (world units a second): a muzzle's, riding along with its
    /// unit.
    #[allow(clippy::too_many_arguments)]
    fn flash_moving(&mut self, pos: Vec3, vel: Vec3, now: f32, life: f32, size: f32, tint: [f32; 3], brightness: f32) {
        if self.reduced_flashes { return; }
        self.particles.push(Particle {
            sprite: self.glow,
            pos,
            vel,
            start: now,
            life,
            size0: size,
            size1: size * 1.4,
            alpha: 1.0,
            additive: true,
            gravity: 0.0,
            tint,
            brightness,
            rotation: 0.0,
        });
    }

    /// Throws a piece of a dying unit's model (`model` is the unit's render model).
    pub fn spawn_debris(&mut self, model: Option<ModelId>, team: u32, surface: Option<std::sync::Arc<crate::scene::PieceSurface>>, sim: &Sim, e: &SimEvent, now: f32) {
        let SimEvent::PieceExplode { model_piece, pos, heading, flags, .. } = *e else { return };
        if self.viewer.is_some_and(|p| !sim.in_sight(p, pos)) {
            return;
        }
        let p = Vec3::from_array(pos.to_f32());
        // A small blast graphic for every exploding piece (all of it for BITMAPONLY).
        let key = if flags & 0x1F00 != 0 { "fx/explode3" } else { "fx/explode2" };
        if let Some(&a) = self.generic_blasts.get(key) {
            self.blast_anim(a, p, 24.0, 0.6, 1.0, now);
        }
        let Some(model) = model else { return };
        let Some(surface) = surface else { return };
        if flags & BITMAPONLY != 0 {
            return;
        }
        let n = self.debris.len();
        let (soft, max) = ((DEBRIS_SOFT as f32 * self.detail.budget) as usize, (DEBRIS_MAX as f32 * self.detail.budget) as usize);
        if n >= soft && (n >= max || self.rand() > (max - n) as f32 / (max - soft).max(1) as f32) {
            return;
        }
        let out = self.rand_dir();
        let speed = 50.0 + self.rand() * 90.0;
        let mut vel = Vec3::new(out.x * speed, 110.0 + self.rand() * 160.0, out.z * speed);
        let axis = self.rand_dir().normalize_or(Vec3::X);
        let mut spin = 3.0 + self.rand() * 9.0;
        let level = sim.world.sea_level.to_f32();
        let under = (level > 0.0 && p.y < level - DEBRIS_UNDER).then_some(level);
        if under.is_some() {
            vel *= Vec3::new(0.4, 0.12, 0.4);
            spin *= 0.25;
        }
        self.debris.push(Debris {
            model,
            piece: model_piece,
            matrix: Mat4::ZERO,
            surface,
            pos: p,
            vel,
            heading: heading as f32 * std::f32::consts::TAU / 65536.0,
            axis,
            spin,
            angle: 0.0,
            start: now,
            flags,
            landed: None,
            trail: 0.0,
            team,
            damage: DEBRIS_DAMAGE.0,
            under,
        });
    }

    /// This frame's point lights: fading timed lights, glowing projectiles and burning debris;
    /// and the heat haze over blasts and burning wrecks.
    fn collect_lights(&mut self, sim: &Sim, now: f32, alpha: f32) {
        self.heat.clear();
        self.timed_heat.retain(|h| now - h.start < h.life);
        for h in &self.timed_heat {
            let t = ((now - h.start) / h.life).clamp(0.0, 1.0);
            self.heat.push((h.pos, h.radius * (0.7 + 0.5 * t), h.strength * (1.0 - t)));
        }
        for b in &self.burning {
            let age = now - b.start;
            if age < b.fire {
                let fade = 1.0 - age / b.fire;
                self.heat.push((b.pos, if b.big { 70.0 } else { 42.0 }, fade * if b.big { 0.45 } else { 0.3 }));
            }
        }
        for &(p, size, k) in &self.unit_fires {
            self.heat.push((p, (size * 1.6).clamp(24.0, 90.0), 0.28 * k));
        }
        self.lights.clear();
        self.timed_lights.retain(|l| now - l.start < l.life);
        for l in &self.timed_lights {
            let t = ((now - l.start) / l.life).clamp(0.0, 1.0);
            let fade = (1.0 - t) * (1.0 - t);
            self.lights.push(ta_render::PointLight::new(l.pos.to_array(), l.color.map(|c| c * fade), l.radius));
        }
        for p in in_flight(sim, alpha) {
            let shown = self.shown(p.id);
            if shown <= 0.0 {
                continue;
            }
            let w = &sim.weapon_types.types[p.weapon];
            let (heat, lights) = (self.heat.len(), self.lights.len());
            let pos = Vec3::from_array(p.prev_pos.to_f32()).lerp(Vec3::from_array(p.pos.to_f32()), alpha) + self.shift(p.id, now);
            // (The air shimmers over the hottest of them.)
            match w.def.render_type {
                RenderType::Disintegrator => self.heat.push((pos, 60.0, 0.5)),
                RenderType::Flame => self.heat.push((pos, 30.0, 0.35)),
                RenderType::Model if w.def.smoke_trail => self.heat.push((pos - Vec3::from_array(p.vel.to_f32()).normalize_or(Vec3::Z) * 10.0, 18.0, 0.25)),
                _ => {}
            }
            let (color, radius) = match w.def.render_type {
                RenderType::Laser | RenderType::Lightning => {
                    // (A bolt in a crowd lights the ground as faintly as it is drawn, and not in
                    // the strokes it does not show in.)
                    let k = self.bolts.get(&p.id).map_or(1.0, |b| if b.shown { b.glow } else { 0.0 });
                    if k <= 0.0 {
                        continue;
                    }
                    // (A beam a mod draws thinner than Reborn's own for its damage lights less, a
                    // thicker one more: its `thickness`.)
                    let shape = LaserShape::of(w);
                    let shine = w.def.look.thickness.map_or(1.0, |t| (t * 0.5 / shape.width).clamp(0.25, 1.5));
                    let c = weapon_color(w, sim).map(|c| c * k * shine);
                    // The beam lights the ground along its length, not just at its head.
                    let vel = Vec3::from_array(p.vel.to_f32());
                    let len = shape.length.min(travelled(p, alpha));
                    let middle = pos - vel.normalize_or(Vec3::Z) * len * 0.55;
                    let reach = (1.0 + 0.6 * shape.heavy) * shine.sqrt();
                    self.lights.push(ta_render::PointLight::new(middle.to_array(), [c[0] * 1.1, c[1] * 1.1, c[2] * 1.1], 70.0 * reach));
                    ([c[0] * 1.8, c[1] * 1.8, c[2] * 1.8], 60.0 * reach)
                }
                RenderType::Disintegrator => ([6.0, 3.2, 1.2], 140.0),
                RenderType::Flame => ([3.0, 1.4, 0.4], 70.0),
                RenderType::Shell | RenderType::Point => ([1.6, 1.0, 0.45], 40.0 * shell_size(w).powf(0.7)),
                RenderType::Model if w.def.smoke_trail => ([2.0, 1.2, 0.5], 50.0),
                _ => ([0.0; 3], 0.0),
            };
            if radius > 0.0 {
                self.lights.push(ta_render::PointLight::new(pos.to_array(), color, radius));
            }
            if shown < 1.0 {
                self.heat[heat..].iter_mut().for_each(|h| h.2 *= shown);
                self.lights[lights..].iter_mut().for_each(|l| l.color = l.color.map(|c| c * shown));
            }
        }
        // Burning units: their firelight, flickering.
        for &(p, size, k) in &self.unit_fires {
            let flicker = 0.7 + 0.3 * ((now * 15.0 + p.x * 0.37 + p.z * 0.11).sin() * 0.5 + 0.5);
            let i = k * flicker;
            self.lights.push(ta_render::PointLight::new((p + Vec3::Y * 8.0).to_array(), [1.7 * i, 0.72 * i, 0.2 * i], (50.0 + size * 2.0).min(150.0)));
        }
        for b in &self.burning {
            let age = now - b.start;
            if age < b.fire {
                let fade = 1.0 - age / b.fire;
                let flicker = 0.7 + 0.3 * ((now * 17.0 + b.start * 13.0).sin() * 0.5 + 0.5);
                let k = fade * flicker * if b.big { 1.6 } else { 1.0 };
                self.lights.push(ta_render::PointLight::new((b.pos + Vec3::Y * 12.0).to_array(), [1.9 * k, 0.8 * k, 0.2 * k], if b.big { 150.0 } else { 90.0 }));
            }
        }
        // Nano streams glow green on what they build.
        for &(spot, radius) in &self.nano_lights {
            let flicker = 0.85 + 0.15 * ((now * 11.0 + spot.x * 0.1).sin() * 0.5 + 0.5);
            self.lights.push(ta_render::PointLight::new((spot + Vec3::Y * 10.0).to_array(), [0.35 * flicker, 1.5 * flicker, 0.55 * flicker], 50.0 + radius * 1.5).without_shadows());
        }
        for d in self.debris.iter().filter(|d| d.flags & FIRE != 0 && d.landed.is_none()) {
            let flicker = 0.75 + 0.25 * ((now * 23.0 + d.start * 7.0).sin() * 0.5 + 0.5);
            self.lights.push(ta_render::PointLight::new(d.pos.to_array(), [2.5 * flicker, 1.0 * flicker, 0.25 * flicker], 50.0));
        }
        // Burning trees: firelight and shimmering air.
        for &i in sim.burning_features() {
            let Some(f) = sim.features.get(i).filter(|f| f.alive) else { continue };
            let p = self.tree_flame(i).map_or(Vec3::from_array(f.pos.to_f32()), |c| c - Vec3::Y * 24.0);
            if self.view.is_some_and(|(lo, hi)| p.x < lo.x - 96.0 || p.x > hi.x + 96.0 || p.z < lo.y - 96.0 || p.z > hi.y + 96.0) || !self.sees(sim, p) {
                continue;
            }
            let flicker = 0.7 + 0.3 * ((now * 15.0 + i as f32 * 1.7).sin() * 0.5 + 0.5);
            self.lights.push(ta_render::PointLight::new((p + Vec3::Y * 24.0).to_array(), [1.5 * flicker, 0.62 * flicker, 0.16 * flicker], 85.0));
            self.heat.push((p + Vec3::Y * 12.0, 30.0, 0.3));
        }
        self.remains_lights(now);
    }

    /// A nuclear detonation: blinding flash, ground shockwave, rising fireball and a
    /// mushroom cloud of smoke, plus camera shake.
    fn nuclear_blast(&mut self, p: Vec3, radius: f32, sea: f32, now: f32) {
        // Light: a hard pulse over the whole area, then a long orange afterglow. (Bright, but
        // short of white: the fireball and the shockwave have to read through it.)
        self.light(p + Vec3::Y * 120.0, now, 1.0, (radius * 3.5).min(1800.0), [7.0, 5.2, 3.6]);
        self.light(p + Vec3::Y * 160.0, now + 0.3, 7.0, (radius * 2.4).min(1300.0), [3.2, 1.3, 0.35]);
        self.heat(p, now, 9.0, (radius * 1.4).min(700.0), 1.0);
        // A white-hot core, brief.
        self.flash(p + Vec3::Y * 30.0, now, 0.3, radius * 0.8, [1.0, 0.9, 0.75], 3.0);
        // Its shockwaves, running out over the ground: the blast's, its light caught along it,
        // and the slower one of what it threw up behind it.
        let at = Vec3::new(p.x, sea, p.z);
        let seed = self.rand();
        self.shocks.push(impacts::Shock { pos: at, start: now, life: 1.8, reach: radius * 2.8, dust: 0.7, glow: [3.2, 2.3, 1.5], glow_fade: 3.0, air: 1.6, wander: 1.0, seed });
        let seed = self.rand();
        self.shocks.push(impacts::Shock { pos: at, start: now + 0.2, life: 2.6, reach: radius * 1.7, dust: 0.45, glow: [1.2, 0.8, 0.45], glow_fade: 4.0, air: 0.8, wander: 1.0, seed });
        let rotation = self.rand() * std::f32::consts::TAU;
        self.scorch(p, radius * 2.2, rotation, now);
        // Fireball: saturated orange-red billows rising into the stem.
        for i in 0..28 {
            let t = i as f32 / 28.0;
            let lateral = self.rand_dir() * radius * 0.3;
            let rise = Vec3::new(lateral.x * 0.12, 40.0 + t * 50.0, lateral.z * 0.12);
            let rotation = self.rand() * std::f32::consts::TAU;
            let heat = self.rand();
            let sprite = self.smoke_puff();
            self.emit(Particle {
                sprite,
                pos: p + Vec3::new(lateral.x * 0.6, 12.0, lateral.z * 0.6),
                vel: rise,
                start: now + t * 0.5,
                life: 3.2,
                size0: radius * 0.35,
                size1: radius * 0.8,
                alpha: 0.95,
                additive: true,
                gravity: 0.0,
                tint: [1.0, 0.35 + heat * 0.25, 0.08],
                brightness: 1.7,
                rotation,
            });
        }
        // Dust wall racing out with the shockwave.
        for i in 0..48 {
            let a = i as f32 / 48.0 * std::f32::consts::TAU + self.rand() * 0.1;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let speed = radius * (0.9 + self.rand() * 0.3);
            let rotation = self.rand() * std::f32::consts::TAU;
            let sprite = self.smoke_puff();
            self.emit(Particle {
                sprite,
                pos: p + dir * radius * 0.15 + Vec3::Y * 10.0,
                vel: dir * speed + Vec3::Y * 8.0,
                start: now + 0.05,
                life: 2.6,
                size0: radius * 0.18,
                size1: radius * 0.55,
                alpha: 0.6,
                additive: false,
                gravity: 0.0,
                tint: [0.78, 0.68, 0.55],
                brightness: 1.0,
                rotation,
            });
        }
        // Mushroom cap: dark smoke billowing high above, lingering.
        for _ in 0..26 {
            let a = self.rand() * std::f32::consts::TAU;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let pos = p + Vec3::Y * radius * 0.9 + dir * radius * 0.35 * self.rand();
            let vel = dir * 18.0 + Vec3::Y * 12.0;
            let delay = 1.0 + self.rand() * 0.8;
            let life = 10.0 + self.rand() * 4.0;
            self.dark_puff(pos, vel, now + delay, life, radius * 0.35, radius * 0.9, 0.55);
        }
        self.shake = self.shake.max((radius / 12.0).min(40.0));
    }

    /// Scorch marks fade out; burning wrecks emit flames and embers, then a thinning smoke
    /// column.
    /// A wreck set burning: at most [`MOST_BURNING`] at once, the oldest giving way (and none by a
    /// blast in the fog of war, which shows no wrecks).
    fn burn(&mut self, b: Burning) {
        if self.shown_as == Shown::InFog {
            return;
        }
        if self.burning.len() >= MOST_BURNING {
            self.burning.remove(0);
        }
        self.burning.push(b);
    }

    fn update_aftermath(&mut self, sim: &Sim, now: f32) {
        self.update_ripples(now);
        self.update_shocks(now);
        self.scorches.fade(now);
        self.burning.retain(|b| now - b.start < b.smoulder);
        let mut puffs = Vec::new();
        for b in &mut self.burning {
            let age = now - b.start;
            if now < b.next_puff {
                continue;
            }
            let fire = age < b.fire;
            // Denser early, sparser as the wreck cools.
            b.next_puff = now + if fire { 0.12 } else { 0.25 + age / b.smoulder * 0.6 };
            puffs.push((b.pos, fire, b.big, age / b.smoulder));
        }
        // (Made only near the view: a wreck's smoke far off took particles from the battle in
        // sight. Its column builds up again as the camera comes to it.)
        let view = self.view;
        for (pos, fire, big, aged) in puffs {
            if view.is_some_and(|(lo, hi)| pos.x < lo.x - 300.0 || pos.x > hi.x + 300.0 || pos.z < lo.y - 300.0 || pos.z > hi.y + 300.0) {
                continue;
            }
            if self.sees(sim, pos) {
                self.wreck_fire_particles(pos, big, fire);
            }
            let jitter = Vec3::new(self.rand() * 10.0 - 5.0, 4.0, self.rand() * 10.0 - 5.0);
            if fire {
                let rotation = self.rand() * std::f32::consts::TAU;
                self.emit(Particle {
                    sprite: self.glow,
                    pos: pos + jitter,
                    vel: Vec3::new(0.0, 22.0, 0.0),
                    start: now,
                    life: 0.5,
                    size0: if big { 26.0 } else { 16.0 },
                    size1: 6.0,
                    alpha: 0.85,
                    additive: true,
                    gravity: 0.0,
                    tint: [1.0, 0.45, 0.12],
                    brightness: 2.6,
                    rotation,
                });
            }
            let thin = (1.0 - aged).clamp(0.2, 1.0);
            let (s0, s1) = if big { (22.0, 90.0) } else { (14.0, 55.0) };
            let drift = Vec3::new(self.rand() * 6.0 - 3.0, 26.0, self.rand() * 6.0 - 3.0);
            self.dark_puff(pos + jitter, drift, now, 3.5, s0, s1, 0.5 * thin);
        }
    }

    /// Where a burning tree drawn in 3D burns: the middle of its crown.
    fn tree_flame(&self, index: usize) -> Option<Vec3> {
        self.tree_flames.iter().find(|f| f.0 == index).map(|f| f.1)
    }

    /// Burning trees in view: embers and licks of flame rising from the crown, and smoke.
    fn update_tree_fires(&mut self, sim: &Sim, now: f32) {
        let fires: Vec<usize> = sim.burning_features().to_vec();
        self.tree_fires.retain(|i, _| fires.contains(i));
        let view = self.view;
        for i in fires {
            let Some(f) = sim.features.get(i).filter(|f| f.alive) else { continue };
            let def = &sim.data.features[f.def];
            let p = self.tree_flame(i).unwrap_or_else(|| Vec3::from_array(f.pos.to_f32()) + Vec3::Y * (def.height as f32 * 0.55).max(8.0));
            if view.is_some_and(|(lo, hi)| p.x < lo.x - 64.0 || p.x > hi.x + 64.0 || p.z < lo.y - 64.0 || p.z > hi.y + 64.0) || !self.sees(sim, p) {
                continue;
            }
            let next = self.tree_fires.entry(i).or_insert(now);
            if now < *next {
                continue;
            }
            *next = now + 0.15;
            // (As big as the crown: about as wide as the tree's footprint, at least a few cells.)
            let crown = (def.footprint_x.max(def.footprint_z) as f32 * 9.0).clamp(14.0, 40.0);
            self.tree_fire_particles(p, crown);
            let drift = Vec3::new(self.rand() * 8.0 - 4.0, 24.0, self.rand() * 8.0 - 4.0);
            self.dark_puff(p + Vec3::Y * crown * 0.6, drift, now, 3.5, crown * 0.8, crown * 3.0, 0.4);
        }
    }

    /// Integrates flying debris; trails smoke/fire and settles pieces on the ground.
    fn update_debris(&mut self, sim: &Sim, now: f32, dt: f32) {
        let mut debris = std::mem::take(&mut self.debris);
        debris.retain(|d| now - d.start < 6.0 && d.landed.is_none_or(|t| now - t < 2.5));
        // Share one terrain snapshot for the pass, without a global height-field lock for
        // every contact vertex in a large battle. Ascending pieces need no contact search.
        let ground = crate::scene::Ground::of(&sim.world);
        let sea_floor = sim.world.sea_level.to_f32() - 30.0;
        for d in &mut debris {
            d.damage = DEBRIS_DAMAGE.0 + (DEBRIS_DAMAGE.1 - DEBRIS_DAMAGE.0) * ((now - d.start) / 3.0).min(1.0);
            if d.landed.is_none() {
                d.fly(dt);
                // (Pieces from the air rest a little under the water; those under it already sink
                // to the bed.)
                let sea_floor = if d.under.is_some() { f32::MIN } else { sea_floor };
                let (clearance, contact) = if d.vel.y < 0.0 && !ground.clear_above(d.pos, d.surface.radius, sea_floor) {
                    debris_contact(&d.surface.points, d.transform(), |x, z| ground.climbed(x, z).max(sea_floor))
                } else {
                    (f32::INFINITY, Vec3::ZERO)
                };
                if clearance <= 0.0 {
                    d.pos.y -= clearance;
                    if d.flags & EXPLODE_ON_HIT != 0 || d.vel.y < -260.0 && d.flags & FIRE != 0 {
                        if let Some(&a) = self.generic_blasts.get("fx/explode2") {
                            self.blast_anim(a, contact, 22.0, 0.7, 2.2, now);
                        }
                        self.blast_particles(contact, 14.0, contact.y, false, Blast::Shell, Strike::default());
                        d.landed = Some(now - 2.0);
                    } else if d.vel.y > -90.0 {
                        d.landed = Some(now);
                    } else {
                        // Bounce with friction.
                        d.vel = Vec3::new(d.vel.x * 0.45, -d.vel.y * 0.3, d.vel.z * 0.45);
                        d.spin *= 0.5;
                    }
                }
                d.trail += dt;
            } else if let Some(t) = d.landed {
                // Rest, then sink into the ground.
                let k = ((now - t) - 1.6).max(0.0);
                d.pos.y -= k * 12.0 * dt;
            }
        }
        // Trails.
        for d in &mut debris {
            if d.landed.is_some() || d.trail < 0.05 {
                continue;
            }
            d.trail = 0.0;
            // (Nothing burns or smokes under water.)
            if d.under.is_some() {
                continue;
            }
            if d.flags & FIRE != 0 {
                self.debris_trail_particles(d.pos, d.vel);
                let rotation = self.rand() * std::f32::consts::TAU;
                self.emit(Particle {
                    sprite: self.glow,
                    pos: d.pos,
                    vel: Vec3::new(0.0, 8.0, 0.0),
                    start: now,
                    life: 0.35,
                    size0: 14.0,
                    size1: 6.0,
                    alpha: 0.9,
                    additive: true,
                    gravity: 0.0,
                    tint: [1.0, 0.5, 0.15],
                    brightness: 3.0,
                    rotation,
                });
            }
            if d.flags & (SMOKE | FIRE) != 0 {
                let dark = d.flags & FIRE != 0;
                let rotation = self.rand() * std::f32::consts::TAU;
                let sprite = self.smoke_puff();
                self.emit(Particle {
                    sprite,
                    pos: d.pos,
                    vel: Vec3::new(0.0, 10.0, 0.0),
                    start: now,
                    life: 1.3,
                    size0: 8.0,
                    size1: 26.0,
                    alpha: 0.5,
                    additive: false,
                    gravity: 0.0,
                    tint: if dark { [0.35, 0.33, 0.3] } else { [0.8, 0.8, 0.8] },
                    brightness: 1.0,
                    rotation,
                });
            }
        }
        for d in &mut debris {
            d.matrix = d.transform();
        }
        self.debris = debris;
    }

    /// The way a recent shot of `weapon` was flying where it hit `pos`, for a hit whose spent shot
    /// is not found: the firing whose target was nearest it. None where no recent firing of that
    /// weapon reached near `pos`.
    fn shot_direction(&self, weapon: usize, pos: Vec3, now: f32) -> Option<Vec3> {
        let mut best: Option<(f32, Vec3)> = None;
        for &(t, w, dir, target) in self.recent_shots.iter().rev() {
            if w != weapon || now - t > 1.5 {
                continue;
            }
            let d = target.distance(pos);
            if d < 300.0 && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, dir));
            }
        }
        best.map(|(_, dir)| dir)
    }

    /// Reacts to simulation events.
    pub fn on_event(&mut self, e: &SimEvent, sim: &Sim, now: f32) {
        // (The shields' hits, collapses and comings up: `shields.rs`.)
        self.shields.on_event(e, sim, now);
        // A projectile's blast goes off as the projectile drawn gets to where it hit: the world
        // is drawn a tick behind the game (between the last tick and this one), and the
        // projectile `when` of the way through this tick's flight.
        // (How a shot struck, for its blast: with directional impacts, or for a mod's own hit
        // effect, which plays back along its way.)
        let strike = match e {
            SimEvent::Explosion { weapon, pos, .. } if self.directional_impacts || self.mods.weapon(*weapon).hit.is_some() => self.strike(sim, *weapon, Vec3::from_array(pos.to_f32()), now),
            _ => Strike::default(),
        };
        if let SimEvent::Explosion { when, .. } = e
            && *when > ta_sim::Fx::ZERO
        {
            self.due_blasts.push((now + when.to_f32() / 30.0, e.clone(), strike));
            return;
        }
        if let SimEvent::FeatureDestroyed { index, .. } = e {
            self.forget_posed_wreck(*index);
        }
        self.happened(e, sim, now, strike);
    }

    /// How a shot of `weapon` that blew up at `p` struck: the way its spent shot was flying; else,
    /// with directional impacts, the way a recent firing of that weapon flew at what is nearest it.
    fn strike(&self, sim: &Sim, weapon: usize, p: Vec3, now: f32) -> Strike {
        match self.hit_direction(sim, weapon, p) {
            Some(along) => Strike { along },
            None if self.directional_impacts => Strike { along: self.shot_direction(weapon, p, now).unwrap_or(Vec3::ZERO) },
            None => Strike::default(),
        }
    }

    /// An event's effects, as the viewer sees them ([`how_shown`]), `now` its moment; `strike`, for a
    /// shot's blast, how it struck (none where not known).
    fn happened(&mut self, e: &SimEvent, sim: &Sim, now: f32, strike: Strike) {
        let shown = how_shown(e, sim, self.viewer);
        // (Those in the fog of war near the view alone: a war far off in it, on a map explored from
        // end to end, would take particles from the battle in sight.)
        let far = |p: ta_sim::FxVec3| !self.in_view(Vec3::from_array(p.to_f32()), BURST_MARGIN);
        if shown == Shown::Not || shown == Shown::InFog && event_position(e, sim).is_some_and(far) {
            return;
        }
        self.shown_as = shown;
        self.show(e, sim, now, strike);
        self.shown_as = Shown::InSight;
    }

    /// What [`Effects::happened`] shows of an event.
    fn show(&mut self, e: &SimEvent, sim: &Sim, now: f32, strike: Strike) {
        match e {
            SimEvent::Explosion { weapon, pos, water, .. } => {
                let (p, ground) = on_the_rock(sim, Vec3::from_array(pos.to_f32()));
                let w = &sim.weapon_types.types[*weapon];
                // (In the sea of a lava world, the weapon's lava splash.)
                let lava = *water && self.lava_world;
                let set = self.weapon_anims.get(*weapon).copied().unwrap_or([None; 3]);
                let anim = if lava { set[2].or(set[0]) } else if *water { set[1].or(set[0]) } else { set[0] };
                let radius = w.aoe_radius.to_f32();
                let big = radius > 40.0;
                // (The perspective camera's splashes are spray and molten droplets, see
                // `blast_bursts`.)
                if let Some(a) = anim.filter(|_| !(self.modern && *water)) {
                    self.blast_anim(a, p, 22.0, 1.0, 1.0, now);
                }
                // (A mod's own effect for the hit, in place of Reborn's sparks, flames, grit, smoke
                // and flash for the weapon's kind: the light, the scorch, a big blast's shockwave
                // and the shake stay.)
                let own_hit = self.mod_hit(sim, *weapon, p, *water, strike.along, now);
                // Light flash, sparks and lingering smoke scale with the blast.
                // (A battle sets off a dozen at once, over pale sand as often as not: kept small,
                // brief and below white, the flashes and the light they cast mark each blast
                // without washing the whole fight out; a fireball, with the perspective camera,
                // carries most of the blast's light itself.)
                let size = (radius * if self.modern { 0.9 } else { 1.2 }).clamp(16.0, 220.0);
                // (In the weapon's colour: a green laser's hit is green, an EMP's blue.)
                let tint = impacts::impact_tint(w, sim);
                if !own_hit {
                    self.flash(p + Vec3::Y * 4.0, now, if big { 0.22 } else { 0.1 }, size, tint, if big { 1.6 } else { 1.25 });
                }
                let beam = matches!(w.def.render_type, RenderType::Laser | RenderType::Lightning);
                let on_ground = !water && p.y - ground < 12.0;
                // (An EMP burns nothing: no scorch, no smoke, no shimmering air.)
                let emp = w.def.paralyzer;
                if on_ground && !emp && (radius >= 12.0 || beam) {
                    let rotation = self.rand() * std::f32::consts::TAU;
                    // (A beam's hit burns a small mark where a shell's blast scorches wide.)
                    let mark = if radius >= 12.0 { (radius * 2.2).clamp(24.0, 260.0) } else { 12.0 + radius };
                    self.scorch(Vec3::new(p.x, ground, p.z), mark, rotation, now);
                }
                if on_ground && !emp {
                    self.shockwave(Vec3::new(p.x, ground, p.z), radius, sim.world.sea_level.to_f32(), now);
                }
                if *water && !lava {
                    self.splash_ripples(p, sim.world.sea_level.to_f32(), radius, now);
                }
                // Nuclear missiles, fusion plants, Commanders and crawling bombs (a factory
                // blowing itself up, 200 across, is only a very big blast), and a mod's smaller
                // nuclear weapons (see `nuclear`); an EMP missile pulses instead.
                if w.def.paralyzer && radius >= 60.0 {
                    self.emp_pulse(p, radius, sim.world.sea_level.to_f32(), now);
                } else if nuclear(w) {
                    self.nuclear_blast(p, radius, sim.world.sea_level.to_f32(), now);
                    self.nuke_particles(p, radius, ground);
                }
                // TA Reborn's stun where its shot goes off (`paralyzetime`): a pulse as wide as it
                // reaches.
                if let Some(stun) = w.stun.filter(|s| !s.on_fire) {
                    self.emp_pulse(p, stun.radius.map_or(radius, |r| r.to_f32()).max(24.0), sim.world.sea_level.to_f32(), now);
                }
                self.weapon_shake(w, p);
                let (light_radius, light_life) = ((radius * 3.0).clamp(50.0, 240.0), if big { 0.5 } else { 0.25 });
                let heat = if *water { [1.2, 1.4, 1.6] } else if tint == [1.0, 0.62, 0.3] { [1.7, 0.72, 0.2] } else { tint.map(|c| c * 1.7) };
                self.light(p + Vec3::Y * 20.0, now, light_life, light_radius, heat);
                if !water && !emp && radius >= 16.0 {
                    self.heat(p, now, if big { 2.2 } else { 1.2 }, (radius * 2.5).clamp(30.0, 220.0), if big { 0.9 } else { 0.5 });
                }
                // Sparks, flames, embers, grit and dust (GPU particles), by what went off.
                let blast = match w.def.render_type {
                    _ if self.death_weapons.get(*weapon).copied().unwrap_or(false) => Blast::Death,
                    RenderType::Disintegrator => Blast::Death,
                    RenderType::Laser | RenderType::Lightning => Blast::Beam(beam_color(weapon_color(w, sim))),
                    _ if w.def.paralyzer => Blast::Beam([0.55, 0.72, 1.0]),
                    RenderType::Flame => Blast::Flame,
                    _ => Blast::Shell,
                };
                if !own_hit {
                    self.blast_particles(p, radius, ground, *water, blast, if self.directional_impacts { strike } else { Strike::default() });
                }
                if !water && !emp && !own_hit {
                    let n = if big { 8 } else { 2 };
                    for _ in 0..n {
                        let off = self.rand_dir() * radius * 0.4;
                        let v = Vec3::new(self.rand() * 16.0 - 8.0, 14.0 + self.rand() * 10.0, self.rand() * 16.0 - 8.0);
                        let life = 2.5 + self.rand() * 2.0;
                        self.dark_puff(p + off, v, now + 0.1, life, radius.max(16.0) * 0.8, radius.max(16.0) * 2.2, 0.55);
                    }
                }
            }
            SimEvent::UnitExploded { pos, big, .. } => {
                let (p, ground) = on_the_rock(sim, Vec3::from_array(pos.to_f32()));
                let sea = sim.world.sea_level.to_f32();
                self.blast_particles(p, if *big { 90.0 } else { 40.0 }, ground, ground < sea - 2.0 && p.y < sea + 6.0, Blast::Death, Strike::default());
                // A fire goes on burning, and the ground is scorched, where the unit stood on it: a
                // seaplane shot down left one hanging in the air, a jammer ship one on open water.
                // (What falls or sinks from there burns by itself: `unit_died`, `crash`.)
                if on_the_ground(p.y, ground, sea) && self.shown_as != Shown::InFog {
                    // (Its wreck's fire, if `unit_died` lit one already, burns as long as this.)
                    match self.burning.iter_mut().find(|b| b.pos.distance(p) < 8.0 && (now - b.start).abs() < 1.0) {
                        Some(b) => {
                            (b.fire, b.smoulder, b.big) = (b.fire.max(FIRE_TIME), b.smoulder.max(SMOULDER_TIME), b.big || *big);
                        }
                        None => self.burn(Burning { pos: p, start: now, big: *big, next_puff: now, fire: FIRE_TIME, smoulder: SMOULDER_TIME }),
                    }
                    let rotation = self.rand() * std::f32::consts::TAU;
                    self.scorch(Vec3::new(p.x, ground, p.z), if *big { 150.0 } else { 70.0 }, rotation, now);
                }
                let key = if *big { "fx/explode4" } else { "fx/explode3" };
                if let Some(&a) = self.generic_blasts.get(key) {
                    self.blast_anim(a, p + Vec3::Y * 8.0, 20.0, if *big { 2.0 } else { 1.2 }, 1.1, now);
                }
                self.flash(p + Vec3::Y * 10.0, now, 0.18, if *big { 120.0 } else { 55.0 }, [1.0, 0.6, 0.3], 1.8);
                self.light(p + Vec3::Y * 24.0, now, if *big { 0.8 } else { 0.5 }, if *big { 280.0 } else { 160.0 }, [2.2, 0.95, 0.25]);
                self.heat(p, now, if *big { 2.5 } else { 1.6 }, if *big { 130.0 } else { 70.0 }, if *big { 1.0 } else { 0.7 });
                for _ in 0..6 {
                    let off = self.rand_dir() * 16.0;
                    let life = 3.0 + self.rand() * 2.0;
                    self.dark_puff(p + off, Vec3::new(0.0, 18.0, 0.0), now + 0.15, life, 30.0, 80.0, 0.6);
                }
            }
            SimEvent::WeaponFired { unit, weapon, pos, target, piece, projectile, .. } => {
                let w = &sim.weapon_types.types[*weapon];
                let p = Vec3::from_array(pos.to_f32());
                let tgt = Vec3::from_array(target.to_f32());
                // (The way it flies, for a hit's blast to throw its sparks on along, as if it
                // passed through: kept a moment, matched by weapon and by target nearest the hit.)
                if self.directional_impacts {
                    let dir = (tgt - p).normalize_or(Vec3::Z);
                    if self.recent_shots.len() == 96 {
                        self.recent_shots.pop_front();
                    }
                    self.recent_shots.push_back((now, *weapon, dir, tgt));
                }
                // A stun round its unit as it fires (`paralyzeonfire`: the Chrono Dampener's pulse).
                if let Some(stun) = w.stun.filter(|s| s.on_fire) {
                    self.emp_pulse(p, stun.radius.unwrap_or(w.aoe_radius).to_f32().max(24.0), sim.world.sea_level.to_f32(), now);
                }
                // Its flash, light, sparks and smoke from its muzzle where the frame that first
                // shows it draws it (`set_off_shots`); those of shots of the ticks before, never shown
                // as they were fired, where the game fired them.
                self.flush_fired(sim, sim.tick);
                self.fired.push(anchor::Fired { unit: *unit, piece: *piece, weapon: *weapon, pos: p, target: tgt, projectile: *projectile, tick: sim.tick, now });
            }
            SimEvent::Intercepted { pos, .. } => self.interception(Vec3::from_array(pos.to_f32()), now),
            // A unit's own effect (`emit-sfx 1024 + n`: its `SfxEffects`' nth).
            SimEvent::Sfx { kind, .. } if ta_data::effect::sfx_effect(*kind).is_some() => {
                self.unit_effect(sim, e, now);
            }
            // (Each end where the viewer sees it: `effects_teleport.rs`.)
            SimEvent::Teleported { id, from, to } => self.teleported(sim, *id, *from, *to, now),
            SimEvent::UnitRaised { id, .. } => self.raised(sim, *id, now),
            SimEvent::Sfx { pos, kind, .. }
                // A submarine's or an underwater plant's bubbles (256|3, TA's SFXTYPE_SUBBUBBLES).
                if *kind == (256 | 3) => {
                    self.bubbles(Vec3::from_array(pos.to_f32()), sim.world.sea_level.to_f32(), now);
                }
            SimEvent::Sfx { pos, kind, .. }
                // Damage smoke from SmokeUnit scripts: 256|1 white, 256|2 black.
                if *kind & 256 != 0 => {
                    let dark = *kind & 2 != 0;
                    let p = Vec3::from_array(pos.to_f32());
                    let rotation = self.rand() * std::f32::consts::TAU;
                    let sprite = self.smoke_puff();
                    self.emit(Particle {
                        sprite,
                        pos: p,
                        vel: Vec3::new(4.0, 22.0, -3.0),
                        start: now,
                        life: 2.2,
                        size0: 10.0,
                        size1: 36.0,
                        alpha: 0.5,
                        additive: false,
                        gravity: 0.0,
                        tint: if dark { [0.25, 0.24, 0.23] } else { [1.0, 1.0, 1.0] },
                        brightness: 1.0,
                        rotation,
                    });
                }
            _ => {}
        }
    }

    /// Sets off the shots fired at the last tick (`effects_anchor.rs`), this frame (at `now`, game
    /// seconds) the first to show them: from their muzzles where `muzzle` says the frame draws
    /// them (given a unit and the model piece a shot left from: the place, and how fast the unit
    /// is drawn going, world units a second), the shots drawn from there onto their ways; where
    /// the game fired them for a unit not drawn. (Before [`Effects::update`], which steps the
    /// frame's effects `dt` seconds on; shots it finds still waiting set off where the game fired
    /// them.)
    pub fn set_off_shots(&mut self, sim: &Sim, now: f32, dt: f32, muzzle: &mut dyn FnMut(UnitId, usize) -> Option<(Vec3, Vec3)>) {
        for f in std::mem::take(&mut self.fired) {
            let drawn = if f.tick == sim.tick { f.piece.and_then(|piece| muzzle(f.unit, piece)) } else { None };
            let (at, carry) = drawn.unwrap_or((f.pos, Vec3::ZERO));
            if drawn.is_some() {
                let w = &sim.weapon_types.types[f.weapon];
                if let Some(a) = anchor::Anchor::new(at, f.pos, now, anchor::launch_speed(w), f.pos.distance(f.target)) {
                    self.anchors.insert(f.projectile, a);
                }
            }
            self.fire_effects(sim, &f, at, carry, dt);
        }
    }

    /// Sets off the shots waiting that were fired before tick `before`, where the game fired them.
    fn flush_fired(&mut self, sim: &Sim, before: u64) {
        // (Waiting in the order they were fired: the first the oldest.)
        if self.fired.first().is_none_or(|f| f.tick >= before) {
            return;
        }
        let (old, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.fired).into_iter().partition(|f| f.tick < before);
        self.fired = waiting;
        for f in old {
            self.fire_effects(sim, &f, f.pos, Vec3::ZERO, 0.0);
        }
    }

    /// A shot's flash, light, sparks and smoke, its muzzle at `p` and going at `carry` (world
    /// units a second: its flash and glows ride along with it, made `step` seconds behind it, the
    /// step [`Effects::update`] gives them before they are first drawn, so as to be drawn on it).
    fn fire_effects(&mut self, sim: &Sim, f: &anchor::Fired, p: Vec3, carry: Vec3, step: f32) {
        let (weapon, target, now) = (f.weapon, f.target, f.now);
        let w = &sim.weapon_types.types[weapon];
        // (A mod's own flash and effect at the muzzle, in place of Reborn's flash, sparks
        // and smoke for the weapon's kind: its light stays.)
        let own_fire = self.mods.weapon(weapon).own_fire();
        if own_fire {
            self.mod_fire(sim, weapon, p, target, carry, now);
        } else if matches!(w.def.render_type, RenderType::Shell | RenderType::Point | RenderType::Disintegrator) {
            let big = matches!(w.def.render_type, RenderType::Disintegrator) || w.aoe_radius.to_f32() >= 30.0;
            self.muzzle_particles(p, target, big, carry);
        }
        if !own_fire && matches!(w.def.render_type, RenderType::Shell | RenderType::Point) {
            let dir = (target - p).normalize_or(Vec3::Z);
            self.muzzle_blast(p, dir, shell_size(w), carry, step, now);
        }
        let tint = weapon_color(w, sim);
        let (size, light_radius) = match w.def.render_type {
            RenderType::Disintegrator => (34.0, 150.0),
            RenderType::Laser | RenderType::Lightning => (9.0, 55.0),
            RenderType::Bomb => (0.0, 0.0),
            _ => (14.0, 80.0),
        };
        if w.def.stockpile && !w.def.interceptor {
            // A missile leaving its silo: a column of exhaust and a glare.
            for i in 0..14 {
                let v = Vec3::new(self.rand() * 30.0 - 15.0, 30.0 + self.rand() * 40.0, self.rand() * 30.0 - 15.0);
                self.puff(p + Vec3::Y * (i as f32 * 3.0), v, now + i as f32 * 0.03, 4.0, 30.0, 110.0, 0.5);
            }
            self.light(p + Vec3::Y * 20.0, now, 1.2, 260.0, [7.0, 4.5, 2.0]);
        }
        if size > 0.0 {
            if !own_fire {
                self.flash_moving(p - carry * step, carry, now, 0.07, size, tint, 2.5);
            }
            let c = if matches!(w.def.render_type, RenderType::Laser | RenderType::Lightning) || w.def.look.rgb_color.is_some() { tint } else { [1.0, 0.7, 0.3] };
            self.light(p, now, 0.09, light_radius, [c[0] * 5.0, c[1] * 5.0, c[2] * 5.0]);
        }
        if w.def.start_smoke {
            self.puff(p, Vec3::new(0.0, 10.0, 0.0), now, 1.2, 8.0, 26.0, 0.45);
        }
    }

    /// How far from its way projectile `id` is drawn at `now`: towards the muzzle drawn it left
    /// (see [`Effects::set_off_shots`]).
    fn shift(&self, id: u32, now: f32) -> Vec3 {
        if self.anchors.is_empty() {
            return Vec3::ZERO;
        }
        self.anchors.get(&id).map_or(Vec3::ZERO, |a| a.shift(now))
    }

    /// Builds this frame's effect sprites, beams and projectile models. `land`: the land beyond the
    /// map's edges where it is drawn (the films: `Renderer::land_beyond`), which the weather falls
    /// on too; without it nothing lies there, and the weather keeps to the map.
    pub fn update(&mut self, sim: &Sim, known: &crate::fog::Memory, now: f32, dt: f32, alpha: f32, land: Option<&LandBeyond>) {
        // (Shots not set off by `set_off_shots`, where the game fired them.)
        if !self.fired.is_empty() {
            self.flush_fired(sim, u64::MAX);
        }
        if self.due_blasts.iter().any(|(at, _, _)| *at <= now) {
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.due_blasts).into_iter().partition(|(at, _, _)| *at <= now);
            self.due_blasts = later;
            for (at, e, strike) in due {
                self.happened(&e, sim, at, strike);
            }
        }
        self.additive.clear();
        self.smoke_sprites.clear();
        self.beams.clear();
        self.model_matrices.clear();
        self.model_ids.clear();
        self.model_teams.clear();

        // Explosion animations.
        self.active.retain(|a| (now - a.start) * a.fps < self.anims[a.frames].len() as f32);
        // (One of a house's comes a moment after the first: see `gone.rs`.)
        for a in self.active.iter().filter(|a| a.start <= now) {
            let frames = &self.anims[a.frames];
            let i = (((now - a.start) * a.fps) as usize).min(frames.len() - 1);
            // (TA's explosion art hides most of what lies behind it, as TA drew it: added to
            // pale sand it would glare white.)
            self.additive.push(SpriteInstance::new(a.pos.to_array(), frames[i]).scale(a.scale).brightness(a.brightness).cover(0.85));
        }

        // How much of each shot is seen: those gone out of sight fade.
        let mut shown = rustc_hash::FxHashMap::default();
        for p in in_flight(sim, alpha) {
            let seen = self.viewer.is_none_or(|pl| sim.in_sight(pl, p.pos));
            shown.insert(p.id, (shot_shown(self.shots_shown.get(&p.id).copied(), seen, now), now));
        }
        self.shots_shown = shown;

        // The lightning bolts in sight, each with how many crowd it (see `BoltLook`): their
        // middles in cells as wide as the crowding reach, each counting those in its cell and the
        // eight round it.
        self.bolts.clear();
        let middles: Vec<(u32, u32, Vec3)> = in_flight(sim, alpha)
            .filter(|p| matches!(sim.weapon_types.types[p.weapon].def.render_type, RenderType::Lightning))
            .filter(|p| self.shown(p.id) > 0.0)
            .map(|p| (p.id, p.age / 2, (bolt_start(p) + Vec3::from_array(p.pos.to_f32())) * 0.5))
            .collect();
        if !middles.is_empty() {
            let cell = |m: Vec3| ((m.x / BOLT_CROWD_RADIUS).floor() as i32, (m.z / BOLT_CROWD_RADIUS).floor() as i32);
            let mut cells: rustc_hash::FxHashMap<(i32, i32), Vec<Vec3>> = Default::default();
            for &(_, _, m) in &middles {
                cells.entry(cell(m)).or_default().push(m);
            }
            for &(id, stroke, m) in &middles {
                let (cx, cz) = cell(m);
                let mut crowd = 0;
                'count: for dz in -1..=1 {
                    for dx in -1..=1 {
                        for o in cells.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                            if o.distance_squared(m) < BOLT_CROWD_RADIUS * BOLT_CROWD_RADIUS {
                                crowd += 1;
                                if crowd >= BOLT_CROWD_MOST {
                                    break 'count;
                                }
                            }
                        }
                    }
                }
                self.bolts.insert(id, BoltLook::among(crowd).in_stroke(id, stroke));
            }
        }

        // Projectiles, and those that ended this tick on their way to where they hit.
        let mut trails = Vec::new();
        let tick = sim.tick;
        let mut flying = rustc_hash::FxHashSet::default();
        for p in in_flight(sim, alpha) {
            flying.insert(p.id);
            let vel = Vec3::from_array(p.vel.to_f32());
            // (Its velocity a tick ago, and now: see `flight_dirs`. Back in a replay, afresh.)
            let flight = self.flight_dirs.entry(p.id).or_insert((tick, vel, vel));
            if flight.0 != tick {
                *flight = if flight.0 < tick { (tick, flight.2, vel) } else { (tick, vel, vel) };
            }
            let turning = flight.1;
            let w = &sim.weapon_types.types[p.weapon];
            // (Out of sight, once it has faded, only a side's own missiles a defence shoots at, and
            // its interceptors.)
            let shown = if self.viewer.is_some_and(|pl| crate::game::nuclear::strategic(w) && sim.allied(pl, p.owner_player)) { 1.0 } else { self.shown(p.id) };
            if shown <= 0.0 {
                continue;
            }
            let drawn = (self.additive.len(), self.beams.len(), self.model_matrices.len());
            let prev = Vec3::from_array(p.prev_pos.to_f32());
            let cur = Vec3::from_array(p.pos.to_f32());
            // (Drawn from the muzzle drawn at first: `set_off_shots`.)
            let shift = self.shift(p.id, now);
            let pos = prev.lerp(cur, alpha) + shift;
            let dir = turning.normalize_or(vel).lerp(vel.normalize_or(Vec3::Z), alpha).normalize_or(Vec3::Z);
            let tint = weapon_color(w, sim);
            let look = &w.def.look;
            // (A mod's trail along its flight, and where it ends should it end in smoke.)
            if shown >= 1.0 {
                self.mod_flight(sim, p, pos, vel * 30.0, now, dt);
            }
            match w.def.render_type {
                RenderType::Laser => {
                    // A bolt: a white-hot core in a glow of its colour (TA's `color2`, the heavy
                    // lasers' blue, the tachyon beams' violet; not so bright that the glow clips
                    // to a flat bar, or a green laser to yellow), its head rounded and hot, its
                    // tail fading out; as long as its speed over its time, never reaching back
                    // behind the barrel it left; the harder it hits, the broader and longer.
                    let shape = LaserShape::of(w);
                    let len = shape.length.min(travelled(p, alpha));
                    // (A mod's thickness: the bolt's width across.)
                    let width = look.thickness.map_or(shape.width, |t| t * 0.5);
                    let tail = pos - dir * len;
                    let beam = BeamInstance::new(pos.to_array(), tail.to_array(), width * 2.0, tint.map(|c| c * 1.6), 1.0);
                    match look.rgb_color2 {
                        // (A core of a mod's own colour, not white-hot.)
                        Some(core) => {
                            self.beams.push(beam.core(0.04).tapered(width, 0.6).cover(0.6));
                            self.beams.push(BeamInstance::new(pos.to_array(), tail.to_array(), width * 0.7, core.map(|c| c * 3.0), 1.0).core(0.001).tapered(width * 0.5, 0.6).cover(0.3));
                        }
                        None => self.beams.push(beam.core(0.14 + 0.06 * shape.heavy).tapered(width, 0.6).cover(0.6)),
                    }
                    self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.035 * width).tint(beam_color(tint)).brightness(2.5 + 1.5 * shape.heavy));
                    if shape.heavy > 0.0 {
                        // (A heavy beam's light about it as it passes.)
                        self.additive.push(SpriteInstance::new((pos - dir * len * 0.5).to_array(), self.glow).scale(0.05 * width).tint(beam_color(tint)).brightness(0.8 * shape.heavy));
                    }
                }
                RenderType::Lightning => {
                    // From the gun it was fired from (where the bolt left it) to its head, in
                    // jagged segments that keep their shape for two ticks at a time: it crackles,
                    // a fifteenth of a second a stroke, rather than taking a new shape every frame
                    // (which strobed at the frame rate). A glow round a hot core, as the storm's;
                    // fainter, and in some strokes only, in a crowd of bolts (see `BoltLook`).
                    let crowd = self.bolts.get(&p.id).copied().unwrap_or(BoltLook::among(1));
                    if !crowd.shown {
                        continue;
                    }
                    // (A mod's colours and thickness: its glow, its core.)
                    let bolt_width = look.thickness.unwrap_or(8.0);
                    let bolt_glow = look.rgb_color.map_or([0.55, 0.65, 1.2], |c| c.map(|v| v * 1.2));
                    let bolt_core = look.rgb_color2.or(look.rgb_color).map_or([2.5, 3.0, 6.0], |c| c.map(|v| v * 3.0 + 1.0));
                    let start = bolt_start(p) + shift;
                    let stroke = p.age / 2;
                    let mut a = start;
                    let segments = 6;
                    for i in 1..=segments {
                        let t = i as f32 / segments as f32;
                        let jitter = if i == segments {
                            Vec3::ZERO
                        } else {
                            let k = |axis: u32| crackle(p.id, stroke, i as u32 * 3 + axis) - 0.5;
                            Vec3::new(k(0), k(1), k(2)) * 18.0
                        };
                        let b = start.lerp(pos, t) + jitter;
                        self.beams.push(BeamInstance::new(a.to_array(), b.to_array(), bolt_width, bolt_glow, crowd.glow).cover(0.3));
                        self.beams.push(BeamInstance::new(a.to_array(), b.to_array(), bolt_width * 0.31, bolt_core, crowd.core).core(0.4));
                        a = b;
                    }
                }
                RenderType::Disintegrator => {
                    self.dgun_particles(pos, dir, dt);
                    self.dgun_burn(sim, p.id, pos, now);
                    // (Its fireball roils, a few times a second; a new size every frame strobed.)
                    let seed = p.id as f32 * 1.7;
                    let flicker = 1.0 + 0.1 * (now * 23.0 + seed).sin() + 0.05 * (now * 37.0 + seed * 2.3).sin();
                    self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.9 * flicker).tint([1.0, 0.6, 0.25]).brightness(8.0));
                    self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.35).brightness(10.0));
                }
                RenderType::Model | RenderType::Bomb => {
                    let model = self.weapon_models.get(p.weapon).and_then(Option::as_ref);
                    // (Where its tail is, for its flame, and how thick it is.)
                    let (tail, girth) = model.map_or((-6.0, 6.0), |m| (m.tail, m.girth));
                    if let Some(m) = model {
                        // The model's nose (+z) along its flight, every piece in its place on it
                        // (one matrix each, as the model's shader reads them).
                        let at = Mat4::from_rotation_translation(flight_rotation(dir, Vec3::from_array(p.target_pos.to_f32()) - pos), pos);
                        let (id, matrices) = (m.model, m.pieces.iter().map(|piece| at * *piece).collect());
                        self.model_matrices.push(matrices);
                        self.model_ids.push(id);
                        // (In its owner's colour, as the unit that fired it.)
                        self.model_teams.push(mods::owner_color(sim, p.owner_player));
                    } else {
                        self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.25).tint(tint).brightness(4.0));
                    }
                    // A torpedo's wake of bubbles under the water.
                    if w.def.water_weapon && pos.y < sim.world.sea_level.to_f32() - 2.0 && self.rand() < dt * 25.0 {
                        self.bubbles(pos, sim.world.sea_level.to_f32(), now);
                    }
                    if w.def.smoke_trail {
                        // Its exhaust from its tail, back along its body; its smoke from there on, a
                        // puff as often as its `smokedelay` says (TA's 0.1 s: every 0.04 s).
                        let climbing = w.vlaunch && p.age < w.launch_ticks;
                        let smoke = self.missile_flame(p.id, pos + dir * tail, dir, girth, climbing, now, dt);
                        // (Fading, it smokes less and less.)
                        if shown >= 1.0 || self.rand() < shown {
                            trails.push((p.id, smoke, mods::smoke_pace(w.def.smoke_delay)));
                        }
                    }
                }
                RenderType::Flame => {
                    // (Growing as it flies, between the ticks too, not in steps.)
                    let s = 0.25 + ((p.age as f32 - 1.0 + alpha).max(0.0) * 0.04).min(0.8);
                    self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(s).tint([1.0, 0.45, 0.12]).brightness(4.0));
                    // Its stream full of rolling flame (about forty a second each).
                    if self.rand() < dt * 40.0 {
                        self.burst(ParticleBurst::new(ta_render::ParticleKind::Fire, pos.to_array(), 1).radius(3.0 + s * 8.0).velocity((dir * 30.0).to_array()).speed(4.0, 14.0).life(0.2, 0.4).size(8.0 + s * 14.0, 3.0).gravity(-30.0));
                    }
                }
                _ => {
                    // Plasma shells: hot glowing ball with a short tail (orange, not white: a
                    // battle has dozens in the air at once), as big as the gun that fired it: a
                    // light tank's spark, a Bertha's or an Intimidator's fireball.
                    // (A mod's thickness: its glow's size across, 12.8 px a Bulldog's; its colours,
                    // the glow's and its tail's.)
                    let size = look.thickness.map_or(shell_size(w), |t| t / 12.8);
                    let glow = look.rgb_color.unwrap_or([1.0, 0.55, 0.22]);
                    let streak = look.rgb_color2.or(look.rgb_color).map_or([2.0, 0.95, 0.3], |c| c.map(|v| v * 2.0));
                    self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.2 * size).tint(glow).brightness(3.0));
                    // (Its tail narrows and fades out behind it, a comet's, not a stick ending
                    // in a square cut; never reaching back behind the barrel it left.)
                    let tail = (20.0 * size).min(travelled(p, alpha));
                    self.beams.push(BeamInstance::new(pos.to_array(), (pos - dir * tail).to_array(), 4.0 * size, streak, 0.7).tapered(2.0 * size, 1.0));
                }
            }
            if shown < 1.0 {
                fade_drawn(&mut self.additive[drawn.0..], &mut self.beams[drawn.1..], shown);
                // (Models are solid: a missile's dwindles.)
                let dwindled = Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(shown)) * Mat4::from_translation(-pos);
                self.model_matrices[drawn.2..].iter_mut().flatten().for_each(|m| *m = dwindled * *m);
            }
        }
        self.mod_landed(sim, &flying, now);
        self.anchors.retain(|id, a| !a.done(now) && flying.contains(id));
        let about = About::of(sim);
        self.adjacency_beams(sim, &about, now);
        self.update_debris(sim, now, dt);
        self.update_remains(sim, now, dt);
        self.update_aftermath(sim, now);
        self.update_damage(sim, &about, now);
        self.update_teleports(sim, &about, dt);
        self.update_tree_fires(sim, now);
        self.tracks.fade(now);
        self.update_ambient(sim, now, dt, alpha, land);
        self.update_nano(sim, &about, now, dt);
        self.collect_lights(sim, now, alpha);

        // Missile smoke trails: a puff every ~40 ms per projectile (its `smokedelay`'s pace),
        // where its flame ends.
        let mut live = std::collections::HashSet::new();
        for (id, behind, pace) in trails {
            live.insert(id);
            let t = self.trail_timer.entry(id).or_insert(0.0);
            *t += dt;
            let mut puffs = 0;
            while *t > pace && puffs < 8 {
                *t -= pace;
                puffs += 1;
            }
            for _ in 0..puffs {
                let sprite = self.smoke_puff();
                self.emit(Particle {
                    sprite,
                    pos: behind,
                    vel: Vec3::new(0.0, 6.0, 0.0),
                    start: now,
                    life: 1.2,
                    size0: 5.0,
                    size1: 18.0,
                    alpha: 0.3,
                    additive: false,
                    gravity: 0.0,
                    tint: [0.8, 0.8, 0.82],
                    brightness: 1.0,
                    rotation: 0.0,
                });
            }
        }
        self.trail_timer.retain(|id, _| live.contains(id));
        self.flight_dirs.retain(|id, _| flying.contains(id));
        self.dgun_trails.retain(|id, _| flying.contains(id));

        self.particles.retain(|p| now - p.start < p.life);
        let drift = Drift { now, dt, wind: self.wind(0.2) * SMOKE_WIND, view: self.view };
        drift.carry(&mut self.particles, &mut self.additive, &mut self.smoke_sprites);
        // The steam over the vents in view (one just outside it reaches in).
        if let Some((lo, hi)) = self.view {
            let (margin, wind) = (Vec2::splat(120.0), self.wind(0.2));
            for (mouth, left) in self.vents.open(sim, known, lo - margin, hi + margin) {
                self.smoke_sprites.extend(crate::steam::over(mouth, now as f64, left, wind, self.smoke));
            }
        }
        if self.reduced_flashes {
            soften_flashes(&mut self.additive, &mut self.beams, &mut self.lights);
        }
        // (The mods' effects' budget anew for the next frame: its events' and its trails'.)
        self.mods.queued = 0.0;
    }

    /// Missiles and flying debris in view, as model instances.
    pub fn models(&self) -> Vec<DrawInstance<'_>> {
        let in_view = |p: Vec3| self.view.is_none_or(|(lo, hi)| p.x >= lo.x && p.x <= hi.x && p.z >= lo.y && p.z <= hi.y);
        self.model_ids
            .iter()
            .zip(&self.model_matrices)
            .zip(&self.model_teams)
            .map(|((&model, m), &team)| DrawInstance { model, pieces: m, team, flags: 0, build: 1.0, damage: 0.0, travel: [0.0; 2], piece: None, playing: ta_render::model::PLAYING_ALL, key: 0 })
            .chain(self.debris.iter().filter(|d| in_view(d.pos)).map(|d| DrawInstance { model: d.model, pieces: std::slice::from_ref(&d.matrix), team: d.team, flags: DEAD_LIGHTS, build: 1.0, damage: d.damage, travel: [0.0; 2], piece: Some(d.piece as u32), playing: 0, key: 0 }))
            .chain(self.remains_instances())
            .collect()
    }
}

/// The units some of a frame's effects are about, found in one look at all of them (on every core
/// in a great battle, `many`), in the order they stand in: each with what may be shown of it.
/// Whether it is, whoever draws it says.
struct About<'a>(Vec<(&'a ta_sim::Unit, u8)>);

impl<'a> About<'a> {
    /// Helped by the buildings beside it (`Effects::adjacency_beams`).
    const HELPED: u8 = 1;
    /// Badly hurt, smoking or on fire (`Effects::update_damage`).
    const HURT: u8 = 2;
    /// Charging to teleport (`Effects::update_teleports`).
    const CHARGING: u8 = 4;
    /// At work with its nanolathe (`Effects::update_nano`).
    const SPRAYING: u8 = 8;

    fn of(sim: &'a Sim) -> About<'a> {
        About(crate::many::of_units(sim, |u| Some((u, Self::shown(sim, u))).filter(|&(_, what)| what != 0)))
    }

    /// What may be shown of `u`.
    fn shown(sim: &Sim, u: &ta_sim::Unit) -> u8 {
        let is = |what: bool, bit: u8| if what { bit } else { 0 };
        is(u.adjacency.is_some(), Self::HELPED)
            | is(damage::hurt(u, sim.unit_type(u)), Self::HURT)
            | is(u.teleport().is_some(), Self::CHARGING)
            | is(Effects::sprays(u), Self::SPRAYING)
    }

    /// Those that `what` may be shown of.
    fn those(&self, what: u8) -> impl Iterator<Item = &'a ta_sim::Unit> {
        self.0.iter().filter(move |(_, shown)| shown & what != 0).map(|&(u, _)| u)
    }
}

#[cfg(test)]
mod about_tests {
    use super::*;
    use ta_sim::{Fx, FxVec3};

    /// What a frame may show of a unit: the damage of one badly hurt (an aircraft in the air sooner), not
    /// of a frame or a dead one; its spray at work; its neighbours' help; several of them at once.
    #[test]
    fn one_look_finds_all_there_is_to_show_of_a_unit() {
        let mut data = ta_data::GameData::load(&Vfs::new());
        for text in [
            "[UNITINFO] { UnitName=HUT; MaxDamage=1000; BuildTime=600; FootprintX=2; FootprintZ=2; }",
            "[UNITINFO] { UnitName=PLANE; MaxDamage=1000; CanFly=1; CanMove=1; MaxVelocity=6; FootprintX=2; FootprintZ=2; }",
        ] {
            data.units.push(ta_data::UnitDef::from_tdf(&ta_formats::tdf::parse(text).sections[0]).unwrap());
        }
        let data = std::sync::Arc::new(data);
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let [hut, plane, frame] = [(0, 100, true), (1, 300, true), (0, 500, false)].map(|(kind, x, whole)| sim.spawn_unit(kind, 0, FxVec3::from_ints(x, 60, 300), 0, whole).unwrap());
        let shown = |id: UnitId, how: &dyn Fn(&mut ta_sim::Unit)| {
            let mut u = sim.unit(id).unwrap().clone();
            how(&mut u);
            About::shown(&sim, &u)
        };
        let health = |share: i64| move |u: &mut ta_sim::Unit| u.health = Fx::from_int(share * 10);
        assert_eq!(shown(hut, &|_| {}), 0);
        assert_eq!([90, 40, 30].map(|share| shown(hut, &health(share))), [0, 0, About::HURT]);
        assert_eq!([90, 40].map(|share| shown(plane, &|u| { health(share)(u); u.landed = false; })), [0, About::HURT], "an aircraft trails smoke sooner");
        assert_eq!(shown(plane, &|u| { health(40)(u); u.landed = true; }), 0, "not on the ground");
        assert_eq!(shown(frame, &health(1)), 0, "a frame is not hurt");
        assert_eq!(shown(hut, &|u| u.in_build_stance = true), About::SPRAYING);
        assert_eq!(shown(hut, &|u| u.adjacency = Some(Default::default())), About::HELPED);
        let all = |u: &mut ta_sim::Unit| { health(1)(u); u.in_build_stance = true; u.adjacency = Some(Default::default()); };
        assert_eq!(shown(hut, &all), About::HURT | About::SPRAYING | About::HELPED);
        assert_eq!(shown(hut, &|u| { all(u); u.dead = true; }) & (About::HURT | About::SPRAYING), 0, "a dead one neither smokes nor sprays");
        // Those asked for, and no others.
        let (a, b, c) = (sim.unit(hut).unwrap(), sim.unit(plane).unwrap(), sim.unit(frame).unwrap());
        let about = About(vec![(a, About::HURT | About::HELPED), (b, About::SPRAYING), (c, About::HURT)]);
        let those = |what: u8| about.those(what).map(|u| u.id).collect::<Vec<_>>();
        assert_eq!((those(About::HURT), those(About::SPRAYING), those(About::CHARGING)), (vec![hut, frame], vec![plane], vec![]));
        assert!(About::of(&sim).0.is_empty(), "three whole or unfinished units at rest");
    }
}

/// Seconds a shot that flies out of the viewer's sight takes to fade out.
const SHOT_FADE: f32 = 0.5;

/// How much of a shot is seen `now`, 0 to 1: all of it in sight (`seen`); out of it, less and less
/// than when last told (`last`: how much, and when), and nothing of one that was never in sight.
fn shot_shown(last: Option<(f32, f32)>, seen: bool, now: f32) -> f32 {
    if seen {
        return 1.0;
    }
    last.map_or(0.0, |(shown, at)| (shown - (now - at).max(0.0) / SHOT_FADE).max(0.0))
}

/// What a shot drew, as faint as it is seen (`shown`).
fn fade_drawn(sprites: &mut [SpriteInstance], beams: &mut [BeamInstance], shown: f32) {
    for s in sprites { s.params[0] *= shown; }
    for b in beams { b.color[3] *= shown; }
}

/// Apply at submission, so effects already alive also respond to the preference.
fn soften_flashes(sprites: &mut [SpriteInstance], beams: &mut [BeamInstance], lights: &mut [ta_render::PointLight]) {
    // (What is solid is no flash: dimmed, the nanolathe's squares would be black.)
    for s in sprites.iter_mut().filter(|s| !s.is_solid()) { s.params[2] *= 0.2; }
    for b in beams { for c in &mut b.color[..3] { *c *= 0.25; } }
    for l in lights { l.color = l.color.map(|c| c * 0.15); }
}

#[cfg(test)]
mod drift_tests {
    use super::*;

    /// Smoke and sparks by the thousand go on, on every core, as they do one after another: each where it would be,
    /// and drawn in the order they were made.
    #[test]
    fn many_particles_go_on_as_one_after_another() {
        let made: Vec<Particle> = (0..5000u32)
            .map(|i| {
                let at = |k: u32| (i.wrapping_mul(2654435761).rotate_left(k) & 1023) as f32;
                Particle {
                    sprite: SpriteId(i),
                    pos: Vec3::new(at(3), at(9) * 0.1, at(17)),
                    vel: Vec3::new(at(5) - 500.0, 30.0, 500.0 - at(11)),
                    // (Some yet to come.)
                    start: at(13) * 0.002,
                    life: 2.5,
                    size0: 4.0,
                    size1: 20.0,
                    alpha: 0.5,
                    additive: i % 3 == 0,
                    gravity: if i % 5 == 0 { SPARK_FALL } else { 0.0 },
                    tint: [1.0, 0.5, 0.2],
                    brightness: 1.5,
                    rotation: 0.1,
                }
            })
            .collect();
        let drift = Drift { now: 1.5, dt: 0.03, wind: Vec2::new(9.0, -4.0), view: Some((Vec2::new(200.0, 0.0), Vec2::new(800.0, 700.0))) };
        let state = |particles: &[Particle]| particles.iter().map(|p| (p.pos, p.vel)).collect::<Vec<_>>();
        let drawn = |sprites: &[SpriteInstance]| sprites.iter().map(|s| (s.frame, s.pos, s.params, s.tint)).collect::<Vec<_>>();
        let (mut together, mut additive, mut smoke) = (made.clone(), vec![SpriteInstance::new([0.0; 3], SpriteId(9999))], Vec::new());
        drift.carry(&mut together, &mut additive, &mut smoke);
        let (mut one_by_one, mut want_additive, mut want_smoke) = (made.clone(), Vec::new(), Vec::new());
        for p in one_by_one.chunks_mut(1) {
            drift.carry_some(p, &mut want_additive, &mut want_smoke);
        }
        assert_eq!(state(&together), state(&one_by_one));
        assert!(state(&together) != state(&made) && want_additive.len() > 400 && want_smoke.len() > 800, "{} {}", want_additive.len(), want_smoke.len());
        assert_eq!((drawn(&additive[1..]), drawn(&smoke)), (drawn(&want_additive), drawn(&want_smoke)), "after what was there");
    }
}

#[cfg(test)]
mod accessibility_tests {
    use super::*;

    /// A shot that flies into the fog fades out over half a second, sooner back in sight is whole
    /// again, and one never in sight is not shown; the clock stopped, or back in a replay, it
    /// does not fade.
    #[test]
    fn a_shot_fades_out_as_it_leaves_sight() {
        assert_eq!(shot_shown(None, false, 3.0), 0.0, "never seen");
        assert_eq!(shot_shown(None, true, 3.0), 1.0);
        let mut last = (1.0, 3.0);
        let mut levels = Vec::new();
        for frame in 1..=40 {
            let now = 3.0 + frame as f32 / 60.0;
            last = (shot_shown(Some(last), false, now), now);
            levels.push(last.0);
        }
        assert!(levels.windows(2).all(|w| w[1] < w[0] || w[0] == 0.0), "{levels:?}");
        assert!((levels[14] - 0.5).abs() < 0.01 && levels[28] > 0.0 && levels[31] == 0.0, "{levels:?}");
        assert_eq!(shot_shown(Some((0.4, 3.0)), true, 3.1), 1.0, "back in sight");
        assert_eq!(shot_shown(Some((0.4, 3.0)), false, 3.0), 0.4);
        assert_eq!(shot_shown(Some((0.4, 3.0)), false, 1.0), 0.4);
        let mut sprites = [SpriteInstance::new([0.0; 3], SpriteId(1)).alpha(0.8)];
        let mut beams = [BeamInstance::new([0.0; 3], [1.0; 3], 6.0, [5.0, 2.0, 1.0], 0.6)];
        fade_drawn(&mut sprites, &mut beams, 0.5);
        assert_eq!((sprites[0].params[0], beams[0].color[3]), (0.4, 0.3));
    }

    #[test]
    fn reduced_flashes_keep_effect_locations_and_coverage() {
        let mut sprites = [SpriteInstance::new([3.0, 4.0, 5.0], SpriteId(7)).brightness(3.0).alpha(0.6).cover(0.85)];
        let mut beams = [BeamInstance::new([1.0; 3], [2.0; 3], 6.0, [5.0, 2.0, 1.0], 0.8)];
        let mut lights = [ta_render::PointLight::new([9.0; 3], [8.0, 4.0, 2.0], 240.0)];
        let (sprite, beam, light) = (sprites[0], beams[0], lights[0]);
        soften_flashes(&mut sprites, &mut beams, &mut lights);
        assert!((sprites[0].params[2] - 0.6).abs() < 1e-6);
        assert_eq!(sprites[0].params[0], sprite.params[0]);
        assert_eq!(sprites[0].tint, sprite.tint);
        assert_eq!((beams[0].a, beams[0].b, beams[0].shape, beams[0].color[3]), (beam.a, beam.b, beam.shape, beam.color[3]));
        assert_eq!(&beams[0].color[..3], &[1.25, 0.5, 0.25]);
        assert_eq!((lights[0].position, lights[0].radius, lights[0].shadows), (light.position, light.radius, light.shadows));
        assert!(lights[0].color.iter().zip(light.color).all(|(after, before)| *after > 0.0 && *after < before * 0.2));
    }
}

/// A beam's colour at full strength (its brightest channel at 1), for the sparks it strikes.
fn beam_color(c: [f32; 3]) -> [f32; 3] {
    let peak = c[0].max(c[1]).max(c[2]).max(1e-3);
    c.map(|v| v / peak)
}

/// Weapon colour: for lasers the colour of their glow, warm tones otherwise. TA drew a laser in
/// two palette colours, `color` its bright core (near white for the heavy lasers and the
/// tachyon weapons) and `color2` round it (their blue, their violet; the light lasers' green):
/// the glow is `color2`'s, or `color`'s where it has none (the yellow lasers).
fn weapon_color(w: &ta_sim::WeaponType, sim: &Sim) -> [f32; 3] {
    // (A mod's true colour, `rgbcolor`, over the palette's and Reborn's own.)
    if let Some(c) = w.def.look.rgb_color {
        return c;
    }
    let rgb = |index: u8| {
        let [r, g, b] = sim.data.palette.rgb(index);
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
    };
    let lit = |c: &[f32; 3]| c.iter().sum::<f32>() >= 0.2;
    match w.def.render_type {
        RenderType::Laser => {
            let rim = rgb(w.def.color2);
            let core = rgb(w.def.color);
            if w.def.color2 != 0 && lit(&rim) {
                // (TA drew its lasers a pixel or two wide, where its pale blues and lilacs read;
                // as a glow round a white core, brightened past the tone map's shoulder, they
                // came out white: their hue is brought out until their weakest channel is a
                // third of their strongest.)
                saturated(rim, 0.3)
            } else if lit(&core) {
                core
            } else {
                [1.0, 0.2, 0.1]
            }
        }
        RenderType::Lightning => [0.6, 0.7, 1.0],
        _ => [1.0, 0.75, 0.45],
    }
}

/// A colour as saturated as its weakest channel `ratio` of its strongest, at most (its hue pushed
/// away from its grey, the brightest channel kept); one already that saturated as it is.
fn saturated(c: [f32; 3], ratio: f32) -> [f32; 3] {
    let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    if hi <= 0.0 || lo <= hi * ratio {
        return c;
    }
    let lum = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    // How far to push: the weakest channel then stands at `ratio` of the strongest.
    let k = (1.0 - ratio) * lum / (ratio * (hi - lum) + (lum - lo)).max(1e-4);
    let pushed = c.map(|v| (lum + (v - lum) * k).max(0.0));
    let peak = pushed[0].max(pushed[1]).max(pushed[2]).max(1e-4);
    pushed.map(|v| v / peak * hi)
}

/// How a laser bolt is drawn: as long as its speed over its time (TA's `duration`, at least
/// 0.06 s), broad for a heavy laser; `heavy` (0..1) grows from 400 damage to 2,500 (the
/// Annihilator's, the Doomsday Machine's, the Krogoth's head beam), broadening and lengthening
/// it (TA drew those as heavy beams, not thin dashes).
struct LaserShape {
    width: f32,
    length: f32,
    heavy: f32,
}

impl LaserShape {
    fn of(w: &ta_sim::WeaponType) -> LaserShape {
        let damage = w.def.default_damage as f32;
        let heavy = ((damage / 400.0).max(1.0).log10() / (2500.0f32 / 400.0).log10()).clamp(0.0, 1.0);
        let width = if damage > 100.0 { 5.0 } else { 3.0 } + 5.0 * heavy;
        let length = ((w.def.velocity * w.def.duration.max(0.06)) as f32 * (1.0 + 1.4 * heavy)).clamp(10.0, 200.0);
        LaserShape { width, length, heavy }
    }
}

/// How big a shell is drawn (1 for a Bulldog's): by its blast and its damage, 0.6 for the
/// lightest guns to 2.2 for the heaviest (Big Bertha, the Intimidator, the Buzzsaw).
fn shell_size(w: &ta_sim::WeaponType) -> f32 {
    let blast = (w.aoe_radius.to_f32().max(1.0) / 48.0).sqrt();
    let punch = (w.def.default_damage as f32).max(1.0) / 120.0;
    (blast * punch.powf(0.2)).clamp(0.6, 2.2)
}

/// The projectiles to draw `alpha` of the way through the tick: those flying, and those that
/// ended in it until they get to where they hit (the world is drawn between the last tick and
/// this one, so their last stretch is still to be seen).
fn in_flight(sim: &Sim, alpha: f32) -> impl Iterator<Item = &ta_sim::Projectile> {
    sim.projectiles.iter().chain(sim.spent.iter().filter(move |(_, when)| alpha < when.to_f32()).map(|(p, _)| p))
}

/// How far a projectile has come from where it was fired, as drawn (`alpha` of the way from its
/// last tick to this one): a bolt's tail reaches back no further.
fn travelled(p: &ta_sim::Projectile, alpha: f32) -> f32 {
    (p.age as f32 - 1.0 + alpha).max(0.0) * Vec3::from_array(p.vel.to_f32()).length()
}

/// Blasts this big (px from the middle) look nuclear whatever they are: a nuclear missile's, a
/// fusion plant's or a Commander's death, a crawling bomb's.
const NUCLEAR_RADIUS: f32 = 240.0;
/// Blasts this big or more look nuclear when their data calls them so (see [`nuclear`]).
const NAMED_NUCLEAR_RADIUS: f32 = 128.0;

/// Whether a weapon's blast is drawn as a nuclear one (its flash, shockwaves and mushroom
/// cloud, all to its size): by its size alone from [`NUCLEAR_RADIUS`], or from
/// [`NAMED_NUCLEAR_RADIUS`] when its name, the name players see or its explosion's art says
/// nuke, nuclear or atomic. Total Mayhem's Orion drops `NUKEBOMB` (its art NUKEBOMB, "Nuclear
/// Bomb"), a blast of 225: under the size, and drawn as a very big ordinary one; its tactical
/// nukes are 190 to 200. TA's own Big Bertha, Intimidator and Buzzsaw shells burst in art named
/// NUKE1, but 40 to 60 across: never nuclear.
fn nuclear(w: &ta_sim::WeaponType) -> bool {
    nuclear_by(w.aoe_radius.to_f32(), [&w.def.name, &w.def.display_name, &w.def.explosion_gaf, &w.def.explosion_art])
}

/// [`nuclear`] by a blast's radius and its names (the weapon's, the one players see, its
/// explosion's art file and animation).
fn nuclear_by(radius: f32, names: [&str; 4]) -> bool {
    let named = || {
        names.iter().any(|s| {
            let s = s.to_ascii_lowercase();
            ["nuke", "nuclear", "atomic"].iter().any(|word| s.contains(word))
        })
    };
    radius >= NUCLEAR_RADIUS || radius >= NAMED_NUCLEAR_RADIUS && named()
}

/// How near (world px) another lightning bolt's middle must be to a bolt's to crowd it: about as
/// far as the bloom spreads a bolt's light at the distances battles are watched from.
const BOLT_CROWD_RADIUS: f32 = 160.0;
/// As many bolts as may stand together drawn each as a lone one is (a Zeus's, a pair of them).
const BOLT_ALONE: f32 = 3.0;
/// More than this many crowding a bolt draw it no fainter (and are not counted on).
const BOLT_CROWD_MOST: usize = 256;

/// How a lightning bolt is drawn among the `crowd` bolts (itself included) whose middles lie
/// within [`BOLT_CROWD_RADIUS`] of its own. Alone, or with a couple of others, as a bolt always
/// was: a glow round a hot core, crackling in two-tick strokes all its way. In a crowd (a line of
/// Tigers' five-bolt bursts, a battery of Zeuses firing up at aircraft) their glows, laid over one
/// another and bloomed, made a white wall: so each one's glow and core are fainter the more bolts
/// crowd it (their light together growing as the root of their number, not with it), and after
/// its first stroke a bolt shows in only some of its strokes, struck again in a new shape each
/// time: lightning flickering, not a curtain of light.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BoltLook {
    glow: f32,
    core: f32,
    /// The share of its strokes after the first it shows in.
    duty: f32,
    /// Whether it shows in this frame's stroke.
    shown: bool,
}

impl BoltLook {
    fn among(crowd: usize) -> Self {
        let k = (BOLT_ALONE / crowd.max(1) as f32).min(1.0);
        BoltLook { glow: k.sqrt(), core: k.powf(0.25), duty: (k * 1.5).sqrt().clamp(0.35, 1.0), shown: true }
    }

    /// As in `stroke` of projectile `id`: always in its first stroke, in others as its crackle
    /// draws.
    fn in_stroke(self, id: u32, stroke: u32) -> Self {
        BoltLook { shown: stroke == 0 || crackle(id, stroke, 97) <= self.duty, ..self }
    }
}

/// Where a lightning bolt is drawn from: the gun it left (its head now less its way since).
fn bolt_start(p: &ta_sim::Projectile) -> Vec3 {
    Vec3::from_array(p.pos.to_f32()) - Vec3::from_array(p.vel.to_f32()) * p.age as f32
}

/// Where a hit at `p` is seen, and the ground under it as it is drawn: one in a cliff's slope is on the rock that stands out
/// of it there, not inside it (crags.rs).
fn on_the_rock(sim: &Sim, mut p: Vec3) -> (Vec3, f32) {
    let ground = crate::scene::drawn_ground(&sim.world, p.x, p.z);
    let rock = crate::crags::over(Vec3::new(p.x, ground, p.z));
    if rock > 0.0 && p.y > ground - 8.0 {
        p.y = p.y.max(ground + rock);
    }
    (p, ground + rock)
}

/// Whether a unit that blows up at height `y`, over ground at `ground`, does so on it (setting it
/// alight and scorching it): not in the air, nor on water, whose level is `sea`.
fn on_the_ground(y: f32, ground: f32, sea: f32) -> bool {
    ground >= sea - 2.0 && y - ground < 12.0
}

/// A lightning bolt's crackle: a number in 0..1 for projectile `id`, its stroke (two ticks
/// long) and a slot, the same every frame of the stroke.
fn crackle(id: u32, stroke: u32, slot: u32) -> f32 {
    let mut h = id.wrapping_mul(0x9E37_79B9) ^ stroke.wrapping_mul(0x85EB_CA6B) ^ slot.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

#[cfg(test)]
mod burst_tests {
    use super::*;

    /// A unit that dies without a blast of its own sets the ground alight only where it stood on it:
    /// a seaplane shot down left its fire hanging in the air, a jammer ship one on open water.
    #[test]
    fn a_dead_units_fire_burns_only_on_the_ground() {
        assert!(on_the_ground(80.0, 78.0, 75.0), "a tank on land");
        assert!(on_the_ground(74.5, 74.0, 75.0), "one wading along the beach");
        assert!(!on_the_ground(190.0, 80.0, 75.0), "a seaplane over land");
        assert!(!on_the_ground(75.0, 20.0, 75.0), "a ship");
        assert!(!on_the_ground(185.0, 20.0, 75.0), "a seaplane over the sea");
        assert!(on_the_ground(3.0, 0.0, 0.0), "land on a map without water");
    }
}

#[cfg(test)]
mod scorch_tests {
    use super::*;

    /// A blast's mark is soot, not tiles: nowhere a step between neighbours that an eye would take for an edge, dark in the
    /// middle, gone before the picture's border, and ragged (as far out, not everywhere as dark).
    #[test]
    fn a_blasts_mark_has_no_squares_in_it() {
        let size = SCORCH_TEXELS;
        let pixels = scorch_pixels(size);
        let alpha = |x: u32, y: u32| pixels[((y * size + x) * 4 + 3) as usize];
        for y in 0..size {
            for x in 1..size {
                let step = alpha(x, y).abs_diff(alpha(x - 1, y)).max(alpha(y, x).abs_diff(alpha(y, x - 1)));
                assert!(step < 40, "a step of {step} at ({x}, {y})");
            }
        }
        assert!(alpha(size / 2, size / 2) > 170);
        assert!((0..size).all(|i| alpha(i, 0) == 0 && alpha(0, i) == 0 && alpha(i, size - 1) == 0 && alpha(size - 1, i) == 0));
        let round: Vec<u8> = (0..64)
            .map(|i| {
                let (s, c) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                let at = |k: f32| ((k * 0.55 + 1.0) * 0.5 * size as f32) as u32;
                alpha(at(c), at(s))
            })
            .collect();
        let (least, most) = (round.iter().min().unwrap(), round.iter().max().unwrap());
        assert!(most - least > 60, "a disc: {least}..{most}");
    }
}

#[cfg(test)]
mod dgun_trail_tests {
    use super::*;

    /// A D-gun's trail is burned a step apart all the way, as fast as the ball goes between frames,
    /// and nothing until it has gone a step.
    #[test]
    fn a_dgun_trail_is_burned_a_step_apart_all_the_way() {
        let (marks, end) = dgun_trail(Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), 9.0);
        assert!(marks.is_empty());
        assert_eq!(end, Vec3::ZERO, "the trail waits where it last burned");
        let (marks, end) = dgun_trail(Vec3::ZERO, Vec3::new(40.0, 0.0, 0.0), 9.0);
        assert_eq!(marks.len(), 4, "a fast frame leaves no gap");
        for (i, m) in marks.iter().enumerate() {
            assert!((m.x - 9.0 * (i + 1) as f32).abs() < 1e-4);
        }
        assert_eq!(end, marks[3]);
        // (Up a slope, measured along the ground's plan.)
        let (marks, _) = dgun_trail(Vec3::ZERO, Vec3::new(0.0, 30.0, 18.0), 9.0);
        assert_eq!(marks.len(), 2);
    }
}

#[cfg(test)]
mod nuclear_tests {
    use super::*;

    /// TA's own nuclear blasts by their size; a mod's smaller nuclear weapons by what their data
    /// calls them; never a shell whose art only happens to be named NUKE1, nor a big ordinary blast.
    #[test]
    fn a_blast_is_nuclear_by_its_size_or_its_names() {
        // TA: the nuclear missile and the fusion plant's death; a Commander's, by size alone.
        assert!(nuclear_by(256.0, ["NUCLEAR_MISSILE", "Nuclear Missile", "commboom", "commboom"]));
        assert!(nuclear_by(258.0, ["ATOMIC_BLAST", "Atomic Blast Weapon", "fx", "explode2"]));
        assert!(nuclear_by(475.0, ["COMMANDER_BLAST", "Commander Blast", "commboom", "commboom"]));
        // Total Mayhem: the Orion's bomb, its tactical nukes and its nuclear cannon.
        assert!(nuclear_by(225.0, ["NUKEBOMB", "Nuclear Bomb", "NUKEBOMB", "NUKEBOMB"]));
        assert!(nuclear_by(191.0, ["ARMSCUDD_ROCKET", "Tactical Nuke Rocket", "fx2", "explode8"]));
        assert!(nuclear_by(200.0, ["CORE_NUKECANNON", "Nuclear Cannon", "fx2", "explode8"]));
        // TA's Big Bertha, Intimidator and Buzzsaw burst in art named NUKE1: not nuclear.
        assert!(!nuclear_by(40.0, ["ARM_BERTHACANNON", "Bertha Cannon", "fx", "NUKE1"]));
        assert!(!nuclear_by(60.0, ["CORBUZZ_WEAPON", "Bertha Cannon", "fx", "NUKE1"]));
        // A factory's death, 200 across, is a very big ordinary blast.
        assert!(!nuclear_by(200.0, ["LARGE_BUILDING", "Large building", "fx", "explode2"]));
    }
}

#[cfg(test)]
mod missile_tests {
    use super::*;

    /// A missile's tail is where its body ends, not its flare piece (TA's exhaust cone), and its
    /// body is moved onto the flight's line: the Arm nuke's lies 6 px up and 5 to one side of its
    /// projectile's place, so a flame put there came out from under it.
    #[test]
    fn a_missiles_tail_is_its_bodys_end_on_the_flight_line() {
        let rest = vec![Mat4::IDENTITY, Mat4::from_translation(Vec3::new(0.0, 0.0, -15.0))];
        // The body: x 1..11, y 1..12, z -11..29; the flare behind it, z -50..-15.
        let body = [Vec3::new(1.0, 1.0, -11.0), Vec3::new(11.0, 12.0, 29.0), Vec3::new(6.0, 6.0, 0.0)].map(|v| (0, v));
        let flare = [Vec3::new(-1.0, -1.0, -35.0), Vec3::new(1.0, 1.0, 0.0)].map(|v| (1, v));
        let m = WeaponModel::new(0, rest.clone(), &["MissileOnly", "flare"], body.into_iter().chain(flare), false);
        assert_eq!(m.tail, -11.0, "the body's tail, not the flare's");
        assert_eq!(m.girth, 10.0);
        // The body's middle (6, 6.5) now on the line; the flare moved with it.
        assert_eq!(m.pieces[0].transform_point3(Vec3::new(6.0, 6.5, 0.0)), Vec3::ZERO);
        assert_eq!(m.pieces[1].transform_point3(Vec3::ZERO), Vec3::new(-6.0, -6.5, -15.0));
        assert!(m.pieces[1].transform_point3(Vec3::new(0.0, 0.0, -35.0)).distance(Vec3::new(-6.0, -6.5, -50.0)) < 1e-4, "its flare drawn whole");
        // With Reborn's flame, the flare is drawn shrunk to nothing.
        let m = WeaponModel::new(0, rest, &["MissileOnly", "flare"], body.into_iter().chain(flare), true);
        assert_eq!(m.tail, -11.0);
        assert!(m.pieces[1].transform_point3(Vec3::new(0.0, 0.0, -35.0)).distance(Vec3::new(-6.0, -6.5, -15.0)) < 0.01, "no flare");
        // A model of nothing but a flare is measured and drawn whole; one with nothing drawn keeps
        // the old place.
        let only = WeaponModel::new(0, vec![Mat4::IDENTITY], &["flare"], flare.map(|(_, v)| (0, v)).into_iter(), true);
        assert_eq!(only.tail, -35.0);
        assert!(only.pieces[0].transform_point3(Vec3::new(0.0, 0.0, -35.0)).z == -35.0);
        assert_eq!(WeaponModel::new(0, vec![Mat4::IDENTITY], &["base"], std::iter::empty(), true).tail, -6.0);
    }

    /// A projectile's model lies nose first along its flight with its top up, whichever way it
    /// flies (turned the shortest way from +z, one flying north was upside down); straight up, it
    /// faces the way it will turn over.
    #[test]
    fn a_missile_lies_along_its_flight_its_top_up() {
        let close = |a: Vec3, b: Vec3| a.distance(b) < 1e-4;
        for dir in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::new(1.0, -1.0, 0.3).normalize(), Vec3::new(-0.2, 0.7, -0.9).normalize()] {
            let q = flight_rotation(dir, Vec3::X);
            assert!(close(q * Vec3::Z, dir), "nose along {dir}");
            assert!((q * Vec3::Y).y > 0.0 && (q * Vec3::X).y.abs() < 1e-4, "top up, no roll, flying {dir}");
        }
        // Straight up, headed east: its belly (-y) faces the way it turns over, east.
        let q = flight_rotation(Vec3::Y, Vec3::new(500.0, -700.0, 0.0));
        assert!(close(q * Vec3::Z, Vec3::Y));
        assert!(close(q * Vec3::NEG_Y, Vec3::X), "{}", q * Vec3::NEG_Y);
        // ...and just turning over that way, the same.
        let q2 = flight_rotation(Vec3::new(0.05, 1.0, 0.0).normalize(), Vec3::new(500.0, -700.0, 0.0));
        assert!((q * Vec3::NEG_Y).distance(q2 * Vec3::NEG_Y) < 0.06);
    }
}

#[cfg(test)]
mod bolt_tests {
    use super::*;

    /// A lone bolt, or two or three together (a Zeus's, the Commander's), is drawn as one always
    /// was: whole, in every stroke. A crowd's bolts are fainter the more crowd them, their light
    /// together growing as the root of their number, and show in fewer strokes (never under a
    /// third of them), but always in their first.
    #[test]
    fn a_lone_bolt_is_drawn_whole_and_a_crowd_fainter_and_flickering() {
        let full = BoltLook { glow: 1.0, core: 1.0, duty: 1.0, shown: true };
        for crowd in [0, 1, 2, 3] {
            assert_eq!(BoltLook::among(crowd), full, "{crowd} bolts");
        }
        let mut last = full;
        for crowd in [4, 8, 20, 50, 100, 256] {
            let look = BoltLook::among(crowd);
            assert!(look.glow < last.glow && look.core < last.core && look.duty <= last.duty, "{crowd} bolts: {look:?}");
            assert!(look.duty >= 0.35);
            // (Their glows together: the root of their number, three alone's worth at most.)
            let together = look.glow * crowd as f32;
            assert!((together - (BOLT_ALONE * crowd as f32).sqrt()).abs() < 1e-3, "{crowd} bolts: {together}");
            last = look;
        }
        let crowded = BoltLook::among(100);
        assert!((0..50).all(|id| crowded.in_stroke(id, 0).shown), "every bolt strikes first");
        let shown = (0..2000u32).filter(|&i| crowded.in_stroke(i % 50, 1 + i / 50).shown).count() as f32 / 2000.0;
        assert!((shown - crowded.duty).abs() < 0.05, "shows in about {} of its strokes, not {shown}", crowded.duty);
        assert!((0..2000u32).all(|i| full.in_stroke(i % 50, 1 + i / 50).shown), "a lone bolt shows in every stroke");
    }
}

#[cfg(test)]
mod contact_tests {
    use super::*;

    /// A piece thrown off 20 under a sea at 100, or off the ground (`under`: none).
    fn thrown(under: Option<f32>) -> Debris {
        Debris {
            model: 0,
            piece: 0,
            matrix: Mat4::ZERO,
            surface: std::sync::Arc::new(crate::scene::PieceSurface { points: Box::new([Vec3::ZERO]), radius: 6.0 }),
            pos: Vec3::Y * 80.0,
            vel: Vec3::Y * 270.0,
            heading: 0.0,
            axis: Vec3::X,
            spin: 3.0,
            angle: 0.0,
            start: 0.0,
            flags: FIRE,
            landed: None,
            trail: 0.0,
            team: 0,
            damage: 0.0,
            under,
        }
    }

    #[test]
    fn a_submarine_s_pieces_stay_under_the_water_and_sink() {
        let highest = |under| {
            let mut d = thrown(under);
            let top = (0..120).map(|_| { d.fly(1.0 / 30.0); d.pos.y }).fold(f32::MIN, f32::max);
            (top, d.pos.y)
        };
        let (top, end) = highest(Some(100.0));
        assert!(top <= 94.0, "even thrown up hard it stays under the water, not up to {top}");
        assert!(end < 80.0, "and sinks: {end}");
        assert!(highest(None).0 > 200.0, "off the ground it flies as ever");
    }

    #[test]
    fn debris_ground_contact_uses_the_tumbled_mesh_not_its_pivot_or_box() {
        // A gun with its pivot outside the mesh, and a diagonal face whose bounding box
        // has empty corners. Rotating that box would itself make a floating contact.
        let points = [Vec3::new(10.0, 0.0, -2.0), Vec3::new(20.0, 4.0, -2.0), Vec3::new(12.0, 6.0, 2.0)];
        let rotation = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let (old_gap, _) = debris_contact(&points, rotation, |_, _| 0.0);
        assert!((old_gap - 10.0).abs() < 1e-4, "stopping this pivot on the floor leaves the entire gun floating");

        for angle in [0.0, 0.4, 1.5, 2.8, 4.9] {
            let matrix = Mat4::from_translation(Vec3::new(40.0, -30.0, 60.0))
                * Mat4::from_rotation_y(0.7) * Mat4::from_rotation_z(angle);
            for slope in [0.0, 0.35, -0.4] {
                let ground = |x: f32, z: f32| 12.0 + x * slope - z * slope * 0.5;
                let (clearance, _) = debris_contact(&points, matrix, ground);
                let seated = Mat4::from_translation(-Vec3::Y * clearance) * matrix;
                let (gap, point) = debris_contact(&points, seated, ground);
                assert!(gap.abs() < 1e-4, "the visible mesh must touch the slope: {gap}");
                assert!((point.y - ground(point.x, point.z)).abs() < 1e-4);
                for vertex in points {
                    let p = seated.transform_point3(vertex);
                    assert!(p.y >= ground(p.x, p.z) - 1e-4, "a fragment vertex went underground");
                }
            }
        }
    }
}
