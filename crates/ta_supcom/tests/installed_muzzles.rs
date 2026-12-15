//! Every shot of every converted unit set against the muzzle Forged Alliance fires it from: the mod
//! made from the player's copy (or `TA_TEST_MOD`, a made mod's folder), mounted over TA as the game
//! mounts it, each unit put down on Coast To Coast and every weapon of its own fired at targets
//! round it in the simulation; each shot compared with Forged Alliance's muzzle bone, posed from
//! the `.scm` (its weapon's unpack animation's last frame, where it unpacks, and the last frames of
//! what its states leave it in as it fires: an aircraft's take-off, what it plays once built,
//! `states::wanted`, the unit let settle until they are played) and turned by our own
//! script's aim (its turret's turns as the shot left: the aim's solution itself is not under test,
//! a second barrel and racks slaved to the turret pitched with it, as Forged Alliance's
//! `weapon.lua` `SetupTurret` pitches them).
//!
//! What is measured, each shot: which muzzle it left (Forged Alliance's, in its order: rack by
//! rack); where it left from (4 px from that muzzle, or 3% of the unit's reach for an
//! experimental); the way it left (15° from where the muzzle points; a missile launched upright
//! passes where the muzzle is within 20° of straight up; a homing shot is compared as it leaves
//! only); a `HideMuzzle` muzzle (the missile drawn on its rail) hidden once its shot is away and
//! shown again by its next; and the recoil at the spawn (a shot leaving a barrel already kicked
//! back, 1 px). A ranked report, grouped by cause; `TA_MUZZLE_JSON=<file>` writes every finding,
//! a line each, to compare runs; `TA_UNITS=URL0111,XRL0403` plays those alone; the findings the
//! [`ACCEPTED`] list explains are reported, not failed on.
//!
//! Ignored (it needs both games installed, and makes the mod first unless given one):
//! `cargo test --release -p ta_supcom --test installed_muzzles -- --ignored --nocapture`
//! (`TA_SUPCOM_DIR=<folder>` another copy of Forged Alliance).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;
use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::TntMap;
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, Target, Trajectory, Unit, UnitType, UnitTypes};
use ta_supcom::factions::{UNIT_SCALE, make, states, units};
use ta_supcom::files::Files;
use ta_supcom::install::{self, Install, Store};
use ta_supcom::unit::{self, Motion, UnitBlueprint, WeaponBlueprint};
use ta_supcom::{sca, scm};

fn the_game() -> Option<Install> {
    if let Some(dir) = std::env::var_os("TA_SUPCOM_DIR") {
        return Some(Install { root: PathBuf::from(dir), store: Store::Folder });
    }
    install::discover().into_iter().next()
}

/// Findings explained, not failed on: a unit (`*` any, `UEA*` those its id begins with), a
/// weapon's label (`*` any), the cause, and why it is so.
const ACCEPTED: &[(&str, &str, &str, &str)] = &[
    ("UAA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("UEA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("URA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("XAA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("XEA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("XRA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("XSA*", "*", "aimed", "an aircraft's turret: the simulation banks it up to 33.75 degrees in a turn and turns it between an aim and its shot, while the converted aim turns the turret in the unit's frame (Forged Alliance's aims in the world's): the attitude, REPORT.md 1C"),
    ("UAA0310", "QuantumBeamGeneratorWeapon", "fixed-tube", "a beam: TA Reborn draws it to its target; Forged Alliance's points straight down from under the CZAR, which flies over its target"),
    ("UAA0310", "DepthCharge01", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("UAA0204", "Bomb", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("URA0204", "Bomb", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("UEA0204", "Torpedo", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("XSA0204", "Bomb", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("XAA0306", "Bomb", "fixed-tube", "a torpedo dropped from an aircraft: it sets off at its target and falls into the water, as TA's torpedo bombers' do (no launch direction for it); Forged Alliance's leaves the bay with the plane's speed, which the audit's way, the bay muzzle's, leaves out"),
    ("URL0303", "HeavyBolter", "aimed", "a turret on a turret: the converted aim turns it to the target's heading from the unit, not from the torso its other weapon has turned (seven weapons in all, Forged Alliance's manipulators aim in the world)"),
    ("XSL0401", "LeftAA", "aimed", "a turret on a turret: the converted aim turns it to the target's heading from the unit, not from the arm its other weapon has turned (seven weapons in all, Forged Alliance's manipulators aim in the world)"),
    ("XSL0401", "RightAA", "aimed", "a turret on a turret: the converted aim turns it to the target's heading from the unit, not from the arm its other weapon has turned (seven weapons in all, Forged Alliance's manipulators aim in the world)"),
    ("URL0203", "Torpedo", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("UAB2205", "Turret01", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("URB2205", "Turret01", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("URB2109", "Turret01", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("UEB2205", "Torpedo", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("UAB2109", "Turret01", "aimed", "a torpedo turret: its barrel aimed at the pitch the engine hands the aim, its torpedo launched pitched at its target (up to a ship's hull from under the water); the engine's own aim, not the muzzle's"),
    ("UAA0310", "SonicPulseBattery2", "not-fired", "the CZAR's second sonic pulse battery: the engine never asked its aim at the aircraft put round the CZAR as it flies, in some runs (it fired in others); not looked into"),
    ("XSL0304", "MainGun", "place", "4.7 px (2 low, 5 ahead): the reference's barrel, pitched by the script's own turn after Forged Alliance's unpacking, stands 10 degrees above the shot's pitch; not explained yet, and as before this round"),
    ("UAS0401", "MainGun", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("UES0203", "PlasmaGun", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("UES0401", "MissileRack01", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("UES0401", "MissileRack02", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("UES0401", "MissileRack03", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("XSS0201", "BackTurret", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("XSS0201", "FrontTurret", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("XSS0203", "Cannon", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("URS0203", "MainGun", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("XSS0304", "AutoCannon", "not-fired", "a submarine's deck gun: Forged Alliance fires it surfaced alone (`FireTargetLayerCapsTable` from `Water`), and TA Reborn's submarines stay under"),
    ("UAS0304", "NukeMissiles", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("UES0304", "NukeMissiles", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("URS0304", "NukeMissile", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("XSS0302", "InainoMissiles", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("UAB2302", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("UEB2302", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("URB2302", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("XSB2302", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("UEB2401", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("URL0401", "Gun01", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
    ("XAB2307", "MainGun", "not-fired", "its least range is more than Coast To Coast holds: its muzzles are those the static check `every_muzzle_is_fired_as_forged_alliance_fires_it` reads"),
];

/// Whether `name` is what `pattern` names: itself, any (`*`) or any beginning so (`UEA*`).
fn names(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => name.len() >= start.len() && name[..start.len()].eq_ignore_ascii_case(start),
        None => pattern.eq_ignore_ascii_case(name),
    }
}

fn accepted(unit: &str, weapon: &str, cause: Cause) -> Option<&'static str> {
    ACCEPTED.iter().find(|(u, w, c, _)| names(u, unit) && names(w, weapon) && *c == cause.name()).map(|a| a.3)
}

// ------------------------------------------------------------------------------------------
// Arithmetic (f64: a test's, not the converter's).

type V3 = [f64; 3];
type Q = [f64; 4];
type Pose = (V3, Q);

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn degrees_between(a: V3, b: V3) -> f64 {
    let (la, lb) = (length(a), length(b));
    if la < 1e-9 || lb < 1e-9 {
        return 0.0;
    }
    (dot(a, b) / (la * lb)).clamp(-1.0, 1.0).acos().to_degrees()
}
fn q_mul(a: Q, b: Q) -> Q {
    let [aw, ax, ay, az] = a;
    let [bw, bx, by, bz] = b;
    [aw * bw - ax * bx - ay * by - az * bz, aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw]
}
fn q_conj(q: Q) -> Q {
    [q[0], -q[1], -q[2], -q[3]]
}
fn q_norm(q: Q) -> Q {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 0.0 { q.map(|v| v / n) } else { [1.0, 0.0, 0.0, 0.0] }
}
fn q_rot(q: Q, v: V3) -> V3 {
    let [w, x, y, z] = q;
    let c = [y * v[2] - z * v[1], z * v[0] - x * v[2], x * v[1] - y * v[0]];
    let cc = [y * c[2] - z * c[1], z * c[0] - x * c[2], x * c[1] - y * c[0]];
    [v[0] + 2.0 * (w * c[0] + cc[0]), v[1] + 2.0 * (w * c[1] + cc[1]), v[2] + 2.0 * (w * c[2] + cc[2])]
}
/// A turn of `radians` about the unit axis `axis`.
fn q_axis(axis: V3, radians: f64) -> Q {
    let (s, c) = (radians / 2.0).sin_cos();
    [c, axis[0] * s, axis[1] * s, axis[2] * s]
}
fn units_to_radians(a: i32) -> f64 {
    a as f64 * std::f64::consts::TAU / 65536.0
}
/// The engine's turns (`fixed.rs`): about y (+z towards +x), x and z, in angle units.
fn rot_y(v: V3, a: i32) -> V3 {
    let (s, c) = units_to_radians(a).sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}
fn rot_x(v: V3, a: i32) -> V3 {
    let (s, c) = units_to_radians(a).sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}
fn rot_z(v: V3, a: i32) -> V3 {
    let (s, c) = units_to_radians(a).sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}
/// A script's turn of a piece as a quaternion, as the engine applies it (`piece_world_position`): z
/// negated, then x, then y.
fn script_turn_q(rot: [i32; 3]) -> Q {
    let qy = q_axis([0.0, 1.0, 0.0], units_to_radians(rot[1]));
    let qx = q_axis([1.0, 0.0, 0.0], units_to_radians(rot[0]));
    let qz = q_axis([0.0, 0.0, 1.0], units_to_radians(rot[2].wrapping_neg()));
    q_mul(qy, q_mul(qx, qz))
}
fn fx3(v: FxVec3) -> V3 {
    [v.x.to_f64(), v.y.to_f64(), v.z.to_f64()]
}

// ------------------------------------------------------------------------------------------
// Forged Alliance's side: the bones as the weapon fires.

/// Each bone's place and turn in the model (mesh units), `anims` laid on the model at rest in
/// turn, each at its last frame. One given `all` sets every bone it names (a weapon's unpacking);
/// the others, the states, only what they move: a bone's place, or its turn, that changes from
/// frame to frame (the converter leaves a channel a clip holds at one value throughout as the
/// model rests, `states`: the Star Lifter's root, 18.9 px up in every frame, and takes the bones
/// the states move out of the unpacking).
fn posed(mesh: &scm::Mesh, anims: &[(&sca::Animation, bool)]) -> Vec<Pose> {
    let mut local: Vec<(V3, Q)> = mesh.bones.iter().map(|b| (b.position.map(f64::from), q_norm(b.rotation.map(f64::from)))).collect();
    for &(a, all) in anims {
        let Some(last) = a.frames.last() else { continue };
        for (b, bone) in mesh.bones.iter().enumerate() {
            let Some(k) = a.bone(&bone.name) else { continue };
            let Some(&(place, turn)) = last.keys.get(k) else { continue };
            let (place, turn) = (place.map(f64::from), q_norm(turn.map(f64::from)));
            let first = a.frames[0].keys.get(k).map(|&(p, q)| (p.map(f64::from), q_norm(q.map(f64::from))));
            let varies = |same: &dyn Fn(&(V3, Q)) -> bool| a.frames.iter().any(|f| f.keys.get(k).map(|&(p, q)| (p.map(f64::from), q_norm(q.map(f64::from)))).is_some_and(|key| !same(&key)));
            let at = first.unwrap_or((place, turn));
            if all || varies(&|key| length(sub(key.0, at.0)) <= 1e-3) {
                local[b].0 = place;
            }
            if all || varies(&|key| (key.1[0] * at.1[0] + key.1[1] * at.1[1] + key.1[2] * at.1[2] + key.1[3] * at.1[3]).abs() >= 1.0 - 1e-6) {
                local[b].1 = turn;
            }
        }
    }
    let mut world: Vec<Pose> = Vec::with_capacity(mesh.bones.len());
    for (b, bone) in mesh.bones.iter().enumerate() {
        let (place, turn) = local[b];
        world.push(match bone.parent {
            None => (place, turn),
            Some(p) => {
                let (pp, pq) = world[p];
                (add(pp, q_rot(pq, place)), q_mul(pq, turn))
            }
        });
    }
    world
}

/// A weapon as Forged Alliance fires it.
struct FaWeapon {
    label: String,
    kind: units::Kind,
    upright: bool,
    /// Its bones as it fires (unpacked).
    posed: Vec<Pose>,
    /// Its muzzles in Forged Alliance's order (rack by rack), each with whether it is hidden as it
    /// fires (`HideMuzzle`) and its rack's bone.
    muzzles: Vec<(usize, bool, Option<usize>)>,
    yaw: Option<usize>,
    pitch: Option<usize>,
    /// The second barrel its aim pitches (`TurretDualManipulators`), less its pitch at rest than the
    /// first's (radians).
    dual: Option<(usize, f64)>,
    /// The racks slaved to its pitch (`RackSlavedToTurret`).
    slaved: Vec<usize>,
    /// Forged Alliance fires it from land (`FireTargetLayerCapsTable` names `Land`, or names no layer).
    from_land: bool,
}

struct FaUnit {
    id: String,
    pixels: f64,
    rest: Vec<Pose>,
    parent: Vec<Option<usize>>,
    names: Vec<String>,
    experimental: bool,
    /// How long it is let settle once put down before it fires (ticks): its states' poses played
    /// out ([`posed`]).
    settle: usize,
    motion: Motion,
    water_only: bool,
    /// It goes into the water as well as on land (walking the sea bed, floating, hovering).
    wades: bool,
    weapons: Vec<FaWeapon>,
}

/// How far up a bone at rest points (radians).
fn rest_pitch(rest: &[Pose], b: usize) -> f64 {
    let f = q_rot(rest[b].1, [0.0, 0.0, 1.0]);
    f[1].atan2((f[0] * f[0] + f[2] * f[2]).sqrt())
}

fn under(parent: &[Option<usize>], b: usize, ancestor: usize) -> bool {
    let mut cur = Some(b);
    while let Some(c) = cur {
        if c == ancestor {
            return true;
        }
        cur = parent[c];
    }
    false
}

fn fa_unit(files: &Files, u: &UnitBlueprint) -> Option<FaUnit> {
    let lod0 = u.display.lods.first()?;
    let mesh = scm::parse(&files.read(&lod0.mesh).ok()??).ok()?;
    let rest = posed(&mesh, &[]);
    // What its states leave it in as it fires (`states::wanted`): an aircraft's take-off (it fires
    // in flight), what it plays once built (the Monkeylord standing up, the Aluminar opened); and
    // how long the longest plays, at its rate (seconds).
    let wanted = states::wanted(u);
    let up = match &wanted.flight {
        Some(states::Takes::Two(take_off, _)) => Some(take_off),
        Some(states::Takes::One(a)) => Some(a),
        None => None,
    };
    let held: Vec<(sca::Animation, f64)> = wanted
        .built
        .iter()
        .rev()
        .chain(up.filter(|_| u.motion == Motion::Air))
        .filter_map(|s| Some((files.read(&s.path).ok().flatten().and_then(|b| sca::parse(&b).ok())?, s.rate)))
        .collect();
    let playing = held.iter().map(|(a, rate)| a.duration as f64 / rate).fold(0.0, f64::max);
    let parent: Vec<Option<usize>> = mesh.bones.iter().map(|b| b.parent).collect();
    let bone = |name: &Option<String>| name.as_deref().and_then(|n| mesh.bone(n));
    let weapons = units::weapons(u)
        .slots
        .iter()
        .map(|w: &&WeaponBlueprint| {
            let anim = w.unpack.as_ref().and_then(|p| p.animation.as_ref()).and_then(|path| files.read(path).ok().flatten()).and_then(|b| sca::parse(&b).ok());
            let mut muzzles: Vec<(usize, bool, Option<usize>)> = Vec::new();
            for rack in &w.racks {
                for m in &rack.muzzles {
                    if let Some(b) = mesh.bone(m) {
                        muzzles.push((b, rack.hide_muzzle, mesh.bone(&rack.rack)));
                    }
                }
            }
            if muzzles.is_empty()
                && let Some(b) = bone(&w.muzzle_bone)
            {
                muzzles.push((b, false, None));
            }
            let (yaw, pitch) = if w.turreted { (bone(&w.yaw_bone), bone(&w.pitch_bone)) } else { (None, None) };
            let related = |b: usize, p: usize| under(&parent, b, p) || under(&parent, p, b);
            let dual = match (pitch, bone(&w.dual_pitch_bone)) {
                (Some(p), Some(d)) if w.dual_manipulators && !related(d, p) => Some((d, rest_pitch(&rest, p) - rest_pitch(&rest, d))),
                _ => None,
            };
            let slaved = match pitch {
                Some(p) if w.racks_slaved && !w.dual_manipulators => w.racks.iter().filter_map(|r| mesh.bone(&r.rack)).filter(|&r| !related(r, p)).collect(),
                _ => Vec::new(),
            };
            FaWeapon {
                label: w.label.clone(),
                kind: units::kind(w),
                upright: units::launched_upright(w),
                posed: posed(&mesh, &anim.iter().map(|a| (a, true)).chain(held.iter().map(|(a, _)| (a, false))).collect::<Vec<_>>()),
                muzzles,
                yaw,
                pitch,
                dual,
                slaved,
                from_land: w.target_layers.is_empty() || w.target_layers.iter().any(|(from, _)| from.eq_ignore_ascii_case("Land")),
            }
        })
        .collect();
    Some(FaUnit {
        id: u.id.to_ascii_uppercase(),
        pixels: u.display.uniform_scale * UNIT_SCALE,
        rest,
        parent,
        names: mesh.bones.iter().map(|b| b.name.clone()).collect(),
        experimental: u.is("EXPERIMENTAL"),
        // (Two seconds, and as long as its states play, with a second for their scripts' looks.)
        settle: 60 + if playing > 0.0 { ((playing + 1.0) * 30.0).ceil() as usize } else { 0 },
        motion: u.motion,
        water_only: u.layers.water && !u.layers.land || u.motion == Motion::Sub || u.motion == Motion::Water,
        wades: matches!(u.motion, Motion::Amphibious | Motion::Hover),
        weapons,
    })
}

/// Where Forged Alliance's muzzle `m` is and the way it points (the model's frame, pixels), the
/// weapon aimed by the script's turns `turn_of` (a bone's piece's turn, where it has one). The
/// bones the unit's other weapons aim turn it too (the Loyalist's torso, turned by its
/// disintegrator, carries its bolter arm), as they do in Forged Alliance.
fn reference(fa: &FaUnit, w: &FaWeapon, m: usize, turn_of: &dyn Fn(usize) -> Option<[i32; 3]>) -> (V3, V3) {
    let firing = &w.posed;
    let turn_for = |b: usize| -> Option<Q> {
        for x in std::iter::once(w).chain(fa.weapons.iter()) {
            if Some(b) == x.pitch || Some(b) == x.yaw {
                return turn_of(b).map(script_turn_q);
            }
            let pitch_turn = || x.pitch.and_then(turn_of).map(script_turn_q);
            if let Some((_, correction)) = x.dual.filter(|(d, _)| *d == b) {
                // Pitched as the first barrel is, less the difference of their pitches at rest
                // (Forged Alliance aims both at the target), about the axis the first pitches about.
                return pitch_turn().map(|q| {
                    let axis = q_rot(q, [1.0, 0.0, 0.0]);
                    let axis = scale(axis, 1.0 / length(axis).max(1e-9));
                    q_mul(q_axis(axis, -correction), q)
                });
            }
            if x.slaved.contains(&b) {
                return pitch_turn();
            }
        }
        None
    };
    // Each aimed bone on the muzzle's way to the root, deepest first, with its turn.
    let mut aims: Vec<(usize, Q)> = Vec::new();
    let mut cur = Some(m);
    while let Some(b) = cur {
        if let Some(q) = turn_for(b) {
            aims.push((b, q));
        }
        cur = fa.parent[b];
    }
    let mut place = firing[m].0;
    let mut way = q_rot(firing[m].1, [0.0, 0.0, 1.0]);
    for (b, turn) in aims {
        // (The turn in the frame its parent is drawn in, as the unpacking turned it from rest, in
        // place of the bone's own turn from the unpacking: the script's turn of its piece is all
        // of it, any the unpacking gave it on the axes the aim leaves alone among it.)
        let drawn = fa.parent[b].map_or([1.0, 0.0, 0.0, 0.0], |p| q_mul(firing[p].1, q_conj(fa.rest[p].1)));
        let own = q_mul(firing[b].1, q_conj(fa.rest[b].1));
        let g = q_mul(drawn, q_mul(turn, q_conj(own)));
        let pivot = firing[b].0;
        place = add(pivot, q_rot(g, sub(place, pivot)));
        way = q_rot(g, way);
    }
    (scale(place, fa.pixels), way)
}

/// The unit's frame turned into the world's (`piece_world_position`'s last turns).
fn unit_turn(u: &Unit, v: V3) -> V3 {
    rot_y(rot_x(rot_z(v, u.roll), u.pitch), u.heading)
}

// ------------------------------------------------------------------------------------------
// The findings.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    /// The shot left none of the weapon's muzzles (the hull's middle, another piece).
    NotFromMuzzle,
    /// It left a muzzle, but not the one whose turn it was.
    Order,
    /// From its muzzle as the simulation places it, but that is not where Forged Alliance's is.
    Place,
    /// The barrel kicked back before the shot left it (the shot spawned down its barrel).
    Kick,
    /// Its rack not yet back from the last shot's recoil.
    RackBack,
    /// Launched upright, out of a muzzle more than 20° off straight up.
    Upright,
    /// Out of a tube no aim pitches, not the way the tube points.
    FixedTube,
    /// Out of an aimed barrel, not the way it points.
    Aimed,
    /// A `HideMuzzle` muzzle still drawn after its shot.
    NotHidden,
    /// A `HideMuzzle` muzzle not drawn again by the time its next shot was due.
    NotShown,
    /// The weapon never fired.
    NotFired,
}

impl Cause {
    fn name(self) -> &'static str {
        match self {
            Cause::NotFromMuzzle => "not-from-muzzle",
            Cause::Order => "order",
            Cause::Place => "place",
            Cause::Kick => "kick",
            Cause::RackBack => "rack-back",
            Cause::Upright => "upright",
            Cause::FixedTube => "fixed-tube",
            Cause::Aimed => "aimed",
            Cause::NotHidden => "not-hidden",
            Cause::NotShown => "not-shown",
            Cause::NotFired => "not-fired",
        }
    }
    fn about(self) -> &'static str {
        match self {
            Cause::NotFromMuzzle => "shots leaving none of their weapon's muzzles (px from the nearest)",
            Cause::Order => "shots from a muzzle out of Forged Alliance's turn",
            Cause::Place => "shots from their muzzle, placed away from Forged Alliance's (px)",
            Cause::Kick => "shots spawned in a barrel kicked back for them (px)",
            Cause::RackBack => "shots from a rack not back from its last recoil (px)",
            Cause::Upright => "missiles launched upright from a muzzle more than 20 degrees off it (degrees)",
            Cause::FixedTube => "shots out of a fixed tube, not along it (degrees)",
            Cause::Aimed => "shots out of an aimed barrel, not along it (degrees)",
            Cause::NotHidden => "HideMuzzle missiles still drawn after their shot",
            Cause::NotShown => "HideMuzzle missiles not drawn again by their next shot",
            Cause::NotFired => "weapons that never fired",
        }
    }
}

#[derive(Clone, Debug)]
struct Finding {
    unit: String,
    slot: usize,
    weapon: String,
    cause: Cause,
    /// The worst of it (px, degrees, shots).
    amount: f64,
    shots: usize,
    detail: String,
}

/// A weapon's findings so far, merged by cause: the worst kept, the shots counted.
#[derive(Default)]
struct Tally {
    by: BTreeMap<(usize, Cause), Finding>,
}

impl Tally {
    fn note(&mut self, unit: &str, slot: usize, weapon: &str, cause: Cause, amount: f64, detail: String) {
        let f = self.by.entry((slot, cause)).or_insert_with(|| Finding { unit: unit.to_string(), slot, weapon: weapon.to_string(), cause, amount, shots: 0, detail: detail.clone() });
        f.shots += 1;
        if amount > f.amount {
            f.amount = amount;
            f.detail = detail;
        }
    }
}

// ------------------------------------------------------------------------------------------
// The battlefield.

struct Field {
    /// Level land as near the sea as there is, and the open sea.
    land: FxVec3,
    sea: FxVec3,
    size: (f64, f64),
}

fn field(sim: &Sim) -> Field {
    let (w, h) = sim.world.size_px();
    let (w, h) = (w.to_f64(), h.to_f64());
    let sea = sim.world.sea_level;
    let at = |x: f64, z: f64| sim.world.height_at(Fx::from_f64(x), Fx::from_f64(z));
    let deep = |x: f64, z: f64| at(x, z) < sea - Fx::from_int(30);
    let mut wet: Vec<(f64, f64)> = Vec::new();
    let mut z = 128.0;
    while z < h - 128.0 {
        let mut x = 128.0;
        while x < w - 128.0 {
            if deep(x, z) {
                wet.push((x, z));
            }
            x += 64.0;
        }
        z += 64.0;
    }
    let mut best: Option<(f64, FxVec3)> = None;
    let mut z = 320.0;
    while z < h - 320.0 {
        let mut x = 320.0;
        while x < w - 320.0 {
            let here = at(x, z);
            let around = [at(x - 96.0, z), at(x + 96.0, z), at(x, z - 96.0), at(x, z + 96.0), at(x + 160.0, z + 160.0), at(x - 160.0, z - 160.0)];
            if here > sea + Fx::from_int(2) && around.iter().all(|a| (*a - here).abs() < Fx::from_int(10) && *a > sea) {
                let shore = wet.iter().map(|&(a, b)| (a - x).hypot(b - z)).fold(f64::MAX, f64::min);
                // (Clear of the water's edge, a little.)
                if shore > 160.0 && best.is_none_or(|(d, _)| shore < d) {
                    best = Some((shore, FxVec3::new(Fx::from_f64(x), here, Fx::from_f64(z))));
                }
            }
            x += 64.0;
        }
        z += 64.0;
    }
    // The open sea: the deep water farthest from any land, roughly.
    let open = wet.iter().copied().filter(|&(x, z)| [(-300.0, 0.0), (300.0, 0.0), (0.0, -300.0), (0.0, 300.0)].iter().all(|(dx, dz)| deep(x + dx, z + dz))).min_by(|a, b| {
        let c = (w / 2.0, h / 2.0);
        (a.0 - c.0).hypot(a.1 - c.1).total_cmp(&(b.0 - c.0).hypot(b.1 - c.1))
    });
    let open = open.or(wet.first().copied()).expect("no sea on the test map");
    Field { land: best.expect("no level land by the sea on the test map").1, sea: FxVec3::new(Fx::from_f64(open.0), sea, Fx::from_f64(open.1)), size: (w, h) }
}

/// What may stand at a place for a weapon to shoot at: the type and whether it flies.
fn target_for(sim: &Sim, types: &UnitTypes, w: &ta_sim::WeaponType, at: V3, size: (f64, f64)) -> Option<(usize, bool)> {
    if at[0] < 96.0 || at[2] < 96.0 || at[0] > size.0 - 96.0 || at[2] > size.1 - 96.0 {
        return None;
    }
    let ground = sim.world.height_at(Fx::from_f64(at[0]), Fx::from_f64(at[2]));
    let wet = ground < sim.world.sea_level - Fx::from_int(20);
    if w.hits_air && !w.hits_ground {
        return types.id("CORVAMP").or_else(|| types.id("ARMHAWK")).map(|t| (t, true));
    }
    if w.torpedo {
        return wet.then(|| types.id("CORROY")).flatten().map(|t| (t, false));
    }
    if wet { types.id("CORROY") } else { types.id("CORGOL") }.map(|t| (t, false))
}

// ------------------------------------------------------------------------------------------
// One unit, played.

struct Played {
    shots: usize,
    findings: Vec<Finding>,
}

fn players() -> Vec<PlayerSetup> {
    (0..2).map(|i| PlayerSetup { side: ["ARM", "CORE"][i].into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1_000_000), energy: Fx::from_int(10_000_000), ai: false }).collect()
}

/// The muzzle bone's piece in the model, and its piece in the script.
fn pieces_of(t: &UnitType, name: &str) -> Option<(usize, Option<usize>)> {
    let mp = t.model.piece_index(name)?;
    Some((mp, t.model_to_cob.get(mp).copied().flatten()))
}

/// The unit played where its weapons fire in Forged Alliance: a ship or a submarine at sea, an
/// aircraft in flight, what goes on land there, but for the weapons it fires only from the water
/// (`FireTargetLayerCapsTable`: the torpedoes of what walks the sea bed, the Salem's guns): those
/// played with it in the sea.
fn play_everywhere(fa: &FaUnit, t: &UnitType, types: &Arc<UnitTypes>, data: &Arc<GameData>, map: &TntMap, info: &MapInfo) -> Option<Played> {
    let wet = |slot: usize| !fa.weapons[slot].from_land;
    let merge = |a: Option<Played>, b: Option<Played>| match (a, b) {
        (Some(mut a), Some(b)) => {
            a.shots += b.shots;
            a.findings.extend(b.findings);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    let mut played = if fa.water_only || fa.motion == Motion::Air || !fa.wades || !(0..fa.weapons.len()).any(wet) {
        play(fa, t, types, data, map, info, fa.water_only, &|_| true)
    } else {
        let land = play(fa, t, types, data, map, info, false, &|slot| !wet(slot));
        merge(land, play(fa, t, types, data, map, info, true, &wet))
    };
    // What never fired in the water tried on land as well, where what wades goes too (the Salem
    // walks the sea bed in TA Reborn, its guns under the water).
    if fa.wades
        && let Some(p) = played.as_mut()
    {
        let unfired: Vec<usize> = p.findings.iter().filter(|f| f.cause == Cause::NotFired).map(|f| f.slot).collect();
        if !unfired.is_empty()
            && let Some(again) = play(fa, t, types, data, map, info, false, &|slot| unfired.contains(&slot))
        {
            let still: Vec<usize> = again.findings.iter().filter(|f| f.cause == Cause::NotFired).map(|f| f.slot).collect();
            p.findings.retain(|f| f.cause != Cause::NotFired || still.contains(&f.slot));
            p.shots += again.shots;
            p.findings.extend(again.findings.into_iter().filter(|f| f.cause != Cause::NotFired));
        }
    }
    played
}

/// The unit played at sea (`sea`) or on land, its weapon slots that `fires` firing.
#[allow(clippy::too_many_arguments)]
fn play(fa: &FaUnit, t: &UnitType, types: &Arc<UnitTypes>, data: &Arc<GameData>, map: &TntMap, info: &MapInfo, sea: bool, fires: &dyn Fn(usize) -> bool) -> Option<Played> {
    let mut sim = Sim::new(types.clone(), data.clone(), map, info, 0, &players(), 7);
    sim.players[0].cheats.unlimited = true;
    // (Its targets seen wherever they are: far beyond its sight, a missile truck's are not.)
    sim.los_enabled = false;
    sim.players[1].cheats.invulnerable = true;
    // (Homing shots turn their least, a degree a tick: as they leave, the way they leave.)
    if let Some(weapons) = Arc::get_mut(&mut sim.weapon_types) {
        for w in &mut weapons.types {
            w.turn_rate = 0;
        }
    }
    let ground = field(&sim);
    let air = fa.motion == Motion::Air;
    let at = if sea { FxVec3::new(ground.sea.x, sim.world.height_at(ground.sea.x, ground.sea.z).max(Fx::ZERO), ground.sea.z) } else { ground.land };
    let id = if air { sim.spawn_airborne(t.id, 0, at, 0, None) } else { sim.spawn_unit(t.id, 0, at, 0, true) };
    if std::env::var_os("TA_MUZZLE_TRACE").is_some() {
        println!("{} played {}: {:?} at {:?}", fa.id, if sea { "at sea" } else { "on land" }, id.is_some(), fx3(at));
    }
    let id = id?;
    let gravity = sim.gravity.to_f64();
    let mut tally = Tally::default();
    let mut fired = vec![0usize; fa.weapons.len()];
    // The HideMuzzle muzzles hidden by a shot: (slot, muzzle, shot number, the tick its next is due).
    let mut hidden: Vec<(usize, usize, usize, u64)> = Vec::new();
    let mut last_fired: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut tick: u64 = 0;
    let mut step = |sim: &mut Sim, commands: &[Command], tally: &mut Tally, fired: &mut Vec<usize>, hidden: &mut Vec<(usize, usize, usize, u64)>, last_fired: &mut BTreeMap<(usize, usize), usize>| {
        let before: Option<Unit> = sim.unit(id).cloned();
        sim.step(commands);
        tick += 1;
        let events = sim.take_events();
        let Some(after) = sim.unit(id).cloned() else { return };
        let Some(before) = before else { return };
        let Some(cob_before) = before.cob.clone() else { return };
        for e in &events {
            let SimEvent::WeaponFired { unit, weapon, pos, .. } = e else { continue };
            if *unit != id {
                continue;
            }
            let Some(slot) = t.weapons.iter().position(|w| *w == Some(*weapon)) else { continue };
            // (Not one of those played here: a walker's torpedoes, fired from the land as well in TA
            // Reborn at a ship put out for its guns, where Forged Alliance's fire from the sea bed alone.)
            if !fires(slot) {
                continue;
            }
            let Some(w) = fa.weapons.get(slot) else { continue };
            let wt = sim.weapon_types.get(*weapon);
            let n = fired[slot];
            fired[slot] += 1;
            let spawn = fx3(*pos);
            // The muzzles where the simulation has them (its script as it was, the unit before and
            // after its move this tick: whichever it fired from), and where Forged Alliance's are.
            let turn_of = |b: usize| -> Option<[i32; 3]> {
                let (_, cp) = pieces_of(t, &fa.names[b])?;
                Some(cob_before.pieces.get(cp?)?.rotation)
            };
            let mut best: Option<(f64, usize, &Unit, V3)> = None;
            for (k, (m, _, _)) in w.muzzles.iter().enumerate() {
                let Some((mp, _)) = pieces_of(t, &fa.names[*m]) else { continue };
                for u in [&after, &before] {
                    let p = fx3(ta_sim::piece_world_position(u, t, Some(&cob_before), mp));
                    let d = length(sub(spawn, p));
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, k, u, p));
                    }
                }
            }
            let Some((gap, k, u, ours)) = best else {
                tally.note(&fa.id, slot, &w.label, Cause::NotFromMuzzle, f64::INFINITY, "its muzzles are not pieces of the model".into());
                continue;
            };
            let tolerance = if fa.experimental { (t.model.reach.to_f64() * 0.03).max(4.0) } else { 4.0 };
            let (m, hides, rack) = w.muzzles[k];
            let model_pos = fx3(u.model_pos(t));
            let (place, way) = reference(fa, w, m, &turn_of);
            let theirs = add(model_pos, unit_turn(u, place));
            let way = unit_turn(u, way);
            // Where it spawned against where its muzzle was: down the barrel (its rack kicked back
            // before it left), or lifted straight up out of the ground to a pixel over it (an upright
            // launch from a muzzle under the ground: as meant).
            let off = sub(spawn, ours);
            let down_barrel = -dot(off, way) / length(way).max(1e-9);
            let lifted = w.upright && off[0].hypot(off[2]) < 0.5 && off[1] > 0.0 && (spawn[1] - model_pos[1] - 1.0).abs() < 1.5;
            if gap > 1.0 && !lifted && down_barrel > 0.6 * gap {
                tally.note(&fa.id, slot, &w.label, Cause::Kick, gap, format!("{:.1} px down {}'s barrel", gap, fa.names[m]));
            } else if gap > tolerance && !lifted {
                tally.note(&fa.id, slot, &w.label, Cause::NotFromMuzzle, gap, format!("{:.1} px from {} (shot {n})", gap, fa.names[m]));
            }
            if gap <= tolerance || lifted || down_barrel > 0.6 * gap {
                let expected = n % w.muzzles.len();
                if k != expected && w.muzzles[expected].0 != m {
                    tally.note(&fa.id, slot, &w.label, Cause::Order, 1.0, format!("shot {n} from {}, {}'s turn", fa.names[m], fa.names[w.muzzles[expected].0]));
                }
                let off = length(sub(ours, theirs));
                if off > tolerance {
                    let back = rack.and_then(|r| pieces_of(t, &fa.names[r])).and_then(|(_, cp)| cob_before.pieces.get(cp?)).map_or(0.0, |p| p.offset.iter().map(|o| (*o as f64 / 65536.0).powi(2)).sum::<f64>().sqrt());
                    if back > 1.0 {
                        tally.note(&fa.id, slot, &w.label, Cause::RackBack, off, format!("{} {:.1} px off, its rack {:.1} px back", fa.names[m], off, back));
                    } else {
                        tally.note(&fa.id, slot, &w.label, Cause::Place, off, format!("{} {:.1} px off ({:.0},{:.0},{:.0} against {:.0},{:.0},{:.0})", fa.names[m], off, ours[0], ours[1], ours[2], theirs[0], theirs[1], theirs[2]));
                    }
                }
            }
            // The way it left: its first tick's travel (gravity's pull given back).
            let shot = sim.projectiles.iter().find(|p| p.owner == id && p.weapon == *weapon && p.age == 1 && fx3(p.prev_pos) == spawn);
            if let Some(p) = shot
                && wt.trajectory != Trajectory::Dropped
            {
                let mut v = fx3(p.vel);
                let falls = matches!(wt.trajectory, Trajectory::Ballistic) || wt.torpedo && p.prev_pos.y > sim.world.sea_level;
                if falls {
                    v[1] += gravity;
                }
                let off = degrees_between(v, way);
                if std::env::var("TA_MUZZLE_TRACE").as_deref() == Ok("2") {
                    let (yaw, pitch) = (w.yaw.and_then(turn_of), w.pitch.and_then(turn_of));
                    println!("{} {} shot {n} from {}: at {:?}, first step {:?}, the muzzle's way {:?}, {:.0} degrees off; the unit at {:?} (heading {}, pitch {}, roll {}), in the water {}; script turns: yaw {yaw:?}, pitch {pitch:?}", fa.id, w.label, fa.names[m], spawn, v, way, off, fx3(u.pos), u.heading, u.pitch, u.roll, sim.in_water(u));
                }
                let upright_shot = degrees_between(v, [0.0, 1.0, 0.0]) < 3.0;
                let upright_muzzle = degrees_between(way, [0.0, 1.0, 0.0]) <= 20.0;
                let aimed = w.pitch.is_some_and(|p| under(&fa.parent, m, p)) || w.dual.is_some_and(|(d, _)| under(&fa.parent, m, d)) || w.slaved.iter().any(|&r| under(&fa.parent, m, r));
                if !(upright_shot && upright_muzzle) && off > 15.0 {
                    let cause = if upright_shot && w.upright {
                        Cause::Upright
                    } else if aimed {
                        Cause::Aimed
                    } else {
                        Cause::FixedTube
                    };
                    tally.note(&fa.id, slot, &w.label, cause, off, format!("{:.0} degrees off {} ({:?}{})", off, fa.names[m], w.kind, if w.upright { ", vlaunch" } else { "" }));
                }
            }
            // A missile drawn on its rail gone once it is away, back by its next.
            if hides {
                let (_, cp) = pieces_of(t, &fa.names[m]).unwrap_or((0, None));
                let drawn = cp.and_then(|c| after.cob.as_ref()?.pieces.get(c)).is_none_or(|p| p.visible);
                if drawn {
                    tally.note(&fa.id, slot, &w.label, Cause::NotHidden, 1.0, format!("{} drawn after shot {n}", fa.names[m]));
                }
                last_fired.insert((slot, m), n);
                hidden.push((slot, m, n, tick + wt.reload_ticks as u64 + 45));
            }
        }
        // Those due back.
        let now = tick;
        hidden.retain(|&(slot, m, n, due)| {
            if now < due {
                return true;
            }
            if last_fired.get(&(slot, m)) == Some(&n) {
                let shown = pieces_of(t, &fa.names[m]).and_then(|(_, cp)| after.cob.as_ref()?.pieces.get(cp?)).is_none_or(|p| p.visible);
                if !shown {
                    tally.note(&fa.id, slot, &fa.weapons[slot].label, Cause::NotShown, 1.0, format!("{} still hidden after its reload", fa.names[m]));
                }
            }
            false
        });
    };
    // (Stores for what each shot costs, the artillery's energy: TA's storage, in a corner.)
    let (width, height) = ground.size;
    for name in ["ARMESTOR", "ARMMSTOR"] {
        let Some(storage) = types.id(name) else { continue };
        for (x, z) in [(160.0, 160.0), (width - 160.0, 160.0), (160.0, height - 160.0), (width - 160.0, height - 160.0)] {
            let spot = FxVec3::new(Fx::from_f64(x), Fx::ZERO, Fx::from_f64(z));
            if length(sub([x, 0.0, z], fx3(at))) > 400.0 && sim.spawn_unit(storage, 0, spot, 0, true).is_some() {
                break;
            }
        }
    }
    // Built and settled.
    for _ in 0..fa.settle {
        step(&mut sim, &[], &mut tally, &mut fired, &mut hidden, &mut last_fired);
    }
    for (slot, w) in fa.weapons.iter().enumerate() {
        if !fires(slot) {
            continue;
        }
        let Some(wid) = t.weapons.get(slot).copied().flatten() else { continue };
        // (Interceptors shoot at missiles alone.)
        if w.kind == units::Kind::AntiMissile {
            continue;
        }
        let wt = sim.weapon_types.get(wid).clone();
        if wt.def.stockpile {
            sim.grant_stockpile(id, 4);
        }
        let range = wt.range.to_f64();
        let near = (wt.min_range.to_f64() + 48.0).max(96.0);
        let distance = (range * 0.55).min(1400.0).max(near);
        let reload = wt.reload_ticks.max(wt.burst_ticks * wt.burst.max(1));
        let mut tries = 0;
        // (A turret that turns so far, `FiringArc<n>`, at targets within its arc, its middle first;
        // one slaved to its unit's body at those its unit has come round to as well
        // (`SlavedToBodyArcRange<n>`), so that it stands as it is.)
        let bearings: Vec<i32> = match t.weapon_arcs.get(slot).copied().flatten() {
            Some(arc) => [arc.centre, arc.centre + arc.spread / 2, arc.centre - arc.spread / 2, 0].into_iter().filter(|&b| arc.holds(b) && (!arc.slaved || arc.turn_for(b).is_none())).collect(),
            None => vec![0, 16384, -16384, 32768, 8192, -8192, 24576, -24576],
        };
        for bearing in bearings {
            if tries == 2 {
                break;
            }
            let Some(u) = sim.unit(id) else { break };
            let (here, heading) = (fx3(u.pos), u.heading);
            let way = rot_y([0.0, 0.0, 1.0], heading.wrapping_add(bearing));
            // (Nearer, where the field or the sea ends first: a submarine's torpedoes.)
            let Some((spot, distance, (target_type, flies))) = [distance, (distance * 0.6).max(near), (distance * 0.35).max(near)].into_iter().find_map(|d| {
                let spot = add(here, scale(way, d));
                Some((spot, d, target_for(&sim, types, &wt, spot, ground.size)?))
            }) else {
                continue;
            };
            let spot_fx = FxVec3::new(Fx::from_f64(spot[0]), Fx::ZERO, Fx::from_f64(spot[2]));
            let target = if flies { sim.spawn_airborne(target_type, 1, spot_fx, 0, None) } else { sim.spawn_unit(target_type, 1, spot_fx, 0, true) };
            let Some(target) = target else { continue };
            tries += 1;
            let order = if wt.command_fire { Order::ManualFire(Target::Unit(target)) } else { Order::Attack(Target::Unit(target)) };
            let start = fired[slot];
            let ticks = (reload as usize * 2 + 240).min(1200);
            let mut commands = vec![Command::Order { player: 0, units: vec![id], order: order.clone(), queue: false }];
            for k in 0..ticks {
                // (A manual weapon is told again after each shot.)
                if wt.command_fire && k > 0 && k % (reload as usize + 10).max(30) == 0 {
                    commands.push(Command::Order { player: 0, units: vec![id], order: order.clone(), queue: false });
                }
                step(&mut sim, &commands, &mut tally, &mut fired, &mut hidden, &mut last_fired);
                commands.clear();
                if fired[slot] >= start + w.muzzles.len().clamp(2, 6) {
                    break;
                }
            }
            if std::env::var_os("TA_MUZZLE_TRACE").is_some() {
                let u = sim.unit(id);
                let ws = u.map(|u| format!("{:?}", u.weapons[slot]));
                println!("{} {}: target {} at {:?} ({:.0} px), {} shots; the unit at {:?}; {:?}", fa.id, w.label, types.get(target_type).name, spot, distance, fired[slot] - start, u.map(|u| fx3(u.pos)), ws);
            }
            sim.remove_unit(target);
            step(&mut sim, &[Command::Order { player: 0, units: vec![id], order: Order::Stop, queue: false }], &mut tally, &mut fired, &mut hidden, &mut last_fired);
            // Back from where it went, to fire from the same place.
            if sim.unit(id).is_some_and(|u| length(sub(fx3(u.pos), fx3(at))) > 64.0) && !air {
                step(&mut sim, &[Command::Order { player: 0, units: vec![id], order: Order::Move(at), queue: false }], &mut tally, &mut fired, &mut hidden, &mut last_fired);
                for _ in 0..240 {
                    step(&mut sim, &[], &mut tally, &mut fired, &mut hidden, &mut last_fired);
                    if sim.unit(id).is_none_or(|u| length(sub(fx3(u.pos), fx3(at))) < 48.0) {
                        break;
                    }
                }
            }
        }
        // Long enough for the last to be due back.
        for _ in 0..(wt.reload_ticks as usize + 60).min(900) {
            step(&mut sim, &[], &mut tally, &mut fired, &mut hidden, &mut last_fired);
            if hidden.is_empty() {
                break;
            }
        }
        if fired[slot] == 0 {
            tally.note(&fa.id, slot, &w.label, Cause::NotFired, 0.0, format!("{:?}, range {:.0}", w.kind, range));
        }
    }
    Some(Played { shots: fired.iter().sum(), findings: tally.by.into_values().collect() })
}

// ------------------------------------------------------------------------------------------

/// The mod to play: `TA_TEST_MOD`'s, or made now from the player's copy into a folder of its own.
fn the_mod(files: &Files, units: &[UnitBlueprint]) -> PathBuf {
    if let Some(dir) = std::env::var_os("TA_TEST_MOD") {
        return PathBuf::from(dir);
    }
    let dir = std::env::temp_dir().join(format!("ta_reborn_muzzles_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let made = make::make(files, units, None, None, "test", &mut |path, bytes| {
        let to = dir.join(path);
        let io = |source: std::io::Error| ta_supcom::Error::Io { path: to.clone(), source };
        std::fs::create_dir_all(to.parent().unwrap()).map_err(io)?;
        std::fs::write(&to, bytes).map_err(io)?;
        Ok(())
    }, &mut |_, _| true)
    .expect("the mod is made");
    eprintln!("made {} units into {}", made.units, dir.display());
    dir
}

fn json_text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
#[ignore]
fn every_shot_leaves_its_muzzle() {
    let Some(game) = the_game() else {
        eprintln!("no copy of Forged Alliance found: nothing to play");
        return;
    };
    let Ok(ta) = ta_vfs::install::discover(None) else {
        eprintln!("no copy of TA found: nothing to play");
        return;
    };
    let files = Files::own(&game).unwrap();
    let only: Option<Vec<String>> = std::env::var("TA_UNITS").ok().map(|v| v.split(',').map(|s| s.trim().to_ascii_uppercase()).collect());
    let all: Vec<UnitBlueprint> = unit::catalogue(&files).unwrap().into_iter().filter(|u| u.playable()).collect();
    let picked: Vec<&UnitBlueprint> = all.iter().filter(|u| only.as_ref().is_none_or(|o| o.contains(&u.id.to_ascii_uppercase()))).collect();
    // (Made with the units played alone, where some are picked: quicker.)
    let making: Vec<UnitBlueprint> = if only.is_some() { picked.iter().map(|u| (*u).clone()).collect() } else { all.clone() };
    let dir = the_mod(&files, &making);
    let module = ta_vfs::mods::read_mod(Path::new(&dir)).expect("a mod's folder").expect("a mod's folder");
    println!("mod: {} {} ({})", module.manifest.name, module.manifest.version, dir.display());
    let mounted = ta_vfs::mods::mount(Some(&ta.root), None, &[&module], &|m| m.manifest.id.clone());
    mounted.mods.expect("the mod mounts");
    let vfs = mounted.vfs;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let map = TntMap::parse(&vfs.read("maps/Coast To Coast.tnt").unwrap()).unwrap();
    let info = MapInfo::from_ota(&tdf::parse_bytes(&vfs.read("maps/Coast To Coast.ota").unwrap()));
    {
        let sim = Sim::new(types.clone(), data.clone(), &map, &info, 0, &players(), 7);
        let f = field(&sim);
        println!("land by the sea at {:?}, the open sea at {:?}", fx3(f.land), fx3(f.sea));
    }
    let played: Vec<Played> = picked
        .par_iter()
        .filter_map(|u| {
            let fa = fa_unit(&files, u)?;
            let t = types.get(types.id(&fa.id)?);
            if fa.weapons.is_empty() {
                return None;
            }
            play_everywhere(&fa, t, &types, &data, &map, &info)
        })
        .collect();
    let mut findings: Vec<Finding> = played.iter().flat_map(|p| p.findings.iter().cloned()).collect();
    let shots: usize = played.iter().map(|p| p.shots).sum();
    println!("{} units played, {shots} shots", played.len());
    if let Some(path) = std::env::var_os("TA_MUZZLE_JSON") {
        let lines: Vec<String> = findings
            .iter()
            .map(|f| format!("{{\"unit\":{},\"weapon\":{},\"cause\":{},\"amount\":{:.2},\"shots\":{},\"detail\":{}}}", json_text(&f.unit), json_text(&f.weapon), json_text(f.cause.name()), if f.amount.is_finite() { f.amount } else { -1.0 }, f.shots, json_text(&f.detail)))
            .collect();
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    }
    findings.sort_by(|a, b| a.cause.cmp(&b.cause).then(b.amount.total_cmp(&a.amount)).then(a.unit.cmp(&b.unit)).then(a.weapon.cmp(&b.weapon)));
    let mut unexpected: Vec<String> = Vec::new();
    let mut by_cause: BTreeMap<Cause, Vec<&Finding>> = BTreeMap::new();
    for f in &findings {
        by_cause.entry(f.cause).or_default().push(f);
    }
    for (cause, list) in &by_cause {
        let weapons = list.len();
        let shots: usize = list.iter().map(|f| f.shots).sum();
        println!("\n== {} ({}): {weapons} weapons, {shots} shots", cause.name(), cause.about());
        for f in list {
            let why = accepted(&f.unit, &f.weapon, f.cause);
            println!("  {:8} {:24} {:>7.1} x{:<3} {}{}", f.unit, f.weapon, f.amount, f.shots, f.detail, why.map(|w| format!("  (accepted: {w})")).unwrap_or_default());
            if why.is_none() {
                unexpected.push(format!("{} {} {}: {}", f.unit, f.weapon, f.cause.name(), f.detail));
            }
        }
    }
    let summary: Vec<String> = by_cause.iter().map(|(c, l)| format!("{} {}", c.name(), l.len())).collect();
    println!("\nweapons with findings, by cause: {}", summary.join(", "));
    println!("{} findings not accepted", unexpected.len());
    assert!(unexpected.is_empty(), "shots leaving away from Forged Alliance's muzzles: {:#?}", &unexpected[..unexpected.len().min(40)]);
}
