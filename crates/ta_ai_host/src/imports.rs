//! What a module may ask of the game (the contract's imports): its turn, the questions the game's
//! own computer players ask, and its log, each answered as the game's own computer players' are,
//! through the same window ([`Window`], [`SimQueries`]).
//!
//! Each call is charged against the call's allowance of the game's own work (the think's, the
//! start's), in units of about a map cell looked at: [`CALL`] a call, more for what the answer
//! takes (the cells a search may look at, before it looks, ring by ring each ring's edge alone;
//! the way's blockers, what their searches look at as they look, stopped where the allowance
//! ends; the answer's length). Past the allowance, the call stops the module
//! ([`Trouble::OverWork`]); so does an id past the battle's lists ([`Trouble::NoSuch`]). Places
//! and cells far off the map are taken nearer ([`MAX_CELL`]): no answer about the map changes, and
//! no sum overflows.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Instant;

use ta_ai::native::{SimQueries, Window};
use ta_ai_api::{self as api, Fx, FxVec3, Queries, UnitId};
use ta_sim::Sim;

use crate::bindings::ta_reborn::computer_player::{allowances, battle, debug, files, log as wlog, queries, types as wit, voice};
use crate::convert::{to_api, to_wit};
use crate::files::{AiFiles, Unread, under_ai};
use crate::stack::MAX_INSTANCES;
use crate::{MAX_MEMORIES, MAX_MEMORY, MAX_TABLE_ENTRIES, MAX_TABLES};

/// A call's own cost.
pub const CALL: u64 = 16;
/// Cells are taken at most this far off (either way): a map is at most a few hundred cells across.
pub const MAX_CELL: i32 = 1 << 13;
/// Places likewise, in the simulation's fixed point (`MAX_CELL` cells of 16 pixels).
const MAX_PLACE: i64 = (MAX_CELL as i64 * 16) << 16;
/// A footprint is taken at most this many cells across.
const MAX_FOOTPRINT: u32 = MAX_CELL as u32;
/// What a turn's unit costs to send (its record and its orders: [`ORDER`] each).
const UNIT: u64 = 64;
const ORDER: u64 = 8;
/// The most log lines and bytes kept from a call (the rest counted).
const LOG_LINES: usize = 64;
const LOG_BYTES: usize = 16 << 10;
/// The longest log line kept whole.
const LOG_LINE: usize = 1024;

/// An import's calls and the time the game took answering them, all told (or the battle's
/// snapshots, taken before each call: what its turn is made of), while a module's imports are
/// timed ([`crate::ModuleAi::time_imports`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportTime {
    pub calls: u64,
    pub nanos: u64,
}

/// What the battle's snapshots are timed as, beside the imports.
pub const SNAPSHOT: &str = "(the battle's snapshot)";

/// An import's answer, worked out in `$body` (which may `return` it, or end it with `?`), and its
/// time added to the import's `$name` while its module's imports are timed. (Timing is for the
/// module's maker alone: it changes nothing the module is told.)
macro_rules! timed {
    ($host:ident, $name:literal, $body:block) => {{
        let started = $host.timing();
        #[allow(clippy::redundant_closure_call)]
        let answer = (|| -> wasmtime::Result<_> { $body })();
        if let Some(started) = started {
            $host.timed($name, started);
        }
        answer
    }};
}

/// Why the game stopped a module's call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Past the call's allowance of the game's work.
    OverWork,
    /// An id past the battle's lists.
    NoSuch(String),
    /// More memory, or more table entries, than a module may have, all told.
    OverMemory,
}

/// The error a call stopped by the game ends with.
#[derive(Debug)]
pub struct Stop(pub Trouble);

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Trouble::OverWork => write!(f, "past the allowance of the game's work"),
            Trouble::NoSuch(what) => write!(f, "named {what}"),
            Trouble::OverMemory => write!(f, "past the memory a module may have"),
        }
    }
}

impl std::error::Error for Stop {}

/// The battle, while a call lasts.
struct SimRef(*const Sim);

// SAFETY: the pointer is set for a call by `Host::begin` from a borrow that outlives the call, and
// cleared by `Host::end`; the module runs on the thread that called it.
unsafe impl Send for SimRef {}
unsafe impl Sync for SimRef {}

/// The module's side of the game: what it was told, what it may still ask.
pub struct Host {
    sim: SimRef,
    player: u8,
    window: Window,
    /// The features as the module was last told them (by `turn`).
    sent: Vec<api::Feature>,
    /// The battle's files under `ai/`, and what it has read of them.
    files: std::sync::Arc<AiFiles>,
    reading: crate::files::Reading,
    /// The marks of the last think (or the start), for `TA_AI_DEBUG=1`.
    marks: Vec<api::Mark>,
    /// What it said, until the game takes it; and the lines of the call under way its voice
    /// cannot say (a key or a blank's name of other characters, or too long; too many blanks).
    voice: crate::voice::Voice,
    unfit: usize,
    work: i64,
    /// The call's allowances, as it began: fuel, and the game's work.
    allowance: (u64, i64),
    /// Whether the call is the module's start (`init`): the one read only a start may make,
    /// `enemy-centre`, answers then alone.
    starting: bool,
    trouble: Option<Trouble>,
    log: Vec<(wlog::Level, String)>,
    log_bytes: usize,
    log_dropped: usize,
    /// The module's memories and tables, all told: bytes, and entries ([`ResourceLimiter`]).
    memory: usize,
    table_entries: usize,
    /// Its imports' times, by import, while they are timed ([`crate::ModuleAi::time_imports`]).
    times: Option<Box<BTreeMap<&'static str, ImportTime>>>,
}

impl Host {
    pub(crate) fn new(player: u8, files: std::sync::Arc<AiFiles>) -> Host {
        Host { sim: SimRef(std::ptr::null()), player, window: Window::default(), sent: Vec::new(), files, reading: Default::default(), marks: Vec::new(), voice: Default::default(), unfit: 0, work: 0, allowance: (0, 0), starting: false, trouble: None, log: Vec::new(), log_bytes: 0, log_dropped: 0, memory: 0, table_entries: 0, times: None }
    }

    /// Before a call: the battle as it stands, taken as the module's side sees it, and the call's
    /// allowances: of the game's work, and of fuel (the store's, set by the caller).
    pub(crate) fn begin(&mut self, sim: &Sim, work: i64, fuel: u64, starting: bool) {
        self.sim = SimRef(sim);
        let started = self.times.is_some().then(Instant::now);
        self.window.take(sim, Some(self.player));
        if let Some(started) = started {
            self.timed(SNAPSHOT, started);
        }
        self.work = work;
        self.allowance = (fuel, work);
        self.starting = starting;
        self.trouble = None;
        self.marks.clear();
        self.voice.begin();
        self.unfit = 0;
    }

    /// Times its imports from now on, or no longer.
    pub(crate) fn time_imports(&mut self, on: bool) {
        match (on, self.times.is_some()) {
            (true, false) => self.times = Some(Box::default()),
            (false, true) => self.times = None,
            _ => {}
        }
    }

    /// Its imports' times so far, while they are timed.
    pub(crate) fn import_times(&self) -> Option<&BTreeMap<&'static str, ImportTime>> {
        self.times.as_deref()
    }

    /// When a call starts, while its imports are timed.
    pub(crate) fn timing(&self) -> Option<Instant> {
        self.times.is_some().then(Instant::now)
    }

    /// A call of `name`'s, `started` then, answered.
    pub(crate) fn timed(&mut self, name: &'static str, started: Instant) {
        let nanos = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        if let Some(times) = self.times.as_mut() {
            let t = times.entry(name).or_default();
            t.calls += 1;
            t.nanos = t.nanos.saturating_add(nanos);
        }
    }

    /// Once its module has stopped: what it was told of the battle let go (what the game asks of a
    /// stopped module, its figures, marks and words, is kept).
    pub(crate) fn let_go(&mut self) {
        self.window = Window::default();
        self.sent = Vec::new();
        self.reading = Default::default();
    }

    /// The marks of the last think (or the start).
    pub(crate) fn marks(&self) -> &[api::Mark] {
        &self.marks
    }

    /// What it said.
    pub(crate) fn voice(&mut self) -> &mut crate::voice::Voice {
        &mut self.voice
    }

    /// The call's allowances and what is left of them (`fuel_left`, the store's), charged as a
    /// call (`allowances.left`, linked by hand: `crate::link`).
    pub(crate) fn allowance_left(&mut self, fuel_left: u64) -> wasmtime::Result<allowances::Allowance> {
        self.charge(CALL)?;
        let a = self.allowance(fuel_left);
        Ok(allowances::Allowance { fuel: a.fuel, fuel_left: a.fuel_left, work: a.work, work_left: a.work_left })
    }

    /// The last call's allowances and what it left of them (`fuel_left`, the store's).
    pub(crate) fn allowance(&self, fuel_left: u64) -> api::Allowance {
        let (fuel, work) = self.allowance;
        api::Allowance { fuel, fuel_left, work: work.max(0) as u64, work_left: self.work.max(0) as u64 }
    }

    /// After a call: the battle let go, the log written, and why the game stopped the call, if it
    /// did.
    pub(crate) fn end(&mut self) -> Option<Trouble> {
        self.sim = SimRef(std::ptr::null());
        for (level, line) in self.log.drain(..) {
            let level = match level {
                wlog::Level::Error => log::Level::Error,
                wlog::Level::Warn => log::Level::Warn,
                wlog::Level::Info => log::Level::Info,
                wlog::Level::Debug => log::Level::Debug,
                wlog::Level::Trace => log::Level::Trace,
            };
            log::log!(target: "ta_ai_module", level, "player {}: {line}", self.player);
        }
        if self.log_dropped > 0 {
            log::info!(target: "ta_ai_module", "player {}: ({} more lines)", self.player, self.log_dropped);
        }
        if self.voice.not_heard_now() > 0 {
            log::info!(target: "ta_ai_module", "player {}: {} things it said were past the voice's allowance ({} a think, {} a minute): nobody heard them", self.player, self.voice.not_heard_now(), api::voice::SAID_A_CALL, api::voice::SAID_A_MINUTE);
        }
        if self.unfit > 0 {
            log::info!(target: "ta_ai_module", "player {}: {} lines it said its voice cannot say (keys of 1 to {} letters, digits, hyphens and underscores, up to {} blanks, their names of 1 to {}): nobody heard them", self.player, self.unfit, api::voice::KEY_MAX, api::voice::BLANKS_MAX, api::voice::BLANK_NAME_MAX);
        }
        self.log_bytes = 0;
        self.log_dropped = 0;
        self.trouble.take()
    }

    pub(crate) fn work_left(&self) -> i64 {
        self.work
    }

    /// The memory its memories hold all told, in bytes.
    pub(crate) fn memory(&self) -> usize {
        self.memory
    }

    /// The battle the call is about.
    fn sim<'a>(&self) -> &'a Sim {
        assert!(!self.sim.0.is_null(), "a module called the game outside its turn");
        // SAFETY: set by `begin` from a borrow that outlives the call (see `SimRef`).
        unsafe { &*self.sim.0 }
    }

    fn queries<'a>(&self) -> SimQueries<'a> {
        SimQueries { sim: self.sim(), eyes: Some(self.player) }
    }

    fn stop(&mut self, trouble: Trouble) -> wasmtime::Error {
        self.trouble = Some(trouble.clone());
        wasmtime::Error::new(Stop(trouble))
    }

    /// Takes `units` of the game's work from the allowance, or stops the call.
    fn charge(&mut self, units: u64) -> wasmtime::Result<()> {
        self.work = self.work.saturating_sub(i64::try_from(units).unwrap_or(i64::MAX));
        if self.work < 0 {
            return Err(self.stop(Trouble::OverWork));
        }
        Ok(())
    }

    fn unit_type(&mut self, id: u32) -> wasmtime::Result<usize> {
        let n = self.sim().types.types.len();
        if (id as usize) < n { Ok(id as usize) } else { Err(self.stop(Trouble::NoSuch(format!("unit type {id} (the battle has {n})")))) }
    }

    fn weapon_type(&mut self, id: u32) -> wasmtime::Result<usize> {
        let n = self.sim().weapon_types.types.len();
        if (id as usize) < n { Ok(id as usize) } else { Err(self.stop(Trouble::NoSuch(format!("weapon type {id} (the battle has {n})")))) }
    }

    fn feature_def(&mut self, id: u32) -> wasmtime::Result<usize> {
        let n = self.sim().data.features.len();
        if (id as usize) < n { Ok(id as usize) } else { Err(self.stop(Trouble::NoSuch(format!("feature definition {id} (the battle has {n})")))) }
    }

    fn player(&mut self, player: u8) -> wasmtime::Result<u8> {
        let n = self.sim().players.len();
        if (player as usize) < n { Ok(player) } else { Err(self.stop(Trouble::NoSuch(format!("player {player} (the battle has {n})")))) }
    }

    fn weapon_slot(&mut self, slot: u32) -> wasmtime::Result<usize> {
        if (slot as usize) < api::MAX_WEAPONS { Ok(slot as usize) } else { Err(self.stop(Trouble::NoSuch(format!("weapon slot {slot} (a unit has {})", api::MAX_WEAPONS)))) }
    }

    /// The farthest a search from `c` need look to cover the whole map (ring by ring).
    fn reach(&self, c: (i32, i32)) -> i32 {
        let w = &self.sim().world;
        let (w, h) = (w.width as i32, w.height as i32);
        c.0.abs().max((c.0 - (w - 1)).abs()).max(c.1.abs()).max((c.1 - (h - 1)).abs())
    }

    /// A ring search's radius from `c`, no further than the whole map, and charged: every cell it
    /// may look at (the simulation's searches look at each ring's edge alone, `(2r + 1)²` cells
    /// all told).
    fn search(&mut self, c: (i32, i32), radius: i32) -> wasmtime::Result<i32> {
        if radius < 0 {
            self.charge(CALL)?;
            return Ok(radius);
        }
        let r = radius.min(self.reach(c));
        let side = 2 * r as u64 + 1;
        self.charge(CALL + side * side)?;
        Ok(r)
    }

    /// A unit type's footprint area.
    fn type_area(&self, type_id: usize) -> u64 {
        let fp = self.sim().types.get(type_id).footprint;
        (fp.0 as u64 + 1) * (fp.1 as u64 + 1)
    }
}

/// What a module may hold, all told, whatever it holds it in: [`MAX_MEMORY`] of memory, however many
/// memories it has, and [`MAX_TABLE_ENTRIES`] in its tables. A memory or table is counted as the
/// module declares and grows it (never by the computer's pages), so the same growth is refused on
/// every computer, and it stops the module ([`Trouble::OverMemory`]): no module is left to carry
/// on with less than it asked for. A growth failing otherwise (past its own declared most) stops
/// it too.
impl wasmtime::ResourceLimiter for Host {
    fn memory_growing(&mut self, current: usize, desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        let total = self.memory.saturating_sub(current).saturating_add(desired);
        if total > MAX_MEMORY {
            return Err(self.stop(Trouble::OverMemory));
        }
        self.memory = total;
        Ok(true)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error)
    }

    fn table_growing(&mut self, current: usize, desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        let total = self.table_entries.saturating_sub(current).saturating_add(desired);
        if total > MAX_TABLE_ENTRIES {
            return Err(self.stop(Trouble::OverMemory));
        }
        self.table_entries = total;
        Ok(true)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error)
    }

    fn instances(&self) -> usize {
        MAX_INSTANCES
    }

    fn memories(&self) -> usize {
        MAX_MEMORIES
    }

    fn tables(&self) -> usize {
        MAX_TABLES
    }
}

fn cell(c: (i32, i32)) -> (i32, i32) {
    (c.0.clamp(-MAX_CELL, MAX_CELL), c.1.clamp(-MAX_CELL, MAX_CELL))
}

fn coord(v: i64) -> Fx {
    Fx(v.clamp(-MAX_PLACE, MAX_PLACE))
}

fn place(v: wit::Vec3) -> FxVec3 {
    FxVec3::new(coord(v.x), coord(v.y), coord(v.z))
}

fn footprint(fp: (u32, u32)) -> (u32, u32) {
    (fp.0.min(MAX_FOOTPRINT), fp.1.min(MAX_FOOTPRINT))
}

fn area(fp: (u32, u32)) -> u64 {
    (fp.0 as u64 + 1) * (fp.1 as u64 + 1)
}

fn spec(s: wit::MoveSpec) -> api::MoveSpec {
    let mut s = to_api::move_spec(s);
    s.footprint = footprint(s.footprint);
    s
}

fn unit(id: wit::UnitId) -> UnitId {
    to_api::unit_id(id)
}

impl wit::Host for Host {}

impl battle::Host for Host {
    fn catalogue(&mut self) -> wasmtime::Result<wit::Catalogue> {
        timed!(self, "battle.catalogue", {
            let c = self.window.catalogue().clone();
            let keys: usize = c.map_keys.header.iter().chain(&c.map_keys.schema).map(|(k, v)| k.len() + v.len()).sum();
            self.charge(CALL + 256 * c.types.types.len() as u64 + 64 * c.weapon_types.types.len() as u64 + 32 * c.data.features.len() as u64 + keys as u64)?;
            Ok(to_wit::catalogue(&c))
        })
    }

    fn turn(&mut self) -> wasmtime::Result<wit::Turn> {
        timed!(self, "battle.turn", {
            let sim = self.sim();
            let cost = {
                let s = self.window.snapshot();
                let orders: u64 = s.units.iter().flatten().map(|u| u.orders.len() as u64).sum();
                let lists = (s.players.len() + s.contacts.len() + s.signals.len() + s.launches.len() + sim.start_spots.len() + sim.priority_targets().len()) as u64;
                CALL + UNIT * s.units.len() as u64 + ORDER * orders + 16 * lists + sim.features.len() as u64 / 4
            };
            self.charge(cost)?;
            // The features changed since the module was last told (all of them, the first time).
            let mut changed = Vec::new();
            for (i, f) in sim.features.iter().enumerate() {
                match self.sent.get_mut(i) {
                    Some(was) if was == f => {}
                    Some(was) => {
                        *was = f.clone();
                        changed.push((i as u32, to_wit::feature(f)));
                    }
                    None => {
                        self.sent.push(f.clone());
                        changed.push((i as u32, to_wit::feature(f)));
                    }
                }
            }
            self.sent.truncate(sim.features.len());
            self.charge(32 * changed.len() as u64)?;
            Ok(to_wit::turn(self.window.snapshot(), &sim.start_spots, sim.priority_targets(), sim.features.len(), changed))
        })
    }

    fn veterans(&mut self) -> wasmtime::Result<Vec<wit::Veteran>> {
        timed!(self, "battle.veterans", {
            // (Every slot of the snapshot looked through, charged before it looks: the snapshot
            // has the kills of the module's own units alone.)
            self.charge(CALL + self.window.snapshot().units.len() as u64)?;
            let veterans: Vec<wit::Veteran> = self.window.snapshot().units.iter().flatten().filter_map(to_wit::veteran).collect();
            self.charge(4 * veterans.len() as u64)?;
            Ok(veterans)
        })
    }

    fn hits(&mut self) -> wasmtime::Result<Vec<wit::Hit>> {
        timed!(self, "battle.hits", {
            let hits: Vec<wit::Hit> = self.window.snapshot().hits.iter().map(to_wit::hit).collect();
            self.charge(CALL + 4 * hits.len() as u64)?;
            Ok(hits)
        })
    }
}

impl files::Host for Host {
    fn paths(&mut self) -> wasmtime::Result<Vec<String>> {
        timed!(self, "files.paths", {
            let bytes: usize = self.files.paths().map(str::len).sum();
            self.charge(CALL + bytes.div_ceil(16) as u64)?;
            Ok(self.files.paths().map(str::to_owned).collect())
        })
    }

    fn read(&mut self, path: String) -> wasmtime::Result<Result<Vec<u8>, files::ReadError>> {
        timed!(self, "files.read", {
            self.charge(CALL + path.len().div_ceil(16) as u64)?;
            let Some(path) = under_ai(&path) else { return Ok(Err(files::ReadError::Outside)) };
            match self.reading.read(&self.files, &path) {
                Ok(bytes) => {
                    self.charge(bytes.len().div_ceil(16) as u64)?;
                    Ok(Ok(bytes.to_vec()))
                }
                Err(Unread::Missing) => Ok(Err(files::ReadError::Missing)),
                Err(Unread::TooLarge) => Ok(Err(files::ReadError::TooLarge)),
                Err(Unread::TooMuch) => Ok(Err(files::ReadError::TooMuch)),
            }
        })
    }
}

impl debug::Host for Host {
    fn draw(&mut self, marks: Vec<wit::Mark>) -> wasmtime::Result<()> {
        timed!(self, "debug.draw", {
            let words: usize = marks.iter().map(|m| if let wit::MarkShape::Label((_, words)) = &m.shape { words.len() } else { 0 }).sum();
            self.charge(CALL + marks.len() as u64 + words.div_ceil(16) as u64)?;
            let room = api::MARKS_MAX.saturating_sub(self.marks.len());
            self.marks.extend(marks.into_iter().take(room).map(|m| to_api::mark(m).kept()));
            Ok(())
        })
    }
}

impl voice::Host for Host {
    fn answer_ally(&mut self, to: u8, answer: wit::Answer) -> wasmtime::Result<()> {
        timed!(self, "voice.answer-ally", {
            self.charge(CALL)?;
            self.player(to)?;
            let tick = self.sim().tick;
            self.voice.answer(tick, to_api::answer(to, answer));
            Ok(())
        })
    }

    fn say(&mut self, to: wit::Audience, line: String, blanks: Vec<(String, wit::Blank)>) -> wasmtime::Result<()> {
        timed!(self, "voice.say", {
            let words = line.len() + blanks.iter().map(|(name, _)| name.len()).sum::<usize>();
            self.charge(CALL + words.div_ceil(16) as u64)?;
            if let wit::Audience::Ally(p) = to {
                self.player(p)?;
            }
            for (_, blank) in &blanks {
                match *blank {
                    wit::Blank::UnitType(t) => drop(self.unit_type(t)?),
                    wit::Blank::Player(p) => drop(self.player(p)?),
                    wit::Blank::Number(_) => {}
                }
            }
            let fits = api::voice::is_key(&line, api::voice::KEY_MAX)
                && blanks.len() <= api::voice::BLANKS_MAX
                && blanks.iter().all(|(name, _)| api::voice::is_key(name, api::voice::BLANK_NAME_MAX));
            if !fits {
                self.unfit += 1;
                return Ok(());
            }
            let tick = self.sim().tick;
            self.voice.say(tick, to_api::line(to, line, blanks));
            Ok(())
        })
    }
}

impl wlog::Host for Host {
    fn log(&mut self, level: wlog::Level, message: String) -> wasmtime::Result<()> {
        timed!(self, "log.log", {
            self.charge(CALL + message.len() as u64)?;
            if self.log.len() < LOG_LINES && self.log_bytes + message.len().min(LOG_LINE) <= LOG_BYTES {
                let mut line = message;
                if line.len() > LOG_LINE {
                    let mut end = LOG_LINE;
                    while !line.is_char_boundary(end) {
                        end -= 1;
                    }
                    line.truncate(end);
                    line.push('…');
                }
                self.log_bytes += line.len();
                self.log.push((level, line));
            } else {
                self.log_dropped += 1;
            }
            Ok(())
        })
    }
}

impl queries::Host for Host {
    fn component(&mut self, s: wit::MoveSpec, anchor: (i32, i32)) -> wasmtime::Result<u32> {
        timed!(self, "queries.component", {
            self.charge(CALL)?;
            Ok(self.queries().component(&spec(s), cell(anchor)))
        })
    }

    fn component_row(&mut self, s: wit::MoveSpec, row: i32) -> wasmtime::Result<Option<Vec<u32>>> {
        timed!(self, "queries.component-row", {
            let world = &self.sim().world;
            self.charge(CALL + u64::from(world.width))?;
            Ok(world.component_row(&spec(s), row).map(<[u32]>::to_vec))
        })
    }

    fn passable(&mut self, s: wit::MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> wasmtime::Result<bool> {
        timed!(self, "queries.passable", {
            let s = spec(s);
            self.charge(CALL + area(s.footprint))?;
            Ok(self.queries().passable(&s, cell(anchor), ignore))
        })
    }

    fn region_within(&mut self, s: wit::MoveSpec, region: u32, anchor: (i32, i32), slack: i32) -> wasmtime::Result<bool> {
        timed!(self, "queries.region-within", {
            let anchor = cell(anchor);
            let slack = self.search(anchor, slack)?;
            Ok(self.queries().region_within(&spec(s), region, anchor, slack))
        })
    }

    fn nearest_in_component(&mut self, s: wit::MoveSpec, region: u32, goal: (i32, i32), max_radius: i32) -> wasmtime::Result<Option<(i32, i32)>> {
        timed!(self, "queries.nearest-in-component", {
            let goal = cell(goal);
            let r = self.search(goal, max_radius)?;
            Ok(self.queries().nearest_in_component(&spec(s), region, goal, r))
        })
    }

    fn occupant(&mut self, cx: i32, cz: i32) -> wasmtime::Result<wit::Occupant> {
        timed!(self, "queries.occupant", {
            self.charge(CALL)?;
            let (cx, cz) = cell((cx, cz));
            Ok(to_wit::occupant(self.queries().occupant(cx, cz)))
        })
    }

    fn building_at(&mut self, cx: i32, cz: i32) -> wasmtime::Result<Option<u32>> {
        timed!(self, "queries.building-at", {
            self.charge(CALL)?;
            let (cx, cz) = cell((cx, cz));
            Ok(self.queries().building_at(cx, cz))
        })
    }

    fn metal_under(&mut self, origin: (i32, i32), fp: (u32, u32)) -> wasmtime::Result<i64> {
        timed!(self, "queries.metal-under", {
            let fp = footprint(fp);
            self.charge(CALL + area(fp))?;
            Ok(self.queries().metal_under(cell(origin), fp))
        })
    }

    fn ore_under(&mut self, origin: (i32, i32), fp: (u32, u32)) -> wasmtime::Result<bool> {
        timed!(self, "queries.ore-under", {
            let fp = footprint(fp);
            self.charge(CALL + area(fp))?;
            Ok(self.queries().ore_under(cell(origin), fp))
        })
    }

    fn height_at(&mut self, x: i64, z: i64) -> wasmtime::Result<i64> {
        timed!(self, "queries.height-at", {
            self.charge(CALL)?;
            Ok(self.queries().height_at(coord(x), coord(z)).0)
        })
    }

    fn depth_at(&mut self, x: i64, z: i64) -> wasmtime::Result<i64> {
        timed!(self, "queries.depth-at", {
            self.charge(CALL)?;
            Ok(self.queries().depth_at(coord(x), coord(z)).0)
        })
    }

    fn anchor_to_pos(&mut self, anchor: (i32, i32), fp: (u32, u32)) -> wasmtime::Result<wit::Vec3> {
        timed!(self, "queries.anchor-to-pos", {
            let fp = footprint(fp);
            self.charge(CALL + area(fp))?;
            Ok(to_wit::vec3(self.queries().anchor_to_pos(cell(anchor), fp)))
        })
    }

    fn way_blockers(&mut self, s: wit::MoveSpec, from: wit::Vec3, to: wit::Vec3) -> wasmtime::Result<Vec<u32>> {
        timed!(self, "queries.way-blockers", {
            self.charge(CALL)?;
            // (Its searches count what they look at as they look, and stop where the allowance ends:
            // the answer `SimQueries` gives, as the simulation gives it.)
            let Some((found, used)) = self.sim().way_blockers_within(&spec(s), place(from), place(to), self.work.max(0) as u64) else {
                return Err(self.stop(Trouble::OverWork));
            };
            self.charge(used.saturating_add(found.len() as u64))?;
            Ok(to_wit::ids(&found))
        })
    }

    fn is_enemy(&mut self, a: u8, b: u8) -> wasmtime::Result<bool> {
        timed!(self, "queries.is-enemy", {
            self.charge(CALL)?;
            Ok(self.queries().is_enemy(a, b))
        })
    }

    fn allied(&mut self, a: u8, b: u8) -> wasmtime::Result<bool> {
        timed!(self, "queries.allied", {
            self.charge(CALL)?;
            Ok(self.queries().allied(a, b))
        })
    }

    fn vision_slot(&mut self, player: u8) -> wasmtime::Result<u8> {
        timed!(self, "queries.vision-slot", {
            self.charge(CALL)?;
            Ok(self.queries().vision_slot(player))
        })
    }

    fn flags_at(&mut self, slot: u8, pos: wit::Vec3) -> wasmtime::Result<u8> {
        timed!(self, "queries.flags-at", {
            self.charge(CALL)?;
            Ok(self.queries().flags_at(slot, place(pos)))
        })
    }

    fn seen_by(&mut self, u: wit::UnitId, player: u8) -> wasmtime::Result<wit::Seen> {
        timed!(self, "queries.seen-by", {
            self.charge(CALL)?;
            Ok(to_wit::seen(self.queries().seen_by(unit(u), player)))
        })
    }

    fn in_sight(&mut self, player: u8, pos: wit::Vec3) -> wasmtime::Result<bool> {
        timed!(self, "queries.in-sight", {
            self.charge(CALL)?;
            Ok(self.queries().in_sight(player, place(pos)))
        })
    }

    fn explored(&mut self, player: u8, pos: wit::Vec3) -> wasmtime::Result<bool> {
        timed!(self, "queries.explored", {
            self.charge(CALL)?;
            Ok(self.queries().explored(player, place(pos)))
        })
    }

    fn enemy_centre(&mut self, player: u8, buildings: bool) -> wasmtime::Result<Option<wit::Vec3>> {
        timed!(self, "queries.enemy-centre", {
            // (A read past the fog of war, for where a mission without start spots puts the
            // enemy: at the start alone. On a think it knows nothing.)
            if !self.starting {
                self.charge(CALL)?;
                return Ok(None);
            }
            self.charge(CALL + self.sim().unit_slots().len() as u64)?;
            Ok(self.queries().enemy_centre(player, buildings).map(to_wit::vec3))
        })
    }

    fn is_allowed(&mut self, type_id: u32) -> wasmtime::Result<bool> {
        timed!(self, "queries.is-allowed", {
            self.charge(CALL)?;
            let t = self.unit_type(type_id)?;
            Ok(self.queries().is_allowed(t))
        })
    }

    fn ai_ignores(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.ai-ignores", {
            self.charge(CALL)?;
            Ok(self.queries().ai_ignores(unit(u)))
        })
    }

    fn runs_mission_script(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.runs-mission-script", {
            self.charge(CALL)?;
            Ok(self.queries().runs_mission_script(unit(u)))
        })
    }

    fn is_priority_target(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.is-priority-target", {
            self.charge(CALL)?;
            Ok(self.queries().is_priority_target(unit(u)))
        })
    }

    fn build_priority(&mut self, player: u8) -> wasmtime::Result<Vec<u32>> {
        timed!(self, "queries.build-priority", {
            let found = self.queries().build_priority(player);
            self.charge(CALL + found.len() as u64)?;
            Ok(to_wit::ids(&found))
        })
    }

    fn categories(&mut self, list: String) -> wasmtime::Result<wit::CategorySet> {
        timed!(self, "queries.categories", {
            self.charge(CALL + list.len() as u64)?;
            Ok(to_wit::category_set(self.queries().categories(&list)))
        })
    }

    fn can_place(&mut self, type_id: u32, pos: wit::Vec3) -> wasmtime::Result<bool> {
        timed!(self, "queries.can-place", {
            let t = self.unit_type(type_id)?;
            self.charge(CALL + self.type_area(t))?;
            Ok(self.queries().can_place(t, place(pos)))
        })
    }

    fn snap_to_grid(&mut self, type_id: u32, pos: wit::Vec3) -> wasmtime::Result<wit::Vec3> {
        timed!(self, "queries.snap-to-grid", {
            let t = self.unit_type(type_id)?;
            self.charge(CALL)?;
            Ok(to_wit::vec3(self.queries().snap_to_grid(t, place(pos))))
        })
    }

    fn placement_error_without(&mut self, type_id: u32, pos: wit::Vec3, gone: wit::UnitId) -> wasmtime::Result<Option<wit::PlacementError>> {
        timed!(self, "queries.placement-error-without", {
            let t = self.unit_type(type_id)?;
            self.charge(CALL + self.type_area(t))?;
            Ok(self.queries().placement_error_without(t, place(pos), unit(gone)).map(to_wit::placement_error))
        })
    }

    fn reclaim_value(&mut self, def: u32) -> wasmtime::Result<(i64, i64)> {
        timed!(self, "queries.reclaim-value", {
            self.charge(CALL)?;
            let d = self.feature_def(def)?;
            let (metal, energy) = self.queries().reclaim_value(d);
            Ok((metal.0, energy.0))
        })
    }

    fn next_upgrade(&mut self, u: wit::UnitId) -> wasmtime::Result<Option<u32>> {
        timed!(self, "queries.next-upgrade", {
            self.charge(CALL + 64)?;
            Ok(self.queries().next_upgrade(unit(u)).map(|t| t as u32))
        })
    }

    fn self_work_progress(&mut self, u: wit::UnitId) -> wasmtime::Result<Option<(wit::SelfJob, i64)>> {
        timed!(self, "queries.self-work-progress", {
            self.charge(CALL)?;
            Ok(self.queries().self_work_progress(unit(u)).map(|(job, done)| (to_wit::self_job(job), done.0)))
        })
    }

    fn room_to_become(&mut self, u: wit::UnitId, to: u32) -> wasmtime::Result<bool> {
        timed!(self, "queries.room-to-become", {
            let t = self.unit_type(to)?;
            self.charge(CALL + self.type_area(t))?;
            Ok(self.queries().room_to_become(unit(u), t))
        })
    }

    fn enhancement_fit(&mut self, u: wit::UnitId, index: u16) -> wasmtime::Result<wit::EnhancementFit> {
        timed!(self, "queries.enhancement-fit", {
            self.charge(CALL)?;
            Ok(to_wit::enhancement_fit(self.queries().enhancement_fit(unit(u), index)))
        })
    }

    fn adjacency_bonus(&mut self, giver: u32, receiver: wit::UnitId) -> wasmtime::Result<(Vec<i64>, u8)> {
        timed!(self, "queries.adjacency-bonus", {
            let g = self.unit_type(giver)?;
            self.charge(CALL + 4 * self.type_area(g))?;
            let (change, bits) = self.queries().adjacency_bonus(g, unit(receiver));
            Ok((to_wit::fxs(&change), bits))
        })
    }

    fn can_toggle(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.can-toggle", {
            self.charge(CALL)?;
            Ok(self.queries().can_toggle(unit(u)))
        })
    }

    fn unit_flows(&mut self, u: wit::UnitId) -> wasmtime::Result<wit::UnitFlows> {
        timed!(self, "queries.unit-flows", {
            self.charge(CALL)?;
            Ok(to_wit::unit_flows(self.queries().unit_flows(unit(u))))
        })
    }

    fn stands_still(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.stands-still", {
            self.charge(CALL)?;
            Ok(self.queries().stands_still(unit(u)))
        })
    }

    fn being_taken_apart(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.being-taken-apart", {
            self.charge(CALL)?;
            Ok(self.queries().being_taken_apart(unit(u)))
        })
    }

    fn submerged(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.submerged", {
            self.charge(CALL)?;
            Ok(self.queries().submerged(unit(u)))
        })
    }

    fn submerged_at(&mut self, type_id: u32, pos: wit::Vec3) -> wasmtime::Result<bool> {
        timed!(self, "queries.submerged-at", {
            let t = self.unit_type(type_id)?;
            self.charge(CALL)?;
            Ok(self.queries().submerged_at(t, place(pos)))
        })
    }

    fn in_water(&mut self, u: wit::UnitId) -> wasmtime::Result<bool> {
        timed!(self, "queries.in-water", {
            self.charge(CALL)?;
            Ok(self.queries().in_water(unit(u)))
        })
    }

    fn in_water_at(&mut self, type_id: u32, pos: wit::Vec3) -> wasmtime::Result<bool> {
        timed!(self, "queries.in-water-at", {
            let t = self.unit_type(type_id)?;
            self.charge(CALL)?;
            Ok(self.queries().in_water_at(t, place(pos)))
        })
    }

    fn clear_shot(&mut self, u: wit::UnitId, target: wit::Target) -> wasmtime::Result<bool> {
        timed!(self, "queries.clear-shot", {
            let u = unit(u);
            // (A place taken as every question takes one: no further off than a map reaches.)
            let target = match target {
                wit::Target::Ground(p) => api::Target::Ground(place(p)),
                other => to_api::target(other),
            };
            // (Charged the ground it looks at, before it looks: nothing past the call where the answer
            // is false at once, as for a unit its side does not see.)
            let queries = self.queries();
            self.charge(CALL.saturating_add(queries.clear_shot_work(u, target)))?;
            Ok(queries.clear_shot(u, target))
        })
    }

    fn keeps_to_own_targets(&mut self, type_id: u32, slot: u32, weapon: u32, target_type: u32, owner: u8) -> wasmtime::Result<bool> {
        timed!(self, "queries.keeps-to-own-targets", {
            self.charge(CALL)?;
            let (t, s, w, target) = (self.unit_type(type_id)?, self.weapon_slot(slot)?, self.weapon_type(weapon)?, self.unit_type(target_type)?);
            Ok(self.queries().keeps_to_own_targets(t, s, w, target, owner))
        })
    }
}

#[cfg(test)]
mod tests {
    use wasmtime::ResourceLimiter;

    use super::*;

    #[test]
    fn memory_and_tables_are_held_all_told() {
        let mut host = Host::new(0, AiFiles::none());
        // A memory, then another: the two together past the most a module may have.
        assert!(host.memory_growing(0, 300 << 20, None).unwrap());
        assert!(host.memory_growing(0, 300 << 20, None).is_err());
        assert_eq!(host.trouble.take(), Some(Trouble::OverMemory));
        // The first grown within it, then past it.
        assert!(host.memory_growing(300 << 20, MAX_MEMORY, None).unwrap());
        assert!(host.memory_growing(MAX_MEMORY, MAX_MEMORY + (64 << 10), None).is_err());
        assert_eq!(host.trouble.take(), Some(Trouble::OverMemory));
        // Tables likewise.
        assert!(host.table_growing(0, MAX_TABLE_ENTRIES / 2, None).unwrap());
        assert!(host.table_growing(0, MAX_TABLE_ENTRIES / 2, None).unwrap());
        assert!(host.table_growing(0, 1, None).is_err());
        assert_eq!(host.trouble.take(), Some(Trouble::OverMemory));
    }
}
