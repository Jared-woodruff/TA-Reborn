//! The graphics driver making pipelines (compiling their shaders) on one thread and a window's pictures, its
//! swapchain, being replaced on another: kept apart. On Vulkan, NVIDIA's driver now and then never came back from the two
//! at once: the window's thread stood in the system waiting for the old pictures to go, with the driver's lock, and every
//! thread that made pipelines stood waiting for that lock, the game still for good on its loading screen; or the device
//! was lost.
//!
//! So every pipeline is made through [`Pipelines`], and a window's pictures are replaced only while none is being made
//! ([`replacing`]). The window's thread does not wait for one, which may take seconds and leave its window dead to the
//! system: it skips its frame and asks again at the next, and a pipeline still to be begun lets it go first.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// Makes pipelines, each while no window's pictures are being replaced.
pub(crate) trait Pipelines {
    fn make_render_pipeline(&self, descriptor: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline;
    fn make_compute_pipeline(&self, descriptor: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline;
}

impl Pipelines for wgpu::Device {
    fn make_render_pipeline(&self, descriptor: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline {
        let _making = making();
        self.create_render_pipeline(descriptor)
    }

    fn make_compute_pipeline(&self, descriptor: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline {
        let _making = making();
        self.create_compute_pipeline(descriptor)
    }
}

/// What the driver is at.
struct Work {
    /// How many pipelines are being made (by as many threads).
    making: u32,
    /// The thread that is replacing a window's pictures.
    replacing: Option<ThreadId>,
    /// The thread that asked to and could not, and when it last did.
    asked: Option<(ThreadId, Instant)>,
}

static WORK: Mutex<Work> = Mutex::new(Work { making: 0, replacing: None, asked: None });
static DONE: Condvar = Condvar::new();

/// So long after it last asked, a window is no longer waited for: it asks with every frame, so it has been closed or put
/// away.
const ASKS_AGAIN: Duration = Duration::from_millis(250);

fn work() -> MutexGuard<'static, Work> {
    WORK.lock().unwrap_or_else(|p| p.into_inner())
}

/// A pipeline being made, until it is dropped.
pub(crate) struct Making(());

/// Before a pipeline is made: waits while a window's pictures are being replaced, or are to be.
pub(crate) fn making() -> Making {
    let me = std::thread::current().id();
    let mut work = work();
    loop {
        // (Not for what this thread asked for itself: it can only do so once this is made.)
        let patience = match work.asked {
            _ if work.replacing.is_some() => ASKS_AGAIN,
            Some((thread, at)) if thread != me => ASKS_AGAIN.saturating_sub(at.elapsed()),
            _ => Duration::ZERO,
        };
        if patience.is_zero() {
            break;
        }
        work = DONE.wait_timeout(work, patience).unwrap_or_else(|p| p.into_inner()).0;
    }
    work.making += 1;
    Making(())
}

impl Drop for Making {
    fn drop(&mut self) {
        work().making -= 1;
        DONE.notify_all();
    }
}

/// A window's pictures being replaced, until it is dropped.
pub struct Replacing(());

/// Before a window's pictures are replaced: that no pipeline is made meanwhile. None while one is being made: the frame
/// is to be skipped then, and asked again at the next, for which the pipelines to come wait.
pub fn replacing() -> Option<Replacing> {
    take(work())
}

/// As [`replacing`], waiting up to `patience` for the pipelines being made: for a window that goes.
pub fn replacing_within(patience: Duration) -> Option<Replacing> {
    let until = Instant::now() + patience;
    let mut work = work();
    // (Its own replacing, which lets the old surface go.)
    if work.replacing == Some(std::thread::current().id()) {
        return None;
    }
    while work.making > 0 || work.replacing.is_some() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        work.asked = Some((std::thread::current().id(), Instant::now()));
        work = DONE.wait_timeout(work, left).unwrap_or_else(|p| p.into_inner()).0;
    }
    take(work)
}

fn take(mut work: MutexGuard<'static, Work>) -> Option<Replacing> {
    let me = std::thread::current().id();
    if work.making > 0 || work.replacing.is_some() {
        work.asked = Some((me, Instant::now()));
        return None;
    }
    work.asked = None;
    work.replacing = Some(me);
    Some(Replacing(()))
}

impl Drop for Replacing {
    fn drop(&mut self) {
        work().replacing = None;
        DONE.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    /// (One at a time: what the driver is at is the whole program's.)
    static ALONE: Mutex<()> = Mutex::new(());

    fn alone() -> MutexGuard<'static, ()> {
        ALONE.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Asks as a window does, with every frame, until it may.
    fn asked_until_let_in() -> (Replacing, u32) {
        let mut frames = 0;
        loop {
            if let Some(alone) = replacing() {
                return (alone, frames);
            }
            frames += 1;
            assert!(frames < 20_000, "never let in");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A window whose size changed while threads make one pipeline after another, without a pause, is let in after
    /// those under way, its thread never held; and none is begun until its pictures are replaced.
    #[test]
    fn a_window_is_let_in_between_two_pipelines() {
        let _alone = alone();
        let (at_work, over) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let makers: Vec<_> = (0..4u64)
            .map(|n| {
                let (at_work, over) = (at_work.clone(), over.clone());
                std::thread::spawn(move || {
                    let mut made = 0u32;
                    while !over.load(Ordering::SeqCst) {
                        let making = making();
                        at_work.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(3 + n));
                        at_work.fetch_sub(1, Ordering::SeqCst);
                        drop(making);
                        made += 1;
                    }
                    made
                })
            })
            .collect();
        for _ in 0..12 {
            while at_work.load(Ordering::SeqCst) < 3 {
                std::thread::yield_now();
            }
            let (alone, _) = asked_until_let_in();
            for _ in 0..5 {
                assert_eq!(at_work.load(Ordering::SeqCst), 0, "a pipeline made while the pictures were replaced");
                std::thread::sleep(Duration::from_millis(1));
            }
            drop(alone);
        }
        over.store(true, Ordering::SeqCst);
        assert!(makers.into_iter().all(|m| m.join().unwrap() > 0));
    }

    /// A window that asked and then went holds nothing up for longer than a moment; nor does one hold up the pipelines
    /// its own thread makes.
    #[test]
    fn a_window_that_went_is_not_waited_for() {
        let _alone = alone();
        let (begun, begins) = std::sync::mpsc::channel();
        let (end, ends) = std::sync::mpsc::channel::<()>();
        let maker = std::thread::spawn(move || {
            let first = making();
            begun.send(()).unwrap();
            ends.recv().unwrap();
            drop(first);
            let since = Instant::now();
            drop(making());
            since.elapsed()
        });
        begins.recv().unwrap();
        assert!(replacing().is_none(), "one is being made");
        drop(making());
        assert!(replacing().is_none());
        end.send(()).unwrap();
        let waited = maker.join().unwrap();
        assert!(waited < Duration::from_secs(5), "{waited:?}");
        assert!(replacing().is_some(), "and then it may");
    }

    /// A window that goes waits for the pipelines being made, but not for ever; and not for itself.
    #[test]
    fn a_window_that_goes_waits_for_the_pipelines_a_while() {
        let _alone = alone();
        let (begun, begins) = std::sync::mpsc::channel();
        let maker = std::thread::spawn(move || {
            let made = making();
            begun.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(60));
            drop(made);
        });
        begins.recv().unwrap();
        assert!(replacing_within(Duration::from_millis(5)).is_none(), "still being made");
        let going = replacing_within(Duration::from_secs(20)).expect("once it is made");
        let since = Instant::now();
        assert!(replacing_within(Duration::from_secs(20)).is_none() && since.elapsed() < Duration::from_secs(10), "its own");
        drop(going);
        maker.join().unwrap();
        drop(making());
    }

    /// The lines of all that draws (but for this file) with one of `words` in them.
    fn lines_with(words: &[&str]) -> Vec<String> {
        fn look(folder: &std::path::Path, words: &[&str], found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, words, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("compiling.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let lines = text.lines().filter(|line| words.iter().any(|word| line.contains(word)));
                    found.extend(lines.map(|line| format!("{}: {}", path.display(), line.trim())));
                }
            }
        }
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut found = Vec::new();
        for folder in [crates.join("ta_render/src"), crates.join("ta_relief/src"), crates.join("ta_ui/src"), crates.join("../apps/ta_game/src")] {
            look(&folder, words, &mut found);
        }
        found
    }

    /// Every pipeline is made through here: one made with the device alone would meet a window being resized.
    #[test]
    fn no_pipeline_is_made_past_the_guard() {
        let found = lines_with(&["create_render_pipeline(", "create_compute_pipeline("]);
        assert!(found.is_empty(), "made past `compiling::Pipelines`: {found:#?}");
    }

    /// No pipeline has the card turn alpha into coverage: what is cut out along an outline picks its samples itself
    /// (`outline_mask` in common.wgsl), and WebGPU forbids both in one. wgpu lets it pass, and trees and rocks drawn so
    /// were missing on an AMD RX 9060 XT.
    #[test]
    fn no_pipeline_turns_alpha_into_coverage() {
        assert!(!lines_with(&["fn make_render_pipeline", "make_render_pipeline(&wgpu::"]).is_empty(), "nothing is looked through");
        let found = lines_with(&["alpha_to_coverage_enabled"]);
        assert!(found.is_empty(), "alpha to coverage: {found:#?}");
    }
}
