//! The war over the world seen from orbit: what flies over it, where and when, and what it leaves. The missiles go up
//! from one land's towns and come down on another's, one after another for as long as anybody looks: the first of them as
//! they were set out by hand, the rest as they fall out. All of it follows from the clock alone.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, Vec4};

use super::art;
use super::{Lies, SPEED, View, dip};

/// The most that has come down on the world and is still seen, at once (as in the shaders).
pub(super) const HITS: usize = 16;
/// How long a warhead's cloud stands (seconds).
pub(super) const STANDS: f32 = 8.5;
/// Seconds between one missile's start and the next one's.
const APART: f32 = 1.05;
/// How long a missile's smoke is still seen once its engines have stopped (seconds).
const LINGERS: f32 = 5.6;
/// How high the air is for a warhead that comes back into it, and for an engine's smoke to keep together.
const REENTRY: f32 = 0.0125;

/// A missile, or what goes up to meet one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flight {
    /// Where it starts and where each of its warheads comes down (on the world's ground, at this moment).
    pub from: Vec3,
    pub to: Vec<Vec3>,
    /// How high it goes, and how long it takes (seconds).
    pub high: f32,
    pub takes: f32,
    /// How much of its way its engines burn.
    pub burns: f32,
    /// How long it has been going (seconds).
    pub going: f32,
    /// How far on its way it is met by another and ends, if it is (0 to 1).
    pub met: Option<f32>,
    /// What goes up to meet another: where that is (its own way ends there).
    pub meets: Option<Vec3>,
    /// A number of its own, 0 to 1.
    pub own: f32,
}

/// A warhead that has come down, or a missile that was met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hit {
    pub at: Vec3,
    /// How long ago (seconds), and how great it is (1 as a rule).
    pub age: f32,
    pub great: f32,
    /// High over the world, where one missile met another.
    pub aloft: bool,
    pub own: f32,
}

/// What there is of the war at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct War {
    pub flights: Vec<Flight>,
    pub hits: Vec<Hit>,
}

/// A number of `k`'s own, 0 to 1: the `nth` of as many as it needs.
fn own(k: i32, nth: u32) -> f32 {
    let mut h = (k as u32).wrapping_mul(0x8da6_b343) ^ nth.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xff_ffff) as f32 / 16_777_216.0
}

fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Flight {
    /// How far on its way it is `going` seconds after its start (0 to 1): slowly off the ground, then ever faster, then
    /// as fast as it has become.
    fn come(&self, going: f32) -> f32 {
        let gathers = if self.meets.is_some() { 0.22 } else { 0.15 };
        let gone = |t: f32| t + gathers * ((-t / gathers).exp() - 1.0);
        gone((going / self.takes).max(0.0)) / gone(1.0)
    }

    /// Where its `warhead` is so far on its way `s`: all in one until they part, over the top of it.
    pub fn at(&self, s: f32, warhead: usize) -> Vec3 {
        let s = s.clamp(0.0, 1.0);
        if let Some(meets) = self.meets {
            // (Straight up to begin with, then over to where it is going.)
            let (from, to) = (self.from, meets.normalize());
            let over = from.lerp(to, s * s * (1.7 - 0.7 * s)).normalize();
            return over * (1.0 + (meets.length() - 1.0) * s);
        }
        let to = self.to[0].lerp(self.to[warhead.min(self.to.len() - 1)], smoothstep(0.50, 1.0, s)).normalize();
        // (Steep off the ground, flatter down to it again.)
        let along = s + 0.10 * (TAU * s).sin() * -1.0 * (1.0 - s);
        let whole = self.from.dot(to).clamp(-1.0, 1.0).acos();
        let there = (self.from * ((1.0 - along) * whole).sin() + to * (along * whole).sin()) / whole.sin().max(1e-4);
        there.normalize() * (1.0 + self.high * (PI * s).sin().max(0.0).powf(0.86))
    }

    /// How far it is now, held where it ends.
    pub fn now(&self) -> f32 {
        self.come(self.going).min(self.met.unwrap_or(1.0))
    }

    /// Whether it is still on its way.
    pub fn flies(&self) -> bool {
        self.going >= 0.0 && self.come(self.going) < self.met.unwrap_or(1.0)
    }

    /// How long after its start it is so far on its way.
    fn when(&self, s: f32) -> f32 {
        let (mut from, mut to) = (0.0, self.takes * 1.2);
        for _ in 0..24 {
            let half = (from + to) * 0.5;
            if self.come(half) < s { from = half } else { to = half }
        }
        (from + to) * 0.5
    }
}

/// Where a place of the pictures' square (0..1 across and up it) lies on the world, over ground that `lies` so: the one
/// of those it repeats at that is nearest to the middle of what is seen.
fn on_the_ground(place: [f32; 2], lies: Lies) -> Vec3 {
    let g = lies.corner + Vec2::from(place) * lies.side;
    let middle = Vec2::new(0.0, 0.5 * dip(super::HIGH));
    let off = g - Vec2::new(0.0, lies.gone) - middle;
    let p = off - (off / lies.side).round() * lies.side + middle;
    let ((a, b), (c, d)) = (p.x.sin_cos(), p.y.sin_cos());
    Vec3::new(a, b * d, -b * c)
}

/// A town in the piece of the world from `aside` and `along` (degrees from under the eye: to the right, and ahead) so
/// far to each side, one of the larger there as a rule; the middle of it where there is none.
fn town(aside: f32, along: f32, reach: f32, lies: Lies, luck: f32) -> Vec3 {
    let wanted = { let ((a, b), (c, d)) = (aside.to_radians().sin_cos(), along.to_radians().sin_cos()); Vec3::new(a, b * d, -b * c) };
    let near = reach.to_radians().cos();
    let there: Vec<Vec3> = art::towns().iter().take(900).map(|t| on_the_ground([t[0], t[1]], lies)).filter(|p| p.dot(wanted) > near).take(6).collect();
    there.get((luck * luck * there.len() as f32) as usize).copied().unwrap_or(wanted)
}

/// The missile that starts as the `k`th, seen `going` seconds later.
fn flight(k: i32, going: f32, lies: Lies) -> Flight {
    // (Its towns are those that lay there as it started: the ground has gone on under the eye since.)
    let then = Lies { gone: lies.gone - SPEED * going, ..lies };
    let on = |p: Vec3| glam::Quat::from_rotation_x(SPEED * going) * p;
    // From one side of the picture to the other, as a rule from the far lands to the near ones.
    let side = if own(k, 9) < 0.5 { -1.0 } else { 1.0 };
    // (So far to the side as the picture shows there, the more the farther off.)
    let place = |from: f32, more: f32, of: f32, along: f32, reach: f32, luck: f32| town(from * (of + more) * (5.0 + 0.44 * (along - 6.7)), along, reach, then, luck);
    let far = place(side, 0.95 * own(k, 3), 0.35, 17.3 + 2.6 * own(k, 4), 2.6, own(k, 12));
    let near = place(-side, 0.90 * own(k, 5), 0.06, 8.6 + 5.6 * own(k, 6), 1.6, own(k, 13));
    let (from, to) = if own(k, 7) < 0.42 { (near, far) } else { (far, near) };
    let warheads = match (own(k, 14) * 10.0) as u32 { 0..5 => 1, 5..7 => 2, _ => 3 };
    let apart = (0.9 + 1.5 * own(k, 15)).to_radians();
    let round = own(k, 16) * TAU;
    let out = to.any_orthonormal_pair();
    let to: Vec<Vec3> = (0..warheads).map(|n| {
        let (s, c) = (round + n as f32 * 2.4).sin_cos();
        on(if n == 0 { to } else { (to + (out.0 * s + out.1 * c) * apart * (0.5 + 0.5 * own(k, 17 + n))).normalize() })
    }).collect();
    let met = (own(k, 10) < 0.20).then(|| 0.44 + 0.26 * own(k, 11));
    Flight { from: on(from), to, high: 0.040 + 0.044 * own(k, 8), takes: 7.4 + 2.2 * own(k, 1), burns: 0.34 + 0.08 * own(k, 2), going, met, meets: None, own: own(k, 21) }
}

/// What goes up to meet the missile `of`, if anything does, from the ground under where they meet.
fn answer(of: &Flight, k: i32) -> Option<Flight> {
    let met = of.at(of.met?, 0);
    let takes = 2.5 + 0.7 * own(k, 31);
    let gone = of.going - (of.when(of.met?) - takes);
    let (s, c) = (own(k, 32) * TAU).sin_cos();
    let out = met.normalize().any_orthonormal_pair();
    let from = (met.normalize() + (out.0 * s + out.1 * c) * (1.6 + 2.0 * own(k, 33)).to_radians()).normalize();
    (gone > 0.0).then_some(Flight { from, to: Vec::new(), high: 0.0, takes, burns: 1.0, going: gone, met: None, meets: Some(met), own: own(k, 34) })
}

/// The war `time` seconds into it, over ground that `lies` so.
pub(super) fn war(time: f32, lies: Lies) -> War {
    let mut war = War::default();
    let last = (time / APART).ceil() as i32;
    for k in (last - 24..=last).rev() {
        let going = time - (k as f32 + 0.55 * own(k, 30)) * APART;
        if going < 0.0 {
            continue;
        }
        let flight = flight(k, going, lies);
        for (n, &to) in flight.to.iter().enumerate() {
            if let Some(met) = flight.met {
                let age = going - flight.when(met);
                if n == 0 && (0.0..STANDS).contains(&age) {
                    war.hits.push(Hit { at: flight.at(met, 0), age, great: 1.0, aloft: true, own: own(k, 40) });
                }
                continue;
            }
            // (Those that part from it come down a little later, one after another.)
            let age = going - flight.takes - 0.34 * n as f32;
            if (0.0..STANDS).contains(&age) {
                war.hits.push(Hit { at: to, age, great: 0.72 + 0.62 * own(k, 41 + n as u32).powi(2), aloft: false, own: own(k, 44 + n as u32) });
            }
        }
        war.flights.extend(answer(&flight, k).filter(|a| a.going < a.takes + LINGERS * 0.6));
        if going < flight.takes + LINGERS {
            war.flights.push(flight);
        }
    }
    // (The newest are kept where there are too many.)
    war.hits.sort_by(|a, b| a.age.total_cmp(&b.age));
    war.hits.truncate(HITS);
    war
}

// ---- As it is drawn ----------------------------------------------------------------------------

/// A corner of a ribbon of light or smoke, where it is on the picture.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Corner {
    /// Where on the picture (-1..1, up and to the right), how far from the eye, and how far across the ribbon (-1..1).
    pub at: [f32; 4],
    /// The light it gives (rgb), and how much of what is behind it it hides.
    pub light: [f32; 4],
    /// How far along it is (world radii), how hollow (0 a thread, 1 a shell), how much its smoke is torn, and its number.
    pub kind: [f32; 4],
}

/// The air and the sun as the ribbons are lit by them.
fn sunlit(p: Vec3, sun: Vec3) -> Vec3 {
    let r = p.length();
    let mu = p.dot(sun) / r;
    // (Where the ground is not between: as `past_the_ground` in the shader.)
    let low = r * (1.0 - mu * mu).max(0.0).sqrt();
    let past = if mu >= 0.0 { 1.0 } else { smoothstep(0.9988, 1.0045, low) };
    if past <= 0.0 { Vec3::ZERO } else { super::LIGHT * super::through_the_air(p, sun) * past }
}

/// One ribbon on its way to the graphics card: places along it, each with its width, light and kind.
struct Ribbon {
    points: Vec<(Vec3, f32, Vec4, [f32; 3])>,
    own: f32,
}

impl Ribbon {
    /// Into `out` as triangles, `least` the narrowest it is drawn (pixels: what is narrower is as much fainter).
    fn into(self, view: &View, (w, h): (f32, f32), least: f32, out: &mut Vec<Corner>) {
        let seen: Vec<(Vec2, f32, f32, bool)> = self.points.iter().map(|&(p, ..)| {
            let (x, y, scale, _) = view.seen_at(p, w, h);
            let ahead = (p - view.eye).dot(view.ahead) > 0.01;
            (Vec2::new(x, y), scale, p.distance(view.eye), ahead)
        }).collect();
        let corner = |k: usize, side: f32| -> Corner {
            let (at, scale, off, _) = seen[k];
            let (_, wide, light, kind) = self.points[k];
            let (a, b) = (seen[k.saturating_sub(1)].0, seen[(k + 1).min(seen.len() - 1)].0);
            let along = (b - a).normalize_or(Vec2::X);
            let half = (wide * scale).max(least);
            let fainter = (wide * scale / half).clamp(0.0, 1.0);
            let p = at + Vec2::new(-along.y, along.x) * side * half;
            Corner { at: [p.x / w * 2.0 - 1.0, 1.0 - p.y / h * 2.0, off, side], light: [light.x * fainter, light.y * fainter, light.z * fainter, light.w * fainter], kind: [kind[0], kind[1], kind[2], self.own] }
        };
        for k in 1..self.points.len() {
            if seen[k - 1].3 && seen[k].3 {
                let [a, b, c, d] = [corner(k - 1, -1.0), corner(k - 1, 1.0), corner(k, -1.0), corner(k, 1.0)];
                out.extend([a, b, c, c, b, d]);
            }
        }
    }
}

/// How many pieces a missile's smoke is drawn in.
const PIECES: usize = 72;

impl War {
    /// Its ribbons on a picture `size` pixels large: smoke and fire of the engines, warheads coming back into the air.
    pub fn ribbons(&self, view: &View, size: (f32, f32)) -> Vec<Corner> {
        let mut out = Vec::new();
        let px = size.1 / 1080.0;
        for f in &self.flights {
            self.smoke(f, view, size, px, &mut out);
            if f.flies() && f.meets.is_none() {
                for n in 0..f.to.len() {
                    warhead(f, n, view, size, px, &mut out);
                }
            } else if f.meets.is_none() && f.met.is_none() {
                // (The last of each to come down.)
                for n in 1..f.to.len() {
                    if f.going < f.takes + 0.34 * n as f32 {
                        warhead(f, n, view, size, px, &mut out);
                    }
                }
            }
        }
        for hit in self.hits.iter().filter(|h| h.aloft) {
            pieces(hit, view, size, px, &mut out);
        }
        out
    }

    /// The smoke one leaves while its engines burn: a thread in the thick of the air; over it a bell that opens wide, lit by
    /// the sun from behind the world while the lands under it lie in the night.
    fn smoke(&self, f: &Flight, view: &View, size: (f32, f32), px: f32, out: &mut Vec<Corner>) {
        let fires = f.when(f.burns.min(f.met.unwrap_or(1.0))).min(f.going);
        if fires <= 0.02 {
            return;
        }
        let answers = f.meets.is_some();
        // How bright its engines still burn: they die down in a quarter of a second (those of one that meets another go with it).
        let burning = if f.flies() { (1.0 - (f.going - fires) * 4.0).clamp(0.0, 1.0) } else { 0.0 };
        let lingers = if answers { LINGERS * 0.55 } else { LINGERS };
        let points = (0..=PIECES).map(|k| {
            // (More of them near the engine, where it changes most.)
            let back = (k as f32 / PIECES as f32).powf(1.7);
            let left = fires * (1.0 - back);
            let age = f.going - left;
            let p = f.at(f.come(left), 0);
            let high = p.length() - 1.0;
            // Where the air is thin the smoke flies apart as fast as it left the engine.
            let thin = smoothstep(0.003, 0.020, high);
            let bell = if answers { 0.35 } else { 1.0 };
            let wide = 0.00013 + 0.00024 * (age * 1.2).min(3.0) + bell * thin * (0.0040 * age.max(0.0).sqrt() + 0.0011 * age);
            // (It is blown about by the winds it goes up through.)
            let side = p.any_orthonormal_vector();
            let blown = 0.0010 * age.min(5.0) * ((high * 900.0 + f.own * 40.0).sin() * 0.6 + (high * 2100.0 + f.own * 90.0).sin() * 0.4) * (1.0 - thin);
            let p = p + side * blown;
            let sun = sunlit(p, view.sun);
            let old = (1.0 - age / lingers).clamp(0.0, 1.0);
            // (Once the engines have stopped its end thins out to nothing, farther and farther back.)
            let stopped = f.going - fires;
            let dies = if stopped <= 0.0 { 1.0 } else { smoothstep(0.0, (stopped * 3.0).clamp(1e-3, 0.34 * fires.max(0.01)), fires - left) };
            let much = (0.00046 / wide).min(1.0) * old * old * smoothstep(0.0, 0.05, left / fires + 0.02) * dies;
            let fresh = (-age * 5.0).exp();
            let moon = Vec3::new(0.030, 0.042, 0.068) * smoothstep(-0.05, 0.3, p.normalize().dot(super::MOON.normalize()));
            let mut light = (sun * (0.26 + 0.50 * thin) + moon) * much * 1.15;
            // The engine's own light on it, and on what it has just left.
            light += Vec3::new(1.0, 0.58, 0.26) * fresh * 1.5 * burning * dies * (0.0009 / wide).min(1.0);
            (p, wide, light.extend(0.55 * much * (1.0 - thin)), [left, thin * (-age * 0.55).exp(), 0.35 + 0.65 * (1.0 - (-age * 1.1).exp())])
        }).collect();
        Ribbon { points, own: f.own }.into(view, size, 0.75 * px, out);
        if burning > 0.0 {
            // The engine: a white point, its glow about it, and the flame behind it.
            let s = f.now();
            let (p, behind) = (f.at(s, 0), f.at((s - 0.018).max(0.0), 0));
            let high = smoothstep(0.003, 0.020, p.length() - 1.0);
            let flame = if answers { Vec3::new(0.70, 0.84, 1.0) } else { Vec3::new(1.0, 0.80, 0.52) } * burning * burning;
            let long = (0.0030 + 0.0042 * high) * if answers { 0.6 } else { 1.0 } * burning;
            let back = (behind - p).normalize_or(-p);
            let points = (0..=6).map(|k| { let t = k as f32 / 6.0; (p + back * long * t, 0.00032 * (1.0 + 2.2 * t * high), (flame * 7.0 * (1.0 - t).powi(2)).extend(0.0), [t, 0.0, 0.0]) }).collect();
            Ribbon { points, own: f.own }.into(view, size, 1.1 * px, out);
            glow(p, 0.0070 + 0.0050 * high, flame * 0.55, view, size, out);
        }
    }
}

/// A warhead on its way after the engines have stopped: a faint star while the sun has it, then fire as it comes back into
/// the air.
fn warhead(f: &Flight, n: usize, view: &View, size: (f32, f32), px: f32, out: &mut Vec<Corner>) {
    let going = f.going - 0.34 * n as f32;
    let s = f.come(going).min(1.0);
    let met = f.met.unwrap_or(1.0);
    if s <= f.burns || s >= met || (n > 0 && s < 0.50) {
        return;
    }
    let p = f.at(s, n);
    let high = p.length() - 1.0;
    let dot = |points: Vec<(Vec3, f32, Vec4, [f32; 3])>, least: f32, out: &mut Vec<Corner>| Ribbon { points, own: f.own }.into(view, size, least * px, out);
    let behind = |by: f32| f.at((s - by).max(0.0), n);
    if high > REENTRY || s < 0.5 {
        // (It turns over as it goes, and glints.)
        let glint = 0.55 + 0.45 * (going * 5.0 + f.own * 40.0 + n as f32).sin().powi(3);
        let sun = sunlit(p, view.sun).min(Vec3::splat(1.2)) * 0.9 * glint + Vec3::new(0.10, 0.12, 0.17);
        // (And a thread of light behind it, which shows where it goes.)
        let points = (0..=12).map(|k| { let t = k as f32 / 12.0; (behind(0.10 * t), 0.0002, (sun * if k == 0 { 1.6 } else { 0.42 * (1.0 - t).powi(2) }).extend(0.0), [0.0; 3]) }).collect();
        dot(points, 0.8, out);
        return;
    }
    // Coming in: white-hot at its point, a trail behind it that cools from yellow to red.
    let hot = smoothstep(REENTRY, REENTRY * 0.35, high);
    let points = (0..=18).map(|k| {
        let t = k as f32 / 18.0;
        let light = Vec3::new(1.0, 0.86 - 0.52 * t, 0.66 - 0.62 * t.sqrt()) * 5.5 * (1.0 - t).powi(2) * (0.12 + 0.88 * hot);
        (behind(0.085 * t * (0.35 + 0.65 * hot)), 0.00026 + 0.00030 * t, light.extend(0.0), [t, 0.0, 0.25])
    }).collect();
    dot(points, 1.0, out);
    glow(p, 0.0058, Vec3::new(1.0, 0.66, 0.36) * 0.50 * hot, view, size, out);
}

/// What is left of two that met: pieces that fly apart and fall, burning as they come into the air.
fn pieces(hit: &Hit, view: &View, size: (f32, f32), px: f32, out: &mut Vec<Corner>) {
    const LAST: f32 = 4.5;
    if hit.age >= LAST {
        return;
    }
    let up = hit.at.normalize();
    let (side, other) = up.any_orthonormal_pair();
    for k in 0..16 {
        let luck = |nth: u32| own((hit.own * 1.0e6) as i32 + k, 60 + nth);
        let (s, c) = (luck(0) * TAU).sin_cos();
        let rise = luck(1) * 2.0 - 1.0;
        let flat = (1.0 - rise * rise).sqrt();
        let speed = 0.0045 + 0.0120 * luck(2);
        let fly = (side * s + other * c) * flat + up * rise;
        let lives = LAST * (0.45 + 0.55 * luck(3));
        let at = |age: f32| hit.at + fly * speed * (1.0 - (-age * 0.9).exp()) / 0.9 - up * 0.0011 * age * age;
        let old = (1.0 - hit.age / lives).max(0.0);
        if old <= 0.0 || at(hit.age).length() < 1.0005 {
            continue;
        }
        // (They tumble, and flash as the sun strikes them.)
        let glint = 0.35 + 0.65 * (hit.age * (9.0 + 14.0 * luck(4)) + luck(5) * TAU).sin().max(0.0).powi(4);
        let hot = Vec3::new(1.0, 0.62, 0.30) * (-hit.age * 1.4).exp() * 2.4;
        let light = (hot + sunlit(at(hit.age), view.sun).min(Vec3::splat(1.5)) * glint * 0.9) * old;
        let points = (0..=3).map(|n| { let t = n as f32 / 3.0; (at((hit.age - t * 0.45).max(0.0)), 0.00013, (light * (1.0 - t)).extend(0.0), [0.0; 3]) }).collect();
        Ribbon { points, own: luck(6) }.into(view, size, 0.7 * px, out);
    }
}

/// A soft light round `p`, `wide` in the world's radii.
fn glow(p: Vec3, wide: f32, light: Vec3, view: &View, (w, h): (f32, f32), out: &mut Vec<Corner>) {
    let (x, y, scale, _) = view.seen_at(p, w, h);
    if (p - view.eye).dot(view.ahead) <= 0.01 {
        return;
    }
    let off = p.distance(view.eye);
    let half = wide * scale;
    let corner = |a: f32, b: f32| Corner { at: [(x + a * half) / w * 2.0 - 1.0, 1.0 - (y + b * half) / h * 2.0, off, a], light: [light.x, light.y, light.z, 0.0], kind: [b, -1.0, 0.0, 0.0] };
    let [a, b, c, d] = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)];
    out.extend([a, b, c, c, b, d]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orbit::{CORNERS, Shot, View};

    fn seen(time: f32) -> View {
        View::sunrise(&Shot { come: (time / 14.0).min(1.0), time, aspect: 16.0 / 9.0, ..Default::default() })
    }

    /// From the first moment on, and for as long as a load may take, something flies, more than one at a time, and no more
    /// has come down than there is room for; all of it is somewhere, and the same whenever that moment is asked for.
    #[test]
    fn the_war_goes_on() {
        for k in 0..600 {
            let view = seen(k as f32 * 0.37);
            let war = &view.fought;
            assert!(war.flights.iter().filter(|f| f.flies()).count() >= 3, "{k}: {}", war.flights.len());
            assert!(!war.hits.is_empty() && war.hits.len() <= HITS, "{k}: {}", war.hits.len());
            for f in &war.flights {
                assert!((f.from.length() - 1.0).abs() < 1e-3 && f.to.iter().all(|p| (p.length() - 1.0).abs() < 1e-3), "{f:?}");
                let p = f.at(f.now(), 0);
                assert!(p.is_finite() && (0.9999..1.12).contains(&p.length()), "{k}: {p} of {f:?}");
            }
            assert!(war.hits.iter().all(|h| h.at.is_finite() && (0.0..STANDS).contains(&h.age)), "{k}");
        }
        assert_eq!(seen(7.3).fought, seen(7.3).fought);
    }

    /// A missile goes up from its town and each of its warheads comes down on another; what goes up to meet one meets it.
    #[test]
    fn each_gets_where_it_is_going() {
        let (mut parted, mut met) = (0, 0);
        for k in 0..200 {
            let lies = Lies { corner: super::super::CORNER, side: super::super::SIDE, gone: 0.1 };
            let f = flight(k, 1.0, lies);
            assert!(f.at(0.0, 0).distance(f.from) < 1e-3, "{f:?}");
            assert!(f.from.distance(f.to[0]) > 0.02, "it goes somewhere: {f:?}");
            for (n, &to) in f.to.iter().enumerate() {
                assert!(f.at(1.0, n).distance(to) < 1e-3, "{n} of {f:?}");
            }
            parted += (f.to.len() > 1) as usize;
            if let Some(a) = answer(&Flight { going: f.takes, ..f.clone() }, k) {
                met += 1;
                assert!(a.at(0.0, 0).distance(a.from) < 1e-3 && a.at(1.0, 0).distance(f.at(f.met.unwrap(), 0)) < 1e-3, "{a:?}");
            }
        }
        assert!((40..160).contains(&parted) && (15..80).contains(&met), "{parted} part, {met} are met");
    }

    /// Where the engines of one have stopped its smoke comes to nothing: it is never cut off.
    #[test]
    fn smoke_ends_in_nothing() {
        let mut ends = 0;
        for k in 0..40 * 60 {
            let view = seen(k as f32 / 60.0);
            for f in view.fought.flights.iter().filter(|f| !f.flies() || f.now() > f.burns) {
                let mut out = Vec::new();
                view.fought.smoke(f, &view, (1920.0, 1080.0), 1.0, &mut out);
                // (Its first corners are where the engines stopped.)
                if let Some(end) = out.first() {
                    assert!(end.light.iter().all(|v| *v == 0.0), "{k}: {:?} after {} s", end.light, f.going);
                    ends += 1;
                }
            }
        }
        assert!(ends > 2000, "{ends}");
    }

    /// Nothing jumps: from one picture to the next each goes on a little from where it was, and what came down stays where
    /// it is on the ground that goes by.
    #[test]
    fn nothing_jumps() {
        const STEP: f32 = 1.0 / 60.0;
        let mut before = seen(3.0).fought;
        for k in 1..900 {
            let now = seen(3.0 + k as f32 * STEP).fought;
            for hit in now.hits.iter().filter(|h| h.age > STEP * 1.5) {
                let was = before.hits.iter().filter(|h| h.own == hit.own && (h.age + STEP - hit.age).abs() < 1e-3).map(|h| h.at.distance(hit.at)).fold(9.0, f32::min);
                assert!(was < 2.0 * SPEED * STEP + 1e-4, "{k}: {was} for {hit:?}");
            }
            for f in now.flights.iter().filter(|f| f.going > STEP * 1.5 && f.meets.is_none()) {
                let was = before.flights.iter().filter(|b| b.own == f.own && b.meets.is_none()).map(|b| b.at(b.now(), 0).distance(f.at(f.now(), 0))).fold(9.0, f32::min);
                assert!(was < 0.0035, "{k}: {was} for {f:?}");
            }
            before = now;
        }
    }

    /// Enough of it comes down where it is seen in the first quarter of a minute, near and far, on both sides; and all its
    /// smoke and fire has room on the graphics card.
    #[test]
    fn enough_of_it_is_seen() {
        let (w, h) = (1920.0, 1080.0);
        let (mut left, mut right, mut near, mut most) = (0, 0, 0, 0);
        for k in 0..150 {
            let view = seen(2.6 + k as f32 * 0.1);
            for hit in view.fought.hits.iter().filter(|h| h.age < 0.1) {
                let (x, y, _, there) = view.seen_at(hit.at * 1.003, w, h);
                if there && (0.0..w).contains(&x) && (0.0..h).contains(&y) {
                    *if x < w * 0.5 { &mut left } else { &mut right } += 1;
                    near += (!hit.aloft && y > h * 0.66) as usize;
                }
            }
            most = most.max(view.fought.ribbons(&view, (w, h)).len());
        }
        assert!(left >= 4 && right >= 4 && near >= 3, "{left} to the left, {right} to the right, {near} near by");
        assert!(most > 1000 && most < CORNERS * 3 / 4, "{most} corners");
    }
}
