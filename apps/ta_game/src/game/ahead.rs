//! The battle's computer players, and their turns thought ahead while the frame draws.
//!
//! A computer player's turn reads the battle as the tick before it left it: the battle at tick
//! `t` decides whose turn it is (`SkirmishAi::turn`), and the orders given are tick `t + 1`'s. So
//! once a frame's ticks are done, the turns of the next tick are thought on a thread of their own
//! ([`Computers::think_ahead`]), while the frame draws and the next one gathers the players'
//! orders, and their orders wait for their tick ([`Computers::think`]).
//!
//! Nothing may change the battle meanwhile, nor reach the computer players: whatever would takes
//! them back first, waiting for them if they are still thinking ([`Computers::wait`];
//! `Game::sim_mut` for the battle, which they share as an `Arc`). They decide what they would
//! have decided on the tick itself, from the same battle and the same state of their own, so a
//! battle plays the same either way: as it is played, its replay, a saved game played again from
//! its start, and every computer of a multiplayer battle alike, whether its frames came early or
//! late. (What changes the battle between its ticks outside the players' orders, a staged scene's
//! events or a demo's, reaches them on their next turn.) `TA_THINK_AHEAD=0` thinks every turn on
//! its tick, as before, to compare.

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, OnceLock, mpsc};

use ta_ai::SkirmishAi;
use ta_ai_host::Computer;
use ta_sim::{Command, Sim};

/// Orders by player.
type Orders = Vec<(u8, Vec<Command>)>;

/// The computer players: in their places, or thinking ahead.
pub(crate) struct Computers {
    here: Vec<Computer>,
    /// Thinking ahead: the battle's tick they read, and where they come back with their orders.
    ahead: Option<Ahead>,
    /// Their orders thought ahead, waiting for their tick: the battle's tick they read, and each
    /// one's orders.
    thought: Option<(u64, Orders)>,
}

struct Ahead {
    read: u64,
    back: mpsc::Receiver<std::thread::Result<(Vec<Computer>, Orders)>>,
}

/// The stack of a thread the computer players think on: twice the game's own main thread's on
/// Windows (`build.rs`), as the host's tests give them (a debug build's calls nest deep). A
/// module's calls nest in it up to `ta_ai_host::stack::STACK_BYTES`. (Address space: memory is
/// taken as it is used.)
const STACK: usize = 32 << 20;

/// The threads the computer players think on (none when the system gives none: they think on
/// their ticks).
fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let built = rayon::ThreadPoolBuilder::new().num_threads(1).stack_size(STACK).thread_name(|_| "computer players".into()).build();
        built.map_err(|e| log::warn!("no thread for the computer players to think ahead on ({e}): they think on their ticks")).ok()
    })
    .as_ref()
}

impl Computers {
    pub(crate) fn new(here: Vec<Computer>) -> Computers {
        Computers { here, ahead: None, thought: None }
    }

    /// The computer players, back in their places (waiting for those thinking ahead).
    pub(crate) fn get_mut(&mut self) -> &mut Vec<Computer> {
        self.wait();
        &mut self.here
    }

    /// The computer players in their places, without waiting for those thinking ahead: none of
    /// those (what a frame shows of them).
    pub(crate) fn here(&self) -> &[Computer] {
        &self.here
    }

    /// Those thinking ahead back in their places, their orders kept for their tick. (A computer
    /// player that panicked as it thought panics here, as it would have on its tick.)
    pub(crate) fn wait(&mut self) {
        let Some(Ahead { read, back }) = self.ahead.take() else { return };
        match back.recv() {
            Ok(Ok((here, orders))) => {
                self.here = here;
                self.thought = Some((read, orders));
            }
            Ok(Err(panic)) => std::panic::resume_unwind(panic),
            Err(_) => panic!("the computer players' thread ended without them"),
        }
    }

    /// The computer players' orders for the tick after the battle as `sim` has it: those thought
    /// ahead from it, the others' thought now. Every computer player is asked once a tick, its
    /// turn or not, as the game's own computer players always have been.
    pub(crate) fn think(&mut self, sim: &Sim) -> Vec<Command> {
        self.wait();
        let thought = take_thought(&mut self.thought, sim);
        merged(&mut self.here, thought, sim, Computer::player, Computer::think)
    }

    /// The turns of the tick after `sim`'s thought ahead on a thread of their own, from the battle
    /// as it stands, when one falls on it (none thought or thinking yet).
    pub(crate) fn think_ahead(&mut self, sim: &Arc<Sim>) {
        if self.ahead.is_some() || self.thought.is_some() || !self.here.iter().any(|c| c.due(sim)) {
            return;
        }
        let Some(pool) = pool() else { return };
        let (give, back) = mpsc::sync_channel(1);
        let mut here = std::mem::take(&mut self.here);
        let read = sim.tick;
        let sim = Arc::clone(sim);
        pool.spawn(move || {
            let thought = std::panic::catch_unwind(AssertUnwindSafe(move || {
                let orders = here.iter_mut().map(|c| (c.player(), c.think(&sim))).collect();
                // (Let go before they are handed back: the battle is the game's alone again
                // once they are, to change.)
                drop(sim);
                (here, orders)
            }));
            let _ = give.send(thought);
        });
        self.ahead = Some(Ahead { read, back });
    }

    /// Copies of the game's own computer players, with the orders they thought ahead
    /// ([`AiCopy`]).
    pub(crate) fn copy(&mut self) -> AiCopy {
        self.wait();
        let ais: Vec<SkirmishAi> = self.here.iter().filter_map(Computer::copy).collect();
        let thought = self.thought.as_ref().map(|(read, orders)| (*read, orders.iter().filter(|(p, _)| ais.iter().any(|ai| ai.player == *p)).cloned().collect()));
        AiCopy { ais, thought }
    }

    /// The computer players of a copy of the battle in their places, those thinking ahead let
    /// finish and what they thought let go.
    pub(crate) fn restore(&mut self, copy: &AiCopy) {
        self.wait();
        self.here = copy.ais.iter().cloned().map(Computer::BuiltIn).collect();
        self.thought = copy.thought.clone();
    }
}

impl Drop for Computers {
    /// Those thinking ahead let finish: nothing of the battle outlives it.
    fn drop(&mut self) {
        if let Some(ahead) = self.ahead.take() {
            let _ = ahead.back.recv();
        }
    }
}

/// Copies of the game's own computer players (a module cannot be copied: the copy of the battle
/// goes on without it), with the orders they thought ahead of the battle's next tick, which go
/// with them: a copy of the battle put back plays on as the battle itself would have
/// (`Game::restore`; the replay's scan).
#[derive(Clone, Default)]
pub(crate) struct AiCopy {
    ais: Vec<SkirmishAi>,
    thought: Option<(u64, Orders)>,
}

impl AiCopy {
    /// The copies' orders for the tick after the battle as `sim` has it, as
    /// [`Computers::think`] gives theirs.
    pub(crate) fn think(&mut self, sim: &Sim) -> Vec<Command> {
        let thought = take_thought(&mut self.thought, sim);
        merged(&mut self.ais, thought, sim, |ai| ai.player, SkirmishAi::think)
    }
}

/// The orders thought ahead from the battle as `sim` has it, taken (none from another tick: the
/// battle went on, or back, past them).
fn take_thought(thought: &mut Option<(u64, Orders)>, sim: &Sim) -> Orders {
    match thought.take() {
        Some((read, orders)) if read == sim.tick => orders,
        Some((read, _)) => {
            log::warn!("computer players' orders thought from tick {read} left unused at tick {}", sim.tick);
            Vec::new()
        }
        None => Vec::new(),
    }
}

/// Every computer player's orders, in their order: those thought ahead, the others' thought now.
fn merged<C>(computers: &mut [C], mut thought: Orders, sim: &Sim, player: impl Fn(&C) -> u8, mut think: impl FnMut(&mut C, &Sim) -> Vec<Command>) -> Vec<Command> {
    let mut out = Vec::new();
    for c in computers {
        match thought.iter().position(|(p, _)| *p == player(c)) {
            Some(at) => out.extend(thought.swap_remove(at).1),
            None => out.extend(think(c, sim)),
        }
    }
    out
}

/// Whether turns are thought ahead (`TA_THINK_AHEAD=0`: each on its tick, as before).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("TA_THINK_AHEAD").map_or(true, |v| v.trim() != "0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_ai::Difficulty;

    /// A battle of `players` on an installed map, their Commanders at their starts (none without
    /// an installed game: the tests are skipped).
    fn battle(map: &str, players: usize, seed: u64) -> Option<Sim> {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("skipped: no Total Annihilation install");
            return None;
        };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let setup = ta_ai::soak::Setup { map: map.into(), players, seed, ..Default::default() };
        let battle = ta_ai::soak::Battle::new(&vfs, setup, &mut |_| {}).unwrap_or_else(|e| panic!("{map}: {e:?}"));
        Some(battle.sim().clone())
    }

    /// The game's own computer players for every player of `sim`.
    fn built_in(sim: &Sim, difficulty: Difficulty) -> Vec<Computer> {
        (0..sim.players.len() as u8).map(|p| Computer::BuiltIn(SkirmishAi::new(p, sim, difficulty))).collect()
    }

    /// Plays `ticks` of the battle with `computers`, each turn on its tick, or (`frames`, a seed)
    /// thought ahead at the end of frames of 0 to 3 ticks, some drawn long enough for them to
    /// finish first. The battle's checksum every second, and how many frames thought ahead.
    fn play(mut sim: Arc<Sim>, mut computers: Computers, ticks: u64, frames: Option<u64>) -> (Vec<u64>, u32) {
        let (mut sums, mut ahead) = (Vec::new(), 0);
        let mut seed = frames.unwrap_or(0);
        let end = sim.tick + ticks;
        while sim.tick < end {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let n = if frames.is_some() { (seed >> 33) % 4 } else { 1 };
            for _ in 0..n.min(end - sim.tick) {
                let orders = computers.think(&sim);
                // (Handed back with the battle let go: it is the game's alone to change.)
                assert_eq!(Arc::strong_count(&sim), 1);
                let battle = Arc::make_mut(&mut sim);
                battle.step(&orders);
                battle.take_events();
                if sim.tick.is_multiple_of(30) {
                    sums.push(sim.checksum());
                }
            }
            if frames.is_some() {
                computers.think_ahead(&sim);
                ahead += computers.ahead.is_some() as u32;
                if seed >> 62 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
        }
        (sums, ahead)
    }

    /// Runs `f` with a battle's room on the stack, as the game's main thread has.
    fn with_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new().stack_size(STACK).spawn(f).unwrap().join().unwrap_or_else(|e| std::panic::resume_unwind(e));
    }

    /// (`TA_TEST_MAP`, `TA_TEST_PLAYERS` and `TA_TEST_MINUTES` play another battle: a minute and a
    /// half of a duel on Coast To Coast by default.)
    #[test]
    fn turns_thought_ahead_play_the_battle_as_on_their_ticks() {
        with_stack(|| {
            let map = std::env::var("TA_TEST_MAP").unwrap_or_else(|_| "Coast To Coast".into());
            let players = std::env::var("TA_TEST_PLAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
            let ticks = std::env::var("TA_TEST_MINUTES").ok().and_then(|v| v.parse::<f64>().ok()).map_or(2700, |m| (m * 1800.0) as u64);
            let Some(sim) = battle(&map, players, 11) else { return };
            let on_ticks = play(Arc::new(sim.clone()), Computers::new(built_in(&sim, Difficulty::Hard)), ticks, None).0;
            let (thought_ahead, ahead) = play(Arc::new(sim.clone()), Computers::new(built_in(&sim, Difficulty::Hard)), ticks, Some(7));
            assert!(ahead as u64 > ticks / 30, "frames thought ahead: {ahead}");
            assert_eq!(on_ticks.len() as u64, ticks / 30);
            assert_eq!(on_ticks, thought_ahead);
        });
    }

    #[test]
    fn a_modules_turns_thought_ahead_play_as_on_their_ticks() {
        with_stack(|| {
            let Some(sim) = battle("Coast To Coast", 2, 5) else { return };
            let module = include_bytes!("../../../../crates/ta_ai_host/tests/fixtures/example-contract-1.0.wasm");
            let computers = |sim: &Sim| {
                let (computer, failed) = Computer::module(ta_ai_host::Engine::shared(), module, 1, &[], &ta_ai_host::AiFiles::none(), sim);
                assert!(failed.is_none(), "{failed:?}");
                Computers::new(vec![Computer::BuiltIn(SkirmishAi::new(0, sim, Difficulty::Normal)), computer])
            };
            let on_ticks = play(Arc::new(sim.clone()), computers(&sim), 2700, None).0;
            let (thought_ahead, ahead) = play(Arc::new(sim.clone()), computers(&sim), 2700, Some(3));
            assert!(ahead > 100, "frames thought ahead: {ahead}");
            assert_eq!(on_ticks, thought_ahead);
        });
    }

    #[test]
    fn a_copy_taken_as_they_think_ahead_plays_on_as_the_battle() {
        with_stack(|| {
            let Some(sim) = battle("Coast To Coast", 2, 3) else { return };
            let mut computers = Computers::new(built_in(&sim, Difficulty::Hard));
            let mut sim = Arc::new(sim);
            // Into the battle, to a tick with a turn after it that gives orders, thought ahead.
            let copy = loop {
                let orders = computers.think(&sim);
                Arc::make_mut(&mut sim).step(&orders);
                computers.think_ahead(&sim);
                if sim.tick > 1800 && computers.ahead.is_some() {
                    computers.wait();
                    if computers.thought.as_ref().is_some_and(|(_, orders)| orders.iter().any(|(_, o)| !o.is_empty())) {
                        break computers.copy();
                    }
                }
            };
            assert!(copy.thought.as_ref().is_some_and(|(read, orders)| *read == sim.tick && orders.iter().any(|(_, o)| !o.is_empty())));
            let at = Sim::clone(&sim);
            let battle = play(sim, computers, 1800, Some(5)).0;
            let mut restored = Computers::new(Vec::new());
            restored.restore(&copy);
            assert_eq!(battle, play(Arc::new(at), restored, 1800, None).0);
        });
    }
}
