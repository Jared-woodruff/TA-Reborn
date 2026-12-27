//! The modern HUD's materials: the etched wall its column and bars stand on ([`Ground`]), the
//! screens in thin conduits its panels are ([`screen`]), worn plates to press, bars between rails
//! and recessed ones. A mod's interface theme's pictures ([`ThemePictures`]) take the wall's place:
//! decoded once while their files do not change, the decoded pictures shared by the battle's HUD and
//! the companion screen's, each of which keeps its textures of them.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use egui::{Color32, ColorImage, Context, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2};
use ta_ui::metal::{self, Slab};
use ta_ui::steel::{Lamp, Works};
use crate::theme::{Palette, pal, retinted};

/// A mod's interface theme's pictures for the side shown (`mod_theme`): the modern HUD's column
/// (`panel`) and its bars (`bar`) stand on them in place of the etched wall. Shared by the HUDs that
/// draw them (the battle's and the companion screen's): a new one only when they change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemePictures {
    pub panel: Option<PathBuf>,
    pub bar: Option<PathBuf>,
}

/// The parts of the battle's interface that stand on the wall: the column, and the bars over and under the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground { Column, Bar, Foot }

impl Ground {
    /// The wall's colour here: darker under the letters of the bars, the light falling from above.
    fn lit(self, wall: Color32) -> Color32 {
        let share = match self { Ground::Column => 0.9, Ground::Bar => 0.76, Ground::Foot => 0.62 };
        let [r, g, b] = [wall.r(), wall.g(), wall.b()].map(|c| (f32::from(c) * share).round() as u8);
        Color32::from_rgb(r, g, b)
    }
}

/// How many of a theme's pictures are kept made, decoded (shared by the HUDs) and as each HUD's
/// textures: a theme's own two and its sides' (a spectator switching sides finds them again).
const PICTURES_KEPT: usize = 8;

/// A mod's interface theme's pictures as this interface draws them (none: the etched wall).
#[derive(Default)]
pub struct Skin {
    theme: Arc<ThemePictures>,
    panel: Option<Tile>,
    bar: Option<Tile>,
    /// Those made in this interface, by file and its stamp, the last used first: a side switched to
    /// and back to again, a spectator's, is not read again.
    pictures: Vec<(PathBuf, Stamp, Option<Tile>)>,
}

#[derive(Clone)]
struct Tile {
    texture: TextureHandle,
    size: Vec2,
}

impl Skin {
    /// The pictures of `theme`, that of the side shown (made again when they change; those made before kept).
    pub fn load(&mut self, ctx: &Context, theme: &Arc<ThemePictures>) {
        // (Each frame: compared as they are, nothing made unless they changed.)
        if Arc::ptr_eq(&self.theme, theme) || *self.theme == **theme {
            return;
        }
        if theme.panel.is_none() && theme.bar.is_none() {
            // (No theme: its pictures go.)
            self.pictures.clear();
        }
        self.panel = theme.panel.as_deref().and_then(|path| self.picture(ctx, path));
        self.bar = theme.bar.as_deref().and_then(|path| self.picture(ctx, path));
        self.theme = theme.clone();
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

    /// What a part of the battle's interface stands on, over `rect`: a mod's interface theme's picture where it gives one,
    /// else the etched wall.
    pub fn ground(&self, ctx: &Context, rect: Rect, part: Ground) -> Shape {
        match if part == Ground::Column { &self.panel } else { &self.bar } {
            Some(tile) => tiled(tile, rect, part == Ground::Column),
            None => ta_ui::steel::cool_wall(ctx, rect, part.lit(pal().bg)),
        }
    }
}

/// One of the HUD's panels over `rect` (the companion screen's, the economy's): a screen, its glass in thin conduits.
pub fn screen(ctx: &Context, rect: Rect) -> Shape {
    metal::screen(ctx, rect, SCREEN_FRAME, pal().panel, &[])
}

/// How far in from a [`screen`]'s edges what it shows may begin.
pub fn screen_inset() -> f32 {
    metal::pipe_inset(SCREEN_FRAME)
}

/// How thick a [`screen`]'s frame is.
const SCREEN_FRAME: f32 = 3.0;

/// A theme's picture over `rect`, repeated across it, and down it too when `repeat_down` (else stretched to its height).
fn tiled(tile: &Tile, rect: Rect, repeat_down: bool) -> Shape {
    // (Stretched down, its first and last rows' middles at the ends: smoothly drawn, the texture wrapping, half a row of the
    // other end would show at each.)
    let (v0, v1) = if repeat_down { (rect.min.y / tile.size.y, rect.max.y / tile.size.y) } else { (0.5 / tile.size.y, 1.0 - 0.5 / tile.size.y) };
    let uv = Rect::from_min_max(pos2(rect.min.x / tile.size.x, v0), pos2(rect.max.x / tile.size.x, v1));
    Shape::image(tile.texture.id(), rect, uv, Color32::WHITE)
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

/// A name's lettering on glass (the chosen unit's, the forces'): worn cream, moved with a theme's titles (`accent`).
pub fn name_ink() -> Color32 {
    retinted(Palette::REBORN.button_text, Palette::REBORN.accent, pal().accent)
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

    /// The texture a skin's column stands on.
    fn plates(skin: &Skin) -> Option<egui::TextureId> {
        skin.panel.as_ref().map(|t| t.texture.id())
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
        let (battle, companion) = (Context::default(), Context::default());
        let theme_of = |path: &Path| Arc::new(ThemePictures { panel: Some(path.to_path_buf()), bar: None });
        let (arm_theme, core_theme) = (theme_of(&arm), theme_of(&core));
        let mut skin = Skin::default();
        skin.load(&battle, &arm_theme);
        let first = plates(&skin).expect("the theme's picture under the column");
        let decoded_once = decoded(&arm, stamp(&arm)).unwrap();
        // The same pictures, frame after frame: nothing made again.
        skin.load(&battle, &Arc::new((*arm_theme).clone()));
        assert_eq!(plates(&skin), Some(first));
        // Another side's picture, and back: the first texture again.
        skin.load(&battle, &core_theme);
        assert_ne!(plates(&skin), Some(first));
        skin.load(&battle, &arm_theme);
        assert_eq!(plates(&skin), Some(first), "its texture kept");
        // The companion's HUD: a texture of its own, of the same decoded picture.
        let mut other = Skin::default();
        other.load(&companion, &arm_theme);
        assert!(plates(&other).is_some());
        assert!(Arc::ptr_eq(&decoded_once, &decoded(&arm, stamp(&arm)).unwrap()), "decoded once for both");
        // Changed on disk: read again, at its new size.
        picture(&arm, 32);
        skin.load(&battle, &core_theme);
        skin.load(&battle, &arm_theme);
        assert_ne!(plates(&skin), Some(first));
        assert_eq!(skin.panel.as_ref().map(|t| t.size), Some(vec2(32.0, 32.0)));
        // Off the battlefield: they go.
        forget_theme_pictures();
        assert!(DECODED.with_borrow(Vec::is_empty));
        skin.load(&battle, &Arc::default());
        assert!(skin.pictures.is_empty() && plates(&skin).is_none(), "no theme: the etched wall");
        drop((skin, other));
        settle(&battle);
        settle(&companion);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A picture that does not read is drawn as no picture (the etched wall), and not read again
    /// frame after frame.
    #[test]
    fn a_picture_that_does_not_read_is_left_out_once() {
        let dir = folder("broken");
        let broken = dir.join("broken.png");
        std::fs::write(&broken, b"not a picture").unwrap();
        let ctx = Context::default();
        let mut skin = Skin::default();
        skin.load(&ctx, &Arc::new(ThemePictures { panel: Some(broken.clone()), bar: None }));
        assert!(skin.panel.is_none());
        assert_eq!(skin.pictures.len(), 1, "kept as none");
        assert!(DECODED.with_borrow(|d| d.iter().any(|(p, _, image)| *p == broken && image.is_none())));
        drop(skin);
        settle(&ctx);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
