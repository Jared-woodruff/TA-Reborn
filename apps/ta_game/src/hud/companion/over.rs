//! The companion screen once the battle is decided: in place of the plates, its result: the word, where it was and how
//! long it took; under them every player's figures, and the graphs over the whole battle.

use egui::{Color32, RichText, Sense, pos2, vec2};
use ta_ui::i18n::t;
use ta_ui::{metal, screen, widgets as w};

use crate::game::{Game, Outcome};
use crate::stats::{OnGlass, Series};
use crate::theme::*;

/// The word in metal, from its capitals' head to their foot: a victory's, and a defeat's, burnt.
const WON: [(f32, Color32); 3] = [(0.0, Color32::from_rgb(255, 253, 232)), (0.52, Color32::from_rgb(222, 218, 178)), (1.0, Color32::from_rgb(142, 146, 112))];
const LOST: [(f32, Color32); 3] = [(0.0, Color32::from_rgb(214, 196, 180)), (0.52, Color32::from_rgb(150, 124, 110)), (1.0, Color32::from_rgb(112, 58, 42))];

/// The result: its word, everyone's figures and the graph (`series`: which, a click on the switch changes it), on the
/// plate's own glass; scrolling where that is too low for it all.
pub(super) fn result(ui: &mut egui::Ui, game: &Game, series: &mut Series) {
    /// The graph is no lower than this, and no higher.
    const GRAPH: (f32, f32) = (150.0, 460.0);
    let Some(outcome) = game.outcome else { return };
    // (The battle as it stood when it was decided, as the result's own page has it: it goes on behind that. Everyone's,
    // now that it is decided. Before that page has been drawn, as it stands.)
    let now;
    let (tick, players, finals, marks) = match game.debrief.decided() {
        Some(d) => (d.tick, d.players, d.finals, d.marks),
        None => {
            now = crate::stats::finals(game);
            (game.sim.tick, game.sim.players.as_slice(), now.as_slice(), Vec::new())
        }
    };
    egui::ScrollArea::vertical().id_salt("companion_result").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        heading(ui, game, outcome, tick);
        ui.add_space(12.0);
        crate::stats::table(ui, game, players, 28.0);
        ui.add_space(14.0);
        crate::stats::series_picker(ui, series);
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height().clamp(GRAPH.0, GRAPH.1)), Sense::hover());
        OnGlass { players, finals, series: *series, marks: &marks, key: false }.draw(ui, game, rect);
    });
}

/// The word in metal, and under it where the battle was and how long it took; that cheats were used at their end.
fn heading(ui: &mut egui::Ui, game: &Game, outcome: Outcome, tick: u64) {
    let (word, won) = crate::result::word(game, outcome);
    let width = ui.available_width();
    let cheats = game.cheated().then(|| w::galley(ui, RichText::new(t("CHEATS USED")).font(strong(12.0))));
    let word = w::fitted_letters(ui, |size| RichText::new(t(word)).font(display(size)), 50.0, 2.0, width, 0.4);
    let (top, foot) = metal::cap_band(&word);
    let line = w::fitted_galley(ui, |size| RichText::new(crate::result::place(game, tick)).font(body(size)), 14.0, width - cheats.as_ref().map_or(0.0, |c| c.size().x + 14.0), 0.8);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 4.0 + foot - top + 12.0 + line.size().y), Sense::hover());
    let spoken = |at: egui::Rect, what: String| ui.interact(at, ui.id().with(&what), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &what));
    spoken(rect, format!("{}. {}", word.text(), line.text()));
    metal::graded(ui.painter(), rect.min + vec2(0.0, 4.0 - top), word, if won { &WON } else { &LOST });
    let at = pos2(rect.min.x, rect.max.y - line.size().y);
    let level = at.y + line.size().y / 2.0;
    screen::lettered(ui, at, line, TEXT);
    if let Some(cheats) = cheats {
        let at = screen::level_with(&cheats, rect.max.x - cheats.size().x, level);
        screen::lettered(ui, at, cheats, RED);
    }
}
