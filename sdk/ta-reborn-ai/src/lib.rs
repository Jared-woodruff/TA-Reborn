//! The kit for TA Reborn's computer players made as mods.
//!
//! A computer player is a WebAssembly module the game runs in a sandbox, in lockstep on every
//! computer in the battle: on its turn (every half second of the battle) it reads the battle as
//! its side sees it and gives its orders. This crate gives it the battle as the game's own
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

use bindings::ta_reborn::computer_player::{battle as host_battle, log as host_log, types as wit};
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

    /// Its orders on its turn, each for its own player.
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
        convert::to_api::take_turn(host_battle::turn(), &mut kept);
        let options = Options { pairs: setup.options };
        let player = {
            let battle = battle(&catalogue, &kept);
            T::new(setup.player, &options, &battle)?
        };
        KIT.with_borrow_mut(|kit| *kit = Some(Kit { catalogue, kept, player: Box::new(player) }));
        Ok(())
    }

    fn think() -> Vec<wit::Command> {
        KIT.with_borrow_mut(|kit| {
            let Some(kit) = kit.as_mut() else { return Vec::new() };
            convert::to_api::take_turn(host_battle::turn(), &mut kit.kept);
            let battle = battle(&kit.catalogue, &kit.kept);
            let out = kit.player.think(&battle);
            out.iter().map(convert::to_wit::command).collect()
        })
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
