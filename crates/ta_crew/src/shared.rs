//! What a crew does with lists: each part of one worked on by one of its threads, what they make put together in
//! the list's order.

use crate::Crew;
use std::sync::Mutex;

/// A place in memory the threads of a pass write to, each its own part.
struct Place<T>(*mut T);

// SAFETY: a pointer alone; that no two threads use the same part is for those who go through `at` to see to.
unsafe impl<T: Send> Sync for Place<T> {}

impl<T> Place<T> {
    /// (A function, not the field: a closure then holds the whole of it, which is `Sync`.)
    fn at(&self, i: usize) -> *mut T {
        // (`wrapping`: that the place lies within the list is for the caller to say.)
        self.0.wrapping_add(i)
    }
}

/// Up to so many bytes one thread moves faster than several.
const LITTLE: usize = 64 << 10;

impl Crew {
    /// What `work` gives for each of `0..pieces`, in their order.
    pub fn map<T: Send>(&self, pieces: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
        let mut made: Vec<Option<T>> = std::iter::repeat_with(|| None).take(pieces).collect();
        let place = Place(made.as_mut_ptr());
        self.each(pieces, |i| {
            let value = work(i);
            // SAFETY: one of `made`'s, whose length is `pieces`, and this piece's alone: `each` does it once.
            unsafe { *place.at(i) = Some(value) };
        });
        // (Every one is there: a piece left undone has panicked, and so has `each`.)
        made.into_iter().flatten().collect()
    }

    /// `all` in parts of `at_a_time` (the last may be shorter), each given to `work`; what it gives for them, in
    /// their order.
    pub fn parts<'a, S: Sync, T: Send>(&self, all: &'a [S], at_a_time: usize, work: impl Fn(&'a [S]) -> T + Sync) -> Vec<T> {
        let at_a_time = at_a_time.max(1);
        self.map(all.len().div_ceil(at_a_time), |i| work(&all[i * at_a_time..all.len().min((i + 1) * at_a_time)]))
    }

    /// `all` in parts of `at_a_time`, each `work`'s alone to change, with the number of its first element; what it
    /// gives for them, in their order.
    pub fn parts_mut<'a, A: Send, T: Send>(&self, all: &'a mut [A], at_a_time: usize, work: impl Fn(usize, &'a mut [A]) -> T + Sync) -> Vec<T> {
        let (len, at_a_time) = (all.len(), at_a_time.max(1));
        let place = Place(all.as_mut_ptr());
        self.map(len.div_ceil(at_a_time), |i| {
            let first = i * at_a_time;
            // SAFETY: within `all`, borrowed for as long as the parts are; no two of them overlap, and each is made
            // once.
            let part = unsafe { std::slice::from_raw_parts_mut(place.at(first), at_a_time.min(len - first)) };
            work(first, part)
        })
    }

    /// Adds to `out` what `pick` makes of each of `all` (nothing of those it passes over), in their order.
    pub fn pick<'a, S: Sync, T: Send>(&self, all: &'a [S], at_a_time: usize, out: &mut Vec<T>, pick: impl Fn(&'a S) -> Option<T> + Sync) {
        self.gather(self.parts(all, at_a_time, |part| part.iter().filter_map(&pick).collect()), out);
    }

    /// Adds to `out` what `make` gives for each of `0..n`, in their order.
    pub fn fill<T: Send>(&self, n: usize, at_a_time: usize, out: &mut Vec<T>, make: impl Fn(usize) -> T + Sync) {
        let at_a_time = at_a_time.max(1);
        out.reserve(n);
        let len = out.len();
        let place = Place(out.as_mut_ptr());
        self.each(n.div_ceil(at_a_time), |part| {
            for i in part * at_a_time..n.min((part + 1) * at_a_time) {
                // SAFETY: in the room made for `n` more, and this one's alone. (Should `make` panic, those written
                // are not dropped: `out` does not have them yet.)
                unsafe { place.at(len + i).write(make(i)) };
            }
        });
        // SAFETY: all `n` have been written.
        unsafe { out.set_len(len + n) };
    }

    /// Adds the `parts` to `out`, one after another.
    pub fn gather<T: Send>(&self, mut parts: Vec<Vec<T>>, out: &mut Vec<T>) {
        let more: usize = parts.iter().map(Vec::len).sum();
        out.reserve(more);
        if more * size_of::<T>() <= LITTLE {
            return parts.iter_mut().for_each(|part| out.append(part));
        }
        let len = out.len();
        let mut places = Vec::with_capacity(parts.len());
        parts.iter().fold(len, |at, part| {
            places.push(at);
            at + part.len()
        });
        let place = Place(out.as_mut_ptr());
        self.parts_mut(&mut parts, 1, |i, part| {
            let part = &mut part[0];
            // SAFETY: room for all of them was made, their places lie side by side in it, and `out` is borrowed here.
            // What a part held is moved: it is emptied without dropping any of it.
            unsafe {
                std::ptr::copy_nonoverlapping(part.as_ptr(), place.at(places[i]), part.len());
                part.set_len(0);
            }
        });
        // SAFETY: every one of them has been moved to its place.
        unsafe { out.set_len(len + more) };
    }

    /// Both, one of them on another thread if one is awake.
    pub fn join<A: Send, B: Send>(&self, a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
        let (a, b) = (Job::of(a), Job::of(b));
        self.each(2, |i| if i == 0 { a.done() } else { b.done() });
        (a.made(), b.made())
    }
}

/// Something to be done once, by whichever thread comes to it, and what it made.
struct Job<F, T>(Mutex<(Option<F>, Option<T>)>);

impl<F: FnOnce() -> T, T> Job<F, T> {
    fn of(work: F) -> Self {
        Job(Mutex::new((Some(work), None)))
    }

    fn done(&self) {
        // (Not locked while it works: one that panics leaves no poison.)
        let work = self.0.lock().expect("held for a moment").0.take();
        let made = work.map(|work| work());
        self.0.lock().expect("held for a moment").1 = made;
    }

    fn made(self) -> T {
        self.0.into_inner().expect("held for a moment").1.expect("a pass does each of its pieces")
    }
}
