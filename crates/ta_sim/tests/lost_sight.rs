//! Attack orders, attack-moves and patrols against what goes out of sight, with TA's own units (skipped without a
//! TA install; `--nocapture` tells how each went). The rules one by one: `sim::tests::contact`.

use std::sync::Arc;

use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::TntMap;
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Seen, Sim, Target, UnitId, UnitTypes};

/// Where the enemy is, and where ours come from, 1,500 px off: farther than any of them sees.
const ENEMY: (i64, i64) = (3000, 1500);
const OURS: (i64, i64) = (1500, 1500);

/// An empty battle under the fog of war.
fn field() -> Option<Sim> {
    let install = ta_vfs::install::discover(None).ok()?;
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").ok()?;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let map = TntMap::parse(&vfs.read("maps/Painted Desert.tnt").ok()?).ok()?;
    let info = MapInfo::from_ota(&tdf::parse_bytes(&vfs.read("maps/Painted Desert.ota").ok()?));
    let players: Vec<PlayerSetup> = (0..2)
        .map(|i| PlayerSetup { side: ["ARM", "CORE"][i].into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false })
        .collect();
    let mut sim = Sim::new(types, data, &map, &info, 0, &players, 99);
    sim.los_enabled = true;
    Some(sim)
}

/// Four of `ours` and `count` of `theirs`, standing about [`OURS`] and [`ENEMY`].
fn drawn_up(start: &Sim, ours: &str, theirs: &str, count: i64) -> (Sim, Vec<UnitId>, Vec<UnitId>) {
    let mut sim = start.clone();
    let (a, b) = (sim.types.id(ours).unwrap(), sim.types.id(theirs).unwrap());
    let enemies = (0..count).map(|k| sim.spawn_unit(b, 1, FxVec3::from_ints(ENEMY.0 + (k % 3) * 150 - 150, 0, ENEMY.1 + (k / 3) * 150), 0, true).unwrap()).collect();
    let units = (0..4).map(|k| sim.spawn_unit(a, 0, FxVec3::from_ints(OURS.0, 0, OURS.1 - 120 + k * 80), 16384, true).unwrap()).collect();
    (sim, units, enemies)
}

/// Orders given while a scout of ours has the enemy in sight, which is gone the moment after.
fn told_by_a_scout(sim: &mut Sim, units: &[UnitId], enemies: &[UnitId]) {
    let peeper = sim.types.id("ARMPEEP").unwrap();
    let scout = sim.spawn_unit(peeper, 0, FxVec3::from_ints(ENEMY.0, 0, ENEMY.1), 0, true).unwrap();
    for _ in 0..20 {
        sim.step(&[]);
    }
    assert!(enemies.iter().all(|&e| sim.seen_by(sim.unit(e).unwrap(), 0) != Seen::Hidden), "the scout has them all in sight");
    let orders: Vec<Command> =
        enemies.iter().enumerate().map(|(k, &e)| Command::Order { player: 0, units: units.to_vec(), order: Order::Attack(Target::Unit(e)), queue: k > 0 }).collect();
    sim.step(&orders);
    sim.remove_unit(scout);
}

fn left(sim: &Sim, units: &[UnitId]) -> usize {
    units.iter().filter(|&&u| sim.unit(u).is_some_and(|u| !u.dead)).count()
}

/// Steps the battle until `enemies` are all destroyed, `units` have all done what they were told, or `seconds` are
/// over. Returns how long it went on.
fn play(sim: &mut Sim, units: &[UnitId], enemies: &[UnitId], seconds: u32) -> f32 {
    for tick in 0..30 * seconds {
        if left(sim, enemies) == 0 || units.iter().all(|&u| sim.unit(u).is_none_or(|u| u.dead || u.orders.is_empty())) {
            return tick as f32 / 30.0;
        }
        sim.step(&[]);
        sim.take_events();
    }
    seconds as f32
}

/// Five targets told off one after another, as an area attack or Shift gives them, and nobody sees any of them by the
/// time its turn comes: all five are destroyed. (Lorries, which could drive off, were let go after the first.)
#[test]
fn a_queue_is_seen_through_out_of_sight() {
    let Some(start) = field() else { return };
    for name in ["ARMTHUND", "ARMPNIX", "CORSHAD", "ARMBRAWL", "ARMHAWK", "ARMBULL", "ARMROCK"] {
        for foe in ["CORSOLAR", "CORCV"] {
            let (mut sim, units, enemies) = drawn_up(&start, name, foe, 5);
            told_by_a_scout(&mut sim, &units, &enemies);
            let took = play(&mut sim, &units, &enemies, 180);
            println!("{name:<9} at five of {foe:<9}: {} left after {took:.0} s", left(&sim, &enemies));
            assert_eq!(left(&sim, &enemies), 0, "{name} at five of {foe}, over after {took:.0} s");
        }
    }
}

/// Bombers sent over lorries nobody else sees, on an attack-move and on patrol, free to fire: they come round for what
/// they flew past, and destroy it. (They see 350 px and let their bombs go from farther off: not one fell.)
#[test]
fn bombers_come_round_for_what_they_find() {
    let Some(start) = field() else { return };
    for name in ["ARMTHUND", "ARMPNIX", "CORSHAD"] {
        for patrol in [false, true] {
            let (mut sim, units, enemies) = drawn_up(&start, name, "CORCV", 5);
            let to = FxVec3::from_ints(ENEMY.0 + 1600, 0, ENEMY.1 + 60);
            let order = if patrol { Order::Patrol(to) } else { Order::Fight(to) };
            sim.step(&[
                Command::SetStates { player: 0, units: units.clone(), fire: Some(2), movement: None },
                Command::Order { player: 0, units: units.clone(), order, queue: false },
            ]);
            let took = play(&mut sim, &units, &enemies, 150);
            println!("{name:<9} {:<11}: {} left after {took:.0} s", if patrol { "on patrol" } else { "attack-move" }, left(&sim, &enemies));
            assert_eq!(left(&sim, &enemies), 0, "{name}, patrol: {patrol}, over after {took:.0} s");
        }
    }
}

/// Aircraft sent after something fast that is gone by the time they are there: they find it again and destroy it, or
/// look for it in vain and fly home. (They stopped over the place, in the middle of the enemy's base, and landed.)
#[test]
fn aircraft_find_it_again_or_fly_home() {
    let Some(start) = field() else { return };
    for name in ["ARMTHUND", "ARMPNIX", "CORSHAD", "ARMBRAWL", "ARMHAWK"] {
        let (mut sim, units, enemies) = drawn_up(&start, name, "CORFAV", 1);
        told_by_a_scout(&mut sim, &units, &enemies);
        sim.step(&[Command::Order { player: 1, units: enemies.clone(), order: Order::Move(FxVec3::from_ints(8000, 0, 8000)), queue: false }]);
        let took = play(&mut sim, &units, &enemies, 150);
        let found = left(&sim, &enemies) == 0;
        let off = units.iter().map(|&u| sim.unit(u).unwrap().pos.distance_xz(FxVec3::from_ints(OURS.0, 0, OURS.1)).to_int()).max().unwrap();
        println!("{name:<9}: {} after {took:.0} s, the farthest {off} px from where it came from", if found { "destroyed" } else { "not found" });
        assert!(found || off < 400, "{name} over after {took:.0} s, {off} px from where it came from");
    }
}
