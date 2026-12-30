//! A film that plays in the interface: MPEG-1 video (`ta_video::mpeg1`), decoded a few pictures ahead on a worker of its
//! own and shown at its own pace, over and over. The game's menus have a theme's behind them (docs/SUPCOM_MENUS.md), and
//! the launcher shows Supreme Commander's as it imports it, from the player's own copy. It stands still while it is not
//! looked at, and nothing is decoded meanwhile. One context can hand it on to another without a cut ([`Film::carried`]).

use std::sync::{Arc, mpsc};
use std::time::Duration;

use egui::{ColorImage, Color32, TextureHandle, TextureOptions};
use ta_video::mpeg1::{Decoder, Frame, video};

/// How many pictures the worker is ahead of the one shown.
const AHEAD: usize = 4;
/// The largest film shown, dots.
const MOST: usize = 1920 * 1088;

/// A picture decoded, and how long it is shown (seconds).
struct Made {
    image: ColorImage,
    seconds: f64,
}

pub struct Film {
    /// None: there is no more to come: the film does not read, or it goes on elsewhere.
    made: Option<mpsc::Receiver<Made>>,
    /// The picture shown, and what the context it is shown in knows it by.
    shown: Option<Arc<ColorImage>>,
    texture: Option<TextureHandle>,
    /// How much longer the picture shown stays (seconds).
    left: f64,
    /// When it was last looked at (the interface's clock); none while it rests.
    last: Option<f64>,
}

impl Film {
    /// The film `name` from its beginning, its file read by `read` on the worker (an error's words: why it does not).
    pub fn new(name: &str, read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> Film {
        let (send, made) = mpsc::sync_channel(AHEAD);
        let name = name.to_string();
        let started = std::thread::Builder::new().name("film".into()).spawn(move || {
            match read() {
                Ok(file) => play(&file, &name, &send),
                Err(e) => log::warn!("the film {name}: {e}"),
            }
        });
        Film { made: started.is_ok().then_some(made), shown: None, texture: None, left: 0.0, last: None }
    }

    /// It goes on in another context, from the picture shown: this one keeps that, and has no more to come.
    pub fn carried(&mut self) -> Film {
        Film { made: self.made.take(), shown: self.shown.clone(), texture: None, left: self.left, last: None }
    }

    /// Its first picture alone, standing still, as with reduced motion or reduced flashes.
    pub fn still(&mut self, ctx: &egui::Context, wait: bool) -> Option<&TextureHandle> {
        self.last = None;
        if self.shown.is_none() || self.texture.is_none() {
            self.at(ctx, 0.0, wait);
            // (It goes on from there whenever it does.)
            self.last = None;
        }
        self.texture.as_ref()
    }

    /// The picture for `now` (the interface's clock), its film going on since the last call; none before its first.
    /// `wait`: for the picture due however long it takes, as a capture does, whose clock is its own.
    pub fn at(&mut self, ctx: &egui::Context, now: f64, wait: bool) -> Option<&TextureHandle> {
        self.left -= self.last.replace(now).map_or(0.0, |last| (now - last).clamp(0.0, 0.5));
        let mut newest = None;
        while self.left <= 0.0 && let Some(from) = &self.made {
            let next = if wait { from.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { from.try_recv() };
            match next {
                Ok(made) => {
                    self.left += made.seconds;
                    newest = Some(Arc::new(made.image));
                }
                Err(mpsc::TryRecvError::Disconnected) => self.made = None,
                // (Not made yet: the one shown stays, and the film goes on from there.)
                Err(mpsc::TryRecvError::Empty) => {
                    self.left = 0.0;
                    break;
                }
            }
        }
        // (Carried here, the picture it came with until the next is due.)
        if let Some(image) = newest.or_else(|| self.shown.clone().filter(|_| self.texture.is_none())) {
            match &mut self.texture {
                Some(texture) if texture.size() == image.size => texture.set_partial([0, 0], image.clone(), TextureOptions::LINEAR),
                held => *held = Some(ctx.load_texture("film", image.clone(), TextureOptions::LINEAR)),
            }
            self.shown = Some(image);
        }
        if self.made.is_some() {
            ctx.request_repaint_after(Duration::from_secs_f64(self.left.clamp(0.004, 0.1)));
        }
        self.texture.as_ref()
    }

    /// Whether there is a picture of it to show.
    pub fn ready(&self) -> bool { self.shown.is_some() }

    /// Whether more of it is to come here: it reads, and it has not gone on elsewhere ([`Film::carried`]).
    pub fn goes_on(&self) -> bool { self.made.is_some() }

    /// What the context it is shown in knows that by.
    pub fn picture(&self) -> Option<&TextureHandle> { self.texture.as_ref() }

    /// There is nothing of it and nothing to come: it does not read.
    pub fn broken(&self) -> bool { self.made.is_none() && self.shown.is_none() }

    /// It is not looked at: it stands still until it is again.
    pub fn rest(&mut self) { self.last = None; }
}

/// Whether the file `path` is a film, by its name.
pub fn is_film(path: &str) -> bool { path.ends_with(".m1v") }

/// The first picture of the film `file`, decoded at once.
pub fn first_picture(file: &[u8]) -> Option<ColorImage> { picture_at(file, 0.0) }

/// The picture `seconds` into the film `file` (its first, where it is not that long), decoded at once.
pub fn picture_at(file: &[u8], seconds: f64) -> Option<ColorImage> {
    let film = video(file)?;
    let mut film = opened(&film)?;
    let (size, rate) = ([film.header().width, film.header().height], film.header().rate);
    for _ in 0..(seconds.max(0.0) * rate) as usize {
        if film.next().is_none() {
            film.rewind();
            break;
        }
    }
    film.next().map(|frame| painted(frame, size))
}

fn opened(video: &[u8]) -> Option<Decoder<&[u8]>> {
    Decoder::new(video).filter(|film| film.header().width * film.header().height <= MOST)
}

fn painted(frame: &Frame, size: [usize; 2]) -> ColorImage {
    let mut image = ColorImage::filled(size, Color32::BLACK);
    frame.paint(&mut image.pixels, |[r, g, b]| Color32::from_rgb(r, g, b));
    image
}

/// The pictures of the film `file`, one after another and over again from the first, to `send`, for as long as it takes them.
fn play(file: &[u8], name: &str, send: &mpsc::SyncSender<Made>) {
    let film = video(file);
    let Some(mut film) = film.as_deref().and_then(opened) else { return log::warn!("the film {name}: no MPEG-1 video that reads") };
    let header = film.header();
    let (size, seconds) = ([header.width, header.height], 1.0 / header.rate);
    let mut shown = 0;
    loop {
        let Some(frame) = film.next() else {
            if shown == 0 { return log::warn!("the film {name}: no picture in it") }
            shown = 0;
            film.rewind();
            continue;
        };
        shown += 1;
        if send.send(Made { image: painted(frame, size), seconds }).is_err() { return }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;

    /// `ta_video`'s small film of our own: a light disc going round over a slope of darker colours, 20 pictures of 48 by 32
    /// dots, 25 a second.
    const DISC: &[u8] = include_bytes!("../../ta_video/tests/data/disc.m1v");
    const PICTURES: usize = 20;

    fn disc() -> Film { Film::new("disc", || Ok(DISC.to_vec())) }

    /// Which of the film's pictures `image` is: by where the middle of its disc is on the way round.
    fn which(image: &ColorImage) -> usize {
        let light = |i: &usize| { let c = image.pixels[*i]; c.r() as u32 + c.g() as u32 + c.b() as u32 > 520 };
        let disc: Vec<usize> = (0..image.pixels.len()).filter(light).collect();
        let middle = |of: fn(usize, usize) -> usize| disc.iter().map(|&i| of(i, image.size[0]) as f32).sum::<f32>() / disc.len() as f32;
        let turn = ((middle(|i, w| i / w) - 16.0) / 7.0).atan2((middle(|i, w| i % w) - 24.0) / 12.0);
        (turn.rem_euclid(std::f32::consts::TAU) * PICTURES as f32 / std::f32::consts::TAU).round() as usize % PICTURES
    }

    /// The picture shown of `film` at `now`, waited for, as a capture does.
    fn at(ctx: &Context, film: &mut Film, now: f64) -> usize {
        assert!(film.at(ctx, now, true).is_some());
        which(film.shown.as_ref().unwrap())
    }

    /// Its pictures come at its own pace, whatever the interface's, and over again from the first after the last. What is
    /// due while nobody looks for a while is not made up for.
    #[test]
    fn a_film_goes_at_its_own_pace_and_over_again() {
        let ctx = Context::default();
        let mut film = disc();
        assert_eq!(at(&ctx, &mut film, 10.0), 0, "from its first, whenever that is");
        // (Sixty a second: each stays for two frames or three.)
        let shown: Vec<usize> = (1..=60).map(|frame| at(&ctx, &mut film, 10.0 + frame as f64 / 60.0)).collect();
        assert!(shown.windows(2).all(|w| w[1] == w[0] || w[1] == (w[0] + 1) % PICTURES), "one after another: {shown:?}");
        assert!([4, 5].contains(&shown[59]), "25 of them in a second, five into its second round: {shown:?}");
        // (Ten a second: those between are left out, not shown late.)
        let from = shown[59];
        let shown: Vec<usize> = (1..=10).map(|frame| at(&ctx, &mut film, 11.0 + frame as f64 / 10.0)).collect();
        assert_eq!((from + 25) % PICTURES, shown[9], "{shown:?}");
        // (Not looked at for a while: on from where it was, half a second further, however long that was.)
        let mut last = shown[9];
        for now in [72.0, 95.3, 1000.0] {
            let after = at(&ctx, &mut film, now);
            assert!([12, 13].contains(&((after + PICTURES - last) % PICTURES)), "{last} to {after}");
            last = after;
        }
    }

    /// Resting, or alone with its first picture, it does not move; looked at again it goes on from there.
    #[test]
    fn a_film_at_rest_stands_still() {
        let ctx = Context::default();
        let mut film = disc();
        assert!(film.still(&ctx, true).is_some() && film.ready() && !film.broken());
        for _ in 0..5 {
            film.still(&ctx, true);
        }
        assert_eq!(which(film.shown.as_ref().unwrap()), 0, "its first picture alone");
        assert_eq!(at(&ctx, &mut film, 5.0), 0);
        let there = at(&ctx, &mut film, 5.21);
        assert_eq!(there, 5);
        film.rest();
        assert_eq!(at(&ctx, &mut film, 500.0), there, "it did not go on while it rested");
        assert_eq!(at(&ctx, &mut film, 500.05), there + 1);
        // (It stood still for one frame only: from its first picture then, as well.)
        let mut film = disc();
        film.still(&ctx, true);
        assert_eq!(at(&ctx, &mut film, 5.0), 0, "it does not jump on");
    }

    /// Handed to another context it goes on there from the picture shown, which the first keeps.
    #[test]
    fn a_film_goes_on_in_another_context() {
        let (first, second) = (Context::default(), Context::default());
        let mut film = disc();
        at(&first, &mut film, 0.0);
        let there = at(&first, &mut film, 0.29);
        let mut on = film.carried();
        assert!(film.ready() && film.picture().is_some() && !film.broken());
        assert!(on.ready() && on.picture().is_none(), "no picture of the first context's");
        assert_eq!(at(&second, &mut on, 900.0), there);
        assert_eq!(at(&second, &mut on, 900.2), there + 5);
        assert_eq!(at(&first, &mut film, 5.0), there, "the first stays at it");
        let id = |film: &Film| film.picture().unwrap().id();
        let (before, texture) = (id(&on), id(&on));
        at(&second, &mut on, 900.4);
        assert_eq!((before, texture), (id(&on), id(&on)), "painted into the picture there is");
    }

    /// What does not read is broken and shows nothing; it is asked for once.
    #[test]
    fn a_film_that_does_not_read_is_broken() {
        let ctx = Context::default();
        for read in [|| Err("not there".to_string()), || Ok(b"no film at all".to_vec()), || Ok(DISC[..12].to_vec())] {
            let mut film = Film::new("broken", read);
            assert!(film.at(&ctx, 0.0, true).is_none() && film.broken() && !film.ready());
            assert!(film.at(&ctx, 1.0, true).is_none() && film.still(&ctx, true).is_none());
        }
    }

    /// A picture of a film on its own: the one so far into it, or its first where it is not that long.
    #[test]
    fn a_picture_of_a_film_by_its_time() {
        assert_eq!([0.0, 0.2, 0.76].map(|seconds| which(&picture_at(DISC, seconds).unwrap())), [0, 5, 19]);
        assert_eq!(which(&picture_at(DISC, 60.0).unwrap()), 0);
        assert_eq!(which(&picture_at(DISC, -3.0).unwrap()), 0);
        assert_eq!(first_picture(DISC).unwrap().size, [48, 32]);
        assert!(first_picture(b"no film at all").is_none());
        assert!(is_film("menus/supcom/film.m1v") && !is_film("menus/supcom/pictures/space_1.dds"));
    }
}
