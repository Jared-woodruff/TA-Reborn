//! Small asset-free matches for AI decisions that depend on building classification.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, PlayerSetup, Sim, UnitTypes};

use super::*;
use crate::native::{sim_cmds, w};
use crate::duty::SAVED_FORMAT;

#[path = "naval_tests.rs"]
mod naval;

#[path = "review_tests.rs"]
mod review;

#[path = "enhance_tests.rs"]
mod enhancements;

#[path = "adjacency_tests.rs"]
mod adjacency;

#[path = "mobile_tests.rs"]
mod mobile_factories;

#[path = "scaling_tests.rs"]
mod scaling;

#[path = "squad_tests.rs"]
mod squads;

fn fixture() -> Sim {
    fixture_edit(|_| {})
}

#[test]
fn captured_aircraft_count_as_losses_when_a_strike_is_accounted() {
    let mut sim = fixture();
    let bomber = sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.air_strike = Some(crate::army::AirStrike { targets: Vec::new(), planes: vec![(bomber, 700)], started: 0 });
    sim.transfer_unit(bomber, 1);
    ai.run_air(&w(&sim), &ai.survey(&w(&sim)), &mut Vec::new());
    assert!(ai.air_strike.is_none());
    assert_eq!(ai.air_ledger.1, 700, "a plane captured away is no longer an asset of the strike");
}

/// The line-of-fire question is answered as a computer player's side may know: for its own units
/// only, at places and at the enemies it sees, and false at one it does not see however clear the
/// ground (and nothing charged for it).
#[test]
fn a_clear_shot_is_asked_only_of_what_a_side_may_know() {
    use crate::native::SimQueries;
    use ta_ai_api::Queries;
    let mut sim = fixture();
    let tank = sim.types.id("TANK").unwrap();
    // (Sight 100, the gun's range 200: one enemy in sight, one out of it but in range.)
    let ours = sim.spawn_unit(tank, 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    let seen = sim.spawn_unit(tank, 1, FxVec3::from_ints(380, 60, 300), 0, true).unwrap();
    let unseen = sim.spawn_unit(tank, 1, FxVec3::from_ints(300, 60, 480), 0, true).unwrap();
    let all = vec![ours, seen, unseen];
    sim.step(&[
        Command::SetStates { player: 0, units: vec![ours], fire: Some(0), movement: Some(0) },
        Command::SetStates { player: 1, units: vec![seen, unseen], fire: Some(0), movement: Some(0) },
    ]);
    for _ in 0..30 {
        sim.step(&[]);
    }
    let (mine, game) = (SimQueries { sim: &sim, eyes: Some(0) }, SimQueries { sim: &sim, eyes: None });
    assert!(sim.clear_shot(sim.unit(ours).unwrap(), Target::Unit(unseen)), "level ground: {all:?}");
    assert!(game.clear_shot(ours, Target::Unit(unseen)), "the game's own view sees every unit");
    assert!(mine.clear_shot(ours, Target::Unit(seen)));
    assert!(mine.clear_shot(ours, Target::Ground(FxVec3::from_ints(300, 60, 480))));
    assert!(!mine.clear_shot(ours, Target::Unit(unseen)), "an enemy it does not see");
    assert!(!mine.clear_shot(seen, Target::Unit(ours)), "another side's unit");
    assert!(!mine.clear_shot(ours, Target::Projectile(0)));
    assert_eq!(mine.clear_shot_work(ours, Target::Unit(unseen)), 0);
    assert_eq!(mine.clear_shot_work(seen, Target::Unit(ours)), 0);
    assert_eq!(mine.clear_shot_work(ours, Target::Unit(seen)), 80 / 16 + 1, "a look every 16 px, for its one gun");
}

fn fixture_edit(edit: impl FnOnce(&mut GameData)) -> Sim {
    fixture_players(2, edit)
}

fn fixture_players(count: u8, edit: impl FnOnce(&mut GameData)) -> Sim {
    fixture_map(count, 64, edit)
}

/// The fixture with a flat map `cells` 16 px cells square.
fn fixture_map(count: u8, cells: u32, edit: impl FnOnce(&mut GameData)) -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-ai-buildings-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    for (name, keys) in [
        ("BUILDER", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2;"),
        ("FACTORY", "Builder=1; WorkerTime=30; FootprintX=2; FootprintZ=2; BuildTime=100;"),
        ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=GUN;"),
        ("BOMBER", "CanFly=1; CanMove=1; MaxVelocity=4; CruiseAlt=100; Weapon1=BOMB;"),
        ("COMMANDER", "Commander=1; Builder=1; CanMove=1; MaxVelocity=2;"),
        ("EXTRACTOR", "ExtractsMetal=1; FootprintX=2; FootprintZ=2;"),
    ] {
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; MaxDamage=1000; SightDistance=100; BuildCostMetal=100; {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { tolerance=65535; range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } } [BOMB] { dropped=1; commandfire=1; range=150; reloadtime=1; weaponvelocity=100; [DAMAGE] { default=10; } }").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    for (name, product) in [("BUILDER", "FACTORY"), ("FACTORY", "TANK")] {
        let id = data.unit_id(name).unwrap();
        data.units[id].build_options.push(product.into());
    }
    edit(&mut data);
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let n = (cells * cells) as usize;
    let map = TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..count).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7)
}

/// The fixture's map (`cells` 16 px cells square) with starts: ours at the first, the enemy at
/// the last, the others empty.
fn fixture_with_starts(spots: &[(i64, i64)]) -> Sim {
    fixture_sized(64, spots)
}

#[test]
fn silos_choose_targets_their_missiles_can_reach() {
    let mut sim = fixture_edit(|data| {
        let factory = data.unit_id("FACTORY").unwrap();
        data.units[factory].build_options.clear();
        data.units[factory].weapons[0] = Some("GUN".into());
        let gun = data.weapon_id("GUN").unwrap();
        let w = &mut data.weapons[gun];
        w.stockpile = true;
        w.command_fire = true;
        w.targetable = true;
        w.range = 400.0;
        w.area_of_effect = 128.0;
    });
    sim.los_enabled = false;
    let silo = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(100, 60, 500), 0, true).unwrap();
    sim.grant_stockpile(silo, 1);
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let close = sim.spawn_unit(extractor, 1, FxVec3::from_ints(350, 60, 500), 0, true).unwrap();
    for x in [800, 830, 860] {
        sim.spawn_unit(extractor, 1, FxVec3::from_ints(x, 60, 500), 0, true).unwrap();
    }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert_eq!(ai.info[sim.unit(silo).unwrap().type_id].role, Role::Silo);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    let mut out = Vec::new();
    ai.run_silos(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(matches!(out.as_slice(), [ta_ai_api::Command::Order { order: Order::ManualFire(Target::Ground(p)), .. }]
        if p.within_xz(sim.unit(close).unwrap().pos, fx(32))), "prefer a reachable target over a richer distant cluster: {out:?}");
    sim.remove_unit(close);
    sim.step(&[]);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    out.clear();
    ai.run_silos(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(out.is_empty(), "keep missiles when every target is out of range: {out:?}");
}

#[test]
fn nuclear_targeting_accounts_for_visible_mobile_missile_defence() {
    let mut sim = fixture_edit(|data| {
        let factory = data.unit_id("FACTORY").unwrap();
        data.units[factory].build_options.clear();
        data.units[factory].weapons[0] = Some("GUN".into());
        let gun = data.weapon_id("GUN").unwrap();
        let w = &mut data.weapons[gun];
        w.stockpile = true; w.command_fire = true; w.targetable = true;
        w.range = 400.0; w.area_of_effect = 128.0;
        let tank = data.unit_id("TANK").unwrap();
        data.units[tank].weapons[0] = Some("BOMB".into());
        let anti = data.weapon_id("BOMB").unwrap();
        let w = &mut data.weapons[anti];
        w.dropped = false; w.command_fire = false; w.interceptor = true; w.stockpile = true;
        w.coverage = 200.0; w.range = 32000.0;
    });
    sim.los_enabled = false;
    let silo = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(100, 60, 500), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 1, FxVec3::from_ints(350, 60, 500), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, FxVec3::from_ints(360, 60, 500), 0, true).unwrap();
    sim.grant_stockpile(silo, 1);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    let mut out = Vec::new();
    ai.run_silos(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(out.is_empty(), "one missile must not be wasted on known mobile anti-nuke cover: {out:?}");
    // A moving defence cannot be tracked through the fog using its live position.
    sim.los_enabled = true;
    sim.vision.rebuild(&[]);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    ai.run_silos(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert_eq!(out.len(), 1, "unseen mobile defences must not become omniscient AI intelligence");
}

/// Cover counts by class: an anti-nuke (class 1) is no cover against a tactical launcher's
/// missiles (class 2), and is no anti-nuke to the computer players against them; a tactical
/// defence (class 2, firing at its reload, no stock) stops every missile of a salvo in turn, so
/// what it covers is left alone. A tactical missile goes on nothing worth less than it costs.
#[test]
fn missile_cover_counts_by_class() {
    let setup = |anti_class: u32, stocked: bool, extractor_metal: f64| {
        let mut sim = fixture_edit(|data| {
            let factory = data.unit_id("FACTORY").unwrap();
            data.units[factory].build_options.clear();
            data.units[factory].weapons[0] = Some("GUN".into());
            let gun = data.weapon_id("GUN").unwrap();
            let w = &mut data.weapons[gun];
            w.stockpile = true; w.command_fire = true; w.targetable = true; w.targetable_mask = 2;
            w.range = 400.0; w.area_of_effect = 128.0; w.metal_per_shot = 180.0; w.energy_per_shot = 3600.0;
            let tank = data.unit_id("TANK").unwrap();
            data.units[tank].weapons[0] = Some("BOMB".into());
            let anti = data.weapon_id("BOMB").unwrap();
            let w = &mut data.weapons[anti];
            w.dropped = false; w.command_fire = false; w.interceptor = true; w.interceptor_mask = anti_class; w.stockpile = stocked;
            w.coverage = 200.0; w.range = 32000.0;
            let extractor = data.unit_id("EXTRACTOR").unwrap();
            data.units[extractor].build_cost_metal = extractor_metal;
        });
        sim.los_enabled = false;
        let silo = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(100, 60, 500), 0, true).unwrap();
        sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 1, FxVec3::from_ints(350, 60, 500), 0, true).unwrap();
        sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, FxVec3::from_ints(360, 60, 500), 0, true).unwrap();
        sim.grant_stockpile(silo, 1);
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        ai.remember(&w(&sim), &ai.survey(&w(&sim)));
        let mut out = Vec::new();
        ai.run_silos(&w(&sim), &ai.survey(&w(&sim)), &mut out);
        out.len()
    };
    assert_eq!(setup(1, true, 500.0), 1, "an anti-nuke is no cover against tactical missiles");
    assert_eq!(setup(2, true, 500.0), 0, "a stocked tactical defence counts as cover");
    assert_eq!(setup(2, false, 500.0), 0, "an unstocked one stops each missile in turn: left alone");
    assert_eq!(setup(1, true, 50.0), 0, "nothing worth less than the missile");
    // A building taking strategic missiles is an anti-nuke to the computer players; one taking
    // tactical missiles alone is not, nor one whose interceptor of TA's class keeps no stock: a
    // range circle (TA: Escalation's on its towers, `WeaponDef::range_ring`), covering nothing,
    // the tower a defence by its gun.
    for (class, stocked, gun, anti_nuke) in [(1, true, false, true), (2, false, false, false), (3, false, false, true), (1, false, false, false), (1, false, true, false)] {
        let sim = fixture_edit(|data| {
            let factory = data.unit_id("FACTORY").unwrap();
            data.units[factory].build_options.clear();
            data.units[factory].weapons[0] = gun.then(|| "GUN".into());
            data.units[factory].weapons[1] = Some("BOMB".into());
            let bomb = data.weapon_id("BOMB").unwrap();
            let w = &mut data.weapons[bomb];
            w.dropped = false; w.command_fire = false; w.interceptor = true; w.interceptor_mask = class; w.stockpile = stocked; w.coverage = 200.0;
        });
        let ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        let info = &ai.info[sim.types.id("FACTORY").unwrap()];
        let case = format!("interceptor class {class}, stocked {stocked}, gun {gun}");
        assert_eq!(info.role == Role::AntiNuke, anti_nuke, "{case}");
        assert_eq!(info.coverage.is_some(), class != 1 || stocked, "{case}: what it covers");
        if gun {
            assert_eq!(info.role, Role::Defense, "{case}");
        }
    }
}

#[test]
fn defeating_a_land_enemy_replans_for_the_remaining_island_enemy() {
    let base = fixture_players(3, |_| {});
    let mut heights = vec![60; 128 * 128];
    for z in 0..128 {
        for x in 62..67 { heights[z * 128 + x] = 0; }
    }
    let map = TntMap { width: 128, height: 128, sea_level: 50, heights, features: vec![FEATURE_NONE; 16384], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = [(150, 150), (800, 150), (1800, 1800)].iter().enumerate().map(|(i, &(x, z))| PlayerSetup {
        side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(x, 60, z), metal: fx(1000), energy: fx(1000), ai: true,
    }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &players, 7);
    sim.los_enabled = false;
    let factory = sim.types.id("FACTORY").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    for (i, p) in players.iter().enumerate() { sim.spawn_unit(factory, i as u8, p.start, 0, true).unwrap(); }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(!ai.island && ai.crosses[tank]);
    assert!(ai.factory_reaches(&w(&sim), factory));
    sim.players[1].defeated = true;
    ai.forget_defeated(&w(&sim));
    assert_eq!(ai.enemy_bases, [players[2].start]);
    assert!(ai.island && !ai.crosses[tank], "the remaining enemy needs a sea or air crossing");
    assert!(!ai.factory_reaches(&w(&sim), factory), "the old land-factory reach cache must not survive");
}

#[test]
fn naval_plans_use_long_range_ships_and_follow_enemy_base_changes() {
    let base = fixture_edit(|data| {
        let builder = data.unit_id("BUILDER").unwrap();
        data.units[builder].is_commander = true;
        let factory = data.unit_id("FACTORY").unwrap();
        data.units[factory].min_water_depth = 10.0;
        data.units[factory].floater = true;
        data.units[factory].build_options = vec!["TANK".into(), "BOMBER".into()];
        for name in ["TANK", "BOMBER"] {
            let id = data.unit_id(name).unwrap();
            data.units[id].can_fly = false;
            data.units[id].min_water_depth = 10.0;
            data.units[id].max_water_depth = 255.0;
            data.units[id].floater = true;
        }
        let long = data.unit_id("BOMBER").unwrap();
        data.units[long].build_cost_metal = 10000.0;
        let bomb = data.weapon_id("BOMB").unwrap();
        data.weapons[bomb].command_fire = false;
        data.weapons[bomb].dropped = false;
        data.weapons[bomb].range = 1000.0;
    });
    let heights = (0..4096).map(|i| if i % 64 < 30 { 0 } else { 60 }).collect();
    let map = TntMap { width: 64, height: 64, sea_level: 50, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = [(800, 200), (800, 900)].iter().enumerate().map(|(i, &(x, z))| PlayerSetup {
        side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(x, 60, z), metal: fx(1000), energy: fx(1000), ai: true,
    }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &players, 7);
    sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, players[0].start, 0, true).unwrap();
    sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 1, players[1].start, 0, true).unwrap();
    sim.tick = MINUTE;
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let survey = ai.survey(&w(&sim));
    assert!(survey.commander.is_some(), "the commander can build the yard");
    assert_eq!(survey.minutes, 1);
    let yard = sim.types.id("FACTORY").unwrap();
    assert_eq!(ai.info[yard].role, Role::Factory);
    assert_eq!(ai.info[yard].kind, Locomotion::Naval);
    ai.plan_navy(&w(&sim), &survey);
    let naval = ai.naval.as_ref().expect("a shipyard fits along the coast");
    let short = sim.types.id("TANK").unwrap();
    let long = sim.types.id("BOMBER").unwrap();
    assert_eq!(ai.info[short].spec, ai.info[long].spec, "both ships use the same sea");
    let spec = ai.info[long].spec.unwrap();
    assert!(!map::can_reach(&w(&sim).world, &spec, naval.site, players[1].start, (ai.info[short].range / 20) as i32));
    assert!(map::can_reach(&w(&sim).world, &spec, naval.site, players[1].start, 30));
    assert!(naval.reaches, "the long-range ship can bombard the inland base");

    sim.set_mutators(ta_sim::Mutators { no_experimentals: true, ..Default::default() });
    assert!(sim.is_allowed(yard) && sim.is_allowed(short) && !sim.is_allowed(long));
    ai.replan(&w(&sim));
    assert!(!ai.naval.as_ref().unwrap().reaches, "a restricted ship cannot justify a coastal attack");
    sim.allowed = None;
    sim.set_mutators(Default::default());
    ai.replan(&w(&sim));
    assert!(ai.naval.as_ref().unwrap().reaches, "the same coast is reachable with the long-range ship allowed");

    ai.enemy_bases = vec![FxVec3::from_ints(1000, 60, 900)];
    ai.replan(&w(&sim));
    assert!(!ai.naval.as_ref().unwrap().reaches, "a base beyond every ship's range must invalidate the naval plan");
}

fn fixture_sized(cells: u32, spots: &[(i64, i64)]) -> Sim {
    let mut sim = fixture_map(2, cells, |_| {});
    sim.start_spots = spots.iter().map(|&(x, z)| FxVec3::from_ints(x, 0, z)).collect();
    sim.players[0].start = sim.start_spots[0];
    sim.players[1].start = *sim.start_spots.last().unwrap();
    sim
}

#[test]
fn resource_producing_factories_still_build_armies() {
    let mut sim = fixture_edit(|data| {
        let factory = data.unit_id("FACTORY").unwrap();
        data.units[factory].energy_make = 10.0;
        data.units[factory].metal_make = 0.5;
    });
    let factory_type = sim.types.id("FACTORY").unwrap();
    let factory = sim.spawn_unit(factory_type, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert_eq!(ai.info[factory_type].role, Role::Factory);
    assert!(ai.info[sim.types.id("BUILDER").unwrap()].builds_factory, "constructors must discover the production chain");
    let mut commands = Vec::new();
    ai.run_factories(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(commands.iter().any(|command| matches!(command, ta_ai_api::Command::Produce { factory: id, type_id, count, .. }
        if *id == factory && *type_id == sim.types.id("TANK").unwrap() && *count > 0)), "income must not disable factory production");
}

/// Three tiers of factories and constructors, as the Supreme Commander factions have: each
/// constructor builds the factories up to the tier past its own (and extractors and power), each
/// factory turns out the constructors of its tier. `tiers` 2 leaves the third out (as TA's). The
/// top tier's factory costs `top_energy` energy (the others none).
fn tier_fixture(tiers: u8, top_energy: i64) -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-ai-tiers-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    let mut units = vec![
        ("EXTRACTOR".to_string(), "ExtractsMetal=1; FootprintX=2; FootprintZ=2;".to_string()),
        ("POWER".to_string(), "EnergyMake=20; FootprintX=2; FootprintZ=2;".to_string()),
        ("TANK".to_string(), "CanMove=1; MaxVelocity=2; Weapon1=GUN;".to_string()),
    ];
    for tier in 1..=tiers {
        units.push((format!("BUILD{tier}"), format!("Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2; Category=LEVEL{tier};")));
        let energy = if tier == tiers { top_energy } else { 0 };
        units.push((format!("FACT{tier}"), format!("Builder=1; WorkerTime=30; FootprintX=4; FootprintZ=4; BuildTime=100; BuildCostEnergy={energy}; Category=LEVEL{tier};")));
    }
    for (name, keys) in &units {
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; MaxDamage=1000; SightDistance=100; BuildCostMetal=100; {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { tolerance=65535; range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    for tier in 1..=tiers {
        let builder = data.unit_id(&format!("BUILD{tier}")).unwrap();
        let mut builds = vec!["EXTRACTOR".to_string(), "POWER".to_string()];
        builds.extend((1..=(tier + 1).min(tiers)).map(|t| format!("FACT{t}")));
        data.units[builder].build_options = builds;
        let factory = data.unit_id(&format!("FACT{tier}")).unwrap();
        data.units[factory].build_options = vec![format!("BUILD{tier}"), "TANK".into()];
    }
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let cells = 96u32;
    let n = (cells * cells) as usize;
    let map = TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    sim.start_spots = vec![FxVec3::from_ints(300, 0, 300), FxVec3::from_ints(1300, 0, 1300)];
    sim.players[0].start = sim.start_spots[0];
    sim.players[1].start = sim.start_spots[1];
    // Ten minutes in, metal to spare: past the gates of the first advanced factory.
    sim.tick = 10 * MINUTE;
    let e = &mut sim.players[0].economy;
    e.metal_capacity = fx(10_000);
    e.energy_capacity = fx(10_000);
    e.metal = fx(5000);
    e.energy = fx(10_000);
    sim
}

/// A constructor of our factories' top tier puts up a factory of the next tier its options hold,
/// one at a time and once (the Supreme Commander factions' tech 3), on the economy the first
/// advanced factory takes; with no tier past the second (TA's factories) it never does.
#[test]
fn constructors_climb_the_factory_tiers_one_at_a_time() {
    let mut sim = tier_fixture(3, 0);
    let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
    let ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let tiers = ["FACT1", "FACT2", "FACT3", "BUILD2", "TANK"].map(|n| ai.factory_tier(&w(&sim), id(&sim, n)));
    assert_eq!(tiers, [1, 2, 3, 0, 0], "a factory's tier is the highest tech of the constructors it makes");
    sim.spawn_unit(id(&sim, "FACT2"), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let first = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let second = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 360), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&w(&sim));
    assert_eq!(s.factory_tier, 2);
    let (mut plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let fact3 = id(&sim, "FACT3");
    let task = ai.builder_task(&w(&sim), &s, w(&sim).unit(first).unwrap(), &mut plan);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == fact3), "the next tier's factory: {task:?}");
    assert_eq!(plan.tier, 3);
    let task = ai.builder_task(&w(&sim), &s, w(&sim).unit(second).unwrap(), &mut plan);
    assert!(!matches!(task, Some(Task::Build(t, _)) if t == fact3), "one at a time: {task:?}");
    // Its factory up (a frame is enough), no second.
    sim.spawn_unit(fact3, 0, FxVec3::from_ints(300, 0, 500), 0, false).unwrap();
    let s = ai.survey(&w(&sim));
    assert_eq!(s.factory_tier, 3);
    let (mut plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let task = ai.builder_task(&w(&sim), &s, w(&sim).unit(first).unwrap(), &mut plan);
    assert!(!matches!(task, Some(Task::Build(t, _)) if t == fact3), "one of each tier: {task:?}");
    // Two tiers only, as TA's: the top tier's constructor finds no tier past its own to put up a
    // factory for. (Another of its own tier as the economy grows is no climb:
    // `growth_factory_task`.)
    let mut sim = tier_fixture(2, 0);
    sim.spawn_unit(id(&sim, "FACT2"), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let builder = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&w(&sim));
    let (mut plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let b = w(&sim).unit(builder).unwrap();
    let opts = w(&sim).unit_type(b).ai_build_options.clone();
    assert!(ai.next_tier_task(&w(&sim), &s, b, &opts, 2, &plan).is_none());
    let task = ai.builder_task(&w(&sim), &s, b, &mut plan);
    assert_eq!(plan.tier, 0, "{task:?}");
    assert!(!matches!(task, Some(Task::Build(t, _)) if ai.info[t].role == Role::Factory && ai.factory_tier(&w(&sim), t) > 2), "{task:?}");
}

/// The next tier's factory waits for an income that pays for it within a few minutes, its energy
/// as well as its metal (TA: Escalation's tier 3 labs, 434,000 energy, had gone up on 560 energy a
/// second and drained the store for a quarter of an hour).
#[test]
fn the_next_tier_waits_for_an_income_that_pays_for_it() {
    let mut sim = tier_fixture(3, 400_000);
    let id = |sim: &Sim, name: &str| sim.types.id(name).unwrap();
    sim.spawn_unit(id(&sim, "FACT2"), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let builder = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let fact3 = id(&sim, "FACT3");
    let task_at = |sim: &mut Sim, energy_income: i64| {
        let e = &mut sim.players[0].economy;
        e.metal_income = fx(20);
        e.energy_income = fx(energy_income);
        let mut ai = SkirmishAi::new(0, sim, Difficulty::Normal);
        let s = ai.survey(&w(sim));
        let (mut plan, _) = ai.start_builders(&w(sim), &s, &mut Vec::new());
        ai.builder_task(&w(sim), &s, w(&sim).unit(builder).unwrap(), &mut plan)
    };
    // 500 a second for five minutes and the 10,000 in store fall short of 400,000.
    let task = task_at(&mut sim, 500);
    assert!(!matches!(task, Some(Task::Build(t, _)) if t == fact3), "too dear for the income: {task:?}");
    let task = task_at(&mut sim, 1500);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == fact3), "within five minutes of the income: {task:?}");
}

/// What our army costs in energy for its metal is measured over the whole build tree, each tier
/// its own: from a Commander, a factory and a constructor a tier, tier 3's army lies six steps
/// down (it had been left out, tier 3 taking tier 2's measure). An experimental is no part of it
/// (its energy is budgeted apart).
#[test]
fn the_armys_energy_is_measured_down_to_the_top_tier() {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-ai-deep-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    let mut units = vec![("COM".to_string(), "Commander=1; Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2; BuildCostMetal=100;".to_string())];
    for (tier, energy) in [(1, 600), (2, 1200), (3, 3000)] {
        units.push((format!("FACT{tier}"), format!("Builder=1; WorkerTime=30; FootprintX=4; FootprintZ=4; BuildTime=100; BuildCostMetal=100; Category=LEVEL{tier};")));
        units.push((format!("BUILD{tier}"), format!("Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2; BuildCostMetal=100; Category=LEVEL{tier};")));
        units.push((format!("TANK{tier}"), format!("CanMove=1; MaxVelocity=2; Weapon1=GUN; BuildCostMetal=100; BuildCostEnergy={energy}; Category=LEVEL{tier};")));
    }
    // A boss of the top tier, priced in power as TA: Escalation's are: an experimental by its cost.
    units.push(("BOSS3".to_string(), "CanMove=1; MaxVelocity=1; Weapon1=GUN; BuildCostMetal=6000; BuildCostEnergy=600000; Category=LEVEL3;".to_string()));
    for (name, keys) in &units {
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; MaxDamage=1000; SightDistance=100; {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { tolerance=65535; range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    // The Commander puts up the first factory; each factory makes its tier's constructor and tank;
    // each constructor puts up the next tier's factory.
    let mut options = vec![("COM".to_string(), vec!["FACT1".to_string()])];
    for tier in 1..=3 {
        let mut builds = vec![format!("BUILD{tier}"), format!("TANK{tier}")];
        if tier == 3 {
            builds.push("BOSS3".into());
        }
        options.push((format!("FACT{tier}"), builds));
        if tier < 3 {
            options.push((format!("BUILD{tier}"), vec![format!("FACT{}", tier + 1)]));
        }
    }
    for (unit, builds) in options {
        let id = data.unit_id(&unit).unwrap();
        data.units[id].build_options = builds;
    }
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let n = 64 * 64;
    let map = TntMap { width: 64, height: 64, sea_level: 0, heights: vec![60; n], features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    sim.spawn_unit(sim.types.id("COM").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    let ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert!(ai.info[sim.types.id("BOSS3").unwrap()].experimental);
    assert_eq!(ai.energy_per_metal[1..], [6, 12, 30], "each tier's tanks, tier 3's too, not its boss");
}

#[test]
fn tech_categories_accept_mod_tiers_without_substring_matches() {
    for (category, expected) in [("ARM LEVEL2 KBOT", 2), ("CORE lev2", 2), ("LEV3", 3), ("LEV4", 3), ("LEV5", 3),
        ("LEVEL2 LEV3", 3), ("NOTLEVEL2 LEVEL20 LEV255", 1), ("ARM", 1)] {
        let sim = fixture_edit(|data| {
            let tank = data.unit_id("TANK").unwrap();
            data.units[tank].category = category.into();
        });
        assert_eq!(info::tech_level(w(&sim).types.get(sim.types.id("TANK").unwrap())), expected, "{category}");
    }
}

#[test]
fn remembered_factory_remains_an_air_target_after_los_is_lost() {
    let mut sim = fixture();
    let factory = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 1, FxVec3::from_ints(850, 0, 850), 0, true).unwrap();
    let planes: Vec<_> = (0..3).map(|i| sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, FxVec3::from_ints(150 + 40 * i, 0, 150), 0, true).unwrap()).collect();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert_eq!(ai.info[sim.unit(factory).unwrap().type_id].kind, Locomotion::Ground, "factory products remain ground units");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert_eq!(ai.pick_air_target(&w(&sim)), Some(factory));
    sim.vision.rebuild(&[]);
    sim.tick = 20 * SECOND;
    assert_eq!(sim.seen_by(sim.unit(factory).unwrap(), 0), Seen::Hidden);
    let survey = ai.survey(&w(&sim));
    ai.remember(&w(&sim), &survey);
    assert_eq!(ai.pick_air_target(&w(&sim)), Some(factory));
    let mut commands = Vec::new();
    ai.run_air(&w(&sim), &survey, &mut commands);
    let at = sim.unit(factory).unwrap().pos;
    assert!(commands.iter().any(|c| matches!(c, ta_ai_api::Command::Order { order: Order::Attack(Target::Unit(id)), queue: false, .. } if *id == factory)), "planes sent at the building as it is remembered");
    assert!(commands.iter().any(|c| matches!(c, ta_ai_api::Command::Order { order: Order::Move(p), queue: true, .. } if *p == at)), "and on to its place");
    sim.step(&sim_cmds(&commands));
    for id in planes {
        assert!(matches!(sim.unit(id).unwrap().orders.front(), Some(Order::Attack(Target::Unit(t))) if *t == factory), "the order holds with the building out of sight");
    }
}

#[test]
fn replacement_builder_finishes_factory_after_original_builder_dies() {
    let mut sim = fixture();
    let builder = sim.types.id("BUILDER").unwrap();
    let factory = sim.types.id("FACTORY").unwrap();
    let original = sim.spawn_unit(builder, 0, FxVec3::from_ints(280, 0, 300), 0, true).unwrap();
    let replacement = sim.spawn_unit(builder, 0, FxVec3::from_ints(260, 0, 350), 0, true).unwrap();
    sim.step(&[Command::Order { player: 0, units: vec![original], order: Order::Build { type_id: factory, pos: FxVec3::from_ints(352, 0, 304) }, queue: false }]);
    let frame = sim.unit(original).unwrap().build.unwrap().target;
    for _ in 0..3 { sim.step(&[]); }
    assert!(!sim.unit(frame).unwrap().is_complete());
    // The original constructor is gone; another must discover and finish its frame.
    sim.remove_unit(original);
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let survey = ai.survey(&w(&sim));
    assert!(matches!(ai.finish_task(&w(&sim), &survey, w(&sim).unit(replacement).unwrap(), 1000), Some(Task::Repair(id)) if id == frame));
    let mut commands = Vec::new();
    ai.run_builders(&w(&sim), &survey, &mut commands);
    assert!(commands.iter().any(|c| matches!(c, ta_ai_api::Command::Order { units, order: Order::Repair(id), .. } if units.contains(&replacement) && *id == frame)));
    sim.step(&sim_cmds(&commands));
    for _ in 0..30 { sim.step(&[]); }
    assert!(sim.unit(frame).unwrap().is_complete());
    assert_eq!(sim.players[0].stats.built, 1);
}

#[test]
fn captured_units_leave_the_ais_army_and_repair_assignments() {
    let mut sim = fixture();
    let tank = sim.types.id("TANK").unwrap();
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let captured = sim.spawn_unit(tank, 0, FxVec3::from_ints(400, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(500, 0, 300), 0, true).unwrap();
    sim.step(&[
        Command::SetStates { player: 0, units: vec![captured], fire: Some(0), movement: None },
        Command::Order { player: 1, units: vec![enemy], order: Order::Attack(Target::Unit(captured)), queue: false },
    ]);
    for _ in 0..600 {
        if sim.unit(captured).unwrap().health < fx(850) { break; }
        sim.step(&[]);
    }
    assert!(sim.unit(captured).unwrap().health < fx(850), "the returning tank needs repairs");
    sim.remove_unit(enemy);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.repairing.push((captured, sim.tick));
    let mut commands = Vec::new();
    ai.run_repairs(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(commands.iter().any(|c| matches!(c, ta_ai_api::Command::Order { units, order: Order::Repair(id), .. } if units == &[builder] && *id == captured)));

    sim.transfer_unit(captured, 1);
    commands.clear();
    ai.run_repairs(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(ai.repairing.is_empty(), "capture removes the old owner's repair commitment");
    assert!(commands.is_empty(), "constructors must not be sent to repair the enemy");

    ai.attacking.push(captured);
    ai.defending.push((captured, sim.tick + MINUTE, sim.unit(builder).unwrap().pos));
    ai.muster = Some(army::Muster { units: vec![captured], at: ai.base, since: sim.tick });
    ai.fleet.push(captured);
    let survey = ai.survey(&w(&sim));
    ai.run_army(&w(&sim), &survey, &mut commands);
    ai.run_navy(&w(&sim), &survey, &mut commands);
    assert!(ai.attacking.is_empty());
    assert!(ai.defending.is_empty());
    assert!(ai.muster.as_ref().is_none_or(|m| m.units.is_empty()));
    assert!(ai.fleet.is_empty());
}

#[test]
fn captured_commander_is_not_remembered_as_an_enemy_air_target() {
    let mut sim = fixture();
    let commander = sim.spawn_unit(sim.types.id("COMMANDER").unwrap(), 1, FxVec3::from_ints(700, 0, 700), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert_eq!(ai.enemy_commander.map(|c| c.0), Some(commander));
    sim.transfer_unit(commander, 0);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(ai.enemy_commander.is_none(), "bombers must not keep targeting a captured Commander");
}

/// The player's helper sites a building only on ground the player has seen, whatever building
/// it is and however far the search goes; a computer player may site one anywhere it can build.
#[test]
fn the_helper_never_sites_a_building_in_the_dark() {
    let mut sim = fixture();
    // (Metal everywhere: an extractor may stand anywhere.)
    std::sync::Arc::make_mut(&mut sim.world.metal).fill(200);
    sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
    sim.step(&[]);
    let dark = FxVec3::from_ints(820, 0, 820);
    assert!(!sim.explored(0, dark), "the far corner is unexplored");
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let anywhere = ai.find_site(&w(&sim), extractor, dark, 4, &|_| true);
    assert!(anywhere.is_some_and(|p| !sim.explored(0, p)), "a computer player sites it there, in the dark: {anywhere:?}");
    ai.helper = true;
    let site = ai.find_site(&w(&sim), extractor, dark, 48, &|_| true);
    assert!(site.is_some_and(|p| sim.explored(0, p)), "the helper looks further and finds explored ground: {site:?}");
}

/// A constructor the player takes back off its economy duty, in the middle of upgrading an
/// extractor, gets no more orders for it: not while others stay on duty either.
#[test]
fn a_unit_taken_off_duty_mid_upgrade_is_left_alone() {
    let mut sim = fixture();
    std::sync::Arc::make_mut(&mut sim.world.metal).fill(200);
    let builder_type = sim.types.id("BUILDER").unwrap();
    let builder = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let other = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(380, 0, 300), 0, true).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    let deposit = officer.ai.deposits.iter().enumerate().min_by_key(|(_, d)| dist(d.pos, officer.ai.base)).unwrap().0;
    let extractor_type = sim.types.id("EXTRACTOR").unwrap();
    let old = sim.spawn_unit(extractor_type, 0, officer.ai.deposits[deposit].pos, 0, true).unwrap();
    officer.set(builder, Some(Duty::Economy));
    officer.set(other, Some(Duty::Economy));
    officer.ai.upgrades.push(Upgrade { deposit, builder, old, new_type: extractor_type, since: 0, reclaims: 0 });
    // Taken back (a player's order), the other still on duty: its upgrade goes with it.
    officer.set(builder, None);
    assert!(officer.ai.upgrades.is_empty(), "the upgrade is given up with the duty");
    for _ in 0..4 * THINK_TICKS {
        let commands = officer.think(&sim);
        assert!(
            !commands.iter().any(|c| matches!(c, Command::Order { units, .. } if units.contains(&builder))),
            "no orders for a unit back under the player's command: {commands:?}"
        );
        sim.step(&commands);
    }
}

/// An extractor of ours that a constructor is taking apart, to put a better one in its place, is
/// no unfinished building to finish: nobody is sent to it (a builder would only mend it as it
/// went). They were, and built it back up and finished it again every tick, for ever: TA:
/// Enhanced's CAIACK upgrading a CORMEX on Coast To Coast, with the Commander and four CAICKs
/// sent to finish it. Left part taken apart (its constructor gone), it is whole again by itself
/// (`Sim::whole_again`): nothing to finish.
#[test]
fn an_extractor_being_taken_apart_for_an_upgrade_is_not_given_helpers() {
    let mut sim = fixture_edit(|data| {
        let builder = data.unit_id("BUILDER").unwrap();
        data.units[builder].can_reclaim = true;
        let extractor = data.unit_id("EXTRACTOR").unwrap();
        data.units[extractor].build_time = 3000.0;
    });
    let builder_type = sim.types.id("BUILDER").unwrap();
    let reclaimer = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let helper = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let old = sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 0, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::ReclaimUnit(old), queue: false }]);
    for _ in 0..SECOND {
        sim.step(&[]);
    }
    assert!(sim.unit(old).is_some_and(|u| !u.is_complete() && sim.being_taken_apart(u)), "being taken apart");
    let survey = ai.survey(&w(&sim));
    assert!(ai.finish_task(&w(&sim), &survey, w(&sim).unit(helper).unwrap(), 1000).is_none(), "nothing to finish");
    let mut commands = Vec::new();
    ai.run_builders(&w(&sim), &survey, &mut commands);
    assert!(!commands.iter().any(|c| matches!(c, ta_ai_api::Command::Order { order: Order::Repair(id), .. } if *id == old)), "nobody sent to it: {commands:?}");
    sim.remove_unit(reclaimer);
    for _ in 0..SECOND {
        sim.step(&[]);
    }
    assert!(sim.unit(old).is_some_and(|u| u.is_complete()), "left part taken apart: whole again");
    let survey = ai.survey(&w(&sim));
    assert!(ai.finish_task(&w(&sim), &survey, w(&sim).unit(helper).unwrap(), 1000).is_none(), "and nothing to finish");
}

#[test]
fn capturing_an_upgrade_builder_does_not_destroy_the_old_extractor() {
    let mut sim = fixture();
    std::sync::Arc::make_mut(&mut sim.world.metal).fill(200);
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let deposit = ai.deposits.iter().enumerate().min_by_key(|(_, d)| dist(d.pos, ai.base)).unwrap().0;
    let extractor_type = sim.types.id("EXTRACTOR").unwrap();
    let old = sim.spawn_unit(extractor_type, 0, ai.deposits[deposit].pos, 0, true).unwrap();
    let upgrade = Upgrade { deposit, builder, old, new_type: extractor_type, since: 0, reclaims: 2 };
    ai.upgrades.push(upgrade);
    let mut commands = Vec::new();
    ai.run_upgrades(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(commands.iter().any(|c| matches!(c, ta_ai_api::Command::SelfDestruct { units, .. } if units == &[old])), "an owned builder can replace the old extractor");

    commands.clear();
    sim.transfer_unit(builder, 1);
    ai.run_upgrades(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(ai.upgrades.is_empty());
    assert!(commands.is_empty(), "the captured builder cannot replace the extractor, so leave it intact");

    sim.transfer_unit(builder, 0);
    sim.transfer_unit(old, 1);
    ai.upgrades.push(upgrade);
    ai.run_upgrades(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert!(ai.upgrades.is_empty(), "capturing the extractor also ends the old owner's upgrade job");
    assert!(commands.is_empty());
}


#[test]
fn a_captured_builders_cancelled_work_is_not_blacklisted_as_unreachable() {
    let mut sim = fixture();
    let builder = sim.types.id("BUILDER").unwrap();
    let factory = sim.types.id("FACTORY").unwrap();
    let b = sim.spawn_unit(builder, 0, FxVec3::from_ints(280, 60, 300), 0, true).unwrap();
    let site = FxVec3::from_ints(352, 60, 304);
    let frame = sim.spawn_unit(factory, 0, site, 0, false).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    ai.issued.push((b, factory, site, sim.tick));
    ai.issued_repairs.push((b, frame, sim.tick));
    sim.transfer_unit(b, 1);
    sim.tick += THINK_TICKS;
    ai.run_builders(&w(&sim), &ai.survey(&w(&sim)), &mut Vec::new());
    assert!(ai.issued.is_empty() && ai.issued_repairs.is_empty());
    assert!(ai.failed.is_empty(), "capture says nothing about whether a build site can be reached");
    assert!(ai.unreachable_units.is_empty(), "other constructors may still finish the frame");
    assert!(ai.refusals.is_empty(), "the captured builder did not refuse its work");
}

#[test]
fn an_ally_who_needs_metal_gets_what_we_can_spare_and_an_enemy_nothing() {
    let mut sim = fixture();
    sim.set_team(1, 0);
    // (Each side in the game: a player without units is out.)
    let tank = sim.types.id("TANK").unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(700, 0, 700), 0, true).unwrap();
    sim.spawn_unit(tank, 1, FxVec3::from_ints(150, 0, 150), 0, true).unwrap();
    let mut ai = SkirmishAi::new(1, &sim, Difficulty::Normal);
    // (The one asking is short of metal: a full store takes nothing more.)
    let room = Fx::from_int(120);
    sim.players[0].economy.metal = sim.players[0].economy.metal_capacity - room;
    sim.step(&[Command::Signal { player: 0, kind: SignalKind::NeedMetal, at: FxVec3::from_ints(100, 0, 100) }]);
    let mut out = Vec::new();
    ai.hear_allies(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(matches!(out[..], [ta_ai_api::Command::Share { player: 1, to: 0, metal, energy }] if metal > Fx::ZERO && energy == Fx::ZERO), "{out:?}");
    assert!(matches!(out[..], [ta_ai_api::Command::Share { metal, .. }] if metal <= room + Fx::from_int(2)), "no more than their store takes: {out:?}");
    assert!(matches!(ai.take_answers()[..], [Answer::Sent { to: 0, metal, energy: 0 }] if metal > 0));
    // The same signal is heard once.
    let mut out = Vec::new();
    ai.hear_allies(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(out.is_empty() && ai.take_answers().is_empty());
    // An enemy's is not heard at all.
    sim.set_team(1, 1);
    sim.step(&[Command::Signal { player: 0, kind: SignalKind::NeedMetal, at: FxVec3::from_ints(100, 0, 100) }]);
    let mut out = Vec::new();
    ai.hear_allies(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(out.is_empty() && ai.take_answers().is_empty());
}

#[test]
fn an_ally_calling_for_defence_gets_units_sent_to_the_spot() {
    let mut sim = fixture();
    sim.set_team(1, 0);
    let tank = sim.types.id("TANK").unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(700, 0, 700), 0, true).unwrap();
    for i in 0..12 {
        sim.spawn_unit(tank, 1, FxVec3::from_ints(150 + 30 * i, 0, 150), 0, true).unwrap();
    }
    let mut ai = SkirmishAi::new(1, &sim, Difficulty::Normal);
    let spot = FxVec3::from_ints(800, 0, 800);
    sim.step(&[Command::Signal { player: 0, kind: SignalKind::Defend, at: spot }]);
    assert!(sim.signals.iter().any(|g| g.kind == SignalKind::Defend && g.player == 0), "the battle keeps the signal");
    let s = ai.survey(&w(&sim));
    ai.remember(&w(&sim), &s);
    let mut out = Vec::new();
    ai.hear_allies(&w(&sim), &s, &mut out);
    ai.run_army(&w(&sim), &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, ta_ai_api::Command::Order { player: 1, order: Order::Fight(p), .. } if p.within_xz(spot, fx(16)))), "{out:?}");
    assert!(ai.take_answers().contains(&Answer::Defending { to: 0 }));
}

#[test]
fn raided_with_nothing_at_home_we_call_our_allies_to_defend() {
    // Player 1 (us) and player 0 allies; player 2 raids our base.
    let mut sim = fixture_players(3, |_| {});
    sim.set_team(1, 0);
    let factory = sim.types.id("FACTORY").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(900, 0, 900), 0, true).unwrap();
    sim.spawn_unit(factory, 1, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    for i in 0..8 {
        sim.spawn_unit(tank, 2, FxVec3::from_ints(380 + 20 * i, 0, 380), 0, true).unwrap();
    }
    // (Allies see through their team's first player's eyes.)
    sim.vision.set_all(0, ta_sim::vision::LOS);
    sim.vision.set_all(1, ta_sim::vision::LOS);
    let mut ai = SkirmishAi::new(1, &sim, Difficulty::Normal);
    let s = ai.survey(&w(&sim));
    ai.remember(&w(&sim), &s);
    assert!(!ai.threats(&w(&sim), &s).is_empty(), "the raid is seen");
    let mut out = Vec::new();
    ai.run_army(&w(&sim), &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, ta_ai_api::Command::Signal { player: 1, kind: SignalKind::Defend, .. })), "{out:?}");
    // Once a minute at most.
    let mut again = Vec::new();
    ai.run_army(&w(&sim), &s, &mut again);
    assert!(!again.iter().any(|c| matches!(c, ta_ai_api::Command::Signal { .. })));
}

/// A raid on the base is met by units that can hit the raiders: none go after a raider under a
/// pond by the base, where their guns cannot reach it (they went, and stood over it, sent again
/// every 25 seconds), and they go after one on dry land.
#[test]
fn the_base_is_defended_by_units_that_can_hit_the_raiders() {
    // The base at (300, 300), a pond 10 deep 240 px from it (the fixture's units count as 8
    // high, so one on its floor is under the water); the tanks ford it.
    let raid = |at: (i64, i64)| {
        let base = fixture_edit(|data| {
            let tank = data.unit_id("TANK").unwrap();
            data.units[tank].max_water_depth = 20.0;
        });
        let mut heights = vec![60; 4096];
        for z in 8..16 {
            for x in 28..36 {
                heights[z * 64 + x] = 30;
            }
        }
        let map = TntMap { width: 64, height: 64, sea_level: 40, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
        let players: Vec<_> = [(300, 300), (900, 900)].iter().enumerate().map(|(i, &(x, z))| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(x, 60, z), metal: fx(1000), energy: fx(1000), ai: true }).collect();
        let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &players, 7);
        sim.los_enabled = false;
        let tank = sim.types.id("TANK").unwrap();
        sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        for i in 0..6 {
            sim.spawn_unit(tank, 0, FxVec3::from_ints(200 + 30 * i, 60, 440), 0, true).unwrap();
        }
        let raider = sim.spawn_unit(tank, 1, FxVec3::from_ints(at.0, 60, at.1), 0, true).unwrap();
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
        let s = ai.survey(&w(&sim));
        ai.remember(&w(&sim), &s);
        assert!(!ai.threats(&w(&sim), &s).is_empty(), "the raid is seen");
        let mut out = Vec::new();
        ai.run_army(&w(&sim), &s, &mut out);
        let spot = FxVec3::from_ints(at.0, 0, at.1);
        let sent = out.iter().any(|c| matches!(c, ta_ai_api::Command::Order { player: 0, order: Order::Fight(p), .. } if p.within_xz(spot, fx(64))));
        (sim.submerged(sim.unit(raider).unwrap()), sent)
    };
    assert_eq!(raid((512, 192)), (true, false), "a raider under the pond: under the water, no one sent");
    assert_eq!(raid((512, 440)), (false, true), "a raider on land: units sent");
}

/// A row of a movement's regions read whole (as a sweep over the map reads them) is each of its
/// cells' regions, asked one by one: across a channel that parts the land, on the map's edges
/// and off them, for a tank and for a movement whose regions were never made.
#[test]
fn a_row_of_the_regions_read_whole_is_its_cells_regions() {
    let base = fixture();
    let mut heights = vec![60; 4096];
    for z in 0..64 {
        for x in 28..36 {
            heights[z * 64 + x] = 0;
        }
    }
    let map = TntMap { width: 64, height: 64, sea_level: 40, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(100 + 800 * i, 60, 100), metal: fx(1000), energy: fx(1000), ai: true }).collect();
    let sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &players, 7);
    let battle = w(&sim);
    let tank = sim.move_spec(sim.types.id("TANK").unwrap());
    // (A footprint no unit has: its regions are not made.)
    let unmade = ta_ai_api::world::MoveSpec { footprint: (7, 5), ..tank };
    let mut row = vec![9; 3];
    for spec in [tank, unmade] {
        for z in [-1, 0, 31, 63, 64] {
            battle.world.component_row(&spec, z, &mut row);
            let cells: Vec<_> = (0..64).map(|x| battle.world.component(&spec, (x, z))).collect();
            assert_eq!(row, cells, "row {z}, footprint {:?}", spec.footprint);
        }
    }
    battle.world.component_row(&tank, 31, &mut row);
    assert!(row[4] != 0 && row[60] != 0 && row[4] != row[60], "the channel parts the land: {} and {}", row[4], row[60]);
    battle.world.component_row(&unmade, 31, &mut row);
    assert!(row.iter().all(|&r| r == 0), "no regions where none were made");
}

/// What it has not seen it does not know: an enemy factory out of sight is no target, and no
/// enemy base is found where none was seen.
#[test]
fn unseen_enemy_buildings_are_unknown() {
    let mut sim = fixture_with_starts(&[(150, 150), (850, 850)]);
    let factory = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 1, FxVec3::from_ints(850, 0, 850), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, FxVec3::from_ints(150, 0, 150), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert_eq!(ai.enemy_bases, [FxVec3::from_ints(850, 0, 850)], "the map's other start");
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(ai.enemy_buildings.is_empty(), "nothing seen");
    assert_eq!(ai.pick_air_target(&w(&sim)), None);
    assert_eq!(ai.enemy_base_seen, [false], "a start not looked at");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert_eq!(ai.pick_air_target(&w(&sim)), Some(factory));
    assert_eq!((ai.enemy_base_seen.clone(), ai.enemy_base_owners.clone()), (vec![true], vec![1]), "seen: their base, and whose");
}

/// A building destroyed out of our sight is remembered until we look at its place; then it is
/// forgotten (no unit is looked up we cannot see).
#[test]
fn buildings_lost_unseen_are_remembered_until_their_place_is_seen() {
    let mut sim = fixture_with_starts(&[(150, 150), (850, 850)]);
    let factory = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 1, FxVec3::from_ints(850, 0, 850), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(150, 0, 150), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == factory));
    sim.vision.rebuild(&[]);
    sim.remove_unit(factory);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == factory), "destroyed where we could not see: still known");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(!ai.enemy_buildings.iter().any(|b| b.0 == factory), "its place seen without it");
}

/// Radar tells where, not what: a contact is a threat, but no building or unit known.
#[test]
fn radar_contacts_are_not_identified() {
    let mut sim = fixture_with_starts(&[(150, 150), (850, 850)]);
    let factory = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 1, FxVec3::from_ints(850, 0, 850), 0, true).unwrap();
    let tank = sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, FxVec3::from_ints(600, 0, 600), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    sim.vision.set_all(0, ta_sim::vision::RADAR);
    assert_eq!(sim.seen_by(sim.unit(tank).unwrap(), 0), Seen::Radar);
    let survey = ai.survey(&w(&sim));
    assert!(survey.enemies.is_empty() && survey.contacts.len() == 2, "two contacts, nothing seen");
    ai.remember(&w(&sim), &survey);
    assert!(ai.enemy_buildings.is_empty() && ai.enemy_army.is_empty());
    assert!(ai.threat.at(FxVec3::from_ints(600, 0, 600)) > 0, "a contact is a threat");
    assert!(!ai.enemy_buildings.iter().any(|b| b.0 == factory));
    assert_eq!(ai.enemy_base_seen, [false]);
}

/// A computer player's window shows what its side sees: an enemy in sight without what a player
/// cannot see of it (its orders), one on radar alone as a contact (where and whose), nothing of one
/// out of sight; no enemy's economy; its side's signals, not the enemy's. A test's look inside the
/// computer players sees the whole battle.
#[test]
fn the_window_shows_what_the_players_side_sees() {
    let mut sim = fixture_with_starts(&[(150, 150), (850, 850)]);
    let tank = sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, FxVec3::from_ints(600, 0, 600), 0, true).unwrap();
    sim.step(&[Command::Order { player: 1, units: vec![tank], order: Order::Move(FxVec3::from_ints(300, 0, 300)), queue: false }]);
    let at = sim.unit(tank).unwrap().pos;
    sim.players[1].economy.metal = Fx::from_int(500);
    for player in [0, 1] {
        sim.signals.push(ta_sim::Signal { player, kind: SignalKind::Attack, at: FxVec3::from_ints(400, 0, 400), tick: 0 });
    }
    // (Its unit, its contacts, whose signals, the enemy's metal.)
    let look = |sim: &Sim, eyes: Option<u8>| {
        let mut window = crate::native::Window::default();
        window.take(sim, eyes);
        let queries = crate::native::SimQueries { sim, eyes };
        let b = window.battle(sim, &queries);
        (b.unit(tank).cloned(), b.contacts.to_vec(), b.signals.iter().map(|g| g.player).collect::<Vec<u8>>(), b.players[1].economy.metal)
    };

    sim.vision.set_all(0, ta_sim::vision::LOS);
    let (seen, contacts, signals, metal) = look(&sim, Some(0));
    let seen = seen.expect("in sight");
    assert!(seen.orders.is_empty() && seen.pos == at, "where it is, not where it goes");
    assert!(contacts.is_empty());
    assert_eq!((signals, metal), (vec![0], Fx::ZERO), "our signals, not the enemy's economy");
    let (whole, _, signals, metal) = look(&sim, None);
    assert_eq!(whole.expect("all of it").orders.len(), 1);
    assert_eq!((signals, metal), (vec![0, 1], Fx::from_int(500)));

    sim.vision.rebuild(&[]);
    sim.vision.set_all(0, ta_sim::vision::RADAR);
    let (seen, contacts, _, _) = look(&sim, Some(0));
    assert!(seen.is_none(), "on radar: not a unit known");
    assert_eq!(contacts, [ta_ai_api::Contact { id: tank, owner: 1, pos: at, carried: false }]);

    sim.vision.rebuild(&[]);
    let (seen, contacts, _, _) = look(&sim, Some(0));
    assert!(seen.is_none() && contacts.is_empty(), "out of sight: nothing");
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    sim.vision.set_all(0, ta_sim::vision::RADAR);
    let survey_whole = ai.survey(&w(&sim));
    let mut window = crate::native::Window::default();
    window.take(&sim, Some(0));
    let queries = crate::native::SimQueries { sim: &sim, eyes: Some(0) };
    let survey_seen = ai.survey(&window.battle(&sim, &queries));
    assert_eq!(survey_whole.contacts, survey_seen.contacts, "the survey finds the same contacts either way");
    ai.remember(&window.battle(&sim, &queries), &survey_seen);
    assert!(ai.enemy_army.is_empty());

    // Its questions are answered as much: about its side's sight alone, about the units it sees.
    use ta_ai_api::Queries;
    let still = sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, FxVec3::from_ints(700, 0, 650), 0, true).unwrap();
    let there = sim.unit(still).unwrap().pos;
    sim.vision.rebuild(&[]);
    sim.vision.set_all(1, ta_sim::vision::LOS);
    let (whole, ours) = (crate::native::SimQueries { sim: &sim, eyes: None }, crate::native::SimQueries { sim: &sim, eyes: Some(0) });
    assert!(whole.in_sight(1, there) && !ours.in_sight(1, there), "not the enemy's sight");
    assert_eq!((whole.seen_by(still, 1), ours.seen_by(still, 1)), (Seen::Visible, Seen::Hidden));
    assert!(whole.flags_at(sim.vision_slot(1), there) != 0 && ours.flags_at(sim.vision_slot(1), there) == 0);
    assert!(whole.stands_still(still) && !ours.stands_still(still), "out of its sight: nothing known of it");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    let ours = crate::native::SimQueries { sim: &sim, eyes: Some(0) };
    assert!(ours.stands_still(still), "in sight: seen standing");
    assert_eq!(ours.seen_by(still, 0), Seen::Visible);
}

/// The enemy's starts are looked at: one found empty is dropped, one with their buildings is
/// their base; a scout is sent to those not looked at yet.
#[test]
fn starts_are_looked_at_and_the_enemy_found() {
    let mut sim = fixture_sized(256, &[(300, 300), (3800, 300), (300, 3800), (3800, 3800)]);
    sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 1, FxVec3::from_ints(3810, 0, 3790), 0, true).unwrap();
    let scout = sim.spawn_unit(sim.types.id("TANK").unwrap(), 0, FxVec3::from_ints(310, 0, 350), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert_eq!(ai.enemy_bases.len(), 3, "the three other starts, which is the enemy's not known");
    let survey = ai.survey(&w(&sim));
    ai.remember(&w(&sim), &survey);
    let mut commands = Vec::new();
    ai.run_scouting(&w(&sim), &survey, &mut commands);
    assert_eq!(ai.ground_scout, Some(scout), "the army's fastest goes");
    let firsts: Vec<FxVec3> = commands.iter().filter_map(|c| match c { ta_ai_api::Command::Order { units, order: Order::Move(p), .. } if units == &[scout] => Some(*p), _ => None }).collect();
    assert_eq!(firsts.len(), 3, "every start to look at, nearest first: {firsts:?}");
    // Every start looked at: the two empty ones dropped, the enemy's found.
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert_eq!(ai.enemy_bases, [FxVec3::from_ints(3800, 0, 3800)], "the empty starts dropped");
    assert_eq!(ai.enemy_base_seen, [true]);
    let mut commands = Vec::new();
    ai.run_scouting(&w(&sim), &ai.survey(&w(&sim)), &mut commands);
    assert_eq!(ai.ground_scout, None, "nothing left to look for");
}

// ---- Duties ----------------------------------------------------------------------------------

#[test]
fn duties_are_cycled_through_one_by_one_and_then_none() {
    let mut seen = Vec::new();
    let mut duty = None;
    for _ in 0..5 {
        duty = Duty::next(duty);
        seen.push(duty);
    }
    assert_eq!(seen, [Some(Duty::Economy), Some(Duty::Repair), Some(Duty::Reclaim), Some(Duty::Defence), None]);
    assert_eq!(Duty::next(duty), Some(Duty::Economy), "and round again");
    assert_eq!(Duty::ALL.iter().map(|d| d.name()).collect::<Vec<_>>(), ["economy", "repair", "reclaim", "defence"]);
}

#[test]
fn the_officer_orders_only_the_constructors_on_duty_and_runs_no_factory() {
    let mut sim = fixture();
    let (builder, factory, tank) = (sim.types.id("BUILDER").unwrap(), sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    let on_duty = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let free = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 360), 0, true).unwrap();
    let plant = sim.spawn_unit(factory, 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(500, 0, 300), 0, true).unwrap();
    // The factory has work (a computer player's builders would help it, and its factory would make
    // more).
    sim.step(&[Command::Produce { player: 0, factory: plant, type_id: tank, count: 2 }]);
    // (Work of the duty's own: an extractor left unfinished near by. The economy duty does not help
    // at the factories.)
    let frame = sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 0, FxVec3::from_ints(360, 0, 240), 0, false).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    officer.set(on_duty, Some(Duty::Economy));
    let mut ordered = Vec::new();
    for _ in 0..30 * 90 {
        let commands = officer.think(&sim);
        ordered.extend(commands.iter().cloned());
        sim.step(&commands);
    }
    assert!(ordered.iter().any(|c| matches!(c, Command::Order { order: Order::Repair(id), .. } if *id == frame)), "the constructor on duty was given work: {ordered:?}");
    assert!(ordered.iter().all(|c| matches!(c, Command::Order { player: 0, units, .. } if units == &[on_duty])), "orders for the constructor on duty only: {ordered:?}");
    assert!(sim.unit(free).unwrap().orders.is_empty());
    assert!(sim.unit(frame).is_some_and(|u| u.is_complete()), "and it finished the extractor");
    assert_eq!(officer.units().collect::<Vec<_>>(), [(on_duty, Duty::Economy)], "and it stays on duty");
}

/// A constructor on duty its owner drives from the first-person view (`Command::DirectControl`)
/// takes no orders, and the officer gives it none (it gave them every beat, refused, and marked
/// their sites as failed); its duty waits, and let go it goes back to the duty's work.
#[test]
fn the_officer_leaves_a_driven_constructor_alone_until_it_is_let_go() {
    let mut sim = fixture();
    let on_duty = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let frame = sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 0, FxVec3::from_ints(360, 0, 240), 0, false).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    officer.set(on_duty, Some(Duty::Economy));
    let still = ta_sim::DirectInput { throttle: 0, turn: 0, course: None, heading: 0, pitch: 0, fire: false, alt: ta_sim::AltTrigger::Off, eye: None };
    let drive = Command::DirectControl { player: 0, unit: on_duty, input: Some(still) };
    sim.step(std::slice::from_ref(&drive));
    for _ in 0..30 * 20 {
        let commands = officer.think(&sim);
        assert!(commands.is_empty(), "no orders for a driven constructor: {commands:?}");
        sim.step(std::slice::from_ref(&drive));
    }
    assert!(officer.ai.failed.is_empty(), "no site taken for one that cannot be built on");
    assert_eq!(officer.duty(on_duty), Some(Duty::Economy), "its duty waits");
    sim.step(&[Command::DirectControl { player: 0, unit: on_duty, input: None }]);
    let mut ordered = Vec::new();
    for _ in 0..30 * 20 {
        let commands = officer.think(&sim);
        ordered.extend(commands.iter().cloned());
        sim.step(&commands);
    }
    assert!(ordered.iter().any(|c| matches!(c, Command::Order { order: Order::Repair(id), .. } if *id == frame)), "let go, back to work: {ordered:?}");
}

/// A constructor that comes to the economy duty helping at a factory (the player's order, or the
/// repair or defence duty's help) leaves it when the duty has nothing of its own for it, for the
/// economy duty never helps at the factories, and is told of as idle only once it is.
#[test]
fn the_economy_duty_takes_a_helper_off_the_factory_when_it_has_nothing_to_do() {
    let mut sim = fixture();
    let (builder, factory, tank) = (sim.types.id("BUILDER").unwrap(), sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    let helper = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let plant = sim.spawn_unit(factory, 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    // (The fixture's builder can build only the factory: the economy duty has nothing for it.)
    sim.step(&[
        Command::Produce { player: 0, factory: plant, type_id: tank, count: 20 },
        Command::Order { player: 0, units: vec![helper], order: Order::Guard(plant), queue: false },
    ]);
    let guarding = |sim: &Sim| sim.unit(helper).unwrap().orders.iter().any(|o| matches!(o, Order::Guard(_)));
    assert!(guarding(&sim), "it helps the factory");
    let mut officer = DutyOfficer::new(0, &sim);
    officer.set(helper, Some(Duty::Economy));
    let mut ordered = Vec::new();
    for _ in 0..30 * 5 {
        let commands = officer.think(&sim);
        ordered.extend(commands.iter().cloned());
        sim.step(&commands);
    }
    assert!(!guarding(&sim), "it left the factory: {:?}", sim.unit(helper).unwrap().orders);
    assert!(matches!(officer.status(helper), Some(DutyStatus::Idle(_))), "and has nothing to do: {:?}", officer.status(helper));
    assert!(ordered.len() <= 2, "once, not every beat: {ordered:?}");
    assert!(ordered.iter().all(|c| matches!(c, Command::Order { units, .. } if units == &[helper])));
}

#[test]
fn units_that_are_lost_given_away_or_cannot_serve_leave_their_duty() {
    let mut sim = fixture();
    let (builder, factory, tank) = (sim.types.id("BUILDER").unwrap(), sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    let kept = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let lost = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 360), 0, true).unwrap();
    let given = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 420), 0, true).unwrap();
    let plant = sim.spawn_unit(factory, 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let not_a_builder = sim.spawn_unit(tank, 0, FxVec3::from_ints(500, 0, 300), 0, true).unwrap();
    let frame = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 480), 0, false).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    assert!(DutyOfficer::can_serve(&sim, sim.unit(kept).unwrap()));
    assert!(!DutyOfficer::can_serve(&sim, sim.unit(plant).unwrap()), "a factory takes no duty");
    assert!(!DutyOfficer::can_serve(&sim, sim.unit(not_a_builder).unwrap()));
    for id in [kept, lost, given, plant, not_a_builder, frame] {
        officer.set(id, Some(Duty::Repair));
    }
    sim.remove_unit(lost);
    sim.transfer_unit(given, 1);
    officer.think(&sim);
    assert_eq!(officer.units().collect::<Vec<_>>(), [(kept, Duty::Repair)]);
    assert_eq!(officer.duty(kept), Some(Duty::Repair));
    assert_eq!(officer.duty(lost), None);
    officer.set(kept, None);
    assert!(officer.is_empty());
}

#[test]
fn the_officer_thinks_on_the_beat_and_is_quiet_with_no_one_on_duty() {
    let mut sim = fixture();
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    for tick in 0..60 {
        sim.tick = tick;
        assert!(officer.think(&sim).is_empty(), "nobody is on duty");
    }
    officer.set(builder, Some(Duty::Economy));
    let mut beats = Vec::new();
    for tick in 0..60 {
        sim.tick = tick;
        // (Nothing steps the sim here: the same job is given at every beat.)
        if !officer.think(&sim).is_empty() {
            beats.push(tick);
        }
    }
    assert!(beats.iter().all(|t| t % THINK_TICKS == 0), "{beats:?}");
}

#[test]
fn a_constructor_on_repair_duty_mends_a_hurt_unit_that_stands_and_leaves_one_on_the_move() {
    let mut sim = fixture();
    let (builder, tank) = (sim.types.id("BUILDER").unwrap(), sim.types.id("TANK").unwrap());
    let mender = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let hurt = sim.spawn_unit(tank, 0, FxVec3::from_ints(380, 0, 300), 0, true).unwrap();
    let marching = sim.spawn_unit(tank, 0, FxVec3::from_ints(380, 0, 380), 0, true).unwrap();
    let raiders = [sim.spawn_unit(tank, 1, FxVec3::from_ints(470, 0, 300), 0, true).unwrap(), sim.spawn_unit(tank, 1, FxVec3::from_ints(470, 0, 380), 0, true).unwrap()];
    // The raiders' guns (the units hold their fire, so only they are hurt) wear both down.
    sim.step(&[
        Command::SetStates { player: 0, units: vec![hurt, marching], fire: Some(0), movement: None },
        Command::Order { player: 1, units: vec![raiders[0]], order: Order::Attack(Target::Unit(hurt)), queue: false },
        Command::Order { player: 1, units: vec![raiders[1]], order: Order::Attack(Target::Unit(marching)), queue: false },
    ]);
    for _ in 0..1200 {
        if sim.unit(hurt).unwrap().health < fx(850) && sim.unit(marching).unwrap().health < fx(850) {
            break;
        }
        sim.step(&[]);
    }
    for raider in raiders {
        sim.remove_unit(raider);
    }
    let max = sim.unit_type(sim.unit(hurt).unwrap()).max_health;
    assert!(sim.unit(hurt).unwrap().health < max && sim.unit(marching).unwrap().health < max);
    // One of them is on its way somewhere.
    sim.step(&[Command::Order { player: 0, units: vec![marching], order: Order::Move(FxVec3::from_ints(900, 0, 900)), queue: false }]);
    let mut officer = DutyOfficer::new(0, &sim);
    officer.set(mender, Some(Duty::Repair));
    sim.tick = 0;
    let commands = officer.think(&sim);
    assert!(matches!(&commands[..], [Command::Order { units, order: Order::Repair(id), .. }] if units == &[mender] && *id == hurt), "the one that stands: {commands:?}");
    sim.step(&commands);
    for _ in 0..30 * 60 {
        let commands = officer.think(&sim);
        sim.step(&commands);
    }
    assert!(sim.unit(hurt).unwrap().health >= max, "mended whole");
}

/// A saved game keeps the duties as a few bytes and puts them back on the constructors still there:
/// not on those lost, given away or unfinished since, nor on a unit that cannot serve, and nonsense
/// puts back nothing.
#[test]
fn the_duties_are_kept_for_a_saved_game_and_put_back_on_what_is_still_there() {
    let mut sim = fixture();
    let (builder, factory, tank) = (sim.types.id("BUILDER").unwrap(), sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    let spawn = |sim: &mut Sim, t: usize, owner: u8, k: i64| sim.spawn_unit(t, owner, FxVec3::from_ints(300, 0, 300 + 60 * k), 0, true).unwrap();
    let (a, b, lost, given) = (spawn(&mut sim, builder, 0, 0), spawn(&mut sim, builder, 0, 1), spawn(&mut sim, builder, 0, 2), spawn(&mut sim, builder, 0, 3));
    let (plant, not_a_builder) = (spawn(&mut sim, factory, 0, 4), spawn(&mut sim, tank, 0, 5));
    let mut officer = DutyOfficer::new(0, &sim);
    assert!(officer.export().is_empty(), "nobody on duty: nothing to keep");
    officer.set(a, Some(Duty::Economy));
    officer.set(b, Some(Duty::Defence));
    for (id, duty) in [(lost, Duty::Reclaim), (given, Duty::Repair), (plant, Duty::Repair), (not_a_builder, Duty::Economy)] {
        officer.set(id, Some(duty));
    }
    // (One has worked a while: it has a place to work round. The others' duties have not begun.)
    let place = |x: i64, z: i64| crate::duty::Post { at: FxVec3::from_ints(x, 0, z), settled: true, home: FxVec3::ZERO };
    officer.posts.insert(b, place(700, 520));
    let bytes = officer.export();
    assert_eq!(bytes.len(), 5 + 17 * 6);
    assert_eq!(bytes, officer.clone().export(), "the same bytes every time");
    // The battle goes on: one constructor is lost, another given to an ally; the plant and the tank
    // never could serve (the bytes are the officer's own, but a hand-made file may name them).
    sim.remove_unit(lost);
    sim.transfer_unit(given, 1);
    let mut loaded = DutyOfficer::new(0, &sim);
    assert_eq!(loaded.import(&sim, &bytes), 2);
    assert_eq!(loaded.units().collect::<Vec<_>>(), [(a, Duty::Economy), (b, Duty::Defence)]);
    // (Put back, a duty is a fresh one: the unit is looked at at the next beat.)
    assert!(loaded.fresh.contains(&a) && loaded.fresh.contains(&b));
    // It works on round the same place, not round where it stood as the battle was saved.
    assert_eq!(loaded.posts.iter().map(|(&id, p)| (id, p.at, p.settled)).collect::<Vec<_>>(), [(b, FxVec3::from_ints(700, 0, 520), true)]);
    // A game saved before the places were kept: the duties alone.
    let old: Vec<u8> = [vec![1], bytes[1..5].to_vec(), bytes[5..].chunks(17).flat_map(|e| e[..9].to_vec()).collect()].concat();
    let mut from_old = DutyOfficer::new(0, &sim);
    assert_eq!(from_old.import(&sim, &old), 2);
    assert_eq!(from_old.units().collect::<Vec<_>>(), loaded.units().collect::<Vec<_>>());
    assert!(from_old.posts.is_empty());
    // What makes no sense puts back nothing, and never fails.
    let unknown = [bytes[..5].to_vec(), vec![0; 17]].concat();
    let mut other = DutyOfficer::new(0, &sim);
    for junk in [&[][..], &[SAVED_FORMAT][..], &[7, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &[SAVED_FORMAT, 255, 255, 255, 255][..], &[SAVED_FORMAT, 255, 255, 255, 255, 1, 2, 3][..], &unknown[..]] {
        assert_eq!(other.import(&sim, junk), 0, "{junk:?}");
    }
    assert!(other.is_empty());
    // A duty code of a later game is skipped, the rest read.
    let mut later = bytes.clone();
    later[5 + 8] = 9;
    assert_eq!(other.import(&sim, &later), 1, "the unit with the unknown duty is left under command");
    assert_eq!(other.duty(b), Some(Duty::Defence));
}

/// Plays the officer's orders into the game for `seconds`, collecting what it tells the player.
fn play_officer(officer: &mut DutyOfficer, sim: &mut Sim, told: &mut Vec<DutyEvent>, seconds: u64) {
    for _ in 0..30 * seconds {
        let commands = officer.think(sim);
        sim.step(&commands);
        told.extend(officer.take_events());
    }
}

#[test]
fn a_constructor_with_nothing_to_do_says_why_and_is_told_of_once_after_a_duty_is_given() {
    let mut sim = fixture();
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    officer.set(builder, Some(Duty::Repair));
    assert_eq!(officer.status(builder), None, "before its first beat");
    let mut told = Vec::new();
    play_officer(&mut officer, &mut sim, &mut told, 5);
    assert_eq!(officer.status(builder), Some(DutyStatus::Idle(IdleReason::NothingHurt)));
    assert!(told.is_empty(), "not yet: {told:?}");
    play_officer(&mut officer, &mut sim, &mut told, 25);
    assert_eq!(told, [DutyEvent::Idle { unit: builder, duty: Duty::Repair, why: IdleReason::NothingHurt }]);
    play_officer(&mut officer, &mut sim, &mut told, 60);
    assert_eq!(told.len(), 1, "once");
    // A new duty is a new start (its status is not the old duty's), and told of again in its turn.
    officer.set(builder, Some(Duty::Reclaim));
    assert_eq!(officer.status(builder), None);
    play_officer(&mut officer, &mut sim, &mut told, 40);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(matches!(told[1], DutyEvent::Idle { duty: Duty::Reclaim, .. }));
    // Off duty: nothing is kept of it.
    officer.set(builder, None);
    assert_eq!(officer.status(builder), None);
}

/// TA builds its long-range guns and the Doomsday Machine on hold fire (`NoAutoFire=1`) for the
/// player to set going: the computer player sets its own going, not its bombers.
#[test]
fn the_ai_sets_its_fixed_guns_built_on_hold_fire_going() {
    let mut sim = fixture_edit(|data| {
        let mut tower = data.units[data.unit_id("TANK").unwrap()].clone();
        tower.name = "TOWER".into();
        (tower.can_move, tower.max_velocity, tower.no_auto_fire) = (false, 0.0, true);
        data.units.push(tower);
    });
    let tower = sim.spawn_unit(sim.types.id("TOWER").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    assert_eq!(sim.unit(tower).unwrap().fire_state, 0, "built on hold fire");
    let bomber = sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, FxVec3::from_ints(400, 60, 300), 0, true).unwrap();
    sim.step(&[Command::SetStates { player: 0, units: vec![bomber], fire: Some(0), movement: None }]);
    let ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.arm_defenses(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert!(matches!(&out[..], [ta_ai_api::Command::SetStates { units, fire: Some(2), movement: None, .. }] if units == &[tower]), "the tower set going, not the bomber");
}

/// An advanced constructor on the economy duty beside three extractors of ours, on the only
/// metal there is (no free deposit): the fixture's BOMBER made into the better extractor it
/// builds (three times as rich, 4 × 4 cells against the extractor's 2 × 2). `walled`: factories
/// either side of the first extractor, where the better one would have to stand. The deposits,
/// nearest home first, and the extractors on them.
fn upgrade_scene(walled: bool, can_reclaim: bool) -> (Sim, DutyOfficer, UnitId, Vec<(FxVec3, UnitId)>) {
    upgrade_scene_with(walled, can_reclaim, &[])
}

/// [`upgrade_scene`] with patches of free metal at these cells besides, farther from home than ours.
fn upgrade_scene_with(walled: bool, can_reclaim: bool, free: &[(usize, usize)]) -> (Sim, DutyOfficer, UnitId, Vec<(FxVec3, UnitId)>) {
    let mut sim = fixture_edit(|d| {
        let ext = d.unit_id("EXTRACTOR").unwrap();
        d.units[ext].extracts_metal = 0.004;
        let moho = d.unit_id("BOMBER").unwrap();
        let moho = &mut d.units[moho];
        (moho.can_fly, moho.can_move, moho.max_velocity) = (false, false, 0.0);
        moho.weapons = Default::default();
        moho.extracts_metal = 0.012;
        (moho.footprint_x, moho.footprint_z) = (4, 4);
        let builder = d.unit_id("BUILDER").unwrap();
        let builder = &mut d.units[builder];
        builder.category = "LEVEL2".into();
        builder.can_reclaim = can_reclaim;
        // (It walks to the deposit: the fixture's builder works where it stands.)
        (builder.acceleration, builder.brake_rate, builder.turn_rate) = (1.0, 1.0, 32768.0);
        builder.build_options = vec!["BOMBER".into()];
    });
    // (Three patches of metal on the lattice the deposits are looked for on, 2 × 2 cells each.)
    let width = sim.world.width as usize;
    for (x, z) in [(16, 16), (24, 16), (16, 24)].into_iter().chain(free.iter().copied()) {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            std::sync::Arc::make_mut(&mut sim.world.metal)[(z + dz) * width + x + dx] = 200;
        }
    }
    if walled {
        let factory = sim.types.id("FACTORY").unwrap();
        for anchor in [(15, 17), (19, 17)] {
            sim.spawn_unit(factory, 0, sim.world.anchor_to_pos(anchor, (2, 2)), 0, true).unwrap();
        }
    }
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut officer = DutyOfficer::new(0, &sim);
    officer.ai.base = FxVec3::from_ints(300, 0, 300);
    let mut deposits: Vec<FxVec3> = officer.ai.deposits.iter().map(|d| d.pos).collect();
    assert_eq!(deposits.len(), 3 + free.len(), "a deposit on each patch");
    deposits.sort_by_key(|p| (dist(*p, sim.world.anchor_to_pos((17, 17), (2, 2))), p.x.0, p.z.0));
    deposits.truncate(3);
    let ext = sim.types.id("EXTRACTOR").unwrap();
    let ours = deposits.into_iter().map(|p| (p, sim.spawn_unit(ext, 0, p, 0, true).unwrap())).collect();
    officer.set(builder, Some(Duty::Economy));
    (sim, officer, builder, ours)
}

/// Plays the officer with the metal income it sees held at `income` a second, collecting its
/// orders and what it tells the player.
fn play_paid(officer: &mut DutyOfficer, sim: &mut Sim, income: i64, seconds: u64, told: &mut Vec<DutyEvent>, ordered: &mut Vec<Command>) {
    for _ in 0..30 * seconds {
        sim.players[0].economy.metal_income = fx(income);
        let commands = officer.think(sim);
        ordered.extend(commands.iter().cloned());
        sim.step(&commands);
        told.extend(officer.take_events());
    }
}

/// The extractors an officer's events tell of replacing, with the type each is replaced with.
fn replacing(told: &[DutyEvent]) -> Vec<(UnitId, usize, usize, FxVec3)> {
    told.iter().filter_map(|e| if let DutyEvent::Upgrade { unit, from, to, at } = *e { Some((unit, from, to, at)) } else { None }).collect()
}

/// An advanced constructor on the economy duty with no free metal in reach puts its better
/// extractor in place of ours once the income can pay (a player asked for the base's mines to be
/// brought up to date by the new constructors): before, it stays its hand and says what it waits
/// for; then it reclaims the old one, never blows it up, builds the better one on its deposit,
/// and the player is told of each, once.
#[test]
fn an_advanced_constructor_on_the_economy_duty_replaces_small_extractors_once_the_income_can_pay() {
    let (mut sim, mut officer, builder, ours) = upgrade_scene(false, true);
    let (ext, moho) = (sim.types.id("EXTRACTOR").unwrap(), sim.types.id("BOMBER").unwrap());
    let (mut told, mut ordered) = (Vec::new(), Vec::new());
    play_paid(&mut officer, &mut sim, 6, 10, &mut told, &mut ordered);
    assert!(replacing(&told).is_empty() && ordered.is_empty(), "nothing on a small income: {told:?} {ordered:?}");
    assert_eq!(officer.status(builder), Some(DutyStatus::Idle(IdleReason::WaitingForIncome(crate::economy::UPGRADE_INCOME))));
    play_paid(&mut officer, &mut sim, 20, 90, &mut told, &mut ordered);
    let told = replacing(&told);
    println!("told: {told:?}");
    assert!(!told.is_empty(), "replaced once the income can pay: {ordered:?}");
    assert!(told.iter().all(|&(unit, from, to, _)| unit == builder && from == ext && to == moho), "{told:?}");
    let places: Vec<FxVec3> = told.iter().map(|t| t.3).collect();
    assert!(places.iter().enumerate().all(|(k, p)| !places[..k].contains(p)), "each told of once: {places:?}");
    assert_eq!(places[0], ours[0].0, "the nearest home first");
    let (first, old) = ours[0];
    assert!(ordered.iter().any(|c| matches!(c, Command::Order { order: Order::ReclaimUnit(id), .. } if *id == old)), "reclaimed: {ordered:?}");
    assert!(!ordered.iter().any(|c| matches!(c, Command::SelfDestruct { .. })), "never blown up");
    assert!(sim.unit(old).is_none_or(|u| u.dead), "the old one gone");
    let better = sim.units().filter(|u| u.type_id == moho && !u.dead && u.owner == 0).map(|u| u.pos).collect::<Vec<_>>();
    assert!(better.iter().any(|p| p.within_xz(first, fx(48))), "the better one on its deposit: {better:?}");
}

/// The economy duty never takes an extractor of ours down where its better one would not stand
/// once it is gone (a larger footprint hemmed in by other buildings): the deposit would be left
/// bare. The others are replaced as ever. (A constructor that cannot reclaim replaces nothing:
/// the player's extractors are never blown up for it.)
#[test]
fn the_economy_duty_takes_down_no_extractor_its_better_one_could_not_replace() {
    let (mut sim, mut officer, _, ours) = upgrade_scene(true, true);
    let (mut told, mut ordered) = (Vec::new(), Vec::new());
    play_paid(&mut officer, &mut sim, 20, 120, &mut told, &mut ordered);
    let told = replacing(&told);
    let (walled, old) = ours[0];
    assert!(!told.iter().any(|t| t.3 == walled), "not the walled one: {told:?}");
    assert!(!ordered.iter().any(|c| matches!(c, Command::Order { order: Order::ReclaimUnit(id), .. } if *id == old)));
    assert!(sim.unit(old).is_some_and(|u| !u.dead), "still standing");
    assert!(told.iter().any(|t| t.3 == ours[1].0 || t.3 == ours[2].0), "the others replaced: {told:?}");

    let (mut sim, mut officer, builder, ours) = upgrade_scene(false, false);
    let (mut told, mut ordered) = (Vec::new(), Vec::new());
    play_paid(&mut officer, &mut sim, 20, 30, &mut told, &mut ordered);
    assert!(replacing(&told).is_empty() && ordered.is_empty(), "a constructor that cannot reclaim: {told:?} {ordered:?}");
    assert!(ours.iter().all(|&(_, id)| sim.unit(id).is_some_and(|u| !u.dead)));
    assert_eq!(officer.status(builder), Some(DutyStatus::Idle(IdleReason::NoDeposits)));
}

/// Free metal at the far edge of its reach does not take an advanced constructor from the extractors
/// of ours at hand (a player's: three solar collectors moved the middle of the base by 80 px, a
/// deposit 2,200 px off came into reach with it, and every advanced constructor left for that one or
/// went home, the metal store full). Free metal at hand still comes first, and that far off is mined
/// by one with nothing to upgrade. With no free metal at all, one with nothing to do while two are
/// being upgraded is not told that the economy has all it needs.
#[test]
fn extractors_at_hand_are_upgraded_before_free_metal_far_off_is_mined() {
    for (free, upgrade) in [((60, 60), true), ((28, 28), false)] {
        let (mut sim, mut officer, builder, ours) = upgrade_scene_with(false, true, &[free]);
        sim.reveal_map_for(0);
        let moho = sim.types.id("BOMBER").unwrap();
        let others: Vec<UnitId> = [(300, 340), (340, 300)].iter().map(|&(x, z)| sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(x, 0, z), 0, true).unwrap()).collect();
        let (mut told, mut ordered) = (Vec::new(), Vec::new());
        play_paid(&mut officer, &mut sim, 20, 3, &mut told, &mut ordered);
        let first = ordered.iter().find_map(|c| match c {
            Command::Order { units, order: Order::Build { type_id, pos }, .. } if units == &[builder] && *type_id == moho => Some(*pos),
            Command::Order { units, order: Order::ReclaimUnit(old), .. } if units == &[builder] => ours.iter().find(|o| o.1 == *old).map(|o| o.0),
            _ => None,
        });
        let at = if upgrade { ours[0].0 } else { FxVec3::from_ints(464, 60, 464) };
        assert_eq!(first, Some(at), "free metal at {free:?}: {ordered:?}");
        if !upgrade {
            continue;
        }
        // Two more on the duty: one at the next extractor, the other off to the free metal.
        for &b in &others {
            officer.set(b, Some(Duty::Economy));
        }
        play_paid(&mut officer, &mut sim, 20, 2, &mut told, &mut ordered);
        assert_eq!(replacing(&told).len(), 2, "two at a time: {ordered:?}");
        assert!(others.iter().all(|&b| officer.status(b) == Some(DutyStatus::Working)), "{ordered:?}");
    }
    let (mut sim, mut officer, _, _) = upgrade_scene_with(false, true, &[]);
    sim.reveal_map_for(0);
    let others: Vec<UnitId> = [(300, 340), (340, 300)].iter().map(|&(x, z)| sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(x, 0, z), 0, true).unwrap()).collect();
    for &b in &others {
        officer.set(b, Some(Duty::Economy));
    }
    let (mut told, mut ordered) = (Vec::new(), Vec::new());
    play_paid(&mut officer, &mut sim, 20, 5, &mut told, &mut ordered);
    assert_eq!(replacing(&told).len(), 2, "two at a time: {ordered:?}");
    let idle: Vec<_> = others.iter().filter_map(|&b| if let Some(DutyStatus::Idle(why)) = officer.status(b) { Some(why) } else { None }).collect();
    assert_eq!(idle, [IdleReason::NoDeposits], "an extractor still waits to be upgraded");
}

/// A constructor on duty works round the place it was put on it, wherever on the map that is: where it
/// stands once it is through with the orders it had, or where a transport sets it down; the middle of
/// the economy there, once there are a few buildings. It is kept as the duty changes, and forgotten
/// when the player takes the unit back.
#[test]
fn a_duty_begins_where_the_unit_is_through_with_its_orders() {
    let (mut sim, mut officer, builder, _) = upgrade_scene(false, true);
    let to = FxVec3::from_ints(700, 0, 640);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Move(to), queue: false }]);
    let think = |officer: &mut DutyOfficer, sim: &mut Sim, seconds: u64| {
        for _ in 0..30 * seconds {
            let commands = officer.think(sim);
            sim.step(&commands);
        }
    };
    think(&mut officer, &mut sim, 1);
    let on_the_way = officer.posts[&builder].at;
    assert!(!on_the_way.within_xz(to, fx(200)), "still on its way");
    for _ in 0..60 {
        if sim.unit(builder).unwrap().orders.is_empty() {
            break;
        }
        think(&mut officer, &mut sim, 1);
    }
    let at = officer.posts[&builder].at;
    assert!(at.within_xz(to, fx(64)), "where the move took it: {at:?}");
    assert_eq!(officer.posts[&builder].home, at, "three economy buildings are no base");
    officer.set(builder, Some(Duty::Reclaim));
    think(&mut officer, &mut sim, 5);
    assert_eq!(officer.posts[&builder].at, at, "another duty, the same place");
    // A fourth: the middle of them all, at the next look (every minute).
    let plant = sim.types.id("FACTORY").unwrap();
    sim.spawn_unit(plant, 0, FxVec3::from_ints(720, 0, 720), 0, true).unwrap();
    think(&mut officer, &mut sim, 61);
    let home = officer.posts[&builder].home;
    let mid = sim.units().filter(|u| u.id != builder).fold(FxVec3::ZERO, |a, u| a + u.pos);
    assert_eq!((home.x, home.z), (mid.x / 4, mid.z / 4), "the middle of the four");
    officer.set(builder, None);
    assert!(officer.posts.is_empty());
}

/// What is left of a beaten enemy is found and destroyed: with nothing of it known and its start
/// empty, idle attackers go round the deposits and the parts of the map out of their sight, and the
/// army goes for what they find. (It stood in the empty start to the end of a battle that goes on
/// without Commanders, sent there again every ten seconds.)
#[test]
fn what_is_left_of_a_beaten_enemy_is_searched_for() {
    for difficulty in [Difficulty::Hard, Difficulty::Easy] {
        let mut sim = fixture_map(2, 128, |d| {
            let tank = d.unit_id("TANK").unwrap();
            (d.units[tank].acceleration, d.units[tank].brake_rate, d.units[tank].turn_rate) = (1.0, 1.0, 32768.0);
        });
        sim.start_spots = vec![FxVec3::from_ints(300, 0, 300), FxVec3::from_ints(1700, 0, 1700)];
        (sim.players[0].start, sim.players[1].start) = (sim.start_spots[0], sim.start_spots[1]);
        // (Metal in every corner, and the last extractor of theirs in the far one.)
        let width = sim.world.width as usize;
        for (x, z) in [(16, 108), (108, 16), (60, 60), (108, 60)] {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                std::sync::Arc::make_mut(&mut sim.world.metal)[(z + dz) * width + x + dx] = 200;
            }
        }
        let spawn = |sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64| sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap();
        let tanks: Vec<UnitId> = (0..20).map(|k| spawn(&mut sim, "TANK", 0, 1600 + 40 * (k % 5), 1620 + 40 * (k / 5))).collect();
        spawn(&mut sim, "EXTRACTOR", 0, 300, 300);
        let last = spawn(&mut sim, "EXTRACTOR", 1, 272, 1744);
        sim.tick = 12 * MINUTE;
        let mut ai = SkirmishAi::new(0, &sim, difficulty);
        ai.enemy_base_seen = vec![true; ai.enemy_bases.len()];
        ai.attacking = tanks.clone();
        let (mut again, mut found) = (0, None);
        for _ in 0..5 * MINUTE {
            let commands = ai.think(&sim);
            again += commands.iter().filter(|c| matches!(c, Command::Order { order: Order::Fight(p), .. } if p.within_xz(FxVec3::from_ints(1700, 0, 1700), fx(100)))).count();
            sim.step(&commands);
            if sim.unit(last).is_none_or(|u| u.dead) {
                found = Some(sim.tick - 12 * MINUTE);
                break;
            }
        }
        assert!(found.is_some(), "{difficulty:?}: the last extractor stands, {} units still search", tanks.iter().filter(|&&t| sim.unit(t).is_some_and(|u| !u.orders.is_empty())).count());
        assert!(again <= 1, "{difficulty:?}: sent to the empty start {again} times");
    }
}

/// Rounds of a search go over all there is before they come to a place again, whoever goes on them.
#[test]
fn a_search_goes_over_all_the_map_before_it_begins_again() {
    let mut sim = fixture_sized(128, &[(300, 300), (1700, 1700)]);
    let plane = sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let sim = w(&sim);
    let s = ai.survey(&sim);
    let u = sim.unit(plane).unwrap();
    let mut seen: Vec<FxVec3> = Vec::new();
    loop {
        let round = ai.search_rounds(&sim, &s, &[u]).remove(0);
        if round.is_empty() {
            break;
        }
        assert!(round.iter().all(|p| !seen.iter().any(|q| q.within_xz(*p, fx(300)))), "{round:?} after {seen:?}");
        seen.extend(round);
        assert!(seen.len() <= 36);
    }
    for corner in [(100, 1900), (1900, 100), (1900, 1900)] {
        assert!(seen.iter().any(|p| p.within_xz(FxVec3::from_ints(corner.0, 0, corner.1), fx(400))), "{corner:?} not searched: {seen:?}");
    }
    assert!(!ai.search_rounds(&sim, &s, &[u])[0].is_empty(), "and begins again");
}

/// A tower only just laid guards nothing: an attack fell back from the frames of two. Seen
/// unfinished and not seen since for a while, it is taken for finished.
#[test]
fn a_tower_only_just_laid_guards_nothing() {
    let mut sim = fixture_edit(|d| {
        let tower = d.unit_id("EXTRACTOR").unwrap();
        d.units[tower].extracts_metal = 0.0;
        d.units[tower].weapons[0] = Some("GUN".into());
    });
    let tower = sim.types.id("EXTRACTOR").unwrap();
    let at = FxVec3::from_ints(600, 60, 600);
    let frame = sim.spawn_unit(tower, 1, at, 0, false).unwrap();
    let watcher = sim.spawn_unit(sim.types.id("TANK").unwrap(), 0, FxVec3::from_ints(560, 60, 600), 0, true).unwrap();
    sim.vision.set_all(0, ta_sim::vision::LOS);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert_eq!(ai.info[tower].role, Role::Defense);
    let look = |sim: &mut Sim, ai: &mut SkirmishAi, now: u64| {
        sim.tick = now;
        let sim = w(sim);
        let s = ai.survey(&sim);
        ai.remember(&sim, &s);
        (ai.opposition(&s, at), ai.defence_at(at))
    };
    assert_eq!(look(&mut sim, &mut ai, 5 * MINUTE), (0, 0), "a frame");
    // Out of sight: a frame a moment ago, finished by now two minutes later.
    sim.remove_unit(watcher);
    sim.vision.rebuild(&[]);
    assert_eq!(look(&mut sim, &mut ai, 5 * MINUTE + 30 * SECOND), (0, 0));
    let (facing, guard) = look(&mut sim, &mut ai, 8 * MINUTE);
    assert!(facing == 100 && guard >= 100, "{facing} {guard}");
    // And finished before our eyes.
    sim.vision.set_all(0, ta_sim::vision::LOS);
    assert_eq!(look(&mut sim, &mut ai, 9 * MINUTE).0, 0, "still a frame, as we see");
    sim.remove_unit(frame);
    sim.spawn_unit(tower, 1, at, 0, true).unwrap();
    assert_eq!(look(&mut sim, &mut ai, 9 * MINUTE + SECOND).0, 100);
}

/// Five extractors whose upkeep is all a raid left of the power: with the store empty and metal to
/// build with, only those stay on that half the income pays for; all are on again with the power back.
/// (Their upkeep is paid before a builder draws anything: no power plant went up any more.)
#[test]
fn extractors_do_not_eat_the_power_a_new_plant_needs() {
    let mut sim = fixture_edit(|d| {
        let ext = d.unit_id("EXTRACTOR").unwrap();
        (d.units[ext].energy_use, d.units[ext].on_offable, d.units[ext].extracts_metal) = (3.0, true, 0.004);
    });
    let ext = sim.types.id("EXTRACTOR").unwrap();
    let mines: Vec<UnitId> = (0..5).map(|k| sim.spawn_unit(ext, 0, FxVec3::from_ints(200 + 64 * k, 60, 200), 0, true).unwrap()).collect();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    // (Three energy a tick each, as the fixture's figures are read: 90 a second.)
    let upkeep = (sim.types.get(ext).energy_use * 30).to_int();
    assert!(upkeep > 0);
    let play = |sim: &mut Sim, ai: &mut SkirmishAi, energy: i64, income: i64, avg: Fx| {
        let mut s = ai.survey(&w(sim));
        (s.now, s.energy, s.e_inc, s.e_wanted, s.e_cap) = (0, fx(energy), fx(income), fx(5 * upkeep + 500), fx(1000));
        (ai.energy_avg, ai.metal_avg) = (avg, Fx::HALF);
        let mut out = Vec::new();
        ai.run_extractors(&w(sim), &s, &mut out);
        drop(s);
        sim.step(&sim_cmds(&out));
        mines.iter().filter(|&&m| sim.unit(m).unwrap().activated).count()
    };
    assert_eq!(play(&mut sim, &mut ai, 0, 5 * upkeep, Fx::ZERO), 2, "half the income pays for two");
    assert_eq!(play(&mut sim, &mut ai, 0, 5 * upkeep, Fx::ZERO), 2, "and no order is given twice");
    assert_eq!(play(&mut sim, &mut ai, 900, 5 * upkeep, Fx::HALF), 5, "the store fills: all of them");
}

/// A builder that does not come back from a site leaves word of it: the deposit it was sent to is kept
/// clear of for a while, longer each time, and no other building of the kind goes up at that place.
/// (Constructor after constructor was sent to the same deposit under the enemy's guns.)
#[test]
fn where_a_builder_was_lost_no_other_is_sent() {
    let mut sim = fixture_edit(|d| {
        let ext = d.unit_id("EXTRACTOR").unwrap();
        d.units[ext].extracts_metal = 0.004;
        let builder = d.unit_id("BUILDER").unwrap();
        d.units[builder].build_options = vec!["EXTRACTOR".into(), "FACTORY".into()];
    });
    let width = sim.world.width as usize;
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        std::sync::Arc::make_mut(&mut sim.world.metal)[(40 + dz) * width + 40 + dx] = 200;
    }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let at = ai.deposits[0].pos;
    for (what, site) in [("EXTRACTOR", at), ("FACTORY", FxVec3::from_ints(352, 60, 704))] {
        let type_id = sim.types.id(what).unwrap();
        let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id, pos: site }, queue: false }]);
        ai.remember(&w(&sim), &ai.survey(&w(&sim)));
        assert!(ai.deposits[0].losses == u32::from(what == "FACTORY") && ai.failed.is_empty(), "nothing lost yet");
        sim.remove_unit(builder);
        ai.remember(&w(&sim), &ai.survey(&w(&sim)));
        if what == "EXTRACTOR" {
            assert!(ai.deposits[0].losses == 1 && ai.deposits[0].avoid_until > sim.tick, "the deposit is kept clear of");
        } else {
            assert!(matches!(&ai.failed[..], [(t, p, _)] if *t == type_id && p.within_xz(site, fx(32))), "{:?}", ai.failed);
        }
    }
    // One that is through with its work, or was given other orders, leaves nothing.
    ai.remember(&w(&sim), &ai.survey(&w(&sim)));
    assert!(ai.deposits[0].losses == 1 && ai.failed.len() == 1);
}

/// With little power in store a factory begins nothing that would take all the power made for minutes
/// on end (Supreme Commander's third tier: 105,000 energy); what the income pays for it goes on with.
#[test]
fn a_factory_begins_nothing_the_power_cannot_pay_for() {
    for (income, wanted) in [(100, false), (2000, true)] {
        let mut sim = fixture_edit(|d| {
            let tank = d.unit_id("TANK").unwrap();
            d.units[tank].build_cost_energy = 100_000.0;
            let factory = d.unit_id("FACTORY").unwrap();
            d.units[factory].build_options = vec!["TANK".into()];
        });
        let factory = sim.spawn_unit(sim.types.id("FACTORY").unwrap(), 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        (ai.energy_avg, ai.metal_avg) = (Fx::from_ratio(1, 5), Fx::HALF);
        let mut out = Vec::new();
        {
            let sim = w(&sim);
            let mut s = ai.survey(&sim);
            (s.now, s.minutes, s.e_inc, s.metal) = (10 * MINUTE, 10, fx(income), fx(900));
            ai.run_factories(&sim, &s, &mut out);
        }
        let made = out.iter().any(|c| matches!(c, ta_ai_api::Command::Produce { factory: f, .. } if *f == factory));
        assert_eq!(made, wanted, "at {income} a second: {out:?}");
    }
}

/// A mod's builder that reaches "from anywhere" and a gun that does, by numbers of any size, cost no
/// more than ones that reach across the map: the searches over all they reach, most of it off the map,
/// froze every battle with a computer player in it.
#[test]
fn a_reach_past_the_map_looks_no_farther_than_the_map() {
    const ANY: f64 = 2_147_483_648.0;
    let mut sim = fixture_edit(|d| {
        let (builder, gun) = (d.unit_id("BUILDER").unwrap(), d.weapon_id("GUN").unwrap());
        d.units[builder].build_distance = ANY;
        d.weapons[gun].range = ANY;
    });
    sim.los_enabled = false;
    let spawn = |sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64| sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap();
    let builder = spawn(&mut sim, "BUILDER", 0, 300, 300);
    let gunner = spawn(&mut sim, "TANK", 0, 200, 300);
    let target = spawn(&mut sim, "TANK", 1, 900, 900);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let factory = sim.types.id("FACTORY").unwrap();
    let mut out = Vec::new();
    {
        let sim = w(&sim);
        let b = sim.unit(builder).unwrap();
        let slack = SkirmishAi::build_slack(&sim, b, factory);
        assert_eq!(slack, 64 + 2, "the map's length, and round the building");
        assert!(ai.builder_reaches(&sim, b, FxVec3::from_ints(1000, 0, 20), factory));
        let spec = ai.info[b.type_id].spec.unwrap();
        for (at, near) in [((300, 300), 3), ((0, 0), 5), ((1020, 700), 9)] {
            let at = FxVec3::from_ints(at.0, 0, at.1);
            let a = World::pos_to_anchor(at, spec.footprint);
            let mut all: Vec<_> = (-near..=near).flat_map(|dz| (-near..=near).map(move |dx| (a.0 + dx, a.1 + dz))).map(|c| sim.world.component(&spec, c)).filter(|&c| c != 0).collect();
            all.sort_unstable();
            all.dedup();
            assert_eq!(map::regions_near(&sim.world, &spec, at, near), all, "as before within {near} cells of {at:?}");
            assert_eq!(map::regions_near(&sim.world, &spec, at, i32::MAX), map::regions_near(&sim.world, &spec, at, 64));
        }
        ai.focus_fire(&sim, &ai.survey(&sim), &mut out);
    }
    assert!(matches!(&out[..], [ta_ai_api::Command::Order { units, order: Order::Attack(Target::Unit(t)), .. }, ..] if units == &[gunner] && *t == target), "the only target, across the map: {out:?}");
}

/// Points: what each player owns at its cost, a building going up by the share built, no Commander.
/// (A silo just laid counted as much as one standing.)
#[test]
fn what_is_unfinished_counts_by_the_share_built() {
    let mut sim = fixture();
    let spawn = |sim: &mut Sim, name: &str, x: i64, done: bool| sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::from_ints(x, 60, 300), 0, done).unwrap();
    spawn(&mut sim, "COMMANDER", 200, true);
    let builder = spawn(&mut sim, "BUILDER", 300, true);
    assert_eq!(crate::soak::worth(&sim, 0), 100, "the builder alone");
    let at = FxVec3::from_ints(400, 60, 300);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: sim.types.id("FACTORY").unwrap(), pos: at }, queue: false }]);
    let mut seen = Vec::new();
    for _ in 0..600 {
        sim.step(&[]);
        if let Some(frame) = sim.units().find(|u| sim.unit_type(u).name == "FACTORY") {
            let done = frame.build_progress;
            assert_eq!(crate::soak::worth(&sim, 0), 100 + (fx(100) * done).to_int(), "at {done:?}");
            seen.push(done);
        }
    }
    assert!(seen.first().is_some_and(|&p| p < Fx::HALF) && seen.last() == Some(&Fx::ONE), "laid, built and finished: {:?} to {:?}", seen.first(), seen.last());
    assert_eq!(crate::soak::worth(&sim, 0), 200);
    assert_eq!(crate::soak::worth(&sim, 1), 0);
}

/// A map 128 cells square whose builders can put up a radar tower (seeing 2,000 px), and
/// nothing else: ours at (400, 400), the enemy at (1600, 1600). (Its own unit files: a type added
/// to the data once read is on no builder's menu.)
fn radar_fixture() -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-ai-radar-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    for (name, keys) in [("BUILDER", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2;"), ("RADAR", "RadarDistance=2000; FootprintX=2; FootprintZ=2; BuildTime=100;")] {
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; MaxDamage=1000; SightDistance=100; BuildCostMetal=100; {keys} }}")).unwrap();
    }
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    let builder = data.unit_id("BUILDER").unwrap();
    data.units[builder].build_options = vec!["RADAR".into()];
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let cells = 128u32;
    let n = (cells * cells) as usize;
    let map = TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    sim.start_spots = vec![FxVec3::from_ints(400, 0, 400), FxVec3::from_ints(1600, 0, 1600)];
    sim.players[0].start = sim.start_spots[0];
    sim.players[1].start = sim.start_spots[1];
    sim
}

/// Radar towers go up one at a time, and a second one (from ten minutes) apart from the first.
/// Two went up side by side (a hard computer player's, in a skirmish): each think counted only
/// the towers standing or begun, so a second builder was sent to one while the first was still
/// on its way to its own; and the second tower was put in front of the base, where the first is.
#[test]
fn radar_towers_go_up_one_at_a_time_and_apart() {
    let mut sim = radar_fixture();
    let (builder, radar) = (sim.types.id("BUILDER").unwrap(), sim.types.id("RADAR").unwrap());
    let a = sim.spawn_unit(builder, 0, FxVec3::from_ints(380, 60, 400), 0, true).unwrap();
    let b = sim.spawn_unit(builder, 0, FxVec3::from_ints(420, 60, 400), 0, true).unwrap();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert!(ai.info[radar].radar_tower && ai.info[radar].role == Role::Other, "a radar tower");
    let opts = vec![radar];
    let mut s = ai.survey(&w(&sim));
    s.minutes = 3;
    let (mut plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let Some(Task::Build(t, first)) = ai.radar_task(&w(&sim), &s, w(&sim).unit(a).unwrap(), &opts, &plan) else { panic!("a radar tower at three minutes") };
    assert_eq!(t, radar);
    let mut out = Vec::new();
    ai.give_task(&w(&sim), &s, w(&sim).unit(a).unwrap(), Task::Build(t, first), false, &mut plan, &mut out);
    assert!(ai.radar_task(&w(&sim), &s, w(&sim).unit(b).unwrap(), &opts, &plan).is_none(), "one ordered: no other in the same think");
    // The next think: the first builder on its way, its tower not begun.
    sim.step(&sim_cmds(&out));
    assert!(sim.unit(a).unwrap().orders.iter().any(|o| matches!(o, Order::Build { .. })), "the first builder sent");
    assert!(!sim.units().any(|u| u.type_id == radar), "not begun");
    let mut s = ai.survey(&w(&sim));
    s.minutes = 3;
    let (plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    assert!(ai.radar_task(&w(&sim), &s, w(&sim).unit(b).unwrap(), &opts, &plan).is_none(), "one on its way: no other");

    // One standing: no other before ten minutes; at ten a second, well away from it.
    let mut sim = radar_fixture();
    let standing = sim.spawn_unit(radar, 0, FxVec3::from_ints(560, 60, 560), 0, true).unwrap();
    let c = sim.spawn_unit(builder, 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    sim.step(&[]);
    let first = sim.unit(standing).unwrap().pos;
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut s = ai.survey(&w(&sim));
    assert_eq!(s.radars, [first], "the one standing counted");
    s.minutes = 9;
    let plan = Plan::default();
    assert!(ai.radar_task(&w(&sim), &s, w(&sim).unit(c).unwrap(), &opts, &plan).is_none(), "one is enough before ten minutes");
    s.minutes = 10;
    let Some(Task::Build(_, second)) = ai.radar_task(&w(&sim), &s, w(&sim).unit(c).unwrap(), &opts, &plan) else { panic!("a second at ten minutes") };
    let apart = crate::economy::radar_spacing(2000);
    assert_eq!(apart, 500);
    assert!(!second.within_xz(first, fx(apart)), "apart from the first: {second:?} and {first:?}");
}
