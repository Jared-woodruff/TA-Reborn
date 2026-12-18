//! Small asset-free matches for AI decisions that depend on building classification.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{PlayerSetup, UnitTypes};
use rustc_hash::FxHashSet;

use super::*;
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
    ai.run_air(&sim, &ai.survey(&sim), &mut Vec::new());
    assert!(ai.air_strike.is_none());
    assert_eq!(ai.air_ledger.1, 700, "a plane captured away is no longer an asset of the strike");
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
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } } [BOMB] { dropped=1; commandfire=1; range=150; reloadtime=1; weaponvelocity=100; [DAMAGE] { default=10; } }").unwrap();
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
    ai.remember(&sim, &ai.survey(&sim));
    let mut out = Vec::new();
    ai.run_silos(&sim, &ai.survey(&sim), &mut out);
    assert!(matches!(out.as_slice(), [Command::Order { order: Order::ManualFire(Target::Ground(p)), .. }]
        if p.within_xz(sim.unit(close).unwrap().pos, fx(32))), "prefer a reachable target over a richer distant cluster: {out:?}");
    sim.remove_unit(close);
    sim.step(&[]);
    ai.remember(&sim, &ai.survey(&sim));
    out.clear();
    ai.run_silos(&sim, &ai.survey(&sim), &mut out);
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
    ai.remember(&sim, &ai.survey(&sim));
    let mut out = Vec::new();
    ai.run_silos(&sim, &ai.survey(&sim), &mut out);
    assert!(out.is_empty(), "one missile must not be wasted on known mobile anti-nuke cover: {out:?}");
    // A moving defence cannot be tracked through the fog using its live position.
    sim.los_enabled = true;
    sim.vision.rebuild(&[]);
    ai.remember(&sim, &ai.survey(&sim));
    ai.run_silos(&sim, &ai.survey(&sim), &mut out);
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
        ai.remember(&sim, &ai.survey(&sim));
        let mut out = Vec::new();
        ai.run_silos(&sim, &ai.survey(&sim), &mut out);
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
    ai.remember(&sim, &ai.survey(&sim));
    assert!(!ai.island && ai.crosses[tank]);
    assert!(ai.factory_reaches(&sim, factory));
    sim.players[1].defeated = true;
    ai.forget_defeated(&sim);
    assert_eq!(ai.enemy_bases, [players[2].start]);
    assert!(ai.island && !ai.crosses[tank], "the remaining enemy needs a sea or air crossing");
    assert!(!ai.factory_reaches(&sim, factory), "the old land-factory reach cache must not survive");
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
    let survey = ai.survey(&sim);
    assert!(survey.commander.is_some(), "the commander can build the yard");
    assert_eq!(survey.minutes, 1);
    let yard = sim.types.id("FACTORY").unwrap();
    assert_eq!(ai.info[yard].role, Role::Factory);
    assert_eq!(ai.info[yard].kind, Locomotion::Naval);
    ai.plan_navy(&sim, &survey);
    let naval = ai.naval.as_ref().expect("a shipyard fits along the coast");
    let short = sim.types.id("TANK").unwrap();
    let long = sim.types.id("BOMBER").unwrap();
    assert_eq!(ai.info[short].spec, ai.info[long].spec, "both ships use the same sea");
    let spec = ai.info[long].spec.unwrap();
    assert!(!map::can_reach(&sim.world, &spec, naval.site, players[1].start, (ai.info[short].range / 20) as i32));
    assert!(map::can_reach(&sim.world, &spec, naval.site, players[1].start, 30));
    assert!(naval.reaches, "the long-range ship can bombard the inland base");

    sim.set_mutators(ta_sim::Mutators { no_experimentals: true, ..Default::default() });
    assert!(sim.is_allowed(yard) && sim.is_allowed(short) && !sim.is_allowed(long));
    ai.replan(&sim);
    assert!(!ai.naval.as_ref().unwrap().reaches, "a restricted ship cannot justify a coastal attack");
    sim.allowed = None;
    sim.set_mutators(Default::default());
    ai.replan(&sim);
    assert!(ai.naval.as_ref().unwrap().reaches, "the same coast is reachable with the long-range ship allowed");

    ai.enemy_bases = vec![FxVec3::from_ints(1000, 60, 900)];
    ai.replan(&sim);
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
    ai.run_factories(&sim, &ai.survey(&sim), &mut commands);
    assert!(commands.iter().any(|command| matches!(command, Command::Produce { factory: id, type_id, count, .. }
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
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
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
    let tiers = ["FACT1", "FACT2", "FACT3", "BUILD2", "TANK"].map(|n| ai.factory_tier(&sim, id(&sim, n)));
    assert_eq!(tiers, [1, 2, 3, 0, 0], "a factory's tier is the highest tech of the constructors it makes");
    sim.spawn_unit(id(&sim, "FACT2"), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let first = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let second = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 360), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    assert_eq!(s.factory_tier, 2);
    let (mut plan, _) = ai.start_builders(&sim, &s, &mut Vec::new());
    let fact3 = id(&sim, "FACT3");
    let task = ai.builder_task(&sim, &s, sim.unit(first).unwrap(), &mut plan);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == fact3), "the next tier's factory: {task:?}");
    assert_eq!(plan.tier, 3);
    let task = ai.builder_task(&sim, &s, sim.unit(second).unwrap(), &mut plan);
    assert!(!matches!(task, Some(Task::Build(t, _)) if t == fact3), "one at a time: {task:?}");
    // Its factory up (a frame is enough), no second.
    sim.spawn_unit(fact3, 0, FxVec3::from_ints(300, 0, 500), 0, false).unwrap();
    let s = ai.survey(&sim);
    assert_eq!(s.factory_tier, 3);
    let (mut plan, _) = ai.start_builders(&sim, &s, &mut Vec::new());
    let task = ai.builder_task(&sim, &s, sim.unit(first).unwrap(), &mut plan);
    assert!(!matches!(task, Some(Task::Build(t, _)) if t == fact3), "one of each tier: {task:?}");
    // Two tiers only, as TA's: the top tier's constructor finds no tier past its own to put up a
    // factory for. (Another of its own tier as the economy grows is no climb:
    // `growth_factory_task`.)
    let mut sim = tier_fixture(2, 0);
    sim.spawn_unit(id(&sim, "FACT2"), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let builder = sim.spawn_unit(id(&sim, "BUILD2"), 0, FxVec3::from_ints(420, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    let (mut plan, _) = ai.start_builders(&sim, &s, &mut Vec::new());
    let b = sim.unit(builder).unwrap();
    let opts = sim.unit_type(b).ai_build_options.clone();
    assert!(ai.next_tier_task(&sim, &s, b, &opts, 2, &plan).is_none());
    let task = ai.builder_task(&sim, &s, b, &mut plan);
    assert_eq!(plan.tier, 0, "{task:?}");
    assert!(!matches!(task, Some(Task::Build(t, _)) if ai.info[t].role == Role::Factory && ai.factory_tier(&sim, t) > 2), "{task:?}");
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
        let s = ai.survey(sim);
        let (mut plan, _) = ai.start_builders(sim, &s, &mut Vec::new());
        ai.builder_task(sim, &s, sim.unit(builder).unwrap(), &mut plan)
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
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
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
        assert_eq!(info::tech_level(sim.types.get(sim.types.id("TANK").unwrap())), expected, "{category}");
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
    ai.remember(&sim, &ai.survey(&sim));
    assert_eq!(ai.pick_air_target(&sim), Some(factory));
    sim.vision.rebuild(&[]);
    sim.tick = 20 * SECOND;
    assert_eq!(sim.seen_by(sim.unit(factory).unwrap(), 0), Seen::Hidden);
    let survey = ai.survey(&sim);
    ai.remember(&sim, &survey);
    assert_eq!(ai.pick_air_target(&sim), Some(factory));
    let mut commands = Vec::new();
    ai.run_air(&sim, &survey, &mut commands);
    let at = sim.unit(factory).unwrap().pos;
    assert!(commands.iter().any(|c| matches!(c, Command::Order { order: Order::Move(p), queue: false, .. } if *p == at)), "planes first approach the remembered position");
    assert!(commands.iter().any(|c| matches!(c, Command::Order { order: Order::Attack(Target::Unit(id)), queue: true, .. } if *id == factory)));
    sim.step(&commands);
    for id in planes {
        assert!(matches!(sim.unit(id).unwrap().orders.front(), Some(Order::Move(p)) if *p == at));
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
    let survey = ai.survey(&sim);
    assert!(matches!(ai.finish_task(&sim, &survey, sim.unit(replacement).unwrap(), 1000), Some(Task::Repair(id)) if id == frame));
    let mut commands = Vec::new();
    ai.run_builders(&sim, &survey, &mut commands);
    assert!(commands.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(id), .. } if units.contains(&replacement) && *id == frame)));
    sim.step(&commands);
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
    ai.run_repairs(&sim, &ai.survey(&sim), &mut commands);
    assert!(commands.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(id), .. } if units == &[builder] && *id == captured)));

    sim.transfer_unit(captured, 1);
    commands.clear();
    ai.run_repairs(&sim, &ai.survey(&sim), &mut commands);
    assert!(ai.repairing.is_empty(), "capture removes the old owner's repair commitment");
    assert!(commands.is_empty(), "constructors must not be sent to repair the enemy");

    ai.attacking.push(captured);
    ai.defending.push((captured, sim.tick + MINUTE, sim.unit(builder).unwrap().pos));
    ai.muster = Some(army::Muster { units: vec![captured], at: ai.base, since: sim.tick });
    ai.fleet.push(captured);
    let survey = ai.survey(&sim);
    ai.run_army(&sim, &survey, &mut commands);
    ai.run_navy(&sim, &survey, &mut commands);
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
    ai.remember(&sim, &ai.survey(&sim));
    assert_eq!(ai.enemy_commander.map(|c| c.0), Some(commander));
    sim.transfer_unit(commander, 0);
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_commander.is_none(), "bombers must not keep targeting a captured Commander");
}

/// The player's helper sites a building only on ground the player has seen, whatever building
/// it is and however far the search goes; a computer player may site one anywhere it can build.
#[test]
fn the_helper_never_sites_a_building_in_the_dark() {
    let mut sim = fixture();
    // (Metal everywhere: an extractor may stand anywhere.)
    sim.world.metal.fill(200);
    sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
    sim.step(&[]);
    let dark = FxVec3::from_ints(820, 0, 820);
    assert!(!sim.explored(0, dark), "the far corner is unexplored");
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let anywhere = ai.find_site(&sim, extractor, dark, 4, &|_| true);
    assert!(anywhere.is_some_and(|p| !sim.explored(0, p)), "a computer player sites it there, in the dark: {anywhere:?}");
    ai.helper = true;
    let site = ai.find_site(&sim, extractor, dark, 48, &|_| true);
    assert!(site.is_some_and(|p| sim.explored(0, p)), "the helper looks further and finds explored ground: {site:?}");
}

/// A constructor the player takes back off its economy duty, in the middle of upgrading an
/// extractor, gets no more orders for it: not while others stay on duty either.
#[test]
fn a_unit_taken_off_duty_mid_upgrade_is_left_alone() {
    let mut sim = fixture();
    sim.world.metal.fill(200);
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
/// sent to finish it. Left part taken apart (its constructor gone), it is built back up.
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
    let survey = ai.survey(&sim);
    assert!(ai.finish_task(&sim, &survey, sim.unit(helper).unwrap(), 1000).is_none(), "nothing to finish");
    let mut commands = Vec::new();
    ai.run_builders(&sim, &survey, &mut commands);
    assert!(!commands.iter().any(|c| matches!(c, Command::Order { order: Order::Repair(id), .. } if *id == old)), "nobody sent to it: {commands:?}");
    sim.remove_unit(reclaimer);
    for _ in 0..SECOND {
        sim.step(&[]);
    }
    let survey = ai.survey(&sim);
    assert!(matches!(ai.finish_task(&sim, &survey, sim.unit(helper).unwrap(), 1000), Some(Task::Repair(id)) if id == old), "left part taken apart: finished");
}

#[test]
fn capturing_an_upgrade_builder_does_not_destroy_the_old_extractor() {
    let mut sim = fixture();
    sim.world.metal.fill(200);
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let deposit = ai.deposits.iter().enumerate().min_by_key(|(_, d)| dist(d.pos, ai.base)).unwrap().0;
    let extractor_type = sim.types.id("EXTRACTOR").unwrap();
    let old = sim.spawn_unit(extractor_type, 0, ai.deposits[deposit].pos, 0, true).unwrap();
    let upgrade = Upgrade { deposit, builder, old, new_type: extractor_type, since: 0, reclaims: 2 };
    ai.upgrades.push(upgrade);
    let mut commands = Vec::new();
    ai.run_upgrades(&sim, &ai.survey(&sim), &mut commands);
    assert!(commands.iter().any(|c| matches!(c, Command::SelfDestruct { units, .. } if units == &[old])), "an owned builder can replace the old extractor");

    commands.clear();
    sim.transfer_unit(builder, 1);
    ai.run_upgrades(&sim, &ai.survey(&sim), &mut commands);
    assert!(ai.upgrades.is_empty());
    assert!(commands.is_empty(), "the captured builder cannot replace the extractor, so leave it intact");

    sim.transfer_unit(builder, 0);
    sim.transfer_unit(old, 1);
    ai.upgrades.push(upgrade);
    ai.run_upgrades(&sim, &ai.survey(&sim), &mut commands);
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
    ai.run_builders(&sim, &ai.survey(&sim), &mut Vec::new());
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
    ai.hear_allies(&sim, &ai.survey(&sim), &mut out);
    assert!(matches!(out[..], [Command::Share { player: 1, to: 0, metal, energy }] if metal > Fx::ZERO && energy == Fx::ZERO), "{out:?}");
    assert!(matches!(out[..], [Command::Share { metal, .. }] if metal <= room + Fx::from_int(2)), "no more than their store takes: {out:?}");
    assert!(matches!(ai.take_answers()[..], [Answer::Sent { to: 0, metal, energy: 0 }] if metal > 0));
    // The same signal is heard once.
    let mut out = Vec::new();
    ai.hear_allies(&sim, &ai.survey(&sim), &mut out);
    assert!(out.is_empty() && ai.take_answers().is_empty());
    // An enemy's is not heard at all.
    sim.set_team(1, 1);
    sim.step(&[Command::Signal { player: 0, kind: SignalKind::NeedMetal, at: FxVec3::from_ints(100, 0, 100) }]);
    let mut out = Vec::new();
    ai.hear_allies(&sim, &ai.survey(&sim), &mut out);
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
    let s = ai.survey(&sim);
    ai.remember(&sim, &s);
    let mut out = Vec::new();
    ai.hear_allies(&sim, &s, &mut out);
    ai.run_army(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { player: 1, order: Order::Fight(p), .. } if p.within_xz(spot, fx(16)))), "{out:?}");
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
    let s = ai.survey(&sim);
    ai.remember(&sim, &s);
    assert!(!ai.threats(&sim, &s).is_empty(), "the raid is seen");
    let mut out = Vec::new();
    ai.run_army(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Signal { player: 1, kind: SignalKind::Defend, .. })), "{out:?}");
    // Once a minute at most.
    let mut again = Vec::new();
    ai.run_army(&sim, &s, &mut again);
    assert!(!again.iter().any(|c| matches!(c, Command::Signal { .. })));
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
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_buildings.is_empty(), "nothing seen");
    assert_eq!(ai.pick_air_target(&sim), None);
    assert_eq!(ai.enemy_base_seen, [false], "a start not looked at");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&sim, &ai.survey(&sim));
    assert_eq!(ai.pick_air_target(&sim), Some(factory));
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
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == factory));
    sim.vision.rebuild(&[]);
    sim.remove_unit(factory);
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == factory), "destroyed where we could not see: still known");
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&sim, &ai.survey(&sim));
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
    let survey = ai.survey(&sim);
    assert!(survey.enemies.is_empty() && survey.contacts.len() == 2, "two contacts, nothing seen");
    ai.remember(&sim, &survey);
    assert!(ai.enemy_buildings.is_empty() && ai.enemy_army.is_empty());
    assert!(ai.threat.at(FxVec3::from_ints(600, 0, 600)) > 0, "a contact is a threat");
    assert!(!ai.enemy_buildings.iter().any(|b| b.0 == factory));
    assert_eq!(ai.enemy_base_seen, [false]);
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
    let survey = ai.survey(&sim);
    ai.remember(&sim, &survey);
    let mut commands = Vec::new();
    ai.run_scouting(&sim, &survey, &mut commands);
    assert_eq!(ai.ground_scout, Some(scout), "the army's fastest goes");
    let firsts: Vec<FxVec3> = commands.iter().filter_map(|c| match c { Command::Order { units, order: Order::Move(p), .. } if units == &[scout] => Some(*p), _ => None }).collect();
    assert_eq!(firsts.len(), 3, "every start to look at, nearest first: {firsts:?}");
    // Every start looked at: the two empty ones dropped, the enemy's found.
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&sim, &ai.survey(&sim));
    assert_eq!(ai.enemy_bases, [FxVec3::from_ints(3800, 0, 3800)], "the empty starts dropped");
    assert_eq!(ai.enemy_base_seen, [true]);
    let mut commands = Vec::new();
    ai.run_scouting(&sim, &ai.survey(&sim), &mut commands);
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
    let bytes = officer.export();
    assert_eq!(bytes.len(), 5 + 9 * 6);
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
    // What makes no sense puts back nothing, and never fails.
    let unknown = [bytes[..5].to_vec(), vec![0; 9]].concat();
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
    ai.arm_defenses(&sim, &ai.survey(&sim), &mut out);
    assert!(matches!(&out[..], [Command::SetStates { units, fire: Some(2), movement: None, .. }] if units == &[tower]), "the tower set going, not the bomber");
}

/// An advanced constructor on the economy duty beside three extractors of ours, on the only
/// metal there is (no free deposit): the fixture's BOMBER made into the better extractor it
/// builds (three times as rich, 4 × 4 cells against the extractor's 2 × 2). `walled`: factories
/// either side of the first extractor, where the better one would have to stand. The deposits,
/// nearest home first, and the extractors on them.
fn upgrade_scene(walled: bool, can_reclaim: bool) -> (Sim, DutyOfficer, UnitId, Vec<(FxVec3, UnitId)>) {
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
    for (x, z) in [(16, 16), (24, 16), (16, 24)] {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            sim.world.metal[(z + dz) * width + x + dx] = 200;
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
    assert_eq!(deposits.len(), 3, "a deposit on each patch");
    deposits.sort_by_key(|p| (dist(*p, sim.world.anchor_to_pos((17, 17), (2, 2))), p.x.0, p.z.0));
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

#[test]
fn ta42ai_profiles_map_the_existing_personas() {
    use super::ta42ai::Profile;
    let land = Profile { land: true, ..Profile::default() };
    let rush = Profile { low_tech: true, land: true, ..Profile::default() };
    let turtle = Profile { high_tech: true, defence: true, ..Profile::default() };
    let tech = Profile { high_tech: true, ..Profile::default() };
    let air = Profile { air: true, ..Profile::default() };
    let naval = Profile { navy: true, ..Profile::default() };
    let ta42ai = Profile { land: true, ta42ai: true, ..Profile::default() };
    let ta42ai_rush = Profile { low_tech: true, land: true, ta42ai: true, ..Profile::default() };
    let ta42ai_turtle = Profile { high_tech: true, defence: true, ta42ai: true, ..Profile::default() };
    let ta42ai_tech = Profile { high_tech: true, ta42ai: true, ..Profile::default() };
    let ta42ai_air = Profile { air: true, ta42ai: true, ..Profile::default() };
    let ta42ai_land = Profile { land: true, land_strong: true, ta42ai: true, ..Profile::default() };
    let ta42ai_naval = Profile { navy: true, ta42ai: true, ..Profile::default() };
    for (persona, expected) in [
        (Persona::Balanced, land),
        (Persona::Rush, rush),
        (Persona::Turtle, turtle),
        (Persona::Tech, tech),
        (Persona::Air, air),
        (Persona::Naval, naval),
        (Persona::Random, land),
        (Persona::Ta42Ai, ta42ai),
        (Persona::Ta42AiRush, ta42ai_rush),
        (Persona::Ta42AiTurtle, ta42ai_turtle),
        (Persona::Ta42AiTech, ta42ai_tech),
        (Persona::Ta42AiAir, ta42ai_air),
        (Persona::Ta42AiLand, ta42ai_land),
        (Persona::Ta42AiNaval, ta42ai_naval),
        (Persona::Ta42AiRandom, ta42ai),
    ] {
        assert_eq!(Profile::from_persona(persona), expected, "{persona:?}");
    }
}

#[test]
fn ta42ai_variants_are_selectable_and_resolve_in_their_own_sets() {
    assert_eq!(Persona::ALL.len(), 15);
    assert_eq!(Persona::Balanced.code(), 0, "legacy codes stay stable");
    assert_eq!(Persona::Random.code(), 6, "legacy random code stays stable");
    assert_eq!(Persona::Ta42Ai.code(), 7);
    assert_eq!(Persona::Ta42AiRandom.code(), 14);
    for p in Persona::ALL {
        assert_eq!(Persona::from_key(p.key()), Some(p), "{p:?}");
        assert_eq!(Persona::from_code(p.code()), Some(p), "{p:?}");
    }
    assert_eq!(Persona::Ta42Ai.base(), Persona::Balanced);
    assert_eq!(Persona::Ta42AiRush.base(), Persona::Rush);
    assert_eq!(Persona::Ta42AiLand.base(), Persona::Balanced);
    assert_eq!(Persona::Ta42AiNaval.base(), Persona::Naval);
    let legacy: Vec<Persona> = (0..40).map(|s| Persona::Random.resolve(s, 1)).collect();
    let modern: Vec<Persona> = (0..40).map(|s| Persona::Ta42AiRandom.resolve(s, 1)).collect();
    assert!(legacy.iter().all(|p| !matches!(p, Persona::Random | Persona::Ta42AiRandom) && !p.key().starts_with("ta42ai")));
    assert!(modern.iter().all(|p| p.key().starts_with("ta42ai") && *p != Persona::Ta42AiRandom));
    assert!(modern.iter().any(|p| *p != modern[0]));
}

#[test]
fn ta42ai_priorities_prefer_their_domain_and_tier() {
    use super::ta42ai::Profile;
    let sim = fixture();
    let info = crate::info::classify(&sim);
    let tank = &info[sim.types.id("TANK").unwrap()];
    let bomber = &info[sim.types.id("BOMBER").unwrap()];
    let balanced = Profile::from_persona(Persona::Balanced);
    let rush = Profile::from_persona(Persona::Rush);
    let tech = Profile::from_persona(Persona::Tech);
    let air = Profile::from_persona(Persona::Air);
    let ta42ai = Profile::from_persona(Persona::Ta42Ai);
    let ta42ai_land = Profile::from_persona(Persona::Ta42AiLand);
    assert!(balanced.role_priority(tank) > balanced.role_priority(bomber), "land persona leans to land");
    assert!(air.role_priority(bomber) > air.role_priority(tank), "air persona leans to air");
    assert!(rush.role_priority(tank) > balanced.role_priority(tank), "rush leans to the low tier");
    assert!(tech.role_priority(tank) < balanced.role_priority(tank), "tech leans away from the low tier");
    assert_eq!(balanced.unit_score(100, tank), 110);
    assert_eq!(tech.unit_score(100, tank), 90);
    assert_eq!(air.unit_score(100, bomber), 125);
    assert_eq!(ta42ai_land.unit_score(100, tank), 125, "the dedicated Land persona has a stronger land bias");
    assert!(ta42ai_land.unit_score(100, tank) > ta42ai.unit_score(100, tank), "Land is distinct from general TA42AI");
}

#[test]
fn threat_model_splits_classes_and_applies_factors() {
    use super::threat::{Class, profiles, scaled, unit_threat};
    let mut sim = fixture();
    let info = crate::info::classify(&sim);
    let table = profiles(&sim, &info);
    let tank = sim.types.id("TANK").unwrap();
    let bomber = sim.types.id("BOMBER").unwrap();
    assert!(table[tank].values[Class::Direct.index()] > 0, "tank threatens ground directly");
    assert_eq!(table[tank].values[Class::Air.index()], 0);
    assert!(table[bomber].values[Class::Air.index()] > 0, "bomber is an air threat");

    let full = scaled([1_000; 5], 100, 100, 0);
    let hurt = scaled([1_000; 5], 50, 100, 0);
    let unfinished = scaled([1_000; 5], 100, 50, 0);
    let veteran = scaled([1_000; 5], 100, 100, 3);
    assert_eq!(full, [1_000; 5]);
    assert!(hurt[0] < full[0] && hurt[0] > unfinished[0], "health matters more than a partly built unit's hull");
    assert_eq!(unfinished[0], 100, "under 75% built counts at 10%");
    assert!(veteran[0] > full[0], "veterancy raises threat");

    let complete = sim.spawn_unit(tank, 0, FxVec3::from_ints(100, 0, 100), 0, true).unwrap();
    let building = sim.spawn_unit(tank, 0, FxVec3::from_ints(200, 0, 100), 0, false).unwrap();
    let a = unit_threat(&sim, sim.unit(complete).unwrap(), &table);
    let b = unit_threat(&sim, sim.unit(building).unwrap(), &table);
    assert!(a.iter().sum::<i64>() > b.iter().sum::<i64>(), "a complete unit is more threatening than its nanoframe");
}

#[test]
fn zones_are_stable_and_track_threat_by_zone() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let own = sim.spawn_unit(tank, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let other = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let preview = ai.zones.zones().iter().map(|z| (z.center, z.kind, z.neighbours.clone())).collect::<Vec<_>>();
    let again = other.zones.zones().iter().map(|z| (z.center, z.kind, z.neighbours.clone())).collect::<Vec<_>>();
    assert!(!preview.is_empty(), "a passable map has zones");
    assert_eq!(preview, again, "zone construction is deterministic");
    let zi = ai.zones.zone_at(sim.unit(own).unwrap().pos).expect("the own unit is in a zone");
    assert_eq!(ai.zones.zone_at(sim.unit(enemy).unwrap().pos), Some(zi), "close units share a zone");
    ai.update_zones(&sim, &ai.survey(&sim));
    let z = ai.zones.zone(zi).unwrap();
    assert!(z.own_threat() > 0, "own unit contributes threat");
    assert!(z.enemy_threat() > 0, "visible enemy contributes threat");
    assert!(z.enemy_class(crate::threat::Class::Direct) > 0, "a tank is direct-fire threat");
    assert!(z.value >= z.deposit_value, "zone value includes deposits");
}

#[test]
fn ta42ai_stall_and_zone_threat_gate_economy_and_defence() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    sim.spawn_unit(extractor, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    sim.spawn_unit(tank, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    sim.tick = 3 * MINUTE;

    let mut normal = SkirmishAi::new(0, &sim, Difficulty::Normal);
    normal.metal_avg = Fx::ZERO;
    normal.energy_avg = Fx::ZERO;
    sim.players[0].economy.metal_income = fx(10);
    sim.players[0].economy.metal_wanted = fx(200);
    assert!(normal.ta42ai_stalled(&normal.survey(&sim)), "wanted over income with an empty store stalls production");
    sim.players[0].economy.metal_wanted = fx(10);
    assert!(!normal.ta42ai_stalled(&normal.survey(&sim)), "matched income does not stall");

    let mut turtle = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Turtle);
    let s = turtle.survey(&sim);
    turtle.update_zones(&sim, &s);
    let s = turtle.survey(&sim);
    assert!(turtle.ta42ai_defended_zone_threat(&s), "a defence persona sees its threatened building zone");
    let balanced = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Balanced);
    let s = balanced.survey(&sim);
    assert!(!balanced.ta42ai_defended_zone_threat(&s), "a non-defence persona does not use the defence shortcut");
}

#[test]
fn ta42ai_army_holds_unfavourable_zone_and_retreats_with_hysteresis() {
    use super::army::ta42ai_retreat_due;
    assert!(ta42ai_retreat_due(40, true, None, 0), "badly hurt in an unfavourable zone falls back");
    assert!(!ta42ai_retreat_due(40, false, None, 0), "full-health unit in a safe zone holds");
    assert!(ta42ai_retreat_due(70, false, Some(100), 50), "hysteresis keeps it out while recovering");
    assert!(!ta42ai_retreat_due(95, false, Some(100), 50), "recovered above 90% returns to service");
    assert!(!ta42ai_retreat_due(70, false, Some(100), 100), "hold expires after its timer");

    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let at = sim.unit(enemy).unwrap().pos;
    let zi = ai.zones.zone_at(at).unwrap();
    let center = ai.zones.zone(zi).unwrap().center;
    assert!(ai.zones.zone(zi).unwrap().enemy_threat() > 0);
    assert!(!ai.zone_push_allowed(center, 0, 0, false), "no strength: hold");
    assert!(ai.zone_push_allowed(center, 100_000, 0, false), "overwhelming strength: push");
    assert!(ai.zone_push_allowed(center, 0, 0, true), "forced/priority attacks ignore the hold");
}

#[test]
fn ta42ai_repairs_a_retreating_unit_at_normal_before_the_builders_start_work() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(350, 0, 300), 0, true).unwrap();
    let hurt = sim.spawn_unit(tank, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(340, 0, 300), 0, true).unwrap();
    sim.step(&[
        Command::SetStates { player: 0, units: vec![hurt], fire: Some(0), movement: Some(0) },
        Command::Order { player: 1, units: vec![enemy], order: Order::Attack(Target::Unit(hurt)), queue: false },
    ]);
    for _ in 0..3000 {
        if sim.unit(hurt).unwrap().health < fx(650) {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(hurt).unwrap().health < fx(650), "the test tank is hurt enough to need a mender");
    sim.remove_unit(enemy);
    sim.tick = (sim.tick + 14) / 15 * 15;
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    ai.rally = sim.unit(hurt).unwrap().pos;
    ai.ta42ai_retreat.push((hurt, sim.tick + 30 * SECOND));
    let commands = ai.think(&sim);
    assert!(
        commands.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(id), .. } if units == &[builder] && *id == hurt)),
        "a 60%-health retreating unit gets a mender even on Normal: {commands:?}"
    );
}

#[test]
fn ta42ai_repairs_a_damaged_constructor_with_a_nearby_constructor() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let builder_type = sim.types.id("BUILDER").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    let helper = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(350, 0, 300), 0, true).unwrap();
    let hurt = sim.spawn_unit(builder_type, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(340, 0, 300), 0, true).unwrap();
    sim.step(&[
        Command::SetStates { player: 0, units: vec![helper, hurt], fire: Some(0), movement: Some(0) },
        Command::Order { player: 1, units: vec![enemy], order: Order::Attack(Target::Unit(hurt)), queue: false },
    ]);
    for _ in 0..3000 {
        if sim.unit(hurt).unwrap().health < fx(650) {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(hurt).unwrap().health < fx(650), "the test constructor is hurt enough to need a mender");
    sim.remove_unit(enemy);
    sim.tick = (sim.tick + 14) / 15 * 15;
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    ai.rally = sim.unit(hurt).unwrap().pos;
    let commands = ai.think(&sim);
    assert!(
        commands.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(id), .. } if units == &[helper] && *id == hurt)),
        "a nearby constructor mends the damaged constructor: {commands:?}"
    );
}

#[test]
fn ta42ai_action_board_prioritises_defence_and_zone_demand() {
    use super::ta42ai_build::Action;
    let mut sim = fixture();
    sim.los_enabled = false;
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    let own = sim.spawn_unit(extractor, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    sim.spawn_unit(tank, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    sim.tick = 3 * MINUTE;
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let s = ai.survey(&sim);
    let demand = ai.ta42ai_demand(&s);
    assert!(demand.defended && demand.defend_threat > 0, "own building zone is out-threatened");
    assert!(demand.enemy_direct > 0);
    let order = ai.ta42ai_action_order(&demand, &s);
    assert_eq!(order.first(), Some(&Action::Defend), "defence demand comes first");
    assert!(!ai.ta42ai_zone_threats(&s).is_empty());
    assert!(ai.ta42ai_enemy_threat(crate::threat::Class::Direct) > 0);
    assert!(ai.ta42ai_zone_bonus(sim.unit(own).unwrap().pos) >= 1);
    let normal = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Balanced);
    let s = normal.survey(&sim);
    assert!(normal.ta42ai_zone_threats(&s).is_empty(), "normal personas keep the old defence path");
}

#[test]
fn ta42ai_transport_drops_choose_enemy_zone_and_emergency_landing() {
    use super::transport::Way;
    let mut sim = fixture();
    sim.los_enabled = false;
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let enemy = sim.spawn_unit(extractor, 1, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let tank = sim.types.id("TANK").unwrap();
    let bomber = sim.types.id("BOMBER").unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let pos = sim.unit(enemy).unwrap().pos;
    ai.enemy_buildings.push((enemy, pos, extractor, 1));
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let spec = ai.info[tank].spec.expect("tank movement spec");
    let pad = FxVec3::from_ints(100, 0, 100);
    let (zone, target, lz) = ai.ta42ai_combat_drop_target(&sim, &spec, &Way::Air, pad, 10_000).expect("a weak enemy building is a combat drop target");
    assert_eq!(ai.zones.zone_at(pos), Some(zone));
    assert!(target.within_xz(pos, fx(64)));
    assert!(lz.within_xz(pos, fx(1300)));
    let plane = sim.spawn_unit(bomber, 0, FxVec3::from_ints(250, 100, 250), 0, true).unwrap();
    let at = ai.ta42ai_emergency_landing(&sim, sim.unit(plane).unwrap(), &spec).expect("emergency landing spot");
    assert!(crate::map::region_at(&sim.world, &spec, at) != 0, "emergency spot is passable ground");
}

#[test]
fn ta42ai_remembers_damaged_units_and_makes_local_threats() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let ours = sim.spawn_unit(tank, 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(300, 0, 200), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.remember(&sim, &s);
    for _ in 0..120 {
        sim.step(&[]);
    }
    let s = ai.survey(&sim);
    ai.remember(&sim, &s);
    assert!(ai.under_attack.iter().any(|(id, _)| *id == ours), "a unit whose health fell is remembered as hurt");
    let threats = ai.local_attack_threats(&sim, &s);
    assert!(threats.iter().any(|(p, strength)| *strength > 0 && p.within_xz(sim.unit(ours).unwrap().pos, fx(500))), "{threats:?}");
    let _ = enemy;
}

#[test]
fn ta42ai_local_response_attacks_out_of_range_offender_with_nearby_support() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let ours = sim.spawn_unit(tank, 0, FxVec3::from_ints(200, 0, 300), 0, true).unwrap();
    let buddy = sim.spawn_unit(tank, 0, FxVec3::from_ints(230, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(580, 0, 300), 0, true).unwrap();
    let dest = FxVec3::from_ints(200, 0, 500);
    let buddy_dest = FxVec3::from_ints(230, 0, 500);
    sim.give_orders(ours, [Order::Fight(dest)]);
    sim.give_orders(buddy, [Order::Fight(buddy_dest)]);
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.under_attack.push((ours, s.now));
    let mut out = Vec::new();
    let (attacking, retreating) = (FxHashSet::default(), FxHashSet::default());
    let mut defending = FxHashSet::default();
    ai.run_local_response(&sim, &s, &mut out, &attacking, &retreating, &mut defending);
    let attacks = |unit: UnitId| out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Attack(Target::Unit(id)), queue: false, .. } if units.contains(&unit) && *id == enemy));
    let resumes = |unit: UnitId, target: FxVec3| out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Fight(p), queue: true, .. } if units.contains(&unit) && *p == target));
    assert!(attacks(ours), "the hurt unit attacks the local offender: {out:?}");
    assert!(resumes(ours, dest), "and queues its old destination: {out:?}");
    assert!(attacks(buddy), "a nearby unit backs it up: {out:?}");
    assert!(resumes(buddy, buddy_dest), "the helper also resumes its own order: {out:?}");
    assert!(defending.contains(&ours) && defending.contains(&buddy), "local responders are held as defenders");
}

#[test]
fn ta42ai_local_response_keeps_an_in_range_current_target() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let ours = sim.spawn_unit(tank, 0, FxVec3::from_ints(200, 0, 300), 0, true).unwrap();
    let target = sim.spawn_unit(tank, 1, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let attacker = sim.spawn_unit(tank, 1, FxVec3::from_ints(550, 0, 300), 0, true).unwrap();
    sim.give_orders(ours, [Order::Attack(Target::Unit(target))]);
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.under_attack.push((ours, s.now));
    let mut out = Vec::new();
    let (attacking, retreating) = (FxHashSet::default(), FxHashSet::default());
    let mut defending = FxHashSet::default();
    ai.run_local_response(&sim, &s, &mut out, &attacking, &retreating, &mut defending);
    assert!(!out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Attack(Target::Unit(id)), .. } if units.contains(&ours) && *id == attacker)), "an in-range target is kept: {out:?}");
}

#[test]
fn ta42ai_zone_force_prefers_counters_and_holds_ground_waves_against_air() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let own_tank = sim.spawn_unit(tank, 0, FxVec3::from_ints(300, 0, 300), 0, true).unwrap();
    let own_extractor = sim.spawn_unit(extractor, 0, FxVec3::from_ints(310, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let pos = sim.unit(enemy).unwrap().pos;
    assert!(ai.ta42ai_defender_fit(sim.unit(own_tank).unwrap(), pos) > ai.ta42ai_defender_fit(sim.unit(own_extractor).unwrap(), pos), "armed ground units fit a ground threat better than an unarmed extractor");
    let air_mix = [0, 0, 0, 1000, 0];
    assert!(ai.ta42ai_counter_score(100, &ai.info[tank], &air_mix) > 100, "enemy air raises an anti-air capable unit's production score");
    assert_eq!(ai.ta42ai_counter_score(100, &ai.info[extractor], &air_mix), 100, "it does not raise an unarmed extractor");

    let mut sim = fixture();
    sim.los_enabled = false;
    let bomber = sim.types.id("BOMBER").unwrap();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let own_extractor = sim.spawn_unit(extractor, 0, FxVec3::from_ints(310, 0, 300), 0, true).unwrap();
    let enemy = sim.spawn_unit(bomber, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let target = sim.unit(enemy).unwrap().pos;
    let units = [sim.unit(own_extractor).unwrap()];
    let zi = ai.zones.zone_at(target).expect("air unit has a terrain zone");
    assert!(ai.zones.zone(zi).unwrap().enemy_visible[crate::threat::Class::Air.index()] > 0, "the bomber is visible air threat in the zone");
    assert!(!ai.ta42ai_attack_ready(target, &units), "a ground-only wave holds while enemy air is in the zone");
    assert!(ai.ta42ai_threat_mix()[crate::threat::Class::Air.index()] > 0);
}

#[test]
fn ta42ai_zone_forces_form_from_spare_army_but_not_legacy() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    for i in 0..12 {
        sim.spawn_unit(tank, 0, FxVec3::from_ints(280 + i * 8, 0, 300), 0, true).unwrap();
    }
    sim.spawn_unit(extractor, 1, FxVec3::from_ints(360, 0, 300), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let s = ai.survey(&sim);
    assert!(!ai.ta42ai_zone_targets(&s).is_empty(), "an enemy zone is a target");
    let mut out = Vec::new();
    ai.run_ta42ai_zone_forces(&sim, &s, &mut out);
    assert!(!ai.ta42ai_forces.is_empty(), "a spare group forms");
    assert!(out.iter().any(|c| matches!(c, Command::Order { order: Order::Fight(_), .. })), "the group gets an attack-move");
    assert!(!ai.ta42ai_held_units().is_empty());

    let mut legacy = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Balanced);
    let s = legacy.survey(&sim);
    let mut out = Vec::new();
    legacy.run_ta42ai_zone_forces(&sim, &s, &mut out);
    assert!(legacy.ta42ai_forces.is_empty() && out.is_empty(), "legacy personas keep their wave path");
}

#[test]
fn ta42ai_recalls_a_near_zone_group_to_a_seriously_threatened_base() {
    let mut sim = fixture_sized(128, &[(200, 200), (1500, 1500)]);
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    sim.spawn_unit(extractor, 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
    let _attacker = sim.spawn_unit(tank, 1, FxVec3::from_ints(260, 0, 200), 0, true).unwrap();
    let group: Vec<UnitId> = (0..2)
        .map(|i| sim.spawn_unit(tank, 0, FxVec3::from_ints(700 + i * 20, 0, 700), 0, true).unwrap())
        .collect();
    let target = sim.spawn_unit(tank, 1, FxVec3::from_ints(750, 0, 700), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let zone = ai.zones.zone_at(sim.unit(target).unwrap().pos).expect("the target is in a zone");
    ai.ta42ai_forces.push(crate::ta42ai_unit::ZoneForce { zone, units: group.clone(), raiding: false });
    let mut out = Vec::new();
    ai.ta42ai_recall_to_home(&sim, &s, &mut out);
    assert!(ai.ta42ai_forces.iter().all(|g| g.units.is_empty()), "a nearby group leaves its zone fight");
    assert!(
        ai.defending.iter().any(|(id, _, pos)| group.contains(id) && pos.within_xz(ai.base, fx(2))),
        "recalled units are held as home defenders at the base"
    );
    assert!(
        out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Fight(_), .. } if units.iter().any(|id| group.contains(id)))),
        "the group gets a Fight order back to the base"
    );
}

#[test]
fn ta42ai_leaves_a_far_zone_group_attacking_when_it_cannot_return_in_time() {
    let mut sim = fixture_sized(128, &[(200, 200), (1500, 1500)]);
    sim.los_enabled = false;
    let tank = sim.types.id("TANK").unwrap();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    sim.spawn_unit(extractor, 0, FxVec3::from_ints(200, 0, 200), 0, true).unwrap();
    let _attacker = sim.spawn_unit(tank, 1, FxVec3::from_ints(260, 0, 200), 0, true).unwrap();
    let group: Vec<UnitId> = (0..2)
        .map(|i| sim.spawn_unit(tank, 0, FxVec3::from_ints(900 + i * 20, 0, 1900), 0, true).unwrap())
        .collect();
    let target = sim.spawn_unit(tank, 1, FxVec3::from_ints(950, 0, 1950), 0, true).unwrap();
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let zone = ai.zones.zone_at(sim.unit(target).unwrap().pos).expect("the target is in a zone");
    ai.ta42ai_forces.push(crate::ta42ai_unit::ZoneForce { zone, units: group.clone(), raiding: false });
    let mut out = Vec::new();
    ai.ta42ai_recall_to_home(&sim, &s, &mut out);
    assert!(ai.ta42ai_forces.iter().any(|g| g.units == group), "a far group keeps its zone target");
    assert!(!ai.defending.iter().any(|(id, _, _)| group.contains(id)), "a far group is not marked as a home defender");
}

#[test]
fn ta42ai_uses_profile_limits_and_faithful_caps_while_legacy_does_not() {
    use ta_data::ai_profile::{AiDifficulty, AiProfile, ProfileUnits};

    let mut sim = fixture();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let mut standing = Vec::new();
    for x in [200, 240, 280] {
        standing.push(sim.spawn_unit(extractor, 0, FxVec3::from_ints(x, 60, 200), 0, true).unwrap());
    }
    let units = ProfileUnits {
        names: sim.types.types.iter().map(|t| t.def.name.as_str()).collect(),
        categories: sim.types.types.iter().map(|t| t.def.category.as_str()).collect(),
    };
    let tables = AiProfile::parse("plan any\nLimit EXTRACTOR 2\n").tables(AiDifficulty::Medium, &units);
    let mut ta42ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    ta42ai.apply_profile_limits(&tables);
    let s = ta42ai.survey(&sim);
    assert!(!ta42ai.build_allowed(&s, extractor), "TA42AI obeys the map profile's standing limit");
    assert_eq!(ta42ai.p.army_cap, 1000, "TA42AI uses the faithful-ai cap, not the old main cap");
    assert_eq!(ta42ai.p.forced_attack_floor, 90);

    let mut legacy = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Balanced);
    legacy.apply_profile_limits(&tables);
    let s = legacy.survey(&sim);
    assert!(legacy.build_allowed(&s, extractor), "legacy personas ignore the profile limits");
    assert_eq!(legacy.p.army_cap, 120, "legacy personas keep the old cap");

    sim.remove_unit(standing.pop().unwrap());
    sim.remove_unit(standing.pop().unwrap());
    sim.step(&[]);
    let s = ta42ai.survey(&sim);
    assert!(ta42ai.build_allowed(&s, extractor), "below the limit the type is offered again");

    // TA42AI's engineer and combat drops need air transports; retail profiles such as
    // DEFAULT and AirBattle ban the Atlas and Valkyrie. The exemption must cover any
    // air-capable transport by its properties, while ordinary unit limits still apply.
    let transport_sim = fixture_edit(|data| {
        let bomber = data.unit_id("BOMBER").unwrap();
        data.units[bomber].transport_capacity = 1;
    });
    let bomber = transport_sim.types.id("BOMBER").unwrap();
    let tank = transport_sim.types.id("TANK").unwrap();
    let transport_units = ProfileUnits {
        names: transport_sim.types.types.iter().map(|t| t.def.name.as_str()).collect(),
        categories: transport_sim.types.types.iter().map(|t| t.def.category.as_str()).collect(),
    };
    let transport_tables = AiProfile::parse("plan any\nLimit BOMBER 0\nLimit TANK 0\n").tables(AiDifficulty::Medium, &transport_units);
    let mut transport_ai = SkirmishAi::with_persona(0, &transport_sim, Difficulty::Normal, Persona::Ta42Ai);
    transport_ai.apply_profile_limits(&transport_tables);
    let s = transport_ai.survey(&transport_sim);
    assert!(transport_ai.build_allowed(&s, bomber), "TA42AI ignores a profile ban on air transports");
    assert!(!transport_ai.build_allowed(&s, tank), "other profile bans still apply");
}

#[test]
fn ta42ai_starts_one_big_power_plant_at_a_time_while_legacy_hard_keeps_two() {
    let sim = fixture();
    let ta42ai = SkirmishAi::with_persona(0, &sim, Difficulty::Hard, Persona::Ta42Ai);
    let legacy = SkirmishAi::with_persona(0, &sim, Difficulty::Hard, Persona::Balanced);
    assert_eq!(ta42ai.big_power_plants_at_once(), 1, "TA42AI starts only one big plant at a time");
    assert_eq!(ta42ai.big_power_plants_target(), Some(2), "TA42AI Hard may build two in succession");
    assert_eq!(legacy.p.power_plants, 2, "the Hard preset still allows two for legacy personas");
    assert_eq!(legacy.big_power_plants_at_once(), 2, "legacy Hard keeps its preset");
    assert_eq!(legacy.big_power_plants_target(), None, "legacy Hard keeps its original concurrency");
}
