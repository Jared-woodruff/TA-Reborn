//! The kit for TA Reborn's computer players made as mods.
//!
//! A computer player is a WebAssembly module the game runs in a sandbox, in lockstep on every
//! computer in the battle: on its turn (every half second of the battle, on the half second's
//! first tick, with the battle's other computer players made as mods) it reads the battle as its
//! side sees it and gives its orders. This crate gives it the battle as the game's own
//! computer players read it, [`Battle`] (the catalogue of unit and weapon types, the turn's units
//! and players, and [`Queries`] answered by the game), and takes its [`Command`]s back.
//!
//! ```ignore
//! use ta_reborn_ai::{Battle, Command, ComputerPlayer, Options};
//!
//! struct Mine { player: u8 }
//!
//! impl ComputerPlayer for Mine {
//!     fn new(player: u8, _options: &Options, _battle: &Battle) -> Result<Self, String> {
//!         Ok(Mine { player })
//!     }
//!
//!     fn think(&mut self, battle: &Battle) -> Vec<Command> {
//!         Vec::new()
//!     }
//! }
//!
//! ta_reborn_ai::export_computer_player!(Mine);
//! ```
//!
//! `ta-tools ai new` makes a project of one, and `ta-tools ai build` builds it: with `cargo build
//! --release --target wasm32-unknown-unknown` as a `cdylib`, then the module made a component of
//! the contract (`sdk/wit`) with the `wit-component` crate
//! (`ComponentEncoder::default().module(&wasm)?.validate(true).encode()`), as the game runs
//! components. Nothing outside the battle reaches a module (no clock, no files, no randomness but
//! the battle's seed): every computer must decide the same. Its log lines ([`log`]'s macros, and a panic's message)
//! go to the game's log. A module that panics, runs past its allowance of work or memory, or
//! gives an order for another player is stopped, and the game's own computer player takes over.

pub use log;
pub use ta_ai_api::*;

use std::cell::RefCell;
use std::marker::PhantomData;

#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        path: "../wit",
        world: "player",
        pub_export_macro: true,
        export_macro_name: "export_player",
        default_bindings_module: "ta_reborn_ai::bindings",
    });
}

mod convert {
    use crate::bindings::ta_reborn::computer_player::types as wit;
    use ta_ai_api as api;
    include!("convert.rs");
}

mod queries;

use bindings::ta_reborn::computer_player::{allowances as host_allowances, battle as host_battle, debug as host_debug, log as host_log, types as wit, voice as host_voice};
use convert::to_api::Kept;

/// The options chosen for a computer player (its mod's `[[computer_player.option]]`s), by id.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pairs: Vec<(String, String)>,
}

impl Options {
    /// The choice for option `id`, if one was made.
    pub fn get(&self, id: &str) -> Option<&str> {
        self.pairs.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str())
    }

    /// Every option chosen: its id and its choice.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// A computer player.
pub trait ComputerPlayer: Sized + 'static {
    /// Starts the computer player of `player`, with the options chosen for it, before its first
    /// turn. An error leaves the battle to the game's own computer player.
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String>;

    /// Its orders on its turn, each for its own player. The game calls it on its turns alone
    /// (every half second, on the half second's first tick: contract 1.2), and it thinks each
    /// time: the battle's other computer players made as mods think on the same tick, side by side.
    fn think(&mut self, battle: &Battle) -> Vec<Command>;
}

/// A computer player, whatever its type.
trait Thinks {
    fn think(&mut self, battle: &Battle) -> Vec<Command>;
}

impl<T: ComputerPlayer> Thinks for T {
    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        ComputerPlayer::think(self, battle)
    }
}

/// What the module keeps of the battle from turn to turn.
struct Kit {
    catalogue: Catalogue,
    kept: Kept,
    player: Box<dyn Thinks>,
}

thread_local! {
    static KIT: RefCell<Option<Kit>> = const { RefCell::new(None) };
    /// The marks of the call under way ([`mark`]), handed to the game as it ends.
    static MARKS: RefCell<Vec<wit::Mark>> = const { RefCell::new(Vec::new()) };
}

/// Takes the battle as it stands into what is kept from the last call: the turn, the kills of its
/// own units and their hits since (contract 1.1).
fn take_turn(kept: &mut Kept) {
    convert::to_api::take_turn(host_battle::turn(), kept);
    convert::to_api::take_veterans(host_battle::veterans(), kept);
    kept.snapshot.hits.clear();
    kept.snapshot.hits.extend(host_battle::hits().into_iter().map(convert::to_api::hit));
    queries::new_call(kept.snapshot.map.width, kept.snapshot.map.height);
}

/// The battle as last taken.
fn battle<'a>(catalogue: &'a Catalogue, kept: &'a Kept) -> Battle<'a> {
    let lists = Lists { features: &kept.features, start_spots: &kept.start_spots, priority_targets: &kept.priority_targets };
    Battle::new(catalogue, &kept.snapshot, lists, &queries::HostQueries)
}

/// The glue between a [`ComputerPlayer`] and the game (what [`export_computer_player!`] exports).
#[doc(hidden)]
pub struct Glue<T>(PhantomData<T>);

impl<T: ComputerPlayer> bindings::Guest for Glue<T> {
    fn init(setup: wit::Setup) -> Result<(), String> {
        start_logging();
        let catalogue = convert::to_api::catalogue(host_battle::catalogue());
        let mut kept = Kept::default();
        take_turn(&mut kept);
        let options = Options { pairs: setup.options };
        let player = {
            let battle = battle(&catalogue, &kept);
            T::new(setup.player, &options, &battle)
        };
        hand_marks_over();
        let player = player?;
        KIT.with_borrow_mut(|kit| *kit = Some(Kit { catalogue, kept, player: Box::new(player) }));
        Ok(())
    }

    fn think() -> Vec<wit::Command> {
        let out = KIT.with_borrow_mut(|kit| {
            let Some(kit) = kit.as_mut() else { return Vec::new() };
            take_turn(&mut kit.kept);
            let battle = battle(&kit.catalogue, &kit.kept);
            let out = kit.player.think(&battle);
            out.iter().map(convert::to_wit::command).collect()
        });
        hand_marks_over();
        out
    }
}

/// The call's marks, handed to the game at once (a call for them all), if it drew any.
fn hand_marks_over() {
    let marks = MARKS.with_borrow_mut(std::mem::take);
    if !marks.is_empty() {
        host_debug::draw(&marks);
    }
}

/// Exports a [`ComputerPlayer`] as the module's computer player (once, in the module's crate).
#[macro_export]
macro_rules! export_computer_player {
    ($player:ty) => {
        #[doc(hidden)]
        type __TaRebornAiComputerPlayer = $crate::Glue<$player>;
        $crate::bindings::export_player!(__TaRebornAiComputerPlayer with_types_in $crate::bindings);
    };
}

// ---- The allowances ---------------------------------------------------------------------

/// What is left of the allowances of the call under way (the think, or the start): the fuel it
/// may still burn and the game's work it may still ask for. Past either, the game stops the module
/// and its own computer player takes over; with what is left in hand, a computer player may put a
/// search off to its next think, or look less far. The same on every computer at the same point
/// of the call (fuel is counted alike by every engine). Also [`Battle::allowance`], for code that
/// runs in the game's own computer players too (none there: they run without allowances).
pub fn allowance() -> Allowance {
    let a = host_allowances::left();
    Allowance { fuel: a.fuel, fuel_left: a.fuel_left, work: a.work, work_left: a.work_left }
}

// ---- The marks ---------------------------------------------------------------------------

/// A mark on the battlefield for you, the computer player's maker: a dot, a line, a circle or
/// words ([`Mark`]), drawn over the battlefield and the minimap when the game runs with
/// `TA_AI_DEBUG=1`, with the others of the think (or the start) until the next think. They change
/// nothing in the battle. The think's marks are handed to the game as it ends, charged as a call,
/// and a unit for every mark and every 16 bytes of words; past [`MARKS_MAX`] a think, they are left
/// out. Also [`Battle::mark`], for code that runs in the game's own computer players too (no marks
/// there).
pub fn mark(mark: Mark) {
    MARKS.with_borrow_mut(|marks| {
        if marks.len() < MARKS_MAX {
            marks.push(convert::to_wit::mark(&mark.kept()));
        }
    });
}

// ---- The voice ---------------------------------------------------------------------------

/// Answers an ally's signal (`answer` names the ally) as the game's own computer players do:
/// the game words it in that ally's language ("Sending units to defend there."). Heard by that
/// ally, and by anyone watching the battle. Also [`Battle::answer`], for code that runs in the game's
/// own computer players too (whose answers the game takes from them itself).
///
/// A think (or the start) says at most [`voice::SAID_A_CALL`] things, answers and lines together,
/// and a computer player [`voice::SAID_A_MINUTE`] in a minute of battle: the rest are not heard
/// (the game logs how many). Each is charged as a call.
pub fn answer(answer: Answer) {
    let (to, answer) = convert::to_wit::answer(&answer);
    host_voice::answer_ally(to, answer);
}

/// Says the line your mod's `mod.toml` gives `key` among the computer player's lines:
///
/// ```toml
/// [[computer_player]]
/// id = "mine"
/// # ...
/// [computer_player.lines]
/// wave = "Wave {count} on its way to {target}."
/// ```
///
/// to `to` ([`Audience`]: an ally, its allies or everyone), in each player's language (your mod's
/// `lang/` translate it, as they do its other words), its blanks filled by `blanks`:
/// `say(Audience::Allies, "wave", &[("count", Blank::Number(12)), ("target", Blank::Player(2))])`.
/// A key the computer player has not, one that is not 1 to [`voice::KEY_MAX`] letters (a to z,
/// either case), digits, hyphens and underscores, more than [`voice::BLANKS_MAX`] blanks, or a
/// blank's name that is not 1 to [`voice::BLANK_NAME_MAX`] of them: not heard. A unit type or a
/// player the battle has not stops the module, as an order naming one does. Within the voice's
/// allowance, as [`answer`]; charged as a call, and a unit of work for every 16 bytes of the key and
/// the blanks' names. Also [`Battle::say`], for code that runs in the game's own computer players
/// too (no lines there).
pub fn say(to: Audience, key: &str, blanks: &[(&str, Blank)]) {
    let blanks: Vec<(String, wit::Blank)> = blanks.iter().map(|(name, blank)| (name.to_string(), convert::to_wit::blank(blank))).collect();
    host_voice::say(convert::to_wit::audience(&to), key, &blanks);
}

// ---- The files ---------------------------------------------------------------------------

/// The files under `ai/` of the battle's content, read whole: the game's install, TA Reborn's own
/// files and the mods turned on, as the game reads every file (of one several have, the last mod's
/// in their order): TA's computer players' profiles (`ai/<profile>.txt`, the one the map names:
/// [`MapKeys::ai_profile_file`]), your mod's own tables. The same on every computer of a battle.
/// Charged against the call's allowance of the game's work: a call, and a unit for every 16 bytes.
/// Also [`Battle::ai_files`] and [`Battle::read_ai_file`], for code that runs in the game's own
/// computer players too (no files there).
pub mod files {
    use crate::bindings::ta_reborn::computer_player::files as host;
    pub use ta_ai_api::FileError;

    /// Every file under `ai/`, by path (`ai/default.txt`: in lower case, `/` between folders), in
    /// order.
    pub fn paths() -> Vec<String> {
        host::paths()
    }

    /// A file, whole: `path` as [`paths`] gives it (its case ignored, a `\` taken for `/`).
    pub fn read(path: &str) -> Result<Vec<u8>, FileError> {
        host::read(path).map_err(|e| match e {
            host::ReadError::Missing => FileError::Missing,
            host::ReadError::Outside => FileError::Outside,
            host::ReadError::TooLarge => FileError::TooLarge,
            host::ReadError::TooMuch => FileError::TooMuch,
        })
    }
}

// ---- The log ----------------------------------------------------------------------------

/// [`log`]'s lines to the game's log (from `Info` up, unless the module sets
/// `log::set_max_level` otherwise), and a panic's message.
struct GameLog;

impl log::Log for GameLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let level = match record.level() {
                log::Level::Error => host_log::Level::Error,
                log::Level::Warn => host_log::Level::Warn,
                log::Level::Info => host_log::Level::Info,
                log::Level::Debug => host_log::Level::Debug,
                log::Level::Trace => host_log::Level::Trace,
            };
            host_log::log(level, &record.args().to_string());
        }
    }

    fn flush(&self) {}
}

static GAME_LOG: GameLog = GameLog;

fn start_logging() {
    if log::set_logger(&GAME_LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| {
        let what = info.payload_as_str().unwrap_or("(no message)");
        let said = match info.location() {
            Some(at) => format!("panicked at {}:{}: {what}", at.file(), at.line()),
            None => format!("panicked: {what}"),
        };
        host_log::log(host_log::Level::Error, &said)
    }));
}
