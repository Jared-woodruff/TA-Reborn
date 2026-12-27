//! The economy in the battle's top bar: metal and energy, each its name in its own metal as TA wrote it, how full the store
//! is as a bar between two rails, what it holds of how much under that (or, beside what it holds, a warning when it runs
//! dry or overflows), and at the bar's end what comes in over what is spent. A click on either opens the economy's panel
//! under the bar: the last three minutes as charts, what is being built, and the battle's tally (see
//! [`Hud::economy_panel`]).

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontId, Galley, Pos2, Rect, RichText, Stroke, Vec2 as EVec2};
use ta_sim::Fx;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_vfs::Vfs;

use super::top_bar::{LINE, Tier};
use super::{Hud, Store, StoreState};
use crate::game::Game;
use crate::theme::*;

/// The gap between a readout's name and its bar, and between the bar and the figures at its end.
const NAME_GAP: f32 = 9.0;
const RATE_GAP: f32 = 5.0;
/// How tall the bar is between its rails.
const TALL: f32 = 9.0;
/// Where the middle of the line under the bar is, from the top bar's top (the bar's own: [`LINE`]).
pub(super) const UNDER: f32 = 28.5;

/// How long a store's bar is at the least in `tier`.
pub(super) fn bar_length(tier: Tier) -> f32 {
    match tier {
        Tier::Wide => 200.0,
        Tier::Medium => 160.0,
        Tier::Narrow => 128.0,
        Tier::Tight => 104.0,
        Tier::Least | Tier::Named | Tier::Bare => 86.0,
    }
}

fn name_font() -> FontId {
    display(19.0)
}

/// The figures under the bar, and the income's and the spending's.
fn stock_font() -> FontId {
    value(10.5)
}

pub(super) fn rate_font() -> FontId {
    value(10.5)
}

/// How wide a readout is in `tier`, `figures` the places of its income and its spending, its bar as short as it can be.
pub(super) fn readout_width(ui: &egui::Ui, name: &str, figures: &[f32; 2], tier: Tier) -> f32 {
    let name = if tier == Tier::Bare { 0.0 } else { ta_ui::widgets::galley(ui, RichText::new(t(name)).font(name_font())).size().x + NAME_GAP };
    name + bar_length(tier) + RATE_GAP + figures[0].max(figures[1])
}

/// A resource in its place on the bar, as tall as that: its name in its own metal (its `ink`), its store as a bar between
/// two rails with what it holds under it, and at its end what comes in (green) over what is spent (red when the store will
/// not stand it). In trouble (dry, about to be, or overflowing) the word for it stands under the bar beside the amount.
/// The bar is so much `longer` than `tier` has it at the least.
#[allow(clippy::too_many_arguments)]
fn readout(ui: &egui::Ui, place: Rect, name: &'static str, s: &Store, color: Color32, ink: &[(f32, Color32)], tier: Tier, longer: f32, time: f64) {
    let painter = ui.painter();
    let y = place.top() + LINE;
    let mut x = place.left();
    // (Where the bar has no room for its name its colour says which it is, and its tip.)
    if tier > Tier::Bare {
        let name = ta_ui::widgets::galley(ui, RichText::new(t(name)).font(name_font()));
        let (top, foot) = metal::cap_band(&name);
        x += name.size().x + NAME_GAP;
        metal::graded(painter, Pos2::new(place.left(), y - (top + foot) / 2.0), name, ink);
    }
    let bar = Rect::from_min_size(Pos2::new(x, y - TALL / 2.0), EVec2::new(bar_length(tier) + longer, TALL));
    let share = if s.capacity > 0.0 { (s.amount / s.capacity).clamp(0.0, 1.0) } else { 0.0 };
    painter.add(metal::railed_bar(bar, share, color));
    // (A stalling store's is ringed in red.)
    if s.state == StoreState::Stalling {
        let pulse = if ta_ui::motion::still(ui.ctx()) || ta_ui::motion::reduced_flashes(ui.ctx()) { 0.8 } else { (0.55 + 0.45 * (time * 5.0).sin()) as f32 };
        painter.rect_stroke(bar.expand2(EVec2::new(1.5, metal::RAIL + 1.0)), CornerRadius::ZERO, Stroke::new(1.5, pal().bad.gamma_multiply(pulse)), egui::StrokeKind::Outside);
        ui.ctx().request_repaint();
    }
    under(ui, place, bar, s);
    // What comes in, and under it what goes out: the one that wins in its colour, their signs always in one place.
    let short = s.income < s.wanted - 0.05;
    let spend = match s.state {
        StoreState::Stalling => pal().bad,
        StoreState::Draining(secs) if secs < 20 => pal().bad,
        _ if short => caution(),
        _ => pal().steel,
    };
    let [earned, spent] = figures(s);
    for (words, ink, off) in [(earned, if s.income > 0.05 { pal().good } else { pal().steel }, -6.0), (spent, spend, 6.0)] {
        let words = ta_ui::widgets::galley(ui, RichText::new(words).font(rate_font()));
        painter.galley(Pos2::new(bar.right() + RATE_GAP, y + off - words.size().y / 2.0), words, ink);
    }
}

/// What the store holds of how much, in the middle under its `bar`; in trouble what it holds and the word for that, ending
/// where the bar does. (Longer than the bar the line begins further to the left, under the name, and its word is in
/// smaller letters where a language's has no room even so. Too long yet, an overflowing store's word goes and any other's
/// amount: the one is seen to be full, the other's figure is as good as none.)
fn under(ui: &egui::Ui, place: Rect, bar: Rect, s: &Store) {
    let painter = ui.painter();
    let y = place.top() + UNDER;
    let line = |words: String, font: FontId| -> Arc<Galley> { ta_ui::widgets::galley(ui, RichText::new(words).font(font)) };
    let at = |x: f32, galley: &Galley| Pos2::new(x, y - galley.size().y / 2.0);
    let amount = grouped(s.amount.round().max(0.0) as u64);
    let warning = match s.state {
        StoreState::Stalling => Some((t(n("STALLING")).to_string(), pal().bad)),
        StoreState::Full => Some((t(n("FULL")).to_string(), pal().text_bright)),
        StoreState::Draining(secs) if secs < 20 => Some((tf("EMPTY IN {secs} S", &[("secs", &secs)]), pal().bad)),
        _ => None,
    };
    let Some((word, ink)) = warning else {
        let holds = line(format!("{amount} / {}", grouped(s.capacity.round().max(0.0) as u64)), stock_font());
        let left = (bar.center().x - holds.size().x / 2.0).clamp(place.left(), (place.right() - holds.size().x).max(place.left()));
        painter.galley(at(left, &holds), holds, pal().text);
        return;
    };
    const APART: f32 = 7.0;
    let amount = line(amount, stock_font());
    let room = bar.right() - place.left();
    let whole = line(word.clone(), strong(10.5));
    // (How large the word can be in `room`; none: too small to read.)
    let fitted = |room: f32| -> Option<Arc<Galley>> {
        let size = (10.5 * room / whole.size().x).min(10.5);
        (size >= 7.0).then(|| if size >= 10.5 { whole.clone() } else { line(word.clone(), strong(size)) })
    };
    let beside = fitted(room - amount.size().x - APART);
    let full = s.state == StoreState::Full;
    let shown = beside.is_some() || full;
    let word = if shown { beside } else { Some(fitted(room).unwrap_or_else(|| line(word.clone(), strong(7.0)))) };
    let left = word.map_or(bar.right(), |word| {
        let left = bar.right() - word.size().x;
        painter.with_clip_rect(place.expand(1.0).intersect(painter.clip_rect())).galley(at(left, &word), word, ink);
        left - APART
    });
    if shown {
        painter.galley(at(bar.left().min(left - amount.size().x), &amount), amount, pal().text);
    }
}

/// A store's income and its spending as written: a decimal while small.
fn figures(s: &Store) -> [String; 2] {
    let rate = |v: f32| if v < 99.95 { format!("{v:.1}") } else { grouped(v.round() as u64) };
    [format!("+{}", rate(s.income)), if s.wanted > 0.05 { format!("-{}", rate(s.wanted)) } else { "0.0".to_string() }]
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
    let takes = |words: &str| ta_ui::widgets::galley(ui, RichText::new(words).font(rate_font())).size().x;
    // (Figures are all as wide as each other in the values' face; a plus and a minus are not.)
    let least = takes("-88.8").max(takes("+88.8")).max(takes("+888"));
    for (width, words) in widths.iter_mut().zip(figures(s)) {
        *width = width.max(least).max(takes(&words));
    }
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
    #[allow(clippy::too_many_arguments)]
    pub(super) fn economy_readout(&mut self, ui: &egui::Ui, player: u8, places: [Rect; 2], stores: &[Store; 2], tier: Tier, longer: f32, time: f64) {
        self.economy_rect = Some(places[0].union(places[1]));
        // (Its figures count to where they are rather than jump: a wreck reclaimed, a plant finished.)
        let counted = |id: &str, s: &Store| {
            let figure = |part: &str, value: f32, near: f32| super::chase(ui.ctx(), egui::Id::new(("economy_figure", id, part)), u64::from(player), value, near);
            let rate = |part: &str, value: f32| figure(part, settled(ui.ctx(), egui::Id::new(("economy_rate", id, part)), u64::from(player), value), 0.05);
            Store { amount: figure("amount", s.amount, 0.5), income: rate("income", s.income), wanted: rate("wanted", s.wanted), ..*s }
        };
        for (k, (id, name, color, own, ink)) in [("metal", n("METAL"), pal().metal_bar, Palette::REBORN.metal_bar, metal::METAL_LETTERS), ("energy", n("ENERGY"), pal().energy_bar, Palette::REBORN.energy_bar, metal::ENERGY_LETTERS)].into_iter().enumerate() {
            // (A theme with colours of its own for them has their names' letters follow those.)
            let ink = ink.map(|(at, colour)| (at, retinted(colour, own, color)));
            readout(ui, places[k], name, &counted(id, &stores[k]), color, &ink, tier, longer, time);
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
        let size = EVec2::new(400.0, if building { 270.0 } else { 204.0 }).min(screen.size() - EVec2::splat(16.0));
        let at = Pos2::new(readout.left().clamp(screen.left() + 8.0, (screen.right() - size.x - 8.0).max(screen.left())), self.top_bar_bottom + 4.0);
        let rect = Rect::from_min_size(at, size);
        // A click elsewhere (a press outside it and the readout) closes it.
        let outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !rect.contains(p) && !readout.expand(2.0).contains(p));
        if outside {
            self.economy_open = false;
            return;
        }
        egui::Area::new(egui::Id::new("economy_panel")).fixed_pos(rect.min).movable(false).constrain(false).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            ui.painter().add(crate::hud_skin::screen(ctx, rect));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(12.0)).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(rect.shrink(6.0));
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
                let place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(wide, 35.0));
                readout(ui, place, "ENERGY", &store, pal().accent, &metal::ENERGY_LETTERS, Tier::Wide, 0.0, 0.0);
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
                        let place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(readout_width(ui, "METAL", &widths, tier), 35.0));
                        readout(ui, place, "METAL", &store, pal().accent, &metal::METAL_LETTERS, tier, 0.0, 0.0);
                    });
                    let said: Vec<(String, Rect)> = std::mem::take(&mut out.shapes).iter().filter_map(|s| if let egui::Shape::Text(text) = &s.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None }).collect();
                    out.drop_without_applying_deltas();
                    let figure = said.iter().find(|(words, _)| *words == grouped(amount as u64));
                    let word = said.iter().find(|(words, _)| words == t("FULL"));
                    assert!(figure.is_some(), "{code} {tier:?}: {said:?}");
                    if let (Some((_, figure)), Some((_, word))) = (figure, word) {
                        assert!(word.left() >= figure.right(), "{code} {tier:?}: {word:?} over {figure:?}");
                    }
                }
            }
        });
    }

    /// A store in trouble says so under its bar beside the amount, in every tier that has the room, and nothing it
    /// writes leaves the readout's place.
    #[test]
    fn a_stores_warning_stands_under_its_bar() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        for tier in Tier::ALL {
            for (state, words) in [(StoreState::Stalling, "STALLING"), (StoreState::Full, "FULL"), (StoreState::Draining(19), "EMPTY IN 19 S"), (StoreState::Steady, "847 / 1,000")] {
                let store = Store { amount: 847.0, capacity: 1000.0, income: 25.0, wanted: 91.4, state };
                let mut widths = [0.0; 2];
                let mut place = Rect::NOTHING;
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    figure_places(ui, &store, &mut widths);
                    place = Rect::from_min_size(Pos2::new(20.0, 10.0), EVec2::new(readout_width(ui, "METAL", &widths, tier), 35.0));
                    readout(ui, place, "METAL", &store, pal().accent, &metal::METAL_LETTERS, tier, 0.0, 0.0);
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
                if tier > Tier::Bare && state != StoreState::Steady {
                    assert!(said.iter().any(|s| s == "847"), "{tier:?} {state:?}: {said:?}");
                }
            }
        }
    }
}
