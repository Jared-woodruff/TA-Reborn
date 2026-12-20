//! Contract 1.1 (`sdk/wit`): what a module is told beside its turn (its own units' kills and
//! experience, its units hit and by whom, the ground's regions a row at a time, which the kit
//! keeps), and a module made for 1.0 played on as it was (`fixtures/example-contract-1.0.wasm`:
//! the kit's example as `ta-tools ai new --from example` and `ta-tools ai build` made it at 1.0).
//! Contract 1.2: the turns of a module made for it, every module's on the half second's first
//! tick, and those of one made for an earlier version, its own as they were.
//! The tests that run the kit's own modules skip where the toolchain has no WebAssembly target,
//! unless `TA_AI_MODULES_REQUIRED=1`.

mod common;

use std::sync::Mutex;

use ta_ai::Schedule;
use ta_ai_api::{Fx, MoveSpec};
use ta_ai_host::{AiFiles, Engine, ModuleAi};
use ta_sim::{Command, FxVec3, Sim, UnitId};

/// The kit's example made for contract 1.0.
const EXAMPLE_1_0: &[u8] = include_bytes!("fixtures/example-contract-1.0.wasm");

/// The source the fixture was made from: `sdk/examples/simple/src/lib.rs`'s SHA-256, its line ends
/// LF. While the example is the same, the fixture plays against it as it is built now.
const EXAMPLE_1_0_SOURCE: &str = "d2b12777633a15e1b72db793be60e4222ee49dda355e626cd976ce74d2cb1a9f";

/// Whether the kit's example is still the source the fixture was made from.
fn example_as_made() -> bool {
    use sha2::{Digest, Sha256};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sdk/examples/simple/src/lib.rs");
    let Ok(text) = std::fs::read_to_string(&path) else { return false };
    let sum = Sha256::digest(text.replace("\r\n", "\n").as_bytes());
    sum.iter().map(|b| format!("{b:02x}")).collect::<String>() == EXAMPLE_1_0_SOURCE
}

/// The lines the modules logged, kept to look at.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Keep;

impl log::Log for Keep {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target() == "ta_ai_module" || m.level() <= log::Level::Warn
    }

    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            LINES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(format!("{}", r.args()));
        }
    }

    fn flush(&self) {}
}

fn keep_lines() {
    if log::set_logger(&Keep).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// The lines logged so far that begin `start`, that beginning cut off.
fn lines_after(start: &str) -> Vec<String> {
    LINES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter_map(|l| l.strip_prefix(start).map(str::to_string)).collect()
}

fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn contains(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

/// `module` as player 0 of the made-up battle (seed 11) for three minutes of battle: its orders,
/// tick by tick, and the battle's checksum every second.
fn played(module: &[u8]) -> (Vec<(u64, Vec<Command>)>, Vec<u64>) {
    let mut sim = common::synthetic(2, 11);
    let mut ai = ModuleAi::new(Engine::shared(), module, 0, &[], &AiFiles::none(), &sim).expect("it starts");
    let (mut orders, mut sums) = (Vec::new(), Vec::new());
    for _ in 0..30 * 60 * 3 {
        let commands = ai.think(&sim).expect("it plays");
        if !commands.is_empty() {
            orders.push((sim.tick, commands.clone()));
        }
        sim.step(&commands);
        if sim.tick.is_multiple_of(30) {
            sums.push(sim.checksum());
        }
    }
    assert!(ai.thinks() > 100, "{} thinks", ai.thinks());
    (orders, sums)
}

/// A module made for contract 1.0 is taken by the mod check, starts and plays on this game's
/// contract, and plays exactly as the same module made for this one: what was added is told
/// beside what it had, and nothing it had changed. (Once the kit's example changes, the fixture
/// is no longer its source: it is then played alone.)
#[test]
fn a_module_made_for_contract_1_0_plays_on_as_it_did() {
    assert!(contains(EXAMPLE_1_0, b"ta-reborn:computer-player/battle@1.0.0"), "the fixture is made for 1.0");
    assert!(!contains(EXAMPLE_1_0, b"@1.1.0"));
    ta_data::validation::computers::inspect(EXAMPLE_1_0).expect("the mod check takes a module made for 1.0");
    common::with_stack(|| {
        let (orders, sums) = played(EXAMPLE_1_0);
        assert!(orders.len() > 10, "the module made for 1.0 gives orders: {}", orders.len());
        // (The same example, made for this contract by the kit as it is now.)
        let Some(modules) = common::modules() else { return };
        if !example_as_made() {
            eprintln!("The kit's example is no longer the fixture's source: the fixture played alone.");
            return;
        }
        let (orders_now, sums_now) = played(&modules.get("simple"));
        assert_eq!(orders.len(), orders_now.len(), "as many orders made for 1.0 as for 1.1");
        for (then, now) in orders.iter().zip(&orders_now) {
            assert_eq!(then, now, "the same orders made for 1.0 as for 1.1");
        }
        assert_eq!(sums, sums_now, "the same battle");
    });
}

/// A module's turns are those of the contract it was made for: one made for 1.0 (the fixture) has
/// a turn of its own, the players' turns spread over the half second as the game's own are; one
/// made for this contract (the kit's example as it is built now) thinks on the half second's first
/// tick, whichever player it plays, with every other made so.
#[test]
fn a_modules_turns_are_those_of_the_contract_it_was_made_for() {
    common::with_stack(|| {
        let sim = common::synthetic(4, 7);
        // The ticks of its first three seconds it thought on.
        let turns = |module: &[u8], player: u8| {
            let mut sim = sim.clone();
            let mut ai = ModuleAi::new(Engine::shared(), module, player, &[], &AiFiles::none(), &sim).expect("it starts");
            let mut thought = Vec::new();
            while sim.tick < 90 {
                let before = ai.thinks();
                let commands = ai.think(&sim).expect("it plays");
                if ai.thinks() > before {
                    thought.push(sim.tick);
                }
                assert_eq!(ai.due(&sim), ai.thinks() > before, "due on the ticks it thinks on alone (tick {})", sim.tick);
                sim.step(&commands);
            }
            (ai.made_for(), ai.schedule(), thought)
        };
        // (The second of four players: three ticks before the half second's first, as the game's
        // own second player of four thinks.)
        assert_eq!(turns(EXAMPLE_1_0, 1), ("1.0.0".to_string(), Schedule::Staggered, vec![12, 27, 42, 57, 72, 87]));
        assert!((0..90).filter(|&t| ta_ai::SkirmishAi::turn(1, t, 4, false)).eq([12, 27, 42, 57, 72, 87]));
        let Some(modules) = common::modules() else { return };
        for player in [1, 3] {
            let made_now = (ta_ai_api::CONTRACT_VERSION.to_string(), Schedule::Together, vec![0, 15, 30, 45, 60, 75]);
            assert_eq!(turns(&modules.get("simple"), player), made_now, "player {player}");
        }
    });
}

/// Its imports timed for its maker (`ta-tools soak --details`): each import's calls as it thinks,
/// `allowances.left` (linked by hand) among them, and the battle's snapshot each think; and
/// nothing it is told or charged changes for it.
#[test]
fn a_modules_imports_are_timed_for_its_maker() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let module = modules.get("misbehave");
        let run = |timed: bool| {
            let mut sim = common::synthetic(2, 5);
            let mut ai = ModuleAi::new(Engine::shared(), &module, 0, &options(&[("mode", "careful"), ("tag", "timed")]), &AiFiles::none(), &sim).unwrap();
            assert!(ai.import_times().is_none(), "not timed unless asked");
            ai.time_imports(timed);
            let mut seen = Vec::new();
            while ai.thinks() < 2 {
                let before = ai.thinks();
                let commands = ai.think(&sim).unwrap();
                if ai.thinks() > before {
                    seen.push((sim.tick, commands.clone(), ai.fuel_left(), ai.work_left()));
                }
                sim.step(&commands);
            }
            (seen, sim.checksum(), ai.import_times())
        };
        let (seen, sum, times) = run(true);
        let times = times.expect("timed");
        let calls = |name: &str| times.iter().find(|(n, _)| *n == name).map_or(0, |(_, t)| t.calls);
        assert_eq!(calls(ta_ai_host::SNAPSHOT), 2, "a snapshot a think: {times:?}");
        assert_eq!(calls("battle.turn"), 2, "{times:?}");
        assert!(calls("queries.height-at") > 1_000, "{times:?}");
        assert!(calls("allowances.left") > calls("queries.height-at"), "{times:?}");
        assert!(times.windows(2).all(|w| w[0].1.nanos >= w[1].1.nanos), "most time first: {times:?}");
        let (seen_untimed, sum_untimed, none) = run(false);
        assert!(none.is_none(), "not timed when asked not to be");
        assert_eq!(seen, seen_untimed, "the same orders, fuel and work left, timed or not");
        assert_eq!(sum, sum_untimed);
    });
}

/// A unit placed for the tests: the made-up map's cell, its centre.
fn cell(x: i64, z: i64) -> FxVec3 {
    FxVec3::from_ints(x * 16 + 8, 0, z * 16 + 8)
}

/// The units' fire and movement states: `fire` 0 holds fire, 2 fires at will; they hold their
/// ground.
fn hold(player: u8, units: Vec<UnitId>, fire: u8) -> Command {
    Command::SetStates { player, units, fire: Some(fire), movement: Some(0) }
}

/// A module is told the kills and experience of its own units alone (a player sees its own
/// units' ranks, no other's), as the kit's units carry them, rank and all.
#[test]
fn a_module_is_told_its_own_units_kills_and_experience_alone() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let mut sim = common::synthetic(2, 3);
        let commander = |sim: &Sim, p: u8| sim.units().find(|u| u.owner == p).unwrap().id;
        let (ours, theirs) = (commander(&sim, 0), commander(&sim, 1));
        sim.set_experience(ours, Fx::from_int(4));
        sim.set_experience(theirs, Fx::from_int(9));
        let mut ai = ModuleAi::new(Engine::shared(), &modules.get("misbehave"), 0, &options(&[("mode", "told"), ("tag", "vet")]), &AiFiles::none(), &sim).unwrap();
        while ai.thinks() == 0 {
            sim.step(&ai.think(&sim).unwrap());
        }
        let told = lines_after("player 0: told vet veterans: ");
        // (Four experience: 4/7 seasoned, hardened; theirs left out.)
        assert_eq!(told.first().map(String::as_str), Some(format!("{}:0:{}:2", ours.slot, Fx::from_int(4).0).as_str()), "{told:?}");
        assert_eq!(ta_ai_api::rank_of(Fx::from_int(4)), sim.unit(ours).unwrap().rank());
    });
}

/// A module is told its units hit since its last think, with the weapon, and who fired when its
/// side may know: an enemy in sight, or one on its radar; not one hidden from it.
#[test]
fn a_module_is_told_its_units_hit_and_by_whom_as_far_as_it_may_know() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let mut sim = common::synthetic(2, 3);
        let types = sim.types.clone();
        let ty = |name: &str| types.id(name).unwrap();
        let (tank, raider, power) = (ty("TANK"), ty("RAIDER"), ty("POWER"));
        let spawn = |sim: &mut Sim, t: usize, p: u8, at: FxVec3| sim.spawn_unit(t, p, at, 0, true).unwrap_or_else(|| panic!("a unit at {at:?}"));
        // In sight: a tank of ours on the level ground west of the hill, a raider of theirs
        // nine cells off firing at it.
        let seen_victim = spawn(&mut sim, tank, 0, cell(24, 64));
        let seen = spawn(&mut sim, raider, 1, cell(24, 73));
        // On radar alone: a power plant of ours (sight 150) and a raider of theirs 200 px east of
        // it, 600 px from our Commander (radar 700, sight 350).
        let radar_victim = spawn(&mut sim, power, 0, FxVec3::from_ints(728, 0, 328));
        let on_radar = spawn(&mut sim, raider, 1, FxVec3::from_ints(928, 0, 328));
        // Hidden: a tank of ours near their base (in their Commander's radar), shelled from 320
        // px by a tank of theirs aiming on radar, out of our tank's sight (300) and far from our
        // radar.
        let hidden_victim = spawn(&mut sim, tank, 0, cell(80, 106));
        let hidden = spawn(&mut sim, tank, 1, cell(80, 86));
        sim.set_radar_guided(hidden, true);
        let our_commander = sim.units().find(|u| u.owner == 0 && u.type_id == ty("COMMANDER")).unwrap().id;
        let their_commander = sim.units().find(|u| u.owner == 1 && u.type_id == ty("COMMANDER")).unwrap().id;
        sim.step(&[hold(0, vec![our_commander, seen_victim, radar_victim, hidden_victim], 0), hold(1, vec![their_commander], 0), hold(1, vec![seen, on_radar, hidden], 2)]);
        let weapon = |sim: &Sim, u: UnitId| sim.types.get(sim.unit(u).unwrap().type_id).weapons[0].unwrap();
        let (laser, cannon) = (weapon(&sim, seen), weapon(&sim, hidden));
        let mut ai = ModuleAi::new(Engine::shared(), &modules.get("misbehave"), 0, &options(&[("mode", "told"), ("tag", "hit")]), &AiFiles::none(), &sim).unwrap();
        let victims = [seen_victim, radar_victim, hidden_victim];
        let mut all_hit_at = None;
        for _ in 0..900 {
            let commands = ai.think(&sim).unwrap();
            sim.step(&commands);
            if all_hit_at.is_none() && victims.iter().all(|&v| sim.unit(v).is_some_and(|u| u.last_hit_tick > 0)) {
                all_hit_at = Some(sim.tick);
            }
            // (A turn more, to be told of the last.)
            if all_hit_at.is_some_and(|t| sim.tick > t + 30) {
                break;
            }
        }
        assert!(all_hit_at.is_some(), "the battle is not as the test expects: {:?}", victims.map(|v| sim.unit(v).map(|u| u.last_hit_tick)));
        let seen_by = |a: UnitId| sim.seen_by(sim.unit(a).unwrap(), 0);
        assert_eq!([seen_by(seen), seen_by(on_radar), seen_by(hidden)], [ta_ai_api::Seen::Visible, ta_ai_api::Seen::Radar, ta_ai_api::Seen::Hidden], "the battle is not as the test expects");
        // Every hit told: `<slot>:<tick>:<weapon>:<attacker>`, the last of each unit's since the
        // think before.
        let mut told: Vec<(u32, u64, String, String)> = Vec::new();
        for line in lines_after("player 0: told hit hits: ") {
            for hit in line.split(',').filter(|h| !h.is_empty()) {
                let parts: Vec<&str> = hit.split(':').collect();
                told.push((parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].to_string(), parts[3].to_string()));
            }
        }
        let by = |victim: UnitId| told.iter().filter(|t| t.0 == victim.slot).map(|t| (t.2.clone(), t.3.clone())).collect::<Vec<_>>();
        let named = |weapon: usize, attacker: Option<UnitId>| (weapon.to_string(), attacker.map_or("-".to_string(), |a| a.slot.to_string()));
        for (victim, weapon, attacker) in [(seen_victim, laser, Some(seen)), (radar_victim, laser, Some(on_radar)), (hidden_victim, cannon, None)] {
            let hits = by(victim);
            assert!(!hits.is_empty(), "unit {} told hit: {told:?}", victim.slot);
            assert!(hits.iter().all(|h| *h == named(weapon, attacker)), "unit {}: {hits:?}, not {:?}", victim.slot, named(weapon, attacker));
        }
        // Each hit told once: a unit's ticks rise from one think to the next.
        for victim in victims {
            let ticks: Vec<u64> = told.iter().filter(|t| t.0 == victim.slot).map(|t| t.1).collect();
            assert!(ticks.windows(2).all(|w| w[0] < w[1]), "unit {}: {ticks:?}", victim.slot);
        }
        // None of the enemy's units told hit; the game's look inside the battle (a test's) names
        // every attacker, the hidden one too.
        assert!(told.iter().all(|t| sim.unit_slots()[t.0 as usize].as_ref().is_none_or(|u| u.owner == 0)), "{told:?}");
        let mut whole = ta_ai::native::Window::default();
        whole.take(&sim, None);
        let shelled = whole.snapshot().hits.iter().find(|h| h.unit == hidden_victim).expect("the shelled tank among the hits since the battle began");
        assert_eq!((shelled.weapon, shelled.attacker), (Some(cannon), Some(hidden)));
    });
}

/// A module's unit destroyed between its turns is told hit all the same, once, the blow that ended
/// it: one shot down at a blow, with the weapon and who fired (on the module's radar); one that blew
/// itself up, with neither.
#[test]
fn a_module_is_told_its_units_destroyed_between_its_turns() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let mut sim = common::synthetic(2, 3);
        let types = sim.types.clone();
        let ty = |name: &str| types.id(name).unwrap();
        let spawn = |sim: &mut Sim, t: usize, p: u8, at: FxVec3| sim.spawn_unit(t, p, at, 0, true).unwrap_or_else(|| panic!("a unit at {at:?}"));
        // A power plant of ours worn to a sliver and a raider of theirs 200 px east of it, 600 px
        // from our Commander (on its radar alone); a tank of ours by our Commander, to blow itself
        // up.
        let sliver = spawn(&mut sim, ty("POWER"), 0, FxVec3::from_ints(728, 0, 328));
        let raider = spawn(&mut sim, ty("RAIDER"), 1, FxVec3::from_ints(928, 0, 328));
        let doomed = spawn(&mut sim, ty("TANK"), 0, cell(26, 26));
        sim.set_health(sliver, Fx::ONE);
        let our_commander = sim.units().find(|u| u.owner == 0 && u.type_id == ty("COMMANDER")).unwrap().id;
        let their_commander = sim.units().find(|u| u.owner == 1 && u.type_id == ty("COMMANDER")).unwrap().id;
        sim.step(&[
            hold(0, vec![our_commander, sliver, doomed], 0),
            hold(1, vec![their_commander], 0),
            hold(1, vec![raider], 2),
            Command::SelfDestruct { player: 0, units: vec![doomed] },
        ]);
        let laser = sim.types.get(sim.unit(raider).unwrap().type_id).weapons[0].unwrap();
        let mut ai = ModuleAi::new(Engine::shared(), &modules.get("misbehave"), 0, &options(&[("mode", "told"), ("tag", "lost")]), &AiFiles::none(), &sim).unwrap();
        let mut gone_at = None;
        for _ in 0..600 {
            let commands = ai.think(&sim).unwrap();
            sim.step(&commands);
            if gone_at.is_none() && sim.unit(sliver).is_none() && sim.unit(doomed).is_none() {
                gone_at = Some(sim.tick);
            }
            // (A turn more, to be told of the last.)
            if gone_at.is_some_and(|t| sim.tick > t + 30) {
                break;
            }
        }
        assert!(gone_at.is_some(), "the battle is not as the test expects: {:?}", [sliver, doomed].map(|u| sim.unit(u).map(|u| u.health)));
        assert_eq!(sim.seen_by(sim.unit(raider).unwrap(), 0), ta_ai_api::Seen::Radar, "the battle is not as the test expects");
        // Every hit told, `<slot>:<tick>:<weapon>:<attacker>`: the two gone, once each.
        let told: Vec<Vec<String>> = lines_after("player 0: told lost hits: ").iter().flat_map(|line| line.split(',').filter(|h| !h.is_empty()).map(|h| h.split(':').map(str::to_string).collect()).collect::<Vec<_>>()).collect();
        let of = |u: UnitId| told.iter().filter(|h| h[0] == u.slot.to_string()).map(|h| (h[2].clone(), h[3].clone())).collect::<Vec<_>>();
        assert_eq!(of(sliver), [(laser.to_string(), raider.slot.to_string())], "{told:?}");
        assert_eq!(of(doomed), [("-".to_string(), "-".to_string())], "{told:?}");
    });
}

/// The ground's regions, as a row of the map (`component-row`), are the regions of its cells one by
/// one (`component`); off the map, and for a movement class the battle has not, there is no row.
#[test]
fn a_row_of_regions_is_its_cells_regions() {
    let sim = common::synthetic(2, 3);
    let mut window = ta_ai::native::Window::default();
    window.take(&sim, Some(0));
    let mut specs: Vec<MoveSpec> = Vec::new();
    for t in &window.catalogue().types.types {
        if !specs.contains(&t.move_spec) {
            specs.push(t.move_spec);
        }
    }
    let (w, h) = (sim.world.width as i32, sim.world.height as i32);
    let mut rows = 0;
    for spec in &specs {
        for z in -2..h + 2 {
            match sim.world.component_row(spec, z) {
                Some(row) => {
                    assert!((0..h).contains(&z));
                    assert_eq!(row.len(), w as usize);
                    for x in 0..w {
                        assert_eq!(row[x as usize], sim.world.component(spec, (x, z)), "{spec:?} at {x},{z}");
                    }
                    rows += 1;
                }
                None => assert!(!(0..h).contains(&z) || (0..w).all(|x| sim.world.component(spec, (x, z)) == 0), "{spec:?}, row {z}"),
            }
        }
    }
    assert!(rows >= h, "the battle's classes have their rows");
    let none = MoveSpec { footprint: (7, 3), max_slope: 1, max_depth: 1, min_depth: 0, hover: false };
    assert!((0..h).all(|z| sim.world.component_row(&none, z).is_none()));
}

/// The kit keeps the ground's regions as it is first told them, a row at a time: a module reading
/// the whole map is answered as the game answers each cell, and asks the game nothing more for
/// them the next time.
#[test]
fn the_kit_keeps_the_grounds_regions() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let mut sim = common::synthetic(2, 3);
        let mut ai = ModuleAi::new(Engine::shared(), &modules.get("misbehave"), 0, &options(&[("mode", "told"), ("tag", "ground")]), &AiFiles::none(), &sim).unwrap();
        let mut used = Vec::new();
        while ai.thinks() < 2 {
            let before = ai.thinks();
            let commands = ai.think(&sim).unwrap();
            if ai.thinks() > before {
                used.push(ta_ai_host::THINK_WORK - ai.work_left());
            }
            sim.step(&commands);
        }
        // The digest the module made, against the game's own answers cell by cell.
        let mut window = ta_ai::native::Window::default();
        window.take(&sim, Some(0));
        let mut specs: Vec<MoveSpec> = Vec::new();
        for u in sim.units().filter(|u| u.owner == 0) {
            let spec = window.catalogue().types.get(u.type_id).move_spec;
            if !specs.contains(&spec) {
                specs.push(spec);
            }
        }
        specs.push(MoveSpec { footprint: (7, 3), max_slope: 1, max_depth: 1, min_depth: 0, hover: false });
        let (w, h) = (sim.world.width as i32, sim.world.height as i32);
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        for spec in &specs {
            for z in -1..=h {
                for x in -1..=w {
                    digest = (digest ^ sim.world.component(spec, (x, z)) as u64).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        let told = lines_after("player 0: told ground regions: ");
        let expected = format!("{} classes, {digest:016x}", specs.len());
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told.iter().all(|t| *t == expected), "{told:?}, not {expected}");
        // The first think asks for each row of its classes' regions; the second, for none: only
        // the class the battle has not costs it the game's work each cell, both times.
        let cells = ((w + 2) * (h + 2)) as i64;
        let per_cell = ta_ai_host::imports::CALL as i64;
        assert!(used[1] < used[0], "{used:?}");
        assert!(used[0] - used[1] >= (specs.len() as i64 - 1) * h as i64 * (per_cell + w as i64) / 2, "the rows asked for the first time: {used:?}");
        assert!(used[1] < (cells * per_cell) * 3 / 2, "the second think asks for no row: {used:?} (a class's cells one by one: {})", cells * per_cell);
    });
}
