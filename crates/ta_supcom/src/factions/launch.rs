//! Which way each muzzle sends its shots off: TA Reborn's `[LAUNCHDIRECTIONS]` (docs/MODDING.md),
//! a piece and the way it points at rest in the unit's frame; the engine turns it by the script's
//! turns of the piece and all above it (an unpacking's among them) and by the unit's pose as the
//! shot leaves, and sends the shot off along it (a missile launched upright climbing along it, a
//! homing shot coming round onto its target from there).
//!
//! Forged Alliance makes every projectile at its muzzle bone, moving along the bone's z axis
//! (`CreateProjectileAtMuzzle`): a turret's barrel aimed at its target sends it at the target, a
//! rail or a tube fixed to the hull sends it the way the rail points, and a homing shot turns onto
//! its target from there. TA's engine sends every shot at its target (a vertical launch straight
//! up) whichever way its muzzle points; a key is written where that is not what Forged Alliance
//! shows:
//!
//! - a missile its weapon launches upright (`units::launched_upright`: TA's `vlaunch`) out of a
//!   muzzle pointing more than 20° off straight up as it fires (unpacked, where its weapon
//!   unpacks): the Cybran Viper's and the Aeon Evensong's tilted rails, a launcher raised for a
//!   missile truck's salvo; one pointing within 20° of straight up (a silo's, a deck hatch's) goes
//!   on climbing straight up, as TA's do;
//! - a homing shot (a missile, a torpedo, an anti-air missile) out of a muzzle no turret pitches
//!   (a tube fixed to the hull: the Monkeylord's torpedo and anti-air tubes on its back, the
//!   Megalith's, the battleships' and destroyers' torpedo tubes along their sides). The engine
//!   takes a torpedo's from a unit in the water alone: the walkers' fire theirs from the sea bed.
//!
//! Not: a barrel a turret pitches (the shot leaves along the aimed barrel: the engine's own aim),
//! a shot that does not home (it would miss), a missile interceptor (sent up a tube, it would turn
//! onto an incoming missile too late) or a muzzle shared with any of those; nor an aircraft's
//! torpedoes (dropped from the air, the engine's torpedo bombers' fall into the water at their
//! target as TA's do: a key for them never taken).


use super::anims::{self, Pose};
use super::script;
use super::units::{self, Kind};
use crate::scm::Mesh;
use crate::unit::WeaponBlueprint;

/// The cos of 20°: a muzzle pointing within 20° of straight up launches its missiles straight up.
pub const UPRIGHT: f64 = 0.939_692_620_785_908_4;

/// Whether a weapon's shots home onto their target once launched (TA's `tracks`, as
/// `units::weapon_section` writes them): its missiles, torpedoes and anti-air missiles, not its
/// beams.
pub fn homes(w: &WeaponBlueprint) -> bool {
    match units::kind(w) {
        Kind::Missile | Kind::Nuke | Kind::Torpedo => true,
        Kind::AntiAir => !units::beam(w),
        _ => false,
    }
}

/// Whether `bone` is `ancestor` or under it.
pub fn under(mesh: &Mesh, bone: usize, ancestor: usize) -> bool {
    let mut at = Some(bone);
    while let Some(b) = at {
        if b == ancestor {
            return true;
        }
        at = mesh.bones.get(b).and_then(|b| b.parent);
    }
    false
}

/// Whether a turret's pitch turns muzzle `bone` with it (its pitch bone; the second barrel of
/// one aimed with two, `TurretDualManipulators`; a rack slaved to it, `RackSlavedToTurret`).
pub fn pitched(mesh: &Mesh, w: &WeaponBlueprint, bone: usize) -> bool {
    if !w.turreted {
        return false;
    }
    let named = |name: &Option<String>| name.as_deref().and_then(|n| mesh.bone(n));
    let Some(pitch) = named(&w.pitch_bone) else { return false };
    if under(mesh, bone, pitch) {
        return true;
    }
    if w.dual_manipulators {
        return named(&w.dual_pitch_bone).is_some_and(|d| under(mesh, bone, d));
    }
    w.racks_slaved && w.racks.iter().filter_map(|r| mesh.bone(&r.rack)).any(|r| under(mesh, bone, r))
}

/// The way a bone points (its z axis) in a pose, of length one.
fn pointing(pose: &[Pose], bone: usize) -> [f64; 3] {
    let z = anims::rotate(pose[bone].1, [0.0, 0.0, 1.0]);
    let length = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2]).sqrt();
    if length > 0.0 { [z[0] / length, z[1] / length, z[2] / length] } else { [0.0, 0.0, 1.0] }
}

/// The keys of a unit whose model's pieces are `pieces` (the mesh's bones by name) and whose
/// weapons fill `slots` in turn, each posed as it fires by `posed` (by slot: an unpacking's last
/// frame, `anims::posed`; none, at rest): each muzzle piece that should have one ([module docs]),
/// with the way it points at rest in the unit's frame (TA's x to the unit's left, y up, z ahead,
/// as the mesh's).
pub fn directions(mesh: &Mesh, pieces: &[String], slots: &[&WeaponBlueprint], posed: &[Option<&[Pose]>], flies: bool) -> Vec<(String, [f64; 3])> {
    let rest = anims::rest(mesh);
    // Each muzzle met, and its way (none: one of its weapons sends its shots its own way).
    let mut keys: Vec<(String, Option<[f64; 3]>)> = Vec::new();
    for (slot, w) in slots.iter().enumerate() {
        // (An aircraft's torpedoes: dropped, [module docs].)
        if flies && units::kind(w) == Kind::Torpedo {
            continue;
        }
        let firing: &[Pose] = posed.get(slot).copied().flatten().filter(|p| p.len() == rest.len()).unwrap_or(&rest);
        for m in script::muzzles(pieces, w) {
            let Some(name) = pieces.get(m.piece as usize) else { continue };
            let Some(bone) = mesh.bone(name) else { continue };
            let way = if !homes(w) {
                None
            } else if units::launched_upright(w) {
                (pointing(firing, bone)[1] < UPRIGHT).then(|| pointing(&rest, bone))
            } else {
                (!pitched(mesh, w, bone)).then(|| pointing(&rest, bone))
            };
            match keys.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
                Some((_, kept)) => {
                    if way.is_none() || kept.is_none() {
                        *kept = None;
                    }
                }
                None => keys.push((name.clone(), way)),
            }
        }
    }
    keys.into_iter().filter_map(|(name, way)| Some((name, way?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scm;
    use crate::unit::{Nuke, Rack};

    /// A turn about x of `degrees` (negative: +z up) as a mesh writes it.
    fn about_x(degrees: f32) -> [f32; 4] {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        [c, s, 0.0, 0.0]
    }

    fn missile(muzzle: &str) -> WeaponBlueprint {
        WeaponBlueprint {
            label: "Nuke".into(),
            category: "Missile".into(),
            counted: true,
            nuke: Some(Nuke { inner_damage: 1.0, inner_radius: 1.0, outer_damage: 1.0, outer_radius: 1.0 }),
            racks: vec![Rack { rack: muzzle.into(), muzzles: vec![muzzle.into()], hide_muzzle: false }],
            ..Default::default()
        }
    }

    fn torpedo(muzzle: &str) -> WeaponBlueprint {
        WeaponBlueprint { label: "Torpedo".into(), category: "Anti Navy".into(), racks: vec![Rack { rack: muzzle.into(), muzzles: vec![muzzle.into()], hide_muzzle: false }], ..Default::default() }
    }

    /// A missile launched upright off a rail tilted 35 degrees up leaves along it; one out of a
    /// silo pointing straight up climbs straight up (no key); one in a silo that points straight
    /// up at rest but is tilted 40 degrees up as it unpacks leaves along it (its way at rest
    /// written: the engine turns it by the unpacking); a torpedo out of a tube fixed to the hull
    /// leaves along it; one out of a barrel a turret pitches, as aimed (no key); a tube shared
    /// with a gun keeps none.
    #[test]
    fn shots_leave_along_rails_and_fixed_tubes() {
        let still = [1.0, 0.0, 0.0, 0.0];
        let left = [std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2, 0.0];
        let file = scm::tests::write(
            &[
                ("Hull", -1, [0.0; 3], still),
                ("Rail", 0, [0.0, 5.0, 0.0], about_x(-35.0)),
                ("Silo", 0, [0.0, 2.0, 4.0], about_x(-90.0)),
                ("Raised", 0, [0.0, 2.0, -4.0], about_x(-90.0)),
                ("Tube", 0, [3.0, 1.0, 0.0], left),
                ("Turret", 0, [0.0, 6.0, 0.0], still),
                ("Barrel", 5, [0.0, 0.0, 2.0], still),
            ],
            &[([0.0; 3], [0.0; 2], 0)],
            &[[0, 0, 0]],
        );
        let mesh = scm::parse(&file).unwrap();
        let pieces: Vec<String> = mesh.bones.iter().map(|b| b.name.clone()).collect();
        let aimed = WeaponBlueprint { turreted: true, yaw_bone: Some("Turret".into()), pitch_bone: Some("Barrel".into()), ..torpedo("Barrel") };
        let (rail, silo, raised, tube) = (missile("Rail"), missile("Silo"), missile("Raised"), torpedo("Tube"));
        // The raised one as it fires: tilted 40 degrees up.
        let mut unpacked = anims::rest(&mesh);
        let q = about_x(-40.0);
        unpacked[3].1 = [q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64];
        let ways = directions(&mesh, &pieces, &[&rail, &silo, &raised, &tube, &aimed], &[None, None, Some(&unpacked[..]), None, None], false);
        let names: Vec<&str> = ways.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Rail", "Raised", "Tube"]);
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
        let up35 = 35f64.to_radians();
        assert!(near(ways[0].1, [0.0, up35.sin(), up35.cos()]), "{:?}", ways[0]);
        assert!(near(ways[1].1, [0.0, 1.0, 0.0]), "its way at rest: {:?}", ways[1]);
        assert!(near(ways[2].1, [1.0, 0.0, 0.0]), "{:?}", ways[2]);
        // A gun sharing the tube: none for it.
        let gun = WeaponBlueprint { label: "Gun".into(), racks: tube.racks.clone(), ..Default::default() };
        assert!(directions(&mesh, &pieces, &[&tube, &gun], &[], false).is_empty());
        // An aircraft's torpedo bay: none (dropped as ever); its missile rail as on the ground.
        let flown = directions(&mesh, &pieces, &[&rail, &tube], &[], true);
        assert_eq!(flown.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Rail"]);
    }
}
