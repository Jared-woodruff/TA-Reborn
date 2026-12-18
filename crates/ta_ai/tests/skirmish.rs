//! AI vs AI on real game data (skipped without a TA install).
//!
//! `TA_TEST_MAP` picks the map (default Sherwood), `TA_TEST_MINUTES` the length (default
//! 12), `TA_TEST_DIFFICULTY` (easy, normal, hard) the even players' level and
//! `TA_TEST_DIFFICULTY2` the odd players' (default: the same); `TA_TEST_PERSONA` (balanced,
//! rush, turtle, tech, air, naval, random, ta42ai, ta42ai-rush, ta42ai-turtle, ta42ai-tech, ta42ai-air,
//! ta42ai-land, ta42ai-naval, ta42ai-random) the even players' persona and `TA_TEST_PERSONA2` the
//! odd players' (default: the same); `TA_TEST_BONUS=50` (0, 25, 50 or 100: so much more income and
//! build power, the skirmish's computer player bonus) the even players' bonus and
//! `TA_TEST_BONUS2` the odd players' (default: the same; when they differ, nobody's income is
//! held to a floor at minute 10). `TA_TEST_SWAP=1` rotates the
//! start positions; `TA_TEST_PLAYERS=n` plays n AIs (sides alternate ARM/CORE) and
//! `TA_TEST_TEAMS=1` puts them on two alternating teams (e.g. a 2v2). `TA_TEST_SEED=n` changes
//! the game's random seed (7), and with it the AIs' choices; `TA_TEST_TWEAKS=expanders=0`
//! changes every AI's level parameters (`SkirmishAi::tweak`); `TA_TEST_GIVE_WAY=1` plays with
//! the rule "units give way"; `TA_TEST_MUTATORS=no_rush=5,resources=8` with a skirmish's
//! mutators (`Mutators::parse`; with a ceasefire, each player's shots at enemies while it lasts
//! and when its army first pushed at an enemy's start are reported).
//!
//! `TA_TEST_MOD=<folder>` plays with a mod (a folder with its mod.toml, as the launcher
//! installs them) mounted over the game; players then alternate ARM and CORE where its data has
//! both, else the data's first two sides. `TA_TEST_SIDES=TAL,CORE` names them: player 0 plays the
//! first, player 1 the second, and so on round the players.
//! Diagnostics: `TA_TEST_TRACE=1` prints every building and Commander lost and what hit it last
//! (and any unit finished a second time, with the builders at it),
//! `TA_TEST_DUMP=<minute>` lists every unit (position, order, progress) at that minute and
//! `TA_TEST_LOG=1` prints the AI's debug log (jobs, waves, raid responses).
//! `TA_TEST_UNTIL_DECIDED=1` stops once one team is left (else the winner plays on to the end).
//!
//! It reports, beside the economy, each player's tech tree as used (`audit_kind`): strategic and
//! tactical launches and missiles shot down, the experimentals finished, every five minutes the
//! big projects under way (how far along, how many at work on each; the strategic silos' missiles),
//! every ten the army by tier (and what was finished in those ten minutes), and who won (the one
//! left, else on points).
//!
//! The battle and its measures are `ta_ai::soak`'s (`ta-tools soak` plays the same for a mod's
//! makers): this test sets it up from the variables above and prints what it says.
//!
//! Factories that build standing (`BuildStanding`: the Supreme Commander factions' Fatboy,
//! Atlantis, Tempest, CZAR and carriers) are watched tick by tick ([`Standing`]): the units each
//! kind made, and none started or built on while its factory moved, nor by one that walks on
//! the sea bed.

use std::collections::BTreeMap;

use ta_ai::soak::{Battle, Setup};
use ta_ai::{Difficulty, Persona};
use ta_sim::{Fx, Locomotion, Sim, UnitId};

/// Prints the AI's debug log.
struct PrintLog;

impl log::Log for PrintLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("ta_ai")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("[{}] {}", r.level(), r.args());
        }
    }
    fn flush(&self) {}
}

fn difficulty(var: &str) -> Option<Difficulty> {
    match std::env::var(var).ok()?.to_ascii_lowercase().as_str() {
        "easy" => Some(Difficulty::Easy),
        "hard" => Some(Difficulty::Hard),
        "normal" => Some(Difficulty::Normal),
        _ => None,
    }
}

fn persona(var: &str) -> Option<Persona> {
    Persona::from_key(&std::env::var(var).ok()?)
}

/// A bonus, in percent (none unset; another number than 0, 25, 50 or 100 is refused).
fn bonus(var: &str) -> Option<ta_sim::AiBonus> {
    let percent = std::env::var(var).ok()?;
    let bonus = percent.trim().trim_end_matches('%').parse().ok().and_then(ta_sim::AiBonus::from_percent);
    Some(bonus.unwrap_or_else(|| panic!("{var}={percent}: 0, 25, 50 or 100")))
}

/// The battle the variables set up (see the module's documentation).
fn setup() -> Setup {
    let first = difficulty("TA_TEST_DIFFICULTY").unwrap_or(Difficulty::Normal);
    let first_persona = persona("TA_TEST_PERSONA").unwrap_or_default();
    let first_bonus = bonus("TA_TEST_BONUS").unwrap_or_default();
    let tweaks = std::env::var("TA_TEST_TWEAKS").unwrap_or_default().split(',').filter(|kv| !kv.trim().is_empty()).map(|kv| {
        let (k, v) = kv.split_once('=').expect("TA_TEST_TWEAKS: name=value,...");
        (k.trim().to_string(), v.trim().parse().expect("TA_TEST_TWEAKS: a number"))
    }).collect();
    Setup {
        map: std::env::var("TA_TEST_MAP").unwrap_or_else(|_| "Sherwood".into()),
        minutes: std::env::var("TA_TEST_MINUTES").ok().and_then(|v| v.parse().ok()).unwrap_or(12),
        sides: std::env::var("TA_TEST_SIDES").map(|s| s.split(',').map(|x| x.trim().to_ascii_uppercase()).collect()).unwrap_or_default(),
        players: std::env::var("TA_TEST_PLAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(2),
        swap: std::env::var("TA_TEST_SWAP").is_ok(),
        // `TA_TEST_STARTS=2,3`: the start positions by index into the map's list (none: the
        // map's first ones, in its order).
        starts: std::env::var("TA_TEST_STARTS").map(|s| s.split(',').filter(|x| !x.trim().is_empty()).map(|x| x.trim().parse().expect("TA_TEST_STARTS: comma-separated numbers")).collect()).unwrap_or_default(),
        teams: std::env::var("TA_TEST_TEAMS").is_ok(),
        seed: std::env::var("TA_TEST_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7),
        difficulty: [first, difficulty("TA_TEST_DIFFICULTY2").unwrap_or(first)],
        persona: vec![first_persona, persona("TA_TEST_PERSONA2").unwrap_or(first_persona)],
        bonus: [first_bonus, bonus("TA_TEST_BONUS2").unwrap_or(first_bonus)],
        tweaks,
        // `TA_TEST_GIVE_WAY=1`: units give way (the skirmish rule; off by default here, so the
        // baselines stay comparable).
        give_way: std::env::var("TA_TEST_GIVE_WAY").is_ok_and(|v| v == "1"),
        mutators: std::env::var("TA_TEST_MUTATORS").ok(),
        until_decided: std::env::var("TA_TEST_UNTIL_DECIDED").is_ok_and(|v| v == "1"),
        trace: std::env::var("TA_TEST_TRACE").is_ok(),
        dump_at: std::env::var("TA_TEST_DUMP").ok().and_then(|v| v.parse().ok()),
        fire_rate: std::env::var("TA_TEST_FIRE_RATE").is_ok_and(|v| v == "1"),
    }
}

/// The factories that build standing in play, watched after every tick: the unit on each and how
/// far built, whether it was moving as the tick began (its speed: one that moves holds its build,
/// `Sim::stands_still`), and what they made.
#[derive(Default)]
struct Standing {
    /// Each factory: moving as the tick ended, its build stance up, the unit on it and its progress
    /// (what the factories' turn of the next tick goes by: the scripts run after it).
    last: BTreeMap<UnitId, (bool, bool, Option<(UnitId, Fx)>)>,
    /// Units made, by the factory's kind.
    made: BTreeMap<String, u32>,
    /// Factories seen, by kind.
    seen: BTreeMap<String, u32>,
    /// Units started, and built on, by a factory moving; built on by one that walks on the sea bed.
    moving_starts: u32,
    moving_work: u32,
    seabed_work: u32,
    /// Units started, and built on, by one whose script had its build stance down (its bay shut).
    stanceless_starts: u32,
    stanceless_work: u32,
    /// Ticks a factory held a build on the move, on the sea bed, and readying (`Unit::build_hold`).
    held_moving: u64,
    held_seabed: u64,
    held_readying: u64,
}

impl Standing {
    fn watch(&mut self, sim: &Sim, tick: u64, out: &mut dyn FnMut(&str)) {
        let mut now = BTreeMap::new();
        for f in sim.units() {
            let t = sim.unit_type(f);
            if f.dead || !t.build_standing || !f.is_complete() {
                continue;
            }
            if !self.last.contains_key(&f.id) {
                *self.seen.entry(t.name.clone()).or_default() += 1;
            }
            let on = sim.units().find(|p| !p.dead && p.factory == Some(f.id) && p.carried_by == Some(f.id)).map(|p| (p.id, p.build_progress));
            let (was_moving, was_stance, was_on) = self.last.get(&f.id).copied().unwrap_or((false, true, None));
            // (One whose script raises its stance builds only with it up: `Unit::stance_is_scripted`.)
            let stanceless = f.stance_is_scripted() && !was_stance;
            let wet = t.locomotion == Locomotion::Ground && sim.in_water(f);
            let at = |what: &str| format!("tick {tick} ({:.1} min): P{} {} {what} at {:?}", tick as f64 / 1800.0, f.owner, t.name, f.pos);
            match (was_on, on) {
                (_, Some((p, progress))) if was_on.is_none_or(|(q, _)| q != p) => {
                    if was_moving {
                        self.moving_starts += 1;
                        out(&at(&format!("started {} on the move", sim.unit_type(sim.unit(p).unwrap()).name)));
                    }
                    if stanceless {
                        self.stanceless_starts += 1;
                        out(&at(&format!("started {} with its stance down", sim.unit_type(sim.unit(p).unwrap()).name)));
                    }
                    let _ = progress;
                }
                (Some((_, before)), Some((_, progress))) if progress > before => {
                    if was_moving {
                        self.moving_work += 1;
                        if self.moving_work <= 5 {
                            out(&at("built on the move"));
                        }
                    }
                    if wet {
                        self.seabed_work += 1;
                        if self.seabed_work <= 5 {
                            out(&at("built on the sea bed"));
                        }
                    }
                    if stanceless {
                        self.stanceless_work += 1;
                        if self.stanceless_work <= 5 {
                            out(&at("built on with its stance down"));
                        }
                    }
                }
                _ => {}
            }
            if let Some((p, _)) = was_on
                && on.is_none_or(|(q, _)| q != p)
                && sim.unit(p).is_some_and(|u| !u.dead && u.is_complete())
            {
                *self.made.entry(t.name.clone()).or_default() += 1;
            }
            // (With `TA_TEST_TRACE`, each one's state once a minute.)
            if tick % 1800 == 0 && std::env::var("TA_TEST_TRACE").is_ok() {
                out(&at(&format!("standing {}, told {:?}, queue {}, on it {:?}, hold {:?}", sim.stands_still(f), f.orders.front(), f.factory_queue.len(), on, f.build_hold)));
            }
            match f.build_hold {
                Some(ta_sim::BuildHold::Moving) => self.held_moving += 1,
                Some(ta_sim::BuildHold::SeaBed) => {
                    // (Where, and what it is told, as it comes to stand on the sea bed, and each
                    // minute it stays there.)
                    if self.held_seabed % 1800 == 0 && std::env::var("TA_TEST_TRACE").is_ok() {
                        let depth = sim.world.depth_at(f.pos.x, f.pos.z);
                        out(&at(&format!("held on the sea bed ({:.0} px deep), told {:?}, queue {}, on it {:?}", depth.to_f32(), f.orders.front(), f.factory_queue.len(), on.map(|o| o.0))));
                    }
                    self.held_seabed += 1;
                }
                Some(ta_sim::BuildHold::Readying) => self.held_readying += 1,
                None => {}
            }
            now.insert(f.id, (!f.speed.is_zero(), f.in_build_stance, on));
        }
        self.last = now;
    }

    fn report(&self, out: &mut dyn FnMut(&str)) {
        if self.seen.is_empty() {
            return;
        }
        let list = |m: &BTreeMap<String, u32>| m.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ");
        out(&format!("Factories that build standing: {} seen; units made: {} ({} in all)", list(&self.seen), if self.made.is_empty() { "none".into() } else { list(&self.made) }, self.made.values().sum::<u32>()));
        out(&format!(
            "  started on the move {}, built on the move {}, built on the sea bed {}, started or built on with the stance down {}, {}; held moving {:.1} min, on the sea bed {:.1} min, readying {:.1} min (factory-minutes)",
            self.moving_starts,
            self.moving_work,
            self.seabed_work,
            self.stanceless_starts,
            self.stanceless_work,
            self.held_moving as f64 / 1800.0,
            self.held_seabed as f64 / 1800.0,
            self.held_readying as f64 / 1800.0
        ));
    }
}

#[test]
fn ai_vs_ai_plays_a_game() {
    if std::env::var("TA_TEST_LOG").is_ok() && log::set_logger(&PrintLog).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    // (TA Reborn's own maps too, and `TA_TEST_MOD`'s mod over them as the game mounts it: what
    // it replaces of the install left out.)
    let module = std::env::var("TA_TEST_MOD").ok().map(|dir| {
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.join("mod.toml").is_file(), "TA_TEST_MOD: a mod's folder with its mod.toml");
        ta_vfs::mods::read_mod(&dir).expect("a valid mod.toml").expect("a mod's folder")
    });
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.unwrap();
    if let Some(m) = &module {
        println!("mod: {} {}", m.manifest.name, m.manifest.version);
        if !mounted.replaced.is_empty() {
            println!("it replaces the install's {}", mounted.replaced.join(", "));
        }
    }
    let setup = setup();
    let bonuses = setup.bonus;
    let players = setup.players;
    let difficulties = setup.difficulty;
    let mut print = |line: &str| println!("{line}");
    let mut battle = Battle::new(&mounted.vfs, setup, &mut print).unwrap_or_else(|e| panic!("{e}"));
    let mut standing = Standing::default();
    while battle.tick(&mut print) {
        standing.watch(battle.sim(), battle.now(), &mut print);
    }
    let report = battle.finish(&mut print);
    standing.report(&mut print);
    assert_eq!((standing.moving_starts, standing.moving_work, standing.seabed_work), (0, 0, 0), "a factory that builds standing builds nothing on the move, nor on the sea bed walking");
    assert_eq!((standing.stanceless_starts, standing.stanceless_work), (0, 0), "nor with its build stance down (its bay shut)");
    let built: Vec<u32> = report.players.iter().map(|p| p.finished).collect();
    assert_eq!(report.destroyed_twice, 0, "a unit must be destroyed once");
    assert_eq!(report.finished_twice, 0, "a unit must be finished once");
    assert!(built.iter().all(|&b| b > 10), "every AI should build (built {built:?})");
    assert!(report.shots > 50, "armies should have fought");
    // (Not when some played with a bonus the others had not: by then they may have beaten the
    // others down, as they should.)
    let alike = (0..players).all(|i| bonuses[i % 2] == bonuses[0]);
    if alike && let Some(at) = report.income.iter().find(|at| at.minute == 10) {
        let metal = &at.metal;
        // Easy-vs-Normal games can drop below the Normal/Hard sanity floor while under attack or
        // after losing their Commander (legacy personas do too); keep a lower floor for Easy.
        let floors: Vec<f32> = (0..metal.len()).map(|i| if difficulties[i % 2] == Difficulty::Easy { 7.0 } else { 8.0 }).collect();
        assert!(metal.iter().zip(&floors).all(|(m, floor)| *m >= *floor), "every AI should make at least its difficulty floor by minute 10 ({metal:?} vs {floors:?})");
    }
}
