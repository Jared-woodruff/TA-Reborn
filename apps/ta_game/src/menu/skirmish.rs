//! The skirmish page: a battlefield, who plays it and its rules.
//!
//! The map's start positions are the player's to deal: a click on one starts the player there, a
//! drag takes a player's start onto another's (the two swap), a right-click deals it again
//! ([`crate::setup::pin_starts`]); allies' starts are joined on the map. The seats are cards a
//! line tall, a computer's level, persona and bonus on a second; the usual match-ups are a click
//! away; the rules are summed up under the map and changed in a dialog. The page keeps one height
//! whatever the seats, the screen's: they scroll where more than fit.

use egui::{Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::widgets::{self as w, ActionButton, ListLook};

use super::{Menu, MenuAction, Page, Slot, SlotKind, ai_choice, battle_options, mutator_tags, persona_width, settle_colours};
use crate::palette::team_color;
use crate::setup::{Assets, Controller, SlotSetup};
use crate::theme::*;

/// The map list's width, and the gap between the columns.
const LIST: f32 = 300.0;
const GAP: f32 = 24.0;
/// The columns' height, least and most (a screen with less room shows the page smaller, one
/// with more leaves room round it).
const BODY: (f32, f32) = (480.0, 720.0);
/// The middle column's width, the map's side: least and most.
const MIDDLE: (f32, f32) = (300.0, 480.0);
/// The seats' column's width: least (a computer's level as its three plates, beside its persona and
/// its bonus, where the screen is wide enough for it) and most.
const SEATS: (f32, f32) = (496.0, 640.0);
/// A start's marker on the map: half its width, its dark edge with it.
const MARKER: f32 = 10.0;
/// The most a side of a match-up offered at a click (5 V 5: ten players, the most a battle has).
const MATCH_UPS: usize = 5;
/// What the map's starts do under the pointer.
const MAP_HINT: &str = n("Click a start to begin there. Drag one player's start onto another's to swap them. Right-click a start you chose to let the game deal it again.");

/// Where the page keeps what it measured of itself for the next frame: what the panel takes round
/// its columns, what goes under the map, what goes under the seats.
fn kept(name: &str) -> Id {
    Id::new(("skirmish_page", name))
}

impl Menu {
    pub(super) fn skirmish(&mut self, ui: &mut Ui, assets: &Assets) -> MenuAction {
        let mut action = MenuAction::None;
        self.selected_map = self.selected_map.min(assets.selectable_maps.len().saturating_sub(1));
        let ctx = ui.ctx().clone();
        self.settle_seats(assets);
        // The page as tall as the screen leaves it, whatever the seats (they scroll where more
        // than fit: the page no longer grew past the screen with every seat, to be shown smaller);
        // the map as large as the room under it leaves it; the page as wide as that and the
        // seats have a use for.
        let screen = ctx.content_rect();
        let chrome = ctx.data(|d| d.get_temp::<f32>(kept("chrome"))).unwrap_or(130.0);
        let body = (screen.height() - 24.0 - chrome).clamp(BODY.0, BODY.1).floor();
        let below = ctx.data(|d| d.get_temp::<f32>(kept("below_map"))).unwrap_or(220.0);
        let middle = (body - 30.0 - below).clamp(MIDDLE.0, MIDDLE.1).floor();
        let width = (screen.width() - 120.0).clamp(1100.0, LIST + 2.0 * GAP + middle + SEATS.1).floor();
        let middle = middle.min((width - LIST - 2.0 * GAP - SEATS.0).max(MIDDLE.0));
        let page = Panel::new("SKIRMISH").subtitle("CHOOSE A BATTLEFIELD AND YOUR OPPONENTS").width(width).exit(Exit::Back);
        let reveal = std::mem::take(&mut self.reveal);
        // The seat pointed at last frame, on its card or on the map: the other shows it too.
        let hot = ctx.data(|d| d.get_temp::<Option<usize>>(kept("hot"))).flatten();
        let mut hot_now = None;
        let response = panel::page(&ctx, "skirmish", page, |ui| {
            let top = ui.cursor().top();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(LIST);
                    let map = self.selected_map;
                    self.map_list(ui, assets, top + body, reveal);
                    // (Another map chosen: its seats settled before they are shown and played.)
                    if self.selected_map != map {
                        self.settle_seats(assets);
                    }
                });
                ui.vertical(|ui| {
                    ui.set_width(middle);
                    self.battlefield(ui, assets, top + body, hot, &mut hot_now);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    if let Some(start) = self.players(ui, assets, top + body, hot, &mut hot_now) {
                        action = start;
                    }
                });
            });
            ui.min_rect().bottom().max(top + body) - top
        });
        // (What the panel takes round its columns: next frame's room for them.)
        let used = response.rect.height() - response.inner;
        if (used - chrome).abs() > 0.5 && used > 0.0 {
            ctx.data_mut(|d| d.insert_temp(kept("chrome"), used));
            ctx.request_discard("the skirmish page fits its columns to the screen");
        }
        if hot_now != hot {
            ctx.data_mut(|d| d.insert_temp(kept("hot"), hot_now));
            ctx.request_repaint();
        }
        if self.rules_open {
            self.rules_dialog(&ctx, assets);
        }
        if response.exit {
            self.page = Page::Title;
        }
        action
    }

    /// Settles the seats on the map chosen: the player's among those in view, each of those a
    /// colour of its own, and no start chosen on another map.
    fn settle_seats(&mut self, assets: &Assets) {
        // (A seat nobody plays is gone: seats are added and taken away whole. A skirmish kept
        // from before had closed ones.)
        self.slots.retain(|s| s.kind != SlotKind::Closed);
        let room = self.seats_room(assets);
        self.seat_player_in(room);
        // The seats in view (as many as the map has starts, two at least) each a colour of their
        // own: a seat back in view on a map with more starts, or a skirmish kept from before, may
        // share one.
        let shown = self.slots.len().min(room.max(2));
        settle_colours(&mut self.slots[..shown], None);
        // (Starts chosen on another map are no choice on this one.)
        let map = assets.selectable_maps.get(self.selected_map).map_or_else(String::new, |m| m.name.clone());
        if !self.starts_map.eq_ignore_ascii_case(&map) {
            for slot in &mut self.slots {
                slot.start = None;
            }
            self.starts_map = map;
        }
    }

    /// The maps: a search, where they come from and their order, and the list down to `foot`.
    fn map_list(&mut self, ui: &mut Ui, assets: &Assets, foot: f32, reveal: bool) {
        ui.spacing_mut().item_spacing.x = 8.0;
        let maps = &assets.selectable_maps;
        let shown = self.map_choice.shown(maps);
        let title = if self.map_choice.narrowed() {
            tf("MAPS · {shown} OF {n}", &[("shown", &shown.len()), ("n", &maps.len())])
        } else {
            tf("MAPS · {n}", &[("n", &maps.len())])
        };
        panel::section(ui, &title);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let search = w::search_field(ui, &mut self.map_choice.words, t("Search maps and planets…"), LIST - 6.0 - 32.0, None);
            // (A map at random, of those with room for the players.)
            let size = vec2(32.0, search.rect.height());
            if w::glyph_button(ui, w::Glyph::Shuffle, size, w::Tone::Secondary, maps.len() > 1).on_hover_text(t("A map at random, with room for these players")).clicked() {
                self.random_map(assets);
            }
        });
        ui.add_space(4.0);
        // Where the maps come from, and their order (the map chosen brought into view after a
        // change, where the list shows it).
        if self.map_choice.controls(ui, "skirmish_maps", maps, LIST) {
            self.reveal = true;
        }
        // Up and down the list, the arrow keys (the map chosen brought into view).
        if let Some(next) = panel::step_through(&self.map_choice.shown(maps), self.selected_map, panel::list_arrows(ui)) {
            self.selected_map = next;
            self.reveal = true;
        }
        ui.add_space(4.0);
        // (The players set up, those a map without room for them all leaves out included: its
        // count of players is shown dim.)
        let players = self.slots.len();
        panel::well(ui, |ui| {
            // Down to the foot (the well's margin under it), in whole rows.
            let room = (foot - 6.0 - ui.cursor().top()).max(200.0);
            ui.set_min_height(room);
            let height = scroll::whole_rows(room, panel::LIST_ROW + 1.0, 1.0);
            let area = egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
            scroll::show(ui, area, Behind::Well, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                // (As chosen this frame.)
                let shown = self.map_choice.shown(maps);
                if shown.is_empty() && self.map_choice.narrowed() {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(t("No map matches. Try another word, or clear the search.")).color(STEEL)).wrap());
                    if ui.add(ActionButton::secondary("CLEAR")).clicked() {
                        self.map_choice.clear();
                    }
                }
                // (The favourites first under their heading; put in order by origin, each
                // origin's name over its maps.)
                let (headings, counts) = self.map_choice.headings(maps, &shown);
                let mut last = None;
                for (at, &i) in shown.iter().enumerate() {
                    let m = &maps[i];
                    if let Some(heading) = headings[at].filter(|heading| last != Some(*heading)) {
                        last = Some(heading);
                        crate::map_list::heading(ui, heading, counts.iter().find(|(h, _)| *h == heading).map_or(0, |(_, n)| *n));
                    }
                    let short = m.start_positions < players;
                    let count = RichText::new(format!("{}P", m.start_positions)).font(strong(11.5));
                    let count = if short { count.color(RED.gamma_multiply(0.75)) } else { count };
                    let mut row = crate::map_list::row(ui, m, i == self.selected_map, count);
                    if short {
                        row = row.on_hover_text(tf("Room for {n} of the {players} players set up", &[("n", &m.start_positions), ("players", &players)]));
                    }
                    if reveal && i == self.selected_map {
                        scroll::centre_row(ui, &row);
                    }
                    if row.clicked() {
                        self.selected_map = i;
                    }
                }
            });
        });
    }

    /// The map chosen, its starts the players' to deal; what it is; and the rules, at the foot.
    fn battlefield(&mut self, ui: &mut Ui, assets: &Assets, foot: f32, hot: Option<usize>, hot_now: &mut Option<usize>) {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Its heading (level with the other columns'), and beside it how the starts are dealt
        // (the way back to dealing them).
        let heading = ui.cursor().top();
        panel::section(ui, "BATTLEFIELD");
        let words = w::galley(ui, RichText::new(t("BATTLEFIELD")).font(strong(13.5))).size().x;
        let row = Rect::from_min_max(pos2(ui.max_rect().left() + words + 16.0, heading), pos2(ui.max_rect().right(), ui.cursor().top() - ui.spacing().item_spacing.y));
        let mut word = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
        self.starts_word(&mut word);
        let Some(m) = assets.selectable_maps.get(self.selected_map).cloned() else { return };
        // The picture as large as the column, less what goes under it (measured last frame): a
        // square at most; what is left over goes over the rules, at the foot.
        let across = ui.available_width();
        let below = ui.ctx().data(|d| d.get_temp::<f32>(kept("below_map"))).unwrap_or(220.0);
        let free = foot - ui.cursor().top() - below;
        let tall = free.clamp(200.0, across).floor();
        let (frame, _) = ui.allocate_exact_size(vec2(across, tall), Sense::hover());
        self.start_map(ui, assets, &m, frame, hot, hot_now);
        let under = ui.cursor().top();
        ui.add_space(2.0);
        w::fitted_title(ui, &m.title, 26.0, TEXT_BRIGHT);
        map_facts(ui, &m, across);
        // (The room the picture could not take, over the rules: they stand at the foot.)
        let spare = (free - tall).max(0.0);
        ui.add_space(spare + 6.0);
        if rules_strip(ui, "skirmish_rules_strip", &self.rules, true) {
            self.rules_open = true;
        }
        let measured = ui.cursor().top() - under - spare;
        if (measured - below).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(kept("below_map"), measured));
            ui.ctx().request_discard("the skirmish map takes the room left under it");
        }
    }

    /// Where each seat in view starts on map `map` (by its place among the seats), as the battle
    /// will deal them ([`Menu::build_setup`]'s rule, the starts chosen kept); none with random
    /// starts.
    fn starts_shown(&self, assets: &Assets, map: &str) -> Option<Vec<usize>> {
        if self.rules.random_starts {
            return None;
        }
        let room = self.seats_room(assets);
        let seats = &self.slots[..self.slots.len().min(room)];
        let mut players: Vec<SlotSetup> =
            seats.iter().enumerate().map(|(i, s)| SlotSetup { side: String::new(), color: s.color, controller: Controller::Human, start: i, team: s.team, name: String::new() }).collect();
        let spots = crate::setup::start_spots(assets, map);
        crate::setup::assign_starts(&mut players, room, 0, false, &spots);
        let pins: Vec<Option<usize>> = seats.iter().map(|s| s.start).collect();
        crate::setup::pin_starts(&mut players, &pins, room, &spots);
        Some(players.iter().map(|p| p.start).collect())
    }

    /// Starts seat `seat` at `start` (and keeps it there): the player starting there, if any,
    /// takes the seat's start in its place. `starts`: where each seat starts now
    /// ([`Menu::starts_shown`]).
    fn place(&mut self, seat: usize, start: usize, starts: &[usize]) {
        let Some(&from) = starts.get(seat) else { return };
        if let Some(other) = starts.iter().position(|&s| s == start).filter(|&other| other != seat) {
            self.slots[other].start = Some(from);
        }
        self.slots[seat].start = Some(start);
    }

    /// The map in `frame`, a marker on each start: the player starting there, in their colour,
    /// or a free one. A click starts the player there, a drag swaps two players' starts, a
    /// right-click deals a start chosen again; allies' starts are joined.
    fn start_map(&mut self, ui: &mut Ui, assets: &Assets, m: &crate::setup::MapEntry, frame: Rect, hot: Option<usize>, hot_now: &mut Option<usize>) {
        let ctx = ui.ctx().clone();
        let Some(placed) = crate::sand_table::show(ui, assets, "skirmish", &m.name, frame) else {
            ui.painter().add(ta_ui::metal::well(frame.shrink(5.0), INSET));
            return;
        };
        let painter = ui.painter().clone();
        let room = self.seats_room(assets);
        let seats = self.slots.len().min(room);
        let starts = self.starts_shown(assets, &m.name);
        let spots: Vec<(f32, f32)> = m.info.schemas.first().map(|sc| sc.start_positions.iter().map(|&(_, x, z)| (x, z)).take(m.start_positions).collect()).unwrap_or_default();
        let at: Vec<Pos2> = spots.iter().map(|&(x, z)| placed.marker_at(x, z, MARKER + 3.0)).collect();
        // Who starts where (by seat), and the player's own seat.
        let occupant: Vec<Option<usize>> = (0..at.len()).map(|i| starts.as_ref().and_then(|s| s.iter().position(|&st| st == i))).collect();
        let me = self.slots.iter().take(seats).position(|s| s.kind == SlotKind::Human);
        // Allies' starts joined, faintly: who is with whom at a glance.
        if let Some(starts) = &starts {
            let mut teams: Vec<u8> = self.slots.iter().take(seats).map(|s| s.team).collect();
            teams.sort_unstable();
            teams.dedup();
            for team in teams {
                let points: Vec<Pos2> = (0..seats).filter(|&k| self.slots[k].team == team).filter_map(|k| at.get(starts[k]).copied()).collect();
                for (a, b) in spanning_tree(&points) {
                    painter.extend(Shape::dashed_line(&[points[a], points[b]], Stroke::new(1.5, Color32::from_rgba_unmultiplied(226, 222, 182, 110)), 5.0, 4.0));
                }
            }
        }
        // The markers: each the pointer's to click, drag or right-click (none with random starts).
        let mut clicked = None;
        let mut dropped = None;
        let mut unpinned = None;
        let mut dragging = None;
        let mut pointed = None;
        let mut focused = None;
        for (i, &p) in at.iter().enumerate() {
            let rect = Rect::from_center_size(p, vec2(2.0 * MARKER + 6.0, 2.0 * MARKER + 6.0));
            let sense = match (&starts, occupant[i]) {
                (None, _) => Sense::hover(),
                (Some(_), Some(_)) => Sense::click_and_drag(),
                (Some(_), None) => Sense::click(),
            };
            let response = ui.interact(rect, Id::new(("skirmish_start", i)), sense);
            if response.hovered() || response.dragged() || response.has_focus() {
                pointed = Some(i);
            }
            if response.has_focus() {
                focused = Some(i);
            }
            if response.clicked() {
                clicked = Some(i);
            }
            if response.secondary_clicked() {
                unpinned = Some(i);
            }
            if response.dragged() {
                dragging = Some(i);
            }
            if response.drag_stopped() {
                dropped = ctx.pointer_latest_pos().map(|to| (i, to));
            }
            let words = self.start_words(occupant[i], me, starts.is_some());
            if sense.is_focusable() {
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}: {words}", i + 1)));
            }
            let response = if starts.is_some() { response.on_hover_cursor(if occupant[i].is_some() { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand }) } else { response };
            if dragging != Some(i) {
                response.on_hover_text(words);
            }
        }
        // (Dragged, the start under the pointer, where it would go.)
        let target = dragging.and_then(|from| ctx.pointer_latest_pos().and_then(|to| nearest(&at, to, MARKER + 8.0)).filter(|&to| to != from));
        if let Some(seat) = pointed.and_then(|i| occupant[i]) {
            *hot_now = Some(seat);
        }
        // Drawn: each start on its pin (the sand table's), those further off first; then a start
        // dragged.
        let colour = |i: usize| match (occupant[i], &starts) {
            (Some(k), Some(_)) => team_color(self.slots[k].color).gamma_multiply(if dragging == Some(i) { 0.35 } else { 1.0 }),
            (None, Some(_)) => STEEL,
            (_, None) => Color32::from_gray(120),
        };
        let mut order: Vec<usize> = (0..at.len()).collect();
        order.sort_by(|&a, &b| at[a].y.total_cmp(&at[b].y));
        for i in order {
            let (p, seat) = (at[i], occupant[i]);
            placed.pin(&painter, spots[i].0, spots[i].1, MARKER + 3.0, colour(i));
            let lit = Some(i) == target || (seat.is_some() && (seat == hot || pointed == Some(i)));
            match (seat, &starts) {
                (Some(k), Some(_)) => {
                    let slot = &self.slots[k];
                    let alpha = if dragging == Some(i) { 0.35 } else { 1.0 };
                    marker(&painter, p, team_color(slot.color).gamma_multiply(alpha), &(k + 1).to_string(), lit, slot.start.is_some());
                    if Some(k) == me {
                        you_label(&painter, p, MARKER);
                    }
                }
                (None, Some(_)) => free_marker(&painter, p, lit || pointed == Some(i)),
                (_, None) => marker(&painter, p, Color32::from_gray(58), "?", false, false),
            }
        }
        if let (Some(from), Some(to)) = (dragging, ctx.pointer_latest_pos())
            && let Some(k) = occupant[from]
        {
            let end = target.map_or(to, |t| at[t]);
            painter.extend(Shape::dashed_line(&[at[from], end], Stroke::new(2.0, LIVE_BRIGHT), 6.0, 4.0));
            marker(&painter, to, team_color(self.slots[k].color), &(k + 1).to_string(), true, false);
        }
        // (The one the keys are on: framed, and told of as a pointer's is.)
        if let Some(i) = focused {
            let frame = Rect::from_center_size(at[i], egui::Vec2::splat(2.0 * MARKER + 9.0));
            painter.rect_stroke(frame, 0.0, Stroke::new(5.0, Color32::BLACK), StrokeKind::Middle);
            painter.rect_stroke(frame, 0.0, Stroke::new(2.0, LIVE_BRIGHT), StrokeKind::Middle);
            let words = self.start_words(occupant[i], me, starts.is_some());
            egui::Tooltip::always_open(ctx.clone(), ui.layer_id(), Id::new("skirmish_start_words"), Rect::from_center_size(at[i], egui::Vec2::splat(2.0 * MARKER + 20.0))).show(|ui| ui.label(words));
        }
        // (Where no marker is pointed at, the map says what its starts do.)
        if pointed.is_none() && dragging.is_none() {
            placed.hint(ui, "skirmish_map_picture", if starts.is_some() { t(MAP_HINT) } else { "" });
        }
        // The pointer's doing.
        let Some(starts) = starts else { return };
        if let Some(i) = clicked
            && let Some(me) = me
        {
            self.place(me, i, &starts);
        }
        if let Some((from, to)) = dropped
            && let (Some(k), Some(to)) = (occupant[from], nearest(&at, to, MARKER + 8.0))
            && to != from
        {
            self.place(k, to, &starts);
        }
        if let Some(k) = unpinned.and_then(|i| occupant[i]) {
            self.slots[k].start = None;
        }
    }

    /// What a start says under the pointer: who starts there (or that it is free) and what the
    /// pointer does there.
    fn start_words(&self, seat: Option<usize>, me: Option<usize>, chosen: bool) -> String {
        let mut lines = Vec::new();
        match seat {
            Some(k) => {
                let slot = &self.slots[k];
                lines.push(tf("Player {n}: {who}", &[("n", &(k + 1)), ("who", &slot.label())]));
                lines.push(tf("Team {n}", &[("n", &(slot.team + 1))]));
                if me == Some(k) {
                    lines.push(t("Your start: drag it onto another start to move there.").to_string());
                } else {
                    if me.is_some() {
                        lines.push(t("Click to start here: the two of you swap.").to_string());
                    }
                    lines.push(t("Drag it onto another start to move them there.").to_string());
                }
                if slot.start.is_some() {
                    lines.push(t("Right-click to let the game deal it again.").to_string());
                }
            }
            None if chosen => {
                lines.push(t("A free start").to_string());
                if me.is_some() {
                    lines.push(t("Click to start here.").to_string());
                }
            }
            None => lines.push(t("Random starts: each player is dealt one as the battle begins.").to_string()),
        }
        lines.join("\n")
    }

    /// Over the map, at the right: how its starts are dealt, a word to deal them again where the
    /// player chose some, or to choose them where they are dealt at random.
    fn starts_word(&mut self, ui: &mut Ui) {
        if self.rules.random_starts {
            if text_link(ui, "CHOOSE STARTS").on_hover_text(t("Starts are dealt at random as the battle begins: turn that off, and choose them on the map")).clicked() {
                self.rules.random_starts = false;
            }
        } else if self.slots.iter().any(|s| s.start.is_some()) {
            if text_link(ui, "DEAL AGAIN").on_hover_text(t("Let the game deal every start again")).clicked() {
                for slot in &mut self.slots {
                    slot.start = None;
                }
            }
        } else {
            // (With nobody's seat the player's, the starts are only moved about.)
            let hint = if self.slots.iter().any(|s| s.kind == SlotKind::Human) { t("Click a start to begin there") } else { t("Drag a start onto another to swap them") };
            let words = w::fitted_galley(ui, |size| RichText::new(hint).font(body(size)).color(STEEL_DIM), 12.0, ui.available_width(), 0.7);
            let (rect, response) = ui.allocate_exact_size(words.size(), Sense::hover());
            ui.painter().galley(rect.min, words, STEEL_DIM);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, hint));
            response.on_hover_text(t(MAP_HINT));
        }
    }

    /// The rules' dialog, while it is open.
    fn rules_dialog(&mut self, ctx: &egui::Context, assets: &Assets) {
        let (_, closed) = rules_dialog(ctx, "skirmish", n("HOW THIS SKIRMISH IS FOUGHT"), &mut self.rules, true, assets);
        self.rules_open &= !closed;
    }

    /// The players: the match-ups at a click, a card a seat, a seat more, and START BATTLE at
    /// `foot`.
    fn players(&mut self, ui: &mut Ui, assets: &Assets, foot: f32, hot: Option<usize>, hot_now: &mut Option<usize>) -> Option<MenuAction> {
        ui.spacing_mut().item_spacing.x = 8.0;
        let room = self.seats_room(assets);
        let shown = self.slots.len().min(room.max(2));
        panel::section(ui, &tf("PLAYERS · {n} OF {room}", &[("n", &shown), ("room", &room)]));
        self.match_ups(ui, room);
        // (A match-up clicked has taken seats away or added some.)
        let shown = self.slots.len().min(room.max(2));
        ui.add_space(8.0);
        // The seats, down to what goes under them (measured last frame), scrolling past that.
        let under = ui.ctx().data(|d| d.get_temp::<f32>(kept("under_seats"))).unwrap_or(110.0);
        let height = (foot - ui.cursor().top() - under).max(140.0);
        let sides = crate::setup::side_choices(&assets.data);
        let offered = crate::mod_ai::on_offer(assets);
        let widths = SeatWidths::new(ui, &sides, offered);
        let mut removed = None;
        let area = egui::ScrollArea::vertical().id_salt("skirmish_seats").max_height(height).auto_shrink([false, true]);
        scroll::show(ui, area, Behind::Plate, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for k in 0..shown {
                match self.seat(ui, k, shown, &sides, offered, &widths, hot == Some(k)) {
                    SeatDid::Nothing => {}
                    SeatDid::Hovered | SeatDid::MadeYours => *hot_now = Some(k),
                    SeatDid::Removed => removed = Some(k),
                }
            }
        });
        if let Some(k) = removed {
            self.slots.remove(k);
        }
        let top = ui.cursor().top();
        ui.add_space(8.0);
        // Another seat, at the foot of the seats it adds to.
        ui.horizontal(|ui| {
            let full = self.slots.len() >= room;
            let add = ui.add_enabled(!full, ActionButton::secondary("+ ADD PLAYER")).on_disabled_hover_text(tf("This map has starts for {n} players", &[("n", &room)]));
            if add.clicked() {
                let seat = new_seat(&self.slots);
                self.slots.push(seat);
            }
            // (Seats set up past the map's room wait for a map with room for them.)
            let waiting = self.slots.len().saturating_sub(room.max(2));
            if waiting > 0 {
                ui.label(RichText::new(tf("{n} more set up, for a larger map", &[("n", &waiting)])).font(body(12.0)).color(STEEL_DIM));
            }
        });
        // (START BATTLE at the foot.)
        let humans = self.slots.iter().take(room).filter(|s| s.kind == SlotKind::Human).count();
        let active = self.slots.len().min(room);
        let teams: std::collections::BTreeSet<u8> = self.slots.iter().take(room).map(|s| s.team).collect();
        let ok = !assets.selectable_maps.is_empty() && humans <= 1 && active >= 2 && teams.len() >= 2;
        let why = if assets.selectable_maps.is_empty() {
            Some(t("Activate a map in the launcher before starting a new battle."))
        } else if !ok {
            Some(t(if teams.len() < 2 && active >= 2 { n("Everyone is on one team: nobody to fight.") } else { n("Need at least two players and at most one human.") }))
        } else {
            None
        };
        let added = ui.cursor().top();
        let below = 58.0 + why.map_or(0.0, |_| 24.0);
        let spare = (foot - added - below).max(10.0);
        // The match-up as a fight card over START BATTLE, where the room left holds it: the
        // players' names where it holds them, their badges alone where it does not.
        let teams = self.fighters(&sides, shown);
        let named = VERSUS_ROW * teams.iter().map(Vec::len).max().unwrap_or(1) as f32 + 20.0;
        let card = if teams.len() == 2 && spare >= named + 20.0 {
            Some((named, true))
        } else if teams.len() >= 2 && spare >= VERSUS_BADGES + 20.0 && badges_width(&teams) < ui.available_width() - 28.0 {
            Some((VERSUS_BADGES, false))
        } else {
            None
        };
        if let Some((tall, names)) = card {
            let rect = Rect::from_min_size(pos2(ui.min_rect().left(), added + spare - tall - 10.0), vec2(ui.available_width(), tall));
            versus(ui, rect, &teams, names);
        }
        ui.add_space(spare);
        if let Some(why) = why {
            ui.add_sized(vec2(ui.available_width(), 20.0), egui::Label::new(RichText::new(why).color(RED)).truncate());
            ui.add_space(4.0);
        }
        let mut action = None;
        if panel::hero_button(ui, "START BATTLE", vec2(ui.available_width(), 58.0), ok).clicked()
            && let Some(m) = assets.selectable_maps.get(self.selected_map)
        {
            self.keep_skirmish(assets, &m.name);
            action = Some(MenuAction::Start(self.build_setup(assets, &m.name, room)));
        }
        // (What goes under the seats, the least room between them and START BATTLE included: the
        // room the seats may not take.)
        let measured = ui.cursor().top() - top - spare + 10.0;
        if (measured - under).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(kept("under_seats"), measured));
            ui.ctx().request_discard("the skirmish seats take the room left over them");
        }
        action
    }

    /// The players in view by team, in the order of their teams' first seats, as the fight card
    /// shows them.
    fn fighters(&self, sides: &[crate::setup::SideChoice], shown: usize) -> Vec<Vec<Fighter>> {
        let mut teams: Vec<(u8, Vec<Fighter>)> = Vec::new();
        for (k, slot) in self.slots.iter().take(shown).enumerate() {
            let side = sides.get(slot.side).map_or_else(String::new, |s| s.label.clone());
            let about = match slot.kind.difficulty() {
                Some(d) => tf("{side} · {level}", &[("side", &side), ("level", &crate::setup::level_words(d, slot.bonus))]),
                None if slot.kind == SlotKind::ModAi && slot.bonus.any() => tf("{side} · {level}", &[("side", &side), ("level", &t(crate::setup::bonus_name(slot.bonus)))]),
                None => side,
            };
            let fighter = Fighter { number: k + 1, colour: team_color(slot.color), name: slot.label(), about };
            match teams.iter_mut().find(|(team, _)| *team == slot.team) {
                Some((_, fighters)) => fighters.push(fighter),
                None => teams.push((slot.team, vec![fighter])),
            }
        }
        teams.into_iter().map(|(_, fighters)| fighters).collect()
    }

    /// The match-ups at a click: one against one up to five against five (as many as the map has
    /// room for), everyone for themselves, the player against the rest; each lit while the seats
    /// are so.
    fn match_ups(&mut self, ui: &mut Ui, room: usize) {
        let shown = self.slots.len().min(room.max(2));
        let seats = &self.slots[..shown];
        let me = seats.iter().position(|s| s.kind == SlotKind::Human);
        let mut teams: Vec<(u8, usize)> = Vec::new();
        for s in seats {
            match teams.iter_mut().find(|(team, _)| *team == s.team) {
                Some((_, count)) => *count += 1,
                None => teams.push((s.team, 1)),
            }
        }
        let even = teams.len() == 2 && teams[0].1 == teams[1].1;
        let all_alone = shown >= 3 && teams.len() == shown;
        let you_alone = me.is_some_and(|me| shown >= 3 && teams.len() == 2 && teams.iter().any(|&(team, count)| team == seats[me].team && count == 1));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for side in 1..=MATCH_UPS.min(room / 2) {
                let on = even && shown == 2 * side;
                let words = tf("{n} V {n}", &[("n", &side)]);
                if w::chip(ui, &words, on).on_hover_text(tf("{n} against {n}: you and your allies against the computers", &[("n", &side)])).clicked() {
                    match_up(&mut self.slots, side);
                }
            }
            if w::chip(ui, "FREE FOR ALL", all_alone).on_hover_text(t("Everyone on a team of their own")).clicked() {
                everyone_alone(&mut self.slots[..shown]);
            }
            // (Not in a ui of its own, `add_enabled_ui`: the row does not wrap that, and on maps for ten the
            // page grew wider for it than the screen.)
            let you = ui.add_enabled(me.is_some(), |ui: &mut Ui| w::chip(ui, "YOU VS ALL", you_alone));
            if you.on_hover_text(t("Every computer player on one team against you")).on_disabled_hover_text(t("One of the seats must be yours (You)")).clicked() {
                you_against_all(&mut self.slots[..shown]);
            }
        });
    }

    /// Seat `k`'s card (of `shown` in view): who plays it, their side and team, their colour on
    /// its badge; a computer's level, persona and bonus under them; a cross to take it away.
    /// `lit`: its start pointed at on the map.
    #[allow(clippy::too_many_arguments)]
    fn seat(&mut self, ui: &mut Ui, k: usize, shown: usize, sides: &[crate::setup::SideChoice], offered: &[crate::mod_ai::Offered], widths: &SeatWidths, lit: bool) -> SeatDid {
        let mut did = SeatDid::Nothing;
        // (The colours the others have, for a click to pass over those taken.)
        let colours: Vec<u8> = self.slots.iter().take(shown).enumerate().filter(|&(i, _)| i != k).map(|(_, s)| s.color).collect();
        let removable = shown > 2 && self.slots[k].kind != SlotKind::Human;
        let background = ui.painter().add(Shape::Noop);
        let card = egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 6 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let slot = &mut self.slots[k];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // The badge: the seat's number in its colour, as its start is marked on the map
                // (a click, the next colour free).
                let (badge, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t("Click to change colour")));
                let hovered = response.hovered() || response.has_focus();
                marker(ui.painter(), badge.center(), team_color(slot.color), &(k + 1).to_string(), hovered, false);
                w::focus_ring(ui, &response, badge.shrink(2.0));
                if response.on_hover_text(t("Click to change colour")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    slot.color = crate::palette::next_free_colour(slot.color, |c| colours.contains(&c));
                }
                // Who plays it.
                let before = slot.kind;
                let kind_width = widths.kind.min(ui.available_width() - widths.side - widths.team - 26.0 - 3.0 * 8.0).max(96.0);
                egui::ComboBox::from_id_salt(("kind", k)).selected_text(slot.label()).width(kind_width).show_list(ui, |ui| {
                    if ui.selectable_label(slot.kind == SlotKind::Human, t("You")).clicked() && slot.kind != SlotKind::Human {
                        slot.kind = SlotKind::Human;
                    }
                    // (TA Reborn's own computer player of any difficulty is "Reborn AI": choosing
                    // it again keeps its difficulty. The mods' after it, by their own names.)
                    let computer = slot.kind.difficulty().is_some();
                    if ui.selectable_label(computer, t(crate::setup::REBORN_AI)).on_hover_text(t(crate::setup::REBORN_AI_HINT)).clicked() && !computer {
                        slot.kind = SlotKind::AiNormal;
                    }
                    for offered in offered {
                        let chosen = slot.played_by(offered);
                        if ui.selectable_label(chosen, offered.name()).on_hover_text(offered.hint()).clicked() && !chosen {
                            slot.kind = SlotKind::ModAi;
                            slot.computer = Some(offered.seat());
                        }
                    }
                });
                if before != slot.kind && slot.kind == SlotKind::Human {
                    did = SeatDid::MadeYours;
                }
                slot.side = slot.side.min(sides.len().saturating_sub(1));
                if let Some(side) = sides.get(slot.side) {
                    egui::ComboBox::from_id_salt(("side", k)).selected_text(&side.label).width(widths.side).show_list(ui, |ui| {
                        for (i, s) in sides.iter().enumerate() {
                            ui.selectable_value(&mut slot.side, i, &s.label);
                        }
                    });
                }
                egui::ComboBox::from_id_salt(("team", k)).selected_text(tf("Team {n}", &[("n", &(slot.team + 1))])).width(widths.team).show_list(ui, |ui| {
                    // (As many teams as there can be players: everyone on their own.)
                    for team in 0..10u8 {
                        ui.selectable_value(&mut slot.team, team, tf("Team {n}", &[("n", &(team + 1))]));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if removable && w::glyph_button(ui, w::Glyph::Close, vec2(26.0, 26.0), w::Tone::Secondary, true).on_hover_text(t("Take this player away")).clicked() {
                        did = SeatDid::Removed;
                    }
                });
            });
            // A computer player's level and persona, or a mod's computer player's options, and
            // its bonus, under who plays it.
            let indent = 26.0 + 8.0;
            if let Some(mut difficulty) = slot.kind.difficulty() {
                // (The bonus on a line of its own where the three do not stand side by side, as in a
                // small window in Russian or Polish: the card grew past its column, and the whole page
                // was shown smaller for it.)
                let gap = ui.spacing().item_spacing.x;
                let levels = w::combo_width(ui, ["EASY", "NORMAL", "HARD"].map(t), 0.0);
                let beside = indent + levels + gap + widths.persona + gap + widths.bonus <= ui.available_width();
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    let rest = ui.available_width() - if beside { widths.bonus + gap } else { 0.0 };
                    ui.allocate_ui_with_layout(vec2(rest, 28.0), Layout::left_to_right(Align::Center), |ui| {
                        if ai_choice(ui, ("skirmish_persona", k), &mut difficulty, &mut slot.persona, widths.persona) {
                            slot.kind = SlotKind::computer(difficulty);
                        }
                    });
                    if beside {
                        bonus_combo(ui, ("skirmish_bonus", k), &mut slot.bonus, widths.bonus);
                    }
                });
                if !beside {
                    ui.horizontal(|ui| {
                        ui.add_space(indent);
                        bonus_combo(ui, ("skirmish_bonus", k), &mut slot.bonus, widths.bonus);
                    });
                }
            }
            // (Its options and then its bonus wrap within the card, as many lines as they take.)
            if slot.kind == SlotKind::ModAi {
                let own = offered.iter().find(|o| slot.played_by(o));
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    ui.horizontal_wrapped(|ui| {
                        if let (Some(own), Some(computer)) = (own, slot.computer.as_mut()) {
                            crate::mod_ai::options_row(ui, ("skirmish_mod_ai", k), &own.player, &mut computer.options);
                        }
                        crate::mod_ai::room_for(ui, widths.bonus);
                        bonus_combo(ui, ("skirmish_bonus", k), &mut slot.bonus, widths.bonus);
                    });
                });
            }
        });
        // (The player's seat: the only one of its kind, another made a computer for it.)
        if matches!(did, SeatDid::MadeYours) {
            for (i, slot) in self.slots.iter_mut().enumerate() {
                if i != k && slot.kind == SlotKind::Human {
                    slot.kind = SlotKind::AiNormal;
                }
            }
        }
        let rect = card.response.rect;
        let pointed = ui.rect_contains_pointer(rect);
        let edge = if lit || pointed { LINE_HI } else { LINE };
        let colour = team_color(self.slots.get(k).map_or(0, |s| s.color));
        ui.painter().set(
            background,
            Shape::Vec(vec![
                Shape::rect_filled(rect, CornerRadius::ZERO, if lit { Color32::from_white_alpha(14) } else { Color32::from_white_alpha(6) }),
                Shape::rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, edge), StrokeKind::Inside),
                Shape::rect_filled(Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(4.0, rect.height() - 2.0)), CornerRadius::ZERO, colour),
            ]),
        );
        if pointed && matches!(did, SeatDid::Nothing) {
            did = SeatDid::Hovered;
        }
        did
    }
}

/// What a seat's card did this frame.
enum SeatDid {
    Nothing,
    /// The pointer is on it.
    Hovered,
    /// Its cross was clicked: the seat goes.
    Removed,
    /// Made the player's (the player's seat before, a computer's).
    MadeYours,
}

/// The widths of a seat's drop-downs, the widest of what each can show, so the cards line up.
struct SeatWidths {
    kind: f32,
    side: f32,
    team: f32,
    persona: f32,
    bonus: f32,
}

impl SeatWidths {
    fn new(ui: &Ui, sides: &[crate::setup::SideChoice], offered: &[crate::mod_ai::Offered]) -> SeatWidths {
        SeatWidths {
            kind: w::combo_width(ui, [t("You").to_string(), t(crate::setup::REBORN_AI).to_string()].into_iter().chain(offered.iter().map(|o| o.name())), 112.0).min(220.0),
            side: w::combo_width(ui, sides.iter().map(|s| s.label.clone()), 84.0),
            team: w::combo_width(ui, (1..=10u8).map(|n| tf("Team {n}", &[("n", &n)])), 86.0),
            persona: persona_width(ui),
            bonus: w::combo_width(ui, ta_sim::AiBonus::ALL.map(bonus_words), 96.0),
        }
    }
}

/// A seat added to `slots`: a computer of TA Reborn's own on the side after the last seat's,
/// in a colour and on a team no seat has.
fn new_seat(slots: &[Slot]) -> Slot {
    let color = (0..10u8).find(|c| !slots.iter().any(|s| s.color == *c)).unwrap_or(0);
    let team = (0..10u8).find(|t| !slots.iter().any(|s| s.team == *t)).unwrap_or(0);
    Slot { kind: SlotKind::AiNormal, side: slots.len() % 2, color, team, persona: Default::default(), bonus: Default::default(), computer: None, start: None }
}

/// Sets the seats up `n` against `n`, the player's team against the computers': the seats there
/// are kept in their order, computers added (on the side of the team they join) or taken away
/// from the end; the player and the first `n - 1` others on the first team, the rest on the
/// second. (The page's 1 V 1 to 5 V 5.)
fn match_up(slots: &mut Vec<Slot>, n: usize) {
    let total = 2 * n;
    while slots.len() > total {
        match slots.iter().rposition(|s| s.kind != SlotKind::Human) {
            Some(k) => {
                slots.remove(k);
            }
            None => break,
        }
    }
    let kept = slots.len();
    while slots.len() < total {
        let seat = new_seat(slots);
        slots.push(seat);
    }
    let me = slots.iter().position(|s| s.kind == SlotKind::Human);
    let mut allies = n - usize::from(me.is_some());
    for (k, slot) in slots.iter_mut().enumerate() {
        slot.team = if Some(k) == me {
            0
        } else if allies > 0 {
            allies -= 1;
            0
        } else {
            1
        };
    }
    // (Those added on their team's side: the player's, the other for the enemies.)
    let own = me.map_or(0, |me| slots[me].side);
    for slot in slots.iter_mut().skip(kept) {
        slot.side = if slot.team == 0 { own } else { usize::from(own == 0) };
    }
}

/// The edges joining `points` the shortest way (Prim's): allies' starts on the map.
pub(crate) fn spanning_tree(points: &[Pos2]) -> Vec<(usize, usize)> {
    let mut joined = vec![false; points.len()];
    let mut edges = Vec::new();
    if points.is_empty() {
        return edges;
    }
    joined[0] = true;
    for _ in 1..points.len() {
        let best = (0..points.len())
            .filter(|&a| joined[a])
            .flat_map(|a| (0..points.len()).filter(|&b| !joined[b]).map(move |b| (a, b)))
            .min_by(|&(a, b), &(c, d)| points[a].distance_sq(points[b]).total_cmp(&points[c].distance_sq(points[d])));
        let Some((a, b)) = best else { break };
        joined[b] = true;
        edges.push((a, b));
    }
    edges
}

/// The marker nearest `p` of those at `at`, within `reach`.
fn nearest(at: &[Pos2], p: Pos2, reach: f32) -> Option<usize> {
    at.iter().enumerate().map(|(i, q)| (i, q.distance(p))).filter(|&(_, d)| d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// A player's start (and a seat's badge): a plate of their colour, their number on it; `lit`
/// framed bright (pointed at, or where a drag would put it), `chosen` framed in green (a start
/// the player chose).
pub(crate) fn marker(painter: &egui::Painter, p: Pos2, fill: Color32, label: &str, lit: bool, chosen: bool) {
    let plate = crate::map_preview::plate(painter, p, MARKER - 1.0, fill);
    if chosen {
        painter.rect_stroke(plate.expand(1.5), 0.0, Stroke::new(2.0, LIVE), StrokeKind::Outside);
    }
    if lit {
        painter.rect_stroke(plate.expand(if chosen { 4.0 } else { 1.5 }), 0.0, Stroke::new(2.0, CREAM), StrokeKind::Outside);
    }
    painter.text(p, egui::Align2::CENTER_CENTER, label, strong(12.0), crate::map_preview::numeral_on(fill).gamma_multiply(fill.a() as f32 / 255.0));
}

/// A start nobody is dealt: a dark frame, a point at its heart.
pub(crate) fn free_marker(painter: &egui::Painter, p: Pos2, lit: bool) {
    // (No number: the numbers on the map are the players'.)
    let edge = if lit { CREAM } else { Color32::from_white_alpha(110) };
    painter.rect(Rect::from_center_size(p, egui::Vec2::splat(2.0 * MARKER - 7.0)), 0.0, Color32::from_black_alpha(110), Stroke::new(1.5, edge), StrokeKind::Outside);
    painter.rect_filled(Rect::from_center_size(p, egui::Vec2::splat(if lit { 5.0 } else { 3.0 })), 0.0, edge);
}

/// "YOU" under the player's own start, its marker of `radius` at `p`.
pub(crate) fn you_label(painter: &egui::Painter, p: Pos2, radius: f32) {
    let words = painter.layout_no_wrap(t("YOU").to_string(), strong(9.5), CREAM);
    let at = p + vec2(0.0, radius + 4.0 + words.size().y / 2.0);
    let plate = Rect::from_center_size(at, words.size() + vec2(8.0, 2.0));
    painter.rect_filled(plate, CornerRadius::ZERO, Color32::from_black_alpha(170));
    painter.galley(plate.center() - words.size() / 2.0, words, CREAM);
}

/// Words that do something when clicked: cream capitals, underlined under the pointer.
fn text_link(ui: &mut Ui, words: &str) -> egui::Response {
    let text = RichText::new(t(words)).font(strong(11.0));
    let response = ui.add(egui::Label::new(text.clone().color(CREAM)).sense(Sense::click()));
    if response.hovered() {
        let rect = response.rect;
        ui.painter().hline(rect.x_range(), rect.bottom() + 1.0, Stroke::new(1.0, CREAM_BRIGHT));
    }
    w::focus_ring(ui, &response, response.rect.expand2(vec2(2.0, 0.0)));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A bonus as its drop-down names it: none, or how much.
fn bonus_words(bonus: ta_sim::AiBonus) -> String {
    if bonus.any() { tf("Bonus {amount}", &[("amount", &t(crate::setup::bonus_name(bonus)))]) } else { t("No bonus").to_string() }
}

/// A computer player's bonus in a drop-down (a skirmish's seat, where a row of four would not fit
/// beside its level and persona), in green when it has one; true when it changed.
fn bonus_combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, bonus: &mut ta_sim::AiBonus, width: f32) -> bool {
    let mut changed = false;
    let chosen = *bonus;
    let words = RichText::new(bonus_words(chosen));
    let words = if chosen.any() { words.color(LIVE_BRIGHT) } else { words };
    egui::ComboBox::from_id_salt(id)
        .selected_text(words)
        .width(width)
        .show_list(ui, |ui| {
            for b in ta_sim::AiBonus::ALL {
                if ui.selectable_label(chosen == b, bonus_words(b)).clicked() && chosen != b {
                    *bonus = b;
                    changed = true;
                }
            }
        })
        .response
        .on_hover_text(t(crate::setup::BONUS_HINT));
    changed
}

/// Everyone in `slots` on a team of their own.
fn everyone_alone(slots: &mut [Slot]) {
    for (team, slot) in slots.iter_mut().enumerate() {
        slot.team = team as u8;
    }
}

/// Every computer player in `slots` on one team, against the player.
fn you_against_all(slots: &mut [Slot]) {
    for slot in slots {
        slot.team = u8::from(slot.kind != SlotKind::Human);
    }
}

/// A battle's rules in brief, a strip of tags (the skirmish's, the lobby's): true when it is
/// clicked, for the dialog in which they are changed (`editable`), or only read.
pub(crate) fn rules_strip(ui: &mut Ui, id: &str, rules: &ta_sim::GameRules, editable: bool) -> bool {
    let background = ui.painter().add(Shape::Noop);
    let strip = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.label(w::caption("RULES"));
            for (tag, color) in rules_tags(rules) {
                w::tag_words(ui, &tag, color);
            }
            ui.label(RichText::new(if editable { t("CHANGE") } else { t("DETAILS") }).font(strong(11.0)).color(CREAM));
        });
    });
    let rect = strip.response.rect;
    let response = ui.interact(rect, Id::new(id), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t("RULES")));
    w::reveal_focus(ui, &response);
    let hovered = response.hovered();
    ui.painter().set(
        background,
        Shape::Vec(vec![
            Shape::rect_filled(rect, CornerRadius::ZERO, if hovered { Color32::from_white_alpha(12) } else { Color32::from_black_alpha(60) }),
            Shape::rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, if hovered { LIVE_DIM } else { LINE }), StrokeKind::Inside),
        ]),
    );
    w::focus_ring(ui, &response, rect.shrink(3.0));
    let hint = if editable { t("Change the rules and the mutators") } else { t("The battle's rules and mutators, the host's to change") };
    let clicked = response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if clicked {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    clicked
}

/// The dialog of battle `id`'s rules (the skirmish's, the lobby's; `subtitle` its own words): the
/// rules and the mutators, a tab each, to change (`editable`) or only to read. Whether they were
/// changed, and whether it is to close.
pub(crate) fn rules_dialog(ctx: &egui::Context, id: &str, subtitle: &str, rules: &mut ta_sim::GameRules, editable: bool, assets: &Assets) -> (bool, bool) {
    let presets = assets.mods.presets(&assets.vfs);
    let dialog = Panel::new("BATTLE RULES").subtitle(subtitle).width(520.0).exit(Exit::Close);
    let response = panel::modal(ctx, (id, "rules"), dialog, true, |ui| {
        let mut changed = battle_options(ui, id, rules, editable, presets);
        ui.add_space(16.0);
        let done = ui
            .horizontal(|ui| {
                if editable {
                    // (As a new skirmish has them: the unit limit the settings give kept.)
                    let defaults = ta_sim::GameRules { unit_limit: rules.unit_limit, ..Default::default() };
                    if ui.add_enabled(*rules != defaults, ActionButton::secondary("DEFAULTS")).on_hover_text(t("TA Reborn's own rules, and no mutators")).clicked() {
                        *rules = defaults;
                        changed = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(ActionButton::primary("DONE")).clicked()).inner
            })
            .inner;
        (changed, done)
    });
    let (changed, done) = response.inner;
    (changed, done || response.exit)
}

/// What map `m` is, under its name (`across` wide): its world, its size and how many it is for; what
/// is said of it, two lines at most (the rest under the pointer); its wind, tides and gravity.
pub(crate) fn map_facts(ui: &mut Ui, m: &crate::setup::MapEntry, across: f32) {
    ui.label(RichText::new(tf("{planet} · {size} · UP TO {n} PLAYERS", &[("planet", &m.planet.to_uppercase()), ("size", &m.size), ("n", &m.start_positions)])).font(strong(11.5)).color(CREAM));
    if !m.description.is_empty() {
        let mut words = egui::text::LayoutJob::simple(m.description.clone(), body(13.0), TEXT, across);
        words.wrap.max_rows = 2;
        words.wrap.overflow_character = Some('…');
        let shown = ui.add(egui::Label::new(words));
        if shown.rect.height() > 0.0 {
            shown.on_hover_text(&m.description);
        }
    }
    ui.add_space(2.0);
    let i = &m.info;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let whole = |v: f64| format!("{v:.0}");
        w::tag(ui, &tf("WIND {low}–{high}", &[("low", &whole(i.min_wind / 100.0)), ("high", &whole(i.max_wind / 100.0))]), STEEL);
        w::tag(ui, &tf("TIDAL {n}", &[("n", &whole(i.tidal_strength))]), STEEL);
        w::tag(ui, &tf("GRAVITY {n}", &[("n", &whole(i.gravity))]), STEEL);
        // (Acid seas eat what goes in them: TA's `waterdoesdamage`.)
        if i.water_does_damage && i.water_damage > 0.0 {
            w::tag(ui, &tf("ACID SEA · {n} DAMAGE A SECOND", &[("n", &whole(i.water_damage))]), RED);
        }
    });
}

/// The rules in brief, as tags: those that are not a new skirmish's (STANDARD where none is),
/// then the mutators (in cream).
fn rules_tags(rules: &ta_sim::GameRules) -> Vec<(String, Color32)> {
    let new = ta_sim::GameRules::default();
    let mut tags = Vec::new();
    if (rules.start_metal, rules.start_energy) != (new.start_metal, new.start_energy) {
        tags.push((tf("{metal} METAL · {energy} ENERGY", &[("metal", &rules.start_metal), ("energy", &rules.start_energy)]), STEEL));
    }
    if !rules.fog_of_war {
        tags.push((t("NO FOG OF WAR").to_string(), STEEL));
    } else {
        if rules.true_sight {
            tags.push((t("HILLS HIDE").to_string(), STEEL));
        }
        if !rules.mapped {
            tags.push((t("UNMAPPED").to_string(), STEEL));
        }
    }
    if !rules.commander_ends_game {
        tags.push((t("PLAY ON WITHOUT THE COMMANDER").to_string(), STEEL));
    }
    if rules.random_starts {
        tags.push((t("RANDOM STARTS").to_string(), STEEL));
    }
    if rules.give_way != new.give_way {
        tags.push((t("MOVEMENT AS IN TA").to_string(), STEEL));
    }
    if rules.unit_limit != new.unit_limit {
        tags.push((tf("{n} UNITS EACH", &[("n", &rules.unit_limit)]), STEEL));
    }
    tags.extend(mutator_tags(&rules.mutators).into_iter().map(|tag| (tag, CREAM)));
    if tags.is_empty() {
        tags.push((t("STANDARD").to_string(), STEEL));
    }
    tags
}

/// The match-up as a fight card, `rect` its room. With `names`, two teams each side of a VS, the
/// players of each under one another, each their badge, name, side and level; else every team's
/// badges side by side, a VS between each two.
fn versus(ui: &Ui, rect: Rect, teams: &[Vec<Fighter>], names: bool) {
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::ZERO, Color32::from_black_alpha(70), Stroke::new(1.0, LINE), StrokeKind::Inside);
    let vs = |at: Pos2, size: f32| {
        painter.text(at + vec2(0.0, 2.0), Align2::CENTER_CENTER, t("VS"), display(size), Color32::from_black_alpha(160));
        painter.text(at, Align2::CENTER_CENTER, t("VS"), display(size), CREAM_BRIGHT);
    };
    let entry = |fighter: &Fighter, at: Pos2, room: f32, right: bool| {
        let badge = if right { at + vec2(-MARKER, 0.0) } else { at + vec2(MARKER, 0.0) };
        marker(painter, badge, fighter.colour, &fighter.number.to_string(), false, false);
        let name = painter.layout(fighter.name.clone(), strong(13.5), TEXT_BRIGHT, f32::INFINITY);
        let about = painter.layout(fighter.about.clone(), body(11.5), STEEL, f32::INFINITY);
        let room = (room - 2.0 * MARKER - 10.0).max(20.0);
        let clip = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, at.y - 16.0), pos2(x1, at.y + 16.0));
        if right {
            let end = at.x - 2.0 * MARKER - 10.0;
            painter.with_clip_rect(clip(end - room, end)).galley(pos2(end - name.size().x.min(room), at.y - name.size().y + 1.0), name, TEXT_BRIGHT);
            painter.with_clip_rect(clip(end - room, end)).galley(pos2(end - about.size().x.min(room), at.y + 1.0), about, STEEL);
        } else {
            let start = at.x + 2.0 * MARKER + 10.0;
            painter.with_clip_rect(clip(start, start + room)).galley(pos2(start, at.y - name.size().y + 1.0), name, TEXT_BRIGHT);
            painter.with_clip_rect(clip(start, start + room)).galley(pos2(start, at.y + 1.0), about, STEEL);
        }
    };
    let inner = rect.shrink2(vec2(14.0, 10.0));
    if let ([a, b], true) = (teams, names) {
        // Two teams: each side of the VS, the second's to the right, each down the middle.
        let half = (inner.width() - 70.0) / 2.0;
        for (side, team) in [(false, a), (true, b)] {
            let first = inner.center().y - VERSUS_ROW * (team.len() as f32 - 1.0) / 2.0;
            for (i, fighter) in team.iter().enumerate() {
                let y = first + VERSUS_ROW * i as f32;
                let x = if side { inner.right() } else { inner.left() };
                entry(fighter, pos2(x, y), half, side);
            }
        }
        vs(inner.center(), 30.0);
    } else {
        // Each team's badges side by side, a VS between each two, the whole down the middle.
        let mut x = inner.center().x - badges_width(teams) / 2.0;
        let y = inner.center().y;
        for (k, team) in teams.iter().enumerate() {
            if k > 0 {
                vs(pos2(x + 16.0, y), 18.0);
                x += 32.0;
            }
            for fighter in team {
                marker(painter, pos2(x + MARKER, y), fighter.colour, &fighter.number.to_string(), false, false);
                x += 2.0 * MARKER + 4.0;
            }
            x += 4.0;
        }
    }
}

/// A player on the fight card: their seat's number and colour, their name, side and level.
struct Fighter {
    number: usize,
    colour: Color32,
    name: String,
    about: String,
}

/// A player's row on the fight card.
const VERSUS_ROW: f32 = 34.0;
/// The fight card's height with badges alone.
const VERSUS_BADGES: f32 = 46.0;

/// How wide the badges of `teams` stand side by side on the fight card, the VS between them.
fn badges_width(teams: &[Vec<Fighter>]) -> f32 {
    let badges: usize = teams.iter().map(Vec::len).sum();
    badges as f32 * (2.0 * MARKER + 4.0) + teams.len() as f32 * 4.0 + teams.len().saturating_sub(1) as f32 * 32.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(kind: SlotKind, team: u8) -> Slot {
        Slot { kind, side: 0, color: team, team, persona: Default::default(), bonus: Default::default(), computer: None, start: None }
    }

    /// A match-up keeps the seats there in their order, adds computers or takes the last away,
    /// and puts the player with the first others on one team.
    #[test]
    fn a_match_up_sets_the_seats_and_teams() {
        let mut slots = vec![seat(SlotKind::AiHard, 4), seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 7)];
        match_up(&mut slots, 2);
        assert_eq!(slots.len(), 4);
        assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 0, 1, 1], "the player and the first other against the rest");
        assert_eq!((slots[0].kind, slots[2].kind), (SlotKind::AiHard, SlotKind::AiEasy), "the seats there kept in their order");
        match_up(&mut slots, 1);
        assert_eq!(slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::AiHard, SlotKind::Human], "the last seats taken away, never the player's");
        assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [1, 0]);
        match_up(&mut slots, 3);
        assert_eq!(slots.len(), 6);
        assert_eq!(slots.iter().filter(|s| s.team == 0).count(), 3);
        let colours: std::collections::BTreeSet<u8> = slots.iter().map(|s| s.color).collect();
        assert_eq!(colours.len(), 6, "each seat added a colour of its own");
    }

    /// The match-ups keep to their column, on a second line where they need one, the player among the
    /// seats or not.
    #[test]
    fn the_match_ups_keep_to_their_column() {
        let assets = super::super::tests::assets();
        let mut menu = Menu::new(&assets);
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        for first in [SlotKind::Human, SlotKind::AiHard] {
            menu.slots = vec![seat(first, 0), seat(SlotKind::AiEasy, 1)];
            for wide in (300..=700).step_by(10) {
                let mut used = Rect::ZERO;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(wide as f32);
                        used = ui.scope(|ui| menu.match_ups(ui, 10)).response.rect;
                    });
                })
                .drop_without_applying_deltas();
                assert!(used.width() <= wide as f32 + 0.5, "{} of {wide} points", used.width());
                assert!(used.height() < 100.0, "{} high in {wide} points", used.height());
            }
        }
    }

    /// A seat keeps to its column in every language, a computer's bonus on a line of its own where it
    /// does not stand beside its level and persona: down to the column of the smallest window, and
    /// that with its scroll bar.
    #[test]
    fn a_seat_keeps_to_its_column() {
        crate::hud::languages::each("menu::skirmish::tests::a_seat_keeps_to_its_column", &crate::hud::languages::ALL, |code| {
            let assets = super::super::tests::assets();
            let sides = crate::setup::side_choices(&assets.data);
            let mut menu = Menu::new(&assets);
            menu.slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1), seat(SlotKind::AiHard, 2)];
            let ctx = egui::Context::default();
            ta_ui::theme::install(&ctx);
            let least = 1100.0 - LIST - 2.0 * GAP - MIDDLE.0;
            for wide in [least - 24.0, least, SEATS.0, 560.0, SEATS.1] {
                let mut used = Vec::new();
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    used.clear();
                    ui.vertical(|ui| {
                        ui.set_width(wide);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let widths = SeatWidths::new(ui, &sides, &[]);
                        for k in 0..3 {
                            used.push(ui.scope(|ui| menu.seat(ui, k, 3, &sides, &[], &widths, false)).response.rect);
                        }
                    });
                })
                .drop_without_applying_deltas();
                for (k, card) in used.iter().enumerate() {
                    assert!(card.width() <= wide + 0.5, "{code}: seat {} is {} of {wide} points", k + 1, card.width());
                }
            }
        });
    }

    /// A seat placed on another's start swaps starts with it, both kept; placed on a free start it
    /// goes there alone.
    #[test]
    fn a_seat_placed_on_anothers_start_swaps_with_it() {
        let assets = super::super::tests::assets();
        let mut menu = Menu::new(&assets);
        menu.slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 1), seat(SlotKind::AiHard, 1)];
        let dealt = [3, 0, 5];
        menu.place(0, 5, &dealt);
        assert_eq!(menu.slots.iter().map(|s| s.start).collect::<Vec<_>>(), [Some(5), None, Some(3)], "the seat there took the player's");
        let dealt = [5, 0, 3];
        menu.place(1, 7, &dealt);
        assert_eq!(menu.slots.iter().map(|s| s.start).collect::<Vec<_>>(), [Some(5), Some(7), Some(3)], "a free start: nobody else moves");
        menu.place(1, 7, &[5, 7, 3]);
        assert_eq!(menu.slots[1].start, Some(7), "its own start: kept");
    }

    /// A free-for-all gives each seat a team of its own; YOU VS ALL puts every computer on one.
    #[test]
    fn free_for_all_and_you_against_all() {
        let mut slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 0), seat(SlotKind::AiHard, 1)];
        everyone_alone(&mut slots);
        assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 1, 2]);
        you_against_all(&mut slots);
        assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 1, 1]);
    }

    /// Allies' starts are joined the shortest way: never a line across the map past a nearer one.
    #[test]
    fn allies_starts_are_joined_the_shortest_way() {
        let points = [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(10.0, 0.0), pos2(110.0, 0.0)];
        let mut edges: Vec<(usize, usize)> = spanning_tree(&points).into_iter().map(|(a, b)| (a.min(b), a.max(b))).collect();
        edges.sort_unstable();
        assert_eq!(edges, [(0, 2), (1, 2), (1, 3)]);
        assert!(spanning_tree(&points[..1]).is_empty());
    }
}
