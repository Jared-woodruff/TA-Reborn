//! `ta-tools soak`: two to ten computer players fight a battle on the game's data with the `--mod`s
//! mounted as the game mounts them, played as fast as the computer goes, and the battle told for a
//! mod's makers: who won, each side's income, army, the units it built and those its menus offer
//! that it never built (the mods' own above all), its factories' idle time, its shortages, and
//! what the game logged while it played (script faults among it). The battle and its measures are
//! `ta_ai::soak`'s, as the soak test's are.
//!
//! What the game logs (its warnings and errors) is collected while the battle plays, not printed
//! as it comes: [`collecting`] and [`collect`] are the tools' logger's way in. A panic of the
//! simulation or of a computer player is caught, and told with the tick it happened at and what
//! the battle was doing.
//!
//! Exit codes: 0 the battle played to its end; 1 it could not start (an error, from `main`);
//! 2 it played but something went wrong ([`problems`]); 3 the simulation or a computer player
//! crashed.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use serde::Serialize;
use ta_ai::soak::{Battle, Outcome, Phase, PlayerReport, Report, Setup};

/// What `ta-tools soak` was asked for.
pub struct Options {
    pub map: String,
    pub minutes: u64,
    pub sides: Vec<String>,
    /// How many computer players (two to ten): the sides and personas go round them.
    pub players: usize,
    pub difficulty: ta_ai::Difficulty,
    pub seed: u64,
    /// The start positions by index into the map's list (none: the map's first ones, its order).
    pub starts: Vec<usize>,
    /// The computer players' personas by name, going round the players in order (none: Balanced each).
    pub persona: Vec<String>,
    pub json: bool,
    pub details: bool,
}

/// The exit codes ([`run`]'s): see the module's documentation.
pub const PLAYED: i32 = 0;
pub const PROBLEMS: i32 = 2;
pub const CRASHED: i32 = 3;

/// A battle shorter than this (in minutes) is not expected to have a factory finished on each side.
const FACTORY_BY: u64 = 3;

/// The tick of the battle under way, for what is logged: [`SETTING_UP`] before its first.
static TICK: AtomicU64 = AtomicU64::new(SETTING_UP);
const SETTING_UP: u64 = u64::MAX;
static COLLECTING: AtomicBool = AtomicBool::new(false);
static LOGGED: Mutex<Collected> = Mutex::new(Collected { lines: Vec::new(), not_kept: 0, stopped: 0 });
/// The most different lines kept of what is logged: those past them are counted.
const MOST_LINES: usize = 200;

/// What the game logged in the battle under way: its lines, each counted with the others of its
/// words (the first [`MOST_LINES`] kinds kept); how many lines past those were not kept; and the
/// unit scripts the simulation stopped, counted whether their lines are kept or not, so that how
/// much of the log is kept never changes the battle's verdict.
#[derive(Default)]
struct Collected {
    lines: Vec<Logged>,
    not_kept: u64,
    stopped: u64,
}

impl Collected {
    fn add(&mut self, level: &str, target: &str, message: String, tick: u64) {
        if stops_a_script(target, &message) {
            self.stopped += 1;
        }
        if let Some(line) = self.lines.iter_mut().find(|l| l.level == level && l.target == target && l.message == message) {
            line.count += 1;
        } else if self.lines.len() >= MOST_LINES {
            self.not_kept += 1;
        } else {
            self.lines.push(Logged { level: level.to_string(), target: target.to_string(), message, count: 1, first_tick: (tick != SETTING_UP).then_some(tick) });
        }
    }
}

/// Whether a line the game logged tells of a unit script the simulation had to stop (not one that
/// only ran too long in a tick).
fn stops_a_script(target: &str, message: &str) -> bool {
    target.starts_with("ta_sim::cob") && message.contains("killing thread")
}

/// Whether the tools' logger gives what is logged to [`collect`], not to the terminal: while a
/// battle is set up and played.
pub fn collecting() -> bool {
    COLLECTING.load(Ordering::Relaxed)
}

/// Keeps a warning or an error the game logged, counted with the others of its words.
pub fn collect(record: &log::Record) {
    let level = record.level().as_str().to_ascii_lowercase();
    let tick = TICK.load(Ordering::Relaxed);
    LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).add(&level, record.target(), record.args().to_string(), tick);
}

/// A line the game logged, and how often.
#[derive(Clone, Debug, Serialize)]
pub struct Logged {
    /// `warn` or `error`.
    pub level: String,
    /// The part of the game it came from (`ta_sim::cob`: unit scripts).
    pub target: String,
    pub message: String,
    pub count: u64,
    /// The tick it was first logged at; none while the battle was set up (the data read).
    pub first_tick: Option<u64>,
}

impl Logged {
    /// A unit script's fault, as the simulation logs it (it does not name the unit).
    fn script_fault(&self) -> bool {
        self.target.starts_with("ta_sim::cob")
    }
}

/// How the battle crashed.
#[derive(Clone, Debug, Serialize)]
pub struct Crash {
    /// The tick, none while the battle was set up.
    pub tick: Option<u64>,
    /// What the battle was doing: `setting_up`, `thinking` (a computer player, `player`),
    /// `stepping` (the simulation), `measuring` or `telling` (the harness).
    pub doing: String,
    pub player: Option<u8>,
    /// The panic's words and where in the code; its backtrace when `RUST_BACKTRACE` asks for one.
    pub message: String,
}

/// Everything `--json` prints.
#[derive(Serialize)]
struct Output<'a> {
    exit_code: i32,
    mods: Vec<ModLine>,
    /// The units the mods define (or define again), by name.
    mod_units: Vec<String>,
    report: Option<&'a Report>,
    crash: Option<&'a Crash>,
    script_faults: Vec<Logged>,
    logged: Vec<Logged>,
    /// Lines logged past the [`MOST_LINES`] kinds kept: counted, their words not kept.
    lines_not_kept: u64,
    /// The unit scripts the simulation stopped (whether their lines are kept or not).
    stopped_scripts: u64,
    problems: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
struct ModLine {
    id: String,
    name: String,
    version: String,
}

/// Plays the battle and tells it: its exit code (an error when it could not start).
pub fn run(options: &Options) -> Result<i32> {
    /// The persona named for a player (none named: Balanced).
    fn persona_of(names: &[String], i: usize) -> anyhow::Result<ta_ai::Persona> {
        let Some(name) = names.get(i) else { return Ok(ta_ai::Persona::default()) };
        ta_ai::Persona::ALL
            .iter()
            .copied()
            .find(|p| p.key().eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                let all = ta_ai::Persona::ALL.iter().map(|p| p.key()).collect::<Vec<_>>().join(", ");
                anyhow::anyhow!("--persona: no persona named '{name}' (one of: {all})")
            })
    }
    anyhow::ensure!((1..=240).contains(&options.minutes), "--minutes: 1 to 240");
    anyhow::ensure!((2..=10).contains(&options.players), "--players: 2 to 10");
    let install = crate::find_install()?;
    let given = crate::given_mods()?;
    let ids: Vec<String> = given.iter().map(|m| m.manifest.id.clone()).collect();
    // (Mounted as the game mounts the mods turned on: their load order resolved, each as its id.)
    let mounted = ta_vfs::mods::mount_enabled(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &ids, &given);
    mounted.install.map_err(|e| anyhow::anyhow!("Total Annihilation's install: {e}"))?;
    if let Err(e) = mounted.builtin {
        eprintln!("TA Reborn's own content (its maps) not found: {e}");
    }
    let order = mounted.mods.map_err(|e| anyhow::anyhow!("the game would not load these mods together: {e}"))?;
    let vfs = mounted.vfs;
    let mods: Vec<ModLine> = order.iter().filter_map(|id| given.iter().find(|m| m.manifest.id == *id)).map(|m| ModLine { id: m.manifest.id.clone(), name: m.manifest.name.clone(), version: m.manifest.version.clone() }).collect();
    let mod_units = mod_units(&vfs, &order);
    let setup = Setup {
        map: options.map.clone(),
        minutes: options.minutes,
        sides: options.sides.clone(),
        seed: options.seed,
        difficulty: [options.difficulty; 2],
        starts: options.starts.clone(),
        players: options.players,
        persona: (0..options.players)
            .map(|i| persona_of(&options.persona, i % options.persona.len().max(1)))
            .collect::<anyhow::Result<Vec<_>>>()?,
        ..Setup::default()
    };
    if !options.json {
        eprintln!("Playing {} of battle on {}…", counted(options.minutes as usize, "minute", "minutes"), options.map);
    }
    let played = play(&vfs, setup, options);
    let (report, crash) = match played {
        Played::Ended(report) => (Some(report), None),
        Played::Crashed(report, crash) => (report, Some(crash)),
        Played::NotStarted(error) => anyhow::bail!("{error}"),
    };
    let collected = std::mem::take(&mut *LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
    let (script_faults, logged): (Vec<Logged>, Vec<Logged>) = collected.lines.into_iter().partition(Logged::script_fault);
    let problems = report.as_ref().map(|r| problems(r, collected.stopped)).unwrap_or_default();
    let exit_code = if crash.is_some() { CRASHED } else if problems.is_empty() { PLAYED } else { PROBLEMS };
    if options.json {
        let output = Output { exit_code, mods, mod_units: mod_units.into_iter().collect(), report: report.as_ref(), crash: crash.as_ref(), script_faults, logged, lines_not_kept: collected.not_kept, stopped_scripts: collected.stopped, problems };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        print!("{}", told(options, &mods, &mod_units, report.as_ref(), crash.as_ref(), &script_faults, &logged, collected.not_kept, &problems, exit_code));
    }
    Ok(exit_code)
}

/// How the battle went.
enum Played {
    Ended(Report),
    /// What is known up to the crash (nothing, when it crashed while being set up).
    Crashed(Option<Report>, Crash),
    /// It could not be set up: no such map, sides...
    NotStarted(String),
}

/// Sets the battle up and plays it to its end, what the game logs collected, a panic caught.
fn play(vfs: &ta_vfs::Vfs, setup: Setup, options: &Options) -> Played {
    let catcher = Catcher::install();
    TICK.store(SETTING_UP, Ordering::Relaxed);
    *LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Collected::default();
    COLLECTING.store(true, Ordering::Relaxed);
    let (json, details) = (options.json, options.details);
    let mut out = |line: &str| {
        if details {
            if json { eprintln!("{line}") } else { println!("{line}") }
        }
    };
    let played = match catcher.run(|| Battle::new(vfs, setup, &mut out)) {
        Err(message) => Played::Crashed(None, Crash { tick: None, doing: "setting_up".into(), player: None, message }),
        Ok(Err(error)) => Played::NotStarted(error.to_string()),
        Ok(Ok(mut battle)) => {
            let mut crashed = None;
            // (`TA_SOAK_CRASH_AT=<tick>`: a crash there on purpose, to try what a crash tells.)
            let crash_at: Option<u64> = std::env::var("TA_SOAK_CRASH_AT").ok().and_then(|v| v.parse().ok());
            loop {
                TICK.store(battle.played(), Ordering::Relaxed);
                let on_purpose = crash_at == Some(battle.played());
                match catcher.run(|| {
                    assert!(!on_purpose, "a crash on purpose (TA_SOAK_CRASH_AT)");
                    battle.tick(&mut out)
                }) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(message) => {
                        let (doing, player) = doing(battle.phase());
                        crashed = Some(Crash { tick: Some(battle.now()), doing, player, message });
                        break;
                    }
                }
            }
            // (What is known so far, should telling its end crash.)
            let so_far = catcher.run(|| battle.so_far()).ok();
            match crashed {
                Some(crash) => Played::Crashed(so_far, crash),
                None => {
                    let now = battle.now();
                    match catcher.run(move || battle.finish(&mut out)) {
                        Ok(report) => Played::Ended(report),
                        Err(message) => Played::Crashed(so_far, Crash { tick: Some(now), doing: "telling".into(), player: None, message }),
                    }
                }
            }
        }
    };
    COLLECTING.store(false, Ordering::Relaxed);
    played
}

/// The hook a panic is caught by while the battle plays (in place of the one printing it): its
/// words, where in the code, and its backtrace when `RUST_BACKTRACE` asks for one. The hook the
/// program had is put back when it is dropped.
struct Catcher {
    caught: Arc<Mutex<Option<String>>>,
    previous: Option<Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static>>,
}

impl Catcher {
    fn install() -> Catcher {
        let caught: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let previous = std::panic::take_hook();
        let into = caught.clone();
        std::panic::set_hook(Box::new(move |info| {
            let words = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no words)".into());
            let place = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            let backtrace = std::backtrace::Backtrace::capture();
            let backtrace = if backtrace.status() == std::backtrace::BacktraceStatus::Captured { format!("\n{backtrace}") } else { String::new() };
            let mut caught = into.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            // (The first: one panic may set off others as it unwinds.)
            if caught.is_none() {
                *caught = Some(format!("{words}{place}{backtrace}"));
            }
        }));
        Catcher { caught, previous: Some(previous) }
    }

    /// Runs `f`: its value, or the words of the panic that stopped it.
    fn run<T>(&self, f: impl FnOnce() -> T) -> Result<T, String> {
        catch_unwind(AssertUnwindSafe(f)).map_err(|_| self.caught.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take().unwrap_or_else(|| "(no words)".into()))
    }
}

impl Drop for Catcher {
    fn drop(&mut self) {
        if let Some(previous) = self.previous.take() {
            std::panic::set_hook(previous);
        }
    }
}

/// What a battle in this phase was doing, in [`Crash::doing`]'s words, and which player.
fn doing(phase: Phase) -> (String, Option<u8>) {
    match phase {
        Phase::Thinking(p) => ("thinking".into(), Some(p)),
        Phase::Stepping => ("stepping".into(), None),
        Phase::Measuring => ("measuring".into(), None),
        Phase::Telling => ("telling".into(), None),
    }
}

/// The units the mods `order` define, or define again (their `units/*.fbi` as mounted), by name.
fn mod_units(vfs: &ta_vfs::Vfs, order: &[String]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for path in vfs.list("units", Some("fbi"), false) {
        if !vfs.origin(&path).is_some_and(|o| order.contains(&o.layer)) {
            continue;
        }
        let Some(bytes) = vfs.read_opt(&path) else { continue };
        let doc = ta_formats::tdf::parse_bytes(&bytes);
        if let Some(name) = doc.section("UNITINFO").and_then(|s| s.get("UnitName")).map(|n| n.trim().to_ascii_uppercase()).filter(|n| !n.is_empty()) {
            names.insert(name);
        }
    }
    names
}

/// What went wrong in a battle that played: a side that never finished a factory (in a battle long
/// enough to expect one), scripts the simulation had to stop, and the simulation's own checks
/// failing (a unit destroyed or finished twice).
pub fn problems(report: &Report, stopped_scripts: u64) -> Vec<String> {
    let mut problems = Vec::new();
    if report.ticks >= FACTORY_BY * 1800 {
        for p in report.players.iter().filter(|p| p.factories_finished == 0) {
            problems.push(format!("P{} ({}) never finished a factory: does a builder of its Commander's menu offer one it can build?", p.player, p.side));
        }
    }
    if stopped_scripts > 0 {
        problems.push(format!("the simulation stopped unit scripts {stopped_scripts} times (see the script faults)"));
    }
    if report.destroyed_twice > 0 {
        problems.push(format!("{} units were destroyed twice (the simulation's own check)", report.destroyed_twice));
    }
    if report.finished_twice > 0 {
        problems.push(format!("{} units were finished twice (the simulation's own check)", report.finished_twice));
    }
    problems
}

/// The report as text.
#[allow(clippy::too_many_arguments)]
fn told(options: &Options, mods: &[ModLine], mod_units: &BTreeSet<String>, report: Option<&Report>, crash: Option<&Crash>, script_faults: &[Logged], logged: &[Logged], not_kept: u64, problems: &[String], exit_code: i32) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let minutes = counted(options.minutes as usize, "minute", "minutes");
    let _ = writeln!(s, "TA Reborn soak: {}, {minutes}, seed {}, {:?}", options.map, options.seed, options.difficulty);
    if mods.is_empty() {
        let _ = writeln!(s, "No mods: the original game and TA Reborn's own content.");
    } else {
        let listed: Vec<String> = mods.iter().map(|m| format!("{} {} ({})", m.name, m.version, m.id)).collect();
        let _ = writeln!(s, "Mods, in load order: {}; {} of theirs.", listed.join(", "), counted(mod_units.len(), "unit", "units"));
    }
    if let Some(crash) = crash {
        let when = match crash.tick { Some(tick) => format!("at tick {tick} ({})", clock(tick)), None => "before it began".to_string() };
        let what = match (crash.doing.as_str(), crash.player) {
            ("setting_up", _) => "while the battle was set up (the game's data and the map read)".to_string(),
            ("thinking", Some(p)) => format!("while computer player P{p} chose its orders"),
            ("stepping", _) => "while the simulation played the tick".to_string(),
            ("measuring", _) => "while the battle was measured (the tool's own part)".to_string(),
            _ => "while the battle's end was told (the tool's own part)".to_string(),
        };
        let _ = writeln!(s, "\nThe battle crashed {when}, {what}:\n  {}", crash.message.replace('\n', "\n  "));
        if report.is_some() {
            let _ = writeln!(s, "What was known up to then:");
        }
    }
    if let Some(report) = report {
        let real = report.ticks as f64 / 30.0;
        let _ = writeln!(s, "{}", report.players.iter().map(|p| format!("P{} {} {:?}", p.player, p.side, p.difficulty)).collect::<Vec<_>>().join(" vs "));
        let _ = writeln!(s, "Played {} of battle in {:.1} s ({:.0}x real time).", clock(report.ticks), report.seconds, real / report.seconds.max(1e-6));
        let _ = writeln!(s, "\nResult: {}", result(report));
        for p in &report.players {
            s.push_str(&player(report, p, mod_units, !mods.is_empty()));
        }
        let offered: BTreeSet<&String> = report.players.iter().flat_map(|p| &p.offered).collect();
        let built: BTreeSet<&String> = report.players.iter().flat_map(|p| p.built.keys()).collect();
        let nowhere: Vec<&str> = mod_units.iter().filter(|u| !offered.contains(u) && !built.contains(u)).map(String::as_str).collect();
        if !nowhere.is_empty() {
            let sides: Vec<&str> = report.players.iter().map(|p| p.side.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
            let _ = writeln!(s, "\nThe mods' units no menu of {} offers (a builder's menu names them: docs/MODDING.md, \"Build menus\"): {}", sides.join(" or "), nowhere.join(", "));
        }
    }
    if !script_faults.is_empty() {
        let _ = writeln!(s, "\nScript faults (the simulation's log does not name the unit; `ta-tools cob scripts/<unit>.cob` shows a script):");
        for l in script_faults {
            let _ = writeln!(s, "  {} x {} ({})", l.count, l.message, first(l));
        }
    }
    if !logged.is_empty() {
        let _ = writeln!(s, "\nWhat the game logged:");
        for l in logged {
            let _ = writeln!(s, "  {} x {}: {} ({}, {})", l.count, l.level, l.message, l.target, first(l));
        }
    }
    if not_kept > 0 {
        let _ = writeln!(s, "\n{}, not kept: only the first {MOST_LINES} kinds of line are.", counted(not_kept as usize, "more line logged", "more lines logged"));
    }
    if !problems.is_empty() {
        let _ = writeln!(s, "\nProblems:");
        for p in problems {
            let _ = writeln!(s, "  - {p}");
        }
    }
    let verdict = match exit_code {
        PLAYED => "the battle played to its end",
        PROBLEMS => "it played, but something went wrong (Problems above)",
        _ => "the battle crashed",
    };
    let _ = writeln!(s, "\nExit code {exit_code}: {verdict}.");
    s
}

/// When a logged line came first.
fn first(l: &Logged) -> String {
    match l.first_tick {
        Some(tick) => format!("first at {}", clock(tick)),
        None => "as the data was read".to_string(),
    }
}

/// Who won, in words.
fn result(report: &Report) -> String {
    let side = |p: u8| report.players.get(p as usize).map_or_else(String::new, |r| r.side.clone());
    match &report.outcome {
        Outcome::Won { player } => {
            let beaten: Vec<String> = report.players.iter().filter(|p| p.player != *player).map(|p| match p.defeated_at { Some(m) => format!("P{} was beaten by minute {}", p.player, m + 1), None => format!("P{} was beaten", p.player) }).collect();
            format!("P{player} ({}) won: {}.", side(*player), beaten.join(", "))
        }
        Outcome::Standing { leader, worth } => {
            let worths: Vec<String> = worth.iter().enumerate().map(|(p, w)| format!("P{p} {}", thousands(*w))).collect();
            format!("no side was beaten; P{leader} ({}) is ahead on points (what each owns at its cost, Commanders left out): {}.", side(*leader), worths.join(", "))
        }
        Outcome::Unknown => "not known: the battle did not end.".to_string(),
    }
}

/// A player's part of the report.
fn player(report: &Report, p: &PlayerReport, mod_units: &BTreeSet<String>, with_mods: bool) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let index = p.player as usize;
    let _ = writeln!(s, "\nP{} {} ({:?}){}:", p.player, p.side, p.difficulty, match p.defeated_at { Some(m) => format!(", beaten by minute {}", m + 1), None => String::new() });
    let incomes: Vec<String> = report.income.iter().filter(|at| [5, 10, 20, 30].contains(&at.minute)).filter_map(|at| Some(format!("{:.1} metal and {:.0} energy a second at minute {}", at.metal.get(index)?, at.energy.get(index)?, at.minute))).collect();
    let made = format!("made {} metal and {} energy in all", thousands(p.metal_made as i64), thousands(p.energy_made as i64));
    let _ = writeln!(s, "  Income: {}{made}.", if incomes.is_empty() { String::new() } else { format!("{}; ", incomes.join("; ")) });
    match &p.army_at_end {
        Some(army) => {
            let _ = writeln!(s, "  Army at the end: {} tier 1, {} tier 2, {} tier 3, {} experimental; {} units in all. Destroyed {} units, lost {}.", army.count[0], army.count[1], army.count[2], army.count[3], p.units_at_end, p.kills, p.lost);
        }
        None => {
            let _ = writeln!(s, "  {} units at the last look; destroyed {} units, lost {}.", p.units_at_end, p.kills, p.lost);
        }
    }
    let mut built: Vec<(&String, &u32)> = p.built.iter().collect();
    built.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    const SHOWN: usize = 12;
    let listed: Vec<String> = built.iter().take(SHOWN).map(|(name, count)| format!("{name} {count}")).collect();
    let more = if built.len() > SHOWN { format!(", and {} more types", built.len() - SHOWN) } else { String::new() };
    let _ = writeln!(s, "  Built {} units of {} types: {}{more}.", p.finished, built.len(), listed.join(", "));
    if !p.upgraded.is_empty() {
        let upgraded: Vec<String> = p.upgraded.iter().map(|(name, count)| format!("{name} {count}")).collect();
        let _ = writeln!(s, "  Upgraded in place into: {}.", upgraded.join(", "));
    }
    // (The mods' units this side built, if its menus offer any or it built some.)
    if with_mods && (p.offered.iter().any(|n| mod_units.contains(n)) || p.built.keys().any(|n| mod_units.contains(n))) {
        let ours: Vec<String> = built.iter().filter(|(name, _)| mod_units.contains(*name)).map(|(name, count)| format!("{name} {count}")).collect();
        let _ = writeln!(s, "  The mods' units built: {}.", if ours.is_empty() { "none".to_string() } else { ours.join(", ") });
        let never: Vec<&str> = p.never_built.iter().filter(|n| mod_units.contains(*n)).map(String::as_str).collect();
        if !never.is_empty() {
            let _ = writeln!(s, "  The mods' units on its menus it never built: {}.", never.join(", "));
        }
    }
    let _ = writeln!(s, "  Never built {} of the {} units its menus offer.", p.never_built.len(), p.offered.len());
    let mut factories: Vec<&ta_ai::soak::FactoryUse> = p.factories.iter().filter(|f| f.seconds > 0).collect();
    factories.sort_by(|a, b| b.idle_seconds.cmp(&a.idle_seconds).then(a.factory.cmp(&b.factory)));
    if factories.is_empty() {
        let _ = writeln!(s, "  Factories: none finished.");
    } else {
        let idle: Vec<String> = factories.iter().map(|f| format!("{} idle {}% of its {}", f.factory, f.idle_seconds * 100 / f.seconds, clock(f.seconds as u64 * 30))).collect();
        let _ = writeln!(s, "  Factories ({} finished): {}.", p.factories_finished, idle.join("; "));
    }
    match (p.short_of_metal, p.short_of_energy) {
        (Some(metal), Some(energy)) => {
            let _ = writeln!(s, "  From minute 3, short of metal {:.0}% of the time, of energy {:.0}% (its store all but empty while its builders asked for more than came in).", metal * 100.0, energy * 100.0);
        }
        _ => {}
    }
    s
}

/// A count and what it counts (`1 unit`, `2 units`).
fn counted(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// Ticks as minutes and seconds of battle (`12:00`).
fn clock(ticks: u64) -> String {
    let seconds = ticks / 30;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A number with its thousands apart (`12,345`).
fn thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(p: u8, factories: u32) -> PlayerReport {
        PlayerReport {
            player: p,
            side: if p == 0 { "ARM".into() } else { "CORE".into() },
            difficulty: ta_ai::Difficulty::Normal,
            persona: ta_ai::Persona::Balanced,
            bonus: 0,
            team: None,
            defeated_at: None,
            commander_lost_at: None,
            units_at_end: 10,
            finished: 9,
            built: Default::default(),
            upgraded: Default::default(),
            offered: Vec::new(),
            never_built: Vec::new(),
            factories_finished: factories,
            factories: Vec::new(),
            metal_made: 1000.0,
            energy_made: 20000.0,
            kills: 0,
            lost: 0,
            army_at_end: None,
            army_finished: [0; 4],
            experimentals: Vec::new(),
            short_of_metal: None,
            short_of_energy: None,
        }
    }

    fn report(minutes: u64, factories: [u32; 2]) -> Report {
        Report {
            map: "Mossvale".into(),
            seed: 7,
            minutes,
            ticks: minutes * 1800,
            seconds: 1.0,
            ai_seconds: 0.1,
            decided_early: false,
            outcome: Outcome::Standing { leader: 0, worth: vec![10, 5] },
            players: vec![player(0, factories[0]), player(1, factories[1])],
            income: Vec::new(),
            shots: 100,
            deaths: 4,
            peak_units: 20,
            destroyed_twice: 0,
            finished_twice: 0,
            checksum: Some(1),
        }
    }

    /// A battle that played with every side's factory and no script stopped has no problems; a
    /// side without a factory by minute 3, a script the simulation stopped, or a unit destroyed or
    /// finished twice is one (exit code 2), and a script that only ran long in a tick is not.
    #[test]
    fn what_counts_as_a_problem() {
        assert!(problems(&report(12, [2, 1]), 0).is_empty());
        assert!(problems(&report(2, [0, 0]), 0).is_empty(), "too short to expect a factory");
        let none = problems(&report(12, [2, 0]), 0);
        assert_eq!(none.len(), 1);
        assert!(none[0].starts_with("P1 (CORE) never finished a factory"), "{none:?}");
        let mut log = Collected::default();
        log.add("warn", "ta_sim::cob", "COB thread in AimPrimary exceeded its instruction budget; yielding".into(), 40);
        assert!(problems(&report(12, [1, 1]), log.stopped).is_empty(), "a script that only ran long");
        for tick in [41, 42, 43] {
            log.add("warn", "ta_sim::cob", "COB stack overflow; killing thread".into(), tick);
        }
        assert_eq!(problems(&report(12, [1, 1]), log.stopped), ["the simulation stopped unit scripts 3 times (see the script faults)"]);
        let mut twice = report(12, [1, 1]);
        twice.destroyed_twice = 1;
        twice.finished_twice = 2;
        assert_eq!(problems(&twice, 0).len(), 2);
    }

    /// How much of the log is kept never changes the verdict: a script stopped once the most lines
    /// are kept is counted all the same, the lines past those are counted, and no kept line is
    /// written over.
    #[test]
    fn stopped_scripts_are_counted_past_the_lines_kept() {
        let mut log = Collected::default();
        for i in 0..MOST_LINES {
            log.add("warn", "ta_sim::defs", format!("model {i} has no pieces"), SETTING_UP);
        }
        log.add("warn", "ta_sim::cob", "COB stack overflow; killing thread".into(), 900);
        log.add("warn", "ta_sim::cob", "COB stack overflow; killing thread".into(), 901);
        log.add("warn", "ta_sim::defs", "model 0 has no pieces".into(), SETTING_UP);
        assert_eq!((log.lines.len(), log.not_kept, log.stopped), (MOST_LINES, 2, 2));
        assert_eq!(log.lines[0].count, 2, "a kept line's words counted on it");
        assert_eq!(log.lines.last().map(|l| l.message.as_str()), Some(format!("model {} has no pieces", MOST_LINES - 1).as_str()));
        assert_eq!(problems(&report(12, [1, 1]), log.stopped).len(), 1);
    }

    /// The text names the result, each side, the mods' units that no menu offers, the problems and
    /// the exit code.
    #[test]
    fn the_report_reads_for_a_mods_maker() {
        let options = Options { map: "Mossvale".into(), minutes: 12, sides: Vec::new(), difficulty: ta_ai::Difficulty::Normal, seed: 7, starts: Vec::new(), persona: Vec::new(), json: false, details: false };
        let mut played = report(12, [1, 0]);
        played.players[0].built.insert("SPRINTER".into(), 4);
        played.players[0].offered = vec!["SPRINTER".into()];
        let mods = [ModLine { id: "starter".into(), name: "Starter".into(), version: "0.1".into() }];
        let units: BTreeSet<String> = ["SPRINTER".to_string(), "LOST".to_string()].into();
        let found = problems(&played, 0);
        let text = told(&options, &mods, &units, Some(&played), None, &[], &[], 3, &found, PROBLEMS);
        for part in ["3 more lines logged, not kept: only the first 200 kinds of line are.", "Mods, in load order: Starter 0.1 (starter); 2 units of theirs.", "P0 (ARM) is ahead on points (what each owns at its cost, Commanders left out): P0 10, P1 5.", "The mods' units built: SPRINTER 4.", "no menu of ARM or CORE offers", ": LOST", "P1 (CORE) never finished a factory", "Exit code 2"] {
            assert!(text.contains(part), "{part:?} in:\n{text}");
        }
        // (Only the side whose menus offer them is told of the mods' units it built.)
        assert_eq!(text.matches("The mods' units built").count(), 1, "{text}");
        let crash = Crash { tick: Some(3600), doing: "thinking".into(), player: Some(1), message: "index out of bounds at crates/ta_ai/src/lib.rs:1".into() };
        let text = told(&options, &[], &BTreeSet::new(), None, Some(&crash), &[], &[], 0, &[], CRASHED);
        assert!(text.contains("crashed at tick 3600 (2:00), while computer player P1 chose its orders") && text.contains("Exit code 3"), "{text}");
    }

    /// A panic while the battle plays is caught with its words and where it happened, and the
    /// hook the program had is back once the battle is over.
    #[test]
    fn a_panic_is_caught_and_told() {
        let catcher = Catcher::install();
        assert_eq!(catcher.run(|| 7), Ok(7));
        let told = catcher.run(|| -> u32 { panic!("index out of bounds") }).unwrap_err();
        assert!(told.starts_with("index out of bounds at ") && told.contains("soak.rs"), "{told}");
        let told = catcher.run(|| -> u32 { panic!("{} of {}", 3, 2) }).unwrap_err();
        assert!(told.starts_with("3 of 2 at "), "{told}");
        drop(catcher);
    }

    /// The mods' units are those their own unit files define, as mounted: not the original game's.
    #[test]
    fn the_mods_units_are_their_own_files() {
        let root = std::env::temp_dir().join(format!("ta_soak_units_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        crate::mod_new::run(&root.join("starter"), Some("starter".into()), None).unwrap();
        std::fs::create_dir_all(root.join("base/units")).unwrap();
        std::fs::write(root.join("base/units/armpw.fbi"), "[UNITINFO]{UnitName=ARMPW;}").unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&root.join("base"), "base").unwrap();
        vfs.mount_mod_dir(&root.join("starter"), "starter").unwrap();
        assert_eq!(mod_units(&vfs, &["starter".to_string()]), BTreeSet::from(["SPRINTER".to_string()]));
        assert!(mod_units(&vfs, &[]).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn numbers_read_plainly() {
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(-1000), "-1,000");
        assert_eq!(thousands(999), "999");
        assert_eq!(clock(1800 * 12), "12:00");
        assert_eq!(clock(45), "0:01");
    }
}
