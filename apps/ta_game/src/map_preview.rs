//! Maps' pictures in the menus' pickers (skirmish, scenarios, the lobby, Conquest, the
//! briefing): drawn from each map's own art at the size they are shown
//! (`ta_render::map_preview`, on a worker: TA's own minimap stands in for the moment it
//! takes), kept while the game runs, framed in a steel bezel that hugs the picture, with the
//! pickers' markers kept on it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::emath::GuiRounding;
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use ta_formats::tnt::TntMap;

use crate::setup::Assets;

/// A map's picture and the ground it shows (world pixels from the map's top left).
#[derive(Clone)]
pub struct Picture {
    pub texture: egui::TextureHandle,
    pub area: (f32, f32),
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture").field("area", &self.area).finish_non_exhaustive()
    }
}

impl Picture {
    /// The picture's shape, width over height.
    pub fn aspect(&self) -> f32 {
        self.area.0 / self.area.1.max(1.0)
    }
}

/// A map's picture as it stands: TA's minimap until the drawing comes (none for a map that
/// could not be read).
#[derive(Default)]
struct Entry {
    picture: Option<Picture>,
    drawing: Option<std::sync::mpsc::Receiver<ta_render::map_preview::MapPicture>>,
}

/// The pictures made so far, by map (lower case) and size in pixels.
type Cache = Arc<Mutex<HashMap<(String, u32), Entry>>>;

fn cache(ctx: &egui::Context) -> Cache {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::new("map_pictures")).clone())
}

/// The picture of map `name` for showing `long_side` points along its longer side.
pub fn picture(ctx: &egui::Context, assets: &Assets, name: &str, long_side: f32) -> Option<Picture> {
    kept(ctx, name, long_side, || Some((assets.vfs.read_opt(&format!("maps/{name}.tnt")).and_then(|b| TntMap::parse(&b).ok())?, assets.data.palette.clone())))
}

/// [`picture`], the map read and drawn on a worker from the first: none until it is drawn (where
/// the frame must not wait for the map's file: a battle loading, on the companion screen).
pub fn picture_soon(ctx: &egui::Context, assets: &Assets, name: &str, long_side: f32) -> Option<Picture> {
    let pixels = pixels_for(ctx, long_side);
    let cache = cache(ctx);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let entry = cache.entry((name.to_ascii_lowercase(), pixels)).or_insert_with(|| {
        let (send, drawing) = std::sync::mpsc::channel();
        let (vfs, palette, path, repaint) = (assets.vfs.clone(), assets.data.palette.clone(), format!("maps/{name}.tnt"), ctx.clone());
        rayon::spawn(move || {
            let Some(map) = vfs.read_opt(&path).and_then(|b| TntMap::parse(&b).ok()) else { return };
            if send.send(ta_render::map_preview::render(&map, &palette, pixels)).is_ok() {
                repaint.request_repaint();
            }
        });
        Entry { picture: None, drawing: Some(drawing) }
    });
    drawn(ctx, entry, name, pixels)
}

/// [`picture`] of a map already read (`map`, named `name`: a battle's), in `palette`.
pub fn picture_of(ctx: &egui::Context, name: &str, map: &TntMap, palette: &ta_formats::image::Palette, long_side: f32) -> Option<Picture> {
    kept(ctx, name, long_side, || Some((map.clone(), palette.clone())))
}

/// The picture of map `name` as kept for `long_side` points, made the first time from the map
/// and its palette as `read` gives them.
fn kept(ctx: &egui::Context, name: &str, long_side: f32, read: impl FnOnce() -> Option<(TntMap, ta_formats::image::Palette)>) -> Option<Picture> {
    let pixels = pixels_for(ctx, long_side);
    let key = (name.to_ascii_lowercase(), pixels);
    let cache = cache(ctx);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let entry = cache.entry(key).or_insert_with(|| {
        let Some((map, palette)) = read() else { return Entry::default() };
        // TA's minimap for now (the same ground), the picture drawn from the art meanwhile.
        let (aw, ah) = map.minimap_area_px();
        let mm = &map.minimap;
        let (w, h) = (mm.width.max(1) as usize, mm.height.max(1) as usize);
        // (Its pixels made up to that size: egui stops the game on a picture they do not fill.)
        let mut rgba = mm.to_rgba(&palette);
        rgba.resize(w * h * 4, 0);
        let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        let quick = Picture { texture: ctx.load_texture(format!("map-minimap-{name}"), image, egui::TextureOptions::LINEAR), area: (aw as f32, ah as f32) };
        let (send, drawing) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        rayon::spawn(move || {
            if send.send(ta_render::map_preview::render(&map, &palette, pixels)).is_ok() {
                repaint.request_repaint();
            }
        });
        Entry { picture: Some(quick), drawing: Some(drawing) }
    });
    drawn(ctx, entry, name, pixels)
}

/// The pixels along its longer side of a picture shown `long_side` points along it: in steps of
/// 64 (a page shown a little smaller or larger keeps its picture).
fn pixels_for(ctx: &egui::Context, long_side: f32) -> u32 {
    ((long_side * ctx.pixels_per_point() / 64.0).ceil() as u32 * 64).clamp(64, 2048)
}

/// An entry's picture, the drawing taken in once it has come.
fn drawn(ctx: &egui::Context, entry: &mut Entry, name: &str, pixels: u32) -> Option<Picture> {
    if let Some(p) = entry.drawing.as_ref().and_then(|d| d.try_recv().ok()) {
        let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
        entry.picture = Some(Picture { texture: ctx.load_texture(format!("map-picture-{name}-{pixels}"), image, egui::TextureOptions::LINEAR), area: p.area });
        entry.drawing = None;
    }
    entry.picture.clone()
}

/// Forgets map `name`'s pictures (the map editor saved a new version of it).
pub fn forget(ctx: &egui::Context, name: &str) {
    let cache = cache(ctx);
    cache.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, _), _| !k.eq_ignore_ascii_case(name));
}

/// Draws `picture` as large as fits in `frame`, centred, in a riveted steel bezel that hugs
/// it; returns where the picture is, and how to put a point of the ground on it.
pub fn show(painter: &egui::Painter, picture: &Picture, frame: Rect) -> Placed {
    let room = frame.shrink(5.0);
    let aspect = picture.aspect();
    let size = if room.width() / room.height() > aspect { vec2(room.height() * aspect, room.height()) } else { vec2(room.width(), room.width() / aspect) };
    let rect = Rect::from_center_size(room.center(), size).round_to_pixels(painter.pixels_per_point());
    painter.image(picture.texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    painter.add(ta_ui::metal::bezel(rect, 4.0, true));
    Placed { rect, area: picture.area }
}

/// A picture as drawn: points of the ground on it.
pub struct Placed {
    pub rect: Rect,
    area: (f32, f32),
}

impl Placed {
    /// Where the ground at world (`x`, `z`) is on the picture.
    pub fn at(&self, x: f32, z: f32) -> Pos2 {
        self.rect.min + vec2(x / self.area.0 * self.rect.width(), z / self.area.1 * self.rect.height())
    }

    /// [`Placed::at`], kept a marker of `radius` inside the picture.
    pub fn marker_at(&self, x: f32, z: f32, radius: f32) -> Pos2 {
        let inner = self.rect.shrink(radius + 2.0);
        // (A picture smaller than the marker: its middle, that way.)
        let keep = |v: f32, lo: f32, hi: f32| if lo <= hi { v.clamp(lo, hi) } else { (lo + hi) * 0.5 };
        let p = self.at(x, z);
        egui::pos2(keep(p.x, inner.min.x, inner.max.x), keep(p.y, inner.min.y, inner.max.y))
    }

    /// How many points across a world pixel is.
    pub fn scale(&self) -> f32 {
        self.rect.width() / self.area.0.max(1.0)
    }
}

/// A start position's marker: a disc of the player's colour (grey for nobody), outlined dark
/// on a shadow, numbered.
pub fn start_marker(painter: &egui::Painter, p: Pos2, fill: Color32, label: &str) {
    painter.circle(p + vec2(0.0, 1.0), 10.0, Color32::from_black_alpha(90), Stroke::NONE);
    painter.circle(p, 8.5, fill, Stroke::new(1.5, Color32::from_black_alpha(220)));
    // (Dark numerals on light colours: white is lost on them.)
    let light = fill.r() as f32 * 0.299 + fill.g() as f32 * 0.587 + fill.b() as f32 * 0.114 > 150.0;
    painter.text(p, egui::Align2::CENTER_CENTER, label, crate::theme::strong(11.5), if light { Color32::from_rgb(20, 20, 20) } else { Color32::WHITE });
}

#[cfg(test)]
mod tests {
    /// A map whose stored minimap cannot be read (a mod's: a side of 0 pixels) is pictured in the
    /// pickers all the same: choosing it on SKIRMISH, in the lobby or in a briefing stopped the
    /// game.
    #[test]
    fn a_map_whose_minimap_cannot_be_read_is_pictured() {
        use std::sync::Arc;
        use ta_formats::tnt::{FEATURE_NONE, TILE_SIZE, TntMap};
        let map = TntMap { width: 16, height: 16, sea_level: 0, tiles: vec![Box::new([7; TILE_SIZE * TILE_SIZE])], tile_map: vec![0; 64], heights: vec![0; 256],
            features: vec![FEATURE_NONE; 256], feature_names: Vec::new(), minimap: ta_formats::image::IndexedImage::new(4, 4, 7), flags: Vec::new() };
        let mut bytes = map.write().unwrap();
        let at = i32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize;
        bytes[at..at + 4].copy_from_slice(&0i32.to_le_bytes());
        let dir = std::env::temp_dir().join(format!("ta-map-picture-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::write(dir.join("maps/Blank.tnt"), bytes).unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "maps").unwrap();
        let vfs = Arc::new(vfs);
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let assets = crate::setup::Assets { vfs, data, types, maps: Vec::new(), selectable_maps: Vec::new(), campaigns: Vec::new(), data_hash: 0, compatibility: Default::default(), mods: Default::default() };
        let picture = super::picture(&egui::Context::default(), &assets, "Blank", 200.0).expect("its picture");
        assert_eq!(picture.area, (14.0 * 16.0, 8.0 * 16.0), "the ground TA's minimap shows");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Every map of the install drawn at a 4K screen's size, the slowest timed.
    #[test]
    #[ignore]
    fn every_map_draws_quickly() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let palette = ta_data::GameData::load(&vfs).palette;
        let mut slowest = (std::time::Duration::ZERO, String::new());
        for path in vfs.list("maps", Some("tnt"), false) {
            let Some(map) = vfs.read_opt(&path).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok()) else { continue };
            let start = std::time::Instant::now();
            let p = ta_render::map_preview::render(&map, &palette, 1024);
            let took = start.elapsed();
            assert!(p.width > 0 && p.height > 0);
            if took > slowest.0 {
                slowest = (took, format!("{path} ({} x {} cells)", map.width, map.height));
            }
        }
        println!("slowest: {:?} for {}", slowest.0, slowest.1);
    }
}
