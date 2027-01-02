//! Construction regressions with synthetic definitions; no installed assets required.

use super::*;

fn yard(worker: &str) -> Sim {
    let data = data_of(&[
        unit("BUILDER", &format!("Builder=1; WorkerTime={worker}; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; CanResurrect=1; CanCapture=1; FootprintX=1; FootprintZ=1;")),
        unit("FRAME", "BuildTime=30; BuildCostMetal=100; BuildCostEnergy=3000; FootprintX=2; FootprintZ=2; Corpse=FRAME_DEAD;"),
        unit("TRANSPORT", "CanMove=1; MaxVelocity=1; TransportCapacity=2; TransportSize=4;"),
        ("features/all/frame_dead.tdf".into(), "[FRAME_DEAD] { footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=50; damage=1000; }".into()),
    ]);
    let mut sim = sim_of(with_menu(data, "BUILDER", &["FRAME"]), 2);
    for player in &mut sim.players { player.endless = true; }
    sim
}

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, complete: bool) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 60, 300), 0, complete).unwrap()
}

#[test]
fn guarding_an_allied_nanoframe_finishes_it() {
    let mut sim = yard("300");
    sim.set_team(1, 0);
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(10000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = put(&mut sim, "FRAME", 1, 280, false);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Guard(frame), queue: false }]);
    for _ in 0..120 { sim.step(&[]); }
    assert!(sim.unit(frame).unwrap().is_complete(), "guard must help the guarded frame itself");
    assert_eq!(sim.unit(builder).unwrap().orders.front(), Some(&Order::Guard(frame)), "keep guarding after completion");
}

#[test]
fn construction_never_advances_more_work_than_the_resources_paid_for() {
    let mut sim = yard("0.0000152587890625"); // one raw unit of work a tick
    let frame_type = sim.types.id("FRAME").unwrap();
    Arc::get_mut(&mut sim.types).unwrap().types[frame_type].cost_metal = Fx::from_int(1_000_000);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = put(&mut sim, "FRAME", 0, 280, false);
    let t = sim.types.get(sim.unit(builder).unwrap().type_id).clone();
    let tt = sim.types.get(sim.unit(frame).unwrap().type_id).clone();
    let price = tt.cost_metal.share(1, tt.build_work);
    assert!(price > Fx(1));
    sim.players[0].economy.metal = price - Fx(1);
    sim.apply_build_power(builder, &t, frame);
    assert_eq!(sim.unit(frame).unwrap().build_work, 0, "one work atom must not be discounted to the available metal");
    sim.players[0].economy.metal = price;
    sim.apply_build_power(builder, &t, frame);
    assert_eq!(sim.unit(frame).unwrap().build_work, 1, "resume when its exact price is available");
    assert_eq!(sim.players[0].economy.metal, Fx::ZERO);
}

#[test]
fn the_use_shown_is_what_builders_ask_for_when_the_store_runs_dry() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=30; CanMove=1; MaxVelocity=1; BuildDistance=128; FootprintX=1; FootprintZ=1;"),
        unit("FRAME", "BuildTime=3000; BuildCostMetal=1000; BuildCostEnergy=0; FootprintX=2; FootprintZ=2;"),
        unit("MAKER", "MetalMake=4; FootprintX=1; FootprintZ=1;"),
    ]);
    let mut sim = sim_of(data, 1);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = put(&mut sim, "FRAME", 0, 280, false);
    put(&mut sim, "MAKER", 0, 400, true);
    sim.set_starting_resources(0, Fx::from_int(500), Fx::from_int(1000));
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Repair(frame), queue: false }]);
    for _ in 0..10 { sim.step(&[]); }
    // 1,000 metal over 3,000 worker time, at 30 a second: 10 metal a second, paid in full.
    let e = &sim.players[0].economy;
    assert!((e.metal_wanted.to_f64() - 10.0).abs() < 0.01, "asking {}", e.metal_wanted.to_f64());
    assert_eq!(e.metal_wanted, e.metal_expense, "with metal in store, what is asked for is paid");
    // The store run dry: only the 4 a second coming in is paid, and the asking is still 10.
    sim.players[0].economy.metal = Fx::ZERO;
    for _ in 0..30 { sim.step(&[]); }
    let e = &sim.players[0].economy;
    assert!((e.metal_income.to_f64() - 4.0).abs() < 0.01, "income {}", e.metal_income.to_f64());
    assert!((e.metal_expense - e.metal_income).abs() < Fx::from_ratio(1, 10), "paid {} of {} coming in", e.metal_expense.to_f64(), e.metal_income.to_f64());
    assert!((e.metal_wanted.to_f64() - 10.0).abs() < 0.01, "still asking {}", e.metal_wanted.to_f64());
}

/// Whatever happens to a feature that shows is told (`Sim::feature_changes`), for whoever keeps pictures of them:
/// one that catches fire, burns down, is put out, shot, reclaimed, raised from the dead, built over or taken off the
/// map. (One added is seen by there being more.)
#[test]
fn whatever_happens_to_a_feature_is_told() {
    let kind = |name: &str, keys: &str| format!("[{name}] {{ footprintx=1; footprintz=1; damage=1000; {keys} }}\n");
    let kinds = [
        kind("TREE", "blocking=1; flamable=1; burnmin=2; burnmax=2; sparktime=1; spreadchance=100; featureburnt=STUMP; featuredead=STUMP;"),
        kind("STUMP", ""),
        kind("FERN", ""),
        kind("ROCK", "blocking=1; reclaimable=1; metal=1; energy=1; featurereclamate=STUMP; featuredead=STUMP;"),
        "[FRAME_DEAD] { footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=50; damage=1000; }".into(),
    ];
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=30000; CanMove=1; MaxVelocity=1; BuildDistance=200; CanReclamate=1; CanResurrect=1; FootprintX=1; FootprintZ=1;"),
        unit("FRAME", "BuildTime=30; BuildCostMetal=100; BuildCostEnergy=30; FootprintX=2; FootprintZ=2; Corpse=FRAME_DEAD;"),
        weapon_file("SHOT", "rendertype=3; areaofeffect=48; noexplode=1; commandfire=1;"),
        ("features/all/kinds.tdf".into(), kinds.concat()),
    ]);
    let mut data = with_menu(data, "BUILDER", &["FRAME"]);
    let shot = data.weapon_id("SHOT").unwrap();
    data.weapons[shot].default_damage = 30000.0;
    let mut sim = sim_of(data, 2);
    for player in &mut sim.players { player.endless = true; }
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(10000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let lay = |sim: &mut Sim, name: &str, x: i64, z: i64| sim.place_feature(name, FxVec3::from_ints(x, 60, z), 0).unwrap();
    let tree = lay(&mut sim, "TREE", 600, 600);
    let beside = lay(&mut sim, "TREE", 620, 600);
    let (rock, shot) = (lay(&mut sim, "ROCK", 240, 340), lay(&mut sim, "ROCK", 700, 200));
    let wreck = lay(&mut sim, "FRAME_DEAD", 280, 260);
    let (fern, cleared) = (lay(&mut sim, "FERN", 296, 296), lay(&mut sim, "FERN", 900, 900));
    let far = lay(&mut sim, "TREE", 900, 200);
    let shows = |sim: &Sim| sim.features.iter().map(|f| (f.alive, f.burn_until != 0, f.def, f.origin, f.pos, f.heading)).collect::<Vec<_>>();
    let mut seen = (shows(&sim), sim.feature_changes().count());
    let mut told_of = std::collections::BTreeSet::new();
    // What is told since the last look is what shows otherwise than it did then.
    let mut look = |sim: &Sim, what: &str| {
        let now = shows(sim);
        let changed: std::collections::BTreeSet<u32> = seen.0.iter().zip(&now).zip(0..).filter(|((was, is), _)| was != is).map(|(_, i)| i).collect();
        let told: std::collections::BTreeSet<u32> = sim.feature_changes().since(seen.1).unwrap().filter(|&i| (i as usize) < seen.0.len()).collect();
        assert_eq!(told, changed, "{what}");
        told_of.extend(told);
        seen = (now, sim.feature_changes().count());
    };
    look(&sim, "nothing yet");
    sim.ignite(tree);
    look(&sim, "caught fire");
    for tick in 0..130 {
        sim.step(&[]);
        look(&sim, &format!("the fire, tick {tick}"));
    }
    assert!(!sim.features[tree].alive && !sim.features[beside].alive, "both burnt down");
    sim.ignite(far);
    look(&sim, "caught fire too");
    sim.extinguish_fires();
    look(&sim, "put out");
    let (weapon, pos) = (sim.data.weapon_id("SHOT").unwrap(), FxVec3::from_ints(660, 70, 200));
    sim.projectiles.push(crate::Projectile {
        id: 1, weapon, owner: builder, owner_player: 0, pos, prev_pos: pos, vel: FxVec3::from_ints(60, 0, 0),
        target: None, target_pos: pos, age: 0, ttl: 5, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand: false,
    });
    sim.step(&[]);
    look(&sim, "shot");
    for (order, what) in [(Order::Reclaim(rock), "reclaimed"), (Order::Resurrect(wreck), "raised")] {
        sim.step(&[Command::Order { player: 0, units: vec![builder], order, queue: false }]);
        look(&sim, what);
        for _ in 0..60 {
            sim.step(&[]);
            look(&sim, what);
        }
    }
    put(&mut sim, "FRAME", 0, 296, false);
    look(&sim, "built over");
    sim.clear_features(FxVec3::from_ints(900, 60, 900), Fx::from_int(20));
    look(&sim, "cleared away");
    assert_eq!(told_of.into_iter().filter(|&i| i <= far as u32).collect::<Vec<_>>(), [tree, beside, rock, shot, wreck, fern, cleared, far].map(|i| i as u32), "each of them in its turn");
}

#[test]
fn resurrection_spends_partial_energy_instead_of_stalling_below_a_full_tick() {
    let mut sim = yard("300");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(280, 60, 300), 0).unwrap();
    sim.players[0].economy.energy = Fx::ONE;
    let metal = sim.players[0].economy.metal;
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Resurrect(wreck), queue: false }]);
    assert!(sim.features[wreck].resurrect_work > 0, "one energy buys partial work even when a full tick costs more");
    let t = sim.types.by_name("FRAME").unwrap();
    let paid = t.cost_energy.share(sim.features[wreck].resurrect_work, t.build_work);
    assert_eq!(sim.players[0].economy.energy, Fx::ONE - paid);
    assert_eq!(sim.players[0].economy.metal, metal, "resurrection does not spend metal");
}

#[test]
fn metal_starved_construction_does_not_stall_energy_only_resurrection() {
    let mut sim = yard("30");
    sim.set_starting_resources(0, Fx::ZERO, Fx::from_int(10000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let resurrector = put(&mut sim, "BUILDER", 0, 360, true);
    let frame = put(&mut sim, "FRAME", 0, 280, false);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(440, 60, 300), 0).unwrap();
    sim.step(&[
        Command::Order { player: 0, units: vec![builder], order: Order::Repair(frame), queue: false },
        Command::Order { player: 0, units: vec![resurrector], order: Order::Resurrect(wreck), queue: false },
    ]);
    for _ in 0..11 { sim.step(&[]); }
    let economy = &sim.players[0].economy;
    assert!(economy.metal_demand > Fx::ZERO && economy.build_factor == Fx::ZERO, "the unrelated build remains metal-starved");
    assert_eq!(sim.unit(frame).unwrap().build_work, 0, "construction cannot spend unavailable metal");
    assert_eq!(sim.features[wreck].resurrect_work, 12 * sim.types.by_name("BUILDER").unwrap().work_rate, "resurrection keeps its full energy-funded pace");
    assert_eq!(economy.metal, Fx::ZERO);
    assert_eq!(economy.energy, Fx::from_int(8800), "only resurrection's exact energy price is charged");
}

#[test]
fn resurrection_draw_is_reported_and_suspended_while_paralyzed() {
    let mut sim = yard("300");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(280, 60, 300), 0).unwrap();
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Resurrect(wreck), queue: false }]);
    assert!(sim.unit_flows(sim.unit(builder).unwrap()).energy_use > Fx::ZERO, "show the energy draw of resurrection");
    sim.unit_mut(builder).unwrap().paralyzed_until = sim.tick + 100;
    assert_eq!(sim.unit_flows(sim.unit(builder).unwrap()).energy_use, Fx::ZERO, "a frozen constructor has no work draw");
}

#[test]
fn fully_paid_resurrection_waits_at_the_unit_cap_without_further_draw() {
    let mut sim = yard("3000");
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(10000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(280, 60, 300), 0).unwrap();
    sim.unit_limit = 1;
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Resurrect(wreck), queue: false }]);
    assert_eq!(sim.features[wreck].resurrected, Fx::ONE);
    assert!(sim.features[wreck].alive);
    assert_eq!(sim.unit_flows(sim.unit(builder).unwrap()).energy_use, Fx::ZERO);
    sim.players[0].economy.energy = Fx::ZERO;
    sim.unit_limit = 2;
    sim.step(&[]);
    assert!(!sim.features[wreck].alive, "paid work completes when room opens, even without more energy");
    assert_eq!(sim.players[0].unit_count, 2);
}

#[test]
fn resurrection_respects_the_allowed_unit_roster() {
    let mut sim = yard("3000");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(280, 60, 300), 0).unwrap();
    let mut allowed = vec![true; sim.types.types.len()];
    allowed[sim.types.id("FRAME").unwrap()] = false;
    sim.allowed = Some(allowed);
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(10000));
    let energy = sim.players[0].economy.energy;
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Resurrect(wreck), queue: false }]);
    assert_eq!(sim.features[wreck].resurrect_work, 0, "a banned unit cannot be produced through its wreck");
    assert_eq!(sim.players[0].economy.energy, energy);
    assert!(sim.features[wreck].alive);
    assert!(sim.unit(builder).unwrap().orders.is_empty());
}

#[test]
fn factory_release_keeps_an_order_given_as_its_product_completes() {
    let mut sim = sim_of(construction_data(), 1);
    sim.players[0].endless = true;
    let factory = put(&mut sim, "FACTORY", 0, 300, true);
    let tank = sim.types.id("TANK").unwrap();
    sim.unit_mut(factory).unwrap().in_build_stance = true;
    sim.step(&[Command::Produce { player: 0, factory, type_id: tank, count: 1 }]);
    sim.step(&[]);
    let product = sim.unit(factory).unwrap().build.unwrap().target;
    sim.finish_frame(product);
    let destination = FxVec3::from_ints(800, 60, 300);
    sim.step(&[Command::Order { player: 0, units: vec![product], order: Order::Move(destination), queue: false }]);
    assert!(sim.unit(product).unwrap().orders.contains(&Order::Move(destination)), "factory exit/rally must not replace the player's order");
    assert!(sim.unit(factory).unwrap().factory_queue.is_empty());
}

#[test]
fn loaded_units_cannot_be_repaired_reclaimed_or_captured_from_outside() {
    for action in 0..3 {
        let mut sim = yard("300");
        let builder = put(&mut sim, "BUILDER", 0, 200, true);
        let owner = if action == 2 { 1 } else { 0 };
        let carrier = put(&mut sim, "TRANSPORT", owner, 280, true);
        let passenger = put(&mut sim, "BUILDER", owner, 320, true);
        sim.unit_mut(passenger).unwrap().health = Fx::from_int(500);
        sim.attach(carrier, passenger, None);
        let order = match action { 0 => Order::Repair(passenger), 1 => Order::ReclaimUnit(passenger), _ => Order::Capture(passenger) };
        sim.step(&[Command::Order { player: 0, units: vec![builder], order, queue: false }]);
        for _ in 0..8 { sim.step(&[]); }
        let u = sim.unit(passenger).expect("the passenger remains aboard");
        assert_eq!(u.health, Fx::from_int(500), "inaccessible cargo must not be worked on (action {action})");
        assert!(u.is_complete());
        assert_eq!(u.unusual.as_ref().map_or(0, |u| u.capture_work), 0);
        assert_eq!(u.carried_by, Some(carrier));
        assert!(sim.unit(builder).unwrap().orders.is_empty());
    }
}

/// A transport with units aboard is not taken apart by its own side (they would go with it, as if
/// killed): the order is refused, and nobody is lost. Unloaded, it is reclaimed as any unit is.
#[test]
fn a_loaded_transport_is_not_taken_apart_with_its_passengers() {
    let mut sim = yard("300");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let carrier = put(&mut sim, "TRANSPORT", 0, 280, true);
    let passenger = put(&mut sim, "BUILDER", 0, 320, true);
    sim.attach(carrier, passenger, None);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(carrier), queue: false }]);
    for _ in 0..20 { sim.step(&[]); }
    assert!(sim.unit(carrier).is_some_and(|u| !u.dead && u.is_complete()), "the transport stands whole");
    assert!(sim.unit(passenger).is_some_and(|u| !u.dead && u.carried_by == Some(carrier)), "its passenger aboard");
    assert!(sim.unit(builder).unwrap().orders.is_empty(), "the order refused");
    // Unloaded, it is taken apart; its passenger, set down, is not lost.
    let at = sim.unit(carrier).unwrap().pos;
    assert!(sim.detach(carrier, passenger, at));
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(carrier), queue: false }]);
    for _ in 0..20 { sim.step(&[]); }
    assert!(sim.unit(carrier).is_none(), "taken apart");
    assert!(sim.unit(passenger).is_some_and(|u| !u.dead && u.carried_by.is_none()));
    assert_eq!(sim.players[0].stats.lost, 0, "nobody lost");
}

#[test]
fn capture_stops_when_its_enemy_target_becomes_hidden() {
    let mut sim = yard("30");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let target = put(&mut sim, "BUILDER", 1, 280, true);
    sim.los_enabled = true;
    sim.vision.set_all(0, vision::LOS);
    sim.give_orders(builder, [Order::Capture(target)]);
    let t = sim.types.by_name("BUILDER").unwrap().clone();
    sim.update_capture_order(builder, &t, target);
    sim.update_capture_order(builder, &t, target);
    let work = sim.unit(target).unwrap().unusual.as_ref().unwrap().capture_work;
    assert!(work > 0);
    sim.vision.rebuild(&[]);
    assert_eq!(sim.seen_by(sim.unit(target).unwrap(), 0), Seen::Hidden);
    sim.update_capture_order(builder, &t, target);
    assert_eq!(sim.unit(target).unwrap().unusual.as_ref().unwrap().capture_work, work, "capture cannot work on an unseen live position");
    assert!(sim.unit(builder).unwrap().orders.is_empty());
    assert!(!sim.unit(builder).unwrap().in_build_stance);
}

#[test]
fn capture_waits_for_room_at_the_unit_limit() {
    let mut sim = yard("3000");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let target = put(&mut sim, "BUILDER", 1, 280, true);
    sim.unit_limit = 1;
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Capture(target), queue: false }]);
    for _ in 0..300 { sim.step(&[]); }
    assert_eq!(sim.unit(target).unwrap().owner, 1, "capture must not exceed the ownership limit");
    assert_eq!(sim.unit(target).unwrap().capture_progress(), Fx::ONE, "keep completed work while waiting for room");
    sim.unit_limit = 2;
    sim.step(&[]);
    assert_eq!(sim.unit(target).unwrap().owner, 0);
    assert_eq!(sim.players[0].unit_count, 2);
}

#[test]
fn capturing_takes_the_guides_time_whoever_does_it() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanCapture=1; FootprintX=1; FootprintZ=1;"),
        unit("SCOUT", "BuildCostMetal=100; BuildCostEnergy=600; FootprintX=1; FootprintZ=1;"),
        unit("SLOW", "Builder=1; WorkerTime=60; CanMove=1; MaxVelocity=1; BuildDistance=128; CanCapture=1; FootprintX=1; FootprintZ=1;"),
        unit("GATE", "BuildCostMetal=200000; BuildCostEnergy=2000000; FootprintX=2; FootprintZ=2;"),
    ]);
    // The scout: 600 / 2000 + 100 / 140 + 5 seconds, 180 ticks; three quarters of it at half health,
    // a fifth more with ten kills. What costs as much as a Galactic Gate: a minute, the most
    // (`sim/work_times.rs`; TA's own Gate, half: `land_original_tests.rs`).
    for (name, by, health, kills, ticks) in [
        ("SCOUT", "BUILDER", 100, 0, 180), ("SCOUT", "SLOW", 100, 0, 180), ("SCOUT", "BUILDER", 50, 0, 135),
        ("SCOUT", "BUILDER", 100, 12, 217), ("GATE", "BUILDER", 100, 0, 60 * 30),
    ] {
        let mut sim = sim_of(data.clone(), 2);
        for player in &mut sim.players { player.endless = true; }
        let builder = put(&mut sim, by, 0, 200, true);
        let target = put(&mut sim, name, 1, 280, true);
        let full = sim.unit(target).unwrap().max_health(sim.types.get(sim.types.id(name).unwrap()));
        let u = sim.unit_mut(target).unwrap();
        (u.health, u.kills) = (full * health / 100, kills);
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Capture(target), queue: false }]);
        let mut worked = 0;
        for _ in 0..30 * 600 {
            sim.step(&[]);
            let u = sim.unit(target).unwrap();
            if u.owner == 0 {
                worked += 1;
                break;
            }
            if u.capture_progress() > Fx::ZERO { worked += 1; }
        }
        assert_eq!(sim.unit(target).unwrap().owner, 0, "{name} captured");
        assert_eq!(worked, ticks, "{name} by {by}, {health}% whole, {kills} kills: ticks of work");
    }
}

/// Two sides capturing one unit: when one has it, the other starts over, in the whole time again.
/// (The time was the first one's, and gone with it: the unit was the other's a tick later.)
#[test]
fn a_unit_just_captured_takes_its_next_captor_the_whole_time() {
    let mut sim = sim_of(
        data_of(&[
            unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanCapture=1; FootprintX=1; FootprintZ=1;"),
            unit("SCOUT", "BuildCostMetal=100; BuildCostEnergy=600; FootprintX=1; FootprintZ=1;"),
        ]),
        3,
    );
    let captors = [put(&mut sim, "BUILDER", 0, 200, true), put(&mut sim, "BUILDER", 1, 360, true)];
    let target = put(&mut sim, "SCOUT", 2, 280, true);
    let orders: Vec<Command> = (0..2).map(|k| Command::Order { player: k as u8, units: vec![captors[k]], order: Order::Capture(target), queue: false }).collect();
    sim.step(&orders);
    let mut changes = Vec::new();
    let mut owner = 2;
    for tick in 0..600 {
        sim.step(&[]);
        let now = sim.unit(target).unwrap().owner;
        if now != owner {
            changes.push(tick);
            owner = now;
        }
    }
    assert_eq!(changes.len(), 2, "taken by one, then by the other: {changes:?}");
    // (600 / 2000 + 100 / 140 + 5 seconds: `sim/work_times.rs`.)
    assert!(changes[1] - changes[0] >= 180, "the second capture in its whole time: {changes:?}");
}

/// A captured unit fires as its captor is told to, whatever its old side had told it, and so do what
/// it carries and the unit in its yard; one that fires only when told to (`noautofire`) keeps the
/// order it had.
#[test]
fn a_captured_unit_takes_its_captors_fire_order() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanCapture=1; FootprintX=1; FootprintZ=1;"),
        unit("SCOUT", "StandingFireOrder=2; BuildCostMetal=10; FootprintX=1; FootprintZ=1;"),
        unit("BERTHA", "NoAutoFire=1; StandingFireOrder=2; BuildCostMetal=10; FootprintX=1; FootprintZ=1;"),
        unit("CARRIER", "CanMove=1; TransportCapacity=4; TransportSize=4; BuildCostMetal=10; FootprintX=1; FootprintZ=1;"),
        unit("FACTORY", "Builder=1; WorkerTime=30; BuildDistance=200; BuildCostMetal=10; FootprintX=2; FootprintZ=2;"),
        unit("TANK", "CanMove=1; MaxVelocity=1; BuildTime=100000; BuildCostMetal=10;"),
    ]);
    for (name, captor, had, then) in [("SCOUT", 2, 0, 2), ("SCOUT", 1, 0, 1), ("SCOUT", 0, 2, 0), ("BERTHA", 2, 0, 0), ("BERTHA", 0, 2, 2), ("CARRIER", 2, 0, 2)] {
        let mut sim = sim_of(data.clone(), 2);
        let builder = put(&mut sim, "BUILDER", 0, 200, true);
        let target = put(&mut sim, name, 1, 280, true);
        let mut taken = vec![target];
        if name == "CARRIER" {
            for x in [320, 360] {
                let passenger = put(&mut sim, "SCOUT", 1, x, true);
                sim.attach(target, passenger, None);
                taken.push(passenger);
            }
        }
        sim.unit_mut(builder).unwrap().fire_state = captor;
        for &id in &taken { sim.unit_mut(id).unwrap().fire_state = had; }
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Capture(target), queue: false }]);
        for _ in 0..600 { sim.step(&[]); }
        for id in taken {
            let u = sim.unit(id).unwrap();
            assert_eq!((u.owner, u.fire_state), (0, then), "{name}, told {had}, by one told {captor}");
        }
    }
    let mut sim = sim_of(with_menu(data, "FACTORY", &["TANK"]), 2);
    for player in &mut sim.players { player.endless = true; }
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let factory = put(&mut sim, "FACTORY", 1, 300, true);
    sim.unit_mut(factory).unwrap().in_build_stance = true;
    let tank = sim.types.id("TANK").unwrap();
    sim.step(&[Command::Produce { player: 1, factory, type_id: tank, count: 1 }]);
    sim.step(&[]);
    let frame = sim.unit(factory).unwrap().build.unwrap().target;
    for (id, fire) in [(builder, 1), (factory, 0), (frame, 0)] { sim.unit_mut(id).unwrap().fire_state = fire; }
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Capture(factory), queue: false }]);
    for _ in 0..600 { sim.step(&[]); }
    for id in [factory, frame] {
        let u = sim.unit(id).unwrap();
        assert_eq!((u.owner, u.fire_state), (0, 1), "{}", sim.types.get(u.type_id).name);
    }
}

#[test]
fn fractional_repairs_accumulate_instead_of_rounding_to_zero_forever() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; CanMove=1; MaxVelocity=1; WorkerTime=0.3; BuildDistance=128;"),
        unit("PATIENT", "BuildTime=1000; MaxDamage=1;"),
    ]);
    let mut sim = sim_of(data, 1);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let patient = put(&mut sim, "PATIENT", 0, 280, true);
    sim.unit_mut(patient).unwrap().health = Fx::from_ratio(1, 2);
    let t = sim.types.get(sim.unit(builder).unwrap().type_id).clone();
    let tt = sim.types.get(sim.unit(patient).unwrap().type_id).clone();
    for _ in 0..100 { sim.apply_build_power(builder, &t, patient); }
    let expected = Fx::from_ratio(1, 2) + tt.max_health.share(100 * t.work_rate, tt.build_work);
    assert!(expected > Fx::from_ratio(1, 2));
    assert_eq!(sim.unit(patient).unwrap().health, expected, "sub-precision healing must carry into later ticks");
}

#[test]
fn repair_pads_accumulate_precise_healing_at_the_modified_work_rate() {
    let data = data_of(&[
        unit("PAD", "IsAirBase=1; WorkerTime=0.3; FootprintX=4; FootprintZ=4;"),
        unit("PLANE", "CanFly=1; CanMove=1; MaxVelocity=5; Weapon1=GUN; BuildTime=1000; MaxDamage=1;"),
        weapon_file("GUN", "range=100;"),
    ]);
    let mut sim = sim_of(data, 1);
    let pad = put(&mut sim, "PAD", 0, 300, true);
    let plane = put(&mut sim, "PLANE", 0, 300, true);
    sim.unit_mut(plane).unwrap().health = Fx::from_ratio(1, 2);
    sim.unit_mut(plane).unwrap().landed = true;
    sim.unit_mut(plane).unwrap().air_pad = Some((pad, None));
    sim.grid.rebuild(sim.units.iter().flatten(), &sim.types);
    sim.mutators.build_speed = 2;
    let t = sim.types.by_name("PAD").unwrap().clone();
    let pt = sim.types.by_name("PLANE").unwrap().clone();
    for tick in 0..100 { sim.tick = tick * 5; sim.update_air_base(pad, &t); }
    let expected = Fx::from_ratio(1, 2) + pt.max_health.share(t.work_rate * 2 * 5 * 100, pt.build_work);
    assert_eq!(sim.unit(plane).unwrap().health, expected);
}

#[test]
fn work_beams_stop_while_approaching_after_a_target_leaves_range() {
    for action in 0..4 {
        let mut sim = yard("0.3");
        let builder = put(&mut sim, "BUILDER", 0, 200, true);
        let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(280, 60, 300), 0).unwrap();
        // (Taking one of its own apart: a unit with metal to it, else it is gone at once.)
        let target = put(&mut sim, if action == 3 { "FRAME" } else { "BUILDER" }, if action == 2 { 1 } else { 0 }, 280, true);
        let order = match action { 0 => Order::Reclaim(wreck), 1 => Order::Resurrect(wreck), 2 => Order::Capture(target), _ => Order::ReclaimUnit(target) };
        sim.step(&[Command::Order { player: 0, units: vec![builder], order, queue: false }]);
        sim.step(&[]);
        assert!(sim.unit(builder).unwrap().in_build_stance, "job starts (action {action})");
        sim.unit_mut(builder).unwrap().pos.x = Fx::from_int(800);
        sim.step(&[]);
        let u = sim.unit(builder).unwrap();
        assert!(!u.in_build_stance && u.build.is_none(), "leaving range ends the old beam before approaching (action {action})");
    }
}

#[test]
fn cancelled_work_does_not_keep_walking_to_the_old_target() {
    for action in 0..5 {
        let mut sim = yard("30");
        sim.los_enabled = false;
        let builder = put(&mut sim, "BUILDER", 0, 100, true);
        let target = put(&mut sim, "BUILDER", if action == 4 { 1 } else { 0 }, 800, true);
        sim.unit_mut(target).unwrap().health = Fx::from_int(500);
        let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(800, 60, 300), 0).unwrap();
        let order = match action { 0 => Order::Reclaim(wreck), 1 => Order::Resurrect(wreck), 2 => Order::ReclaimUnit(target), 3 => Order::Repair(target), _ => Order::Capture(target) };
        sim.step(&[Command::Order { player: 0, units: vec![builder], order, queue: false }]);
        assert!(sim.unit(builder).unwrap().path_goal.is_some(), "approach starts (action {action})");
        match action { 0 | 1 => sim.remove_feature(wreck, true), 3 => sim.unit_mut(target).unwrap().health = Fx::from_int(1000), _ => sim.remove_unit(target) }
        sim.step(&[]);
        let u = sim.unit(builder).unwrap();
        assert!(u.orders.is_empty() && u.path_goal.is_none(), "completed/invalid work must clear its old approach (action {action})");
    }
}

#[test]
fn construction_checksums_include_exact_work_and_feature_progress() {
    let mut sim = yard("300");
    let frame = put(&mut sim, "FRAME", 0, 280, false);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(400, 60, 300), 0).unwrap();
    let checksum = sim.checksum();
    for field in 0..5 {
        let mut changed = sim.clone();
        match field {
            0 => { let total = changed.types.by_name("FRAME").unwrap().build_work; changed.unit_mut(frame).unwrap().set_build_work(1, total); }
            1 => changed.features[wreck].reclaim_work = 1,
            2 => changed.features[wreck].resurrect_work = 1,
            3 => changed.unit_mut(frame).unwrap().finished = true,
            _ => changed.unit_mut(frame).unwrap().taken_apart_at = Some(1),
        }
        assert_ne!(changed.checksum(), checksum, "construction divergence must be visible in lockstep (field {field})");
    }
}

#[test]
fn construction_checksums_include_queue_contents_jobs_and_next_demand() {
    let mut sim = sim_of(construction_data(), 1);
    let factory = put(&mut sim, "FACTORY", 0, 300, true);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = put(&mut sim, "BUILDING", 0, 380, false);
    let other = put(&mut sim, "BUILDING", 0, 450, false);
    let tank = sim.types.id("TANK").unwrap();
    let alternate = sim.types.id("OTHER").unwrap();
    sim.unit_mut(factory).unwrap().factory_queue.push_back(tank);
    sim.unit_mut(factory).unwrap().rally.push(Order::Move(FxVec3::from_ints(600, 60, 300)));
    sim.give_orders(builder, [Order::Repair(frame)]);
    sim.unit_mut(builder).unwrap().build = Some(BuildJob { target: frame, started: true });
    let checksum = sim.checksum();
    for field in 0..7 {
        let mut changed = sim.clone();
        match field {
            0 => changed.unit_mut(factory).unwrap().factory_queue[0] = alternate,
            1 => changed.unit_mut(factory).unwrap().rally[0] = Order::Move(FxVec3::from_ints(700, 60, 300)),
            2 => changed.unit_mut(builder).unwrap().orders[0] = Order::Repair(other),
            3 => changed.unit_mut(builder).unwrap().build.as_mut().unwrap().target = other,
            4 => changed.unit_mut(builder).unwrap().build.as_mut().unwrap().started = false,
            5 => changed.unit_mut(frame).unwrap().repair_work = 1,
            _ => changed.players[0].economy.energy_demand_next += Fx::ONE,
        }
        assert_ne!(changed.checksum(), checksum, "same-length queues and future work state must be hashed (field {field})");
    }
}

#[test]
fn an_in_progress_construction_snapshot_continues_identically() {
    let mut sim = yard("30");
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(10000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let helper = put(&mut sim, "BUILDER", 0, 360, true);
    let frame = put(&mut sim, "FRAME", 0, 280, false);
    let wreck = sim.place_feature("FRAME_DEAD", FxVec3::from_ints(440, 60, 300), 0).unwrap();
    sim.step(&[
        Command::Order { player: 0, units: vec![builder], order: Order::Repair(frame), queue: false },
        Command::Order { player: 0, units: vec![helper], order: Order::Resurrect(wreck), queue: false },
    ]);
    for _ in 0..12 { sim.step(&[]); }
    assert!(sim.unit(frame).unwrap().build_work > 0 && !sim.unit(frame).unwrap().is_complete());
    assert!(sim.features[wreck].resurrect_work > 0 && sim.features[wreck].alive);
    let mut restored = sim.clone();
    for _ in 0..60 {
        sim.step(&[]);
        restored.step(&[]);
        assert_eq!(sim.checksum(), restored.checksum());
    }
    assert!(sim.unit(frame).unwrap().is_complete());
    assert!(!sim.features[wreck].alive);
}

/// One of a side's constructors taking a building apart and another sent to repair it, as the
/// skirmish AI's extractor upgrades had it (TA: Enhanced's fast AI constructors on Coast To
/// Coast): `reclaimer` takes `target` apart, `helper` (far faster) is told to repair it once
/// the reclaim has begun.
fn taking_apart(sim: &mut Sim) -> (UnitId, UnitId, UnitId) {
    let target = put(sim, "TOWER", 0, 300, true);
    let reclaimer = put(sim, "RECLAIMER", 0, 200, true);
    let helper = put(sim, "HELPER", 0, 400, true);
    sim.take_events();
    (target, reclaimer, helper)
}

fn reclaim_data() -> GameData {
    data_of(&[
        unit("RECLAIMER", "Builder=1; WorkerTime=100; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; FootprintX=1; FootprintZ=1;"),
        unit("WALKER", "CanMove=1; MaxVelocity=1; Acceleration=0.5; BrakeRate=0.5; TurnRate=900; BuildTime=600; BuildCostMetal=60; MaxDamage=500; FootprintX=1; FootprintZ=1;"),
        unit("HELPER", "Builder=1; WorkerTime=1000; CanMove=1; MaxVelocity=1; BuildDistance=128; FootprintX=1; FootprintZ=1;"),
        // (Switched on and set to hold fire as it is finished: TA's extractors, Big Bertha.)
        unit("TOWER", "BuildTime=600; BuildCostMetal=60; BuildCostEnergy=600; FootprintX=2; FootprintZ=2; OnOffable=1; ActivateWhenBuilt=1; Weapon1=SHELL; NoAutoFire=1;"),
        ("weapons/shell.tdf".into(), "[SHELL] { range=500; reloadtime=1; damage { default=10; } }".into()),
    ])
}

fn completions(sim: &mut Sim, of: UnitId) -> usize {
    sim.take_events().iter().filter(|e| matches!(e, SimEvent::UnitCompleted { id, .. } if *id == of)).count()
}

/// A unit is finished once: work on one its own side is taking apart mends it and no more, as
/// TA's repair does, and the reclaim goes on to the end, its metal back and nothing paid. (It
/// was built back up and finished again every tick, and taken apart again the next, for ever:
/// thousands of `UnitCompleted`, each counted as built and switched on again.)
#[test]
fn a_unit_taken_apart_while_another_builder_repairs_it_is_finished_once() {
    let mut sim = sim_of(reclaim_data(), 1);
    sim.set_starting_resources(0, Fx::from_int(500), Fx::from_int(5000));
    let (target, reclaimer, helper) = taking_apart(&mut sim);
    let (metal, energy) = (sim.players[0].economy.metal, sim.players[0].economy.energy);
    let tt = sim.types.get(sim.unit(target).unwrap().type_id).clone();
    let cost = tt.cost_metal.share(tt.build_work, tt.build_work);
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::ReclaimUnit(target), queue: false }]);
    let mut finished = completions(&mut sim, target);
    let mut ticks = 0;
    while sim.unit(target).is_some_and(|u| u.is_complete()) && ticks < 120 {
        sim.step(&[]);
        finished += completions(&mut sim, target);
        ticks += 1;
    }
    assert!(sim.unit(target).is_some_and(|u| !u.is_complete() && sim.being_taken_apart(u)), "the reclaim has begun");
    // Work put into it (as a guard's or a patrol's help comes): mended, not built back up.
    let (work, ht) = (sim.unit(target).unwrap().build_work, sim.types.get(sim.unit(helper).unwrap().type_id).clone());
    sim.apply_build_power(helper, &ht, target);
    assert_eq!(sim.unit(target).unwrap().build_work, work, "not built back up");
    sim.step(&[Command::Order { player: 0, units: vec![helper], order: Order::Repair(target), queue: false }]);
    finished += completions(&mut sim, target);
    for _ in 0..600 {
        if sim.unit(target).is_none() {
            break;
        }
        sim.step(&[]);
        finished += completions(&mut sim, target);
    }
    assert_eq!(finished, 0, "finished once, as it was put down: never again");
    assert!(sim.unit(target).is_none(), "taken apart to the end, not undone by the repair");
    assert_eq!(sim.players[0].stats.built, 0, "nothing counted as built");
    let e = &sim.players[0].economy;
    assert_eq!((e.metal, e.energy), (metal + cost, energy), "its metal back, the repair free");
}

/// One left part taken apart (its reclaimer stopped) is whole again a second later, free: its
/// metal was never paid out, so nothing is paid back. It is not finished a second time (no
/// `UnitCompleted`, not switched back on nor set to hold fire again: the player switched it off
/// and set it to fire at will), and it takes orders again. (It stood as a frame refusing every
/// order until a builder built it back up, at a build's price.)
#[test]
fn a_unit_left_part_taken_apart_is_whole_again_and_free() {
    let mut sim = sim_of(reclaim_data(), 1);
    sim.set_starting_resources(0, Fx::from_int(500), Fx::from_int(5000));
    let (target, reclaimer, _) = taking_apart(&mut sim);
    assert!(sim.unit(target).is_some_and(|u| u.finished && u.activated && u.fire_state == 0), "switched on and holding fire as finished");
    // (Built for less, by adjacency: what that spared stays its own once it is whole again.)
    let saved = Fx::from_int(12);
    sim.unit_mut(target).unwrap().metal_saved = saved;
    sim.step(&[
        Command::SetActive { player: 0, units: vec![target], on: false },
        Command::SetStates { player: 0, units: vec![target], fire: Some(2), movement: None },
        Command::Order { player: 0, units: vec![reclaimer], order: Order::ReclaimUnit(target), queue: false },
    ]);
    let total = sim.types.get(sim.unit(target).unwrap().type_id).build_work;
    for _ in 0..300 {
        if sim.unit(target).is_some_and(|u| u.build_work <= total / 2) {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(target).is_some_and(|u| u.build_work <= total / 2), "half taken apart");
    let (metal, energy) = (sim.players[0].economy.metal, sim.players[0].economy.energy);
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::Stop, queue: false }]);
    assert!(sim.unit(target).is_some_and(|u| !u.is_complete()), "still in parts the moment it is let go");
    let mut finished = 0;
    for _ in 0..TICKS_PER_SECOND {
        sim.step(&[]);
        finished += completions(&mut sim, target);
    }
    let u = sim.unit(target).unwrap();
    assert!(u.is_complete() && u.taken_apart_at.is_none() && u.reclaim_owed == Fx::ZERO, "whole again a second later");
    assert_eq!(finished, 0, "whole again, not finished again");
    assert_eq!((u.activated, u.fire_state), (false, 2), "as the player left it");
    // (To within the rounding of the share taken off with each tick's work: thousandths.)
    assert!((u.metal_saved.0 - saved.0).abs() <= Fx::ONE.0 / 100, "what adjacency spared it kept: {} of {saved}", u.metal_saved);
    assert_eq!(sim.players[0].stats.built, 0);
    // (Nothing came in for the half taken apart, so nothing goes out for it either: what the
    // economy did meanwhile is its income alone.)
    let e = &sim.players[0].economy;
    assert!(e.metal >= metal && e.energy >= energy, "free: {} {} from {metal} {energy}", e.metal, e.energy);
}

/// An order to one of ours its own builders are taking apart lets it go at once: the reclaim
/// is given up, it is whole again, and it carries the order out. (Taken apart, it refused every
/// order: a constructor reclaimed and then told to build stood frozen.)
#[test]
fn an_order_to_a_unit_being_taken_apart_lets_it_go() {
    let mut sim = sim_of(reclaim_data(), 1);
    sim.set_starting_resources(0, Fx::from_int(500), Fx::from_int(5000));
    let (_, reclaimer, _) = taking_apart(&mut sim);
    let walker = put(&mut sim, "WALKER", 0, 260, true);
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::ReclaimUnit(walker), queue: false }]);
    for _ in 0..120 {
        if sim.unit(walker).is_some_and(|u| !u.is_complete()) {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(walker).is_some_and(|u| sim.being_taken_apart(u)), "the reclaim has begun");
    let from = sim.unit(walker).unwrap().pos;
    let to = from + FxVec3::from_ints(0, 0, 200);
    sim.step(&[Command::Order { player: 0, units: vec![walker], order: Order::Move(to), queue: false }]);
    let u = sim.unit(walker).unwrap();
    assert!(u.is_complete() && !sim.being_taken_apart(u), "whole again at once");
    assert!(matches!(u.orders.front(), Some(Order::Move(_))), "and it takes the order: {:?}", u.orders);
    assert!(!sim.unit(reclaimer).unwrap().orders.contains(&Order::ReclaimUnit(walker)), "its reclaimer has let it go");
    for _ in 0..90 {
        sim.step(&[]);
    }
    let u = sim.unit(walker).unwrap();
    assert!(u.is_complete() && (u.pos - from).length() > Fx::from_int(20), "and goes: {:?} from {:?}", u.pos, from);
}

/// A patrolling constructor passes over a building its side is taking apart (work on it would
/// only mend what is left), and helps with one left part taken apart.
#[test]
fn patrolling_builders_leave_a_building_being_taken_apart_alone() {
    let mut sim = sim_of(reclaim_data(), 1);
    sim.set_starting_resources(0, Fx::from_int(500), Fx::from_int(5000));
    let (target, reclaimer, helper) = taking_apart(&mut sim);
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::ReclaimUnit(target), queue: false }]);
    for _ in 0..60 {
        sim.step(&[]);
    }
    assert!(sim.unit(target).is_some_and(|u| sim.being_taken_apart(u)));
    let t = sim.types.get(sim.unit(helper).unwrap().type_id).clone();
    assert_eq!(sim.patrol_work(helper, &t), None, "nothing to do for it");
    sim.step(&[Command::Order { player: 0, units: vec![reclaimer], order: Order::Stop, queue: false }]);
    for _ in 0..TICKS_PER_SECOND {
        sim.step(&[]);
    }
    assert_eq!(sim.patrol_work(helper, &t), Some(Order::Repair(target)), "built back up once left");
}

/// Construction left with nobody at it un-builds after a while (ten seconds), its metal coming
/// back as the work goes (its energy does not), and is gone when nothing of it is left: a whole
/// frame in a hundred seconds, one half built in fifty.
#[test]
fn abandoned_construction_un_builds_and_gives_its_metal_back() {
    let mut sim = yard("300");
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(100000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let pos = FxVec3::from_ints(280, 60, 300);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: sim.types.id("FRAME").unwrap(), pos }, queue: false }]);
    // Half built (BuildTime 30, WorkerTime 300: the whole of it in three ticks of work, so a few
    // ticks for the builder to get going and one of work), then left.
    let frame = (0..120).find_map(|_| {
        sim.step(&[]);
        sim.units.iter().flatten().find(|u| u.type_id == sim.types.id("FRAME").unwrap() && u.build_work > 0).map(|u| u.id)
    }).expect("the builder gets to work");
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
    let (work, total) = { let u = sim.unit(frame).unwrap(); (u.build_work, sim.unit_type(u).build_work) };
    assert!(work > 0 && work < total, "part built: {work} of {total}");
    let metal_left = sim.players[0].economy.metal;
    let spent = sim.unit_type(sim.unit(frame).unwrap()).cost_metal.share(work, total);
    let energy = sim.players[0].economy.energy;
    for _ in 0..(super::FRAME_GRACE - 2) { sim.step(&[]); }
    assert_eq!(sim.unit(frame).unwrap().build_work, work, "it stands as it was for a while");
    let mut gone_at = None;
    for t in 0..(super::FRAME_DECAY + 60) {
        sim.step(&[]);
        if sim.unit(frame).is_none() {
            gone_at = Some(t);
            break;
        }
    }
    let gone_at = gone_at.expect("and then it un-builds and is gone");
    let expected = super::FRAME_DECAY * work / total;
    assert!(gone_at.abs_diff(expected) <= 8, "in the time its share of a whole frame's takes: {gone_at} ticks, {expected} expected");
    let back = sim.players[0].economy.metal - metal_left;
    assert!((back - spent).abs() <= Fx::from_ratio(1, 100), "the metal it took comes back: {back:?} of {spent:?}");
    assert!(sim.players[0].economy.energy >= energy, "its energy does not");
    assert!(sim.features.iter().all(|f| !f.alive), "no wreck");
}

/// A frame its side began taking apart and then left: what the reclaiming took off it, paid only
/// when a reclaim is done, comes back with the rest when it un-builds (nothing of it is lost).
#[test]
fn a_frame_partly_reclaimed_then_left_gives_back_all_it_took() {
    let mut sim = yard("300");
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(100000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let pos = FxVec3::from_ints(280, 60, 300);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: sim.types.id("FRAME").unwrap(), pos }, queue: false }]);
    let frame = (0..120).find_map(|_| {
        sim.step(&[]);
        sim.units.iter().flatten().find(|u| u.type_id == sim.types.id("FRAME").unwrap() && u.build_work > 0).map(|u| u.id)
    }).expect("the builder gets to work");
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
    let (work, total) = { let u = sim.unit(frame).unwrap(); (u.build_work, sim.unit_type(u).build_work) };
    let spent = sim.unit_type(sim.unit(frame).unwrap()).cost_metal.share(work, total);
    let metal_left = sim.players[0].economy.metal;
    // Taken apart a while, then left.
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(frame), queue: false }]);
    for _ in 0..30 { sim.step(&[]); }
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
    let now = sim.unit(frame).unwrap().build_work;
    assert!(now < work && now > 0, "partly taken apart: {now} of {work}");
    assert_eq!(sim.players[0].economy.metal, metal_left, "nothing paid for a reclaim not done");
    for _ in 0..(super::FRAME_GRACE + super::FRAME_DECAY + 60) {
        sim.step(&[]);
        if sim.unit(frame).is_none() { break; }
    }
    assert!(sim.unit(frame).is_none(), "it un-builds and is gone");
    let back = sim.players[0].economy.metal - metal_left;
    assert!((back - spent).abs() <= Fx::from_ratio(1, 100), "all the metal it took comes back: {back:?} of {spent:?}");
}

/// A frame set down and left before any work went into it goes once the while is up; one a scene
/// or a mission placed unfinished, which nobody worked on, stays; one a builder comes back to
/// stops un-building.
#[test]
fn frames_set_down_and_left_go_while_placed_ones_and_tended_ones_stay() {
    let mut sim = yard("300");
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let placed = put(&mut sim, "FRAME", 0, 600, false);
    let pos = FxVec3::from_ints(280, 60, 300);
    let frame_type = sim.types.id("FRAME").unwrap();
    // No metal: the builder sets the frame down but cannot put work into it.
    sim.players[0].economy.metal = Fx::ZERO;
    sim.players[0].economy.metal_capacity = Fx::ZERO;
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: frame_type, pos }, queue: false }]);
    let frame = (0..120).find_map(|_| {
        sim.step(&[]);
        sim.units.iter().flatten().find(|u| u.type_id == frame_type && u.id != placed).map(|u| u.id)
    }).expect("the builder sets it down");
    for _ in 0..120 { sim.step(&[]); }
    assert!(sim.unit(frame).is_some() && sim.unit(frame).unwrap().build_work == 0, "tended while the builder waits for metal, at nothing");
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
    for _ in 0..(super::FRAME_GRACE + 2) { sim.step(&[]); }
    assert!(sim.unit(frame).is_none(), "left at nothing: gone once the while is up");
    for _ in 0..(super::FRAME_DECAY + 60) { sim.step(&[]); }
    assert!(sim.unit(placed).is_some(), "placed unfinished and never worked on: it stays");
}

/// A frame its builder has in hand stays however long the builder takes to put work into it: a
/// builder slow on its feet, sent to build where it stands, sets the frame down round itself and
/// steps off it (`Sim::step_aside`), which takes it longer than the while; the frame is still
/// there when it gets to work, and is finished. (Taken away under it, the builder's order was
/// taken for done and the building never built.)
#[test]
fn a_frame_its_builder_has_in_hand_stays_while_it_steps_off_the_site() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=0.2; Acceleration=0.05; BrakeRate=0.05; TurnRate=2000; BuildDistance=128; FootprintX=1; FootprintZ=1;"),
        unit("HALL", "BuildTime=300; BuildCostMetal=10; BuildCostEnergy=10; FootprintX=8; FootprintZ=8;"),
    ]);
    let mut sim = sim_of(with_menu(data, "BUILDER", &["HALL"]), 2);
    for player in &mut sim.players { player.endless = true; }
    let hall = sim.types.id("HALL").unwrap();
    let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    let site = sim.snap_to_grid(hall, FxVec3::from_ints(400, 60, 400));
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: hall, pos: site }, queue: false }]);
    let mut first_work = None;
    for tick in 0..60 * 30 {
        sim.step(&[]);
        if first_work.is_none() && sim.units().any(|u| u.type_id == hall && u.build_work > 0) {
            first_work = Some(tick);
        }
        if sim.unit(builder).unwrap().orders.is_empty() { break; }
    }
    let first_work = first_work.expect("the builder gets to work on it");
    assert!(first_work > super::FRAME_GRACE, "it was longer than the while stepping off the site: {first_work} ticks");
    assert!(sim.units().any(|u| u.type_id == hall && u.is_complete()), "and the building is finished");
}

/// An enemy's frame taken apart gives back what went into it: one half built, half its metal (its
/// hull is as far along as its building, and the metal comes with the hull taken).
#[test]
fn an_enemy_frame_taken_apart_gives_back_what_went_into_it() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; SightDistance=400; FootprintX=1; FootprintZ=1;"),
        unit("SOLAR", "BuildTime=2495; BuildCostMetal=100; BuildCostEnergy=760; MaxDamage=1000; FootprintX=2; FootprintZ=2;"),
    ]);
    let mut sim = sim_of(with_menu(data, "BUILDER", &["SOLAR"]), 2);
    sim.set_starting_resources(0, Fx::ZERO, Fx::from_int(1000));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = put(&mut sim, "SOLAR", 1, 280, false);
    let tt = sim.types.get(sim.unit(frame).unwrap().type_id).clone();
    if let Some(u) = sim.unit_mut(frame) {
        u.set_build_work(tt.build_work / 2, tt.build_work);
        u.health = u.max_health(&tt) / 2;
    }
    sim.step(&[]);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(frame), queue: false }]);
    for _ in 0..900 {
        if sim.unit(frame).is_none() {
            break;
        }
        sim.step(&[]);
    }
    assert!(sim.unit(frame).is_none(), "taken apart");
    let back = sim.players[0].economy.metal;
    assert!((back - Fx::from_int(50)).abs() <= Fx::ONE, "half built, half its metal: {back:?}");
}

/// Taking one of its own units apart goes at TA's pace, by the unit's metal: a metal maker, which
/// costs none (it counts as ten), in a moment; a unit of 100 metal in 10.7 times that / the builder's
/// build power (300: about three and a half seconds).
#[test]
fn reclaiming_a_unit_takes_as_long_as_its_metal_says() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; FootprintX=1; FootprintZ=1;"),
        unit("MAKER", "BuildTime=2605; BuildCostMetal=0; BuildCostEnergy=687; FootprintX=2; FootprintZ=2;"),
        unit("SOLAR", "BuildTime=2495; BuildCostMetal=100; BuildCostEnergy=760; FootprintX=2; FootprintZ=2;"),
    ]);
    let mut sim = sim_of(with_menu(data, "BUILDER", &["MAKER", "SOLAR"]), 2);
    for player in &mut sim.players { player.endless = true; }
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let maker = put(&mut sim, "MAKER", 0, 280, true);
    let solar = sim.spawn_unit(sim.types.id("SOLAR").unwrap(), 0, FxVec3::from_ints(200, 60, 390), 0, true).unwrap();
    let ticks = |sim: &mut Sim, target: UnitId| {
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(target), queue: false }]);
        let mut working = None;
        for t in 0..900u64 {
            sim.step(&[]);
            if working.is_none() && sim.unit(target).is_some_and(|u| !u.is_complete()) {
                working = Some(t);
            }
            if sim.unit(target).is_none() {
                return t - working.unwrap_or(t);
            }
        }
        panic!("never taken apart");
    };
    assert!(ticks(&mut sim, maker) <= 12, "a metal maker costs no metal: gone in a moment");
    let solar_ticks = ticks(&mut sim, solar);
    let expected = 100 * 320 / 300;
    assert!(solar_ticks.abs_diff(expected) <= 6, "100 metal: {solar_ticks} ticks, {expected} expected");
}

/// A mod's rock of any worth takes its time: twenty thousand million metal, more ticks times ticks
/// than the work counts up to, is not gone in a moment.
#[test]
fn a_rock_beyond_counting_is_not_reclaimed_at_once() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; FootprintX=1; FootprintZ=1;"),
        ("features/all/rock.tdf".into(), "[ROCK] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; metal=20000000000; damage=1000; }".into()),
    ]);
    let mut sim = sim_of(data, 1);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let rock = sim.place_feature("ROCK", FxVec3::from_ints(250, 60, 300), 0).unwrap();
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Reclaim(rock), queue: false }]);
    for _ in 0..600 { sim.step(&[]); }
    let f = &sim.features[rock];
    assert!(f.alive && f.reclaim_work > 0 && f.reclaimed < Fx::HALF, "alive {}, {:?} of it", f.alive, f.reclaimed);
}

#[test]
fn reclaiming_pays_when_it_is_done_not_as_the_work_goes() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; FootprintX=1; FootprintZ=1;"),
        unit("SOLAR", "BuildTime=2495; BuildCostMetal=100; BuildCostEnergy=760; FootprintX=2; FootprintZ=2;"),
        ("features/all/rock.tdf".into(), "[ROCK] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; metal=60; damage=1000; }".into()),
    ]);
    let mut sim = sim_of(with_menu(data, "BUILDER", &["SOLAR"]), 1);
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    sim.set_starting_resources(0, Fx::ZERO, Fx::ZERO);
    let metal = |sim: &Sim| sim.players[0].economy.metal;
    // A rock: nothing while it is reclaimed, its 60 metal when it is gone.
    let rock = sim.place_feature("ROCK", FxVec3::from_ints(250, 60, 300), 0).unwrap();
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Reclaim(rock), queue: false }]);
    let mut ticks = 0;
    while sim.features[rock].alive && ticks < 900 {
        assert_eq!(metal(&sim), Fx::ZERO, "nothing paid while the work goes");
        sim.step(&[]);
        ticks += 1;
    }
    assert!(!sim.features[rock].alive && ticks > 10, "reclaimed, over {ticks} ticks");
    assert_eq!(metal(&sim), Fx::from_int(60), "the whole of it at the end");
    // One of our own buildings, taken apart in two goes: nothing until it is gone, then all of
    // its 100 metal.
    sim.players[0].economy.metal = Fx::ZERO;
    let solar = put(&mut sim, "SOLAR", 0, 300, true);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(solar), queue: false }]);
    while sim.unit(solar).is_some_and(|u| u.build_progress > Fx::HALF) { sim.step(&[]); }
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
    for _ in 0..10 { sim.step(&[]); }
    assert!(sim.unit(solar).is_some_and(|u| u.build_progress <= Fx::HALF && u.build_progress > Fx::ZERO), "left half taken apart");
    assert_eq!(metal(&sim), Fx::ZERO, "nothing for half of it");
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::ReclaimUnit(solar), queue: false }]);
    for _ in 0..900 {
        if sim.unit(solar).is_none() { break; }
        assert_eq!(metal(&sim), Fx::ZERO, "nothing while it is taken apart");
        sim.step(&[]);
    }
    assert!(sim.unit(solar).is_none(), "gone");
    assert_eq!(metal(&sim), Fx::from_int(100), "all of its metal when it is gone");
}

/// A builder's script as Total Mayhem's advanced construction kbots have it (`ARMACK.bos`): the
/// nano arm goes out as a job starts, raising the build stance, unless it is out already; after a
/// job it stays out five seconds and comes in, dropping the stance, only if no new job came.
fn arm_stays_out_script() -> crate::cob::CobProgram {
    use crate::host::value::IN_BUILD_STANCE;
    use ta_formats::cob::{CobFunction, CobScript, op};
    // (Statics: 0 the arm out, 1 a job asked for.)
    let mut s = CobScript { static_var_count: 2, ..Default::default() };
    let stance = |code: &mut Vec<u32>, to: u32| code.extend([op::PUSH_CONSTANT, IN_BUILD_STANCE as u32, op::PUSH_CONSTANT, to, op::SET_VALUE]);
    let ret = |code: &mut Vec<u32>| code.extend([op::PUSH_CONSTANT, 0, op::RETURN]);
    s.functions.push(CobFunction { name: "StartBuilding".into(), offset: s.code.len() as u32 });
    s.code.extend([op::PUSH_CONSTANT, 1, op::POP_STATIC, 1, op::PUSH_STATIC, 0, op::JUMP_IF_FALSE, 0]);
    let out = s.code.len() - 1;
    ret(&mut s.code);
    s.code[out] = s.code.len() as u32;
    stance(&mut s.code, 1);
    s.code.extend([op::PUSH_CONSTANT, 1, op::POP_STATIC, 0]);
    ret(&mut s.code);
    s.functions.push(CobFunction { name: "StopBuilding".into(), offset: s.code.len() as u32 });
    s.code.extend([op::PUSH_CONSTANT, 0, op::POP_STATIC, 1, op::PUSH_CONSTANT, 5000, op::SLEEP, op::PUSH_STATIC, 1, op::JUMP_IF_FALSE, 0]);
    let fold = s.code.len() - 1;
    ret(&mut s.code);
    s.code[fold] = s.code.len() as u32;
    stance(&mut s.code, 0);
    s.code.extend([op::PUSH_CONSTANT, 0, op::POP_STATIC, 0]);
    ret(&mut s.code);
    crate::cob::CobProgram::new(s, &[])
}

/// The build stance is the builder's script's, as in TA: a building ordered while the arm of a
/// Total Mayhem construction kbot is still out from the last job is built at once, its stance as
/// the script left it. (The game dropped the stance as each job ended; the script, its arm still
/// out, did not raise it again, and the kbot stood at the next building until its arm came in.)
#[test]
fn a_builder_whose_arm_is_still_out_builds_the_next_job_at_once() {
    let mut sim = yard("300");
    sim.set_starting_resources(0, Fx::from_int(10000), Fx::from_int(100000));
    let kind = sim.types.id("BUILDER").unwrap();
    std::sync::Arc::get_mut(&mut sim.types).unwrap().types[kind].script = Some(std::sync::Arc::new(arm_stays_out_script()));
    let builder = put(&mut sim, "BUILDER", 0, 200, true);
    let frame = sim.types.id("FRAME").unwrap();
    let order = |pos: FxVec3| Command::Order { player: 0, units: vec![builder], order: Order::Build { type_id: frame, pos }, queue: false };
    let finished = |sim: &Sim| sim.units().filter(|u| u.type_id == frame && u.is_complete()).count();
    sim.step(&[order(FxVec3::from_ints(280, 60, 300))]);
    assert!((0..300).any(|_| {
        sim.step(&[]);
        finished(&sim) == 1
    }), "the first is built");
    // At once, the arm still out (it stays out five seconds).
    sim.step(&[order(FxVec3::from_ints(280, 60, 360))]);
    let at = (0..60).find(|_| {
        sim.step(&[]);
        sim.units().any(|u| u.type_id == frame && !u.is_complete() && u.build_work > 0)
    });
    assert!(at.is_some(), "the next is built at once, without waiting for the arm to come in and go out again");
    assert!((0..300).any(|_| {
        sim.step(&[]);
        finished(&sim) == 2
    }), "and finished");
    // Five seconds after its last job, with none since, the arm comes in and the stance drops.
    assert!(sim.unit(builder).unwrap().in_build_stance, "the stance stays raised while the arm is out");
    for _ in 0..(6 * TICKS_PER_SECOND) {
        sim.step(&[]);
    }
    assert!(!sim.unit(builder).unwrap().in_build_stance, "and drops as the script takes the arm in");
}

/// A unit built in the field by a mobile builder (Forged Alliance's engineers put up their
/// experimentals so): one frame, worked on till it is finished. A mobile unit takes no cells, so
/// the builder found no frame on the site whenever it lost hold of the one it had (the frame pushed
/// out of its reach) and laid another there, again and again: twenty piled on one site, each left
/// to un-build.
#[test]
fn a_unit_built_in_the_field_is_one_frame_however_it_is_jostled() {
    let data = data_of(&[
        unit("ENGINEER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=32768; BuildDistance=96; FootprintX=2; FootprintZ=2;"),
        unit("WALKER", "CanMove=1; MaxVelocity=1; BuildTime=300; BuildCostMetal=100; FootprintX=4; FootprintZ=4;"),
    ]);
    let mut sim = sim_of(with_menu(data, "ENGINEER", &["WALKER"]), 1);
    sim.players[0].endless = true;
    sim.set_starting_resources(0, Fx::from_int(100_000), Fx::from_int(100_000));
    let walker = sim.types.id("WALKER").unwrap();
    let engineer = sim.spawn_unit(sim.types.id("ENGINEER").unwrap(), 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    let site = FxVec3::from_ints(420, 60, 300);
    sim.step(&[Command::Order { player: 0, units: vec![engineer], order: Order::Build { type_id: walker, pos: site }, queue: false }]);
    let mut frames = std::collections::BTreeSet::new();
    for tick in 0..30 * 30 {
        // (The frame shoved off the site now and then, further than the builder reaches from
        // where it stands: as a crowd's pushing does.)
        let frame = sim.units().find(|u| u.type_id == walker && !u.is_complete()).map(|u| u.id);
        if tick % 60 == 30 && let Some(f) = frame {
            sim.unit_mut(f).unwrap().pos.x += Fx::from_int(48);
        }
        sim.step(&[]);
        frames.extend(sim.units().filter(|u| u.type_id == walker).map(|u| u.id));
        if sim.units().any(|u| u.type_id == walker && u.is_complete()) {
            break;
        }
    }
    assert!(sim.units().any(|u| u.type_id == walker && u.is_complete()), "the unit was finished");
    assert_eq!(frames.len(), 1, "one frame, not a pile of them: {frames:?}");
}

/// Two constructors told to build the same mobile unit at two sites near each other build two
/// units: a frame laid for one site is that order's, not the other's (the second took up the
/// first's frame, both orders ended with it, and one unit was built for two). Two told to build
/// at one site build one unit together.
#[test]
fn units_built_in_the_field_at_two_sites_are_two_units_and_at_one_site_one() {
    let data = data_of(&[
        unit("ENGINEER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=32768; BuildDistance=96; FootprintX=2; FootprintZ=2;"),
        unit("WALKER", "CanMove=1; MaxVelocity=1; BuildTime=600; BuildCostMetal=100; FootprintX=4; FootprintZ=4;"),
    ]);
    let data = with_menu(data, "ENGINEER", &["WALKER"]);
    let run = |sites: [FxVec3; 2]| {
        let mut sim = sim_of(data.clone(), 1);
        sim.players[0].endless = true;
        sim.set_starting_resources(0, Fx::from_int(100_000), Fx::from_int(100_000));
        let walker = sim.types.id("WALKER").unwrap();
        let engineer = sim.types.id("ENGINEER").unwrap();
        let builders: Vec<UnitId> = [300, 380].iter().map(|&z| sim.spawn_unit(engineer, 0, FxVec3::from_ints(300, 60, z), 0, true).unwrap()).collect();
        let mut orders: Vec<Command> = builders.iter().zip(sites).map(|(&b, pos)| Command::Order { player: 0, units: vec![b], order: Order::Build { type_id: walker, pos }, queue: false }).collect();
        // (The second told a second later, the first's frame laid by then: on the same tick each
        // laid its own, whatever the sites.)
        let second = orders.pop().unwrap();
        sim.step(&orders);
        for _ in 0..30 {
            sim.step(&[]);
        }
        sim.step(&[second]);
        let mut frames = std::collections::BTreeSet::new();
        // (Which frame each builder worked on.)
        let mut worked: Vec<std::collections::BTreeSet<UnitId>> = vec![Default::default(); 2];
        for _ in 0..30 * 30 {
            sim.step(&[]);
            frames.extend(sim.units().filter(|u| u.type_id == walker).map(|u| u.id));
            for (k, &b) in builders.iter().enumerate() {
                worked[k].extend(sim.unit(b).and_then(|u| u.build).map(|j| j.target));
            }
            if builders.iter().all(|&b| sim.unit(b).is_some_and(|u| u.orders.is_empty())) {
                break;
            }
        }
        let built = sim.units().filter(|u| u.type_id == walker && u.is_complete()).count();
        (built, frames.len(), worked)
    };
    // Two sites 80 px apart (well within the reach a pushed frame is looked for in).
    let (built, frames, worked) = run([FxVec3::from_ints(420, 60, 300), FxVec3::from_ints(420, 60, 380)]);
    assert_eq!((built, frames), (2, 2), "two orders, two units");
    assert!(worked[0].is_disjoint(&worked[1]), "each at its own frame: {worked:?}");
    // One site: one frame, both builders at it.
    let (built, frames, worked) = run([FxVec3::from_ints(420, 60, 340); 2]);
    assert_eq!((built, frames), (1, 1), "one site, one unit");
    assert!(!worked[0].is_empty() && worked[0] == worked[1], "both at the one frame: {worked:?}");
}

/// A yard with what costs no metal: a maker with a wreck that gives some and one with a wreck that
/// gives none, as TA's, a creature whose remains give energy, a tank with a wreck, and an armed
/// builder.
fn metalless_yard() -> Sim {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=30; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; CanCapture=1; CanAttack=1; MaxDamage=5000; Weapon1=GUN; FootprintX=1; FootprintZ=1;"),
        unit("FRAME", "BuildTime=300; BuildCostMetal=100; BuildCostEnergy=300; MaxDamage=1000; FootprintX=2; FootprintZ=2;"),
        unit("MAKER", "BuildTime=300; BuildCostEnergy=600; MaxDamage=1000; FootprintX=2; FootprintZ=2; Corpse=MAKER_DEAD;"),
        unit("OLDMAKER", "BuildTime=300; BuildCostEnergy=600; MaxDamage=1000; FootprintX=2; FootprintZ=2; Corpse=OLDMAKER_DEAD;"),
        unit("CREATURE", "CanMove=1; MaxVelocity=1; BuildCostEnergy=600; FootprintX=2; FootprintZ=2; Corpse=CREATURE_DEAD;"),
        unit("TANK", "CanMove=1; MaxVelocity=1; BuildTime=30000; BuildCostMetal=100; MaxDamage=100000; FootprintX=2; FootprintZ=2; Corpse=TANK_DEAD;"),
        ("weapons/gun.tdf".into(), "[GUN] { range=400; reloadtime=0.2; turret=1; beamweapon=1; rendertype=0; weaponvelocity=300; [DAMAGE] { default=1; } }".into()),
        ("features/all/dead.tdf".into(), "[MAKER_DEAD] { footprintx=2; footprintz=2; reclaimable=1; metal=132; damage=1000; }
            [OLDMAKER_DEAD] { footprintx=2; footprintz=2; reclaimable=1; damage=1000; }
            [CREATURE_DEAD] { footprintx=2; footprintz=2; reclaimable=1; energy=300; damage=1000; }
            [TANK_DEAD] { footprintx=2; footprintz=2; reclaimable=1; metal=60; damage=1000; }".into()),
    ]);
    let mut sim = sim_of(data, 2);
    for player in &mut sim.players { player.endless = true; }
    sim.los_enabled = false;
    sim
}

/// With the metal store empty and another build short of it, a metal maker, which costs no metal,
/// goes up as fast as it does with metal to spare. The other build stays held up, and a shortage of
/// energy holds the maker up as before.
#[test]
fn what_costs_no_metal_is_built_at_full_pace_without_any() {
    let built = |metal: i64, energy: i64| {
        let mut sim = metalless_yard();
        sim.set_starting_resources(0, Fx::from_int(metal), Fx::from_int(energy));
        let starved = put(&mut sim, "BUILDER", 0, 200, true);
        let builder = put(&mut sim, "BUILDER", 0, 440, true);
        let frame = put(&mut sim, "FRAME", 0, 280, false);
        let maker = put(&mut sim, "MAKER", 0, 520, false);
        sim.step(&[
            Command::Order { player: 0, units: vec![starved], order: Order::Repair(frame), queue: false },
            Command::Order { player: 0, units: vec![builder], order: Order::Repair(maker), queue: false },
        ]);
        for _ in 0..60 { sim.step(&[]); }
        (sim.unit(maker).unwrap().build_work, sim.unit(frame).unwrap().build_work)
    };
    let (rich, _) = built(1000, 1000);
    let (poor, held) = built(0, 1000);
    assert!(rich > 0);
    assert_eq!(poor, rich, "no metal in the store is nothing to what costs none");
    assert_eq!(held, 0, "what costs metal waits for it");
    assert_eq!(built(1000, 0).0, 0, "without energy the maker waits");
}

/// What costs no metal leaves no wreck that would give some, whatever its files say. One that gives
/// none stays, as do a creature's remains (which give energy alone) and a tank's wreck.
#[test]
fn what_costs_no_metal_leaves_no_metal() {
    for (name, leaves) in [("MAKER", false), ("OLDMAKER", true), ("CREATURE", true), ("TANK", true)] {
        let mut sim = metalless_yard();
        let id = put(&mut sim, name, 0, 300, true);
        sim.step(&[]);
        sim.unit_mut(id).unwrap().dead = true;
        sim.step(&[]);
        assert!(sim.unit(id).is_none_or(|u| u.death_processed));
        assert_eq!(sim.features.iter().filter(|f| f.alive).count(), leaves as usize, "{name}");
    }
}

/// A builder fires on an enemy in its reach of its own accord, but not while it builds, repairs,
/// reclaims or captures; done, it fires again. An attack order takes it off its work.
#[test]
fn a_builder_at_work_holds_its_fire() {
    let hits = |sim: &mut Sim, enemy: UnitId, ticks: usize| {
        let before = sim.unit(enemy).unwrap().health;
        for _ in 0..ticks { sim.step(&[]); }
        sim.unit(enemy).unwrap().health < before
    };
    for work in ["build", "repair", "reclaim", "capture"] {
        let mut sim = metalless_yard();
        sim.set_starting_resources(0, Fx::from_int(1000), Fx::from_int(1000));
        let builder = put(&mut sim, "BUILDER", 0, 300, true);
        let enemy = put(&mut sim, "TANK", 1, 500, true);
        assert!(hits(&mut sim, enemy, 60), "idle, it fires ({work})");
        let order = match work {
            "build" => Order::Repair(put(&mut sim, "FRAME", 0, 220, false)),
            "repair" => {
                let hurt = put(&mut sim, "TANK", 0, 220, true);
                sim.unit_mut(hurt).unwrap().health = Fx::from_int(50);
                Order::Repair(hurt)
            }
            "reclaim" => Order::Reclaim(sim.place_feature("TANK_DEAD", FxVec3::from_ints(220, 60, 300), 0).unwrap()),
            _ => Order::Capture(put(&mut sim, "TANK", 1, 220, true)),
        };
        sim.step(&[Command::Order { player: 0, units: vec![builder], order, queue: false }]);
        for _ in 0..15 { sim.step(&[]); }
        assert!(sim.unit(builder).unwrap().lathing(), "at work ({work})");
        assert!(!hits(&mut sim, enemy, 20), "at work, it holds its fire ({work})");
        assert!(sim.unit(builder).unwrap().lathing(), "still at work ({work})");
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Attack(Target::Unit(enemy)), queue: false }]);
        assert!(hits(&mut sim, enemy, 60), "told to attack, it does ({work})");
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Stop, queue: false }]);
        assert!(hits(&mut sim, enemy, 60), "its work done, it fires again ({work})");
    }
}

/// A gun against missiles goes on while its unit is at work: its script takes a third of a second to
/// aim, which it never had when the missile was let go of every tick.
#[test]
fn a_builder_at_work_shoots_missiles_down() {
    use crate::cob::CobProgram;
    use ta_formats::cob::{CobFunction, CobScript, op};
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=30; CanMove=1; MaxVelocity=1; BuildDistance=128; Weapon1=ANTI; FootprintX=1; FootprintZ=1;"),
        unit("FRAME", "BuildTime=30000; BuildCostMetal=100; MaxDamage=1000; FootprintX=2; FootprintZ=2;"),
        unit("SILO", "Weapon1=MISSILE;"),
        weapon_file("ANTI", "interceptor=2; coverage=400; range=400; tracks=1; guidance=1; turnrate=32768; weaponvelocity=1500; startvelocity=1500; flighttime=10; reloadtime=1;"),
        weapon_file("MISSILE", "targetable=2; stockpile=1; commandfire=1; guidance=1; turnrate=32768; weaponvelocity=100; flighttime=60;"),
    ]);
    let mut sim = sim_of(data, 2);
    for player in &mut sim.players { player.endless = true; }
    let (kind, silo_type) = (sim.types.id("BUILDER").unwrap(), sim.types.id("SILO").unwrap());
    let script = CobScript {
        functions: vec![CobFunction { name: "AimPrimary".into(), offset: 0 }],
        code: vec![op::CREATE_LOCAL, op::CREATE_LOCAL, op::PUSH_CONSTANT, 330, op::SLEEP, op::PUSH_CONSTANT, 1, op::RETURN],
        ..Default::default()
    };
    Arc::get_mut(&mut sim.types).unwrap().types[kind].script = Some(Arc::new(CobProgram::new(script, &[])));
    let builder = put(&mut sim, "BUILDER", 0, 300, true);
    let frame = put(&mut sim, "FRAME", 0, 380, false);
    let silo = put(&mut sim, "SILO", 1, 900, true);
    sim.step(&[Command::Order { player: 0, units: vec![builder], order: Order::Repair(frame), queue: false }]);
    for _ in 0..15 { sim.step(&[]); }
    assert!(sim.unit(builder).unwrap().lathing());
    let pos = FxVec3::from_ints(640, 300, 300);
    sim.projectiles.push(crate::Projectile {
        id: 100, weapon: sim.types.get(silo_type).weapons[0].unwrap(), owner: silo, owner_player: 1, pos, prev_pos: pos, vel: FxVec3::from_ints(-3, 0, 0),
        target: None, target_pos: FxVec3::from_ints(300, 60, 300), age: 3, ttl: 1800, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand: false,
    });
    sim.take_events();
    let fired = (0..60).any(|_| {
        sim.step(&[]);
        sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == builder))
    });
    assert!(sim.unit(builder).unwrap().lathing(), "still at work");
    assert!(fired, "it shoots the missile down all the same");
}
