//! Mods' faces: the picture a mod has in the library where it brings none of its own. An army, drawn as the
//! game draws it: the heaviest of its own units with one of the other side's, lighter ones before them and an
//! aircraft over them, cut out so that the page can have them stand in the light of a hangar
//! (`pages/bay.rs`). A mod that changes the game's own units has some of those stand for it, one that brings
//! computer players the two Commanders; one of maps shows its land.
//!
//! A page asks every frame for the faces it shows ([`Faces::stands`]) and hands its wishes over at the end
//! ([`Faces::hand_over`]). A worker makes them one at a time, always the first still wanted, on a graphics
//! device of its own that it lets go of once there is nothing to draw ([`IDLE`]) or a game starts
//! ([`Faces::rest`]). Each is drawn once and kept on disk, known by the mod's files as they are. A mod's
//! archives are open only while its units are read (a fraction of a second), and never while a mod is being
//! replaced.
//!
//! Without a graphics card for it, or where its driver takes the launcher down with it ([`Latch`]), there
//! are none: the page letters its empty bays.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, ensure};
use egui::{ColorImage, Context, Rect, TextureFilter, TextureHandle, TextureOptions, pos2};
use glam::{Mat4, Vec2, Vec3, Vec4Swizzles as _};
use ta_data::UnitDef;
use ta_formats::cob::CobScript;
use ta_formats::gaf::Gaf;
use ta_formats::image::Palette;
use ta_formats::model3do::Model3do;
use ta_render::preview::parade::{Light, Picture, Placed, View};
use ta_render::preview::{PreviewModel, UnitStudio};
use ta_vfs::Vfs;
use ta_vfs::mods::{ModInfo, ModKind};

use crate::modlist::ModList;
use crate::relief::{Land, Latch, Look};

/// Raised when faces are drawn otherwise: those kept are made anew.
const FACES: u32 = 1;
/// The device is let go after this long with nothing to draw.
const IDLE: Duration = Duration::from_secs(20);
/// How long closing the launcher waits for a picture under way.
const PARTING: Duration = Duration::from_millis(1500);
/// How many faces are kept on disk, those last made or shown.
const ON_DISK: usize = 120;
/// How many are kept to be drawn at once, those last shown: small, for the cards, and large.
const SMALL: usize = 48;
const LARGE: usize = 3;
/// How many pictures running may fail before it is taken to be the graphics card's fault, not the mods'.
const PATIENCE: u32 = 3;
/// How large a battlefield's picture is.
const LAND: [usize; 2] = [1280, 800];

/// What a mod's bay has of its own, by its id, the same every time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    /// The colour its lamps burn in.
    pub hue: [f32; 3],
    /// Which way its army looks (1 to the left of the viewer, -1 to the right).
    pub way: f32,
}

/// The lamps' colours, apart from each other on a page of them: the catalogue's mods have them in turn, any
/// other one by its id.
const HUES: [[f32; 3]; 6] = [[1.0, 0.60, 0.22], [0.36, 0.67, 1.0], [0.42, 0.95, 0.56], [0.74, 0.50, 1.0], [1.0, 0.40, 0.26], [0.26, 0.90, 0.86]];

impl Colours {
    /// The mod `id`'s. One that brings a look of its own for the interface has its lamps burn in that one's
    /// colour (`accent`, as its manifest has it; empty: none).
    pub fn of(id: &str, accent: &str) -> Colours {
        let hash = hash(id);
        let turn = crate::catalogue::MODS.iter().position(|entry| entry.id == id).unwrap_or((hash.wrapping_mul(0x9e37_79b1) >> 16) as usize);
        Colours { hue: lamp(accent).unwrap_or(HUES[turn % HUES.len()]), way: if hash >> 13 & 1 == 0 { 1.0 } else { -1.0 } }
    }

    fn of_mod(info: &ModInfo) -> Colours { Self::of(&info.manifest.id, &info.manifest.theme.look.accent) }
}

/// The colour of a mod's look as lamps burn in it: as bright as the others. None of one that is hardly a colour.
fn lamp(accent: &str) -> Option<[f32; 3]> {
    let colour = ta_ui::theme::parse_colour(accent)?;
    let rgb = [colour.r(), colour.g(), colour.b()].map(|c| f32::from(c) / 255.0);
    let (most, least) = (rgb.into_iter().fold(0.0, f32::max), rgb.into_iter().fold(1.0, f32::min));
    (most > 0.25 && least < most * 0.8).then(|| rgb.map(|c| (c / most).max(0.2)))
}

fn hash(text: &str) -> u32 {
    let mixed = text.bytes().fold(2166136261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16777619));
    (mixed ^ mixed >> 15).wrapping_mul(0x2c1b_3c6d) ^ mixed >> 12
}

/// A mod's face, there to be drawn.
#[derive(Clone)]
pub struct Face {
    pub picture: TextureHandle,
    /// Cut out on clear ground, to stand in the bay (an army), or filling its frame (a battlefield).
    pub cut: bool,
    /// Where in the picture they stand (0..1 each way).
    pub held: Rect,
    /// Since when it has been there (egui's time).
    pub since: f64,
}

/// What stands for a mod.
#[derive(Clone)]
pub enum Stands {
    /// On its way.
    Coming,
    There(Face),
    /// Nothing of it can be pictured.
    Nobody,
}

/// The mods' faces, as far as they have been wanted.
pub struct Faces {
    /// How they are made; none: no faces here.
    paint: Option<Paint>,
    latch: Latch,
    cache: PathBuf,
    /// The game and the mods as they were last looked through ([`ModList::look`]).
    ground: Option<Arc<Ground>>,
    look: u64,
    /// Those known, small and large, by their mods' ids.
    faces: HashMap<(String, bool), Known>,
    /// What this frame's page has asked for that is not known, or may have changed.
    wanted: Vec<Wish>,
    worker: Option<(Arc<Shared>, JoinHandle<()>)>,
    frame: u64,
    refused: bool,
}

struct Known {
    /// What it was made of ([`Ground::key`]).
    key: String,
    stands: Stands,
    /// The look through the mods it was last found right in, and the frame it was last shown in.
    look: u64,
    seen: u64,
}

impl Faces {
    /// The launcher's own, kept under its data folder.
    pub fn new(data: &Path) -> Faces {
        let off = cfg!(test) || std::env::var_os("TA_MOD_FACES").is_some_and(|value| value == "0");
        Self::with((!off).then_some(paint as Paint), crate::library::cache_dir(data, "mod_faces"), Latch::at(Some(data.join("cache").join("faces.opening"))))
    }

    fn with(paint: Option<Paint>, cache: PathBuf, latch: Latch) -> Faces {
        Faces { paint, latch, cache, ground: None, look: 0, faces: HashMap::new(), wanted: Vec::new(), worker: None, frame: 0, refused: false }
    }

    /// A page that shows faces begins a frame: of the game at `game` and these `mods`, the units in Reborn's
    /// style or TA's own.
    pub fn begin(&mut self, game: Option<&Path>, mods: &ModList, reborn: bool) {
        self.frame += 1;
        self.wanted.clear();
        // (Another style is another look through them: every face is another then.)
        let look = mods.look * 2 + u64::from(reborn);
        if self.look == look && self.ground.as_ref().map(|ground| ground.game.as_path()) == game {
            return;
        }
        self.look = look;
        self.ground = game.map(|game| Arc::new(Ground { game: game.to_path_buf(), builtin: ta_vfs::builtin_dir(), mods: mods.mods.iter().map(|entry| entry.info.clone()).collect(), cache: self.cache.clone(), look, reborn }));
    }

    /// What stands for the mod `id`, for a card or `large`: asked for if it is not known, or may have
    /// changed since (what it was is shown until it is known).
    pub fn stands(&mut self, id: &str, large: bool) -> Stands {
        if self.paint.is_none() || self.refused || self.ground.is_none() {
            return Stands::Nobody;
        }
        let known = self.faces.get_mut(&(id.to_string(), large));
        let (key, stands) = match known {
            Some(known) => {
                known.seen = self.frame;
                if known.look == self.look { return known.stands.clone(); }
                (Some(known.key.clone()), known.stands.clone())
            }
            None => (None, Stands::Coming),
        };
        self.wanted.push(Wish { id: id.to_string(), large, known: key });
        match stands {
            // (The small one until the large one is there.)
            Stands::Coming if large => match self.faces.get(&(id.to_string(), false)) {
                Some(Known { stands: small @ Stands::There(_), .. }) => small.clone(),
                _ => Stands::Coming,
            },
            stands => stands,
        }
    }

    /// Takes in what has come, and hands over what the frame asked for: the worker makes the first of it
    /// next, and forgets what is no longer wanted.
    pub fn hand_over(&mut self, ctx: &Context) {
        self.take_in(ctx);
        // (What has just come was asked for once more before it was taken in.)
        let (faces, look) = (&self.faces, self.look);
        self.wanted.retain(|wish| faces.get(&(wish.id.clone(), wish.large)).is_none_or(|known| known.look != look));
        let Some(ground) = self.ground.clone().filter(|_| !self.refused) else { return };
        if self.worker.is_none() {
            let Some(paint) = self.paint.filter(|_| !self.wanted.is_empty()) else { return };
            if self.latch.ended() >= Latch::TRIES {
                log::warn!("mods' faces: the launcher ended {} times as it opened the graphics card for them: none are drawn", Latch::TRIES);
                self.refused = true;
                return;
            }
            let shared = Arc::new(Shared::default());
            let (theirs, latch) = (shared.clone(), self.latch.clone());
            match std::thread::Builder::new().name("mods' faces".into()).spawn(move || work(&theirs, paint, latch)) {
                Ok(worker) => self.worker = Some((shared, worker)),
                Err(error) => {
                    log::warn!("mods' faces: {error}");
                    self.refused = true;
                    return;
                }
            }
        }
        self.ask(ctx, ground);
    }

    /// Puts what the frame asked for on the board: neither the one under way, nor one that came since
    /// [`Faces::take_in`] looked (it was made anew, and one that cannot be read tried twice).
    fn ask(&mut self, ctx: &Context, ground: Arc<Ground>) {
        let Some((shared, _)) = &self.worker else { return };
        let mut board = shared.board();
        let Board { wanted, under_way, made, .. } = &mut *board;
        wanted.clear();
        wanted.extend(self.wanted.drain(..).filter(|wish| {
            under_way.as_ref().is_none_or(|(id, large)| (id, large) != (&wish.id, &wish.large))
                && !made.iter().any(|made| made.look == ground.look && (&made.id, made.large) == (&wish.id, wish.large))
        }));
        board.ground = Some(ground);
        board.wake = Some(ctx.clone());
        if !board.wanted.is_empty() { shared.ready.notify_one(); }
    }

    fn take_in(&mut self, ctx: &Context) {
        let Some((shared, _)) = &self.worker else { return };
        let (made, refused) = { let mut board = shared.board(); (std::mem::take(&mut board.made), board.refused) };
        self.refused |= refused;
        for Made { id, large, look, key, outcome } in made {
            let stands = match outcome {
                Outcome::Same => match self.faces.get_mut(&(id, large)) {
                    Some(known) => { known.look = look; continue }
                    None => continue,
                },
                // (A mod is being replaced: asked for again once it has been.)
                Outcome::Later => { ctx.request_repaint_after(Duration::from_millis(250)); continue }
                Outcome::Nobody => Stands::Nobody,
                Outcome::Picture { image, cut, held } => {
                    // (Mipmapped: a card is smaller than its picture.)
                    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                    // (One that takes another's place comes up at once.)
                    let since = match self.faces.get(&(id.clone(), large)) { Some(Known { stands: Stands::There(face), .. }) => face.since, _ => ctx.input(|i| i.time) };
                    Stands::There(Face { picture: ctx.load_texture(format!("face of {id}"), image, options), cut, held, since })
                }
            };
            self.faces.insert((id, large), Known { key, stands, look, seen: self.frame });
        }
        // (Those not shown for the longest are let go of; they are on disk. Never one the page shows,
        // however many it does: it would ask for it again, and never come to rest.)
        for (large, most) in [(false, SMALL), (true, LARGE)] {
            let there = self.faces.iter().filter(|((_, size), known)| *size == large && matches!(known.stands, Stands::There(_)));
            let over = there.clone().count().saturating_sub(most);
            if over == 0 { continue; }
            let mut old: Vec<(u64, String)> = there.filter(|(_, known)| known.seen + 1 < self.frame).map(|((id, _), known)| (known.seen, id.clone())).collect();
            old.sort();
            for (_, id) in old.into_iter().take(over) { self.faces.remove(&(id, large)); }
        }
    }

    /// Whether every face asked for has come: for captures.
    pub fn idle(&self) -> bool {
        self.refused || self.paint.is_none() || self.wanted.is_empty() && self.worker.as_ref().is_none_or(|(shared, _)| { let board = shared.board(); board.wanted.is_empty() && board.under_way.is_none() && board.made.is_empty() })
    }

    /// Lets the graphics card go: a game has started, and has it to itself.
    pub fn rest(&mut self) {
        if let Some((shared, _)) = &self.worker {
            let mut board = shared.board();
            board.wanted.clear();
            board.rest = true;
            shared.ready.notify_one();
        }
    }
}

impl Drop for Faces {
    fn drop(&mut self) {
        let Some((shared, worker)) = self.worker.take() else { return };
        shared.board().stop = true;
        shared.ready.notify_one();
        // (A driver that has hung keeps no launcher from closing.)
        let since = Instant::now();
        while !worker.is_finished() && since.elapsed() < PARTING { std::thread::sleep(Duration::from_millis(4)); }
        if worker.is_finished() { let _ = worker.join(); } else { self.latch.over(); }
    }
}

// ---- The worker ------------------------------------------------------------------------------

/// A face wanted: whose, how large, and what the one shown now was made of.
#[derive(Clone)]
struct Wish {
    id: String,
    large: bool,
    known: Option<String>,
}

struct Made {
    id: String,
    large: bool,
    look: u64,
    key: String,
    outcome: Outcome,
}

enum Outcome {
    /// The one shown is right still.
    Same,
    Nobody,
    Later,
    Picture { image: ColorImage, cut: bool, held: Rect },
}

/// The game and its mods, as they were looked through.
struct Ground {
    game: PathBuf,
    builtin: Option<PathBuf>,
    mods: Vec<ModInfo>,
    cache: PathBuf,
    look: u64,
    /// The units in Reborn's style.
    reborn: bool,
}

/// What passes between the page and the worker.
#[derive(Default)]
struct Board {
    wanted: Vec<Wish>,
    ground: Option<Arc<Ground>>,
    wake: Option<Context>,
    under_way: Option<(String, bool)>,
    made: Vec<Made>,
    rest: bool,
    stop: bool,
    refused: bool,
}

#[derive(Default)]
struct Shared {
    board: Mutex<Board>,
    ready: Condvar,
}

enum Next { Make(Wish, Arc<Ground>), Rest, Stop }

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> { self.board.lock().unwrap_or_else(PoisonError::into_inner) }

    /// Waits for the next thing to do; `holds`: the worker has a device to let go of.
    fn next(&self, holds: bool) -> Next {
        let mut board = self.board();
        loop {
            if board.stop { return Next::Stop; }
            if std::mem::take(&mut board.rest) && holds { return Next::Rest; }
            if !board.wanted.is_empty() && let Some(ground) = board.ground.clone() {
                let wish = board.wanted.remove(0);
                board.under_way = Some((wish.id.clone(), wish.large));
                return Next::Make(wish, ground);
            }
            if holds {
                let (back, waited) = self.ready.wait_timeout(board, IDLE).unwrap_or_else(PoisonError::into_inner);
                board = back;
                board.rest |= waited.timed_out() && board.wanted.is_empty();
            } else {
                board = self.ready.wait(board).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

/// A face as it is painted: its pixels (straight alpha for one cut out), or a battlefield.
enum Painted {
    Cut { size: [u32; 2], rgba: Vec<u8> },
    Land(ColorImage),
}

/// How a mod's face is painted (in tests, a colour): none, where nothing of it can be pictured.
type Paint = fn(&mut Bench, &Ground, &str) -> Result<Option<Painted>, Failure>;

/// Why there is no face.
enum Failure {
    /// This mod: it could not be read or drawn.
    Mod(anyhow::Error),
    /// A mod is being replaced: later.
    Later,
    /// The card, or its driver: there will be no other either.
    Card(String),
}

impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Failure { Failure::Mod(error) }
}

/// What the worker holds.
struct Bench {
    latch: Latch,
    studio: Option<UnitStudio>,
    failed: u32,
}

impl Bench {
    /// `work` on the graphics device, opened if it is not.
    fn on_card<T>(&mut self, work: impl FnOnce(&mut UnitStudio) -> Result<T>) -> Result<T, Failure> {
        let first = self.studio.is_none();
        if first {
            self.latch.begin();
            let since = Instant::now();
            // (Refused, or failed on the way: nothing went down with it.)
            let opened = std::panic::catch_unwind(UnitStudio::new).unwrap_or_else(|_| Err(anyhow!("the graphics driver failed as it was opened")));
            self.studio = Some(opened.map_err(|error| {
                self.latch.done();
                Failure::Card(format!("{error:#}"))
            })?);
            log::info!("mods' faces: the graphics card opened in {:.0?}", since.elapsed());
        }
        let Some(studio) = &mut self.studio else { unreachable!("made above") };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(studio)));
        if first { self.latch.done(); }
        match outcome {
            Ok(Ok(value)) => { self.failed = 0; Ok(value) }
            Ok(Err(error)) => {
                (self.studio, self.failed) = (None, self.failed + 1);
                Err(if self.failed >= PATIENCE { Failure::Card(format!("{error:#}")) } else { Failure::Mod(error) })
            }
            Err(_) => Err(Failure::Card("the graphics driver failed as it drew".into())),
        }
    }
}

fn work(shared: &Shared, paint: Paint, latch: Latch) {
    let mut bench = Bench { latch, studio: None, failed: 0 };
    let mut trimmed = false;
    loop {
        let (wish, ground) = match shared.next(bench.studio.is_some()) {
            Next::Stop => return,
            Next::Rest => { bench.studio = None; continue }
            Next::Make(wish, ground) => (wish, ground),
        };
        if !std::mem::replace(&mut trimmed, true) { trim(&ground.cache, ON_DISK); }
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| face(&mut bench, paint, &ground, &wish)))
            .unwrap_or_else(|_| Err(Failure::Mod(anyhow!("a fault as it was read"))));
        let (key, outcome) = match made {
            Ok(made) => made,
            Err(Failure::Later) => (String::new(), Outcome::Later),
            Err(Failure::Mod(error)) => {
                log::info!("the face of {}: {error:#}", wish.id);
                (String::new(), Outcome::Nobody)
            }
            Err(Failure::Card(why)) => {
                log::warn!("mods' faces: {why}");
                let mut board = shared.board();
                (board.refused, board.under_way) = (true, None);
                if let Some(ctx) = &board.wake { ctx.request_repaint(); }
                return;
            }
        };
        let mut board = shared.board();
        board.under_way = None;
        board.wanted.retain(|other| other.id != wish.id || other.large != wish.large);
        board.made.push(Made { id: wish.id, large: wish.large, look: ground.look, key, outcome });
        if let Some(ctx) = &board.wake { ctx.request_repaint(); }
    }
}

/// The face `wish` asks for: as it is kept on disk, or painted and kept there.
fn face(bench: &mut Bench, paint: Paint, ground: &Ground, wish: &Wish) -> Result<(String, Outcome), Failure> {
    let key = ground.key(&wish.id).ok_or_else(|| anyhow!("no longer installed"))?;
    if wish.known.as_ref() == Some(&key) { return Ok((key, Outcome::Same)); }
    let land = crate::library::cache_file(&ground.cache, &key);
    let (cut, none) = (land.with_extension("png"), land.with_extension("none"));
    let kept = [(&cut, true), (&land, false)].into_iter().find_map(|(file, cut)| {
        let image = crate::library::read_picture(file, 16 << 20)?;
        used(file);
        Some((image, cut))
    });
    let (image, cut) = match kept {
        Some(kept) => kept,
        None if none.is_file() => { used(&none); return Ok((key, Outcome::Nobody)) }
        None => match paint(bench, ground, &wish.id)? {
            Some(Painted::Cut { size, rgba }) => {
                keep(&cut, size, &rgba);
                (ColorImage::from_rgba_unmultiplied(size.map(|side| side as usize), &rgba), true)
            }
            Some(Painted::Land(image)) => {
                crate::library::write_cached(&land, &image);
                (image, false)
            }
            None => {
                let _ = std::fs::create_dir_all(&ground.cache).and_then(|_| std::fs::write(&none, []));
                return Ok((key, Outcome::Nobody));
            }
        },
    };
    let held = if cut { solid(&image).ok_or_else(|| anyhow!("an empty picture"))? } else { Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)) };
    let image = if wish.large { image } else { halved(&image) };
    Ok((key, Outcome::Picture { image, cut, held }))
}

/// Marks a kept picture as just used: it is kept the longer.
fn used(file: &Path) {
    let _ = std::fs::OpenOptions::new().write(true).open(file).and_then(|file| file.set_modified(std::time::SystemTime::now()));
}

/// Keeps a cut-out picture on disk (written beside and moved in: no reader sees half a file).
fn keep(file: &Path, size: [u32; 2], rgba: &[u8]) {
    let part = file.with_extension(format!("{}.part", std::process::id()));
    let written = file.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
        && image::save_buffer_with_format(&part, rgba, size[0], size[1], image::ColorType::Rgba8, image::ImageFormat::Png).is_ok()
        && std::fs::rename(&part, file).is_ok();
    if !written { let _ = std::fs::remove_file(&part); }
}

/// Keeps the `most` faces last used in `folder`.
fn trim(folder: &Path, most: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut kept: Vec<_> = entries.flatten()
        .filter(|entry| entry.path().extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x, "png" | "jpg" | "none" | "part")))
        .filter_map(|entry| Some((entry.metadata().ok().filter(|meta| meta.is_file())?.modified().ok()?, entry.path())))
        .collect();
    kept.sort_unstable_by(|a, b| b.cmp(a));
    for (_, path) in kept.drain(most.min(kept.len())..) { let _ = std::fs::remove_file(path); }
}

/// The box of what stands in a picture (0..1 each way), their shadows and what the floor throws back left out.
fn solid(image: &ColorImage) -> Option<Rect> {
    let [w, h] = image.size;
    let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
    for (y, row) in image.pixels.chunks_exact(w).enumerate() {
        let Some(first) = row.iter().position(|p| p.a() > 240) else { continue };
        let last = row.iter().rposition(|p| p.a() > 240).unwrap_or(first);
        (lo, hi) = ([lo[0].min(first), lo[1].min(y)], [hi[0].max(last + 1), y + 1]);
    }
    (lo[0] < hi[0]).then(|| Rect::from_min_max(pos2(lo[0] as f32 / w as f32, lo[1] as f32 / h as f32), pos2(hi[0] as f32 / w as f32, hi[1] as f32 / h as f32)))
}

/// A picture half as large.
fn halved(image: &ColorImage) -> ColorImage {
    let [w, h] = image.size.map(|side| side / 2);
    let from = |x: usize, y: usize| image.pixels[y * image.size[0] + x].to_array();
    let pixels = (0..w * h).map(|at| {
        let (x, y) = (at % w * 2, at / w * 2);
        let four = [from(x, y), from(x + 1, y), from(x, y + 1), from(x + 1, y + 1)];
        let [r, g, b, a] = std::array::from_fn(|k| (four.iter().map(|p| u16::from(p[k])).sum::<u16>().div_ceil(4)) as u8);
        egui::Color32::from_rgba_premultiplied(r, g, b, a)
    }).collect();
    ColorImage::new([w, h], pixels)
}

impl Ground {
    /// What the face of the mod `id` is made of: it and the mods it needs, as their files are now, and the
    /// units' style.
    fn key(&self, id: &str) -> Option<String> {
        let mut key = format!("face v{FACES}|{}|{}", if self.reborn { "reborn" } else { "classic" }, self.game.display());
        for id in with_needed(id, &self.mods) {
            // (One that is not installed is said so in its place: installed later, it is another face.)
            let info = self.mods.iter().find(|info| info.manifest.id == id);
            key.push_str(&format!("|{id}={}", info.map(stamp).unwrap_or_default()));
        }
        self.mods.iter().any(|info| info.manifest.id == id).then_some(key)
    }
}

/// A mod's files by their paths, sizes and times.
fn stamp(info: &ModInfo) -> String {
    use sha2::{Digest, Sha256};
    const MOST: usize = 30_000;
    const DEEPEST: usize = 6;
    let mut files: Vec<(PathBuf, u64, u128)> = Vec::new();
    let mut note = |path: PathBuf, meta: &std::fs::Metadata| {
        let time = meta.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |at| at.as_nanos());
        files.push((path, meta.len(), time));
        files.len() < MOST
    };
    match info.kind {
        ModKind::Archive => { if let Ok(meta) = std::fs::metadata(&info.path) { note(info.path.clone(), &meta); } }
        ModKind::Directory => {
            let mut folders = vec![(info.path.clone(), 0usize)];
            'all: while let Some((folder, deep)) = folders.pop() {
                for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                    let Ok(meta) = entry.metadata() else { continue };
                    if meta.is_dir() { if deep < DEEPEST { folders.push((entry.path(), deep + 1)); } }
                    else if !note(entry.path(), &meta) { break 'all; }
                }
            }
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for (path, size, time) in &files {
        hash.update(path.as_os_str().as_encoded_bytes());
        hash.update([0]);
        hash.update(size.to_le_bytes());
        hash.update(time.to_le_bytes());
    }
    format!("{:x}", hash.finalize())[..24].to_string()
}

/// Paints a mod's face: who stands for it, drawn; or its land.
fn paint(bench: &mut Bench, ground: &Ground, id: &str) -> Result<Option<Painted>, Failure> {
    // (Its archives are not opened while one is being put in another's place, and let go of before
    // anything is drawn.)
    while ta_vfs::package::replacing() { std::thread::sleep(Duration::from_millis(20)); }
    let since = Instant::now();
    let subject = subject(&ground.game, ground.builtin.as_deref(), &ground.mods, id)?;
    let read = since.elapsed();
    let painted = match subject {
        Subject::Nobody => None,
        Subject::Land(land) => Some(Painted::Land(crate::relief::alone(&land, &Look::STANDING, LAND).map_err(|error| Failure::Card(format!("{error:#}")))?)),
        Subject::Army(army) => {
            let colours = ground.mods.iter().find(|info| info.manifest.id == id).map_or_else(|| Colours::of(id, ""), Colours::of_mod);
            let (stage, way) = (Stage::lit(colours.hue), colours.way);
            let picture = bench.on_card(|studio| {
                studio.set_art_style(ground.reborn);
                pictured(&army, studio, &stage, way)
            })?;
            Some(Painted::Cut { size: picture.size, rgba: straight(finished(&picture, &army, &stage, way)) })
        }
    };
    log::debug!("the face of {id}: read in {read:.0?}, {:.0?} in all", since.elapsed());
    Ok(painted)
}

/// Premultiplied pixels made straight, as they are kept.
fn straight(mut rgba: Vec<u8>) -> Vec<u8> {
    for px in rgba.chunks_exact_mut(4).filter(|px| px[3] > 0 && px[3] < 255) {
        let a = u32::from(px[3]);
        for c in &mut px[..3] { *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8; }
    }
    rgba
}

// ---- Who stands for it -----------------------------------------------------------------------

/// How a unit gets about, for its place among the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goes { Land, Sea, Air, Nowhere }

/// (What floats is a ship, but for the mods' amphibians, which are `Upright` too: they drive on the land
/// and along the sea bed, `ta_sim`'s `is_ship`.)
fn goes(unit: &UnitDef) -> Goes {
    if unit.can_fly { Goes::Air }
    else if unit.is_building() { Goes::Nowhere }
    else if !unit.can_hover && (unit.floater && !unit.upright || unit.min_water_depth > 0.0) { Goes::Sea }
    else { Goes::Land }
}

/// What a unit weighs in its army: what it costs, energy at the rate TA's makers turn it into metal.
fn weight(unit: &UnitDef) -> f64 { unit.build_cost_metal + unit.build_cost_energy / 60.0 }

fn armed(unit: &UnitDef) -> bool { unit.weapons.iter().any(Option::is_some) }

/// Whether it walks (a kbot, a spider), not rolls: the heaviest walker is a mod's hero before a tank as heavy.
fn walks(unit: &UnitDef) -> bool {
    unit.tedclass.eq_ignore_ascii_case("KBOT") || ["KBOT", "SPID"].iter().any(|kind| unit.movement_class.to_ascii_uppercase().contains(kind))
}

/// The units of the game mounted as `vfs`, the heaviest first, those `of` a path and its unit's model.
fn units(vfs: &Vfs, of: impl Fn(&str, &str) -> bool) -> Vec<UnitDef> {
    let mut units: Vec<UnitDef> = vfs.list("units", Some("fbi"), false).into_iter().filter_map(|path| {
        let doc = ta_formats::tdf::parse_bytes(&vfs.read_opt(&path)?);
        let unit = doc.section("UNITINFO").and_then(UnitDef::from_tdf)?;
        let object = ta_vfs::normalize(&format!("objects3d/{}.3do", unit.object));
        (of(&path, &object) && vfs.exists(&object) && !unit.is_feature && !unit.cannot_get_going).then_some(unit)
    }).collect();
    units.sort_by(|a, b| weight(b).total_cmp(&weight(a)).then_with(|| a.name.cmp(&b.name)));
    units
}

/// The mod's own units: those it defines, and the game's whose model it brings.
fn own_units(vfs: &Vfs, id: &str) -> Vec<UnitDef> {
    let mine = |path: &str| vfs.origin(path).is_some_and(|source| source.layer == id);
    if !vfs.list("units", Some("fbi"), false).iter().chain(&vfs.list("objects3d", Some("3do"), false)).any(|path| mine(path)) { return Vec::new(); }
    units(vfs, |path, object| mine(path) || mine(object))
}

/// A unit as it stands finished, and the room it takes: its least and greatest corner, its origin at the
/// middle of the ground.
struct Figure {
    unit: UnitDef,
    model: PreviewModel,
    lo: Vec3,
    hi: Vec3,
}

impl Figure {
    fn read(vfs: &Vfs, unit: &UnitDef) -> Option<Figure> {
        let model = Model3do::parse(&vfs.read_opt(&format!("objects3d/{}.3do", unit.object))?).ok()?;
        let script = unit.script_paths().iter().find_map(|path| vfs.read_opt(path)).and_then(|bytes| CobScript::parse(&bytes).ok());
        let mut pieces = crate::skins::preview::pose::standing(&model, script, unit.activate_when_built);
        put_away(&model, &mut pieces);
        let ground = unit.stands_on_land();
        let corners = ta_render::model::drawn_corners(&model).filter(|(piece, _)| pieces[*piece] != Mat4::ZERO).map(|(piece, corner)| pieces[piece].transform_point3(corner))
            .map(|p| if ground { p.max(Vec3::new(f32::MIN, 0.0, f32::MIN)) } else { p });
        let (lo, hi) = corners.fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let size = hi - lo;
        (size.min_element() > 0.0 && size.is_finite()).then(|| Figure {
            unit: unit.clone(), lo, hi, model: PreviewModel { unit: unit.name.clone(), object: unit.object.clone(), model, pieces: Some(pieces), ground },
        })
    }

    fn size(&self) -> Vec3 { self.hi - self.lo }

    /// How wide it is seen turned so far from the viewer.
    fn across(&self, turn: f32) -> f32 { self.size().x * turn.cos().abs() + self.size().z * turn.sin().abs() }

    /// How deep it stands, turned so.
    fn deep(&self, turn: f32) -> f32 { self.size().x * turn.sin().abs() + self.size().z * turn.cos().abs() }
}

/// Leaves out the pieces a unit's script puts away by moving them far off (spare parts, what its upgrades
/// add): they would have the picture taken from a mile away.
fn put_away(model: &Model3do, pieces: &mut [Mat4]) {
    let mut rest: Vec<Vec3> = Vec::with_capacity(model.pieces.len());
    for piece in &model.pieces {
        let [x, y, z] = piece.offset;
        let from = piece.parent.and_then(|parent| rest.get(parent)).copied().unwrap_or(Vec3::ZERO);
        rest.push(from + Vec3::new(x as f32, y as f32, -z as f32) / 65536.0);
    }
    let reach = ta_render::model::drawn_corners(model).map(|(piece, corner)| (rest[piece] + corner).length()).fold(0.0, f32::max);
    let mut nearest = vec![f32::MAX; pieces.len()];
    for (piece, corner) in ta_render::model::drawn_corners(model) {
        nearest[piece] = nearest[piece].min(pieces[piece].transform_point3(corner).length());
    }
    for (to, near) in pieces.iter_mut().zip(nearest) {
        if near < f32::MAX && near > reach * 1.5 + 10.0 { *to = Mat4::ZERO; }
    }
}

/// What a unit is in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The heaviest: the picture is built round it.
    Lead,
    /// The heaviest of the other side's, beside it.
    Second,
    /// Lighter ones, a few of each, in front on either side.
    Escort(bool),
    /// Over them.
    Wing,
}

/// How many of the units that could take a part are looked at for it, the heaviest first.
const LOOKED_AT: usize = 14;

/// How far round from the front the army is seen, in degrees.
const ROUND: f32 = 26.0;

/// How much a unit makes of the picture: its weight, more for one that walks, and the more the taller it
/// stands for its width.
fn presence(figure: &Figure) -> f64 {
    let upright = (figure.size().y / figure.across(ROUND.to_radians())).clamp(0.5, 1.3);
    weight(&figure.unit).max(1.0).sqrt() * if walks(&figure.unit) { 1.5 } else { 1.0 } * f64::from(upright)
}

/// Who stands for the mod, of its `units` (the heaviest first); `first`: who leads them and who stands beside,
/// where that is settled.
fn cast(first: &[UnitDef], units: &[UnitDef], read: &mut dyn FnMut(&UnitDef) -> Option<Figure>) -> Vec<(Part, Figure)> {
    let mut out: Vec<(Part, Figure)> = Vec::new();
    let mut settled = first.iter().filter_map(&mut *read).collect::<Vec<_>>().into_iter();
    let (leads, seconds) = (settled.next(), settled.next());
    let small = if leads.is_some() { 0.7 } else { 0.5 };
    // The one that makes most of the picture, of those a part may be taken by.
    let mut best = |out: &[(Part, Figure)], of: &dyn Fn(&UnitDef) -> bool, fits: &dyn Fn(&Figure) -> bool| -> Option<Figure> {
        units.iter().filter(|unit| of(unit) && !out.iter().any(|(_, on)| on.unit.object.eq_ignore_ascii_case(&unit.object)))
            .take(LOOKED_AT).filter_map(&mut *read).filter(|figure| fits(figure))
            .reduce(|best, next| if presence(&next) > presence(&best) { next } else { best })
    };
    let any = |_: &Figure| true;
    // (Of a mod of builders and storehouses alone, those: none of it bears arms.)
    let bears_none = !units.iter().any(armed);
    let armed = |unit: &UnitDef| bears_none || armed(unit);
    // The hero: of those that fight on land the one that makes most of it, walker or tank.
    let mut foremost = |walking: bool| if leads.is_some() { None } else { best(&out, &|u| goes(u) == Goes::Land && armed(u) && walks(u) == walking, &any) };
    let lead = match (foremost(true), foremost(false)) {
        (Some(walker), Some(tank)) => Some(if presence(&walker) >= presence(&tank) { walker } else { tank }),
        (walker, tank) => walker.or(tank),
    };
    let lead = leads.or(lead).or_else(|| best(&out, &|u| goes(u) == Goes::Sea && armed(u), &any))
        .or_else(|| best(&out, &|u| goes(u) == Goes::Nowhere && armed(u), &any))
        .or_else(|| best(&out, &|u| goes(u) != Goes::Air, &any))
        .or_else(|| best(&out, &|_| true, &any));
    let Some(lead) = lead else { return out };
    let round = ROUND.to_radians();
    let (high, wide, kind, side, walking) = (lead.size().y, lead.across(round), goes(&lead.unit), lead.unit.side.clone(), walks(&lead.unit));
    out.push((Part::Lead, lead));
    let theirs = |u: &UnitDef| !u.side.eq_ignore_ascii_case(&side);
    let fights = |u: &UnitDef| goes(u) == kind && armed(u);
    // Beside it, neither lost nor hiding it: one of the other side's, and of the other build, if there is.
    let beside = |f: &Figure| (0.35..1.15).contains(&(f.size().y / high)) && (0.55..2.0).contains(&(f.across(round) / wide));
    let second = seconds.or_else(|| best(&out, &|u| fights(u) && theirs(u) && walks(u) != walking, &beside))
        .or_else(|| best(&out, &|u| fights(u) && theirs(u), &beside))
        .or_else(|| best(&out, &|u| fights(u) && walks(u) != walking, &beside))
        .or_else(|| best(&out, &fights, &beside));
    if let Some(second) = second { out.push((Part::Second, second)); }
    let before = |f: &Figure| (0.1..small).contains(&(f.size().y / high)) && f.across(round) < wide * 1.1;
    for other in [false, true] {
        if let Some(escort) = best(&out, &|u| fights(u) && theirs(u) == other, &before) { out.push((Part::Escort(other), escort)); }
    }
    let over = |f: &Figure| (0.4..3.0).contains(&(f.across(round) / wide));
    if kind != Goes::Air && let Some(wing) = best(&out, &|u| goes(u) == Goes::Air && armed(u), &over) { out.push((Part::Wing, wing)); }
    out
}

/// The mods `id` needs, and it (as they are to be on for it to be).
fn with_needed(id: &str, available: &[ModInfo]) -> Vec<String> {
    let mut on = vec![id.to_string()];
    let mut at = 0;
    while let Some(next) = on.get(at) {
        let needed = available.iter().find(|info| info.manifest.id == *next).map(|info| info.manifest.depends.clone()).unwrap_or_default();
        for need in needed { if !on.contains(&need) { on.push(need); } }
        at += 1;
    }
    on.reverse();
    on
}

/// What of a mod is read for its picture, its files let go of again.
struct Army {
    cast: Vec<(Part, Figure)>,
    gafs: Vec<Gaf>,
    palette: Palette,
}

/// What a mod's face shows.
enum Subject {
    Army(Box<Army>),
    Land(Land),
    Nobody,
}

/// Reads what stands for the mod `id` of the `available` ones, over the `game`.
fn subject(game: &Path, builtin: Option<&Path>, available: &[ModInfo], id: &str) -> Result<Subject, Failure> {
    let info = available.iter().find(|info| info.manifest.id == id).ok_or_else(|| anyhow!("no longer installed"))?;
    let mounted = ta_vfs::mods::mount_enabled(Some(game), builtin, &with_needed(id, available), available);
    mounted.install.map_err(|error| anyhow!("{error}"))?;
    mounted.mods.map_err(|error| anyhow!("{error}"))?;
    let vfs = mounted.vfs;
    let mine = |folder: &str| vfs.list(folder, None, true).iter().any(|path| vfs.origin(path).is_some_and(|source| source.layer == id));
    let mut read = |unit: &UnitDef| if ta_vfs::package::replacing() { None } else { Figure::read(&vfs, unit) };
    // Some of the game's own, others for each mod.
    let some_of_the_games = || {
        let mut units = units(&vfs, |_, _| true);
        units.retain(|unit| !unit.is_commander && hash(&format!("{id} {}", unit.name)) % 5 < 2);
        units
    };
    let own = own_units(&vfs, id);
    let cast = if !own.is_empty() {
        cast(&[], &own, &mut read)
    } else if !info.manifest.computer_players.is_empty() {
        // (Commanders: it is they who play.)
        let mut commanders = units(&vfs, |_, _| true);
        commanders.retain(|unit| unit.is_commander && matches!(unit.side.to_ascii_uppercase().as_str(), "ARM" | "CORE") && unit.can_move);
        commanders.sort_by_key(|unit| (unit.name.len(), unit.name.clone()));
        let mut first: Vec<UnitDef> = Vec::new();
        for unit in commanders { if !first.iter().any(|on| on.side.eq_ignore_ascii_case(&unit.side)) { first.push(unit); } }
        if hash(id) >> 21 & 1 == 1 { first.reverse(); }
        let mut stand = cast(&first, &some_of_the_games(), &mut read);
        stand.retain(|(part, _)| *part != Part::Wing);
        stand
    } else if let Some(land) = its_land(&vfs, id) {
        return Ok(Subject::Land(land));
    } else if ["weapons", "scripts", "textures", "gamedata", "features", "anims"].into_iter().any(mine) {
        cast(&[], &some_of_the_games(), &mut read)
    } else {
        return Ok(Subject::Nobody);
    };
    if ta_vfs::package::replacing() { return Err(Failure::Later); }
    if cast.is_empty() { return Ok(Subject::Nobody); }
    let palette = Palette::parse(&vfs.read("palettes/palette.pal").map_err(anyhow::Error::from)?).map_err(anyhow::Error::from)?;
    // (Of the game's paint, only what they wear.)
    let worn: HashSet<String> = cast.iter().flat_map(|(_, figure)| ta_render::model::drawn_textures(&figure.model.model).collect::<Vec<_>>()).collect();
    let mut gafs = Vec::new();
    for path in vfs.list("textures", Some("gaf"), false) {
        if ta_vfs::package::replacing() { return Err(Failure::Later); }
        let Some(mut gaf) = vfs.read_opt(&path).and_then(|data| Gaf::parse(&data).ok()) else { continue };
        gaf.entries.retain(|entry| worn.contains(&entry.name.to_ascii_lowercase()));
        if !gaf.entries.is_empty() { gafs.push(gaf); }
    }
    Ok(Subject::Army(Box::new(Army { cast, gafs, palette })))
}

/// The land of one of the mod's own maps: the one for the most players, of the first of them.
fn its_land(vfs: &Vfs, id: &str) -> Option<Land> {
    const LOOKED_AT: usize = 40;
    let maps = vfs.list("maps", Some("ota"), false).into_iter().filter(|path| vfs.origin(path).is_some_and(|source| source.layer == id) && vfs.exists(&path.replace(".ota", ".tnt"))).take(LOOKED_AT);
    let (path, starts) = maps.filter_map(|path| {
        let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&vfs.read_opt(&path)?));
        let starts: Vec<(f32, f32)> = info.schemas.into_iter().next().map_or_else(Vec::new, |schema| schema.start_positions.into_iter().map(|(_, x, z)| (x, z)).collect());
        Some((path, starts))
    }).reduce(|best, next| if next.1.len() > best.1.len() { next } else { best })?;
    let name = Path::new(&path).file_stem()?.to_str()?.to_string();
    let ground = ta_relief::read(vfs, &ta_data::GameData::load(vfs), &name, None)?;
    Some(Land { ground: Arc::new(ground), starts: starts.into(), modded: true })
}

// ---- The picture -----------------------------------------------------------------------------

/// How the army is seen and lit: always from the same height and as wide, so that the hangar behind it (its
/// own picture) has the same floor.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(default)]
struct Stage {
    round: f32, up: f32, tall: f32, clear: [f32; 3], size: [u32; 2],
    /// How wide the group is to be over its height, and how far apart they may stand for it (of the lead's width).
    shape: f32, apart: [f32; 2],
    bank: f32, pitch: f32,
    key: LightAs, side: LightAs,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
struct LightAs { towards: [f32; 3], strength: f32, colour: [f32; 3], around: [f32; 3] }

impl LightAs {
    fn light(&self, way: f32) -> Light {
        let [x, y, z] = self.towards;
        Light { towards: Vec3::new(x * way, y, z), strength: self.strength, colour: self.colour, around: self.around }
    }
}

impl Stage {
    /// How the army of a mod is lit whose lamps burn in `hue`: from the side, in their colour.
    fn lit(hue: [f32; 3]) -> Stage {
        let mut stage = Stage::default();
        stage.side.colour = std::array::from_fn(|k| 0.18 + 0.82 * hue[k]);
        stage
    }
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            round: ROUND, up: 3.5, tall: 36.0, clear: [0.02, 0.03, 0.1], size: [1280, 640],
            shape: 2.3, apart: [-0.06, 0.4], bank: 0.22, pitch: 0.06,
            key: LightAs { towards: [-0.9, 0.55, 0.5], strength: 1.5, colour: [1.0, 0.72, 0.42], around: [0.10, 0.11, 0.14] },
            side: LightAs { towards: [0.95, 0.45, 0.0], strength: 1.9, colour: [0.35, 0.66, 1.0], around: [0.0, 0.0, 0.0] },
        }
    }
}

/// Where everyone stands, the viewer to the right of where they look (to the left, `way` -1): in the
/// viewer's frame first (across, up, towards the viewer), the lead at its middle.
fn arranged(cast: &[(Part, Figure)], stage: &Stage, way: f32) -> Vec<Placed> {
    let round = stage.round.to_radians();
    let find = |part: Part| cast.iter().position(|(on, _)| *on == part);
    let Some(lead) = find(Part::Lead).map(|at| &cast[at].1) else { return Vec::new() };
    let (wide, deep, high) = (lead.across(round), lead.deep(round), lead.size().y);
    // Each: who, where, and its bank; with how wide they stand over how high, everyone `gap` farther apart
    // and no more than `most` of each escort.
    let place = |gap: f32, most: usize| {
        let mut spots: Vec<(usize, Vec3, f32)> = vec![(0, Vec3::ZERO, 0.0)];
        let (mut left, mut right, mut top) = (-wide * 0.5, wide * 0.5, high);
        if let Some(at) = find(Part::Second) {
            let second = &cast[at].1;
            let w = second.across(round);
            spots.push((at, Vec3::new(wide * 0.5 + gap + w * 0.45, 0.0, -deep * 0.15 - second.deep(round) * 0.15), 0.0));
            right += gap + w * 0.95;
            top = top.max(second.size().y);
        }
        // The escorts in front, on either side, each a step behind the one nearer the middle.
        for (part, side) in [(Part::Escort(false), -1.0f32), (Part::Escort(true), 1.0)] {
            let Some(at) = find(part) else { continue };
            let escort = &cast[at].1;
            let (w, d) = (escort.across(round), escort.deep(round));
            let count = if w < wide * 0.3 { 3 } else if w < wide * 0.72 { 2 } else { 1 }.min(most);
            let first = if side < 0.0 { -wide * 0.5 - gap * 0.5 - w * 0.3 } else { wide * 0.5 + gap * 0.5 + w * 0.5 };
            for k in 0..count {
                let step = k as f32;
                spots.push((at, Vec3::new(first + side * step * w * 1.1, 0.0, deep * 0.36 + d * 0.5 - step * d * 0.5), 0.0));
            }
            if count == 0 { continue; }
            let end = first + side * ((count - 1) as f32 * 1.1 + 0.5) * w;
            if side < 0.0 { left = left.min(end); } else { right = right.max(end); }
        }
        if let Some(at) = find(Part::Wing) {
            let wing = &cast[at].1;
            let w = wing.across(round);
            let beside = find(Part::Second).map(|at| &cast[at].1).filter(|second| second.size().y < high * 0.85);
            match beside {
                // Over the lower one beside the lead, clear of the lead: a large one from farther off.
                Some(second) => {
                    let y = (second.size().y * 1.12).max(high * 0.66) - wing.lo.y;
                    let x = (wide * 0.5 + gap + second.across(round) * 0.45).max(wide * 0.44 + w * 0.46);
                    spots.push((at, Vec3::new(x, y, -deep * 0.35 - wing.deep(round) * 0.45), stage.bank * if w > wide * 1.5 { 0.4 } else { 1.0 }));
                    right = right.max(x + w * 0.42);
                    top = top.max(y + wing.hi.y);
                }
                // At the lead's shoulder, small ones in a flight.
                None => {
                    let count = if w < wide * 0.45 { 3 } else { 1 };
                    let y = high * 0.74 - wing.lo.y;
                    for k in 0..count {
                        let step = k as f32;
                        spots.push((at, Vec3::new(-wide * 0.5 - w * 0.42 - gap * 0.4 - step * w * 0.95, y + step * wing.size().y * 0.45, -deep * 0.3 - step * wing.deep(round) * 0.6), stage.bank));
                    }
                    left = left.min(-wide * 0.5 - w * 0.9 - gap * 0.4);
                    top = top.max(y + wing.hi.y);
                }
            }
        }
        (spots, (right - left) / top)
    };
    // As many as make the picture no wider than it is to be, and as far apart as makes it as wide.
    let close = stage.apart[0] * wide;
    let most = (0..=3).rev().find(|&most| place(close, most).1 <= stage.shape * 1.08).unwrap_or(0);
    let gap = ((stage.shape - place(0.0, most).1) * high / 2.0).clamp(close, stage.apart[1] * wide);
    let (right, near) = (Vec3::new(round.cos(), 0.0, -round.sin() * way), Vec3::new(round.sin() * way, 0.0, round.cos()));
    place(gap, most).0.into_iter().map(|(at, spot, bank)| {
        let figure = &cast[at].1;
        // (One made to float stands on the floor all the same.)
        let foot = if goes(&figure.unit) == Goes::Air { 0.0 } else { -figure.lo.y };
        let to = Mat4::from_translation(right * (spot.x * way) + near * spot.z + Vec3::Y * (spot.y + foot))
            * Mat4::from_rotation_z(-bank * way) * Mat4::from_rotation_x(if bank != 0.0 { stage.pitch } else { 0.0 });
        Placed { subject: at, to, team: team(&figure.unit) }
    }).collect()
}

/// The colour a unit wears: the Arm's blue, the Core's red, and another for each side of a mod's own.
fn team(unit: &UnitDef) -> u32 {
    match unit.side.to_ascii_uppercase().as_str() {
        "ARM" => 0,
        "CORE" => 1,
        side => [3, 5, 6][side.bytes().map(usize::from).sum::<usize>() % 3],
    }
}

fn pictured(army: &Army, studio: &mut UnitStudio, stage: &Stage, way: f32) -> Result<Picture> {
    let skin = ta_skins::load("reborn", Path::new(".")).map_err(|error| anyhow!("{error:?}"))?;
    let models: Vec<PreviewModel> = army.cast.iter().map(|(_, figure)| PreviewModel {
        unit: figure.model.unit.clone(), object: figure.model.object.clone(), model: figure.model.model.clone(), pieces: figure.model.pieces.clone(), ground: figure.model.ground,
    }).collect();
    studio.set_skin(&army.gafs, &army.palette, &skin, &models)?;
    let view = View { round: stage.round * way, up: stage.up, tall: stage.tall, clear: stage.clear };
    let placed = arranged(&army.cast, stage, way);
    ensure!(!placed.is_empty(), "nobody stands for it");
    studio.parade(&placed, &view, &[stage.key.light(way), stage.side.light(way)], stage.size)
}

/// The picture finished: what the floor throws back under them, dying away, the dark where they stand on it,
/// and they themselves.
fn finished(picture: &Picture, army: &Army, stage: &Stage, way: f32) -> Vec<u8> {
    let (w, h) = (picture.size[0] as usize, picture.size[1] as usize);
    let mut out = vec![0u8; w * h * 4];
    // The dark on the floor: an ellipse under each that stands on it.
    let feet: Vec<(Vec3, Vec2)> = arranged(&army.cast, stage, way).iter().filter(|place| goes(&army.cast[place.subject].1.unit) != Goes::Air).map(|place| {
        let figure = &army.cast[place.subject].1;
        let middle = place.to.transform_point3(Vec3::new((figure.lo.x + figure.hi.x) * 0.5, 0.0, (figure.lo.z + figure.hi.z) * 0.5));
        (middle, Vec2::new(figure.size().x, figure.size().z) * 0.5)
    }).collect();
    let back = picture.seen.inverse();
    for y in 0..h {
        let v = 1.0 - 2.0 * (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let at = (y * w + x) * 4;
            let front = &picture.rgba[at..at + 4];
            if front[3] == 255 { out[at..at + 4].copy_from_slice(front); continue; }
            let u = 2.0 * (x as f32 + 0.5) / w as f32 - 1.0;
            // Where the floor is seen there.
            let (a, b) = (back * glam::Vec4::new(u, v, 0.0, 1.0), back * glam::Vec4::new(u, v, 1.0, 1.0));
            let (a, b) = (a.xyz() / a.w, b.xyz() / b.w);
            let mut under = [0.0f32; 4];
            if b.y < a.y {
                let floor = a + (b - a) * (a.y / (a.y - b.y));
                let (mut dark, mut near) = (0.0f32, 0.0f32);
                for (middle, half) in &feet {
                    let away = Vec2::new(floor.x - middle.x, floor.z - middle.z);
                    let d = (away / (*half * 1.25).max(Vec2::ONE)).length();
                    dark = dark.max(1.0 - ((d - 0.45) / 0.75).clamp(0.0, 1.0));
                    // (What stands high is thrown back from farther before its feet: it dies away from there.)
                    near = near.max(1.0 - ((away.length() - half.length() * 0.7) / (half.length() * 1.5)).clamp(0.0, 1.0));
                }
                let dark = dark * dark * (3.0 - 2.0 * dark) * 0.85;
                let thrown = &picture.thrown[at..at + 4];
                // (And before the picture's edges.)
                let edge = |t: f32| (t.min(1.0 - t) * 9.0).clamp(0.0, 1.0);
                let ends = edge((x as f32 + 0.5) / w as f32) * ((1.0 - (y as f32 + 0.5) / h as f32) * 5.0).clamp(0.0, 1.0);
                let dark = dark * ends;
                let share = 0.42 * near * near * ends;
                // (Over the dark: a polished floor's own light.)
                under = [thrown[0] as f32 * share, thrown[1] as f32 * share, thrown[2] as f32 * share, 255.0 * dark.max(thrown[3] as f32 / 255.0 * share)];
            }
            let rest = 1.0 - front[3] as f32 / 255.0;
            for k in 0..4 { out[at + k] = (front[k] as f32 + under[k] * rest).round().min(255.0) as u8; }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn unit(name: &str, side: &str, kind: &str, metal: u32, more: &str) -> UnitDef {
        let text = format!("[UNITINFO] {{ UnitName={name}; Side={side}; Objectname={name}; TEDClass={kind}; BuildCostMetal={metal}; MaxVelocity=1; Acceleration=0.1; CanMove=1; Weapon1=GUN; {more} }}");
        ta_formats::tdf::parse_bytes(text.as_bytes()).section("UNITINFO").and_then(UnitDef::from_tdf).expect("a unit")
    }

    /// A unit as it stands, so wide, so high and so deep.
    fn figure(unit: &UnitDef, size: [f32; 3]) -> Figure {
        let half = Vec3::new(size[0] * 0.5, 0.0, size[2] * 0.5);
        Figure { unit: unit.clone(), lo: -half, hi: half + Vec3::Y * size[1], model: PreviewModel { unit: unit.name.clone(), object: unit.object.clone(), model: Model3do { pieces: Vec::new() }, pieces: None, ground: true } }
    }

    fn army() -> (Vec<UnitDef>, impl FnMut(&UnitDef) -> Option<Figure>) {
        let units = vec![
            unit("FORTRESS", "ARM", "FORT", 90_000, "MaxVelocity=0;"),
            unit("CRAWLER", "ARM", "TANK", 30_000, ""),
            unit("GIANT", "CORE", "KBOT", 25_000, ""),
            unit("TOWERING", "ARM", "KBOT", 20_000, ""),
            unit("BOMBER", "CORE", "VTOL", 9_000, "CanFly=1;"),
            unit("FLEA", "ARM", "KBOT", 8_000, ""),
            unit("TRUCK", "CORE", "TANK", 700, "Weapon1=;"),
            unit("ROVER", "ARM", "TANK", 600, ""),
            unit("JEEP", "CORE", "TANK", 500, ""),
        ];
        let sizes = [[250.0, 160.0, 250.0], [100.0, 55.0, 100.0], [60.0, 100.0, 50.0], [400.0, 300.0, 400.0], [110.0, 30.0, 100.0], [4.0, 5.0, 4.0], [30.0, 20.0, 40.0], [40.0, 24.0, 44.0], [22.0, 20.0, 30.0]];
        let known: Vec<(String, [f32; 3])> = units.iter().map(|unit| unit.name.clone()).zip(sizes).collect();
        (units, move |unit: &UnitDef| known.iter().find(|(name, _)| *name == unit.name).map(|(_, size)| figure(unit, *size)))
    }

    /// The one that makes most of the picture stands for the mod: a walker before a tank not much heavier,
    /// never a building while anything of it walks or rolls. Beside it one of the other side's that
    /// neither hides it nor is lost, small ones before them, an aircraft over them; nobody unarmed.
    #[test]
    fn the_heaviest_stand_for_a_mod() {
        let (mut units, mut read) = army();
        units.retain(|unit| unit.name != "TOWERING");
        let stand = cast(&[], &units, &mut read);
        let of = |part: Part| stand.iter().find(|(on, _)| *on == part).map(|(_, figure)| figure.unit.name.as_str());
        assert_eq!((of(Part::Lead), of(Part::Second), of(Part::Wing)), (Some("GIANT"), Some("CRAWLER"), Some("BOMBER")));
        assert_eq!((of(Part::Escort(false)), of(Part::Escort(true))), (Some("JEEP"), Some("ROVER")), "one of each side's, neither the unarmed nor one too small to be seen");
        // Who leads is settled for a mod that brings computer players.
        let first = [units[1].clone(), units[2].clone()];
        let stand = cast(&first, &units, &mut read);
        assert!(stand[0].0 == Part::Lead && stand[0].1.unit.name == "CRAWLER" && stand[1].0 == Part::Second && stand[1].1.unit.name == "GIANT");
        // Of a mod of buildings alone a building, of one of aircraft alone an aircraft, of nothing nobody.
        assert_eq!(cast(&[], &units[..1], &mut read)[0].1.unit.name, "FORTRESS");
        assert_eq!(cast(&[], &units[3..4], &mut read)[0].1.unit.name, "BOMBER");
        assert!(cast(&[], &[], &mut read).is_empty());
    }

    /// Nobody stands in anybody else, all but what flies stand on the floor, the picture is about as wide as
    /// it is to be, and an army that looks the other way is the same one in a mirror.
    #[test]
    fn an_army_stands_clear_of_itself() {
        let (units, mut read) = army();
        for units in [&units[..], &units[..3], &units[5..]] {
            let stand = cast(&[], units, &mut read);
            let stage = Stage::default();
            let (one, other) = (arranged(&stand, &stage, 1.0), arranged(&stand, &stage, -1.0));
            assert!(one.len() >= stand.len() && one.len() == other.len());
            // (Seen from where the viewer stands: across, and towards them.)
            let round = stage.round.to_radians();
            let place = |placed: &Placed, way: f32| {
                let at = placed.to.transform_point3(Vec3::ZERO);
                Vec3::new((at.x * round.cos() - at.z * round.sin() * way) * way, at.y, at.x * round.sin() * way + at.z * round.cos())
            };
            for (a, b) in one.iter().zip(&other) {
                assert!((place(a, 1.0) - place(b, -1.0)).length() < 0.01, "{:?} {:?}", place(a, 1.0), place(b, -1.0));
            }
            let flies = |placed: &Placed| goes(&stand[placed.subject].1.unit) == Goes::Air;
            for (k, a) in one.iter().enumerate() {
                assert!(flies(a) || place(a, 1.0).y.abs() < 0.01);
                for b in one[k + 1..].iter().filter(|b| flies(a) == flies(b)) {
                    let (p, q) = (place(a, 1.0), place(b, 1.0));
                    let (f, g) = (&stand[a.subject].1, &stand[b.subject].1);
                    let across = (p.x - q.x).abs() / ((f.across(round) + g.across(round)) * 0.5);
                    let deep = (p.z - q.z).abs() / ((f.deep(round) + g.deep(round)) * 0.5);
                    assert!(across.max(deep) > 0.6, "{} in {}: {across} {deep}", f.unit.name, g.unit.name);
                }
            }
        }
    }

    static PAINTED: AtomicU32 = AtomicU32::new(0);

    /// A face in one colour, for a mod whose id says what it brings.
    fn colour(_: &mut Bench, _: &Ground, id: &str) -> Result<Option<Painted>, Failure> {
        PAINTED.fetch_add(1, Ordering::Relaxed);
        match id {
            "songs" => Ok(None),
            "broken" => Err(Failure::Mod(anyhow!("cut short"))),
            "islands" => Ok(Some(Painted::Land(ColorImage::filled([8, 4], egui::Color32::RED)))),
            _ => {
                let mut rgba = vec![0u8; 8 * 4 * 4];
                for x in 2..6 { rgba[(8 + x) * 4..(8 + x) * 4 + 4].copy_from_slice(&[200, 100, 50, 255]); }
                Ok(Some(Painted::Cut { size: [8, 4], rgba }))
            }
        }
    }

    fn mods(folder: &Path) -> ModList {
        ModList::scan(vec![crate::modlist::ModFolder { label: "Mods", path: folder.into(), exists: true }], &[])
    }

    /// Each mod's face is painted once, one after the other, and kept: another start has them all from the
    /// disk, one that has nothing to picture too. A mod whose files change is painted anew, what it was
    /// shown until then; looked through again with nothing changed, none is.
    #[test]
    fn a_face_is_painted_once_and_kept() {
        let folder = std::env::temp_dir().join(format!("ta_launcher_faces_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (installed, cache) = (folder.join("mods"), folder.join("cache"));
        for id in ["army", "songs", "islands", "broken"] {
            std::fs::create_dir_all(installed.join(id)).unwrap();
            std::fs::write(installed.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n")).unwrap();
        }
        let all = ["army", "songs", "islands", "broken"];
        let ctx = Context::default();
        let start = |mods: &ModList, painted: u32| {
            let mut faces = Faces::with(Some(colour), cache.clone(), Latch::at(None));
            see(&ctx, &mut faces, mods, &all);
            assert_eq!(PAINTED.swap(0, Ordering::Relaxed), painted);
            faces
        };
        let looked = mods(&installed);
        let mut faces = start(&looked, 4);
        faces.begin(Some(Path::new("game")), &looked, false);
        let Stands::There(face) = faces.stands("army", false) else { panic!("no army") };
        assert!(face.cut && face.picture.size() == [4, 2]);
        assert_eq!(face.held, Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.5)));
        assert!(matches!(faces.stands("islands", false), Stands::There(face) if !face.cut) && matches!(faces.stands("songs", false), Stands::Nobody) && matches!(faces.stands("broken", false), Stands::Nobody));
        // (The large one: the small one stands for it until it is there.)
        assert!(matches!(faces.stands("army", true), Stands::There(face) if face.picture.size() == [4, 2]));
        until(|| { faces.hand_over(&ctx); faces.begin(Some(Path::new("game")), &looked, false); matches!(faces.stands("army", true), Stands::There(face) if face.picture.size() == [8, 4]) });
        assert_eq!(PAINTED.swap(0, Ordering::Relaxed), 0, "from the disk");
        // Looked through again: nothing has changed. Then one has.
        let again = mods(&installed);
        see(&ctx, &mut faces, &again, &all);
        assert_eq!(PAINTED.swap(0, Ordering::Relaxed), 1, "the one that did not read is tried again");
        std::fs::create_dir_all(installed.join("army").join("units")).unwrap();
        std::fs::write(installed.join("army").join("units").join("NEW.fbi"), b"[UNITINFO] { }").unwrap();
        let changed = mods(&installed);
        faces.begin(Some(Path::new("game")), &changed, false);
        assert!(matches!(faces.stands("army", false), Stands::There(_)), "what it was, until it is known");
        see(&ctx, &mut faces, &changed, &["army"]);
        assert_eq!(PAINTED.swap(0, Ordering::Relaxed), 1);
        // The units in the other style: the last one's pictures until the new ones are there. Back again,
        // from the disk.
        faces.begin(Some(Path::new("game")), &changed, true);
        assert!(matches!(faces.stands("army", false), Stands::There(_)));
        for (reborn, painted) in [(true, 1), (false, 0)] {
            until(|| {
                faces.begin(Some(Path::new("game")), &changed, reborn);
                let known = matches!(faces.stands("army", false), Stands::There(_)) && faces.wanted.is_empty();
                faces.hand_over(&ctx);
                known && faces.idle()
            });
            assert_eq!(PAINTED.swap(0, Ordering::Relaxed), painted, "in Reborn's style: {reborn}");
        }
        drop(faces);
        // Another start: only what is not on the disk.
        drop(start(&changed, 1));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The worker may be done with one between a frame's taking in what has come and its asking for the
    /// rest: that one is not asked for again, but for one made of the mods as they were before.
    #[test]
    fn one_that_has_just_come_is_not_asked_for_again() {
        let mods = ModList::scan(Vec::new(), &[]);
        let ctx = Context::default();
        let mut faces = Faces::with(Some(colour), PathBuf::new(), Latch::at(None));
        let shared = Arc::new(Shared::default());
        faces.worker = Some((shared.clone(), std::thread::spawn(|| {})));
        faces.begin(Some(Path::new("game")), &mods, false);
        let made = |id: &str, large: bool, look: u64| Made { id: id.into(), large, look, key: String::new(), outcome: Outcome::Nobody };
        let asked = |faces: &mut Faces, made: Vec<Made>| {
            for id in ["army", "songs", "islands"] {
                faces.stands(id, false);
            }
            faces.take_in(&ctx);
            shared.board().made = made;
            let ground = faces.ground.clone().unwrap();
            faces.ask(&ctx, ground);
            std::mem::take(&mut shared.board().made);
            shared.board().wanted.iter().map(|wish| wish.id.clone()).collect::<Vec<_>>()
        };
        let look = faces.look;
        assert_eq!(asked(&mut faces, Vec::new()), ["army", "songs", "islands"]);
        assert_eq!(asked(&mut faces, vec![made("songs", false, look)]), ["army", "islands"]);
        assert_eq!(asked(&mut faces, vec![made("songs", true, look), made("islands", false, look + 1)]), ["army", "songs", "islands"], "its large one, and an older one");
        shared.board().under_way = Some(("army".into(), false));
        assert_eq!(asked(&mut faces, Vec::new()), ["songs", "islands"]);
    }

    /// More of them in sight at once than are kept otherwise: each has its face, and the page comes to
    /// rest. Those gone from sight go, down to as many as are kept.
    #[test]
    fn a_page_of_more_faces_than_are_kept_comes_to_rest() {
        fn land(_: &mut Bench, _: &Ground, _: &str) -> Result<Option<Painted>, Failure> {
            Ok(Some(Painted::Land(ColorImage::filled([8, 4], egui::Color32::RED))))
        }
        let folder = std::env::temp_dir().join(format!("ta_launcher_many_faces_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (installed, cache) = (folder.join("mods"), folder.join("cache"));
        let ids: Vec<String> = (0..SMALL + 12).map(|k| format!("mod{k:02}")).collect();
        for id in &ids {
            std::fs::create_dir_all(installed.join(id)).unwrap();
            std::fs::write(installed.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n")).unwrap();
        }
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let (ctx, looked) = (Context::default(), mods(&installed));
        let mut faces = Faces::with(Some(land), cache, Latch::at(None));
        see(&ctx, &mut faces, &looked, &ids);
        let there = |faces: &Faces| faces.faces.values().filter(|known| matches!(known.stands, Stands::There(_))).count();
        for _ in 0..5 {
            faces.begin(Some(Path::new("game")), &looked, false);
            assert!(ids.iter().all(|id| matches!(faces.stands(id, false), Stands::There(_))) && faces.wanted.is_empty(), "they are there, and nothing is asked for");
            faces.hand_over(&ctx);
        }
        assert_eq!(there(&faces), ids.len());
        for _ in 0..3 {
            faces.begin(Some(Path::new("game")), &looked, false);
            assert!(ids[..5].iter().all(|id| matches!(faces.stands(id, false), Stands::There(_))));
            faces.hand_over(&ctx);
        }
        assert_eq!(there(&faces), SMALL);
        drop(faces);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Asks for the faces of `ids` until none is on its way.
    fn see(ctx: &Context, faces: &mut Faces, mods: &ModList, ids: &[&str]) {
        until(|| {
            faces.begin(Some(Path::new("game")), mods, false);
            let coming = ids.iter().filter(|id| matches!(faces.stands(id, false), Stands::Coming)).count();
            faces.hand_over(ctx);
            coming == 0 && faces.idle() && faces.faces.values().all(|known| known.look == faces.look || known.seen < faces.frame)
        });
    }

    fn until(mut done: impl FnMut() -> bool) {
        let since = Instant::now();
        while !done() {
            assert!(since.elapsed() < Duration::from_secs(20), "it never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Pictures the faces of the mods in `TA_FACE_MODS` (folders holding mods, `;` between; `TA_FACE_ONLY`:
    /// those ids) into `TA_FACE_OUT`, as each of `TA_FACE_STAGE` (TOML files, `;` between) lays them out.
    /// `TA_FACE_LIST=1` lists their units with their sizes instead.
    #[test]
    #[ignore = "needs a graphics card, the installed game and mods"]
    fn the_faces_of_installed_mods() {
        let folders: Vec<PathBuf> = std::env::var("TA_FACE_MODS").expect("TA_FACE_MODS").split(';').map(Into::into).collect();
        let game = std::env::var_os("TA_REBORN_GAME_DIR").map(PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let only: Vec<String> = std::env::var("TA_FACE_ONLY").map(|ids| ids.split(',').map(str::to_string).collect()).unwrap_or_default();
        let (available, _) = ta_vfs::mods::scan_folders(&folders);
        let chosen: Vec<&ModInfo> = available.iter().filter(|info| only.is_empty() || only.contains(&info.manifest.id)).collect();
        if std::env::var_os("TA_FACE_LIST").is_some() {
            for info in chosen {
                let id = &info.manifest.id;
                let vfs = ta_vfs::mods::mount_enabled(Some(&game), None, &with_needed(id, &available), &available).vfs;
                println!("{id}:");
                for unit in own_units(&vfs, id).iter().filter(|u| armed(u)).take(90) {
                    let Some(f) = Figure::read(&vfs, unit) else { println!("  {} unread", unit.name); continue };
                    let s = f.size();
                    println!("  {:<14} {:<22} {:<5} {:?} {:>8.0}  {:>4.0} x {:>4.0}, {:>4.0} high  {} {}", unit.name, unit.display_name, unit.side, goes(unit), weight(unit), s.x, s.z, s.y, unit.tedclass, unit.movement_class);
                }
            }
            return;
        }
        let out = PathBuf::from(std::env::var("TA_FACE_OUT").expect("TA_FACE_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let stages: Vec<(String, Option<Stage>)> = match std::env::var("TA_FACE_STAGE") {
            Ok(files) => files.split(';').map(|file| (Path::new(file).file_stem().unwrap().to_string_lossy().into_owned(), Some(toml::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()))).collect(),
            Err(_) => vec![("face".into(), None)],
        };
        let mut studio = UnitStudio::new().unwrap();
        for info in chosen {
            let id = &info.manifest.id;
            let start = Instant::now();
            let army = match subject(&game, ta_vfs::builtin_dir().as_deref(), &available, id) {
                Ok(Subject::Army(army)) => army,
                Ok(Subject::Land(land)) => {
                    let read = start.elapsed().as_secs_f32();
                    let picture = crate::relief::alone(&land, &Look::STANDING, LAND).unwrap();
                    crate::library::write_cached(&out.join(format!("land_{id}.jpg")), &picture);
                    println!("{id}: its land, read in {read:.2} s, {:.2} s in all", start.elapsed().as_secs_f32());
                    continue;
                }
                Ok(Subject::Nobody) => { println!("{id}: nobody ({:.2} s)", start.elapsed().as_secs_f32()); continue }
                Err(Failure::Mod(error)) => { println!("{id}: {error:#}"); continue }
                Err(_) => { println!("{id}: later, or never"); continue }
            };
            println!("{id}: read in {:.2} s: {}", start.elapsed().as_secs_f32(), army.cast.iter().map(|(part, f)| {
                let s = f.size();
                format!("{part:?} {} ({}, {:.0}, {:.0}x{:.0}x{:.0} high)", f.unit.name, f.unit.display_name, weight(&f.unit), s.x, s.z, s.y)
            }).collect::<Vec<_>>().join(", "));
            for (name, stage) in &stages {
                let start = Instant::now();
                let colours = Colours::of(id, "");
                let (stage, way) = (stage.clone().unwrap_or_else(|| Stage::lit(colours.hue)), colours.way);
                let picture = pictured(&army, &mut studio, &stage, way).unwrap();
                let drawn = start.elapsed().as_secs_f32();
                let rgba = straight(finished(&picture, &army, &stage, way));
                println!("{name} {id}: drawn in {drawn:.2} s, finished in {:.2} s", start.elapsed().as_secs_f32() - drawn);
                keep(&out.join(format!("{name}_{id}.png")), picture.size, &rgba);
            }
        }
    }
}
