//! The computer players and factories that move (`MobileFactory`), with made-up units: one with
//! nothing to make is given the best fighting unit of its menu that it can pay for, none while it
//! is making one, and it fights with the army. One that builds only standing (`BuildStanding`) is
//! parked to build instead, and given nothing to make on its way.

use super::*;
use crate::mobile::{AT_POST, dry_round};
use ta_sim::SimEvent;

/// The fixture with a factory that moves (`MOVER`), its menu a tank and a costly heavy tank.
fn sim() -> Sim {
    sim_with(false)
}

/// The same, the factory building only standing or not.
fn sim_with(standing: bool) -> Sim {
    let mut sim = fixture_edit(|data| {
        let factory = data.unit_id("FACTORY").unwrap();
        let mut mover = data.units[factory].clone();
        (mover.name, mover.object, mover.mobile_factory, mover.can_move, mover.max_velocity, mover.worker_time) = ("MOVER".into(), "MOVER".into(), true, true, 1.0, 300.0);
        mover.build_standing = standing;
        // (Amphibious, as the Fatboy: it may walk on the sea bed.)
        mover.max_water_depth = 255.0;
        // (Quick to turn and get going: it is sent about.)
        (mover.turn_rate, mover.acceleration, mover.brake_rate) = (2000.0, 0.5, 1.0);
        mover.build_options = vec!["TANK".into(), "HEAVY".into()];
        let tank = data.unit_id("TANK").unwrap();
        // (A hundred seconds' work at its build power: still being made a few ticks on.)
        data.units[tank].build_time = 30_000.0;
        let mut heavy = data.units[tank].clone();
        (heavy.name, heavy.object, heavy.build_cost_metal, heavy.max_damage) = ("HEAVY".into(), "HEAVY".into(), 100_000.0, 2000.0);
        data.units.push(mover);
        data.units.push(heavy);
    });
    sim.set_starting_resources(0, fx(1_000), fx(10_000));
    sim
}

#[test]
fn a_factory_that_moves_makes_the_best_unit_it_can_pay_for() {
    let mut sim = sim();
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    assert!(sim.unit_type(sim.unit(mover).unwrap()).is_factory, "a factory");
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert!(ai.info[sim.unit(mover).unwrap().type_id].mobile_factory);
    let s = ai.survey(&w(&sim));
    assert!(s.army.iter().any(|u| u.id == mover), "it fights with the army");
    let mut out = Vec::new();
    ai.run_mobile_factories(&w(&sim), &s, &mut out);
    let tank = sim.types.id("TANK").unwrap();
    assert!(matches!(out.as_slice(), [ta_ai_api::Command::Produce { factory, type_id, count: 1, .. }] if *factory == mover && *type_id == tank), "the tank it can pay for, not the heavy one: {out:?}");
    // Making it on itself, it is given nothing more.
    sim.step(&sim_cmds(&out));
    sim.step(&[]);
    assert!(sim.unit(mover).unwrap().build.is_some(), "making it on itself");
    let mut more = Vec::new();
    ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut more);
    assert!(more.is_empty(), "nothing more while it makes one: {more:?}");
}

#[test]
fn a_factory_that_moves_prefers_higher_combat_value_over_lowest_type_id() {
    let mut sim = fixture_edit(|data| {
        let factory = data.unit_id("FACTORY").unwrap();
        let tank = data.unit_id("TANK").unwrap();
        let bomber = data.unit_id("BOMBER").unwrap();
        // Ensure both options are indexed in GameData and give the higher type_id 10x HP at the same cost.
        let (low, high) = if tank < bomber { (tank, bomber) } else { (bomber, tank) };
        let template = data.units[tank].clone();
        let (low_name, high_name) = (data.units[low].name.clone(), data.units[high].name.clone());
        data.units[low] = template.clone();
        data.units[low].name = low_name.clone();
        data.units[high] = template;
        data.units[high].name = high_name.clone();
        data.units[high].max_damage *= 10.0;
        let mut mover = data.units[factory].clone();
        (mover.name, mover.object, mover.mobile_factory, mover.can_move, mover.max_velocity, mover.worker_time) = ("MOVER".into(), "MOVER".into(), true, true, 1.0, 300.0);
        mover.build_options = vec![low_name, high_name];
        data.units.push(mover);
    });
    sim.set_starting_resources(0, fx(10_000), fx(100_000));
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    let high = sim.types.id("TANK").unwrap().max(sim.types.id("BOMBER").unwrap());
    assert!(matches!(out.as_slice(), [ta_ai_api::Command::Produce { factory, type_id, count: 1, .. }] if *factory == mover && *type_id == high), "expected higher-value unit ({high}), got {out:?}");
}

/// One that builds only standing is no part of the army: it is sent to its place to build, given
/// nothing to make on its way, and its first unit once it stands there.
#[test]
fn one_that_builds_standing_is_parked_to_build() {
    let mut sim = sim_with(true);
    // Our base in a corner, the enemy's across the map.
    sim.spawn_unit(sim.types.id("COMMANDER").unwrap(), 0, FxVec3::from_ints(150, 60, 150), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 1, FxVec3::from_ints(900, 60, 900), 0, true).unwrap();
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, FxVec3::from_ints(150, 60, 600), 0, true).unwrap();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert!(ai.info[sim.unit(mover).unwrap().type_id].build_standing);
    let out = {
        let s = ai.survey(&w(&sim));
        assert!(!s.army.iter().any(|u| u.id == mover), "no part of the army");
        let mut out = Vec::new();
        ai.run_mobile_factories(&w(&sim), &s, &mut out);
        out
    };
    let post = ai.factory_posts.iter().find(|f| f.id == mover).map(|f| f.at).expect("a place to build");
    assert!(!sim.unit(mover).unwrap().pos.within_xz(post, fx(64)), "away from it: {post:?}");
    assert!(matches!(out.as_slice(), [ta_ai_api::Command::Order { units, order: Order::Move(p), queue: false, .. }] if units.as_slice() == [mover] && *p == post), "sent there first, nothing to make yet: {out:?}");
    sim.step(&sim_cmds(&out));
    let tank = sim.types.id("TANK").unwrap();
    let mut produced = false;
    for _ in 0..30 * 60 {
        let out = {
            let s = ai.survey(&w(&sim));
            let mut out = Vec::new();
            ai.run_mobile_factories(&w(&sim), &s, &mut out);
            out
        };
        let u = sim.unit(mover).unwrap();
        let there = u.pos.within_xz(post, fx(64)) && sim.stands_still(u);
        let making = out.iter().any(|c| matches!(c, ta_ai_api::Command::Produce { factory, type_id, .. } if *factory == mover && *type_id == tank));
        assert!(there || !making, "nothing to make on its way: {:?}", u.pos);
        assert!(!out.iter().any(|c| matches!(c, ta_ai_api::Command::Order { units, .. } if units.contains(&mover))), "sent once: {out:?}");
        sim.step(&sim_cmds(&out));
        if making {
            produced = true;
            break;
        }
    }
    let u = sim.unit(mover).unwrap();
    assert!(produced, "its first unit once it stood there: at {:?}, its place {post:?}, standing {}, orders {:?}, speed {:?}", u.pos, sim.stands_still(u), u.orders, u.speed);
    sim.step(&[]);
    assert!(sim.unit(mover).unwrap().build.is_some(), "making it, standing");
}

/// One that walks builds nothing on the sea bed: with the rally point out at sea (an amphibious
/// Commander's may be) and the enemy over the water, it is parked on dry land all the same, at
/// home's edge towards them, and builds there.
#[test]
fn one_that_builds_standing_is_parked_on_dry_land() {
    let base = sim_with(true);
    // Our shore west of x = 384, the sea bed east of it; the enemy's start across the water.
    let mut heights = vec![20u8; 4096];
    for z in 0..64 {
        for x in 0..24 {
            heights[z * 64 + x] = 150;
        }
    }
    let map = TntMap { width: 64, height: 64, sea_level: 120, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = [(150, 150), (900, 500)].iter().enumerate().map(|(i, &(x, z))| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(x, 120, z), metal: fx(1000), energy: fx(1000), ai: true }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &players, 7);
    sim.los_enabled = false;
    sim.set_starting_resources(0, fx(1_000), fx(10_000));
    let ground = |sim: &Sim, x: i64, z: i64| FxVec3::new(fx(x), sim.world.height_at(fx(x), fx(z)), fx(z));
    sim.spawn_unit(sim.types.id("COMMANDER").unwrap(), 0, ground(&sim, 150, 150), 0, true).unwrap();
    // (It walks out of the sea.)
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, ground(&sim, 500, 300), 0, true).unwrap();
    sim.step(&[]);
    assert!(sim.in_water(sim.unit(mover).unwrap()), "in the sea to begin with");
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    assert!(ai.nearest_enemy_base(ai.base).is_some(), "the enemy's start known");
    ai.rally = FxVec3::from_ints(600, 0, 300);
    let room = sim.unit_type(sim.unit(mover).unwrap()).radius + fx(AT_POST);
    let mut out = Vec::new();
    ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    let post = ai.factory_posts.iter().find(|f| f.id == mover).map(|f| f.at).expect("a place to build");
    assert!(dry_round(&w(&sim), post, room), "on dry land: {post:?}");
    assert!(post.x < fx(384) && post.x > fx(150), "at home's edge towards the enemy: {post:?}");
    assert!(matches!(out.as_slice(), [ta_ai_api::Command::Order { units, order: Order::Move(p), .. }] if units.as_slice() == [mover] && *p == post), "sent there: {out:?}");
    sim.step(&sim_cmds(&out));
    let mut made = false;
    for _ in 0..30 * 60 {
        let mut out = Vec::new();
        ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
        sim.step(&sim_cmds(&out));
        for e in sim.take_events() {
            assert!(!matches!(e, SimEvent::OrderFailed { unit, .. } if unit == mover), "it never stands in the sea with work: {e:?}");
        }
        let u = sim.unit(mover).unwrap();
        if u.build.is_some() && sim.units().any(|p| p.factory == Some(mover) && p.build_progress > Fx::ZERO) {
            made = true;
            break;
        }
    }
    let u = sim.unit(mover).unwrap();
    assert!(made, "building on dry land: at {:?}, its place {post:?}, orders {:?}, hold {:?}", u.pos, u.orders, u.build_hold);
    assert!(!sim.in_water(u) && u.build_hold.is_none());
}

/// One that builds standing, sent to its place and stopped short of it (its way there walled off by
/// buildings), builds where it stands, and is not sent there again.
#[test]
fn one_that_builds_standing_stopped_short_builds_where_it_stands() {
    let mut sim = sim_with(true);
    sim.spawn_unit(sim.types.id("COMMANDER").unwrap(), 0, FxVec3::from_ints(150, 60, 150), 0, true).unwrap();
    sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 1, FxVec3::from_ints(900, 60, 900), 0, true).unwrap();
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, FxVec3::from_ints(150, 60, 600), 0, true).unwrap();
    sim.step(&[]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    let post = ai.factory_posts.iter().find(|f| f.id == mover).map(|f| f.at).expect("a place to build");
    // (Its place walled round by our own buildings, a square 256 px across.)
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let (x, z) = (post.x.to_int(), post.z.to_int());
    for i in 0..=8 {
        for (wx, wz) in [(x - 128 + 32 * i, z - 128), (x - 128 + 32 * i, z + 128), (x - 128, z - 128 + 32 * i), (x + 128, z - 128 + 32 * i)] {
            let _ = sim.spawn_unit(extractor, 0, FxVec3::from_ints(wx, 60, wz), 0, true);
        }
    }
    sim.step(&sim_cmds(&out));
    let tank = sim.types.id("TANK").unwrap();
    let mut made_at = None;
    for _ in 0..30 * 90 {
        let mut out = Vec::new();
        ai.run_mobile_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
        let u = sim.unit(mover).unwrap();
        if out.iter().any(|c| matches!(c, ta_ai_api::Command::Produce { factory, type_id, .. } if *factory == mover && *type_id == tank)) {
            made_at = Some(u.pos);
        }
        assert!(!out.iter().any(|c| matches!(c, ta_ai_api::Command::Order { order: Order::Move(p), .. } if *p == post)) || made_at.is_none(), "not sent there again: {out:?}");
        sim.step(&sim_cmds(&out));
        if made_at.is_some() {
            break;
        }
    }
    let f = ai.factory_posts.iter().find(|f| f.id == mover).unwrap().clone();
    let u = sim.unit(mover).unwrap();
    let at = made_at.unwrap_or_else(|| panic!("it builds where it stopped: at {:?}, its place {post:?}, {f:?}, orders {:?}", u.pos, u.orders));
    assert!(!at.within_xz(post, fx(AT_POST)), "short of its place: {at:?}");
    assert!(f.given_up.contains(&post), "that place given up: {f:?}");
    sim.step(&[]);
    assert!(sim.unit(mover).unwrap().build.is_some(), "making it where it stands");
}
