//! The economy's footing on a mod's units, made up (no install needed): power where the map
//! allows it, the factories' units that can leave their yards, hands for the better factories,
//! and metal makers chosen by what they take from the store. (TA: Escalation's computer
//! players stalled on each.)

use super::*;

/// A made-up game of these units (name, FBI keys: a cost of 100 metal, 1,000 health and sight 100
/// unless given; GUN their weapon), the builders' and factories' options as given, on a flat dry
/// map 96 cells across, two players, ten minutes in on a grown economy.
fn game(units: &[(&str, &str)], options: &[(&str, &[&str])]) -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-ai-scaling-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    for (name, keys) in units {
        let cost = if keys.contains("BuildCostMetal") { "" } else { "BuildCostMetal=100;" };
        let health = if keys.contains("MaxDamage") { "" } else { "MaxDamage=1000;" };
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; SightDistance=100; {health} {cost} {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    for (name, list) in options {
        let unit = data.unit_id(name).unwrap();
        data.units[unit].build_options = list.iter().map(|s| s.to_string()).collect();
    }
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let cells = 96u32;
    let n = (cells * cells) as usize;
    let map = TntMap { width: cells, height: cells, sea_level: 0, heights: vec![60; n], features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let players: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    sim.start_spots = vec![FxVec3::from_ints(300, 0, 300), FxVec3::from_ints(1300, 0, 1300)];
    sim.players[0].start = sim.start_spots[0];
    sim.players[1].start = sim.start_spots[1];
    sim.tick = 10 * MINUTE;
    let e = &mut sim.players[0].economy;
    e.metal_capacity = fx(10_000);
    e.energy_capacity = fx(10_000);
    e.metal = fx(5000);
    e.energy = fx(10_000);
    e.metal_income = fx(30);
    e.energy_income = fx(1000);
    sim
}

fn id(sim: &Sim, name: &str) -> usize {
    sim.types.id(name).unwrap()
}

fn put(sim: &mut Sim, name: &str, x: i64, z: i64) -> UnitId {
    sim.spawn_unit(id(sim, name), 0, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
}

const BUILDER: (&str, &str) = ("BUILDER", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2;");

/// A building that asks for water at least 0 deep (TA: Escalation's floating wind generator,
/// `MinWaterDepth=0`) goes only where there is water, as the simulation places it: dry ground lies
/// below depth 0. Taken for a land building, it was the best plant there was, had no site on land,
/// and the Commander's opening built no power at all. A unit that moves keeps to the old rule.
#[test]
fn a_plant_for_water_of_no_depth_is_no_plant_for_dry_land() {
    let mut sim = game(
        &[
            BUILDER,
            ("WATERPOWER", "EnergyMake=30; MinWaterDepth=0; MaxWaterDepth=0; FootprintX=2; FootprintZ=2;"),
            ("POWER", "EnergyMake=20; MaxWaterDepth=0; FootprintX=2; FootprintZ=2;"),
            ("WADER", "CanMove=1; MaxVelocity=2; MinWaterDepth=0; Weapon1=GUN;"),
        ],
        &[("BUILDER", &["WATERPOWER", "POWER"])],
    );
    let builder = put(&mut sim, "BUILDER", 400, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert!(!ai.info[id(&sim, "WATERPOWER")].land, "water at least 0 deep: none on dry ground");
    assert!(ai.info[id(&sim, "POWER")].land);
    assert!(ai.info[id(&sim, "WADER")].land, "units that move as before");
    let s = ai.survey(&sim);
    let (plan, _) = ai.start_builders(&sim, &s, &mut Vec::new());
    let opts = [id(&sim, "WATERPOWER"), id(&sim, "POWER")];
    let task = ai.energy_task(&sim, &s, sim.unit(builder).unwrap(), &opts, &plan);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == id(&sim, "POWER")), "the plant dry land takes: {task:?}");
}

/// With no room anywhere for the best plant, and none of the other kind, the next best of its kind
/// goes up (it had built none).
#[test]
fn the_next_best_plant_goes_up_where_the_best_finds_no_room() {
    let mut sim = game(
        &[BUILDER, ("BIGPOWER", "EnergyMake=40; FootprintX=120; FootprintZ=120;"), ("POWER", "EnergyMake=20; FootprintX=2; FootprintZ=2;")],
        &[("BUILDER", &["BIGPOWER", "POWER"])],
    );
    let builder = put(&mut sim, "BUILDER", 400, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    let (plan, _) = ai.start_builders(&sim, &s, &mut Vec::new());
    let opts = [id(&sim, "BIGPOWER"), id(&sim, "POWER")];
    assert_eq!(ai.best_generator(&sim, &s, &opts), Some(id(&sim, "BIGPOWER")));
    let task = ai.energy_task(&sim, &s, sim.unit(builder).unwrap(), &opts, &plan);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == id(&sim, "POWER")), "{task:?}");
}

/// A factory on dry land makes no unit the simulation takes for a ship (one that floats with no
/// depth it keeps to: TA: Escalation's amphibious tanks and kbots): it could never leave the yard,
/// and the factory waited for it for good; a shipyard still launches them. Nor does such a unit,
/// however big, keep the factory from a site on dry land (TA: Escalation's Core gantry went up
/// nowhere).
#[test]
fn factories_on_dry_land_send_out_no_ships() {
    let mut sim = game(
        &[
            ("LAB", "Builder=1; WorkerTime=30; FootprintX=4; FootprintZ=4; BuildTime=100;"),
            ("YARD", "Builder=1; WorkerTime=30; FootprintX=4; FootprintZ=4; BuildTime=100; MinWaterDepth=20;"),
            ("FLOATER", "CanMove=1; MaxVelocity=2; Floater=1; Weapon1=GUN; MaxDamage=20000; FootprintX=6; FootprintZ=6;"),
            ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=GUN;"),
        ],
        &[("LAB", &["FLOATER", "TANK"]), ("YARD", &["FLOATER", "TANK"])],
    );
    let (lab_type, yard, floater, tank) = (id(&sim, "LAB"), id(&sim, "YARD"), id(&sim, "FLOATER"), id(&sim, "TANK"));
    assert_eq!(sim.types.get(floater).locomotion, Locomotion::Naval, "the simulation's reading: what floats and keeps to no depth sails");
    let lab = put(&mut sim, "LAB", 400, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert!(ai.info[floater].value > ai.info[tank].value, "the better unit by far");
    let mut out = Vec::new();
    ai.run_factories(&sim, &ai.survey(&sim), &mut out);
    let made = |f: UnitId| -> Vec<usize> {
        out.iter()
            .filter_map(|c| match c {
                Command::Produce { factory, type_id, .. } if *factory == f => Some(*type_id),
                _ => None,
            })
            .collect()
    };
    assert_eq!(made(lab), vec![tank]);
    assert!(!ai.launches_ships(&sim, lab_type) && ai.launches_ships(&sim, yard), "a yard in the water launches what sails");
    assert!(ai.exit_open(&sim, sim.types.get(lab_type), FxVec3::from_ints(900, 60, 900)), "open ground: the tank drives out");
}

/// Builders help a factory of a higher tier before a nearer one of a lower (two helpers a tier
/// at the same distance): the better units are where hands count most (TA: Escalation's tier 3
/// labs, alone, turn out a unit a minute or so).
#[test]
fn builders_help_the_higher_tier_first() {
    let mut sim = tier_fixture(2, 0);
    let fact1 = put(&mut sim, "FACT1", 300, 300);
    let fact2 = put(&mut sim, "FACT2", 900, 300);
    let (tank, build2) = (id(&sim, "TANK"), id(&sim, "BUILD2"));
    let helpers: Vec<UnitId> = (0..3).map(|i| sim.spawn_unit(build2, 0, FxVec3::from_ints(400, 60, 400 + 40 * i), 0, true).unwrap()).collect();
    sim.step(&[
        Command::Produce { player: 0, factory: fact1, type_id: tank, count: 5 },
        Command::Produce { player: 0, factory: fact2, type_id: tank, count: 5 },
    ]);
    let ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    assert_eq!(ai.factory_to_help(&sim, &s, sim.unit(helpers[0]).unwrap(), i64::MAX), Some(fact2), "farther, a tier higher");
    // Two at it already: the next goes to the nearer one.
    sim.step(&[Command::Order { player: 0, units: vec![helpers[1], helpers[2]], order: Order::Guard(fact2), queue: false }]);
    let s = ai.survey(&sim);
    assert_eq!(ai.factory_to_help(&sim, &s, sim.unit(helpers[0]).unwrap(), i64::MAX), Some(fact1));
}

/// A metal maker is chosen by what it takes from the store, its upkeep less the energy it makes
/// itself: one that turns its own energy into metal (TA: Escalation's Resource Generator) takes
/// none of a surplus and is not built for one. And past a score of makers, constructors of the
/// first tier build more while power is thrown away most of the time (the advanced ones have
/// other work), not otherwise.
#[test]
fn metal_makers_are_chosen_by_what_they_take_from_the_store() {
    let mut sim = game(
        &[
            BUILDER,
            ("MAKER", "EnergyUse=80; MakesMetal=1; ActivateWhenBuilt=1; OnOffable=1; FootprintX=2; FootprintZ=2; BuildCostMetal=20;"),
            ("GENMAKER", "EnergyMake=200; EnergyUse=200; MakesMetal=3; ActivateWhenBuilt=1; OnOffable=1; FootprintX=2; FootprintZ=2; BuildCostMetal=20;"),
            ("BUILD2", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2; Category=LEVEL2;"),
            ("EXTRACTOR", "ExtractsMetal=1; FootprintX=2; FootprintZ=2;"),
        ],
        &[("BUILDER", &["MAKER", "GENMAKER", "EXTRACTOR"]), ("BUILD2", &["EXTRACTOR"])],
    );
    let builder = put(&mut sim, "BUILDER", 400, 400);
    let (maker, genmaker) = (id(&sim, "MAKER"), id(&sim, "GENMAKER"));
    let opts = [maker, genmaker];
    let choose = |ai: &mut SkirmishAi, sim: &Sim| {
        let s = ai.survey(sim);
        let (plan, _) = ai.start_builders(sim, &s, &mut Vec::new());
        ai.maker_task(sim, &s, sim.unit(builder).unwrap(), &opts, &plan, false)
    };
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    assert_eq!(ai.info[genmaker].role, Role::MetalMaker);
    (ai.energy_avg, ai.metal_avg, ai.maker_room) = (Fx::ONE, Fx::ZERO, fx(1000));
    let task = choose(&mut ai, &sim);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == maker), "{task:?}");
    // A score of makers standing and an advanced constructor about.
    for i in 0..20 {
        put(&mut sim, "MAKER", 900 + 48 * (i % 5), 900 + 48 * (i / 5));
    }
    put(&mut sim, "BUILD2", 500, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    (ai.energy_avg, ai.metal_avg, ai.maker_room) = (Fx::ONE, Fx::ZERO, fx(3000));
    assert!(choose(&mut ai, &sim).is_none(), "left to the advanced constructors");
    ai.brimming = Fx::from_ratio(9, 10);
    let task = choose(&mut ai, &sim);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == maker), "power thrown away: {task:?}");
}
