//! Units that come by the squad (`SquadSize`), in loose order (`LooseOrder`), weaving (`Weave`), and
//! those that raise wrecks by going into them (`RaisesWrecks`): on made-up units, without the
//! original's files.

use super::*;

/// A game of two on flat, open ground. A lab makes mites, five to an order, and tanks, which leave a
/// wreck; diggers look for wrecks within 200 px, sextons go to one only when told.
fn field() -> Sim {
    let mobile = "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; BuildTime=100; BuildCostMetal=10;";
    let data = data_of(&[
        unit("LAB", "Builder=1; WorkerTime=1000; FootprintX=3; FootprintZ=3;"),
        unit("MITE", &format!("{mobile} SquadSize=5; LooseOrder=1;")),
        unit("TANK", &format!("{mobile} Corpse=TANK_DEAD;")),
        unit("VAN", &format!("{mobile} Corpse=TANK_DEAD;")),
        unit("BAND", &format!("{mobile} SquadSize=3; OnlySide=nova;")),
        unit("RELIC", &format!("{mobile} Corpse=RELIC_DEAD; Capturable=0;")),
        unit("HIVE", "FootprintX=2; FootprintZ=2; SquadSize=9; [DEATHSPAWN]{ Unit=MITE; Count=7; Scatter=300; }"),
        unit("DIGGER", &format!("{mobile} RaisesWrecks=1; RaiseHealth=0.25; RaiseRange=200; RaiseColors=1;")),
        unit("SEXTON", &format!("{mobile} RaisesWrecks=1;")),
        unit("SEXTON2", &format!("{mobile} RaisesWrecks=1;").replace("X=1", "X=2").replace("Z=1", "Z=2")),
        unit("SEXTON3", &format!("{mobile} RaisesWrecks=1;").replace("X=1", "X=3").replace("Z=1", "Z=3")),
        unit("KROG", &format!("{mobile} Corpse=KROG_DEAD;")),
        unit("SNAKE", &format!("{mobile} Weave=30;")),
        ("features/wrecks.tdf".into(), "[TANK_DEAD]{footprintx=2; footprintz=2; blocking=1; reclaimable=1; damage=500; metal=50;}\n[KROG_DEAD]{footprintx=5; footprintz=5; blocking=1; reclaimable=1; damage=500; metal=50;}\n[RELIC_DEAD]{footprintx=1; footprintz=1; blocking=1; reclaimable=1; damage=500; metal=50;}\n".into()),
    ]);
    let mut sim = sim_of(with_menu(data, "LAB", &["MITE", "TANK", "BAND"]), 2);
    for p in &mut sim.players {
        p.endless = true;
    }
    for p in 0..2 {
        sim.set_starting_resources(p, Fx::from_int(100_000), Fx::from_int(100_000));
    }
    sim
}

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    let kind = sim.types.id(name).unwrap();
    sim.spawn_unit(kind, owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
}

/// A lab of the first player's that builds (no COB in this fixture: the stance its script would set).
fn lab(sim: &mut Sim) -> UnitId {
    let lab = put(sim, "LAB", 0, 480, 480);
    sim.unit_mut(lab).unwrap().in_build_stance = true;
    lab
}

fn produce(sim: &mut Sim, factory: UnitId, name: &str, count: i32) {
    let type_id = sim.types.id(name).unwrap();
    sim.step(&[Command::Produce { player: 0, factory, type_id, count }]);
}

fn run(sim: &mut Sim, ticks: u32) {
    for _ in 0..ticks {
        sim.step(&[]);
    }
}

fn all(sim: &Sim, name: &str) -> Vec<UnitId> {
    let kind = sim.types.id(name).unwrap();
    sim.units().filter(|u| u.type_id == kind && !u.dead).map(|u| u.id).collect()
}

/// How many there are of each squad, the largest first.
fn squads(sim: &Sim, name: &str) -> Vec<usize> {
    let mut of: std::collections::BTreeMap<Option<UnitId>, usize> = Default::default();
    for id in all(sim, name) {
        *of.entry(sim.unit(id).unwrap().squad()).or_default() += 1;
    }
    let mut sizes: Vec<usize> = of.into_values().collect();
    sizes.sort_by(|a, b| b.cmp(a));
    sizes
}

/// Kills `id` where it stands and returns the feature its wreck is.
fn wreck(sim: &mut Sim, id: UnitId) -> usize {
    sim.unit_mut(id).unwrap().dead = true;
    sim.step(&[]);
    sim.features.iter().rposition(|f| f.alive).unwrap()
}

#[test]
fn a_factorys_order_makes_a_whole_squad() {
    let mut sim = field();
    let lab = lab(&mut sim);
    produce(&mut sim, lab, "MITE", 2);
    produce(&mut sim, lab, "TANK", 1);
    while all(&sim, "MITE").len() < 3 {
        sim.step(&[]);
    }
    let f = sim.unit(lab).unwrap();
    assert_eq!(f.factory_queue.len(), 3, "the order stands until the whole of it is made");
    let (mite, tank) = (sim.types.id("MITE").unwrap(), sim.types.id("TANK").unwrap());
    let done = all(&sim, "MITE").iter().filter(|&&id| sim.unit(id).unwrap().is_complete()).count();
    let to_come: Vec<usize> = sim.units_to_come(f).collect();
    let released = f.squad_made().unwrap().done as usize;
    assert!(released <= done && to_come == [vec![mite; 10 - released], vec![tank]].concat(), "unit by unit");
    run(&mut sim, 900);
    assert!(sim.unit(lab).unwrap().factory_queue.is_empty() && sim.unit(lab).unwrap().squad_made().is_none());
    assert_eq!((squads(&sim, "MITE"), squads(&sim, "TANK")), (vec![5, 5], vec![1]));
    assert!(all(&sim, "TANK").iter().all(|&id| sim.unit(id).unwrap().squad().is_none()), "one that comes alone is of none");
    assert!(all(&sim, "MITE").iter().all(|&id| sim.unit(id).unwrap().is_complete()));
    // (Each for its own price.)
    assert_eq!(sim.players[0].economy.metal, Fx::from_int(100_000 - 110));
}

#[test]
fn what_is_left_of_a_squad_goes_with_its_order() {
    for stop in [false, true] {
        let mut sim = field();
        let lab = lab(&mut sim);
        produce(&mut sim, lab, "MITE", 1);
        while sim.unit(lab).unwrap().squad_made().is_none_or(|s| s.done < 2) {
            sim.step(&[]);
        }
        if stop {
            sim.step(&[Command::Order { player: 0, units: vec![lab], order: Order::Stop, queue: false }]);
        } else {
            produce(&mut sim, lab, "MITE", -1);
        }
        assert!(sim.unit(lab).unwrap().factory_queue.is_empty() && sim.unit(lab).unwrap().squad_made().is_none());
        run(&mut sim, 300);
        assert_eq!(squads(&sim, "MITE"), [2], "those done stay");
        // The next order is a whole squad again, of its own.
        produce(&mut sim, lab, "MITE", 1);
        run(&mut sim, 600);
        assert_eq!(squads(&sim, "MITE"), [5, 2]);
    }
}

#[test]
fn a_factory_repeats_its_squads_whole() {
    let mut sim = field();
    let lab = lab(&mut sim);
    produce(&mut sim, lab, "MITE", 1);
    produce(&mut sim, lab, "TANK", 1);
    let (mite, tank) = (sim.types.id("MITE").unwrap(), sim.types.id("TANK").unwrap());
    sim.step(&[Command::SetRepeat { player: 0, factories: vec![lab], on: true }]);
    while sim.unit(lab).unwrap().squad_made().is_none_or(|s| s.done < 1) {
        sim.step(&[]);
    }
    // (Nothing goes in front of a squad begun, between two of it either.)
    for _ in 0..60 {
        sim.step(&[Command::QueueFront { player: 0, factory: lab, index: 1 }]);
        assert_eq!(sim.unit(lab).unwrap().factory_queue, [mite, tank]);
        if sim.unit(lab).unwrap().squad_made().is_some_and(|s| s.done >= 3) {
            break;
        }
    }
    while all(&sim, "TANK").len() < 2 || sim.unit(lab).unwrap().build.is_some() {
        sim.step(&[]);
    }
    assert_eq!(&squads(&sim, "MITE")[..2], [5, 5]);
}

/// A factory that changes sides in the middle of a squad finishes the one on its pad for its new side: the
/// rest of that squad went with its old one's orders. One that repeats its orders goes on from there in
/// whole squads, but with nothing that its new side may not build.
#[test]
fn a_factory_taken_in_the_middle_of_a_squad_starts_afresh() {
    for (name, theirs) in [("MITE", vec![5, 1]), ("BAND", vec![1])] {
        let mut sim = field();
        sim.players[0].side = "NOVA".into();
        let lab = lab(&mut sim);
        produce(&mut sim, lab, name, 1);
        sim.step(&[Command::SetRepeat { player: 0, factories: vec![lab], on: true }]);
        while sim.unit(lab).unwrap().squad_made().is_none_or(|s| s.done < 1) || sim.unit(lab).unwrap().build.is_none() {
            sim.step(&[]);
        }
        assert_eq!(all(&sim, name).len(), 2, "one done, one on the pad");
        sim.transfer_unit(lab, 1);
        for _ in 0..600 {
            sim.step(&[]);
            if sim.units().filter(|u| u.owner == 1).count() == 1 + theirs.iter().sum::<usize>() && sim.unit(lab).unwrap().build.is_none() {
                break;
            }
        }
        let of = |owner: u8| {
            let mut sizes: std::collections::BTreeMap<Option<UnitId>, usize> = Default::default();
            for u in all(&sim, name).iter().filter_map(|&id| sim.unit(id)).filter(|u| u.owner == owner) {
                *sizes.entry(u.squad()).or_default() += 1;
            }
            let mut sizes: Vec<usize> = sizes.into_values().collect();
            sizes.sort_by(|a, b| b.cmp(a));
            sizes
        };
        assert_eq!((of(0), of(1)), (vec![1], theirs), "{name}");
        assert_eq!(sim.unit(lab).unwrap().factory_queue.is_empty(), name == "BAND");
    }
}

#[test]
fn a_squad_takes_one_place_under_the_limit() {
    let mut sim = field();
    let lab = lab(&mut sim);
    let (mite, tank) = (sim.types.id("MITE").unwrap(), sim.types.id("TANK").unwrap());
    assert_eq!((sim.places(0), sim.places_with(0, &[(mite, 5)]), sim.places_with(0, &[(mite, 6), (tank, 2)])), (1, 2, 5));
    sim.unit_limit = 3;
    produce(&mut sim, lab, "MITE", 3);
    run(&mut sim, 1500);
    assert_eq!((all(&sim, "MITE").len(), sim.places(0), sim.players[0].unit_count), (10, 3, 11), "the lab and two squads");
    assert!(sim.no_room_for(0, mite) && sim.no_room_for(0, tank) && !sim.no_room_for(1, tank));
    // One fewer of them: room for one more mite, not for a tank.
    let gone = all(&sim, "MITE")[0];
    sim.remove_unit(gone);
    sim.step(&[]);
    assert!(sim.places(0) == 3 && sim.no_room_for(0, tank));
    run(&mut sim, 300);
    assert_eq!(all(&sim, "MITE").len(), 10);
    // Another side's: all of a gift has to fit, a squad as one.
    let more: Vec<UnitId> = (0..5).map(|k| put(&mut sim, "MITE", 1, 100 + 30 * k, 800)).collect();
    assert!(sim.no_room_for_all(0, &more));
    sim.unit_limit = 4;
    assert!(!sim.no_room_for_all(0, &more));
}

#[test]
fn a_squad_is_picked_together() {
    let mut sim = field();
    let lab = lab(&mut sim);
    produce(&mut sim, lab, "MITE", 2);
    run(&mut sim, 900);
    let mites = all(&sim, "MITE");
    let (first, second): (Vec<UnitId>, Vec<UnitId>) = mites.iter().partition(|&&id| sim.unit(id).unwrap().squad() == sim.unit(mites[0]).unwrap().squad());
    assert_eq!((first.len(), second.len()), (5, 5));
    let sorted = |mut ids: Vec<UnitId>| { ids.sort(); ids };
    assert_eq!(sorted(sim.whole_squads(vec![first[3]])), sorted(first.clone()));
    assert_eq!(sim.whole_squads(vec![first[3]])[0], first[3], "what was picked comes first");
    assert_eq!(sim.whole_squads(vec![lab]), [lab]);
    assert_eq!(sorted(sim.whole_squads(vec![first[0], first[1], second[4], lab])), sorted([first.clone(), second.clone(), vec![lab]].concat()));
    // One that changes sides is in none; the rest stay one, without their first as well.
    sim.transfer_unit(first[1], 1);
    assert_eq!(sim.whole_squads(vec![first[1]]), [first[1]]);
    sim.remove_unit(sim.unit(first[2]).unwrap().squad().unwrap());
    sim.step(&[]);
    assert_eq!(sim.whole_squads(vec![first[4]]).len(), 3);
}

#[test]
fn units_that_come_out_together_are_squads() {
    let mut sim = field();
    let hive = put(&mut sim, "HIVE", 1, 480, 480);
    assert_eq!(sim.types.get(sim.types.id("HIVE").unwrap()).squad, 1, "a building is made one by one");
    sim.unit_mut(hive).unwrap().dead = true;
    sim.step(&[]);
    assert_eq!(squads(&sim, "MITE"), [5, 2]);
}

/// Two columns going through each other: in loose order each goes as if the other were not there.
#[test]
fn units_in_loose_order_pass_through_each_other() {
    // The courses of one column, with another coming the other way (of this player's) or alone.
    let courses = |name: &str, other: Option<u8>, give_way: bool| {
        let mut sim = field();
        sim.local_avoidance = give_way;
        let column = |sim: &mut Sim, owner: u8, x: i64, on: i64| -> Vec<UnitId> {
            let ids: Vec<UnitId> = (0..4).map(|k| put(sim, name, owner, x + 32 * k, 504)).collect();
            for &id in &ids {
                let to = sim.unit(id).unwrap().pos + FxVec3::from_ints(on, 0, 0);
                sim.apply(&Command::Order { player: owner, units: vec![id], order: Order::Move(to), queue: false });
            }
            ids
        };
        let west = column(&mut sim, 0, 200, 544);
        let east = other.map(|owner| column(&mut sim, owner, 744, -544));
        let mut courses = Vec::new();
        for _ in 0..600 {
            sim.step(&[]);
            courses.push(west.iter().map(|&id| sim.unit(id).unwrap().pos).collect::<Vec<_>>());
        }
        assert!(west.iter().chain(east.iter().flatten()).all(|&id| sim.unit(id).is_some_and(|u| u.orders.is_empty())), "all there");
        courses
    };
    for give_way in [false, true] {
        for (name, other, through) in [("MITE", 0, true), ("MITE", 1, false), ("TANK", 0, false)] {
            let same = courses(name, Some(other), give_way) == courses(name, None, give_way);
            assert_eq!(same, through, "{name} against player {other}'s, giving way: {give_way}");
        }
    }
    // Once they stand, they stand apart.
    let mut sim = field();
    let ids: Vec<UnitId> = (0..2).map(|k| put(&mut sim, "MITE", 0, 500 + 3 * k, 500)).collect();
    run(&mut sim, 60);
    let at = |id: UnitId| sim.unit(id).unwrap().pos;
    assert!(at(ids[0]).distance_xz(at(ids[1])) > Fx::from_int(8));
}

#[test]
fn one_that_weaves_swings_from_side_to_side_and_gets_there() {
    let mut sim = field();
    let (snakes, tank) = ([296, 600].map(|z| put(&mut sim, "SNAKE", 0, 104, z)), put(&mut sim, "TANK", 0, 104, 440));
    for id in [snakes[0], snakes[1], tank] {
        sim.unit_mut(id).unwrap().heading = heading_of(FxVec3::from_ints(1, 0, 0));
        let to = sim.unit(id).unwrap().pos + FxVec3::from_ints(800, 0, 0);
        sim.step(&[Command::Order { player: 0, units: vec![id], order: Order::Move(to), queue: false }]);
    }
    let mut off: [Vec<f32>; 3] = Default::default();
    for _ in 0..600 {
        sim.step(&[]);
        for (off, (id, z)) in off.iter_mut().zip([(snakes[0], 296), (snakes[1], 600), (tank, 440)]) {
            off.push((sim.unit(id).unwrap().pos.z - Fx::from_int(z)).to_f32());
        }
    }
    let swings = |off: &[f32]| (off.iter().copied().fold(f32::MAX, f32::min), off.iter().copied().fold(f32::MIN, f32::max));
    let (left, right) = swings(&off[0]);
    assert!(left < -2.0 && right > 2.0 && right - left < 40.0, "{left} to {right}");
    assert_eq!(swings(&off[2]), (0.0, 0.0), "the tank goes straight");
    assert_ne!(off[0], off[1], "each in a swing of its own");
    for id in snakes {
        let u = sim.unit(id).unwrap();
        assert!(u.orders.is_empty() && u.pos.x > Fx::from_int(894), "{:?}", u.pos.to_f32());
    }
}

/// Told to, it goes into the wreck and is gone; the unit that lay there is its side's, at its share of
/// health, in its old colours, and goes on with what it was at.
#[test]
fn a_wreck_stands_up_as_one_goes_into_it() {
    let mut sim = field();
    let (tank, digger) = (put(&mut sim, "TANK", 1, 608, 480), put(&mut sim, "DIGGER", 0, 200, 480));
    // (Not to go for it by itself, here.)
    sim.unit_mut(digger).unwrap().move_state = 0;
    let feature = wreck(&mut sim, tank);
    assert_eq!(sim.raised_from(feature), sim.types.id("TANK"));
    let lost = sim.players[0].stats.lost;
    sim.take_events();
    let on = FxVec3::from_ints(800, 60, 800);
    sim.step(&[Command::Order { player: 0, units: vec![digger], order: Order::Resurrect(feature), queue: false }, Command::Order { player: 0, units: vec![digger], order: Order::Fight(on), queue: true }]);
    let mut raised = None;
    for _ in 0..400 {
        sim.step(&[]);
        raised = raised.or(sim.take_events().iter().find_map(|e| if let SimEvent::UnitRaised { id, by } = e { Some((*id, *by)) } else { None }));
        if raised.is_some() {
            break;
        }
    }
    let (new, by) = raised.expect("raised");
    assert_eq!((by, all(&sim, "TANK")), (digger, vec![new]));
    assert!(!sim.features[feature].alive && all(&sim, "DIGGER").is_empty(), "the wreck is gone, and what went into it");
    let u = sim.unit(new).unwrap();
    assert!(u.owner == 0 && u.is_complete() && u.health == Fx::from_int(250), "{:?}", u.health);
    assert_eq!(sim.wears(u), 1, "in the colours it fell in");
    assert_eq!(u.orders.front(), Some(&Order::Fight(on)));
    run(&mut sim, 2);
    assert_eq!((sim.players[0].stats.lost, sim.players[0].unit_count, sim.raised_from(feature)), (lost, 1, None), "nobody lost anything");
}

/// Whatever its size and the wreck's, wherever in its cells that lies and from wherever it comes: a way ends
/// in the middle of a cell, a wreck lies where its unit fell. (It stopped two pixels short of some, and
/// gave them up.)
#[test]
fn it_gets_to_a_wreck_from_every_side() {
    for raiser in ["SEXTON", "SEXTON2", "SEXTON3"] {
        for fallen in ["TANK", "KROG"] {
            let mut sim = field();
            sim.unit_limit = 5_000;
            let mut pairs = Vec::new();
            for off in 0..4 {
                for (side, (dx, dz)) in [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)].into_iter().enumerate() {
                    let (x, z) = (128 + 104 * side as i64 + 4 * off, 160 + 208 * off + 5 * off);
                    let tank = put(&mut sim, fallen, 1, x, z);
                    sim.unit_mut(tank).unwrap().pos = FxVec3::from_ints(x, 60, z);
                    pairs.push((tank, (x + 52 * dx, z + 80 * dz)));
                }
            }
            let wrecks: Vec<(usize, (i64, i64))> = pairs.into_iter().map(|(tank, from)| (wreck(&mut sim, tank), from)).collect();
            for &(w, (x, z)) in &wrecks {
                let by = put(&mut sim, raiser, 0, x, z);
                sim.step(&[Command::Order { player: 0, units: vec![by], order: Order::Resurrect(w), queue: false }]);
            }
            run(&mut sim, 300);
            assert_eq!((all(&sim, raiser).len(), all(&sim, fallen).len()), (0, wrecks.len()), "{raiser} into {fallen}");
        }
    }
}

/// By itself it goes for the nearest in reach, one of a side to a wreck; not when told to hold its
/// position, on a plain move, or out of its sight; and those without a reach wait to be told.
#[test]
fn some_look_for_wrecks_themselves() {
    let tried = |name: &str, hold: bool, diggers: i64, wrecks: &[i64], far: i64| {
        let mut sim = field();
        for &x in wrecks {
            let tank = put(&mut sim, "TANK", 1, x, 480);
            wreck(&mut sim, tank);
        }
        for k in 0..diggers {
            let id = put(&mut sim, name, 0, far, 440 + 40 * k);
            if hold {
                sim.unit_mut(id).unwrap().move_state = 0;
            }
        }
        run(&mut sim, 300);
        (all(&sim, name).len(), all(&sim, "TANK").len())
    };
    assert_eq!(tried("DIGGER", false, 1, &[480], 320), (0, 1));
    assert_eq!(tried("DIGGER", false, 3, &[480], 320), (2, 1), "one of them");
    assert_eq!(tried("DIGGER", false, 3, &[448, 512], 320), (1, 2), "one each");
    assert_eq!(tried("DIGGER", false, 1, &[640], 320), (1, 0), "beyond its reach");
    assert_eq!(tried("DIGGER", true, 1, &[480], 320), (1, 0), "holding its position");
    assert_eq!(tried("SEXTON", false, 1, &[480], 400), (1, 0), "only when told");
    // On the move: past it on a plain move, aside to it on an attack-move.
    for (fight, left) in [(false, 1), (true, 0)] {
        let mut sim = field();
        let tank = put(&mut sim, "TANK", 1, 480, 480);
        wreck(&mut sim, tank);
        let digger = put(&mut sim, "DIGGER", 0, 160, 400);
        let to = FxVec3::from_ints(900, 60, 400);
        sim.step(&[Command::Order { player: 0, units: vec![digger], order: if fight { Order::Fight(to) } else { Order::Move(to) }, queue: false }]);
        for _ in 0..360 {
            sim.step(&[]);
        }
        assert_eq!(all(&sim, "DIGGER").len(), left);
        if let Some(&tank) = all(&sim, "TANK").first() {
            assert!(sim.unit(tank).unwrap().pos.x > Fx::from_int(500), "it goes on with the attack-move");
        }
    }
}

/// What lay there is what stands up, whoever else leaves such a wreck; what nobody can take stays where
/// it lies, and with no room under the limit everything does.
#[test]
fn what_cannot_be_raised_stays() {
    let mut sim = field();
    let (van, relic, sexton) = (put(&mut sim, "VAN", 1, 480, 480), put(&mut sim, "RELIC", 1, 480, 640), put(&mut sim, "SEXTON", 0, 420, 560));
    let (van, relic) = (wreck(&mut sim, van), wreck(&mut sim, relic));
    assert_eq!((sim.raised_from(van), sim.raised_from(relic)), (sim.types.id("VAN"), None));
    sim.step(&[Command::Order { player: 0, units: vec![sexton], order: Order::Resurrect(relic), queue: false }]);
    run(&mut sim, 200);
    assert!(sim.unit(sexton).is_some_and(|u| u.orders.is_empty()) && sim.features[relic].alive, "it gives that up");
    // (One in place of another is room enough; a squad's last mite takes no place that it could give up.)
    sim.unit_limit = 1;
    sim.step(&[Command::Order { player: 0, units: vec![sexton], order: Order::Resurrect(van), queue: false }]);
    run(&mut sim, 200);
    assert!(all(&sim, "SEXTON").is_empty() && all(&sim, "VAN").len() == 1);
    let u = sim.unit(all(&sim, "VAN")[0]).unwrap();
    assert!(u.health == Fx::from_int(500) && sim.wears(u) == 0, "half its health, in its side's colours");
}

/// At the limit, each makes room for the unit it raises, however many go into their wrecks in the same tick;
/// and each is counted out once.
#[test]
fn many_go_in_at_once_at_the_limit() {
    let mut sim = field();
    let sent: Vec<(UnitId, usize)> = (0..4)
        .map(|k| {
            let van = put(&mut sim, "VAN", 1, 200 + 160 * k, 480);
            (put(&mut sim, "SEXTON", 0, 200 + 160 * k, 560), wreck(&mut sim, van))
        })
        .collect();
    sim.unit_limit = 4;
    let orders: Vec<Command> = sent.iter().map(|&(id, f)| Command::Order { player: 0, units: vec![id], order: Order::Resurrect(f), queue: false }).collect();
    sim.step(&orders);
    let mut most = 0;
    for _ in 0..200 {
        let before = all(&sim, "VAN").len();
        sim.step(&[]);
        most = most.max(all(&sim, "VAN").len() - before);
        assert_eq!((sim.players[0].unit_count, sim.places(0)), (4, 4));
    }
    assert_eq!((all(&sim, "SEXTON").len(), all(&sim, "VAN").len(), most), (0, 4, 4), "all four, in one tick");
}

/// A battle without such units keeps no list; one with them comes to the same on every computer.
#[test]
fn squads_and_raisers_are_the_same_on_every_computer() {
    let play = |parallel: bool| {
        let mut sim = field();
        sim.parallel = parallel;
        sim.local_avoidance = true;
        let lab = lab(&mut sim);
        for k in 0..4 {
            let tank = put(&mut sim, "TANK", 1, 300 + 60 * k, 700);
            sim.unit_mut(tank).unwrap().dead = true;
            put(&mut sim, "DIGGER", 0, 300 + 60 * k, 800);
            put(&mut sim, "SNAKE", 0, 100 + 40 * k, 100);
        }
        produce(&mut sim, lab, "MITE", 3);
        sim.step(&[Command::Order { player: 0, units: all(&sim, "SNAKE"), order: Order::Patrol(FxVec3::from_ints(800, 60, 200)), queue: false }]);
        let mut sums = Vec::new();
        for _ in 0..40 {
            run(&mut sim, 15);
            sums.push(sim.checksum());
        }
        (sums, all(&sim, "TANK").len())
    };
    let one = play(false);
    assert!(one.1 > 0 && one == play(true));
    let plain = sim_of(data_of(&[unit("TANK", "CanMove=1; Corpse=TANK_DEAD;"), ("features/wrecks.tdf".into(), "[TANK_DEAD]{footprintx=2; footprintz=2; blocking=1;}".into())]), 1);
    let mut plain = plain;
    let tank = put(&mut plain, "TANK", 0, 500, 500);
    wreck(&mut plain, tank);
    assert!(plain.raisable.is_empty());
}
