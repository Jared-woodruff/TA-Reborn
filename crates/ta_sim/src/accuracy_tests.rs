//! Who hits what: the same units shooting for a player and for a computer player, told to attack
//! (as the computer players' focus fire does) or on their own, at a target standing still and at
//! one on the move. The simulation asks nobody who gives a unit its orders, so both hit alike,
//! shot for shot; the target is what differs. Shells and bolts go where the target was as they
//! left (no unit leads its target, as in TA): one on the move is missed far more often than one
//! standing still. A rocket launched upright that does not say `tracks` (TA's Merl's and
//! Diplomat's, "unguided" in TA's manual) comes down where its target stood at its launch, as
//! TA's did; one that says it follows its target down.

use super::*;

/// How long each shoots (seconds).
const SECONDS: u64 = 90;

/// A launcher's rocket (made up, not TA's figures): launched upright, guided down onto where it
/// is sent after a two-second climb.
const ROCKET: &str = "range=900; reloadtime=4; vlaunch=1; guidance=1; turnrate=24000; weapontimer=2; startvelocity=60; weaponvelocity=300; weaponacceleration=120; flighttime=12; selfprop=1; turret=1; areaofeffect=16;";

/// Shots fired, and those that did the target harm.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tally {
    shots: u32,
    hits: u32,
}

impl Tally {
    fn rate(self) -> u32 {
        self.hits * 100 / self.shots.max(1)
    }
}

/// A flat field 1,536 px square: the shooter's side played by a computer player or not, its
/// enemy's the other way about.
fn field(shooter_ai: bool) -> Sim {
    let shooter = "CanMove=1; MaxVelocity=1; Acceleration=0.1; BrakeRate=0.1; TurnRate=600; SteeringMode=1; FootprintX=2; FootprintZ=2;";
    let data = Arc::new(data_of(&[
        unit("CANNON", &format!("{shooter} Weapon1=SHELL;")),
        unit("BLASTER", &format!("{shooter} Weapon1=BOLT;")),
        unit("LAUNCHER", &format!("{shooter} Weapon1=ROCKET;")),
        unit("TRACKER", &format!("{shooter} Weapon1=TRACKING;")),
        unit("TARGET", "CanMove=1; MaxVelocity=1.5; Acceleration=0.2; BrakeRate=0.2; TurnRate=1200; SteeringMode=1; FootprintX=2; FootprintZ=2; MaxDamage=1000000;"),
        weapon_file("SHELL", "range=700; reloadtime=1; weaponvelocity=250; ballistic=1; accuracy=300; turret=1; areaofeffect=16;"),
        weapon_file("BOLT", "range=700; reloadtime=1; weaponvelocity=500; lineofsight=1; turret=1; areaofeffect=8;"),
        weapon_file("ROCKET", ROCKET),
        weapon_file("TRACKING", &format!("{ROCKET} tracks=1;")),
    ]));
    let side = 96;
    let cells = (side * side) as usize;
    let map = TntMap { width: side, height: side, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let setups: Vec<PlayerSetup> = [shooter_ai, !shooter_ai]
        .into_iter()
        .enumerate()
        .map(|(i, ai)| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai })
        .collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7);
    sim.los_enabled = false;
    sim
}

/// `shooter` (player 0's) at a target 550 px east of it, standing or patrolling 400 px across the
/// line of fire at 45 px a second, told to attack it or left to itself.
fn shoot(shooter: &str, moving: bool, attack: bool, shooter_ai: bool) -> Tally {
    let mut sim = field(shooter_ai);
    let gun = sim.spawn_unit(sim.types.id(shooter).unwrap(), 0, FxVec3::from_ints(400, 60, 800), 16384, true).unwrap();
    let target = sim.spawn_unit(sim.types.id("TARGET").unwrap(), 1, FxVec3::from_ints(950, 60, 600), 0, true).unwrap();
    let mut orders = Vec::new();
    if moving {
        orders.push(Command::Order { player: 1, units: vec![target], order: Order::Patrol(FxVec3::from_ints(950, 60, 1000)), queue: false });
    }
    if attack {
        orders.push(Command::Order { player: 0, units: vec![gun], order: Order::Attack(Target::Unit(target)), queue: false });
    }
    sim.step(&orders);
    let mut tally = Tally { shots: 0, hits: 0 };
    let mut health = sim.unit(target).unwrap().health;
    for _ in 0..30 * SECONDS {
        sim.step(&[]);
        tally.shots += sim.take_events().iter().filter(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == gun)).count() as u32;
        let now = sim.unit(target).unwrap().health;
        tally.hits += (now < health) as u32;
        health = now;
    }
    tally
}

#[test]
fn a_computer_players_units_hit_as_a_players_do_and_unguided_rockets_miss_a_moving_target() {
    let mut rates = Vec::new();
    for shooter in ["CANNON", "BLASTER", "LAUNCHER", "TRACKER"] {
        for moving in [false, true] {
            for attack in [false, true] {
                let player = shoot(shooter, moving, attack, false);
                let computer = shoot(shooter, moving, attack, true);
                println!(
                    "{shooter:<8} at a target {:<8} {:<9}: player's {:>2} of {:>2} hit ({:>3}%), computer's {:>2} of {:>2} ({:>3}%)",
                    if moving { "moving" } else { "standing" },
                    if attack { "attacking" } else { "on its own" },
                    player.hits,
                    player.shots,
                    player.rate(),
                    computer.hits,
                    computer.shots,
                    computer.rate()
                );
                assert!(player.shots >= 10, "{shooter} fires: {player:?}");
                assert_eq!(player, computer, "{shooter}: a computer player's unit shoots as a player's, shot for shot");
                rates.push(((shooter, moving), player.rate()));
            }
        }
    }
    let rate = |shooter: &str, moving: bool| rates.iter().filter(|((s, m), _)| *s == shooter && *m == moving).map(|(_, r)| *r).min().unwrap();
    let best = |shooter: &str, moving: bool| rates.iter().filter(|((s, m), _)| *s == shooter && *m == moving).map(|(_, r)| *r).max().unwrap();
    for shooter in ["CANNON", "BLASTER", "LAUNCHER", "TRACKER"] {
        assert!(rate(shooter, false) >= 80, "{shooter} hits a target standing still: {}%", rate(shooter, false));
    }
    for shooter in ["CANNON", "BLASTER"] {
        assert!(best(shooter, true) < rate(shooter, false), "{shooter} misses a moving target more often: {}% against {}%", best(shooter, true), rate(shooter, false));
    }
    assert!(best("LAUNCHER", true) <= 30, "a rocket without `tracks` comes down where its target stood at its launch: {}% hit a moving target", best("LAUNCHER", true));
    assert!(rate("TRACKER", true) >= 80, "a rocket that says `tracks` follows its target down: {}%", rate("TRACKER", true));
}

#[test]
fn line_of_fire_check_rejects_a_target_hidden_by_a_ridge() {
    let data = data_of(&[
        unit("CANNON", "CanMove=1; MaxVelocity=1; Acceleration=0.1; BrakeRate=0.1; TurnRate=600; SteeringMode=1; FootprintX=2; FootprintZ=2; Weapon1=GUN;"),
        unit("TARGET", "MaxDamage=1000000;"),
        weapon_file("GUN", "range=700; reloadtime=1; weaponvelocity=250; ballistic=1; turret=1; areaofeffect=16;"),
    ]);
    let mut ridge = flat_map();
    for z in 0..64 {
        for x in 20..28 {
            ridge.heights[z * 64 + x] = 240;
        }
    }
    let mut blocked = sim_on_map(data.clone(), 2, &ridge);
    blocked.los_enabled = false;
    let gun = blocked.spawn_unit(blocked.types.id("CANNON").unwrap(), 0, FxVec3::from_ints(300, 60, 500), 0, true).unwrap();
    let target = blocked.spawn_unit(blocked.types.id("TARGET").unwrap(), 1, FxVec3::from_ints(900, 60, 500), 0, true).unwrap();
    assert!(!blocked.line_of_fire_clear_to(gun, Target::Unit(target)), "the ridge hides the target");

    let mut open = sim_on_map(data, 2, &flat_map());
    open.los_enabled = false;
    let gun = open.spawn_unit(open.types.id("CANNON").unwrap(), 0, FxVec3::from_ints(300, 60, 500), 0, true).unwrap();
    let target = open.spawn_unit(open.types.id("TARGET").unwrap(), 1, FxVec3::from_ints(900, 60, 500), 0, true).unwrap();
    assert!(open.line_of_fire_clear_to(gun, Target::Unit(target)), "the same shot is clear on flat ground");
}

/// The same with TA's own units (skipped without the game): the Diplomat's and the Merl's rockets,
/// a Stumpy's and a Raider's cannon and a Samson's missiles, for a player and for a computer
/// player, at a Stumpy 70% of their reach off, standing still or driving to and fro across their
/// line of fire on a flat field, everything in sight, for two minutes. Both players' units hit
/// alike, shot for shot. The rockets (their weapons say no `tracks`: TA's manual calls them
/// unguided, effective only against buildings and units standing still) hit the tank standing and
/// miss it on the move; the Samson's missiles (`tracks`) follow it.
#[test]
fn original_rockets_miss_a_moving_tank_for_a_player_and_a_computer_player_alike() {
    let Some((data, types)) = super::air_original::original() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let cells = 128 * 128;
    let map = TntMap { width: 128, height: 128, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let stumpy = types.id("ARMSTUMP").unwrap();
    let shoot = |shooter: usize, moving: bool, shooter_ai: bool| -> Tally {
        let setups: Vec<PlayerSetup> = [shooter_ai, !shooter_ai]
            .into_iter()
            .enumerate()
            .map(|(i, ai)| PlayerSetup { side: if i == 0 { "ARM".into() } else { "CORE".into() }, color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai })
            .collect();
        let mut sim = Sim::new(types.clone(), data.clone(), &map, &MapInfo::default(), 0, &setups, 99);
        sim.los_enabled = false;
        let reach = types.get(shooter).weapons.iter().flatten().map(|&w| sim.weapon_types.get(w).range).max().unwrap();
        let off = (reach * 7 / 10).to_int().min(1300);
        let gun = sim.spawn_unit(shooter, 0, FxVec3::from_ints(300, 60, 1024), 16384, true).unwrap();
        let tank = sim.spawn_unit(stumpy, 1, FxVec3::from_ints(300 + off, 60, 864), 0, true).unwrap();
        // (Never worn down: what each hit takes is counted. Holding its fire and its ground: it
        // goes nowhere after what shoots it.)
        let u = sim.unit_mut(tank).unwrap();
        u.health = Fx::from_int(1_000_000);
        u.fire_state = 0;
        u.move_state = 0;
        if moving {
            sim.step(&[Command::Order { player: 1, units: vec![tank], order: Order::Patrol(FxVec3::from_ints(300 + off, 60, 1184)), queue: false }]);
        }
        let mut tally = Tally { shots: 0, hits: 0 };
        let mut health = sim.unit(tank).unwrap().health;
        for _ in 0..30 * 120 {
            sim.step(&[]);
            tally.shots += sim.take_events().iter().filter(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == gun)).count() as u32;
            let now = sim.unit(tank).unwrap().health;
            tally.hits += (now < health) as u32;
            health = now;
        }
        tally
    };
    let mut rockets_moving = Tally { shots: 0, hits: 0 };
    for name in ["CORVROC", "ARMMERL", "ARMSTUMP", "CORRAID", "ARMSAM"] {
        let Some(shooter) = types.id(name) else {
            eprintln!("{name} not installed; skipping it");
            continue;
        };
        for moving in [false, true] {
            let player = shoot(shooter, moving, false);
            let computer = shoot(shooter, moving, true);
            println!(
                "{name:<8} at a Stumpy {:<8}: player's {:>2} of {:>2} hit ({:>3}%), computer's {:>2} of {:>2} ({:>3}%)",
                if moving { "moving" } else { "standing" },
                player.hits,
                player.shots,
                player.rate(),
                computer.hits,
                computer.shots,
                computer.rate()
            );
            assert!(player.shots >= 3, "{name} fires: {player:?}");
            assert_eq!(player, computer, "{name}: a computer player's unit shoots as a player's, shot for shot");
            let rocket = matches!(name, "CORVROC" | "ARMMERL");
            if !moving {
                assert!(player.rate() >= 70, "{name} hits a tank standing still: {player:?}");
            } else if rocket {
                rockets_moving = Tally { shots: rockets_moving.shots + player.shots, hits: rockets_moving.hits + player.hits };
            } else if name == "ARMSAM" {
                assert!(player.rate() >= 70, "the Samson's missiles follow a moving tank: {player:?}");
            }
        }
    }
    if rockets_moving.shots > 0 {
        assert!(rockets_moving.rate() <= 30, "rockets come down where the tank stood at their launch, and miss it on the move: {rockets_moving:?}");
    }
}

/// A guided missile without `tracks` sent at an aircraft in flight (guided weapons take aircraft
/// on) goes to where it is in the air as the missile leaves, not to the ground under it: a
/// gunship hovering over the sea is hit. (Sent at the sea's surface under it, the missile came
/// down in the water far below it.)
#[test]
fn a_missile_without_tracks_sent_at_an_aircraft_goes_to_where_it_is_in_the_air() {
    let data = data_of(&[
        unit("AALAUNCHER", "CanMove=1; MaxVelocity=1; Acceleration=0.1; BrakeRate=0.1; TurnRate=600; SteeringMode=1; FootprintX=2; FootprintZ=2; Weapon1=AAROCKET;"),
        unit("GUNSHIP", "CanFly=1; CanMove=1; HoverAttack=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; MaxDamage=1000000; FootprintX=1; FootprintZ=1;"),
        weapon_file("AAROCKET", "range=700; reloadtime=2; guidance=1; turnrate=30000; startvelocity=200; weaponvelocity=400; weaponacceleration=200; flighttime=6; selfprop=1; turret=1; toairweapon=1; areaofeffect=16;"),
    ]);
    // Land in the west (150 high), the sea in the east (its surface at 120). The gunship hovers
    // further out than an idle aircraft looks for land to set down on.
    let mut map = flat_map();
    map.sea_level = 120;
    for z in 0..64 {
        for x in 0..64 {
            map.heights[z * 64 + x] = if x < 32 { 150 } else { 20 };
        }
    }
    let mut sim = sim_on_map(data, 2, &map);
    sim.los_enabled = false;
    let launcher = sim.spawn_unit(sim.types.id("AALAUNCHER").unwrap(), 0, FxVec3::from_ints(450, 0, 500), 16384, true).unwrap();
    let gunship = sim.spawn_airborne(sim.types.id("GUNSHIP").unwrap(), 1, FxVec3::from_ints(900, 0, 500), 0, None).unwrap();
    let rocket = sim.types.get(sim.unit(launcher).unwrap().type_id).weapons.iter().flatten().next().copied().unwrap();
    assert!(sim.weapon_types.get(rocket).strikes_a_place(), "guided, without `tracks`: it strikes a place");
    let mut tally = Tally { shots: 0, hits: 0 };
    let mut health = sim.unit(gunship).unwrap().health;
    for _ in 0..30 * 30 {
        sim.step(&[]);
        tally.shots += sim.take_events().iter().filter(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == launcher)).count() as u32;
        let g = sim.unit(gunship).unwrap();
        assert!(sim.airborne(g), "the gunship hovers over the sea");
        tally.hits += (g.health < health) as u32;
        health = g.health;
    }
    println!("at a gunship hovering over the sea: {} of {} hit ({}%)", tally.hits, tally.shots, tally.rate());
    assert!(tally.shots >= 5, "it fires: {tally:?}");
    assert!(tally.rate() >= 80, "its missiles go to where the gunship is, in the air: {tally:?}");
}
