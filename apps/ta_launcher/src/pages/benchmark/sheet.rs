//! What a tab of the Benchmark page tells stands on one glass: its sections from the top down, some of them side by
//! side, parted by conduits as heavy as the plate's. (No card beside a card, and no frame inside a frame.)

use egui::emath::GuiRounding as _;
use egui::layers::ShapeIdx;
use egui::{Align, Layout, Rect, Sense, Shape, Ui, UiBuilder, pos2, vec2};
use ta_ui::steel::{self, Works};

use crate::library::screen::{self, by};
use crate::theme::*;

pub(super) struct Sheet {
    /// Where its glass goes, behind what it holds: once it is known how tall that is.
    behind: ShapeIdx,
    weight: f32,
    /// The line its conduits run along, its foot under the last section so far.
    path: Rect,
    /// The conduits between its sections: those across it, and those between two side by side.
    across: Vec<f32>,
    down: Vec<(f32, f32, f32)>,
}

impl Sheet {
    pub fn on(ui: &Ui) -> Sheet {
        let weight = screen::weight(ui.ctx());
        // (Its fittings stand out over it, and into the page's margin.)
        let at = ui.cursor().min + vec2(0.0, steel::reach(weight).ceil());
        let path = Rect::from_min_size(at, vec2(ui.available_width(), 0.0)).round_ui();
        Sheet { behind: ui.painter().add(Shape::Noop), weight, path, across: Vec::new(), down: Vec::new() }
    }

    /// How far what a section holds stands in from the conduits round it: at its sides, and over and under it.
    fn inset(&self) -> egui::Vec2 {
        vec2(steel::half(self.weight) + by(self.weight, 9.0, 16.0), steel::half(self.weight) + by(self.weight, 8.0, 13.0)).round()
    }

    /// Whether sections with these shares of the width stand side by side, each with `least` at least for itself.
    pub fn beside(&self, shares: &[f32], least: f32) -> bool {
        let narrowest = shares.iter().copied().fold(f32::INFINITY, f32::min) / shares.iter().sum::<f32>() * self.path.width() - 2.0 * self.inset().x;
        shares.len() > 1 && narrowest >= least
    }

    /// Its next section; or some side by side, each with its share of the width, where every one of them has `least` for
    /// itself: else they stand one under another. (`add` is told which of them it is.)
    pub fn row(&mut self, ui: &mut Ui, shares: &[f32], least: f32, mut add: impl FnMut(&mut Ui, usize)) {
        if shares.len() > 1 && !self.beside(shares, least) {
            for k in 0..shares.len() {
                self.section(ui, &[1.0], &mut |ui, _| add(ui, k));
            }
        } else {
            self.section(ui, shares, &mut add);
        }
    }

    /// Sections side by side, whatever room that leaves them.
    fn section(&mut self, ui: &mut Ui, shares: &[f32], add: &mut dyn FnMut(&mut Ui, usize)) {
        let (inset, all) = (self.inset(), shares.iter().sum::<f32>());
        let top = self.path.max.y;
        if top > self.path.min.y {
            self.across.push(top);
        }
        let (mut left, mut foot, mut parted) = (self.path.min.x, top, Vec::new());
        for (k, share) in shares.iter().enumerate() {
            let right = if k + 1 == shares.len() { self.path.max.x } else { (left + self.path.width() * share / all).round_ui() };
            let room = Rect::from_min_max(pos2(left + inset.x, top + inset.y), pos2((right - inset.x).max(left + inset.x + 1.0), f32::INFINITY));
            let mut own = ui.new_child(UiBuilder::new().id_salt(("a section", self.across.len(), k)).max_rect(room).layout(Layout::top_down(Align::Min)));
            add(&mut own, k);
            let held = own.min_rect();
            foot = foot.max(held.max.y + inset.y);
            // (What is wider than its room is the page's to know of.)
            ui.expand_to_include_rect(held);
            if k > 0 {
                parted.push(left);
            }
            left = right;
        }
        self.path.max.y = foot.round_ui();
        self.down.extend(parted.into_iter().map(|x| (x, top, self.path.max.y)));
    }

    /// A section from conduit to conduit, `high` between them: what stands in it (it is told where) runs up to the steel.
    pub fn flush(&mut self, ui: &mut Ui, high: f32, add: impl FnOnce(&mut Ui, Rect)) {
        let (top, half) = (self.path.max.y, steel::half(self.weight));
        if top > self.path.min.y {
            self.across.push(top);
        }
        let room = Rect::from_min_size(pos2(self.path.min.x, (top + half).round_ui()), vec2(self.path.width(), high));
        let mut own = ui.new_child(UiBuilder::new().id_salt(("a section", self.across.len(), "flush")).max_rect(room));
        add(&mut own, room);
        ui.expand_to_include_rect(room);
        self.path.max.y = (room.max.y + half).round_ui();
    }

    /// All of it is there: its glass goes behind it, its steel over it.
    pub fn done(self, ui: &mut Ui) {
        let frame = self.path.expand(steel::reach(self.weight));
        let mut glass = Works::new(ui.ctx(), self.weight);
        glass.of(frame).glass(self.path, PANEL);
        ui.painter().set(self.behind, glass.done());
        let mut works = Works::new(ui.ctx(), self.weight);
        works.of(frame);
        for (x, top, foot) in self.down {
            works.divider(x, top, foot);
        }
        for y in self.across {
            works.divider_across(y, self.path.min.x, self.path.max.x);
        }
        works.frame(frame);
        ui.painter().add(works.done());
        ta_ui::seasonal::frame_on(ui.painter(), self.path, self.weight, Default::default());
        let out = steel::reach(self.weight).ceil();
        ui.allocate_rect(self.path.expand2(vec2(0.0, out)), Sense::hover());
    }
}
