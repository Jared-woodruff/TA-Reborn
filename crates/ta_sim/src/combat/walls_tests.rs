//! The faces of a building's model that shots meet, found through the boxes round them.

use std::sync::Arc;

use super::targeting_tests::{game_of, put_at};
use super::*;
use crate::defs::{ModelDef, PieceDef};
use crate::rng::Rng;

/// The boxes round a piece's faces lead a shot to the first of them it meets, as trying it against
/// every one does, however many there are.
#[test]
fn a_pieces_boxes_lead_a_shot_to_its_first_face() {
    let mut rng = Rng::new(5);
    let mut near = |at: FxVec3, reach: i32| {
        let mut off = || Fx(i64::from(rng.range_i32(-reach << 16, reach << 16)));
        at + FxVec3::new(off(), off(), off())
    };
    for count in [1, 8, 9, 40, 700] {
        let faces: Vec<[FxVec3; 3]> = (0..count)
            .map(|_| {
                let at = near(FxVec3::ZERO, 100);
                [near(at, 14), near(at, 14), near(at, 14)]
            })
            .collect();
        let shell = PieceShell::new(0, faces.clone());
        let mut met = 0;
        for _ in 0..3000 {
            let (a, b) = (near(FxVec3::ZERO, 150), near(FxVec3::ZERO, 150));
            let first = faces.iter().filter_map(|f| face_entry(a, b, f)).min();
            assert_eq!(shell_entry(a, b, &shell), first, "{count} faces, from {a:?} to {b:?}");
            met += usize::from(first.is_some());
        }
        assert!(met > 0, "{count} faces: none ever met");
    }
}

/// A shot that comes in at the far end of a wide building hits it there and hurts it, though its
/// middle stands cells away, farther than any unit's sphere reaches; one past its end flies on.
#[test]
fn a_wide_building_is_hit_at_its_far_ends() {
    let mut sim = game_of(&[("GUN", "Weapon1=LASER;"), ("WALL", "")]);
    // (Its model: one wall, 600 px long and 40 high.)
    let (end, top) = (Fx::from_int(300), Fx::from_int(40));
    let at = |x: Fx, y: Fx| FxVec3::new(x, y, Fx::ZERO);
    let faces = vec![[at(-end, Fx::ZERO), at(end, Fx::ZERO), at(end, top)], [at(-end, Fx::ZERO), at(end, top), at(-end, top)]];
    let (kind, laser) = (sim.types.id("WALL").unwrap(), sim.weapon_types.by_name("LASER").unwrap().id);
    let types = Arc::get_mut(&mut sim.types).unwrap();
    types.types[kind].model = Arc::new(ModelDef {
        pieces: vec![PieceDef { name: "wall".into(), parent: None, offset: FxVec3::ZERO, top }],
        height: top,
        shells: vec![PieceShell::new(0, faces)],
        bound: end + top,
        ..Default::default()
    });
    assert!(types.collision_reach < Fx::from_int(100), "its middle is out of any sphere's reach");
    // (Facing east, as `put_at` puts it, it stands north to south.)
    let (wall, gun) = (put_at(&mut sim, "WALL", 1, 500, 500), put_at(&mut sim, "GUN", 0, 900, 500));
    let middle = sim.unit(wall).unwrap().pos;
    for (off, hit) in [(290, true), (-290, true), (150, true), (310, false), (-310, false)] {
        let full = sim.unit(wall).unwrap().health;
        let (pos, vel) = (middle + FxVec3::from_ints(-80, 20, off), FxVec3::from_ints(13, 0, 0));
        sim.projectiles = vec![Projectile { id: 1, weapon: laser, owner: gun, owner_player: 0, pos, prev_pos: pos, vel, target: None, target_pos: pos, age: 3, ttl: 30, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand: false }];
        for _ in 0..12 { sim.step(&[]); }
        assert_eq!(sim.unit(wall).unwrap().health < full, hit, "{off} px from its middle");
    }
}
