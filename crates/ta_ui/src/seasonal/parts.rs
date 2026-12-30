//! What the seasons hang on the steelwork: snow, ice and lamps on their cable, a wreath, cloth pennants and foil, pumpkins,
//! candles and webs, and the logo in each season's dress. Original parts, modelled and lit as the steelwork itself is by
//! `tools/look/seasons.py`, packed by `tools/look/pack.py --season` into `crates/ta_ui/seasons/`.
//!
//! As that ([`crate::steel`]) they are made for each display at its own pixels, at the size they hang at, and put up one to
//! one. What their lamps throw on the wall and on each other is a picture of its own, light that is added to what is there:
//! a lamp burns as brightly as it is told to ([`Hung::put`]).
//!
//! Only a season that is on is read, on a thread of its own; there is nothing of it before that has come ([`Hung::new`] is
//! none), and it asks for a frame when it has.
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2, pos2, vec2};

use super::Celebration;
use crate::steel;

/// A picture as it is packed: its colours a JPEG, what it hides of what is behind it a PNG, what its lamps add a JPEG over
/// black.
struct Files {
    colours: &'static [u8],
    cover: &'static [u8],
    light: &'static [u8],
}

macro_rules! files {
    ($name:literal) => {
        Files {
            colours: include_bytes!(concat!("../../seasons/", $name, ".jpg")),
            cover: include_bytes!(concat!("../../seasons/", $name, "_cover.png")),
            light: include_bytes!(concat!("../../seasons/", $name, "_light.jpg")),
        }
    };
}

/// A season's parts, and the table of them.
fn sheet_files(season: Celebration) -> (Files, &'static str) {
    match season {
        Celebration::Christmas => (files!("christmas"), include_str!("../../seasons/christmas.txt")),
        Celebration::NewYear => (files!("newyear"), include_str!("../../seasons/newyear.txt")),
        Celebration::Halloween => (files!("halloween"), include_str!("../../seasons/halloween.txt")),
    }
}

/// Which of the logo's two cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut { Flat, Great }

fn logo_files(season: Celebration, cut: Cut) -> Files {
    match (season, cut) {
        (Celebration::Christmas, Cut::Flat) => files!("flat_christmas"),
        (Celebration::NewYear, Cut::Flat) => files!("flat_newyear"),
        (Celebration::Halloween, Cut::Flat) => files!("flat_halloween"),
        (Celebration::Christmas, Cut::Great) => files!("great_christmas"),
        (Celebration::NewYear, Cut::Great) => files!("great_newyear"),
        (Celebration::Halloween, Cut::Great) => files!("great_halloween"),
    }
}

/// Texels, a row after the other: their colours multiplied by how much they cover; or light, which covers nothing.
struct Texels { wide: usize, high: usize, of: Vec<[u8; 4]> }

impl Texels {
    fn dress(files: &Files) -> Texels {
        let colours = image::load_from_memory_with_format(files.colours, image::ImageFormat::Jpeg).expect("a season's colours").into_rgb8();
        let cover = image::load_from_memory_with_format(files.cover, image::ImageFormat::Png).expect("a season's cover").into_luma8();
        assert_eq!(colours.dimensions(), cover.dimensions());
        let of = colours.pixels().zip(cover.pixels()).map(|(colour, cover)| {
            let cover = cover.0[0];
            let [r, g, b] = colour.0.map(|v| ((u16::from(v) * u16::from(cover) + 127) / 255) as u8);
            [r, g, b, cover]
        }).collect();
        Texels { wide: colours.width() as usize, high: colours.height() as usize, of }
    }

    fn light(files: &Files) -> Texels {
        let light = image::load_from_memory_with_format(files.light, image::ImageFormat::Jpeg).expect("a season's light").into_rgb8();
        Texels { wide: light.width() as usize, high: light.height() as usize, of: light.pixels().map(|p| [p.0[0], p.0[1], p.0[2], 0]).collect() }
    }

    /// Pixels each made from what they take of these: across and down as [`steel::taps`] has them.
    fn made(&self, across: &[(usize, Vec<f32>)], down: &[(usize, Vec<f32>)]) -> Vec<Color32> {
        let (left, right) = across.iter().fold((usize::MAX, 0), |(left, right), (first, shares)| (left.min(*first), right.max(first + shares.len())));
        if left >= right { return vec![Color32::TRANSPARENT; across.len() * down.len()]; }
        let mut row = vec![[0f32; 4]; right - left];
        let mut pixels = Vec::with_capacity(across.len() * down.len());
        for (first, shares) in down {
            row.fill([0.0; 4]);
            for (k, share) in shares.iter().enumerate() {
                for (sum, texel) in row.iter_mut().zip(&self.of[(first + k) * self.wide + left..][..right - left]) {
                    for c in 0..4 { sum[c] += f32::from(texel[c]) * share; }
                }
            }
            for (first, shares) in across {
                let mut sum = [0f32; 4];
                for (texel, share) in row[first - left..].iter().zip(shares) {
                    for c in 0..4 { sum[c] += texel[c] * share; }
                }
                let [r, g, b, a] = sum.map(|v| (v + 0.5) as u8);
                pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
            }
        }
        pixels
    }

    /// All of it at another size.
    fn at(&self, [wide, high]: [usize; 2]) -> ColorImage {
        let taps = |pixels: usize, of: usize| steel::taps(0.0, 0, pixels as i32, of as f32 / pixels as f32, 0, of);
        ColorImage::new([wide, high], self.made(&taps(wide, self.wide), &taps(high, self.high)))
    }
}

/// A part as the table lists it: its cell in the picture and its anchor in the cell, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cell { at: Pos2, size: Vec2, anchor: Vec2 }

/// What a season's parts are made from.
struct Master { scale: f32, dress: Texels, light: Texels, cells: Vec<(&'static str, Cell)> }

/// The part that goes on where it ends: one of it goes into the next without a seam.
const TILE: &str = "bank";

fn cells(table: &'static str) -> (f32, Vec<(&'static str, Cell)>) {
    let mut scale = 4.0;
    let mut cells = Vec::new();
    for line in table.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let (name, words) = line.split_once(' ').expect("a season's table: a name and its numbers");
        let numbers: Vec<f32> = words.split(' ').map(|word| word.parse().expect("a season's table: a number")).collect();
        match numbers[..] {
            [of] if name == "scale" => scale = of,
            [x, y, w, h, ax, ay] => cells.push((name, Cell { at: pos2(x, y), size: vec2(w, h), anchor: vec2(ax, ay) })),
            _ => panic!("a season's table: not to be read: {line}"),
        }
    }
    (scale, cells)
}

impl Master {
    /// A season's, read once for all that are made at the same time and let go after them.
    fn of(season: Celebration) -> Arc<Master> {
        static READ: [Mutex<Weak<Master>>; 3] = [const { Mutex::new(Weak::new()) }; 3];
        let mut read = READ[season as usize].lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(master) = read.upgrade() { return master; }
        let (files, table) = sheet_files(season);
        let (scale, cells) = cells(table);
        let master = Arc::new(Master { scale, dress: Texels::dress(&files), light: Texels::light(&files), cells });
        *read = Arc::downgrade(&master);
        master
    }

    /// Whether anything of a cell burns.
    fn burns(&self, cell: &Cell) -> bool {
        let area = |at: f32| (at * self.scale) as usize;
        (area(cell.at.y)..area(cell.at.y + cell.size.y)).any(|y| self.light.of[y * self.light.wide..][area(cell.at.x)..area(cell.at.x + cell.size.x)].iter().any(|[r, g, b, _]| *r.max(g).max(b) > 12))
    }
}

/// Where a part is in a sheet: its cell's upper left pixel, how many it reaches from its anchor (left, up, right, down); and
/// where its light is, where it burns.
#[derive(Clone, Copy, Debug, Default)]
struct Place { at: [i32; 2], reach: [i32; 4], light: Option<[i32; 2]> }

impl Place {
    fn size(&self) -> [i32; 2] { [self.reach[0] + self.reach[2], self.reach[1] + self.reach[3]] }
}

/// A soft round spot in every sheet, this many pixels across: a flake, a light a long way off.
const SPOT: i32 = 48;

/// A season's parts at so many pixels a point.
fn sheet(master: &Master, k: f32) -> (ColorImage, Vec<(&'static str, Place)>, [i32; 2]) {
    use rayon::prelude::*;
    let mut places: Vec<(&'static str, Place)> = master.cells.iter().map(|(name, cell)| {
        let past = cell.size - cell.anchor;
        let mut reach = [cell.anchor.x, cell.anchor.y, past.x, past.y].map(|points| (points * k - 1e-3).ceil().max(0.0) as i32);
        if *name == TILE { reach = [0, reach[1], (cell.size.x * k).round() as i32, reach[3]]; }
        (*name, Place { at: [0; 2], reach, light: None })
    }).collect();
    let burns: Vec<bool> = master.cells.par_iter().map(|(_, cell)| master.burns(cell)).collect();
    // On shelves, the tallest first, a clear pixel round each: the soft spot, the parts, the light of those that burn.
    let mut order: Vec<(usize, bool)> = (0..places.len()).flat_map(|i| [Some((i, false)), burns[i].then_some((i, true))]).flatten().collect();
    order.sort_by_key(|&(i, light)| (std::cmp::Reverse(places[i].1.size()[1]), light, i));
    let widest = places.iter().map(|(_, place)| place.size()[0] + 2).max().unwrap_or(0);
    let area: i32 = order.iter().map(|&(i, _)| { let [w, h] = places[i].1.size(); (w + 2) * (h + 2) }).sum();
    let width = ((area as f32 * 1.1).sqrt() as i32).max(widest).max(256);
    let spot = [1, 1];
    let (mut x, mut y, mut shelf) = (SPOT + 2, 0, SPOT + 2);
    for (i, light) in order {
        let [w, h] = places[i].1.size();
        if x + w + 2 > width { (x, y, shelf) = (0, y + shelf, 0); }
        let at = [x + 1, y + 1];
        if light { places[i].1.light = Some(at); } else { places[i].1.at = at; }
        (x, shelf) = (x + w + 2, shelf.max(h + 2));
    }
    let height = y + shelf;
    let mut image = ColorImage::filled([width as usize, height as usize], Color32::TRANSPARENT);
    let made: Vec<[Option<Vec<Color32>>; 2]> = places.par_iter().zip(&master.cells).map(|((name, place), (_, cell))| {
        let step = |pixels: i32, points: f32| if *name == TILE { points * master.scale / pixels.max(1) as f32 } else { master.scale / k };
        let [w, _] = place.size();
        let side = |from: f32, long: f32, anchor: f32, lo: i32, hi: i32, step: f32| {
            let first = (from * master.scale).round() as usize;
            steel::taps((from + anchor) * master.scale, -lo, hi, step, first, first + (long * master.scale).round() as usize)
        };
        let across = side(cell.at.x, cell.size.x, if *name == TILE { 0.0 } else { cell.anchor.x }, place.reach[0], place.reach[2], step(w, cell.size.x));
        let down = side(cell.at.y, cell.size.y, cell.anchor.y, place.reach[1], place.reach[3], master.scale / k);
        [Some(master.dress.made(&across, &down)), place.light.map(|_| master.light.made(&across, &down))]
    }).collect();
    for ((name, place), pictures) in places.iter().zip(made) {
        let [w, h] = place.size().map(|side| side as usize);
        for (at, pixels) in [Some(place.at), place.light].into_iter().zip(pictures) {
            let (Some([x, y]), Some(pixels)) = (at, pixels) else { continue };
            for (j, row) in pixels.chunks_exact(w.max(1)).enumerate() {
                let from = (y as usize + j) * width as usize + x as usize;
                image.pixels[from..from + w].copy_from_slice(row);
                // (Past a tile's ends, its other end: there is no seam where it goes into the next.)
                if *name == TILE { (image.pixels[from - 1], image.pixels[from + w]) = (row[w - 1], row[0]); }
            }
            debug_assert_eq!(pixels.len(), w * h);
        }
    }
    for j in 0..SPOT {
        for i in 0..SPOT {
            let far = (vec2(i as f32, j as f32) - Vec2::splat((SPOT - 1) as f32 / 2.0)).length() / (SPOT as f32 / 2.0);
            let much = (-far * far * 3.4).exp() * (1.0 - far.powi(4)).max(0.0);
            image.pixels[((j + spot[1]) * width + i + spot[0]) as usize] = Color32::from_white_alpha((much * 255.0) as u8);
        }
    }
    (image, places, spot)
}

// ---- What a context has of them --------------------------------------------------------------

/// A picture there is to be: a season's parts at so many pixels a point (in 64ths), or the logo in its dress so many across
/// and down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted { Sheet(Celebration, u32), Logo(Celebration, Cut, [usize; 2]) }

impl Wanted {
    /// Whether the one may stand in for the other until that is made.
    fn like(self, other: Wanted) -> bool {
        match (self, other) {
            (Wanted::Sheet(a, _), Wanted::Sheet(b, _)) => a == b,
            (Wanted::Logo(a, cut, _), Wanted::Logo(b, other, _)) => (a, cut) == (b, other),
            _ => false,
        }
    }
}

/// What a thread has made of it.
enum Picture { Sheet(ColorImage, Vec<(&'static str, Place)>, [i32; 2]), Logo([ColorImage; 2]) }

fn picture(wanted: Wanted) -> Picture {
    match wanted {
        Wanted::Sheet(season, k) => {
            let (image, places, spot) = sheet(&Master::of(season), k as f32 / 64.0);
            Picture::Sheet(image, places, spot)
        }
        Wanted::Logo(season, cut, size) => {
            let files = logo_files(season, cut);
            let (dress, light) = rayon::join(|| Texels::dress(&files).at(size), || Texels::light(&files).at(size));
            Picture::Logo([dress, light])
        }
    }
}

/// A sheet's texture, or a logo's dress and its light.
enum Made {
    Sheet { texture: TextureHandle, k: f32, size: Vec2, places: Vec<(&'static str, Place)>, spot: [i32; 2] },
    Logo([TextureHandle; 2]),
}

/// A picture there is: when it came up where there was none of it before (long ago, once it is up), and in which pass it was
/// last wanted.
struct There { of: Wanted, made: Arc<Made>, came: f64, last: u64 }

#[derive(Default)]
struct Kept {
    made: Vec<There>,
    coming: Vec<(Wanted, Receiver<Picture>)>,
    /// Whether it lends the logo's dress ([`lend`]), and what that is made of.
    lends: bool,
    lent: Option<(Wanted, [Arc<ColorImage>; 2])>,
}

/// `ctx` keeps what the logo's dress is made of, for another context to have it from it ([`borrow`]).
pub fn lend(ctx: &Context) { held(&kept(ctx)).lends = true; }

/// The logo's dress as `from` has it ([`lend`]), for `to` to put on it from its next frame on, as [`crate::logo::borrow`] has
/// the logo.
pub fn borrow(from: &Context, to: &Context) {
    let lent = held(&kept(from)).lent.clone();
    let Some((wanted, images)) = lent else { return };
    let made = Arc::new(dress(to, images.map(egui::ImageData::Color)));
    held(&kept(to)).made.push(There { of: wanted, made, came: f64::NEG_INFINITY, last: to.cumulative_pass_nr() });
}

/// The logo's dress and its light, as textures of `ctx`.
fn dress(ctx: &Context, [dress, light]: [egui::ImageData; 2]) -> Made {
    Made::Logo([ctx.load_texture("the season's logo", dress, TextureOptions::LINEAR), ctx.load_texture("the season's logo's lamps", light, TextureOptions::LINEAR)])
}

/// For how many passes a picture nobody wants is kept.
const PASSES: u64 = 240;
/// How long what hangs where nothing did takes to come up (seconds): its picture may be made a moment after the wall is seen.
const COMES_UP: f64 = 0.3;

fn kept(ctx: &Context) -> Arc<Mutex<Kept>> { ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Kept>>>(Id::new("ta_ui::seasonal::parts")).clone()) }

fn held(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> { kept.lock().unwrap_or_else(PoisonError::into_inner) }

/// What is `wanted`, or what stands in for it while it is made: the same at another size; and how much of it is there (0 to
/// 1). None as long as there is nothing.
fn get(ctx: &Context, wanted: Wanted) -> Option<(Arc<Made>, f32)> {
    let (place, pass) = (kept(ctx), ctx.cumulative_pass_nr());
    let come: Vec<(Wanted, Picture)> = {
        let mut kept = held(&place);
        let mut come = Vec::new();
        kept.coming.retain(|(wanted, coming)| match coming.try_recv() {
            Ok(picture) => { come.push((*wanted, picture)); false }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        come
    };
    // (egui is locked while a texture is made: not with ours held.)
    let (now, still, mut to_lend) = (ctx.input(|i| i.time), crate::motion::still(ctx), None);
    let new: Vec<(Wanted, Arc<Made>)> = come.into_iter().map(|(wanted, picture)| {
        let made = match picture {
            Picture::Sheet(image, places, spot) => {
                let size = vec2(image.size[0] as f32, image.size[1] as f32);
                let k = if let Wanted::Sheet(_, k) = wanted { k as f32 / 64.0 } else { 1.0 };
                Made::Sheet { texture: ctx.load_texture("the season", image, TextureOptions::LINEAR), k, size, places, spot }
            }
            Picture::Logo(images) => {
                let images = images.map(Arc::new);
                to_lend = Some((wanted, images.clone()));
                dress(ctx, images.map(egui::ImageData::Color))
            }
        };
        (wanted, Arc::new(made))
    }).collect();
    let mut kept = held(&place);
    if kept.lends && to_lend.is_some() { kept.lent = to_lend; }
    if !new.is_empty() {
        kept.made.retain(|there| there.last + PASSES > pass);
        // (What another of its kind stood in for is there at once.)
        let new: Vec<There> = new.into_iter().map(|(of, made)| {
            let stood_in = kept.made.iter().filter(|there| there.of.like(of)).map(|there| there.came).min_by(f64::total_cmp);
            There { of, made, came: stood_in.unwrap_or(now), last: pass }
        }).collect();
        // (A logo at another size takes the place of the one before; parts hang at several at once.)
        kept.made.retain(|old| !new.iter().any(|new| matches!(new.of, Wanted::Logo(..)) && new.of.like(old.of)));
        kept.made.extend(new);
    }
    let up = |there: &mut There| {
        there.last = pass;
        // (Up, it stays up, though the clock goes back: a loading screen's begins anew with every load.)
        let since = if now >= there.came { now - there.came } else { COMES_UP };
        if since >= COMES_UP { there.came = f64::NEG_INFINITY; }
        let much = if still { 1.0 } else { crate::motion::smooth((since / COMES_UP) as f32) };
        (there.made.clone(), much)
    };
    if let Some(there) = kept.made.iter_mut().find(|there| there.of == wanted) { return Some(up(there)); }
    // (One size of a logo after the other, as a window is drawn larger.)
    let busy = kept.coming.iter().any(|(coming, _)| *coming == wanted || matches!(wanted, Wanted::Logo(..)) && coming.like(wanted));
    if !busy {
        let (tx, rx) = channel();
        let waiting = ctx.clone();
        let making = std::thread::Builder::new().name("season".into()).spawn(move || {
            let _ = tx.send(picture(wanted));
            waiting.request_repaint();
        });
        match making {
            Ok(_) => kept.coming.push((wanted, rx)),
            Err(error) => log::warn!("the season's pictures: {error}"),
        }
    }
    let nearest = |wanted: Wanted, there: Wanted| match (wanted, there) { (Wanted::Sheet(_, a), Wanted::Sheet(_, b)) => a.abs_diff(b), _ => 0 };
    kept.made.iter_mut().filter(|there| there.of.like(wanted)).min_by_key(|there| nearest(wanted, there.of)).map(up)
}

/// Whether nothing of a season is being made for `ctx` (for captures and tests).
pub(super) fn idle(ctx: &Context) -> bool { held(&kept(ctx)).coming.is_empty() }

/// Where in a part's cell there is something solid of it to be seen, from its anchor: neither its shadow nor what its lamps
/// throw.
fn solid(season: Celebration) -> &'static [(&'static str, Rect)] {
    static OF: [std::sync::OnceLock<Vec<(&'static str, Rect)>>; 3] = [const { std::sync::OnceLock::new() }; 3];
    OF[season as usize].get_or_init(|| {
        let master = Master::of(season);
        master.cells.iter().map(|(name, cell)| {
            let texel = |at: f32| (at * master.scale) as usize;
            let mut seen = Rect::NOTHING;
            for y in texel(cell.at.y)..texel(cell.at.y + cell.size.y) {
                let row = &master.dress.of[y * master.dress.wide..][texel(cell.at.x)..texel(cell.at.x + cell.size.x)];
                // (A shadow is black, and never all of it there.)
                let there = |[r, g, b, a]: &[u8; 4]| *a > 150 && (*r.max(g).max(b) > 26 || *a > 240);
                if let (Some(first), Some(last)) = (row.iter().position(there), row.iter().rposition(there)) {
                    let y = (y as f32 + 0.5) / master.scale - cell.at.y - cell.anchor.y;
                    for x in [first, last] { seen.extend_with(pos2((x as f32 + 0.5) / master.scale - cell.anchor.x, y)); }
                }
            }
            (*name, seen)
        }).collect()
    })
}

/// What `mesh` shows of the season's parts that `ctx` has, each by its name, and where there is something solid of it: for
/// tests of a page, none of whose words may lie under any. (What is in the air is behind the page: not told.)
pub(super) fn hangs(ctx: &Context, mesh: &Mesh) -> Vec<(&'static str, Rect)> {
    let of = held(&kept(ctx)).made.iter().find_map(|there| match (&there.of, &*there.made) {
        (Wanted::Sheet(season, _), Made::Sheet { texture, .. }) if texture.id() == mesh.texture_id => Some((*season, there.made.clone())),
        _ => None,
    });
    let Some((season, made)) = of else { return Vec::new() };
    let Made::Sheet { size, places, k, .. } = &*made else { return Vec::new() };
    let mut found: Vec<(&'static str, Rect)> = Vec::new();
    for corners in mesh.indices.chunks_exact(3).map(|face| [0, 1, 2].map(|i| mesh.vertices[face[i] as usize])) {
        if corners.iter().all(|corner| corner.color == Color32::TRANSPARENT) { continue; }
        let [a, b, c] = corners.map(|corner| (corner.uv.to_vec2() * *size).to_pos2());
        let within = Rect::from_points(&[a, b, c]);
        let part = places.iter().find(|(name, place)| {
            let [x, y] = place.at.map(|side| side as f32);
            let [w, h] = place.size().map(|side| side as f32);
            !name.starts_with("bat_") && Rect::from_min_size(pos2(x, y), vec2(w, h)).contains(within.center())
        });
        let Some((name, place)) = part else { continue };
        let anchor = pos2((place.at[0] + place.reach[0]) as f32, (place.at[1] + place.reach[1]) as f32);
        let Some((_, solid)) = solid(season).iter().find(|(other, _)| other == name) else { continue };
        let seen = Rect::from_min_max(anchor + solid.min.to_vec2() * *k, anchor + solid.max.to_vec2() * *k).intersect(within);
        if !seen.is_positive() { continue; }
        // (Each place in the sheet where the face has it on the page.)
        let (u, v) = (b - a, c - a);
        let whole = u.x * v.y - u.y * v.x;
        if whole.abs() < 1e-6 { continue; }
        let on = |at: Pos2| {
            let to = at - a;
            let (s, t) = ((to.x * v.y - to.y * v.x) / whole, (u.x * to.y - u.y * to.x) / whole);
            corners[0].pos + (corners[1].pos - corners[0].pos) * s + (corners[2].pos - corners[0].pos) * t
        };
        let place = Rect::from_points(&[seen.left_top(), seen.right_top(), seen.left_bottom(), seen.right_bottom()].map(on));
        // (Its other half says the same.)
        if !found.last().is_some_and(|(last, at)| last == name && (at.min - place.min).length() + (at.max - place.max).length() < 1.0) { found.push((name, place)); }
    }
    found
}

/// The logo's cuts that are among `shapes` in a season's dress, any of it to be seen.
#[cfg(test)]
pub(crate) fn dressed(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) -> Vec<Cut> {
    let kept = kept(ctx);
    let kept = held(&kept);
    let logos = kept.made.iter().filter_map(|there| if let (Wanted::Logo(_, cut, _), Made::Logo([dress, _])) = (there.of, &*there.made) { Some((cut, dress.id())) } else { None });
    logos.filter(|(_, id)| shapes.iter().any(|clipped| matches!(&clipped.shape, Shape::Mesh(mesh) if mesh.texture_id == *id && mesh.vertices.iter().any(|v| v.color.a() > 0)))).map(|(cut, _)| cut).collect()
}

/// Whether `shape` is of a season's parts, or of what is in its air.
#[cfg(test)]
pub(crate) fn of_a_season(ctx: &Context, shape: &Shape) -> bool {
    matches!(shape, Shape::Mesh(mesh) if held(&kept(ctx)).made.iter().any(|there| matches!(&*there.made, Made::Sheet { texture, .. } if texture.id() == mesh.texture_id)))
}

// ---- Putting them up -------------------------------------------------------------------------

/// Parts going up at one size, the light of their lamps over all of them: one mesh.
pub(super) struct Hung {
    made: Arc<Made>,
    /// How much of them is there.
    there: f32,
    ppp: f32,
    /// How large they hang: 1 as they were modelled, on a conduit of weight 1.
    pub size: f32,
    dress: Mesh,
    light: Mesh,
}

impl Hung {
    /// Nothing up yet, of `season`'s parts at `size`; none as long as they are not made.
    pub fn new(ctx: &Context, season: Celebration, size: f32) -> Option<Hung> {
        let ppp = ctx.pixels_per_point();
        let (made, there) = get(ctx, Wanted::Sheet(season, (ppp * size.clamp(0.1, 8.0) * 64.0).round().max(1.0) as u32))?;
        let Made::Sheet { texture, .. } = &*made else { return None };
        let id = texture.id();
        if there < 1.0 { ctx.request_repaint(); }
        Some(Hung { ppp, size, there, dress: Mesh::with_texture(id), light: Mesh::with_texture(id), made })
    }

    fn sheet(&self) -> (f32, Vec2, &[(&'static str, Place)], [i32; 2]) {
        let Made::Sheet { k, size, places, spot, .. } = &*self.made else { unreachable!("a sheet's parts") };
        (*k, *size, places, *spot)
    }

    fn place(&self, part: &str) -> Option<Place> {
        let place = self.sheet().2.iter().find(|(name, _)| *name == part).map(|(_, place)| *place);
        debug_assert!(place.is_some(), "no {part} among the season's parts");
        place
    }

    fn quad(mesh: &mut Mesh, corners: [Pos2; 4], [u, v, w, h]: [f32; 4], sheet: Vec2, colour: Color32) {
        let first = mesh.vertices.len() as u32;
        for (pos, (x, y)) in corners.into_iter().zip([(u, v), (u + w, v), (u, v + h), (u + w, v + h)]) {
            mesh.vertices.push(Vertex { pos, uv: pos2(x / sheet.x, y / sheet.y), color: colour });
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first + 1, first + 3, first + 2);
    }

    /// `part` with its anchor at `at`, on whole pixels, its lamps burning at `glow` (0 to 1).
    pub fn put(&mut self, part: &str, at: Pos2, glow: f32) { self.placed(part, at, 0.0, 1.0, 1.0, glow); }

    /// [`Hung::put`], turned about its anchor by `angle` (radians, clockwise), `scale` times as large, `alpha` of it there.
    pub fn placed(&mut self, part: &str, at: Pos2, angle: f32, scale: f32, alpha: f32, glow: f32) {
        let Some(place) = self.place(part) else { return };
        let (k, size, ..) = self.sheet();
        let one = self.size / k * scale;
        let [left, up, right, down] = place.reach.map(|pixels| pixels as f32 * one);
        let corners = if angle == 0.0 {
            let snap = |v: f32| (v * self.ppp).round() / self.ppp;
            let at = pos2(snap(at.x), snap(at.y));
            [at + vec2(-left, -up), at + vec2(right, -up), at + vec2(-left, down), at + vec2(right, down)]
        } else {
            let turn = egui::emath::Rot2::from_angle(angle);
            [vec2(-left, -up), vec2(right, -up), vec2(-left, down), vec2(right, down)].map(|corner| at + turn * corner)
        };
        let [w, h] = place.size().map(|side| side as f32);
        let from = |[x, y]: [i32; 2]| [x as f32, y as f32, w, h];
        Self::quad(&mut self.dress, corners, from(place.at), size, Color32::WHITE.gamma_multiply(alpha));
        if let Some(light) = place.light && glow > 0.0 {
            Self::quad(&mut self.light, corners, from(light), size, Color32::WHITE.gamma_multiply((glow * alpha).min(1.0)));
        }
    }

    /// The tile from one end of `across` to the other with its foot at `y`, over and over: as `high` at each place as that
    /// has it (1: as it was modelled).
    pub fn tiled(&mut self, across: egui::Rangef, y: f32, high: &dyn Fn(f32) -> f32) {
        let (x0, x1) = (across.min, across.max);
        let Some(place) = self.place(TILE) else { return };
        let (k, size, ..) = self.sheet();
        let one = self.size / k;
        let [w, h] = place.size().map(|side| side as f32);
        let long = w * one;
        if long <= 0.0 { return; }
        let snap = |v: f32| (v * self.ppp).round() / self.ppp;
        let (x0, y) = (snap(x0), snap(y));
        // (In pieces short enough for its height to go from one to the next.)
        const PIECES: usize = 8;
        let up = |x: f32| high(x) * place.reach[1] as f32 * one;
        let mut x = x0;
        while x < x1 {
            for i in 0..PIECES {
                let [a, b] = [i, i + 1].map(|i| w * i as f32 / PIECES as f32);
                let (left, right) = (x + a * one, x + b * one);
                if left >= x1 { break; }
                let down = y + (h - place.reach[1] as f32) * one;
                Self::quad(&mut self.dress, [pos2(left, y - up(left)), pos2(right, y - up(right)), pos2(left, down), pos2(right, down)], [place.at[0] as f32 + a, place.at[1] as f32, b - a, h], size, Color32::WHITE);
            }
            x += long;
        }
    }

    /// A soft round spot `radius` across half of it, in `colour`.
    pub fn spot(&mut self, at: Pos2, radius: f32, colour: Color32) {
        let (_, size, _, [x, y]) = self.sheet();
        let corners = [vec2(-radius, -radius), vec2(radius, -radius), vec2(-radius, radius), vec2(radius, radius)].map(|corner| at + corner);
        Self::quad(&mut self.dress, corners, [x as f32, y as f32, SPOT as f32, SPOT as f32], size, colour);
    }

    /// A shape of one colour a corner, given as triangles: what is made anew every frame, a cable or a falling scrap of foil.
    pub fn plain(&mut self, corners: &[(Pos2, Color32)], triangles: &[[u32; 3]]) {
        let (_, size, _, [x, y]) = self.sheet();
        // (The soft spot's middle: all of it there.)
        let uv = pos2((x as f32 + SPOT as f32 / 2.0) / size.x, (y as f32 + SPOT as f32 / 2.0) / size.y);
        let first = self.dress.vertices.len() as u32;
        self.dress.vertices.extend(corners.iter().map(|&(pos, color)| Vertex { pos, uv, color }));
        for [a, b, c] in triangles { self.dress.add_triangle(first + a, first + b, first + c); }
    }

    /// Hangs what there is of it, the lamps' light last.
    pub fn done(self, painter: &Painter) {
        let Hung { mut dress, light, there, .. } = self;
        let first = dress.vertices.len() as u32;
        dress.vertices.extend(light.vertices);
        dress.indices.extend(light.indices.into_iter().map(|i| i + first));
        if dress.is_empty() { return; }
        let mut painter = painter.clone();
        painter.multiply_opacity(there);
        painter.add(Shape::mesh(dress));
    }
}

/// The logo in `season`'s dress over `rect`: how much of it is there, and how brightly its lamps burn, by how far across it
/// (0 to 1). In the pictures of one as large as `made_for`. False as long as they are not made.
pub(super) fn logo(painter: &Painter, season: Celebration, cut: Cut, rect: Rect, made_for: Vec2, there: impl Fn(f32) -> f32, glow: impl Fn(f32) -> f32) -> bool {
    let ppp = painter.pixels_per_point();
    let size = [(made_for.x * ppp).round().clamp(1.0, 8192.0) as usize, (made_for.y * ppp).round().clamp(1.0, 8192.0) as usize];
    let Some((made, up)) = get(painter.ctx(), Wanted::Logo(season, cut, size)) else { return false };
    if up < 1.0 { painter.ctx().request_repaint(); }
    let Made::Logo(textures) = &*made else { return false };
    const ACROSS: u32 = 48;
    for (texture, light) in textures.iter().zip([false, true]) {
        let mut mesh = Mesh::with_texture(texture.id());
        for i in 0..=ACROSS {
            let across = i as f32 / ACROSS as f32;
            let much = up * there(across).clamp(0.0, 1.0) * if light { glow(across).clamp(0.0, 1.0) } else { 1.0 };
            let colour = Color32::WHITE.gamma_multiply(much);
            for down in [0.0, 1.0] { mesh.vertices.push(Vertex { pos: rect.lerp_inside(vec2(across, down)), uv: pos2(across, down), color: colour }); }
            if i > 0 {
                let b = i * 2;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b + 1, b);
            }
        }
        if mesh.vertices.iter().any(|v| v.color != Color32::TRANSPARENT) { painter.add(Shape::mesh(mesh)); }
    }
    true
}

#[cfg(test)]
pub(super) const SEASONS: [Celebration; 3] = [Celebration::Christmas, Celebration::NewYear, Celebration::Halloween];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part lies whole in its season's picture, its anchor in or at its cell, and there is a picture of the light as
    /// large as that of the parts.
    #[test]
    fn a_seasons_parts_lie_in_its_picture() {
        for season in SEASONS {
            let master = Master::of(season);
            assert_eq!((master.dress.wide, master.dress.high), (master.light.wide, master.light.high), "{season:?}");
            let whole = Rect::from_min_size(Pos2::ZERO, vec2(master.dress.wide as f32, master.dress.high as f32) / master.scale);
            assert!(master.cells.len() >= 15, "{season:?}: {} parts", master.cells.len());
            for (name, cell) in &master.cells {
                let place = Rect::from_min_size(cell.at, cell.size);
                assert!(whole.contains_rect(place) && Rect::from_min_size(Pos2::ZERO, cell.size).contains(cell.anchor.to_pos2()), "{season:?} {name}: {cell:?} in {whole:?}");
                for (other, beside) in master.cells.iter().filter(|(other, _)| other != name) {
                    assert!(!place.shrink(0.1).intersects(Rect::from_min_size(beside.at, beside.size)), "{season:?}: {name} over {other}");
                }
                let there = |x: usize, y: usize| master.dress.of[y * master.dress.wide + x][3];
                let k = master.scale as usize;
                let (x, y, w, h) = (cell.at.x as usize * k, cell.at.y as usize * k, cell.size.x as usize * k, cell.size.y as usize * k);
                assert!((y..y + h).any(|y| (x..x + w).any(|x| there(x, y) > 200)), "{season:?}: nothing of {name}");
                // (Nothing is cut off at a cell's edge: its shadow has run out before.)
                if *name == TILE { continue; }
                let edge = (0..w).flat_map(|i| [(x + i, y), (x + i, y + h - 1)]).chain((0..h).flat_map(|j| [(x, y + j), (x + w - 1, y + j)])).map(|(x, y)| there(x, y)).max().unwrap();
                assert!(edge < 24, "{season:?}: {name} is cut off: {edge}");
            }
        }
    }

    /// At any size every part is in the sheet, clear of the others, and as large as it is told to be; what burns has its
    /// light there, as large as the part.
    #[test]
    fn a_sheet_has_every_part_at_any_size() {
        for season in SEASONS {
            let master = Master::of(season);
            for k in [0.62, 1.0, 1.5, 2.25] {
                let (image, places, spot) = sheet(&master, k);
                let whole = [image.size[0] as i32, image.size[1] as i32];
                assert!(whole[0] <= 4096 && whole[1] <= 4096, "{season:?} at {k}: {whole:?}");
                let mut taken: Vec<(String, [i32; 4])> = vec![("the spot".into(), [spot[0], spot[1], SPOT, SPOT])];
                for ((name, place), (_, cell)) in places.iter().zip(&master.cells) {
                    let [w, h] = place.size();
                    assert!((w as f32 - cell.size.x * k).abs() <= 2.0 && (h as f32 - cell.size.y * k).abs() <= 2.0, "{season:?} {name} at {k}: {w} x {h}");
                    assert_eq!(place.light.is_some(), master.burns(cell), "{season:?} {name}");
                    taken.push((name.to_string(), [place.at[0], place.at[1], w, h]));
                    if let Some([x, y]) = place.light { taken.push((format!("{name}'s light"), [x, y, w, h])); }
                }
                for (i, (name, [x, y, w, h])) in taken.iter().enumerate() {
                    assert!(*x >= 1 && *y >= 1 && x + w < whole[0] && y + h < whole[1], "{season:?} at {k}: {name} runs out of the sheet");
                    for (other, [u, v, p, q]) in &taken[i + 1..] {
                        assert!(x + w < *u || u + p < *x || y + h < *v || v + q < *y, "{season:?} at {k}: {name} beside {other}");
                    }
                }
            }
        }
    }

    /// Light adds to what is there and hides nothing of it; what is there hides as much as it covers.
    #[test]
    fn light_hides_nothing() {
        for season in SEASONS {
            let (image, places, _) = sheet(&Master::of(season), 1.0);
            let lamp = places.iter().find(|(name, _)| name.starts_with("lamp_")).expect("a lamp");
            let [x, y] = lamp.1.light.expect("it burns");
            let [w, h] = lamp.1.size();
            let of = |x: i32, y: i32| image.pixels[y as usize * image.size[0] + x as usize];
            let light: Vec<Color32> = (y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y))).map(|(x, y)| of(x, y)).collect();
            assert!(light.iter().all(|p| p.a() == 0) && light.iter().any(|p| p.r().max(p.g()).max(p.b()) > 200), "{season:?}");
            let [x, y] = lamp.1.at;
            assert!((y..y + h).any(|y| (x..x + w).any(|x| of(x, y).a() > 240)), "{season:?}");
        }
    }

    /// Another context has the logo's dress from the one that lends it, without making it anew: at the very frame it is
    /// first shown there.
    #[test]
    fn another_context_has_the_logos_dress_at_once() {
        for lends in [true, false] {
            let (from, to) = (Context::default(), Context::default());
            if lends { lend(&from); }
            let shown = |ctx: &Context| {
                let mut shown = false;
                let mut output = ctx.run_ui(egui::RawInput { time: Some(1.0), ..Default::default() }, |ui| {
                    let page = Rect::from_min_size(pos2(20.0, 20.0), vec2(300.0, 160.0));
                    shown = logo(ui.painter(), Celebration::NewYear, Cut::Great, page, page.size(), |_| 1.0, |_| 1.0);
                });
                output.textures_delta.clear();
                (shown, dressed(ctx, &output.shapes))
            };
            let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !shown(&from).0 {
                assert!(std::time::Instant::now() < until, "it never comes");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            borrow(&from, &to);
            let there = shown(&to);
            assert_eq!(there, (lends, if lends { vec![Cut::Great] } else { Vec::new() }));
            // (Of that size: none is being made.)
            assert_eq!(idle(&to), lends);
        }
    }

    /// The bank of snow goes on where it ends.
    #[test]
    fn the_bank_goes_on_where_it_ends() {
        // (At 0.86 it is 206.4 pixels long: a whole number of them, the nearest, not one that holds all of it.)
        for k in [0.62, 0.86, 1.0, 1.5] {
            let (image, places, _) = sheet(&Master::of(Celebration::Christmas), k);
            let place = places.iter().find(|(name, _)| *name == TILE).expect("the bank").1;
            let [w, h] = place.size();
            assert_eq!(w, (240.0 * k).round() as i32);
            let of = |i: i32, j: i32| image.pixels[((place.at[1] + j) * image.size[0] as i32 + place.at[0] + i) as usize];
            let step = |a: Color32, b: Color32| a.to_array().iter().zip(b.to_array()).map(|(a, b)| (i32::from(*a) - i32::from(b)).abs()).max().unwrap();
            let within = (0..h).map(|j| step(of(w / 2, j), of(w / 2 + 1, j))).sum::<i32>() as f32 / h as f32;
            let over = (0..h).map(|j| step(of(w - 1, j), of(0, j))).sum::<i32>() as f32 / h as f32;
            assert!(over <= within * 2.5 + 6.0, "at {k}: a step of {over} where it goes on, {within} inside it");
            assert!((0..h).all(|j| of(-1, j) == of(w - 1, j) && of(w, j) == of(0, j)), "at {k}");
        }
    }
}
