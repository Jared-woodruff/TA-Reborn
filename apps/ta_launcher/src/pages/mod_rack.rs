//! The rack the load order stands in: how its screen is shared between the game's own plate, a drawer for each mod that
//! is on and the bays of those that are off; and its steel: the game's nameplate, the handles the drawers are taken by,
//! a number stamped into each and a lamp on it, the bars between them.

use egui::emath::GuiRounding as _;
use egui::{Color32, Galley, Pos2, Rect, RichText, Ui, Vec2, pos2, vec2};
use std::sync::Arc;
use ta_ui::metal::{self, Slab};
use ta_ui::steel::{self, Lamp, Piece, Works};

use super::mods;
use crate::library::screen::{Screen, by, level_with};
use crate::library;
use crate::mod_library::View;
use crate::theme::*;
use crate::widgets;

/// From one drawer to the next, in a window no higher than most: six of them and more.
pub(super) const ROW: f32 = 52.0;
/// The most it is, in a small window and in a large one: a drawer as high as the library's rows, where few are on.
const TALL: (f32, f32) = (86.0, 114.0);
/// How much higher than that what the bays under them leave over makes them: what is on is what the page is about.
const GROWN: f32 = 0.35;
/// The game's own plate, at the head of the order, at least.
pub(super) const BASE_ROW: f32 = 46.0;
/// A bay of a mod that is off where it is a row, and how wide that is at least.
const LOW: (f32, f32) = (54.0, 66.0);
const LOW_WIDE: (f32, f32) = (300.0, 360.0);
/// For the rack to end where its screen does: how much higher than its usual a bay that is a row may be, and how much
/// taller than wide the picture of one that is a card.
const STRETCH: f32 = 1.7;
const PORTRAIT: f32 = 1.35;

/// Across a drawer, from the middle of the conduit at its left: the lamp on its handle, the grooves it is held by, its
/// number's middle; then its picture ([`words_at`]: and the words).
const LAMP_AT: f32 = 12.0;
const GROOVES_AT: f32 = 24.0;
const NUMBER_AT: f32 = 57.0;
pub(super) const PICTURE_AT: f32 = 80.0;

/// How wide the picture is on a row so wide, and where the words start past it.
pub(super) fn picture_width(row: f32) -> f32 { ((row - 480.0) * 0.55).round().clamp(84.0, 280.0) }
pub(super) fn words_at(row: f32) -> f32 { PICTURE_AT + picture_width(row) + if row < 720.0 { 12.0 } else { 16.0 } }

/// How the order's screen is shared, every part as high as there is room for: the drawers first, then the bays under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rack {
    /// The screen's height, and how wide the rack is in it: conduit to conduit, or as far as the channel its scroll bar
    /// runs in.
    room: f32,
    pub width: f32,
    pub lane: bool,
    /// The game's plate.
    pub base: f32,
    /// How many mods are on, and how far it is from one's drawer to the next.
    on: usize,
    pub pitch: f32,
    /// The strip over those that are off (nothing where none is).
    pub head: f32,
    /// Their bays: how many side by side and how many rows of them, how high one is at its usual, and the room its words
    /// have under its picture (none: they are beside it).
    pub columns: usize,
    rows: usize,
    usual: f32,
    under: f32,
}

impl Rack {
    /// The rack in a screen of `room`, in a window so high: `on` mods in it, and `off` of them under those.
    pub fn of(room: Vec2, window: f32, weight: f32, on: usize, off: usize) -> Rack {
        let whole = Self::laid(room, room.x, window, weight, on, off);
        if whole.length() <= room.y + 0.5 { return whole; }
        Rack { lane: true, ..Self::laid(room, (room.x - library::channel(weight)).max(1.0), window, weight, on, off) }
    }

    fn laid(room: Vec2, width: f32, window: f32, weight: f32, on: usize, off: usize) -> Rack {
        let base = by(weight, BASE_ROW, 60.0).round();
        let head = if off == 0 { 0.0 } else { library::HEADING };
        let low = by(weight, LOW.0, LOW.1).round();
        let least = (ROW + (window - 720.0) * 0.045).round().clamp(ROW, 68.0);
        let most = by(weight, TALL.0, TALL.1).round().max(least);
        let pitch = if on == 0 { least } else { ((room.y - base - head - low) / on as f32).floor().clamp(least, most) };
        let rack = Rack { room: room.y, width, lane: false, base, on, pitch, head, columns: 1, rows: 1, usual: low, under: 0.0 };
        if off == 0 { return rack.grown(); }
        // (As the library's cards where all of them fit so, or where none of this does and a row of them is in sight
        // whole; else as its rows.)
        let left = rack.left();
        let (cards, words) = (mods::mod_layout(View::Grid, weight, width), mods::card_words(weight));
        // (Few of them fill their row, none more than a third wider than there.)
        let few = off.clamp((cards.columns * 3).div_ceil(4), cards.columns);
        let cards = library::Layout { columns: few, card: vec2(width / few as f32, ((cards.card.y - words) * cards.columns as f32 / few as f32 + words).round()), ..cards };
        let low = library::layout(width, by(weight, LOW_WIDE.0, LOW_WIDE.1), 0.0, low);
        let long = |layout: &library::Layout| off.div_ceil(layout.columns) as f32 * layout.card.y;
        let (layout, under) = if long(&cards) * 0.88 <= left || long(&low) > left && left >= cards.card.y * 1.3 { (cards, words) } else { (low, 0.0) };
        Rack { columns: layout.columns, rows: off.div_ceil(layout.columns), usual: layout.card.y, under, ..rack }.grown()
    }

    /// The same with what the bays leave over at their usual given to the drawers first ([`GROWN`]).
    fn grown(self) -> Rack {
        let over = (self.left() - self.rows as f32 * self.usual).max(0.0);
        let more = (over / self.on.max(1) as f32).min(self.pitch * GROWN).floor();
        Rack { pitch: self.pitch + more, ..self }
    }

    /// What is left for the bays.
    fn left(&self) -> f32 { self.room - self.base - self.on as f32 * self.pitch - self.head }

    /// How high a bay is: what there is room for, near its usual.
    pub fn bay(&self) -> f32 {
        let share = (self.left() / self.rows as f32).floor();
        // (The empty one at the end of an order with no mod off is all that is left.)
        if self.head == 0.0 { return share.max(self.usual); }
        let most = if self.under > 0.0 { self.width / self.columns as f32 * PORTRAIT + self.under } else { self.usual * STRETCH };
        if share < self.usual * 0.88 { self.usual } else { share.min(most.round()) }
    }

    /// How tall its picture is over its words; none where it is beside them.
    pub fn well(&self) -> Option<f32> { (self.under > 0.0).then(|| self.bay() - self.under) }

    /// How far down the drawers go: where the bays begin.
    pub fn under_rows(&self) -> f32 { self.base + self.on as f32 * self.pitch }

    /// How far down all of it goes.
    pub fn length(&self) -> f32 { self.base + self.on as f32 * self.pitch + self.head + self.rows as f32 * self.bay() }
}

/// `words` punched into a worn plate about `middle`: dark, the light on the lower edge of every stroke; filled with bright
/// paint as far as it is `lit`.
fn stamped(ui: &Ui, middle: Pos2, words: Arc<Galley>, lit: f32) {
    let at = level_with(&words, middle.x - words.size().x * 0.5, middle.y);
    let painter = ui.painter();
    painter.galley_with_override_text_color(at + vec2(0.9, 1.1), words.clone(), Color32::from_white_alpha(64));
    painter.galley_with_override_text_color(at + vec2(-0.6, -0.6), words.clone(), Color32::from_black_alpha(120));
    painter.galley_with_override_text_color(at, words, Color32::from_rgb(19, 23, 18).lerp_to_gamma(CREAM_BRIGHT, lit));
}

fn figures(ui: &Ui, number: usize, size: f32) -> Arc<Galley> { widgets::galley(ui, RichText::new(format!("{number:02}")).font(display(size))) }

/// How large the numbers are on drawers so high.
fn number_size(high: f32) -> f32 { egui::remap_clamp(high, 52.0..=156.0, 23.0..=40.0) }

/// The game's own plate along the head of the rack, `rect`: bolted on, its number before the first, its name in letters of
/// cast metal as far as the mods' pictures go.
pub(super) fn nameplate(ui: &Ui, rect: Rect, weight: f32) {
    let plate = rect.with_max_x(rect.left() + PICTURE_AT + picture_width(rect.width()));
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), plate, Slab::Plate, 0.0, false));
    let mut works = Works::new(ui.ctx(), (weight * 0.8).max(0.62));
    let (across, down) = (9.0, (rect.height() * 0.2).max(9.0));
    for x in [plate.left() + steel::half(weight) + across, plate.right() - across] {
        for y in [plate.top() + down, plate.bottom() - down] { works.put(Piece::Bolt, pos2(x, y)); }
    }
    painter.add(works.done());
    let middle = rect.center().y;
    stamped(ui, pos2(rect.left() + NUMBER_AT, middle), figures(ui, 0, 23.0), 0.0);
    let (from, to) = (rect.left() + PICTURE_AT, plate.right() - 2.0 * across);
    let name = widgets::fitted_letters(ui, |size| RichText::new("TOTAL ANNIHILATION").font(display(size)), by(weight, 20.0, 27.0), 1.2, (to - from).max(20.0), 0.4);
    metal::embossed(painter, level_with(&name, from, middle), name, CREAM);
}

/// What a drawer's handle shows: its place in the order; whether it is in hand, or how far it is pointed at; what its
/// lamp says, and how far that is alight.
pub(super) struct Handle {
    pub number: usize,
    pub lit: f32,
    pub held: bool,
    pub lamp: Lamp,
    pub on: f32,
}

/// The handle of the drawer `rect`, at its left: worn steel with grooves to hold it by.
pub(super) fn handle(ui: &Ui, rect: Rect, of: &Handle) {
    // (Its far end under the picture that is laid over it.)
    let plate = rect.with_max_x(rect.left() + PICTURE_AT + 12.0);
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), plate, Slab::Plate, if of.held { 1.0 } else { 0.8 * of.lit }, false));
    let middle = rect.center().y;
    // Its lamp, in cells up it as a gauge's: as high as the number, or higher.
    let high = (rect.height() * 0.46 / 8.0).round().max(3.0) * 8.0 - 2.0;
    let lamp = Rect::from_center_size(pos2(rect.left() + LAMP_AT + 2.5, middle), vec2(6.0, high)).round_ui();
    let mut works = Works::new(ui.ctx(), 1.0);
    works.fill(lamp.expand(1.5), Color32::from_black_alpha(165));
    works.lights_by(lamp, |_, _| (of.lamp, of.on, 0.0));
    painter.add(works.done());
    // The grooves: cut into the steel, the light on their lower lips.
    let grooves = if rect.height() > 76.0 { 5 } else { 3 };
    for k in 0..grooves {
        let y = (middle + (k as f32 - (grooves - 1) as f32 * 0.5) * 6.0).round();
        let groove = Rect::from_min_size(pos2(rect.left() + GROOVES_AT, y - 1.5), vec2(11.0, 2.0));
        painter.rect_filled(groove.translate(vec2(0.0, 1.5)), 0.0, Color32::from_white_alpha(46));
        painter.rect_filled(groove, 0.0, Color32::from_rgb(20, 24, 19));
    }
    stamped(ui, pos2(rect.left() + NUMBER_AT, middle), figures(ui, of.number, number_size(rect.height())), if of.held { 1.0 } else { 0.0 });
}

/// The bars of the rack across its `screen` at each of `ys`, from its left to `right`.
pub(super) fn bars(ui: &Ui, screen: &Screen, right: f32, ys: impl Iterator<Item = f32>) {
    let mut works = Works::new(ui.ctx(), screen.weight);
    for y in ys { works.divider_across(y, screen.path.min.x, right); }
    ui.painter().add(works.done());
}

/// The bars round a row of bays `rect`, the first `taken` of its `rack`'s columns with one each (the last of them as wide as
/// what is left): over it, but where the drawers' own is there (`joined`), and between them; under it, but where that is
/// the screen's own conduit (`ends`).
pub(super) fn parted(ui: &Ui, screen: &Screen, rect: Rect, rack: Rack, taken: usize, joined: bool, ends: bool) {
    let mut works = Works::new(ui.ctx(), screen.weight);
    if !joined { works.divider_across(rect.top(), rect.left(), rect.right()); }
    if !ends { works.divider_across(rect.bottom(), rect.left(), rect.right()); }
    for column in 1..taken {
        let x = (rect.left() + column as f32 * rect.width() / rack.columns as f32).round();
        works.rib(pos2(x, rect.top()), pos2(x, rect.bottom()));
        works.put(Piece::Node, pos2(x, rect.top()));
        if ends { works.put(Piece::FrameCollarV, pos2(x, rect.bottom() - 7.0 * screen.weight + steel::half(screen.weight))); } else { works.put(Piece::Node, pos2(x, rect.bottom())); }
    }
    ui.painter().add(works.done());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two mods on, and the order fills its screen: drawers as high as the library's rows, those off under them as its
    /// cards, all of it ending where the screen does. Twelve, and they are as low as they go, the rest of the list under
    /// the edge, its scroll bar in a channel of its own.
    #[test]
    fn the_rack_fills_its_screen() {
        for (room, window, weight) in [(vec2(907.0, 541.0), 800.0, 0.86), (vec2(640.0, 380.0), 600.0, 0.62), (vec2(1450.0, 800.0), 1080.0, 1.0)] {
            for on in 0..40 {
                for off in 0..14 {
                    let rack = Rack::of(room, window, weight, on, off);
                    let length = rack.length();
                    assert_eq!(rack.lane, length > room.y + 0.5, "{on} on, {off} off in {room:?}: {rack:?}");
                    assert!(rack.pitch >= ROW && rack.bay() >= 48.0, "{rack:?}");
                    assert!(rack.width <= room.x && rack.columns >= 1);
                    assert!(rack.well().is_none_or(|well| well > rack.width / rack.columns as f32 * 0.4), "{rack:?}");
                }
            }
            let few = Rack::of(room, window, weight, 2, 1);
            assert!(few.pitch >= 78.0 && !few.lane && few.length() > room.y - 60.0, "{few:?}");
            assert_eq!(Rack::of(room, window, weight, 2, 0).length(), room.y, "with none off, its last bay is all that is left");
            assert!(Rack::of(room, window, weight, 30, 3).lane);
        }
        assert!(Rack::of(vec2(907.0, 541.0), 800.0, 0.86, 2, 1).pitch >= 100.0);
        // (In a large window the two are higher than that, and not the one that is off as high as both of them.)
        let large = Rack::of(vec2(1476.0, 806.0), 1080.0, 1.0, 2, 1);
        assert!(large.pitch >= 140.0 && large.bay() <= 3.0 * large.pitch && (large.length() - 806.0).abs() < 2.0, "{large:?}");
        assert_eq!(Rack::of(vec2(907.0, 541.0), 800.0, 0.86, 12, 0).pitch, 56.0);
    }
}
