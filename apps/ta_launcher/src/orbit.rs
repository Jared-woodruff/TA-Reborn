//! The world from orbit on the launcher's first page: a world at war by night, as the game's own loading
//! screen sees it (`ta_render::orbit`), its sun kept under the limb until Total Annihilation is found.
//!
//! It is drawn as the maps in relief are (`crate::relief`): by a worker with a graphics device of its own,
//! each picture handed back, one under way at a time, so that a slow card draws fewer of them and never
//! late ones. The device is opened when the page first asks, and let go while nothing moves there
//! ([`Orbit::rest`]: a page left open while the game is downloaded holds no graphics memory for it) and as
//! the page is done with it ([`Orbit::close`]). Until the first picture is there, and where the card is too
//! slow for it (`relief::Pace`) or will have none of it, the page has the two that come with the launcher
//! (`pages::posters`), taken from the same place.
//! `TA_SAND_TABLE_OFF=1`, as for the maps: those two alone, to compare.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2};
use ta_render::orbit::{Shot, View};
use ta_render::orbit_studio::OrbitStudio;
use ta_render::table_studio::TablePicture;
use ta_ui::motion;

use crate::relief::{Latch, Pace, Took};

/// How long closing the launcher waits for a picture under way.
const PARTING: Duration = Duration::from_millis(1500);
/// How long the last picture takes to give way to the launcher's own, once there are to be no more (seconds).
const GOES: f32 = 0.8;

/// The world as it was last drawn.
#[derive(Clone)]
pub struct Shown {
    pub texture: TextureHandle,
    /// When the first of its pictures came (egui's time), and since when there are to be no more.
    pub since: f64,
    over: Option<f64>,
}

impl Shown {
    /// How far it has given way to the launcher's own pictures by `now` (0..1): there are to be no more of it.
    pub fn goes(&self, now: f64) -> f32 {
        self.over.map_or(0.0, |over| motion::smooth(motion::progress(now, over, GOES)))
    }
}

/// What draws it: a graphics card's studio (in tests, a colour).
trait Draws {
    fn draw(&mut self, shot: &Shot, size: (u32, u32)) -> anyhow::Result<TablePicture>;

    /// Whether it is the processor that draws.
    fn no_card(&self) -> bool {
        false
    }
}

impl Draws for OrbitStudio {
    fn draw(&mut self, shot: &Shot, size: (u32, u32)) -> anyhow::Result<TablePicture> {
        OrbitStudio::draw(self, &View::sunrise(shot), size)
    }

    fn no_card(&self) -> bool {
        OrbitStudio::no_card(self)
    }
}

type Open = fn() -> anyhow::Result<Box<dyn Draws>>;

fn open_studio() -> anyhow::Result<Box<dyn Draws>> {
    let since = Instant::now();
    let studio = OrbitStudio::new()?;
    log::info!("the world from orbit: the graphics card opened in {:.0?}", since.elapsed());
    Ok(Box::new(studio))
}

/// A picture to draw, and the page to draw again once it is there.
struct Wish {
    shot: Shot,
    size: (u32, u32),
    wake: Option<Context>,
}

/// One drawn, or why there will be none.
type Made = Result<(ColorImage, Took), String>;

struct Worker {
    wishes: Sender<Wish>,
    made: Receiver<Made>,
    thread: JoinHandle<()>,
}

pub struct Orbit {
    /// How the worker opens its device; none: no live world here.
    open: Option<Open>,
    latch: Latch,
    worker: Option<Worker>,
    /// Workers told to end, a picture of theirs under way or their device being let go of.
    parting: Vec<JoinHandle<()>>,
    shown: Option<Shown>,
    pace: Pace,
    /// The picture last asked for, and whether it is still under way.
    asked: Option<(Shot, [usize; 2])>,
    waiting: bool,
    /// The device is open, a picture drawn since.
    awake: bool,
    refused: bool,
}

impl Orbit {
    /// The launcher's own, its latch kept under its data folder.
    pub fn new(data: &Path) -> Orbit {
        let off = cfg!(test) || std::env::var_os("TA_SAND_TABLE_OFF").is_some();
        Self::with((!off).then_some(open_studio as Open), Latch::at(Some(data.join("cache").join("orbit.opening"))))
    }

    fn with(open: Option<Open>, latch: Latch) -> Orbit {
        Orbit { open, latch, worker: None, parting: Vec::new(), shown: None, pace: Pace::default(), asked: None, waiting: false, awake: false, refused: false }
    }

    /// Whether there is none here, for good: the page has the launcher's own two pictures.
    pub fn refused(&self) -> bool {
        self.refused || self.open.is_none()
    }

    /// How large the next picture is, for `points` of the page at `scale` pixels a point; and how many of them a
    /// second it moves at while nothing hurries it.
    pub fn pixels(&mut self, points: Vec2, scale: f32) -> [usize; 2] {
        self.pace.pixels(points, scale)
    }

    pub fn rate(&self) -> f64 {
        self.pace.rate()
    }

    /// The world as it was last drawn, and the next picture asked for as `shot` has it, `size` pixels large;
    /// none until the first is there, nor where there can be none (the last there was goes, [`Shown::goes`]).
    /// The page is drawn again as soon as a picture is there, unless its next frame comes by itself soon enough
    /// (`paced`).
    pub fn show(&mut self, ctx: &Context, shot: Shot, size: [usize; 2], paced: bool) -> Option<Shown> {
        self.take_in(ctx);
        let now = ctx.input(|i| i.time);
        if self.shown.as_ref().is_some_and(|shown| shown.goes(now) >= 1.0) {
            self.shown = None;
        }
        if !self.refused() && !self.waiting && self.asked != Some((shot, size)) {
            let wake = (!paced || self.shown.is_none()).then(|| ctx.clone());
            self.waiting = self.ask(Wish { shot, size: (size[0] as u32, size[1] as u32), wake });
            self.asked = Some((shot, size));
        }
        self.shown.clone()
    }

    /// The world as it was last drawn, nothing asked for.
    pub fn last(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// Whether the picture asked for has come (or never will): for captures.
    pub fn idle(&self) -> bool {
        self.refused() || !self.waiting
    }

    /// Whether the next picture comes at once (or never will): at rest, the device is opened for it first.
    pub fn awake(&self) -> bool {
        self.refused() || self.awake
    }

    /// Lets the device go while no picture is under way: the last one stays as it is, and the next asked
    /// for, once something moves again, opens it anew.
    pub fn rest(&mut self) {
        if !self.waiting {
            self.part();
        }
    }

    /// Lets the device go: the page is done with it. The last picture goes once nobody shows it any more.
    pub fn close(&mut self) {
        self.part();
        (self.shown, self.asked, self.waiting) = (None, None, false);
    }

    fn part(&mut self) {
        if let Some(worker) = self.worker.take() {
            // (Nobody left to ask it: it ends by itself once what it draws is done.)
            self.parting.push(worker.thread);
        }
        self.parting.retain(|thread| !thread.is_finished());
        self.awake = false;
    }

    /// Asks the worker for a picture, set to work the first time.
    fn ask(&mut self, wish: Wish) -> bool {
        if self.worker.is_none() {
            let Some(open) = self.open else { return false };
            if self.latch.ended() >= Latch::TRIES {
                log::warn!("the world from orbit: the launcher ended {} times running as it was begun: pictures of it until its next version", self.latch.ended());
                self.refused = true;
                return false;
            }
            let ((wishes, wished), (tell, made)) = (channel(), channel());
            let latch = self.latch.clone();
            match std::thread::Builder::new().name("world from orbit".into()).spawn(move || work(&wished, &tell, open, &latch)) {
                Ok(thread) => self.worker = Some(Worker { wishes, made, thread }),
                Err(error) => {
                    log::warn!("the world from orbit: {error}");
                    self.refused = true;
                }
            }
        }
        self.worker.as_ref().is_some_and(|worker| worker.wishes.send(wish).is_ok())
    }

    /// Takes in what the worker has drawn since.
    fn take_in(&mut self, ctx: &Context) {
        let Some(worker) = &self.worker else { return };
        let now = ctx.input(|i| i.time);
        let why = match worker.made.try_recv() {
            Ok(Ok((image, took))) => {
                (self.waiting, self.awake) = (false, true);
                match took {
                    Took::Moving(took) => self.pace.saw(now, took),
                    Took::First => {}
                    Took::NoCard => self.pace.no_card(),
                }
                match &mut self.shown {
                    Some(shown) => shown.texture.set(image, TextureOptions::LINEAR),
                    // (Of one that is not to move not even the first is shown.)
                    None if self.pace.stands() => {}
                    None => self.shown = Some(Shown { texture: ctx.load_texture("world from orbit, live", image, TextureOptions::LINEAR), since: now, over: None }),
                }
                if !self.pace.stands() {
                    return;
                }
                "too slow to draw here".to_string()
            }
            Ok(Err(why)) => why,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => "its worker has stopped".to_string(),
        };
        log::warn!("the world from orbit: {why}: pictures of it instead");
        (self.refused, self.waiting) = (true, false);
        if let Some(shown) = &mut self.shown {
            shown.over = Some(now);
        }
        self.part();
    }
}

impl Drop for Orbit {
    fn drop(&mut self) {
        self.close();
        // (A driver that has hung keeps no launcher from closing.)
        let since = Instant::now();
        while self.parting.iter().any(|thread| !thread.is_finished()) && since.elapsed() < PARTING {
            std::thread::sleep(Duration::from_millis(4));
        }
        if self.parting.iter().any(|thread| !thread.is_finished()) {
            self.latch.over();
        }
    }
}

/// Draws what is wished for until nobody can wish any more, the device its own and let go of with it.
fn work(wished: &Receiver<Wish>, tell: &Sender<Made>, open: Open, latch: &Latch) {
    let mut studio: Option<Box<dyn Draws>> = None;
    while let Ok(wish) = wished.recv() {
        let first = studio.is_none();
        if first {
            latch.begin();
        }
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| picture(&mut studio, &wish, open, first)))
            .unwrap_or_else(|_| Err("the graphics driver failed as it drew".into()));
        // (There, or refused, or failed: nothing went down with it.)
        if first {
            latch.done();
        }
        let last = made.is_err();
        let gone = tell.send(made).is_err();
        if let Some(ctx) = &wish.wake {
            ctx.request_repaint();
        }
        if last || gone {
            return;
        }
    }
}

/// `first`: of a device that is opened for it.
fn picture(studio: &mut Option<Box<dyn Draws>>, wish: &Wish, open: Open, first: bool) -> Made {
    if first {
        *studio = Some(open().map_err(|error| format!("{error:#}"))?);
    }
    let Some(studio) = studio else { return Err("no graphics device".into()) };
    let since = Instant::now();
    let drawn = studio.draw(&wish.shot, wish.size).map_err(|error| format!("{error:#}"))?;
    let took = if studio.no_card() { Took::NoCard } else if first { Took::First } else { Took::Moving(since.elapsed()) };
    Ok((ColorImage::from_rgba_premultiplied(drawn.size, &drawn.rgba), took))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that paints a picture in one colour: how far the sun has come.
    struct Paint;

    impl Draws for Paint {
        fn draw(&mut self, shot: &Shot, size: (u32, u32)) -> anyhow::Result<TablePicture> {
            anyhow::ensure!(shot.dive < 1.0, "lost on the way down");
            Ok(TablePicture { size: [size.0 as usize, size.1 as usize], rgba: [(shot.come * 200.0) as u8, 0, 0, 255].repeat((size.0 * size.1) as usize) })
        }
    }

    fn painter() -> anyhow::Result<Box<dyn Draws>> {
        Ok(Box::new(Paint))
    }

    fn shot(come: f32) -> Shot {
        Shot { come, aspect: 2.0, ..Default::default() }
    }

    /// Frames of a page that asks for `shot` until `done` with what shows.
    fn until(orbit: &mut Orbit, ctx: &Context, shot: Shot, done: impl Fn(&Orbit) -> bool) {
        let since = Instant::now();
        while !done(orbit) {
            assert!(since.elapsed() < Duration::from_secs(20), "nothing came");
            ctx.run_ui(egui::RawInput::default(), |ui| {
                orbit.show(ui.ctx(), shot, [8, 4], false);
            }).drop_without_applying_deltas();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The page has nothing at first, then the picture it asked for, and the next one in the same texture;
    /// asked for the same again nothing is drawn. Closed, the worker ends and lets go of its device, and a
    /// page that comes back has it all again.
    #[test]
    fn a_picture_at_a_time_and_let_go_of_at_the_end() {
        let ctx = Context::default();
        let mut orbit = Orbit::with(Some(painter), Latch::at(None));
        assert!(!orbit.refused() && orbit.idle());
        until(&mut orbit, &ctx, shot(0.5), |orbit| orbit.shown.is_some());
        assert!(orbit.idle());
        let texture = orbit.shown.as_ref().unwrap().texture.id();
        until(&mut orbit, &ctx, shot(0.8), |orbit| orbit.asked == Some((shot(0.8), [8, 4])) && !orbit.waiting);
        assert_eq!(orbit.shown.as_ref().unwrap().texture.id(), texture);
        until(&mut orbit, &ctx, shot(0.8), |orbit| orbit.idle());
        orbit.close();
        assert!(orbit.shown.is_none() && orbit.worker.is_none());
        let since = Instant::now();
        while orbit.parting.iter().any(|thread| !thread.is_finished()) {
            assert!(since.elapsed() < Duration::from_secs(20), "its worker goes on");
            std::thread::sleep(Duration::from_millis(1));
        }
        until(&mut orbit, &ctx, shot(0.5), |orbit| orbit.shown.is_some());
    }

    /// At rest the picture stays and the device goes, not before one under way is there. The same asked for
    /// again leaves it so; the next one opens it anew, and is shown in the same texture.
    #[test]
    fn at_rest_the_picture_stays_and_the_device_goes() {
        let ctx = Context::default();
        let mut orbit = Orbit::with(Some(painter), Latch::at(None));
        until(&mut orbit, &ctx, shot(0.5), |orbit| orbit.waiting);
        orbit.rest();
        assert!(orbit.worker.is_some() && !orbit.awake(), "a picture is under way");
        until(&mut orbit, &ctx, shot(0.5), |orbit| orbit.shown.is_some());
        assert!(orbit.awake());
        let shown = orbit.shown.as_ref().map(|shown| (shown.texture.id(), shown.since));
        for _ in 0..3 {
            orbit.rest();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                assert!(orbit.show(ui.ctx(), shot(0.5), [8, 4], false).is_some());
            }).drop_without_applying_deltas();
            assert!(orbit.worker.is_none() && orbit.idle() && !orbit.awake());
        }
        until(&mut orbit, &ctx, shot(0.8), Orbit::awake);
        assert_eq!(orbit.shown.as_ref().map(|shown| (shown.texture.id(), shown.since)), shown);
    }

    /// The last picture goes over the better part of a second, and no more is there to ask frames for.
    fn gives_way(orbit: &mut Orbit, ctx: &Context) {
        let mut before = 0.0;
        for frame in 0.. {
            assert!(frame < 120, "it stays");
            let mut shown = None;
            ctx.run_ui(egui::RawInput::default(), |ui| shown = orbit.show(ui.ctx(), shot(0.5), [8, 4], false)).drop_without_applying_deltas();
            let Some(shown) = shown else { break };
            let goes = shown.goes(ctx.input(|i| i.time));
            assert!(goes >= before && goes - before < 0.2, "{before} to {goes}");
            before = goes;
        }
        assert!(before > 0.8 && orbit.refused() && orbit.idle() && orbit.worker.is_none());
    }

    /// Too slow a card for it: the launcher's own pictures again, its last one giving way to them. Where the
    /// processor would draw it none is ever shown.
    #[test]
    fn a_card_too_slow_leaves_the_pictures() {
        struct Slow(bool);
        impl Draws for Slow {
            fn draw(&mut self, shot: &Shot, size: (u32, u32)) -> anyhow::Result<TablePicture> {
                if !self.0 { std::thread::sleep(Duration::from_millis(260)); }
                Paint.draw(shot, size)
            }

            fn no_card(&self) -> bool {
                self.0
            }
        }
        let ctx = Context::default();
        let mut orbit = Orbit::with(Some(|| Ok(Box::new(Slow(false)))), Latch::at(None));
        let mut come = 0.0;
        while !orbit.refused() {
            come += 0.01;
            assert!(come < 1.0, "it goes on");
            let asked = shot(come);
            until(&mut orbit, &ctx, asked, |orbit| orbit.refused() || orbit.asked == Some((asked, [8, 4])) && !orbit.waiting);
        }
        assert!(orbit.shown.is_some());
        gives_way(&mut orbit, &ctx);
        let mut orbit = Orbit::with(Some(|| Ok(Box::new(Slow(true)))), Latch::at(None));
        until(&mut orbit, &ctx, shot(0.5), |orbit| { assert!(orbit.shown.is_none()); orbit.refused() });
        assert!(orbit.shown.is_none() && orbit.worker.is_none());
    }

    /// A card that will have none of it, a driver that fails while it draws, and one the launcher went down
    /// with twice: no live world, and the page is told so once and for all.
    #[test]
    fn a_card_that_fails_leaves_the_pictures() {
        fn none() -> anyhow::Result<Box<dyn Draws>> {
            anyhow::bail!("no graphics card")
        }
        fn breaks() -> anyhow::Result<Box<dyn Draws>> {
            struct Breaks;
            impl Draws for Breaks {
                fn draw(&mut self, _: &Shot, _: (u32, u32)) -> anyhow::Result<TablePicture> {
                    panic!("the driver's own fault (a test's)")
                }
            }
            Ok(Box::new(Breaks))
        }
        let ctx = Context::default();
        for open in [none as Open, breaks] {
            let mut orbit = Orbit::with(Some(open), Latch::at(None));
            until(&mut orbit, &ctx, shot(0.5), Orbit::refused);
            assert!(orbit.idle() && orbit.shown.is_none());
        }
        // (Lost while it was shown: the last picture gives way to the page's own, and is gone.)
        let mut orbit = Orbit::with(Some(painter), Latch::at(None));
        until(&mut orbit, &ctx, shot(0.5), |orbit| orbit.shown.is_some());
        assert_eq!(orbit.shown.as_ref().unwrap().goes(1e6), 0.0);
        until(&mut orbit, &ctx, Shot { dive: 1.0, ..shot(1.0) }, Orbit::refused);
        gives_way(&mut orbit, &ctx);

        let folder = std::env::temp_dir().join(format!("ta_launcher_orbit_latch_{}", std::process::id()));
        let latch = || Latch::at(Some(folder.join("orbit.opening")));
        for open in [none as Open, breaks] {
            let mut orbit = Orbit::with(Some(open), latch());
            until(&mut orbit, &ctx, shot(0.5), Orbit::refused);
            assert_eq!(latch().ended(), 0, "nothing went down with it");
        }
        latch().begin();
        latch().begin();
        let mut orbit = Orbit::with(Some(painter), latch());
        until(&mut orbit, &ctx, shot(0.5), Orbit::refused);
        assert!(orbit.worker.is_none(), "not tried a third time");
        let _ = std::fs::remove_dir_all(folder);
    }
}
