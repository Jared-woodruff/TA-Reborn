//! What the credits' page draws over the film's picture ([`Showing`]): the steel doors that shut
//! between two acts, the song's own title, and the last page.

use egui::emath::TSTransform;
use egui::text::LayoutJob;
use egui::{Align, Align2, Color32, CornerRadius, FontId, Galley, Rect, RichText, Ui, pos2, vec2};
use ta_ui::hall::{self, Sign, Stands};
use ta_ui::i18n::{t, upper};
use ta_ui::theme::*;
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{metal, steel};

use super::cards::{self, Card};
use super::{Doors, Showing};
use crate::steel_letters::{Arrangement, Line, Paint};

/// What the page's buttons ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub again: bool,
}

/// How far over the window's foot the last page's button ends, and how much room it has with what is over it.
const AGAIN: (f32, f32) = (40.0, 66.0);

/// The page over the picture.
pub fn paint(ui: &mut Ui, screen: Rect, s: &Showing) -> Asked {
    let painter = ui.painter().clone();
    if s.dark > 0.0 {
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha((s.dark.clamp(0.0, 1.0) * 255.0).round() as u8));
    }
    if s.year > 0.0 { caption(ui, screen, "1997", None, s.year); }
    if s.title > 0.0 { caption(ui, screen, &crate::credits::SONG.to_uppercase(), Some(crate::credits::HADAL_STATIC), s.title); }
    if s.later > 0.0 { caption(ui, screen, &upper(t("Twenty-nine years later")), None, s.later); }
    // (Out into space through the blast's white; with reduced flashes, through the dark.)
    if s.white > 0.0 {
        let shade = if ta_ui::motion::reduced_flashes(ui.ctx()) { Color32::BLACK } else { Color32::from_rgb(255, 252, 244) };
        painter.rect_filled(screen, 0.0, shade.gamma_multiply(s.white.clamp(0.0, 1.0)));
    }
    if let Some(doors) = &s.doors { shut(ui, screen, doors); }
    let mut asked = Asked::default();
    if s.last > 0.0 { last_page(ui, screen, s.last); }
    if s.buttons {
        asked.again = egui::Area::new(egui::Id::new("credits_again")).anchor(Align2::CENTER_BOTTOM, [0.0, -AGAIN.0])
            .show(ui.ctx(), |ui| ui.add(ActionButton::secondary("FROM THE TOP")).clicked()).inner;
    }
    // How far the film has got: a thin line along the window's foot.
    if s.progress > 0.0 {
        let line = Rect::from_min_size(pos2(screen.min.x, screen.max.y - 3.0), vec2(screen.width() * s.progress, 3.0));
        painter.rect_filled(line, 0.0, LIVE_DIM.gamma_multiply(0.7));
    }
    asked
}

/// The numerals of the acts.
fn roman(n: usize) -> String {
    const NUMERALS: [(usize, &str); 5] = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let (mut n, mut out) = (n, String::new());
    for (value, text) in NUMERALS {
        while n >= value {
            out.push_str(text);
            n -= value;
        }
    }
    out
}

/// Two leaves of the hall's plates, run together.
fn shut(ui: &mut Ui, screen: Rect, doors: &Doors) {
    let half = screen.width() / 2.0;
    // (They ring as they meet.)
    let ring = if doors.shut >= 1.0 && doors.met < 1.0 { 4.0 * (-doors.met * 13.0).exp() * (doors.met * 74.0).cos() } else { 0.0 };
    let open = (1.0 - doors.shut) * (half + 20.0);
    for side in [-1.0f32, 1.0] {
        let by = vec2((side * (open + ring.abs() * 0.5)).round(), (ring * 0.6).round());
        let leaf = if side < 0.0 { Rect::from_min_max(screen.min, pos2(screen.center().x, screen.max.y)) } else { Rect::from_min_max(pos2(screen.center().x, screen.min.y), screen.max) };
        // (Dark behind the edge that is shut last.)
        if doors.shut < 1.0 {
            let edge = if side < 0.0 { leaf.max.x + by.x } else { leaf.min.x + by.x };
            let shade = Rect::from_x_y_ranges(if side < 0.0 { edge..=edge + 26.0 } else { edge - 26.0..=edge }, screen.y_range());
            let (dark, none) = (Color32::from_black_alpha(150), Color32::TRANSPARENT);
            ui.painter().add(if side < 0.0 { metal::hgrad(shade, dark, none) } else { metal::hgrad(shade, none, dark) });
        }
        // (Painted as they stand shut, and moved: their wall is made once.)
        ui.with_visual_transform(TSTransform::from_translation(by), |ui| face(&ui.painter().with_clip_rect(leaf), screen, doors));
    }
    if doors.shut >= 1.0 { strike(ui, screen, doors.met); }
}

/// The doors' faces as they are when shut: a side's sign cast across them, and under it a plate that says what comes: the
/// act's number, its world and the hour there, and the beats till then.
fn face(painter: &egui::Painter, window: Rect, doors: &Doors) {
    if let Some((card, come)) = &doors.card { return told(painter, window, card, *come); }
    let ctx = painter.ctx();
    let middle = window.center().x;
    let low = window.height() < 700.0;
    let (small, large, gap) = if low { (16.0, 46.0, 11.0) } else { (20.0, 60.0, 14.0) };
    let number = painter.layout_no_wrap(roman(doors.act + 1), display(small * 1.4), LICHEN);
    let world = painter.layout_no_wrap(doors.world.to_uppercase(), display(large), CREAM_BRIGHT);
    // (Whatever a world is called, it stands on the doors whole.)
    let most = window.width() * 0.8;
    let world = if world.size().x > most { painter.layout_no_wrap(doors.world.to_uppercase(), display(large * most / world.size().x), CREAM_BRIGHT) } else { world };
    let title = painter.layout_no_wrap(t(&doors.title).to_string(), strong(small), TEXT_BRIGHT);
    // (By their letters' ink, one under the other.)
    let ink = |galley: &Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
    let lamps = vec2(doors.lamps as f32 * 30.0, 7.0);
    let plate = vec2(world.size().x.max(title.size().x).max(lamps.x) + 80.0, ink(&number) + ink(&world) + ink(&title) + lamps.y + 3.0 * gap + 44.0 + if low { 0.0 } else { 6.0 });
    let between = window.height() * 0.05;
    let side = (window.height() * 0.40).min(window.width() * 0.34).min(window.height() - plate.y - between - 60.0);
    let top = window.min.y + ((window.height() - side - between - plate.y) * 0.44).round();
    let sign = Rect::from_center_size(pos2(middle, top + side / 2.0), vec2(side, side));
    let plate = Rect::from_min_size(pos2((middle - plate.x / 2.0).round(), (sign.max.y + between).round()), plate);
    let emblem = doors.act == 4;
    let signs: Vec<Sign> = if emblem { Vec::new() } else { vec![Sign { rect: sign, arm: doors.act % 2 == 1, strength: 1.0, plate: None }] };
    hall::paint(painter, window, &Stands { column: None, words: vec![sign, plate.expand(24.0)] }, &signs);
    if emblem { ta_ui::badges::paint_piece(ctx, painter, sign, ta_ui::mint::Piece::Emblem, 1.0, Color32::WHITE); }
    edges(painter, window);
    painter.add(metal::riveted_plate(ctx, plate, PANEL, 0.0));
    let mut y = plate.min.y + (plate.height() - ink(&number) - ink(&world) - ink(&title) - lamps.y - 3.0 * gap) / 2.0;
    let next = |galley: &Galley, y: &mut f32| {
        let at = pos2((middle - galley.size().x / 2.0).round(), (*y - metal::cap_band(galley).0).round());
        *y += ink(galley) + gap;
        at
    };
    let at = next(&number, &mut y);
    metal::outlined(painter, at, number, LICHEN);
    let at = next(&world, &mut y);
    metal::embossed(painter, at, world, CREAM_BRIGHT);
    let at = next(&title, &mut y);
    metal::outlined(painter, at, title, TEXT_BRIGHT);
    let mut works = steel::Works::new(ctx, 1.0);
    let row = Rect::from_min_size(pos2((middle - lamps.x / 2.0).round(), y.round()), lamps);
    works.of(row).lamps(row, doors.lamps, doors.lit, steel::Lamp::Green);
    painter.add(works.done());
}

/// The leaves' edges, where they meet.
fn edges(painter: &egui::Painter, window: Rect) {
    let mut works = steel::Works::new(painter.ctx(), 1.0);
    works.of(window);
    let middle = window.center().x;
    for x in [middle - 6.0, middle + 6.0] { works.conduit(pos2(x, window.min.y - 20.0), pos2(x, window.max.y + 20.0)); }
    painter.add(works.done());
}

/// The plate across the doors that an act's cards are told on.
fn telling(window: Rect) -> Rect {
    let size = vec2((window.width() * 0.72).round(), (window.height() * 0.6).round());
    Rect::from_min_size((window.center() - size / 2.0).round(), size)
}

/// Lines one under the other: each with the top of its place from the first one's capitals, and the size of them all.
type Rows = (Vec<(std::sync::Arc<Galley>, f32, Color32)>, egui::Vec2);

/// A card on the doors, `come` far in: set out as on a sign, the way that makes its letters the largest.
fn told(painter: &egui::Painter, window: Rect, card: &Card, come: f32) {
    // (The size it is measured at; and in names' capitals the room under a line, between two columns, and under what
    // stands over them; the largest those capitals are, in points.)
    const SET: f32 = 40.0;
    const UNDER: f32 = 0.62;
    const BETWEEN: f32 = 1.9;
    const HEAD: f32 = 0.7;
    const LARGEST: f32 = 56.0;
    let plate = telling(window);
    hall::paint(painter, window, &Stands { column: None, words: vec![plate.expand(24.0)] }, &[]);
    edges(painter, window);
    painter.add(metal::riveted_plate(painter.ctx(), plate, PANEL, 0.0));
    let mut painter = painter.clone();
    painter.multiply_opacity(come.clamp(0.0, 1.0));
    let capital = { let (top, foot) = metal::cap_band(&painter.layout_no_wrap("H".into(), display(SET), CREAM)); foot - top };
    let rows = |lines: &[Line], scale: f32| -> Rows {
        // (What hangs under the capitals of the line before: the comma of a Ț, the tail of a Ç.)
        let (mut rows, mut size, mut hangs) = (Vec::new(), egui::Vec2::ZERO, 0.0_f32);
        for (k, line) in lines.iter().enumerate() {
            let colour = match line.paint { Paint::Cream => CREAM_BRIGHT, Paint::Lichen => LICHEN };
            let galley = painter.layout_no_wrap(line.words.clone(), display(SET * line.size * scale), colour);
            let (top, foot) = metal::cap_band(&galley);
            // The marks over a line keep clear of those under the one before it, in the languages that have both.
            let stands = top - galley.mesh_bounds.min.y;
            if k > 0 { size.y += ((line.gap + UNDER) * capital * scale).max(hangs + stands + 0.12 * capital * scale); }
            hangs = galley.mesh_bounds.max.y - foot;
            size.x = size.x.max(galley.size().x);
            rows.push((galley, size.y - top, colour));
            size.y += foot - top;
        }
        (rows, size)
    };
    // What stands over them, the columns, how wide these are, how far down they begin, and the size of it all.
    let set = |way: &Arrangement, scale: f32| {
        let (head, columns) = (rows(&way.head, scale), way.columns.iter().map(|c| rows(c, scale)).collect::<Vec<Rows>>());
        let across = columns.iter().map(|c| c.1.x).sum::<f32>() + BETWEEN * capital * scale * columns.len().saturating_sub(1) as f32;
        let down = if head.0.is_empty() { 0.0 } else { head.1.y + HEAD * capital * scale };
        let size = vec2(across.max(head.1.x), down + columns.iter().map(|c| c.1.y).fold(0.0, f32::max));
        (head, columns, across, down, size)
    };
    let room = plate.shrink2(vec2(56.0, 44.0)).size();
    let fits = |way: &Arrangement| { let size = set(way, 1.0).4; (room.x / size.x.max(1.0)).min(room.y / size.y.max(1.0)).min(LARGEST / capital) };
    let ways = cards::arrangements(card);
    let Some((way, scale)) = ways.iter().map(|way| (way, fits(way))).max_by(|a, b| a.1.total_cmp(&b.1)) else { return };
    let (head, columns, across, down, size) = set(way, scale);
    let top = plate.center().y - size.y / 2.0;
    let put = |(rows, _): Rows, middle: f32, top: f32| {
        for (galley, y, colour) in rows {
            let at = pos2((middle - galley.size().x / 2.0).round(), (top + y).round());
            if colour == LICHEN { metal::outlined(&painter, at, galley, colour) } else { metal::embossed(&painter, at, galley, colour) }
        }
    };
    put(head, plate.center().x, top);
    let mut left = plate.center().x - across / 2.0;
    for column in columns {
        let wide = column.1.x;
        put(column, left + wide / 2.0, top + down);
        left += wide + BETWEEN * capital * scale;
    }
}

/// Steel on steel: the light along the seam as the leaves strike each other, and what flies off it, `met` seconds after.
fn strike(ui: &Ui, screen: Rect, met: f32) {
    const SPARKS: u32 = 90;
    const LAST: f32 = 0.6;
    if !(0.0..LAST).contains(&met) || ta_ui::motion::still(ui.ctx()) { return; }
    // (Added to what is there: no colour here takes any light away.)
    let light = |[r, g, b]: [f32; 3], k: f32| Color32::from_rgba_premultiplied((r * k) as u8, (g * k) as u8, (b * k) as u8, 0);
    let painter = ui.painter();
    let seam = screen.center().x;
    if !ta_ui::motion::reduced_flashes(ui.ctx()) {
        let bright = light([255.0, 176.0, 96.0], 0.34 * (-met * 8.0).exp());
        for (from, to, a, b) in [(seam - 260.0, seam, Color32::TRANSPARENT, bright), (seam, seam + 260.0, bright, Color32::TRANSPARENT)] {
            painter.add(metal::hgrad(Rect::from_x_y_ranges(from..=to, screen.y_range()), a, b));
        }
    }
    for k in 0..SPARKS {
        // (A number for this spark and this thing about it, always the same.)
        let of = |what: u32| {
            let mut v = (k * 8 + what).wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
            v = (v ^ (v >> 15)).wrapping_mul(0x85EB_CA6B);
            v = (v ^ (v >> 13)).wrapping_mul(0xC2B2_AE35);
            (v >> 8) as f32 / (1u32 << 24) as f32
        };
        let life = LAST * (0.3 + 0.7 * of(0));
        let left = 1.0 - met / life;
        if left <= 0.0 { continue; }
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let from = pos2(seam + side * 8.0, screen.min.y + screen.height() * of(1));
        let speed = vec2(side * (130.0 + 760.0 * of(2) * of(2)), 260.0 * of(3) - 210.0);
        let at = |t: f32| from + speed * t * (1.0 - 0.45 * t / LAST) + vec2(0.0, 520.0 * t * t);
        let hot = [255.0, 110.0 + 130.0 * left, 36.0 + 150.0 * left * left];
        painter.line_segment([at((met - 0.022).max(0.0)), at(met)], egui::Stroke::new(0.8 + 1.3 * left, light(hot, left.sqrt())));
    }
}

/// Words low on the left, as a film says when and where it is, or whose its music is: `small` under them, if any.
fn caption(ui: &Ui, screen: Rect, words: &str, small: Option<&str>, alpha: f32) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    let left = screen.min.x + 64.0;
    let words = w::galley(ui, RichText::new(words).font(display(if small.is_some() { 30.0 } else { 40.0 })));
    let small = small.map(|s| w::galley(ui, RichText::new(s).font(strong(17.0))));
    let foot = screen.max.y - 74.0;
    let small_at = pos2(left, (foot - small.as_ref().map_or(0.0, |s| s.size().y)).round());
    let (cap, line) = metal::cap_band(&words);
    let at = pos2(left, if small.is_some() { (small_at.y - words.size().y + 2.0).round() } else { (foot - line).round() });
    let rule = Rect::from_min_max(pos2(left - 16.0, at.y + cap), pos2(left - 12.0, if small.is_some() { foot - 4.0 } else { at.y + line }));
    painter.rect_filled(rule.expand(1.0), CornerRadius::ZERO, metal::STEEL_EDGE);
    painter.add(metal::vgrad(rule, CREAM, CREAM_DIM));
    metal::embossed(&painter, at, words, CREAM_BRIGHT);
    if let Some(small) = small { metal::outlined(&painter, small_at, small, LICHEN); }
}

/// The lichen what somebody did is set in.
const LICHEN: Color32 = Color32::from_rgb(168, 176, 112);

/// The last page: TA Reborn's name, what it needs and what it is not, and thanks.
fn last_page(ui: &Ui, screen: Rect, alpha: f32) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(170));
    let room = (screen.width() - 120.0).clamp(300.0, 760.0);
    let set = |words: String, font: FontId, colour: Color32, after: f32| -> (std::sync::Arc<Galley>, Color32, f32) {
        let width = w::balanced_width(ui, &RichText::new(words.as_str()).font(font.clone()), room);
        let mut job = LayoutJob::simple(words, font, colour, width);
        job.halign = Align::Center;
        (painter.layout_job(job), colour, after)
    };
    let mut lines = vec![
        set(upper(t("Thank you for playing.")), display(24.0), CREAM_BRIGHT, 20.0),
        set(t("TA Reborn needs your own copy of Total Annihilation to play.").to_string(), strong(17.0), TEXT_BRIGHT, 6.0),
        set(ta_ui::credits::WEBSITE.to_string(), strong(17.0), TEXT_BRIGHT, 18.0),
    ];
    lines.extend(crate::credits::small_print().into_iter().map(|small| set(small, body(14.0), TEXT, 4.0)));
    // (All of it over the button at the foot: in a low window the name gives way to the words.)
    let said = 34.0 + lines.iter().map(|(galley, _, after)| galley.size().y + after).sum::<f32>();
    let foot = screen.max.y - AGAIN.0 - AGAIN.1;
    let width = (screen.width() * 0.46).clamp(300.0, 720.0);
    let high = ta_ui::logo::flat_height(width).min(foot - screen.min.y - 28.0 - said).max(40.0);
    let width = width * high / ta_ui::logo::flat_height(width);
    let top = (screen.min.y + screen.height() * 0.24).min(foot - said - high).max(screen.min.y + 28.0);
    ta_ui::logo::flat(&painter, pos2(screen.center().x - width / 2.0, top), width, Color32::WHITE);
    let mut y = top + high + 34.0;
    for (galley, colour, after) in lines {
        let high = galley.size().y;
        metal::outlined(&painter, pos2(screen.center().x.round(), y.round()), galley, colour);
        y += high + after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Shape, Vec2};

    /// What a page says, and where, once its areas know their sizes; where its button is.
    fn drawn(size: Vec2, s: &Showing) -> (Vec<(String, Rect)>, Option<Rect>) {
        fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Vec(all) => all.iter().for_each(|shape| walk(shape, out)),
                Shape::Text(text) => out.push((text.galley.text().to_string(), text.visual_bounding_rect())),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let mut said = Vec::new();
        for frame in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(frame as f64), max_texture_side: Some(8192), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| { paint(ui, Rect::from_min_size(Pos2::ZERO, size), s); });
            out.textures_delta.clear();
            said.clear();
            for clipped in &out.shapes { walk(&clipped.shape, &mut said); }
        }
        let button = ctx.memory(|m| m.area_rect(egui::Id::new("credits_again")));
        (said, button)
    }

    /// Windows of every size a player has, from a small one at a large scale to a wall of a monitor.
    const WINDOWS: [Vec2; 7] = [vec2(854.0, 480.0), vec2(1067.0, 600.0), vec2(1067.0, 667.0), vec2(1138.0, 640.0), vec2(1280.0, 720.0), vec2(1707.0, 960.0), vec2(2293.0, 960.0)];

    /// The last page: its name and its words one under the other, all of them in the window and clear of its button,
    /// in every language.
    #[test]
    fn the_last_pages_words_stand_clear_of_its_button() {
        crate::hud::languages::each("credits_show::page::tests::the_last_pages_words_stand_clear_of_its_button", &crate::hud::languages::ALL, |code| {
            for size in WINDOWS {
                let (said, button) = drawn(size, &Showing { last: 1.0, buttons: true, ..Default::default() });
                let button = button.expect("its button");
                let words: Vec<&(String, Rect)> = said.iter().filter(|(words, _)| words != t("FROM THE TOP")).collect();
                let thanks = upper(t("Thank you for playing."));
                assert!(words.iter().any(|(words, _)| *words == thanks), "{code} {size:?}: {words:?}");
                let window = Rect::from_min_size(Pos2::ZERO, size);
                for (words, at) in words {
                    assert!(window.shrink(20.0).contains_rect(*at), "{code} {size:?}: {words:?} at {at:?}");
                    assert!(at.max.y < button.min.y - 12.0, "{code} {size:?}: {words:?} at {at:?} over the button at {button:?}");
                    // (A Chinese full stop has its ink in the left half of its place.)
                    assert!((at.center().x - size.x / 2.0).abs() < 14.0, "{code} {size:?}: {words:?} is off the middle: {at:?}");
                }
            }
        });
    }

    /// The doors: what they say of the next act stands on them whole, and goes with the leaves as they open; and the words
    /// over the world from orbit stand in the window; in every language.
    #[test]
    fn the_doors_say_where_it_goes_on() {
        crate::hud::languages::each("credits_show::page::tests::the_doors_say_where_it_goes_on", &crate::hud::languages::ALL, |code| {
            let doors = |shut: f32, title: &str| Showing { doors: Some(Doors { shut, met: 0.4, act: 6, world: "Frostfall Hollow".into(), title: title.into(), lamps: 5, lit: 2.0, card: None }), ..Default::default() };
            for size in WINDOWS {
                let window = Rect::from_min_size(Pos2::ZERO, size);
                for title in super::super::TITLES {
                    let (said, _) = drawn(size, &doors(1.0, title));
                    for wanted in ["VII", "FROSTFALL HOLLOW", t(title)] {
                        let found: Vec<Rect> = said.iter().filter(|(words, _)| words == wanted).map(|(_, at)| *at).collect();
                        assert!(!found.is_empty() && found.iter().all(|at| window.shrink(12.0).contains_rect(*at)), "{code} {size:?}: {wanted} at {found:?}");
                    }
                }
                // (Half open: each leaf has gone to its own side, with its half of the words.)
                let (said, _) = drawn(size, &doors(0.5, "Cease fire"));
                let at: Vec<f32> = said.iter().filter(|(words, _)| words == "VII").map(|(_, at)| at.center().x - size.x / 2.0).collect();
                assert!(at.iter().any(|x| *x < -size.x * 0.2) && at.iter().any(|x| *x > size.x * 0.2), "{code} {size:?}: {at:?}");
                let (said, _) = drawn(size, &Showing { later: 1.0, ..Default::default() });
                assert!(!said.is_empty() && said.iter().all(|(_, at)| window.shrink(24.0).contains_rect(*at)), "{code} {size:?}: {said:?}");
            }
        });
    }

    /// A card told on the doors: every line of it whole on its plate, none over another; in every language.
    #[test]
    fn a_card_told_on_the_doors_stands_on_its_plate() {
        crate::hud::languages::each("credits_show::page::tests::a_card_told_on_the_doors_stands_on_its_plate", &crate::hud::languages::ALL, |code| {
            let names = |role: &str, count: usize| cards::Group { role: role.into(), lines: (0..count).map(|k| format!("Somebody Lastname-Other {k}")).collect(), after: String::new() };
            let mut all = vec![cards::last_word()];
            all.extend(cards::reborn());
            all.push(Card { kind: cards::CardKind::Names, groups: vec![names("Additional programming", 7)], source: None });
            all.push(Card { kind: cards::CardKind::Names, groups: vec![names("Testing", 3), names("Special thanks", 4)], source: None });
            for size in WINDOWS {
                let window = Rect::from_min_size(Pos2::ZERO, size);
                for card in &all {
                    let (said, _) = drawn(size, &Showing { doors: Some(Doors { shut: 1.0, met: 9.0, act: 3, world: "Cinder Basin".into(), title: "No man's land".into(), lamps: 5, lit: 5.0, card: Some((card.clone(), 1.0)) }), ..Default::default() });
                    // (Each is there for its shadow and its dark edge too, and for either leaf: the letters themselves come last.)
                    let mut lines: Vec<(String, Rect)> = Vec::new();
                    for (words, at) in said.into_iter().rev() {
                        if !lines.iter().any(|(there, on)| *there == words && on.center().distance(at.center()) < 8.0) { lines.push((words, at)); }
                    }
                    let wanted: usize = card.groups.iter().map(|g| g.lines.len()).sum();
                    assert!(lines.len() >= wanted, "{code} {size:?}: {lines:?}");
                    for (k, (words, at)) in lines.iter().enumerate() {
                        assert!(telling(window).shrink(18.0).contains_rect(*at), "{code} {size:?}: {words:?} at {at:?}");
                        for (other, on) in &lines[..k] { assert!(!on.shrink(1.0).intersects(at.shrink(1.0)), "{code} {size:?}: {words:?} at {at:?} over {other:?} at {on:?}"); }
                    }
                }
            }
        });
    }

    #[test]
    fn acts_are_numbered_as_films_number_them() {
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 9, 14].map(roman), ["I", "II", "III", "IV", "V", "VI", "VII", "IX", "XIV"]);
    }

    /// What a frame of the doors costs while they move, and while they stand (a report).
    #[test]
    #[ignore]
    fn the_doors_frames() {
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let size = vec2(1280.0, 720.0);
        let mut last = Vec::new();
        for frame in 0..160 {
            let shut = if frame < 80 { 1.0 } else { (frame - 80) as f32 / 80.0 };
            let s = Showing { doors: Some(Doors { shut, met: frame as f32 / 60.0, act: 1, world: "Sapphire Reach".into(), title: "Battle stations".into(), lamps: 5, lit: 2.0, card: None }), ..Default::default() };
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(frame as f64 / 60.0), max_texture_side: Some(8192), ..Default::default() };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.5);
            let began = std::time::Instant::now();
            let mut out = ctx.run_ui(input, |ui| { paint(ui, Rect::from_min_size(Pos2::ZERO, size), &s); });
            out.textures_delta.clear();
            let shapes = out.shapes.len();
            let meshes = ctx.tessellate(out.shapes, 1.5);
            let took = began.elapsed().as_secs_f64() * 1000.0;
            last.push(took);
            if frame % 20 == 3 { println!("frame {frame}: shut {shut:.2}, {shapes} shapes, {} meshes, {took:.2} ms", meshes.len()); }
        }
        let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len() as f64;
        println!("standing {:.2} ms a frame, moving {:.2} ms", mean(&last[10..80]), mean(&last[90..160]));
    }
}
