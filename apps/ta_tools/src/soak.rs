//! `ta-tools soak`: two computer players fight a battle on the game's data with the `--mod`s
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
//! A mod's computer player may play ([`Asked`]: `--ai`, `--against`): it plays in its sandbox
//! as the game runs it, its thinks timed and what they used of their allowances measured
//! ([`Measures`]; with `--details`, where their time went, by the contract's import), and the
//! battle is played twice, to prove it plays the same each time, as multiplayer needs ([`Twice`]).
//!
//! Exit codes: 0 the battle played to its end; 1 it could not start (an error, from `main`);
//! 2 it played but something went wrong ([`problems`]); 3 the simulation or a computer player
//! crashed.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use serde::Serialize;
use ta_ai::soak::{Battle, Outcome, Phase, PlayerReport, Report, Setup};

/// What `ta-tools soak` was asked for.
pub struct Options {
    pub map: String,
    pub minutes: u64,
    pub sides: Vec<String>,
    pub difficulty: ta_ai::Difficulty,
    pub seed: u64,
    pub json: bool,
    pub details: bool,
    /// A mod's computer player for the even players (P0, P2...): `--ai`.
    pub ai: Option<Asked>,
    /// Who plays the odd players (P1, P3...): `--against` (none: the game's own at `difficulty`).
    pub against: Option<Against>,
    /// How many players: the sides go round them, and the even and odd players' computer players.
    pub players: usize,
    /// The start positions by their number in the map's list (from 0), one for each player in
    /// turn (none: the map's first ones, in its order): `--starts`.
    pub starts: Vec<usize>,
    /// Played once, though a mod's computer player plays (else twice, to prove it plays the same).
    pub once: bool,
    /// A player that loses its Commander is beaten, and the battle ends with one team left, as a
    /// skirmish does by default: `--commander`.
    pub commander: bool,
}

/// A mod's computer player asked for: `<id>` or `<mod id>/<id>`, with its options after a colon
/// (`ta42:difficulty=hard,zones=on`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub mod_id: Option<String>,
    pub id: String,
    pub options: Vec<(String, String)>,
}

impl Asked {
    pub fn parse(text: &str) -> Result<Asked> {
        let (name, options) = text.split_once(':').unwrap_or((text, ""));
        // (A mod's id is read in lower case, whatever its mod.toml says: so is it here.)
        let (mod_id, id) = match name.rsplit_once('/') {
            Some((m, id)) => (Some(m.trim().to_lowercase()).filter(|m| !m.is_empty()), id.trim()),
            None => (None, name.trim()),
        };
        anyhow::ensure!(!id.is_empty(), "{text:?}: a computer player's id (its [[computer_player]]'s in the mod's mod.toml), or <mod id>/<id>, then its options: ta42:difficulty=hard");
        let options = options
            .split(',')
            .filter(|o| !o.trim().is_empty())
            .map(|o| {
                let (k, v) = o.split_once('=').ok_or_else(|| anyhow::anyhow!("{o:?} is no option of a computer player: <option>=<choice>, as ta42:difficulty=hard"))?;
                Ok((k.trim().to_string(), v.trim().to_string()))
            })
            .collect::<Result<_>>()?;
        Ok(Asked { mod_id, id: id.to_string(), options })
    }
}

/// Who plays the odd players: the game's own computer player at a level, or a mod's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Against {
    Own(ta_ai::Difficulty),
    Mod(Asked),
}

impl Against {
    pub fn parse(text: &str) -> Result<Against> {
        Ok(match text.trim().to_ascii_lowercase().as_str() {
            "easy" => Against::Own(ta_ai::Difficulty::Easy),
            "normal" => Against::Own(ta_ai::Difficulty::Normal),
            "hard" => Against::Own(ta_ai::Difficulty::Hard),
            _ => Against::Mod(Asked::parse(text)?),
        })
    }
}

/// A mod's computer player found in the mods given: its mod, its manifest's entry, its module
/// and its options, made whole.
struct Found {
    mod_id: String,
    player: ta_vfs::mods::ComputerPlayer,
    module: Vec<u8>,
    options: Vec<(String, String)>,
}

impl Found {
    /// `<mod id>/<id>`, as the report names it.
    fn label(&self) -> String {
        format!("{}/{}", self.mod_id, self.player.id)
    }
}

/// The computer player `asked` among the mods `given` (as mounted: each its own layer), its
/// options checked against those it has.
fn find(asked: &Asked, given: &[ta_vfs::mods::ModInfo], vfs: &ta_vfs::Vfs) -> Result<Found> {
    let all: Vec<(&ta_vfs::mods::ModInfo, &ta_vfs::mods::ComputerPlayer)> = given.iter().flat_map(|m| m.manifest.computer_players.iter().map(move |p| (m, p))).collect();
    let named: Vec<String> = all.iter().map(|(m, p)| format!("{}/{}", m.manifest.id, p.id)).collect();
    let matching: Vec<_> = all.iter().filter(|(m, p)| p.id == asked.id && asked.mod_id.as_ref().is_none_or(|id| *id == m.manifest.id)).collect();
    let (info, player) = match matching.as_slice() {
        [one] => **one,
        [] if named.is_empty() => anyhow::bail!("no mod given has a computer player: give the mod with --mod <its folder>, its mod.toml naming one ([[computer_player]])"),
        [] => anyhow::bail!("no computer player {} in the mods given; theirs: {}", asked.id, named.join(", ")),
        _ => anyhow::bail!("more than one mod has a computer player {}: name it with its mod's id, as {}", asked.id, named.iter().filter(|n| n.ends_with(&format!("/{}", asked.id))).cloned().collect::<Vec<_>>().join(" or ")),
    };
    let label = format!("{}/{}", info.manifest.id, player.id);
    anyhow::ensure!(player.complete(), "{label}: the game would not offer it (`ta-tools validate-mod` says why)");
    let path = player.module_path().ok_or_else(|| anyhow::anyhow!("{label}: its module is no ai/<name>.wasm"))?;
    // (As the game reads it: a mod that counts only where seated, whatever a mod after it replaces
    // `ai/` with.)
    let read = if ta_vfs::mods::counts_only_where_seated(info) { vfs.read_layer_whole(&info.manifest.id, &path) } else { vfs.read_layer(&info.manifest.id, &path) };
    let module = read.map_err(|_| anyhow::anyhow!("{label}: its module, {path}, is not in the mod (`ta-tools ai build` makes it)"))?;
    for (option, choice) in &asked.options {
        let Some(o) = player.options.iter().find(|o| o.id == *option) else {
            let theirs: Vec<&str> = player.options.iter().map(|o| o.id.as_str()).collect();
            anyhow::bail!("{label} has no option {option}{}", if theirs.is_empty() { String::from(" (it has none)") } else { format!("; its options: {}", theirs.join(", ")) });
        };
        anyhow::ensure!(o.choices.iter().any(|c| c.id == *choice), "{label}: {choice} is not one of {option}'s choices: {}", o.choices.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "));
    }
    Ok(Found { mod_id: info.manifest.id.clone(), options: player.settle(&asked.options), player: player.clone(), module })
}

/// How a mod's computer player played: its thinks, how long they took on this computer, what
/// they used of their allowances, the memory it held, and why it stopped, if it did.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Measures {
    pub player: u8,
    /// `<mod id>/<id>`, its name, and its options as it played.
    pub computer: String,
    pub name: String,
    pub options: Vec<(String, String)>,
    /// The version of the contract its module was made for (`1.2.0`), and so its turns: from
    /// 1.2 on (`together`), on the half second's first tick with the battle's other modules made
    /// so; before, a turn of its own.
    pub made_for: String,
    pub together: bool,
    /// The turns it thought on, and their time on this computer, in seconds: all told, and the
    /// longest.
    pub thinks: u64,
    pub think_seconds: f64,
    pub longest_think: f64,
    /// The fuel its thinks burned all told, and the most a think did, of `fuel_allowed`.
    pub fuel: u64,
    pub most_fuel: u64,
    pub fuel_allowed: u64,
    /// The most of the game's work a think asked for, of `work_allowed`.
    pub most_work: i64,
    pub work_allowed: i64,
    /// The most memory it held, in bytes, of `memory_allowed`.
    pub most_memory: u64,
    pub memory_allowed: u64,
    /// When it stopped (the tick) and why: the game's own played on in its place.
    pub stopped: Option<(u64, String)>,
    /// What it said (the contract's `voice`): its answers to its allies' signals; its lines, how
    /// many times each, by key; lines by keys its mod's manifest does not give it (nobody hears
    /// them); and the things said past its voice's allowance (nobody heard them either).
    pub answers: u64,
    pub lines: std::collections::BTreeMap<String, u64>,
    pub unknown_lines: std::collections::BTreeMap<String, u64>,
    pub not_heard: u64,
    /// With `--details`: where its thinks' time went, most first: the game answering each of the
    /// contract's imports it called, and taking the battle's snapshot for each think (the rest of
    /// `think_seconds` its own, and the answers' passage into its memory).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<ImportLine>,
}

/// An import's calls in a mod's computer player's thinks, and the time the game took answering
/// them (in seconds, on this computer), all told; or the battle's snapshots.
#[derive(Clone, Debug, Serialize)]
pub struct ImportLine {
    /// The contract's interface and function (`queries.component`), or `(the battle's snapshot)`.
    pub import: String,
    pub calls: u64,
    pub seconds: f64,
}

/// A mod's computer player in its sandbox, as the game runs it, measured as it plays; the keys of
/// its lines.
struct Sandboxed {
    computer: ta_ai_host::Computer,
    measures: Rc<RefCell<Measures>>,
    lines: BTreeSet<String>,
}

impl ta_ai::soak::Thinker for Sandboxed {
    fn think(&mut self, sim: &ta_sim::Sim) -> Vec<ta_sim::Command> {
        use ta_ai_host::Computer;
        let (playing, before) = match &self.computer {
            Computer::Module { ai, stand_in } => (stand_in.is_none(), ai.thinks()),
            Computer::BuiltIn(_) => (false, 0),
        };
        let started = Instant::now();
        let commands = self.computer.think(sim);
        let took = started.elapsed().as_secs_f64();
        if let (true, Computer::Module { ai, .. }) = (playing, &self.computer)
            && ai.thinks() > before
        {
            let mut m = self.measures.borrow_mut();
            m.thinks += 1;
            m.think_seconds += took;
            m.longest_think = m.longest_think.max(took);
            m.most_memory = m.most_memory.max(ai.memory() as u64);
            match ai.failure() {
                Some(failure) => m.stopped = Some((sim.tick, failure.to_string())),
                None => {
                    let fuel = ta_ai_host::THINK_FUEL.saturating_sub(ai.fuel_left());
                    m.fuel += fuel;
                    m.most_fuel = m.most_fuel.max(fuel);
                    m.most_work = m.most_work.max(ta_ai_host::THINK_WORK - ai.work_left());
                }
            }
        }
        if let Computer::Module { ai, .. } = &mut self.computer {
            let (answers, lines, not_heard) = (ai.take_answers(), ai.take_lines(), ai.not_heard());
            let mut m = self.measures.borrow_mut();
            if let Some(times) = ai.import_times() {
                m.imports = times.into_iter().map(|(import, t)| ImportLine { import: import.to_string(), calls: t.calls, seconds: t.nanos as f64 / 1e9 }).collect();
            }
            m.answers += answers.len() as u64;
            m.not_heard = not_heard;
            for line in lines {
                let kept = if self.lines.contains(&line.key) { &mut m.lines } else { &mut m.unknown_lines };
                *kept.entry(line.key).or_default() += 1;
            }
        }
        // (What the game's own says standing in for it: set aside.)
        self.computer.take_answers();
        commands
    }
}

/// Whether the battle played the same the second time: the simulation's checksum compared every
/// second of battle, and the tick by which they parted, if they did.
#[derive(Clone, Debug, Serialize)]
pub struct Twice {
    pub same: bool,
    pub parted_by: Option<u64>,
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
    /// The mods' computer players that played, and whether the battle played the same twice.
    computers: &'a [Measures],
    twice: Option<&'a Twice>,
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
    let vfs = std::sync::Arc::new(mounted.vfs);
    // (Those of them that count only where a battle seats their computer players: as in the game,
    // their files are there for its computer players only when it seats one.)
    let seat_only: std::collections::BTreeSet<String> = given.iter().filter(|m| order.contains(&m.manifest.id) && ta_vfs::mods::counts_only_where_seated(m)).map(|m| m.manifest.id.clone()).collect();
    let mods: Vec<ModLine> = order.iter().filter_map(|id| given.iter().find(|m| m.manifest.id == *id)).map(|m| ModLine { id: m.manifest.id.clone(), name: m.manifest.name.clone(), version: m.manifest.version.clone() }).collect();
    let mod_units = mod_units(&vfs, &order);
    // (The mods' computer players asked for, found in the mods given: the even players', then
    // the odd players'.)
    let even = options.ai.as_ref().map(|asked| find(asked, &given, &vfs)).transpose()?;
    let odd = match &options.against {
        Some(Against::Mod(asked)) => Some(find(asked, &given, &vfs)?),
        _ => None,
    };
    let own_odd = match &options.against {
        Some(Against::Own(level)) => *level,
        _ => options.difficulty,
    };
    let seats: Vec<(usize, &Found)> = (0..options.players).filter_map(|p| if p % 2 == 0 { even.as_ref() } else { odd.as_ref() }.map(|found| (p, found))).collect();
    let setup = Setup {
        map: options.map.clone(),
        minutes: options.minutes,
        sides: options.sides.clone(),
        players: options.players,
        starts: options.starts.clone(),
        seed: options.seed,
        difficulty: [options.difficulty, own_odd],
        commander: options.commander,
        until_decided: options.commander,
        ..Setup::default()
    };
    if !options.json {
        eprintln!("Playing {} of battle on {}…", counted(options.minutes as usize, "minute", "minutes"), options.map);
    }
    let twice = !seats.is_empty() && !options.once;
    let (played, computers, checksums) = play(&vfs, &seat_only, setup.clone(), options.json, options.details, &seats, twice);
    let (report, mut crash) = match played {
        Played::Ended(report) => (Some(report), None),
        Played::Crashed(report, crash) => (report, Some(crash)),
        Played::NotStarted(error) => anyhow::bail!("{error}"),
    };
    let collected = std::mem::take(&mut *LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
    // (Played again, unwatched, its checksums compared with the first's.)
    let twice = (twice && crash.is_none()).then(|| {
        if !options.json {
            eprintln!("Playing it again, to prove it plays the same…");
        }
        let (again, _, checksums_again) = play(&vfs, &seat_only, setup, options.json, false, &seats, true);
        drop(std::mem::take(&mut *LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner())));
        let parted = checksums.iter().zip(&checksums_again).position(|(a, b)| a != b);
        let ended = matches!(again, Played::Ended(_)) && checksums.len() == checksums_again.len();
        // (A crash the second time is the battle's crash all the same: told, and the exit its.)
        if let Played::Crashed(_, again) = again {
            crash = Some(again);
        }
        Twice { same: parted.is_none() && ended, parted_by: parted.map(|i| (i as u64 + 1) * CHECKED_EVERY) }
    });
    let (script_faults, logged): (Vec<Logged>, Vec<Logged>) = collected.lines.into_iter().partition(Logged::script_fault);
    let mut problems = report.as_ref().map(|r| problems(r, collected.stopped)).unwrap_or_default();
    problems.extend(computer_problems(&computers, twice.as_ref()));
    let exit_code = if crash.is_some() { CRASHED } else if problems.is_empty() { PLAYED } else { PROBLEMS };
    if options.json {
        let output = Output { exit_code, mods, mod_units: mod_units.into_iter().collect(), report: report.as_ref(), computers: &computers, twice: twice.as_ref(), crash: crash.as_ref(), script_faults, logged, lines_not_kept: collected.not_kept, stopped_scripts: collected.stopped, problems };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        print!("{}", told(options, &mods, &mod_units, report.as_ref(), &computers, twice.as_ref(), crash.as_ref(), &script_faults, &logged, collected.not_kept, &problems, exit_code));
    }
    Ok(exit_code)
}

/// How often the battle's state is compared when it is played twice, in ticks (a second of battle).
const CHECKED_EVERY: u64 = 30;

/// What went wrong with the mods' computer players: one that stopped, and a battle that played
/// otherwise the second time.
fn computer_problems(computers: &[Measures], twice: Option<&Twice>) -> Vec<String> {
    let mut problems = Vec::new();
    for m in computers {
        if let Some((tick, why)) = &m.stopped {
            problems.push(format!("P{}'s computer player {} stopped at {}: it {why} (the game's own played on in its place)", m.player, m.computer, clock(*tick)));
        }
        if !m.unknown_lines.is_empty() {
            problems.push(format!("P{}'s computer player {} said lines its mod.toml does not give it, which nobody hears: {}", m.player, m.computer, by_key(&m.unknown_lines)));
        }
    }
    match twice {
        Some(Twice { same: false, parted_by: Some(tick) }) => problems.push(format!(
            "the battle played otherwise the second time, by {}: a computer player of the mods decides otherwise from one playing to the next (in multiplayer, the battle would fall out of step)",
            clock(*tick)
        )),
        Some(Twice { same: false, parted_by: None }) => problems.push("the second playing did not end as the first did".to_string()),
        _ => {}
    }
    problems
}

/// How the battle went.
enum Played {
    Ended(Report),
    /// What is known up to the crash (nothing, when it crashed while being set up).
    Crashed(Option<Report>, Crash),
    /// It could not be set up: no such map, sides...
    NotStarted(String),
}

/// Sets the battle up and plays it to its end, what the game logs collected, a panic caught: the
/// mods' computer players `seats` seated in their sandboxes (measured), and with `checked` the
/// simulation's checksum every [`CHECKED_EVERY`] ticks.
fn play(vfs: &std::sync::Arc<ta_vfs::Vfs>, seat_only: &std::collections::BTreeSet<String>, setup: Setup, json: bool, details: bool, seats: &[(usize, &Found)], checked: bool) -> (Played, Vec<Measures>, Vec<u64>) {
    let catcher = Catcher::install();
    TICK.store(SETTING_UP, Ordering::Relaxed);
    *LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Collected::default();
    COLLECTING.store(true, Ordering::Relaxed);
    let mut out = |line: &str| {
        if details {
            if json { eprintln!("{line}") } else { println!("{line}") }
        }
    };
    let mut measures: Vec<Rc<RefCell<Measures>>> = Vec::new();
    let mut checksums = Vec::new();
    let played = match catcher.run(|| Battle::new(vfs, setup, &mut out)) {
        Err(message) => Played::Crashed(None, Crash { tick: None, doing: "setting_up".into(), player: None, message }),
        Ok(Err(error)) => Played::NotStarted(error.to_string()),
        Ok(Ok(mut battle)) => match seat(&mut battle, seats, &ai_files(vfs, seat_only, seats), details, &mut measures) {
            Err(error) => Played::NotStarted(error),
            Ok(()) => played(&catcher, battle, &mut out, checked.then_some(&mut checksums)),
        },
    };
    COLLECTING.store(false, Ordering::Relaxed);
    (played, measures.into_iter().map(|m| m.borrow().clone()).collect(), checksums)
}

/// The files under `ai/` the battle's modules may read, as the game gives them (its `mod_ai::ai_files`):
/// those mounted, but those of the mods that count only where seated (`seat_only`) that `seats`
/// do not seat, theirs beneath the others' (`ta_vfs::mods::BattleAiFiles`).
fn ai_files(vfs: &std::sync::Arc<ta_vfs::Vfs>, seat_only: &std::collections::BTreeSet<String>, seats: &[(usize, &Found)]) -> std::sync::Arc<ta_ai_host::AiFiles> {
    let seated = seats.iter().map(|(_, found)| found.mod_id.clone()).collect();
    let battle = ta_vfs::mods::BattleAiFiles::new(vfs, seat_only, &seated);
    let read = vfs.clone();
    ta_ai_host::AiFiles::new(battle.listed.clone(), move |path| battle.read(&read, path))
}

/// Seats the mods' computer players `seats` in the battle, each in its sandbox, as the game
/// starts them (with the battle's `files`), with `timed` their imports timed: why one could not
/// start, if one could not.
fn seat(battle: &mut Battle, seats: &[(usize, &Found)], files: &std::sync::Arc<ta_ai_host::AiFiles>, timed: bool, measures: &mut Vec<Rc<RefCell<Measures>>>) -> Result<(), String> {
    for &(p, found) in seats {
        let (mut computer, failure) = ta_ai_host::Computer::module(ta_ai_host::Engine::shared(), &found.module, p as u8, &found.options, files, battle.sim());
        if let Some(failure) = failure {
            return Err(format!("P{p}'s computer player {} {failure}", found.label()));
        }
        let (mut made_for, mut together) = (String::new(), false);
        if let Some(ai) = computer.module_ai_mut() {
            ai.time_imports(timed);
            (made_for, together) = (ai.made_for(), ai.schedule() == ta_ai::Schedule::Together);
        }
        let m = Rc::new(RefCell::new(Measures {
            player: p as u8,
            computer: found.label(),
            name: found.player.name.clone(),
            options: found.options.clone(),
            made_for,
            together,
            fuel_allowed: ta_ai_host::THINK_FUEL,
            work_allowed: ta_ai_host::THINK_WORK,
            memory_allowed: ta_ai_host::MAX_MEMORY as u64,
            ..Measures::default()
        }));
        battle.play_with(p, &found.label(), Box::new(Sandboxed { computer, measures: m.clone(), lines: found.player.lines.keys().cloned().collect() }));
        measures.push(m);
    }
    Ok(())
}

/// Plays the battle set up to its end, a panic caught; the checksums every [`CHECKED_EVERY`]
/// ticks into `checksums`, if given.
fn played(catcher: &Catcher, mut battle: Battle, out: &mut dyn FnMut(&str), mut checksums: Option<&mut Vec<u64>>) -> Played {
    let mut crashed = None;
    // (`TA_SOAK_CRASH_AT=<tick>`: a crash there on purpose, to try what a crash tells.)
    let crash_at: Option<u64> = std::env::var("TA_SOAK_CRASH_AT").ok().and_then(|v| v.parse().ok());
    loop {
        TICK.store(battle.played(), Ordering::Relaxed);
        let on_purpose = crash_at == Some(battle.played());
        match catcher.run(|| {
            assert!(!on_purpose, "a crash on purpose (TA_SOAK_CRASH_AT)");
            battle.tick(out)
        }) {
            Ok(true) => {
                if let Some(checksums) = checksums.as_deref_mut()
                    && battle.played() % CHECKED_EVERY == 0
                {
                    checksums.push(battle.sim().checksum());
                }
            }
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
            match catcher.run(move || battle.finish(out)) {
                Ok(report) => Played::Ended(report),
                Err(message) => Played::Crashed(so_far, Crash { tick: Some(now), doing: "telling".into(), player: None, message }),
            }
        }
    }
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
fn told(options: &Options, mods: &[ModLine], mod_units: &BTreeSet<String>, report: Option<&Report>, computers: &[Measures], twice: Option<&Twice>, crash: Option<&Crash>, script_faults: &[Logged], logged: &[Logged], not_kept: u64, problems: &[String], exit_code: i32) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let minutes = counted(options.minutes as usize, "minute", "minutes");
    let players = if options.players == 2 { String::new() } else { format!(", {} players", options.players) };
    let _ = writeln!(s, "TA Reborn soak: {}, {minutes}{players}, seed {}, {:?}", options.map, options.seed, options.difficulty);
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
        let _ = writeln!(s, "{}", report.players.iter().map(|p| format!("P{} {} {}", p.player, p.side, played_by(p))).collect::<Vec<_>>().join(" vs "));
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
    if !computers.is_empty() {
        let _ = writeln!(s, "\nThe mods' computer players (in their sandboxes, as the game runs them):");
        for m in computers {
            s.push_str(&computer(m));
        }
    }
    match twice {
        Some(Twice { same: true, .. }) => {
            let _ = writeln!(s, "\nPlayed twice: the same battle both times, compared every second of battle (as multiplayer needs).");
        }
        Some(Twice { parted_by: Some(tick), .. }) => {
            let _ = writeln!(s, "\nPlayed twice: the battles parted by {}.", clock(*tick));
        }
        Some(_) => {
            let _ = writeln!(s, "\nPlayed twice: the second playing did not end as the first did.");
        }
        None => {}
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

/// Where a mod's computer player's thinks' time went (`--details`): the imports the game took
/// longest answering, each with its share of the thinks' time, its calls and its time a call; the
/// rest together; and what is left, the module's own.
fn where_the_time_went(m: &Measures) -> String {
    use std::fmt::Write as _;
    /// The imports listed by name; those past them summed up.
    const LISTED: usize = 12;
    let mut s = String::new();
    let total = m.think_seconds.max(f64::MIN_POSITIVE);
    let share = |seconds: f64| seconds * 100.0 / total;
    let _ = writeln!(s, "    Where its thinks' time went (the game answering its calls, by the contract's import):");
    for line in m.imports.iter().take(LISTED) {
        let each = if line.calls > 0 { line.seconds / line.calls as f64 } else { 0.0 };
        // (A call under a microsecond in nanoseconds: most of the queries are.)
        let each = if each < 1e-6 { format!("{:>6.0} ns", each * 1e9) } else { format!("{:>6.1} µs", each * 1e6) };
        let calls = if line.calls == 1 { "call " } else { "calls" };
        let _ = writeln!(s, "      {:>5.1}%  {:<32} {:>12} {calls}  {each} each", share(line.seconds), line.import, thousands(line.calls as i64));
    }
    let rest = &m.imports[m.imports.len().min(LISTED)..];
    if !rest.is_empty() {
        let (calls, seconds) = rest.iter().fold((0, 0.0), |(c, t), l| (c + l.calls, t + l.seconds));
        let _ = writeln!(s, "      {:>5.1}%  {:<32} {:>12} calls", share(seconds), counted(rest.len(), "more import", "more imports"), thousands(calls as i64));
    }
    let answered: f64 = m.imports.iter().map(|l| l.seconds).sum();
    let _ = writeln!(s, "      {:>5.1}%  its own (and the answers' passage into its memory)", share((m.think_seconds - answered).max(0.0)));
    s
}

/// Who played a player: a mod's computer player, by its `<mod id>/<id>`, else the game's own at
/// its level.
fn played_by(p: &PlayerReport) -> String {
    p.computer.clone().unwrap_or_else(|| format!("{:?}", p.difficulty))
}

/// A mod's computer player's part of the report.
fn computer(m: &Measures) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let options: Vec<String> = m.options.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let options = if options.is_empty() { String::new() } else { format!(", {}", options.join(",")) };
    let _ = writeln!(s, "  P{} {} ({}{options}):", m.player, m.computer, m.name);
    if !m.made_for.is_empty() {
        let turns = if m.together {
            "its turns on the half second's first tick, with the battle's other computer players made so, thought side by side"
        } else {
            "a turn of its own, as TA Reborn's own players take theirs (built with the kit of 1.2 or later, it would think with the others, side by side)"
        };
        let _ = writeln!(s, "    Made for contract {}: {turns}.", m.made_for);
    }
    let share = |used: f64, allowed: f64| if allowed > 0.0 { used * 100.0 / allowed } else { 0.0 };
    if m.thinks > 0 {
        let average = m.think_seconds * 1000.0 / m.thinks as f64;
        let _ = writeln!(s, "    {} thinks, {average:.1} ms each on average and {:.1} ms at most on this computer.", thousands(m.thinks as i64), m.longest_think * 1000.0);
        let fuel = share(m.most_fuel as f64, m.fuel_allowed as f64);
        let work = share(m.most_work as f64, m.work_allowed as f64);
        let memory = m.most_memory as f64 / (1 << 20) as f64;
        let _ = writeln!(
            s,
            "    Of a think's allowances, at most {fuel:.0}% of its fuel ({} of {}) and {work:.0}% of the game's work; {memory:.0} MiB of memory at most (of {}).",
            thousands(m.most_fuel as i64),
            thousands(m.fuel_allowed as i64),
            m.memory_allowed >> 20
        );
        if fuel > 50.0 || work > 50.0 || m.most_memory * 2 > m.memory_allowed {
            let _ = writeln!(s, "    Over half an allowance: a bigger battle (more units, a larger map, a longer one) may take it past, and stop it.");
        }
        if !m.imports.is_empty() {
            s.push_str(&where_the_time_went(m));
        }
    }
    if m.answers > 0 || !m.lines.is_empty() || m.not_heard > 0 {
        let mut said = Vec::new();
        if m.answers > 0 {
            said.push(format!("{} answers to its allies' signals", thousands(m.answers as i64)));
        }
        if !m.lines.is_empty() {
            said.push(format!("its lines {}", by_key(&m.lines)));
        }
        if m.not_heard > 0 {
            said.push(format!("{} things past its voice's allowance, which nobody heard", thousands(m.not_heard as i64)));
        }
        let _ = writeln!(s, "    Said {}.", said.join("; "));
    }
    if !m.unknown_lines.is_empty() {
        let _ = writeln!(s, "    Said lines its mod.toml does not give it, which nobody hears: {}.", by_key(&m.unknown_lines));
    }
    if let Some((tick, why)) = &m.stopped {
        let _ = writeln!(s, "    Stopped at {}: it {why}. The game's own computer player played on in its place.", clock(*tick));
    }
    s
}

/// Lines by key, with how many times each was said: "ready (1), wave (12)".
fn by_key(lines: &std::collections::BTreeMap<String, u64>) -> String {
    lines.iter().map(|(key, n)| format!("{key} ({})", thousands(*n as i64))).collect::<Vec<_>>().join(", ")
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
            format!("no side was beaten; P{leader} ({}) is ahead on points (what each owns at its cost, unfinished work by the share built, Commanders left out): {}.", side(*leader), worths.join(", "))
        }
        Outcome::Unknown => "not known: the battle did not end.".to_string(),
    }
}

/// A player's part of the report.
fn player(report: &Report, p: &PlayerReport, mod_units: &BTreeSet<String>, with_mods: bool) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let index = p.player as usize;
    let _ = writeln!(s, "\nP{} {} ({}){}:", p.player, p.side, played_by(p), match p.defeated_at { Some(m) => format!(", beaten by minute {}", m + 1), None => String::new() });
    // (The battle went on, as one set to does: by default it had ended there.)
    if let Some(m) = p.commander_lost_at.filter(|_| p.defeated_at != p.commander_lost_at) {
        let _ = writeln!(s, "  Lost its Commander in minute {}, which ends a battle by default (--commander plays by that rule).", m + 1);
    }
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
            let full = p.short_of_energy_metal_full.unwrap_or(0.0);
            let _ = writeln!(s, "  From minute 3, short of metal {:.0}% of the time, of energy {:.0}% (its store all but empty while its builders asked for more than came in); out of energy with its metal store full {:.0}%.", metal * 100.0, energy * 100.0, full * 100.0);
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
            short_of_energy_metal_full: None,
            computer: None,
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
        let options = Options { map: "Mossvale".into(), minutes: 12, sides: Vec::new(), difficulty: ta_ai::Difficulty::Normal, seed: 7, json: false, details: false, ai: None, against: None, players: 2, starts: Vec::new(), once: false, commander: false };
        let mut played = report(12, [1, 0]);
        played.players[0].built.insert("SPRINTER".into(), 4);
        played.players[0].offered = vec!["SPRINTER".into()];
        let mods = [ModLine { id: "starter".into(), name: "Starter".into(), version: "0.1".into() }];
        let units: BTreeSet<String> = ["SPRINTER".to_string(), "LOST".to_string()].into();
        let found = problems(&played, 0);
        let text = told(&options, &mods, &units, Some(&played), &[], None, None, &[], &[], 3, &found, PROBLEMS);
        for part in ["3 more lines logged, not kept: only the first 200 kinds of line are.", "Mods, in load order: Starter 0.1 (starter); 2 units of theirs.", "P0 (ARM) is ahead on points (what each owns at its cost, unfinished work by the share built, Commanders left out): P0 10, P1 5.", "The mods' units built: SPRINTER 4.", "no menu of ARM or CORE offers", ": LOST", "P1 (CORE) never finished a factory", "Exit code 2"] {
            assert!(text.contains(part), "{part:?} in:\n{text}");
        }
        // (Only the side whose menus offer them is told of the mods' units it built.)
        assert_eq!(text.matches("The mods' units built").count(), 1, "{text}");
        // A Commander that fell in a battle that went on is told of, and power out with the metal
        // running over; played by the Commander rule, that player is beaten, and that alone is said.
        assert!(!text.contains("Lost its Commander"), "{text}");
        (played.players[1].commander_lost_at, played.players[1].short_of_metal, played.players[1].short_of_energy, played.players[1].short_of_energy_metal_full) = (Some(8), Some(0.1), Some(0.25), Some(0.2));
        let text = told(&options, &mods, &units, Some(&played), &[], None, None, &[], &[], 0, &[], PLAYED);
        for part in ["Lost its Commander in minute 9, which ends a battle by default", "short of metal 10% of the time, of energy 25% ", "out of energy with its metal store full 20%."] {
            assert!(text.contains(part), "{part:?} in:\n{text}");
        }
        played.players[1].defeated_at = Some(8);
        let text = told(&options, &mods, &units, Some(&played), &[], None, None, &[], &[], 0, &[], PLAYED);
        assert!(text.contains(", beaten by minute 9:") && !text.contains("Lost its Commander"), "{text}");
        let crash = Crash { tick: Some(3600), doing: "thinking".into(), player: Some(1), message: "index out of bounds at crates/ta_ai/src/lib.rs:1".into() };
        let text = told(&options, &[], &BTreeSet::new(), None, &[], None, Some(&crash), &[], &[], 0, &[], CRASHED);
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

    /// A mod's computer player is asked for by its id, or its mod's id and its, with its options
    /// after a colon; `--against` is a level of the game's own, or one of them.
    #[test]
    fn a_mods_computer_player_is_asked_for_by_its_id_and_options() {
        let asked = |mod_id: Option<&str>, id: &str, options: &[(&str, &str)]| Asked { mod_id: mod_id.map(str::to_string), id: id.into(), options: options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        assert_eq!(Asked::parse("ta42").unwrap(), asked(None, "ta42", &[]));
        assert_eq!(Asked::parse("ta42ai/ta42:difficulty=hard, zones=on").unwrap(), asked(Some("ta42ai"), "ta42", &[("difficulty", "hard"), ("zones", "on")]));
        assert_eq!(Asked::parse("ta42:").unwrap(), asked(None, "ta42", &[]));
        // (A mod's id as the game reads it, in lower case; a computer player's as given.)
        assert_eq!(Asked::parse("TA42/TA42:Difficulty=Hard").unwrap(), asked(Some("ta42"), "TA42", &[("Difficulty", "Hard")]));
        for wrong in ["", ":difficulty=hard", "ta42:hard", "ta42ai/"] {
            assert!(Asked::parse(wrong).is_err(), "{wrong:?}");
        }
        assert_eq!(Against::parse("Hard").unwrap(), Against::Own(ta_ai::Difficulty::Hard));
        assert_eq!(Against::parse("ta42:difficulty=easy").unwrap(), Against::Mod(asked(None, "ta42", &[("difficulty", "easy")])));
    }

    /// A mod's computer player that stopped, and a battle that played otherwise the second time,
    /// are problems; the report tells its thinks and what they used of their allowances.
    #[test]
    fn a_mods_computer_player_is_told_and_its_troubles_are_problems() {
        let mut m = Measures {
            player: 0, computer: "ta42ai/ta42".into(), name: "TA42".into(), options: vec![("difficulty".into(), "hard".into())], made_for: "1.1.0".into(), together: false,
            thinks: 1440, think_seconds: 2.88, longest_think: 0.0352, fuel: 1440 * 100_000_000, most_fuel: 600_000_000, fuel_allowed: ta_ai_host::THINK_FUEL,
            most_work: 1_000_000, work_allowed: ta_ai_host::THINK_WORK, most_memory: 48 << 20, memory_allowed: ta_ai_host::MAX_MEMORY as u64, stopped: None,
            answers: 3, lines: [("ready".to_string(), 1), ("wave".to_string(), 1200)].into(), unknown_lines: Default::default(), not_heard: 4, imports: Vec::new(),
        };
        let same = Twice { same: true, parted_by: None };
        assert!(computer_problems(std::slice::from_ref(&m), Some(&same)).is_empty());
        let text = computer(&m);
        for part in [
            "P0 ta42ai/ta42 (TA42, difficulty=hard):",
            "Made for contract 1.1.0: a turn of its own, as TA Reborn's own players take theirs",
            "1,440 thinks, 2.0 ms each on average and 35.2 ms at most",
            "at most 60% of its fuel (600,000,000 of 1,000,000,000) and 2% of the game's work; 48 MiB of memory at most (of 512)",
            "Over half an allowance",
            "Said 3 answers to its allies' signals; its lines ready (1), wave (1,200); 4 things past its voice's allowance, which nobody heard.",
        ] {
            assert!(text.contains(part), "{part:?} in:\n{text}");
        }
        let made_now = computer(&Measures { made_for: ta_data::validation::computers::CONTRACT_VERSION.into(), together: true, ..m.clone() });
        assert!(made_now.contains("its turns on the half second's first tick, with the battle's other computer players made so"), "{made_now}");
        // (A line its mod.toml does not give it is a problem: a key mistyped.)
        m.unknown_lines.insert("wvae".into(), 2);
        let problems = computer_problems(std::slice::from_ref(&m), Some(&same));
        assert!(problems.len() == 1 && problems[0].ends_with("which nobody hears: wvae (2)"), "{problems:?}");
        m.unknown_lines.clear();
        m.stopped = Some((9360, "thought for too long".into()));
        let parted = Twice { same: false, parted_by: Some(3600) };
        let problems = computer_problems(std::slice::from_ref(&m), Some(&parted));
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("P0's computer player ta42ai/ta42 stopped at 5:12: it thought for too long"), "{problems:?}");
        assert!(problems[1].contains("by 2:00"), "{problems:?}");
        assert!(computer(&m).contains("Stopped at 5:12: it thought for too long. The game's own computer player played on in its place."));
    }

    /// With `--details`, a computer player's part tells where its thinks' time went: the imports
    /// the game took longest answering by name, the rest together, and its own time.
    #[test]
    fn where_a_computer_players_time_went_is_told_by_import() {
        let line = |import: &str, calls: u64, seconds: f64| ImportLine { import: import.into(), calls, seconds };
        let mut m = Measures { player: 0, computer: "x/y".into(), name: "Y".into(), thinks: 100, think_seconds: 2.0, ..Measures::default() };
        assert!(!computer(&m).contains("Where its thinks' time went"), "not without --details");
        m.imports = vec![line("battle.turn", 100, 0.5), line(ta_ai_host::SNAPSHOT, 100, 0.3), line("queries.component", 1_000_000, 0.2)];
        m.imports.extend((0..12).map(|i| line(&format!("queries.x{i:02}"), 10, 0.01)));
        let text = computer(&m);
        for part in [
            "Where its thinks' time went",
            " 25.0%  battle.turn",
            "100 calls  5000.0 µs each",
            " 15.0%  (the battle's snapshot)",
            "  10.0%  queries.component                   1,000,000 calls     200 ns each",
            "   1.5%  3 more imports",
            "  44.0%  its own",
        ] {
            assert!(text.contains(part), "{part:?} in:\n{text}");
        }
        // (In the JSON report only with them.)
        let json = serde_json::to_value(&m).unwrap();
        assert_eq!(json["imports"][0]["import"], "battle.turn");
        assert!(serde_json::to_value(Measures::default()).unwrap().get("imports").is_none());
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
