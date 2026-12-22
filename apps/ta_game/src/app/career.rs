//! The career written while the battle goes on. A checkpoint reads the career's whole ledger, checks
//! it, adds what the battle has done since the last one and writes it back, flushed to the disk: a
//! fifth of a second for four hundred battles, which the battle used to stand still for every thirty
//! seconds. A worker does it now ([`Writer`]), one job at a time, and the battle takes in what came
//! of it at the frame it is back: the career, the XP, the notices of ranks and achievements.
//!
//! It is waited for only where something would be lost or missing without it: the battle being left
//! or the game closed (what is being written, then what has happened since: `now`), and the result's
//! debrief coming up, which says what the battle did for the career. A job says which battle and
//! whose career it is of, so that what comes back never counts for another's; the ledger's own marks
//! (`ProfileStore::award_match`) see that nothing is ever counted twice.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

use ta_config::profiles::{Award, ProfileStore, Voided};

use super::*;
use crate::profile_progress::Checkpoint;

/// How long after a battle is decided the result's debrief may count on the career being written:
/// it rises a moment later (`result::draw`).
const DEBRIEF: Duration = Duration::from_millis(1100);

/// What the worker is asked to write, and to whose career.
enum Job {
    Checkpoint { profile: String, checkpoint: Checkpoint },
    /// Cheats were used in a battle: what it gave is taken back.
    Void { profile: String, match_id: String },
}

/// What came of a job.
enum Done {
    Saved { profile: String, checkpoint: Checkpoint, result: std::io::Result<Award> },
    Voided { profile: String, match_id: String, result: std::io::Result<Voided> },
    /// The worker is gone, its job with it: the next one says all that one did, and more.
    Lost,
}

/// Does `job` with the store at `root` (kept open from one job to the next: it keeps the ledger).
fn work(store: &mut Option<ProfileStore>, root: &Path, job: Job) -> Done {
    let mut open = || -> std::io::Result<ProfileStore> {
        if store.is_none() {
            *store = Some(ProfileStore::open(root)?);
        }
        store.clone().ok_or_else(|| std::io::Error::other("no profiles"))
    };
    match job {
        Job::Checkpoint { profile, checkpoint } => {
            let started = Instant::now();
            let result = open().and_then(|store| checkpoint.write(&store, &profile));
            log::debug!("the checkpoint of tick {} written in {:.0} ms", checkpoint.tick, started.elapsed().as_secs_f64() * 1000.0);
            Done::Saved { profile, checkpoint, result }
        }
        Job::Void { profile, match_id } => {
            let result = open().and_then(|store| store.void_match(&profile, &match_id));
            Done::Voided { profile, match_id, result }
        }
    }
}

/// The worker that writes the career, and the one job it may have in hand. It is started at the
/// first job, and dropping this waits for the job in hand.
pub(super) struct Writer {
    root: PathBuf,
    worker: Option<Worker>,
    /// When the job in hand was given to it.
    since: Option<Instant>,
}

struct Worker {
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    fn start(root: PathBuf) -> std::io::Result<Worker> {
        let (jobs, todo) = channel::<Job>();
        let (finished, done) = channel();
        let thread = std::thread::Builder::new().name("career".into()).spawn(move || {
            let mut store = None;
            for job in todo {
                if finished.send(work(&mut store, &root, job)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Worker { jobs: Some(jobs), done, thread: Some(thread) })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // (No more jobs: it ends once the one in hand is written.)
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

impl Writer {
    /// For the careers kept in the profiles at `root`.
    pub(super) fn new(root: PathBuf) -> Writer {
        Writer { root, worker: None, since: None }
    }

    /// Whether a job is with the worker: the next one waits for it.
    fn busy(&self) -> bool {
        self.since.is_some()
    }

    /// Whether a job has been with the worker for `time` or longer.
    fn waited(&self, time: Duration) -> bool {
        self.since.is_some_and(|since| since.elapsed() >= time)
    }

    /// Gives the worker a job (none is in hand: [`Writer::busy`]).
    fn send(&mut self, job: Job) {
        debug_assert!(!self.busy(), "one job at a time");
        if self.worker.is_none() {
            self.worker = Worker::start(self.root.clone()).map_err(|e| log::warn!("the career's worker could not start: {e}")).ok();
        }
        // (Without a worker the job is lost, and says so: `take`.)
        if let Some(jobs) = self.worker.as_ref().and_then(|w| w.jobs.as_ref()) {
            jobs.send(job).ok();
        }
        self.since = Some(Instant::now());
    }

    /// What came of the job in hand, once it is done; `wait`: waiting for it. None with no job in
    /// hand, or not done yet.
    fn take(&mut self, wait: bool) -> Option<Done> {
        self.since?;
        let done = match self.worker.as_ref().map(|w| if wait { w.done.recv().map_err(|_| TryRecvError::Disconnected) } else { w.done.try_recv() }) {
            Some(Ok(done)) => done,
            Some(Err(TryRecvError::Empty)) => return None,
            Some(Err(TryRecvError::Disconnected)) | None => {
                self.worker = None;
                Done::Lost
            }
        };
        self.since = None;
        Some(done)
    }
}

impl State {
    /// The battle's progress written to the career when it is due: every thirty seconds, as a
    /// result or an achievement comes, and with `now` (the battle left, the game closed) at once and
    /// waited for. A cumulative ledger makes checkpoints, save reloads and process retries
    /// idempotent. Only presentation statistics are observed; simulation and multiplayer stay
    /// unchanged.
    pub(super) fn checkpoint_profile(&mut self, now: bool) {
        self.take_in_career(now);
        if !self.profile_eligible || self.profile_editor.is_some() || self.screen != Screen::Playing || self.game.spectator && !self.game.profile_progress.has_completed() || self.game.staged || self.game.playback.is_some() || self.reel.is_some() {
            return;
        }
        self.game.profile_progress.disqualified |= self.game.cheated();
        if self.game.profile_progress.disqualified {
            // (Cheats: what the battle had earned is taken back, the once.)
            if !self.game.profile_progress.voided && (now || self.game.profile_progress.void_due()) && !self.career_writer.busy() {
                match &self.profile {
                    Some(profile) => {
                        self.career_writer.send(Job::Void { profile: profile.id.clone(), match_id: self.game.profile_progress.id.clone() });
                        self.take_in_career(now);
                    }
                    None => self.game.profile_progress.voided = true,
                }
            }
            return;
        }
        if self.game.sim.tick < self.game.profile_progress.resume_at_tick { return; }
        let Some(profile) = self.profile.as_ref().map(|p| p.id.clone()) else { return };
        let finished = self.game.outcome.is_some();
        // (Captured as it comes, whether or not the worker is free for it.)
        if self.game.profile_progress.needs_snapshot(finished) {
            let counters = self.game.profile_progress.counters(&self.game);
            self.game.profile_progress.snapshot(&counters);
        }
        // Between checkpoints, a look ahead once a second of battle: an achievement earned this
        // moment is saved, and pictured, now rather than at the next checkpoint (as soon as the
        // worker is free for it).
        if !now && !finished && !self.game.profile_progress.needs_baseline && self.game.sim.tick >= self.unlock_look_tick {
            self.unlock_look_tick = self.game.sim.tick + 30;
            let counters = self.game.profile_progress.counters(&self.game);
            let saved = self.game.profile_progress.saved_counters.clone().unwrap_or_default();
            let context = crate::profile_progress::context(&self.game);
            let ahead = self.career.with_progress(&saved, &counters, &context, self.game.profile_progress.full_match());
            for achievement in ahead.pending() {
                self.unlock_due |= self.unlock_looked.insert(achievement.id);
            }
        }
        if self.career_writer.busy() || !self.game.profile_progress.due(self.game.sim.tick, finished, now || self.unlock_due) { return; }
        self.unlock_due = false;
        let started = Instant::now();
        let counters = self.game.profile_progress.counters(&self.game);
        let checkpoint = self.game.profile_progress.checkpoint(self.game.sim.tick, counters, crate::profile_progress::context(&self.game));
        let gathered = started.elapsed().as_secs_f64() * 1000.0;
        self.career_writer.send(Job::Checkpoint { profile, checkpoint });
        // (`RUST_LOG=ta_reborn::app::career=debug`: what a checkpoint costs, on the battle's frame and off it.)
        log::debug!("a checkpoint at tick {}: gathered in {gathered:.2} ms, handed over in {:.2} ms", self.game.sim.tick, started.elapsed().as_secs_f64() * 1000.0 - gathered);
        self.take_in_career(now);
    }

    /// The result's debrief says what the battle did for the career: the last of it is written by
    /// the time it rises (with reduced motion it is up at once), or waited for. It is written long
    /// before, but on a disk that is slow just then.
    pub(super) fn career_for_the_result(&mut self) {
        let by = if ta_ui::motion::still(&self.egui.ctx) { Duration::ZERO } else { DEBRIEF };
        if self.screen == Screen::Playing && self.game.outcome.is_some() && self.career_writer.waited(by) {
            self.take_in_career(true);
            // (That one was of a moment before the end: the end's own.)
            self.checkpoint_profile(false);
            self.take_in_career(true);
        }
    }

    /// What the worker has written since the last frame (`wait`: what it is writing, waited for),
    /// taken in: the career, and what this battle has earned, with its notices.
    fn take_in_career(&mut self, wait: bool) {
        let Some(done) = self.career_writer.take(wait) else { return };
        let (profile, match_id) = match &done {
            Done::Saved { profile, checkpoint, .. } => (profile.as_str(), checkpoint.match_id.as_str()),
            Done::Voided { profile, match_id, .. } => (profile.as_str(), match_id.as_str()),
            Done::Lost => {
                log::warn!("the career's worker stopped: its checkpoint is made again");
                self.game.profile_progress.retry_after();
                return;
            }
        };
        // (Another commander's by now, or a battle's that is over: it is written, and that is all.)
        let ours = self.profile.as_ref().is_some_and(|p| p.id == profile);
        let this_battle = ours && self.game.profile_progress.id == match_id;
        match done {
            Done::Saved { checkpoint, result: Ok(mut award), .. } => {
                if ours { self.career = std::mem::take(&mut award.career); }
                if this_battle { self.battle_saved(checkpoint, award); }
            }
            Done::Voided { result: Ok(mut voided), .. } => {
                if ours { self.career = std::mem::take(&mut voided.career); }
                if this_battle { self.battle_voided(voided); }
            }
            Done::Saved { result: Err(error), .. } => {
                log::warn!("could not checkpoint player career: {error}");
                // Retry on the next interval, without dropping a failed import baseline.
                if this_battle { self.game.profile_progress.retry_after(); }
            }
            Done::Voided { result: Err(error), .. } => {
                log::warn!("could not take back the battle's career progress: {error}");
                if this_battle { self.game.profile_progress.retry_after(); }
            }
            Done::Lost => {}
        }
    }

    /// A checkpoint of this battle is in the career: what it earned, told.
    fn battle_saved(&mut self, checkpoint: Checkpoint, award: Award) {
        self.match_xp = self.match_xp.saturating_add(award.xp);
        self.game.profile_progress.saved(checkpoint);
        // (Cheats used while it was being written: all of it is about to be taken back.)
        if self.game.profile_progress.disqualified { return; }
        if award.new_rank.level > award.old_rank.level {
            self.game.message(ta_ui::i18n::tf("Promoted to rank {rank}", &[("rank", &award.new_rank.level)]));
        }
        for id in &award.achievements {
            if let Some(achievement) = ta_config::achievements::find(id) {
                self.game.message(ta_ui::i18n::tf("Achievement unlocked: {achievement}", &[("achievement", &ta_ui::i18n::t(achievement.name))]));
            }
        }
        self.achievement_toasts.push(&award.achievements, &award.earlier);
        // (A new title or a service star: the notice of a promotion, after the achievements.)
        if (award.new_rank.grade, award.new_rank.stars) > (award.old_rank.grade, award.old_rank.stars) {
            self.achievement_toasts.push_promotion(award.new_rank);
        }
        let moment: Vec<String> = award.achievements.iter().filter(|id| !award.earlier.contains(id)).cloned().collect();
        if !moment.is_empty() { self.unlock_picture.get_or_insert_with(Vec::new).extend(moment); }
        self.battle_achievements.extend(award.achievements.iter().cloned());
        self.battle_achievement_xp = self.battle_achievement_xp.saturating_add(award.achievement_xp);
        if let Some(xp_before) = self.battle_start_xp {
            self.game.career_record = Some(ta_ui::profiles::BattleRecord {
                xp_before, xp_now: self.career.total_xp(), battle_xp: self.match_xp,
                breakdown: self.game.profile_progress.full_match().then_some(award.breakdown),
                achievements: self.battle_achievements.clone(), achievement_xp: self.battle_achievement_xp, voided: false,
            });
        }
    }

    /// Cheats were used: what this battle earned is taken back from the career, and it earns
    /// nothing more (`ProfileStore::void_match`); the player is told, and the result's record
    /// says so.
    fn battle_voided(&mut self, voided: Voided) {
        self.game.profile_progress.voided = true;
        self.match_xp = 0;
        self.battle_achievements.clear();
        self.battle_achievement_xp = 0;
        self.unlock_picture = None;
        let now = self.career.total_xp();
        self.game.career_record = Some(ta_ui::profiles::BattleRecord { xp_before: now, xp_now: now, voided: true, ..Default::default() });
        self.game.message(if voided.xp > 0 || !voided.achievements.is_empty() {
            ta_ui::i18n::t("Cheats used: what this battle earned is taken back, and it earns no XP or achievements")
        } else {
            ta_ui::i18n::t("Cheats used: this battle earns no XP or achievements")
        });
    }

    /// The picture of the moment an achievement was earned: the battle as the camera sees it,
    /// without the interface, at the window's size (the scene's own targets, no resizing),
    /// brought down and kept as a JPEG in the profile's `achievements` folder on a worker.
    pub(super) fn take_unlock_picture(&mut self) {
        let Some(ids) = self.unlock_picture.take() else { return };
        let Some(profile) = self.profile.as_ref().map(|p| p.id.clone()) else { return };
        if self.screen != Screen::Playing { return; }
        let size = self.window.inner_size();
        let scale = self.renderer.render_scale();
        let (w, h) = (((size.width as f32 * scale).round() as u32).max(1), ((size.height as f32 * scale).round() as u32).max(1));
        let Some(shot) = self.renderer.render_image(&self.camera, w, h) else {
            log::warn!("could not draw the picture of an achievement");
            return;
        };
        std::thread::spawn(move || {
            let result = crate::profile_progress::unlock_picture(&shot.rgba, shot.width, shot.height)
                .and_then(|jpeg| ProfileStore::open(ta_config::config_dir())
                    .and_then(|store| store.save_achievement_picture(&profile, &ids, &jpeg)).map_err(|e| e.to_string()));
            if let Err(error) = result { log::warn!("could not keep the picture of an achievement: {error}"); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::profiles::{Allegiance, MatchContext, MatchCounters};

    /// A folder of profiles with one commander in it, gone with the test.
    struct Rig { root: PathBuf, store: ProfileStore, profile: String }

    impl Rig {
        fn new() -> Rig {
            let root = std::env::temp_dir().join(format!("ta-career-writer-{}", ta_config::profiles::new_id()));
            let store = ProfileStore::open(root.clone()).unwrap();
            let profile = store.create("Commander", Allegiance::Arm, None, &ta_config::Config::default()).unwrap().id;
            Rig { root, store, profile }
        }

        fn job(&self, progress: &crate::profile_progress::MatchProgress, tick: u64, kills: u64, finished: bool) -> Job {
            let counters = MatchCounters { played_seconds: tick / 30, kills, finished, won: finished, ..Default::default() };
            Job::Checkpoint { profile: self.profile.clone(), checkpoint: progress.checkpoint(tick, counters, MatchContext { map: "Coast To Coast".into(), ..Default::default() }) }
        }
    }

    impl Drop for Rig { fn drop(&mut self) { std::fs::remove_dir_all(&self.root).ok(); } }

    fn saved(done: Option<Done>) -> (Checkpoint, Award) {
        match done {
            Some(Done::Saved { checkpoint, result, .. }) => (checkpoint, result.unwrap()),
            _ => panic!("no checkpoint came back"),
        }
    }

    /// One job at a time, taken in when it is back; the outcome that came while one was being
    /// written goes after it, and is written the once.
    #[test]
    fn a_battle_that_ends_while_a_checkpoint_is_written_is_written_whole_and_once() {
        let rig = Rig::new();
        let mut writer = Writer::new(rig.root.clone());
        let mut battle = crate::profile_progress::MatchProgress::default();
        assert!(writer.take(true).is_none(), "nothing in hand: nothing to wait for");
        writer.send(rig.job(&battle, 900, 3, false));
        assert!(writer.busy() && !writer.waited(Duration::from_secs(60)));
        // The end comes meanwhile.
        battle.snapshot(&MatchCounters { played_seconds: 31, kills: 5, finished: true, won: true, ..Default::default() });
        let (checkpoint, first) = saved(writer.take(true));
        assert!(!writer.busy());
        assert_eq!((checkpoint.tick, first.career.kills, first.career.wins), (900, 3, 0));
        battle.saved(checkpoint);
        assert!(battle.due(931, true, false), "the outcome is still owed");
        writer.send(rig.job(&battle, 931, 70, true));
        let (checkpoint, last) = saved(writer.take(true));
        battle.saved(checkpoint);
        assert_eq!((last.career.kills, last.career.wins, last.career.matches_finished), (5, 1, 1), "the first result, not what the battle came to since");
        assert!(!battle.due(931, true, true), "and never again");
        assert_eq!(last.career, rig.store.career(&rig.profile).unwrap(), "the career it hands back is the one on the disk");
    }

    /// What the launcher writes between two of the battle's checkpoints is kept, and a battle after
    /// another is its own: each result says which battle it is of.
    #[test]
    fn checkpoints_of_two_battles_and_of_others_never_mix() {
        let rig = Rig::new();
        let mut writer = Writer::new(rig.root.clone());
        let (first, second) = (crate::profile_progress::MatchProgress::default(), crate::profile_progress::MatchProgress::default());
        writer.send(rig.job(&first, 900, 4, false));
        let (one, _) = saved(writer.take(true));
        // (Another program: a battle of its own, between the two.)
        rig.store.award(&rig.profile, "elsewhere", &MatchCounters { kills: 10, finished: true, ..Default::default() }).unwrap();
        writer.send(rig.job(&second, 900, 6, false));
        let (two, award) = saved(writer.take(true));
        assert_eq!((one.match_id.as_str(), two.match_id.as_str()), (first.id.as_str(), second.id.as_str()));
        assert_eq!(award.career.kills, 20);
        writer.send(Job::Void { profile: rig.profile.clone(), match_id: first.id.clone() });
        let Some(Done::Voided { match_id, result, .. }) = writer.take(true) else { panic!("the first battle was not taken back") };
        assert_eq!((match_id, result.unwrap().career.kills), (first.id, 16));
        assert_eq!(rig.store.career(&rig.profile).unwrap().kills, 16);
    }

    /// Dropped (the game closing) with a job in hand, it is written first; a worker that is gone
    /// says so rather than keeping the game waiting, and the next job has a worker again.
    #[test]
    fn a_job_in_hand_is_never_left_behind() {
        let rig = Rig::new();
        let battle = crate::profile_progress::MatchProgress::default();
        let mut writer = Writer::new(rig.root.clone());
        writer.send(rig.job(&battle, 900, 2, false));
        drop(writer);
        assert_eq!(rig.store.career(&rig.profile).unwrap().kills, 2);
        // (A worker whose thread has ended: nothing will come back from it.)
        let mut writer = Writer::new(rig.root.clone());
        let (jobs, todo) = channel();
        let (_, done) = channel();
        drop(todo);
        writer.worker = Some(Worker { jobs: Some(jobs), done, thread: None });
        writer.send(rig.job(&battle, 1800, 3, false));
        assert!(matches!(writer.take(true), Some(Done::Lost)) && !writer.busy());
        writer.send(rig.job(&battle, 1800, 3, false));
        assert_eq!(saved(writer.take(true)).1.career.kills, 3);
    }

    /// A failed write comes back as one, the checkpoint with it, and leaves the file as it was.
    #[test]
    fn a_failed_write_says_so_and_leaves_the_file_alone() {
        let rig = Rig::new();
        let battle = crate::profile_progress::MatchProgress::default();
        let ledger = rig.store.data_dir(&rig.profile).unwrap().join("career.toml");
        std::fs::write(&ledger, "invalid = [").unwrap();
        let mut writer = Writer::new(rig.root.clone());
        writer.send(rig.job(&battle, 900, 2, false));
        assert!(matches!(writer.take(true), Some(Done::Saved { result: Err(_), .. })));
        assert_eq!(std::fs::read_to_string(&ledger).unwrap(), "invalid = [");
        std::fs::remove_file(&ledger).unwrap();
        writer.send(rig.job(&battle, 900, 2, false));
        assert_eq!(saved(writer.take(true)).1.career.kills, 2);
    }
}
