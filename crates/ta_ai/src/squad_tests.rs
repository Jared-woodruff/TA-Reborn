//! The computer players and units that come by the squad (`SquadSize`): they are told what a factory has still to
//! make unit by unit, and order a squad as one unit.

use super::*;

#[test]
fn a_factorys_squads_are_told_unit_by_unit() {
    let mut sim = fixture_edit(|data| {
        let tank = data.unit_id("TANK").unwrap();
        (data.units[tank].squad.size, data.units[tank].build_time) = (4, 30_000.0);
    });
    let (factory, tank) = (sim.types.id("FACTORY").unwrap(), sim.types.id("TANK").unwrap());
    sim.set_starting_resources(0, fx(100_000), fx(100_000));
    let factory = sim.spawn_unit(factory, 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    sim.step(&[ta_sim::Command::Produce { player: 0, factory, type_id: tank, count: 2 }]);
    let ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let s = ai.survey(&w(&sim));
    let told = s.factories.iter().find(|f| f.id == factory).unwrap();
    assert_eq!(told.factory_queue.iter().copied().collect::<Vec<_>>(), vec![tank; 8], "two squads of four");
    assert_eq!(sim.unit(factory).unwrap().factory_queue.len(), 2, "two orders");
}
