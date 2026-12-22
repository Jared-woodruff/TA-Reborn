//! The companion screen when watching the battle rather than playing it (a replay, spectating, a
//! beaten player watching their team fight on): a caster's console over the players head to head,
//! so that the battle window can be streamed clean.
//!
//! At the top, whether it is a replay or live and where (a replay's time and end over its
//! timeline, the big moments marked, its transport and speed); whose eyes (everything, or a
//! player's: a click on their card), the camera following the action, the cast's view. Under it a
//! card for every player, those still in first by their army's worth, the defeated after: their
//! army, what they make a second, their units and kills, what their factories build. Under the
//! cards, a tab each: what every player's factories build; the replay's big moments, each a click
//! away (SEEK); the action, the fights now and the notable kills (LOOK). The page's ECONOMY and
//! FORCES say whose figures they show ([`heading`]).
//!
//! A beaten player watching their team fight on sees the team's figures only (the enemy's cards
//! say who they are and whether they are still in, nothing more), through the team's eyes.

use std::sync::Arc;

use egui::{Align, Align2, Color32, Galley, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::metal;
use ta_ui::scroll::Behind;
use ta_vfs::Vfs;

use super::cast::Standing;
use super::deck::section;
use super::{Hud, Transport, UnitPic};
use crate::game::{Fight, Game};
use crate::highlights::{Moment, MomentKind};
use crate::theme::*;

/// A player's card (points): its height; its pictures of what is being built, their step, and
/// how many go beside its figures; the line it takes for them when they do not fit there; a
/// defeated player's card; the gap between cards.
const CARD: f32 = 46.0;
const PICTURE: f32 = 20.0;
const PICTURE_STEP: f32 = 23.0;
const BESIDE: usize = 3;
const BELOW: f32 = 24.0;
const DEFEATED: f32 = 28.0;
const CARD_GAP: f32 = 4.0;
/// A heading's height (`deck::section`), with the gap under it.
const HEADING: f32 = 22.0;
/// The least the tabs under the cards are given: their switch and two rows.
const TABS_LEAST: f32 = 112.0;
/// How often (ticks) the fights are looked for again; how many fights and kills the action lists.
const FIGHTS_EVERY: u64 = 15;
const FIGHTS_SHOWN: usize = 4;
const KILLS_SHOWN: usize = 8;
/// A row of the tabs' lists, and a LOOK or SEEK button's width.
const ROW: f32 = 30.0;
const BUTTON: f32 = 46.0;
/// The least room the replay's speed takes beside its transport (as a drop-down list).
const SPEED_LEAST: f32 = 56.0;

/// Whether the companion screen watches `game` (a replay, spectating) rather than plays it.
pub(super) fn watching(game: &Game) -> bool {
    watches(game.spectator, game.playback.as_ref().map(|p| p.resume))
}

/// [`watching`] from what decides it: whether the player is a spectator, and the record being
/// played back, if one is (`Some(resume)`). A saved game catching up with its battle is the
/// player's own, not watched (as the HUD has it, its control groups): every player's figures are
/// in its record, and none may be shown.
fn watches(spectator: bool, playback: Option<bool>) -> bool {
    spectator || playback == Some(false)
}

/// Whose figures the page's plates show while watching: that player's name and colour. None
/// while playing: they are the player's own.
pub(super) fn whose(game: &Game) -> Option<(String, Color32)> {
    if !watching(game) {
        return None;
    }
    let p = game.hud_player();
    let player = game.sim.players.get(p as usize)?;
    Some((name(game, &game.watched_names(), p), super::cast::readable(crate::palette::team_color(player.color))))
}

/// A plate's heading (`title`), as `deck::section` draws one, saying whose figures it shows
/// while watching: their colour's mark and their name at its right ([`whose_mark`]).
pub(super) fn heading(ui: &mut egui::Ui, title: &str, game: &Game) {
    if whose(game).is_none() {
        section(ui, title);
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(ta_ui::widgets::caption(title).color(pal().accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            whose_mark(ui, game);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
            ui.painter().add(metal::seam(rect.x_range(), rect.center().y.round()));
        });
    });
}

/// Whose figures a plate shows while watching ([`whose`]), in its heading's row as laid out from
/// the right (beside the heading's switches, if it has some): their name, and their colour's mark
/// at its left. Nothing while playing.
pub(super) fn whose_mark(ui: &mut egui::Ui, game: &Game) {
    let Some((who, colour)) = whose(game) else { return };
    let galley = one_line(ui.painter(), who, strong(12.0), colour, (ui.available_width() * 0.7).max(40.0));
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, colour);
    let (mark, _) = ui.allocate_exact_size(vec2(4.0, 13.0), Sense::hover());
    ui.painter().rect_filled(mark, 1.0, colour);
}

/// A player as the page names them (`names`: `Game::watched_names`, players named alike told
/// apart): a beaten player watching their team is "You", as they were.
fn name(game: &Game, names: &[String], player: u8) -> String {
    if game.team_bound() == Some(player) { t("You").to_string() } else { names.get(player as usize).cloned().unwrap_or_else(|| game.player_label(player)) }
}

/// "12:40" of battle (an hour or more: "1:02:40").
fn clock(tick: u64) -> String {
    let s = tick / 30;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// 12,345.
fn grouped(v: f32) -> String {
    ta_ui::i18n::grouped(v.max(0.0).round() as u64)
}

/// "1 unit", "12 units".
fn units(count: u32) -> String {
    if count == 1 { t("1 unit").to_string() } else { tf("{count} units", &[("count", &count)]) }
}

/// "1 kill", "12 kills".
fn kills(count: u64) -> String {
    if count == 1 { t("1 kill").to_string() } else { tf("{n} kills", &[("n", &count)]) }
}

/// `text` on one line `room` wide: smaller, to four fifths of its size, then cut short with an
/// ellipsis.
fn one_line(painter: &egui::Painter, text: String, font: egui::FontId, colour: Color32, room: f32) -> Arc<Galley> {
    let width = painter.layout_no_wrap(text.clone(), font.clone(), colour).size().x;
    let size = if width <= room { font.size } else { (font.size * room / width).max(font.size * 0.8) };
    let mut job = egui::text::LayoutJob::simple(text, egui::FontId::new(size, font.family), colour, room.max(1.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// The order of the players' cards (`players`: each one's number, whether they are out, their
/// army's worth, none when it is not ours to see): those still in first, the largest army first
/// (then those whose army is not ours to see: an order by it would tell it), then the defeated;
/// in their seats' order where equal, and the defeated in theirs.
fn card_order(players: &[(u8, bool, Option<f32>)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..players.len()).collect();
    order.sort_by(|&a, &b| {
        let (pa, out_a, army_a) = players[a];
        let (pb, out_b, army_b) = players[b];
        let worth = |out: bool, army: Option<f32>| if out { 0.0 } else { army.unwrap_or(-1.0) };
        out_a.cmp(&out_b).then(worth(out_b, army_b).total_cmp(&worth(out_a, army_a))).then(pa.cmp(&pb))
    });
    order
}

/// How a card holds the pictures of what is being built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pictures {
    /// This many beside its figures.
    Beside(usize),
    /// This many on a line of their own under them.
    Below(usize),
}

/// A card's height and pictures, `room` wide, its figures `figures` wide, `making` things being
/// built: as many pictures as fit beside the figures (three at most); when none fits there (a
/// narrow column, a longer language), a line of their own under them. A defeated player's
/// card, or one whose figures are not ours to see, holds none.
fn card_shape(figures: f32, room: f32, making: usize, defeated: bool) -> (f32, Pictures) {
    if defeated {
        return (DEFEATED, Pictures::Beside(0));
    }
    if making == 0 {
        return (CARD, Pictures::Beside(0));
    }
    let beside = (room - figures - 8.0).div_euclid(PICTURE_STEP).max(0.0) as usize;
    if beside >= 1 {
        return (CARD, Pictures::Beside(beside.min(BESIDE).min(making)));
    }
    let below = ((room + PICTURE_STEP - PICTURE) / PICTURE_STEP).floor().max(1.0) as usize;
    (CARD + BELOW, Pictures::Below(below.min(making)))
}

/// How the room under the console (`room`) goes between the cards (`cards`: each one's height,
/// in their order; their heading over them) and the tabs: the cards all they want and the tabs
/// the rest; short of room, as many whole cards as leave the tabs their least (the first at
/// least; the others scrolled to) and the tabs the rest; with no room for both, all to the cards.
fn split(room: f32, cards: &[f32]) -> (f32, f32) {
    let wanted = HEADING + cards.iter().map(|h| h + CARD_GAP).sum::<f32>();
    if room - wanted >= TABS_LEAST {
        return (wanted, room - wanted);
    }
    let first = HEADING + cards.first().map_or(0.0, |h| h + CARD_GAP);
    if room < first + TABS_LEAST {
        return (room, 0.0);
    }
    let mut used = first;
    for h in cards.iter().skip(1) {
        if used + h + CARD_GAP > room - TABS_LEAST {
            break;
        }
        used += h + CARD_GAP;
    }
    (used, room - used)
}

/// The players plate's own: the tab chosen under the cards (none yet: a replay's moments, or
/// the action), the fights as last found, with when, and whether it has been drawn (a capture's
/// choices taken).
#[derive(Default)]
pub(super) struct Watch {
    tab: Option<Tab>,
    fights: Option<(u64, Vec<Fight>)>,
    drawn: bool,
}

/// Captures: the tab first shown under the cards (`TA_COMPANION_TAB=production|moments|action`)
/// and the player first watched (`TA_COMPANION_WATCH=<n>`, the player's number from 1, as a
/// click on their card).
fn capture_choices() -> (Option<Tab>, Option<u8>) {
    let tab = std::env::var("TA_COMPANION_TAB").ok().and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
        "production" => Some(Tab::Production),
        "moments" => Some(Tab::Moments),
        "action" => Some(Tab::Action),
        _ => None,
    });
    let watch = std::env::var("TA_COMPANION_WATCH").ok().and_then(|v| v.trim().parse::<u8>().ok()).and_then(|n| n.checked_sub(1));
    (tab, watch)
}

/// Whose eyes a click on `player`'s card leaves the view with (`view_as` before it): theirs, or
/// everything again when they were watched already. A beaten player watching their team
/// (`team_bound`) keeps the team's eyes and picks whose figures the page shows.
fn card_clicked(view_as: Option<u8>, player: u8, team_bound: bool) -> Option<u8> {
    if view_as == Some(player) && !team_bound { None } else { Some(player) }
}

/// The tabs under the players' cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Production,
    Moments,
    Action,
}

impl Watch {
    /// The fights going on (`Game::fights`), looked for again twice a second.
    fn fights(&mut self, game: &Game) -> &[Fight] {
        let tick = game.sim.tick;
        if self.fights.as_ref().is_none_or(|(at, _)| tick < *at || tick >= at + FIGHTS_EVERY) {
            self.fights = Some((tick, game.fights()));
        }
        self.fights.as_ref().map_or(&[], |(_, f)| f.as_slice())
    }
}

/// A card's figures: what they make a second, metal and energy, their units and kills, each
/// laid out in its colour.
fn figures(painter: &egui::Painter, s: &Standing) -> Vec<(Arc<Galley>, Color32)> {
    [(format!("+{:.1}", s.metal), pal().metal_bar), (format!("+{:.0}", s.energy), pal().energy_bar), (units(s.units), pal().text), (kills(s.kills), pal().accent)]
        .into_iter()
        .map(|(text, colour)| (painter.layout_no_wrap(text, strong(11.0), colour), colour))
        .collect()
}

/// The width `galleys` take on a line, `gap` between each two.
fn line_width(galleys: &[(Arc<Galley>, Color32)], gap: f32) -> f32 {
    galleys.iter().map(|(g, _)| g.size().x).sum::<f32>() + gap * galleys.len().saturating_sub(1) as f32
}

/// A small brass button (LOOK, SEEK) over `rect`, lit under the pointer.
fn small_button(ui: &mut egui::Ui, rect: Rect, id: egui::Id, label: &str, hint: &str) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(label)));
    let p = ui.painter();
    let fill = retinted(if response.hovered() { Color32::from_rgb(70, 52, 30) } else { Color32::from_rgb(48, 38, 24) }, AMBER_DEEP, pal().accent_deep);
    p.rect_filled(rect, 2.0, fill);
    p.rect_stroke(rect, 2.0, Stroke::new(1.0, pal().accent.gamma_multiply(0.6)), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, t(label), strong(10.5), pal().accent_bright);
    response.on_hover_text(t(hint)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A replay's speed: a row of choices as the room has it, or a drop-down list.
fn speed(ui: &mut egui::Ui, game: &mut Game) {
    let options: [(f32, &str); 5] = [(0.5, "½×"), (1.0, "1×"), (2.0, "2×"), (4.0, "4×"), (8.0, "8×")];
    // (Lit only at one of these speeds: at another, set with the keys, none is.)
    let mut speed = options.iter().map(|o| o.0).find(|s| (s - game.speed).abs() < 0.01).unwrap_or(game.speed);
    if ta_ui::widgets::segmented(ui, &mut speed, &options).changed() {
        game.speed = speed;
    }
}

/// The heading row of the console: `word` (REPLAY, LIVE) in `colour` (a lamp before it when
/// `lamp`), a seam, and `right` at its end.
fn status_row(ui: &mut egui::Ui, word: &str, colour: Color32, lamp: bool, right: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    let p = ui.painter();
    let mut x = rect.left();
    if lamp {
        let pulse = 0.65 + 0.35 * (ui.ctx().input(|i| i.time) * 3.0).sin() as f32;
        p.add(metal::lamp(pos2(x + 4.0, rect.center().y), 4.0, colour, pulse));
        x += 13.0;
    }
    let caption = ta_ui::widgets::galley(ui, ta_ui::widgets::caption(word).color(colour));
    let caption_width = caption.size().x;
    p.galley(pos2(x, rect.center().y - caption.size().y / 2.0), caption, colour);
    let right = p.layout_no_wrap(right.to_string(), strong(12.5), pal().text_bright);
    let right_x = rect.right() - right.size().x;
    let seam_from = x + caption_width + 8.0;
    if right_x - 8.0 > seam_from {
        p.add(metal::seam((seam_from..=right_x - 8.0).into(), rect.center().y.round()));
    }
    p.galley(pos2(right_x, rect.center().y - right.size().y / 2.0), right, pal().text_bright);
}

impl Hud {
    /// The players plate (watching: a replay, spectating): the caster's console, a card for every
    /// player, and under them the tabs (what everyone builds, a replay's big moments, the action).
    pub(super) fn players_plate(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game) {
        if !std::mem::replace(&mut self.watch.drawn, true) {
            let (tab, watch) = capture_choices();
            self.watch.tab = tab.or(self.watch.tab);
            if let Some(p) = watch.filter(|&p| (p as usize) < game.sim.players.len() && game.may_watch(p)) {
                game.view_as = Some(p);
            }
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        self.console(ui, game);
        ui.add_space(2.0);
        let ctx = ui.ctx().clone();
        let standings: Vec<Standing> = super::cast::standings(game).into_iter().filter(|s| game.setup.players.get(s.player as usize).is_some()).collect();
        let order = card_order(&standings.iter().map(|s| (s.player, s.defeated, game.may_inspect(s.player).then_some(s.army))).collect::<Vec<_>>());
        let names = game.watched_names();
        let width = ui.available_width();
        // The figures each card shows, and so its height (narrower by the scroll bar's lane when
        // they scroll); the room the cards and the tabs have.
        let painter = ui.painter().clone();
        let figure_widths: Vec<Option<f32>> = standings.iter().map(|s| game.may_inspect(s.player).then(|| line_width(&figures(&painter, s), 10.0))).collect();
        let shape = |room: f32| -> Vec<(f32, Pictures)> {
            standings.iter().zip(&figure_widths).map(|(s, figures)| card_shape(figures.unwrap_or(0.0), room, if figures.is_some() { s.making.len() } else { 0 }, s.defeated)).collect()
        };
        let in_order = |shapes: &[(f32, Pictures)]| order.iter().map(|&i| shapes[i].0).collect::<Vec<f32>>();
        let room = ui.available_height();
        let mut shapes = shape(width - 20.0);
        let (mut cards_room, mut tabs_room) = split(room, &in_order(&shapes));
        let wanted = HEADING + shapes.iter().map(|(h, _)| h + CARD_GAP).sum::<f32>();
        if cards_room < wanted - 0.5 {
            shapes = shape(width - 20.0 - ta_ui::scroll::LANE);
            (cards_room, tabs_room) = split(room, &in_order(&shapes));
        }
        // (Each army against the largest of those whose figures are ours to see.)
        let most = standings.iter().filter(|s| game.may_inspect(s.player)).map(|s| s.army).fold(1.0f32, f32::max);
        // The pictures the cards show, asked for first (they need the HUD).
        let mut pics: Vec<((usize, u8), Option<UnitPic>)> = Vec::new();
        for (s, (_, shape)) in standings.iter().zip(&shapes) {
            let shown = match shape {
                Pictures::Beside(k) | Pictures::Below(k) => *k,
            };
            for &(kind, _) in s.making.iter().take(shown) {
                if !pics.iter().any(|(key, _)| *key == (kind, s.player)) {
                    pics.push(((kind, s.player), self.unit_pic_of(&ctx, vfs, game, kind, 22.0, s.player)));
                }
            }
        }
        ui.allocate_ui_with_layout(vec2(width, cards_room), Layout::top_down(Align::Min), |ui| {
            section(ui, "PLAYERS");
            let area = ScrollArea::vertical().id_salt("companion_players").max_height((cards_room - HEADING).max(CARD)).auto_shrink([false, true]);
            ta_ui::scroll::show(ui, area, Behind::Plate, |ui| {
                ui.spacing_mut().item_spacing.y = CARD_GAP;
                for &i in &order {
                    player_card(ui, game, &names, &standings[i], shapes[i], most, &pics);
                }
            });
        });
        if tabs_room > 0.0 {
            ui.allocate_ui_with_layout(vec2(width, ui.available_height()), Layout::top_down(Align::Min), |ui| self.watch_tabs(ui, vfs, game, &names, &standings, &order));
        }
    }

    /// The caster's console: a replay or live, and where; a replay's timeline (its big moments
    /// marked), its transport and speed; whose eyes, the camera following the action, the cast.
    fn console(&mut self, ui: &mut egui::Ui, game: &mut Game) {
        let end = game.playback.as_ref().filter(|p| !p.resume).map(|p| p.end_tick.max(1));
        match end {
            Some(end) => status_row(ui, n("REPLAY"), pal().accent, false, &format!("{} / {}", clock(game.sim.tick), clock(end))),
            None if game.team_bound().is_some() => status_row(ui, n("LIVE"), pal().bad, true, t("YOUR TEAM'S EYES")),
            None => status_row(ui, n("LIVE"), pal().bad, true, t("SPECTATING")),
        }
        if let Some(end) = end {
            let scan = game.replay_scan.as_ref().and_then(|s| s.state().lock().ok().map(|s| s.clone()));
            let width = ui.available_width();
            if let Some(to) = super::timeline(ui, game.sim.tick, end, width, scan.as_ref()) {
                game.seek_replay(to);
            }
            // (A row of its own: the room left beside the transport is known there, as it is not in
            // a row that wraps.)
            let speed_beside = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                // (Two minutes either way where there is room for all of it on one row.)
                let wide = ui.available_width() >= 560.0;
                if wide && super::transport(ui, Transport::Back, t("-2 min").to_string()).on_hover_text(t("Back two minutes")).clicked() {
                    game.seek_replay(game.sim.tick.saturating_sub(30 * 120));
                }
                if super::transport(ui, Transport::Back, t("-30 s").to_string()).on_hover_text(t("Back half a minute")).clicked() {
                    game.seek_replay(game.sim.tick.saturating_sub(30 * 30));
                }
                let pause = game.keys.tip(n("Pause ({key})"), "pause");
                if super::transport(ui, if game.paused { Transport::Play } else { Transport::Pause }, String::new()).on_hover_text(pause).clicked() {
                    game.paused = !game.paused;
                }
                if super::transport(ui, Transport::Ahead, t("+30 s").to_string()).on_hover_text(t("Ahead half a minute")).clicked() {
                    game.skip_replay(30 * 30);
                }
                if wide && super::transport(ui, Transport::Ahead, t("+2 min").to_string()).on_hover_text(t("Ahead two minutes")).clicked() {
                    game.skip_replay(30 * 120);
                }
                // The speed: beside them, a row of choices where there is room for it, else a
                // drop-down list (the segments' own); under them with no room even for that.
                let beside = ui.available_width() >= SPEED_LEAST;
                if beside {
                    speed(ui, game);
                }
                beside
            });
            if !speed_beside.inner {
                speed(ui, game);
            }
        }
        // Whose eyes: everything (a player's: a click on their card); the camera; the cast.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if game.sees_everything() && ta_ui::widgets::chip(ui, n("SEE ALL"), game.view_as.is_none()).on_hover_text(t("Everything, no fog of war. A click on a player's card sees through their eyes")).clicked() {
                game.view_as = None;
            }
            if ta_ui::widgets::chip(ui, n("FOLLOW"), game.action_camera).on_hover_text(t("The camera goes where the fighting is; scrolling takes back control")).clicked() {
                game.action_camera = !game.action_camera;
            }
            // (Not for a beaten player watching their team: the cast shows every player's figures.)
            if game.team_bound().is_none() && ta_ui::widgets::chip(ui, n("CAST"), game.cast).on_hover_text(t("A broadcast's view: the players head to head, the notable kills, and a camera that directs itself")).clicked() {
                game.cast = !game.cast;
                if game.cast {
                    game.action_camera = true;
                }
            }
        });
    }

    /// The tabs under the cards: what every player's factories build, a replay's big moments,
    /// the action (the fights now, the notable kills).
    fn watch_tabs(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, names: &[String], standings: &[Standing], order: &[usize]) {
        let replay = game.playback.as_ref().is_some_and(|p| !p.resume);
        let mut tab = self.watch.tab.filter(|&t| t != Tab::Moments || replay).unwrap_or(if replay { Tab::Moments } else { Tab::Action });
        let options: Vec<(Tab, &str)> = [(Tab::Production, n("PRODUCTION")), (Tab::Moments, n("MOMENTS")), (Tab::Action, n("ACTION"))].into_iter().filter(|&(t, _)| t != Tab::Moments || replay).collect();
        if ta_ui::widgets::segmented_fill(ui, &mut tab, &options).changed() {
            self.watch.tab = Some(tab);
        }
        let area = ScrollArea::vertical().id_salt(("companion_watch_tab", tab as u8)).auto_shrink([false, false]);
        match tab {
            Tab::Production => {
                let pics = self.production_pictures(ui.ctx(), vfs, game, standings);
                ta_ui::scroll::show(ui, area, Behind::Plate, |ui| production(ui, game, names, standings, order, &pics));
            }
            Tab::Moments => {
                ta_ui::scroll::show(ui, area, Behind::Plate, |ui| moments(ui, game));
            }
            Tab::Action => {
                let fights = self.watch.fights(game).iter().take(FIGHTS_SHOWN).copied().collect::<Vec<_>>();
                let kills: Vec<(crate::game::KillNote, glam::Vec3)> = game.told.kills.iter().rev().take(KILLS_SHOWN).copied().collect();
                let ctx = ui.ctx().clone();
                let mut pics: Vec<((usize, u8), Option<UnitPic>)> = Vec::new();
                for (k, _) in &kills {
                    for key in [Some((k.victim, k.victim_owner)), k.killer].into_iter().flatten() {
                        if !pics.iter().any(|(p, _)| *p == key) {
                            pics.push((key, self.unit_pic_of(&ctx, vfs, game, key.0, 22.0, key.1)));
                        }
                    }
                }
                ta_ui::scroll::show(ui, area, Behind::Plate, |ui| action(ui, game, &fights, &kills, &pics));
            }
        }
    }

    /// The pictures of what every player's factories build, for the production tab.
    fn production_pictures(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &Game, standings: &[Standing]) -> Vec<((usize, u8), Option<UnitPic>)> {
        let mut pics: Vec<((usize, u8), Option<UnitPic>)> = Vec::new();
        for s in standings.iter().filter(|s| game.may_inspect(s.player)) {
            // (Every kind the tab shows, and so every kind on the cards.)
            for &(kind, _, _) in &s.kinds {
                if !pics.iter().any(|(key, _)| *key == (kind, s.player)) {
                    pics.push(((kind, s.player), self.unit_pic_of(ctx, vfs, game, kind, 26.0, s.player)));
                }
            }
        }
        pics
    }
}

/// A picture of `pics` (by kind and player) over `r`, a recess where there is none.
fn picture(p: &egui::Painter, pics: &[((usize, u8), Option<UnitPic>)], key: (usize, u8), r: Rect) {
    match pics.iter().find(|(k, _)| *k == key).and_then(|(_, pic)| *pic) {
        Some(pic) => pic.paint(p, r, Color32::WHITE),
        None => {
            p.rect_filled(r, 2.0, pal().inset);
        }
    }
}

/// A player's card: their colour, name and side, their army's worth (against the largest,
/// `most`, under the name); what they make a second, their units and kills; what their factories
/// build (`shape`: beside the figures or under them). Defeated, their name dimmed and OUT. A click
/// sees through their eyes, again everything; a beaten player watching their team picks whose
/// figures among it, and sees nothing of the enemy's but who they are.
#[allow(clippy::too_many_arguments)]
fn player_card(ui: &mut egui::Ui, game: &mut Game, names: &[String], s: &Standing, shape: (f32, Pictures), most: f32, pics: &[((usize, u8), Option<UnitPic>)]) {
    let (height, pictures) = shape;
    let open = game.may_inspect(s.player);
    let watched = game.view_as == Some(s.player) || game.team_bound().is_some() && game.hud_player() == s.player;
    let can_watch = game.may_watch(s.player) && !s.defeated;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), if can_watch { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, can_watch, watched, name(game, names, s.player)));
    let hovered = can_watch && response.hovered();
    let p = ui.painter();
    p.rect_filled(rect, 3.0, if hovered { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(70) });
    if watched {
        p.rect_stroke(rect, 3.0, Stroke::new(1.5, pal().accent.gamma_multiply(0.8)), StrokeKind::Inside);
    }
    p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(4.0, height - 8.0)), 1.5, if s.defeated { s.colour.gamma_multiply(0.4) } else { s.colour });
    let left = rect.left() + 12.0;
    let right = rect.right() - 8.0;
    let top = rect.top() + if s.defeated { height / 2.0 } else { 13.0 };
    // The army's worth at the right, under its word.
    let army = (open && !s.defeated).then(|| {
        let value = p.layout_no_wrap(grouped(s.army), strong(13.5), pal().text_bright);
        let word = p.layout_no_wrap(t(n("ARMY")).to_string(), strong(9.5), pal().steel);
        (value, word)
    });
    let army_width = army.as_ref().map_or(0.0, |(v, w)| v.size().x + 5.0 + w.size().x);
    // A defeated player's OUT, where their army was.
    let out = s.defeated.then(|| p.layout_no_wrap(t(n("OUT")).to_string(), strong(10.0), pal().bad));
    let out_width = out.as_ref().map_or(0.0, |g| g.size().x + 12.0);
    let side = p.layout_no_wrap(s.side.clone(), strong(10.0), pal().steel);
    let name_room = (right - left - army_width - out_width - side.size().x - 16.0).max(30.0);
    let name_colour = if s.defeated { pal().steel_dim } else { super::cast::readable(s.colour) };
    let name_galley = one_line(p, name(game, names, s.player), strong(13.5), name_colour, name_room);
    let name_width = name_galley.size().x;
    p.galley(pos2(left, top - name_galley.size().y / 2.0), name_galley, name_colour);
    // (What a player told by their persona is, where there is room for it.)
    if let Some(kind) = &s.told_as {
        let kind = p.layout_no_wrap(kind.clone(), body(10.5), pal().steel_dim);
        let x = left + name_width + 6.0 + side.size().x + 8.0;
        if x + kind.size().x <= right - army_width - out_width - 10.0 {
            p.galley(pos2(x, top - kind.size().y / 2.0 + 1.0), kind, pal().steel_dim);
        }
    }
    p.galley(pos2(left + name_width + 6.0, top - side.size().y / 2.0 + 1.0), side, pal().steel);
    if let Some((value, word)) = army {
        let vx = right - value.size().x;
        p.galley(pos2(vx, top - value.size().y / 2.0), value, pal().text_bright);
        p.galley(pos2(vx - 5.0 - word.size().x, top - word.size().y / 2.0 + 1.0), word, pal().steel);
    }
    if let Some(out) = out {
        let r = Rect::from_min_size(pos2(right - out.size().x - 10.0, top - 9.0), vec2(out.size().x + 10.0, 18.0));
        p.rect(r, 2.0, Color32::from_black_alpha(90), Stroke::new(1.0, pal().bad.gamma_multiply(0.4)), StrokeKind::Inside);
        p.galley(r.center() - out.size() / 2.0, out, pal().bad);
        // Their kills stay theirs to tell, left of it.
        if open {
            let k = p.layout_no_wrap(kills(s.kills), strong(11.0), pal().steel);
            p.galley(pos2(r.left() - 8.0 - k.size().x, top - k.size().y / 2.0), k, pal().steel);
        }
    }
    if s.defeated {
        return;
    }
    // The army against the largest, under the name.
    let bar = Rect::from_min_max(pos2(left, rect.top() + 22.0), pos2(right, rect.top() + 25.0));
    p.rect_filled(bar, 1.0, pal().inset);
    if open {
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * (s.army / most.max(1.0)).clamp(0.0, 1.0), bar.height())), 1.0, s.colour);
    }
    let line = rect.top() + 36.0;
    if !open {
        // (The enemy's, to a beaten player watching their team: who they are, nothing more.)
        p.text(pos2(left, line), Align2::LEFT_CENTER, t("Figures hidden"), body(11.0), pal().steel_dim);
    } else {
        let mut x = left;
        for (g, colour) in figures(p, s) {
            let w = g.size().x;
            p.galley(pos2(x, line - g.size().y / 2.0), g, colour);
            x += w + 10.0;
        }
        let (shown, below) = match pictures {
            Pictures::Beside(k) => (k, false),
            Pictures::Below(k) => (k, true),
        };
        for (j, &(kind, done)) in s.making.iter().take(shown).enumerate() {
            let at = if below { pos2(left + j as f32 * PICTURE_STEP, line + 12.0) } else { pos2(right - PICTURE - (shown - 1 - j) as f32 * PICTURE_STEP, line - PICTURE / 2.0) };
            let r = Rect::from_min_size(at, vec2(PICTURE, PICTURE));
            picture(p, pics, (kind, s.player), r);
            p.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 2.0), vec2(r.width() * done, 2.0)), 0.0, pal().good);
        }
    }
    if can_watch {
        let hint = if game.team_bound().is_some() {
            t("Show this player's economy and forces on the page")
        } else if watched {
            t("Seeing through this player's eyes: a click again sees everything")
        } else {
            t("See through this player's eyes: their fog of war, their economy and forces")
        };
        if response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            game.view_as = card_clicked(game.view_as, s.player, game.team_bound().is_some());
        }
    }
}

/// The production tab: for every player still in (their cards' order) whose figures are ours to
/// see, their factories and what they build, alike kinds together with how many and the furthest
/// along.
fn production(ui: &mut egui::Ui, game: &Game, names: &[String], standings: &[Standing], order: &[usize], pics: &[((usize, u8), Option<UnitPic>)]) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let width = ui.available_width();
    let mut any = false;
    for s in order.iter().map(|&i| &standings[i]).filter(|s| !s.defeated && game.may_inspect(s.player)) {
        any = true;
        // Alike kinds together: (kind, how many, the furthest along), every one (not the card's).
        let kinds = &s.kinds;
        let tile = 26.0;
        let step = tile + 4.0;
        let per_row = ((width - 12.0 + 4.0) / step).floor().max(1.0) as usize;
        let rows = kinds.len().div_ceil(per_row).max(1);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0 + rows as f32 * (tile + 4.0)), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 3.0, Color32::from_black_alpha(55));
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 3.0), vec2(4.0, rect.height() - 6.0)), 1.5, s.colour);
        let idle = s.factories.saturating_sub(s.working);
        let counts = match (s.factories, idle) {
            (0, _) => t("No factories").to_string(),
            (1, 0) => t("1 factory at work").to_string(),
            (f, 0) => tf("{n} factories at work", &[("n", &f)]),
            (f, i) => tf("{n} factories, {idle} idle", &[("n", &f), ("idle", &i)]),
        };
        let counts = p.layout_no_wrap(counts, body(11.0), if idle > 0 { pal().accent_bright } else { pal().steel });
        let name_room = (rect.width() - 24.0 - counts.size().x).max(30.0);
        let who = one_line(p, name(game, names, s.player), strong(12.0), super::cast::readable(s.colour), name_room);
        p.galley(pos2(rect.left() + 10.0, rect.top() + 10.0 - who.size().y / 2.0), who, Color32::WHITE);
        p.galley(pos2(rect.right() - 6.0 - counts.size().x, rect.top() + 10.0 - counts.size().y / 2.0), counts, pal().steel);
        if kinds.is_empty() {
            p.text(pos2(rect.left() + 10.0, rect.top() + 20.0 + tile / 2.0), Align2::LEFT_CENTER, t("Nothing being built"), body(11.0), pal().steel_dim);
            continue;
        }
        for (j, &(kind, count, done)) in kinds.iter().enumerate() {
            let at = pos2(rect.left() + 10.0 + (j % per_row) as f32 * step, rect.top() + 20.0 + (j / per_row) as f32 * (tile + 4.0));
            let r = Rect::from_min_size(at, vec2(tile, tile));
            picture(p, pics, (kind, s.player), r);
            p.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 3.0), vec2(r.width() * done, 3.0)), 0.0, pal().good);
            if count > 1 {
                let badge = p.layout_no_wrap(format!("×{count}"), strong(10.0), pal().text_bright);
                let b = Rect::from_min_size(pos2(r.right() - badge.size().x - 3.0, r.top()), badge.size() + vec2(3.0, 0.0));
                p.rect_filled(b, 2.0, Color32::from_black_alpha(170));
                p.galley(b.min + vec2(1.5, 0.0), badge, pal().text_bright);
            }
        }
    }
    if !any {
        ui.label(egui::RichText::new(t("Nothing being built")).font(body(12.0)).color(pal().steel_dim));
    }
}

/// A big moment's colour, as the replay's timeline marks it.
fn moment_colour(m: &Moment) -> Color32 {
    match m.kind {
        MomentKind::Nuke => Color32::from_rgb(255, 96, 70),
        MomentKind::Commander => Color32::from_rgb(240, 236, 220),
        MomentKind::Battle => pal().accent_bright,
    }
}

/// The moments tab: the replay's big moments as its scan finds them, each at its time with what
/// it cost; the one playing lit, those past dimmed; SEEK jumps to a few seconds before one.
fn moments(ui: &mut egui::Ui, game: &mut Game) {
    let scan = game.replay_scan.as_ref().and_then(|s| s.state().lock().ok().map(|s| s.clone()));
    let Some(scan) = scan else {
        ui.label(egui::RichText::new(t("No big moments in this battle")).font(body(12.0)).color(pal().steel_dim));
        return;
    };
    if scan.marks.is_empty() {
        let text = if scan.finished { t("No big moments in this battle") } else { t("Finding the replay's big moments…") };
        ui.label(egui::RichText::new(text).font(body(12.0)).color(pal().steel_dim));
        return;
    }
    ui.spacing_mut().item_spacing.y = 3.0;
    let width = ui.available_width();
    let now = game.sim.tick;
    for (i, m) in scan.marks.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2(width, ROW + 4.0), Sense::hover());
        let playing = (m.start..=m.end.max(m.start + 90)).contains(&now);
        let past = m.end.max(m.start + 90) < now;
        let p = ui.painter();
        p.rect_filled(rect, 3.0, if playing { Color32::from_white_alpha(16) } else { Color32::from_black_alpha(55) });
        let colour = moment_colour(m);
        let fade = if past { 0.55 } else { 1.0 };
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(3.0, rect.height() - 8.0)), 1.0, colour.gamma_multiply(fade));
        let (title, detail) = crate::highlights::describe(m);
        let mid = rect.center().y;
        p.text(pos2(rect.left() + 9.0, mid - 7.0), Align2::LEFT_CENTER, clock(m.start), strong(11.0), pal().steel.gamma_multiply(fade));
        let room = rect.width() - 9.0 - 46.0 - BUTTON - 10.0;
        let title = one_line(p, t(title).to_string(), strong(11.5), colour.gamma_multiply(fade), room);
        p.galley(pos2(rect.left() + 54.0, mid - 7.0 - title.size().y / 2.0), title, colour);
        let detail = one_line(p, detail, body(11.0), pal().text.gamma_multiply(fade), rect.width() - 9.0 - BUTTON - 10.0);
        p.galley(pos2(rect.left() + 9.0, mid + 8.0 - detail.size().y / 2.0), detail, pal().text);
        let button = Rect::from_min_size(pos2(rect.right() - BUTTON - 4.0, mid - 10.0), vec2(BUTTON, 20.0));
        if small_button(ui, button, ui.id().with(("seek", i)), n("SEEK"), n("Jump to a few seconds before it")).clicked() {
            game.seek_replay(m.start.saturating_sub(90));
        }
    }
}

/// The action tab: the fights going on, the busiest first (how many fire in each, LOOK), and the
/// notable kills lately, newest first (what destroyed what, whose, LOOK).
fn action(ui: &mut egui::Ui, game: &mut Game, fights: &[Fight], kills: &[(crate::game::KillNote, glam::Vec3)], pics: &[((usize, u8), Option<UnitPic>)]) {
    ui.spacing_mut().item_spacing.y = 3.0;
    let width = ui.available_width();
    section(ui, "FIGHTS NOW");
    if fights.is_empty() {
        ui.label(egui::RichText::new(t("No fighting in sight")).font(body(12.0)).color(pal().steel_dim));
    }
    let most = fights.iter().map(|f| f.firing).max().unwrap_or(1).max(1);
    // (Where a LOOK sends the camera, once the rows are drawn.)
    let mut look = None;
    for (i, f) in fights.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2(width, ROW - 4.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 3.0, Color32::from_black_alpha(55));
        let mid = rect.center().y;
        // How fierce, against the fiercest.
        let bar = Rect::from_min_size(pos2(rect.left() + 8.0, mid - 3.0), vec2(48.0, 6.0));
        p.add(metal::well(bar.expand(1.0), pal().inset));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f.firing as f32 / most as f32, bar.height())), 1.0, pal().bad.lerp_to_gamma(pal().accent_bright, 0.35));
        let text = if f.firing == 1 { t("1 unit firing").to_string() } else { tf("{n} units firing", &[("n", &f.firing)]) };
        p.text(pos2(bar.right() + 10.0, mid), Align2::LEFT_CENTER, text, strong(11.5), pal().text);
        let button = Rect::from_min_size(pos2(rect.right() - BUTTON - 4.0, mid - 10.0), vec2(BUTTON, 20.0));
        if small_button(ui, button, ui.id().with(("fight", i)), n("LOOK"), n("Look at the fight")).clicked() {
            look = Some(f.at);
        }
    }
    ui.add_space(4.0);
    section(ui, "KILLS");
    if kills.is_empty() {
        ui.label(egui::RichText::new(t("No notable kills yet")).font(body(12.0)).color(pal().steel_dim));
    }
    let colour = |player: u8| game.sim.players.get(player as usize).map_or(pal().steel, |p| super::cast::readable(crate::palette::team_color(p.color)));
    for (i, (k, at)) in kills.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
        let p = ui.painter();
        let commander = game.sim.types.get(k.victim).def.is_commander;
        p.rect_filled(rect, 3.0, Color32::from_black_alpha(55));
        if commander {
            p.rect_stroke(rect, 3.0, Stroke::new(1.0, pal().accent_bright.gamma_multiply(0.7)), StrokeKind::Inside);
        }
        let mid = rect.center().y;
        p.text(pos2(rect.left() + 6.0, mid), Align2::LEFT_CENTER, clock(k.tick), strong(10.5), pal().steel);
        // Killer (none: drowned, crushed, its own blast), a mark, killed, their colours round them.
        let tile = |p: &egui::Painter, r: Rect, key: (usize, u8)| {
            picture(p, pics, key, r);
            p.rect_stroke(r, 2.0, Stroke::new(1.5, colour(key.1)), StrokeKind::Outside);
        };
        let left = Rect::from_min_size(pos2(rect.left() + 44.0, mid - 11.0), vec2(22.0, 22.0));
        let mark = pos2(left.right() + 8.0, mid);
        if let Some(killer) = k.killer {
            tile(p, left, killer);
            p.add(egui::Shape::convex_polygon(vec![mark + vec2(-3.0, -4.0), mark + vec2(3.0, 0.0), mark + vec2(-3.0, 4.0)], pal().steel, Stroke::NONE));
        }
        let victim = Rect::from_min_size(pos2(mark.x + 8.0, left.top()), vec2(22.0, 22.0));
        tile(p, victim, (k.victim, k.victim_owner));
        let room = rect.right() - BUTTON - 10.0 - victim.right() - 8.0;
        let label = one_line(p, crate::chat::unit_label(&game.sim, k.victim), strong(if commander { 12.0 } else { 11.5 }), colour(k.victim_owner), room);
        p.galley(pos2(victim.right() + 7.0, mid - label.size().y / 2.0), label, Color32::WHITE);
        let button = Rect::from_min_size(pos2(rect.right() - BUTTON - 4.0, mid - 10.0), vec2(BUTTON, 20.0));
        if small_button(ui, button, ui.id().with(("kill", i)), n("LOOK"), n("Look where it fell")).clicked() {
            look = Some(*at);
        }
    }
    if look.is_some() {
        game.focus_request = look;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay and a spectator watch; a saved game catching up with its battle does not (the
    /// players' figures in its record are not the player's to see), nor a battle played.
    #[test]
    fn a_saved_game_catching_up_is_not_watched() {
        assert!(watches(true, None), "spectating");
        assert!(watches(false, Some(false)), "a replay");
        assert!(watches(true, Some(false)));
        assert!(!watches(false, Some(true)), "a saved game catching up");
        assert!(!watches(false, None), "a battle played");
    }

    /// Every player has a card: those still in first, the largest army first, then the defeated
    /// (a defeated player's card no longer comes before a live one's, as setup order had it).
    #[test]
    fn the_live_come_first_by_army_and_the_defeated_after() {
        let players = [(0, true, Some(0.0)), (1, false, Some(900.0)), (2, false, Some(2400.0)), (3, false, Some(900.0)), (4, true, Some(50.0))];
        assert_eq!(card_order(&players), vec![2, 1, 3, 0, 4]);
        assert_eq!(card_order(&[]), Vec::<usize>::new());
        // A beaten player watching their team: the enemy's armies are not theirs to see, nor
        // their order by them (the team first, the enemy in their seats' order).
        let watched = [(0, true, Some(0.0)), (1, false, Some(300.0)), (2, false, None), (3, false, None), (4, false, Some(800.0))];
        assert_eq!(card_order(&watched), vec![4, 1, 2, 3, 0]);
        assert_eq!(card_order(&[(0, false, None), (1, false, None)]), vec![0, 1], "seats' order, whatever their armies");
    }

    /// The pictures of what is being built go beside the figures as far as they fit, three at
    /// most; where none fits (a narrow column, a longer language: German's "Einheiten: 26
    /// Abschüsse: 0" pushed them out), a line of their own under them, the card taller.
    #[test]
    fn the_pictures_fit_beside_the_figures_or_go_under_them() {
        assert_eq!(card_shape(180.0, 300.0, 5, false), (CARD, Pictures::Beside(3)));
        assert_eq!(card_shape(180.0, 300.0, 2, false), (CARD, Pictures::Beside(2)));
        assert_eq!(card_shape(180.0, 220.0, 5, false), (CARD, Pictures::Beside(1)), "as many as fit");
        let (height, pictures) = card_shape(230.0, 240.0, 5, false);
        assert_eq!(height, CARD + BELOW);
        assert_eq!(pictures, Pictures::Below(5), "a line of their own");
        assert_eq!(card_shape(330.0, 240.0, 20, false).1, Pictures::Below(10), "as many as the line holds");
        assert_eq!(card_shape(180.0, 300.0, 0, false), (CARD, Pictures::Beside(0)), "nothing being built");
        assert_eq!(card_shape(180.0, 300.0, 5, true), (DEFEATED, Pictures::Beside(0)), "a defeated player's");
        // Every picture beside stays inside the card, clear of the figures.
        for room in [200.0f32, 233.0, 260.0, 300.0] {
            if let (_, Pictures::Beside(k)) = card_shape(150.0, room, 9, false) {
                assert!(150.0 + 8.0 + k as f32 * PICTURE_STEP <= room + 0.01, "{room}: {k}");
            }
        }
    }

    /// The cards take what they want and the tabs the rest; short of room, as many whole cards
    /// as leave the tabs their least (no strip of a card cut off, the rest scrolled to), and with
    /// no room for both, the cards have it all.
    #[test]
    fn the_cards_scroll_before_the_tabs_go() {
        let step = CARD + CARD_GAP;
        let four = [CARD; 4];
        let all = HEADING + 4.0 * step;
        assert_eq!(split(all + 200.0, &four), (all, 200.0));
        assert_eq!(split(all + TABS_LEAST, &four), (all, TABS_LEAST));
        // Seven points short of all four: three whole ones, the tabs the rest.
        let (cards, tabs) = split(all + TABS_LEAST - 7.0, &four);
        assert_eq!(cards, HEADING + 3.0 * step, "whole cards only");
        assert!((cards + tabs - (all + TABS_LEAST - 7.0)).abs() < 0.01);
        assert_eq!(split(HEADING + step + TABS_LEAST, &four), (HEADING + step, TABS_LEAST), "the first at least");
        assert_eq!(split(150.0, &four), (150.0, 0.0), "no room for the tabs");
        // A taller card (its pictures under its figures) and a defeated one's.
        let mixed = [CARD + BELOW, CARD, DEFEATED];
        assert_eq!(split(HEADING + CARD + BELOW + CARD_GAP + CARD + CARD_GAP + TABS_LEAST + 10.0, &mixed).0, HEADING + CARD + BELOW + CARD_GAP + CARD + CARD_GAP);
        for room in [120.0f32, 210.0, 333.0, 600.0, 1800.0] {
            for n in [1usize, 2, 4, 8] {
                let (cards, tabs) = split(room, &vec![CARD; n]);
                assert!(cards + tabs <= room + 0.01 && cards >= 0.0 && (tabs == 0.0 || tabs >= TABS_LEAST), "{room} {n}: {cards} {tabs}");
            }
        }
        assert_eq!(split(300.0, &[]), (HEADING, 300.0 - HEADING), "no players");
    }

    /// A click on a card sees through that player's eyes, and on the watched one's, everything
    /// again; a beaten player watching their team only picks whose figures, the eyes staying the
    /// team's (`watching::eyes`).
    #[test]
    fn a_click_on_a_card_watches_that_player() {
        assert_eq!(card_clicked(None, 2, false), Some(2));
        assert_eq!(card_clicked(Some(1), 2, false), Some(2));
        assert_eq!(card_clicked(Some(2), 2, false), None, "again: everything");
        assert_eq!(card_clicked(Some(2), 2, true), Some(2), "a team's: never everything");
        assert_eq!(card_clicked(None, 3, true), Some(3));
    }

    /// One unit, one kill: never "1 units".
    #[test]
    fn one_unit_and_one_kill_are_said_so() {
        assert_eq!(units(1), "1 unit");
        assert_eq!(units(2), "2 units");
        assert_eq!(kills(1), "1 kill");
        assert_eq!(kills(0), "0 kills");
    }
}
