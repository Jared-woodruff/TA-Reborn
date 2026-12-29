//! The pictures of battles on the launcher's Play page (`--launcher-pictures <folder> --shots <set>/<picture>,...`): TA's
//! units may not come with TA Reborn, so every player's own game takes them, from the player's own copy of TA. The launcher
//! starts it so when nothing else goes on (its `scenes.rs`): no window is shown, no sound made, nothing written but the
//! pictures, no mod on. Each scene (`apps/ta_game/launcher_pictures/<picture>.toml`, a staged scene with a `[picture]`:
//! `stage.rs`) is played to its moment, undrawn, and stands still there while each set asked for takes its picture of it in
//! its own look: from above in TA's art, from over the battlefield in Reborn's, as the player has it mixed.
//!
//! While writing a scene: `TA_PICTURE_SCENES=<folder>` reads the scenes from there, and `classic`, `reborn` and `own` are
//! sets that need no `look.toml`:
//!
//! ```text
//! ta-reborn --launcher-pictures <folder> --shots classic/battle,reborn/battle
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, ensure};
use ta_config::pictures::{Look, Shot, Subject, Taken};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::{LoadProgress, SHORT_OF_MEMORY_AT_START, State, Transition, WornSkins, apply_effect_settings, art_styles, set_camera_style};
use crate::Args;
use crate::stage::Stage;

/// How far a frame moves the battle on (seconds): a tick of it.
pub const FRAME: f32 = 1.0 / 30.0;
/// Frames drawn small, unseen, in a look just put on before its picture is taken: its pipelines made, its shadows filled.
const FIRST_FRAMES: u32 = 2;
/// A picture is taken this many times as large as it is kept, where the graphics card is one of its own.
const FINE: u32 = 2;
const QUALITY: u8 = 90;

static RUNNING: AtomicBool = AtomicBool::new(false);

/// Whether this is such a run (the battle's interface and its icons stay out of the pictures).
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// The scene of a picture.
fn scene(subject: Subject) -> Result<Stage> {
    let text = match subject {
        Subject::Battle => include_str!("../../launcher_pictures/battle.toml"),
        Subject::Skirmish => include_str!("../../launcher_pictures/skirmish.toml"),
        Subject::Campaign => include_str!("../../launcher_pictures/campaign.toml"),
        Subject::Scenarios => include_str!("../../launcher_pictures/scenarios.toml"),
        Subject::Conquest => include_str!("../../launcher_pictures/conquest.toml"),
        Subject::Multiplayer => include_str!("../../launcher_pictures/multiplayer.toml"),
        Subject::Tutorial => include_str!("../../launcher_pictures/tutorial.toml"),
    };
    let stage = match std::env::var_os("TA_PICTURE_SCENES") {
        Some(folder) => Stage::load(&Path::new(&folder).join(subject.id()).with_extension("toml"))?,
        None => Stage::parse(text).with_context(|| format!("the scene of the launcher's {}", subject.id()))?,
    };
    ensure!(stage.picture.is_some(), "the scene of the launcher's {} says nothing of its [picture]", subject.id());
    Ok(stage)
}

/// Every picture's scene, by its name.
#[cfg(test)]
pub(crate) fn scenes() -> Vec<(String, Stage)> {
    Subject::ALL.into_iter().map(|subject| (subject.id().to_string(), scene(subject).unwrap())).collect()
}

/// What the run is asked for: each battle once, with the sets that want a picture of it and what each is taken with.
pub struct Sitting {
    folder: PathBuf,
    battles: Vec<(Subject, Vec<(String, Taken)>)>,
}

impl Sitting {
    /// Those `args` ask for, for a player whose settings are `config`.
    pub fn of(args: &Args, config: &ta_config::Config) -> Result<Option<Sitting>> {
        let Some(folder) = args.launcher_pictures.clone() else { return Ok(None) };
        let mut battles: Vec<(Subject, Vec<(String, Taken)>)> = Vec::new();
        for Shot { set, subject } in &args.shots {
            let taken = match set.as_str() {
                "classic" => Taken::with(Look::Classic, config),
                "reborn" => Taken::with(Look::Reborn, config),
                "own" => Taken::with(Look::Own, config),
                set => Taken::read(&folder, set).with_context(|| format!("what the pictures {set} are taken with"))?,
            };
            match battles.iter_mut().find(|(s, _)| s == subject) {
                Some((_, sets)) => sets.push((set.clone(), taken)),
                None => battles.push((*subject, vec![(set.clone(), taken)])),
            }
        }
        ensure!(!battles.is_empty(), "--launcher-pictures: no picture asked for (--shots)");
        RUNNING.store(true, Ordering::Relaxed);
        Ok(Some(Sitting { folder, battles }))
    }

    /// The settings the game starts with: the first picture's, in a window nobody sees (no larger than it need be), and
    /// nothing kept of the battles.
    pub fn settings(&self, c: &mut ta_config::Config) {
        c.graphics = ta_config::Graphics { window_mode: ta_config::WindowMode::Windowed, width: 640, height: 360, ..self.battles[0].1[0].1.graphics.clone() };
        c.gameplay.autosave = false;
        c.gameplay.gamepad = false;
        c.gameplay.companion = false;
    }

    /// The first battle's scene.
    pub fn first(&self) -> Result<Stage> {
        scene(self.battles[0].0)
    }
}

/// A scene standing for its pictures, and the frame's wanted.
pub struct Posing {
    pub stage: Stage,
    /// From above, in TA's view: the middle of the picture on the ground, and how wide a stretch of land it shows.
    above: Option<[f32; 3]>,
    /// This frame's picture is wanted, this large.
    pub wanted: Option<(u32, u32)>,
    /// What came of it.
    pub shot: Option<ta_render::Screenshot>,
}

impl Posing {
    pub fn new(stage: Stage) -> Posing {
        Posing { stage, above: None, wanted: None, shot: None }
    }

    /// The camera over the battle, in place of the scene's own, for a picture from above.
    pub fn place(&self, camera: &mut ta_render::Camera) {
        let Some([x, z, across]) = self.above else { return };
        set_camera_style(camera, ta_config::CameraStyle::Classic);
        (camera.focus.x, camera.focus.z) = (x, z);
        camera.zoom = camera.viewport.x / across.max(1.0);
    }
}

/// The program while it takes them: everything done as the event loop comes up, and out of it again.
struct Studio {
    args: Args,
    vfs: std::sync::Arc<ta_vfs::Vfs>,
    mods: crate::record_mods::InPlay,
    config: ta_config::Config,
    sitting: Sitting,
    done: Option<Result<()>>,
}

impl ApplicationHandler for Studio {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.done.is_none() {
            self.done = Some(self.work(event_loop));
        }
        event_loop.exit();
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}
}

impl Studio {
    fn work(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let started = std::time::Instant::now();
        let (window, gpu, settings) = State::begin(event_loop, &self.args, &self.config)?;
        ensure!(ta_render::can_allocate(&gpu.device), "{}", ta_ui::i18n::t(SHORT_OF_MEMORY_AT_START));
        // (Nothing is ever shown on it; but the renderer waits for it, `Gpu::open`.)
        gpu.configure_surface();
        // (A card with memory of its own draws them finer than they are kept.)
        let fine = if gpu.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu { FINE } else { 1 };
        // (Nobody is told how far it is.)
        let (words, _) = std::sync::mpsc::channel();
        let status = LoadProgress { words, screen: egui::Context::default() };
        let first = self.sitting.first()?;
        let prepared = State::prepare(self.args.clone(), self.vfs.clone(), self.mods.clone(), settings, gpu, None, status, Some(first.clone()))?;
        let mut state = State::finish(window, &self.args, prepared, None)?;
        log::info!("the launcher's pictures: ready in {:.1} s", started.elapsed().as_secs_f32());
        for (n, (subject, sets)) in self.sitting.battles.iter().enumerate() {
            let begun = std::time::Instant::now();
            // (The first battle came with the start.)
            if n == 0 {
                state.posing = Some(Posing::new(first.clone()));
                state.stage_begin();
            } else {
                state.next_scene(scene(*subject)?, event_loop)?;
            }
            state.play_to_the_moment(event_loop)?;
            for (set, taken) in sets {
                let picture = state.photograph(taken, subject.size(), fine, event_loop)?;
                let shot = Shot { set: set.clone(), subject: *subject };
                ta_config::write_atomic_bytes(&shot.file(&self.sitting.folder), &picture).with_context(|| format!("the picture {shot}"))?;
            }
            log::info!("the launcher's pictures: {} in {} looks in {:.1} s", subject.id(), sets.len(), begun.elapsed().as_secs_f32());
        }
        Ok(())
    }
}

impl State {
    /// The next scene's battle in place of the last one's.
    fn next_scene(&mut self, stage: Stage, event_loop: &ActiveEventLoop) -> Result<()> {
        let setup = stage.setup(None, &self.assets)?;
        self.script.clear();
        self.game.paused = false;
        self.apply_transition(Transition::StartGame(setup), event_loop)?;
        self.renderer.hand_over_models();
        self.game.speed = 1.0;
        self.game.chatter = None;
        set_camera_style(&mut self.camera, ta_config::CameraStyle::Modern);
        self.posing = Some(Posing::new(stage));
        self.stage_begin();
        Ok(())
    }

    /// The scene played, undrawn, to where its picture is taken, and stopped there.
    fn play_to_the_moment(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let at = self.posing.as_ref().and_then(|p| p.stage.picture.as_ref()).map_or(0.0, |p| p.at);
        // (A battle that would not go on is no reason to stay for ever.)
        for _ in 0..(at / FRAME) as u32 + 120 {
            if self.stage.as_ref().is_none_or(|run| run.seconds(&self.game) >= at) {
                break;
            }
            self.unseen_frame(event_loop)?;
        }
        self.game.paused = true;
        Ok(())
    }

    /// A frame of the battle that goes nowhere but into a picture, if one is wanted of it.
    fn unseen_frame(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        ensure!(!ta_render::gpu::device_lost(), "the graphics card stopped working");
        // (Pictures nobody asked for are not worth the last of a computer's memory.)
        ensure!(!self.out_of_memory(), "the computer's memory is running out");
        // (Whatever the battle would lead to: it leads nowhere.)
        self.pending = None;
        self.frame(event_loop)
    }

    /// The scene as it stands in the look `taken` says: a JPEG of `size`, taken `fine` times as large.
    fn photograph(&mut self, taken: &Taken, size: (u32, u32), fine: u32, event_loop: &ActiveEventLoop) -> Result<Vec<u8>> {
        let before = std::mem::replace(&mut self.settings.graphics, taken.graphics.clone());
        self.settings.gameplay.colour_blind = taken.colour_blind;
        let (units, world) = art_styles(&taken.graphics);
        {
            let renderer = &mut *self.renderer;
            renderer.set_art_style(units, world);
            apply_effect_settings(&taken.graphics, &mut renderer.lighting, &mut renderer.post.settings);
            renderer.lighting.terrain_relight = taken.graphics.terrain_relight;
            if taken.graphics.camera == ta_config::CameraStyle::Modern {
                renderer.make_ground();
            }
        }
        if WornSkins::ids(&taken.graphics) != WornSkins::ids(&before) {
            self.wear_skins();
        }
        // The camera: over it all in TA's view, or the scene's own.
        self.camera.viewport = glam::Vec2::new(size.0 as f32, size.1 as f32);
        let classic = taken.graphics.camera == ta_config::CameraStyle::Classic;
        if !classic {
            set_camera_style(&mut self.camera, ta_config::CameraStyle::Modern);
        }
        let take = |state: &mut State, wanted: (u32, u32)| -> Result<Option<ta_render::Screenshot>> {
            let Some(posing) = state.posing.as_mut() else { return Ok(None) };
            posing.above = posing.stage.picture.as_ref().filter(|_| classic).map(|p| p.above);
            posing.wanted = Some(wanted);
            state.unseen_frame(event_loop)?;
            Ok(state.posing.as_mut().and_then(|p| p.shot.take()))
        };
        for _ in 0..FIRST_FRAMES {
            take(self, (size.0 / 4, size.1 / 4))?;
        }
        // (Refused so large, for want of memory: as it is kept.)
        let shot = match take(self, (size.0 * fine, size.1 * fine))? {
            Some(shot) => shot,
            None => take(self, size)?.context("the graphics card has not the memory for a picture")?,
        };
        jpeg(shot, size)
    }
}

/// `shot`, a JPEG of `size`.
fn jpeg(shot: ta_render::Screenshot, size: (u32, u32)) -> Result<Vec<u8>> {
    let whole = image::RgbaImage::from_raw(shot.width, shot.height, shot.rgba).context("a picture of another size than it says")?;
    let whole = image::DynamicImage::ImageRgba8(whole).to_rgb8();
    let kept = if (shot.width, shot.height) == size { whole } else { image::imageops::resize(&whole, size.0, size.1, image::imageops::FilterType::CatmullRom) };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY).encode_image(&kept)?;
    Ok(out)
}

/// Takes the pictures `sitting` asks for and comes back.
pub fn run(args: Args, vfs: ta_vfs::Vfs, mods: crate::record_mods::InPlay, config: ta_config::Config, sitting: Sitting) -> Result<()> {
    let mut builder = winit::event_loop::EventLoop::builder();
    // (No icon in a Mac's Dock, and the launcher stays in front.)
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS as _};
        builder.with_activation_policy(ActivationPolicy::Accessory).with_activate_ignoring_other_apps(false).with_default_menu(false);
    }
    let event_loop = builder.build()?;
    let mut studio = Studio { args, vfs: std::sync::Arc::new(vfs), mods, config, sitting, done: None };
    event_loop.run_app(&mut studio)?;
    let done = studio.done.take().unwrap_or_else(|| Err(anyhow::anyhow!("the pictures were not taken: the program was closed first")));
    // (As the game ends: `app::run`.)
    #[cfg(unix)]
    if done.is_ok() {
        super::end_process();
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser as _;

    fn args(shots: &str) -> Args {
        Args::try_parse_from(["ta-reborn", "--launcher-pictures", "pictures", "--shots", shots]).unwrap()
    }

    /// Every picture has its scene: one that reads, on a map of TA Reborn's own (every player has those), dry, with what an
    /// expansion brought left out where it is not installed, and a moment to take it at.
    #[test]
    fn every_picture_has_its_scene() {
        for subject in Subject::ALL {
            let stage = scene(subject).unwrap();
            let map = stage.map.as_deref().unwrap_or_default();
            let ours = ta_vfs::builtin_dir().expect("TA Reborn's own content").join("maps").join(map).with_extension("tnt");
            assert!(ours.is_file(), "{subject:?}: {map:?} is no map of TA Reborn's own");
            assert_eq!((stage.missing, stage.rain, stage.hud), (crate::stage::Missing::Skip, Some(false), false), "{subject:?}");
            let picture = stage.picture.unwrap();
            assert!(picture.at > 0.0 && picture.at <= 40.0 && picture.above[2] >= 300.0, "{subject:?}: {picture:?}");
            // (The free camera, which sets all of a view: a path leaves what it does not name as the picture before had it.)
            assert!(!stage.camera.keys.is_empty(), "{subject:?}: no [[camera.key]]");
        }
    }

    /// A battle is played once for all the looks it is wanted in, in the order the launcher asks.
    #[test]
    fn each_battle_is_played_once_for_all_its_looks() {
        let config = ta_config::Config::default();
        let sitting = Sitting::of(&args("reborn/battle,reborn/skirmish,classic/battle,classic/tutorial"), &config).unwrap().unwrap();
        let asked: Vec<(Subject, Vec<&str>)> = sitting.battles.iter().map(|(s, sets)| (*s, sets.iter().map(|(set, _)| set.as_str()).collect())).collect();
        assert_eq!(asked, [(Subject::Battle, vec!["reborn", "classic"]), (Subject::Skirmish, vec!["reborn"]), (Subject::Tutorial, vec!["classic"])]);
        // (The game starts in the first one's look, in no window the player would see.)
        let mut c = ta_config::Config::default();
        c.graphics.window_mode = ta_config::WindowMode::Fullscreen;
        sitting.settings(&mut c);
        assert_eq!((c.graphics.window_mode, c.graphics.unit_style), (ta_config::WindowMode::Windowed, ta_config::ArtStyle::Reborn));
        assert!(!c.gameplay.autosave && !c.gameplay.companion);
        // (A set nobody told what it is taken with is not guessed at.)
        assert!(Sitting::of(&args("reborn-0123/battle"), &config).is_err());
        assert!(Sitting::of(&Args::try_parse_from(["ta-reborn"]).unwrap(), &config).unwrap().is_none());
    }

    #[test]
    fn a_run_for_pictures_is_asked_for_whole() {
        assert!(Args::try_parse_from(["ta-reborn", "--launcher-pictures", "pictures"]).is_err(), "which pictures?");
        assert!(Args::try_parse_from(["ta-reborn", "--shots", "classic/battle"]).is_err(), "into what folder?");
        assert!(Args::try_parse_from(["ta-reborn", "--launcher-pictures", "pictures", "--shots", "classic/nothing"]).is_err());
        assert!(Args::try_parse_from(["ta-reborn", "--launcher-pictures", "pictures", "--shots", "../battle"]).is_err());
    }
}
