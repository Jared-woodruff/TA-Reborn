//! Builders that need a clear line to their work (`BuildLineOfSight`, TA Reborn's: the Supreme
//! Commander factions', whose reach of five times TA's goes over the hills of TA's maps), played
//! out with made-up units on a made-up map (no TA install needed): one ordered to build behind a
//! ridge within its reach walks round the ridge and builds once it has the site in sight, where a
//! builder without the key builds over the ridge at once, as TA's rules have it; a site on a
//! plateau it cannot climb, hidden from every place it can go, is given up; a unit behind the ridge
//! is mended once in sight; and an engineering station leaves alone what the ridge hides from it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, UnitId, UnitTypes};

/// The map: 128 cells square (16 px each), its ground 40 px up, a ridge 220 px high from x = 944
/// to 1024 that ends at z = 960 (the way round it to the north), and a plateau 250 px high from
/// x = 1520 to 1936 and z = 1104 to 1616, its sides too steep to climb.
const CELLS: usize = 128;
const GROUND: u8 = 40;

fn height(x: usize, z: usize) -> u8 {
    if (60..=63).contains(&x) && z <= 59 {
        220
    } else if (96..=120).contains(&x) && (70..=100).contains(&z) {
        250
    } else {
        GROUND
    }
}

fn data_of(files: &[(String, String)]) -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-sim-build-line-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let data = GameData::load(&vfs);
    std::fs::remove_dir_all(&dir).ok();
    data
}

fn unit(name: &str, keys: &str) -> (String, String) {
    (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=600;\n{keys}\n}}\n"))
}

/// Walks, climbing no slope steeper than 15 px across a cell (not the ridge, nor the plateau).
const WALKER: &str = "CanMove=1; BMcode=1; MaxVelocity=3; Acceleration=0.5; BrakeRate=1; TurnRate=2000; FootprintX=2; FootprintZ=2; MaxSlope=15;";

fn field() -> Sim {
    let mut data = data_of(&[
        // Supreme Commander's kind of builder, and TA's: the same but for the key.
        unit("ENGINEER", &format!("{WALKER} Builder=1; WorkerTime=300; BuildDistance=320; CanReclamate=1; BuildLineOfSight=1;")),
        unit("BUILDER", &format!("{WALKER} Builder=1; WorkerTime=300; BuildDistance=320; CanReclamate=1;")),
        unit("TANK", &format!("{WALKER} BuildTime=600;")),
        unit("PAD", "FootprintX=2; FootprintZ=2; BuildTime=300;"),
        // An engineering station: works round it by itself, its reach 480 px.
        unit("STATION", "FootprintX=2; FootprintZ=2; Builder=1; WorkerTime=100; BuildDistance=480; BuildLineOfSight=1; DefaultMissionType=AssistPatrol; BuildTime=100;"),
    ]);
    for name in ["ENGINEER", "BUILDER"] {
        let id = data.unit_id(name).unwrap();
        data.units[id].build_options = vec!["PAD".into()];
    }
    let data = Arc::new(data);
    let models: HashMap<String, Vec<u8>> = HashMap::new();
    let types = Arc::new(UnitTypes::compile(&data, &|p| models.get(p).cloned()));
    let heights = (0..CELLS * CELLS).map(|k| height(k % CELLS, k / CELLS)).collect();
    let map = TntMap { width: CELLS as u32, height: CELLS as u32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![FEATURE_NONE; CELLS * CELLS], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7);
    for p in &mut sim.players {
        p.endless = true;
    }
    sim
}

/// A unit of ours put on the ground where it is.
fn put(sim: &mut Sim, name: &str, x: i64, z: i64) -> UnitId {
    let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
    sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)), 0, true).unwrap()
}

fn order(sim: &mut Sim, id: UnitId, order: Order) {
    sim.step(&[Command::Order { player: 0, units: vec![id], order, queue: false }]);
}

fn build(sim: &mut Sim, id: UnitId, x: i64, z: i64) {
    let pad = sim.types.id("PAD").unwrap();
    order(sim, id, Order::Build { type_id: pad, pos: FxVec3::from_ints(x, 0, z) });
}

/// The pad's frame (or the pad), if one has been laid.
fn pad(sim: &Sim) -> Option<UnitId> {
    let pad = sim.types.id("PAD").unwrap();
    sim.units().find(|u| !u.dead && u.type_id == pad).map(|u| u.id)
}

/// Where a unit stands, in whole pixels across the ground.
fn at(sim: &Sim, id: UnitId) -> (i64, i64) {
    let p = sim.unit(id).unwrap().pos;
    (p.x.to_int(), p.z.to_int())
}

/// Whether a unit stands where the ridge is not between it and anything east of the ridge: east
/// of its crest, or north of its end.
fn past_the_ridge(sim: &Sim, id: UnitId) -> bool {
    let (x, z) = at(sim, id);
    x > 1008 || z > 960
}

#[test]
fn the_line_is_over_the_ground_unless_a_hill_is_in_the_way() {
    let sim = field();
    let at = |x: i64, y: i64, z: i64| FxVec3::from_ints(x, y, z);
    // Over flat ground, and down off the ridge's crest onto either side.
    assert!(sim.world.line_over_ground(at(400, 64, 400), at(800, 56, 400)));
    assert!(sim.world.line_over_ground(at(1000, 260, 400), at(1150, 56, 400)));
    // Across the ridge, below its crest: in the way, either way.
    assert!(!sim.world.line_over_ground(at(900, 64, 400), at(1150, 56, 400)));
    assert!(!sim.world.line_over_ground(at(1150, 56, 400), at(900, 64, 400)));
    // Past its end, round to the north.
    assert!(sim.world.line_over_ground(at(900, 64, 1100), at(1150, 56, 1100)));
    // Within a step of itself: nothing between.
    assert!(sim.world.line_over_ground(at(900, 64, 400), at(904, 56, 400)));
}

#[test]
fn only_a_builder_that_needs_a_clear_line_finds_the_ridge_in_its_way() {
    let mut sim = field();
    let engineer = put(&mut sim, "ENGINEER", 900, 400);
    let builder = put(&mut sim, "BUILDER", 900, 450);
    let behind = FxVec3::from_ints(1150, i64::from(GROUND), 400);
    let beside = FxVec3::from_ints(900, i64::from(GROUND), 650);
    for (id, hidden) in [(engineer, true), (builder, false)] {
        let u = sim.unit(id).unwrap();
        assert_eq!(sim.in_build_range(u, behind, (2, 2)), !hidden, "behind the ridge, within reach");
        assert!(sim.in_build_range(u, beside, (2, 2)), "on its own side of the ridge");
    }
}

#[test]
fn a_builder_that_needs_a_clear_line_walks_round_the_ridge_and_builds_in_sight_of_its_site() {
    let mut sim = field();
    let engineer = put(&mut sim, "ENGINEER", 900, 400);
    build(&mut sim, engineer, 1150, 400);
    let mut laid = None;
    for tick in 0..1500 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::OrderFailed { unit, reason } = e {
                assert_ne!(unit, engineer, "tick {tick}: {reason}");
            }
        }
        if let Some(frame) = pad(&sim) {
            laid = Some((tick, frame));
            break;
        }
    }
    let (tick, frame) = laid.expect("the pad begun");
    assert!(tick > 60, "begun at tick {tick}, over the ridge");
    assert!(past_the_ridge(&sim, engineer), "begun from {:?}, the ridge in the way", at(&sim, engineer));
    let u = sim.unit(engineer).unwrap();
    let f = sim.unit(frame).unwrap();
    assert!(sim.in_build_range(u, f.pos, (2, 2)), "within reach and in sight of it");
    // And built from there.
    for _ in 0..600 {
        sim.step(&[]);
        sim.take_events();
        if sim.unit(frame).is_some_and(|f| f.is_complete()) {
            break;
        }
    }
    assert!(sim.unit(frame).is_some_and(|f| f.is_complete()), "the pad built");
}

#[test]
fn a_builder_without_the_key_builds_over_the_ridge_at_once_as_before() {
    let mut sim = field();
    let builder = put(&mut sim, "BUILDER", 900, 400);
    build(&mut sim, builder, 1150, 400);
    for _ in 0..10 {
        sim.step(&[]);
        sim.take_events();
    }
    assert!(pad(&sim).is_some(), "the pad begun over the ridge");
    assert!(!past_the_ridge(&sim, builder), "from where it stood: {:?}", at(&sim, builder));
}

#[test]
fn a_site_hidden_from_every_place_the_builder_can_go_is_given_up() {
    let mut sim = field();
    // At the plateau's foot, its site 96 px in from the edge, within its reach: the edge hides it
    // from everywhere below.
    let engineer = put(&mut sim, "ENGINEER", 1460, 1360);
    build(&mut sim, engineer, 1632, 1360);
    let mut failed = None;
    for tick in 0..600 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::OrderFailed { unit, reason } = e
                && unit == engineer
            {
                failed = Some((tick, reason));
            }
        }
        if failed.is_some() {
            break;
        }
    }
    let (tick, reason) = failed.expect("the order given up");
    assert_eq!(reason, "can't reach the build site");
    assert!(tick < 300, "given up at tick {tick}");
    assert!(pad(&sim).is_none(), "nothing laid over the edge");
    assert!(sim.unit(engineer).unwrap().orders.is_empty());
    // And it stays given up: no walking back and forth.
    let stood = at(&sim, engineer);
    for _ in 0..90 {
        sim.step(&[]);
        sim.take_events();
    }
    let now = at(&sim, engineer);
    assert!((now.0 - stood.0).abs() + (now.1 - stood.1).abs() <= 16, "from {stood:?} to {now:?}");
}

#[test]
fn a_unit_behind_the_ridge_is_mended_once_in_sight() {
    let mut sim = field();
    let engineer = put(&mut sim, "ENGINEER", 900, 400);
    let tank = put(&mut sim, "TANK", 1150, 400);
    sim.set_health(tank, Fx::from_int(200));
    order(&mut sim, engineer, Order::Repair(tank));
    let mut first_mend = None;
    for tick in 0..1800 {
        sim.step(&[]);
        sim.take_events();
        let health = sim.unit(tank).unwrap().health;
        if first_mend.is_none() && health > Fx::from_int(200) {
            first_mend = Some(tick);
            assert!(past_the_ridge(&sim, engineer), "mended from {:?}, the ridge in the way", at(&sim, engineer));
        }
        let t = sim.unit_type(sim.unit(tank).unwrap());
        if health >= sim.unit(tank).unwrap().max_health(t) {
            break;
        }
    }
    let first = first_mend.expect("mended");
    assert!(first > 60, "mended from tick {first}, over the ridge");
    let u = sim.unit(tank).unwrap();
    assert_eq!(u.health, u.max_health(sim.unit_type(u)), "mended whole");
}

#[test]
fn an_engineering_station_leaves_alone_what_the_ridge_hides_from_it() {
    // Nearer, but behind the ridge; and farther, in sight.
    let mut sim = field();
    let station = put(&mut sim, "STATION", 900, 400);
    let hidden = put(&mut sim, "TANK", 1150, 400);
    let seen = put(&mut sim, "TANK", 900, 800);
    for id in [hidden, seen] {
        sim.set_health(id, Fx::from_int(200));
    }
    for _ in 0..60 {
        sim.step(&[]);
        sim.take_events();
    }
    assert_eq!(sim.unit(station).unwrap().orders.front(), Some(&Order::Repair(seen)));
    assert_eq!(sim.unit(hidden).unwrap().health, Fx::from_int(200), "nothing done behind the ridge");

    // With only the one behind the ridge to mend, it waits.
    let mut sim = field();
    let station = put(&mut sim, "STATION", 900, 400);
    let hidden = put(&mut sim, "TANK", 1150, 400);
    sim.set_health(hidden, Fx::from_int(200));
    for _ in 0..90 {
        sim.step(&[]);
        sim.take_events();
    }
    assert!(sim.unit(station).unwrap().orders.is_empty(), "{:?}", sim.unit(station).unwrap().orders);
    assert_eq!(sim.unit(hidden).unwrap().health, Fx::from_int(200));
}

#[test]
fn a_builder_on_patrol_passes_by_what_the_ridge_hides_from_it() {
    // A damaged unit behind the ridge, within the reach of a builder patrolling beside it: TA's
    // kind of builder mends it over the ridge, Supreme Commander's passes it by.
    for (name, hidden) in [("ENGINEER", true), ("BUILDER", false)] {
        let mut sim = field();
        let builder = put(&mut sim, name, 900, 400);
        let tank = put(&mut sim, "TANK", 1150, 400);
        sim.set_health(tank, Fx::from_int(200));
        order(&mut sim, builder, Order::Patrol(FxVec3::from_ints(900, 0, 250)));
        let mut helped = false;
        for _ in 0..90 {
            sim.step(&[]);
            sim.take_events();
            helped |= sim.unit(builder).unwrap().orders.front() == Some(&Order::Repair(tank));
        }
        assert_eq!(helped, !hidden, "{name}");
        assert_eq!(sim.unit(tank).unwrap().health > Fx::from_int(200), !hidden, "{name}");
    }
}
