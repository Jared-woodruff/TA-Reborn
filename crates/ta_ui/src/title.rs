//! The title menu's page: the great logo ([`crate::logo::great`]) on the wall of etched plates, both sides' signs behind it,
//! and the menu's plates under it, three in a row, hung in conduits of steel; or, over a picture the caller draws (the
//! title's film, a battle, a menu theme's pictures), the logo small at the upper left and the same plates along the foot.
//!
//! While the game itself loads, its name is built in the sky over a world at war ([`crate::loading::opening`]), smaller and
//! higher than here, clear of the world's edge; the title has it from there ([`between`]): one name on both, never away.

use egui::{Color32, Context, CursorIcon, Painter, Pos2, Rangef, Rect, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};

use crate::hall::{self, Sign, Stands};
use crate::i18n::t;
use crate::logo::{self, Built};
use crate::metal::{self, Slab};
use crate::motion::{clamp01, in_out_cubic, lerp};
use crate::seasonal::{self, Ledge, Sides};
use crate::sound::{self, UiSound};
use crate::steel::{Lamp, Piece, Works};
use crate::theme::*;
use crate::widgets::{self, GreatLook};

/// What the title stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// The wall, over the whole window.
    #[default]
    Wall,
    /// A picture the caller draws.
    Picture,
}

/// The menu's plates: so many in a row, so many rows.
pub const ACROSS: usize = 3;
pub const ROWS: usize = 2;
pub const ENTRIES: usize = ACROSS * ROWS;

/// The least scale there are signs and conduits at.
const LEAST_STEEL: f32 = 0.5;

/// How large everything on the title is over a window of `screen` (1: at 1600 by 900).
fn scale_of(screen: Rect) -> f32 { (screen.height() / 900.0).min(screen.width() / 1600.0).clamp(0.2, 2.2) }

/// Where everything on the title is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub ground: Ground,
    pub scale: f32,
    /// The great logo's plate.
    pub plate: Rect,
    /// What is said of an entry ([`say`]), over the middle ones.
    pub words: Rect,
    /// The menu's plates, row after row.
    pub entries: [Rect; ENTRIES],
    /// Under them: the version, or the way back out of a list.
    pub foot: Rect,
}

impl Layout {
    pub fn new(screen: Rect, ground: Ground) -> Layout {
        let s = scale_of(screen);
        let at_least = |points: f32, least: f32| (points * s).max(least);
        // Down from the logo's plate: the words, the rows, the foot.
        let (high, between) = (at_least(46.0, 30.0).round(), at_least(19.0, 7.0).round());
        let (over_words, words, over_rows) = (at_least(32.0, 8.0), at_least(50.0, 38.0), at_least(24.0, 7.0));
        let (over_foot, foot, edge) = (at_least(23.0, 7.0), at_least(42.0, 28.0), at_least(24.0, 6.0));
        let below = over_words + words + over_rows + ROWS as f32 * high + (ROWS - 1) as f32 * between + over_foot + foot + edge;
        let (plate, top) = match ground {
            // As large as there is room for over them, all of it in the window's middle. (Over it the commander's card
            // stands in the corner: in a small window it reaches past the plate's end.)
            Ground::Wall => {
                let head = at_least(66.0, 56.0);
                let wide = ((screen.height() - below - head) / logo::plate_height(1.0)).min(screen.width() * 0.72).max(0.0);
                let size = vec2(wide, logo::plate_height(wide));
                let top = screen.min.y + head + ((screen.height() - head - size.y - below) * 0.5).max(0.0);
                (Rect::from_min_size(pos2(screen.center().x - wide * 0.5, top), size), top + size.y + over_words)
            }
            Ground::Picture => {
                let wide = at_least(460.0, 210.0).min(screen.width() * 0.6);
                let at = screen.min + vec2(at_least(56.0, 12.0), at_least(36.0, 10.0));
                (Rect::from_min_size(at, vec2(wide, logo::plate_height(wide))), screen.max.y - below + over_words)
            }
        };
        let rows = top + words + over_rows;
        // Across: the outer plates and the middle one, a little wider, as wide as their words need them.
        let gap = at_least(60.0, 8.0);
        let (outer, middle) = (at_least(280.0, 172.0), at_least(320.0, 196.0));
        let fit = ((screen.width() - 2.0 * at_least(40.0, 8.0) - 2.0 * gap) / (2.0 * outer + middle)).min(1.0);
        let (outer, middle) = (outer * fit, middle * fit);
        let x = screen.center().x;
        let entries = std::array::from_fn(|k| {
            let (across, down) = (k % ACROSS, k / ACROSS);
            let (from, wide) = [(x - middle * 0.5 - gap - outer, outer), (x - middle * 0.5, middle), (x + middle * 0.5 + gap, outer)][across];
            Rect::from_min_size(pos2(from.round(), (rows + down as f32 * (high + between)).round()), vec2(wide.round(), high))
        });
        let wide = (2.0 * outer + middle + 2.0 * gap).min(screen.width() - 2.0 * at_least(40.0, 8.0));
        let line = |y: f32, high: f32| Rect::from_min_size(pos2(x - wide * 0.5, y), vec2(wide, high));
        let under = rows + ROWS as f32 * high + (ROWS - 1) as f32 * between + over_foot;
        Layout { ground, scale: s, plate, words: line(top, words), entries, foot: line(under, foot) }
    }
}

// ---- What it stands on -----------------------------------------------------------------------

/// Where the pages of a game have words straight on the menus' wall, in a window of this size.
type Pages = fn(Rect) -> Vec<Rect>;

fn pages() -> egui::Id { egui::Id::new("ta_ui::title::pages") }

/// Tells `ctx` where the game's own pages have words straight on the menus' wall (once, before the first of it is seen).
pub fn set_pages(ctx: &Context, on_the_wall: Pages) { ctx.data_mut(|d| d.insert_temp(pages(), on_the_wall)); }

/// What the menus' wall goes by: where the title's words stand (along its foot from one side of the window to the other),
/// the loading screen's, and those of the game's pages that have theirs straight on it ([`set_pages`]). One wall for them
/// all: it stays as it is while one gives way to another.
pub fn stands(ctx: &Context, screen: Rect) -> Stands {
    let layout = Layout::new(screen, Ground::Wall);
    let foot = Rect::from_x_y_ranges(screen.x_range(), layout.foot.y_range());
    let pages = ctx.data(|d| d.get_temp::<Pages>(pages())).map_or_else(Vec::new, |on_the_wall| on_the_wall(screen));
    Stands { column: None, words: [layout.words, foot, crate::loading::words(screen)].into_iter().chain(pages).collect() }
}

fn corner() -> egui::Id { egui::Id::new("ta_ui::title::corner") }

/// Tells `ctx` what stands in the title's upper corner in this frame (the commander's plate): nothing hangs behind it.
pub fn set_corner(ctx: &Context, stands: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(corner(), (pass, stands)));
}

/// The hall over `screen`, both sides' signs on its wall either side of the great plate, as far as they are to be seen
/// (`signs`, 0 to 1: none of them behind a page), and in season what hangs there with them, before the season's air.
pub fn wall(painter: &Painter, screen: Rect, signs: f32) {
    let seen = signs;
    let layout = Layout::new(screen, Ground::Wall);
    // (Each half beside the plate, in a window with the room for that.)
    let side = 268.0 * layout.scale;
    let beside = (screen.width() - layout.plate.width()) * 0.5;
    let ctx = painter.ctx();
    let signs = [layout.plate.min.x - side * 0.47, layout.plate.max.x + side * 0.47]
        .map(|x| Rect::from_center_size(pos2(x, layout.plate.center().y), Vec2::splat(side)));
    let room = layout.scale >= LEAST_STEEL && beside >= side * 0.8;
    let [arm, core] = seasonal::signs(ctx, signs, layout.plate);
    let hung = [(arm, true), (core, false)].map(|(rect, arm)| Sign { rect, arm, strength: seen, plate: None });
    hall::paint(painter, screen, &stands(ctx, screen), if room { &hung } else { &[] });
    if seen > 0.0 {
        let mut painter = painter.clone();
        painter.multiply_opacity(seen);
        let card = ctx.data(|d| d.get_temp::<(u64, Rect)>(corner())).filter(|(pass, _)| pass + 2 > ctx.cumulative_pass_nr()).map(|(_, card)| card);
        let stands: Vec<Rect> = card.into_iter().chain([logo::hat(layout.plate)]).collect();
        seasonal::sides(&painter, &Sides { window: screen, size: layout.scale, signs: room.then_some(signs), plate: layout.plate, stands: &stands, foot: screen.max.y - layout.foot.max.y - 2.0 });
    }
    seasonal::background(painter, screen);
}

/// The shade along a picture's foot that the menu's words and plates stand on, `amount` of it (0 to 1).
pub fn shade(painter: &Painter, screen: Rect, layout: &Layout, amount: f32) {
    let mut painter = painter.clone();
    painter.multiply_opacity(amount);
    let from = layout.words.min.y - 190.0 * layout.scale;
    painter.add(crate::loading::battle::shade(Rect::from_min_max(pos2(screen.min.x, from), screen.max), vec2(0.0, 1.0), 0.94));
}

/// The conduits the menu's plates hang in: along both rows, and off the window from their ends (on the wall by either
/// side, behind the great plate's feet; over a picture by its foot).
pub fn steelwork(painter: &Painter, screen: Rect, layout: &Layout) {
    let s = layout.scale;
    if s < LEAST_STEEL { return; }
    let mut works = Works::new(painter.ctx(), s);
    let under = 6.0 * s;
    // (What something can lie on, in season, and where one goes on down.)
    let (mut ledges, mut turns_down) = (Vec::new(), Vec::new());
    for row in layout.entries.chunks(ACROSS) {
        for pair in row.windows(2) {
            let y = pair[0].center().y;
            works.conduit(pos2(pair[0].max.x - under, y), pos2(pair[1].min.x + under, y));
            ledges.push(Ledge { across: Rangef::new(pair[0].max.x, pair[1].min.x), y, below: 0.0 });
        }
    }
    let (first, second) = (layout.entries[0], layout.entries[ACROSS]);
    let beyond = 24.0 * s;
    // (Room for both turns beside the rows, else the conduits run straight off the window.)
    let turns = first.min.x - screen.min.x > 124.0 * s;
    for side in [-1.0, 1.0] {
        let (edge, out) = if side < 0.0 { (first.min.x, screen.min.x - beyond) } else { (layout.entries[ACROSS - 1].max.x, screen.max.x + beyond) };
        let (y, z) = (first.center().y, second.center().y);
        if !turns {
            for y in [y, z] { works.conduit(pos2(edge - side * under, y), pos2(out, y)); }
            continue;
        }
        // (Which way each corner opens: towards the rows, or off the window.)
        let [inward_up, outward_down, inward_down] = if side < 0.0 { [Piece::BottomLeft, Piece::TopRight, Piece::TopLeft] } else { [Piece::BottomRight, Piece::TopLeft, Piece::TopRight] };
        let (near, far) = (edge + side * 61.0 * s, edge + side * 100.0 * s);
        works.conduit(pos2(edge - side * under, z), pos2(far, z));
        works.conduit(pos2(far, z), pos2(far, screen.max.y + beyond));
        works.put(inward_down, pos2(far, z));
        turns_down.push((pos2(far, z), side < 0.0));
        works.conduit(pos2(edge - side * under, y), pos2(near, y));
        if layout.ground == Ground::Wall {
            let up = lerp(layout.plate.center().y, layout.plate.max.y, 0.42);
            works.conduit(pos2(near, y), pos2(near, up));
            works.conduit(pos2(near, up), pos2(out, up));
            works.put(outward_down, pos2(near, up));
            works.put(inward_up, pos2(near, y));
            // (The long ones, bare from the window's side to the corner.)
            let (corner, end) = (near + side * 22.0 * s, if side < 0.0 { screen.min.x } else { screen.max.x });
            ledges.push(Ledge { across: Rangef::new(corner.min(end), corner.max(end)), y: up, below: 60.0 * s });
            turns_down.push((pos2(near, up), side > 0.0));
        } else {
            works.conduit(pos2(near, y), pos2(near, screen.max.y + beyond));
            works.put(inward_down, pos2(near, y));
            turns_down.push((pos2(near, y), side < 0.0));
        }
    }
    painter.add(works.done());
    seasonal::conduits(painter, s, &ledges, &turns_down);
}

// ---- The logo --------------------------------------------------------------------------------

/// How long the logo takes from the sky to its place on the title (seconds).
pub const FLIGHT: f32 = 0.62;

/// The light the logo has in the sky: where the sun stands (points), and how much of it is out (0..1; with none it has
/// only the night's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub sun: Pos2,
    pub dawn: f32,
}

/// The first sun on its armour, and the night's own light.
const SUN: [f32; 3] = [255.0, 178.0, 96.0];
const NIGHT: Color32 = Color32::from_rgb(98, 116, 158);

/// Where its plate stands in the sky over a window of `screen` while the game loads: over the world's edge, which is three
/// fifths of the way down.
pub fn in_the_sky(screen: Rect) -> Rect {
    let (top, foot) = (screen.height() * 0.06, screen.height() * 0.53);
    let wide = ((foot - top) / logo::plate_height(1.0)).min(screen.width() * 0.72).max(0.0);
    Rect::from_center_size(pos2(screen.center().x, screen.min.y + (top + foot) * 0.5), vec2(wide, logo::plate_height(wide)))
}

/// How wide a plate its pictures are made for from the first: the wall's, the largest it has on its way.
pub fn made_for(screen: Rect) -> f32 { Layout::new(screen, Ground::Wall).plate.width().max(in_the_sky(screen).width()) }

/// Where its plate is `since` seconds after it left the sky for `plate`.
pub fn between(screen: Rect, plate: Rect, since: f32) -> Rect {
    let sky = in_the_sky(screen);
    let come = in_out_cubic(clamp01(since / FLIGHT));
    Rect::from_min_max(sky.min.lerp(plate.min, come), sky.max.lerp(plate.max, come))
}

/// The logo in the sky (or on its way out of it: `night`, how much of the sky's light is still on it, 0 to 1), as far as it
/// is `built`, its pictures those of a plate `made_for` points across. False while they are made.
pub fn skyborne(painter: &Painter, plate: Rect, made_for: f32, built: Built, light: Light, night: f32) -> bool {
    let (night, dawn) = (clamp01(night), clamp01(light.dawn));
    if !logo::great_for(painter, plate, made_for, built, Color32::WHITE.lerp_to_gamma(NIGHT, night * (1.0 - dawn))) { return false; }
    // (The sun's own light on what of it stands: none on what is still to come.)
    let much = 0.62 * dawn * night * built.share;
    if much > 0.0 {
        let [r, g, b] = SUN.map(|v| (v * much) as u8);
        logo::light_on_for(painter, plate, made_for, light.sun, plate.width() * 0.62, Color32::from_rgba_premultiplied(r, g, b, 0));
    }
    true
}

// ---- The menu's plates ------------------------------------------------------------------------

/// The lamps of one of the menu's plates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lamps {
    #[default]
    None,
    /// Alight: the way back into the war.
    Lit,
    /// Breathing: the one to start with, for a player who has not been here before.
    Beacon,
}

/// How large a plate's letters are, by its height.
const LETTERS: f32 = 0.56;

/// One of the menu's plates over `rect`, its `label` in worn cream metal; `id` its own. Without a label it is dark: its
/// place kept.
pub fn entry(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, rect: Rect, label: &str, enabled: bool, lamps: Lamps) -> Response {
    let label = if label.is_empty() { "" } else { t(label) };
    let enabled = enabled && !label.is_empty();
    ui.advance_cursor_after_rect(rect);
    let response = ui.interact(rect, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::BigButton);
    }
    if !ui.is_rect_visible(rect) { return response; }
    // (Keyboard focus lights a plate up as the pointer does.)
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), enabled && (response.hovered() || response.has_focus()), 0.12);
    let down = enabled && response.is_pointer_button_down_on();
    let alight = match lamps {
        Lamps::None => None,
        Lamps::Lit => Some([1.0; 5]),
        Lamps::Beacon if crate::motion::still(ui.ctx()) => Some([1.0; 5]),
        Lamps::Beacon => {
            crate::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
            Some([0.55 + 0.45 * (ui.input(|i| i.time) * 2.2).sin() as f32; 5])
        }
    };
    widgets::paint_great_button(ui, ui.painter(), rect, label, GreatLook {
        slab: Slab::Plain,
        hot: hover.max(widgets::press_light(ui, &response)),
        down,
        colour: if enabled { CREAM } else { CREAM_DIM },
        letters: LETTERS,
        lamps: alight.filter(|_| !label.is_empty()),
        light: Lamp::Green,
        off: !enabled,
    });
    seasonal::plate(ui.painter(), rect);
    widgets::focus_ring(ui, &response, rect);
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// The way back out of a list of the menu, in the middle of `foot` ([`Layout::foot`]): a plate as wide as its word needs.
pub fn back(ui: &mut Ui, foot: Rect, scale: f32) -> Response {
    let high = (34.0 * scale).max(28.0).min(foot.height()).round();
    let wide = (180.0 * scale).max(128.0).min(foot.width());
    let rect = Rect::from_center_size(foot.center().round(), vec2(wide.round(), high));
    ui.advance_cursor_after_rect(rect);
    let response = ui.interact(rect, ui.id().with("back"), Sense::click());
    let label = t("BACK");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Back);
    }
    if ui.is_rect_visible(rect) {
        let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered() || response.has_focus(), 0.12);
        widgets::paint_great_button(ui, ui.painter(), rect, label, GreatLook {
            slab: Slab::Plain, hot: hover, down: response.is_pointer_button_down_on(), colour: CREAM, letters: LETTERS, lamps: None, light: Lamp::Green, off: false,
        });
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What is said of an entry, over the middle ones: its `name` in cream capitals and a `line` about it under that, both in the
/// player's language already. As tall as its room at the most: a line too long for it is set smaller, then cut short.
pub fn say(ui: &Ui, painter: &Painter, layout: &Layout, name: &str, line: &str) {
    let (s, room) = (layout.scale, layout.words);
    let name = widgets::fitted_galley(ui, |size| egui::RichText::new(name).font(strong(size)).extra_letter_spacing(crate::i18n::tracking(size * 0.12)), (16.5 * s).max(13.0), room.width(), 0.7);
    let line = widgets::fitted_galley(ui, |size| egui::RichText::new(line).font(body(size)), (15.5 * s).max(12.5), room.width(), 0.75);
    let gap = (3.0 * s).max(1.0);
    let top = room.center().y - (name.size().y + gap + line.size().y) * 0.5;
    for (galley, y, colour) in [(name.clone(), top, CREAM), (line, top + name.size().y + gap, STEEL)] {
        let at = pos2(room.center().x - galley.size().x * 0.5, y).round();
        // (Rimmed in black: over a picture as on the wall.)
        metal::outlined(painter, at, galley, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [Vec2; 9] = [
        Vec2::new(640.0, 480.0), Vec2::new(940.0, 600.0), Vec2::new(1024.0, 768.0), Vec2::new(1280.0, 720.0), Vec2::new(1600.0, 900.0),
        Vec2::new(1920.0, 1080.0), Vec2::new(2580.0, 1080.0), Vec2::new(3440.0, 1440.0), Vec2::new(1080.0, 1920.0),
    ];

    /// On either ground everything is on the window, and nothing of it over anything else; the plates stand in two even rows.
    #[test]
    fn everything_on_the_title_has_its_room() {
        for size in WINDOWS {
            for ground in [Ground::Wall, Ground::Picture] {
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                let layout = Layout::new(screen, ground);
                let mut all = vec![("the logo", layout.plate), ("the words", layout.words), ("the foot", layout.foot)];
                all.extend(layout.entries.iter().map(|&entry| ("an entry", entry)));
                for (k, (what, rect)) in all.iter().enumerate() {
                    assert!(screen.contains_rect(*rect), "{what} at {rect:?} in {size:?}, {ground:?}");
                    for (other, beside) in &all[k + 1..] {
                        assert!(!rect.shrink(0.6).intersects(beside.shrink(0.6)), "{what} at {rect:?} over {other} at {beside:?} in {size:?}, {ground:?}");
                    }
                }
                assert!(layout.plate.width() >= 200.0, "{:?} in {size:?}, {ground:?}", layout.plate);
                assert!(layout.entries.iter().all(|entry| entry.height() >= 30.0 && entry.width() >= 160.0), "{layout:?}");
                for row in layout.entries.chunks(ACROSS) {
                    assert!((row[0].min.x - screen.min.x - (screen.max.x - row[2].max.x)).abs() <= 2.0, "{row:?}");
                }
            }
        }
    }

    /// In every season the wall is dressed: nothing of it lies over a word of the title, under its plates' lower halves or
    /// behind the commander's card in the corner, and each sign hangs clear in its wreath. (The first time the card's place
    /// was asked for within egui's own lock, and the menu stood still.)
    #[test]
    fn in_season_everything_on_the_title_is_clear() {
        use crate::seasonal::{hangs, idle, over};
        for seasonal_theme in crate::seasonal::tests::THEMES {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let settings = ta_config::Launcher { seasonal_theme, ..Default::default() };
            for size in WINDOWS {
                for ground in [Ground::Wall, Ground::Picture] {
                    let screen = Rect::from_min_size(Pos2::ZERO, size);
                    let layout = Layout::new(screen, ground);
                    let card = Rect::from_min_size(pos2(screen.max.x - 258.0 * layout.scale.clamp(0.72, 1.0), 14.0), vec2(240.0, 52.0) * layout.scale.clamp(0.72, 1.0));
                    let mut time = 0.0;
                    let mut shown = || {
                        time += 0.5;
                        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), max_texture_side: Some(8192), ..Default::default() };
                        let mut output = ctx.run_ui(input, |ui| {
                            seasonal::begin(ui.ctx(), &settings, false);
                            if ground == Ground::Wall { wall(ui.painter(), screen, 1.0); }
                            steelwork(ui.painter(), screen, &layout);
                            say(ui, ui.painter(), &layout, "NEXT MISSION", "Arm Campaign · mission 6 of 25");
                            for (k, words) in ["SINGLE PLAYER", "NEXT MISSION", "MULTIPLAYER", "EXTRAS", "OPTIONS", "QUIT"].into_iter().enumerate() {
                                entry(ui, k, layout.entries[k], words, true, if k == 1 { Lamps::Lit } else { Lamps::None });
                            }
                            ui.painter().text(layout.foot.center(), egui::Align2::CENTER_CENTER, "Version 1.1.6", body(13.0), STEEL);
                            for (corner, align) in [(layout.foot.min.y, egui::Align2::LEFT_CENTER), (layout.foot.max.y, egui::Align2::LEFT_CENTER)] {
                                ui.painter().text(pos2(screen.min.x + 24.0, corner.min(layout.foot.center().y)), align, "Watch", strong(14.0), CREAM);
                            }
                            ui.painter().text(card.center(), egui::Align2::CENTER_CENTER, "Commander Kestrel", strong(13.0), CREAM);
                            set_corner(ui.ctx(), card);
                        });
                        output.textures_delta.clear();
                        output.shapes
                    };
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    while { shown(); !idle(&ctx) } {
                        assert!(std::time::Instant::now() < until, "the season never comes");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    shown();
                    let there = shown();
                    let (what, hung) = (format!("{seasonal_theme:?} at {size:?} on {ground:?}"), hangs(&ctx, &there));
                    assert_eq!(over(&ctx, &there), Vec::<String>::new(), "{what}");
                    assert!(hung.len() > if ground == Ground::Wall && layout.scale > LEAST_STEEL { 12 } else { 3 }, "{what}: {hung:?}");
                    for (part, at) in &hung {
                        assert!(!at.shrink(0.6).intersects(card), "{what}: {part} at {at:?} behind the card at {card:?}");
                        for entry in layout.entries { assert!(!at.intersects(entry.with_min_y(entry.min.y + 0.3 * entry.height()).shrink2(vec2(20.0, 0.0))), "{what}: {part} at {at:?} on {entry:?}"); }
                    }
                    // Each sign has its wreath, or stands where it always does.
                    let wreaths: Vec<Rect> = hung.iter().filter(|(part, _)| *part == "wreath").map(|(_, at)| *at).collect();
                    let side = 268.0 * layout.scale;
                    let signs = [layout.plate.min.x - side * 0.47, layout.plate.max.x + side * 0.47].map(|x| Rect::from_center_size(pos2(x, layout.plate.center().y), Vec2::splat(side)));
                    let within = seasonal::signs(&ctx, signs, layout.plate);
                    let few = ground == Ground::Picture || layout.scale < LEAST_STEEL || (screen.width() - layout.plate.width()) * 0.5 < side * 0.8;
                    if seasonal_theme == ta_config::SeasonalTheme::Christmas && !few {
                        assert!(wreaths.len() == 2 && wreaths.iter().zip(within).all(|(wreath, sign)| wreath.shrink(0.1 * wreath.width()).contains_rect(sign)), "{what}: {wreaths:?}, {within:?}");
                        assert!(wreaths.iter().all(|wreath| !wreath.shrink(4.0 * layout.scale).intersects(layout.plate)), "{what}: {wreaths:?} on {:?}", layout.plate);
                    } else {
                        assert!(wreaths.is_empty() && (seasonal_theme == ta_config::SeasonalTheme::Christmas || within == signs), "{what}: {wreaths:?}");
                    }
                }
            }
        }
    }

    /// As the approved picture has it, at its size.
    #[test]
    fn at_its_own_size_it_is_as_it_was_drawn() {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)), Ground::Wall);
        let near = |a: Rect, b: [f32; 4], by: f32| [a.min.x - b[0], a.min.y - b[1], a.max.x - b[2], a.max.y - b[3]].iter().all(|off| off.abs() <= by);
        assert!(near(layout.plate, [304.0, 66.0, 1296.0, 594.0], 6.0), "{:?}", layout.plate);
        assert!(near(layout.entries[0], [300.0, 700.0, 580.0, 746.0], 3.0) && near(layout.entries[5], [1020.0, 765.0, 1300.0, 811.0], 3.0), "{:?}", layout.entries);
    }

    /// In the sky the logo fits every window with a margin round it, over the world's edge; and its way from there begins
    /// where it stood and ends where the title has it.
    #[test]
    fn it_comes_out_of_the_sky_to_its_place() {
        for size in WINDOWS {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let sky = in_the_sky(screen);
            assert!(screen.shrink2(size * vec2(0.1, 0.05)).contains_rect(sky) && sky.max.y < size.y * 0.55, "{sky:?} in {size:?}");
            assert!((sky.center().x - screen.center().x).abs() < 0.01);
            for ground in [Ground::Wall, Ground::Picture] {
                let plate = Layout::new(screen, ground).plate;
                let off = |a: Rect, b: Rect| (a.min - b.min).length().max((a.max - b.max).length());
                assert!(off(between(screen, plate, 0.0), sky) < 0.01 && off(between(screen, plate, FLIGHT), plate) < 0.01);
                let half = between(screen, plate, FLIGHT * 0.5);
                assert!((half.height() - logo::plate_height(half.width())).abs() < 0.5, "it keeps its shape: {half:?}");
                assert!(made_for(screen) >= plate.width().max(sky.width()));
            }
        }
    }

    /// The wall comes first of what is drawn, both signs with it (none where they are not to be seen, nor in a window
    /// without room for them), and apart from what is drawn on it: the game draws it before what goes between the two.
    #[test]
    fn the_wall_stands_apart_from_what_is_on_it() {
        // (The plates, what lies on them, their rivets; and a casting for each sign.)
        for (size, signs, parts) in [(vec2(1600.0, 900.0), 1.0, 5), (vec2(1600.0, 900.0), 0.0, 3), (vec2(640.0, 480.0), 1.0, 3)] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let mut first = 0;
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                wall(&ui.ctx().layer_painter(egui::LayerId::background()), screen, signs);
                first = ui.ctx().graphics(|g| g.get(egui::LayerId::background()).map_or(0, |list| list.next_idx().0));
                egui::Area::new(egui::Id::new("over it")).show(ui.ctx(), |ui| ui.label("over it"));
                let layout = Layout::new(screen, Ground::Wall);
                steelwork(ui.painter(), screen, &layout);
                entry(ui, 0, layout.entries[0], "SINGLE PLAYER", true, Lamps::Lit);
            });
            out.textures_delta.clear();
            let of_the_wall = ctx.tessellate(out.shapes[..first].to_vec(), 1.0);
            let all = ctx.tessellate(out.shapes, 1.0);
            let sizes = |of: &[egui::ClippedPrimitive]| of.iter().map(|p| match &p.primitive { egui::epaint::Primitive::Mesh(mesh) => (mesh.texture_id, mesh.vertices.len()), _ => unreachable!() }).collect::<Vec<_>>();
            assert_eq!(of_the_wall.len(), parts, "{size:?}, {signs}");
            assert!(all.len() > parts);
            assert_eq!(sizes(&all[..parts]), sizes(&of_the_wall));
        }
    }

    /// The title and the loading screen stand on one wall, whose plates end neither across their words nor across those of
    /// the game's own pages.
    #[test]
    fn one_wall_serves_all_of_the_menus() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        for size in WINDOWS {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let layout = Layout::new(screen, Ground::Wall);
            let page = Rect::from_min_size(pos2(8.0, size.y * 0.09), vec2(size.x * 0.4, size.y * 0.12));
            ctx.data_mut(|d| d.remove::<Pages>(pages()));
            let alone = stands(&ctx, screen);
            set_pages(&ctx, |window| vec![Rect::from_min_size(pos2(8.0, window.height() * 0.09), vec2(window.width() * 0.4, window.height() * 0.12))]);
            let all = stands(&ctx, screen);
            for words in [layout.words, layout.foot.with_min_x(0.0).with_max_x(size.x), crate::loading::words(screen)] {
                assert!(!alone.ends_across(screen, words) && !all.ends_across(screen, words), "{words:?} in {size:?}");
            }
            assert!(all.words.contains(&page) && !all.ends_across(screen, page), "{size:?}");
        }
    }

    /// A plate of the menu is a button by its translated name; off, or without a word, it cannot be pressed.
    #[test]
    fn its_plates_are_buttons() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)), Ground::Wall);
        let mut taken = [false; 3];
        for (k, (label, enabled)) in [("SINGLE PLAYER", true), ("CAMPAIGN", false), ("", true)].into_iter().enumerate() {
            for (frame, pressed) in [None, Some(true), Some(false), None].into_iter().enumerate() {
                let at = layout.entries[k].center();
                let mut events = vec![egui::Event::PointerMoved(at)];
                if let Some(pressed) = pressed { events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }); }
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(100.0 + k as f64 * 10.0 + frame as f64 * 0.05), events, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| { taken[k] |= entry(ui, k, layout.entries[k], label, enabled, Lamps::None).clicked(); });
                out.textures_delta.clear();
            }
        }
        assert_eq!(taken, [true, false, false]);
    }
}
