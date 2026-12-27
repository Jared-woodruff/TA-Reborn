//! What a battle did for the player's career: the rank, its lights filling from where the battle began to where it ends,
//! through a promotion on the way; the points it earned; and the medals won in it.

use egui::{Id, Rect, RichText, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::Achievement;
use ta_config::profiles::{Rank, rank};
use ta_ui::badges::{self, Look};
use ta_ui::i18n::{grouped, t, tf, upper};
use ta_ui::profiles::{BattleRecord, progress_text, rank_line};
use ta_ui::screen::{self, Fact};
use ta_ui::steel::{Lamp, Works};
use ta_ui::{metal, widgets as w};

use super::plan::Plan;
use crate::theme::*;

/// The points a battle earned stand in these, from the capitals' head to their foot.
const POINTS: [(f32, egui::Color32); 3] = [(0.0, egui::Color32::from_rgb(255, 253, 232)), (0.52, egui::Color32::from_rgb(222, 218, 178)), (1.0, egui::Color32::from_rgb(142, 146, 112))];

/// What the lights show `filled` of the way (0 to 1): the rank by then, and the points earned by then.
fn by_then(record: &BattleRecord, filled: f32) -> (Rank, u64) {
    let share = |of: u64| (of as f64 * f64::from(filled)).round() as u64;
    (rank(record.xp_before + share(record.xp_now.saturating_sub(record.xp_before))), share(record.battle_xp + record.achievement_xp))
}

/// Whether the battle brought a promotion (or a star).
fn promoted(record: &BattleRecord) -> bool {
    let (first, last) = (rank(record.xp_before), rank(record.xp_now));
    (last.grade, last.stars) > (first.grade, first.stars)
}

/// The rank and the points in the upper bay, `filled` of the way there.
pub(super) fn draw_rank(ui: &mut Ui, plan: &Plan, record: &BattleRecord, filled: f32) {
    let by = |small, large| screen::by(plan.weight, small, large);
    let (now, points) = by_then(record, filled);
    let bay = plan.rank.shrink2(vec2(by(7.0, 12.0), by(5.0, 9.0)));
    let side = bay.height().min(by(72.0, 116.0));
    let plate = Rect::from_center_size(pos2(bay.min.x + side / 2.0, bay.center().y), vec2(side, side));
    badges::paint_insignia(ui.ctx(), ui.painter(), plate, now.grade);
    let from = plate.max.x + by(9.0, 14.0);
    let across = bay.max.x - from;
    let last = rank(record.xp_now);
    let response = ui.interact(bay, Id::new("result_rank"), Sense::hover());
    let told = if record.voided { t("No XP or achievements: cheats were used").to_string() } else { tf("+{xp} XP", &[("xp", &grouped(record.battle_xp + record.achievement_xp))]) };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}, {}, {}", rank_line(&last), told, progress_text(&last))));

    // The rank by name; once a promotion's lights are past it, that it is one.
    let risen = promoted(record) && filled >= 1.0;
    let title = if now.stars > 0 { format!("{} ★{}", t(now.title), now.stars) } else { t(now.title).to_string() };
    let name = if risen { tf("Promoted: {rank}", &[("rank", &title)]) } else { title };
    let name = w::fitted_galley(ui, |size| RichText::new(upper(&name)).font(strong(size)), by(15.0, 20.0), across, 0.6);
    // Under it what the battle earned, in metal; how far it is to the next level in lights, with both in words at the foot.
    let foot = |galley: &egui::Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
    let next = match now.xp_for_next_level {
        Some(whole) => tf("{xp} to go", &[("xp", &grouped(whole.saturating_sub(now.xp_into_level)))]),
        None => progress_text(&now),
    };
    let level = w::galley(ui, RichText::new(tf("Level {level}", &[("level", &now.level)])).font(body(by(11.5, 14.5))));
    let next = w::fitted_galley(ui, |size| RichText::new(&next).font(body(size)), by(11.5, 14.5), (across - level.size().x - 10.0).max(20.0), 0.7);
    let lights = by(8.0, 12.0);
    let words = foot(&level);
    let top = bay.min.y + by(3.0, 5.0);
    let bottom = bay.max.y - by(2.0, 4.0);
    let bar = Rect::from_min_size(pos2(from, bottom - words - by(5.0, 8.0) - lights), vec2(across, lights));
    let name_foot = top + foot(&name);
    screen::lettered(ui, screen::standing_on(&name, from, name_foot), name, if risen { LIVE_BRIGHT } else { TEXT_BRIGHT });
    let between = Rect::from_min_max(pos2(from, name_foot), pos2(bay.max.x, bar.min.y));
    if record.voided {
        let words = w::wrapped_galley(ui, RichText::new(t("No XP or achievements: cheats were used")).font(strong(by(12.0, 15.0))), across);
        let at = pos2(from, between.center().y - words.size().y / 2.0);
        screen::lettered(ui, at, words, RED);
    } else {
        let size = by(23.0, 37.0).min(between.height() * 1.05);
        let words = w::fitted_galley(ui, |size| RichText::new(tf("+{xp} XP", &[("xp", &grouped(points))])).font(display(size)), size, across, 0.6);
        let at = screen::level_with(&words, from, between.center().y);
        metal::graded(ui.painter(), at, words, &POINTS);
    }
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(bar.expand(8.0)).lights(bar, now.progress, Lamp::Green, if filled < 1.0 { 0.5 } else { 0.0 });
    ui.painter().add(works.done());
    let under = pos2(bay.max.x - next.size().x, 0.0);
    screen::lettered(ui, screen::standing_on(&level, from, bottom), level, STEEL);
    screen::lettered(ui, screen::standing_on(&next, under.x, bottom), next, STEEL);
}

/// The medals won, a row each, as many as the lower bay holds and how many more there are; where there are none, where
/// the points came from. `shown`: how far they have come in (0 to 1), one after the other.
pub(super) fn draw_earned(ui: &mut Ui, plan: &Plan, record: &BattleRecord, shown: f32) {
    let by = |small, large| screen::by(plan.weight, small, large);
    let bay = plan.earned.shrink2(vec2(by(7.0, 12.0), by(4.0, 7.0)));
    let medals: Vec<&Achievement> = record.achievements.iter().filter_map(|id| ta_config::achievements::find(id)).collect();
    if medals.is_empty() {
        sources(ui, bay, record);
        return;
    }
    let (rows, row) = medal_rows(bay.height(), by(38.0, 46.0), by(54.0, 74.0), medals.len());
    let top = bay.center().y - rows as f32 * row / 2.0;
    for (k, medal) in medals.iter().take(rows).enumerate() {
        let rect = Rect::from_min_size(pos2(bay.min.x, top + k as f32 * row), vec2(bay.width(), row));
        let strong_by = ((shown * (rows as f32 + 1.0) - k as f32) / 2.0).clamp(0.0, 1.0);
        let mut own = ui.new_child(UiBuilder::new().id_salt(("result's medal", k)).max_rect(rect));
        own.multiply_opacity(strong_by);
        // (More of them than there are rows: the last row says so at its end.)
        let more = (k + 1 == rows && medals.len() > rows).then(|| medals.len() - rows);
        a_medal(&own, plan, rect, medal, k, more, &medals[rows..]);
    }
}

/// How many rows of medals `room` holds, `least` to `most` high each, and how high: no more than there are.
fn medal_rows(room: f32, least: f32, most: f32, medals: usize) -> (usize, f32) {
    let rows = ((room / least).floor() as usize).clamp(1, medals.max(1));
    (rows, (room / rows as f32).min(most))
}

/// A medal's row: the medal, that it is new, and its name; `more` of them at its end, named on hover.
fn a_medal(ui: &Ui, plan: &Plan, rect: Rect, medal: &Achievement, place: usize, more: Option<usize>, rest: &[&Achievement]) {
    let by = |small, large| screen::by(plan.weight, small, large);
    let side = (rect.height() - 2.0).min(by(46.0, 66.0));
    let piece = Rect::from_center_size(pos2(rect.min.x + side / 2.0, rect.center().y), vec2(side, side));
    badges::paint(ui.ctx(), ui.painter(), piece, medal.index(), Look::Earned);
    let from = piece.max.x + by(8.0, 12.0);
    let mut across = rect.max.x - from;
    if let Some(more) = more {
        let words = w::galley(ui, RichText::new(tf("and {n} more", &[("n", &more)])).font(body(by(11.5, 14.5))));
        let at = screen::level_with(&words, rect.max.x - words.size().x, rect.center().y);
        let names = rest.iter().map(|medal| t(medal.name)).collect::<Vec<_>>().join("\n");
        ui.interact(Rect::from_min_size(at, words.size()), Id::new("result_more_medals"), Sense::hover()).on_hover_text(names);
        across -= words.size().x + 10.0;
        screen::lettered(ui, at, words, STEEL);
    }
    let new = w::fitted_letters(ui, |size| RichText::new(t("NEW MEDAL")).font(strong(size)), by(10.5, 13.5), by(1.2, 1.8), across, 0.7);
    let name = w::fitted_galley(ui, |size| RichText::new(upper(t(medal.name))).font(strong(size)), by(14.0, 19.0), across, 0.62);
    let high = |galley: &egui::Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
    let (first, second, gap) = (high(&new), high(&name), by(7.0, 11.0));
    let top = rect.center().y - (first + gap + second) / 2.0;
    let response = ui.interact(rect.with_max_x(from + across), Id::new(("result_medal", place)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {}. {}", t("NEW MEDAL"), t(medal.name), t(medal.description))));
    response.on_hover_text(t(medal.description));
    screen::lettered(ui, screen::standing_on(&new, from, top + first), new, badges::tier_color(medal.tier));
    screen::lettered(ui, screen::standing_on(&name, from, top + first + gap + second), name, TEXT_BRIGHT);
}

/// Where the battle's points came from, on lines of their own, the most first, as many as there is room for (all there
/// are, in every window the page is laid out for).
fn sources(ui: &mut Ui, bay: Rect, record: &BattleRecord) {
    /// They stand no closer than this.
    const CLOSE: f32 = 16.0;
    let mut sources = record.sources();
    sources.sort_by_key(|(_, xp)| std::cmp::Reverse(*xp));
    let room = ((bay.height() / CLOSE).floor() as usize).max(1);
    let line = (bay.height() / sources.len().clamp(1, room) as f32).clamp(CLOSE, screen::FACT);
    let facts: Vec<Fact> = sources.iter().take(room).map(|(label, xp)| Fact::new(label, format!("+{}", grouped(*xp)))).collect();
    let high = line * facts.len() as f32;
    let at = Rect::from_center_size(bay.center(), vec2(bay.width(), high.min(bay.height())));
    let mut own = ui.new_child(UiBuilder::new().id_salt("result's points").max_rect(at).layout(egui::Layout::top_down(egui::Align::Min)));
    own.spacing_mut().item_spacing.y = 0.0;
    screen::facts_on(&mut own, &facts, line);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lights fill from where the battle began to where it ended, the points with them; a promotion is told once they
    /// are there.
    #[test]
    fn the_lights_go_from_before_to_after() {
        let record = BattleRecord { xp_before: 400, xp_now: 5400, battle_xp: 4500, achievement_xp: 500, ..Default::default() };
        let (first, earned) = by_then(&record, 0.0);
        assert_eq!((first, earned), (rank(400), 0));
        let (last, earned) = by_then(&record, 1.0);
        assert_eq!((last, earned), (rank(5400), 5000));
        let half = by_then(&record, 0.5);
        assert_eq!((half.0, half.1), (rank(2900), 2500));
        assert_eq!(promoted(&record), last.grade > first.grade);
        assert!(!promoted(&BattleRecord { xp_before: 10, xp_now: 20, ..Default::default() }));
        // (Cheats took back what it had earned: the lights do not run backwards.)
        assert_eq!(by_then(&BattleRecord { xp_before: 900, xp_now: 700, voided: true, ..Default::default() }, 1.0).0, rank(900));
    }

    /// As many medals as there is room for, one at the least; those there are no higher than they look well.
    #[test]
    fn medals_take_the_room_there_is() {
        assert_eq!(medal_rows(70.0, 38.0, 60.0, 1), (1, 60.0));
        assert_eq!(medal_rows(120.0, 38.0, 60.0, 5).0, 3);
        assert_eq!(medal_rows(120.0, 38.0, 60.0, 2), (2, 60.0));
        assert_eq!(medal_rows(30.0, 38.0, 60.0, 4), (1, 30.0));
    }
}
