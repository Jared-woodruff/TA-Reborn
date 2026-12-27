//! Everyone's figures once a battle is decided: a row for each player, the victorious first, with what became of them;
//! in a battle of teams each team's together under those; and under them what there is to say of it.

use std::sync::Arc;

use egui::{Color32, Id, Rect, RichText, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_sim::Player;
use ta_ui::i18n::{grouped, n, t, td, tf, tracking};
use ta_ui::screen::{self, WASH};
use ta_ui::widgets as w;
use ta_ui::{faction, metal};

use super::Summary;
use super::plan::{FIGURES, Plan};
use crate::game::{Game, Outcome};
use crate::palette::{bar_on_glass, team_color};
use crate::stats::{big, clock};
use crate::theme::*;

/// What stands over the figures.
const HEADINGS: [&str; FIGURES] = [n("BUILT"), n("LOST"), n("KILLS"), n("METAL"), n("ENERGY")];
/// Of this one of them the least is the best.
const LOST: usize = 1;
/// The hairline between one row and the next.
pub(super) const HAIR: Color32 = Color32::from_rgba_unmultiplied_const(120, 150, 90, 43);

/// What became of a player by the time the battle was decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    Won,
    /// The battle goes on, and they in it.
    Fighting,
    /// Destroyed (when, if that is known), or theirs is the side that lost with them still standing.
    Lost { destroyed: bool, at: Option<u64> },
}

/// What became of a player on `team`, `defeated` or not, `outcome` the result for the team `mine`; `over`: the battle is
/// over for everyone; `at`: when they were beaten.
pub(super) fn fate(team: u8, defeated: bool, mine: u8, outcome: Outcome, over: bool, at: Option<u64>) -> Fate {
    let ours = team == mine;
    match outcome {
        _ if defeated => Fate::Lost { destroyed: true, at },
        Outcome::Victory if ours => Fate::Won,
        Outcome::Defeat if !over => Fate::Fighting,
        Outcome::Defeat if !ours => Fate::Won,
        _ => Fate::Lost { destroyed: false, at: None },
    }
}

impl Fate {
    /// It in words, and in what colour; `short`: no more than when it was, where there is no room for them.
    fn told(self, short: bool) -> (String, Color32) {
        match self {
            Fate::Won => (t("Victorious").to_string(), LIVE),
            Fate::Fighting => (t("Still fighting").to_string(), TEXT),
            Fate::Lost { at: Some(tick), .. } if short => (clock(tick), beaten()),
            Fate::Lost { at: Some(tick), .. } => (tf("Destroyed at {clock}", &[("clock", &clock(tick))]), beaten()),
            Fate::Lost { .. } => (t("Defeated").to_string(), beaten()),
        }
    }
}

/// The colour of a player's defeat, in words: it is no fault of the program's.
fn beaten() -> Color32 {
    RED.lerp_to_gamma(STEEL, 0.45)
}

/// A row of the figures: a player (by their place in the battle), or a team's together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Player(usize),
    Team(u8),
}

/// Whether some of the players (each by their team) are on one team.
pub(super) fn shared(teams: &[u8]) -> bool {
    teams.iter().enumerate().any(|(k, team)| teams[k + 1..].contains(team))
}

/// The rows: the victorious first, then those who fight on, then the beaten, who held out the longest first; the player
/// (`me`, by their place) first among equals. With `totals`, the teams' under them in the order their players come in.
pub(super) fn rows(teams: &[u8], fates: &[Fate], me: usize, totals: bool) -> Vec<Row> {
    let mut order: Vec<usize> = (0..teams.len()).collect();
    order.sort_by_key(|&k| {
        let (rank, since) = match fates.get(k) {
            Some(Fate::Won) => (0, 0),
            Some(Fate::Fighting) | None => (1, 0),
            Some(Fate::Lost { at, .. }) => (2, u64::MAX - at.unwrap_or(u64::MAX)),
        };
        (rank, since, k != me, k)
    });
    let mut rows: Vec<Row> = order.iter().map(|&k| Row::Player(k)).collect();
    if totals {
        for &k in &order {
            let team = Row::Team(teams[k]);
            if !rows.contains(&team) {
                rows.push(team);
            }
        }
    }
    rows
}

/// A player's figures, as [`HEADINGS`] name them.
fn figures(player: &Player) -> [f64; FIGURES] {
    let s = &player.stats;
    [s.built as f64, s.lost as f64, s.kills as f64, f64::from(s.metal_produced.to_f32()), f64::from(s.energy_produced.to_f32())]
}

/// The best of each figure; none where they are all alike.
fn best(all: &[[f64; FIGURES]]) -> [Option<f64>; FIGURES] {
    std::array::from_fn(|k| {
        let of = all.iter().map(|figures| figures[k]);
        let (least, most) = (of.clone().fold(f64::MAX, f64::min), of.fold(f64::MIN, f64::max));
        (least < most).then_some(if k == LOST { least } else { most })
    })
}

/// A figure in words, as [`HEADINGS`] name it.
fn written(k: usize, value: f64) -> String {
    if k < 3 || value < 9_999.5 { grouped(value.round() as u64) } else { big(ta_sim::Fx::from_f32(value as f32)) }
}

/// What stands over the figures, before the rows.
fn headings(ui: &Ui, plan: &Plan) {
    // (All of one size and as far apart, as the longest of them needs.)
    let most = screen::by(plan.weight, 11.5, 15.5);
    let set = |heading: &str, size: f32, apart: f32| w::galley(ui, RichText::new(t(heading)).font(strong(size)).extra_letter_spacing(tracking(size * apart)));
    // (A little apart from the next one, too.)
    let fits = |&(size, apart): &(f32, f32)| HEADINGS.iter().enumerate().all(|(k, heading)| set(heading, size, apart).size().x <= plan.column(k).1 - 6.0);
    let steps = [(1.0, 0.13), (1.0, 0.08), (0.93, 0.07), (0.87, 0.05), (0.8, 0.03), (0.74, 0.01)].map(|(share, apart)| (most * share, apart));
    let (size, apart) = steps.into_iter().find(fits).unwrap_or(steps[steps.len() - 1]);
    for (k, heading) in HEADINGS.into_iter().enumerate() {
        let (from, room) = plan.column(k);
        let words = w::fitted_letters(ui, |size| RichText::new(t(heading)).font(strong(size)), size, size * apart, room, 0.7);
        let at = screen::level_with(&words, from, plan.headings.center().y);
        ui.interact(Rect::from_min_size(at, words.size()), Id::new(("result_heading", k)), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t(heading)));
        screen::lettered(ui, at, words, CREAM);
    }
}

/// Everyone's figures on the screen's glass, `counted` of the way up to what they are (0 to 1).
pub(super) fn draw(ui: &mut Ui, game: &Game, plan: &Plan, s: &Summary, rows: &[Row], counted: f32) {
    headings(ui, plan);
    let all: Vec<[f64; FIGURES]> = s.players.iter().map(figures).collect();
    let best = best(&all);
    let me = game.local_player;
    let shared = shared(&s.teams());
    for (k, row) in rows.iter().enumerate() {
        let rect = plan.row(k);
        let line = Rect::from_x_y_ranges(plan.told.view().x_range(), rect.y_range());
        let response = ui.interact(line, Id::new(("result_row", k)), Sense::hover());
        let own = matches!(row, Row::Player(p) if s.players[*p].index == me);
        let light = if own { 0.30 } else { 0.0 } + if response.hovered() { 0.13 } else { 0.0 };
        if light > 0.0 {
            ui.painter().rect_filled(line, 0.0, WASH.gamma_multiply(light));
        }
        if k + 1 < rows.len() {
            // (Heavier between the players and their teams.)
            let ends = matches!((row, rows[k + 1]), (Row::Player(_), Row::Team(_)));
            ui.painter().hline(line.x_range(), line.max.y, Stroke::new(1.0, if ends { HAIR.lerp_to_gamma(STEEL_DIM, 0.6) } else { HAIR }));
        }
        match *row {
            Row::Player(p) => {
                let player = &s.players[p];
                let fate = s.fates.get(p).copied().unwrap_or(Fate::Fighting);
                let name = game.player_label(player.index);
                who(ui, plan, rect, player, &name, fate, shared);
                values(ui, plan, rect, &all[p], Some(&best), counted);
                let told = [name, fate.told(false).0].into_iter().chain(HEADINGS.iter().enumerate().map(|(k, heading)| format!("{} {}", t(heading), written(k, all[p][k])))).collect::<Vec<_>>().join(", ");
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &told));
                response.on_hover_ui(|ui| about(ui, game, player));
            }
            Row::Team(team) => {
                let of: Vec<usize> = (0..s.players.len()).filter(|&p| s.players[p].team == team).collect();
                let sum: [f64; FIGURES] = std::array::from_fn(|k| of.iter().map(|&p| all[p][k]).sum());
                let name = tf("Team {n}", &[("n", &(team + 1))]);
                a_team(ui, plan, rect, &name, &of.iter().map(|&p| team_color(s.players[p].color)).collect::<Vec<_>>());
                values(ui, plan, rect, &sum, None, counted);
                let told = std::iter::once(name).chain(HEADINGS.iter().enumerate().map(|(k, heading)| format!("{} {}", t(heading), written(k, sum[k])))).collect::<Vec<_>>().join(", ");
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &told));
            }
        }
    }
}

/// Who a row is of: their colour, their side's sign, their name, and what became of them under it (beside it in a low
/// row, as shortly as there is room for).
fn who(ui: &Ui, plan: &Plan, rect: Rect, player: &Player, name: &str, fate: Fate, shared: bool) {
    let [bar, sign, from] = plan.name();
    let name = name.to_uppercase();
    let painter = ui.painter();
    let tall = (rect.height() * 0.62).min(36.0);
    bar_on_glass(painter, Rect::from_center_size(pos2(bar + 3.0, rect.center().y), vec2(screen::by(plan.weight, 5.0, 7.0), tall)), team_color(player.color));
    let side = faction::of_side(&player.side);
    if let Some(side) = side {
        let size = (rect.height() * 0.62).min(screen::by(plan.weight, 22.0, 34.0));
        faction::paint(painter, Rect::from_min_size(pos2(sign, rect.center().y - size / 2.0), vec2(size, size)), side);
    }
    let room = plan.column(0).0 - from - screen::by(plan.weight, 14.0, 18.0);
    // (What became of them, and with whom they were; a side without a sign by its name.)
    let (told, colour) = fate.told(false);
    let told = [side.is_none().then(|| td(&player.side).to_string()), Some(told), shared.then(|| tf("Team {n}", &[("n", &(player.team + 1))]))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let bright = if matches!(fate, Fate::Lost { .. }) { TEXT } else { TEXT_BRIGHT };
    if plan.told_under() {
        let name = w::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), screen::by(plan.weight, 15.0, 21.0).min(rect.height() * 0.40), room, 0.66);
        let told = w::fitted_galley(ui, |size| RichText::new(&told).font(body(size)), screen::by(plan.weight, 12.0, 14.5).min(rect.height() * 0.32), room, 0.8);
        // (The two of them in the row's middle, by their capitals.)
        let high = |galley: &egui::Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
        let (first, second, gap) = (high(&name), high(&told), rect.height() * 0.17);
        let top = rect.center().y - (first + gap + second) / 2.0;
        let (at, under) = (screen::standing_on(&name, from, top + first), screen::standing_on(&told, from, top + first + gap + second));
        screen::lettered(ui, at, name, bright);
        screen::lettered(ui, under, told, colour);
        return;
    }
    let size = screen::by(plan.weight, 14.0, 18.0).min(rect.height() * 0.6);
    let small = |words: &str| w::galley(ui, RichText::new(words).font(body(size * 0.82)));
    let least = room * 0.6;
    let told = [told, fate.told(false).0, fate.told(true).0].iter().map(|words| small(words)).find(|words| words.size().x + 10.0 <= room - least.min(w::galley(ui, RichText::new(&name).font(strong(size))).size().x));
    let left = room - told.as_ref().map_or(0.0, |told| told.size().x + 10.0);
    let name = w::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), size, left, 0.72);
    let (foot, beside) = (rect.center().y + { let (top, foot) = metal::cap_band(&name); (foot - top) / 2.0 }, from + name.size().x + 10.0);
    screen::lettered(ui, screen::standing_on(&name, from, foot), name, bright);
    if let Some(told) = told {
        screen::lettered(ui, screen::standing_on(&told, beside, foot), told, colour);
    }
}

/// A team's row: the colours it fought in, and its name.
fn a_team(ui: &Ui, plan: &Plan, rect: Rect, name: &str, colours: &[Color32]) {
    let [bar, _, from] = plan.name();
    let step = ((from - bar - 8.0) / colours.len().max(1) as f32).min(9.0);
    for (k, colour) in colours.iter().enumerate() {
        let at = pos2(bar + 3.0 + k as f32 * step, rect.center().y);
        bar_on_glass(ui.painter(), Rect::from_center_size(at, vec2((step - 3.0).clamp(1.0, 5.0), (rect.height() * 0.4).min(20.0))), *colour);
    }
    let words = w::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::upper(name)).font(strong(size)), screen::by(plan.weight, 14.0, 18.0).min(rect.height() * 0.6), plan.column(0).0 - from - 8.0, 0.7);
    let at = screen::level_with(&words, from, rect.center().y);
    screen::lettered(ui, at, words, STEEL);
}

/// The figures of a row, each under its heading; those that are the `best` of everyone's stand out.
fn values(ui: &Ui, plan: &Plan, rect: Rect, figures: &[f64; FIGURES], best: Option<&[Option<f64>; FIGURES]>, counted: f32) {
    for (k, value) in figures.iter().enumerate() {
        let (from, room) = plan.column(k);
        let leads = best.is_some_and(|best| best[k] == Some(*value));
        let size = screen::by(plan.weight, 15.0, 23.0).min(rect.height() * 0.58);
        let words = w::fitted_galley(ui, |size| RichText::new(written(k, value * f64::from(counted))).font(strong(size)), size, room, 0.6);
        let at = screen::level_with(&words, from, rect.center().y);
        screen::lettered(ui, at, words, if best.is_none() { STEEL } else if leads { CREAM_BRIGHT } else { TEXT.lerp_to_gamma(STEEL, 0.5) });
    }
}

/// What a row does not say of a player: which computer they were, their side, and what they made of their metal and
/// energy.
fn about(ui: &mut Ui, game: &Game, player: &Player) {
    let s = &player.stats;
    let made = |line: &str, made, spent| tf(line, &[("made", &big(made)), ("spent", &big(spent))]);
    ui.label(RichText::new(format!("{} · {}", game.player_kind(player.index).unwrap_or_else(|| game.player_label(player.index)), td(&player.side))).font(strong(14.0)).color(TEXT_BRIGHT));
    ui.label(made(t("Metal: {made} made, {spent} spent"), s.metal_produced, s.metal_spent));
    ui.label(made(t("Energy: {made} made, {spent} spent"), s.energy_produced, s.energy_spent));
}

/// Sentences one under the other, as many as were to be told, laid out and ready to be painted.
pub(super) struct Said<'a> {
    lines: Vec<(Arc<egui::Galley>, Color32, &'a str)>,
    gap: f32,
    pub high: f32,
}

impl<'a> Said<'a> {
    /// The first of the sentences `said`, as many as are no higher than `room` together (one at the least), and no more
    /// than `most`; the first a little larger.
    pub fn of(ui: &Ui, room: Vec2, weight: f32, said: &'a [(String, Color32)], most: usize) -> Said<'a> {
        let gap = screen::by(weight, 2.0, 5.0);
        let mut told = Said { lines: Vec::new(), gap, high: 0.0 };
        for (k, (words, colour)) in said.iter().take(most).enumerate() {
            let size = if k == 0 { screen::by(weight, 13.5, 16.5) } else { screen::by(weight, 12.5, 15.0) };
            let line = w::fitted_galley(ui, |size| RichText::new(words).font(body(size)), size, room.x, 0.8);
            let with = told.high + line.size().y + if k > 0 { gap } else { 0.0 };
            if with > room.y && k > 0 {
                break;
            }
            told.high = with;
            told.lines.push((line, *colour, words));
        }
        told
    }

    /// Paints them from `at` down.
    pub fn draw(self, ui: &Ui, at: egui::Pos2) {
        let mut y = at.y;
        for (k, (line, colour, words)) in self.lines.into_iter().enumerate() {
            let place = Rect::from_min_size(pos2(at.x, y), line.size());
            y += line.size().y + self.gap;
            let cut = line.elided;
            let response = ui.interact(place, Id::new(("result_said", k)), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
            if cut {
                response.on_hover_text(words);
            }
            screen::lettered(ui, place.min, line, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What became of players on these `teams`, those in `beaten` destroyed then, for the one at `me`.
    fn fates(teams: &[u8], beaten: &[(usize, u64)], me: usize, outcome: Outcome, over: bool) -> Vec<Fate> {
        let at = |k: usize| beaten.iter().find(|(place, _)| *place == k).map(|(_, tick)| *tick);
        teams.iter().enumerate().map(|(k, team)| fate(*team, at(k).is_some(), teams[me], outcome, over, at(k))).collect()
    }

    /// The victorious stand first, the player first among them; then the beaten, who held out the longest first.
    #[test]
    fn the_victorious_come_first() {
        let teams = [0, 1, 0, 2];
        let told = fates(&teams, &[(1, 900), (3, 4000)], 2, Outcome::Victory, true);
        assert_eq!(told, [Fate::Won, Fate::Lost { destroyed: true, at: Some(900) }, Fate::Won, Fate::Lost { destroyed: true, at: Some(4000) }]);
        assert_eq!(rows(&teams, &told, 2, false), [Row::Player(2), Row::Player(0), Row::Player(3), Row::Player(1)]);
        assert_eq!(rows(&teams, &told, 2, true)[4..], [Row::Team(0), Row::Team(2), Row::Team(1)], "their teams under them in that order");
        assert!(shared(&teams) && !shared(&[0, 1, 2]));
    }

    /// Beaten with others fighting on, the player stands under them; once it is over whoever is left has won. A mission
    /// that failed is lost with its forces still standing.
    #[test]
    fn a_defeat_says_who_fights_on() {
        let teams = [0, 1, 2];
        let on = fates(&teams, &[(0, 700)], 0, Outcome::Defeat, false);
        assert_eq!(on, [Fate::Lost { destroyed: true, at: Some(700) }, Fate::Fighting, Fate::Fighting]);
        assert_eq!(rows(&teams, &on, 0, false), [Row::Player(1), Row::Player(2), Row::Player(0)]);
        assert_eq!(fates(&[0, 1], &[], 0, Outcome::Defeat, true), [Fate::Lost { destroyed: false, at: None }, Fate::Won]);
        assert_eq!(fates(&[0, 1], &[], 0, Outcome::Victory, true), [Fate::Won, Fate::Lost { destroyed: false, at: None }]);
    }

    /// The best of a figure is the most of it, of the losses the fewest; what everyone has alike is nobody's best.
    #[test]
    fn the_best_of_each_figure() {
        let all = [[10.0, 4.0, 0.0, 500.0, 90.0], [12.0, 9.0, 0.0, 400.0, 90.0]];
        assert_eq!(best(&all), [Some(12.0), Some(4.0), None, Some(500.0), None]);
        assert_eq!(best(&all[..1]), [None; FIGURES]);
    }
}
