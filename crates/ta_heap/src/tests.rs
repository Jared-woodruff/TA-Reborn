use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

/// The system's heap, with every block it has given out and how: what comes back must have come from it, once,
/// and the same way.
#[derive(Default)]
struct Watched {
    out: Mutex<HashMap<usize, Layout>>,
    asked: AtomicUsize,
    /// So many of the next asked for are refused, as by a computer whose memory is full.
    refuses: AtomicUsize,
}

impl Watched {
    fn give(&self, layout: Layout, ask: impl Fn() -> *mut u8) -> *mut u8 {
        self.asked.fetch_add(1, Ordering::Relaxed);
        if self.refuses.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1)).is_ok() {
            return std::ptr::null_mut();
        }
        let block = ask();
        assert!(self.out.lock().unwrap().insert(block as usize, layout).is_none());
        block
    }

    /// Blocks out, and their bytes.
    fn out(&self) -> (usize, usize) {
        let out = self.out.lock().unwrap();
        (out.len(), out.values().map(|l| l.size()).sum())
    }
}

// SAFETY: every call goes on to the system's allocator as it came.
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.give(layout, || unsafe { System.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        self.give(layout, || unsafe { System.alloc_zeroed(layout) })
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        assert_eq!(self.out.lock().unwrap().remove(&(block as usize)), Some(layout));
        unsafe { System.dealloc(block, layout) };
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        assert_eq!(self.out.lock().unwrap().remove(&(block as usize)), Some(layout));
        let new = Layout::from_size_align(size, layout.align()).unwrap();
        self.give(new, || unsafe { System.realloc(block, layout, size) })
    }
}

fn heap() -> Heap<Watched> {
    Heap::over(Watched::default())
}

fn bytes(size: usize) -> Layout {
    Layout::from_size_align(size, 8).unwrap()
}

/// What stands in a block at its byte `i`, told from what another of its kind has there.
fn mark(kind: usize, i: usize) -> u8 {
    (kind.wrapping_mul(167) ^ i.wrapping_mul(31) ^ (i >> 8)) as u8
}

/// Marks a block (every so many bytes, and its last).
unsafe fn fill(block: *mut u8, size: usize, kind: usize) {
    (0..size).step_by(61).chain([size - 1]).for_each(|i| unsafe { *block.add(i) = mark(kind, i) });
}

unsafe fn is_marked(block: *mut u8, size: usize, kind: usize) -> bool {
    (0..size).step_by(61).all(|i| unsafe { *block.add(i) } == mark(kind, i))
}

/// Every block to keep has a size that holds it, and wastes a quarter of it at most; a size's own block is of
/// that size.
#[test]
fn a_size_for_every_block() {
    let sizes: Vec<usize> = (0..CLASSES).map(|c| layout_of(c).size()).collect();
    assert!(sizes.is_sorted_by(|a, b| a < b));
    assert_eq!((sizes[0], sizes[CLASSES - 1]), (LEAST, MOST));
    for (class, &size) in sizes.iter().enumerate() {
        assert_eq!(class_of(bytes(size)), Some(class), "{size}");
        assert_eq!(class_of(bytes(size + 1)), (class + 1 < CLASSES).then_some(class + 1), "{size}");
    }
    for size in (LEAST..=MOST).step_by(3331) {
        let fits = layout_of(class_of(bytes(size)).unwrap()).size();
        assert!(fits >= size && fits - size <= size / 4, "{size}: {fits}");
    }
    // (Smaller ones, larger ones and those that must lie better are the system's alone.)
    assert_eq!(class_of(bytes(LEAST - 1)), None);
    assert_eq!(class_of(bytes(0)), None);
    assert_eq!(class_of(Layout::from_size_align(LEAST, 64).unwrap()), None);
}

/// A block given back is the next one handed out of its size, and nothing is asked of the system for it.
#[test]
fn a_block_given_back_is_the_next_of_its_size() {
    let heap = heap();
    unsafe {
        let first = heap.alloc(bytes(100_000));
        let other = heap.alloc(bytes(100_000));
        assert_ne!(first, other);
        fill(other, 100_000, 7);
        heap.dealloc(first, bytes(100_000));
        assert_eq!(heap.kept(), layout_of(class_of(bytes(100_000)).unwrap()).size());
        // (Of another size, not so.)
        let large = heap.alloc(bytes(900_000));
        assert_eq!(heap.system.asked.load(Ordering::Relaxed), 3);
        assert_eq!(heap.alloc(bytes(99_000)), first);
        assert_eq!((heap.kept(), heap.system.asked.load(Ordering::Relaxed)), (0, 3));
        assert!(is_marked(other, 100_000, 7));
        heap.dealloc(first, bytes(99_000));
        heap.dealloc(other, bytes(100_000));
        heap.dealloc(large, bytes(900_000));
    }
    heap.clear();
    assert_eq!((heap.kept(), heap.system.out()), (0, (0, 0)));
}

/// One asked for empty is, whatever was in it before.
#[test]
fn an_empty_block_is_empty() {
    let heap = heap();
    unsafe {
        for size in [LEAST, 70_001, 1_000_000] {
            for _ in 0..2 {
                let block = heap.alloc_zeroed(bytes(size));
                assert!((0..size).all(|i| *block.add(i) == 0));
                fill(block, size, 3);
                heap.dealloc(block, bytes(size));
            }
        }
    }
    assert_eq!(heap.system.asked.load(Ordering::Relaxed), 3);
    heap.clear();
}

/// What a list holds stays in it as it grows and shrinks, among the small blocks, those kept and the largest.
#[test]
fn a_block_keeps_what_is_in_it() {
    let heap = heap();
    let sizes = [40, 9_000, LEAST, LEAST + 1, 20_000, 20_480, 1 << 20, (1 << 20) + 5, MOST - 1, MOST, MOST + 1, MOST + 90_000, 3 << 20, 60_000, LEAST - 1, 10, LEAST, 17];
    unsafe {
        let mut block = heap.alloc(bytes(sizes[0]));
        fill(block, sizes[0], 1);
        for (i, pair) in sizes.windows(2).enumerate() {
            block = heap.realloc(block, bytes(pair[0]), pair[1]);
            let (kept, kind) = (pair[0].min(pair[1]), i + 1);
            assert!(is_marked(block, kept, kind), "{pair:?}");
            assert!(pair[0] > pair[1] || *block.add(pair[0] - 1) == mark(kind, pair[0] - 1), "{pair:?}");
            fill(block, pair[1], kind + 1);
        }
        heap.dealloc(block, bytes(17));
        // (A block that is large enough already stays where it is.)
        let block = heap.alloc(bytes(100_000));
        assert_eq!(heap.realloc(block, bytes(100_000), 105_000), block);
        heap.dealloc(block, bytes(105_000));
    }
    heap.clear();
    assert_eq!(heap.system.out(), (0, 0));
}

/// Blocks nobody has needed for a moment go back to the system; those that are used again and again stay.
#[test]
fn what_nobody_needs_goes_back() {
    let heap = heap();
    let class = class_of(bytes(50_000)).unwrap();
    let start = Instant::now();
    unsafe {
        let blocks: Vec<*mut u8> = (0..5).map(|_| heap.alloc(bytes(50_000))).collect();
        blocks.iter().for_each(|&b| assert!(heap.put(class, b)));
        // (Counted from the first look on.)
        heap.sweep(class, start);
        assert_eq!(heap.system.out().0, 5);
        // Two of them are used in every moment.
        for moment in 1..4 {
            let used = [heap.take(class).unwrap(), heap.take(class).unwrap()];
            assert_eq!(used, [blocks[4], blocks[3]], "those used last, first");
            used.into_iter().rev().for_each(|b| assert!(heap.put(class, b)));
            heap.sweep(class, start + MOMENT * moment - Duration::from_millis(1));
            assert_eq!(heap.system.out().0, if moment == 1 { 5 } else { 2 }, "not before the moment is over");
            heap.sweep(class, start + MOMENT * moment);
            assert_eq!(heap.system.out().0, 2, "moment {moment}");
        }
        // Then none.
        heap.sweep(class, start + MOMENT * 9);
        assert_eq!((heap.kept(), heap.system.out()), (0, (0, 0)));
    }
}

/// A shelf nobody comes to any more is looked through as well, as blocks of any size are given back.
#[test]
fn every_shelf_is_looked_through() {
    let heap = heap();
    unsafe {
        let block = heap.alloc(bytes(300_000));
        heap.dealloc(block, bytes(300_000));
        // (As if a moment had gone by since it was put there.)
        let shelf = &heap.shelves[class_of(bytes(300_000)).unwrap()];
        shelf.open().unwrap().since = Instant::now().checked_sub(MOMENT);
        for _ in 0..CLASSES {
            let small = heap.alloc(bytes(LEAST));
            heap.dealloc(small, bytes(LEAST));
        }
        assert_eq!(heap.system.out(), (1, LEAST));
    }
    heap.clear();
}

/// No more is kept than there are places and room for; the rest goes back at once.
#[test]
fn only_so_much_is_kept() {
    let heap = heap();
    unsafe {
        let small: Vec<*mut u8> = (0..PLACES + 9).map(|_| heap.alloc(bytes(LEAST))).collect();
        small.iter().for_each(|&b| heap.dealloc(b, bytes(LEAST)));
        assert_eq!(heap.system.out(), (PLACES, PLACES * LEAST));
        let large: Vec<*mut u8> = (0..KEPT / MOST + 2).map(|_| heap.alloc(bytes(MOST))).collect();
        large.iter().for_each(|&b| heap.dealloc(b, bytes(MOST)));
        assert!(heap.kept() <= KEPT && heap.kept() > KEPT - MOST);
        assert_eq!(heap.system.out().1, heap.kept());
    }
    heap.clear();
    assert_eq!((heap.kept(), heap.system.out()), (0, (0, 0)));
}

/// A computer whose memory is full gets back what is kept before anything is given up.
#[test]
fn a_full_computer_gets_everything_back_first() {
    let heap = heap();
    unsafe {
        for size in [100_000, 40, MOST + 1] {
            let kept = heap.alloc(bytes(200_000));
            heap.dealloc(kept, bytes(200_000));
            heap.system.refuses.store(1, Ordering::Relaxed);
            let block = heap.alloc(bytes(size));
            assert!(!block.is_null());
            assert_eq!((heap.kept(), heap.system.out().0), (0, 1), "{size}");
            // (With nothing left to give back it is refused.)
            heap.system.refuses.store(1, Ordering::Relaxed);
            assert!(heap.alloc(bytes(size)).is_null());
            heap.dealloc(block, bytes(size));
            heap.clear();
        }
    }
    assert_eq!(heap.system.out(), (0, 0));
}

/// Told to keep nothing, it doesn't, and what came before that goes back as it came.
#[test]
fn nothing_is_kept_when_told_so() {
    let heap = heap();
    unsafe {
        let (early, held) = (heap.alloc(bytes(90_000)), heap.alloc(bytes(90_000)));
        heap.dealloc(early, bytes(90_000));
        heap.keep_nothing();
        assert_eq!((heap.kept(), heap.system.out().0), (0, 1));
        heap.dealloc(held, bytes(90_000));
        assert_eq!((heap.kept(), heap.system.out()), (0, (0, 0)));
    }
}

/// Threads that take and give back blocks of every size at once each have theirs alone, whichever of them
/// gives it back.
#[test]
fn many_threads_have_blocks_of_their_own() {
    let heap = heap();
    let between: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for thread in 1..=8usize {
            let (heap, between) = (&heap, &between);
            threads.spawn(move || {
                let mut dice = thread as u32;
                let mut roll = |n: usize| {
                    dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (dice >> 8) as usize % n
                };
                let mut held: Vec<(usize, usize, usize)> = Vec::new();
                for turn in 0..3_000 {
                    // (Of a few sizes, that they meet at the same shelves.)
                    let size = [LEAST, 20_000, 30_000, 64_000, 100_000, 9_000][roll(6)] + roll(900);
                    let kind = thread * 10_000 + turn;
                    // SAFETY: each block is used within its size and given back once, with its layout.
                    unsafe {
                        let block = heap.alloc(bytes(size));
                        fill(block, size, kind);
                        held.push((block as usize, size, kind));
                        if held.len() > 6 {
                            let (block, size, kind) = held.swap_remove(roll(6));
                            assert!(is_marked(block as *mut u8, size, kind));
                            if roll(4) > 0 {
                                heap.dealloc(block as *mut u8, bytes(size));
                            } else {
                                // (By another thread, which finds it as it was.)
                                let mut between = between.lock().unwrap();
                                between.push((block, size, kind));
                                let i = roll(between.len());
                                let (block, size, kind) = between.swap_remove(i);
                                drop(between);
                                assert!(is_marked(block as *mut u8, size, kind));
                                heap.dealloc(block as *mut u8, bytes(size));
                            }
                        }
                    }
                }
                between.lock().unwrap().append(&mut held);
            });
        }
    });
    for (block, size, kind) in between.into_inner().unwrap() {
        // SAFETY: as above.
        unsafe {
            assert!(is_marked(block as *mut u8, size, kind));
            heap.dealloc(block as *mut u8, bytes(size));
        }
    }
    assert!(heap.system.asked.load(Ordering::Relaxed) < 8 * 3_000, "most came from those given back");
    heap.clear();
    assert_eq!((heap.kept(), heap.system.out()), (0, (0, 0)));
}
