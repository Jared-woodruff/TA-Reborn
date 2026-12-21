//! Computer players made as mods: WebAssembly components built against the contract in
//! `sdk/wit` (`ta-reborn:computer-player`), run in a sandbox, in lockstep with the battle as the
//! game's own computer players run.
//!
//! A module reads the battle as its side sees it, through the same window as the game's own
//! computer players (`ta_ai::native::Window`, `SimQueries`): the catalogue once, a turn on each of
//! its turns, and the questions it asks, answered by the simulation. Its commands come back as the
//! game's own computer players' do. Its turns are those of the contract it was made for
//! ([`ModuleAi::made_for`]): from 1.2 on, every module's on the half second's first tick, for the
//! game to think side by side (`ta_ai::Schedule::Together`); before, a turn of its own, the
//! players' turns spread over the half second as the game's own are (`SkirmishAi::turn`).
//!
//! Every computer in a battle runs every module and must decide the same, so nothing the module
//! does may depend on the computer: no clock, no files, no randomness but the battle's, floats
//! with NaNs made canonical and no relaxed SIMD, and every limit counted in work done rather than
//! time taken. A think is given fuel (WebAssembly instructions) and an allowance of the game's own
//! work (the queries it asks, counted in [`imports`]'s units), the module's memory is held to
//! [`MAX_MEMORY`] all told, its calls nest no deeper than an allowance counted the same on every
//! computer ([`stack`]), and its orders are checked: any of these broken, and on every computer at
//! the same tick, the module is stopped for good and the game's own computer player takes its
//! place ([`Computer`]).

pub mod files;
pub mod imports;
pub mod compiled;
pub mod stack;
mod voice;

pub use voice::PENDING_MAX;

use std::sync::{Arc, Mutex, OnceLock};

use ta_ai::native::to_sim;
use ta_ai::{Difficulty, Schedule, SkirmishAi};
use ta_ai_api as api;
use ta_sim::Sim;
use wasmtime::Store;
use wasmtime::component::{Component, HasSelf, Linker};

pub use files::AiFiles;
use imports::{Host, Stop, Trouble};
pub use imports::{ImportTime, SNAPSHOT};

/// The contract's types and the module's imports and exports, as wasmtime gives them.
pub mod bindings {
    wasmtime::component::bindgen!({
        path: "../../sdk/wit",
        world: "player",
        imports: { default: trappable },
    });
}

/// The conversions between the contract's types and the game's (`ta_ai_api`): the file the kit
/// compiles too (`sdk/ta-reborn-ai/src/convert.rs`), over wasmtime's types here.
pub mod convert {
    use crate::bindings::ta_reborn::computer_player::types as wit;
    use ta_ai_api as api;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../sdk/ta-reborn-ai/src/convert.rs"));
}

use bindings::ta_reborn::computer_player::types as wit;

/// The most memory a module may have, all its memories told.
pub const MAX_MEMORY: usize = 512 << 20;
/// The largest module the game runs, in bytes (as a mod's check says: `ComputerPlayer::MODULE_MAX`).
pub const MODULE_MAX: usize = 64 << 20;
/// The most memories, tables and table entries (all told) a module may have.
pub const MAX_MEMORIES: usize = 4;
pub const MAX_TABLES: usize = 16;
pub const MAX_TABLE_ENTRIES: usize = 1 << 20;

// The allowances. A think's are about four times what the starter kit's heaviest think took (the
// game's own computer player: 227,957,610 fuel and 9,789,839 work, four hard computer players
// half an hour into a battle on Red River; 45,837,789 and 6,300,781 on Metal Heck; its frames
// counted, `stack`); a start's, four times a think's (the starter kit's heaviest start took
// 10,748,244 fuel and 1,007,364 work). `tests/parity.rs`, `the_heaviest_thinks`, measures them
// again.

/// The fuel (WebAssembly instructions, about) a think may burn: a second or so compiled, several
/// interpreted.
pub const THINK_FUEL: u64 = 1_000_000_000;
/// The fuel a module's start may burn: its look at the map.
pub const INIT_FUEL: u64 = 4 * THINK_FUEL;
/// The game's own work a think may ask for ([`imports`]'s units: about a cell looked at).
pub const THINK_WORK: i64 = 40_000_000;
/// The game's own work a module's start may ask for.
pub const INIT_WORK: i64 = 4 * THINK_WORK;
/// The most commands a think may give.
pub const MAX_COMMANDS: usize = 4096;
/// The most units a think's commands may name, all told.
pub const MAX_COMMAND_UNITS: usize = 65_536;
/// The most a module may hand the game in one call, in bytes as the game holds it: a log line, or
/// a think's commands (wasmtime's hostcall fuel; its own default is 128 MiB). A think's commands at
/// their most take well under a megabyte.
pub const HOSTCALL_BYTES: usize = 16 << 20;

/// How a module is run: compiled to the computer's own code (Cranelift), or interpreted (Pulley,
/// slower, for computers Cranelift cannot compile for and to try a module as such a computer
/// would run it). The two decide the same, fuel for fuel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Cranelift,
    Pulley,
}

/// Why a module stopped (or never started).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The mods in play have it not, as the battle starts (the game's own reason: its mod turned
    /// off or not installed, or without it now).
    Missing,
    /// It is no component of the contract (or not one this computer can run).
    Load(String),
    /// Its start failed: refused (its own error), or stopped as a think is.
    Start(String),
    /// It ran past its fuel.
    OutOfFuel,
    /// It asked the game for more work than a think may.
    OverWork,
    /// It wanted more memory than a module may have.
    OverMemory,
    /// It nested its calls deeper than its stack allowance.
    TooDeep,
    /// It named a unit type, weapon type, feature or weapon slot the battle has not.
    NoSuch(String),
    /// It gave orders for another player, or more of them than a think may.
    BadOrders(String),
    /// It stopped itself (a panic) or broke the WebAssembly rules (a trap).
    Trap(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Missing => write!(f, "is not among the mods in play"),
            Failure::Load(e) => write!(f, "could not be loaded: {e}"),
            Failure::Start(e) => write!(f, "could not start: {e}"),
            Failure::OutOfFuel => write!(f, "thought for too long"),
            Failure::OverWork => write!(f, "asked the game for too much"),
            Failure::OverMemory => write!(f, "wanted too much memory"),
            Failure::TooDeep => write!(f, "nested its calls too deep"),
            Failure::NoSuch(e) => write!(f, "named {e}"),
            Failure::BadOrders(e) => write!(f, "gave orders it may not: {e}"),
            Failure::Trap(e) => write!(f, "stopped: {e}"),
        }
    }
}

/// How the modules are compiled and run on `backend`: the same on every computer.
pub(crate) fn config(backend: Backend) -> Result<wasmtime::Config, String> {
    let mut config = wasmtime::Config::new();
    config.consume_fuel(true);
    // (A NaN's bits are the one thing a float may leave to the processor.)
    config.cranelift_nan_canonicalization(true);
    config.wasm_relaxed_simd(false);
    config.wasm_memory64(false);
    config.wasm_component_model(true);
    // (The guest's own stack lives in its memory; this is the computer's, as WebAssembly
    // calls nest, beyond the allowance every computer counts the same: `stack`.)
    config.max_wasm_stack(stack::STACK_BYTES);
    if backend == Backend::Pulley {
        config.target(if cfg!(target_pointer_width = "64") { "pulley64" } else { "pulley32" }).map_err(|e| e.to_string())?;
    }
    Ok(config)
}

/// The most modules an engine keeps compiled in memory: those last loaded (a modder trying build
/// after build leaves the older ones behind).
pub const KEPT_IN_MEMORY: usize = 8;

/// The modules' engine: how they are compiled and run, and those compiled so far (by their bytes).
pub struct Engine {
    engine: wasmtime::Engine,
    linker: Linker<Host>,
    backend: Backend,
    compiled: Mutex<Vec<(Arc<[u8]>, Component)>>,
}

impl Engine {
    /// An engine for `backend`, set to decide the same on every computer.
    pub fn new(backend: Backend) -> Result<Engine, String> {
        let engine = wasmtime::Engine::new(&config(backend)?).map_err(|e| e.to_string())?;
        let mut linker = Linker::new(&engine);
        link(&mut linker).map_err(|e| e.to_string())?;
        Ok(Engine { engine, linker, backend, compiled: Mutex::new(Vec::new()) })
    }

    /// The engine the game runs modules with: Cranelift, or Pulley with `TA_AI_PULLEY=1`.
    pub fn shared() -> &'static Engine {
        static SHARED: OnceLock<Engine> = OnceLock::new();
        SHARED.get_or_init(|| {
            let backend = if std::env::var("TA_AI_PULLEY").is_ok_and(|v| v == "1") { Backend::Pulley } else { Backend::Cranelift };
            Engine::new(backend).or_else(|e| {
                log::warn!("computer players made as mods: {backend:?} unavailable ({e}), interpreting them");
                Engine::new(Backend::Pulley)
            })
            .expect("an engine for computer players made as mods")
        })
    }

    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// The component in `bytes`, its frames counted ([`stack`]) and compiled: once for the same
    /// bytes, kept in memory (the last [`KEPT_IN_MEMORY`]) and on disk ([`compiled::keep_in`]).
    pub fn load(&self, bytes: &[u8]) -> Result<Component, Failure> {
        if bytes.len() > MODULE_MAX {
            return Err(Failure::Load(format!("a module of {} MiB: the game runs modules of up to {} MiB", bytes.len().div_ceil(1 << 20), MODULE_MAX >> 20)));
        }
        let mut kept = self.compiled.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = kept.iter().position(|(b, _)| **b == *bytes) {
            // (Last used now.)
            let found = kept.remove(at);
            let component = found.1.clone();
            kept.push(found);
            return Ok(component);
        }
        // (A module as the compiler leaves it: version 1, where a component is a layer above.)
        if bytes.starts_with(b"\0asm") && bytes.get(4..8) == Some(&[1, 0, 0, 0]) {
            return Err(Failure::Load(
                "a WebAssembly module, not a component of the contract: make it one (`ta-tools ai build` builds a computer player's project and does)".into(),
            ));
        }
        let counted = stack::count_frames(bytes, stack::STACK_SLOTS)
            // (One that does not read as a component: wasmtime's words say why, as a rule.)
            .map_err(|e| Failure::Load(Component::new(&self.engine, bytes).err().map_or(e, |w| format!("{w:#}"))))?;
        let component = match compiled::find(&self.engine, &counted) {
            Some(component) => component,
            None => {
                let component = Component::new(&self.engine, &counted).map_err(|e| Failure::Load(format!("{e:#}")))?;
                compiled::keep(&self.engine, &counted, &component);
                component
            }
        };
        if kept.len() >= KEPT_IN_MEMORY {
            kept.remove(0);
        }
        kept.push((Arc::from(bytes), component.clone()));
        Ok(component)
    }
}

/// The first version of the contract whose modules think together ([`Schedule::Together`]).
pub const TOGETHER_SINCE: (u64, u64, u64) = (1, 2, 0);

/// The version of the contract `component` was made for: the latest its imports of the contract's
/// interfaces name (`ta-reborn:computer-player/battle@1.2.0`, as the kit it was built with named
/// them all), 1.0.0 if it imports none. (One made for a later version than the game's is not
/// offered: the mod check refuses it, `ta_data::validation::computers::runs`. The linker would give
/// its imports the game's own, as semantic versioning has it, and calls the game lacks would stop
/// it as it starts.)
fn made_for(engine: &wasmtime::Engine, component: &Component) -> (u64, u64, u64) {
    let version = |name: &str| {
        let (_, version) = name.strip_prefix("ta-reborn:computer-player/")?.split_once('@')?;
        let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
        let parsed = (parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(parsed)
    };
    component.component_type().imports(engine).filter_map(|(name, _)| version(name)).max().unwrap_or((1, 0, 0))
}

/// The contract's imports, answered by the module's side of the game ([`imports`]): each interface
/// as `bindgen!` links it but `allowances`, whose fuel the store alone knows (a function `bindgen!`
/// gives the store to needs wasmtime's asynchronous components). The fuel a module has burnt is
/// written to the store before each of its calls, the game's among them, so what it is told is
/// the same on every computer.
fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    use bindings::ta_reborn::computer_player as contract;
    contract::types::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::battle::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::queries::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::files::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::debug::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::voice::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    contract::log::add_to_linker::<Host, HasSelf<Host>>(linker, |h| h)?;
    linker.instance(&format!("ta-reborn:computer-player/allowances@{}", ta_ai_api::CONTRACT_VERSION))?.func_wrap("left", |mut store: wasmtime::StoreContextMut<'_, Host>, (): ()| {
        let started = store.data().timing();
        let fuel_left = store.get_fuel()?;
        let left = store.data_mut().allowance_left(fuel_left);
        if let Some(started) = started {
            store.data_mut().timed("allowances.left", started);
        }
        Ok((left?,))
    })?;
    Ok(())
}

/// A computer player made as a mod, in its sandbox.
pub struct ModuleAi {
    player: u8,
    /// The version of the contract it was made for, and so its turns.
    made_for: (u64, u64, u64),
    schedule: Schedule,
    state: State,
    failed: Option<Failure>,
    thinks: u64,
    /// The difficulty the game's own plays its seat at once it stops ([`stand_in_difficulty`]).
    stand_in: Difficulty,
}

/// A module running, or stopped: then its store is gone (its memory, its instances), and what the
/// game still asks of it (its last allowances, its marks, what it said) kept.
enum State {
    Running { store: Box<Store<Host>>, exports: bindings::Player },
    Stopped { host: Box<Host>, fuel_left: u64 },
}

impl ModuleAi {
    /// Starts the module in `bytes` as player `player`'s computer player, with its options and the
    /// battle's files under `ai/` it may read, for the battle as it stands (as
    /// `SkirmishAi::with_persona` starts the game's own).
    pub fn new(engine: &Engine, bytes: &[u8], player: u8, options: &[(String, String)], files: &Arc<AiFiles>, sim: &Sim) -> Result<ModuleAi, Failure> {
        let component = engine.load(bytes)?;
        let made_for = made_for(&engine.engine, &component);
        let schedule = if made_for >= TOGETHER_SINCE { Schedule::Together } else { Schedule::Staggered };
        // (The battle's files read now, before any module thinks: `files`.)
        files.read_all();
        let mut store = Store::new(&engine.engine, Host::new(player, files.clone()));
        store.limiter(|h| h);
        store.set_hostcall_fuel(HOSTCALL_BYTES);
        store.data_mut().begin(sim, INIT_WORK, INIT_FUEL, true);
        // Instantiating lays the module's data into its memory, a page at a time, and the pages
        // are the compiler's: 4 KiB here, 16 KiB on Apple's processors, 64 KiB for Pulley. The fuel
        // that takes differs from computer to computer, so it has an allowance of its own, and
        // `init` starts again from a full one: from there on every computer counts the same. None
        // of the module's code runs before (`stack::NO_START`), so none sees that fuel.
        store.set_fuel(INIT_FUEL).map_err(|e| Failure::Load(e.to_string()))?;
        let exports = match bindings::Player::instantiate(&mut store, &component, &engine.linker) {
            Ok(e) => e,
            Err(e) => {
                let trouble = store.data_mut().end();
                return Err(Failure::Load(failure(&e, trouble).to_string()));
            }
        };
        store.set_fuel(INIT_FUEL).map_err(|e| Failure::Load(e.to_string()))?;
        let setup = wit::Setup { player, options: options.to_vec() };
        let started = exports.call_init(&mut store, &setup);
        let trouble = store.data_mut().end();
        match started {
            Ok(Ok(())) => Ok(ModuleAi { player, made_for, schedule, state: State::Running { store: Box::new(store), exports }, failed: None, thinks: 0, stand_in: stand_in_difficulty(options) }),
            Ok(Err(refused)) => Err(Failure::Start(refused)),
            Err(e) => Err(Failure::Start(failure(&e, trouble).to_string())),
        }
    }

    pub fn player(&self) -> u8 {
        self.player
    }

    /// The version of the contract it was made for (`1.2.0`): the latest its imports of the
    /// contract's interfaces name, as the kit it was built with named them.
    pub fn made_for(&self) -> String {
        let (major, minor, patch) = self.made_for;
        format!("{major}.{minor}.{patch}")
    }

    /// Its turns, as the contract it was made for has them.
    pub fn schedule(&self) -> Schedule {
        self.schedule
    }

    /// Whether it thinks on the battle as `sim` has it: on its turn, while its player is in the
    /// battle and it runs (one stopped thinks no more).
    pub fn due(&self, sim: &Sim) -> bool {
        let defeated = sim.players.get(self.player as usize).is_none_or(|p| p.defeated);
        self.failed.is_none() && self.schedule.turn(self.player, sim.tick, sim.players.len(), defeated)
    }

    /// Why it stopped, if it has.
    pub fn failure(&self) -> Option<&Failure> {
        self.failed.as_ref()
    }

    /// Whether it still runs: once it has stopped, its store (its memory, its instances) is gone.
    pub fn running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// Its orders for this tick (none but on its turn); once it has failed, the failure.
    pub fn think(&mut self, sim: &Sim) -> Result<Vec<ta_sim::Command>, Failure> {
        if let Some(f) = &self.failed {
            return Err(f.clone());
        }
        if !self.due(sim) {
            return Ok(Vec::new());
        }
        let State::Running { store, exports } = &mut self.state else {
            return Err(Failure::Trap("stopped".into()));
        };
        self.thinks += 1;
        store.data_mut().begin(sim, THINK_WORK, THINK_FUEL, false);
        let thought = store.set_fuel(THINK_FUEL).and_then(|()| exports.call_think(&mut **store));
        let trouble = store.data_mut().end();
        let checked = match thought {
            Ok(commands) => self.check(commands, sim),
            Err(e) => Err(failure(&e, trouble)),
        };
        checked.inspect_err(|f| self.stop(f.clone()))
    }

    /// Stops it for `why`: its store let go (all the memory it held), what the game still asks
    /// of it kept.
    fn stop(&mut self, why: Failure) {
        self.failed = Some(why);
        let state = std::mem::replace(&mut self.state, State::Stopped { host: Box::new(Host::new(self.player, AiFiles::none())), fuel_left: 0 });
        self.state = match state {
            State::Running { store, exports } => {
                drop(exports);
                let fuel_left = store.get_fuel().unwrap_or(0);
                let mut host = store.into_data();
                host.let_go();
                State::Stopped { host: Box::new(host), fuel_left }
            }
            stopped => stopped,
        };
    }

    fn host(&self) -> &Host {
        match &self.state {
            State::Running { store, .. } => store.data(),
            State::Stopped { host, .. } => host,
        }
    }

    fn host_mut(&mut self) -> &mut Host {
        match &mut self.state {
            State::Running { store, .. } => store.data_mut(),
            State::Stopped { host, .. } => host,
        }
    }

    /// How many times it has been asked to think (on its turns).
    pub fn thinks(&self) -> u64 {
        self.thinks
    }

    /// The fuel the last call left.
    pub fn fuel_left(&self) -> u64 {
        match &self.state {
            State::Running { store, .. } => store.get_fuel().unwrap_or(0),
            State::Stopped { fuel_left, .. } => *fuel_left,
        }
    }

    /// The game's work the last call left of its allowance.
    pub fn work_left(&self) -> i64 {
        self.host().work_left()
    }

    /// The memory it holds, all its memories together, in bytes.
    pub fn memory(&self) -> usize {
        self.host().memory()
    }

    /// The last call's allowances (its think's, or its start's) and what it left of them.
    pub fn allowance(&self) -> ta_ai_api::Allowance {
        self.host().allowance(self.fuel_left())
    }

    /// Its marks on the battlefield for its maker, from its last think (or its start), at most
    /// [`ta_ai_api::MARKS_MAX`]: the contract's `debug`, shown with `TA_AI_DEBUG=1`.
    pub fn marks(&self) -> &[ta_ai_api::Mark] {
        self.host().marks()
    }

    /// Its answers to its allies' signals since the game last asked (the contract's `voice`).
    pub fn take_answers(&mut self) -> Vec<ta_ai_api::Answer> {
        self.host_mut().voice().take_answers()
    }

    /// Its lines since the game last asked, for the game to find among its mod's and word.
    pub fn take_lines(&mut self) -> Vec<ta_ai_api::Line> {
        self.host_mut().voice().take_lines()
    }

    /// How many things it said past the voice's allowance, all told: nobody heard them.
    pub fn not_heard(&mut self) -> u64 {
        self.host_mut().voice().not_heard()
    }

    /// Times its imports from now on (or no longer): each import's calls and the time the game
    /// takes answering them, and the battle's snapshots, for its maker (`ta-tools soak --ai
    /// --details`). It changes nothing the module is told; it costs a little time a call.
    pub fn time_imports(&mut self, on: bool) {
        self.host_mut().time_imports(on);
    }

    /// Its imports' times since [`ModuleAi::time_imports`], most time first (the battle's
    /// snapshots as [`SNAPSHOT`]); none while they are not timed.
    pub fn import_times(&self) -> Option<Vec<(&'static str, ImportTime)>> {
        let mut times: Vec<_> = self.host().import_times()?.iter().map(|(&name, &t)| (name, t)).collect();
        times.sort_by(|a, b| b.1.nanos.cmp(&a.1.nanos).then(a.0.cmp(b.0)));
        Some(times)
    }

    /// A think's commands, checked and made the simulation's.
    fn check(&self, commands: Vec<wit::Command>, sim: &Sim) -> Result<Vec<ta_sim::Command>, Failure> {
        if commands.len() > MAX_COMMANDS {
            return Err(Failure::BadOrders(format!("{} commands in a think (at most {MAX_COMMANDS})", commands.len())));
        }
        let mut named = 0usize;
        let mut out = Vec::with_capacity(commands.len());
        for c in commands {
            let c = convert::to_api::command(c);
            let (player, units) = command_player(&c);
            if player != self.player {
                return Err(Failure::BadOrders(format!("a command for player {player}")));
            }
            named += units;
            if named > MAX_COMMAND_UNITS {
                return Err(Failure::BadOrders(format!("more than {MAX_COMMAND_UNITS} units named in a think's commands")));
            }
            check_ids(&c, sim)?;
            out.push(to_sim(c));
        }
        Ok(out)
    }
}

/// Whose command it is, and how many units it names.
fn command_player(c: &api::Command) -> (u8, usize) {
    use api::Command as C;
    match c {
        C::Order { player, units, .. } | C::SetActive { player, units, .. } | C::SetStates { player, units, .. } | C::SelfDestruct { player, units } | C::SetToggle { player, units, .. } => (*player, units.len()),
        C::Produce { player, .. } | C::SetRally { player, .. } => (*player, 1),
        C::Share { player, .. } | C::Signal { player, .. } => (*player, 0),
    }
}

/// The unit types and features a command names, each one the battle has.
fn check_ids(c: &api::Command, sim: &Sim) -> Result<(), Failure> {
    let types = sim.types.types.len();
    let features = sim.features.len();
    let unit_type = |t: usize| if t < types { Ok(()) } else { Err(Failure::NoSuch(format!("unit type {t} in an order (the battle has {types})"))) };
    let feature = |f: usize| if f < features { Ok(()) } else { Err(Failure::NoSuch(format!("feature {f} in an order (the battle has {features})"))) };
    match c {
        api::Command::Produce { type_id, .. } => unit_type(*type_id),
        api::Command::Order { order, .. } => match order {
            api::Order::Build { type_id, .. } => unit_type(*type_id),
            api::Order::AttackType(t) | api::Order::Upgrade(t) => unit_type(*t),
            api::Order::Reclaim(f) | api::Order::Resurrect(f) => feature(*f),
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

/// What stopped a call: the host's own reason (a query past an allowance or naming what is not,
/// the memory), the fuel, the stack allowance, or the module's own trap.
fn failure(e: &wasmtime::Error, trouble: Option<Trouble>) -> Failure {
    if let Some(t) = trouble.or_else(|| e.downcast_ref::<Stop>().map(|s| s.0.clone())) {
        return match t {
            Trouble::OverWork => Failure::OverWork,
            Trouble::NoSuch(what) => Failure::NoSuch(what),
            Trouble::OverMemory => Failure::OverMemory,
        };
    }
    // (Past the allowance, a module stops in the function `stack` gives it for that.)
    let innermost = e.downcast_ref::<wasmtime::WasmBacktrace>().and_then(|b| b.frames().first()).and_then(|f| f.func_name());
    if innermost == Some(stack::TOO_DEEP) {
        return Failure::TooDeep;
    }
    match e.downcast_ref::<wasmtime::Trap>() {
        Some(wasmtime::Trap::OutOfFuel) => Failure::OutOfFuel,
        Some(trap) => Failure::Trap(trap.to_string()),
        // Only the cause: the backtrace above it names the module's own functions, which say
        // little to a player.
        None => Failure::Trap(e.root_cause().to_string()),
    }
}

/// The difficulty TA Reborn's own computer player plays a module's seat at, standing in for it once
/// it stops or when it cannot start: the seat's, where the module has an option `difficulty` chosen
/// `easy`, `normal` or `hard` (TA42 AI's and the starter kit's have it), else normal. The choices
/// are the battle's: the same on every computer of it.
pub fn stand_in_difficulty(options: &[(String, String)]) -> Difficulty {
    let chosen = options.iter().find(|(option, _)| option.eq_ignore_ascii_case("difficulty")).map(|(_, choice)| choice.to_ascii_lowercase());
    match chosen.as_deref() {
        Some("easy") => Difficulty::Easy,
        Some("hard") => Difficulty::Hard,
        _ => Difficulty::Normal,
    }
}

/// A battle's computer player: the game's own, or one made as a mod with the game's own standing
/// in once it has stopped.
pub enum Computer {
    BuiltIn(SkirmishAi),
    Module { ai: Box<ModuleAi>, stand_in: Option<SkirmishAi> },
}

impl Computer {
    /// The module in `bytes` as player `player`'s computer player (its options, the battle's
    /// files: [`ModuleAi::new`]); when it cannot start, the game's own in its place (at the seat's
    /// difficulty: [`stand_in_difficulty`]), and why.
    pub fn module(engine: &Engine, bytes: &[u8], player: u8, options: &[(String, String)], files: &Arc<AiFiles>, sim: &Sim) -> (Computer, Option<Failure>) {
        match ModuleAi::new(engine, bytes, player, options, files, sim) {
            Ok(ai) => (Computer::Module { ai: Box::new(ai), stand_in: None }, None),
            Err(f) => {
                let difficulty = stand_in_difficulty(options);
                log::warn!("player {player}'s computer player {f}: the game's own ({difficulty:?}) plays in its place");
                (Computer::BuiltIn(SkirmishAi::new(player, sim, difficulty)), Some(f))
            }
        }
    }

    /// Its orders for this tick (as the game's own computer players give theirs).
    pub fn think(&mut self, sim: &Sim) -> Vec<ta_sim::Command> {
        match self {
            Computer::BuiltIn(ai) => ai.think(sim),
            Computer::Module { stand_in: Some(ai), .. } => ai.think(sim),
            Computer::Module { ai, stand_in } => match ai.think(sim) {
                Ok(commands) => commands,
                Err(f) => {
                    // (The same tick on every computer: the stand-in starts from the battle as
                    // it is, and thinks from its next turn.)
                    log::warn!("player {}'s computer player {f} at tick {}: the game's own ({:?}) plays on in its place", ai.player(), sim.tick, ai.stand_in);
                    *stand_in = Some(SkirmishAi::new(ai.player(), sim, ai.stand_in));
                    Vec::new()
                }
            },
        }
    }

    /// Why the module stopped, when one did.
    pub fn failure(&self) -> Option<&Failure> {
        match self {
            Computer::BuiltIn(_) => None,
            Computer::Module { ai, .. } => ai.failure(),
        }
    }

    /// The player it plays.
    pub fn player(&self) -> u8 {
        match self {
            Computer::BuiltIn(ai) => ai.player,
            Computer::Module { ai, .. } => ai.player(),
        }
    }

    /// Whether it thinks on the battle as `sim` has it (its orders the next tick's): on its turn
    /// alone, as [`Computer::think`] does (a module's as the contract it was made for has them,
    /// [`ModuleAi::due`]; the game's own, standing in for one too, as `SkirmishAi::turn` spreads
    /// them); on others it gives none and nothing of it changes.
    pub fn due(&self, sim: &Sim) -> bool {
        match self {
            Computer::Module { ai, stand_in: None } => ai.due(sim),
            _ => {
                let player = self.player();
                let defeated = sim.players.get(player as usize).is_none_or(|p| p.defeated);
                SkirmishAi::turn(player, sim.tick, sim.players.len(), defeated)
            }
        }
    }

    /// The game's own computer player playing, its own or standing in for a module: what the
    /// game asks of the game's own alone (answers to allies' signals, warnings).
    pub fn built_in(&mut self) -> Option<&mut SkirmishAi> {
        match self {
            Computer::BuiltIn(ai) | Computer::Module { stand_in: Some(ai), .. } => Some(ai),
            Computer::Module { stand_in: None, .. } => None,
        }
    }

    /// A copy of the game's own computer player playing (a module cannot be copied: the game's
    /// copies of a battle, for its highlights and its benchmark, go on without one).
    pub fn copy(&self) -> Option<SkirmishAi> {
        match self {
            Computer::BuiltIn(ai) | Computer::Module { stand_in: Some(ai), .. } => Some(ai.clone()),
            Computer::Module { stand_in: None, .. } => None,
        }
    }

    /// What it answered its allies' signals since the game last asked: the game's own computer
    /// player's answers, a module's (the contract's `voice`), and those of the game's own standing
    /// in for it once it stopped.
    pub fn take_answers(&mut self) -> Vec<ta_ai::Answer> {
        match self {
            Computer::BuiltIn(ai) => ai.take_answers(),
            Computer::Module { ai, stand_in } => {
                let mut answers = ai.take_answers();
                answers.extend(stand_in.as_mut().map(SkirmishAi::take_answers).unwrap_or_default());
                answers
            }
        }
    }

    /// A module's lines since the game last asked (the game's own computer players have none).
    pub fn take_lines(&mut self) -> Vec<ta_ai_api::Line> {
        match self {
            Computer::Module { ai, .. } => ai.take_lines(),
            Computer::BuiltIn(_) => Vec::new(),
        }
    }

    /// The module playing, or that stopped (with the game's own standing in).
    pub fn module_ai(&self) -> Option<&ModuleAi> {
        match self {
            Computer::BuiltIn(_) => None,
            Computer::Module { ai, .. } => Some(ai),
        }
    }

    pub fn module_ai_mut(&mut self) -> Option<&mut ModuleAi> {
        match self {
            Computer::BuiltIn(_) => None,
            Computer::Module { ai, .. } => Some(ai),
        }
    }

    /// A module's marks on the battlefield for its maker, from its last think (none from the
    /// game's own computer player, nor from a module that stopped).
    pub fn marks(&self) -> &[ta_ai_api::Mark] {
        match self {
            Computer::Module { ai, stand_in: None } => ai.marks(),
            _ => &[],
        }
    }
}

#[cfg(test)]
mod limits {
    use super::*;

    /// The game runs no module larger than a mod's check lets through, and says why.
    #[test]
    fn a_module_past_the_limit_is_not_loaded() {
        assert_eq!(MODULE_MAX as u64, ta_vfs::mods::ComputerPlayer::MODULE_MAX, "a mod's check's limit");
        let engine = Engine::new(Backend::Pulley).unwrap();
        let mut bytes = vec![0u8; MODULE_MAX + 1];
        bytes[..8].copy_from_slice(b"\0asm\x0d\0\x01\0");
        let Err(Failure::Load(why)) = engine.load(&bytes) else { panic!("loaded") };
        assert!(why.contains("64 MiB"), "{why}");
    }
}
