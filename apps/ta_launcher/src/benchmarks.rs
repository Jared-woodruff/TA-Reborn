//! The benchmark's reports: the game writes one per run (`ta-reborn --benchmark <file>`) into
//! `<settings>/benchmarks`, each scene's picture in a folder beside it, where the Benchmark page
//! reads them.

use std::path::{Path, PathBuf};

use ta_config::Graphics;
use ta_config::benchmark::{Mode, Recommendation, Report, Stats, LEVELS, pictures_dir};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Earlier runs kept (the oldest beyond them are deleted as a new one comes); and stress tests.
const KEPT: usize = 40;
const TESTS_KEPT: usize = 10;
/// A normal five-minute report is a few hundred KiB. Bound corrupt/shared reports before
/// allocating or constructing charts on the launcher thread.
const MAX_REPORT_BYTES: u64 = 4 << 20;
/// A scene's picture: a few tens of KiB; nothing bigger is read.
const MAX_PICTURE_BYTES: u64 = 2 << 20;
const MAX_SAMPLES: usize = 14_400;
static NEXT_REPORT: AtomicU64 = AtomicU64::new(0);

/// The runs there are, and the one under way.
#[derive(Default)]
pub struct Benchmarks {
    pub dir: PathBuf,
    /// The reports, newest first: (file, report).
    pub runs: Vec<(PathBuf, Report)>,
    /// The stress tests, newest first: apart from the runs, which have a score.
    pub tests: Vec<(PathBuf, Report)>,
    /// The run shown (an index into `runs`).
    pub shown: usize,
    /// The run under way: where its report is to come, and how long a run it is.
    pub running: Option<PathBuf>,
    pub running_mode: Mode,
    /// The last run ended without a report: why.
    pub stopped: Option<String>,
    /// The last run asked for did not start at all (`stopped` says why).
    pub not_started: bool,
    /// The settings as they were before the last APPLY, and as it left them: UNDO puts them back
    /// while they are still as it left them (the next change, here or in the game, ends it).
    undo: Option<Undo>,
    /// The scenes' pictures of the run the page shows; those of a run under way; and one of each of the runs
    /// in the page's list, small.
    pub pictures: Pictures,
    pub coming: Pictures,
    pub glimpses: Pictures,
    /// A run that came in since: its page tells it once. And whether a stress test did.
    pub scored: Option<PathBuf>,
    pub tested: bool,
}

/// The settings APPLY changed (the graphics, the unit limit): as they were, and as it left them.
#[derive(Clone)]
struct Undo {
    before: (Graphics, u32),
    after: (Graphics, u32),
}

/// What a recommendation sets ([`Recommendation::apply`]): the graphics level and its options,
/// vertical sync, and the unit limit.
fn recommended_part(g: &Graphics, limit: u32) -> impl PartialEq {
    ((g.preset, g.vsync, limit), (g.msaa, g.shadows, g.effects, g.render_scale.to_bits()), (g.bloom, g.weather, g.cloud_shadows, g.hd_surfaces, g.trees_3d, g.ambient_occlusion, g.heat_haze, g.water_reflections))
}

/// Why a report's settings are not for this computer as it is now.
#[derive(Clone, Debug, PartialEq)]
pub enum Stale {
    /// They were measured on another graphics card (its name).
    Card(String),
    /// In another version of TA Reborn (its version).
    Version(String),
}

/// Whether `report`'s settings are for this computer now: the graphics card the game last started
/// on (`gpu`; any where it is not known yet) and this version of TA Reborn.
pub fn stale(report: &Report, gpu: &str) -> Option<Stale> {
    let (theirs, ours) = (report.system.gpu.trim(), gpu.trim());
    if !theirs.is_empty() && !ours.is_empty() && !theirs.eq_ignore_ascii_case(ours) {
        return Some(Stale::Card(theirs.to_string()));
    }
    (report.version != env!("CARGO_PKG_VERSION")).then(|| Stale::Version(report.version.clone()))
}

impl Benchmarks {
    /// The reports in `<settings_dir>/benchmarks`.
    pub fn scan(settings_dir: &Path) -> Benchmarks {
        let dir = settings_dir.join("benchmarks");
        let (mut runs, mut tests): (Vec<(PathBuf, Report)>, Vec<(PathBuf, Report)>) = Default::default();
        for path in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"))
                && let Some(report) = read(&path)
            {
                let (kept, most) = if report.mode == Mode::Stress { (&mut tests, TESTS_KEPT) } else { (&mut runs, KEPT) };
                kept.push((path, report));
                kept.sort_by(|a, b| b.1.when.cmp(&a.1.when).then_with(|| b.0.cmp(&a.0)));
                // Keep startup memory bounded even when many reports were copied here.
                kept.truncate(most);
            }
        }
        Benchmarks { dir, runs, tests, ..Default::default() }
    }

    /// The report shown.
    pub fn report(&self) -> Option<&Report> {
        self.runs.get(self.shown).map(|(_, r)| r)
    }

    /// The selected report's file, for opening exactly the run shown on the page.
    pub fn report_path(&self) -> Option<&Path> {
        self.runs.get(self.shown).map(|(path, _)| path.as_path())
    }

    /// The newest run of this computer as it is now (the graphics card `gpu`, this version) that
    /// recommends settings: its file, its report and its recommendation.
    pub fn latest_for(&self, gpu: &str) -> Option<(&Path, &Report, Recommendation)> {
        self.runs.iter().find_map(|(path, report)| {
            let rec = recommendation(report).filter(|_| stale(report, gpu).is_none())?;
            Some((path.as_path(), report, rec))
        })
    }

    /// The last run like the one at `index` before it, at the same version, content and size: against it a
    /// change of driver, settings or computer shows.
    pub fn before(&self, index: usize) -> Option<&Report> {
        self.before_at(index).map(|k| &self.runs[k].1)
    }

    /// Which of the runs [`Benchmarks::before`] is.
    pub fn before_at(&self, index: usize) -> Option<usize> {
        let (_, run) = self.runs.get(index)?;
        (index + 1..self.runs.len()).find(|&k| alike(run, &self.runs[k].1))
    }

    /// The newest stress test of this computer as it is now (the graphics card `gpu`; any where it is not known yet).
    pub fn stress_of(&self, gpu: &str) -> Option<&Report> {
        self.tests.iter().map(|(_, report)| report).find(|report| !matches!(stale(report, gpu), Some(Stale::Card(_))))
    }

    /// Whether the run at `index` scored more than every other run like it, of which there is one at least.
    pub fn best(&self, index: usize) -> bool {
        let Some((_, run)) = self.runs.get(index) else { return false };
        let score = run.scores().overall;
        let mut others = self.runs.iter().enumerate().filter(|(k, (_, other))| *k != index && alike(run, other)).map(|(_, (_, other))| other.scores().overall).peekable();
        others.peek().is_some() && others.all(|other| other < score)
    }

    /// The run of the report `file`, if it is one of those kept.
    pub fn run(&self, file: &Path) -> Option<&Report> {
        self.runs.iter().find(|(path, _)| path == file).map(|(_, report)| report)
    }

    /// APPLY: `rec` put into the graphics `g` and the unit limit `limit`, those before kept for
    /// UNDO. Whether anything changed.
    pub fn apply(&mut self, rec: &Recommendation, g: &mut Graphics, limit: &mut u32) -> bool {
        let before = (g.clone(), *limit);
        rec.apply(g, limit);
        if recommended_part(g, *limit) == recommended_part(&before.0, before.1) {
            return false;
        }
        self.undo = Some(Undo { before, after: (g.clone(), *limit) });
        true
    }

    /// The settings UNDO would put back (the graphics, the unit limit), while it can: the settings
    /// `g` and `limit` still as APPLY left them. Anything changed since, it is forgotten.
    pub fn undo_offered(&mut self, g: &Graphics, limit: u32) -> Option<(Graphics, u32)> {
        if self.undo.as_ref().is_some_and(|undo| recommended_part(&undo.after.0, undo.after.1) != recommended_part(g, limit)) {
            self.undo = None;
        }
        self.undo.as_ref().map(|undo| undo.before.clone())
    }

    /// UNDO: what APPLY changed in `g` and `limit` put back as it was. Whether it could be.
    pub fn undo(&mut self, g: &mut Graphics, limit: &mut u32) -> bool {
        let Some((before, before_limit)) = self.undo_offered(g, *limit) else { return false };
        // (Only what APPLY sets: the rest is as it is now, the graphics card the game noted say.)
        (g.preset, g.vsync, g.msaa, g.shadows, g.effects, g.render_scale) = (before.preset, before.vsync, before.msaa, before.shadows, before.effects, before.render_scale);
        (g.bloom, g.weather, g.cloud_shadows, g.hd_surfaces, g.trees_3d) = (before.bloom, before.weather, before.cloud_shadows, before.hd_surfaces, before.trees_3d);
        (g.ambient_occlusion, g.heat_haze, g.water_reflections) = (before.ambient_occlusion, before.heat_haze, before.water_reflections);
        *limit = before_limit;
        self.undo = None;
        true
    }

    /// Where the next run's report goes (named by when it starts).
    pub fn next_file(&self) -> PathBuf {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let sequence = NEXT_REPORT.fetch_add(1, Ordering::Relaxed);
        self.dir.join(format!("benchmark-{now}-{}-{sequence}.json", std::process::id()))
    }

    /// The run under way ended: its report taken in and shown (true), or why there is none.
    pub fn finished(&mut self, why_not: impl FnOnce() -> String) -> bool {
        let Some(file) = self.running.take() else { return false };
        self.not_started = false;
        match read(&file) {
            // (It has no score: it is told of beside the computer.)
            Some(report) if report.mode == Mode::Stress => {
                log::info!("stress test: {:?} of its pace kept in {} rounds: {}", report.steadiness(), report.rounds.len(), file.display());
                self.tests.retain(|(path, _)| path != &file);
                self.tests.insert(0, (file, report));
                (self.tested, self.stopped, self.coming) = (true, None, Pictures::default());
                delete(self.tests.drain(TESTS_KEPT.min(self.tests.len())..));
                true
            }
            Some(report) => {
                log::info!("benchmark: {} (graphics card {}, processor {}, memory {}): {}", report.scores().overall, report.scores().gpu, report.scores().cpu, report.scores().ram, file.display());
                // A repeated completion must not retain a duplicate that pruning can later
                // delete from underneath the selected run.
                self.runs.retain(|(path, _)| path != &file);
                self.scored = Some(file.clone());
                self.pictures = std::mem::take(&mut self.coming);
                self.runs.insert(0, (file, report));
                self.shown = 0;
                self.stopped = None;
                delete(self.runs.drain(KEPT.min(self.runs.len())..));
                true
            }
            None => {
                let why = why_not();
                log::info!("benchmark: no report ({why})");
                // (The pictures a stopped run took go: no report shows them.)
                let _ = std::fs::remove_dir_all(ta_config::benchmark::pictures_dir(&file));
                self.stopped = Some(why);
                false
            }
        }
    }
}

impl Benchmarks {
    /// Whether pictures of runs are still on their way.
    pub fn loading(&self) -> bool {
        self.pictures.loading() || self.coming.loading() || self.glimpses.loading()
    }

    /// The page with their pictures has been left.
    pub fn rest(&mut self) {
        (self.pictures, self.coming, self.glimpses) = Default::default();
    }
}

/// The oldest go, their pictures with them.
fn delete(oldest: impl Iterator<Item = (PathBuf, Report)>) {
    for (path, _) in oldest {
        let _ = std::fs::remove_dir_all(pictures_dir(&path));
        let _ = std::fs::remove_file(path);
    }
}

/// Whether two runs' scores say something against each other.
fn alike(a: &Report, b: &Report) -> bool {
    a.version == b.version && a.content == b.content && (a.width, a.height) == (b.width, b.height)
}

/// Pictures that runs took of their scenes: read on a thread of their own, and let go of with the page. Those
/// of a run under way come one by one, as the game puts them down.
#[derive(Default)]
pub struct Pictures {
    /// Whose they are: a report's file, or the folder of them all.
    of: PathBuf,
    /// Each by what it is asked for as, and since when it has been there (egui's time); none for what was no
    /// picture.
    read: Vec<(String, Option<(egui::TextureHandle, f64)>)>,
    /// Those asked for so far.
    asked: Vec<String>,
    coming: Option<Receiver<(String, Option<egui::ColorImage>)>>,
    /// When a run under way was last looked through for more (egui's time).
    looked: Option<f64>,
}

impl Pictures {
    /// Asks for these pictures `of` a run (or of them all), each by a name, no wider than `most`; and takes in
    /// those that have come. (Each frame of the page that shows them.)
    pub fn want(&mut self, ctx: &egui::Context, of: &Path, most: u32, pictures: impl IntoIterator<Item = (String, PathBuf)>) {
        if self.of != of {
            *self = Pictures { of: of.to_path_buf(), ..Pictures::default() };
        }
        self.take_in(ctx);
        if self.coming.is_some() {
            return;
        }
        let new: Vec<(String, PathBuf)> = pictures.into_iter().filter(|(name, _)| !self.asked.contains(name)).collect();
        if new.is_empty() {
            return;
        }
        self.asked.extend(new.iter().map(|(name, _)| name.clone()));
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("launcher benchmark pictures".into()).spawn(move || {
            for (name, path) in new {
                if tx.send((name, crate::library::read_picture(&path, MAX_PICTURE_BYTES).map(|picture| no_wider(picture, most)))).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        match spawned {
            Ok(_) => self.coming = Some(rx),
            Err(error) => log::warn!("the benchmark's pictures: {error}"),
        }
    }

    /// These pictures, each by a name, read here and now.
    pub fn now(ctx: &egui::Context, pictures: impl IntoIterator<Item = (String, PathBuf)>) -> Pictures {
        let (tx, rx) = channel();
        for (name, path) in pictures {
            let _ = tx.send((name, crate::library::read_picture(&path, MAX_PICTURE_BYTES)));
        }
        drop(tx);
        let mut read = Pictures { coming: Some(rx), ..Pictures::default() };
        read.take_in(ctx);
        read
    }

    /// The pictures the run under way has put down so far, looked for once a second.
    pub fn look(&mut self, ctx: &egui::Context, file: &Path) {
        const EVERY: f64 = 1.0;
        let now = ctx.input(|i| i.time);
        if self.of == file && self.looked.is_some_and(|looked| now - looked < EVERY) {
            self.take_in(ctx);
            return;
        }
        // (Not one the game is still writing: it would be taken for none.)
        let whole = |path: &Path| path.metadata().and_then(|data| data.modified()).is_ok_and(|written| written.elapsed().is_ok_and(|age| age.as_secs_f64() >= EVERY));
        let there = ta_ui::benchmark::SCENES.iter().map(|scene| (scene.id.to_string(), pictures_dir(file).join(format!("{}.jpg", scene.id)))).filter(|(_, path)| whole(path));
        self.want(ctx, file, u32::MAX, there);
        self.looked = Some(now);
    }

    fn take_in(&mut self, ctx: &egui::Context) {
        while let Some(rx) = &self.coming {
            match rx.try_recv() {
                Ok((name, image)) => {
                    // (Mipmapped: each is shown at a tenth of its size as well.)
                    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
                    let picture = image.map(|image| (ctx.load_texture(format!("benchmark {name}"), image, options), ctx.input(|i| i.time)));
                    self.read.push((name, picture));
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.coming = None,
            }
        }
    }

    /// The picture asked for as `name`, and since when it has been there (egui's time), once it is.
    pub fn picture(&self, name: &str) -> Option<(&egui::TextureHandle, f64)> {
        self.read.iter().find(|(read, _)| read == name)?.1.as_ref().map(|(picture, since)| (picture, *since))
    }

    /// Whether some are still to come.
    pub fn loading(&self) -> bool {
        self.coming.is_some()
    }
}

/// `picture`, made smaller where it is wider than `most`.
fn no_wider(picture: egui::ColorImage, most: u32) -> egui::ColorImage {
    let [width, height] = picture.size.map(|side| side as u32);
    if width <= most {
        return picture;
    }
    let Some(pixels) = image::RgbaImage::from_raw(width, height, picture.as_raw().to_vec()) else { return picture };
    let small = image::imageops::thumbnail(&pixels, most, (height * most / width).max(1));
    egui::ColorImage::from_rgba_premultiplied([small.width() as usize, small.height() as usize], small.as_raw())
}

/// A report, if the file holds one.
pub fn read(path: &Path) -> Option<Report> {
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_REPORT_BYTES { return None; }
    let mut text = String::new();
    file.take(MAX_REPORT_BYTES + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > MAX_REPORT_BYTES { return None; }
    match serde_json::from_str::<Report>(&text) {
        Ok(report) if valid(&report) => Some(report),
        Ok(_) => None,
        Err(e) => {
            log::warn!("{}: not a benchmark report: {e}", path.display());
            None
        }
    }
}

/// Scores remain viewable for older/partial reports, but settings are actionable only
/// after every preset has a measured result. Missing data must never recommend Low/50%.
pub fn recommendation(report: &Report) -> Option<Recommendation> {
    LEVELS.iter().all(|&level| report.level(level).is_some_and(|run|
        run.stats.frames > 0 && run.stats.fps > 0.0 && run.stats.low1 > 0.0))
        .then(|| report.recommend())
}

fn valid(report: &Report) -> bool {
    let bounded = |value: f32| value.is_finite() && (0.0..=1e9).contains(&value);
    let stats = |s: &Stats| [s.fps, s.low1, s.low01, s.frame_ms, s.frame_p99, s.frame_p50, s.frame_p90,
        s.cpu_ms, s.gpu_ms, s.tick_ms, s.ticks_per_second, s.sim_ms()].into_iter().all(bounded);
    // (A picture is a file in the report's own folder: nothing that leads out of it.)
    let picture = |name: &str| !name.is_empty() && name.len() <= 64 && name.ends_with(".jpg") && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) && !name.contains("..");
    report.format >= 1 && !report.parts.is_empty() && report.parts.len() <= 256
        && report.levels.len() <= 16 && report.effects.len() <= 16 && report.histogram.len() <= 16 && report.timeline.len() <= MAX_SAMPLES
        && report.effects.iter().all(|run| stats(&run.stats)) && stats(&report.all)
        // (The war's sizes come one after the other, each larger; a stress test has a round every ten seconds.)
        && report.war.len() <= 16 && report.war.iter().all(|size| (1..=1_000_000).contains(&size.units) && stats(&size.stats))
        && report.war.windows(2).all(|two| two[0].units < two[1].units)
        && report.rounds.len() <= 1024 && report.rounds.iter().all(stats)
        && report.parts.iter().all(|part| part.passes.len() <= 32 && part.passes.iter().all(|p| p.pass.len() <= 64 && bounded(p.ms)) && part.picture.as_deref().is_none_or(picture))
        && std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(report.when)).is_some()
        && report.histogram.iter().try_fold(0u32, |sum, count| sum.checked_add(*count)).is_some()
        && report.parts.iter().try_fold(0u32, |sum, part| sum.checked_add(part.stats.frames)).is_some()
        && report.parts.iter().try_fold(0u32, |sum, part| sum.checked_add(part.stats.hitches)).is_some()
        && report.parts.iter().all(|part| bounded(part.start) && bounded(part.seconds) && stats(&part.stats))
        && report.levels.iter().all(|run| stats(&run.stats)) && stats(&report.reference)
        && [report.refresh_hz, report.reference_scale, report.memory.bandwidth_gbs, report.memory.latency_ns,
            report.graphics.render_scale].into_iter().all(bounded)
        && report.timeline.iter().all(|sample| (sample.part as usize) < report.parts.len() && (0.0..=86_400.0).contains(&sample.t)
            && [sample.t, sample.fps, sample.low, sample.cpu_ms, sample.gpu_ms, sample.tick_ms].into_iter().all(bounded))
        && report.timeline.windows(2).all(|pair| pair[0].t <= pair[1].t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::benchmark::{Memory, Part};

    fn report(when: u64) -> Report {
        Report { format: 1, when, parts: vec![Part { id: "sapphire".into(), ..Default::default() }], ..Default::default() }
    }

    /// Reports are read newest first; a run's report is taken in when it ends, and a run with
    /// none is told; the oldest go beyond those kept.
    #[test]
    fn runs_come_and_go() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_bench_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("benchmarks")).unwrap();
        for when in [100, 300, 200] {
            std::fs::write(dir.join("benchmarks").join(format!("benchmark-{when}.json")), serde_json::to_string(&report(when)).unwrap()).unwrap();
        }
        std::fs::write(dir.join("benchmarks").join("broken.json"), "{ nope").unwrap();
        let mut b = Benchmarks::scan(&dir);
        assert_eq!(b.runs.iter().map(|(_, r)| r.when).collect::<Vec<_>>(), [300, 200, 100]);
        // A run that left no report: the pictures it took go.
        b.running = Some(b.dir.join("benchmark-400.json"));
        std::fs::create_dir_all(b.dir.join("benchmark-400")).unwrap();
        std::fs::write(b.dir.join("benchmark-400").join("sapphire.jpg"), b"not shown").unwrap();
        assert!(!b.finished(|| "stopped".into()));
        assert_eq!(b.stopped.as_deref(), Some("stopped"));
        assert!(!b.dir.join("benchmark-400").exists());
        // One that did.
        b.shown = 2;
        assert_eq!(b.report().map(|r| r.when), Some(100));
        assert_eq!(b.report_path(), Some(b.dir.join("benchmark-100.json").as_path()));
        let file = b.dir.join("benchmark-500.json");
        std::fs::write(&file, serde_json::to_string(&report(500)).unwrap()).unwrap();
        b.running = Some(file);
        assert!(b.finished(|| unreachable!()));
        assert_eq!((b.shown, b.report().map(|r| r.when), b.stopped.as_deref()), (0, Some(500), None));
        assert_eq!(b.report_path(), Some(b.dir.join("benchmark-500.json").as_path()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A run is set against the last one before it that it can be compared with, and is the best yet when it
    /// beat all of those there are.
    #[test]
    fn a_run_is_set_against_those_like_it() {
        let run = |when: u64, gpu_ms: f32, version: &str, width: u32| {
            let stats = Stats { frames: 100, fps: 90.0, low1: 60.0, gpu_ms, cpu_ms: 8.0, tick_ms: 15.0, ..Default::default() };
            (PathBuf::from(format!("{when}.json")), Report {
                when, version: version.into(), width, height: 1080, reference_scale: 1.0, tested_msaa: 4, gpu_timed: true, reference: stats,
                memory: Memory { peak_mb: 0, bandwidth_gbs: 39.0, latency_ns: 96.0 },
                parts: vec![Part { id: "war".into(), stats, ..Default::default() }], ..Report::default()
            })
        };
        let runs = vec![run(600, 5.0, "2.0", 1920), run(500, 9.0, "2.0", 1920), run(400, 3.0, "1.9", 1920), run(300, 3.0, "2.0", 2560), run(200, 7.0, "2.0", 1920)];
        let b = Benchmarks { runs, ..Default::default() };
        let score = |k: usize| b.runs[k].1.scores().overall;
        assert!(score(0) > score(4) && score(4) > score(1));
        assert_eq!((0..5).map(|k| b.before(k).map(|run| run.when)).collect::<Vec<_>>(), [Some(500), Some(200), None, None, None]);
        assert_eq!((0..5).map(|k| b.best(k)).collect::<Vec<_>>(), [true, false, false, false, false], "one with none to beat is not the best of them");
        assert!(b.before(9).is_none() && !b.best(9));
    }

    /// A stress test has no score: it is kept by itself, beside the runs, and told of once; that of another
    /// graphics card is not this computer's.
    #[test]
    fn stress_tests_are_kept_by_themselves() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_bench_stress_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("benchmarks")).unwrap();
        let stats = |fps: f32| Stats { frames: 600, fps, low1: fps * 0.8, frame_ms: 1000.0 / fps, ..Default::default() };
        let test = |when: u64, gpu: &str| {
            let mut test = Report { mode: Mode::Stress, rounds: [140.0, 139.0, 120.0].map(stats).to_vec(), ..report(when) };
            test.system.gpu = gpu.into();
            test
        };
        let written = |when: u64, report: &Report| {
            let file = dir.join("benchmarks").join(format!("benchmark-{when}.json"));
            std::fs::write(&file, serde_json::to_string(report).unwrap()).unwrap();
            file
        };
        written(100, &report(100));
        written(200, &test(200, "This GPU"));
        written(300, &test(300, "Another GPU"));
        let mut b = Benchmarks::scan(&dir);
        assert_eq!((b.runs.len(), b.tests.len()), (1, 2));
        assert_eq!(b.report().map(|run| run.when), Some(100), "the newest that has a score");
        assert_eq!(b.stress_of("This GPU").map(|test| test.when), Some(200));
        assert_eq!(b.stress_of("").map(|test| test.when), Some(300), "not known yet: any");
        assert!(b.stress_of("A third").is_none());
        b.running = Some(written(400, &test(400, "This GPU")));
        assert!(b.finished(|| unreachable!()));
        assert!(std::mem::take(&mut b.tested) && b.scored.is_none());
        assert_eq!((b.shown, b.runs.len(), b.stress_of("This GPU").map(|test| test.when)), (0, 1, Some(400)));
        // (The oldest go beyond those kept, and no run with them.)
        for when in 500..500 + TESTS_KEPT as u64 {
            b.running = Some(written(when, &test(when, "This GPU")));
            assert!(b.finished(|| unreachable!()));
        }
        assert_eq!((b.tests.len(), b.runs.len()), (TESTS_KEPT, 1));
        assert!(!dir.join("benchmarks").join("benchmark-200.json").exists() && dir.join("benchmarks").join("benchmark-100.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn painted(path: &Path, width: u32, colour: [u8; 3]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(width, width * 9 / 16, image::Rgb(colour)).save(path).unwrap();
    }

    /// Frames of a page that asks for `pictures` until they have all come.
    fn read_all(ctx: &egui::Context, pictures: &mut Pictures, of: &Path, most: u32, asked: &[(String, PathBuf)]) {
        let start = std::time::Instant::now();
        loop {
            ctx.run_ui(Default::default(), |ui| pictures.want(ui.ctx(), of, most, asked.iter().cloned())).drop_without_applying_deltas();
            if !pictures.loading() {
                return;
            }
            assert!(start.elapsed() < crate::PATIENCE, "they never came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The scenes' pictures come as they were taken, those in the list no wider than they are shown; what is no
    /// picture is none, and is not read again; another run's take their place.
    #[test]
    fn a_runs_pictures_are_read_once() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_bench_pictures_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        painted(&dir.join("one").join("sapphire.jpg"), 640, [200, 30, 30]);
        std::fs::write(dir.join("one").join("winter.jpg"), b"half a pict").unwrap();
        painted(&dir.join("two").join("sapphire.jpg"), 320, [30, 30, 200]);
        let asked = |run: &str| ["sapphire", "winter"].map(|scene| (scene.to_string(), dir.join(run).join(format!("{scene}.jpg"))));
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        read_all(&ctx, &mut pictures, &dir.join("one.json"), u32::MAX, &asked("one"));
        assert_eq!(pictures.picture("sapphire").map(|(picture, _)| picture.size()), Some([640, 360]));
        assert!(pictures.picture("winter").is_none());
        std::fs::remove_dir_all(dir.join("one")).unwrap();
        read_all(&ctx, &mut pictures, &dir.join("one.json"), u32::MAX, &asked("one"));
        assert!(pictures.picture("sapphire").is_some(), "kept, and not read again");
        read_all(&ctx, &mut pictures, &dir.join("two.json"), 160, &asked("two"));
        assert_eq!(pictures.picture("sapphire").map(|(picture, _)| picture.size()), Some([160, 90]));
        assert_eq!(pictures.read.len(), 2, "the other run's are let go of");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A run under way has its pictures come in as the game puts them down, each once it is whole; when it ends
    /// they are the run's, which its page is told of once.
    #[test]
    fn a_run_under_way_shows_its_pictures_as_they_come() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_bench_coming_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("benchmarks")).unwrap();
        let mut b = Benchmarks::scan(&dir);
        let file = b.dir.join("benchmark-1.json");
        b.running = Some(file.clone());
        let written = |scene: &str, ago: u64| {
            let path = pictures_dir(&file).join(format!("{scene}.jpg"));
            painted(&path, 64, [90, 90, 90]);
            std::fs::File::options().write(true).open(path).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(ago)).unwrap();
        };
        let ctx = egui::Context::default();
        let mut now = 0.0;
        let mut look = |b: &mut Benchmarks| {
            now += 2.0;
            for _ in 0..200 {
                ctx.run_ui(egui::RawInput { time: Some(now), ..Default::default() }, |ui| b.coming.look(ui.ctx(), &file)).drop_without_applying_deltas();
                if !b.coming.loading() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        look(&mut b);
        assert!(b.coming.picture("sapphire").is_none());
        written("sapphire", 10);
        written("cockpit", 0);
        look(&mut b);
        assert!(b.coming.picture("sapphire").is_some());
        assert!(b.coming.picture("cockpit").is_none(), "it may be half written yet");
        written("cockpit", 10);
        look(&mut b);
        assert!(b.coming.picture("cockpit").is_some());
        std::fs::write(&file, serde_json::to_string(&report(500)).unwrap()).unwrap();
        assert!(b.finished(|| unreachable!()));
        assert!(b.pictures.picture("sapphire").is_some() && b.coming.picture("sapphire").is_none(), "they stay on the page");
        assert_eq!(b.scored.take(), Some(file));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A run's settings are this computer's while its graphics card is the one the game last
    /// started on (any, before the game has said) and its version this one. UNDO puts back only
    /// what APPLY set, and only while nothing of it changed since.
    #[test]
    fn a_runs_settings_are_this_computers_and_undo_puts_back_only_what_apply_set() {
        use ta_config::benchmark::LevelRun;
        let mut run = report(0);
        run.version = env!("CARGO_PKG_VERSION").into();
        run.system.gpu = "Test GPU".into();
        assert_eq!(stale(&run, ""), None, "not known yet: any");
        assert_eq!(stale(&run, " test gpu "), None);
        assert_eq!(stale(&run, "Another GPU"), Some(Stale::Card("Test GPU".into())));
        run.version = "0.9.0".into();
        assert_eq!(stale(&run, "Test GPU"), Some(Stale::Version("0.9.0".into())));
        run.version = env!("CARGO_PKG_VERSION").into();
        run.levels = LEVELS.iter().zip([200.0, 90.0, 60.0, 50.0]).map(|(&level, fps)| LevelRun { level, stats: Stats { frames: 100, fps, low1: fps * 0.8, ..Default::default() } }).collect();
        let mut b = Benchmarks { runs: vec![(PathBuf::from("run.json"), run)], ..Default::default() };
        let rec = b.latest_for("Test GPU").map(|(_, _, rec)| rec).expect("this computer's");
        assert!(b.latest_for("Another GPU").is_none());
        let (mut g, mut limit) = (Graphics::default(), 20_000);
        let mine = (g.clone(), limit);
        assert!(b.apply(&rec, &mut g, &mut limit) && rec.applied(&g, limit));
        assert!(!b.apply(&rec, &mut g, &mut limit), "applied already: nothing more to keep");
        assert_eq!(b.undo_offered(&g, limit), Some(mine.clone()));
        // (The game noting its graphics card is no change of APPLY's.)
        g.gpu = "Test GPU".into();
        assert!(b.undo(&mut g, &mut limit));
        assert_eq!((g.preset, g.msaa, g.shadows, limit), (mine.0.preset, mine.0.msaa, mine.0.shadows, mine.1));
        assert_eq!(g.gpu, "Test GPU", "what APPLY did not set is left as it is");
        assert!(!b.undo(&mut g, &mut limit), "once");
        // A change since APPLY: UNDO is forgotten.
        b.apply(&rec, &mut g, &mut limit);
        g.trees_3d = !g.trees_3d;
        assert_eq!(b.undo_offered(&g, limit), None);
    }

    #[test]
    fn incomplete_settings_tests_never_override_player_settings() {
        use ta_config::benchmark::LevelRun;
        let mut run = report(0);
        assert!(recommendation(&run).is_none());
        run.levels = LEVELS.iter().map(|&level| LevelRun { level,
            stats: Stats { frames: 100, fps: 100.0, low1: 80.0, ..Default::default() } }).collect();
        assert!(recommendation(&run).is_some());
        run.levels[2].stats.frames = 0;
        assert!(recommendation(&run).is_none());
        run.levels.pop();
        assert!(recommendation(&run).is_none());
    }

    #[test]
    fn malformed_reports_cannot_overflow_dates_or_charts() {
        use ta_config::benchmark::Sample;
        let mut run = report(0);
        assert!(valid(&run), "old reports with omitted optional fields remain readable");
        run.when = u64::MAX;
        assert!(!valid(&run));
        run.when = 0;
        run.timeline = vec![Sample { fps: f32::MAX, ..Default::default() }];
        assert!(!valid(&run));
        run.timeline[0].fps = -1.0;
        assert!(!valid(&run));
        run.timeline[0].fps = 60.0;
        run.timeline[0].part = 1;
        assert!(!valid(&run));
        run.timeline[0].part = 0;
        run.timeline[0].t = 2.0;
        run.timeline.push(Sample { t: 1.0, ..Default::default() });
        assert!(!valid(&run));
        run.timeline.clear();
        run.parts[0].stats.frames = u32::MAX;
        run.parts.push(Part { stats: Stats { frames: 1, ..Default::default() }, ..Default::default() });
        assert!(!valid(&run));
        // The war's sizes grow, and are numbers a chart can hold; so are a stress test's rounds.
        use ta_config::benchmark::WarStep;
        let size = |units: u32, fps: f32| WarStep { units, stats: Stats { frames: 1, fps, ..Default::default() } };
        for (war, good) in [(vec![size(1_250, 200.0), size(2_500, 100.0)], true), (vec![size(2_500, 100.0), size(1_250, 200.0)], false), (vec![size(0, 1.0)], false), (vec![size(1_250, f32::INFINITY)], false)] {
            assert_eq!(valid(&Report { war, ..report(0) }), good);
        }
        assert!(!valid(&Report { rounds: vec![Stats { fps: f32::NAN, ..Default::default() }], ..report(0) }));
        assert!(!valid(&Report { rounds: vec![Stats::default(); 1025], ..report(0) }));
        // A scene's picture is a file of the report's own folder, nothing that leads out of it.
        let mut shared = report(0);
        shared.parts[0].picture = Some("sapphire.jpg".into());
        assert!(valid(&shared));
        for name in ["../escape.jpg", "a/b.jpg", "C:\\x.jpg", "x.png", "", "..jpg"] {
            shared.parts[0].picture = Some(name.into());
            assert!(!valid(&shared), "{name:?}");
        }
    }

    #[test]
    fn report_loading_is_bounded_and_new_runs_have_distinct_paths() {
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_bounds_{}", std::process::id()));
        std::fs::create_dir_all(root.join("benchmarks")).unwrap();
        let oversized = root.join("benchmarks/oversized.json");
        std::fs::File::create(&oversized).unwrap().set_len(MAX_REPORT_BYTES + 1).unwrap();
        assert!(read(&oversized).is_none());
        for when in 0..45 {
            std::fs::write(root.join(format!("benchmarks/benchmark-{when}.json")), serde_json::to_string(&report(when)).unwrap()).unwrap();
        }
        let mut history = Benchmarks::scan(&root);
        assert_eq!(history.runs.len(), KEPT);
        assert_eq!(history.runs.first().unwrap().1.when, 44);
        assert_eq!(history.runs.last().unwrap().1.when, 5);
        assert_ne!(history.next_file(), history.next_file(), "fast cancellation/retry must never read an earlier run's report");
        let selected = history.runs[0].0.clone();
        history.running = Some(selected.clone());
        assert!(history.finished(|| unreachable!()));
        assert_eq!(history.runs.len(), KEPT);
        assert!(selected.exists());
        assert_eq!(history.runs.iter().filter(|(path, _)| path == &selected).count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reports_with_overflowing_histograms_or_hitch_totals_are_not_shown() {
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_aggregate_limits_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("report.json");
        let mut histogram = report(0);
        histogram.histogram = vec![u32::MAX, 1];
        let mut hitches = report(0);
        hitches.parts[0].stats = Stats { frames: 1, hitches: u32::MAX, ..Default::default() };
        hitches.parts.push(Part { stats: Stats { frames: 1, hitches: 1, ..Default::default() }, ..Default::default() });
        for corrupt in [histogram, hitches] {
            std::fs::write(&path, serde_json::to_string(&corrupt).unwrap()).unwrap();
            assert!(read(&path).is_none(), "a report whose chart/summary overflows must be rejected before the page renders it");
        }
        let mut boundary = report(0);
        boundary.histogram = vec![u32::MAX - 1, 1];
        boundary.parts[0].stats = Stats { frames: u32::MAX, hitches: u32::MAX, ..Default::default() };
        std::fs::write(&path, serde_json::to_string(&boundary).unwrap()).unwrap();
        assert!(read(&path).is_some(), "representable aggregate totals remain supported");
        std::fs::remove_dir_all(root).unwrap();
    }

}
