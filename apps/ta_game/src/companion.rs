//! The companion screen: a second window beside the battle, filling another display than the
//! battle's, with the battle's map at its full size and the intel a commander keeps glancing at;
//! `hud/companion.rs` draws its page. It is a window of its own on the same graphics card: a
//! surface of its own, an interface of its own (fonts and pictures loaded there) and a copy of
//! the HUD's panels, drawn some thirty times a second after the battle's frame and while a battle
//! loads (never more often than every other refresh of its display, handed over without waiting
//! for it, and less often while it holds the battle up: [`Pacing`]); not while it is out of
//! sight. It fills the display COMPANION DISPLAY names, or another than the battle's, and moves
//! when that display goes or the battle's window comes onto it ([`Companion::follow`]).
//!
//! On Windows it never takes the keyboard from the battle (a window that does not activate): a
//! click on it looks or orders, the keys stay the game's, and Alt+F4 over it, which comes to the
//! battle's window, closes it. On other systems a click on it takes the keyboard: its keys go on
//! to the battle ([`route`]), so that the battle's keys work whichever window has it. Its key
//! (Alt+C) or the pause menu opens and closes it, and the settings can have every battle open it
//! on a second display. With one display, its page shows over the battle window instead
//! ([`Overlay`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use ta_render::compiling;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
#[cfg(not(target_os = "macos"))]
use winit::window::Fullscreen;
use winit::window::{Window, WindowId};

use crate::hud::Hud;
use crate::minimap::Minimap;

/// How often the companion is drawn at most.
const EVERY: Duration = Duration::from_millis(33);
/// How seldom it is drawn at the least, however slowly its display takes its frames.
const SLOWEST: Duration = Duration::from_millis(133);
/// A frame taking longer than this (its page built and handed over: the companion is drawn on
/// the battle's thread) holds the battle up: three in a row and it is drawn half as often.
const HOLDS_UP: Duration = Duration::from_millis(4);
/// Frames in a row quicker than that before a companion drawn less often is drawn twice as often
/// again (a second or more of them).
const RECOVERS: u16 = 30;
/// How often its display is looked at ([`Companion::follow`]).
const FOLLOW_EVERY: Duration = Duration::from_secs(1);

pub struct Companion {
    pub window: Arc<Window>,
    /// The graphics card, its handles of its own: the battle's renderer is lent to the loading
    /// worker while a battle loads, and the companion is drawn then too.
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: ta_render::gpu::WindowSurface,
    config: wgpu::SurfaceConfiguration,
    ctx: egui::Context,
    input: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    /// Its own HUD (its pictures and skin are its interface's) and map.
    pub hud: Hud,
    pub minimap: Minimap,
    drawn: Option<Instant>,
    pacing: Pacing,
    resized: bool,
    /// The pointer is over its window (Alt+F4 then is the companion's: [`Companion::pointer_over`]).
    pointer_inside: bool,
    /// Its window is out of sight, as the system says (covered whole): not drawn.
    occluded: bool,
    /// When its display was last looked at ([`Companion::follow`]).
    followed: Option<Instant>,
    /// A borderless window in the battle's Space fills a display without native full screen.
    #[cfg(target_os = "macos")]
    auxiliary: bool,
    /// How much of its top the camera housing of a MacBook's own screen covers (its window's
    /// points): its page begins below.
    notch: f32,
    /// A capture's: hidden, never moved.
    capture: bool,
    /// Captures: the next frame's picture is saved there (`TA_COMPANION_SHOT`).
    pub snapshot: Option<std::path::PathBuf>,
    /// Captures: the mouse's events for the next frame (`TA_COMPANION_MOUSE`).
    pub scripted: Vec<egui::Event>,
}

/// What the companion screen does when its setting (`gameplay.companion`) is changed to `on`:
/// close at once (`Some(false)`) when turned off while it is `open`, however it was opened; open
/// (`Some(true)`) when turned on in a `battle` where a battle's start would open it (`opens`: a
/// second display); else nothing.
pub fn follows_setting(on: bool, open: bool, battle: bool, opens: impl FnOnce() -> bool) -> Option<bool> {
    match (on, open) {
        (false, true) => Some(false),
        (true, false) if battle && opens() => Some(true),
        _ => None,
    }
}

/// The display a companion opens on: the one named `wanted` (COMPANION DISPLAY), or another than
/// the battle's (`main`'s); none where the battle's is the only one.
pub fn other_display(main: &Window, wanted: &str) -> Option<MonitorHandle> {
    let displays: Vec<MonitorHandle> = main.available_monitors().collect();
    let names: Vec<Option<String>> = displays.iter().map(MonitorHandle::name).collect();
    let battle = main.current_monitor().and_then(|b| displays.iter().position(|m| *m == b));
    choose(&names, battle, wanted, None).map(|i| displays[i].clone())
}

/// The displays connected, for COMPANION DISPLAY: the name the system gives each (as the setting
/// keeps it) and how it is shown ("Display 2 · 2560 × 1440").
pub fn displays(window: &Window) -> Vec<(String, String)> {
    window
        .available_monitors()
        .filter_map(|m| {
            let name = m.name()?;
            let size = m.size();
            let label = format!("{} · {} × {}", ta_ui::settings::display_name(&name), size.width, size.height);
            Some((name, label))
        })
        .collect()
}

/// Which of the displays (`names`, as the system gives them) a companion fills: the one `wanted`
/// (COMPANION DISPLAY) where it is there and not the battle's (`battle`, where the battle's window
/// is); else the one it is `on`, where that is not the battle's; else the first other than the
/// battle's. None where the battle's is the only one.
fn choose(names: &[Option<String>], battle: Option<usize>, wanted: &str, on: Option<usize>) -> Option<usize> {
    let free = |i: &usize| *i < names.len() && Some(*i) != battle;
    let named = (!wanted.is_empty()).then(|| names.iter().position(|n| n.as_deref() == Some(wanted))).flatten();
    named.filter(free).or(on.filter(free)).or_else(|| (0..names.len()).find(free))
}

/// Where the companion's display check ([`Companion::follow`]) leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    /// Where it was.
    Stays,
    /// Filling another display (its own gone, the battle's window come onto it, or another
    /// chosen).
    Moved,
    /// The battle's display is the only one left: it closes (with one display, its page shows
    /// over the battle).
    Alone,
}

/// The kinds of a companion window's events, as [`route`] sends them on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    KeyDown,
    KeyUp,
    Modifiers,
    FocusLost,
    Other,
}

fn kind(event: &WindowEvent) -> Kind {
    match event {
        WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => Kind::KeyDown,
        WindowEvent::KeyboardInput { .. } => Kind::KeyUp,
        WindowEvent::ModifiersChanged(_) => Kind::Modifiers,
        WindowEvent::Focused(false) => Kind::FocusLost,
        _ => Kind::Other,
    }
}

/// What a companion window's event asks of the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Nothing: it was the companion's own.
    Own,
    /// The event goes to the battle's input too (a key, the modifiers).
    Battle,
    /// The keys held through the companion are let go of (it lost the keyboard: their releases
    /// go to another window).
    LetGo,
    /// The companion closes (its window's close, Alt+F4 with the keyboard).
    Close,
}

/// Where an event of the companion's window goes: whether its own interface takes it, and what
/// it asks of the battle; `typing` while a text field of its interface has the keys. The keys go
/// to the battle, so that its keys work whichever window has the keyboard (on Windows the
/// companion never has it): a key pressed to the battle alone (Tab, given to both, would move the
/// companion's keyboard focus as well), a key let go of and the modifiers to both (no key stays
/// held; Alt+click pings on its map). A text field keeps the keys pressed in it. The keyboard
/// lost lets go of the keys held through it; the rest (the pointer, the wheel) is its own.
fn route(kind: Kind, typing: bool) -> (bool, Route) {
    match kind {
        Kind::KeyDown if typing => (true, Route::Own),
        Kind::KeyDown => (false, Route::Battle),
        Kind::KeyUp | Kind::Modifiers => (true, Route::Battle),
        Kind::FocusLost => (true, Route::LetGo),
        Kind::Other => (true, Route::Own),
    }
}

/// Where in the battle an event the companion's window passes on goes, `typing` while a text field
/// of the battle's interface has the keys (its chat, opened by Enter pressed over the companion):
/// (to its interface, to its input). Typing, the keys, the modifiers and an input method's text
/// go to its interface, the field; a key pressed goes to its input only while nothing types; a key
/// let go of and the modifiers go to its input always, so that none stays held there.
pub fn to_battle(event: &WindowEvent, typing: bool) -> (bool, bool) {
    match kind(event) {
        Kind::KeyDown => (typing, !typing),
        Kind::KeyUp | Kind::Modifiers => (typing, true),
        _ => (typing && matches!(event, WindowEvent::Ime(_)), true),
    }
}

/// How often the companion is drawn: as often as its display allows ([`pace_for`]), half as often
/// each time three frames in a row held the battle up ([`HOLDS_UP`]), and twice as often again,
/// up to its display's pace, after [`RECOVERS`] frames in a row that did not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pacing {
    /// Its display's pace, and how often it is drawn now.
    base: Duration,
    every: Duration,
    /// Frames in a row that held the battle up, and that did not.
    slow: u8,
    quick: u16,
}

impl Pacing {
    fn new(base: Duration) -> Pacing {
        Pacing { base, every: base, slow: 0, quick: 0 }
    }

    /// A frame that took `took` (the battle waited that long for it): the new pace when it
    /// changed.
    fn after(&mut self, took: Duration) -> Option<Duration> {
        if took > HOLDS_UP {
            self.quick = 0;
            self.slow = self.slow.saturating_add(1);
            if self.slow >= 3 && self.every < SLOWEST {
                self.every = (self.every * 2).min(SLOWEST);
                self.slow = 0;
                return Some(self.every);
            }
        } else {
            self.slow = 0;
            if self.every > self.base {
                self.quick += 1;
                if self.quick >= RECOVERS {
                    self.every = (self.every / 2).max(self.base);
                    self.quick = 0;
                    return Some(self.every);
                }
            }
        }
        None
    }
}

/// A second native macOS full-screen transition can hide or resize the battle.
/// Place the borderless window before showing it, without taking the keyboard.
#[cfg(any(target_os = "macos", test))]
fn auxiliary_window(attrs: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    attrs.with_decorations(false).with_resizable(false).with_visible(false).with_active(false)
}

impl Companion {
    fn fills_display(&self) -> bool {
        #[cfg(target_os = "macos")]
        { self.auxiliary }
        #[cfg(not(target_os = "macos"))]
        { self.window.fullscreen().is_some() }
    }

    /// Keeps it in its place on `display` as that is now, with the battle's window (`main`) in full
    /// screen or not, or moves it there (`show`); false when it could not be.
    #[cfg(target_os = "macos")]
    fn place(&mut self, display: &MonitorHandle, main: &Window, show: bool) -> bool {
        match crate::macos::place_companion(&self.window, display, main.fullscreen().is_some(), show) {
            Ok(notch) => {
                self.notch = notch;
                true
            }
            Err(e) => {
                log::warn!("placing the companion screen: {e:#}");
                false
            }
        }
    }

    /// How many times its display's own scaling its page is drawn at: as large as the room there is
    /// for it lets it be ([`crate::hud::companion_zoom`]).
    pub fn zoom(&self) -> f32 {
        let (size, scale) = (self.window.inner_size(), self.window.scale_factor() as f32);
        crate::hud::companion_zoom(size.width as f32, size.height as f32 - self.notch * scale, scale)
    }

    /// Opens the companion: filling the display `wanted` (COMPANION DISPLAY) or another than the
    /// battle's when there is one, else a window beside it; in a capture (`capture`), hidden and
    /// `TA_COMPANION_SIZE=<w>x<h>` (1920x1080) large, `TA_COMPANION_NOTCH=<points>` of its top
    /// taken as under a MacBook's camera housing.
    pub fn open(event_loop: &ActiveEventLoop, gpu: &ta_render::Gpu, main: &Window, capture: bool, wanted: &str) -> Result<Companion> {
        let icon = winit::window::Icon::from_rgba(ta_ui::icon::emblem_rgba(64), 64, 64).ok();
        let mut attrs = Window::default_attributes().with_title(ta_ui::i18n::t("TA Reborn · Companion screen")).with_window_icon(icon).with_active(false);
        let display = if capture { None } else { other_display(main, wanted) };
        attrs = match display.as_ref() {
            _ if capture => {
                let size = std::env::var("TA_COMPANION_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))));
                let (w, h) = size.unwrap_or((1920, 1080));
                attrs.with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(w, h))
            }
            #[cfg(target_os = "macos")]
            Some(_) => auxiliary_window(attrs),
            #[cfg(not(target_os = "macos"))]
            Some(display) => attrs.with_fullscreen(Some(Fullscreen::Borderless(Some(display.clone())))),
            None => attrs.with_inner_size(winit::dpi::LogicalSize::new(1280.0, 760.0)),
        };
        let window = Arc::new(event_loop.create_window(attrs).context("opening the companion screen")?);
        let notch = if capture { std::env::var("TA_COMPANION_NOTCH").ok().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0).max(0.0) } else { 0.0 };
        #[cfg(target_os = "macos")]
        let notch = match &display {
            Some(target) => crate::macos::place_companion(&window, target, main.fullscreen().is_some(), true)?,
            None => notch,
        };
        keep_the_keyboard_away(&window);
        let surface = gpu.instance.create_surface(window.clone()).context("the companion screen's surface")?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1)).context("the graphics card cannot draw the companion screen")?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // (As the battle's window: `surface_format`.)
        if let Some(format) = ta_render::gpu::surface_format(&caps.formats) {
            config.format = format;
        }
        // (In turn with its display (Fifo): drawn at most every other refresh, each frame is shown
        // at the next one and handing it over never waits. Without waiting for the display,
        // Mailbox or Immediate, some drivers wait for it all the same, a whole refresh in handing
        // each frame over: the battle held up thirty times a second.)
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 2;
        let format = config.format;
        surface.configure(&gpu.device, &config);
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ta_ui::sound::enable(&ctx, true);
        let input = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, Some(gpu.device.limits().max_texture_dimension_2d as usize));
        let renderer = crate::loading::ui_renderer(&gpu.device, format, egui_wgpu::RendererOptions { msaa_samples: 1, depth_stencil_format: None, dithering: true, ..Default::default() })
            .context("not enough graphics memory for the companion screen")?;
        log::info!("companion screen: {} x {}{}", size.width, size.height, if display.is_some() { " on a second display" } else { "" });
        let pacing = Pacing::new(pace(&window));
        Ok(Companion {
            window,
            instance: gpu.instance.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            surface: surface.into(),
            config,
            ctx,
            input,
            renderer,
            hud: Hud::default(),
            minimap: Minimap::default(),
            drawn: None,
            pacing,
            resized: false,
            pointer_inside: false,
            occluded: false,
            followed: None,
            #[cfg(target_os = "macos")]
            auxiliary: display.is_some(),
            notch,
            capture,
            snapshot: None,
            scripted: Vec::new(),
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// One of its window's events, taken in by its interface where it is its own ([`route`]);
    /// what it asks of the battle.
    pub fn event(&mut self, event: &WindowEvent) -> Route {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => return Route::Close,
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resized = true,
            WindowEvent::CursorEntered { .. } | WindowEvent::CursorMoved { .. } => self.pointer_inside = true,
            WindowEvent::CursorLeft { .. } => self.pointer_inside = false,
            WindowEvent::Occluded(occluded) => self.occluded = *occluded,
            _ => {}
        }
        let (own, battle) = route(kind(event), self.ctx.egui_wants_keyboard_input());
        if own {
            let _ = self.input.on_window_event(&self.window, event);
        }
        battle
    }

    /// The pointer is over its window. A close asked of the battle's window then is Alt+F4's
    /// pressed over the companion (on Windows the keyboard stays with the battle, whose window it
    /// comes to): the companion's to answer, not the battle's leave menu.
    pub fn pointer_over(&self) -> bool {
        self.pointer_inside
    }

    /// The display it fills, as the player knows it ("Display 2 · 2560 × 1440"); "" for a window
    /// beside the battle.
    pub fn display_label(&self) -> String {
        if !self.fills_display() {
            return String::new();
        }
        self.window.current_monitor().map_or_else(String::new, |m| {
            let size = m.size();
            format!("{} · {} × {}", ta_ui::settings::display_name(&m.name().unwrap_or_default()), size.width, size.height)
        })
    }

    /// A card's close button was pressed (the page's header has its own, in its HUD).
    pub fn card_closed(&self) -> bool {
        crate::hud::CompanionView::take_closed(&self.ctx)
    }

    /// A frame is due (some thirty a second), and it can be seen: not minimised, nor covered whole.
    pub fn due(&self) -> bool {
        !self.occluded && self.window.is_minimized() != Some(true) && self.drawn.is_none_or(|t| t.elapsed() >= self.pacing.every)
    }

    /// Looks, once a second, at where it is (`main` the battle's window, `wanted` COMPANION
    /// DISPLAY): filling the display chosen, or one other than the battle's, it moves to another
    /// when its display is gone (the system put it on the battle's), the battle's window came
    /// onto it, or another is chosen; with the battle's display the only one, it is to close. A
    /// window beside the battle stays where the player put it; a capture's is never moved, nor
    /// is anything while the battle's window is minimised (on no display then). On a Mac it is kept
    /// over its display too, as a full screen keeps itself ([`crate::macos::place_companion`]).
    pub fn follow(&mut self, main: &Window, wanted: &str) -> Follow {
        if self.capture || self.followed.is_some_and(|t| t.elapsed() < FOLLOW_EVERY) {
            return Follow::Stays;
        }
        self.followed = Some(Instant::now());
        if !self.fills_display() || main.is_minimized() == Some(true) || self.window.is_minimized() == Some(true) {
            return Follow::Stays;
        }
        let displays: Vec<MonitorHandle> = main.available_monitors().collect();
        let names: Vec<Option<String>> = displays.iter().map(MonitorHandle::name).collect();
        let battle = main.current_monitor().and_then(|b| displays.iter().position(|m| *m == b));
        let on = self.window.current_monitor().and_then(|c| displays.iter().position(|m| *m == c));
        match choose(&names, battle, wanted, on) {
            None => Follow::Alone,
            Some(i) if Some(i) == on => {
                #[cfg(target_os = "macos")]
                self.place(&displays[i], main, false);
                Follow::Stays
            }
            Some(i) => {
                #[cfg(target_os = "macos")]
                if !self.place(&displays[i], main, true) {
                    return Follow::Stays;
                }
                #[cfg(not(target_os = "macos"))]
                self.window.set_fullscreen(Some(Fullscreen::Borderless(Some(displays[i].clone()))));
                log::info!("companion screen: moved to {}", names[i].as_deref().unwrap_or("another display"));
                Follow::Moved
            }
        }
    }

    /// Draws a frame, its page laid out by `page` (its HUD and map handed to it) as the battle's
    /// HUD is (`battle`: the battle window's interface, whose theme's font it follows), in the menus'
    /// theme's suit `look` where that is in use (as the battle's HUD is); returns the
    /// interface's sound for what was clicked, if any, and how long the frame held the battle up.
    /// Without `input` its clicks, keys and wheel are let go of: it is only looked at (while a film
    /// is made, whose camera its map and its LOOK buttons moved).
    /// `held`: the modifiers held in the battle's window, its clicks' while it has not the keyboard
    /// (on Windows, never: [`held_by_the_battle`]).
    pub fn frame(&mut self, battle: &egui::Context, input: bool, held: egui::Modifiers, look: Option<&mut crate::menu_theme::Suit>, mut page: impl FnMut(&mut egui::Ui, &mut Hud, &mut Minimap)) -> (Option<ta_ui::sound::UiSound>, Duration) {
        let start = Instant::now();
        self.drawn = Some(start);
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return (None, Duration::ZERO);
        }
        // (Only for another size: a window tells the one it has again as it is shown, and the
        // surface is configured no more than it must be, `Gpu::fit_surface`.)
        if (self.config.width, self.config.height) != (size.width, size.height) {
            // (Nor while the driver makes pipelines, a battle loading: with its next frame.)
            let Some(_alone) = compiling::replacing() else { return (None, Duration::ZERO) };
            (self.config.width, self.config.height) = (size.width, size.height);
            self.surface.configure(&self.device, &self.config);
        }
        if std::mem::take(&mut self.resized) {
            // (Perhaps on another display now: its pace.)
            self.pacing = Pacing::new(pace(&self.window));
        }
        let zoom = self.zoom();
        crate::theme::set_zoom(&self.ctx, zoom);
        // (A HUD: in the battle's palette and font, a mod's theme's where it has one, as the
        // battle window's HUD is.)
        ta_ui::theme::follow_fonts(&self.ctx, battle);
        let mut raw = self.input.take_egui_input(&self.window);
        // (Below a MacBook's camera housing: the strip beside that stays black, as in a full screen.)
        raw.safe_area_insets = Some(below(self.notch / zoom));
        if !self.window.has_focus() {
            held_by_the_battle(&mut raw, held);
        }
        if !input {
            // (Its pointer gone too: nothing lights up under it as though it could be clicked.)
            raw.events = vec![egui::Event::PointerGone];
            raw.dropped_files.clear();
        }
        raw.events.extend(self.scripted.drain(..).filter(|_| input));
        let (hud, minimap) = (&mut self.hud, &mut self.minimap);
        look.as_ref().map(|look| look.dress.abroad()).unwrap_or_default().put_on(&self.ctx);
        let output = self.ctx.run_ui(raw, |ui| ta_ui::theme::hud(ui, |ui| page(ui, hud, minimap)));
        crate::menu_theme::Dress::take_off();
        self.input.handle_platform_output(&self.window, output.platform_output);
        let ppp = output.pixels_per_point;
        let mut prims = self.ctx.tessellate(output.shapes, ppp);
        if let Some(look) = look {
            look.grade.apply(&mut prims, crate::hud_icons::texture(&self.ctx));
        }
        let mut textures = output.textures_delta;
        for (id, deltas) in textures.set.drain() {
            for delta in deltas {
                self.renderer.update_texture(&self.device, &self.queue, id, &delta);
            }
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            wgpu::CurrentSurfaceTexture::Outdated => {
                if let Some(_alone) = compiling::replacing() {
                    self.surface.configure(&self.device, &self.config);
                }
                None
            }
            // (A lost surface configured again stays lost: one made again from the window, the
            // lost one gone before it is configured, as the battle's own, `Gpu::acquire`.)
            wgpu::CurrentSurfaceTexture::Lost => {
                if let Some(_alone) = compiling::replacing() {
                    match self.instance.create_surface(self.window.clone()) {
                        Ok(surface) => {
                            self.surface = surface.into();
                            self.surface.configure(&self.device, &self.config);
                            log::warn!("companion screen: its surface was lost and has been made again");
                        }
                        Err(e) => log::error!("companion screen: its surface was lost and could not be made again: {e}"),
                    }
                }
                None
            }
            other => {
                log::debug!("companion screen: skipping a frame: {other:?}");
                None
            }
        };
        let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [self.config.width, self.config.height], pixels_per_point: ppp };
        if let Some(frame) = frame {
            let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("companion screen") });
            // (Not when the card refuses its staging memory, as egui-wgpu panics then: the screen keeps
            // its last picture.)
            if ta_render::gpu::unless_short_of_memory(|| self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &prims, &sd)).is_some() {
                self.draw(&mut encoder, &view, &prims, &sd);
                self.queue.submit(Some(encoder.finish()));
                self.window.pre_present_notify();
                self.queue.present(frame);
            }
        }
        // (The whole frame, its page's build with its hand-over: the battle waited for both.)
        let took = start.elapsed();
        if let Some(every) = self.pacing.after(took) {
            log::info!("companion screen: drawn every {} ms (its last frame took {:.1} ms)", every.as_millis(), took.as_secs_f32() * 1000.0);
        }
        if let Some(path) = self.snapshot.take() {
            self.save(&prims, &sd, &path);
        }
        for id in textures.free.drain() {
            self.renderer.free_texture(&id);
        }
        (ta_ui::sound::take(&self.ctx), took)
    }

    /// The interface's shapes (`prims`) drawn into `view`, over black.
    fn draw(&mut self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, prims: &[egui::ClippedPrimitive], sd: &egui_wgpu::ScreenDescriptor) {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("companion screen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        self.renderer.render(&mut pass, prims, sd);
    }

    /// Captures: the frame just laid out drawn again into a picture of its own and saved at
    /// `path` (the window's own surface cannot be read back).
    fn save(&mut self, prims: &[egui::ClippedPrimitive], sd: &egui_wgpu::ScreenDescriptor, path: &std::path::Path) {
        let (width, height) = (self.config.width, self.config.height);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("companion picture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("companion picture"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("companion picture") });
        self.draw(&mut encoder, &view, prims, sd);
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(height) } },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if let Err(e) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::warn!("companion picture: {e}");
            return;
        }
        let Ok(data) = slice.get_mapped_range() else { return };
        let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            for px in data[(row * padded) as usize..(row * padded + width * 4) as usize].as_chunks::<4>().0 {
                rgba.extend_from_slice(&if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] });
            }
        }
        match image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8) {
            Ok(()) => log::info!("saved the companion screen's picture {}", path.display()),
            Err(e) => log::warn!("companion picture {}: {e}", path.display()),
        }
    }

    /// Its portraits let go, to be drawn anew. (Its own frame is drawn whole each time: nothing of one waits to be.)
    pub fn forget_portraits(&mut self) {
        for id in self.hud.forget_portraits() {
            self.renderer.free_texture(&id);
        }
    }

    /// A unit's portrait drawn for the battle's interface (`view`), registered with this one's.
    pub fn register_portrait(&mut self, view: &wgpu::TextureView) -> egui::TextureId {
        self.renderer.register_native_texture(&self.device, view, wgpu::FilterMode::Linear)
    }
}

/// The companion screen with one display: its page over the whole battle window, in the battle's
/// interface (its key, or the pause menu's button, in a battle). The battle goes on under it; it
/// takes the pointer while it is shown, and its key, Escape or its close button puts it away. Its
/// HUD and map are its own, so that what they keep (the charts, the map's pictures, the portraits)
/// never fights the battle HUD's; they are kept while it is put away.
#[derive(Default)]
pub struct Overlay {
    pub open: bool,
    pub hud: Hud,
    pub minimap: Minimap,
}

impl Overlay {
    /// Draws it over the whole of `ctx`'s screen, its page laid out by `page` as the companion
    /// window's is; true when its close button was pressed.
    pub fn draw(&mut self, ctx: &egui::Context, page: impl FnOnce(&mut egui::Ui, &mut Hud, &mut Minimap)) -> bool {
        let screen = ctx.content_rect();
        let (hud, minimap) = (&mut self.hud, &mut self.minimap);
        egui::Area::new(egui::Id::new("companion_overlay")).order(egui::Order::Foreground).fixed_pos(screen.min).default_size(screen.size()).show(ctx, |ui| {
            ui.set_min_size(screen.size());
            // (The battle's pointer is its while it is shown: nothing under it is clicked.)
            let _ = ui.interact(screen, ui.id().with("covers"), egui::Sense::click_and_drag());
            ta_ui::theme::hud(ui, |ui| page(ui, hud, minimap));
        });
        self.hud.take_companion_close() | crate::hud::CompanionView::take_closed(ctx)
    }
}

/// A companion without the keyboard (on Windows always: it never takes it) hears nothing of the
/// modifiers held, which are the battle's (`held`): its input and its clicks are given them, so
/// that Ctrl+click on a group sets it, Shift+click adds and Alt+click pings on its map.
fn held_by_the_battle(raw: &mut egui::RawInput, held: egui::Modifiers) {
    raw.events.insert(0, egui::Event::ModifiersChanged(held));
    for event in &mut raw.events {
        if let egui::Event::PointerButton { modifiers, .. } | egui::Event::MouseWheel { modifiers, .. } = event {
            *modifiers = held;
        }
    }
}

/// The top `points` of the screen left out of the page ([`egui::Context::content_rect`]).
fn below(points: f32) -> egui::SafeAreaInsets {
    egui::SafeAreaInsets(egui::epaint::MarginF32 { top: points, ..Default::default() })
}

/// How often a companion on `window`'s display is drawn (`pace_for` its refresh).
fn pace(window: &Window) -> Duration {
    pace_for(window.current_monitor().and_then(|m| m.refresh_rate_millihertz()))
}

/// How often a companion is drawn on a display refreshing `refresh` times a thousand seconds:
/// some thirty times a second, but never more often than every other refresh (a 30 Hz
/// television's: fifteen), so that its frames never queue up for the display.
fn pace_for(refresh: Option<u32>) -> Duration {
    refresh.filter(|&mhz| mhz >= 1000).map_or(EVERY, |mhz| EVERY.max(Duration::from_secs_f64(2000.0 / f64::from(mhz))).min(SLOWEST))
}

/// On Windows: a window that does not activate (a click on it leaves the keyboard with the
/// battle), still on the taskbar.
fn keep_the_keyboard_away(window: &Window) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE};
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
        let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);
        // SAFETY: the window is alive (we hold it) and its extended style is only added to.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE.0 | WS_EX_APPWINDOW.0) as isize);
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_auxiliary_companion_does_not_open_a_second_full_screen_space() {
        let attrs = auxiliary_window(Window::default_attributes());
        assert!(attrs.fullscreen.is_none());
        assert!(!attrs.decorations && !attrs.resizable);
        assert!(!attrs.visible && !attrs.active, "place it before showing it without taking focus");
    }

    /// On a MacBook's own screen the page begins below the camera housing, which would hide the
    /// clock in the middle of its header, and reaches the screen's other edges as before.
    #[test]
    fn its_page_begins_below_a_macbooks_camera_housing() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 663.0));
        for notch in [0.0, 22.5] {
            let ctx = egui::Context::default();
            let raw = egui::RawInput { screen_rect: Some(screen), safe_area_insets: Some(below(notch)), ..Default::default() };
            let mut page = egui::Rect::NOTHING;
            ctx.run_ui(raw, |ui| page = ui.ctx().content_rect()).drop_without_applying_deltas();
            assert_eq!(page, egui::Rect::from_min_max(egui::pos2(0.0, notch), screen.max), "{notch} points of it covered");
        }
    }

    /// Turned off in the options, an open companion screen closes at once (it used to stay open
    /// till the battle ended); turned on in a battle, it opens as at a battle's start, where that
    /// would open it.
    #[test]
    fn the_setting_closes_and_opens_it_at_once() {
        assert_eq!(follows_setting(false, true, true, || true), Some(false));
        assert_eq!(follows_setting(false, true, false, || false), Some(false), "however it was opened, wherever");
        assert_eq!(follows_setting(true, false, true, || true), Some(true));
        assert_eq!(follows_setting(true, false, true, || false), None, "no second display: as at a battle's start");
        assert_eq!(follows_setting(true, false, false, || true), None, "not on a menu");
        assert_eq!(follows_setting(true, true, true, || true), None, "open already");
        assert_eq!(follows_setting(false, false, true, || true), None);
    }

    /// Without the keyboard, a click on the companion has the modifiers held in the battle's
    /// window: Ctrl+click on a group slot sets it, though the companion never had the Ctrl key.
    #[test]
    fn without_the_keyboard_its_clicks_have_the_battles_modifiers() {
        let click = |pressed| egui::Event::PointerButton { pos: egui::pos2(10.0, 10.0), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let mut raw = egui::RawInput { events: vec![click(true), egui::Event::PointerGone, click(false)], ..Default::default() };
        held_by_the_battle(&mut raw, egui::Modifiers::CTRL);
        assert!(matches!(raw.events.first(), Some(egui::Event::ModifiersChanged(m)) if *m == egui::Modifiers::CTRL), "its input has them first");
        let clicks: Vec<egui::Modifiers> = raw.events.iter().filter_map(|e| match e { egui::Event::PointerButton { modifiers, .. } => Some(*modifiers), _ => None }).collect();
        assert_eq!(clicks, [egui::Modifiers::CTRL, egui::Modifiers::CTRL]);
    }

    #[test]
    fn it_is_drawn_at_most_every_other_refresh() {
        let ms = |refresh| pace_for(refresh).as_secs_f32() * 1000.0;
        // Thirty a second on the usual displays, and when the display does not say.
        assert_eq!(pace_for(Some(60_000)).as_millis(), 33);
        assert_eq!(pace_for(Some(144_000)), EVERY);
        assert_eq!(pace_for(None), EVERY);
        assert_eq!(pace_for(Some(0)), EVERY);
        // Slower displays: every other refresh.
        assert!((ms(Some(30_000)) - 66.7).abs() < 0.1);
        assert!((ms(Some(24_000)) - 83.3).abs() < 0.1);
        assert_eq!(pace_for(Some(59_940)).as_millis(), 33);
        // And never more seldom than that.
        assert_eq!(pace_for(Some(5_000)), SLOWEST);
    }

    /// Three frames in a row that held the battle up (their page's build counted with their
    /// hand-over) and it is drawn half as often, down to the slowest; once frames are quick again
    /// for a while, twice as often each time, back to its display's pace and no further. A slow
    /// frame among quick ones, or a quick one among slow ones, starts the count again.
    #[test]
    fn it_slows_while_it_holds_the_battle_up_and_comes_back() {
        let ms = Duration::from_millis;
        let mut pacing = Pacing::new(EVERY);
        assert_eq!(pacing.after(ms(5)), None);
        assert_eq!(pacing.after(ms(5)), None);
        assert_eq!(pacing.after(ms(2)), None, "a quick frame between: counted again");
        assert_eq!(pacing.after(ms(5)), None);
        assert_eq!(pacing.after(ms(5)), None);
        assert_eq!(pacing.after(ms(5)), Some(EVERY * 2), "three in a row: half as often");
        for _ in 0..2 {
            pacing.after(ms(9));
        }
        assert_eq!(pacing.after(ms(9)), Some(EVERY * 4));
        for _ in 0..3 {
            pacing.after(ms(9));
        }
        assert_eq!(pacing.every, SLOWEST, "never more seldom than the slowest");
        for _ in 0..30 {
            assert_eq!(pacing.after(ms(9)), None, "held at the slowest");
        }
        // Quick again: back, a step at a time.
        for _ in 0..RECOVERS - 1 {
            assert_eq!(pacing.after(ms(1)), None);
        }
        assert_eq!(pacing.after(ms(1)), Some(SLOWEST / 2));
        for _ in 0..RECOVERS - 2 {
            pacing.after(ms(1));
        }
        assert_eq!(pacing.after(ms(5)), None, "a slow frame among them");
        for _ in 0..RECOVERS - 1 {
            assert_eq!(pacing.after(ms(1)), None, "counted from the start again");
        }
        assert_eq!(pacing.after(ms(1)), Some(SLOWEST / 4));
        for _ in 0..RECOVERS * 4 {
            pacing.after(ms(1));
        }
        assert_eq!(pacing.every, EVERY, "back to its display's pace, and no quicker");
        // A display that takes a frame every other 30 Hz refresh comes back to that, not faster.
        let mut tv = Pacing::new(pace_for(Some(30_000)));
        for _ in 0..3 {
            tv.after(ms(6));
        }
        assert_eq!(tv.every, SLOWEST);
        for _ in 0..RECOVERS * 3 {
            tv.after(ms(1));
        }
        assert_eq!(tv.every, pace_for(Some(30_000)));
    }

    /// The keys pressed over the companion go to the battle (its hotkeys work whichever window
    /// has the keyboard), not to the companion's own interface as well; let go of, to both, as the
    /// modifiers are; a text field of the companion's keeps the keys pressed in it. Its keyboard
    /// lost lets go of the keys it held in the battle; the pointer and the wheel are its own.
    #[test]
    fn what_is_typed_over_it_goes_to_the_battles_chat() {
        use winit::event::Ime;
        let ime = WindowEvent::Ime(Ime::Commit("é".into()));
        let modifiers = WindowEvent::ModifiersChanged(winit::keyboard::ModifiersState::SHIFT.into());
        // The battle's chat open: what is typed is the chat's, the modifiers both's.
        assert_eq!(to_battle(&ime, true), (true, true));
        assert_eq!(to_battle(&modifiers, true), (true, true));
        // Nothing typing: the keys are the battle's input's, an input method's text no one's.
        assert_eq!(to_battle(&ime, false), (false, true));
        assert_eq!(to_battle(&modifiers, false), (false, true));
        assert_eq!(to_battle(&WindowEvent::Focused(true), true), (false, true), "not the keyboard's");
    }

    #[test]
    fn its_keys_go_on_to_the_battle() {
        assert_eq!(route(Kind::KeyDown, false), (false, Route::Battle));
        assert_eq!(route(Kind::KeyDown, true), (true, Route::Own), "typing in its text field");
        assert_eq!(route(Kind::KeyUp, false), (true, Route::Battle));
        assert_eq!(route(Kind::KeyUp, true), (true, Route::Battle), "let go of everywhere: none stays held");
        assert_eq!(route(Kind::Modifiers, false), (true, Route::Battle));
        assert_eq!(route(Kind::Modifiers, true), (true, Route::Battle));
        assert_eq!(route(Kind::FocusLost, false), (true, Route::LetGo));
        assert_eq!(route(Kind::Other, false), (true, Route::Own));
        // (What is a key and what is not, of the events that can be made here.)
        assert_eq!(kind(&WindowEvent::Focused(false)), Kind::FocusLost);
        assert_eq!(kind(&WindowEvent::Focused(true)), Kind::Other);
        assert_eq!(kind(&WindowEvent::ModifiersChanged(winit::keyboard::ModifiersState::ALT.into())), Kind::Modifiers);
        assert_eq!(kind(&WindowEvent::CloseRequested), Kind::Other);
    }

    /// The display it fills: the one chosen where it is there and not the battle's; else the one
    /// it is on, where that is not the battle's (with three displays it stays where it is); else
    /// the first other than the battle's (its own unplugged, the battle's window come onto it).
    /// Where the battle's is the only one, none.
    #[test]
    fn it_fills_the_display_chosen_or_another_than_the_battles() {
        let names = |list: &[&str]| list.iter().map(|n| Some(n.to_string())).collect::<Vec<_>>();
        let three = names(&["A", "B", "C"]);
        assert_eq!(choose(&three, Some(0), "", None), Some(1), "automatic: the first other than the battle's");
        assert_eq!(choose(&three, Some(1), "", None), Some(0));
        assert_eq!(choose(&three, Some(0), "C", None), Some(2), "the one chosen");
        assert_eq!(choose(&three, Some(2), "C", None), Some(0), "the chosen one is the battle's: another");
        assert_eq!(choose(&three, Some(0), "D", None), Some(1), "the chosen one is not there: another");
        assert_eq!(choose(&three, Some(0), "", Some(2)), Some(2), "automatic, on another than the battle's: it stays");
        assert_eq!(choose(&three, Some(2), "", Some(2)), Some(0), "the battle's window came onto it: it moves");
        assert_eq!(choose(&three, Some(0), "B", Some(2)), Some(1), "another chosen: it moves there");
        assert_eq!(choose(&names(&["A", "B"]), Some(1), "", Some(1)), Some(0), "its display gone, the system put it on the battle's");
        assert_eq!(choose(&names(&["A"]), Some(0), "", Some(0)), None, "the battle's display alone");
        assert_eq!(choose(&names(&["A"]), Some(0), "A", None), None);
        assert_eq!(choose(&[], None, "", None), None);
        assert_eq!(choose(&names(&["A", "B"]), None, "", None), Some(0), "the battle's display unknown: the first");
        assert_eq!(choose(&[None, Some("B".into())], Some(1), "", None), Some(0), "a display without a name is one");
        assert_eq!(choose(&three, Some(0), "", Some(7)), Some(1), "one it was on that is gone");
    }
}
