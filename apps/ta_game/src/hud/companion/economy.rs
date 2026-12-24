//! The companion screen's economy: each store a gauge with the amount in it, what comes in and
//! what is spent beside it (as the top bar has them), its warning under it (STALLING across the
//! row in red); what spends the most now; the charts of the last three minutes or of the whole
//! battle; what is being built, and when each will be done.

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::metal;
use ta_vfs::Vfs;

use super::command::Census;
use super::layout::{Plate, Want};
use crate::game::Game;
use crate::hud::eta::Eta;
use crate::hud::{Hud, Store, StoreState};
use crate::hud_skin;
use crate::theme::*;

/// A caption's row; a store's two lines (the gauge, its warning under it); a chart at the least
/// and as tall as one is worth; a row of what spends the most; the row of what is being built.
const CAPTION: f32 = 24.0;
const STORE: f32 = 40.0;
const CHART_LEAST: f32 = 40.0;
const CHART_WHOLE: f32 = 80.0;
const CHART_MOST: f32 = 260.0;
const SPENDER: f32 = 22.0;
const SPENDERS: usize = 3;
const BUILDING: f32 = 48.0;

/// How much of the battle the charts show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Span {
    /// The last three minutes, a reading a second: income and spending.
    #[default]
    Minutes,
    /// The whole battle, a reading every thirty seconds: the income, ours and our allies'.
    Battle,
}

/// What the economy's plate would hold: its stores and charts, what spends the most, what is
/// being built. At the least its stores and small charts (short of room, the rest is left out).
pub(super) fn want(census: &Census) -> Want {
    let spenders = census.spenders.len().min(SPENDERS);
    let spend = if spenders > 0 { CAPTION + spenders as f32 * SPENDER + 4.0 } else { 0.0 };
    let built = if census.frames.is_empty() { 0.0 } else { CAPTION + BUILDING + 4.0 };
    let fixed = CAPTION + 2.0 * STORE + 6.0;
    Want::new(Plate::Economy, fixed + 2.0 * CHART_LEAST + 4.0, fixed + 2.0 * CHART_WHOLE + 4.0 + spend + built, true)
}

/// What the economy's plate shows in `room` (points under its stores) with `spenders` to list
/// and something being built or not: how many spenders, whether what is being built, and how
/// tall each chart. The charts first at their least, then what is being built, then the
/// spenders (as many as fit, three at the most), then the charts take the rest.
fn fit(room: f32, spenders: usize, building: bool) -> (usize, bool, f32) {
    let charts = 2.0 * CHART_LEAST + 4.0;
    let built = CAPTION + BUILDING + 4.0;
    let building = building && room >= charts + built;
    let left = room - charts - if building { built } else { 0.0 };
    let shown = if left >= CAPTION + SPENDER + 4.0 { (((left - CAPTION - 4.0) / SPENDER).floor() as usize).min(SPENDERS).min(spenders) } else { 0 };
    let spend = if shown > 0 { CAPTION + shown as f32 * SPENDER + 4.0 } else { 0.0 };
    let rest = room - spend - if building { built } else { 0.0 } - 4.0;
    (shown, building, (rest / 2.0).floor().clamp(CHART_LEAST.min(rest / 2.0).max(20.0), CHART_MOST))
}

/// The order spenders are listed in, the most first: by the store that is stalling (metal's
/// first), else by what they cost together (energy a sixtieth of metal, as the battle's
/// statistics weigh it).
pub(super) fn spending_order(metal_stalls: bool, energy_stalls: bool) -> impl Fn(&(f32, f32)) -> f32 {
    move |&(metal, energy)| {
        if metal_stalls {
            metal
        } else if energy_stalls {
            energy
        } else {
            metal + energy / 60.0
        }
    }
}

impl Hud {
    /// The economy's plate (see the module's notes); `span` the charts' (a click on the caption's
    /// switch changes it), `census` what the page found among the units this tick.
    pub(super) fn companion_economy(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, span: &mut Span, census: &Census) {
        super::caption_with(ui, n("ECONOMY"), |ui| {
            for (choice, label, tip) in [(Span::Battle, n("BATTLE"), n("The whole battle: income, a reading every thirty seconds")), (Span::Minutes, n("3 MIN"), n("The last three minutes: income and spending"))] {
                if super::chip(ui, label, *span == choice).on_hover_text(t(tip)).clicked() {
                    *span = choice;
                }
            }
            // (Watching: whose figures these are.)
            super::super::companion_watch::whose_mark(ui, game);
        });
        let owner = game.hud_player();
        let Some(p) = game.sim.players.get(owner as usize) else { return };
        let e = &p.economy;
        let rationed = e.build_factor < ta_sim::Fx::from_ratio(97, 100);
        let time = ui.input(|i| i.time);
        let metal = self.stalls.hold(0, Store::of(e.metal, e.metal_capacity, e.metal_income, e.metal_expense, e.metal_wanted, rationed), time);
        let energy = self.stalls.hold(1, Store::of(e.energy, e.energy_capacity, e.energy_income, e.energy_expense, e.energy_wanted, rationed), time);
        stores(ui, [(n("METAL"), &metal, pal().metal_bar), (n("ENERGY"), &energy, pal().energy_bar)], time);
        ui.add_space(6.0);
        // What is left: the charts take what the spenders and what is being built leave them.
        let order = spending_order(metal.state == StoreState::Stalling, energy.state == StoreState::Stalling);
        let mut spenders: Vec<&super::command::Spender> = census.spenders.iter().collect();
        spenders.sort_by(|a, b| order(&(b.metal, b.energy)).total_cmp(&order(&(a.metal, a.energy))).then(a.kind.cmp(&b.kind)));
        let (shown, building, chart) = fit(ui.available_height(), spenders.len(), !census.frames.is_empty());
        match *span {
            Span::Minutes => {
                self.minutes_chart(ui, n("METAL"), pal().metal_bar, 0, chart);
                ui.add_space(4.0);
                self.minutes_chart(ui, n("ENERGY"), pal().energy_bar, 2, chart);
            }
            Span::Battle => {
                battle_chart(ui, game, n("METAL"), pal().metal_bar, Resource::Metal, chart);
                ui.add_space(4.0);
                battle_chart(ui, game, n("ENERGY"), pal().energy_bar, Resource::Energy, chart);
            }
        }
        if shown > 0 {
            ui.add_space(4.0);
            super::caption_with(ui, n("SPENDING MOST"), |_| {});
            for s in spenders.iter().take(shown) {
                self.spender_row(ui, vfs, game, s);
            }
        }
        if building {
            ui.add_space(4.0);
            self.building(ui, vfs, game, census);
        }
    }

    /// One kind of unit among those spending the most: its picture, its name and how many, and
    /// what they spend a second together.
    fn spender_row(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &Game, s: &super::command::Spender) {
        let ctx = ui.ctx().clone();
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SPENDER), Sense::hover());
        let pic = self.unit_pic(&ctx, vfs, game, s.kind, 18.0);
        let p = ui.painter();
        let tile = Rect::from_center_size(pos2(rect.left() + 10.0, rect.center().y), vec2(18.0, 18.0));
        match pic {
            Some(pic) => pic.paint(p, tile, Color32::WHITE),
            None => {
                p.rect_filled(tile, 0.0, pal().inset);
            }
        }
        // The figures at the right, as wide as they are; the name in the room they leave.
        let metal = p.layout_no_wrap(if s.metal >= 0.05 { format!("−{:.1}", s.metal) } else { String::new() }, value(11.5), pal().metal_bar);
        let energy = p.layout_no_wrap(if s.energy >= 0.05 { format!("−{:.0}", s.energy) } else { String::new() }, value(11.5), pal().energy_bar);
        let energy_x = rect.right() - energy.size().x.max(34.0);
        let metal_x = energy_x - 8.0 - metal.size().x.max(36.0);
        p.galley(pos2(rect.right() - energy.size().x, rect.center().y - energy.size().y / 2.0), energy, pal().energy_bar);
        p.galley(pos2(energy_x - 8.0 - metal.size().x, rect.center().y - metal.size().y / 2.0), metal, pal().metal_bar);
        let label = crate::chat::unit_label(&game.sim, s.kind);
        let name = if s.count > 1 { tf("{name} ×{n}", &[("name", &label), ("n", &s.count)]) } else { label.clone() };
        let galley = super::one_line(p, name, body(12.0), pal().text, (metal_x - 6.0 - (tile.right() + 6.0)).max(20.0));
        p.galley(pos2(tile.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, pal().text);
        response.on_hover_text(tf("{name}: spending {metal} metal and {energy} energy a second, together", &[("name", &label), ("metal", &format!("{:.1}", s.metal)), ("energy", &format!("{:.1}", s.energy))]));
    }

    /// A resource's income (filled) and spending (a red line) over the last three minutes, a
    /// reading a second (from the battle's records before the page was opened: their income, no
    /// spending), in a well `height` tall: its name at the top left, the chart's top at the right.
    fn minutes_chart(&self, ui: &mut egui::Ui, label: &str, colour: Color32, index: usize, height: f32) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let (readings, span) = self.trend.readings();
        let top = nice_top(readings.iter().map(|(_, s)| if s[index + 1].is_finite() { s[index].max(s[index + 1]) } else { s[index] }).fold(1.0f32, f32::max) * 1.1);
        let inner = chart_well(ui, rect, label, colour, &format!("{}/s", short(top)));
        let x = |t: f32| inner.left() + inner.width() * t / span.max(1.0);
        let y = |v: f32| inner.bottom() - inner.height() * (v / top).clamp(0.0, 1.0);
        let made: Vec<Pos2> = readings.iter().map(|(t, s)| pos2(x(*t), y(s[index]))).collect();
        filled_line(ui.painter(), &made, inner.bottom(), colour);
        // (Spending, where it was read: not over the seconds before the page was opened.)
        let mut run: Vec<Pos2> = Vec::new();
        for (t, s) in &readings {
            if s[index + 1].is_finite() {
                run.push(pos2(x(*t), y(s[index + 1])));
            } else if run.len() > 1 {
                ui.painter().add(egui::Shape::line(std::mem::take(&mut run), Stroke::new(1.2, pal().bad)));
            } else {
                run.clear();
            }
        }
        if run.len() > 1 {
            ui.painter().add(egui::Shape::line(run, Stroke::new(1.2, pal().bad)));
        }
        response.on_hover_text(t("The last three minutes: income filled, spending in red (from when this screen was opened)."));
    }

    /// What is being built, the nearest done first: a picture each with how far along it is and
    /// under it the time it will take at the pace it goes (`--:--`, red, where it goes nowhere: a
    /// store run dry), as many as fit in a row; a click selects those building it and looks.
    fn building(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, census: &Census) {
        let ctx = ui.ctx().clone();
        let count = census.frames.len();
        super::caption_with(ui, n("UNDER CONSTRUCTION"), |ui| {
            ui.label(RichText::new(count.to_string()).font(strong(11.0)).color(pal().steel));
        });
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), BUILDING - 4.0), Sense::hover());
        let size = 30.0;
        let step = size + 6.0;
        let fit = ((row.width() + 6.0) / step).floor().max(1.0) as usize;
        let shown = if count > fit { fit.saturating_sub(1).max(1) } else { count };
        let clock = ctx.input(|i| i.time) as f32;
        let mut chosen = None;
        for (k, f) in census.frames.iter().take(shown).enumerate() {
            let tile = Rect::from_min_size(pos2(row.left() + k as f32 * step, row.top()), vec2(size, size));
            let response = ui.interact(tile, ui.id().with(("building", f.id)), Sense::click());
            let pic = self.unit_pic(&ctx, vfs, game, f.kind, size);
            let p = ui.painter();
            match pic {
                Some(pic) => pic.paint(p, tile, Color32::WHITE),
                None => {
                    p.rect_filled(tile, 0.0, pal().inset);
                }
            }
            p.add(crate::hud::pic_frame(tile, response.hovered()));
            let bar = Rect::from_min_max(pos2(tile.left() + 1.0, tile.bottom() - 4.0), pos2(tile.right() - 1.0, tile.bottom() - 1.0));
            p.rect_filled(bar, CornerRadius::ZERO, Color32::from_black_alpha(180));
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f.done, bar.height())), CornerRadius::ZERO, pal().good);
            let (time, tone) = match self.etas.of(f.id, game.sim.tick, f.done, f.pace, clock) {
                Some(Eta::Left(seconds, _)) => (crate::hud::eta::clock_text(seconds), pal().text),
                Some(Eta::Stalled(_)) => ("--:--".to_string(), pal().bad),
                None => (String::new(), pal().steel),
            };
            p.text(pos2(tile.center().x, tile.bottom() + 1.0), Align2::CENTER_TOP, time, value(9.5), tone);
            let label = crate::chat::unit_label(&game.sim, f.kind);
            let pct = format!("{:.0}", (f.done * 100.0).floor());
            if response.on_hover_text(tf("{name}: {pct}% built. Click to select those building it and look at it", &[("name", &label), ("pct", &pct)])).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chosen = Some(f.id);
            }
        }
        if count > shown {
            ui.painter().text(pos2(row.left() + shown as f32 * step + 2.0, row.top() + size / 2.0), Align2::LEFT_CENTER, format!("+{}", count - shown), strong(12.0), pal().text);
        }
        if let Some(id) = chosen.filter(|_| !game.spectator) {
            let owner = game.hud_player();
            let builders: Vec<ta_sim::UnitId> = game.sim.units().filter(|u| u.owner == owner && u.build.is_some_and(|b| b.target == id)).map(|u| u.id).collect();
            game.selection = if builders.is_empty() { vec![id] } else { builders };
            game.focus_request = game.sim.unit(id).map(|u| glam::Vec3::from_array(u.pos.to_f32()));
        }
    }
}

/// Metal or energy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Resource {
    Metal,
    Energy,
}

/// A resource's income over the whole battle, a reading every thirty seconds and the one now: the
/// player's filled, their allies' as lines in their colours.
fn battle_chart(ui: &mut egui::Ui, game: &Game, label: &str, colour: Color32, resource: Resource, height: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let me = game.hud_player();
    let value = |s: &ta_sim::StatSample| if resource == Resource::Metal { s.metal_income.to_f32() } else { s.energy_income.to_f32() };
    let now = |p: &ta_sim::Player| {
        let income = if resource == Resource::Metal { p.economy.metal_income } else { p.economy.energy_income };
        (game.sim.tick, income.to_f32())
    };
    // (Ours, then our allies', who the battle lets us look into.)
    let players: Vec<&ta_sim::Player> = game.sim.players.iter().filter(|p| p.index == me || !game.spectator && game.sim.allied(p.index, me) && game.may_inspect(p.index)).collect();
    let lines: Vec<(u8, Vec<(u64, f32)>)> = players.iter().map(|p| (p.index, p.stats.history.iter().map(|s| (s.tick, value(s))).chain(std::iter::once(now(p))).collect())).collect();
    let end = game.sim.tick.max(1) as f32;
    let top = nice_top(lines.iter().flat_map(|(_, l)| l.iter().map(|(_, v)| *v)).fold(1.0f32, f32::max) * 1.1);
    let inner = chart_well(ui, rect, label, colour, &format!("{}/s", short(top)));
    let at = |tick: u64, v: f32| pos2(inner.left() + inner.width() * tick as f32 / end, inner.bottom() - inner.height() * (v / top).clamp(0.0, 1.0));
    for (player, line) in lines.iter().rev() {
        let points: Vec<Pos2> = std::iter::once(at(0, line.first().map_or(0.0, |l| l.1))).chain(line.iter().map(|&(t, v)| at(t, v))).collect();
        if *player == me {
            filled_line(ui.painter(), &points, inner.bottom(), colour);
        } else if let Some(p) = game.sim.players.get(*player as usize) {
            ui.painter().add(egui::Shape::line(points, Stroke::new(1.3, crate::palette::team_color(p.color))));
        }
    }
    // The battle's time along the foot: its start and now.
    ui.painter().text(pos2(inner.right(), inner.bottom() - 2.0), Align2::RIGHT_BOTTOM, super::clock(game.sim.tick), crate::theme::value(9.5), pal().steel);
    response.on_hover_text(t("The whole battle: income, a reading every thirty seconds; your allies' in their colours. (What was spent is not recorded.)"));
}

/// A chart's well at `rect`: lines at its quarters, its name at the top left and `top` (its
/// scale) at the top right. Returns where the chart goes: under those, or, readings keeping a tenth
/// under the top ([`nice_top`]), a tenth of itself higher, so that no line runs through a word.
fn chart_well(ui: &egui::Ui, rect: Rect, label: &str, colour: Color32, top: &str) -> Rect {
    let name = ta_ui::widgets::galley(ui, ta_ui::widgets::caption(label).font(strong(10.0)).color(colour));
    let scale = ui.painter().layout_no_wrap(top.to_string(), strong(9.5), pal().steel);
    let p = ui.painter();
    p.add(metal::well(rect, pal().inset));
    let words = rect.top() + 3.0 + name.size().y.max(scale.size().y);
    let inner = Rect::from_min_max(pos2(rect.left() + 3.0, words - (rect.bottom() - 3.0 - words).max(0.0) * 0.1), rect.max - vec2(3.0, 3.0));
    for k in 1..4 {
        p.hline(inner.x_range(), (inner.top() + inner.height() * k as f32 / 4.0).round() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(9)));
    }
    p.galley(rect.left_top() + vec2(6.0, 3.0), name, colour);
    p.galley(pos2(rect.right() - 6.0 - scale.size().x, rect.top() + 3.0), scale, pal().steel);
    inner
}

/// A line of readings, filled down to `bottom` in a shade of its colour.
fn filled_line(painter: &egui::Painter, points: &[Pos2], bottom: f32, colour: Color32) {
    let mut fill = egui::Mesh::default();
    let shade = colour.gamma_multiply(0.22);
    for (i, p) in points.iter().enumerate() {
        fill.colored_vertex(*p, shade);
        fill.colored_vertex(pos2(p.x, bottom), shade);
        if i > 0 {
            let k = 2 * i as u32;
            fill.add_triangle(k - 2, k - 1, k);
            fill.add_triangle(k - 1, k + 1, k);
        }
    }
    painter.add(egui::Shape::mesh(fill));
    painter.add(egui::Shape::line(points.to_vec(), Stroke::new(1.5, colour)));
}

/// A chart's top: the next round figure (1, 2 or 5 times a power of ten) at or above `v`.
fn nice_top(v: f32) -> f32 {
    let v = v.max(1.0);
    let power = 10f32.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * power).find(|&s| s >= v * 0.999).unwrap_or(10.0 * power)
}

/// 950, 1.2k, 12k.
fn short(v: f32) -> String {
    if v >= 10_000.0 {
        format!("{:.0}k", v / 1000.0)
    } else if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

/// The two stores, metal over energy, each in two lines: its name, its gauge with the amount in
/// it, what comes in and what is spent (as the top bar has them); under the gauge its warning.
/// Laid out across the width there is, measured first: the names in a column as wide as the
/// longer, the figures in columns as wide as the widest, the gauges the rest (so that nothing
/// runs past the plate's edge, in any language).
fn stores(ui: &mut egui::Ui, rows: [(&str, &Store, Color32); 2], time: f64) {
    let width = ui.available_width();
    let painter = ui.painter().clone();
    let names: Vec<std::sync::Arc<egui::Galley>> = rows.iter().map(|(name, _, colour)| ta_ui::widgets::galley(ui, ta_ui::widgets::caption(name).color(*colour))).collect();
    let income = |s: &Store| format!("+{:.1}", s.income);
    let spending = |s: &Store| if s.wanted > 0.05 { format!("−{:.1}", s.wanted) } else { "0.0".to_string() };
    let figure = |text: String| painter.layout_no_wrap(text, value(12.5), Color32::WHITE).size().x;
    let floor = figure("+00.0".to_string());
    let name_w = names.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let income_w = rows.iter().map(|(_, s, _)| figure(income(s))).fold(floor, f32::max);
    let spending_w = rows.iter().map(|(_, s, _)| figure(spending(s))).fold(floor, f32::max);
    let gauge_w = (width - name_w - income_w - spending_w - 3.0 * 8.0).max(30.0);
    for ((_, s, colour), name) in rows.iter().zip(names) {
        let (rect, response) = ui.allocate_exact_size(vec2(width, STORE - 2.0), Sense::hover());
        let p = ui.painter();
        let line = rect.top() + 11.0;
        let stalling = s.state == StoreState::Stalling;
        let pulse = (0.55 + 0.45 * (time * 5.0).sin()) as f32;
        if stalling {
            // (A store run dry while it is spent: the whole row in red, for a glance, and a little beside it:
            // its name and its last figure begin and end with the row.)
            let round = rect.expand2(vec2(5.0, 0.0));
            p.rect_filled(round, 0.0, Color32::from_rgba_unmultiplied(120, 24, 16, 90));
            p.rect_stroke(round, 0.0, Stroke::new(1.5, pal().bad.gamma_multiply(pulse)), StrokeKind::Inside);
            ui.ctx().request_repaint();
        }
        p.galley(pos2(rect.left() + 2.0, line - name.size().y / 2.0), name, *colour);
        let gauge = Rect::from_min_size(pos2(rect.left() + name_w + 8.0, line - 8.0), vec2(gauge_w, 16.0));
        let frac = if s.capacity > 0.0 { (s.amount / s.capacity).clamp(0.0, 1.0) } else { 0.0 };
        p.add(hud_skin::gauge(gauge, frac, *colour, 4));
        let amount = ta_ui::widgets::galley(ui, RichText::new(format!("{:.0}", s.amount)).font(value(12.0)));
        metal::slab_text(ui.painter(), gauge.center(), amount, pal().text_bright, false);
        let p = ui.painter();
        // What comes in, and what goes out: the one that wins in its colour (as the top bar).
        let short = s.income < s.wanted - 0.05;
        let income_x = gauge.right() + 8.0 + income_w;
        p.text(pos2(income_x, line), Align2::RIGHT_CENTER, income(s), value(12.5), if s.income > 0.05 { pal().good } else { pal().steel });
        let spend = match s.state {
            StoreState::Stalling => pal().bad,
            StoreState::Draining(secs) if secs < 20 => pal().bad,
            _ if short => caution(),
            _ => pal().steel,
        };
        p.text(pos2(rect.right() - 2.0, line), Align2::RIGHT_CENTER, spending(s), value(12.5), spend);
        // Its warning under the gauge, as large as fits there.
        let warning = match s.state {
            StoreState::Stalling => Some((t("STALLING").to_string(), pal().bad)),
            StoreState::Full => Some((t("FULL").to_string(), pal().steel)),
            StoreState::Draining(secs) if secs < 20 => Some((tf("EMPTY IN {secs} S", &[("secs", &secs)]), pal().bad)),
            _ => None,
        };
        if let Some((text, tone)) = warning {
            let size = if stalling { 12.5 } else { 10.5 };
            let galley = ta_ui::widgets::fitted_galley(ui, |size| RichText::new(text.clone()).font(strong(size)).color(tone), size, gauge.width(), 0.7);
            ui.painter().with_clip_rect(rect).galley(pos2(gauge.left(), gauge.bottom() + 2.0), galley, tone);
        }
        response.on_hover_text(s.tip());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What spends the most: by the store run dry (metal's first), else by what it all costs.
    #[test]
    fn the_spenders_go_by_the_store_that_stalls() {
        let factory = (12.0, 120.0);
        let maker = (0.0, 600.0);
        let by = |metal, energy| {
            let order = spending_order(metal, energy);
            if order(&factory) > order(&maker) { "factory" } else { "maker" }
        };
        assert_eq!(by(true, false), "factory", "metal dry: what spends metal");
        assert_eq!(by(false, true), "maker", "energy dry: what spends energy");
        assert_eq!(by(true, true), "factory", "both: metal's first");
        assert_eq!(by(false, false), "factory", "12 metal and 120 energy cost more than 600 energy");
    }

    /// Short of room the plate keeps its charts and leaves out the rest, what is being built
    /// before the spenders; with room, all of it and the charts larger.
    #[test]
    fn the_economy_leaves_out_what_does_not_fit() {
        let (spenders, building, chart) = fit(500.0, 5, true);
        assert_eq!((spenders, building), (3, true));
        assert!(chart > CHART_WHOLE, "{chart}");
        let (spenders, building, chart) = fit(2.0 * CHART_LEAST + 4.0 + CAPTION + BUILDING + 4.0, 5, true);
        assert_eq!((spenders, building, chart), (0, true, CHART_LEAST));
        let (spenders, building, chart) = fit(2.0 * CHART_LEAST + 10.0, 5, true);
        assert_eq!((spenders, building), (0, false));
        assert!(chart >= CHART_LEAST - 4.0, "{chart}");
        assert_eq!(fit(500.0, 0, false).0, 0);
    }

    #[test]
    fn a_chart_tops_out_at_a_round_figure() {
        assert_eq!(nice_top(0.3), 1.0);
        assert_eq!(nice_top(37.0), 50.0);
        assert_eq!(nice_top(120.0), 200.0);
        assert_eq!(nice_top(1000.0), 1000.0);
        assert_eq!(short(950.0), "950");
        assert_eq!(short(1250.0), "1.2k");
        assert_eq!(short(25_000.0), "25k");
    }
}
