//! Weapons that take over what they would destroy (`captureonkill`) and those that use up the unit that
//! fires them (`diesonhit`): on made-up units, without the original's files.

use super::*;
use crate::combat::Hit;

/// A game of two on flat, open ground: what bites and what it bites. Nobody shoots unasked.
fn field() -> Sim {
    field_of(2)
}

/// The same for so many, each on a side of their own.
fn field_of(players: usize) -> Sim {
    let mut data = data_of(&[
        unit("BITER", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; Weapon1=BITE;"),
        unit("LEECH", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; DamageModifier=0.125; Weapon1=LAST;"),
        unit("TANK", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=2; FootprintZ=2; Category=ARM TANK; Weapon1=GUN;"),
        unit("SHIP", "FootprintX=2; FootprintZ=2; Category=SHIP NOTAIR;"),
        unit("SAFE", "FootprintX=2; FootprintZ=2; Capturable=0;"),
        unit("LEADER", "FootprintX=2; FootprintZ=2; Commander=1;"),
        unit("LIFTER", "CanFly=1; CanMove=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=2048; CruiseAlt=90; TransportCapacity=1; TransportSize=3; FootprintX=2; FootprintZ=2;"),
        unit("CRAWLER", "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1;"),
        unit("POST", "FootprintX=1; FootprintZ=1;"),
        unit("BLASTER", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; Weapon1=WIDE;"),
        unit("LANCER", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; Weapon1=THROUGH;"),
        unit("STUNNER", "CanMove=1; CanAttack=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=4096; FootprintX=1; FootprintZ=1; Weapon1=NUMB;"),
        weapon_file("BITE", "captureonkill=1; capturehealth=0.25; captureexempt=SHIP; capturecolors=1; [CAPTURESPAWN]{ After=2; Unit=CRAWLER; Count=3; }"),
        weapon_file("LAST", "captureonkill=1; diesonhit=1;"),
        weapon_file("WIDE", "captureonkill=1; diesonhit=1; areaofeffect=160;"),
        weapon_file("THROUGH", "captureonkill=1; diesonhit=1; noexplode=1;"),
        weapon_file("NUMB", "captureonkill=1; diesonhit=1; paralyzer=1;"),
        weapon_file("GUN", ""),
    ]);
    for w in &mut data.weapons {
        w.default_damage = 600.0;
        if w.no_explode {
            // (One shot of it: the next would go through what the first has just taken, a friend by then.)
            w.reload_time = 60.0;
        }
    }
    let mut sim = sim_of(data, players);
    for p in &mut sim.players {
        p.endless = true;
    }
    sim
}

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    let kind = sim.types.id(name).unwrap();
    let id = sim.spawn_unit(kind, owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap();
    sim.unit_mut(id).unwrap().fire_state = 0;
    id
}

/// `by`'s weapon hits `id` `times` times over, `player` the side whose shot it is.
fn bitten(sim: &mut Sim, id: UnitId, by: UnitId, player: u8, weapon: &str, times: u32) {
    let weapon = sim.weapon_types.by_name(weapon).unwrap().id;
    for _ in 0..times {
        sim.damage_unit(id, Fx::from_int(600), by, FxVec3::ZERO, Some(Hit { weapon, player: Some(player) }));
    }
    sim.step(&[]);
}

fn count(sim: &Sim, name: &str) -> usize {
    let kind = sim.types.id(name).unwrap();
    sim.units().filter(|u| u.type_id == kind && !u.dead).count()
}

#[test]
fn what_it_would_destroy_changes_sides_instead() {
    let mut sim = field();
    let biter = put(&mut sim, "BITER", 0, 200, 200);
    let tank = put(&mut sim, "TANK", 1, 300, 300);
    sim.unit_mut(biter).unwrap().fire_state = 2;
    sim.step(&[Command::Order { player: 1, units: vec![tank], order: Order::Move(FxVec3::from_ints(900, 60, 300)), queue: false }]);
    sim.take_events();
    bitten(&mut sim, tank, biter, 0, "BITE", 1);
    assert_eq!(sim.unit(tank).unwrap().owner, 1, "a blow it survives harms it as any other");
    bitten(&mut sim, tank, biter, 0, "BITE", 1);
    let u = sim.unit(tank).unwrap();
    assert!(u.owner == 0 && !u.dead && u.orders.is_empty(), "its side's now, its old orders gone");
    assert_eq!(u.health, Fx::from_int(250), "at the weapon's share of its health");
    assert_eq!((u.fire_state, sim.wears(u)), (2, 1), "it fires as its captor is told to, in the colours it had");
    assert_eq!((sim.players[0].unit_count, sim.players[1].unit_count), (2, 0));
    assert_eq!((sim.players[0].stats.kills, sim.unit(biter).unwrap().kills), (0, 0), "nobody's kill");
    assert!(sim.take_events().iter().any(|e| matches!(e, SimEvent::UnitTakenOver { from: 1, to: 0, .. })));
    // Given to somebody else since, it is that side's through and through.
    sim.transfer_unit(tank, 1);
    let u = sim.unit(tank).unwrap();
    assert!(sim.wears(u) == 1 && u.taken().is_none());
    // A weapon of another kind destroys it.
    bitten(&mut sim, tank, biter, 0, "GUN", 3);
    assert!(sim.unit(tank).is_none());
}

/// Taken once more it goes by the last weapon that took it: one that leaves colours leaves those it
/// wears, its first side's; one that leaves none puts it in its captor's.
#[test]
fn the_colours_it_had_stay_with_it_from_side_to_side() {
    for (weapon, wears) in [("BITE", 1), ("LAST", 2)] {
        let mut sim = field_of(3);
        let (first, second) = (put(&mut sim, "BITER", 0, 200, 200), put(&mut sim, "BITER", 2, 800, 800));
        let tank = put(&mut sim, "TANK", 1, 400, 400);
        bitten(&mut sim, tank, first, 0, "BITE", 2);
        assert_eq!((sim.unit(tank).unwrap().owner, sim.wears(sim.unit(tank).unwrap())), (0, 1));
        bitten(&mut sim, tank, second, 2, weapon, 1);
        let u = sim.unit(tank).unwrap();
        assert_eq!((u.owner, sim.wears(u)), (2, wears), "{weapon}");
        assert_eq!(sim.lets_out(u).count(), (weapon == "BITE") as usize, "only the last one's");
    }
}

#[test]
fn what_it_cannot_take_is_destroyed_as_ever() {
    let mut sim = field();
    let biter = put(&mut sim, "BITER", 0, 200, 200);
    for (k, name) in ["SHIP", "SAFE", "LEADER"].into_iter().enumerate() {
        let id = put(&mut sim, name, 1, 300 + 100 * k as i64, 300);
        bitten(&mut sim, id, biter, 0, "BITE", 2);
        assert!(sim.unit(id).is_none(), "{name}: spared by its weapon, kept by its mod, a Commander");
    }
    // Not finished.
    let kind = sim.types.id("TANK").unwrap();
    let frame = sim.spawn_unit(kind, 1, FxVec3::from_ints(300, 60, 500), 0, false).unwrap();
    bitten(&mut sim, frame, biter, 0, "BITE", 1);
    assert!(sim.unit(frame).is_none());
    // Its own side's, struck by mistake.
    let friend = put(&mut sim, "TANK", 0, 400, 500);
    bitten(&mut sim, friend, biter, 0, "BITE", 2);
    assert!(sim.unit(friend).is_none());
    // No room for it under the limit.
    sim.unit_limit = 1;
    let tank = put(&mut sim, "TANK", 1, 500, 500);
    bitten(&mut sim, tank, biter, 0, "BITE", 2);
    assert!(sim.unit(tank).is_none() && sim.players[0].unit_count == 1);
}

/// What it carries comes along, and is taken without the blow; the whole lot has to fit.
#[test]
fn its_cargo_changes_sides_with_it() {
    for limit in [2, 3] {
        let mut sim = field();
        let biter = put(&mut sim, "BITER", 0, 200, 200);
        let lifter = put(&mut sim, "LIFTER", 1, 300, 300);
        let tank = put(&mut sim, "TANK", 1, 300, 300);
        sim.unit_mut(tank).unwrap().carried_by = Some(lifter);
        sim.unit_mut(lifter).unwrap().cargo.push(tank);
        sim.unit_limit = limit;
        bitten(&mut sim, lifter, biter, 0, "BITE", 2);
        if limit == 2 {
            assert!(sim.unit(lifter).is_none(), "no room for both");
            continue;
        }
        let (l, t) = (sim.unit(lifter).unwrap(), sim.unit(tank).unwrap());
        assert_eq!((l.owner, t.owner, t.health), (0, 0, Fx::from_int(1000)));
        assert_eq!((sim.wears(l), sim.wears(t)), (1, 1));
        assert!(l.taken().unwrap().weapon.is_some() && t.taken().unwrap().weapon.is_none(), "only what was bitten lets anything out");
    }
}

#[test]
fn what_was_taken_lets_its_own_out_once_their_time_has_come() {
    for (waits, out) in [(20, 0), (70, 3)] {
        let mut sim = field();
        let biter = put(&mut sim, "BITER", 0, 200, 200);
        let tank = put(&mut sim, "TANK", 1, 400, 400);
        bitten(&mut sim, tank, biter, 0, "BITE", 2);
        for _ in 0..waits {
            sim.step(&[]);
        }
        let left: Vec<(u32, u64)> = sim.lets_out(sim.unit(tank).unwrap()).map(|(k, left)| (k.count, left)).collect();
        assert_eq!(left, [(3, 59_u64.saturating_sub(waits))], "told how long until then");
        sim.unit_mut(tank).unwrap().dead = true;
        sim.step(&[]);
        assert_eq!(count(&sim, "CRAWLER"), out, "{waits} ticks after");
        assert!(sim.units().all(|u| u.owner == 0), "of the side it died on");
    }
}

/// A shot still flying as its unit falls takes what it hits for the side it was fired by.
#[test]
fn a_shot_takes_for_the_side_that_fired_it() {
    let mut sim = field();
    let biter = put(&mut sim, "BITER", 0, 200, 200);
    put(&mut sim, "POST", 0, 900, 900);
    let tank = put(&mut sim, "TANK", 1, 300, 300);
    sim.unit_mut(biter).unwrap().dead = true;
    sim.step(&[]);
    assert!(sim.unit(biter).is_none());
    bitten(&mut sim, tank, biter, 0, "BITE", 2);
    assert_eq!(sim.unit(tank).unwrap().owner, 0);
}

/// Sent at an enemy, the leech is used up by its first hit; a shot that meets a friend or the ground
/// alone costs it nothing.
#[test]
fn a_unit_is_used_up_by_its_hit_of_an_enemy() {
    let sent_at = |target: fn(UnitId, FxVec3) -> Target, owner: u8| {
        let mut sim = field();
        let leech = put(&mut sim, "LEECH", 0, 200, 500);
        let tank = put(&mut sim, "TANK", owner, 400, 500);
        sim.unit_mut(tank).unwrap().health = Fx::from_int(100);
        sim.step(&[]);
        let at = sim.unit(tank).unwrap().pos;
        sim.step(&[Command::Order { player: 0, units: vec![leech], order: Order::Attack(target(tank, at)), queue: false }]);
        for _ in 0..120 {
            sim.step(&[]);
        }
        (sim.unit(leech).is_some(), sim.unit(tank).map(|u| u.owner), sim.players[1].stats.kills)
    };
    assert_eq!(sent_at(|id, _| Target::Unit(id), 1), (false, Some(0), 0), "gone, nobody's kill, and the tank is ours");
    assert_eq!(sent_at(|_, at| Target::Ground(at - FxVec3::from_ints(100, 0, 0)), 1), (true, Some(1), 0), "short of it");
    assert_eq!(sent_at(|_, at| Target::Ground(at), 0).0, true, "a friend");
}

/// What spares a unit from others' blows, its armour closed, what it has lived through, a battle of tougher
/// units, does not spare it from its own hand: used up by its first hit, or its countdown at an end, it is gone.
#[test]
fn nothing_spares_a_unit_from_its_own_hand() {
    for hits in [true, false] {
        let mut sim = field();
        sim.mutators.toughness = 16;
        let leech = put(&mut sim, "LEECH", 0, 200, 500);
        let tank = put(&mut sim, "TANK", 1, 400, 500);
        let u = sim.unit_mut(leech).unwrap();
        (u.armored, u.xp) = (true, Fx::from_int(50));
        sim.step(&[]);
        if hits {
            sim.step(&[Command::Order { player: 0, units: vec![leech], order: Order::Attack(Target::Unit(tank)), queue: false }]);
            while sim.unit(tank).unwrap().health == Fx::from_int(1000) {
                sim.step(&[]);
            }
        } else {
            sim.step(&[Command::SelfDestruct { player: 0, units: vec![leech] }]);
            let at = sim.unit(leech).unwrap().self_destruct_at.unwrap();
            while sim.tick + 1 < at {
                sim.step(&[]);
                assert!(sim.unit(leech).is_some(), "not before its time");
            }
            sim.step(&[]);
        }
        assert!(sim.unit(leech).is_none(), "gone at once: {}", if hits { "its hit" } else { "its countdown" });
        assert_eq!((sim.players[0].stats.kills, sim.players[1].stats.kills), (0, 0), "nobody's kill");
    }
}

/// Every way a weapon hits counts: a blast takes all round it that it would have destroyed, a shot that
/// harms what it passes through takes that one, and a paralyzer, which destroys nothing, takes nothing. Each
/// uses up its unit.
#[test]
fn a_blast_a_shot_passing_through_and_a_stun_are_hits_too() {
    let hits = |by: &str| {
        let mut sim = field();
        let by = put(&mut sim, by, 0, 200, 480);
        let tanks = [480, 528].map(|z| put(&mut sim, "TANK", 1, 400, z));
        for id in tanks {
            sim.unit_mut(id).unwrap().health = Fx::from_int(100);
        }
        sim.step(&[]);
        sim.step(&[Command::Order { player: 0, units: vec![by], order: Order::Attack(Target::Unit(tanks[0])), queue: false }]);
        for _ in 0..120 {
            sim.step(&[]);
        }
        (sim.unit(by).is_some(), tanks.map(|id| sim.unit(id).map(|u| u.owner)))
    };
    assert_eq!(hits("BLASTER"), (false, [Some(0), Some(0)]), "both in its blast");
    assert_eq!(hits("LANCER"), (false, [Some(0), Some(1)]), "the one it went through");
    assert_eq!(hits("STUNNER"), (false, [Some(1), Some(1)]));
}

/// The same on a copy of the battle, and known to its checksum.
#[test]
fn a_copy_of_the_battle_knows_what_was_taken() {
    let mut sim = field();
    let biter = put(&mut sim, "BITER", 0, 200, 200);
    let tank = put(&mut sim, "TANK", 1, 400, 400);
    bitten(&mut sim, tank, biter, 0, "BITE", 2);
    let mut copy = sim.clone();
    assert_eq!(copy.checksum(), sim.checksum());
    let mut other = sim.clone();
    other.unit_mut(tank).unwrap().unusual_mut().taken.as_mut().unwrap().since += 1;
    assert_ne!(other.checksum(), sim.checksum(), "when its brood comes out is part of the battle");
    for s in [&mut sim, &mut copy] {
        for _ in 0..70 {
            s.step(&[]);
        }
        s.unit_mut(tank).unwrap().dead = true;
        s.step(&[]);
    }
    assert_eq!((count(&sim, "CRAWLER"), sim.checksum()), (3, copy.checksum()));
}
