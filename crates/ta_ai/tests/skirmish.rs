//! AI vs AI on real game data (skipped without a TA install).
//!
//! `TA_TEST_MAP` picks the map (default Sherwood), `TA_TEST_MINUTES` the length (default
//! 12), `TA_TEST_DIFFICULTY` (easy, normal, hard) the even players' level and
//! `TA_TEST_DIFFICULTY2` the odd players' (default: the same); `TA_TEST_PERSONA` (balanced,
//! rush, turtle, tech, air, naval, random) the even players' persona and `TA_TEST_PERSONA2` the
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

use ta_ai::soak::{Battle, Setup};
use ta_ai::{Difficulty, Persona};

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
        teams: std::env::var("TA_TEST_TEAMS").is_ok(),
        seed: std::env::var("TA_TEST_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7),
        difficulty: [first, difficulty("TA_TEST_DIFFICULTY2").unwrap_or(first)],
        persona: [first_persona, persona("TA_TEST_PERSONA2").unwrap_or(first_persona)],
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
    let mut print = |line: &str| println!("{line}");
    let mut battle = Battle::new(&mounted.vfs, setup, &mut print).unwrap_or_else(|e| panic!("{e}"));
    while battle.tick(&mut print) {}
    let report = battle.finish(&mut print);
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
        assert!(metal.iter().all(|&m| m >= 8.0), "every AI should make at least 8 metal/s by minute 10 ({metal:?})");
    }
}
