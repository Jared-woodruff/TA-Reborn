//! What stands and lies on a battlefield and stays as it is, kept on the graphics card: its trees,
//! rocks and plants, each with its painting, its painted shadow and the 3D model that stands in
//! for it close by (see [`crate::foliage`]).
//!
//! A big map has fifty thousand of them, half of them in view at once. Handed to the card anew for
//! every frame they took longer to prepare than all the units of a battle, though nothing about
//! them had changed but how far off the eye was. So the game hands them over once
//! ([`crate::Renderer::keep_features`]) and from then on says only what happens to one: one that
//! catches fire, is felled or cleared away is struck out (the game draws it itself from then on, as
//! it does whatever burns, moves or was not there at the start), one whose ground was levelled is
//! placed again.
//!
//! What does change from frame to frame is worked out where it is drawn. How far a painting has
//! handed over to its model ([`HandOver`]), the sprites' shader finds for the painting and its
//! shadow (`handed_over` in sprite.wgsl) and [`KeptFeatures::see`] for the model: the same 256ths.
//!
//! In the card's buffers they lie by squares of the map ([`SQUARE`]), row by row: what a view sees
//! of them is a few stretches of each buffer.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
use rayon::prelude::*;

use crate::foliage::{FoliageInstance, FoliageModelId, Planted};
use crate::gpu::CheckedBufferInit;
use crate::occlusion::{Occluder, Region};
use crate::sprites::{FrameInfo, LaidCell, SpriteInstance, cells_under};

/// The side (world units) of a square of the map whose features lie together in the buffers.
const SQUARE: f32 = 512.0;

/// The most cells of the ground the flat pictures of a map are laid on (64 MB of them): a map with
/// a hundred thousand features comes to a million.
const MOST_CELLS: usize = 1 << 23;

/// So many models to weigh in a frame that every core takes a part of them.
const MANY: usize = 1024;

/// No slot, no feature.
const NONE: u32 = u32::MAX;

/// On-screen heights (pixels) above which a model is drawn at its finer levels of detail, and
/// between which it takes over from the painting.
const LOD0_PIXELS: f32 = 240.0;
const LOD1_PIXELS: f32 = 70.0;
const MODEL_PIXELS: (f32, f32) = (10.0, 16.0);
/// So many times as tall as it is does a building count for its level of detail.
const BUILDINGS_FINER: f32 = 1.6;
/// Each model takes over from its painting at its own point of the camera's way down
/// ([`FoliageView::close`]) and of its size on the screen, over this much of the way: the forest
/// turns over tree by tree, never all of it half drawn at once. (The shader's too: sprite.wgsl.)
const HANDOVER_SPAN: f32 = 0.06;

/// The level of detail of a model so many `pixels` tall. Adjacent meshes blend across a band of
/// screen sizes rather than changing a tree's whole crown on one frame as the camera passes it.
/// Outside the bands only one mesh is drawn.
pub fn foliage_detail(pixels: f32) -> f32 {
    2.0 - smoothstep(LOD1_PIXELS * 0.9, LOD1_PIXELS * 1.1, pixels) - smoothstep(LOD0_PIXELS * 0.9, LOD0_PIXELS * 1.1, pixels)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How the 3D trees and rocks are seen this frame: from where, how close the camera is to show
/// them at all (0 only TA's paintings, 1 the models wherever they are big enough), and how many
/// pixels on the screen a world unit is one unit away (at `d` units, `scale / d`).
#[derive(Clone, Copy, Debug, Default)]
pub struct FoliageView {
    pub eye: Vec3,
    pub close: f32,
    /// As `close`, for the plants on the ground: taken over only as close as with medium effects
    /// (from further their few leaves would be flat green squares).
    pub close_flat: f32,
    /// As `close`, for a city's buildings, which are their models from any height.
    pub close_built: f32,
    pub scale: f32,
    /// The view's clip planes (x, y, z, w: inside where `xyz . p + w >= 0`), to skip the models
    /// out of sight.
    pub planes: [Vec4; 6],
    /// The sea level, when the water mirrors the world (a tree out of sight may show in it).
    pub mirror: Option<f32>,
    /// Direction towards this frame's sun or moon, when shadows are enabled.
    pub light: Option<Vec3>,
}

/// Where a model shows (bits, see [`FoliageView::ways`]): in the picture itself; mirrored in the
/// water; and among those that cast shadows, which is every one that shows in any way, if only by
/// its shadow.
pub(crate) const IN_VIEW: u8 = 1;
pub(crate) const IN_WATER: u8 = 2;
pub(crate) const IN_SHADOW: u8 = 4;

impl FoliageView {
    /// How close the camera is to show the models of each of [`Stands`].
    fn closes(&self) -> [f32; 3] {
        [self.close, self.close_flat, self.close_built]
    }

    /// Whether a sphere (`centre`, `radius`) may be in sight.
    pub fn sees(&self, centre: Vec3, radius: f32) -> bool {
        self.planes.iter().all(|p| p.truncate().dot(centre) + p.w >= -radius)
    }

    /// Whether a model (`centre`, `radius`, `height` tall) may show: itself, its shadow, or its
    /// reflection in the water.
    pub fn shows(&self, centre: Vec3, radius: f32, height: f32) -> bool {
        self.ways(centre, radius, height) != 0
    }

    /// The ways a model (`centre`, `radius`, `height` tall) may show ([`IN_VIEW`]...; 0: none).
    fn ways(&self, centre: Vec3, radius: f32, height: f32) -> u8 {
        let mut ways = 0;
        if self.sees(centre, radius) {
            ways |= IN_VIEW | IN_SHADOW;
        }
        if self.mirror.is_some_and(|sea| self.sees(Vec3::new(centre.x, 2.0 * sea - centre.y, centre.z), radius)) {
            ways |= IN_WATER | IN_SHADOW;
        }
        let shadow = |light: Vec3| {
            // A long dawn/dusk shadow can enter the view while its tree is far outside it.
            // Test the swept sphere along the shadow, conservatively down to height zero.
            let end = centre - crate::camera::shadow_caster_offset(light, centre.y + height * 0.5);
            self.planes.iter().all(|p| p.truncate().dot(centre).max(p.truncate().dot(end)) + p.w >= -radius)
        };
        if ways == 0 && self.light.is_some_and(shadow) {
            ways = IN_SHADOW;
        }
        ways
    }

    /// The ways anything in a box may show, as [`FoliageView::ways`].
    fn ways_in(&self, of: &Reach) -> u8 {
        let mut ways = 0;
        if of.in_sight(&self.planes) {
            ways |= IN_VIEW | IN_SHADOW;
        }
        if self.mirror.is_some_and(|sea| Reach { min: Vec3::new(of.min.x, 2.0 * sea - of.max.y, of.min.z), max: Vec3::new(of.max.x, 2.0 * sea - of.min.y, of.max.z) }.in_sight(&self.planes)) {
            ways |= IN_WATER | IN_SHADOW;
        }
        if ways == 0 && self.light.is_some_and(|light| of.swept(-crate::camera::shadow_caster_offset(light, of.max.y)).in_sight(&self.planes)) {
            ways = IN_SHADOW;
        }
        ways
    }
}

/// The clip planes of a view-projection matrix (depth 0..1), normalised.
pub fn clip_planes(m: glam::Mat4) -> [Vec4; 6] {
    let r = [m.row(0), m.row(1), m.row(2), m.row(3)];
    [r[3] + r[0], r[3] - r[0], r[3] + r[1], r[3] - r[1], r[2], r[3] - r[2]].map(|p| p / p.truncate().length().max(1e-9))
}

/// What a model stands in for, by how close the camera has to be for it to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stands {
    /// A tree, a rock, a machine ([`FoliageView::close`]).
    #[default]
    Scenery,
    /// A plant on the ground ([`FoliageView::close_flat`]).
    Plant,
    /// A city's building ([`FoliageView::close_built`]).
    Building,
}

/// How a feature's painting hands over to the 3D model standing in for it as the camera comes
/// close (`HandOver` in sprite.wgsl): from both, the eye's distance to the same point.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct HandOver {
    /// The model's middle (world units).
    pub middle: [f32; 3],
    /// Its greater size, height or width (world units; 0: there is no model, the painting stays).
    pub size: f32,
    /// Its own point of the camera's way down ([`FoliageView::close`]) and of its size on the
    /// screen (pixels), round which it takes over.
    at: f32,
    size_at: f32,
    /// Which of [`Stands`] it is: 0, 1, 2.
    stands: f32,
    /// The painting's pictures shown in turn, ten a second: how many (the low 16 bits; 0: the one
    /// it has), and which of them comes first (the high ones).
    frames: u32,
}

impl HandOver {
    /// That to a model `size` big whose middle is at `middle`, standing in for what `stands` there, on a
    /// place whose hash is `place` (it says when: every tree at its own moment).
    pub fn new(middle: Vec3, size: f32, stands: Stands, place: u32) -> HandOver {
        HandOver {
            middle: middle.to_array(),
            size,
            at: 0.05 + 0.9 * ((place >> 16) & 255) as f32 / 255.0,
            size_at: MODEL_PIXELS.0 + (MODEL_PIXELS.1 - MODEL_PIXELS.0) * ((place >> 24) & 255) as f32 / 255.0,
            stands: stands as u8 as f32,
            frames: 0,
        }
    }

    /// What a mark on the ground has in its place (see [`crate::marks`]): when it was made, how long it
    /// lasts, and to which power of what is left of that time it fades.
    pub(crate) fn fading(born: f32, life: f32, power: f32) -> HandOver {
        HandOver { middle: [born, life, power], ..HandOver::default() }
    }

    /// The same of a painting that shows `count` pictures in turn, `first` before the others (0, 0:
    /// it is still).
    pub(crate) fn in_turn(self, count: u16, first: u16) -> HandOver {
        HandOver { frames: count as u32 | (first as u32) << 16, ..self }
    }

    /// How many pixels tall (or wide) the model is on the screen.
    pub fn pixels(&self, view: &FoliageView) -> f32 {
        self.size * view.scale / Vec3::from(self.middle).distance(view.eye).max(1.0)
    }

    /// The level of detail of the model so many `pixels` tall ([`foliage_detail`]): a building's windows
    /// and ledges are small for its size, and wanted from further.
    pub fn detail(&self, pixels: f32) -> f32 {
        foliage_detail(if self.stands as usize == Stands::Building as usize { pixels * BUILDINGS_FINER } else { pixels })
    }

    /// How much of the feature the model has taken over (0..1), so many `pixels` tall. In 256ths:
    /// the painting's share, 1 - this, then gives back exactly this, and the two take
    /// complementary samples (see `handover_mask` in common.wgsl).
    pub fn shown(&self, view: &FoliageView, pixels: f32) -> f32 {
        let close = view.closes()[self.stands as usize];
        let t = smoothstep(self.at - HANDOVER_SPAN * 0.5, self.at + HANDOVER_SPAN * 0.5, close) * smoothstep(self.size_at - 1.0, self.size_at + 1.0, pixels);
        (t * 256.0).round() / 256.0
    }
}

/// How a kept feature's painting is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painted {
    /// Flat on the ground, among the decals (a ground plant, a crater).
    Flat,
    /// Painted lying (see [`crate::sprites::painted_lying`]), laid on the ground.
    Lying,
    /// Standing (a tree, a rock).
    Standing,
}

/// What the picture has of one feature for as long as nothing happens to it.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    /// Its number in the battle, by which it is struck out or placed again.
    pub index: u32,
    /// Where it stands (world xz).
    pub at: [f32; 2],
    /// Its painted shadow on the ground.
    pub shadow: Option<SpriteInstance>,
    pub painting: Option<(SpriteInstance, Painted)>,
    /// A standing painting's pictures shown in turn, ten a second: how many (they lie one after
    /// another in the atlas), and which of them comes first. (0, 0) for a painting that is still.
    pub frames: (u16, u16),
    /// How the shadow and the painting hand over to its model, if one stands in for them.
    pub over: Option<HandOver>,
    /// That model (or models, for what is laid along its painting's lines): their places in
    /// [`Features::models`].
    pub models: Range<u32>,
    /// How far round `over`'s middle they reach, and how tall they stand (the middle no further up
    /// than that).
    pub radius: f32,
    pub height: f32,
}

/// The features to keep, and their models.
#[derive(Clone, Debug, Default)]
pub struct Features {
    pub list: Vec<Kept>,
    pub models: Vec<(FoliageModelId, FoliageInstance)>,
}

impl Features {
    /// All of `parts`, one after another.
    pub fn joined(parts: Vec<Features>) -> Features {
        let mut all = Features { list: Vec::with_capacity(parts.iter().map(|p| p.list.len()).sum()), models: Vec::with_capacity(parts.iter().map(|p| p.models.len()).sum()) };
        for part in parts {
            let base = all.models.len() as u32;
            all.models.extend(part.models);
            all.list.extend(part.list.into_iter().map(|k| Kept { models: k.models.start + base..k.models.end + base, ..k }));
        }
        all
    }
}

/// The box round what a square's features show.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    min: Vec3,
    max: Vec3,
}

impl Reach {
    const NOTHING: Reach = Reach { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };

    /// Takes in what stands at `at` (world xz) on ground between `heights`: `round` it any way, and
    /// `up` from its foot.
    fn grow(&mut self, at: Vec2, heights: [f32; 2], round: f32, up: f32) {
        self.min = self.min.min(Vec3::new(at.x - round, heights[0] - round, at.y - round));
        self.max = self.max.max(Vec3::new(at.x + round, heights[1] + up + round, at.y + round));
    }

    /// Whether any of it may be in sight of these clip planes.
    fn in_sight(&self, planes: &[Vec4; 6]) -> bool {
        // (The corner furthest along each plane's way in.)
        planes.iter().all(|p| {
            let n = p.truncate();
            (n * self.min).max(n * self.max).element_sum() + p.w >= 0.0
        })
    }

    /// The box round it as it moves by `way`.
    fn swept(&self, way: Vec3) -> Reach {
        Reach { min: self.min.min(self.min + way), max: self.max.max(self.max + way) }
    }

    /// How far off (at least 1) its nearest and its furthest point are from `eye`.
    fn distances(&self, eye: Vec3) -> (f32, f32) {
        let near = (eye.clamp(self.min, self.max) - eye).length();
        let far = (eye - self.min).abs().max((eye - self.max).abs()).length();
        (near.max(1.0), far.max(1.0))
    }
}

/// Between what bounds a square's hand-overs lie: whether all of them are over, or none has begun,
/// is told without looking at each.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    /// `HandOver::at`, of each of [`Stands`]: the least and the greatest.
    at: [[f32; 2]; 3],
    size: [f32; 2],
    size_at: [f32; 2],
}

impl Bounds {
    const NOTHING: Bounds = {
        let none = [f32::INFINITY, f32::NEG_INFINITY];
        Bounds { at: [none; 3], size: none, size_at: none }
    };

    fn add(&mut self, over: &HandOver) {
        let widen = |b: &mut [f32; 2], v: f32| *b = [b[0].min(v), b[1].max(v)];
        widen(&mut self.at[over.stands as usize], over.at);
        widen(&mut self.size, over.size);
        widen(&mut self.size_at, over.size_at);
    }

    /// Whether every one of them is over, none of them further than `far` from the eye.
    fn all_over(&self, view: &FoliageView, far: f32) -> bool {
        let close = view.closes();
        (0..3).all(|k| close[k] >= self.at[k][1] + HANDOVER_SPAN * 0.5) && self.size[0] * view.scale / far >= self.size_at[1] + 1.0
    }

    /// Whether none of them has begun, none of them nearer than `near`.
    fn none_begun(&self, view: &FoliageView, near: f32) -> bool {
        let close = view.closes();
        (0..3).all(|k| close[k] <= self.at[k][0] - HANDOVER_SPAN * 0.5) || self.size[1] * view.scale / near <= self.size_at[0] - 1.0
    }
}

/// The lists of pictures, in the order they lie in the buffer: what lies among the decals (shadows
/// and flat paintings), what is painted lying, what stands, and of it the rock under the classic
/// camera (see [`SpriteInstance::rock`]).
const DECALS: usize = 0;
const LYING: usize = 1;
const STANDING: usize = 2;
const ROCKS: usize = 3;
const LISTS: usize = 4;

/// A square's stretch of a list: first what never hands over to a model, then what does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stretch {
    first: u32,
    handing: u32,
    end: u32,
}

impl Stretch {
    /// What there is to draw of it, everything that hands over being `over` or not.
    fn left(&self, over: bool) -> Range<u32> {
        self.first..if over { self.handing } else { self.end }
    }
}

/// A square of the map: where what stands in it lies in the buffers.
#[derive(Clone, Debug)]
struct Square {
    reach: Reach,
    bounds: Bounds,
    pictures: [Stretch; LISTS],
    /// The ground's cells under its decals and under what is painted lying.
    cells: [Stretch; 2],
    /// Its standing paintings' shade where they meet the ground.
    occluders: Range<u32>,
    looks: Range<u32>,
}

/// What a feature's models are weighed by in every frame.
#[derive(Clone, Copy, Debug)]
struct Look {
    over: HandOver,
    radius: f32,
    height: f32,
    /// Its models in the buffer.
    first: u32,
    count: u32,
}

/// Where one feature lies in the buffers: its shadow, its painting, its painting's shade, and its
/// place among the looks ([`NONE`] for what it does not have).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slots {
    shadow: u32,
    painting: u32,
    occluder: u32,
    look: u32,
}

/// What the processor keeps of them: where everything lies, and what the models are weighed by.
#[derive(Debug, Default)]
struct Table {
    squares: Vec<Square>,
    looks: Vec<Look>,
    /// Each model in the buffer: which it is, and its shade on the ground in `shades`, if a rock's
    /// or a vehicle's ([`NONE`]).
    models: Vec<(FoliageModelId, u32)>,
    shades: Vec<Occluder>,
    /// Each feature's place in `slots`, by its number in the battle ([`NONE`]: not kept).
    place: Vec<u32>,
    slots: Vec<Slots>,
}

/// What the card's buffers are filled with.
#[derive(Debug, Default)]
struct Records {
    pictures: Vec<SpriteInstance>,
    overs: Vec<HandOver>,
    cells: Vec<LaidCell>,
    models: Vec<Planted>,
    occluders: Vec<Occluder>,
}

/// One square's part of all that, its places counted from its own beginnings.
struct Part {
    reach: Reach,
    bounds: Bounds,
    pictures: [Vec<SpriteInstance>; LISTS],
    overs: [Vec<HandOver>; LISTS],
    /// How many of each list, the first of them, never hand over.
    steady: [u32; LISTS],
    cells: [Vec<LaidCell>; 2],
    steady_cells: [u32; 2],
    occluders: Vec<Occluder>,
    looks: Vec<Look>,
    models: Vec<(FoliageModelId, u32)>,
    planted: Vec<Planted>,
    shades: Vec<Occluder>,
    /// Each feature's number, its painting's list and its slots.
    slots: Vec<(u32, usize, Slots)>,
}

/// What they are laid out over: the pictures' frames, the map's size in cells and the heights its
/// ground lies between (however it is levelled: nothing that stands on it is looked for anywhere
/// else), and whether what lies on the ground is laid on its cells (the perspective camera) or
/// drawn flat (TA's).
#[derive(Clone, Copy)]
pub(crate) struct Ground<'a> {
    pub frames: &'a [FrameInfo],
    pub cells: [u32; 2],
    pub heights: [f32; 2],
    pub draped: bool,
}

/// What darkens the ground: a standing painting, by its record, and a model.
pub(crate) struct Shades<P, M> {
    pub painting: P,
    pub model: M,
}

fn lay_out_square<P, M>(members: &[u32], features: &Features, ground: Ground, shades: &Shades<P, M>) -> Part
where
    P: Fn(&SpriteInstance) -> Option<Occluder>,
    M: Fn(FoliageModelId, &FoliageInstance) -> Option<Occluder>,
{
    let mut part = Part {
        reach: Reach::NOTHING,
        bounds: Bounds::NOTHING,
        pictures: Default::default(),
        overs: Default::default(),
        steady: [0; LISTS],
        cells: Default::default(),
        steady_cells: [0; 2],
        occluders: Vec::new(),
        looks: Vec::new(),
        models: Vec::new(),
        planted: Vec::new(),
        shades: Vec::new(),
        slots: Vec::with_capacity(members.len()),
    };
    let everywhere = (Vec2::splat(-1e9), Vec2::splat(1e9));
    // (What never hands over first, each time in the features' own order: a shadow over what was
    // there before it, a flat painting over its own shadow.)
    for handing in [false, true] {
        for &member in members {
            let kept = &features.list[member as usize];
            if kept.over.is_some_and(|o| o.size > 0.0) != handing {
                continue;
            }
            let over = kept.over.unwrap_or_default();
            let mut slots = Slots { shadow: NONE, painting: NONE, occluder: NONE, look: NONE };
            let mut painted = DECALS;
            let shadow = kept.shadow.map(|s| (s, DECALS, (0, 0)));
            let painting = kept.painting.map(|(s, how)| {
                let list = match how {
                    Painted::Flat => DECALS,
                    Painted::Lying => LYING,
                    Painted::Standing if s.is_rock() => ROCKS,
                    Painted::Standing => STANDING,
                };
                (s, list, if how == Painted::Standing { kept.frames } else { (0, 0) })
            });
            for (own, (picture, list, frames)) in [(false, shadow), (true, painting)].into_iter().filter_map(|(own, p)| Some((own, p?))) {
                let Some(frame) = ground.frames.get(picture.frame as usize) else { continue };
                let slot = part.pictures[list].len() as u32;
                part.pictures[list].push(picture);
                part.overs[list].push(over.in_turn(frames.0, frames.1));
                if own {
                    (slots.painting, painted) = (slot, list);
                } else {
                    slots.shadow = slot;
                }
                // How far from its anchor it reaches any way.
                let [w, h, x, y] = frame.geom;
                let radius = x.abs().max((w - x).abs()).hypot(y.abs().max((h - y).abs())) * picture.params[1].abs();
                let at = Vec2::new(picture.pos[0], picture.pos[2]);
                if list == STANDING || list == ROCKS {
                    // (Its crown bent by the wind.)
                    part.reach.grow(at, ground.heights, radius * 1.15 + 4.0, 0.0);
                    if let Some(shade) = (shades.painting)(&picture) {
                        slots.occluder = part.occluders.len() as u32;
                        part.reach.grow(Vec2::from(shade.center), ground.heights, shade.reach(), 0.0);
                        part.occluders.push(shade);
                    }
                } else {
                    part.reach.grow(at, ground.heights, radius, 0.0);
                    if ground.draped {
                        let cells = &mut part.cells[list];
                        cells_under(&picture, frame, ground.cells, everywhere, |x, z| cells.push(LaidCell { sprite: slot, cell: x | z << 16 }));
                    }
                }
            }
            if !kept.models.is_empty() && over.size > 0.0 {
                slots.look = part.looks.len() as u32;
                part.looks.push(Look { over, radius: kept.radius, height: kept.height, first: part.planted.len() as u32, count: kept.models.len() as u32 });
                for (model, instance) in &features.models[kept.models.start as usize..kept.models.end as usize] {
                    let shade = (shades.model)(*model, instance).map_or(NONE, |shade| {
                        part.shades.push(shade);
                        part.shades.len() as u32 - 1
                    });
                    part.models.push((*model, shade));
                    part.planted.push(Planted::from(instance));
                }
            }
            if over.size > 0.0 {
                part.reach.grow(Vec2::new(over.middle[0], over.middle[2]), ground.heights, kept.radius, kept.height);
                part.bounds.add(&over);
            }
            part.slots.push((kept.index, painted, slots));
        }
        if !handing {
            for list in 0..LISTS {
                part.steady[list] = part.pictures[list].len() as u32;
            }
            for list in 0..2 {
                part.steady_cells[list] = part.cells[list].len() as u32;
            }
        }
    }
    part
}

/// Lays the features out by squares: what the card is given of them, and where it lies there.
fn lay_out<P, M>(features: &Features, ground: Ground, shades: &Shades<P, M>) -> (Table, Records)
where
    P: Fn(&SpriteInstance) -> Option<Occluder> + Sync,
    M: Fn(FoliageModelId, &FoliageInstance) -> Option<Occluder> + Sync,
{
    // The squares, row by row, each one's features in their order.
    let square = |k: &Kept| {
        let at = |v: f32| (v / SQUARE).floor().clamp(0.0, 65535.0) as u32;
        at(k.at[1]) << 16 | at(k.at[0])
    };
    let mut order: Vec<(u32, u32)> = features.list.iter().enumerate().map(|(i, k)| (square(k), i as u32)).collect();
    order.par_sort_unstable();
    let members: Vec<u32> = order.iter().map(|&(_, i)| i).collect();
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (i, (key, _)) in order.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if order[run.start].0 == *key => run.end = i + 1,
            _ => runs.push(i..i + 1),
        }
    }
    let parts: Vec<Part> = runs.into_par_iter().map(|run| lay_out_square(&members[run], features, ground, shades)).collect();

    // Where each list begins in the buffer, and in it each square's part.
    let mut begins = [0u32; LISTS];
    let mut end = 0;
    for list in 0..LISTS {
        begins[list] = end;
        end += parts.iter().map(|p| p.pictures[list].len() as u32).sum::<u32>();
    }
    let mut cells_begin = [0u32; 2];
    cells_begin[1] = parts.iter().map(|p| p.cells[0].len() as u32).sum();
    let mut table = Table { place: vec![NONE; features.list.iter().map(|k| k.index as usize + 1).max().unwrap_or(0)], slots: Vec::with_capacity(features.list.len()), ..Default::default() };
    let (mut looks, mut models, mut occluders, mut shades_so_far) = (0u32, 0u32, 0u32, 0u32);
    for part in &parts {
        let mut pictures = [Stretch::default(); LISTS];
        for list in 0..LISTS {
            let (first, count) = (begins[list], part.pictures[list].len() as u32);
            pictures[list] = Stretch { first, handing: first + part.steady[list], end: first + count };
            begins[list] += count;
        }
        let mut cells = [Stretch::default(); 2];
        for list in 0..2 {
            let (first, count) = (cells_begin[list], part.cells[list].len() as u32);
            cells[list] = Stretch { first, handing: first + part.steady_cells[list], end: first + count };
            cells_begin[list] += count;
        }
        for &(index, painted, own) in &part.slots {
            let from = |base: u32, slot: u32| if slot == NONE { NONE } else { base + slot };
            table.place[index as usize] = table.slots.len() as u32;
            table.slots.push(Slots {
                shadow: from(pictures[DECALS].first, own.shadow),
                painting: from(pictures[painted].first, own.painting),
                occluder: from(occluders, own.occluder),
                look: from(looks, own.look),
            });
        }
        table.looks.extend(part.looks.iter().map(|l| Look { first: l.first + models, ..*l }));
        table.models.extend(part.models.iter().map(|&(model, shade)| (model, if shade == NONE { NONE } else { shade + shades_so_far })));
        table.shades.extend_from_slice(&part.shades);
        table.squares.push(Square {
            reach: part.reach,
            bounds: part.bounds,
            pictures,
            cells,
            occluders: occluders..occluders + part.occluders.len() as u32,
            looks: looks..looks + part.looks.len() as u32,
        });
        looks += part.looks.len() as u32;
        models += part.planted.len() as u32;
        occluders += part.occluders.len() as u32;
        shades_so_far += part.shades.len() as u32;
    }
    // (Tens of megabytes: each buffer's on a core of its own.)
    let laid = || {
        let mut cells = Vec::with_capacity(cells_begin[1] as usize);
        for list in 0..2 {
            for (part, square) in parts.iter().zip(&table.squares) {
                let first = square.pictures[list].first;
                cells.extend(part.cells[list].iter().map(|c| LaidCell { sprite: c.sprite + first, ..*c }));
            }
        }
        cells
    };
    let ((pictures, overs), (cells, (models, occluders))) = rayon::join(
        || rayon::join(|| (0..LISTS).flat_map(|list| parts.iter().map(move |p| p.pictures[list].as_slice())).collect::<Vec<_>>().concat(), || (0..LISTS).flat_map(|list| parts.iter().map(move |p| p.overs[list].as_slice())).collect::<Vec<_>>().concat()),
        || rayon::join(laid, || rayon::join(|| parts.iter().map(|p| p.planted.as_slice()).collect::<Vec<_>>().concat(), || parts.iter().map(|p| p.occluders.as_slice()).collect::<Vec<_>>().concat())),
    );
    (table, Records { pictures, overs, cells, models, occluders })
}

/// A model seen in a frame: its place in the buffer, which it is, the ways it shows
/// ([`IN_VIEW`]...), its level of detail and how much of the feature it has taken over.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub slot: u32,
    pub model: FoliageModelId,
    pub ways: u8,
    pub detail: f32,
    pub fade: f32,
}

/// What a picture draws of them: stretches of the buffers. (The decals and what is painted lying by
/// the ground's cells they lie on; under the classic camera the decals by their own places.)
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Draws {
    pub decals: Vec<Range<u32>>,
    pub lying: Vec<Range<u32>>,
    pub standing: Vec<Range<u32>>,
    pub rocks: Vec<Range<u32>>,
    /// The standing ones mirrored in the water.
    pub mirrored: Vec<Range<u32>>,
    /// The standing ones' shade on the ground.
    pub occluders: Vec<Range<u32>>,
}

/// Adds a stretch to those to draw, joined to the last where it goes on from it.
fn join(stretches: &mut Vec<Range<u32>>, next: Range<u32>) {
    if next.is_empty() {
        return;
    }
    match stretches.last_mut() {
        Some(last) if last.end == next.start => last.end = next.end,
        _ => stretches.push(next),
    }
}

impl Table {
    /// The feature's slots, if it is kept: it is not from then on.
    fn take(&mut self, index: u32) -> Option<Slots> {
        let place = self.place.get_mut(index as usize)?;
        let slots = self.slots.get(*place as usize).copied()?;
        *place = NONE;
        if let Some(look) = self.looks.get_mut(slots.look as usize) {
            // (No size, no pixels: never shown.)
            look.over.size = 0.0;
        }
        Some(slots)
    }

    /// The models seen from `view`.
    fn see(&self, view: &FoliageView) -> Vec<Seen> {
        if view.closes().iter().all(|&c| c <= 0.0) {
            return Vec::new();
        }
        let squares: Vec<&Square> = self
            .squares
            .iter()
            .filter(|s| !s.looks.is_empty() && !s.bounds.none_begun(view, s.reach.distances(view.eye).0) && view.ways_in(&s.reach) != 0)
            .collect();
        let look_over = |squares: &[&Square]| {
            let mut seen = Vec::with_capacity(squares.iter().map(|s| s.looks.len()).sum());
            for look in squares.iter().flat_map(|s| &self.looks[s.looks.start as usize..s.looks.end as usize]) {
                let pixels = look.over.pixels(view);
                let fade = look.over.shown(view, pixels);
                if fade <= 0.0 {
                    continue;
                }
                let ways = view.ways(Vec3::from(look.over.middle), look.radius, look.height);
                if ways == 0 {
                    continue;
                }
                let detail = look.over.detail(pixels);
                seen.extend((look.first..look.first + look.count).map(|slot| Seen { slot, model: self.models[slot as usize].0, ways, detail, fade }));
            }
            seen
        };
        let many: usize = squares.iter().map(|s| s.looks.len()).sum();
        if many < MANY {
            return look_over(&squares);
        }
        let crew = ta_crew::crew();
        let mut seen = Vec::new();
        crew.gather(crew.parts(&squares, squares.len().div_ceil(crew.hands() * 4), look_over), &mut seen);
        seen
    }

    /// What a picture whose clip planes are `planes` draws of them (`draped`: laid on the ground,
    /// under the perspective camera): in the water, `mirrored`'s, and `region`, the ground its
    /// contact occlusion is drawn for.
    fn draws(&self, view: &FoliageView, planes: &[Vec4; 6], mirrored: Option<&[Vec4; 6]>, region: Option<&Region>, draped: bool) -> Draws {
        let mut draws = Draws::default();
        for square in &self.squares {
            let over = square.bounds.all_over(view, square.reach.distances(view.eye).1);
            if square.reach.in_sight(planes) {
                if draped {
                    join(&mut draws.decals, square.cells[DECALS].left(over));
                    join(&mut draws.lying, square.cells[LYING].left(over));
                } else {
                    join(&mut draws.decals, square.pictures[DECALS].left(over));
                }
                join(&mut draws.standing, square.pictures[STANDING].left(over));
                join(&mut draws.rocks, square.pictures[ROCKS].left(over));
            }
            if mirrored.is_some_and(|planes| square.reach.in_sight(planes)) {
                join(&mut draws.mirrored, square.pictures[STANDING].left(over));
            }
            let in_region = |r: &Region| {
                let (min, max) = (r.origin, r.origin + r.size);
                square.reach.max.x >= min.x && square.reach.max.z >= min.y && square.reach.min.x <= max.x && square.reach.min.z <= max.y
            };
            if region.is_some_and(in_region) {
                join(&mut draws.occluders, square.occluders.clone());
            }
        }
        draws
    }
}

/// The features of one battle kept on the card.
pub(crate) struct KeptFeatures {
    /// Whose they are (see [`crate::Renderer::keep_features`]).
    pub owner: u64,
    /// Told apart from those before them: their buffers are bound anew.
    pub serial: u64,
    /// Laid on the ground, for the perspective camera; or drawn flat, for TA's.
    pub draped: bool,
    table: Table,
    /// Their pictures and how each hands over to its model, the cells of the ground the flat ones
    /// lie on, their models, and their paintings' shade on the ground.
    pub pictures: wgpu::Buffer,
    pub overs: wgpu::Buffer,
    pub cells: wgpu::Buffer,
    pub models: wgpu::Buffer,
    pub occluders: wgpu::Buffer,
}

impl KeptFeatures {
    pub(crate) fn new<P, M>(device: &wgpu::Device, owner: u64, features: &Features, ground: Ground, shades: &Shades<P, M>) -> KeptFeatures
    where
        P: Fn(&SpriteInstance) -> Option<Occluder> + Sync,
        M: Fn(FoliageModelId, &FoliageInstance) -> Option<Occluder> + Sync,
    {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        let (mut table, mut records) = lay_out(features, ground, shades);
        if records.cells.len() > MOST_CELLS {
            log::warn!("features: their flat pictures lie on {} cells of the ground, the last of them left out", records.cells.len());
            records.cells.truncate(MOST_CELLS);
            for stretch in table.squares.iter_mut().flat_map(|s| &mut s.cells) {
                let most = MOST_CELLS as u32;
                *stretch = Stretch { first: stretch.first.min(most), handing: stretch.handing.min(most), end: stretch.end.min(most) };
            }
        }
        use wgpu::BufferUsages as U;
        // (Never empty: bound all the same.)
        let make = |label: &str, bytes: &[u8], usage: U| {
            let contents = if bytes.is_empty() { &[0u8; 96] } else { bytes };
            device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage: usage | U::COPY_DST })
        };
        let ((pictures, overs), (cells, (models, occluders))) = rayon::join(
            || rayon::join(|| make("kept features' pictures", bytemuck::cast_slice(&records.pictures), U::VERTEX | U::STORAGE), || make("kept features' hand-overs", bytemuck::cast_slice(&records.overs), U::STORAGE)),
            || {
                rayon::join(
                    || make("kept features' ground cells", bytemuck::cast_slice(&records.cells), U::VERTEX),
                    || rayon::join(|| make("kept features' models", bytemuck::cast_slice(&records.models), U::STORAGE), || make("kept features' occluders", bytemuck::cast_slice(&records.occluders), U::VERTEX)),
                )
            },
        );
        KeptFeatures { owner, serial: SERIAL.fetch_add(1, Ordering::Relaxed), draped: ground.draped, pictures, overs, cells, models, occluders, table }
    }

    /// How many features are kept, how many pictures of theirs, cells those lie on, and models.
    pub(crate) fn counts(&self) -> [u64; 4] {
        let size = |buffer: &wgpu::Buffer, of: usize| buffer.size() / of as u64;
        [self.table.slots.len() as u64, size(&self.pictures, size_of::<SpriteInstance>()), size(&self.cells, size_of::<LaidCell>()), self.table.models.len() as u64]
    }

    /// Strikes a feature out: nothing of it is drawn from now on. False if it was not kept.
    pub(crate) fn strike(&mut self, queue: &wgpu::Queue, index: u32) -> bool {
        let Some(slots) = self.table.take(index) else { return false };
        for slot in [slots.shadow, slots.painting] {
            if slot != NONE {
                // (Neither lying, by its alpha, nor standing, by how much of it is shown.)
                let params = [0.0f32, 1.0, 0.0, 0.0];
                queue.write_buffer(&self.pictures, slot as u64 * size_of::<SpriteInstance>() as u64 + std::mem::offset_of!(SpriteInstance, params) as u64, bytemuck::cast_slice(&params));
            }
        }
        if slots.occluder != NONE {
            let strength = std::mem::offset_of!(Occluder, shape) as u64 + 4;
            queue.write_buffer(&self.occluders, slots.occluder as u64 * size_of::<Occluder>() as u64 + strength, bytemuck::bytes_of(&0.0f32));
        }
        true
    }

    /// Places a kept feature again: the ground under it is another height. (What it is, and where
    /// on the map, is as it was: `kept`, with the `models` its range speaks of.)
    pub(crate) fn place(&mut self, queue: &wgpu::Queue, kept: &Kept, models: &[(FoliageModelId, FoliageInstance)]) {
        let Some(slots) = self.table.place.get(kept.index as usize).and_then(|&place| self.table.slots.get(place as usize)).copied() else { return };
        for (slot, picture) in [(slots.shadow, kept.shadow), (slots.painting, kept.painting.map(|p| p.0))] {
            if let Some(picture) = picture.filter(|_| slot != NONE) {
                queue.write_buffer(&self.pictures, slot as u64 * size_of::<SpriteInstance>() as u64, bytemuck::bytes_of(&picture));
                if let Some(over) = kept.over {
                    // (Its middle: the rest of a hand-over does not go by the ground.)
                    queue.write_buffer(&self.overs, slot as u64 * size_of::<HandOver>() as u64, bytemuck::cast_slice(&over.middle));
                }
            }
        }
        if let (Some(look), Some(over)) = (self.table.looks.get_mut(slots.look as usize), kept.over) {
            let (first, count) = (look.first, look.count as usize);
            look.over.middle = over.middle;
            let planted: Vec<Planted> = models[kept.models.start as usize..kept.models.end as usize].iter().map(|(_, instance)| Planted::from(instance)).collect();
            if planted.len() == count {
                queue.write_buffer(&self.models, first as u64 * size_of::<Planted>() as u64, bytemuck::cast_slice(&planted));
            }
        }
    }

    /// The models seen from `view`, and into `shades` those of them that darken the ground.
    pub(crate) fn see(&self, view: &FoliageView, shades: &mut Vec<Occluder>) -> Vec<Seen> {
        let seen = self.table.see(view);
        for s in &seen {
            if let Some(shade) = self.table.shades.get(self.table.models[s.slot as usize].1 as usize) {
                shades.push(Occluder { shape: [shade.shape[0], shade.shape[1] * s.fade], ..*shade });
            }
        }
        seen
    }

    /// See [`Table::draws`].
    pub(crate) fn draws(&self, view: &FoliageView, planes: &[Vec4; 6], mirrored: Option<&[Vec4; 6]>, region: Option<&Region>) -> Draws {
        self.table.draws(view, planes, mirrored, region, self.draped)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// Numbers drawn one after another, the same every time.
    pub(crate) struct Dice(pub u32);

    impl Dice {
        pub fn roll(&mut self) -> u32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            self.0 >> 8
        }

        pub fn within(&mut self, from: f32, to: f32) -> f32 {
            from + (to - from) * (self.roll() & 0xffff) as f32 / 65535.0
        }
    }

    const MAP: f32 = 4096.0;
    const HILLS: [f32; 2] = [0.0, 120.0];

    fn frames() -> Vec<FrameInfo> {
        [[40.0, 60.0, 20.0, 55.0], [44.0, 30.0, 12.0, 20.0], [90.0, 40.0, 30.0, 35.0], [16.0, 16.0, 8.0, 8.0], [70.0, 70.0, 80.0, 35.0], [24.0, 90.0, 12.0, 88.0], [24.0, 80.0, 12.0, 78.0], [24.0, 85.0, 12.0, 80.0]]
            .map(|geom| FrameInfo { uv: [0.0; 4], geom })
            .to_vec()
    }

    fn ground(frames: &[FrameInfo], draped: bool) -> Ground<'_> {
        Ground { frames, cells: [(MAP / 16.0) as u32; 2], heights: HILLS, draped }
    }

    /// A wood of `count` features of every kind: with a shadow or without, painted flat, lying or
    /// standing, still or in several pictures, handing over to a model, to several or to none.
    fn wood(count: u32, dice: &mut Dice) -> Features {
        let mut features = Features::default();
        for n in 0..count {
            let pos = [dice.within(0.0, MAP), dice.within(HILLS[0], HILLS[1]), dice.within(0.0, MAP)];
            let how = [Painted::Flat, Painted::Lying, Painted::Standing, Painted::Standing, Painted::Standing][(dice.roll() % 5) as usize];
            let mut picture = |frame: u32| SpriteInstance { pos, frame, params: [1.0, dice.within(0.7, 1.4), 1.0, if how == Painted::Standing { 0.0 } else { dice.within(-3.0, 3.0) }], tint: [1.0; 4] };
            let (shadow, painting) = (picture(3), picture(n % 6));
            let height = dice.within(6.0, 90.0);
            let size = height * dice.within(1.0, 1.6);
            let stands = if how != Painted::Standing { Stands::Plant } else if n % 5 == 0 { Stands::Building } else { Stands::Scenery };
            let over = (n % 7 != 0).then(|| HandOver::new(Vec3::new(pos[0], pos[1] + height * 0.5, pos[2]), size, stands, dice.roll() << 8));
            let first = features.models.len() as u32;
            for part in 0..if over.is_some() { 1 + dice.roll() % 3 } else { 0 } {
                features.models.push(((dice.roll() % 9) as FoliageModelId, FoliageInstance { pos, scale: [1.0; 3], fade: 1.0, leaf: [n as f32, part as f32, 0.0, 0.0], ..Default::default() }));
            }
            features.list.push(Kept {
                index: n * 3 + 1,
                at: [pos[0], pos[2]],
                shadow: (n % 3 != 0).then_some(shadow),
                painting: (n % 13 != 0).then_some((painting, how)),
                frames: if how == Painted::Standing && n % 6 == 5 { (3, (n % 3) as u16) } else { (0, 0) },
                over,
                models: first..features.models.len() as u32,
                radius: size * 0.9 + height * 0.1,
                height,
            });
        }
        features
    }

    /// Rocks have a shade of their own, by their model; a painting's is as wide as it is.
    fn shades(frames: &[FrameInfo]) -> Shades<impl Fn(&SpriteInstance) -> Option<Occluder> + Sync, impl Fn(FoliageModelId, &FoliageInstance) -> Option<Occluder> + Sync> {
        Shades {
            painting: |s: &SpriteInstance| crate::occlusion::sprite_occluder(s.pos, frames[s.frame as usize].geom[0], 0.6),
            model: |model: FoliageModelId, i: &FoliageInstance| if model % 3 == 0 { crate::occlusion::sprite_occluder(i.pos, 60.0, 0.5) } else { None },
        }
    }

    fn square_of(at: [f32; 2]) -> [u32; 2] {
        at.map(|v| (v / SQUARE).floor() as u32)
    }

    #[test]
    fn woods_joined_are_one_with_each_features_own_models() {
        let dice = &mut Dice(11);
        let parts: Vec<Features> = [40, 0, 1, 90].map(|count| wood(count, dice)).into();
        // (What each shows, by the marks `wood` puts on its models.)
        let shown = |f: &Features| -> Vec<_> {
            let models = |k: &Kept| -> Vec<_> { f.models[k.models.start as usize..k.models.end as usize].iter().map(|(model, i)| (*model, i.pos, i.leaf)).collect() };
            f.list.iter().map(|k| (k.index, k.at, models(k))).collect()
        };
        let apart: Vec<_> = parts.iter().flat_map(&shown).collect();
        let all = Features::joined(parts);
        assert!(shown(&all) == apart, "every one shows the models it did, in the order they came");
        assert_eq!(all.models.len(), apart.iter().map(|(_, _, models)| models.len()).sum::<usize>());
    }

    #[test]
    fn every_feature_lies_in_the_buffers_once() {
        let mut dice = Dice(7);
        let (features, frames) = (wood(3000, &mut dice), frames());
        let (table, records) = lay_out(&features, ground(&frames, true), &shades(&frames));
        assert_eq!(records.pictures.len(), records.overs.len());

        // Each one's pictures, with how they hand over, and its models, at the slots it is told by.
        let mut taken = HashSet::new();
        let mut whose: HashMap<u32, &Kept> = HashMap::new();
        for kept in &features.list {
            let slots = table.slots[table.place[kept.index as usize] as usize];
            for (slot, picture, animated) in [(slots.shadow, kept.shadow, false), (slots.painting, kept.painting.map(|p| p.0), true)] {
                assert_eq!(slot == NONE, picture.is_none());
                let Some(picture) = picture else { continue };
                assert!(taken.insert(slot), "one picture to a slot");
                whose.insert(slot, kept);
                assert_eq!(bytemuck::bytes_of(&records.pictures[slot as usize]), bytemuck::bytes_of(&picture));
                let over = records.overs[slot as usize];
                let (count, first) = if animated { kept.frames } else { (0, 0) };
                assert_eq!(over, kept.over.unwrap_or_default().in_turn(count, first));
            }
            assert_eq!(slots.look == NONE, kept.models.is_empty());
            if let Some(look) = table.looks.get(slots.look as usize) {
                let (first, count) = (look.first as usize, look.count as usize);
                let own = &features.models[kept.models.start as usize..kept.models.end as usize];
                assert_eq!(count, own.len());
                for (i, (model, instance)) in own.iter().enumerate() {
                    assert_eq!(table.models[first + i].0, *model);
                    assert_eq!(records.models[first + i], Planted::from(instance));
                    assert_eq!(table.shades.get(table.models[first + i].1 as usize).map(|s| s.center), (model % 3 == 0).then_some([instance.pos[0], instance.pos[2]]));
                }
                assert_eq!((look.over, look.radius, look.height), (kept.over.unwrap(), kept.radius, kept.height));
            }
            // (Drawn one over the other as they lie there.)
            if kept.painting.is_some_and(|(_, how)| how == Painted::Flat) && slots.shadow != NONE {
                assert!(slots.shadow < slots.painting, "a painting lies over its own shadow");
            }
            let standing = kept.painting.is_some_and(|(_, how)| how == Painted::Standing);
            assert_eq!(slots.occluder != NONE, standing);
            if standing {
                assert_eq!(records.occluders[slots.occluder as usize].center, kept.at);
            }
        }
        assert_eq!(taken.len(), records.pictures.len());
        assert!(table.place.iter().enumerate().all(|(index, &place)| place == NONE || features.list.iter().any(|k| k.index as usize == index)));

        // The squares' stretches, list by list, one after another from end to end; in each what
        // never hands over first; and each feature in its own square, in its order.
        let mut next = 0;
        for list in 0..LISTS {
            for square in &table.squares {
                let stretch = square.pictures[list];
                assert_eq!(stretch.first, next);
                assert!(stretch.first <= stretch.handing && stretch.handing <= stretch.end);
                next = stretch.end;
                let all: Vec<&Kept> = (stretch.first..stretch.end).map(|slot| whose[&slot]).collect();
                assert!(all.iter().all(|k| square_of(k.at) == square_of(all[0].at)));
                let (steady, handing) = all.split_at((stretch.handing - stretch.first) as usize);
                assert!(steady.iter().all(|k| k.over.is_none()) && handing.iter().all(|k| k.over.is_some()));
                assert!(steady.is_sorted_by_key(|k| k.index) && handing.is_sorted_by_key(|k| k.index));
            }
        }
        assert_eq!(next as usize, records.pictures.len());

        // The ground's cells: those under each flat picture, and no others.
        let mut next = 0;
        for list in [DECALS, LYING] {
            for square in &table.squares {
                let (cells, pictures) = (square.cells[list], square.pictures[list]);
                assert_eq!(cells.first, next);
                next = cells.end;
                for (of, under) in [(pictures.first..pictures.handing, cells.first..cells.handing), (pictures.handing..pictures.end, cells.handing..cells.end)] {
                    let mut want = Vec::new();
                    for slot in of {
                        let picture = &records.pictures[slot as usize];
                        cells_under(picture, &frames[picture.frame as usize], [(MAP / 16.0) as u32; 2], (Vec2::ZERO, Vec2::splat(MAP)), |x, z| want.push(LaidCell { sprite: slot, cell: x | z << 16 }));
                    }
                    assert_eq!(&records.cells[under.start as usize..under.end as usize], want.as_slice());
                }
            }
        }
        assert_eq!(next as usize, records.cells.len());

        // Under TA's own camera nothing is laid on the ground.
        assert!(lay_out(&features, ground(&frames, false), &shades(&frames)).1.cells.is_empty());
        // And none at all is laid out as well as any.
        let (table, records) = lay_out(&Features::default(), ground(&frames, true), &shades(&frames));
        assert!(table.squares.is_empty() && records.pictures.is_empty());
        assert!(table.see(&FoliageView { close: 1.0, close_flat: 1.0, ..Default::default() }).is_empty());
    }

    /// A view of the map from somewhere over it, near its ground or far up.
    fn view(dice: &mut Dice) -> (FoliageView, glam::Mat4) {
        let up = [30.0, 120.0, 400.0, 1500.0, 4000.0][(dice.roll() % 5) as usize];
        let focus = Vec3::new(dice.within(0.0, MAP), 60.0, dice.within(0.0, MAP));
        let eye = focus + Vec3::new(dice.within(-1.0, 1.0) * up, up, dice.within(-1.0, 1.0) * up);
        let fov = 0.7f32;
        let view_proj = glam::camera::rh::proj::directx::perspective(fov, 16.0 / 9.0, 1.0, 20000.0) * glam::camera::rh::view::look_at_mat4(eye, focus, Vec3::Y);
        let close = [0.0, 0.2, 0.5, 0.8, 1.0][(dice.roll() % 5) as usize];
        let view = FoliageView {
            eye,
            close,
            close_flat: if dice.roll().is_multiple_of(2) { close } else { 0.0 },
            close_built: if dice.roll().is_multiple_of(3) { 0.0 } else { 1.0 },
            scale: 540.0 / (fov * 0.5).tan(),
            planes: clip_planes(view_proj),
            mirror: dice.roll().is_multiple_of(2).then_some(30.0),
            light: dice.roll().is_multiple_of(2).then(|| Vec3::new(dice.within(-1.0, 1.0), dice.within(0.15, 1.0), dice.within(-1.0, 1.0)).normalize()),
        };
        (view, view_proj)
    }

    #[test]
    fn a_view_draws_all_it_sees_and_finds_the_models_a_look_at_each_would() {
        let mut dice = Dice(41);
        let (features, frames) = (wood(4000, &mut dice), frames());
        let (table, records) = lay_out(&features, ground(&frames, true), &shades(&frames));
        let slots = |k: &Kept| table.slots[table.place[k.index as usize] as usize];
        let holds = |stretches: &[Range<u32>], slot: u32| stretches.iter().any(|r| r.contains(&slot));
        let (mut models, mut pictures, mut nothing_left) = (0, 0, 0);
        for _ in 0..120 {
            let (view, view_proj) = view(&mut dice);
            // The models: every one that shows, as much of it as it has taken over, and no other.
            let mut want = Vec::new();
            for kept in features.list.iter().filter(|k| !k.models.is_empty()) {
                let over = kept.over.unwrap();
                let pixels = over.pixels(&view);
                let (fade, ways) = (over.shown(&view, pixels), view.ways(Vec3::from(over.middle), kept.radius, kept.height));
                if fade > 0.0 && ways != 0 {
                    let first = table.looks[slots(kept).look as usize].first;
                    want.extend(kept.models.clone().enumerate().map(|(i, m)| (first + i as u32, features.models[m as usize].0, ways, over.detail(pixels), fade)));
                }
            }
            let mut found: Vec<_> = table.see(&view).iter().map(|s| (s.slot, s.model, s.ways, s.detail, s.fade)).collect();
            want.sort_by_key(|m| m.0);
            found.sort_by_key(|m| m.0);
            assert_eq!(found, want);
            models += want.len();

            // The pictures: whatever stands or lies in the view and is not all handed over.
            let mirror = view.mirror.map(crate::reflection::mirror);
            let mirrored = mirror.map(|m| clip_planes(view_proj * m));
            let region = Region::fit(Vec2::new(view.eye.x, view.eye.z), (Vec2::new(view.eye.x, view.eye.z) - 900.0, Vec2::new(view.eye.x, view.eye.z) + 900.0));
            let draws = table.draws(&view, &view.planes, mirrored.as_ref(), Some(&region), true);
            for stretches in [&draws.decals, &draws.lying, &draws.standing, &draws.rocks, &draws.mirrored, &draws.occluders] {
                assert!(stretches.iter().all(|r| r.start < r.end) && stretches.windows(2).all(|w| w[0].end < w[1].start), "in order, none twice, none that go on from one another");
            }
            for kept in &features.list {
                let own = slots(kept);
                let left = 1.0 - kept.over.map_or(0.0, |o| o.shown(&view, o.pixels(&view)));
                nothing_left += (left <= 0.0) as u32;
                let inside = |p: Vec3, planes: &[Vec4; 6]| planes.iter().all(|c| c.truncate().dot(p) + c.w >= 0.0);
                if let Some((picture, Painted::Standing)) = kept.painting {
                    let pos = Vec3::from(picture.pos);
                    if inside(pos, &view.planes) {
                        pictures += 1;
                        assert!(left <= 0.0 || holds(&draws.standing, own.painting));
                    }
                    if mirrored.is_some_and(|planes| inside(pos, &planes)) {
                        assert!(left <= 0.0 || holds(&draws.mirrored, own.painting));
                    }
                    if region.touches(Vec2::from(kept.at), 0.0) {
                        assert!(holds(&draws.occluders, own.occluder));
                    }
                }
            }
            for (cell, laid) in records.cells.iter().enumerate() {
                let picture = &records.pictures[laid.sprite as usize];
                let over = records.overs[laid.sprite as usize];
                let at = Vec3::new((laid.cell & 0xffff) as f32 * 16.0 + 8.0, picture.pos[1], (laid.cell >> 16) as f32 * 16.0 + 8.0);
                let left = 1.0 - if over.size > 0.0 { over.shown(&view, over.pixels(&view)) } else { 0.0 };
                if left > 0.0 && view.planes.iter().all(|c| c.truncate().dot(at) + c.w >= 0.0) {
                    let list = if (cell as u32) < table.squares[0].cells[LYING].first { &draws.decals } else { &draws.lying };
                    assert!(holds(list, cell as u32));
                }
            }
        }
        // (The views were of every sort: with models and without, near and far.)
        assert!(models > 5000 && pictures > 20_000 && nothing_left > 5000, "{models} {pictures} {nothing_left}");
    }

    /// The card draws pictures in turn by the number of them and the one that comes first (`frames` in sprite.wgsl: the low
    /// 16 bits and the high ones).
    #[test]
    fn pictures_in_turn_are_told_by_how_many_and_the_first() {
        let over = HandOver::new(Vec3::new(1.0, 2.0, 3.0), 40.0, Stands::Plant, 0x1234_5678);
        for (count, first, bits) in [(0u16, 0u16, 0u32), (3, 0, 3), (3, 2, 0x0002_0003), (u16::MAX, u16::MAX - 1, 0xfffe_ffff)] {
            let turned = over.in_turn(count, first);
            assert_eq!(turned.frames, bits);
            assert_eq!(HandOver { frames: 0, ..turned }, over, "nothing else of it changes");
        }
        let shader = include_str!("shaders/sprite.wgsl");
        assert!(shader.contains("frames & 0xffffu") && shader.contains("frames >> 16u"), "as the shader reads them");
    }

    /// The box round what stands on ground between two heights holds it wherever it stands on that, all of it.
    #[test]
    fn a_squares_box_holds_what_stands_as_high_as_its_ground_goes() {
        let mut reach = Reach::NOTHING;
        reach.grow(Vec2::new(100.0, 200.0), [10.0, 300.0], 25.0, 60.0);
        assert_eq!((reach.min, reach.max), (Vec3::new(75.0, -15.0, 175.0), Vec3::new(125.0, 385.0, 225.0)));
        reach.grow(Vec2::new(400.0, 210.0), [10.0, 300.0], 5.0, 0.0);
        assert_eq!((reach.min, reach.max), (Vec3::new(75.0, -15.0, 175.0), Vec3::new(405.0, 385.0, 225.0)), "and those before it");
    }

    /// From low over the water, looking down into it: trees out of the picture that the water mirrors are found, as a look
    /// at each finds them.
    #[test]
    fn what_only_the_water_shows_is_found() {
        let mut dice = Dice(77);
        let (features, frames) = (wood(3000, &mut dice), frames());
        let (table, _) = lay_out(&features, ground(&frames, true), &shades(&frames));
        let mut only_there = 0;
        for _ in 0..80 {
            let eye = Vec3::new(dice.within(0.0, MAP), dice.within(40.0, 90.0), dice.within(0.0, MAP));
            let (turn, down) = (dice.within(0.0, std::f32::consts::TAU), dice.within(0.5, 0.65));
            let way = Vec3::new(turn.cos() * down.cos(), -down.sin(), turn.sin() * down.cos());
            let view_proj = glam::camera::rh::proj::directx::perspective(0.7, 16.0 / 9.0, 1.0, 20000.0) * glam::camera::rh::view::look_at_mat4(eye, eye + way, Vec3::Y);
            let view = FoliageView { eye, close: 1.0, close_flat: 1.0, close_built: 1.0, scale: 540.0 / 0.35f32.tan(), planes: clip_planes(view_proj), mirror: Some(10.0), light: None };
            let mut want = HashMap::new();
            for kept in features.list.iter().filter(|k| !k.models.is_empty()) {
                let over = kept.over.unwrap();
                let ways = view.ways(Vec3::from(over.middle), kept.radius, kept.height);
                if over.shown(&view, over.pixels(&view)) <= 0.0 || ways == 0 { continue }
                let square = table.squares.iter().find(|s| s.looks.contains(&table.slots[table.place[kept.index as usize] as usize].look)).unwrap();
                only_there += (ways & IN_VIEW == 0 && !square.reach.in_sight(&view.planes)) as u32;
                let first = table.looks[table.slots[table.place[kept.index as usize] as usize].look as usize].first;
                want.extend((first..first + kept.models.len() as u32).map(|slot| (slot, ways)));
            }
            assert_eq!(table.see(&view).iter().map(|s| (s.slot, s.ways)).collect::<HashMap<u32, u8>>(), want);
        }
        assert!(only_there > 30, "{only_there} in squares that are out of the picture themselves");
    }

    /// What the picture shows goes by its own view, what the water mirrors by the mirrored one, and what darkens the ground
    /// by the ground it is worked out for.
    #[test]
    fn each_picture_is_drawn_by_its_own_view() {
        let mut dice = Dice(5);
        let (features, frames) = (wood(2500, &mut dice), frames());
        let (table, _) = lay_out(&features, ground(&frames, true), &shades(&frames));
        let (everywhere, nowhere) = ([Vec4::new(0.0, 0.0, 0.0, 1.0); 6], [Vec4::new(0.0, 0.0, 0.0, -1.0); 6]);
        let view = FoliageView { eye: Vec3::new(0.0, 4000.0, 0.0), ..Default::default() };
        let shown = table.draws(&view, &everywhere, Some(&nowhere), None, true);
        assert!(!shown.standing.is_empty() && !shown.decals.is_empty() && shown.mirrored.is_empty() && shown.occluders.is_empty());
        let mirrored = table.draws(&view, &nowhere, Some(&everywhere), None, true);
        assert!(mirrored.standing.is_empty() && mirrored.decals.is_empty() && mirrored.lying.is_empty());
        assert_eq!(mirrored.mirrored, shown.standing);
        // A piece of ground in the middle: the squares all round it leave it alone.
        for focus in [Vec2::new(2048.0, 2048.0), Vec2::new(700.0, 3100.0), Vec2::new(0.0, 4096.0)] {
            let region = Region { origin: focus - 300.0, size: 600.0 };
            let draws = table.draws(&view, &nowhere, None, Some(&region), true);
            let drawn: HashSet<u32> = draws.occluders.iter().flat_map(|r| r.clone()).collect();
            let (min, max) = (region.origin, region.origin + region.size);
            let touching = |s: &&Square| s.reach.min.x <= max.x && s.reach.max.x >= min.x && s.reach.min.z <= max.y && s.reach.max.z >= min.y;
            assert_eq!(drawn, table.squares.iter().filter(touching).flat_map(|s| s.occluders.clone()).collect());
            assert!(!drawn.is_empty() && table.squares.iter().filter(touching).count() <= 16, "{focus}");
        }
    }

    /// Under the classic camera a rock is drawn after all else that stands, and leaned on its footprint: it lies in a list of
    /// its own.
    #[test]
    fn rocks_lie_among_the_rocks() {
        let mut dice = Dice(19);
        let (mut features, frames) = (wood(900, &mut dice), frames());
        for kept in features.list.iter_mut().filter(|k| k.index % 4 == 0) {
            if let Some((picture, Painted::Standing)) = &mut kept.painting { *picture = picture.rock((2, 3)); }
        }
        let (table, records) = lay_out(&features, ground(&frames, false), &shades(&frames));
        let everywhere = [Vec4::new(0.0, 0.0, 0.0, 1.0); 6];
        let draws = table.draws(&FoliageView::default(), &everywhere, Some(&everywhere), None, false);
        let held = |stretches: &[Range<u32>]| stretches.iter().flat_map(|r| r.clone()).collect::<HashSet<u32>>();
        let (standing, rocks) = (held(&draws.standing), held(&draws.rocks));
        let (mut trees, mut stones) = (0, 0);
        for kept in &features.list {
            let Some((picture, Painted::Standing)) = kept.painting else { continue };
            let slot = table.slots[table.place[kept.index as usize] as usize].painting;
            assert_eq!((standing.contains(&slot), rocks.contains(&slot)), (!picture.is_rock(), picture.is_rock()));
            if picture.is_rock() { stones += 1; } else { trees += 1; }
        }
        assert_eq!((trees, stones), (standing.len(), rocks.len()));
        assert!(trees > 200 && stones > 60, "{trees} {stones}");
        assert!(rocks.iter().all(|&slot| records.pictures[slot as usize].is_rock()));
        assert_eq!(held(&draws.mirrored), standing);
    }

    #[test]
    fn a_feature_struck_out_is_seen_no_more() {
        let mut dice = Dice(3);
        let (features, frames) = (wood(400, &mut dice), frames());
        let (mut table, _) = lay_out(&features, ground(&frames, true), &shades(&frames));
        // From the middle of the map, all of it close and in sight.
        let everywhere = [Vec4::new(0.0, 0.0, 0.0, 1.0); 6];
        let view = FoliageView { eye: Vec3::new(MAP * 0.5, 100.0, MAP * 0.5), close: 1.0, close_flat: 1.0, close_built: 1.0, scale: 40_000.0, planes: everywhere, ..Default::default() };
        let all: HashSet<u32> = table.see(&view).iter().map(|s| s.slot).collect();
        assert_eq!(all.len(), features.models.len());
        // (Every model has taken over: no painting is drawn but those of what has none.)
        let count = |stretches: &[Range<u32>]| stretches.iter().map(|r| r.len()).sum::<usize>();
        let without = |how: Painted| features.list.iter().filter(|k| k.over.is_none() && k.painting.is_some_and(|p| p.1 == how)).count();
        let draws = table.draws(&view, &everywhere, Some(&everywhere), None, true);
        assert_eq!((count(&draws.standing), count(&draws.mirrored)), (without(Painted::Standing), without(Painted::Standing)));
        // And from TA's height, none has: every painting is.
        let above = FoliageView { close: 0.0, close_flat: 0.0, close_built: 0.0, ..view };
        assert!(table.see(&above).is_empty());
        assert_eq!(count(&table.draws(&above, &everywhere, None, None, true).standing), features.list.iter().filter(|k| k.painting.is_some_and(|p| p.1 == Painted::Standing)).count());
        let struck = features.list.iter().find(|k| k.models.len() == 2).unwrap();
        let slots = table.take(struck.index).expect("it is kept");
        assert_eq!(slots.shadow == NONE, struck.shadow.is_none());
        let left: HashSet<u32> = table.see(&view).iter().map(|s| s.slot).collect();
        let first = table.looks[slots.look as usize].first;
        assert_eq!(all.difference(&left).copied().collect::<HashSet<u32>>(), HashSet::from([first, first + 1]));
        assert!(table.take(struck.index).is_none(), "once");
        assert!(table.take(2).is_none() && table.take(1 << 30).is_none(), "nor what never was");
    }

    #[test]
    fn foliage_detail_changes_continuously_with_camera_distance() {
        assert_eq!(foliage_detail(10.0), 2.0);
        assert_eq!(foliage_detail(120.0), 1.0);
        assert_eq!(foliage_detail(400.0), 0.0);
        for boundary in [LOD0_PIXELS, LOD1_PIXELS] {
            assert!((foliage_detail(boundary - 0.01) - foliage_detail(boundary + 0.01)).abs() < 0.003,
                "a small camera movement must not replace a whole mesh");
        }
        let mut previous = 2.0;
        for tenths in 0..4000 {
            let detail = foliage_detail(tenths as f32 * 0.1);
            assert!(detail <= previous && previous - detail < 0.012);
            previous = detail;
        }
    }

    #[test]
    fn offscreen_foliage_is_kept_for_reflections_and_long_shadows() {
        let mut cam = crate::Camera::new(Vec2::new(1920.0, 1080.0));
        cam.focus = Vec3::new(3000.0, 0.0, 3000.0);
        cam.zoom = 4.0;
        let light = Vec3::new(1.0, 0.1, 0.0).normalize();
        let view = FoliageView { eye: cam.eye(), planes: clip_planes(cam.view_proj()), light: Some(light), ..Default::default() };
        let caster = cam.focus + crate::camera::shadow_caster_offset(light, 150.0);
        assert!(!view.sees(caster, 30.0), "the caster must be outside the picture");
        assert!(view.shows(caster, 30.0, 100.0), "its shadow reaches the view");
        assert!(!FoliageView { light: None, ..view }.shows(caster, 30.0, 100.0));

        let (o, d) = cam.screen_ray(Vec2::new(960.0, 900.0));
        let reflection = o + d * ((-400.0 - o.y) / d.y);
        let source = Vec3::new(reflection.x, 400.0, reflection.z);
        let view = FoliageView { mirror: Some(0.0), light: None, ..view };
        assert!(!view.sees(source, 5.0));
        assert!(view.shows(source, 5.0, 100.0), "its mirror image is visible");
    }

    /// The painting's share and its model's are one whole, whatever the distance, and the change from
    /// one to the other comes a little at a time as the camera comes closer.
    #[test]
    fn a_painting_hands_over_little_by_little_and_whole() {
        for (stands, place) in [(Stands::Scenery, 0u32), (Stands::Plant, 0xffff_ffff), (Stands::Building, 0x3300_ffff), (Stands::Scenery, 0x7a31_0000)] {
            let over = HandOver::new(Vec3::new(100.0, 20.0, 50.0), 40.0, stands, place);
            let mut last = 0.0;
            for step in 0..=1000 {
                let close = step as f32 / 1000.0;
                // (Each goes by its own closeness.)
                let [trees, plants, buildings] = [Stands::Scenery, Stands::Plant, Stands::Building].map(|s| if s == stands { close } else { 0.0 });
                let view = FoliageView { eye: Vec3::new(100.0, 400.0, 50.0), close: trees, close_flat: plants, close_built: buildings, scale: 1500.0, ..Default::default() };
                let pixels = over.pixels(&view);
                assert!((pixels - 40.0 * 1500.0 / 380.0).abs() < 1e-3);
                let shown = over.shown(&view, pixels);
                assert_eq!(shown * 256.0, (shown * 256.0).round());
                assert_eq!((1.0 - shown) + shown, 1.0);
                assert!(shown >= last && shown - last < 0.06, "{last} to {shown}");
                last = shown;
            }
            assert_eq!(last, 1.0);
            // Too small on the screen for a model, however close the camera is let come.
            let far = FoliageView { eye: Vec3::new(100.0, 40_000.0, 50.0), close: 1.0, close_flat: 1.0, close_built: 1.0, scale: 1500.0, ..Default::default() };
            assert_eq!(over.shown(&far, over.pixels(&far)), 0.0);
        }
    }
}
