//! A crew: a few threads kept awake while a frame is worked out, to share its many small passes.
//!
//! What a frame does for every unit, model or picture in view is little work each time (a pass of 20 to 500
//! microseconds), a dozen or more times over. A pool's threads sleep between two of them, and waking them costs
//! more than the pass: rayon's, asked by the thread that draws, take some 90 microseconds a pass with sixteen
//! threads and 175 with thirty-two, however little there is to do, and a battle of five thousand units spent
//! half of every frame waiting for them. (Long work is another matter: loading a map is rayon's.)
//!
//! A crew's members stay awake for a moment after each pass, looking for the next, and the thread that asks for
//! one ([`Crew::each`]) works along with them: a pass costs some four microseconds, and nobody waits for a
//! sleeper, since those who are awake do its work. Members with nothing to do for a while rest, and cost
//! nothing: a small battle, whose passes are not worth sharing, never wakes them.
//!
//! What comes back stands in the order it was asked for ([`Crew::map`], [`Crew::pick`], [`Crew::parts_mut`]),
//! whoever did it.

use std::any::Any;
use std::cell::UnsafeCell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

mod shared;

/// How long a member stays awake with nothing to do.
const AWAKE: Duration = Duration::from_micros(200);

/// A few threads that share a pass with the one that asks for it.
pub struct Crew {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

/// On cache lines of its own (two: processors fetch them in pairs): what one thread writes does not take away
/// from the others what stands beside it.
#[repr(align(128))]
struct Alone<T>(T);

struct Shared {
    /// The pass there is: its number in the upper half, how many members are in it, and whether more may come.
    pass: Alone<AtomicU64>,
    /// The first of its pieces that nobody has taken.
    next: Alone<AtomicUsize>,
    /// What it is. Written by the thread that holds `asked`, while no pass is open and no member in one; read by
    /// that thread and the members in the pass.
    work: Alone<UnsafeCell<Work>>,
    /// A thread is asking.
    asked: AtomicBool,
    /// What a piece panicked with, for the thread that asked.
    failed: Mutex<Option<Box<dyn Any + Send>>>,
    /// The crew is given up.
    over: AtomicBool,
    awake: Duration,
    /// How many members rest.
    resting: Alone<AtomicUsize>,
    members: Box<[Alone<Member>]>,
}

/// A pass: `run` for each of its `pieces`.
#[derive(Clone, Copy)]
struct Work {
    run: *const (dyn Fn(usize) + Sync),
    pieces: usize,
}

// SAFETY: `work` alone is not `Sync` by itself; who reads and writes it, and when, is told there. What it points
// to is `Sync`, and lent for as long as a member can be in the pass (`Crew::each`).
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}

#[derive(Default)]
struct Member {
    /// It rests, or is about to: whoever sets this to false wakes it.
    rests: AtomicBool,
    thread: OnceLock<Thread>,
}

/// `Shared::pass`: members may still come.
const OPEN: u64 = 1;
/// One member in it.
const ONE: u64 = 2;
/// From a pass to the next.
const NEXT: u64 = 1 << 32;

fn number(pass: u64) -> u32 {
    (pass >> 32) as u32
}

fn members_in(pass: u64) -> u32 {
    pass as u32 >> 1
}

/// Whether a member that has seen the pass `seen` to its end can come into this one.
fn is_new(pass: u64, seen: u32) -> bool {
    pass & OPEN != 0 && number(pass) != seen
}

impl Crew {
    /// A crew of so many `members`, beside whoever asks; each stays `awake` for so long with nothing to do.
    /// (Fewer where the system gives no more threads; with none a pass is done by the thread that asks.)
    pub fn new(members: usize, awake: Duration) -> Crew {
        let shared = Arc::new(Shared::new(members, awake));
        let threads = (0..members)
            .map_while(|me| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new().name(format!("crew {}", me + 1)).spawn(move || shared.serve(me)).ok()
            })
            .collect();
        Crew { shared, threads }
    }

    /// How many threads there are for a pass: the members, and the one that asks.
    pub fn hands(&self) -> usize {
        self.threads.len() + 1
    }

    /// Does `work` for each of `0..pieces`, once each, on whichever threads are awake, this one among them; all of
    /// it is done when this returns.
    ///
    /// Asked for from within a piece, or while another thread's pass is under way, it is done on the spot. A piece
    /// that panics panics here, as it would have one after another (some of those after it may have been done). A
    /// piece must not wait for what the asking thread holds, a lock for one.
    pub fn each(&self, pieces: usize, work: impl Fn(usize) + Sync) {
        let shared = &*self.shared;
        if pieces < 2 || self.threads.is_empty() || shared.asked.swap(true, Acquire) {
            return (0..pieces).for_each(work);
        }
        let run: *const (dyn Fn(usize) + Sync + '_) = &work;
        // SAFETY: only how long the closure lives is left out of the type. It is called by this thread and the
        // members in the pass; none of them is in it, nor can one come, once `finish` has returned, and this
        // function does not end before that (a piece's panic is caught, here as in the members).
        let run = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), *const (dyn Fn(usize) + Sync + 'static)>(run) };
        shared.begin(Work { run, pieces });
        shared.take_part();
        shared.finish();
        let failed = shared.failed.lock().unwrap_or_else(PoisonError::into_inner).take();
        shared.asked.store(false, Release);
        if let Some(panic) = failed {
            resume_unwind(panic);
        }
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        self.shared.over.store(true, SeqCst);
        self.shared.wake(usize::MAX);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn new(members: usize, awake: Duration) -> Shared {
        Shared {
            pass: Alone(AtomicU64::new(0)),
            next: Alone(AtomicUsize::new(0)),
            work: Alone(UnsafeCell::new(Work { run: &|_| {}, pieces: 0 })),
            asked: AtomicBool::new(false),
            failed: Mutex::new(None),
            over: AtomicBool::new(false),
            awake,
            resting: Alone(AtomicUsize::new(0)),
            members: (0..members).map(|_| Alone(Member::default())).collect(),
        }
    }

    /// Opens a pass. (By the thread that holds `asked`, the one before it finished.)
    fn begin(&self, work: Work) {
        // SAFETY: nobody reads it: no pass is open and no member in one, and `asked` is this thread's.
        unsafe { *self.work.0.get() = work };
        self.next.0.store(0, Relaxed);
        // (In one order with who goes to rest: see `sleep`.)
        self.pass.0.fetch_add(NEXT | OPEN, SeqCst);
        // (One is woken, who wakes two more, and so on: the asking thread has work to do.)
        self.wake(1);
    }

    /// Closes the pass to whoever still comes and waits for those in it to have done the pieces they took.
    fn finish(&self) {
        self.pass.0.fetch_sub(OPEN, AcqRel);
        let mut looked = 0u32;
        while members_in(self.pass.0.load(Acquire)) != 0 {
            looked += 1;
            // (One put aside by the system in the middle of a piece: it may be waiting for this very processor.)
            if looked > 2000 { std::thread::yield_now() } else { std::hint::spin_loop() }
        }
    }

    /// Does pieces of the pass until none is left. (By a thread in it: a member counted in, or the one that asked.)
    fn take_part(&self) {
        // SAFETY: written before the pass was opened, and not again until no thread is in it.
        let Work { run, pieces } = unsafe { *self.work.0.get() };
        // SAFETY: the thread that asked lends it until every thread in the pass has left.
        let run = unsafe { &*run };
        let did = catch_unwind(AssertUnwindSafe(|| {
            loop {
                let piece = self.next.0.fetch_add(1, Relaxed);
                if piece >= pieces {
                    break;
                }
                run(piece);
            }
        }));
        if let Err(panic) = did {
            // (No more of it is begun.)
            self.next.0.store(pieces, Relaxed);
            self.failed.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(panic);
        }
    }

    /// A member's life.
    fn serve(&self, me: usize) {
        let _ = self.members[me].0.thread.set(std::thread::current());
        let mut seen = 0;
        while self.wait(me, seen) {
            seen = self.come_in();
        }
    }

    /// A member comes into the pass there is, does its part and leaves: that pass's number. (Counted in before it
    /// reads what the pass is: the thread that asked waits for it from there on. Too late, it leaves again without
    /// having looked.)
    fn come_in(&self) -> u32 {
        let pass = self.pass.0.fetch_add(ONE, AcqRel);
        if pass & OPEN != 0 {
            self.take_part();
        }
        self.pass.0.fetch_sub(ONE, Release);
        number(pass)
    }

    /// Waits for a pass after the one `seen`: awake at first, then resting. False once the crew is given up.
    fn wait(&self, me: usize, seen: u32) -> bool {
        let mut since = None;
        loop {
            for _ in 0..32 {
                if is_new(self.pass.0.load(Acquire), seen) {
                    return true;
                }
                std::hint::spin_loop();
            }
            if self.over.load(Acquire) {
                return false;
            }
            let now = Instant::now();
            if now - *since.get_or_insert(now) >= self.awake {
                self.lie_down(me);
                self.sleep(me, seen);
                since = None;
            }
        }
    }

    /// Says that it rests: from here on it may be woken.
    fn lie_down(&self, me: usize) {
        self.members[me].0.rests.store(true, SeqCst);
        self.resting.0.fetch_add(1, SeqCst);
    }

    /// Sleeps until it is woken, unless there is a pass already.
    fn sleep(&self, me: usize, seen: u32) {
        let rests = &self.members[me].0.rests;
        // (In one order with `begin`, which opens a pass and then looks who rests: either it sees this one, or this
        // one sees its pass. The same with `drop`.)
        if is_new(self.pass.0.load(SeqCst), seen) || self.over.load(SeqCst) {
            if rests.swap(false, SeqCst) {
                self.resting.0.fetch_sub(1, SeqCst);
                return;
            }
            // (Somebody woke it before it slept, and counts on it: on to the others.)
        }
        while rests.load(Acquire) {
            std::thread::park();
        }
        self.wake(2);
    }

    /// Wakes as many as `most` of those who rest.
    fn wake(&self, most: usize) {
        if self.resting.0.load(SeqCst) == 0 {
            return;
        }
        let asleep = self.members.iter().filter(|m| m.0.rests.load(Relaxed) && m.0.rests.swap(false, SeqCst));
        for member in asleep.take(most) {
            self.resting.0.fetch_sub(1, SeqCst);
            if let Some(thread) = member.0.thread.get() {
                thread.unpark();
            }
        }
    }
}

/// The game's crew: the threads that share what a frame works out with the one that draws it. Made when it is
/// first asked for.
///
/// `TA_CREW=<members>[,<microseconds they stay awake>]` makes it another (0: none, every pass one after another).
pub fn crew() -> &'static Crew {
    static CREW: OnceLock<Crew> = OnceLock::new();
    CREW.get_or_init(|| {
        let asked = std::env::var("TA_CREW").ok();
        let mut asked = asked.iter().flat_map(|v| v.split(',')).map(|v| v.trim().parse::<u64>().ok());
        let members = asked.next().flatten().map_or_else(|| members_of(std::thread::available_parallelism().map_or(1, |n| n.get())), |n| n.min(255) as usize);
        let awake = asked.next().flatten().map_or(AWAKE, Duration::from_micros);
        Crew::new(members, awake)
    })
}

/// How many members the game's crew has on a computer that runs `at_once` threads: half as many, and no more than
/// seven. (A battle growing to twenty thousand units played on 32, 8 and 4 of them: with fewer the frames came
/// later, with more the battle's own steps did; eleven or fifteen beside the one that asks did no better than
/// seven.)
fn members_of(at_once: usize) -> usize {
    (at_once / 2).min(7)
}

#[cfg(test)]
mod tests;
