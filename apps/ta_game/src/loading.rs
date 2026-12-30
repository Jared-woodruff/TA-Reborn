//! Main-thread loading presentation, using the game's own window and GPU. The full
//! renderer can compile pipelines and load assets on a worker while this small egui
//! renderer keeps showing progress, animating, resizing and receiving window events.
//!
//! The game itself starts under a world at war seen from orbit, the sun coming up over it as the
//! loading goes, or under the film of a menu theme that has one (`world.rs`); a battle has its map on
//! the war room's table (`scene.rs`). Both go on over the first frames of what they loaded
//! (`arrival.rs`). What is left has the bay (`ta_ui::loading`): the benchmark, a staged scene, a menu
//! theme where no film plays, and a graphics card that refuses either.

pub mod arrival;
pub mod flight;
pub mod scene;
pub mod steps;
pub mod told;
pub mod world;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use ta_render::Camera;
use ta_render::gpu::Gpu;
use ta_render::orbit::Orbit;
use ta_render::sand_table::{Fog, Ground};
use ta_ui::loading::battle::{BattleCard, Telling};
use ta_ui::loading::{LoadingKind, LoadingScreen};
use winit::event::WindowEvent;
use winit::window::Window;

use flight::Moment;
use scene::Scene;
use told::Place;
use world::World;

/// What the loading screen tells of a battle, for the companion screen to tell too.
#[derive(Clone, Copy)]
pub struct Tells<'a> {
    pub card: &'a BattleCard,
    /// How far the loading is (0..1).
    pub come: f32,
    /// Whose side it is dressed in, in a menu theme ([`told::Told::side`]).
    pub side: Option<&'a str>,
    /// The ground on the table, once it is there, and who starts where on it.
    pub land: Option<(&'a Ground, &'a [Place])>,
}

pub struct LoadingHost {
    window: Arc<Window>,
    gpu: Gpu,
    ctx: egui::Context,
    input: egui_winit::State,
    /// None when the graphics card refused it (`ui_renderer`): the background alone is drawn.
    renderer: Option<egui_wgpu::Renderer>,
    screen: LoadingScreen,
    kind: LoadingKind,
    status: String,
    detail: String,
    since: Instant,
    occluded: bool,
    /// When the screen began to go (on its own clock), the loading done: the words and the
    /// emblem fade off the bay for [`LoadingHost::outro`] before what was loaded comes up.
    leaving_since: Option<f64>,
    /// The graphics card refused the interface its memory once: drawn without it since.
    short: bool,
    /// Explicit developer capture only; ordinary loading never reads the GPU back.
    captures: Option<LoadingCaptures>,
    /// What it is drawn in where a menu theme is in use (MENU THEME): its colours, every mesh of the screen moved onto
    /// them, its make of the steelwork and its letters.
    suit: Option<crate::menu_theme::Suit>,
    /// A battle's own screen, its map on the table.
    scene: Option<Scene>,
    /// The game's own, the world from orbit: over a battle's, the game starting straight into one.
    /// Without either (none is loading, or the graphics card refuses it) the bay.
    world: Option<World>,
    /// What draws that, for the next time: kept here once it has gone.
    orbit: Option<Arc<Orbit>>,
    /// Since when (on its own clock) what it loads is there: the rest of the way is quick.
    loaded: Option<f64>,
    /// The player's INTERFACE SCALE: it is as large as that where the window has room for it.
    scale: f32,
    /// How long the graphics card's driver has held the start up (seconds, on the world's clock).
    driver: f64,
    /// The screen's own clock (seconds): its frames', which a capture's are a steady step apart on.
    clock: f64,
    drawn: Option<Instant>,
    /// Its frames so far, and the longest anyone waited for one (seconds; [`Self::tell_frames`]).
    frames: u32,
    longest: f32,
    /// How far the rail along its foot is filled; and how much of the whole the loading is (less than
    /// all of it for a saved game, whose battle is then played again to where it was saved).
    come: f32,
    share: f32,
    /// Where that rail stands as the loading begins and where once it is done (0 and 1): two loadings that
    /// follow each other under one world share it ([`Self::set_rail`]).
    rail: (f32, f32),
    /// What it was last laid out as, to be drawn; and what the interface is done with once it was.
    laid_out: Option<LaidOut>,
    spent: Vec<egui::TextureId>,
    /// CANCEL was pressed on it, over a battle still catching up.
    way_out: bool,
    /// The graphics card is part of the processor (or is one): what it draws takes from the loading.
    shared_card: bool,
}

/// The screen's interface laid out for a frame, ready to be drawn.
struct LaidOut {
    primitives: Vec<egui::ClippedPrimitive>,
    descriptor: egui_wgpu::ScreenDescriptor,
}

/// Who asks for a frame of the screen, and what is behind it.
enum Behind<'a> {
    /// Nothing: a battle, or anything else, is loading.
    Loading,
    /// The game's menus, or whatever else it shows once it has started.
    Menus,
    /// The battle it loaded, seen by this camera; or one still catching up with where it was saved
    /// (no camera), how far it is and what is said of that. And what the player's side sees of it.
    Battle(Option<&'a Camera>, Option<CatchingUp<'a>>, Option<Fog<'a>>),
}

/// How far a saved game is with the battle played so far (0..1), and what is said meanwhile: the
/// stage, and what else the player should know.
#[derive(Clone, Copy, Debug)]
pub struct CatchingUp<'a> {
    pub come: f32,
    pub status: &'a str,
    pub detail: &'a str,
}

impl LoadingHost {
    pub fn init_accessibility(&mut self, event_loop: &winit::event_loop::ActiveEventLoop,
        proxy: winit::event_loop::EventLoopProxy<egui_winit::accesskit_winit::Event>,
        adapter: Option<egui_winit::accesskit_winit::Adapter>, active: bool)
    {
        self.input.accesskit = adapter;
        if self.input.accesskit.is_none() { self.input.init_accesskit(event_loop, &self.window, proxy); }
        if active { self.ctx.enable_accesskit(); }
    }

    pub fn take_accessibility(&mut self) -> Option<egui_winit::accesskit_winit::Adapter> {
        self.input.accesskit.take()
    }

    /// What speaks for the window to a screen reader (`active`: one listens) is this screen's (`mine`), or
    /// again the `game`'s that it lies over.
    pub fn read_out(&mut self, game: &mut egui_winit::State, mine: bool, active: bool) {
        let (from, to) = if mine { (game, &mut self.input) } else { (&mut self.input, game) };
        let Some(adapter) = from.accesskit.take() else { return };
        from.egui_ctx().disable_accesskit();
        if active { to.egui_ctx().enable_accesskit(); }
        to.accesskit = Some(adapter);
    }

    /// What speaks for the window is this screen's.
    pub fn is_read_out(&self) -> bool {
        self.input.accesskit.is_some()
    }

    pub fn accessibility_event(&mut self, event: egui_winit::accesskit_winit::WindowEvent) {
        crate::accessibility::native_event(&mut self.input, event);
        self.window.request_redraw();
    }
    /// Whether the window's surface has been configured (see `Gpu::open`).
    pub fn surface_configured(&self) -> bool {
        self.gpu.surface_configured()
    }

    /// Configures the window's surface if it never was (see `Gpu::open`): while the worker
    /// builds a renderer, before it submits anything.
    pub fn configure_surface(&self) {
        self.gpu.configure_surface();
    }

    /// `gpu` is normally [`Gpu::loading_clone`]. While this host is drawing, the worker
    /// must not acquire, configure or present the shared surface. Creating GPU resources
    /// and uploading assets on the worker remains safe.
    pub fn new(window: Arc<Window>, gpu: Gpu, kind: LoadingKind, scale: f32) -> Self {
        let ctx = loading_context(scale);
        // (The menus have the great logo's pictures from it: `Arrival::lend_logo`.)
        ta_ui::logo::lend(&ctx);
        ta_ui::seasonal::lend(&ctx);
        let captures = LoadingCaptures::from_env();
        // A transition can begin while the existing window is already unfocused. (Not when its
        // frames are being shot, `TA_LOADING_SHOTS`: a capture's window has no focus, and its
        // pictures are of the screen as the player sees it, moving.)
        ta_ui::motion::set_still(&ctx, !window.has_focus() && captures.is_none());
        let input = egui_winit::State::new(
            ctx.clone(), egui::ViewportId::ROOT, &window,
            Some(window.scale_factor() as f32), None,
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let renderer = ui_renderer(&gpu.device, gpu.config.format, egui_wgpu::RendererOptions {
            msaa_samples: 1, depth_stencil_format: None, dithering: true, ..Default::default()
        });
        let short = renderer.is_none();
        let card = gpu.adapter.get_info();
        let shared_card = card.device_type != wgpu::DeviceType::DiscreteGpu;
        let mut screen = LoadingScreen::new(kind);
        screen.set_long_starts(card.backend == wgpu::Backend::Dx12);
        Self {
            window, gpu, ctx, input, renderer, screen, kind, short,
            status: ta_ui::i18n::t("Starting TA Reborn").to_owned(), detail: String::new(),
            since: Instant::now(), occluded: false, leaving_since: None, captures, suit: None,
            scene: None, world: None, orbit: None, loaded: None, scale: if scale.is_finite() { scale } else { 1.0 }, driver: 0.0, clock: 0.0, drawn: None, frames: 0, longest: 0.0, come: 0.0, share: 1.0, rail: (0.0, 1.0), laid_out: None, spent: Vec::new(), way_out: false, shared_card,
        }
    }

    pub fn shared_card(&self) -> bool {
        self.shared_card
    }

    /// The graphics are at their lowest level: it goes as easy on the card as on one in the processor.
    pub fn spare_the_card(&mut self) {
        self.shared_card = true;
    }

    /// The screen's interface, for what is made ready to be shown on it elsewhere.
    pub fn interface(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// Reduced motion.
    pub fn plain(&self) -> bool {
        ta_ui::motion::reduced(&self.ctx)
    }

    /// The battle that is loading has a screen of its own (before the first frame: what it takes over
    /// from the page it was started from is that page's last picture). `ticks` of it are played again
    /// once it is loaded (a saved game's).
    pub fn set_scene(&mut self, scene: Scene, ticks: u64) {
        self.scene = Some(scene);
        // (As long as a load, some two and a half thousand ticks of an average battle.)
        self.share = (1.0 / (1.0 + ticks as f32 / 2500.0)).max(0.06);
    }

    pub fn has_scene(&self) -> bool {
        self.scene.is_some()
    }

    /// What it tells of the battle that is loading: none where that has no screen of its own.
    pub fn told(&self) -> Option<Tells<'_>> {
        self.scene.as_ref().map(|scene| Tells { card: scene.card(), come: self.filled(), side: scene.side(), land: scene.land() })
    }

    /// Its loading takes the rail along its foot from `from` to `to` (each 0..1): the rest is another's.
    pub fn set_rail(&mut self, from: f32, to: f32) {
        self.rail = (from, to);
    }

    /// How far the rail along its foot is filled (0..1).
    fn filled(&self) -> f32 {
        ta_ui::motion::lerp(self.rail.0, self.rail.1, self.come)
    }

    /// The game itself starts under a world of its own, or goes back to its menus under it.
    pub fn set_world(&mut self, world: World) {
        self.world = Some(world);
    }

    pub fn world(&mut self) -> Option<&mut World> {
        self.world.as_mut()
    }

    /// What draws the world from orbit, once it was made, whether that is still to be seen or not.
    pub fn orbit(&self) -> Option<Arc<Orbit>> {
        self.world.as_ref().and_then(World::orbit).or_else(|| self.orbit.clone())
    }

    /// The world leaves this screen for another.
    pub fn carry_world(&mut self) -> Option<World> {
        let filled = self.filled();
        self.world.take().map(|world| world.carried(filled))
    }

    pub fn has_world(&self) -> bool {
        self.world.is_some()
    }

    /// How many times as wide as it is tall the window is.
    fn aspect(&self) -> f32 {
        let size = self.window.inner_size();
        size.width.max(1) as f32 / size.height.max(1) as f32
    }

    /// What it loads is there: the screen has the rest of its way to go ([`Self::finished`]).
    pub fn loaded(&mut self) {
        self.loaded.get_or_insert(self.clock);
    }

    /// The world's sun is up and the name built: what was loaded can take over from it. (Two seconds after
    /// that is there it does so whatever the sun does: nobody is to wait for ever.)
    pub fn finished(&self) -> bool {
        self.world.as_ref().is_none_or(World::risen) || self.loaded.is_some_and(|since| self.clock - since > 2.0)
    }

    /// What of the battle's own screen is over (none: it has none).
    pub fn moment(&self) -> Option<Moment> {
        self.scene.as_ref().map(Scene::moment)
    }

    /// There is nothing left of the world over what it loaded.
    pub fn world_gone(&self) -> bool {
        self.world.as_ref().is_none_or(World::gone)
    }

    /// Tells the log how smoothly it ran (`RUST_LOG=ta_reborn::loading=debug`).
    pub fn tell_frames(&self) {
        log::debug!("the loading screen's {} frames in {:.2} s, the longest wait for one {:.0} ms", self.frames, self.elapsed(), self.longest * 1000.0);
    }

    /// The player has seen enough of the battle's own screen: the battle, as soon as it is there.
    pub fn cut_short(&mut self) {
        if let Some(scene) = &mut self.scene {
            scene.cut_short();
        }
        // (Of the world, over what it loaded: while it loads there is nothing to see instead.)
        if self.loaded.is_some() && let Some(world) = &mut self.world {
            world.cut_short();
        }
    }

    /// A capture's loading not over yet on its own clock (`TA_LOADING_TAKES`).
    pub fn held_back(&self) -> bool {
        self.captures.as_ref().is_some_and(|c| c.takes.is_some_and(|takes| self.clock < takes))
    }

    /// The screen in a menu theme's look (MENU THEME): its colours, and `picture` (its own, as
    /// the menus showed it) behind the bay.
    pub fn set_look(&mut self, look: crate::menu_theme::LoadingLook) {
        let picture = look.picture.map(|p| self.ctx.load_texture("loading picture", p, egui::TextureOptions::LINEAR));
        self.screen.set_picture(picture);
        self.suit = Some(look.suit);
    }

    /// How long the screen takes to go once loading is done: none between a benchmark's scenes
    /// (its timings are the player's) or with reduced motion.
    fn outro(&self) -> f64 {
        if self.kind == LoadingKind::Benchmark || ta_ui::motion::reduced(&self.ctx) { 0.0 } else { 0.2 }
    }

    /// The loading is done: the screen begins to go (it has gone after [`Self::outro`]).
    pub fn leave(&mut self) {
        if self.leaving_since.is_none() {
            self.leaving_since = Some(self.elapsed());
            self.window.request_redraw();
        }
    }

    /// Whether the screen has gone (and what was loaded can come up).
    pub fn gone(&self) -> bool {
        self.leaving_since.is_some_and(|since| self.elapsed() - since >= self.outro())
    }

    /// How far the bay has gone (0 to 1).
    fn leaving(&self) -> f32 {
        match self.leaving_since {
            Some(since) if self.outro() > 0.0 => ((self.elapsed() - since) / self.outro()).clamp(0.0, 1.0) as f32,
            Some(_) => 1.0,
            None => 0.0,
        }
    }

    /// Actual loading work reported by the worker, already translated by the caller.
    pub fn set_stage(&mut self, status: impl Into<String>, detail: impl Into<String>) {
        self.status = status.into();
        self.detail = detail.into();
        self.window.request_redraw();
    }

    pub fn set_hint_offset(&mut self, offset: usize) {
        self.screen.set_hint_offset(offset);
    }

    pub fn set_seasonal(&mut self, settings: &ta_config::Launcher, reduced_flashes: bool) {
        self.screen.set_seasonal(settings, reduced_flashes);
        ta_ui::motion::set_reduced_flashes(&self.ctx, reduced_flashes);
    }

    pub fn set_reduced_motion(&self, reduced: bool) {
        ta_ui::motion::set_reduced(&self.ctx, reduced);
    }

    pub fn elapsed(&self) -> f64 {
        self.since.elapsed().as_secs_f64()
    }

    /// A window's event for the screen's own interface alone (over a battle, whose window it is).
    fn interface_event(&mut self, event: &WindowEvent) {
        let _ = self.input.on_window_event(&self.window, event);
        if let WindowEvent::Focused(focused) = event {
            ta_ui::motion::set_still(&self.ctx, !focused && self.captures.is_none());
        }
    }

    /// Forward window events here while loading. Close requests remain the application's
    /// responsibility; no game input is retained and played back after loading finishes.
    pub fn event(&mut self, event: &WindowEvent) {
        self.interface_event(event);
        // (Its next frame is drawn at the size the window has then. A window going into full screen as the game starts
        // tells one or two others on the way there: its pictures replaced for each, while the loader makes pipelines,
        // NVIDIA's driver stood still now and then, `ta_render::compiling`.)
        if let WindowEvent::Occluded(occluded) = event {
            self.occluded = *occluded;
        }
    }

    /// Paints and presents one loading frame. The caller shows the initially hidden
    /// window only after `true`, and drives redraws at a bounded rate while loading.
    /// Zero-size, minimized, occluded or temporarily unavailable surfaces return `false`.
    pub fn frame(&mut self) -> Result<bool> {
        let size = self.window.inner_size();
        // A hidden startup window may already be reported as occluded. Its first frame
        // still has to be drawn so the caller can reveal it without a white client area.
        if size.width == 0 || size.height == 0 || self.window.is_minimized() == Some(true)
            || (self.occluded && self.gpu.has_presented())
        {
            return Ok(false);
        }
        if self.gpu.config.width != size.width || self.gpu.config.height != size.height {
            self.gpu.resize(size.width, size.height);
        }
        let Some(frame) = self.gpu.acquire() else { return Ok(false) };
        // egui's shader writes display-encoded colour, as in the game's existing UI pass.
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let now = Instant::now();
        let real = self.drawn.replace(now).map_or(0.0, |last| (now - last).as_secs_f32());
        self.frames += 1;
        self.longest = self.longest.max(real);
        let dt = self.captures.as_ref().and_then(|c| c.step).unwrap_or(real);
        let come = match self.captures.as_ref().and_then(|c| c.takes) {
            Some(takes) => (self.clock / takes.max(1e-3)) as f32,
            None if self.loaded.is_some() => 1.0,
            None => steps::come(),
        };
        let mut commands = self.lay_out((size.width, size.height), dt, come.clamp(0.0, 1.0) * self.share, Behind::Loading);
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("loading screen") });
        self.encode(&mut encoder, &view, wgpu::LoadOp::Clear(wgpu::Color { r: 0.055, g: 0.051, b: 0.043, a: 1.0 }));
        let elapsed = if self.captures.as_ref().is_some_and(|c| c.step.is_some()) { self.clock } else { self.elapsed() };
        let capture = self.captures.as_mut().and_then(|shots| shots.encode(&self.gpu, &mut encoder, &frame.texture, elapsed));
        commands.push(encoder.finish());
        self.gpu.queue.submit(commands);
        self.window.pre_present_notify();
        self.gpu.present(frame);
        if let Some(capture) = capture {
            capture.save(&self.gpu)?;
        }
        Ok(true)
    }

    /// The screen `dt` seconds on, over what it loaded: a battle seen by `camera`, or one still catching
    /// up with where it was saved; or whatever else the game shows. Drawn into the game's frame by
    /// [`Self::encode_over`].
    fn over_the_game(&mut self, dt: f32, camera: &Camera, fog: Option<Fog>, catching_up: Option<CatchingUp>) {
        let size = self.window.inner_size();
        let come = catching_up.map_or(1.0, |c| self.share + (1.0 - self.share) * c.come);
        let camera = catching_up.is_none().then_some(camera);
        if size.width == 0 || size.height == 0 {
            // (Out of sight, its time goes on all the same.)
            if let Some(scene) = &mut self.scene {
                scene.step(dt, come, camera);
            }
            if let Some(world) = &mut self.world {
                world.step(dt, 1.0, true);
            }
            self.laid_out = None;
            return;
        }
        let behind = if self.scene.is_some() { Behind::Battle(camera, catching_up, fog) } else { Behind::Menus };
        let commands = self.lay_out((size.width, size.height), dt, come, behind);
        self.gpu.queue.submit(commands);
    }

    /// CANCEL pressed since it was last asked (over a battle still catching up).
    pub fn take_way_out(&mut self) -> bool {
        std::mem::take(&mut self.way_out)
    }

    /// Draws the screen as it was last laid out over the battle's frame in `view`.
    fn encode_over(&mut self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        self.encode(encoder, view, wgpu::LoadOp::Load);
    }

    /// Lays the screen out for a window of `size` pixels, `dt` seconds after it last was, the work
    /// having come so far: for [`Self::encode`] to draw. The commands are to be submitted no later
    /// than the frame that shows it (the map's picture is drawn by them).
    fn lay_out(&mut self, size: (u32, u32), dt: f32, come: f32, behind: Behind) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = self.renderer.as_mut() {
            for id in self.spent.drain(..) {
                renderer.free_texture(&id);
            }
        }
        self.clock += dt.max(0.0) as f64;
        // (Filled steadily, never back: what is told of the work goes in steps. What is left of the way
        // once it is done is quick.)
        self.come += (come.clamp(0.0, 1.0) - self.come).max(0.0) * (1.0 - (-dt * if self.loaded.is_some() { 24.0 } else { 8.0 }).exp());
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("loading screen's pictures") });
        let over_the_game = !matches!(behind, Behind::Loading);
        let (camera, catching_up, fog) = match behind {
            Behind::Loading | Behind::Menus => (None, None, None),
            Behind::Battle(camera, catching_up, fog) => (camera, catching_up, fog),
        };
        if let Some(world) = &mut self.world {
            if !over_the_game && steps::waits_for_the_card() { self.driver = world.time() as f64; }
            // (Before a battle it goes as soon as that has its map on the table under it.)
            world.step(dt, self.come, over_the_game || world.risen() && self.scene.as_ref().is_some_and(Scene::is_there));
            let drawn = match self.renderer.as_mut().filter(|_| !self.short) {
                Some(_) if world.gone() => Ok(false),
                Some(renderer) => world.draw(&self.gpu.device, &self.gpu.queue, &mut encoder, renderer, size, self.shared_card).map(|()| true),
                None => Err(anyhow::anyhow!("the graphics card refuses the interface")),
            };
            if !drawn.unwrap_or_else(|e| {
                log::warn!("no world on the loading screen: {e:#}");
                false
            }) && let Some(world) = self.world.take()
            {
                self.orbit = world.orbit().or(self.orbit.take());
                self.spent.extend(world.known_by());
            }
        }
        // (Under a world that has yet to go the scene's own time has yet to begin; then its words come, and
        // its map is there as the clouds part, the players' names on it once they have.)
        let (yet_to_begin, parted) = self.world.as_ref().map_or((false, 1.0), |world| (world.holds(), world.parted()));
        if let Some(scene) = &mut self.scene {
            scene.step(if yet_to_begin { 0.0 } else { dt }, come, camera);
            let drawn = match self.renderer.as_mut().filter(|_| !self.short) {
                Some(renderer) => scene.draw(&self.ctx, &self.gpu.device, &self.gpu.queue, &mut encoder, renderer, size, self.shared_card, fog),
                None => Err(anyhow::anyhow!("the graphics card refuses the interface")),
            };
            if let Err(e) = drawn {
                log::warn!("no map on the battle's loading screen: {e:#}");
                self.spent.extend(self.scene.take().into_iter().flat_map(Scene::known_by));
            }
        }
        // (Set before the window is measured in its points: this very frame is laid out for it.)
        let zoom = crate::app::ui_zoom_for(self.scale, size, self.window.scale_factor() as f32, false);
        self.ctx.options_mut(|options| options.zoom_factor = zoom);
        let mut raw = self.input.take_egui_input(&self.window);
        raw.time = Some(self.clock);
        let leaving = self.leaving();
        let (status, detail) = catching_up.map_or((self.status.as_str(), self.detail.as_str()), |c| (c.status, c.detail));
        let (mut way_out, filled) = (false, self.filled());
        self.suit.as_ref().map(|suit| suit.dress.clone()).unwrap_or_default().put_on(&self.ctx);
        let captured = self.captures.as_ref().is_some_and(|c| c.step.is_some());
        if let Some(world) = &mut self.world { world.play(&self.ctx, captured); }
        let mut output = self.ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx();
            match &self.scene {
                Some(scene) => {
                    scene.paint(ctx);
                    let moment = scene.moment();
                    let tags = scene.tags(ctx.viewport_rect(), parted);
                    if moment.words < 1.0 && !yet_to_begin {
                        // (What is told of a battle catching up is the player's to read: beside it.)
                        let hint = catching_up.map(|c| c.detail).filter(|d| !d.is_empty());
                        let telling = Telling { status, detail, come: filled, elapsed: scene.told_for() as f64, leaving: moment.words, tags: &tags, hint, driver: 0.0, brief: false };
                        self.screen.show_battle(ctx, scene.card(), &telling);
                    }
                    // (A long battle takes a while to play again: a way out of it, Escape too.)
                    if catching_up.is_some() {
                        let corner = egui::Area::new(egui::Id::new("loading_way_out")).order(egui::Order::Tooltip).anchor(egui::Align2::RIGHT_TOP, egui::vec2(-28.0, 24.0));
                        way_out |= corner.show(ctx, |ui| ui.add(ta_ui::widgets::ActionButton::secondary("CANCEL")).clicked()).inner;
                    }
                }
                // (The bay is a loading's: over what it loaded there is nothing left to show.)
                None if over_the_game || self.world.is_some() => {}
                None => self.screen.show_leaving(ctx, &self.status, &self.detail, Some(filled), self.clock, leaving),
            }
            if let Some(world) = &self.world {
                world.paint(ctx);
                if world.words() < 1.0 {
                    let telling = Telling { status: &self.status, detail: &self.detail, come: filled, elapsed: world.time() as f64, leaving: world.words(), tags: &[], hint: None, driver: self.driver, brief: world.brief() };
                    self.screen.show_opening(ctx, &telling, &world.sky(ctx.viewport_rect().aspect_ratio()));
                }
            }
        });
        crate::menu_theme::Dress::take_off();
        self.way_out |= way_out;
        // Publish the accessibility tree while keeping the benchmark pointer hidden. (Over what it
        // loaded the pointer and what is read out are the game's.)
        if !over_the_game || catching_up.is_some() {
            if matches!(self.kind, LoadingKind::Benchmark) { output.platform_output.cursor_icon = egui::CursorIcon::None; }
            self.input.handle_platform_output(&self.window, output.platform_output);
        }
        let pixels_per_point = output.pixels_per_point;
        let mut primitives = self.ctx.tessellate(output.shapes, pixels_per_point);
        if let Some(suit) = self.suit.as_mut() {
            suit.grade.apply(&mut primitives, None);
        }
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in deltas {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.update_texture(&self.gpu.device, &self.gpu.queue, id, &delta);
                }
            }
        }
        self.spent.extend(output.textures_delta.free.drain());
        let descriptor = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point };
        // (When the card refuses the interface its staging memory, egui-wgpu panics, and its buffers
        // may be left unmade: the loading screen goes on with its background alone, a new one made
        // at the next load.)
        let updated = match self.renderer.as_mut() {
            Some(renderer) if !self.short => ta_render::gpu::unless_short_of_memory(|| renderer.update_buffers(&self.gpu.device, &self.gpu.queue, &mut encoder, &primitives, &descriptor)),
            _ => None,
        };
        self.short |= updated.is_none();
        self.laid_out = updated.is_some().then_some(LaidOut { primitives, descriptor });
        let mut commands = updated.unwrap_or_default();
        commands.push(encoder.finish());
        commands
    }

    /// Draws what [`Self::lay_out`] laid out into `view`, over what `load` leaves there.
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("loading screen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view, resolve_target: None, depth_slice: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        }).forget_lifetime();
        if let (Some(renderer), Some(laid_out)) = (&self.renderer, &self.laid_out) {
            renderer.render(&mut pass, &laid_out.primitives, &laid_out.descriptor);
        }
    }
}

/// An interface's renderer, unless the graphics card refuses it the memory: egui-wgpu panics
/// making its buffers then (the `expect` in wgpu's `create_buffer_init`), so the card is asked
/// first and the making is guarded (the panic only logged: `ta_render::gpu::unless_short_of_memory`).
pub(crate) fn ui_renderer(device: &wgpu::Device, format: wgpu::TextureFormat, options: egui_wgpu::RendererOptions) -> Option<egui_wgpu::Renderer> {
    if !ta_render::can_allocate(device) {
        return None;
    }
    ta_render::gpu::unless_short_of_memory(|| egui_wgpu::Renderer::new(device, format, options))
}

/// Initialize zoom before egui-winit converts framebuffer pixels to logical points.
/// `set_zoom_factor` is for an existing context: its deferred change rescales the
/// previous viewport and overrides the next input rectangle. A fresh context has no
/// previous window bounds, so use the initial option here to keep its very first
/// presented loading frame inside the real window, including at enlarged UI scales.
fn loading_context(scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::install_compact(&ctx);
    // (Its wall is the menus': the same plates, before and after.)
    ta_ui::title::set_pages(&ctx, crate::menu::on_the_wall);
    ctx.options_mut(|options| options.zoom_factor = if scale.is_finite() { scale.clamp(0.5, 3.0) } else { 1.0 });
    ctx
}

/// `TA_LOADING_SHOTS=<directory>` records three actual swapchain frames per loading
/// screen: at its start, after 0.35 seconds and after 1.2 seconds (or at the seconds
/// `TA_LOADING_SHOT_TIMES=0,0.8,2.5` lists, while the screen is still up; `all`, every frame).
/// With `TA_CAPTURE_FPS` its frames are that far apart on its own clock however long they take to
/// save, and `TA_LOADING_TAKES=<seconds>` has the work take so long on it. The explicit
/// capture mode waits for GPU readback; it is for visual QA, never performance measurements.
struct LoadingCaptures {
    dir: PathBuf,
    host: u64,
    next: usize,
    /// None: every frame.
    times: Option<Vec<f64>>,
    step: Option<f32>,
    takes: Option<f64>,
}

impl LoadingCaptures {
    fn from_env() -> Option<Self> {
        static HOSTS: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::var_os("TA_LOADING_SHOTS").filter(|value| !value.is_empty())?;
        let asked = std::env::var("TA_LOADING_SHOT_TIMES").ok();
        let mut times: Vec<f64> = asked.as_deref()
            .map(|list| list.split(',').filter_map(|s| s.trim().parse().ok()).filter(|t: &f64| t.is_finite()).collect())
            .filter(|times: &Vec<f64>| !times.is_empty())
            .unwrap_or_else(|| vec![0.0, 0.35, 1.2]);
        times.sort_by(f64::total_cmp);
        let number = |name: &str| std::env::var(name).ok().and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 0.0);
        let step = number("TA_CAPTURE_FPS").map(|fps| (1.0 / fps) as f32);
        Some(Self {
            dir: PathBuf::from(dir), host: HOSTS.fetch_add(1, Ordering::Relaxed), next: 0,
            times: asked.is_none_or(|a| a.trim() != "all").then_some(times),
            // (Only on a steady clock: on the wall's the work takes as long as it does.)
            takes: number("TA_LOADING_TAKES").filter(|_| step.is_some()), step,
        })
    }

    fn encode(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture, elapsed: f64) -> Option<LoadingCapture> {
        if self.times.as_ref().is_some_and(|times| self.next >= times.len() || elapsed < times[self.next]) {
            return None;
        }
        let (width, height) = (texture.width(), texture.height());
        let padded = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("loading screenshot"), size: padded as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(height) },
        }, wgpu::Extent3d { width, height, depth_or_array_layers: 1 });
        let path = self.dir.join(match &self.times {
            Some(_) => format!("loading-{}-{:02}-{}.png", std::process::id(), self.host, self.next),
            None => format!("loading-{:02}-{:04}.png", self.host, self.next),
        });
        self.next += 1;
        Some(LoadingCapture { buffer, width, height, padded, path })
    }
}

struct LoadingCapture {
    buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    padded: u32,
    path: PathBuf,
}

impl LoadingCapture {
    fn save(self, gpu: &Gpu) -> Result<()> {
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).context("reading loading screenshot")?;
        let data = slice.get_mapped_range().context("mapping loading screenshot")?;
        let bgra = matches!(gpu.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut rgba = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        for row in 0..self.height {
            let start = (row * self.padded) as usize;
            for px in data[start..start + self.width as usize * 4].as_chunks::<4>().0 {
                let pixel = if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] };
                rgba.extend_from_slice(&pixel);
            }
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).context("creating loading screenshots directory")?;
        }
        image::save_buffer(&self.path, &rgba, self.width, self.height, image::ColorType::Rgba8).context("saving loading screenshot")?;
        log::info!("saved loading screenshot {}", self.path.display());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loading screen is TA Reborn's whatever battle it comes after: its interface, made while
    /// the battle's window letters its HUD in a mod's theme's font and the battle's palette is the
    /// theme's, has no such font, and draws in TA Reborn's palette.
    #[test]
    fn the_loading_screen_never_takes_a_battles_theme() {
        use ta_ui::theme::{Palette, Weight};
        let battle = egui::Context::default();
        crate::theme::install_compact(&battle);
        assert!(ta_ui::theme::set_battle_font(&battle, Some(Arc::new(ta_ui::theme::ui_face(Weight::Display).to_vec()))));
        ta_ui::theme::set_battle_palette(Palette::REBORN.themed(&|key| (key == "accent").then_some(egui::Color32::from_rgb(1, 2, 3))));
        let ctx = loading_context(1.0);
        assert!(!ta_ui::theme::has_battle_font(&ctx));
        assert_eq!(ta_ui::theme::pal(), Palette::REBORN);
        ta_ui::theme::set_battle_palette(Palette::REBORN);
    }

    #[test]
    fn first_loading_frame_uses_window_bounds_at_initial_ui_scale() {
        for (scale, native_dpi, pixels, expected_zoom) in [
            (1.0, 1.0, egui::vec2(1280.0, 720.0), 1.0),
            (1.5, 1.5, egui::vec2(1280.0, 720.0), 1.5),
            (0.1, 2.0, egui::vec2(1280.0, 720.0), 0.5),
            (9.0, 1.0, egui::vec2(1920.0, 1080.0), 3.0),
            (f32::NAN, 1.5, egui::vec2(1280.0, 720.0), 1.0),
            (f32::INFINITY, 1.0, egui::vec2(1280.0, 720.0), 1.0),
        ] {
            let ctx = loading_context(scale);
            let pixels_per_point = native_dpi * expected_zoom;
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, pixels / pixels_per_point);
            assert_eq!(ctx.zoom_factor(), expected_zoom, "zoom must be ready before egui-winit sizes its first input");
            let mut raw = egui::RawInput { screen_rect: Some(bounds), time: Some(0.0), ..Default::default() };
            raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(native_dpi);
            let mut output = ctx.run_ui(raw, |ui| {
                let actual = ui.ctx().viewport_rect();
                assert_eq!(actual.min, bounds.min);
                // egui rounds logical dimensions to physical pixels at fractional DPI.
                assert!((actual.width() - bounds.width()).abs() <= 1.0 / pixels_per_point
                    && (actual.height() - bounds.height()).abs() <= 1.0 / pixels_per_point,
                    "initial zoom must preserve the real window bounds: {actual:?} versus {bounds:?}");
                LoadingScreen::new(LoadingKind::Benchmark)
                    .show(ui.ctx(), "Preparing the next scene", "Combined arms on Sapphire Reach", 0.0);
            });
            output.textures_delta.clear();
            assert_eq!(output.pixels_per_point, pixels_per_point);
            let mut status_visible = false;
            for clipped in output.shapes {
                if let egui::Shape::Text(text) = clipped.shape {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    assert!(bounds.contains_rect(rect), "first-frame text outside {pixels:?} at zoom {expected_zoom}/DPI {native_dpi}: {:?}", text.galley.job.text);
                    status_visible |= text.galley.job.text == "PREPARING THE NEXT SCENE";
                }
            }
            assert!(status_visible, "the first presented frame must already show progress");
        }
    }
}
