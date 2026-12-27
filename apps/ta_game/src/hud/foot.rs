//! The bar along the battlefield's foot (see [`super::frame`]): of what is chosen its name, its health, what it fights with
//! and what it makes and uses, on one line; and at the bar's right end the player's units by group, each a picture with its
//! size. What the line has no room for is left out whole, the least needed first ([`super::card::keep`]).

use std::sync::Arc;

use egui::{Color32, Galley, Pos2, Rect, pos2, vec2};
use ta_ui::i18n::{grouped, t, td, tf, upper};
use ta_ui::metal;
use ta_vfs::Vfs;

use super::card::{Narrowing, chip, keep, narrowing, on_duty};
use super::deck::{COMMANDER_WORN, FORCES_EVERY, Force, ForceClick, SelectionSummary, act_on_force};
use super::{Hud, counted, pic_frame};
use crate::game::Game;
use crate::hud_skin;
use crate::theme::*;

/// Between two of the line's parts, and between a part's own.
const APART: f32 = 20.0;
const WITHIN: f32 = 11.0;
/// How long the health's bar is, and one of a shield's or of missiles in stock.
const HEALTH: f32 = 104.0;
const STOCK: f32 = 52.0;
/// The switches that narrow the selection down: how tall, and the room round their words.
const SWITCH: f32 = 20.0;
const SWITCH_ROOM: f32 = 20.0;
/// A group's picture, and the room its chip takes besides that and its figures.
const PICTURE: f32 = 22.0;
const CHIP: f32 = 12.0;

/// A part of the line, `wide`, with so much before it; how needed it is (0: always there).
struct Part {
    gap: f32,
    wide: f32,
    need: u8,
    what: What,
}

enum What {
    /// The selection's name, embossed.
    Name(Arc<Galley>),
    /// Other words; more on the pointer.
    Words(Arc<Galley>, String),
    /// A bar, so full, in a colour, with its figures after it; and what it is of on the pointer.
    Bar { long: f32, share: f32, colour: Color32, figures: Arc<Galley>, tip: String },
    Switch(Narrowing),
}

impl Hud {
    /// The bar's contents along `rect`: the groups from its right end (watched as a cast, its scoreboard has them), and the
    /// selection in what they leave.
    pub(super) fn foot_bar(&mut self, ui: &mut egui::Ui, rect: Rect, vfs: &Vfs, game: &mut Game) {
        let left = if game.cast { rect.right() } else { self.group_chips(ui, rect, vfs, game) };
        let of = self.selection_now(&ui.ctx().clone(), game);
        if of.many > 0 {
            self.standing(ui, rect.with_max_x(left), game, &of);
        }
    }

    /// The selection's line in `room`.
    fn standing(&mut self, ui: &mut egui::Ui, room: Rect, game: &mut Game, of: &SelectionSummary) {
        let parts = if of.kinds.len() == 1 { self.of_one_kind(ui, game, of) } else { self.of_many_kinds(ui, of) };
        let kept = keep(&parts.iter().map(|part| (part.need, part.gap + part.wide)).collect::<Vec<_>>(), room.width());
        let lettering = crate::hud_icons::family_size_of(ui.painter(), parts.iter().filter_map(|part| if let What::Switch((_, label, _, _)) = &part.what { Some((t(label), f32::MAX)) } else { None }).collect::<Vec<_>>(), 10.5, 8.0);
        let middle = room.center().y;
        let (mut x, mut narrowed) = (room.left(), None);
        for (k, (part, _)) in parts.into_iter().zip(kept).filter(|(_, kept)| *kept).enumerate() {
            x += part.gap;
            let place = Rect::from_min_max(pos2(x, room.top()), pos2(x + part.wide, room.bottom()));
            let line = |galley: &Galley| Pos2::new(x.round(), (middle - galley.size().y / 2.0).round());
            match part.what {
                What::Name(galley) => metal::embossed(ui.painter(), line(&galley), galley, hud_skin::name_ink()),
                What::Words(galley, tip) => {
                    ui.painter().galley(line(&galley), galley, pal().text);
                    if !tip.is_empty() {
                        ui.interact(place, ui.id().with(("standing", k)), egui::Sense::hover()).on_hover_text(tip);
                    }
                }
                What::Bar { long, share, colour, figures, tip } => {
                    let bar = Rect::from_min_size(pos2(x, middle - 3.0), vec2(long, 6.0));
                    ui.painter().add(metal::slim_bar(bar, share, colour));
                    ui.painter().galley(line(&figures) + vec2(long + WITHIN, 0.0), figures, pal().text_bright);
                    ui.interact(place, ui.id().with(("standing", k)), egui::Sense::hover()).on_hover_text(tip);
                }
                What::Switch((filter, label, tip, many)) => {
                    let place = Rect::from_center_size(place.center(), vec2(place.width(), SWITCH));
                    if chip(ui, place, t(label), many, lettering, many > 0 && many < of.many, false).on_hover_text(t(tip)).clicked() {
                        narrowed = Some(filter);
                    }
                }
            }
            x += part.wide;
        }
        if let Some(filter) = narrowed {
            game.filter_selection(filter);
        }
    }

    /// One kind of unit's: its name, what it is, how it stands, and what it is good for.
    fn of_one_kind(&self, ui: &egui::Ui, game: &Game, of: &SelectionSummary) -> Vec<Part> {
        let Some(u) = game.selection.iter().find_map(|&id| game.sim.unit(id)) else { return Vec::new() };
        let ty = game.sim.types.get(u.type_id);
        let alone = of.many == 1;
        let painter = ui.painter();
        let mut parts = Vec::new();
        let name = crate::chat::unit_label(&game.sim, ty.id);
        let title = if alone { upper(&name) } else { tf("{name} × {n}", &[("name", &upper(&name)), ("n", &of.many)]) };
        parts.push(name_part(painter, title));
        let about = td(ty.def.description.trim()).to_string();
        if !about.is_empty() && !about.eq_ignore_ascii_case(ty.def.display_name.trim()) && !about.eq_ignore_ascii_case(&name) {
            parts.push(words(painter, &about, body(12.0), pal().steel, APART, 5, String::new()));
        }
        parts.push(self.health_part(ui, of));
        // Its shield, and its missiles in stock with the next one on its way.
        if let Some(shield) = super::shield::reading(game) {
            let share = if shield.most > 0.0 { (shield.health / shield.most).clamp(0.0, 1.0) } else { 0.0 };
            let (now, most) = (format!("{:.0}", shield.health), format!("{:.0}", shield.most));
            parts.push(bar(painter, STOCK, share, super::shield::COLOUR, &format!("{now} / {most}"), 1, tf("Shield {now} / {most}", &[("now", &now), ("most", &most)])));
            if let Some((text, colour)) = shield.status {
                parts.push(words(painter, &text, strong(11.0), colour, WITHIN, 2, String::new()));
            }
        }
        if let Some((text, next)) = super::stockpile(&game.sim, u).filter(|_| alone) {
            parts.push(bar(painter, STOCK, next, caution(), &text, 1, String::new()));
        }
        // (A shot it cannot store the price of, or one waiting for it; and its duty, told of a single unit here: of
        // several the screen says how many are on one.)
        if alone {
            for (text, colour) in super::info::price_lines(game, ty, Some(u)) {
                parts.push(words(painter, &text, strong(11.0), colour, APART, 1, text.clone()));
            }
            if let Some(duty) = game.duty_of(u.id) {
                parts.push(words(painter, &tf("ON DUTY · {duty}", &[("duty", &t(crate::game::duty::label(duty)))]), strong(11.0), pal().live, APART, 2, String::new()));
            }
        }
        // What it makes and uses a second now, and what the buildings beside it give it.
        let beside = if alone && game.may_inspect(u.owner) && u.is_complete() { super::adjacency::card_lines(game, u) } else { Vec::new() };
        let mut tip = vec![if alone { t("What it makes and uses a second now").to_string() } else { t("What they make and use a second now, all together").to_string() }];
        tip.extend(beside.iter().cloned());
        self.flow_parts(painter, of, &tip.join("\n"), &mut parts);
        if !beside.is_empty() {
            parts.push(words(painter, &beside.join("  ·  "), body(11.5), pal().good, WITHIN, 6, beside.join("\n")));
        }
        // What the kind is good for: as many of its figures as have room.
        for (k, figure) in super::info::summary_figures(game, ty, alone.then_some(u)).into_iter().enumerate() {
            let galley = figure.on_a_line(painter, 11.5);
            parts.push(Part { gap: if k == 0 { APART } else { WITHIN + 2.0 }, wide: galley.size().x, need: 4, what: What::Words(galley, figure.hover.unwrap_or_default()) });
        }
        // (Last, as they come and go: nothing on the line moves for them.)
        for (k, which) in narrowing(of).into_iter().filter(|&(_, _, _, many)| many > 0 && many < of.many).enumerate() {
            let switch = switch(painter, which);
            parts.push(Part { gap: if k == 0 { APART } else { switch.gap }, ..switch });
        }
        parts
    }

    /// Several kinds': how many, their health together, the switches that narrow them down, and what they make and use.
    fn of_many_kinds(&self, ui: &egui::Ui, of: &SelectionSummary) -> Vec<Part> {
        let painter = ui.painter();
        let mut parts = vec![name_part(painter, upper(&tf("{n} units", &[("n", &of.many)]))), self.health_part(ui, of)];
        parts.extend(narrowing(of).into_iter().map(|which| switch(painter, which)));
        if let Some(text) = on_duty(of) {
            parts.push(words(painter, &text, strong(11.0), pal().live, APART, 2, String::new()));
        }
        self.flow_parts(painter, of, t("What they make and use a second now, all together"), &mut parts);
        parts.push(words(painter, &tf("{n} kinds of unit", &[("n", &of.kinds.len())]), body(12.0), pal().steel, APART, 5, String::new()));
        parts
    }

    /// The selection's health together: its bar and its figures, which count rather than jump.
    fn health_part(&self, ui: &egui::Ui, of: &SelectionSummary) -> Part {
        let health = counted(ui.ctx(), egui::Id::new("standing health"), self.card_of.1, of.health).min(of.max_health);
        let share = if of.max_health > 0.0 { (health / of.max_health).clamp(0.0, 1.0) } else { 1.0 };
        let figures = |now: f32| format!("{} / {}", grouped(now.round() as u64), grouped(of.max_health.round() as u64));
        let mut part = bar(ui.painter(), HEALTH, share, hud_skin::health_color(share), &figures(health), 0, format!("{} {}", t("HEALTH"), figures(of.health)));
        // (As wide as with all of it: what stands after it does not move as it goes.)
        part.wide = HEALTH + WITHIN + galley(ui.painter(), &figures(of.max_health), value(11.5), Color32::WHITE).size().x;
        part
    }

    /// What the selection makes and uses of each a second, made less used.
    fn flow_parts(&self, painter: &egui::Painter, of: &SelectionSummary, tip: &str, parts: &mut Vec<Part>) {
        let rows = super::figure_rows(&of.flows);
        let tip = std::iter::once(tip.to_string()).chain(rows.iter().map(|row| super::figure_job(row).text)).collect::<Vec<_>>().join("\n");
        for (k, row) in rows.iter().enumerate() {
            let galley = painter.layout_job(super::net_job(row));
            parts.push(Part { gap: if k == 0 { APART } else { WITHIN + 2.0 }, wide: galley.size().x, need: 3, what: What::Words(galley, tip.clone()) });
        }
    }

    /// The player's units by group along `rect`'s right end, each a picture with its size (the Commander's: its health): a
    /// click takes the group, a double click looks at it, one on the lamp of those idle takes the next of them. Where they
    /// begin.
    fn group_chips(&mut self, ui: &mut egui::Ui, rect: Rect, vfs: &Vfs, game: &mut Game) -> f32 {
        let key = (game.hud_player(), game.sim.tick / FORCES_EVERY, game.shown_version);
        let forces = self.forces_now(game, key);
        let mut x = rect.right();
        let mut clicked = None;
        for (k, force) in forces.iter().enumerate().rev() {
            let wide = PICTURE + CHIP + chip_figures(ui.painter(), force).map_or(0.0, |(wide, _)| wide) + if force.idle > 0 { 9.0 } else { 0.0 };
            let place = Rect::from_min_max(pos2(x - wide, rect.top() + 1.0), pos2(x, rect.bottom() - 1.0));
            if let Some(click) = self.group_chip(ui, place, vfs, game, force) {
                clicked = Some((k, click));
            }
            x -= wide + 2.0;
        }
        if let Some((k, click)) = clicked {
            act_on_force(game, &forces[k], click);
        }
        self.forces_cache = Some((key, forces));
        if x < rect.right() {
            ui.painter().add(metal::seam_down((x - 5.0).round() + 0.5, rect.y_range().shrink(4.0)));
            x -= APART;
        }
        x
    }

    fn group_chip(&mut self, ui: &mut egui::Ui, rect: Rect, vfs: &Vfs, game: &Game, f: &Force) -> Option<ForceClick> {
        let ctx = ui.ctx().clone();
        let active = !game.spectator;
        let resp = ui.interact(rect, ui.id().with(("group", f.group as u8)), if active { egui::Sense::click() } else { egui::Sense::hover() });
        let name = t(f.group.label());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, active, f.selected >= f.ids.len(), format!("{name}: {}", f.ids.len())));
        // (The group the selection is: lit, a green line along its foot; one it has some of, the line.)
        let all = f.selected > 0 && f.selected >= f.ids.len();
        if all {
            ui.painter().rect_filled(rect, 0.0, pal().live_deep.gamma_multiply(0.8));
        }
        if active && resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, Color32::from_white_alpha(if resp.is_pointer_button_down_on() { 9 } else { 20 }));
        }
        let picture = Rect::from_center_size(pos2(rect.left() + 3.0 + PICTURE / 2.0, rect.center().y), vec2(PICTURE, PICTURE));
        match f.picture().and_then(|ty| self.unit_pic(&ctx, vfs, game, ty, PICTURE)) {
            Some(pic) => pic.paint(ui.painter(), picture, Color32::WHITE),
            None => {
                ui.painter().rect_filled(picture, 0.0, pal().inset);
            }
        }
        ui.painter().add(pic_frame(picture, false));
        let share = f.whole();
        let worn = share < 0.995;
        let mut idle = None;
        if let Some((wide, figures)) = chip_figures(ui.painter(), f) {
            let left = picture.right() + 5.0;
            let middle = rect.center().y - if worn { 1.5 } else { 0.0 };
            ui.painter().galley(pos2(left, middle - figures.size().y / 2.0), figures, pal().text_bright);
            if worn {
                let foot = Rect::from_min_size(pos2(left, rect.bottom() - 5.0), vec2(wide, 2.0));
                ui.painter().rect_filled(foot, 0.0, Color32::from_black_alpha(170));
                ui.painter().rect_filled(foot.with_max_x(foot.left() + wide * share), 0.0, hud_skin::health_color(share));
            }
            if f.idle > 0 {
                let lamp = pos2(left + wide + 5.5, middle);
                ui.painter().add(metal::lamp(lamp, 2.5, caution(), 1.0));
                idle = Some(Rect::from_center_size(lamp, vec2(12.0, rect.height())));
            }
        }
        if f.selected > 0 {
            ui.painter().rect_filled(rect.with_min_y(rect.bottom() - 2.0), 0.0, if all { pal().live_bright } else { pal().live_dim });
        }
        let mut tip = vec![if f.idle > 0 { format!("{name}  ·  {}", tf("{n} idle", &[("n", &f.idle)])) } else { name.to_string() }];
        if active {
            tip.push(if f.is_the_commander() { game.keys.tip(f.group.tip(), "select_commander") } else { t(f.group.tip()).to_string() });
            tip.push(t("Double-click to look at them").to_string());
        }
        let resp = resp.on_hover_text(tip.join("\n"));
        if !active {
            return None;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.double_clicked() {
            Some(ForceClick::Look)
        } else if resp.clicked() {
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
            let on_idle = idle.zip(resp.interact_pointer_pos()).is_some_and(|(area, at)| area.contains(at));
            Some(if on_idle { ForceClick::NextIdle } else { ForceClick::Select })
        } else {
            None
        }
    }
}

/// A group's size as its chip shows it (the one Commander's: its health, in its colour once it is worn), and the room kept
/// for it: that of as many figures, whichever they are.
fn chip_figures(painter: &egui::Painter, f: &Force) -> Option<(f32, Arc<Galley>)> {
    let share = f.whole();
    let (words, colour) = if f.is_the_commander() {
        (format!("{:.0}%", (share * 100.0).floor()), if share < COMMANDER_WORN { hud_skin::health_color(share) } else { pal().text_bright })
    } else {
        (f.ids.len().to_string(), pal().text_bright)
    };
    let most: String = if f.is_the_commander() { "100%".into() } else { words.chars().map(|_| '8').collect() };
    Some((galley(painter, &most, value(12.0), colour).size().x, galley(painter, &words, value(12.0), colour)))
}

fn galley(painter: &egui::Painter, words: &str, font: egui::FontId, colour: Color32) -> Arc<Galley> {
    painter.layout_no_wrap(words.to_string(), font, colour)
}

fn name_part(painter: &egui::Painter, title: String) -> Part {
    let galley = galley(painter, &title, strong(13.0), hud_skin::name_ink());
    Part { gap: 2.0, wide: galley.size().x, need: 0, what: What::Name(galley) }
}

fn words(painter: &egui::Painter, text: &str, font: egui::FontId, colour: Color32, gap: f32, need: u8, tip: String) -> Part {
    let galley = galley(painter, text, font, colour);
    Part { gap, wide: galley.size().x, need, what: What::Words(galley, tip) }
}

fn bar(painter: &egui::Painter, long: f32, share: f32, colour: Color32, figures: &str, need: u8, tip: String) -> Part {
    let figures = galley(painter, figures, value(11.5), pal().text_bright);
    Part { gap: APART, wide: long + WITHIN + figures.size().x, need, what: What::Bar { long, share, colour, figures, tip } }
}

fn switch(painter: &egui::Painter, which: Narrowing) -> Part {
    let (_, label, _, many) = which;
    let wide = galley(painter, t(label), strong(10.5), Color32::WHITE).size().x + galley(painter, &many.to_string(), display(14.0), Color32::WHITE).size().x + SWITCH_ROOM;
    Part { gap: 5.0, wide, need: 1, what: What::Switch(which) }
}
