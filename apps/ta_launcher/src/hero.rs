//! The Play banner's picture when the player has no photo of their own: the map of their newest
//! battle (its title as the game wrote it in the record, "Seven Islands — 2 players"), else one
//! of TA Reborn's own maps, another each day. It is drawn from the install's own art
//! (`ta_render::map_preview`, as the Maps page draws its pictures) on a thread of its own and
//! kept on disk, so a later start shows it at once. Without an install there is no palette to
//! paint it in, and no picture: the banner keeps its radar. Either way (the map's, or the
//! player's photo: `battles.rs`) the banner has it twice, as it is and softened ([`Picture`]).
//! The map of the day has a picture of its own as well, whole and small, for the tile that offers
//! a battle on it ([`Day`]).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Color32, ColorImage, Rgba, TextureFilter, TextureHandle, TextureOptions};
use ta_formats::image::Palette;
use ta_formats::tnt::TntMap;
use ta_vfs::mods::ModInfo;

use crate::fields::{self, Field, Files};
use crate::modlist::ModList;

/// The map's picture is drawn this many pixels along its longer side, then cut to the band of
/// it most worth showing: `BAND` times as wide as high (the banner, wider still, shows part of
/// it, drifting across).
const SIDE: u32 = 2048;
const BAND: f32 = 2.6;
/// A band with more than this share of black (a void between islands, unpainted ground) is
/// not worth a banner: the next choice is tried.
const MOST_DARK: f32 = 0.4;
/// Bumped when the pictures are drawn otherwise (those cached are then made again).
const VERSION: u32 = 3;

/// Where the banner's map came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The map of the player's newest saved game or replay.
    LastBattle,
    /// One of TA Reborn's own maps, chosen by the day.
    OfTheDay,
}

/// The picture on show: the map's name (as its file and the record have it), and where it came
/// from.
pub struct Shown {
    pub map: String,
    pub source: Source,
    pub picture: Backdrop,
    /// Its land in relief as the banner had it at the last start, and where that is kept
    /// ([`crate::relief`]).
    pub kept: Option<TextureHandle>,
    pub file: Option<PathBuf>,
    /// Its land, to be read for its relief.
    pub land: crate::relief::Source,
    /// When it came (egui's time): it fades in over what the banner showed before.
    pub since: f64,
}

/// A map's picture made ready, with the one kept of its relief.
struct Found {
    map: String,
    source: Source,
    picture: Picture,
    kept: Option<ColorImage>,
    file: PathBuf,
    land: crate::relief::Source,
}

type Made = Option<Found>;

/// How many of a picture's texels, along each side, go into one of its soft copy's.
const SOFT: usize = 4;
/// The contrast the banner's words have, at the least, with every place of a picture behind them
/// (4.5 reads well, small as they are; a little over it, for what drawing rounds off).
const WORDS_CONTRAST: f32 = 4.8;
/// The light left on a picture behind the words: it stands back from them.
const CALM: f32 = 0.7;

/// A picture for the banner, made ready on the thread that read it: as it is, for where the
/// banner leaves it in the clear, to be drawn in its `light` (its colours times that); and for
/// behind the banner's words, lit already, softened (its shapes, without the detail that would run
/// into the letters), and its bright places, those alone, dimmed until the words read over them
/// ([`toned`]).
pub struct Picture {
    pub sharp: ColorImage,
    pub soft: ColorImage,
    pub light: Color32,
}

impl Picture {
    /// `sharp` made ready, in the light that suits its mean colour ([`map_light`], [`photo_light`]).
    pub fn new(sharp: ColorImage, light: fn([f32; 3]) -> Color32) -> Picture {
        let mut soft = soften(&sharp);
        let light = light(mean(&soft));
        let most = most_behind_words();
        for texel in &mut soft.pixels {
            *texel = toned(*texel * light, most);
        }
        Picture { sharp, soft, light }
    }

    /// Its two copies as textures (named after `name`), to draw it with.
    pub fn load(self, ctx: &egui::Context, name: &str) -> Backdrop {
        Backdrop {
            // (Mipmapped: a photo is on the page small as well.)
            sharp: ctx.load_texture(name, self.sharp, TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR }),
            soft: ctx.load_texture(format!("{name}-soft"), self.soft, TextureOptions::LINEAR),
            light: self.light,
        }
    }
}

/// A [`Picture`] as the banner draws it.
#[derive(Clone)]
pub struct Backdrop {
    pub sharp: TextureHandle,
    pub soft: TextureHandle,
    pub light: Color32,
}

/// `image` as through frosted glass: a texel for each block of [`SOFT`] by [`SOFT`] of its own,
/// blurred with those round it. (The blocks share the picture out evenly, so the soft copy drawn
/// over the sharp one lies on it exactly.)
fn soften(image: &ColorImage) -> ColorImage {
    let [w, h] = image.size;
    if w == 0 || h == 0 {
        return ColorImage::filled([1, 1], Color32::BLACK);
    }
    let (sw, sh) = (w.div_ceil(SOFT), h.div_ceil(SOFT));
    let mut soft = Vec::with_capacity(sw * sh);
    for sy in 0..sh {
        let rows = sy * h / sh..(sy + 1) * h / sh;
        for sx in 0..sw {
            let across = sx * w / sw..(sx + 1) * w / sw;
            let mut sum = [0u32; 3];
            for y in rows.clone() {
                for p in &image.pixels[y * w + across.start..y * w + across.end] {
                    for (sum, value) in sum.iter_mut().zip([p.r(), p.g(), p.b()]) { *sum += u32::from(value); }
                }
            }
            let texels = (rows.len() * across.len()).max(1) as f32;
            soft.push(sum.map(|sum| sum as f32 / texels));
        }
    }
    // (Three times across and down: near enough a Gaussian, some seven of the picture's texels
    // wide. The lines and specks of the ground go; a coast is a coast still.)
    for _ in 0..3 {
        soft = blurred(&soft, sw, sh, |x, y, k| (offset(x, k, sw), y));
        soft = blurred(&soft, sw, sh, |x, y, k| (x, offset(y, k, sh)));
    }
    ColorImage::new([sw, sh], soft.iter().map(|[r, g, b]| Color32::from_rgb(r.round() as u8, g.round() as u8, b.round() as u8)).collect())
}

/// The place `k` from `at` along a side `length` long, kept on it.
fn offset(at: usize, k: isize, length: usize) -> usize {
    at.saturating_add_signed(k).min(length - 1)
}

/// `texels` (`w` across, `h` down) each mixed with the two on either side of it, at `place` (its
/// own place and how far along).
fn blurred(texels: &[[f32; 3]], w: usize, h: usize, place: impl Fn(usize, usize, isize) -> (usize, usize)) -> Vec<[f32; 3]> {
    const WEIGHTS: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let mut out = Vec::with_capacity(texels.len());
    for y in 0..h {
        for x in 0..w {
            let mut mix = [0.0f32; 3];
            for (k, weight) in WEIGHTS.iter().enumerate() {
                let (sx, sy) = place(x, y, k as isize - 2);
                for (mix, value) in mix.iter_mut().zip(texels[sy * w + sx]) { *mix += value * weight; }
            }
            out.push(mix);
        }
    }
    out
}

/// The mean of a picture's red, green and blue (0 to 1).
fn mean(image: &ColorImage) -> [f32; 3] {
    let texels = image.pixels.len().max(1) as f32;
    let sum = image.pixels.iter().fold([0.0f32; 3], |sum, p| [sum[0] + f32::from(p.r()), sum[1] + f32::from(p.g()), sum[2] + f32::from(p.b())]);
    sum.map(|sum| sum / texels / 255.0)
}

/// How much of its light a picture whose colours come to `mean` keeps: all of it up to a
/// brightness of `most` (0 to 1), a brighter one dimmed to that, but never under `least` of it.
fn dimmed(mean: [f32; 3], most: f32, least: f32) -> f32 {
    let [r, g, b] = mean;
    (most / (0.21 * r + 0.72 * g + 0.07 * b).max(0.01)).clamp(least, 1.0)
}

/// The light a map is shown in whose picture comes to `mean`: a little warm, as the steel round
/// it is lit, and a bright world dimmed, so that no one glares beside the others. One that is
/// bright and has no colour, a snowfield, lies in the blue of evening: dimmed as it is, it would
/// pass for concrete.
pub fn map_light(mean: [f32; 3]) -> Color32 {
    const WARM: [f32; 3] = [0.925, 0.894, 0.831];
    const EVENING: [f32; 3] = [0.76, 0.84, 0.97];
    let level = dimmed(mean, 0.47, 0.5);
    let (least, most) = mean.iter().fold((1.0f32, 0.0f32), |(least, most), &c| (least.min(c), most.max(c)));
    // (How much colour it has: sand has plenty, snow next to none.)
    let colour = (((most - least) / most.max(0.01) - 0.1) / 0.2).clamp(0.0, 1.0);
    let snow = (2.0 * (1.0 - level)).min(1.0) * (1.0 - colour * colour * (3.0 - 2.0 * colour));
    let [r, g, b] = std::array::from_fn(|k| (255.0 * level * egui::lerp(WARM[k]..=EVENING[k], snow)).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// The light the player's photo is shown in: as they took it, but one as bright as a battle in the
/// snow a little dimmed.
pub fn photo_light(mean: [f32; 3]) -> Color32 {
    Color32::from_gray((255.0 * dimmed(mean, 0.6, 0.75)).round() as u8)
}

/// The most light (relative luminance, 0 to 1) a place behind the banner's words may have for
/// them to read over it ([`WORDS_CONTRAST`]).
fn most_behind_words() -> f32 {
    // (Contrast is (light + 0.05) of the one over that of the other: black has none.)
    let words = ta_ui::theme::contrast(crate::theme::TEXT, Color32::BLACK) * 0.05;
    words / WORDS_CONTRAST - 0.05
}

/// The brightest any place of a picture's soft copy is, whatever the picture (as a grey): what the
/// banner's words stand on at the worst.
pub fn brightest_behind_words() -> Color32 {
    let most = most_behind_words();
    Color32::from(Rgba::from_rgb(most, most, most))
}

/// A place of a picture as it stands behind the banner's words: a little back from them
/// ([`CALM`]), and the brighter it is the nearer to `most` ([`most_behind_words`]), never over it;
/// its hue kept, and what is dark all but as it was. So a sea keeps its blue beside a white shore,
/// where a shade over the whole picture, deep enough for the shore, put it out.
fn toned(colour: Color32, most: f32) -> Color32 {
    let lit = Rgba::from(colour);
    let light = (0.2126 * lit.r() + 0.7152 * lit.g() + 0.0722 * lit.b()) * CALM;
    let share = CALM * if light > 1e-5 { most * (1.0 - (-light / most).exp()) / light } else { 1.0 };
    Color32::from(Rgba::from_rgb(lit.r() * share, lit.g() * share, lit.b() * share))
}

#[derive(Default)]
pub struct Hero {
    /// What the picture was last asked for (the install, the record, the day).
    asked: Option<String>,
    job: Option<Receiver<Made>>,
    /// The last battle's map was asked for and is not here, by this look through the mods
    /// ([`ModList::look`]): it may be by another.
    missed: Option<u64>,
    pub shown: Option<Shown>,
}

impl Hero {
    /// Asks for the banner's picture: for the install at `root`, the battlefield `last` fought on (which may
    /// be one of the `mods`') and the day `today` (days since 1970; a `newcomer`'s map is one for a first
    /// battle), kept in `cache`. Asked again only when one of them changes.
    pub fn want(&mut self, root: Option<&Path>, last: Option<&Field>, mods: &ModList, cache: PathBuf, today: u64, newcomer: bool) {
        let key = format!("{root:?}|{last:?}|{today}|{newcomer}");
        if self.asked.as_deref() == Some(key.as_str()) && self.missed.is_none_or(|look| look == mods.look) {
            return;
        }
        self.asked = Some(key);
        (self.job, self.missed) = (None, last.map(|_| mods.look));
        let Some(root) = root.map(Path::to_path_buf) else {
            self.shown = None;
            return;
        };
        let last = last.map(|field| (field.map.clone(), field.packs(mods)));
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("launcher banner".into()).spawn(move || {
            let made = make(&root, last, ta_vfs::builtin_dir().as_deref(), &cache, today, newcomer);
            let _ = tx.send(made);
        });
        match spawned {
            Ok(_) => self.job = Some(rx),
            Err(e) => log::warn!("the banner's picture: {e}"),
        }
    }

    /// Takes in the picture once it is made; true when something changed.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let Some(rx) = &self.job else { return false };
        match rx.try_recv() {
            Ok(made) => {
                self.job = None;
                self.missed = self.missed.filter(|_| made.as_ref().is_none_or(|found| found.source != Source::LastBattle));
                // (Looked for again, and the same: it stays as it stands.)
                if made.as_ref().zip(self.shown.as_ref()).is_some_and(|(found, shown)| (&found.land.key, found.source) == (&shown.land.key, shown.source)) {
                    return false;
                }
                let since = ctx.input(|i| i.time);
                self.shown = made.map(|Found { map, source, picture, kept, file, land }| {
                    let kept = kept.map(|kept| ctx.load_texture("launcher-banner-land", kept, TextureOptions::LINEAR));
                    Shown { map, source, picture: picture.load(ctx, "launcher-banner-map"), kept, file: Some(file), land, since }
                });
                true
            }
            Err(TryRecvError::Empty) => {
                // (Asleep otherwise: woken to take the picture in.)
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                true
            }
        }
    }

    /// Still making the picture.
    pub fn loading(&self) -> bool {
        self.job.is_some()
    }
}

/// A row of worlds' pictures (the benchmark's scenes' maps, before a first run): each drawn from
/// the install's art at [`WORLD_SIDE`] pixels and kept on disk, all made on one thread.
#[derive(Default)]
pub struct Worlds {
    asked: Option<String>,
    job: Option<Receiver<Vec<(String, ColorImage)>>>,
    pub pictures: Vec<(String, TextureHandle)>,
}

/// A world's picture's longer side.
const WORLD_SIDE: u32 = 400;

impl Worlds {
    /// Asks for the pictures of `maps` in the install at `root`, kept in `cache` (again only
    /// when these change).
    pub fn want(&mut self, root: Option<&Path>, maps: &[&str], cache: PathBuf) {
        self.want_fields(root, &maps.iter().map(|map| Field::own(*map)).collect::<Vec<_>>(), None, cache);
    }

    /// [`Self::want`] of battlefields, which may be among the `mods`' maps.
    pub fn want_fields(&mut self, root: Option<&Path>, maps: &[Field], mods: Option<&ModList>, cache: PathBuf) {
        let key = format!("{root:?}|{maps:?}");
        if self.asked.as_deref() == Some(key.as_str()) {
            return;
        }
        self.asked = Some(key);
        self.job = None;
        self.pictures.clear();
        let Some(root) = root.map(Path::to_path_buf) else { return };
        let maps: Vec<(String, Vec<ModInfo>)> = maps.iter().map(|field| (field.map.clone(), mods.map_or_else(Vec::new, |mods| field.packs(mods)))).collect();
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("launcher worlds".into()).spawn(move || {
            let _ = tx.send(make_worlds(&root, &maps, ta_vfs::builtin_dir().as_deref(), &cache));
        });
        match spawned {
            Ok(_) => self.job = Some(rx),
            Err(e) => log::warn!("the worlds' pictures: {e}"),
        }
    }

    /// Takes in the pictures once made; true when they came.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let Some(rx) = &self.job else { return false };
        match rx.try_recv() {
            Ok(made) => {
                self.job = None;
                // (Mipmapped: they are shown far smaller than they are drawn.)
                let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                self.pictures = made.into_iter().map(|(map, image)| {
                    let texture = ctx.load_texture(format!("launcher-world-{map}"), image, options);
                    (map, texture)
                }).collect();
                true
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                true
            }
        }
    }

    /// Still making the pictures.
    pub fn loading(&self) -> bool {
        self.job.is_some()
    }
}

/// The map of the day as the Play page offers it for a quick battle: its name at once, and its
/// picture, whole, once it is drawn.
#[derive(Default)]
pub struct Day {
    /// TA Reborn's map for a day (and a newcomer, or not), as last looked up: again only on another day.
    looked_up: Option<((u64, bool), Option<String>)>,
    /// Its name; none without an install to play it with, or without TA Reborn's maps.
    pub map: Option<String>,
    worlds: Worlds,
}

impl Day {
    /// Whether it is known which map it is (or that there is none).
    pub fn known(&self) -> bool {
        self.looked_up.is_some()
    }

    /// The map of the day `today` (days since 1970) for the install at `root`, drawn once there is
    /// a `cache` to keep its picture in. `banner`, what the banner shows: the day's map there is
    /// the day's here (it passes over a world that is mostly void: [`make`]). A `newcomer`'s is one
    /// for a first battle.
    pub fn want(&mut self, root: Option<&Path>, banner: Option<&Shown>, cache: Option<PathBuf>, today: u64, newcomer: bool) {
        if self.looked_up.as_ref().is_none_or(|(day, _)| *day != (today, newcomer)) {
            self.looked_up = Some(((today, newcomer), ta_vfs::builtin_dir().and_then(|dir| map_of_the_day(&dir, today, newcomer))));
        }
        let shown = banner.filter(|shown| shown.source == Source::OfTheDay).map(|shown| &shown.map);
        let map = shown.or_else(|| self.looked_up.as_ref().and_then(|(_, map)| map.as_ref())).filter(|_| root.is_some());
        if self.map.as_ref() != map {
            self.map = map.cloned();
        }
        if let (Some(map), Some(cache)) = (&self.map, cache) {
            self.worlds.want(root, &[map.as_str()], cache);
        }
    }

    /// Takes in the picture once it is drawn; true when it came.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        self.worlds.poll(ctx)
    }

    /// Still drawing the picture.
    pub fn loading(&self) -> bool {
        self.worlds.loading()
    }

    /// The day's map whole, once it is drawn.
    pub fn picture(&self) -> Option<&TextureHandle> {
        let map = self.map.as_ref()?;
        self.worlds.pictures.iter().find(|(name, _)| name == map).map(|(_, texture)| texture)
    }
}

/// The pictures of `maps` found in the install (and TA Reborn's own maps, and those of the mods with each),
/// from the cache or drawn and kept there; those that cannot be drawn are left out.
fn make_worlds(root: &Path, maps: &[(String, Vec<ModInfo>)], builtin: Option<&Path>, cache: &Path) -> Vec<(String, ColorImage)> {
    let mut files = Files::new(root, builtin.map(Path::to_path_buf));
    let mut made = Vec::new();
    for (map, packs) in maps {
        let kept: Vec<PathBuf> = fields::stamps(builtin, map, packs).iter()
            .map(|stamp| crate::library::cache_file(cache, &format!("world|{}|{}|{stamp}|{WORLD_SIDE}|v{VERSION}", root.display(), map.to_lowercase()))).collect();
        if let Some(image) = kept.iter().find_map(|file| crate::library::read_cached(file)) {
            made.push((map.clone(), image));
            continue;
        }
        let (terrain, palette, modded) = match painted(&mut files, map, packs) {
            Ok(Some(found)) => found,
            Ok(None) => continue,
            Err(error) => {
                log::warn!("the worlds' pictures: {error:#}");
                return made;
            }
        };
        let picture = ta_render::map_preview::render(&terrain, &palette, WORLD_SIDE);
        if picture.width == 0 || picture.height == 0 {
            continue;
        }
        let image = ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.rgba);
        crate::library::write_cached(&kept[usize::from(modded)], &image);
        made.push((map.clone(), image));
    }
    made
}

/// The map `map` of `files`, or of the mods `packs`, with what it is painted in, and whether it is a mod's:
/// read whole, and let go of before it is drawn.
fn painted(files: &mut Files, map: &str, packs: &[ModInfo]) -> anyhow::Result<Option<(TntMap, Palette, bool)>> {
    let read = files.read(map, packs, |vfs, modded| Some((vfs.read_opt(&format!("maps/{map}.tnt"))?, vfs.read_opt("palettes/palette.pal")?, modded)))?;
    Ok(read.flatten().and_then(|(terrain, palette, modded)| Some((TntMap::parse(&terrain).ok()?, Palette::parse(&palette).ok()?, modded))))
}

/// The days since 1970 (the map of the day changes at midnight UTC).
pub fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

/// The map a record's title names: "Autosave · Seven Islands — 2 players" is Seven Islands. A
/// mission's record is titled by the mission, which names no map.
pub fn map_of_record(title: &str) -> Option<String> {
    let title = title.strip_prefix("Autosave · ").unwrap_or(title);
    let (map, _) = title.rsplit_once(" — ")?;
    let map = map.trim();
    (!map.is_empty() && !map.contains(['/', '\\', ':'])).then(|| map.to_string())
}

/// TA Reborn's maps for a first battle: small ones for two, on dry land.
const FIRST_BATTLES: [&str; 3] = ["Mossvale", "Sunscar Dunes", "Embergate"];

/// TA Reborn's map for `today`: its own maps in turn, a day each; a `newcomer`'s of those for a first battle.
pub fn map_of_the_day(builtin: &Path, today: u64, newcomer: bool) -> Option<String> {
    let mut maps: Vec<String> = std::fs::read_dir(builtin.join("maps")).ok()?.flatten()
        .filter_map(|entry| {
            let path = entry.path();
            path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tnt")).then(|| path.file_stem()?.to_str().map(str::to_string)).flatten()
        })
        .collect();
    if newcomer {
        maps.retain(|map| FIRST_BATTLES.iter().any(|first| first.eq_ignore_ascii_case(map)));
    }
    maps.sort_by_key(|m| m.to_lowercase());
    (!maps.is_empty()).then(|| maps[(today % maps.len() as u64) as usize].clone())
}

/// What a picture is cached by: the install, the map with its `stamp` (for one of TA Reborn's own its file's
/// size and time, for a mod's its files': an update that redraws a map draws its picture again:
/// [`fields::stamps`]), and how pictures are drawn.
fn cache_key(root: &Path, map: &str, stamp: &str) -> String {
    format!("banner|{}|{}|{stamp}|{SIDE}|v{VERSION}", root.display(), map.to_lowercase())
}

/// A built-in map's file's size and time ("" for a map of the install's, which do not change),
/// its name matched as TA's are, whatever its case.
pub(crate) fn stamp(builtin: Option<&Path>, map: &str) -> String {
    let file = builtin.and_then(|dir| std::fs::read_dir(dir.join("maps")).ok()).and_then(|entries| entries.flatten().find(|entry| {
        let path = entry.path();
        path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tnt")) && path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(map))
    }));
    file.map_or(String::new(), |entry| size_and_time(&entry.path()))
}

/// A file's size and when it was last written ("" when it is not there).
pub(crate) fn size_and_time(file: &Path) -> String {
    std::fs::metadata(file).map_or(String::new(), |meta| {
        let time = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        format!("{}@{time}", meta.len())
    })
}

/// The banner's picture: the newest battle's map, else the map of the day; read from the
/// cache when it was made before, else drawn and kept there.
fn make(root: &Path, last: Option<(String, Vec<ModInfo>)>, builtin: Option<&Path>, cache: &Path, today: u64, newcomer: bool) -> Made {
    let mut choices = Vec::new();
    // (`TA_BANNER_MAP=<map>`: that map, for captures and films.)
    if let Some(map) = std::env::var("TA_BANNER_MAP").ok().filter(|m| !m.trim().is_empty()) {
        choices.push((map.trim().to_string(), Vec::new(), Source::OfTheDay));
    }
    if let Some((map, packs)) = last {
        choices.push((map, packs, Source::LastBattle));
    }
    // (A world of asteroids is mostly void: the next day's map stands in.)
    for day in today..today + 3 {
        if let Some(map) = builtin.and_then(|dir| map_of_the_day(dir, day, newcomer)) && !choices.iter().any(|(known, ..)| *known == map) {
            choices.push((map, Vec::new(), Source::OfTheDay));
        }
    }
    // (The install's archives are opened only when a picture has to be drawn.)
    let mut files = Files::new(root, builtin.map(Path::to_path_buf));
    for (map, packs, source) in choices {
        let stamps = fields::stamps(builtin, &map, &packs);
        let kept: Vec<PathBuf> = stamps.iter().map(|stamp| crate::library::cache_file(cache, &cache_key(root, &map, stamp))).collect();
        let found = |modded: bool, image| {
            let file = crate::library::cache_file(cache, &format!("relief|{}|{}|{}|v{}", root.display(), map.to_lowercase(), stamps[usize::from(modded)], crate::relief::LOOKS));
            let land = crate::relief::Source::installed(root, builtin.map(Path::to_path_buf), &map, if modded { packs.clone() } else { Vec::new() });
            Some(Found { map: map.clone(), source, picture: Picture::new(image, map_light), kept: crate::library::read_cached(&file), file, land })
        };
        if let Some((k, image)) = kept.iter().enumerate().find_map(|(k, file)| Some((k, crate::library::read_cached(file)?))) {
            return found(k > 0, image);
        }
        // (A map found mostly void before is not drawn again to find it so.)
        if kept.iter().any(|file| file.with_extension("void").is_file()) {
            continue;
        }
        let (terrain, palette, modded) = match painted(&mut files, &map, &packs) {
            Ok(Some(read)) => read,
            Ok(None) => continue,
            Err(error) => {
                log::warn!("the banner's picture: {error:#}");
                return None;
            }
        };
        let picture = ta_render::map_preview::render(&terrain, &palette, SIDE);
        let file = &kept[usize::from(modded)];
        let Some((band, dark)) = best_band(&picture.rgba, picture.width, picture.height) else { continue };
        if dark > MOST_DARK {
            log::info!("the banner: {map} is {:.0}% void at best, passed over", dark * 100.0);
            if std::fs::create_dir_all(cache).is_ok() {
                let _ = std::fs::write(file.with_extension("void"), b"");
            }
            continue;
        }
        let [x0, y0, x1, y1] = band;
        let mut rgba = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
        for y in y0..y1 {
            rgba.extend_from_slice(&picture.rgba[(y * picture.width + x0) * 4..(y * picture.width + x1) * 4]);
        }
        let image = ColorImage::from_rgba_unmultiplied([x1 - x0, y1 - y0], &rgba);
        crate::library::write_cached(file, &image);
        return found(modded, image);
    }
    None
}

/// The band of a picture (`w` × `h` sRGB pixels) most worth a banner: [`BAND`] times as wide as
/// high where the picture is taller than that (else its whole height), placed where it shows
/// the least black void and the most variety; its pixels `[x0, y0, x1, y1]` and the share of it
/// that is void.
fn best_band(rgba: &[u8], w: usize, h: usize) -> Option<([usize; 4], f32)> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    // Along the picture's length (down a tall one, across a wide one): each line's void, and
    // its ground's brightness and that squared (the edge of a void is no variety).
    let across = w as f32 / h as f32 > BAND;
    let (length, band) = if across { (w, ((h as f32 * BAND) as usize).clamp(1, w)) } else { (h, ((w as f32 / BAND) as usize).clamp(1, h)) };
    let breadth = if across { h } else { w };
    let mut lines = vec![(0u64, 0u64, 0u64); length];
    for y in 0..h {
        for x in 0..w {
            let p = &rgba[(y * w + x) * 4..];
            let luma = (p[0] as u64 * 54 + p[1] as u64 * 183 + p[2] as u64 * 19) >> 8;
            let line = &mut lines[if across { x } else { y }];
            if luma < 28 {
                line.0 += 1;
            } else {
                line.1 += luma;
                line.2 += luma * luma;
            }
        }
    }
    let n = (band * breadth) as f64;
    let step = (band / 6).max(1);
    let mut best: Option<(f64, usize, f32)> = None;
    let mut start = 0;
    loop {
        let (dark, sum, square) = lines[start..start + band].iter().fold((0u64, 0u64, 0u64), |a, l| (a.0 + l.0, a.1 + l.1, a.2 + l.2));
        let ground = (n - dark as f64).max(1.0);
        let dark = dark as f64 / n;
        let mean = sum as f64 / ground;
        let spread = (square as f64 / ground - mean * mean).max(0.0).sqrt();
        // (Ground over void; variety over flat colour; a little less for a white-out.)
        let score = (1.0 - dark) * (0.6 + 0.4 * (spread / 48.0).min(1.0)) * if mean > 205.0 { 0.85 } else { 1.0 };
        if best.is_none_or(|(s, _, _)| score > s) {
            best = Some((score, start, dark as f32));
        }
        if start + band >= length {
            break;
        }
        start = (start + step).min(length - band);
    }
    let (_, start, dark) = best?;
    let band = if across { [start, 0, start + band, h] } else { [0, start, w, start + band] };
    Some((band, dark))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_the_install_discards_pending_banner_artwork() {
        let (send, receive) = channel();
        let mut hero = Hero { job: Some(receive), ..Default::default() };
        hero.want(None, None, &ModList::scan(Vec::new(), &[]), PathBuf::new(), 0, false);
        assert!(!hero.loading(), "a removed install must not keep its old reader active");
        let picture = Picture::new(ColorImage::filled([1, 1], Color32::GREEN), map_light);
        assert!(send.send(Some(Found { map: "Old map".into(), source: Source::LastBattle, picture, kept: None, file: PathBuf::new(), land: crate::relief::Source::installed(Path::new(""), None, "Old map", Vec::new()) })).is_err());
        assert!(!hero.poll(&egui::Context::default()));
        assert!(hero.shown.is_none());
    }

    /// The last battle's map may be one of its mods': it is drawn once and kept, found again from what was
    /// kept, and looked for again when the mods were looked through anew (a mod put back, or installed since).
    #[test]
    fn a_battle_on_a_mods_map_has_its_banner() {
        let folder = std::env::temp_dir().join(format!("ta_launcher_banner_of_a_mod_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (game, mods, cache) = (folder.join("game"), folder.join("mods"), folder.join("cache"));
        std::fs::create_dir_all(game.join("palettes")).unwrap();
        std::fs::write(game.join("palettes/palette.pal"), [90u8; 1024]).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        let look = || ModList::scan(vec![crate::modlist::ModFolder { label: "test", path: mods.clone(), exists: true }], &[]);
        let field = Field { map: "Marsh".into(), mods: vec!["gone".into(), "pack".into()] };
        let ctx = egui::Context::default();
        let mut hero = Hero::default();
        let see = |hero: &mut Hero, list: &ModList| {
            hero.want(Some(&game), Some(&field), list, cache.clone(), 0, false);
            let asked = hero.loading();
            crate::relief::tests::until("the banner", || { hero.poll(&ctx); !hero.loading() });
            asked
        };
        // (Its pack is not here: no map of the last battle's, and it is not asked for each frame.)
        let without = look();
        assert!(see(&mut hero, &without) && hero.shown.as_ref().is_none_or(|shown| shown.source != Source::LastBattle));
        assert!(!see(&mut hero, &without));
        let pack = crate::fields::tests::map_pack(&mods, "pack", &["Marsh"], true);
        let with = look();
        assert!(see(&mut hero, &with), "looked for again among the mods as they are now");
        let shown = hero.shown.as_ref().expect("the pack's map");
        assert_eq!((shown.map.as_str(), shown.source), ("Marsh", Source::LastBattle));
        assert!(!see(&mut hero, &look()), "found: no other look for mods asks for it again");
        std::fs::rename(&pack.path, folder.join("moved")).expect("held open by nobody");
        // (Kept: another start has it from the disk, as long as the mod is here to tell which map it is.)
        std::fs::rename(folder.join("moved"), &pack.path).unwrap();
        std::fs::remove_dir_all(game.join("palettes")).unwrap();
        let mut again = Hero::default();
        assert!(see(&mut again, &look()) && again.shown.is_some_and(|shown| shown.map == "Marsh"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn removing_the_install_discards_pending_world_artwork() {
        let (send, receive) = channel();
        let mut worlds = Worlds { job: Some(receive), ..Default::default() };
        worlds.want(None, &["Old map"], PathBuf::new());
        assert!(!worlds.loading());
        let image = ColorImage::filled([1, 1], Color32::GREEN);
        assert!(send.send(vec![("Old map".into(), image)]).is_err());
        assert!(!worlds.poll(&egui::Context::default()));
        assert!(worlds.pictures.is_empty());
    }

    /// The soft copy of a picture has its colours in their places and none of its detail: a
    /// chequer of small squares comes out even, and two halves of it keep to their sides; a
    /// picture smaller than a block, or none at all, has one too.
    #[test]
    fn a_pictures_soft_copy_keeps_its_colours_not_its_detail() {
        let (w, h) = (640, 248);
        let image = ColorImage::new([w, h], (0..w * h).map(|i| {
            let (x, y) = (i % w, i / w);
            if (x / 4 + y / 4) % 2 == 0 { Color32::BLACK } else if x < w / 2 { Color32::from_rgb(200, 0, 0) } else { Color32::from_rgb(0, 0, 200) }
        }).collect());
        let soft = soften(&image);
        let [sw, sh] = soft.size;
        assert_eq!([sw, sh], [160, 62]);
        let at = |x: usize, y: usize| soft.pixels[y * sw + x];
        // (All but its rim, where the squares have none beyond them to even out with.)
        for y in 8..sh - 8 {
            for (x, want) in [(12, [100, 0, 0]), (sw - 13, [0, 0, 100])] {
                let c = at(x, y);
                assert!([c.r(), c.g(), c.b()].iter().zip(want).all(|(have, want)| have.abs_diff(want) <= 2), "even at {x},{y}: {c:?}");
            }
        }
        assert!(at(sw / 2 - 6, 30).r() > 90 && at(sw / 2 + 5, 30).b() > 90, "each half on its own side of the middle");
        assert_eq!(soften(&ColorImage::filled([5, 3], Color32::WHITE)), ColorImage::filled([2, 1], Color32::WHITE), "a texel a block, the last ones too");
        assert_eq!(Picture::new(ColorImage::new([0, 0], Vec::new()), map_light).soft.size, [1, 1]);
    }

    /// The banner's words read over any place of any picture (small ones too: a contrast of 4.5),
    /// and only what is too bright for them is dimmed for it: a dark place is as it was but for
    /// the calm all of it has, a brighter one is never the darker of two, and none loses its hue.
    #[test]
    fn the_words_read_over_every_place_of_a_picture() {
        let words = |behind: Color32| ta_ui::theme::contrast(crate::theme::TEXT, behind);
        let most = most_behind_words();
        assert!((4.6..5.0).contains(&words(brightest_behind_words())), "{}", words(brightest_behind_words()));
        for (r, g, b) in (0..=255u8).step_by(15).flat_map(|r| (0..=255u8).step_by(15).flat_map(move |g| (0..=255u8).step_by(15).map(move |b| (r, g, b)))) {
            let behind = toned(Color32::from_rgb(r, g, b), most);
            assert!(words(behind) >= 4.5, "{r},{g},{b}: {behind:?} {}", words(behind));
        }
        let greys: Vec<u8> = (0..=255u8).map(|grey| toned(Color32::from_gray(grey), most).r()).collect();
        assert!(greys.is_sorted() && greys[255] > greys[120] && greys[120] > greys[60], "{greys:?}");
        let calm = |grey: u8| {
            let light = CALM * Rgba::from(Color32::from_gray(grey)).r();
            Color32::from(Rgba::from_rgb(light, light, light))
        };
        assert!(greys[50].abs_diff(calm(50).r()) <= 4, "a dark place is left alone: {} for {:?}", greys[50], calm(50));
        // (A sea stays a sea, however white the shore beside it.)
        let sea = toned(Color32::from_rgb(30, 70, 150), most);
        assert!(sea.b() > 100 && sea.b() > 3 * sea.r(), "{sea:?}");
        let sand = toned(Color32::from_rgb(240, 200, 120), most);
        assert!(sand.r() > sand.g() && sand.g() > sand.b(), "{sand:?}");
    }

    /// A map is shown a little warm, a bright world dimmed: sand in its own gold, a snowfield
    /// (bright, and next to no colour) in the blue of evening. The player's photo as they took it,
    /// but for a white-out.
    #[test]
    fn a_bright_world_is_dimmed_and_a_snowfield_lies_in_evening_light() {
        let [forest, snow, sand] = [[0.3, 0.38, 0.2], [0.89, 0.91, 0.95], [0.84, 0.7, 0.46]].map(map_light);
        assert!(forest.g() > 225 && forest.r() > forest.b(), "as painted, a little warm: {forest:?}");
        assert!(snow.b() > snow.r() + 20 && snow.b() < 160, "{snow:?}");
        assert!(sand.r() > sand.b() && (140..200).contains(&sand.r()), "{sand:?}");
        // (A grey world that is no brighter than the rest, a metal one, is not taken for snow.)
        assert_eq!(map_light([0.36, 0.36, 0.37]), forest);
        assert_eq!(photo_light([0.3, 0.38, 0.2]), Color32::WHITE);
        assert!((185..240).contains(&photo_light([0.89, 0.91, 0.95]).r()));
        // (Nothing at all, a texture not there: no more than its light.)
        assert_eq!(map_light([0.0; 3]), forest);
    }

    /// The day's map on the Play page: TA Reborn's for the day, or the one the banner shows as the
    /// day's (it passes over a void world), never the banner's last battle; none without an
    /// install to play it with; drawn only once there is somewhere to keep its picture.
    #[test]
    fn the_days_map_is_the_banners_where_the_banner_shows_it() {
        let ctx = egui::Context::default();
        let root = Path::new("C:/Games/TA");
        let shown = |map: &str, source| Shown { map: map.into(), source, picture: Picture::new(ColorImage::filled([1, 1], Color32::GREEN), map_light).load(&ctx, "test"), kept: None, file: None, land: crate::relief::Source::installed(root, None, map, Vec::new()), since: 0.0 };
        let mut day = Day { looked_up: Some(((7, false), Some("Sapphire Reach".into()))), ..Default::default() };
        day.want(Some(root), None, None, 7, false);
        assert_eq!(day.map.as_deref(), Some("Sapphire Reach"));
        day.want(Some(root), Some(&shown("Coast To Coast", Source::LastBattle)), None, 7, false);
        assert_eq!(day.map.as_deref(), Some("Sapphire Reach"), "the last battle's map is not the day's");
        day.want(Some(root), Some(&shown("Highland Rift", Source::OfTheDay)), None, 7, false);
        assert_eq!(day.map.as_deref(), Some("Highland Rift"));
        assert!(!day.loading() && day.picture().is_none());
        day.want(None, None, None, 7, false);
        assert_eq!(day.map, None, "no install, no battle");
    }

    #[test]
    fn a_records_title_names_its_map() {
        assert_eq!(map_of_record("Seven Islands — 2 players").as_deref(), Some("Seven Islands"));
        assert_eq!(map_of_record("Autosave · Coast To Coast — 4 players").as_deref(), Some("Coast To Coast"));
        // (A name with a dash of its own keeps it: the players come after the last.)
        assert_eq!(map_of_record("Dark — Side — 2 players").as_deref(), Some("Dark — Side"));
        assert_eq!(map_of_record("Gather the Army"), None, "a mission names no map");
        assert_eq!(map_of_record(" — 2 players"), None);
        assert_eq!(map_of_record("../x — 2 players"), None, "never a path");
    }

    #[test]
    fn the_banner_shows_the_ground_not_the_void() {
        // A square picture: void above, painted ground (striped) below.
        let (w, h) = (260, 260);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let v = if y < 150 { 4 } else if (x / 7 + y / 5) % 2 == 0 { 90 } else { 170 };
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let ([x0, y0, x1, y1], dark) = best_band(&rgba, w, h).unwrap();
        assert_eq!((x0, x1), (0, w), "the whole width of a square map");
        assert_eq!(y1 - y0, (w as f32 / BAND) as usize);
        assert!(y0 >= 150 && dark < 0.01, "the band on the ground: {y0}..{y1}, {dark}");
        // A wide picture: a band across it, its full height.
        let (w, h) = (400, 100);
        let rgba = vec![120u8; w * h * 4];
        let ([x0, y0, x1, y1], _) = best_band(&rgba, w, h).unwrap();
        assert_eq!((y0, y1, x1 - x0), (0, h, 260));
        // All void: said so.
        assert!(best_band(&vec![0u8; 64 * 64 * 4], 64, 64).unwrap().1 > 0.99);
        assert!(best_band(&[], 0, 0).is_none());
    }

    /// A built-in map redrawn by an update is drawn again: its picture's key follows the file.
    #[test]
    fn a_redrawn_built_in_map_is_pictured_anew() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_banner_stamp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::write(dir.join("maps/Sapphire Reach.tnt"), b"first").unwrap();
        let root = Path::new("C:/Games/TA");
        let key = |map: &str, builtin: Option<&Path>| cache_key(root, map, &stamp(builtin, map));
        let before = key("Sapphire Reach", Some(&dir));
        assert_eq!(before, key("SAPPHIRE REACH", Some(&dir)), "as the scenes name it, the same picture");
        std::fs::write(dir.join("maps/Sapphire Reach.tnt"), b"redrawn, longer").unwrap();
        assert_ne!(before, key("Sapphire Reach", Some(&dir)));
        // (A map of the install's has no stamp: its key stands.)
        assert_eq!(key("Coast To Coast", Some(&dir)), key("Coast To Coast", None));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_map_of_the_day_turns_over_daily_through_every_map() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_banner_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        for name in ["Bravo.tnt", "alpha.tnt", "Charlie.TNT", "notes.txt"] {
            std::fs::write(dir.join("maps").join(name), b"").unwrap();
        }
        let days: Vec<String> = (0..4).map(|day| map_of_the_day(&dir, 300 + day, false).unwrap()).collect();
        assert_eq!(days, ["alpha", "Bravo", "Charlie", "alpha"]);
        assert_eq!(map_of_the_day(&dir.join("missing"), 1, false), None);
        assert_eq!(map_of_the_day(&dir, 1, true), None, "none of these is for a first battle");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A newcomer's map of the day is one for a first battle: each of them is there, and for two.
    #[test]
    fn a_newcomers_map_of_the_day_suits_a_first_battle() {
        let Some(dir) = ta_vfs::builtin_dir() else { return };
        let mut days: Vec<String> = (0..FIRST_BATTLES.len() as u64).map(|day| map_of_the_day(&dir, 300 + day, true).unwrap()).collect();
        days.sort();
        let mut all = FIRST_BATTLES.map(str::to_string);
        all.sort();
        assert_eq!(days, all, "each in its turn");
        for map in FIRST_BATTLES {
            let about = std::fs::read_to_string(dir.join("maps").join(format!("{map}.ota"))).unwrap();
            assert!(about.contains("numplayers=2;"), "{map}");
        }
    }
}
