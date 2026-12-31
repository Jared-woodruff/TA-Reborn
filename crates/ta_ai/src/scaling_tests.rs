//! The economy's footing and growth on a mod's units, made up (no install needed): power where
//! the map allows it, the factories' units that can leave their yards, hands for the better
//! factories, metal makers chosen by what they take from the store, a factory's own army however
//! dear, and advanced factories as the economy grows. (TA: Escalation's computer players stalled
//! on each.)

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
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { tolerance=65535; range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
    std::fs::create_dir_all(dir.join("gamedata")).unwrap();
    std::fs::write(dir.join("gamedata/moveinfo.tdf"), "[CLASS0] { Name=TANKDH3; FootprintX=3; FootprintZ=3; MaxWaterDepth=255; MaxSlope=16; }").unwrap();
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
    let s = ai.survey(&w(&sim));
    let (plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let opts = [id(&sim, "WATERPOWER"), id(&sim, "POWER")];
    let task = ai.energy_task(&w(&sim), &s, w(&sim).unit(builder).unwrap(), &opts, &plan);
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
    let s = ai.survey(&w(&sim));
    let (plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
    let opts = [id(&sim, "BIGPOWER"), id(&sim, "POWER")];
    assert_eq!(ai.best_generator(&w(&sim), &s, &opts), Some(id(&sim, "BIGPOWER")));
    let task = ai.energy_task(&w(&sim), &s, w(&sim).unit(builder).unwrap(), &opts, &plan);
    assert!(matches!(task, Some(Task::Build(t, _)) if t == id(&sim, "POWER")), "{task:?}");
}

/// What a factory was told to make.
fn made(out: &[ta_ai_api::Command], factory: UnitId) -> Vec<usize> {
    out.iter()
        .filter_map(|c| match c {
            ta_ai_api::Command::Produce { factory: f, type_id, .. } if *f == factory => Some(*type_id),
            _ => None,
        })
        .collect()
}

/// A factory on dry land makes no unit the simulation takes for a ship (one that floats, and
/// nothing says where it goes): it could never leave the yard, and the factory waited for it for
/// good; a shipyard still launches them. Nor does such a unit, however big, keep the factory from
/// a site on dry land.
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
    ai.run_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert_eq!(made(&out, lab), vec![tank]);
    assert!(!ai.launches_ships(&w(&sim), lab_type) && ai.launches_ships(&w(&sim), yard), "a yard in the water launches what sails");
    assert!(ai.exit_open(&w(&sim), w(&sim).types.get(lab_type), FxVec3::from_ints(900, 60, 900)), "open ground: the tank drives out");
}

/// The mods' amphibious tanks float by their tags and drive all the same (their movement class asks for
/// no water): a factory on dry land sends them out as any other unit (TA: Escalation's Triton and Croc
/// stood for ever in the vehicle plant that had made them, and it made nothing more).
#[test]
fn a_factory_on_dry_land_sends_out_a_tank_that_floats() {
    let mut sim = game(
        &[
            ("LAB", "Builder=1; WorkerTime=30; FootprintX=4; FootprintZ=4; BuildTime=100;"),
            ("CROC", "CanMove=1; MaxVelocity=2; Floater=1; Upright=1; Digger=1; MovementClass=TANKDH3; TEDClass=TANK; Weapon1=GUN; MaxDamage=20000; FootprintX=3; FootprintZ=3;"),
            ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=GUN;"),
        ],
        &[("LAB", &["CROC", "TANK"])],
    );
    let lab = put(&mut sim, "LAB", 400, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let mut out = Vec::new();
    ai.run_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    assert_eq!(made(&out, lab), vec![id(&sim, "CROC")], "the better unit by far");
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
    let s = ai.survey(&w(&sim));
    assert_eq!(ai.factory_to_help(&w(&sim), &s, w(&sim).unit(helpers[0]).unwrap(), i64::MAX), Some(fact2), "farther, a tier higher");
    // Two at it already: the next goes to the nearer one.
    sim.step(&[Command::Order { player: 0, units: vec![helpers[1], helpers[2]], order: Order::Guard(fact2), queue: false }]);
    let s = ai.survey(&w(&sim));
    assert_eq!(ai.factory_to_help(&w(&sim), &s, w(&sim).unit(helpers[0]).unwrap(), i64::MAX), Some(fact1));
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
        let s = ai.survey(&w(sim));
        let (plan, _) = ai.start_builders(&w(sim), &s, &mut Vec::new());
        ai.maker_task(&w(sim), &s, w(&sim).unit(builder).unwrap(), &opts, &plan, false)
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

/// A unit no costlier than a factory of it is that factory's army, however dear (TA: Escalation's
/// tier 3 labs, some 24,000 each, turn out their army at 2,000 to 23,000: taken for experimentals,
/// two at a time at most and only from the level's minute for them, it left those labs to their few
/// cheaper units and their constructors, or idle); one dearer than every factory that makes it (or
/// than the cheaper of two), or made by none, is an experimental as before.
#[test]
fn a_factorys_own_army_is_no_experimental_however_dear() {
    let mut sim = game(
        &[
            ("LAB", "Builder=1; WorkerTime=1200; FootprintX=6; FootprintZ=6; BuildTime=100; BuildCostMetal=20000; BuildCostEnergy=240000;"),
            ("SMALLLAB", "Builder=1; WorkerTime=100; FootprintX=4; FootprintZ=4; BuildTime=100; BuildCostMetal=1000;"),
            ("HEAVY", "CanMove=1; MaxVelocity=1; Weapon1=GUN; BuildCostMetal=12000; MaxDamage=40000;"),
            ("GIANT", "CanMove=1; MaxVelocity=1; Weapon1=GUN; BuildCostMetal=100000; MaxDamage=400000;"),
            ("SHARED", "CanMove=1; MaxVelocity=1; Weapon1=GUN; BuildCostMetal=8000; MaxDamage=30000;"),
            ("LONE", "CanMove=1; MaxVelocity=1; Weapon1=GUN; BuildCostMetal=6000; MaxDamage=30000;"),
        ],
        &[("LAB", &["HEAVY", "GIANT", "SHARED"]), ("SMALLLAB", &["SHARED"])],
    );
    let lab = put(&mut sim, "LAB", 400, 400);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    {
        let experimental = |name: &str| ai.info[id(&sim, name)].experimental;
        assert!(!experimental("HEAVY"), "12,000 from a lab of 24,000: its army");
        assert!(experimental("GIANT"), "dearer than its lab");
        assert!(experimental("SHARED"), "dearer than the cheaper lab that makes it");
        assert!(experimental("LONE"), "made by no factory");
    }
    // Ten minutes in, long before the level's experimentals: the lab makes its army.
    let mut out = Vec::new();
    ai.run_factories(&w(&sim), &ai.survey(&w(&sim)), &mut out);
    let heavy = id(&sim, "HEAVY");
    assert!(out.iter().any(|c| matches!(c, ta_ai_api::Command::Produce { factory, type_id, .. } if *factory == lab && *type_id == heavy)), "{out:?}");
}

/// Once an advanced factory of ours stands, the factories the economy adds as it grows are
/// advanced ones where the builder can put one up (TA: Escalation's computer players stood up to
/// nine kbot labs, vehicle and air plants by forty minutes beside one or two advanced labs); a
/// basic one before, and while a kind of basic factory we have none of is due (an air plant).
#[test]
fn the_factories_added_as_the_economy_grows_are_advanced_once_one_stands() {
    let added = |advanced: bool, air: bool| -> Option<String> {
        let mut opts = vec!["LAB", "ADVLAB"];
        if air {
            opts.push("AIRLAB");
        }
        let mut sim = game(
            &[
                ("BUILD1", "Builder=1; WorkerTime=100; BuildDistance=200; CanMove=1; MaxVelocity=2; Category=LEVEL1;"),
                ("BUILD2", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; MaxVelocity=2; Category=LEVEL2;"),
                ("POWER", "EnergyMake=20; FootprintX=2; FootprintZ=2;"),
                ("LAB", "Builder=1; WorkerTime=100; FootprintX=4; FootprintZ=4; BuildTime=100;"),
                ("ADVLAB", "Builder=1; WorkerTime=300; FootprintX=4; FootprintZ=4; BuildTime=100; BuildCostMetal=2000;"),
                ("AIRLAB", "Builder=1; WorkerTime=100; FootprintX=4; FootprintZ=4; BuildTime=100;"),
                ("TANK", "CanMove=1; MaxVelocity=2; Weapon1=GUN;"),
                ("PLANE", "CanFly=1; CanMove=1; MaxVelocity=8; CruiseAlt=100; Weapon1=GUN;"),
            ],
            &[("BUILD1", opts.as_slice()), ("BUILD2", &["POWER"]), ("LAB", &["BUILD1", "TANK"]), ("ADVLAB", &["BUILD2", "TANK"]), ("AIRLAB", &["PLANE"])],
        );
        put(&mut sim, "LAB", 300, 600);
        if advanced {
            put(&mut sim, "ADVLAB", 600, 300);
        }
        let builder = put(&mut sim, "BUILD1", 500, 500);
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        let s = ai.survey(&w(&sim));
        let (plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
        let b = w(&sim).unit(builder).unwrap();
        let opts = w(&sim).unit_type(b).ai_build_options.clone();
        match ai.growth_factory_task(&w(&sim), &s, b, &opts, &plan) {
            Some(Task::Build(t, _)) => Some(sim.types.get(t).name.clone()),
            _ => None,
        }
    };
    assert_eq!(added(true, false).as_deref(), Some("ADVLAB"), "an advanced lab standing: another");
    assert_eq!(added(false, false).as_deref(), Some("LAB"), "none yet: a basic one, as before");
    assert_eq!(added(true, true).as_deref(), Some("AIRLAB"), "a kind of factory we have none of first");
}

/// With the power out and metal to spare a constructor puts up a plant before the next extractor,
/// free metal at its feet or not; with the power back, or metal short too, the extractor. What
/// counts is what is asked for: a side with nothing in store pays exactly what comes in, and by
/// the last digit of that four jobs in ten were another extractor.
#[test]
fn power_comes_before_metal_when_the_power_is_out() {
    let mut sim = game(
        &[BUILDER, ("POWER", "EnergyMake=20; FootprintX=2; FootprintZ=2;"), ("MINE", "ExtractsMetal=0.004; EnergyUse=2; FootprintX=2; FootprintZ=2;")],
        &[("BUILDER", &["POWER", "MINE"])],
    );
    let width = sim.world.width as usize;
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        std::sync::Arc::make_mut(&mut sim.world.metal)[(20 + dz) * width + 20 + dx] = 200;
    }
    let (power, mine) = (id(&sim, "POWER"), id(&sim, "MINE"));
    let builder = put(&mut sim, "BUILDER", 300, 300);
    for (store, metal, income, wanted, job) in [(0, 60, 50, 120, power), (0, 60, 50, 50, power), (90, 60, 500, 120, mine), (0, 20, 200, 120, mine)] {
        let e = &mut sim.players[0].economy;
        (e.energy, e.energy_income, e.energy_wanted) = (fx(100 * store), fx(income), fx(wanted));
        // (Paid: what came in, short of it by the last digit.)
        e.energy_expense = fx(income) - Fx::EPSILON;
        e.metal = fx(100 * metal);
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        (ai.energy_avg, ai.metal_avg) = (Fx::from_ratio(store, 100), Fx::from_ratio(metal, 100));
        let sim = w(&sim);
        let s = ai.survey(&sim);
        assert_eq!(ai.power_out(&s), store == 0 && income < wanted, "store {store}, {income} of {wanted}");
        let mut plan = Plan::default();
        let task = ai.builder_task(&sim, &s, sim.unit(builder).unwrap(), &mut plan);
        assert!(matches!(task, Some(Task::Build(t, _)) if t == job), "store {store}, metal {metal}, {income} of {wanted}: {task:?}, not {job}");
    }
}

/// The power out for a while, the metal store filling up and nobody at a power plant: a builder leaves what
/// it is at for a power plant: nothing gets on without one. While the metal is being spent the work goes
/// on, if slowly, and it stays (the Commander, in an opening with next to nothing coming in yet, left its
/// third extractor half built for minutes); and so it does at a plant, but for one so dear that what comes
/// in would be a quarter of an hour and more paying for it.
#[test]
fn a_frame_is_left_for_a_power_plant_only_while_metal_piles_up() {
    for (metal, at, income, leaves) in [(90, "HALL", 20, true), (30, "HALL", 20, false), (90, "POWER", 20, false), (90, "FUSION", 20, true), (30, "FUSION", 20, false), (90, "FUSION", 2000, false)] {
        let long = "FootprintX=2; FootprintZ=2; BuildTime=1000000; BuildCostEnergy=100000;";
        let mut sim = game(&[BUILDER, ("POWER", &format!("EnergyMake=20; {long}")), ("HALL", long), ("FUSION", &format!("EnergyMake=1000; {long}"))], &[("BUILDER", &["POWER", "HALL", "FUSION"])]);
        let (builder, power) = (put(&mut sim, "BUILDER", 300, 300), id(&sim, "POWER"));
        let build = Order::Build { type_id: id(&sim, at), pos: FxVec3::from_ints(368, 60, 304) };
        sim.step(&[Command::Order { player: 0, units: vec![builder], order: build, queue: false }]);
        for _ in 0..30 {
            sim.step(&[]);
        }
        assert!(sim.unit(builder).unwrap().build.is_some(), "at its frame, the {at}");
        let e = &mut sim.players[0].economy;
        (e.energy, e.energy_income, e.energy_wanted) = (Fx::ZERO, fx(income), fx(income + 300));
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        (ai.energy_avg, ai.metal_avg) = (Fx::ZERO, Fx::from_ratio(metal, 100));
        let sim = w(&sim);
        let s = ai.survey(&sim);
        let mut out = Vec::new();
        ai.run_builders(&sim, &s, &mut out);
        let left = sim_cmds(&out).iter().any(|c| matches!(c, Command::Order { units, order: Order::Build { type_id, .. }, queue: false, .. } if units == &[builder] && *type_id == power));
        assert_eq!(left, leaves, "at the {at} on {income} energy, the metal store {metal}% full: {out:?}");
    }
}

/// With the power out no geothermal plant is begun that what comes in would take many minutes to pay for
/// (TA's, 9,375 energy, on what a raid has left): a small one goes up first. On an income that pays for it
/// the vent is the best power there is, as with the power on.
#[test]
fn no_geothermal_plant_is_begun_in_the_dark_on_next_to_nothing() {
    for (income, stored, picked) in [(20, 0, "POWER"), (100, 0, "GEO"), (20, 50, "GEO")] {
        let units = [BUILDER, ("GEO", "EnergyMake=250; YardMap=GG GG; FootprintX=2; FootprintZ=2; BuildCostEnergy=9375;"), ("POWER", "EnergyMake=20; FootprintX=2; FootprintZ=2; BuildCostEnergy=800;")];
        let mut sim = game(&units, &[("BUILDER", &["GEO", "POWER"])]);
        sim.world.mark_geo((26, 26), (2, 2));
        let builder = put(&mut sim, "BUILDER", 300, 300);
        let e = &mut sim.players[0].economy;
        (e.energy, e.energy_income, e.energy_wanted) = (e.energy_capacity * stored / 100, fx(income), fx(300));
        let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
        ai.vents.push(map::Vent { pos: FxVec3::from_ints(27 * 16, 60, 27 * 16), avoid_until: 0, regions: Vec::new() });
        ai.energy_avg = Fx::from_ratio(stored, 100);
        let s = ai.survey(&w(&sim));
        let (plan, _) = ai.start_builders(&w(&sim), &s, &mut Vec::new());
        let opts = [id(&sim, "GEO"), id(&sim, "POWER")];
        let task = ai.energy_task(&w(&sim), &s, w(&sim).unit(builder).unwrap(), &opts, &plan);
        assert!(matches!(task, Some(Task::Build(t, _)) if t == id(&sim, picked)), "on {income} energy, the store {stored}% full: {task:?}");
    }
}
