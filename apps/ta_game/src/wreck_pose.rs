//! Wrecks that slump. TA's Rocko leaves the Rocko itself, standing whole in a wreck's colours
//! (`armrock_dead.3do` is its model with each piece repainted), where the other kbots leave a heap.
//! It stands as TA has it, its body and launcher drooped a little, so that it reads as a wreck.
//! Looks alone: the wreck's footprint, metal and health are its file's.

use glam::{EulerRot, Quat, Vec3};
use ta_formats::model3do::Model3do;

/// Each piece that droops, with its turn at its joint (degrees round x, forwards, then y and z); what
/// hangs from it goes with it.
const ROCKO: [(&str, [f32; 3]); 4] = [("torso", [13.0, 0.0, 4.0]), ("launcher", [9.0, 0.0, 5.0]), ("ldoor", [10.0, 0.0, 0.0]), ("rdoor", [4.0, 0.0, 0.0])];

/// Lets the wreck `name` droop, if it is one that stands: its pieces turned at their joints. (Another
/// model under the name, a mod's, without those pieces is left as it is.)
pub fn droop(name: &str, m: &mut Model3do) {
    if name.eq_ignore_ascii_case("armrock_dead") {
        turn(m, &ROCKO);
    }
}

fn turn(m: &mut Model3do, drooped: &[(&str, [f32; 3])]) {
    // (The file's z runs the other way: turned round here and back.)
    let read = |v: [i32; 3]| Vec3::new(v[0] as f32, v[1] as f32, -(v[2] as f32));
    let write = |v: Vec3| [v.x as i32, v.y as i32, -v.z as i32];
    if !drooped.iter().all(|(name, _)| m.pieces.iter().any(|p| p.name.eq_ignore_ascii_case(name))) {
        return;
    }
    let mut turns: Vec<Quat> = Vec::with_capacity(m.pieces.len());
    for p in &mut m.pieces {
        let held = p.parent.map_or(Quat::IDENTITY, |q| turns[q]);
        let own = drooped.iter().find(|(name, _)| p.name.eq_ignore_ascii_case(name)).map_or(Quat::IDENTITY, |(_, [x, y, z])| Quat::from_euler(EulerRot::YXZ, y.to_radians(), x.to_radians(), z.to_radians()));
        let whole = held * own;
        turns.push(whole);
        if held != Quat::IDENTITY {
            p.offset = write(held * read(p.offset));
        }
        if whole != Quat::IDENTITY {
            for v in &mut p.vertices {
                *v = write(whole * read(*v));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install() -> Option<ta_vfs::Vfs> {
        let install = ta_vfs::install::discover(None).ok()?;
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").ok()?;
        Some(vfs)
    }

    fn extent(m: &Model3do) -> (Vec3, Vec3) {
        let mut at: Vec<Vec3> = Vec::new();
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let one = |v: [i32; 3]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32) / 65536.0;
        for (i, p) in m.pieces.iter().enumerate() {
            at.push(p.parent.map_or(Vec3::ZERO, |q| at[q]) + one(p.offset));
            if i > 0 {
                for v in &p.vertices {
                    (low, high) = (low.min(at[i] + one(*v)), high.max(at[i] + one(*v)));
                }
            }
        }
        (low, high)
    }

    /// The Rocko's wreck stands on its feet as in TA, its launcher's front hanging lower.
    /// Another wreck, or a model of other pieces, is left as it was.
    #[test]
    fn the_rockos_wreck_droops_a_little() {
        let Some(vfs) = install() else { eprintln!("TA install not found; skipping"); return };
        let read = |name: &str| Model3do::parse(&vfs.read(&format!("objects3d/{name}.3do")).unwrap()).unwrap();
        let (mut m, stood) = (read("armrock_dead"), read("armrock_dead"));
        droop("ARMROCK_dead", &mut m);
        let ((low, high), (stood_low, stood_high)) = (extent(&m), extent(&stood));
        assert_eq!(low.y, stood_low.y, "on its feet");
        assert!((high.y - stood_high.y).abs() < 4.0, "{} px high, {} standing", high.y, stood_high.y);
        // (Forwards and down: where its rockets leave the launcher. The file's front is -z.)
        let muzzle = |m: &Model3do| {
            let mut at = m.pieces.iter().position(|p| p.name.eq_ignore_ascii_case("rfirept"));
            let mut v = Vec3::ZERO;
            while let Some(i) = at {
                v += Vec3::from(m.pieces[i].offset.map(|c| c as f32 / 65536.0));
                at = m.pieces[i].parent;
            }
            v
        };
        let (now, was) = (muzzle(&m), muzzle(&stood));
        assert!(now.y < was.y - 1.0 && now.y > was.y - 8.0, "its launcher's front hangs lower: {now}, from {was}");
        assert!(low.x > stood_low.x - 4.0 && high.x < stood_high.x + 4.0, "{low} to {high}");
        for (p, was) in m.pieces.iter().zip(&stood.pieces) {
            let leg = ["thigh", "leg", "foot", "pelvis"].iter().any(|n| p.name.to_ascii_lowercase().ends_with(n));
            assert_eq!(p.vertices == was.vertices, leg || p.vertices.len() < 2 && p.vertices == was.vertices || p.name.eq_ignore_ascii_case("ground"), "{}", p.name);
        }
        for (name, model) in [("armpw_dead", "armpw_dead"), ("armrock_dead", "armpw_dead")] {
            let (mut left, before) = (read(model), read(model));
            droop(name, &mut left);
            assert_eq!(extent(&left), extent(&before));
        }
    }
}
