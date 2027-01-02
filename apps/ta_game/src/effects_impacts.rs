//! What weapons do to the world as they fire and hit, beyond TA's own art: shockwaves running
//! out over the ground from big blasts (a band of dust thrown up off the ground and lying on it,
//! `ta_render::shocks`, with a skirt of dust billows riding out behind it), ripples on the water
//! where shots splash down, the pulse of an EMP (blue light running out over the ground, no
//! fireball: it is no nuke), a missile's exhaust and a missile shot down in the sky, impacts in
//! the weapon's own colour, the flash and smoke of a gun's muzzle thrown forward along the shot,
//! and the shake of the camera that TA's weapons ask for (`shakemagnitude`).

use glam::Vec3;
use ta_render::{BeamInstance, ParticleBurst as Burst, ParticleKind as Kind, RingInstance, ShockInstance, SpriteInstance};
use ta_sim::Sim;

use super::{Effects, Particle};

/// A ring running out over the water (a ripple where a shot splashed down): its middle (y: the
/// lowest it lies, the water's surface), when, for how long and how far it runs, its colour
/// (linear, over 1 to glow), opacity at the start and width (pixels).
pub(super) struct Ripple {
    pub pos: Vec3,
    pub start: f32,
    pub life: f32,
    pub radius: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub width: f32,
}

/// A shock front running out over the ground from a blast (`ta_render::shocks`): its middle (y:
/// the lowest it lies, the sea's surface: over the water it lies on it), when, for how long and
/// how far it runs, the opacity of the dust it throws up at its start (0: light alone), the light
/// caught along its front at the start (linear HDR) and how fast it goes (the power of what is
/// left of its life it is), the heat of the air it pushes out at the start (the heat haze's,
/// as a heat source's strength; 0: none), how much its front wanders round the ring (0..1: an
/// EMP's runs out truer than dust does) and its pattern (0..1).
pub(super) struct Shock {
    pub pos: Vec3,
    pub start: f32,
    pub life: f32,
    pub reach: f32,
    pub dust: f32,
    pub glow: [f32; 3],
    pub glow_fade: f32,
    pub air: f32,
    pub wander: f32,
    pub seed: f32,
}

/// How far a blast's shockwave runs (times its radius) and from what radius a blast has one.
const SHOCK_REACH: f32 = 2.6;
const SHOCK_FROM: f32 = 40.0;
/// The tint of a shockwave's dust on the ground's colour (paler than the dust that billows: the
/// ground's finest, lit along a thin sheet), and the light of the blast caught along its front.
const SHOCK_DUST: [f32; 3] = [1.45, 1.41, 1.34];
const SHOCK_GLOW: [f32; 3] = [0.75, 0.4, 0.15];
/// How far from the middle of the view a weapon's shake fades out (world units).
const SHAKE_REACH: f32 = 1600.0;

impl Effects {
    /// A ring running out (see [`Ripple`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ripple(&mut self, pos: Vec3, start: f32, life: f32, radius: f32, color: [f32; 3], alpha: f32, width: f32) {
        self.ripples.push(Ripple { pos, start, life, radius, color, alpha, width });
    }

    /// This frame's rings on the ground and the water, for the renderer (`rings`).
    pub(super) fn update_ripples(&mut self, now: f32) {
        self.rings.clear();
        self.ripples.retain(|r| now - r.start < r.life);
        for r in &self.ripples {
            if now < r.start {
                continue;
            }
            let t = ((now - r.start) / r.life).clamp(0.0, 1.0);
            // Fast at first, slowing as it spreads, fading as it goes.
            let radius = r.radius * (1.0 - (1.0 - t).powi(3));
            let fade = (1.0 - t).powf(1.5);
            if radius > 1.0 {
                self.rings.push(RingInstance::new([r.pos.x, r.pos.z], radius, r.pos.y, r.color, r.alpha * fade, r.width * (1.0 - 0.5 * t), 0.0));
            }
        }
    }

    /// This frame's shock fronts, for the renderer (`shock_fronts`): each grown, thinned and
    /// faded as far as it has run.
    pub(super) fn update_shocks(&mut self, now: f32) {
        self.shock_fronts.clear();
        self.shocks.retain(|s| now - s.start < s.life);
        // (Bright light flickering over the ground is what reduced flashes leave out.)
        let light = if self.reduced_flashes { 0.3 } else { 1.0 };
        for s in &self.shocks {
            // (Those wholly out of view left out: a big battle throws up dozens round the map.)
            if let Some(front) = shock_front(s, now).filter(|f| front_in_view(self.view, s.pos, f, s.wander)) {
                let glow = s.glow.map(|c| c * light * front.light);
                self.shock_fronts.push(
                    ShockInstance::new([s.pos.x, s.pos.z], s.pos.y, front.radius, front.trail, front.age, s.seed)
                        .dust(SHOCK_DUST, front.dust)
                        .glow(glow)
                        .air(s.air * front.air)
                        .wander(s.wander),
                );
            }
        }
    }

    /// A blast's shockwave over the ground (one `radius` wide on it, its middle `p` on the
    /// ground, the sea at `sea`): a band of dust thrown up off the ground running out and
    /// thinning, the blast's light caught along its front at first, the air it pushes out
    /// shimmering ahead of it, and billows of dust riding out behind it. Blasts under
    /// [`SHOCK_FROM`] have none.
    pub(super) fn shockwave(&mut self, p: Vec3, radius: f32, sea: f32, now: f32) {
        if radius < SHOCK_FROM {
            return;
        }
        let reach = (radius * SHOCK_REACH).min(900.0);
        let life = 0.55 + radius / 400.0;
        // (Not thick: a battle throws up dozens, over pale sand as often as not.)
        let dust = (0.5 + radius / 800.0).min(0.72);
        let seed = self.rand();
        let air = (0.8 + radius / 250.0).min(1.6);
        self.shocks.push(Shock { pos: Vec3::new(p.x, sea, p.z), start: now, life, reach, dust, glow: SHOCK_GLOW, glow_fade: 6.0, air, wander: 1.0, seed });
        self.burst(shock_dust(p, radius, reach, life));
    }

    /// Ripples spreading on the water where a shot splashed down.
    pub(super) fn splash_ripples(&mut self, p: Vec3, sea: f32, radius: f32, now: f32) {
        let reach = (radius * 3.0).clamp(24.0, 300.0);
        let at = Vec3::new(p.x, sea, p.z);
        self.ripple(at, now, 1.4, reach, [0.9, 1.0, 1.05], 0.35, 2.0);
        self.ripple(at, now + 0.25, 2.0, reach * 0.6, [0.9, 1.0, 1.05], 0.25, 1.5);
    }

    /// An EMP's pulse: a blue flash and light, rings of it running out and electric sparks
    /// (no fireball, no mushroom: nothing burns).
    pub(super) fn emp_pulse(&mut self, p: Vec3, radius: f32, sea: f32, now: f32) {
        let blue = [0.55, 0.75, 1.0];
        self.flash(p + Vec3::Y * 12.0, now, 0.35, (radius * 0.9).min(500.0), blue, 2.6);
        self.light(p + Vec3::Y * 60.0, now, 1.2, (radius * 2.0).min(1200.0), [1.6, 2.6, 5.0]);
        // Its light running out over the ground (no dust: nothing burns or blows), crackling, and
        // a second, slower one behind it.
        let at = Vec3::new(p.x, sea, p.z);
        let seed = self.rand();
        self.shocks.push(Shock { pos: at, start: now, life: 0.7, reach: radius * 1.15, dust: 0.0, glow: [0.7, 1.5, 3.8], glow_fade: 1.5, air: 0.0, wander: 0.35, seed });
        let seed = self.rand();
        self.shocks.push(Shock { pos: at, start: now + 0.15, life: 1.0, reach: radius * 0.8, dust: 0.0, glow: [0.5, 1.1, 2.8], glow_fade: 1.5, air: 0.0, wander: 0.35, seed });
        let n = (radius / 3.0).clamp(30.0, 220.0) as u32;
        self.burst(Burst::new(Kind::Spark, (p + Vec3::Y * 10.0).to_array(), n).outward(0.5).speed(radius * 0.4, radius * 1.4).life(0.3, 0.9).size(2.2, 1.0).color(blue).intensity(7.0).cold().collide(false));
        self.burst(Burst::new(Kind::Glow, (p + Vec3::Y * 20.0).to_array(), 6).radius(radius * 0.3).speed(5.0, 20.0).life(0.4, 0.9).size(radius * 0.25, radius * 0.6).color(blue).intensity(2.0));
    }

    /// A missile's exhaust, from the nozzle at its tail back along `dir`, the way it flies: a
    /// flame white-hot at the nozzle and orange to its tip (a ribbon on the body's line: from any
    /// side it points along the body, and the body hides what is behind it), a glow on the nozzle
    /// (seen end on, from behind), sparks; as wide as the body is thick (`girth`), longer while it
    /// climbs out of its tube (`boost`), flickering. Where its smoke starts: the flame's tip.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn missile_flame(&mut self, id: u32, nozzle: Vec3, dir: Vec3, girth: f32, boost: bool, now: f32, dt: f32) -> Vec3 {
        let seed = id as f32 * 1.37;
        let flicker = 1.0 + 0.1 * (now * 29.0 + seed).sin() + 0.06 * (now * 47.0 + seed * 2.1).sin();
        let width = (girth * 0.6).clamp(2.0, 12.0);
        let length = width * if boost { 4.5 } else { 3.0 } * flicker;
        let tip = nozzle - dir * length;
        self.beams.push(BeamInstance::new(nozzle.to_array(), tip.to_array(), width, [2.4, 1.15, 0.4], 1.0).core(0.45).tapered(width * 0.5, 0.85).cover(0.35));
        self.additive.push(SpriteInstance::new(nozzle.to_array(), self.glow).scale(width * 0.034).tint([1.0, 0.72, 0.42]).brightness(4.0));
        self.exhaust_particles(nozzle, dir, dt);
        tip
    }

    /// A missile shot down in the sky: a flare, its pieces falling burning, a puff of smoke.
    pub(super) fn interception(&mut self, p: Vec3, now: f32) {
        self.flash(p, now, 0.25, 110.0, [1.0, 0.85, 0.6], 3.0);
        self.light(p, now, 0.6, 420.0, [4.0, 3.0, 1.8]);
        self.burst(Burst::new(Kind::Spark, p.to_array(), 60).outward(1.0).speed(80.0, 260.0).life(0.4, 1.2).size(2.4, 1.0).intensity(8.0).gravity(160.0).collide(false));
        self.burst(Burst::new(Kind::Ember, p.to_array(), 24).outward(1.0).speed(30.0, 120.0).life(2.0, 4.0).size(4.0, 2.0).gravity(140.0).intensity(5.0));
        self.burst(Burst::new(Kind::Fireball, p.to_array(), 2).radius(10.0).speed(4.0, 12.0).life(0.6, 0.9).size(40.0, 70.0));
        self.dark_puff(p, Vec3::new(0.0, 6.0, 0.0), now + 0.2, 4.0, 30.0, 110.0, 0.45);
    }

    /// A gun's muzzle: a flash thrown forward along the shot (a few glows, smaller the further
    /// out), and a puff of smoke drifting off it; `size` as the gun's shells are big. The glows
    /// ride along at `carry` (world units a second) with a gun on the move, made `step` seconds
    /// behind the muzzle at `p` (the step `update` gives them before they are first drawn).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn muzzle_blast(&mut self, p: Vec3, dir: Vec3, size: f32, carry: Vec3, step: f32, now: f32) {
        // (Not out of view: a battle of thousands fires a thousand times a second.)
        if let Some((lo, hi)) = self.view
            && (p.x < lo.x - 60.0 || p.x > hi.x + 60.0 || p.z < lo.y - 60.0 || p.z > hi.y + 60.0)
        {
            return;
        }
        for k in 0..3 {
            let f = k as f32;
            let rotation = self.rand() * std::f32::consts::TAU;
            self.emit(Particle {
                sprite: self.glow,
                // (Riding along with a gun on the move.)
                pos: p - carry * step + dir * (4.0 + f * 7.0) * size,
                vel: dir * 20.0 + carry,
                start: now,
                life: 0.07 + 0.02 * f,
                size0: (16.0 - f * 4.0) * size,
                size1: (8.0 - f * 2.0) * size,
                alpha: 0.9,
                additive: true,
                gravity: 0.0,
                tint: [1.0, 0.72, 0.38],
                brightness: 3.2 - f * 0.6,
                rotation,
            });
        }
        // (Smoke from the bigger guns.)
        if size >= 0.9 {
            let drift = dir * 18.0 + Vec3::new(0.0, 6.0, 0.0);
            self.puff_tinted(p + dir * 6.0 * size, drift, now + 0.02, 0.9 + 0.3 * size, 6.0 * size, 22.0 * size, 0.32, [0.82, 0.8, 0.77]);
        }
    }

    /// The camera's shake for a weapon's blast (TA's `shakemagnitude`), fading out with the
    /// distance from the middle of the view.
    pub(super) fn weapon_shake(&mut self, w: &ta_sim::WeaponType, p: Vec3) {
        self.shake_from(w.def.shake_magnitude as f32, p);
    }

    /// The same for anything that goes off at `p`, as strong as a weapon's of that `magnitude`.
    pub(super) fn shake_from(&mut self, magnitude: f32, p: Vec3) {
        if magnitude <= 0.0 {
            return;
        }
        let near = match self.view {
            Some((lo, hi)) => {
                let middle = (lo + hi) * 0.5;
                1.0 - (glam::Vec2::new(p.x, p.z) - middle).length() / SHAKE_REACH
            }
            None => 1.0,
        };
        if near > 0.0 {
            self.shake = self.shake.max((magnitude * 0.6 * near).min(24.0));
        }
    }
}

/// The colour of a weapon's impact (its flash and the light it casts): a laser's or lightning's
/// own, an EMP's blue, the warm orange of everything that burns.
pub(super) fn impact_tint(w: &ta_sim::WeaponType, sim: &Sim) -> [f32; 3] {
    use ta_data::RenderType;
    if w.def.paralyzer {
        return [0.55, 0.75, 1.0];
    }
    // (A mod's true colour, paled as a laser's is.)
    if let Some(c) = w.def.look.rgb_color {
        return super::beam_color(c).map(|v| 0.35 + 0.65 * v);
    }
    match w.def.render_type {
        RenderType::Laser | RenderType::Lightning => {
            let c = super::beam_color(super::weapon_color(w, sim));
            // (Paled a little: a pure green or violet flash reads as paint, not light.)
            c.map(|v| 0.35 + 0.65 * v)
        }
        _ => [1.0, 0.62, 0.3],
    }
}

/// Where a shock front is at `now`: how far out its front has run, how far its dust trails
/// behind it, how far through its life it is, its dust's opacity and the shares of its light and
/// its air's heat left; none before it starts or once it has gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ShockFront {
    pub radius: f32,
    pub trail: f32,
    pub age: f32,
    pub dust: f32,
    pub light: f32,
    pub air: f32,
}

pub(super) fn shock_front(s: &Shock, now: f32) -> Option<ShockFront> {
    if now < s.start || now - s.start >= s.life {
        return None;
    }
    let t = ((now - s.start) / s.life).clamp(0.0, 1.0);
    // Fast at first, slowing as it spreads, as a blast's front does.
    let radius = s.reach * (1.0 - (1.0 - t).powi(3));
    if radius < 1.0 {
        return None;
    }
    // Trailing further behind as it goes, the dust spreading out (a ring from the start, not a
    // disc: the fireball fills the middle); thinning, faded in over its first moment (not a small
    // ring popping up) and out over the rest.
    let trail = (3.0 + radius * 0.22) * (1.0 + 0.6 * t);
    let dust = s.dust * (t / 0.05).min(1.0) * (1.0 - t).powf(1.4);
    // (The air it pushes out cools and slows quickest: gone well before its dust settles.)
    Some(ShockFront { radius, trail, age: t, dust, light: (1.0 - t).powf(s.glow_fade), air: (1.0 - t).powi(3) })
}

/// Whether any of a front's band (its dust ahead of the front, its front at its furthest out: the
/// band `shock.wgsl`'s `band_span` gives) lies on the ground in `view` (the ground's rectangle in
/// view; none: all of it is).
pub(super) fn front_in_view(view: Option<(glam::Vec2, glam::Vec2)>, pos: Vec3, front: &ShockFront, wander: f32) -> bool {
    let reach = front.radius * (1.0 + 0.11 * wander) + front.trail * 0.85 + 2.0;
    view.is_none_or(|(lo, hi)| pos.x + reach >= lo.x && pos.x - reach <= hi.x && pos.z + reach >= lo.y && pos.z - reach <= hi.y)
}

/// The billows of dust a shockwave raises (its blast `radius` wide, its middle `p` on the
/// ground): low, in the ground's colour, flung out along the ground and slowed by the air, so they
/// ride out behind its front (`reach` far in `life` seconds) and hang there a moment, thinning.
pub(super) fn shock_dust(p: Vec3, radius: f32, reach: f32, life: f32) -> Burst {
    // (Out to about `reach` as the drag slows them: a particle flung at v goes v / drag.)
    let drag = 2.4;
    let speed = reach * drag;
    let n = (10.0 + radius * 0.3).min(80.0) as u32;
    let size = radius.min(220.0);
    Burst::new(Kind::Dust, [p.x, p.y + 3.0, p.z], n)
        .ground_color()
        .color([1.3; 3])
        .radius(radius * 0.2)
        .vertical(0.05)
        .outward(0.1)
        .speed(speed * 0.55, speed * 0.95)
        .drag(drag)
        .life(life * 1.6, life * 2.8)
        .size(size * 0.45, size * 1.2)
        .gravity(-4.0)
        .intensity(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shock(start: f32, life: f32, reach: f32, dust: f32) -> Shock {
        Shock { pos: Vec3::ZERO, start, life, reach, dust, glow: SHOCK_GLOW, glow_fade: 6.0, air: 1.0, wander: 1.0, seed: 0.3 }
    }

    #[test]
    fn a_shock_front_runs_out_slowing_and_thins_as_it_goes() {
        let s = shock(10.0, 0.8, 200.0, 0.6);
        // Nothing before it starts, nor once its life is over.
        assert!(shock_front(&s, 9.99).is_none());
        assert!(shock_front(&s, 10.8).is_none());
        let fronts: Vec<ShockFront> = (1..16).filter_map(|i| shock_front(&s, 10.0 + 0.05 * i as f32)).collect();
        assert_eq!(fronts.len(), 15);
        for w in fronts.windows(2) {
            assert!(w[1].radius > w[0].radius && w[1].trail > w[0].trail && w[1].age > w[0].age, "{w:?}");
            assert!(w[1].light < w[0].light && w[1].air < w[0].air, "{w:?}");
        }
        // Fast at first, slowing, never past its reach.
        let steps: Vec<f32> = fronts.windows(2).map(|w| w[1].radius - w[0].radius).collect();
        assert!(steps.windows(2).all(|p| p[1] < p[0]), "{steps:?}");
        assert!(fronts.iter().all(|f| f.radius <= 200.0));
        // Its dust faded in over its first moments (no ring popping up), then out: all but gone
        // by its end, and its air gone before its dust.
        let first = shock_front(&s, 10.01).unwrap();
        let peak = fronts.iter().map(|f| f.dust).fold(0.0, f32::max);
        assert!(first.dust < 0.5 * peak && peak <= 0.6 && peak > 0.3, "{} {peak}", first.dust);
        let last = fronts.last().unwrap();
        assert!(last.dust < 0.05 * peak && last.air < last.dust / s.dust, "{last:?}");
    }

    #[test]
    fn fronts_wholly_out_of_view_are_left_out() {
        let view = Some((glam::Vec2::new(1000.0, 1000.0), glam::Vec2::new(2000.0, 1600.0)));
        let front = ShockFront { radius: 100.0, trail: 20.0, age: 0.3, dust: 0.5, light: 0.2, air: 0.3 };
        // Its band's outer edge: 100 x 1.11 + 20 x 0.85 + 2 = 130 out.
        assert!(front_in_view(view, Vec3::new(1500.0, 0.0, 1300.0), &front, 1.0), "in the middle");
        assert!(front_in_view(view, Vec3::new(880.0, 0.0, 1300.0), &front, 1.0), "its edge reaching in");
        assert!(!front_in_view(view, Vec3::new(860.0, 0.0, 1300.0), &front, 1.0), "all of it out to the left");
        assert!(!front_in_view(view, Vec3::new(1500.0, 0.0, 1740.0), &front, 1.0), "all of it beyond the far edge");
        assert!(front_in_view(view, Vec3::new(1500.0, 0.0, 1740.0), &ShockFront { radius: 200.0, ..front }, 1.0), "once grown");
        assert!(front_in_view(None, Vec3::new(-9000.0, 0.0, 0.0), &front, 1.0), "no view: all of it is");
    }

    #[test]
    fn a_shockwaves_dust_rides_out_about_as_far_as_its_front() {
        for radius in [SHOCK_FROM, 55.0, 102.0, 475.0] {
            let reach = (radius * SHOCK_REACH).min(900.0);
            let b = shock_dust(Vec3::new(100.0, 20.0, 300.0), radius, reach, 0.7);
            // (A particle flung at v against a drag d goes v / d: behind the front, most of the way.)
            let (near, far) = (b.speed[0] / b.drag, b.speed[1] / b.drag);
            assert!(near > 0.4 * reach && far < reach, "{radius}: {near}..{far} of {reach}");
            assert!((10..=80).contains(&b.count) && b.ground_color, "{radius}: {}", b.count);
            assert!(b.vertical < 0.2, "{radius}: flung out along the ground");
        }
        let small = shock_dust(Vec3::ZERO, 55.0, 143.0, 0.7);
        let big = shock_dust(Vec3::ZERO, 475.0, 900.0, 1.7);
        assert!(big.count > small.count && big.size[1] > small.size[1]);
    }
}
