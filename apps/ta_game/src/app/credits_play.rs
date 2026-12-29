//! The credits' film in the app (`credits_show.rs` is the film itself): the credits' page opening
//! it, each act's world made while the steel doors are shut (a new battle, as the encyclopaedia's
//! showroom makes one), its scene played, its camera and time of day, its signs of steel letters;
//! and the page closing it, the menu's own backdrop and music coming back.
//!
//! The film plays to its song ("The War Reborn", `credits_song.rs`): the menu's music steps aside
//! as the page opens, the song begins as the first picture comes out of the dark, and the film
//! follows the song's clock as the mixer plays it, not its frames: however long a world takes to
//! make, an act comes in where the song is (its battle moved on to it). On a capture's fixed clock,
//! or with no sound, the film keeps its own time. (`TA_CREDITS_AT=<seconds>` takes it up at that
//! second of its song, `TA_CREDITS_ACT=<n>` at that act, the first 0.)
//!
//! It begins and ends in the room of 1997 (`intro_room.rs`, one of its own, up as long as the page is open): there the
//! battle is drawn into the picture on the tube (`ta_render::tube`), that night as the war looked then: TA's own camera,
//! its painted units and land, none of the light of today.

use std::sync::mpsc;

use anyhow::{Result, anyhow};
use glam::Vec2;

use super::*;
use crate::credits_show::{Battle, Picture, Room, Show};

/// The act's battle as the film moves it on: the game and the scene playing on it.
struct FilmBattle<'a> {
    game: &'a mut Game,
    run: &'a mut crate::stage::StageRun,
}

impl Battle for FilmBattle<'_> {
    fn step(&mut self, dt: f32, quiet: bool) -> f32 {
        self.run.before_update(self.game);
        self.game.update(dt);
        self.run.after_update(self.game);
        if quiet {
            // (Long past by the time it is shown: its sounds are not heard.)
            self.game.events_out.clear();
        }
        self.run.seconds(self.game)
    }
}

/// How loud the battle is under the credits' music (the film behind the title menu's is
/// [`crate::backdrop::SOUND_LEVEL`]): the credits are for watching, and their song leads. (At
/// the default volumes the battle then sits about as loud as the song on the whole, its blasts
/// over it; at 0.8 it was 3 dB over the song.) And out of the set in the room.
const SOUND_LEVEL: f32 = 0.55;
const SOUND_ON_THE_TUBE: f32 = 0.2;
/// How quickly the menu's music steps aside for the film's, and comes back after it (seconds).
const MUSIC_ASIDE: f32 = 1.0;
const MUSIC_BACK: f32 = 0.8;
/// How quickly the song comes in when the film starts it somewhere in its middle, and goes when it is skipped on.
const MUSIC_IN_MIDDLE: f32 = 0.35;
const MUSIC_SKIPPED: f32 = 0.3;
/// How long a unit just selected shows it (seconds), how much brighter than a battle's its ring is after that, and how
/// wide the ring's line and its dark edge are (points): they are read from high above.
const PICKED: f32 = 0.45;
const RING_LIT: f32 = 1.7;
const RING_LINE: f32 = 2.2;
const RING_EDGE: f32 = 2.0;
/// The lines a monitor of 1997 had: what TA's own camera sees of the world from top to bottom.
const LINES: f32 = 480.0;
/// The world from orbit (`TA_CREDITS_DIR`'s in place of it).
const SPACE: &str = include_str!("../../credits/space.toml");

/// The world from orbit, as far as it is made: the film gets there two minutes on.
pub(super) enum Orbit {
    Coming(mpsc::Receiver<Result<(crate::space::Scene, ta_render::workshop::MadeSpace)>>),
    There(crate::space::Scene),
}

impl State {
    /// The credits' page opened starts the film; closed (or the menu left), it ends it.
    pub(super) fn credits_sync(&mut self) {
        let on = self.screen == Screen::Menu && self.menu.page == crate::menu::Page::Credits && self.showroom.is_none();
        if on && self.credits_show.is_none() {
            let sections = crate::credits::sections(&self.assets.vfs);
            let asked = |name: &str| std::env::var(name).ok().and_then(|v| v.trim().parse::<f64>().ok());
            match Show::new(&sections, asked("TA_CREDITS_AT").unwrap_or(0.0)) {
                Ok(mut show) => {
                    if let Some(act) = asked("TA_CREDITS_ACT") {
                        let act = (act.max(0.0) as usize).min(show.acts.len() - 1);
                        show.take_up(show.acts[act].part.start());
                    }
                    for (k, act) in show.acts.iter().enumerate() {
                        log::info!("credits: act {k} ({}, {}) from {:.2} s to {:.2} s, {} shots, {} cards", act.part.id, act.world(), act.part.start(), act.part.end(), act.stage.shots.len(), act.cards.iter().flatten().count());
                    }
                    // The menu's music steps aside for the film's.
                    self.audio.hush_music(MUSIC_ASIDE);
                    self.intro_room = Some(crate::intro_room::IntroRoom::new(&self.assets, crate::intro_room::season(&self.settings.launcher), self.settings.gameplay.reduced_flashes, self.renderer.workshop()));
                    self.credits_orbit = self.make_orbit().map_err(|e| log::warn!("credits: the world from orbit: {e:#}")).ok();
                    self.credits_show = Some(show);
                }
                Err(e) => {
                    // (No scene to play: the page has nothing to show: back to the title.)
                    log::warn!("credits: {e:#}");
                    self.menu.page = crate::menu::Page::Title;
                }
            }
        } else if !on && let Some(show) = self.credits_show.take() {
            self.raise_signs(Vec::new());
            self.renderer.post.settings.dof = None;
            self.camera.view_offset = Vec2::ZERO;
            self.credits_light(false);
            self.intro_room = None;
            self.renderer.set_room(None);
            self.credits_orbit = None;
            let _ = self.renderer.set_space(None);
            // The film's music goes; the menu's comes back.
            self.audio.end_score(MUSIC_BACK);
            // (The menu's own battle comes back, unless the film never took its world away.)
            if show.world.is_some() {
                self.pending = Some(Transition::RestoreMenuBackdrop);
            }
        }
        if std::mem::take(&mut self.menu.credits_restart)
            && let Some(show) = self.credits_show.as_mut()
        {
            show.take_up(0.0);
            self.audio.hush_music(0.2);
        }
        if std::mem::take(&mut self.menu.credits_skip)
            && let Some(show) = self.credits_show.as_mut()
            && show.skip()
        {
            // (The song comes back at the next act's place in it, as the doors open on it.)
            self.audio.hush_music(MUSIC_SKIPPED);
        }
    }

    /// Begins to make the world from orbit: on a thread of its own, or, where the graphics driver makes one thing at a
    /// time, here and now.
    fn make_orbit(&mut self) -> Result<Orbit> {
        let own = std::env::var_os("TA_CREDITS_DIR").and_then(|dir| std::fs::read_to_string(std::path::Path::new(&dir).join("space.toml")).ok());
        let started = Instant::now();
        let scene = crate::space::Scene::parse(own.as_deref().unwrap_or(SPACE))?;
        let Some(workshop) = self.renderer.workshop() else {
            self.renderer.set_space(Some(&scene.scene))?;
            log::info!("credits: the world from orbit made in {:.2} s", started.elapsed().as_secs_f32());
            return Ok(Orbit::There(scene));
        };
        let (made, coming) = mpsc::channel();
        // (A driver compiles its shaders on it.)
        std::thread::Builder::new().name("credits' orbit".into()).stack_size(16 << 20).spawn(move || {
            let space = workshop.space(&scene.scene).map(|space| (scene, space));
            log::info!("credits: the world from orbit made in {:.2} s, beside the film", started.elapsed().as_secs_f32());
            let _ = made.send(space);
        })?;
        Ok(Orbit::Coming(coming))
    }

    /// Puts the world from orbit up once it is made; whether it is there. (On a capture's fixed clock the film waits for it.)
    fn orbit_there(&mut self) -> bool {
        if let Some(Orbit::Coming(coming)) = &self.credits_orbit {
            let come = if self.capture_dt().is_some() { coming.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { coming.try_recv() };
            let made = match come {
                Ok(made) => made,
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => Err(anyhow!("nothing makes it")),
            };
            self.credits_orbit = match made {
                Ok((scene, space)) => { self.renderer.put_up_space(space); Some(Orbit::There(scene)) }
                Err(e) => { log::warn!("credits: the world from orbit: {e:#}"); None }
            };
        }
        self.credits_orbit.is_some()
    }

    /// Lights the battle as TA did (`then`), or as the settings have it.
    fn credits_light(&mut self, then: bool) {
        if std::mem::replace(&mut self.credits_then, then) == then { return; }
        let mut config = ta_config::Config { graphics: self.settings.graphics.clone(), ..Default::default() };
        if then { ta_config::Part::Effects.set_classic(&mut config); }
        let renderer = &mut *self.renderer;
        // (The battle's alone: the room has its own light, and keeps its glow.)
        let mut post = renderer.post.settings;
        apply_effect_settings(&config.graphics, &mut renderer.lighting, &mut post);
        renderer.lighting.terrain_relight = config.graphics.terrain_relight;
    }

    /// The styles the units and the world are drawn in, if the film has its own say.
    pub(super) fn credits_styles(&self) -> Option<(bool, bool)> {
        self.credits_show.as_ref().is_some_and(Show::in_1997).then_some((false, false))
    }

    /// The film's frame of the room, the battle drawn onto its tube (call it once the frame's battle is ready to be
    /// drawn). None while the picture is of something else.
    pub(super) fn credits_room_frame(&mut self, dt: f32) -> Option<ta_render::room::RoomFrame> {
        let show = self.credits_show.as_ref()?;
        if show.picture() != Picture::Room { return None; }
        let film = show.filmed();
        let room = self.intro_room.as_mut()?;
        if film.power > 0.0 {
            let own = self.renderer.post.settings;
            if show.in_1997() {
                let post = &mut self.renderer.post.settings;
                (post.bloom, post.heat_haze, post.grade, post.sharpen, post.dof) = (0.0, 0.0, 0.0, 0.0, None);
            }
            self.renderer.battle_on_tube(&self.camera);
            self.renderer.post.settings = own;
        }
        Some(room.filmed(dt, &film, self.renderer.tube_colours()))
    }

    /// The rings on the ground round the units a scene has selected, as a battle shows its player's: bright as they are
    /// picked, wide for a moment.
    pub(super) fn credits_rings(&mut self, alpha: f32) -> Vec<ta_render::RingInstance> {
        let Some(show) = self.credits_show.as_mut() else { return Vec::new() };
        show.pick(&self.game.selection);
        let ppp = self.egui.ctx.pixels_per_point();
        let calm = self.settings.gameplay.reduced_flashes;
        let ring = |id: &ta_sim::UnitId, since: f32| {
            let unit = self.game.sim.unit(*id)?;
            let at = self.game.scene.unit_position(*id, alpha)?;
            let new = 1.0 - ((show.clock - since) / PICKED).clamp(0.0, 1.0);
            let mut ring = crate::hud::ground_ring(&self.game, unit, at, 1.0 + 0.35 * new * new, 1.0, RING_LINE * ppp, RING_EDGE * ppp);
            let bright = if calm { RING_LIT } else { RING_LIT + 4.0 * new * new };
            for c in &mut ring.color[..3] { *c *= bright; }
            Some(ring)
        };
        // (In the selection's order, not the map's.)
        self.game.selection.iter().filter_map(|id| ring(id, *show.picked.get(id)?)).collect()
    }

    /// The film's frame of the world from orbit, while the picture is of it.
    pub(super) fn credits_space_frame(&self) -> Option<ta_render::space::SpaceFrame> {
        let show = self.credits_show.as_ref()?;
        if show.picture() != Picture::Space { return None; }
        let Some(Orbit::There(scene)) = &self.credits_orbit else { return None };
        Some(scene.frame(show.space_clock()?))
    }

    /// Whether the film keeps its own time: a capture's fixed clock (the film is in step with its
    /// frames, its sound written down on that clock), or no sound to follow.
    fn credits_free(&self) -> bool {
        self.capture_dt().is_some() || self.audio.is_silent()
    }

    /// What the film asks of the frame's update: its worlds made, its music begun, its battle where the song is.
    pub(super) fn credits_update(&mut self, dt: f32) {
        let Some(mut show) = self.credits_show.take() else { return };
        show.calm = self.settings.gameplay.reduced_motion;
        show.space = self.orbit_there();
        let free = self.credits_free();
        let music = self.audio.score_position();
        if show.room == Room::Coming && let Some(room) = self.intro_room.as_mut() {
            if room.poll(&mut self.renderer) { show.room = Room::Up; } else if room.failed() { show.room = Room::Missing; }
        }
        show.follow(music, dt, free);
        if let Some(k) = show.wants() {
            match self.credits_world(&mut show, k) {
                Ok(run) => show.made(k, Some(run)),
                Err(e) => {
                    // (The song goes on: the doors tell what the act would have shown.)
                    log::warn!("credits: act {k}: {e:#}");
                    self.raise_signs(Vec::new());
                    show.lose(k);
                }
            }
        }
        // The battle moved on to where the song is (all at once after its world was made, or made late).
        if let Some(mut run) = show.run.take() {
            show.clock = run.seconds(&self.game);
            let to = show.battle_clock();
            show.catch_up(to, &mut FilmBattle { game: &mut self.game, run: &mut run });
            show.run = Some(run);
        } else {
            show.clock = show.battle_clock();
        }
        if let Some(from) = show.music_due(free) {
            let fade = if from > 0.0 { MUSIC_IN_MIDDLE } else { 0.0 };
            if !self.audio.play_score(&show.sheet.path, show.sheet.score(), from, fade) {
                // (No song: the menu's music again, the film on its own time.)
                log::warn!("credits: the song {} cannot be played", show.sheet.path);
                self.audio.end_score(0.0);
                show.without_music();
            }
            log::info!("credits: the song from {from:.2} s, {:.2} s after it was asked for (frame {})", show.asked.elapsed().as_secs_f32(), self.frames);
        }
        self.credits_light(show.in_1997());
        self.credits_show = Some(show);
    }

    /// The film's camera this frame, if it is out in the battle: its lens's focus.
    pub(super) fn credits_camera(&mut self) -> Option<f32> {
        let show = self.credits_show.as_mut()?;
        let viewport = self.camera.viewport;
        if show.in_1997() {
            // (TA's own camera, straight over the battle as its players scrolled over it.)
            let at = show.run.as_ref()?.over(show.clock)?;
            let camera = &mut self.camera;
            *camera = ta_render::Camera { mode: ta_render::CameraMode::Classic, zoom: viewport.y / LINES, ..ta_render::Camera::new(viewport) };
            camera.focus = glam::Vec3::new(at.x, crate::scene::drawn_ground(&self.game.sim.world, at.x, at.y).max(self.game.sim.world.sea_level.to_f32()), at.y);
            return None;
        }
        if show.picture() == Picture::Space { return None; }
        let clock = if show.calm { show.held(show.clock) } else { show.clock };
        let run = show.run.as_mut()?;
        let view = match run.shot_view(&self.game, clock, viewport.x / viewport.y.max(1.0)) {
            Some(view) => view,
            None => run.free_view(&self.game, clock)?,
        };
        let camera = &mut self.camera;
        camera.view_offset = Vec2::ZERO;
        camera.fov_y = view.fov;
        camera.roll = view.roll;
        camera.near = Some(view.near);
        camera.place(view.eye, view.yaw, view.pitch, view.distance);
        Some(view.distance)
    }

    /// The time of day the act has now.
    pub(super) fn credits_hours(&self) -> Option<f32> {
        let show = self.credits_show.as_ref()?;
        // (TA knew no hours but its own.)
        if show.in_1997() { return Some(12.0); }
        show.run.as_ref()?.hours(show.clock.max(0.0))
    }

    /// Whether a film is playing (the battle behind is the film's).
    pub(super) fn credits_playing(&self) -> bool {
        self.credits_show.as_ref().is_some_and(|s| s.world.is_some())
    }

    pub(super) fn credits_sound_level(&self) -> Option<f32> {
        let show = self.credits_show.as_ref()?;
        let shut = show.showing().doors.map_or(0.0, |d| d.shut);
        Some(match show.picture() {
            Picture::Battle => SOUND_LEVEL * (1.0 - shut),
            Picture::Room => SOUND_ON_THE_TUBE * (1.0 - shut),
            Picture::Dark | Picture::Space => 0.0,
        })
    }

    /// Makes the world of act `k` (a new battle: its scene's map, nobody's eyes on it), puts its scene on it
    /// and its signs up in it, from its first second.
    fn credits_world(&mut self, show: &mut Show, k: usize) -> Result<crate::stage::StageRun> {
        let act = &show.acts[k];
        let world = act.stage.map.clone().ok_or_else(|| anyhow!("the scene names no map"))?;
        // (What its armies say themselves they say whole, or the doors do: a mod may have no such units.)
        if act.stage.shots.is_empty() {
            let gone = act.stage.clone().prune_missing(|kind| self.assets.types.id(kind).is_some());
            anyhow::ensure!(gone.is_empty(), "its armies are not in the game: {}", gone.join(", "));
        }
        let mut setup = act.stage.setup(Some(&world), &self.assets)?;
        setup.local_player = None;
        let started = Instant::now();
        // The menu's battle (its film) goes; so does the last act's world.
        self.menu_film = None;
        self.audio.reset_scene();
        self.renderer.clear_particles();
        self.game = Game::new(&self.assets, &mut self.renderer, &setup)?;
        self.game.tally.enabled = false;
        let run = crate::stage::StageRun::begin(&act.stage, &mut self.game);
        let start = crate::scene::game_seconds(self.game.sim.tick, 0.0);
        self.game.effects.scene_weather(act.stage.rain.unwrap_or(false), start as f32);
        self.renderer.lighting.moon_dir = act.stage.moon_dir();
        self.world_text.clear();
        let field = &self.game.sim.world;
        let sea = field.sea_level.to_f32();
        let signs = act.signs(&show.sheet, show.calm, &|x, z| crate::scene::drawn_ground(field, x, z).max(sea));
        let count = signs.len();
        self.raise_signs(signs);
        log::info!("credits: act {k} ({}) on {world} made in {:.2} s, {count} signs; the song at {:.2} s", act.part.id, started.elapsed().as_secs_f32(), show.song);
        Ok(run)
    }
}
