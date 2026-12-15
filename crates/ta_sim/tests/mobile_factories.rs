//! Factories that move (`MobileFactory`, `BuildPiece`: TA Reborn's own), played out with made-up
//! units on a flat map (no TA install needed): a unit built on the factory, at its build piece, while
//! it goes; set down behind it once done, or taking off from it if it flies; a building left out of
//! its queue, and no unit of its menu built in the field; helping what a commander it guards builds,
//! its own unit waiting; and its unit dying with it. One that builds standing (`BuildStanding`,
//! Supreme Commander's): nothing started on the move, its unit waiting on it while it goes and let go
//! only once it stands, nothing built standing on the sea bed, and one whose script readies it
//! (its bay opening) building only with its build stance up, its script left at work on its way
//! while a unit waits on it (its bay open).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::model3do::{Model3do, Piece};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{BuildHold, Cheat, Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, UnitId, UnitTypes, piece_world_position};

fn data_of(files: &[(String, String)]) -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-sim-mobile-factories-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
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

/// The script of a factory that readies itself to build: told `StartBuilding`, it raises its build
/// stance (`INBUILDSTANCE`) `open` milliseconds on (its bay opening), and with a `dip`, `(after,
/// length)`, drops it again `after` milliseconds later for `length` (as though it were the
/// script's own doing); told `StopBuilding`, it drops it at once (and calls off an opening under
/// way). One that `shuts` its bay on its way drops the stance as it sets off (`StartMoving`) and,
/// at work (from `StartBuilding` to `StopBuilding`), raises it again `open` milliseconds after it
/// stops (`StopMoving`), as a mod's script may: its bay shut and opened again by itself.
fn bay_script(open: i32, dip: Option<(i32, i32)>, shuts: bool) -> Vec<u8> {
    use ta_formats::cob::{Assembler, Function, op};
    const IN_BUILD_STANCE: i32 = 5;
    let mut script = Assembler::new(vec!["base".into(), "pad".into()]);
    let at_work = shuts.then(|| script.static_var());
    let mut ready = Function::new(0);
    ready.push(1).op(op::SIGNAL).push(1).op(op::SET_SIGNAL_MASK);
    if let Some(w) = at_work {
        ready.push(1).pop_static(w);
    }
    if open > 0 {
        ready.push(open).op(op::SLEEP);
    }
    ready.push(IN_BUILD_STANCE).push(1).op(op::SET_VALUE);
    if let Some((after, length)) = dip {
        ready.push(after).op(op::SLEEP).push(IN_BUILD_STANCE).push(0).op(op::SET_VALUE);
        ready.push(length).op(op::SLEEP).push(IN_BUILD_STANCE).push(1).op(op::SET_VALUE);
    }
    ready.ret(0);
    script.define("StartBuilding", ready);
    let mut shut = Function::new(0);
    shut.push(1).op(op::SIGNAL);
    if let Some(w) = at_work {
        shut.push(0).pop_static(w);
    }
    shut.push(IN_BUILD_STANCE).push(0).op(op::SET_VALUE).ret(0);
    script.define("StopBuilding", shut);
    if let Some(w) = at_work {
        let mut away = Function::new(0);
        away.push(1).op(op::SIGNAL);
        away.push(IN_BUILD_STANCE).push(0).op(op::SET_VALUE).ret(0);
        script.define("StartMoving", away);
        let mut stopped = Function::new(0);
        let idle = stopped.label();
        stopped.push_static(w).jump_if_false(idle);
        stopped.push(1).op(op::SIGNAL).push(1).op(op::SET_SIGNAL_MASK);
        stopped.push(open).op(op::SLEEP).push(IN_BUILD_STANCE).push(1).op(op::SET_VALUE);
        stopped.mark(idle).ret(0);
        script.define("StopMoving", stopped);
    }
    script.finish().to_bytes()
}

/// A model of a root and a pad 20 px up its back.
fn model() -> Vec<u8> {
    let piece = |name: &str, parent: Option<usize>, offset: [i32; 3], children: Vec<usize>| Piece { name: name.into(), parent, offset: offset.map(|v| v << 16), vertices: Vec::new(), primitives: Vec::new(), selection_primitive: None, children };
    Model3do { pieces: vec![piece("base", None, [0; 3], vec![1]), piece("pad", Some(0), [0, 20, -16], Vec::new())] }.to_bytes()
}

const MOVER: &str = "CanMove=1; BMcode=1; Acceleration=0.5; BrakeRate=1; TurnRate=2000; FootprintX=2; FootprintZ=2;";

fn field() -> Sim {
    let cells = 128;
    field_on(vec![60; cells * cells], 0)
}

/// Land in the west, falling to a sea bed 30 px under the water in the east: land up to x = 1280,
/// a slope to x = 1536, then the sea bed (128 cells square, 16 px each).
fn field_with_sea() -> Sim {
    let cells = 128;
    let height = |x: usize| if x <= 80 { 60 } else if x >= 96 { 10 } else { 60 - (x - 80) * 50 / 16 } as u8;
    field_on((0..cells * cells).map(|k| height(k % cells)).collect(), 40)
}

fn field_on(heights: Vec<u8>, sea_level: i32) -> Sim {
    let mut data = data_of(&[
        unit("FATBOY", &format!("{MOVER} MaxVelocity=1; FootprintX=4; FootprintZ=4; Builder=1; WorkerTime=300; CanReclamate=1; MobileFactory=1; BuildPiece=pad;")),
        // Builds standing, as Supreme Commander's mobile factories do; walks the sea bed too.
        unit("SLOWBOY", &format!("{MOVER} MaxVelocity=1; FootprintX=4; FootprintZ=4; Builder=1; WorkerTime=300; MobileFactory=1; BuildStanding=1; BuildPiece=pad; MaxWaterDepth=255;")),
        // The same, its script opening its bay before it builds (`bay_script`); one whose script
        // drops its stance a while as it builds; and one whose script shuts its bay on its way.
        unit("BAYBOY", &format!("{MOVER} MaxVelocity=1; FootprintX=4; FootprintZ=4; Builder=1; WorkerTime=300; MobileFactory=1; BuildStanding=1; BuildPiece=pad; MaxWaterDepth=255;")),
        unit("DIPBOY", &format!("{MOVER} MaxVelocity=1; FootprintX=4; FootprintZ=4; Builder=1; WorkerTime=300; MobileFactory=1; BuildStanding=1; BuildPiece=pad; MaxWaterDepth=255;")),
        unit("SHUTBOY", &format!("{MOVER} MaxVelocity=1; FootprintX=4; FootprintZ=4; Builder=1; WorkerTime=300; MobileFactory=1; BuildStanding=1; BuildPiece=pad; MaxWaterDepth=255;")),
        // A ship that builds standing (aircraft, on the water).
        unit("BARGE", "CanMove=1; BMcode=1; MaxVelocity=1; Acceleration=0.5; BrakeRate=1; TurnRate=2000; FootprintX=4; FootprintZ=4; MinWaterDepth=10; WaterLine=4; Floater=1; Builder=1; WorkerTime=300; MobileFactory=1; BuildStanding=1;"),
        unit("TANK", &format!("{MOVER} MaxVelocity=2; BuildTime=600; BuildCostMetal=60; BuildCostEnergy=600;")),
        unit("PLANE", "CanFly=1; CanMove=1; MaxVelocity=5; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; FootprintX=1; FootprintZ=1; BuildTime=300;"),
        unit("TOWER", "FootprintX=2; FootprintZ=2; BuildTime=300;"),
        // A commander of little build power, and a bunker it takes a hundred seconds to build alone.
        unit("COMMANDER", &format!("{MOVER} MaxVelocity=1; Builder=1; WorkerTime=30; BuildDistance=120;")),
        unit("BUNKER", "FootprintX=2; FootprintZ=2; BuildTime=3000;"),
        ("features/all/rock.tdf".into(), "[ROCK] { footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=10; damage=500; }".into()),
    ]);
    for name in ["FATBOY", "SLOWBOY", "BAYBOY", "DIPBOY", "SHUTBOY"] {
        let fatboy = data.unit_id(name).unwrap();
        data.units[fatboy].build_options = vec!["TANK".into(), "PLANE".into(), "TOWER".into()];
    }
    let barge = data.unit_id("BARGE").unwrap();
    data.units[barge].build_options = vec!["PLANE".into()];
    let commander = data.unit_id("COMMANDER").unwrap();
    data.units[commander].build_options = vec!["BUNKER".into()];
    let data = Arc::new(data);
    let models = HashMap::from([
        ("objects3d/fatboy.3do".to_string(), model()),
        ("objects3d/slowboy.3do".to_string(), model()),
        ("objects3d/bayboy.3do".to_string(), model()),
        ("scripts/bayboy.cob".to_string(), bay_script(1000, None, false)),
        ("objects3d/dipboy.3do".to_string(), model()),
        ("scripts/dipboy.cob".to_string(), bay_script(0, Some((500, 1000)), false)),
        ("objects3d/shutboy.3do".to_string(), model()),
        ("scripts/shutboy.cob".to_string(), bay_script(1000, None, true)),
    ]);
    let types = Arc::new(UnitTypes::compile(&data, &|p| models.get(p).cloned()));
    let cells = 128;
    let map = TntMap { width: cells as u32, height: cells as u32, sea_level, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![FEATURE_NONE; cells * cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7);
    for p in &mut sim.players {
        p.endless = true;
    }
    sim.cheats_allowed = true;
    sim
}

fn put(sim: &mut Sim, name: &str, x: i64, z: i64) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
}

/// A unit put on the ground (or the sea bed) where it is.
fn put_down(sim: &mut Sim, name: &str, x: i64, z: i64) -> UnitId {
    let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
    sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)), 0, true).unwrap()
}

/// Whether a factory stands still: at rest, nowhere to go.
fn standing(sim: &Sim, id: UnitId) -> bool {
    let f = sim.unit(id).unwrap();
    f.speed == Fx::ZERO && f.path_goal.is_none() && f.path.is_empty()
}

fn go(sim: &mut Sim, id: UnitId, x: i64, z: i64) {
    sim.step(&[Command::Order { player: 0, units: vec![id], order: Order::Move(FxVec3::from_ints(x, 0, z)), queue: false }]);
}

fn run(sim: &mut Sim, ticks: u32) {
    for _ in 0..ticks {
        sim.step(&[]);
        sim.take_events();
    }
}

fn produce(sim: &mut Sim, factory: UnitId, name: &str) {
    let type_id = sim.types.id(name).unwrap();
    sim.step(&[Command::Produce { player: 0, factory, type_id, count: 1 }]);
}

#[test]
fn a_factory_that_moves_builds_on_itself_as_it_goes_and_sets_its_unit_down_behind_it() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 400, 600);
    let t = sim.unit_type(sim.unit(fatboy).unwrap()).clone();
    assert!(t.is_factory && t.mobile_factory, "a factory that moves");
    assert_eq!(t.build_piece, t.model.piece_index("pad"));
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Move(FxVec3::from_ints(1600, 0, 600)), queue: false }]);
    produce(&mut sim, fatboy, "TANK");
    let start = sim.unit(fatboy).unwrap().pos;
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    for _ in 0..30 {
        sim.step(&[]);
        let (f, p) = (sim.unit(fatboy).unwrap(), sim.unit(tank).unwrap());
        assert_eq!((p.carried_by, p.factory), (Some(fatboy), Some(fatboy)), "built on it");
        assert_eq!(p.pos, piece_world_position(f, &t, f.cob.as_ref(), t.build_piece.unwrap()), "at its build piece");
    }
    assert!(sim.unit(tank).unwrap().build_progress > Fx::from_ratio(1, 3), "built on as it goes");
    assert!(!sim.unit(fatboy).unwrap().pos.within_xz(start, Fx::from_int(20)), "the factory on its way");
    for _ in 0..30 * 3 {
        if sim.unit(tank).unwrap().carried_by.is_none() {
            break;
        }
        sim.step(&[]);
    }
    let (f, p) = (sim.unit(fatboy).unwrap(), sim.unit(tank).unwrap());
    assert!(p.is_complete() && p.carried_by.is_none() && p.factory.is_none(), "done and let go");
    assert_eq!(p.pos.y, Fx::from_int(60), "on the ground");
    assert!(p.pos.x < f.pos.x - Fx::from_int(32), "set down behind it, as it goes east: {:?} {:?}", p.pos, f.pos);
    assert!(f.factory_queue.is_empty() && f.build.is_none());
}

/// Its player's orders, given while it builds on itself (a move, an attack, a stop, none queued),
/// are its going about: the unit on it is built on and let go, and no other is started beside it.
#[test]
fn orders_given_while_it_builds_leave_its_unit_on_it_built() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 400, 600);
    produce(&mut sim, fatboy, "TANK");
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    let tank_type = sim.types.id("TANK").unwrap();
    for order in [Order::Move(FxVec3::from_ints(1600, 0, 600)), Order::Stop, Order::Move(FxVec3::from_ints(1600, 0, 900))] {
        run(&mut sim, 5);
        sim.step(&[Command::Order { player: 0, units: vec![fatboy], order, queue: false }]);
        assert_eq!(sim.unit(fatboy).unwrap().build.map(|j| j.target), Some(tank), "still building it");
    }
    for _ in 0..30 * 4 {
        if sim.unit(tank).unwrap().carried_by.is_none() {
            break;
        }
        sim.step(&[]);
    }
    let p = sim.unit(tank).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none() && p.factory.is_none(), "done and let go");
    let tanks = sim.units().filter(|u| !u.dead && u.type_id == tank_type).count();
    assert_eq!(tanks, 1, "no other started beside it");
    assert!(sim.unit(fatboy).unwrap().build.is_none() && sim.unit(fatboy).unwrap().factory_queue.is_empty());
}

#[test]
fn an_aircraft_takes_off_from_it() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    produce(&mut sim, fatboy, "PLANE");
    let plane = sim.unit(fatboy).unwrap().build.expect("building").target;
    for _ in 0..30 * 3 {
        if sim.unit(plane).unwrap().carried_by.is_none() {
            break;
        }
        sim.step(&[]);
    }
    let p = sim.unit(plane).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none(), "let go");
    assert!(!p.landed && p.pos.y > Fx::from_int(100), "in flight: {:?}", p.pos);
    // It flies clear of the factory (made inside a carrier's hull, it does not stay there).
    for _ in 0..30 * 5 {
        sim.step(&[]);
    }
    let (f, p) = (sim.unit(fatboy).unwrap(), sim.unit(plane).unwrap());
    let reach = sim.unit_type(f).radius;
    assert!(!p.pos.within_xz(f.pos, reach), "clear of it: {:?} {:?}", p.pos, f.pos);
}

#[test]
fn it_makes_its_units_from_its_queue_and_no_building_from_it() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    let tank = sim.types.id("TANK").unwrap();
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Build { type_id: tank, pos: FxVec3::from_ints(700, 60, 700) }, queue: false }]);
    assert!(sim.unit(fatboy).unwrap().orders.is_empty(), "no unit of its menu built in the field");
    let units = sim.unit_count();
    produce(&mut sim, fatboy, "TOWER");
    sim.step(&[]);
    assert!(sim.unit(fatboy).unwrap().factory_queue.is_empty() && sim.unit_count() == units, "a building left out of its queue");
}

/// Guarding a commander at work, it helps with what the commander builds, as any builder guarding
/// one does: the unit on it waits meanwhile, and is built on and let go once that is done.
#[test]
fn guarding_a_commander_at_work_it_helps_then_goes_on_with_its_own_unit() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    let commander = put(&mut sim, "COMMANDER", 600, 700);
    produce(&mut sim, fatboy, "TANK");
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    run(&mut sim, 10);
    let bunker = sim.types.id("BUNKER").unwrap();
    sim.step(&[
        Command::Order { player: 0, units: vec![commander], order: Order::Build { type_id: bunker, pos: FxVec3::from_ints(680, 60, 640) }, queue: false },
        Command::Order { player: 0, units: vec![fatboy], order: Order::Guard(commander), queue: false },
    ]);
    // Alone the commander would take a hundred seconds; helped, about nine.
    let built = (0..30 * 20).find(|_| {
        sim.step(&[]);
        sim.units().any(|u| u.type_id == bunker && u.is_complete())
    });
    assert!(built.is_some(), "the bunker built with its help: {:?}", sim.units().find(|u| u.type_id == bunker).map(|u| u.build_progress));
    for _ in 0..30 * 5 {
        if sim.unit(tank).unwrap().carried_by.is_none() {
            break;
        }
        sim.step(&[]);
    }
    let p = sim.unit(tank).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none() && p.factory.is_none(), "its own unit then done and let go");
    let f = sim.unit(fatboy).unwrap();
    assert!(f.factory_queue.is_empty() && f.build.is_none());
    assert_eq!(f.orders.front(), Some(&Order::Guard(commander)), "still guarding");
}

/// On its way to work in the field (a repair far off), it builds on the unit on it as it goes, as it
/// does on any other order: done and let go before it gets there. There it mends.
#[test]
fn on_its_way_to_work_in_the_field_it_builds_on() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 400, 600);
    let tower = put(&mut sim, "TOWER", 900, 600);
    sim.set_health(tower, Fx::from_int(100));
    produce(&mut sim, fatboy, "TANK");
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Repair(tower), queue: false }]);
    let (before, start) = (sim.unit(tank).unwrap().build_progress, sim.unit(fatboy).unwrap().pos);
    run(&mut sim, 20);
    assert!(sim.unit(tank).unwrap().build_progress > before, "built on as it goes");
    assert!(!sim.unit(fatboy).unwrap().pos.within_xz(start, Fx::from_int(10)), "on its way");
    let mended = (0..30 * 40).find(|_| {
        sim.step(&[]);
        sim.unit(tower).unwrap().health == Fx::from_int(1000)
    });
    assert!(mended.is_some(), "the tower mended: {:?}", sim.unit(tower).unwrap().health);
    let p = sim.unit(tank).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none(), "its unit done and let go on the way");
    run(&mut sim, 2);
    let f = sim.unit(fatboy).unwrap();
    assert!(f.factory_queue.is_empty() && f.build.is_none() && f.orders.is_empty(), "the repair done");
}

/// Sent to reclaim with a unit on it, it reclaims at once, its nano stream on what it reclaims, and
/// the unit on it waits meanwhile; done, it builds on and lets it go.
#[test]
fn reclaiming_with_a_unit_on_it_the_unit_waits() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    let rock = sim.place_feature("ROCK", FxVec3::from_ints(690, 60, 600), 0).unwrap();
    produce(&mut sim, fatboy, "TANK");
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    run(&mut sim, 5);
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Reclaim(rock), queue: false }]);
    let before = sim.unit(tank).unwrap().build_progress;
    let (mut streamed, mut waited) = (false, true);
    for _ in 0..30 * 10 {
        sim.step(&[]);
        streamed |= sim.take_events().iter().any(|e| matches!(e, SimEvent::Reclaiming { builder, .. } if *builder == fatboy));
        if !sim.features[rock].alive {
            break;
        }
        waited &= sim.unit(tank).unwrap().build_progress == before;
    }
    assert!(!sim.features[rock].alive && streamed, "reclaimed, its nano stream on it");
    assert!(waited, "its unit waiting meanwhile");
    for _ in 0..30 * 3 {
        if sim.unit(tank).unwrap().carried_by.is_none() {
            break;
        }
        sim.step(&[]);
    }
    let p = sim.unit(tank).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none(), "then done and let go");
}

/// A unit taken off its queue as it is finished on it (before it is let go) is let go all the same,
/// and the next one queued, of another kind, stays queued.
#[test]
fn a_unit_dequeued_as_it_is_finished_leaves_the_next_in_its_queue() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    produce(&mut sim, fatboy, "TANK");
    produce(&mut sim, fatboy, "PLANE");
    let tank = sim.unit(fatboy).unwrap().build.expect("building").target;
    for _ in 0..30 * 4 {
        if sim.unit(tank).unwrap().is_complete() {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(tank).unwrap().is_complete() && sim.unit(tank).unwrap().carried_by == Some(fatboy), "finished, not let go yet");
    let tank_type = sim.types.id("TANK").unwrap();
    sim.step(&[Command::Produce { player: 0, factory: fatboy, type_id: tank_type, count: -1 }]);
    assert!(sim.unit(tank).unwrap().carried_by.is_none(), "let go");
    assert_eq!(sim.unit(fatboy).unwrap().factory_queue.iter().copied().collect::<Vec<_>>(), [sim.types.id("PLANE").unwrap()], "the next stays queued");
}

#[test]
fn its_unit_dies_with_it() {
    let mut sim = field();
    let fatboy = put(&mut sim, "FATBOY", 600, 600);
    produce(&mut sim, fatboy, "TANK");
    let tank = sim.unit(fatboy).unwrap().build.unwrap().target;
    sim.step(&[]);
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![fatboy]) }]);
    for _ in 0..3 {
        sim.step(&[]);
    }
    assert!(sim.unit(tank).is_none_or(|u| u.dead));
}

#[test]
fn factories_that_move_play_the_same_on_every_computer() {
    let play = || {
        let mut sim = field();
        let fatboy = put(&mut sim, "FATBOY", 400, 600);
        sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Move(FxVec3::from_ints(1600, 0, 900)), queue: false }]);
        produce(&mut sim, fatboy, "TANK");
        produce(&mut sim, fatboy, "PLANE");
        (0..30 * 8).map(|_| {
            sim.step(&[]);
            sim.checksum()
        }).collect::<Vec<u64>>()
    };
    assert_eq!(play(), play());
}

/// One that builds standing starts nothing while it goes: sent off with a unit queued in the same
/// tick, it goes, the unit still queued; once it stands it starts it, builds it and lets it go
/// there, behind it.
#[test]
fn one_that_builds_standing_starts_nothing_on_the_move() {
    let mut sim = field();
    let slowboy = put(&mut sim, "SLOWBOY", 300, 600);
    let t = sim.unit_type(sim.unit(slowboy).unwrap()).clone();
    assert!(t.mobile_factory && t.build_standing, "a factory that moves and builds standing");
    let tank_type = sim.types.id("TANK").unwrap();
    sim.step(&[
        Command::Order { player: 0, units: vec![slowboy], order: Order::Move(FxVec3::from_ints(700, 0, 600)), queue: false },
        Command::Produce { player: 0, factory: slowboy, type_id: tank_type, count: 1 },
    ]);
    let start = sim.unit(slowboy).unwrap().pos;
    let (mut moved, mut started) = (0, None);
    for tick in 0..30 * 30 {
        let f = sim.unit(slowboy).unwrap();
        if !standing(&sim, slowboy) {
            moved += 1;
            assert!(f.build.is_none(), "nothing started on the move (tick {tick})");
            assert_eq!(f.build_hold, Some(BuildHold::Moving));
            assert_eq!(f.factory_queue.front(), Some(&tank_type), "still queued");
        } else if f.build.is_some() && started.is_none() {
            started = Some(f.pos);
        }
        if sim.units().any(|u| u.type_id == tank_type && u.is_complete() && u.carried_by.is_none()) {
            break;
        }
        sim.step(&[]);
    }
    assert!(moved > 300, "it went: {moved} ticks");
    let at = started.expect("started once it stood");
    assert!(at.within_xz(FxVec3::from_ints(700, 0, 600), Fx::from_int(24)) && !at.within_xz(start, Fx::from_int(300)), "started where it stopped: {at:?}");
    let f = sim.unit(slowboy).unwrap();
    let p = sim.units().find(|u| u.type_id == tank_type).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none() && p.factory.is_none(), "done and let go");
    assert!(f.build.is_none() && f.factory_queue.is_empty() && f.build_hold.is_none());
}

/// Sent off with a unit on it half built, it goes at once: the unit waits on it, at its build piece,
/// built no further, until it stops; then it is built on (its spray starting again) and let go
/// there.
#[test]
fn sent_off_mid_build_its_unit_waits_on_it_until_it_stops() {
    let mut sim = field();
    let slowboy = put(&mut sim, "SLOWBOY", 300, 600);
    let t = sim.unit_type(sim.unit(slowboy).unwrap()).clone();
    produce(&mut sim, slowboy, "TANK");
    let tank = sim.unit(slowboy).unwrap().build.expect("started, standing").target;
    run(&mut sim, 20);
    let done = sim.unit(tank).unwrap().build_progress;
    assert!(done > Fx::ZERO && done < Fx::from_ratio(1, 2), "{done:?}");
    go(&mut sim, slowboy, 700, 600);
    assert_eq!(sim.unit(tank).unwrap().build_progress, done, "obeyed at once");
    assert_eq!(sim.unit(slowboy).unwrap().build_hold, Some(BuildHold::Moving));
    let start = sim.unit(slowboy).unwrap().pos;
    let (mut moved, mut sprayed) = (0, false);
    for _ in 0..30 * 30 {
        sim.step(&[]);
        let events = sim.take_events();
        let (f, p) = (sim.unit(slowboy).unwrap(), sim.unit(tank).unwrap());
        if p.carried_by.is_none() {
            assert!(standing(&sim, slowboy), "let go standing");
            break;
        }
        assert_eq!(p.pos, piece_world_position(f, &t, f.cob.as_ref(), t.build_piece.unwrap()), "on it, at its build piece");
        if !standing(&sim, slowboy) {
            moved += 1;
            assert_eq!(p.build_progress, done, "built no further on the move");
            assert_eq!(f.build.map(|j| j.target), Some(tank), "still its unit");
        } else {
            sprayed |= events.iter().any(|e| matches!(e, SimEvent::NanoSpray { builder, target } if *builder == slowboy && *target == tank));
        }
    }
    assert!(moved > 300, "it went: {moved} ticks");
    assert!(!sim.unit(slowboy).unwrap().pos.within_xz(start, Fx::from_int(300)), "on its way, and there");
    assert!(sprayed, "taken up again once it stood");
    let p = sim.unit(tank).unwrap();
    assert!(p.is_complete() && p.carried_by.is_none() && p.factory.is_none(), "done and let go");
}

/// A unit finished on it as it is sent off is let go only once it stops, not on the way.
#[test]
fn a_unit_finished_as_it_is_sent_off_is_let_go_only_once_it_stops() {
    let mut sim = field();
    let slowboy = put(&mut sim, "SLOWBOY", 300, 600);
    produce(&mut sim, slowboy, "TANK");
    let tank = sim.unit(slowboy).unwrap().build.expect("started").target;
    for _ in 0..30 * 4 {
        if sim.unit(tank).unwrap().is_complete() {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(tank).unwrap().is_complete() && sim.unit(tank).unwrap().carried_by == Some(slowboy), "finished, not let go yet");
    go(&mut sim, slowboy, 700, 600);
    let mut moved = 0;
    for _ in 0..30 * 30 {
        if sim.unit(tank).unwrap().carried_by.is_none() {
            break;
        }
        moved += !standing(&sim, slowboy) as u32;
        sim.step(&[]);
    }
    let (f, p) = (sim.unit(slowboy).unwrap(), sim.unit(tank).unwrap());
    assert!(moved > 300, "carried along: {moved} ticks");
    assert!(p.carried_by.is_none() && f.pos.within_xz(FxVec3::from_ints(700, 0, 600), Fx::from_int(24)), "let go where it stopped: {:?}", f.pos);
    assert!(p.pos.x < f.pos.x - Fx::from_int(32), "behind it: {:?} {:?}", p.pos, f.pos);
}

/// One that walks builds nothing standing on the sea bed, and says so (once); walked out onto land,
/// it builds there. A ship that builds standing builds on the water.
#[test]
fn one_that_walks_builds_nothing_on_the_sea_bed() {
    let mut sim = field_with_sea();
    let slowboy = put_down(&mut sim, "SLOWBOY", 1800, 600);
    assert!(sim.in_water(sim.unit(slowboy).unwrap()), "on the sea bed");
    let tank_type = sim.types.id("TANK").unwrap();
    produce(&mut sim, slowboy, "TANK");
    let mut said = sim.take_events().iter().filter(|e| matches!(e, SimEvent::OrderFailed { unit, reason } if *unit == slowboy && reason.contains("sea bed"))).count();
    for _ in 0..60 {
        sim.step(&[]);
        said += sim.take_events().iter().filter(|e| matches!(e, SimEvent::OrderFailed { unit, .. } if *unit == slowboy)).count();
    }
    let f = sim.unit(slowboy).unwrap();
    assert_eq!(said, 1, "said so once");
    assert!(f.build.is_none() && f.factory_queue.front() == Some(&tank_type), "nothing started");
    assert_eq!(f.build_hold, Some(BuildHold::SeaBed));
    go(&mut sim, slowboy, 1000, 600);
    let mut started = None;
    for _ in 0..30 * 40 {
        sim.step(&[]);
        let f = sim.unit(slowboy).unwrap();
        if f.build.is_some() && started.is_none() {
            started = Some(f.pos);
        }
        if sim.units().any(|u| u.type_id == tank_type && u.is_complete() && u.carried_by.is_none()) {
            break;
        }
    }
    let at = started.expect("started on land");
    assert!(!sim.in_water_at(sim.unit(slowboy).unwrap().type_id, at) && at.x < Fx::from_int(1100), "started on land: {at:?}");
    assert!(sim.units().any(|u| u.type_id == tank_type && u.is_complete() && u.carried_by.is_none()), "built and let go there");
    // A ship builds where it floats.
    let barge = put_down(&mut sim, "BARGE", 1800, 1200);
    produce(&mut sim, barge, "PLANE");
    assert!(sim.unit(barge).unwrap().build.is_some(), "a ship builds on the water");
    assert_eq!(sim.unit(barge).unwrap().build_hold, None);
}

/// One whose script readies it (`StartBuilding` raising its build stance once its bay is open, as
/// Supreme Commander's Fatboy's does) starts a unit, and builds on it, only with the stance up:
/// told to build, it waits the second its bay takes to open; sent off mid-build, its script told
/// nothing (its bay left open, the unit on it waiting, as Forged Alliance's Fatboy keeps its bay
/// open), it builds no further until it has stopped, and then at once; and it opens its bay again
/// for the next unit.
#[test]
fn one_whose_script_readies_it_builds_only_with_its_stance_up() {
    let mut sim = field();
    let bayboy = put(&mut sim, "BAYBOY", 300, 600);
    assert!(sim.unit(bayboy).unwrap().stance_is_scripted());
    let tank_type = sim.types.id("TANK").unwrap();
    sim.step(&[Command::Produce { player: 0, factory: bayboy, type_id: tank_type, count: 2 }]);
    // (Ticks it waits readying, nothing started on it, nothing built: its stance raised by the
    // script as the last of them ends, seen by its production the tick after, the scripts' turn
    // coming after the factories'.)
    let wait = |sim: &mut Sim, progress: Option<(UnitId, Fx)>| {
        let mut ticks = 0;
        while sim.unit(bayboy).unwrap().build_hold == Some(BuildHold::Readying) {
            let f = sim.unit(bayboy).unwrap();
            match progress {
                Some((p, done)) => assert_eq!(sim.unit(p).unwrap().build_progress, done, "built no further readying"),
                None => assert!(f.build.is_none(), "nothing started readying"),
            }
            ticks += 1;
            assert!(ticks < 90, "ready in the end");
            sim.step(&[]);
        }
        assert!(sim.unit(bayboy).unwrap().in_build_stance, "ready, its stance up");
        ticks
    };
    let ready = wait(&mut sim, None);
    assert!((28..=34).contains(&ready), "its bay a second opening: {ready} ticks");
    sim.step(&[]);
    let f = sim.unit(bayboy).unwrap();
    assert!(f.in_build_stance && f.build_hold.is_none());
    let tank = f.build.expect("started once its stance was up").target;
    run(&mut sim, 20);
    let done = sim.unit(tank).unwrap().build_progress;
    assert!(done > Fx::ZERO && done < Fx::from_ratio(1, 2), "{done:?}");
    // Sent off: its script told nothing, its stance kept (its bay left open, the unit on it
    // waiting); built no further on the way.
    go(&mut sim, bayboy, 500, 600);
    let f = sim.unit(bayboy).unwrap();
    assert!(f.build_hold == Some(BuildHold::Moving) && f.in_build_stance, "its bay left open as it sets off");
    let mut moved = 0;
    while !standing(&sim, bayboy) || sim.unit(bayboy).unwrap().build_hold == Some(BuildHold::Moving) {
        assert_eq!(sim.unit(tank).unwrap().build_progress, done, "built no further on the move");
        assert!(sim.unit(bayboy).unwrap().in_build_stance, "its bay open on its way");
        moved += 1;
        assert!(moved < 30 * 30, "there in the end");
        sim.step(&[]);
    }
    assert!(moved > 150, "it went: {moved} ticks");
    // Stopped: built on at once, its bay open (no readying), its spray on.
    assert_eq!(sim.unit(bayboy).unwrap().build_hold, None, "built on at once, its bay open");
    let sprayed = (0..5).any(|_| {
        sim.step(&[]);
        sim.take_events().iter().any(|e| matches!(e, SimEvent::NanoSpray { builder, target } if *builder == bayboy && *target == tank))
    });
    assert!(sprayed && sim.unit(tank).unwrap().build_progress > done, "taken up again at once");
    // Done and let go, its script told to stop; the next readies again before it starts.
    let mut ticks = 0;
    while sim.unit(tank).unwrap().carried_by.is_some() {
        ticks += 1;
        assert!(ticks < 30 * 5, "finished");
        sim.step(&[]);
    }
    let next = |sim: &Sim| sim.units().find(|u| u.type_id == tank_type && u.id != tank).map(|u| u.id);
    assert!(next(&sim).is_none() && !sim.unit(bayboy).unwrap().in_build_stance, "its stance dropped as it lets its unit go");
    sim.step(&[]);
    let ready = wait(&mut sim, None);
    assert!((28..=34).contains(&ready), "its bay opened again for the next: {ready} ticks");
    sim.step(&[]);
    assert!(next(&sim).is_some_and(|p| sim.unit(bayboy).unwrap().build.is_some_and(|j| j.target == p)), "the next started once its stance was up");
}

/// Sent off as it readies, its bay opening with nothing on it yet: its script told to stop (no stance
/// raised on its way), nothing started on the move; stopped, it readies anew (its script told to
/// build again, its bay a second opening) and starts its unit.
#[test]
fn sent_off_as_it_readies_its_script_is_told_to_stop() {
    let mut sim = field();
    let bayboy = put(&mut sim, "BAYBOY", 300, 600);
    produce(&mut sim, bayboy, "TANK");
    run(&mut sim, 10);
    let f = sim.unit(bayboy).unwrap();
    assert!(f.build_hold == Some(BuildHold::Readying) && f.build.is_none() && !f.in_build_stance, "readying, its bay opening");
    go(&mut sim, bayboy, 500, 600);
    let mut moved = 0;
    while !standing(&sim, bayboy) || sim.unit(bayboy).unwrap().build_hold == Some(BuildHold::Moving) {
        let f = sim.unit(bayboy).unwrap();
        assert!(f.build.is_none() && !f.in_build_stance, "nothing started, no stance on its way (tick {moved})");
        moved += 1;
        assert!(moved < 30 * 30, "there in the end");
        sim.step(&[]);
    }
    assert!(moved > 60, "on its way longer than its bay takes to open: {moved} ticks");
    let mut ready = 0;
    while sim.unit(bayboy).unwrap().build.is_none() {
        assert_eq!(sim.unit(bayboy).unwrap().build_hold, Some(BuildHold::Readying), "readying anew");
        ready += 1;
        assert!(ready < 90, "started in the end");
        sim.step(&[]);
    }
    assert!((28..=35).contains(&ready), "its bay a second opening, once stopped: {ready} ticks");
}

/// Sent off without its script told anything, the unit on it waiting, its script shut its bay by
/// itself; stopped mid-build and readying (its script opening the bay again), its unit taken off its
/// queue: taken apart, its script told to stop, it readies again for the next one queued (its script
/// told to build again), not waiting for a stance its script will no longer raise.
#[test]
fn its_unit_taken_off_its_queue_as_it_readies_it_readies_for_the_next() {
    let mut sim = field();
    let shutboy = put(&mut sim, "SHUTBOY", 300, 600);
    produce(&mut sim, shutboy, "TANK");
    produce(&mut sim, shutboy, "PLANE");
    let tank = readying_after_a_move(&mut sim, shutboy, |_| None);
    run(&mut sim, 5);
    let f = sim.unit(shutboy).unwrap();
    assert!(f.build_hold == Some(BuildHold::Readying) && !f.in_build_stance, "its bay still opening");
    let tank_type = sim.types.id("TANK").unwrap();
    sim.step(&[Command::Produce { player: 0, factory: shutboy, type_id: tank_type, count: -1 }]);
    assert!(sim.unit(tank).is_none_or(|t| t.dead), "taken apart");
    let started = next_started(&mut sim, shutboy, tank);
    assert_eq!(sim.unit(started).unwrap().type_id, sim.types.id("PLANE").unwrap(), "the next queued");
}

/// The same with its unit gone another way as it readies (blown up by its player): it readies again
/// and starts the next.
#[test]
fn its_unit_gone_as_it_readies_it_readies_for_the_next() {
    // (Played twice the same: first to find the tick it starts readying once stopped, then with its
    // unit's countdown to blowing up begun on the way, to end a few ticks after that.)
    let play = |blow_up_at: Option<u64>| {
        let mut sim = field();
        let shutboy = put(&mut sim, "SHUTBOY", 300, 600);
        produce(&mut sim, shutboy, "TANK");
        produce(&mut sim, shutboy, "PLANE");
        let tank = readying_after_a_move(&mut sim, shutboy, |sim| (Some(sim.tick) == blow_up_at).then_some(Command::SelfDestruct { player: 0, units: vec![sim.unit(shutboy).unwrap().build.unwrap().target] }));
        (sim, shutboy, tank)
    };
    let (sim, _, _) = play(None);
    let readying = sim.tick;
    // (Five seconds' countdown: `SELF_DESTRUCT_TICKS`.)
    let (mut sim, shutboy, tank) = play(Some(readying - 150 + 8));
    assert_eq!(sim.tick, readying, "played the same");
    assert!(sim.unit(tank).unwrap().self_destruct_at.is_some(), "its countdown under way");
    let mut ticks = 0;
    while sim.unit(tank).is_some_and(|t| !t.dead) {
        ticks += 1;
        assert!(ticks < 20, "blown up as it readies");
        assert_eq!(sim.unit(shutboy).unwrap().build_hold, Some(BuildHold::Readying), "readying still");
        sim.step(&[]);
    }
    next_started(&mut sim, shutboy, tank);
}

/// A factory that builds standing whose script shuts its bay on its way (SHUTBOY), a unit queued:
/// readied, its unit started and built a while, then sent off and stopped again, readying again (its
/// script opening the bay again), the unit on it waiting. `command` gives a command for the tick, if
/// any, on the way. Its unit.
fn readying_after_a_move(sim: &mut Sim, factory: UnitId, command: impl Fn(&Sim) -> Option<Command>) -> UnitId {
    let mut ticks = 0;
    while sim.unit(factory).unwrap().build.is_none() {
        ticks += 1;
        assert!(ticks < 90, "started");
        sim.step(&[]);
    }
    let product = sim.unit(factory).unwrap().build.unwrap().target;
    run(sim, 20);
    go(sim, factory, 450, 600);
    ticks = 0;
    while !standing(sim, factory) || sim.unit(factory).unwrap().build_hold != Some(BuildHold::Readying) {
        ticks += 1;
        assert!(ticks < 30 * 30, "stopped and readying");
        let commands: Vec<Command> = command(sim).into_iter().collect();
        sim.step(&commands);
    }
    assert_eq!(sim.unit(factory).unwrap().build.map(|j| j.target), Some(product), "its unit on it, waiting");
    product
}

/// The next unit a factory that builds standing starts (not `gone`), once it has readied again:
/// within the three seconds that takes at the most, after the one its bay takes to open.
fn next_started(sim: &mut Sim, factory: UnitId, gone: UnitId) -> UnitId {
    let mut ticks = 0;
    loop {
        let f = sim.unit(factory).unwrap();
        if let Some(job) = f.build.filter(|j| j.target != gone) {
            assert!(ticks >= 28, "its bay opened again first: {ticks} ticks");
            assert!(f.in_build_stance, "started with its stance up");
            return job.target;
        }
        ticks += 1;
        assert!(ticks < 90, "readied again and started the next: held {:?}, its stance {}", f.build_hold, if f.in_build_stance { "up" } else { "down" });
        sim.step(&[]);
    }
}

/// One that builds standing, its player at the unit limit: its script told nothing over and over,
/// its bay left shut, nothing started; with room again, it readies and starts its unit.
#[test]
fn one_that_builds_standing_waits_shut_at_the_unit_limit() {
    let mut sim = field();
    let bayboy = put(&mut sim, "BAYBOY", 300, 600);
    let tank_type = sim.types.id("TANK").unwrap();
    let have = sim.players[0].unit_count;
    sim.unit_limit = have;
    sim.step(&[Command::Produce { player: 0, factory: bayboy, type_id: tank_type, count: 1 }]);
    for _ in 0..90 {
        sim.step(&[]);
        let f = sim.unit(bayboy).unwrap();
        assert!(f.build.is_none() && f.build_hold.is_none() && !f.in_build_stance, "waits shut at the limit: {:?}", f.build_hold);
    }
    sim.unit_limit = have + 1;
    let mut ticks = 0;
    while sim.unit(bayboy).unwrap().build.is_none() {
        ticks += 1;
        assert!(ticks < 90, "started once there is room");
        sim.step(&[]);
    }
    assert!(ticks >= 28, "readied first, its bay opened: {ticks} ticks");
}

/// One whose script drops its build stance by itself as it builds waits for the script to raise it
/// again (not telling it `StartBuilding` again), its unit built no further meanwhile.
#[test]
fn one_whose_script_drops_its_stance_waits_for_it() {
    let mut sim = field();
    let dipboy = put(&mut sim, "DIPBOY", 300, 600);
    produce(&mut sim, dipboy, "TANK");
    let mut ticks = 0;
    while sim.unit(dipboy).unwrap().build.is_none() {
        ticks += 1;
        assert!(ticks < 5, "started at once, its stance up as it is told");
        sim.step(&[]);
    }
    let tank = sim.unit(dipboy).unwrap().build.unwrap().target;
    // (Its progress tick by tick, and its hold, for two seconds.)
    let mut seen = Vec::new();
    for _ in 0..60 {
        sim.step(&[]);
        let f = sim.unit(dipboy).unwrap();
        seen.push((sim.unit(tank).unwrap().build_progress, f.build_hold, f.in_build_stance));
    }
    let stalled: Vec<usize> = (1..seen.len()).filter(|&k| seen[k].0 == seen[k - 1].0 && seen[k].0 < Fx::ONE).collect();
    assert!((28..=32).contains(&stalled.len()), "built no further for the second its stance was down: {} ticks", stalled.len());
    assert!(stalled.windows(2).all(|w| w[1] == w[0] + 1), "in one stretch: {stalled:?}");
    assert!(stalled.iter().all(|&k| seen[k].1 == Some(BuildHold::Readying)), "waiting for its stance meanwhile");
    assert!(seen.last().unwrap().0 > seen[*stalled.last().unwrap()].0, "and built on once it was up again");
}

#[test]
fn factories_that_build_standing_play_the_same_on_every_computer() {
    let play = || {
        let mut sim = field_with_sea();
        let slowboy = put(&mut sim, "SLOWBOY", 400, 600);
        let bayboy = put(&mut sim, "BAYBOY", 400, 1200);
        for f in [slowboy, bayboy] {
            produce(&mut sim, f, "TANK");
            produce(&mut sim, f, "TANK");
        }
        run(&mut sim, 20);
        go(&mut sim, slowboy, 1800, 900);
        go(&mut sim, bayboy, 900, 1200);
        (0..30 * 30).map(|k| {
            if k == 30 * 20 {
                go(&mut sim, slowboy, 600, 900);
            }
            sim.step(&[]);
            sim.checksum()
        }).collect::<Vec<u64>>()
    };
    assert_eq!(play(), play());
}
