//! The benchmark (`--benchmark <file>`, which the launcher starts; `--benchmark-mode quick` for
//! the quick run, `stress` for the stress test): staged scenes on TA Reborn's own worlds
//! (`benchmark/*.toml`, written by `tools/benchmark/scenes.py`) at the player's settings, the frame
//! rate unlimited, each showing off what the game draws there. After the storm (`highland`) come two
//! tests from a copy of its battle at [`TEST_FROM`]: the settings test, those seconds again at each
//! graphics level and then at High with about 1080p's pixels drawn for the graphics card's score (all
//! with the antialiasing the game started with: it changes only then); and the effects test, at High
//! with one effect turned off at a time (what each costs). In the growing war (`war`) twice as many
//! units come in every six seconds, and it is measured at each of its sizes ([`War`]); it ends early
//! on a computer that is far behind. A quick run plays the storm to the copy, the settings test and
//! that war: the scores' own measurements. The stress test plays the storm to the copy, then the
//! seconds after it over and over at the player's settings, for [`STRESS_FOR`].
//!
//! Every frame is measured (its time, the processor's work, the graphics card's and each of its
//! passes', the simulation's); each scene's picture is taken (that frame not measured) and kept
//! beside the report; at the end the report (`ta_config::benchmark::Report`) goes to the file, and
//! what the computer came to is shown over the last scene ([`ending`]), before the game closes. The
//! quit key stops it, with no report.
//!
//! The scenes play the same battle on every computer (the simulation is deterministic, and a
//! scene's orders and camera keep to its own clock): what differs is how fast it is drawn. What is
//! shown of the run meanwhile is [`panels`]'s.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use ta_config::Preset;
use ta_config::benchmark::{self as report, Effect, EffectRun, Frame, LEVELS, LevelRun, Memory, Mode, Part, PassTime, Report, Stats, WAR, WarStep};

use crate::stage::{Stage, StageRun};

mod ending;
mod panels;

/// A scene of the benchmark: its id (its part's in the report, and its caption's in
/// `ta_ui::benchmark`), its file, how long it plays (seconds of its own clock), and when its
/// picture is taken.
pub struct SceneDef {
    pub id: &'static str,
    text: &'static str,
    pub seconds: f32,
    picture_at: f32,
}

impl SceneDef {
    /// What its caption says.
    pub fn info(&self) -> &'static ta_ui::benchmark::SceneInfo {
        ta_ui::benchmark::scene(self.id, report::CONTENT).expect("every benchmark scene has its caption")
    }
}

/// The scenes, in the order a full run plays them.
pub const SCENES: [SceneDef; 8] = [
    SceneDef { id: "sapphire", text: include_str!("../benchmark/sapphire.toml"), seconds: 28.0, picture_at: 3.0 },
    SceneDef { id: "cockpit", text: include_str!("../benchmark/cockpit.toml"), seconds: 25.0, picture_at: 18.0 },
    SceneDef { id: "highland", text: include_str!("../benchmark/highland.toml"), seconds: 30.0, picture_at: 21.0 },
    SceneDef { id: "space", text: include_str!("../benchmark/space.toml"), seconds: 25.0, picture_at: 11.0 },
    SceneDef { id: "build", text: include_str!("../benchmark/build.toml"), seconds: 25.0, picture_at: 17.0 },
    SceneDef { id: "war", text: include_str!("../benchmark/war.toml"), seconds: 32.0, picture_at: 22.5 },
    SceneDef { id: "cinder", text: include_str!("../benchmark/cinder.toml"), seconds: 25.0, picture_at: 20.3 },
    SceneDef { id: "winter", text: include_str!("../benchmark/winter.toml"), seconds: 25.0, picture_at: 19.0 },
];

/// A scene's first second is not measured (its pictures and the drawing's pipelines settling).
const SETTLE: f32 = 1.0;
/// The tests: from this second of the storm each pass (the levels, the reference pass, the
/// effects) settles, then is measured.
pub const TEST_FROM: f32 = 16.0;
const TEST_SETTLE: f32 = 1.5;
const TEST_MEASURE: f32 = 5.0;
const EFFECT_SETTLE: f32 = 0.8;
const EFFECT_MEASURE: f32 = 2.4;
/// A scene whose clock falls far behind (the simulation slower than its battle) ends after this
/// many times its length of real time, measured as far as it got.
const WALL_FACTOR: f32 = 3.0;
/// The growing war: a size is measured from so long after its armies came (once they are all in the
/// game and march), the first sooner.
const WAR_SETTLE: f32 = 2.0;
const WAR_FIRST_SETTLE: f32 = 1.5;
/// It is measured until this long before the next armies come: they are put down a moment early, some hundreds a tick.
const WAR_CLEAR: f32 = 0.2;
/// A size that takes longer than so many times its length of real time is the last.
const WAR_PATIENCE: f32 = 2.5;
/// And so is one played at fewer frames a second than this, or fewer of the simulation's ticks a
/// second (of its thirty): the next is twice as large.
const WAR_LEAST_FPS: f32 = 8.0;
const WAR_LEAST_TICKS: f32 = 15.0;
/// The stress test: each round is so long (seconds of the storm), measured after the settling of the
/// effects test's passes; and rounds are played for so long (seconds).
const ROUND: f32 = 10.0;
const STRESS_FOR: f32 = 600.0;
/// The instruments' graph: this many seconds of frames.
const GRAPH_SECONDS: f32 = 6.0;
/// A scene's picture: this wide (px; no wider than it was drawn), as a JPEG of this quality. The launcher shows
/// it large on its Benchmark page, and on the card a score is shared as.
const PICTURE_WIDTH: u32 = 1280;
const PICTURE_QUALITY: u8 = 85;

static RUNNING: AtomicBool = AtomicBool::new(false);
static ICONS: AtomicBool = AtomicBool::new(false);

/// `TA_BENCHMARK_SHOTS=1` (QA): each scene's picture taken as its caption shows, the
/// benchmark's own panels in it.
fn qa_shots() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("TA_BENCHMARK_SHOTS").is_ok_and(|v| v == "1"))
}

/// `TA_BENCHMARK_ENDING` (QA): `0`, the game closes as soon as the report is written; a report's file, what that came to
/// is shown at once, nothing measured.
fn ending_asked() -> Option<&'static str> {
    static ASKED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ASKED.get_or_init(|| std::env::var("TA_BENCHMARK_ENDING").ok().filter(|asked| !asked.is_empty())).as_deref()
}

/// How long the stress test plays its rounds; `TA_BENCHMARK_STRESS=<seconds>` (QA) so long.
fn stress_for() -> f32 {
    static FOR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *FOR.get_or_init(|| std::env::var("TA_BENCHMARK_STRESS").ok().and_then(|v| v.parse().ok()).unwrap_or(STRESS_FOR))
}

/// Whether a benchmark is running (the battle's interface stays hidden).
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Whether the benchmark's scene playing shows strategic icons when far out (its `icons`); none
/// while no benchmark runs.
pub fn scene_icons() -> Option<bool> {
    running().then(|| ICONS.load(Ordering::Relaxed))
}

/// The battle copied as the tests start each pass from it.
pub struct Copy {
    pub sim: ta_sim::Sim,
    pub ais: crate::game::AiCopy,
    pub run: StageRun,
}

/// What the game does next for the benchmark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    On,
    /// The battle copied now, for the tests ([`Benchmark::keep`]).
    Copy,
    /// Scene `n` loaded (after the tests, the player's settings back first); then
    /// [`Benchmark::loaded`].
    Load(usize),
    /// The settings test: this level's settings, and the copied battle again.
    Level(Preset),
    /// The settings test's reference pass: High, about 1080p's pixels drawn
    /// (`ta_config::benchmark::reference_scale`), and the copied battle again.
    Reference,
    /// The effects test: High with this effect off ([`Effect::apply`]), and the copied battle
    /// again.
    Effect(Effect),
    /// The stress test: another round, the copied battle again, at once (with nothing over it).
    Again,
    /// The scene's picture: the next frame read back (and not measured), then
    /// [`Benchmark::picture`].
    Picture,
    /// The report is due ([`Benchmark::report`]): the game writes it, shows what came of it and closes.
    Finish,
}

/// A part of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// A scene played to `until` (seconds of its clock); `copy`: its battle copied at
    /// [`TEST_FROM`] for the tests.
    Scene { scene: usize, until: f32, copy: bool },
    Settings,
    Effects,
    /// The stress test's rounds.
    Steady,
}

impl Step {
    fn id(self) -> &'static str {
        match self {
            Step::Scene { scene, .. } => SCENES[scene].id,
            Step::Settings => "settings",
            Step::Effects => "effects",
            Step::Steady => "steady",
        }
    }
}

fn scene_index(id: &str) -> usize {
    SCENES.iter().position(|s| s.id == id).expect("a benchmark scene")
}

/// A scene's stage as its file has it (nothing left out).
#[cfg(test)]
pub(crate) fn scene_stage(scene: &SceneDef) -> Stage {
    Stage::parse(scene.text).expect("a benchmark scene")
}

/// The parts of a run in `mode` (as `ta_config::benchmark::Mode::parts` names them).
fn steps(mode: Mode) -> Vec<Step> {
    mode.parts()
        .iter()
        .enumerate()
        .map(|(i, &id)| match id {
            "settings" => Step::Settings,
            "effects" => Step::Effects,
            "steady" => Step::Steady,
            id => {
                let scene = scene_index(id);
                // (The storm copied for the tests; only a full run plays it out before them.)
                let copy = mode.parts().get(i + 1).is_some_and(|next| report::TESTS.contains(next));
                let until = if copy && mode != Mode::Full { TEST_FROM } else { SCENES[scene].seconds };
                Step::Scene { scene, until, copy }
            }
        })
        .collect()
}

/// The growing war as it is measured: at each of its sizes, from when its armies march until the next
/// ones come.
#[derive(Default)]
struct War {
    /// The seconds of the scene each size ([`WAR`]) comes at.
    comes: Vec<f32>,
    /// The size playing, its frames so far, and how long it has taken (seconds of real time).
    size: usize,
    frames: Vec<Frame>,
    took: f32,
    /// What each size came to.
    steps: Vec<WarStep>,
    /// It ends at the size it has come to: too much for this computer.
    over: bool,
}

impl War {
    fn of(stage: &Stage) -> War {
        War { comes: stage.arrivals().into_iter().map(|(at, _)| at).collect(), ..War::default() }
    }

    /// When the size `k` ends, in a scene of `length` seconds.
    fn ends(&self, k: usize, length: f32) -> f32 {
        self.comes.get(k + 1).copied().unwrap_or(length)
    }

    /// The seconds of the scene from which a size is measured.
    fn measured_from(&self, k: usize) -> f32 {
        self.comes.get(k).copied().unwrap_or(0.0) + if k == 0 { WAR_FIRST_SETTLE } else { WAR_SETTLE }
    }

    /// A frame at `seconds` of the scene (`length` long), `measured` with the scene's.
    fn frame(&mut self, f: Frame, seconds: f32, length: f32, measured: bool) {
        if self.over || self.size >= WAR.len() {
            return;
        }
        let ends = self.ends(self.size, length);
        if seconds >= ends {
            // (This frame is the next size's already.)
            self.close();
            self.took = 0.0;
        } else {
            if measured && (self.measured_from(self.size)..ends - WAR_CLEAR).contains(&seconds) {
                self.frames.push(f);
            }
            self.took += f.ms / 1000.0;
            if self.took > (ends - self.comes[self.size]) * WAR_PATIENCE {
                log::info!("benchmark: the war ends at {} units: {seconds:.1} s of it took too long", WAR[self.size]);
                self.close();
                self.over = true;
            }
        }
    }

    /// The size playing is done: what it came to, and whether the next can be played at all.
    fn close(&mut self) {
        let stats = report::summarize(&std::mem::take(&mut self.frames));
        if stats.frames > 0 {
            log::info!("benchmark: {} units: {:.0} fps, {:.2} ms a tick, {:.0} ticks a second", stats.units, stats.fps, stats.tick_ms, stats.ticks_per_second);
            self.steps.push(WarStep { units: WAR[self.size], stats });
            self.over |= stats.fps < WAR_LEAST_FPS || stats.ticks_per_second < WAR_LEAST_TICKS;
        }
        self.size += 1;
    }
}

/// Sums of each pass's time while a part is measured.
#[derive(Default)]
struct PassSums(Vec<(&'static str, f64, u32)>);

impl PassSums {
    fn add(&mut self, passes: &[ta_render::PassTime]) {
        // (Not the frame's own totals.)
        for p in passes.iter().filter(|p| !matches!(p.pass, "frame" | "full")) {
            match self.0.iter_mut().find(|s| s.0 == p.pass) {
                Some(s) => {
                    s.1 += p.ms as f64;
                    s.2 += 1;
                }
                None => self.0.push((p.pass, p.ms as f64, 1)),
            }
        }
    }

    fn averages(&self) -> Vec<PassTime> {
        self.0.iter().map(|&(pass, total, n)| PassTime { pass: pass.to_string(), ms: (total / n.max(1) as f64) as f32 }).collect()
    }
}

pub struct Benchmark {
    /// Where the report goes.
    pub out: PathBuf,
    pub mode: Mode,
    scenes: Vec<Stage>,
    steps: Vec<Step>,
    /// The part playing (an index into `steps`).
    step: usize,
    /// A scene is loading: its frames are not measured.
    loading: bool,
    /// When the scene playing began (real time), for [`WALL_FACTOR`].
    began: Option<Instant>,
    /// The run's clock: the measured frames' time added up (the loading left out).
    clock: f32,
    frames: Vec<(u8, Frame)>,
    passes: Vec<PassSums>,
    copy: Option<Copy>,
    /// Whether it was taken, and the scene's second it was taken at.
    copied: bool,
    copy_at: f32,
    /// The test playing: its pass, its frames, and what the passes came to.
    pass: usize,
    pass_frames: Vec<Frame>,
    levels: Vec<LevelRun>,
    reference: Stats,
    effects: Vec<EffectRun>,
    /// The effects the effects test turns off (ray tracing only where it is on).
    effect_list: Vec<Effect>,
    /// The growing war; the stress test's rounds, and when it began (on the run's clock).
    war: War,
    rounds: Vec<Stats>,
    stressed_from: f32,
    /// The graphics card's newest timing taken (its frame).
    gpu_frame: u64,
    /// Each part's picture: asked for (the next frame read back, not measured), and its file.
    picture_asked: bool,
    picture_taken: bool,
    pictures: Vec<Option<String>>,
    /// Unit types of the expansions not installed, left out of the scenes.
    pub left_out: Vec<String>,
    memory: Memory,
    /// The player's settings, while the tests play.
    pub saved: Option<ta_config::Graphics>,
    /// The last frames, for the instruments: seconds of the run's real time, and the frame; and what those say of them.
    recent: VecDeque<(f32, Frame)>,
    reading: panels::Reading,
    started: Instant,
    /// The processor's time, and when, as the first scene began: what other programs took of it is told with the scores.
    worked_from: Option<(Instant, ta_config::hardware::ProcessorTime)>,
    /// What it came to, once it is over ([`Benchmark::end`]).
    ending: Option<ending::Ending>,
}

impl Benchmark {
    /// A run of `mode` whose report goes to `out`: its scenes read (and what is not installed of
    /// them left out); `ray_tracing`: whether the renderer traces rays (the effects test turns it
    /// off then).
    pub fn new(out: PathBuf, mode: Mode, ray_tracing: bool, installed: impl Fn(&str) -> bool) -> anyhow::Result<Benchmark> {
        let mut scenes = Vec::new();
        let mut left_out = Vec::new();
        for s in &SCENES {
            let mut stage = Stage::parse(s.text).map_err(|e| anyhow::anyhow!("benchmark scene {}: {e}", s.id))?;
            left_out.extend(stage.prune_missing(&installed));
            scenes.push(stage);
        }
        left_out.sort();
        left_out.dedup();
        if !left_out.is_empty() {
            log::warn!("benchmark: not installed, left out of the scenes: {}", left_out.join(", "));
        }
        let war = War::of(&scenes[scene_index("war")]);
        let steps = steps(mode);
        let effect_list = Effect::ALL.into_iter().filter(|&e| e != Effect::RayTracing || ray_tracing).collect();
        let ending = match ending_asked().filter(|asked| *asked != "0") {
            Some(file) => Some(ending::Ending::new(serde_json::from_str(&std::fs::read_to_string(file)?)?)),
            None => None,
        };
        RUNNING.store(true, Ordering::Relaxed);
        let mut b = Benchmark {
            out,
            mode,
            scenes,
            passes: steps.iter().map(|_| PassSums::default()).collect(),
            pictures: vec![None; steps.len()],
            steps,
            step: 0,
            loading: false,
            began: None,
            clock: 0.0,
            frames: Vec::new(),
            copy: None,
            copied: false,
            copy_at: TEST_FROM,
            pass: 0,
            pass_frames: Vec::new(),
            levels: Vec::new(),
            reference: Stats::default(),
            effects: Vec::new(),
            effect_list,
            war,
            rounds: Vec::new(),
            stressed_from: 0.0,
            gpu_frame: 0,
            picture_asked: false,
            picture_taken: false,
            left_out,
            memory: Memory::default(),
            saved: None,
            recent: VecDeque::new(),
            reading: panels::Reading::default(),
            started: Instant::now(),
            worked_from: None,
            ending,
        };
        b.scene_shown();
        Ok(b)
    }

    /// The memory measured (before the first scene: about two thirds of a second).
    pub fn measure_memory(&mut self) {
        self.memory.bandwidth_gbs = report::memory_bandwidth();
        self.memory.latency_ns = report::memory_latency_ns();
        log::info!("benchmark: memory copies at {:.1} GB/s, reads at random in {:.0} ns; report to {}", self.memory.bandwidth_gbs, self.memory.latency_ns, self.out.display());
    }

    /// The scene of the part playing, or of the tests (the storm's).
    fn scene_index(&self) -> usize {
        let step = self.step.min(self.steps.len() - 1);
        self.steps[..=step].iter().rev().find_map(|s| match s {
            Step::Scene { scene, .. } => Some(*scene),
            _ => None,
        }).unwrap_or(0)
    }

    /// The scene playing (or loading).
    pub fn stage(&self) -> &Stage {
        &self.scenes[self.scene_index()]
    }

    /// Scene `n`'s stage.
    pub fn scene(&self, n: usize) -> &Stage {
        &self.scenes[n]
    }

    /// The icons the scene playing shows (see [`scene_icons`]).
    fn scene_shown(&mut self) {
        ICONS.store(self.stage().icons, Ordering::Relaxed);
    }

    /// The loading is over: frames are measured again.
    pub fn loaded(&mut self) {
        self.loading = false;
        self.began = None;
        if self.worked_from.is_none() {
            self.worked_from = ta_config::hardware::processor_time().map(|time| (Instant::now(), time));
        }
        self.scene_shown();
    }

    /// The copy the tests start from, taken.
    pub fn keep(&mut self, copy: Copy, seconds: f32) {
        self.copy = Some(copy);
        self.copied = true;
        self.copy_at = seconds;
    }

    pub fn copy(&self) -> Option<&Copy> {
        self.copy.as_ref()
    }

    /// The graphics card's time for a frame, when its newest timing (of `frame`) is new.
    pub fn gpu_sample(&mut self, frame: u64, ms: Option<f32>) -> Option<f32> {
        if frame == self.gpu_frame {
            return None;
        }
        self.gpu_frame = frame;
        ms
    }

    /// The scene's picture, read back: kept (as a JPEG beside the report, written on a thread of
    /// its own).
    pub fn picture(&mut self, shot: ta_render::Screenshot) {
        let Some(Step::Scene { scene, .. }) = self.steps.get(self.step).copied() else { return };
        let name = format!("{}.jpg", SCENES[scene].id);
        let dir = report::pictures_dir(&self.out);
        let path = dir.join(&name);
        self.pictures[self.step] = Some(name);
        // (QA's whole.)
        let width = if qa_shots() { shot.width } else { PICTURE_WIDTH.min(shot.width) };
        std::thread::spawn(move || {
            let Some(image) = image::RgbaImage::from_raw(shot.width, shot.height, shot.rgba) else { return };
            let height = (width as f32 * shot.height as f32 / shot.width.max(1) as f32).round().max(1.0) as u32;
            let small = image::imageops::resize(&image::DynamicImage::ImageRgba8(image).to_rgb8(), width, height, image::imageops::FilterType::Triangle);
            let saved = std::fs::create_dir_all(&dir).map_err(anyhow::Error::from).and_then(|()| {
                let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
                image::codecs::jpeg::JpegEncoder::new_with_quality(file, PICTURE_QUALITY).encode_image(&small)?;
                Ok(())
            });
            if let Err(e) = saved {
                log::warn!("benchmark: could not keep the picture {}: {e}", path.display());
            }
        });
    }

    /// A frame done (`seconds`: its scene's clock, none while there is no scene; `passes`: the
    /// graphics card's newest timing of each pass, when it is new): measured, and what comes next.
    pub fn frame(&mut self, f: Frame, passes: Option<&[ta_render::PassTime]>, seconds: Option<f32>) -> Next {
        let now = self.started.elapsed().as_secs_f32();
        self.recent.push_back((now, f));
        while self.recent.front().is_some_and(|(t, _)| now - t > GRAPH_SECONDS) {
            self.recent.pop_front();
        }
        self.reading.keep(&self.recent, now);
        let Some(seconds) = seconds.filter(|_| !self.loading) else { return Next::On };
        // (The frame that read the picture back is not measured.)
        if std::mem::take(&mut self.picture_asked) {
            return Next::On;
        }
        match self.steps[self.step] {
            Step::Scene { scene, until, copy } => {
                let measured = (SETTLE..until).contains(&seconds);
                if measured {
                    self.record(f, passes);
                }
                let war = SCENES[scene].id == "war";
                if war {
                    self.war.frame(f, seconds, until, measured);
                }
                if copy && !self.copied && seconds >= TEST_FROM {
                    return Next::Copy;
                }
                let picture_at = if qa_shots() { panels::CAPTION_IN + 2.0 } else { SCENES[scene].picture_at.min(until - 1.0) };
                // (A war that ends early is pictured at the size it came to.)
                let over = war && self.war.over;
                if !self.picture_taken && (seconds >= picture_at || over) {
                    self.picture_taken = true;
                    self.picture_asked = true;
                    return Next::Picture;
                }
                let began = *self.began.get_or_insert_with(Instant::now);
                let late = over || !war && began.elapsed().as_secs_f32() > SCENES[scene].seconds * WALL_FACTOR;
                if late {
                    log::warn!("benchmark: {} ended at {seconds:.1} s of {until} (its battle runs slower than its clock)", SCENES[scene].id);
                }
                if seconds < until && !late {
                    return Next::On;
                }
                self.advance()
            }
            Step::Settings => {
                let from = self.copy_at + TEST_SETTLE;
                if (from..from + TEST_MEASURE).contains(&seconds) {
                    let f = self.record(f, passes);
                    self.pass_frames.push(f);
                }
                if seconds < from + TEST_MEASURE {
                    return Next::On;
                }
                let stats = report::summarize(&std::mem::take(&mut self.pass_frames));
                match LEVELS.get(self.pass) {
                    Some(&level) => {
                        log::info!("benchmark: settings test at {level:?}: {:.0} fps", stats.fps);
                        self.levels.push(LevelRun { level, stats });
                    }
                    None => {
                        log::info!("benchmark: reference pass: {:.0} fps, the graphics card {:.2} ms a frame", stats.fps, stats.gpu_ms);
                        self.reference = stats;
                    }
                }
                self.pass += 1;
                match LEVELS.get(self.pass) {
                    Some(&level) => Next::Level(level),
                    None if self.pass == LEVELS.len() => Next::Reference,
                    None => self.advance(),
                }
            }
            Step::Effects => {
                let from = self.copy_at + EFFECT_SETTLE;
                if (from..from + EFFECT_MEASURE).contains(&seconds) {
                    let f = self.record(f, passes);
                    self.pass_frames.push(f);
                }
                if seconds < from + EFFECT_MEASURE {
                    return Next::On;
                }
                let stats = report::summarize(&std::mem::take(&mut self.pass_frames));
                let effect = self.effect_list[self.pass];
                log::info!("benchmark: effects test, {effect:?}: the graphics card {:.2} ms a frame", stats.gpu_ms);
                self.effects.push(EffectRun { effect, stats });
                self.pass += 1;
                match self.effect_list.get(self.pass) {
                    Some(&e) => Next::Effect(e),
                    None => self.advance(),
                }
            }
            Step::Steady => {
                let from = self.copy_at + EFFECT_SETTLE;
                if (from..from + ROUND).contains(&seconds) {
                    let f = self.record(f, passes);
                    self.pass_frames.push(f);
                }
                if seconds < from + ROUND {
                    return Next::On;
                }
                let stats = report::summarize(&std::mem::take(&mut self.pass_frames));
                self.pass += 1;
                log::info!("benchmark: stress test, round {}: {:.1} fps, 1% low {:.1}", self.pass, stats.fps, stats.low1);
                self.rounds.push(stats);
                if self.clock - self.stressed_from < stress_for() { Next::Again } else { self.advance() }
            }
        }
    }

    /// On to the next part: a scene loaded, a test begun, or the report.
    fn advance(&mut self) -> Next {
        self.step += 1;
        self.pass = 0;
        self.picture_taken = false;
        match self.steps.get(self.step) {
            None => Next::Finish,
            Some(Step::Scene { scene, .. }) => {
                self.loading = true;
                self.began = None;
                Next::Load(*scene)
            }
            Some(Step::Settings) => Next::Level(LEVELS[0]),
            Some(Step::Effects) => Next::Effect(self.effect_list[0]),
            // (Its first round goes on from the copy's own moment.)
            Some(Step::Steady) => {
                self.stressed_from = self.clock;
                Next::On
            }
        }
    }

    /// The frame put on the run's clock and kept (and its passes' times with its part's).
    fn record(&mut self, mut f: Frame, passes: Option<&[ta_render::PassTime]>) -> Frame {
        f.t = self.clock;
        self.clock += f.ms / 1000.0;
        self.frames.push((self.step as u8, f));
        if let Some(p) = passes {
            self.passes[self.step].add(p);
        }
        f
    }

    /// The run is over and its report written: what it came to is shown over the last scene, until the game
    /// [`closes`](Benchmark::closes).
    pub fn end(&mut self, report: Report) {
        let mut ending = ending::Ending::new(report);
        ending.closes = ending_asked() == Some("0");
        self.ending = Some(ending);
    }

    /// Whether it is over: nothing is measured any more, and the pointer and the keys are its page's.
    pub fn ended(&self) -> bool {
        self.ending.is_some()
    }

    /// The way on was taken from what it came to, or came by itself.
    pub fn closes(&self) -> bool {
        self.ending.as_ref().is_some_and(|e| e.closes)
    }

    /// The wall of what it came to hides the scene, all of it.
    pub fn walled(&self) -> bool {
        self.ending.as_ref().is_some_and(|e| e.walled)
    }

    /// The pointer is of use over it.
    pub fn pointed(&self) -> bool {
        self.ending.as_ref().is_some_and(|e| e.lit)
    }

    /// Whether every picture of what it came to is made (captures wait for them).
    pub fn ready(&self) -> bool {
        self.ending.as_ref().is_none_or(|e| e.ready())
    }

    /// The battle playing is a heavy one for this computer: something moving over it would not move smoothly.
    pub fn labours(&self) -> bool {
        self.reading.fps() < 45.0
    }

    /// The report: the parts, the run's timeline, the tests, the memory.
    pub fn report(&self, system: report::System, graphics: &ta_config::Graphics, unit_skin: &str, enemy_unit_skin: &str, gameplay: &ta_config::Gameplay, size: (u32, u32), refresh_hz: f32, tested_msaa: u32) -> Report {
        let war = |step: &Step| matches!(step, Step::Scene { scene, .. } if SCENES[*scene].id == "war");
        let parts: Vec<Part> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                let frames: Vec<Frame> = self.frames.iter().filter(|(p, _)| *p as usize == i).map(|&(_, f)| f).collect();
                let mut stats = report::summarize(&frames);
                if war(step) {
                    // (A frame among twenty thousand is no stutter for being longer than one among a thousand.)
                    stats.hitches = self.war.steps.iter().map(|size| size.stats.hitches).sum();
                }
                Part {
                    id: step.id().to_string(),
                    start: frames.first().map_or(0.0, |f| f.t),
                    seconds: frames.iter().map(|f| f.ms).sum::<f32>() / 1000.0,
                    stats,
                    passes: self.passes[i].averages(),
                    picture: self.pictures[i].clone(),
                }
            })
            .collect();
        // The scenes together: not the tests, and not the war, whose every size is told by itself.
        let together = |p: usize| self.steps.get(p).is_some_and(|step| matches!(step, Step::Scene { .. }) && !war(step));
        let scenes: Vec<Frame> = self.frames.iter().filter(|(p, _)| together(*p as usize)).map(|&(_, f)| f).collect();
        let all = Stats { hitches: parts.iter().enumerate().filter(|(p, _)| together(*p)).map(|(_, part)| part.stats.hitches).sum(), ..report::summarize(&scenes) };
        Report {
            format: report::FORMAT,
            content: report::CONTENT,
            scored_by: report::SCORED_BY,
            mode: self.mode,
            version: env!("CARGO_PKG_VERSION").to_string(),
            when: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            system,
            graphics: graphics.clone(),
            rendered_unit_skin: Some(unit_skin.to_string()),
            rendered_enemy_unit_skin: Some(enemy_unit_skin.to_string()),
            reduced_motion: gameplay.reduced_motion,
            reduced_flashes: gameplay.reduced_flashes,
            width: size.0,
            height: size.1,
            refresh_hz,
            parts,
            timeline: report::timeline(&self.frames),
            levels: self.levels.clone(),
            effects: self.effects.clone(),
            war: self.war.steps.clone(),
            rounds: self.rounds.clone(),
            histogram: report::histogram(scenes.iter().map(|f| f.ms)),
            all,
            reference: self.reference,
            reference_scale: report::reference_scale(size.0, size.1),
            tested_msaa,
            memory: Memory { peak_mb: ta_config::hardware::process_memory_mb().map_or(0, |(_, peak)| peak), ..self.memory },
            gpu_timed: self.frames.iter().any(|(_, f)| f.gpu_ms.is_some()),
            left_out: self.left_out.clone(),
            others: self.worked_from.zip(ta_config::hardware::processor_time()).map(|((from, before), now)| now.others_since(before, from.elapsed().as_secs_f64())),
        }
    }

    /// How long each part plays (seconds of the clock it is measured on).
    fn lengths(&self) -> Vec<f32> {
        self.steps
            .iter()
            .map(|s| match s {
                Step::Scene { until, .. } => *until,
                Step::Settings => (LEVELS.len() + 1) as f32 * (TEST_SETTLE + TEST_MEASURE),
                Step::Effects => self.effect_list.len() as f32 * (EFFECT_SETTLE + EFFECT_MEASURE),
                Step::Steady => stress_for(),
            })
            .collect()
    }

    /// How far the part playing has got (0 to 1), `seconds` into it.
    fn part_progress(&self, seconds: f32) -> f32 {
        let lengths = self.lengths();
        let length = lengths[self.step.min(lengths.len() - 1)].max(0.01);
        let here = match self.steps.get(self.step) {
            Some(Step::Scene { .. }) => seconds,
            Some(Step::Settings) => self.pass as f32 * (TEST_SETTLE + TEST_MEASURE) + (seconds - self.copy_at).clamp(0.0, TEST_SETTLE + TEST_MEASURE),
            Some(Step::Effects) => self.pass as f32 * (EFFECT_SETTLE + EFFECT_MEASURE) + (seconds - self.copy_at).clamp(0.0, EFFECT_SETTLE + EFFECT_MEASURE),
            Some(Step::Steady) => self.clock - self.stressed_from,
            None => length,
        };
        (here / length).clamp(0.0, 1.0)
    }
}

impl Drop for Benchmark {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ms: f32) -> Frame {
        Frame { ms, cpu_ms: ms / 2.0, gpu_ms: Some(ms / 2.0), ticks: 1, tick_ms: 1.0, units: 10, ..Default::default() }
    }

    /// Plays a run as the game would, frames 10 ms apart on each part's clock, doing what each
    /// `Next` asks (as far as the benchmark sees it): the parts it went through in order.
    fn play(b: &mut Benchmark) -> Vec<Next> {
        play_with(b, |_, _| frame(10.0))
    }

    /// The same, each frame as `drawn` has it at this second of the part of this id: the battle's clock keeps up
    /// with ten frames a second, and falls behind fewer.
    fn play_with(b: &mut Benchmark, drawn: impl Fn(&str, f32) -> Frame) -> Vec<Next> {
        let mut seen = Vec::new();
        let mut seconds = 0.0f32;
        for _ in 0..200_000 {
            let f = drawn(b.steps[b.step].id(), seconds);
            let next = b.frame(f, None, Some(seconds));
            seconds += (f.ms / 1000.0).min(0.1);
            match next {
                Next::On | Next::Picture => {}
                Next::Copy => {
                    // (The game copies the battle; a mark is enough here.)
                    b.copied = true;
                    b.copy_at = seconds;
                }
                Next::Load(_) => {
                    b.loaded();
                    seconds = 0.0;
                }
                Next::Level(_) | Next::Reference | Next::Effect(_) | Next::Again => seconds = b.copy_at,
                Next::Finish => {
                    seen.push(next);
                    return seen;
                }
            }
            if next != Next::On {
                seen.push(next);
            }
        }
        panic!("the run never finished: {seen:?}");
    }

    fn report(b: &Benchmark) -> Report {
        let gameplay = ta_config::Gameplay { reduced_motion: true, reduced_flashes: true, ..Default::default() };
        let graphics = ta_config::Graphics { unit_skin: "christmas".into(), enemy_unit_skin: "desert".into(), ..Default::default() };
        b.report(report::System::default(), &graphics, "christmas", "desert", &gameplay, (2560, 1440), 60.0, 4)
    }

    /// The scenes read, and a full run goes through its parts in order: each scene, the copy in
    /// the storm, the settings test's levels and reference pass, the effects test's effects (ray
    /// tracing too, where it is on), the report.
    #[test]
    fn a_full_run_goes_through_its_parts() {
        let mut b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Full, true, |_| true).unwrap();
        assert!(b.left_out.is_empty());
        let seen = play(&mut b);
        let loads: Vec<usize> = seen.iter().filter_map(|n| if let Next::Load(s) = n { Some(*s) } else { None }).collect();
        // (The first scene is the battle the game starts with: no load.)
        assert_eq!(loads, [1, 2, 3, 4, 5, 6, 7]);
        assert!(seen.contains(&Next::Copy) && seen.contains(&Next::Reference));
        let effects: Vec<Effect> = seen.iter().filter_map(|n| if let Next::Effect(e) = n { Some(*e) } else { None }).collect();
        assert_eq!(effects, Effect::ALL);
        let r = report(&b);
        assert_eq!((r.content, r.mode), (report::CONTENT, Mode::Full));
        assert_eq!(r.unit_skin(), "christmas");
        assert_eq!(r.enemy_unit_skin(), "desert");
        assert!(r.reduced_motion && r.reduced_flashes);
        assert_eq!(r.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), report::FULL_PARTS);
        assert_eq!(r.levels.iter().map(|l| l.level).collect::<Vec<_>>(), LEVELS);
        assert_eq!(r.effects.iter().map(|e| e.effect).collect::<Vec<_>>(), Effect::ALL);
        assert!(r.parts.iter().all(|p| p.stats.frames > 0), "{:?}", r.parts);
        assert!((r.parts[0].stats.fps - 100.0).abs() < 0.5);
        // (The settings test measures 5 s a level: 500 frames of 10 ms, less the one not
        // measured after a picture where there was one.)
        assert!(r.levels.iter().all(|l| (498..=501).contains(&l.stats.frames)), "{:?}", r.levels);
        assert!((498..=501).contains(&r.reference.frames), "{:?}", r.reference);
        assert_eq!(r.reference_scale, 0.75);
        assert!(r.timeline.len() > 100);
        // The scenes' frames in the histogram and together, the tests' and the growing war's not: all at 100 a second.
        assert_eq!(r.histogram[1], r.scenes().filter(|p| p.id != "war").map(|p| p.stats.frames).sum::<u32>());
        assert_eq!(r.overall().frames, r.histogram[1]);
        // A picture asked of every scene.
        assert_eq!(seen.iter().filter(|n| **n == Next::Picture).count(), SCENES.len());
    }

    /// A quick run: the storm to the copy, the settings test, the war that grows; no ray
    /// tracing, no effects test.
    #[test]
    fn a_quick_run_measures_what_the_scores_are_made_of() {
        let mut b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Quick, false, |_| true).unwrap();
        assert_eq!(b.stage().map.as_deref(), Some("Highland Rift"));
        let seen = play(&mut b);
        assert_eq!(seen.iter().filter(|n| matches!(n, Next::Load(_))).count(), 1);
        assert!(!seen.iter().any(|n| matches!(n, Next::Effect(_))));
        let r = report(&b);
        assert_eq!(r.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), report::QUICK_PARTS);
        // (The storm only to the copy.)
        assert!(r.parts[0].seconds < TEST_FROM, "{}", r.parts[0].seconds);
        assert!(r.effects.is_empty() && r.levels.len() == LEVELS.len());
        assert!(r.largest().frames > 0);
        assert_eq!(seen.iter().filter(|n| **n == Next::Picture).count(), 2);
    }

    /// A frame of the war in these tests, among so many units that take so long `each`; the simulation at its full speed.
    fn among(units: u32, each: f32) -> Frame {
        let ms = 2.0 + units as f32 * each;
        let ticks = ((ms / 1000.0 * 30.0).round() as u32).max(1);
        Frame { ms, units, ticks, tick_ms: ticks as f32 * units as f32 / 1000.0, ..frame(1.0) }
    }

    /// How many units there are at `seconds` of the war: the next armies are put down a moment before their second.
    fn armies(seconds: f32) -> u32 {
        scene_stage(&SCENES[scene_index("war")]).arrivals().into_iter().rev().find(|(at, _)| seconds + 0.1 >= *at).map_or(0, |(_, units)| units)
    }

    /// The war is measured at each of the sizes the report speaks of, by its own frames alone: neither those among
    /// the armies that come next nor their count are taken for its own, and a slow frame among the most units is no
    /// stutter.
    #[test]
    fn the_war_is_measured_at_each_of_its_sizes() {
        let arrivals = scene_stage(&SCENES[scene_index("war")]).arrivals();
        assert_eq!(arrivals.iter().map(|(_, units)| *units).collect::<Vec<_>>(), report::WAR);
        let mut b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Quick, false, |_| true).unwrap();
        let sizes: Vec<(f32, u32)> = (0..400).map(|k| k as f32 * 0.1).map(|at| (at, armies(at))).collect();
        let there = |seconds: f32| sizes.iter().rev().find(|(at, _)| *at <= seconds).map_or(0, |(_, units)| *units);
        play_with(&mut b, |part, seconds| if part == "war" { among(there(seconds), 0.003) } else { frame(10.0) });
        let r = report(&b);
        assert_eq!(r.war.iter().map(|size| (size.units, size.stats.units)).collect::<Vec<_>>(), report::WAR.map(|units| (units, units)));
        for size in &r.war {
            assert!((size.stats.frame_ms - among(size.units, 0.003).ms).abs() < 0.01 && size.stats.frames > 40, "{size:?}");
        }
        // (62 ms among the twenty thousand: three times and more what the most of the war's frames took.)
        assert_eq!(r.part("war").unwrap().stats.hitches, 0);
        // The scenes together leave it out.
        assert!((r.overall().fps - 100.0).abs() < 0.5 && r.overall().frames == r.part("highland").unwrap().stats.frames, "{:?}", r.overall());
        assert_eq!(r.histogram.iter().sum::<u32>(), r.overall().frames);
    }

    /// Where the war grows to be too much for the computer it ends there, and is pictured as it is then; the run
    /// goes on to its report.
    #[test]
    fn a_war_that_is_too_much_ends_early() {
        let mut b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Quick, false, |_| true).unwrap();
        let sizes: Vec<(f32, u32)> = (0..400).map(|k| k as f32 * 0.1).map(|at| (at, armies(at))).collect();
        let there = |seconds: f32| sizes.iter().rev().find(|(at, _)| *at <= seconds).map_or(0, |(_, units)| *units);
        // (27 ms among the first, 202 among ten thousand: under eight frames a second.)
        let seen = play_with(&mut b, |part, seconds| if part == "war" { among(there(seconds), 0.02) } else { frame(10.0) });
        assert_eq!(seen.last(), Some(&Next::Finish));
        assert_eq!(seen.iter().filter(|n| **n == Next::Picture).count(), 2);
        let r = report(&b);
        assert_eq!(r.war.iter().map(|size| size.units).collect::<Vec<_>>(), report::WAR[..4]);
        assert!(r.battle(60.0) == Some(report::Battle::Under(1_250)) && matches!(r.battle(30.0), Some(report::Battle::About(units)) if (1_250..2_500).contains(&units)), "{:?} {:?}", r.battle(60.0), r.battle(30.0));
    }

    /// A stress test plays the storm to its copy, then the same seconds of it round after round, each measured.
    #[test]
    fn a_stress_test_goes_round_and_round() {
        let mut b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Stress, false, |_| true).unwrap();
        // (Slower by a tenth from its fourth minute on.)
        let since = std::cell::Cell::new(0.0f32);
        let seen = play_with(&mut b, |part, _| {
            let f = frame(if since.get() > 240.0 { 11.0 } else { 10.0 });
            since.set(since.get() + if part == "steady" { f.ms / 1000.0 } else { 0.0 });
            f
        });
        let rounds = (STRESS_FOR / ROUND) as usize;
        assert!(seen.iter().filter(|n| **n == Next::Again).count() + 1 >= rounds, "{}", seen.len());
        let r = report(&b);
        assert_eq!(r.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), report::STRESS_PARTS);
        assert!(r.rounds.len() >= rounds && r.rounds.iter().all(|round| round.frames > 900), "{}", r.rounds.len());
        assert!((r.steadiness().unwrap() - 10.0 / 11.0).abs() < 0.005, "{:?}", r.steadiness());
        assert!(r.war.is_empty() && r.levels.is_empty());
    }

    /// Every scene reads, and leaves out what an install without the expansions lacks.
    #[test]
    fn the_scenes_read_and_leave_out_the_expansions() {
        let b = Benchmark::new(std::env::temp_dir().join("bench.json"), Mode::Full, false, |kind| !kind.eq_ignore_ascii_case("CORKROG")).unwrap();
        assert_eq!(b.left_out, ["CORKROG"]);
        assert!(b.scenes.iter().all(|s| s.units.iter().all(|u| !u.kind.eq_ignore_ascii_case("CORKROG"))));
        // Each scene's ids are the report's, and their pictures come inside their lengths.
        assert_eq!(SCENES.map(|s| s.id).to_vec(), report::FULL_PARTS.iter().copied().filter(|p| !report::TESTS.contains(p)).collect::<Vec<_>>());
        assert!(SCENES.iter().all(|s| s.picture_at > SETTLE && s.picture_at < s.seconds));
        // (Each with its caption, in the same order.)
        assert_eq!(SCENES.map(|s| s.id), ta_ui::benchmark::SCENES.map(|s| s.id));
        // The storm's tests come from seconds it plays.
        assert!(TEST_FROM + TEST_SETTLE + TEST_MEASURE < SCENES[scene_index("highland")].seconds);
    }
}
