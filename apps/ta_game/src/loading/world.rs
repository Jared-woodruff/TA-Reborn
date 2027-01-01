//! The game's own loading screen: a world at war seen from orbit by night (`ta_render::orbit`), the sun
//! coming up over its edge as the loading goes on, and the game's name in the sky, built from its first
//! letter to its last with it (`ta_ui::loading::opening`). Loaded, the game takes over at once and what
//! is left of the screen plays over it: the words go, the eye falls towards the world and into the
//! clouds over it, and they part on what the game shows, the title menu taking the name to its corner.
//! Straight into a battle it is the battle's own screen that is there under the clouds, its map on the
//! table (`scene.rs`): from orbit to the ground in one shot.
//!
//! Back from a battle to the menus it is the same world a little before sunrise: the eye goes up from
//! the battle's last picture through the clouds, which close under it, to its orbit, and falls back
//! into them over the menus. (Without the clouds the picture fades away over the world.)
//!
//! What draws it is made once ([`Making`]), beside everything else that loads: until it is there the
//! screen has the dark of the sky, and the words. A graphics card that refuses it has the bay.
//!
//! In a menu theme with a film (MENU THEME, `menu_theme.rs`) it is that which stands behind the words
//! ([`Of::Film`]), and goes on behind the title page without a cut ([`World::give_film`]): nothing falls
//! there, the screen's words go from over it and the menu's plates come.

use std::sync::{Arc, mpsc};

use anyhow::Result;
use egui::{Color32, Id, LayerId, Order, Rect, TextureId, pos2};
use ta_render::orbit::{self, Orbit, Pictures, Shot, Under, View};
use ta_ui::film::Film;
use ta_ui::loading::opening::Sky;
use ta_ui::motion::{clamp01, in_out_cubic, lerp, out_cubic, smooth};

use super::scene::{Page, pixels};

/// The night before there is a picture of it.
const DARK: Color32 = Color32::from_rgb(3, 4, 8);
/// How long the picture takes to come up out of it, and the page it came from to go (seconds); and how
/// long the words let that go before they come.
const DAWN: f32 = 0.45;
const PAGE: f32 = 0.34;
const AFTER_PAGE: f32 = 0.28;
/// The loading over: how long its words take to go; how long the eye falls, and from when on through
/// the clouds, which it is under by the end; and from when on what loads next has its time (seconds).
/// With reduced motion, or before there is a picture of it, it only fades.
const WORDS: f32 = 0.20;
const FALL: f32 = 1.50;
const INTO: f32 = 0.15;
const HOLD: f32 = 0.16;
const FADE: f32 = 0.28;
/// On the way back the eye rises from so far down (of the whole fall), for so long; it is over the
/// clouds it came up through after so long, and high enough over them to fall again after that share of
/// it, however soon the menus are there (seconds).
const LOW: f32 = 0.55;
const RISE: f32 = 1.5;
const CLIMB: f32 = 1.25;
const HIGH: f32 = 0.6;
/// How long what stands over a battlefield takes to go from it as the player leaves: a dialog, the result.
const OFF: f32 = 0.24;
/// How far the sun has come on the way back as the loading begins.
const LATE: f32 = 0.79;
/// The war has been on for so long when the screen comes up (seconds of its clock).
const BEFORE: f32 = 2.6;
/// So many of the game's first frames, which may take long, have little of its time ([`World::step`]).
const FIRST: u32 = 4;

/// What draws the world from orbit: there, or being made.
pub enum Making {
    There(Arc<Orbit>),
    Coming(mpsc::Receiver<Result<Arc<Orbit>>>),
}

/// The work of making it, for whoever is to do it.
pub type Work = Box<dyn FnOnce() + Send>;

impl Making {
    /// Begins to make it for `device`: on a thread of its own, or, where the graphics driver makes one
    /// thing at a time (`orbit::may_be_made_aside`), by the thread that makes the rest: the work to be
    /// done there first comes back with it.
    pub fn begin(device: &wgpu::Device, queue: &wgpu::Queue) -> (Making, Option<Work>) {
        let (made, coming) = mpsc::channel();
        let (device, queue) = (device.clone(), queue.clone());
        let work = move || {
            let orbit = Orbit::new(&device, &queue).map(Arc::new);
            let clouds = orbit.as_ref().ok().cloned();
            made.send(orbit).ok();
            // (Its picture is up before the clouds it falls through at the end are made.)
            if let Some(orbit) = clouds && let Err(e) = orbit.make_clouds(&device) {
                log::warn!("{e:#}");
            }
        };
        if !orbit::may_be_made_aside() {
            return (Making::Coming(coming), Some(Box::new(work)));
        }
        // (A driver compiles its shaders on it: the room the loader's thread has for that.)
        let spawned = std::thread::Builder::new().name("orbit".into()).stack_size(16 << 20).spawn(work);
        if let Err(e) = spawned {
            log::warn!("no thread for the world from orbit: {e}");
        }
        (Making::Coming(coming), None)
    }

    /// It, once it is made; an error where it is not to be had.
    fn there(&mut self) -> Result<Option<Arc<Orbit>>> {
        if let Making::Coming(coming) = self {
            match coming.try_recv() {
                Ok(orbit) => *self = Making::There(orbit?),
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(mpsc::TryRecvError::Disconnected) => anyhow::bail!("nothing makes it"),
            }
        }
        let Making::There(orbit) = self else { return Ok(None) };
        Ok(Some(orbit.clone()))
    }
}

/// What the player leaves for the menus: the last picture of it (`scene::copy`), and out of a battle that
/// of the battlefield alone, nothing of the interface over it, and its light.
#[derive(Default)]
pub struct Left {
    pub page: Option<wgpu::Texture>,
    pub field: Option<wgpu::Texture>,
    pub light: Under,
}

/// What the screen is of.
pub enum Of {
    Orbit(Making),
    /// A menu theme's film.
    Film(Film),
}

/// Where the sun is while the name stands before a film, which has a light of its own: nowhere near it.
const NO_SUN: (f32, f32) = (-8.0, -8.0);

/// Which way the player is going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Into the game, which starts.
    In,
    /// Back to its menus.
    Back,
}

pub struct World {
    of: Of,
    way: Way,
    /// Reduced motion: only the sun moves. Reduced flashes: nothing flashes.
    plain: bool,
    gentle: bool,
    /// The pictures, the world's and the clouds' over it, and what the interface knows them by.
    pictures: Option<([TextureId; 2], Pictures)>,
    /// The last pictures of what the player leaves ([`Left`]).
    page: Option<Page>,
    field: Option<Page>,
    /// Its own clock (seconds), when its words begin by it, and when the first picture of it was there.
    clock: f32,
    words_from: f32,
    came: Option<f32>,
    /// Whether there are clouds to fall through, and whether the eye came up through them out of what the
    /// player leaves.
    cloudy: bool,
    climbs: bool,
    /// The light of that, and of what is under the clouds in the end ([`Self::lit`]).
    light: Under,
    lands: Under,
    /// How far the loading has come (0..1), and how much of it is this screen's (less than all of it
    /// before a battle, whose own comes after).
    come: f32,
    whole: f32,
    /// How long ago it was over (seconds), and whether the eye falls from there: with a picture to fall
    /// out of.
    over: Option<f32>,
    falls: bool,
    /// What it loaded has nothing to show yet: it stays whole till then ([`Self::wait`]).
    waits: bool,
    /// The title menu has the name.
    taken: bool,
    /// How far the rail along the foot was filled as it left the screen before ([`Self::carried`]).
    rail: f32,
    /// It came from a loading that is over: the rest of its sunrise is quick, whatever the one after it tells.
    handed: bool,
    /// Its frames so far over what it loaded.
    frames: u32,
}

impl World {
    /// The screen the game starts with. `plain`: with reduced motion; `gentle`: with reduced flashes.
    pub fn start(of: Of, plain: bool, gentle: bool) -> World {
        Self::new(of, Way::In, Left::default(), plain, gentle)
    }

    /// The screen on the way back to the menus, from what the player `left`.
    pub fn back(of: Of, left: Left, plain: bool, gentle: bool) -> World {
        Self::new(of, Way::Back, left, plain, gentle)
    }

    fn new(of: Of, way: Way, left: Left, plain: bool, gentle: bool) -> World {
        let [page, field] = [left.page, left.field].map(|picture| picture.filter(|_| !plain).map(Page::of));
        let cloudy = matches!(&of, Of::Orbit(Making::There(orbit)) if orbit.has_clouds());
        let climbs = page.is_some() && cloudy;
        let words_from = if climbs { CLIMB * 0.3 } else if page.is_some() { AFTER_PAGE } else { 0.0 };
        World { of, way, plain, gentle, pictures: None, page, field, clock: 0.0, words_from, came: None, cloudy, climbs, light: left.light, lands: Under::NIGHT, come: 0.0, whole: 1.0, over: None, falls: false, waits: false, taken: false, rail: 0.0, handed: false, frames: 0 }
    }

    /// Only the first `share` of the loading is this screen's: a battle's own takes the rest.
    pub fn before_a_battle(&mut self, share: f32) {
        self.whole = share.max(0.01);
    }

    /// It goes on on another loading screen, that of the battle loaded next: as it stands, its picture
    /// drawn again there, and the rail filled on from where it is (`rail`).
    pub fn carried(mut self, rail: f32) -> World {
        // (A film's pictures are the other screen's own.)
        if let Of::Film(film) = &mut self.of { *film = film.carried(); }
        World { pictures: None, page: None, field: None, climbs: false, lands: Under::TABLE, rail, handed: true, ..self }
    }

    /// The film it is of, for the menus to go on with, once: it keeps the picture shown last while it goes.
    pub fn give_film(&mut self) -> Option<Film> {
        let Of::Film(film) = &mut self.of else { return None };
        (film.ready() && film.goes_on()).then(|| film.carried())
    }

    /// The film it is of goes on to where it is by now, for `ctx` to show; `wait`: a capture does, however long that takes.
    pub fn play(&mut self, ctx: &egui::Context, wait: bool) {
        let Of::Film(film) = &mut self.of else { return };
        film.at(ctx, self.clock.into(), wait);
        if film.ready() { self.came.get_or_insert(self.clock); }
    }

    pub fn rail(&self) -> f32 {
        self.rail
    }

    /// How long its words have been there (seconds), on whatever screens: they wait until the page the
    /// player leaves is as good as gone, not to stand over its own.
    pub fn time(&self) -> f32 {
        (self.clock - self.words_from).max(0.0)
    }

    /// It is over almost as soon as it is up: the way back to the menus.
    pub fn brief(&self) -> bool {
        self.way == Way::Back
    }

    /// What draws it, for the next time.
    pub fn orbit(&self) -> Option<Arc<Orbit>> {
        match &self.of {
            Of::Orbit(Making::There(orbit)) => Some(orbit.clone()),
            Of::Orbit(Making::Coming(_)) | Of::Film(_) => None,
        }
    }

    /// `dt` seconds on: the loading has come so far (0..1), or is `over` and what it loaded is there.
    pub fn step(&mut self, dt: f32, come: f32, over: bool) {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        let come = if self.handed { self.come + (1.0 - self.come) * (1.0 - (-dt * 24.0).exp()) } else { come / self.whole };
        self.come = come.clamp(self.come, 1.0);
        let stays = self.waits || self.climbs && self.clock < CLIMB * HIGH;
        if over && !(stays && self.over.is_none()) {
            // (It begins to go on the first frame over what it loaded, not in the time that took.)
            if self.over.is_none() {
                self.falls = self.can_fall();
            }
            let most = if self.frames < FIRST { 0.05 } else { 0.1 };
            self.over = Some(self.over.map_or(0.0, |o| o + dt.min(most)));
            self.frames += 1;
        }
    }

    fn can_fall(&self) -> bool {
        !self.plain && self.came.is_some() && self.cloudy
    }

    /// How long nothing is seen of what it loaded once it has begun to go (seconds).
    pub fn covers_for(&self) -> f32 {
        if self.can_fall() { INTO + (FALL - INTO) * orbit::CLOSED } else { 0.0 }
    }

    /// The loading is as good as done, as this screen shows it.
    pub fn risen(&self) -> bool {
        self.come > 0.994
    }

    /// What is under it has something to show, or (`waits`) not yet, as the intro while its room is
    /// being built: the world stays till then, its words and all, rather than give way to the dark.
    pub fn wait(&mut self, waits: bool) {
        self.waits = waits;
    }

    /// The clouds part in the light of what is under them. (A battle's own screen, its map on a table in the
    /// dark, and the intro's room by night have [`Under::NIGHT`], as it is from the first.)
    pub fn lit(&mut self, lands: Under) {
        self.lands = lands;
    }

    /// It has not begun to go.
    pub fn stands(&self) -> bool {
        self.over.is_none()
    }

    /// What loads next under it has yet to begin.
    pub fn holds(&self) -> bool {
        self.over.is_none_or(|over| over < HOLD)
    }

    /// The title menu has the name from here on.
    pub fn take_name(&mut self) {
        self.taken = true;
    }

    /// Whether the title menu can take it: not with reduced motion, which has it fade there.
    pub fn gives_name(&self) -> bool {
        !self.plain
    }

    /// The player has seen enough of it.
    pub fn cut_short(&mut self) {
        self.over = Some(FALL);
    }

    /// How much what is under it can be read by now (0..1): not through the thick of the clouds.
    pub fn parted(&self) -> f32 {
        smooth(clamp01((self.going() - 0.35) / 0.40))
    }

    /// How far its words have gone (0..1), and whether there is nothing left of it.
    pub fn words(&self) -> f32 {
        self.over.map_or(0.0, |over| clamp01(over / WORDS))
    }

    pub fn gone(&self) -> bool {
        self.over.is_some_and(|over| over >= if self.falls { FALL } else { FADE })
    }

    /// How far through the clouds the eye is (0 over them, 1 under them): on its way up out of a battle,
    /// or falling.
    fn clouds(&self) -> f32 {
        self.climbing().max(self.falling())
    }

    fn climbing(&self) -> f32 {
        let left = if self.climbs { 1.0 - clamp01(self.clock / CLIMB) } else { 0.0 };
        left * left
    }

    fn falling(&self) -> f32 {
        self.over.filter(|_| self.falls).map_or(0.0, |over| clamp01((over - INTO) / (FALL - INTO)))
    }

    /// What the player leaves is still to be seen: under the clouds till they have closed, or fading away.
    fn leaving(&self) -> bool {
        if self.climbs { self.climbing() > orbit::CLOSED } else { self.clock <= PAGE }
    }

    /// How much of it has gone from over what was loaded (0..1): the clouds part once there is nothing but
    /// them.
    fn going(&self) -> f32 {
        match self.over {
            Some(_) if self.falls => clamp01((self.falling() - orbit::CLOSED) / (1.0 - orbit::CLOSED)),
            Some(over) => smooth(over / FADE),
            None => 0.0,
        }
    }

    /// How much of the picture has come up out of the dark (0..1).
    fn shown(&self) -> f32 {
        match self.came.filter(|_| self.pictures.is_some() || matches!(self.of, Of::Film(_))) {
            Some(_) if self.plain || self.climbs => 1.0,
            Some(came) => smooth((self.clock - came) / DAWN),
            None => 0.0,
        }
    }

    /// The world as it is seen now in a picture `aspect` times as wide as it is tall.
    fn view(&self, aspect: f32) -> View {
        let fallen = self.over.filter(|_| self.falls).map_or(0.0, |over| in_out_cubic(clamp01(over / (FALL * 1.15))));
        let low = if self.way == Way::Back && !self.plain { LOW * (1.0 - out_cubic(clamp01(self.clock / RISE))) } else { 0.0 };
        let dive = lerp(low, 1.0, fallen);
        let come = if self.way == Way::Back { lerp(LATE, 1.0, self.come) } else { self.come };
        let under = if self.climbing() > self.falling() { self.light } else { self.lands };
        View::sunrise(&Shot { come, time: BEFORE + self.clock, aspect, dive, clouds: self.clouds(), under, still: self.plain, gentle: self.gentle })
    }

    /// The sky the name stands in, in a window `aspect` times as wide as it is tall.
    pub fn sky(&self, aspect: f32) -> Sky {
        let built = if self.plain || self.way == Way::Back { 1.0 } else { self.come };
        if let Of::Film(_) = self.of {
            // (As it stands on the title page: in no light but its own.)
            return Sky { sun: NO_SUN, dawn: 1.0, built, taken: self.taken };
        }
        let view = self.view(aspect);
        Sky { sun: view.sun_at(aspect), dawn: smooth(view.sun_seen().x) * self.shown(), built, taken: self.taken }
    }

    /// Draws the picture for a window of `size` pixels, before the interface that shows it. An error
    /// where it cannot be had (any more): the caller goes on without. `shared`: the graphics card is
    /// part of the processor.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, interface: &mut egui_wgpu::Renderer, size: (u32, u32), shared: bool) -> Result<()> {
        for page in self.page.iter_mut().chain(&mut self.field) {
            page.known(device, interface);
        }
        if !self.leaving() {
            for page in self.page.take().into_iter().chain(self.field.take()) {
                page.forget(interface);
            }
        }
        let Of::Orbit(making) = &mut self.of else { return Ok(()) };
        let Some(orbit) = making.there()? else { return Ok(()) };
        self.cloudy = orbit.has_clouds();
        let pixels = pixels(size, shared);
        if self.pictures.as_ref().is_none_or(|(_, p)| p.size() != pixels) {
            self.let_go(interface);
            let made = orbit.pictures(device, pixels.0, pixels.1)?;
            let ids = [&made.world, &made.clouds].map(|t| interface.register_native_texture(device, &t.view, wgpu::FilterMode::Linear));
            self.pictures = Some((ids, made));
        }
        let Some((_, pictures)) = &self.pictures else { return Ok(()) };
        self.came.get_or_insert(self.clock);
        orbit.draw(queue, encoder, &self.view(size.0 as f32 / size.1.max(1) as f32), pictures, None);
        Ok(())
    }

    /// Lets go of its pictures, which `interface` knows: before another shows them.
    fn let_go(&mut self, interface: &mut egui_wgpu::Renderer) {
        for id in self.pictures.take().into_iter().flat_map(|(ids, _)| ids) {
            interface.free_texture(&id);
        }
    }

    /// What its interface knows its pictures by, for that to forget once the frame they were last in is drawn.
    pub fn known_by(self) -> Vec<TextureId> {
        let pages = [self.page, self.field].into_iter().flatten().filter_map(|page| page.id());
        self.pictures.into_iter().flat_map(|(ids, _)| ids).chain(pages).collect()
    }

    /// The picture over the whole window, what the player leaves under its clouds or fading away over it.
    /// (Under the words; [`Self::draw`] drew it before.)
    pub fn paint(&self, ctx: &egui::Context) {
        let screen = ctx.viewport_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::new("loading_map")));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let (here, shown) = (1.0 - self.going(), self.shown());
        let leaving = self.leaving();
        let [page, field] = [&self.page, &self.field].map(|page| page.as_ref().filter(|_| leaving).and_then(Page::id));
        if shown < 1.0 {
            painter.rect_filled(screen, 0.0, DARK.gamma_multiply(here));
        }
        if self.climbs {
            // (What stood over the battlefield is gone from it before the clouds have closed.)
            let over = if field.is_some() { 1.0 - smooth(self.clock / OFF) } else { 1.0 };
            for (id, there) in [(field, 1.0), (page, over)] {
                if let Some(id) = id.filter(|_| there > 0.0) {
                    painter.image(id, screen, whole, Color32::WHITE.gamma_multiply(there));
                }
            }
        }
        if let Of::Film(film) = &self.of && let Some(picture) = film.picture() {
            crate::menu_theme::behind_the_menus(&painter, screen, picture, 1.0, here * shown);
        }
        if let Some(([world, clouds], _)) = &self.pictures {
            // (What the clouds have parted on shows through their own picture, which is clear there.)
            let there = if self.falls { shown } else { here * shown };
            let (of_the_world, of_the_clouds) = orbit::shows(self.clouds());
            for (id, _) in [(world, of_the_world), (clouds, of_the_clouds)].into_iter().filter(|(_, shows)| *shows) {
                painter.image(*id, screen, whole, Color32::WHITE.gamma_multiply(there));
            }
        }
        if !self.climbs && let Some(id) = page {
            painter.image(id, screen, whole, Color32::WHITE.gamma_multiply(here * (1.0 - smooth(self.clock / PAGE))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of what is under it shows yet.
    fn covers(w: &World) -> bool {
        w.going() <= 0.0
    }

    fn world(way: Way, plain: bool) -> World {
        let (_, coming) = mpsc::channel();
        // (As with a picture of it there from the first, and the clouds.)
        World { came: Some(0.0), cloudy: true, ..World::new(Of::Orbit(Making::Coming(coming)), way, Left::default(), plain, false) }
    }

    fn film() -> Film {
        Film::new("disc.m1v", || Ok(crate::menu_theme::tests::FILM.to_vec()))
    }

    /// In a menu theme with a film that stands behind the words: it comes up out of the dark as soon as there is a picture
    /// of it, its name in no light but its own; once all has loaded nothing falls, it goes from over the menus, and those go on with
    /// it from where it is.
    #[test]
    fn a_themes_film_stands_in_the_worlds_place() {
        let ctx = egui::Context::default();
        for way in [Way::In, Way::Back] {
            let mut w = if way == Way::In { World::start(Of::Film(film()), false, false) } else { World::back(Of::Film(film()), Left::default(), false, false) };
            assert!(w.shown() == 0.0 && w.give_film().is_none() && w.orbit().is_none(), "nothing before there is a picture of it");
            let (mut last, mut frames) = (0.0, 0);
            while w.shown() < 1.0 {
                w.step(1.0 / 30.0, frames as f32 / 30.0, false);
                w.play(&ctx, true);
                let sky = w.sky(1.6);
                assert!(w.shown() >= last && sky.sun == NO_SUN && sky.dawn == 1.0 && sky.built == if way == Way::Back { 1.0 } else { w.come });
                (last, frames) = (w.shown(), frames + 1);
            }
            assert!((10..20).contains(&frames), "up within {DAWN} s: {frames} frames");
            assert!(w.covers_for() == 0.0 && w.clouds() == 0.0);
            let mut given = w.give_film().expect("a film to go on with");
            assert!(given.ready() && given.goes_on() && given.at(&ctx, 0.0, true).is_some());
            assert!(w.give_film().is_none(), "once: a second would have no more to come, and stand still behind the menus");
            let Of::Film(kept) = &w.of else { panic!("a film") };
            assert!(kept.picture().is_some(), "it keeps its picture while it goes");
            w.step(1.0 / 30.0, 1.0, false);
            let (mut last, mut frames) = (0.0, 0);
            while !w.gone() {
                w.step(1.0 / 30.0, 1.0, true);
                w.play(&ctx, true);
                assert!(!w.falls && w.going() >= last && w.clouds() == 0.0);
                (last, frames) = (w.going(), frames + 1);
                assert!(frames < 60, "it goes");
            }
            assert!(last > 0.99);
        }
        // (It plays by the screen's clock. Carried to the next loading screen it is the same film, further on, not one begun
        // again: with its picture, but in none of the other window's textures.)
        let mut w = World::start(Of::Film(film()), false, false);
        let played = |w: &mut World| {
            crate::menu_theme::tests::written(&ctx);
            w.step(0.2, 1.0, false);
            w.play(&ctx, true);
            crate::menu_theme::tests::written(&ctx)
        };
        assert!(played(&mut w) && played(&mut w) && played(&mut w));
        let mut w = w.carried(0.4);
        let Of::Film(film) = &w.of else { panic!("a film") };
        assert!(film.ready() && film.picture().is_none());
        assert!(w.rail() == 0.4 && played(&mut w) && w.give_film().is_some_and(|film| film.ready()));
        // (One slow to be read: the dark is kept until there is a picture of it, however long that takes, and it comes up from there.)
        let (read, reading) = std::sync::mpsc::channel::<()>();
        let slow = Film::new("slow", move || {
            let _ = reading.recv();
            Ok(crate::menu_theme::tests::FILM.to_vec())
        });
        let mut w = World::start(Of::Film(slow), false, false);
        let mut on = |wait: bool| {
            w.step(1.0 / 30.0, 0.5, false);
            w.play(&ctx, wait);
            w.shown()
        };
        assert!((0..60).all(|_| on(false) == 0.0), "nothing of it yet");
        read.send(()).unwrap();
        assert!(on(true) == 0.0 && (0.0..0.5).contains(&on(true)));
    }

    /// The game's start: the sun and the name come with the loading and never go back; all of both are
    /// there when it is over, whatever the loading's last steps told.
    #[test]
    fn the_name_and_the_sun_come_with_the_loading() {
        let mut w = world(Way::In, false);
        let mut last = w.sky(16.0 / 9.0);
        assert_eq!((last.built, w.words(), w.gone()), (0.0, 0.0, false));
        for k in 0..=100 {
            w.step(0.016, [k as f32 / 100.0, 0.2][k % 2], false);
            let sky = w.sky(16.0 / 9.0);
            assert!(sky.built >= last.built && sky.sun.1 <= last.sun.1 + 1e-4, "it never goes back: {k}");
            last = sky;
        }
        assert!(w.risen() && last.built == 1.0);
    }

    /// Before a battle the screen has done its part once the game's own things are read.
    #[test]
    fn before_a_battle_it_is_done_sooner() {
        let mut w = world(Way::In, false);
        w.before_a_battle(0.64);
        w.step(0.016, 0.32, false);
        assert!((w.sky(1.6).built - 0.5).abs() < 1e-3);
        w.step(0.016, 0.64, false);
        assert!(w.risen());
    }

    /// Once what loaded is there it goes: the words first, then the picture, whole till then; a slow
    /// first frame of the game's takes none of it away.
    #[test]
    fn it_goes_over_what_it_loaded() {
        for plain in [false, true] {
            let mut w = world(Way::In, plain);
            w.step(0.016, 1.0, false);
            w.step(0.4, 1.0, true);
            assert_eq!((w.words(), w.going()), (0.0, 0.0), "the first frame shows it whole");
            let (mut frames, mut last) = (0, 0.0);
            while !w.gone() {
                w.step(1.0 / 60.0, 1.0, true);
                assert!(w.going() >= last);
                (frames, last) = (frames + 1, w.going());
                assert!(frames < 200);
            }
            assert!(w.words() == 1.0 && last > 0.99, "{last}");
        }
    }

    /// The eye falls into the clouds, which close over everything before they part on what was loaded; what
    /// loads next has begun under them by then. Without a picture of the world to fall out of, or without
    /// clouds, it only fades, from the first.
    #[test]
    fn the_clouds_close_before_they_part() {
        let mut w = world(Way::In, false);
        let covered = w.covers_for();
        let mut last = 0.0;
        while !w.gone() {
            w.step(1.0 / 60.0, 1.0, true);
            let (over, clouds) = (w.over.unwrap(), w.clouds());
            assert!(clouds >= last && covers(&w) == (clouds <= orbit::CLOSED), "{clouds} at {over}");
            assert!((over - covered).abs() < 0.02 || covers(&w) == (over < covered), "{over}");
            assert!(covers(&w) || !w.holds(), "seen before its time has begun: {over}");
            assert!(w.parted() == 0.0 || clouds > 0.6, "names in the thick of them: {clouds}");
            last = clouds;
        }
        assert!(last == 1.0 && w.parted() == 1.0 && (0.5..0.9).contains(&covered), "{last}, {covered}");
        for w in [World { came: None, ..world(Way::In, false) }, World { cloudy: false, ..world(Way::In, false) }] {
            let mut w = w;
            assert_eq!(w.covers_for(), 0.0);
            w.step(1.0 / 60.0, 1.0, true);
            w.step(1.0 / 60.0, 1.0, true);
            assert!(!covers(&w) && w.clouds() == 0.0);
            // (They are there after all: it goes on fading.)
            (w.came, w.cloudy) = (Some(w.clock), true);
            w.step(1.0 / 60.0, 1.0, true);
            assert!(w.clouds() == 0.0 && w.going() > 0.0);
        }
    }

    /// Over what has nothing to show yet it stays whole, words and all, however long that takes; and goes
    /// as ever once it has. Begun, it goes on going.
    #[test]
    fn it_waits_for_what_is_under_it() {
        let mut w = world(Way::In, false);
        w.step(0.016, 1.0, false);
        w.wait(true);
        for _ in 0..200 {
            w.step(1.0 / 60.0, 1.0, true);
        }
        assert!(w.stands() && covers(&w) && !w.gone() && w.words() == 0.0);
        w.wait(false);
        w.step(1.0 / 60.0, 1.0, true);
        assert!(!w.stands() && covers(&w));
        w.wait(true);
        for _ in 0..100 {
            w.step(1.0 / 60.0, 1.0, true);
        }
        assert!(w.gone());
    }

    /// Carried on to the next loading screen, a battle's say, it stands there as it stood, risen and in
    /// its own time.
    #[test]
    fn it_goes_on_from_one_loading_screen_to_the_next() {
        let mut w = world(Way::In, false);
        for _ in 0..30 {
            w.step(1.0 / 60.0, 1.0, false);
        }
        let (sky, clock) = (w.sky(1.6), w.clock);
        let mut w = w.carried(0.6);
        w.step(0.0, 0.0, false);
        assert!(w.risen() && covers(&w) && !w.gone(), "nothing of what loads next is seen yet");
        // (Its words with it: they do not come up again.)
        assert_eq!((w.sky(1.6).sun, w.sky(1.6).built, w.time(), w.rail()), (sky.sun, sky.built, clock, 0.6));
    }

    /// Carried on before its sun was up (the window minimised as the loading before ended), it comes up all
    /// the same, without a jump, whatever the loading after it tells: a saved game's never tells of all of
    /// it, its catching up being the rest, and the screen stood still for ever.
    #[test]
    fn carried_on_early_it_rises_all_the_same() {
        let mut w = world(Way::In, false);
        w.step(0.1, 0.3, false);
        assert!(!w.risen());
        let mut w = w.carried(0.2);
        let mut before = w.come;
        for _ in 0..60 {
            w.step(1.0 / 60.0, 0.06, false);
            assert!(w.come >= before && w.come - before < 0.35, "from {before} to {}", w.come);
            before = w.come;
        }
        assert!(w.risen(), "{}", w.come);
    }

    /// A computer that draws ten frames a second sees the fall as long as it is, not twice that; only the
    /// first frames, which may take long whatever the computer, have little of it.
    #[test]
    fn ten_frames_a_second_take_no_more_of_it() {
        let mut w = world(Way::In, false);
        w.step(0.1, 1.0, false);
        let mut seconds = 0.0;
        while !w.gone() {
            w.step(0.1, 1.0, true);
            seconds += 0.1;
            assert!(seconds < FALL + 0.5, "{seconds} s");
        }
    }

    /// Out of a battle the eye goes up through the clouds, which have closed over the battle's last picture
    /// before the world is seen, and down into them again once the menus are there, however soon that is:
    /// it is over them in between, nothing jumps, and the battle and the menus are never seen at once.
    #[test]
    fn up_through_the_clouds_and_down_again() {
        for loads in [0, 10, 30, 45, 60, 300] {
            let mut w = World { climbs: true, ..world(Way::Back, false) };
            assert!(w.leaving() && w.clouds() == 1.0);
            let (mut last, mut low, mut frame) = (1.0f32, 1.0f32, 0);
            while !w.gone() {
                w.step(1.0 / 60.0, 1.0, frame >= loads);
                let now = w.clouds();
                assert!((now - last).abs() < 0.03, "{last} to {now}");
                assert!(!w.leaving() || covers(&w), "both at once");
                (last, low, frame) = (now, low.min(now), frame + 1);
                assert!(frame < 500);
            }
            assert!(last == 1.0 && low < 0.14 && !w.leaving(), "loaded after {loads} frames: {low}");
        }
    }

    /// On the way back the name is there from the first, the sun about to come up, and the eye rises.
    #[test]
    fn on_the_way_back_the_eye_rises() {
        let mut w = world(Way::Back, false);
        assert_eq!(w.sky(1.6).built, 1.0);
        let limb = |w: &World| w.sky(1.6).sun.1;
        let low = limb(&w);
        for _ in 0..120 {
            w.step(1.0 / 60.0, 0.0, false);
        }
        assert!(limb(&w) > low + 0.05, "the world sinks as the eye rises: {low} to {}", limb(&w));
        // (And falls again, from wherever it is by then: nothing jumps.)
        for risen in [6, 40, 120] {
            let mut w = world(Way::Back, false);
            for _ in 0..risen {
                w.step(1.0 / 60.0, 1.0, false);
            }
            let mut last = limb(&w);
            while !w.gone() {
                w.step(1.0 / 60.0, 1.0, true);
                assert!((limb(&w) - last).abs() < 0.03, "{last} to {}", limb(&w));
                last = limb(&w);
            }
        }
    }
}
