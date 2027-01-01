//! Missiles as their weapons' speeds say, and shots leaving from where their scripts put their
//! firing pieces. Made-up units and weapons on flat ground.

use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use ta_formats::cob::{CobFunction, CobScript, op};

use crate::Command;
use crate::cob::CobProgram;
use crate::defs::{ModelDef, PieceDef};

/// Weapons for these tests: a gun; a vertical launcher whose missiles leave faster than their top
/// speed (a negative `weaponvelocity`) and slow down as they fly (`weaponacceleration` negative);
/// the same, gathering speed as TA's launchers do; and one launched "upright" at a negative speed.
const WEAPONS: &str = "
    [GUN] { tolerance=65535; range=400; reloadtime=1; weaponvelocity=500; rendertype=0; [DAMAGE] { default=1; } }
    [SLOWING] { tolerance=65535; range=600; reloadtime=2; rendertype=1; vlaunch=1; tracks=1; selfprop=1; twophase=1;
        startvelocity=600; weaponvelocity=-5; weaponacceleration=-60; turnrate=60000;
        weapontimer=0.5; flighttime=3; areaofeffect=40; [DAMAGE] { default=1; } }
    [GATHERING] { tolerance=65535; range=600; reloadtime=2; rendertype=1; vlaunch=1; tracks=1; selfprop=1; twophase=1;
        startvelocity=200; weaponvelocity=500; weaponacceleration=150; turnrate=60000;
        weapontimer=0.5; flighttime=3; areaofeffect=40; [DAMAGE] { default=1; } }
    [DROP] { tolerance=65535; range=300; reloadtime=2; rendertype=1; vlaunch=1; guidance=1; selfprop=1; twophase=1;
        startvelocity=-300; weaponvelocity=-300; weaponacceleration=-2; turnrate=40000;
        weapontimer=900; flighttime=900; areaofeffect=40; [DAMAGE] { default=1; } }
";

/// A game of made-up units (`UnitName` and their FBI keys) on flat ground 60 high, 1024 px a side.
fn game_of(units: &[(&str, &str)]) -> Sim {
    game_with(units, WEAPONS, 64)
}

/// [`game_of`] with these weapons, `side` tiles (16 px) a side.
fn game_with(units: &[(&str, &str)], weapons: &str, side: u32) -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-launch-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    for &(name, keys) in units {
        let sight = if keys.contains("SightDistance") { "" } else { "SightDistance=900;" };
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; MaxDamage=1000; {sight} {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/launch.tdf"), weapons).unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let data = Arc::new(ta_data::GameData::load(&vfs));
    let types = Arc::new(crate::UnitTypes::compile(&data, &|_| None));
    std::fs::remove_dir_all(dir).unwrap();
    let map = ta_formats::tnt::TntMap { width: side, height: side, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; (side * side) as usize], features: vec![ta_formats::tnt::FEATURE_NONE; (side * side) as usize], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|i| crate::PlayerSetup { side: "ARM".into(), color: i, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
    sim.vision.set_all(0, crate::vision::LOS);
    sim
}

fn spawn(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 0, z), 0, true).unwrap()
}

/// The unit's first missile launched within `ticks`, sent at `target` by an attack order: where it
/// was each tick it flew, and its speed (px a tick); and whether it went off within 40 px of the
/// target (its blast's reach and the target's size) before its flight time was up.
fn first_flight(sim: &mut Sim, launcher: UnitId, target: UnitId, ticks: u32) -> (Vec<(FxVec3, Fx)>, bool) {
    let order = [Command::Order { player: 0, units: vec![launcher], order: Order::Attack(Target::Unit(target)), queue: false }];
    let mut missile = None;
    let mut flight = Vec::new();
    for tick in 0..ticks {
        sim.step(if tick == 0 { &order } else { &[] });
        let id = missile.or_else(|| sim.projectiles.iter().find(|p| p.owner == launcher).map(|p| p.id));
        let Some(id) = id else { continue };
        missile = Some(id);
        if let Some(p) = sim.projectiles.iter().find(|p| p.id == id) {
            flight.push((p.pos, p.vel.length()));
        } else if let Some((p, _)) = sim.spent.iter().find(|(p, _)| p.id == id) {
            let at = sim.unit(target).unwrap().pos;
            return (flight, p.age < p.ttl && p.pos.distance(at) < Fx::from_int(40) + sim.unit_type(sim.unit(target).unwrap()).radius);
        }
    }
    (flight, false)
}

/// A vertically launched missile that leaves its tube faster than its `weaponvelocity` (a negative
/// one: TA: Escalation's vertical missiles are made so) and has a negative `weaponacceleration`
/// slows down as it flies, from the speed it left at, and gets to its target: it climbs out of its
/// tube at its start speed, turns over and comes down on the target before its flight time is up.
/// (Held to its top speed from its first tick, half a pixel a tick, it hung over the launcher until
/// its flight time was up, and went off there.) One that gathers speed up to its top speed, as TA's
/// own launchers' rockets do, flies as it always did.
#[test]
fn a_missile_launched_faster_than_its_top_speed_slows_down_on_its_way_to_its_target() {
    let mut sim = game_of(&[
        ("BATTERY", "Weapon1=SLOWING; Category=GROUND;"),
        ("RACK", "Weapon1=GATHERING; Category=GROUND;"),
        ("TARGET", "Category=GROUND;"),
    ]);
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 1, cheat: crate::Cheat::Invulnerable(true) }]);
    let battery = spawn(&mut sim, "BATTERY", 0, 300, 700);
    let target = spawn(&mut sim, "TARGET", 1, 300, 350);
    let w = sim.weapon_types.get(sim.unit_type(sim.unit(battery).unwrap()).weapons[0].unwrap()).clone();
    let (start, slowing) = (w.start_velocity, w.acceleration);
    assert!(start > w.velocity && slowing < Fx::ZERO, "it leaves faster than its top speed, and slows");
    let (flight, hit) = first_flight(&mut sim, battery, target, 150);
    assert!(flight.len() > 20, "it flies: {} ticks", flight.len());
    let launched = flight[0].0;
    // Its climb (half a second, 15 ticks): straight up at its start speed, less what it has lost.
    let (top, speed) = flight[13];
    assert!(top.y - launched.y > Fx::from_int(100), "it climbs out of its tube: {:?} from {:?}", top, launched);
    assert!(speed < start && speed > start - slowing.abs() * 16 && speed > Fx::from_int(15), "slowing as it climbs: {speed:?} from {start:?}");
    // Then on, slower and slower, and down onto the target.
    let speeds: Vec<Fx> = flight.iter().map(|&(_, s)| s).collect();
    assert!(speeds.windows(2).all(|s| s[1] <= s[0]), "never gathering speed: {speeds:?}");
    assert!(hit, "it goes off at the target, before its flight time is up: last at {:?}", flight.last());
    assert!(flight.iter().any(|&(p, _)| p.distance(launched) > Fx::from_int(250)), "far from its launcher");

    // TA's way, gathering speed up to its top speed: as it always flew.
    let rack = spawn(&mut sim, "RACK", 0, 600, 700);
    let target = spawn(&mut sim, "TARGET", 1, 600, 350);
    let w = sim.weapon_types.get(sim.unit_type(sim.unit(rack).unwrap()).weapons[0].unwrap()).clone();
    let (flight, hit) = first_flight(&mut sim, rack, target, 150);
    let speeds: Vec<Fx> = flight.iter().map(|&(_, s)| s).collect();
    for (i, &s) in speeds.iter().take(14).enumerate() {
        assert_eq!(s, w.start_velocity + w.acceleration * (i as i64 + 1), "climbing, its start speed and a tick's acceleration a tick");
    }
    // (Once it turns, its speed is read off its velocity, to a hair.)
    let hair = Fx::from_ratio(1, 1000);
    assert!(speeds.windows(2).all(|s| s[1] + hair >= s[0] && s[1] <= w.velocity + hair), "gathering speed up to its top speed: {speeds:?}");
    assert!(hit, "at the target");
}

/// What a missile's acceleration does to its speed: TA's gather speed up to their top speed and
/// hold it; one launched faster than its top speed is not pulled down to it (with no acceleration
/// it holds its start speed); one slowing down slows to its top speed and no further; one launched
/// at a negative speed (straight down, from an upright launch) holds it.
#[test]
fn a_missiles_speed_goes_by_its_acceleration_towards_its_top_speed() {
    let weapon = |keys: &str| {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        data.weapons.push(ta_data::WeaponDef::from_tdf(&ta_formats::tdf::parse(&format!("[W] {{ rendertype=1; guidance=1; tracks=1; selfprop=1; turnrate=30000; {keys} }}")).sections[0]));
        crate::WeaponTypes::compile(&data).types.remove(0)
    };
    let per_tick = |v: i64| Fx::from_int(v) / 30;
    // Gathering speed (TA's): to the top and held there, even from just past it.
    let w = weapon("startvelocity=300; weaponvelocity=600; weaponacceleration=300;");
    assert_eq!(w.speed_after(per_tick(300)), per_tick(300) + w.acceleration);
    assert_eq!(w.speed_after(per_tick(599)), per_tick(600));
    assert_eq!(w.speed_after(per_tick(600) + Fx::EPSILON), per_tick(600), "a hair over its top speed: held to it");
    // Launched faster than its top speed: never pulled down to it.
    let w = weapon("startvelocity=900; weaponvelocity=600;");
    assert_eq!(w.speed_after(per_tick(900)), per_tick(900), "no acceleration: its start speed held");
    // Slowing down from a start over its top speed: to its top speed (here half a pixel a tick, the
    // least a weapon flies at) and no further.
    let w = weapon("startvelocity=900; weaponvelocity=-30; weaponacceleration=-90;");
    assert_eq!(w.speed_after(per_tick(900)), per_tick(900) + w.acceleration);
    assert_eq!(w.speed_after(Fx::from_ratio(1, 2)), Fx::from_ratio(1, 2), "down to its top speed and no further");
    assert!(w.speed_after(per_tick(900)) < per_tick(900) && w.speed_after(per_tick(900)) > per_tick(890));
    // Launched at a negative speed: held there (straight down from an upright launch).
    let w = weapon("vlaunch=1; startvelocity=-300; weaponvelocity=-300; weaponacceleration=-2;");
    assert_eq!(w.speed_after(per_tick(-300)), per_tick(-300));
}

/// Launched "upright" at a negative speed, a weapon's missile goes straight down from its launcher
/// (TA: Escalation's bombers drop their pulse bombs so) and goes off on the ground under it. (Its
/// negative start read as none, it rose half a pixel a tick, for its flight time of minutes.)
#[test]
fn a_missile_launched_upright_at_a_negative_speed_drops_straight_down() {
    let mut sim = game_of(&[("DROPPER", "Weapon1=DROP; Category=GROUND;")]);
    let dropper = spawn(&mut sim, "DROPPER", 0, 400, 400);
    // (Held 200 px over the ground, as an aircraft flies.)
    sim.unit_mut(dropper).unwrap().pos.y += Fx::from_int(200);
    let w = sim.weapon_types.get(sim.unit_type(sim.unit(dropper).unwrap()).weapons[0].unwrap()).clone();
    let below = FxVec3::from_ints(400, 60, 400);
    sim.fire(dropper, 0, &w, Target::Ground(below), below, 0);
    let launched = sim.projectiles[0].pos;
    let mut fell = Vec::new();
    for _ in 0..60 {
        sim.step(&[]);
        match sim.projectiles.iter().find(|p| p.owner == dropper) {
            Some(p) => fell.push(p.pos),
            None => break,
        }
    }
    assert!(fell.iter().all(|p| p.x == launched.x && p.z == launched.z), "straight down");
    assert!(fell.windows(2).all(|p| p[1].y < p[0].y), "falling: {fell:?}");
    let (p, _) = sim.spent.iter().find(|(p, _)| p.owner == dropper).expect("gone off within two seconds");
    assert!(p.age < 30 && (p.pos.y - below.y).abs() <= Fx::from_int(1), "on the ground under it: {:?}", p.pos);
}

/// A way out straight down (`[LAUNCHDIRECTIONS]`: a tube under a hull) sends a missile launched
/// upright straight down it, gathering speed down it as its weapon says for its climb
/// (`weapontimer`). (Taken for one launched upright at a negative speed, which TA's gathering
/// slows, it slowed down its tube and turned back up.)
#[test]
fn a_missile_sent_straight_down_its_way_gathers_speed_down_it() {
    let mut sim = game_of(&[("DIVER", "Weapon1=GATHERING; Category=GROUND; [LAUNCHDIRECTIONS] { tube=0 -1 0; }")]);
    // Its model: a base and the tube under it; its script fires from the tube at once.
    let pieces = vec!["base".to_string(), "tube".to_string()];
    let mut script = CobScript { pieces: pieces.clone(), ..Default::default() };
    for (name, code) in [
        ("Create", vec![op::PUSH_CONSTANT, 0, op::RETURN]),
        ("AimPrimary", vec![op::PUSH_CONSTANT, 1, op::RETURN]),
        ("FirePrimary", vec![op::PUSH_CONSTANT, 0, op::RETURN]),
        ("QueryPrimary", vec![op::CREATE_LOCAL, op::PUSH_CONSTANT, 1, op::POP_LOCAL, 0, op::PUSH_CONSTANT, 0, op::RETURN]),
    ] {
        script.functions.push(CobFunction { name: name.into(), offset: script.code.len() as u32 });
        script.code.extend_from_slice(&code);
    }
    let kind = sim.types.id("DIVER").unwrap();
    let t = &mut Arc::get_mut(&mut sim.types).unwrap().types[kind];
    t.model = Arc::new(ModelDef {
        pieces: vec![
            PieceDef { name: "base".into(), parent: None, offset: FxVec3::ZERO, top: Fx::ZERO },
            PieceDef { name: "tube".into(), parent: Some(0), offset: FxVec3::from_ints(0, -4, 0), top: Fx::ZERO },
        ],
        height: Fx::from_int(24),
        ..Default::default()
    });
    t.model_to_cob = vec![Some(0), Some(1)];
    t.script = Some(Arc::new(CobProgram::new(script, &pieces)));
    t.launch_directions = crate::defs::launch_directions(&t.def, &t.model);
    assert_eq!(t.launch_directions.len(), 1, "the tube's way read");
    let diver = spawn(&mut sim, "DIVER", 0, 400, 400);
    // (Held 300 px over the ground, as an aircraft flies.)
    sim.unit_mut(diver).unwrap().pos.y += Fx::from_int(300);
    let w = sim.weapon_types.get(sim.unit_type(sim.unit(diver).unwrap()).weapons[0].unwrap()).clone();
    assert!(w.vlaunch && w.acceleration > Fx::ZERO && w.launch_ticks > 10);
    let aim = FxVec3::from_ints(700, 60, 400);
    sim.fire(diver, 0, &w, Target::Ground(aim), aim, 0);
    let mut fell = vec![sim.projectiles[0].vel];
    for _ in 1..w.launch_ticks {
        sim.step(&[]);
        fell.push(sim.projectiles.iter().find(|p| p.owner == diver).expect("still climbing").vel);
    }
    assert!(fell.iter().all(|v| v.x.is_zero() && v.z.is_zero() && v.y < Fx::ZERO), "straight down: {fell:?}");
    assert!(fell.windows(2).all(|v| v[1].y == v[0].y - w.acceleration), "gathering speed down it: {fell:?}");
}

/// A unit's script that moves its firing piece away as it aims and back as it fires (TA:
/// Escalation's C.O.R.E. sends its launch points far off as it aims, and brings back the one firing):
/// the shot leaves from where the fire function puts the piece. (Its position read before the fire
/// function ran, the shot left from far off the map and was gone at once.) The query, asked before
/// the fire function runs, names the piece that function brings back: here two, the fire function
/// changing which the next shot takes.
#[test]
fn a_shot_leaves_from_where_the_fire_script_puts_its_firing_piece() {
    let mut sim = game_of(&[("GUNNER", "Weapon1=GUN; Category=GROUND;"), ("TARGET", "Category=GROUND;")]);
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 1, cheat: crate::Cheat::Invulnerable(true) }]);
    // Its model: a base and two muzzles on it, 12 px either side and 20 up, 16 ahead.
    let pieces = vec!["base".to_string(), "left".to_string(), "right".to_string()];
    let mut script = CobScript { pieces: pieces.clone(), static_var_count: 1, ..Default::default() };
    let function = |script: &mut CobScript, name: &str, code: &[u32]| {
        script.functions.push(CobFunction { name: name.into(), offset: script.code.len() as u32 });
        script.code.extend_from_slice(code);
    };
    let far = (3000 * 65536) as u32;
    let move_now = |piece: u32, to: u32| [op::PUSH_CONSTANT, to, op::MOVE_NOW, piece, 0];
    // AimPrimary: both muzzles 3,000 px off, aimed. FirePrimary: the one static 0 names back, the
    // other next. QueryPrimary: the one static 0 names (1 left, 2 right).
    function(&mut script, "Create", &[op::PUSH_CONSTANT, 1, op::POP_STATIC, 0, op::PUSH_CONSTANT, 0, op::RETURN]);
    function(&mut script, "AimPrimary", &[&move_now(1, far)[..], &move_now(2, far), &[op::PUSH_CONSTANT, 1, op::RETURN]].concat());
    let back = |piece: u32, next: u32| [&[op::PUSH_STATIC, 0, op::PUSH_CONSTANT, piece, op::SET_EQUAL, op::JUMP_IF_FALSE, 0][..], &move_now(piece, 0), &[op::PUSH_CONSTANT, next, op::POP_STATIC, 0, op::PUSH_CONSTANT, 0, op::RETURN]].concat();
    let mut fire = back(1, 2);
    let to_right = script.code.len() as u32 + fire.len() as u32;
    // (Not the left: on to the right's check.)
    fire[6] = to_right;
    fire.extend(back(2, 1));
    let end = script.code.len() as u32 + fire.len() as u32;
    fire[to_right as usize - script.code.len() + 6] = end;
    fire.extend([op::PUSH_CONSTANT, 0, op::RETURN]);
    function(&mut script, "FirePrimary", &fire);
    function(&mut script, "QueryPrimary", &[op::CREATE_LOCAL, op::PUSH_STATIC, 0, op::POP_LOCAL, 0, op::PUSH_CONSTANT, 0, op::RETURN]);
    let gunner_type = sim.types.id("GUNNER").unwrap();
    {
        let t = &mut Arc::get_mut(&mut sim.types).unwrap().types[gunner_type];
        t.model = Arc::new(ModelDef {
            pieces: vec![
                PieceDef { name: "base".into(), parent: None, offset: FxVec3::ZERO, top: Fx::ZERO },
                PieceDef { name: "left".into(), parent: Some(0), offset: FxVec3::from_ints(12, 20, 16), top: Fx::ZERO },
                PieceDef { name: "right".into(), parent: Some(0), offset: FxVec3::from_ints(-12, 20, 16), top: Fx::ZERO },
            ],
            height: Fx::from_int(24),
            ..Default::default()
        });
        t.model_to_cob = vec![Some(0), Some(1), Some(2)];
        t.script = Some(Arc::new(CobProgram::new(script, &pieces)));
    }
    let gunner = spawn(&mut sim, "GUNNER", 0, 400, 400);
    spawn(&mut sim, "TARGET", 1, 400, 650);
    let gun = sim.unit(gunner).unwrap().pos;
    let mut muzzles = Vec::new();
    for _ in 0..30 * 6 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::WeaponFired { unit, pos, .. } = e
                && unit == gunner
            {
                muzzles.push(pos);
            }
        }
    }
    assert!(muzzles.len() >= 3, "it fires: {} shots", muzzles.len());
    for (i, at) in muzzles.iter().enumerate() {
        assert!(at.distance(gun) < Fx::from_int(40), "shot {i} leaves from the muzzle the script brought back, by the gun: {at:?} (the gun at {gun:?})");
    }
    // (Facing south, the left muzzle is at -x... whichever: the shots alternate between the two.)
    assert!(muzzles.windows(2).all(|m| m[0].x != m[1].x), "from one muzzle and the other in turn: {muzzles:?}");
    assert_eq!(muzzles[0].x, muzzles[2].x);
}

/// Missiles that fly in an arc (`trajectoryheight`), as the Supreme Commander factions' tactical
/// missiles are made (a missile truck's: ta_supcom's `units::lofted`): out of the launcher
/// upright, and the same without the arc; and a rack that fires its missiles in an arc from where
/// it stands, without an upright launch.
const ARCS: &str = "
    [LOFTED] { tolerance=65535; range=2000; minrange=160; reloadtime=5; rendertype=1; vlaunch=1; tracks=1; selfprop=1;
        guidance=1; lineofsight=1; startvelocity=120; weaponvelocity=384; weaponacceleration=96;
        turnrate=32768; weapontimer=0.5; flighttime=12; trajectoryheight=1; areaofeffect=40;
        [DAMAGE] { default=1; } }
    [LEVEL] { tolerance=65535; range=2000; minrange=160; reloadtime=5; rendertype=1; vlaunch=1; tracks=1; selfprop=1;
        guidance=1; lineofsight=1; startvelocity=120; weaponvelocity=384; weaponacceleration=96;
        turnrate=32768; weapontimer=0.5; flighttime=12; areaofeffect=40; [DAMAGE] { default=1; } }
    [LOBBED] { tolerance=65535; range=900; reloadtime=5; rendertype=1; tracks=1; selfprop=1; guidance=1;
        startvelocity=200; weaponvelocity=300; weaponacceleration=100; turnrate=16000;
        flighttime=12; trajectoryheight=1; areaofeffect=40; [DAMAGE] { default=1; } }
";

/// The highest a flight goes over where it was launched, and how steeply it comes down at its end
/// (degrees below the level, over its last few ticks).
fn apex_and_dive(flight: &[(FxVec3, Fx)]) -> (i64, f64) {
    let launched = flight[0].0;
    let apex = flight.iter().map(|&(p, _)| (p.y - launched.y).to_int()).max().unwrap_or(0);
    let n = flight.len();
    let (a, b) = (flight[n.saturating_sub(4)].0, flight[n - 1].0);
    let (drop, across) = ((a.y - b.y).to_f64(), (b - a).length_xz().to_f64());
    (apex, drop.atan2(across).to_degrees())
}

/// A missile that flies in an arc (`trajectoryheight`: the Supreme Commander factions' tactical
/// missiles) leaves its launcher upright, turns over high over the straight line to its target
/// and comes down onto it from above, near and far: at its shortest range and its longest. The
/// same missile without the arc turns over at the top of its climb and glides down onto its target
/// in a long, low line (as the factions' tactical missiles flew, out of their launchers raised
/// for them, straight at what they were sent at).
#[test]
fn a_missile_that_flies_in_an_arc_comes_down_onto_its_target_from_above() {
    let mut sim = game_with(&[("TRUCK", "Weapon1=LOFTED; Category=GROUND; SightDistance=2500;"), ("PLAIN", "Weapon1=LEVEL; Category=GROUND; SightDistance=2500;"), ("TARGET", "Category=GROUND;")], ARCS, 128);
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 1, cheat: crate::Cheat::Invulnerable(true) }]);
    for (k, far) in [170i64, 600, 1200, 1850].into_iter().enumerate() {
        let x = 150 + 300 * k as i64;
        let truck = spawn(&mut sim, "TRUCK", 0, x, 1990);
        let target = spawn(&mut sim, "TARGET", 1, x, 1990 - far);
        let (flight, hit) = first_flight(&mut sim, truck, target, 30 * 14);
        assert!(hit, "{far} px off: at its target, last at {:?}", flight.last());
        let launched = flight[0].0;
        assert!(flight[10].0.x == launched.x && flight[10].0.z == launched.z && flight[10].0.y > launched.y, "{far} px off: out of the launcher upright");
        let (apex, dive) = apex_and_dive(&flight);
        eprintln!("{far} px off: apex {apex} px, down at {dive:.0} degrees, {} ticks", flight.len());
        assert!(apex * 5 >= far, "{far} px off: high over the line, a fifth as high as it is far at least ({apex} px)");
        assert!(dive >= 45.0, "{far} px off: down onto its target from above ({dive:.0} degrees)");
        sim.unit_mut(truck).unwrap().dead = true;
    }
    // Without the arc: lower, and in at a shallow angle from far off.
    let plain = spawn(&mut sim, "PLAIN", 0, 1500, 1990);
    let target = spawn(&mut sim, "TARGET", 1, 1500, 1990 - 1850);
    let (flight, hit) = first_flight(&mut sim, plain, target, 30 * 14);
    let (apex, dive) = apex_and_dive(&flight);
    eprintln!("without the arc: apex {apex} px, down at {dive:.0} degrees, hit {hit}");
    assert!(apex * 10 < 1850 && dive < 30.0, "a long low glide without the arc: apex {apex}, down at {dive:.0} degrees");
}

/// A missile that flies in an arc and is not launched upright leaves its launcher at the point over
/// its target it steers for (`Sim::launch_pitch`): up, at 45° for an arc as high as it is far over
/// level ground, and comes down onto its target.
#[test]
fn a_missile_that_flies_in_an_arc_leaves_its_launcher_climbing() {
    let mut sim = game_with(&[("RACK", "Weapon1=LOBBED; Category=GROUND;"), ("TARGET", "Category=GROUND;")], ARCS, 64);
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 1, cheat: crate::Cheat::Invulnerable(true) }]);
    let rack = spawn(&mut sim, "RACK", 0, 500, 900);
    let target = spawn(&mut sim, "TARGET", 1, 500, 300);
    let (flight, hit) = first_flight(&mut sim, rack, target, 30 * 10);
    assert!(hit, "at its target, last at {:?}", flight.last());
    let (a, b) = (flight[0].0, flight[1].0);
    let climb = (b.y - a.y).to_f64().atan2((b - a).length_xz().to_f64()).to_degrees();
    assert!((30.0..60.0).contains(&climb), "leaving at about 45 degrees up: {climb:.0}");
    let (apex, dive) = apex_and_dive(&flight);
    assert!(apex >= 120 && dive >= 45.0, "an arc: apex {apex} px, down at {dive:.0} degrees");
}


/// A unit whose file names its firing piece a way out (`[LAUNCHDIRECTIONS]`: here a rail on its
/// back tilted 45 degrees up to its left, as the Supreme Commander factions' missile rails are
/// written) sends its shots along it, turned as the unit stands (facing east: up and to the
/// north): a missile launched upright climbs along the rail for its `weapontimer` instead of
/// straight up, then comes round onto its target; a homing shot leaves along it and comes round
/// from there. The same unit without the key launches as ever: straight up, and straight at its
/// target.
#[test]
fn a_shot_leaves_along_the_way_its_unit_names_for_its_muzzle() {
    let railed = "Category=GROUND; SightDistance=2500; [LAUNCHDIRECTIONS] { rail=1 1 0; }";
    let mut sim = game_with(
        &[
            ("UPRIGHT", &format!("Weapon1=LEVEL; {railed}")),
            ("HOMING", &format!("Weapon1=LOBBED; {railed}")),
            ("PLAIN", "Weapon1=LEVEL; Category=GROUND; SightDistance=2500;"),
            ("TARGET", "Category=GROUND;"),
        ],
        ARCS,
        128,
    );
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 1, cheat: crate::Cheat::Invulnerable(true) }]);
    // Their model: a base and the rail on it, 20 px up; their script fires from the rail at once.
    let pieces = vec!["base".to_string(), "rail".to_string()];
    let mut script = CobScript { pieces: pieces.clone(), ..Default::default() };
    for (name, code) in [
        ("Create", vec![op::PUSH_CONSTANT, 0, op::RETURN]),
        ("AimPrimary", vec![op::PUSH_CONSTANT, 1, op::RETURN]),
        ("FirePrimary", vec![op::PUSH_CONSTANT, 0, op::RETURN]),
        ("QueryPrimary", vec![op::CREATE_LOCAL, op::PUSH_CONSTANT, 1, op::POP_LOCAL, 0, op::PUSH_CONSTANT, 0, op::RETURN]),
    ] {
        script.functions.push(CobFunction { name: name.into(), offset: script.code.len() as u32 });
        script.code.extend_from_slice(&code);
    }
    let program = Arc::new(CobProgram::new(script, &pieces));
    for name in ["UPRIGHT", "HOMING", "PLAIN"] {
        let id = sim.types.id(name).unwrap();
        let t = &mut Arc::get_mut(&mut sim.types).unwrap().types[id];
        t.model = Arc::new(ModelDef {
            pieces: vec![
                PieceDef { name: "base".into(), parent: None, offset: FxVec3::ZERO, top: Fx::ZERO },
                PieceDef { name: "rail".into(), parent: Some(0), offset: FxVec3::from_ints(0, 20, 0), top: Fx::ZERO },
            ],
            height: Fx::from_int(24),
            ..Default::default()
        });
        t.model_to_cob = vec![Some(0), Some(1)];
        t.script = Some(program.clone());
        t.launch_directions = crate::defs::launch_directions(&t.def, &t.model);
    }
    assert_eq!(sim.types.get(sim.types.id("UPRIGHT").unwrap()).launch_directions.len(), 1, "the rail's way read");
    assert!(sim.types.get(sim.types.id("PLAIN").unwrap()).launch_directions.is_empty());
    // Facing east (+x), the target 900 px east: the rail's way, up and to its left, is up and north.
    let launch = |sim: &mut Sim, name: &str, x: i64| {
        let unit = sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::from_ints(x, 0, 1200), 16384, true).unwrap();
        let target = spawn(sim, "TARGET", 1, x + 900, 1200);
        let (flight, hit) = first_flight(sim, unit, target, 30 * 12);
        sim.unit_mut(unit).unwrap().dead = true;
        (flight, hit)
    };
    let degrees = |a: FxVec3, b: FxVec3| {
        let (a, b) = ([a.x.to_f64(), a.y.to_f64(), a.z.to_f64()], [b.x.to_f64(), b.y.to_f64(), b.z.to_f64()]);
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (dot / (len(a) * len(b))).clamp(-1.0, 1.0).acos().to_degrees()
    };
    let rail = FxVec3::from_ints(0, 1, -1);

    // Upright: along the rail for its half second's climb (15 ticks), then round onto its target.
    let (flight, hit) = launch(&mut sim, "UPRIGHT", 300);
    let (start, climbed) = (flight[0].0, flight[13].0);
    assert!(degrees(climbed - start, rail) < 2.0, "climbing along the rail: {start:?} to {climbed:?}");
    assert!(hit, "then round onto its target: last at {:?}", flight.last());
    // Homing: leaving along the rail (its first tick's turn at most), then round onto its target.
    let (flight, hit) = launch(&mut sim, "HOMING", 300);
    assert!(degrees(flight[1].0 - flight[0].0, rail) < 6.0, "leaving along the rail: {:?}", &flight[..2]);
    assert!(hit, "then round onto its target: last at {:?}", flight.last());
    // Without the key: straight up as ever.
    let (flight, hit) = launch(&mut sim, "PLAIN", 300);
    let (start, climbed) = (flight[0].0, flight[13].0);
    assert!(climbed.x == start.x && climbed.z == start.z && climbed.y > start.y, "straight up: {start:?} to {climbed:?}");
    assert!(hit, "at its target");
}
