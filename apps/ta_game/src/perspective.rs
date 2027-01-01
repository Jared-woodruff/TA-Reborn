//! Perspective: riding along in a unit. The camera sits in it (on its turret, in a walker's
//! head, on a ship's bridge, in a plane's canopy) and the mouse looks round, while the unit goes
//! on with whatever it was doing: its orders are not touched, and nothing is sent to the
//! simulation. The view is the player's alone, so it works the same in multiplayer, in a
//! replay and when spectating: in the player's own units and their allies' (spectating, in
//! anyone's). The cockpit round the view is drawn by `perspective_hud` (with the Minimalist
//! First-Person View, only a sight, the unit's health and a radar).
//!
//! In one of their own ground units, hovercraft or ships the player may take control (E, as the
//! keys are to begin with: the settings' RIDING IN A UNIT): it goes
//! where they look, W along the look, A and D to either side of it, S back from it still facing
//! it, the unit coming round to its course at its own turn rate (a walker, and a unit whose gun
//! cannot turn, faces where they look standing too); the mouse aims its guns, which come round
//! to the sight at their scripts' own pace, and a click fires them as they come on (the DRIVING
//! setting's TANK CONTROLS: W and S along the hull, A and D turn it). Its input goes to the battle
//! as `Command::DirectControl`, sent as it changes and once a second besides (`ta_sim`'s
//! `sim/possession.rs`). Its orders wait while it stands; E again, or leaving, lets it go, and it
//! takes them up where they were, or, driven off, stays where it was left.
//!
//! Entering, the camera dives from the map view into the unit; leaving (Escape), it climbs back
//! out. A unit destroyed with the player inside loses its signal before the camera pulls away.

use std::sync::{Arc, OnceLock};

use glam::{Mat4, Vec2, Vec3};
use ta_render::cockpit::{CockpitFrame, CockpitModel};
use ta_render::{Camera, CameraMode};
use ta_sim::defs::ModelDef;
use ta_sim::{Fx, Locomotion, Order, Seen, Target, Unit, UnitId, UnitType};

use crate::game::Game;
use crate::input::Input;
use crate::scene::PieceBounds;

/// Seconds the camera takes to dive into the unit, and to climb back out.
const ENTER_TIME: f32 = 1.1;
const LEAVE_TIME: f32 = 0.85;
/// The cockpit comes in round the eye once the dive is this far along (its share of
/// `ENTER_TIME`), taking `SEAT_IN` seconds, from `SLIDE` metres behind the eye: its frame closes
/// in from the edges of the view as the dive ends. It goes back out in `SEAT_OUT`.
const SEAT_AT: f32 = 0.6;
const SEAT_IN: f32 = 0.5;
const SEAT_OUT: f32 = 0.25;
const SLIDE: f32 = 1.0;
/// Seconds after getting in that the cockpit's lamps and screens come on (as it settles).
pub const LAMPS_AT: f32 = 1.0;
/// The camera on its way into a unit, or back out of it: heard as a rush of air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dive {
    In,
    Out,
}

impl Dive {
    /// Seconds it takes.
    pub fn seconds(self) -> f32 {
        match self {
            Dive::In => ENTER_TIME,
            Dive::Out => LEAVE_TIME,
        }
    }
}

/// Seconds a lost signal shows before the camera pulls away.
const LOST_TIME: f64 = 2.4;
/// Seconds after getting in that the view's keys are hinted (once the link's message has gone),
/// and until when.
pub const KEYS_FROM: f32 = 3.2;
pub const KEYS_TO: f32 = 11.0;
/// The sight's magnifications.
pub const ZOOMS: [f32; 3] = [1.0, 2.5, 6.0];
/// How slowly a walker's eye follows its head through each step (seconds: the time constant of
/// its easing; three times as long with reduced motion).
const HEAD_EASE: f32 = 0.16;
/// How far the view turns for a step of the mouse (radians, at the LOOK SENSITIVITY setting's 1).
const MOUSE_LOOK: f32 = 0.0022;
/// A pad's stick swept round the side of the view: how far past a right angle it goes before the
/// unit driven turns from ahead to astern, or back (radians; keys go straight to their way).
const ASTERN_SLACK: f32 = 0.26;
/// How much the night sight brightens the picture (the cockpit's own light is drawn that much
/// dimmer meanwhile: it brightens the battle outside).
pub const NIGHT_EXPOSURE: f32 = 2.6;
/// How wide the heading tape over the view is, as a share of the view's width (but see
/// [`Cockpit::tape_width`]).
pub const TAPE_WIDTH: f32 = 0.42;
/// Hit points from which a walker is an experimental's (a Krogoth has nearly 30,000, the
/// toughest kbots under 5,000), and gets the heavier cab.
const TITAN_HEALTH: i64 = 10_000;
/// The tank's tillers (radians about their pivots, back towards the eye positive): leaning
/// forward with the speed, the one on the side the tank turns to pulled back. Forward only as far
/// as they clear the console in front (10 degrees: 37 mm to spare, measured on the model; at 14
/// they touch it); pulled back, still in view.
const TILLER_DRIVE: f32 = 0.17;
const TILLER_TURN: f32 = 0.25;
/// The paint on a cockpit's steel (linear), by its side: the Arm's a cool gunmetal, the Core's a
/// dark olive drab, anyone else's a plain field grey. (The paint wears to primer and bare steel
/// at its edges: the cockpit's shader.)
const COCKPIT_PAINT_ARM: Vec3 = Vec3::new(0.074, 0.086, 0.1);
const COCKPIT_PAINT_CORE: Vec3 = Vec3::new(0.078, 0.076, 0.05);
const COCKPIT_PAINT_OTHER: Vec3 = Vec3::new(0.08, 0.08, 0.074);
/// A turret's guns, for where the eye sits across it: the pieces under it that reach within
/// this far (world units) of the furthest forward (twin barrels, a barrel and its flash).
const GUN_TIE: f32 = 2.0;

/// The kind of cockpit a unit has: where the eye sits, how wide it sees and what the view is
/// framed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cockpit {
    /// Tanks and trucks: the turret hatch.
    Vehicle,
    /// Kbots: a walker's visor.
    Walker,
    /// Experimental walkers (the Krogoth): a heavier cab, set deep in the armour, with more
    /// of everything than a kbot's.
    Titan,
    /// The Commander's own helmet.
    Commander,
    /// Hovercraft: a skirted cab.
    Hover,
    /// Ships: the bridge.
    Bridge,
    /// Submarines: the periscope.
    Periscope,
    /// Fighters and bombers: a canopy.
    Canopy,
    /// Gunships, transports and air constructors: a glass cockpit that hovers.
    Gunship,
    /// Guns on buildings: the gun house.
    Emplacement,
}

impl Cockpit {
    pub fn of(t: &UnitType) -> Cockpit {
        match t.locomotion {
            Locomotion::Static => Cockpit::Emplacement,
            Locomotion::Air if t.is_plane() => Cockpit::Canopy,
            Locomotion::Air => Cockpit::Gunship,
            Locomotion::Naval if t.waterline.is_zero() => Cockpit::Bridge,
            Locomotion::Naval => Cockpit::Periscope,
            Locomotion::Hover => Cockpit::Hover,
            Locomotion::Ground if t.def.is_commander => Cockpit::Commander,
            Locomotion::Ground if t.stands_upright && t.max_health >= Fx::from_int(TITAN_HEALTH) => Cockpit::Titan,
            Locomotion::Ground if t.stands_upright => Cockpit::Walker,
            Locomotion::Ground => Cockpit::Vehicle,
        }
    }

    pub fn flies(self) -> bool {
        matches!(self, Cockpit::Canopy | Cockpit::Gunship)
    }

    /// How wide the heading tape over the view is, as a share of the view's width: a fighter's
    /// canopy arches over the head, and a tape as wide as elsewhere fits only far down under
    /// its sides, over the middle of the sight.
    pub fn tape_width(self) -> f32 {
        if self == Cockpit::Canopy { 0.26 } else { TAPE_WIDTH }
    }

    /// Its modelled cockpit (see `tools/cockpits/build.py`), if it has one: each model read the
    /// first time it is wanted, and kept (all of them read at the first ride held it up).
    pub fn model(self) -> Option<Arc<CockpitModel>> {
        static MODELS: std::sync::Mutex<Vec<(&'static str, Option<Arc<CockpitModel>>)>> = std::sync::Mutex::new(Vec::new());
        let name = match self {
            Cockpit::Vehicle | Cockpit::Hover => "vehicle",
            Cockpit::Walker => "walker",
            Cockpit::Titan => "titan",
            Cockpit::Commander => "commander",
            Cockpit::Bridge => "bridge",
            Cockpit::Canopy => "canopy",
            Cockpit::Gunship => "gunship",
            Cockpit::Emplacement => "emplacement",
            Cockpit::Periscope => return None,
        };
        let mut models = MODELS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, model)) = models.iter().find(|m| m.0 == name) {
            return model.clone();
        }
        let model = ta_render::cockpit_models().iter().find(|m| m.0 == name).and_then(|(_, bytes)| match CockpitModel::from_glb(bytes) {
            Ok(m) => Some(Arc::new(m)),
            Err(e) => {
                log::warn!("cockpit {name}: {e}");
                None
            }
        });
        models.push((name, model.clone()));
        model
    }

    /// Vertical field of view (degrees) without magnification.
    fn fov(self) -> f32 {
        match self {
            Cockpit::Vehicle | Cockpit::Hover => 64.0,
            Cockpit::Walker | Cockpit::Commander => 68.0,
            Cockpit::Titan => 64.0,
            Cockpit::Bridge => 60.0,
            Cockpit::Periscope => 40.0,
            Cockpit::Canopy => 74.0,
            Cockpit::Gunship => 70.0,
            Cockpit::Emplacement => 58.0,
        }
    }

    /// How far above the top of the piece it sits on the eye is (px).
    fn lift(self) -> f32 {
        match self {
            Cockpit::Vehicle | Cockpit::Hover => 7.0,
            Cockpit::Walker | Cockpit::Titan => 1.5,
            Cockpit::Commander => 1.0,
            Cockpit::Bridge => 4.0,
            Cockpit::Periscope => 3.0,
            Cockpit::Canopy => 1.0,
            Cockpit::Gunship => 1.2,
            Cockpit::Emplacement => 3.0,
        }
    }

    /// How far up and down the eye can look (radians).
    fn pitch_range(self) -> (f32, f32) {
        match self {
            Cockpit::Periscope => (-0.18, 0.3),
            Cockpit::Emplacement => (-0.7, 1.1),
            _ => (-0.95, 0.7),
        }
    }
}

/// A damped spring for the instruments' needles and the camera's give (per frame, real time).
#[derive(Clone, Copy, Debug, Default)]
pub struct Needle {
    pub x: f32,
    v: f32,
}

impl Needle {
    pub fn step(&mut self, target: f32, omega: f32, zeta: f32, dt: f32) {
        let steps = (dt / 0.008).ceil().clamp(1.0, 8.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.v += (omega * omega * (target - self.x) - 2.0 * zeta * omega * self.v) * h;
            self.x += self.v * h;
        }
    }
}

/// A walker's armour by section: how much of the whole each section has lost. The simulation
/// knows one hull; this spreads what it loses over the sections by where the blows came from, so
/// that the diagram's total is the hull's and a flank that took the fire shows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Armour {
    lost: [f32; 8],
}

impl Armour {
    /// Each section's share of the whole (head, centre torso, left and right torso, left and right
    /// arm, left and right leg).
    pub const SHARE: [f32; 8] = [0.06, 0.22, 0.12, 0.12, 0.10, 0.10, 0.14, 0.14];
    /// The way each section faces across the hull (radians, the right positive): a blow from there
    /// finds it.
    const FACING: [f32; 8] = [0.0, 0.0, -0.9, 0.9, -1.5, 1.5, -2.2, 2.2];

    /// Armour worn evenly: `lost` of the whole gone, by the sections' shares.
    pub fn worn(lost: f32) -> Armour {
        Armour { lost: Self::SHARE.map(|share| share * lost) }
    }

    /// A blow of `damage` (a share of the whole) from `from` (radians off the hull's heading, the
    /// right positive): the sections that face it take most.
    pub fn hit(&mut self, damage: f32, from: f32) {
        let exposure: [f32; 8] = std::array::from_fn(|k| Self::SHARE[k] * (0.35 + (from - Self::FACING[k]).cos().max(0.0)));
        let total: f32 = exposure.iter().sum();
        for (lost, e) in self.lost.iter_mut().zip(exposure) {
            *lost += damage * e / total;
        }
    }

    /// The whole's loss made `lost` (the hull repaired, or blows the hits did not see).
    pub fn settle(&mut self, lost: f32) {
        let sum: f32 = self.lost.iter().sum();
        if sum > 1e-6 {
            for v in &mut self.lost {
                *v *= lost / sum;
            }
        } else {
            *self = Armour::worn(lost);
        }
    }

    /// How whole each section is (0..1): its loss against its share.
    pub fn integrity(&self) -> [f32; 8] {
        std::array::from_fn(|k| (1.0 - self.lost[k] / Self::SHARE[k]).clamp(0.0, 1.0))
    }
}

/// Which way `at` lies off a unit's heading, seen from above (radians, the right positive).
fn off_heading(u: &Unit, at: Vec3) -> f32 {
    let h = u.heading as f32 * std::f32::consts::TAU / 65536.0;
    let ahead = Vec3::new(h.sin(), 0.0, h.cos());
    let d = at - Vec3::from_array(u.pos.to_f32());
    d.dot(ahead.cross(Vec3::Y)).atan2(d.dot(ahead))
}

/// What the sight last saw of the unit its guns were on: which, and where its model was as drawn
/// (its pieces' corners in the world, see [`drawn_corners`]). When it is destroyed, its bracket
/// closes up where it was.
#[derive(Clone, Debug)]
pub struct Marked {
    pub id: UnitId,
    pub corners: Vec<Vec3>,
}

/// A unit's model as it is drawn standing at `at` (its foot's middle, as the scene places it
/// this frame), its script's pose with its pieces hidden left out: each drawn piece's bounding
/// corners in the world, into `out` (cleared first). Empty before the models are loaded.
pub fn drawn_corners(game: &Game, u: &Unit, at: Vec3, out: &mut Vec<Vec3>) {
    out.clear();
    let Some(bounds) = game.scene.piece_bounds(u.type_id) else { return };
    let t = game.sim.unit_type(u);
    let root = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(u.heading as f32 * std::f32::consts::TAU / 65536.0), at);
    let mut pieces = Vec::new();
    crate::scene::piece_matrices(u, t, root, &mut pieces);
    for (m, b) in pieces.iter().zip(bounds.iter()) {
        let Some(b) = b else { continue };
        if *m == Mat4::ZERO {
            continue;
        }
        for k in 0..8 {
            let q = Vec3::new(if k & 1 == 0 { b.min.x } else { b.max.x }, if k & 2 == 0 { b.min.y } else { b.max.y }, if k & 4 == 0 { b.min.z } else { b.max.z });
            out.push(m.transform_point3(q));
        }
    }
}

/// A crack in the glass: where it starts (a share of the window's width and height), the way it
/// runs and how far (a share of the picture's height), its pattern, and when it came.
#[derive(Clone, Copy, Debug)]
pub struct Crack {
    pub at: Vec2,
    pub angle: f32,
    pub length: f32,
    pub seed: u32,
    pub since: f64,
}

/// The hull's shares under which the glass has one crack more: half the hull gone, three
/// quarters, and nearly all of it.
pub const CRACK_AT: [f32; 3] = [0.5, 0.25, 0.12];

/// What the cockpit's instruments remember from frame to frame.
#[derive(Default)]
pub struct HudState {
    /// When the mode was entered (interface seconds): the instruments come on.
    pub entered: f64,
    /// The unit's health (fraction) at the last frame, to see hits.
    pub health: f32,
    /// Hits taken: when, where the attacker was (none when it is not known) and how hard (0..1).
    pub hits: Vec<(f64, Option<Vec3>, f32)>,
    /// Its kills at the last frame, and when the last one was scored.
    pub kills: u64,
    pub kill_flash: Option<f64>,
    /// The weapons' reload counters at the last frame (a shot starts a new reload).
    reloads: [u32; ta_data::unit::MAX_WEAPONS],
    /// Shots fired, by weapon, and when each last fired; when each last came ready.
    pub last_shot: [f64; ta_data::unit::MAX_WEAPONS],
    pub ready_since: [f64; ta_data::unit::MAX_WEAPONS],
    /// When the D-gun last refused, asked for without the energy for it ([`HudState::refusing`]).
    pub refused: f64,
    /// What the guns are on, and since when (the sight's bracket closes in on a new one); the
    /// last one as last seen, and, destroyed, since when its bracket collapses.
    pub target: Option<(UnitId, f64)>,
    pub last_target: Option<Marked>,
    pub destroyed: Option<(Marked, f64)>,
    /// The camera's kick from firing and jolt from hits (radians, decaying).
    pub kick: f32,
    pub jolt: f32,
    /// Needles: speed (fraction of top speed), turning (fraction of the fastest turn, right
    /// positive: the crew's levers and helm follow both), altitude (px).
    pub speed: Needle,
    pub turn: Needle,
    pub altitude: Needle,
    /// The speed and the turn the crew's levers, sticks and helm follow: eased more slowly than
    /// the needles and without overshoot, so a hand on them does not jerk with every
    /// correction of the course.
    pub controls_speed: Needle,
    pub controls_turn: Needle,
    /// The hull's heading at the last frame (radians), to see it turn.
    heading: Option<f32>,
    /// Messages across the lower part of the view.
    pub messages: Vec<Message>,
    /// The radar's sweep (radians).
    pub sweep: f32,
    /// Cracks in the glass, one for each of [`CRACK_AT`] the hull is under: they come as the unit
    /// is worn down, and go when it is mended.
    pub cracks: Vec<Crack>,
    /// A walker's armour by section.
    pub armour: Armour,
    /// Where the view's keys stand while they show (`perspective_hud`'s `hints`): since when they
    /// show, and how far down the picture their card stood then.
    pub keys_at: std::cell::Cell<Option<(f64, usize)>>,
    /// Since when the view has been leaving (interface seconds): what is written over it fades as
    /// the camera climbs out (`perspective_hud`).
    pub left_at: std::cell::Cell<Option<f64>>,
    /// The units in view whose brackets were fitted to their models last frame (`perspective_hud`'s
    /// sight: the nearest, kept while they are near, so that a bracket does not change its size
    /// back and forth).
    pub fitted: std::cell::Cell<Vec<UnitId>>,
    /// How the target was marked last frame: which, whether bracketed in the window (else a
    /// chevron at its edge), and which of its line's places it took.
    pub target_line: std::cell::Cell<Option<(UnitId, bool, u8)>>,
    /// The periscope's painted frame was in place round the eye last frame: it stays there
    /// through the magnified field (the seat goes out as the sight magnifies).
    pub framed: std::cell::Cell<bool>,
}

/// A line across the lower part of the view ([`HudState::say`]).
pub struct Message {
    pub text: String,
    /// When it comes up (interface seconds), and how long it shows, its fading out at the end of that
    /// included.
    pub at: f64,
    pub seconds: f32,
    /// A warning, not a note.
    pub urgent: bool,
}

impl Message {
    /// How much of it shows at `now`: whole while it stands (0 before it comes up), fading over its last
    /// 0.8 seconds, a short one's last third.
    pub fn shown(&self, now: f64) -> f32 {
        let (age, fades) = ((now - self.at) as f32, (self.seconds / 3.0).min(0.8));
        if age < 0.0 { 0.0 } else { ((self.seconds - age) / fades).clamp(0.0, 1.0) }
    }
}

impl HudState {
    /// The cracks for a hull at `health` (a share of the whole) on the unit in slot `slot`: as
    /// many as the shares of [`CRACK_AT`] it is under, each where that unit's glass always cracks
    /// (new ones grow from `now`); mended, the newest go.
    pub fn crack_to(&mut self, health: f32, slot: u32, now: f64) {
        let want = CRACK_AT.iter().filter(|&&at| health < at).count();
        self.cracks.truncate(want);
        while self.cracks.len() < want {
            let k = self.cracks.len() as u32;
            let seed = slot.wrapping_mul(2_654_435_761) ^ (k + 1).wrapping_mul(0x9E37_79B9);
            let r = |n: u32| ((seed.wrapping_mul(n * 2 + 1).wrapping_add(n.wrapping_mul(0x632B_E5AB)) >> 8) % 1000) as f32 / 1000.0;
            // Either side of the sight, the first on one side and the next on the other (on the
            // main pane: further out, a cab's struts and mullions stand), and longer the worse it
            // gets.
            let left = (slot.wrapping_mul(2_654_435_761) >> 16) & 1 == 0;
            let left = left != (k % 2 == 1);
            let at = Vec2::new(if left { 0.26 + r(2) * 0.14 } else { 0.6 + r(2) * 0.14 }, 0.12 + r(3) * 0.5);
            self.cracks.push(Crack { at, angle: r(4) * std::f32::consts::TAU, length: 0.09 + r(5) * 0.06 + k as f32 * 0.05, seed, since: now });
        }
    }

    /// Says a line across the view for three seconds.
    pub fn say(&mut self, text: impl Into<String>, now: f64, urgent: bool) {
        self.say_for(text, now, 3.0, urgent);
    }

    /// Says a line across the view from `at`, for `seconds`.
    fn say_for(&mut self, text: impl Into<String>, at: f64, seconds: f32, urgent: bool) {
        let text = text.into();
        self.messages.retain(|m| m.text != text);
        self.messages.push(Message { text, at, seconds, urgent });
        if self.messages.len() > 3 {
            self.messages.remove(0);
        }
    }
}

pub struct Perspective {
    /// The unit's model as lines, piece by piece (its edges, in the piece's own frame: drawn
    /// beside the sight, each piece as it is turned this frame; [`Self::load_wireframe`]).
    pub wireframe: Vec<(usize, Vec<[Vec3; 2]>)>,
    /// The player asked to drive the unit (E), and whether its input goes to the battle now (they
    /// may: [`Self::may_control`]); when the keys' hints show again (the player took control or
    /// let go, or took up a pad).
    want_control: bool,
    pub(crate) controlling: bool,
    pub(crate) keys_again: Option<f64>,
    /// The last input sent and the tick it went at: it goes again as it changes, and once a
    /// second besides ([`send_input`]).
    sent: Option<(ta_sim::DirectInput, u64)>,
    /// A click since the last input went (a shot, however short the click: the battle holds the
    /// trigger pulled until a gun still coming round to the sight comes on, `DirectControl::pull`).
    fire_pending: bool,
    /// The second trigger (the right mouse button, a pad's B) as the frames read it.
    alt: AltKey,
    /// The D-gun just refused, to be heard (`take_refusal`).
    refusal: bool,
    /// The dive just begun, or the climb out, to be heard (`take_dive`).
    dive: Option<Dive>,
    /// Whether the D-gun could fire as last seen (none: not driving a Commander), when it last
    /// beeped ready, and whether that beep is due (`take_ready`).
    dgun_ready: Option<bool>,
    ready_beeped: f64,
    ready: bool,
    /// How a unit taken control of is driven, and how the mouse looks round (the settings').
    pub driving: ta_config::Driving,
    pub look_sensitivity: f32,
    pub invert_look: bool,
    /// The driven unit goes astern: kept while a pad's stick is swept round its side, so that the
    /// hull does not swing round with every wobble ([`drive`]).
    astern: bool,
    /// The Minimalist First-Person View (the settings'): no cockpit round the view.
    pub minimalist: bool,
    /// A gamepad is what the player is using (its buttons are the ones hinted): its right stick
    /// looks round, its left one too or, driving, drives; Y takes control, X the view from
    /// behind, LB the night sight, RB (or A) fires, the triggers zoom and Start leaves.
    pub pad: bool,
    pub reduced_motion: bool,
    pub reduced_flashes: bool,
    pub unit: UnitId,
    pub type_id: usize,
    pub cockpit: Cockpit,
    /// The modelled cockpit round the view, if this kind has one; how far the cockpit (the
    /// model, or the painted frame) has come in round the eye (0..1: it closes in from behind
    /// the eye as the dive ends, and goes back out on leaving); the model's mounting this frame
    /// (its give as the unit rides); and where its instruments' screens are on the screen
    /// (pixels: bottom left, bottom right, top right, top left).
    pub model: Option<Arc<CockpitModel>>,
    pub seat: f32,
    pub mount: Mat4,
    pub screens: Vec<(String, [Vec2; 4])>,
    /// The lip under the modelled cockpit's window (eye space, see [`sill`]), and how far down
    /// the screen it is this frame (pixels): marks over the world stay above it.
    sill: Option<Vec3>,
    pub sill_y: Option<f32>,
    /// The top of the modelled cockpit's window across the middle of the view (eye space, see
    /// [`lintel`]), and how far down the screen it is this frame (pixels): a heading tape
    /// stays under it.
    lintel: Option<Vec3>,
    pub lintel_y: Option<f32>,
    /// The eye's last place and speed (world units a second), and the cockpit's give (eye
    /// space, metres), for the ride.
    last_eye: Option<Vec3>,
    last_vel: Vec3,
    /// The eye's velocity and acceleration, smoothed (the frames' own unevenness, taken as
    /// motion, shook the cockpit and its instruments' lettering).
    smooth_vel: Vec3,
    smooth_acc: Vec3,
    give: [Needle; 3],
    /// How far the view from behind is lifted to see its unit over the ground between them.
    chase_lift: f32,
    /// A walker's eye in its body's own frame, eased ([`HEAD_EASE`]): its head bobs and sways
    /// with each step of its script's walk.
    head: Option<Vec3>,
    /// Where the eye looks: a heading (radians, 0 along +z as units face; left is larger)
    /// and a pitch (up positive). Aircraft: an offset from the nose.
    pub look_yaw: f32,
    pub look_pitch: f32,
    /// The sight's magnification (an index into [`ZOOMS`]), and the wheel turned towards the next
    /// (lines: a step a whole line, so that a touchpad's or a pad's triggers' fractions of one
    /// add up rather than each go all the way).
    pub zoom: usize,
    wheel: f32,
    /// Behind the unit instead of in it (V).
    pub chase: bool,
    /// The night sight (N).
    pub night_vision: bool,
    /// The camera before entering (restored on leaving, over where the unit is then).
    before: Camera,
    /// The dive in (0 → 1) and the climb out (1 → 0).
    blend: f32,
    pub leaving: bool,
    /// Leaving is over: the app drops the mode.
    pub done: bool,
    /// This frame's eye, view direction, roll and field of view (in the unit), and the picture's
    /// shape (its width over its height).
    pub eye: Vec3,
    pub forward: Vec3,
    pub roll: f32,
    pub fov: f32,
    pub aspect: f32,
    /// The middle of the unit's body this frame (behind it, what the eye keeps in sight).
    pub centre: Vec3,
    /// The unit's body at this frame (its matrix), and its pieces' matrices.
    pub body: Mat4,
    pub(crate) pieces: Vec<Mat4>,
    /// Where the eye sits across a turret, over its guns: the turret's piece and the line (its
    /// own x), measured once on the model as built (see [`gun_line`]).
    gun_line: Option<(usize, f32)>,
    pub hud: HudState,
    /// The hour of the battle's day this frame (as the world is lit; none: TA's own light), for
    /// the instruments' clock.
    pub hours: Option<f32>,
    /// The hull's attitude as it is drawn this frame (radians): the nose's pitch (up positive)
    /// and the roll (the right side down positive); the ground's slope under a tank, a plane's
    /// bank.
    pub attitude: (f32, f32),
    /// Where the main gun's turret points across the hull (radians, the right of the hull's
    /// heading positive), and the way the gun points in the world: none when the unit has not
    /// aimed anything yet.
    pub gun_azimuth: Option<f32>,
    pub gun_dir: Option<Vec3>,
    /// The unit is gone (destroyed, or taken by a player whose units the view may not ride
    /// in): since when (interface seconds).
    pub lost: Option<f64>,
    /// Captures: leaving after this many seconds (`TA_PERSPECTIVE_LEAVE`).
    leave_after: Option<f32>,
}

impl Perspective {
    /// Whether the player may ride along in a unit: finished, in sight, able to move or
    /// shoot, and theirs or an ally's (spectating or watching a replay, anyone's).
    pub fn can_enter(game: &Game, id: UnitId) -> bool {
        let Some(u) = game.sim.unit(id) else { return false };
        let t = game.sim.unit_type(u);
        Self::may_watch(game, u) && !u.dead && u.is_complete() && u.carried_by.is_none() && game.seen(u) == Seen::Visible && (t.locomotion != Locomotion::Static || t.weapons.iter().any(|w| w.is_some()))
    }

    /// Whose units the view may ride in: the player's and their allies' (a spectator's,
    /// anyone's).
    fn may_watch(game: &Game, u: &Unit) -> bool {
        game.spectator || u.owner == game.local_player || game.sim.allied(u.owner, game.local_player)
    }

    /// Gets into a unit: the camera dives in. The unit is left to what it was doing.
    pub fn enter(game: &mut Game, camera: &Camera, id: UnitId, now: f64) -> Option<Perspective> {
        if !Self::can_enter(game, id) {
            return None;
        }
        let u = game.sim.unit(id)?;
        let t = game.sim.unit_type(u);
        let cockpit = Cockpit::of(t);
        let heading = u.heading as f32 * std::f32::consts::TAU / 65536.0;
        let health = (u.health / u.max_health(t).max(Fx::ONE)).to_f32();
        let kills = u.kills;
        // (A weapon reloading as the view gets in is not a shot.)
        let reloads = std::array::from_fn(|s| u.weapons[s].reload);
        let type_id = u.type_id;
        let ours = u.owner == game.local_player || game.spectator;
        let model = cockpit.model();
        let mut p = Perspective {
            wireframe: Vec::new(),
            want_control: false,
            controlling: false,
            keys_again: None,
            sent: None,
            fire_pending: false,
            alt: AltKey::default(),
            refusal: false,
            dive: Some(Dive::In),
            dgun_ready: None,
            ready_beeped: f64::MIN,
            ready: false,
            driving: ta_config::Driving::WhereYouLook,
            look_sensitivity: 1.0,
            invert_look: false,
            astern: false,
            reduced_motion: false,
            minimalist: false,
            pad: false,
            reduced_flashes: false,
            unit: id,
            type_id,
            cockpit,
            look_yaw: if cockpit.flies() { 0.0 } else { heading },
            look_pitch: if cockpit.flies() { 0.0 } else { -0.12 },
            zoom: 0,
            wheel: 0.0,
            chase: false,
            night_vision: false,
            before: camera.clone(),
            blend: 0.0,
            leaving: false,
            done: false,
            eye: camera.eye(),
            centre: camera.focus,
            forward: (camera.focus - camera.eye()).normalize_or(Vec3::NEG_Z),
            roll: 0.0,
            fov: cockpit.fov().to_radians(),
            aspect: 16.0 / 9.0,
            body: Mat4::IDENTITY,
            pieces: Vec::new(),
            gun_line: None,
            hud: HudState { entered: now, health, kills, reloads, armour: Armour::worn(1.0 - health), ..Default::default() },
            hours: None,
            attitude: (0.0, 0.0),
            gun_azimuth: None,
            gun_dir: None,
            lost: None,
            leave_after: std::env::var("TA_PERSPECTIVE_LEAVE").ok().and_then(|v| v.parse().ok()),
            sill: model.as_deref().and_then(sill),
            sill_y: None,
            lintel: model.as_deref().and_then(|m| lintel(m, cockpit.tape_width())),
            lintel_y: None,
            model,
            seat: 0.0,
            mount: Mat4::IDENTITY,
            screens: Vec::new(),
            last_eye: None,
            last_vel: Vec3::ZERO,
            smooth_vel: Vec3::ZERO,
            smooth_acc: Vec3::ZERO,
            give: Default::default(),
            chase_lift: 0.0,
            head: None,
        };
        // (Got into a unit already worn, its glass is cracked already.)
        p.hud.crack_to(health, id.slot, now - 1.0);
        // (Gone with the unit's name over it, `perspective_hud`'s `boot_line`: three seconds of it stood
        // under the reticle with the battle on.)
        p.hud.say_for(ta_ui::i18n::t("LINK ESTABLISHED"), now + 0.6, 1.2, false);
        // Captures: the view to start in (`TA_PERSPECTIVE_VIEW=chase|zoom|night`).
        match std::env::var("TA_PERSPECTIVE_VIEW").as_deref() {
            Ok("chase") => p.chase = true,
            Ok("zoom") => p.zoom = 1,
            Ok("night") => p.night_vision = true,
            _ => {}
        }
        // Captures: looking off the hull's way (`TA_PERSPECTIVE_TWIST`, degrees to the right) and
        // up (`TA_PERSPECTIVE_PITCH`, degrees).
        if let Some(d) = std::env::var("TA_PERSPECTIVE_TWIST").ok().and_then(|v| v.parse::<f32>().ok()) {
            p.look_yaw -= d.to_radians();
        }
        if let Some(d) = std::env::var("TA_PERSPECTIVE_PITCH").ok().and_then(|v| v.parse::<f32>().ok()) {
            p.look_pitch += d.to_radians();
        }
        // The crew answers; a unit of the player's own is selected, to give orders to once
        // the view is back over the map.
        game.voices.push((id, ta_audio::SoundEvent::Select));
        if ours {
            game.selection = vec![id];
        }
        game.follow = None;
        p.want_control = capture_control().take && p.may_control(game);
        Some(p)
    }

    /// The unit's model as lines, for the sight's picture of it: each piece's edges, once each,
    /// leaving out the face a selection is drawn with; on a model of many faces (a Supreme
    /// Commander unit's) only the longest [`WIREFRAME_MOST`] of them, which keep its shape.
    pub fn load_wireframe(&mut self, vfs: &ta_vfs::Vfs, game: &Game) {
        let object = &game.sim.types.get(self.type_id).def.object;
        let Some(model) = vfs.read_opt(&format!("objects3d/{object}.3do")).and_then(|bytes| ta_formats::model3do::Model3do::parse(&bytes).ok()) else { return };
        self.wireframe = model.pieces.iter().enumerate().map(|(piece, geometry)| {
            let mut used = std::collections::BTreeSet::new();
            let mut edges = Vec::new();
            for (index, face) in geometry.primitives.iter().enumerate() {
                if Some(index) == geometry.selection_primitive || face.indices.len() < 3 { continue; }
                for (&a, &b) in face.indices.iter().zip(face.indices.iter().cycle().skip(1)).take(face.indices.len()) {
                    if !used.insert((a.min(b), a.max(b))) { continue; }
                    let vertex = |index: u16| geometry.vertices.get(index as usize).map(|v| Vec3::new(v[0] as f32, v[1] as f32, -v[2] as f32) / ta_formats::model3do::FIXED_ONE);
                    if let (Some(a), Some(b)) = (vertex(a), vertex(b)) { edges.push([a, b]); }
                }
            }
            (piece, edges)
        }).collect();
        let total: usize = self.wireframe.iter().map(|(_, edges)| edges.len()).sum();
        if total > WIREFRAME_MOST {
            let mut lengths: Vec<f32> = self.wireframe.iter().flat_map(|(_, edges)| edges.iter().map(|[a, b]| a.distance_squared(*b))).collect();
            lengths.sort_by(|a, b| b.total_cmp(a));
            let least = lengths[WIREFRAME_MOST - 1];
            let mut kept = 0;
            for (_, edges) in &mut self.wireframe {
                edges.retain(|[a, b]| {
                    let keep = a.distance_squared(*b) >= least && kept < WIREFRAME_MOST;
                    kept += keep as usize;
                    keep
                });
            }
        }
    }

    pub fn leave(&mut self, game: &mut Game) {
        if self.leaving {
            return;
        }
        self.leaving = true;
        self.dive = Some(Dive::Out);
        self.release_control(game);
    }

    /// Looks that way on the compass (degrees: 0 north, 90 east), however the unit faces: a staged ride's look. (An aircraft's
    /// view goes with its nose.)
    pub fn face(&mut self, degrees: f32) {
        if !self.cockpit.flies() {
            self.look_yaw = (180.0 - degrees).to_radians();
        }
    }

    /// The camera the map view goes back to: as it was, over where the unit is now.
    pub fn camera_after(&self, game: &Game) -> Camera {
        let mut c = self.before.clone();
        let at = game.scene.unit_position(self.unit, game.alpha()).unwrap_or(self.eye);
        c.focus = Vec3::new(at.x, at.y.max(0.0), at.z);
        c.roll = 0.0;
        c
    }

    /// A frame: the look read, the eye put in the unit, the camera set.
    pub fn update(&mut self, game: &mut Game, input: &Input, camera: &mut Camera, dt: f32, now: f64) {
        let viewport = camera.viewport;
        // Still there to ride in? Destroyed, or taken by a player the view may not follow: the
        // signal is lost. Carried off by a transport: the view climbs back out.
        let unit = game.sim.unit(self.unit);
        let watched = unit.is_some_and(|u| !u.dead && Self::may_watch(game, u));
        let aboard = unit.is_some_and(|u| u.carried_by.is_some());
        if !watched && self.lost.is_none() && !self.leaving {
            self.lost = Some(now);
            game.scene.hide_near = None;
        }
        if self.lost.is_some_and(|t| now - t > LOST_TIME) || watched && aboard || self.leave_after.is_some_and(|after| now - self.hud.entered > after as f64) {
            self.leave(game);
        }
        let alive = watched && !aboard;
        // The dive in and the climb out.
        if self.reduced_motion {
            self.blend = if self.leaving { 0.0 } else { 1.0 };
        }
        if self.leaving {
            self.blend = (self.blend - dt / LEAVE_TIME).max(0.0);
            if self.blend <= 0.0 {
                self.done = true;
            }
        } else {
            self.blend = (self.blend + dt / ENTER_TIME).min(1.0);
        }
        if alive && !self.leaving {
            self.look(input, &game.keys, dt, now);
            // E, or the player's own key for it (a pad's Y): take control of the unit, or let it
            // go; in one that may not be driven (an ally's, an aircraft, a building, a replay),
            // said so.
            if game.keys.key_pressed(input, "ride_control") || input.pad_struck(gilrs::Button::North) {
                if self.may_control(game) {
                    self.want_control = !self.want_control;
                    self.keys_again = Some(now);
                } else {
                    self.hud.say(ta_ui::i18n::t("CANNOT TAKE CONTROL"), now, false);
                }
            }
            self.control(game, input, now);
            self.place_eye(game, dt);
        } else {
            self.release_control(game);
        }
        // The camera: between the map view and the eye while diving or climbing.
        let e = ease(self.blend);
        self.fov = view_fov(self.cockpit, viewport);
        if viewport.x > 0.0 && viewport.y > 0.0 {
            self.aspect = viewport.x / viewport.y;
        }
        let fov = self.fov / ZOOMS[self.zoom];
        if e >= 1.0 {
            aim_camera(camera, self.eye, self.view_dir(), fov, self.roll);
            camera.view_offset = Vec2::ZERO;
        } else {
            let mut from = if self.leaving { self.camera_after(game) } else { self.before.clone() };
            // (As the window is now; TA's own top-down view as the 3D camera framing what it
            // framed: its eye, thousands of units out, made the dive a leap from the sky.)
            from.viewport = viewport;
            if from.mode == CameraMode::Classic {
                from.mode = CameraMode::Perspective;
            }
            // (The interface's share of the window eases out of the picture's middle and back.)
            camera.view_offset = from.view_offset * (1.0 - e);
            let (e0, f0) = (from.eye(), (from.focus - from.eye()).normalize_or(Vec3::NEG_Z));
            let arc = Vec3::Y * (e * (1.0 - e) * 4.0 * 30.0);
            let eye = e0.lerp(self.eye, e) + arc;
            let fwd = slerp_dir(f0, self.view_dir(), e);
            let fov = from.fov_y + (fov - from.fov_y) * e;
            camera.viewport = viewport;
            aim_camera(camera, eye, fwd, fov, self.roll * e);
        }
        if alive && !self.leaving {
            self.watch(game, now, dt);
            self.trace(game, now);
        }
        // Seen from inside, the pieces round the eye go (not from behind it); through the
        // magnified sight or from a modelled cockpit, all of it (from up there the barrel only
        // showed as a pale slab). Only while the camera is close to the eye, diving in and
        // climbing out: hidden from the first frame, the dive went at an empty spot; shown at
        // once on leaving, the climb began inside the turret.
        let margin = if self.zoom > 0 || self.model.is_some() { 1000.0 } else { 1.2 };
        let close = alive && !self.chase && self.blend >= SEAT_AT;
        game.scene.hide_near = close.then_some((self.unit, self.eye, margin));
        self.ride(camera, dt);
    }

    /// The cockpit this frame: in round the eye as the dive ends (not from behind, not through
    /// the magnified sight); the model's give as the unit rides and fires and is hit, and where
    /// its screens land.
    fn ride(&mut self, camera: &Camera, dt: f32) {
        let shown = !self.chase && self.zoom == 0 && self.lost.is_none() && !self.leaving && self.blend >= SEAT_AT;
        self.seat = if shown { (self.seat + dt / SEAT_IN).min(1.0) } else { (self.seat - dt / SEAT_OUT).max(0.0) };
        if self.reduced_motion { self.seat = if shown { 1.0 } else { 0.0 }; }
        let Some(model) = self.model.clone() else { return };
        // The ride: the cockpit sways against the eye's acceleration (bumps, braking, turns),
        // both smoothed over a tenth of a second or so, and none at all for the slightest.
        let dt = dt.max(1e-3);
        let vel = self.last_eye.map_or(Vec3::ZERO, |e| (self.eye - e) / dt);
        let follow = |tau: f32| 1.0 - (-dt / tau).exp();
        if self.last_eye.is_some() {
            self.smooth_vel += (vel - self.smooth_vel) * follow(0.08);
            let acc = (self.smooth_vel - self.last_vel) / dt;
            self.smooth_acc += (acc - self.smooth_acc) * follow(0.12);
        }
        self.last_eye = Some(self.eye);
        self.last_vel = self.smooth_vel;
        let acc_eye = camera.view().transform_vector3(self.smooth_acc);
        for (k, g) in self.give.iter_mut().enumerate() {
            let push = -acc_eye[k] * 0.000012;
            let target = (push.signum() * (push.abs() - 0.0006).max(0.0)).clamp(-0.012, 0.012);
            g.step(target, 14.0, 0.7, dt);
        }
        // Coming in from behind the eye: straight ahead into place, so that nothing of it
        // crosses the view on the way (risen from below, its roof swept across the middle).
        let back = (1.0 - ease(self.seat)) * SLIDE;
        let t = self.hud.entered as f32 + self.hud.sweep;
        let jolt = self.hud.jolt * 0.6;
        let kick = self.hud.kick;
        self.mount = Mat4::from_translation(Vec3::new(self.give[0].x + (t * 37.0).sin() * jolt, self.give[1].x + (t * 29.0).cos() * jolt, self.give[2].x + kick * 0.9 + back)) * Mat4::from_rotation_x(-kick * 0.6);
        if self.reduced_motion { self.mount = Mat4::IDENTITY; }
        // (A screen with a corner behind the eye, or far off the picture, as the cockpit comes in
        // from behind it or goes back out, is none: a panel laid on it was thousands of pixels
        // across, or of no size.)
        let room = camera.viewport;
        let sane = |q: &Vec2| q.x.is_finite() && q.y.is_finite() && q.x > -room.x && q.x < room.x * 2.0 && q.y > -room.y && q.y < room.y * 2.0;
        self.screens = model
            .screens
            .iter()
            .filter_map(|s| {
                let [Some(a), Some(b), Some(c), Some(d)] = s.corners().map(|c| ta_render::cockpit::project(camera, self.fov, self.mount, c).filter(sane)) else { return None };
                Some((s.name.clone(), [a, b, c, d]))
            })
            .collect();
        self.sill_y = self.sill.and_then(|s| ta_render::cockpit::project(camera, self.fov, self.mount, s)).map(|q| q.y);
        self.lintel_y = self.lintel.and_then(|s| ta_render::cockpit::project(camera, self.fov, self.mount, s)).map(|q| q.y);
    }

    /// How hard it rains on the glass (0..1): as the world shows it (none with the WEATHER setting
    /// off), and none with the eye under the sea (a Commander on the sea bed).
    pub fn rain_on_glass(&self, game: &Game) -> f32 {
        if self.eye.y < game.sim.world.sea_level.to_f32() { 0.0 } else { game.effects.rain_shown().clamp(0.0, 1.0) }
    }

    /// How the modelled cockpit is drawn this frame; none while it is down.
    pub fn cockpit_frame(&self, game: &Game, now: f64) -> Option<CockpitFrame> {
        if self.minimalist {
            return None;
        }
        let rain = self.rain_on_glass(game);
        let model = self.model.as_ref()?;
        if self.seat <= 0.0 {
            return None;
        }
        let side = game.sim.unit(self.unit).and_then(|u| game.sim.players.get(u.owner as usize)).map_or("", |p| p.side.as_str());
        // The side's colour on the trim, and its paint on the steel.
        let (trim, paint) = if side.eq_ignore_ascii_case("ARM") {
            (Vec3::new(0.1, 0.26, 0.62), COCKPIT_PAINT_ARM)
        } else if side.eq_ignore_ascii_case("CORE") {
            (Vec3::new(0.62, 0.07, 0.04), COCKPIT_PAINT_CORE)
        } else {
            (Vec3::new(0.62, 0.45, 0.12), COCKPIT_PAINT_OTHER)
        };
        // The crew's levers and sticks follow the unit as it drives itself: tillers lean with
        // its speed, the one on the side it turns to pulls back; sticks lean with the turn too.
        let throttle = self.hud.controls_speed.x.clamp(-0.2, 1.0);
        let steer = self.hud.controls_turn.x.clamp(-1.0, 1.0);
        let parts = model
            .parts
            .iter()
            .map(|(name, _)| match name.as_str() {
                "lever_l" => Mat4::from_rotation_x(TILLER_TURN * (-steer).max(0.0) - TILLER_DRIVE * throttle),
                "lever_r" => Mat4::from_rotation_x(TILLER_TURN * steer.max(0.0) - TILLER_DRIVE * throttle),
                "stick" => Mat4::from_rotation_z(-steer * 0.3),
                // A walker's two sticks: both forward with the speed, apart to turn.
                "stick_l" => Mat4::from_rotation_x(-(throttle - steer * 0.6) * 0.28),
                "stick_r" => Mat4::from_rotation_x(-(throttle + steer * 0.6) * 0.28),
                "helm" => Mat4::from_rotation_z(-steer * 1.6),
                _ => Mat4::IDENTITY,
            })
            .collect();
        let alarm = if self.hud.health < 0.35 { 1.0 } else { 0.0 };
        let flash = if self.reduced_flashes { 0.0 } else { self.hud.hits.last().map_or(0.0, |h| (1.0 - (now - h.0) as f32 / 0.3).clamp(0.0, 1.0) * h.2) };
        // (On once it is in round the eye.)
        let lamps = (((now - self.hud.entered) as f32 - LAMPS_AT) / 0.35).clamp(0.0, 1.0);
        // The cabin lamp, steady; with the hull failing it stutters (not with flashes reduced).
        let stutter = if alarm > 0.0 && !self.reduced_flashes {
            let k = (now * 12.0) as u64;
            let roll = (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) % 100;
            if roll < 12 { 0.35 } else if roll < 20 { 0.7 } else { 1.0 }
        } else {
            1.0
        };
        Some(CockpitFrame {
            mount: self.mount,
            fov_y: self.fov,
            parts,
            trim,
            paint,
            lamps,
            alarm,
            flash,
            cabin: Vec3::new(1.0, 0.84, 0.62) * 0.55 * stutter,
            glow: Vec3::new(0.25, 0.9, 0.35) * 0.3 * lamps,
            sun: 0.55,
            // Hold blinking warning lamps visibly on; health text and directional hit
            // indicators remain available without pulsing the whole cabin.
            time: if self.reduced_flashes { 0.25 } else { now as f32 },
            rain,
            // (The drops run in the battle's time: still while it is paused.)
            rain_time: crate::scene::game_seconds(game.sim.tick, game.alpha()) as f32,
            flies: self.cockpit.flies(),
            // (Once it is in place round the eye: coming in, the battle is seen round it.)
            walls: ((self.seat - 0.8) / 0.2).clamp(0.0, 1.0),
            brightness: if self.night_vision { 1.0 / NIGHT_EXPOSURE } else { 1.0 },
        })
    }

    /// The view's direction this frame (the look, with the firing kick and hits' jolt).
    pub fn view_dir(&self) -> Vec3 {
        self.forward
    }

    /// Where the eye is going (world units a second, smoothed): an aircraft's flight path.
    pub fn velocity(&self) -> Vec3 {
        self.smooth_vel
    }

    /// Reads the mouse (and a gamepad's sticks) into where the eye looks, and the view's own keys:
    /// the sight's magnification, the view from behind and the night sight. The view turns as far
    /// as the mouse goes (at the LOOK SENSITIVITY setting's pace, up and down the other way round
    /// with INVERT LOOK), driving too: the guns come round to it at their own pace, the sight's
    /// ring showing where they point meanwhile.
    fn look(&mut self, input: &Input, keys: &crate::keys::Bindings, dt: f32, now: f64) {
        if keys.key_pressed(input, "ride_behind") || input.pad_struck(gilrs::Button::West) {
            self.chase = !self.chase;
        }
        if keys.key_pressed(input, "ride_night") || input.pad_struck(gilrs::Button::LeftTrigger) {
            self.night_vision = !self.night_vision;
            let text = if self.night_vision { ta_ui::i18n::n("NIGHT SIGHT ON") } else { ta_ui::i18n::n("NIGHT SIGHT OFF") };
            self.hud.say(ta_ui::i18n::t(text), now, false);
        }
        let steps = wheel_steps(&mut self.wheel, input.wheel);
        let zoom_in = steps > 0 || keys.key_pressed(input, "ride_zoom_in");
        let zoom_out = steps < 0 || keys.key_pressed(input, "ride_zoom_out");
        if zoom_in {
            self.zoom = (self.zoom + 1).min(ZOOMS.len() - 1);
        } else if zoom_out {
            self.zoom = self.zoom.saturating_sub(1);
        }
        // The mouse: raw motion (the cursor is held in the window), else the cursor's (never
        // both: a frame without raw motion would take the cursor's as more of it). A pad's right
        // stick turns the view as fast as two and a half radians a second, gently near its
        // middle (the hidden cursor it moves meanwhile is left out: that stops at the window's
        // edge), its left one as fast as two unless it drives the unit. Slower through the sight.
        let aim = input.pad_aim;
        let delta = if input.raw_seen { input.raw_delta } else if aim != Vec2::ZERO { Vec2::ZERO } else { input.mouse_delta };
        let sticks = aim * aim.length().powf(0.7) * 2.5 + if self.controlling { Vec2::ZERO } else { input.pad_pan * 2.0 };
        let steady = ZOOMS[self.zoom].sqrt();
        let turn = delta * (MOUSE_LOOK * self.look_sensitivity / steady) + sticks * (dt / steady);
        let turn = if self.invert_look { Vec2::new(turn.x, -turn.y) } else { turn };
        // (Captures: the view swept round to the right, `TA_PERSPECTIVE_SWEEP` degrees a second.)
        let turn = turn + Vec2::new(capture_sweep().to_radians() * dt, 0.0);
        if self.cockpit.flies() {
            // Aircraft: round from the nose, which the view turns with.
            self.look_yaw = (self.look_yaw - turn.x).clamp(-2.4, 2.4);
            self.look_pitch = (self.look_pitch - turn.y).clamp(-1.1, 0.8);
        } else {
            let (lo, hi) = if self.controlling { (-1.56, 1.56) } else { self.cockpit.pitch_range() };
            self.look_yaw -= turn.x;
            self.look_pitch = ease_into(self.look_pitch, self.look_pitch - turn.y, lo, hi, 2.5 * dt);
        }
    }

    /// Whether the player may take control of the unit: their own finished ground unit, hovercraft
    /// or ship, in a battle they play (not watching it, not a replay of it).
    pub fn may_control(&self, game: &Game) -> bool {
        !game.spectator && game.playback.is_none() && game.sim.unit(self.unit).is_some_and(|unit| {
            unit.owner == game.local_player && !unit.dead && unit.is_complete()
                && matches!(game.sim.unit_type(unit).locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval)
        })
    }

    /// Whether a gamepad is what the player is using: taken up after the keys' hints first
    /// showed, they show again, the pad's.
    pub fn set_pad(&mut self, pad: bool, now: f64) {
        if pad && !self.pad && now - self.hud.entered >= KEYS_FROM as f64 {
            self.keys_again = Some(now);
        }
        self.pad = pad;
    }

    /// Whether the unit, left standing while driven where the player looks, comes round to where
    /// they look: a walker (a kbot, a Commander, a Krogoth turns its body to look round, as a
    /// person does), or a unit whose gun cannot turn across its hull (it aims with its hull).
    /// Turrets turn on their own: a tank's or a ship's hull stays as it is.
    fn faces_look(&self, game: &Game) -> bool {
        if matches!(self.cockpit, Cockpit::Walker | Cockpit::Titan | Cockpit::Commander) {
            return true;
        }
        let Some(u) = game.sim.unit(self.unit) else { return false };
        let t = game.sim.unit_type(u);
        u.weapon_slots(t).iter().flatten().next().is_some_and(|&w| !game.sim.weapon_types.get(w).def.turret)
    }

    /// Lets the unit go, if the player was driving it: it takes up its orders, unless it was driven off.
    fn release_control(&mut self, game: &mut Game) {
        if self.controlling {
            game.issue(ta_sim::Command::DirectControl { player: game.local_player, unit: self.unit, input: None });
            self.controlling = false;
        }
        self.sent = None;
        self.fire_pending = false;
        self.alt.forget();
        self.astern = false;
        self.dgun_ready = None;
    }

    /// The window has lost the keys and the mouse (another program brought forward): a trigger
    /// held then is let go by the system, not by the player, so a D-gun charging is given up, not
    /// fired. (As a drag is: `Game::cancel_pointer_gestures`.)
    pub fn window_left(&mut self) {
        self.alt.forget();
    }

    /// The player's hands on the unit, while they have taken control of it: its input goes to the
    /// battle as it changes, and once a second besides (at most once a tick), the sight where the
    /// view looks, the way it goes as [`drive`] has it (the keys, else a pad's left stick part way,
    /// where the player looks or as a tank's controls). Let go (E again), or no longer theirs to
    /// drive, it is released.
    fn control(&mut self, game: &mut Game, input: &Input, now: f64) {
        if !(self.want_control && self.may_control(game)) {
            self.want_control = false;
            self.release_control(game);
            return;
        }
        self.fire_pending |= game.keys.key_pressed(input, "ride_fire") || input.pad_struck(gilrs::Button::RightTrigger);
        let (alt_pressed, alt_held) = (game.keys.key_pressed(input, "ride_alt_fire"), game.keys.key_held(input, "ride_alt_fire"));
        self.alt.read(alt_pressed, alt_held);
        // (A D-gun without the energy for its shot refuses, as it is asked: it neither charges nor
        // fires. Once at a time: not again until it has done blinking.)
        if alt_pressed && self.controlling && !self.hud.refusing(now) && self.alt_starved(game) {
            self.hud.refused = now;
            self.refusal = true;
        }
        // (The D-gun come ready, cooled down and with the energy for a shot: a beep.)
        if self.controlling {
            let ready = self.dgun_can_fire(game);
            if ready_due(self.dgun_ready, ready, now - self.ready_beeped) {
                self.ready_beeped = now;
                self.ready = true;
            }
            self.dgun_ready = ready;
        }
        let tick = game.sim.tick;
        if self.sent.is_some_and(|(_, at)| at == tick) {
            return;
        }
        let angle = |radians: f32| ((radians * 65536.0 / std::f32::consts::TAU).round() as i64 + 32768).rem_euclid(65536) as i32 - 32768;
        let capture = capture_control();
        // The way pushed (right, ahead): the keys (and the captures' words), else a pad's left
        // stick, part way, its sweep round the side of the view given slack.
        let key = |plus: bool, minus: bool| (plus as i8 - minus as i8) as f32;
        let held = |action| game.keys.key_held(input, action);
        let keys = Vec2::new(
            key(held("ride_right") || capture.right, held("ride_left") || capture.left),
            key(held("ride_forward") || capture.drive, held("ride_back") || capture.back),
        );
        let (way, slack) = if keys != Vec2::ZERO { (keys, 0.0) } else { (Vec2::new(input.pad_pan.x, -input.pad_pan.y), ASTERN_SLACK) };
        let faces_look = self.faces_look(game);
        let d = drive(way, self.look_yaw, self.driving, faces_look, self.astern, slack);
        self.astern = d.astern;
        let command = ta_sim::DirectInput {
            throttle: d.throttle,
            turn: d.turn,
            course: d.course.map(angle),
            heading: angle(self.look_yaw),
            pitch: angle(self.look_pitch).clamp(-16384, 16384),
            fire: capture.fire || self.fire_pending || game.keys.key_held(input, "ride_fire") || input.pad_right_bumper(),
            alt: alt_trigger(self.sent.is_some_and(|(last, _)| last.alt.down()), self.alt.pending || capture.alt, self.alt.released, capture.alt || alt_held),
            eye: self.sight_height(game),
        };
        self.alt.went(command.alt);
        if !send_input(self.sent, command, tick) {
            return;
        }
        game.issue(ta_sim::Command::DirectControl { player: game.local_player, unit: self.unit, input: Some(command) });
        self.controlling = true;
        self.sent = Some((command, tick));
        self.fire_pending = false;
    }

    /// How high over the unit the view's line passes it, as its input tells it (`DirectInput::eye`),
    /// from the seat or from behind the unit. (As last sent while it is within a pixel: the head of
    /// a walker bobs.)
    fn sight_height(&self, game: &Game) -> Option<i32> {
        self.last_eye?;
        let at = game.scene.unit_position(self.unit, game.alpha())?;
        let height = height_over(self.eye, self.view_dir(), at);
        let told = (height * ta_sim::DirectInput::EYE as f32).round().clamp(-ta_sim::DirectInput::EYE_MOST as f32, ta_sim::DirectInput::EYE_MOST as f32) as i32;
        let last = self.sent.and_then(|(input, _)| input.eye);
        Some(last.filter(|last| (last - told).abs() <= ta_sim::DirectInput::EYE).unwrap_or(told))
    }

    /// Whether the D-gun has refused since this was last asked: its sound is due.
    pub fn take_refusal(&mut self) -> bool {
        std::mem::take(&mut self.refusal)
    }

    /// The dive or the climb begun since this was last asked: its rush is due.
    pub fn take_dive(&mut self) -> Option<Dive> {
        self.dive.take()
    }

    /// Whether the ears are inside the unit: its hull closed round the eye as the dive ends (not
    /// from behind it, nor on the way out, nor the signal lost).
    pub fn inside(&self) -> bool {
        !self.chase && !self.leaving && self.lost.is_none() && self.blend >= SEAT_AT
    }

    /// Whether the D-gun has come ready since this was last asked: its beep is due.
    pub fn take_ready(&mut self) -> bool {
        std::mem::take(&mut self.ready)
    }

    /// Whether the unit's D-gun could fire now (none where its second trigger is no D-gun): loaded
    /// and cooled down, with the energy for a shot.
    fn dgun_can_fire(&self, game: &Game) -> Option<bool> {
        if game.sim.alt_fire(self.unit) != Some(ta_sim::AltFire::Charge) {
            return None;
        }
        let u = game.sim.unit(self.unit)?;
        let t = game.sim.unit_type(u);
        let loaded = (1..ta_data::unit::MAX_WEAPONS).all(|s| u.weapon_slots(t)[s].is_none_or(|w| !game.sim.weapon_types.get(w).command_fire || u.weapons[s].reload == 0));
        Some(loaded && !self.alt_starved(game) && game.sim.alt_fires_here(self.unit))
    }

    /// Whether the unit's second trigger is a Commander's D-gun without the energy for a shot.
    fn alt_starved(&self, game: &Game) -> bool {
        if game.sim.alt_fire(self.unit) != Some(ta_sim::AltFire::Charge) {
            return false;
        }
        let Some(u) = game.sim.unit(self.unit) else { return false };
        let energy = game.sim.players.get(u.owner as usize).map_or(ta_sim::Fx::ZERO, |player| player.economy.energy);
        u.weapon_slots(game.sim.unit_type(u)).iter().flatten().map(|&w| game.sim.weapon_types.get(w)).any(|w| w.command_fire && game.sim.shot_energy(u.id, w) > energy)
    }

    /// Puts the eye in the unit as it is drawn this frame, looking where the view looks.
    fn place_eye(&mut self, game: &mut Game, dt: f32) {
        let alpha = game.alpha();
        let Some(body) = game.scene.pose(&game.sim, self.unit, alpha, &mut self.pieces) else { return };
        self.body = body;
        let Some(u) = game.sim.unit(self.unit) else { return };
        let t = game.sim.unit_type(u);
        let bounds = game.scene.piece_bounds(self.type_id);
        let bound = |i: usize| bounds.as_ref().and_then(|b| b.get(i).copied().flatten()).map_or((Vec3::ZERO, Vec3::ZERO), |b| (b.min, b.max));
        let named = |names: &[&str]| names.iter().find_map(|n| t.model.pieces.iter().position(|p| p.name.eq_ignore_ascii_case(n))).filter(|&i| i < self.pieces.len() && self.pieces[i] != Mat4::ZERO);
        // The piece the main gun aims from, and the piece under the body that carries it (a
        // barrel's turret).
        let aim_piece = u.direct_control().and_then(|control| control.aim_piece).or_else(|| (0..ta_data::unit::MAX_WEAPONS).filter(|&s| u.weapon_slots(t)[s].is_some()).find_map(|s| game.sim.aim_from_piece(u, s))).filter(|&i| i < self.pieces.len());
        let gun_mount = aim_piece.map(|mut i| {
            while let Some(parent) = t.model.pieces.get(i).and_then(|p| p.parent) {
                if t.model.pieces.get(parent).is_none_or(|p| p.parent.is_none()) {
                    break;
                }
                i = parent;
            }
            i
        });
        // The hull's attitude, and where its main turret and gun point.
        self.attitude = attitude_of(&body);
        let drawn = |i: usize| self.pieces.get(i).filter(|m| **m != Mat4::ZERO);
        self.gun_azimuth = gun_mount.and_then(drawn).map(|m| turret_azimuth(&body, m));
        // Driving, the ring is where the gun points across (its turret as turned: it comes round to
        // the sight at its own pace, the view as fast as the mouse), at the sight's own height: it
        // closes on the sight as the gun comes on. (Up and down, a shell's arc lifts the barrel
        // over the sight's line: the barrel's own pitch would hold the ring over the sight.)
        self.gun_dir = if self.controlling {
            let ahead = body.transform_vector3(Vec3::Z);
            let hull = ahead.x.atan2(ahead.z);
            self.gun_azimuth.map(|across| aim_direction(hull - across, self.look_pitch))
        } else { aim_piece.and_then(drawn).map(|matrix| matrix.transform_vector3(Vec3::Z).normalize_or(Vec3::Z)) };
        let lift = self.cockpit.lift();
        let mid = |lo: Vec3, hi: Vec3| (lo + hi) * 0.5;
        // Where the crew sits: in a walker's head (the visor at its front), in a turret's
        // cupola (on top, towards the back), over an aircraft's nose, high amidships on a ship.
        let (piece, local) = match self.cockpit {
            Cockpit::Walker | Cockpit::Titan | Cockpit::Commander => match named(&["head"]) {
                Some(i) => {
                    let (lo, hi) = bound(i);
                    (Some(i), Vec3::new(mid(lo, hi).x, lo.y + (hi.y - lo.y) * 0.6, mid(lo, hi).z + (hi.z - mid(lo, hi).z) * 0.4))
                }
                None => {
                    let i = named(&["torso", "chest", "body"]).or(gun_mount);
                    let (lo, hi) = i.map_or((Vec3::ZERO, Vec3::ZERO), bound);
                    (i, Vec3::new(mid(lo, hi).x, hi.y + lift, mid(lo, hi).z + (hi.z - mid(lo, hi).z) * 0.4))
                }
            },
            Cockpit::Vehicle | Cockpit::Hover | Cockpit::Emplacement => {
                let i = named(&["turret", "cupola", "cab", "cockpit"]).or(gun_mount);
                let (lo, hi) = i.map_or((Vec3::ZERO, Vec3::ZERO), bound);
                // Right over the gun, so its barrel runs out ahead below the eye (between twin
                // barrels), measured once on the model as built: measured on the pieces as
                // posed, the eye hopped from barrel to barrel as each recoiled or flashed, or as
                // a rounding put one level with the other ahead while the turret turned.
                let over_gun = i
                    .and_then(|i| {
                        if self.gun_line.is_none_or(|(at, _)| at != i) {
                            self.gun_line = bounds.as_deref().and_then(|b| gun_line(&t.model, i, b)).map(|x| (i, x));
                        }
                        self.gun_line.map(|(_, x)| x)
                    })
                    .unwrap_or(mid(lo, hi).x);
                (i, Vec3::new(over_gun, hi.y + lift, lo.z + (hi.z - lo.z) * 0.3))
            }
            Cockpit::Canopy | Cockpit::Gunship => {
                let i = named(&["cockpit", "canopy"]).or(Some(0));
                let (lo, hi) = i.map_or((Vec3::ZERO, Vec3::ZERO), bound);
                (i, Vec3::new(mid(lo, hi).x, hi.y + lift, mid(lo, hi).z + (hi.z - mid(lo, hi).z) * 0.45))
            }
            Cockpit::Bridge | Cockpit::Periscope => {
                let (lo, hi) = bound(0);
                let top = t.model.height.to_f32().max(hi.y);
                (Some(0), Vec3::new(mid(lo, hi).x, top * 0.75 + lift, mid(lo, hi).z + (hi.z - lo.z) * 0.1))
            }
        };
        let eye = match piece.filter(|&i| i < self.pieces.len() && self.pieces[i] != Mat4::ZERO) {
            Some(i) => self.pieces[i].transform_point3(local),
            None => body.transform_point3(Vec3::new(0.0, t.model.height.to_f32() + lift, 0.0)),
        };
        // A walker's head bobs and sways with each step of its script's walk (by a tenth of the
        // eye's height, jerkily from frame to frame): the eye goes with it eased, in the body's own
        // frame, so that the body's turning and its way over the ground carry it at once, and the
        // step is felt rather than shaken.
        let eye = if matches!(self.cockpit, Cockpit::Walker | Cockpit::Titan | Cockpit::Commander) {
            let base = body.transform_point3(Vec3::ZERO);
            let held = body.inverse().transform_vector3(eye - base);
            let ease = if self.reduced_motion { HEAD_EASE * 3.0 } else { HEAD_EASE };
            let head = self.head.map_or(held, |head| head + (held - head) * (1.0 - (-dt / ease).exp()));
            self.head = Some(head);
            base + body.transform_vector3(head)
        } else {
            eye
        };
        // A submarine's periscope breaks the surface.
        let eye = if self.cockpit == Cockpit::Periscope { Vec3::new(eye.x, eye.y.max(game.sim.world.sea_level.to_f32() + lift), eye.z) } else { eye };
        let (fwd, up) = (body.transform_vector3(Vec3::Z).normalize_or(Vec3::Z), body.transform_vector3(Vec3::Y).normalize_or(Vec3::Y));
        let mut look = if self.cockpit.flies() {
            // Along the nose, a little down to see the ground ahead, turned by the look.
            let nose = fwd;
            let side = nose.cross(Vec3::Y).normalize_or(Vec3::X);
            let down = glam::Quat::from_axis_angle(side, -0.1 + self.look_pitch);
            glam::Quat::from_axis_angle(up, self.look_yaw) * down * nose
        } else {
            aim_direction(self.look_yaw, self.look_pitch)
        };
        // The kick of a shot and the jolt of a hit, dying away.
        self.hud.kick *= (-dt * 9.0).exp();
        self.hud.jolt *= (-dt * 7.0).exp();
        if self.reduced_motion {
            self.hud.kick = 0.0;
            self.hud.jolt = 0.0;
        }
        look.y += self.hud.kick;
        // (Phases in f64, reduced to a turn: as smooth in a long game as in a short one.)
        let t_now = (game.sim.tick as f64 + alpha as f64) * 0.37;
        let phase = |k: f64| ((t_now * k) % std::f64::consts::TAU) as f32;
        look += Vec3::new(phase(13.0).sin(), phase(17.0).cos(), 0.0) * self.hud.jolt;
        let look = look.normalize_or(fwd);
        // Aircraft roll with their bank; the rest keep the horizon level.
        self.roll = if self.cockpit.flies() && !self.reduced_motion {
            let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
            let level_up = right.cross(look);
            let tilted = up - look * up.dot(look);
            tilted.dot(right).atan2(tilted.dot(level_up))
        } else {
            0.0
        };
        if self.chase {
            // Behind and above, looking the same way.
            let r = t.radius.to_f32().max(8.0);
            let flat = Vec3::new(look.x, 0.0, look.z).normalize_or(fwd);
            let centre = body.transform_point3(Vec3::new(0.0, t.model.height.to_f32() * 0.5, 0.0));
            self.centre = centre;
            let mut at = centre - flat * (r * 4.0 + 40.0) + Vec3::Y * (r * 1.4 + 18.0);
            // (Over the ground as it is drawn, or the sea: a building's pad and its bank raise it;
            // and high enough to see the unit over a ridge between them, risen at once, settling
            // back. The line to it is held to the land alone: one under the sea, a submarine or a
            // Commander on the sea bed, is seen through the water, not lifted over by its surface.)
            let world = &game.sim.world;
            let land = |x: f32, z: f32| {
                let ground = crate::scene::drawn_ground(world, x, z);
                ground + crate::crags::over(Vec3::new(x, ground, z))
            };
            at.y = at.y.max(land(at.x, at.z).max(world.sea_level.to_f32()) + 6.0);
            let over_ridge = chase_clearance(centre, at, |x, z| land(x, z) + 4.0);
            self.chase_lift = if over_ridge >= self.chase_lift { over_ridge } else { self.chase_lift + (over_ridge - self.chase_lift) * (1.0 - (-dt * 2.0).exp()) };
            at.y += self.chase_lift;
            self.eye = at;
            self.forward = (centre + look * 120.0 - at).normalize_or(look);
        } else {
            self.eye = eye;
            self.forward = look;
        }
    }

    /// `TA_PERSPECTIVE_TRACE=1`: a line a frame on the unit and the view (for judging how it
    /// drives in captures): the interface's time, the battle's tick, where the unit stands, its
    /// heading, where the view looks and the course and throttle sent (degrees, round from north
    /// as the heading tape reads), its speed (px a tick), and the eye's height over the unit.
    fn trace(&self, game: &Game, now: f64) {
        static ON: OnceLock<bool> = OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("TA_PERSPECTIVE_TRACE").is_ok_and(|v| v == "1")) {
            return;
        }
        let Some(u) = game.sim.unit(self.unit) else { return };
        let compass = |radians: f32| (180.0 - radians.to_degrees()).rem_euclid(360.0);
        let angle = |a: i32| a as f32 * std::f32::consts::TAU / 65536.0;
        let sent = self.sent.map(|(input, _)| input);
        let pos = u.pos.to_f32();
        eprintln!(
            "trace t={now:.3} tick={} pos={:.1},{:.1} hull={:.1} look={:.1} course={} throttle={} speed={:.3} eye={:.1}",
            game.sim.tick,
            pos[0],
            pos[2],
            compass(angle(u.heading)),
            compass(self.look_yaw),
            sent.and_then(|i| i.course).map_or("-".to_string(), |c| format!("{:.1}", compass(angle(c)))),
            sent.map_or(0, |i| i.throttle),
            u.speed.to_f32(),
            self.eye.y - pos[1],
        );
    }

    /// Hits taken, kills scored, shots fired, and the instruments' needles.
    fn watch(&mut self, game: &mut Game, now: f64, dt: f32) {
        let Some(u) = game.sim.unit(self.unit) else { return };
        let t = game.sim.unit_type(u);
        let health = (u.health / u.max_health(t).max(Fx::ONE)).to_f32().clamp(0.0, 1.0);
        let top = t.max_speed.to_f32().max(0.01);
        // Hits: the way they came from, and a jolt as hard as the blow.
        if health < self.hud.health - 0.001 {
            let blow = ((self.hud.health - health) * 6.0).clamp(0.15, 1.0);
            let from = u.last_attacker.and_then(|a| game.sim.unit(a)).map(|a| Vec3::from_array(a.pos.to_f32()));
            // (The armour takes it from the hull's side.)
            self.hud.armour.hit(self.hud.health - health, from.map_or(0.0, |q| off_heading(u, q)));
            self.hud.hits.push((now, from, blow));
            self.hud.jolt = (self.hud.jolt + blow * 0.02).min(0.05);
            for (mark, text) in [(0.6, ta_ui::i18n::n("HULL DAMAGED")), (0.35, ta_ui::i18n::n("HULL BREACHED")), (0.15, ta_ui::i18n::n("HULL CRITICAL"))] {
                if self.hud.health >= mark && health < mark {
                    self.hud.say(ta_ui::i18n::t(text), now, true);
                }
            }
        }
        self.hud.crack_to(health, u.id.slot, now);
        self.hud.hits.retain(|h| now - h.0 < 2.5);
        self.hud.health = health;
        self.hud.armour.settle(1.0 - health);
        // Kills (the sight's bracket closes up on a target destroyed; the unit's page counts them).
        if u.kills > self.hud.kills {
            self.hud.kills = u.kills;
            self.hud.kill_flash = Some(now);
        }
        // What the guns are on: since when, and how it was last seen; gone dead, its bracket
        // collapses where it was.
        let target = self.target(game);
        if target.is_some_and(|id| self.hud.target.is_none_or(|(old, _)| old != id)) {
            self.hud.target = target.map(|id| (id, now));
        } else if target.is_none() {
            self.hud.target = None;
        }
        if let Some(gone) = self.hud.last_target.take_if(|m| Some(m.id) != target)
            && game.sim.unit(gone.id).is_none_or(|g| g.dead)
        {
            self.hud.destroyed = Some((gone, now));
        }
        if let Some(on) = target.and_then(|id| game.sim.unit(id))
            && let Some(at) = game.scene.unit_position(on.id, game.alpha())
        {
            let mut corners = self.hud.last_target.take().map(|m| m.corners).unwrap_or_default();
            drawn_corners(game, on, at, &mut corners);
            self.hud.last_target = Some(Marked { id: on.id, corners });
        }
        if self.hud.destroyed.as_ref().is_some_and(|d| now - d.1 > 1.0) {
            self.hud.destroyed = None;
        }
        // Shots: a reload starting is a shot; the camera kicks with the gun. A reload over is
        // the weapon ready.
        for s in 0..ta_data::unit::MAX_WEAPONS {
            let r = u.weapons[s].reload;
            if r > self.hud.reloads[s] + 1 {
                self.hud.last_shot[s] = now;
                if let Some(w) = u.weapon_slots(t)[s] {
                    let wt = game.sim.weapon_types.get(w);
                    let heavy = (wt.default_damage.to_f32() / 400.0).clamp(0.2, 1.0);
                    self.hud.kick = (self.hud.kick + 0.004 + heavy * 0.012).min(0.03);
                }
            }
            if r == 0 && self.hud.reloads[s] > 0 {
                self.hud.ready_since[s] = now;
            }
            self.hud.reloads[s] = r;
        }
        self.hud.speed.step(u.speed.to_f32() / top, 7.0, 0.55, dt);
        // Turning: the hull's heading a second, against the fastest it turns (right is a
        // smaller heading).
        let heading = u.heading as f32 * std::f32::consts::TAU / 65536.0;
        let fastest = (t.turn_rate.max(1) as f32 * std::f32::consts::TAU / 65536.0 * ta_sim::cob::TICKS_PER_SECOND as f32).max(0.01);
        // (In the battle's time: at twice the speed it read twice the turn.)
        let battle_dt = dt * game.speed.max(0.01);
        let turning = self.hud.heading.map_or(0.0, |h| -wrap(heading - h) / battle_dt.max(1e-3) / fastest);
        self.hud.heading = Some(heading);
        self.hud.turn.step(turning.clamp(-1.0, 1.0), 8.0, 0.7, dt);
        self.hud.controls_speed.step(self.hud.speed.x, 3.0, 1.0, dt);
        self.hud.controls_turn.step(self.hud.turn.x, 3.0, 1.0, dt);
        let ground = game.sim.world.height_at(u.pos.x, u.pos.z).max(game.sim.world.sea_level);
        self.hud.altitude.step((u.pos.y - ground).to_f32(), 5.0, 0.8, dt);
        self.hud.sweep = (self.hud.sweep + dt * 2.2) % std::f32::consts::TAU;
        self.hud.messages.retain(|m| now < m.at + m.seconds as f64);
    }

    /// The unit's weapons, for the instruments: those that read the same (their name, reach and
    /// reload, fired on command or not) in several of its places once, with how many it carries,
    /// as its F1 page has them (a mod's units carry up to eight: the Fatboy's four Gauss cannons
    /// are one row, "Gauss Cannon x4"). The first loaded of them stands for them all. Not those that
    /// two triggers fire, one each (`Sim::trigger_slots`): the Millennium's two guns, each on its own
    /// button, have a row each.
    pub fn weapons(&self, game: &Game) -> Vec<WeaponState> {
        let Some(u) = game.sim.unit(self.unit) else { return Vec::new() };
        let t = game.sim.unit_type(u);
        let slots = u.weapon_slots(t);
        // (Not a range circle drawn with a weapon, TA: Escalation's: it never fires.)
        let has_normal = slots.iter().flatten().map(|&w| game.sim.weapon_types.get(w)).any(|w| !w.command_fire && !w.def.range_ring());
        let [_, second] = game.sim.trigger_slots(t, &slots);
        let each = (0..ta_data::unit::MAX_WEAPONS).filter_map(|s| {
            let w = game.sim.weapon_types.get(slots[s]?);
            if w.def.range_ring() {
                return None;
            }
            // (A driven Commander's D-gun cools down for longer than it loads.)
            let cools = self.controlling && w.command_fire && s != 0 && game.sim.alt_fire(u.id) == Some(ta_sim::AltFire::Charge);
            let full = if cools { w.reload_ticks.max(ta_sim::COOLDOWN_TICKS) } else { w.reload_ticks.max(1) } as f32;
            Some(WeaponState {
                slot: s,
                slots: 1 << s,
                count: 1,
                name: weapon_name(w),
                left: (u.weapons[s].reload as f32 / full).clamp(0.0, 1.0),
                ready: u.weapons[s].reload == 0,
                range: w.range.to_f32(),
                reload: full / ta_sim::cob::TICKS_PER_SECOND as f32,
                manual: w.command_fire && s != 0 && has_normal,
                second: second[s],
            })
        });
        let mut out: Vec<WeaponState> = Vec::new();
        for w in each {
            match out.iter_mut().find(|o| o.reads_as(&w)) {
                Some(o) => o.join(w),
                None => out.push(w),
            }
        }
        for w in out.iter_mut().filter(|w| w.count > 1) {
            w.name = ta_ui::i18n::tf("{name} x{n}", &[("name", &w.name), ("n", &w.count)]);
        }
        out
    }

    /// What the unit's guns are on, else the unit an attack order names: when the viewer can
    /// see it.
    pub fn target(&self, game: &Game) -> Option<UnitId> {
        let u = game.sim.unit(self.unit)?;
        let aimed = u.weapons.iter().find_map(|w| match w.target {
            Some(Target::Unit(id)) => Some(id),
            _ => None,
        });
        let ordered = match u.orders.front() {
            Some(Order::Attack(Target::Unit(id)) | Order::ManualFire(Target::Unit(id))) => Some(*id),
            _ => None,
        };
        aimed.or(ordered).filter(|&id| game.sim.unit(id).is_some_and(|t| !t.dead && game.seen(t) == Seen::Visible))
    }
}

/// A weapon's name as the interface shows it: TA's own (in the player's language, where a mod
/// translates it; one without a name, by its id, as the data has it), its one misspelling put
/// right (the Anaconda's "Light Guass"), the data left as it is.
pub(crate) fn weapon_name(w: &ta_sim::WeaponType) -> String {
    let name = w.def.display_name.trim();
    let shown = if name.is_empty() { w.name.trim() } else { ta_ui::i18n::td(name) };
    shown.replace("Guass", "Gauss")
}

/// One of the unit's weapons (or several that read the same), as the instruments show it.
pub struct WeaponState {
    /// Its place on the unit (0..8; of several, the first's), the places of all it stands for
    /// (bits), and how many.
    pub slot: usize,
    pub slots: u8,
    pub count: usize,
    pub name: String,
    /// The share of its reload still to come (0: loaded), and whether it is loaded.
    pub left: f32,
    pub ready: bool,
    /// Its reach (world units) and its reload (seconds).
    pub range: f32,
    pub reload: f32,
    /// Fired only when ordered to (the Commander's D-gun beside its laser).
    pub manual: bool,
    /// Fired by the second trigger, driven (`Sim::trigger_slots`).
    pub second: bool,
}

impl WeaponState {
    /// Whether `other` reads the same on the instruments: shown once, with their number.
    fn reads_as(&self, other: &WeaponState) -> bool {
        self.name == other.name && self.range == other.range && self.reload == other.reload && self.manual == other.manual && self.second == other.second
    }

    /// Stands for `other` too: loaded when either is, as far along as the one nearer.
    fn join(&mut self, other: WeaponState) {
        self.slots |= other.slots;
        self.count += other.count;
        if other.left < self.left {
            self.left = other.left;
        }
        self.ready |= other.ready;
    }

    /// When the latest of the places it stands for did something, by `times` (each place's time:
    /// the instruments' last shot, or when it came ready).
    pub fn latest(&self, times: &[f64]) -> f64 {
        times.iter().enumerate().filter(|&(s, _)| self.slots & (1 << s) != 0).map(|(_, &t)| t).fold(f64::NEG_INFINITY, f64::max)
    }
}

/// The lip under a modelled cockpit's window, ahead of the eye (eye space, metres): where its
/// own geometry rises highest into the view below the line of sight, across the middle of the
/// view (its moving parts and see-through glass aside). Under it are the instruments.
fn sill(model: &CockpitModel) -> Option<Vec3> {
    model
        .vertices
        .iter()
        .filter(|v| v.part == 0 && model.materials.get(v.material as usize).is_none_or(|m| m.role != ta_render::cockpit::Role::Glass))
        .map(|v| Vec3::from_array(v.pos))
        .filter(|q| q.z < -0.05 && q.y < 0.0 && q.x.abs() < -q.z * 0.3)
        .max_by(|a, b| (a.y / -a.z).total_cmp(&(b.y / -b.z)))
        .map(|q| Vec3::new(0.0, q.y, q.z))
}

/// The top of a modelled cockpit's window over the middle of the view (eye space, metres): where
/// its own geometry first stands above the line of sight, looking up, across as much of the view
/// as a heading tape `tape` wide (a share of the view's width) spans, with a margin for wide
/// screens (its moving parts and see-through glass aside), the lowest of those. Looked for up
/// each of a row of lines across the view, in the model's triangles as the eye sees them: a line
/// that meets the model at the line of sight itself crosses a pillar, not the window, and is passed
/// over (a ship's bridge's pillars, bolted all the way up, put its top at the eye's level).
fn lintel(model: &CockpitModel, tape: f32) -> Option<Vec3> {
    const LINES: usize = 96;
    let reach = tape * 1.8;
    // Its triangles a metre ahead of the eye (x and y over its distance), with their distance.
    let seen: Vec<([glam::Vec2; 3], f32)> = model
        .indices
        .chunks_exact(3)
        .filter_map(|t| {
            let q = [0, 1, 2].map(|k| model.vertices.get(t[k] as usize));
            let [Some(a), Some(b), Some(c)] = q else { return None };
            let shown = |v: &ta_render::cockpit::CockpitVertex| v.part == 0 && model.materials.get(v.material as usize).is_none_or(|m| m.role != ta_render::cockpit::Role::Glass);
            if ![a, b, c].iter().all(|v| shown(v) && v.pos[2] < -0.05) {
                return None;
            }
            let flat = |v: &ta_render::cockpit::CockpitVertex| glam::Vec2::new(v.pos[0], v.pos[1]) / -v.pos[2];
            Some(([flat(a), flat(b), flat(c)], -(a.pos[2] + b.pos[2] + c.pos[2]) / 3.0))
        })
        .collect();
    // Each line: whether it crosses a pillar, and where the model first stands over the line of
    // sight (how far up, and how far off).
    let lines: Vec<(bool, Option<(f32, f32)>)> = (0..=LINES)
        .map(|k| {
            let x = -reach + 2.0 * reach * k as f32 / LINES as f32;
            let mut top: Option<(f32, f32)> = None;
            for (t, depth) in &seen {
                let Some((lo, hi)) = span_at(t, x) else { continue };
                if lo <= 0.0 && hi >= 0.0 {
                    return (true, None);
                }
                if lo > 0.0 && top.is_none_or(|t| lo < t.0) {
                    top = Some((lo, *depth));
                }
            }
            (false, top)
        })
        .collect();
    // (Nor the lines just beside a pillar: what is bolted to it stands out past its edges.)
    const BESIDE: usize = 3;
    let clear = |k: usize| !lines[k.saturating_sub(BESIDE)..=(k + BESIDE).min(LINES)].iter().any(|l| l.0);
    let lowest = (0..=LINES).filter(|&k| clear(k)).filter_map(|k| lines[k].1).min_by(|a, b| a.0.total_cmp(&b.0));
    lowest.map(|(up, depth)| Vec3::new(0.0, up * depth, -depth))
}

/// Where a triangle (in the plane a metre ahead) crosses the upright line at `x`: from how low to
/// how high, if it does.
fn span_at(t: &[glam::Vec2; 3], x: f32) -> Option<(f32, f32)> {
    let mut range: Option<(f32, f32)> = None;
    let mut take = |y: f32| range = Some(range.map_or((y, y), |(lo, hi)| (lo.min(y), hi.max(y))));
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        if (a.x - x) * (b.x - x) > 0.0 {
            continue;
        }
        if (b.x - a.x).abs() < 1e-9 {
            take(a.y);
            take(b.y);
        } else {
            take(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x));
        }
    }
    range
}

/// Where a turret's guns run out ahead, across it (the turret piece's own x): the middle of the
/// pieces under it that reach within [`GUN_TIE`] of the furthest forward, as the model is built,
/// before any script moves, hides or shows them. None without pieces under it that draw.
fn gun_line(model: &ModelDef, turret: usize, bounds: &[Option<PieceBounds>]) -> Option<f32> {
    // Where a piece under the turret sits in the turret's space: at rest, its offsets alone.
    let place = |mut d: usize| {
        let mut at = Vec3::ZERO;
        loop {
            let p = model.pieces.get(d)?;
            at += Vec3::from_array(p.offset.to_f32());
            match p.parent {
                Some(q) if q == turret => return Some(at),
                Some(q) => d = q,
                None => return None,
            }
        }
    };
    // Each piece's front, and its middle across.
    let pieces: Vec<(f32, f32)> = (0..model.pieces.len())
        .filter_map(|d| {
            let b = bounds.get(d).copied().flatten()?;
            let at = place(d)?;
            Some((at.z + b.max.z, at.x + (b.min.x + b.max.x) * 0.5))
        })
        .collect();
    let front = pieces.iter().map(|p| p.0).reduce(f32::max)?;
    let ahead: Vec<f32> = pieces.iter().filter(|p| p.0 >= front - GUN_TIE).map(|p| p.1).collect();
    Some(ahead.iter().sum::<f32>() / ahead.len() as f32)
}

/// The vertical field of view (radians) a cockpit's kind is seen with in a picture `viewport`
/// pixels: its own ([`Cockpit::fov`]) at 16:9 and wider; a narrower picture (4:3, 5:4, the Steam
/// Deck's 16:10) sees as far across as at 16:9, and further up and down, so that the instruments
/// at the cockpit's sides stay in view (as far as 100 degrees up and down).
fn view_fov(cockpit: Cockpit, viewport: Vec2) -> f32 {
    const WIDE: f32 = 16.0 / 9.0;
    let fov = cockpit.fov().to_radians();
    let aspect = viewport.x / viewport.y;
    if !(aspect.is_finite() && aspect > 0.0) || aspect >= WIDE {
        return fov;
    }
    (2.0 * ((fov * 0.5).tan() * WIDE / aspect).atan()).min(100f32.to_radians())
}

/// How far a camera at `eye` must rise to see `target` over the ground between them (`ground`:
/// how high it must clear at a place): none when the line between them clears it.
fn chase_clearance(target: Vec3, eye: Vec3, ground: impl Fn(f32, f32) -> f32) -> f32 {
    const SAMPLES: usize = 12;
    (1..=SAMPLES)
        .map(|k| {
            let t = k as f32 / SAMPLES as f32;
            let p = target.lerp(eye, t);
            // (Raised by `lift`, the line is `t` of it higher there.)
            ((ground(p.x, p.z) - p.y) / t).max(0.0)
        })
        .fold(0.0, f32::max)
}

/// Sets `cam` to look from `eye` along `forward` with a vertical field of view and a roll.
pub fn aim_camera(cam: &mut Camera, eye: Vec3, forward: Vec3, fov: f32, roll: f32) {
    /// The focus sits this close in front of the eye (its distance sets the near plane).
    const REACH: f32 = 16.0;
    let f = forward.normalize_or(Vec3::NEG_Z);
    cam.mode = CameraMode::Perspective;
    cam.fov_y = fov;
    cam.pitch = (-f.y).clamp(-1.0, 1.0).asin();
    cam.yaw = f.x.atan2(-f.z);
    cam.zoom = cam.viewport.y / (2.0 * (fov * 0.5).tan() * REACH);
    cam.focus = eye + f * REACH;
    cam.roll = roll;
    cam.lift = 0.0;
}

pub(crate) fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// An angle brought into -π..π.
fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// A body's attitude from its matrix (z forward, y up, x to its left): the nose's pitch, up
/// positive, and the roll, the right side down positive (radians).
pub(crate) fn attitude_of(body: &Mat4) -> (f32, f32) {
    let fwd = body.transform_vector3(Vec3::Z).normalize_or(Vec3::Z);
    let up = body.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
    let right = fwd.cross(Vec3::Y).normalize_or(Vec3::NEG_X);
    (fwd.y.clamp(-1.0, 1.0).asin(), up.dot(right).atan2(up.y))
}

/// Where a piece points across its body, as seen from above (radians, to the right of the
/// body's heading positive): a turret's azimuth.
pub(crate) fn turret_azimuth(body: &Mat4, piece: &Mat4) -> f32 {
    let (f, b) = (piece.transform_vector3(Vec3::Z), body.transform_vector3(Vec3::Z));
    // (A larger heading is to the left.)
    wrap(b.x.atan2(b.z) - f.x.atan2(f.z))
}

/// Between two directions, `t` of the way round.
fn slerp_dir(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let q = glam::Quat::from_rotation_arc(a.normalize_or(Vec3::Z), b.normalize_or(Vec3::Z));
    glam::Quat::IDENTITY.slerp(q, t) * a
}

/// How high over `at` the line from `eye` along `way` passes it, at its nearest across the ground
/// (looking steeply up or down, the eye's own height).
fn height_over(eye: Vec3, way: Vec3, at: Vec3) -> f32 {
    let flat = way.x * way.x + way.z * way.z;
    let along = if flat > 0.05 { ((at.x - eye.x) * way.x + (at.z - eye.z) * way.z) / flat } else { 0.0 };
    eye.y + way.y * along - at.y
}

/// What a driven unit's second trigger sends: `was` held as the last input went, `pressed` and
/// `released` since, and `held` now. A press goes as held at least once, however short, and is let
/// go with the input after; gone without being let go (the window left), it is off, which fires
/// nothing that charged.
fn alt_trigger(was: bool, pressed: bool, released: bool, held: bool) -> ta_sim::AltTrigger {
    use ta_sim::AltTrigger::{Held, Off, Released};
    if released && (was || !pressed) {
        Released
    } else if held || pressed {
        Held
    } else {
        Off
    }
}

/// The second trigger's key as the view reads it, frame by frame ([`alt_trigger`] says what goes
/// to the battle from it): pressed, and let go, since the last input went, and held as the last
/// frame went.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AltKey {
    pending: bool,
    released: bool,
    down: bool,
}

impl AltKey {
    /// This frame's reading: `pressed` since the last, `held` now. Let go: it was held as the last
    /// frame went, or pressed since, and is no longer.
    fn read(&mut self, pressed: bool, held: bool) {
        self.pending |= pressed;
        self.released |= (self.down || pressed) && !held;
        self.down = held;
    }

    /// An input gone, the trigger `sent` so: pressed and let go since the last, it went as held,
    /// and is let go with the next.
    fn went(&mut self, sent: ta_sim::AltTrigger) {
        self.released &= self.pending && sent.down();
        self.pending = false;
    }

    /// Nothing held, pressed or let go: the unit let go, or the keys lost with the window. (Read
    /// on, a key the system let go of in another program would seem let go by the player.)
    fn forget(&mut self) {
        *self = AltKey::default();
    }
}

/// The most lines of a unit's model drawn beside the sight ([`Perspective::load_wireframe`]).
const WIREFRAME_MOST: usize = 1200;

/// Whether a driven unit's `input` goes to the battle at `tick`, the last having gone as `sent`:
/// when it differs, and once a second while it does not (the battle lets go of a unit it hears
/// nothing from for [`ta_sim::DIRECT_CONTROL_TICKS`]).
fn send_input(sent: Option<(ta_sim::DirectInput, u64)>, input: ta_sim::DirectInput, tick: u64) -> bool {
    sent.is_none_or(|(last, at)| last != input || tick.saturating_sub(at) >= ta_sim::DIRECT_CONTROL_TICKS / 3)
}

/// `TA_PERSPECTIVE_CONTROL=take|drive|back|left|right|fire|alt` (several, comma-separated): for
/// captures, the view takes control of its unit as it goes in (`take`; the rest take it too),
/// its keys held: W (`drive`), S (`back`), A (`left`), D (`right`), its trigger (`fire`), its
/// second trigger (`alt`). Read once.
#[derive(Clone, Copy, Default)]
struct CaptureControl {
    take: bool,
    drive: bool,
    back: bool,
    left: bool,
    right: bool,
    fire: bool,
    alt: bool,
}

fn capture_control() -> CaptureControl {
    static ASKED: OnceLock<CaptureControl> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let words = std::env::var("TA_PERSPECTIVE_CONTROL").unwrap_or_default().to_ascii_lowercase();
        let has = |word: &str| words.split(',').any(|w| w.trim() == word);
        let (drive, back, left, right, fire, alt) = (has("drive"), has("back"), has("left"), has("right"), has("fire"), has("alt"));
        CaptureControl { take: has("take") || drive || back || left || right || fire || alt, drive, back, left, right, fire, alt }
    })
}

/// `TA_PERSPECTIVE_SWEEP=<degrees a second>`: for captures, the view turns round to the right
/// that fast (left, negative), as a mouse moved steadily would turn it. Read once.
fn capture_sweep() -> f32 {
    static ASKED: OnceLock<f32> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("TA_PERSPECTIVE_SWEEP").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0))
}

/// What the player's hands ask of a driven unit (before it goes to the battle as its
/// `DirectInput`): its throttle (hundredths of its top speed, astern negative), a turn by hand,
/// the course it comes round to (radians, the battle's headings: left larger), and whether it goes
/// astern.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drive {
    throttle: i8,
    turn: i8,
    course: Option<f32>,
    astern: bool,
}

/// How a driven unit goes for `way` pushed (x to the right, y ahead, each -1..1: the keys, or a
/// pad's stick part way) with the view looking along `look` (radians, left larger):
/// - where the player looks (the default): the way pushed, turned by the look, is where it goes.
///   Within a right angle of the look it goes ahead, its course that way; further round it goes
///   astern, facing back up its way (S backs away from what it looks at, still facing it), and
///   `astern` was so before, a stick swept round the side of the view turns from one to the other
///   `slack` past the right angle (a key, none). The throttle is as hard as the way is pushed.
///   Left alone, a unit that `faces_look` (a walker, a gun that cannot turn) comes round to the
///   look, standing; the rest stand as they are.
/// - a tank's controls: the throttle along the hull, and the turn by hand (the stick pushed past
///   halfway to a side).
fn drive(way: Vec2, look: f32, driving: ta_config::Driving, faces_look: bool, astern: bool, slack: f32) -> Drive {
    let push = way.length().min(1.0);
    let hundredths = |share: f32| (share.clamp(-1.0, 1.0) * ta_sim::DirectInput::FULL as f32).round() as i8;
    if driving == ta_config::Driving::Tank {
        let turn = if way.x > 0.5 { 1 } else if way.x < -0.5 { -1 } else { 0 };
        return Drive { throttle: hundredths(way.y), turn, course: None, astern: way.y < 0.0 };
    }
    if push <= 0.0 {
        return Drive { throttle: 0, turn: 0, course: faces_look.then_some(look), astern: false };
    }
    // (The way pushed off the look: to the right negative, as the battle's headings go.)
    let off = (-way.x).atan2(way.y);
    let side = std::f32::consts::FRAC_PI_2 + if astern { -slack } else { slack };
    let astern = off.abs() > side;
    let course = if astern { wrap(look + off + std::f32::consts::PI) } else { wrap(look + off) };
    Drive { throttle: hundredths(if astern { -push } else { push }), turn: 0, course: Some(course), astern }
}

/// The whole lines the wheel has turned this frame (positive in), `turned` of them since the
/// last (a mouse's notch is one; a touchpad's and a pad's triggers' come in fractions), the rest
/// kept in `kept` for the next: one way and then the other, what was kept goes.
fn wheel_steps(kept: &mut f32, turned: f32) -> i32 {
    if turned != 0.0 && turned.signum() != kept.signum() {
        *kept = 0.0;
    }
    *kept += turned;
    let steps = kept.trunc();
    *kept -= steps;
    steps as i32
}

/// A look's pitch `from`, turned to `to`, held to `lo..hi`: out of it (let go of a unit driven
/// with the sight further up or down than the seat sees), back into it by `back` at most, and
/// turned no further out meanwhile (clamped, it jumped there in a frame).
fn ease_into(from: f32, to: f32, lo: f32, hi: f32, back: f32) -> f32 {
    if to > hi {
        (to.min(from) - back).max(hi)
    } else if to < lo {
        (to.max(from) + back).min(lo)
    } else {
        to
    }
}

/// The way a view `yaw` round from north and `pitch` up from the level looks.
fn aim_direction(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(sy * cp, sp, cy * cp)
}

/// Whether the D-gun's ready beep is due: it could not fire as last seen (`was`), and now can
/// (`ready`), its last beep `since` seconds ago. (Not on taking control, nor more than once in two
/// seconds: energy coming and going about a shot's cost would beep on and on.)
fn ready_due(was: Option<bool>, ready: Option<bool>, since: f64) -> bool {
    const BEEPS_APART: f64 = 2.0;
    was == Some(false) && ready == Some(true) && since >= BEEPS_APART
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line across the glass shows for as long as it was said for, its fading out within that; said
    /// again, it begins again.
    #[test]
    fn a_line_on_the_glass_shows_for_its_own_time() {
        let mut hud = HudState::default();
        hud.say_for("LINK", 10.6, 1.2, false);
        let shown = |hud: &HudState, k: usize, now: f64| hud.messages[k].shown(now);
        assert_eq!((shown(&hud, 0, 10.5), shown(&hud, 0, 10.7), shown(&hud, 0, 11.3)), (0.0, 1.0, 1.0), "up at its time, and whole");
        assert!((0.3..0.7).contains(&shown(&hud, 0, 11.6)) && shown(&hud, 0, 11.8) < 0.01, "gone 1.2 s after it came up");
        hud.say("HULL", 20.0, true);
        assert_eq!((shown(&hud, 1, 22.1), shown(&hud, 1, 23.0)), (1.0, 0.0), "three seconds, the last 0.8 of them fading");
        hud.say("HULL", 22.0, true);
        assert_eq!((hud.messages.len(), shown(&hud, 1, 23.0)), (2, 1.0));
    }

    /// Two guns alike are one row, "x2", on one trigger; on two (the Millennium's), a row each.
    #[test]
    fn guns_alike_share_a_row_only_on_one_trigger() {
        let gun = |slot: usize, second| WeaponState { slot, slots: 1 << slot, count: 1, name: "Heavy Cannon".into(), left: 0.0, ready: true, range: 900.0, reload: 3.0, manual: false, second };
        assert!(gun(0, false).reads_as(&gun(1, false)));
        assert!(!gun(0, false).reads_as(&gun(1, true)));
    }

    /// The D-gun beeps as it comes ready, not as control is taken, nor over and over.
    #[test]
    fn the_d_gun_beeps_as_it_comes_ready() {
        assert!(ready_due(Some(false), Some(true), 10.0), "cooled down, or the energy back");
        assert!(!ready_due(None, Some(true), 10.0), "not on taking control");
        assert!(!ready_due(Some(true), Some(true), 10.0), "once");
        assert!(!ready_due(Some(false), Some(false), 10.0));
        assert!(!ready_due(Some(false), Some(true), 1.0), "not twice in two seconds");
        assert!(!ready_due(Some(false), None, 10.0), "no D-gun");
    }

    /// A driven unit's input goes to the battle as it changes, and once a second while it does not:
    /// not every tick (a command a tick swelled the battle's record, which saved games are made
    /// from), and never so seldom that the battle lets the unit go.
    #[test]
    fn driving_sends_input_as_it_changes_and_once_a_second() {
        let still = ta_sim::DirectInput { throttle: 0, turn: 0, course: None, heading: 100, pitch: 0, fire: false, alt: ta_sim::AltTrigger::Off, eye: None };
        assert!(send_input(None, still, 7), "the first goes at once");
        let keep = ta_sim::DIRECT_CONTROL_TICKS / 3;
        let sent = Some((still, 10));
        assert!(!send_input(sent, still, 11), "unchanged: not again the next tick");
        assert!(!send_input(sent, still, 10 + keep - 1));
        assert!(send_input(sent, still, 10 + keep), "unchanged: once a second");
        assert!(keep * 2 < ta_sim::DIRECT_CONTROL_TICKS, "with room to spare before the battle lets the unit go");
        for changed in [
            ta_sim::DirectInput { throttle: 100, ..still },
            ta_sim::DirectInput { turn: -1, ..still },
            ta_sim::DirectInput { course: Some(100), ..still },
            ta_sim::DirectInput { heading: 101, ..still },
            ta_sim::DirectInput { pitch: -5, ..still },
            ta_sim::DirectInput { fire: true, ..still },
            ta_sim::DirectInput { alt: ta_sim::AltTrigger::Held, ..still },
        ] {
            assert!(send_input(sent, changed, 11), "{changed:?} goes at once");
        }
    }

    /// The sight's line passes the unit as high as it lies there, from the seat or from far behind.
    #[test]
    fn the_sights_line_is_told_by_its_height_over_the_unit() {
        let at = Vec3::new(100.0, 10.0, 100.0);
        assert_eq!(height_over(Vec3::new(100.0, 40.0, 100.0), Vec3::new(0.0, -0.1, 1.0).normalize(), at), 30.0);
        let behind = height_over(Vec3::new(100.0, 90.0, 0.0), Vec3::new(0.0, -0.5, 1.0).normalize(), at);
        assert!((behind - 30.0).abs() < 1e-3, "{behind}");
        assert_eq!(height_over(Vec3::new(90.0, 40.0, 90.0), Vec3::NEG_Y, at), 30.0);
    }

    /// The second trigger: held while it is, let go once, and a click too short for an input of its
    /// own goes as held and then let go. Lost with the window, it is off, not let go: a charged
    /// D-gun does not go off as the player turns to another window.
    #[test]
    fn the_second_trigger_tells_being_let_go_from_being_lost() {
        use ta_sim::AltTrigger::{Held, Off, Released};
        assert_eq!(alt_trigger(false, false, false, false), Off);
        assert_eq!(alt_trigger(false, true, false, true), Held, "pressed");
        assert_eq!(alt_trigger(true, false, false, true), Held, "held on");
        assert_eq!(alt_trigger(true, false, true, false), Released, "let go");
        assert_eq!(alt_trigger(false, false, false, false), Off, "and done");
        assert_eq!(alt_trigger(true, false, false, false), Off, "lost with the window");
        assert_eq!(alt_trigger(false, true, true, false), Held, "a click between two inputs: held first");
        assert_eq!(alt_trigger(true, false, true, false), Released, "then let go");
        assert_eq!(alt_trigger(true, true, true, true), Released, "let go and pressed again at once: let go first");
    }

    /// The second trigger's key frame by frame, as `control` sends it: let go by the player, it is
    /// let go once; a click between two inputs goes as held, then let go. Held as the window loses
    /// the keys, the system lets go of it, not the player: forgotten (`Perspective::window_left`),
    /// it goes as off, and a charged D-gun is given up, not fired.
    #[test]
    fn a_trigger_lost_with_the_window_is_not_let_go() {
        use ta_sim::AltTrigger::{Held, Off, Released};
        // (What the next input says, the last having gone `was`, the key `held` now.)
        let send = |key: &mut AltKey, was: ta_sim::AltTrigger, held: bool| {
            let alt = alt_trigger(was.down(), key.pending, key.released, held);
            key.went(alt);
            alt
        };
        let mut key = AltKey::default();
        key.read(true, true);
        assert_eq!(send(&mut key, Off, true), Held, "pressed");
        key.read(false, true);
        assert_eq!(send(&mut key, Held, true), Held, "held on");
        key.read(false, false);
        assert_eq!(send(&mut key, Held, false), Released, "let go");
        key.read(false, false);
        assert_eq!(send(&mut key, Released, false), Off, "and done");
        key.read(true, false);
        assert_eq!(send(&mut key, Off, false), Held, "a click between two inputs: held first");
        key.read(false, false);
        assert_eq!(send(&mut key, Held, false), Released, "then let go");
        key.read(true, true);
        assert_eq!(send(&mut key, Off, true), Held);
        // (The window left: the system lets go of every key. Read on, that seemed a letting go.)
        let mut read_on = key;
        read_on.read(false, false);
        assert_eq!(alt_trigger(true, read_on.pending, read_on.released, false), Released, "what forgetting it prevents");
        key.forget();
        key.read(false, false);
        assert_eq!(send(&mut key, Held, false), Off, "given up, not fired");
    }

    #[test]
    fn a_narrower_picture_sees_as_far_across_as_a_wide_one() {
        let across = |fov: f32, aspect: f32| 2.0 * ((fov * 0.5).tan() * aspect).atan();
        let wide = view_fov(Cockpit::Vehicle, Vec2::new(1920.0, 1080.0));
        assert_eq!(wide, Cockpit::Vehicle.fov().to_radians());
        // Wider still: the kind's own, seeing further across.
        assert_eq!(view_fov(Cockpit::Vehicle, Vec2::new(2560.0, 1080.0)), wide);
        // 4:3 and 16:10: as far across as 16:9, further up and down.
        for (w, h) in [(1024.0, 768.0), (1280.0, 800.0)] {
            let fov = view_fov(Cockpit::Vehicle, Vec2::new(w, h));
            assert!(fov > wide && (across(fov, w / h) - across(wide, 16.0 / 9.0)).abs() < 1e-4, "{w}x{h}");
        }
        // A tall window, at most 100 degrees; a window of no size, the kind's own.
        assert_eq!(view_fov(Cockpit::Vehicle, Vec2::new(400.0, 1600.0)), 100f32.to_radians());
        assert_eq!(view_fov(Cockpit::Vehicle, Vec2::ZERO), wide);
    }

    #[test]
    fn a_pitch_out_of_reach_eases_back_and_goes_no_further() {
        // Within reach: as turned.
        assert_eq!(ease_into(0.2, 0.3, -0.95, 0.7, 0.05), 0.3);
        // Let go looking up at 1.5: back towards 0.7 a step at a time, not at once.
        assert!((ease_into(1.5, 1.5, -0.95, 0.7, 0.05) - 1.45).abs() < 1e-6);
        // Turned further up meanwhile: no further; turned down: as far as that.
        assert!((ease_into(1.45, 1.6, -0.95, 0.7, 0.05) - 1.4).abs() < 1e-6);
        assert!((ease_into(1.45, 1.0, -0.95, 0.7, 0.05) - 0.95).abs() < 1e-6);
        // Never past the edge of the reach coming back.
        assert_eq!(ease_into(0.72, 0.72, -0.95, 0.7, 0.05), 0.7);
        assert_eq!(ease_into(-1.0, -1.0, -0.95, 0.7, 0.5), -0.95);
    }

    #[test]
    fn the_view_from_behind_rises_to_see_over_a_ridge() {
        let target = Vec3::new(0.0, 10.0, 0.0);
        let eye = Vec3::new(0.0, 40.0, -100.0);
        // Flat ground under the line: no rise.
        assert_eq!(chase_clearance(target, eye, |_, _| 0.0), 0.0);
        // A ridge 60 high halfway: the line there is at 25; raised by 70, at 60.
        let ridge = |_: f32, z: f32| if (-55.0..=-45.0).contains(&z) { 60.0 } else { 0.0 };
        let lift = chase_clearance(target, eye, ridge);
        assert!((lift - 70.0).abs() < 1e-3, "{lift}");
        let raised = eye + Vec3::Y * lift;
        assert!(chase_clearance(target, raised, ridge) < 1e-3);
        // A submarine 100 under a sea at 0, its sea bed at -200, the camera behind it over the
        // water: seen through the water, no rise (the sea's surface taken for ground lifted it
        // over a thousand units).
        let (sub, over) = (Vec3::new(0.0, -100.0, 0.0), Vec3::new(0.0, 6.0, -100.0));
        assert_eq!(chase_clearance(sub, over, |_, _| -200.0 + 4.0), 0.0);
        assert!(chase_clearance(sub, over, |_, _| 0.0 + 4.0) > 1000.0);
    }

    #[test]
    fn every_modelled_cockpits_window_top_stands_well_above_the_eye() {
        // (A pillar's bolts read as the top of a bridge's window put it at the eye's level.)
        for k in [Cockpit::Vehicle, Cockpit::Walker, Cockpit::Titan, Cockpit::Commander, Cockpit::Bridge, Cockpit::Canopy, Cockpit::Gunship, Cockpit::Emplacement] {
            let Some(m) = k.model() else { continue };
            let up = lintel(&m, k.tape_width()).map(|q| (q.y / -q.z).atan().to_degrees());
            assert!(up.is_some_and(|a| (8.0..k.fov() * 0.5).contains(&a)), "{k:?}: {up:?}");
        }
    }

    #[test]
    fn the_wheel_steps_the_sight_a_whole_line_at_a_time() {
        let mut kept = 0.0;
        // A mouse's notch: a step at once.
        assert_eq!(wheel_steps(&mut kept, 1.0), 1);
        assert_eq!(wheel_steps(&mut kept, 0.0), 0);
        // A touchpad's fractions add up to steps, not a step each (they went all the way in at
        // once).
        let steps: i32 = (0..10).map(|_| wheel_steps(&mut kept, 0.25)).sum();
        assert_eq!(steps, 2);
        // Turned back, what was kept goes.
        assert_eq!(wheel_steps(&mut kept, -0.5), 0);
        assert_eq!(wheel_steps(&mut kept, -0.5), -1);
    }

    /// Driven where the player looks, a unit goes the way pushed turned by the look: W along the
    /// look, A and D square to either side of it (left a larger heading), W and A between; S, and
    /// S with A or D, astern, facing back up its way (its front to the look, or across it); as
    /// hard as it is pushed. Left alone, a walker comes round to the look, a tank stands as it is.
    #[test]
    fn driven_where_you_look_the_keys_go_round_with_the_look() {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        let look = 0.7;
        let go = |x: f32, y: f32| drive(Vec2::new(x, y), look, ta_config::Driving::WhereYouLook, false, false, 0.0);
        let near = |a: Option<f32>, b: f32| a.is_some_and(|a| wrap(a - b).abs() < 1e-5);
        let w = go(0.0, 1.0);
        assert!(near(w.course, look) && w.throttle == 100 && !w.astern && w.turn == 0, "{w:?}");
        assert!(near(go(-1.0, 0.0).course, look + FRAC_PI_2) && go(-1.0, 0.0).throttle == 100, "A: square to the left, ahead");
        assert!(near(go(1.0, 0.0).course, look - FRAC_PI_2) && !go(1.0, 0.0).astern, "D: square to the right, ahead");
        assert!(near(go(-1.0, 1.0).course, look + FRAC_PI_4) && go(-1.0, 1.0).throttle == 100, "W and A: between, no faster");
        let s = go(0.0, -1.0);
        assert!(near(s.course, look) && s.throttle == -100 && s.astern, "S: astern, still facing the look: {s:?}");
        let sa = go(-1.0, -1.0);
        assert!(near(sa.course, look - FRAC_PI_4) && sa.throttle == -100, "S and A: astern to the left behind, facing right ahead: {sa:?}");
        assert!(near(go(0.0, 1.0).course.map(|c| c - look), 0.0) && near(go(0.0, -1.0).course.map(|c| c + PI - look), PI));
        // A pad's stick part way: a share of the throttle.
        assert_eq!(go(0.0, 0.5).throttle, 50);
        assert_eq!(go(0.0, -0.25).throttle, -25);
        // Left alone: a walker comes round to the look; a tank stands as it is.
        let walker = drive(Vec2::ZERO, look, ta_config::Driving::WhereYouLook, true, true, 0.0);
        assert!(near(walker.course, look) && walker.throttle == 0 && !walker.astern, "{walker:?}");
        let tank = drive(Vec2::ZERO, look, ta_config::Driving::WhereYouLook, false, false, 0.0);
        assert_eq!(tank, Drive { throttle: 0, turn: 0, course: None, astern: false });
    }

    /// A pad's stick swept round the side of the view turns the unit from ahead to astern only a
    /// little past the right angle, and back only a little short of it: it does not swing its
    /// hull round with every wobble there. Keys have no slack: A after S goes ahead to the left.
    #[test]
    fn a_stick_swept_round_the_side_turns_astern_with_slack() {
        let at = |degrees: f32| {
            let a = degrees.to_radians();
            Vec2::new(-a.sin(), a.cos())
        };
        let go = |way: Vec2, astern: bool, slack: f32| drive(way, 0.0, ta_config::Driving::WhereYouLook, false, astern, slack);
        assert!(!go(at(100.0), false, ASTERN_SLACK).astern, "ahead: still ahead a little past the side");
        assert!(go(at(110.0), false, ASTERN_SLACK).astern, "further round, astern");
        assert!(go(at(80.0), true, ASTERN_SLACK).astern, "astern: still astern a little short of the side");
        assert!(!go(at(70.0), true, ASTERN_SLACK).astern, "further back round, ahead");
        assert!(!go(Vec2::new(-1.0, 0.0), true, 0.0).astern, "A after S: ahead to the left");
    }

    /// With a tank's controls, W and S drive along the hull and A and D turn it (a stick past
    /// halfway to a side); nothing comes round to the look.
    #[test]
    fn a_tanks_controls_drive_along_the_hull_and_turn_it() {
        let go = |x: f32, y: f32| drive(Vec2::new(x, y), 1.2, ta_config::Driving::Tank, true, false, 0.0);
        assert_eq!(go(0.0, 1.0), Drive { throttle: 100, turn: 0, course: None, astern: false });
        assert_eq!(go(1.0, 0.0), Drive { throttle: 0, turn: 1, course: None, astern: false });
        assert_eq!(go(-1.0, -1.0), Drive { throttle: -100, turn: -1, course: None, astern: true });
        assert_eq!(go(-0.4, 0.3).turn, 0, "a stick short of halfway to a side does not turn it");
        assert_eq!(go(0.0, 0.0).course, None, "left alone, it stands as it is (a walker too)");
    }

    /// The nearest point of the triangle `a`, `b`, `c` to `p` (Ericson's regions).
    fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
        let (ab, ac, ap) = (b - a, c - a, p - a);
        let (d1, d2) = (ab.dot(ap), ac.dot(ap));
        if d1 <= 0.0 && d2 <= 0.0 {
            return a;
        }
        let bp = p - b;
        let (d3, d4) = (ab.dot(bp), ac.dot(bp));
        if d3 >= 0.0 && d4 <= d3 {
            return b;
        }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            return a + ab * (d1 / (d1 - d3));
        }
        let cp = p - c;
        let (d5, d6) = (ab.dot(cp), ac.dot(cp));
        if d6 >= 0.0 && d5 <= d6 {
            return c;
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            return a + ac * (d2 / (d2 - d6));
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
        }
        let denom = 1.0 / (va + vb + vc);
        a + ab * (vb * denom) + ac * (vc * denom)
    }

    #[test]
    fn the_tanks_tillers_clear_the_console_however_they_lean() {
        // The shipped tank cockpit: its tillers turned as far forward (full speed) and back
        // (turning hard, reversing) as the game leans them, measured against everything else in
        // it but the windows' glass. (Their grips touched the console upright and went into it
        // leaning forward: they flickered where the two met. The boot at each one's pivot sits
        // on the floor, as built.)
        let bytes = ta_render::cockpit_models().iter().find(|(name, _)| *name == "vehicle").map(|(_, b)| *b).expect("the tank cockpit");
        let model = ta_render::cockpit::CockpitModel::from_glb(bytes).expect("it reads");
        let position = |i: u32| Vec3::from(model.vertices[i as usize].pos);
        let still: Vec<[Vec3; 3]> = model
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let v = &model.vertices[t[0] as usize];
                v.part == 0 && model.materials.get(v.material as usize).is_none_or(|m| m.role != ta_render::cockpit::Role::Glass)
            })
            .map(|t| [position(t[0]), position(t[1]), position(t[2])])
            .collect();
        for name in ["lever_l", "lever_r"] {
            let part = model.part(name).expect("the tillers") as u32;
            let rest = model.parts[part as usize].1;
            // (Above the boot: more than 15 cm up from the pivot.)
            let lever: Vec<Vec3> = model.vertices.iter().filter(|v| v.part == part).map(|v| Vec3::from(v.pos)).filter(|p| p.length() > 0.15).collect();
            assert!(lever.len() > 50, "{name}: {} vertices", lever.len());
            for angle in [-TILLER_DRIVE, -TILLER_DRIVE * 0.5, 0.0, TILLER_TURN, TILLER_TURN + TILLER_DRIVE * 0.2] {
                let m = rest * Mat4::from_rotation_x(angle);
                let points: Vec<Vec3> = lever.iter().map(|&p| m.transform_point3(p)).collect();
                let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let near: Vec<&[Vec3; 3]> = still
                    .iter()
                    .filter(|t| t.iter().fold(Vec3::splat(f32::MAX), |m, v| m.min(*v)).cmple(hi + 0.05).all() && t.iter().fold(Vec3::splat(f32::MIN), |m, v| m.max(*v)).cmpge(lo - 0.05).all())
                    .collect();
                let gap = points.iter().map(|&p| near.iter().map(|t| p.distance(closest_on_triangle(p, t[0], t[1], t[2]))).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
                assert!(gap > 0.015, "{name} at {:.1} degrees: {:.1} mm from the cockpit", angle.to_degrees(), gap * 1000.0);
            }
        }
    }

    #[test]
    fn the_camera_looks_from_the_eye_along_the_view() {
        let mut cam = Camera::new(Vec2::new(1600.0, 900.0));
        for f in [Vec3::new(1.0, -0.2, 0.3), Vec3::new(-0.2, 0.4, -1.0), Vec3::new(0.0, -1.0, 0.01)] {
            let eye = Vec3::new(500.0, 80.0, 700.0);
            aim_camera(&mut cam, eye, f, 1.1, 0.0);
            assert!(cam.eye().distance(eye) < 0.01, "{f}: eye {}", cam.eye());
            let (o, d) = cam.screen_ray(cam.viewport * 0.5);
            assert!(d.dot(f.normalize()) > 0.9999, "{f}: centre ray {d}");
            assert!(o.distance(eye) < 2.0);
        }
    }

    #[test]
    fn a_roll_turns_the_picture() {
        let mut cam = Camera::new(Vec2::new(1000.0, 1000.0));
        aim_camera(&mut cam, Vec3::ZERO, Vec3::Z, 1.0, 0.3);
        // A point to the right of the view goes up the screen as the picture turns
        // anticlockwise.
        let p = cam.view_proj() * glam::Vec4::new(-10.0, 0.0, 100.0, 1.0);
        assert!(p.y / p.w > 0.01, "{p}");
    }

    #[test]
    fn the_sill_is_the_lip_under_the_window() {
        use ta_render::cockpit::{CockpitMaterial, CockpitVertex, Role};
        let v = |pos: [f32; 3], material: u32, part: u32| CockpitVertex { pos, material, part, ..Default::default() };
        let material = CockpitMaterial::plain;
        let model = CockpitModel {
            vertices: vec![
                // The dashboard, lower in the view; the lip under the window, rising highest.
                v([0.0, -0.3, -0.6], 0, 0),
                v([0.05, -0.1, -0.8], 0, 0),
                // Not it: glass (seen through), a lever (a moving part), a pillar off to the
                // side, the roof above the line of sight.
                v([0.0, -0.02, -0.5], 1, 0),
                v([0.0, -0.01, -0.4], 0, 1),
                v([0.6, -0.05, -0.5], 0, 0),
                v([0.0, 0.2, -0.5], 0, 0),
            ],
            materials: vec![material(Role::Surface), material(Role::Glass)],
            ..Default::default()
        };
        assert_eq!(sill(&model), Some(Vec3::new(0.0, -0.1, -0.8)));
        assert_eq!(sill(&CockpitModel::default()), None);
    }

    #[test]
    fn the_lintel_is_the_top_of_the_window() {
        use ta_render::cockpit::{CockpitMaterial, CockpitVertex, Role};
        let material = CockpitMaterial::plain;
        // Quads at a depth of 0.6, from (x0, y0) to (x1, y1), of a material and a part.
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut quad = |x0: f32, y0: f32, x1: f32, y1: f32, material: u32, part: u32| {
            let base = vertices.len() as u32;
            for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                vertices.push(CockpitVertex { pos: [x, y, -0.6], material, part, ..Default::default() });
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        };
        // The roof over the middle, the frame coming lower towards the side, still over the
        // heading tape's span; the dashboard below.
        quad(-0.5, 0.3, 0.5, 0.6, 0, 0);
        quad(0.25, 0.2, 0.32, 0.3, 0, 0);
        quad(-0.5, -0.6, 0.5, -0.2, 0, 0);
        // Not it: the glass, a moving part, a pillar standing across the line of sight beside the
        // middle, bolted all the way up.
        quad(-0.5, -0.2, 0.5, 0.3, 1, 0);
        quad(-0.05, 0.05, 0.05, 0.1, 0, 1);
        quad(-0.4, -0.6, -0.35, 0.6, 0, 0);
        quad(-0.42, 0.01, -0.33, 0.02, 0, 0);
        let model = CockpitModel { vertices, indices, materials: vec![material(Role::Surface), material(Role::Glass)], ..Default::default() };
        let top = lintel(&model, TAPE_WIDTH).expect("a window top");
        assert!((top.y / -top.z - 0.2 / 0.6).abs() < 1e-4 && (top.z + 0.6).abs() < 1e-4, "{top:?}");
        assert_eq!(lintel(&CockpitModel::default(), TAPE_WIDTH), None);
        // The cockpits without a heading screen of their own leave the tape room under their
        // window's top, well inside the view.
        for k in [Cockpit::Canopy, Cockpit::Gunship] {
            let Some(m) = k.model() else { continue };
            assert!(!m.screens.iter().any(|s| s.name == "compass"));
            let up = lintel(&m, k.tape_width()).map(|q| (q.y / -q.z).atan().to_degrees());
            assert!(up.is_some_and(|a| (15.0..k.fov() * 0.5 - 4.0).contains(&a)), "{k:?}: {up:?}");
        }
    }

    #[test]
    fn a_body_reads_its_pitch_and_roll_from_its_matrix() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4;
        assert!(near(attitude_of(&Mat4::IDENTITY), (0.0, 0.0)));
        // The nose up: a turn about x raises z (a body's x is to its left).
        assert!(near(attitude_of(&Mat4::from_rotation_x(-0.3)), (0.3, 0.0)), "{:?}", attitude_of(&Mat4::from_rotation_x(-0.3)));
        assert!(near(attitude_of(&Mat4::from_rotation_x(0.3)), (-0.3, 0.0)));
        // The right side down: the body's up leans to its right, which is -x.
        let banked = attitude_of(&Mat4::from_rotation_z(0.4));
        assert!(banked.0.abs() < 1e-4 && (banked.1 - 0.4).abs() < 1e-4, "{banked:?}");
        // Turning about the vertical changes neither.
        assert!(near(attitude_of(&Mat4::from_rotation_y(1.2)), (0.0, 0.0)));
    }

    #[test]
    fn a_turret_reads_its_azimuth_across_the_hull() {
        let hull = Mat4::from_rotation_y(0.8);
        assert!(turret_azimuth(&hull, &hull).abs() < 1e-5);
        // A larger heading is to the left: the turret turned that way reads negative (right
        // positive), and the other way positive.
        assert!((turret_azimuth(&hull, &(hull * Mat4::from_rotation_y(0.5))) + 0.5).abs() < 1e-4);
        assert!((turret_azimuth(&hull, &(hull * Mat4::from_rotation_y(-0.5))) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn blows_wear_the_sections_that_face_them() {
        let mut front = Armour::default();
        front.hit(0.2, 0.0);
        let i = front.integrity();
        assert!(i[1] < i[4] && i[1] < i[6], "{i:?}");
        let mut right = Armour::default();
        right.hit(0.2, std::f32::consts::FRAC_PI_2);
        let i = right.integrity();
        assert!(i[5] < i[4] && i[3] < i[2] && i[7] < i[6], "{i:?}");
        // The left is the right's mirror.
        let mut left = Armour::default();
        left.hit(0.2, -std::f32::consts::FRAC_PI_2);
        let (l, r) = (left.integrity(), right.integrity());
        assert!((l[4] - r[5]).abs() < 1e-5 && (l[2] - r[3]).abs() < 1e-5 && (l[6] - r[7]).abs() < 1e-5);
    }

    #[test]
    fn the_armours_total_follows_the_hull() {
        let sum = |a: &Armour| a.lost.iter().sum::<f32>();
        let mut a = Armour::worn(0.1);
        assert!((sum(&a) - 0.1).abs() < 1e-6);
        a.hit(0.3, 1.0);
        assert!((sum(&a) - 0.4).abs() < 1e-5);
        // Repaired to 80%: the loss is 0.2 again, spread as it lay.
        a.settle(0.2);
        assert!((sum(&a) - 0.2).abs() < 1e-5);
        a.settle(0.0);
        assert!(a.integrity().iter().all(|&v| v == 1.0));
        // From whole, a loss the hits did not see spreads by the shares.
        a.settle(0.5);
        assert!(a.integrity().iter().all(|&v| (v - 0.5).abs() < 1e-5));
    }

    #[test]
    fn a_point_lies_off_the_heading_to_the_right_or_the_left() {
        let mut u = Unit::new(UnitId { slot: 0, generation: 0 }, 0, 0, ta_sim::FxVec3::from_ints(0, 0, 0));
        u.heading = 0;
        // Facing +z; the unit's right is -x.
        assert!(off_heading(&u, Vec3::new(0.0, 0.0, 9.0)).abs() < 1e-5);
        assert!((off_heading(&u, Vec3::new(-9.0, 0.0, 0.0)) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((off_heading(&u, Vec3::new(9.0, 0.0, 0.0)) + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((off_heading(&u, Vec3::new(0.0, 0.0, -9.0)).abs() - std::f32::consts::PI).abs() < 1e-5);
    }

    #[test]
    fn the_glass_cracks_as_the_hull_falls_and_is_whole_again_mended() {
        let mut hud = HudState::default();
        hud.crack_to(0.8, 7, 1.0);
        assert!(hud.cracks.is_empty());
        // Under half: one crack; under a quarter, another; nearly gone, a third.
        hud.crack_to(0.45, 7, 2.0);
        assert_eq!(hud.cracks.len(), 1);
        hud.crack_to(0.2, 7, 3.0);
        hud.crack_to(0.05, 7, 4.0);
        assert_eq!(hud.cracks.len(), 3);
        // Each came when the hull fell past its mark (it grows from then), and a crack already
        // there stays as it was.
        assert_eq!(hud.cracks.iter().map(|c| c.since).collect::<Vec<_>>(), [2.0, 3.0, 4.0]);
        // The same unit's glass cracks in the same places; another's elsewhere. Each is to a side
        // of the sight in the middle, the first two on opposite sides.
        let mut again = HudState::default();
        again.crack_to(0.05, 7, 9.0);
        let at = |h: &HudState| h.cracks.iter().map(|c| c.at).collect::<Vec<_>>();
        assert_eq!(at(&hud), at(&again));
        let mut other = HudState::default();
        other.crack_to(0.05, 8, 9.0);
        assert_ne!(at(&hud), at(&other));
        for c in &hud.cracks {
            assert!((0.25..0.41).contains(&c.at.x) || (0.59..0.75).contains(&c.at.x), "{:?}", c.at);
        }
        assert!((hud.cracks[0].at.x < 0.5) != (hud.cracks[1].at.x < 0.5));
        // Mended past a mark, the newest goes.
        hud.crack_to(0.3, 7, 5.0);
        assert_eq!(hud.cracks.len(), 1);
    }

    #[test]
    fn needles_settle() {
        let mut n = Needle::default();
        for _ in 0..200 {
            n.step(0.7, 8.0, 0.6, 1.0 / 60.0);
        }
        assert!((n.x - 0.7).abs() < 0.001);
    }

    /// What a piece draws: the corners of its box, if anything.
    type Drawn = Option<([f32; 3], [f32; 3])>;

    /// A model from its pieces (parent, offset, what it draws), and its pieces' bounds.
    fn model(pieces: &[(Option<usize>, [f32; 3], Drawn)]) -> (ModelDef, Vec<Option<PieceBounds>>) {
        let def = ModelDef {
            pieces: pieces
                .iter()
                .enumerate()
                .map(|(i, &(parent, [x, y, z], _))| ta_sim::defs::PieceDef { name: format!("p{i}"), parent, offset: ta_sim::FxVec3::new(Fx::from_f32(x), Fx::from_f32(y), Fx::from_f32(z)), top: Fx::ZERO })
                .collect(),
            ..Default::default()
        };
        let bounds = pieces.iter().map(|p| p.2.map(|(min, max)| PieceBounds { min: Vec3::from_array(min), max: Vec3::from_array(max) })).collect();
        (def, bounds)
    }

    const BARREL: Drawn = Some(([-1.0, -1.0, 0.0], [1.0, 1.0, 18.0]));
    const FLARE: Drawn = Some(([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]));
    const BOX: Drawn = Some(([-8.0, -3.0, -8.0], [8.0, 3.0, 8.0]));

    #[test]
    fn the_eye_sits_between_twin_barrels() {
        // A Bulldog's: twin barrels on a sleeve, their flashes not quite level.
        let (def, bounds) = model(&[
            (None, [0.0, 0.0, 0.0], BOX),
            (Some(0), [0.0, 15.0, 11.0], BOX),
            (Some(1), [0.0, 0.0, 1.0], None),
            (Some(2), [5.5, 2.0, 6.0], BARREL),
            (Some(3), [-0.15, 0.2, 17.8], FLARE),
            (Some(2), [-5.5, 2.0, 6.0], BARREL),
            (Some(5), [0.0, 0.25, 17.25], FLARE),
        ]);
        let x = gun_line(&def, 1, &bounds).unwrap();
        assert!(x.abs() < 0.1, "between the barrels, not over one: {x}");
    }

    #[test]
    fn the_eye_sits_over_a_lone_barrel() {
        let (def, bounds) = model(&[(None, [0.0; 3], BOX), (Some(0), [0.0, 12.0, 4.0], BOX), (Some(1), [3.0, 1.0, 5.0], BARREL), (Some(2), [0.0, 0.0, 18.0], FLARE)]);
        let x = gun_line(&def, 1, &bounds).unwrap();
        assert!((x - 3.0).abs() < 0.01, "over the barrel: {x}");
    }

    #[test]
    fn a_shorter_gun_or_one_off_the_turret_leaves_the_eye_over_the_barrel() {
        let (def, bounds) = model(&[
            (None, [0.0; 3], BOX),
            (Some(0), [0.0, 12.0, 4.0], BOX),
            (Some(1), [3.0, 1.0, 5.0], BARREL),
            // A machine gun beside it, well short of its muzzle.
            (Some(1), [-4.0, 1.0, 0.0], BARREL),
            // On the hull, reaching furthest of all: not the turret's.
            (Some(0), [-6.0, 4.0, 30.0], BARREL),
        ]);
        let x = gun_line(&def, 1, &bounds).unwrap();
        assert!((x - 3.0).abs() < 0.01, "over the main barrel: {x}");
    }

    #[test]
    fn a_turret_with_nothing_under_it_has_no_gun_line() {
        let (def, bounds) = model(&[(None, [0.0; 3], BOX), (Some(0), [0.0, 12.0, 4.0], BOX), (Some(1), [0.0, 1.0, 5.0], None)]);
        assert_eq!(gun_line(&def, 1, &bounds), None);
    }

    /// The installed Bulldog, whose eye hopped between its barrels as they recoiled in turn.
    #[test]
    fn the_bulldogs_eye_sits_between_its_barrels() {
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        if vfs.mount_game_dir(&install.root, "base").is_err() {
            return;
        }
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        let t = types.types.iter().find(|t| t.name.eq_ignore_ascii_case("ARMBULL")).expect("the Bulldog");
        let bytes = vfs.read_opt(&format!("objects3d/{}.3do", t.def.object.to_ascii_lowercase())).expect("its model");
        let bounds = PieceBounds::of(&ta_formats::model3do::Model3do::parse(&bytes).unwrap());
        let turret = t.model.pieces.iter().position(|p| p.name.eq_ignore_ascii_case("turret")).expect("its turret");
        let x = gun_line(&t.model, turret, &bounds).unwrap();
        // (Its barrels stand 5.5 either side of the middle.)
        assert!(x.abs() < 1.0, "between the barrels: {x}");
    }
}
