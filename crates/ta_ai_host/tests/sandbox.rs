//! Computer players made as mods, run in their sandbox: one that plays, and modules that misbehave
//! (the kit's `tests/misbehave`, told how by its options), each stopped the same way on every
//! computer and the game's own computer player put in its place. (Skipped where the toolchain has
//! no WebAssembly target, unless `TA_AI_MODULES_REQUIRED=1`.)

mod common;

use std::sync::{Mutex, OnceLock};

use ta_ai::{Difficulty, Persona, SkirmishAi};
use ta_ai_host::{Backend, Computer, Engine, Failure, ModuleAi};
use ta_sim::Sim;

fn engine(backend: Backend) -> &'static Engine {
    static CRANELIFT: OnceLock<Engine> = OnceLock::new();
    static PULLEY: OnceLock<Engine> = OnceLock::new();
    let cell = if backend == Backend::Cranelift { &CRANELIFT } else { &PULLEY };
    cell.get_or_init(|| Engine::new(backend).unwrap())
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
            lines().push(format!("{}", r.args()));
        }
    }

    fn flush(&self) {}
}

/// The lines kept so far (a test that failed while looking at them leaves them as they were).
fn lines() -> std::sync::MutexGuard<'static, Vec<String>> {
    LINES.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn keep_lines() {
    if log::set_logger(&Keep).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// The misbehaving module as player 0 of a made-up battle, `mode` from tick `at`.
fn misbehaving(mode: &str, at: u64) -> Option<(Sim, Result<ModuleAi, Failure>)> {
    misbehaving_on(Backend::Cranelift, mode, at)
}

/// The same, compiled by `backend`.
fn misbehaving_on(backend: Backend, mode: &str, at: u64) -> Option<(Sim, Result<ModuleAi, Failure>)> {
    misbehaving_with(backend, &[("mode", mode), ("at", &at.to_string())])
}

/// The same, with those options.
fn misbehaving_with(backend: Backend, opts: &[(&str, &str)]) -> Option<(Sim, Result<ModuleAi, Failure>)> {
    let module = common::modules()?.get("misbehave");
    let sim = common::synthetic(2, 3);
    let ai = ModuleAi::new(engine(backend), &module, 0, &options(opts), &sim);
    Some((sim, ai))
}

/// Plays until the module's think fails, at most `ticks`: the failure and its tick.
fn until_it_fails(sim: &mut Sim, ai: &mut ModuleAi, ticks: u64) -> Option<(Failure, u64)> {
    for _ in 0..ticks {
        match ai.think(sim) {
            Ok(commands) => sim.step(&commands),
            Err(f) => return Some((f, sim.tick)),
        }
    }
    None
}

#[test]
fn an_endless_loop_runs_out_of_fuel() {
    common::with_stack(|| {
        // Twice with Cranelift and once with Pulley: stopped at the same think every time, as it
        // must be on every computer of a battle.
        let mut ticks = Vec::new();
        for backend in [Backend::Cranelift, Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_on(backend, "endless", 60) else { return };
            let mut ai = ai.unwrap();
            let (failure, tick) = until_it_fails(&mut sim, &mut ai, 300).expect("it fails");
            assert_eq!(failure, Failure::OutOfFuel, "{backend:?}");
            assert!(tick >= 60, "it thought as it should before: failed at {tick}");
            // Stopped for good.
            assert_eq!(ai.think(&sim).unwrap_err(), Failure::OutOfFuel);
            ticks.push(tick);
        }
        assert!(ticks.windows(2).all(|w| w[0] == w[1]), "the same think every time: {ticks:?}");
    });
}

#[test]
fn a_start_that_never_ends_runs_out_of_fuel() {
    common::with_stack(|| {
        let Some((_, ai)) = misbehaving("init-endless", 0) else { return };
        let Err(Failure::Start(why)) = ai else { panic!("it does not start") };
        assert!(why.contains("long"), "{why}");
    });
}

#[test]
fn a_refusal_to_start_is_the_modules_own() {
    common::with_stack(|| {
        let Some((_, ai)) = misbehaving("refuse", 0) else { return };
        assert_eq!(ai.err(), Some(Failure::Start("refused to start, as asked".into())));
    });
}

#[test]
fn a_memory_hog_is_stopped_at_its_limit() {
    common::with_stack(|| {
        // At the same think every time, whichever compiles it.
        let mut ticks = Vec::new();
        for backend in [Backend::Cranelift, Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_on(backend, "hog", 0) else { return };
            let (failure, tick) = until_it_fails(&mut sim, &mut ai.unwrap(), 60).expect("it fails");
            assert_eq!(failure, Failure::OverMemory, "{backend:?}");
            ticks.push(tick);
        }
        assert!(ticks.windows(2).all(|w| w[0] == w[1]), "the same think every time: {ticks:?}");
    });
}

#[test]
fn asking_the_game_too_much_is_stopped() {
    common::with_stack(|| {
        // Small questions, again and again; a search as far as the map reaches, again and again.
        for mode in ["flood", "search"] {
            let Some((mut sim, ai)) = misbehaving(mode, 0) else { return };
            let (failure, _) = until_it_fails(&mut sim, &mut ai.unwrap(), 60).expect("it fails");
            assert_eq!(failure, Failure::OverWork, "{mode}");
        }
    });
}

/// A search as far as a think's allowance lets it look takes no more of the game's time than the
/// allowance counts (the cells it may look at, ring by ring: not a square for every ring).
#[test]
fn a_far_search_takes_what_it_is_charged() {
    common::with_stack(|| {
        let Some((mut sim, ai)) = misbehaving("far-search", 0) else { return };
        let mut ai = ai.unwrap();
        let t = std::time::Instant::now();
        assert!(until_it_fails(&mut sim, &mut ai, 3 * 15).is_none(), "{:?}", ai.failure());
        // (Three searches of some 37 million cells each: well under a second, built for release.
        // Looking at a whole square for every ring, each would be some 38 billion.)
        assert!(t.elapsed() < std::time::Duration::from_secs(60), "{:?}", t.elapsed());
        assert!(ta_ai_host::THINK_WORK - ai.work_left() > 30_000_000, "charged for every cell it may look at");
    });
}

#[test]
fn calls_nested_too_deep_stop_it_at_the_same_think_everywhere() {
    common::with_stack(|| {
        // Twice with Cranelift and once with Pulley: frames differ from compiler to compiler,
        // the allowance is counted the same.
        let mut ticks = Vec::new();
        for backend in [Backend::Cranelift, Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_with(backend, &[("mode", "deep"), ("at", "60")]) else { return };
            let (failure, tick) = until_it_fails(&mut sim, &mut ai.unwrap(), 300).expect("it fails");
            assert_eq!(failure, Failure::TooDeep, "{backend:?}");
            assert!(tick >= 60, "it thought as it should before: failed at {tick}");
            ticks.push(tick);
        }
        assert!(ticks.windows(2).all(|w| w[0] == w[1]), "the same think every time: {ticks:?}");
    });
}

#[test]
fn calls_nested_within_the_allowance_play_on() {
    common::with_stack(|| {
        for backend in [Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_with(backend, &[("mode", "deep"), ("depth", "300")]) else { return };
            let mut ai = ai.unwrap();
            // (Every think nests as deep, and its frames come off the count as they return.)
            assert!(until_it_fails(&mut sim, &mut ai, 600).is_none(), "{backend:?}: {:?}", ai.failure());
        }
    });
}

#[test]
fn orders_it_may_not_give_stop_it() {
    common::with_stack(|| {
        for (mode, failure) in [
            ("other-player", Failure::BadOrders("a command for player 1".into())),
            ("too-many", Failure::BadOrders(format!("100000 commands in a think (at most {})", ta_ai_host::MAX_COMMANDS))),
        ] {
            let Some((mut sim, ai)) = misbehaving(mode, 30) else { return };
            assert_eq!(until_it_fails(&mut sim, &mut ai.unwrap(), 120).expect("it fails").0, failure, "{mode}");
        }
    });
}

#[test]
fn naming_what_the_battle_has_not_stops_it() {
    common::with_stack(|| {
        for mode in ["bad-type", "bad-query"] {
            let Some((mut sim, ai)) = misbehaving(mode, 0) else { return };
            let (failure, _) = until_it_fails(&mut sim, &mut ai.unwrap(), 60).expect("it fails");
            assert!(matches!(&failure, Failure::NoSuch(what) if what.starts_with("unit type 1000000")), "{mode}: {failure:?}");
        }
    });
}

#[test]
fn a_panic_stops_it_and_its_message_reaches_the_log() {
    keep_lines();
    common::with_stack(|| {
        let Some((mut sim, ai)) = misbehaving("panic", 45) else { return };
        let (failure, tick) = until_it_fails(&mut sim, &mut ai.unwrap(), 120).expect("it fails");
        assert!(matches!(&failure, Failure::Trap(why) if why.contains("unreachable")), "{failure:?}");
        let said = format!("misbehaving at tick {tick}, as asked");
        let lines = lines().clone();
        assert!(lines.iter().any(|l| l.starts_with("player 0: panicked at ") && l.ends_with(&said)), "the log says why: {lines:?}");
    });
}

#[test]
fn a_chatty_module_is_cut_short_and_plays_on() {
    keep_lines();
    common::with_stack(|| {
        let Some((mut sim, ai)) = misbehaving("chatty", 0) else { return };
        let mut ai = ai.unwrap();
        assert!(until_it_fails(&mut sim, &mut ai, 20).is_none(), "{:?}", ai.failure());
        let lines = lines().clone();
        let first = lines.iter().position(|l| l.starts_with("player 0: line 0 of tick")).expect("its first line");
        assert!(lines[first..].iter().any(|l| l.contains("(9936 more lines)")), "the rest counted");
    });
}

/// A module stopped, the game's own computer player plays on in its place from the same tick on
/// every computer.
#[test]
fn the_games_own_computer_player_takes_a_stopped_modules_place() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let module = modules.get("misbehave");
        let mut sim = common::synthetic(2, 5);
        let (mut computer, failed) = Computer::module(engine(Backend::Cranelift), &module, 0, &options(&[("mode", "panic"), ("at", "200")]), &sim);
        assert!(failed.is_none());
        let mut ordered_after = 0;
        for _ in 0..900 {
            let commands = computer.think(&sim);
            if computer.failure().is_some() {
                ordered_after += commands.len();
            }
            sim.step(&commands);
        }
        assert!(matches!(computer.failure(), Some(Failure::Trap(_))));
        assert!(matches!(computer, Computer::Module { stand_in: Some(_), .. }));
        assert!(ordered_after > 0, "the stand-in gives orders");
    });
}

/// A module plays a battle through: its Commander builds, its factory makes an army, its waves
/// go out (the kit's example against the game's own computer player).
#[test]
fn the_example_plays_a_battle() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let module = modules.get("simple");
        let mut sim = common::synthetic(2, 9);
        let mut example = ModuleAi::new(engine(Backend::Cranelift), &module, 0, &options(&[("wave", "4")]), &sim).unwrap();
        let mut theirs = SkirmishAi::with_persona(1, &sim, Difficulty::Easy, Persona::Balanced);
        let mut fights = 0;
        // Every unit of ours finished, by kind.
        let mut built: std::collections::BTreeMap<String, std::collections::BTreeSet<ta_sim::UnitId>> = Default::default();
        for _ in 0..10 * 60 * 30 {
            let mut commands = example.think(&sim).unwrap_or_else(|f| panic!("tick {}: {f}", sim.tick));
            fights += commands.iter().filter(|c| matches!(c, ta_sim::Command::Order { order: ta_ai_api::Order::Fight(_), .. })).count();
            commands.extend(theirs.think(&sim));
            sim.step(&commands);
            for u in sim.units().filter(|u| u.owner == 0 && u.is_complete()) {
                built.entry(sim.unit_type(u).name.clone()).or_default().insert(u.id);
            }
        }
        let count = |name: &str| built.get(name).map_or(0, |s| s.len());
        println!("ten minutes: {} extractors, {} power, {} factories, {} tanks, {} raiders built; {fights} waves", count("EXTRACTOR"), count("POWER"), count("FACTORY"), count("TANK"), count("RAIDER"));
        assert!(count("EXTRACTOR") >= 3 && count("POWER") >= 1 && count("FACTORY") >= 1, "{built:?}");
        assert!(count("TANK") + count("RAIDER") >= 4, "an army: {built:?}");
        assert!(fights >= 1, "a wave went out");
    });
}

/// Compiled or interpreted, a module decides the same, fuel for fuel: the turns' commands, the
/// battles' checksums and the fuel each think burned.
#[test]
fn cranelift_and_pulley_decide_the_same() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        for (name, opts) in [("misbehave", options(&[("mode", "echo")])), ("simple", options(&[("wave", "4")]))] {
            let module = modules.get(name);
            let mut sims = [common::synthetic(2, 13), common::synthetic(2, 13)];
            let mut ais: Vec<ModuleAi> = [Backend::Cranelift, Backend::Pulley].iter().zip(&sims).map(|(&b, sim)| ModuleAi::new(engine(b), &module, 0, &opts, sim).unwrap()).collect();
            let mut theirs: Vec<SkirmishAi> = sims.iter().map(|sim| SkirmishAi::with_persona(1, sim, Difficulty::Normal, Persona::Balanced)).collect();
            assert_eq!(ais[0].fuel_left(), ais[1].fuel_left(), "{name}: its start's fuel");
            for _ in 0..3 * 60 * 30 {
                let mut turn = Vec::new();
                for k in 0..2 {
                    let mut commands = ais[k].think(&sims[k]).unwrap_or_else(|f| panic!("{name} {k}: {f}"));
                    commands.extend(theirs[k].think(&sims[k]));
                    turn.push(commands);
                }
                assert_eq!(turn[0], turn[1], "{name}: tick {}", sims[0].tick);
                assert_eq!(ais[0].fuel_left(), ais[1].fuel_left(), "{name}: fuel at tick {}", sims[0].tick);
                assert_eq!(ais[0].work_left(), ais[1].work_left(), "{name}: work at tick {}", sims[0].tick);
                for (sim, commands) in sims.iter_mut().zip(&turn) {
                    sim.step(commands);
                }
                if sims[0].tick.is_multiple_of(30) {
                    assert_eq!(sims[0].checksum(), sims[1].checksum(), "{name}: tick {}", sims[0].tick);
                }
            }
        }
    });
}

/// What the starter kit, the largest module here, takes to compile on each backend and to start
/// on the made-up battle (`--ignored --nocapture`: a measure, not a check).
#[test]
#[ignore = "a measure"]
fn the_starters_compile_and_start_times() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let starter = modules.get("starter");
        let sim = common::synthetic(2, 21);
        for backend in [Backend::Cranelift, Backend::Pulley] {
            // (A fresh engine: none of its compiled components kept.)
            let engine = Engine::new(backend).unwrap();
            let t = std::time::Instant::now();
            engine.load(&starter).unwrap();
            let compiled = t.elapsed();
            let t = std::time::Instant::now();
            ModuleAi::new(&engine, &starter, 0, &[], &sim).unwrap();
            println!("the starter kit ({} bytes) on {backend:?}: compiled in {:.0} ms, started in {:.1} ms", starter.len(), compiled.as_secs_f64() * 1000.0, t.elapsed().as_secs_f64() * 1000.0);
        }
    });
}

/// The mod check (`ta_data::validation::computers`, what the launcher and `ta-tools validate-mod`
/// tell of a mod's computer players) reads the kit's modules as the game runs them: each a
/// component of the contract, as the game loads it; the module as the compiler leaves it, and a
/// component of another contract, refused by both.
#[test]
fn the_mod_check_reads_the_kits_modules_as_the_game_runs_them() {
    use ta_data::validation::computers::{Problem, inspect};
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        for name in ["simple", "starter", "misbehave"] {
            let component = modules.get(name);
            assert_eq!(inspect(&component), Ok(()), "{name}");
            Engine::shared().load(&component).unwrap_or_else(|f| panic!("{name}: {f}"));
            let core = modules.core(name);
            assert_eq!(inspect(&core), Err(Problem::Module), "{name}");
            assert!(Engine::shared().load(&core).is_err(), "{name}");
        }
        // (Another contract: the kit's own, its package renamed, which the game cannot start.)
        let simple = modules.core("simple");
        assert!(String::from_utf8_lossy(&simple).contains("ta-reborn:computer-player"), "the module names its contract");
        let other = replace(&simple, b"ta-reborn:computer-player", b"ta-reborn:computer-plaier");
        let component = wit_component::ComponentEncoder::default().module(&other).unwrap().validate(true).encode().unwrap();
        assert!(matches!(inspect(&component), Err(Problem::Imports(_))), "{:?}", inspect(&component));
        assert!(ModuleAi::new(Engine::shared(), &component, 0, &[], &common::synthetic(2, 21)).is_err());
    });
}

/// `bytes` with every `from` written as `to` (of its length).
fn replace(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut out = bytes.to_vec();
    let mut at = 0;
    while let Some(i) = out[at..].windows(from.len()).position(|w| w == from) {
        out[at + i..at + i + to.len()].copy_from_slice(to);
        at += i + to.len();
    }
    out
}
