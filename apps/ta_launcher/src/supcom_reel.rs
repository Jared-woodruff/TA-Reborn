//! What the Supreme Commander import has to show of the game before any of it is made (`pages/supcom_stage.rs`): the
//! factions' quantum gates and the menus' command centre, which are films of the game's; its units' portraits
//! (`ta_supcom::portrait`); its menu theme, to see and to hear. All of it is read from the player's own copy while the dialog is
//! open, and let go of with it: nothing of it is in TA Reborn, nor kept.
//!
//! A worker makes the pictures one after another, in the order they are first asked for, and hands each over once it is
//! there; a film plays on a worker of its own (`ta_ui::film`), one at a time. What the copy does not have, or does not
//! read, there is none of: the pages do without it.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, mpsc};

use egui::{Color32, ColorImage, TextureHandle, TextureOptions, Vec2, vec2};
use ta_supcom::files::Files;
use ta_supcom::install::Install;
use ta_supcom::portrait::{Sitter, Sitting};
use ta_ui::film::{self, Film};

/// A faction as it is shown: the light of its gate, what its units wear, and which of them come.
pub struct Force {
    /// Its side's name in TA Reborn (`factions::units::side`).
    pub side: &'static str,
    /// The film of its gate, under which the game loads a battle (`lua/factions.lua`).
    gate: &'static str,
    /// The gate's light, and the player's colour its units wear.
    pub light: Color32,
    paint: Color32,
    pub commander: &'static str,
    /// Some of its units that everyone who has played it knows, in the order they come.
    pub units: [Piece; 8],
}

/// A unit that comes: by its id, and from how high it is looked at (degrees; an aircraft from under it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub id: &'static str,
    pitch: f32,
    pub flies: bool,
}

const fn walks(id: &'static str) -> Piece {
    Piece { id, pitch: 3.0, flies: false }
}
const fn rolls(id: &'static str) -> Piece {
    Piece { id, pitch: 11.0, flies: false }
}
const fn flies(id: &'static str) -> Piece {
    Piece { id, pitch: -13.0, flies: true }
}

/// The four, in the game's order.
pub static FORCES: [Force; 4] = [
    Force {
        side: "UEF",
        gate: "movies/uef_load.sfd",
        light: Color32::from_rgb(92, 178, 255),
        paint: Color32::from_rgb(41, 92, 204),
        commander: "UEL0001",
        units: [rolls("UEL0201"), walks("UEL0303"), flies("UEA0305"), rolls("UEL0401"), walks("XEL0305"), rolls("UEL0202"), flies("UEA0303"), walks("UEL0106")],
    },
    Force {
        side: "CYBRAN",
        gate: "movies/cybran_load.sfd",
        light: Color32::from_rgb(255, 84, 46),
        paint: Color32::from_rgb(178, 20, 13),
        commander: "URL0001",
        units: [rolls("URL0107"), walks("URL0303"), rolls("URL0402"), rolls("URL0202"), flies("URA0401"), walks("XRL0305"), rolls("XRL0403"), walks("URL0106")],
    },
    Force {
        side: "AEON",
        gate: "movies/aeon_load.sfd",
        light: Color32::from_rgb(140, 255, 84),
        paint: Color32::from_rgb(31, 140, 51),
        commander: "UAL0001",
        units: [rolls("UAL0201"), walks("UAL0303"), walks("UAL0401"), rolls("UAL0202"), flies("UAA0310"), walks("UAL0106"), flies("UAA0303"), rolls("UAS0302")],
    },
    Force {
        side: "SERAPHIM",
        gate: "movies/seraphim_load.sfd",
        light: Color32::from_rgb(255, 214, 122),
        paint: Color32::from_rgb(219, 168, 36),
        commander: "XSL0001",
        units: [rolls("XSL0201"), walks("XSL0202"), walks("XSL0401"), rolls("XSL0303"), flies("XSA0402"), walks("XSL0307"), flies("XSA0303"), walks("XSL0101")],
    },
];

/// The faction of the side `side`.
pub fn force(side: &str) -> Option<&'static Force> {
    FORCES.iter().find(|force| force.side == side)
}

/// The faction the unit `id` of the game is of, by its second letter.
pub fn force_of_unit(id: &str) -> Option<&'static Force> {
    let letter = id.as_bytes().get(1)?.to_ascii_uppercase();
    FORCES.iter().zip(*b"ERAS").find(|(_, its)| *its == letter).map(|(force, _)| force)
}

/// A film of the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reel {
    /// A faction's gate, by its place among [`FORCES`].
    Gate(usize),
    /// The command centre the game's own main menu has behind it.
    Menus,
    /// The hall its other menus have.
    Hall,
}

impl Reel {
    fn file(self) -> &'static str {
        match self {
            Reel::Gate(at) => FORCES[at].gate,
            Reel::Menus => ta_supcom::menus::FILM.0,
            Reel::Hall => ta_supcom::menus::HALL.0,
        }
    }

    /// Where in it its picture is that stands for it (seconds): a gate's light has opened by then.
    fn told_by(self) -> f64 {
        match self {
            Reel::Gate(_) => 1.5,
            _ => 0.0,
        }
    }
}

/// Which way a unit is turned, for the side of the stage it stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turned {
    Left,
    Right,
}

/// A picture the worker makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Want {
    Still(Reel),
    Unit(&'static str, Turned),
    Theme,
}

enum Made {
    Still(Option<ColorImage>),
    Unit(Option<(ColorImage, [f32; 2], f32)>),
    Theme(Option<Theme>),
}

/// The game's menu theme.
pub struct Theme {
    /// Its loudness from its beginning to its end, in [`BARS`] stretches: 0 to 1000.
    pub levels: Vec<u16>,
    pub seconds: f64,
    /// Its sound, until it is taken to be heard.
    pub sound: Option<ta_audio::SoundData>,
}

/// How many stretches the menu theme's loudness is told in.
const BARS: usize = 168;

/// A unit's portrait, to be drawn.
#[derive(Clone)]
pub struct Standing {
    pub texture: TextureHandle,
    /// Where its middle stands on the ground, in shares of its width and height, and how many of its texels one of the
    /// game's cells takes.
    pub foot: Vec2,
    pub cell: f32,
}

/// One made, or to be made: none of it where it does not read.
struct Held<T> {
    /// How high it was asked for (a portrait's texels).
    asked: usize,
    there: Option<T>,
}

type Copy = Arc<OnceLock<Option<Files>>>;

/// The pictures and films held, of the copy they are of.
#[derive(Default)]
pub struct Reels {
    copy: Option<(Install, Copy)>,
    to: Option<mpsc::Sender<(Want, usize)>>,
    from: Option<mpsc::Receiver<(Want, usize, Made)>>,
    stills: BTreeMap<Reel, Held<TextureHandle>>,
    units: BTreeMap<(&'static str, Turned), Held<Standing>>,
    theme: Option<Option<Theme>>,
    /// Asked for and not there yet.
    under_way: usize,
    playing: Option<(Reel, Film)>,
    /// The film played before it, as it was when it ended.
    before: Option<(Reel, TextureHandle)>,
}

impl Reels {
    /// What they are of: the copy at `install`. Another, or none, and those held are let go of.
    pub fn follow(&mut self, install: Option<&Install>) {
        if self.copy.as_ref().map(|(copy, _)| copy) != install {
            *self = Reels { copy: install.map(|install| (install.clone(), Copy::default())), ..Default::default() };
        }
    }

    /// All of it let go of (the dialog closed).
    pub fn let_go(&mut self) {
        *self = Reels::default();
    }

    /// Whether there is a copy to show anything of.
    pub fn any(&self) -> bool {
        self.copy.is_some()
    }

    /// Whether everything asked for so far is there, or is not to be had (a capture waits for it).
    pub fn ready(&self) -> bool {
        self.under_way == 0 && self.playing.as_ref().is_none_or(|(_, film)| film.ready() || film.broken())
    }

    /// Takes in what the worker made.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(from) = &self.from else { return };
        let mut ended = false;
        loop {
            let (want, asked, made) = match from.try_recv() {
                Ok(made) => made,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    ended = true;
                    break;
                }
            };
            self.under_way = self.under_way.saturating_sub(1);
            // (Shown at every size, units far off a tenth of their own.)
            let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            match (want, made) {
                (Want::Still(reel), Made::Still(image)) => {
                    let there = image.map(|image| ctx.load_texture(reel.file(), image, options));
                    self.stills.insert(reel, Held { asked, there });
                }
                (Want::Unit(id, turned), Made::Unit(portrait)) => {
                    let there = portrait.map(|(image, foot, cell)| Standing { texture: ctx.load_texture(id, image, options), foot: vec2(foot[0], foot[1]), cell });
                    // (A larger one that did not come leaves the one there was.)
                    let held = self.units.entry((id, turned)).or_insert(Held { asked, there: None });
                    held.there = there.or(held.there.take());
                }
                (_, Made::Theme(theme)) => self.theme = Some(theme),
                _ => {}
            }
        }
        if ended {
            // (Its worker gone: what it did not make there is none of.)
            (self.to, self.from, self.under_way) = (None, None, 0);
        }
    }

    /// Asks the worker for `want`, begun with the first.
    fn ask(&mut self, ctx: &egui::Context, want: Want, asked: usize) {
        let Some((install, copy)) = &self.copy else { return };
        if self.to.is_none() {
            let ((to, wants), (send, from)) = (mpsc::channel::<(Want, usize)>(), mpsc::channel());
            let (install, copy, ctx) = (install.clone(), copy.clone(), ctx.clone());
            let begun = std::thread::Builder::new().name("supcom pictures".into()).spawn(move || {
                // (Until nobody wants any more: the dialog closed, or another copy chosen.)
                while let Ok((want, asked)) = wants.recv() {
                    if send.send((want, asked, make(&install, &copy, want, asked))).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            if let Err(e) = begun {
                log::warn!("Supreme Commander's pictures: {e}");
                return;
            }
            (self.to, self.from) = (Some(to), Some(from));
        }
        if self.to.as_ref().is_some_and(|to| to.send((want, asked)).is_ok()) {
            self.under_way += 1;
        }
    }

    /// The picture that stands for the film `reel`.
    pub fn still(&mut self, ctx: &egui::Context, reel: Reel) -> Option<TextureHandle> {
        if !self.stills.contains_key(&reel) {
            self.stills.insert(reel, Held { asked: 0, there: None });
            self.ask(ctx, Want::Still(reel), 0);
        }
        self.stills.get(&reel)?.there.clone()
    }

    /// The portrait of the unit `id`, `turned` so, some `tall` texels high (one held that is a little smaller will do;
    /// while a larger one is made, the one there is).
    pub fn unit(&mut self, ctx: &egui::Context, id: &'static str, turned: Turned, tall: f32) -> Option<Standing> {
        let tall = (tall.clamp(96.0, 1080.0) / 48.0).ceil() as usize * 48;
        let held = self.units.entry((id, turned)).or_insert(Held { asked: 0, there: None });
        if held.asked * 5 < tall * 4 {
            held.asked = tall;
            self.ask(ctx, Want::Unit(id, turned), tall);
        }
        self.units.get(&(id, turned))?.there.clone()
    }

    /// The game's menu theme.
    pub fn theme(&mut self, ctx: &egui::Context) -> Option<&mut Theme> {
        if self.theme.is_none() {
            self.theme = Some(None);
            self.ask(ctx, Want::Theme, 0);
        }
        self.theme.as_mut()?.as_mut()
    }

    /// The film `reel` as it plays (the one played before it ends), or, `still`, the picture that stands for it; that too
    /// until the film's own first is there.
    pub fn film(&mut self, ctx: &egui::Context, reel: Reel, still: bool) -> Option<TextureHandle> {
        if still || self.copy.is_none() {
            self.rest();
            return self.left(ctx, reel);
        }
        if self.playing.as_ref().is_none_or(|(playing, _)| *playing != reel) {
            let (install, copy) = self.copy.clone()?;
            let read = move || {
                let files = opened(&install, &copy).ok_or_else(|| "the game's archives do not read".to_string())?;
                files.read(reel.file()).map_err(|e| e.to_string())?.ok_or_else(|| "not in this copy of the game".to_string())
            };
            let before = self.playing.replace((reel, Film::new(reel.file(), read)));
            self.before = before.and_then(|(reel, film)| Some((reel, film.picture()?.clone())));
        }
        let now = ctx.input(|i| i.time);
        let shown = self.playing.as_mut().and_then(|(_, film)| film.at(ctx, now, false).cloned());
        shown.or_else(|| self.still(ctx, reel))
    }

    /// The film `reel` as it was left, played last or before that; else the picture that stands for it.
    pub fn left(&mut self, ctx: &egui::Context, reel: Reel) -> Option<TextureHandle> {
        let playing = self.playing.as_ref().filter(|(playing, _)| *playing == reel).and_then(|(_, film)| film.picture().cloned());
        let before = || self.before.as_ref().filter(|(before, _)| *before == reel).map(|(_, picture)| picture.clone());
        playing.or_else(before).or_else(|| self.still(ctx, reel))
    }

    /// No film is looked at: it stands still.
    pub fn rest(&mut self) {
        if let Some((_, film)) = &mut self.playing {
            film.rest();
        }
    }
}

/// The copy's files, opened by whichever worker needs them first.
fn opened<'a>(install: &Install, copy: &'a Copy) -> Option<&'a Files> {
    copy.get_or_init(|| Files::own(install).map_err(|e| log::warn!("{}: {e}", install.root.display())).ok()).as_ref()
}

fn make(install: &Install, copy: &Copy, want: Want, asked: usize) -> Made {
    let files = opened(install, copy);
    match want {
        Want::Still(reel) => Made::Still(files.and_then(|files| {
            let film = files.read(reel.file()).ok()??;
            film::picture_at(&film, reel.told_by())
        })),
        Want::Unit(id, turned) => Made::Unit(files.and_then(|files| {
            let force = force_of_unit(id)?;
            let pitch = force.units.iter().find(|piece| piece.id == id).map_or(4.0, |piece| piece.pitch);
            let colour = |c: Color32| [c.r(), c.g(), c.b()].map(|c| f32::from(c) / 255.0);
            let sitting = Sitting {
                height: asked,
                widest: 1.7,
                yaw: match turned { Turned::Left => 28.0, Turned::Right => -28.0 },
                pitch,
                light: colour(force.light),
                player: colour(force.paint),
            };
            let portrait = Sitter::read(files, id).map_err(|e| log::warn!("{id}: {e}")).ok()??.sit(&sitting)?;
            let pixels = portrait.pixels.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
            Some((ColorImage::new([portrait.width, portrait.height], pixels), portrait.foot, portrait.cell))
        })),
        Want::Theme => Made::Theme(ta_vfs::install::find_dir_ci(&install.root, "sounds").and_then(|sounds| {
            let theme = ta_supcom::soundtrack::menu_theme(&sounds).map_err(|e| log::warn!("{}: {e}", sounds.display())).ok()??;
            Some(Theme::of(&theme))
        })),
    }
}

impl Theme {
    /// The theme as its bank has it, to see and to hear.
    fn of(theme: &ta_supcom::soundtrack::Sound) -> Theme {
        let samples: Vec<f32> = match theme.bits {
            16 => theme.pcm.as_chunks::<2>().0.iter().map(|&s| f32::from(i16::from_le_bytes(s)) / 32_768.0).collect(),
            _ => theme.pcm.iter().map(|&s| (f32::from(s) - 128.0) / 128.0).collect(),
        };
        Theme {
            levels: ta_supcom::banner::loudness_through(&theme.pcm, theme.bits, BARS),
            seconds: samples.len() as f64 / f64::from(theme.rate.max(1)) / f64::from(theme.channels.max(1)),
            sound: ta_audio::SoundData::new(theme.rate, theme.channels, samples).ok(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use egui::Context;
    use ta_supcom::install::Store;
    use ta_supcom::soundtrack::Sound;
    use ta_supcom::unit::Faction;

    /// A small film of our own (`ta_video`'s): twenty pictures of 48 by 32 dots.
    const DISC: &[u8] = include_bytes!("../../../crates/ta_video/tests/data/disc.m1v");

    /// Two seconds of a menu theme, as the worker makes it of a bank's.
    pub(crate) fn theme() -> Theme {
        Theme::of(&Sound { pcm: (0..22_050i32).flat_map(|s| ((s % 2 * 2 - 1) * (s / 2)).to_le_bytes()[..2].to_vec()).collect(), bits: 16, channels: 1, rate: 11_025 })
    }

    impl Reels {
        /// The menu theme, as if it had been read from the copy.
        pub(crate) fn pretend_theme(&mut self, theme: Theme) {
            self.theme = Some(Some(theme));
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta-supcom-reel-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A copy of the game, made up: a film of the UEF's gate, one of the menus' that does not read, a unit that does not
    /// either; no sounds.
    fn copy(root: &Path) -> Install {
        for dir in ["gamedata", "movies"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("gamedata/units.scd"), ta_vfs::test_archive::zip(&[("units/UEL0001/UEL0001_unit.bp", b"UnitBlueprint {")])).unwrap();
        std::fs::write(root.join("movies/UEF_load.sfd"), DISC).unwrap();
        std::fs::write(root.join("movies/main_menu.sfd"), b"no film").unwrap();
        Install { root: root.to_path_buf(), store: Store::Gog }
    }

    /// Until everything asked for is there, or is not to be had.
    fn until_ready(ctx: &Context, reels: &mut Reels, mut ask: impl FnMut(&mut Reels)) {
        let began = Instant::now();
        loop {
            ask(reels);
            reels.poll(ctx);
            if reels.ready() {
                return;
            }
            assert!(began.elapsed() < Duration::from_secs(30), "{} still under way", reels.under_way);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The four are the game's own playable factions, in their order, by the sides they are in TA Reborn; every unit that
    /// comes through a gate is of the faction whose gate it is, and comes once.
    #[test]
    fn every_unit_comes_through_its_own_factions_gate() {
        assert_eq!(FORCES.each_ref().map(|force| force.side), std::array::from_fn(|i| ta_supcom::factions::units::side(&Faction::PLAYABLE[i])));
        for force in &FORCES {
            assert!(std::ptr::eq(super::force(force.side).unwrap(), force));
            let ids: std::collections::BTreeSet<&str> = force.units.iter().map(|piece| piece.id).chain([force.commander]).collect();
            assert_eq!(ids.len(), force.units.len() + 1, "{}: each once", force.side);
            for id in ids {
                assert!(std::ptr::eq(force_of_unit(id).unwrap(), force), "{id} is no unit of the {}", force.side);
                assert!(std::ptr::eq(force_of_unit(&id.to_lowercase()).unwrap(), force));
            }
        }
        assert!(super::force("ARM").is_none() && ["", "U", "OPE2001"].into_iter().all(|id| force_of_unit(id).is_none()));
    }

    /// What the copy has is shown; what it does not have, or does not read, there is none of, and nothing waits for it.
    #[test]
    fn what_the_copy_does_not_have_there_is_none_of() {
        let (dir, ctx) = (folder("copy"), Context::default());
        let install = copy(&dir);
        let mut reels = Reels::default();
        assert!(reels.still(&ctx, Reel::Gate(0)).is_none() && !reels.any(), "no copy: nothing");
        reels.follow(Some(&install));
        assert!(reels.any() && reels.still(&ctx, Reel::Gate(0)).is_none() && !reels.ready(), "asked for");
        until_ready(&ctx, &mut reels, |reels| {
            reels.still(&ctx, Reel::Gate(0));
            reels.still(&ctx, Reel::Gate(1));
            reels.still(&ctx, Reel::Menus);
            reels.unit(&ctx, "UEL0001", Turned::Left, 200.0);
            reels.unit(&ctx, "UEL0201", Turned::Left, 200.0);
            reels.theme(&ctx);
        });
        let gate = reels.still(&ctx, Reel::Gate(0)).expect("the UEF's gate");
        assert_eq!(gate.size(), [48, 32]);
        assert!(reels.still(&ctx, Reel::Gate(1)).is_none(), "not in this copy");
        assert!(reels.still(&ctx, Reel::Menus).is_none(), "it does not read");
        assert!(["UEL0001", "UEL0201"].into_iter().all(|id| reels.unit(&ctx, id, Turned::Left, 200.0).is_none()));
        assert!(reels.theme(&ctx).is_none() && reels.ready(), "asked for once each");
        // Another copy: nothing of the first one's is kept; the same again is no other.
        reels.follow(Some(&install));
        assert!(reels.still(&ctx, Reel::Gate(0)).is_some());
        reels.follow(Some(&Install { root: dir.join("elsewhere"), store: Store::Steam }));
        assert!(reels.still(&ctx, Reel::Gate(0)).is_none() && !reels.ready());
        until_ready(&ctx, &mut reels, |_| {});
        assert!(reels.still(&ctx, Reel::Gate(0)).is_none(), "no game there");
        reels.follow(None);
        assert!(!reels.any() && reels.ready());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// One film plays at a time, from its first picture; the one before it stays as it was left; standing still, a film is
    /// the picture that stands for it.
    #[test]
    fn one_film_plays_and_the_one_before_it_stands() {
        let (dir, ctx) = (folder("film"), Context::default());
        let install = copy(&dir);
        std::fs::write(dir.join("movies/cybran_load.sfd"), DISC).unwrap();
        let mut reels = Reels::default();
        reels.follow(Some(&install));
        // (Still: no film is opened for it.)
        until_ready(&ctx, &mut reels, |reels| { reels.film(&ctx, Reel::Gate(0), true); });
        let still = reels.film(&ctx, Reel::Gate(0), true).expect("the picture that stands for it");
        assert!(reels.playing.is_none());
        until_ready(&ctx, &mut reels, |reels| { reels.film(&ctx, Reel::Gate(0), false); });
        let first = reels.film(&ctx, Reel::Gate(0), false).expect("its film");
        assert!(first.id() != still.id() && first.size() == [48, 32]);
        // The Cybran's: the UEF's stays as it was, and so it is once that plays no more.
        until_ready(&ctx, &mut reels, |reels| { reels.film(&ctx, Reel::Gate(1), false); });
        assert!(reels.film(&ctx, Reel::Gate(1), false).is_some());
        assert_eq!(reels.left(&ctx, Reel::Gate(0)).map(|picture| picture.id()), Some(first.id()), "as it was left");
        // One the copy does not have: none, and the one before it is there yet.
        until_ready(&ctx, &mut reels, |reels| { reels.film(&ctx, Reel::Gate(2), false); });
        assert!(reels.film(&ctx, Reel::Gate(2), false).is_none() && reels.left(&ctx, Reel::Gate(1)).is_some());
        reels.let_go();
        assert!(!reels.any() && reels.left(&ctx, Reel::Gate(1)).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A portrait held will do for one a little larger; for one much larger a new one is asked for, once, and the one held
    /// shown until it comes, or for good where it does not.
    #[test]
    fn a_larger_portrait_takes_the_smaller_ones_place_once_it_is_there() {
        let ctx = Context::default();
        let ((to, wants), (send, from)) = (mpsc::channel(), mpsc::channel());
        let install = Install { root: PathBuf::from("C:/Game"), store: Store::Gog };
        let mut reels = Reels { copy: Some((install, Copy::default())), to: Some(to), from: Some(from), ..Default::default() };
        let (id, left) = ("UEL0001", Turned::Left);
        let want = Want::Unit(id, left);
        let portrait = |side: usize| Made::Unit(Some((ColorImage::filled([side, side], Color32::WHITE), [0.5, 0.9], 12.0)));
        assert!(reels.unit(&ctx, id, left, 200.0).is_none() && reels.unit(&ctx, id, left, 236.0).is_none());
        assert_eq!(wants.try_iter().collect::<Vec<_>>(), [(want, 240)], "asked for once");
        send.send((want, 240, portrait(240))).unwrap();
        reels.poll(&ctx);
        let held = reels.unit(&ctx, id, left, 288.0).expect("the one held");
        assert_eq!((held.texture.size(), held.foot, held.cell), ([240, 240], vec2(0.5, 0.9), 12.0));
        assert!(wants.try_recv().is_err(), "it will do");
        assert_eq!(reels.unit(&ctx, id, left, 400.0).unwrap().texture.size(), [240, 240], "until the larger one comes");
        assert_eq!(wants.try_iter().collect::<Vec<_>>(), [(want, 432)]);
        send.send((want, 432, portrait(432))).unwrap();
        reels.poll(&ctx);
        assert_eq!(reels.unit(&ctx, id, left, 400.0).unwrap().texture.size(), [432, 432]);
        // The largest there is, whatever is asked for; it does not come: the one held stays.
        reels.unit(&ctx, id, left, 9_000.0);
        assert_eq!(wants.try_iter().collect::<Vec<_>>(), [(want, 1104)]);
        send.send((want, 1104, Made::Unit(None))).unwrap();
        reels.poll(&ctx);
        assert!(reels.ready() && reels.unit(&ctx, id, left, 9_000.0).unwrap().texture.size() == [432, 432]);
        // Turned the other way it is another.
        assert!(reels.unit(&ctx, id, Turned::Right, 200.0).is_none() && !reels.ready());
        // The worker gone: nothing waits for it any more, and the next asked for has a new one.
        drop(send);
        reels.poll(&ctx);
        assert!(reels.ready() && reels.to.is_none());
    }

    /// The menu theme's samples and how long it lasts, whether its bank has eight bits a sample or sixteen, and one channel
    /// or two.
    #[test]
    fn the_menu_theme_is_as_long_and_as_loud_as_its_bank_has_it() {
        let pcm: Vec<u8> = [16_384i16, -32_768, 0, 8_192].iter().flat_map(|s| s.to_le_bytes()).collect();
        let theme = Theme::of(&Sound { pcm, bits: 16, channels: 2, rate: 1_000 });
        assert_eq!((theme.seconds, theme.levels.len()), (0.002, BARS));
        assert_eq!(theme.sound.unwrap().samples(), [0.5, -1.0, 0.0, 0.25]);
        let theme = Theme::of(&Sound { pcm: vec![192, 0, 128, 160], bits: 8, channels: 1, rate: 1_000 });
        assert_eq!((theme.seconds, theme.sound.unwrap().samples()), (0.004, [0.5, -1.0, 0.0, 0.25].as_slice()));
        // (Louder and louder to its end.)
        let theme = tests::theme();
        assert!((theme.seconds - 2.0).abs() < 1e-9 && theme.levels.is_sorted() && theme.levels[BARS - 1] == 1000);
    }
}
