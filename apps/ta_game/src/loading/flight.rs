//! The one shot a battle opens with: the map lifts off the page it was chosen on, night falls over it,
//! and it is lit again from where the players start as far as the loading has come; then the camera
//! drops to where the player begins, and the battle is there under it.
//!
//! [`Flight`] is its time, [`Moment`] what of it is over at a moment, and the functions after them the
//! places its camera goes through. Nothing here draws (`scene.rs` does) or waits for anything: the
//! battle is handed over as soon as it is loaded, and what is left of the shot plays over it.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::Vec2;
use ta_render::sand_table::{Ground, Pose, Shot, Sight};
use ta_render::{Camera, CameraMode};
use ta_ui::motion::{clamp01, in_out_cubic, lerp, out_cubic, smooth};

/// How long the map takes from the page to where it stands while the battle loads; when the light
/// starts over it (seconds in).
const OPEN: f32 = 0.60;
const LIGHT_FROM: f32 = 0.20;
/// The most of the map the light crosses in a second, and how closely it follows the work.
const LIGHT_MOST: f32 = 2.4;
const LIGHT_KEEN: f32 = 7.0;
/// The wave over the map once all of it is lit; how soon after that the camera drops, how long it
/// falls, and how long the battle takes to come up under the table's picture as it lands.
const WAVE: f32 = 0.55;
const POISE: f32 = 0.10;
const DROP: f32 = 0.62;
const OVER: f32 = 0.32;
/// How long the battle's own camera goes on coming down, from this share of its zoom to all of it.
const SETTLE: f32 = 0.90;
const OPENING: f32 = 0.36;
/// Without the flight (reduced motion), or cut short: the battle comes up in this long.
const PLAIN: f32 = 0.22;
const CUT: f32 = 0.16;
/// The longest step the shot takes in one of the loading's first frames, or of the battle's: they may
/// take long, and it goes on from where it was, not from where it would have been. After so many of
/// them a frame is as long as the computer takes for it, and the shot takes no longer than it is.
const LONGEST: f32 = 1.0 / 24.0;
const SLOWEST: f32 = 1.0 / 8.0;
const FIRST: u32 = 4;

/// The shot's time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    clock: f32,
    lit: f32,
    /// When all of the map was lit and the battle loaded.
    done: Option<f32>,
    /// The player has seen enough, and since when the battle has been coming up for it.
    enough: bool,
    cut: Option<f32>,
    /// Nothing flies (reduced motion).
    plain: bool,
    /// The battle is there; and the frames since, or since the loading began.
    ready: bool,
    frames: u32,
}

/// What of the shot is over at a moment, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The map from the page to its place in the room, and the night fallen over it.
    pub open: f32,
    pub night: f32,
    pub lit: f32,
    pub columns: f32,
    pub wave: f32,
    /// The fall to where the player starts; on it, the light drawn in to what the player sees there,
    /// and the column of light gone from over it.
    pub drop: f32,
    pub drawn_in: f32,
    pub alone: f32,
    /// The words gone from over it, and the picture itself from over the battle.
    pub words: f32,
    pub over: f32,
    /// The battle's camera, the rest of the way down.
    pub settle: f32,
}

impl Flight {
    pub fn new(plain: bool) -> Flight {
        Flight { plain, ..Flight::default() }
    }

    /// `dt` seconds on: the work has come so far (0..1), and the battle is loaded (`ready`) or not.
    pub fn step(&mut self, dt: f32, come: f32, ready: bool) {
        if ready && !self.ready {
            (self.ready, self.frames) = (true, 0);
        }
        let dt = dt.clamp(0.0, if self.frames < FIRST { LONGEST } else { SLOWEST });
        self.frames += 1;
        self.clock += dt;
        if self.clock >= LIGHT_FROM || self.plain {
            // (Never all of the map before the battle is there.)
            let to = if ready { 1.0 } else { clamp01(come).min(0.97) };
            let eased = (to - self.lit) * (1.0 - (-LIGHT_KEEN * dt).exp());
            let most = LIGHT_MOST * dt;
            self.lit = (self.lit + if ready { most } else { eased.min(most) }).min(to).max(self.lit);
        }
        if ready && self.lit >= 1.0 && self.done.is_none() {
            self.done = Some(self.clock);
        }
        if ready && self.enough && self.cut.is_none() {
            self.cut = Some(self.clock);
        }
    }

    /// The player has seen enough: the battle at once, or as soon as it is there.
    pub fn cut_short(&mut self) {
        self.enough = true;
    }

    pub fn moment(&self) -> Moment {
        let t = self.clock;
        let since = |from: Option<f32>, wait: f32, long: f32| from.map_or(0.0, |from| clamp01((t - from - wait) / long));
        if self.plain {
            let over = since(self.done.or(self.cut), 0.0, PLAIN);
            return Moment { open: 1.0, night: 1.0, lit: self.lit, columns: 1.0, wave: 0.0, drop: 0.0, drawn_in: 0.0, alone: 0.0, words: over, over: smooth(over), settle: 1.0 };
        }
        let came = |from: f32, long: f32| clamp01((t - from) / long);
        let cut = since(self.cut, 0.0, CUT);
        let landed = POISE + DROP;
        let drop = since(self.done, POISE, DROP);
        Moment {
            open: in_out_cubic(came(0.0, OPEN)),
            night: smooth(came(0.05, 0.42)),
            lit: self.lit,
            columns: out_cubic(came(0.24, 0.50)),
            wave: since(self.done, 0.0, WAVE),
            drop,
            drawn_in: smooth(clamp01((drop - 0.22) / 0.72)),
            alone: smooth(clamp01((drop - 0.66) / 0.34)),
            words: since(self.done, 0.0, 0.26).max(cut),
            over: smooth(since(self.done, landed, OVER)).max(cut),
            // (Cut short, the battle's camera is where it is to be.)
            settle: if self.cut.is_some() { 1.0 } else { since(self.done, landed, SETTLE) },
        }
    }

    /// How long it has been going (seconds, on its own clock).
    pub fn clock(&self) -> f32 {
        self.clock
    }
}

impl Moment {
    /// Nothing of the battle shows yet.
    pub fn covers(&self) -> bool {
        self.over <= 0.0
    }

    /// All of it is over, the battle's camera down.
    pub fn gone(&self) -> bool {
        self.over >= 1.0 && self.settle >= 1.0
    }

    /// The battle camera's zoom, for each of what it is to come to: it opens farther off and comes the
    /// rest of the way as the picture over it goes, fast from the fall and then slower and slower.
    pub fn zoom(&self) -> f32 {
        let left = (1.0 - self.settle).powi(4);
        OPENING.powf(left)
    }
}

/// How the table stands while the battle loads: turned a little, looked at from low over it.
const TURN: f32 = -24.0 * PI / 180.0;
const LOW: f32 = 38.0 * PI / 180.0;

/// The table in the room while the battle loads, in a picture `size` large: over the words' shade, at
/// the right of it, near and larger than fits.
pub fn hold(ground: &Arc<Ground>, size: (f32, f32)) -> Shot {
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    // (In a narrow window the words are under it, not beside it.)
    let wide = clamp01((w / h - 1.0) / 0.5);
    let (left, across) = (lerp(0.0, 0.18, wide), lerp(1.0, 0.84, wide));
    let (top, high) = (lerp(0.04, -0.01, wide), lerp(0.60, 0.90, wide));
    let part = (w * across, h * high);
    let shot = Sight::of(ground, Pose { turn: TURN, framed: TURN, tip: LOW, ..Pose::default() }, part, 0.0).shot().within((w * left, h * top), part, (w, h));
    Shot { tall: shot.tall * lerp(1.0, 0.92, wide), away: shot.away * 0.82, ..shot }
}

/// [`hold`]'s shot `t` seconds on: drifting slowly round the table and closer, never far.
pub fn drift(hold: Shot, t: f32) -> Shot {
    // (Two and a half degrees a second to begin with, a turn there and back in half a minute.)
    let sway = 12.0 * PI / 180.0 * (t * TAU / 30.0).sin();
    let near = 1.0 - 0.07 * (1.0 - (-t / 3.5).exp());
    Shot { turn: hold.turn + sway, away: hold.away * near, tall: hold.tall * near, ..hold }
}

/// Where the shot begins without a page to begin on: higher over the table and farther off.
pub fn above(hold: Shot) -> Shot {
    Shot { turn: hold.turn - 0.30, tip: hold.tip + 0.34, away: hold.away * 1.30, tall: hold.tall * 1.42, ..hold }
}

/// The battle's camera, as one over the table: the same ground at the same place in the picture, as
/// large, from the same side. (The table's hills stand taller than the battle's: the two are one
/// where the camera looks.)
pub fn battle(camera: &Camera, ground: &Ground) -> Shot {
    let (at, unit) = ground.on_the_slab(camera.focus.x, camera.focus.z);
    let (w, h) = (camera.viewport.x.max(1.0), camera.viewport.y.max(1.0));
    let tall = h / camera.zoom.max(1e-3) * unit;
    let shift = Vec2::new(2.0 * camera.view_offset.x / w, -2.0 * camera.view_offset.y / h);
    match camera.mode {
        CameraMode::Perspective => Shot { turn: -camera.yaw, tip: camera.view_pitch(), at, away: camera.distance() * unit, tall, shift },
        // (TA's own view has no eye, only a direction: from as far as makes no difference.)
        CameraMode::Classic => Shot { turn: 0.0, tip: ta_render::camera::TA_ELEVATION, at, away: tall * 6.0, tall, shift },
    }
}

/// The fall from `from` to the battle's opening (`to`), `drop` of it over: ever faster, low over the
/// ground at first and then looking down at where the player begins.
pub fn fall(from: Shot, to: Shot, drop: f32) -> Shot {
    let from = from.at_height(to.at.y);
    let (near, round) = (clamp01(drop).powf(1.7), smooth(clamp01(drop)));
    let shot = from.toward(to, near);
    let turned = from.toward(to, round);
    let dip = 0.20 * (PI * clamp01(drop)).sin().powi(2);
    Shot { turn: turned.turn, tip: (turned.tip - dip).max(from.tip.min(to.tip) * 0.8), ..shot }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// Where the ground at world `p` lies in a picture `size` large through `shot` (none behind the eye).
    fn seen(ground: &Arc<Ground>, shot: Shot, p: Vec3, size: (f32, f32)) -> Option<(f32, f32)> {
        Sight::through(ground, shot, 1.0, size).ahead(p.x, p.z, 0.0)
    }

    /// A battle loaded in `load` seconds, a frame each `dt`: when each part of the shot came.
    fn played(load: f32, dt: f32, plain: bool) -> Vec<(f32, Moment)> {
        let mut flight = Flight::new(plain);
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < 30.0 {
            flight.step(dt, (t / load).min(1.0), t >= load);
            t += dt;
            let m = flight.moment();
            out.push((t, m));
            if m.gone() {
                break;
            }
        }
        out
    }

    fn when(frames: &[(f32, Moment)], is: impl Fn(&Moment) -> bool) -> f32 {
        frames.iter().find(|(_, m)| is(m)).map_or(f32::INFINITY, |f| f.0)
    }

    /// The battle is never held up for long: under a second after it is loaded it shows, the player's
    /// to play, however quick the computer.
    #[test]
    fn the_battle_is_there_soon_after_it_is_loaded() {
        for load in [0.0, 0.3, 0.64, 1.4, 6.0] {
            let frames = played(load, 1.0 / 60.0, false);
            let shows = when(&frames, |m| !m.covers());
            assert!(shows - load < 1.35, "loaded in {load} s, it shows at {shows} s");
            if load >= 0.6 {
                assert!(shows - load < 0.95, "loaded in {load} s, it shows at {shows} s");
            }
            let gone = when(&frames, |m| m.over >= 1.0);
            assert!(gone - shows < 0.4, "and is all there soon after: {gone} s");
            assert!(when(&frames, Moment::gone).is_finite());
        }
    }

    /// Ten frames a second make the shot rougher, not longer.
    #[test]
    fn a_slow_computer_waits_no_longer() {
        for load in [0.64, 3.0] {
            let shows = when(&played(load, 0.1, false), |m| !m.covers());
            assert!(shows - load < 1.4, "loaded in {load} s, it shows at {shows} s");
        }
    }

    /// With reduced motion nothing flies, and the battle comes up as soon as it is loaded.
    #[test]
    fn nothing_flies_with_reduced_motion() {
        let frames = played(0.64, 1.0 / 60.0, true);
        assert!(frames.iter().all(|(_, m)| m.drop == 0.0 && m.open == 1.0 && m.wave == 0.0 && m.zoom() == 1.0));
        assert!(when(&frames, |m| m.over >= 1.0) < 0.64 + 0.75);
    }

    /// Nothing of the shot jumps or goes back, at any frame rate, nor does the light get ahead of the
    /// work.
    #[test]
    fn every_part_goes_one_way_and_never_jumps() {
        for (load, dt) in [(0.64, 1.0 / 60.0), (0.64, 1.0 / 144.0), (3.0, 1.0 / 30.0), (0.2, 1.0 / 60.0)] {
            let frames = played(load, dt, false);
            let mut last = Flight::new(false).moment();
            for (t, m) in &frames {
                let parts = |m: &Moment| [m.open, m.night, m.lit, m.columns, m.wave, m.drop, m.drawn_in, m.alone, m.words, m.over, m.settle];
                for (k, (a, b)) in parts(&last).into_iter().zip(parts(m)).enumerate() {
                    assert!(b >= a - 1e-6 && b - a < dt * 9.0 + 0.01, "part {k} from {a} to {b} at {t}");
                }
                assert!(m.lit <= (t / load).min(1.0) + 1e-5, "the light keeps to the work: {} at {t}", m.lit);
                assert!(m.drop == 0.0 || m.lit >= 1.0, "all of it lit before the fall");
                last = *m;
            }
        }
    }

    /// Cut short, the battle is there at once, its camera where it is to be.
    #[test]
    fn a_key_cuts_it_short() {
        let mut flight = Flight::new(false);
        for _ in 0..50 {
            flight.step(1.0 / 60.0, 1.0, true);
        }
        flight.cut_short();
        let mut frames = 0;
        while !flight.moment().gone() {
            flight.step(1.0 / 60.0, 1.0, true);
            assert_eq!(flight.moment().zoom(), 1.0);
            frames += 1;
        }
        assert!(frames <= 11, "{frames} frames");
        // (Before there is a battle to come up, the loading goes on being shown.)
        let mut flight = Flight::new(false);
        flight.cut_short();
        for _ in 0..90 {
            flight.step(1.0 / 60.0, 0.5, false);
            assert!(flight.moment().covers() && flight.moment().words == 0.0);
        }
        flight.step(1.0 / 60.0, 1.0, true);
        flight.step(1.0 / 60.0, 1.0, true);
        assert!(!flight.moment().covers());
    }

    /// The battle's camera comes down on from the fall: farther off at first, then its own.
    #[test]
    fn the_battles_camera_settles_where_it_is_to_be() {
        let frames = played(0.64, 1.0 / 60.0, false);
        let zooms: Vec<f32> = frames.iter().map(|(_, m)| m.zoom()).collect();
        assert!((zooms[0] - OPENING).abs() < 1e-4 && *zooms.last().unwrap() == 1.0);
        assert!(zooms.windows(2).all(|z| z[1] >= z[0]));
    }

    fn some_ground() -> Option<Arc<Ground>> {
        let install = ta_vfs::install::discover(None).ok()?;
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").ok()?;
        vfs.mount_builtin();
        let map = ta_formats::tnt::TntMap::parse(&vfs.read_opt("maps/Coast To Coast.tnt")?).ok()?;
        let palette = ta_data::GameData::load(&vfs).palette;
        Some(Arc::new(Ground::read(&map, &palette, |f| f, &[])))
    }

    /// The table seen by the battle's camera has every place where the battle's picture has it: the
    /// one can go over into the other. (With the game installed.)
    #[test]
    fn the_table_seen_by_the_battles_camera_is_the_battle() {
        let Some(ground) = some_ground() else { return };
        let size = (1600.0, 900.0);
        let mut camera = Camera::new(Vec2::new(size.0, size.1));
        let area = ground.shape.area;
        camera.focus = Vec3::new(area.0 * 0.4, 0.0, area.1 * 0.55);
        camera.view_offset = Vec2::new(0.0, 22.0);
        for (yaw, pitch, zoom) in [(0.0, ta_render::camera::TA_ELEVATION, 0.7), (0.6, 0.9, 1.6), (-2.2, 1.3, 0.4)] {
            (camera.yaw, camera.pitch, camera.zoom) = (yaw, pitch, zoom);
            let shot = battle(&camera, &ground);
            // (Its own height, the table's hills being taller: level with the focus.)
            let (_, unit) = ground.on_the_slab(camera.focus.x, camera.focus.z);
            let sight = Sight::through(&ground, shot, 1.0, size);
            for (dx, dz) in [(0.0, 0.0), (200.0, 0.0), (0.0, -160.0), (-150.0, 120.0)] {
                let p = Vec3::new(camera.focus.x + dx, 0.0, camera.focus.z + dz);
                let clip = camera.view_proj() * p.extend(1.0);
                let want = ((clip.x / clip.w * 0.5 + 0.5) * size.0, (0.5 - clip.y / clip.w * 0.5) * size.1);
                // (The place at the focus's height on the slab, whatever the ground does there.)
                let (at, _) = ground.on_the_slab(p.x, p.z);
                let level = shot.at.y - at.y;
                let got = sight.ahead(p.x, p.z, level).expect("before the eye");
                assert!((got.0 - want.0).abs() < 1.0 && (got.1 - want.1).abs() < 1.0, "{yaw} {pitch} {zoom} {dx},{dz}: {got:?} for {want:?} ({unit})");
            }
        }
    }

    /// The fall ends as the battle's camera begins, wherever it starts from, and keeps the place it
    /// falls to in the picture all the way.
    #[test]
    fn the_fall_ends_where_the_battle_begins() {
        let Some(ground) = some_ground() else { return };
        let size = (1600.0, 900.0);
        let from = drift(hold(&ground, size), 1.0);
        let area = ground.shape.area;
        for (x, z) in [(0.1, 0.1), (0.9, 0.85), (0.5, 0.5), (0.08, 0.92)] {
            let mut camera = Camera::new(Vec2::new(size.0, size.1));
            camera.focus = Vec3::new(area.0 * x, 0.0, area.1 * z);
            camera.zoom = 1.6 * OPENING;
            let to = battle(&camera, &ground);
            let end = fall(from, to, 1.0);
            assert!((end.at - to.at).length() < 1e-3 && (end.tall / to.tall - 1.0).abs() < 1e-3 && (end.tip - to.tip).abs() < 1e-3 && (end.away / to.away - 1.0).abs() < 1e-3, "{end:?} for {to:?}");
            let mut last = from.tall;
            for k in 0..=60 {
                let shot = fall(from, to, k as f32 / 60.0);
                assert!(shot.tall <= last + 1e-4, "it never draws back");
                last = shot.tall;
                let at = seen(&ground, shot, camera.focus, size).expect("before the eye");
                assert!((-0.05..=1.05).contains(&(at.0 / size.0)) && (-0.05..=1.05).contains(&(at.1 / size.1)), "{x},{z} at {k}: {at:?}");
            }
        }
    }

    /// The table stands clear of the words, in the picture's right, and larger than fits, in windows of
    /// every shape.
    #[test]
    fn the_table_stands_in_the_room_beside_the_words() {
        let Some(ground) = some_ground() else { return };
        for size in [(1280.0, 720.0), (1600.0, 900.0), (3840.0, 1600.0), (1024.0, 768.0), (800.0, 1200.0)] {
            let sight = Sight::through(&ground, hold(&ground, size), 1.0, size);
            let area = ground.shape.area;
            let middle = sight.at(area.0 * 0.5, area.1 * 0.5);
            let (x, y) = (middle.0 / size.0, middle.1 / size.1);
            assert!((0.45..0.68).contains(&x) && (0.25..0.58).contains(&y), "{size:?}: its middle at {x} {y}");
        }
    }
}
