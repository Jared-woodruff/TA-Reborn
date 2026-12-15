//! What the units that move play as they take off and land, build, raise their shields and once
//! they are built (docs/SUPCOM_UNITS.md), made their scripts' (`scripts/<id>.cob`): Forged
//! Alliance's animations played as keys of the model's pieces, as a weapon's unpacking is
//! ([`super::script::Unpacking`]), so that what they move is where the simulation has it too (the
//! Soul Ripper's back turret on its folded legs, the Fatboy's nano emitters on its open arms, a
//! transport's slots).
//!
//! - **Take-off and landing** ([`crate::motions::Flight`]): TA Reborn's engine calls an
//!   aircraft's `Activate` as it takes off (and as a new one first flies), and its `Deactivate`
//!   once it has set down. Forged Alliance plays the landing as it starts to come down, so the
//!   script watches its height meanwhile: coming down where it hovers (no `StartMoving` since
//!   it last stopped), it plays the landing; rising again, or told to go somewhere, the take-off.
//!   The Cybran's two animations each play from their start (the take-off as it rises, the
//!   landing as it comes down at its rate, 1.5), one interrupted played back from where it is
//!   (Forged Alliance's `SetRate(-1)`); between them, from the end of one to the start of the
//!   other, a short glide (the Soul Ripper's folded take-off and the start of its landing differ by
//!   2°). The UEF's one animation plays forward as they rise and back as they come down.
//! - **Building** (`StartBuilding` to `StopBuilding`): a constructor's `AnimationBuild` (Forged
//!   Alliance's `ConstructionUnit`, at its `AnimationBuildRate`: held at its first frame from its
//!   making, the UEF engineers' arms folded) and a factory that moves' (the Fatboy's bay and arms,
//!   at its script's `PrepareToBuildAnimRate`) open forward from where they are and close back.
//!   Where the animation moves the build effect bones, or what carries them, the build stance
//!   (`INBUILDSTANCE`) waits until it is open: the spray leaves from where it is drawn. A factory
//!   that moves (it builds standing) stays open on its way while a unit waits on it, as Forged
//!   Alliance's bay follows the build, not the way (TA Reborn's engine tells it `StopBuilding` as it
//!   sets off only with nothing on it yet); told to build on its way, it opens once it stops.
//! - **Shields**: a mobile shield's `AnimationOpen` plays forward as its shield comes up (the unit
//!   switched on, `Activate`) and back as it goes down (with no switch: once built).
//! - **Once built**: every unit's `AnimationPermOpen` (Forged Alliance's `Unit`), what a script
//!   holds at its first frame from the unit's making or its build's start and plays on once it is
//!   built (the Continental unfolding, the Dragon Fly's cargo arms, the Monkeylord and the
//!   Megalith crouched while they are built, standing up once done), and what it plays from the
//!   making (the Omen's gun covers, though their bones are an older mesh's: nothing moves), held at
//!   the first frame while the unit is built.
//!
//! What a weapon aims is left to the aim (its turret's turns), as in an unpacking; a piece is
//! played by one state alone, the first that moves it. A channel a clip keeps at one value
//! throughout (the Star Lifter's root, 18.9 px up in every frame), within what [`kept_frames`]
//! leaves out of a line, is left as the model rests: no jump as a clip starts. Buildings play
//! theirs as clips for the eye alone ([`super::work`]).

use ta_formats::anims::Clip;
use ta_formats::cob::{Assembler, Function, op};

use super::anims;
use super::script::{KEPT_MOVE, KEPT_TURN, kept_frames};
use crate::motions::Flight;
use crate::sca::Animation;
use crate::scm::Mesh;
use crate::unit::{Motion, UnitBlueprint};

/// An animation to play: its path, the rate it plays at.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub path: String,
    pub rate: f64,
}

/// The animations an aircraft plays as it takes off and lands.
#[derive(Clone, Debug, PartialEq)]
pub enum Takes<T> {
    /// Each from its start: the take-off's, the landing's.
    Two(T, T),
    /// One, forward as it rises and back as it comes down.
    One(T),
}

/// What of its blueprint's animations a unit that moves plays for its states (see the module's
/// notes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    pub flight: Option<Takes<Source>>,
    pub build: Option<Source>,
    pub shield: Option<Source>,
    pub built: Vec<Source>,
}

impl Wanted {
    /// Every animation's path, once each.
    pub fn paths(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let flight: Vec<&Source> = match &self.flight {
            Some(Takes::Two(a, b)) => vec![a, b],
            Some(Takes::One(a)) => vec![a],
            None => Vec::new(),
        };
        for s in flight.into_iter().chain(&self.build).chain(&self.shield).chain(&self.built) {
            if !out.contains(&s.path) {
                out.push(s.path.clone());
            }
        }
        out
    }
}

/// What unit `u` plays for its states, where it moves (none for a building).
pub fn wanted(u: &UnitBlueprint) -> Wanted {
    let mut out = Wanted::default();
    if u.motion == Motion::None {
        return out;
    }
    let source = |animation: &str, rate: f64| -> Option<Source> {
        let path = if animation.ends_with(".sca") { Some(animation.to_string()) } else { u.display.animation(animation).map(str::to_string) };
        path.filter(|_| rate > 0.0 && rate.is_finite()).map(|path| Source { path, rate })
    };
    // (A weapon's key, `Weapon.AnimationOpen`: each weapon's.)
    let sources = |animation: &str, rate: f64| -> Vec<Source> {
        match animation.strip_prefix("Weapon.") {
            Some(key) => u
                .weapons
                .iter()
                .filter_map(|w| w.table.get_ci(key).and_then(crate::lua::Value::str))
                .map(|p| p.trim().trim_start_matches('/').to_ascii_lowercase())
                .filter(|p| p.ends_with(".sca") && rate > 0.0 && rate.is_finite())
                .map(|path| Source { path, rate })
                .collect(),
            None => source(animation, rate).into_iter().collect(),
        }
    };
    let states = &u.motions.states;
    if u.motion == Motion::Air {
        out.flight = match &states.flight {
            Some(Flight::Two { take_off, land }) => source("AnimationTakeOff", *take_off).zip(source("AnimationLand", *land)).map(|(a, b)| Takes::Two(a, b)),
            Some(Flight::One { animation, rate }) => source(animation, *rate).map(Takes::One),
            None => None,
        };
    }
    let display = |key: &str| u.table.path(&["Display"]).and_then(|d| d.get_ci(key)).and_then(|v| v.num());
    out.build = if u.motions.base.ends_with("ConstructionUnit") {
        source("AnimationBuild", display("AnimationBuildRate").unwrap_or(1.0))
    } else if super::units::mobile_factory(u) {
        source("AnimationBuild", states.prepare_rate.unwrap_or(1.0))
    } else {
        None
    };
    out.shield = states.shield.first().and_then(|(a, r)| source(a, *r));
    let mut taken = out.paths();
    for (animation, rate) in states.built.iter().map(|(a, r)| (a.as_str(), *r)).chain([("AnimationPermOpen", 1.0)]) {
        for s in sources(animation, rate) {
            if !taken.contains(&s.path) {
                taken.push(s.path.clone());
                out.built.push(s);
            }
        }
    }
    out
}

/// A unit's state animations as clips of its model's pieces (each at its rate): those that move
/// something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct States {
    pub flight: Option<Takes<Clip>>,
    pub build: Option<Clip>,
    pub shield: Option<Clip>,
    pub built: Vec<Clip>,
}

impl States {
    /// The pieces they move.
    pub fn pieces(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self.clips().iter().flat_map(|c| c.pieces.iter().copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn clips(&self) -> Vec<&Clip> {
        let flight: Vec<&Clip> = match &self.flight {
            Some(Takes::Two(a, b)) => vec![a, b],
            Some(Takes::One(a)) => vec![a],
            None => Vec::new(),
        };
        flight.into_iter().chain(&self.build).chain(&self.shield).chain(&self.built).collect()
    }
}

/// The clips of what `wanted` names, of the game's `animations` (by path), for the model made of
/// `mesh` (`pieces`: each piece's bone), its mesh units `pixels` pixels.
pub fn states(wanted: &Wanted, mesh: &Mesh, pieces: &[usize], pixels: f64, animations: &[(String, Animation)]) -> States {
    let clip = |s: &Source| -> Option<Clip> {
        let (_, animation) = animations.iter().find(|(p, _)| *p == s.path)?;
        anims::anims(mesh, pieces, pixels, None, &[], &[anims::Work { name: "state", animation, rate: s.rate, cycle: false }]).clips.into_iter().next()
    };
    States {
        flight: match &wanted.flight {
            Some(Takes::Two(a, b)) => clip(a).zip(clip(b)).map(|(a, b)| Takes::Two(a, b)),
            Some(Takes::One(a)) => clip(a).map(Takes::One),
            None => None,
        },
        build: wanted.build.as_ref().and_then(clip),
        shield: wanted.shield.as_ref().and_then(clip),
        built: wanted.built.iter().filter_map(clip).collect(),
    }
}

/// The signals the states' threads answer (past the weapons', the work's and the unpackings').
const SIG_FLIGHT: i32 = 1 << 24;
const SIG_WATCH: i32 = 1 << 25;
const SIG_STANCE: i32 = 1 << 26;
const SIG_OPEN: i32 = 1 << 27;
const SIG_SHIELD: i32 = 1 << 28;

/// The unit values the states' scripts get and set (ta_sim's `host::value`).
const IN_BUILD_STANCE: i32 = 5;
const UNIT_Y: i32 = 10;
const BUILD_PERCENT_LEFT: i32 = 17;

/// How often an aircraft's script looks at its height (ms), and how far it must have come down or
/// gone up since (in a script's 65,536ths of a pixel: TA Reborn's aircraft climb and come down 2 px
/// a tick, 6 between two looks).
const WATCH_MS: i32 = 100;
const WATCH_DROP: i32 = 3 * 65536;
/// How long the glide from the end of one of a flight's animations to the start of the other takes.
const JOIN: f64 = 0.25;
/// How often a script waiting for its build to be done, or for its arms to open, looks (ms).
const BUILT_LOOK: i32 = 250;
const OPEN_LOOK: i32 = 33;

/// Clips as a script plays them, over the channels any of them moves (a piece and 0..3 its move
/// along x, y and z, 3..6 its turn about them; those left out, and those a clip keeps at one value
/// throughout, not among them, a value within what [`kept_frames`] leaves out of a line, a quarter
/// of a pixel or half a degree: Forged Alliance's animations stir every bone by a hair): each
/// clip's kept frames, their times and their keys on the channels.
struct Keys {
    channels: Vec<(u32, usize)>,
    tracks: Vec<Track>,
}

struct Track {
    seconds: Vec<f64>,
    keys: Vec<Vec<i32>>,
}

impl Keys {
    fn of(clips: &[&Clip], left_out: &[(u32, usize)]) -> Option<Keys> {
        let value = |clip: &Clip, f: usize, piece: u32, c: usize| -> i32 {
            match clip.pieces.iter().position(|&p| p == piece) {
                Some(k) => {
                    let key = clip.frame(f)[k];
                    if c < 3 { key.moved[c] } else { key.turned[c - 3] }
                }
                None => 0,
            }
        };
        let frames: Vec<Vec<usize>> = clips.iter().map(|c| kept_frames(c)).collect();
        let mut pieces: Vec<u32> = clips.iter().flat_map(|c| c.pieces.iter().copied()).collect();
        pieces.sort_unstable();
        pieces.dedup();
        // (How far apart two of a channel's values are, against what counts: a turn the short way.)
        let apart = |c: usize, a: i32, b: i32| -> f64 {
            if c < 3 { (a as f64 - b as f64).abs() / KEPT_MOVE } else { ((a as i64 - b as i64).rem_euclid(65536) as i32 as i16 as f64).abs() / KEPT_TURN }
        };
        let mut channels: Vec<(u32, usize)> = Vec::new();
        for &piece in &pieces {
            for c in 0..6 {
                let first = |k: usize| value(clips[k], frames[k][0], piece, c);
                let changes = clips.iter().zip(&frames).enumerate().any(|(k, (clip, kept))| kept.iter().any(|&f| apart(c, value(clip, f, piece, c), first(k)) > 1.0) || apart(c, first(k), first(0)) > 1.0);
                if changes && !left_out.contains(&(piece, c)) {
                    channels.push((piece, c));
                }
            }
        }
        if channels.is_empty() {
            return None;
        }
        let tracks = clips
            .iter()
            .zip(&frames)
            .map(|(clip, kept)| Track {
                seconds: kept.iter().map(|&f| clip.times[f] as f64).collect(),
                keys: kept.iter().map(|&f| channels.iter().map(|&(p, c)| value(clip, f, p, c)).collect()).collect(),
            })
            .collect();
        Some(Keys { channels, tracks })
    }

    fn last(&self, t: usize) -> usize {
        self.tracks[t].keys.len() - 1
    }

    /// The channels put at track `t`'s frame `j` at once (those at 0 left where they rest).
    fn pose(&self, f: &mut Function, t: usize, j: usize) {
        for (k, &(piece, c)) in self.channels.iter().enumerate() {
            let v = self.tracks[t].keys[j][k];
            if v != 0 {
                f.push(v);
                if c < 3 { f.move_now(piece, c as u32) } else { f.turn_now(piece, (c - 3) as u32) };
            }
        }
    }

    /// From the keys `from` to `to` over `seconds`: each channel that changes sent there at the
    /// speed that takes that long (at once in no time), then that long a sleep.
    fn step(&self, f: &mut Function, from: &[i32], to: &[i32], seconds: f64) {
        for (k, &(piece, c)) in self.channels.iter().enumerate() {
            let (a, b) = (from[k], to[k]);
            if a == b {
                continue;
            }
            let change = if c < 3 { (b as i64 - a as i64).abs() } else { ((b as i64 - a as i64).rem_euclid(65536) as i32 as i16 as i64).abs() };
            let axis = (c % 3) as u32;
            if seconds <= 0.0 {
                f.push(b);
                if c < 3 { f.move_now(piece, axis) } else { f.turn_now(piece, axis) };
            } else {
                let speed = ((change as f64 / seconds).round() as i64).clamp(1, i32::MAX as i64) as i32;
                f.push(speed).push(b);
                if c < 3 { f.move_to(piece, axis) } else { f.turn(piece, axis) };
            }
        }
        let ms = (seconds * 1000.0).round() as i32;
        if ms > 0 {
            f.push(ms).op(op::SLEEP);
        }
    }

    /// Track `t` from where `frame` (a static) says its pieces are, or are going, forward to its
    /// last frame; then waits for them to come to rest.
    fn forward(&self, f: &mut Function, t: usize, frame: u32) {
        let track = &self.tracks[t];
        for j in 1..=self.last(t) {
            let skip = f.label();
            f.push_static(frame).push(j as i32).op(op::SET_LESS).jump_if_false(skip);
            f.push(j as i32).pop_static(frame);
            self.step(f, &track.keys[j - 1], &track.keys[j], (track.seconds[j] - track.seconds[j - 1]).max(0.0));
            f.mark(skip);
        }
        self.settle(f);
    }

    /// Track `t` back from where `frame` says to its first frame.
    fn backward(&self, f: &mut Function, t: usize, frame: u32) {
        let track = &self.tracks[t];
        for j in (0..self.last(t)).rev() {
            let skip = f.label();
            f.push_static(frame).push(j as i32).op(op::SET_GREATER).jump_if_false(skip);
            f.push(j as i32).pop_static(frame);
            self.step(f, &track.keys[j + 1], &track.keys[j], (track.seconds[j + 1] - track.seconds[j]).max(0.0));
            f.mark(skip);
        }
        self.settle(f);
    }

    fn settle(&self, f: &mut Function) {
        for &(piece, c) in &self.channels {
            if c < 3 { f.wait_move(piece, c as u32) } else { f.wait_turn(piece, (c - 3) as u32) };
        }
    }

    fn moves(&self, piece: u32, c: usize) -> bool {
        self.channels.contains(&(piece, c))
    }
}

/// A state's keys and the static saying which frame its pieces are at, or going to.
struct Played {
    keys: Keys,
    frame: u32,
}

/// Take-off and landing in the script: their keys (the take-off's track first, where there are
/// two), which track the pieces are on, and whether its legs are down or going down.
struct Flying {
    keys: Keys,
    two: bool,
    track: u32,
    frame: u32,
    down: u32,
    up_fn: u32,
    down_fn: u32,
    watch_fn: u32,
}

/// The build's: its keys, its frame, whether it is open (its opening played to the end).
struct Building {
    played: Played,
    open: u32,
    open_fn: u32,
    shut_fn: u32,
    /// The stance waits for it to open.
    waits: bool,
    /// A factory that moves (it builds standing): whether its opening is put off until it stops,
    /// told to build on its way (from that `StartBuilding` to `StopMoving` or `StopBuilding`).
    put_off: Option<u32>,
}

/// A unit's state animations in its script (see the module's notes).
pub(super) struct Scripted {
    flight: Option<Flying>,
    build: Option<Building>,
    shield: Option<(Played, u32, u32)>,
    built: Vec<(Played, u32)>,
    built_fn: Option<u32>,
}

impl Scripted {
    /// The script's for `plan`'s states, `aimed` the channels its weapons aim (left to them).
    pub(super) fn new(asm: &mut Assembler, plan: &super::script::Plan, aimed: &[(u32, usize)]) -> Scripted {
        let states = &plan.states;
        let mut left_out: Vec<(u32, usize)> = aimed.to_vec();
        let flight = states.flight.as_ref().and_then(|takes| {
            let (clips, two) = match takes {
                Takes::Two(a, b) => (vec![a, b], true),
                Takes::One(a) => (vec![a], false),
            };
            let keys = Keys::of(&clips, &left_out)?;
            Some(Flying {
                keys,
                two,
                track: asm.static_var(),
                frame: asm.static_var(),
                down: asm.static_var(),
                up_fn: asm.declare("FlightUp"),
                down_fn: asm.declare("FlightDown"),
                watch_fn: asm.declare("FlightWatch"),
            })
        });
        // (What a state moves is its alone: the next leave it out.)
        if let Some(f) = &flight {
            left_out.extend(f.keys.channels.iter().copied());
        }
        let played = |asm: &mut Assembler, clip: &Clip, left_out: &mut Vec<(u32, usize)>| -> Option<Played> {
            let keys = Keys::of(&[clip], left_out)?;
            left_out.extend(keys.channels.iter().copied());
            Some(Played { keys, frame: asm.static_var() })
        };
        // (The build's turn to its work, about its yaw bone's y, is the stance's.)
        let piece = |name: &str| plan.pieces.iter().position(|p| p.eq_ignore_ascii_case(name)).map(|i| i as u32);
        let yaw = plan.unit.build_bones.as_ref().and_then(|b| b.0.as_deref()).and_then(piece).map(|p| (p, 3 + 1));
        left_out.extend(yaw);
        let build = states.build.as_ref().and_then(|clip| played(asm, clip, &mut left_out)).map(|played| {
            // (Its stance waits where it moves what the spray leaves from: a build effect bone or
            // one carrying it.)
            let effects: Vec<String> = plan.unit.build_bones.as_ref().map(|b| b.2.clone()).unwrap_or_default();
            let mut carries = vec![false; plan.mesh.bones.len()];
            for name in &effects {
                let mut b = plan.mesh.bone(name);
                while let Some(k) = b {
                    carries[k] = true;
                    b = plan.mesh.bones[k].parent;
                }
            }
            let waits = played.keys.channels.iter().any(|&(piece, _)| plan.pieces.get(piece as usize).and_then(|name| plan.mesh.bone(name)).is_some_and(|b| carries[b]));
            Building { played, open: asm.static_var(), open_fn: asm.declare("BuildOpen"), shut_fn: asm.declare("BuildShut"), waits, put_off: super::units::mobile_factory(plan.unit).then(|| asm.static_var()) }
        });
        // A shield that comes up with no switch is up once the unit is built.
        let mut once: Vec<&Clip> = Vec::new();
        let shield = match states.shield.as_ref() {
            Some(clip) if plan.switched => played(asm, clip, &mut left_out).map(|p| (p, asm.declare("ShieldUp"), asm.declare("ShieldDown"))),
            Some(clip) => {
                once.push(clip);
                None
            }
            None => None,
        };
        once.extend(&states.built);
        let mut built = Vec::new();
        for clip in once {
            if let Some(p) = played(asm, clip, &mut left_out) {
                let k = built.len();
                built.push((p, asm.declare(&format!("PlayBuilt{k}"))));
            }
        }
        let built_fn = (!built.is_empty()).then(|| asm.declare("PlayWhenBuilt"));
        Scripted { flight, build, shield, built, built_fn }
    }

    /// Whether the script answers `Activate` and `Deactivate`, and `StartMoving` and `StopMoving`.
    pub(super) fn activates(&self) -> bool {
        self.flight.is_some() || self.shield.is_some()
    }

    /// Whether its states need to know when it is on its way (`StartMoving` to `StopMoving`): an
    /// aircraft's, a factory's that moves (told to build on its way, it opens once it stops).
    pub(super) fn moves(&self) -> bool {
        self.flight.is_some() || self.build.as_ref().is_some_and(|b| b.put_off.is_some())
    }

    /// Whether the build's animation turns `piece` about x (an engineer's pitch bone: the stance
    /// leaves it to the animation).
    pub(super) fn build_turns(&self, piece: u32) -> bool {
        self.build.as_ref().is_some_and(|b| b.played.keys.moves(piece, 3))
    }

    /// `Create`'s part: each state's pieces at its first frame (the flight's at its take-off's: the
    /// unit stands), the legs down, and the wait for the build to be done to play what plays then.
    pub(super) fn create(&self, f: &mut Function) {
        if let Some(fl) = &self.flight {
            fl.keys.pose(f, 0, 0);
            f.push(1).pop_static(fl.down);
        }
        if let Some(b) = &self.build {
            b.played.keys.pose(f, 0, 0);
        }
        if let Some((p, _, _)) = &self.shield {
            p.keys.pose(f, 0, 0);
        }
        for (p, _) in &self.built {
            p.keys.pose(f, 0, 0);
        }
        if let Some(id) = self.built_fn {
            f.start_script(id, 0);
        }
    }

    /// `Activate`'s part (taking off; its shield up) and `Deactivate`'s (set down; its shield
    /// down).
    pub(super) fn activate(&self, f: &mut Function) {
        if let Some(fl) = &self.flight {
            f.start_script(fl.up_fn, 0);
            f.push(SIG_WATCH).op(op::SIGNAL);
            f.start_script(fl.watch_fn, 0);
        }
        if let Some((_, up, _)) = &self.shield {
            f.start_script(*up, 0);
        }
    }

    pub(super) fn deactivate(&self, f: &mut Function) {
        if let Some(fl) = &self.flight {
            f.push(SIG_WATCH).op(op::SIGNAL);
            let down = f.label();
            f.push_static(fl.down).op(op::LOGICAL_NOT).jump_if_false(down);
            f.start_script(fl.down_fn, 0);
            f.mark(down);
        }
        if let Some((_, _, down)) = &self.shield {
            f.start_script(*down, 0);
        }
    }

    /// `StartMoving`'s part: an aircraft told to go somewhere takes off (its legs up). (A factory
    /// that moves stays as it is: open while a unit waits on it, the stance kept.)
    pub(super) fn start_moving(&self, f: &mut Function) {
        if let Some(fl) = &self.flight {
            let up = f.label();
            f.push_static(fl.down).jump_if_false(up);
            f.start_script(fl.up_fn, 0);
            f.mark(up);
        }
    }

    /// `StopMoving`'s part, its last (it waits): a factory that moves told to build on its way opens
    /// now, and takes its stance once open.
    pub(super) fn stop_moving(&self, f: &mut Function) {
        if let Some((b, put_off)) = self.build.as_ref().and_then(|b| b.put_off.map(|p| (b, p))) {
            let idle = f.label();
            f.push_static(put_off).jump_if_false(idle);
            f.push(0).pop_static(put_off);
            f.push(SIG_STANCE).op(op::SIGNAL).push(SIG_STANCE).op(op::SET_SIGNAL_MASK);
            f.start_script(b.open_fn, 0);
            self.wait_open(f, true);
            f.push(IN_BUILD_STANCE).push(1).op(op::SET_VALUE);
            f.mark(idle);
        }
    }

    /// `StartBuilding`'s start: answering the stance's signal (a `StopBuilding` meanwhile ends it,
    /// so it never takes a stance after one), opening. A factory that moves told to build on its way
    /// (`moving`: a unit queued at it as it drives) puts its opening off until it stops
    /// ([`Scripted::stop_moving`]): its `StartBuilding` ends there.
    pub(super) fn start_building(&self, f: &mut Function, moving: Option<u32>) {
        if let Some(b) = &self.build {
            f.push(SIG_STANCE).op(op::SIGNAL).push(SIG_STANCE).op(op::SET_SIGNAL_MASK);
            if let (Some(m), Some(put_off)) = (moving, b.put_off) {
                let still = f.label();
                f.push_static(m).jump_if_false(still);
                f.push(1).pop_static(put_off);
                f.ret(0);
                f.mark(still);
            }
            f.start_script(b.open_fn, 0);
        }
    }

    /// Before the stance: open first, where it waits for that (`all`: whether or not).
    pub(super) fn wait_open(&self, f: &mut Function, all: bool) {
        if let Some(b) = self.build.as_ref().filter(|b| b.waits || all) {
            let (look, ready) = (f.label(), f.label());
            f.mark(look).push_static(b.open).op(op::LOGICAL_NOT).jump_if_false(ready);
            f.push(OPEN_LOOK).op(op::SLEEP).jump(look);
            f.mark(ready);
        }
    }

    /// `StopBuilding`'s start (a `StartBuilding` or `StopMoving` still waiting to take its stance
    /// ended) and its end (no longer at a build, closing, an opening put off called off).
    pub(super) fn stop_building_first(&self, f: &mut Function) {
        if self.build.is_some() {
            f.push(SIG_STANCE).op(op::SIGNAL);
        }
    }

    pub(super) fn stop_building(&self, f: &mut Function) {
        if let Some(b) = &self.build {
            if let Some(put_off) = b.put_off {
                f.push(0).pop_static(put_off);
            }
            f.start_script(b.shut_fn, 0);
        }
    }

    /// The states' own functions; `moving`: the static saying the unit is on its way.
    pub(super) fn functions(&self, asm: &mut Assembler, moving: Option<u32>) {
        if let Some(fl) = &self.flight {
            flight_functions(asm, fl, moving);
        }
        if let Some(b) = &self.build {
            let (keys, frame) = (&b.played.keys, b.played.frame);
            let mut open = Function::new(0);
            open.push(SIG_OPEN).op(op::SIGNAL).push(SIG_OPEN).op(op::SET_SIGNAL_MASK);
            keys.forward(&mut open, 0, frame);
            open.push(1).pop_static(b.open).ret(0);
            asm.define("BuildOpen", open);
            let mut shut = Function::new(0);
            shut.push(SIG_OPEN).op(op::SIGNAL).push(SIG_OPEN).op(op::SET_SIGNAL_MASK);
            shut.push(0).pop_static(b.open);
            keys.backward(&mut shut, 0, frame);
            shut.ret(0);
            asm.define("BuildShut", shut);
        }
        if let Some((p, _, _)) = &self.shield {
            let mut up = Function::new(0);
            up.push(SIG_SHIELD).op(op::SIGNAL).push(SIG_SHIELD).op(op::SET_SIGNAL_MASK);
            p.keys.forward(&mut up, 0, p.frame);
            up.ret(0);
            asm.define("ShieldUp", up);
            let mut down = Function::new(0);
            down.push(SIG_SHIELD).op(op::SIGNAL).push(SIG_SHIELD).op(op::SET_SIGNAL_MASK);
            p.keys.backward(&mut down, 0, p.frame);
            down.ret(0);
            asm.define("ShieldDown", down);
        }
        for (k, (p, _)) in self.built.iter().enumerate() {
            let mut play = Function::new(0);
            p.keys.forward(&mut play, 0, p.frame);
            play.ret(0);
            asm.define(&format!("PlayBuilt{k}"), play);
        }
        if self.built_fn.is_some() {
            // (Waiting for its build to be done.)
            let mut wait = Function::new(0);
            let (look, done) = (wait.label(), wait.label());
            wait.mark(look).push(BUILD_PERCENT_LEFT).op(op::GET_UNIT_VALUE).jump_if_false(done);
            wait.push(BUILT_LOOK).op(op::SLEEP).jump(look);
            wait.mark(done);
            for (_, id) in &self.built {
                wait.start_script(*id, 0);
            }
            wait.ret(0);
            asm.define("PlayWhenBuilt", wait);
        }
    }
}

/// `FlightUp` (its legs folded: the take-off's track forward, or back along the landing's from
/// where it is), `FlightDown` (the landing's track forward, or back along the take-off's), each
/// answering the flight's signal so that the one ends the other where it is, and `FlightWatch`,
/// which looks at its height while it flies (see the module's notes).
fn flight_functions(asm: &mut Assembler, fl: &Flying, moving: Option<u32>) {
    let keys = &fl.keys;
    // The tracks: the take-off's (forward up), the landing's (forward down); one alone: forward
    // up, back down.
    let (take_off, land) = (0usize, if fl.two { 1usize } else { 0 });
    let start = |f: &mut Function, down: bool| {
        f.push(SIG_FLIGHT).op(op::SIGNAL).push(SIG_FLIGHT).op(op::SET_SIGNAL_MASK);
        f.push(down as i32).pop_static(fl.down);
    };
    let mut up = Function::new(0);
    start(&mut up, false);
    if fl.two {
        // On the landing's track: back the way it came (to the landing's start, folded), unless it
        // came all the way down: then over to the take-off's start.
        let rising = up.label();
        up.push_static(fl.track).jump_if_false(rising);
        let down = up.label();
        up.push_static(fl.frame).push(keys.last(land) as i32).op(op::SET_LESS).jump_if_false(down);
        keys.backward(&mut up, land, fl.frame);
        up.ret(0);
        up.mark(down);
        up.push(0).pop_static(fl.track).push(0).pop_static(fl.frame);
        keys.step(&mut up, &keys.tracks[land].keys[keys.last(land)], &keys.tracks[take_off].keys[0], JOIN);
        up.mark(rising);
    }
    keys.forward(&mut up, take_off, fl.frame);
    up.ret(0);
    asm.define("FlightUp", up);
    let mut down = Function::new(0);
    start(&mut down, true);
    if fl.two {
        // On the take-off's track: back the way it came (to its start, standing), unless it had
        // folded all the way: then over to the landing's start.
        let landing = down.label();
        down.push_static(fl.track).op(op::LOGICAL_NOT).jump_if_false(landing);
        let folded = down.label();
        down.push_static(fl.frame).push(keys.last(take_off) as i32).op(op::SET_LESS).jump_if_false(folded);
        keys.backward(&mut down, take_off, fl.frame);
        down.ret(0);
        down.mark(folded);
        down.push(1).pop_static(fl.track).push(0).pop_static(fl.frame);
        keys.step(&mut down, &keys.tracks[take_off].keys[keys.last(take_off)], &keys.tracks[land].keys[0], JOIN);
        down.mark(landing);
        keys.forward(&mut down, land, fl.frame);
    } else {
        keys.backward(&mut down, take_off, fl.frame);
    }
    down.ret(0);
    asm.define("FlightDown", down);
    // Its height looked at every so often: come down where it hovers (not on its way), it lands;
    // gone up, it takes off.
    let mut watch = Function::new(0);
    watch.push(SIG_WATCH).op(op::SET_SIGNAL_MASK);
    let (was, now) = (watch.local(), watch.local());
    let height = |f: &mut Function| {
        f.push(UNIT_Y).push(0).push(0).push(0).push(0).op(op::GET);
    };
    height(&mut watch);
    watch.pop_local(was);
    let look = watch.label();
    watch.mark(look).push(WATCH_MS).op(op::SLEEP);
    height(&mut watch);
    watch.pop_local(now);
    let (rising, next) = (watch.label(), watch.label());
    watch.push_local(now).push_local(was).push(WATCH_DROP).op(op::SUB).op(op::SET_LESS);
    watch.push_static(fl.down).op(op::LOGICAL_NOT).op(op::LOGICAL_AND);
    if let Some(m) = moving {
        watch.push_static(m).op(op::LOGICAL_NOT).op(op::LOGICAL_AND);
    }
    watch.jump_if_false(rising);
    watch.start_script(fl.down_fn, 0).jump(next);
    watch.mark(rising);
    watch.push_local(now).push_local(was).push(WATCH_DROP).op(op::ADD).op(op::SET_GREATER);
    watch.push_static(fl.down).op(op::LOGICAL_AND).jump_if_false(next);
    watch.start_script(fl.up_fn, 0);
    watch.mark(next);
    watch.push_local(now).pop_local(was).jump(look);
    asm.define("FlightWatch", watch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factions::script::{Plan, script};
    use crate::scm;
    use ta_formats::anims::Key;
    use ta_formats::cob::CobScript;
    use ta_sim::cob::{CobHost, CobInstance, CobProgram, PieceAnim, ThreadTag};

    /// Degrees as a script's angles.
    fn deg(d: i32) -> i32 {
        d * 65536 / 360
    }

    /// A clip of `piece` turning about x through `frames` (seconds, degrees), or moving along z
    /// (seconds, pixels) where `slides`.
    fn clip(piece: u32, slides: bool, frames: &[(f32, i32)]) -> Clip {
        Clip {
            name: "state".into(),
            seconds: frames.last().unwrap().0,
            pieces: vec![piece],
            times: frames.iter().map(|f| f.0).collect(),
            keys: frames.iter().map(|f| if slides { Key { moved: [0, 0, f.1 * 65536], turned: [0; 3] } } else { Key { moved: [0; 3], turned: [deg(f.1), 0, 0] } }).collect(),
        }
    }

    /// The engine's side: the unit's height (a script's pixels), whether it is built, and the build
    /// stances its script took, with when.
    struct Host {
        now: i64,
        y: i32,
        built: bool,
        stances: Vec<(i64, i32)>,
    }

    impl CobHost for Host {
        fn now_ms(&self) -> i64 {
            self.now
        }
        fn random(&mut self, lo: i32, hi: i32) -> i32 {
            (lo + hi) / 2
        }
        fn get_value(&mut self, _: &CobInstance, id: i32, _: [i32; 4]) -> i32 {
            match id {
                UNIT_Y => self.y,
                BUILD_PERCENT_LEFT if !self.built => 50,
                _ => 0,
            }
        }
        fn set_value(&mut self, id: i32, v: i32) {
            if id == IN_BUILD_STANCE {
                self.stances.push((self.now * 30 / 1000, v));
            }
        }
        fn explode(&mut self, _: &CobInstance, _: usize, _: i32) {}
        fn emit_sfx(&mut self, _: &CobInstance, _: usize, _: i32) {}
    }

    /// Plays the script of `unit` with `states` (on the test tank: its turret 1, barrel 2, exhaust
    /// 3) for `ticks` ticks, 30 a second: `at` sets the host (its height, its build) and says what
    /// the engine calls at each tick; `look` sees the pieces after it. The stances taken, at the
    /// end.
    fn run(unit: &UnitBlueprint, states: States, switched: bool, ticks: i64, at: &mut dyn FnMut(i64, &mut Host) -> Vec<&'static str>, look: &mut dyn FnMut(i64, &[PieceAnim])) -> Vec<(i64, i32)> {
        let mesh = scm::parse(&scm::tests::tank()).unwrap();
        let pieces: Vec<String> = mesh.bones.iter().map(|b| b.name.clone()).collect();
        let builder = unit.build_bones.is_some();
        let plan = Plan { unit, mesh: &mesh, pieces: pieces.clone(), weapons: vec![], factory: false, builder, pixels: 2.0, enhancements: Vec::new(), motions: Default::default(), switched, unpacks: Vec::new(), states };
        let program = std::sync::Arc::new(CobProgram::new(CobScript::parse(&script(&plan).to_bytes()).unwrap(), &pieces));
        let mut cob = CobInstance::new(program);
        let mut host = Host { now: 0, y: 0, built: true, stances: Vec::new() };
        cob.start("Create", &[], ThreadTag::None);
        for tick in 0..ticks {
            host.now = tick * 1000 / 30;
            for f in at(tick, &mut host) {
                let args: &[i32] = if f == "StartBuilding" { &[0, 0] } else { &[] };
                cob.start(f, args, ThreadTag::None);
            }
            cob.run(&mut host);
            cob.animate();
            look(tick, &cob.pieces);
        }
        host.stances
    }

    fn near(a: i32, b: i32) -> bool {
        (a - b).rem_euclid(65536).min((b - a).rem_euclid(65536)) < deg(1)
    }

    /// A gunship's legs (its turret's turn, here): standing from its making; folding as it takes
    /// off; unfolding as it comes down where it hovers, a landing interrupted played back to its
    /// start; landing whole once it sets down; folding again from the landing's end; and coming
    /// down on its way (told to go somewhere) with its legs up.
    #[test]
    fn a_gunship_folds_its_legs_to_fly_and_unfolds_them_to_land() {
        let take_off = clip(1, false, &[(0.0, 10), (1.0, 60), (2.0, 80)]);
        let land = clip(1, false, &[(0.0, 78), (1.0, 30), (2.0, 10)]);
        let states = States { flight: Some(Takes::Two(take_off, land)), ..States::default() };
        let unit = UnitBlueprint { id: "GUNSHIP".into(), ..Default::default() };
        let px = |p: i32| p * 65536;
        let mut seen: Vec<i32> = Vec::new();
        run(
            &unit,
            states,
            false,
            600,
            &mut |tick, host| {
                // Up from 30 to 96 px; down from 150, up again from 170; down from 260 to the
                // ground (at 308); up from 400; on its way from 500, coming down on it from 510.
                host.y = match tick {
                    30..150 => px((2 * (tick as i32 - 30)).min(96)),
                    150..170 => px(96 - 2 * (tick as i32 - 150)),
                    170..260 => px((56 + 2 * (tick as i32 - 170)).min(96)),
                    260..400 => px((96 - 2 * (tick as i32 - 260)).max(0)),
                    400..510 => px((2 * (tick as i32 - 400)).min(96)),
                    510..530 => px(96 - 2 * (tick as i32 - 510)),
                    530.. => px(56),
                    _ => 0,
                };
                match tick {
                    30 | 400 => vec!["Activate"],
                    308 => vec!["Deactivate"],
                    500 => vec!["StartMoving"],
                    _ => vec![],
                }
            },
            &mut |_, p| seen.push(p[1].rotation[0]),
        );
        assert!(near(seen[1], deg(10)), "standing from its making: {}", seen[1]);
        assert!(near(seen[29], deg(10)), "until it takes off");
        assert!(near(seen[110], deg(80)), "folded in the air: {}", seen[110] * 360 / 65536);
        let low = (150..230).map(|t| seen[t]).min().unwrap();
        assert!(low < deg(70) && low > deg(40), "unfolding as it came down: {}", low * 360 / 65536);
        assert!(near(seen[240], deg(78)), "the landing played back to its start as it rose again: {}", seen[240] * 360 / 65536);
        assert!(near(seen[350], deg(10)), "landed: {}", seen[350] * 360 / 65536);
        assert!(near(seen[490], deg(80)), "folded again: {}", seen[490] * 360 / 65536);
        assert!(seen[500..].iter().all(|&a| near(a, deg(80))), "legs up, coming down on its way");
    }

    /// A transport's one animation: forward as it rises, back as it comes down.
    #[test]
    fn a_transport_plays_its_one_animation_forward_up_and_back_down() {
        let states = States { flight: Some(Takes::One(clip(3, true, &[(0.0, 0), (1.0, 8), (1.5, 10)]))), ..States::default() };
        let unit = UnitBlueprint { id: "LIFTER".into(), ..Default::default() };
        let mut seen: Vec<i32> = Vec::new();
        run(
            &unit,
            states,
            false,
            300,
            &mut |tick, host| {
                host.y = match tick {
                    10..150 => (2 * (tick as i32 - 10)).min(80) * 65536,
                    150..190 => (80 - 2 * (tick as i32 - 150)).max(0) * 65536,
                    _ => 0,
                };
                match tick {
                    10 => vec!["Activate"],
                    190 => vec!["Deactivate"],
                    _ => vec![],
                }
            },
            &mut |_, p| seen.push(p[3].offset[2]),
        );
        assert_eq!(seen[5], 0);
        assert_eq!(seen[100], 10 * 65536, "folded");
        assert!(seen[160] < 10 * 65536, "unfolding as it comes down");
        assert_eq!(seen[260], 0, "landed");
    }

    /// An engineer's arm (its barrel, which its build sprays from), folded at its making, opens as
    /// it starts to build and takes its stance once open; closes when it stops; and a build stopped
    /// before the arm is open takes no stance.
    #[test]
    fn an_engineer_opens_its_arm_to_build() {
        let mut unit = UnitBlueprint { id: "ENGINEER".into(), ..Default::default() };
        unit.build_bones = Some((Some("Turret".into()), Some("Turret_Barrel".into()), vec!["Turret_Barrel".into()]));
        let states = States { build: Some(clip(2, false, &[(0.0, -80), (0.5, -20), (1.0, 0)])), ..States::default() };
        let mut seen: Vec<i32> = Vec::new();
        let stances = run(
            &unit,
            states,
            false,
            300,
            &mut |tick, _| match tick {
                30 | 200 => vec!["StartBuilding"],
                120 | 215 => vec!["StopBuilding"],
                _ => vec![],
            },
            &mut |_, p| seen.push(p[2].rotation[0]),
        );
        assert!(near(seen[1], deg(-80)), "folded from its making: {}", seen[1] * 360 / 65536);
        let open = seen.iter().position(|&a| near(a, 0)).expect("opened");
        let (at, stance) = stances[0];
        assert_eq!(stance, 1);
        assert!(at >= open as i64 && at <= open as i64 + 3, "the stance once open: {at} against {open}");
        assert!(near(seen[170], deg(-80)), "closed: {}", seen[170] * 360 / 65536);
        assert!(stances.iter().all(|&(t, s)| !(200..300).contains(&t) || s == 0), "no stance from a build stopped early: {stances:?}");
        assert!(near(seen[299], deg(-80)), "closed again");
    }

    /// A factory that moves (its exhaust, carrying its spray, slides out to build): open while it
    /// builds standing, and on its way with its unit waiting on it (its stance kept: the engine
    /// tells it `StopBuilding` as it sets off only with nothing on it); shut once done; idle, it
    /// stays shut wherever it goes.
    #[test]
    fn a_factory_that_moves_opens_to_build_standing() {
        let mut unit = UnitBlueprint {
            id: "FATBOY".into(),
            motion: Motion::Land,
            categories: vec!["FACTORY".into()],
            build_rate: 10.0,
            buildable: vec!["BUILTBYTIER3FACTORY UEF MOBILE LAND".into()],
            ..Default::default()
        };
        unit.build_bones = Some((None, None, vec!["Exhaust".into()]));
        assert!(super::super::units::mobile_factory(&unit));
        let states = States { build: Some(clip(3, true, &[(0.0, 0), (0.5, 8), (1.0, 10)])), ..States::default() };
        let mut seen: Vec<i32> = Vec::new();
        let stances = run(
            &unit,
            states,
            false,
            400,
            &mut |tick, _| match tick {
                30 => vec!["StartBuilding"],
                100 | 300 => vec!["StartMoving"],
                160 | 330 => vec!["StopMoving"],
                250 => vec!["StopBuilding"],
                _ => vec![],
            },
            &mut |_, p| seen.push(p[3].offset[2]),
        );
        let out = 10 * 65536;
        assert_eq!(seen[90], out, "open to build");
        assert!(seen[90..250].iter().all(|&v| v == out), "open on its way, its unit waiting, and stopped");
        assert_eq!(seen[299], 0, "shut once done");
        assert!(seen[300..].iter().all(|&v| v == 0), "idle, shut");
        let taken: Vec<i32> = stances.iter().map(|s| s.1).collect();
        assert_eq!(taken, [1, 0], "the stance kept on its way: {stances:?}");
        // (Told to stop at 250, the host's clock a tick behind as it rounds.)
        assert!(stances[0].0 >= 60 && stances[1].0 >= 249, "taken once open, dropped once done: {stances:?}");
    }

    /// A factory that moves, told to build on its way (a unit queued as it drives): shut until it
    /// stops, then open, its stance taken once open; none taken on its way.
    #[test]
    fn a_factory_that_moves_told_to_build_on_its_way_opens_once_it_stops() {
        let mut unit = UnitBlueprint {
            id: "FATBOY".into(),
            motion: Motion::Land,
            categories: vec!["FACTORY".into()],
            build_rate: 10.0,
            buildable: vec!["BUILTBYTIER3FACTORY UEF MOBILE LAND".into()],
            ..Default::default()
        };
        unit.build_bones = Some((None, None, vec!["Exhaust".into()]));
        let states = States { build: Some(clip(3, true, &[(0.0, 0), (0.5, 8), (1.0, 10)])), ..States::default() };
        let mut seen: Vec<i32> = Vec::new();
        let stances = run(
            &unit,
            states,
            false,
            360,
            &mut |tick, _| match tick {
                10 => vec!["StartMoving"],
                30 => vec!["StartBuilding"],
                120 => vec!["StopMoving"],
                300 => vec!["StopBuilding"],
                _ => vec![],
            },
            &mut |_, p| seen.push(p[3].offset[2]),
        );
        let out = 10 * 65536;
        assert!(seen[..120].iter().all(|&v| v == 0), "shut on its way, told to build");
        assert_eq!(seen[200], out, "open once it stops");
        assert_eq!(seen[359], 0, "shut once done");
        let taken: Vec<i32> = stances.iter().map(|s| s.1).collect();
        assert_eq!(taken, [1, 0], "{stances:?}");
        assert!(stances[0].0 >= 150, "the stance once open, after it stops: {stances:?}");
    }

    /// A factory that moves, told to build on its way and to stop again before it stops (the unit
    /// taken off its queue): it stays shut as it stops, no stance taken.
    #[test]
    fn a_factory_that_moves_told_to_build_and_to_stop_on_its_way_stays_shut() {
        let mut unit = UnitBlueprint {
            id: "FATBOY".into(),
            motion: Motion::Land,
            categories: vec!["FACTORY".into()],
            build_rate: 10.0,
            buildable: vec!["BUILTBYTIER3FACTORY UEF MOBILE LAND".into()],
            ..Default::default()
        };
        unit.build_bones = Some((None, None, vec!["Exhaust".into()]));
        let states = States { build: Some(clip(3, true, &[(0.0, 0), (0.5, 8), (1.0, 10)])), ..States::default() };
        let mut seen: Vec<i32> = Vec::new();
        let stances = run(
            &unit,
            states,
            false,
            240,
            &mut |tick, _| match tick {
                10 => vec!["StartMoving"],
                30 => vec!["StartBuilding"],
                60 => vec!["StopBuilding"],
                120 => vec!["StopMoving"],
                _ => vec![],
            },
            &mut |_, p| seen.push(p[3].offset[2]),
        );
        assert!(seen.iter().all(|&v| v == 0), "shut throughout");
        assert!(stances.iter().all(|&(_, s)| s == 0), "no stance taken: {stances:?}");
    }

    /// A shield's opening plays with its switch; what opens once built waits for the build.
    #[test]
    fn a_shield_opens_with_its_switch_and_a_hatch_once_built() {
        let unit = UnitBlueprint { id: "SHIELD".into(), ..Default::default() };
        let states = States { shield: Some(clip(1, false, &[(0.0, 0), (0.5, 20), (1.0, 30)])), built: vec![clip(3, true, &[(0.0, 4), (1.0, 0)])], ..States::default() };
        let mut seen: Vec<(i32, i32)> = Vec::new();
        run(
            &unit,
            states,
            true,
            300,
            &mut |tick, host| {
                host.built = tick >= 60;
                match tick {
                    90 => vec!["Activate"],
                    200 => vec!["Deactivate"],
                    _ => vec![],
                }
            },
            &mut |_, p| seen.push((p[1].rotation[0], p[3].offset[2])),
        );
        assert_eq!(seen[50].1, 4 * 65536, "held at its first frame while it is built");
        assert_eq!(seen[150].1, 0, "played once built");
        assert!(near(seen[80].0, 0) && near(seen[150].0, deg(30)) && near(seen[280].0, 0), "{:?}", (seen[80].0, seen[150].0, seen[280].0));
    }
}
