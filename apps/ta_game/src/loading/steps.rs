//! How far what loads has come: the steps [`crate::game::Game::new`] takes making a battle, and those
//! of the game's own start round them, told as each is done, for the light a battle's loading screen
//! lets out over its map (`scene.rs`) and the sun that comes up over the world while the game starts
//! (`world.rs`). Real work, never a guess: the light creeps on through a step and waits at its end for
//! the work to be done.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What is loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The game itself, to its menus or straight into a battle.
    Start,
    Battle,
    /// The menus' own world, back from a battle.
    Menus,
}

/// What of it is done, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Begun,
    /// The game's own: its pipelines are made.
    Graphics,
    /// The game's own: its units, their art and the list of the maps are read.
    Assets,
    /// A battle is begun: the player's, or the one the menus' film is staged on.
    Battle,
    /// The map and its OTA read, the mission or scenario with them.
    Read,
    /// The battle set out in the simulation.
    Set,
    /// The ground, its sea and its art on the graphics card.
    Ground,
    /// The units' models.
    Units,
    /// What stands on the ground.
    Features,
    /// The effects and the computer players: the battle is there.
    Ready,
    /// The menus' film is staged on it.
    Staged,
}

const STEPS: [Step; 11] = [Step::Begun, Step::Graphics, Step::Assets, Step::Battle, Step::Read, Step::Set, Step::Ground, Step::Units, Step::Features, Step::Ready, Step::Staged];

/// How much of the game's start lies behind its own assets: what comes after it is a battle.
pub const ASSETS: f32 = 0.46;

impl Step {
    /// How much of `work` lies behind it (0..1): as the steps' times come to on the reference
    /// computer (`RUST_LOG=ta_reborn::loading=debug` tells each load's).
    pub fn share(self, work: Work) -> f32 {
        let battle = match self {
            Step::Begun | Step::Graphics | Step::Assets | Step::Battle => 0.0,
            Step::Read => 0.04,
            Step::Set => 0.10,
            Step::Ground => 0.33,
            Step::Units => 0.61,
            Step::Features => 0.91,
            Step::Ready | Step::Staged => 1.0,
        };
        match (work, self) {
            (Work::Battle, _) | (_, Step::Staged) => battle,
            (Work::Menus, _) => battle * 0.95,
            (Work::Start, Step::Begun) => 0.0,
            (Work::Start, Step::Graphics) => 0.35,
            (Work::Start, _) => ASSETS + (0.97 - ASSETS) * battle,
        }
    }

    /// The next step `work` takes that has any of it to do.
    fn next(self, work: Work) -> Step {
        STEPS.into_iter().find(|s| *s > self && s.share(work) > self.share(work)).unwrap_or(Step::Staged)
    }
}

struct Progress {
    work: Work,
    step: Step,
    since: Instant,
    /// How long the steps so far have taken, of the work they come to: how fast this computer is.
    began: Instant,
}

static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);

fn progress() -> MutexGuard<'static, Option<Progress>> {
    PROGRESS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `work` begins: nothing of it is done yet.
pub fn begin(work: Work) {
    let now = Instant::now();
    *progress() = Some(Progress { work, step: Step::Begun, since: now, began: now });
}

/// The loading has done `step`.
pub fn reached(step: Step) {
    let mut progress = progress();
    // (A battle made while nothing loads, for a picture or a test, is nobody's to follow.)
    let Some(p) = progress.as_mut() else { return };
    let now = Instant::now();
    log::debug!("{:?} loading: {step:?} after {:.0} ms, {:.0} ms in all", p.work, (now - p.since).as_secs_f32() * 1000.0, (now - p.began).as_secs_f32() * 1000.0);
    (p.step, p.since) = (step.max(p.step), now);
}

/// The game starts, and has yet to have what draws it from the graphics card's driver: seconds, or a minute
/// where the driver compiles every shader (the first time, and after an update).
pub fn waits_for_the_card() -> bool {
    progress().as_ref().is_some_and(|p| p.work == Work::Start && p.step < Step::Graphics)
}

/// How far the loading has come (0..1): through the step it is at by the time that takes, going by
/// those before it, never past its end.
pub fn come() -> f32 {
    progress().as_ref().map_or(0.0, |p| along(p.work, p.step, p.since.elapsed(), p.since - p.began))
}

/// [`come`], `since` into the step after `step`, which was done `took` after the start.
fn along(work: Work, step: Step, since: Duration, took: Duration) -> f32 {
    let (from, to) = (step.share(work), step.next(work).share(work));
    // (The whole takes about so long, going by what is done; the first steps are too few to go by.)
    let first = if work == Work::Start { 1.8 } else { 0.6 };
    let whole = if from >= 0.2 { took.as_secs_f32() / from } else { first }.clamp(0.25, 60.0);
    let through = since.as_secs_f32() / ((to - from) * whole).max(1e-3);
    // (Quick to begin with, slower and slower towards a step's end that does not come.)
    from + (to - from) * (1.0 - (-1.6 * through).exp()) * 0.96
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKS: [Work; 3] = [Work::Start, Work::Battle, Work::Menus];

    /// Through each step the light goes on, and never past its end until the work is done.
    #[test]
    fn the_light_creeps_through_a_step_and_waits_at_its_end() {
        for (work, step) in WORKS.into_iter().flat_map(|w| STEPS.map(|s| (w, s))) {
            let (from, next) = (step.share(work), step.next(work));
            assert!(from <= next.share(work) && step <= next, "{work:?}, {step:?}");
            let mut last = from;
            for tenth in 0..400 {
                let at = along(work, step, Duration::from_millis(tenth * 25), Duration::from_millis(200));
                assert!(at >= last - 1e-6, "{work:?}, {step:?}: it never goes back");
                assert!(at <= next.share(work) + 1e-6, "{work:?}, {step:?}: nor past the work done");
                last = at;
            }
            if from < 1.0 {
                assert!(last > from + (next.share(work) - from) * 0.9, "{work:?}, {step:?}: near its end after ten seconds: {last}");
            }
        }
        for work in WORKS {
            assert_eq!(Step::Begun.share(work), 0.0);
            assert_eq!(along(work, Step::Staged, Duration::ZERO, Duration::from_secs(1)), 1.0);
        }
        assert_eq!(along(Work::Battle, Step::Ready, Duration::ZERO, Duration::from_secs(1)), 1.0);
        // (A battle's first step waits for its map, not for the game's own pipelines.)
        assert_eq!((Step::Begun.next(Work::Battle), Step::Begun.next(Work::Start)), (Step::Read, Step::Graphics));
    }

    /// A slow computer's light takes as long as its work does: a step's pace is that of the ones
    /// before it.
    #[test]
    fn a_slow_computers_light_goes_slowly() {
        let (quick, slow) = (Duration::from_millis(300), Duration::from_secs(12));
        let at = Duration::from_millis(250);
        for work in WORKS {
            assert!(along(work, Step::Ground, at, quick) > along(work, Step::Ground, at, slow) + 0.02, "{work:?}");
        }
    }
}
