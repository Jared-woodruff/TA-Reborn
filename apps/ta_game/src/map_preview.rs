//! Maps' pictures in the menus' pickers (skirmish, scenarios, the lobby, Conquest, the
//! briefing): drawn from each map's own art at the size they are shown
//! (`ta_render::map_preview`, on a worker: TA's own minimap stands in for the moment it
//! takes), kept while the game runs, framed in a steel bezel that hugs the picture, with the
//! pickers' markers kept on it. Where a page shows a map large it stands on the sand table
//! (`sand_table.rs`), its flat picture shown until it does and wherever it cannot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::emath::GuiRounding;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use ta_formats::tnt::TntMap;
use ta_render::sand_table::Sight;
use ta_ui::i18n::t;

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

    /// The part of it (its texture's, 0 to 1) that fills a frame `aspect` wide for its height: its
    /// middle, as much of it as there is.
    pub fn filling(&self, aspect: f32) -> egui::Rect {
        let part = (aspect / self.aspect().max(1e-3)).clamp(1e-3, 1e3);
        egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(part.min(1.0), (1.0 / part).min(1.0)))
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

/// [`picture`] of the map `name` that lies on the sand table (`ground`), as it was painted for that: there
/// at once.
pub fn painted(ctx: &egui::Context, name: &str, ground: &ta_render::sand_table::Ground) -> Option<Picture> {
    let cache = cache(ctx);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    // (No picture that is drawn has no size.)
    let entry = cache.entry((name.to_ascii_lowercase(), 0)).or_insert_with(|| {
        let (w, h, rgba) = ground.painted(1280);
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba);
        Entry { picture: Some(Picture { texture: ctx.load_texture(format!("map-painted-{name}"), image, egui::TextureOptions::LINEAR), area: ground.shape.area }), drawing: None }
    });
    entry.picture.clone()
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

/// Forgets map `name`'s pictures (the map editor saved a new version of it), and its ground on the
/// sand table.
pub fn forget(ctx: &egui::Context, name: &str) {
    let cache = cache(ctx);
    cache.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, _), _| !k.eq_ignore_ascii_case(name));
    crate::sand_table::forget(ctx, name);
}

/// Draws `picture` as large as fits in `frame`, centred, in a riveted steel bezel that hugs
/// it; returns where the picture is, and how to put a point of the ground on it.
pub fn show(painter: &egui::Painter, picture: &Picture, frame: Rect) -> Placed {
    let placed = bare(painter, picture, frame.shrink(5.0));
    painter.add(ta_ui::metal::bezel(painter.ctx(), placed.rect, 4.0, true));
    placed
}

/// [`show`] without its bezel, as large as fits in `room`.
pub fn bare(painter: &egui::Painter, picture: &Picture, room: Rect) -> Placed {
    let aspect = picture.aspect();
    let size = if room.width() / room.height() > aspect { vec2(room.height() * aspect, room.height()) } else { vec2(room.width(), room.width() / aspect) };
    let rect = Rect::from_center_size(room.center(), size).round_to_pixels(painter.pixels_per_point());
    painter.image(picture.texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    Placed { rect, area: picture.area, table: None }
}

/// A picture as drawn, flat or on the sand table: points of the ground on it.
pub struct Placed {
    pub rect: Rect,
    area: (f32, f32),
    /// On the table: where it is seen from, how far its ground has risen (0..1), and what the
    /// pointer does on its bare ground.
    table: Option<(Sight, f32, egui::Response)>,
}

impl Placed {
    /// A map on the sand table, drawn in `rect` as `sight` sees it, `ground` its bare ground.
    pub fn on_table(rect: Rect, area: (f32, f32), sight: Sight, risen: f32, ground: egui::Response) -> Placed {
        Placed { rect, area, table: Some((sight, risen, ground)) }
    }

    /// A flat picture, the whole map in `rect`.
    pub fn flat(rect: Rect, area: (f32, f32)) -> Placed {
        Placed { rect, area, table: None }
    }

    /// Says `words` where the pointer rests on the map and on nothing the page put on it (the page
    /// does that for what it did put there), and on the table how it is turned.
    pub fn hint(&self, ui: &egui::Ui, id: &str, words: &str) {
        let (response, words) = match &self.table {
            Some((_, _, ground)) if ground.dragged() => return,
            Some((_, _, ground)) => (ground.clone(), [words, t("Drag bare ground to turn the map; double-click to set it straight.")].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n")),
            None if words.is_empty() => return,
            None => (ui.interact(self.rect, egui::Id::new(id), egui::Sense::hover()), words.to_string()),
        };
        response.on_hover_text(words);
    }

    /// Where the ground at world (`x`, `z`) is on the picture.
    pub fn at(&self, x: f32, z: f32) -> Pos2 {
        match &self.table {
            Some((sight, ..)) => {
                let (x, y) = sight.at(x, z);
                self.rect.min + vec2(x, y)
            }
            None => self.rect.min + vec2(x / self.area.0 * self.rect.width(), z / self.area.1 * self.rect.height()),
        }
    }

    /// Where a marker of `radius` for the ground at world (`x`, `z`) goes, kept inside the
    /// picture: at its place on a flat one, on a pin stuck there on the sand table ([`Placed::pin`]).
    pub fn marker_at(&self, x: f32, z: f32, radius: f32) -> Pos2 {
        let inner = self.rect.shrink(radius + 2.0);
        // (A picture smaller than the marker: its middle, that way.)
        let keep = |v: f32, lo: f32, hi: f32| if lo <= hi { v.clamp(lo, hi) } else { (lo + hi) * 0.5 };
        let p = self.at(x, z) + self.lift(x, z, radius);
        egui::pos2(keep(p.x, inner.min.x, inner.max.x), keep(p.y, inner.min.y, inner.max.y))
    }

    /// How far a marker's pin holds it off its place: more the lower the table is seen from, not
    /// at all from straight above, nor on a flat picture.
    fn lift(&self, x: f32, z: f32, radius: f32) -> egui::Vec2 {
        let Some((sight, risen, _)) = &self.table else { return egui::Vec2::ZERO };
        let (foot, up) = (sight.at(x, z), sight.raised(x, z, 0.1));
        let up = vec2(up.0 - foot.0, up.1 - foot.1);
        up.normalized() * (radius + 13.0) * (sight.level() * 1.55).min(1.25) * *risen
    }

    /// The pin under a marker of `radius` for the ground at world (`x`, `z`), in the marker's
    /// `colour`: drawn before the marker. Nothing on a flat picture.
    pub fn pin(&self, painter: &egui::Painter, x: f32, z: f32, radius: f32, colour: Color32) {
        let Some((sight, risen, _)) = &self.table else { return };
        ta_ui::metal::pin(painter, self.at(x, z), self.marker_at(x, z, radius), sight.level(), *risen, colour);
    }

    /// Numbered starts on the map ([`start_marker`]), each at its place (world pixels) in its colour,
    /// on its pin where the map is a sand table, those further off first.
    pub fn starts(&self, painter: &egui::Painter, starts: impl IntoIterator<Item = ((f32, f32), Color32, usize)>) {
        const RADIUS: f32 = 10.0;
        let mut starts: Vec<_> = starts.into_iter().map(|((x, z), colour, n)| (self.marker_at(x, z, RADIUS), (x, z), colour, n)).collect();
        starts.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        for (at, (x, z), colour, n) in starts {
            self.pin(painter, x, z, RADIUS, colour);
            start_marker(painter, at, colour, &n.to_string());
        }
    }

    /// Marks the ground round world (`x`, `z`) out to `radius` world pixels (a hill to hold, a point
    /// to reach): a ring in `colour` lying on the ground's own rise and fall, its inside tinted, and
    /// at `beat` (0..1) another run out from its middle that far.
    pub fn mark_ground(&self, painter: &egui::Painter, (x, z): (f32, f32), radius: f32, colour: Color32, beat: Option<f32>) {
        let radius = radius.max(8.0 / self.scale_at(x, z).max(1e-6));
        let ring = self.ring(x, z, radius);
        let mut inside = egui::Mesh::default();
        inside.colored_vertex(self.at(x, z), colour.gamma_multiply(0.10));
        ring.iter().for_each(|&p| inside.colored_vertex(p, colour.gamma_multiply(0.34)));
        let n = ring.len() as u32;
        (0..n).for_each(|k| inside.add_triangle(0, 1 + k, 1 + (k + 1) % n));
        painter.add(egui::Shape::mesh(inside));
        painter.add(egui::Shape::closed_line(ring.clone(), Stroke::new(4.0, Color32::from_black_alpha(150))));
        painter.add(egui::Shape::closed_line(ring, Stroke::new(1.8, colour)));
        if let Some(beat) = beat {
            painter.add(egui::Shape::closed_line(self.ring(x, z, radius * beat.clamp(0.02, 1.0)), Stroke::new(1.4, colour.gamma_multiply((1.0 - beat) * 0.8))));
        }
    }

    /// Arrowheads on the ground from world `from` towards `to`: where an attack comes from, and
    /// which way it goes. Lit one after the other as `time` goes on (all of them without one).
    pub fn advance(&self, painter: &egui::Painter, from: (f32, f32), to: (f32, f32), colour: Color32, time: Option<f64>) {
        const HEADS: usize = 4;
        let way = vec2(to.0 - from.0, to.1 - from.1);
        let far = way.length();
        // (So many world pixels from one to the next: 11 points as the map is shown.)
        let step = 11.0 / self.scale_at(from.0, from.1).max(1e-6);
        if far < step {
            return;
        }
        let along = |d: f32| self.at(from.0 + way.x / far * d, from.1 + way.y / far * d);
        for k in 0..HEADS {
            let d = step * (0.7 + k as f32);
            if d > far * 0.7 {
                break;
            }
            let (p, on) = (along(d), (along(d + step * 0.5) - along(d)).normalized());
            let side = vec2(-on.y, on.x);
            let head = vec![p - on * 2.0 + side * 5.5, p + on * 3.5, p - on * 2.0 - side * 5.5];
            let lit = time.map_or(1.0, |t| 0.42 + 0.58 * (((t * 0.9 - k as f64 * 0.2) * std::f64::consts::TAU).sin().max(0.0) as f32));
            painter.add(egui::Shape::line(head.clone(), Stroke::new(5.0, Color32::from_black_alpha(150))));
            painter.add(egui::Shape::line(head, Stroke::new(2.6, colour.gamma_multiply(lit))));
        }
    }

    /// A line across the map lying on the ground's own rise and fall, from world `a` to `b`: one to
    /// get across, or to hold.
    pub fn mark_line(&self, painter: &egui::Painter, a: (f32, f32), b: (f32, f32), colour: Color32) {
        const STEPS: usize = 48;
        let line: Vec<Pos2> = (0..=STEPS).map(|k| k as f32 / STEPS as f32).map(|t| self.at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)).collect();
        painter.add(egui::Shape::line(line.clone(), Stroke::new(4.0, Color32::from_black_alpha(140))));
        painter.extend(egui::Shape::dashed_line(&line, Stroke::new(1.8, colour), 7.0, 5.0));
    }

    /// A circle of `radius` world pixels on the ground round world (`x`, `z`), as the picture shows
    /// it: a closed line's points, no further out than the map goes.
    fn ring(&self, x: f32, z: f32, radius: f32) -> Vec<Pos2> {
        const STEPS: usize = 40;
        (0..STEPS)
            .map(|k| {
                let a = k as f32 / STEPS as f32 * std::f32::consts::TAU;
                self.at((x + a.cos() * radius).clamp(0.0, self.area.0), (z + a.sin() * radius).clamp(0.0, self.area.1))
            })
            .collect()
    }

    /// The ground shown (world pixels from the map's top left).
    pub fn area(&self) -> (f32, f32) {
        self.area
    }

    /// How many points across a world pixel is, at world (`x`, `z`).
    pub fn scale_at(&self, x: f32, z: f32) -> f32 {
        match &self.table {
            Some((sight, ..)) => sight.scale(x, z),
            None => self.rect.width() / self.area.0.max(1.0),
        }
    }
}

/// Under a map, whose its colours are: a small plate of each and its word (already translated, in
/// capitals), and after them the map's own `tag` (its size).
pub fn legend(ui: &mut egui::Ui, colours: &[(Color32, &str)], tag: Option<&str>) {
    use crate::theme::*;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        for (i, (fill, word)) in colours.iter().enumerate() {
            let words = ui.painter().layout_no_wrap(word.to_string(), strong(10.5), STEEL);
            // (A colour and its word whole on a line.)
            let size = vec2(17.0 + words.size().x + if i + 1 < colours.len() || tag.is_some() { 8.0 } else { 0.0 }, words.size().y.max(18.0));
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, *word));
            ui.painter().rect(Rect::from_center_size(pos2(rect.left() + 6.0, rect.center().y), vec2(8.0, 8.0)), 0.0, *fill, Stroke::new(1.0, Color32::from_black_alpha(200)), StrokeKind::Outside);
            ui.painter().galley(pos2(rect.left() + 17.0, rect.center().y - words.size().y / 2.0), words, STEEL);
        }
        if let Some(tag) = tag {
            ta_ui::widgets::tag(ui, tag, STEEL);
        }
    });
}

/// What a player's place on a map, and their number beside their name, are marked with: a square plate
/// of their colour (`fill`), `half` from its middle to its sides, outlined dark, on a shadow.
pub fn plate(painter: &egui::Painter, p: Pos2, half: f32, fill: Color32) -> Rect {
    let plate = Rect::from_center_size(p, egui::Vec2::splat(2.0 * half));
    painter.rect_filled(plate.expand(1.5).translate(vec2(0.0, 1.5)), 0.0, Color32::from_black_alpha(100));
    painter.rect(plate, 0.0, fill, Stroke::new(1.5, Color32::from_black_alpha(220)), StrokeKind::Outside);
    plate
}

/// The ink of a number on a player's `colour`: dark on a light one (white is lost on it).
pub fn numeral_on(colour: Color32) -> Color32 {
    let light = colour.r() as f32 * 0.299 + colour.g() as f32 * 0.587 + colour.b() as f32 * 0.114 > 150.0;
    if light { Color32::from_rgb(20, 20, 20) } else { Color32::WHITE }
}

/// A start position's marker: a plate of the player's colour (grey for nobody), numbered.
pub fn start_marker(painter: &egui::Painter, p: Pos2, fill: Color32, label: &str) {
    plate(painter, p, 7.5, fill);
    painter.text(p, egui::Align2::CENTER_CENTER, label, crate::theme::strong(11.5), numeral_on(fill));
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
