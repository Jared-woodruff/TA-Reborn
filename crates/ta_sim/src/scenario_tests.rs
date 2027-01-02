//! Scenario rules on synthetic data, independent of an installed copy of TA.
use super::*;
use crate::mission::{Hunter, MissionRules, Objective, OutOf, Wave};

fn battle() -> (Sim, usize) {
    let data = data_of(&[unit("TANK", "CanMove=1; MaxVelocity=1;")]);
    let sim = sim_of(data, 2);
    let tank = sim.types.id("TANK").unwrap();
    (sim, tank)
}

#[test]
fn separate_hold_goals_cannot_borrow_progress_from_another_area() {
    let (mut sim, tank) = battle();
    let a = FxVec3::from_ints(200, 60, 200);
    let b = FxVec3::from_ints(800, 60, 800);
    sim.spawn_unit(tank, 0, a, 0, true).unwrap();
    sim.mission = Some(MissionRules { victory: vec![
        Objective::HoldArea { pos: a, radius: Fx::from_int(100), ticks: 3000 },
        Objective::HoldArea { pos: b, radius: Fx::from_int(100), ticks: 30 },
    ], ..Default::default() });
    for tick in [15, 30] { sim.tick = tick; sim.check_mission(); }
    assert_eq!(sim.mission.as_ref().unwrap().outcome, None, "the short goal's area was never occupied");
    sim.spawn_unit(tank, 0, b, 0, true).unwrap();
    for tick in [45, 60] { sim.tick = tick; sim.check_mission(); }
    assert_eq!(sim.mission.as_ref().unwrap().outcome, Some(true));
}

#[test]
fn enemy_hold_goals_count_their_own_area() {
    let (mut sim, tank) = battle();
    let a = FxVec3::from_ints(200, 60, 200);
    let b = FxVec3::from_ints(800, 60, 800);
    sim.spawn_unit(tank, 0, a, 0, true).unwrap();
    sim.spawn_unit(tank, 1, b, 0, true).unwrap();
    sim.mission = Some(MissionRules {
        victory: vec![Objective::HoldArea { pos: a, radius: Fx::from_int(100), ticks: 3000 }],
        defeat: vec![Objective::EnemyHoldsArea { pos: b, radius: Fx::from_int(100), ticks: 30 }],
        ..Default::default()
    });
    for tick in [15, 30] { sim.tick = tick; sim.check_mission(); }
    assert_eq!(sim.mission.as_ref().unwrap().outcome, Some(false));
}

#[test]
fn captured_wave_units_keep_their_new_owners_orders() {
    let (mut sim, tank) = battle();
    let pos = FxVec3::from_ints(800, 60, 800);
    let id = sim.spawn_unit(tank, 1, pos, 0, true).unwrap();
    sim.unit_mut(id).unwrap().owner = 0;
    sim.unit_mut(id).unwrap().orders.push_back(Order::Wait(500));
    sim.mission = Some(MissionRules { hunters: vec![Hunter { id, mark: pos, still: 2, clearing: None }], ..Default::default() });
    sim.tick = 60;
    sim.check_mission();
    assert!(matches!(sim.unit(id).unwrap().orders.front(), Some(Order::Wait(500))));
    assert!(sim.mission.as_ref().unwrap().hunters.is_empty());
}

#[test]
fn carried_wave_units_are_not_retasked_by_the_hunter() {
    let (mut sim, tank) = battle();
    let pos = FxVec3::from_ints(800, 60, 800);
    let id = sim.spawn_unit(tank, 1, pos, 0, true).unwrap();
    let carrier = sim.spawn_unit(tank, 1, FxVec3::from_ints(750, 60, 800), 0, true).unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(200, 60, 200), 0, true).unwrap();
    sim.unit_mut(id).unwrap().carried_by = Some(carrier);
    sim.unit_mut(id).unwrap().orders.push_back(Order::Wait(500));
    sim.mission = Some(MissionRules { hunters: vec![Hunter { id, mark: pos, still: 2, clearing: None }], ..Default::default() });
    sim.tick = 60;
    sim.check_mission();
    assert!(matches!(sim.unit(id).unwrap().orders.front(), Some(Order::Wait(500))));
}

#[test]
fn hunter_stall_counters_remain_bounded_without_any_prey() {
    let (mut sim, tank) = battle();
    let pos = FxVec3::from_ints(800, 60, 800);
    let id = sim.spawn_unit(tank, 1, pos, 0, true).unwrap();
    sim.unit_mut(id).unwrap().orders.push_back(Order::Wait(500));
    sim.mission = Some(MissionRules { hunters: vec![Hunter { id, mark: pos, still: u8::MAX, clearing: None }], ..Default::default() });
    sim.tick = 60;
    sim.check_mission();
    assert_eq!(sim.mission.as_ref().unwrap().hunters[0].still, u8::MAX);
}

#[test]
fn scenario_checksums_cover_objectives_progress_and_future_waves() {
    let (mut sim, tank) = battle();
    let pos = FxVec3::from_ints(200, 60, 200);
    let id = sim.spawn_unit(tank, 0, pos, 0, true).unwrap();
    sim.players[1].endless = true;
    sim.mission = Some(MissionRules { victory: vec![Objective::HoldArea { pos, radius: Fx::from_int(100), ticks: 3000 }], ..Default::default() });
    sim.tick = 15;
    let before = sim.checksum();
    sim.check_mission();
    assert_ne!(sim.checksum(), before, "area progress changes the future outcome");
    let before = sim.checksum();
    sim.mission.as_mut().unwrap().victory.push(Objective::Timer(600));
    assert_ne!(sim.checksum(), before);
    let before = sim.checksum();
    sim.mission.as_mut().unwrap().waves.push(Wave { tick: 300, owner: 1, units: vec![(tank, 2)], from: pos, target: None, hunt: true, friendly: false, xp: Vec::new(), out_of: None });
    assert_ne!(sim.checksum(), before, "scheduled units must be covered before spawning");
    let before = sim.checksum();
    sim.unit_mut(id).unwrap().last_attacker = Some(id);
    assert_ne!(sim.checksum(), before, "wait-until-attacked scripts depend on attacker history");
    let before = sim.checksum();
    sim.unit_mut(id).unwrap().last_damage = Fx::ONE;
    assert_ne!(sim.checksum(), before, "unit scripts read the most recent damage");
    let mut restored = sim.clone();
    for _ in 0..360 {
        sim.step(&[]); restored.step(&[]);
        assert_eq!(sim.checksum(), restored.checksum());
    }
}

/// A wave of three kinds sent at a building (no field finds a way into one): each kind used to
/// start its rings again from the middle, and every unit of a kind stood on the middle once
/// the way to its target was not found. They come in apart now, the aircraft in flight.
#[test]
fn a_waves_units_come_in_apart_with_their_aircraft_flying() {
    let data = data_of(&[
        unit("TANK", "CanMove=1; MaxVelocity=1; FootprintX=2; FootprintZ=2;"),
        unit("KBOT", "CanMove=1; MaxVelocity=1; FootprintX=1; FootprintZ=1;"),
        unit("PLANE", "CanFly=1; CanMove=1; MaxVelocity=5; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; FootprintX=2; FootprintZ=2;"),
        unit("TOWER", "FootprintX=2; FootprintZ=2;"),
    ]);
    let mut sim = sim_of(data, 2);
    let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
    let (tank, kbot, plane, tower) = (id(&sim, "TANK"), id(&sim, "KBOT"), id(&sim, "PLANE"), id(&sim, "TOWER"));
    let target = FxVec3::from_ints(200, 60, 200);
    sim.spawn_unit(tower, 0, target, 0, true).unwrap();
    // One of the player's own already standing where the wave comes in.
    let from = FxVec3::from_ints(700, 60, 700);
    sim.spawn_unit(kbot, 0, from, 0, true).unwrap();
    sim.mission = Some(MissionRules {
        waves: vec![Wave { tick: 1, owner: 1, units: vec![(tank, 6), (kbot, 8), (plane, 3)], from, target: Some(target), hunt: true, friendly: false, xp: Vec::new(), out_of: None }],
        ..Default::default()
    });
    sim.tick = 1;
    sim.check_mission();
    let units: Vec<&Unit> = sim.units().filter(|u| sim.unit_type(u).locomotion != Locomotion::Static).collect();
    assert_eq!(units.iter().filter(|u| u.owner == 1).count(), 17, "the whole wave came in");
    let flying = |u: &Unit| u.pos.y > Fx::from_int(60 + 40);
    for (i, a) in units.iter().enumerate() {
        for b in &units[i + 1..] {
            let reach = (sim.unit_type(a).footprint.0 + sim.unit_type(b).footprint.0) as i64 * 8;
            assert!(flying(a) != flying(b) || !a.pos.within_xz(b.pos, Fx::from_int(reach - 1)), "{} at {:?} inside {} at {:?}", sim.unit_type(a).name, a.pos, sim.unit_type(b).name, b.pos);
        }
        if a.type_id == plane {
            assert!(flying(a) && !a.landed, "an aircraft arrives in flight, not parked at the map's edge");
        }
        assert!(a.owner == 0 || a.pos.within_xz(from, Fx::from_int(400)), "a wave's unit came in far from its place");
    }
}

/// A wave's bombers bomb. TA's bombs fire on order only (`commandfire`), and an attack-move flew
/// them over the player's base without a bomb dropped. A wave's unit whose every weapon fires on
/// order goes for the nearest of the player's units its own side sees and can hit (never an
/// aircraft in flight with bombs), keeps on it while it stands and is seen (a building, once seen:
/// its runs carry it out of sight of it and back), then takes the next; seeing none, it attack-moves
/// on as the others do.
#[test]
fn a_waves_bombers_are_sent_at_what_their_side_sees() {
    let data = data_of(&[
        unit("BOMBER", "CanFly=1; CanMove=1; MaxVelocity=5; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; Weapon1=BOMB;"),
        unit("TOWER", "FootprintX=2; FootprintZ=2;"),
        unit("PLANE", "CanFly=1; CanMove=1; MaxVelocity=5; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80;"),
        unit("TANK", "CanMove=1; MaxVelocity=1; Weapon1=GUN;"),
        weapon_file("BOMB", "dropped=1; commandfire=1; range=200; areaofeffect=48;"),
        weapon_file("GUN", "range=200;"),
    ]);
    let mut sim = sim_of(data, 2);
    sim.los_enabled = true;
    let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
    let (bomber, tower, plane, tank) = (id(&sim, "BOMBER"), id(&sim, "TOWER"), id(&sim, "PLANE"), id(&sim, "TANK"));
    let near = sim.spawn_unit(tower, 0, FxVec3::from_ints(600, 60, 300), 0, true).unwrap();
    sim.spawn_unit(tower, 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    // The player's aircraft in flight, nearer still: bombs never hit one.
    let flying = sim.spawn_unit(plane, 0, FxVec3::from_ints(850, 60, 850), 0, true).unwrap();
    sim.put_in_flight(flying, None);
    let hunter = sim.spawn_unit(bomber, 1, FxVec3::from_ints(900, 60, 900), 0, true).unwrap();
    sim.put_in_flight(hunter, None);
    let gunner = sim.spawn_unit(tank, 1, FxVec3::from_ints(950, 60, 950), 0, true).unwrap();
    let hunters = [hunter, gunner].map(Hunter::new).to_vec();
    sim.mission = Some(MissionRules { hunters, ..Default::default() });
    let front = |sim: &Sim, id: UnitId| sim.unit(id).unwrap().orders.front().cloned();
    let look = |sim: &mut Sim, tick: u64| {
        sim.tick = tick;
        sim.check_mission();
    };
    // Nothing of the player's seen: both attack-move to its nearest forces.
    sim.vision.rebuild(&[]);
    look(&mut sim, 60);
    assert!(matches!(front(&sim, hunter), Some(Order::Fight(_))), "seeing nothing, the bomber attack-moves on: {:?}", front(&sim, hunter));
    assert!(matches!(front(&sim, gunner), Some(Order::Fight(_))));
    // Everything in its side's sight: the bomber goes for the nearest it can hit (not the
    // aircraft); the tank, whose gun fires of its own accord, attack-moves on.
    sim.vision.set_all(1, vision::LOS);
    look(&mut sim, 120);
    assert_eq!(front(&sim, hunter), Some(Order::Attack(Target::Unit(near))), "the nearest tower it can hit");
    assert!(matches!(front(&sim, gunner), Some(Order::Fight(_))), "a unit with a gun of its own keeps attack-moving");
    // On it while it stands and is seen, though another comes nearer.
    let closer = sim.spawn_unit(tower, 0, FxVec3::from_ints(880, 60, 700), 0, true).unwrap();
    look(&mut sim, 180);
    assert_eq!(front(&sim, hunter), Some(Order::Attack(Target::Unit(near))), "kept on its target");
    // Its target falls: the next, the nearest now.
    sim.unit_mut(near).unwrap().dead = true;
    look(&mut sim, 240);
    assert_eq!(front(&sim, hunter), Some(Order::Attack(Target::Unit(closer))), "the next once its target falls");
    // Lost from sight, that one, a building, still is where it was: it keeps on it. Once it falls,
    // and nothing else is seen, it attack-moves on.
    sim.vision.rebuild(&[]);
    look(&mut sim, 300);
    assert_eq!(front(&sim, hunter), Some(Order::Attack(Target::Unit(closer))), "a building is kept out of sight");
    sim.unit_mut(closer).unwrap().dead = true;
    look(&mut sim, 360);
    assert!(matches!(front(&sim, hunter), Some(Order::Fight(_))), "nothing seen: on as the others go, {:?}", front(&sim, hunter));
}

#[test]
fn destroying_commanders_waits_for_commanders_in_future_enemy_waves() {
    let data = data_of(&[unit("COMMANDER", "Commander=1; CanMove=1; MaxVelocity=1;")]);
    let mut sim = sim_of(data, 2);
    let commander = sim.types.id("COMMANDER").unwrap();
    let pos = FxVec3::from_ints(800, 60, 800);
    let id = sim.spawn_unit(commander, 1, pos, 0, true).unwrap();
    sim.unit_mut(id).unwrap().dead = true;
    sim.mission = Some(MissionRules {
        victory: vec![Objective::KillEnemyCommander],
        waves: vec![Wave { tick: 300, owner: 1, units: vec![(commander, 1)], from: pos, target: None, hunt: true, friendly: false, xp: Vec::new(), out_of: None }],
        ..Default::default()
    });
    sim.tick = 15; sim.check_mission();
    assert_eq!(sim.mission.as_ref().unwrap().outcome, None, "a scheduled enemy commander is still to come");
    sim.mission.as_mut().unwrap().waves.clear();
    sim.tick = 30; sim.check_mission();
    assert_eq!(sim.mission.as_ref().unwrap().outcome, Some(true));
}

/// Waves that come out of their force's buildings: a share out of each that stands, on the side it
/// goes to, its kinds dealt round them; as some fall as much less of it comes, one of each kind at
/// the least; once none stands the share the scenario leaves of it comes in at the wave's place, or
/// none at all, unannounced, and no wave is still to come, until another is being built.
#[test]
fn waves_out_of_buildings_shrink_as_those_fall() {
    let data = data_of(&[
        unit("TANK", "CanMove=1; MaxVelocity=1; FootprintX=2; FootprintZ=2;"),
        unit("GIANT", "CanMove=1; MaxVelocity=1; FootprintX=3; FootprintZ=3;"),
        unit("HIVE", "FootprintX=6; FootprintZ=6;"),
        unit("TOWER", "FootprintX=2; FootprintZ=2;"),
    ]);
    let mut sim = sim_of(data, 2);
    let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
    let (tank, giant, hive, tower) = (id(&sim, "TANK"), id(&sim, "GIANT"), id(&sim, "HIVE"), id(&sim, "TOWER"));
    sim.spawn_unit(tower, 0, FxVec3::from_ints(200, 60, 500), 0, true).unwrap();
    let hives: Vec<UnitId> = [150, 500, 850].into_iter().map(|z| sim.spawn_unit(hive, 1, FxVec3::from_ints(700, 60, z), 0, true).unwrap()).collect();
    let from = FxVec3::from_ints(900, 60, 300);
    let wave = |tick: u64, remnant: Fx| Wave {
        tick, owner: 1, units: vec![(tank, 6), (giant, 1)], from, target: None, hunt: true, friendly: false, xp: Vec::new(), out_of: Some(OutOf { unit: hive, whole: 3, remnant }),
    };
    sim.mission = Some(MissionRules { victory: vec![Objective::KillAllMobileUnits], waves: (1..=6).map(|k| wave(k * 100, Fx::ZERO)).collect(), ..Default::default() });
    // What came at a tick: how many of each kind and where, and what was told of it; gone again.
    let come = |sim: &mut Sim, tick: u64| {
        sim.take_events();
        sim.tick = tick;
        sim.send_waves();
        let told: Vec<(u32, FxVec3)> = sim.take_events().into_iter().filter_map(|e| match e { SimEvent::WaveArrived { owner: 1, units, pos } => Some((units, pos)), _ => None }).collect();
        let came: Vec<(UnitId, usize, FxVec3)> = sim.units().filter(|u| !u.dead && u.owner == 1 && (u.type_id == tank || u.type_id == giant)).map(|u| (u.id, u.type_id, u.pos)).collect();
        for (id, ..) in &came { sim.unit_mut(*id).unwrap().dead = true; }
        (came.into_iter().map(|(_, kind, at)| (kind, at)).collect::<Vec<_>>(), told)
    };
    let counts = |came: &[(usize, FxVec3)]| (came.iter().filter(|c| c.0 == tank).count(), came.iter().filter(|c| c.0 == giant).count());
    let out_of = |came: &[(usize, FxVec3)], z: i64| {
        let near = came.iter().filter(|(_, at)| at.within_xz(FxVec3::from_ints(700, 60, z), Fx::from_int(175))).collect::<Vec<_>>();
        assert!(near.iter().all(|(_, at)| at.x < Fx::from_int(700)), "on the side they go to: {near:?}");
        near.len()
    };
    // All three stand: two tanks out of each, the giant out of the first.
    let (came, told) = come(&mut sim, 100);
    assert_eq!(counts(&came), (6, 1));
    assert_eq!([150, 500, 850].map(|z| out_of(&came, z)), [3, 2, 2]);
    assert_eq!((told.len(), told[0].0), (1, 7));
    assert!(told[0].1.within_xz(FxVec3::from_ints(700, 60, 150), Fx::from_int(16)), "told of where most of it came out: {told:?}");
    assert!(sim.next_wave().is_some());
    // One falls, then another: two thirds of it, a third; the giant each time.
    sim.unit_mut(hives[0]).unwrap().dead = true;
    let (came, _) = come(&mut sim, 200);
    assert_eq!((counts(&came), [500, 850].map(|z| out_of(&came, z))), ((4, 1), [3, 2]));
    sim.unit_mut(hives[1]).unwrap().dead = true;
    let (came, _) = come(&mut sim, 300);
    assert_eq!((counts(&came), out_of(&came, 850)), ((2, 1), 3));
    // The last: nothing comes, nothing is told, and nothing is still to come: the goal is met.
    sim.unit_mut(hives[2]).unwrap().dead = true;
    let (came, told) = come(&mut sim, 400);
    assert_eq!((came.len(), told.len(), sim.mission.as_ref().unwrap().waves_sent), (0, 0, 4), "its turn is counted all the same");
    assert!(sim.next_wave().is_none(), "two are left on the list, out of nothing");
    sim.tick = 405;
    sim.check_mission();
    assert_eq!(sim.mission.as_ref().unwrap().outcome, Some(true));
    // Another being built: it will send the next, but sends nothing before it is finished.
    let built = sim.spawn_unit(hive, 1, FxVec3::from_ints(700, 60, 500), 0, false).unwrap();
    assert_eq!(sim.next_wave().map(|w| w.tick), Some(500));
    assert_eq!(come(&mut sim, 500).0.len(), 0);
    sim.unit_mut(built).unwrap().dead = true;
    // A share left of it: that much of it comes in at the wave's own place.
    sim.mission.as_mut().unwrap().waves = vec![wave(600, Fx::HALF), wave(700, Fx::HALF)];
    assert_eq!(sim.next_wave().map(|w| w.tick), Some(600));
    let (came, told) = come(&mut sim, 600);
    assert_eq!((counts(&came), told), ((3, 1), vec![(4, from)]));
    assert!(came.iter().all(|(_, at)| at.within_xz(from, Fx::from_int(140))), "{came:?}");
    // A goal to destroy every giant, those to come too: with what they come out of fallen before one has come, none is
    // left and none ever will be; not where it was never there, which the enemy may yet build, until its last wave has passed.
    for (whole, met_before, met_after) in [(3, true, true), (0, false, true)] {
        let mut sim = sim.clone();
        for id in sim.units().filter(|u| u.owner == 1).map(|u| u.id).collect::<Vec<_>>() { sim.unit_mut(id).unwrap().dead = true; }
        let mut waves = vec![wave(700, Fx::ZERO), wave(800, Fx::ZERO)];
        for w in &mut waves { w.out_of.as_mut().unwrap().whole = whole; }
        sim.mission = Some(MissionRules { victory: vec![Objective::KillAllOfTypeToCome(giant)], waves, ..Default::default() });
        let met = |sim: &Sim| !sim.mission_goals_met().0.is_empty();
        assert_eq!(met(&sim), met_before, "{whole} at first, all gone");
        let before = sim.checksum();
        assert_eq!(come(&mut sim, 700).0.len(), 0);
        assert_eq!(met(&sim), met_before);
        assert_ne!(sim.checksum(), before);
        assert_eq!(come(&mut sim, 800).0.len(), 0);
        assert_eq!(met(&sim), met_after, "{whole} at first, every wave's time past");
        // (One still standing: they are to come.)
        sim.mission.as_mut().unwrap().waves = vec![wave(900, Fx::ZERO)];
        sim.spawn_unit(hive, 1, FxVec3::from_ints(700, 60, 500), 0, true).unwrap();
        assert!(!met(&sim));
    }
    // Part of what the battle's copies are held to.
    let before = sim.checksum();
    sim.mission.as_mut().unwrap().waves[0].out_of.as_mut().unwrap().whole = 2;
    assert_ne!(sim.checksum(), before);
}
