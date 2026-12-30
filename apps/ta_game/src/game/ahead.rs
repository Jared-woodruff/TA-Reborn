//! The battle's computer players, and their turns thought ahead while the frame draws.
//!
//! A computer player's turn reads the battle as the tick before it left it: the battle at tick
//! `t` decides whose turn it is (`SkirmishAi::turn`), and the orders given are tick `t + 1`'s. So
//! once a frame's ticks are done, the turns of the next tick are thought on threads of their own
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
//!
//! Their orders are told as soon as they are thought, before the tick asks for them, to whoever steps
//! that tick ahead ([`Computers::ordering`]; `next_tick.rs`).
//!
//! The turns that fall on one tick are thought side by side, each on a thread of its own
//! ([`orders`]): those of mods' computer players made for contract 1.2 or later, which all think
//! on the half second's first tick (`ta_ai::Schedule::Together`), with the game's own first
//! player's. Each reads the battle alone and changes nothing but itself, so they decide as they
//! would one after another, in any order: the battle waits for the longest turn rather than for
//! them all. `TA_AI_THREADS=<n>` thinks on that many threads (1: one after another, to compare).

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, OnceLock, mpsc};

use rayon::prelude::*;
use ta_ai::SkirmishAi;
use ta_ai_host::Computer;
use ta_sim::{Command, Sim};

use super::next_tick;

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
    /// Their orders as soon as they are thought, for the step ahead of their tick (`next_tick.rs`),
    /// which takes this once.
    told: Option<mpsc::Receiver<Vec<Command>>>,
}

/// The stack of a thread the computer players think on: twice the game's own main thread's on
/// Windows (`build.rs`), as the host's tests give them (a debug build's calls nest deep). A
/// module's calls nest in it up to `ta_ai_host::stack::STACK_BYTES`. (Address space: memory is
/// taken as it is used.)
const STACK: usize = 32 << 20;

/// The most threads the computer players think on: a skirmish has at most ten players, rarely
/// all computers, and each thread's stack takes address space.
const MOST_THREADS: usize = 8;

/// How many threads the computer players think on: `TA_AI_THREADS`, else the computer's cores
/// but one (for the frame drawing as they think ahead), at least one and at most [`MOST_THREADS`].
fn threads() -> usize {
    let asked = std::env::var("TA_AI_THREADS").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|&n| n > 0);
    asked.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, MOST_THREADS))
}

/// The threads the computer players think on (none when the system gives none: they think on
/// their ticks, one after another).
fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let built = rayon::ThreadPoolBuilder::new().num_threads(threads()).stack_size(STACK).thread_name(|_| "computer players".into()).build();
        built.map_err(|e| log::warn!("no thread for the computer players to think on ({e}): they think on their ticks, one after another")).ok()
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
        let Some(Ahead { read, back, .. }) = self.ahead.take() else { return };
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
    /// ahead from it, the others' thought now (side by side, when several have their turn). Every
    /// computer player is asked once a tick, its turn or not, as the game's own computer players
    /// always have been.
    pub(crate) fn think(&mut self, sim: &Sim) -> Vec<Command> {
        self.wait();
        let thought = take_thought(&mut self.thought, sim);
        merged(orders(&mut self.here, thought, sim, pool(), Computer::player, Computer::due, Computer::think))
    }

    /// The turns of the tick after `sim`'s thought ahead on threads of their own, from the battle
    /// as it stands, when one falls on it (none thought or thinking yet).
    pub(crate) fn think_ahead(&mut self, sim: &Arc<Sim>) {
        if self.ahead.is_some() || self.thought.is_some() || !self.here.iter().any(|c| c.due(sim)) {
            return;
        }
        let Some(pool) = pool() else { return };
        let (give, back) = mpsc::sync_channel(1);
        let (tell, told) = mpsc::sync_channel(1);
        let mut here = std::mem::take(&mut self.here);
        let read = sim.tick;
        let sim = Arc::clone(sim);
        pool.spawn(move || {
            let thought = std::panic::catch_unwind(AssertUnwindSafe(move || {
                let orders = orders(&mut here, Vec::new(), &sim, Some(pool), Computer::player, Computer::due, Computer::think);
                // (Let go before they are handed back: the battle is the game's alone again
                // once they are, to change.)
                drop(sim);
                let _ = tell.send(merged(orders.clone()));
                (here, orders)
            }));
            let _ = give.send(thought);
        });
        self.ahead = Some(Ahead { read, back, told: Some(told) });
    }

    /// Their orders for the tick after `sim`, for the step ahead of it (`next_tick.rs`): none, thought
    /// already, or to come as they are thought. None where some have their turn on it and do not think
    /// ahead: they are to be asked on the tick itself.
    pub(crate) fn ordering(&mut self, sim: &Sim) -> Option<next_tick::Orders> {
        if let Some(coming) = self.ahead.as_mut().and_then(|a| a.told.take()) {
            return Some(next_tick::Orders::Coming(coming));
        }
        // (Told already, to a step that is over since: they have thought them, then.)
        self.wait();
        match &self.thought {
            Some((read, orders)) if *read == sim.tick => Some(next_tick::Orders::Known(merged(orders.clone()))),
            _ if self.here.iter().any(|c| c.due(sim)) => None,
            _ => Some(next_tick::Orders::Known(Vec::new())),
        }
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
    /// [`Computers::think`] gives theirs (one after another: the game's own take turns of their
    /// own).
    pub(crate) fn think(&mut self, sim: &Sim) -> Vec<Command> {
        let thought = take_thought(&mut self.thought, sim);
        merged(orders(&mut self.ais, thought, sim, None, |ai| ai.player, |_, _| false, SkirmishAi::think))
    }
}

/// The orders thought ahead from the battle as `sim` has it, taken (none from another tick: the
/// battle went on, or back, past them).
fn take_thought(thought: &mut Option<(u64, Orders)>, sim: &Sim) -> Orders {
    match thought.take() {
        Some((read, orders)) if read == sim.tick => orders,
        Some((read, _)) => {
            // (Never meant to be: the battle goes on a tick at a time, and a copy restored brings
            // the orders of its own tick. The turns thought are lost, and a battle whose computer
            // players thought a turn more than another computer's parts from it.)
            debug_assert_eq!(read, sim.tick, "computer players' orders thought from another tick");
            log::warn!("computer players' orders thought from tick {read} left unused at tick {}", sim.tick);
            Vec::new()
        }
        None => Vec::new(),
    }
}

/// Each computer player's orders from the battle as `sim` has it (its turn or not), in their
/// order: those thought ahead from it (`thought`) as they were, the others' thought now, side by
/// side on `pool`'s threads when more than one of those has its turn (`due`). Each reads the
/// battle alone and changes nothing but itself, so they decide as they would one after another.
fn orders<C: Send>(
    computers: &mut [C],
    mut thought: Orders,
    sim: &Sim,
    pool: Option<&rayon::ThreadPool>,
    player: impl Fn(&C) -> u8,
    due: impl Fn(&C, &Sim) -> bool,
    think: impl Fn(&mut C, &Sim) -> Vec<Command> + Sync,
) -> Orders {
    let mut out: Vec<(u8, Option<Vec<Command>>)> = computers
        .iter()
        .map(|c| {
            let p = player(c);
            (p, thought.iter().position(|(q, _)| *q == p).map(|at| thought.swap_remove(at).1))
        })
        .collect();
    let now: Vec<(usize, &mut C)> = computers.iter_mut().enumerate().filter(|(i, _)| out[*i].1.is_none()).collect();
    let side_by_side = now.iter().filter(|(_, c)| due(c, sim)).count() > 1;
    let thought_now: Vec<(usize, Vec<Command>)> = match pool {
        Some(pool) if side_by_side && pool.current_num_threads() > 1 => pool.install(|| now.into_par_iter().map(|(i, c)| (i, think(c, sim))).collect()),
        _ => now.into_iter().map(|(i, c)| (i, think(c, sim))).collect(),
    };
    for (i, orders) in thought_now {
        out[i].1 = Some(orders);
    }
    out.into_iter().map(|(p, orders)| (p, orders.unwrap_or_default())).collect()
}

/// Every computer player's orders as one tick's, in their order.
fn merged(orders: Orders) -> Vec<Command> {
    orders.into_iter().flat_map(|(_, orders)| orders).collect()
}

/// Whether turns are thought ahead (`TA_THINK_AHEAD=0`: each on its tick, as before).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("TA_THINK_AHEAD").map_or(true, |v| v.trim() != "0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_ai::{Difficulty, Schedule};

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

    /// How a test plays a battle.
    #[derive(Clone, Copy, PartialEq)]
    enum Played {
        /// Each turn and each tick when it comes.
        Then,
        /// By frames of 0 to 3 ticks, some drawn long enough for what is done ahead to finish first (by
        /// a seed): the next tick's turns thought ahead at their end.
        Thinking(u64),
        /// The next tick stepped ahead as well, with the orders as they come (`next_tick.rs`).
        Stepping(u64),
    }

    /// Plays `ticks` of the battle with `computers`: its checksum every second, and how many frames
    /// thought ahead (how many ticks were taken as they had been stepped ahead).
    fn play(mut sim: Arc<Sim>, mut computers: Computers, ticks: u64, played: Played) -> (Vec<u64>, u32) {
        let (mut sums, mut ahead) = (Vec::new(), 0);
        let (Played::Thinking(mut seed) | Played::Stepping(mut seed)) = played else {
            let mut battle = Arc::unwrap_or_clone(sim);
            for _ in 0..ticks {
                let orders = computers.think(&battle);
                battle.step(&orders);
                battle.take_events();
                if battle.tick.is_multiple_of(30) {
                    sums.push(battle.checksum());
                }
            }
            return (sums, 0);
        };
        let stepping = matches!(played, Played::Stepping(_));
        let mut next = next_tick::NextTick::default();
        let end = sim.tick + ticks;
        while sim.tick < end {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            for _ in 0..((seed >> 33) % 4).min(end - sim.tick) {
                let orders = computers.think(&sim);
                if stepping {
                    let before = Arc::as_ptr(&sim);
                    next.step(&mut sim, &orders, orders.len());
                    ahead += (Arc::as_ptr(&sim) != before) as u32;
                } else {
                    // (Handed back with the battle let go: it is the game's alone to change.)
                    assert_eq!(Arc::strong_count(&sim), 1);
                    Arc::make_mut(&mut sim).step(&orders);
                }
                Arc::get_mut(&mut sim).expect("the game's alone").take_events();
                if sim.tick.is_multiple_of(30) {
                    sums.push(sim.checksum());
                }
            }
            computers.think_ahead(&sim);
            if !stepping {
                ahead += computers.ahead.is_some() as u32;
            } else if !next.is_ahead(&sim, &[]) && next.is_free() {
                let orders = computers.ordering(&sim).expect("they think ahead");
                next.look_ahead(&sim, Vec::new(), orders);
            }
            if seed >> 62 == 0 {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        (sums, ahead)
    }

    /// Runs `f` with a battle's room on the stack, as the game's main thread has.
    fn with_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new().stack_size(STACK).spawn(f).unwrap().join().unwrap_or_else(|e| std::panic::resume_unwind(e));
    }

    /// What the computer players order is told to whoever steps their tick ahead: as soon as it is
    /// thought, again while it waits for its tick, and nothing where they are still to be asked. (In a
    /// made-up battle: no installed game is needed.)
    #[test]
    fn their_orders_are_told_as_they_are_thought() {
        with_stack(|| {
            let mut sim = Arc::new(next_tick::tests::battle());
            let mut computers = Computers::new(built_in(&sim, Difficulty::Hard));
            let known = |orders: Option<next_tick::Orders>| match orders {
                Some(next_tick::Orders::Known(orders)) => orders,
                _ => panic!("not known"),
            };
            let mut turns = 0;
            while turns < 3 {
                assert!(sim.tick < 1800, "{turns} turns that gave orders");
                let due = computers.here().iter().any(|c| c.due(&sim));
                assert_eq!(computers.ordering(&sim).is_none(), due, "to be asked on the tick, or no one's turn");
                computers.think_ahead(&sim);
                assert_eq!(computers.ahead.is_some(), due);
                let told = if due {
                    let Some(next_tick::Orders::Coming(coming)) = computers.ordering(&sim) else { panic!("told as they think") };
                    let told = coming.recv().expect("told once they are thought");
                    assert_eq!(known(computers.ordering(&sim)), told, "and again to one who asks later");
                    told
                } else {
                    known(computers.ordering(&sim))
                };
                let orders = computers.think(&sim);
                assert_eq!(told, orders);
                turns += !orders.is_empty() as u32;
                Arc::make_mut(&mut sim).step(&orders);
            }
        });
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
            let play = |played| play(Arc::new(sim.clone()), Computers::new(built_in(&sim, Difficulty::Hard)), ticks, played);
            let on_ticks = play(Played::Then).0;
            let (thought_ahead, ahead) = play(Played::Thinking(7));
            assert!(ahead as u64 > ticks / 30, "frames thought ahead: {ahead}");
            assert_eq!(on_ticks.len() as u64, ticks / 30);
            assert_eq!(on_ticks, thought_ahead);
            let (stepped_ahead, ahead) = play(Played::Stepping(9));
            assert!(ahead as u64 > ticks / 3, "ticks stepped ahead: {ahead}");
            assert_eq!(on_ticks, stepped_ahead);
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
            let on_ticks = play(Arc::new(sim.clone()), computers(&sim), 2700, Played::Then).0;
            let (thought_ahead, ahead) = play(Arc::new(sim.clone()), computers(&sim), 2700, Played::Thinking(3));
            assert!(ahead > 100, "frames thought ahead: {ahead}");
            assert_eq!(on_ticks, thought_ahead);
            let (stepped_ahead, ahead) = play(Arc::new(sim.clone()), computers(&sim), 2700, Played::Stepping(4));
            assert!(ahead > 900, "ticks stepped ahead: {ahead}");
            assert_eq!(on_ticks, stepped_ahead);
        });
    }

    /// Turns that fall on one tick, thought side by side on threads of their own, decide as they
    /// would one after another: the game's own computer players made to think as mods' made for
    /// contract 1.2 do, all on the half second's first tick (`Schedule::Together`), four of them
    /// on Red River for a minute and a half (`TA_TEST_MAP`, `TA_TEST_PLAYERS` and
    /// `TA_TEST_MINUTES` play another battle), on four threads and on none.
    #[test]
    fn turns_thought_side_by_side_decide_as_one_after_another() {
        with_stack(|| {
            let map = std::env::var("TA_TEST_MAP").unwrap_or_else(|_| "Red River".into());
            let players = std::env::var("TA_TEST_PLAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
            let ticks = std::env::var("TA_TEST_MINUTES").ok().and_then(|v| v.parse::<f64>().ok()).map_or(2700, |m| (m * 1800.0) as u64);
            let Some(sim) = battle(&map, players, 13) else { return };
            let threads = std::sync::Mutex::new(std::collections::HashSet::new());
            let play = |pool: Option<&rayon::ThreadPool>| {
                let mut sim = sim.clone();
                let mut ais: Vec<SkirmishAi> = (0..players as u8).map(|p| SkirmishAi::new(p, &sim, Difficulty::Hard)).collect();
                let mut sums = Vec::new();
                let due = |ai: &SkirmishAi, sim: &Sim| Schedule::Together.turn(ai.player, sim.tick, sim.players.len(), false);
                while sim.tick < ticks {
                    let thought = orders(&mut ais, Vec::new(), &sim, pool, |ai| ai.player, due, |ai, sim| {
                        if due(ai, sim) {
                            threads.lock().unwrap().insert(std::thread::current().id());
                        }
                        ai.think_when(sim, Schedule::Together)
                    });
                    sim.step(&merged(thought));
                    sim.take_events();
                    if sim.tick.is_multiple_of(30) {
                        sums.push(sim.checksum());
                    }
                }
                sums
            };
            let one_after_another = play(None);
            threads.lock().unwrap().clear();
            let pool = rayon::ThreadPoolBuilder::new().num_threads(4).stack_size(STACK).build().unwrap();
            let side_by_side = play(Some(&pool));
            assert!(threads.lock().unwrap().len() > 1, "thought on {} threads", threads.lock().unwrap().len());
            assert_eq!(one_after_another.len() as u64, ticks / 30);
            assert_eq!(one_after_another, side_by_side);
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
            let battle = play(sim, computers, 1800, Played::Thinking(5)).0;
            let mut restored = Computers::new(Vec::new());
            restored.restore(&copy);
            assert_eq!(battle, play(Arc::new(at), restored, 1800, Played::Then).0);
        });
    }
}
