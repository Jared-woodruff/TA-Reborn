use super::*;
use std::collections::HashSet;
use std::sync::atomic::AtomicU32;

fn a_crew(members: usize) -> Crew {
    Crew::new(members, AWAKE)
}

/// Some work, so that a pass lasts long enough for the others to come.
fn busy(turns: u32) -> u32 {
    (0..turns).fold(1u32, |x, i| std::hint::black_box(x.wrapping_mul(0x9E37_79B9).rotate_left(7) ^ i))
}

/// Every piece is done once, however many there are for however many threads, pass after pass.
#[test]
fn every_piece_is_done_once() {
    for members in [0, 1, 3, 7] {
        let crew = a_crew(members);
        assert_eq!(crew.hands(), members + 1);
        for pieces in [0, 1, 2, 3, members + 1, 64, 1000] {
            for _ in 0..50 {
                let done: Vec<AtomicU32> = (0..pieces).map(|_| AtomicU32::new(0)).collect();
                crew.each(pieces, |i| {
                    done[i].fetch_add(1, Relaxed);
                });
                assert!(done.iter().all(|n| n.load(Relaxed) == 1), "{pieces} pieces, {members} members");
            }
        }
    }
}

/// Tens of thousands of passes on what stands on the asking thread's own stack: nobody is late, nobody reads what
/// is no longer there.
#[test]
fn a_pass_is_over_when_it_returns() {
    let crew = a_crew(5);
    for pass in 0..40_000u64 {
        let mut own = [pass; 24];
        let sum = AtomicU64::new(0);
        crew.parts_mut(&mut own, 3, |first, part| {
            part.iter_mut().enumerate().for_each(|(i, v)| *v += (first + i) as u64);
            sum.fetch_add(part.iter().sum::<u64>(), Relaxed);
        });
        assert!(own.iter().enumerate().all(|(i, &v)| v == pass + i as u64), "pass {pass}: {own:?}");
        assert_eq!(sum.into_inner(), own.iter().sum::<u64>());
    }
}

/// More than one thread works on a pass that is worth it.
#[test]
fn the_members_come_to_help() {
    let crew = a_crew(3);
    let threads = Mutex::new(HashSet::new());
    // (On a busy computer they may come late: as many passes as it takes.)
    for _ in 0..2000 {
        crew.each(64, |_| {
            busy(20_000);
            threads.lock().unwrap().insert(std::thread::current().id());
        });
        if threads.lock().unwrap().len() == crew.hands() {
            return;
        }
    }
    panic!("only {} of {} threads ever worked", threads.lock().unwrap().len(), crew.hands());
}

/// Left alone they rest; the next pass wakes them, however often.
#[test]
fn those_who_rest_are_woken() {
    let crew = Crew::new(4, Duration::from_micros(20));
    let resting = || crew.shared.resting.0.load(SeqCst);
    let wait = |what: &str, is: &dyn Fn() -> bool| {
        let since = Instant::now();
        while !is() {
            assert!(since.elapsed() < Duration::from_secs(30), "{what}: {} rest", resting());
            std::thread::yield_now();
        }
    };
    for _ in 0..200 {
        wait("they never went to rest", &|| resting() == 4);
        assert!(crew.shared.members.iter().all(|m| m.0.rests.load(SeqCst)));
        // (All of them, though the asking thread wakes only the first.)
        let came = Mutex::new(HashSet::new());
        crew.each(5, |_| {
            came.lock().unwrap().insert(std::thread::current().id());
            // (A piece each: none is done before every thread has one.)
            wait("they never came", &|| came.lock().unwrap().len() == 5);
        });
    }
}

/// One that is woken on its way to rest, before it sleeps, wakes two more as any other does: the asking thread woke
/// it alone.
#[test]
fn one_woken_on_its_way_to_rest_wakes_the_others() {
    // (A crew without threads: what its members do is done here, one thing after another.)
    let shared = Shared::new(5, AWAKE);
    let asleep = || shared.members.iter().map(|m| m.0.rests.load(SeqCst)).collect::<Vec<_>>();
    (1..5).for_each(|other| shared.lie_down(other));
    shared.lie_down(0);
    shared.begin(Work { run: &|_| {}, pieces: 5 });
    assert_eq!(asleep(), [false, true, true, true, true], "one is woken");
    shared.sleep(0, 0);
    assert_eq!(asleep(), [false, false, false, true, true], "who wakes two");
    shared.sleep(1, 0);
    assert_eq!(asleep(), [false; 5], "and so on");
    assert_eq!(shared.resting.0.load(SeqCst), 0);

    // One that sees the pass by itself was not woken: it comes, and leaves the others to the one who was.
    let shared = Shared::new(3, AWAKE);
    let asleep = || shared.members.iter().map(|m| m.0.rests.load(SeqCst)).collect::<Vec<_>>();
    (0..2).for_each(|other| shared.lie_down(other));
    shared.begin(Work { run: &|_| {}, pieces: 3 });
    shared.lie_down(2);
    shared.sleep(2, 0);
    assert_eq!(asleep(), [false, true, false]);
    assert_eq!(shared.resting.0.load(SeqCst), 1);
}

/// What a pass makes comes back in order, whoever made it.
#[test]
fn what_is_made_stands_in_order() {
    let crew = a_crew(6);
    for n in [0usize, 1, 5, 64, 777, 5000] {
        let all: Vec<u32> = (0..n as u32).collect();
        assert_eq!(crew.map(n, |i| busy(i as u32 % 50) & 1 | (i as u32) << 1).iter().map(|v| v >> 1).collect::<Vec<_>>(), all, "{n}");
        for at_a_time in [1, 7, 64, 10_000] {
            let parts = crew.parts(&all, at_a_time, <[u32]>::to_vec);
            assert_eq!(parts.len(), n.div_ceil(at_a_time));
            assert!(parts.iter().rev().skip(1).all(|p| p.len() == at_a_time));
            assert_eq!(parts.concat(), all, "{n} by {at_a_time}");
            let mut own = all.clone();
            let firsts = crew.parts_mut(&mut own, at_a_time, |first, part| {
                part.iter_mut().for_each(|v| *v += 1);
                (first, part.len())
            });
            assert!(own.iter().zip(&all).all(|(own, v)| *own == v + 1));
            assert_eq!(firsts, parts.iter().enumerate().map(|(i, p)| (i * at_a_time, p.len())).collect::<Vec<_>>());
        }
    }
    assert_eq!(crew.join(|| busy(1000).min(1) + 6, || "two".to_string()), (7, "two".to_string()));
}

/// Added to what a list has: those picked of another, or so many made, in their order.
#[test]
fn a_list_is_added_to_in_order() {
    let crew = a_crew(5);
    for n in [0usize, 1, 90, 6000] {
        let all: Vec<u64> = (0..n as u64).collect();
        let mut out = vec![99];
        crew.pick(&all, 32, &mut out, |&v| (busy(v as u32 % 9) > 0 && v % 3 == 1).then_some(v));
        assert_eq!(out, std::iter::once(99).chain((0..n as u64).filter(|v| v % 3 == 1)).collect::<Vec<_>>(), "{n}");
        let mut out = vec!["first".to_string()];
        crew.fill(n, 50, &mut out, |i| i.to_string());
        assert_eq!(out, std::iter::once("first".to_string()).chain((0..n).map(|i| i.to_string())).collect::<Vec<_>>(), "{n}");
    }
}

/// The parts are put together in their order after what was there, each thing once: small or large.
#[test]
fn parts_are_gathered_in_order() {
    let crew = a_crew(3);
    for each in [0usize, 3, 40_000] {
        let one = Arc::new(());
        let part = |from: usize| (from..from + each).map(|i| (i, Arc::clone(&one))).collect::<Vec<_>>();
        let parts = vec![part(0), Vec::new(), part(each), part(each * 2)];
        let mut all = vec![(usize::MAX, Arc::clone(&one))];
        crew.gather(parts, &mut all);
        assert_eq!(all[0].0, usize::MAX);
        assert!(all[1..].iter().enumerate().all(|(i, v)| v.0 == i), "{each}");
        assert_eq!(all.len(), 1 + each * 3);
        // (None lost, none there twice.)
        assert_eq!(Arc::strong_count(&one), 2 + each * 3);
        drop(all);
        assert_eq!(Arc::strong_count(&one), 1);
    }
}

/// A piece that panics panics in the thread that asked, once everyone has left the pass, whoever's piece it was; the
/// crew goes on.
#[test]
fn a_panic_is_the_asking_threads() {
    let crew = a_crew(4);
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let asked = std::thread::current().id();
    let (mut own, mut others) = (0, 0);
    let mut caught = Vec::new();
    for turn in 0..4000 {
        let within = AtomicUsize::new(0);
        let by = Mutex::new(None);
        let failed = catch_unwind(AssertUnwindSafe(|| {
            crew.each(32, |i| {
                within.fetch_add(1, SeqCst);
                busy(300);
                let fails = i == turn % 32;
                if fails {
                    *by.lock().unwrap() = Some(std::thread::current().id());
                }
                within.fetch_sub(1, SeqCst);
                assert!(!fails, "piece {i}");
            });
        }));
        caught.push((within.load(SeqCst), failed.err().and_then(|e| e.downcast::<String>().ok().map(|s| *s)), turn % 32));
        if *by.lock().unwrap() == Some(asked) { own += 1 } else { others += 1 }
        // (And the next pass is whole.)
        let done = AtomicUsize::new(0);
        crew.each(32, |_| {
            done.fetch_add(1, Relaxed);
        });
        assert_eq!(done.into_inner(), 32);
    }
    std::panic::set_hook(quiet);
    for (within, failed, piece) in caught {
        assert_eq!((within, failed), (0, Some(format!("piece {piece}"))));
    }
    assert!(own > 0 && others > 0, "{own} by the thread that asked, {others} by the others");
}

/// A pass asked for from within a piece is done on the spot, and so is one asked for while another thread's is under
/// way: nobody waits for anybody.
#[test]
fn a_pass_within_a_pass_and_one_beside_it() {
    let crew = a_crew(3);
    let sums = crew.map(40, |i| crew.map(10, |k| i * k).iter().sum::<usize>());
    assert_eq!(sums, (0..40).map(|i| i * 45).collect::<Vec<_>>());
    let total = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..3000 {
                    crew.each(16, |i| {
                        total.fetch_add(i, Relaxed);
                    });
                }
            });
        }
    });
    assert_eq!(total.into_inner(), 4 * 3000 * 120);
}

/// Given up, awake or at rest, its threads end.
#[test]
fn a_crew_can_be_given_up() {
    for turn in 0..300 {
        let crew = Crew::new(3, Duration::from_micros(turn % 3 * 40));
        crew.each(8, |_| {
            busy(100);
        });
        if turn % 2 == 0 {
            std::thread::sleep(Duration::from_micros(100));
        }
        let shared = Arc::clone(&crew.shared);
        drop(crew);
        assert_eq!(Arc::strong_count(&shared), 1, "every thread has let go of it");
    }
}

#[test]
fn a_crew_as_large_as_the_computer_has_room_for() {
    assert_eq!([1, 2, 4, 6, 8, 12, 16, 24, 32, 128].map(members_of), [0, 1, 2, 3, 4, 6, 7, 7, 7, 7]);
}

/// A pass and those who come into it, one after another on this thread. Whoever comes once it is closed looks at
/// nothing: the thread that asked lends its work no longer.
#[test]
fn who_comes_too_late_leaves_the_pass_alone() {
    static DONE: AtomicUsize = AtomicUsize::new(0);
    let crew = Crew::new(0, Duration::ZERO);
    let shared = &*crew.shared;
    let looked_at = || shared.next.0.load(Relaxed);
    shared.begin(Work { run: &|_| drop(DONE.fetch_add(1, Relaxed)), pieces: 3 });
    assert_eq!((shared.come_in(), DONE.load(Relaxed), looked_at()), (1, 3, 4), "all of it, and a look for more");
    assert_eq!((shared.come_in(), DONE.load(Relaxed), looked_at()), (1, 3, 5), "another in time: a look");
    shared.finish();
    assert_eq!((shared.come_in(), DONE.load(Relaxed), looked_at()), (1, 3, 5), "one too late");
}

/// Once a piece has panicked no other is begun.
#[test]
fn a_panic_is_the_last_of_a_pass() {
    static DONE: AtomicUsize = AtomicUsize::new(0);
    let crew = Crew::new(0, Duration::ZERO);
    let shared = &*crew.shared;
    let run = |piece: usize| {
        DONE.fetch_add(1, Relaxed);
        assert!(piece != 1, "the second piece");
    };
    shared.begin(Work { run: &run, pieces: 5 });
    shared.take_part();
    shared.come_in();
    shared.finish();
    assert_eq!(DONE.load(Relaxed), 2);
    assert!(shared.failed.lock().unwrap().take().is_some(), "kept for the thread that asked");
}
