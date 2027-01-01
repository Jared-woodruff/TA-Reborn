//! The caps of a keyboard's keys and the buttons of a controller, as they look: worn steel, what is on each in cream. For
//! a list of what they do ([`row`]): the keys of a chord side by side, one way or the other parted by a stroke, and a
//! key that is held down alight.

use egui::{Color32, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};

use crate::metal::{self, Slab};
use crate::steel::Works;
use crate::theme::*;
use crate::widgets;

/// What is pressed: a key as it is named, or one of a controller's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cap {
    Key(String),
    Pad(Pad),
}

/// A controller's buttons and sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    Cross,
    LeftStick,
    RightStick,
    /// A, B, X or Y.
    Face(char),
    /// LB and RB, LT and RT.
    Bumper(&'static str),
    Trigger(&'static str),
    /// The two small ones in its middle.
    View,
    Start,
}

/// The ways to do a thing: each a chord, its keys in their order.
pub type Ways = Vec<Vec<Cap>>;

/// A key by its name, alone.
pub fn key(name: impl Into<String>) -> Ways { vec![vec![Cap::Key(name.into())]] }

/// A controller's button alone.
pub fn pad(button: Pad) -> Ways { vec![vec![Cap::Pad(button)]] }

/// Either of two.
pub fn either(one: Ways, other: Ways) -> Ways { one.into_iter().chain(other).collect() }

/// How high a cap is, the room between two of a chord, and that on either side of the stroke between two ways.
pub const HIGH: f32 = 24.0;
const NEXT: f32 = 3.0;
const OR: f32 = 7.0;

impl Cap {
    /// Its name, for who hears it.
    pub fn name(&self) -> String {
        match self {
            Cap::Key(name) => name.clone(),
            Cap::Pad(pad) => match pad {
                Pad::Cross => crate::i18n::t("D-pad").to_string(),
                Pad::LeftStick => crate::i18n::t("Left stick").to_string(),
                Pad::RightStick => crate::i18n::t("Right stick").to_string(),
                Pad::Face(letter) => letter.to_string(),
                Pad::Bumper(name) | Pad::Trigger(name) => (*name).to_string(),
                Pad::View => "View".to_string(),
                Pad::Start => "Start".to_string(),
            },
        }
    }

    /// How wide it is. (A letter's key is as wide as high, and so is what has an arrow on it.)
    fn width(&self, ui: &Ui) -> f32 {
        match self {
            Cap::Key(name) => if arrow(name).is_some() { HIGH } else { (legend(ui, name).size().x + 15.0).max(HIGH).ceil() },
            Cap::Pad(Pad::Bumper(_)) => 36.0,
            Cap::Pad(Pad::Trigger(_)) => 30.0,
            Cap::Pad(_) => HIGH,
        }
    }
}

/// What is on a key.
fn legend(ui: &Ui, name: &str) -> std::sync::Arc<egui::Galley> {
    widgets::galley(ui, RichText::new(name).font(strong(if name.chars().count() == 1 { 13.5 } else { 12.0 })))
}

/// Which way the arrow on a key points.
fn arrow(name: &str) -> Option<Vec2> {
    Some(match name { "↑" => vec2(0.0, -1.0), "↓" => vec2(0.0, 1.0), "←" => vec2(-1.0, 0.0), "→" => vec2(1.0, 0.0), _ => return None })
}

/// The names of `ways` as they are said: "Ctrl+Z / Ctrl+Y".
pub fn said(ways: &Ways) -> String {
    ways.iter().map(|chord| chord.iter().map(Cap::name).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" / ")
}

/// How wide `ways` are, side by side.
pub fn width(ui: &Ui, ways: &Ways) -> f32 {
    let chords = ways.iter().map(|chord| chord.iter().map(|cap| cap.width(ui)).sum::<f32>() + NEXT * chord.len().saturating_sub(1) as f32);
    chords.sum::<f32>() + ways.len().saturating_sub(1) as f32 * (2.0 * OR + 5.0)
}

/// Whether `cap` is held down now: a key's own, or the modifier it is.
fn held(ui: &Ui, cap: &Cap) -> bool {
    let Cap::Key(name) = cap else { return false };
    let down = ui.input(|input| input.modifiers);
    let modifiers = [(down.command, Modifiers::COMMAND), (down.alt, Modifiers::ALT), (down.shift, Modifiers::SHIFT)];
    modifiers.into_iter().any(|(held, modifier)| held && crate::keys::caps(ui.ctx(), modifier, "").first() == Some(name))
        || named(name).is_some_and(|key| ui.input(|input| input.key_down(key)))
}

/// The key that has this name on its cap, in the player's language.
fn named(name: &str) -> Option<Key> {
    use crate::i18n::t;
    let word = |english: &'static str| name == english || name == t(english);
    Some(match name {
        "↑" => Key::ArrowUp, "↓" => Key::ArrowDown, "←" => Key::ArrowLeft, "→" => Key::ArrowRight,
        _ if word("Enter") => Key::Enter,
        _ if word("Esc") => Key::Escape,
        _ if word("Tab") => Key::Tab,
        _ if word("Home") => Key::Home,
        _ if word("End") => Key::End,
        _ => return Key::from_name(name),
    })
}

/// Draws `ways` from `x` on, about the height `y`. How far they go.
pub fn paint(ui: &Ui, ways: &Ways, x: f32, y: f32) -> f32 {
    let mut x = x;
    for (at, chord) in ways.iter().enumerate() {
        if at > 0 {
            // (One way, or the other.)
            let middle = x + OR + 2.5;
            ui.painter().line_segment([pos2(middle + 2.5, y - 6.5), pos2(middle - 2.5, y + 6.5)], Stroke::new(1.2, STEEL_DIM));
            x += 2.0 * OR + 5.0;
        }
        for (at, cap) in chord.iter().enumerate() {
            if at > 0 { x += NEXT; }
            let rect = Rect::from_min_size(pos2(x, y - HIGH * 0.5), vec2(cap.width(ui), HIGH));
            one(ui, cap, rect, held(ui, cap));
            x = rect.max.x;
        }
    }
    x
}

/// One cap in `rect`, pressed down and alight where it is `held`.
fn one(ui: &Ui, cap: &Cap, rect: Rect, held: bool) {
    let painter = ui.painter();
    let (sunk, lit) = if held { (vec2(0.0, 1.0), 1.0) } else { (Vec2::ZERO, 0.0) };
    let ink = if held { CREAM_BRIGHT } else { Slab::Plate.text(0.0) };
    let words = |text: &str, size: f32, middle: Pos2| {
        let text = widgets::galley(ui, RichText::new(text).font(strong(size)));
        metal::slab_text(painter, middle + sunk - vec2(0.0, 0.5), text, ink, false);
    };
    let pad = match cap {
        Cap::Key(name) => {
            painter.add(metal::slab(ui.ctx(), rect, Slab::Plate, 0.0, held));
            match arrow(name) {
                Some(way) => pointed(painter, rect.center() + sunk, way, rect.height() * 0.2, ink),
                None => words(name, if name.chars().count() == 1 { 13.5 } else { 12.0 }, rect.center()),
            }
            return;
        }
        Cap::Pad(pad) => *pad,
    };
    let mut works = Works::new(ui.ctx(), 0.62);
    works.of(rect);
    let (middle, half) = (rect.center(), rect.height() * 0.5);
    match pad {
        Pad::Face(letter) => {
            works.cut_plate(&round(middle, half - 0.5), 2.0, lit);
            painter.add(works.done());
            words(&letter.to_string(), 13.0, middle);
        }
        Pad::LeftStick | Pad::RightStick => {
            // (A cap on its stem, hollow where the thumb lies.)
            works.cut_plate(&round(middle, half - 0.5), 2.4, lit);
            painter.add(works.done());
            let hollow = half * 0.64;
            painter.circle_filled(middle, hollow, Color32::from_black_alpha(84));
            painter.add(egui::epaint::CircleShape { center: middle + vec2(0.5, 0.8), radius: hollow, fill: Color32::TRANSPARENT, stroke: Stroke::new(1.0, Color32::from_white_alpha(52)) });
            painter.add(egui::epaint::CircleShape { center: middle, radius: hollow, fill: Color32::TRANSPARENT, stroke: Stroke::new(1.0, Color32::from_black_alpha(170)) });
            words(if pad == Pad::LeftStick { "L" } else { "R" }, 11.0, middle);
        }
        Pad::Cross => {
            let (long, arm) = (half - 0.5, half * 0.36);
            let corners = [(-arm, -long), (arm, -long), (arm, -arm), (long, -arm), (long, arm), (arm, arm), (arm, long), (-arm, long), (-arm, arm), (-long, arm), (-long, -arm), (-arm, -arm)];
            works.cut_plate(&corners.map(|(x, y)| middle + vec2(x, y)), 1.6, lit);
            painter.add(works.done());
            for way in [vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(1.0, 0.0)] {
                pointed(painter, middle + way * half * 0.68, way, half * 0.15, ink);
            }
        }
        Pad::Bumper(name) => {
            // (Low and wide, rounded off at its outer end.)
            let low = rect.shrink2(vec2(0.0, 3.0));
            works.cut_plate(&shoulder(low, name.starts_with('L'), low.height() * 0.62), 1.8, lit);
            painter.add(works.done());
            words(name, 11.0, low.center());
        }
        Pad::Trigger(name) => {
            // (Narrower, and high at the back.)
            works.cut_plate(&shoulder(rect.shrink(0.5), name.starts_with('L'), rect.height() * 0.86), 1.8, lit);
            painter.add(works.done());
            words(name, 11.0, middle + vec2(if name.starts_with('L') { 1.5 } else { -1.5 }, 2.0));
        }
        Pad::View | Pad::Start => {
            works.cut_plate(&round(middle, half * 0.80), 1.8, lit);
            painter.add(works.done());
            // (Two windows one behind the other; three lines.)
            let (dark, line) = (Color32::from_black_alpha(200), |color| Stroke::new(1.3, color));
            for (moved, color) in [(vec2(0.0, 1.0), dark), (Vec2::ZERO, ink)] {
                let at = middle + moved + sunk;
                if pad == Pad::Start {
                    for y in [-3.2, 0.0, 3.2] { painter.line_segment([at + vec2(-4.2, y), at + vec2(4.2, y)], line(color)); }
                } else {
                    let window = |min: Vec2, size: Vec2| Rect::from_min_size(at + min, size);
                    painter.rect_stroke(window(vec2(-1.8, -4.4), vec2(6.4, 5.4)), 0.0, line(color), egui::StrokeKind::Middle);
                    painter.rect_filled(window(vec2(-4.6, -1.4), vec2(6.4, 5.4)), 0.0, if color == dark { dark } else { Color32::from_rgb(70, 76, 68) });
                    painter.rect_stroke(window(vec2(-4.6, -1.4), vec2(6.4, 5.4)), 0.0, line(color), egui::StrokeKind::Middle);
                }
            }
        }
    }
}

/// An arrow on a key, `size` from its middle to its tip.
fn pointed(painter: &egui::Painter, middle: Pos2, way: Vec2, size: f32, ink: Color32) {
    let (tip, across) = (way * size, way.rot90() * size * 1.1);
    let arrow = |at: Pos2, color| egui::Shape::convex_polygon(vec![at + tip, at - tip * 0.8 + across, at - tip * 0.8 - across], color, Stroke::NONE);
    painter.add(arrow(middle + vec2(0.0, 1.0), Color32::from_black_alpha(190)));
    painter.add(arrow(middle, ink));
}

/// The outline of something round.
fn round(middle: Pos2, radius: f32) -> Vec<Pos2> {
    const SIDES: usize = 36;
    (0..SIDES).map(|k| middle + Vec2::angled(k as f32 / SIDES as f32 * std::f32::consts::TAU) * radius).collect()
}

/// The outline of a button at a controller's shoulder: `rect`, rounded off by `bend` at the top of its outer end, which is
/// at the left or the right.
fn shoulder(rect: Rect, left: bool, bend: f32) -> Vec<Pos2> {
    const STEPS: usize = 8;
    let bend = bend.min(rect.width()).min(rect.height());
    let turn = |k: usize| (k as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
    let mut out = Vec::new();
    if left {
        out.extend((0..=STEPS).map(|k| { let (sin, cos) = turn(k); pos2(rect.min.x + bend * (1.0 - cos), rect.min.y + bend * (1.0 - sin)) }));
        out.extend([rect.right_top(), rect.right_bottom(), rect.left_bottom()]);
    } else {
        out.push(rect.left_top());
        out.extend((0..=STEPS).map(|k| { let (sin, cos) = turn(k); pos2(rect.max.x - bend * (1.0 - sin), rect.min.y + bend * (1.0 - cos)) }));
        out.extend([rect.right_bottom(), rect.left_bottom()]);
    }
    // (Where a bend takes all of a side, its last point and the corner are one.)
    out.dedup_by(|a, b| a.distance(*b) < 0.1);
    out
}

/// A line of a list of keys: `ways` in a column `column` wide, and what they do (`does`, in the player's language) after
/// it, in as many lines as it takes. One thing to who hears it: "Ctrl+Z / Ctrl+Y: Undo, redo".
pub fn row(ui: &mut Ui, ways: &Ways, does: &str, column: f32) -> egui::Response {
    let room = (ui.available_width() - column).max(40.0);
    let words = widgets::wrapped_galley(ui, RichText::new(does).font(body(13.5)).color(TEXT), room);
    let high = (HIGH + 6.0).max(words.size().y + 8.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {does}", said(ways))));
    if ui.is_rect_visible(rect) {
        // (Words of more than a line begin level with the keys.)
        let y = rect.min.y + 3.0 + HIGH * 0.5;
        paint(ui, ways, rect.min.x, y);
        let first = words.rows.first().map_or(words.size().y, |row| row.rect().height());
        ui.painter().galley(pos2(rect.min.x + column, y - first * 0.5), words, TEXT);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names as they are said and read: the keys of a chord joined, one way or the other parted.
    #[test]
    fn ways_are_said_as_they_are_written() {
        let chord = |keys: &[&str]| keys.iter().map(|key| Cap::Key((*key).to_string())).collect::<Vec<_>>();
        assert_eq!(said(&either(vec![chord(&["Ctrl", "Z"])], vec![chord(&["Ctrl", "Y"])])), "Ctrl+Z / Ctrl+Y");
        assert_eq!(said(&either(pad(Pad::Cross), pad(Pad::LeftStick))), "D-pad / Left stick");
        assert_eq!(said(&key("F5")), "F5");
    }

    /// Every cap keeps to its place, whatever is on it, and a shape's outline goes round it once, clockwise.
    #[test]
    fn outlines_go_round_clockwise() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(36.0, 18.0));
        for outline in [round(rect.center(), 9.0), shoulder(rect, true, 11.0), shoulder(rect, false, 11.0), shoulder(rect, true, 30.0)] {
            let area: f32 = (0..outline.len()).map(|k| { let (a, b) = (outline[k], outline[(k + 1) % outline.len()]); a.x * b.y - b.x * a.y }).sum();
            assert!(area > 0.0, "{outline:?}");
            assert!(outline.iter().all(|at| rect.expand(0.1).contains(*at)), "{outline:?}");
        }
    }
}
