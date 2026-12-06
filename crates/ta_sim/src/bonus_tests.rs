//! A computer player's bonus (`bonus.rs`), with synthetic definitions; no installed assets
//! required: its income and build power so much more, its prices and storage as they were, the
//! other players' as they were.

use super::*;
use crate::AiBonus;

fn economy_data() -> GameData {
    data_of(&[
        unit("SOLAR", "EnergyMake=20; FootprintX=2; FootprintZ=2;"),
        unit("MAKER", "MetalMake=4; FootprintX=2; FootprintZ=2;"),
        unit("DEPOT", "MetalStorage=100000; EnergyStorage=100000; FootprintX=2; FootprintZ=2;"),
    ])
}

/// Two players with the same units: a solar collector, a metal maker and room to store what
/// they make; player 1 with `bonus`. Their figures after `ticks`.
fn incomes(bonus: AiBonus, ticks: u32) -> Sim {
    let mut sim = sim_of(economy_data(), 2);
    sim.set_ai_bonus(1, bonus);
    for player in 0..2u8 {
        let z = 200 + i64::from(player) * 400;
        for (k, name) in ["SOLAR", "MAKER", "DEPOT"].into_iter().enumerate() {
            sim.spawn_unit(sim.types.id(name).unwrap(), player, FxVec3::from_ints(200 + k as i64 * 100, 60, z), 0, true).unwrap();
        }
    }
    for _ in 0..ticks {
        sim.step(&[]);
    }
    sim
}

/// With +50% a player makes half again as much from the same units, a tick's income exactly
/// that (rounded towards zero, as every income is), and the interface's figures say so; its
/// storage is as it was, and the other player's income too.
#[test]
fn a_bonus_earns_half_again_as_much_from_the_same_units() {
    let sim = incomes(AiBonus::Plus50, 300);
    let (plain, more) = (&sim.players[0], &sim.players[1]);
    let tick = |income: Fx| income / TICKS_PER_SECOND;
    assert_eq!(more.economy.metal_income, AiBonus::Plus50.income(tick(plain.economy.metal_income)) * TICKS_PER_SECOND);
    assert_eq!(more.economy.energy_income, AiBonus::Plus50.income(tick(plain.economy.energy_income)) * TICKS_PER_SECOND);
    let ratio = |a: Fx, b: Fx| a.to_f64() / b.to_f64();
    assert!((ratio(more.economy.metal_income, plain.economy.metal_income) - 1.5).abs() < 1e-3, "metal: {:?} against {:?}", more.economy.metal_income, plain.economy.metal_income);
    assert!((ratio(more.economy.energy_income, plain.economy.energy_income) - 1.5).abs() < 1e-3);
    assert!((plain.economy.metal_income.to_f64() - 4.0).abs() < 0.01 && (plain.economy.energy_income.to_f64() - 20.0).abs() < 0.01, "the player without one makes what its units make");
    // Over ten seconds, all of it.
    assert!((ratio(more.stats.metal_produced, plain.stats.metal_produced) - 1.5).abs() < 1e-3);
    assert!((ratio(more.stats.energy_produced, plain.stats.energy_produced) - 1.5).abs() < 1e-3);
    assert_eq!((more.economy.metal_capacity, more.economy.energy_capacity), (plain.economy.metal_capacity, plain.economy.energy_capacity), "storage as it was");
    // The figures over the buildings add up to the income, as they do without one.
    let made: Fx = sim.units().filter(|u| u.owner == 1).map(|u| sim.unit_flows(u).metal_make).fold(Fx::ZERO, |a, b| a + b);
    assert_eq!(made, more.economy.metal_income, "the units' figures add up to the bonus income");
    // The other player's are as they would be with no bonus anywhere.
    let none = incomes(AiBonus::Off, 300);
    assert_eq!(none.players[0].economy.metal_income, plain.economy.metal_income);
    assert_eq!(none.players[0].stats.energy_produced, plain.stats.energy_produced);
    assert_eq!(none.players[1].economy.metal_income, none.players[0].economy.metal_income, "off: as everyone");
    // Every level: so much more.
    for (bonus, times) in [(AiBonus::Plus25, 1.25), (AiBonus::Plus100, 2.0)] {
        let sim = incomes(bonus, 60);
        let r = ratio(sim.players[1].economy.energy_income, sim.players[0].economy.energy_income);
        assert!((r - times).abs() < 1e-3, "{bonus:?}: {r}");
    }
}

/// What a player with a bonus reclaims from a feature (a rock's metal and energy) is so much
/// more too.
#[test]
fn a_bonus_reclaims_more_from_a_feature() {
    let data = data_of(&[
        unit("BUILDER", "Builder=1; WorkerTime=300; CanMove=1; MaxVelocity=1; BuildDistance=128; CanReclamate=1; FootprintX=1; FootprintZ=1;"),
        ("features/all/rock.tdf".into(), "[ROCK] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; metal=100; energy=40; }".into()),
    ]);
    let mut sim = sim_of(data, 2);
    sim.set_ai_bonus(1, AiBonus::Plus50);
    for player in 0..2u8 {
        let z = 200 + i64::from(player) * 400;
        let rock = sim.place_feature("ROCK", FxVec3::from_ints(400, 60, z), 0).unwrap();
        let builder = sim.spawn_unit(sim.types.id("BUILDER").unwrap(), player, FxVec3::from_ints(320, 60, z), 0, true).unwrap();
        sim.players[player as usize].economy.metal = Fx::ZERO;
        sim.players[player as usize].economy.energy = Fx::ZERO;
        sim.step(&[Command::Order { player, units: vec![builder], order: Order::Reclaim(rock), queue: false }]);
    }
    for _ in 0..600 {
        sim.step(&[]);
        if sim.features.iter().all(|f| !f.alive) {
            break;
        }
    }
    assert!(sim.features.iter().all(|f| !f.alive), "both rocks reclaimed");
    assert_eq!((sim.players[0].economy.metal, sim.players[0].economy.energy), (Fx::from_int(100), Fx::from_int(40)));
    assert_eq!((sim.players[1].economy.metal, sim.players[1].economy.energy), (Fx::from_int(150), Fx::from_int(60)));
}

/// The tick each player's first `type_name` was begun (work on it) and finished, `ticks` at most.
fn begun_and_finished(sim: &mut Sim, type_name: &str, ticks: u32) -> [(Option<u64>, Option<u64>); 2] {
    let t = sim.types.id(type_name).unwrap();
    let mut seen = [(None, None); 2];
    for _ in 0..ticks {
        sim.step(&[]);
        for player in 0..2u8 {
            let Some(u) = sim.units().find(|u| u.owner == player && u.type_id == t) else { continue };
            let s = &mut seen[player as usize];
            if s.0.is_none() && u.build_work > 0 {
                s.0 = Some(sim.tick);
            }
            if s.1.is_none() && u.is_complete() {
                s.1 = Some(sim.tick);
            }
        }
        if seen.iter().all(|s| s.1.is_some()) {
            break;
        }
    }
    seen
}

/// How long `seen` took, from the first work to the finish.
fn took(seen: (Option<u64>, Option<u64>)) -> u64 {
    let (Some(begun), Some(finished)) = seen else { panic!("not built: {seen:?}") };
    finished - begun
}

/// With +50% a constructor finishes the same building, and a factory the same unit, in two
/// thirds of the time, at the same price; the other player builds at its own pace.
#[test]
fn a_bonus_builds_in_two_thirds_of_the_time_at_the_same_price() {
    // A constructor's building (1,000 worker time at 30 a second: 1,000 ticks; 667 at 45).
    let mut sim = sim_of(construction_data(), 2);
    sim.set_ai_bonus(1, AiBonus::Plus50);
    let (builder, building) = (sim.types.id("BUILDER").unwrap(), sim.types.id("BUILDING").unwrap());
    let mut orders = Vec::new();
    for player in 0..2u8 {
        let z = 200 + i64::from(player) * 400;
        let b = sim.spawn_unit(builder, player, FxVec3::from_ints(300, 60, z), 0, true).unwrap();
        orders.push(Command::Order { player, units: vec![b], order: Order::Build { type_id: building, pos: FxVec3::from_ints(400, 60, z) }, queue: false });
    }
    let spent: Vec<Fx> = sim.players.iter().map(|p| p.economy.metal).collect();
    sim.step(&orders);
    let seen = begun_and_finished(&mut sim, "BUILDING", 1500);
    let (plain, more) = (took(seen[0]), took(seen[1]));
    assert!((999..=1001).contains(&plain), "without a bonus, its build time: {plain} ticks");
    assert!(more.abs_diff(plain * 2 / 3) <= 2, "two thirds of the time: {more} ticks against {plain}");
    for p in 0..2 {
        assert_eq!(spent[p] - sim.players[p].economy.metal, Fx::from_int(100), "player {p} paid its price, no more, no less");
        assert_eq!(sim.players[p].stats.metal_spent, Fx::from_int(100));
    }

    // A factory's unit, the same.
    let mut sim = sim_of(construction_data(), 2);
    sim.set_ai_bonus(1, AiBonus::Plus50);
    let (factory, tank) = (sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    let mut orders = Vec::new();
    for player in 0..2u8 {
        let f = sim.spawn_unit(factory, player, FxVec3::from_ints(300, 60, 200 + i64::from(player) * 400), 0, true).unwrap();
        // (No script in this fixture: the factory in the stance its script would put it in.)
        sim.unit_mut(f).unwrap().in_build_stance = true;
        orders.push(Command::Produce { player, factory: f, type_id: tank, count: 1 });
    }
    sim.step(&orders);
    let seen = begun_and_finished(&mut sim, "TANK", 1500);
    let (plain, more) = (took(seen[0]), took(seen[1]));
    assert!((999..=1001).contains(&plain), "without a bonus, its build time: {plain} ticks");
    assert!(more.abs_diff(plain * 2 / 3) <= 2, "two thirds of the time: {more} ticks against {plain}");
    assert_eq!(sim.players[0].stats.metal_spent, sim.players[1].stats.metal_spent, "the same price");
}

/// The bonus goes with the builder's player: helping an ally's building, the helper builds at
/// its own pace; the interface's figures for a builder's draw follow its pace.
#[test]
fn the_bonus_is_its_players_alone() {
    let mut sim = sim_of(construction_data(), 2);
    sim.set_team(1, 0);
    sim.set_ai_bonus(1, AiBonus::Plus100);
    assert_eq!((sim.ai_bonus(0), sim.ai_bonus(1), sim.ai_bonus(9)), (AiBonus::Off, AiBonus::Plus100, AiBonus::Off));
    let (builder, building) = (sim.types.id("BUILDER").unwrap(), sim.types.id("BUILDING").unwrap());
    let frame = sim.spawn_unit(building, 0, FxVec3::from_ints(400, 60, 300), 0, false).unwrap();
    let ours = sim.spawn_unit(builder, 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
    let ally = sim.spawn_unit(builder, 1, FxVec3::from_ints(500, 60, 300), 0, true).unwrap();
    let rate = sim.types.get(builder).work_rate;
    assert_eq!((sim.build_power(ours, rate), sim.build_power(ally, rate)), (rate, rate * 2));
    sim.step(&[Command::Order { player: 1, units: vec![ally], order: Order::Repair(frame), queue: false }]);
    for _ in 0..60 {
        sim.step(&[]);
    }
    let u = sim.unit(ally).unwrap();
    assert_eq!(u.build.map(|j| j.target), Some(frame), "the ally builds our frame");
    // (BuildTime 1,000 and 100 metal, at 60 a second: 6 metal a second.)
    let draw = sim.unit_flows(u);
    assert_eq!(draw.metal_use, Fx::from_int(6), "its draw at its own pace: {draw:?}");
    let _ = ours;
}
