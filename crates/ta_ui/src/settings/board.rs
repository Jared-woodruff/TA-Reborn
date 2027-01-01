//! The keyboard, drawn: which key does what, all at once, at the foot of CONTROLS. A key with something to
//! do is a worn plate, a line at its foot in the colour of its kind of action, one with nothing to do dark
//! glass; two actions of one place on one key glow. The pointer on a key tells what it does, a click leads to
//! its row; and while a row waits for a key, a click gives it that one. Ctrl, Alt and Shift, held or clicked,
//! show what the keys do with them.
//!
//! A picture of the list over it, for the eye and the mouse: the keyboard and a screen reader have the list.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use egui::{Color32, CornerRadius, Event, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use ta_config::Keys;
use ta_config::keys::{Action, Chord};

use super::plaque::{Said, Told};
use crate::i18n::t;
use crate::metal::{self, Slab};
use crate::steel::{self, Lamp};
use crate::theme::*;
use crate::widgets;

/// Each kind of action's colour, in the order of [`Keys::GROUPS`]: ORDERS, SELECTING, CONTROL GROUPS, CAMERA,
/// RIDING IN A UNIT, GAME.
pub(super) const KINDS: [Color32; 6] = [Color32::from_rgb(244, 206, 66), GREEN, SKY, CREAM, Color32::from_rgb(190, 150, 232), Color32::from_rgb(236, 124, 72)];

/// The colour of `action`'s kind, and the kind.
pub(super) fn kind_of(action: &str) -> Option<(&'static str, Color32)> {
    Keys::GROUPS.iter().zip(KINDS).find(|(group, _)| group.actions.iter().any(|(id, ..)| *id == action)).map(|(group, colour)| (group.title, colour))
}

/// A key of the drawing: its name in a binding ("" for one nothing can be given to), what is on it, and where
/// it is, in keys.
struct Cap {
    name: &'static str,
    legend: &'static str,
    at: Pos2,
    size: Vec2,
}

/// How many keys the drawing is across and down.
const ACROSS: f32 = 22.3;
const DOWN: f32 = 6.35;
/// The dark round it, and the largest and the smallest a key is drawn.
const ROUND: f32 = 10.0;
const LARGEST: f32 = 34.0;
const SMALLEST: f32 = 20.0;
/// The least left of the list over it.
const LIST: f32 = 190.0;

/// The keyboard as it is laid out in the US (a binding is a key's place, by its name there), and a mouse.
fn caps() -> &'static [Cap] {
    static CAPS: OnceLock<Vec<Cap>> = OnceLock::new();
    CAPS.get_or_init(|| {
        let mut caps = Vec::new();
        let mut row = |x: f32, y: f32, keys: &[(&'static str, &'static str, f32)]| {
            let mut x = x;
            for &(name, legend, wide) in keys {
                caps.push(Cap { name, legend, at: pos2(x, y), size: vec2(wide, 1.0) });
                x += wide;
            }
        };
        row(0.0, 0.0, &[("", "Esc", 1.0)]);
        row(2.0, 0.0, &[("F1", "F1", 1.0), ("F2", "F2", 1.0), ("F3", "F3", 1.0), ("F4", "F4", 1.0)]);
        row(6.5, 0.0, &[("F5", "F5", 1.0), ("F6", "F6", 1.0), ("F7", "F7", 1.0), ("F8", "F8", 1.0)]);
        row(11.0, 0.0, &[("F9", "F9", 1.0), ("F10", "F10", 1.0), ("F11", "F11", 1.0), ("F12", "F12", 1.0)]);
        row(0.0, 1.35, &[("Backtick", "`", 1.0), ("1", "1", 1.0), ("2", "2", 1.0), ("3", "3", 1.0), ("4", "4", 1.0), ("5", "5", 1.0), ("6", "6", 1.0), ("7", "7", 1.0), ("8", "8", 1.0),
            ("9", "9", 1.0), ("0", "0", 1.0), ("Minus", "-", 1.0), ("Equals", "=", 1.0), ("Backspace", "Bksp", 2.0)]);
        row(0.0, 2.35, &[("Tab", "Tab", 1.5), ("Q", "Q", 1.0), ("W", "W", 1.0), ("E", "E", 1.0), ("R", "R", 1.0), ("T", "T", 1.0), ("Y", "Y", 1.0), ("U", "U", 1.0), ("I", "I", 1.0),
            ("O", "O", 1.0), ("P", "P", 1.0), ("OpenBracket", "[", 1.0), ("CloseBracket", "]", 1.0), ("Backslash", "\\", 1.5)]);
        row(0.0, 3.35, &[("", "", 1.75), ("A", "A", 1.0), ("S", "S", 1.0), ("D", "D", 1.0), ("F", "F", 1.0), ("G", "G", 1.0), ("H", "H", 1.0), ("J", "J", 1.0), ("K", "K", 1.0),
            ("L", "L", 1.0), ("Semicolon", ";", 1.0), ("Quote", "'", 1.0), ("Enter", "Enter", 2.25)]);
        row(0.0, 4.35, &[("Shift", "Shift", 2.25), ("Z", "Z", 1.0), ("X", "X", 1.0), ("C", "C", 1.0), ("V", "V", 1.0), ("B", "B", 1.0), ("N", "N", 1.0), ("M", "M", 1.0),
            ("Comma", ",", 1.0), ("Period", ".", 1.0), ("Slash", "/", 1.0), ("Shift", "Shift", 2.75)]);
        row(0.0, 5.35, &[("Ctrl", "Ctrl", 1.25), ("", "", 1.25), ("Alt", "Alt", 1.25), ("Space", "", 6.25), ("Alt", "Alt", 1.25), ("", "", 1.25), ("", "", 1.25), ("Ctrl", "Ctrl", 1.25)]);
        row(15.25, 1.35, &[("Insert", "Ins", 1.0), ("Home", "Home", 1.0), ("PageUp", "PgUp", 1.0)]);
        row(15.25, 2.35, &[("Delete", "Del", 1.0), ("End", "End", 1.0), ("PageDown", "PgDn", 1.0)]);
        row(16.25, 4.35, &[("Up", "", 1.0)]);
        row(15.25, 5.35, &[("Left", "", 1.0), ("Down", "", 1.0), ("Right", "", 1.0)]);
        // The mouse: its two buttons with the wheel between them, its back, and the two at its side.
        let mut place = |name, x: f32, y: f32, wide: f32, tall: f32| caps.push(Cap { name, legend: "", at: pos2(x, y), size: vec2(wide, tall) });
        place("MouseLeft", 19.4, 1.35, 1.15, 1.9);
        place("MouseMiddle", 20.55, 1.6, 0.6, 1.4);
        place("MouseRight", 21.15, 1.35, 1.15, 1.9);
        place("", 19.4, 3.25, 2.9, 2.85);
        place("Mouse5", 18.85, 3.35, 0.55, 0.95);
        place("Mouse4", 18.85, 4.3, 0.55, 0.95);
        caps
    })
}

/// What is on a key in the player's own language, of those that have a name there (Strg, Umschalt, Pos1).
fn own_name(legend: &'static str) -> Option<&'static str> {
    ["Esc", "Tab", "Enter", "Shift", "Ctrl", "Home", "End"].contains(&legend).then(|| t(legend))
}

/// How large a key is on a board in `rect`.
fn key_size(rect: Rect) -> f32 {
    ((rect.width() - 2.0 * ROUND) / ACROSS).min((rect.height() - 2.0 * ROUND) / DOWN)
}

/// Where `cap` is on a board in `rect`, on the grid of the screen's pixels (`pixel` of them a point).
fn place(rect: Rect, pixel: f32, cap: &Cap) -> Rect {
    let key = key_size(rect);
    let origin = rect.center() - vec2(ACROSS, DOWN) * key / 2.0;
    let snap = |v: f32| (v * pixel).round() / pixel;
    let (min, max) = (origin + cap.at.to_vec2() * key, origin + (cap.at.to_vec2() + cap.size) * key);
    Rect::from_min_max(pos2(snap(min.x) + 1.0, snap(min.y) + 1.0), pos2(snap(max.x) - 1.0, snap(max.y) - 1.0))
}

/// Where the key called `name` is on the board as last drawn.
#[cfg(test)]
pub(super) fn drawn(ctx: &egui::Context, name: &str) -> Rect {
    let board = ctx.read_response(Id::new(BOARD)).expect("the keyboard is drawn").rect;
    place(board, ctx.pixels_per_point(), caps().iter().find(|cap| cap.name == name).expect("a key"))
}

const BOARD: &str = "ta_ui::settings::board";

/// What a click on it asks for.
#[derive(Debug, PartialEq)]
pub(super) enum Asked {
    /// The row of this action, brought into sight.
    Row(&'static str),
    /// This binding, for the action that waits for one.
    Key(String),
}

/// The drawn keyboard's own state.
#[derive(Default)]
pub(super) struct Board {
    /// Ctrl, Alt and Shift clicked on it: held down until they are clicked again.
    latched: [bool; 3],
    /// The keys held down on the real one, by where they are.
    down: Vec<&'static str>,
    /// How many clicks there were on one key: each leads to the next of its actions.
    turn: (Option<Chord>, usize),
    /// What is on each key, and the actions that clash, for these bindings (looked up anew as they change).
    known: Option<Known>,
    /// It lies on a screen of its host's: it draws no well of its own.
    pub bare: bool,
}

struct Known {
    keys: Keys,
    on: BTreeMap<&'static str, Vec<(Chord, usize, &'static Action)>>,
    clashes: Vec<&'static str>,
}

impl Known {
    fn of(keys: &Keys) -> Known {
        let mut on: BTreeMap<&'static str, Vec<(Chord, usize, &'static Action)>> = BTreeMap::new();
        for (kind, group) in Keys::GROUPS.iter().enumerate() {
            for action in group.actions {
                if let Some(chord) = keys.chord(action.0) {
                    on.entry(chord.key).or_default().push((chord, kind, action));
                }
            }
        }
        Known { keys: keys.clone(), on, clashes: keys.conflicts().into_keys().collect() }
    }
}

impl Board {
    /// How tall it stands at the foot of a list with `room` (its keys as large as that is wide, and as leaves
    /// the list its least; `under`: what else stands between the two), or None where they would be too small.
    pub fn height(room: Vec2, under: f32) -> Option<f32> {
        let key = ((room.x - 2.0 * ROUND) / ACROSS).min((room.y - under - LIST - 2.0 * ROUND) / DOWN).min(LARGEST);
        (key >= SMALLEST).then(|| (DOWN * key + 2.0 * ROUND).floor())
    }

    /// Takes note of the keys pressed this frame, before anything else takes them; and the last of them that
    /// went down, for what it does to be told.
    pub fn listen(&mut self, ui: &Ui) -> Option<&'static str> {
        let named = |key: Key| Chord::KEYS.iter().copied().find(|name| *name == key.name());
        let mut pressed = None;
        ui.input(|i| {
            for event in &i.events {
                if let Event::Key { key, physical_key, pressed: down, repeat, .. } = event
                    && let Some(name) = named(physical_key.unwrap_or(*key))
                {
                    self.down.retain(|held| *held != name);
                    if *down {
                        self.down.push(name);
                        if !repeat {
                            pressed = Some(name);
                        }
                    }
                }
            }
            // (Let go of while another window had the keyboard.)
            if i.keys_down.is_empty() {
                self.down.clear();
            }
        });
        pressed
    }

    /// Ctrl, Alt and Shift as they are held, on the keyboard or on the drawing.
    fn with(&self, ui: &Ui) -> [bool; 3] {
        let held = ui.input(|i| [i.modifiers.ctrl || i.modifiers.command, i.modifiers.alt, i.modifiers.shift]);
        [0, 1, 2].map(|i| held[i] || self.latched[i])
    }

    /// What `chord` does, for the plaque.
    fn told(&self, chord: Chord, on: &[(usize, &'static Action)]) -> Told {
        let said = |&(kind, action): &(usize, &'static Action)| Said { kind: Some((Keys::GROUPS[kind].title, KINDS[kind])), words: crate::keys::what(action) };
        let said = if on.is_empty() { vec![Said { kind: None, words: t("Nothing uses this key.").to_string() }] } else { on.iter().map(said).collect() };
        Told { key: chord.key, name: crate::keys::shown(&chord.to_string()), said }
    }

    /// Draws it in `rect` with `keys` on it. `looked`: the action whose row is looked at, its key in green light;
    /// `waiting`: the action that waits for a key; `pressed`: the key that just went down. What the key under
    /// the pointer (or that one) does, and what a click asks for.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, keys: &Keys, looked: &str, waiting: Option<&'static str>, pressed: Option<&'static str>) -> (Option<Told>, Option<Asked>) {
        if self.known.as_ref().is_none_or(|known| known.keys != *keys) {
            self.known = Some(Known::of(keys));
        }
        let response = ui.interact(rect, Id::new(BOARD), Sense::CLICK);
        let with = self.with(ui);
        let key = key_size(rect);
        let pixel = ui.pixels_per_point();
        let place = |cap: &Cap| place(rect, pixel, cap);
        let pointer = response.hover_pos();
        let under = pointer.and_then(|p| caps().iter().find(|cap| place(cap).expand(1.0).contains(p)));
        let shown = keys.chord(looked).filter(|_| waiting.is_none());
        let modifier = |name: &str| ["Ctrl", "Alt", "Shift"].iter().position(|modifier| *modifier == name);

        let known = self.known.as_ref().unwrap();
        let now = |name: &'static str| Chord { ctrl: with[0], alt: with[1], shift: with[2], key: name };
        // What a key does with the modifiers held as they are.
        let on = |name: &'static str| -> Vec<(usize, &'static Action)> {
            known.on.get(name).map_or_else(Vec::new, |on| on.iter().filter(|(chord, ..)| *chord == now(name)).map(|&(_, kind, action)| (kind, action)).collect())
        };
        let can_take = |name: &str| waiting.is_some_and(|action| match name {
            "MouseLeft" => action.starts_with("ride_"),
            "MouseRight" => Keys::takes_right_button(action),
            _ => true,
        });

        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if !self.bare {
            painter.add(metal::well(rect, BG_DEEP));
        }
        // (F1 to F12 all in one size, between a letter's and a word's.)
        let letters = |cap: &Cap| match cap.legend.len() {
            0 | 1 => (key * 0.46).round().max(9.0),
            _ if cap.legend.starts_with('F') => (key * 0.38).round().max(8.0),
            _ => (key * 0.33).round().max(8.0),
        };
        for cap in caps() {
            let at = place(cap);
            let modifies = modifier(cap.name);
            let here = if cap.name.is_empty() || modifies.is_some() { Vec::new() } else { on(cap.name) };
            let clash = here.iter().any(|(_, action)| known.clashes.contains(&action.0));
            let lit = shown.is_some_and(|chord| chord.key == cap.name || modifies.is_some_and(|i| [chord.ctrl, chord.alt, chord.shift][i]));
            let down = modifies.map_or_else(|| self.down.contains(&cap.name), |i| with[i]) || (under.is_some_and(|over| std::ptr::eq(over, cap)) && response.is_pointer_button_down_on() && !cap.name.is_empty());
            // (The light the pointer carries over the metal.)
            let near = pointer.map_or(0.0, |p| (1.0 - at.distance_to_pos(p) / (3.2 * key)).max(0.0));
            let hot = if under.is_some_and(|over| std::ptr::eq(over, cap)) { 1.0 } else { near * near * 0.7 };
            let plate = !here.is_empty() || modifies.is_some() || (cap.name.is_empty() && cap.size.y > 2.0);
            if clash {
                painter.rect_filled(at.expand(2.5), CornerRadius::ZERO, WARN.gamma_multiply(0.30));
            }
            if plate {
                painter.add(metal::slab(ui.ctx(), at, Slab::Plate, hot, down));
            } else {
                painter.add(metal::vgrad(at, Color32::from_rgb(13, 20, 9).lerp_to_gamma(LIVE_DEEP, 0.7 * hot), Color32::from_rgb(8, 13, 5).lerp_to_gamma(LIVE_DEEP, 0.4 * hot)));
                painter.rect_stroke(at, CornerRadius::ZERO, Stroke::new(1.0, LINE), StrokeKind::Inside);
            }
            if lit {
                painter.rect_filled(at.shrink(1.0), CornerRadius::ZERO, LIVE_DIM.gamma_multiply(0.55));
                painter.rect_stroke(at.shrink(0.5), CornerRadius::ZERO, Stroke::new(1.5, LIVE_BRIGHT), StrokeKind::Inside);
            } else if clash {
                painter.rect_stroke(at.shrink(0.5), CornerRadius::ZERO, Stroke::new(1.5, WARN), StrokeKind::Inside);
            } else if can_take(cap.name) && !cap.name.is_empty() && modifies.is_none() {
                painter.rect_stroke(at.shrink(0.5), CornerRadius::ZERO, Stroke::new(1.0, LIVE.gamma_multiply(if hot >= 1.0 { 0.9 } else { 0.35 })), StrokeKind::Inside);
            }
            let sunk = if down { 1.0 } else { 0.0 };
            // What is on it.
            let ink = if lit { CREAM_BRIGHT } else if plate { Slab::Plate.text(hot) } else { STEEL_DIM.lerp_to_gamma(TEXT, near) };
            let lines = !here.is_empty();
            let middle = at.center() + vec2(0.0, sunk - if lines { key * 0.07 } else { 0.0 });
            if let Some(way) = [("Up", vec2(0.0, -1.0)), ("Down", vec2(0.0, 1.0)), ("Left", vec2(-1.0, 0.0)), ("Right", vec2(1.0, 0.0))].iter().find(|(name, _)| *name == cap.name).map(|(_, way)| *way) {
                let (tip, across) = (way * key * 0.17, way.rot90() * key * 0.17);
                let arrow = |c: Pos2, colour| egui::Shape::convex_polygon(vec![c + tip, c - tip + across, c - tip - across], colour, Stroke::NONE);
                painter.add(arrow(middle + vec2(0.0, 1.0), Color32::from_black_alpha(170)));
                painter.add(arrow(middle, ink));
            } else if !cap.legend.is_empty() {
                let set = |words: &str| painter.layout_no_wrap(words.to_string(), strong(letters(cap)), ink);
                let text = own_name(cap.legend).map(set).filter(|text| text.size().x <= at.width() - 3.0).unwrap_or_else(|| set(cap.legend));
                let corner = (middle - text.size() / 2.0).round();
                painter.galley_with_override_text_color(corner + vec2(0.0, 1.0), text.clone(), Color32::from_black_alpha(190));
                painter.galley(corner, text, ink);
            }
            // Its kinds of action, a line in the colour of each along its foot.
            if lines && !lit {
                let mut kinds: Vec<usize> = here.iter().map(|(kind, _)| *kind).collect();
                kinds.dedup();
                let line = Rect::from_min_max(pos2(at.min.x + 4.0, at.max.y - 4.5 + sunk), pos2(at.max.x - 4.0, at.max.y - 2.5 + sunk));
                let wide = line.width() / kinds.len() as f32;
                for (i, kind) in kinds.iter().enumerate() {
                    let part = Rect::from_min_size(pos2(line.min.x + wide * i as f32, line.min.y), vec2(wide - if i + 1 < kinds.len() { 1.0 } else { 0.0 }, line.height()));
                    painter.rect_filled(part, CornerRadius::ZERO, KINDS[*kind]);
                }
            }
            if modifies.is_some_and(|i| self.latched[i]) {
                steel::lamp(&painter, pos2(at.max.x - 7.0, at.min.y + 8.0), 8.0, Lamp::Green, 1.0);
            }
        }
        if let Some(p) = pointer {
            widgets::soft_glow(&painter, p, 0.0, 3.6 * key, Color32::from_rgba_premultiplied(9, 24, 7, 0));
        }

        // What is under the pointer; or the key just pressed.
        let names = |cap: &&Cap| !cap.name.is_empty() && modifier(cap.name).is_none();
        let told = pressed.or_else(|| under.filter(names).map(|cap| cap.name)).filter(|name| caps().iter().any(|cap| cap.name == *name)).map(|name| self.told(now(name), &on(name)));
        let mut asked = None;
        if response.clicked() && let Some(cap) = under.filter(|cap| !cap.name.is_empty()) {
            if let Some(i) = modifier(cap.name) {
                self.latched[i] = !self.latched[i];
                crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
            } else if waiting.is_some() {
                if can_take(cap.name) {
                    asked = Some(Asked::Key(now(cap.name).to_string()));
                    crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
                }
            } else {
                let (chord, on) = (now(cap.name), on(cap.name));
                if !on.is_empty() {
                    let turn = if self.turn.0 == Some(chord) { self.turn.1 + 1 } else { 0 };
                    self.turn = (Some(chord), turn);
                    asked = Some(Asked::Row(on[turn % on.len()].1.0));
                    crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
                }
            }
        }
        if under.is_some_and(|cap| modifier(cap.name).is_some() || (!cap.name.is_empty() && (can_take(cap.name) || (waiting.is_none() && !on(cap.name).is_empty())))) {
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        (told, asked)
    }

    /// Lets go of what was clicked on it (the page left, another category shown).
    pub fn rest(&mut self) {
        (self.latched, self.turn) = ([false; 3], (None, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key an action begins with is on the drawing, once, no key over another, and the drawing as large
    /// as it says.
    #[test]
    fn every_key_the_actions_begin_with_is_drawn() {
        for action in Keys::actions() {
            if let Some(chord) = Keys::default().chord(action.0) {
                assert_eq!(caps().iter().filter(|cap| cap.name == chord.key).count(), 1, "{}: {}", action.0, chord.key);
            }
        }
        for cap in caps().iter().filter(|cap| !cap.name.is_empty() && !["Ctrl", "Alt", "Shift"].contains(&cap.name)) {
            assert!(Chord::KEYS.contains(&cap.name) || Chord::BUTTONS.contains(&cap.name), "{}", cap.name);
        }
        let places: Vec<Rect> = caps().iter().map(|cap| Rect::from_min_size(cap.at, cap.size)).collect();
        for (i, one) in places.iter().enumerate() {
            assert!(Rect::from_min_size(Pos2::ZERO, vec2(ACROSS + 0.01, DOWN + 0.01)).contains_rect(*one), "{}", caps()[i].name);
            for (j, other) in places.iter().enumerate().skip(i + 1) {
                assert!(!one.shrink(0.01).intersects(other.shrink(0.01)), "{} over {}", caps()[i].name, caps()[j].name);
            }
        }
    }

    /// It stands where its keys are large enough to read and the list over it keeps enough of its rows: smaller
    /// where a taller plaque leaves it less, never out of its room.
    #[test]
    fn it_stands_where_there_is_room_for_it() {
        let wide = Board::height(vec2(566.0, 454.0), 80.0).expect("in the launcher as it opens");
        let closer = Board::height(vec2(566.0, 454.0), 100.0).expect("with a taller plaque");
        assert!(closer < wide && 454.0 - 100.0 - closer >= LIST, "{wide} {closer}");
        assert_eq!(Board::height(vec2(566.0, 370.0), 80.0), None, "too low");
        assert_eq!(Board::height(vec2(400.0, 900.0), 80.0), None, "too narrow");
        let large = Board::height(vec2(1400.0, 1200.0), 8.0).unwrap();
        assert_eq!(large, (DOWN * LARGEST + 2.0 * ROUND).floor(), "and no larger than it reads well");
    }

    /// Each kind of action has a colour of its own, and every action its kind.
    #[test]
    fn every_action_has_its_kinds_colour() {
        assert_eq!(KINDS.len(), Keys::GROUPS.len());
        for group in Keys::GROUPS {
            for action in group.actions {
                assert_eq!(kind_of(action.0).unwrap().0, group.title);
            }
        }
        for (i, one) in KINDS.iter().enumerate() {
            assert!(!KINDS[i + 1..].contains(one));
        }
    }
}
