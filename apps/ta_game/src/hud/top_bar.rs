//! The modern HUD's top bar. From the left: the side, the stores of metal and energy
//! ([`super::economy`]), the units, the clock, the wind and the idle counters; at its right end the
//! menus (MENU, the map's overlays, SHARE with allies), the pace when it is not the battle's own and
//! the connection.
//!
//! The left end keeps a place for each of its parts as wide as the part can come to be, so that
//! nothing on the bar moves as figures change, stores run dry and builders fall idle; and it shows
//! as much as those places leave room for beside the right end, in the language in use, at the window's
//! width and the interface's scale ([`fit`]).

use egui::{Color32, Rect, RichText, Sense, Vec2, pos2, vec2};
use ta_ui::i18n::{n, t, tf, tracking};
use ta_ui::metal::{self, Slab};
use ta_ui::widgets::{caption, figure_width, galley};

use super::{Gift, Hud, economy, net_signal, net_width, share_menu};
use crate::game::Game;
use crate::hud_icons::{self, Glyph};
use crate::overlay::Overlay;
use crate::theme::*;

/// How much the bar's left end shows: each step leaves out what matters least of what the one over
/// it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tier {
    /// The stores with the least gauges and without their names, the units without their limit and
    /// the idle counters.
    Bare,
    /// The stores named, and the unit limit too.
    Least,
    /// The clock too.
    Tight,
    /// The side too, and gauges with room for a warning beside the amount.
    Narrow,
    /// The wind too.
    Medium,
    /// Everything: the stores' last minutes too, as sparklines.
    Wide,
}

impl Tier {
    /// The fullest first.
    pub(super) const ALL: [Tier; 6] = [Tier::Wide, Tier::Medium, Tier::Narrow, Tier::Tight, Tier::Least, Tier::Bare];

    /// The gap before each part (a little less where the wind has its place too: in English, with a
    /// limit of four figures, it has one on a full HD screen at 150% then).
    fn gap(self) -> f32 {
        match self {
            Tier::Wide | Tier::Narrow => 20.0,
            Tier::Medium => 18.0,
            _ => 12.0,
        }
    }

    fn parts(self) -> &'static [Part] {
        use Part::*;
        match self {
            Tier::Wide | Tier::Medium => &[Side, Metal, Energy, Units, Clock, Wind, Builders, Factories],
            Tier::Narrow => &[Side, Metal, Energy, Units, Clock, Builders, Factories],
            Tier::Tight => &[Metal, Energy, Units, Clock, Builders, Factories],
            Tier::Least | Tier::Bare => &[Metal, Energy, Units, Builders, Factories],
        }
    }
}

/// What stands on the bar's left end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Side,
    Metal,
    Energy,
    Units,
    Clock,
    Wind,
    Builders,
    Factories,
}

/// What the left end says, for its places to be measured by.
struct Says {
    side: String,
    units: u32,
    /// The battle's unit limit, when it has one.
    limit: Option<u32>,
    secs: u32,
    wind: i32,
    /// The places the incomes and spendings have come to need so far ([`economy::figure_places`]).
    figures: [[f32; 2]; 2],
}

const WIND_TIP: &str = n("How hard the wind blows now: what each wind generator makes");

/// The bar's gap between two buttons that stand together.
const CHIP_GAP: f32 = 6.0;
/// How high the bar's buttons are.
const BUTTON: f32 = 22.0;

impl Says {
    fn units(&self, tier: Tier) -> String {
        self.limit.filter(|_| tier > Tier::Bare).map_or_else(|| self.units.to_string(), |limit| format!("{} / {limit}", self.units))
    }

    fn clock(&self) -> String {
        let s = self.secs;
        if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
    }

    /// The clock and the wind where the bar has no place for them in `tier`: the tip of the figure
    /// before them tells them.
    fn left_out(&self, tier: Tier) -> Option<String> {
        let mut lines = Vec::new();
        if !tier.parts().contains(&Part::Clock) {
            lines.push(format!("{} {}", t("TIME"), self.clock()));
        }
        if !tier.parts().contains(&Part::Wind) {
            lines.push(format!("{} {}: {}", t("WIND"), self.wind, t(WIND_TIP)));
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The most `part` can come to say in `tier`, a 0 for any figure (a clock past the hour takes more,
    /// as the hour comes).
    fn most(&self, part: Part, tier: Tier) -> String {
        let digits = |n: u32, least: usize| "0".repeat(n.max(1).ilog10() as usize + 1).max("0".repeat(least));
        match part {
            Part::Units => {
                let most = digits(self.limit.unwrap_or(0).max(self.units), 3);
                if self.limit.is_some() && tier > Tier::Bare { format!("{most} / {most}") } else { most }
            }
            Part::Clock => if self.secs >= 36_000 { "00:00:00" } else if self.secs >= 3600 { "0:00:00" } else { "00:00" }.to_string(),
            Part::Wind => digits(self.wind.max(0) as u32, 2),
            _ => String::new(),
        }
    }

    /// How wide `part`'s place is in `tier`.
    fn width(&self, ui: &egui::Ui, part: Part, tier: Tier) -> f32 {
        match part {
            Part::Side => galley(ui, side_name(&self.side)).size().x + 2.0,
            Part::Metal => economy::readout_width(ui, n("METAL"), &self.figures[0], tier),
            Part::Energy => economy::readout_width(ui, n("ENERGY"), &self.figures[1], tier),
            Part::Units => stat_width(ui, n("UNITS"), &self.most(part, tier)),
            Part::Clock => stat_width(ui, n("TIME"), &self.most(part, tier)),
            Part::Wind => stat_width(ui, n("WIND"), &self.most(part, tier)),
            Part::Builders | Part::Factories => 40.0 + 2.0 * figure_width(ui.painter(), &strong(12.0)),
        }
    }

    /// The parts `tier` shows from the left, each with where its place begins and ends; and how wide
    /// they are together.
    fn places(&self, ui: &egui::Ui, tier: Tier) -> (Vec<(Part, egui::Rangef)>, f32) {
        let mut x = 0.0;
        let mut places = Vec::new();
        for &part in tier.parts() {
            if x > 0.0 {
                x += if part == Part::Factories { CHIP_GAP } else { tier.gap() };
            }
            let width = self.width(ui, part, tier).ceil();
            places.push((part, egui::Rangef::new(x, x + width)));
            x += width;
        }
        (places, x)
    }
}

/// The side's name, as the bar's title.
fn side_name(side: &str) -> RichText {
    RichText::new(ta_ui::i18n::upper(side)).font(display(20.0)).extra_letter_spacing(tracking(1.5))
}

/// How wide a caption with its value is, `most` the most the value can say (a 0 for any figure).
fn stat_width(ui: &egui::Ui, label: &str, most: &str) -> f32 {
    let font = strong(12.5);
    let figure = figure_width(ui.painter(), &font);
    let rest: String = most.chars().filter(|c| *c != '0').collect();
    galley(ui, caption(label)).size().x + 5.0 + most.matches('0').count() as f32 * figure + galley(ui, RichText::new(rest).font(font)).size().x + 1.0
}

/// A caption and its value in their place ("UNITS 12 / 1500").
fn stat(ui: &egui::Ui, place: Rect, label: &'static str, value: String, color: Color32) -> egui::Response {
    let said = format!("{} {value}", t(label));
    let label_galley = galley(ui, caption(label));
    let value = galley(ui, RichText::new(value).font(strong(12.5)).color(color));
    let painter = ui.painter();
    let x = place.left() + label_galley.size().x + 5.0;
    painter.galley(pos2(place.left(), place.center().y - label_galley.size().y / 2.0), label_galley, pal().steel);
    painter.galley(pos2(x, place.center().y - value.size().y / 2.0), value, color);
    let response = ui.interact(place, ui.id().with(label), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &said));
    response
}

/// A counter of idle units in its place: how many there are beside the glyph of what they are. With
/// some it is a button of the deck's steel, its amber lamp breathing as an alert's does, slowly; with
/// none it lies flat in the bar, its lamp out. `said`: its name for a screen reader, which sees no
/// glyph.
fn idle_chip(ui: &egui::Ui, place: Rect, glyph: Glyph, count: usize, said: impl Fn() -> String) -> egui::Response {
    let rect = Rect::from_center_size(place.center(), vec2(place.width(), BUTTON));
    let on = count > 0;
    let response = ui.interact(rect, ui.id().with(("idle", glyph as u32)), if on { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, said()));
    let painter = ui.painter();
    let hot = if on && response.hovered() { 1.0 } else { 0.0 };
    let down = on && response.is_pointer_button_down_on();
    let dy = if down { 1.0 } else { 0.0 };
    let lit = if !on {
        0.0
    } else if ta_ui::motion::still(ui.ctx()) || ta_ui::motion::reduced_flashes(ui.ctx()) {
        1.0
    } else {
        ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(50));
        0.65 + 0.35 * (ui.input(|i| i.time) * 2.4).sin() as f32
    };
    if on {
        painter.add(metal::slab(ui.ctx(), rect, Slab::Steel, hot, down));
    }
    painter.add(metal::lamp(pos2(rect.left() + 9.0, rect.center().y + dy), 2.8, pal().accent, lit));
    let ink = if !on { pal().steel_dim } else if hot > 0.0 { pal().accent_bright } else { pal().button_text };
    let glyph_rect = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y + dy), Vec2::splat(16.0));
    hud_icons::paint(painter, glyph_rect.translate(vec2(0.0, 1.0)), glyph, Color32::from_black_alpha(if on { 170 } else { 90 }));
    hud_icons::paint(painter, glyph_rect, glyph, ink);
    if on {
        // (Three figures at the most; its tip counts them all.)
        let number = galley(ui, RichText::new(count.min(999).to_string()).font(strong(12.0)));
        metal::slab_text(painter, pos2((glyph_rect.right() + rect.right()) / 2.0, rect.center().y), number, true, ink, down);
        return response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

/// What the bar's right end holds.
struct Ends {
    /// The map's overlay shown, if one is.
    overlay: Option<Overlay>,
    /// There are allies to share with.
    allies: bool,
    /// The connection's width (nothing in a battle of one's own).
    net: f32,
}

impl Ends {
    fn of(ui: &egui::Ui, game: &Game) -> Ends {
        Ends { overlay: game.shown_overlay(), allies: !game.allies().is_empty(), net: net_width(ui, game) }
    }

    /// What the map's menu is called: the overlay it shows after its name (`short`: only lit).
    fn map(&self, short: bool) -> String {
        match self.overlay.filter(|_| !short) {
            Some(o) => format!("{} · {} ▾", t("MAP"), t(o.label())),
            None => format!("{} ▾", t("MAP")),
        }
    }

    /// How wide it is, the pace's room counted whether or not that shows: the bar stays as it is
    /// when the battle is paused.
    fn width(&self, ui: &egui::Ui, short: bool) -> f32 {
        let button = |words: &str| menu_words(ui, words).size().x + 2.0 * MENU_PAD;
        let mut parts = vec![button(t("MENU")), button(&self.map(short)), pace_width(ui, short)];
        if self.allies {
            parts.push(button(&share_label()));
        }
        if self.net > 0.0 {
            parts.push(self.net);
        }
        parts.iter().sum::<f32>() + CHIP_GAP * (parts.len() - 1) as f32
    }
}

/// How the bar's two ends share its `width`: whether the right one is shown short, how much of the
/// bar is left to the other and what that shows. The right end gives way first where the left's
/// stores would lose their names beside it.
fn fit(ui: &egui::Ui, width: f32, says: &Says, ends: &Ends) -> (bool, f32, Tier) {
    let left = |short: bool| width - ends.width(ui, short) - ENDS_GAP;
    let tier = |room: f32| Tier::ALL.into_iter().find(|&tier| says.places(ui, tier).1 <= room).unwrap_or(Tier::Bare);
    let (room, whole) = (left(false), tier(left(false)));
    if whole > Tier::Bare { (false, room, whole) } else { (true, left(true), tier(left(true))) }
}

/// The least gap between the bar's two ends, and the space each side of a menu's word.
const ENDS_GAP: f32 = 14.0;
const MENU_PAD: f32 = 9.0;

fn menu_words(ui: &egui::Ui, words: &str) -> std::sync::Arc<egui::Galley> {
    galley(ui, RichText::new(words).font(strong(11.0)).extra_letter_spacing(tracking(0.8)))
}

fn share_label() -> String {
    format!("{} ▾", t("SHARE"))
}

/// One of the menus' buttons at the bar's right end, `lit` in the accent (an overlay shown).
fn menu_button(ui: &mut egui::Ui, words: &str, lit: bool) -> egui::Response {
    let words = menu_words(ui, words);
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 2.0 * MENU_PAD, BUTTON), Sense::click());
    let (hot, down) = (response.hovered() || response.has_focus(), response.is_pointer_button_down_on() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words.text()));
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, Slab::Steel, if hot { 1.0 } else { 0.0 }, down));
    let ink = if lit { pal().accent } else if hot { pal().accent_bright } else { pal().button_text };
    metal::slab_text(painter, rect.center(), words, true, ink, down);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// How wide the pace's tag comes to be at the most (`short`: the figure alone, or the pause's mark).
fn pace_width(ui: &egui::Ui, short: bool) -> f32 {
    let tag = |words: &str| galley(ui, RichText::new(words).font(strong(10.5)).extra_letter_spacing(tracking(0.8))).size().x + 12.0;
    if short { tag("×0.00") } else { tag(t(n("PAUSED"))).max(tag(&tf("SPEED ×{speed}", &[("speed", &"0.00")]))) }
}

impl Hud {
    pub(super) fn top_bar(&mut self, root: &mut egui::Ui, game: &Game) {
        let frame = egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 5, bottom: 6 });
        let bar = egui::Panel::top("resources").frame(frame).show(root, |ui| {
            // (The side's panel metal goes here, behind, once the bar's size is known.)
            let background = ui.painter().add(egui::Shape::Noop);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON), Sense::hover());
            let says = self.says(ui, game);
            let (short, room, tier) = fit(ui, rect.width(), &says, &Ends::of(ui, game));
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
            right.spacing_mut().item_spacing.x = CHIP_GAP;
            self.bar_menus(&mut right, game, short);
            self.bar_left(ui, Rect::from_min_size(rect.min, vec2(room, rect.height())), game, &says, tier);
            background
        });
        root.painter().set(bar.inner, self.skin.top(root.ctx(), bar.response.rect));
        self.top_bar_bottom = bar.response.rect.bottom();
    }

    /// What the bar's left end says now, the places of its figures as wide as they have come to need.
    fn says(&mut self, ui: &egui::Ui, game: &Game) -> Says {
        let p = &game.sim.players[game.hud_player() as usize];
        for (k, store) in self.stores(game, ui.input(|i| i.time)).iter().enumerate() {
            economy::figure_places(ui, store, &mut self.figure_widths[k]);
        }
        Says {
            side: p.side.clone(),
            units: p.unit_count,
            limit: (game.sim.unit_limit < u32::MAX).then_some(game.sim.unit_limit),
            secs: (game.sim.tick / 30) as u32,
            wind: game.sim.wind.to_f32().round() as i32,
            figures: self.figure_widths,
        }
    }

    /// The bar's left end in `room`, as much of it as `tier` shows.
    fn bar_left(&mut self, ui: &egui::Ui, room: Rect, game: &Game, says: &Says, tier: Tier) {
        let time = ui.input(|i| i.time);
        let stores = self.stores(game, time);
        let mut readouts = [Rect::NOTHING; 2];
        for (part, xs) in says.places(ui, tier).0 {
            let place = Rect::from_x_y_ranges(egui::Rangef::new(room.left() + xs.min, room.left() + xs.max), room.y_range());
            match part {
                Part::Side => {
                    let name = galley(ui, side_name(&says.side));
                    metal::embossed(ui.painter(), pos2(place.left() + 1.0, place.center().y - name.size().y / 2.0), name, pal().accent);
                }
                Part::Metal => readouts[0] = place,
                Part::Energy => readouts[1] = place,
                Part::Units => {
                    let full = says.limit.is_some_and(|limit| says.units >= limit);
                    let units = stat(ui, place, n("UNITS"), says.units(tier), if full { pal().bad } else { pal().text });
                    let limit = says.limit.map(|_| t("Factories and builders wait while you are at the unit limit.").to_string());
                    let rest = says.left_out(tier).filter(|_| !tier.parts().contains(&Part::Clock));
                    if limit.is_some() || rest.is_some() {
                        units.on_hover_text(limit.into_iter().chain(rest).collect::<Vec<_>>().join("\n"));
                    }
                }
                Part::Clock => {
                    let clock = stat(ui, place, n("TIME"), says.clock(), pal().text);
                    if let Some(rest) = says.left_out(tier) {
                        clock.on_hover_text(rest);
                    }
                }
                Part::Wind => {
                    stat(ui, place, n("WIND"), says.wind.to_string(), pal().text).on_hover_text(t(WIND_TIP));
                }
                Part::Builders => {
                    let idle = game.idle_builders().len();
                    let said = || if idle > 0 { tf("Idle constructors: {count}", &[("count", &idle)]) } else { t("No idle constructors").to_string() };
                    let chip = idle_chip(ui, place, Glyph::Build, idle, said);
                    self.select_idle |= chip.clicked();
                    chip.on_hover_ui(|ui| {
                        ui.label(if idle > 0 { format!("{}\n{}", said(), game.keys.tip(n("Select the next idle constructor ({key})"), "idle_builder")) } else { said() });
                    });
                }
                Part::Factories => {
                    let idle = game.idle_factories().len();
                    let said = || if idle > 0 { tf("Idle factories: {count}", &[("count", &idle)]) } else { t("No idle factories").to_string() };
                    let chip = idle_chip(ui, place, Glyph::Queue, idle, said);
                    self.select_idle_factory |= chip.clicked();
                    chip.on_hover_ui(|ui| {
                        ui.label(if idle > 0 { format!("{}\n{}", said(), game.keys.tip(n("Select the next factory with nothing to build ({key})"), "idle_factory")) } else { said() });
                    });
                }
            }
        }
        self.economy_readout(ui, game.hud_player(), readouts, &stores, tier, time);
    }

    /// The menus at the bar's right end (the map overlays in one, the one shown named on it; with
    /// allies, what to send them), the pace when it is not the battle's own, and the connection. As
    /// wide as [`Ends::width`] says.
    fn bar_menus(&mut self, ui: &mut egui::Ui, game: &Game, short: bool) {
        let ends = Ends::of(ui, game);
        if menu_button(ui, t("MENU"), false).on_hover_text(t("Pause, save, options and the way out (Esc)")).clicked() {
            self.open_menu = true;
        }
        let shown = ends.overlay;
        let map = menu_button(ui, &ends.map(short), shown.is_some());
        self.anchors.map_menu = Some(map.rect);
        egui::Popup::menu(&map).show(|ui| {
            for o in Overlay::ALL {
                if ui.selectable_label(shown == Some(o), game.keys.with_key(t(o.label()), o.action())).on_hover_text(t(o.legend())).clicked() {
                    self.toggle_overlay = Some(o);
                    ui.close();
                }
            }
        });
        map.on_hover_text(t("Map overlays: where units can go, the heights, the metal, what your units see"));
        // Allies: send them resources or units.
        if ends.allies {
            let share = menu_button(ui, &share_label(), false);
            egui::Popup::menu(&share).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| match share_menu(ui, game) {
                Some(Gift::Resources(a, m, e)) => self.share = Some((a, m, e)),
                Some(Gift::Units(a)) => {
                    self.give = Some(a);
                    ui.close();
                }
                None => {}
            });
            share.on_hover_text(game.keys.with_key(t("Share resources and units with an ally"), "share"));
        }
        net_signal(ui, game);
        let speed = format!("×{:.2}", game.speed);
        if game.paused && short {
            // (The pause's mark in a tag of its own.)
            let (rect, response) = ui.allocate_exact_size(vec2(26.0, 18.0), Sense::hover());
            ui.painter().rect(rect, 2.0, Color32::from_black_alpha(90), egui::Stroke::new(1.0, pal().accent.gamma_multiply(0.4)), egui::StrokeKind::Inside);
            for x in [-3.5, 3.5] {
                ui.painter().rect_filled(Rect::from_center_size(rect.center() + vec2(x, 0.0), vec2(3.0, 9.0)), 0.0, pal().accent);
            }
            response.on_hover_text(t("PAUSED"));
        } else if game.paused {
            ta_ui::widgets::tag(ui, n("PAUSED"), pal().accent);
        } else if (game.speed - 1.0).abs() > 0.01 {
            if short { ta_ui::widgets::tag_words(ui, &speed, pal().accent) } else { ta_ui::widgets::tag_words(ui, &tf("SPEED ×{speed}", &[("speed", &format!("{:.2}", game.speed))]), pal().accent) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the bar shares `width` points of screen between its ends, as the game lays it out: the
    /// room its left end has, what that shows and its places; the right end drawn, to hold its width to
    /// what was reckoned.
    fn laid_out(ctx: &egui::Context, width: f32, says: &Says, overlay: Option<Overlay>, allies: bool) -> (bool, f32, Tier, Vec<(Part, egui::Rangef)>, f32) {
        let mut out = None;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            let rect = Rect::from_min_size(pos2(10.0, 5.0), vec2(width - 20.0, BUTTON));
            let ends = Ends { overlay, allies, net: 0.0 };
            let (short, room, tier) = fit(ui, rect.width(), says, &ends);
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
            right.spacing_mut().item_spacing.x = CHIP_GAP;
            menu_button(&mut right, t("MENU"), false);
            menu_button(&mut right, &ends.map(short), overlay.is_some());
            if allies {
                menu_button(&mut right, &share_label(), false);
            }
            let drawn = right.min_rect().width() + CHIP_GAP + pace_width(ui, short);
            assert!((drawn - ends.width(ui, short)).abs() < 1.0, "drawn {drawn}, reckoned {}", ends.width(ui, short));
            let (places, takes) = says.places(ui, tier);
            out = Some((short, room, tier, places, takes));
        })
        .drop_without_applying_deltas();
        out.unwrap()
    }

    fn says(units: u32, limit: Option<u32>, secs: u32, figure: &str) -> Says {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let mut wide = 0.0;
        ctx.run_ui(egui::RawInput::default(), |ui| wide = galley(ui, RichText::new(figure).font(strong(12.0))).size().x).drop_without_applying_deltas();
        Says { side: "CORE".into(), units, limit, secs, wind: 27, figures: [[wide; 2]; 2] }
    }

    /// Where the bar has no place for the clock or the wind, a tip tells them.
    #[test]
    fn what_the_bar_leaves_out_is_in_a_tip() {
        let says = says(3, Some(250), 65, "-888.8");
        assert_eq!(says.left_out(Tier::Wide), None);
        assert_eq!(says.left_out(Tier::Medium), None);
        assert!(says.left_out(Tier::Tight).is_some_and(|tip| tip.starts_with("WIND 27")));
        assert!(says.left_out(Tier::Least).is_some_and(|tip| tip.starts_with("TIME 01:05\nWIND 27")));
    }

    /// The idle units' buttons are a glyph and a figure: a screen reader is told what they count, and
    /// that one with none idle cannot be pressed.
    #[test]
    fn the_idle_buttons_have_names() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ctx.enable_accesskit();
        // (The glyphs' sheet is wider than egui takes a card to hold, unless told.)
        let mut output = ctx.run_ui(egui::RawInput { max_texture_side: Some(8192), ..Default::default() }, |ui| {
            for (k, (glyph, count, said)) in [(Glyph::Build, 3, "Idle constructors: 3"), (Glyph::Queue, 0, "No idle factories")].into_iter().enumerate() {
                let place = Rect::from_min_size(pos2(10.0 + 60.0 * k as f32, 10.0), vec2(50.0, BUTTON));
                idle_chip(ui, place, glyph, count, || said.to_string());
            }
        });
        let tree = output.platform_output.accesskit_update.take().expect("a tree for a screen reader");
        output.drop_without_applying_deltas();
        let button = |name: &str| tree.nodes.iter().find(|(_, node)| node.label() == Some(name)).map(|(_, node)| (node.role(), node.is_disabled()));
        assert_eq!(button("Idle constructors: 3"), Some((egui::accesskit::Role::Button, false)));
        assert_eq!(button("No idle factories"), Some((egui::accesskit::Role::Button, true)));
    }

    /// The bar's left end stops short of its menus at every width the interface is drawn at, in every
    /// language, whatever its figures come to, an overlay named on MAP and allies to share with.
    #[test]
    fn the_left_end_keeps_clear_of_the_menus() {
        crate::hud::languages::each("hud::top_bar::tests::the_left_end_keeps_clear_of_the_menus", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            for (what, says) in [("a battle's start", says(3, Some(250), 5, "-888.8")), ("a war", says(5001, Some(1500), 5000, "-1234.5")), ("a greater war", says(12_345, Some(20_000), 40_000, "+12345.6"))] {
                for width in [1024.0, 1067.0, 1160.0, 1280.0, 1297.0, 1440.0, 1600.0, 1920.0, 2293.0, 2560.0] {
                    for (overlay, allies) in [(None, false), (None, true), (Some(Overlay::Path), true)] {
                        let (short, room, tier, places, takes) = laid_out(&ctx, width, &says, overlay, allies);
                        println!("{code} {what} {width} {overlay:?} allies {allies}: {tier:?} takes {takes} of {room:.0}{}", if short { " (short)" } else { "" });
                        assert!(takes <= room, "{code}, {what}, {width} wide, {overlay:?}, allies {allies}: {tier:?} takes {takes} of {room}");
                        assert!(places.windows(2).all(|two| two[0].1.max < two[1].1.min), "{code}: {places:?}");
                        // Nothing is left out that there is room for: all of it on a full HD screen at
                        // 100%, and the clock at 150% in a battle of one's own.
                        assert!(width < 1920.0 || (tier == Tier::Wide && !short), "{code}, {what}, {width} wide: {tier:?}");
                        assert!(width < 1280.0 || allies || (tier >= Tier::Tight && !short), "{code}, {what}, {width} wide: {tier:?}");
                    }
                }
            }
        });
    }
}
