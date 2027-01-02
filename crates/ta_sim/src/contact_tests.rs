//! What becomes of an attack order whose target goes out of its side's sight and radar, without
//! original assets: buildings are kept, what can move is looked for where it was last seen. And of what a
//! bomber finds for itself, and flies past. And what guns do about what is out of sight in their reach: they
//! stay on what they fired at, and fire back at what hits them.

use super::*;

/// A game of two on flat, open ground, 3,072 px a side, seen as far as the units see (500 px in
/// all but a BOMBER, whose bombs fall farther ahead of it than it sees, as TA's do), under TA's own
/// gravity.
fn field() -> Sim {
    let mut data = data_of(&[
        unit("BOMBER", "CanFly=1; CanMove=1; MaxVelocity=8; Acceleration=0.5; BrakeRate=1; TurnRate=500; CruiseAlt=150; StandingFireOrder=0; SightDistance=250; Weapon1=BOMB; FootprintX=1; FootprintZ=1;"),
        unit("GUNSHIP", "CanFly=1; CanMove=1; HoverAttack=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; SightDistance=500; Weapon1=GUN; FootprintX=1; FootprintZ=1;"),
        unit("TANK", "CanMove=1; MaxVelocity=3; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=500; Weapon1=GUN; FootprintX=2; FootprintZ=2;"),
        unit("TOWER", "SightDistance=500; Weapon1=GUN; FootprintX=2; FootprintZ=2;"),
        // (A missile a thousand seconds in the making: none is ready.)
        unit("SILO", "SightDistance=100; Weapon1=NUKE; FootprintX=2; FootprintZ=2;"),
        unit("SCOUT", "CanMove=1; MaxVelocity=3; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=500; FootprintX=1; FootprintZ=1;"),
        unit("ROVER", "CanMove=1; MaxVelocity=6; Acceleration=3; BrakeRate=3; TurnRate=4096; FootprintX=2; FootprintZ=2;"),
        unit("FACTORY", "MaxDamage=100000; FootprintX=6; FootprintZ=6;"),
        unit("LORRY", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; SightDistance=100; MaxDamage=300; FootprintX=2; FootprintZ=2;"),
        unit("TAKER", "CanMove=1; CanCapture=1; CanReclamate=1; BuildDistance=100; WorkerTime=100; MaxVelocity=3; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=300; FootprintX=1; FootprintZ=1;"),
        // (A stick of ten, the first let go to land short, as TA's are.)
        weapon_file("BOMB", "range=1280; reloadtime=6; burst=10; burstrate=0.1; dropped=1; commandfire=1; areaofeffect=128;"),
        weapon_file("GUN", "range=300; turret=1;"),
        // (They reach much farther than they see.)
        unit("BATTERY", "SightDistance=100; Weapon1=LONG; FootprintX=2; FootprintZ=2;"),
        unit("ARTILLERY", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=2048; SightDistance=100; Weapon1=LONG; FootprintX=2; FootprintZ=2;"),
        unit("CLOAKER", "CloakCost=1; MinCloakDistance=10; FootprintX=2; FootprintZ=2;"),
        unit("HOPPER", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; SightDistance=100; CanTeleport=1; TeleportTime=2; FootprintX=2; FootprintZ=2;"),
        // (A gunship that reaches farther than it sees, as the Rapier does.)
        unit("WATCHER", "CanFly=1; CanMove=1; HoverAttack=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=80; SightDistance=350; Weapon1=ROCKET; FootprintX=1; FootprintZ=1;"),
        weapon_file("ROCKET", "range=700; turret=1; reloadtime=1;"),
        weapon_file("LONG", "range=900; turret=1; reloadtime=1;"),
        weapon_file("NUKE", "range=3000; stockpile=1; commandfire=1; targetable=1; reloadtime=1000;"),
    ]);
    // (A bomb is enough for a LORRY.)
    let bomb = data.weapon_id("BOMB").unwrap();
    data.weapons[bomb].default_damage = 400.0;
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

/// An attack given on a unit that is out of sight and radar already ends as its turn comes: where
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

/// The targets of a queue (an area attack's, or those given with Shift) are each gone for where they were
/// last seen, though the scout that found them is gone before the second's turn: the unit went for the
/// first, and let the others go.
#[test]
fn queued_targets_are_kept_out_of_sight() {
    for name in ["TANK", "GUNSHIP", "BOMBER"] {
        let mut sim = field();
        let lorries: Vec<UnitId> = [(1700, 700), (2300, 1500), (1700, 2300)].iter().map(|&(x, z)| put(&mut sim, "LORRY", 1, x, z)).collect();
        let scouts: Vec<UnitId> = lorries.iter().map(|&l| { let p = place(&sim, l); put(&mut sim, "SCOUT", 0, p.x.to_int() + 60, p.z.to_int()) }).collect();
        let unit = put(&mut sim, name, 0, 500, 700);
        for _ in 0..12 { sim.step(&[]); }
        let attacks: Vec<Order> = lorries.iter().map(|&l| Order::Attack(Target::Unit(l))).collect();
        told(&mut sim, unit, &attacks);
        // (The last of them drives on a little while it is still seen: where it is then is what counts.)
        let on = FxVec3::from_ints(1850, 60, 2300);
        told(&mut sim, lorries[2], &[Order::Move(on)]);
        for _ in 0..120 { sim.step(&[]); }
        for scout in scouts { sim.remove_unit(scout); }
        assert_eq!(sim.unit(unit).unwrap().sightings().len(), if name == "TANK" { 3 } else { sim.unit(unit).unwrap().sightings().len() }, "{name}");
        let mut ticks = 0;
        while lorries.iter().any(|&l| sim.unit(l).is_some_and(|u| !u.dead)) {
            sim.step(&[]);
            ticks += 1;
            assert!(ticks < 30 * 150 && !orders(&sim, unit).is_empty(), "{name} let go of {:?} after {ticks} ticks", lorries.iter().map(|&l| sim.unit(l).is_some()).collect::<Vec<_>>());
        }
        for _ in 0..20 { sim.step(&[]); }
        assert!(sim.unit(unit).unwrap().sightings().is_empty(), "{name}: none of them is kept in mind");
    }
}

/// An aircraft whose target has got away looks for it in three places, where it was last seen (a plane:
/// where it would be by then, going on as it was) and to either side, and then flies back to where it
/// was sent from and lands there: it stopped in the air over the first of them, and landed in the
/// enemy's base. Anything else goes on a little along the way its target was going, and stays.
#[test]
fn an_aircraft_that_has_looked_in_vain_flies_home() {
    for name in ["BOMBER", "GUNSHIP", "TANK"] {
        let mut sim = field();
        let post = FxVec3::from_ints(500, 60, 500);
        let unit = put(&mut sim, name, 0, 500, 500);
        for _ in 0..200 { sim.step(&[]); }
        let lorry = put(&mut sim, "LORRY", 1, 1900, 1500);
        let scout = put(&mut sim, "SCOUT", 0, 1900, 1600);
        told(&mut sim, lorry, &[Order::Move(FxVec3::from_ints(2900, 60, 1500))]);
        for _ in 0..30 { sim.step(&[]); }
        told(&mut sim, unit, &[Order::Attack(Target::Unit(lorry))]);
        for _ in 0..3 { sim.step(&[]); }
        let seen = place(&sim, lorry);
        sim.remove_unit(scout);
        // (It is gone, and stays where it is.)
        let l = sim.unit_mut(lorry).unwrap();
        l.pos = FxVec3::from_ints(200, 60, 2900);
        l.orders.clear();
        sim.halt(lorry);
        let mut looked: Vec<FxVec3> = Vec::new();
        let mut home = false;
        for _ in 0..30 * 90 {
            sim.step(&[]);
            match orders(&sim, unit)[..] {
                [Order::Fight(p)] if looked.last() != Some(&p) => looked.push(p),
                [Order::Move(p)] => {
                    assert_eq!(p, post, "{name} is on its way to where it was sent from");
                    home = true;
                }
                [] => break,
                _ => {}
            }
        }
        assert!(orders(&sim, unit).is_empty(), "{name}: {:?}", orders(&sim, unit));
        let ahead = looked.iter().map(|p| (p.x - seen.x).to_int()).collect::<Vec<_>>();
        if name == "TANK" {
            assert_eq!(looked.len(), 2, "where it was seen, and on along its way: {looked:?}");
            assert!(looked[0].within_xz(seen, Fx::from_int(24)) && (540..=640).contains(&ahead[1]), "{looked:?} from {seen:?}");
            assert!(!home && place(&sim, unit).within_xz(looked[1], Fx::from_int(80)), "and stays there");
        } else {
            assert_eq!(looked.len(), 3, "{looked:?}");
            let first = if name == "BOMBER" { 300..=480 } else { -16..=16 };
            assert!(first.contains(&ahead[0]) && (looked[0].z - seen.z).abs() < Fx::from_int(16), "{name}: {looked:?} from {seen:?}");
            let sides: Vec<FxVec3> = looked[1..].iter().map(|&p| p - looked[0]).collect();
            assert!(sides.iter().all(|s| s.length_xz() > Fx::from_int(250)) && sides[0].x * sides[1].x + sides[0].z * sides[1].z < Fx::ZERO, "on either side of that: {looked:?}");
            assert!(home);
            for _ in 0..30 * 12 { sim.step(&[]); }
            assert!(sim.unit(unit).unwrap().landed && place(&sim, unit).within_xz(post, Fx::from_int(200)), "landed at {:?}", place(&sim, unit));
        }
    }
}

/// An aircraft that changes sides in the air is sent from where it is when its new owner gives it an order: looking
/// in vain it flies back there, not to where its old owner had it standing. Nor does it know what that one's units
/// had seen of its targets.
#[test]
fn an_aircraft_captured_in_the_air_is_sent_from_there() {
    let mut sim = field();
    let ship = put(&mut sim, "GUNSHIP", 0, 500, 500);
    let lorry = put(&mut sim, "LORRY", 1, 700, 500);
    for _ in 0..12 { sim.step(&[]); }
    told(&mut sim, ship, &[Order::Move(FxVec3::from_ints(1900, 60, 500)), Order::Attack(Target::Unit(lorry))]);
    for _ in 0..90 { sim.step(&[]); }
    let sent_from = |sim: &Sim| sim.unit(ship).unwrap().trail.as_ref().and_then(|t| t.post);
    let post = FxVec3::from_ints(500, 60, 500);
    let u = sim.unit(ship).unwrap();
    assert!(!u.landed && sent_from(&sim).is_some_and(|p| p.within_xz(post, Fx::ONE)) && !u.sightings().is_empty(), "on its way: {:?}", u.trail);
    sim.transfer_unit(ship, 1);
    let u = sim.unit(ship).unwrap();
    assert!(u.trail.is_none() && u.quarry.is_none());
    let here = place(&sim, ship);
    told(&mut sim, ship, &[Order::Move(FxVec3::from_ints(2500, 60, 500))]);
    assert_eq!(sent_from(&sim), Some(here));
}

/// Sent on an attack-move or a patrol with fire at will over what nobody else sees, a bomber comes round
/// for a lorry it has flown past, as it does for a building, until it is destroyed: it sees nothing that
/// it could still bomb on the same run. A lorry that is gone by then it comes round for once.
#[test]
fn a_bomber_comes_round_for_what_it_flew_past() {
    for patrol in [false, true] {
        for gone in [false, true] {
            let mut sim = field();
            let lorry = put(&mut sim, "LORRY", 1, 1500, 1500);
            let bomber = put(&mut sim, "BOMBER", 0, 400, 1500);
            let to = FxVec3::from_ints(2700, 60, 1500);
            sim.step(&[Command::SetStates { player: 0, units: vec![bomber], fire: Some(2), movement: None }]);
            told(&mut sim, bomber, &[if patrol { Order::Patrol(to) } else { Order::Fight(to) }]);
            let (mut sticks, mut last, mut rounds, mut west) = (0, 0, 0, false);
            for tick in 1..30 * 60 {
                sim.step(&[]);
                if sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == bomber)) {
                    sticks += (sticks == 0 || tick - last > 30) as i32;
                    last = tick;
                }
                let at = place(&sim, bomber).x;
                let after = sim.unit(bomber).unwrap().quarry;
                assert!(after.is_none_or(|q| q.on_the_way && !q.lost && q.unit == lorry), "{after:?}");
                if gone && at > Fx::from_int(1560) && sim.unit(lorry).is_some_and(|l| l.pos.x < Fx::from_int(2000)) {
                    sim.unit_mut(lorry).unwrap().pos = FxVec3::from_ints(2900, 60, 200);
                }
                let back = at < Fx::from_int(1480) && rounds > 0 || at > Fx::from_int(1560);
                if back && (at < Fx::from_int(1480)) != west || rounds == 0 && at > Fx::from_int(1560) {
                    west = at < Fx::from_int(1480);
                    rounds += 1;
                }
                if sim.unit(lorry).is_none_or(|l| l.dead) || orders(&sim, bomber).is_empty() { break; }
            }
            if gone {
                assert!(sticks <= 1 && (patrol || orders(&sim, bomber).is_empty()), "patrol {patrol}: {sticks} sticks of bombs, {:?}", orders(&sim, bomber));
                assert!(patrol || (2..=3).contains(&rounds), "one more look and on its way: {rounds}");
            } else {
                assert!(sticks > 0 && sim.unit(lorry).is_none_or(|l| l.dead), "patrol {patrol}: {sticks} sticks of bombs, and it stands there yet");
                assert!(!orders(&sim, bomber).is_empty(), "and it goes on its way");
            }
        }
    }
}

/// Its bombs on where it last saw a unit spare its own side there, as its bombs on what it sees do.
#[test]
fn a_bomber_coming_round_spares_its_own() {
    let mut sim = field();
    let lorry = put(&mut sim, "LORRY", 1, 1500, 1500);
    let bomber = put(&mut sim, "BOMBER", 0, 400, 1500);
    sim.step(&[Command::SetStates { player: 0, units: vec![bomber], fire: Some(2), movement: None }]);
    told(&mut sim, bomber, &[Order::Fight(FxVec3::from_ints(2700, 60, 1500))]);
    let mut ours = None;
    for _ in 0..30 * 40 {
        sim.step(&[]);
        assert!(!sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit, .. } if *unit == bomber)), "on its own {:?}", ours);
        if ours.is_none() && place(&sim, bomber).x > Fx::from_int(1560) {
            // (It has flown past. One of ours, blind, stands where it saw the other, that one gone.)
            sim.remove_unit(lorry);
            ours = Some(put(&mut sim, "ROVER", 0, 1500, 1500));
            let gone = put(&mut sim, "LORRY", 1, 200, 2900);
            let u = sim.unit_mut(bomber).unwrap();
            let q = u.quarry.expect("what it flew past");
            u.quarry = Some(crate::Quarry { unit: gone, ..q });
        }
        if orders(&sim, bomber).is_empty() { break; }
    }
    assert!(ours.is_some() && orders(&sim, bomber).is_empty());
}

/// A building is captured and taken apart though nobody sees it as the unit sets out: it stopped as the
/// scout that had found it was gone. What can move is let go, as before.
#[test]
fn work_on_an_enemy_building_goes_on_out_of_sight() {
    for work in [Order::Capture as fn(UnitId) -> Order, Order::ReclaimUnit] {
        for (what, goes_on) in [("FACTORY", true), ("LORRY", false)] {
            let mut sim = field();
            let theirs = put(&mut sim, what, 1, 1800, 1500);
            let scout = put(&mut sim, "SCOUT", 0, 1800, 1650);
            let taker = put(&mut sim, "TAKER", 0, 700, 1500);
            for _ in 0..12 { sim.step(&[]); }
            told(&mut sim, taker, &[work(theirs)]);
            sim.remove_unit(scout);
            for _ in 0..200 { sim.step(&[]); }
            assert_eq!(!orders(&sim, taker).is_empty(), goes_on, "{what}: {:?}", orders(&sim, taker));
            if goes_on {
                assert!(place(&sim, taker).x > Fx::from_int(1000), "it is on its way: {:?}", place(&sim, taker));
            }
        }
    }
}

/// A target of player 1's at (1500, 1500), seen by a scout of player 0's alone, in the reach of a gun of theirs
/// that stands at (1000, 1500) and is firing at it. And the scout is gone.
fn firing_on(what: &str, gun: &str) -> (Sim, UnitId, UnitId) {
    let mut sim = field();
    let gun = put(&mut sim, gun, 0, 1000, 1500);
    let target = put(&mut sim, what, 1, 1500, 1500);
    let scout = put(&mut sim, "SCOUT", 0, 1500, 1850);
    assert!(fires(&mut sim, gun, 60), "{what} is in sight");
    sim.remove_unit(scout);
    for _ in 0..12 { sim.step(&[]); }
    assert_eq!(sim.seen_by(sim.unit(target).unwrap(), 0), Seen::Hidden);
    (sim, gun, target)
}

/// What the first weapon of `gun` is on.
fn on(sim: &Sim, gun: UnitId) -> Option<Target> {
    sim.unit(gun).unwrap().weapons[0].target
}

/// A gun stays on what it fires at when that goes out of its side's sight, as TA's do: on what stands there for
/// as long as it stands, in the gun's reach. What drives about unseen it is off after ten seconds of that,
/// wherever it then is, and it takes on nothing else that it does not see.
#[test]
fn a_gun_stays_on_what_goes_out_of_sight() {
    for what in ["FACTORY", "ROVER"] {
        let (mut sim, gun, target) = firing_on(what, "BATTERY");
        put(&mut sim, "ROVER", 1, 1300, 1700);
        for second in 0..60 {
            assert!(fires(&mut sim, gun, 31) && on(&sim, gun) == Some(Target::Unit(target)), "{what}: second {second}");
        }
    }
    let (mut sim, gun, lorry) = firing_on("LORRY", "BATTERY");
    told(&mut sim, lorry, &[Order::Patrol(FxVec3::from_ints(1300, 60, 1500))]);
    let mut moving = 0;
    while on(&sim, gun).is_some() {
        sim.step(&[]);
        moving += u64::from(!sim.unit(lorry).unwrap().speed.is_zero());
        assert!(moving < 400, "a gun follows nothing through the fog for ever");
    }
    assert!((295..=302).contains(&moving), "for ten seconds of its moving: {moving} ticks");
    sim.take_events();
    assert!(!fires(&mut sim, gun, 90), "and it finds nothing that it does not see");
}

/// Out of the gun's reach it is let go, unseen, and not taken on again when it comes back unseen.
#[test]
fn what_leaves_a_guns_reach_out_of_sight_is_let_go() {
    let (mut sim, gun, rover) = firing_on("ROVER", "BATTERY");
    sim.unit_mut(rover).unwrap().pos = FxVec3::from_ints(2100, 60, 1500);
    sim.step(&[]);
    sim.step(&[]);
    assert_eq!(on(&sim, gun), None);
    sim.unit_mut(rover).unwrap().pos = FxVec3::from_ints(1500, 60, 1500);
    assert!(!fires(&mut sim, gun, 90), "nobody has seen it come back");
}

/// What cloaks is gone for the guns at once.
#[test]
fn what_cloaks_is_let_go() {
    let mut sim = field();
    let gun = put(&mut sim, "BATTERY", 0, 1000, 1500);
    let (target, _scout) = (put(&mut sim, "CLOAKER", 1, 1500, 1500), put(&mut sim, "SCOUT", 0, 1500, 1850));
    assert!(fires(&mut sim, gun, 60));
    sim.step(&[Command::SetCloak { player: 1, units: vec![target], on: true }]);
    for _ in 0..3 { sim.step(&[]); }
    assert!(sim.unit(target).unwrap().cloaked && on(&sim, gun).is_none());
}

/// Told to stop, a unit's guns let go of what is out of sight, and of that alone; and what teleports away from
/// under them is not followed to where it comes out.
#[test]
fn guns_told_to_stop_let_go_of_what_is_out_of_sight() {
    let (mut sim, gun, _) = firing_on("FACTORY", "BATTERY");
    told(&mut sim, gun, &[Order::Stop]);
    sim.step(&[]);
    assert!(on(&sim, gun).is_none() && !fires(&mut sim, gun, 90));
    let rover = put(&mut sim, "ROVER", 1, 1000, 1570);
    for _ in 0..20 { sim.step(&[]); }
    told(&mut sim, gun, &[Order::Stop]);
    sim.step(&[]);
    assert_eq!(on(&sim, gun), Some(Target::Unit(rover)), "in sight, it is fired on at will");

    let (mut sim, gun, hopper) = firing_on("HOPPER", "BATTERY");
    told(&mut sim, hopper, &[Order::Teleport(FxVec3::from_ints(1300, 60, 1100))]);
    for _ in 0..240 { sim.step(&[]); }
    assert!(place(&sim, hopper).within_xz(FxVec3::from_ints(1300, 60, 1100), Fx::from_int(40)), "{:?}", place(&sim, hopper));
    sim.take_events();
    assert!(on(&sim, gun).is_none() && !fires(&mut sim, gun, 90));
}

/// A gunship fires on at what drives out of its sight, from where it is: it strafes round what it sees, and not
/// after what it does not.
#[test]
fn a_gunship_does_not_go_round_what_it_does_not_see() {
    for order in [None, Some(())] {
        let mut sim = field();
        let (ship, lorry) = (put(&mut sim, "WATCHER", 0, 1000, 1500), put(&mut sim, "LORRY", 1, 1250, 1500));
        sim.put_in_flight(ship, None);
        sim.step(&[]);
        if order.is_some() { told(&mut sim, ship, &[Order::Attack(Target::Unit(lorry))]); }
        assert!(fires(&mut sim, ship, 90));
        // (It goes round it, in sight.)
        let from = place(&sim, ship);
        for _ in 0..60 { sim.step(&[]); }
        assert!(!place(&sim, ship).within_xz(from, Fx::from_int(40)), "{order:?}");
        // (Out of its sight, as if behind a hill, and off.)
        let (at, out) = (place(&sim, ship), place(&sim, lorry));
        let away = (out - at).xz();
        sim.unit_mut(lorry).unwrap().pos = out + away.scale(Fx::from_int(200) / away.length_xz());
        for _ in 0..12 { sim.step(&[]); }
        assert_eq!(sim.seen_by(sim.unit(lorry).unwrap(), 0), Seen::Hidden, "{order:?}");
        // (It comes to rest.)
        for _ in 0..30 { sim.step(&[]); }
        let rest = place(&sim, ship);
        for second in 0..20 {
            assert!(fires(&mut sim, ship, 31), "{order:?}: second {second}");
            assert!(place(&sim, ship).within_xz(rest, Fx::from_int(8)), "{order:?}: second {second}: from {rest:?} to {:?}", place(&sim, ship));
        }
    }
}

/// An enemy that comes into sight is taken on in place of the one that is out of it.
#[test]
fn an_enemy_in_sight_comes_before_one_that_is_out_of_it() {
    let (mut sim, gun, _) = firing_on("FACTORY", "BATTERY");
    let near = put(&mut sim, "ROVER", 1, 1000, 1570);
    for _ in 0..20 { sim.step(&[]); }
    assert_eq!(on(&sim, gun), Some(Target::Unit(near)));
}

/// A unit fires back at what hits it from out of its side's sight, as TA's do, if it may fire at all and reaches it:
/// the unit that is hit alone, not the one beside it.
#[test]
fn hit_from_out_of_sight_a_unit_fires_back() {
    for (gun, at, state, answers) in [("BATTERY", 1000, 2, true), ("BATTERY", 1000, 1, true), ("BATTERY", 1000, 0, false), ("TOWER", 1000, 2, false), ("ARTILLERY", 1000, 2, true)] {
        let mut sim = field();
        let (hit, beside) = (put(&mut sim, gun, 0, at, 1500), put(&mut sim, gun, 0, at, 1620));
        sim.step(&[Command::SetStates { player: 0, units: vec![hit, beside], fire: Some(state), movement: Some(0) }]);
        let theirs = put(&mut sim, "BATTERY", 1, 1800, 1500);
        let spotter = put(&mut sim, "SCOUT", 1, if gun == "TOWER" { 1510 } else { 1250 }, 1180);
        told(&mut sim, theirs, &[Order::Attack(Target::Unit(hit))]);
        assert!(fires(&mut sim, theirs, 60), "{gun}");
        let name = format!("{gun}, fire state {state}");
        // (Nobody of ours sees the gun, or the one that spots for it, but the towers, which see far.)
        assert_eq!(sim.seen_by(sim.unit(theirs).unwrap(), 0), Seen::Hidden, "{name}");
        let (mut back, mut other) = (false, false);
        for _ in 0..150 {
            sim.step(&[]);
            for e in sim.take_events() {
                if let SimEvent::WeaponFired { unit, .. } = e {
                    back |= unit == hit;
                    other |= unit == beside;
                }
            }
            assert!(on(&sim, hit).is_none_or(|t| t == Target::Unit(theirs)), "{name}");
        }
        assert_eq!((back, other), (answers, false), "{name}");
        sim.remove_unit(spotter);
    }
}

/// An attack order on what goes out of sight stands while the unit's guns have it in their reach and stay on it,
/// and the unit where it is: artillery drove into the enemy's lines to look for what it was hitting. Out of their
/// reach, or after ten seconds of driving about, it is looked for where it was last seen.
#[test]
fn an_attack_on_what_goes_out_of_sight_in_reach_goes_on_from_there() {
    let (mut sim, gun, lorry) = firing_on("LORRY", "ARTILLERY");
    let attack = Order::Attack(Target::Unit(lorry));
    let scout = put(&mut sim, "SCOUT", 0, 1500, 1850);
    for _ in 0..12 { sim.step(&[]); }
    told(&mut sim, gun, std::slice::from_ref(&attack));
    for _ in 0..12 { sim.step(&[]); }
    sim.remove_unit(scout);
    let (stands, seen) = (place(&sim, gun), place(&sim, lorry));
    for second in 0..20 {
        assert!(fires(&mut sim, gun, 31), "second {second}");
        assert_eq!((orders(&sim, gun), place(&sim, gun)), (vec![attack.clone()], stands), "second {second}");
    }
    // (Away out of its reach, some 420 px on.)
    told(&mut sim, lorry, &[Order::Move(FxVec3::from_ints(2900, 60, 1500))]);
    let mut ticks = 0;
    while orders(&sim, gun) == [attack.clone()] {
        sim.step(&[]);
        ticks += 1;
        assert!(ticks < 400 && place(&sim, gun).within_xz(stands, Fx::from_int(4)), "{ticks} ticks, at {:?}", place(&sim, gun));
    }
    assert!(ticks > 150, "{ticks}");
    assert!(matches!(orders(&sim, gun)[..], [Order::Fight(p)] if p.within_xz(seen, Fx::from_int(8))), "to where it was last seen, {seen:?}: {:?}", orders(&sim, gun));
}

/// On an attack-move a unit halts for what its guns stay on out of sight, as for what is in sight, and goes on
/// its way once that is out of its reach.
#[test]
fn an_attack_move_halts_for_what_its_guns_stay_on() {
    let (mut sim, gun, rover) = firing_on("ROVER", "ARTILLERY");
    let to = FxVec3::from_ints(2800, 60, 1500);
    told(&mut sim, gun, &[Order::Fight(to)]);
    for _ in 0..90 { sim.step(&[]); }
    assert!(place(&sim, gun).within_xz(FxVec3::from_ints(1000, 60, 1500), Fx::from_int(24)) && on(&sim, gun) == Some(Target::Unit(rover)), "{:?}", place(&sim, gun));
    sim.unit_mut(rover).unwrap().pos = FxVec3::from_ints(2900, 60, 2900);
    for _ in 0..90 { sim.step(&[]); }
    assert!(place(&sim, gun).x > Fx::from_int(1100), "{:?}", place(&sim, gun));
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
        Some(crate::Quarry { looks: 1, ..quarry }),
        Some(crate::Quarry { on_the_way: true, ..quarry }),
    ] {
        let mut other = sim.clone();
        other.unit_mut(tank).unwrap().quarry = change;
        assert_ne!(other.checksum(), sum, "{change:?}");
    }
    let mut other = sim.clone();
    other.unit_mut(tank).unwrap().weapons[0].contact += 1;
    assert_ne!(other.checksum(), sum, "how long its gun stays on it out of sight");
    let aside = FxVec3::from_ints(1, 0, 0);
    let changes: [fn(&mut crate::Trail, FxVec3); 5] =
        [|t, v| t.first = v, |t, v| t.going = v, |t, v| t.post = Some(v), |t, v| t.sightings[0].at = v, |t, v| t.sightings[0].going = v];
    for (k, change) in changes.iter().enumerate() {
        let mut other = sim.clone();
        change(other.unit_mut(tank).unwrap().trail.as_mut().expect("where its target was seen"), aside);
        assert_ne!(other.checksum(), sum, "change {k} of what it knows");
    }
}
