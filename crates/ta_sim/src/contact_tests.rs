//! What becomes of an attack order whose target goes out of its side's sight and radar, without
//! original assets: buildings are kept, what can move is looked for where it was last seen.

use super::*;

/// A game of two on flat, open ground, 3,072 px a side, seen as far as the units see (500 px in
/// all but a BOMBER, whose bombs fall farther ahead of it than it sees, as TA's do), under TA's own
/// gravity.
fn field() -> Sim {
    let data = data_of(&[
        unit("BOMBER", "CanFly=1; CanMove=1; MaxVelocity=8; Acceleration=0.5; BrakeRate=1; TurnRate=500; CruiseAlt=150; StandingFireOrder=0; SightDistance=250; Weapon1=BOMB; FootprintX=1; FootprintZ=1;"),
        unit("GUNSHIP", "CanFly=1; CanMove=1; HoverAttack=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; SightDistance=500; Weapon1=GUN; FootprintX=1; FootprintZ=1;"),
        unit("TANK", "CanMove=1; MaxVelocity=3; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=500; Weapon1=GUN; FootprintX=2; FootprintZ=2;"),
        unit("TOWER", "SightDistance=500; Weapon1=GUN; FootprintX=2; FootprintZ=2;"),
        // (A missile a thousand seconds in the making: none is ready.)
        unit("SILO", "SightDistance=100; Weapon1=NUKE; FootprintX=2; FootprintZ=2;"),
        unit("SCOUT", "CanMove=1; MaxVelocity=3; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=500; FootprintX=1; FootprintZ=1;"),
        unit("ROVER", "CanMove=1; MaxVelocity=6; Acceleration=3; BrakeRate=3; TurnRate=4096; FootprintX=2; FootprintZ=2;"),
        unit("FACTORY", "MaxDamage=100000; FootprintX=6; FootprintZ=6;"),
        weapon_file("BOMB", "range=1280; reloadtime=6; dropped=1; commandfire=1; areaofeffect=128;"),
        weapon_file("GUN", "range=300; turret=1;"),
        weapon_file("NUKE", "range=3000; stockpile=1; commandfire=1; targetable=1; reloadtime=1000;"),
    ]);
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let cells = 192 * 192;
    let map = TntMap { width: 192, height: 192, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> =
        (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo { gravity: 112.0, ..Default::default() }, 0, &setups, 7);
    for p in &mut sim.players { p.endless = true; }
    sim
}

/// A finished unit of `name` for `owner` at (x, z), heading east.
fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 60, z), 16384, true).unwrap()
}

/// `unit` is given `order`s, the first in place of what it has.
fn told(sim: &mut Sim, unit: UnitId, orders: &[Order]) {
    let player = sim.unit(unit).unwrap().owner;
    let commands: Vec<Command> = orders.iter().enumerate().map(|(i, order)| Command::Order { player, units: vec![unit], order: order.clone(), queue: i > 0 }).collect();
    sim.step(&commands);
}

fn orders(sim: &Sim, unit: UnitId) -> Vec<Order> {
    sim.unit(unit).unwrap().orders.iter().cloned().collect()
}

fn place(sim: &Sim, unit: UnitId) -> FxVec3 {
    sim.unit(unit).unwrap().pos
}

/// Whether `unit` fires within `ticks`.
fn fires(sim: &mut Sim, unit: UnitId, ticks: usize) -> bool {
    (0..ticks).any(|_| {
        sim.step(&[]);
        sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit: u, .. } if *u == unit))
    })
}

/// A building an attack is ordered on is kept out of sight and radar, by every unit that can go
/// there: a bomber whose run carries it past the factory only it sees comes round and bombs it, on
/// hold fire as TA's are (it stopped past it, idle, and landed in the enemy's base); one sent at it
/// from across the map, as a computer player sends one at what a scout of its found, bombs it on
/// its first run; a tank drives up to it.
#[test]
fn an_attack_on_a_building_goes_on_out_of_sight() {
    let sim = field();
    for (name, near) in [("BOMBER", true), ("BOMBER", false), ("GUNSHIP", false), ("TANK", false)] {
        let mut sim = sim.clone();
        let factory = put(&mut sim, "FACTORY", 1, 1900, 1500);
        // (Past it, on its way from it, too far for its bombs; or far out of its sight.)
        let unit = put(&mut sim, name, 0, if near { 2080 } else { 500 }, 1500);
        if near { sim.put_in_flight(unit, None); }
        for _ in 0..12 { sim.step(&[]); }
        assert_eq!(sim.seen_by(sim.unit(factory).unwrap(), 0) != Seen::Hidden, near, "{name}");
        let attack = Order::Attack(Target::Unit(factory));
        told(&mut sim, unit, std::slice::from_ref(&attack));
        let mut lost = 0;
        let mut fired = false;
        for _ in 0..1200 {
            fired = fires(&mut sim, unit, 1);
            if fired { break; }
            assert_eq!(orders(&sim, unit), [attack.clone()], "{name} keeps its order");
            lost += usize::from(sim.seen_by(sim.unit(factory).unwrap(), 0) == Seen::Hidden);
        }
        assert!(lost > 30, "{name}: the factory out of sight on the way ({lost} ticks)");
        assert!(fired, "{name} attacks the factory");
    }
}

/// A unit that cannot move keeps a building within its reach alone: a silo the one its missile is
/// being made for, a tower no other, which would only hold its gun for it.
#[test]
fn a_unit_that_cannot_move_keeps_a_building_within_its_reach() {
    let mut sim = field();
    let factory = put(&mut sim, "FACTORY", 1, 1900, 1500);
    let scout = put(&mut sim, "SCOUT", 0, 1600, 1500);
    let (silo, tower) = (put(&mut sim, "SILO", 0, 400, 1500), put(&mut sim, "TOWER", 0, 1400, 1400));
    let attack = Order::Attack(Target::Unit(factory));
    for _ in 0..12 { sim.step(&[]); }
    told(&mut sim, silo, std::slice::from_ref(&attack));
    told(&mut sim, tower, std::slice::from_ref(&attack));
    sim.step(&[]);
    assert_eq!((orders(&sim, silo).len(), orders(&sim, tower).len()), (1, 1), "in sight, both take it on");
    // The scout gone, and nothing else that sees it.
    sim.remove_unit(scout);
    for _ in 0..30 { sim.step(&[]); }
    assert_eq!(sim.seen_by(sim.unit(factory).unwrap(), 0), Seen::Hidden);
    assert_eq!(orders(&sim, silo), [attack], "the silo's waits for its missile");
    assert!(orders(&sim, tower).is_empty(), "the tower's, out of its reach, is over");
}

/// A target that can move, gone out of sight and radar, is looked for where its side last saw it,
/// on an attack-move in the order's place, and what is queued comes after that. Where it has gone
/// meanwhile gives nothing away: the attacker goes the same way wherever that is.
#[test]
fn an_attack_on_a_mobile_unit_goes_on_to_where_it_was_last_seen() {
    let start = field();
    let then = FxVec3::from_ints(600, 60, 2400);
    for name in ["TANK", "GUNSHIP", "BOMBER"] {
        let chase = |flees: FxVec3| {
            let mut sim = start.clone();
            let rover = put(&mut sim, "ROVER", 1, 1500, 1500);
            let unit = put(&mut sim, name, 0, if name == "BOMBER" { 1300 } else { 1050 }, 1500);
            for _ in 0..12 { sim.step(&[]); }
            assert_ne!(sim.seen_by(sim.unit(rover).unwrap(), 0), Seen::Hidden, "{name}: in sight at first");
            told(&mut sim, unit, &[Order::Attack(Target::Unit(rover)), Order::Move(then)]);
            // It is gone at once, twice as fast as anything could follow.
            let seen = place(&sim, rover);
            sim.unit_mut(rover).unwrap().pos = flees;
            let mut at = None;
            for _ in 0..12 {
                sim.step(&[]);
                if let [Order::Fight(p), Order::Move(m)] = orders(&sim, unit)[..] {
                    assert_eq!(m, then);
                    at = Some(p);
                    break;
                }
            }
            assert!(at.is_some_and(|p| p.within_xz(seen, Fx::from_int(8))), "{name}: on to {at:?}, for {seen:?}");
            // On its way there, then what was queued.
            let (mut nearest, mut path) = (Fx::from_int(10_000), Vec::new());
            for _ in 0..1500 {
                sim.step(&[]);
                path.push(place(&sim, unit));
                nearest = nearest.min(place(&sim, unit).distance_xz(seen));
                if orders(&sim, unit) == [Order::Move(then)] { break; }
            }
            assert_eq!(orders(&sim, unit), [Order::Move(then)], "{name}: having looked, it takes up what was queued");
            assert!(nearest < Fx::from_int(120), "{name} went to look: {nearest:?} px off at the nearest");
            path
        };
        let (north, south) = (chase(FxVec3::from_ints(2900, 60, 200)), chase(FxVec3::from_ints(2900, 60, 2900)));
        assert!(north == south, "{name} goes the same way wherever its target has fled to");
    }
}

/// Found again on the way, it is attacked again, by the order as it was given.
#[test]
fn a_target_found_again_is_attacked_again() {
    for order in [Order::Attack as fn(Target) -> Order, Order::ManualFire] {
        let mut sim = field();
        let rover = put(&mut sim, "ROVER", 1, 1500, 1500);
        let tank = put(&mut sim, "TANK", 0, 1050, 1500);
        for _ in 0..12 { sim.step(&[]); }
        let attack = order(Target::Unit(rover));
        told(&mut sim, tank, std::slice::from_ref(&attack));
        let flees = FxVec3::from_ints(1800, 60, 1500);
        sim.unit_mut(rover).unwrap().pos = flees;
        for _ in 0..12 { sim.step(&[]); }
        assert!(matches!(orders(&sim, tank)[..], [Order::Fight(_)]), "lost: {:?}", orders(&sim, tank));
        let found = (0..300).any(|_| {
            sim.step(&[]);
            orders(&sim, tank) == [attack.clone()]
        });
        assert!(found, "in sight again as the tank comes on");
        // (Killed, it is looked for no longer.)
        sim.remove_unit(rover);
        sim.step(&[]);
        sim.step(&[]);
        assert!(orders(&sim, tank).is_empty() && sim.unit(tank).unwrap().quarry.is_none(), "{:?}", orders(&sim, tank));
    }
}

/// An attack queued on a unit that is out of sight and radar once its turn comes ends there: where
/// that unit is its owner does not know, and is not shown. Nor does a unit that cannot move look.
#[test]
fn an_attack_on_a_hidden_unit_gives_nothing_away() {
    let mut sim = field();
    let rover = put(&mut sim, "ROVER", 1, 2000, 1500);
    let tank = put(&mut sim, "TANK", 0, 500, 500);
    let (tower, near) = (put(&mut sim, "TOWER", 0, 800, 2000), put(&mut sim, "ROVER", 1, 1000, 2000));
    for _ in 0..12 { sim.step(&[]); }
    let (first, last) = (FxVec3::from_ints(700, 60, 500), FxVec3::from_ints(500, 60, 900));
    told(&mut sim, tank, &[Order::Move(first), Order::Attack(Target::Unit(rover)), Order::Move(last)]);
    told(&mut sim, tower, &[Order::Attack(Target::Unit(near))]);
    let mut farthest = Fx::ZERO;
    for _ in 0..600 {
        sim.step(&[]);
        farthest = farthest.max(place(&sim, tank).x);
        assert!(!orders(&sim, tank).iter().any(|o| matches!(o, Order::Fight(_))), "{:?}", orders(&sim, tank));
    }
    assert!(orders(&sim, tank).is_empty() && place(&sim, tank).within_xz(last, Fx::from_int(64)), "the one after it: {:?}", place(&sim, tank));
    assert!(farthest < Fx::from_int(780), "not a step towards it: {farthest:?}");
    assert!(!orders(&sim, tower).is_empty(), "in sight");
    sim.unit_mut(near).unwrap().pos = FxVec3::from_ints(2900, 60, 2900);
    for _ in 0..12 { sim.step(&[]); }
    assert!(orders(&sim, tower).is_empty() && sim.unit(tower).unwrap().quarry.is_none(), "a tower cannot go and look");
}

/// Of two games alike but for where a target was last seen, or that it is lost, the checksums
/// differ.
#[test]
fn the_checksum_covers_where_a_target_was_last_seen() {
    let mut sim = field();
    let rover = put(&mut sim, "ROVER", 1, 1500, 1500);
    let tank = put(&mut sim, "TANK", 0, 1050, 1500);
    for _ in 0..12 { sim.step(&[]); }
    told(&mut sim, tank, &[Order::Attack(Target::Unit(rover))]);
    let quarry = sim.unit(tank).unwrap().quarry.expect("what it is after");
    assert!(quarry.unit == rover && !quarry.lost && quarry.at.within_xz(place(&sim, rover), Fx::ONE));
    let sum = sim.checksum();
    for change in [
        None,
        Some(crate::Quarry { at: quarry.at + FxVec3::from_ints(1, 0, 0), ..quarry }),
        Some(crate::Quarry { unit: tank, ..quarry }),
        Some(crate::Quarry { lost: true, ..quarry }),
        Some(crate::Quarry { run_in: true, ..quarry }),
        Some(crate::Quarry { manual: true, ..quarry }),
    ] {
        let mut other = sim.clone();
        other.unit_mut(tank).unwrap().quarry = change;
        assert_ne!(other.checksum(), sum, "{change:?}");
    }
}
