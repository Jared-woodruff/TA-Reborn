//! A battle's key moments, one under the other with a lamp each, in the colour of whose it was; and beside them the unit
//! of the player's that destroyed the most.

use std::sync::Arc;

use egui::{Color32, Id, Rect, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{t, td, tf};
use ta_ui::scroll::{self, Behind};
use ta_ui::screen::{self, WASH};
use ta_ui::steel::{Lamp, Works};
use ta_ui::{metal, widgets as w};

use super::plan::Plan;
use super::{Summary, table};
use crate::chronicle::Best;
use crate::game::Game;
use crate::hud::UnitPic;
use crate::stats::clock;
use crate::theme::*;

/// A key moment: when, what, and its colour (whose it was).
#[derive(Clone, Debug)]
pub(super) struct Moment {
    pub tick: u64,
    pub text: String,
    pub colour: Color32,
}

/// How many units one destroyed, in words.
pub(super) fn kills(count: u32) -> String {
    if count == 1 { t("1 kill").to_string() } else { tf("{n} kills", &[("n", &count)]) }
}

/// The page: the best unit at the left, the moments beside it.
pub(super) fn draw(ui: &mut Ui, game: &Game, plan: &Plan, s: &Summary, pic: Option<UnitPic>) {
    best_unit(ui, game, plan.best, plan.weight, s.best, pic);
    told(ui, plan, &s.moments);
}

/// The player's best unit in `room`: its picture as large as that holds, over its name, how many it destroyed and
/// whether it is still there, or beside those in a wide one; or that none of theirs destroyed any.
pub(super) fn best_unit(ui: &Ui, game: &Game, room: Rect, weight: f32, best: Option<Best>, pic: Option<UnitPic>) {
    let by = |small, large| screen::by(weight, small, large);
    let heading = w::fitted_letters(ui, |size| RichText::new(t("BEST UNIT")).font(strong(size)), by(11.5, 15.5), by(1.4, 2.0), room.width(), 0.7);
    // (A line of it, and where the next begins.)
    let line = |k: usize, at: egui::Pos2, galley: Arc<egui::Galley>, colour: Color32| {
        let place = Rect::from_min_size(at, galley.size());
        ui.interact(place, Id::new(("result_best", k)), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, galley.text()));
        screen::lettered(ui, at, galley, colour);
        place.max.y
    };
    let gap = by(4.0, 9.0);
    let top = line(0, room.min, heading, CREAM) + gap;
    let Some(best) = best else {
        let words = w::wrapped_galley(ui, RichText::new(t("None of your units destroyed an enemy")).font(body(by(12.5, 15.0))), room.width());
        line(1, pos2(room.min.x, top), words, STEEL);
        return;
    };
    let ty = game.sim.types.get(best.type_id);
    let name = td(&ty.def.display_name);
    let fate = if best.alive { t("Still standing") } else { t("Destroyed in the battle") };
    let left = room.with_min_y(top);
    let beside = left.width() > left.height() * 1.5;
    // The words: as wide as the room, or as what the picture leaves of it.
    let side = if beside { left.height() } else { 0.0 };
    let across = if beside { left.width() - side - by(10.0, 18.0) } else { left.width() };
    let words = [
        (w::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::upper(name)).font(strong(size)), by(15.0, 21.0), across, 0.62), TEXT_BRIGHT),
        (w::fitted_galley(ui, |size| RichText::new(kills(best.kills)).font(strong(size)), by(14.0, 18.0), across, 0.7), CREAM_BRIGHT),
        (w::fitted_galley(ui, |size| RichText::new(fate).font(body(size)), by(12.0, 14.5), across, 0.8), if best.alive { LIVE } else { STEEL }),
    ];
    let high = words.iter().map(|(galley, _)| galley.size().y).sum::<f32>();
    let side = if beside { side } else { (left.height() - high - gap - 4.0).min(left.width()) }.max(24.0).floor();
    let picture = Rect::from_min_size(left.min, vec2(side, side));
    match pic {
        Some(pic) => pic.paint(ui.painter(), picture, Color32::WHITE),
        None => crate::encyclopaedia::no_picture(ui.painter(), picture, name),
    }
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(picture.expand(8.0)).border(picture.expand(1.0), picture, STEEL_DIM.gamma_multiply(0.6), LINE);
    ui.painter().add(works.done());
    ui.painter().add(metal::shade_inside(picture, 5.0, 0.45));
    let mut at = if beside { pos2(picture.max.x + by(10.0, 18.0), picture.center().y - high / 2.0) } else { pos2(left.min.x, picture.max.y + gap) };
    for (k, (galley, colour)) in words.into_iter().enumerate() {
        at.y = line(k + 1, at, galley, colour);
    }
}

/// The moments, on lines of their own, scrolled where there are more of them than there is room for.
fn told(ui: &mut Ui, plan: &Plan, moments: &[Moment]) {
    let by = |small, large| screen::by(plan.weight, small, large);
    let bay = plan.moments;
    let row = (bay.height() / moments.len().max(1) as f32).clamp(by(25.0, 30.0), by(36.0, 50.0)).floor();
    let size = by(13.5, 16.5);
    let times: Vec<_> = moments.iter().map(|m| w::galley(ui, RichText::new(clock(m.tick)).font(strong(size)))).collect();
    let widest = times.iter().map(|time| time.size().x).fold(0.0, f32::max);
    let mut own = ui.new_child(UiBuilder::new().id_salt("result's moments").max_rect(bay).layout(egui::Layout::top_down(egui::Align::Min)));
    let area = ScrollArea::vertical().id_salt("result's moments").max_height(bay.height()).auto_shrink([false, false]);
    scroll::show(&mut own, area, Behind::Sheet, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, (m, time)) in moments.iter().zip(times).enumerate() {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::hover());
            let last = k + 1 == moments.len();
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, WASH.gamma_multiply(0.13));
            }
            if !last {
                ui.painter().hline(rect.x_range(), rect.max.y, Stroke::new(1.0, table::HAIR));
            }
            let lamp = Rect::from_center_size(pos2(rect.min.x + by(12.0, 24.0), rect.center().y), vec2(by(5.0, 7.0), by(14.0, 20.0)));
            let mut works = Works::new(ui.ctx(), 1.0);
            works.of(lamp.expand(8.0)).one_lamp(lamp, 1.0, Lamp::Own(m.colour));
            ui.painter().add(works.done());
            let from = lamp.max.x + by(9.0, 16.0);
            screen::lettered(ui, screen::level_with(&time, from + widest - time.size().x, rect.center().y), time, CREAM);
            let from = from + widest + by(10.0, 18.0);
            // (The last of them is how it ended.)
            let words = w::fitted_galley(ui, |size| RichText::new(&m.text).font(if last { strong(size) } else { body(size) }), size, rect.max.x - from - by(6.0, 12.0), 0.8);
            let cut = words.elided;
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{} {}", clock(m.tick), m.text)));
            if cut {
                response.on_hover_text(&m.text);
            }
            screen::lettered(ui, screen::level_with(&words, from, rect.center().y), words, if last { m.colour } else { TEXT });
        }
    });
}
