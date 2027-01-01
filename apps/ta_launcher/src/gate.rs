//! The gate between the mods' installs and the game. An installed mod is replaced only while no
//! game runs or is being started: the game reads its mods as it starts and keeps their files open,
//! so that a swap under it would fail half way, or change them under it. And a game starts only
//! between two swaps. The installer puts a version in its place within [`Gate::swap`], the launcher
//! starts a game within [`Gate::start`]. Either holds the gate for a moment, never for as long as a
//! download or a copy takes: what is made ready while a game runs waits for it to close
//! ([`Gate::swap_after_the_game`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a start waits for a swap under way: two renames, over in a moment unless something
/// holds a file of the mod's open.
const A_MOMENT: Duration = Duration::from_millis(300);

/// How often a game the launcher did not start is looked for again, by an install waiting for it to
/// close.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Gate {
    state: Mutex<State>,
    changed: Condvar,
    /// The launcher's folder, where a game it did not start is known by its lock
    /// (`ta_config::running`). None: the launcher's own alone (the tests).
    profile: Option<PathBuf>,
}

#[derive(Default)]
struct State {
    /// A game runs, or is being started.
    game: bool,
    /// The launcher closes: nothing more is put in place.
    closing: bool,
    /// The swap under way, since when.
    swap: Option<Instant>,
}

/// Why nothing may be put in place now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Game,
    Closing,
}

impl Gate {
    pub fn new(profile: Option<&Path>) -> Gate {
        Gate { profile: profile.map(Path::to_path_buf), ..Gate::default() }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn changed<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether a game the launcher did not start holds its lock now: it may have been started
    /// since the launcher last looked (once a second).
    fn elsewhere(&self) -> bool {
        self.profile.as_deref().is_some_and(ta_config::running::held)
    }

    /// The gate for one swap, for as long as what comes back is kept: after the swap under way,
    /// where there is one. Refused once the launcher closes, and while a game runs where the swap
    /// `replaces` an installed mod (a new one changes nothing the game reads).
    pub fn swap(&self, replaces: bool) -> Result<Swap<'_>, Refused> {
        let mut state = self.state();
        loop {
            if state.closing { return Err(Refused::Closing); }
            if replaces && (state.game || self.elsewhere()) { return Err(Refused::Game); }
            if state.swap.is_none() { break; }
            state = self.changed(state);
        }
        state.swap = Some(Instant::now());
        Ok(Swap(self))
    }

    /// The gate for a swap that has to wait for the game to close. None once the launcher closes,
    /// or `stopped` says so (asked at each [`Gate::wake`]).
    pub fn swap_after_the_game(&self, stopped: &dyn Fn() -> bool) -> Option<Swap<'_>> {
        let mut state = self.state();
        loop {
            if state.closing || stopped() { return None; }
            let elsewhere = !state.game && self.elsewhere();
            if !state.game && !elsewhere && state.swap.is_none() { break; }
            // (One started elsewhere may end before the launcher ever sees it, and tells nobody.)
            state = if elsewhere {
                self.changed.wait_timeout(state, LOOK_AGAIN).unwrap_or_else(|poisoned| poisoned.into_inner()).0
            } else {
                self.changed(state)
            };
        }
        state.swap = Some(Instant::now());
        Some(Swap(self))
    }

    /// The gate for a game's start, after a swap under way: from here on no installed mod is
    /// replaced, until the game has closed ([`Gate::set_game`]), or at once where what comes back is
    /// let go of without [`Start::went`] (it did not start). None: the swap under way takes longer
    /// than a moment.
    pub fn start(self: &Arc<Self>) -> Option<Start> {
        let (mut state, _) = self.changed.wait_timeout_while(self.state(), A_MOMENT, |state| state.swap.is_some())
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.swap.is_some() { return None; }
        let was = std::mem::replace(&mut state.game, true);
        Some(Start { gate: self.clone(), was })
    }

    /// Whether a game runs now, as the launcher sees it (asked every frame).
    pub fn set_game(&self, running: bool) {
        let mut state = self.state();
        if state.game != running {
            state.game = running;
            self.changed.notify_all();
        }
    }

    /// Whether a swap is under way that takes longer than a moment: a start would be refused.
    pub fn swapping(&self) -> bool {
        self.state().swap.is_some_and(|since| since.elapsed() >= A_MOMENT)
    }

    /// Has those waiting for the game to close ask again whether they are stopped.
    pub fn wake(&self) {
        let _state = self.state();
        self.changed.notify_all();
    }

    /// The launcher closes: nothing more is put in place, and those waiting give up. Waits for a
    /// swap under way: it is never cut off half way.
    pub fn close(&self) {
        let mut state = self.state();
        state.closing = true;
        self.changed.notify_all();
        while state.swap.is_some() { state = self.changed(state); }
    }

    pub fn closing(&self) -> bool {
        self.state().closing
    }
}

/// A swap under way ([`Gate::swap`]): over once dropped.
pub struct Swap<'a>(&'a Gate);

impl Drop for Swap<'_> {
    fn drop(&mut self) {
        self.0.state().swap = None;
        self.0.changed.notify_all();
    }
}

/// A game being started ([`Gate::start`]).
pub struct Start {
    gate: Arc<Gate>,
    /// Whether a game ran before.
    was: bool,
}

impl Start {
    /// The game runs: the gate stays shut to it until it has closed.
    pub fn went(mut self) {
        self.was = true;
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        self.gate.set_game(self.was);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Installs swapping and games starting at the same time, thousands of times over: no swap is
    /// ever under way while a game starts or runs, and no two at once.
    #[test]
    fn a_swap_and_a_start_never_meet() {
        let gate = Arc::new(Gate::new(None));
        let (swapping, playing) = (AtomicUsize::new(0), AtomicBool::new(false));
        let (swaps, games, refused) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        let done = AtomicBool::new(false);
        // (A computer gives the gate to whom it likes: a busy Mac let the six that swap have it a hundred
        // times for every game. So whoever is far ahead waits for the other side to catch up.)
        let ahead = |mine: &AtomicUsize, theirs: &AtomicUsize| {
            let far = mine.load(Ordering::SeqCst) > 8 * (theirs.load(Ordering::SeqCst) + 1);
            if far { std::thread::sleep(Duration::from_micros(100)); }
            far
        };
        std::thread::scope(|scope| {
            for n in 0..6 {
                let (gate, swapping, playing, swaps, games, refused, done) = (&gate, &swapping, &playing, &swaps, &games, &refused, &done);
                scope.spawn(move || while !done.load(Ordering::SeqCst) {
                    if ahead(swaps, games) { continue; }
                    // (Half of them wait for the game to close, as an update made while it ran does.)
                    let swap = if n % 2 == 0 {
                        match gate.swap(true) {
                            Ok(swap) => swap,
                            Err(why) => {
                                assert_eq!(why, Refused::Game);
                                refused.fetch_add(1, Ordering::SeqCst);
                                std::thread::yield_now();
                                continue;
                            }
                        }
                    } else {
                        match gate.swap_after_the_game(&|| done.load(Ordering::SeqCst)) { Some(swap) => swap, None => return }
                    };
                    assert_eq!(swapping.fetch_add(1, Ordering::SeqCst), 0, "one swap at a time");
                    assert!(!playing.load(Ordering::SeqCst), "no swap under a game");
                    std::hint::spin_loop();
                    assert!(!playing.load(Ordering::SeqCst), "no game started within a swap");
                    swapping.fetch_sub(1, Ordering::SeqCst);
                    swaps.fetch_add(1, Ordering::SeqCst);
                    drop(swap);
                });
            }
            // (Until they have met, too. A slow computer gets ten seconds for its thousands: a hundred of
            // each will do after that.)
            let met = |times| games.load(Ordering::SeqCst) >= times && swaps.load(Ordering::SeqCst) >= times && refused.load(Ordering::SeqCst) > 0;
            let began = Instant::now();
            while !met(2000) && !(met(100) && began.elapsed() > Duration::from_secs(10)) && began.elapsed() < crate::PATIENCE {
                if ahead(&games, &swaps) { continue; }
                let Some(start) = gate.start() else { continue };
                assert_eq!(swapping.load(Ordering::SeqCst), 0, "no start within a swap");
                playing.store(true, Ordering::SeqCst);
                std::thread::yield_now();
                playing.store(false, Ordering::SeqCst);
                // (Every other game runs for a while, and is seen to end.)
                if games.fetch_add(1, Ordering::SeqCst) % 2 == 0 {
                    playing.store(true, Ordering::SeqCst);
                    start.went();
                    std::thread::yield_now();
                    playing.store(false, Ordering::SeqCst);
                    gate.set_game(false);
                }
            }
            done.store(true, Ordering::SeqCst);
            gate.wake();
        });
        assert!(games.load(Ordering::SeqCst) >= 100 && swaps.load(Ordering::SeqCst) >= 100, "{games:?} games, {swaps:?} swaps");
        assert!(refused.load(Ordering::SeqCst) > 0, "the two did come at the same time");
    }

    /// While a game runs a new mod may come in, an installed one is not replaced; the update made
    /// ready waits, and goes in as the game closes.
    #[test]
    fn an_update_waits_for_the_game_to_close() {
        let gate = Arc::new(Gate::new(None));
        gate.start().expect("nothing in its way").went();
        assert!(gate.swap(false).is_ok(), "the game reads nothing of a mod not installed");
        assert_eq!(gate.swap(true).err(), Some(Refused::Game));
        let waits = gate.clone();
        let (tell, told) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || tell.send(waits.swap_after_the_game(&|| false).is_some()).unwrap());
        assert!(told.recv_timeout(Duration::from_millis(150)).is_err(), "it waits");
        gate.set_game(true);
        assert!(told.recv_timeout(Duration::from_millis(50)).is_err(), "the game still runs");
        gate.set_game(false);
        assert_eq!(told.recv_timeout(crate::PATIENCE), Ok(true), "in once it has closed");
        thread.join().unwrap();
        // Stopped by the player while it waits: it gives up as soon as it is told.
        gate.set_game(true);
        let (waits, stopped) = (gate.clone(), Arc::new(AtomicBool::new(false)));
        let (stop, (tell, told)) = (stopped.clone(), std::sync::mpsc::channel());
        let thread = std::thread::spawn(move || tell.send(waits.swap_after_the_game(&|| stop.load(Ordering::SeqCst)).is_some()).unwrap());
        assert!(told.recv_timeout(Duration::from_millis(100)).is_err());
        stopped.store(true, Ordering::SeqCst);
        gate.wake();
        assert_eq!(told.recv_timeout(crate::PATIENCE), Ok(false));
        thread.join().unwrap();
    }

    /// A start waits a moment for a swap to end; one held up longer is refused, and said to be.
    #[test]
    fn a_start_waits_for_a_swap_but_not_for_long() {
        let gate = Arc::new(Gate::new(None));
        let (tell, told) = std::sync::mpsc::channel();
        let swaps = gate.clone();
        let thread = std::thread::spawn(move || {
            let swap = swaps.swap(true).unwrap();
            tell.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(60));
            drop(swap);
        });
        told.recv().unwrap();
        assert!(!gate.swapping(), "a swap of a moment holds nothing up");
        let start = gate.start().expect("after the swap");
        drop(start);
        thread.join().unwrap();
        let swap = gate.swap(true).unwrap();
        assert!(gate.start().is_none(), "a swap that takes long is not waited for");
        assert!(gate.swapping());
        drop(swap);
        assert!(!gate.swapping() && gate.start().is_some());
    }

    /// A start that came to nothing leaves the gate as it was: open, or shut where a game ran.
    #[test]
    fn a_start_that_failed_opens_the_gate_again() {
        let gate = Arc::new(Gate::new(None));
        let start = gate.start().unwrap();
        assert_eq!(gate.swap(true).err(), Some(Refused::Game), "shut from the start on");
        drop(start);
        assert!(gate.swap(true).is_ok());
        gate.set_game(true);
        drop(gate.start().unwrap());
        assert_eq!(gate.swap(true).err(), Some(Refused::Game), "the game before still runs");
    }

    /// Closing waits for the swap under way and lets nothing more in, those waiting for a game to
    /// close too.
    #[test]
    fn closing_waits_for_the_swap_under_way() {
        let gate = Arc::new(Gate::new(None));
        let swap = gate.swap(true).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        let closes = gate.clone();
        let thread = std::thread::spawn(move || { closes.close(); tell.send(()).unwrap(); });
        assert!(told.recv_timeout(Duration::from_millis(150)).is_err(), "not half way");
        assert!(gate.closing());
        drop(swap);
        told.recv_timeout(crate::PATIENCE).unwrap();
        thread.join().unwrap();
        assert_eq!(gate.swap(false).err(), Some(Refused::Closing));
        gate.set_game(true);
        assert!(gate.swap_after_the_game(&|| false).is_none());
    }

    /// A game started without the launcher is known by its lock, before the launcher has seen it.
    #[test]
    fn a_game_started_elsewhere_holds_the_gate() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_gate_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let gate = Gate::new(Some(&dir));
        assert!(gate.swap(true).is_ok(), "no game");
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("game.lock")).unwrap();
        lock.lock().unwrap();
        assert_eq!(gate.swap(true).err(), Some(Refused::Game));
        // (Ended before the launcher ever saw it: looked for again by itself.)
        std::thread::scope(|scope| {
            let waits = scope.spawn(|| gate.swap_after_the_game(&|| false).is_some());
            std::thread::sleep(Duration::from_millis(100));
            assert!(!waits.is_finished());
            lock.unlock().unwrap();
            assert!(waits.join().unwrap());
        });
        drop(lock);
        let _ = std::fs::remove_dir_all(dir);
    }
}
