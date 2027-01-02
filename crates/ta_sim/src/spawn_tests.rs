//! What comes out of a destroyed unit (`[DEATHSPAWN]`), whose units may build it (`OnlySide`), who may
//! take it (`Capturable`), and bombs that walk to what they are sent at: on made-up units, without the
//! original's files.

use super::*;

/// A game of two on flat, open ground, a unit's blast as wide as its file says.
fn field() -> Sim {
    let mut data = data_of(&[
        unit("NEST", "FootprintX=3; FootprintZ=3; ExplodeAs=BIG; SelfDestructAs=BIG; [DEATHSPAWN]{ [Brood]{ Unit=CRAWLER; Count=5; Scatter=200; } [Guard]{ Unit=KITE; } }"),
        unit("CARRIER", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=2; FootprintZ=2; [DEATHSPAWN]{ Unit=CRAWLER; Count=3; }"),
        unit("CRAWLER", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1;"),
        unit("KITE", "CanFly=1; CanMove=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=90; FootprintX=1; FootprintZ=1;"),
        unit("LIFTER", "CanFly=1; CanMove=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=90; TransportCapacity=1; TransportSize=3; FootprintX=2; FootprintZ=2;"),
        unit("BOMB", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; Kamikaze=1; KamikazeDistance=40; SelfDestructAs=CHARGE; FootprintX=1; FootprintZ=1;"),
        unit("DART", "CanFly=1; CanMove=1; CanAttack=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=40; Kamikaze=1; KamikazeDistance=40; SelfDestructAs=CHARGE; FootprintX=1; FootprintZ=1;"),
        unit("DIVER", "CanFly=1; CanMove=1; CanAttack=1; MaxVelocity=8; Acceleration=1; BrakeRate=1; TurnRate=4096; CruiseAlt=250; Kamikaze=1; KamikazeDistance=40; SelfDestructAs=CHARGE; FootprintX=1; FootprintZ=1;"),
        unit("POST", "FootprintX=1; FootprintZ=1;"),
        unit("SAFE", "Capturable=0; FootprintX=1; FootprintZ=1;"),
        unit("TAKER", "CanMove=1; CanCapture=1; BuildDistance=100; WorkerTime=100; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=2048; FootprintX=1; FootprintZ=1;"),
        unit("LAB", "Builder=1; WorkerTime=1000; FootprintX=3; FootprintZ=3;"),
        unit("OWN", "OnlySide=nova; CanMove=1; MaxVelocity=1; BuildTime=100; FootprintX=1; FootprintZ=1;"),
        unit("KIT", "CanMove=1; MaxVelocity=1; BuildTime=100; FootprintX=1; FootprintZ=1;"),
        weapon_file("BIG", "areaofeffect=600;"),
        weapon_file("CHARGE", "areaofeffect=120;"),
    ]);
    for name in ["BIG", "CHARGE"] {
        let w = data.weapon_id(name).unwrap();
        data.weapons[w].default_damage = 600.0;
    }
    let mut sim = sim_of(with_menu(data, "LAB", &["OWN", "KIT"]), 2);
    for p in &mut sim.players {
        p.endless = true;
    }
    sim
}

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    let kind = sim.types.id(name).unwrap();
    sim.spawn_unit(kind, owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
}

fn destroy(sim: &mut Sim, id: UnitId) {
    sim.unit_mut(id).unwrap().dead = true;
    sim.step(&[]);
}

fn all(sim: &Sim, name: &str) -> Vec<UnitId> {
    let kind = sim.types.id(name).unwrap();
    sim.units().filter(|u| u.type_id == kind && !u.dead).map(|u| u.id).collect()
}

#[test]
fn what_is_destroyed_lets_its_units_out() {
    let mut sim = field();
    let nest = put(&mut sim, "NEST", 1, 480, 480);
    sim.step(&[]);
    let at = sim.unit(nest).unwrap().pos;
    sim.take_events();
    destroy(&mut sim, nest);
    let out = all(&sim, "CRAWLER");
    assert_eq!(out.len(), 5, "its whole brood");
    for (k, &id) in out.iter().enumerate() {
        let u = sim.unit(id).unwrap();
        assert!(u.owner == 1 && u.is_complete(), "its side's, and finished");
        assert_eq!(u.health, sim.unit_type(u).max_health, "the blast it came out of left it alone");
        assert!(u.pos.within_xz(at, Fx::from_int(120)), "round where it fell: {:?}", u.pos.to_f32());
        // (Outwards: each farther from it than where it stands, and no two the same way.)
        let Some(Order::Fight(to)) = u.orders.front() else { panic!("sent out: {:?}", u.orders) };
        assert!(to.distance_xz(u.pos) > Fx::from_int(150), "some way off");
        for &other in &out[k + 1..] {
            assert!(!sim.unit(other).unwrap().pos.within_xz(u.pos, Fx::from_int(15)), "each on ground of its own");
        }
    }
    let kites = all(&sim, "KITE");
    assert_eq!(kites.len(), 1, "one of a kind that says no number");
    let kite = sim.unit(kites[0]).unwrap();
    assert!(kite.pos.y > Fx::from_int(100) && kite.orders.is_empty(), "in the air, and it stays there");
    assert_eq!(sim.players[1].unit_count, 6);
}

#[test]
fn what_comes_out_goes_the_way_the_destroyed_one_went() {
    let mut sim = field();
    let carrier = put(&mut sim, "CARRIER", 0, 300, 300);
    let way = [Order::Fight(FxVec3::from_ints(700, 60, 300)), Order::Move(FxVec3::from_ints(700, 60, 800))];
    for (k, order) in way.iter().enumerate() {
        sim.step(&[Command::Order { player: 0, units: vec![carrier], order: order.clone(), queue: k > 0 }]);
    }
    for _ in 0..20 {
        sim.step(&[]);
    }
    destroy(&mut sim, carrier);
    let out = all(&sim, "CRAWLER");
    assert_eq!(out.len(), 3);
    for id in out {
        assert_eq!(sim.unit(id).unwrap().orders, way, "on with its orders");
    }
    // One that stood stays where it is: no Scatter.
    let idle = put(&mut sim, "CARRIER", 1, 200, 800);
    destroy(&mut sim, idle);
    assert!(all(&sim, "CRAWLER").iter().filter_map(|&id| sim.unit(id)).filter(|u| u.owner == 1).all(|u| u.orders.is_empty()));
}

#[test]
fn nothing_comes_out_of_what_was_not_destroyed_whole() {
    // Not finished.
    let mut sim = field();
    let frame = sim.spawn_unit(sim.types.id("NEST").unwrap(), 0, FxVec3::from_ints(480, 60, 480), 0, false).unwrap();
    destroy(&mut sim, frame);
    // Taken off the map.
    let gone = put(&mut sim, "NEST", 0, 480, 480);
    sim.remove_unit(gone);
    sim.step(&[]);
    // Carried, its transport shot down with it.
    let lifter = put(&mut sim, "LIFTER", 0, 300, 700);
    let carrier = put(&mut sim, "CARRIER", 0, 300, 700);
    sim.unit_mut(carrier).unwrap().carried_by = Some(lifter);
    sim.unit_mut(lifter).unwrap().cargo.push(carrier);
    destroy(&mut sim, lifter);
    for _ in 0..5 {
        sim.step(&[]);
    }
    assert!(sim.unit(carrier).is_none(), "down with it");
    assert!(all(&sim, "CRAWLER").is_empty(), "nobody came out");
}

#[test]
fn what_comes_out_keeps_to_the_unit_limit_and_keeps_its_side_in_the_battle() {
    let mut sim = field();
    for p in &mut sim.players {
        p.endless = false;
    }
    put(&mut sim, "POST", 0, 100, 100);
    let nest = put(&mut sim, "NEST", 1, 480, 480);
    put(&mut sim, "POST", 1, 900, 900);
    sim.unit_limit = 3;
    destroy(&mut sim, nest);
    assert_eq!(all(&sim, "CRAWLER").len(), 2, "the nest's place, and the one that was free");
    sim.step(&[]);
    assert_eq!(sim.players[1].unit_count, 3, "never more than it may have");
    // Its last unit falls, and what comes out of it fights on.
    let mut sim = field();
    for p in &mut sim.players {
        p.endless = false;
    }
    put(&mut sim, "POST", 0, 100, 100);
    let last = put(&mut sim, "CARRIER", 1, 480, 480);
    destroy(&mut sim, last);
    for _ in 0..60 {
        sim.step(&[]);
    }
    assert!(!sim.players[1].defeated && all(&sim, "CRAWLER").len() == 3, "not beaten yet");
}

/// The same battle on every computer: the same spots in the same order, whatever else is there.
#[test]
fn what_comes_out_is_the_same_every_time() {
    let run = || {
        let mut sim = field();
        let nests: Vec<UnitId> = (0..3).map(|k| put(&mut sim, "NEST", (k % 2) as u8, 300 + 90 * k, 480)).collect();
        for &id in &nests {
            sim.unit_mut(id).unwrap().dead = true;
        }
        for _ in 0..40 {
            sim.step(&[]);
        }
        (all(&sim, "CRAWLER").len(), sim.checksum())
    };
    let (out, sum) = run();
    assert_eq!(out, 15, "one nest's blast sets off the next, and all three broods come out");
    assert_eq!(run(), (out, sum));
}

#[test]
fn a_side_builds_what_is_its_own_alone() {
    let mut sim = field();
    sim.players[1].side = "Nova".into();
    let own = sim.types.id("OWN").unwrap();
    assert!(!sim.may_build(0, own) && sim.may_build(1, own), "in any case of the letters");
    assert!(sim.is_allowed(own) && sim.may_build(0, sim.types.id("POST").unwrap()), "and the rest is anybody's");
    let labs = [put(&mut sim, "LAB", 0, 300, 300), put(&mut sim, "LAB", 1, 700, 700)];
    for (player, &factory) in labs.iter().enumerate() {
        // (No COB in this fixture: the stance its script would set.)
        sim.unit_mut(factory).unwrap().in_build_stance = true;
        sim.step(&[Command::Produce { player: player as u8, factory, type_id: own, count: 1 }]);
    }
    assert!(sim.unit(labs[0]).unwrap().factory_queue.is_empty(), "not the other side's, in a factory they share");
    for _ in 0..90 {
        sim.step(&[]);
    }
    assert_eq!(all(&sim, "OWN").iter().filter_map(|&id| sim.unit(id)).map(|u| u.owner).collect::<Vec<_>>(), [1]);
}

/// A factory taken while it makes its old side's own units over and over: the one under way is
/// finished, for its new owner, and no more of them are made; what is anybody's goes on.
#[test]
fn a_factory_taken_makes_no_more_of_its_old_sides_own() {
    for (name, made) in [("OWN", 1), ("KIT", 3)] {
        let mut sim = field();
        sim.players[1].side = "NOVA".into();
        let (lab, kind) = (put(&mut sim, "LAB", 1, 500, 500), sim.types.id(name).unwrap());
        sim.unit_mut(lab).unwrap().in_build_stance = true;
        sim.step(&[Command::Produce { player: 1, factory: lab, type_id: kind, count: 1 }, Command::SetRepeat { player: 1, factories: vec![lab], on: true }]);
        while sim.unit(lab).unwrap().build.is_none() {
            sim.step(&[]);
        }
        assert!(sim.can_be_taken(lab));
        sim.transfer_unit(lab, 0);
        for _ in 0..600 {
            sim.step(&[]);
            if all(&sim, name).len() >= 3 {
                break;
            }
        }
        let out = all(&sim, name);
        assert!(out.len() == made && out.iter().all(|&id| sim.unit(id).is_some_and(|u| u.owner == 0)), "{name}: {}", out.len());
        assert_eq!(sim.unit(lab).unwrap().factory_queue.is_empty(), name == "OWN");
    }
}

#[test]
fn what_nobody_may_take_is_not_taken() {
    let mut sim = field();
    let taker = put(&mut sim, "TAKER", 0, 300, 300);
    let (safe, post) = (put(&mut sim, "SAFE", 1, 360, 300), put(&mut sim, "POST", 1, 300, 360));
    sim.step(&[]);
    sim.take_events();
    assert!(!sim.can_be_taken(safe) && sim.can_be_taken(post));
    for target in [safe, post] {
        sim.step(&[Command::Order { player: 0, units: vec![taker], order: Order::Capture(target), queue: true }]);
    }
    let mut refused = 0;
    for _ in 0..600 {
        sim.step(&[]);
        refused += sim.take_events().iter().filter(|e| matches!(e, SimEvent::OrderFailed { .. })).count();
    }
    assert_eq!((sim.unit(safe).unwrap().owner, sim.unit(post).unwrap().owner), (1, 0));
    assert_eq!(refused, 1, "told of the one, once");
}

/// A bomb that walks goes up to what it was sent at and off there: past others, which a mere move
/// takes it no nearer to.
#[test]
fn a_walking_bomb_goes_off_at_what_it_was_sent_at() {
    let set_out = |order: fn(UnitId, FxVec3) -> Order| {
        let mut sim = field();
        let bomb = put(&mut sim, "BOMB", 0, 200, 500);
        // (Its way goes by this one, well within its reach.)
        let passed = put(&mut sim, "POST", 1, 400, 530);
        let target = put(&mut sim, "POST", 1, 700, 500);
        sim.step(&[]);
        let at = sim.unit(target).unwrap().pos;
        sim.step(&[Command::Order { player: 0, units: vec![bomb], order: order(target, at), queue: false }]);
        for _ in 0..900 {
            if sim.unit(bomb).is_none() {
                break;
            }
            sim.step(&[]);
        }
        let hurt = |id: UnitId| sim.unit(id).is_none_or(|u| u.health < sim.unit_type(u).max_health);
        (sim.unit(bomb).is_none(), hurt(passed), hurt(target))
    };
    assert_eq!(set_out(|id, _| Order::Attack(Target::Unit(id))), (true, false, true), "past the first to the one it was sent at");
    assert_eq!(set_out(|_, at| Order::Attack(Target::Ground(at - FxVec3::from_ints(40, 0, 0)))), (true, false, true), "or to the place");
    assert_eq!(set_out(|_, at| Order::Move(at)), (true, true, false), "merely going there, it goes off at the first enemy it meets");
}

/// Sent at what it cannot get to, it does not walk about for ever: what flies, a place off its ground.
#[test]
fn a_walking_bomb_lets_go_of_what_it_cannot_reach() {
    let mut sim = field();
    let bomb = put(&mut sim, "BOMB", 0, 200, 500);
    let kite = put(&mut sim, "KITE", 1, 300, 500);
    sim.put_in_flight(kite, None);
    for _ in 0..3 {
        sim.step(&[]);
    }
    sim.step(&[Command::Order { player: 0, units: vec![bomb], order: Order::Attack(Target::Unit(kite)), queue: false }]);
    for _ in 0..90 {
        sim.step(&[]);
    }
    assert!(sim.unit(bomb).is_some_and(|u| u.orders.is_empty() && !u.dead), "nothing of it reaches the air");
}

/// One that flies gets at what flies too, still in the air as it is hit, and at what stands on the
/// ground: from high over them or low under them, it goes off level with them, near enough to hurt them.
#[test]
fn a_flying_bomb_gets_at_what_flies() {
    for bomb in ["DART", "DIVER"] {
        for target in ["KITE", "POST"] {
            let mut sim = field();
            let bomb = put(&mut sim, bomb, 0, 200, 500);
            let target = put(&mut sim, target, 1, 700, 500);
            sim.put_in_flight(bomb, None);
            let flies = sim.unit_type(sim.unit(target).unwrap()).locomotion == Locomotion::Air;
            if flies {
                // (Round and round over the same ground, never landing.)
                sim.put_in_flight(target, None);
                for (x, z) in [(700, 560), (760, 500), (700, 500)] {
                    sim.step(&[Command::Order { player: 1, units: vec![target], order: Order::Patrol(FxVec3::from_ints(x, 60, z)), queue: true }]);
                }
            }
            sim.step(&[Command::Order { player: 0, units: vec![bomb], order: Order::Attack(Target::Unit(target)), queue: false }]);
            let mut hit = false;
            for _ in 0..900 {
                assert!(!flies || sim.unit(target).is_some_and(|u| !u.landed), "in the air all the while");
                sim.step(&[]);
                hit = sim.unit(target).is_none_or(|u| u.health < sim.unit_type(u).max_health);
                if hit || sim.unit(bomb).is_none() {
                    break;
                }
            }
            assert!(hit, "hurt what it was sent at");
            assert!(sim.unit(bomb).is_none_or(|u| u.dead), "by going off");
        }
    }
}

/// Sent at a place, it comes down there.
#[test]
fn a_flying_bomb_comes_down_on_a_place() {
    let mut sim = field();
    let (bomb, post) = (put(&mut sim, "DIVER", 0, 200, 500), put(&mut sim, "POST", 1, 740, 500));
    sim.put_in_flight(bomb, None);
    sim.step(&[Command::Order { player: 0, units: vec![bomb], order: Order::Attack(Target::Ground(FxVec3::from_ints(700, 60, 500))), queue: false }]);
    let mut last = FxVec3::ZERO;
    for _ in 0..900 {
        let Some(u) = sim.unit(bomb) else { break };
        last = u.pos;
        sim.step(&[]);
    }
    assert!(sim.unit(bomb).is_none() && last.distance(FxVec3::from_ints(700, 60, 500)) <= Fx::from_int(24), "went off at {:?}", last.to_f32());
    assert!(sim.unit(post).is_some_and(|u| u.health < sim.unit_type(u).max_health), "its blast reaches what stands beside it");
}
