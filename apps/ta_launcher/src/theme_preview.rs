//! A mod's interface theme as the HUD of its battles wears it: a corner of that HUD, small, in the theme's colours and
//! its pictures. Its column at the left (the map, ORDERS and BUILD), the bar over the battlefield with the stores of
//! metal and energy, and on the battlefield one of its screens. Drawn of the same steel, plates, letters and bars the
//! game draws (`ta_ui`), as `apps/ta_game/src/hud` lays them out.

use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, TextureHandle, Ui, pos2, vec2};
use ta_ui::i18n::{n, t};
use ta_ui::metal::{self, Slab};
use ta_ui::steel::{self, Lamp, Piece, Works};
use ta_ui::theme::{Palette, display, retinted, strong, value};

/// How high the picture is, and in it the bar over the battlefield; the least and the most its column is wide.
pub const HEIGHT: f32 = 140.0;
const BAR: f32 = 34.0;
const COLUMN: (f32, f32) = (82.0, 124.0);
/// How thick its conduits are (`ta_ui::steel`'s weights), and what the column keeps clear at its edges.
const WEIGHT: f32 = 0.62;
const EDGE: f32 = 6.0;
/// One of the column's plates.
const PLATE: f32 = 19.0;

/// A theme's pictures, each to be repeated a texel a point: the column's, and the bar's.
#[derive(Clone, Copy, Default)]
pub struct Pictures<'a> {
    pub column: Option<&'a TextureHandle>,
    pub bar: Option<&'a TextureHandle>,
}

/// Draws the corner of a HUD over `rect` in `p`'s colours.
pub fn paint(ui: &Ui, rect: Rect, p: &Palette, pictures: Pictures) {
    let painter = ui.painter_at(rect);
    let column = rect.with_max_x((rect.left() + (rect.width() * 0.32).clamp(COLUMN.0, COLUMN.1)).round());
    let bar = Rect::from_min_max(pos2(column.right(), rect.top()), pos2(rect.right(), rect.top() + BAR));
    let field = Rect::from_min_max(bar.left_bottom(), rect.max);
    painter.rect_filled(field, 0.0, p.bg_deep);
    painter.add(ground(&painter, column, pictures.column, true, darker(p.bg, 0.9)));
    painter.add(ground(&painter, bar, pictures.bar, false, darker(p.bg, 0.76)));
    // The conduits round the battlefield, sleeved where they meet.
    let (post, row) = (column.right() - steel::half(WEIGHT), bar.bottom() - steel::half(WEIGHT));
    let mut works = Works::new(ui.ctx(), WEIGHT);
    works.of(rect);
    works.shade_inside(Rect::from_min_max(pos2(column.right(), bar.bottom()), rect.max + vec2(30.0, 30.0)), 6.0, 0.5);
    works.conduit(pos2(post, row), pos2(rect.right() + 8.0, row));
    works.conduit(pos2(post, rect.top() - 8.0), pos2(post, rect.bottom() + 8.0));
    works.put(Piece::SleeveV, pos2(post, row));
    painter.add(works.done());
    let inside = Rect::from_min_max(column.min + vec2(EDGE, EDGE), pos2(post - steel::half(WEIGHT) - 4.0, column.bottom() - EDGE));
    the_column(&painter, inside, p);
    stores(&painter, Rect::from_min_max(bar.min + vec2(9.0, 0.0), pos2(bar.right() - 9.0, row - steel::half(WEIGHT))), p);
    screen(&painter, field.shrink2(vec2(9.0, 9.0)), p);
}

/// What a part of the HUD stands on: the theme's picture, repeated across it (and down it, else stretched to its height),
/// or the etched wall.
fn ground(painter: &Painter, rect: Rect, picture: Option<&TextureHandle>, down: bool, wall: Color32) -> Shape {
    let Some(picture) = picture else { return steel::cool_wall(painter.ctx(), rect, wall) };
    let size = picture.size_vec2().max(vec2(1.0, 1.0));
    let (top, foot) = if down { (0.0, rect.height() / size.y) } else { (0.5 / size.y, 1.0 - 0.5 / size.y) };
    Shape::image(picture.id(), rect, Rect::from_min_max(pos2(0.0, top), pos2(rect.width() / size.x, foot)), Color32::WHITE)
}

/// `colour` with so much of its light.
fn darker(colour: Color32, share: f32) -> Color32 {
    let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(|c| (f32::from(c) * share).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// The size, `most` or smaller, at which `words` are at most `room` wide together.
fn fitted(painter: &Painter, words: &[&str], font: fn(f32) -> FontId, most: f32, room: f32) -> f32 {
    let wide: f32 = words.iter().map(|word| painter.layout_no_wrap(t(word).to_string(), font(most), Color32::WHITE).size().x).sum();
    (most * (room / wide.max(1.0))).min(most)
}

/// The column's map, its marks in the colours they have there, over ORDERS (chosen, its lamp alight) and BUILD.
fn the_column(painter: &Painter, rect: Rect, p: &Palette) {
    let map = rect.with_max_y(rect.bottom() - 2.0 * (PLATE + 4.0));
    let glass = steel::frame_path(map, WEIGHT).shrink(steel::half(WEIGHT));
    let mut works = Works::new(painter.ctx(), WEIGHT);
    works.of(map).glass(glass, p.panel);
    painter.add(works.done());
    let at = |x: f32, y: f32| pos2((glass.left() + glass.width() * x).round(), (glass.top() + glass.height() * y).round());
    for (x, y, colour) in [(0.2, 0.74, p.good), (0.3, 0.6, p.good), (0.36, 0.8, p.good), (0.56, 0.4, p.info), (0.7, 0.62, p.info), (0.8, 0.24, p.bad), (0.68, 0.16, p.bad)] {
        painter.rect_filled(Rect::from_center_size(at(x, y), vec2(3.0, 3.0)), 0.0, colour);
    }
    let mut works = Works::new(painter.ctx(), WEIGHT);
    works.of(map).shade_inside(glass, 5.0, 0.5);
    works.frame(map);
    painter.add(works.done());
    let words = [n("ORDERS"), n("BUILD")];
    let size = words.map(|word| fitted(painter, &[word], strong, 11.0, rect.width() - 16.0)).into_iter().fold(11.0, f32::min);
    for (k, word) in words.into_iter().enumerate() {
        let plate = Rect::from_min_size(pos2(rect.left(), rect.bottom() - PLATE - (1 - k) as f32 * (PLATE + 4.0)), vec2(rect.width(), PLATE));
        painter.add(metal::slab_slim(painter.ctx(), plate, Slab::Plate, 0.0, false));
        let lamp = Rect::from_min_max(pos2(plate.left() + 6.0, plate.bottom() - 4.5), pos2(plate.right() - 6.0, plate.bottom() - 2.5));
        let mut works = Works::new(painter.ctx(), WEIGHT);
        works.fill(lamp.expand(1.0), Color32::from_black_alpha(150));
        works.one_lamp(lamp, if k == 0 { 1.0 } else { 0.0 }, Lamp::Own(p.live));
        painter.add(works.done());
        let galley = painter.layout_no_wrap(t(word).to_string(), strong(size), Color32::WHITE);
        metal::slab_text(painter, plate.center() - vec2(0.0, 1.5), galley, if k == 0 { p.button_text } else { darker(p.button_text, 0.73) }, false);
    }
}

/// The stores of metal and energy side by side along the bar: each name in its letters of light, its bar, and where there
/// is room what comes in over what goes out.
fn stores(painter: &Painter, rect: Rect, p: &Palette) {
    const APART: f32 = 12.0;
    let own = Palette::REBORN;
    let half = (rect.width() - APART) / 2.0;
    let names = [n("METAL"), n("ENERGY")];
    let size = fitted(painter, &names, display, 17.0, (rect.width() - APART) * 0.6);
    let rates = [["+12.4", "-8.0"], ["+106", "-41"]];
    let rated = half > 128.0;
    for (k, (name, ink, colour, reborn, share)) in [(names[0], metal::METAL_LETTERS, p.metal_bar, own.metal_bar, 0.72), (names[1], metal::ENERGY_LETTERS, p.energy_bar, own.energy_bar, 0.45)].into_iter().enumerate() {
        let left = rect.left() + k as f32 * (half + APART);
        let galley = painter.layout_no_wrap(t(name).to_string(), display(size), Color32::WHITE);
        let (top, foot) = metal::cap_band(&galley);
        let y = rect.center().y;
        // (Each bar takes what its name leaves of its half.)
        let bar = Rect::from_min_max(pos2((left + galley.size().x + 7.0).round(), y - 4.0), pos2((left + half - if rated { 34.0 } else { 0.0 }).round(), y + 4.0));
        metal::graded(painter, pos2(left, y - (top + foot) / 2.0), galley, &ink.map(|(at, shade)| (at, retinted(shade, reborn, colour))));
        painter.add(metal::railed_bar(bar, share, colour));
        if rated {
            for (row, (words, colour)) in rates[k].into_iter().zip([p.good, p.steel]).enumerate() {
                let words = painter.layout_no_wrap(words.to_string(), value(9.0), colour);
                painter.galley(pos2(bar.right() + 5.0, y - 5.5 + 11.0 * row as f32 - words.size().y / 2.0), words, colour);
            }
        }
    }
}

/// One of the HUD's screens over `rect`: two rows, each a name and what is said of it in the colours those have, its
/// health a bar at its foot.
fn screen(painter: &Painter, rect: Rect, p: &Palette) {
    painter.add(metal::screen(painter.ctx(), rect, 3.0, p.panel, &[]));
    let inside = rect.shrink(metal::pipe_inset(3.0) + 3.0);
    let tall = inside.height() / 2.0;
    let captions = [n("COMMANDER"), n("UNDER ATTACK")];
    let size = captions.map(|word| fitted(painter, &[word], strong, 10.0, inside.width())).into_iter().fold(10.0, f32::min);
    for (k, (name, share, caption, ink, health)) in [("ARM", 1.0, captions[0], p.steel, p.good), ("CORE", 0.35, captions[1], p.bad, p.bad)].into_iter().enumerate() {
        let row = Rect::from_min_size(inside.min + vec2(0.0, k as f32 * tall), vec2(inside.width(), tall));
        if k > 0 { painter.add(metal::seam(row.x_range(), row.top())); }
        let name = painter.layout_no_wrap(name.to_string(), display(14.0), p.accent);
        let figure = painter.layout_no_wrap(format!("{:.0}%", share * 100.0), value(11.5), p.text);
        let caption = painter.layout_no_wrap(t(caption).to_string(), strong(size), ink);
        let line = |galley: &egui::Galley, x: f32, middle: f32| -> Pos2 { pos2(x, middle - galley.size().y / 2.0) };
        let (first, second) = (row.top() + tall * 0.29, row.top() + tall * 0.64);
        painter.galley(line(&name, row.left(), first), name, p.accent);
        painter.galley(line(&figure, row.right() - figure.size().x, first), figure, p.text);
        painter.galley(line(&caption, row.left(), second), caption, ink);
        painter.add(metal::slim_bar(Rect::from_min_max(pos2(row.left(), row.bottom() - 6.0), pos2(row.right(), row.bottom() - 2.0)), share, health));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its words keep inside it, clear of each other, in every language and as wide as the details come to be.
    #[test]
    fn its_words_keep_apart() {
        crate::app::driven::in_every_language("theme_preview::tests::its_words_keep_apart", || {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            for width in [214.0, 240.0, 320.0, 460.0] {
                let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(width, HEIGHT));
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(500.0, 200.0))), max_texture_side: Some(8192), ..Default::default() };
                let output = ctx.run_ui(input, |ui| paint(ui, rect, &Palette::REBORN, Pictures::default()));
                let mut words: Vec<(String, Rect)> = Vec::new();
                fn read(shape: &Shape, words: &mut Vec<(String, Rect)>) {
                    match shape {
                        Shape::Vec(shapes) => shapes.iter().for_each(|shape| read(shape, words)),
                        // (The letters' shadows and edges, painted before them, lie a point or two off.)
                        Shape::Text(text) if !words.iter().any(|(said, at)| said == text.galley.text() && at.center().distance(text.visual_bounding_rect().center()) < 4.0) => words.push((text.galley.text().to_string(), text.visual_bounding_rect())),
                        _ => {}
                    }
                }
                output.shapes.iter().for_each(|clipped| read(&clipped.shape, &mut words));
                assert!(words.len() >= 10, "{words:?}");
                for (k, (said, at)) in words.iter().enumerate() {
                    assert!(rect.expand(1.0).contains_rect(*at), "{width} wide: {said} at {at:?} leaves {rect:?}");
                    for (other, place) in &words[k + 1..] {
                        assert!(!at.shrink(1.0).intersects(place.shrink(1.0)), "{width} wide: {said} at {at:?} over {other} at {place:?}");
                    }
                }
                output.drop_without_applying_deltas();
            }
        });
    }
}
