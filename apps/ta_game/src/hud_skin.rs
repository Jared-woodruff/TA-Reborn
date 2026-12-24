//! The modern HUD's materials: the player's side's own panel metal from TA's interface
//! (`bitmaps/<side>guisidetile.pcx` and `<side>guitoptile.pcx`, the tiles TA fills wide
//! screens with), read from the install and tiled behind the command deck's plates and the
//! resource bar, with bevelled edges; `ta_ui::metal`'s plate when a side (a mod's) has none.
//! On them: steel bezels around the pictures, worn plates to press, recessed bars. The tiles are
//! quietened as they are read (see [`quieten`]) and drawn smoothly: as TA drew them, a texel to
//! a pixel, their palette's dithering is metal's grain; enlarged, it showed as coloured specks.
//! A mod's interface theme's pictures ([`ThemePictures`]) take the tiles' place: decoded once while
//! their files do not change, the decoded pictures shared by the battle's HUD and the companion
//! screen's, each of which keeps its textures of them.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use egui::{Color32, ColorImage, Context, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2};
use ta_formats::pcx::PcxImage;
use ta_ui::metal::{self, Slab};
use ta_ui::steel::{Lamp, Works};
use crate::theme::{Palette, pal, retinted};
use ta_vfs::Vfs;

/// A mod's interface theme's pictures for the side shown (`mod_theme`): behind the modern HUD's
/// plates and its top bar, in place of the side's metal. Shared by the HUDs that draw them (the
/// battle's and the companion screen's): a new one only when they change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemePictures {
    pub panel: Option<PathBuf>,
    pub bar: Option<PathBuf>,
}

/// How many of a theme's pictures are kept made, decoded (shared by the HUDs) and as each HUD's
/// textures: a theme's own two and its sides' (a spectator switching sides finds them again).
const PICTURES_KEPT: usize = 8;

/// A side's panel tiles, loaded when the side is first shown (a mod's interface theme's
/// pictures in their place, where it gives them).
#[derive(Default)]
pub struct Skin {
    /// Whether it has been loaded, for which side (lower case) and pictures.
    loaded: bool,
    side: String,
    theme: Arc<ThemePictures>,
    side_tile: Option<Tile>,
    top_tile: Option<Tile>,
    /// The sides' own tiles as made in this interface, by their path; and the theme's pictures,
    /// by file and its stamp, the last used first: a side switched to and back to again, a
    /// spectator's, is not read again.
    tiles: Vec<(String, Option<Tile>)>,
    pictures: Vec<(PathBuf, Stamp, Option<Tile>)>,
}

#[derive(Clone)]
struct Tile {
    texture: TextureHandle,
    size: Vec2,
}

impl Skin {
    /// The tiles of `side` (made again when the side or the pictures change; those made before
    /// kept): `theme`'s pictures behind the plates and the top bar where a mod's interface theme
    /// gives them (`mod_theme`), else the side's own.
    pub fn load(&mut self, ctx: &Context, vfs: &Vfs, side: &str, theme: &Arc<ThemePictures>) {
        // (Each frame: compared as they are, nothing made unless they changed.)
        let same_theme = Arc::ptr_eq(&self.theme, theme) || *self.theme == **theme;
        if self.loaded && same_theme && self.side.eq_ignore_ascii_case(side) {
            return;
        }
        self.loaded = true;
        if theme.panel.is_none() && theme.bar.is_none() {
            // (No theme: its pictures go.)
            self.pictures.clear();
        }
        let side = side.to_ascii_lowercase();
        self.side_tile = match theme.panel.as_deref().and_then(|path| self.picture(ctx, path)) {
            Some(tile) => Some(tile),
            None => self.own_tile(ctx, vfs, format!("bitmaps/{side}guisidetile.pcx"), false),
        };
        self.top_tile = match theme.bar.as_deref().and_then(|path| self.picture(ctx, path)) {
            Some(tile) => Some(tile),
            None => self.own_tile(ctx, vfs, format!("bitmaps/{side}guitoptile.pcx"), true),
        };
        self.side = side;
        self.theme = theme.clone();
    }

    /// One of TA's tile sheets made a tile in this interface ([`tile`]), once.
    fn own_tile(&mut self, ctx: &Context, vfs: &Vfs, path: String, bevelled: bool) -> Option<Tile> {
        if let Some((_, made)) = self.tiles.iter().find(|(p, _)| *p == path) {
            return made.clone();
        }
        let made = tile(ctx, vfs, &path, bevelled);
        self.tiles.push((path, made.clone()));
        made
    }

    /// A theme's picture as a texture in this interface: made once while its file does not
    /// change, from the picture decoded once for every interface ([`decoded`]).
    fn picture(&mut self, ctx: &Context, path: &Path) -> Option<Tile> {
        let stamp = stamp(path);
        if let Some(at) = self.pictures.iter().position(|(p, s, _)| p == path && *s == stamp) {
            let hit = self.pictures.remove(at);
            let tile = hit.2.clone();
            self.pictures.insert(0, hit);
            return tile;
        }
        let tile = decoded(path, stamp).map(|image| {
            let [w, h] = image.size;
            let options = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
            Tile { texture: ctx.load_texture(format!("theme:{}", path.display()), image, options), size: vec2(w as f32, h as f32) }
        });
        self.pictures.retain(|(p, _, _)| p != path);
        self.pictures.insert(0, (path.to_path_buf(), stamp, tile.clone()));
        self.pictures.truncate(PICTURES_KEPT);
        tile
    }

    /// One of the command deck's plates over `rect`: TA's metal, lit along its top and left
    /// edges and shaded opposite, outlined, its shadow on the battlefield; riveted in its
    /// corners when `rivets`.
    pub fn deck(&self, ctx: &Context, rect: Rect, rivets: bool) -> Shape {
        let mut shapes = vec![
            egui::Shadow { offset: [0, 3], blur: 16, spread: 1, color: Color32::from_black_alpha(120) }.as_shape(rect, 0.0).into(),
            Shape::rect_filled(rect.expand(1.0), egui::CornerRadius::ZERO, metal::STEEL_EDGE),
            tiled(ctx, self.side_tile.as_ref(), rect, true),
            Shape::hline(rect.x_range(), rect.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(48))),
            Shape::vline(rect.min.x + 0.5, rect.y_range(), Stroke::new(1.0, Color32::from_white_alpha(24))),
            Shape::hline(rect.x_range(), rect.max.y - 0.5, Stroke::new(1.0, Color32::from_black_alpha(160))),
            Shape::vline(rect.max.x - 0.5, rect.y_range(), Stroke::new(1.0, Color32::from_black_alpha(130))),
        ];
        if rivets {
            let inset = 4.5;
            for c in [rect.left_top() + vec2(inset, inset), rect.right_top() + vec2(-inset, inset), rect.left_bottom() + vec2(inset, -inset), rect.right_bottom() + vec2(-inset, -inset)] {
                shapes.push(metal::rivet(c, 1.8));
            }
        }
        Shape::Vec(shapes)
    }

    /// A tab riding on the top edge of one of the deck's plates, over `rect` (its foot the plate's
    /// edge): of the plate's own metal, its upper corners cut. The one shown (`up`) is one sheet with
    /// the plate, painted after it; the others stand behind it in its shade, painted before it, a
    /// little lighter under the pointer (`hot`).
    pub fn tab(&self, ctx: &Context, rect: Rect, up: bool, hot: f32) -> Shape {
        const CUT: f32 = 5.0;
        let foot = rect.max.y;
        // (The one shown reaches over the plate's lit edge, which would part them.)
        let deep = foot + if up { 1.5 } else { 0.0 };
        let (l, r, t) = (rect.min.x, rect.max.x, rect.min.y);
        let sheet = [pos2(l, deep), pos2(l, t + CUT), pos2(l + CUT, t), pos2(r - CUT, t), pos2(r, t + CUT), pos2(r, deep)];
        let shade = if up { Color32::WHITE } else { Color32::from_gray(118).lerp_to_gamma(Color32::from_gray(176), hot) };
        let mut shapes = Vec::new();
        match self.side_tile.as_ref() {
            Some(tile) => {
                let mut mesh = egui::Mesh::with_texture(tile.texture.id());
                mesh.vertices = sheet.iter().map(|&pos| egui::epaint::Vertex { pos, uv: pos2(pos.x / tile.size.x, pos.y / tile.size.y), color: shade }).collect();
                (1..sheet.len() as u32 - 1).for_each(|k| mesh.add_triangle(0, k, k + 1));
                shapes.push(Shape::mesh(mesh));
            }
            None => {
                shapes.push(Shape::convex_polygon(sheet.to_vec(), pal().panel.lerp_to_gamma(Color32::BLACK, if up { 0.0 } else { 0.4 * (1.0 - 0.6 * hot) }), Stroke::NONE));
                shapes.push(metal::grime_over(ctx, Rect::from_min_max(pos2(l + CUT, t), pos2(r - CUT, deep)), 1.0));
            }
        }
        // Lit along its top and its left as the plate is, dark opposite, and outlined (the outline
        // smooths the cut corners).
        let lit = if up { 1.0 } else { 0.45 };
        shapes.push(Shape::line(vec![pos2(l + 1.0, t + CUT + 0.5), pos2(l + CUT + 0.5, t + 1.0), pos2(r - CUT - 0.5, t + 1.0)], Stroke::new(1.0, Color32::from_white_alpha((58.0 * lit) as u8))));
        shapes.push(Shape::vline(l + 1.0, t + CUT..=foot, Stroke::new(1.0, Color32::from_white_alpha((26.0 * lit) as u8))));
        shapes.push(Shape::vline(r - 1.0, t + CUT..=foot, Stroke::new(1.0, Color32::from_black_alpha(130))));
        shapes.push(Shape::line(vec![pos2(l - 0.5, foot), pos2(l - 0.5, t + CUT - 0.2), pos2(l + CUT - 0.2, t - 0.5), pos2(r - CUT + 0.2, t - 0.5), pos2(r + 0.5, t + CUT - 0.2), pos2(r + 0.5, foot)], Stroke::new(1.4, metal::STEEL_EDGE)));
        Shape::Vec(shapes)
    }

    /// The resource bar's metal over `rect`: TA's tile keeps its own lower edge (stretched
    /// to the bar's height); the plate gets a bevel.
    pub fn top(&self, ctx: &Context, rect: Rect) -> Shape {
        let mut shapes = vec![tiled(ctx, self.top_tile.as_ref(), rect, false)];
        if self.top_tile.is_none() {
            shapes.push(Shape::hline(rect.x_range(), rect.max.y - 2.5, Stroke::new(1.0, Color32::from_white_alpha(40))));
            shapes.push(Shape::hline(rect.x_range(), rect.max.y - 1.0, Stroke::new(2.0, Color32::from_black_alpha(220))));
        }
        Shape::Vec(shapes)
    }
}

fn tiled(ctx: &Context, tile: Option<&Tile>, rect: Rect, repeat_down: bool) -> Shape {
    match tile {
        Some(t) => {
            // (Stretched down, its first and last rows' middles at the ends: smoothly drawn,
            // the texture wrapping, half a row of the other end would show at each.)
            let (v0, v1) = if repeat_down { (rect.min.y / t.size.y, rect.max.y / t.size.y) } else { (0.5 / t.size.y, 1.0 - 0.5 / t.size.y) };
            let uv = Rect::from_min_max(pos2(rect.min.x / t.size.x, v0), pos2(rect.max.x / t.size.x, v1));
            Shape::image(t.texture.id(), rect, uv, Color32::WHITE)
        }
        None => metal::plate(ctx, rect, pal().panel),
    }
}

/// A file's stamp, when it was last written and its length: a picture changed on disk (a modder
/// at work on it) is read again.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
}

/// The theme's pictures decoded, by file and its stamp (none: it does not read), the last used
/// first.
type Decoded = Vec<(PathBuf, Stamp, Option<Arc<ColorImage>>)>;

thread_local! {
    /// Shared by the interfaces that draw them, the battle's HUD and the companion screen's (both
    /// drawn on the thread that runs the windows).
    static DECODED: RefCell<Decoded> = const { RefCell::new(Vec::new()) };
}

/// A theme's picture (a PNG or a JPEG of at most 16 MB and 2048 pixels a side) as it is, decoded
/// once while its file does not change: none where it does not read.
fn decoded(path: &Path, stamp: Stamp) -> Option<Arc<ColorImage>> {
    DECODED.with_borrow_mut(|decoded| {
        if let Some(at) = decoded.iter().position(|(p, s, _)| p == path && *s == stamp) {
            let hit = decoded.remove(at);
            let image = hit.2.clone();
            decoded.insert(0, hit);
            return image;
        }
        // (As the mod check reads it: a picture it passes is one drawn here.)
        let image = match ta_data::presentation::read_theme_picture(path) {
            Ok(picture) => Some(Arc::new(ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], picture.as_raw()))),
            Err(error) => {
                log::warn!("the interface theme's picture {}: {error}", path.display());
                None
            }
        };
        decoded.retain(|(p, _, _)| p != path);
        decoded.insert(0, (path.to_path_buf(), stamp, image.clone()));
        decoded.truncate(PICTURES_KEPT);
        image
    })
}

/// The theme's pictures decoded go (no theme is drawn now: off the battlefield); each HUD's
/// textures go as it is next given no theme.
pub fn forget_theme_pictures() {
    DECODED.with_borrow_mut(Vec::clear);
}

/// The tile on one of TA's tile sheets: the pixels that are not the sheet's backdrop colour
/// (the colour of its first pixel), quietened (`bevelled`: the resource bar's, with a bevel
/// along its foot).
fn tile(ctx: &Context, vfs: &Vfs, path: &str, bevelled: bool) -> Option<Tile> {
    let pcx = PcxImage::parse(&vfs.read_opt(path)?).ok()?;
    let (w, h) = (pcx.width as usize, pcx.height as usize);
    let rgba = pcx.to_rgba();
    let (x0, y0, x1, y1) = tile_bounds(&rgba, w, h)?;
    let (tw, th) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut colours = Vec::with_capacity(tw * th);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = (y * w + x) * 4;
            colours.push([rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32]);
        }
    }
    quieten(&mut colours, tw, th, bevelled);
    let pixels: Vec<u8> = colours.iter().flat_map(|c| [c[0], c[1], c[2], 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8)).collect();
    let image = egui::ColorImage::from_rgba_unmultiplied([tw, th], &pixels);
    let options = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
    Some(Tile { texture: ctx.load_texture(path, image, options), size: vec2(tw as f32, th as f32) })
}

/// A tile (`w`×`h` colours) made a quiet material: each pixel's colour drawn most of the way
/// to the tile's own tint at its brightness (TA's palette dithering scatters the hue from pixel
/// to pixel: specks of green, blue and purple), and the dither softened, half way to its
/// neighbourhood's mean (the tile repeats across, and down unless `bevelled`). A `bevelled`
/// tile's foot (its last rows, from the first well brighter than its body) is a bevel: each of
/// its rows one even colour.
fn quieten(colours: &mut [[f32; 3]], w: usize, h: usize, bevelled: bool) {
    const CHROMA: f32 = 0.25;
    const SOFTEN: f32 = 0.5;
    let lum = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let row_lum = |y: usize| colours[y * w..(y + 1) * w].iter().map(|&c| lum(c)).sum::<f32>() / w as f32;
    let body_lum = (0..h * 3 / 4).map(row_lum).sum::<f32>() / (h * 3 / 4).max(1) as f32;
    let body = if bevelled { (h * 3 / 4..h).find(|&y| row_lum(y) > body_lum * 1.6 + 2.0).unwrap_or(h) } else { h };
    // The tint: the body's mean colour.
    let mut tint = [0.0f32; 3];
    for c in &colours[..body * w] {
        (0..3).for_each(|i| tint[i] += c[i]);
    }
    let n = (body * w).max(1) as f32;
    let tint = tint.map(|v| v / n);
    let tint_lum = lum(tint).max(1.0);
    for c in colours.iter_mut() {
        let k = lum(*c) / tint_lum;
        *c = std::array::from_fn(|i| tint[i] * k + (c[i] - tint[i] * k) * CHROMA);
    }
    let source = colours.to_vec();
    for y in 0..body {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            for dy in [-1i32, 0, 1] {
                // (Across, the tile repeats; down, it repeats too, or stops at the body's ends.)
                let yy = if bevelled { (y as i32 + dy).clamp(0, body as i32 - 1) as usize } else { (y as i32 + dy).rem_euclid(h as i32) as usize };
                for dx in [-1i32, 0, 1] {
                    let xx = (x as i32 + dx).rem_euclid(w as i32) as usize;
                    (0..3).for_each(|i| sum[i] += source[yy * w + xx][i]);
                }
            }
            let c = &mut colours[y * w + x];
            (0..3).for_each(|i| c[i] = c[i] * (1.0 - SOFTEN) + sum[i] / 9.0 * SOFTEN);
        }
    }
    for y in body..h {
        let row = &mut colours[y * w..(y + 1) * w];
        let mut mean = [0.0f32; 3];
        row.iter().for_each(|c| (0..3).for_each(|i| mean[i] += c[i] / w as f32));
        row.fill(mean);
    }
}

/// The box (inclusive) of the pixels of an RGBA sheet `w`×`h` that differ from its first,
/// if it is big enough to tile.
fn tile_bounds(rgba: &[u8], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let key = rgba.get(..3)?;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if &rgba[i..i + 3] != key {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x0 != usize::MAX && x1 >= x0 + 7 && y1 >= y0 + 7).then_some((x0, y0, x1, y1))
}

/// A switch as small as the HUD needs them (`ta_ui::widgets::chip`'s is one height and as wide as
/// its words): a worn plate over `rect` with `words` on it and, for one that is `on` or off, a lamp
/// along its foot, alight while it is on. `hot` (0 to 1): pointed at; `down`: pressed.
pub fn switch_plate(painter: &egui::Painter, rect: Rect, words: Arc<egui::Galley>, on: Option<bool>, hot: f32, down: bool) {
    let ctx = painter.ctx();
    painter.add(metal::slab(ctx, rect, Slab::Plate, hot, down));
    let mut middle = rect.center();
    if let Some(on) = on {
        let lamp = Rect::from_min_max(pos2(rect.min.x + 6.0, rect.max.y - 5.0), pos2(rect.max.x - 6.0, rect.max.y - 2.5));
        let mut works = Works::new(ctx, 1.0);
        // (The dark slot it is set in.)
        works.fill(lamp.expand(1.0), Color32::from_black_alpha(150));
        works.one_lamp(lamp, if on { 1.0 } else { 0.0 }, Lamp::Green);
        painter.add(works.done());
        middle.y -= 1.5;
    }
    metal::slab_text(painter, middle, words, plate_ink(on != Some(false), hot), false);
}

/// The lettering of a plate, moved with a theme's buttons' own (`button_text`); quieter on a switch
/// that is off, as the shared look's switches are. The same while it is pressed: the light on it then
/// lies under the letters.
pub fn plate_ink(on: bool, hot: f32) -> Color32 {
    let rest = Slab::Plate.text(0.0);
    let ink = if on { Slab::Plate.text(hot) } else { rest.lerp_to_gamma(Color32::BLACK, 0.27).lerp_to_gamma(rest, hot) };
    retinted(ink, Palette::REBORN.button_text, pal().button_text)
}

/// A small button in a list's row (LOOK, SEEK) over `rect`, lettered `label` (translated).
pub fn small_button(ui: &mut egui::Ui, rect: Rect, id: egui::Id, label: &str) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let (hot, down) = (if response.hovered() { 1.0 } else { 0.0 }, response.is_pointer_button_down_on());
    let words = ui.painter().layout_no_wrap(label.to_string(), crate::theme::strong(10.5), Color32::WHITE);
    ui.painter().add(metal::slab(ui.ctx(), rect, Slab::Plate, hot, down));
    metal::slab_text(ui.painter(), rect.center(), words, plate_ink(true, hot), false);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A clock in large letters, about `centre`; the place it takes. It begins where it would with the
/// widest figure in every place, so that it does not sway as they change (the large letters' figures
/// are not all as wide as each other, as a value's are).
pub fn running(painter: &egui::Painter, centre: Pos2, text: &str, font: &egui::FontId, colour: Color32) -> Rect {
    let laid = |text: String| painter.layout_no_wrap(text, font.clone(), colour);
    let widest = ('0'..='9').max_by(|a, b| laid(a.to_string()).size().x.total_cmp(&laid(b.to_string()).size().x)).unwrap_or('0');
    let most = text.chars().map(|c| if c.is_ascii_digit() { widest } else { c }).collect();
    let place = egui::Align2::CENTER_CENTER.anchor_size(centre, laid(most).size());
    painter.galley(place.min, laid(text.to_string()), colour);
    place
}

/// How far something is along: lights across `rect`, `share` of them (0 to 1) alight in `colour`.
pub fn lights(ui: &egui::Ui, rect: Rect, share: f32, colour: Color32) {
    let mut works = Works::new(ui.ctx(), 0.62);
    works.of(rect);
    works.fill(rect.expand(1.0), Color32::from_black_alpha(150));
    works.lights(rect, share, Lamp::of(colour), 0.0);
    ui.painter().add(works.done());
}

/// A steel bezel around a picture (see [`metal::bezel`]).
pub fn bezel(ctx: &Context, rect: Rect, width: f32, rivets: bool) -> Shape {
    metal::bezel(ctx, rect, width, rivets)
}

/// A recessed bar filled to `fraction` in `color` (lighter above, darker below), with a
/// tick every `ticks`-th of it.
pub fn gauge(rect: Rect, fraction: f32, color: Color32, ticks: u32) -> Shape {
    let mut shapes = vec![metal::well(rect, pal().inset)];
    let fill = Rect::from_min_size(rect.min, vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height())).shrink(2.0);
    if fill.width() > 0.0 {
        let [head, foot] = gauge_shades(color);
        shapes.push(metal::vgrad(fill, head, foot));
        shapes.push(Shape::hline(fill.x_range(), fill.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(70))));
    }
    for k in 1..ticks {
        let x = rect.min.x + rect.width() * k as f32 / ticks as f32;
        shapes.push(Shape::vline(x, (rect.max.y - 4.0)..=(rect.max.y - 1.0), Stroke::new(1.0, Color32::from_black_alpha(150))));
    }
    Shape::Vec(shapes)
}

/// The shades a [`gauge`] filled in `color` is in: at its head, and at its foot.
pub fn gauge_shades(color: Color32) -> [Color32; 2] {
    [color.lerp_to_gamma(Color32::WHITE, 0.25), color.lerp_to_gamma(Color32::BLACK, 0.35)]
}

/// The yellow of a health bar at half (it stays, as caution reads in any theme).
pub const HALF_HEALTH: Color32 = Color32::from_rgb(214, 196, 60);

/// The colour of a health bar at `fraction`: TA's green, through yellow, to red (a theme's `good`
/// and `bad` at its ends).
pub fn health_color(fraction: f32) -> Color32 {
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.5 {
        HALF_HEALTH.lerp_to_gamma(pal().good, (f - 0.5) * 2.0)
    } else {
        pal().bad.lerp_to_gamma(HALF_HEALTH, f * 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_is_what_differs_from_the_backdrop() {
        // A 12 × 10 sheet of backdrop (1,2,3) with an 8 × 8 tile at (3, 2).
        let (w, h) = (12, 10);
        let mut rgba = [1u8, 2, 3, 255].repeat(w * h);
        for y in 2..10 {
            for x in 3..11 {
                let i = (y * w + x) * 4;
                rgba[i..i + 3].copy_from_slice(&[40, 40, 40]);
            }
        }
        assert_eq!(tile_bounds(&rgba, w, h), Some((3, 2, 10, 9)));
        assert_eq!(tile_bounds(&[1u8, 2, 3, 255].repeat(w * h), w, h), None, "a sheet of backdrop only");
    }

    #[test]
    fn a_tile_is_quietened_and_its_bevel_made_even() {
        // A grey body speckled with a purple and a green pixel in turn, over a bevel of two
        // rows of light grey dotted with blue.
        let (w, h) = (8, 12);
        let mut colours: Vec<[f32; 3]> = (0..w * h).map(|i| if i % 2 == 0 { [60.0, 20.0, 80.0] } else { [20.0, 60.0, 20.0] }).collect();
        for y in 10..12 {
            for x in 0..w {
                colours[y * w + x] = if x % 2 == 0 { [90.0, 90.0, 90.0] } else { [70.0, 70.0, 140.0] };
            }
        }
        quieten(&mut colours, w, h, true);
        let chroma = |c: &[f32; 3]| c.iter().cloned().fold(f32::MIN, f32::max) - c.iter().cloned().fold(f32::MAX, f32::min);
        assert!(colours[..10 * w].iter().all(|c| chroma(c) < 25.0), "the specks' hue is drawn in: {:?}", &colours[..2]);
        for y in 10..12 {
            assert!(colours[y * w..(y + 1) * w].windows(2).all(|p| p[0] == p[1]), "bevel row {y} is even");
        }
    }

    #[test]
    fn health_runs_green_to_red() {
        assert_eq!(health_color(1.0), pal().good);
        assert_eq!(health_color(0.0), pal().bad);
        let half = health_color(0.5);
        assert!(half.r() > 150 && half.g() > 150, "yellow halfway: {half:?}");
    }

    /// A folder of the test's own for pictures.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_hud_skin_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn picture(path: &Path, size: u32) {
        image::RgbaImage::from_pixel(size, size, image::Rgba([40, 60, 90, 255])).save(path).unwrap();
    }

    /// What a context's textures did handed to no renderer (a test's), none left pending.
    fn settle(ctx: &Context) {
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
    }

    /// The texture a skin draws its plates with.
    fn plates(skin: &Skin) -> Option<egui::TextureId> {
        skin.side_tile.as_ref().map(|t| t.texture.id())
    }

    /// A theme's picture is decoded once while its file does not change, the decoded picture
    /// shared by the interfaces that draw it (the battle's HUD and the companion screen's), each of
    /// which makes its texture once: switching sides and back (a spectator) reads nothing again. A
    /// picture changed on disk is read again; and without a theme, the pictures go.
    #[test]
    fn a_themes_pictures_are_read_once_and_shared() {
        let dir = folder("pictures");
        let (arm, core) = (dir.join("arm.png"), dir.join("core.png"));
        picture(&arm, 16);
        picture(&core, 16);
        let vfs = Vfs::new();
        let (battle, companion) = (Context::default(), Context::default());
        let theme_of = |path: &Path| Arc::new(ThemePictures { panel: Some(path.to_path_buf()), bar: None });
        let (arm_theme, core_theme) = (theme_of(&arm), theme_of(&core));
        let mut skin = Skin::default();
        skin.load(&battle, &vfs, "ARM", &arm_theme);
        let first = plates(&skin).expect("the theme's picture behind the plates");
        let decoded_once = decoded(&arm, stamp(&arm)).unwrap();
        // The same side and pictures, frame after frame (any case): nothing made again.
        skin.load(&battle, &vfs, "arm", &Arc::new((*arm_theme).clone()));
        assert_eq!(plates(&skin), Some(first));
        // Another side's picture, and back: the first texture again.
        skin.load(&battle, &vfs, "CORE", &core_theme);
        assert_ne!(plates(&skin), Some(first));
        skin.load(&battle, &vfs, "ARM", &arm_theme);
        assert_eq!(plates(&skin), Some(first), "its texture kept");
        // The companion's HUD: a texture of its own, of the same decoded picture.
        let mut other = Skin::default();
        other.load(&companion, &vfs, "ARM", &arm_theme);
        assert!(plates(&other).is_some());
        assert!(Arc::ptr_eq(&decoded_once, &decoded(&arm, stamp(&arm)).unwrap()), "decoded once for both");
        // Changed on disk: read again, at its new size.
        picture(&arm, 32);
        skin.load(&battle, &vfs, "CORE", &core_theme);
        skin.load(&battle, &vfs, "ARM", &arm_theme);
        assert_ne!(plates(&skin), Some(first));
        assert_eq!(skin.side_tile.as_ref().map(|t| t.size), Some(vec2(32.0, 32.0)));
        // Off the battlefield: they go.
        forget_theme_pictures();
        assert!(DECODED.with_borrow(Vec::is_empty));
        skin.load(&battle, &vfs, "ARM", &Arc::default());
        assert!(skin.pictures.is_empty() && plates(&skin).is_none(), "no theme, no side tiles: TA Reborn's plate");
        drop((skin, other));
        settle(&battle);
        settle(&companion);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A picture that does not read is drawn as no picture (the side's metal), and not read again
    /// frame after frame.
    #[test]
    fn a_picture_that_does_not_read_is_left_out_once() {
        let dir = folder("broken");
        let broken = dir.join("broken.png");
        std::fs::write(&broken, b"not a picture").unwrap();
        let ctx = Context::default();
        let mut skin = Skin::default();
        skin.load(&ctx, &Vfs::new(), "arm", &Arc::new(ThemePictures { panel: Some(broken.clone()), bar: None }));
        assert!(skin.side_tile.is_none());
        assert_eq!(skin.pictures.len(), 1, "kept as none");
        assert!(DECODED.with_borrow(|d| d.iter().any(|(p, _, image)| *p == broken && image.is_none())));
        drop(skin);
        settle(&ctx);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
