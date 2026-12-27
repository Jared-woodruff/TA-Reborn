//! Our allies in the interface: a screen of their own under the top bar's right end, a row each with
//! their army, their Commander and an alarm while they are under attack; and SHARE, what may be sent
//! to them (the panel, and the menu of the top bar and of TA's own interface).

use egui::{Color32, Rect, RichText, Sense, Shape, Vec2 as EVec2, pos2, vec2};
use glam::Vec3;
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::metal;

use super::companion::one_line;
use super::{Clearance, Gift, Hud};
use crate::game::Game;
use crate::hud_skin;
use crate::theme::{pal, strong};

/// How wide the allies' screen is with its frame, how high a row of it, and the line at its foot for those there
/// is no room for.
const WIDE: f32 = 236.0;
const ROW: f32 = 44.0;
const MORE: f32 = 20.0;
/// The room at the screen's right edge, and over and under theirs.
const APART: f32 = 10.0;

/// Which of the allies' rows stand in `room` points: all of them in their order where they fit, else as many as do
/// with the line for the rest under them, those under attack first (`alarmed`).
fn rows_shown(allies: &[u8], alarmed: impl Fn(u8) -> bool, room: f32) -> Vec<u8> {
    let fits = |room: f32| (room / ROW).floor().max(0.0) as usize;
    if allies.len() <= fits(room) {
        return allies.to_vec();
    }
    let mut first: Vec<u8> = allies.to_vec();
    first.sort_by_key(|&a| !alarmed(a));
    first.truncate(fits(room - MORE).max(1));
    first
}

/// The ground of an ally's row while they are under attack: a red light that beats (held with reduced flashes).
pub(super) fn alarm_ground(ctx: &egui::Context, rect: Rect) -> Shape {
    let clock = ctx.input(|i| i.time) as f32;
    let beat = if ta_ui::motion::reduced_flashes(ctx) { 0.7 } else { ctx.request_repaint(); 0.5 + 0.5 * (clock * 6.0).sin() };
    Shape::rect_filled(rect, 0.0, pal().bad_deep.gamma_multiply(0.45 + 0.55 * beat))
}

impl Hud {
    /// Our allies at a glance (the modern interface; not watching): a row each on a screen of their own, with their
    /// colour, their army and their Commander, or UNDER ATTACK while they are; a click looks where they
    /// were attacked, or at their Commander. As many as the battlefield is high for, those under attack
    /// before the others.
    pub(super) fn ally_strip(&mut self, ctx: &egui::Context, game: &mut Game, clear: Clearance) {
        if game.spectator || game.playback.is_some() || game.outcome.is_some() || game.show_players {
            return;
        }
        let allies = game.allies();
        if allies.is_empty() {
            return;
        }
        // What each has: the worth of its army, and its Commander's health and place.
        let players = game.sim.players.len();
        let mut army = vec![0.0f32; players];
        let mut commander: Vec<Option<(f32, Vec3)>> = vec![None; players];
        for u in game.sim.units() {
            if u.dead || !u.is_complete() || !allies.contains(&u.owner) {
                continue;
            }
            let ty = game.sim.unit_type(u);
            if ty.def.is_commander {
                commander[u.owner as usize] = Some(((u.health / u.max_health(ty)).to_f32().clamp(0.0, 1.0), Vec3::from_array(u.pos.to_f32())));
            } else if ty.locomotion != ta_sim::Locomotion::Static && ty.weapons.iter().any(|w| w.is_some()) {
                army[u.owner as usize] += ty.cost_metal.to_f32() + ty.cost_energy.to_f32() / 60.0;
            }
        }
        let now = game.sim.tick as f32 / 30.0;
        let attacked = |a: u8| game.attacks.iter().rev().find(|(_, t, who)| *who == Some(a) && now - *t < 8.0).map(|(at, ..)| *at);
        let (top, inset) = (clear.top + APART, hud_skin::screen_inset());
        let shown = rows_shown(&allies, |a| attacked(a).is_some(), ctx.content_rect().height() - clear.bottom - APART - top - 2.0 * inset);
        let rest: Vec<u8> = allies.iter().copied().filter(|a| !shown.contains(a)).collect();
        let size = vec2(WIDE, 2.0 * inset + shown.len() as f32 * ROW + if rest.is_empty() { 0.0 } else { MORE });
        let mut look = None;
        egui::Area::new(egui::Id::new("ally_strip")).anchor(egui::Align2::RIGHT_TOP, [-APART, top]).interactable(true).show(ctx, |ui| {
            let (screen, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().add(hud_skin::screen(ctx, screen));
            let glass = screen.shrink(inset);
            for (i, &a) in shown.iter().enumerate() {
                let row = Rect::from_min_size(glass.min + vec2(0.0, i as f32 * ROW), vec2(glass.width(), ROW));
                let (name, attacked) = (game.player_label(a), attacked(a));
                let commander = commander[a as usize];
                let response = ui.interact(row, ui.id().with(("ally", a)), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, if attacked.is_some() { format!("{name}, {}", t("UNDER ATTACK")) } else { name.to_string() }));
                let p = ui.painter();
                if attacked.is_some() {
                    p.add(alarm_ground(ctx, row));
                }
                if response.hovered() {
                    p.rect_filled(row, 0.0, Color32::from_white_alpha(16));
                }
                if i > 0 {
                    p.add(metal::seam(row.x_range().shrink(6.0), row.top()));
                }
                let colour = crate::palette::team_color(game.sim.players[a as usize].color);
                crate::palette::bar_on_glass(p, Rect::from_min_size(row.min + vec2(4.0, 6.0), vec2(4.0, ROW - 12.0)), colour);
                let (left, right) = (row.left() + 15.0, row.right() - 8.0);
                let title = one_line(p, name.to_string(), strong(13.0), pal().text_bright, right - left);
                p.galley(pos2(left, row.top() + 5.0), title, pal().text_bright);
                let worth = army[a as usize];
                let worth = if worth >= 1000.0 { format!("{:.1}k", worth / 1000.0) } else { format!("{worth:.0}") };
                let (line, tone) = match commander {
                    _ if attacked.is_some() => (t("UNDER ATTACK").to_string(), pal().bad),
                    Some((health, _)) => (tf("ARMY {army} · COMMANDER {health}%", &[("army", &worth), ("health", &((health * 100.0).round() as i32))]), pal().steel),
                    None => (tf("ARMY {army}", &[("army", &worth)]), pal().steel),
                };
                let line = one_line(p, line, strong(10.5), tone, right - left);
                p.galley(pos2(left, row.top() + 21.0), line, tone);
                // (Their Commander's health, along the row's foot.)
                if let Some((health, _)) = commander {
                    let bar = Rect::from_min_max(pos2(left, row.bottom() - 8.0), pos2(right, row.bottom() - 5.0));
                    p.rect_filled(bar, 0.0, Color32::from_black_alpha(150));
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * health, bar.height())), 0.0, hud_skin::health_color(health));
                }
                ta_ui::widgets::focus_ring(ui, &response, row.shrink(4.0));
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if attacked.is_some() { t("Look where they are under attack") } else { t("Look at their Commander") });
                if response.clicked() {
                    look = attacked.or(commander.map(|c| c.1));
                }
            }
            if !rest.is_empty() {
                let foot = Rect::from_min_max(pos2(glass.left(), glass.bottom() - MORE), glass.max);
                ui.painter().add(metal::seam(foot.x_range().shrink(6.0), foot.top()));
                ui.painter().text(foot.center(), egui::Align2::CENTER_CENTER, tf("+{n} MORE", &[("n", &rest.len())]), strong(10.5), pal().steel);
                ui.interact(foot, ui.id().with("more allies"), Sense::hover()).on_hover_ui(|ui| {
                    for a in rest {
                        ui.label(game.player_label(a));
                    }
                });
            }
        });
        if let Some(at) = look {
            game.focus_request = Some(at);
        }
    }

    /// The share panel (TA's H): resources and the selected units for an ally.
    pub(super) fn share_panel(&mut self, ctx: &egui::Context, game: &mut Game, clear: Clearance) {
        if !game.share_panel {
            return;
        }
        if game.allies().is_empty() || game.spectator {
            game.share_panel = false;
            return;
        }
        let mut close = false;
        // (Beside the allies' screen, which says how those stand that it goes to; in a window too short for
        // it, it scrolls.)
        let screen = ctx.content_rect();
        let (right, top) = (if self.classic { 14.0 } else { WIDE + 2.0 * APART }, clear.top + APART);
        egui::Area::new(egui::Id::new("share_panel")).anchor(egui::Align2::RIGHT_TOP, [-right, top]).order(egui::Order::Foreground).show(ctx, |ui| {
            let subtitle = game.keys.tip(n("WITH YOUR ALLIES · {key} CLOSES"), "share");
            let page = ta_ui::panel::Panel::new("SHARE").subtitle(&subtitle).width(SHARE).exit(ta_ui::panel::Exit::Close).max_height(screen.height() - top - 8.0);
            let response = page.show(ui, |ui| {
                ui.set_width(SHARE);
                // What goes to them on its own (TA's +sharemetal and +shareenergy), as the last
                // change says (a second, made before the first came, is made on it).
                let mut s = game.sharing();
                let before = s;
                ui.label(RichText::new(t("SPARE RESOURCES GO TO YOUR ALLIES")).font(crate::theme::strong(11.0)).color(pal().steel));
                ui.horizontal(|ui| {
                    let keep = |k: Option<ta_sim::Fx>| k.map(|k| tf(" (above {n})", &[("n", &format!("{:.0}", k.to_f32()))])).unwrap_or_default();
                    crate::theme::check_words(ui, &mut s.metal, &format!("{}{}", t("Metal"), keep(s.keep_metal)))
                        .on_hover_text(t("What your storage cannot hold goes to allies with room (+setsharemetal N shares everything above N)"));
                    ui.add_space(8.0);
                    crate::theme::check_words(ui, &mut s.energy, &format!("{}{}", t("Energy"), keep(s.keep_energy)))
                        .on_hover_text(t("What your storage cannot hold goes to allies with room (+setshareenergy N shares everything above N)"));
                });
                if s != before {
                    game.issue(ta_sim::Command::SetSharing { player: game.local_player, sharing: s });
                }
                ta_ui::panel::rule(ui);
                match share_menu(ui, game) {
                    Some(Gift::Resources(a, m, e)) => self.share = Some((a, m, e)),
                    Some(Gift::Units(a)) => self.give = Some(a),
                    None => {}
                }
            });
            close = response.exit;
        });
        if close {
            game.share_panel = false;
        }
    }
}

/// How wide SHARE's contents are.
const SHARE: f32 = 340.0;

/// What may be sent to an ally: whose it is to be, picked once (with several, a button each in their
/// colour), the amounts, and the selected units.
pub(crate) fn share_menu(ui: &mut egui::Ui, game: &Game) -> Option<Gift> {
    let allies = game.allies();
    let picked_id = egui::Id::new("share_with");
    let mut to = ui.data(|d| d.get_temp::<u8>(picked_id)).filter(|a| allies.contains(a)).or(allies.first().copied())?;
    let width = SHARE.min(ui.available_width().max(260.0));
    let gap = 6.0;
    let half = (width - gap) / 2.0;
    ui.spacing_mut().item_spacing = EVec2::splat(gap);
    let side = |a: u8| game.sim.players.get(a as usize).map_or("", |p| td(&p.side)).to_string();
    let colour = |a: u8| game.sim.players.get(a as usize).map_or(Color32::WHITE, |p| crate::palette::team_color(p.color));
    if let [only] = allies[..] {
        ui.horizontal(|ui| {
            let (chip, _) = ui.allocate_exact_size(EVec2::splat(10.0), egui::Sense::hover());
            ui.painter().rect_filled(chip, 0.0, colour(only));
            ui.add(egui::Label::new(RichText::new(format!("{} · {}", game.player_label(only), side(only))).strong()).truncate());
        });
    } else {
        for row in allies.chunks(2) {
            ui.horizontal(|ui| {
                for &a in row {
                    let chosen = a == to;
                    if ally_button(ui, &game.player_label(a), &side(a), colour(a), chosen, EVec2::new(half, 26.0)).clicked() {
                        to = a;
                        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                    }
                }
            });
        }
    }
    ui.data_mut(|d| d.insert_temp(picked_id, to));
    ui.add_space(2.0);
    let mut gift = None;
    for row in [[(100, 0), (500, 0)], [(0, 1000), (0, 5000)]] {
        ui.horizontal(|ui| {
            for (m, e) in row {
                let label = if m > 0 { tf("{n} metal", &[("n", &m)]) } else { tf("{n} energy", &[("n", &e)]) };
                if ui.add(ta_ui::widgets::ActionButton::secondary(&label).size(half, 28.0)).clicked() {
                    gift = Some(Gift::Resources(to, m, e));
                }
            }
        });
    }
    let count = game.selection.len();
    let label = if count <= 1 { t("Give the selected unit").to_string() } else { tf("Give the {n} selected units", &[("n", &count)]) };
    let give = ui.add_enabled(count > 0, ta_ui::widgets::ActionButton::secondary(&label).size(width, 28.0));
    if give.on_hover_text(t("They change sides with their orders dropped; Commanders stay with you")).on_disabled_hover_text(t("Select units of yours to give them")).clicked() {
        gift = Some(Gift::Units(to));
    }
    gift
}

/// An ally to pick: their colour, their name and, where there is room for it whole, their side (else in
/// its tip), its glass alight while they are the one.
fn ally_button(ui: &mut egui::Ui, name: &str, side: &str, colour: Color32, chosen: bool, size: EVec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, chosen, name));
    let (hot, down) = (response.hovered() || response.has_focus(), response.is_pointer_button_down_on());
    let painter = ui.painter();
    painter.add(ta_ui::metal::slab_slim(ui.ctx(), rect, if chosen { ta_ui::metal::Slab::Main } else { ta_ui::metal::Slab::Plain }, if hot { 1.0 } else { 0.0 }, down));
    painter.rect_filled(Rect::from_min_size(rect.min + EVec2::new(5.0, 5.0), EVec2::new(4.0, rect.height() - 10.0)), 0.0, colour);
    let ink = if down { pal().on_live } else if chosen { pal().text_bright } else { pal().text };
    let room = rect.width() - 21.0;
    let named = || egui::text::LayoutJob::single_section(name.to_string(), egui::TextFormat::simple(crate::theme::strong(12.5), ink));
    let mut both = named();
    both.append(side, 7.0, egui::TextFormat::simple(crate::theme::strong(10.5), if down { pal().on_live } else if chosen { pal().text } else { pal().steel }));
    let words = painter.layout_job(both);
    let whole = words.size().x <= room;
    let words = if whole { words } else { painter.layout_job(egui::text::LayoutJob { wrap: egui::text::TextWrapping::truncate_at_width(room), ..named() }) };
    painter.galley(egui::pos2(rect.left() + 14.0, rect.center().y - words.size().y / 2.0), words, ink);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if whole { response } else { response.on_hover_text(format!("{name} · {side}")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However many allies there are, their screen ends within the battlefield; those there is no room for give
    /// way to those under attack, and with room for all each keeps its place whoever is attacked.
    #[test]
    fn the_allies_rows_keep_to_the_battlefield() {
        let tall = |n: usize, all: usize| n as f32 * ROW + if n < all { MORE } else { 0.0 };
        for room in [120.0, 213.0, 317.0, 600.0] {
            for count in 1..=9u8 {
                let allies: Vec<u8> = (1..=count).collect();
                let shown = rows_shown(&allies, |_| false, room);
                assert!(!shown.is_empty() && tall(shown.len(), allies.len()) <= room, "{count} allies in {room}: {}", shown.len());
                assert!(allies.starts_with(&shown), "in their order: {shown:?}");
                // The last of them under attack: always among those shown.
                let alarmed = rows_shown(&allies, |a| a == count, room);
                assert_eq!(alarmed.len(), shown.len());
                assert!(alarmed.contains(&count));
                if shown.len() == allies.len() {
                    assert_eq!(alarmed, allies);
                }
            }
        }
        // (One at least, whatever the room.)
        assert_eq!(rows_shown(&[3, 4], |a| a == 4, 10.0), [4]);
    }
}
