//! Computer players made as mods, run in their sandbox: one that plays, and modules that misbehave
//! (the kit's `tests/misbehave`, told how by its options), each stopped the same way on every
//! computer and the game's own computer player put in its place. (Skipped where the toolchain has
//! no WebAssembly target, unless `TA_AI_MODULES_REQUIRED=1`.)

mod common;

use std::sync::{Mutex, OnceLock};

use ta_ai::{Difficulty, Persona, SkirmishAi};
use ta_ai_host::{AiFiles, Backend, Computer, Engine, Failure, ModuleAi};
use ta_sim::{FxVec3, Sim};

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
    let ai = ModuleAi::new(engine(backend), &module, 0, &options(opts), &AiFiles::none(), &sim);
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
            let mut ai = ai.unwrap();
            let (failure, tick) = until_it_fails(&mut sim, &mut ai, 60).expect("it fails");
            assert_eq!(failure, Failure::OverMemory, "{backend:?}");
            // (What it held let go at once, not kept to the battle's end; its figures kept.)
            assert!(!ai.running() && ai.memory() > 0, "{backend:?}");
            assert_eq!(ai.think(&sim), Err(Failure::OverMemory), "stopped for good");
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

/// A module that minds what is left of its allowance asks as much as "flood" does and is never
/// stopped; it is told its allowances as they are, the same by every engine.
#[test]
fn a_module_minding_its_allowance_plays_on() {
    keep_lines();
    common::with_stack(|| {
        let mut told = Vec::new();
        // (The same options for both: what a module is told is what it was given to do.)
        let mark = "player 0: allowance minding ";
        for backend in [Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_with(backend, &[("mode", "careful"), ("tag", "minding")]) else { return };
            let mut ai = ai.unwrap();
            assert!(until_it_fails(&mut sim, &mut ai, 2 * 15).is_none(), "{backend:?}: {:?}", ai.failure());
            let lines: Vec<String> = {
                let mut kept = lines();
                let ours = kept.iter().filter_map(|l| l.strip_prefix(mark)).map(str::to_string).collect();
                kept.retain(|l| !l.starts_with(mark));
                ours
            };
            let figures = |line: &str| -> Vec<u64> { line.split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty()).map(|w| w.parse().unwrap()).collect() };
            let start = lines.iter().find(|l| l.starts_with("start:")).expect("told at its start");
            let s = figures(start);
            assert_eq!((s[0], s[2]), (ta_ai_host::INIT_FUEL, ta_ai_host::INIT_WORK as u64), "{start}");
            assert!(s[1] < s[0] && s[3] < s[2], "its start has taken some already: {start}");
            let thinks: Vec<(Vec<u64>, Vec<u64>)> = lines
                .iter()
                .filter(|l| l.starts_with("before:"))
                .zip(lines.iter().filter(|l| l.starts_with("after:")))
                .map(|(b, a)| (figures(b), figures(a)))
                .collect();
            assert_eq!(thinks.len(), 2, "{lines:?}");
            for (before, after) in &thinks {
                assert_eq!((before[0], before[2]), (ta_ai_host::THINK_FUEL, ta_ai_host::THINK_WORK as u64));
                assert_eq!((after[0], after[2]), (before[0], before[2]));
                assert!(after[1] < before[1], "fuel burned: {before:?} {after:?}");
                assert!(after[3] <= 1_000 && after[3] + 64 > 1_000, "the work asked for to the last: {after:?}");
                assert!(after[4] > 1_000_000, "a million questions and more: {after:?}");
            }
            told.push(lines);
        }
        if told.len() == 2 {
            assert_eq!(told[0], told[1], "every engine tells a module the same");
        }
    });
}

/// A module is told the map's own keys (its OTA's header and the battle's schema, the keys in lower
/// case, the schema's subsections left out) and reads the battle's files under `ai/`: each whole,
/// in another case and with `\` too, the largest a call carries, none larger, none outside `ai/`.
#[test]
fn a_module_reads_the_maps_keys_and_the_battles_files() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let ota = "[GlobalHeader]\n{\n\tmissionname=Made Up;\n\tplanet=Lava;\n\ttidalstrength=20;\n\t[Schema 0]\n\t{\n\t\tType=Network 1;\n\t\tAIProfile=SeaBattle;\n\t\tComputerMetal=500;\n\t\t[specials]\n\t\t{\n\t\t\t[special0]\n\t\t\t{\n\t\t\t\tspecialwhat=StartPos1;\n\t\t\t\tXPos=100;\n\t\t\t\tZPos=100;\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(ota.as_bytes()));
        let sim = common::synthetic_on(2, 3, &info);
        let profile = b"plan any\nLimit ARMCOM 1\n".to_vec();
        let max = ta_ai_host::files::MAX_FILE;
        let files = AiFiles::of(vec![("ai/seabattle.txt".into(), profile.clone()), ("ai/tables/full.bin".into(), vec![7; max]), ("ai/tables/over.bin".into(), vec![7; max + 1])]);
        ModuleAi::new(engine(Backend::Cranelift), &modules.get("misbehave"), 0, &options(&[("mode", "data")]), &files, &sim).unwrap();
        let fnv = |bytes: &[u8]| bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let read = |path: &str, bytes: &[u8]| format!("data read {path}: {} bytes, {:016x}", bytes.len(), fnv(bytes));
        let expected = [
            "data header: missionname=Made Up;planet=Lava;tidalstrength=20".to_string(),
            "data schema: type=Network 1;aiprofile=SeaBattle;computermetal=500".to_string(),
            r#"data profile: Some("SeaBattle") Some("ai/seabattle.txt") Some("500")"#.to_string(),
            "data files: ai/seabattle.txt;ai/tables/full.bin;ai/tables/over.bin".to_string(),
            read("ai/seabattle.txt", &profile),
            read("ai/tables/full.bin", &vec![7; max]),
            "data read ai/tables/over.bin: TooLarge".to_string(),
            read(r"AI\SeaBattle.TXT", &profile),
            "data read ai/missing.txt: Missing".to_string(),
            "data read units/armcom.fbi: Outside".to_string(),
            "data read ai/../units/armcom.fbi: Outside".to_string(),
        ];
        let lines = lines().clone();
        for line in expected {
            let said = format!("player 0: {line}");
            assert!(lines.contains(&said), "{said:?} in {lines:?}");
        }
    });
}

/// The one read past the fog of war a module may make, where its enemies stand (for a mission
/// without start spots), is answered at its start alone: on a think it knows nothing, or it could
/// follow the enemy's army through the fog all battle.
#[test]
fn the_enemys_middle_is_told_at_the_start_alone() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let mut sim = common::synthetic(2, 3);
        let mut ai = ModuleAi::new(engine(Backend::Cranelift), &modules.get("misbehave"), 0, &options(&[("mode", "enemy-centre")]), &AiFiles::none(), &sim).unwrap();
        for _ in 0..30 {
            let commands = ai.think(&sim).expect("it plays on");
            sim.step(&commands);
        }
        let lines = lines().clone();
        let start = lines.iter().find(|l| l.starts_with("player 0: enemy centre at the start: ")).expect("the start's line");
        assert!(start.ends_with(")") && start.contains("Some("), "{start}");
        let thinks: Vec<&String> = lines.iter().filter(|l| l.starts_with("player 0: enemy centre on a think: ")).collect();
        assert!(!thinks.is_empty(), "{lines:?}");
        assert!(thinks.iter().all(|l| l.ends_with(": None")), "{thinks:?}");
    });
}

/// A module's marks for its maker are kept as it drew them: its start's, then each think's in place
/// of the last (none after a think that drew none), at most `MARKS_MAX` (the kit holds them there,
/// and the game holds a module handing them over itself), words cut where a character ends;
/// charged alike on Cranelift and Pulley.
#[test]
fn a_modules_marks_are_kept_for_its_maker() {
    use ta_ai_api::{MARKS_MAX, Mark};
    common::with_stack(|| {
        for raw in ["0", "1"] {
            let mut charged = Vec::new();
            for backend in [Backend::Cranelift, Backend::Pulley] {
                let Some((mut sim, ai)) = misbehaving_with(backend, &[("mode", "marks"), ("marks", "1500"), ("raw", raw)]) else { return };
                let mut ai = ai.unwrap();
                assert_eq!(ai.marks(), [Mark::label(FxVec3::from_ints(16, 0, 16), "start", 0xFF_FF_FF)], "its start's");
                let mut thinks = Vec::new();
                while thinks.len() < 4 {
                    let before = ai.thinks();
                    let commands = ai.think(&sim).unwrap();
                    sim.step(&commands);
                    if ai.thinks() > before {
                        thinks.push((ai.marks().to_vec(), ai.work_left(), ai.fuel_left()));
                    }
                }
                for (k, (marks, _, _)) in thinks.iter().enumerate() {
                    let think = k as i64 + 1;
                    if think % 2 == 0 {
                        assert!(marks.is_empty(), "raw {raw}, think {think} drew none: {} kept", marks.len());
                        continue;
                    }
                    assert_eq!(marks.len(), MARKS_MAX, "raw {raw}, think {think}");
                    assert_eq!(marks[0], Mark::label(FxVec3::from_ints(0, 0, 0), "é".repeat(32), 0x12_34_56), "cut to 64 bytes");
                    assert_eq!(marks[1], Mark::point(FxVec3::from_ints(0, 0, think), 0));
                    let last = MARKS_MAX - 2;
                    assert_eq!(marks[MARKS_MAX - 1], Mark::point(FxVec3::from_ints(last as i64, 0, think), last as u32));
                }
                charged.push(thinks.iter().map(|(_, work, fuel)| (*work, *fuel)).collect::<Vec<_>>());
            }
            assert_eq!(charged[0], charged[1], "raw {raw}: charged alike on every engine");
        }
    });
}

/// What a module says is held to its voice's allowance: four things a call (its start's too) and
/// twelve a minute of battle, counted in ticks, the same on every computer; the rest are not
/// heard, and counted. A line its voice cannot say is not heard; one naming a unit type or a player
/// the battle has not, or an answer to such a player, stops it. Charged alike on every engine.
#[test]
fn a_modules_voice_is_held_to_its_allowance() {
    use ta_ai_api::{Answer, Audience, Blank, Line};
    common::with_stack(|| {
        let mut charged = Vec::new();
        for backend in [Backend::Cranelift, Backend::Pulley] {
            let Some((mut sim, ai)) = misbehaving_with(backend, &[("mode", "voice"), ("said", "6"), ("bad", "key")]) else { return };
            let mut ai = ai.unwrap();
            assert_eq!(ai.take_answers(), [Answer::Defending { to: 1 }], "its start's answer");
            let start = Line { to: Audience::Everyone, key: "start".into(), blanks: vec![("n".into(), Blank::Number(-7)), ("unit".into(), Blank::UnitType(0)), ("who".into(), Blank::Player(1))] };
            assert_eq!(ai.take_lines(), [start], "its start's line");
            assert!(ai.take_lines().is_empty() && ai.take_answers().is_empty(), "taken once");
            let mut heard = Vec::new();
            let mut costs = Vec::new();
            while sim.tick < 1800 + 60 {
                let before = ai.thinks();
                let commands = ai.think(&sim).unwrap();
                if ai.thinks() > before {
                    heard.push((sim.tick, ai.take_lines().into_iter().map(|l| l.key).collect::<Vec<_>>()));
                    costs.push((ai.work_left(), ai.fuel_left()));
                }
                sim.step(&commands);
            }
            // (Its start said two things at tick 0: the minute's room is ten more, four a think.)
            let counts: Vec<usize> = heard.iter().map(|(_, keys)| keys.len()).collect();
            assert_eq!(&counts[..4], [4, 4, 2, 0], "{backend:?}: {heard:?}");
            assert_eq!(heard[0].1, ["t1_0", "t1_1", "t1_2", "t1_3"], "the first four, its line it cannot say not among them");
            assert_eq!(heard[2].1, ["t3_0", "t3_1"]);
            let in_the_minute: usize = heard.iter().filter(|(tick, _)| *tick < 1800).map(|(_, keys)| keys.len()).sum();
            assert_eq!(in_the_minute, 10, "{heard:?}");
            // (A minute after its first things, those have left the minute: four a think again.)
            let again = heard.iter().find(|(tick, _)| *tick >= 1800).expect("a think a minute on");
            assert_eq!(again.1.len(), 4, "{heard:?}");
            let all: usize = heard.iter().map(|(_, keys)| keys.len()).sum();
            assert_eq!(ai.not_heard(), (heard.len() * 6 - all) as u64, "the rest, counted");
            charged.push(costs);
        }
        assert_eq!(charged[0], charged[1], "charged alike on every engine");
        for (bad, what) in [("unit", "unit type 1000000"), ("player", "player 200"), ("ally", "player 200")] {
            let Some((mut sim, ai)) = misbehaving_with(Backend::Cranelift, &[("mode", "voice"), ("bad", bad)]) else { return };
            let (failure, _) = until_it_fails(&mut sim, &mut ai.unwrap(), 60).expect("it fails");
            assert!(matches!(&failure, Failure::NoSuch(named) if named.starts_with(what)), "{bad}: {failure:?}");
        }
    });
}

/// A look at a module's veterans is charged for every unit of the battle it looks through, however
/// few of them are its veterans: not a call's cost alone, for looks that would take the game's time
/// for nothing, asked again and again.
#[test]
fn a_look_at_its_veterans_is_charged_for_every_unit_it_looks_through() {
    keep_lines();
    common::with_stack(|| {
        let Some((mut sim, ai)) = misbehaving_with(Backend::Cranelift, &[("mode", "veterans-cost"), ("tag", "look")]) else { return };
        let mut ai = ai.unwrap();
        // (A hundred tanks of theirs and more, none a veteran.)
        let tank = sim.types.id("TANK").unwrap();
        let mut spawned = 0;
        for z in (40..56).step_by(3) {
            for x in (24..104).step_by(3) {
                spawned += sim.spawn_unit(tank, 1, FxVec3::from_ints(x * 16 + 8, 0, z * 16 + 8), 0, true).is_some() as usize;
            }
        }
        assert!(spawned > 100, "{spawned} spawned");
        let mut slots = 0;
        while ai.thinks() == 0 {
            slots = sim.unit_slots().len() as u64;
            let commands = ai.think(&sim).unwrap();
            sim.step(&commands);
        }
        let line = lines().iter().find_map(|l| l.strip_prefix("player 0: veterans look: cost ").map(str::to_string)).expect("its line");
        let (cost, told) = line.split_once(" for ").map(|(c, t)| (c.parse::<u64>().unwrap(), t.parse::<u64>().unwrap())).expect(&line);
        // (Between two looks at its allowance, the second charged as a call.)
        let call = ta_ai_host::imports::CALL;
        assert_eq!(cost, call + call + slots + 4 * told, "{slots} slots, {told} told");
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

/// The line-of-fire question through the contract: a module's answers are the game's own as its
/// side may know them (the ground in the way over the hill, none in the open, an enemy it sees),
/// and false for an enemy it does not see and for a projectile that is not there.
#[test]
fn a_module_asks_whether_the_ground_would_stop_a_shot() {
    keep_lines();
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let module = modules.get("misbehave");
        let mut sim = common::synthetic(2, 3);
        let raider = sim.types.id("RAIDER").unwrap();
        // (In a stretch of level ground west of the hill in the middle (cells 16 to 31 east, 64
        // to 79 south), an enemy raider in sight; the enemy Commander far off, out of it.)
        let cell = |x: i64, z: i64| FxVec3::from_ints(x * 16 + 8, 0, z * 16 + 8);
        let ours = sim.spawn_unit(raider, 0, cell(24, 64), 0, true).unwrap();
        let seen = sim.spawn_unit(raider, 1, cell(24, 76), 0, true).unwrap();
        let unseen = sim.units().find(|u| u.owner == 1 && u.id != seen).expect("the enemy Commander").id;
        let units = vec![ours, seen, unseen];
        sim.step(&[
            ta_sim::Command::SetStates { player: 0, units: vec![ours], fire: Some(0), movement: Some(0) },
            ta_sim::Command::SetStates { player: 1, units: vec![seen, unseen], fire: Some(0), movement: Some(0) },
        ]);
        let id = |u: ta_sim::UnitId| format!("{}.{}", u.slot, u.generation);
        let (west, east) = (cell(24, 72), cell(104, 64));
        let targets = [
            ta_sim::Target::Ground(FxVec3::new(east.x, sim.world.height_at(east.x, east.z), east.z)),
            ta_sim::Target::Ground(FxVec3::new(west.x, sim.world.height_at(west.x, west.z), west.z)),
            ta_sim::Target::Unit(seen),
            ta_sim::Target::Unit(unseen),
            ta_sim::Target::Projectile(7),
        ];
        let asked = format!(
            "unit:{};unit:{};ground:{},{};ground:{},{};projectile:7",
            id(seen),
            id(unseen),
            east.x.to_int(),
            east.z.to_int(),
            west.x.to_int(),
            west.z.to_int()
        );
        // (The module asks after them in its own order: the units, the places, the projectile.)
        let order = [2, 3, 0, 1, 4];
        let opts = options(&[("mode", "shot"), ("from", &id(ours)), ("targets", &asked)]);
        let mut ai = ModuleAi::new(engine(Backend::Cranelift), &module, 0, &opts, &AiFiles::none(), &sim).unwrap();
        while ai.thinks() == 0 {
            assert!(ai.think(&sim).unwrap().is_empty());
            if ai.thinks() == 0 {
                sim.step(&[]);
            }
        }
        let theirs = ta_ai::native::SimQueries { sim: &sim, eyes: Some(0) };
        let answers: Vec<bool> = targets.iter().map(|&t| ta_ai_api::Queries::clear_shot(&theirs, ours, t)).collect();
        assert_eq!(answers, [false, true, true, false, false], "the battle is not as the test expects: {units:?}");
        let lines = lines().clone();
        for (k, &t) in order.iter().enumerate() {
            let said = format!("player 0: clear shot {k}: {}", answers[t]);
            assert!(lines.iter().any(|l| *l == said), "{said:?} in {lines:?}");
        }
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
        let (mut computer, failed) = Computer::module(engine(Backend::Cranelift), &module, 0, &options(&[("mode", "panic"), ("at", "200")]), &AiFiles::none(), &sim);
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

/// The game's own computer player standing in for a module plays at the seat's difficulty, where
/// the module has an option `difficulty` (TA42 AI's and the starter kit's): once it stops, and when
/// it cannot start; normal where it has none.
#[test]
fn a_stand_in_plays_at_the_seats_difficulty() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let module = modules.get("misbehave");
        let mut sim = common::synthetic(2, 5);
        let start = |player: u8, asked: &[(&str, &str)], sim: &Sim| Computer::module(engine(Backend::Cranelift), &module, player, &options(asked), &AiFiles::none(), sim);
        let level = |computer: &mut Computer| computer.built_in().map(|ai| ai.difficulty);
        // Stopped as it plays.
        let (mut stopped, failed) = start(0, &[("mode", "panic"), ("at", "60"), ("difficulty", "hard")], &sim);
        assert!(failed.is_none());
        assert_eq!(level(&mut stopped), None, "its own module plays");
        for _ in 0..300 {
            let commands = stopped.think(&sim);
            sim.step(&commands);
        }
        assert!(matches!(stopped.failure(), Some(Failure::Trap(_))));
        assert_eq!(level(&mut stopped), Some(Difficulty::Hard));
        // Never started (the choices as a seat may have written them).
        let (mut refused, failed) = start(1, &[("mode", "refuse"), ("Difficulty", "Easy")], &sim);
        assert!(matches!(failed, Some(Failure::Start(_))));
        assert_eq!(level(&mut refused), Some(Difficulty::Easy));
        // No difficulty among its options, or one the game's own has not.
        for asked in [&[("mode", "refuse")][..], &[("mode", "refuse"), ("difficulty", "brutal")]] {
            let (mut refused, _) = start(1, asked, &sim);
            assert_eq!(level(&mut refused), Some(Difficulty::Normal), "{asked:?}");
        }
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
        let mut example = ModuleAi::new(engine(Backend::Cranelift), &module, 0, &options(&[("wave", "4")]), &AiFiles::none(), &sim).unwrap();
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
            let mut ais: Vec<ModuleAi> = [Backend::Cranelift, Backend::Pulley].iter().zip(&sims).map(|(&b, sim)| ModuleAi::new(engine(b), &module, 0, &opts, &AiFiles::none(), sim).unwrap()).collect();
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
            ModuleAi::new(&engine, &starter, 0, &[], &AiFiles::none(), &sim).unwrap();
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
        assert!(ModuleAi::new(Engine::shared(), &component, 0, &[], &AiFiles::none(), &common::synthetic(2, 21)).is_err());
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
