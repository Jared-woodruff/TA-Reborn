//! Several units standing together in one picture, for the launcher: a mod's own army as its face. Drawn by
//! the unit preview's studio (the battle's models, paint and shader), seen from low before them and lit as on
//! a stage: by each light in turn, one from the front and one from the side in a colour of the caller's, that
//! edges them. On a clear ground, with the picture of them that a polished floor would throw back: the caller
//! sets them before a backdrop of its own.

use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec2, Vec3};

use super::UnitStudio;
use crate::model::{DrawInstance, FLAG_ABOVE_GROUND, ModelId, ModelRenderer, PLAYING_ALL};
use crate::portrait::{StudioSettings, studio_uniform};

/// Where one of the studio's subjects stands.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    /// Which of the subjects (`UnitStudio::set_skin`'s, in their order).
    pub subject: usize,
    /// From its own space (y up, facing +z, its origin on the ground) to the parade's.
    pub to: Mat4,
    /// The player's colour it wears.
    pub team: u32,
}

/// A light of the stage: towards it, how strong it is, its colour, and the light from all round with it.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub towards: Vec3,
    pub strength: f32,
    pub colour: [f32; 3],
    pub around: [f32; 3],
}

/// How a parade is seen: from which side (degrees round from the front, towards +x), from how far up, how much
/// of it from top to foot (all degrees), and the share of the picture kept clear at its edges (each side, the
/// top, the foot).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub round: f32,
    pub up: f32,
    pub tall: f32,
    pub clear: [f32; 3],
}

/// The parade's picture (premultiplied sRGB), what the floor throws back of it (the same, as it lies in the
/// picture), and how the parade's space is seen in it (to clip space).
pub struct Picture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    pub thrown: Vec<u8>,
    pub seen: Mat4,
}

impl UnitStudio {
    /// The subjects as they are `placed`, in one picture of about `size` pixels (its width brought up to a
    /// multiple of 64), seen by `view`, lit by each of the `lights` in turn.
    pub fn parade(&mut self, placed: &[Placed], view: &View, lights: &[Light], size: [u32; 2]) -> Result<Picture> {
        ensure!(!placed.is_empty() && !lights.is_empty(), "nobody to picture, or no light");
        let size = [size[0].clamp(64, 2048).div_ceil(64) * 64, size[1].clamp(64, 2048)];
        let models = self.models.as_ref().context("preview models have not been loaded")?;
        let (mut standing, mut points) = (Vec::with_capacity(placed.len()), Vec::new());
        for place in placed {
            let (model, pieces, ground) = self.subjects.get(place.subject).context("no such subject")?;
            points.extend(corners(models, *model, pieces, *ground).map(|p| place.to.transform_point3(p)));
            let pieces: Vec<Mat4> = pieces.iter().map(|m| if *m == Mat4::ZERO { *m } else { place.to * *m }).collect();
            standing.push(DrawnAs { model: *model, pieces, team: place.team, ground: *ground });
        }
        let (seen, eye) = framed(&points, view, size[0] as f32 / size[1] as f32).context("nothing of them to see")?;
        let rgba = self.lit(&standing, seen, eye, lights, size)?;
        // (In the floor: seen from under it, and turned over, which leaves every face turned as it was.)
        let over = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let mut thrown = self.lit(&standing, over * seen * over, eye * Vec3::new(1.0, -1.0, 1.0), lights, size)?;
        let row = size[0] as usize * 4;
        for y in 0..size[1] as usize / 2 {
            let (above, below) = thrown.split_at_mut((size[1] as usize - 1 - y) * row);
            above[y * row..][..row].swap_with_slice(&mut below[..row]);
        }
        Ok(Picture { size, rgba, thrown, seen })
    }

    /// What stands there, seen so, under each light, and all of it together.
    fn lit(&mut self, standing: &[DrawnAs], seen: Mat4, eye: Vec3, lights: &[Light], size: [u32; 2]) -> Result<Vec<u8>> {
        let settings = StudioSettings { samples: 1, art_reborn: self.reborn, colour_blind: false, hd: 1.0, exposure: 1.0, frame_scale: 1.0 };
        let mut sum: Option<Vec<u8>> = None;
        for light in lights {
            let mut u = studio_uniform(seen, eye, light.towards.normalize_or(Vec3::Y), 2, self.reborn, false, settings.hd);
            u.screen = [size[0] as f32 * 2.0, size[1] as f32 * 2.0, 1.0, 0.0];
            u.sun_dir[3] = light.strength;
            let [r, g, b] = light.colour;
            u.sun_color = [r, g, b, 0.0];
            let [r, g, b] = light.around;
            (u.ambient, u.sky_zenith, u.fog) = ([r, g, b, 1.0], [r, g, b, 0.0], [r, g, b, 0.0]);
            let drawn = standing.iter().map(|one| DrawInstance {
                model: one.model, pieces: &one.pieces, team: one.team, flags: if one.ground { FLAG_ABOVE_GROUND } else { 0 },
                build: 1.0, damage: 0.0, piece: None, travel: [0.0; 2], playing: PLAYING_ALL, key: 0,
            });
            let models = self.models.as_mut().context("preview models have not been loaded")?;
            let picture = self.portrait.picture(&self.device, &self.queue, models, &self.frame, &u, drawn, size, settings).context("the models have no visible surfaces")?;
            let lit = super::read_back(&self.device, &self.queue, &mut self.readback, &picture, size)?;
            match &mut sum {
                None => sum = Some(lit),
                Some(sum) => together(sum, &lit),
            }
        }
        Ok(sum.unwrap_or_default())
    }
}

/// One to draw: its model, as it is posed where it stands, in whose colour, and whether what of it is below
/// the ground is left out.
struct DrawnAs {
    model: ModelId,
    pieces: Vec<Mat4>,
    team: u32,
    ground: bool,
}

/// Adds the light of one picture to another's of the same things: neither takes anything from the other, and
/// neither burns out.
fn together(sum: &mut [u8], more: &[u8]) {
    for (over, more) in sum.chunks_exact_mut(4).zip(more.chunks_exact(4)) {
        let alpha = u32::from(over[3].max(more[3]));
        for k in 0..3 {
            let (a, b) = (u32::from(over[k]), u32::from(more[k]));
            let both = (a * b).checked_div(alpha).unwrap_or(0);
            over[k] = (a + b - both.min(a + b)).min(alpha) as u8;
        }
        over[3] = alpha as u8;
    }
}

/// The corners of a model as it is posed: of one that stands on land, what of it is above the ground.
fn corners<'a>(models: &'a ModelRenderer, model: ModelId, pieces: &'a [Mat4], ground: bool) -> impl Iterator<Item = Vec3> + 'a {
    models.library.corners(model)
        .filter_map(move |(piece, p)| pieces.get(piece as usize).filter(|m| **m != Mat4::ZERO).map(|m| m.transform_point3(p)))
        .map(move |p| if ground { Vec3::new(p.x, p.y.max(0.0), p.z) } else { p })
}

/// The view that has all of `points` in it, as large as they can be: to clip space, and where it is seen from.
/// (It always looks the same way: the ground's far line runs across every picture at the same height.)
fn framed(points: &[Vec3], view: &View, aspect: f32) -> Option<(Mat4, Vec3)> {
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    if points.is_empty() || (hi - lo).max_element() <= 0.0 {
        return None;
    }
    let (round, up) = (view.round.to_radians(), view.up.to_radians());
    let forward = -Vec3::new(round.sin() * up.cos(), up.sin(), round.cos() * up.cos()).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let over = right.cross(forward);
    let tan = (view.tall.to_radians() * 0.5).tan();
    let [sides, top, foot] = view.clear;
    // (The room between what is kept clear, and how far its middle is off the picture's.)
    let (half_x, half_y) = (tan * aspect * (1.0 - 2.0 * sides), tan * (1.0 - top - foot));
    let off = (foot - top) * tan;
    let mut target = (lo + hi) * 0.5;
    let mut distance = 1.0f32;
    for _ in 0..10 {
        distance = points.iter().map(|&c| {
            let p = c - target;
            let depth = p.dot(forward);
            (p.dot(right).abs() / half_x - depth).max((p.dot(over) - off * depth).abs() / half_y - depth)
        }).fold(1.0f32, f32::max);
        let eye = target - forward * distance;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for &c in points {
            let p = c - eye;
            let s = Vec2::new(p.dot(right), p.dot(over)) / p.dot(forward).max(1e-3);
            (lo, hi) = (lo.min(s), hi.max(s));
        }
        let mid = (lo + hi) * 0.5;
        target += (right * mid.x + over * mid.y) * distance;
    }
    target -= over * (off * distance);
    let eye = target - forward * distance;
    let (near, far) = points.iter().map(|&c| (c - eye).dot(forward)).fold((f32::MAX, 0.0f32), |(near, far), d| (near.min(d), far.max(d)));
    let sight = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
    let shown = glam::camera::rh::proj::directx::perspective(view.tall.to_radians(), aspect, (near * 0.8).max(distance * 0.02).max(0.5), far * 1.2 + 1.0);
    distance.is_finite().then_some((shown * sight, eye))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(at: Vec3, size: Vec3) -> [Vec3; 8] {
        std::array::from_fn(|k| at + (Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32) - Vec3::new(0.5, 0.0, 0.5)) * size)
    }

    /// Whatever stands there is all in the picture, as large as it can be and clear of its edges as asked,
    /// and the ground's far line is where the view alone puts it.
    #[test]
    fn a_parade_fills_its_picture() {
        for (view, aspect) in [(View { round: -14.0, up: 9.0, tall: 26.0, clear: [0.03, 0.04, 0.12] }, 2.0), (View { round: 30.0, up: 24.0, tall: 40.0, clear: [0.1, 0.1, 0.1] }, 0.8)] {
            let points = [block(Vec3::ZERO, Vec3::new(60.0, 90.0, 50.0)), block(Vec3::new(70.0, 0.0, 60.0), Vec3::splat(24.0)), block(Vec3::new(-90.0, 0.0, 40.0), Vec3::splat(30.0))].concat();
            let (seen, eye) = framed(&points, &view, aspect).expect("a view");
            let at = |p: Vec3| { let c = seen * p.extend(1.0); assert!(c.w > 0.0); Vec2::new(0.5 + 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w) };
            let (lo, hi) = points.iter().map(|p| at(*p)).fold((Vec2::splat(9.0), Vec2::splat(-9.0)), |(lo, hi), p| (lo.min(p), hi.max(p)));
            let [sides, top, foot] = view.clear;
            assert!(lo.x >= sides - 0.01 && hi.x <= 1.0 - sides + 0.01 && lo.y >= top - 0.01 && hi.y <= 1.0 - foot + 0.01, "{lo} {hi} {view:?}");
            // (One way or the other it takes all the room there is.)
            assert!((hi.x - lo.x) > (1.0 - 2.0 * sides) * 0.94 || (hi.y - lo.y) > (1.0 - top - foot) * 0.94, "{lo} {hi} {view:?}");
            assert!(eye.y > 0.0);
            let far = eye + Vec3::new(-view.round.to_radians().sin(), 0.0, -view.round.to_radians().cos()) * 1.0e6;
            let line = 0.5 - 0.5 * view.up.to_radians().tan() / (view.tall.to_radians() * 0.5).tan();
            assert!((at(far).y - line).abs() < 0.002, "{} {line}", at(far).y);
        }
        assert!(framed(&[], &View { round: 0.0, up: 10.0, tall: 30.0, clear: [0.0; 3] }, 1.0).is_none());
    }

    /// Two lights on one thing are lighter than either, never more than there is of it, and what neither
    /// lights stays dark.
    #[test]
    fn lights_come_together() {
        let mut sum = vec![100, 0, 200, 255, 0, 0, 0, 0, 60, 60, 60, 128];
        together(&mut sum, &[100, 0, 200, 255, 0, 0, 0, 0, 128, 0, 60, 128]);
        assert!(sum[0] > 100 && sum[0] < 200 && sum[1] == 0 && sum[2] > 200 && sum[3] == 255);
        assert_eq!(sum[4..8], [0, 0, 0, 0]);
        assert_eq!((sum[8], sum[9], sum[11]), (128, 60, 128));
    }
}
