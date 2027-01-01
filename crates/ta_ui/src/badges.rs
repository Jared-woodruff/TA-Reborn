//! The achievements' medals, the rank plates and the other pieces of [`crate::mint`] as pages show them: a picture
//! each, struck at the very size it is shown at, lit from the upper left. They are made off the interface's thread and
//! come up a moment later; a piece that is growing or shrinking is shown by the picture there is of it until it rests.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use egui::{Color32, ColorImage, Context, Id, Painter, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};
use ta_config::achievements::{Achievement, Category, Tier};
use ta_config::profiles::Career;

use crate::i18n::n;
use crate::mint::{self, Piece};
use crate::motion;

/// How a medal is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Earned,
    /// On its way, so many hundredths of it: built up to there, in green lines from there on.
    Forming(u8),
    /// Not begun: its plate waits.
    Locked,
    /// A secret not earned yet: the secret's own medal, not its own.
    Secret,
}

impl Look {
    /// How the medal of `achievement` stands in a `career`.
    pub fn of(achievement: &Achievement, career: &Career) -> Look {
        if achievement.is_unlocked(career) {
            return Look::Earned;
        }
        if achievement.hidden {
            return Look::Secret;
        }
        match hundredths(achievement.progress(career) as f32 / achievement.target.max(1) as f32) {
            0 => Look::Locked,
            part => Look::Forming(part.min(99)),
        }
    }

    fn cast(self) -> f32 {
        match self { Look::Earned | Look::Secret => 1.0, Look::Forming(part) => f32::from(part) / 100.0, Look::Locked => 0.0 }
    }
}

/// A share in hundredths, as finely as pictures are kept of what is on its way: all of it and none of it only when it
/// is so.
fn hundredths(cast: f32) -> u8 {
    if cast <= 0.0 { 0 } else if cast >= 1.0 { 100 } else { ((cast * 100.0) as u8).clamp(1, 99) }
}

/// A picture there may be: of what, how much of it earned (hundredths), how many pixels each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Wanted { piece: Piece, cast: u8, side: u16 }

struct Made {
    texture: TextureHandle,
    /// When it came, unless it took the place of another; and when it was last shown (egui's time).
    came: Option<f64>,
    shown: f64,
}

/// The pictures of one context.
#[derive(Default)]
struct Shelf {
    made: HashMap<Wanted, Made>,
    /// Being struck; and asked for while there is one nearly as large, with when that was.
    under_way: Vec<Wanted>,
    asked: Vec<(Wanted, f64)>,
    done: Vec<(Wanted, ColorImage)>,
}

/// The largest picture made (what is larger is a piece turning in the light, or is drawn from this), how long a piece
/// takes to come up (seconds), how long it rests at a size before it is struck anew for that, and how many pictures
/// are kept.
const MOST: f32 = 384.0;
const APPEAR: f32 = 0.16;
const RESTS: f64 = 0.12;
const KEPT: usize = 700;

fn shelf(ctx: &Context) -> Arc<Mutex<Shelf>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Shelf>>>(Id::new("ta_ui::badges")).clone())
}

fn held(shelf: &Mutex<Shelf>) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether every picture asked for has been made (for captures). Those made since are taken in first: what asked for
/// them may not be shown any more.
pub fn idle(ctx: &Context) -> bool {
    let (now, place) = (ctx.input(|i| i.time), shelf(ctx));
    take_in(ctx, &place, now);
    let shelf = held(&place);
    shelf.under_way.is_empty() && shelf.asked.is_empty()
}

/// Makes ready what pieces are struck from on a worker thread, so that the first one shown (an achievement earned in
/// the middle of a battle) comes at once.
pub fn preload() {
    rayon::spawn(mint::make_ready);
}

/// Paints `piece` into `rect` (its cell: a piece leaves a little room round itself), `cast` of it earned (0 to 1), in
/// this `light` (white: as it is).
pub fn paint_piece(ctx: &Context, painter: &Painter, rect: Rect, piece: Piece, cast: f32, light: Color32) {
    show(ctx, painter, rect, piece, cast, light, true);
}

/// [`paint_piece`], but only by a picture there is already: for a piece that is being struck to be turned, and wants
/// none of its own.
pub fn paint_known(ctx: &Context, painter: &Painter, rect: Rect, piece: Piece, cast: f32, light: Color32) {
    show(ctx, painter, rect, piece, cast, light, false);
}

fn show(ctx: &Context, painter: &Painter, rect: Rect, piece: Piece, cast: f32, light: Color32, asks: bool) {
    let scale = ctx.pixels_per_point();
    let pixels = rect.width().max(rect.height()) * scale;
    if !(pixels >= 2.0 && pixels.is_finite()) || light == Color32::TRANSPARENT {
        return;
    }
    let wanted = Wanted { piece, cast: hundredths(cast), side: pixels.min(MOST).round() as u16 };
    let (now, place) = (ctx.input(|i| i.time), shelf(ctx));
    take_in(ctx, &place, now);
    let mut shelf = held(&place);
    if asks && !shelf.made.contains_key(&wanted) {
        let near = nearest(&shelf, wanted);
        let since = match shelf.asked.iter().find(|(known, _)| *known == wanted) {
            Some((_, since)) => *since,
            None => {
                shelf.asked.push((wanted, now));
                now
            }
        };
        // (While it grows there is another size a frame: only one it rests at is worth striking.)
        if near.is_none() || now - since >= RESTS {
            begin(ctx, &place, &mut shelf, wanted);
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(RESTS - (now - since)));
        }
    }
    let Some(key) = Some(wanted).filter(|key| shelf.made.contains_key(key)).or_else(|| nearest(&shelf, wanted)) else { return };
    let exact = key == wanted && pixels <= MOST;
    let Some(made) = shelf.made.get_mut(&key) else { return };
    made.shown = now;
    let come = match made.came {
        Some(came) if !motion::still(ctx) && !motion::reduced(ctx) => motion::progress(now, came, APPEAR),
        _ => 1.0,
    };
    let texture = made.texture.id();
    drop(shelf);
    if come < 1.0 { ctx.request_repaint(); }
    // (A pixel of the picture on a pixel of the display.)
    let at = if exact {
        let first = (rect.min.to_vec2() * scale).round() / scale;
        Rect::from_min_size(first.to_pos2(), egui::Vec2::splat(f32::from(wanted.side) / scale))
    } else {
        rect
    };
    painter.image(texture, at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), light.gamma_multiply(motion::smooth(come)));
}

/// A streak of light crossing `piece` in `rect` from its upper left, `share` of the way (0 to 1), once there is a picture
/// of it: the piece's own metal catching it.
pub fn gleam(ctx: &Context, painter: &Painter, rect: Rect, piece: Piece, share: f32) {
    if share <= 0.0 || share >= 1.0 { return; }
    let place = shelf(ctx);
    let side = (rect.width() * ctx.pixels_per_point()).min(MOST).round() as u16;
    let texture = {
        let shelf = held(&place);
        nearest(&shelf, Wanted { piece, cast: 100, side }).and_then(|key| shelf.made.get(&key)).map(|made| made.texture.id())
    };
    let Some(texture) = texture else { return };
    let bright = Color32::from_rgba_premultiplied(255, 255, 255, 0).gamma_multiply((1.0 - (share * 2.0 - 1.0).powi(2)).sqrt());
    const ROWS: usize = 16;
    let wide = rect.width() * 0.16;
    let mut mesh = egui::Mesh::with_texture(texture);
    for row in 0..=ROWS {
        let y = egui::lerp(rect.y_range(), row as f32 / ROWS as f32);
        // (It leans, and is off the piece at both ends.)
        let middle = egui::lerp(rect.min.x - wide..=rect.max.x + wide, share) + (rect.center().y - y) * 0.45;
        for (k, light) in [(-1.0, Color32::TRANSPARENT), (0.0, bright), (1.0, Color32::TRANSPARENT)] {
            let x = (middle + k * wide).clamp(rect.min.x, rect.max.x);
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2((x - rect.min.x) / rect.width(), (y - rect.min.y) / rect.height()), color: light });
        }
        if row > 0 {
            let at = 3 * row as u32;
            for k in 0..2 {
                mesh.add_triangle(at - 3 + k, at - 2 + k, at + k);
                mesh.add_triangle(at - 2 + k, at + 1 + k, at + k);
            }
        }
    }
    painter.add(mesh);
}

/// The picture there is of the piece wanted that is the most like it: as much of it earned, if there is one.
fn nearest(shelf: &Shelf, wanted: Wanted) -> Option<Wanted> {
    let far = |key: &Wanted| (key.cast.abs_diff(wanted.cast), key.side.abs_diff(wanted.side));
    shelf.made.keys().filter(|key| key.piece == wanted.piece && (key.cast == 0) == (wanted.cast == 0) && (key.cast == 100) == (wanted.cast == 100)).min_by_key(|key| far(key)).copied()
}

fn begin(ctx: &Context, place: &Arc<Mutex<Shelf>>, shelf: &mut Shelf, wanted: Wanted) {
    shelf.asked.retain(|(known, _)| *known != wanted);
    if shelf.under_way.contains(&wanted) {
        return;
    }
    shelf.under_way.push(wanted);
    let (ctx, place) = (ctx.clone(), Arc::downgrade(place));
    rayon::spawn(move || {
        // (Nobody waits for it any more once the context has gone.)
        if place.strong_count() == 0 { return; }
        let picture = mint::picture(wanted.piece, wanted.side.into(), f32::from(wanted.cast) / 100.0);
        if let Some(place) = place.upgrade() {
            held(&place).done.push((wanted, picture));
            ctx.request_repaint();
        }
    });
}

/// Puts what has been made since on the shelf, and takes down what has long not been shown once that is full.
fn take_in(ctx: &Context, place: &Mutex<Shelf>, now: f64) {
    let done = {
        let mut shelf = held(place);
        // (A size asked for once and then no more was one it passed on the way to another.)
        shelf.asked.retain(|(_, since)| now - since < 1.0);
        std::mem::take(&mut shelf.done)
    };
    if done.is_empty() {
        return;
    }
    // (egui is locked while a texture is made: not with the shelf held.)
    let new: Vec<_> = done.into_iter().map(|(wanted, picture)| (wanted, ctx.load_texture(format!("{wanted:?}"), picture, TextureOptions::LINEAR))).collect();
    let mut shelf = held(place);
    for (wanted, texture) in new {
        shelf.under_way.retain(|known| *known != wanted);
        let came = nearest(&shelf, wanted).is_none().then_some(now);
        shelf.made.insert(wanted, Made { texture, came, shown: now });
    }
    if shelf.made.len() > KEPT {
        let mut times: Vec<f64> = shelf.made.values().map(|made| made.shown).collect();
        times.sort_by(f64::total_cmp);
        let old = times[times.len() / 2];
        shelf.made.retain(|_, made| made.shown > old);
    }
}

/// Paints the medal of the achievement at `index` of the catalogue into `rect`.
pub fn paint(ctx: &Context, painter: &Painter, rect: Rect, index: usize, look: Look) {
    paint_piece(ctx, painter, rect, if look == Look::Secret { Piece::Secret } else { Piece::Medal(index) }, look.cast(), Color32::WHITE);
}

/// Paints the plate of the rank of `grade` (its place in `RANKS`) into `rect`.
pub fn paint_insignia(ctx: &Context, painter: &Painter, rect: Rect, grade: usize) {
    paint_piece(ctx, painter, rect, Piece::Insignia(grade.min(ta_config::profiles::RANKS.len() - 1)), 1.0, Color32::WHITE);
}

/// The plate of a rank's `grade`, `size` points across.
pub fn insignia(ui: &mut Ui, grade: usize, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) { paint_insignia(ui.ctx(), ui.painter(), rect, grade); }
    response
}

/// An achievement's medal, `size` points across.
pub fn badge(ui: &mut Ui, achievement: &Achievement, size: f32, look: Look) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) { paint(ui.ctx(), ui.painter(), rect, achievement.index(), look); }
    response
}

/// The colour of a tier's metal, for its name and its bars.
pub fn tier_color(tier: Tier) -> Color32 {
    match tier {
        Tier::Bronze => Color32::from_rgb(206, 132, 78),
        Tier::Silver => Color32::from_rgb(200, 206, 214),
        Tier::Gold => Color32::from_rgb(222, 208, 140),
        Tier::Platinum => Color32::from_rgb(168, 206, 236),
    }
}

pub fn tier_label(tier: Tier) -> &'static str {
    match tier { Tier::Bronze => n("BRONZE"), Tier::Silver => n("SILVER"), Tier::Gold => n("GOLD"), Tier::Platinum => n("PLATINUM") }
}

pub fn category_label(category: Category) -> &'static str {
    match category {
        Category::Campaign => n("CAMPAIGN"), Category::Skirmish => n("SKIRMISH"), Category::Multiplayer => n("MULTIPLAYER"),
        Category::Battle => n("BATTLE"), Category::Industry => n("INDUSTRY"), Category::Service => n("SERVICE"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::achievements;

    /// A medal on its way shows how far it is, from the first step on, and never as earned before it is.
    #[test]
    fn a_medal_looks_as_far_as_it_is() {
        let mut career = Career::default();
        let long = achievements::ALL.iter().find(|a| !a.hidden && a.target >= 200 && a.progress(&career) == 0).expect("one that takes long");
        assert_eq!(Look::of(long, &career), Look::Locked);
        let secret = achievements::ALL.iter().find(|a| a.hidden).expect("a secret");
        assert_eq!(Look::of(secret, &career), Look::Secret);
        career.achievements.insert(secret.id.to_string(), 5);
        assert_eq!(Look::of(secret, &career), Look::Earned);
        assert_eq!([0.0, 0.0001, 0.5, 0.9999, 1.0, 7.0].map(hundredths), [0, 1, 50, 99, 100, 100]);
    }

    /// A picture is struck off the interface's thread and stays; one that only passes a size is not struck for it, one
    /// that rests there is, and until then the one there is stands in for it.
    #[test]
    fn a_picture_comes_and_stays() {
        let ctx = Context::default();
        let mut time = 0.0;
        // How many pictures a frame draws, with a medal this large in it.
        let mut frame = |size: f32| {
            time += 1.0 / 60.0;
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| paint_piece(ui.ctx(), &ui.painter().clone(), Rect::from_min_size(pos2(4.0, 4.0), egui::Vec2::splat(size)), Piece::Medal(1), 1.0, Color32::WHITE));
            output.textures_delta.clear();
            output.shapes.iter().filter(|clipped| matches!(&clipped.shape, egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default())
                || matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.brush.is_some())).count()
        };
        assert_eq!(frame(40.0), 0);
        let settle = |frame: &mut dyn FnMut(f32) -> usize, size: f32| {
            let since = std::time::Instant::now();
            while !idle(&ctx) || frame(size) == 0 {
                assert!(since.elapsed().as_secs() < 30, "it is never struck");
                std::thread::sleep(Duration::from_millis(2));
                frame(size);
            }
        };
        settle(&mut frame, 40.0);
        let sides = || held(&shelf(&ctx)).made.keys().map(|key| key.side).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(sides().into_iter().collect::<Vec<_>>(), [40]);
        for size in 41..52 { assert_eq!(frame(size as f32), 1, "{size}"); }
        assert_eq!(sides().len(), 1);
        for _ in 0..12 { assert_eq!(frame(52.0), 1); }
        settle(&mut frame, 52.0);
        assert_eq!(sides().into_iter().collect::<Vec<_>>(), [40, 52]);
    }

    /// One that is not shown any more by the time it is struck is taken in all the same: nobody waits for it for good.
    #[test]
    fn a_picture_comes_though_its_page_was_left() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| paint_piece(ui.ctx(), &ui.painter().clone(), Rect::from_min_size(pos2(4.0, 4.0), egui::Vec2::splat(40.0)), Piece::Medal(2), 1.0, Color32::WHITE));
        output.textures_delta.clear();
        assert!(held(&shelf(&ctx)).made.is_empty());
        let since = std::time::Instant::now();
        while !idle(&ctx) {
            assert!(since.elapsed().as_secs() < 120, "it is waited for still");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(held(&shelf(&ctx)).made.len(), 1);
    }
}
