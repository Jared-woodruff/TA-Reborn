//! End-of-game (and pause-menu) statistics: per-player totals and graphs over time, what happened
//! in the battle marked along their foot.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use ta_sim::{Fx, StatSample};
use ta_ui::i18n::{n, t, tf};
use ta_ui::widgets as w;

use crate::game::Game;
use crate::theme::*;

/// Which series the graph shows.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Series {
    #[default]
    Army,
    Metal,
    Energy,
    Units,
}

impl Series {
    fn value(self, s: &StatSample) -> f32 {
        match self {
            Series::Army => s.army_value.to_f32(),
            Series::Metal => s.metal_income.to_f32(),
            Series::Energy => s.energy_income.to_f32(),
            Series::Units => s.units as f32,
        }
    }

    /// How it stands, as its instrument writes it: an income to the tenth, and with its sign.
    fn figure(self, v: f32) -> String {
        match self {
            Series::Metal | Series::Energy if v < 1000.0 => format!("+{v:.1}"),
            Series::Metal | Series::Energy => format!("+{v:.0}"),
            _ => self.text(v),
        }
    }

    /// A reading of it, as the graph writes it.
    fn text(self, v: f32) -> String {
        match self {
            Series::Units => format!("{v:.0}"),
            _ => big(Fx::from_f32(v)),
        }
    }
}

/// A player's name as shown in the statistics.
pub(crate) fn player_name(game: &Game, i: usize) -> String {
    let side = game.sim.players.get(i).map_or("", |p| p.side.as_str()).to_string();
    let who = game.player_label(i as u8);
    // Name the teams only when some players share one.
    let players = &game.sim.players;
    let shared = players.iter().enumerate().any(|(a, pa)| players.iter().skip(a + 1).any(|pb| pa.team == pb.team));
    match players.get(i) {
        Some(p) if shared => format!("{who} · {side} · {}", tf("Team {n}", &[("n", &(p.team + 1))])),
        _ => format!("{who} · {side}"),
    }
}

/// A figure rounded as [`big`] shows it.
fn shown(v: Fx) -> f32 {
    let v = v.to_f32();
    if v >= 1_000_000.0 {
        (v / 100_000.0).round() * 100_000.0
    } else if v >= 10_000.0 {
        (v / 1000.0).round() * 1000.0
    } else {
        v.round()
    }
}

pub(crate) fn big(v: Fx) -> String {
    let v = v.to_f32();
    if v >= 1_000_000.0 {
        format!("{:.1} M", v / 1_000_000.0)
    } else if v >= 10_000.0 {
        format!("{:.0} k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

/// A battle's time, minutes and seconds, from its ticks.
pub(crate) fn clock(tick: u64) -> String {
    let secs = tick / 30;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// The battle's statistics page: an instrument for each series (how it stands now, how it moved in
/// the last minute, its line in little; a click puts it on the graph), the graph, `tall` high,
/// with what the player was told of the battle marked along its foot, and every player's totals.
pub fn panel(ui: &mut egui::Ui, game: &Game, series: &mut Series, tall: f32) {
    let shown: Vec<ta_sim::Player> = game.sim.players.iter().filter(|p| game.may_inspect(p.index)).cloned().collect();
    let me = game.hud_player();
    let own = shown.iter().find(|p| p.index == me).map(|p| readings(p, now(game, me as usize))).unwrap_or_default();
    instruments(ui, &own, series);
    ui.add_space(4.0);
    graph(ui, game, &shown, None, *series, tall, Some(&told(game)));
    ui.add_space(4.0);
    // (A dozen players' rows a little closer.)
    table(ui, game, &shown, if shown.len() > 6 { 25.0 } else { 30.0 });
}

/// Something that happened in the battle, marked along a graph's foot: when, what, and its colour.
/// Of two that would stand on each other, the one that matters more shows.
pub struct Mark {
    pub tick: u64,
    pub text: String,
    pub colour: Color32,
    pub weight: u8,
}

/// What the player was told in the battle that belongs along its graphs: the alarms, the fighting,
/// an ally's fate.
fn told(game: &Game) -> Vec<Mark> {
    use crate::battle_history::{Topic, ink};
    game.event_history
        .entries()
        .filter_map(|e| {
            let weight = match e.topic {
                Topic::Alarm => 3,
                Topic::Combat => 2,
                Topic::Allies if e.tone == crate::game::Tone::Trouble => 1,
                _ => return None,
            };
            Some(Mark { tick: e.tick, text: e.text.clone(), colour: ink(e), weight })
        })
        .collect()
}

/// A player's readings: those taken every thirty seconds, and `last`, the battle as it stands now
/// (so that the lines run from the start to now, however short the battle).
fn readings(p: &ta_sim::Player, last: Option<StatSample>) -> Vec<StatSample> {
    let history = &p.stats.history;
    history.iter().copied().chain(last.filter(|s| history.last().is_none_or(|l| s.tick > l.tick))).collect()
}

/// The series as instruments side by side (`own`: the readings of the player whose they are), the
/// one on the graph lit.
fn instruments(ui: &mut egui::Ui, own: &[StatSample], series: &mut Series) {
    const TALL: f32 = 66.0;
    const GAP: f32 = 8.0;
    let all = [
        (Series::Army, n("ARMY VALUE"), TEXT_BRIGHT),
        (Series::Metal, n("METAL INCOME"), Color32::from_rgb(196, 204, 214)),
        (Series::Energy, n("ENERGY INCOME"), AMBER),
        (Series::Units, n("UNITS"), TEXT_BRIGHT),
    ];
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TALL), Sense::hover());
    let wide = (row.width() - GAP * (all.len() - 1) as f32) / all.len() as f32;
    for (k, (which, name, colour)) in all.into_iter().enumerate() {
        let rect = Rect::from_min_size(pos2(row.min.x + (wide + GAP) * k as f32, row.min.y), vec2(wide, TALL));
        let response = ui.interact(rect, ui.id().with(("instrument", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let chosen = *series == which;
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, t(name)));
        w::reveal_focus(ui, &response);
        if chosen {
            ta_ui::pad::main_control(&response);
        }
        if response.clicked() && !chosen {
            *series = which;
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
        }
        let painter = ui.painter();
        painter.add(ta_ui::metal::well(rect, INSET));
        let inside = rect.shrink(1.5);
        if chosen {
            w::gradient_v(painter, inside, Color32::from_rgba_unmultiplied(196, 160, 72, 46), Color32::from_rgba_unmultiplied(196, 160, 72, 6));
            painter.rect_stroke(rect, CornerRadius::same(1), Stroke::new(1.2, AMBER), StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_max(pos2(rect.min.x + 1.0, rect.max.y - 3.0), pos2(rect.max.x - 1.0, rect.max.y)), CornerRadius::ZERO, AMBER);
        } else if response.hovered() || response.has_focus() {
            painter.rect_filled(inside, CornerRadius::ZERO, Color32::from_white_alpha(9));
            painter.rect_stroke(rect, CornerRadius::same(1), Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
        }
        // Its line in little along the foot, behind the figure.
        let run = Rect::from_min_max(pos2(rect.min.x + wide * 0.42, rect.min.y + 24.0), pos2(rect.max.x - 10.0, rect.max.y - 9.0));
        if let (Some(first), Some(last)) = (own.first(), own.last())
            && last.tick > first.tick
        {
            let top = own.iter().map(|s| which.value(s)).fold(0.0f32, f32::max).max(1.0);
            let at = |s: &StatSample| pos2(run.min.x + run.width() * (s.tick - first.tick) as f32 / (last.tick - first.tick) as f32, run.max.y - run.height() * (which.value(s) / top).clamp(0.0, 1.0));
            // (No more points than it is wide: an hour has a hundred and twenty.)
            let step = (own.len() / 90).max(1);
            let points: Vec<Pos2> = own.iter().step_by(step).chain(std::iter::once(last)).map(at).collect();
            let ink = if chosen { colour } else { colour.gamma_multiply(0.55) };
            under(painter, &points, run.max.y, ink.gamma_multiply(0.30));
            painter.add(egui::Shape::line(points, Stroke::new(1.5, ink)));
            painter.circle_filled(at(last), 2.4, ink);
        }
        let caption = w::fitted_galley(ui, |size| RichText::new(t(name)).font(strong(size)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(0.1 * size)), 10.5, wide - 20.0, 0.75);
        let painter = ui.painter();
        painter.galley(rect.min + vec2(11.0, 8.0), caption, STEEL);
        let figure = own.last().map_or_else(|| which.figure(0.0), |s| which.figure(which.value(s)));
        let figure = w::fitted_galley(ui, |size| RichText::new(&figure).font(display(size)).color(colour), 27.0, wide * 0.42 - 12.0, 0.6);
        let at = pos2(rect.min.x + 11.0, rect.max.y - 25.0 - figure.size().y / 2.0);
        ui.painter().galley(at, figure, colour);
        // How it moved in the last minute, at the right over its line.
        let mut tip = None;
        if let Some(moved) = last_minute(own, which).filter(|m| which.figure(m.abs()) != which.figure(0.0)) {
            let (sign, ink) = if moved > 0.0 { ("+", GREEN) } else { ("−", RED) };
            let words = format!("{sign}{}", which.figure(moved.abs()).trim_start_matches('+'));
            let galley = w::galley(ui, RichText::new(&words).font(strong(12.0)).color(ink));
            ui.painter().galley(pos2(rect.max.x - 11.0 - galley.size().x, rect.min.y + 7.0), galley, ink);
            tip = Some(tf("{change} in the last minute", &[("change", &words)]));
        }
        w::focus_ring(ui, &response, rect);
        if let Some(tip) = tip {
            response.on_hover_text(tip);
        }
    }
}

/// How far a series moved in the last minute of `own` (none before there is a minute of it).
fn last_minute(own: &[StatSample], series: Series) -> Option<f32> {
    let last = own.last()?;
    let then = reading_at(own, last.tick.checked_sub(60 * 30)? as f32, series)?;
    Some(series.value(last) - then)
}

/// The ground under a graph's line (`points`, left to right) down to `foot`, `colour` at the line
/// and nothing at the foot.
fn under(painter: &egui::Painter, points: &[Pos2], foot: f32, colour: Color32) {
    if points.len() < 2 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for p in points {
        mesh.colored_vertex(*p, colour);
        mesh.colored_vertex(pos2(p.x, foot), Color32::TRANSPARENT);
    }
    for k in 0..points.len() as u32 - 1 {
        mesh.add_triangle(2 * k, 2 * k + 1, 2 * k + 2);
        mesh.add_triangle(2 * k + 1, 2 * k + 3, 2 * k + 2);
    }
    painter.add(mesh);
}

/// Each player's figures as they stand now (see [`chart`]: a result's, kept from the moment the
/// battle was decided).
pub fn finals(game: &Game) -> Vec<Option<StatSample>> {
    (0..game.sim.players.len()).map(|i| now(game, i)).collect()
}

/// The graph's top: four times a round step at least a quarter of the highest reading, so that its
/// quarter lines read round, and the line takes most of the height.
fn rounded_top(highest: f32) -> f32 {
    let quarter = (highest / 4.0).max(1.0);
    let power = 10f32.powf(quarter.log10().floor());
    // (Whole steps: 1.5 units or 2.5 would be written as 2.)
    let steps: &[f32] = if power < 10.0 { &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0] } else { &[1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0] };
    let step = steps.iter().map(|m| m * power).find(|&s| s >= quarter * 0.999).unwrap_or(10.0 * power);
    step * 4.0
}

/// The choice of the graph's series.
pub fn series_picker(ui: &mut egui::Ui, series: &mut Series) {
    w::segmented(ui, series, &[(Series::Army, "ARMY VALUE"), (Series::Metal, "METAL INCOME"), (Series::Energy, "ENERGY INCOME"), (Series::Units, "UNITS")]);
}

/// The totals across the whole width (`players`: the battle's, or as they were when it was
/// decided): each player's name, then the figures in columns of one width, right-aligned under
/// their captions; the best of each column in brass. Rows `row` high.
pub fn table(ui: &mut egui::Ui, game: &Game, players: &[ta_sim::Player], row: f32) {
    let headers = [n("BUILT"), n("LOST"), n("KILLS"), n("METAL MADE"), n("ENERGY MADE"), n("METAL SPENT"), n("ENERGY SPENT")];
    let figures: Vec<[f32; 7]> = players
        .iter()
        .map(|p| {
            let s = &p.stats;
            // (As they are shown: two figures that read the same are the same.)
            [s.built as f32, s.lost as f32, s.kills as f32, shown(s.metal_produced), shown(s.energy_produced), shown(s.metal_spent), shown(s.energy_spent)]
        })
        .collect();
    let text = |p: &ta_sim::Player, k: usize| -> String {
        let s = &p.stats;
        match k {
            0 => s.built.to_string(),
            1 => s.lost.to_string(),
            2 => s.kills.to_string(),
            3 => big(s.metal_produced),
            4 => big(s.energy_produced),
            5 => big(s.metal_spent),
            _ => big(s.energy_spent),
        }
    };
    // (Losing the fewest is best; a figure every player shares is no one's best.)
    let best: Vec<Option<f32>> = (0..headers.len())
        .map(|k| {
            let values = figures.iter().map(|f| f[k]);
            let pick = if k == 1 { values.clone().fold(f32::MAX, f32::min) } else { values.clone().fold(f32::MIN, f32::max) };
            let shared = figures.iter().filter(|f| f[k] == pick).count();
            (players.len() > 1 && shared < players.len() && (k == 1 || pick > 0.0)).then_some(pick)
        })
        .collect();
    let width = ui.available_width();
    let first = (width * 0.27).clamp(170.0, 300.0);
    let column = (width - first) / headers.len() as f32;
    // (The captions stand over two lines in some languages, both set to the right as the figures
    // are: the row is as tall as they are.)
    let captions = headers.map(|h| {
        let fitted = w::fitted_galley(ui, |size| RichText::new(t(h)).font(strong(size)).color(STEEL), 10.5, column - 10.0, 0.75);
        if fitted.rows.len() < 2 {
            return fitted;
        }
        let mut job = (*fitted.job).clone();
        job.halign = egui::Align::RIGHT;
        ui.painter().layout_job(job)
    });
    let tall = captions.iter().map(|c| c.size().y + 5.0).fold(20.0, f32::max);
    let (head, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
    let painter = ui.painter();
    painter.text(Pos2::new(head.left() + 8.0, head.center().y), egui::Align2::LEFT_CENTER, t("PLAYER"), strong(10.5), STEEL);
    for (k, caption) in captions.into_iter().enumerate() {
        let right = head.left() + first + column * (k + 1) as f32 - 8.0;
        painter.galley(Pos2::new(right - caption.rect.max.x, head.center().y - caption.size().y / 2.0), caption, STEEL);
    }
    painter.hline(head.x_range(), head.bottom() + 0.5, Stroke::new(1.0, LINE));
    let figure = if row >= 36.0 { 16.0 } else { 14.0 };
    for (i, p) in players.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2(width, row), Sense::hover());
        let painter = ui.painter();
        // The player's own row lit a little more.
        let mine = p.index == game.local_player && !game.spectator;
        if mine {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(196, 160, 72, 22));
        } else if i % 2 == 0 {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha(6));
        }
        painter.rect_filled(egui::Rect::from_min_size(Pos2::new(rect.left() + 1.0, rect.top() + 6.0), vec2(4.0, rect.height() - 12.0)), CornerRadius::ZERO, crate::palette::team_color(p.color));
        let name = w::fitted_galley(ui, |size| {
            let r = RichText::new(player_name(game, p.index as usize)).font(strong(size));
            if p.defeated { r.strikethrough().color(STEEL_DIM) } else { r.color(TEXT_BRIGHT) }
        }, 13.5, first - 22.0, 0.8);
        painter.galley(Pos2::new(rect.left() + 12.0, rect.center().y - name.size().y / 2.0), name, TEXT_BRIGHT);
        for k in 0..headers.len() {
            let right = rect.left() + first + column * (k + 1) as f32 - 8.0;
            let lead = best[k] == Some(figures[i][k]);
            let color = if lead { AMBER_BRIGHT } else if p.defeated { STEEL } else { TEXT };
            painter.text(Pos2::new(right, rect.center().y), egui::Align2::RIGHT_CENTER, text(p, k), if lead { strong(figure) } else { body(figure) }, color);
        }
    }
    // In a team game, each team's totals under a rule.
    let mut teams: Vec<u8> = Vec::new();
    for p in players {
        if !teams.contains(&p.team) {
            teams.push(p.team);
        }
    }
    if teams.len() < 2 || teams.len() == players.len() {
        return;
    }
    let (rule, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().hline(rule.x_range(), rule.center().y, Stroke::new(1.0, LINE));
    for team in teams {
        let members: Vec<usize> = players.iter().enumerate().filter(|(_, p)| p.team == team).map(|(i, _)| i).collect();
        let (rect, _) = ui.allocate_exact_size(vec2(width, row), Sense::hover());
        let painter = ui.painter();
        let ours = !game.spectator && players.get(game.local_player as usize).is_some_and(|p| p.team == team);
        if ours {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(196, 160, 72, 14));
        }
        let count = if members.len() == 1 { t("1 player").to_string() } else { tf("{n} players", &[("n", &members.len())]) };
        let label = ta_ui::i18n::upper(&format!("{} · {count}", tf("Team {n}", &[("n", &(team + 1))])));
        painter.text(Pos2::new(rect.left() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, label, strong(12.0), STEEL);
        for k in 0..headers.len() {
            let right = rect.left() + first + column * (k + 1) as f32 - 8.0;
            let sum: f64 = members.iter().map(|&i| {
                let s = &players[i].stats;
                match k {
                    0 => s.built as f64,
                    1 => s.lost as f64,
                    2 => s.kills as f64,
                    3 => s.metal_produced.to_f64(),
                    4 => s.energy_produced.to_f64(),
                    5 => s.metal_spent.to_f64(),
                    _ => s.energy_spent.to_f64(),
                }
            }).sum();
            let shown = if k <= 2 { format!("{sum:.0}") } else { big(ta_sim::Fx::from_f64(sum)) };
            painter.text(Pos2::new(right, rect.center().y), egui::Align2::RIGHT_CENTER, shown, strong(figure), TEXT_BRIGHT);
        }
    }
}

/// A graph of `series` over the battle (`players` and their `finals`: the battle's as it stands
/// now when none, or as they were when it was decided), `height` high: each player's line in
/// their colour, a key to whose is whose, the scale at its quarter lines and the time along its
/// foot; under the pointer, a line across the battle at that moment with every player's reading
/// on it.
pub fn chart(ui: &mut egui::Ui, game: &Game, players: &[ta_sim::Player], finals: Option<&[Option<StatSample>]>, series: Series, height: f32) {
    graph(ui, game, players, finals, series, height, None);
}

/// [`chart`], with what happened in the battle (`marks`) along its foot: what each was shows with
/// the pointer near it. (With marks, a graph with nothing to draw yet keeps its height: it has a
/// page to itself.)
pub fn graph(ui: &mut egui::Ui, game: &Game, players: &[ta_sim::Player], finals: Option<&[Option<StatSample>]>, series: Series, height: f32, marks: Option<&[Mark]>) {
    let last = |i: usize| match finals {
        Some(f) => f.get(i).copied().flatten(),
        None => now(game, i),
    };
    let readings: Vec<Vec<StatSample>> = players.iter().map(|p| readings(p, last(p.index as usize))).collect();
    let end = readings.iter().filter_map(|r| r.last()).map(|s| s.tick).max().unwrap_or(1).max(1) as f32;
    let start = readings.iter().filter_map(|r| r.first()).map(|s| s.tick).min().unwrap_or(0) as f32;
    // Nothing to draw yet (the battle not begun): a well with its message, and no scale or lines
    // to read.
    let drawn = readings.iter().any(|r| r.len() >= 2);
    // (One player's line needs no key where the page's instruments are theirs.)
    if drawn && (players.len() > 1 || marks.is_none()) {
        // The key: a swatch and a name each, wrapping between them.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(16.0, 4.0);
            for p in players {
                let name = w::galley(ui, RichText::new(player_name(game, p.index as usize)).font(body(12.5)).color(if p.defeated { STEEL } else { TEXT }));
                let (rect, _) = ui.allocate_exact_size(vec2(18.0 + name.size().x, name.size().y.max(14.0)), Sense::hover());
                let swatch = egui::Rect::from_center_size(Pos2::new(rect.left() + 6.0, rect.center().y), vec2(12.0, 4.0));
                ui.painter().rect_filled(swatch, CornerRadius::same(1), crate::palette::team_color(p.color));
                ui.painter().galley(Pos2::new(rect.left() + 18.0, rect.center().y - name.size().y / 2.0), name, TEXT);
            }
        });
        ui.add_space(4.0);
    }
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(420.0), if drawn || marks.is_some() { height } else { 64.0 }), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(rect, CornerRadius::same(2), INSET, Stroke::new(1.0, LINE), StrokeKind::Inside);
    if !drawn {
        // (On a page of its own, the paper it will be drawn on.)
        if marks.is_some() {
            let paper = rect.shrink2(vec2(12.0, 20.0));
            for k in 0..=4 {
                painter.hline(paper.x_range(), paper.bottom() - paper.height() * k as f32 / 4.0, Stroke::new(1.0, LINE.gamma_multiply(0.5)));
            }
            for k in 1..8 {
                painter.vline(paper.left() + paper.width() * k as f32 / 8.0, paper.y_range(), Stroke::new(1.0, LINE.gamma_multiply(0.3)));
            }
        }
        let words = w::galley(ui, RichText::new(t("Graphs fill in every 30 seconds")).font(body(13.0)).color(STEEL));
        let at = Rect::from_center_size(rect.center(), words.size());
        painter.rect_filled(at.expand2(vec2(12.0, 5.0)), CornerRadius::same(2), INSET);
        painter.galley(at.min, words, STEEL);
        return;
    }
    let top = rounded_top(readings.iter().flatten().map(|s| series.value(s)).fold(1.0f32, f32::max));
    let inner = egui::Rect::from_min_max(rect.min + vec2(12.0, 18.0), rect.max - vec2(12.0, 22.0));
    let small = strong(11.0);
    // Quarter lines, with the scale at each.
    for k in 1..=4 {
        let y = inner.bottom() - inner.height() * k as f32 / 4.0;
        painter.hline(inner.x_range(), y, Stroke::new(1.0, LINE.gamma_multiply(0.6)));
        painter.text(Pos2::new(inner.left() + 2.0, y - 2.0), egui::Align2::LEFT_BOTTOM, series.text(top * k as f32 / 4.0), small.clone(), STEEL_DIM);
    }
    painter.hline(inner.x_range(), inner.bottom(), Stroke::new(1.0, LINE_HI));
    let at = |tick: f32, v: f32| Pos2::new(inner.left() + inner.width() * (tick - start) / (end - start).max(1.0), inner.bottom() - inner.height() * v / top);
    // The time along the foot: the start and the end, and the round minutes between them with a
    // line up from each.
    for (tick, align) in [(start, egui::Align2::LEFT_TOP), (end, egui::Align2::RIGHT_TOP)] {
        painter.text(pos2(at(tick, 0.0).x, inner.bottom() + 4.0), align, clock(tick as u64), small.clone(), STEEL);
    }
    for tick in round_times(start as u64, end as u64, (inner.width() / 90.0) as usize) {
        let x = at(tick as f32, 0.0).x;
        painter.vline(x, inner.y_range(), Stroke::new(1.0, LINE.gamma_multiply(0.35)));
        if x > inner.left() + 56.0 && x < inner.right() - 56.0 {
            painter.text(pos2(x, inner.bottom() + 4.0), egui::Align2::CENTER_TOP, clock(tick), small.clone(), STEEL_DIM);
        }
    }
    let own = game.hud_player();
    for (p, r) in players.iter().zip(&readings) {
        let pts: Vec<Pos2> = r.iter().map(|s| at(s.tick as f32, series.value(s))).collect();
        if pts.len() >= 2 {
            // (The player's own line stands on its colour.)
            if p.index == own {
                under(&painter, &pts, inner.bottom(), crate::palette::team_color(p.color).gamma_multiply(0.28));
            }
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(4.5, Color32::from_black_alpha(140))));
            painter.add(egui::Shape::line(pts, Stroke::new(2.5, crate::palette::team_color(p.color))));
        }
    }
    // What happened, along the foot: a stud each, the lesser of two in one place left out.
    let pointer = response.hover_pos().filter(|p| inner.x_range().contains(p.x));
    let mut said: Option<(f32, &Mark)> = None;
    let mut placed: Vec<f32> = Vec::new();
    let mut by_weight: Vec<&Mark> = marks.unwrap_or_default().iter().filter(|m| (start..=end).contains(&(m.tick as f32))).collect();
    by_weight.sort_by_key(|m| (std::cmp::Reverse(m.weight), m.tick));
    for mark in by_weight {
        let x = at(mark.tick as f32, 0.0).x;
        if placed.iter().any(|p| (p - x).abs() < 9.0) {
            continue;
        }
        placed.push(x);
        let near = pointer.map(|p| (p.x - x).abs()).filter(|d| *d < 8.0);
        if let Some(d) = near && said.is_none_or(|(was, _)| d < was) {
            said = Some((d, mark));
        }
        painter.vline(x, inner.y_range(), Stroke::new(1.0, mark.colour.gamma_multiply(if near.is_some() { 0.5 } else { 0.16 })));
        let stud = |r: f32| [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)].map(|v| pos2(x, inner.bottom()) + v).to_vec();
        painter.add(egui::Shape::convex_polygon(stud(if near.is_some() { 6.5 } else { 5.0 }), Color32::from_rgb(12, 12, 10), Stroke::new(1.0, Color32::from_black_alpha(200))));
        painter.add(egui::Shape::convex_polygon(stud(if near.is_some() { 4.8 } else { 3.4 }), mark.colour, Stroke::NONE));
    }
    // Under the pointer: the moment's readings, and what happened there.
    if let Some(pointer) = pointer {
        let tick = start + (pointer.x - inner.left()) / inner.width().max(1.0) * (end - start);
        painter.vline(pointer.x, inner.y_range(), Stroke::new(1.0, LINE_HI));
        match said {
            None => {
                painter.text(Pos2::new(pointer.x, rect.top() + 3.0), egui::Align2::CENTER_TOP, clock(tick as u64), small.clone(), CREAM);
            }
            Some((_, mark)) => {
                let mut job = egui::text::LayoutJob::single_section(format!("{}  ", clock(mark.tick)), egui::TextFormat::simple(mono(12.0), AMBER));
                job.append(&mark.text, 0.0, egui::TextFormat::simple(body(13.0), mark.colour));
                job.wrap = egui::text::TextWrapping::truncate_at_width(inner.width() - 16.0);
                let galley = painter.layout_job(job);
                let wide = galley.size().x;
                let left = (at(mark.tick as f32, 0.0).x - wide / 2.0).clamp(inner.left() + 8.0, (inner.right() - 8.0 - wide).max(inner.left() + 8.0));
                let on = Rect::from_min_size(pos2(left, rect.top() + 6.0), galley.size()).expand2(vec2(8.0, 3.0));
                painter.rect(on, CornerRadius::same(2), Color32::from_black_alpha(225), Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
                painter.galley(on.min + vec2(8.0, 3.0), galley, TEXT);
            }
        }
        let mut marks: Vec<(f32, f32, Color32)> = players
            .iter()
            .zip(&readings)
            .filter_map(|(p, r)| reading_at(r, tick, series).map(|v| (v, at(tick, v).y, crate::palette::team_color(p.color))))
            .collect();
        // (Their labels kept apart, top to bottom.)
        marks.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut last = f32::MIN;
        let right = pointer.x > inner.center().x;
        for (v, y, colour) in marks {
            painter.circle(Pos2::new(pointer.x, y), 3.5, colour, Stroke::new(1.0, Color32::from_black_alpha(200)));
            let label_y = y.max(last + 14.0).min(inner.bottom());
            last = label_y;
            let (x, align) = if right { (pointer.x - 7.0, egui::Align2::RIGHT_CENTER) } else { (pointer.x + 7.0, egui::Align2::LEFT_CENTER) };
            let galley = painter.layout_no_wrap(series.text(v), strong(12.0), colour);
            let box_rect = align.anchor_size(Pos2::new(x, label_y), galley.size()).expand2(vec2(4.0, 1.0));
            painter.rect_filled(box_rect, CornerRadius::same(2), Color32::from_black_alpha(190));
            painter.galley(box_rect.min + vec2(4.0, 1.0), galley, colour);
        }
    }
}

/// The round moments to write along a graph's foot between `start` and `end` (ticks), at most `most`
/// of them: every half minute, minute, two, five, ten minutes and so on.
fn round_times(start: u64, end: u64, most: usize) -> Vec<u64> {
    let step = [30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14400].map(|s| s * 30).into_iter().find(|step| end.saturating_sub(start) / step <= most.max(1) as u64);
    let Some(step) = step else { return Vec::new() };
    (start / step + 1..).map(|k| k * step).take_while(|tick| *tick < end).collect()
}

/// A player's reading at `tick` (between two readings, on the line between them; none outside
/// their readings).
fn reading_at(readings: &[StatSample], tick: f32, series: Series) -> Option<f32> {
    let after = readings.iter().position(|s| s.tick as f32 >= tick)?;
    let b = &readings[after];
    if after == 0 {
        return (b.tick as f32 <= tick + 0.5).then(|| series.value(b));
    }
    let a = &readings[after - 1];
    let k = (tick - a.tick as f32) / (b.tick as f32 - a.tick as f32).max(1.0);
    Some(series.value(a) + (series.value(b) - series.value(a)) * k)
}

/// Player `i`'s figures as they stand now, as the battle's thirty-second readings take them
/// (none before the battle's first tick; the Commanders left out of the army's worth, as there).
fn now(game: &Game, i: usize) -> Option<StatSample> {
    let sim = &game.sim;
    let p = sim.players.get(i).filter(|_| sim.tick > 0)?;
    let army = sim
        .units()
        .filter(|u| u.owner as usize == i && !u.dead && u.is_complete())
        .map(|u| sim.unit_type(u))
        .filter(|t| t.locomotion != ta_sim::Locomotion::Static && !t.def.is_commander && t.weapons.iter().any(|w| w.is_some()))
        .fold(Fx::ZERO, |a, t| a + t.cost_metal + t.cost_energy / 60);
    Some(StatSample { tick: sim.tick, metal_income: p.economy.metal_income, energy_income: p.economy.energy_income, army_value: army, units: p.unit_count })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(tick: u64, units: u32) -> StatSample {
        StatSample { tick, metal_income: Fx::ZERO, energy_income: Fx::ZERO, army_value: Fx::ZERO, units }
    }

    #[test]
    fn a_reading_between_two_lies_on_the_line() {
        let r = [sample(0, 10), sample(900, 40)];
        assert_eq!(reading_at(&r, 450.0, Series::Units), Some(25.0));
        assert_eq!(reading_at(&r, 900.0, Series::Units), Some(40.0));
        assert_eq!(reading_at(&r, 0.0, Series::Units), Some(10.0));
        assert_eq!(reading_at(&r, 950.0, Series::Units), None);
        assert_eq!(clock(30 * 754), "12:34");
    }

    /// The times along a graph's foot are round, few enough to stand apart, and within it.
    #[test]
    fn the_times_along_the_foot_are_round() {
        let minutes = |a: u64, b: u64, most| round_times(a * 1800, b * 1800, most).into_iter().map(|t| t as f32 / 1800.0).collect::<Vec<_>>();
        assert_eq!(minutes(0, 3, 12), [0.5, 1.0, 1.5, 2.0, 2.5]);
        assert_eq!(minutes(0, 12, 10), [2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(minutes(0, 40, 10), [5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0]);
        assert!(round_times(0, 0, 10).is_empty());
        for end in [900, 20_000, 60_000, 400_000] {
            assert!(round_times(0, end, 8).len() <= 8, "{end}");
        }
    }

    /// An instrument says how its series moved in the last minute, once there is a minute of it.
    #[test]
    fn an_instrument_says_how_the_last_minute_went() {
        let r = [sample(0, 10), sample(900, 40), sample(1800, 40), sample(2700, 100)];
        assert_eq!(last_minute(&r, Series::Units), Some(60.0));
        assert_eq!(last_minute(&r[..3], Series::Units), Some(30.0));
        assert_eq!(last_minute(&r[..2], Series::Units), None);
        assert_eq!(last_minute(&[], Series::Units), None);
        assert_eq!((Series::Metal.figure(6.94), Series::Energy.figure(1412.3), Series::Units.figure(26.0)), ("+6.9".into(), "+1412".into(), "26".into()));
    }

    #[test]
    fn the_scale_steps_round() {
        assert_eq!(rounded_top(36_000.0), 40_000.0);
        assert_eq!(rounded_top(34.0), 40.0);
        assert_eq!(rounded_top(3.2), 4.0);
        assert_eq!(rounded_top(7_000.0), 8_000.0);
        assert_eq!(rounded_top(40_000.0), 40_000.0);
        assert_eq!(rounded_top(2_227.0), 2_400.0);
        assert_eq!(rounded_top(5.0), 8.0);
        assert!(rounded_top(0.0) >= 4.0);
    }
}
