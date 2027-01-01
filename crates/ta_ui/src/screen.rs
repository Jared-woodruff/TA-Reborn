//! The great screens a page is built of, as TA's own war room was: green glass in a frame of steel conduits bolted at
//! its corners, joined to the next by more of them, and the green light on what is pointed at. How heavy the steel is
//! (`weight`) is its page's to say, by the window's size: .62 in the smallest, 1 in a large one.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Galley, Id, Layout, Pos2, Rect, Response, RichText, Sense, Shape, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::i18n::{n, tf};
use crate::steel::{self, Lamp, Piece, Works};
use crate::theme::*;
use crate::{metal, motion, widgets};

/// The green that lies on what is pointed at or chosen, where it is the most.
pub const WASH: Color32 = Color32::from_rgb(52, 128, 34);

/// `a` to `b` as the steel's `weight` goes from a small window's to a large one's.
pub fn by(weight: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * ((weight - 0.62) / 0.38).clamp(0.0, 1.0)
}

/// How far a control placed by hand is lit, pointed at or with the keys on it (0 to 1).
pub fn heat(ui: &Ui, response: &Response) -> f32 {
    let on = ui.is_enabled() && (response.hovered() || response.has_focus());
    ui.ctx().animate_bool_with_time(response.id.with("hot"), on, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 })
}

/// The green on what is pointed at or chosen, from its left on, `on` of the way there (0 to 1).
pub fn wash(rect: Rect, on: f32) -> Shape {
    let middle = rect.min.x + rect.width() * 0.7;
    Shape::Vec(vec![
        metal::hgrad(rect.with_max_x(middle), WASH.gamma_multiply(0.5 * on), WASH.gamma_multiply(0.14 * on)),
        metal::hgrad(rect.with_min_x(middle), WASH.gamma_multiply(0.14 * on), Color32::TRANSPARENT),
    ])
}

/// `galley` with its capitals' foot at `foot`, its left at `left`.
pub fn standing_on(galley: &Galley, left: f32, foot: f32) -> Pos2 {
    pos2(left, foot - metal::cap_band(galley).1).round_ui()
}

/// `galley` with its capitals' middle at `middle`, its left at `left`.
pub fn level_with(galley: &Galley, left: f32, middle: f32) -> Pos2 {
    let (top, foot) = metal::cap_band(galley);
    pos2(left, middle - (top + foot) / 2.0).round_ui()
}

/// How far under the top of `above` the top of `below` has to be for their letters not to touch: what hangs from the one
/// (the comma of a Ț, a y's tail) and what stands on the other (an Á's accent) reach into each other's line.
pub fn clear_of(above: &Galley, below: &Galley) -> f32 {
    above.mesh_bounds.max.y + 1.0 - below.mesh_bounds.min.y
}

/// `galley` at `at` in `colour`, a dark edge under and to the right of each letter, as on every plate.
pub fn lettered(ui: &Ui, at: Pos2, galley: Arc<Galley>, colour: Color32) {
    ui.painter().galley_with_override_text_color(at + vec2(1.0, 1.0), galley.clone(), Color32::from_black_alpha(210));
    ui.painter().galley_with_override_text_color(at, galley, colour);
}

/// `add` at `rect`, under a name of its own: whatever comes and goes before it, it is the same control, and keeps the
/// keys.
pub fn placed<R>(ui: &mut Ui, id: Id, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut own = ui.new_child(UiBuilder::new().id(id).max_rect(rect).layout(Layout::top_down(Align::Min)));
    own.spacing_mut().item_spacing = Vec2::ZERO;
    add(&mut own)
}

/// A great screen: green glass in a frame of steel conduits, bolted at its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// The line its conduits' middles run along; what it holds goes up to it, and under them.
    pub path: Rect,
    /// How heavy its steel is.
    pub weight: f32,
}

impl Screen {
    /// The screen that takes `room`: its conduits along the sides and the foot of it (their fittings stand out into
    /// the page's margin), and under its top edge as far as clears what stands over them.
    pub fn within(weight: f32, room: Rect) -> Self {
        let top = (room.min.y + Self::over(weight)).min(room.max.y - 1.0);
        Self { path: Rect::from_min_max(pos2(room.min.x, top), room.max).round_ui(), weight }
    }

    /// What its room holds over its upper conduit: the conduit's fittings, and a little air.
    pub fn over(weight: f32) -> f32 {
        (steel::reach(weight) + by(weight, 4.0, 10.0)).round()
    }

    /// What is seen of what it holds: inside its conduits.
    pub fn view(&self) -> Rect {
        self.path.shrink(steel::half(self.weight))
    }

    /// How far words stand in from the edge of a bay.
    pub fn inset(&self) -> f32 {
        by(self.weight, 10.0, 16.0).round()
    }

    /// Its glass, before what it holds.
    pub fn glass(&self, ui: &Ui) { self.glass_of(ui, PANEL); }

    /// [`Screen::glass`], in `colour` (a warm one, for words).
    pub fn glass_of(&self, ui: &Ui, colour: Color32) {
        let mut works = Works::new(ui.ctx(), self.weight);
        works.of(self.path.expand(steel::reach(self.weight))).pane(self.path, colour);
        ui.painter().add(works.done());
    }

    /// What it holds from conduit to conduit (`add`, in a ui as wide as that), scrolled where it is longer than there is
    /// room for: on its glass, before its [`steel`](Self::steel). `rows`: the keys go from one to the next of them; else
    /// down through what there is to read. `offset`: how far down, for captures.
    pub fn holds(&self, ui: &mut Ui, id: Id, rows: bool, offset: Option<f32>, add: impl FnOnce(&mut Ui)) {
        self.glass(ui);
        let view = self.view();
        let height = view.height().max(1.0);
        let mut area = egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
        if let Some(offset) = offset {
            area = area.vertical_scroll_offset(offset);
        }
        let place = Rect::from_x_y_ranges(self.path.x_range(), view.y_range());
        let mut own = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)));
        let (behind, outer) = (crate::scroll::Behind::Sheet, steel::half(self.weight));
        let held = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        };
        if rows { crate::scroll::show_list(&mut own, area, behind, outer, held); } else { crate::scroll::show_framed(&mut own, area, behind, outer, held); }
    }

    /// Its frame, over what it holds; and `more` before it, whose ends go under it (its dividers).
    pub fn steel(&self, ui: &Ui, more: impl FnOnce(&mut Works)) {
        self.steel_under(ui, Rect::NOTHING, more);
    }

    /// [`Self::steel`], of a screen with `words` over it: in season nothing lies on it where they are.
    pub fn steel_under(&self, ui: &Ui, words: Rect, more: impl FnOnce(&mut Works)) {
        self.bolted(ui, more);
        crate::seasonal::frame_on(ui.painter(), self.path, self.weight, crate::seasonal::Room { words, below: 0.0 });
    }

    /// [`Self::steel`], of a screen that has words right over it: nothing lies on it in season.
    pub fn bolted(&self, ui: &Ui, more: impl FnOnce(&mut Works)) {
        let mut works = Works::new(ui.ctx(), self.weight);
        let frame = self.path.expand(steel::reach(self.weight));
        works.of(frame);
        more(&mut works);
        works.frame(frame);
        ui.painter().add(works.done());
    }
}

/// How far apart two screens stand side by side, conduit to conduit: the fittings of both, and a little between them.
pub fn apart(weight: f32) -> f32 {
    (2.0 * steel::reach(weight) + by(weight, 4.0, 11.0)).round()
}

/// Between two controls joined side by side ([`joined`]).
pub fn between(weight: f32) -> f32 {
    by(weight, 8.0, 14.0).round()
}

/// The conduits that join two things side by side at `heights`: from the line `from` the one's conduit runs along to
/// `to`, the other's; and on from the far side of that (`end`'s first) as far as `end`'s second, where it stands there.
/// (Drawn first: what they join lies over their ends.) Each goes into a sleeve where it meets them.
pub fn link(works: &mut Works, heights: &[f32], (from, to): (f32, f32), end: Option<(f32, f32)>) {
    let sleeve = 8.0 * works.weight();
    for &y in heights {
        works.conduit(pos2(from, y), pos2(to, y));
        for x in [from + sleeve, to - sleeve] {
            works.put(Piece::SleeveH, pos2(x, y));
        }
        if let Some((side, on)) = end {
            works.conduit(pos2(side - 2.0, y), pos2(on, y));
            works.put(Piece::SleeveH, pos2(side + 4.0, y));
        }
    }
}

/// The conduits that join two things one under the other at `places` across, from the line `from` to the line `to`.
pub fn link_down(works: &mut Works, places: &[f32], (from, to): (f32, f32)) {
    let sleeve = 8.0 * works.weight();
    for &x in places {
        works.conduit(pos2(x, from), pos2(x, to));
        for y in [from + sleeve, to - sleeve] {
            works.put(Piece::SleeveV, pos2(x, y));
        }
    }
}

/// Controls side by side across `rect`, each joined to the next by a short conduit: where they stand, the first as
/// wide as the others (`rest`, across) leave it.
pub fn joined(ui: &Ui, weight: f32, rect: Rect, rest: &[f32]) -> Vec<Rect> {
    let gap = between(weight);
    let first = rect.width() - rest.iter().map(|across| across + gap).sum::<f32>();
    let mut at = rect.min.x;
    let places: Vec<Rect> = std::iter::once(first.max(1.0))
        .chain(rest.iter().copied())
        .map(|across| {
            let place = Rect::from_min_size(pos2(at, rect.min.y), vec2(across, rect.height()));
            at += across + gap;
            place
        })
        .collect();
    let mut works = Works::new(ui.ctx(), weight);
    for pair in places.windows(2) {
        let y = rect.center().y;
        works.conduit(pos2(pair[0].max.x - 2.0, y), pos2(pair[1].min.x + 2.0, y));
        works.put(Piece::SleeveH, pos2((pair[0].max.x + pair[1].min.x) / 2.0, y));
    }
    ui.painter().add(works.done());
    places
}

/// How wide each of some controls side by side is to be, `room` across them all (without what is between them): alike
/// where that is enough for every one of them, else each as wide as it `needs`, and what is over, or short, shared out.
pub fn shared(room: f32, needs: &[f32]) -> Vec<f32> {
    let count = needs.len().max(1) as f32;
    let (alike, all) = (room / count, needs.iter().sum::<f32>());
    needs.iter().map(|need| if needs.iter().all(|need| *need <= alike) { alike } else if all <= room { need + (room - all) / count } else { need * room / all }.floor()).collect()
}

/// How tall a line of [`facts`] is.
pub const FACT: f32 = 19.0;

/// A fact of a chosen one: a small caption (translated here) at the left, its value at the right; what is measured has
/// a scale of lights before its value, lit from the one share of it to the other (0 to 1): more or less than elsewhere
/// at a glance.
pub struct Fact<'a> {
    pub caption: &'a str,
    pub value: String,
    pub scale: Option<(f32, f32)>,
    /// It is the one of them that counts now: its caption is as bright as its value.
    pub lit: bool,
}

impl<'a> Fact<'a> {
    pub fn new(caption: &'a str, value: impl Into<String>) -> Self { Self { caption, value: value.into(), scale: None, lit: false } }
    pub fn scale(mut self, from: f32, to: f32) -> Self { self.scale = Some((from, to)); self }
    pub fn lit(mut self, lit: bool) -> Self { self.lit = lit; self }
}

/// The ends of the scales a world is measured on: about the most of any of TA's maps (nine in ten have winds up to 50,
/// tides up to 30 and a gravity of 80 to 125).
const WINDIEST: f64 = 60.0;
const STRONGEST_TIDES: f64 = 45.0;
const HEAVIEST: f64 = 200.0;

/// What a world is like to build and to fight on, each on its scale: its winds from the least to the most, its tides and
/// its gravity, in whole numbers.
pub fn climate(winds: (f64, f64), tides: f64, gravity: f64) -> [Fact<'static>; 3] {
    let whole = |value: f64| format!("{value:.0}");
    let (low, high) = (whole(winds.0), whole(winds.1));
    let winds_told = if low == high { low } else { tf("{low} to {high}", &[("low", &low), ("high", &high)]) };
    let share = |value: f64, most: f64| (value / most) as f32;
    [
        Fact::new(n("WIND"), winds_told).scale(share(winds.0, WINDIEST), share(winds.1, WINDIEST)),
        Fact::new(n("TIDES"), whole(tides)).scale(0.0, share(tides, STRONGEST_TIDES)),
        Fact::new(n("GRAVITY"), whole(gravity)).scale(0.0, share(gravity, HEAVIEST)),
    ]
}

/// Facts one under the other, on lines of their own; the lights of those that are measured stand in one column.
pub fn facts(ui: &mut Ui, facts: &[Fact<'_>]) { facts_on(ui, facts, FACT); }

/// [`facts`] on lines so `high`: closer than [`FACT`], where there is little room for them.
pub fn facts_on(ui: &mut Ui, facts: &[Fact<'_>], high: f32) {
    const LIGHTS: Vec2 = vec2(86.0, 8.0);
    let width = ui.available_width();
    let words: Vec<_> = facts.iter().map(|fact| {
        let caption = widgets::fitted_galley(ui, |size| RichText::new(crate::i18n::t(fact.caption)).font(label(size)), 12.2, (width * 0.5).max(1.0), 0.75);
        let value = widgets::fitted_galley(ui, |size| RichText::new(&fact.value).font(value(size)), 14.6, (width - caption.size().x - 12.0).max(1.0), 0.75);
        (caption, value)
    }).collect();
    let measured = |at: usize| facts[at].scale.is_some();
    let widest = |of: &dyn Fn(usize) -> f32| (0..facts.len()).filter(|&at| measured(at)).map(of).fold(0.0, f32::max);
    // (Before the longest of their values, and none where a caption would be in their way.)
    let lights = width - widest(&|at| words[at].1.size().x) - 14.0 - LIGHTS.x;
    let shown = lights >= widest(&|at| words[at].0.size().x) + 14.0;
    for (fact, (caption, value)) in facts.iter().zip(words) {
        let (rect, response) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
        let middle = rect.center().y;
        ui.painter().galley_with_override_text_color(level_with(&caption, rect.left(), middle), caption, if fact.lit { CREAM_BRIGHT } else { CREAM_DIM });
        if let Some((from, to)) = fact.scale.filter(|_| shown) {
            let mut works = Works::new(ui.ctx(), 1.0);
            // (However little of it there is: a light to be seen. Of nothing, none.)
            let some = to > 0.0;
            works.lights_by(Rect::from_min_size(pos2(rect.left() + lights, middle - LIGHTS.y / 2.0), LIGHTS), |k, count| {
                let (a, b) = (from.clamp(0.0, 1.0) * count as f32, to.clamp(0.0, 1.0) * count as f32);
                let on = (b.max(a.min(count as f32 - 1.0) + 0.6) - k as f32).clamp(0.0, 1.0).min((k as f32 + 1.0 - a.min(count as f32 - 1.0)).clamp(0.0, 1.0));
                (Lamp::Green, if some { on } else { 0.0 }, 0.0)
            });
            ui.painter().add(works.done());
        }
        let at = level_with(&value, rect.right() - value.size().x, middle);
        ui.painter().galley_with_override_text_color(at, value, TEXT_BRIGHT);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}: {}", crate::i18n::t(fact.caption), fact.value)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Controls side by side are alike where each has room for its words in that; else as wide as they need, and never
    /// wider together than there is room.
    #[test]
    fn controls_share_a_row_by_their_words() {
        assert_eq!(shared(200.0, &[60.0, 100.0]), [100.0, 100.0]);
        assert_eq!(shared(200.0, &[50.0, 130.0]), [60.0, 140.0]);
        assert_eq!(shared(200.0, &[100.0, 300.0]), [50.0, 150.0]);
        assert!(shared(290.0, &[55.0, 56.0, 90.0, 59.0, 57.0]).iter().sum::<f32>() <= 290.0);
        assert!(shared(100.0, &[]).is_empty());
    }
}
