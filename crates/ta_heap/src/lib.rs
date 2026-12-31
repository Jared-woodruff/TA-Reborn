//! The heap the game runs on: the system's, but that big blocks given back are kept for a moment.
//!
//! A frame makes its lists anew and lets them go again: what is drawn, what is lit, the icons, what a pass over
//! thousands of units found. In a great battle that is tens of megabytes a frame, in blocks for which the system
//! makes no plan: it takes each of a megabyte or more back at once and hands out another, whose every page is to
//! be cleared and found again as it is written to, and it hands out those over some sixteen kilobytes one thread
//! after another. In a battle of twenty thousand units that was an eighth of all the main thread did.
//!
//! Here a block between [`LEAST`] and [`MOST`] bytes that is given back lies on a shelf with others of its size
//! ([`CLASSES`]: each asked for is rounded up to a quarter of its power of two at most), and the next one asked
//! for of that size is it, its pages all there and most likely still in the processor's cache. Blocks that have
//! lain there for a [`MOMENT`] with nobody asking for that many go back to the system ([`Heap::sweep`]), and
//! more than [`KEPT`] bytes are never kept. Whatever else is asked for goes to the system as it comes.
//!
//! No thread ever waits for another here: where one is just at a shelf, another goes to the system.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// Blocks of so many bytes and more are kept (Windows' heap hands out smaller ones without a lock), up to
/// those of so many.
const LEAST: usize = 1 << LEAST_POWER;
const MOST: usize = 32 << 20;
const LEAST_POWER: u32 = 14;
/// Sizes between one power of two and the next.
const STEPS: usize = 4;
/// The sizes of the blocks kept: [`LEAST`], then a quarter of its power of two more each time, up to [`MOST`].
const CLASSES: usize = (MOST / LEAST).ilog2() as usize * STEPS + 1;
/// Every block here lies on a multiple of so many bytes, as the system's heaps have them; what must lie better
/// goes to the system.
const ALIGN: usize = 16;
/// Blocks a shelf has room for.
const PLACES: usize = 64;
/// Bytes kept at most, of all sizes together.
const KEPT: usize = 256 << 20;
/// Blocks nobody has needed for so long go back to the system.
const MOMENT: Duration = Duration::from_secs(1);
/// Looks at a shelf another thread is at before going to the system instead.
const LOOKS: u32 = 64;

/// The size of the blocks one asked for with this layout is among, if it is one to keep.
fn class_of(layout: Layout) -> Option<usize> {
    let size = layout.size();
    if !(LEAST..=MOST).contains(&size) || layout.align() > ALIGN {
        return None;
    }
    // (Of 2^k < size <= 2^(k+1), in quarters of 2^k.)
    let power = (size - 1).ilog2();
    if power < LEAST_POWER {
        return Some(0);
    }
    let quarter = (size - 1 - (1 << power)) >> (power - STEPS.ilog2());
    Some((power - LEAST_POWER) as usize * STEPS + quarter + 1)
}

/// What the blocks of a class are asked of the system as.
fn layout_of(class: usize) -> Layout {
    let size = match class.checked_sub(1) {
        None => LEAST,
        Some(c) => (LEAST << (c / STEPS)) + ((LEAST << (c / STEPS)) / STEPS) * (c % STEPS + 1),
    };
    // (A power of two, and a size nowhere near the most there is.)
    Layout::from_size_align(size, ALIGN).expect("a block's size")
}

/// Blocks of one size, given back and not asked for since. (Each on cache lines of its own.)
#[repr(align(128))]
struct Shelf {
    /// A thread is at it.
    busy: AtomicBool,
    kept: UnsafeCell<Kept>,
}

struct Kept {
    /// The first `count` of them, those kept longest first.
    blocks: [*mut u8; PLACES],
    count: usize,
    /// The fewest there have been at once since then: so many nobody has needed.
    least: usize,
    since: Option<Instant>,
}

// SAFETY: what it keeps is only looked at by the one thread that has made it `busy` (`Shelf::open`), and a
// block of memory nobody uses is any thread's to hand out.
unsafe impl Sync for Shelf {}

/// A shelf this thread is at, let go when it is dropped.
struct Open<'a>(&'a Shelf);

impl Shelf {
    const fn new() -> Shelf {
        Shelf { busy: AtomicBool::new(false), kept: UnsafeCell::new(Kept { blocks: [std::ptr::null_mut(); PLACES], count: 0, least: 0, since: None }) }
    }

    /// It, unless another thread stays at it.
    fn open(&self) -> Option<Open<'_>> {
        for _ in 0..LOOKS {
            if !self.busy.swap(true, Ordering::Acquire) {
                return Some(Open(self));
            }
            std::hint::spin_loop();
        }
        None
    }
}

impl std::ops::Deref for Open<'_> {
    type Target = Kept;
    fn deref(&self) -> &Kept {
        // SAFETY: no other thread is at it while this one is.
        unsafe { &*self.0.kept.get() }
    }
}

impl std::ops::DerefMut for Open<'_> {
    fn deref_mut(&mut self) -> &mut Kept {
        // SAFETY: as above.
        unsafe { &mut *self.0.kept.get() }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

/// The heap, over the system's (or, in the tests, one that counts).
pub struct Heap<S = System> {
    system: S,
    shelves: [Shelf; CLASSES],
    /// Bytes on all of them.
    bytes: AtomicUsize,
    /// The shelf looked through next beside the one a block is put on.
    turn: AtomicUsize,
    /// Nothing is kept any more ([`Heap::keep_nothing`]).
    passes: AtomicBool,
}

impl Heap {
    /// For a program's `#[global_allocator]`.
    pub const fn new() -> Heap {
        Heap::over(System)
    }
}

impl Default for Heap {
    fn default() -> Self {
        Heap::new()
    }
}

impl<S> Heap<S> {
    const fn over(system: S) -> Heap<S> {
        Heap { system, shelves: [const { Shelf::new() }; CLASSES], bytes: AtomicUsize::new(0), turn: AtomicUsize::new(0), passes: AtomicBool::new(false) }
    }

    /// Bytes of blocks given back that are kept now.
    pub fn kept(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    /// One of the blocks kept of this size.
    fn take(&self, class: usize) -> Option<*mut u8> {
        let mut shelf = self.shelves[class].open()?;
        shelf.count = shelf.count.checked_sub(1)?;
        shelf.least = shelf.least.min(shelf.count);
        self.bytes.fetch_sub(layout_of(class).size(), Ordering::Relaxed);
        Some(shelf.blocks[shelf.count])
    }

    /// Keeps a block of this size; false when it is not kept.
    fn put(&self, class: usize, block: *mut u8) -> bool {
        let size = layout_of(class).size();
        if self.passes.load(Ordering::Relaxed) || self.bytes.load(Ordering::Relaxed) + size > KEPT {
            return false;
        }
        let Some(mut shelf) = self.shelves[class].open() else { return false };
        let place = shelf.count;
        if place == PLACES {
            return false;
        }
        shelf.blocks[place] = block;
        shelf.count += 1;
        self.bytes.fetch_add(size, Ordering::Relaxed);
        true
    }
}

impl<S: GlobalAlloc> Heap<S> {
    /// Gives a shelf's blocks that nobody has needed for a [`MOMENT`] back to the system: as many as there
    /// were at the least since it was last looked through.
    fn sweep(&self, class: usize, now: Instant) {
        self.give_back(class, |shelf| {
            if shelf.since.is_some_and(|since| now.saturating_duration_since(since) < MOMENT) {
                return 0;
            }
            // (Never looked through before: it is from now on that they are counted.)
            let unneeded = if shelf.since.is_some() { shelf.least } else { 0 };
            shelf.since = Some(now);
            shelf.least = shelf.count - unneeded;
            unneeded
        });
    }

    /// Gives so many of a shelf's blocks back to the system, those kept longest first.
    fn give_back(&self, class: usize, how_many: impl FnOnce(&mut Kept) -> usize) {
        let mut gone = [std::ptr::null_mut(); PLACES];
        let n = {
            let Some(mut shelf) = self.shelves[class].open() else { return };
            let (n, count) = (how_many(&mut shelf).min(shelf.count), shelf.count);
            gone[..n].copy_from_slice(&shelf.blocks[..n]);
            shelf.blocks.copy_within(n..count, 0);
            shelf.count -= n;
            shelf.least = shelf.least.min(shelf.count);
            n
        };
        let layout = layout_of(class);
        self.bytes.fetch_sub(n * layout.size(), Ordering::Relaxed);
        for &block in &gone[..n] {
            // SAFETY: asked of the system with this layout, given back by the program and on no shelf any more.
            unsafe { self.system.dealloc(block, layout) };
        }
    }

    /// Everything kept goes back to the system.
    pub fn clear(&self) {
        (0..CLASSES).for_each(|class| self.give_back(class, |shelf| shelf.count));
    }

    /// From now on nothing is kept: every block goes back to the system at once (to compare).
    pub fn keep_nothing(&self) {
        self.passes.store(true, Ordering::Relaxed);
        self.clear();
    }

    /// What the system gives, asked again once what is kept here has gone back to it if it has nothing more.
    fn ask(&self, ask: impl Fn(&S) -> *mut u8) -> *mut u8 {
        let block = ask(&self.system);
        if !block.is_null() || self.kept() == 0 {
            return block;
        }
        self.clear();
        ask(&self.system)
    }
}

// SAFETY: a block comes from the system's heap, with the layout asked for or, where it is one to keep, with
// its class's, which is at least as large and lies as well; by the same rule (`class_of`, of the layout the
// caller has to give again) it goes back with the layout it came with. A block on a shelf is on that one alone,
// once, and handed out once (`Shelf::open`).
unsafe impl<S: GlobalAlloc> GlobalAlloc for Heap<S> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class_of(layout) else {
            // SAFETY: as the caller's.
            return self.ask(|system| unsafe { system.alloc(layout) });
        };
        // SAFETY: a layout of more than no bytes.
        self.take(class).unwrap_or_else(|| self.ask(|system| unsafe { system.alloc(layout_of(class)) }))
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class_of(layout) else {
            // SAFETY: as the caller's.
            return self.ask(|system| unsafe { system.alloc_zeroed(layout) });
        };
        match self.take(class) {
            Some(block) => {
                // SAFETY: a block of at least that size, nobody else's.
                unsafe { block.write_bytes(0, layout.size()) };
                block
            }
            // SAFETY: a layout of more than no bytes.
            None => self.ask(|system| unsafe { system.alloc_zeroed(layout_of(class)) }),
        }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some(class) = class_of(layout) else {
            // SAFETY: as the caller's.
            return unsafe { self.system.dealloc(block, layout) };
        };
        if !self.put(class, block) {
            // SAFETY: it came from the system with this layout (`alloc`).
            unsafe { self.system.dealloc(block, layout_of(class)) };
        }
        // (And one other shelf's in turn: one nobody comes to any more is looked through as well.)
        let now = Instant::now();
        self.sweep(class, now);
        self.sweep(self.turn.fetch_add(1, Ordering::Relaxed) % CLASSES, now);
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller sees to it that a layout of this size is one.
        let wanted = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (class_of(layout), class_of(wanted)) {
            // SAFETY: as the caller's.
            (None, None) => self.ask(|system| unsafe { system.realloc(block, layout, size) }),
            // (It has the room already, or is the smallest there is for it.)
            (Some(had), Some(wants)) if had == wants => block,
            _ => {
                // SAFETY: as the caller's; both blocks have at least the bytes copied, and are two.
                unsafe {
                    let new = self.alloc(wanted);
                    if !new.is_null() {
                        std::ptr::copy_nonoverlapping(block, new, layout.size().min(size));
                        self.dealloc(block, layout);
                    }
                    new
                }
            }
        }
    }
}
