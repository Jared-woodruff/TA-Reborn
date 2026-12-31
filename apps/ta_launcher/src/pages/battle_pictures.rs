//! The battles on the pages: where the pictures that the player's own game takes of them (`crate::scenes`) are seen, on the
//! Play page's great screen, in the bays of the ways into the game and wherever else a page tells of one by its picture;
//! and when there is the peace for the game to take them.

use egui::{Color32, Context, Id, Painter, Rect, TextureHandle, Ui, Vec2};
use ta_config::pictures::Subject;
use ta_ui::motion;

use super::deck::{self, Mode};
use crate::app::{LauncherApp, Page};
use crate::scenes::Order;

/// How long the launcher has been open before the game is started for pictures; and how long the look has stood as it is
/// by then, where it is seen and elsewhere: a player trying one after another has none taken of those between (seconds).
const OPENED: f64 = 5.0;
const SETTLED: f64 = 3.0;
const ELSEWHERE: f64 = 10.0;
/// How long the great screen takes to go over from the land to the battle, or back (seconds).
const GOES_OVER: f32 = 0.5;

/// The battle that stands for a way into the game.
fn subject(mode: Mode) -> Subject {
    match mode {
        Mode::Tutorial => Subject::Tutorial,
        Mode::Skirmish => Subject::Skirmish,
        Mode::Campaign => Subject::Campaign,
        Mode::Scenarios => Subject::Scenarios,
        Mode::Conquest => Subject::Conquest,
        Mode::Multiplayer => Subject::Multiplayer,
    }
}

/// `picture` filling `rect`, `light` of its light, `over` what is there (1: nothing of that is seen).
fn window_over(painter: &Painter, picture: &TextureHandle, rect: Rect, light: f32, over: f32) {
    let uv = deck::window(picture.size_vec2(), rect, 1.0, Vec2::ZERO);
    painter.image(picture.id(), rect, uv, Color32::from_gray((255.0 * light.clamp(0.0, 1.0)) as u8).gamma_multiply(over));
}

impl LauncherApp {
    /// The pictures of the look the player has now, each frame, whether the window is seen or not: read, and taken by the
    /// game where there are none, while nothing else goes on.
    pub(crate) fn follow_the_scenes(&mut self, ctx: &Context) {
        let graphics = &self.config.graphics;
        let skin = |id: &str| self.skins.catalog.entries.iter().find(|entry| entry.id == id);
        // (One of the player's own is not known until they have been looked through, as the launcher opens.)
        let known = |id: &str| id == "reborn" || id.starts_with("builtin:") || skin(id).is_some() || !self.skins.busy();
        if known(&graphics.unit_skin) && known(graphics.enemy_skin()) {
            self.scenes.follow(ctx, &self.config, |id| skin(id).map_or(0, |entry| entry.version));
        }
        self.scenes.poll(ctx);
        // (PLAY, or a setup that is to put another game in this one's place, does not wait for it.)
        if self.game_running() || self.launching.is_some() || self.update_go {
            self.scenes.stop();
            return;
        }
        let now = ctx.input(|i| i.time);
        // (Where the game has just gone wrong it is left alone: the player has that to see to.)
        if self.game.went_wrong() || self.working() || self.start.tells() || now < OPENED {
            if now < OPENED { ctx.request_repaint_after(std::time::Duration::from_secs_f64(OPENED - now + 0.02)); }
            return;
        }
        let Some(game_dir) = self.detection.install().map(|install| install.root.clone()) else { return };
        let settled = if self.page == Page::Play && self.experience_was.is_none() { SETTLED } else { ELSEWHERE };
        let (profile_root, profile_id) = (self.store.dir(), self.commander());
        self.scenes.take(ctx, settled, |folder, shots| {
            let exe = crate::launch::game_exe().filter(|exe| exe.is_file())?;
            Some(Order { exe, game_dir, profile_root, profile_id, folder, shots })
        });
    }

    /// The picture that tells of a way into the game, and how far it has come in: the battle the player's game took for
    /// it, else the poster that comes with the launcher.
    pub(super) fn way_picture(&self, ctx: &Context, mode: Mode) -> Option<(&TextureHandle, f32)> {
        let subject = subject(mode);
        match self.scenes.picture(ctx, subject) {
            Some(seen) => Some((seen.picture, if seen.alone { seen.come } else { 1.0 })),
            None if self.scenes.comes(subject) => None,
            None => self.posters.picture(ctx, mode),
        }
    }

    /// The same filling `rect`, `light` of its light at rest and all of it as it is lit (`hot`), the one coming in over the
    /// one before it. Whether there was any.
    pub(super) fn paint_way(&self, ui: &Ui, mode: Mode, rect: Rect, hot: f32, light: f32) -> bool {
        let (ctx, painter, subject) = (ui.ctx(), ui.painter(), subject(mode));
        let light = egui::lerp(light..=1.0, hot);
        let seen = self.scenes.picture(ctx, subject);
        let mut any = false;
        if !self.scenes.covers(ctx, subject) && let Some((poster, come)) = self.posters.picture(ctx, mode) {
            window_over(painter, poster, rect, light * come, 1.0);
            any = true;
        }
        if let Some(seen) = seen {
            if let Some(before) = seen.before { window_over(painter, before, rect, light, 1.0); }
            window_over(painter, seen.picture, rect, light, seen.come);
            any = true;
        }
        any
    }

    /// How much of the great screen its battle has, on the way from the land to it or back (0 to 1): it stands there while
    /// the screen has nothing to tell of a battle of the player's own (`idle`).
    pub(super) fn battle_over(&self, ctx: &Context, idle: bool) -> f32 {
        let to = if idle && self.scenes.holds(Subject::Battle) { 1.0 } else { 0.0 };
        if self.capture.is_some() { to } else { motion::glide(ctx, Id::new("launcher_battle_over"), to, GOES_OVER) }
    }

    /// Whether the battle is all that is seen on the great screen.
    pub(super) fn battle_covers(&self, ctx: &Context, over: f32) -> bool {
        over >= 1.0 && self.scenes.covers(ctx, Subject::Battle)
    }

    /// The battle on the great screen, `over` what else is on it.
    pub(super) fn paint_battle(&self, painter: &Painter, rect: Rect, over: f32) {
        let Some(seen) = self.scenes.picture(painter.ctx(), Subject::Battle).filter(|_| over > 0.0) else { return };
        if let Some(before) = seen.before { window_over(painter, before, rect, 1.0, over); }
        window_over(painter, seen.picture, rect, 1.0, over * seen.come);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use egui::vec2;
    use ta_config::pictures::{Look, Shot, Taken, folder};

    use super::*;
    use crate::app::driven::Driven;
    use crate::app::stands::pictures;
    use crate::scenes::{Game, Scenes, Start, Way};

    fn launcher(name: &str) -> Driven {
        let (mut launcher, ..) = Driven::new(name, &["Veteran"], vec2(1600.0, 900.0));
        launcher.app.has_fought();
        launcher.with_a_game();
        launcher
    }

    /// The battles and the posters that a frame paints, by the names of their pictures.
    fn painted(launcher: &mut Driven) -> Vec<String> {
        let output = launcher.frame(Vec::new());
        let textures = launcher.ctx.tex_manager();
        let named = |id| textures.read().meta(id).map(|meta| meta.name.clone());
        let mut names: Vec<String> = pictures(&output).into_iter().filter_map(|(id, ..)| named(id)).filter(|name| name.starts_with("scene ") || name.starts_with("poster ")).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Frames until those it paints are `these`.
    fn until_painted(launcher: &mut Driven, what: &str, these: impl Fn(&[String]) -> bool) {
        let since = std::time::Instant::now();
        loop {
            let names = painted(launcher);
            if these(&names) { return; }
            assert!(since.elapsed() < crate::PATIENCE, "{what}: {names:?}");
            launcher.time += 0.1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Kept from an earlier start, the battles are on the great screen and in the bays, where the posters were; as the
    /// player goes over to the other experience, those of that one. Switched off, the posters are back.
    #[test]
    fn the_page_shows_the_battles_of_the_experience_chosen() {
        let mut launcher = launcher("battle_pictures");
        let posters = |names: &[String]| names.len() >= 6 && names.iter().all(|name| name.starts_with("poster "));
        until_painted(&mut launcher, "a poster in every bay", posters);
        let [reborn, classic] = [Look::Reborn, Look::Classic].map(|look| {
            let set = Taken::with(look, &launcher.app.config).set(look, |_| 0);
            let mut names: Vec<String> = Subject::ALL.into_iter().map(|subject| {
                let shot = Shot { set: set.clone(), subject };
                let file = shot.file(&folder(&launcher.root));
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                image::RgbImage::from_pixel(32, 18, image::Rgb([90, 80, 70])).save(file).unwrap();
                format!("scene {shot}")
            }).collect();
            names.sort();
            names
        });
        launcher.app.scenes = Scenes::new(&launcher.root, Way::default(), None);
        until_painted(&mut launcher, "the battles in Reborn's look", |names| names == reborn);
        launcher.click("CLASSIC TA, EXPERIENCE");
        until_painted(&mut launcher, "the same in TA's", |names| names == classic);
        launcher.app.config.launcher.battle_pictures = false;
        until_painted(&mut launcher, "the posters again", posters);
        launcher.done();
    }

    /// The game at the pictures: once the look has stood for a while, not before; the footer tells of it, the launcher
    /// may be closed for all that, and PLAY has it ended.
    #[test]
    fn play_does_not_wait_for_the_pictures() {
        struct Hangs(Arc<AtomicUsize>);
        impl Game for Hangs {
            fn ended(&mut self) -> Option<bool> { None }
            fn end(&mut self) { self.0.fetch_add(1, Ordering::Relaxed); }
        }
        let mut launcher = launcher("battle_pictures_play");
        crate::launch::stand_in::game_that_runs_on();
        let (started, ended) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (starts, ends) = (started.clone(), ended.clone());
        let start: Start = Arc::new(move |order| {
            assert_eq!(order.shots.len(), 2 * Subject::ALL.len());
            starts.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(Hangs(ends.clone())))
        });
        launcher.wait(OPENED);
        launcher.app.scenes = Scenes::new(&launcher.root, Way::default(), Some(start));
        launcher.settle();
        launcher.wait(SETTLED - 0.5);
        assert_eq!((launcher.app.scenes.under_way(), started.load(Ordering::Relaxed)), (None, 0), "the look has only just been chosen");
        launcher.wait(1.0);
        launcher.until(|_| started.load(Ordering::Relaxed) == 1);
        launcher.settle();
        assert_eq!(launcher.app.scenes.under_way(), Some((0, 2 * Subject::ALL.len())));
        assert!(launcher.words.iter().any(|word| word.text == "BATTLE PICTURES"), "the footer tells of it");
        assert!(launcher.app.work_at_risk().is_empty(), "nothing is lost with it");
        let play = launcher.play().unwrap().rect.center();
        launcher.click_at(play);
        assert_eq!(launcher.app.scenes.under_way(), None);
        launcher.until(|_| ended.load(Ordering::Relaxed) == 1);
        launcher.wait(SETTLED + 1.0);
        assert_eq!((launcher.app.scenes.under_way(), started.load(Ordering::Relaxed)), (None, 1), "nor again while the player's game runs");
        launcher.app.game.end();
        launcher.done();
    }
}
