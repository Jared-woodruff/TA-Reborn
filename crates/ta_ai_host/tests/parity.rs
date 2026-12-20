//! The starter kit (`sdk/starter`: the game's own computer player, built as a module) plays as
//! the game's own does on a module's turns (contract 1.2: every player's on the half second's first
//! tick, `Schedule::Together`, where the game's own take turns of their own): the same commands at
//! every think, the same answers to its allies' signals, the same battle tick for tick. On a
//! made-up battle (no install needed: what CI runs), and on the installed game's maps
//! (`--ignored`), which also measure the heaviest thinks, the yardstick of the modules' allowances
//! (`TA_PARITY_MAPS=a,b` those battles; `TA_AI_PULLEY=1` the modules interpreted).

mod common;

use std::time::{Duration, Instant};

use ta_ai::{Difficulty, Persona, Schedule, SkirmishAi};
use ta_ai_host::{AiFiles, Backend, Engine, Failure, INIT_FUEL, INIT_WORK, ModuleAi, THINK_FUEL, THINK_WORK, stack};
use ta_sim::{Command, Fx, FxVec3, SignalKind, Sim, SimEvent};

/// The made-up battle's checksum after ten minutes of the starter kit against itself. The game's
/// own computer players (on a module's turns) and the simulation decide it: a change to either
/// changes it (the test prints the new one), and every computer must come to the same.
const MADE_UP_CHECKSUM: u64 = 0x8379_6c19_1808_0863;

/// A computer player, as the game's own takes it and as the starter's options.
#[derive(Clone, Copy, Debug)]
struct Player(Difficulty, Persona);

impl Player {
    fn options(self) -> Vec<(String, String)> {
        let word = |d: &dyn std::fmt::Debug| format!("{d:?}").to_lowercase();
        vec![("difficulty".into(), word(&self.0)), ("persona".into(), word(&self.1))]
    }
}

/// What a battle played both ways came to.
#[derive(Debug, Default)]
struct Played {
    /// Thinks compared (every computer player's turns), the commands they gave, the answers to
    /// their allies' signals, and the checksums compared.
    thinks: u64,
    commands: u64,
    answers: u64,
    checksums: u64,
    /// The time the game's own computer players took to think, all told, and the modules.
    native: Duration,
    module: Duration,
    /// The longest think of each (a frame the battle waits for).
    native_most: Duration,
    module_most: Duration,
    /// The most fuel and the most work one think took: how much, the tick, the player.
    fuel: (u64, u64, u8),
    work: (i64, u64, u8),
    /// The most fuel and work one start took.
    start_fuel: u64,
    start_work: i64,
    /// Units finished and destroyed, all told.
    finished: u32,
    destroyed: u32,
    /// The battle's checksum at the end.
    checksum: u64,
}

impl Played {
    fn report(&self, label: &str) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0 / self.thinks.max(1) as f64;
        format!(
            "{label}: {} thinks, {} commands, {} answers and {} checksums the same; {} units finished, {} destroyed; \
             heaviest think {} fuel (tick {}, P{}), {} work (tick {}, P{}); heaviest start {} fuel, {} work; \
             a think {:.3} ms by the game's own, {:.3} ms by the module ({:.1}x); the longest {:.2} ms and {:.2} ms",
            self.thinks,
            self.commands,
            self.answers,
            self.checksums,
            self.finished,
            self.destroyed,
            self.fuel.0,
            self.fuel.1,
            self.fuel.2,
            self.work.0,
            self.work.1,
            self.work.2,
            self.start_fuel,
            self.start_work,
            ms(self.native),
            ms(self.module),
            self.module.as_secs_f64() / self.native.as_secs_f64().max(1e-9),
            self.native_most.as_secs_f64() * 1000.0,
            self.module_most.as_secs_f64() * 1000.0,
        )
    }
}

/// Plays `ticks` of `sim` twice side by side: with the game's own computer players, and with the
/// starter module in their places (players 0 on, one each of `players`), the `signals` of the other
/// players given at their ticks. Every think's commands and answers are compared, and every 30th
/// tick's checksum.
fn both_ways(label: &str, sim: &Sim, engine: &Engine, module: &[u8], players: &[Player], signals: &[(u64, Command)], ticks: u64) -> Played {
    let mut ours = sim.clone();
    let mut theirs = sim.clone();
    let mut played = Played::default();
    let mut natives: Vec<SkirmishAi> = Vec::new();
    let mut modules: Vec<ModuleAi> = Vec::new();
    for (p, player) in players.iter().enumerate() {
        let t = Instant::now();
        natives.push(SkirmishAi::with_persona(p as u8, &ours, player.0, player.1));
        played.native += t.elapsed();
        let t = Instant::now();
        let ai = ModuleAi::new(engine, module, p as u8, &player.options(), &AiFiles::none(), &theirs).unwrap_or_else(|f| panic!("{label}: P{p}'s start: {f}"));
        assert_eq!((ai.made_for(), ai.schedule()), (ta_ai_api::CONTRACT_VERSION.to_string(), Schedule::Together), "{label}: the kit's starter, made for this contract");
        played.module += t.elapsed();
        played.start_fuel = played.start_fuel.max(INIT_FUEL - ai.fuel_left());
        played.start_work = played.start_work.max(INIT_WORK - ai.work_left());
        modules.push(ai);
    }
    // (The starts' time is the thinks' too: the game's own computer player looks the map over
    // as it starts, as the module does.)
    for _ in 0..ticks {
        let tick = ours.tick;
        let mut a: Vec<Command> = signals.iter().filter(|(t, _)| *t == tick).map(|(_, c)| c.clone()).collect();
        let mut b = a.clone();
        for p in 0..players.len() {
            let t = Instant::now();
            let native = natives[p].think_when(&ours, Schedule::Together);
            played.native += t.elapsed();
            played.native_most = played.native_most.max(t.elapsed());
            let before = modules[p].thinks();
            let t = Instant::now();
            let module = modules[p].think(&theirs).unwrap_or_else(|f| panic!("{label}: P{p} at tick {tick}: {f}"));
            played.module += t.elapsed();
            played.module_most = played.module_most.max(t.elapsed());
            if modules[p].thinks() > before {
                played.thinks += 1;
                let fuel = THINK_FUEL - modules[p].fuel_left();
                if fuel > played.fuel.0 {
                    played.fuel = (fuel, tick, p as u8);
                }
                let work = THINK_WORK - modules[p].work_left();
                if work > played.work.0 {
                    played.work = (work, tick, p as u8);
                }
            }
            if native != module {
                let at = native.iter().zip(&module).position(|(x, y)| x != y).unwrap_or(native.len().min(module.len()));
                panic!(
                    "{label}: P{p} at tick {tick} gave other orders as a module: {} commands against {}, the first apart (#{at}):\n  the game's own: {:?}\n  the module:     {:?}",
                    native.len(),
                    module.len(),
                    native.get(at),
                    module.get(at)
                );
            }
            played.commands += native.len() as u64;
            a.extend(native);
            b.extend(module);
            let answers = natives[p].take_answers();
            assert_eq!(answers, modules[p].take_answers(), "{label}: P{p} at tick {tick} answered otherwise as a module");
            played.answers += answers.len() as u64;
        }
        ours.step(&a);
        theirs.step(&b);
        for e in ours.take_events() {
            match e {
                SimEvent::UnitCompleted { .. } => played.finished += 1,
                SimEvent::UnitDestroyed { removed: false, .. } => played.destroyed += 1,
                _ => {}
            }
        }
        theirs.take_events();
        if ours.tick.is_multiple_of(30) {
            assert_eq!(ours.checksum(), theirs.checksum(), "{label}: the battles parted by tick {}", ours.tick);
            played.checksums += 1;
        }
    }
    played.checksum = ours.checksum();
    played
}

#[test]
fn the_starter_plays_as_the_games_own_on_a_made_up_battle() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let starter = modules.get("starter");
        let sim = common::synthetic(2, 21);
        let players = [Player(Difficulty::Hard, Persona::Rush), Player(Difficulty::Normal, Persona::Balanced)];
        let played = both_ways("made-up battle", &sim, Engine::shared(), &starter, &players, &[], 10 * 60 * 30);
        println!("{}", played.report("made-up battle"));
        assert!(played.finished >= 40 && played.destroyed >= 5, "a battle fought: {played:?}");
        assert_eq!(
            played.checksum, MADE_UP_CHECKSUM,
            "the made-up battle ends otherwise than it did ({:#018x}): the simulation or the game's own computer players have changed; if so, that is its new checksum",
            played.checksum
        );
    });
}

/// The starter kit answers its allies' signals as the game's own does (the contract's `voice`): two
/// computer players, each with an ally who signals it (for metal and energy, to attack, to defend),
/// the same answers at the same thinks, and the battle the same.
#[test]
fn the_starter_answers_its_allies_as_the_games_own() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let starter = modules.get("starter");
        // (Players 0 and 2 against 1 and 3: the computer players 0 and 1, their allies idle but for
        // their signals.)
        let mut sim = common::synthetic(4, 9);
        sim.set_team(2, 0);
        sim.set_team(3, 1);
        let start = |p: usize| sim.players[p].start;
        let at = |p: usize, dx: i64| FxVec3::new(start(p).x + Fx::from_int(dx), Fx::ZERO, start(p).z);
        let signal = |tick: u64, player: u8, kind: SignalKind, at: FxVec3| (tick, Command::Signal { player, kind, at });
        let signals = [
            signal(300, 2, SignalKind::NeedMetal, at(2, 0)),
            signal(900, 3, SignalKind::NeedEnergy, at(3, 0)),
            signal(1500, 2, SignalKind::Look, at(1, 0)),
            signal(2400, 2, SignalKind::Attack, at(1, 0)),
            signal(2700, 3, SignalKind::Attack, at(0, 0)),
            signal(4200, 2, SignalKind::Defend, at(2, 64)),
            signal(5400, 3, SignalKind::Defend, at(3, -64)),
            signal(6600, 2, SignalKind::NeedEnergy, at(2, 0)),
        ];
        let players = [Player(Difficulty::Hard, Persona::Balanced), Player(Difficulty::Normal, Persona::Rush)];
        let played = both_ways("allies' signals", &sim, Engine::shared(), &starter, &players, &signals, 8 * 60 * 30);
        println!("{}", played.report("allies' signals"));
        assert!(played.answers >= 5, "its allies answered: {played:?}");
    });
}

/// The installed game's battles: map, minutes, seed, the players.
const BATTLES: &[(&str, u64, u64, &[Player])] = &[
    ("Mossvale", 12, 7, &[Player(Difficulty::Normal, Persona::Balanced), Player(Difficulty::Normal, Persona::Balanced)]),
    ("Coast To Coast", 12, 11, &[Player(Difficulty::Hard, Persona::Rush), Player(Difficulty::Normal, Persona::Tech)]),
    ("Shore to Shore", 15, 5, &[Player(Difficulty::Normal, Persona::Naval), Player(Difficulty::Hard, Persona::Balanced)]),
    ("Gasplant Plain", 12, 19, &[Player(Difficulty::Easy, Persona::Turtle), Player(Difficulty::Hard, Persona::Air)]),
];

/// The heaviest battles: the largest maps, late, four players.
const HEAVY: &[(&str, u64, u64, &[Player])] = &[
    ("Metal Heck", 30, 3, &[Player(Difficulty::Hard, Persona::Balanced), Player(Difficulty::Hard, Persona::Tech), Player(Difficulty::Hard, Persona::Rush), Player(Difficulty::Hard, Persona::Turtle)]),
    ("Red River", 30, 9, &[Player(Difficulty::Hard, Persona::Balanced), Player(Difficulty::Hard, Persona::Air), Player(Difficulty::Hard, Persona::Tech), Player(Difficulty::Hard, Persona::Naval)]),
];

/// Plays each battle of `battles` (those `TA_PARITY_MAPS` names, if it names any) both ways.
fn installed_battles(battles: &[(&str, u64, u64, &[Player])]) {
    common::with_stack({
        let battles: Vec<(String, u64, u64, Vec<Player>)> = battles.iter().map(|(m, min, seed, p)| (m.to_string(), *min, *seed, p.to_vec())).collect();
        move || {
            let Some(vfs) = common::installed() else { return };
            let Some(modules) = common::modules() else { return };
            let starter = modules.get("starter");
            let only: Option<Vec<String>> = std::env::var("TA_PARITY_MAPS").ok().map(|v| v.split(',').map(|m| m.trim().to_lowercase()).collect());
            for (map, minutes, seed, players) in battles {
                if only.as_ref().is_some_and(|o| !o.contains(&map.to_lowercase())) {
                    continue;
                }
                let setup = ta_ai::soak::Setup { map: map.clone(), minutes, players: players.len(), seed, ..Default::default() };
                let battle = ta_ai::soak::Battle::new(&vfs, setup, &mut |_| {}).unwrap_or_else(|e| panic!("{map}: {e}"));
                let label = format!("{map} ({} players, {minutes} min)", players.len());
                let played = both_ways(&label, battle.sim(), Engine::shared(), &starter, &players, &[], minutes * 60 * 30);
                println!("{}", played.report(&label));
            }
        }
    });
}

#[test]
#[ignore = "plays the installed game's maps, a few minutes"]
fn the_starter_plays_as_the_games_own_on_the_installed_maps() {
    installed_battles(BATTLES);
}

#[test]
#[ignore = "plays the installed game's largest maps for half an hour each, several minutes"]
fn the_heaviest_thinks() {
    installed_battles(HEAVY);
}

/// How deep the starter kit's calls nest: the least stack allowance it plays the made-up battle
/// with, against the allowance a module has (`--ignored --nocapture`: a measure, not a check).
#[test]
#[ignore = "a measure: the made-up battle played a dozen times over"]
fn the_starters_stack() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let starter = modules.get("starter");
        let sim = common::synthetic(2, 21);
        let players = [Player(Difficulty::Hard, Persona::Rush), Player(Difficulty::Normal, Persona::Balanced)];
        // Whether it plays the battle through with `slots` an instance (its frames counted twice
        // over: against those, and against the allowance as the game counts it).
        let plays = |slots: u32| -> bool {
            let engine = Engine::new(Backend::Cranelift).unwrap();
            let counted = stack::count_frames(&starter, slots).unwrap();
            let mut sim = sim.clone();
            let mut ais = Vec::new();
            for (p, player) in players.iter().enumerate() {
                match ModuleAi::new(&engine, &counted, p as u8, &player.options(), &AiFiles::none(), &sim) {
                    Ok(ai) => ais.push(ai),
                    Err(Failure::Start(why)) if why == Failure::TooDeep.to_string() => return false,
                    Err(f) => panic!("P{p}'s start: {f}"),
                }
            }
            for _ in 0..10 * 60 * 30 {
                let mut commands = Vec::new();
                for ai in &mut ais {
                    match ai.think(&sim) {
                        Ok(c) => commands.extend(c),
                        Err(Failure::TooDeep) => return false,
                        Err(f) => panic!("tick {}: {f}", sim.tick),
                    }
                }
                sim.step(&commands);
            }
            true
        };
        assert!(plays(stack::STACK_SLOTS), "it plays with the allowance itself");
        let (mut lo, mut hi) = (stack::FRAME_SLOTS, stack::STACK_SLOTS);
        while hi - lo > 16 {
            let mid = lo + (hi - lo) / 2;
            if plays(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        println!(
            "the starter kit plays the made-up battle with {hi} slots an instance ({} KiB); a module may take {} ({:.1} times as many)",
            hi as usize * stack::SLOT_BYTES / 1024,
            stack::STACK_SLOTS,
            stack::STACK_SLOTS as f64 / hi as f64
        );
    });
}
