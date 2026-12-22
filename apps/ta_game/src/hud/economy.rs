//! The economy in the modern HUD's top bar: metal and energy, each a gauge of what is stored
//! with the amount on it and what it holds at the most (or, in its place, a warning when the store
//! runs dry or overflows), what comes in and what is spent and, where the bar has the room, the last
//! three minutes as a sparkline. A click on either opens the economy's panel under the bar: the
//! charts large, what is being built, and the battle's tally (see [`Hud::economy_panel`]).

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2 as EVec2};
use ta_sim::Fx;
use ta_ui::i18n::{n, t, tf};
use ta_ui::metal;
use ta_vfs::Vfs;

use super::top_bar::Tier;
use super::{Hud, Store, StoreState};
use crate::game::Game;
use crate::hud_skin;
use crate::theme::*;

/// A resource's last minutes for its sparkline: the readings of `EconomyTrend::readings`, the
/// time they span, and which resource (0 metal, 2 energy: the income's index).
struct Spark<'a> {
    readings: &'a [(f32, [f32; 4])],
    span: f32,
    index: usize,
}

/// How wide a store's gauge is in `tier`: with room for its warning beside the amount from
/// [`Tier::Narrow`] on, in the language in use.
fn gauge_width(ui: &egui::Ui, tier: Tier) -> f32 {
    let least = match tier {
        Tier::Wide => 150.0,
        Tier::Medium => 140.0,
        Tier::Narrow => 120.0,
        Tier::Tight => 104.0,
        Tier::Least | Tier::Bare => 84.0,
    };
    if tier < Tier::Narrow {
        return least;
    }
    let amount = 4.0 * ta_ui::widgets::figure_width(ui.painter(), &strong(12.5));
    least.max(8.0 + amount + 5.0 + warning_width(ui) + 3.0)
}

/// How wide a readout is in `tier`, `figures` the places of its income and its spending.
pub(super) fn readout_width(ui: &egui::Ui, name: &str, figures: &[f32; 2], tier: Tier) -> f32 {
    let caption = if tier == Tier::Bare { 0.0 } else { ta_ui::widgets::galley(ui, ta_ui::widgets::caption(name)).size().x + PART_GAP };
    caption + gauge_width(ui, tier) + PART_GAP + figures[0] + PART_GAP + figures[1] + if tier == Tier::Wide { PART_GAP + SPARK } else { 0.0 }
}

/// The gap between a readout's parts, and how wide its sparkline is.
const PART_GAP: f32 = 7.0;
const SPARK: f32 = 64.0;

/// A resource in its place on the bar: its caption, its store as a gauge, what comes in (green) and
/// what is spent (red when the store will not stand it), and the sparkline when `spark` is. The
/// gauge has the amount at its foot and what it holds at its head, as a scale has; in trouble (dry,
/// about to be, or overflowing) the word for it stands there instead.
#[allow(clippy::too_many_arguments)]
fn readout(ui: &egui::Ui, place: Rect, name: &'static str, s: &Store, color: Color32, spark: Option<&Spark>, tier: Tier, time: f64, widths: &[f32; 2]) {
    let painter = ui.painter();
    let y = place.center().y;
    let mut x = place.left();
    // (Where the bar has no room for its name its gauge's colour says which it is, and its tip.)
    if tier > Tier::Bare {
        let caption = ta_ui::widgets::galley(ui, ta_ui::widgets::caption(name).color(color));
        x += caption.size().x + PART_GAP;
        painter.galley(Pos2::new(place.left(), y - caption.size().y / 2.0), caption, color);
    }
    let gauge = Rect::from_center_size(Pos2::new(x + gauge_width(ui, tier) / 2.0, y), EVec2::new(gauge_width(ui, tier), 18.0));
    let frac = if s.capacity > 0.0 { (s.amount / s.capacity).clamp(0.0, 1.0) } else { 0.0 };
    // Recessed, marked in quarters; a stalling store's is ringed in red.
    painter.add(hud_skin::gauge(gauge, frac, color, 4));
    if s.state == StoreState::Stalling {
        let pulse = if ta_ui::motion::still(ui.ctx()) || ta_ui::motion::reduced_flashes(ui.ctx()) { 0.8 } else { (0.55 + 0.45 * (time * 5.0).sin()) as f32 };
        painter.rect_stroke(gauge.expand(1.5), CornerRadius::same(2), Stroke::new(1.5, pal().bad.gamma_multiply(pulse)), egui::StrokeKind::Outside);
        ui.ctx().request_repaint();
    }
    let amount = ta_ui::widgets::galley(ui, RichText::new(format!("{:.0}", s.amount)).font(strong(12.5)));
    let amount_end = gauge.left() + 8.0 + amount.size().x;
    let warning = match s.state {
        StoreState::Stalling => Some((t(n("STALLING")).to_string(), pal().bad)),
        StoreState::Full => Some((t(n("FULL")).to_string(), pal().text)),
        StoreState::Draining(secs) if secs < 20 => Some((tf("EMPTY IN {secs} S", &[("secs", &secs)]), pal().bad)),
        _ => None,
    };
    // (In smaller letters where a language's do not fit the least gauges: a full store's beside its
    // amount, which is what counts then, and not at all where that leaves it no room, for the gauge is
    // seen to be full.)
    let warning = warning.and_then(|(words, ink)| {
        let full = s.state == StoreState::Full;
        let most = if full { gauge.right() - 15.0 - amount_end } else { gauge.width() - 14.0 };
        let whole = ta_ui::widgets::galley(ui, warning_text(&words));
        if whole.size().x <= most {
            return Some((whole, ink));
        }
        let size = 10.5 * most / whole.size().x;
        (size >= 7.0 || !full).then(|| (ta_ui::widgets::galley(ui, RichText::new(words).font(strong(size.max(7.0)))), ink))
    });
    let mut room = gauge.right() - 5.0;
    match warning {
        Some((words, ink)) => {
            let sign = Rect::from_min_max(Pos2::new((gauge.right() - 3.0 - words.size().x - 9.0).max(gauge.left() + 3.0), gauge.top() + 2.0), Pos2::new(gauge.right() - 2.0, gauge.bottom() - 2.0));
            let ground = if ink == pal().bad { Color32::from_rgb(66, 14, 10) } else { Color32::from_rgb(24, 23, 20) };
            painter.rect_filled(sign, 1.0, ground);
            painter.rect_stroke(sign, 1.0, Stroke::new(1.0, ink.gamma_multiply(0.45)), egui::StrokeKind::Inside);
            painter.with_clip_rect(sign.intersect(painter.clip_rect())).galley(sign.center() - words.size() / 2.0, words, ink);
            room = sign.left() - 3.0;
        }
        None => {
            // (Outlined as the amount is, so that it reads on the store's colour, on the empty well
            // and across the end of the one in the other; smaller, and a little quieter.)
            let holds = ta_ui::widgets::galley(ui, RichText::new(format!("{:.0}", s.capacity)).font(strong(11.0)));
            if s.capacity > 0.0 && amount_end + 10.0 + holds.size().x < room {
                let at = Pos2::new(room - 2.0 - holds.size().x / 2.0, y);
                for dy in [-1.0, 1.0] {
                    painter.galley_with_override_text_color((at - holds.size() / 2.0 + EVec2::new(-1.0, dy)).round(), holds.clone(), Color32::from_black_alpha(150));
                }
                metal::slab_text(painter, at, holds, true, pal().text.lerp_to_gamma(pal().text_bright, 0.35), false);
            }
        }
    }
    // (With no room beside its warning, in the least gauges, the amount leaves it to the warning.)
    if amount_end <= room {
        metal::slab_text(painter, Pos2::new(gauge.left() + 8.0 + amount.size().x / 2.0, y), amount, true, pal().text_bright, false);
    }
    x = gauge.right() + PART_GAP;
    // What comes in, and what goes out: the one that wins in its colour, their signs always in one place.
    let short = s.income < s.wanted - 0.05;
    let spend = match s.state {
        StoreState::Stalling => pal().bad,
        StoreState::Draining(secs) if secs < 20 => pal().bad,
        _ if short => pal().accent_bright,
        _ => pal().steel,
    };
    let [earned, spent] = figures(s);
    for (words, ink, width) in [(earned, if s.income > 0.05 { pal().good } else { pal().steel }, widths[0]), (spent, spend, widths[1])] {
        let words = ta_ui::widgets::galley(ui, RichText::new(words).font(strong(12.0)));
        painter.galley(Pos2::new(x, y - words.size().y / 2.0), words, ink);
        x += width + PART_GAP;
    }
    if let Some(spark) = spark {
        sparkline(painter, Rect::from_center_size(Pos2::new(x + SPARK / 2.0, y), EVec2::new(SPARK, 18.0)), spark, color);
    }
}

/// A store's income and its spending as written.
fn figures(s: &Store) -> [String; 2] {
    [format!("+{:.1}", s.income), if s.wanted > 0.05 { format!("-{:.1}", s.wanted) } else { "0.0".to_string() }]
}

/// The rate a readout shows for `rate`, the figure `id` of `of`'s: the one it has while that only
/// trembles about it, and `rate` itself once it is further off, has stood still for half a second, or
/// is nothing. (What a lab takes differs by a hair from tick to tick: at a rounding's edge its
/// spending flicked between "-3.6" and "-3.7" all the while.)
fn settled(ctx: &egui::Context, id: egui::Id, of: u64, rate: f32) -> f32 {
    const TREMBLE: f32 = 0.08;
    let now = ctx.input(|i| i.time);
    // (Whose it is, the rate shown, the last one read and since when it has been that.)
    let was = ctx.data(|d| d.get_temp::<(u64, f32, f32, f64)>(id)).filter(|(whose, ..)| *whose == of);
    let since = was.filter(|(_, _, last, _)| *last == rate).map_or(now, |(.., since)| since);
    let shown = was.map(|(_, shown, ..)| shown).filter(|shown| rate != 0.0 && (rate - shown).abs() < TREMBLE && now - since < 0.5).unwrap_or(rate);
    ctx.data_mut(|d| d.insert_temp(id, (of, shown, rate, since)));
    shown
}

/// The places of a store's income and spending: as wide as a figure of hundreds to begin with, and
/// as the widest shown since (a place only grows). Drawn as wide as each figure, the readouts
/// shifted along with every change of a digit: metal makers switched on and off by the energy as it
/// came and went flipped the spending between "0.0" and "-12.5" many times a second, and all to
/// the right of it jittered.
pub(super) fn figure_places(ui: &egui::Ui, s: &Store, widths: &mut [f32; 2]) {
    let takes = |words: &str| ta_ui::widgets::galley(ui, RichText::new(words).font(strong(12.0))).size().x;
    let least = takes("-888.8");
    for (width, words) in widths.iter_mut().zip(figures(s)) {
        *width = width.max(least).max(takes(&words));
    }
}

/// A warning's lettering.
fn warning_text(words: &str) -> RichText {
    RichText::new(words).font(strong(10.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.6))
}

/// How wide a store's warning is at the most (in the player's language), on its sign.
fn warning_width(ui: &egui::Ui) -> f32 {
    let words = [t(n("STALLING")).to_string(), t(n("FULL")).to_string(), tf("EMPTY IN {secs} S", &[("secs", &19)])];
    words.iter().map(|w| ta_ui::widgets::galley(ui, warning_text(w)).size().x + 9.0).fold(0.0, f32::max)
}

/// The income (filled) and the spending (a red line) over the last three minutes, small, in a
/// recessed well: what the economy's chart shows, to see at a glance which way it is going.
fn sparkline(painter: &egui::Painter, rect: Rect, spark: &Spark, color: Color32) {
    painter.add(metal::well(rect, pal().inset));
    let inner = rect.shrink(2.5);
    let (i, o) = (spark.index, spark.index + 1);
    let top = spark.readings.iter().map(|(_, s)| s[i].max(s[o])).fold(1.0f32, f32::max) * 1.15;
    let x = |t: f32| inner.left() + inner.width() * t / spark.span.max(1.0);
    let y = |v: f32| inner.bottom() - inner.height() * (v / top).clamp(0.0, 1.0);
    let made: Vec<Pos2> = spark.readings.iter().map(|(t, s)| Pos2::new(x(*t), y(s[i]))).collect();
    let mut fill = egui::Mesh::default();
    let shade = color.gamma_multiply(0.25);
    for (k, p) in made.iter().enumerate() {
        fill.colored_vertex(*p, shade);
        fill.colored_vertex(Pos2::new(p.x, inner.bottom()), shade);
        if k > 0 {
            let v = 2 * k as u32;
            fill.add_triangle(v - 2, v - 1, v);
            fill.add_triangle(v - 1, v + 1, v);
        }
    }
    painter.add(egui::Shape::mesh(fill));
    painter.add(egui::Shape::line(made, Stroke::new(1.2, color)));
    let spent: Vec<Pos2> = spark.readings.iter().map(|(t, s)| Pos2::new(x(*t), y(s[o]))).collect();
    painter.add(egui::Shape::line(spent, Stroke::new(1.0, pal().bad)));
}

impl Hud {
    /// The battle's stores of metal and energy as the top bar reads them now (a stall's warning
    /// held a moment, [`super::StallHold`]).
    pub(super) fn stores(&mut self, game: &Game, time: f64) -> [Store; 2] {
        let e = &game.sim.players[game.hud_player() as usize].economy;
        let rationed = e.build_factor < Fx::from_ratio(97, 100);
        [
            self.stalls.hold(0, Store::of(e.metal, e.metal_capacity, e.metal_income, e.metal_expense, e.metal_wanted, rationed), time),
            self.stalls.hold(1, Store::of(e.energy, e.energy_capacity, e.energy_income, e.energy_expense, e.energy_wanted, rationed), time),
        ]
    }

    /// The top bar's economy: `player`'s metal and energy, each in its place, a click on either
    /// opening the economy's panel.
    pub(super) fn economy_readout(&mut self, ui: &egui::Ui, player: u8, places: [Rect; 2], stores: &[Store; 2], tier: Tier, time: f64) {
        let (readings, span) = if tier == Tier::Wide { self.trend.readings() } else { (Vec::new(), 1.0) };
        self.economy_rect = Some(places[0].union(places[1]));
        // (Its figures count to where they are rather than jump: a wreck reclaimed, a plant finished.)
        let counted = |id: &str, s: &Store| {
            let figure = |part: &str, value: f32, near: f32| super::chase(ui.ctx(), egui::Id::new(("economy_figure", id, part)), u64::from(player), value, near);
            let rate = |part: &str, value: f32| figure(part, settled(ui.ctx(), egui::Id::new(("economy_rate", id, part)), u64::from(player), value), 0.05);
            Store { amount: figure("amount", s.amount, 0.5), income: rate("income", s.income), wanted: rate("wanted", s.wanted), ..*s }
        };
        for (k, (id, name, color)) in [("metal", n("METAL"), pal().metal_bar), ("energy", n("ENERGY"), pal().energy_bar)].into_iter().enumerate() {
            let spark = (tier == Tier::Wide).then_some(Spark { readings: &readings, span, index: 2 * k });
            readout(ui, places[k], name, &counted(id, &stores[k]), color, spark.as_ref(), tier, time, &self.figure_widths[k]);
            let resp = ui.interact(places[k], egui::Id::new(("economy_readout", id)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.economy_open = !self.economy_open;
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            }
            resp.on_hover_text(format!("{}\n{}", stores[k].tip(), t("Click for the economy's charts")));
        }
    }

    /// The economy's panel under the top bar, while it is open (a click on the readout opens and
    /// closes it, a click anywhere else closes it): the charts of metal and energy over the last
    /// three minutes, what is being built, and the battle's tally.
    pub(super) fn economy_panel(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &mut Game) {
        let Some(readout) = self.economy_rect.filter(|_| self.economy_open) else { return };
        let screen = ctx.content_rect();
        // (Taller with frames under construction to list.)
        let owner = game.hud_player();
        let building = game.sim.units().any(|u| u.owner == owner && !u.dead && !u.is_complete());
        let size = EVec2::new(392.0, if building { 262.0 } else { 196.0 }).min(screen.size() - EVec2::splat(16.0));
        let at = Pos2::new(readout.left().clamp(screen.left() + 8.0, (screen.right() - size.x - 8.0).max(screen.left())), self.top_bar_bottom.max(34.0) + 4.0);
        let rect = Rect::from_min_size(at, size);
        // A click elsewhere (a press outside it and the readout) closes it.
        let outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !rect.contains(p) && !readout.expand(2.0).contains(p));
        if outside {
            self.economy_open = false;
            return;
        }
        let back = self.skin.deck(ctx, rect, true);
        egui::Area::new(egui::Id::new("economy_panel")).fixed_pos(rect.min).movable(false).constrain(false).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            ui.painter().add(back);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(8.0)).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(rect.shrink(2.0));
            let ui = &mut inner;
            super::deck::section(ui, "ECONOMY");
            self.economy_contents(ui, ctx, vfs, game);
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// The panel's charts, and under them the battle's tally and what is being built.
    fn economy_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game) {
        self.trend_chart(ui, n("METAL"), pal().metal_bar, 0, 58.0);
        ui.add_space(4.0);
        self.trend_chart(ui, n("ENERGY"), pal().energy_bar, 2, 58.0);
        ui.add_space(4.0);
        let owner = game.hud_player();
        if let Some(p) = game.sim.players.get(owner as usize) {
            let (rect, _) = ui.allocate_exact_size(EVec2::new(ui.available_width(), 30.0), egui::Sense::hover());
            let painter = ui.painter();
            let third = rect.width() / 3.0;
            for (i, (label, value)) in [(n("BUILT"), p.stats.built), (n("LOST"), p.stats.lost), (n("KILLS"), p.stats.kills)].into_iter().enumerate() {
                let x = rect.left() + third * (i as f32 + 0.5);
                painter.text(Pos2::new(x, rect.top()), Align2::CENTER_TOP, value.to_string(), display(16.0), pal().text_bright);
                painter.text(Pos2::new(x, rect.bottom()), Align2::CENTER_BOTTOM, t(label), strong(9.5), pal().steel);
                if i > 0 {
                    painter.add(metal::seam_down((rect.left() + third * i as f32).round(), rect.y_range().shrink(3.0)));
                }
            }
        }
        self.under_construction(ui, ctx, vfs, game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store's readout keeps one width whatever it is doing: stalling, steady, full, draining
    /// (metal makers switched on and off by the energy as it came and went stalled it many times a
    /// second, and the bar jumped back and forth with its warning).
    #[test]
    fn a_readout_keeps_its_width_as_its_store_stalls_and_recovers() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        // (Its figures' places, kept from frame to frame as the bar keeps them.)
        let mut widths = [0.0; 2];
        let mut width = |state: StoreState, income: f32, wanted: f32| {
            let store = Store { amount: 0.0, capacity: 1000.0, income, wanted, state };
            let mut wide = 0.0;
            // (The frame's textures go nowhere: dropped as such, or egui takes it for a mistake.)
            ctx.run_ui(egui::RawInput::default(), |ui| {
                figure_places(ui, &store, &mut widths);
                wide = readout_width(ui, "ENERGY", &widths, Tier::Wide);
                let place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(wide, 22.0));
                readout(ui, place, "ENERGY", &store, pal().accent, None, Tier::Wide, 0.0, &widths);
            })
            .drop_without_applying_deltas();
            wide
        };
        let steady = width(StoreState::Steady, 12.5, 0.0);
        // Stalling and not, its spending flipping between none and some, its income coming and going.
        for (state, income, wanted) in [(StoreState::Stalling, 1.5, 30.0), (StoreState::Steady, 112.5, 0.0), (StoreState::Full, 0.0, 7.25), (StoreState::Draining(7), 9.0, 130.5)] {
            assert_eq!(width(state, income, wanted), steady, "{state:?} +{income} -{wanted}");
        }
        // A greater figure than any before widens its place, for good.
        let wider = width(StoreState::Steady, 12_345.6, 0.0);
        assert!(wider > steady);
        assert_eq!(width(StoreState::Steady, 1.0, 0.0), wider);
    }

    /// A rate that trembles about a rounding's edge reads the same all the while, one that changes is
    /// followed at once, and one that has crept to its place reads what it is.
    #[test]
    fn a_trembling_rate_stands_still() {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut read = |of: u64, rate: f32| {
            time += 1.0 / 60.0;
            let mut shown = 0.0;
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            ctx.run_ui(input, |ui| shown = settled(ui.ctx(), egui::Id::new("rate"), of, rate)).drop_without_applying_deltas();
            format!("{shown:.1}")
        };
        let seen: std::collections::BTreeSet<String> = (0..60).map(|i| read(0, if i % 4 < 2 { 3.6501 } else { 3.6499 })).collect();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(read(0, 12.5), "12.5");
        assert_eq!(read(0, 0.0), "0.0", "nothing at all");
        assert_eq!(read(0, 0.04), "0.0");
        assert_eq!(read(1, 0.06), "0.1", "another player's");
        for i in 0..=40 {
            read(1, 19.0 + 0.025 * i as f32);
        }
        assert_eq!((0..40).map(|_| read(1, 20.0)).last().as_deref(), Some("20.0"));
    }

    /// A full store says how much it holds in every language, in the least gauges too: its word goes
    /// before its amount does.
    #[test]
    fn a_full_store_says_how_much_it_holds() {
        crate::hud::languages::each("hud::economy::tests::a_full_store_says_how_much_it_holds", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            for tier in Tier::ALL {
                for amount in [1000.0, 12_500.0] {
                    let store = Store { amount, capacity: amount, income: 25.0, wanted: 0.0, state: StoreState::Full };
                    let mut widths = [0.0; 2];
                    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                        figure_places(ui, &store, &mut widths);
                        let place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(readout_width(ui, "METAL", &widths, tier), 22.0));
                        readout(ui, place, "METAL", &store, pal().accent, None, tier, 0.0, &widths);
                    });
                    let said: Vec<(String, Rect)> = std::mem::take(&mut out.shapes).iter().filter_map(|s| if let egui::Shape::Text(text) = &s.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None }).collect();
                    out.drop_without_applying_deltas();
                    let figure = said.iter().find(|(words, _)| *words == format!("{amount:.0}"));
                    let word = said.iter().find(|(words, _)| words == t("FULL"));
                    assert!(figure.is_some(), "{code} {tier:?}: {said:?}");
                    if let (Some((_, figure)), Some((_, word))) = (figure, word) {
                        assert!(word.left() >= figure.right(), "{code} {tier:?}: {word:?} over {figure:?}");
                    }
                }
            }
        });
    }

    /// A store in trouble says so on its gauge beside the amount, in every tier whose gauges have
    /// the room, and nothing it writes leaves the readout's place.
    #[test]
    fn a_stores_warning_stands_on_its_gauge() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        for tier in Tier::ALL {
            for (state, words) in [(StoreState::Stalling, "STALLING"), (StoreState::Full, "FULL"), (StoreState::Draining(19), "EMPTY IN 19 S"), (StoreState::Steady, "1000")] {
                let store = Store { amount: 847.0, capacity: 1000.0, income: 25.0, wanted: 91.4, state };
                let mut widths = [0.0; 2];
                let mut place = Rect::NOTHING;
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    figure_places(ui, &store, &mut widths);
                    place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(readout_width(ui, "METAL", &widths, tier), 22.0));
                    readout(ui, place, "METAL", &store, pal().accent, None, tier, 0.0, &widths);
                });
                let mut said = Vec::new();
                for clipped in &out.shapes {
                    if let egui::Shape::Text(text) = &clipped.shape {
                        said.push(text.galley.text().to_string());
                        assert!(place.expand(2.0).contains_rect(text.visual_bounding_rect()), "{tier:?} {state:?}: {:?} at {:?} in {place:?}", text.galley.text(), text.visual_bounding_rect());
                    }
                }
                out.textures_delta.clear();
                assert!(said.iter().any(|s| s == words), "{tier:?} {state:?}: {said:?}");
                if tier >= Tier::Narrow {
                    assert!(said.iter().any(|s| s == "847"), "{tier:?} {state:?}: {said:?}");
                }
            }
        }
    }
}
