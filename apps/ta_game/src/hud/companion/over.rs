//! The companion screen once the battle is decided: in place of the plates, its result (VICTORY,
//! DEFEAT, a mission's) with what decided it, the battle's time and the player's figures; under
//! that the battle's statistics, as its statistics page has them: every player's totals and the
//! graphs over the whole battle.

use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use ta_ui::i18n::{n, t, tf};

use crate::game::{Game, Outcome};
use crate::stats::Series;
use crate::theme::*;

/// The result's plate: its banner, the player's figures, the battle's statistics (`series`: the
/// graph's, a click on the switch changes it); scrolling where the plate is too short for it all.
pub(super) fn result(ui: &mut egui::Ui, game: &Game, series: &mut Series) {
    let Some(outcome) = game.outcome else { return };
    // (The battle as it stood when it was decided, as the result screen has it: the battle goes
    // on behind its result. Everyone's, now that the battle is decided.)
    let (tick, players, finals) = game.debrief.decided().map_or((game.sim.tick, game.sim.players.as_slice(), None), |d| (d.tick, d.players, Some(d.finals)));
    egui::ScrollArea::vertical().id_salt("companion_result").auto_shrink([false, false]).show(ui, |ui| {
        banner(ui, game, outcome, tick);
        ui.add_space(8.0);
        figures(ui, game, players);
        ui.add_space(10.0);
        crate::hud::deck::section(ui, "STATISTICS");
        crate::stats::table(ui, game, players, 28.0);
        ui.add_space(10.0);
        crate::stats::series_picker(ui, series);
        ui.add_space(6.0);
        let height = (ui.available_height() - 30.0).clamp(120.0, 420.0);
        crate::stats::chart(ui, game, players, finals, *series, height);
    });
}

/// The result's title and its colour (a mission's own; an endless siege always overrun).
fn title(game: &Game, outcome: Outcome) -> (&'static str, Color32) {
    let endless = game.scenario.as_ref().is_some_and(|s| s.kind == crate::scenario::Kind::Endless);
    match (outcome, game.setup.mission.is_some()) {
        _ if endless => (n("OVERRUN"), pal().bad),
        (Outcome::Victory, false) => (n("VICTORY"), pal().accent),
        (Outcome::Defeat, false) => (n("DEFEAT"), pal().bad),
        (Outcome::Victory, true) => (n("MISSION ACCOMPLISHED"), pal().accent),
        (Outcome::Defeat, true) => (n("MISSION FAILED"), pal().bad),
    }
}

/// The title in its colour, glowing, on a band across the plate; under it where and how long
/// (to `tick`, when it was decided).
fn banner(ui: &mut egui::Ui, game: &Game, outcome: Outcome, tick: u64) {
    let (word, colour) = title(game, outcome);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 84.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, colour.gamma_multiply(0.12));
    p.rect_stroke(rect, 3.0, Stroke::new(1.0, colour.gamma_multiply(0.5)), StrokeKind::Inside);
    let size = if game.setup.mission.is_some() { 28.0 } else { 36.0 };
    let galley = ta_ui::widgets::fitted_galley(ui, |s| RichText::new(t(word)).font(display(s)).color(colour).extra_letter_spacing(ta_ui::i18n::tracking(2.0)), size, width - 24.0, 0.6);
    let at = pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 8.0);
    ta_ui::metal::embossed(ui.painter(), at, galley, colour);
    let time = crate::stats::clock(tick);
    let place = super::battle_title(game);
    let line = tf("{title} · BATTLE TIME {clock}", &[("title", &ta_ui::i18n::upper(&place)), ("clock", &time)]);
    let words = super::one_line(ui.painter(), line, strong(12.5), pal().text, width - 24.0);
    ui.painter().galley(pos2(rect.center().x - words.size().x / 2.0, rect.bottom() - 12.0 - words.size().y / 2.0), words, pal().text);
    if game.cheated() {
        ui.painter().text(pos2(rect.right() - 10.0, rect.top() + 8.0), egui::Align2::RIGHT_TOP, t("CHEATS USED"), strong(10.0), pal().bad);
    }
}

/// The player's figures among every player's (`players`), a card each across the plate (two rows
/// where narrow); the best of every player's in brass.
fn figures(ui: &mut egui::Ui, game: &Game, players: &[ta_sim::Player]) {
    let me = game.local_player;
    let Some(own) = players.get(me as usize) else { return };
    let figure = |p: &ta_sim::Player| -> [f64; 5] {
        let s = &p.stats;
        [s.built as f64, s.lost as f64, s.kills as f64, s.metal_produced.to_f32() as f64, s.energy_produced.to_f32() as f64]
    };
    let all: Vec<[f64; 5]> = players.iter().map(figure).collect();
    let mine = figure(own);
    // (The best: the most, but losing the fewest; shared, no one's.)
    let lead = |k: usize| {
        let values: Vec<f64> = all.iter().map(|f| f[k]).collect();
        let pick = if k == 1 { values.iter().copied().fold(f64::MAX, f64::min) } else { values.iter().copied().fold(f64::MIN, f64::max) };
        players.len() > 1 && mine[k] == pick && values.iter().filter(|&&v| v == pick).count() == 1 && (k == 1 || pick > 0.0)
    };
    let cards = [
        (n("BUILT"), format!("{:.0}", mine[0]), lead(0)),
        (n("LOST"), format!("{:.0}", mine[1]), lead(1)),
        (n("KILLS"), format!("{:.0}", mine[2]), lead(2)),
        (n("METAL MADE"), crate::stats::big(ta_sim::Fx::from_f32(mine[3] as f32)), lead(3)),
        (n("ENERGY MADE"), crate::stats::big(ta_sim::Fx::from_f32(mine[4] as f32)), lead(4)),
    ];
    let gap = 6.0;
    let width = ui.available_width();
    let across = if width >= 420.0 { cards.len() } else { 3 };
    let each = ((width - gap * (across as f32 - 1.0)) / across as f32).floor();
    for row in cards.chunks(across) {
        let (band, _) = ui.allocate_exact_size(vec2(width, 46.0), Sense::hover());
        for (k, (caption, value, best)) in row.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(band.left() + k as f32 * (each + gap), band.top()), vec2(each, band.height()));
            let p = ui.painter();
            p.rect(rect, CornerRadius::same(3), pal().inset, Stroke::new(1.0, pal().line), StrokeKind::Inside);
            let words = super::one_line(p, t(caption).to_string(), strong(9.5), pal().steel, each - 12.0);
            p.galley(rect.min + vec2(6.0, 4.0), words, pal().steel);
            let colour = if *best { pal().accent_bright } else { pal().text_bright };
            let galley = p.layout_no_wrap(value.clone(), display(20.0), colour);
            ta_ui::metal::embossed(ui.painter(), pos2(rect.left() + 6.0, rect.bottom() - 3.0 - galley.size().y), galley, colour);
        }
        ui.add_space(gap);
    }
}

#[cfg(test)]
mod tests {
    /// (The titles are the result screen's: no new words to translate.)
    #[test]
    fn the_titles_are_the_result_screens() {
        for word in ["VICTORY", "DEFEAT", "MISSION ACCOMPLISHED", "MISSION FAILED", "OVERRUN"] {
            assert!(include_str!("../../result.rs").contains(&format!("n(\"{word}\")")), "{word}");
        }
    }
}
