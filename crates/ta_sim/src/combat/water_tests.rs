//! What TA's own units hit in and under the water: torpedoes everything that reaches into it,
//! surface weapons nothing wholly under it. They skip without an install.

use super::targeting_tests::{put_at, tas_battle};
use super::*;

/// Whether `shooter` fires within `ticks`, and whether `victim` loses health meanwhile (or dies).
fn fires_and_hurts(sim: &mut Sim, shooter: UnitId, victim: UnitId, ticks: u32) -> (bool, bool) {
    let start = sim.unit(victim).unwrap().health;
    let mut fired = false;
    for _ in 0..ticks {
        sim.step(&[]);
        fired |= sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == shooter));
        if fired && sim.unit(victim).is_none_or(|u| u.health < start) {
            break;
        }
    }
    (fired, sim.unit(victim).is_none_or(|u| u.health < start))
}

fn calm(sim: &mut Sim, id: UnitId) {
    let u = sim.unit_mut(id).unwrap();
    u.fire_state = 0;
    u.move_state = 0;
}

/// TA's submarines torpedo what floats on the water as well as what is under it: the Lurker and
/// the Snake each hit the other side's floating missile tower, the Defender - NS (0.3 px into the
/// water, 61 tall) and the Stinger (4 into it, 53 tall), whose collision spheres stand over the
/// water, out of the way of the torpedoes run under them; in deep water and on a shelf 10 and 3 px
/// deep, from 200 px and from 360 (past the 300 px their torpedoes' `weapontimer`, 3 s at 100 px
/// a second, ended their run at, short of their 400 px range). Destroyers and submarines are hit
/// as they were.
#[test]
fn submarines_torpedo_the_floating_missile_towers() {
    if tas_battle(150, 60).is_none() {
        eprintln!("TA install not found; skipping");
        return;
    }
    let mut misses = Vec::new();
    for (sub, targets) in [("ARMSUB", ["CORFRT", "CORROY", "CORSUB"]), ("CORSUB", ["ARMFRT", "ARMROY", "ARMSUB"])] {
        for target in targets {
            let towers = target.ends_with("FRT");
            let shelves: &[u8] = if towers { &[60, 140, 147] } else { &[60] };
            for &shelf in shelves {
                for distance in [200, 360] {
                    // (Sea level 150 over ground at 60, rising to `shelf` past x = 1,100.)
                    let mut sim = tas_battle(150, shelf).unwrap();
                    sim.los_enabled = false;
                    let x = if towers { 1300 } else { 1000 };
                    let victim = put_at(&mut sim, target, 1, x, 1000);
                    calm(&mut sim, victim);
                    let shooter = put_at(&mut sim, sub, 0, x - distance, 1000);
                    let (fired, hit) = fires_and_hurts(&mut sim, shooter, victim, 600);
                    if !(fired && hit) {
                        let depth = sim.world.depth_at(Fx::from_int(x), Fx::from_int(1000)).to_int();
                        misses.push(format!("{sub} on {target} in {depth} px of water from {distance} px: fired {fired}, hit {hit}"));
                    }
                }
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// A destroyer sent at a submarine 600 px off (in its guns' reach, 660, past its depth charges',
/// 400 and 410) closes to its depth charges' reach, its guns reaching nothing under the water,
/// and hits it: it stopped at its guns' reach and never fired.
#[test]
fn a_destroyer_sent_at_a_submarine_closes_to_its_depth_charges_reach() {
    if tas_battle(150, 60).is_none() {
        eprintln!("TA install not found; skipping");
        return;
    }
    for (destroyer, sub) in [("CORROY", "ARMSUB"), ("ARMROY", "CORSUB")] {
        let mut sim = tas_battle(150, 60).unwrap();
        sim.los_enabled = false;
        let ship = put_at(&mut sim, destroyer, 0, 500, 1000);
        let target = put_at(&mut sim, sub, 1, 1100, 1000);
        calm(&mut sim, target);
        sim.step(&[crate::Command::Order { player: 0, units: vec![ship], order: Order::Attack(Target::Unit(target)), queue: false }]);
        let (fired, hit) = fires_and_hurts(&mut sim, ship, target, 900);
        let at = sim.unit(ship).unwrap().pos.x.to_int();
        assert!(fired && hit, "{destroyer} on {sub}: fired {fired}, hit {hit}, the destroyer at x = {at}");
    }
}

/// TA's underwater buildings are wholly under the water however tall their models: the Skeeter
/// never fires on an underwater metal extractor, the Arm's (42 px tall) in 25 px of water or the
/// Core's (19 px) in 12, of its own accord or by an order, which ends; a submarine sinks them. A
/// Core amphibious K-bot (32 px tall) in 20 px of water is partly out of it, and both hit it; in
/// the deep, only the submarine.
#[test]
fn surface_weapons_never_take_on_tas_underwater_buildings() {
    if tas_battle(150, 60).is_none() {
        eprintln!("TA install not found; skipping");
        return;
    }
    // (target, the shelf's height under it: the water's depth there is 150 less that.)
    let cases = [("ARMUWMEX", 125, true), ("CORUWMEX", 138, true), ("CORAMPH", 130, false), ("CORAMPH", 60, true)];
    for (target, shelf, under) in cases {
        let x = if shelf == 60 { 900 } else { 1300 };
        let mut sim = tas_battle(150, shelf).unwrap();
        sim.los_enabled = false;
        let victim = put_at(&mut sim, target, 1, x, 1000);
        calm(&mut sim, victim);
        let v = sim.unit(victim).unwrap();
        let depth = sim.world.depth_at(v.pos.x, v.pos.z).to_int();
        assert!(sim.in_water(v), "{target} stands in {depth} px of water");
        assert_eq!(sim.submerged(v), under, "{target} in {depth} px of water, {} tall: wholly under it {under}", sim.unit_type(v).model.height.to_int());
        if target.ends_with("UWMEX") {
            assert!(v.pos.y + sim.unit_type(v).model.height > sim.world.sea_level, "{target}'s model reaches out of {depth} px of water");
        }
        // The Skeeter, 150 px off (in its laser's reach), at will and then ordered.
        let skeeter = put_at(&mut sim, "ARMPT", 0, x - 150, 1000);
        let at_will = fires_and_hurts(&mut sim, skeeter, victim, 150);
        assert_eq!(at_will, (!under, !under), "the Skeeter at will on {target} in {depth} px of water");
        if under {
            sim.step(&[crate::Command::Order { player: 0, units: vec![skeeter], order: Order::Attack(Target::Unit(victim)), queue: false }]);
            assert_eq!(fires_and_hurts(&mut sim, skeeter, victim, 90), (false, false), "nor by an order on {target}");
            assert!(sim.unit(skeeter).unwrap().orders.is_empty(), "the order on {target} ends");
        }
        // A submarine in the deep, 250 px off.
        let mut sim = tas_battle(150, shelf).unwrap();
        sim.los_enabled = false;
        let victim = put_at(&mut sim, target, 1, x, 1000);
        calm(&mut sim, victim);
        let sub = put_at(&mut sim, "ARMSUB", 0, x - 250, 1000);
        assert_eq!(fires_and_hurts(&mut sim, sub, victim, 600), (true, true), "the Lurker torpedoes {target} in {depth} px of water");
    }
}

/// A depth charge steers for its submarine only as long as TA's run lasted (its `weapontimer`,
/// 3 s), and runs on straight the rest of the way Reborn gives it to its range's end: one that
/// missed a submarine patrolling by circled round it, its turn wider than it could close, for as
/// long as six and a half seconds.
#[test]
fn a_depth_charge_steers_only_for_tas_run_and_then_runs_straight() {
    for (ship_name, sub_name) in [("CORROY", "ARMSUB"), ("ARMROY", "CORSUB")] {
        let Some(mut sim) = tas_battle(150, 60) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        sim.los_enabled = false;
        let ship = put_at(&mut sim, ship_name, 0, 800, 1000);
        let target = put_at(&mut sim, sub_name, 1, 800, 1250);
        calm(&mut sim, target);
        sim.step(&[
            crate::Command::Order { player: 0, units: vec![ship], order: Order::Attack(Target::Unit(target)), queue: false },
            crate::Command::Order { player: 1, units: vec![target], order: Order::Patrol(FxVec3::from_ints(1300, 150, 1250)), queue: false },
        ]);
        let mut tracks: std::collections::BTreeMap<u32, (usize, Vec<(u32, FxVec3)>)> = Default::default();
        for _ in 0..900 {
            sim.step(&[]);
            for p in sim.projectiles.iter().filter(|p| !p.dead && sim.weapon_types.get(p.weapon).def.name.contains("DEPTH")) {
                tracks.entry(p.id).or_insert((p.weapon, Vec::new())).1.push((p.age, p.vel));
            }
            if sim.unit(target).is_none() {
                break;
            }
        }
        assert!(tracks.len() >= 3, "{ship_name} fired its depth charges: {}", tracks.len());
        for (id, (weapon, track)) in &tracks {
            let w = sim.weapon_types.get(*weapon);
            assert!(w.guided_ticks < w.flight_ticks, "{} steers for {} of its {} ticks", w.def.name, w.guided_ticks, w.flight_ticks);
            let late: Vec<_> = track.iter().filter(|(age, _)| *age > w.guided_ticks + 1).map(|(_, v)| crate::fixed::heading_of(*v)).collect();
            assert!(late.windows(2).all(|h| h[0] == h[1]), "{ship_name}'s charge {id} turned after its run: {late:?}");
        }
    }
}

/// A depth charge fired at a spot of open water, with no enemy to go for, runs on straight the way
/// it was fired, at its depth, until its time is up: it steered for the spot, passed over it with
/// nothing there to burst on, and circled round it.
#[test]
fn a_depth_charge_fired_at_open_water_runs_straight_till_its_time_is_up() {
    let Some(mut sim) = tas_battle(150, 60) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    sim.los_enabled = false;
    let ship = put_at(&mut sim, "CORROY", 0, 800, 1000);
    sim.step(&[crate::Command::Order { player: 0, units: vec![ship], order: Order::Attack(Target::Ground(FxVec3::from_ints(800, 150, 1250))), queue: false }]);
    let mut track: Vec<(u32, FxVec3)> = Vec::new();
    let mut charge = None;
    for _ in 0..600 {
        sim.step(&[]);
        let p = sim.projectiles.iter().find(|p| !p.dead && sim.weapon_types.get(p.weapon).def.name.contains("DEPTH") && charge.is_none_or(|c| c == p.id));
        match p {
            Some(p) => {
                charge = Some(p.id);
                track.push((p.age, p.pos));
            }
            None if charge.is_some() => break,
            None => {}
        }
    }
    let w = sim.weapon_types.types.iter().find(|w| w.def.name == "COREDEPTHCHARGE").unwrap();
    let (last_age, _) = *track.last().expect("it fired");
    assert!(last_age + 2 >= w.flight_ticks, "it runs till its time is up: {last_age} of {} ticks", w.flight_ticks);
    let xs: Vec<i64> = track.iter().map(|(_, p)| p.x.to_int()).collect();
    assert!(xs.iter().all(|&x| (x - 800).abs() <= 2), "straight on the way it was fired, past the spot: {xs:?}");
    let zs: Vec<i64> = track.iter().map(|(_, p)| p.z.to_int()).collect();
    assert!(zs.windows(2).all(|z| z[1] > z[0]), "never turning back: {zs:?}");
    assert!(*zs.last().unwrap() > 1300, "on past the spot: {zs:?}");
}
